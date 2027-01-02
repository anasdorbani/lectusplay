package app.lectusplay.player

import android.app.Activity
import android.content.Context
import android.graphics.Bitmap
import android.media.MediaFormat
import android.net.Uri
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.view.WindowManager
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.ColorInfo
import androidx.media3.common.Format
import androidx.media3.common.ForwardingPlayer
import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import androidx.media3.common.MimeTypes
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.common.TrackSelectionOverride
import androidx.media3.common.Tracks
import androidx.media3.common.VideoSize
import androidx.media3.common.text.Cue
import androidx.media3.common.text.CueGroup
import androidx.media3.common.util.UnstableApi
import androidx.media3.datasource.DefaultDataSource
import androidx.media3.datasource.okhttp.OkHttpDataSource
import androidx.media3.exoplayer.DefaultLoadControl
import androidx.media3.exoplayer.DefaultRenderersFactory
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.ForwardingRenderer
import androidx.media3.exoplayer.Renderer
import androidx.media3.exoplayer.analytics.AnalyticsListener
import androidx.media3.exoplayer.audio.AudioSink
import androidx.media3.exoplayer.audio.ForwardingAudioSink
import androidx.media3.exoplayer.mediacodec.MediaCodecSelector
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory
import androidx.media3.exoplayer.text.TextOutput
import androidx.media3.exoplayer.video.MediaCodecVideoRenderer
import androidx.media3.exoplayer.video.VideoRendererEventListener
import androidx.media3.extractor.DefaultExtractorsFactory
import androidx.media3.extractor.ts.DefaultTsPayloadReaderFactory
import androidx.media3.session.MediaSession
import io.flutter.embedding.engine.FlutterEngine
import io.flutter.plugin.common.MethodCall
import io.flutter.plugin.common.MethodChannel
import io.flutter.view.TextureRegistry
import okhttp3.Call
import okhttp3.EventListener
import okhttp3.OkHttpClient
import java.io.ByteArrayOutputStream
import java.io.File
import java.util.Collections
import java.util.concurrent.TimeUnit

/** The players that lib/engines/media3.dart asks for, by number. Trying again and all words are done there. */
@UnstableApi
class Players(private val app: Activity, private val engine: FlutterEngine) : MethodChannel.MethodCallHandler {
    private val channel = MethodChannel(engine.dartExecutor.binaryMessenger, "lectusplay/player").also { it.setMethodCallHandler(this) }
    private val all = HashMap<Int, OnePlayer>()

    override fun onMethodCall(c: MethodCall, answer: MethodChannel.Result) {
        val id = c.argument<Int>("id")!!
        val p = all[id]
        when (c.method) {
            "make" -> {
                val made = OnePlayer(app, engine.renderer.createSurfaceProducer()) { what, more -> channel.invokeMethod(what, more + ("id" to id)) }
                all[id] = made
                answer.success(made.texture)
            }
            "open" -> { p?.open(c); answer.success(null) }
            "stop" -> if (p == null) answer.success(null) else p.stop { answer.success(null) }
            "run" -> { p?.run(c.argument<Boolean>("on")!!); answer.success(null) }
            "seek" -> { p?.player?.seekTo(c.argument<Number>("to")!!.toLong()); answer.success(null) }
            "volume" -> { p?.loud(c.argument<Double>("v")!!, c.argument<Int>("gain") ?: 0); answer.success(null) }
            "speed" -> { p?.player?.setPlaybackSpeed(c.argument<Double>("v")!!.toFloat()); answer.success(null) }
            "sound" -> { p?.choose(C.TRACK_TYPE_AUDIO, c.argument("key")); answer.success(null) }
            "subtitle" -> { p?.choose(C.TRACK_TYPE_TEXT, c.argument("key")); answer.success(null) }
            "quality" -> { p?.choose(C.TRACK_TYPE_VIDEO, c.argument("key")); answer.success(null) }
            "delay" -> { p?.delays?.set(c.argument<Number>("sound")!!.toLong(), c.argument<Number>("words")!!.toLong()); answer.success(null) }
            "free" -> { all.remove(id)?.free(); answer.success(null) }
            else -> answer.notImplemented()
        }
    }

    fun free() {
        channel.setMethodCallHandler(null)
        all.values.forEach { it.free() }
        all.clear()
    }
}

