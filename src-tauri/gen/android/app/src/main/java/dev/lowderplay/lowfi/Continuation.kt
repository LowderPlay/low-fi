package dev.lowderplay.lowfi

import android.content.Context
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import android.net.Network
import android.net.Uri
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.util.Log
import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import androidx.media3.common.Player
import org.json.JSONArray
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL
import java.util.concurrent.Executors

internal fun mediaItems(tracks: JSONArray, account: String? = null): List<MediaItem> =
    List(tracks.length()) { index ->
        val track = tracks.getJSONObject(index)
        val uri = Uri.parse(track.getString("url"))
        require(uri.scheme == "http" && uri.host == "127.0.0.1")
        val metadata = MediaMetadata.Builder()
            .setExtras(Bundle().apply {
                putString("songId", track.getString("songId"))
                putString("account", account ?: track.getString("account"))
                putLong("run", track.getLong("run"))
            })
            .setTitle(track.getString("title"))
            .setArtist(track.optString("artist"))
            .build()
        MediaItem.Builder().setMediaId(track.getString("id"))
            .setUri(uri).setMediaMetadata(metadata).build()
    }

internal class Continuation(context: Context, private val player: Player) : Player.Listener {
    private val network = context.getSystemService(ConnectivityManager::class.java)
    private val main = Handler(Looper.getMainLooper())
    private val worker = Executors.newSingleThreadExecutor()
    private var revision: Long? = null
    private var published: Long? = null
    private val publishRevision = Runnable { publish() }
    private fun publish() {
        main.removeCallbacks(publishRevision)
        if (published != revision) {
            published = revision
            PlaybackService.changed?.invoke()
        }
    }
    private var checkpoints = 0
    private val poll = Runnable { request() }
    private val connectivity = object : ConnectivityManager.NetworkCallback() {
        override fun onAvailable(network: Network) = update()
        override fun onLost(network: Network) = update()
        private fun update() {
            main.post {
                if (!worker.isShutdown) {
                    PlaybackService.changed?.invoke()
                    refresh()
                }
            }
        }
    }
    private var sequence = 0L
    private var elapsed = 0L
    private var since: Long? = null
    private var previous = 0L
    private var skipped = false
    private var retry = 1000L

    init {
        player.addListener(this)
        network?.registerDefaultNetworkCallback(connectivity)
    }

    fun close() {
        network?.unregisterNetworkCallback(connectivity)
        main.removeCallbacksAndMessages(null)
        worker.shutdownNow()
        player.removeListener(this)
    }

    private fun measure() {
        val now = SystemClock.elapsedRealtime()
        since?.let { elapsed += now - it }
        since = if (player.isPlaying) now else null
    }

    fun heard(): Double {
        measure()
        return elapsed / 1000.0
    }

    override fun onMediaItemTransition(mediaItem: MediaItem?, reason: Int) {
        measure()
        revision = null
        published = null
        previous = elapsed
        elapsed = 0
        skipped = reason == Player.MEDIA_ITEM_TRANSITION_REASON_SEEK
        refresh()
    }

    override fun onEvents(player: Player, events: Player.Events) {
        measure()
        if (events.containsAny(Player.EVENT_PLAY_WHEN_READY_CHANGED, Player.EVENT_IS_PLAYING_CHANGED, Player.EVENT_PLAYER_ERROR,
                Player.EVENT_PLAYBACK_STATE_CHANGED)) refresh()
    }

    fun refresh() {
        checkpoints = 0
        main.removeCallbacks(poll)
        main.post(poll)
    }

    private fun request() {
        val item = player.currentMediaItem ?: return
        val uri = item.localConfiguration?.uri ?: return
        if (uri.scheme != "http" || uri.host != "127.0.0.1") return
        val extras = item.mediaMetadata.extras ?: return
        val account = extras.getString("account") ?: return
        val run = extras.getLong("run")
        val caps = network?.getNetworkCapabilities(network.activeNetwork)
        val serial = ++sequence
        val event = JSONObject().put("key", item.mediaId).put("sequence", serial).put("run", run)
            .put("seconds", player.currentPosition.coerceAtLeast(0) / 1000.0)
            .put("heard", previous / 1000.0).put("skip", skipped)
            .put("audible", player.isPlaying)
            .put("playing", player.playWhenReady).put("failed", player.playerError != null)
            .put("online", network?.activeNetwork != null)
            .put("cellular", caps?.hasTransport(NetworkCapabilities.TRANSPORT_CELLULAR)
                ?: (network?.isActiveNetworkMetered != false))
        if (checkpoints > 0 && player.isPlaying) event.put("checkpoint", revision)
        worker.execute {
            val result = runCatching {
                val response = exchange(uri, event)
                val tracks = response.optJSONArray("tracks")?.let { mediaItems(it, account) }
                response to tracks
            }
            main.post {
                if (worker.isShutdown || serial != sequence || item.mediaId != player.currentMediaItem?.mediaId) return@post
                result.onSuccess { (response, tracks) ->
                    val next = response.getLong("revision")
                    val more = response.optBoolean("more")
                    // Publish the cursor immediately. Bound the wait for subsequent suggestions.
                    val first = revision == null
                    if (more && !first && revision == published && revision != next)
                        main.postDelayed(publishRevision, 600L)
                    revision = next
                    if (first || !more || !player.playWhenReady) publish()
                    retry = 1000L
                    val delay = if (tracks == null) {
                        checkpoints--
                        10000L
                    } else {
                        apply(tracks, response.getBoolean("retry"))
                        checkpoints = if (!more && tracks.isNotEmpty() && player.isPlaying) 2 else 0
                        when {
                            more -> 150L
                            tracks.isEmpty() -> 3000L
                            else -> 10000L
                        }
                    }
                    if (player.playWhenReady) main.postDelayed(poll, delay)
                }.onFailure {
                    publish()
                    checkpoints = 0
                    if (retry == 1000L) Log.w("LowFi", "Queue refill failed: ${it.javaClass.simpleName}")
                    if (player.playWhenReady) main.postDelayed(poll, retry)
                    retry = (retry * 2).coerceAtMost(30000L)
                }
            }
        }
    }

    private fun apply(tracks: List<MediaItem>, recover: Boolean) {
        val start = player.currentMediaItemIndex + 1
        val exhausted = player.playbackState == Player.STATE_ENDED || player.playerError != null
        if (player.mediaItemCount != start + tracks.size ||
            tracks.indices.any { player.getMediaItemAt(start + it).mediaId != tracks[it].mediaId }) {
            player.replaceMediaItems(start, player.mediaItemCount, tracks)
        }
        if (exhausted && player.playWhenReady) {
            if (tracks.isNotEmpty()) {
                player.seekToDefaultPosition(start)
                player.prepare()
            } else if (recover && player.playerError != null) player.prepare()
        }
        if (player.currentMediaItemIndex > 30) player.removeMediaItems(0, player.currentMediaItemIndex - 30)
    }

    private fun exchange(uri: Uri, event: JSONObject): JSONObject {
        val connection = URL("$uri/queue").openConnection() as HttpURLConnection
        try {
            connection.connectTimeout = 2000
            connection.readTimeout = 14000
            connection.instanceFollowRedirects = false
            connection.requestMethod = "POST"
            connection.setRequestProperty("X-Lowfi-Player", "1")
            connection.setRequestProperty("Content-Type", "application/json")
            connection.doOutput = true
            connection.outputStream.use { it.write(event.toString().toByteArray()) }
            check(connection.responseCode == 200)
            return connection.inputStream.bufferedReader().use { JSONObject(it.readText()) }
        } finally {
            connection.disconnect()
        }
    }
}
