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

import androidx.test.platform.app.InstrumentationRegistry;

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
import java.util.concurrent.TimeUnit;

/** Runs the real app screens at TV size, presses remote keys and saves pictures to app/build/sim. Web pages are blank here. */
@RunWith(RobolectricTestRunner.class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = 30, qualifiers = "w960dp-h540dp-land-xhdpi")
public class SimulatorTest {
    private static final int UP = KeyEvent.KEYCODE_DPAD_UP, DOWN = KeyEvent.KEYCODE_DPAD_DOWN,
            LEFT = KeyEvent.KEYCODE_DPAD_LEFT, RIGHT = KeyEvent.KEYCODE_DPAD_RIGHT, OK = KeyEvent.KEYCODE_DPAD_CENTER,
            MENU = KeyEvent.KEYCODE_MENU, BACK = KeyEvent.KEYCODE_BACK;
    private ActivityController<MainActivity> tv;
    private MainActivity app;

    @Before public void start() {
        Updates.at = "http://127.0.0.1:8099/none/latest";              // never the real releases
        InstrumentationRegistry.getInstrumentation().setInTouchMode(false);
        Tv.reset();
        HomeScreen.lastEvent = null;                                   // as after a start: no card is remembered
        HomeScreen.lastFocused = HomeScreen.lastSite = null;
        android.os.SystemClock.setCurrentTimeMillis(1798239600000L);   // an ordinary evening, not 1970
        Context c = RuntimeEnvironment.getApplication();
        c.getSharedPreferences("couch", Context.MODE_PRIVATE).edit().clear().commit();
        c.getSharedPreferences("tv", Context.MODE_PRIVATE).edit().clear().putString("discover", "false").commit();      // no internet in these tests
        c.getSharedPreferences("phones", Context.MODE_PRIVATE).edit().clear().commit();
    }

    /** An app left open keeps the clock of the next one: its window is then never laid out. */
    @org.junit.After public void end() {
        if (tv == null) return;
        try { tv.pause().stop().destroy(); } catch (RuntimeException already) { /* the test closed it itself */ }
        ShadowLooper.idleMainLooper(1000, TimeUnit.MILLISECONDS);
        tv = null;
    }

    private void launch(int pages) {
        Store s = new Store(RuntimeEnvironment.getApplication());
        String[][] h = {{"https://archive.org/details/a", "The General"}, {"https://tubitv.com/movies/1", "Free documentaries"},
                {"https://pluto.tv/live", "Live channels"}, {"https://example.com/a/very/long",
                "A page with an extremely long title that keeps going well past the edge of the screen"}};
        for (int i = 0; i < pages; i++) s.visit(h[i % 4][0] + (i > 3 ? i : ""), h[i % 4][1]);
        if (pages > 2) for (int i = pages / 2; i < s.history.size(); i++) s.history.get(i).time -= 86400000L;
        if (pages > 2) s.retitle(s.history.get(0).url, s.history.get(0).title);
        Tv.get(RuntimeEnvironment.getApplication()).keep("intro", "false");      // it takes the first key
        for (String k : new String[]{"start", "metwho"}) Tv.get(RuntimeEnvironment.getApplication()).keep(k, k.equals("start") ? Start.DONE : "true");      // the first time has its own tests: StartTest
        tv = Robolectric.buildActivity(MainActivity.class).setup();
        app = tv.get();
        idle();
    }

    @Test public void offersANewVersion() throws Exception {
        String j = "{\"tag_name\":\"v2.10\",\"body\":\"**Use only one of your services.** With more.\\n\\n- Episodes show the `day` they came out\\n\\n## Install\\n\\n- not news\",\"assets\":[{\"name\":\"notes.txt\",\"browser_download_url\":\"https://x/n\"},{\"name\":\"LectusPlay-TV.apk\",\"size\":6389199,\"digest\":\"sha256:ab\",\"browser_download_url\":\"https://x/a.apk\"},{\"name\":\"lectusplay-phone-2.10.apk\",\"browser_download_url\":\"https://x/p.apk\"}]}";
        assertNull("the same version is not news", Updates.read(j, "2.10"));
        assertNull("2.10 is older than 3.0", Updates.read(j, "3.0"));
        Updates.Fresh f = Updates.read(j, "2.9");
        assertEquals("2.10", f.version); assertEquals("ab", f.sum); assertEquals("https://x/a.apk", f.url);
        assertEquals(java.util.Arrays.asList("Use only one of your services", "Episodes show the day they came out"), f.news);
        launch(0);
        app.offer(f, false); idle();
        assertNotNull(app.panel()); on("Update now"); picture("tv-new-version");
        press(DOWN); on("Later"); press(OK); idle();
        assertNull(app.panel());
        assertEquals("2.10", app.tv.set("later", ""));
        f.url = "http://127.0.0.1:1/none.apk";
        try { Updates.fetch(app, f, p -> { }); fail(); } catch (java.io.IOException expected) { }
        f.url = "http://127.0.0.1:8099/media/chap.txt"; f.size = 0;
        try { Updates.fetch(app, f, p -> { }); fail("another file was taken"); } catch (java.io.IOException expected) { }
        assertFalse("nothing half is left", new File(app.getCacheDir(), "new.apk").length() > 0);
        byte[] b = Http.text(f.url).getBytes("UTF-8");
        StringBuilder x = new StringBuilder();
        for (byte y : java.security.MessageDigest.getInstance("SHA-256").digest(b)) x.append(String.format("%02x", y));
        f.sum = x.toString(); f.size = b.length;
        int[] last = {0};
        assertEquals(b.length, Updates.fetch(app, f, p -> last[0] = p).length());
        assertEquals(100, last[0]);
    }

    /** The section for websites, reached through the menu. */
    private void websites(int pages) { launch(pages); press(LEFT, DOWN, DOWN); on("Websites"); press(OK); }

    private View focus() { return app.getWindow().getDecorView().findFocus(); }

    private void idle() { ShadowLooper.idleMainLooper(600, TimeUnit.MILLISECONDS); }

    private void press(int... keys) {
        for (int k : keys) {
            long t = android.os.SystemClock.uptimeMillis();
            boolean used = app.dispatchKeyEvent(new KeyEvent(t, t, KeyEvent.ACTION_DOWN, k, 0));
            View f = focus();
            int d = k == UP ? View.FOCUS_UP : k == DOWN ? View.FOCUS_DOWN : k == LEFT ? View.FOCUS_LEFT : k == RIGHT ? View.FOCUS_RIGHT : 0;
            if (!used && d != 0 && f != null) {          // what Android's window does with an unused arrow
                View n = f.focusSearch(d);
                if (n != null && n != f) n.requestFocus(d);
            }
            app.dispatchKeyEvent(new KeyEvent(t, t + 20, KeyEvent.ACTION_UP, k, 0));
            idle();
        }
    }

    private String label(View v) {
        if (v == null) return "nothing";
        if (v instanceof EditText) return "address box";
        if (v.getContentDescription() != null) return v.getContentDescription().toString();
        if (v instanceof TextView) return ((TextView) v).getText().toString();
        if (v instanceof ViewGroup) for (int i = 0; i < ((ViewGroup) v).getChildCount(); i++) {
            String s = label(((ViewGroup) v).getChildAt(i));
            if (!s.isEmpty()) return s;
        }
        return "";
    }

    private void on(String want) { assertEquals(want, label(focus())); }

    private boolean shows(String words) { return find(app.getWindow().getDecorView(), words); }

    private boolean find(View v, String words) {
        if (v.getVisibility() != View.VISIBLE) return false;
        if (v instanceof TextView && (((TextView) v).getText().toString().contains(words) || String.valueOf(((TextView) v).getHint()).contains(words))) return true;
        if (v instanceof ViewGroup) for (int i = 0; i < ((ViewGroup) v).getChildCount(); i++)
            if (find(((ViewGroup) v).getChildAt(i), words)) return true;
        return false;
    }

    private void picture(String name) throws Exception {
        View v = app.getWindow().getDecorView();
        assertEquals(1920, v.getWidth());
        assertEquals(1080, v.getHeight());
        Bitmap b = Bitmap.createBitmap(1920, 1080, Bitmap.Config.ARGB_8888);
        v.draw(new Canvas(b));
        File dir = new File("build/sim");
        dir.mkdirs();
        try (FileOutputStream o = new FileOutputStream(new File(dir, name + ".png"))) { b.compress(Bitmap.CompressFormat.PNG, 100, o); }
    }

    @Test public void readsBrands() throws Exception {
        org.json.JSONObject o = Brands.parse("<head><link rel='icon' sizes='32x32' href='/small.png'><LINK href=big.png rel=\"apple-touch-icon\">"
                + "<link rel=icon href=/logo.svg><link rel=\"mask-icon\" href=\"/m.png\"><meta name=theme-color content=\"\">"
                + "<meta property=\"og:site_name\" content=\"A site\">", "https://a.test/x/");
        java.util.List<String> l = Brands.iconUrls(o, "https://a.test/x/");
        assertEquals("https://a.test/x/big.png", l.get(0));
        assertEquals("https://a.test/small.png", l.get(1));
        assertEquals("A site", o.getString("n"));
        assertEquals("https://a.test/apple-touch-icon.png", Brands.iconUrls(null, "https://a.test/x/").get(0));
        Bitmap grey = Bitmap.createBitmap(40, 40, Bitmap.Config.ARGB_8888);
        grey.eraseColor(0xFF222222);
        for (String t : new String[]{"", " ", "#", "#fff", "rgb(1,2,3)", "nonsense", "#12345"}) Brands.colour(grey, t);
        assertEquals(0xFF3355CC, Brands.colour(grey, "#3355cc"));
        Bitmap red = Bitmap.createBitmap(40, 40, Bitmap.Config.ARGB_8888);
        red.eraseColor(0xFFDD2222);
        assertEquals(0xFFDD2222, Brands.colour(red, "#3355cc"));
    }

    @Test public void homeOnFirstRun() throws Exception {
        launch(0);
        on("Add your TV service");
        press(RIGHT); on("From another device");
        press(RIGHT); on("Type it on your phone");
        press(RIGHT); on("Websites");
        press(RIGHT); on("Websites");
        picture("home-first-run");
        press(UP); on("Websites");
        press(LEFT, LEFT, LEFT); on("Add your TV service");
        press(LEFT); on("Home");
        picture("menu-first-run");
        press(UP); on("Search");
        press(UP); on("Search");
        press(DOWN, DOWN); on("History");
        press(DOWN, DOWN); on("Phone remote");
        press(DOWN); on("Me");
        press(DOWN); on("Settings");
        press(DOWN); on("Settings");
        press(RIGHT); on("Add your TV service");
    }

    private boolean menuOpen() { return app.menuOpen; }

    /** Left opens the menu on the place where people are, and Right brings the highlight back to what it was on. */
    @Test public void theMenuOpensFromEveryPageAndGivesTheHighlightBack() throws Exception {
        launch(6);
        String[] places = {"Home", "History", "Websites", "Settings"};
        Runnable[] pages = {app::goHome, app::showHistory, app::showWebsites, () -> app.showSettings(null)};
        for (int i = 0; i < pages.length; i++) {
            pages[i].run();
            idle();
            assertFalse(places[i], menuOpen());
            press(DOWN);
            View was = focus();
            for (int k = 0; k < 4 && !menuOpen(); k++) { was = focus(); press(LEFT); }
            assertTrue(places[i], menuOpen());
            on(places[i]);
            press(LEFT); on(places[i]);
            picture("menu-" + places[i].toLowerCase(java.util.Locale.ROOT));
            press(RIGHT);
            assertFalse(places[i], menuOpen());
            assertSame(places[i], was, focus());
            press(LEFT, OK);                                       // the place we are in: only closes
            assertFalse(places[i], menuOpen());
            assertSame(places[i], was, focus());
        }
        app.showSearch();
        idle();
        press(DOWN, LEFT);
        assertTrue(menuOpen());
        on("Search");
        press(RIGHT); on("g");
        press(RIGHT, LEFT); on("g");
    }

    private interface Is { boolean now() throws Exception; }
    /** Lets the other threads work until something is true. */
    private void until(Is x) throws Exception { boolean is = false; for (int i = 0; i < 200 && !(is = x.now()); i++) { Thread.sleep(50); ShadowLooper.idleMainLooper(50, TimeUnit.MILLISECONDS); } assertTrue(is || x.now()); idle(); }

    /** With the pretend service of the tests, like TvTest. */
    private void service() throws Exception { service("test"); }
    private void service(String user) throws Exception {
        launch(0);
        TvDb.Service s = TvTest.service(user, "x");
        app.tv.add(s, (x, why) -> { });
        until(() -> app.tv.ready && app.tv.doing == null && !app.tv.catalog.movies.isEmpty() && app.tv.status.over);
        app.goHome();
        idle();
    }

    private void menuAndBack(String place) throws Exception {
        assertFalse(place, menuOpen());
        View was = focus();
        for (int k = 0; k < 6 && !menuOpen(); k++) { was = focus(); press(LEFT); }
        assertTrue(place, menuOpen());
        on(place);
        press(RIGHT);
        assertFalse(place, menuOpen());
        // Details that arrive meanwhile draw a button anew: then it is the same one by name.
        if (was.isAttachedToWindow()) assertSame(place, was, focus()); else assertEquals(place, label(was), label(focus()));
    }

    @Test public void theMenuWithAService() throws Exception {
        service();
        app.tv.keep("livefirst", false);      // what Live TV opens with otherwise: liveEventsFirst
        picture("tv-home");
        press(RIGHT, RIGHT);
        menuAndBack("Home");
        press(LEFT, DOWN, OK);
        assertTrue(focus() instanceof GuideView && !menuOpen());
        picture("tv-live");
        assertTrue(shows("Today"));
    }

    @Test public void everyTvPageReachesTheMenu() throws Exception {
        service();
        app.showChannels(); idle();
        picture("tv-live");
        press(DOWN, DOWN);
        press(BACK); on("All channels");
        press(LEFT); on("Live TV");
        picture("tv-live-menu");
        press(RIGHT);
        assertFalse(menuOpen());
        press(RIGHT, UP, UP, UP); on("Search channels");           // over the first channel is the search, over the programmes the day
        press(DOWN, RIGHT, UP, RIGHT); on("Tomorrow");
        picture("tv-live-day");
        press(LEFT, DOWN);
        assertTrue(focus() instanceof GuideView);
        app.showBrowse(Item.MOVIE);
        until(() -> focus() instanceof Poster);
        picture("tv-movies");
        press(RIGHT, DOWN);
        menuAndBack("Movies");
        app.showBrowse(Item.SERIES);
        until(() -> focus() instanceof Poster);
        menuAndBack("Shows");
        press(OK);
        until(() -> shows("More") || shows("Season 1") || shows("Episode") || shows("The Lamp Room"));
        picture("tv-show");
        menuAndBack("Shows");
        press(DOWN, DOWN, RIGHT);
        menuAndBack("Shows");
        app.openTitle(app.tv.catalog.movies.get(0)); idle();
        picture("tv-title");
        menuAndBack("Movies");
        app.showMyList(); idle();
        on("Lists");
        menuAndBack("My list");
        app.save(app.tv.catalog.movies.get(0), TvDb.MINE);
        app.save(app.tv.catalog.channels.get(1), TvDb.FAV);
        app.showMyList(); idle();
        picture("tv-mylist");
        assertTrue(focus() instanceof Poster);
        press(DOWN);
        menuAndBack("My list");
        press(UP, UP); on("Lists");
        press(OK);
        picture("tv-lists");
        press(DOWN, OK);
        assertTrue(shows("Channels"));
        press(BACK);
        app.showRecordings(); idle();
        picture("tv-recordings");
        on("Open the guide");
        menuAndBack("Live TV");
        app.showSettings("TV services"); idle();
        picture("tv-settings");
        press(RIGHT, DOWN);
        menuAndBack("Settings");
        app.showSearch("Movies"); idle();
        for (int k = 0; k < 6; k++) press(RIGHT);
        press(UP);
        picture("tv-search");
        menuAndBack("Search");
        app.go(new SmallScreens.Choose(app)); idle();
        picture("tv-choose");
        menuAndBack("Home");
    }

    private static TvDb.Watched part(Item t, String key, int pos) {
        TvDb.Watched w = new TvDb.Watched();
        w.key = key; w.parent = t.kind == Item.SERIES ? t.key() : ""; w.title = t.name; w.sub = ""; w.icon = ""; w.kind = t.kind; w.pos = pos; w.len = 5000; w.time = System.currentTimeMillis() + pos;
        return w;
    }

    @Test public void removingFromContinueForgetsTheWholeTitle() throws Exception {
        service();
        Item film = app.tv.catalog.movies.get(0), show = app.tv.catalog.shows.get(0);
        int who = app.tv.who();
        app.tv.db.watch(who, part(film, film.key(), 900));
        app.tv.db.watch(who, part(show, show.key() + "/1", 1000));
        app.tv.db.watch(who, part(show, show.key() + "/2", 1100));
        app.showHome(); idle();
        for (int i = 0; i < 8 && !String.valueOf(focus().getTag()).startsWith("Continue|"); i++) press(UP);      // Home keeps the highlight on the channel that had it: up, past the rows between
        on(show.name);
        press(MENU, DOWN, DOWN); on("Remove from Continue");
        picture("tv-remove");
        press(OK);
        assertFalse(app.tv.db.seen(who, show));
        assertTrue(app.tv.db.seen(who, film));
        assertEquals(1, app.tv.db.recent(who, 10).size());
        on(film.name);
        press(MENU, DOWN, DOWN, OK);
        assertTrue(app.tv.db.recent(who, 10).isEmpty());
        assertNotNull(focus());
    }

