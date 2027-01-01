package dev.couch.browser;

import static org.junit.Assert.*;

import android.content.Context;
import android.content.SharedPreferences;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.view.KeyEvent;
import android.view.View;
import android.view.ViewGroup;
import android.widget.EditText;
import android.widget.TextView;

import androidx.test.platform.app.InstrumentationRegistry;

import org.json.JSONArray;
import org.json.JSONObject;
import org.junit.After;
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
import java.util.HashSet;
import java.util.List;
import java.util.Set;
import java.util.concurrent.TimeUnit;

/** The admin and everybody else: what each person sees, how long, and who may change it. Everything with the keys of the remote. */
@RunWith(RobolectricTestRunner.class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = 30, qualifiers = "w960dp-h540dp-land-xhdpi")
public class AdminTest {
    private static final int UP = KeyEvent.KEYCODE_DPAD_UP, DOWN = KeyEvent.KEYCODE_DPAD_DOWN, LEFT = KeyEvent.KEYCODE_DPAD_LEFT, RIGHT = KeyEvent.KEYCODE_DPAD_RIGHT, OK = KeyEvent.KEYCODE_DPAD_CENTER,
            MENU = KeyEvent.KEYCODE_MENU, BACK = KeyEvent.KEYCODE_BACK;
    private ActivityController<MainActivity> tv;
    private MainActivity app;

    // ---------------------------------------------------------------- helpers, as in SimulatorTest

    @Before public void start() {
        Updates.at = "http://127.0.0.1:8099/none/latest";              // never the real releases
        InstrumentationRegistry.getInstrumentation().setInTouchMode(false);
        Tv.reset();
        HomeScreen.lastFocused = HomeScreen.lastSite = null;
        android.os.SystemClock.setCurrentTimeMillis(1798239600000L);
        for (String p : new String[]{"couch", "phones"}) prefs(p).edit().clear().commit();
        prefs("tv").edit().clear().putString("discover", "false").putString("intro", "false").commit();
    }
    private static SharedPreferences prefs(String name) { return RuntimeEnvironment.getApplication().getSharedPreferences(name, Context.MODE_PRIVATE); }

    @After public void end() {
        if (tv == null) return;
        try { tv.pause().stop().destroy(); } catch (RuntimeException already) { /* the test closed it itself */ }
        ShadowLooper.idleMainLooper(1000, TimeUnit.MILLISECONDS);
        tv = null;
    }

