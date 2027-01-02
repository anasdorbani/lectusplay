package dev.couch.browser;

import static org.junit.Assert.*;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.view.KeyEvent;
import android.view.View;
import android.view.ViewGroup;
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

import java.io.File;
import java.io.FileOutputStream;
import java.util.List;
import java.util.concurrent.TimeUnit;

/** The library of LectusPlay Home (docs/library.md) against tests/fake_home_library.py. */
@RunWith(RobolectricTestRunner.class)
@Config(sdk = 30, qualifiers = "w960dp-h540dp-television-xhdpi")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
public class LibraryTest {
    private static final String AT = "127.0.0.1:8092", HOME = "http://" + AT, KEY = "home-key";
    private static Process server;
    private ActivityController<MainActivity> tv;
    private MainActivity app;

    @Before public void start() throws Exception {
        Updates.at = "http://127.0.0.1:8099/none/latest";              // never the real releases
        if (server == null) {
            ProcessBuilder b = new ProcessBuilder("python3", new File("../tests/fake_home_library.py").getCanonicalPath());
            b.environment().put("PORT", "8092");
            server = b.redirectErrorStream(true).start();
            assertEquals("ready", new java.io.BufferedReader(new java.io.InputStreamReader(server.getInputStream())).readLine());
        }
        androidx.test.platform.app.InstrumentationRegistry.getInstrumentation().setInTouchMode(false);
        Tv.reset();
        HomeScreen.lastFocused = HomeScreen.lastSite = null;
        HomeFilms.shelf = 0; HomeFilms.pause = 0;
        android.os.SystemClock.setCurrentTimeMillis(System.currentTimeMillis());
        Http.text(HOME + "/test/reset");
        Context c = RuntimeEnvironment.getApplication();
        for (String p : new String[]{"couch", "phones", "device", "here"}) c.getSharedPreferences(p, Context.MODE_PRIVATE).edit().clear().commit();
        c.getSharedPreferences("tv", Context.MODE_PRIVATE).edit().clear().putString("discover", "false").putString("intro", "false").putString("start", Start.DONE).putString("metwho", "true").putString("askwho", "false").commit();
        // This TV has joined.
        c.getSharedPreferences("home", Context.MODE_PRIVATE).edit().clear().putString("token", KEY).putString("home", new JSONObject(Http.text(HOME + "/v1/hello")).getString("id")).putString("at", AT).putString("name", "Hall cupboard").commit();
    }

    private void open() { tv = Robolectric.buildActivity(MainActivity.class).setup(); app = tv.get(); idle(); }
    private void shut() { try { tv.pause().stop().destroy(); } catch (RuntimeException already) { /* closed by the test */ } ShadowLooper.idleMainLooper(1000, TimeUnit.MILLISECONDS); tv = null; }
    @After public void end() { if (tv != null) shut(); }
    @AfterClass public static void stop() { if (server != null) server.destroy(); server = null; }

    // ---------------------------------------------------------------- hands and eyes

    private interface Is { boolean now() throws Exception; }
    private void until(String what, Is x) throws Exception { boolean is = false; for (int i = 0; i < 300 && !(is = x.now()); i++) { Thread.sleep(50); ShadowLooper.idleMainLooper(50, TimeUnit.MILLISECONDS); } assertTrue(what + "; on screen: " + words(app.getWindow().getDecorView()), is || x.now()); }
    private void idle() { ShadowLooper.idleMainLooper(600, TimeUnit.MILLISECONDS); }
    /** Time for pictures to come and to fade in. */
    private void rest() throws Exception { for (int i = 0; i < 30; i++) { Thread.sleep(40); ShadowLooper.idleMainLooper(60, TimeUnit.MILLISECONDS); } }
    private void press(int... keys) {
        for (int k : keys) {
            long t = android.os.SystemClock.uptimeMillis();
            boolean used = app.dispatchKeyEvent(new KeyEvent(t, t, KeyEvent.ACTION_DOWN, k, 0));
            View f = app.getWindow().getDecorView().findFocus();
            int d = k == KeyEvent.KEYCODE_DPAD_UP ? View.FOCUS_UP : k == KeyEvent.KEYCODE_DPAD_DOWN ? View.FOCUS_DOWN : k == KeyEvent.KEYCODE_DPAD_LEFT ? View.FOCUS_LEFT : k == KeyEvent.KEYCODE_DPAD_RIGHT ? View.FOCUS_RIGHT : 0;
            if (!used && d != 0 && f != null) { View n = f.focusSearch(d); if (n != null && n != f) n.requestFocus(d); }
            app.dispatchKeyEvent(new KeyEvent(t, t + 20, KeyEvent.ACTION_UP, k, 0));
            idle();
        }
    }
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

    // ---------------------------------------------------------------- the lists

    private static JSONArray log() throws Exception { return new JSONArray(Http.text(HOME + "/test/log")); }
    private static int asked(JSONArray l, String path) { int n = 0; for (int i = 0; i < l.length(); i++) if (l.optJSONObject(i).optString("p").equals(path)) n++; return n; }
    private TvDb.Service service() { for (TvDb.Service s : app.tv.services) if (s.folder()) return s; return null; }
    private TvDb.Service add() throws Exception {
        Exception[] no = {null};
        app.tv.add(HomeFilms.service(AT, app.tv.home.id(), KEY, "Hall cupboard"), (x, why) -> no[0] = why);
        until("the lists", () -> no[0] != null || app.tv.ready && app.tv.doing == null && app.tv.status != null && app.tv.status.over && app.tv.catalog.size() > 0);
        if (no[0] != null) throw no[0];
        return service();
    }
    private Item film(String name) { for (Item t : app.tv.catalog.movies) if (t.name.equals(name)) return t; throw new AssertionError("no film " + name); }
    private Item show(String name) { for (Item t : app.tv.catalog.shows) if (t.name.equals(name)) return t; throw new AssertionError("no show " + name); }
    private String cat(Item t) { return app.tv.catalog.cats.get(t.cat).id + " " + app.tv.catalog.cats.get(t.cat).name; }

