package dev.couch.browser;

import static org.junit.Assert.*;

import android.content.Context;
import android.database.sqlite.SQLiteDatabase;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.view.KeyEvent;
import android.view.View;
import android.view.ViewGroup;
import android.widget.TextView;

import androidx.test.platform.app.InstrumentationRegistry;

import org.json.JSONArray;
import org.json.JSONObject;
import org.junit.After;
import org.junit.Assume;
import org.junit.Before;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.Robolectric;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.RuntimeEnvironment;
import org.robolectric.android.controller.ActivityController;
import org.robolectric.annotation.Config;
import org.robolectric.annotation.GraphicsMode;
import org.robolectric.shadows.ShadowLooper;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.ServerSocket;
import java.net.Socket;
import java.net.URL;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.concurrent.TimeUnit;

/** The devices of one home: against a small pretend Home, and against the real one when it is built. */
@RunWith(RobolectricTestRunner.class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = 30, qualifiers = "w960dp-h540dp-land-xhdpi")
public class HomeTest {
    private static final int UP = KeyEvent.KEYCODE_DPAD_UP, DOWN = KeyEvent.KEYCODE_DPAD_DOWN, LEFT = KeyEvent.KEYCODE_DPAD_LEFT, RIGHT = KeyEvent.KEYCODE_DPAD_RIGHT, OK = KeyEvent.KEYCODE_DPAD_CENTER, BACK = KeyEvent.KEYCODE_BACK;
    private ActivityController<MainActivity> on;
    private MainActivity app;
    private Fake fake;
    private Process real;

    private static Context c() { return RuntimeEnvironment.getApplication(); }

    @Before public void start() {
        Updates.at = "http://127.0.0.1:8099/none/latest";              // never the real releases
        InstrumentationRegistry.getInstrumentation().setInTouchMode(false);
        Tv.reset();
        HomeScreen.lastFocused = HomeScreen.lastSite = null;
        android.os.SystemClock.setCurrentTimeMillis(1798239600000L);
        for (String p : new String[]{"couch", "phones", "home"}) c().getSharedPreferences(p, Context.MODE_PRIVATE).edit().clear().commit();
        c().getSharedPreferences("tv", Context.MODE_PRIVATE).edit().clear().putString("discover", "false").putString("intro", "false").putString("start", "done").putString("askwho", "false").commit();
    }

    @After public void end() throws Exception {
        if (on != null) try { on.pause().stop().destroy(); } catch (RuntimeException already) { /* closed by the test */ }
        ShadowLooper.idleMainLooper(1000, TimeUnit.MILLISECONDS);
        if (fake != null) fake.s.close();
        if (real != null) { real.destroy(); real.waitFor(); }
    }

    // ---------------------------------------------------------------- what the tests do

    private void launch(String at) {
        Tv t = Tv.get(c());
        if (at != null) t.prefs.edit().putString("test.home", at).commit();
        on = Robolectric.buildActivity(MainActivity.class).setup();
        app = on.get();
        idle();
    }
    private void idle() { ShadowLooper.idleMainLooper(600, TimeUnit.MILLISECONDS); }
    private interface Is { boolean now() throws Exception; }
    private void until(String what, Is x) throws Exception { for (int i = 0; i < 240 && !x.now(); i++) { Thread.sleep(50); ShadowLooper.idleMainLooper(50, TimeUnit.MILLISECONDS); } assertTrue(what, x.now()); idle(); }
    private View focus() { return app.getWindow().getDecorView().findFocus(); }
    private static String label(View v) {
        if (v == null) return "nothing";
        if (v.getContentDescription() != null) return v.getContentDescription().toString();
        if (v instanceof TextView) return ((TextView) v).getText().toString();
        if (v instanceof ViewGroup) for (int i = 0; i < ((ViewGroup) v).getChildCount(); i++) { String s = label(((ViewGroup) v).getChildAt(i)); if (!s.isEmpty()) return s; }
        return "";
    }
    private void press(int... keys) {
        for (int k : keys) {
            long t = android.os.SystemClock.uptimeMillis();
            boolean used = app.dispatchKeyEvent(new KeyEvent(t, t, KeyEvent.ACTION_DOWN, k, 0));
            View f = focus();
            int d = k == UP ? View.FOCUS_UP : k == DOWN ? View.FOCUS_DOWN : k == LEFT ? View.FOCUS_LEFT : k == RIGHT ? View.FOCUS_RIGHT : 0;
            if (!used && d != 0 && f != null) { View n = f.focusSearch(d); if (n != null && n != f) n.requestFocus(d); }
            app.dispatchKeyEvent(new KeyEvent(t, t + 20, KeyEvent.ACTION_UP, k, 0));
            idle();
        }
    }
    private boolean shows(String words) { return find(app.getWindow().getDecorView(), words) != null; }
    private static View find(View v, String words) {
        if (v.getVisibility() != View.VISIBLE) return null;
        if (v instanceof TextView && ((TextView) v).getText().toString().contains(words)) return v;
        if (v instanceof ViewGroup) for (int i = 0; i < ((ViewGroup) v).getChildCount(); i++) { View f = find(((ViewGroup) v).getChildAt(i), words); if (f != null) return f; }
        return null;
    }
    private void picture(String name) throws Exception {
        View v = app.getWindow().getDecorView();
        Bitmap b = Bitmap.createBitmap(1920, 1080, Bitmap.Config.ARGB_8888);
        v.draw(new Canvas(b));
        new File("build/sim").mkdirs();
        try (FileOutputStream o = new FileOutputStream("build/sim/" + name + ".png")) { b.compress(Bitmap.CompressFormat.PNG, 100, o); }
    }
    private void service() throws Exception {
        app.tv.add(TvTest.service("test", "x"), (x, why) -> { });
        until("the service is there", () -> app.tv.ready && app.tv.doing == null && !app.tv.catalog.movies.isEmpty() && app.tv.status.over);
        app.goHome();
        idle();
    }

    /** Another device, which only knows what docs/home.md says. */
    private static final class Other {
        final String at, id, name, kind;
        String token = "";
        Other(String at, String id, String name, String kind) { this.at = at; this.id = id; this.name = name; this.kind = kind; }
        int code;
        String call(String method, String path, String body) throws Exception {
            HttpURLConnection h = (HttpURLConnection) new URL("http://" + at + path).openConnection();
            h.setRequestMethod(method);
            h.setReadTimeout(30000);
            if (!token.isEmpty()) h.setRequestProperty("Authorization", "Bearer " + token);
            if (body != null) { h.setDoOutput(true); h.getOutputStream().write(body.getBytes("UTF-8")); }
            code = h.getResponseCode();
            ByteArrayOutputStream o = new ByteArrayOutputStream();
            byte[] b = new byte[8192];
            try (InputStream in = code < 400 ? h.getInputStream() : h.getErrorStream()) { for (int n; (n = in.read(b)) > 0; ) o.write(b, 0, n); }
            return o.toString("UTF-8");
        }
        JSONObject json(String method, String path, String body) throws Exception { return new JSONObject(call(method, path, body)); }
        void join(String code) throws Exception { token = json("POST", "/v1/join", "{\"code\":\"" + code + "\",\"device\":{\"id\":\"" + id + "\",\"name\":\"" + name + "\",\"kind\":\"" + kind + "\"}}").optString("token"); }
        long ahead = Long.MIN_VALUE;
        long now() throws Exception { return json("GET", "/v1/hello", null).getLong("now"); }
        void set(String k, JSONObject v) throws Exception { set(k, now(), v); }
        void set(String k, long t, JSONObject v) throws Exception { json("POST", "/v1/sync", new JSONObject().put("since", 0).put("set", new JSONArray().put(new JSONObject().put("k", k).put("t", t).put("v", v == null ? JSONObject.NULL : v))).toString()); assertEquals(200, code); }
        /** Everything Home has. */
        Map<String, JSONObject> all() throws Exception {
            Map<String, JSONObject> m = new TreeMap<>();
            JSONArray a = json("POST", "/v1/sync", "{\"since\":0,\"set\":[]}").getJSONArray("set");
            for (int i = 0; i < a.length(); i++) m.put(a.getJSONObject(i).getString("k"), a.getJSONObject(i));
            return m;
        }
        JSONObject v(String k) throws Exception { JSONObject o = all().get(k); return o == null ? null : o.optJSONObject("v"); }
        boolean gone(String k) throws Exception { JSONObject o = all().get(k); return o != null && o.isNull("v"); }
    }

