package dev.couch.browser;

import static org.junit.Assert.*;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.view.KeyEvent;
import android.view.View;
import android.view.ViewGroup;
import android.widget.EditText;
import android.widget.TextView;

import org.json.JSONArray;
import org.json.JSONObject;
import org.junit.After;
import org.junit.AfterClass;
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

import android.media.MediaCodecInfo;
import java.lang.reflect.Field;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.ServerSocket;
import java.net.Socket;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.TimeUnit;

/** Jellyfin and Emby servers, films from LectusPlay Home and single links, against tests/fake_jellyfin.py and small servers of its own. */
@RunWith(RobolectricTestRunner.class)
@Config(sdk = 30, qualifiers = "w960dp-h540dp-television-xhdpi")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
public class JellyfinTest {
    private static final int OK = KeyEvent.KEYCODE_DPAD_CENTER, UP = KeyEvent.KEYCODE_DPAD_UP, DOWN = KeyEvent.KEYCODE_DPAD_DOWN, LEFT = KeyEvent.KEYCODE_DPAD_LEFT, RIGHT = KeyEvent.KEYCODE_DPAD_RIGHT, BACK = KeyEvent.KEYCODE_BACK;
    private static final String JELLY = "http://127.0.0.1:8094", EMBY = "http://127.0.0.1:8093";
    private static final List<Process> servers = new ArrayList<>();
    private ActivityController<MainActivity> tv;
    private MainActivity app;

    @Before public void start() throws Exception {
        Updates.at = "http://127.0.0.1:8099/none/latest";              // never the real releases
        if (servers.isEmpty()) for (String[] x : new String[][]{{"8094", "7394", "0"}, {"8093", "7393", "1"}}) {
            ProcessBuilder b = new ProcessBuilder("python3", new File("../tests/fake_jellyfin.py").getCanonicalPath());
            b.environment().put("PORT", x[0]); b.environment().put("UDP", x[1]); b.environment().put("EMBY", x[2]);
            Process p = b.redirectErrorStream(true).start();
            servers.add(p);
            assertEquals("ready", new java.io.BufferedReader(new java.io.InputStreamReader(p.getInputStream())).readLine());
        }
        androidx.test.platform.app.InstrumentationRegistry.getInstrumentation().setInTouchMode(false);
        Tv.reset();
        
        android.os.SystemClock.setCurrentTimeMillis(System.currentTimeMillis());
        Context c = RuntimeEnvironment.getApplication();
        for (String p : new String[]{"couch", "phones", "device"}) c.getSharedPreferences(p, Context.MODE_PRIVATE).edit().clear().commit();
        c.getSharedPreferences("tv", Context.MODE_PRIVATE).edit().clear().putString("discover", "false").putString("intro", "false").putString("start", Start.DONE).putString("metwho", "true").commit();
        Jellyfin.targets = new InetSocketAddress[]{new InetSocketAddress(InetAddress.getByName("127.0.0.1"), 7394), new InetSocketAddress(InetAddress.getByName("127.0.0.1"), 7393)};
        for (String s : new String[]{JELLY, EMBY}) Http.text(s + "/test/reset");
        tv = Robolectric.buildActivity(MainActivity.class).setup();
        app = tv.get();
        idle();
    }

    @After public void end() { Jellyfin.targets = null;
        try { tv.pause().stop().destroy(); } catch (RuntimeException already) { }
        ShadowLooper.idleMainLooper(1000, TimeUnit.MILLISECONDS);
    }
    @AfterClass public static void stop() { for (Process p : servers) p.destroy(); servers.clear(); }

    // ---------------------------------------------------------------- hands and eyes

    private interface Is { boolean now() throws Exception; }
    private void until(String what, Is x) throws Exception { boolean is = false; for (int i = 0; i < 300 && !(is = x.now()); i++) { Thread.sleep(50); ShadowLooper.idleMainLooper(50, TimeUnit.MILLISECONDS); } assertTrue(what + "; on screen: " + words(app.getWindow().getDecorView()), is || x.now()); idle(); }
    private void idle() { ShadowLooper.idleMainLooper(600, TimeUnit.MILLISECONDS); }
    private View focus() { return app.getWindow().getDecorView().findFocus(); }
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
    private static String label(View v) {
        if (v == null) return "nothing";
        if (v.getContentDescription() != null) return v.getContentDescription().toString();
        if (v instanceof TextView) return ((TextView) v).getText().toString();
        if (v instanceof ViewGroup) for (int i = 0; i < ((ViewGroup) v).getChildCount(); i++) { String s = label(((ViewGroup) v).getChildAt(i)); if (!s.isEmpty()) return s; }
        return "";
    }
    private void type(String s) { EditText f = (EditText) focus(); f.setText(s); f.setSelection(s.length()); }
    private void on(String want) { assertEquals(want, label(focus())); }
    private static String words(View v) {
        if (v.getVisibility() != View.VISIBLE) return "";
        if (v instanceof TextView) return ((TextView) v).getText() + " | ";
        StringBuilder b = new StringBuilder();
        if (v instanceof ViewGroup) for (int i = 0; i < ((ViewGroup) v).getChildCount(); i++) b.append(words(((ViewGroup) v).getChildAt(i)));
        return b.toString();
    }
    private boolean shows(String words) { return words(app.getWindow().getDecorView()).contains(words); }
    private void picture(String name) throws Exception {
        View v = app.getWindow().getDecorView();
        Bitmap b = Bitmap.createBitmap(1920, 1080, Bitmap.Config.ARGB_8888);
        v.draw(new Canvas(b));
        new File("build/sim").mkdirs();
        try (FileOutputStream o = new FileOutputStream("build/sim/" + name + ".png")) { b.compress(Bitmap.CompressFormat.PNG, 100, o); }
    }

    // ---------------------------------------------------------------- the server from behind

    private static JSONArray log(String at) throws Exception { return new JSONArray(Http.text(at + "/test/log")); }
    private static JSONObject asked(JSONArray l, String part) { JSONObject r = null; for (int i = 0; i < l.length(); i++) if (l.optJSONObject(i).optString("p").contains(part)) r = l.optJSONObject(i); return r; }
    private static JSONObject place(String at, String user, String id) throws Exception { return new JSONObject(Http.text(at + "/test/state")).getJSONObject("data").getJSONObject(user).optJSONObject(id); }

