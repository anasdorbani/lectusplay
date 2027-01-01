package dev.couch.browser;

import static org.junit.Assert.*;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.view.KeyEvent;
import android.view.View;
import android.view.ViewGroup;
import android.widget.TextView;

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
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.concurrent.TimeUnit;

/** Music, photos, books and watching together on this TV, with the real LectusPlay Home and small files made by tests/yours_folder.py (needs ffmpeg). */
@RunWith(RobolectricTestRunner.class)
@Config(sdk = 30, qualifiers = "w960dp-h540dp-television-xhdpi")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
public class YoursTest {
    private static final int UP = KeyEvent.KEYCODE_DPAD_UP, DOWN = KeyEvent.KEYCODE_DPAD_DOWN, LEFT = KeyEvent.KEYCODE_DPAD_LEFT, RIGHT = KeyEvent.KEYCODE_DPAD_RIGHT, OK = KeyEvent.KEYCODE_DPAD_CENTER, BACK = KeyEvent.KEYCODE_BACK;
    private final OkHttpClient http = new OkHttpClient.Builder().readTimeout(60, TimeUnit.SECONDS).build();
    private File dir;
    private Process home;
    private String at, token = "", id;
    private ActivityController<MainActivity> on;
    private MainActivity app;

    private static int free() throws Exception { try (ServerSocket s = new ServerSocket(0)) { return s.getLocalPort(); } }

    private void start() throws Exception {
        File p = new File("../apps/home/target/release/lectusplay-home").getCanonicalFile();
        Assume.assumeTrue("apps/home is not built", p.canExecute());
        dir = Files.createTempDirectory("lp-yours").toFile();
        assertEquals("the files are made", 0, new ProcessBuilder("python3", "../tests/yours_folder.py", dir + "/files").redirectErrorStream(true).redirectOutput(new File(dir, "made")).start().waitFor());
        at = "127.0.0.1:" + free();
        ProcessBuilder b = new ProcessBuilder(p.getPath(), "--data", dir + "/data", "--port", at.substring(10)).redirectErrorStream(true).redirectOutput(new File(dir, "said"));
        b.environment().keySet().removeIf(k -> k.startsWith("HOME_"));
        b.environment().put("HOME_OUTSIDE", "http://127.0.0.1:9"); b.environment().put("HOME_FOUND_PORT", "" + free());
        home = b.start();
        until("Home answers", () -> { try { return ask("GET", "/v1/hello", null) != null; } catch (java.io.IOException e) { return false; } });
        token = ask("POST", "/v1/join", "{\"device\":{\"id\":\"00112233aabbccdd\",\"name\":\"TV\",\"kind\":\"tv\"}}").getString("token");
        String[] names = {"music", "photos", "books", "heard"}, kind = {"music", "photos", "books", "audiobooks"};
        for (int i = 0; i < 4; i++) ask("POST", "/v1/library/folders", new JSONObject().put("name", names[i]).put("path", dir + "/files/" + names[i]).put("kind", kind[i]).toString());
        id = ask("GET", "/v1/hello", null).getString("id");
        tell("person|0", new JSONObject().put("name", "Mia").put("admin", true));
        tell("person|7", new JSONObject().put("name", "Leo"));
        until("all is read", () -> count("Audio", "") >= 3 && count("Photo", "&lectusKind=photos") == 8 && count("Book", "&lectusKind=books") == 2 && count("AudioBook", "&lectusKind=audiobooks") == 1
            && ask("GET", "/media/Items?recursive=true&includeItemTypes=AudioBook&lectusKind=audiobooks", null).getJSONArray("Items").getJSONObject(0).optLong("RunTimeTicks") > 0);
        androidx.test.platform.app.InstrumentationRegistry.getInstrumentation().setInTouchMode(false);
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
        until("the kinds", () -> { if (app.tv.yours.kinds().isEmpty()) app.tv.yours.look(() -> { }); return app.tv.yours.kinds().size() == 3; });
    }
    private int count(String type, String more) throws Exception { return ask("GET", "/media/Items?recursive=true&includeItemTypes=" + type + more, null).getJSONArray("Items").length(); }
    /** What another device tells Home. */
    private void tell(String k, JSONObject v) throws Exception {
        ask("POST", "/v1/sync", new JSONObject().put("since", 0).put("set", new JSONArray().put(new JSONObject().put("k", k).put("t", System.currentTimeMillis()).put("v", v == null ? JSONObject.NULL : v))).toString());
    }
    @After public void end() throws Exception {
        if (on != null) try { on.pause().stop().destroy(); } catch (RuntimeException already) { /* closed by the test */ }
        ShadowLooper.idleMainLooper(1000, TimeUnit.MILLISECONDS);
        if (home != null) { home.destroy(); home.waitFor(); }
        if (dir != null) try (java.util.stream.Stream<java.nio.file.Path> all = Files.walk(dir.toPath())) { all.sorted(Collections.reverseOrder()).forEach(p -> p.toFile().delete()); }
    }

