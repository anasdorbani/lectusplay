package dev.couch.browser;

import static org.junit.Assert.*;

import android.content.Context;

import okhttp3.MediaType;
import okhttp3.OkHttpClient;
import okhttp3.Request;
import okhttp3.RequestBody;
import okhttp3.Response;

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

import java.io.File;
import java.net.ServerSocket;
import java.nio.file.Files;
import java.nio.file.StandardOpenOption;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.concurrent.TimeUnit;

/** The films of Home on this TV and what a child may see of them, with the real LectusPlay Home and small films made by tests/library_api_test.py (needs ffmpeg). */
@RunWith(RobolectricTestRunner.class)
@Config(sdk = 30, qualifiers = "w960dp-h540dp-television-xhdpi")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
public class LibraryLimitsTest {
    private static final int LEO = 7;
    private final OkHttpClient http = new OkHttpClient.Builder().readTimeout(60, TimeUnit.SECONDS).build();
    private File dir;
    private Process home;
    private String at, token = "", sid, more;
    private ActivityController<MainActivity> on;
    private MainActivity app;

    private static int free() throws Exception { try (ServerSocket s = new ServerSocket(0)) { return s.getLocalPort(); } }

    @Before public void start() throws Exception {
        File p = new File("../apps/home/target/release/lectusplay-home").getCanonicalFile();
        Assume.assumeTrue("apps/home is not built", p.canExecute());
        dir = Files.createTempDirectory("lp-limits").toFile();
        Process made = new ProcessBuilder("python3", "-c", "import sys, pathlib; sys.path.insert(0, '../tests'); import library_api_test as l; p = pathlib.Path(sys.argv[1]); p.mkdir(); l.folder(p)", dir + "/films").inheritIO().start();
        assertEquals("the films are made", 0, made.waitFor());
        for (String f : new String[]{"Lantern Street/Season 1/Lantern Street S01E03.mkv", "Night Harbour/Season 1/Night Harbour S01E01.mkv", "A Quiet River (2003) - Restored.mkv"}) {
            File to = new File(dir, "more/" + f);
            to.getParentFile().mkdirs();
            Files.copy(new File(dir, "made.mkv").toPath(), to.toPath());
            Files.write(to.toPath(), f.getBytes("UTF-8"), StandardOpenOption.APPEND);           // no two files are the same
        }
        at = "127.0.0.1:" + free();
        ProcessBuilder b = new ProcessBuilder(p.getPath(), "--data", dir + "/data", "--port", at.substring(10), "--films", dir + "/films").redirectErrorStream(true).redirectOutput(new File(dir, "said"));
        b.environment().keySet().removeIf(k -> k.startsWith("HOME_"));
        b.environment().put("HOME_OUTSIDE", "http://127.0.0.1:9"); b.environment().put("HOME_FOUND_PORT", "" + free());
        home = b.start();
        until("Home answers", () -> { try { return ask("GET", "/v1/hello", null) != null; } catch (java.io.IOException e) { return false; } });
        token = ask("POST", "/v1/join", "{\"device\":{\"id\":\"00112233aabbccdd\",\"name\":\"TV\",\"kind\":\"tv\"}}").getString("token");
        more = ask("POST", "/v1/library/folders", new JSONObject().put("name", "More").put("path", dir + "/more").put("kind", "mixed").toString()).getString("id");
        String id = ask("GET", "/v1/hello", null).getString("id");
        sid = Records.sid("folder\n" + id);
        tell("person|0", new JSONObject().put("name", "Mia").put("admin", true));
        tell("person|7", new JSONObject().put("name", "Leo").put("kids", true));
        hide(more);
        // How long each one runs says that it was read. That Home does nothing would not say it: it rests a moment between looking, reading and asking others.
        String[] last = {""};
        try {
            until("all is read", () -> {
                JSONArray all = ask("GET", "/media/Items?recursive=true&includeItemTypes=Movie,Episode", null).getJSONArray("Items");
                last[0] = all.toString();
                for (int i = 0; i < all.length(); i++) if (all.getJSONObject(i).optLong("RunTimeTicks") == 0) return false;
                return all.length() == 7;
            });
        } catch (AssertionError e) { throw new AssertionError("Home is still at " + last[0] + " " + ask("GET", "/v1/library", null), e); }
        JSONArray river = ask("GET", "/media/Items?recursive=true&includeItemTypes=Movie&searchTerm=quiet", null).getJSONArray("Items");
        assertEquals(2, river.length());
        ask("POST", "/v1/library/join", new JSONObject().put("ids", new JSONArray().put(river.getJSONObject(0).getString("Id")).put(river.getJSONObject(1).getString("Id"))).toString());

        Updates.at = "http://127.0.0.1:9/none";                        // never the real releases
        Tv.reset();
        HomeScreen.lastFocused = HomeScreen.lastSite = null;
        HomeFilms.shelf = 0; HomeFilms.pause = 0;
        android.os.SystemClock.setCurrentTimeMillis(System.currentTimeMillis());
        Context c = RuntimeEnvironment.getApplication();
        for (String x : new String[]{"couch", "phones", "device", "here"}) c.getSharedPreferences(x, Context.MODE_PRIVATE).edit().clear().commit();
        c.getSharedPreferences("tv", Context.MODE_PRIVATE).edit().clear().putString("discover", "false").putString("intro", "false").putString("start", Start.DONE).putString("metwho", "true").putString("askwho", "false").commit();
        c.getSharedPreferences("home", Context.MODE_PRIVATE).edit().clear().putString("token", token).putString("home", id).putString("at", at).putString("name", "Home").commit();
        on = Robolectric.buildActivity(MainActivity.class).setup();
        app = on.get();
        until("both people", () -> app.tv.people().size() == 2 && app.tv.db.kept("limit|7") != null);
    }