    @Test public void readsTheLibrary() throws Exception {
        open();
        TvDb.Service s = add();
        assertTrue(s.library());
        assertEquals(Records.sid("folder\n" + app.tv.home.id()), s.sid);
        assertEquals(9, app.tv.catalog.movies.size()); assertEquals(2, app.tv.catalog.shows.size());
        Item g = film("The General");
        assertEquals("34088c9357d2c4ea", g.xid); assertEquals(1926, g.year); assertEquals(3, g.quality); assertEquals("films Films", cat(g));
        String[] m = app.tv.db.more(g.id);
        assertTrue(m[0], m[0].startsWith(HOME + "/media/Items/34088c9357d2c4ea") && m[0].contains("/Images/Primary")); assertFalse(m[0].contains(KEY));
        assertTrue(m[3], BrowseScreen.plotOf(m[3]).startsWith("A railway engineer"));
        Item k = show("The Keeper's Log");
        assertEquals("thekeeperslog", k.xid); assertEquals("a1b2c3d4 Our shows", cat(k));
        assertTrue(Jellyfin.wide(app.tv, k), Jellyfin.wide(app.tv, k).contains("/media/Items/") && Jellyfin.wide(app.tv, k).contains("/Images/Backdrop/0"));
        List<Play.Episode> l = Play.episodes(app.tv, k);
        assertEquals(9, l.size()); assertEquals("c195cee3da8c5027", l.get(1).id); assertTrue(l.get(1).pic, l.get(1).pic.contains("/media/Items/")); assertTrue(l.get(1).plot, l.get(1).plot.startsWith("Episode 1"));
        // Two files of one film are two versions, each with the number 0.3.0 gave it; the edition has its name.
        Play p = Play.of(app.tv, film("Metropolis"));
        assertEquals("75204c9dcd1a7ce6", p.versions.get(0).item.xid); assertEquals("efcf0e0d6323ba3b", p.versions.get(1).item.xid);
        assertTrue(p.versions.get(1).label, p.versions.get(1).label.contains("Restored"));
        p.version = 1;
        Playing o = Playing.open(app.tv, p, false);
        assertTrue(o.url, o.url.startsWith(HOME + "/media/Videos/efcf0e0d6323ba3b/stream?static=true&mediaSourceId=efcf0e0d6323ba3b")); assertFalse(o.url.contains(KEY));
        try (okhttp3.Response r = Http.connect(null, o.url, 5000)) { assertEquals(200, r.code()); }
        o = Playing.open(app.tv, Play.of(app.tv, film("Detour")), false);
        assertTrue(o.url.startsWith(HOME + "/media/videos/")); assertEquals("VideoCodecNotSupported,ContainerNotSupported", o.reasons);
        assertTrue(Playing.open(app.tv, Play.episode(app.tv, k, l, 1), false).url.contains("/media/Videos/c195cee3da8c5027/stream"));
        // Another address: the pictures move along.
        assertTrue(HomeFilms.follow(app.tv, app.tv.services.get(0), "127.0.0.1:9", app.tv.home.id(), "new"));
        assertTrue(app.tv.db.more(g.id)[0].startsWith("http://127.0.0.1:9/media/Items/"));
        assertTrue(app.tv.services.get(0).library());
    }

    /** A TV as 0.3.0 left it: its list, a film and an episode somebody began, a saved film. Then Home and the app are new. */
    @Test public void placesOf030AreFoundAgain() throws Exception {
        Http.text(HOME + "/test/library?on=0");
        open();
        TvDb.Service s = add();
        assertFalse(s.library());
        final String sid = s.sid, film = film("The General").key(), show = show("The Keeper's Log").key(), other = Play.of(app.tv, film("Metropolis")).versions.get(1).item.key();
        List<Play.Episode> l = Play.episodes(app.tv, show("The Keeper's Log"));
        assertTrue(l.get(2).url, l.get(2).url.contains("/v1/film/"));
        app.tv.db.watch(0, place(film, "", "", Item.MOVIE, 1200)); app.tv.db.watch(0, place(l.get(2).key(show("The Keeper's Log")), show, l.get(2).place(), Item.SERIES, 600));
        TvDb.Watched v = place(film("Metropolis").key(), "", "", Item.MOVIE, 900);
        v.ver = other;
        app.tv.db.watch(0, v);
        app.tv.db.put(0, TvDb.MINE, film, "The General", null, true);
        app.tv.prefs.edit().remove("films:" + s.id).commit();          // 0.3.0 kept nothing of the kind
        shut();

        Http.text(HOME + "/test/library?on=1"); log();
        Tv.reset(); HomeFilms.shelf = 0;
        open();
        until("the library by itself", () -> service().library() && app.tv.doing == null && app.tv.status != null && app.tv.status.over);
        assertEquals(sid, service().sid);
        assertNotNull(app.tv.catalog.get(film)); assertNotNull(app.tv.catalog.get(show)); assertNotNull(app.tv.catalog.get(other));
        assertEquals("The General", app.tv.catalog.head(app.tv.catalog.get(film)).name);
        assertEquals(1200, app.tv.db.one(0, film).pos); assertTrue(app.tv.db.has(0, TvDb.MINE, film));
        assertEquals("the version it was left in", other, Play.version(app.tv, film("Metropolis")).key());
        l = Play.episodes(app.tv, show("The Keeper's Log"));
        assertEquals(600, app.tv.db.one(0, l.get(2).key(show("The Keeper's Log"))).pos);
        assertEquals(2, Play.find(l, app.tv.db.one(0, l.get(2).key(show("The Keeper's Log")))));
        idle();
        assertEquals("Continue", ((HomeScreen) app.screen()).names().get(0));
        assertEquals(3, ((HomeScreen) app.screen()).count("Continue"));
        for (HomeRows.Entry e : ((HomeScreen) app.screen()).cards("Continue")) { assertTrue(e.name, e.picture != null && e.picture.contains("/Images/Primary")); assertFalse(e.name, e.story.isEmpty()); }
        for (int i = 0; i < 40; i++) { Thread.sleep(50); ShadowLooper.idleMainLooper(500, TimeUnit.MILLISECONDS); }
        assertEquals("read once", 1, asked(log(), "/media/System/Info/Public"));
        rest(); picture("home_library");
    }
    private static TvDb.Watched place(String key, String parent, String sub, byte kind, int pos) {
        TvDb.Watched w = new TvDb.Watched();
        w.key = key; w.parent = parent; w.title = "As 0.3.0 had it"; w.sub = sub; w.kind = kind; w.pos = pos; w.len = 4000; w.time = System.currentTimeMillis() - pos * 1000L;
        return w;
    }

    @Test public void followsItsChangesButNotUnderAFilm() throws Exception {
        open();
        add();
        for (int i = 0; i < 20; i++) { Thread.sleep(50); ShadowLooper.idleMainLooper(400, TimeUnit.MILLISECONDS); }
        until("nothing to do", () -> app.tv.doing == null); log();
        app.tv.watching = () -> true;
        Http.text(HOME + "/test/changed");
        until("heard", () -> HomeFilms.shelf == 8);
        for (int i = 0; i < 20; i++) { Thread.sleep(30); ShadowLooper.idleMainLooper(1000, TimeUnit.MILLISECONDS); }
        assertEquals(0, asked(log(), "/media/System/Info/Public"));
        app.tv.watching = () -> false;
        until("read again", () -> HomeFilms.had(app.tv) == 8 && app.tv.doing == null);
        assertEquals(9, app.tv.catalog.movies.size());
    }

    /** Signed in as somebody with limits: Home gives what that person may see, and is not asked in the name of others. */
    @Test public void aDeviceOfOnePerson() throws Exception {
        Http.text(HOME + "/test/only?who=1");
        open();
        TvDb.Service s = add();
        assertTrue(s.library()); assertEquals("", Jellyfin.me(s));
        assertEquals(9, app.tv.catalog.movies.size());
        assertTrue(app.tv.sync.info(s, film("Charade")).getJSONObject("info").getString("plot").startsWith("A widow"));
    }

    // ---------------------------------------------------------------- what is seen

    private static int times(String url) throws Exception { return new JSONObject(Http.text(HOME + "/test/missed")).optInt(android.net.Uri.parse(url).getPath()); }
    private void seconds(int n) throws Exception { for (int i = 0; i < n * 4; i++) { Thread.sleep(20); ShadowLooper.idleMainLooper(250, TimeUnit.MILLISECONDS); } }
    private Poster poster(Item t) { Poster p = new Poster(app, 213, 317); p.set(t, app.tv.db.more(t.id)[0]); return p; }