    private interface Is { boolean now() throws Exception; }
    private void until(String what, Is x) throws Exception {
        for (int i = 0; i < 300; i++) { if (x.now()) return; Thread.sleep(50); ShadowLooper.idleMainLooper(50, TimeUnit.MILLISECONDS); }
        if (app != null) picture("yours-failed");
        fail(what);
    }

    private JSONObject ask(String how, String path, String body) throws Exception {
        Request.Builder q = new Request.Builder().url("http://" + at + path).method(how, body == null ? null : RequestBody.create(body, MediaType.parse("application/json")));
        if (!token.isEmpty()) q.header("Authorization", "Bearer " + token);
        try (Response r = http.newCall(q.build()).execute()) { String s = r.body().string(); assertEquals(path + " " + s, 200, r.code()); return new JSONObject(s); }
    }

    private View focus() { return app.getWindow().getDecorView().findFocus(); }
    private void press(int... keys) {
        for (int k : keys) {
            long t = android.os.SystemClock.uptimeMillis();
            boolean used = app.dispatchKeyEvent(new KeyEvent(t, t, KeyEvent.ACTION_DOWN, k, 0));
            View f = focus();
            int d = k == UP ? View.FOCUS_UP : k == DOWN ? View.FOCUS_DOWN : k == LEFT ? View.FOCUS_LEFT : k == RIGHT ? View.FOCUS_RIGHT : 0;
            if (!used && d != 0 && f != null) { View n = f.focusSearch(d); if (n != null) n.requestFocus(d); }
            app.dispatchKeyEvent(new KeyEvent(t, t + 40, KeyEvent.ACTION_UP, k, 0));
            ShadowLooper.idleMainLooper(300, TimeUnit.MILLISECONDS);
        }
    }
    private boolean shows(String words) { return find(app.getWindow().getDecorView(), words) != null; }
    private static View find(View v, String words) {
        if (v.getVisibility() != View.VISIBLE) return null;
        if (v instanceof TextView && ((TextView) v).getText().toString().contains(words)) return v;
        for (int i = 0; v instanceof ViewGroup && i < ((ViewGroup) v).getChildCount(); i++) { View f = find(((ViewGroup) v).getChildAt(i), words); if (f != null) return f; }
        return null;
    }
    private void sees(String words) throws Exception { until("\u201c" + words + "\u201d on the screen", () -> shows(words)); }
    private void choose(String words) throws Exception {
        sees(words);
        ShadowLooper.idleMainLooper(300, TimeUnit.MILLISECONDS);
        View v = find(app.getWindow().getDecorView(), words);
        while (v != null && !v.isClickable()) {
            ViewGroup p = v.getParent() instanceof ViewGroup ? (ViewGroup) v.getParent() : null;
            v = p != null && p.getChildAt(0) instanceof Poster ? p.getChildAt(0) : p;          // the name is below its picture
        }
        assertNotNull(words, v);
        assertTrue(words + " takes the highlight", v.requestFocus());
        press(OK);
    }
    /** Something that has no words on it. */
    private View named(View v, String label) {
        if (v.getVisibility() == View.VISIBLE && label.contentEquals(String.valueOf(v.getContentDescription()))) return v;
        for (int i = 0; v instanceof ViewGroup && i < ((ViewGroup) v).getChildCount(); i++) { View f = named(((ViewGroup) v).getChildAt(i), label); if (f != null) return f; }
        return null;
    }
    private View named(String label) { View v = named(app.getWindow().getDecorView(), label); assertNotNull(label, v); return v; }
    private void picture(String name) throws Exception {
        for (int i = 0; i < 20; i++) { Thread.sleep(40); ShadowLooper.idleMainLooper(60, TimeUnit.MILLISECONDS); }
        View v = app.getWindow().getDecorView();
        Bitmap b = Bitmap.createBitmap(1920, 1080, Bitmap.Config.ARGB_8888);
        v.draw(new Canvas(b));
        new File("build/sim").mkdirs();
        try (java.io.OutputStream o = new java.io.FileOutputStream("build/sim/" + name + ".png")) { b.compress(Bitmap.CompressFormat.PNG, 100, o); }
    }