    private static TvDb.Service login(String at, String user, String pass) throws Exception {
        TvDb.Service s = new TvDb.Service();
        s.server = at; s.kind = "jellyfin";
        Jellyfin.meet(s);
        s.user = user;
        Jellyfin.enter(s, pass);
        return s;
    }
    private TvDb.Service add(TvDb.Service s) throws Exception {
        Exception[] no = {null};
        app.tv.add(s, (x, why) -> no[0] = why);
        until("the lists of " + s.name, () -> no[0] != null || app.tv.ready && app.tv.doing == null && app.tv.status != null && app.tv.status.over && app.tv.catalog.size() > 0);
        if (no[0] != null) throw no[0];
        for (TvDb.Service o : app.tv.services) if (o.kind.equals(s.kind) && o.server.equals(s.server)) return o;
        throw new AssertionError("not there");
    }
    private TvDb.Service ada() throws Exception { return add(login(JELLY, "ada", "lamp")); }
    private void marks() throws Exception { int n = app.tv.marks.turns; app.tv.marks.soon(); until("the places", () -> app.tv.marks.turns > n); until("no more", () -> app.tv.doing == null); }

    private Item film(String name) { for (Item t : app.tv.catalog.movies) if (t.name.equals(name)) return t; throw new AssertionError("no film " + name); }
    private Item show(String name) { for (Item t : app.tv.catalog.shows) if (t.name.equals(name)) return t; throw new AssertionError("no show " + name); }
    private Item channel(String name) { for (Item t : app.tv.catalog.channels) if (t.name.equals(name)) return t; throw new AssertionError("no channel " + name); }

    // ---------------------------------------------------------------- signing in

    @Test public void whatPeopleType() {
        assertEquals("[http://192.168.1.5, https://192.168.1.5, http://192.168.1.5:8096]", Jellyfin.ways(" 192.168.1.5 ").toString());
        assertEquals("[http://shelf:8096, https://shelf:8096]", Jellyfin.ways("shelf:8096/web/index.html#/home").toString());
        assertEquals("[https://a.example.com/jelly]", Jellyfin.ways("https://a.example.com/jelly/").toString());
        assertEquals("[]", Jellyfin.ways("  ").toString());
    }

    @Test public void signsIn() throws Exception {
        TvDb.Service s = login("127.0.0.1:8094/web/", "ADA", "lamp");
        assertEquals(JELLY, s.server); assertEquals("ada", s.user); assertEquals("Living room shelf", s.name); assertEquals(32, s.pass.length());
        assertFalse(Jellyfin.emby(s)); assertEquals(2, s.ids.split("\n").length);
        assertEquals("[ada, bo]", Jellyfin.people(s).toString());
        Jellyfin.check(s);
        try { login(JELLY, "ada", "wrong"); fail(); } catch (Sync.Problem e) { assertEquals("login", e.kind); assertFalse(e.getMessage().contains("wrong")); }
        try { login("http://127.0.0.1:8099", "ada", "x"); fail(); } catch (Sync.Problem e) { assertTrue(e.getMessage(), e.getMessage().contains("not a Jellyfin or Emby")); }
        try { login("http://127.0.0.1:1", "ada", "x"); fail(); } catch (Sync.Problem e) { assertTrue(e.getMessage(), e.getMessage().contains("No answer")); }
        TvDb.Service e = login(EMBY, "ada", "lamp");
        assertTrue(Jellyfin.emby(e)); assertNull("Emby has no Quick Connect", Jellyfin.code(e));
        e = login(EMBY, "ada", "lamp");
        Jellyfin.check(e);
    }

    @Test public void findsServersAndSignsInWithACode() throws Exception {
        app.go(new Sources(app)); idle();
        on("TV service"); picture("jf-sources");
        press(RIGHT); on("Playlist"); press(RIGHT); on("Media server"); press(DOWN); on("From another device"); press(LEFT); on("Link"); press(LEFT); on("Folder"); press(UP); on("TV service");
        press(RIGHT, RIGHT, OK);
        assertTrue(app.screen() instanceof JellyfinScreen);
        until("both servers", () -> shows("Living room shelf") && shows("Attic"));
        until("the end of the search", () -> shows("In your home"));
        picture("jf-find");
        while (!label(focus()).equals("Living room shelf")) press(label(focus()).equals("Attic") ? DOWN : UP);
        press(OK);
        until("a code", () -> shows("Quick Connect"));
        on("Use a password"); picture("jf-code");
        String w = words(app.getWindow().getDecorView());
        java.util.regex.Matcher m = java.util.regex.Pattern.compile("(\\d{3}) (\\d{3})").matcher(w);
        assertTrue(w, m.find());
        Http.text(JELLY + "/test/approve?code=" + m.group(1) + m.group(2));
        until("the lists", () -> !app.tv.services.isEmpty() && app.tv.catalog.size() > 0 && app.tv.status.over);
        assertTrue(app.screen() instanceof HomeScreen);
        assertEquals("ada", app.tv.services.get(0).user);
        picture("jf-home");
    }

    @Test public void signsInWithAPassword() throws Exception {
        Http.text(JELLY + "/test/quick?on=0");
        app.go(new JellyfinScreen(app, null)); idle();
        until("both", () -> shows("Living room shelf") && shows("Attic"));
        while (!label(focus()).equals("Living room shelf")) press(label(focus()).equals("Attic") ? DOWN : UP);
        press(OK);
        until("the form", () -> shows("Password"));
        assertTrue(shows("ada") && shows("bo"));
        press(UP); on("ada"); press(OK); on("Password");
        type("no"); picture("jf-password");
        press(DOWN); on("Sign in"); press(OK);
        until("it says no", () -> shows("does not know this name"));
        press(UP); type("lamp"); press(DOWN, OK);
        until("the lists", () -> app.tv.catalog.size() > 0 && app.tv.status.over && app.screen() instanceof HomeScreen);
        // Signed out by the server: the same service gets a new key.
        TvDb.Service s = app.tv.services.get(0);
        String key = s.pass;
        Http.text(JELLY + "/test/revoke");
        app.go(new JellyfinScreen(app, s));
        until("the form again", () -> shows("Password") && shows("ada"));
        on("Password"); type("lamp"); press(DOWN, OK);
        until("a new key", () -> !app.tv.services.get(0).pass.equals(key) && app.tv.status.over && app.tv.doing == null);
        assertEquals(1, app.tv.services.size()); assertEquals(s.id, app.tv.services.get(0).id);
    }

    // ---------------------------------------------------------------- lists

