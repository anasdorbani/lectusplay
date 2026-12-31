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

/** What a child may see of the library, with the real LectusPlay Home and small films made by tests/library_api_test.py (needs ffmpeg). */
@RunWith(RobolectricTestRunner.class)
@Config(sdk = 30, qualifiers = "w960dp-h540dp-television-xhdpi")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
public class LibraryLimitsTest {
    private static final int LEO = 7;
    private final OkHttpClient http = new OkHttpClient.Builder().readTimeout(60, TimeUnit.SECONDS).build();
    private File dir;
    private Process home;
    private String at, token = "";
    private ActivityController<MainActivity> on;
    private MainActivity app;

    private static int free() throws Exception { try (ServerSocket s = new ServerSocket(0)) { return s.getLocalPort(); } }

    @Before public void start() throws Exception {
        File p = new File("../apps/home/target/release/lectusplay-home").getCanonicalFile();
        Assume.assumeTrue("apps/home is not built", p.canExecute());
        dir = Files.createTempDirectory("lp-limits").toFile();
        Process made = new ProcessBuilder("python3", "-c", "import sys, pathlib; sys.path.insert(0, '../tests'); import library_api_test as l; p = pathlib.Path(sys.argv[1]); p.mkdir(); l.folder(p)", dir + "/films").inheritIO().start();
        assertEquals("the films are made", 0, made.waitFor());
        for (String f : new String[]{"Lantern Street/Season 1/Lantern Street S01E03.mkv", "Night Harbour/Season 1/Night Harbour S01E01.mkv"}) {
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
        String more = ask("POST", "/v1/library/folders", new JSONObject().put("name", "More").put("path", dir + "/more").put("kind", "shows").toString()).getString("id");
        String id = ask("GET", "/v1/hello", null).getString("id"), sid = Records.sid("folder\n" + id);
        JSONObject hidden = new JSONObject().put("mode", "not").put("ids", new JSONArray().put(more));
        JSONArray set = new JSONArray();
        long now = System.currentTimeMillis();
        set.put(new JSONObject().put("k", "person|0").put("t", now).put("v", new JSONObject().put("name", "Mia").put("admin", true)));
        set.put(new JSONObject().put("k", "person|7").put("t", now).put("v", new JSONObject().put("name", "Leo").put("kids", true)));
        set.put(new JSONObject().put("k", "limit|7").put("t", now).put("v", new JSONObject().put("age", 12).put("groups", new JSONObject().put(sid + ":1", hidden))));
        ask("POST", "/v1/sync", new JSONObject().put("since", 0).put("set", set).toString());
        until("all is looked through", () -> { JSONObject o = ask("GET", "/v1/library", null), c = o.getJSONObject("counts"); return c.optInt("movies") == 2 && c.optInt("shows") == 2 && c.optInt("episodes") == 4 && !o.getJSONObject("scan").optBoolean("on"); });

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
        app.tv.add(HomeFilms.service(at, id, token, "Home"), (x, why) -> { });
        until("the lists", () -> app.tv.ready && app.tv.doing == null && app.tv.catalog.shows.size() == 2);
    }

    @After public void end() throws Exception {
        if (on != null) try { on.pause().stop().destroy(); } catch (RuntimeException already) { /* closed by the test */ }
        ShadowLooper.idleMainLooper(1000, TimeUnit.MILLISECONDS);
        if (home != null) { home.destroy(); home.waitFor(); }
        if (dir != null) try (java.util.stream.Stream<java.nio.file.Path> all = Files.walk(dir.toPath())) { all.sorted(Collections.reverseOrder()).forEach(p -> p.toFile().delete()); }
    }

    private interface Is { boolean now() throws Exception; }
    private void until(String what, Is x) throws Exception { for (int i = 0; i < 1200 && !x.now(); i++) { Thread.sleep(50); ShadowLooper.idleMainLooper(50, TimeUnit.MILLISECONDS); } assertTrue(what, x.now()); }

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
}