    private String fake() throws Exception { fake = new Fake(); return "127.0.0.1:" + fake.s.getLocalPort(); }

    /** The real program, on a free port with an empty folder; skipped when it is not built. */
    private String real() throws Exception {
        File p = new File("");
        for (File d = new File("").getAbsoluteFile(); !p.canExecute() && d != null; d = d.getParentFile()) p = new File(d, "apps/home/target/release/lectusplay-home");
        Assume.assumeTrue("apps/home is not built", p.canExecute());
        int port;
        try (ServerSocket s = new ServerSocket(0)) { port = s.getLocalPort(); }
        File data = Files.createTempDirectory("lp-home-test").toFile();
        data.deleteOnExit();
        ProcessBuilder b = new ProcessBuilder(p.getPath()).redirectErrorStream(true).redirectOutput(new File(data, "said"));
        b.environment().put("HOME_DATA", data.getPath() + "/data");
        b.environment().put("HOME_PORT", "" + port);
        real = b.start();
        for (int i = 0; i < 100; i++) try (Socket s = new Socket("127.0.0.1", port)) { return "127.0.0.1:" + port; } catch (java.io.IOException e) { Thread.sleep(50); }
        throw new AssertionError("the real Home did not start");
    }

    // ---------------------------------------------------------------- the rules

    private static JSONObject vectors() throws Exception {
        for (File d = new File("").getAbsoluteFile(); d != null; d = d.getParentFile()) { File f = new File(d, "apps/home/tests/vectors.json"); if (f.exists()) return new JSONObject(new String(Files.readAllBytes(f.toPath()), "UTF-8")); }
        throw new AssertionError("apps/home/tests/vectors.json is not above this folder");
    }

    @Test public void agreesWithTheOtherDevices() throws Exception {
        JSONObject v = vectors();
        JSONArray a = v.getJSONArray("sid");
        for (int i = 0; i < a.length(); i++) assertEquals(a.getJSONObject(i).getString("sid"), Records.sid(a.getJSONObject(i).getString("of")));
        a = v.getJSONArray("keys");
        for (int i = 0; i < a.length(); i++) {
            JSONObject o = a.getJSONObject(i);
            if (o.optString("title").isEmpty()) continue;
            String[] p = Records.parts(new Records.Rec(o.getString("key"), 1, null).rest());
            assertEquals(o.getString("title"), p[0]);
            assertEquals(o.has("season") && !o.isNull("season") ? o.getInt("season") + "x" + o.getInt("number") : null, p[1]);
        }
        a = v.getJSONArray("text");
        for (int i = 0; i < a.length(); i++) assertEquals(a.getJSONObject(i).getString("text"), Records.text(a.getJSONObject(i).get("v")));
        a = v.getJSONArray("merge");
        for (int i = 0; i < a.length(); i++) {
            JSONObject x = a.getJSONObject(i).getJSONObject("a"), y = a.getJSONObject(i).getJSONObject("b");
            int c = Records.compare(x.getLong("t"), x.isNull("v") ? null : Records.text(x.get("v")), y.getLong("t"), y.isNull("v") ? null : Records.text(y.get("v")));
            assertEquals("" + a.get(i), a.getJSONObject(i).getString("winner"), c > 0 ? "a" : c < 0 ? "b" : "same");
        }
        a = v.getJSONArray("pins");
        for (int i = 0; i < a.length(); i++) assertEquals(a.getJSONObject(i).getString("hash"), Records.pin(a.getJSONObject(i).getString("pin"), a.getJSONObject(i).getString("salt")));
        a = v.getJSONArray("logins");
        assertTrue(a.length() > 3);
        for (int i = 0; i < a.length(); i++) {
            JSONObject o = a.getJSONObject(i);
            byte[] key = Login.key(o.getString("password"), o.getString("salt"), o.getInt("rounds"));
            assertEquals(o.getString("about"), o.getString("key"), Login.hex(key));
            assertEquals(o.getString("about"), o.getString("stored"), Login.hex(Login.stored(key)));
            assertEquals(o.getString("about"), o.getString("proof"), Login.proof(key, o.getString("nonce"), o.getString("device")));
        }
        a = v.getJSONArray("over");
        for (int i = 0; i < a.length(); i++) assertEquals("" + a.get(i), a.getJSONObject(i).getBoolean("over"), Records.over(a.getJSONObject(i).getString("key"), a.getJSONObject(i).getLong("now")));
        a = v.getJSONArray("admins");
        for (int i = 0; i < a.length(); i++) {
            JSONArray p = a.getJSONObject(i).getJSONArray("people");
            for (int n = 0; n < p.length(); n++) p.getJSONObject(n).put("id", Integer.parseInt(p.getJSONObject(n).getString("who")));
            assertEquals(a.getJSONObject(i).getString("about"), a.getJSONObject(i).getString("admin"), "" + Tv.admin(p));
        }
        JSONObject l = v.getJSONObject("links");
        for (int i = 0; i < l.getJSONArray("good").length(); i++) assertNotNull(l.getJSONArray("good").getString(i), Home.near(l.getJSONArray("good").getString(i)));
        for (int i = 0; i < l.getJSONArray("bad").length(); i++) assertNull(l.getJSONArray("bad").getString(i), Home.near(l.getJSONArray("bad").getString(i)));
        assertEquals("192.168.1.20:18333", Home.near(" http://192.168.1.20/ "));
        for (String s : new String[]{l.getJSONObject("join").getString("qr"), l.getJSONObject("allow").getString("qr"), "http://100.101.102.103:18333/j#00112233445566778899aabbccddeeff"}) assertNotNull(Qr.make(s));
    }