    /** A film that was begun in two versions is one card, and removing it forgets both. */
    @Test public void oneCardForAllVersions() throws Exception {
        service();
        Item film = null;
        for (Item t : app.tv.catalog.movies) if (t.next != null) { film = t; break; }
        assertNotNull(film);
        int who = app.tv.who();
        app.tv.db.watch(who, part(film, film.key(), 900));
        app.tv.db.watch(who, part(film.next, film.next.key(), 1000));
        app.showHome(); idle();
        HomeScreen h = (HomeScreen) app.screen();
        assertEquals(1, h.count("Continue"));
        app.tv.db.unwatch(who, film);
        assertTrue(app.tv.db.recent(who, 10).isEmpty());
    }

    /** The panel that rises from the bottom of the player. */
    @Test public void episodesSimilarTitlesAndChannelsUnderThePicture() throws Exception {
        service();
        Item show = app.tv.catalog.shows.get(0);
        java.util.List<Play.Episode> l = new java.util.ArrayList<>();
        for (int s = 1; s < 3; s++) for (int n = 1; n < 7; n++) { Play.Episode e = new Play.Episode(); e.id = "" + (s * 100 + n); e.ext = "mp4"; e.season = s; e.num = n; e.title = "Part " + n; e.plot = "What happens in " + s + "x" + n; e.secs = 1500; l.add(e); }
        app.watch(Play.episode(app.tv, show, l, 2), 0); idle();
        press(BACK, DOWN, DOWN);
        on("3. Part 3");
        assertTrue(shows("Season 1") && shows("Playing") && shows("What happens in 1x3"));
        picture("tv-shelf-episodes");
        press(RIGHT); on("4. Part 4");
        press(UP); on("Season 1");
        press(OK); on("Season 1");
        press(DOWN); on("Season 2");
        picture("tv-shelf-seasons");
        press(BACK); on("Season 1");                              // only the list closes
        press(OK, DOWN, OK); on("1. Part 1");
        assertTrue(shows("What happens in 2x1"));
        press(UP, OK, DOWN); on("Season 2");                      // the last one: similar shows are in More
        press(BACK, BACK, DOWN);
        picture("tv-player-show");
        tool("Settings"); choose("More like this");
        until(() -> focus() instanceof Poster);
        assertTrue(app.tv.catalog.shows.stream().anyMatch(t -> t != show && t.name.equals(label(focus()))));
        picture("tv-shelf-similar");
        press(BACK);
        assertFalse(shows("More like this"));

        app.watch(Play.of(app.tv, app.tv.catalog.movies.get(0)), 0); idle();
        press(BACK, DOWN, DOWN);
        until(() -> focus() instanceof Poster);
        assertTrue(shows("More like this"));

        Play p = Play.of(app.tv, app.tv.catalog.channels.get(1));
        p.around = app.tv.catalog.channels;
        app.watch(p, 0); idle();
        press(BACK, UP);
        String here = label(focus());
        assertTrue(here, here.contains(app.tv.catalog.channels.get(1).name));
        picture("tv-shelf-channels");
        press(UP); on("All channels");
    }

    /** Something shows the moment the button is pressed, also while something else has to finish first. */
    @Test public void updatingShowsAtOnce() throws Exception {
        service();
        app.showSettings("TV services"); idle();
        TvDb.Service s = app.tv.services.get(0);
        app.tv.updateNow(s);
        assertTrue(app.tv.busy(s));                               // before the other thread did anything
        assertFalse(app.tv.status.live().isEmpty());
        idle();
        press(RIGHT);
        for (int i = 0; i < 4 && !label(focus()).startsWith("Updat"); i++) press(DOWN);
        assertTrue(shows("Restart update") || shows("is loaded"));
        picture("tv-updating");
        until(() -> app.tv.status.over);
        idle();
        assertTrue(shows("is loaded") && shows("Update now") && shows("Signed in"));
        assertTrue(app.tv.status.detail(app.tv.status.steps[0]).startsWith("Accepted, until "));
    }

    /** The lists belong to the TV: a restart shows them without asking the service for anything. */
    @Test public void aRestartKeepsTheLists() throws Exception {
        service();
        TvDb.Service s = app.tv.services.get(0);
        int[] n = app.tv.counts(s);
        assertTrue(n[0] > 0 && n[1] > 0 && n[2] > 0);
        long updated = s.updated;
        db().execSQL("UPDATE service SET updated=updated-30*86400000, server='http://127.0.0.1:9'");       // a month old, and nobody would answer
        Tv.reset();
        Tv again = Tv.get(app);
        assertArrayEquals("the numbers are there before the lists are", n, again.counts(again.services.get(0)));
        until(() -> again.ready);
        assertEquals(app.tv.catalog.size(), again.catalog.size());
        Thread.sleep(400); idle();
        assertNull("nothing is asked", again.trouble);
        assertTrue(again.status == null && again.troubles.isEmpty());
        assertTrue(updated > 0);
        // Asked for: it signs in right away, and what goes wrong is told without losing anything.
        again.updateNow(again.services.get(0));
        assertTrue(again.busy(again.services.get(0)));
        until(() -> again.status.over);
        assertEquals(Status.SIGN, again.status.now.name);
        assertEquals(Status.FAIL, again.status.now.state);
        assertArrayEquals(n, again.counts(again.services.get(0)));
        assertEquals(app.tv.catalog.size(), again.catalog.size());
    }
    private android.database.sqlite.SQLiteDatabase db() { return app.tv.db.getWritableDatabase(); }

    /** The first loading was cut off, such as by switching the TV off: the next start goes on with what is missing. */
    @Test public void aFirstLoadingGoesOnAfterARestart() throws Exception {
        service();
        int id = app.tv.services.get(0).id, all = app.tv.catalog.size();
        db().execSQL("UPDATE service SET updated=0");
        db().execSQL("DELETE FROM item WHERE kind>0");
        db().execSQL("UPDATE item SET name='Kept from before' WHERE kind=0 AND num=1");
        app.tv.prefs.edit().putString("got:" + id, "0").commit();
        Tv.reset();
        Tv again = Tv.get(app);
        until(() -> again.status != null && again.status.over);
        until(() -> again.catalog.size() == all);
        assertEquals("not fetched twice", "Kept from before", again.catalog.channels.get(0).name);
        assertEquals("", again.set("got:" + id, "?"));
        assertTrue(again.services.get(0).updated > 0);
    }

    /** Every colour can be chosen, the page stays black, and the highlight stays where it was. */
    @Test public void theColours() throws Exception {
        service();
        assertEquals("Purple", Ui.theme);
        app.showSettings("Look"); idle();
        press(RIGHT); on("Purple");
        for (int i = 1; i < Ui.THEMES.length; i++) {
            press(RIGHT); on(Ui.THEMES[i]);
            press(OK); idle();
            on(Ui.THEMES[i]);
            assertEquals(Ui.THEMES[i], app.tv.set("theme", ""));
            assertEquals(Ui.tone(i), Ui.HI);
            assertTrue("readable", ratio(Ui.HI, Ui.ON) >= 4.5 && ratio(Ui.DIM, Ui.INK) >= 7 && ratio(Ui.LINE, Ui.INK) >= 3);
            assertEquals("black", 0xFF000000, ((Page) app.screen()).ground);
            if (i % 3 == 1) picture("tv-look-" + Ui.THEMES[i].toLowerCase());
        }
        press(DOWN); on("Opening animation, off");
        press(OK); on("Opening animation, on"); assertTrue(app.tv.on("intro", true));
        press(OK);
        press(UP);
        for (int i = 0; i < Ui.THEMES.length && !"Look".equals(label(focus())); i++) press(LEFT);
        on("Look");
        app.theme("Purple"); idle();
        on("Purple");
        picture("tv-look");
    }

    /** The opening covers the page, ends by itself or with any key, and that key does nothing else. */
    @Test public void theOpening() throws Exception {
        service();
        for (String theme : Ui.THEMES) { Ui.theme(theme); new Intro(app, new View(app), false, () -> { }); }
        Ui.theme("Purple");
        View was = focus();
        ViewGroup all = (ViewGroup) app.findViewById(android.R.id.content);
        int n = all.getChildCount();
        app.greet(); idle();
        assertEquals(n + 1, all.getChildCount());
        assertEquals("not drawn while covered", 0, all.getChildAt(0).getAlpha(), 0);
        app.dispatchKeyEvent(new KeyEvent(KeyEvent.ACTION_DOWN, OK)); app.dispatchKeyEvent(new KeyEvent(KeyEvent.ACTION_UP, OK));
        until(() -> all.getChildCount() == n);
        // Home may have been filled again below it: the same title, perhaps in a new view.
        assertEquals("the key only ended it", was.getTag(), focus().getTag());
        assertEquals(1, all.getChildAt(0).getAlpha(), 0);
    }

