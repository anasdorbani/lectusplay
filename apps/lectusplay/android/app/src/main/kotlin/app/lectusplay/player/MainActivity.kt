package app.lectusplay.player

import android.app.PendingIntent
import android.app.PictureInPictureParams
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.PackageInstaller
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.provider.Settings
import android.util.Rational
import androidx.annotation.OptIn
import androidx.media3.common.util.UnstableApi
import io.flutter.embedding.android.FlutterActivity
import io.flutter.embedding.engine.FlutterEngine
import io.flutter.plugin.common.MethodChannel
import java.io.File

@OptIn(UnstableApi::class)
class MainActivity : FlutterActivity() {
    private var float: MethodChannel? = null
    private var players: Players? = null
    private var sound: Listening.Remote? = null
    private var watch: MethodChannel? = null

    override fun configureFlutterEngine(flutterEngine: FlutterEngine) {
        super.configureFlutterEngine(flutterEngine)
        volumeControlStream = android.media.AudioManager.STREAM_MUSIC // the volume keys and a headset always change what is heard here, never the ringing
        players = Players(this, flutterEngine)
        val m = flutterEngine.dartExecutor.binaryMessenger
        sound = Listening.listen(this, m)
        Recording.listen(this, m)
        HomeHere.listen(this, m)
        Loading.listen(this, m)
        Keeping.listen(this, m)
        watch = Watch.listen(this, m)
        MethodChannel(m, "lectusplay/install").setMethodCallHandler { c, r ->
            when (c.method) {
                "store" -> r.success(fromStore())
                "install" -> install(File(c.arguments as String), r)
                "web" -> r.success(runCatching { startActivity(android.content.Intent(android.content.Intent.ACTION_VIEW, android.net.Uri.parse(c.arguments as String))) }.isSuccess) // lib/outside.dart
                else -> r.notImplemented()
            }
        }
        float = MethodChannel(m, "lectusplay/float").also {
            it.setMethodCallHandler { c, r ->
                when (c.method) {
                    "can" -> r.success(canFloat())
                    "float" -> r.success(canFloat() && Build.VERSION.SDK_INT >= 26 && enterPictureInPictureMode(PictureInPictureParams.Builder().setAspectRatio(Rational(16, 9)).build()))
                    else -> r.notImplemented()
                }
            }
        }
    }

    @Deprecated("Deprecated in Java")
    override fun onActivityResult(asked: Int, result: Int, data: Intent?) {
        super.onActivityResult(asked, result, data)
        if (asked == Keeping.ASKED) Keeping.chosen(this, result == RESULT_OK, data?.data)
    }

    override fun cleanUpFlutterEngine(flutterEngine: FlutterEngine) {
        players?.free()
        players = null
        sound?.free()
        sound = null
        Watch.free(watch)
        watch = null
        super.cleanUpFlutterEngine(flutterEngine)
    }

    /** Back on the first page leaves the app, but music goes on: the page only steps behind. */
    override fun popSystemNavigator(): Boolean = sound?.plays == true && moveTaskToBack(true)

    private fun canFloat() = Build.VERSION.SDK_INT >= 26 && packageManager.hasSystemFeature(PackageManager.FEATURE_PICTURE_IN_PICTURE)

    override fun onPictureInPictureModeChanged(on: Boolean, config: android.content.res.Configuration) {
        super.onPictureInPictureModeChanged(on, config)
        float?.invokeMethod("changed", on)
    }

    @Suppress("DEPRECATION")
    private fun fromStore(): Boolean {
        val by = if (Build.VERSION.SDK_INT >= 30) packageManager.getInstallSourceInfo(packageName).installingPackageName else packageManager.getInstallerPackageName(packageName)
        return by == "com.android.vending" || by == "com.amazon.venezia"
    }

    /** The system asks once more where it has to, and refuses a file that is not signed like this app. */
    private fun install(apk: File, answer: MethodChannel.Result) {
        if (Build.VERSION.SDK_INT >= 26 && !packageManager.canRequestPackageInstalls()) {
            startActivity(Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:$packageName")))
            answer.error("allow", "Turn on LectusPlay here, then press Update again", null)
            return
        }
        val done = "$packageName.INSTALLED"
        val hear = object : BroadcastReceiver() {
            @Suppress("DEPRECATION")
            override fun onReceive(c: Context, i: Intent) {
                val s = i.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE)
                if (s == PackageInstaller.STATUS_PENDING_USER_ACTION) { startActivity(i.getParcelableExtra(Intent.EXTRA_INTENT)); return }
                applicationContext.unregisterReceiver(this)
                if (s == PackageInstaller.STATUS_SUCCESS) answer.success(null) else answer.error("failed", if (s == PackageInstaller.STATUS_FAILURE_ABORTED) "The update was cancelled" else "The new version could not be installed", null)
            }
        }
        if (Build.VERSION.SDK_INT >= 33) applicationContext.registerReceiver(hear, IntentFilter(done), Context.RECEIVER_NOT_EXPORTED)
        else @Suppress("UnspecifiedRegisterReceiverFlag") applicationContext.registerReceiver(hear, IntentFilter(done))
        Thread {
            try {
                val all = packageManager.packageInstaller
                val p = PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL).apply { setAppPackageName(packageName); if (Build.VERSION.SDK_INT >= 31) setRequireUserAction(PackageInstaller.SessionParams.USER_ACTION_NOT_REQUIRED) }
                val id = all.createSession(p)
                all.openSession(id).use { s ->
                    s.openWrite("lectusplay", 0, apk.length()).use { o -> apk.inputStream().use { it.copyTo(o) }; s.fsync(o) }
                    s.commit(PendingIntent.getBroadcast(this, id, Intent(done).setPackage(packageName), PendingIntent.FLAG_UPDATE_CURRENT or if (Build.VERSION.SDK_INT >= 31) PendingIntent.FLAG_MUTABLE else 0).intentSender)
                }
            } catch (e: Exception) {
                runOnUiThread { applicationContext.unregisterReceiver(hear); answer.error("failed", "The new version could not be installed", null) }
            }
        }.start()
    }
}