    /** From the last version that is out there: everything stays, and changes are noted from then on. */
    @Test public void keepsWhatTheVersionBeforeHad() throws Exception {
        c().deleteDatabase("tv.db");
        SQLiteDatabase d = c().openOrCreateDatabase("tv.db", 0, null);
        for (String s : new String[]{"CREATE TABLE service(id INTEGER PRIMARY KEY, kind TEXT, name TEXT, server TEXT, user TEXT, pass TEXT, guide TEXT, foundguide TEXT, zone TEXT, status TEXT, expires INTEGER, screens INTEGER, used INTEGER, updated INTEGER, hls INTEGER, more TEXT, way TEXT, off INTEGER)",
                "CREATE TABLE cat(service INTEGER, kind INTEGER, id TEXT, name TEXT, lang INTEGER, genres INTEGER, adult INTEGER, hidden INTEGER, ord INTEGER, n INTEGER, PRIMARY KEY(service, kind, id))",
                "CREATE TABLE item(id INTEGER PRIMARY KEY, service INTEGER, kind INTEGER, xid TEXT, name TEXT, cat TEXT, icon TEXT, year INTEGER, rating REAL, added INTEGER, lang INTEGER, quality INTEGER, adult INTEGER, num INTEGER, archive INTEGER, epg TEXT, genres INTEGER, ext TEXT, url TEXT, about TEXT, extra INTEGER, season INTEGER, tag TEXT)",
                "CREATE TABLE part(service INTEGER, show TEXT, season INTEGER, num INTEGER, id TEXT, title TEXT, url TEXT)", "CREATE TABLE prog(service INTEGER, epg TEXT, start INTEGER, stop INTEGER, title TEXT, text TEXT)", "CREATE TABLE info(key TEXT PRIMARY KEY, json TEXT, time INTEGER)",
                "CREATE TABLE saved(who INTEGER, list TEXT, key TEXT, name TEXT, icon TEXT, time INTEGER, PRIMARY KEY(who, list, key))", "CREATE TABLE watched(who INTEGER, key TEXT, parent TEXT, title TEXT, sub TEXT, icon TEXT, kind INTEGER, pos INTEGER, len INTEGER, time INTEGER, done INTEGER, ver TEXT, PRIMARY KEY(who, key))",
                "CREATE TABLE todo(id INTEGER PRIMARY KEY, record INTEGER, service INTEGER, key TEXT, channel TEXT, title TEXT, start INTEGER, stop INTEGER, state TEXT, file TEXT, bytes INTEGER, note TEXT)",
                "INSERT INTO service(id,kind,name,server,user,pass,guide,updated) VALUES(3,'xtream','Example','http://tv.example','anna','secret','',77)",
                "INSERT INTO watched(who,key,parent,title,sub,icon,kind,pos,len,time,done) VALUES(0,'3:1:7','','Nosferatu','','',1,300,5000,1000,0)", "INSERT INTO saved VALUES(0,'mine','3:1:7','Nosferatu','',1000)"}) d.execSQL(s);
        d.setVersion(5);
        d.close();
        TvDb db = new TvDb(c());
        try {
            TvDb.Service s = db.services().get(0);
            assertEquals(77, s.updated);
            assertEquals(Records.sid("xtream\nanna\nsecret"), s.sid);
            s = s.copy(); s.pass = "another"; db.save(s);
            assertEquals("a new password is no new service", Records.sid("xtream\nanna\nsecret"), db.services().get(0).sid);
            assertEquals(300, db.one(0, "3:1:7").pos);
            assertTrue(db.has(0, "mine", "3:1:7"));
            db.keep("limit|4", new JSONObject().put("age", 12));
            assertEquals(12, db.kept("limit|4").getInt("age"));
            db.forget(4);
            assertNull(db.kept("limit|4"));
            db.getWritableDatabase().delete("touched", null, null);
            assertFalse("what was there is no change", db.any("SELECT 1 FROM touched"));
            db.unwatch(0, "3:1:7");
            db.put(0, "mine", "3:1:7", "", "", false);
            assertTrue(db.any("SELECT 1 FROM touched WHERE tab='seen' AND key='3:1:7'") && db.any("SELECT 1 FROM touched WHERE tab='mine'"));
            db.put(0, "Date night", "3:1:7", "", "", true);
            assertFalse(db.any("SELECT 1 FROM touched WHERE tab='Date night'"));
            db.remove(3);
            assertFalse("a service that goes removes nothing at home", db.any("SELECT 1 FROM touched"));
        } finally { db.close(); }
    }

    // ---------------------------------------------------------------- the story

    /** A computer with two addresses in the house answers twice. */
    @Test public void oneHomeIsListedOnce() throws Exception {
        launch(fake());
        Home.Search s = app.tv.home.new Search();
        for (String[] x : new String[][]{{"a", "192.168.1.20:18333"}, {"a", "192.168.1.250:18333"}, {"b", "192.168.1.30:18333"}}) { Home.Found f = new Home.Found(); f.id = x[0]; f.at = x[1]; s.add(f); }
        assertEquals(2, s.found.size());
        assertEquals("192.168.1.20:18333", s.found.get(0).at);
    }

    @Test public void joinsAsTheFirst() throws Exception { first(fake()); }
    @Test public void joinsTheRealOneAsTheFirst() throws Exception { first(real()); }

