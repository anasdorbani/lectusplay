package app.lectusplay.player_test

import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioTrack
import android.media.MediaPlayer
import android.os.Handler
import android.os.Looper
import io.flutter.embedding.android.FlutterActivity
import io.flutter.embedding.engine.FlutterEngine
import io.flutter.plugin.common.MethodChannel
import kotlin.concurrent.thread

/** Two controls without media_kit: a bare AudioTrack, and Android's own player. If their clocks stand still too, the device has no working sound output (TV off). */
class MainActivity : FlutterActivity() {
    private var film: MediaPlayer? = null

    override fun configureFlutterEngine(engine: FlutterEngine) {
        super.configureFlutterEngine(engine)
        MethodChannel(engine.dartExecutor.binaryMessenger, "control").setMethodCallHandler { call, result ->
            val main = Handler(Looper.getMainLooper())
            val track = AudioTrack.Builder()
                .setAudioAttributes(AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA).build())
                .setAudioFormat(AudioFormat.Builder().setSampleRate(48000).setEncoding(AudioFormat.ENCODING_PCM_16BIT).setChannelMask(AudioFormat.CHANNEL_OUT_STEREO).build())
                .setBufferSizeInBytes(96000).build()
            var on = true
            thread { track.play(); val quiet = ShortArray(9600); while (on) if (track.write(quiet, 0, quiet.size) <= 0) Thread.sleep(20) }
            var state = "never ready"
            film = MediaPlayer().apply {
                setDataSource(call.arguments as String)
                setOnPreparedListener { it.start(); state = "started" }
                setOnErrorListener { _, a, b -> state = "error $a $b"; true }
                prepareAsync()
            }
            main.postDelayed({
                val head = track.playbackHeadPosition / 48
                on = false
                val at = if (state == "started") "${film?.currentPosition} ms" else state
                film?.release(); film = null; track.pause(); track.flush()
                result.success("AudioTrack played $head ms, MediaPlayer at $at")
            }, 5000)
        }
    }
}