    /** Home says 404 while it still fetches a picture: its name stands there until it comes, and it is asked for again by itself. */
    @Test public void aPictureThatComesLater() throws Exception {
        open();
        add();
        Item t = film("Safety Last!");
        String url = app.tv.db.more(t.id)[0], wide = Jellyfin.wide(app.tv, film("Metropolis"));
        app.showSettings("Your devices"); seconds(10);                 // the first page has all of its own by now, and asks for nothing more
        for (File f : new File(app.getCacheDir(), "pics").listFiles()) f.delete();
        app.pics.trim(); app.pics.forgive();
        Http.text(HOME + "/test/late?n=2");
        assertNotNull(wide);
        Poster p = poster(t);
        Backdrop.Art[] art = {null};
        Backdrop back = new Backdrop(app, false);
        app.pics.behind(back, wide, (a, atOnce) -> art[0] = a);
        until("the name for now", () -> words(p).contains("Safety Last!") && times(url) == 1);
        assertNull(art[0]);
        seconds(2);
        assertEquals("not at once", 1, times(url));
        until("the picture", () -> times(url) == 3 && !words(p).contains("Safety Last!"));
        until("the wide one too", () -> art[0] != null);
        // One that never comes is asked for a few times only, also when it is shown again.
        Http.text(HOME + "/test/late?n=1000");
        Item other = film("Charade");
        String none = app.tv.db.more(other.id)[0];
        Poster q = poster(other);
        seconds(200);
        assertEquals(6, times(none)); assertTrue(words(q).contains("Charade"));
        poster(other); seconds(5);
        assertEquals(6, times(none));
        // Much later it is there, and shown when somebody comes back to it.
        Http.text(HOME + "/test/late?n=0");
        ShadowLooper.idleMainLooper(31, TimeUnit.MINUTES);
        Poster r = poster(other);
        until("there at last", () -> !words(r).contains("Charade"));
    }

    @Test public void postersAndStories() throws Exception {
        open();
        add();
        app.goHome(); idle(); rest();
        assertTrue(((HomeScreen) app.screen()).names().toString(), ((HomeScreen) app.screen()).names().contains("New films"));
        picture("library_home");
        app.openTitle(film("Metropolis"));
        until("the page", () -> app.screen() instanceof TitleScreen); rest();
        assertTrue(shows("In a city split between planners"));
        until("who made it", () -> shows("Brigitte Helm")); rest();
        picture("library_film");
        press(KeyEvent.KEYCODE_BACK);
        app.openTitle(show("The Keeper's Log"));
        until("the episodes", () -> shows("Season 1")); rest();
        assertTrue(shows("A new lighthouse keeper"));
        picture("library_show");
        press(KeyEvent.KEYCODE_BACK);
        app.showBrowse(Item.MOVIE); idle(); rest(); picture("library_movies");
        app.showBrowse(Item.SERIES); idle(); rest(); picture("library_shows");
    }

    private View focus() { return app.getWindow().getDecorView().findFocus(); }
    private String at() { View f = focus(); return f == null ? "" : f.getContentDescription() == null && f instanceof TextView ? "" + ((TextView) f).getText() : "" + f.getContentDescription(); }

    private String firstEpisode() { return find(app.getWindow().getDecorView(), v -> v instanceof Poster && v.getContentDescription() != null && v.getContentDescription().toString().matches("\\d+\\. .*")).getContentDescription().toString(); }
    private void click(String name) { find(app.getWindow().getDecorView(), v -> v.isClickable() && name.contentEquals(v.getContentDescription() == null ? "" : v.getContentDescription())).performClick(); }
    private static View find(View v, java.util.function.Predicate<View> is) {
        if (v.getVisibility() != View.VISIBLE) return null;
        if (is.test(v)) return v;
        if (v instanceof ViewGroup) for (int i = 0; i < ((ViewGroup) v).getChildCount(); i++) { View f = find(((ViewGroup) v).getChildAt(i), is); if (f != null) return f; }
        return null;
    }

    /** Down from the button: people, facts, extras, the collection, more like it. Each leads somewhere. */
    @Test public void theTitlesPage() throws Exception {
        open();
        add();
        app.openTitle(film("Metropolis"));
        until("the people", () -> shows("Brigitte Helm") && shows("Silent cities") && shows("More like this") && shows("Trailers and extras")); rest();
        assertTrue(shows("PG-13")); assertTrue(shows("Maria")); assertTrue(shows("Cast"));
        assertFalse("its drawn name is there instead", shows("Metropolis | 1927, "));
        picture("title_film");
        assertEquals("Play", at());
        press(KeyEvent.KEYCODE_DPAD_DOWN); rest();
        assertEquals("Brigitte Helm, Maria", at());
        picture("title_people");
        press(KeyEvent.KEYCODE_DPAD_DOWN); rest();
        assertEquals("Awards, 4", at());
        assertTrue(shows("Golden Lantern | 1928")); assertTrue(shows("Silver Reel | Nominated")); assertTrue(shows("97%"));
        picture("title_awards");
        focus().performClick(); idle(); picture("title_awards_all"); press(KeyEvent.KEYCODE_BACK);
        press(KeyEvent.KEYCODE_DPAD_DOWN); rest();
        assertEquals("Trailer", at());
        assertTrue(shows("Made in")); assertTrue(shows("Germany")); assertTrue(shows("The one about Metropolis."));
        picture("title_down");
        // A trailer plays, and nothing is remembered of it.
        focus().performClick();
        until("the trailer", () -> app.screen() instanceof PlayerScreen); idle();
        assertTrue(((PlayerScreen) app.screen()).key().startsWith("extra:"));
        press(KeyEvent.KEYCODE_BACK); if (app.screen() instanceof PlayerScreen) press(KeyEvent.KEYCODE_BACK);
        assertTrue(app.screen() instanceof TitleScreen);
        assertTrue(app.tv.db.films(0).isEmpty());
        assertEquals("Trailer", at());
        press(KeyEvent.KEYCODE_DPAD_RIGHT, KeyEvent.KEYCODE_DPAD_DOWN); rest();
        picture("title_set");
        for (int i = 0; i < 4; i++) press(KeyEvent.KEYCODE_DPAD_DOWN);
        rest(); picture("title_end");
        assertTrue(at(), at().contains("Wikidata, TVmaze"));
        focus().performClick(); idle();
        assertTrue(shows("Poster: A. Painter, public domain"));
        press(KeyEvent.KEYCODE_BACK);
        for (int i = 0; i < 8; i++) press(KeyEvent.KEYCODE_DPAD_UP);
        rest(); picture("title_again");
        // Somebody of it, and their films here.
        press(KeyEvent.KEYCODE_DPAD_DOWN);
        focus().performClick();
        until("her page", () -> app.screen() instanceof LifeScreen && shows("In your home")); rest();
        assertTrue(shows("Actor, born 1906 in Gdansk")); assertTrue("without the internet, from Home", shows("Golden Lantern 1929")); assertTrue(shows("never left it")); assertTrue(shows("Metropolis")); assertEquals("Metropolis", at());
        picture("title_life");
        press(KeyEvent.KEYCODE_BACK);
        // The collection as a page.
        app.go(new SetScreen(app, Sets.with(app.tv, film("Metropolis")), Sets.with(app.tv, film("Metropolis")).here(app.tv.catalog))); rest();
        assertTrue(shows("2 movies")); assertTrue(at(), at().startsWith("Play ") || at().startsWith("Resume "));
        picture("title_collection");
        press(KeyEvent.KEYCODE_BACK);
        app.openTitle(show("The Keeper's Log"));
        until("the episodes", () -> shows("Season 1") && shows("Ada Marsh")); rest();
        picture("title_show");
        press(KeyEvent.KEYCODE_DPAD_DOWN); rest();
        picture("title_show_down");
        assertTrue(at(), at().startsWith("Ada Marsh"));
        // The newest first, and it stays so for this show.
        assertEquals("1. Fog Signal", firstEpisode());
        click("Oldest first"); idle();
        assertEquals("4. The Relief Boat", firstEpisode());
        press(KeyEvent.KEYCODE_BACK);
        app.openTitle(show("The Keeper's Log"));
        until("the episodes", () -> shows("Season 1") && shows("The Relief Boat")); rest();
        assertEquals("4. The Relief Boat", firstEpisode());
    }