    /** This TV has everything already, and brings it. */
    private void first(String at) throws Exception {
        launch(at);
        service();
        Item film = app.tv.catalog.movies.get(0), heart = app.tv.catalog.movies.get(1), channel = app.tv.catalog.channels.get(0);
        long then = System.currentTimeMillis();
        watched(film, 300, then - 5000);
        app.tv.db.put(0, "mine", heart.key(), heart.name, "", true);
        app.tv.db.put(0, "fav", channel.key(), channel.name, "", true);
        app.showSettings("Your devices"); idle();
        assertTrue(shows("Connect your devices"));
        picture("home-settings-alone");
        ((SettingsScreen) app.screen()).focusRow(0);
        press(OK);
        until("found", () -> shows("Not now"));
        assertEquals("Join", label(focus()));
        picture("home-first");
        press(OK);
        until("a login for the next devices", () -> app.screen() instanceof LoginScreen && app.tv.home.joined());
        picture("home-make-login");
        press(BACK);                                                // it can wait
        until("joined", () -> app.screen() instanceof SettingsScreen);
        String sid = app.tv.services.get(0).sid;
        // A second device comes with the code from the first.
        until("a code", () -> code() != null);
        until("the devices", () -> shows("This TV"));
        picture("home-devices");
        Other mac = new Other(at, "00112233aabbccdd", "MacBook", "computer");
        mac.join("000000".equals(code().digits) ? "111111" : "000000");
        assertEquals(403, mac.code);
        mac.join(code().digits);
        assertEquals(200, mac.code);
        until("the list shows it", () -> shows("MacBook"));
        Map<String, JSONObject> all = mac.all();
        assertEquals("" + all.keySet(), 300, mac.v("seen|0|" + name(film)).getInt("pos"));
        JSONObject s = mac.v("service|" + sid);
        assertEquals("xtream", s.getString("type")); assertEquals("test", s.getString("user")); assertEquals("", s.getString("url")); assertEquals(1, s.getJSONArray("addresses").length());
        assertNotNull(mac.v("list|0|" + name(heart)));
        assertNotNull(mac.v("list|0|" + name(channel)));
        assertNull("settings stay here unless somebody wants it", mac.v("set|language"));
        until("a new code, since that one is used", () -> code() != null && !shows("Getting everything"));
        picture("home-two-devices");

        // Continue on Home, while the highlight is on its first film.
        app.goHome(); idle();
        until("Home is there", () -> app.screen() instanceof HomeScreen && ((HomeScreen) app.screen()).count("Continue") == 1);
        ((HomeScreen) app.screen()).focusFirst(); idle();
        until("its rows are there", () -> ((HomeScreen) app.screen()).names().size() > 2);
        press(DOWN);                                                // from now on the highlight is somebody's
        for (int i = 0; i < 20 && (focus() == null || !String.valueOf(focus().getTag()).startsWith("Continue|")); i++) press(i < 10 ? UP : DOWN);
        assertEquals(((HomeScreen) app.screen()).names() + " " + focus().getTag(), film.name, label(focus()));
        View home = app.screen();
        Item other = app.tv.catalog.movies.get(2);
        mac.set("seen|0|" + name(other), seen(other, 1200));
        until("it came", () -> ((HomeScreen) app.screen()).count("Continue") == 2);
        assertSame("the page was not drawn anew", home, app.screen());
        assertEquals("the highlight stays", film.name, label(focus()));
        picture("home-continue");
        // It goes on elsewhere, and is removed here.
        mac.set("seen|0|" + name(film), seen(film, 900));
        until("further", () -> app.tv.db.one(0, film.key()).pos == 900);
        assertEquals(((HomeScreen) app.screen()).names() + " " + focus().getTag(), film.name, label(focus()));
        app.tv.db.unwatch(0, film);
        until("removed at home too", () -> mac.gone("seen|0|" + name(film)));
        mac.set("list|0|" + name(heart), null);
        until("the heart went", () -> !app.tv.db.has(0, "mine", heart.key()));
        app.tv.db.unwatchAll(0);
        until("the history is empty everywhere", () -> mac.gone("seen|0|" + name(other)));

        // A show: the other device has other numbers for the same episode.
        Item show = app.tv.catalog.shows.get(0);
        mac.set("seen|0|" + name(show) + "|1x2", seen(show, 60).put("show", name(show)).put("ep", "").put("sub", "The second one"));
        until("the episode", () -> !app.tv.db.parts(0, show.key()).isEmpty());
        TvDb.Watched e = app.tv.db.parts(0, show.key()).values().iterator().next();
        assertEquals("Season 1, episode 2, The second one", e.sub);
        assertEquals("1x2", Play.place(e));

        // People.
        List<Tv.Person> l = app.tv.people();
        if (l.size() == 1) app.tv.people(l);
        Tv.Person tom = app.tv.add("Tom", Faces.of(1), false);
        until("Tom is known", () -> mac.v("person|" + tom.id) != null);
        assertEquals(Faces.of(1), mac.v("person|" + tom.id).getString("face"));
        mac.set("person|77", new JSONObject().put("name", "Ada").put("face", Faces.of(3)).put("kids", true));
        until("Ada is here", () -> app.tv.people().size() == 3);
        assertEquals(Faces.of(3), app.tv.people().get(2).face);
        // A colour stays, whoever writes the record next, also a device that has never heard of colours.
        JSONObject ada = mac.v("person|77");
        assertFalse("nobody made one up", ada.has("color"));
        mac.set("person|77", ada.put("color", "Teal").put("admin", false));
        until("the colour", () -> app.tv.set("people", "").contains("\"color\":\"Teal\""));
        mac.set("person|77", new JSONObject().put("name", "Ada B").put("kids", true));
        until("the new name", () -> app.tv.people().get(2).name.equals("Ada B"));
        assertTrue(app.tv.set("people", "").contains("\"color\":\"Teal\""));
        assertEquals(Faces.of(3), app.tv.people().get(2).face);
        until("and home has the colour again", () -> "Teal".equals(mac.v("person|77").optString("color")));
        assertEquals(Faces.of(3), mac.v("person|77").getString("face"));
        assertTrue("and who is no admin", mac.v("person|77").has("admin") && !mac.v("person|77").getBoolean("admin"));
        mac.set("person|" + tom.id, null);
        until("Tom left", () -> app.tv.people().size() == 2);

        // While Home is away nothing is lost.
        if (fake != null) {
            fake.deaf = true;
            watched(film, 444, System.currentTimeMillis());
            until("noticed", () -> app.tv.home.away());
            app.showSettings("Your devices"); idle();
            until("said", () -> shows(Home.AWAY));
            picture("home-away");
            assertTrue(app.tv.home.records.waiting());
            fake.deaf = false;
            app.tv.home.now();
            until("caught up", () -> mac.v("seen|0|" + name(film)) != null && mac.v("seen|0|" + name(film)).getInt("pos") == 444);
        }

        // Another device lets this TV go.
        mac.call("DELETE", "/v1/devices/" + c().getSharedPreferences("home", 0).getString("id", ""), null);
        app.tv.home.now();
        until("told", () -> !app.tv.home.joined());
        app.showSettings("Your devices"); idle();
        assertTrue(shows("Another device took this TV out"));
        // It may come back, and is told what happened meanwhile without anybody pressing anything.
        app.tv.home.join(app.tv.home.look(at), mac.json("POST", "/v1/code", "{}").getString("code"));
        app.tv.home.meet();
        mac.set("person|78", new JSONObject().put("name", "Zoe").put("face", Faces.of(6)).put("kids", false));
        until("it listens again", () -> names().contains("Zoe"));
        assertEquals("nothing here is lost", 444, fake == null ? 444 : app.tv.db.one(0, film.key()).pos);
    }

    @Test public void isLetIn() throws Exception { letIn(fake()); }
    @Test public void isLetInByTheRealOne() throws Exception { letIn(real()); }