    private void everything(String at) throws Exception {
        TvDb.Service s = add(login(at, "ada", "lamp"));
        Catalog c = app.tv.catalog;
        assertEquals("films", 9, c.movies.size()); assertEquals("shows", 2, c.shows.size()); assertEquals("channels", 3, c.channels.size());
        Item m = film("Metropolis");
        assertEquals(1927, m.year); assertNotNull("two files are two versions", m.next); assertNull(m.next.next);
        assertEquals("4 3", m.quality + " " + m.next.quality);
        assertEquals("The General", c.search("general", 7, 5).hits.get(0).item.name);
        assertEquals("by the kind of film", 3, c.search("comedy", 7, 9).others.size());
        JSONObject i = app.tv.sync.info(s, film("The General"));
        assertTrue(i.toString(), i.getJSONObject("info").getString("cast").contains("Buster Keaton")); assertEquals("A. Director", i.getJSONObject("info").getString("director"));
        List<Play.Episode> l = Play.episodes(app.tv, show("The Keeper's Log"));
        assertEquals(9, l.size());
        Play.Episode e = null;
        for (Play.Episode x : l) if (x.season == 1 && x.num == 2) e = x;
        assertEquals("A Light Offshore", e.title); assertEquals("2024-01-08", e.day); assertEquals(46 * 60, e.secs);
        long now = System.currentTimeMillis();
        List<TvDb.Show> g = app.tv.shows(channel("Harbour News"), now - 3600000, now + 7200000);
        assertTrue("a guide", g.size() >= 2);
        assertTrue(g.get(0).title, "Evening news Sport Business tonight".contains(g.get(0).title));
        // The key is only in the table of services, and nowhere an address is kept or shown.
        String key = s.pass;
        try (android.database.Cursor q = app.tv.db.getReadableDatabase().rawQuery("SELECT * FROM item", null)) { while (q.moveToNext()) for (int k = 0; k < q.getColumnCount(); k++) if (q.getType(k) == android.database.Cursor.FIELD_TYPE_STRING) assertFalse(q.getColumnName(k), q.getString(k).contains(key)); }
    }
    @Test public void bringsEverything() throws Exception { everything(JELLY); }
    @Test public void bringsEverythingFromEmby() throws Exception { everything(EMBY); }

    @Test public void withoutLiveChannels() throws Exception {
        add(login(JELLY, "bo", ""));
        assertEquals(9, app.tv.catalog.movies.size()); assertEquals("bo may not watch live TV", 0, app.tv.catalog.channels.size());
    }

    @Test public void saysWhatIsWrong() throws Exception {
        TvDb.Service s = ada();
        Http.text(JELLY + "/test/revoke");
        try { app.tv.sync.update(s, words -> { }); fail(); } catch (Sync.Problem e) { assertEquals("login", e.kind); assertFalse(e.getMessage().contains(s.pass)); }
        for (Exception e : new Exception[]{Jellyfin.problem(new IOException("x " + s.pass), s.server), Jellyfin.problem(new Http.Refused(500, s.pass), s.server)}) assertFalse(e.getMessage().contains(s.pass));
        assertEquals(9, app.tv.catalog.movies.size());
    }

    // ---------------------------------------------------------------- Plex

    private static final String PLEX = "http://127.0.0.1:8089";
    private static void plex() throws Exception {
        if (servers.size() < 3) {
            ProcessBuilder b = new ProcessBuilder("python3", new File("../tests/fake_plex.py").getCanonicalPath());
            b.environment().put("PORT", "8089");
            Process p = b.redirectErrorStream(true).start();
            servers.add(p);
            java.io.BufferedReader r = new java.io.BufferedReader(new java.io.InputStreamReader(p.getInputStream()));
            for (String l; (l = r.readLine()) != null && !l.equals("ready"); ) ;
        }
        Http.text(PLEX + "/test/reset");
        Plex.at = PLEX;
    }
    private TvDb.Service plexed() throws Exception {
        plex();
        Jellyfin.Code c = Plex.code();
        assertNull("nobody typed it yet", Plex.agreed(c));
        Http.text(PLEX + "/test/approve?code=" + c.code);
        Plex.Person p = Plex.agreed(c);
        TvDb.Service s = new TvDb.Service();
        Plex.enter(s, Plex.servers(p.key).get(0), p);
        return add(s);
    }

    @Test public void signsInToPlexWithACode() throws Exception {
        plex();
        app.go(new JellyfinScreen(app, null)); idle();
        for (int i = 0; i < 4 && !label(focus()).equals("Type the address"); i++) press(DOWN);
        press(RIGHT); on("Sign in to Plex"); press(OK);
        until("a code", () -> shows("plex.tv/link") && shows("ABCD"));
        picture("plex-code");
        Http.text(PLEX + "/test/approve?code=ABCD");
        until("the people", () -> shows("Who are you?"));
        on("Ada"); picture("plex-who"); press(DOWN); on("Bo"); press(OK);
        assertTrue(app.screen() instanceof SmallScreens.Pin); picture("plex-pin");
        press(KeyEvent.KEYCODE_9, KeyEvent.KEYCODE_9, KeyEvent.KEYCODE_9, KeyEvent.KEYCODE_9);
        until("it says no", () -> shows("That PIN is not right"));
        press(UP); on("Ada"); press(OK);
        until("the servers", () -> shows("Cabin"));
        on("Shelf"); picture("plex-servers"); press(OK);
        until("the lists", () -> app.tv.catalog.size() > 0 && app.tv.status.over && app.screen() instanceof HomeScreen);
        TvDb.Service s = app.tv.services.get(0);
        assertEquals("Ada", s.user); assertTrue(s.plex()); assertEquals(Records.sid("plex\n" + s.ids.split("\n")[0] + "\n7"), s.sid);
        picture("plex-home");
        String key = s.pass;
        Http.text(PLEX + "/test/revoke");
        try { app.tv.sync.update(s, words -> { }); fail(); } catch (Sync.Problem e) { assertEquals("login", e.kind); assertFalse(e.getMessage().contains(key)); }
    }