    private static double ratio(int a, int b) { double x = light(a), y = light(b); return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05); }
    private static double light(int c) { double s = 0; double[] w = {0.2126, 0.7152, 0.0722}; for (int i = 0; i < 3; i++) { double v = (c >> 16 - 8 * i & 255) / 255.0; s += w[i] * (v <= 0.03928 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4)); } return s; }

    private static void slow(int seconds) throws Exception { Http.text("http://127.0.0.1:8099/test/slow?s=" + seconds); }

    /** Two services: one switched off shows nothing and is not asked for anything, but has everything again when it is switched on. */
    @Test public void onlyOneOfTwoServices() throws Exception {
        service();
        Tv tv = app.tv;
        app.showSettings("TV services"); idle();
        assertFalse("nothing to choose with one", shows("Use this service"));
        TvDb.Service two = TvTest.service("many", "x");
        two.name = "Second TV";
        tv.add(two, (x, why) -> { });
        until(() -> tv.services.size() == 2 && tv.doing == null && tv.status.over && tv.counts(tv.services.get(1))[1] > 0);
        int a = tv.services.get(0).id, b = tv.services.get(1).id, all = tv.catalog.size();
        Item film = null, own = null;
        for (Item t : tv.catalog.movies) { if (t.service == b && t.next == null) film = t; if (t.service == a && t.next == null) own = t; }
        if (film == null) for (Item t : tv.catalog.shows) if (t.service == b && t.next == null) film = t;
        assertNotNull(film);
        final String key = film.key();
        tv.db.put(tv.who(), TvDb.MINE, key, film.name, "", true);
        app.showSettings("Look"); idle(); app.showSettings("TV services"); idle();
        press(RIGHT);
        int[] n = tv.counts(tv.service(b));

        for (int i = 0; i < 20 && !label(focus()).startsWith("Use Second TV"); i++) press(DOWN);
        assertEquals("Use Second TV, on", label(focus()));
        picture("tv-two-services");
        press(OK);
        until(() -> tv.off(b) && tv.catalog.get(key) == null);
        idle();
        assertEquals("Use Second TV, off", label(focus()));
        assertTrue(shows("Only My TV is on now"));
        picture("tv-one-service-off");
        for (Item t : tv.catalog.channels) for (Item v = t; v != null; v = v.next) assertEquals(a, v.service);
        for (Item t : tv.catalog.movies) for (Item v = t; v != null; v = v.next) assertEquals(a, v.service);
        for (TvDb.Cat c : tv.catalog.cats) assertEquals(a, c.service);
        assertTrue(tv.db.saved(tv.who(), TvDb.MINE).isEmpty());
        assertArrayEquals("known without its lists", n, tv.counts(tv.service(b)));
        assertFalse(tv.several());

        // The last one stays on.
        for (int i = 0; i < 20 && !label(focus()).startsWith("Use My TV"); i++) press(UP);
        press(OK); idle();
        assertEquals("Use My TV, on", label(focus()));
        assertTrue(shows("Turn on another one first"));
        assertFalse(tv.off(a));

        // Still off after a restart.
        try (TvDb again = new TvDb(RuntimeEnvironment.getApplication())) { assertTrue(again.services().get(1).off); }

        tv.use(tv.service(b), true);
        until(() -> !tv.off(b) && tv.catalog.get(key) != null && tv.catalog.size() == all);
        assertEquals(1, tv.db.saved(tv.who(), TvDb.MINE).size());

        // Changing over in one go, then the one that is on is removed: the other takes its place.
        tv.use(tv.service(a), false);
        until(() -> tv.off(a) && tv.catalog.cats.get(0).service == b);
        tv.remove(tv.service(b), () -> { });
        until(() -> tv.services.size() == 1 && !tv.off(a) && tv.catalog.size() > 0);
    }

    /** Changing over from one service to another: live events, channels and groups are those of the other one at once, without a restart. */
    @Test public void theOtherServiceIsThereAtOnce() throws Exception {
        HomeRows.Kept.quiet = 0;
        service();
        final Tv tv = app.tv;
        TvDb.Service two = TvTest.service("clubs", "x");
        two.name = "Second TV";
        tv.add(two, (x, why) -> { });
        until(() -> tv.services.size() == 2 && tv.doing == null && tv.status.over && tv.counts(tv.services.get(1))[0] > 0);
        final int a = tv.services.get(0).id, b = tv.services.get(1).id;
        tv.use(tv.service(b), false);
        until(() -> tv.off(b) && only(a));
        app.showLive(); until(() -> app.screen() instanceof ChannelsScreen || live());
        until(() -> !tv.games.week().isEmpty() && !tv.games.coming().isEmpty());
        for (Games.Game g : tv.games.coming()) for (Soon.Airing x : g.on) assertEquals(a, x.channel.service);

        // The page of what is live stays open meanwhile.
        app.showLive(); until(this::live); idle();
        tv.use(tv.service(b), true); tv.use(tv.service(a), false);
        until(() -> tv.off(a) && only(b));
        for (Games.Game g : tv.games.coming()) for (Soon.Airing x : g.on) assertEquals("no match of the service that is off", b, x.channel.service);
        until(() -> !tv.games.coming().isEmpty() && live() && shown(b));

        // And back, with a category open that the other one does not have.
        String cat = null;
        for (TvDb.Cat c : tv.catalog.cats) if (cat == null && c.kind == Item.LIVE && c.service == b && c.count > 0 && !c.adult && !c.hidden) cat = "cat:" + c.service + ":" + c.id;
        ChannelsScreen.start(cat); app.showChannels(); until(() -> app.screen() instanceof ChannelsScreen); idle();
        final ChannelsScreen s = (ChannelsScreen) app.screen();
        assertFalse(s.list.isEmpty());
        tv.use(tv.service(a), true); tv.use(tv.service(b), false);
        until(() -> tv.off(b) && only(a)); idle();
        until(() -> !s.list.isEmpty() && s.list.get(0).service == a);
        for (Item t : s.list) assertEquals(a, t.service);
        app.showLive(); until(this::live);
        until(() -> !tv.games.coming().isEmpty());
        for (Games.Game g : tv.games.coming()) for (Soon.Airing x : g.on) assertEquals(a, x.channel.service);
    }
    private boolean live() { return app.screen() instanceof HomeScreen && ((HomeScreen) app.screen()).live(); }
    private boolean only(int service) { if (app.tv.catalog.channels.isEmpty()) return false; for (Item t : app.tv.catalog.channels) if (t.service != service) return false; return true; }
    /** Every match on the page is on a channel of that service. */
    private boolean shown(int service) { java.util.List<HomeRows.Entry> l = ((HomeScreen) app.screen()).events; if (l.isEmpty()) return false; for (HomeRows.Entry e : l) if (e.item != null && e.item.service != service) return false; return true; }

    /** Stopping ends at once and loses nothing; restarting begins again by itself. */
    @Test public void stoppingAnUpdate() throws Exception {
        service();
        Tv tv = app.tv;
        TvDb.Service s = tv.services.get(0);
        int all = tv.catalog.size();
        int[] n = tv.counts(s);
        app.showSettings("TV services"); idle();
        press(RIGHT);
        for (int i = 0; i < 4 && !label(focus()).startsWith("Update now"); i++) press(DOWN);
        on("Update now");
        slow(30);
        try {
            press(OK);
            until(() -> tv.status.now != null && tv.status.now.name.equals("Channels") && tv.status.read > 0);
            on("Restart update");                                   // the highlight stays in its place
            View again = focus();
            picture("tv-update-running");
            press(RIGHT); on("Stop update");
            assertEquals("on the same line", again.getParent(), focus().getParent());
            press(LEFT); on("Restart update");
            press(DOWN); assertNotSame(again, focus()); press(UP); on("Restart update");
            press(RIGHT, RIGHT); on("Stop update");
            idle(); on("Stop update");
            picture("tv-update-stop");
            long t = System.nanoTime();
            press(OK);
            until(() -> tv.status.over && tv.doing == null);
            assertTrue("at once", System.nanoTime() - t < 5e9);
            on("Update now");
            assertTrue(tv.status.stopped && tv.trouble == null && tv.troubles.isEmpty() && tv.status.wrong() == null);
            assertTrue(shows("stopped") && !shows("Stop update"));
            picture("tv-update-stopped");
            assertEquals(0, tv.status.part(tv.status.now), 0);
            assertTrue(shows("As before") && !shows("Not loaded"));
            assertEquals(all, new Catalog(tv.db, true, true, false).size());
            assertArrayEquals(n, tv.counts(s));
            // A restart: the first one ends and another one runs to its end.
            press(OK);
            until(() -> tv.status.now != null && tv.status.now.name.equals("Channels") && tv.status.read > 0);
            Status first = tv.status;
            slow(0);
            press(OK);
            until(() -> tv.status != first && tv.status.over && tv.doing == null);
            assertTrue(first.over && first.stopped && !tv.status.stopped && tv.status.wrong() == null);
            until(() -> tv.catalog.size() == all);
            on("Update now");
            // While a film list is half here, and with the network silent before any answer.
            slow(30);
            tv.updateNow(s); tv.stop(s);
            until(() -> tv.status.over && tv.doing == null);
            assertFalse(tv.queued(s));
        } finally { slow(0); }
        tv.updateNow(s);
        until(() -> tv.status.over && tv.doing == null);
        assertFalse(tv.status.stopped);
        assertEquals(all, tv.catalog.size());
    }

    /** A first loading that was stopped stays stopped after a restart of the app, and Update now does the rest. */
    @Test public void stoppingTheFirstLoading() throws Exception {
        launch(0);
        Tv tv = app.tv;
        slow(30);
        try {
            boolean[] told = {false};
            tv.add(TvTest.service("test", "x"), (x, why) -> { assertNull(why); told[0] = true; });
            until(() -> tv.status.now != null && tv.status.now.name.equals("Channels") && tv.status.read > 0);
            tv.stop(tv.db.services().get(0));
            until(() -> told[0] && tv.status.over);
        } finally { slow(0); }
        assertEquals("signed in, so it stays", 1, tv.services.size());
        assertEquals(0, tv.services.get(0).updated);
        Tv.reset();
        Tv again = Tv.get(app);
        until(() -> again.ready);
        Thread.sleep(500); idle();
        assertNull("it does not begin by itself", again.status);
        again.updateNow(again.services.get(0));
        until(() -> again.status.over && !again.catalog.movies.isEmpty());
        assertNull(again.status.wrong());
        assertTrue(again.services.get(0).updated > 0);
    }

    /** Groups, channels, programmes: left always goes one level back, and time moves only inside the programmes. */
    @Test public void liveTvHasThreeLevels() throws Exception {
        service();
        app.showChannels();
        until(() -> focus() instanceof GuideView);
        picture("tv-live");                                       // the programmes are read when the guide is drawn
        until(() -> ((GuideView) focus()).show() != null);
        GuideView g = (GuideView) focus();
        Item first = g.channel();
        TvDb.Show now = g.show();
        press(DOWN, DOWN); assertNotSame(first, g.channel());
        assertFalse(g.deep());
        press(LEFT); on("All channels");                         // one step, whatever the channel keeps
        press(LEFT); assertTrue(menuOpen());
        press(RIGHT); press(RIGHT); assertSame(g, focus());
        press(UP, UP); assertSame(first, g.channel());
        press(RIGHT); assertTrue(g.deep()); assertEquals(now.start, g.show().start);
        picture("tv-live-programmes");
        press(RIGHT, RIGHT); assertTrue(g.show().start >= now.stop);
        press(LEFT, LEFT); assertTrue(g.deep()); assertEquals(now.start, g.show().start);
        press(LEFT); assertFalse(g.deep()); assertSame(g, focus());
        press(RIGHT, RIGHT); press(BACK); assertFalse(g.deep()); assertEquals(now.start, g.show().start);
        press(BACK); on("All channels");
        press(RIGHT); press(OK);                                  // chosen: marked, also from the groups
        idle();
        press(DOWN, DOWN); picture("tv-live-chosen");
        press(LEFT); on("All channels"); picture("tv-live-groups");
    }

    /** Out to the VPN app and back: the channel is asked for again without a key press. */
    @Test public void thePreviewComesBackWithTheApp() throws Exception {
        service();
        app.showChannels();
        until(() -> focus() instanceof GuideView);
        Item t = ((GuideView) focus()).channel();
        until(() -> app.showing(t));
        tv.pause().stop(); rest();
        assertFalse(app.showing(t));
        tv.start().resume();
        until(() -> app.showing(t));
    }

    /** With the TV switched off no sound gets out and the player stands still. Then the connection is let go until sound gets out again. */
    private void typed(String s) { android.widget.EditText f = (android.widget.EditText) focus(); f.setText(s); f.setSelection(s.length()); }
    @Test public void signsInAtAPortal() throws Exception {
        launch(0);
        TvDb.Service s = new TvDb.Service(); s.name = "My TV";
        app.go(new ConnectScreen(app, s)); idle();
        for (int i = 0; i < 6 && !label(focus()).equals("Portal"); i++) press(i == 0 ? UP : RIGHT);
        on("Portal"); press(OK); idle();
        assertTrue(shows("MAC address your provider knows"));
        typed("http://127.0.0.1:8099/c/");
        press(DOWN); typed("12");
        picture("tv-portal");
        press(DOWN); assertEquals("Username, only if the portal asks for one", focus().getContentDescription()); press(DOWN, DOWN); on("Connect"); press(OK);
        assertTrue(shows("six pairs"));
        picture("tv-portal");
        press(UP, UP, UP); typed("00-1a-79-00-00-01");
        press(DOWN, DOWN, DOWN); on("Connect"); press(OK);
        until(() -> app.tv.ready && app.tv.doing == null && !app.tv.catalog.movies.isEmpty() && app.tv.status.over);
        assertEquals("00:1A:79:00:00:01", app.tv.services.get(0).user);
    }

    @Test public void waitsWhileTheTvIsOff() throws Exception {
        service();
        final boolean[] out = {false};
        final int[] asked = {0};
        Engine.sounds = () -> { asked[0]++; return out[0]; };
        try {
            app.showChannels();
            until(() -> focus() instanceof GuideView);
            press(OK); rest();
            androidx.media3.common.PlaybackException e = new androidx.media3.common.PlaybackException("Unexpected runtime error",
                    new IllegalStateException("Player stuck playing with no progress for 10000 ms"), androidx.media3.common.PlaybackException.ERROR_CODE_TIMEOUT);
            Item t = app.chosen();
            engine().onPlayerError(e);
            until(() -> engine().quiet);
            assertTrue(engine().active()); assertSame(t, app.chosen());
            int n = asked[0];
            org.robolectric.shadows.ShadowLooper.idleMainLooper(5, java.util.concurrent.TimeUnit.SECONDS);
            until(() -> asked[0] > n);
            assertTrue(engine().quiet);                            // still off: it keeps listening
            out[0] = true;
            for (int i = 0; i < 10 && engine().quiet; i++) { org.robolectric.shadows.ShadowLooper.idleMainLooper(5, java.util.concurrent.TimeUnit.SECONDS); rest(); }
            assertFalse(engine().quiet); assertTrue(engine().active());
            out[0] = false;
            engine().onPlayerError(e);
            until(() -> engine().quiet);
            press(DOWN);                                           // a press on the remote is enough
            assertFalse(engine().quiet);
            app.goHome(); idle();
        } finally { Engine.sounds = Sound::moves; }
    }

    /** The light of a picture is added to the page; were it solid, it would hide the video under the page, as it once did on the TV. */
    @Test public void theLightLeavesTheVideoVisible() {
        Bitmap white = Bitmap.createBitmap(320, 180, Bitmap.Config.ARGB_8888);
        for (int colour : new int[]{0xFFFFFFFF, 0xFF20C040, 0xFF000000}) {
            white.eraseColor(colour);
            Bitmap l = Backdrop.light(white, false);
            for (int y = 0; y < l.getHeight(); y++) for (int x = 0; x < l.getWidth(); x++) assertTrue(android.graphics.Color.alpha(l.getPixel(x, y)) < 140);
            assertTrue("where the picture is", android.graphics.Color.alpha(l.getPixel(l.getWidth() * 5 / 6, l.getHeight() / 5)) < 30);
        }
    }

    /** Android only shows an app the others it has asked for, so every known VPN app must be in the manifest too. */
    @Test public void knownVpnAppsAreInTheManifest() throws Exception {
        String m = new String(java.nio.file.Files.readAllBytes(java.nio.file.Paths.get("src/main/AndroidManifest.xml")), "UTF-8");
        for (String v : MainActivity.VPNS) assertTrue(v, m.contains("<package android:name=\"" + v + "\" />"));
    }

    /** Channels by name with their numbers in order, and the search beside the picture: names, what is on now, and what is still to come. */
    @Test public void searchesChannelsWhereTheyAre() throws Exception {
        assertTrue(Catalog.natural("Sport 2", "Sport 11") < 0 && Catalog.natural("sport 02 HD", "Sport 2 FHD") > 0 && Catalog.natural("Sport", "Sport 1") < 0 && Catalog.natural("|UK| Arena", "Boxing") > 0);
        service();
        app.showChannels();
        until(() -> focus() instanceof GuideView);
        GuideView g = (GuideView) focus();
        ChannelsScreen page = (ChannelsScreen) app.screen();
        String first = g.channel().name;
        press(DOWN); assertTrue(first + " before " + g.channel().name, Catalog.natural(first, g.channel().name) < 0);
        press(UP, UP, LEFT); on("Order: by name");
        press(OK); on("Order: by number"); press(DOWN); assertSame(g, focus());
        for (int i = 0; i < 40 && focus() == g; i++) press(UP);
        press(LEFT, OK); on("Order: by name");
        press(RIGHT); on("Search channels"); press(OK); on("a");
        assertEquals("Search channels and programmes", page.label());
        press(OK, RIGHT, RIGHT, RIGHT, RIGHT, RIGHT, RIGHT); on("Delete");       // beside every row of letters
        press(DOWN); on("Space"); press(OK); assertEquals("a ", page.words());
        press(LEFT); on("r"); press(DOWN); on("x"); press(RIGHT); on("Space"); press(LEFT); on("x");     // back to the row it came from
        press(UP, UP); on("l"); press(RIGHT); on("Delete"); press(LEFT); on("l"); press(DOWN, DOWN, DOWN); on("3"); press(RIGHT); on("Space");     // from the lower rows too
        press(UP, OK); assertEquals("a", page.words());
        press(UP); if (!label(focus()).equals("Clear")) press(UP);
        on("Clear"); press(OK); assertEquals("", page.words()); on("a");
        page.typed("pitch", false);
        until(() -> g.size() > 0 && g.channel().name.equals("Pitch One"));
        rest(); picture("tv-live-search"); picture("tv-live-search");
        page.typed("full time", false);
        until(() -> g.size() > 0 && g.show() != null && g.show().title.equals("Full time"));
        rest(); picture("tv-live-search-programme");
        press(RIGHT, RIGHT, RIGHT, RIGHT, RIGHT, RIGHT, RIGHT); assertSame(g, focus());
        rest(); picture("tv-live-found");
        press(BACK); on("a");
        page.typed("zzqx", false);
        until(() -> g.size() == 0); rest(); picture("tv-live-nothing");
        press(BACK); rest();
        assertNull(page.label());
        assertTrue(focus() instanceof GuideView || label(focus()).equals("All channels"));
    }

    /** The picture beside the channels grows to the whole screen and comes back, always the same one; nothing starts anew. */
    @Test public void thePictureGrowsAndComesBack() throws Exception {
        service();
        app.showChannels();
        until(() -> focus() instanceof GuideView);
        picture("tv-live");                                       // the programmes are read when the guide is drawn
        until(() -> ((GuideView) focus()).show() != null);
        Item t = ((GuideView) focus()).channel();
        press(OK); assertSame(t, app.chosen());
        assertFalse(app.pictured());                              // its sign stands there until the picture comes
        engine().onRenderedFirstFrame(); rest();
        assertTrue(app.pictured());
        View stage = engine().stage;
        assertEquals(1280f / 1920, stage.getScaleX(), 0.001f); assertEquals(640, stage.getTranslationX(), 1);
        press(RIGHT); rest(); assertEquals(1000, stage.getTranslationX(), 1);
        press(LEFT); rest(); assertEquals(640, stage.getTranslationX(), 1);
        press(LEFT); rest(); assertEquals(760, stage.getTranslationX(), 1);
        press(RIGHT, OK); rest();
        assertTrue(app.screen() instanceof PlayerScreen);
        assertEquals(1, stage.getScaleX(), 0); assertEquals(0, stage.getTranslationX(), 0);
        assertTrue(engine().pictured() && engine().showing(t));
        press(BACK); rest(); if (app.screen() instanceof PlayerScreen) press(BACK); rest();
        assertTrue(app.screen() instanceof ChannelsScreen);
        assertEquals(640, stage.getTranslationX(), 1);
        assertTrue(app.pictured() && focus() instanceof GuideView);
        press(BACK); assertNull(app.chosen()); assertFalse(app.pictured());
        press(BACK); on("All channels");
    }

    /** Hundreds of keys on every page without waiting for anything, as somebody in a hurry does. Nothing may break, and the highlight is never lost. */
    @Test public void movingFast() throws Exception {
        service();
        int[] keys = {UP, DOWN, LEFT, RIGHT, UP, DOWN, LEFT, RIGHT, DOWN, RIGHT, DOWN, RIGHT, OK, BACK, KeyEvent.KEYCODE_MENU, KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE, KeyEvent.KEYCODE_MEDIA_REWIND,
                KeyEvent.KEYCODE_MEDIA_FAST_FORWARD, KeyEvent.KEYCODE_CHANNEL_UP, KeyEvent.KEYCODE_CHANNEL_DOWN, KeyEvent.KEYCODE_INFO, KeyEvent.KEYCODE_GUIDE, KeyEvent.KEYCODE_5, KeyEvent.KEYCODE_CAPTIONS, KeyEvent.KEYCODE_MEDIA_STOP};
        Runnable[] pages = {() -> app.showHome(), () -> app.showChannels(), () -> app.showBrowse(Item.MOVIE), () -> app.showBrowse(Item.SERIES), () -> app.showMyList(), () -> app.showHistory(),
                () -> app.showSearch(), () -> app.showSettings(null), () -> app.showRecordings(), () -> app.showRemote(), () -> app.showSites()};
        java.util.Random any = new java.util.Random(7);
        for (int p = 0; p < pages.length; p++) for (boolean arrows : new boolean[]{true, false}) {
            pages[p].run();
            idle();
            if (p == 6) {                                              // with something found, and the highlight on it
                ((SearchScreen) app.screen()).set("night");
                until(() -> shows("Night of the Living Dead"));
                for (int i = 0; i < 9 && !(focus() instanceof Poster || focus() instanceof Line); i++) press(RIGHT);
                assertTrue(label(focus()), focus() instanceof Poster || focus() instanceof Line);
                for (int k : keys) if ((k < UP || k > OK) && k != BACK && app.screen() instanceof SearchScreen) press(k);
            }
            StringBuilder did = new StringBuilder("page " + p + ":");
            try {
                for (int i = 0; i < 160 && !app.isFinishing(); i++) {
                    int k = keys[any.nextInt(arrows ? 12 : keys.length)];
                    did.append(' ').append(k);
                    long t = android.os.SystemClock.uptimeMillis();
                    int held = any.nextInt(4) == 0 ? 6 : 1;             // sometimes the key is held
                    for (int r = 0; r < held; r++) {
                        boolean used = app.dispatchKeyEvent(new KeyEvent(t, t + r * 50, KeyEvent.ACTION_DOWN, k, r));
                        int d = k == UP ? View.FOCUS_UP : k == DOWN ? View.FOCUS_DOWN : k == LEFT ? View.FOCUS_LEFT : k == RIGHT ? View.FOCUS_RIGHT : 0;
                        View f = focus(), n = used || d == 0 || f == null ? null : f.focusSearch(d);
                        if (n != null && n != f) n.requestFocus(d);
                    }
                    app.dispatchKeyEvent(new KeyEvent(t, t + 20, KeyEvent.ACTION_UP, k, 0));
                    if (any.nextInt(3) == 0) ShadowLooper.idleMainLooper(any.nextInt(60), TimeUnit.MILLISECONDS);
                }
                idle();
            } catch (Throwable e) { throw new AssertionError(did.toString(), e); }
            if (app.isFinishing()) { launch(0); continue; }
            assertNotNull("the highlight is lost, " + did, focus());
        }
    }

    /** At the top right of each section, for that section only. */
    @Test public void searchAtTheTopRight() throws Exception {
        service();
        String[] names = {"movies", "shows"};
        byte[] kinds = {Item.MOVIE, Item.SERIES};
        for (int i = 0; i < 2; i++) {
            app.showBrowse(kinds[i]);
            until(() -> focus() instanceof Poster);
            View was = focus();
            press(UP, RIGHT); on("Surprise me"); press(RIGHT); on("Search " + names[i]);
            assertTrue(focus().getRight() > app.ui.px(1780));
            picture("tv-seek-" + names[i]);
            press(LEFT, LEFT); on("Filter");
            press(RIGHT, RIGHT, DOWN); assertSame(was, focus());
            press(UP, RIGHT, RIGHT, OK);
            assertTrue(app.screen() instanceof SearchScreen && shows("Search " + names[i]));
        }
        app.showChannels();
        until(() -> focus() instanceof GuideView);
        press(UP); press(UP); on("Search channels");
        picture("tv-seek-channels");
        press(DOWN, DOWN); assertTrue(focus() instanceof GuideView);
        press(UP); press(UP); press(OK);
        assertTrue(app.screen() instanceof ChannelsScreen);       // channels are searched where they are watched
        on("a");
        app.showBrowse(Item.MOVIE);
        until(() -> focus() instanceof Poster);
        press(LEFT, UP, UP, UP); on("Search");
        press(OK); assertFalse("the one in the menu looks everywhere", shows("Search movies"));
    }

    @Test public void theOtherKeysOfTheRemote() throws Exception {
        service();
        app.showBrowse(Item.MOVIE);
        until(() -> focus() instanceof Poster);
        View first = focus();
        press(KeyEvent.KEYCODE_MEDIA_FAST_FORWARD);
        assertNotSame(first, focus());
        assertTrue(focus() instanceof Poster && !menuOpen());
        for (int i = 0; i < 4; i++) press(KeyEvent.KEYCODE_MEDIA_REWIND);
        assertSame(first, focus());                               // stops at the start of the row, not in the menu
        press(KeyEvent.KEYCODE_GUIDE);
        assertTrue(shows("Today") && focus() instanceof GuideView);
        press(KeyEvent.KEYCODE_3);
        ShadowLooper.idleMainLooper(1500, TimeUnit.MILLISECONDS);
        assertEquals(3, ((GuideView) focus()).channel().num);
        press(KeyEvent.KEYCODE_SEARCH);
        assertTrue(shows("Voice"));
        app.showSettings("Remote"); idle();
        press(KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE);                 // nothing to play here
        on("Remote");
        picture("tv-remote");
    }

    /** Every episode says when it was first shown, and a new one on a show's tile is the one that came last. */
    @Test public void daysAndNewEpisodes() throws Exception {
        service();
        Item show = null;
        for (Item t : app.tv.catalog.shows) if (t.name.equals("The Keeper's Log")) show = t;
        app.showBrowse(Item.SERIES);
        until(() -> shows("Added lately") || shows("Services") || shows("Best rated"));
        idle();
        final Item log = show;
        until(() -> { app.tv.news.want(log, n -> { }); return app.tv.news.of(log) != null; });
        News.New n = app.tv.news.of(show);
        assertEquals("Season 3, episode 8, Fog Signal", n.words());
        for (int i = 0; i < 12 && !shows(n.words()); i++) { press(DOWN); idle(); }
        assertTrue("the big words name the episode", shows(n.words()));
        assertTrue(shows(n.dates()));
        assertTrue("the tile as well", shows(n.label()));
        picture("tv-new-episodes");
        press(OK);
        until(() -> app.screen() instanceof TitleScreen && !bones(app.screen()));
        idle();
        assertTrue("it starts at the new episode", shows("1 min, 14 Mar 2024"));
        assertEquals("8. Fog Signal", focus().getContentDescription().toString());
        picture("tv-episode-aim");
        TitleScreen p = new TitleScreen(app, show);
        app.go(p);
        until(() -> !bones(p));
        idle();
        assertTrue(shows("3 min, 7 Jan 2024"));
        picture("tv-episode-days");
    }

    /** The buttons of headphones come to the player's session, not to the window. */
    private void headset(int k) throws Exception {
        android.media.session.MediaSession.Callback c = ((PlayerScreen) app.screen()).headset.buttons;
        for (int a : new int[] {KeyEvent.ACTION_DOWN, KeyEvent.ACTION_UP}) assertTrue(c.onMediaButtonEvent(new android.content.Intent(android.content.Intent.ACTION_MEDIA_BUTTON).putExtra(android.content.Intent.EXTRA_KEY_EVENT, new KeyEvent(a, k))));
        rest();
    }
    private android.media.session.PlaybackState told() { return ((PlayerScreen) app.screen()).headset.session.getController().getPlaybackState(); }

    @Test public void headphonesPauseAndGoOn() throws Exception {
        service();
        app.playTitle(app.tv.catalog.channels.get(0)); idle(); rest();
        PlayerScreen p = (PlayerScreen) app.screen();
        assertFalse(engine().paused());
        headset(KeyEvent.KEYCODE_MEDIA_PAUSE); assertTrue(engine().paused());
        assertEquals(android.media.session.PlaybackState.STATE_PAUSED, told().getState());
        headset(KeyEvent.KEYCODE_MEDIA_PAUSE); assertTrue("pause is never play", engine().paused());
        headset(KeyEvent.KEYCODE_MEDIA_PLAY); assertFalse(engine().paused());
        headset(KeyEvent.KEYCODE_HEADSETHOOK); assertTrue(engine().paused());
        headset(KeyEvent.KEYCODE_HEADSETHOOK); assertFalse(engine().paused());
        assertTrue(p.headset.session.isActive());
        press(BACK); rest(); if (app.screen() instanceof PlayerScreen) press(BACK); rest();
        assertNull("the buttons are for others again", p.headset);
    }

    private void tool(String name) {
        assertTrue("still in the player", app.screen() instanceof PlayerScreen);
        if (!(focus() instanceof android.widget.ImageView) && !label(focus()).equals("About")) press(DOWN);      // from the picture or the line to the icons
        for (int i = 0; i < 20 && !label(focus()).equals(name); i++) press(RIGHT);
        for (int i = 0; i < 20 && !label(focus()).equals(name); i++) press(LEFT);
        on(name);
        press(OK);
    }
    private void choose(String name) { for (int i = 0; i < 20 && !label(focus()).startsWith(name); i++) press(DOWN); for (int i = 0; i < 20 && !label(focus()).startsWith(name); i++) press(UP); assertTrue(label(focus()), label(focus()).startsWith(name)); press(OK); }

    private void key(int k, boolean down, int again) {
        long t = android.os.SystemClock.uptimeMillis();
        app.dispatchKeyEvent(new KeyEvent(t, t, down ? KeyEvent.ACTION_DOWN : KeyEvent.ACTION_UP, k, again));
    }
    private void wait(int ms) { ShadowLooper.idleMainLooper(ms, TimeUnit.MILLISECONDS); }
    /** How high on the screen these words are. */
    private int at(String words) { View v = with(app.screen(), words); int[] p = new int[2]; v.getLocationOnScreen(p); return p[1]; }
    private View with(View v, String words) {
        if (v instanceof TextView) return ((TextView) v).getText().toString().equals(words) ? v : null;
        for (int i = 0; v instanceof ViewGroup && i < ((ViewGroup) v).getChildCount(); i++) { View f = with(((ViewGroup) v).getChildAt(i), words); if (f != null) return f; }
        return null;
    }
    /** The controls are up when the line can be highlighted. */
    private boolean controls() { return shows(" / ") && label(focus()).equals("Timeline") || focus() instanceof android.widget.ImageView; }
    /** Something that can be moved in: the pretend films end after a minute. */
    private Play film(long from) throws Exception {
        Item t = null;
        for (Item x : app.tv.catalog.movies) if (x.name.equals("Metropolis")) t = x;
        Play p = Play.of(app.tv, t);
        app.watch(p, from);
        until(() -> engine().length() > 0);
        return p;
    }

    /** As on YouTube: OK pauses and shows everything with the highlight on Play, Up goes to the line, Down to what else there is; Back hides, then leaves. */
    @Test public void theKeysOfThePlayer() throws Exception {
        service();
        app.showBrowse(Item.MOVIE); idle();
        film(0);
        press(BACK); assertSame(app.screen(), focus());
        assertFalse("nothing over the picture", shows("Metropolis"));
        press(OK);
        assertTrue(engine().paused() && controls());
        on("Play");
        assertTrue("what it is", shows("Metropolis") && shows("1927") && shows("Ends ") && shows(" / ") && shows("More like this"));
        picture("tv-player-film");
        press(OK);
        assertFalse(engine().paused());
        assertSame("they fade", app.screen(), focus());
        assertFalse(shows("Metropolis"));

        press(DOWN);                                              // from the picture to the buttons, without a pause
        assertFalse(engine().paused());
        on("Pause");
        press(LEFT); on("Back 10 seconds"); assertFalse("everybody knows it", shows("Back 10"));
        press(LEFT); on("About"); press(LEFT); on("About");
        press(OK); until(() -> app.panel() != null && shows("the ruler's son"));
        picture("tv-player-about");
        press(BACK); assertSame(app.screen(), focus());
        press(DOWN); on("Pause");
        press(RIGHT); on("Forward 10 seconds");
        press(RIGHT); on("Versions"); press(RIGHT, RIGHT); on("Subtitles"); assertTrue(shows("Subtitles"));
        press(UP); on("Timeline");
        assertFalse(shows("Subtitles"));
        press(DOWN); on("Pause");
        press(DOWN);
        until(() -> focus() instanceof Poster);                   // down from the buttons: more like this
        assertTrue(shows("More like this") && shows("Metropolis"));
        press(UP); on("Pause");                                   // up goes back to them
        press(BACK); assertTrue(app.screen() instanceof PlayerScreen);
        assertSame(app.screen(), focus());
        press(UP); on("Timeline");                                // up from the picture: the line
        press(BACK, BACK); assertFalse(app.screen() instanceof PlayerScreen);

        app.tv.keep("keys.ok", "show");
        film(0);
        press(BACK, OK);
        assertFalse(engine().paused()); on("Pause");
        press(OK); assertTrue(engine().paused()); on("Play");
        press(OK); assertFalse(engine().paused()); assertSame(app.screen(), focus());
        press(KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE); assertTrue(engine().paused()); on("Play");
        press(KeyEvent.KEYCODE_MEDIA_PLAY); assertFalse(engine().paused()); assertSame(app.screen(), focus());
    }

    /** Taps add up and land when they stop. A held key lands when it is let go. Without the controls only the line shows. */
    @Test public void movingInTime() throws Exception {
        service();
        film(0);
        press(OK); assertTrue(engine().paused());
        press(UP); on("Timeline");
        engine().seek(60000); idle();
        long at = engine().position();
        key(RIGHT, true, 0); key(RIGHT, false, 0); wait(300);
        assertEquals("not yet", at, engine().position());
        key(RIGHT, true, 0); key(RIGHT, false, 0); wait(300);
        assertEquals(at, engine().position());
        assertTrue(shows(SeekBarView.clock((int) (at / 1000 + 20)) + " / "));
        wait(400);
        assertEquals("both at once", at + 20000, engine().position());
        key(LEFT, true, 0); key(LEFT, false, 0); wait(700);
        assertEquals(at + 10000, engine().position());

        at = engine().position();
        for (int i = 0; i < 4; i++) { key(RIGHT, true, i); wait(i == 0 ? 600 : 50); }
        assertEquals("the key is still down", at, engine().position());
        key(RIGHT, false, 0);
        assertEquals("let go", at + 40000, engine().position());
        on("Timeline");

        press(BACK); assertSame(app.screen(), focus());
        at = engine().position();
        key(LEFT, true, 0); key(LEFT, false, 0); wait(200);
        assertFalse("only the line", shows("Metropolis"));
        assertTrue(shows(" / "));
        assertSame(app.screen(), focus());
        picture("tv-player-moving");
        key(BACK, true, 0); key(BACK, false, 0); wait(700);
        assertEquals("Back before it lands stays where it was", at, engine().position());
        assertTrue(app.screen() instanceof PlayerScreen);
        key(LEFT, true, 0); key(LEFT, false, 0); wait(700);
        assertEquals(at - 10000, engine().position());
        wait(3000);
        assertFalse("and it goes away", shows(" / "));
        press(KeyEvent.KEYCODE_MEDIA_REWIND); wait(700);          // as far as chosen in Settings
        assertEquals(at - 40000, engine().position());
    }

    /** Names stand over an icon, but not over what everybody knows; and what it is stands over the line. */
    @Test public void theIconsOfAnEpisodeAndAChannel() throws Exception {
        service();
        Item show = null;
        for (Item t : app.tv.catalog.shows) if (t.name.equals("The Keeper's Log")) show = t;
        app.watch(Play.episode(app.tv, show, Play.episodes(app.tv, show), 2), 0); idle();
        press(KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE);
        assertTrue(shows("A Light Offshore") && shows("The Keeper's Log, season 1, episode 3, "));
        on("Play");
        press(RIGHT); on("Next episode"); assertFalse(shows("Next episode"));
        press(LEFT, LEFT); on("Previous episode"); assertFalse(shows("Previous episode"));
        for (int i = 0; i < 9; i++) press(RIGHT);
        on("Settings"); assertTrue(shows("Settings"));
        press(OK); assertTrue(shows("Speed") && shows("Picture shape") && shows("More like this"));
        press(BACK, DOWN, DOWN); on("3. A Light Offshore");

        Play p = Play.of(app.tv, app.tv.catalog.channels.get(1));
        p.around = app.tv.catalog.channels;
        app.watch(p, 0); idle();
        on("Pause");
        press(RIGHT); on("Next channel"); assertFalse(shows("Next channel"));
        press(OK); on("Next channel");                            // the highlight stays, so channels can be stepped through
        assertSame(app.tv.catalog.channels.get(2), playing().item);
        press(UP); on("Timeline");
        press(DOWN, DOWN); assertTrue(shows("All channels"));
        press(BACK, DOWN);
        tool("Record"); idle();
        app.onBackPressed();
    }

    /** Continue, or from the start: without an answer it continues. */
    @Test public void continueOrFromTheStart() throws Exception {
        service();
        Item t = app.tv.catalog.movies.get(0);
        app.watch(Play.of(app.tv, t).ask(), 60000); wait(300);
        assertTrue(engine().paused());
        on("Continue from 1:00");
        assertFalse("the line waits", shows(" / "));
        picture("tv-player-continue");
        press(LEFT); on("From the start");
        press(LEFT); on("From the start");
        press(DOWN); on("From the start");
        press(OK);
        assertFalse(engine().paused());
        on("Pause");
        app.watch(Play.of(app.tv, t).ask(), 60000); wait(300);
        on("Continue from 1:00");
        wait(8000);
        assertFalse(engine().paused());
        assertFalse(shows("Continue from"));
    }

    /** The row of a version in the list, which stands under its language when the list is long. */
    private void choose(java.util.List<Item> all, Item v) {
        Item[] hit = {null};
        int at = 0;
        String name = "";
        for (SidePanel.Item r : Versions.rows(app.tv, all, null, null, (x, n) -> hit[0] = x)) if (!r.head) { r.run.run(); if (hit[0] == v) { name = r.label; break; } at++; }
        for (int i = 0; i < all.size(); i++) press(UP);
        for (int i = 0; i < at; i++) press(DOWN);
        on(name);
        press(OK);
    }

    /** Another quality or language from inside the player: for all episodes of a show, and for a film. */
    @Test public void versionsInThePlayer() throws Exception {
        service("many");
        Item show = null;
        for (Item t : app.tv.catalog.shows) if (t.name.equals("Loki")) show = t;
        assertNotNull(show);
        Item own = Play.version(app.tv, show);
        Play p = Play.episode(app.tv, show, own, Play.episodes(app.tv, own), 2);
        app.watch(p, 0); idle();
        press(KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE);                   // the pretend episodes last less than a minute
        String key = p.key, first = p.url(0, false);
        java.util.List<Item> all = Play.versions(app.tv, show);
        java.util.List<String> names = app.tv.catalog.labels(all);
        Item other = null, italian = null;
        for (Item v : all) { if (v.lang == own.lang && v != own) other = v; if (v.xid.equals("506")) italian = v; }
        String name = names.get(all.indexOf(other));

        tool("Versions");
        assertTrue(shows("Loki, season 1, episode 3") && shows(all.size() > 5 ? Titles.LANGS[own.lang] : names.get(all.indexOf(own))));
        picture("tv-player-versions");
        choose(all, italian);                    // it has two episodes only
        until(() -> shows("This episode is not in "));
        assertEquals(first, p.url(0, false));

        tool("Versions");
        assertTrue(shows("Not there"));
        choose(all, other);
        until(() -> p.version == 1);
        assertTrue(p.url(0, false), p.url(0, false).contains("/" + other.xid + "103."));
        assertEquals("the place is kept under the same episode", key, p.key);
        assertSame("the whole show", other, Play.picked(app.tv, show));
        picture("tv-player-version-changed");

        // It does not open: the one before plays on.
        java.lang.reflect.Field f = MainActivity.class.getDeclaredField("engine");
        f.setAccessible(true);
        java.lang.reflect.Method failed = Engine.class.getDeclaredMethod("failed", int.class);
        failed.setAccessible(true);
        failed.invoke(f.get(app), 404);
        idle();
        assertEquals(first, p.url(0, false));
        assertTrue(shows(name + " does not open"));
        assertSame(own, Play.picked(app.tv, show));
        assertNull(p.wish);

        tool("Versions"); choose(all, other);
        assertEquals(1, p.version);
        ((PlayerScreen) app.screen()).go(3, true); idle(); press(KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE);           // the next one comes from it too
        assertEquals(other, p.now().item);
        assertTrue(p.url(0, false), p.url(0, false).contains("/" + other.xid + "104."));

        // One episode does not open there: this one plays elsewhere, the others stay with it.
        failed.invoke(f.get(app), 404);
        idle();
        assertEquals(own, p.now().item);
        ((PlayerScreen) app.screen()).go(4, true); idle(); press(KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE);
        assertTrue(p.url(0, false), p.url(0, false).contains("/" + other.xid + "105."));

        // Back to the first one, for all of them as well.
        tool("Versions"); choose(all, own);
        ((PlayerScreen) app.screen()).go(3, true); idle(); press(KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE);
        assertEquals(own, p.now().item);

        // One that has only the first episodes: they come from it, the rest from the other, and the page of the show stays whole.
        ((PlayerScreen) app.screen()).go(0, true); idle(); press(KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE);
        final Item few = italian;
        tool("Versions"); choose(all, italian);
        until(() -> p.now().item == few);
        assertSame(own, Play.version(app.tv, show));
        ((PlayerScreen) app.screen()).go(1, true); idle();
        assertSame(few, p.now().item);
        ((PlayerScreen) app.screen()).go(2, true); idle();
        assertSame(own, p.now().item);
        ((PlayerScreen) app.screen()).go(0, true); idle(); press(KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE);
        assertSame(few, p.now().item);
        app.tv.db.watch(app.tv.who(), kept(show, p));
        assertSame("remembered", few, Play.wanted(app.tv, show, own, p.episodes, 1).now().item);
        assertSame(own, Play.wanted(app.tv, show, own, p.episodes, 4).now().item);

        Item film = null;
        for (Item t : app.tv.catalog.movies) if (t.next != null) film = t;
        Play m = Play.of(app.tv, film);
        app.watch(m, 0); idle(); press(KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE);
        Item second = m.versions.get(1).item;
        tool("Versions"); choose(Play.versions(app.tv, m.item), second);
        assertEquals(1, m.version);
        assertSame("a film keeps it", m.versions.get(1).item, Play.picked(app.tv, m.item));
    }

    /** One button on a title's page instead of a row of all versions; a long list stands under its languages. */
    @Test public void versionsInOneList() throws Exception {
        service("many");
        Item show = null, film = null;
        for (Item t : app.tv.catalog.shows) if (t.name.equals("Loki")) show = t;
        for (Item t : app.tv.catalog.movies) if (t.next != null) film = t;
        java.util.List<Item> all = Play.versions(app.tv, show);
        java.util.List<String> names = app.tv.catalog.labels(all);
        Item own = Play.version(app.tv, show), other = null;
        for (Item v : all) if (v.lang != own.lang) other = v;
        TitleScreen p = new TitleScreen(app, show);
        app.go(p);
        until(() -> !bones(p)); idle();
        for (int i = 0; i < 6 && !label(focus()).startsWith("Play"); i++) press(UP);
        assertTrue(label(focus()), label(focus()).startsWith("Play"));
        press(RIGHT); on("Version: " + names.get(all.indexOf(own)));
        picture("tv-title-version");
        press(OK); assertNotNull(app.panel()); picture("tv-title-versions");
        String want = names.get(all.indexOf(other));
        boolean groups = all.size() > 5;
        choose(groups ? Versions.rest(want, Titles.LANGS[other.lang]) : want);
        java.util.List<SidePanel.Item> rows = Versions.rows(app.tv, all, own, null, (v, n) -> Play.pick(app.tv, all.get(0), v));
        assertEquals(all.size(), rows.stream().filter(r -> !r.head).count());
        assertEquals(1, rows.stream().filter(r -> r.checked).count());
        assertNull(app.panel());
        until(() -> !bones(p)); idle();
        assertTrue(label(focus()), label(focus()).startsWith("Play"));
        assertNotSame(own, Play.picked(app.tv, show));

        TitleScreen f = new TitleScreen(app, film);
        app.go(f);
        until(() -> !bones(f)); idle();
        on("Play"); press(RIGHT); assertTrue(label(focus()), label(focus()).startsWith("Version: "));
        java.util.List<Item> films = Play.versions(app.tv, film);
        press(OK); picture("tv-title-many-versions");
        String second = app.tv.catalog.labels(films).get(1);
        choose(films.size() > 5 ? Versions.rest(second, Titles.LANGS[films.get(1).lang]) : second);
        on("Play"); assertSame("chosen, not started", f, app.screen());
        assertSame(films.get(1), Play.version(app.tv, film));
        assertEquals("With subtitles, Full HD", Versions.rest("French with subtitles, Full HD", "French"));
        assertEquals("Standard", Versions.rest("English", "English"));
    }

    /** Continue goes on in the version that played last: for an episode, for a film, and after another one was chosen on the title's page. */
    @Test public void continueKeepsTheVersion() throws Exception {
        service("many");
        final int who = app.tv.who();
        Item show = null, film = null;
        for (Item t : app.tv.catalog.shows) if (t.name.equals("Loki")) show = t;
        for (Item t : app.tv.catalog.movies) if (t.next != null) film = t;
        Item own = Play.version(app.tv, show), other = null;
        java.util.List<Item> all = Play.versions(app.tv, show);
        for (Item v : all) if (v.lang == own.lang && v != own) other = v;

        Play p = Play.episode(app.tv, show, own, Play.episodes(app.tv, own), 2);
        TvDb.Watched w = part(show, p.key, 35);                    // the pretend episodes end after 50 seconds
        w.sub = "Season 1, episode 3";
        app.tv.db.watch(who, w);
        app.resume(w);
        until(() -> app.screen() instanceof PlayerScreen);
        assertSame("nothing known yet", own, playing().now().item);
        press(KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE);
        press(KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE);
        final Play first = playing();
        tool("Versions"); choose(all, other);
        until(() -> first.version == 1);
        assertEquals(other.key(), app.tv.db.one(who, p.key).ver);

        app.showHome(); idle();
        TvDb.Watched now = app.tv.db.recent(who, 5).get(0);
        assertEquals(p.key, now.key);
        assertEquals(other.key(), now.ver);
        now.pos = 1200; now.len = 5000; now.done = false;
        app.tv.db.watch(who, now);
        app.resume(now);
        until(() -> app.screen() instanceof PlayerScreen);
        assertSame(other, playing().now().item);
        assertTrue(playing().url(0, false), playing().url(0, false).contains("/" + other.xid + "103."));
        ((PlayerScreen) app.screen()).go(3, true); idle();
        assertSame("and the next episode", other, playing().now().item);

        // A version chosen on the page of the show counts from then on; one the service dropped does not.
        app.showHome(); idle();
        now.ver = other.key(); now.time = System.currentTimeMillis() + 5000;
        app.tv.db.watch(who, now);
        assertSame(other, Play.wanted(app.tv, show, own, Play.episodes(app.tv, own), 4).now().item);
        app.tv.db.anyVersion(who, show);
        now.ver = "1:2:nolongerthere";
        app.tv.db.watch(who, now);
        assertSame(own, Play.wanted(app.tv, show, own, Play.episodes(app.tv, own), 4).now().item);
        Play.pick(app.tv, show, own);
        assertNull(app.tv.db.one(who, p.key).ver);

        // A film, in a version nobody chose: the first one did not open.
        java.util.List<Item> films = Play.versions(app.tv, film);
        TvDb.Watched m = part(film, film.key(), 900);
        m.ver = films.get(1).key();
        app.tv.db.watch(who, m);
        app.resume(m); idle();
        assertSame(films.get(1), playing().now().item);
        assertEquals("the others are still there", films.size(), playing().versions.size());
        app.showHome(); idle();
        Play.pick(app.tv, film, films.get(0));
        assertSame(films.get(0), Play.of(app.tv, film).now().item);
    }
    private static TvDb.Watched kept(Item show, Play p) { TvDb.Watched w = part(show, p.key, 1200); w.ver = p.ver(); return w; }
    private Play playing() throws Exception { return engine().play; }

    /** Grey shapes stand where the rows, the grid and the episodes will be, until they are there. */
    @Test public void shapesWhileLoading() throws Exception {
        service();
        app.tv.ready = false;
        app.showBrowse(Item.MOVIE);
        ShadowLooper.idleMainLooper(700, TimeUnit.MILLISECONDS);
        assertTrue(bones(app.getWindow().getDecorView()));
        picture("bones-movies");
        app.tv.ready = true;
        app.tv.changed();
        until(() -> !bones(app.getWindow().getDecorView()));
        idle();
        assertTrue(shows("Services") || shows("For you") || shows("Best rated"));
        TitleScreen t = new TitleScreen(app, app.tv.catalog.shows.get(0));
        app.go(t);
        ShadowLooper.idleMainLooper(400, TimeUnit.MILLISECONDS);
        picture("bones-show");
        until(() -> !bones(t));
        idle();
        picture("bones-show-done");
    }
    private static boolean bones(View v) {
        if (v instanceof Bones) return ((Bones) v).on();
        if (v instanceof android.view.ViewGroup) for (int i = 0; i < ((android.view.ViewGroup) v).getChildCount(); i++) if (bones(((android.view.ViewGroup) v).getChildAt(i))) return true;
        return false;
    }

    /** Shows by streaming service: a row of tiles, a page for each, and back to the same tile. */
    @Test public void showsByStreamingService() throws Exception {
        service("apps");
        app.showBrowse(Item.SERIES);
        until(() -> focus() instanceof Poster);
        for (int i = 0; i < 3 && !shows("Netflix"); i++) press(DOWN);
        press(DOWN);
        for (int i = 0; i < 2 && !"Netflix".equals(label(focus())); i++) press(UP);
        on("Netflix");
        picture("tv-services");
        press(RIGHT); on("HBO Max");
        press(RIGHT); on("Disney+");
        press(OK);
        until(() -> focus() instanceof Poster && label(focus()).startsWith("Harbour 3"));
        picture("tv-service");
        press(MENU);
        press(DOWN); on("Service");
        picture("tv-service-filter");
        press(BACK);
        press(BACK);
        try { until(() -> "Disney+".equals(label(focus()))); } catch (AssertionError e) { throw new AssertionError("back at " + label(focus()) + ", panel " + (app.panel() != null)); }
        press(LEFT, LEFT); on("Netflix");
    }

    @Test public void theFilterOfMovies() throws Exception {
        service();
        app.showBrowse(Item.MOVIE);
        until(() -> focus() instanceof Poster);
        View was = focus();
        press(UP); on("Filter");
        press(OK); on("Kind");
        press(BACK); on("Filter");
        press(DOWN); assertSame(was, focus());
        press(MENU); on("Kind");
        press(RIGHT, RIGHT, RIGHT);                                // For you, New, All, then the largest kind
        Thread.sleep(300); idle();
        assertTrue(shows("Clear") || app.panel() != null);
        picture("tv-filter");
        press(OK);
        picture("tv-filter-kind");
        press(BACK); on("Kind");
        press(DOWN, DOWN, OK, DOWN, OK);
        Thread.sleep(300); idle();
        on("Language");
        press(BACK);
        assertNull(app.panel());
        assertTrue(focus() instanceof Poster || "Filter".equals(label(focus())));
        picture("tv-filtered");
        press(BACK);
        until(() -> focus() instanceof Poster && !menuOpen());
        press(BACK); on("Movies");
        assertTrue(menuOpen());
        press(BACK);
        assertFalse(menuOpen());
        assertTrue(shows("On now"));
    }

    /** Back: page, menu, Home, menu, out. */
    @Test public void backGoesOneStepUpEachTime() {
        launch(6);
        app.showSettings("Player");
        idle();
        press(BACK);
        assertTrue(menuOpen());
        on("Settings");
        press(BACK); on("Add your TV service");
        assertFalse(menuOpen());
        press(BACK); on("Home");
        assertFalse(app.isFinishing());
        press(BACK);
        assertTrue(app.isFinishing());
    }

    /** A page opened from another one: Back in its menu only closes the menu. */
    @Test public void backInTheMenuOfAnInnerPage() {
        launch(0);
        press(OK, OK, DOWN, LEFT);
        assertTrue(menuOpen());
        press(BACK);
        assertFalse(menuOpen());
        assertTrue(shows("Server address"));
        press(BACK); on("TV service");
        press(BACK); on("Add your TV service");
    }

    @Test public void aHeldKeyStopsBeforeTheMenu() {
        launch(0);
        press(RIGHT, RIGHT, RIGHT);
        long t = android.os.SystemClock.uptimeMillis();
        for (int i = 1; i < 9; i++) {
            if (!app.dispatchKeyEvent(new KeyEvent(t, t + i, KeyEvent.ACTION_DOWN, LEFT, i))) { View n = focus().focusSearch(View.FOCUS_LEFT); if (n != null && n != focus()) n.requestFocus(View.FOCUS_LEFT); }
            idle();
        }
        on("Add your TV service");
        assertFalse(menuOpen());
        press(LEFT);
        assertTrue(menuOpen());
    }

    @Test public void addingAService() throws Exception {
        launch(0);
        press(OK);
        assertTrue(shows("Add what you watch")); on("TV service");
        press(OK);
        assertTrue(shows("Server address") && shows("Easier on your phone"));
        on("address box");
        picture("add-service");
        press(BACK); on("TV service");
        press(BACK); on("Add your TV service");
    }

    @Test public void theSmallSettings() throws Exception {
        launch(0);
        app.showSettings("Look"); idle(); ((SettingsScreen) app.screen()).focusTheme();
        View all = (View) app.screen().getParent();
        assertEquals(1f, all.getScaleX(), 0);
        choose("Screen edges"); choose("Smaller");
        assertEquals(.96f, all.getScaleX(), .001f); assertEquals(.96f, all.getScaleY(), .001f);
        choose("Ask before closing");
        assertTrue(app.tv.on("askclose", false));
        app.showSettings("Player"); idle(); ((SettingsScreen) app.screen()).focusRow(0);
        choose("Hide the controls after"); choose("10 seconds");
        assertEquals("10", app.tv.set("panelhide", ""));
        app.goHome(); idle();
        for (int i = 0; i < 4 && app.panel == null; i++) press(BACK);
        assertTrue(shows("Close LectusPlay?"));
        assertFalse(app.isFinishing());
        choose("Stay"); assertNull(app.panel);
        for (int i = 0; i < 4 && app.panel == null; i++) press(BACK);
        choose("Close");
        assertTrue(app.isFinishing());
    }

    @Test @Config(sdk = 28) public void startsWithTheTvWhenAsked() {
        launch(0);
        org.robolectric.shadows.ShadowApplication all = org.robolectric.Shadows.shadowOf(RuntimeEnvironment.getApplication());
        while (all.getNextStartedActivity() != null) { /* those of before */ }
        new Recorder.Alarm().onReceive(app, new android.content.Intent(android.content.Intent.ACTION_BOOT_COMPLETED));
        assertNull(all.getNextStartedActivity());
        app.tv.keep("startboot", true);
        new Recorder.Alarm().onReceive(app, new android.content.Intent(android.content.Intent.ACTION_MY_PACKAGE_REPLACED));
        assertNull("only when the TV was turned on", all.getNextStartedActivity());
        new Recorder.Alarm().onReceive(app, new android.content.Intent(android.content.Intent.ACTION_BOOT_COMPLETED));
        assertEquals(MainActivity.class.getName(), all.getNextStartedActivity().getComponent().getClassName());
    }

    @Test public void groupsInOnesOwnOrder() throws Exception {
        service();
        GroupBook b = new GroupBook(app.tv, false);
        java.util.List<String> l = java.util.Arrays.asList("News", "Sports", "Movies", "Kids");
        b.put(java.util.Arrays.asList("Kids", "News"));
        assertEquals(java.util.Arrays.asList("Kids", "News", "Sports", "Movies"), b.sorted(l));
        b.turn("News", false); b.rename("Kids", "For Leo");
        assertEquals(java.util.Arrays.asList("Kids", "Sports", "Movies"), b.shown(l));
        assertEquals("For Leo", b.name("Kids"));
        b.clear(); assertFalse(b.changed());
        app.showChannels(); until(() -> shows("Sports")); idle();
        View v = ((View) with(app.screen(), "Sports")); v.requestFocus(); idle(); v.performLongClick(); idle();
        choose("Name"); idle(); typed("Matches"); press(DOWN); press(OK); idle();
        assertEquals("Matches", b.name("Sports"));
        until(() -> with(app.screen(), "Matches") != null);
        v = with(app.screen(), "Matches"); v.requestFocus(); idle(); v.performLongClick(); idle();
        choose("Leave it out"); idle();
        assertNull(with(app.screen(), "Matches"));
        with(app.screen(), "Groups").performClick(); idle(); picture("tv-groups");
        choose("As it was"); idle();
        assertNotNull(with(app.screen(), "Sports"));
        with(app.screen(), "Categories").performClick(); idle(); choose("Change order and names"); idle(); press(OK); idle(); choose("Move down"); idle();
        assertTrue(new GroupBook(app.tv, true).changed());
    }

    @Test public void hiddenChannelsBehindThePin() throws Exception {
        service();
        Item t = app.tv.catalog.channels.get(0);
        until(() -> ChannelMenu.can(app.tv, t));
        app.tv.edit((e, f) -> e.hide(f.of(t), true), g -> { });
        until(() -> app.tv.catalog.line() != null && !app.tv.catalog.line().hidden.isEmpty());
        app.tv.pin("1234"); app.tv.keep("hiddenpin", true); app.tv.unlocked = false;
        app.showChannels(); until(() -> with(app.screen(), "Hidden") != null); idle();
        with(app.screen(), "Hidden").performClick(); idle();
        assertTrue(app.screen() instanceof SmallScreens.Pin);
    }

    @Test public void viewsThatAreKept() throws Exception {
        service();
        java.util.List<Item> c = app.tv.catalog.channels;
        app.showMulti(c.get(0)); idle();
        MultiScreen m = (MultiScreen) app.screen();
        press(OK); choose(c.get(1).num > 0 ? c.get(1).num + " " : c.get(1).name); idle();
        m.keep("Evening");
        assertTrue(app.tv.set("views:" + app.tv.who(), "").contains("Evening"));
        m.focusFirst(); press(LEFT); idle(); press(OK); idle();
        picture("tv-views");
        app.closePanel();
        app.pop(); idle(); app.showMulti(c.get(0)); idle(); press(OK); idle();
        choose("Evening"); idle();
        until(() -> with(app.screen(), (c.get(1).num > 0 ? c.get(1).num + " " : "") + c.get(1).name) != null || !with2("Add a channel", 3));
    }
    private boolean with2(String words, int n) { int k = 0; View v = app.screen() instanceof View ? (View) app.screen() : null; for (int i = 0; i < ((ViewGroup) v).getChildCount(); i++) if (with(((ViewGroup) v).getChildAt(i), words) != null) k++; return k >= n; }

    @Test public void recordingsInOrderAndSeveralGo() throws Exception {
        service();
        Item c = app.tv.catalog.channels.get(0);
        for (String[] x : new String[][]{{"Zebra", "100"}, {"Apple", "300"}, {"Middle", "200"}}) {
            TvDb.Show s = new TvDb.Show(); s.title = x[0]; s.start = System.currentTimeMillis() - 3600000L * Integer.parseInt(x[1]); s.stop = s.start + 1800000;
            TvDb.Todo t = Recorder.add(app, app.tv, c, s, true);
            db().execSQL("UPDATE todo SET state='done', bytes=" + x[1] + ", file='/nowhere/" + x[0] + "' WHERE id=" + t.id);
        }
        app.showRecordings(); idle();
        assertTrue(at("Zebra") < at("Middle") && at("Middle") < at("Apple"));
        with(app.screen(), "Newest first").performClick(); ((View) with(app.screen(), "Newest first")).getParent(); idle();
        if (app.panel == null) { ((View) with(app.screen(), "Newest first").getParent()).performClick(); idle(); }
        choose("By name"); idle();
        assertTrue(at("Apple") < at("Middle") && at("Middle") < at("Zebra"));
        View d = with(app.screen(), "Delete several"); if (!d.performClick()) ((View) d.getParent()).performClick(); idle();
        press(OK); press(DOWN); press(OK); idle();
        picture("tv-recordings-several");
        d = with(app.screen(), "Delete 2"); assertNotNull(d); if (!d.performClick()) ((View) d.getParent()).performClick(); idle();
        choose("Delete 2"); idle();
        assertEquals(1, app.tv.db.todos().size()); assertEquals("Zebra", app.tv.db.todos().get(0).title);
    }

    @Test public void backupByItself() throws Exception {
        service();
        AutoBackup a = new AutoBackup(app);
        app.tv.keep("auto.where", "here");
        a.run();
        assertEquals(1, a.all().size());
        String s = a.get(a.all().get(0));
        assertFalse(s.contains("auto.where")); assertTrue(s.contains("couch-browser"));
        java.util.Map<String, byte[]> dav = new java.util.TreeMap<>();
        try (java.net.ServerSocket k = new java.net.ServerSocket(0)) {
            Thread t = new Thread(() -> { while (true) try (java.net.Socket x = k.accept()) {
                java.io.DataInputStream in = new java.io.DataInputStream(new java.io.BufferedInputStream(x.getInputStream()));
                String first = in.readLine(), line, pass = ""; int n = 0;
                while ((line = in.readLine()) != null && !line.isEmpty()) { if (line.toLowerCase().startsWith("content-length:")) n = Integer.parseInt(line.substring(15).trim()); if (line.startsWith("Authorization")) pass = line; }
                byte[] b = new byte[n]; in.readFully(b);
                String[] f = first.split(" "); String name = java.net.URLDecoder.decode(f[1].substring(f[1].lastIndexOf('/') + 1), "UTF-8"), code = "404 no"; byte[] out = {};
                if (!pass.endsWith("bWU6b3Blbg==")) code = "401 no";
                else if (f[0].equals("PUT")) { dav.put(name, b); code = "201 ok"; }
                else if (f[0].equals("GET") && dav.containsKey(name)) { out = dav.get(name); code = "200 ok"; }
                else if (f[0].equals("DELETE")) { dav.remove(name); code = "204 ok"; }
                else if (f[0].equals("PROPFIND")) { StringBuilder o = new StringBuilder("<d:multistatus xmlns:d=\"DAV:\">"); for (String g : dav.keySet()) o.append("<d:response><d:href>/b/").append(g.replace(" ", "%20")).append("</d:href></d:response>"); out = o.append("</d:multistatus>").toString().getBytes(); code = "207 ok"; }
                x.getOutputStream().write(("HTTP/1.1 " + code + "\r\nConnection: close\r\nContent-Length: " + out.length + "\r\n\r\n").getBytes()); x.getOutputStream().write(out); x.getOutputStream().flush();
            } catch (java.io.IOException e) { if (k.isClosed()) return; } });
            t.setDaemon(true); t.start();
            for (int i = 1; i < 7; i++) dav.put("LectusPlay 2026-01-0" + i + " 10.00.json", new byte[]{1});
            dav.put("mine.txt", new byte[]{1});
            app.tv.keep("auto.where", "dav"); app.tv.keep("auto.url", "http://127.0.0.1:" + k.getLocalPort() + "/b"); app.tv.keep("auto.user", "me"); app.tv.keep("auto.pass", "no");
            try { a.run(); fail(); } catch (Sync.Problem e) { assertTrue(e.getMessage(), e.getMessage().contains("name and password")); }
            app.tv.keep("auto.pass", "open");
            a.run();
            assertEquals("the last five, and nothing of anybody else", 6, dav.size());
            assertTrue(dav.containsKey("mine.txt"));
            assertTrue(a.get(a.all().get(0)).contains("couch-browser"));
        }
    }

    /** The same titles as in apps/core/src/events.rs. */
    @Test public void readsMatches() {
        String[][] l = {{"Harbour City v Northgate", "Harbour City", "Northgate", "", ""}, {"Live: Premier League: Harbour City vs. Northgate \u1d38\u1da6\u1d5b\u1d49", "Harbour City", "Northgate", "Premier League", "Football"},
                {"Premier League - Harbour City v Northgate (Live)", "Harbour City", "Northgate", "Premier League", "Football"}, {"NBA Basketball: Lakeside @ Eastferry", "Lakeside", "Eastferry", "NBA Basketball", "Basketball"},
                {"Lakeside vs Eastferry, NHL", "Lakeside", "Eastferry", "NHL", "Ice hockey"}, {"Fussball: Hafenstadt - Nordtor", "Hafenstadt", "Nordtor", "Fussball", "Football"},
                {"\u00c9toile du Port v Saint-Aubin \u2013 Ligue 1", "\u00c9toile du Port", "Saint-Aubin", "Ligue 1", "Football"}, {"Formula 1: Harbour Grand Prix", "Formula 1: Harbour Grand Prix", "", "", "Racing"}, {"EVENT 04: Redmoor vs Vale 20:00", "Redmoor", "Vale", "", ""}};
        for (String[] x : l) { Games.Game g = Games.read(x[0], "", true); assertNotNull(x[0], g); assertEquals(x[0], java.util.Arrays.asList(x).subList(1, 5), java.util.Arrays.asList(g.home, g.away, g.league, g.sport)); }
        for (String t : new String[]{"Harbour City v Northgate Highlights", "Classic Match: Redmoor v Vale", "Sports Tonight", "Racing Today - The Studio", "v", "A v B", "Redmoor v Redmoor", "Football - The Weekend"}) assertNull(t, Games.read(t, "", true));
        assertNull(Games.read("Kramer vs. Kramer", "A film", false));
        assertNotNull(Games.read("Boxing: Hale vs Brook", "", false));
        assertEquals(Games.key("Harbour City FC"), Games.key("harbour city"));
    }

    @Test public void oneMatchOneCard() throws Exception {
        service();
        java.util.List<HomeRows.Entry> l = new java.util.ArrayList<>();
        for (Games.Game g : new Games.Game[]{game("", "Harbour City", "Northgate FC", "", 0, 0), game("Football", "Northgate", "Harbour City", "League", -1, 1), game("Football", "Northgate", "Harbour City", "", 23, 25), game("Football", "Northgate", "Redmoor", "", -1, 1), game("Racing", "Harbour Grand Prix", "", "", -1, 1)}) {
            if (g.league.isEmpty() && g.sport.isEmpty()) g.start = g.stop = 0;
            l.add(HomeRows.entry(g));
        }
        l = HomeScreen.once(l);
        assertEquals("[Northgate v Harbour City, Northgate v Harbour City, Northgate v Redmoor, Harbour Grand Prix]", names(l));
        assertEquals(2, l.get(0).game.on.size());
    }

    @Test public void matchesOfToday() throws Exception {
        HomeRows.Kept.quiet = 0;
        service();
        until(() -> !app.tv.games.week().isEmpty());
        Games.Game g = app.tv.games.week().get(0);
        assertEquals("Harbour City v Northgate", g.name());
        // A day lasts until five in the morning, and the test service may have none left in its last hours.
        org.junit.Assume.assumeFalse("no match before five in the morning", app.tv.games.today().isEmpty());
        until(() -> { HomeRows r = app.discover.rowsOfHome.now(); return r != null && r.rows.containsKey("Sport today"); });
        for (int i = 0; i < 20 && !label(focus()).startsWith("Harbour City v"); i++) press(DOWN);
        picture("tv-sport");
        press(OK); until(() -> app.panel != null);
        picture("tv-sport-match");
        choose("Follow Northgate"); idle();
        until(() -> app.tv.games.follows("northgate fc"));
        until(() -> app.tv.db.todos().stream().anyMatch(t -> !t.record));
        app.tv.games.tell(app);                                        // the app's own is still at it, perhaps: this waits for it
        int n = app.tv.db.todos().size();
        assertEquals("only once", 0, app.tv.games.tell(app));
        assertEquals(n, app.tv.db.todos().size());
        new Matches(app, () -> { }).week(); until(() -> app.panel != null && shows("Your teams"));
        picture("tv-sport-week");
    }

    @Test public void termsAndLicencesInSettings() throws Exception {
        service();
        app.show(new SettingsScreen(app, "About")); idle();
        press(RIGHT);
        for (int i = 0; i < 8 && !label(focus()).startsWith("Terms of use"); i++) press(DOWN);
        picture("tv-about");
        press(OK); idle();
        assertTrue(app.screen() instanceof PaperScreen && shows("What you may add"));
        picture("tv-terms");
        press(DOWN); press(DOWN); idle(); picture("tv-terms-down");
        press(BACK); idle();
        assertTrue(app.screen() instanceof SettingsScreen);
        press(DOWN); press(DOWN); press(OK); idle();
        assertTrue(shows("Icons: Lucide (ISC)")); picture("tv-licences");
    }

    /** Live TV opens with what is live, and all channels are one step away. */
    @Test public void liveEventsFirst() throws Exception {
        HomeRows.Kept.quiet = 0;
        service();
        app.showLive(); until(() -> app.screen() instanceof ChannelsScreen || app.screen() instanceof HomeScreen && ((HomeScreen) app.screen()).live());
        until(() -> !app.tv.games.week().isEmpty());
        app.showLive(); until(() -> app.screen() instanceof HomeScreen && ((HomeScreen) app.screen()).live()); idle();
        HomeScreen h = (HomeScreen) app.screen();
        // The test service has a match every few hours: what is on top depends on the clock.
        final long now = System.currentTimeMillis();
        boolean on = app.tv.games.coming().stream().anyMatch(g -> g.start > 0 && g.now(now));
        boolean later = !app.tv.games.today().isEmpty();          // else the next one comes after five in the morning, when another day begins
        if (on || later) assertEquals(h.lines().toString(), on ? "Live now" : "Later today", h.lines().get(0));
        else assertTrue(h.lines().toString(), h.lines().contains("Today") && !h.lines().contains("Live now") && !h.lines().contains("Later today"));
        idle(); picture("tv-live-events");
        if (on) assertEquals("Watch", label(focus()));
        press(DOWN); idle(); picture("tv-live-events-row");
        press(UP); idle(); if (!on) { press(UP); idle(); }      // with nothing live the page opens on the first card, below the buttons
        for (int i = 0; i < 4 && !label(focus()).startsWith("All channels"); i++) press(RIGHT);
        press(OK);
        until(() -> app.screen() instanceof ChannelsScreen); idle();
        // And back: the first thing in the list, and the Back key from there.
        assertTrue(shows("Live events")); picture("tv-channels-back");
        press(BACK); idle();
        until(() -> app.screen() instanceof HomeScreen && ((HomeScreen) app.screen()).live());
    }

    private Games.Game game(String sport, String home, String away, String league, double from, double to) {
        long now = System.currentTimeMillis();
        Games.Game g = new Games.Game();
        g.home = home; g.away = away; g.sport = sport; g.league = league; g.start = now + (long) (from * 3600000); g.stop = now + (long) (to * 3600000);
        Soon.Airing a = new Soon.Airing();
        a.channel = app.tv.catalog.channels.get(0); a.show = new TvDb.Show(); a.show.title = g.name(); a.show.start = g.start; a.show.stop = g.stop;
        g.on.add(a);
        return g;
    }
    /** Every sport has its place, each competition its row. */
    @Test public void liveEventsBySport() throws Exception {
        HomeRows.Kept.quiet = 0;
        service();
        java.util.List<HomeRows.Entry> l = new java.util.ArrayList<>();
        for (Games.Game g : new Games.Game[]{game("Football", "Redmoor", "Saint Alba", "", 1, 3), game("Football", "Vale Rovers", "Eastferry", "", 1, 3), game("Football", "Harbour City", "Northgate", "", -1, 1), game("Football", "Old Mill", "Brook", "Cup", 2, 4),
                game("Basketball", "Lakeside Kites", "Ferry Lights", "", -1, 1), game("Ice hockey", "Ice Owls", "North Bears", "", 2, 4), game("Racing", "Formula 1: Harbour Grand Prix", "", "", -1, 1)}) l.add(HomeRows.entry(g));
        app.show(new HomeScreen(app, false, l)); idle();
        HomeScreen h = (HomeScreen) app.screen();
        assertEquals("[All sports, Football, Basketball, Ice hockey, Racing]", names(h.cards("Sports")));
        idle();
        picture("tv-live-sports");
        press(DOWN); press(RIGHT); idle(); press(OK); idle();
        assertEquals("Football", HomeScreen.sport);
        idle();
        h = (HomeScreen) app.screen();
        assertEquals("[Harbour City v Northgate]", names(h.cards("Live now")));
        picture("tv-live-football");
        press(DOWN); press(DOWN); idle(); picture("tv-live-competition");
        HomeScreen.sport = "";
    }
    private static String names(java.util.List<HomeRows.Entry> l) { java.util.List<String> n = new java.util.ArrayList<>(); for (HomeRows.Entry e : l) n.add(e.name); return n.toString(); }

    @Test public void readsEventsWithOneSide() {
        for (String t : new String[]{"UFC 310: Main Card", "WWE SmackDown", "Boxing: World Title Fight", "ATP Tennis: Harbour Open", "PGA Tour Golf: The Harbour Open", "Cycling: Tour of the Vale, Stage 4"}) { Games.Game g = Games.read(t, "", true); assertNotNull(t, g); assertEquals("", g.away); }
        for (String t : new String[]{"UFC Countdown", "Boxing Classics", "Tennis", "Golf Today", "WWE Magazine"}) assertNull(t, Games.read(t, "", true));
        assertNull(Games.read("Boxing: World Title Fight", "", false));
        // Channels that are there for one event.
        Games.Game g = Games.read("ACE EV 22| NFL: Redmoor City vs Vale - Arabic Audio | Pitch One (2026-12-27 21:05:00)", "", true);
        assertEquals("Redmoor City v Vale, NFL", g.name() + ", " + g.league);
        g = Games.read("EV 034| FIA F1 World Championship 2026: Great Harbour Grand Prix De Vale - Friday practice (2026-06-05 11:10:00)", "", true);
        assertEquals("Great Harbour Grand Prix De Vale, FIA F1 World Championship 2026, Friday practice", g.name() + ", " + g.league);
        assertEquals(1798405500000L, Games.when("EV 22| Redmoor vs Vale (2026-12-27 21:05:00)"));
        g = Games.read("NHL | 03 - 7pm Redmoor @ Vale", "", true);
        assertEquals("Redmoor v Vale, NHL", g.name() + ", " + g.league);
        assertEquals("Hale v Brook", Games.read("LIVE EVENT 2 UFC 6/8PM Hale v Brook", "", true).name());
        assertEquals("LIVE EVENT 2", Games.place("LIVE EVENT 2 UFC 6/8PM Hale v Brook"));
        assertEquals("NHL", Games.place("NHL | 03 - 7pm Redmoor @ Vale of Harbour"));
        assertEquals("ACE EV 22", Games.place("ACE EV 22| NFL: Redmoor City vs Vale (2026-12-27 21:05:00)"));
        assertEquals("Harbour Sport: The Evening", Games.place("Harbour Sport: The Evening"));
    }

    /** Lists of Trakt, MDBList and Simkl are rows of Home; what was seen there comes along, and they hear what plays and how it was. */
    @Test public void yourListsFromTraktAndTheOthers() throws Exception {
        service();
        for (String p : new String[]{"trakt", "mdblist", "simkl"}) app.tv.keep("test." + p, "http://127.0.0.1:8099/" + p);
        app.tv.keep("trakt.id", "I"); app.tv.keep("trakt.token", "A"); app.tv.keep("trakt.until", "" + (System.currentTimeMillis() + 99000000L));
        app.showSettings("Connected accounts"); idle();
        ((SettingsScreen) app.screen()).focusRow(0);
        choose("MDBList"); idle(); typed("bad"); press(DOWN); press(OK); until(() -> shows("does not know this key"));
        idle();
        assertTrue(app.screen() instanceof SettingsScreen);
        ((SettingsScreen) app.screen()).focusRow(0);
        choose("MDBList"); idle(); typed("good"); press(DOWN); press(OK); until(() -> app.tv.own.in("mdblist"));
        until(() -> app.screen() instanceof SettingsScreen && shows("Simkl"));
        ((SettingsScreen) app.screen()).focusRow(0);
        choose("Simkl"); idle(); typed("SI"); press(DOWN); press(OK);
        until(() -> shows("QRST")); until(() -> app.tv.own.in("simkl"));
        idle();
        ((SettingsScreen) app.screen()).focusRow(0);
        choose("Lists on Home"); until(() -> app.panel != null && shows("Rainy days"));
        picture("tv-own-lists");
        choose("Rainy days"); idle(); choose("Old and good"); idle();
        assertEquals("[[\"trakt\",\"me\\/rainy-days\",\"Rainy days\"],[\"mdblist\",\"31\",\"Old and good\"]]", app.tv.set("ownrows:" + app.tv.who(), ""));
        choose("Old and good"); idle(); choose("Move up"); idle();
        assertEquals("Old and good", app.tv.own.onHome().get(0).name);
        app.closePanel();
        until(() -> app.tv.own.here(app.tv.own.onHome().get(1)).size() == 2);
        HomeRows.Kept.quiet = 0;
        assertEquals("Charade", app.tv.own.here(app.tv.own.onHome().get(1)).get(0).name);
        app.goHome(); idle();
        until(() -> { HomeRows r = app.discover.rowsOfHome.now(); return r != null && r.rows.containsKey("Rainy days") && r.rows.containsKey("Old and good"); });
        until(() -> app.screen() instanceof HomeScreen && ((HomeScreen) app.screen()).lines().containsAll(java.util.Arrays.asList("Rainy days", "Old and good")));
        java.util.List<String> lines = ((HomeScreen) app.screen()).lines();
        assertEquals(lines.toString(), lines.indexOf("Old and good") + 1, lines.indexOf("Rainy days"));
        picture("tv-own-rows");
        int[] n = {0};
        app.tv.outside(() -> app.tv.own.bring("trakt"), (x, why) -> n[0] = x == null ? -1 : x);
        until(() -> n[0] != 0);
        assertEquals(2, n[0]);
        Item film = null;
        for (Item t : app.tv.catalog.movies) if (t.name.equals("Metropolis")) film = app.tv.catalog.head(t);
        final Item m = film;
        TvDb.Watched w = app.tv.db.one(app.tv.who(), m.key());
        assertTrue(w.done && w.time == 1777665600000L);
        app.titleOptions(m); idle(); choose("Rate it"); idle(); choose("8 of 10"); idle();
        assertEquals(8, app.tv.own.rated(m));
        until(() -> { String s = Http.text("http://127.0.0.1:8099/test/told"); return s.contains("/trakt/sync/ratings") && s.contains("/simkl/sync/ratings") && s.contains("\"rating\": 8"); });
        app.playMovie(m);
        until(() -> { String s = Http.text("http://127.0.0.1:8099/test/told"); return s.contains("/simkl/scrobble/start") && s.contains("Metropolis"); });
    }

    private static String code(View v) {
        if (v instanceof TextView && ((TextView) v).getText().toString().contains("and type ")) return ((TextView) v).getText().toString().replaceAll("(?s).*and type (\\d{4}).*", "$1");
        if (v instanceof ViewGroup) for (int i = 0; i < ((ViewGroup) v).getChildCount(); i++) { String s = code(((ViewGroup) v).getChildAt(i)); if (s != null) return s; }
        return null;
    }

    /** The system lets go of the port when the thread that waits there wakes up, a moment after it was closed. */
    private static boolean closed() { for (int i = 0; i < 60 && serving(); i++) try { Thread.sleep(50); } catch (InterruptedException e) { break; } return !serving(); }
    private static boolean serving() { try (java.net.Socket s = new java.net.Socket("127.0.0.1", PhonePage.PORT)) { return true; } catch (java.io.IOException e) { return false; } }

    /** Another way to the pretend service, which can be cut like an address that goes down. */
    private static final class Road implements AutoCloseable {
        final java.net.ServerSocket s = new java.net.ServerSocket(0, 50, java.net.InetAddress.getByName("127.0.0.1"));
        final java.util.Set<java.net.Socket> open = java.util.concurrent.ConcurrentHashMap.newKeySet();
        final java.util.concurrent.atomic.AtomicInteger asked = new java.util.concurrent.atomic.AtomicInteger();
        Road() throws Exception { thread(() -> { while (true) { java.net.Socket a = s.accept(), b = new java.net.Socket("127.0.0.1", 8099); asked.incrementAndGet(); open.add(a); open.add(b); thread(() -> pass(a, b)); thread(() -> pass(b, a)); } }); }
        private interface Job { void run() throws Exception; }
        private static void thread(Job j) { Thread t = new Thread(() -> { try { j.run(); } catch (Exception ignored) { } }); t.setDaemon(true); t.start(); }
        private void pass(java.net.Socket a, java.net.Socket b) throws Exception { try { byte[] d = new byte[16384]; for (int n; (n = a.getInputStream().read(d)) > 0; ) { b.getOutputStream().write(d, 0, n); Thread.sleep(Math.max(1, n / 400)); } } finally { a.close(); b.close(); } }
        String at() { return "http://127.0.0.1:" + s.getLocalPort(); }
        @Override public void close() throws Exception { s.close(); for (java.net.Socket x : open) x.close(); }
    }

    private Engine engine() throws Exception { java.lang.reflect.Field f = MainActivity.class.getDeclaredField("engine"); f.setAccessible(true); return (Engine) f.get(app); }

    /** The list in Settings: how each address does, another one chosen, some taken out. */
    @Test public void addressesInSettings() throws Exception {
        service();
        Net.online = true;                                      // there is no network to watch here
        Tv tv = app.tv;
        int id = tv.services.get(0).id;
        String home = Ways.now(tv.services.get(0));
        try (Road a = new Road(); Road b = new Road(); Road c = new Road()) {
            assertEquals(3, tv.more(tv.service(id), a.at() + " " + b.at() + "\n" + c.at() + " " + home));
            for (String x : new String[]{home, c.at()}) tv.less(tv.service(id), x);
            assertEquals(a.at() + "\n" + b.at(), String.join("\n", Ways.all(tv.service(id))));
            assertEquals(a.at(), Ways.now(tv.service(id)));

            app.showSettings("TV services"); idle();
            press(RIGHT);
            for (int i = 0; i < 8 && !label(focus()).startsWith("Addresses"); i++) press(DOWN);
            on("Addresses");
            picture("tv-addresses-row");
            press(OK);
            until(() -> shows("In use, "));
            until(() -> !shows("Checking"));
            picture("tv-addresses");
            press(DOWN, OK);
            on("Use this one");
            press(OK);
            until(() -> Ways.now(tv.service(id)).equals(b.at()) && shows("Add addresses"));
            press(BACK); on("Addresses");
        }
    }

    /** While a login is tried, each address has its dot: orange, then green or red. All are asked, also after the first has answered. */
    @Test public void aDotForEachAddress() throws Exception {
        launch(0);
        Net.online = true;
        try (Road b = new Road(); java.net.ServerSocket silent = new java.net.ServerSocket(0, 50, java.net.InetAddress.getByName("127.0.0.1"))) {
            TvDb.Service s = TvTest.service("test", "x");
            String quiet = "http://127.0.0.1:" + silent.getLocalPort(), gone = "http://127.0.0.1:1";
            s.server = gone;
            s.more = quiet + " " + b.at() + " 127.0.0.1:8099";
            ConnectScreen c = new ConnectScreen(app, s);
            app.go(c);
            slow(3);
            try {
                c.login(s);
                assertTrue(shows("Addresses") && shows("127.0.0.1:8099"));
                until(() -> Ways.mark(s, b.at()).state == Ways.WORKS && Ways.mark(s, "http://127.0.0.1:8099").state == Ways.WORKS && Ways.mark(s, gone).state == Ways.FAILED);
                assertEquals(Ways.ASKED, Ways.mark(s, quiet).state);
                picture("tv-login-dots");
            } finally { slow(0); }
            until(() -> app.tv.ready && app.tv.doing == null && app.tv.status.over);
            assertEquals("one that works comes first", Ways.WORKS, Ways.mark(s, app.tv.services.get(0).server).state);
            assertEquals(4, Ways.all(app.tv.services.get(0)).size());
            until(() -> Ways.mark(s, quiet).state == Ways.FAILED);          // after 8 seconds without a word
            app.showSettings("TV services"); idle();
            press(RIGHT);
            for (int i = 0; i < 8 && !label(focus()).startsWith("Addresses"); i++) press(DOWN);
            picture("tv-addresses-dots-row");
            press(OK);
            until(() -> shows("No answer") && shows("In use, "));
            picture("tv-addresses-dots");
        }
    }

    /** Like until; when it does not happen, with what the player did. */
    private void plays(Is x) throws Exception {
        for (int i = 0; i < 400 && !x.now(); i++) { Thread.sleep(50); ShadowLooper.idleMainLooper(50, TimeUnit.MILLISECONDS); }
        try { until(x); } catch (AssertionError e) {
            StringBuilder b = new StringBuilder("position " + engine().position() + ", buffer " + (engine().buffer() == null ? "none" : engine().buffer().newest()) + ", says " + engine().note(true));
            for (org.robolectric.shadows.ShadowLog.LogItem l : org.robolectric.shadows.ShadowLog.getLogsForTag("Couch")) b.append("\n    log: ").append(l.msg).append(l.throwable == null ? "" : " " + l.throwable);
            throw new AssertionError(b.toString(), e);
        }
    }

    /** The address in use is down when a film opens, and goes down while a channel is on. */
    @Test public void aFilmAndAChannelOpenAtTheAddressThatWorks() throws Exception {
        org.robolectric.shadows.ShadowLog.setLoggable("Couch", android.util.Log.DEBUG);
        service();
        Net.online = true;                                      // there is no network to watch here
        Tv tv = app.tv;
        int id = tv.services.get(0).id;
        String home = Ways.now(tv.services.get(0));
        Road a = new Road();
        tv.more(tv.service(id), a.at());
        tv.sync.use(tv.service(id), a.at());
        a.close();
        app.watch(Play.of(tv, tv.catalog.movies.get(0)), 0);
        until(() -> shows("now uses 127.0.0.1"));
        picture("tv-address-changed");
        plays(() -> engine().position() > 500);
        assertEquals(home, Ways.now(tv.service(id)));
        app.goHome(); idle();

        // A channel that is on goes on in the same buffer, so what was seen can still be wound back to.
        try (Road b = new Road()) {
            tv.more(tv.service(id), b.at());
            tv.sync.use(tv.service(id), b.at());
            LiveBuffer[] l = {null};
            java.util.concurrent.atomic.AtomicInteger down = new java.util.concurrent.atomic.AtomicInteger();
            l[0] = new LiveBuffer(Sync.play(tv.service(id), tv.catalog.channels.get(0), null, null, false), null, 12 << 20, new LiveBuffer.Listener() {
                @Override public void other(boolean list) { }
                @Override public void up() { }
                @Override public void down(int code, int n) { if (down.incrementAndGet() == 1) { tv.sync.use(tv.service(id), home); l[0].hurry(); } }
            });
            l[0].start();
            until(() -> l[0].newest() > 1500);
            b.close();
            long had = l[0].newest();
            until(() -> l[0].newest() > had + 3500);
            assertEquals(1, down.get());
            l[0].close();
        }
        try (Road b = new Road()) {
            tv.more(tv.service(id), b.at());
            tv.sync.use(tv.service(id), b.at());
            app.watch(Play.of(tv, tv.catalog.channels.get(0)), 0);
            plays(() -> engine().buffer() != null && engine().buffer().newest() > 1500);
            tv.sync.find(tv.service(id), b.at());                  // seen to work right before it stops
            b.close();
            plays(() -> Ways.now(tv.service(id)).equals(home) && engine().buffer() != null && engine().buffer().newest() > 1500);
        }
    }

    /** After a change of VPN the service refuses everything until it forgets the old connection, which takes minutes. */
    @Test public void waitsForTheConnectionFromBeforeTheVpnChanged() throws Exception {
        org.robolectric.shadows.ShadowLog.setLoggable("Couch", android.util.Log.DEBUG);
        service("vpn");
        Net.online = true;
        Tv tv = app.tv;
        java.lang.reflect.Field left = Engine.class.getDeclaredField("left");
        left.setAccessible(true);
        java.net.HttpURLConnection old = watching(tv);
        left.set(null, Net.now() - 200000);                     // three minutes ago: it used to give up here
        app.watch(Play.of(tv, tv.catalog.movies.get(0)), 0);
        plays(() -> shows("still counts your last connection"));
        assertFalse(shows("Too many screens"));
        picture("tv-vpn-changed");
        old.disconnect();
        plays(() -> engine().position() > 500);

        // Long after it, somebody else is watching, and that is said at once.
        app.goHome(); idle();
        java.net.HttpURLConnection other = watching(tv);
        left.set(null, Net.now() - Net.KEPT - 1000);
        app.watch(Play.of(tv, tv.catalog.movies.get(0)), 0);
        until(() -> shows("Too many screens"));
        other.disconnect();
    }

    /** Somebody else watches the first channel. The place may still be taken for a moment by whoever had it. */
    private java.net.HttpURLConnection watching(Tv tv) throws Exception {
                for (int i = 0; ; i++) try {
            java.net.HttpURLConnection c = (java.net.HttpURLConnection) new java.net.URL(Sync.play(tv.services.get(0), tv.catalog.channels.get(0), null, null, false)).openConnection();
            c.getInputStream().read();
            return c;
        } catch (java.io.IOException e) { if (i == 600) throw e; Thread.sleep(50); ShadowLooper.idleMainLooper(50, TimeUnit.MILLISECONDS); }
    }

    @Test public void addressesFromThePhone() throws Exception {
        service();
        Tv tv = app.tv;
        app.showRemote(); idle();
        String pass = json(phone("", "/unlock", "{\"code\":\"" + code(app.getWindow().getDecorView()) + "\"}")).getString("pass");
        assertTrue(phone(pass, "/do", "{\"what\":\"ways\",\"more\":\"tv2.example.com:8080\\nhttp://tv3.example.com\\n\"}").contains("Added 2 addresses to My TV."));
        assertTrue(phone(pass, "/do", "{\"what\":\"ways\",\"more\":\"tv3.example.com\"}").contains("No new address"));
        assertEquals("http://127.0.0.1:8099\nhttp://tv2.example.com:8080\nhttp://tv3.example.com", String.join("\n", Ways.all(tv.services.get(0))));
        // The whole login once more, now with one more address: the same service, not a second one.
        assertTrue(phone(pass, "/do", "{\"what\":\"xtream\",\"name\":\"My TV\",\"server\":\"127.0.0.1:8099\",\"more\":\"tv4.example.com\",\"user\":\"test\",\"pass\":\"x\"}").contains("connecting"));
        until(() -> tv.doing == null && tv.status.over && Ways.all(tv.services.get(0)).size() == 4);
        assertEquals(1, tv.services.size());
        assertTrue(Ways.all(tv.services.get(0)).contains("http://tv4.example.com"));
    }

    @Test public void thePhonePageRunsOnlyWithItsCode() throws Exception {
        launch(0);
        assertTrue(closed());
        press(RIGHT, RIGHT, OK);
        assertTrue(serving() && shows("Scan with your phone"));
        String was = code(app.getWindow().getDecorView());
        picture("phone");
        press(BACK);
        assertTrue(closed());
        press(OK);
        assertTrue(serving());
        press(BACK, LEFT, LEFT, OK, OK);                    // the second OK: a TV service
        assertTrue(serving() && shows("Easier on your phone"));
        press(BACK);
        assertTrue(closed());
        app.tv.keep("omdb.key", "K1");
        assertEquals("K1", app.tv.set("omdb.key", ""));
        app.askLong("A key", "", "old", s -> { });
        idle();
        assertTrue(serving() && shows("Scan with your phone"));
        picture("phone-key");
        press(BACK);
        assertTrue(closed());
    }

    /** Asks as a phone does, from another thread, while the screen's thread goes on. */
    private String phone(String pass, String path, String body) throws Exception {
        String[] got = {null};
        Thread t = new Thread(() -> {
            try (java.net.Socket s = new java.net.Socket("127.0.0.1", PhonePage.PORT)) {
                byte[] b = body.getBytes("UTF-8");
                s.getOutputStream().write(("POST " + path + " HTTP/1.1\r\nHost: 192.168.1.9:8090\r\nUser-Agent: Mozilla (Linux; Android 16)\r\nX-Pass: " + pass + "\r\nContent-Length: " + b.length + "\r\n\r\n").getBytes("UTF-8"));
                s.getOutputStream().write(b);
                java.io.ByteArrayOutputStream o = new java.io.ByteArrayOutputStream();
                for (int c; (c = s.getInputStream().read()) >= 0; ) o.write(c);
                got[0] = new String(o.toByteArray(), "UTF-8");
            } catch (Exception e) { got[0] = "failed " + e; }
        });
        t.start();
        until(() -> !t.isAlive());
        idle();
        return got[0];
    }
    private static org.json.JSONObject json(String answer) throws Exception { assertTrue(answer, answer.startsWith("HTTP/1.1 200")); return new org.json.JSONObject(answer.substring(answer.indexOf("\r\n\r\n") + 4)); }
    private void tap(String pass, String... keys) throws Exception { for (String k : keys) assertTrue(phone(pass, "/do", "{\"what\":\"key\",\"key\":\"" + k + "\"}").startsWith("HTTP/1.1 200")); }

    @Test public void thePhoneIsAFullRemote() throws Exception {
        service();
        app.showRemote(); idle();
        assertTrue(shows("Scan with your phone"));
        menuAndBack("Phone remote");
        String pass = json(phone("", "/unlock", "{\"code\":\"" + code(app.getWindow().getDecorView()) + "\"}")).getString("pass");
        assertTrue(shows("Android phone") && shows("Forget these phones"));
        picture("tv-phone-remote");
        phone(pass, "/do", "{\"what\":\"go\",\"to\":\"movies\"}");
        until(() -> focus() instanceof Poster);
        assertTrue("goes on without the code on the screen", serving());
        assertEquals("Browsing", json(phone(pass, "/state", "{}")).getString("page"));
        View first = focus();
        tap(pass, "right"); assertNotSame(first, focus());
        tap(pass, "left"); assertSame(first, focus());
        tap(pass, "left"); on("Movies"); assertTrue(menuOpen());
        tap(pass, "right"); assertSame(first, focus());

        org.json.JSONObject found = json(phone(pass, "/find", "{\"q\":\"keeper\"}")).getJSONArray("groups").getJSONObject(0);
        assertEquals("Shows", found.getString("name"));
        org.json.JSONObject show = found.getJSONArray("items").getJSONObject(0);
        assertTrue(show.getString("title").contains("Keeper"));
        assertFalse("no addresses for the phone", show.toString().contains("http"));
        assertEquals("Play", json(phone(pass, "/about", "{\"key\":\"" + show.getString("key") + "\"}")).getString("play"));
        phone(pass, "/do", "{\"what\":\"open\",\"key\":\"" + show.getString("key") + "\"}");
        until(() -> shows("Season 1"));
        phone(pass, "/do", "{\"what\":\"save\",\"key\":\"" + show.getString("key") + "\"}");
        assertEquals(1, json(phone(pass, "/home", "{}")).getJSONArray("mine").length());

        phone(pass, "/do", "{\"what\":\"play\",\"key\":\"" + app.tv.catalog.movies.get(0).key() + "\"}");
        org.json.JSONObject now = json(phone(pass, "/state", "{}")).getJSONObject("now");
        assertEquals(app.tv.catalog.movies.get(0).name, now.getString("title"));
        assertTrue(now.getBoolean("alike") && !now.getBoolean("live"));
        phone(pass, "/do", "{\"what\":\"alike\"}");
        assertTrue(shows("More like this"));
        phone(pass, "/do", "{\"what\":\"sleep\",\"minutes\":\"30\"}");
        assertEquals(30, json(phone(pass, "/state", "{}")).getInt("sleep"));
        PlayerScreen.sleepAt = 0;

        phone(pass, "/do", "{\"what\":\"go\",\"to\":\"home\"}");
        for (int i = 0; i < 2 && !menuOpen(); i++) tap(pass, "back");      // first to the top of Home
        assertTrue(menuOpen());
        tap(pass, "back"); assertFalse("the phone cannot close the app", app.isFinishing());

        app.showSearch(); idle();
        org.json.JSONObject field = json(phone(pass, "/state", "{}")).getJSONObject("field");
        phone(pass, "/do", "{\"what\":\"text\",\"text\":\"lamp\",\"id\":\"" + field.getString("id") + "\"}");
        assertEquals("lamp", json(phone(pass, "/state", "{}")).getJSONObject("field").getString("text"));
        app.phones().forget();
        assertTrue(phone(pass, "/state", "{}").startsWith("HTTP/1.1 403"));
    }

    /** Never an empty page: the rows of Home until somebody types, and again when the word is taken away. */
    @Test public void searchingBeginsWithTheRowsOfHome() throws Exception {
        launch(3);
        service();
        app.showSearch(); idle();
        Is rows = () -> shows("New films") || shows("Films for you") || shows("Top 10 this week");
        until(rows); picture("search-before");
        SearchScreen s = (SearchScreen) app.screen();
        s.set("night"); until(() -> !rows.now()); picture("search-typed");
        s.set(""); until(rows);
        for (int i = 0; i < 8; i++) press(RIGHT);                  // past the keys: a title, which opens
        for (int i = 0; i < 6 && !(focus() instanceof Poster); i++) press(DOWN);
        assertTrue(label(focus()), focus() instanceof Poster); picture("search-before-title");
        press(OK); assertTrue(app.screen() instanceof TitleScreen);
        app.showSearch("Shows"); idle(); assertFalse(shows("New films")); assertFalse(shows("Films for you"));
        app.showSearch("History"); idle(); assertFalse(rows.now());
    }

    @Test public void searchingFromThePhone() throws Exception {
        launch(3);
        app.showSearch();
        idle();
        assertTrue(closed());
        on("a");
        press(UP); on("Type on your phone");
        press(RIGHT); on("Keyboard and voice");
        press(DOWN, UP, LEFT); on("Type on your phone");
        press(OK); on("Use the keyboard here");
        assertTrue(serving());
        picture("search-phone");
        press(BACK); on("a");
        assertTrue(shows("Voice"));
        assertTrue(serving());                                     // the phone goes on working beside the keyboard here
        app.showHome();
        idle();
        assertTrue(closed());
    }

    @Test public void websitesSection() throws Exception {
        websites(9);
        on("YouTube");
        picture("websites");
        press(RIGHT, RIGHT, RIGHT, RIGHT); on("Add a site");
        press(RIGHT); on("Add a site");
        press(DOWN); on("The General");
        picture("websites-continue");
        press(RIGHT); on("A page with an extremely long title that keeps going well past the edge of the screen");
        for (int i = 0; i < 12; i++) press(RIGHT);
        picture("websites-end");
        press(BACK); on("Add a site");
        press(BACK); on("Websites");
        press(BACK); on("Add your TV service");
    }

    @Test public void siteOptions() throws Exception {
        websites(2);
        press(RIGHT, MENU); on("Open");
        picture("options");
        press(UP, LEFT, RIGHT); on("Open");
        press(BACK); on("Tubi");
        press(MENU, DOWN); on("Remove from My sites");
        press(OK);
        for (Store.Page p : app.store.sites) assertNotEquals("Tubi", p.title);
        assertTrue("still among the sites", shows("My sites"));
    }

    @Test public void addingASite() throws Exception {
        websites(0);
        press(RIGHT, RIGHT, RIGHT, RIGHT, OK);
        assertTrue(shows("Voice"));
        picture("search");
        app.enter("example.com", true);
        idle();
        assertEquals("https://example.com", app.store.sites.get(app.store.sites.size() - 1).url);
    }

    @Test public void historyKeepsEachSiteApart() throws Exception {
        launch(12);
        press(LEFT, DOWN, OK);
        assertTrue(shows("History") && shows("archive.org") && shows("tubitv.com"));
        picture("history");
        for (int i = 0; i < 9; i++) press(DOWN);
        press(BACK); on("History");
        press(UP); on("Home");
        press(OK);
        on("Add your TV service");
    }

    @Test public void pageMenu() throws Exception {
        websites(0);
        press(OK);
        picture("page-hint");
        press(MENU); on("Websites");
        picture("page-menu");
        for (int i = 0; i < 9; i++) press(DOWN);
        on("Allow pop-ups");
        press(OK, MENU);
        assertTrue(app.store.flag("popups") && shows("On"));
        press(BACK);
        press(MENU, OK); on("YouTube");
    }

    @Test public void seekTimeline() throws Exception {
        websites(0);
        press(OK);
        app.fromPage("seek:3730:5753");
        assertTrue(shows("1:02:10") && shows("1:35:53"));
        picture("seek");
        app.fromPage("seek:59:600");
        assertTrue(shows("0:59") && shows("10:00"));
        for (String bad : new String[]{"seek:1", "seek:-1:5", "seek:a:b", "seek:99999999:1", "seek:1:2:3", "fwd"}) app.fromPage(bad);
        assertTrue(shows("0:59"));
        app.fromPage("seek:5:0");
    }

    @Test public void backFromSearchReturnsToThePage() {
        websites(0);
        press(OK, MENU, DOWN);
        for (int i = 0; i < 8 && !label(focus()).startsWith("Search"); i++) press(DOWN);
        press(OK);
        assertTrue(shows("Address or words"));
        press(BACK);
        assertFalse(shows("Address or words"));
    }

    @Test public void settingsHaveEveryPart() throws Exception {
        launch(0);
        for (String p : new String[]{"TV services", "Your devices", "Player", "Subtitles", "Channels and guide", "Remote", "People and PIN", "Connected accounts", "Backup", "About"}) {
            app.showSettings(p);
            idle();
            assertTrue(p, shows(p));
            press(DOWN, RIGHT, DOWN, DOWN, LEFT, UP);
            picture("settings-" + p.replace(' ', '-').toLowerCase(java.util.Locale.ROOT));
        }
    }

    // ---------------------------------------------------------------- pictures for the manual

    /** Only when asked, by docs/pictures/make.py: PICTURES is the folder with the artwork. */
    /** Names that do not fit end in three dots, as on a TV; the simulator's own version counts letters instead of their width. */
    @org.robolectric.annotation.Implements(android.text.TextUtils.class)
    public static class Fits {
        @org.robolectric.annotation.Implementation
        protected static CharSequence ellipsize(CharSequence s, android.text.TextPaint p, float room, android.text.TextUtils.TruncateAt where) {
            if (p.measureText(s, 0, s.length()) <= room) return s;
            int n = s.length();
            while (n > 0 && p.measureText(s.subSequence(0, n) + "\u2026") > room) n--;
            return n == 0 ? "" : s.subSequence(0, n) + "\u2026";
        }
    }
    @org.robolectric.annotation.Config(shadows = Fits.class)
    @Test public void picturesForTheManual() throws Exception {
        final String art = System.getenv("PICTURES");
        org.junit.Assume.assumeTrue(art != null);
        android.os.SystemClock.setCurrentTimeMillis(System.currentTimeMillis());   // the clock on the page and the guide agree
        launch(0);
        press(OK);
        rest(); picture("m-add-service");
        end();
        start();
        service();
        app.tv.keep("netline", false);
        final int who = app.tv.who();
        Item keeper = null, night = null, moon = null, general = null;
        for (Item t : app.tv.catalog.shows) if (t.name.startsWith("The Keeper")) keeper = t;
        for (Item t : app.tv.catalog.movies) { if (t.name.equals("Metropolis")) night = t; if (t.name.equals("The General")) general = t; if (t.name.equals("His Girl Friday")) moon = t; }
        java.util.List<Play.Episode> all = Play.episodes(app.tv, keeper);
        TvDb.Watched a = part(moon, moon.key(), 2100), b = part(night, night.key(), 3300), c = part(keeper, all.get(2).key(keeper), 2600);
        a.icon = app.tv.db.more(moon.id)[0]; b.icon = app.tv.db.more(night.id)[0]; c.icon = app.tv.db.more(keeper.id)[0]; c.sub = "Season 1, episode 3, A Light Offshore";
        c.time += 9000;
        for (TvDb.Watched w : new TvDb.Watched[]{a, b, c}) app.tv.db.watch(who, w);
        HomeScreen.lastFocused = null;                              // from the top
        app.showHome(); rest(); picture("m-home");

        app.showChannels(); rest();
        for (int i = 0; i < 30 && !((GuideView) focus()).channel().name.equals("Pitch One"); i++) press(DOWN);
        assertEquals("Pitch One", ((GuideView) focus()).channel().name);
        press(OK); picture("m-live"); rest();         // the programmes are read when the guide is drawn
        still(art + "/still-live.jpg"); rest(); picture("m-live");
        press(RIGHT); rest(); picture("m-live-programmes");
        press(LEFT, LEFT); rest(); picture("m-live-groups");
        press(RIGHT); rest(); press(OK); picture("m-live-full"); rest();
        app.showBrowse(Item.MOVIE); rest(); press(RIGHT); rest(); picture("m-movies");
        app.openTitle(general); rest(); picture("m-title");
        app.openTitle(keeper); rest(); press(DOWN, DOWN); rest(); picture("m-show");

        app.watch(Play.of(app.tv, night), 2280000); rest(); press(KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE);
        still(art + "/still-film.jpg"); rest(); press(BACK, DOWN, UP); picture("m-player");
        app.watch(Play.episode(app.tv, keeper, all, 2), 1140000); rest();
        still(art + "/still-show.jpg"); press(DOWN); if (!shows("Season 1")) press(DOWN); rest(); picture("m-episodes");
        app.goHome(); idle();
        app.showPhone(null); rest(); picture("m-phone-remote");
    }
    /** For Google Play: docs/store/make.py runs it. Every title, team and picture is made up. */
    @org.robolectric.annotation.Config(shadows = Fits.class)
    @Test public void picturesForTheStores() throws Exception {
        final String art = System.getenv("STUDIO");
        org.junit.Assume.assumeTrue(art != null);
        android.os.SystemClock.setCurrentTimeMillis(System.currentTimeMillis());
        HomeRows.Kept.quiet = 0;
        service();
        app.tv.keep("netline", false);
        Item far = null, night = null, train = null, keeper = app.tv.catalog.shows.get(0);
        for (Item t : app.tv.catalog.shows) if (t.name.startsWith("The Keeper")) keeper = t;
        for (Item t : app.tv.catalog.movies) { if (t.name.equals("The Far Tide")) far = t; if (t.name.equals("Night Harbour")) night = t; if (t.name.equals("Last Train to Vale")) train = t; }
        int at = 0;
        for (Item t : app.tv.catalog.movies) if (++at % 3 == 1 && t != night && t != train && t.name.length() > 3 && !t.adult) app.tv.db.watch(app.tv.who(), part(t, t.key(), 900 + at * 97 % 3600));
        for (TvDb.Watched w : new TvDb.Watched[]{part(night, night.key(), 3300), part(train, train.key(), 2100)}) app.tv.db.watch(app.tv.who(), w);
        for (Item t : app.tv.catalog.channels) if (!t.adult) app.save(t, TvDb.FAV);
        HomeScreen.lastFocused = null;
        app.showHome(); rest(); press(UP); rest(); picture("s-1-home");
        java.util.List<HomeRows.Entry> l = new java.util.ArrayList<>();
        for (Games.Game g : new Games.Game[]{game("Football", "Harbour City", "Northgate", "", -1, 1), game("Basketball", "Lakeside Kites", "Ferry Lights", "", -1, 1), game("Football", "Westmere", "Arden", "", -.5, 1.5), game("Tennis", "Marsh", "Lindqvist", "", -1.2, 1), game("Boxing", "Hale", "Brook", "", -.2, 2), game("Basketball", "Kell Comets", "Hollin Hill", "", -.7, 1.2), game("Racing", "Harbour Grand Prix", "", "", -.4, 1.5),
            game("Football", "Redmoor", "Saint Alba", "", 1, 3), game("Football", "Vale Rovers", "Eastferry", "", 1, 3), game("Football", "Calder", "Oakline", "", 2, 4), game("Basketball", "Lakeside", "Eastferry", "", 2, 4), game("Tennis", "Reef", "Calder", "", 2, 4), game("Racing", "Night of the Coast Run", "", "", 3, 5), game("Football", "Kell Harbour", "Westmere", "", 3, 5), game("Basketball", "Saint Alba", "Ferry Lights", "", 3, 5)}) l.add(HomeRows.entry(g));
        app.show(new HomeScreen(app, false, l)); rest(); picture("s-2-live");
        app.showBrowse(Item.MOVIE); rest(); press(RIGHT); rest(); picture("s-3-movies");
        app.openTitle(far); rest(); picture("s-4-film");
        app.openTitle(keeper); rest(); picture("s-5-show");
    }
    /** Pictures come from the network and fade in. */
    private void rest() throws Exception { for (int i = 0; i < 12; i++) { Thread.sleep(120); idle(); } }
    /** The simulator has no video: a still stands where it would be. */
    private void still(String file) throws Exception {
        Bitmap b = android.graphics.BitmapFactory.decodeFile(file);
        assertNotNull(file, b);
        android.graphics.drawable.BitmapDrawable d = new android.graphics.drawable.BitmapDrawable(app.getResources(), b);
        d.setGravity(android.view.Gravity.FILL);
        engine().stage.setForeground(d);
        engine().onRenderedFirstFrame();
    }
}