    /** A new TV: nothing here yet, everything at home. */
    private void letIn(String at) throws Exception {
        Faces.start(c());
        Other phone = new Other(at, "ffeeddccbbaa0011", "Phone", "phone");
        phone.join("");
        TvDb.Service s = TvTest.service("test", "x");
        String sid = Records.sid(s);
        phone.set("person|0", new JSONObject().put("name", "Anna").put("face", Faces.of(4)).put("kids", false));
        phone.set("person|1234567890", new JSONObject().put("name", "Ben").put("face", Faces.of(5)).put("kids", false));
        phone.set("service|" + sid, new JSONObject().put("type", "xtream").put("name", "At home").put("addresses", new JSONArray().put(s.server)).put("user", s.user).put("pass", s.pass).put("url", "").put("guide", "").put("on", true));
        phone.set("seen|0|" + sid + ":1:nowhere", new JSONObject().put("name", "A Trip to the Moon").put("year", 1902).put("icon", "").put("pos", 300).put("len", 840).put("done", false).put("ver", sid + ":1:nowhere"));
        c().getSharedPreferences("tv", 0).edit().remove("start").commit();
        launch(at);
        assertTrue(app.screen() instanceof WelcomeScreen);
        press(RIGHT); assertEquals("Sign in to my home", label(focus()));
        press(OK);
        until("the code for the phone", () -> shows("Scan with your phone"));
        picture("home-scan");
        assertEquals("Type a code", label(focus()));
        // The same question is on every open device.
        JSONObject q = phone.json("GET", "/v1/wait?since=999999&known=", null).getJSONArray("asks").getJSONObject(0);
        assertTrue(shows(q.getString("match")));
        press(OK);
        assertTrue(shows("Type the code"));
        picture("home-type");
        for (char d : "000000".toCharArray()) press(KeyEvent.KEYCODE_0 + d - '0');
        until("a wrong code", () -> shows("wrong or too old"));
        press(BACK);
        until("the picture again", () -> shows("Scan with your phone"));
        JSONArray a = phone.json("GET", "/v1/wait?since=999999&known=", null).getJSONArray("asks");
        for (int i = 0; i < a.length(); i++) phone.call("POST", "/v1/ask/" + a.getJSONObject(i).getString("ask"), "{\"ok\":true}");
        until("in", () -> app.tv.home.joined() && app.screen() instanceof WhoScreen);
        assertEquals("[Anna, Ben]", names());
        assertEquals(Faces.of(4), app.tv.people().get(0).face);
        until("the service came by itself", () -> app.tv.services.size() == 1 && app.tv.ready && app.tv.doing == null && !app.tv.catalog.movies.isEmpty());
        assertEquals("At home", app.tv.services.get(0).name);
        assertEquals(sid, app.tv.services.get(0).sid);
        Item film = app.tv.catalog.movies.get(0);
        // Another service has it under another number: name and year find it.
        phone.set("seen|0|aaaaaaaaaaaaaaaa:1:9", new JSONObject().put("name", film.name).put("year", (int) film.year).put("icon", "").put("pos", 222).put("len", 5000).put("done", false).put("ver", "aaaaaaaaaaaaaaaa:1:9"));
        until("found by its name", () -> app.tv.db.one(0, film.key()) != null);
        assertEquals(222, app.tv.db.one(0, film.key()).pos);
        assertEquals("A title that is not here stays at home", 300, phone.v("seen|0|" + sid + ":1:nowhere").getInt("pos"));
        app.tv.db.unwatch(0, film.key());
        until("removing it removes that record", () -> phone.gone("seen|0|aaaaaaaaaaaaaaaa:1:9"));

        // Now somebody else wants in.
        app.goHome(); idle();
        Other mac = new Other(at, "0123456789abcdef", "MacBook", "computer");
        JSONObject ask = mac.json("POST", "/v1/ask", "{\"device\":{\"id\":\"0123456789abcdef\",\"name\":\"MacBook\",\"kind\":\"computer\"}}");
        until("the question", () -> app.panel() != null && shows("Let MacBook in?"));
        assertTrue(shows(ask.getString("match")));
        picture("home-question");
        press(OK);
        String[] said = {""};                                       // Home says yes once, with the token
        until("let in", () -> said[0].equals("yes") || (said[0] = mac.json("GET", "/v1/ask/" + ask.getString("ask") + "?secret=" + ask.getString("secret"), null).getString("state")).equals("yes"));
        // One that is answered elsewhere goes away.
        JSONObject two = mac.json("POST", "/v1/ask", "{\"device\":{\"id\":\"0123456789abcde0\",\"name\":\"Tablet\",\"kind\":\"tablet\"}}");
        until("the next question", () -> app.panel() != null && shows("Let Tablet in?"));
        phone.call("POST", "/v1/ask/" + two.getString("ask"), "{\"ok\":false}");
        until("gone by itself", () -> app.panel() == null);

        // Removed there, removed here; and this TV can leave.
        phone.set("service|" + sid, null);
        until("the service went", () -> app.tv.services.isEmpty());
        assertEquals("what was watched on it stays at home", 300, phone.v("seen|0|" + sid + ":1:nowhere").getInt("pos"));
        app.tv.home.leave();
        until("one less", () -> phone.call("GET", "/v1/devices", null).indexOf("\"tv\"") < 0);
        assertFalse(app.tv.home.joined());
        assertEquals("[Anna, Ben]", names());
    }

    /** What the admin set and what was watched goes both ways, and only the admin lets devices in. */
    @Test public void theAdminDecides() throws Exception {
        String at = fake(), day = new java.text.SimpleDateFormat("yyyy-MM-dd", java.util.Locale.ROOT).format(new java.util.Date());
        Other phone = new Other(at, "ffeeddccbbaa0011", "Phone", "phone");
        phone.join("");
        Faces.start(c());
        phone.set("person|0", new JSONObject().put("name", "Anna").put("kids", false));
        phone.set("person|9", new JSONObject().put("name", "Ben").put("kids", false).put("admin", false));
        phone.set("limit|9", new JSONObject().put("age", 12).put("settings", false));
        phone.set("service|" + Records.sid("link"), new JSONObject().put("type", "link").put("name", "Links").put("addresses", new JSONArray()).put("on", true).put("links", new JSONArray().put(new JSONObject().put("name", "Nosferatu").put("url", "http://films.example/n.mp4").put("live", false))));
        // Before it knew the others, this TV had a Ben of its own, with a limit.
        c().getSharedPreferences("tv", 0).edit().putString("people", "[{\"id\":0,\"name\":\"Anna\"},{\"id\":5,\"name\":\"Ben\"}]").putString("bells:5", "[{\"i\":4242,\"n\":\"The Pipes Return\",\"d\":\"2099-01-16\"}]").commit();
        launch(at);
        Tv tv = app.tv;
        tv.db.keep("used|5|" + day + "|aa", new JSONObject().put("min", 20));
        tv.db.keep("used|5|2020-01-01|aa", new JSONObject().put("min", 90));
        int[] told = {0};
        tv.home.records.limited = () -> told[0]++;
        tv.home.join(tv.home.look(at), phone.json("POST", "/v1/code", "{}").getString("code"));
        tv.home.meet();
        assertEquals("one Ben", "[Anna, Ben]", names());
        assertEquals(12, tv.db.kept("limit|9").getInt("age"));
        assertTrue(told[0] > 0);
        until("his minutes, under his number", () -> phone.v("used|9|" + day + "|aa") != null && phone.v("used|9|" + day + "|aa").getInt("min") == 20);
        assertNull("days long gone are nobody's business", phone.v("used|9|2020-01-01|aa"));
        until("his bell", () -> phone.v("bell|9|4242") != null);
        until("the link", () -> tv.services.size() == 1 && tv.doing == null && tv.ready && tv.catalog.movies.size() == 1);
        assertEquals("Nosferatu", tv.catalog.movies.get(0).name);
        phone.set("bell|9|4242", null);
        until("no bell", () -> tv.set("bells:9", "").equals("[]"));
        tv.db.keep("limit|9", new JSONObject().put("age", 7));
        until("the new limit", () -> phone.v("limit|9") != null && phone.v("limit|9").optInt("age") == 7);
        phone.set("limit|9", null);
        until("no limit", () -> tv.db.kept("limit|9") == null);
        // The admin stays until somebody else is one.
        phone.set("person|0", null);
        until("Anna is still there, and at home again", () -> phone.v("person|0") != null);
        assertEquals("[Anna, Ben]", names());

        // Ben sits here: no devices in the settings, and the admin's PIN for a new one.
        assertTrue(tv.isAdmin());
        tv.pin("1234");
        for (Tv.Person p : tv.people()) if (p.id == 9) tv.become(p);
        assertFalse(tv.isAdmin());
        app.showSettings("Your devices"); idle();
        assertFalse(shows("Your devices"));
        app.goHome(); idle();
        Other mac = new Other(at, "0123456789abcdef", "MacBook", "computer");
        JSONObject ask = mac.json("POST", "/v1/ask", "{\"device\":{\"id\":\"0123456789abcdef\",\"name\":\"MacBook\",\"kind\":\"computer\"}}");
        until("the question", () -> app.panel() != null && shows("Let MacBook in?"));
        assertTrue(shows("Not now"));
        press(OK);
        until("the PIN", () -> app.screen() instanceof SmallScreens.Pin);
        assertTrue(shows("Only the admin lets devices in."));
        picture("home-admin");
        assertEquals("not in yet", 1, phone.json("GET", "/v1/wait?since=999999&known=", null).getJSONArray("asks").length());
        for (char d : "1234".toCharArray()) press(KeyEvent.KEYCODE_0 + d - '0');
        String[] said = {""};
        until("let in", () -> said[0].equals("yes") || (said[0] = mac.json("GET", "/v1/ask/" + ask.getString("ask") + "?secret=" + ask.getString("secret"), null).getString("state")).equals("yes"));
    }

