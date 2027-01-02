package dev.couch.browser;

import static org.junit.Assert.*;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.os.Looper;
import android.view.KeyEvent;
import android.view.View;
import android.view.ViewGroup;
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
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.List;
import java.util.Set;
import java.util.concurrent.TimeUnit;

/** Home: its rows, the new titles that change by themselves, the colours of channels and their languages. */
@RunWith(RobolectricTestRunner.class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = 30, qualifiers = "w960dp-h540dp-land-xhdpi")
public class HomeRowsTest {
    private static final int UP = KeyEvent.KEYCODE_DPAD_UP, DOWN = KeyEvent.KEYCODE_DPAD_DOWN, LEFT = KeyEvent.KEYCODE_DPAD_LEFT, RIGHT = KeyEvent.KEYCODE_DPAD_RIGHT, OK = KeyEvent.KEYCODE_DPAD_CENTER, BACK = KeyEvent.KEYCODE_BACK;
    private ActivityController<MainActivity> tv;
    private MainActivity app;

    @Before public void start() {
        Updates.at = "http://127.0.0.1:8099/none/latest";              // never the real releases
        InstrumentationRegistry.getInstrumentation().setInTouchMode(false);
        Tv.reset();
        HomeScreen.lastFocused = HomeScreen.lastSite = null;
        HomeScreen.moved = false;
        HomeRows.Kept.quiet = 0;
        Context c = RuntimeEnvironment.getApplication();
        for (String s : new String[]{"couch", "tv", "phones", "logos"}) c.getSharedPreferences(s, Context.MODE_PRIVATE).edit().clear().commit();
        c.getSharedPreferences("tv", Context.MODE_PRIVATE).edit().putString("intro", "false").putString("start", Start.DONE).putString("metwho", "true").putString("preview", "false").commit();
    }
    @org.junit.After public void end() {
        if (tv != null) try { tv.pause().stop().destroy(); } catch (RuntimeException already) { }
        ShadowLooper.idleMainLooper(1000, TimeUnit.MILLISECONDS);
        tv = null;
        Tv.reset();
    }

    private interface Is { boolean now() throws Exception; }
    private void idle(int ms) { ShadowLooper.idleMainLooper(ms, TimeUnit.MILLISECONDS); }
    private void until(String what, Is x) throws Exception { boolean is = false; for (int i = 0; i < 300 && !(is = x.now()); i++) { Thread.sleep(40); idle(40); } assertTrue(what, is || x.now()); }
    private View focus() { return app.getWindow().getDecorView().findFocus(); }
    private HomeScreen home() { return (HomeScreen) app.screen(); }
    private void press(int... keys) {
        for (int k : keys) {
            long t = android.os.SystemClock.uptimeMillis();
            boolean used = app.dispatchKeyEvent(new KeyEvent(t, t, KeyEvent.ACTION_DOWN, k, 0));
            View f = focus();
            int d = k == UP ? View.FOCUS_UP : k == DOWN ? View.FOCUS_DOWN : k == LEFT ? View.FOCUS_LEFT : k == RIGHT ? View.FOCUS_RIGHT : 0;
            if (!used && d != 0 && f != null) { View n = f.focusSearch(d); if (n != null && n != f) n.requestFocus(d); }
            app.dispatchKeyEvent(new KeyEvent(t, t + 20, KeyEvent.ACTION_UP, k, 0));
            idle(400);
        }
    }
    private boolean shows(View v, String words) {
        if (v.getVisibility() != View.VISIBLE) return false;
        if (v instanceof TextView && ((TextView) v).getText().toString().contains(words)) return true;
        if (v instanceof ViewGroup) for (int i = 0; i < ((ViewGroup) v).getChildCount(); i++) if (shows(((ViewGroup) v).getChildAt(i), words)) return true;
        return false;
    }
    private boolean shows(String words) { return shows(app.getWindow().getDecorView(), words); }
    private void picture(String name) throws Exception {
        for (int i = 0; i < 12; i++) { Thread.sleep(50); idle(60); }
        Bitmap b = Bitmap.createBitmap(1920, 1080, Bitmap.Config.ARGB_8888);
        app.getWindow().getDecorView().draw(new Canvas(b));
        File dir = new File("build/sim");
        dir.mkdirs();
        try (FileOutputStream o = new FileOutputStream(new File(dir, name + ".png"))) { b.compress(Bitmap.CompressFormat.PNG, 100, o); }
    }

    /** The pretend service, with or without the pretend TMDB. */
    /** TMDB answers 403 to everything. */
    private boolean refused;
    private void open(boolean world) throws Exception { open(world, "test"); }
    private void open(boolean world, String who) throws Exception {
        Tv t = Tv.get(RuntimeEnvironment.getApplication());
        t.keep("discover", world ? "true" : "false");
        for (String n : new String[]{"wiki", "tvmaze", "meta", "omdb"}) t.keep("test." + n, "http://127.0.0.1:1");
        for (String n : new String[]{"tmdb", "trakt", "wikidata", "tmdbimg"}) t.keep("test." + n, "http://127.0.0.1:8099/" + n);
        if (refused) t.keep("test.tmdb", "http://127.0.0.1:8099/os/api/v1/subtitles?x=");
        if (world) t.keep("tmdb.key", "K");
        tv = Robolectric.buildActivity(MainActivity.class).setup();
        app = tv.get();
        app.tv.add(TvTest.service(who, "x"), (x, why) -> { });
        until("the lists", () -> app.tv.ready && app.tv.doing == null && !app.tv.catalog.movies.isEmpty() && app.tv.status.over);
        app.goHome();
        until("the rows", () -> app.screen() instanceof HomeScreen && home().count(HomeRows.FILMS) > 0);
        until("the highlight, which comes a frame after them", () -> focus() != null || app.getWindow().getDecorView().isInTouchMode());
    }
    private void saw(Item t, boolean done) {
        TvDb.Watched w = new TvDb.Watched();
        w.key = t.key(); w.parent = ""; w.title = t.name; w.sub = ""; w.icon = app.tv.db.more(t.id)[0]; w.kind = t.kind; w.time = System.currentTimeMillis() + ++nth; w.done = done;
        if (t.kind != Item.LIVE) { w.pos = 2000; w.len = 5000; }
        app.tv.db.watch(app.tv.who(), w);
    }
    private int nth;
    private Item film(String name) { for (Item t : app.tv.catalog.movies) if (t.name.equals(name)) return t; throw new AssertionError(name); }