    /** What another device tells Home. */
    private void tell(String k, JSONObject v) throws Exception {
        ask("POST", "/v1/sync", new JSONObject().put("since", 0).put("set", new JSONArray().put(new JSONObject().put("k", k).put("t", System.currentTimeMillis()).put("v", v == null ? JSONObject.NULL : v))).toString());
    }
    /** What Home has under this name; null when nothing or when it was removed. */
    private JSONObject told(String k) throws Exception {
        JSONArray a = ask("POST", "/v1/sync", "{\"since\":0,\"set\":[]}").getJSONArray("set");
        for (int i = 0; i < a.length(); i++) if (a.getJSONObject(i).getString("k").equals(k)) return a.getJSONObject(i).optJSONObject("v");
        return null;
    }
    private void hide(String folder) throws Exception {
        JSONObject hidden = new JSONObject().put("mode", "not").put("ids", new JSONArray().put(folder));
        tell("limit|7", new JSONObject().put("age", 12).put("groups", new JSONObject().put(sid + ":1", hidden)));
    }
    private void lists() throws Exception { until("the lists", () -> app.tv.ready && app.tv.doing == null && app.tv.catalog.shows.size() == 2); }
    private void add() throws Exception { app.tv.add(HomeFilms.service(at, app.tv.home.id(), token, "Home"), (x, why) -> { }); lists(); }

    @After public void end() throws Exception {
        if (on != null) try { on.pause().stop().destroy(); } catch (RuntimeException already) { /* closed by the test */ }
        ShadowLooper.idleMainLooper(1000, TimeUnit.MILLISECONDS);
        if (home != null) { home.destroy(); home.waitFor(); }
        if (dir != null) try (java.util.stream.Stream<java.nio.file.Path> all = Files.walk(dir.toPath())) { all.sorted(Collections.reverseOrder()).forEach(p -> p.toFile().delete()); }
    }

    private interface Is { boolean now() throws Exception; }
    private void until(String what, Is x) throws Exception { boolean is = false; for (int i = 0; i < 600 && !(is = x.now()); i++) { Thread.sleep(50); ShadowLooper.idleMainLooper(50, TimeUnit.MILLISECONDS); } assertTrue(what, is || x.now()); }