    @Test public void signsIn() throws Exception { signIn(fake()); }
    @Test public void signsInToTheRealOne() throws Exception {
        String at = real();
        Other x = new Other(at, "ffeeddccbbaa0011", "Phone", "phone");
        x.call("POST", "/v1/login", "{\"name\":\"x\"}");
        Assume.assumeTrue("this Home has no logins yet", x.code == 200);
        signIn(at);
    }

    private static final String WORDS = "correct horse caf\u00e9";
    private android.widget.EditText box(String name) { View f = focus(); assertEquals(name, label(f)); return (android.widget.EditText) f; }

    /** A new TV, the name and the password of somebody who is not the admin, and has a PIN. */
    private void signIn(String at) throws Exception {
        Faces.start(c());
        Other phone = new Other(at, "ffeeddccbbaa0011", "Phone", "phone");
        phone.join("");
        phone.set("person|0", new JSONObject().put("name", "Anna").put("kids", false));
        phone.set("person|7", new JSONObject().put("name", "Sam").put("kids", false));
        phone.set("pin|7", new JSONObject().put("salt", "000102030405060708090a0b0c0d0e0f").put("hash", Records.pin("1234", "000102030405060708090a0b0c0d0e0f")));
        TvDb.Service s = TvTest.service("test", "x");
        phone.set("service|" + Records.sid(s), new JSONObject().put("type", "xtream").put("name", "At home").put("addresses", new JSONArray().put(s.server)).put("user", s.user).put("pass", s.pass).put("url", "").put("guide", "").put("on", true));
        phone.call("PUT", "/v1/logins/7", Login.make("Sam", WORDS).toString());
        assertEquals(200, phone.code);
        c().getSharedPreferences("tv", 0).edit().remove("start").commit();
        launch(at);
        press(RIGHT); assertEquals("Sign in to my home", label(focus())); press(OK);
        until("both ways in", () -> shows("Scan with your phone") && shows("Your phone shows"));
        picture("login-empty");
        // The phone remote writes into the field with the highlight, then into the next one.
        Handset h = new Handset(app);
        java.lang.reflect.Method field = Handset.class.getDeclaredMethod("field"), type = Handset.class.getDeclaredMethod("type", String.class, String.class, boolean.class);
        field.setAccessible(true); type.setAccessible(true);
        JSONObject f = (JSONObject) field.invoke(h);
        assertEquals("Name", f.getString("label")); assertFalse(f.getBoolean("secret"));
        assertEquals("", type.invoke(h, f.getString("id"), " sam ", true)); idle();
        assertEquals("Password", label(focus()));
        f = (JSONObject) field.invoke(h);
        assertEquals("Password", f.getString("label")); assertTrue(f.getBoolean("secret"));
        assertEquals("", type.invoke(h, f.getString("id"), "wrong one", false)); idle();
        assertEquals("the phone never gets it back", "", ((JSONObject) field.invoke(h)).getString("text"));
        press(DOWN); assertEquals("Sign in", label(focus())); press(UP);
        // The eye.
        press(RIGHT); assertEquals("Show the password", label(focus())); press(OK); assertEquals("Hide the password", label(focus())); picture("login-shown");
        press(LEFT); assertEquals("", ((JSONObject) field.invoke(h)).getString("text"));
        press(DOWN, OK);
        until("wrong", () -> shows("The name or the password is wrong."));
        assertFalse(app.tv.home.joined()); assertTrue("the code for the phone is still there", shows("Your phone shows"));
        picture("login-wrong");
        press(UP);
        for (int i = 0; i < 4; i++) { press(DOWN, OK); until("an answer", () -> !shows("One moment")); press(UP); }
        press(DOWN, OK);
        until("enough", () -> shows("Too many tries. Wait"));
        picture("login-many");
        // Somebody else's name is not stopped by that.
        phone.call("PUT", "/v1/logins/7", Login.make("Samuel", WORDS).toString());
        press(UP, UP); box("Name").setText("samuel"); press(DOWN); box("Password").setText("correct horse cafe\u0301"); press(DOWN); picture("login-tv"); press(OK);
        until("in, without the PIN", () -> app.tv.home.joined() && app.screen() instanceof HomeScreen);
        assertEquals(7, app.tv.who()); assertFalse(app.tv.locked()); assertFalse(app.tv.isAdmin()); assertTrue(app.tv.hasPin(7));
        until("the service came", () -> app.tv.services.size() == 1 && app.tv.ready && app.tv.doing == null && !app.tv.catalog.movies.isEmpty());
        for (java.util.Map.Entry<String, ?> e : c().getSharedPreferences("home", 0).getAll().entrySet()) assertFalse("the password is nowhere", String.valueOf(e.getValue()).contains("horse"));
        for (java.util.Map.Entry<String, ?> e : c().getSharedPreferences("tv", 0).getAll().entrySet()) assertFalse("the password is nowhere", String.valueOf(e.getValue()).contains("horse"));
    }

    /** The first one makes the login of the admin, who makes one for each other person. */
    @Test public void makesLogins() throws Exception { make(fake()); }
    @Test public void makesLoginsOnTheRealOne() throws Exception {
        String at = real();
        Other x = new Other(at, "ffeeddccbbaa0011", "Phone", "phone");
        x.call("POST", "/v1/login", "{\"name\":\"x\"}");
        Assume.assumeTrue("this Home has no logins yet", x.code == 200);
        make(at);
    }
    private void make(String at) throws Exception {
        c().getSharedPreferences("tv", 0).edit().putString("people", "[{\"id\":0,\"name\":\"Anna\"},{\"id\":5,\"name\":\"Ben\"}]").commit();
        launch(at);
        service();
        app.go(new JoinScreen(app, () -> app.showSettings("Your devices"))); idle();
        until("found", () -> shows("Not now")); press(OK);
        until("make your login", () -> app.screen() instanceof LoginScreen);
        assertTrue(shows("Make your login"));
        box("New password").setText("short"); press(DOWN, OK);
        assertTrue(shows("at least 6 characters"));
        box("New password").setText(WORDS); press(DOWN, OK);
        until("made", () -> app.screen() instanceof SettingsScreen);
        assertEquals("Anna", app.tv.home.logins().get(0));
        app.go(new PeopleScreen(app, app.tv.people().get(1))); idle();
        until("Ben has none", () -> shows("Sign in") && shows("Off"));
        press(RIGHT);
        for (int i = 0; i < 12 && !label(focus()).equals("Sign in"); i++) press(DOWN);
        picture("login-people");
        press(OK);
        assertTrue(shows("Sign in for Ben"));
        press(UP); box("Name").setText("anna"); press(DOWN); box("New password").setText(WORDS); press(DOWN, OK);
        until("Anna has that name", () -> shows("Somebody else has that name already."));
        press(UP, UP); box("Name").setText("Benny"); picture("login-ben"); press(DOWN, DOWN, OK);
        until("back", () -> app.screen() instanceof PeopleScreen && shows("Benny"));
        Other mac = new Other(at, "0123456789abcdef", "MacBook", "computer");
        JSONObject n = mac.json("POST", "/v1/login", "{\"name\":\"benny\"}");
        JSONObject r = mac.json("POST", "/v1/login/" + n.getString("nonce"), new JSONObject().put("proof", Login.proof(Login.key(WORDS, n.getString("salt"), n.getInt("rounds")), n.getString("nonce"), mac.id)).put("device", new JSONObject().put("id", mac.id).put("name", "MacBook").put("kind", "computer")).toString());
        assertEquals("5", r.getString("who"));
        // Taking it away.
        press(OK); until("his page", () -> app.screen() instanceof LoginScreen); String was = label(focus()); press(DOWN); was += ", " + label(focus()); press(DOWN); assertEquals(was, "Take it away", label(focus())); press(OK);
        until("none again", () -> app.screen() instanceof PeopleScreen && !shows("Benny"));
        assertNull(app.tv.home.logins().get(5));
    }