    private void inOrder() {
        List<String> l = home().names(), want = new ArrayList<>(l);
        Collections.sort(want, (a, b) -> HomeRows.ORDER.indexOf(a) - HomeRows.ORDER.indexOf(b));
        assertEquals(want, l);
        for (String s : l) { assertTrue(s, HomeRows.ORDER.contains(s)); assertTrue(s, home().count(s) > 0); }
    }

    // ---------------------------------------------------------------- without the internet

    @Test public void rowsOfOneService() throws Exception {
        open(false);
        assertFalse(home().names().contains(HomeRows.CONTINUE)); assertFalse(home().names().contains(HomeRows.TOP)); assertFalse(home().names().contains(HomeRows.CINEMAS));
        assertEquals("no new titles without suggestions", 0, home().slides());
        assertNotNull(focus());
        saw(film("Metropolis"), false); saw(film("The General"), true); saw(app.tv.catalog.channels.get(3), false);
        // A channel with a place in it, and an earlier programme of one: both belong to the channels, never to Continue.
        for (int i = 4; i < 6; i++) {
            TvDb.Watched w = new TvDb.Watched();
            w.key = app.tv.catalog.channels.get(i).key() + (i == 5 ? "@1700000000" : ""); w.parent = ""; w.title = "Rowing"; w.sub = ""; w.icon = ""; w.kind = Item.LIVE; w.pos = 600; w.len = 3600; w.time = System.currentTimeMillis() + ++nth;
            app.tv.db.watch(app.tv.who(), w);
        }
        HomeScreen.lastFocused = null;
        app.showHome(); idle(600);
        inOrder();
        assertEquals(Arrays.asList(HomeRows.CONTINUE, HomeRows.CHANNELS), home().names().subList(0, 2));
        assertEquals("films and episodes only", 1, home().count(HomeRows.CONTINUE));
        assertEquals(3, home().count(HomeRows.CHANNELS));
        for (HomeRows.Entry e : home().cards(HomeRows.CHANNELS)) assertTrue(e.name, e.channel);
        assertEquals("The General", home().cards(HomeRows.SEEN_FILMS).get(0).name);
        assertEquals("Continue|" + film("Metropolis").key(), focus().getTag());
        // Down through all rows and up again: the highlight is always on a card, and in that row.
        for (String s : home().names()) { assertTrue(s + " " + focus().getTag(), focus().getTag().toString().startsWith(s + "|")); press(DOWN); }
        for (int i = 0; i < 30 && !focus().getTag().toString().startsWith("Continue|"); i++) { press(UP); assertNotNull(focus()); }
        assertEquals("Continue|" + film("Metropolis").key(), focus().getTag());
        // What was watched changes the suggestions for the next visit only.
        until("made again", () -> { app.showHome(); idle(200); return shows(home(), "Because you watched") || home().rowNote(HomeRows.FILMS) != null; });
        assertTrue(home().rowNote(HomeRows.FILMS).startsWith("Because you watched "));
        picture("home-plain");
    }

    @Test public void languagesOnHomeAndInLiveTv() throws Exception {
        open(false);
        List<String> l = new ArrayList<>();
        for (Groups.Sub s : Regions.of(app.tv)) l.add(s.name);
        assertEquals(new java.util.HashSet<>(Arrays.asList("English", "French", "Arabic")), new java.util.HashSet<>(l));
        while (!focus().getTag().toString().startsWith("On now|")) press(home().names().indexOf(HomeRows.NOW) > home().names().indexOf(focus().getTag().toString().split("\\|")[0]) ? DOWN : UP);
        int all = home().count(HomeRows.NOW);
        press(UP); assertEquals("chip:", focus().getTag());
        while (!focus().getTag().equals("chip:French")) press(RIGHT);
        until("only French", () -> home().count(HomeRows.NOW) == 3);
        assertTrue(all > 3);
        assertEquals("chip:French", focus().getTag());
        picture("home-french");
        press(DOWN); assertTrue(focus().getTag().toString().startsWith("On now|"));
        assertEquals("French", Regions.chosen(app.tv, "home")); assertEquals("", Regions.chosen(app.tv, "live"));
        app.showHome(); idle(600);
        assertEquals("kept", 3, home().count(HomeRows.NOW));
        app.showChannels();
        until("the guide", () -> focus() instanceof GuideView);
        final int channels = ((GuideView) focus()).size();
        press(LEFT);
        View group = app.screen().findViewWithTag("Languages");
        assertNotNull(group);
        group.requestFocus(); idle(400); press(OK);
        View french = app.screen().findViewWithTag("Languages/French");
        assertNotNull("a line for each language", french);
        french.requestFocus(); idle(400); picture("live-languages"); press(OK);
        assertTrue(focus() instanceof GuideView); assertEquals(3, ((GuideView) focus()).size());
        // The same for every group, from the icon at the top right.
        press(LEFT); app.screen().findViewWithTag("All channels").requestFocus(); idle(400); press(OK);
        assertEquals(channels, ((GuideView) focus()).size());
        Regions.choose(app.tv, "live", "Arabic");
        app.showChannels(); until("the guide", () -> focus() instanceof GuideView);
        assertEquals(1, ((GuideView) focus()).size());
        assertEquals("the choice of Home is another one", "French", Regions.chosen(app.tv, "home"));
    }

