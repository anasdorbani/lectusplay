package dev.couch.browser;

import android.annotation.SuppressLint;
import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.pm.PackageInstaller;
import android.net.Uri;
import android.os.Build;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.security.MessageDigest;
import java.util.ArrayList;
import java.util.List;

/** Looks for a newer LectusPlay among its releases, and puts it on. A copy from a shop is updated by that shop. */
final class Updates {
    static String at = "https://api.github.com/repos/anasdorbani/lectusplay/releases/latest";

    static final class Fresh {
        String version = "", url = "", sum = "";
        long size;
        final List<String> news = new ArrayList<>();
    }

    private Updates() { }

    static String mine(Context c) { try { return c.getPackageManager().getPackageInfo(c.getPackageName(), 0).versionName; } catch (android.content.pm.PackageManager.NameNotFoundException e) { return "0"; } }

    static boolean newer(String a, String b) {
        String[] x = a.split("[^0-9]+"), y = b.split("[^0-9]+");
        for (int i = 0; i < Math.max(x.length, y.length); i++) {
            int p = i < x.length && !x[i].isEmpty() ? Integer.parseInt(x[i]) : 0, q = i < y.length && !y[i].isEmpty() ? Integer.parseInt(y[i]) : 0;
            if (p != q) return p > q;
        }
        return false;
    }

    @SuppressWarnings("deprecation")
    static boolean fromShop(Context c) {
        String s = null;
        try { s = Build.VERSION.SDK_INT >= 30 ? c.getPackageManager().getInstallSourceInfo(c.getPackageName()).getInstallingPackageName() : c.getPackageManager().getInstallerPackageName(c.getPackageName()); } catch (Exception ignored) { }
        return "com.android.vending".equals(s) || "com.amazon.venezia".equals(s);
    }

    /** What the newest release says, or null when this copy is the newest. */
    static Fresh read(String json, String mine) throws org.json.JSONException {
        JSONObject o = new JSONObject(json);
        Fresh f = new Fresh();
        f.version = o.optString("tag_name").replaceFirst("^[^0-9]*", "");
        if (o.optBoolean("draft") || o.optBoolean("prerelease") || f.version.isEmpty() || !newer(f.version, mine)) return null;
        JSONArray a = o.optJSONArray("assets");
        for (int i = 0; a != null && i < a.length(); i++) {
            JSONObject x = a.getJSONObject(i);
            if (!x.optString("name").equals("LectusPlay-TV.apk")) continue;      // the same name in every release (docs/home.md)
            f.url = x.optString("browser_download_url");
            f.size = x.optLong("size");
            f.sum = x.optString("digest").replaceFirst("^sha256:", "");
        }
        for (String l : o.optString("body").split("\r?\n")) {
            if (l.startsWith("## Install")) break;
            java.util.regex.Matcher m = java.util.regex.Pattern.compile("^(?:\\*\\*(.+?)[.:]?\\*\\*.*|\\s*[-*] (.+))$").matcher(l);
            if (m.matches() && f.news.size() < 4) f.news.add((m.group(1) != null ? m.group(1) : m.group(2)).replaceAll("\\[([^]]*)]\\([^)]*\\)", "$1").replaceAll("[*`]", "").trim());
        }
        return f.url.startsWith("https://") || f.url.startsWith("http://127.0.0.1") ? f : null;
    }

    /** Asked at every start; says nothing when there is nothing, or no internet. Told "later", it waits a day. */
    static void look(MainActivity app, boolean asked) {
        Tv tv = app.tv;
        if (fromShop(app) || !asked && !tv.on("updates", true)) return;
        final String mine = mine(app);
        // There may be no release to be seen at all: then the next one is looked for in a week, not at every start.
        final String none = at + " " + mine;
        if (!asked && none.equals(tv.set("norelease", "")) && System.currentTimeMillis() < Long.parseLong(tv.set("noreleaseUntil", "0"))) return;
        tv.ask(() -> {
            try { return read(Http.text(at, "Accept", "application/vnd.github+json"), mine); }
            catch (Http.Refused e) {
                if (e.code != 404 && e.code != 403) throw e;
                tv.keep("norelease", none); tv.keep("noreleaseUntil", System.currentTimeMillis() + (e.code == 404 ? 7 * 86400000L : 6 * 3600000L));      // 403: too many asked from here just now
                if (asked) throw e;
                return null;
            }
        }, (f, why) -> {
            if (app.isDestroyed()) return;
            if (asked && f == null) app.say(why == null ? "You have the newest version" : "Could not ask for a new version", why == null ? R.drawable.ic_check : R.drawable.ic_alert, 4000);
            if (f == null || !asked && f.version.equals(tv.set("later", "")) && System.currentTimeMillis() < Long.parseLong(tv.set("laterUntil", "0"))) return;
            app.offer(f, asked);
        });
    }