    /** What starts, ends: no thread and no call are left when the app goes to the back, and a TV that never joined has none at all. */
    @Test public void restsInTheBackground() throws Exception {
        String at = fake();
        Other phone = new Other(at, "ffeeddccbbaa0011", "Phone", "phone");
        phone.join("");
        launch(at);
        assertEquals("alone, it does nothing", 0, threads());
        Home.Found f = app.tv.home.look(at);
        app.tv.home.join(f, phone.json("POST", "/v1/code", "{}").getString("code"));
        app.tv.home.meet();
        until("it listens", () -> fake.waiting > 0);
        on.pause().stop();
        until("silence", () -> threads() == 0 && fake.waiting <= 1);
        on.restart().start().resume();
        phone.set("person|5", new JSONObject().put("name", "Eva").put("face", Faces.of(1)).put("kids", false));
        until("and again", () -> names().contains("Eva"));
    }
    private static int threads() { int n = 0; for (Thread t : Thread.getAllStackTraces().keySet()) if (t.isAlive() && t.getName().startsWith("home")) n++; return n; }

    /** A paused film must not call back somebody who went on watching elsewhere. */
    @Test public void aPausedFilmIsNoNews() throws Exception {
        String at = fake();
        launch(at);
        Home h = app.tv.home;
        TvDb.Watched w = new TvDb.Watched();
        w.key = "1:1:1"; w.pos = 100;
        assertTrue(h.moved(w) && h.moved(w));                     // alone, everything is kept as before
        h.join(h.look(at), "");
        assertFalse(h.moved(w));
        w.pos = 110;
        assertTrue(h.moved(w));
        assertFalse(h.moved(w));
    }

    @Test public void saysWhatIsWrong() throws Exception {
        launch("127.0.0.1:1");
        app.go(new JoinScreen(app, () -> { })); idle();
        until("nothing there", () -> shows("was not found"));
        picture("home-none");
        assertEquals("Search again", label(focus()));
        press(BACK);
        assertTrue(app.screen() instanceof HomeScreen);
        assertNull(Home.near("8.8.8.8"));
        app.tv.prefs.edit().remove("test.home").commit();
        try { app.tv.home.look("home.example"); fail(); } catch (Home.No e) { assertTrue(e.getMessage().contains("192.168.1.20")); }
        assertEquals(1, app.screen() instanceof HomeScreen ? 1 : 0);
    }

    private Home.Code code() throws Exception {
        java.lang.reflect.Field f = SettingsScreen.class.getDeclaredField("devices"), g = Devices.class.getDeclaredField("code");
        f.setAccessible(true); g.setAccessible(true);
        return (Home.Code) g.get(f.get(app.screen()));
    }
    private String names() { List<String> l = new ArrayList<>(); for (Tv.Person p : app.tv.people()) l.add(p.name); return l.toString(); }
    private String name(Item t) { return app.tv.service(t.service).sid + ":" + t.kind + ":" + t.xid; }
    private JSONObject seen(Item t, int pos) throws Exception { return new JSONObject().put("name", t.name).put("year", (int) t.year).put("icon", "").put("pos", pos).put("len", 5400).put("done", false).put("ver", name(t)); }
    private void watched(Item t, int pos, long time) {
        TvDb.Watched w = new TvDb.Watched();
        w.key = t.key(); w.parent = ""; w.title = t.name; w.sub = ""; w.icon = ""; w.kind = t.kind; w.pos = pos; w.len = 5400; w.time = time;
        app.tv.db.watch(0, w);
    }

    // ---------------------------------------------------------------- a pretend Home

    private static final class Fake {
        final ServerSocket s = new ServerSocket(0);
        private final Map<String, JSONObject> records = new TreeMap<>(), devices = new TreeMap<>(), asks = new TreeMap<>();
        private final Map<String, Long> revs = new TreeMap<>();
        private final java.util.Random random = new java.util.Random(7);
        private long rev;
        private String code = "", key = "";
        volatile boolean deaf;
        /** By the number of the person: name, salt, rounds, stored. Then the open tries, and the wrong ones for a name. */
        private final Map<String, JSONObject> logins = new TreeMap<>(), tries = new TreeMap<>();
        private final Map<String, Integer> wrong = new TreeMap<>();
        private static String plain(String name) { return java.text.Normalizer.normalize(name.trim(), java.text.Normalizer.Form.NFC).toLowerCase(java.util.Locale.ROOT); }
        private JSONObject login(String name) throws Exception { for (JSONObject o : logins.values()) if (plain(o.getString("name")).equals(plain(name))) return o; return null; }
        /** Straight from docs/home.md, and not with the code of the app. */
        private static boolean right(JSONObject l, String text, String proof) throws Exception {
            byte[] stored = new java.math.BigInteger("1" + l.getString("stored"), 16).toByteArray(), given = new java.math.BigInteger("1" + proof, 16).toByteArray(), key = new byte[32];
            javax.crypto.Mac m = javax.crypto.Mac.getInstance("HmacSHA256");
            m.init(new javax.crypto.spec.SecretKeySpec(stored, 1, 32, "HmacSHA256"));
            byte[] with = m.doFinal(text.getBytes("UTF-8"));
            for (int i = 0; i < 32; i++) key[i] = (byte) (given[i + 1] ^ with[i]);
            return java.util.Arrays.equals(java.security.MessageDigest.getInstance("SHA-256").digest(key), java.util.Arrays.copyOfRange(stored, 1, 33));
        }
        volatile int waiting;

        Fake() throws Exception {
            thread(() -> { while (true) { Socket a = s.accept(); thread(() -> talk(a)); } });
        }
        private interface Job { void run() throws Exception; }
        private static void thread(Job j) { Thread t = new Thread(() -> { try { j.run(); } catch (Exception ignored) { } }); t.setDaemon(true); t.start(); }

        private String hex(int n) { StringBuilder b = new StringBuilder(); while (b.length() < n) b.append(Integer.toHexString(random.nextInt(16))); return b.toString(); }

        private void talk(Socket k) throws Exception {
            try (Socket x = k) {
                if (deaf) return;
                InputStream in = x.getInputStream();
                StringBuilder h = new StringBuilder();
                while (h.indexOf("\r\n\r\n") < 0) { int c = in.read(); if (c < 0) return; h.append((char) c); }
                String[] l = h.toString().split("\r\n"), r = l[0].split(" ");
                int n = 0;
                String token = "";
                for (String s : l) { if (s.toLowerCase().startsWith("content-length:")) n = Integer.parseInt(s.substring(15).trim()); if (s.startsWith("Authorization: Bearer ")) token = s.substring(22); }
                byte[] b = new byte[n];
                for (int i = 0; i < n; ) i += in.read(b, i, n - i);
                Object[] a = answer(r[0], r[1], token, n == 0 ? new JSONObject() : new JSONObject(new String(b, "UTF-8")));
                if (deaf) return;
                byte[] o = String.valueOf(a[1]).getBytes("UTF-8");
                x.getOutputStream().write(("HTTP/1.1 " + a[0] + " x\r\nContent-Type: application/json\r\nContent-Length: " + o.length + "\r\nConnection: close\r\n\r\n").getBytes());
                x.getOutputStream().write(o);
            }
        }
        private static Object[] no(int code, String why) { return new Object[]{code, "{\"why\":\"" + why + "\"}"}; }