    // ---------------------------------------------------------------- with suggestions

    /** Woken without a key nothing has the highlight: the new titles are there all the same at the top. */
    @Test public void newTitlesWithoutAHighlight() throws Exception {
        InstrumentationRegistry.getInstrumentation().setInTouchMode(true);
        try {
            open(true);
            until("the suggestions", () -> app.discover.soon.turn > 0);
            film("Metropolis").year = (short) java.util.Calendar.getInstance().get(java.util.Calendar.YEAR);
            app.discover.soon.turn++;
            app.showHome();
            until("new titles", () -> app.screen() instanceof HomeScreen && home().slides() > 0); idle(2000);
            assertNull(focus());
            // They take turns by themselves: on a slow computer another one may be large at this moment.
            // Titles with a large picture go first, and its own may only have come now: then the page is made again.
            until("the new title is large", () -> { if ("Metropolis".equals(large(home()))) return true; app.discover.soon.turn++; app.showHome(); idle(1500); return false; }); assertTrue(shows("Out now")); picture("home-touched");
        } finally { InstrumentationRegistry.getInstrumentation().setInTouchMode(false); }
    }

    @Test public void newTitlesAndRowsFromTheWorld() throws Exception {
        open(true);
        until("the suggestions", () -> app.discover.soon.turn > 0);
        // Pretend that something is new: a film of this year, and episodes that came yesterday.
        Item film = film("Metropolis");
        film.year = (short) java.util.Calendar.getInstance().get(java.util.Calendar.YEAR);
        java.util.Map<String, News.New> pretended = new java.util.HashMap<>();
        for (Item t : app.tv.catalog.shows) {
            News.New n = new News.New();
            n.season = 2; n.to = 2; n.first = n.last = t.name.equals("Le Port") ? 1 : 4; n.added = System.currentTimeMillis() - 86400000L;
            pretended.put(News.key(t), n);
        }
        // On a slow computer the app is still asking about the shows, and its answer would take the place of this one.
        until("everything", () -> {
            boolean mine = true;
            for (String k : pretended.keySet()) mine &= app.tv.news.known.get(k) == pretended.get(k);
            if (!mine) { app.tv.news.known.putAll(pretended); app.discover.soon.turn++; app.showHome(); }
            return mine && app.screen() instanceof HomeScreen && home().count(HomeRows.CINEMAS) == 3 && home().slides() == 4;
        });
        List<String> why = new ArrayList<>();
        for (HomeRows.Entry e : home().hero()) why.add(e.name + ": " + e.badge);
        assertTrue(why.toString(), why.contains("Metropolis: Out now") && why.contains("Le Port: New season") && why.contains("The Keeper's Log: New episode"));
        assertEquals("a film comes first", "Metropolis: Out now", why.get(0));
        inOrder();
        assertEquals("f", focus().getTag());
        assertTrue("only what the service has, ten at most", home().count(HomeRows.TOP) >= 5 && home().count(HomeRows.TOP) <= 10);
        // It goes on by itself and the highlight stays on Play.
        View play = focus();
        picture("home-new");
        idle(120000);                                             // three rounds, then it rests until somebody presses a key
        String was = large(home());
        List<String> went = new ArrayList<>();
        named(home(), was).addTextChangedListener(new android.text.TextWatcher() {
            @Override public void beforeTextChanged(CharSequence s, int a, int b, int c) { }
            @Override public void onTextChanged(CharSequence s, int a, int b, int c) { }
            @Override public void afterTextChanged(android.text.Editable s) { went.add(s.toString()); }
        });
        idle(20000); assertTrue(went.isEmpty());
        press(UP); idle(120000);                                  // time runs quickly here: all rounds at once
        assertEquals(3 * home().slides(), went.size()); assertEquals(home().slides(), new java.util.HashSet<>(went).size());
        assertSame(play, focus());
        // While a panel is open it rests.
        press(RIGHT, RIGHT, RIGHT); assertEquals("f:more", focus().getTag());
        press(OK); assertNotNull(app.panel());
        String now = large(home());
        idle(20000); assertEquals(now, large(home()));
        press(BACK); assertEquals("f:more", focus().getTag());
        press(RIGHT); assertNotEquals("past the last button is the next one", now, large(home()));
        // Not out yet: no way to play it, and a bell that is kept.
        while (!focus().getTag().toString().startsWith(HomeRows.CINEMAS)) press(DOWN);
        List<HomeRows.Entry> soon = home().cards(HomeRows.CINEMAS);
        assertEquals(Arrays.asList("The Long Tide", "Downriver", "Lamp and Storm"), Arrays.asList(soon.get(0).name, soon.get(1).name, soon.get(2).name));
        picture("home-soon");
        press(OK); assertTrue(shows("Your service does not have it yet")); assertTrue(shows("Trailer")); assertFalse(shows(app.panel(), "Play"));
        press(DOWN, OK); idle(300);
        assertTrue(app.discover.soon.bell(soon.get(0).film)); assertFalse(app.discover.soon.bell(soon.get(1).film));
        if (app.panel() != null) press(BACK);
        for (String s : home().names()) if (s.equals(HomeRows.NOW)) { while (!focus().getTag().toString().startsWith(HomeRows.NOW)) press(DOWN); picture("home-now"); }
        while (!focus().getTag().toString().startsWith(home().names().get(home().names().size() - 1))) press(DOWN);
        picture("home-last");
    }
    private static String large(HomeScreen h) { return h.large(); }
    private static TextView named(View v, String words) {
        if (v instanceof TextView) return ((TextView) v).getText().toString().equals(words) ? (TextView) v : null;
        if (v instanceof ViewGroup) for (int i = 0; i < ((ViewGroup) v).getChildCount(); i++) { TextView t = named(((ViewGroup) v).getChildAt(i), words); if (t != null) return t; }
        return null;
    }