    private void open() { tv = Robolectric.buildActivity(MainActivity.class).setup(); app = tv.get(); idle(); }
    /** As when the app was closed and somebody opens it again. */
    private void again() { end(); Tv.reset(); open(); }
    private static void idle() { ShadowLooper.idleMainLooper(700, TimeUnit.MILLISECONDS); }
    private interface Is { boolean now() throws Exception; }
    private void until(Is x) throws Exception { boolean is = false; for (int i = 0; i < 200 && !(is = x.now()); i++) { Thread.sleep(50); ShadowLooper.idleMainLooper(50, TimeUnit.MILLISECONDS); } assertTrue(is || x.now()); idle(); }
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
            if (!app.isFinishing()) assertNotNull("the highlight is never lost", focus());
        }
    }
    private static String label(View v) {
        if (v == null) return "nothing";
        if (v.getContentDescription() != null) return v.getContentDescription().toString();
        if (v instanceof TextView) return ((TextView) v).getText().toString();
        if (v instanceof ViewGroup) for (int i = 0; i < ((ViewGroup) v).getChildCount(); i++) { String s = label(((ViewGroup) v).getChildAt(i)); if (!s.isEmpty()) return s; }
        return "";
    }
    private void on(String want) { assertEquals(want, label(focus())); }
    private boolean shows(String words) { return find(app.getWindow().getDecorView(), words); }
    private static boolean find(View v, String words) {
        if (v.getVisibility() != View.VISIBLE) return false;
        if (v instanceof TextView && ((TextView) v).getText().toString().contains(words)) return true;
        if (v instanceof ViewGroup) for (int i = 0; i < ((ViewGroup) v).getChildCount(); i++) if (find(((ViewGroup) v).getChildAt(i), words)) return true;
        return false;
    }
    private void picture(String name) throws Exception {
        View v = app.getWindow().getDecorView();
        Bitmap b = Bitmap.createBitmap(1920, 1080, Bitmap.Config.ARGB_8888);
        v.draw(new Canvas(b));
        new File("build/sim").mkdirs();
        try (FileOutputStream o = new FileOutputStream("build/sim/" + name + ".png")) { b.compress(Bitmap.CompressFormat.PNG, 100, o); }
    }
    private static void slow(int seconds) throws Exception { Http.text("http://127.0.0.1:8099/test/slow?s=" + seconds); }

    /** Somebody who has used the app for a while: a service with its lists, and these people as an older version kept them. */
    private void user(String people) throws Exception {
        prefs("tv").edit().putString("people", people).commit();
        open();
        app.tv.add(TvTest.service("test", "x"), (x, why) -> { });
        until(() -> app.tv.ready && app.tv.doing == null && !app.tv.catalog.movies.isEmpty() && app.tv.status.over);
    }
    private static final String FOUR = "[{\"id\":0,\"name\":\"Sam\",\"kids\":false},{\"id\":7,\"name\":\"Noor\",\"kids\":false},{\"id\":8,\"name\":\"Alex\",\"kids\":false},{\"id\":9,\"name\":\"Mina\",\"kids\":true}]";

    private static final int SAM = 0, NOOR = 7, ALEX = 8, MINA = 9;

    // ---------------------------------------------------------------- what the tests ask

    private Tv.Person person(int id) { for (Tv.Person p : app.tv.people()) if (p.id == id) return p; throw new AssertionError("nobody " + id); }
    private String sid() { return app.tv.services.get(0).sid; }
    private void limit(int who, String json) throws Exception { Limits.read(new JSONObject(json.replace("SID", sid()))).save(app.tv, who); idle(); }
    /** Sits down as the page does, after the PIN if there is one. */
    private void sit(int who) throws Exception { app.tv.let(person(who)); app.tv.sit(person(who)); app.showHome(); until(() -> app.tv.ready && !app.tv.catalog.isEmpty()); app.tv.catalog.finish(); }
    private Item find(List<Item> l, String name) { for (Item t : l) if (t.name.contains(name)) return t; return null; }
    private Item any(String name) { for (List<Item> l : java.util.Arrays.asList(app.tv.catalog.channels, app.tv.catalog.movies, app.tv.catalog.shows)) { Item t = find(l, name); if (t != null) return t; } return null; }
    private boolean found(String q) { Catalog.Found f = app.tv.catalog.search(q, 7, 80); List<Catalog.Hit> l = new java.util.ArrayList<>(f.hits); l.addAll(f.others); for (Catalog.Hit h : l) if (h.item.name.toLowerCase().contains(q.toLowerCase())) return true; return false; }
    private void watched(int who, String key, String title, byte kind) { TvDb.Watched w = new TvDb.Watched(); w.key = key; w.parent = ""; w.title = title; w.sub = ""; w.kind = kind; w.pos = 60; w.len = 3000; w.time = System.currentTimeMillis(); app.tv.db.watch(who, w); }
    private void type(String pin) { for (char c : pin.toCharArray()) press(KeyEvent.KEYCODE_0 + c - '0'); }
    /** The page is black apart from what is on it, so the highlight has to be there to be seen. */
    private void to(String name) { way(DOWN, name); }
    private void way(int key, String name) { for (int i = 0; i < 12 && !label(focus()).startsWith(name); i++) press(key); assertTrue(label(focus()) + ", not " + name, label(focus()).startsWith(name)); }

    private Engine engine() throws Exception { java.lang.reflect.Field f = MainActivity.class.getDeclaredField("engine"); f.setAccessible(true); return (Engine) f.get(app); }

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
    private static String code(View v) {
        if (v instanceof TextView && ((TextView) v).getText().toString().contains("and type ")) return ((TextView) v).getText().toString().replaceAll("(?s).*and type (\\d{4}).*", "$1");
        if (v instanceof ViewGroup) for (int i = 0; i < ((ViewGroup) v).getChildCount(); i++) { String s = code(((ViewGroup) v).getChildAt(i)); if (s != null) return s; }
        return null;
    }
    private String remote() throws Exception {
        app.showRemote(); idle();
        String a = phone("", "/unlock", "{\"code\":\"" + code(app.getWindow().getDecorView()) + "\"}");
        return new JSONObject(a.substring(a.indexOf("\r\n\r\n") + 4)).getString("pass");
    }

    // ---------------------------------------------------------------- who sees what

    @Test public void hiddenGroupsAreNowhere() throws Exception {
        user(FOUR);
        Tv tv = app.tv;
        String nos = any("Nosferatu").key(), pitch = any("Pitch One").key(), news = any("Harbour News").key(), charade = any("Charade").key();
        for (int who : new int[]{SAM, NOOR}) {
            watched(who, nos, "Nosferatu", Item.MOVIE); watched(who, charade, "Charade", Item.MOVIE); watched(who, pitch, "Pitch One", Item.LIVE); watched(who, pitch + "@1798200000", "The final", Item.LIVE); watched(who, news, "Harbour News", Item.LIVE);
            tv.db.put(who, TvDb.MINE, nos, "Nosferatu", null, true); tv.db.put(who, TvDb.FAV, pitch, "Pitch One", null, true); tv.db.put(who, TvDb.FAV, news, "Harbour News", null, true);
        }
        TvDb.Todo rec = new TvDb.Todo();
        rec.service = 1; rec.key = pitch; rec.channel = "Pitch One"; rec.title = "The final"; rec.state = "done"; rec.file = "x"; rec.start = 1; rec.stop = 2;
        tv.db.save(rec);
        watched(NOOR, "rec:" + rec.id, "The final, recorded", Item.LIVE);
        int before = tv.catalog.movies.size();
        List<TvDb.Soon> soon = tv.db.soon("a", 0, Long.MAX_VALUE / 2, 5000);
        // Sports and horror: the English group and the French one.
        limit(NOOR, "{\"groups\":{\"SID:0\":{\"mode\":\"not\",\"ids\":[\"2\"]},\"SID:1\":{\"mode\":\"not\",\"ids\":[\"23\",\"52\"]}}}");
        sit(NOOR);
        assertNull(any("Nosferatu")); assertNull(any("Carnival of Souls")); assertNull(any("Pitch One")); assertNull(any("Court Two"));
        assertNotNull(any("Charade")); assertNotNull(any("Harbour News"));
        assertFalse(found("nosferatu")); assertFalse(found("pitch one")); assertTrue(found("charade"));
        for (TvDb.Cat c : tv.catalog.cats) assertFalse(c.name, c.id.equals("2") && c.kind == 0 || c.id.equals("23") || c.id.equals("52"));
        StringBuilder h = new StringBuilder();
        for (TvDb.Watched w : tv.db.recent(NOOR, 50)) h.append(w.title).append('/');
        assertTrue(h.toString(), h.toString().contains("Charade") && h.toString().contains("Harbour News"));
        assertFalse(h.toString(), h.toString().contains("Nosferatu") || h.toString().contains("Pitch") || h.toString().contains("final"));
        assertEquals(0, tv.db.saved(NOOR, TvDb.MINE).size()); assertEquals(1, tv.db.saved(NOOR, TvDb.FAV).size()); assertEquals(1, tv.favourites().size());
        assertEquals(0, tv.db.todos(tv.limits()).size()); assertEquals(1, tv.db.todos().size());
        assertFalse("a reminder of somebody else", tv.db.sees(tv.limits(), pitch)); assertTrue(tv.db.sees(tv.limits(), news)); assertTrue(tv.db.sees(new Limits(), pitch));
        // Suggestions, and what is like another film.
        for (Item t : tv.catalog.like(any("Charade"), 60)) assertFalse(t.name, t.name.equals("Nosferatu") || t.name.equals("Carnival of Souls"));
        for (byte k = Item.MOVIE; k <= Item.SERIES; k++) for (Item t : tv.catalog.front(k).rated) assertFalse(t.name.contains("Nosferatu"));
        // Programmes to come, on the channels that are left.
        List<TvDb.Soon> less = tv.db.soon("a", 0, Long.MAX_VALUE / 2, 5000);
        assertTrue(soon.size() + " and " + less.size(), less.size() > 0 && less.size() < soon.size());
        for (TvDb.Soon x : less) assertFalse(x.epg, x.epg.contains("pitch") || x.epg.contains("court"));
        // Channel up and down go through this list.
        Play p = Play.of(tv, any("Harbour News"));
        p.around = tv.catalog.channels;
        for (Item t : p.around) assertFalse(t.name.contains("Pitch"));
        until(() -> !shows("Nosferatu") && !shows("Pitch One")); picture("admin-limited-home");     // Home is filled again in the background
        // The phone.
        String pass = remote();
        assertFalse(phone(pass, "/find", "{\"q\":\"nosferatu\"}").contains("Nosferatu"));
        assertTrue(phone(pass, "/find", "{\"q\":\"charade\"}").contains("Charade"));
        String home = phone(pass, "/home", "{}");
        assertTrue(home, home.contains("Charade")); assertFalse(home.contains("Nosferatu") || home.contains("Pitch"));
        assertFalse(phone(pass, "/about", "{\"key\":\"" + nos + "\"}").contains("Nosferatu"));
        assertTrue(phone(pass, "/do", "{\"what\":\"play\",\"key\":\"" + nos + "\"}").contains("no longer"));
        // The admin still has everything, at once and after the next start.
        sit(SAM);
        assertEquals(before, tv.catalog.movies.size()); assertNotNull(any("Nosferatu")); assertEquals(1, tv.db.saved(SAM, TvDb.MINE).size());
        assertTrue(tv.counts(tv.services.get(0))[1] == before);
    }

    @Test public void versionsKeepToItToo() throws Exception {
        user(FOUR);
        limit(NOOR, "{\"groups\":{\"SID:1\":{\"mode\":\"not\",\"ids\":[\"23\"]}}}");
        int all = 0, few = 0;
        for (Item v = any("Nosferatu"); v != null; v = v.next) all++;
        sit(NOOR);
        for (Item v = any("Nosferatu"); v != null; v = v.next) { few++; assertEquals("only the French one", "52", app.tv.catalog.cats.get(v.cat).id); }
        assertEquals(3, all); assertEquals(1, few);
    }

    @Test public void onlyHidesNewGroupsAndNotShowsThem() throws Exception {
        user(FOUR);
        Tv tv = app.tv;
        limit(NOOR, "{\"groups\":{\"SID:1\":{\"mode\":\"only\",\"ids\":[\"21\",\"25\"]}}}");
        limit(ALEX, "{\"groups\":{\"SID:1\":{\"mode\":\"not\",\"ids\":[\"23\"]}}}");
        // A group that came with an update.
        tv.db.getWritableDatabase().execSQL("INSERT INTO cat(service,kind,id,name,lang,genres,adult,hidden,ord,n) VALUES(1,1,'77','NEW ONES',0,0,0,0,99,1)");
        tv.db.getWritableDatabase().execSQL("INSERT INTO item(service,kind,xid,name,cat,adult,num,archive,genres,lang,quality,extra,season,added,rating,year) VALUES(1,1,'7700','A Film Nobody Knew','77',0,1,0,0,0,0,0,0,0,0,1950)");
        sit(NOOR);
        assertNull(any("A Film Nobody Knew")); assertNotNull(any("Safety Last")); assertNotNull(any("Gulliver")); assertNull(any("Charade")); assertNotNull("channels are not touched", any("Pitch One"));
        sit(ALEX);
        assertNotNull(any("A Film Nobody Knew")); assertNotNull(any("Charade")); assertNull(any("Carnival of Souls"));
    }

    @Test public void services() throws Exception {
        user(FOUR);
        Tv tv = app.tv;
        TvDb.Service two = TvTest.service("clubs", "x"); two.name = "Second TV";
        tv.add(two, (x, why) -> { });
        until(() -> tv.services.size() == 2 && tv.ready && tv.doing == null && tv.status.over);
        assertTrue(tv.several());
        limit(NOOR, "{\"services\":[\"SID\"]}");
        limit(ALEX, "{\"services\":[]}");
        int all = tv.catalog.size();
        sit(NOOR);
        assertTrue(tv.catalog.size() > 0 && tv.catalog.size() < all);
        for (Item t : tv.catalog.channels) for (Item v = t; v != null; v = v.next) assertEquals(1, v.service);
        assertFalse("nothing says there is another one", tv.several());
        app.tv.let(person(ALEX)); app.tv.sit(person(ALEX)); app.showHome(); until(() -> tv.ready); idle();
        assertEquals(0, tv.catalog.size());
        // The page with the faces.
        sit(SAM);
        app.go(new ServicesScreen(app)); idle();
        picture("admin-services");
        on("My TV, on"); press(DOWN); on("Second TV, on"); press(OK);
        assertTrue(shows("Who sees it")); picture("admin-services-open");
        to("Noor"); press(OK); type("4711"); type("4711"); idle();
        assertTrue("both of them again, and those to come", tv.limits(NOOR).services == null);
    }

    @Test public void ages() throws Exception {
        Object[][] l = {{"PG-13", 12}, {"TV-MA", 18}, {"FSK 16", 16}, {"12+", 12}, {"GB-15", 15}, {"DE-6", 6}, {"G", 0}, {"R", 16}, {"tv-14", 12}, {"US:R", 16}, {"XXX", 18}, {"21", 18}, {"Not Rated", null}, {"", null}, {null, null}, {"NR", null}, {"1994", null}};
        for (Object[] x : l) assertEquals("" + x[0], x[1], Ages.of((String) x[0]));
        // Titles of Home's library: the numbers of apps/core/src/limits.rs.
        Object[][] h = {{"PG-13", 13}, {"FSK-16", 16}, {"DE-6", 6}, {"12A", 12}, {"TV-14", 14}, {"TV-Y7", 7}, {"NC-17", 17}, {"G", 0}, {"U", 0}, {"US-PG", 7}, {"CA-R", 16}, {"TV-MA", 18}, {"TV-PG", 7}, {"21", 18}, {"NR", null}, {"", null}, {"Unrated", null}, {null, null}, {"99999999999", null}};
        for (Object[] x : h) assertEquals("" + x[0], x[1], Ages.home((String) x[0]));
        user(FOUR);
        Tv tv = app.tv;
        for (Item v = any("Nosferatu"); v != null; v = v.next) tv.db.age(v, 16);
        tv.db.age(any("Gulliver"), 0);
        tv.db.age(any("Charade"), 12);
        int[] n = tv.db.unrated();
        assertTrue(n[0] > 0 && n[0] < n[1]);
        limit(NOOR, "{\"age\":12}");
        limit(ALEX, "{\"age\":12,\"unrated\":false}");
        sit(NOOR);
        assertNull(any("Nosferatu")); assertNotNull(any("Gulliver")); assertNotNull(any("Charade")); assertNotNull("not known, so shown", any("Detour")); assertNotNull(any("Pitch One"));
        sit(ALEX);
        assertNull(any("Nosferatu")); assertNotNull(any("Gulliver")); assertNotNull(any("Charade")); assertNull(any("Detour")); assertNotNull("channels have no age", any("Pitch One"));
        // What was learned stays when the lists come again.
        sit(SAM);
        tv.updateNow(tv.services.get(0));
        until(() -> tv.status.over && tv.doing == null && tv.ready);
        sit(NOOR);
        assertNull(any("Nosferatu")); assertNotNull(any("Gulliver"));
    }

    @Test public void adultTitlesNeedTheAge() throws Exception {
        user(FOUR);
        Tv tv = app.tv;
        tv.keep("adult", true); tv.pin("4711"); tv.limited(); until(() -> tv.ready && any("Late Film") != null);
        limit(NOOR, "{\"age\":16}");
        sit(NOOR);
        assertNull(any("Late Film")); tv.unlocked = true; assertFalse(tv.db.open.yes()); assertFalse(tv.adults());
        sit(ALEX);
        assertNotNull(any("Late Film")); assertTrue(tv.adults());
        sit(MINA);
        assertNull(any("Late Film"));
    }

    // ---------------------------------------------------------------- how long

    @Test public void timeIsWorkedOut() throws Exception {
        user(FOUR);
        Tv tv = app.tv;
        java.util.Calendar c = java.util.Calendar.getInstance();
        c.set(2027, 0, 16, 15, 0, 0);
        long day = c.getTimeInMillis(), hour = 3600000L;
        limit(NOOR, "{\"minutes\":120}");
        Limits l = tv.limits(NOOR);
        assertEquals(120, l.left(tv, NOOR, day));
        for (int i = 0; i < 50; i++) Limits.watched(tv, NOOR, day);
        tv.db.keep("used|7|2027-01-16|another", new JSONObject().put("min", 40));
        assertEquals("all devices count", 30, l.left(tv, NOOR, day));
        assertEquals("tomorrow is another day", 120, l.left(tv, NOOR, day + 24 * hour));
        tv.db.keep("used|7|2027-01-16|another", new JSONObject().put("min", 100));
        assertEquals(0, l.left(tv, NOOR, day));
        l.give(tv, NOOR, day, 30);
        assertEquals("from now on, also when it had run over", 30, l.left(tv, NOOR, day));
        limit(ALEX, "{\"until\":\"20:30\"}");
        l = tv.limits(ALEX);
        assertEquals(330, l.left(tv, ALEX, day)); assertEquals(1, l.left(tv, ALEX, day + 5 * hour + 29 * 60000));
        assertEquals(0, l.left(tv, ALEX, day + 5 * hour + 30 * 60000)); assertEquals("after midnight", 0, l.left(tv, ALEX, day + 10 * hour)); assertEquals("before six", 0, l.left(tv, ALEX, day + 14 * hour + 59 * 60000));
        assertTrue("from six on", l.left(tv, ALEX, day + 15 * hour) > 0);
        l.give(tv, ALEX, day + 10 * hour, 30);
        assertEquals("one in the night, 30 more", 30, l.left(tv, ALEX, day + 10 * hour)); assertEquals(0, l.left(tv, ALEX, day + 10 * hour + 30 * 60000));
        assertTrue("the evening after is as always", l.left(tv, ALEX, day + 24 * hour) == 330);
        // Old days go.
        Limits.watched(tv, NOOR, day + 9 * 24 * hour);
        assertNull(tv.db.kept("used|7|2027-01-16|another"));
    }

    @Test public void theTimeIsOver() throws Exception {
        user(FOUR);
        Tv tv = app.tv;
        tv.pin("4711");
        limit(NOOR, "{\"minutes\":2}");
        sit(NOOR);
        boolean[] plays = {true};
        app.minutes.plays = () -> plays[0];
        for (int i = 0; i < 33; i++) ShadowLooper.idleMainLooper(2, TimeUnit.SECONDS);
        assertEquals(1, Limits.used(tv, NOOR, System.currentTimeMillis()));
        plays[0] = false;
        for (int i = 0; i < 90; i++) ShadowLooper.idleMainLooper(2, TimeUnit.SECONDS);
        assertEquals("a pause does not count", 1, Limits.used(tv, NOOR, System.currentTimeMillis())); assertTrue(app.screen() instanceof HomeScreen);
        plays[0] = true;
        for (int i = 0; i < 33; i++) ShadowLooper.idleMainLooper(2, TimeUnit.SECONDS);
        plays[0] = false;
        assertTrue(app.screen() instanceof TimeUpScreen); assertTrue(shows("That\u2019s it for today")); on("Someone else"); picture("admin-time-over");
        // Nothing goes round it: keys, the phone.
        press(KeyEvent.KEYCODE_GUIDE, KeyEvent.KEYCODE_SEARCH); assertTrue(app.screen() instanceof TimeUpScreen);
        // More needs the admin.
        press(RIGHT, OK); assertTrue(shows("Enter the admin\u2019s PIN")); picture("admin-time-pin");
        type("1111"); assertTrue(shows("Try again")); type("4711");
        assertTrue(app.screen() instanceof HomeScreen); assertEquals(NOOR, tv.who());
        assertEquals(30, tv.limits().left(tv, NOOR, System.currentTimeMillis()));
        // Somebody else: the admin's PIN is asked there too, though it was typed a moment ago.
        tv.db.keep("used|7|" + Limits.date(System.currentTimeMillis()) + "|x", new JSONObject().put("min", 300));
        app.tick(); idle(); assertTrue(app.screen() instanceof TimeUpScreen);
        press(OK); assertTrue(app.screen() instanceof WhoScreen); on("Noor");
        press(LEFT, OK); assertTrue(shows("Enter your PIN")); assertEquals(NOOR, tv.who()); press(BACK);
        press(RIGHT, OK); assertEquals("whoever still has time is not held up", NOOR, tv.who());
        assertTrue("the same person has none", app.screen() instanceof TimeUpScreen);
        press(OK, RIGHT, OK); assertTrue("somebody without limits, after somebody with", shows("Enter the admin\u2019s PIN")); type("4711"); until(() -> tv.ready && !tv.catalog.isEmpty());
        assertEquals(ALEX, tv.who()); assertTrue(app.screen() instanceof HomeScreen);
    }

    @Test public void theNoteBeforeTheEnd() throws Exception {
        user(FOUR);
        Tv tv = app.tv;
        limit(NOOR, "{\"minutes\":7}");
        sit(NOOR);
        boolean[] plays = {true};
        app.minutes.plays = () -> plays[0];
        app.playTitle(any("Harbour News")); idle(); assertTrue(app.screen() instanceof PlayerScreen);
        for (int i = 0; i < 33; i++) ShadowLooper.idleMainLooper(2, TimeUnit.SECONDS);
        assertFalse("not yet", shows("6 minutes left"));
        boolean said = false;
        for (int i = 0; i < 33; i++) { ShadowLooper.idleMainLooper(2, TimeUnit.SECONDS); if (!said && shows("5 minutes left")) { said = true; picture("admin-time-note"); } }
        plays[0] = false;
        assertTrue(said); assertTrue("it goes on", app.screen() instanceof PlayerScreen);
        ShadowLooper.idleMainLooper(20, TimeUnit.SECONDS); assertFalse("and is said once", shows("minutes left"));
        // Up and down stay among the channels that are left.
        limit(NOOR, "{\"groups\":{\"SID:0\":{\"mode\":\"not\",\"ids\":[\"2\"]}}}"); sit(NOOR);
        app.playTitle(any("Harbour News")); idle();
        java.util.Set<String> seen = new java.util.TreeSet<>();
        for (int i = 0; i < 2 * tv.catalog.channels.size(); i++) { press(KeyEvent.KEYCODE_CHANNEL_UP); ShadowLooper.idleMainLooper(1, TimeUnit.SECONDS); seen.add(engine().play.item.name); }
        assertTrue(seen.toString(), seen.size() > 3);
        for (String n : seen) assertFalse(n, n.contains("Pitch") || n.contains("Court"));
    }

    @Test public void noneMeansTheHiddenOnesToo() throws Exception {
        user(FOUR);
        Tv tv = app.tv;
        tv.pin("4711");
        app.go(new PickScreen(app, person(NOOR))); until(() -> shows("Sports"));
        press(RIGHT, OK); assertTrue(shows("Horror")); assertFalse("the adult group is locked", shows("Adult"));
        press(RIGHT, RIGHT, RIGHT); on("None"); press(OK);
        assertTrue(tv.limits(NOOR).groups.get(sid() + ":1").ids.contains("90"));
        tv.keep("adult", true); tv.limited();
        sit(NOOR);
        assertEquals(0, tv.catalog.movies.size()); assertNull(any("Late Film")); assertNotNull(any("Pitch One"));
    }

    // ---------------------------------------------------------------- nobody comes in without the PIN

    @Test public void thePinIsAskedOnEveryWayIn() throws Exception {
        user(FOUR);
        Tv tv = app.tv;
        tv.pin("4711"); tv.pin(ALEX, "2222"); sit(ALEX);
        // The app starts with the person of last time, also when nobody wants to be asked.
        tv.keep("askwho", false);
        until(() -> tv.db.kept("pin|8") != null && tv.db.kept("pin|0") != null);
        again();
        assertTrue(app.tv.locked()); assertTrue(app.screen() instanceof WhoScreen); on("Alex");
        assertEquals("nothing of theirs is made ready", -1, ((WhoScreen) app.screen()).ready());
        press(KeyEvent.KEYCODE_GUIDE, KeyEvent.KEYCODE_SEARCH, KeyEvent.KEYCODE_CHANNEL_UP); assertTrue(app.screen() instanceof WhoScreen);
        // Whatever wants a page gets the question.
        Runnable[] ways = {app::showHome, app::goHome, app::showChannels, () -> app.showBrowse(Item.MOVIE), app::showHistory, app::showMyList, () -> app.showSettings(null), app::showSearch, app::showRecordings, app::showSites, app::showWebsites, () -> app.go(new PeopleScreen(app, null)), () -> app.enter("example.org", false),
                () -> app.openTitle(any("Charade")), () -> app.playTitle(any("Charade"))};
        until(() -> app.tv.ready);
        for (int i = 0; i < ways.length; i++) { ways[i].run(); idle(); assertTrue("way " + i, app.screen() instanceof WhoScreen); assertTrue(app.tv.locked()); }
        press(OK); assertTrue(shows("Enter your PIN")); picture("admin-pin");
        type("4711"); assertTrue("not with somebody else's", shows("Try again")); assertTrue(app.tv.locked());
        type("2222"); assertTrue(app.screen() instanceof HomeScreen); assertEquals(ALEX, app.tv.who()); assertFalse(app.tv.locked());
        // The small picture in the menu.
        app.go(new WhoScreen(app, false)); idle(); on("Alex");
        press(LEFT, OK); assertEquals("Noor has none", NOOR, app.tv.who());
        app.go(new WhoScreen(app, false)); idle();
        press(RIGHT, OK); assertTrue(shows("Enter your PIN")); assertEquals(NOOR, app.tv.who()); press(BACK, LEFT, LEFT, OK); assertTrue(shows("Enter your PIN")); type("2222"); assertEquals(NOOR, app.tv.who()); type("4711");
        assertEquals(SAM, app.tv.who()); assertTrue(app.tv.isAdmin());
        // Left alone and picked up again.
        this.tv.pause().stop(); idle(); this.tv.start().resume(); idle();
        assertTrue(app.screen() instanceof WhoScreen); assertTrue(app.tv.locked());
        press(BACK); assertTrue(app.isFinishing());
    }

    @Test public void thePhoneIsNoWayRound() throws Exception {
        user(FOUR);
        Tv tv = app.tv;
        tv.pin("4711");
        String pass = remote();
        assertTrue(phone(pass, "/home", "{}").contains("channels"));
        tv.leave(); app.showHome(); idle();
        assertTrue(app.screen() instanceof WhoScreen);
        assertFalse(phone(pass, "/home", "{}").contains("channels")); assertFalse(phone(pass, "/find", "{\"q\":\"charade\"}").contains("Charade"));
        for (String w : new String[]{"{\"what\":\"go\",\"to\":\"movies\"}", "{\"what\":\"continue\"}", "{\"what\":\"lastchannel\"}", "{\"what\":\"site\",\"url\":\"example.org\"}"}) { phone(pass, "/do", w); assertTrue(w, app.screen() instanceof WhoScreen); }
        // Somebody who is not the admin does not change the services from there.
        sit(NOOR);
        assertTrue(phone(pass, "/do", "{\"what\":\"ways\",\"more\":\"tv2.example.com:8080\"}").contains("Only the admin"));
        assertTrue(phone(pass, "/do", "{\"what\":\"update\"}").contains("Only the admin"));
        assertEquals(1, Ways.all(tv.services.get(0)).size());
    }

    @Test public void theOldPinIsTheAdmins() throws Exception {
        // As the version before kept it: one PIN for the TV.
        String salt = "abc", hash = android.util.Base64.encodeToString(java.security.MessageDigest.getInstance("SHA-256").digest((salt + "4711").getBytes()), android.util.Base64.NO_WRAP);
        prefs("tv").edit().putString("salt", salt).putString("pin", hash).putString("who", "7").commit();
        user(FOUR);
        Tv tv = app.tv;
        assertTrue(tv.hasPin()); assertTrue(tv.hasPin(SAM)); assertFalse(tv.hasPin(NOOR));
        assertFalse(tv.pinIs("4712")); assertNull(tv.db.kept("pin|0")); assertTrue(tv.pinIs("4711"));
        until(() -> tv.db.kept("pin|0") != null);
        JSONObject r = tv.db.kept("pin|0");
        assertTrue(r.getString("salt").matches("[0-9a-f]{32}")); assertTrue(r.getString("hash").matches("[0-9a-f]{64}"));
        assertEquals(Records.pin("4711", r.getString("salt")), r.getString("hash"));
        assertTrue(tv.pinIs("4711")); assertFalse(tv.pinIs("1111"));
        // One that was chosen on another device.
        String s = "00112233445566778899aabbccddeeff";
        tv.db.keep("pin|0", new JSONObject().put("salt", s).put("hash", Records.pin("8080", s)));
        assertFalse(Pins.quick(tv, SAM)); assertFalse(tv.pinIs("4711")); assertTrue(tv.pinIs("8080")); assertTrue(Pins.quick(tv, SAM));
        tv.db.keep("pin|0", null); assertFalse(tv.hasPin());
    }

    // ---------------------------------------------------------------- the pages

    @Test public void thePeoplePage() throws Exception {
        user(FOUR);
        Tv tv = app.tv;
        app.showSettings("People and PIN"); idle();
        press(RIGHT); on("People"); press(OK);
        assertTrue(app.screen() instanceof PeopleScreen); on("Sam"); assertTrue(shows("Admin")); assertFalse("the admin is never removed or limited", shows("Time"));
        press(DOWN); on("Noor"); assertTrue(shows("What Noor sees")); assertTrue(shows("Everything"));
        press(DOWN, DOWN); on("Mina"); assertTrue("a child starts with these", shows("Up to 12"));
        picture("admin-people");
        press(UP, UP); on("Noor"); press(RIGHT); on("TV services");
        // The first limit asks for a PIN; without one there is no limit.
        to("Age"); press(OK); until(() -> shows("Up to 16")); picture("admin-age"); to("Up to 12"); press(OK);
        assertTrue(shows("Choose your PIN")); press(BACK); assertFalse(tv.limits(NOOR).any()); on("Age");
        press(OK); until(() -> shows("Up to 16")); to("Up to 12"); press(OK); type("4711"); type("4711");
        assertEquals(12, tv.limits(NOOR).age); assertTrue(tv.hasPin()); assertTrue(app.screen() instanceof PeopleScreen); on("Age");
        // From then on it does not ask.
        press(DOWN, OK); assertTrue(shows("No end")); press(DOWN); picture("admin-time"); 
        press(BACK); on("Time"); to("Recording"); press(OK); on("Recording, off"); assertFalse(tv.limits(NOOR).record);
        press(DOWN, OK); on("May change settings, off");
        picture("admin-person");
        press(LEFT); on("Noor"); press(LEFT); assertTrue(((Page) app.screen()).menu.hasFocus());
    }

    @Test public void whatSomebodySees() throws Exception {
        user(FOUR);
        Tv tv = app.tv;
        tv.pin("4711");
        app.go(new PickScreen(app, person(NOOR))); until(() -> shows("Sports"));
        on("Channels"); picture("admin-pick-first");
        press(RIGHT); on("Movies"); assertFalse("not in passing", shows("Horror")); press(OK); assertTrue(shows("Horror")); press(DOWN); assertTrue(label(focus()), label(focus()).endsWith(", on"));
        String first = label(focus()).replace(", on", "");
        press(OK); on(first + ", off"); assertTrue(tv.limits(NOOR).groups.containsKey(sid() + ":1")); picture("admin-pick");
        press(OK); on(first + ", on"); assertFalse("as if nothing had been", tv.limits(NOOR).any());
        press(OK); to("New groups"); on("New groups, on"); press(OK); on("New groups, off"); assertTrue(shows("Hidden until you allow them")); picture("admin-pick-new");
        Limits.Group g = tv.limits(NOOR).groups.get(sid() + ":1");
        assertTrue(g.only); assertFalse(g.ids.isEmpty());
        int seen = g.ids.size();
        press(OK); on("New groups, on"); g = tv.limits(NOOR).groups.get(sid() + ":1"); assertFalse(g.only); assertEquals("what was hidden stays so", 1, g.ids.size());
        way(UP, "Movies");
        press(RIGHT, RIGHT, RIGHT); on("None"); assertTrue("still the movies", shows("Horror"));
        press(OK); g = tv.limits(NOOR).groups.get(sid() + ":1"); assertEquals(seen + 1, g.ids.size());
        press(LEFT); on("All"); press(OK); assertFalse(tv.limits(NOOR).any());
        press(BACK);
    }

    @Test public void asSomebodyElse() throws Exception {
        user(FOUR);
        Tv tv = app.tv;
        tv.pin("4711");
        limit(NOOR, "{\"groups\":{\"SID:1\":{\"mode\":\"not\",\"ids\":[\"23\",\"52\"]}},\"minutes\":1}");
        app.go(new PeopleScreen(app, person(NOOR))); idle(); press(RIGHT, UP);
        way(LEFT, "See it as");
        on("See it as Noor"); press(OK);
        until(() -> tv.ready && !tv.catalog.isEmpty());
        assertEquals(NOOR, tv.who()); assertFalse(tv.isAdmin()); assertNull(any("Nosferatu")); assertTrue(app.screen() instanceof HomeScreen);
        String last = tv.set("last", "");
        watched(NOOR, any("Charade").key(), "Charade", Item.MOVIE); tv.db.put(NOOR, TvDb.MINE, any("Charade").key(), "Charade", null, true); tv.keep("last", "x");
        app.minutes.plays = () -> true;
        for (int i = 0; i < 80; i++) ShadowLooper.idleMainLooper(2, TimeUnit.SECONDS);
        assertTrue(app.screen() instanceof HomeScreen);
        press(BACK); if (app.screen() instanceof HomeScreen) press(BACK);
        assertTrue(app.screen() instanceof PeopleScreen); on("Noor"); assertEquals(SAM, tv.who()); assertTrue(tv.isAdmin()); assertFalse(tv.locked());
        until(() -> tv.ready && any("Nosferatu") != null);
        assertEquals(0, tv.db.recent(NOOR, 9).size()); assertEquals(0, tv.db.saved(NOOR, null).size()); assertEquals(last, tv.set("last", "")); assertEquals(0, Limits.used(tv, NOOR, System.currentTimeMillis()));
    }

    @Test public void onlyTheAdminDecides() throws Exception {
        user(FOUR);
        Tv tv = app.tv;
        tv.pin("4711");
        app.showSettings(null); idle();
        for (String s : new String[]{"TV services", "Your devices", "People and PIN", "Backup"}) assertTrue(s, shows(s));
        sit(NOOR); app.showSettings("TV services"); idle();
        for (String s : new String[]{"TV services", "Your devices", "People", "Backup"}) assertFalse(s, shows(s));
        assertTrue(shows("Player")); assertTrue(shows("Look")); picture("admin-settings-other");
        sit(MINA); app.showSettings(null); idle();
        for (String s : new String[]{"TV services", "Your devices", "People", "Backup", "Player", "Remote", "Opening animation"}) assertFalse(s, shows(s));
        assertTrue(shows("Look")); assertTrue(shows("Subtitles")); assertTrue(shows("Your name and picture")); picture("admin-settings-child");
        assertFalse(tv.limits().record);
        // People are changed by the admin alone.
        app.go(new WhoScreen(app, false)); idle(); press(DOWN); on("Change people"); press(OK); assertTrue(shows("Enter the admin\u2019s PIN")); press(BACK);
        // Handing it over.
        sit(SAM);
        app.go(new PeopleScreen(app, person(NOOR))); idle(); press(RIGHT, UP);
        way(label(focus()).startsWith("Remove") ? LEFT : RIGHT, "Make admin");
        press(OK); to("Make Noor"); press(OK); type("4711"); assertTrue(shows("A PIN for Noor")); type("5555"); type("5555");
        assertEquals(NOOR, tv.admin()); assertFalse(tv.isAdmin()); assertTrue(tv.pinIs("5555")); assertFalse(tv.pinIs("4711")); assertTrue("Sam keeps theirs", Pins.is(tv, SAM, "4711"));
        tv.remove(person(NOOR)); assertEquals("never without an admin", 4, tv.people().size());
    }

    @Test public void oldDataOpensUnchanged() throws Exception {
        Context c = RuntimeEnvironment.getApplication();
        user(FOUR);
        app.tv.keep("who", 7);
        watched(NOOR, any("Charade").key(), "Charade", Item.MOVIE);
        int all = app.tv.catalog.size();
        end(); Tv.reset();
        // As the version before had it: no age, nothing kept.
        try (android.database.sqlite.SQLiteDatabase d = android.database.sqlite.SQLiteDatabase.openDatabase(c.getDatabasePath("tv.db").getPath(), null, 0)) { d.execSQL("DROP TABLE kept"); d.execSQL("CREATE TABLE i2 AS SELECT id,service,kind,xid,name,cat,icon,year,rating,added,lang,quality,adult,num,archive,epg,genres,ext,url,about,extra,season,tag FROM item"); d.execSQL("DROP TABLE item"); d.execSQL("ALTER TABLE i2 RENAME TO item"); d.setVersion(7); }
        android.content.SharedPreferences.Editor e = prefs("tv").edit();
        for (String k : prefs("tv").getAll().keySet()) if (k.startsWith("child:")) e.remove(k);
        e.commit();
        open(); until(() -> app.tv.ready && !app.tv.catalog.isEmpty());
        assertEquals(NOOR, app.tv.who()); assertEquals(all, app.tv.catalog.size()); assertEquals(1, app.tv.db.recent(NOOR, 5).size());
        assertEquals(SAM, app.tv.admin()); assertFalse(app.tv.locked());
        for (int who : new int[]{SAM, NOOR, ALEX}) assertFalse(app.tv.limits(who).any());
        Limits l = app.tv.limits(MINA);
        assertEquals(12, l.age); assertFalse(l.record); assertFalse(l.settings);
        // Once: what the admin takes away stays away.
        new Limits().save(app.tv, MINA);
        again(); assertFalse(app.tv.limits(MINA).any());
    }

    /** 60,000 titles: the condition is part of the question, so a limited person waits no longer. */
    @Test public void quickWithManyTitles() throws Exception {
        prefs("tv").edit().putString("people", FOUR).commit();
        open();
        app.tv.add(TvTest.service("big", "x"), (x, why) -> { });
        until(() -> app.tv.ready && app.tv.doing == null && app.tv.catalog.movies.size() > 1000 && app.tv.status.over);
        limit(NOOR, "{\"age\":12,\"groups\":{\"SID:1\":{\"mode\":\"not\",\"ids\":[\"23\",\"52\"]},\"SID:0\":{\"mode\":\"only\",\"ids\":[\"1\",\"4\"]}}}");
        long[] t = new long[4];
        for (int i = 0; i < 4; i++) { long a = System.nanoTime(); new Catalog(app.tv.db, true, true, false, null, i % 2 == 0 ? new Limits() : app.tv.limits(NOOR)); t[i] = (System.nanoTime() - a) / 1000000; }
        System.out.println("BIG all " + t[0] + " " + t[2] + " ms, limited " + t[1] + " " + t[3] + " ms");
        assertTrue(t[2] + " and " + t[3], t[3] < t[2] * 1.5 + 100);
    }

    @Test public void aFirstStartWithoutAnybody() {
        prefs("tv").edit().clear().putString("intro", "false").commit();
        open();
        assertTrue(app.screen() instanceof WelcomeScreen);
        assertTrue(app.tv.isAdmin()); assertFalse(app.tv.hasPin()); assertFalse(app.tv.locked());
        assertFalse(app.tv.limits().any());
    }
}