    @Test public void plexBringsEverythingAndPlays() throws Exception {
        TvDb.Service s = plexed();
        Catalog c = app.tv.catalog;
        assertEquals("films", 9, c.movies.size()); assertEquals("shows", 2, c.shows.size()); assertEquals(0, c.channels.size());
        Item m = film("Metropolis");
        assertEquals(1927, m.year); assertNotNull("two files are two versions", m.next); assertEquals("4 3", m.quality + " " + m.next.quality);
        JSONObject i = app.tv.sync.info(s, film("The General")).getJSONObject("info");
        assertTrue(i.toString(), i.getString("cast").contains("Buster Keaton") && i.getString("director").equals("A. Director") && i.getJSONArray("extras").length() == 1 && i.getJSONArray("LectusMarks").length() == 2);
        assertEquals("a picture of it", 200, Http.connect(null, i.getJSONArray("backdrop_path").getString(0), 5000).code());
        assertFalse("no key in an address", i.toString().contains(s.pass));
        List<Play.Episode> l = Play.episodes(app.tv, show("The Keeper's Log"));
        assertEquals(9, l.size());
        JSONObject who = Jellyfin.item(s, i.getJSONArray("roles").getJSONObject(0).getString("id"));
        assertEquals("He never smiled.", who.getString("Overview"));
        // ---- as it is, one of two files, made smaller, words beside it, and one that this TV has no decoder for
        Play p = Play.of(app.tv, m);
        Playing g = Playing.open(app.tv, p, false);
        assertFalse(g.converted); assertFalse(g.url.contains(s.pass)); assertEquals(2160, g.high);
        assertEquals("the key goes in a header instead", 200, Http.connect(null, g.url, 5000).code());
        assertTrue(Keys.given(g.url, s), Keys.given(g.url, s).contains("/library/parts/") && Keys.given(g.url, s).endsWith(s.pass));
        assertTrue(g.parts(p, null, new ArrayList<>())); assertNotNull(g.sheets);
        assertEquals("a small picture along it", 200, Http.connect(null, g.sheets.url(s, 3), 5000).code());
        p.version = 3;
        g = Playing.open(app.tv, p, false);
        assertTrue(g.url, g.converted && g.url.contains("videoResolution=1280x720") && !g.url.contains(s.pass)); assertTrue(Http.text(g.url).startsWith("#EXTM3U"));
        assertTrue("no decoder for it", Playing.open(app.tv, Play.of(app.tv, film("Detour")), false).converted);
        assertTrue("two discs", Playing.open(app.tv, Play.of(app.tv, film("Safety Last!")), false).url.contains("partIndex=-1"));
        g = Playing.open(app.tv, Play.of(app.tv, film("Charade")), false);
        assertEquals(1, g.subtitles.size()); assertTrue(Http.text(g.subtitles.get(0).uri.toString()).contains("-->"));
        // ---- places: those it has come here, and what is seen here goes there
        marks();
        assertEquals(1800, app.tv.db.one(app.tv.who(), film("Nosferatu").key()).pos);
        Item t = film("The General");
        g = Playing.open(app.tv, Play.of(app.tv, t), false);
        g.at(app.tv, 1000, false); g.at(app.tv, 900000, true); g.over(1000000);
        until("told", () -> place(PLEX, "ada", t.xid) != null && place(PLEX, "ada", t.xid).getInt("pos") == 1000);
        Jellyfin.mark(s, t.xid, 0, true);
        assertEquals(1, place(PLEX, "ada", t.xid).getInt("played"));
        // ---- the router gave it another address: plex.tv knows the new one
        Http.text(PLEX + "/test/moved?on=1");
        app.tv.sync.update(s, words -> { });
        assertEquals(9, app.tv.catalog.movies.size());
        assertFalse(Http.text(PLEX + "/test/log").contains(s.pass));
    }

    // ---------------------------------------------------------------- playing

    @Test public void opensFilesAsTheyAreOrConverted() throws Exception {
        TvDb.Service s = ada();
        Play p = Play.of(app.tv, film("Metropolis"));
        List<String> names = new ArrayList<>();
        for (Play.Version v : p.versions) names.add(v.label);
        assertEquals("[4K HDR, Full HD, Full HD, HD, Small]", names.toString());
        Playing g = Playing.open(app.tv, p, false);
        assertFalse(g.converted); assertTrue(g.url, g.url.contains("static=true")); assertFalse("no key in an address", g.url.contains(s.pass));
        assertEquals("the key goes in a header instead", 200, Http.connect(null, g.url, 5000).code());
        assertTrue(Keys.given(g.url, s).contains(s.pass));
        p.version = 1;
        assertTrue(Playing.open(app.tv, p, false).url.contains("mediaSourceId=" + Jellyfin.file(p.now().item.xid)));
        p.version = 3;
        log(JELLY);
        g = Playing.open(app.tv, p, false);
        assertTrue(g.converted); assertTrue(g.url, g.url.contains("master.m3u8")); assertFalse(g.url.contains(s.pass));
        assertEquals(4000000, asked(log(JELLY), "PlaybackInfo").getJSONObject("body").getInt("MaxStreamingBitrate"));
        assertEquals(2160, g.high); assertEquals(50000000, g.bits); assertEquals("German", g.sounds.get(0)[0]); assertEquals("English", g.sounds.get(1)[0]);
        // Only one sound comes with what the server makes: the one that was heard, or the one in the viewer's language.
        p.sound = 1; Playing.open(app.tv, p, false);
        assertEquals(2, asked(log(JELLY), "PlaybackInfo").getJSONObject("body").getInt("AudioStreamIndex"));
        p.sound = -1; app.tv.keep("audiolang", "en"); Playing.open(app.tv, p, false);
        assertEquals(2, asked(log(JELLY), "PlaybackInfo").getJSONObject("body").getInt("AudioStreamIndex"));
        app.tv.keep("audiolang", "de"); Playing.open(app.tv, p, false);
        assertFalse(asked(log(JELLY), "PlaybackInfo").getJSONObject("body").has("AudioStreamIndex"));
        assertTrue(Http.text(g.url).startsWith("#EXTM3U"));
        Play d = Play.of(app.tv, film("Detour"));
        assertTrue("no decoder for it", Playing.open(app.tv, d, false).converted);
        g = Playing.open(app.tv, Play.of(app.tv, film("Charade")), false);
        assertEquals(1, g.subtitles.size()); assertEquals("fr", g.subtitles.get(0).language.substring(0, 2)); assertFalse(g.subtitles.get(0).uri.toString().contains(s.pass));
        assertTrue(Http.text(g.subtitles.get(0).uri.toString()).contains("-->"));
        assertFalse(Playing.open(app.tv, Play.of(app.tv, channel("Harbour News")), false).converted);
        g = Playing.open(app.tv, Play.of(app.tv, channel("Pitch One")), false);
        assertTrue(g.converted);
        String line = android.net.Uri.parse(g.url).getQueryParameter("LiveStreamId");
        assertTrue("open there", new JSONObject(Http.text(JELLY + "/test/state")).getJSONObject("opened").has(line));
        g.over(0);
        until("closed", () -> !new JSONObject(Http.text(JELLY + "/test/state")).getJSONObject("opened").has(line));
    }