    /** The bell: a film that the service got since then comes first and is said once. */
    @Test public void aFilmWithABellArrives() throws Exception {
        open(false);
        Soon s = app.discover.soon;
        Soon.Film f = new Soon.Film();
        f.id = 1; f.name = "Metropolis"; f.day = "1927-01-10";
        s.bell(f, true);
        assertTrue(s.bell(f)); assertNull(s.arrived());
        assertEquals(Collections.singletonList(film("Metropolis")), s.here(app.tv.catalog));
        assertEquals("Metropolis", s.arrived()); assertNull("said once", s.arrived());
        assertEquals(1, s.here(app.tv.catalog).size());
        f.id = 2; f.name = "A Film Nobody Has"; s.bell(f, true);
        assertEquals(1, s.here(app.tv.catalog).size()); assertNull(s.arrived());
        s.bell(f, false); assertFalse(s.bell(f));
    }

    /** From 18:00 to 02:00, as long as a film, with the name of a film that is known, each once. */
    @Test public void filmsTonight() throws Exception {
        open(false);
        Item kino = null, news = null;
        for (Item t : app.tv.catalog.channels) { if (t.name.contains("Kino")) kino = t; if (t.name.contains("Harbour News")) news = t; }
        long six = Tv.midnight(java.util.Calendar.getInstance()) + 18 * 3600000L;
        android.database.sqlite.SQLiteDatabase db = app.tv.db.getWritableDatabase();
        db.execSQL("DELETE FROM prog");
        Object[][] all = {{kino, 5, 95, "Safety Last!"}, {kino, 7, 95, "Safety Last!"}, {kino, 6.9, 30, "The General"}, {kino, 7.8, 100, "Nosferatu (1922)"}, {kino, 9, 100, "Metropolis"}, {kino, 6.8, 100, "Rowing, the final"}, {news, 7, 90, "Detour"}};
        for (Object[] o : all) {
            long a = six + (long) (((Number) o[1]).doubleValue() * 3600000), b = a + (Integer) o[2] * 60000L;
            db.execSQL("INSERT INTO prog(service,epg,start,stop,title,text) VALUES(?,?,?,?,?,'')", new Object[]{((Item) o[0]).service, ((Item) o[0]).epg, a, b, o[3]});
        }
        app.tv.keep("guide:" + kino.service, "other");
        List<String> l = new ArrayList<>();
        for (Soon.Airing x : app.discover.soon.tonight(app.tv.catalog, six - 3600000L)) { l.add(x.show.title); assertNotNull(x.film); assertSame(kino, x.channel); }
        assertEquals(Arrays.asList("Safety Last!", "Nosferatu (1922)"), l);
    }

    @Test public void surpriseIsNewAndWellRated() throws Exception {
        open(false);
        for (Item t : app.tv.catalog.movies) if (t.rating >= 7 && !t.adult && !t.name.equals("Charade")) saw(t, true);
        for (int i = 0; i < 5; i++) assertEquals("Charade", HomeRows.surprise(app.tv, Item.MOVIE).name);
        app.showBrowse(Item.MOVIE); idle(800);
        for (int i = 0; i < 60 && !"Surprise me".equals(String.valueOf(focus().getContentDescription())); i++) { if (i % 6 == 0) { Thread.sleep(50); idle(50); } press(i % 6 == 0 ? UP : RIGHT); }      // the page may still be coming in
        assertEquals("Surprise me", focus().getContentDescription());
        picture("movies-dice");
        press(OK);
        until("its page", () -> app.screen() instanceof TitleScreen);
        assertTrue(shows("Charade"));
    }

    // ---------------------------------------------------------------- colours and names, without a page

    private static Bitmap logo(int ground, int ink, int second) {
        Bitmap b = Bitmap.createBitmap(120, 80, Bitmap.Config.ARGB_8888);
        b.eraseColor(ground);
        Canvas c = new Canvas(b);
        Paint p = new Paint();
        p.setColor(ink); c.drawRect(20, 25, 85, 55, p);
        if (second != 0) { p.setColor(second); c.drawRect(88, 25, 102, 55, p); }
        return b;
    }
    private static float hue(int c) { float[] h = new float[3]; Color.colorToHSV(c, h); return h[0]; }

