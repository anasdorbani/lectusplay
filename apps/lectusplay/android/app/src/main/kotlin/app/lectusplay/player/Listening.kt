package app.lectusplay.player

import android.app.Activity
import android.app.PendingIntent
import android.content.ComponentName
import android.content.Intent
import android.net.Uri
import android.os.Handler
import android.os.Looper
import androidx.annotation.OptIn
import androidx.core.content.ContextCompat
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.ForwardingPlayer
import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.common.util.UnstableApi
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.session.MediaController
import androidx.media3.session.MediaSession
import androidx.media3.session.MediaSessionService
import androidx.media3.session.SessionToken
import com.google.common.util.concurrent.ListenableFuture
import io.flutter.plugin.common.BinaryMessenger
import io.flutter.plugin.common.MethodCall
import io.flutter.plugin.common.MethodChannel

/** Music and audiobooks, also with the screen off. Android shows it on the lock screen and sends the buttons of a headset here. The queue itself is lib/sound.dart; this knows the song that plays and the next few. */
@OptIn(UnstableApi::class)
class Listening : MediaSessionService() {
    private var session: MediaSession? = null

    override fun onCreate() {
        super.onCreate()
        val p = ExoPlayer.Builder(this)
            .setAudioAttributes(AudioAttributes.Builder().setUsage(C.USAGE_MEDIA).setContentType(C.AUDIO_CONTENT_TYPE_MUSIC).build(), true)
            .setHandleAudioBecomingNoisy(true).setWakeMode(C.WAKE_MODE_NETWORK).build()
        p.addListener(object : Player.Listener {
            // Each song has its own loudness.
            override fun onMediaItemTransition(i: MediaItem?, why: Int) { p.volume = i?.mediaMetadata?.extras?.getFloat(VOLUME, 1f) ?: 1f }
        })
        val open = packageManager.getLaunchIntentForPackage(packageName)?.let { PendingIntent.getActivity(this, 0, it, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE) }
        session = MediaSession.Builder(this, Buttons(p)).setId("lectusplay-music").apply { if (open != null) setSessionActivity(open) }.build()
    }

    override fun onGetSession(who: MediaSession.ControllerInfo) = session

    /** Swiped away: the app ends, and with it the queue. */
    override fun onTaskRemoved(i: Intent?) {
        session?.player?.run { stop(); clearMediaItems() }
        stopSelf()
    }

    override fun onDestroy() {
        session?.run { player.release(); release() }
        session = null
        super.onDestroy()
    }

    /** Next and previous are always there and are for the app: only it knows the whole queue. */
    private class Buttons(p: Player) : ForwardingPlayer(p) {
        private val own = intArrayOf(COMMAND_SEEK_TO_NEXT, COMMAND_SEEK_TO_NEXT_MEDIA_ITEM, COMMAND_SEEK_TO_PREVIOUS, COMMAND_SEEK_TO_PREVIOUS_MEDIA_ITEM)
        override fun getAvailableCommands(): Player.Commands = super.getAvailableCommands().buildUpon().addAll(*own).build()
        override fun isCommandAvailable(c: Int) = c in own || super.isCommandAvailable(c)
        override fun seekToNext() = say("next")
        override fun seekToNextMediaItem() = say("next")
        override fun seekToPrevious() = say("previous")
        override fun seekToPreviousMediaItem() = say("previous")
        private fun say(what: String) { line?.invokeMethod(what, null) }
    }

    companion object {
        private const val VOLUME = "volume"
        private var line: MethodChannel? = null
        fun listen(app: Activity, m: BinaryMessenger): Remote = MethodChannel(m, "lectusplay/sound").let { line = it; Remote(app, it) }
        fun over() { line = null }

        private fun item(m: Map<String, Any?>): MediaItem {
            val picture = (m["picture"] as String).ifEmpty { null }?.let(Uri::parse)
            val about = MediaMetadata.Builder().setTitle(m["title"] as String).setArtist(m["artist"] as String).setAlbumTitle(m["album"] as String).setArtworkUri(picture)
                .setMediaType(MediaMetadata.MEDIA_TYPE_MUSIC).setExtras(android.os.Bundle().apply { putFloat(VOLUME, (m["volume"] as Number).toFloat()) }).build()
            return MediaItem.Builder().setMediaId(m["id"] as String).setUri(m["url"] as String).setMediaMetadata(about).build()
        }
    }