    @Test public void playsAndTellsTheServer() throws Exception {
        ada();
        Item t = film("The General");
        log(JELLY);
        app.playMovie(t);
        until("the player", () -> app.screen() instanceof PlayerScreen);
        JSONArray[] l = {new JSONArray()};
        until("it is asked for", () -> { JSONArray a = log(JELLY); for (int i = 0; i < a.length(); i++) l[0].put(a.get(i)); return asked(l[0], "/stream") != null; });
        assertEquals("ada", asked(l[0], "/stream").getString("user")); assertEquals("The General", app.tv.catalog.get(t.key()).name);
        press(BACK); if (app.screen() instanceof PlayerScreen) press(BACK);
        // What the server is told, in order.
        Playing g = Playing.open(app.tv, Play.of(app.tv, t), false);
        log(JELLY);
        g.at(app.tv, 1000, false); g.at(app.tv, 900000, true); g.over(1000000);
        until("told", () -> place(JELLY, "ada", t.xid) != null && place(JELLY, "ada", t.xid).getInt("pos") == 1000);
        JSONArray a = log(JELLY);
        List<String> said = new ArrayList<>();
        for (int i = 0; i < a.length(); i++) if (a.getJSONObject(i).getString("p").startsWith("/Sessions")) said.add(a.getJSONObject(i).getString("p"));
        assertEquals("[/Sessions/Playing, /Sessions/Playing/Progress, /Sessions/Playing/Stopped]", said.toString());
        assertEquals("DirectPlay", asked(a, "/Stopped").getJSONObject("body").getString("PlayMethod"));
        app.tv.keep("keep:tv", false);
        g = Playing.open(app.tv, Play.of(app.tv, t), false);
        log(JELLY); g.at(app.tv, 1000, false); g.over(5000); Thread.sleep(300);
        assertNull("nothing is kept, so nothing is told", asked(log(JELLY), "/Sessions"));
    }

    @Test public void knowsTheIntro() throws Exception {
        for (String at : new String[]{JELLY, EMBY}) {
            TvDb.Service s = login(at, "ada", "lamp");
            add(s);
        }
        TvDb.Service j = app.tv.services.get(0);
        for (TvDb.Service s : app.tv.services) {
            JSONObject to = new JSONObject();
            String id = null;
            JSONObject all = new JSONObject(Http.text(s.server + "/test/items"));
            for (java.util.Iterator<String> i = all.keys(); i.hasNext(); ) { String k = i.next(); if (k.startsWith("Movie") && k.endsWith("The General")) id = all.getString(k); }
            Jellyfin.parts(s, id, Jellyfin.item(s, id), to);
            assertEquals(s.name, "12 45", to.getString("intro_start") + " " + to.getString("intro_end"));
            assertEquals(s.name, s == j ? "4600" : "150", to.getString("credits_start"));
        }
    }

    // ---------------------------------------------------------------- places, both ways

    @Test public void whoseWordCounts() {
        Marks.State no = Marks.State.of(0, 0, false), seen = Marks.State.of(0, 100, true), half = Marks.State.of(3000, 6000, false), later = Marks.State.of(4000, 6000, false);
        assertTrue(Marks.State.of(100, 6000, false).none()); assertTrue(Marks.State.of(5600, 6000, false).done);
        assertEquals(Marks.SAME, Marks.decide(half, 5, Marks.State.of(3010, 6000, false), 9, no, false));
        assertEquals("only new there", Marks.TAKE, Marks.decide(no, 0, half, 9, no, false));
        assertEquals("only new here", Marks.TELL, Marks.decide(half, 9, no, 0, no, false));
        assertEquals("seen elsewhere", Marks.TAKE, Marks.decide(half, 5, seen, 9, half, false));
        assertEquals("taken back there", Marks.TAKE, Marks.decide(seen, 5, no, 0, seen, false));
        assertEquals("both moved, there later", Marks.TAKE, Marks.decide(half, 5, later, 9, no, false));
        assertEquals("both moved, here later", Marks.TELL, Marks.decide(later, 9, half, 5, no, false));
        assertEquals("taken out of the list here", Marks.SAME, Marks.decide(no, 0, half, 5, half, true));
    }

    private void bothWays(String at) throws Exception {
        TvDb.Service s = add(login(at, "ada", "lamp"));
        marks();
        Item n = film("Nosferatu"), l = film("Safety Last!"), c = film("Charade"), k = show("The Keeper's Log");
        assertEquals("what was begun elsewhere", 1800, app.tv.db.one(0, n.key()).pos);
        assertTrue("what was seen elsewhere", app.tv.db.one(0, l.key()).done);
        List<Play.Episode> e = Play.episodes(app.tv, k);
        Map<String, TvDb.Watched> seen = Play.seen(app.tv, k);
        String first = null, second = null, third = null;
        for (Play.Episode x : e) if (x.season == 1) { if (x.num == 1) first = x.id; if (x.num == 2) second = x.id; if (x.num == 3) third = x.id; }
        assertTrue(app.tv.db.one(0, k.key() + ":" + first).done); assertEquals(720, app.tv.db.one(0, k.key() + ":" + second).pos); assertEquals(2, seen.size());
        // Watched here.
        TvDb.Watched w = new TvDb.Watched();
        w.key = c.key(); w.parent = ""; w.title = c.name; w.sub = ""; w.kind = Item.MOVIE; w.pos = 2000; w.len = 6780; w.time = System.currentTimeMillis();
        app.tv.db.watch(0, w);
        w = app.tv.db.one(0, n.key()); w.done = true; w.pos = 0; w.time = System.currentTimeMillis();
        app.tv.db.watch(0, w);
        app.tv.db.unwatch(0, l.key());
        marks();
        assertEquals(2000, place(at, "ada", c.xid).getInt("pos")); assertTrue(place(at, "ada", n.xid).getBoolean("played"));
        // Watched elsewhere, a little later.
        Http.text(at + "/test/set?user=ada&id=" + c.xid + "&pos=4000");
        Http.text(at + "/test/set?user=ada&id=" + third + "&played=1");
        marks();
        assertEquals(4000, app.tv.db.one(0, c.key()).pos); assertTrue(app.tv.db.one(0, k.key() + ":" + third).done);
        // Nothing goes back and forth.
        log(at); marks();
        JSONArray a = log(at);
        // The stream of the test before may only be closed now: that is no place and no mark.
        for (int i = 0; i < a.length(); i++) if (!a.getJSONObject(i).getString("p").endsWith("/LiveStreams/Close")) assertEquals(a.get(i).toString(), "GET", a.getJSONObject(i).getString("m"));
        // Somebody else on the same TV has places of their own.
        assertEquals(s.id, app.tv.services.get(0).id);
        int other = app.tv.add("Bea", "", false).id;
        assertTrue(app.tv.db.recent(other, 50).isEmpty());
    }
    @Test public void placesGoBothWays() throws Exception { bothWays(JELLY); }
    @Test public void placesGoBothWaysWithEmby() throws Exception { bothWays(EMBY); }