    @Test public void musicPhotosAndBooks() throws Exception {
        start();
        app.showMyList();
        sees("Music"); sees("Photos"); sees("Books");
        picture("yours-list");

        choose("Music");
        sees("Low Tide"); sees("Artists"); sees("Genres");
        picture("yours-music");
        choose("Low Tide");
        sees("First Water"); sees("Ida Marsh");
        picture("yours-album");
        choose("Play");
        until("a song plays", () -> app.screen() instanceof NowScreen && app.tv.music.active() && app.tv.music.now() != null);
        assertEquals("First Water", app.tv.music.now().name);
        picture("yours-now");
        named("Favourite").requestFocus();
        press(OK);
        until("Home knows that it is loved", () -> ask("GET", "/media/Items?recursive=true&includeItemTypes=Audio&filters=IsFavorite&userId=0", null).getJSONArray("Items").length() == 1);
        press(KeyEvent.KEYCODE_MENU);
        sees("Sleep timer");
        press(BACK);
        int had = app.tv.music.at;
        press(KeyEvent.KEYCODE_MEDIA_NEXT);
        if (app.tv.music.queue.size() > 1) assertEquals(had + 1, app.tv.music.at);
        press(BACK, BACK);
        sees("Continue"); sees("Favourites"); named("Now playing");
        picture("yours-music-again");
        app.tv.music.stop();
        press(BACK); press(BACK);

        app.show(new PhotosScreen(app, null));
        until("the photos", () -> ((PhotosScreen) app.screen()).all.size() == 8);
        picture("yours-photos");
        app.go(new PhotoScreen(app, (PhotosScreen) app.screen(), 0, false));
        picture("yours-photo");
        press(RIGHT, RIGHT);
        press(DOWN);
        sees("Add to favourites"); sees("Slideshow");
        choose("About this photo");
        sees(" x ");
        press(BACK, BACK);
        assertTrue(app.screen() instanceof PhotosScreen);

        app.show(new BooksScreen(app));
        sees("Paper Boats"); sees("The Lamp");
        picture("yours-books");
        choose("Paper Boats");
        sees("Two children and a river."); sees("More by Ann Ode");
        picture("yours-book");
        choose("Read");
        sees("Chapter One");
        picture("yours-read");
        press(RIGHT, RIGHT, RIGHT);
        picture("yours-read-on");
        press(OK);
        choose("Size of the letters");
        press(RIGHT, BACK);
        press(OK);
        choose("Chapters");
        choose("Chapter Two");
        until("the second part", () -> shows("Chapter Two, "));
        press(RIGHT);
        press(BACK);
        until("the place is kept", () -> ask("GET", "/media/Items?recursive=true&includeItemTypes=Book&lectusKind=books&filters=IsResumable&userId=0", null).getJSONArray("Items").length() == 1);
        sees("Go on reading");
        picture("yours-book-begun");
        press(BACK);
        sees("Continue");
        choose("The Lamp");
        choose("Listen");
        until("it is read out", () -> app.tv.music.book != null && app.screen() instanceof NowScreen);
        picture("yours-heard");
        app.tv.music.seek(40000);
        until("the second file", () -> app.tv.music.position() >= 39000);
        app.tv.music.stop();
    }