    @Test public void groundsFromLogos() {
        int own = 0xFF804020;
        int red = Logo.ground(logo(0, 0xFFD01020, 0), own), blue = Logo.ground(logo(0, 0xFFFFFFFF, 0xFF1040D0), own);
        assertTrue("red " + Integer.toHexString(red), hue(red) < 20 || hue(red) > 340);
        assertTrue("a white logo takes its second colour " + hue(blue), Math.abs(hue(blue) - 225) < 25);
        assertTrue("and stands on a dark one", !Logo.pale(blue));
        int white = Logo.ground(logo(0, 0xFFFFFFFF, 0), own);
        assertTrue("only white: the channel's own colour " + hue(white), Math.abs(hue(white) - hue(own)) < 25 && !Logo.pale(white));
        int black = Logo.ground(logo(0, 0xFF101010, 0), own);
        assertTrue("a dark logo gets a light ground " + Integer.toHexString(black), Logo.pale(black));
        int box = Logo.ground(logo(0xFFFFFFFF, 0xFF109040, 0), own);
        assertEquals("a logo that brings its own white ground: the card goes on with it, so no box is seen", 0xFFFFFF, box & 0xFFFFFF);
        assertEquals("the same every time", red, Logo.ground(logo(0, 0xFFD01020, 0), own));
        for (int c : new int[]{red, blue, white, black, box}) assertEquals(0xFF, c >>> 24 | 1);
    }

    @Test public void languagesFromNames() {
        String[][] all = {{"French channels", "French"}, {"Chaînes françaises", "French"}, {"MAROC TV", "Arabic"}, {"DEUTSCHLAND HD", "German"}, {"\uD83C\uDDEE\uD83C\uDDF9 Rai Mare", "Italian"}, {"Port 24 Arabic", "Arabic"}, {"France 24 Arabic", "Arabic"},
                {"قناة الميناء", "Arabic"}, {"España deportes", "Spanish"}, {"UNITED KINGDOM", ""}, {"England Sport", "English"}, {"Türkiye Haber", "Turkish"}, {"Harbour Sports 1", ""}, {"", ""}, {"Brasil ao vivo", "Portuguese"}, {"Σταθμός", "Greek"}};
        for (String[] x : all) { int l = Regions.told(x[0]); assertEquals(x[0], x[1], l == 0 ? "" : Titles.LANGS[l]); }
        for (String[] x : new String[][]{{"UK: Harbour News HD", "English"}, {"FR - Rive Gauche", "French"}, {"|IT| Mare Uno", "Italian"}, {"DE | Hafen TV", "German"}, {"AR: Mina", "Arabic"}})
            assertEquals(x[0], x[1], Titles.LANGS[Titles.safe(x[0], Item.LIVE).lang]);
    }

    // ---------------------------------------------------------------- one work, one card

    private boolean has(String name) { for (Item t : app.tv.catalog.movies) if (t.name.equals(name)) return true; return false; }
    private Item show(String name) { for (Item t : app.tv.catalog.shows) if (t.name.equals(name)) return t; return null; }
    private List<String> names(String row) { List<String> l = new ArrayList<>(); for (HomeRows.Entry e : home().cards(row)) l.add(e.name); return l; }
    /** Closes the app and starts it again, with all it kept. */
    private void again() throws Exception {
        tv.pause().stop().destroy();
        idle(1000);
        Tv.reset();
        HomeScreen.lastFocused = null;
        tv = Robolectric.buildActivity(MainActivity.class).setup();
        app = tv.get();
        until("the lists again", () -> app.tv.ready && !app.tv.catalog.movies.isEmpty());
        app.goHome();
    }

    @Test public void oneCardForAWorkInManyLanguages() throws Exception {
        open(false, "tongues");
        Catalog c = app.tv.catalog;
        for (String s : new String[]{"Harbour Lights", "Harbour Valley", "Night Ferry", "Old Quay", "Fog 1", "Fog 2"}) assertNotNull(s, show(s));
        for (String s : new String[]{"Luces: gente del puerto", "Liman Vadisi", "Gece Vapuru", "Vieux Quai"}) assertNull(s, show(s));
        assertTrue("one of the two", show("The Salt Road") != null ^ show("Salt Road") != null);
        int same = 0, none = 0;
        for (Item t : c.shows) { if (t.name.equals("Dune Sea")) same++; if (t.name.endsWith(" Story")) none++; }
        assertEquals("an old one and a new one with a poster in common", 2, same);
        assertEquals("a picture that stands for none joins nothing", 15, none);
        assertEquals("the copy in the language here is in front", "The Tin Kite", film("The Tin Kite").name);
        assertFalse(has("La cometa de hojalata"));
        assertEquals(2, Catalog.versions(film("The Tin Kite"), true, 4).size());
        assertEquals("the one to play in Spanish", "La cometa de hojalata", Catalog.versions(film("The Tin Kite"), true, 4).get(0).name);
        assertTrue("the picture of the other copy", app.tv.db.more(show("Harbour Valley").id)[0].contains("Kq7v"));
        // Found under both names.
        for (String s : new String[]{"liman vadisi", "harbour valley", "vadisi"}) assertSame(s, show("Harbour Valley"), c.search(s, 7, 10).hits.get(0).item);
        assertEquals("the very title", 0, c.search("liman vadisi", 7, 10).hits.get(0).level);
        Discover.Card k = new Discover.Card(); k.kind = Item.SERIES; k.name = "Gece Vapuru"; k.year = 2020;
        c.match(Collections.singletonList(k));
        assertSame(show("Night Ferry"), k.item);
        Set<String> twice = new java.util.HashSet<>();
        for (Item t : c.front(Item.SERIES).rated) assertTrue(t.name, twice.add(t.name + t.year));
    }

    @Test public void inThePersonsOwnLanguage() throws Exception {
        Tv.get(RuntimeEnvironment.getApplication()).keep("audiolang", "es");
        open(false, "tongues");
        assertNotNull(film("La cometa de hojalata")); assertFalse(has("The Tin Kite"));
        assertNotNull(show("Luces: gente del puerto")); assertNull(show("Harbour Lights"));
        assertNotNull("not in Spanish: in English", show("Night Ferry"));
        assertTrue(BrowseScreen.plotOf(app.tv.db.more(show("Luces: gente del puerto").id)[3]).startsWith("About Luces"));
    }