    /** What belongs to the show never stands as if it were the episode's: its mark, its story. Everybody is named once, every place too. */
    @Test public void whatBelongsToTheEpisode() throws Exception {
        open();
        add();
        app.openTitle(show("The Keeper's Log"));
        until("the page", () -> shows("Odd Vik") && shows("Season 1")); rest();
        assertTrue("a drawn name in a white box is not used", shows("The Keeper's Log | "));
        assertEquals("one name, not a small one above it", 1, seen("The Keeper's Log"));
        assertTrue(shows("Odd Vik | Creator, narrator")); assertFalse(shows("Odd Vik | Creator | "));
        picture("mended_show");
        List<Play.Episode> l = Play.episodes(app.tv, show("The Keeper's Log"));
        assertEquals(8.0f, l.get(1).rating, 0.01f); assertFalse(l.get(1).plot.isEmpty()); assertEquals("", l.get(2).plot); assertEquals(0f, l.get(3).rating, 0f);
        assertNull("without a number nobody is asked", Told.episode(service(), "")); assertNull(Told.episode(service(), null));
        String story = BrowseScreen.plotOf(app.tv.db.more(show("The Keeper's Log").id)[3]);
        assertFalse(story.isEmpty()); assertEquals("", Play.own(story, story)); assertEquals("Its own.", Play.own("Its own.", story)); assertEquals("", Play.own(null, ""));
        for (int i = 0; i < 9; i++) press(KeyEvent.KEYCODE_DPAD_DOWN);
        rest(); picture("mended_show_end");
        assertEquals("Known from TVmaze (CC BY-SA), Wikidata", at());
        for (int n : new int[]{1, 3}) {
            app.watch(Play.episode(app.tv, show("The Keeper's Log"), show("The Keeper's Log"), l, n), 0); idle();
            assertTrue(app.screen() instanceof PlayerScreen);
            assertEquals(n == 1 ? "8" : "", ((PlayerScreen) app.screen()).rated());
            press(KeyEvent.KEYCODE_BACK); if (app.screen() instanceof PlayerScreen) press(KeyEvent.KEYCODE_BACK);
        }
    }
    /** In the player an episode has the poster of its show, and one that Home still fetches takes its place later. Without a poster its own picture stands there, or none. */
    @Test public void theFrameOfAPictureThatComesLater() throws Exception {
        open();
        add();
        app.showSettings("Your devices"); seconds(10);                 // the lists are read again meanwhile, and give everything a new number
        Item t = show("The Keeper's Log");
        List<Play.Episode> l = Play.episodes(app.tv, t);
        for (File f : new File(app.getCacheDir(), "pics").listFiles()) f.delete();
        app.pics.trim(); app.pics.forgive();
        Http.text(HOME + "/test/late?n=2");
        app.watch(Play.episode(app.tv, t, t, l, 2), 0); idle();
        PlayerScreen p = (PlayerScreen) app.screen();
        until("no empty frame", () -> !p.framed());
        for (int i = 0; i < 2 && !p.framed(); i++) seconds(12);         // it is asked for again after 4 seconds, then after 8 and 16
        until("it came", p::framed);
        press(KeyEvent.KEYCODE_BACK); if (app.screen() instanceof PlayerScreen) press(KeyEvent.KEYCODE_BACK);
        l.get(2).pic = "";
        app.watch(Play.episode(app.tv, t, t, l, 2), 0); rest();
        until("the poster of the show", ((PlayerScreen) app.screen())::framed);
        press(KeyEvent.KEYCODE_BACK); if (app.screen() instanceof PlayerScreen) press(KeyEvent.KEYCODE_BACK);
        Play x = Play.episode(app.tv, t, t, l, 2);
        x.icon = "";
        app.watch(x, 0); rest();
        assertFalse("nothing to show", ((PlayerScreen) app.screen()).framed());
    }

    /** Play on the episode's page asks for the same, in the same order, as on the show's page, and neither waits for a place outside. */
    @Test public void playingWaitsForNobody() throws Exception {
        open();
        add();
        Item t = show("The Keeper's Log");
        List<Play.Episode> l = Play.episodes(app.tv, t);
        java.util.concurrent.CountDownLatch slow = new java.util.concurrent.CountDownLatch(1);
        List<String> asked = new java.util.ArrayList<>();
        for (int way = 0; way < 2; way++) {
            app.goHome(); idle();
            if (way == 0) app.openTitle(t); else app.go(new EpisodeScreen(app, new Episodes(app, t, t, l), 1));
            until("the page", () -> shows("Season 1") || shows("season 1")); rest();
            // Everything that asks for the page now hangs, as with an internet that does not answer.
            for (int i = 0; i < 12; i++) { app.tv.ask(() -> { slow.await(); return null; }, null); app.tv.outside(() -> { slow.await(); return null; }, null); app.tv.calmly(() -> { slow.await(); return null; }, null); }
            log();
            StringBuilder b = new StringBuilder();
            if (way == 0) new Episodes(app, t, t, l).start((Page) app.screen(), 1, 0); else click("Play");
            Is film = () -> {
                JSONArray a = log();
                for (int i = 0; i < a.length(); i++) { String p = a.getJSONObject(i).getString("p"); if (!p.contains("/Images/") && !p.startsWith("/test") && !p.startsWith("/v1/")) b.append(p).append(' '); }
                return b.indexOf("/stream") > 0;
            };
            until("it plays, way " + way, film);
            asked.add(b.substring(0, b.indexOf("/stream")));                 // what is told after the film began may come a moment sooner or later
            press(KeyEvent.KEYCODE_BACK); if (app.screen() instanceof PlayerScreen) press(KeyEvent.KEYCODE_BACK);
        }
        slow.countDown();
        System.err.println("ASKED " + asked);
        assertTrue(asked.get(0), asked.get(0).contains("/PlaybackInfo"));
        assertEquals("the same from both pages", asked.get(0), asked.get(1));
    }

    /** One's own films are no TV service: no languages, no channels, and one place where they are looked after. */
    @Test public void ownFilmsAreNoTvService() throws Exception {
        open();
        add();
        app.showSettings("TV services"); idle(); picture("own_services");
        assertFalse(shows("Languages and categories")); assertFalse(shows("Remove Hall cupboard")); assertTrue(shows("Add a TV service"));
        app.go(new ServicesScreen(app)); idle(); assertFalse(shows("Hall cupboard"));
        app.showSettings("Library"); idle(); picture("own_library");
        assertTrue(shows("Update now")); assertFalse(shows("Languages and categories")); assertFalse("the only one stays on", shows("Show them on this TV"));
        app.go(new SmallScreens.Choose(app)); idle(); picture("own_choose");
        assertFalse(shows("Not said")); assertFalse(shows("Channels")); assertTrue(shows("Hide repeats"));
    }