    private JSONObject ask(String how, String path, String body) throws Exception {
        Request.Builder q = new Request.Builder().url("http://" + at + path).method(how, body == null ? null : RequestBody.create(body, MediaType.parse("application/json")));
        if (!token.isEmpty()) q.header("Authorization", "Bearer " + token);
        try (Response r = http.newCall(q.build()).execute()) { String s = r.body().string(); assertEquals(path + " " + s, 200, r.code()); return new JSONObject(s); }
    }
    /** What Home says to an address the player would open. */
    private int code(String url) throws Exception { try (Response r = http.newCall(new Request.Builder().url(url).header("Authorization", "Bearer " + token).build()).execute()) { return r.code(); } }

    private void sit(int who) throws Exception {
        for (Tv.Person p : app.tv.people()) if (p.id == who) app.tv.become(p);
        assertEquals(who, app.tv.who());
        until("their lists", () -> app.tv.ready && app.tv.doing == null);
    }
    private static List<String> names(List<Item> l) { List<String> n = new ArrayList<>(); for (Item t : l) n.add(t.name); Collections.sort(n); return n; }
    private Item show() { for (Item t : app.tv.catalog.shows) if (t.name.equals("Lantern Street")) return t; throw new AssertionError("no show"); }
    private List<Integer> episodes() throws Exception { List<Integer> n = new ArrayList<>(); for (Play.Episode e : Play.episodes(app.tv, show())) n.add(e.num); return n; }
    private int news() throws Exception { app.tv.news.want(show(), n -> { }); until("the news", () -> app.tv.news.of(show()) != null); return app.tv.news.of(show()).last; }
    private void refused(Play p) throws Exception { try { fail("it plays: " + Playing.open(app.tv, p, false).url); } catch (Http.Refused e) { assertEquals(404, e.code); } }

    @Test public void aChildSeesAndPlaysOnlyWhatIsTheirs() throws Exception {
        add();
        sit(0);
        assertEquals(2, app.tv.catalog.movies.size()); assertEquals(List.of("Lantern Street", "Night Harbour"), names(app.tv.catalog.shows));
        assertEquals(List.of(1, 2, 3), episodes()); assertEquals(3, news());
        Item gate = null;
        for (Item t : app.tv.catalog.movies) if (t.name.contains("Copper Gate")) gate = t;
        Play film = Play.of(app.tv, gate);
        List<Play.Episode> all = Play.episodes(app.tv, show());
        Play third = Play.episode(app.tv, show(), all, 2);
        for (Play p : new Play[]{film, third}) { String url = Playing.open(app.tv, p, false).url; assertTrue(url, url.contains("userId=0")); assertEquals(200, code(url)); }

        // The child sits down on the same TV, which has just read everything for the admin.
        sit(LEO);
        assertEquals("nothing above their age", 1, app.tv.catalog.movies.size()); assertFalse(app.tv.catalog.movies.get(0).name.contains("Copper"));
        assertEquals("no show of a hidden folder", List.of("Lantern Street"), names(app.tv.catalog.shows));
        assertEquals("nor its episodes", List.of(1, 2), episodes()); assertEquals("nor news of them", 2, news());
        refused(film); refused(third);
        TvDb.Service s = app.tv.service(gate.service);
        assertEquals(404, code(Sync.play(s, gate, null, null, false))); assertEquals(404, code(Sync.episode(s, all.get(2).id, null)));
        try { fail("" + app.tv.sync.info(s, gate)); } catch (Http.Refused e) { assertEquals(404, e.code); }
        String url = Playing.open(app.tv, Play.episode(app.tv, show(), Play.episodes(app.tv, show()), 1), false).url;
        assertTrue(url, url.contains("userId=7")); assertEquals(200, code(url));

        // The list is for everybody: one that is read while the child sits here loses nothing.
        app.tv.updateNow(s);
        until("read again", () -> app.tv.doing == null && app.tv.status != null && app.tv.status.over && app.tv.ready);
        assertEquals(1, app.tv.catalog.shows.size());
        sit(0);
        assertEquals(2, app.tv.catalog.movies.size()); assertEquals(2, app.tv.catalog.shows.size()); assertEquals(List.of(1, 2, 3), episodes());
        assertTrue(Playing.open(app.tv, third, false).url.contains("userId=0"));
    }