    @Test public void whatWasBegunIsNotSuggestedAgain() throws Exception {
        open(false, "tongues");
        Item other = app.tv.catalog.get(show("Harbour Valley").next.key());
        assertEquals("Liman Vadisi", other.name);
        TvDb.Watched w = new TvDb.Watched();                          // an episode of the Turkish copy, and it came without a picture
        w.key = other.key() + "#1x1"; w.parent = other.key(); w.title = other.name; w.sub = "S1 E1"; w.icon = null; w.kind = Item.SERIES; w.time = System.currentTimeMillis(); w.pos = 900; w.len = 3000;
        app.tv.db.watch(app.tv.who(), w);
        until("made again", () -> { app.showHome(); idle(500); return home().names().contains(HomeRows.CONTINUE) && home().rowNote(HomeRows.SHOWS) != null; });
        HomeRows.Entry e = home().cards(HomeRows.CONTINUE).get(0);
        assertEquals("Harbour Valley", e.name);
        assertTrue("" + e.picture, e.picture != null && e.picture.contains("Kq7v"));
        for (String s : home().names()) { if (s.equals(HomeRows.EPISODES) || s.equals(HomeRows.CONTINUE) || s.equals(HomeRows.SEEN_SHOWS)) continue; assertFalse(s, names(s).contains("Harbour Valley")); assertFalse(s, names(s).contains("Liman Vadisi")); }
        for (String s : home().names()) { List<String> l = names(s); if (!s.equals(HomeRows.SHOWS)) continue; assertEquals(l.toString(), l.size(), new java.util.HashSet<>(l).size()); }
        picture("home-doubles");
    }

    /** The rows are made behind the scenes: until then the old ones must not suggest what was begun a moment ago. */
    @Test public void whatWasBegunAMomentAgoIsNotSuggested() throws Exception {
        open(false);
        String name = names(HomeRows.SHOWS).get(0);
        HomeRows was = app.discover.rowsOfHome.now();
        saw(show(name), false);
        app.showHome();
        assertSame("still the rows from before", was, app.discover.rowsOfHome.now());
        assertEquals(name, names(HomeRows.CONTINUE).get(0));
        assertFalse(home().names().contains(HomeRows.SHOWS) && names(HomeRows.SHOWS).contains(name));
    }

    /** Also where the lists are left as the service sends them, a row has one card for a work. */
    @Test public void oneCardWhereVersionsStandApart() throws Exception {
        Tv.get(RuntimeEnvironment.getApplication()).keep("merge", "false");
        open(false, "tongues");
        assertNotNull(film("La cometa de hojalata")); assertNotNull(film("The Tin Kite"));
        List<String> l = names(HomeRows.FILMS);
        assertTrue(l.toString(), l.contains("La cometa de hojalata") ^ l.contains("The Tin Kite"));
        assertEquals(l.toString(), l.size(), new java.util.HashSet<>(l).size());
    }

    @Test public void aPictureThatDoesNotCome() throws Exception {
        open(false, "tongues");
        Item t = show("Old Quay");
        saw(t, false);
        app.showHome();
        until("the poster of the other copy", () -> home().names().contains(HomeRows.CONTINUE) && String.valueOf(home().cards(HomeRows.CONTINUE).get(0).picture).contains("Kq7v"));
    }

    @Test public void homeIsThereAtOnceAfterARestart() throws Exception {
        open(true);
        until("everything", () -> app.discover.soon.turn > 0 && app.screen() instanceof HomeScreen && home().count(HomeRows.CINEMAS) == 3 && home().count(HomeRows.TOP) >= 5);
        for (int i = 0; i < 20; i++) { Thread.sleep(50); idle(50); }          // rows that are being made are shown and kept
        List<String> rows = new ArrayList<>(home().names()), top = names(HomeRows.TOP), soon = names(HomeRows.CINEMAS);
        boolean over = true;                                          // a match that ends in a moment is not shown again after a restart
        if (rows.contains(HomeRows.SPORT)) for (HomeRows.Entry e : home().cards(HomeRows.SPORT)) over &= e.airing != null && e.airing.show.stop < System.currentTimeMillis() + 7 * 60000;
        int slides = app.discover.rowsOfHome.now().hero.size();       // the page itself keeps those it began with
        again();
        HomeRows first = app.discover.rowsOfHome.now();
        assertNotNull("read with the lists", first);
        List<String> now = new ArrayList<>(home().names());
        if (over) { rows.remove(HomeRows.SPORT); now.remove(HomeRows.SPORT); }
        assertEquals(rows, now);
        assertEquals(top, names(HomeRows.TOP)); assertEquals(soon, names(HomeRows.CINEMAS));
        assertEquals(slides, home().slides());
        assertNotNull(home().cards(HomeRows.CINEMAS).get(0).film);
        for (HomeRows.Entry e : home().cards(HomeRows.NOW)) assertTrue(e.channel && e.preview != null);
        for (int i = 0; i < 40; i++) { idle(500); Thread.sleep(20); }
        assertSame("nothing is different, so nothing is made again", first, app.discover.rowsOfHome.now());
        // What the pages open with was kept too.
        assertEquals(app.discover.rows(Item.MOVIE).hot.toString(), top.isEmpty(), app.discover.rows(Item.MOVIE).hot.isEmpty());
        assertNotNull("what is known about them", app.discover.known(app.discover.rows(Item.MOVIE).hot.get(0)));
    }