    /** The key of a removed server is given back, and nothing of it stays. */
    @Test public void leavesNothingBehind() throws Exception {
        TvDb.Service s = ada();
        marks();
        log(JELLY);
        boolean[] gone = {false};
        app.tv.remove(s, () -> gone[0] = true);
        until("removed", () -> gone[0] && app.tv.services.isEmpty());
        boolean[] out = {false};
        until("signed out there", () -> out[0] |= asked(log(JELLY), "/Sessions/Logout") != null);
        assertEquals("", app.tv.set("marks:" + s.id, "")); assertEquals("", app.tv.set("marked:" + s.id, ""));
        try (android.database.Cursor c = app.tv.db.getReadableDatabase().rawQuery("SELECT count(*) FROM mark", null)) { c.moveToNext(); assertEquals(0, c.getInt(0)); }
    }

    // ---------------------------------------------------------------- the database

    /** From an early version, with and without what the sync added before or after. */
    @Test public void theUpgradeKeepsEverything() throws Exception {
        Context c = RuntimeEnvironment.getApplication();
        for (int from : new int[]{1, 3, 5}) for (boolean sid : new boolean[]{false, true}) {
            c.deleteDatabase("old.db");
            String real = c.getDatabasePath("tv.db").getPath();
            TvDb db = new TvDb(c);
            android.database.sqlite.SQLiteDatabase d = db.getWritableDatabase();
            d.execSQL("DELETE FROM service"); d.execSQL("DELETE FROM watched");
            for (String t : new String[]{"mark"}) d.execSQL("DROP TABLE IF EXISTS " + t);
            for (String t : list(d, "trigger")) d.execSQL("DROP TRIGGER " + t);
            d.execSQL("DROP TABLE service"); d.execSQL("DROP TABLE watched");
            String more = from < 3 ? "" : ", more TEXT", off = from < 5 ? "" : ", off INTEGER";
            d.execSQL("CREATE TABLE service(id INTEGER PRIMARY KEY, kind TEXT, name TEXT, server TEXT, user TEXT, pass TEXT, guide TEXT, foundguide TEXT, zone TEXT, status TEXT, expires INTEGER, screens INTEGER, used INTEGER, updated INTEGER, hls INTEGER" + more + off + (sid ? ", sid TEXT" : "") + ")");
            d.execSQL("CREATE TABLE watched(who INTEGER, key TEXT, parent TEXT, title TEXT, sub TEXT, icon TEXT, kind INTEGER, pos INTEGER, len INTEGER, time INTEGER, done INTEGER" + (from < 4 ? "" : ", ver TEXT") + ", PRIMARY KEY(who, key))");
            d.execSQL("INSERT INTO service(id,kind,name,server,user,pass,guide,foundguide,zone,status,updated) VALUES(7,'xtream','Mine','http://a.test','u','p','','','','Active',5)");
            d.execSQL("INSERT INTO watched(who,key,parent,title,pos,len,time,done) VALUES(0,'7:1:7','','Loki',1200,5000,9,0)");
            d.setVersion(from);
            db.close();
            db = new TvDb(c);
            String at = "from " + from + (sid ? " with sid" : "") + " " + real;
            assertEquals(at, "Mine", db.services().get(0).name); assertEquals(at, "", db.services().get(0).ids);
            assertEquals(at, 1200, db.one(0, "7:1:7").pos);
            TvDb.Service s = new TvDb.Service();
            s.kind = "jellyfin"; s.name = "Shelf"; s.server = "http://b.test"; s.user = "ada"; s.pass = "k"; s.ids = "1\n2";
            db.save(s);
            assertEquals(at, "1\n2", db.services().get(1).ids);
            assertTrue(at, list(db.getReadableDatabase(), "table").contains("mark"));
            db.close();
        }
    }
    private static List<String> list(android.database.sqlite.SQLiteDatabase d, String type) { List<String> l = new ArrayList<>(); try (android.database.Cursor c = d.rawQuery("SELECT name FROM sqlite_master WHERE type=?", new String[]{type})) { while (c.moveToNext()) l.add(c.getString(0)); } return l; }

    // ---------------------------------------------------------------- small servers

    private interface Answers { String to(String path, String head); }
    /** Answers with text; null is "not found". */
    private static ServerSocket serve(Answers a) throws IOException {
        ServerSocket s = new ServerSocket(0, 50, InetAddress.getByName("127.0.0.1"));
        Thread t = new Thread(() -> { try { while (true) { Socket c = s.accept(); new Thread(() -> { try (Socket x = c) {
            ByteArrayOutputStream head = new ByteArrayOutputStream();
            InputStream in = x.getInputStream();
            while (!head.toString().endsWith("\r\n\r\n")) { int b = in.read(); if (b < 0) return; head.write(b); }
            String h = head.toString(), body = a.to(h.split(" ")[1], h);
            byte[] b = (body == null ? "" : body).getBytes("UTF-8");
            x.getOutputStream().write(("HTTP/1.1 " + (body == null ? "404 No" : "200 OK") + "\r\nContent-Type: " + (body != null && body.startsWith("<html") ? "text/html" : "application/octet-stream") + "\r\nContent-Length: " + b.length + "\r\nConnection: close\r\n\r\n").getBytes());
            x.getOutputStream().write(b); x.getOutputStream().flush();
        } catch (IOException e) { } }).start(); } } catch (IOException closed) { } });
        t.setDaemon(true); t.start();
        return s;
    }

    /** 20,000 films, as they come from a server, on a small device. */
    @Test public void longListsStayQuick() throws Exception {
        final int many = 20000;
        try (ServerSocket x = serve((path, head) -> {
            if (path.startsWith("/Users/Me")) return "{\"Id\":\"u1\"}";
            if (path.startsWith("/UserViews")) return "{\"Items\":[{\"Id\":\"v1\",\"Name\":\"Films\",\"CollectionType\":\"movies\"}]}";
            if (!path.startsWith("/Items?")) return null;
            if (path.contains("Filters=")) return "{\"Items\":[],\"TotalRecordCount\":0}";
            int from = Integer.parseInt(path.replaceAll(".*StartIndex=(\\d+).*", "$1")), n = Integer.parseInt(path.replaceAll(".*Limit=(\\d+).*", "$1"));
            StringBuilder b = new StringBuilder("{\"Items\":[");
            for (int i = from; i < Math.min(many, from + n); i++) b.append(i > from ? "," : "").append("{\"Id\":\"f").append(i).append("\",\"Type\":\"Movie\",\"Name\":\"Harbour ").append(Integer.toString(i, 36)).append("\",\"ProductionYear\":").append(1920 + i % 100)
                    .append(",\"Genres\":[\"Drama\"],\"Overview\":\"A story about the sea, a lamp and somebody who keeps it lit through the winter.\",\"ImageTags\":{\"Primary\":\"p\"},\"UserData\":{\"Played\":").append(i % 4 == 0).append(",\"PlaybackPositionTicks\":0,\"LastPlayedDate\":\"2026-01-01T10:00:00.0000000Z\"},\"RunTimeTicks\":54000000000,\"MediaSourceCount\":1}");
            return b.append("],\"TotalRecordCount\":").append(many).append("}").toString();
        })) {
            TvDb.Service s = new TvDb.Service();
            s.kind = "jellyfin"; s.name = "Big"; s.server = "http://127.0.0.1:" + x.getLocalPort(); s.user = "ada"; s.pass = "k"; s.ids = "s1\nu1";
            long t = System.nanoTime();
            add(s);
            long lists = (System.nanoTime() - t) / 1000000;
            assertEquals(many, app.tv.catalog.movies.size());
            t = System.nanoTime();
            marks();
            long places = (System.nanoTime() - t) / 1000000;
            assertEquals("a quarter was seen", many / 4, app.tv.db.films(0).size());
            t = System.nanoTime();
            marks();
            long again = (System.nanoTime() - t) / 1000000;
            System.out.println("TIMES lists " + lists + " ms, first places " + places + " ms, again " + again + " ms");
            assertTrue("lists " + lists, lists < 40000); assertTrue("places " + places, places < 30000); assertTrue("again " + again, again < 8000);
        }
    }

