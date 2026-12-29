package dev.couch.browser;

import android.annotation.SuppressLint;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.ServiceInfo;
import android.net.wifi.WifiManager;
import android.os.Build;
import android.os.IBinder;
import android.os.PowerManager;

import java.io.BufferedReader;
import java.io.File;
import java.io.FileInputStream;
import java.io.IOException;
import java.io.InputStreamReader;
import java.nio.charset.StandardCharsets;

/**
 * "Use this TV as the home": LectusPlay Home itself, the same program as on a computer (apps/home), beside the app. This service keeps it going while the TV
 * shows something else. It comes back with the app and with the TV until somebody turns it off. This TV joins it like any other device (Home).
 */
public final class HomeHere extends Service {
    /** A program, but only what is named like a library is unpacked where an app may start it (apps/pack/home_tv.sh). */
    private static final String PROGRAM = "liblectusplay_home.so";
    private static final int NOTE = 8;

    /** The program, and what looks after it. Null while it is off. */
    private static Run run;
    private static HomeHere service;
    private static volatile String why = "";

    // ---------------------------------------------------------------- what is known

    private static SharedPreferences own(Context c) { return c.getSharedPreferences("here", Context.MODE_PRIVATE); }      // not in a backup: another TV is another home
    private static File program(Tv tv) { String test = tv.base("program", ""); return test.isEmpty() ? new File(tv.c.getApplicationInfo().nativeLibraryDir, PROGRAM) : new File(test); }
    private static File data(Context c) { return new File(c.getFilesDir(), "home"); }
    static int port(Tv tv) { return Integer.parseInt(tv.base("home.port", "" + Home.PORT)); }

    /** This app was built with the program for this kind of TV. */
    static boolean there(Tv tv) { return program(tv).canExecute(); }
    /** It is wanted; right after a start it may not answer yet. */
    static boolean on(Tv tv) { return own(tv.c).getBoolean("on", false); }
    static synchronized boolean up() { return run != null && run.up; }
    /** Why it does not run, for people; empty when all is well. */
    static String why() { return why; }

    /** Where this TV itself finds it. */
    static String own(Tv tv) { return "127.0.0.1:" + port(tv); }
    /** Where the other devices find it, or null without a network at home. Not what the program says: with a VPN on that can be the address in there. */
    static String address(Tv tv) { String a = PhonePage.address(); return a == null ? null : a.substring(0, a.lastIndexOf(':') + 1) + port(tv); }

    // ---------------------------------------------------------------- on and off. The first two take a moment: off the screen's thread.

    static void start(Tv tv) throws Home.No {
        if (!there(tv)) throw new Home.No("here", "This TV cannot be the home.");
        own(tv.c).edit().putBoolean("on", true).commit();
        why = "";
        again(tv);
        for (int i = 0; i < 300 && !up() && why.isEmpty(); i++) nap(50);
        if (up()) return;
        String no = why.isEmpty() ? "LectusPlay Home did not start. Try again." : why;
        stop(tv);
        throw new Home.No("here", no);
    }

    static void stop(Tv tv) {
        own(tv.c).edit().putBoolean("on", false).commit();
        end();
        why = "";
    }

    /** With the app, after the TV was off, and after an update: it goes on if it was on. */
    static void again(Tv tv) {
        if (!on(tv) || !there(tv)) return;
        synchronized (HomeHere.class) { if (run == null) { run = new Run(tv); run.start(); } }
        Intent i = new Intent(tv.c, HomeHere.class);
        try { if (Build.VERSION.SDK_INT >= 26) tv.c.startForegroundService(i); else tv.c.startService(i); }
        catch (RuntimeException e) { Tv.log("home here, without its service", e); }      // then for as long as the app is open
    }

    /** Ends the program, and leaves the wish as it is. */
    static void end() {
        Run r;
        HomeHere s;
        synchronized (HomeHere.class) { r = run; run = null; s = service; }
        if (r != null) r.end();
        if (s != null) s.over();
    }

    private static void nap(long ms) { try { Thread.sleep(ms); } catch (InterruptedException e) { Thread.currentThread().interrupt(); } }

    // ---------------------------------------------------------------- the program

    private static final class Run extends Thread {
        private final Tv tv;
        private final File data;
        private volatile boolean over;
        volatile boolean up;
        private Process p;

        Run(Tv tv) { super("here"); this.tv = tv; data = data(tv.c); setDaemon(true); }

        @SuppressLint({"WakelockTimeout", "InvalidWakeLockTag"}) @Override public void run() {
            // The other devices need it also while the picture is off.
            PowerManager.WakeLock on = ((PowerManager) tv.c.getSystemService(Context.POWER_SERVICE)).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "couch:home");
            WifiManager w = (WifiManager) tv.c.getSystemService(Context.WIFI_SERVICE);
            WifiManager.WifiLock net = w == null ? null : w.createWifiLock(WifiManager.WIFI_MODE_FULL_HIGH_PERF, "couch:home");
            on.acquire();
            if (net != null) net.acquire();
            try {
                for (int bad = 0; !over; ) {
                    sweep();
                    String said = once();
                    boolean ran = up;
                    up = false;
                    if (over) break;
                    if (!ran) why = words(said, port(tv));
                    android.util.Log.w("Couch", "home here ended: " + said);
                    changed(false);
                    bad = ran ? 0 : bad + 1;
                    synchronized (this) { if (!over) try { wait(Math.min(60000, 1000L << Math.min(6, bad))); } catch (InterruptedException e) { return; } }
                }
            } finally {
                if (net != null && net.isHeld()) net.release();
                if (on.isHeld()) on.release();
            }
        }