        private String in(JSONObject d) throws Exception { String t = hex(64); devices.put(d.getString("id"), new JSONObject(d.toString()).put("token", t).put("seen", System.currentTimeMillis())); code = key = ""; return t; }

        private Object[] answer(String method, String path, String token, JSONObject b) throws Exception {
            String at = "192.168.1.20:18333";
            synchronized (this) {
                if (path.equals("/v1/hello")) return new Object[]{200, new JSONObject().put("app", "lectusplay-home").put("v", 1).put("id", "0011223344556677").put("name", "LectusPlay Home").put("new", devices.isEmpty()).put("logins", !logins.isEmpty()).put("now", System.currentTimeMillis())};
                if (path.equals("/v1/join")) {
                    if (!devices.isEmpty() && (code.isEmpty() || !code.equals(b.optString("code")) && !key.equals(b.optString("key", "-")))) return no(403, "code");
                    return new Object[]{200, new JSONObject().put("token", in(b.getJSONObject("device")))};
                }
                if (path.equals("/v1/ask")) {
                    if (devices.isEmpty()) return no(409, "new");
                    String id = hex(16);
                    JSONObject q = new JSONObject().put("ask", id).put("secret", hex(32)).put("match", "" + (10 + random.nextInt(90))).put("at", at);
                    asks.put(id, new JSONObject(q.toString()).put("device", b.getJSONObject("device")).put("state", "wait"));
                    notifyAll();
                    return new Object[]{200, q};
                }
                if (path.startsWith("/v1/ask/") && path.contains("secret=")) {
                    JSONObject q = asks.get(path.substring(8, 24));
                    if (q == null || !path.endsWith(q.getString("secret"))) return new Object[]{200, new JSONObject().put("state", "old")};
                    for (long end = System.nanoTime() + 3000000000L; q.getString("state").equals("wait") && System.nanoTime() < end; ) wait(200);
                    JSONObject o = new JSONObject().put("state", q.getString("state"));
                    if (o.getString("state").equals("yes")) { o.put("token", in(q.getJSONObject("device"))); asks.remove(q.getString("ask")); }
                    return new Object[]{200, o};
                }
                if (path.equals("/v1/login")) {
                    if (wrong.getOrDefault(plain(b.getString("name")), 0) >= 5) return new Object[]{429, "{\"wait\":290}"};
                    JSONObject l = login(b.getString("name")), q = new JSONObject().put("nonce", hex(32)).put("salt", l == null ? "0123456789abcdef0123456789abcdef" : l.getString("salt")).put("rounds", 100000);
                    tries.put(q.getString("nonce"), new JSONObject().put("name", b.getString("name")));
                    return new Object[]{200, q};
                }
                if (path.startsWith("/v1/login/")) {
                    JSONObject q = tries.remove(path.substring(10)), l = q == null ? null : login(q.getString("name"));
                    if (l == null || !right(l, path.substring(10) + b.getJSONObject("device").getString("id"), b.getString("proof"))) { if (q != null) wrong.merge(plain(q.getString("name")), 1, Integer::sum); return no(403, "login"); }
                    return new Object[]{200, new JSONObject().put("token", in(b.getJSONObject("device"))).put("who", l.getString("who"))};
                }
                boolean known = false;
                for (JSONObject d : devices.values()) known |= d.getString("token").equals(token);
                if (!known) return no(401, "token");
                if (path.equals("/v1/code")) { code = "" + (100000 + random.nextInt(900000)); key = hex(32); return new Object[]{200, new JSONObject().put("code", code).put("key", key).put("at", at)}; }
                if (path.equals("/v1/devices")) { JSONArray l = new JSONArray(); for (JSONObject d : devices.values()) { JSONObject o = new JSONObject(d.toString()); o.remove("token"); l.put(o); } return new Object[]{200, l}; }
                if (path.startsWith("/v1/devices/")) { notifyAll(); return devices.remove(path.substring(12)) == null ? no(404, "device") : new Object[]{200, "{}"}; }
                if (path.equals("/v1/logins")) { JSONArray l = new JSONArray(); for (JSONObject o : logins.values()) l.put(new JSONObject().put("who", o.getString("who")).put("name", o.getString("name"))); return new Object[]{200, l}; }
                if (path.startsWith("/v1/logins/")) {
                    String who = path.substring(11);
                    if (method.equals("DELETE")) return logins.remove(who) == null ? no(404, "who") : new Object[]{200, "{}"};
                    JSONObject had = login(b.getString("name"));
                    if (had != null && !had.getString("who").equals(who)) return no(409, "name");
                    logins.put(who, new JSONObject(b.toString()).put("who", who));
                    return new Object[]{200, "{}"};
                }
                if (path.startsWith("/v1/ask/")) {
                    JSONObject q = asks.get(path.substring(8));
                    if (q == null || !q.getString("state").equals("wait")) return no(404, "ask");
                    q.put("state", b.getBoolean("ok") ? "yes" : "no");
                    notifyAll();
                    return new Object[]{200, "{}"};
                }
                if (path.startsWith("/v1/wait")) {
                    long since = Long.parseLong(path.replaceAll(".*since=(\\d+).*", "$1"));
                    String has = path.contains("known=") ? path.substring(path.indexOf("known=") + 6) : "";
                    waiting++;
                    try {
                        for (long end = System.nanoTime() + 4000000000L; ; wait(100)) {
                            JSONArray l = new JSONArray();
                            List<String> ids = new ArrayList<>();
                            for (JSONObject q : asks.values()) if (q.getString("state").equals("wait")) { ids.add(q.getString("ask")); l.put(new JSONObject().put("ask", q.getString("ask")).put("match", q.getString("match")).put("name", q.getJSONObject("device").getString("name")).put("kind", q.getJSONObject("device").getString("kind"))); }
                            if (rev != since || !String.join(",", ids).equals(has) || System.nanoTime() > end) return new Object[]{200, new JSONObject().put("rev", rev).put("asks", l)};
                        }
                    } finally { waiting--; }
                }
                if (!path.equals("/v1/sync")) return no(404, "path");
                long since = b.getLong("since"), now = System.currentTimeMillis();
                List<String> mine = new ArrayList<>();
                JSONArray set = b.getJSONArray("set"), out = new JSONArray();
                for (int i = 0; i < set.length(); i++) {
                    JSONObject r = set.getJSONObject(i), had = records.get(r.getString("k"));
                    if (r.getLong("t") > now + 60000) r.put("t", now); else mine.add(r.getString("k"));
                    String a = r.isNull("v") ? "" : Records.text(r.get("v")), h = had == null || had.isNull("v") ? "" : Records.text(had.get("v"));
                    if (had != null && (had.getLong("t") > r.getLong("t") || had.getLong("t") == r.getLong("t") && h.compareTo(a) >= 0)) { mine.remove(r.getString("k")); if (since >= revs.get(r.getString("k"))) out.put(had); continue; }
                    records.put(r.getString("k"), r);
                    revs.put(r.getString("k"), ++rev);
                }
                for (Map.Entry<String, Long> e : revs.entrySet()) if (e.getValue() > since && !mine.contains(e.getKey())) out.put(records.get(e.getKey()));
                notifyAll();
                return new Object[]{200, new JSONObject().put("rev", rev).put("now", now).put("set", out)};
            }
        }
    }
}