@UnstableApi
private class OnePlayer(private val app: Activity, private val picture: TextureRegistry.SurfaceProducer, private val tell: (String, Map<String, Any?>) -> Unit) : Player.Listener {
    private val main = Handler(Looper.getMainLooper())
    private val reading = Reading()
    private val calls = Collections.synchronizedSet(HashSet<Call>())
    private val http = OkHttpClient.Builder().connectTimeout(12, TimeUnit.SECONDS).readTimeout(20, TimeUnit.SECONDS).eventListener(object : EventListener() {
        override fun callStart(call: Call) { calls += call }
        override fun callEnd(call: Call) { calls -= call }
        override fun callFailed(call: Call, ioe: java.io.IOException) { calls -= call }
    }).build()
    val player: ExoPlayer
    private val session: MediaSession
    private var opened: MethodCall? = null
    private var asList = false
    private var looked = 0L
    private var gone = false
    private var decoder = ""
    val delays = Delays()
    val texture get() = picture.id()

    init {
        player = ExoPlayer.Builder(app, Renderers(app, delays))
            .setLoadControl(DefaultLoadControl.Builder().setTargetBufferBytes(64 shl 20).setBufferDurationsMs(120_000, 180_000, 900, 2500).build())
            .setAudioAttributes(AudioAttributes.Builder().setUsage(C.USAGE_MEDIA).setContentType(C.AUDIO_CONTENT_TYPE_MOVIE).build(), true)
            .setHandleAudioBecomingNoisy(true).setWakeMode(C.WAKE_MODE_NETWORK).setSeekBackIncrementMs(10_000).setSeekForwardIncrementMs(10_000).build()
        player.addListener(this)
        player.addAnalyticsListener(object : AnalyticsListener {
            override fun onVideoDecoderInitialized(t: AnalyticsListener.EventTime, name: String, at: Long, took: Long) { decoder = name; facts() }
        })
        picture.setSize(1920, 1080)
        picture.setCallback(object : TextureRegistry.SurfaceProducer.Callback {
            override fun onSurfaceAvailable() { if (!gone) player.setVideoSurface(picture.surface) }
            override fun onSurfaceCleanup() { if (!gone) player.setVideoSurface(null) }
        })
        player.setVideoSurface(picture.surface)
        session = MediaSession.Builder(app, Buttons(player)).setId("lectusplay-$texture").build()
    }

    /** The buttons of a headset, of the keyboard and of a watch are for the app (lib/keys.dart): only it knows the next episode or channel, and who watches along. */
    private inner class Buttons(p: Player) : ForwardingPlayer(p) {
        private val own = intArrayOf(COMMAND_SEEK_TO_NEXT, COMMAND_SEEK_TO_NEXT_MEDIA_ITEM, COMMAND_SEEK_TO_PREVIOUS, COMMAND_SEEK_TO_PREVIOUS_MEDIA_ITEM)
        override fun getAvailableCommands(): Player.Commands = super.getAvailableCommands().buildUpon().addAll(*own).build()
        override fun isCommandAvailable(c: Int) = c in own || super.isCommandAvailable(c)
        override fun play() = say("key", mapOf("what" to "run", "on" to true))
        override fun pause() = say("key", mapOf("what" to "run", "on" to false))
        override fun setPlayWhenReady(on: Boolean) = if (on) play() else pause()
        override fun seekToNext() = say("key", mapOf("what" to "next"))
        override fun seekToNextMediaItem() = seekToNext()
        override fun seekToPrevious() = say("key", mapOf("what" to "previous"))
        override fun seekToPreviousMediaItem() = seekToPrevious()
    }

    /** Louder than it comes, in decibels: a player only goes down by itself, so Android's own effect does the rest. */
    private var louder: android.media.audiofx.LoudnessEnhancer? = null
    private var louderFor = 0
    private var gain = 0
    fun loud(volume: Double, by: Int) {
        gain = by
        player.volume = (volume * if (by < 0) Math.pow(10.0, by / 20.0) else 1.0).toFloat()
        lift()
    }
    private fun lift() {
        val id = player.audioSessionId
        if (louder != null && (louderFor != id || gain <= 0)) { louder?.release(); louder = null }
        if (gain <= 0 || id == C.AUDIO_SESSION_ID_UNSET) return
        try { (louder ?: android.media.audiofx.LoudnessEnhancer(id).also { louder = it; louderFor = id }).run { setTargetGain(gain * 100); enabled = true } } catch (e: RuntimeException) { louder = null } // not every device has it
    }
    override fun onAudioSessionIdChanged(id: Int) = lift()

