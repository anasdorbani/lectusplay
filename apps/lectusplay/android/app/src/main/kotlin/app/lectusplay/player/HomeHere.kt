package app.lectusplay.player

import android.app.Activity
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.content.pm.ServiceInfo
import android.net.wifi.WifiManager
import android.os.Build
import android.os.IBinder
import android.os.PowerManager
import io.flutter.plugin.common.BinaryMessenger
import io.flutter.plugin.common.MethodChannel

/** Keeps the app at work while this phone is the home of the others (lib/home.dart). The server itself runs in the Rust part of the app. */
class HomeHere : Service() {
    private var awake: PowerManager.WakeLock? = null
    private var wifi: WifiManager.WifiLock? = null

    override fun onBind(i: Intent?): IBinder? = null

    override fun onStartCommand(i: Intent?, flags: Int, id: Int): Int {
        if (Build.VERSION.SDK_INT >= 26) getSystemService(NotificationManager::class.java).createNotificationChannel(NotificationChannel("home", "Home for your devices", NotificationManager.IMPORTANCE_LOW).apply { setShowBadge(false) })
        @Suppress("DEPRECATION")
        val b = if (Build.VERSION.SDK_INT >= 26) Notification.Builder(this, "home") else Notification.Builder(this).setPriority(Notification.PRIORITY_LOW)
        val open = PendingIntent.getActivity(this, 0, packageManager.getLaunchIntentForPackage(packageName), PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
        val n = b.setSmallIcon(android.R.drawable.stat_notify_sync_noanim).setContentTitle("Your devices stay in step").setContentText("LectusPlay is the home on this device").setContentIntent(open).setOngoing(true).setShowWhen(false).build()
        if (Build.VERSION.SDK_INT >= 29) startForeground(2, n, ServiceInfo.FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE) else startForeground(2, n)
        // Without these the others get no answer while the screen is off.
        @Suppress("WakelockTimeout")
        if (awake == null) awake = getSystemService(PowerManager::class.java).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "LectusPlay:home").apply { acquire() }
        @Suppress("DEPRECATION")
        if (wifi == null) wifi = (applicationContext.getSystemService(Context.WIFI_SERVICE) as? WifiManager)?.createWifiLock(WifiManager.WIFI_MODE_FULL_HIGH_PERF, "LectusPlay:home")?.apply { setReferenceCounted(false); acquire() }
        // The server is in this process: when the system ends that, it comes back with the app.
        return START_NOT_STICKY
    }

    override fun onDestroy() {
        awake?.let { if (it.isHeld) it.release() }
        wifi?.let { if (it.isHeld) it.release() }
        super.onDestroy()
    }

    companion object {
        fun listen(app: Activity, m: BinaryMessenger) = MethodChannel(m, "lectusplay/home").setMethodCallHandler { c, r ->
            val i = Intent(app, HomeHere::class.java)
            when (c.method) {
                "on" -> {
                    // Only when somebody just switched it on. It works without the notification too.
                    if (c.arguments == true && Build.VERSION.SDK_INT >= 33 && app.checkSelfPermission("android.permission.POST_NOTIFICATIONS") != PackageManager.PERMISSION_GRANTED) app.requestPermissions(arrayOf("android.permission.POST_NOTIFICATIONS"), 8)
                    // The system refuses it while the app is not in front: lib/home.dart asks again when it is.
                    r.success(runCatching { if (Build.VERSION.SDK_INT >= 26) app.startForegroundService(i) else app.startService(i) }.isSuccess)
                }
                "off" -> r.success(app.stopService(i))
                else -> r.notImplemented()
            }
        }
    }
}
