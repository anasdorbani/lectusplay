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
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.os.Build
import android.os.IBinder
import android.os.PowerManager
import io.flutter.plugin.common.BinaryMessenger
import io.flutter.plugin.common.MethodChannel

/** Keeps the app at work while films come (lib/loads_net.dart), also when another app is in front, and says which network there is. Fetching itself is not done here. */
class Loading : Service() {
    private var lock: PowerManager.WakeLock? = null

    override fun onBind(i: Intent?): IBinder? = null

    override fun onStartCommand(i: Intent?, flags: Int, id: Int): Int {
        val n = note(this, i?.getStringExtra("title") ?: "LectusPlay", i?.getIntExtra("part", 0) ?: 0, "")
        if (Build.VERSION.SDK_INT >= 29) startForeground(NOTE, n, ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC) else startForeground(NOTE, n)
        if (lock == null) lock = getSystemService(PowerManager::class.java).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "LectusPlay:loading").apply { acquire(6 * 3600 * 1000L) }
        runs = true
        return START_NOT_STICKY
    }

    /** Android 15 gives this kind of service six hours a day. What is left comes when the app is open. */
    override fun onTimeout(id: Int, type: Int) = stopSelf()

    /** Swiped away: the app ends, and with it what it does. */
    override fun onTaskRemoved(i: Intent?) = stopSelf()

    override fun onDestroy() {
        runs = false
        lock?.let { if (it.isHeld) it.release() }
        super.onDestroy()
    }

    companion object {
        private const val NOTE = 3
        private var runs = false
        private var hears: ConnectivityManager.NetworkCallback? = null

        private fun note(c: Context, title: String, part: Int, why: String): Notification {
            if (Build.VERSION.SDK_INT >= 26) c.getSystemService(NotificationManager::class.java).createNotificationChannel(NotificationChannel("loading", "Downloads", NotificationManager.IMPORTANCE_LOW))
            @Suppress("DEPRECATION")
            val b = if (Build.VERSION.SDK_INT >= 26) Notification.Builder(c, "loading") else Notification.Builder(c)
            val open = PendingIntent.getActivity(c, 0, c.packageManager.getLaunchIntentForPackage(c.packageName), PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
            return b.setSmallIcon(android.R.drawable.stat_sys_download).setContentTitle(title).setContentText(why.ifEmpty { "$part %" }).setProgress(100, part, false).setContentIntent(open).setOnlyAlertOnce(true).setOngoing(true).build()
        }

        /** 0 no connection, 1 one that is free, 2 one that costs. */
        private fun kind(m: ConnectivityManager, n: NetworkCapabilities?) = when {
            n == null || !n.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET) && !n.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) && !n.hasTransport(NetworkCapabilities.TRANSPORT_ETHERNET) -> 0
            n.hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_METERED) || !m.isActiveNetworkMetered -> 1
            else -> 2
        }

        fun listen(app: Activity, messenger: BinaryMessenger) {
            val m = app.getSystemService(ConnectivityManager::class.java)
            val line = MethodChannel(messenger, "lectusplay/loads")
            fun say(k: Int) = app.runOnUiThread { line.invokeMethod("net", k) }
            line.setMethodCallHandler { c, r ->
                val i = Intent(app, Loading::class.java)
                when (c.method) {
                    "begin" -> {
                        // The activity can be made anew: only the last one hears.
                        hears?.let { runCatching { m.unregisterNetworkCallback(it) } }
                        if (Build.VERSION.SDK_INT >= 24) {
                            hears = object : ConnectivityManager.NetworkCallback() {
                                override fun onCapabilitiesChanged(n: Network, c: NetworkCapabilities) { say(kind(m, c)) }
                                override fun onLost(n: Network) { say(0) }
                            }.also { runCatching { m.registerDefaultNetworkCallback(it) } }
                        }
                        r.success(kind(m, m.getNetworkCapabilities(m.activeNetwork)))
                    }
                    "on" -> {
                        val title = c.argument<String>("title") ?: "LectusPlay"
                        val part = c.argument<Int>("part") ?: 0
                        val why = c.argument<String>("note") ?: ""
                        if (runs) return@setMethodCallHandler r.success(runCatching { app.getSystemService(NotificationManager::class.java).notify(NOTE, note(app, title, part, why)) }.isSuccess)
                        if (Build.VERSION.SDK_INT >= 33 && app.checkSelfPermission("android.permission.POST_NOTIFICATIONS") != PackageManager.PERMISSION_GRANTED) app.requestPermissions(arrayOf("android.permission.POST_NOTIFICATIONS"), 9)
                        i.putExtra("title", title).putExtra("part", part)
                        // The system refuses it while the app is not in front: then it goes on for as long as it may.
                        r.success(runCatching { if (Build.VERSION.SDK_INT >= 26) app.startForegroundService(i) else app.startService(i) }.isSuccess)
                    }
                    "off" -> r.success(app.stopService(i))
                    else -> r.notImplemented()
                }
            }
        }
    }
}
