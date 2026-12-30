package dev.lowderplay.lowfi

import android.content.Context
import android.content.SharedPreferences
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import androidx.media3.common.Player
import org.json.JSONObject

// Both the plugin and the service run on the main looper. Keep qualified
// plays until the server confirms them, even while the WebView sleeps.
object PlayHistory : Player.Listener {
    private val timer = Handler(Looper.getMainLooper())
    private var account: String? = null
    private var store: SharedPreferences? = null
    private val pending = linkedMapOf<String, JSONObject>()
    private var listening: Listen? = null
    private var player: Player? = null

    private class Listen(val key: String, val id: String) {
        val time = System.currentTimeMillis()
        var since: Long? = null
        var elapsed = 0L
        var duration = 0L
    }

    fun attach(source: Player?) {
        player?.removeListener(this)
        listening = null
        timer.removeCallbacksAndMessages(null)
        player = source
        source?.addListener(this)
    }

    fun configure(context: Context, args: JSONObject) {
        val owner = args.getString("account")
        if (args.has("ack")) {
            val key = args.getString("ack")
            if (owner == account) {
                pending.remove(key)
                store?.edit()?.remove("play:$key")?.apply()
            }
            return
        }
        val prefs = context.getSharedPreferences("plays-$owner", Context.MODE_PRIVATE)
        val enabled = args.getBoolean("enabled")
        if (!enabled) prefs.edit().clear().apply()
        if (owner != account || !enabled) {
            listening = null
            timer.removeCallbacksAndMessages(null)
        }
        pending.clear()
        if (enabled) prefs.all.asSequence().filter { it.key.startsWith("play:") }
            .map { JSONObject(it.value as String) }.sortedBy { it.getLong("time") }
            .associateByTo(pending) { it.getString("key") }
        account = owner
        store = if (enabled) prefs else null
        update()
    }

    fun pending(): JSONObject? = pending.values.firstOrNull()

    override fun onEvents(player: Player, events: Player.Events) = update()

    private fun update() {
        timer.removeCallbacksAndMessages(null)
        val source = player ?: return
        val prefs = store ?: return
        val now = SystemClock.elapsedRealtime()
        listening?.let { play ->
            play.since?.let { play.elapsed += now - it }
            play.since = null
            if (play.duration > 0 && play.elapsed >= minOf(play.duration / 2, 240000L)) {
                val record = JSONObject().put("key", play.key).put("id", play.id).put("time", play.time)
                pending[play.key] = record
                PlaybackService.changed?.invoke()
                prefs.edit().putString("last", play.key).putString("play:" + play.key, record.toString()).apply()
                listening = null
            }
        }
        val item = source.currentMediaItem
        if (item?.mediaId != listening?.key) listening = null
        if (!source.isPlaying || item == null || prefs.getString("last", null) == item.mediaId) return
        val extras = item.mediaMetadata.extras ?: return
        if (extras.getString("account") != account) return
        val id = extras.getString("songId") ?: return
        val play = listening ?: Listen(item.mediaId, id).also { listening = it }
        play.since = now
        play.duration = source.duration
        if (play.duration > 0) {
            val remaining = minOf(play.duration / 2, 240000L) - play.elapsed
            timer.postDelayed(::update, remaining.coerceAtLeast(1))
        }
    }
}