    /** How often words are to be seen, not only there. */
    private int seen(String words) { int[] n = {0}; find(app.getWindow().getDecorView(), v -> { if (v instanceof TextView && words.contentEquals(((TextView) v).getText())) { float a = 1; for (View x = v; x != null; x = x.getParent() instanceof View ? (View) x.getParent() : null) a *= x.getAlpha(); if (a > 0.05f) n[0]++; } return false; }); return n[0]; }

    /** One picture of the season, at the left, however many episodes there are. */
    @Test public void aSeasonWithOneAndWithThirty() throws Exception {
        open();
        add();
        Item t = show("The Keeper's Log");
        List<Play.Episode> all = Play.episodes(app.tv, t);
        for (int n : new int[]{1, 30}) {
            List<Play.Episode> l = new java.util.ArrayList<>();
            for (int i = 0; i < n; i++) { Play.Episode e = new Play.Episode(); Play.Episode x = all.get(1 + i % 4); e.id = x.id; e.season = 1; e.num = i + 1; e.title = x.title; e.pic = x.pic; e.secs = 90; e.day = x.day; l.add(e); }
            app.go(new SeasonScreen(app, new Episodes(app, t, t, l), 1)); rest();
            assertTrue(((Page) app.screen()).back.plain); assertTrue(shows("1 min"));
            picture("mended_season_" + n);
            press(KeyEvent.KEYCODE_BACK);
        }
    }

    /** Woken without a key nothing has the highlight, and the first page still fills itself. */
    @Test public void homeFillsItselfWithoutAKey() throws Exception {
        androidx.test.platform.app.InstrumentationRegistry.getInstrumentation().setInTouchMode(true);
        try {
            open();
            add();
            app.goHome();
            until("the first title", () -> app.screen() instanceof HomeScreen && shows("In a city split between planners")); rest();
            assertNull(at(), focus()); assertEquals("Metropolis", ((HomeScreen) app.screen()).large());
            picture("mended_home");
        } finally { androidx.test.platform.app.InstrumentationRegistry.getInstrumentation().setInTouchMode(false); }
    }

    // ---------------------------------------------------------------- what the admin does with the library

    private static JSONObject admin() throws Exception { return new JSONObject(Http.text(HOME + "/test/admin")); }
    private static boolean told(String method, String path, String body) throws Exception {
        JSONArray l = admin().getJSONArray("asks");
        for (int i = 0; i < l.length(); i++) if (l.getJSONArray(i).getString(0).equals(method) && l.getJSONArray(i).getString(1).equals(path) && l.getJSONArray(i).get(2).toString().contains(body)) return true;
        return false;
    }

    /** Settings, Library: the folders and who sees them, how far Home is, looking now, more, and converting. */
    @Test public void theLibraryOfTheAdmin() throws Exception {
        open();
        TvDb.Service s = add();
        Tv.Person noor = app.tv.add("Noor", "cat", false);
        app.tv.pin("4711"); app.tv.unlocked = true;
        app.showSettings("Library"); idle();
        assertTrue(shows("Your movies, shows and folders")); picture("lib_settings");
        click("Your movies, shows and folders");
        until("the folders", () -> app.screen() instanceof LibraryScreen && shows("Our videos")); rest();
        assertTrue(shows("Looking through Movies")); assertTrue(shows("412 of 1,240")); assertTrue(shows("3 titles need you")); assertTrue(shows("186 shows, 9,412 episodes")); assertTrue(shows("64 episodes")); assertTrue(shows("Not connected. Nothing is lost"));
        assertEquals("3 titles need you. Which movie or show is it?", at());
        picture("lib_folders");
        press(KeyEvent.KEYCODE_DPAD_DOWN, KeyEvent.KEYCODE_DPAD_DOWN, KeyEvent.KEYCODE_DPAD_DOWN); assertEquals("Our videos. 312 videos", at());
        press(KeyEvent.KEYCODE_DPAD_CENTER); assertTrue(shows("Who sees it")); assertTrue(shows("What is in it")); picture("lib_folder");
        click("Noor"); idle();
        Limits.Group g = app.tv.limits(noor.id).groups.get(Limits.sid(s) + ":1");
        assertNotNull(g); assertFalse(g.sees("ours")); assertTrue(g.sees("films"));
        click("Noor"); idle(); assertFalse("and back", app.tv.limits(noor.id).any());
        click("Look through it now"); until("it looks", () -> told("POST", "/v1/library/scan", "ours"));
        assertEquals("the highlight stays", "Our videos. 312 videos", at());
        // More.
        click("More"); idle(); assertTrue(shows("only the name and the year of a title are sent")); picture("lib_more");
        click("Language"); idle(); click("German"); until("the language", () -> told("PUT", "/v1/library/settings", "\"de\"")); idle();
        // Converting, in one sentence.
        assertTrue(shows("Done by the graphics chip, when a device cannot play a movie as it is"));
        find(app.getWindow().getDecorView(), v -> "converter".equals(v.getTag())).performClick(); idle(); picture("lib_converting");
        assertTrue(shows("Pictures are still to come for 31 files."));
        assertEquals("Ready. Not tried out yet what this computer can do", LibraryScreen.words(new JSONObject("{\"tools\":{},\"report\":null,\"going\":[]}")));
        assertEquals("Not possible yet: ffmpeg is missing. Get it here", LibraryScreen.words(new JSONObject("{\"tools\":null,\"report\":null}")));
        assertEquals("Getting ffmpeg, which it needs, 42%", LibraryScreen.words(new JSONObject("{\"tools\":null,\"getting\":{\"on\":true,\"part\":0.42}}")));
        click("Never"); until("never", () -> told("PUT", "/v1/converter", "never"));
        // Taking one out never touches files, and is asked twice. The one Home was started with stays.
        find(app.getWindow().getDecorView(), v -> "folder:films".equals(v.getTag())).performClick(); idle(); assertFalse(shows("Take out of LectusPlay")); app.closePanel();
        find(app.getWindow().getDecorView(), v -> "folder:ours".equals(v.getTag())).performClick(); idle(); click("Take out of LectusPlay"); idle(); assertTrue(shows("Your files stay where they are")); click("Take it out");
        until("it is gone", () -> !shows("Our videos"));
        find(app.getWindow().getDecorView(), v -> "folder:casts".equals(v.getTag())).performClick(); idle(); assertTrue(shows("Who sees it")); assertFalse("it stays one for podcasts", shows("What is in it")); app.closePanel();
        // While nothing is looked through the page has no line for it.
        Http.text(HOME + "/test/admin?still=1"); app.screen(); ((LibraryScreen) app.screen()).again(); until("it is still", () -> !shows("412 of 1,240"));
        rest(); picture("lib_still");
        Http.text(HOME + "/test/admin?own=1");
        app.go(new LibraryScreen(app)); until("not here", () -> shows("Only a device of the admin may change this"));
        press(KeyEvent.KEYCODE_BACK);
        // Who is not the admin does not find it.
        app.tv.pin("4711"); assertNotNull(LibraryScreen.of(app.tv));
    }