    private boolean whole() { return home().count(HomeRows.TOP) >= 5 && home().count(HomeRows.CINEMAS) == 3 && home().count(HomeRows.FILMS) > 0 && home().count(HomeRows.SHOWS) > 0 && home().count(HomeRows.NEW) > 0; }

    /** With more than one person Home is made behind "Who's watching?": its rows have to come in there too. */
    @Test public void homeIsWholeForWhoeverIsChosen() throws Exception {
        open(true);
        until("everything", () -> app.discover.soon.turn > 0 && app.screen() instanceof HomeScreen && whole());
        app.tv.prefs.edit().putString("people", "[{\"id\":0,\"name\":\"Anna\"},{\"id\":3,\"name\":\"Ben\"}]").commit();
        for (int turn = 0; turn < 3; turn++) {                        // Ben for the first time, Anna, Ben once more
            tv.pause().stop().destroy(); idle(1000); Tv.reset(); HomeScreen.lastFocused = null;
            tv = Robolectric.buildActivity(MainActivity.class).setup();
            app = tv.get();
            until("who", () -> app.tv.ready && !app.tv.catalog.movies.isEmpty() && app.screen() instanceof WhoScreen && focus() != null);
            Tv.Person p = app.tv.people().get(turn == 1 ? 0 : 1);
            for (int i = 0; i < 4 && focus().getTag() instanceof Tv.Person && ((Tv.Person) focus().getTag()).id != p.id; i++) press(turn == 1 ? LEFT : RIGHT);
            assertEquals(p.id, ((Tv.Person) focus().getTag()).id);
            until("made behind it", () -> app.tv.as(p, () -> app.discover.rowsOfHome.now()) != null);
            for (int i = 0; i < 10; i++) { Thread.sleep(20); idle(100); }
            assertTrue("the highlight stays on the people", app.screen() instanceof WhoScreen && focus().getTag() instanceof Tv.Person);
            press(OK);
            assertTrue(app.screen() instanceof HomeScreen);
            assertEquals(p.id, app.tv.who());
            assertTrue("whole at once: " + home().names(), whole());
        }
    }

    /** Rows made in the moment before the popular titles of the week arrive are shown, but neither kept nor the last word. */
    @Test public void rowsMadeTooEarlyAreNotKept() throws Exception {
        open(true);
        until("everything", () -> app.discover.soon.turn > 0 && app.screen() instanceof HomeScreen && whole());
        for (int i = 0; i < 20; i++) { Thread.sleep(50); idle(50); }
        int hot = app.discover.rows(Item.MOVIE).hot.size();
        assertTrue(hot > 0);
        assertFalse(app.discover.nothing());
        android.database.sqlite.SQLiteDatabase d = app.tv.db.getWritableDatabase();
        d.execSQL("CREATE TABLE aside AS SELECT * FROM info WHERE key LIKE '%trending%' OR key LIKE '%popular%' OR key LIKE '%trakt%'");
        d.execSQL("DELETE FROM info WHERE key IN (SELECT key FROM aside)");
        for (byte k = Item.MOVIE; k <= Item.SERIES; k++) app.tv.catalog.beside("hot" + k).delete();
        app.discover.forget();
        assertTrue(app.discover.nothing());
        assertFalse("something is new all the same", app.discover.rows(Item.MOVIE).out.isEmpty());
        assertFalse(app.tv.catalog.beside("hot" + Item.MOVIE).exists());
        d.execSQL("INSERT INTO info SELECT * FROM aside");
        d.execSQL("DROP TABLE aside");
        app.discover.forget();
        assertEquals(hot, app.discover.rows(Item.MOVIE).hot.size());
        assertTrue(app.tv.catalog.beside("hot" + Item.MOVIE).exists());
    }

    /** Nobody has to leave Home and come back for what arrived a moment too late. */
    @Test public void aPoorHomeComesRoundByItself() throws Exception {
        open(true);
        until("everything", () -> app.discover.soon.turn > 0 && app.screen() instanceof HomeScreen && whole());
        for (int i = 0; i < 20; i++) { Thread.sleep(50); idle(50); }
        HomeRows had = app.discover.rowsOfHome.now();
        had.rows.clear();
        had.stamp = "";
        android.database.sqlite.SQLiteDatabase d = app.tv.db.getWritableDatabase();
        d.execSQL("CREATE TABLE aside AS SELECT * FROM info WHERE key LIKE '%trending%' OR key LIKE '%popular%' OR key LIKE '%trakt%'");
        d.execSQL("DELETE FROM info WHERE key IN (SELECT key FROM aside)");
        for (byte k = Item.MOVIE; k <= Item.SERIES; k++) app.tv.catalog.beside("hot" + k).delete();
        app.discover.forget();
        app.discover.rowsOfHome.refresh("", () -> { });
        until("a poor one", () -> app.discover.rowsOfHome.now() != had && app.discover.rowsOfHome.now().poor());
        d.execSQL("INSERT INTO info SELECT * FROM aside");
        d.execSQL("DROP TABLE aside");
        app.discover.forget();
        until("whole by itself", () -> !app.discover.rowsOfHome.now().poor() && app.discover.rowsOfHome.now().rows.containsKey(HomeRows.TOP));
    }