        /** Until it ends. What it said last. */
        private String once() {
            String last = "";
            try {
                if (!data.isDirectory() && !data.mkdirs()) return "No room";
                ProcessBuilder b = new ProcessBuilder(program(tv).getPath(), "--data", data.getPath(), "--port", "" + port(tv)).directory(data).redirectErrorStream(true);
                b.environment().put("HOME", data.getPath());
                b.environment().put("TMPDIR", tv.c.getCacheDir().getPath());
                Process x;
                synchronized (this) { if (over) return ""; x = p = b.start(); }
                x.getOutputStream().close();
                try (BufferedReader r = new BufferedReader(new InputStreamReader(x.getInputStream(), StandardCharsets.UTF_8))) {
                    for (String l; (l = r.readLine()) != null; ) {
                        if (!l.trim().isEmpty()) last = l.trim();
                        if (!up && !over && l.contains(" is running on port ")) { up = true; why = ""; changed(true); }
                    }
                } catch (IOException e) { if (!over) throw e; }          // its end closes this too
                x.waitFor();
            } catch (IOException e) { Tv.log("home here", e); last = String.valueOf(e.getMessage());
            } catch (InterruptedException e) { over = true; }
            return last;
        }

        private void changed(boolean good) { tv.main.post(() -> { if (good) tv.home.back(); tv.changed(); }); }

        void end() {
            synchronized (this) { over = true; up = false; if (p != null) p.destroy(); notifyAll(); }
            try { join(4000); } catch (InterruptedException e) { Thread.currentThread().interrupt(); }
            if (isAlive()) sweep();
        }

        /** One that stayed when the app was ended has the port and the folder. Only ever our own: with this folder, and Android shows an app no others. */
        private void sweep() {
            String[] all = new File("/proc").list((d, n) -> n.matches("\\d+"));
            for (String n : all == null ? new String[0] : all) try (FileInputStream in = new FileInputStream("/proc/" + n + "/cmdline")) {
                String l = "\0" + new String(Http.all(in, 1 << 16), StandardCharsets.UTF_8);
                if (l.contains("\0--data\0" + data.getPath() + "\0")) { android.os.Process.killProcess(Integer.parseInt(n)); nap(200); }
            } catch (IOException | RuntimeException e) { /* it ended meanwhile, or is not ours */ }
        }
    }

    /** What the program says is for somebody at a computer. */
    static String words(String said, int port) {
        if (said.contains("runs on this computer already")) return "Another app on this TV is the home already.";
        if (said.contains("Another program uses port")) return "Another app on this TV uses port " + port + ", which LectusPlay Home needs.";
        return said.startsWith("The folder") || said.equals("No room") ? "LectusPlay Home cannot save on this TV. Is there room?" : "LectusPlay Home did not start.";
    }

    // ---------------------------------------------------------------- the service: only there so that Android lets the program be

    @Override public IBinder onBind(Intent i) { return null; }

    @Override public int onStartCommand(Intent i, int flags, int id) {
        try { note(); } catch (RuntimeException e) { Tv.log("home here, without its note", e); }      // Android wants it at once, also when it is over already
        synchronized (HomeHere.class) { service = this; }
        Tv tv = Tv.get(this);
        if (!on(tv) || !there(tv)) { over(); return START_NOT_STICKY; }
        synchronized (HomeHere.class) { if (run == null) { run = new Run(tv); run.start(); } }
        return START_STICKY;
    }

    @Override public void onDestroy() { synchronized (HomeHere.class) { if (service == this) service = null; } super.onDestroy(); }

    private void over() { synchronized (HomeHere.class) { if (service == this) service = null; } stopForeground(true); stopSelf(); }

    private void note() {
        NotificationManager m = (NotificationManager) getSystemService(NOTIFICATION_SERVICE);
        Notification.Builder b;
        if (Build.VERSION.SDK_INT >= 26) {
            m.createNotificationChannel(new NotificationChannel("home", "This TV is the home", NotificationManager.IMPORTANCE_MIN));
            b = new Notification.Builder(this, "home");
        } else b = new Notification.Builder(this).setPriority(Notification.PRIORITY_MIN);
        Notification n = b.setSmallIcon(R.drawable.ic_home).setContentTitle("This TV is the home").setContentText("Your other devices stay in step with it").setOngoing(true)
                .setContentIntent(PendingIntent.getActivity(this, 0, new Intent(this, MainActivity.class), PendingIntent.FLAG_IMMUTABLE)).build();
        if (Build.VERSION.SDK_INT >= 29) startForeground(NOTE, n, ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC); else startForeground(NOTE, n);
    }
}