    fun open(c: MethodCall) {
        opened = c
        asList = false
        val b = player.trackSelectionParameters.buildUpon().clearOverrides()
        val words = c.argument<String>("subtitleLanguage")!!
        b.setPreferredAudioLanguage(c.argument<String>("soundLanguage")!!.ifEmpty { null })
        b.setTrackTypeDisabled(C.TRACK_TYPE_TEXT, words.isEmpty()).setPreferredTextLanguage(words.ifEmpty { null })
        player.trackSelectionParameters = b.build()
        loud(c.argument<Double>("volume")!!, c.argument<Int>("gain") ?: 0)
        player.setPlaybackSpeed(c.argument<Double>("speed")!!.toFloat())
        delays.set((c.argument<Number>("soundDelay") ?: 0).toLong(), (c.argument<Number>("wordsDelay") ?: 0).toLong())
        decoder = ""
        reading.chapters = if (c.argument<Boolean>("live")!!) null else Chapters { l -> main.post { if (opened === c) say("chapters", mapOf("all" to l.map { mapOf("at" to it.at, "name" to it.name) })) } }
        start(listKind(c.argument<String>("url")!!), c.argument<Boolean>("on")!!)
    }

    private fun start(list: String?, on: Boolean) {
        val c = opened ?: return
        val live = c.argument<Boolean>("live")!!
        val from = c.argument<Number>("from")!!.toLong()
        val headers = c.argument<Map<String, String>>("headers")!!
        val f = DefaultDataSource.Factory(app, OkHttpDataSource.Factory(http).setUserAgent(headers["User-Agent"] ?: "LectusPlay").setDefaultRequestProperties(headers - "User-Agent"))
        // A film that was taken along is a path, and may have any sign in it.
        val at = c.argument<String>("url")!!.let { if (it.startsWith("/") || it.startsWith("file:/")) Uri.fromFile(File(it.removePrefix("file:"))) else Uri.parse(it) }
        val how = DefaultExtractorsFactory().setConstantBitrateSeekingEnabled(true)
            .setTsExtractorFlags(DefaultTsPayloadReaderFactory.FLAG_ALLOW_NON_IDR_KEYFRAMES or DefaultTsPayloadReaderFactory.FLAG_DETECT_ACCESS_UNITS)
        val what = MediaItem.Builder().setUri(at).setMimeType(list)
            .setMediaMetadata(MediaMetadata.Builder().setTitle(c.argument<String>("title")).setArtist(c.argument<String>("note")).build()).build()
        // Few tries here: the Dart side closes everything first, and then tries again.
        val source = DefaultMediaSourceFactory(reading.of(f), Ends(how)).setLoadErrorHandlingPolicy(Patience).createMediaSource(what)
        if (live || from <= 0) player.setMediaSource(source) else player.setMediaSource(source, from)
        player.playWhenReady = on
        player.prepare()
        looked = System.nanoTime()
        reading.take()
        reading.any = false
        main.removeCallbacks(tick)
        main.removeCallbacks(waiting)
        main.postDelayed(tick, 250)
    }

    /** Answers when the last connection is closed, however the service behaves. */
    fun stop(done: () -> Unit) {
        main.removeCallbacks(tick)
        main.removeCallbacks(waiting)
        opened = null
        player.stop()
        player.clearMediaItems()
        cut()
        val until = System.nanoTime() + 5_000_000_000
        val look = object : Runnable {
            override fun run() {
                if (reading.busy && System.nanoTime() < until) { cut(); main.postDelayed(this, 10); return }
                Thread { http.connectionPool.evictAll(); main.post(done) }.start()
            }
        }
        main.post(look)
    }

    private fun cut() { synchronized(calls) { calls.toList() }.forEach { it.cancel() } }

    fun free() {
        louder?.release(); louder = null
        if (gone) return
        gone = true
        main.removeCallbacksAndMessages(null)
        awake(false)
        session.release()
        player.release()
        cut()
        picture.release()
        Thread { http.connectionPool.evictAll(); http.dispatcher.executorService.shutdown() }.start()
    }

    fun run(on: Boolean) { player.playWhenReady = on }

    fun choose(type: Int, key: String?) {
        val b = player.trackSelectionParameters.buildUpon().clearOverridesOfType(type).setTrackTypeDisabled(type, type == C.TRACK_TYPE_TEXT && key == null)
        val at = key?.split(":")?.map { it.toInt() }
        if (at != null) player.currentTracks.groups.getOrNull(at[0])?.let { b.setOverrideForType(TrackSelectionOverride(it.mediaTrackGroup, at[1])) }
        player.trackSelectionParameters = b.build()
    }

