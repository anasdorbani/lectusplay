package dev.couch.browser;

import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

import okhttp3.MediaType;
import okhttp3.Request;
import okhttp3.RequestBody;
import okhttp3.Response;

/** The backup by itself: every day, on this TV or in a folder of a WebDAV server. The last five stay. Its settings belong to this TV and are in no backup. */
final class AutoBackup {
    private static final Pattern NAMED = Pattern.compile("LectusPlay \\d{4}-\\d{2}-\\d{2} \\d{2}\\.\\d{2}\\.json");
    private static final int MOST = 5;
    private final MainActivity app;
    private final Tv tv;
    AutoBackup(MainActivity app) { this.app = app; tv = app.tv; }

    String where() { return tv.set("auto.where", ""); }
    boolean on() { return !where().isEmpty(); }
    String problem() { return tv.set("auto.problem", ""); }
    long last() { try { return Long.parseLong(tv.set("auto.last", "0")); } catch (NumberFormatException e) { return 0; } }
    void off() { for (String k : new String[]{"where", "url", "user", "pass", "problem", "last"}) tv.keep("auto." + k, ""); }

    /** When it is time. What goes wrong is kept for the page, and it is tried again the next time. */
    void look() {
        long now = System.currentTimeMillis(), l = last();
        if (!on() || now - l < 23 * 3600000L && l < now + 86400000L || tv.services.isEmpty() && !tv.home.joined()) return;
        tv.calmly(() -> { run(); return true; }, (ok, why) -> { if (ok == null) tv.keep("auto.problem", says(why)); });
    }

    void run() throws Exception {
        org.json.JSONObject o = new org.json.JSONObject(Backup.make(tv, app.store.prefs()));
        org.json.JSONObject mine = o.getJSONObject("tv");
        for (String k : new String[]{"where", "url", "user", "pass", "problem", "last"}) mine.remove("auto." + k);
        put("LectusPlay " + new java.text.SimpleDateFormat("yyyy-MM-dd HH.mm", java.util.Locale.US).format(new java.util.Date()) + ".json", o.toString().getBytes(StandardCharsets.UTF_8));
        tv.keep("auto.last", "" + System.currentTimeMillis());
        tv.keep("auto.problem", "");
        try { List<String> all = all(); for (int i = MOST; i < all.size(); i++) drop(all.get(i)); } catch (IOException e) { Tv.log("old backups", e); }
    }

    static String says(Exception e) { return e instanceof Sync.Problem ? e.getMessage() : "The backup could not be made."; }

    private File dir() { File f = app.getExternalFilesDir("Backup"); if (f == null) f = new File(app.getFilesDir(), "Backup"); f.mkdirs(); return f; }
    private boolean here() { return where().equals("here"); }

    private byte[] dav(String method, String name, byte[] body, int... good) throws IOException, Sync.Problem {
        String base = tv.set("auto.url", "");
        if (!base.endsWith("/")) base += "/";
        okhttp3.HttpUrl at = okhttp3.HttpUrl.parse(base);
        if (at == null) throw new Sync.Problem("server", "This is not an address.");
        if (!name.isEmpty()) at = at.newBuilder().setPathSegment(at.pathSize() - 1, name).build();
        Request.Builder b = new Request.Builder().url(at).header("User-Agent", "LectusPlay").method(method, body == null ? null : RequestBody.create(body, MediaType.parse(method.equals("PUT") ? "application/json" : "application/xml")));
        if (!tv.set("auto.user", "").isEmpty()) b.header("Authorization", okhttp3.Credentials.basic(tv.set("auto.user", ""), tv.set("auto.pass", ""), StandardCharsets.UTF_8));
        if (method.equals("PROPFIND")) b.header("Depth", "1");
        try (Response r = new okhttp3.OkHttpClient.Builder().followRedirects(false).callTimeout(60, java.util.concurrent.TimeUnit.SECONDS).build().newCall(b.build()).execute()) {
            int c = r.code();
            for (int g : good) if (g == c) return r.body() == null ? new byte[0] : r.body().bytes();
            throw new Sync.Problem("server", c == 401 || c == 403 ? "The server for the backup did not accept the name and password." : c == 404 || c == 409 ? "This folder is not on the server." : c == 507 ? "The server for the backup is full." : "The server for the backup said no.");
        } catch (Sync.Problem e) { throw e; } catch (IOException e) { throw new Sync.Problem("server", "The server for the backup does not answer."); }
    }