    // ---------------------------------------------------------------- films from LectusPlay Home

    @Test public void filmsFromHome() throws Exception {
        String key = "home-key-1";
        try (ServerSocket x = serve((path, head) -> {
            if (!head.contains("Authorization: Bearer " + key)) return null;
            if (path.equals("/v1/films")) return "{\"films\":[{\"id\":\"a1\",\"name\":\"The.General.1926.1080p\",\"folder\":\"Old films\",\"ext\":\"mkv\",\"size\":5,\"added\":1760000000000,\"subs\":[{\"n\":0,\"name\":\"en\",\"ext\":\"srt\"},{\"n\":1,\"name\":\"fr forced\",\"ext\":\"vtt\"}]},"
                    + "{\"id\":\"b1\",\"name\":\"Detour (1945)\",\"folder\":\"\",\"ext\":\"mp4\",\"size\":5,\"added\":1760000000000,\"subs\":[]},"
                    + "{\"id\":\"c1\",\"name\":\"S01E01\",\"folder\":\"The Keeper's Log/Season 1\",\"ext\":\"mkv\",\"size\":5,\"added\":1760000000000,\"subs\":[]},"
                    + "{\"id\":\"c2\",\"name\":\"The Keeper's Log S01E02 Fog Signal\",\"folder\":\"The Keeper's Log/Season 1\",\"ext\":\"mkv\",\"size\":5,\"added\":1760000000000,\"subs\":[{\"n\":0,\"name\":\"en\",\"ext\":\"srt\"}]}]}";
            return path.startsWith("/v1/film/") ? "film" : null;
        })) {
            String at = "127.0.0.1:" + x.getLocalPort();
            TvDb.Service s = add(HomeFilms.service(at, "h1", key, "Home"));
            assertEquals(2, app.tv.catalog.movies.size()); assertEquals(1, app.tv.catalog.shows.size());
            Item g = film("The General");
            assertEquals(1926, g.year); assertEquals(3, g.quality);
            Play p = Play.of(app.tv, g);
            String url = p.url(0, false);
            assertTrue(url, url.startsWith("http://" + at + "/v1/film/a1")); assertFalse(url.contains(key));
            assertEquals("film", Http.text(url));
            assertEquals("[en, fr]", Arrays.asList(HomeFilms.subtitles(s, url).get(0).language, HomeFilms.subtitles(s, url).get(1).language).toString());
            assertTrue(HomeFilms.subtitles(s, url).get(1).uri.toString(), HomeFilms.subtitles(s, url).get(1).uri.toString().endsWith("/v1/film/a1/subs/1"));
            List<Play.Episode> l = Play.episodes(app.tv, show("The Keeper's Log"));
            assertEquals(2, l.size()); assertEquals("Fog Signal", l.get(1).title);
            url = Play.episode(app.tv, show("The Keeper's Log"), l, 1).url(0, false);
            assertEquals("film", Http.text(url)); assertEquals(1, HomeFilms.subtitles(s, url).size());
            assertTrue("another address and key", HomeFilms.follow(app.tv, app.tv.services.get(0), "127.0.0.1:9", "h1", "new"));
            assertEquals("http://127.0.0.1:9 new", app.tv.db.services().get(0).server + " " + app.tv.db.services().get(0).pass);
            assertFalse("another Home is another service", HomeFilms.follow(app.tv, app.tv.services.get(0), "127.0.0.1:8", "h2", "x"));
        }
    }

    // ---------------------------------------------------------------- links

    @Test public void singleLinks() throws Exception {
        try (ServerSocket x = serve((path, head) -> {
            switch (path) {
                case "/film.mkv": case "/Sherlock_Jr_1924.mp4": return "\u0001\u0002film";
                case "/live.m3u8": return "#EXTM3U\n#EXT-X-TARGETDURATION:4\n#EXTINF:4,\na.ts\n";
                case "/vod.m3u8": return "#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=1\nlow.m3u8\n";
                case "/low.m3u8": return "#EXTM3U\n#EXTINF:4,\na.ts\n#EXT-X-ENDLIST\n";
                case "/list.m3u": return "#EXTM3U\n#EXTINF:-1,One\nhttp://a.test/1\n";
                case "/page": return "<html><body>hello</body></html>";
                default: return null;
            }
        })) {
            String at = "http://127.0.0.1:" + x.getLocalPort();
            assertTrue(Links.look(at + "/film.mkv").film); assertFalse(Links.look(at + "/live.m3u8").film); assertTrue(Links.look(at + "/vod.m3u8").film); assertTrue(Links.look(at + "/list.m3u").list);
            assertEquals("Sherlock Jr", Links.look(at + "/Sherlock_Jr_1924.mp4").name);
            for (String bad : new String[]{at + "/page", at + "/none", "ftp://a.test/x", "", "two words", "http://127.0.0.1:1/x.mkv"}) try { Links.look(bad); fail(bad); } catch (Sync.Problem e) { assertFalse(e.getMessage().isEmpty()); }
            add(Links.with(app.tv, Links.look(at + "/film.mkv"), "Sherlock Jr. (1924)"));
            assertEquals("Links", app.tv.services.get(0).name); assertEquals("Sherlock Jr.", app.tv.catalog.movies.get(0).name);
            app.tv.add(Links.with(app.tv, Links.look(at + "/live.m3u8"), "Harbour Cam"), (s, why) -> { });
            until("a channel too", () -> app.tv.catalog.channels.size() == 1 && app.tv.doing == null);
            assertEquals("one service for all", 1, app.tv.services.size()); assertEquals(2, Links.count(app.tv.services.get(0)));
            assertEquals(at + "/film.mkv", Play.of(app.tv, app.tv.catalog.movies.get(0)).url(0, false)); assertEquals(1, Play.of(app.tv, app.tv.catalog.movies.get(0)).versions.size());
            boolean[] done = {false};
            Links.remove(app.tv, app.tv.catalog.movies.get(0), () -> done[0] = true);
            until("one less", () -> done[0] && app.tv.catalog.movies.isEmpty() && app.tv.doing == null);
            Links.remove(app.tv, app.tv.catalog.channels.get(0), () -> { });
            until("the last one takes the service with it", () -> app.tv.services.isEmpty());
        }
    }