    private fun awake(on: Boolean) = if (on) app.window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON) else app.window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)

    private val tick = object : Runnable {
        override fun run() {
            val now = System.nanoTime()
            val bits = reading.take() * 8_000_000_000 / (now - looked).coerceAtLeast(1)
            looked = now
            say("tick", mapOf("position" to player.currentPosition, "length" to player.duration.let { if (it == C.TIME_UNSET) 0L else it }, "ahead" to player.totalBufferedDuration, "back" to (if (player.isCurrentMediaItemLive && player.isCurrentMediaItemSeekable) player.currentPosition.coerceAtLeast(0) else 0L), "bits" to bits, "dropped" to (player.videoDecoderCounters?.run { ensureUpdated(); droppedBufferCount } ?: 0)))
            main.postDelayed(this, 250)
        }
    }

    /** A moment without a picture is no news. */
    private val waiting = Runnable { say("waits", mapOf("on" to true)) }

    private fun say(what: String, more: Map<String, Any?> = emptyMap()) { if (!gone && opened != null) tell(what, more) }

    // ---- what the player says
    override fun onPlaybackStateChanged(s: Int) {
        if (s == Player.STATE_READY && !player.currentTracks.isTypeSelected(C.TRACK_TYPE_VIDEO)) say("picture")            // radio
        main.removeCallbacks(waiting)
        if (s == Player.STATE_BUFFERING) main.postDelayed(waiting, 250) else if (s == Player.STATE_READY) say("waits", mapOf("on" to false))
        if (s == Player.STATE_ENDED) say("ended")
        screen()
    }

    override fun onRenderedFirstFrame() { say("picture") }
    override fun onPlayWhenReadyChanged(on: Boolean, why: Int) { say("on", mapOf("on" to on)); screen() }
    private fun screen() = awake(player.playWhenReady && (player.playbackState == Player.STATE_BUFFERING || player.playbackState == Player.STATE_READY))
    override fun onVideoSizeChanged(v: VideoSize) = facts()

    private fun facts() {
        val v = player.videoSize
        val f = player.videoFormat
        say("facts", mapOf("width" to v.width * v.pixelWidthHeightRatio.toDouble(), "height" to v.height, "frames" to (f?.frameRate?.takeIf { it > 0 } ?: 0f).toDouble(),
            "picture" to (f?.sampleMimeType ?: ""), "sound" to (player.audioFormat?.sampleMimeType ?: ""), "decoder" to decoder))
    }

    override fun onTracksChanged(t: Tracks) {
        fun list(type: Int) = t.groups.flatMapIndexed { g, group ->
            if (group.type != type) emptyList() else (0 until group.length).filter { group.isTrackSupported(it, true) }.map { i ->
                val f = group.getTrackFormat(i)
                mapOf("key" to "$g:$i", "language" to (f.language?.takeIf { it != "und" } ?: ""), "title" to (f.label ?: ""), "channels" to f.channelCount.coerceAtLeast(0), "high" to f.height.coerceAtLeast(0), "bits" to f.bitrate.coerceAtLeast(0), "on" to group.isTrackSelected(i))
            }
        }
        say("tracks", mapOf("sounds" to list(C.TRACK_TYPE_AUDIO), "subtitles" to list(C.TRACK_TYPE_TEXT), "pictures" to list(C.TRACK_TYPE_VIDEO), "mute" to (t.containsType(C.TRACK_TYPE_AUDIO) && !t.isTypeSupported(C.TRACK_TYPE_AUDIO, true))))
        main.postDelayed({ facts() }, 600)                       // the formats are known a little later
    }

    override fun onCues(g: CueGroup) {
        val pictures = g.cues.mapNotNull { c -> c.bitmap?.let { placed(c, it) } }
        // Signs and songs often stand at the top, so as not to mix with what is said.
        val (above, below) = g.cues.filter { !it.text.isNullOrBlank() }.partition { it.line != Cue.DIMEN_UNSET && it.lineType == Cue.LINE_TYPE_FRACTION && it.line < .4f }
        fun words(l: List<Cue>) = l.joinToString("\n") { it.text.toString().trim() }
        say("words", mapOf("text" to words(below), "above" to words(above), "pictures" to pictures))
    }

    /** Subtitles that are pictures, with their place as parts of the film's width and height. */
    private fun placed(c: Cue, b: Bitmap): Map<String, Any> {
        val v = player.videoSize
        val w = if (c.size == Cue.DIMEN_UNSET) .6f else c.size
        val h = if (c.bitmapHeight == Cue.DIMEN_UNSET) w * b.height / b.width * v.width / v.height.coerceAtLeast(1) else c.bitmapHeight
        fun part(anchor: Int) = when (anchor) { Cue.ANCHOR_TYPE_MIDDLE -> .5f; Cue.ANCHOR_TYPE_END -> 1f; else -> 0f }
        val x = if (c.position == Cue.DIMEN_UNSET) .5f - w / 2 else c.position - w * part(c.positionAnchor)
        val y = if (c.line == Cue.DIMEN_UNSET) .95f - h else c.line - h * part(c.lineAnchor)
        val png = ByteArrayOutputStream().also { b.compress(Bitmap.CompressFormat.PNG, 100, it) }.toByteArray()
        return mapOf("png" to png, "x" to x.toDouble(), "y" to y.toDouble(), "w" to w.toDouble(), "h" to h.toDouble())
    }

    override fun onPlayerError(e: PlaybackException) {
        if (opened == null) return
        if (e.errorCode == PlaybackException.ERROR_CODE_BEHIND_LIVE_WINDOW) { player.seekToDefaultPosition(); player.prepare(); return }
        // Some services answer with a list where a plain stream was asked for.
        if (e.errorCode == PlaybackException.ERROR_CODE_PARSING_CONTAINER_UNSUPPORTED && !asList && reading.any && opened?.argument<Boolean>("live") == true) { asList = true; start(MimeTypes.APPLICATION_M3U8, player.playWhenReady); return }
        val t = Trouble.of(e, reading.any)
        say("lost", mapOf("code" to t.code, "strange" to t.strange))
    }
}