    private Item river() { for (Item t : app.tv.catalog.movies) if (t.name.contains("Quiet River")) return t; throw new AssertionError("no film"); }
    private int versions() { return Play.versions(app.tv, app.tv.catalog.head(river())).size(); }

    /** A show with episodes in both folders and a film with a file in each: whichever is hidden, the other one is still there, and nothing tells of the hidden one. */
    @Test public void whatLiesInTwoFolders() throws Exception {
        add();
        sit(0);
        assertEquals(List.of(1, 2, 3), episodes()); assertEquals(2, versions());
        sit(LEO);
        assertEquals(List.of(1, 2), episodes()); assertEquals(1, versions());
        assertFalse(Play.of(app.tv, river()).versions.get(0).label.contains("Restored"));
        hide("films");
        until("the other way round", () -> app.tv.ready && app.tv.catalog.shows.size() == 2);
        app.tv.db.unsaid(river().service);
        assertEquals(List.of(3), episodes()); assertEquals(1, versions());
        String url = Playing.open(app.tv, Play.of(app.tv, river()), false).url;
        assertEquals(200, code(url));
        assertEquals(1, app.tv.catalog.movies.size());
    }

    /** Nobody adds them here: Home's record says that they are there, as this Home writes it by itself. */
    @Test public void theFilmsOfHomeComeByThemselves() throws Exception {
        if (told("service|" + sid) == null) tell("service|" + sid, new JSONObject("{\"addresses\":[],\"guide\":\"\",\"name\":\"Attic\",\"on\":true,\"pass\":\"\",\"type\":\"folder\",\"url\":\"\",\"user\":\"\"}"));
        String was = Records.text(told("service|" + sid));
        app.tv.home.now();
        lists();
        assertEquals(1, app.tv.services.size()); assertEquals(sid, app.tv.services.get(0).sid); assertTrue(app.tv.services.get(0).library());
        // Somebody adds them all the same.
        app.tv.add(HomeFilms.service(at, app.tv.home.id(), token, "Folder"), (x, why) -> { });
        lists();
        app.tv.home.now(); until("in step", () -> !app.tv.home.busy() && !app.tv.home.records.waiting());
        assertEquals("only once", 1, app.tv.db.services().size());
        JSONObject now = told("service|" + sid);
        assertEquals("folder", now.getString("type")); assertEquals("", now.getString("pass")); assertFalse(now.toString().contains(token));
        now.put("name", new JSONObject(was).getString("name"));
        assertEquals("nothing but the name that was given", was, Records.text(now));
        // Taken out on another device.
        tell("service|" + sid, null);
        app.tv.home.now();
        until("gone here too", () -> app.tv.services.isEmpty());
        assertNull(told("service|" + sid));
    }