    @Test public void aNewFolder() throws Exception {
        open();
        add();
        app.go(new LibraryScreen(app)); until("the folders", () -> shows("Our videos")); idle();
        click("Add a folder"); rest();
        assertTrue(shows("What is in the folder?")); assertEquals("Movies", at()); picture("lib_kind");
        press(KeyEvent.KEYCODE_DPAD_RIGHT, KeyEvent.KEYCODE_DPAD_RIGHT); assertEquals("Movies and shows", at());
        press(KeyEvent.KEYCODE_DPAD_CENTER);
        until("the top", () -> shows("Where are your movies and shows?") && shows("srv")); idle();
        assertEquals("media", at());
        press(KeyEvent.KEYCODE_DPAD_CENTER); until("inside", () -> shows("Use \u201cmedia\u201d")); idle();
        press(KeyEvent.KEYCODE_DPAD_CENTER); until("deeper", () -> shows("Use \u201cmovies\u201d")); idle();
        assertTrue(shows("media  \u203a  movies")); picture("lib_place");
        press(KeyEvent.KEYCODE_BACK); until("up again", () -> shows("Use \u201cmedia\u201d") && at().equals("movies"));
        // What Home says when it cannot, in its own words.
        press(KeyEvent.KEYCODE_DPAD_DOWN, KeyEvent.KEYCODE_DPAD_DOWN); assertEquals("old", at()); press(KeyEvent.KEYCODE_DPAD_CENTER); until("the old one", () -> shows("Use \u201cold\u201d")); idle();
        click("Use \u201cold\u201d"); until("no", () -> shows("already belongs to \"Old disk\""));
        press(KeyEvent.KEYCODE_BACK); until("up again", () -> shows("Use \u201cmedia\u201d") && at().equals("old"));
        press(KeyEvent.KEYCODE_DPAD_UP, KeyEvent.KEYCODE_DPAD_UP, KeyEvent.KEYCODE_DPAD_CENTER); until("movies", () -> shows("Use \u201cmovies\u201d")); idle();
        click("Use \u201cmovies\u201d");
        until("back at the folders", () -> app.screen() instanceof LibraryScreen && shows("Nothing in it yet"));
        assertTrue(told("POST", "/v1/library/folders", "\"kind\":\"mixed\"")); assertEquals("/media/movies", admin().getJSONArray("folders").getJSONObject(7).getString("path"));
    }

    @Test public void titlesThatNeedSomebody() throws Exception {
        open();
        add();
        app.go(new LibraryScreen(app)); until("the folders", () -> shows("3 titles need you")); idle();
        press(KeyEvent.KEYCODE_DPAD_CENTER);
        until("what it could be", () -> app.screen() instanceof MatchScreen && shows("The General")); rest();
        assertTrue(shows("1 of 3")); assertTrue(shows("the.genral.mkv")); assertTrue(at(), at().startsWith("The General") || at().startsWith("The 39 Steps"));
        picture("lib_match");
        click("Later"); until("the next", () -> shows("2 of 3") && at().startsWith("Metropolis")); idle();
        press(KeyEvent.KEYCODE_DPAD_CENTER); until("chosen", () -> told("POST", "/v1/library/match/u1", "\"wikidata\"") && shows("holiday.mp4"));
        until("nothing found", () -> shows("Nothing is called")); picture("lib_match_nothing");
        click("Search another name"); until("typing", () -> app.screen() instanceof ConnectScreen); idle();
        ((android.widget.EditText) find(app.getWindow().getDecorView(), v -> v instanceof android.widget.EditText)).setText("Nosferatu 1922"); click("Save"); 
        until("found by name", () -> app.screen() instanceof MatchScreen && at().startsWith("Nosferatu")); idle();
        click("None of these"); until("none", () -> told("POST", "/v1/library/match/u2", "\"none\"") && shows("the.genral.mkv")); idle();
        click("None of these"); until("done", () -> app.screen() instanceof LibraryScreen && !shows("need")); idle();
        assertEquals("[the 39 steps, 1935] [1917, 0] [metropolis, 1927]", java.util.Arrays.toString(MatchScreen.parts("the 39 steps 1935")) + " " + java.util.Arrays.toString(MatchScreen.parts("1917")) + " " + java.util.Arrays.toString(MatchScreen.parts("metropolis (1927)")));
    }