    static void later(Tv tv, Fresh f) { tv.keep("later", f.version); tv.keep("laterUntil", System.currentTimeMillis() + 86400000L); }

    interface Far { void at(int percent); }

    /** Fetches the file and makes sure it came whole and unchanged. */
    static File fetch(Context c, Fresh f, Far far) throws IOException {
        File to = new File(c.getCacheDir(), "new.apk");
        MessageDigest d;
        try { d = MessageDigest.getInstance("SHA-256"); } catch (java.security.NoSuchAlgorithmException e) { throw new IOException(e); }
        long n = 0;
        try (InputStream in = Http.open(f.url, 0); OutputStream o = new FileOutputStream(to)) {
            byte[] b = new byte[65536];
            int last = -1;
            for (int k; (k = in.read(b)) > 0; ) {
                o.write(b, 0, k); d.update(b, 0, k); n += k;
                int p = f.size > 0 ? (int) (n * 100 / f.size) : 0;
                if (p != last) far.at(last = p);
            }
        }
        StringBuilder s = new StringBuilder();
        for (byte x : d.digest()) s.append(String.format("%02x", x));
        if (f.size > 0 && n != f.size || f.sum.isEmpty() || !f.sum.equalsIgnoreCase(s.toString())) { to.delete(); throw new IOException("not the same file"); }
        return to;
    }

    static boolean mayInstall(Context c) { return Build.VERSION.SDK_INT < 26 || c.getPackageManager().canRequestPackageInstalls(); }
    static Intent permission(Context c) { return new Intent(android.provider.Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:" + c.getPackageName())); }

    interface Failed { void on(String why); }

    /** Hands the file to the system. It asks once more where it has to, and refuses a file that is not signed like this app. */
    @SuppressLint("UnspecifiedRegisterReceiverFlag")
    static void install(MainActivity app, File apk, Failed failed) throws IOException {
        PackageInstaller all = app.getPackageManager().getPackageInstaller();
        PackageInstaller.SessionParams p = new PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL);
        p.setAppPackageName(app.getPackageName());
        if (Build.VERSION.SDK_INT >= 31) p.setRequireUserAction(PackageInstaller.SessionParams.USER_ACTION_NOT_REQUIRED);
        int id = all.createSession(p);
        String done = app.getPackageName() + ".INSTALLED";
        BroadcastReceiver r = new BroadcastReceiver() {
            @SuppressWarnings("deprecation")
            @Override public void onReceive(Context c, Intent i) {
                int s = i.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE);
                if (s == PackageInstaller.STATUS_PENDING_USER_ACTION) {
                    Intent ask = i.getParcelableExtra(Intent.EXTRA_INTENT);
                    try { app.startActivity(ask); } catch (RuntimeException e) { failed.on("This device does not allow it"); }
                    return;
                }
                app.getApplicationContext().unregisterReceiver(this);
                if (s != PackageInstaller.STATUS_SUCCESS) failed.on(s == PackageInstaller.STATUS_FAILURE_ABORTED ? "The update was cancelled" : s == PackageInstaller.STATUS_FAILURE_STORAGE ? "Not enough space for the update" : "The new version could not be installed");
            }
        };
        if (Build.VERSION.SDK_INT >= 33) app.getApplicationContext().registerReceiver(r, new IntentFilter(done), Context.RECEIVER_NOT_EXPORTED); else app.getApplicationContext().registerReceiver(r, new IntentFilter(done));
        try (PackageInstaller.Session s = all.openSession(id); InputStream in = new FileInputStream(apk)) {
            try (OutputStream o = s.openWrite("lectusplay", 0, apk.length())) { byte[] b = new byte[65536]; for (int k; (k = in.read(b)) > 0; ) o.write(b, 0, k); s.fsync(o); }
            s.commit(PendingIntent.getBroadcast(app, id, new Intent(done).setPackage(app.getPackageName()), PendingIntent.FLAG_UPDATE_CURRENT | (Build.VERSION.SDK_INT >= 31 ? PendingIntent.FLAG_MUTABLE : 0)).getIntentSender());
        }
    }
}