    /** 0.3.0 did not know such a record and put it aside. The TV then gets the films with the new app alone, though nothing is new at Home. */
    @Test public void afterTheUpdateFrom030() throws Exception {
        if (told("service|" + sid) == null) tell("service|" + sid, new JSONObject("{\"addresses\":[],\"name\":\"Attic\",\"on\":true,\"type\":\"folder\"}"));
        app.tv.home.now();
        lists();
        on.pause().stop().destroy(); ShadowLooper.idleMainLooper(1000, TimeUnit.MILLISECONDS);
        Tv.reset();
        try (android.database.sqlite.SQLiteDatabase d = android.database.sqlite.SQLiteDatabase.openDatabase(RuntimeEnvironment.getApplication().getDatabasePath("tv.db").getPath(), null, android.database.sqlite.SQLiteDatabase.OPEN_READWRITE)) {
            for (String t : new String[]{"service", "cat", "info", "part"}) d.execSQL("DELETE FROM " + t);
            d.execSQL("DROP TABLE item");
            d.execSQL("CREATE TABLE item(id INTEGER PRIMARY KEY, service INTEGER, kind INTEGER, xid TEXT, name TEXT, cat TEXT, icon TEXT, year INTEGER, rating REAL, added INTEGER, lang INTEGER, quality INTEGER, adult INTEGER, num INTEGER, archive INTEGER, epg TEXT, genres INTEGER, ext TEXT, url TEXT, about TEXT, extra INTEGER, season INTEGER, tag TEXT, age INTEGER, work INTEGER)");
            d.execSQL("CREATE INDEX item_x ON item(service, kind, xid)");
            d.execSQL("UPDATE home SET row=NULL WHERE k LIKE 'service|%'");
            d.setVersion(10);
        }
        on = Robolectric.buildActivity(MainActivity.class).setup();
        app = on.get();
        lists();
        assertEquals(1, app.tv.services.size()); assertTrue(app.tv.services.get(0).library()); assertEquals(sid, app.tv.services.get(0).sid);
        app.tv.home.now(); until("in step", () -> !app.tv.home.busy() && !app.tv.home.records.waiting());
        assertEquals(1, app.tv.db.services().size()); assertNotNull(told("service|" + sid));
    }

    /** Whoever writes, and whenever: this Home is one service. Before, an update that ended after its service was gone brought it back beside the new one. */
    @Test public void oneHomeIsOneService() throws Exception {
        add();
        Tv tv = app.tv;
        until("in step", () -> !tv.home.busy() && !tv.home.records.waiting());
        on.pause().stop(); ShadowLooper.idleMainLooper(1000, TimeUnit.MILLISECONDS);      // Home itself would send it again, and rightly
        TvDb.Service s = tv.services.get(0).copy(), n = HomeFilms.service(at, tv.home.id(), token, "Home");
        for (int i = 0; i < 6; i++) {
            until("free", () -> tv.doing == null);
            tv.updateNow(tv.services.get(0)); Thread.sleep(i);
            tv.db.getWritableDatabase().execSQL("DELETE FROM service");
            until("it ends", () -> tv.doing == null); ShadowLooper.idleMainLooper(300, TimeUnit.MILLISECONDS); Thread.sleep(300);
            assertEquals("an update does not bring it back", 0, tv.db.services().size());
            tv.db.save(s); tv.services = tv.db.services();
        }
        tv.services = new java.util.ArrayList<>();                   // as somebody saw it a moment ago
        tv.add(n, (x, why) -> { });
        lists();
        assertEquals(1, tv.db.services().size());
        // Many at the same moment.
        tv.db.getWritableDatabase().execSQL("DELETE FROM service");
        Thread[] all = new Thread[8];
        for (int i = 0; i < 8; i++) { all[i] = new Thread(() -> tv.db.save(HomeFilms.service(at, tv.home.id(), token, "Home"))); all[i].start(); }
        for (Thread t : all) t.join();
        assertEquals(1, tv.db.services().size());
        tv.db.save(HomeFilms.service(at, "another", token, "Other")); assertEquals("another Home is another", 2, tv.db.services().size());
    }

