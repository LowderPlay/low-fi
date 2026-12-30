package app.lowfi.player

import android.app.Activity
import android.content.ComponentName
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import android.net.Uri
import android.os.Bundle
import androidx.appcompat.app.AppCompatActivity
import androidx.core.content.ContextCompat
import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import androidx.media3.common.Player
import androidx.media3.session.MediaController
import androidx.media3.session.SessionToken
import app.tauri.annotation.Command
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import com.google.common.util.concurrent.ListenableFuture
import org.json.JSONObject

@TauriPlugin
class AudioPlugin(private val activity: Activity) : Plugin(activity) {
    private val context = activity.applicationContext
    private val network = context.getSystemService(ConnectivityManager::class.java)
    private var connection: ListenableFuture<MediaController>? = null

    override fun onDestroy(activity: AppCompatActivity) {
        connection?.let { MediaController.releaseFuture(it) }
        connection = null
    }

    @Command
    fun credential(invoke: Invoke) {
        val args = invoke.getArgs()
        Thread {
            try {
                val password = Credentials.access(
                    context, args.getString("account"), args.getString("password", null)
                )
                invoke.resolve(JSObject().put("password", password ?: JSONObject.NULL))
            } catch (_: Exception) {
                invoke.reject("Unable to access saved login.")
            }
        }.start()
    }

    @Command
    fun audio(invoke: Invoke) {
        activity.runOnUiThread {
            val future = connection ?: MediaController.Builder(
                context, SessionToken(context, ComponentName(context, PlaybackService::class.java))
            ).buildAsync().also { connection = it }
            future.addListener({
                try {
                    val player = future.get()
                    check(player.isConnected)
                    execute(player, invoke.getArgs())
                    invoke.resolve(snapshot(player))
                } catch (_: Exception) {
                    if (connection === future) {
                        connection = null
                        MediaController.releaseFuture(future)
                    }
                    invoke.reject("Unable to control playback.")
                }
            }, ContextCompat.getMainExecutor(context))
        }
    }

    private fun execute(player: MediaController, args: JSObject) {
        val position = (args.getDouble("position") * 1000).toLong().coerceAtLeast(0)
        when (args.getString("action")) {
            "load" -> {
                val tracks = items(args)
                require(tracks.isNotEmpty())
                player.playWhenReady = !args.getBoolean("paused")
                player.setMediaItems(tracks, 0, position)
                player.prepare()
            }
            "upcoming" -> {
                val start = player.currentMediaItemIndex + 1
                if (start <= player.mediaItemCount) {
                    player.replaceMediaItems(start, player.mediaItemCount, items(args))
                }
            }
            "play" -> {
                if (player.playbackState == Player.STATE_IDLE) player.prepare()
                if (player.playbackState == Player.STATE_ENDED) player.seekTo(0)
                player.play()
            }
            "pause" -> player.pause()
            "seek" -> player.seekTo(position)
            "stop" -> {
                player.stop()
                player.clearMediaItems()
            }
            "favorites" -> {
                val tracks = args.getJSONArray("tracks")
                PlaybackService.updateFavorites(List(tracks.length()) { tracks.getJSONObject(it).getString("id") }.toSet())
            }
            "state" -> Unit
            else -> error("Invalid playback action")
        }
    }

    private fun items(args: JSObject): List<MediaItem> {
        val tracks = args.getJSONArray("tracks")
        return List(tracks.length()) { index ->
            val track = tracks.getJSONObject(index)
            val uri = Uri.parse(track.getString("url"))
            require(uri.scheme == "http" && uri.host == "127.0.0.1")
            val metadata = MediaMetadata.Builder()
                .setExtras(Bundle().apply { putString("songId", track.getString("songId")) })
                .setTitle(track.getString("title"))
                .setArtist(track.optString("artist"))
                .build()
            MediaItem.Builder()
                .setMediaId(track.getString("id"))
                .setUri(uri)
                .setMediaMetadata(metadata)
                .build()
        }
    }

    private fun snapshot(player: Player): JSObject {
        val caps = network?.let { it.getNetworkCapabilities(it.activeNetwork) }
        val ended = player.playbackState == Player.STATE_ENDED
        return JSObject()
            .put("favoriteRevision", PlaybackService.favoriteRevision)
            .put("playing", player.playWhenReady && !ended && player.playerError == null)
            .put("buffering", player.playbackState == Player.STATE_BUFFERING)
            .put("position", player.currentPosition.coerceAtLeast(0) / 1000.0)
            .put("duration", player.duration.coerceAtLeast(0) / 1000.0)
            .put("index", player.currentMediaItemIndex)
            .put("id", player.currentMediaItem?.mediaId ?: JSONObject.NULL)
            .put("ended", ended)
            .put("cellular", caps?.hasTransport(NetworkCapabilities.TRANSPORT_CELLULAR)
                ?: (network?.isActiveNetworkMetered != false))
            .put("connected", network?.activeNetwork != null)
            .apply {
                if (player.playerError != null) put("error", "Track unavailable")
            }
    }
}
