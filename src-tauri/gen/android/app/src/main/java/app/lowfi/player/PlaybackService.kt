package app.lowfi.player

import android.app.PendingIntent
import android.content.Intent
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

    override fun onCreate() {
        super.onCreate()
        val player = ExoPlayer.Builder(this)
            .setAudioAttributes(AudioAttributes.DEFAULT, true)
            .setHandleAudioBecomingNoisy(true)
            .setWakeMode(C.WAKE_MODE_LOCAL)
            .build()

        player.addListener(object : Player.Listener {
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
        session = MediaSession.Builder(this, player).setSessionActivity(openPlayer).build()
    }

    override fun onGetSession(controllerInfo: MediaSession.ControllerInfo) = session

    override fun onDestroy() {
        session.player.release()
        session.release()
        super.onDestroy()
    }
}