    /** Who already has it twice gets one, with what was watched on both. */
    @Test public void twoBecomeOne() throws Exception {
        add();
        TvDb db = app.tv.db;
        android.database.sqlite.SQLiteDatabase d = db.getWritableDatabase();
        int one = app.tv.services.get(0).id, two = one + 1;
        d.execSQL("INSERT INTO service(id,kind,name,server,user,pass,guide,foundguide,zone,status,updated,ids,sid) SELECT " + two + ",kind,name,server,user,pass,guide,foundguide,zone,status,0,ids,sid FROM service WHERE id=" + one);
        d.execSQL("DELETE FROM watched"); d.execSQL("DELETE FROM saved");
        for (Object[] x : new Object[][]{{one + ":1:a", 100, 5}, {two + ":1:a", 200, 9}, {one + ":1:b", 300, 9}, {two + ":1:b", 400, 5}, {two + ":1:c", 500, 1}})
            d.execSQL("INSERT INTO watched(who,key,parent,title,sub,icon,kind,pos,len,time,done,ver) VALUES(0,?,?,'T','','',1,?,900,?,0,?)", new Object[]{x[0], x[0], x[1], x[2], x[0]});
        d.execSQL("INSERT INTO saved(who,list,key,name,icon,time) VALUES(0,'mine','" + two + ":1:c','T','',1)");
        assertEquals("[" + two + "]", db.single().toString());
        assertEquals(1, db.services().size()); assertEquals(one, db.services().get(0).id);
        StringBuilder b = new StringBuilder();
        try (android.database.Cursor c = d.rawQuery("SELECT key,pos,parent,ver FROM watched ORDER BY key", null)) { while (c.moveToNext()) { b.append(c.getString(0)).append('=').append(c.getInt(1)).append(' '); assertEquals(c.getString(0), c.getString(2)); assertEquals(c.getString(0), c.getString(3)); } }
        assertEquals((one + ":1:a=200 " + one + ":1:b=300 " + one + ":1:c=500 "), b.toString());
        assertTrue(db.has(0, TvDb.MINE, one + ":1:c"));
        assertEquals("nothing more to do", "[]", db.single().toString());
    }

    /** Added on this TV: the other devices hear of it. A picture of Home goes along without the address this TV knows Home by. */
    @Test public void whatIsAddedHereReachesHome() throws Exception {
        add();
        app.tv.home.now();
        until("the service", () -> told("service|" + sid) != null);
        assertEquals("folder", told("service|" + sid).getString("type"));
        Item gate = null;
        for (Item t : app.tv.catalog.movies) if (t.name.contains("Copper Gate")) gate = t;
        TvDb.Watched w = new TvDb.Watched();
        w.key = gate.key(); w.parent = ""; w.title = gate.name; w.sub = ""; w.kind = Item.MOVIE; w.pos = 100; w.len = 4000; w.time = System.currentTimeMillis(); w.icon = app.tv.db.more(gate.id)[0];
        assertTrue(w.icon, w.icon.startsWith("http://" + at + "/media/Items/"));
        app.tv.db.watch(0, w); app.tv.db.put(0, TvDb.MINE, gate.key(), gate.name, w.icon, true);
        app.tv.home.now();
        String title = "0|" + sid + ":1:" + gate.xid;
        until("told", () -> told("seen|" + title) != null && told("list|" + title) != null);
        for (String k : new String[]{"seen|", "list|"}) assertEquals("home:/" + w.icon.substring(("http://" + at + "/media/").length()), told(k + title).getString("icon"));
        // Back again, as it is written now and as before; and from a service that is not Home.
        String pic = "Items/00000000000000000000000000000000/Images/Primary?tag=x", here = "http://" + at + "/media/" + pic, own = sid + ":1:aaaaaaaaaaaaaaaa";
        assertEquals(here, HomeFilms.in(app.tv, own, "home:/" + pic)); assertEquals(here, HomeFilms.in(app.tv, own, "http://192.0.2.7:8/media/" + pic));
        assertEquals("http://192.0.2.7:8/media/" + pic, HomeFilms.in(app.tv, "00aabbccddeeff00:1:5", "http://192.0.2.7:8/media/" + pic)); assertNull(HomeFilms.in(app.tv, own, ""));
    }

    /** The household has a Home of its own on this network: a test never looks for it, nor for other servers. */
    @Test public void aTestLooksForNobody() throws Exception {
        Home.Search s = app.tv.home.search();
        until("over", () -> s.over);
        assertEquals("nobody was asked", 1f, s.part(), 0); assertTrue(s.found.isEmpty()); assertEquals(0, s.asked());
        assertNull(Jellyfin.targets);
        assertTrue(Jellyfin.find(300, f -> fail("found " + f.address)).isEmpty());
    }
}