    /** The first time goes on with who is watching, as with a TV service. */
    @Test public void theFirstTime() throws Exception {
        app.tv.keep("start", Start.ADD);
        app.go(new Sources.Load(app, login(JELLY, "ada", "lamp")));
        until("who is watching", () -> app.screen() instanceof PersonScreen && app.tv.status.over);
        assertEquals(9, app.tv.catalog.movies.size());
    }

    @Test public void theVersionsOfAFilm() throws Exception {
        ada();
        app.playMovie(film("Metropolis"));
        until("the player", () -> app.screen() instanceof PlayerScreen); idle();
        java.lang.reflect.Method m = PlayerScreen.class.getDeclaredMethod("versions");
        m.setAccessible(true); m.invoke(app.screen()); idle();
        picture("jf-versions");
        assertTrue(shows("4K HDR") && shows("Full HD")); assertFalse("sizes have their own place", shows("Small"));
        press(BACK);
        Engine e = engine();
        until("it is open", () -> e.told() != null);
        m = PlayerScreen.class.getDeclaredMethod("size");
        m.setAccessible(true); m.invoke(app.screen()); idle();
        picture("jf-picture");
        on("Automatic"); assertTrue(words(app.getWindow().getDecorView()), shows("As it is now") && shows("50 Mbit/s") && shows("1.5 Mbit/s"));
        log(JELLY);
        for (int i = 0; i < 9 && !label(focus()).equals("HD"); i++) press(DOWN);
        on("HD"); press(OK);
        boolean[] made = {false};
        until("the server makes it smaller", () -> made[0] |= asked(log(JELLY), "master.m3u8") != null);
        assertFalse(e.play.fit.auto); assertEquals(720, e.play.fit.now); assertEquals(0, e.play.real());
        assertEquals("Your server makes the movie smaller, as you chose.", e.why());
        // By itself: the same way, but the viewer's choice of a version is not touched.
        e.play.fit.pick(720, true);
        e.size(480);
        until("smaller still", () -> e.told() != null && e.told().converted);
        assertEquals(480, e.play.now().convert); assertEquals("The connection is slow just now, so your server makes the movie smaller.", e.why());
        Field d = PlayerScreen.class.getDeclaredField("detailsOn"); d.setAccessible(true); d.set(app.screen(), true);
        m.invoke(app.screen()); idle();
        picture("jf-picture-slow");
        press(BACK); idle(); picture("jf-picture-why");
        press(BACK); if (app.screen() instanceof PlayerScreen) press(BACK);
    }

    /** What is said about the picture: ten bits, HDR, and the Dolby Vision that needs a decoder of its own. */
    @Test public void whatThisTvDecodes() throws Exception {
        try {
            MediaCodecInfo.CodecProfileLevel[] l = {level(MediaCodecInfo.CodecProfileLevel.HEVCProfileMain), level(MediaCodecInfo.CodecProfileLevel.HEVCProfileMain10)};
            decoder("video/hevc", l); decoder("video/avc", level(MediaCodecInfo.CodecProfileLevel.AVCProfileHigh));
            Decoders.forget();
            String p = Playing.profile(0, 1, true).toString();
            assertTrue(p, p.contains("\"VideoCodec\":\"h264,hevc\"")); assertTrue(p, p.contains("\"HDR10\"") && p.contains("\"DOVIWithEL\"") && p.contains("\"DOVI\"")); assertFalse("it can be shown as any film", p.contains("\"HLG\""));
            assertFalse("Emby does not know the word", Playing.profile(0, 1, false).toString().contains("VideoRangeType"));
            org.robolectric.shadows.ShadowMediaCodecList.reset();
            decoder("video/hevc", level(MediaCodecInfo.CodecProfileLevel.HEVCProfileMain10HDR10));
            Decoders.forget();
            p = Playing.profile(0, 1, true).toString();
            assertFalse(p, p.contains("\"HDR10\"") || p.contains("DOVIWith")); assertTrue(p, p.contains("\"DOVI\""));
            org.robolectric.shadows.ShadowMediaCodecList.reset();
            decoder("video/hevc", level(MediaCodecInfo.CodecProfileLevel.HEVCProfileMain10HDR10));
            decoder("video/dolby-vision", level(MediaCodecInfo.CodecProfileLevel.DolbyVisionProfileDvheStn));
            Decoders.forget();
            assertFalse(Playing.profile(0, 1, true).toString().contains("VideoRangeType"));
        } finally { org.robolectric.shadows.ShadowMediaCodecList.reset(); Decoders.forget(); }
    }
    private static MediaCodecInfo.CodecProfileLevel level(int profile) { MediaCodecInfo.CodecProfileLevel l = new MediaCodecInfo.CodecProfileLevel(); l.profile = profile; l.level = 1; return l; }
    private static void decoder(String mime, MediaCodecInfo.CodecProfileLevel... l) {
        android.media.MediaFormat f = new android.media.MediaFormat();
        f.setString(android.media.MediaFormat.KEY_MIME, mime);
        org.robolectric.shadows.ShadowMediaCodecList.addCodec(org.robolectric.shadows.MediaCodecInfoBuilder.newBuilder().setName("test." + mime + l[0].profile)
                .setCapabilities(org.robolectric.shadows.MediaCodecInfoBuilder.CodecCapabilitiesBuilder.newBuilder().setMediaFormat(f).setProfileLevels(l).setColorFormats(new int[]{1}).build()).build());
    }

    private Engine engine() throws Exception { Field f = PlayerScreen.class.getDeclaredField("engine"); f.setAccessible(true); return (Engine) f.get(app.screen()); }

    @Test public void theSettingsOfAServer() throws Exception {
        TvDb.Service s = ada();
        app.go(new SettingsScreen(app, null)); idle();
        picture("jf-settings");
        assertFalse("never the key", shows(s.pass));
    }
}