    /** The newest first. */
    List<String> all() throws IOException, Sync.Problem {
        List<String> l = new ArrayList<>();
        if (here()) { String[] n = dir().list(); if (n != null) for (String s : n) if (NAMED.matcher(s).matches()) l.add(s); }
        else {
            String s = new String(dav("PROPFIND", "", "<?xml version=\"1.0\"?><propfind xmlns=\"DAV:\"><prop><resourcetype/></prop></propfind>".getBytes(StandardCharsets.UTF_8), 207), StandardCharsets.UTF_8);
            Matcher m = Pattern.compile("<(?:\\w+:)?href[^>]*>([^<]+)</").matcher(s);
            while (m.find()) { String n = android.net.Uri.decode(m.group(1).substring(m.group(1).lastIndexOf('/') + 1)); if (NAMED.matcher(n).matches() && !l.contains(n)) l.add(n); }
        }
        Collections.sort(l, Collections.reverseOrder());
        return l;
    }
    private void put(String name, byte[] b) throws IOException, Sync.Problem {
        if (!here()) { dav("PUT", name, b, 200, 201, 204); return; }
        // Whole or not at all: a name of its own until every byte is there.
        File part = new File(dir(), name + ".part");
        try (FileOutputStream o = new FileOutputStream(part)) { o.write(b); o.getFD().sync(); }
        if (!part.renameTo(new File(dir(), name))) throw new IOException("not renamed");
    }
    private static byte[] bytes(File f) throws IOException {
        java.io.ByteArrayOutputStream o = new java.io.ByteArrayOutputStream();
        try (java.io.InputStream i = new java.io.FileInputStream(f)) { byte[] b = new byte[16384]; for (int n; (n = i.read(b)) > 0; ) o.write(b, 0, n); }
        return o.toByteArray();
    }
    String get(String name) throws IOException, Sync.Problem { return new String(here() ? bytes(new File(dir(), name)) : dav("GET", name, null, 200), StandardCharsets.UTF_8); }
    private void drop(String name) throws IOException, Sync.Problem { if (here()) new File(dir(), name).delete(); else dav("DELETE", name, null, 200, 202, 204, 404); }

    // ---------------------------------------------------------------- the page

    void choose(Runnable then) {
        List<SidePanel.Item> l = new ArrayList<>();
        l.add(SidePanel.Item.check("Off", null, !on(), () -> { off(); then.run(); }));
        l.add(SidePanel.Item.check("On this TV", null, here(), () -> begin("here", null, null, null, then)));
        l.add(SidePanel.Item.check("A folder on my server", null, where().equals("dav"), () -> app.askLong("Address of the folder (WebDAV)", "https://cloud.example.com/remote.php/dav/files/me/Backup", tv.set("auto.url", ""), url -> { if (url.trim().isEmpty()) return;
            app.ask("Name", "", tv.set("auto.user", ""), user -> app.ask("Password", "", "", pass -> begin("dav", url.trim(), user.trim(), pass, then))); })));
        app.openPanel("Backup by itself", "Every day. The last five stay. The file holds your passwords, so the folder should be yours alone.", l);
    }
    /** The first one is made at once; when that fails, nothing is set. */
    private void begin(String where, String url, String user, String pass, Runnable then) {
        final String[] keys = {"where", "url", "user", "pass"}, to = {where, url, user, pass}, was = new String[4];
        for (int i = 0; i < 4; i++) { was[i] = tv.set("auto." + keys[i], ""); tv.keep("auto." + keys[i], to[i] == null ? "" : to[i]); }
        app.say("Making the first backup\u2026", R.drawable.ic_reload, 20000);
        tv.outside(() -> { run(); return true; }, (ok, why) -> {
            app.hush();
            if (ok == null) { for (int i = 0; i < 4; i++) tv.keep("auto." + keys[i], was[i]); app.say(says(why), R.drawable.ic_off, 5000); } else app.say("The first backup is made", R.drawable.ic_ok, 3000);
            then.run();
        });
    }
    void back(Runnable then) {
        tv.outside(this::all, (all, why) -> {
            if (all == null || all.isEmpty()) { app.say(all == null ? says(why) : "There is no backup yet", R.drawable.ic_off, 4000); return; }
            List<SidePanel.Item> l = new ArrayList<>();
            for (String n : all) l.add(new SidePanel.Item(n.substring(11, 21) + ", " + n.substring(22, 27).replace('.', ':'), R.drawable.ic_history, null, () -> sure(n, then)));
            app.openPanel("Go back to", "Everything here becomes as it was then.", l);
        });
    }
    private void sure(String n, Runnable then) {
        List<SidePanel.Item> l = new ArrayList<>();
        l.add(new SidePanel.Item("Keep it as it is", R.drawable.ic_remove, null, () -> { }));
        l.add(new SidePanel.Item("Go back", R.drawable.ic_history, null, () -> tv.outside(() -> get(n), (text, why) -> { if (text == null) app.say(says(why), R.drawable.ic_off, 4000); else app.restored(text); })));
        app.openPanel("Go back to " + n.substring(11, 21) + "?", "What you changed since then is gone.", l);
    }
}