    /** What lib/engines/media3_sound.dart asks. As long as it is connected, Android keeps the service. */
    class Remote(private val app: Activity, private val line: MethodChannel) : MethodChannel.MethodCallHandler, Player.Listener {
        private val main = Handler(Looper.getMainLooper())
        private var coming: ListenableFuture<MediaController>? = null
        private var player: MediaController? = null

        init { line.setMethodCallHandler(this) }

        val plays get() = player?.let { it.playWhenReady && it.mediaItemCount > 0 && it.playbackState != Player.STATE_ENDED } == true

        private fun with(answer: MethodChannel.Result, what: (MediaController) -> Unit) {
            val f = coming ?: MediaController.Builder(app, SessionToken(app, ComponentName(app, Listening::class.java))).buildAsync().also { coming = it }
            f.addListener({
                val p = runCatching { f.get() }.getOrNull()
                if (p == null) { coming = null; answer.error("service", null, null); return@addListener }
                if (player !== p) { player = p; p.addListener(this) }
                what(p)
                answer.success(null)
            }, ContextCompat.getMainExecutor(app))
        }

        @Suppress("UNCHECKED_CAST")
        override fun onMethodCall(c: MethodCall, answer: MethodChannel.Result) {
            val items = { (c.argument<List<Map<String, Any?>>>("items")!!).map(::item) }
            when (c.method) {
                "open" -> with(answer) { p ->
                    p.setMediaItems(items(), 0, c.argument<Number>("from")!!.toLong())
                    p.playWhenReady = c.argument<Boolean>("on")!!
                    p.prepare()
                    main.removeCallbacks(tick); main.post(tick)
                }
                "follow" -> with(answer) { p -> follow(p, c.argument<String>("now")!!, items()) }
                "run" -> with(answer) { p -> if (c.arguments as Boolean) { if (p.playbackState == Player.STATE_ENDED) p.seekToDefaultPosition(0); p.prepare(); p.play() } else p.pause() }
                "seek" -> with(answer) { it.seekTo((c.arguments as Number).toLong()) }
                "speed" -> with(answer) { it.setPlaybackSpeed((c.arguments as Number).toFloat()) }
                "stop" -> { main.removeCallbacks(tick); player?.run { stop(); clearMediaItems() }; answer.success(null) }
                else -> answer.notImplemented()
            }
        }

        /** Only what is really different is changed: the next song may be loaded already. */
        private fun follow(p: MediaController, now: String, l: List<MediaItem>) {
            if (p.currentMediaItem?.mediaId != now) return
            if (p.currentMediaItemIndex > 0) p.removeMediaItems(0, p.currentMediaItemIndex)
            val same = l.indices.takeWhile { it + 1 < p.mediaItemCount && p.getMediaItemAt(it + 1).mediaId == l[it].mediaId }.size
            if (same + 1 < p.mediaItemCount) p.removeMediaItems(same + 1, p.mediaItemCount)
            if (same < l.size) p.addMediaItems(l.drop(same))
        }

        private val tick = object : Runnable {
            override fun run() {
                val p = player ?: return
                if (p.isPlaying) at(p)
                main.postDelayed(this, 500)
            }
        }
        private fun at(p: Player) = say("at", mapOf("at" to p.currentPosition, "length" to p.duration.coerceAtLeast(0), "id" to p.currentMediaItem?.mediaId))
        private fun say(what: String, more: Any?) = line.invokeMethod(what, more)

        override fun onPlayWhenReadyChanged(on: Boolean, why: Int) = say("runs", on)
        override fun onMediaItemTransition(i: MediaItem?, why: Int) { if (why == Player.MEDIA_ITEM_TRANSITION_REASON_AUTO && i != null) say("went", i.mediaId) }
        override fun onPlaybackStateChanged(s: Int) { if (s == Player.STATE_ENDED && player?.mediaItemCount != 0) say("ended", null) }
        override fun onPlayerError(e: PlaybackException) = say("failed", mapOf("id" to player?.currentMediaItem?.mediaId, "code" to e.errorCode))
        override fun onPositionDiscontinuity(a: Player.PositionInfo, b: Player.PositionInfo, why: Int) { if (why == Player.DISCONTINUITY_REASON_SEEK) player?.let(::at) }

        fun free() {
            main.removeCallbacks(tick)
            line.setMethodCallHandler(null)
            over()
            player?.run { removeListener(this@Remote); stop(); clearMediaItems() }
            coming?.let(MediaController::releaseFuture)
            player = null; coming = null
        }
    }
}
