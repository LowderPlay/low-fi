package app.lowfi.player

import android.app.PendingIntent
import android.content.Intent
import android.os.Bundle
import android.widget.Toast
import androidx.media3.common.MediaItem
import androidx.media3.session.CommandButton
import androidx.media3.session.SessionCommand
import androidx.media3.session.SessionResult
import com.google.common.util.concurrent.Futures
import com.google.common.util.concurrent.ListenableFuture
import java.net.HttpURLConnection
import java.net.URL
import android.os.Handler
import android.os.Looper
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.session.MediaSession
import androidx.media3.session.MediaSessionService

class PlaybackService : MediaSessionService() {
    private lateinit var session: MediaSession

    companion object {
        private var favorites = emptySet<String>()
        private var refresh: (() -> Unit)? = null
        var favoriteRevision = 0
            private set

        fun updateFavorites(ids: Set<String>) {
            favorites = ids
            refresh?.invoke()
        }
    }

    private val favorite = SessionCommand("app.lowfi.player.FAVORITE", Bundle.EMPTY)
    private var saving = false

    private fun updateHeart() {
        val id = session.player.currentMediaItem?.mediaMetadata?.extras?.getString("songId")
        val liked = id in favorites
        val button = CommandButton.Builder(
            if (liked) CommandButton.ICON_HEART_FILLED else CommandButton.ICON_HEART_UNFILLED
        ).setSessionCommand(favorite)
            .setDisplayName(if (liked) "Remove from favorites" else "Favorite")
            .setSlots(CommandButton.SLOT_BACK_SECONDARY, CommandButton.SLOT_OVERFLOW)
            .build()
        session.setMediaButtonPreferences(listOf(button))
    }

    private val callback = object : MediaSession.Callback {
        override fun onConnectAsync(
            session: MediaSession,
            controller: MediaSession.ControllerInfo
        ): ListenableFuture<MediaSession.ConnectionResult> {
            val builder = MediaSession.ConnectionResult.AcceptedResultBuilder(session, controller)
            if (session.isMediaNotificationController(controller) || controller.isTrusted) {
                val commands = builder.build().availableSessionCommands.buildUpon().add(favorite).build()
                builder.setAvailableSessionCommands(commands)
            }
            return Futures.immediateFuture(builder.build())
        }

        override fun onCustomCommand(session: MediaSession, controller: MediaSession.ControllerInfo,
            customCommand: SessionCommand, args: Bundle): ListenableFuture<SessionResult> {
            if (customCommand != favorite) return super.onCustomCommand(session, controller, customCommand, args)
            val item = session.player.currentMediaItem
            val id = item?.mediaMetadata?.extras?.getString("songId")
            val uri = item?.localConfiguration?.uri
            if (saving || id == null || uri == null || uri.scheme != "http" || uri.host != "127.0.0.1") {
                return Futures.immediateFuture(SessionResult(SessionResult.RESULT_ERROR_INVALID_STATE))
            }
            val add = id !in favorites
            saving = true
            Thread {
                val success = runCatching {
                    val connection = URL("$uri/favorite").openConnection() as HttpURLConnection
                    try {
                        connection.connectTimeout = 5000
                        connection.readTimeout = 12000
                        connection.instanceFollowRedirects = false
                        connection.requestMethod = if (add) "PUT" else "DELETE"
                        connection.setRequestProperty("X-Lowfi-Player", "1")
                        connection.responseCode == 204
                    } finally {
                        connection.disconnect()
                    }
                }.getOrDefault(false)
                Handler(Looper.getMainLooper()).post {
                    saving = false
                    if (success) {
                        favoriteRevision++
                        updateFavorites(if (add) favorites + id else favorites - id)
                    } else {
                        Toast.makeText(applicationContext, "Could not update favorites. Check your connection.", Toast.LENGTH_SHORT).show()
                    }
                }
            }.start()
            return Futures.immediateFuture(SessionResult(SessionResult.RESULT_SUCCESS))
        }
    }

    override fun onCreate() {
        super.onCreate()
        val player = ExoPlayer.Builder(this)
            .setAudioAttributes(AudioAttributes.DEFAULT, true)
            .setHandleAudioBecomingNoisy(true)
            .setWakeMode(C.WAKE_MODE_LOCAL)
            .build()

        player.addListener(object : Player.Listener {
            override fun onMediaItemTransition(mediaItem: MediaItem?, reason: Int) {
                updateHeart()
            }

            // The WebView normally supplies the next batch before the queue ends.
            // If Android suspends it, keep the last playable item going until it wakes.
            override fun onPlaybackStateChanged(state: Int) {
                if (state != Player.STATE_ENDED || !player.playWhenReady) return
                val last = player.currentMediaItem ?: return
                Handler(Looper.getMainLooper()).postDelayed({
                    if (::session.isInitialized && player.playbackState == Player.STATE_ENDED &&
                        player.playWhenReady && player.currentMediaItem == last && player.duration > 0) {
                        player.seekToDefaultPosition()
                        player.play()
                    }
                }, 1500)
            }

            override fun onPlayerError(error: PlaybackException) {
                // The WebView can be suspended. Advance here even with the screen locked.
                Handler(Looper.getMainLooper()).post {
                    if (player.playerError === error && player.playWhenReady && player.hasNextMediaItem()) {
                        player.seekToNextMediaItem()
                        player.prepare()
                    }
                }
            }
        })

        val openPlayer = PendingIntent.getActivity(
            this, 0, Intent(this, MainActivity::class.java),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
        )
        session = MediaSession.Builder(this, player).setSessionActivity(openPlayer)
            .setCallback(callback).build()
        refresh = ::updateHeart
        updateHeart()
    }

    override fun onGetSession(controllerInfo: MediaSession.ControllerInfo) = session

    override fun onDestroy() {
        refresh = null
        session.player.release()
        session.release()
        super.onDestroy()
    }
}
