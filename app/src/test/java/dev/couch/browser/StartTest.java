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

/** The start of the app: the first time, "Who's watching?", people and their pictures. Everything with the keys of the remote. */
@RunWith(RobolectricTestRunner.class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = 30, qualifiers = "w960dp-h540dp-land-xhdpi")
public class StartTest {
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
    private void again() throws Exception {
        Tv before = app.tv;
        end();
        // Nothing of a closed app goes on. Here its loading would, and hold the database while the next one writes.
        Status s = before.status;
        if (s != null && !s.over) {
            s.halt();
            for (int i = 0; i < 400 && !s.over; i++) { Thread.sleep(25); ShadowLooper.idleMainLooper(25, TimeUnit.MILLISECONDS); }
            assertTrue("the closed one has ended", s.over);
            prefs("tv").edit().remove("held:" + s.id).commit();           // cut off, not stopped by somebody
        }
        Tv.reset();
        open();
    }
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
        prefs("tv").edit().putString("people", people.replace("FACE", kept(9))).commit();
        open();
        app.tv.add(TvTest.service("test", "x"), (x, why) -> { });
        until(() -> app.tv.ready && app.tv.doing == null && !app.tv.catalog.movies.isEmpty() && app.tv.status.over);
    }
    private static final String THREE = "[{\"id\":0,\"name\":\"Sam\",\"tone\":-14714278,\"kids\":false},{\"id\":1,\"name\":\"Noor\",\"tone\":-8765488,\"kids\":false,\"later\":7},{\"id\":1804289383,\"name\":\"Kids\",\"tone\":-5036998,\"kids\":true,\"face\":\"FACE\"}]";
    /** The pictures by their place, since the set may change. */
    private static String face(int n) { return Faces.names().get(n); }
    private static String called(int n) { return face(n).substring(0, 1).toUpperCase(java.util.Locale.ROOT) + face(n).substring(1); }
    private static String kept(int n) { Faces.start(RuntimeEnvironment.getApplication()); return face(n); }
    private WhoScreen who() { return (WhoScreen) app.screen(); }
    private void watched(int who, String title) { TvDb.Watched w = new TvDb.Watched(); Item t = null; for (Item x : app.tv.catalog.movies) if (x.name.equals(title)) t = x; w.key = t.key(); w.title = title; w.sub = ""; w.kind = Item.MOVIE; w.pos = 900; w.len = 5000; w.time = System.currentTimeMillis(); app.tv.db.watch(who, w); }

    // ---------------------------------------------------------------- pictures and numbers

    @Test public void thePictures() throws Exception {
        Context c = RuntimeEnvironment.getApplication();
        String kept = new String(java.nio.file.Files.readAllBytes(new File("src/main/assets/faces.json").toPath()), "UTF-8");
        JSONArray a = new JSONObject(kept).getJSONArray("faces"), t = new JSONObject(kept).getJSONArray("colors");
        assertEquals("the copy is the one in design/brand", new String(java.nio.file.Files.readAllBytes(new File("../design/brand/faces.json").toPath()), "UTF-8"), kept);
        Tv.get(c);
        assertEquals(Faces.names().size(), a.length()); assertEquals(Faces.colours().size(), t.length());
        Set<Integer> looks = new HashSet<>();
        for (int k = 0; k < t.length(); k++) for (int i = 0; i < a.length(); i++) {
            assertEquals("the same order everywhere", Faces.names().get(i), a.getJSONObject(i).getString("name"));
            Bitmap b = Faces.get(Faces.names().get(i), Faces.colours().get(k), 100);
            assertEquals("a circle", 0, b.getPixel(12, 12));
            assertEquals("in the person's colour", android.graphics.Color.parseColor(t.getJSONObject(k).getJSONArray("tones").getString(0)), b.getPixel(3, 50));
            int[] p = new int[10000];
            b.getPixels(p, 0, 100, 0, 0, 100, 100);
            looks.add(java.util.Arrays.hashCode(p));
        }
        assertEquals("all different", a.length() * t.length(), looks.size());
        assertSame("drawn once", Faces.get(face(0), "Blue", 200), Faces.get(face(0), "Blue", 200));
        prefs("tv").edit().putString("people", "[{\"id\":3,\"name\":\"Alex\",\"tone\":1,\"kids\":false,\"face\":\"dragon\",\"color\":\"Gold\"}]").commit();
        Tv.reset();
        Tv x = Tv.get(c);
        assertEquals("by the number", face(3) + " " + Faces.colours().get(3), x.people().get(0).face + " " + x.people().get(0).color);
        assertEquals("the first that nobody has", Faces.colours().get(0), x.add("Noor", face(7), false).color);
        assertEquals(Faces.colours().get(1), x.add("Kim", face(7), false).color);
        assertTrue("and the newer app keeps what it had", x.set("people", "").contains("dragon") && x.set("people", "").contains("Gold"));
        for (int id : new int[]{0, 1, 13, Integer.MAX_VALUE, -5}) assertTrue(Faces.names().contains(Faces.of(id)));
    }

    /** Two devices must never give the same number to different people, so no number follows from the ones there are. */
    @Test public void aNewPersonGetsARandomNumber() {
        Tv t = Tv.get(RuntimeEnvironment.getApplication());
        assertEquals("the first one of all", 0, t.people().get(0).id);
        Set<Integer> had = new HashSet<>();
        int large = 0;
        for (int i = 0; i < 200; i++) { int n = t.newWho(); assertTrue(n >= 1); had.add(n); if (n > 1000000) large++; }
        assertTrue(had.size() > 198 && large > 190);
        Tv.Person p = t.add("Noor", face(7), false);
        assertEquals(p.id, t.people().get(1).id);
        t.become(p);
        assertEquals(p.id, t.who());
        assertEquals("Noor", t.me().name);
        t.addList("Evening");
        t.db.put(t.who(), "Evening", "1:1:5", "x", "", true);
        assertEquals(java.util.Collections.singletonList("Evening"), t.lists());
        t.become(t.people().get(0));
        assertTrue(t.lists().isEmpty());
    }

    // ---------------------------------------------------------------- whoever had the app before

    @Test public void whoeverHadTheAppKeepsEverything() throws Exception {
        user(THREE);
        watched(0, "Metropolis"); watched(1, "The General");
        app.tv.db.put(1, TvDb.MINE, app.tv.catalog.movies.get(0).key(), "x", "", true);
        app.tv.keep("searches:1", "\nlamp"); app.tv.keep("who", 1);
        app.tv.prefs.edit().remove("start").remove("metwho").commit();       // as before the update
        again();
        assertTrue("asked, since there are three", app.screen() instanceof WhoScreen);
        on("Noor");
        List<Tv.Person> l = app.tv.people();
        assertEquals(face(0) + " " + face(1) + " " + face(9), l.get(0).face + " " + l.get(1).face + " " + l.get(2).face);
        assertEquals(-8765488, l.get(1).tone);
        press(RIGHT, RIGHT, LEFT, LEFT); on("Noor");
        press(DOWN); on("Change people"); press(OK); assertTrue(shows("Who do you want to change?")); on("Noor");
        press(OK); assertTrue(shows("Change Noor"));
        press(DOWN); on("Blue"); press(RIGHT); on("Sky"); press(DOWN); on(called(1)); press(RIGHT, RIGHT, RIGHT); on(called(4)); press(OK);
        press(DOWN, DOWN); on("For a child, off");
        press(DOWN); on("Save"); press(OK);
        on("Noor"); assertTrue("goes on changing", shows("Who do you want to change?"));
        press(BACK); assertTrue(shows("Who\u2019s watching?"));
        JSONObject o = new JSONArray(app.tv.set("people", "")).getJSONObject(1);
        assertEquals(face(4) + " Sky Noor -8765488 7 1", o.getString("face") + " " + o.getString("color") + " " + o.getString("name") + " " + o.getInt("tone") + " " + o.getInt("later") + " " + o.getInt("id"));
        assertEquals("Sam", app.tv.people().get(0).name);
        assertEquals(1, app.tv.db.saved(1, TvDb.MINE).size());
        assertEquals("The General", app.tv.db.recent(1, 5).get(0).title);
        assertEquals("\nlamp", app.tv.set("searches:1", ""));
    }

    @Test public void onceForSomebodyAlone() throws Exception {
        prefs("tv").edit().putString("start", "").commit();
        user("");
        app.tv.prefs.edit().remove("people").remove("start").remove("metwho").commit();
        again();
        assertTrue("so that people are found", app.screen() instanceof WhoScreen); on("Me");
        picture("start-alone");
        press(RIGHT); on("Add"); press(RIGHT); on("Add"); press(LEFT, OK);
        assertTrue(app.screen() instanceof HomeScreen);
        again();
        assertTrue("and then never again", app.screen() instanceof HomeScreen);
    }

    @Test public void theChoiceFromBeforeStays() throws Exception {
        user(THREE);
        app.tv.keep("askwho", false);
        again();
        assertTrue(app.screen() instanceof HomeScreen);
        app.showSettings("People and PIN"); idle();
        press(RIGHT); on("People"); picture("start-settings");
        press(DOWN); on("Who\u2019s watching"); press(DOWN); on("Ask who\u2019s watching at the start, off"); press(OK);
        again();
        assertTrue(app.screen() instanceof WhoScreen);
    }

    // ---------------------------------------------------------------- who's watching

    @Test public void oneOkGoesOnAndHomeIsReady() throws Exception {
        user(THREE);
        watched(0, "Metropolis"); watched(1, "The General");
        app.tv.keep("who", 0);
        again();
        on("Sam");
        until(() -> app.tv.ready && who().ready() == 0);
        press(RIGHT); on("Noor");
        until(() -> who().ready() == 1);
        assertEquals("only looked at", 0, app.tv.who());
        picture("start-who");
        View was = app.screen();
        ViewGroup root = (ViewGroup) was.getParent();
        assertTrue(root.getChildAt(root.indexOfChild(was) - 1) instanceof HomeScreen);
        // The press itself puts Home on the screen, whole, under the page that fades.
        app.dispatchKeyEvent(new KeyEvent(KeyEvent.ACTION_DOWN, OK)); app.dispatchKeyEvent(new KeyEvent(KeyEvent.ACTION_UP, OK));
        assertTrue(app.screen() instanceof HomeScreen);
        assertEquals(View.VISIBLE, app.screen().getVisibility());
        assertTrue("still over it", was.getParent() == root && root.indexOfChild(was) > root.indexOfChild(app.screen()));
        assertTrue(shows("The General"));
        ShadowLooper.idleMainLooper(180, TimeUnit.MILLISECONDS);
        picture("start-comes-in");
        idle();
        assertNull("gone", was.getParent());
        assertEquals(1, app.tv.who());
        assertTrue(shows("The General")); assertFalse(shows("Metropolis"));
        assertNotNull(focus());
        picture("start-home");
        // From the menu, and back.
        for (int i = 0; i < 6 && !app.menuOpen; i++) press(LEFT);
        for (int i = 0; i < 12 && !label(focus()).equals("Noor"); i++) press(DOWN);
        on("Noor"); picture("start-menu");
        press(OK); on("Noor"); assertTrue(app.screen() instanceof WhoScreen);
        press(BACK); assertTrue(app.screen() instanceof HomeScreen);
        app.go(new WhoScreen(app, false)); idle(); press(LEFT, OK); assertEquals(0, app.tv.who()); assertTrue(shows("Metropolis"));
    }

    @Test public void quickFingers() throws Exception {
        user(THREE);
        again();
        // Before anything was made ready, and twice.
        app.dispatchKeyEvent(new KeyEvent(KeyEvent.ACTION_DOWN, OK)); app.dispatchKeyEvent(new KeyEvent(KeyEvent.ACTION_UP, OK));
        app.dispatchKeyEvent(new KeyEvent(KeyEvent.ACTION_DOWN, BACK)); app.dispatchKeyEvent(new KeyEvent(KeyEvent.ACTION_UP, BACK));
        idle();
        assertTrue(app.screen() instanceof HomeScreen); assertFalse(app.isFinishing()); assertNotNull(focus());
        again();
        press(KeyEvent.KEYCODE_GUIDE, KeyEvent.KEYCODE_SEARCH); assertTrue("no way round the question", app.screen() instanceof WhoScreen);
        press(BACK); assertTrue("nothing is before it", app.isFinishing());
    }

    @Test public void thePinGuardsLeavingAChild() throws Exception {
        user(THREE);
        app.tv.pin("4711"); app.tv.keep("who", 1804289383);
        again();
        on("Kids");
        press(LEFT, LEFT); on("Sam"); press(OK);
        assertTrue(shows("Enter your PIN")); picture("start-pin");
        press(KeyEvent.KEYCODE_1, KeyEvent.KEYCODE_1, KeyEvent.KEYCODE_1, KeyEvent.KEYCODE_1);
        assertTrue(shows("Try again")); assertEquals(1804289383, app.tv.who());
        press(BACK); on("Sam"); assertTrue(app.screen() instanceof WhoScreen);
        press(OK);
        press(RIGHT, RIGHT, RIGHT); on("4"); press(OK, KeyEvent.KEYCODE_7, KeyEvent.KEYCODE_1, KeyEvent.KEYCODE_1);
        assertEquals(0, app.tv.who()); assertTrue(app.screen() instanceof HomeScreen);
        // Going to the child needs none, and neither does staying a grown-up.
        app.go(new WhoScreen(app, false)); idle(); press(RIGHT, RIGHT, OK);
        assertEquals(1804289383, app.tv.who()); assertTrue(app.screen() instanceof HomeScreen);
        // A child cannot turn itself into a grown-up.
        app.go(new WhoScreen(app, false)); idle(); press(MENU);
        assertTrue(shows("Change Kids"));
        press(DOWN); while (!label(focus()).startsWith("For a child")) press(DOWN);
        press(OK, DOWN); on("Save"); press(OK);
        assertTrue(shows("Enter your PIN")); assertTrue(app.tv.me().kids);
    }

    @Test public void addingAndRemoving() throws Exception {
        user(THREE);
        app.tv.keep("who", 0);
        again();
        press(RIGHT, RIGHT, RIGHT); on("Add"); press(OK);
        assertTrue(shows("Who is it?")); on("Name");
        ((EditText) focus()).setText("Alex");
        press(DOWN); on("Sky");                                   // the first colour and the first picture that nobody has
        press(DOWN); on(called(2));
        picture("start-add");
        press(UP, UP); on("Name"); press(DOWN, DOWN, DOWN, DOWN); on("For a child, off"); press(UP); on(called(2));
        press(DOWN, DOWN, DOWN); on("Add"); press(OK);
        on("Alex");
        Tv.Person alex = app.tv.people().get(3);
        assertEquals(face(2) + " Sky", alex.face + " " + alex.color); assertTrue(alex.id > 3);
        watched(alex.id, "Metropolis");
        press(MENU); assertTrue(shows("Change Alex"));
        while (!label(focus()).equals("Save")) press(DOWN);
        press(RIGHT); on("Remove"); press(OK); assertNotNull(app.panel()); on("Keep"); press(DOWN, OK);
        assertEquals(3, app.tv.people().size());
        assertTrue(app.tv.db.recent(alex.id, 5).isEmpty());
        assertTrue(app.screen() instanceof WhoScreen); on("Sam");
        for (String n : new String[]{"A", "B", "C"}) app.tv.add(n, face(3), false);
        app.go(new WhoScreen(app, false)); idle(); picture("start-six");
        for (int i = 0; i < 8; i++) press(RIGHT);
        on("Add"); press(LEFT); on("C");                            // there is always room for one more
    }

    @Test public void askedAgainAfterHalfAnHour() throws Exception {
        user(THREE);
        app.goHome(); idle();
        for (int[] c : new int[][]{{29, 0}, {31, 1}}) {
            tv.pause().stop();
            app.tv.keep("left", System.currentTimeMillis() - c[0] * 60000L);
            tv.start().resume(); idle();
            assertEquals(c[0] + " minutes", c[1] == 1, app.screen() instanceof WhoScreen);
        }
        press(BACK); assertTrue("back to where it was", app.screen() instanceof HomeScreen);
        app.watch(Play.of(app.tv, app.tv.catalog.movies.get(0)), 0); idle();
        tv.pause().stop();
        app.tv.keep("left", System.currentTimeMillis() - 3 * 3600000L);
        tv.start().resume(); idle();
        assertTrue("never over a film", app.screen() instanceof PlayerScreen);
    }

    // ---------------------------------------------------------------- the first time

    private void login() { app.tv.add(TvTest.service("test", "x"), (x, why) -> { }); }

    /** The account, then the service, then Home while the lists load. */
    @Test public void theFirstTime() throws Exception {
        open();
        on("Get started"); assertTrue(shows("Everything you watch"));
        Thread.sleep(500); for (int i = 0; i < 4; i++) idle(); picture("start-welcome");
        press(LEFT, UP, DOWN); on("Get started");
        press(RIGHT); on("Sign in to my home"); press(RIGHT); on("Sign in to my home");
        press(OK); assertFalse(app.screen() instanceof WelcomeScreen); press(BACK); on("Sign in to my home");
        press(LEFT, OK); assertTrue(app.screen() instanceof PersonScreen);
        press(BACK); on("Get started"); press(OK);
        on("Name"); assertTrue(shows("Create your account")); assertFalse("nothing loads yet", shows("Loading"));
        press(DOWN); on("Purple"); press(LEFT); on("Purple");
        for (int i = 0; i < 12; i++) press(RIGHT);
        on("Berry"); press(LEFT); on("Pink"); picture("start-colour");
        press(DOWN); on(called(0)); press(RIGHT, RIGHT, RIGHT, RIGHT, OK); on(called(4));
        press(DOWN, DOWN, DOWN); on("Continue"); press(RIGHT); on("Continue"); press(OK);
        on("Name"); assertTrue("it needs a name", shows("Type your name")); picture("start-name");
        ((EditText) focus()).setText("Noor"); ((EditText) focus()).setSelection(4);
        press(RIGHT); on("Password, optional"); press(LEFT); on("Name"); press(RIGHT); ((EditText) focus()).setText("short"); ((EditText) focus()).setSelection(5);
        press(RIGHT); on("Show the password"); press(OK); on("Hide the password"); press(LEFT); on("Password, optional");
        press(DOWN, DOWN, DOWN, DOWN, DOWN); on("Continue"); press(OK);
        on("Password, optional"); assertTrue(shows("At least 6 characters, or none")); picture("start-person");
        ((EditText) focus()).setText("correct horse"); assertFalse(app.tv.set("draft", "").contains("horse"));
        press(DOWN, DOWN, DOWN, DOWN, DOWN); on("Continue"); press(OK);
        assertTrue("then what to watch", app.screen() instanceof Sources);
        Tv.Person me = app.tv.me();
        assertEquals("0 Noor Pink " + face(4), me.id + " " + me.name + " " + me.color + " " + me.face);
        until(() -> "Noor".equals(app.tv.home.logins().get(0)));
        press(BACK); on("Get started"); press(OK); assertTrue("the account is not asked twice", app.screen() instanceof Sources);
        slow(3);
        try {
            login();
            until(() -> app.screen() instanceof HomeScreen);
            assertTrue("Home at once, while the lists load", !app.tv.status.over && app.tv.catalog.size() == 0);
            assertTrue(app.tv.set("start", "").equals(Start.DONE)); picture("start-home");
            until(() -> app.tv.catalog.size() > 0);
            assertFalse("the first titles are enough", app.tv.status.over);
        } finally { slow(0); }
        until(() -> app.tv.status.over);
        assertTrue(app.screen() instanceof HomeScreen); assertNotNull(focus());
        assertFalse(app.tv.locked());
        assertTrue(app.tv.catalog.movies.size() > 0);
        again();
        assertTrue("alone, and already known", app.screen() instanceof HomeScreen);
    }

    /** A name is enough. */
    @Test public void anAccountWithoutAPassword() throws Exception {
        open(); press(OK);
        ((EditText) focus()).setText("Noor");
        press(DOWN, DOWN, DOWN, DOWN, DOWN); on("Continue"); press(OK);
        assertTrue(app.screen() instanceof Sources); assertEquals("Noor", app.tv.me().name);
        login(); until(() -> app.screen() instanceof HomeScreen && app.tv.status.over);
        assertTrue(app.tv.home.logins().isEmpty());
    }

    @Test public void goesOnWhereItWasLeft() throws Exception {
        open(); press(OK);
        ((EditText) focus()).setText("Alex"); press(DOWN, RIGHT, DOWN, RIGHT, OK, DOWN, DOWN, OK); on("For a child, on");
        again();
        assertTrue("at the account", app.screen() instanceof PersonScreen);
        assertTrue(shows("Alex")); on("Continue"); press(UP); on("For a child, on"); press(UP); on(called(1)); press(UP); on("Blue");
        press(BACK); on("Get started"); press(OK); assertTrue(shows("Alex")); on("Continue"); press(OK);
        assertTrue(app.screen() instanceof Sources);
        again();
        assertTrue("at what to watch", app.screen() instanceof Sources); press(BACK); on("Get started"); press(OK); assertTrue(app.screen() instanceof Sources);
        slow(2);
        try {
            login();
            until(() -> app.screen() instanceof HomeScreen);
            again();
            assertTrue("the login is not asked twice", app.screen() instanceof HomeScreen); assertEquals(1, app.tv.services.size());
        } finally { slow(0); }
        until(() -> app.tv.catalog.size() > 0);
        assertTrue(app.tv.me().kids && app.tv.me().name.equals("Alex"));
    }

    /** Whoever was in the middle of it before the account came first: the service is there, and only the name is missing. */
    @Test public void theServiceBeforeTheName() throws Exception {
        prefs("tv").edit().putString("start", "add").commit();
        open(); assertTrue(app.screen() instanceof Sources);
        slow(2);
        try {
            login();
            until(() -> app.screen() instanceof PersonScreen);
            again();
            assertTrue(app.screen() instanceof PersonScreen); on("Name"); ((EditText) focus()).setText("Alex");
            press(DOWN, DOWN, DOWN, DOWN, DOWN); on("Start watching"); press(OK);
            if (app.screen() instanceof PersonScreen) { on("Waiting for the first titles\u2026"); picture("start-waits"); }
            until(() -> app.screen() instanceof HomeScreen);
        } finally { slow(0); }
        assertEquals("Alex", app.tv.me().name);
    }

    /** A playlist that comes only when it is asked for again. */
    @Test public void listsThatDoNotCome() throws Exception {
        boolean[] good = {false};
        java.net.ServerSocket s = new java.net.ServerSocket(0, 50, java.net.InetAddress.getByName("127.0.0.1"));
        Thread t = new Thread(() -> { try { while (true) try (java.net.Socket c = s.accept()) {
            byte[] in = new byte[8192]; c.getInputStream().read(in);
            String b = "#EXTM3U\n#EXTINF:-1 group-title=\"EN | HORROR\",EN - Nosferatu (1922)\nhttp://127.0.0.1:1/movie/a/x/1003.mkv\n";
            c.getOutputStream().write((good[0] ? "HTTP/1.1 200 OK\r\nContent-Length: " + b.length() + "\r\nConnection: close\r\n\r\n" + b : "HTTP/1.1 404 No\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").getBytes());
        } } catch (java.io.IOException closed) { } });
        t.setDaemon(true); t.start();
        try {
            open(); press(OK);
            ((EditText) focus()).setText("Noor"); press(DOWN, DOWN, DOWN, DOWN, DOWN, OK); assertTrue(app.screen() instanceof Sources);
            TvDb.Service x = new TvDb.Service();
            x.kind = "m3u"; x.server = "http://127.0.0.1:" + s.getLocalPort() + "/list.m3u";
            app.tv.add(x, (y, why) -> { });
            until(() -> app.screen() instanceof HomeScreen && app.tv.status.over && shows("Try again"));
            for (int i = 0; i < 20; i++) { Thread.sleep(50); idle(); }
            assertEquals("the service stays", 1, app.tv.services.size());
            on("Try again"); assertTrue(shows(app.tv.status.wrong())); picture("start-wrong");
            press(RIGHT); on("Change it"); press(OK); assertTrue("the link can be put right", app.screen() instanceof ConnectScreen); press(BACK);
            until(() -> app.screen() instanceof HomeScreen && shows("Try again"));
            while (!label(focus()).equals("Try again")) press(LEFT);
            good[0] = true;
            press(OK);
            until(() -> app.tv.catalog.size() == 1 && app.tv.status.over && !shows("Try again"));
            assertTrue(app.screen() instanceof HomeScreen); assertNotNull(focus());
        } finally { s.close(); }
    }

    /** The phone types the name, but cannot go round the page. */
    @Test public void theNameFromThePhone() throws Exception {
        open(); press(OK);
        try {
            assertTrue(app.screen() instanceof PersonScreen);
            Handset h = new Handset(app);
            Object[] got = {null};
            Is ask = () -> got[0] != null;
            run(() -> got[0] = h.answer("/state", new java.util.HashMap<>())); until(ask);
            JSONObject f = new JSONObject(got[0].toString()).getJSONObject("field");
            assertEquals("Name", f.getString("label"));
            java.util.Map<String, String> m = new java.util.HashMap<>();
            m.put("what", "text"); m.put("id", f.getString("id")); m.put("text", "Noor");
            got[0] = null; run(() -> got[0] = h.answer("/do", m)); until(ask);
            assertTrue(shows("Noor"));
            m.clear(); m.put("what", "go"); m.put("to", "home");
            got[0] = null; run(() -> got[0] = h.answer("/do", m)); until(ask);
            assertTrue(got[0].toString().contains("Choose on the TV")); assertTrue(app.screen() instanceof PersonScreen);
        } finally { slow(0); }
    }
    private interface Job { void run() throws Exception; }
    private static void run(Job j) { new Thread(() -> { try { j.run(); } catch (Exception e) { throw new IllegalStateException(e); } }).start(); }

    // ---------------------------------------------------------------- the opening

    @Test public void theOpeningEndsOnThePageWithoutAMenu() throws Exception {
        user(THREE);
        app.tv.keep("intro", true);
        end(); Tv.reset();
        tv = Robolectric.buildActivity(MainActivity.class).setup(); app = tv.get();
        ViewGroup all = (ViewGroup) app.findViewById(android.R.id.content);
        assertEquals(2, all.getChildCount());
        picture("start-opening");                                 // it counts from the first picture on
        ShadowLooper.idleMainLooper(2400, TimeUnit.MILLISECONDS);
        assertEquals(1, all.getChildCount()); assertEquals(1, all.getChildAt(0).getAlpha(), 0);
        on("Sam");
        press(OK); assertFalse(SideMenu.away);
    }

    /** What the screen's thread does until the first picture, with the question and without it: it must not take longer than Home alone. */
    @Test public void openingDoesNotTakeLonger() throws Exception {
        user(THREE);
        watched(0, "Metropolis");
        long[][] took = new long[2][11];
        for (int i = 0; i < 11; i++) for (int k = 0; k < 2; k++) {
            app.tv.prefs.edit().putString("askwho", k == 1 ? "true" : "false").commit();
            end(); Tv.reset();
            long t = System.nanoTime();
            tv = Robolectric.buildActivity(MainActivity.class).setup();
            took[k][i] = System.nanoTime() - t;
            app = tv.get(); idle();
            assertEquals(k == 1, app.screen() instanceof WhoScreen);
        }
        for (long[] l : took) java.util.Arrays.sort(l);
        System.out.println("SAY opening: Home alone " + took[0][5] / 100000 / 10f + " ms, with the question " + took[1][5] / 100000 / 10f + " ms");
        assertTrue(took[1][5] < took[0][5] * 1.25);
    }
}
