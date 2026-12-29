package app.lectusplay.player

import android.app.Activity
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Intent
import android.content.pm.PackageManager
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder
import android.os.PowerManager
import io.flutter.plugin.common.BinaryMessenger
import io.flutter.plugin.common.MethodChannel

/** Keeps the app at work while lib/record.dart records, also when another app is in front. Recording itself is not done here. */
class Recording : Service() {
    private var lock: PowerManager.WakeLock? = null

    override fun onBind(i: Intent?): IBinder? = null

    override fun onStartCommand(i: Intent?, flags: Int, id: Int): Int {
        val m = getSystemService(NotificationManager::class.java)
        if (Build.VERSION.SDK_INT >= 26) m.createNotificationChannel(NotificationChannel("recording", "Recording", NotificationManager.IMPORTANCE_LOW))
        @Suppress("DEPRECATION")
        val b = if (Build.VERSION.SDK_INT >= 26) Notification.Builder(this, "recording") else Notification.Builder(this)
        val open = PendingIntent.getActivity(this, 0, packageManager.getLaunchIntentForPackage(packageName), PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
        val n = b.setSmallIcon(android.R.drawable.ic_media_play).setContentTitle(i?.getStringExtra("title") ?: "LectusPlay").setContentText("Recording").setContentIntent(open).setOngoing(true).build()
        if (Build.VERSION.SDK_INT >= 29) startForeground(1, n, ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC) else startForeground(1, n)
        if (lock == null) lock = getSystemService(PowerManager::class.java).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "LectusPlay:recording").apply { acquire(6 * 3600 * 1000L) }
        return START_NOT_STICKY
    }

    override fun onDestroy() {
        lock?.let { if (it.isHeld) it.release() }
        super.onDestroy()
    }

    companion object {
        fun listen(app: Activity, m: BinaryMessenger) = MethodChannel(m, "lectusplay/record").setMethodCallHandler { c, r ->
            val i = Intent(app, Recording::class.java)
            when (c.method) {
                "on" -> {
                    if (Build.VERSION.SDK_INT >= 33 && app.checkSelfPermission("android.permission.POST_NOTIFICATIONS") != PackageManager.PERMISSION_GRANTED) app.requestPermissions(arrayOf("android.permission.POST_NOTIFICATIONS"), 7)
                    // The system refuses it while the app is not in front: then it records for as long as it may.
                    r.success(runCatching { i.putExtra("title", c.arguments as? String); if (Build.VERSION.SDK_INT >= 26) app.startForegroundService(i) else app.startService(i) }.isSuccess)
                }
                "off" -> r.success(app.stopService(i))
                else -> r.notImplemented()
            }
        }
    }
}