    /** The same cases as in apps/lectusplay/test/mended_test.dart. */
    @Test public void whatTheDotsSay() {
        final int clear = 0, white = 0xFFFFFFFF, black = 0xFF000000, grey = 0xFF8A8A8A;
        Dot letters = (x, y) -> x > 10 && x < 90 && y > 10 && y < 30 && x % 12 < 5 ? 1 : 0;
        assertTrue("light letters on nothing", Pixels.stands(dots(100, 40, (x, y) -> letters.at(x, y) == 1 ? white : clear)));
        assertFalse("black on a white square", Pixels.stands(dots(100, 40, (x, y) -> letters.at(x, y) == 1 ? black : white)));
        assertFalse("white on a black square is a box too", Pixels.stands(dots(100, 40, (x, y) -> letters.at(x, y) == 1 ? white : black)));
        assertFalse("black letters on a black page", Pixels.stands(dots(100, 40, (x, y) -> letters.at(x, y) == 1 ? black : clear)));
        assertTrue("letters that touch the edge", Pixels.stands(dots(100, 40, (x, y) -> y < 6 || letters.at(x, y) == 1 ? 0xFFE0B040 : clear)));
        assertFalse("only round corners are clear", Pixels.stands(dots(100, 40, (x, y) -> (x < 4 || x > 95) && (y < 4 || y > 35) ? clear : white)));
        assertFalse("nothing at all", Pixels.stands(dots(100, 40, (x, y) -> clear))); assertFalse(Pixels.stands((Bitmap) null));
        assertEquals("a 4:3 picture made wide", .125f, Pixels.bars(dots(160, 90, (x, y) -> x < 20 || x >= 140 ? black : grey)), .001f);
        assertEquals("nearly black after it was packed", .125f, Pixels.bars(dots(160, 90, (x, y) -> x < 20 || x >= 140 ? 0xFF050505 : grey)), .001f);
        for (Dot d : new Dot[]{(x, y) -> grey, (x, y) -> black, (x, y) -> x < 20 ? black : grey, (x, y) -> x < 60 || x > 100 ? black : grey, (x, y) -> x < 20 || x >= 140 ? y == 45 ? grey : black : grey}) assertEquals(0f, Pixels.bars(dots(160, 90, d)), 0f);
        assertEquals(120, Pixels.trim(dots(160, 90, (x, y) -> x < 20 || x >= 140 ? black : grey)).getWidth());
        assertEquals("[Wikipedia (CC BY-SA), TVmaze (CC BY-SA), Wikidata]", Told.places(java.util.Arrays.asList("Wikipedia (CC BY-SA)", "TVmaze", "TVmaze (CC BY-SA)", "Wikidata", "TVmaze")).toString());
        assertEquals("[1 min, 1 min, 1 min, 2 min, 1 h, 1 h 1 min]", java.util.Arrays.asList(Tv.minutes(20), Tv.minutes(90), Tv.minutes(119), Tv.minutes(120), Tv.minutes(3600), Tv.minutes(3719)).toString());
    }
    private interface Dot { int at(int x, int y); }
    private static Bitmap dots(int w, int h, Dot d) { Bitmap b = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888); for (int y = 0; y < h; y++) for (int x = 0; x < w; x++) b.setPixel(x, y, d.at(x, y)); return b; }

    private void hold() { focus().performLongClick(); idle(); }

    /** A show, its seasons, its episodes and its people in depth, with invented answers of the open places. One not seen yet keeps its end to itself. */
    @Test public void inDepth() throws Exception {
        Context c = RuntimeEnvironment.getApplication();
        c.getSharedPreferences("tv", Context.MODE_PRIVATE).edit().putString("discover", "true").putString("trakt.id", "C").commit();
        try (Places web = new Places(Tv.get(c), Places.file("keepers_log.txt"))) {
            open();
            add();
            app.openTitle(show("The Keeper's Log"));
            until("how good it is", () -> shows("How good the episodes are") && shows("The best so far") && shows("Awards") && shows("Filmed at") && shows("Relief Boat")); rest();
            assertTrue(shows("2. A Letter from Shore") || shows("The best so far\n2. "));
            assertTrue(shows("S2 E5, 1 Mar 2099")); assertTrue(shows("Harbour TV")); assertTrue(shows("Golden Lantern"));
            picture("deep_show");
            press(KeyEvent.KEYCODE_DPAD_DOWN);
            rest();
            assertTrue(at(), focus() instanceof Dots);
            assertEquals("the best one is highlighted first", "Season 2, episode 2, 9.1", at());
            picture("deep_dots");
            press(KeyEvent.KEYCODE_DPAD_RIGHT, KeyEvent.KEYCODE_DPAD_RIGHT); assertEquals("Season 2, episode 4", at());
            press(KeyEvent.KEYCODE_DPAD_RIGHT); assertEquals("Season 2, episode 5, not shown yet", at());
            press(KeyEvent.KEYCODE_DPAD_DOWN); assertEquals("Season 1, episode 4, 8.6", at());
            for (int i = 0; i < 4; i++) press(KeyEvent.KEYCODE_DPAD_LEFT);
            assertEquals("Season 1", at());
            focus().performClick();
            until("the season", () -> app.screen() instanceof SeasonScreen && shows("The first winter on the rock.") && shows("8.6")); rest();
            assertTrue(shows("2024, 4 episodes")); assertTrue(at(), at().startsWith("1. Fog Signal"));
            picture("deep_season");
            hold();
            until("the episode", () -> app.screen() instanceof EpisodeScreen && shows("Signe Moen") && shows("Reviews wait until you have seen it")); rest();
            assertTrue(shows("Fog Signal")); assertTrue(shows("season 1, episode 1")); assertTrue(shows("Read all of it")); assertTrue(shows("Directed by"));
            assertFalse("nobody's part", shows("The widow")); assertFalse(shows("I forgot to breathe"));
            assertEquals("Play", at());
            picture("deep_episode_next");
            // A guest of one episode only: the show is there all the same.
            find(app.getWindow().getDecorView(), v -> String.valueOf(v.getContentDescription()).startsWith("Signe Moen")).performClick();
            until("the guest", () -> app.screen() instanceof LifeScreen && shows("In your home")); rest();
            assertTrue(shows("The Keeper's Log")); assertFalse(shows("The widow")); assertTrue(at(), at().startsWith("The Keeper's Log"));
            picture("deep_guest");
            press(KeyEvent.KEYCODE_BACK); rest();
            focusFirst();
            click("Read all of it"); idle();
            assertFalse(shows("Read all of it"));
            click("Show them now"); rest();
            assertTrue(shows("I forgot to breathe")); assertTrue(shows("Nothing happens and everything does.")); assertFalse(shows("the cousin"));
            // Seen: everything is told.
            app.closePanel(); click("More"); idle(); click("Mark as watched"); idle(); rest();
            assertTrue(shows("Play again")); assertTrue(shows("Seen")); assertTrue(shows("The widow")); assertFalse(shows("Reviews wait"));
            picture("deep_episode");
            focusFirst();
            press(KeyEvent.KEYCODE_DPAD_DOWN, KeyEvent.KEYCODE_DPAD_DOWN); rest();
            picture("deep_episode_down");
            // The one beside it comes in its place: Back leads to the season.
            find(app.getWindow().getDecorView(), v -> "after".equals(v.getTag())).performClick(); rest();
            assertTrue(shows("season 1, episode 2")); assertFalse(shows("The widow"));
            press(KeyEvent.KEYCODE_BACK); rest();
            assertTrue(app.screen() instanceof SeasonScreen); assertTrue(at(), at().contains("seen"));
            press(KeyEvent.KEYCODE_BACK); rest();
            assertTrue(app.screen() instanceof TitleScreen);
            // Holding OK on an episode opens its page, and on a season that of the season.
            find(app.getWindow().getDecorView(), v -> v instanceof Poster && String.valueOf(v.getContentDescription()).startsWith("3. ")).performLongClick(); idle();
            assertTrue(app.screen() instanceof EpisodeScreen);
            press(KeyEvent.KEYCODE_BACK);
            find(app.getWindow().getDecorView(), v -> Integer.valueOf(2).equals(v.getTag())).performLongClick(); rest();
            assertTrue(app.screen() instanceof SeasonScreen); assertTrue(shows("4 of 5 episodes so far"));
            press(KeyEvent.KEYCODE_BACK);
            // Somebody of it.
            find(app.getWindow().getDecorView(), v -> String.valueOf(v.getContentDescription()).startsWith("Ada Marsh")).performClick();
            until("her life", () -> app.screen() instanceof LifeScreen && shows("Best known for") && shows("Low Water")); rest();
            assertTrue(shows("Actor and film director, born 1981 in Stavanger")); assertTrue(shows("Golden Lantern 2025, and 1 more")); assertTrue(shows("In your home"));
            picture("deep_life");
            click("Low Water, not here"); idle(); assertTrue(shows("Low Water is not here"));
        }
    }
    /** Too many episodes for the highlight to go to each: it goes from season to season then. */
    @Test public void dotsOfALongShow() throws Exception {
        open();
        List<Seasons.Season> l = new java.util.ArrayList<>();
        java.util.Random r = new java.util.Random(7);
        for (int s = 1; s <= 9; s++) {
            Seasons.Season x = new Seasons.Season();
            x.number = s;
            for (int e = 1; e <= 22; e++) { Seasons.Episode y = new Seasons.Episode(); y.season = s; y.number = e; y.name = "The flood"; y.marks.add(new Mark("TVmaze", String.format(java.util.Locale.ROOT, "%.1f", 6.5 + s % 5 * 0.4 + r.nextFloat()), 0)); x.episodes.add(y); }
            l.add(x);
        }
        int[] to = {-1, -1};
        ViewGroup v = (ViewGroup) Dots.make(app, l, (s, n) -> { to[0] = s; to[1] = n; });
        assertTrue(((Dots) v.getChildAt(0)).tight);
        app.addContentView(v, new ViewGroup.LayoutParams(-1, -1)); v.setBackgroundColor(0xFF000000); idle();
        v.getChildAt(0).requestFocus(); idle();
        assertTrue(at(), at().matches("Season \\d"));
        int was = at().charAt(7) - '0';
        int k = was == 1 ? KeyEvent.KEYCODE_DPAD_UP : KeyEvent.KEYCODE_DPAD_DOWN;
        assertTrue(v.getChildAt(0).dispatchKeyEvent(new KeyEvent(KeyEvent.ACTION_DOWN, k))); rest();
        picture("deep_dots_long");
        v.getChildAt(0).performClick();
        assertEquals(was == 1 ? 2 : was - 1, to[0]); assertEquals(0, to[1]);
        assertNull("two marks say nothing", Dots.make(app, java.util.Collections.singletonList(two()), (s, n) -> { }));
    }
    private static Seasons.Season two() { Seasons.Season s = new Seasons.Season(); s.number = 1; for (int i = 1; i < 6; i++) { Seasons.Episode e = new Seasons.Episode(); e.season = 1; e.number = i; if (i < 3) e.marks.add(new Mark("TVmaze", "8.0", 0)); s.episodes.add(e); } return s; }
    private void focusFirst() { ((Screen) app.screen()).focusFirst(); idle(); }

    /** Moving along a film shows the picture of that moment, with its time and the name of the chapter; the line has gaps where chapters begin. */
    @Test public void picturesAlongTheLine() throws Exception {
        open();
        add();
        app.watch(Play.of(app.tv, film("The General")), 0);
        until("the player", () -> app.screen() instanceof PlayerScreen);
        PlayerScreen p = (PlayerScreen) app.screen();
        Engine e = engine(p);
        until("its length and its pictures", () -> e.length() > 170000 && e.sheets() != null && e.chapters.size() == 4);
        assertEquals("[90, 5, 5, 3]", java.util.Arrays.asList(e.sheets().count, e.sheets().across, e.sheets().down, e.sheets().last()).toString());
        Sheets.Window w = (Sheets.Window) find(p, v -> v instanceof Sheets.Window && v.getVisibility() == View.VISIBLE, true);
        press(KeyEvent.KEYCODE_BACK);                              // the controls go, the film stays
        for (int i = 0; i < 6; i++) press(KeyEvent.KEYCODE_DPAD_RIGHT);
        // A held key: nothing lands until it is let go.
        until("the picture", () -> { hold(KeyEvent.KEYCODE_DPAD_LEFT); hold(KeyEvent.KEYCODE_DPAD_RIGHT); return w.ready() && w.isShown(); });
        ShadowLooper.idleMainLooper(250, TimeUnit.MILLISECONDS);
        picture("timeline");
        assertTrue(shows("Chapter 1"));
        app.dispatchKeyEvent(new KeyEvent(KeyEvent.ACTION_UP, KeyEvent.KEYCODE_DPAD_RIGHT)); idle();
        assertFalse("it landed", w.isShown());
    }
    private void hold(int k) { long t = android.os.SystemClock.uptimeMillis(); app.dispatchKeyEvent(new KeyEvent(t, t, KeyEvent.ACTION_DOWN, k, 1)); }
    private static Engine engine(PlayerScreen p) throws Exception { java.lang.reflect.Field f = PlayerScreen.class.getDeclaredField("engine"); f.setAccessible(true); return (Engine) f.get(p); }
    private static View find(View v, java.util.function.Predicate<View> is, boolean hidden) {
        if (is.test(v)) return v;
        if (v instanceof ViewGroup) for (int i = 0; i < ((ViewGroup) v).getChildCount(); i++) { View f = find(((ViewGroup) v).getChildAt(i), is, hidden); if (f != null) return f; }
        return null;
    }

    // ---------------------------------------------------------------- what Home records

    private static JSONObject tapes(String q) throws Exception { return new JSONObject(Http.text(HOME + "/test/tapes" + q)); }
    private static boolean tape(String method, String path, String in) throws Exception {
        JSONArray a = tapes("").getJSONArray("asks");
        for (int i = 0; i < a.length(); i++) { JSONArray x = a.getJSONArray(i); if (x.getString(0).equals(method) && x.getString(1).equals(path) && x.get(2).toString().replace("\\/", "/").contains(in)) return true; }
        return false;
    }
    /** The row that has this text somewhere in it. */
    private View row(String text) {
        View v = find(app.getWindow().getDecorView(), x -> x instanceof android.widget.TextView && text.contentEquals(((android.widget.TextView) x).getText()));
        while (!(v instanceof Line)) v = (View) v.getParent();
        return v;
    }
    @Test public void whatHomeRecords() throws Exception {
        tapes("?on=1");
        open(); add();
        app.showRecordings();
        until("the recordings of Home", () -> shows("On LectusPlay Home") && shows("Night Ferry")); rest();
        // What does not fit comes first, and says why.
        assertTrue(shows("Not everything fits")); assertTrue(shows("Your service allows two at a time.")); assertTrue(at(), at().startsWith("The Lighthouse Keeper"));
        assertTrue(shows("Recording now")); assertTrue(shows("Will record")); assertTrue(shows("Not recorded")); assertTrue(shows("New episodes")); assertFalse(shows("Left alone"));
        picture("tapes");
        press(KeyEvent.KEYCODE_DPAD_CENTER); assertTrue(shows("Three at once")); assertTrue(shows("Harbour Two")); assertTrue(shows("Leave out another one")); picture("tapes_clash");
        press(KeyEvent.KEYCODE_DPAD_CENTER);                       // the other time comes first
        until("another time is taken", () -> tape("POST", "/v1/recordings/take/p1", "\"channel\":\"8\"") && !shows("Not everything fits")); rest();
        // One that runs.
        find(app.getWindow().getDecorView(), v -> String.valueOf(v.getContentDescription()).startsWith("Harbour Life")).performClick(); idle();
        click("Stop recording"); until("it stops", () -> tape("POST", "/v1/recordings/stop/r3", "") && shows("Nearly ready")); rest();
        // One that is there: kept, and deleted. Somebody else's stays.
        View own = find(app.getWindow().getDecorView(), v -> String.valueOf(v.getContentDescription()).startsWith("The Tide Report"));
        own.performLongClick(); idle(); assertTrue(shows("Never deleted to make room")); picture("tapes_one");
        click("Keep it"); until("kept", () -> tape("PUT", "/v1/recordings/r1", "true"));
        click("Delete"); until("gone", () -> tape("DELETE", "/v1/recordings/r1", "") && !shows("The Tide Report")); ShadowLooper.idleMainLooper(4, TimeUnit.SECONDS);
        find(app.getWindow().getDecorView(), v -> String.valueOf(v.getContentDescription()).startsWith("Night Ferry")).performLongClick(); idle(); assertFalse(shows("Delete")); app.closePanel(); idle();
        // The series, and the settings.
        row("New episodes").performClick(); idle(); assertTrue(shows("The last 5")); picture("tapes_series");
        click("Only new episodes"); until("all episodes", () -> tape("PUT", "/v1/recordings/rule/s1", "\"only_new\":false")); app.closePanel(); idle();
        row("Room, adverts, tuners at home").performClick();
        until("the settings", () -> shows("Room it may take")); assertTrue(shows("500 GB")); picture("tapes_settings");
        click("Find adverts"); until("no adverts", () -> tape("PUT", "/v1/recordings/settings", "\"adverts\":false"));
        click("Find tuners"); until("a tuner", () -> shows("HDHomeRun FLEX") && shows("2 channels")); picture("tapes_tuners"); app.closePanel(); idle();
        // Changed elsewhere: it is here a moment later.
        tapes("?on=1");
        until("news", () -> shows("The Tide Report"));
        // The service is needed: said once, to whoever plays something of it.
        app.tv.services.get(0).sid = "tv1";
        tapes("?need=tv1");
        Tapes.Need[] need = {null};
        until("heard", () -> need[0] != null || (need[0] = app.tv.tapes.need(app.tv.services.get(0).id)) != null);
        assertEquals("p2", need[0].id);
        assertNull(app.tv.tapes.need(app.tv.services.get(0).id));
    }
}