    @Test public void staysWithTheRoomAsAllDevicesDo() throws Exception {
        JSONArray all = new JSONObject(new String(Files.readAllBytes(new File("../apps/home/together/tests/together.json").toPath()), "UTF-8")).getJSONArray("follow");
        assertTrue(all.length() > 20);
        String[] names = {"play", "stand", "jump", "wait"};
        for (int i = 0; i < all.length(); i++) {
            JSONObject o = all.getJSONObject(i), r = o.getJSONObject("room"), m = o.getJSONObject("me");
            Rooms.Place p = new Rooms.Place();
            p.at = r.getLong("at"); p.when = r.getLong("when"); p.runs = r.getBoolean("runs"); p.step = r.getInt("step");
            Rooms.Me me = new Rooms.Me();
            me.ms = m.getLong("ms"); me.step = m.getInt("step"); me.plays = m.getBoolean("plays"); me.loads = m.getBoolean("loads"); me.speeds = m.getBoolean("speeds"); me.fixing = m.getBoolean("fixing"); me.cost = m.getLong("cost");
            long[] is = Rooms.follow(p, me, o.getLong("now"));
            JSONArray want = o.getJSONArray("do");
            assertEquals(o.getString("name"), want.getString(0), names[(int) is[0]]);
            if (want.length() > 1) assertEquals(o.getString("name"), want.getLong(1), is[1]);
        }
    }

    @Test public void watchesTogether() throws Exception {
        start();
        // Films of its own, for both devices.
        new File(dir, "films").mkdir();
        Files.copy(new File(dir, "files/heard").toPath().resolve("The Lamp").toFile().listFiles()[0].toPath(), new File(dir, "films/none.txt").toPath());
        assertEquals(0, new ProcessBuilder("ffmpeg", "-v", "error", "-f", "lavfi", "-i", "testsrc2=s=320x180:d=60:r=25", "-f", "lavfi", "-i", "sine=f=300:d=60", "-c:v", "libx264", "-preset", "ultrafast", "-c:a", "aac", dir + "/films/The Lighthouse (1999).mkv").inheritIO().start().waitFor());
        ask("POST", "/v1/library/folders", new JSONObject().put("name", "Films").put("path", dir + "/films").put("kind", "mixed").toString());
        until("the film is read", () -> { JSONArray a = ask("GET", "/media/Items?recursive=true&includeItemTypes=Movie", null).getJSONArray("Items"); return a.length() == 1 && a.getJSONObject(0).optLong("RunTimeTicks") > 0; });
        app.tv.add(HomeFilms.service(at, id, token, "Home"), (x, why) -> { });
        until("the film is here", () -> app.tv.ready && app.tv.doing == null && app.tv.catalog.movies.size() == 1);
        Play p = Play.of(app.tv, app.tv.catalog.movies.get(0));
        JSONObject title = app.tv.rooms.title(p, 60000);
        assertNotNull("it can be found elsewhere", title);

        // Leo begins on another device and asks Mia, who sits here.
        String tv = token;
        token = ask("POST", "/v1/join", new JSONObject().put("code", ask("POST", "/v1/code", "{}").getString("code")).put("device", new JSONObject().put("id", "99887766aabbccdd").put("name", "Phone").put("kind", "phone")).toString()).getString("token");
        String leo = token;
        JSONObject v = ask("POST", "/v1/together?who=7", new JSONObject().put("title", title).put("at", 0).put("ask", new JSONArray().put("0")).toString());
        String room = v.getJSONObject("room").getString("id");
        sees("Watch too");
        picture("yours-asked");
        choose("Watch too");
        until("the player is open", () -> app.screen() instanceof PlayerScreen);
        until("both are in it", () -> ask("GET", "/v1/together?who=7", null).getJSONObject("room").getJSONArray("people").length() == 2);
        picture("yours-together");
        assertNotNull(app.tv.rooms.room);
        assertEquals(room, app.tv.rooms.room.id);
        // What one does, the other one sees.
        ask("POST", "/v1/together/" + room + "/pause?who=7", "{\"at\":5000}");
        until("it is paused here, too", () -> app.tv.rooms.room != null && !app.tv.rooms.room.want);
        press(BACK);
        for (int i = 0; i < 3 && app.screen() instanceof PlayerScreen; i++) press(BACK);
        until("it is out", () -> ask("GET", "/v1/together?who=7", null).getJSONObject("room").getJSONArray("people").length() == 1);
        token = tv;
    }
}