    @Test public void aPoorHomeIsMadeAgain() throws Exception {
        open(true);
        until("everything", () -> app.discover.soon.turn > 0 && app.screen() instanceof HomeScreen && whole());
        for (int i = 0; i < 20; i++) { Thread.sleep(50); idle(50); }
        // As it was kept by a start where nothing else was ready.
        HomeRows r = app.discover.rowsOfHome.now();
        r.hero.clear();
        r.rows.keySet().retainAll(java.util.Collections.singleton(HomeRows.NOW));
        Keep.home(r.of, app.tv.who(), r.stamp, r.kids, r.hero, r.rows);
        again();
        until("whole again: " + home().names(), this::whole);
        again();
        assertTrue("and kept", whole());
        assertFalse(app.discover.rowsOfHome.now().poor());
        // Other lists: what was made from the ones before is not shown any more.
        Catalog old = app.tv.catalog;
        app.tv.add(TvTest.service("tongues", "x"), (x, why) -> { });
        until("from the new lists", () -> app.tv.catalog != old && app.tv.doing == null && app.screen() instanceof HomeScreen && app.discover.rowsOfHome.now() != null && app.discover.rowsOfHome.now().of == app.tv.catalog && whole());
    }

    /** The lists are read once more while Home is made from the ones before: that one is not shown, so another has to follow without anybody asking. */
    @Test public void newListsWhileHomeIsMade() throws Exception {
        open(false);
        java.lang.reflect.Field movies = Catalog.class.getDeclaredField("movies");
        movies.setAccessible(true);
        final Catalog old = app.tv.catalog;
        final java.util.concurrent.CountDownLatch made = new java.util.concurrent.CountDownLatch(1), go = new java.util.concurrent.CountDownLatch(1);
        // Stops the one that makes Home at its last look at these lists.
        movies.set(old, new ArrayList<Item>(old.movies) { @Override public boolean isEmpty() {
            if (Looper.myLooper() == null && made.getCount() > 0) { made.countDown(); try { go.await(20, TimeUnit.SECONDS); } catch (InterruptedException e) { throw new IllegalStateException(e); } }
            return super.isEmpty();
        } });
        HomeRows had = app.discover.rowsOfHome.now();
        had.stamp = "";
        HomeRows.Kept.quiet = -5000;
        app.showHome();
        until("it is made", () -> made.getCount() == 0);
        app.tv.reload();
        until("other lists", () -> app.tv.catalog != old);
        idle(1000);
        go.countDown();
        until("made from the new lists", () -> app.discover.rowsOfHome.now() != null && home().count(HomeRows.FILMS) > 0);
    }

    @Test public void oneSourceThatFailsTakesNothingElseAway() throws Exception {
        open(true);
        until("everything", () -> app.discover.soon.turn > 0 && app.screen() instanceof HomeScreen && whole());
        for (int i = 0; i < 20; i++) { Thread.sleep(50); idle(50); }
        HomeRows had = app.discover.rowsOfHome.now();
        had.rows.keySet().retainAll(java.util.Collections.singleton(HomeRows.NOW));
        had.stamp = "";
        java.lang.reflect.Field d = Soon.class.getDeclaredField("d");
        d.setAccessible(true);
        d.set(app.discover.soon, null);                              // films in cinemas and award winners fail now
        app.discover.rowsOfHome.refresh("", () -> { });
        until("made", () -> app.discover.rowsOfHome.now() != had);
        HomeRows r = app.discover.rowsOfHome.now();
        assertTrue("" + r.rows.keySet(), r.rows.keySet().containsAll(Arrays.asList(HomeRows.TOP, HomeRows.FILMS, HomeRows.SHOWS, HomeRows.NEW, HomeRows.NOW)));
        assertFalse(r.rows.containsKey(HomeRows.CINEMAS));
        assertTrue("not the last word", r.poor());
        d.set(app.discover.soon, app.discover);
        idle(6000);                                                  // a poor one is not made again and again
        app.discover.rowsOfHome.refresh("", () -> { });
        until("the rest", () -> app.discover.rowsOfHome.now().rows.containsKey(HomeRows.CINEMAS) && !app.discover.rowsOfHome.now().poor());
    }

    @Test public void homeWithoutTmdbHasWhatTheListsHave() throws Exception {
        refused = true;
        open(true);
        until("rows from the lists", () -> app.screen() instanceof HomeScreen && home().count(HomeRows.FILMS) > 0 && home().count(HomeRows.SHOWS) > 0 && home().count(HomeRows.NEW) > 0 && home().count(HomeRows.NOW) > 0);
    }

    @Test public void oneCardForAProgramme() throws Exception {
        open(false, "clubs");
        until("the guide", () -> { for (HomeRows.Entry e : HomeRows.channels(app.tv, false, "")) if (e.show != null && "pitch".equals(e.preview.epg)) return true; return false; });
        int there = 0, shown = 0;
        for (Item t : app.tv.catalog.channels) if ("pitch".equals(t.epg)) there++;
        List<HomeRows.Entry> l = HomeRows.channels(app.tv, false, "");
        for (HomeRows.Entry e : l) if ("pitch".equals(e.preview.epg)) shown++;
        assertTrue("" + there, there > 3);
        assertEquals(1, shown);
        assertTrue("" + l.size(), l.size() > 8 && l.size() <= 24);
    }

    @Test public void noReleaseIsAskedForOnce() throws Exception {
        open(false);
        String was = Updates.at;
        try {
            Updates.at = "http://127.0.0.1:8099/none/latest";
            Updates.look(app, false);
            until("noted", () -> !app.tv.set("norelease", "").isEmpty());
            Thread.sleep(600);                                      // the app may have asked by itself when it opened
            Http.text("http://127.0.0.1:8099/test/log");
            Updates.look(app, false);
            Thread.sleep(400);
            assertFalse(Http.text("http://127.0.0.1:8099/test/log").contains("/none/latest"));
            Updates.look(app, true);
            boolean[] seen = {false};
            until("somebody asks", () -> seen[0] |= Http.text("http://127.0.0.1:8099/test/log").contains("/none/latest"));
        } finally { Updates.at = was; }
    }
}