/** How much later sound and subtitles come than the picture, in microseconds. Read by the threads of the player. */
class Delays {
    @Volatile var sound = 0L
        private set
    @Volatile var words = 0L
        private set
    fun set(sound: Long, words: Long) { this.sound = sound * 1000; this.words = words * 1000 }
}

/** Only what the phone itself decodes: no FFmpeg. A texture shows ordinary colours, so the decoder is asked to turn HDR into them. */
@UnstableApi
private class Renderers(app: Context, private val delays: Delays) : DefaultRenderersFactory(app) {
    init { setEnableDecoderFallback(true); setExtensionRendererMode(EXTENSION_RENDERER_MODE_OFF) }

    // Sound later is the same as picture earlier.
    override fun buildAudioSink(c: Context, floats: Boolean, params: Boolean): AudioSink? = super.buildAudioSink(c, floats, params)?.let {
        object : ForwardingAudioSink(it) {
            override fun getCurrentPositionUs(ended: Boolean) = super.getCurrentPositionUs(ended).let { t -> if (t == AudioSink.CURRENT_POSITION_NOT_SET) t else t + delays.sound }
        }
    }

    override fun buildTextRenderers(c: Context, to: TextOutput, on: Looper, mode: Int, out: ArrayList<Renderer>) {
        val made = ArrayList<Renderer>()
        super.buildTextRenderers(c, to, on, mode, made)
        made.mapTo(out) { object : ForwardingRenderer(it) { override fun render(at: Long, now: Long) = super.render((at - delays.words).coerceAtLeast(0), now) } }
    }

    override fun buildVideoRenderers(context: Context, mode: Int, selector: MediaCodecSelector, fallback: Boolean, handler: Handler, hears: VideoRendererEventListener, joining: Long, out: ArrayList<Renderer>) {
        out += Video(MediaCodecVideoRenderer.Builder(context).setCodecAdapterFactory(codecAdapterFactory).setMediaCodecSelector(selector).setAllowedJoiningTimeMs(joining)
            .setEnableDecoderFallback(fallback).setEventHandler(handler).setEventListener(hears).setMaxDroppedFramesToNotify(MAX_DROPPED_VIDEO_FRAME_COUNT_TO_NOTIFY))
    }

    private class Video(b: Builder) : MediaCodecVideoRenderer(b) {
        override fun getMediaFormat(f: Format, mime: String, most: CodecMaxValues, rate: Float, plain: Boolean, tunnel: Int): MediaFormat =
            super.getMediaFormat(f, mime, most, rate, plain, tunnel).also { if (Build.VERSION.SDK_INT >= 31 && ColorInfo.isTransferHdr(f.colorInfo)) it.setInteger(MediaFormat.KEY_COLOR_TRANSFER_REQUEST, MediaFormat.COLOR_TRANSFER_SDR_VIDEO) }
    }
}
