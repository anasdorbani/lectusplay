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

/** Channels as the household and one person want them, on the pages: hiding, groups, order, names, guides and hours (docs/home.md, "Live TV"). */
@RunWith(RobolectricTestRunner.class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = 30, qualifiers = "w960dp-h540dp-land-xhdpi")
public class LiveTest {
    private static final int UP = KeyEvent.KEYCODE_DPAD_UP, DOWN = KeyEvent.KEYCODE_DPAD_DOWN, LEFT = KeyEvent.KEYCODE_DPAD_LEFT, RIGHT = KeyEvent.KEYCODE_DPAD_RIGHT, OK = KeyEvent.KEYCODE_DPAD_CENTER, BACK = KeyEvent.KEYCODE_BACK;
    private ActivityController<MainActivity> on;
    private MainActivity app;
    private Tv tv;

    @Before public void start() throws Exception {
        Updates.at = "http://127.0.0.1:8099/none/latest";              // never the real releases
        InstrumentationRegistry.getInstrumentation().setInTouchMode(false);
        Tv.reset();
        ChannelsScreen.forget();
        HomeScreen.lastFocused = HomeScreen.lastSite = null;
        Context c = RuntimeEnvironment.getApplication();
        for (String p : new String[]{"couch", "phones", "home", "here"}) c.getSharedPreferences(p, Context.MODE_PRIVATE).edit().clear().commit();
        c.getSharedPreferences("tv", Context.MODE_PRIVATE).edit().clear().putString("discover", "false").putString("intro", "false").putString("start", "done").putString("askwho", "false").commit();
        on = Robolectric.buildActivity(MainActivity.class).setup();
        app = on.get();
        tv = app.tv;
        idle();
        tv.add(TvTest.service("test", "x"), (x, why) -> { });
        until("the service is there", () -> tv.ready && tv.doing == null && !tv.catalog.channels.isEmpty() && tv.status.over);
    }
    @After public void end() {
        if (on != null) on.pause().stop().destroy();
        ShadowLooper.idleMainLooper(1000, TimeUnit.MILLISECONDS);
    }

    private void idle() { ShadowLooper.idleMainLooper(600, TimeUnit.MILLISECONDS); }
    private interface Is { boolean now() throws Exception; }
    private void until(String what, Is x) throws Exception { boolean is = false; for (int i = 0; i < 240 && !(is = x.now()); i++) { Thread.sleep(50); ShadowLooper.idleMainLooper(50, TimeUnit.MILLISECONDS); } assertTrue(what, is || x.now()); idle(); }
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
    private GuideView guide() { View v = guide(app.getWindow().getDecorView()); return (GuideView) v; }
    private static View guide(View v) { if (v instanceof GuideView) return v; if (v instanceof ViewGroup) for (int i = 0; i < ((ViewGroup) v).getChildCount(); i++) { View f = guide(((ViewGroup) v).getChildAt(i)); if (f != null) return f; } return null; }
    private void live(String group) { ChannelsScreen.start(group); app.showChannels(); idle(); guide().requestFocus(); idle(); }
    private void click(String words) { View v = find(app.panel() != null ? app.panel() : app.getWindow().getDecorView(), words); assertNotNull(words + " is there", v); while (!v.isClickable()) v = (View) v.getParent(); v.performClick(); idle(); }
    private void hold(String words) { ((ChannelsScreen) app.screen()).more(guide().channel(), guide().show()); idle(); if (words != null) click(words); }
    /** Types into the page that asks for one thing. */
    private void type(String words) {
        assertTrue(label(focus()) + " on " + app.screen(), focus() instanceof android.widget.EditText);
        ((TextView) focus()).setText(words);
        ((android.widget.EditText) focus()).setSelection(words.length());      // as after typing it
        press(DOWN, OK);
        assertTrue("" + app.screen(), app.screen() instanceof ChannelsScreen);
    }
    private List<String> names() { List<String> l = new ArrayList<>(); for (Item t : tv.catalog.channels) l.add(t.name); return l; }
    private boolean there(Item t) { for (Item x : tv.catalog.channels) if (x.is(t)) return true; return false; }

    @Test public void hidingAndBack() throws Exception {
        live("All channels");
        int all = tv.catalog.channels.size();
        Item t = guide().channel();
        String next = guide().beside(1).name;
        hold(null); picture("live_hold");
        assertTrue(shows("Only you")); assertTrue(shows("Everyone here"));
        click("Hide");
        until("hidden", () -> !there(t));
        picture("live_hidden_now");
        assertEquals("its row stays until the highlight moves on", t.name, guide().channel().name);
        press(OK);
        until("OK brought it back", () -> there(t));
        assertEquals(all, tv.catalog.channels.size());
        hold("Hide");
        until("hidden", () -> !there(t));
        press(DOWN); idle();
        until("the row is gone", () -> !guide().rows().contains(t) && guide().channel().name.equals(next));
        assertTrue(shows("Hidden")); picture("live_groups");
        assertFalse("nor among the favourites, nor found", tv.ok(tv.catalog.get(t.key())));
        for (Catalog.Hit h : tv.catalog.search(t.name, 1, 50).hits) assertFalse(h.item.is(t));
        // Another person has it.
        Tv.Person noor = tv.add("Noor", "cat", false), me = tv.me();
        tv.become(noor);
        until("theirs", () -> tv.catalog.linedFor == noor.id && there(t));
        tv.become(me);
        until("and mine again", () -> tv.catalog.linedFor == me.id && !there(t));
        live("Hidden");
        assertEquals(1, guide().size());
        hold("Show it again");
        until("back", () -> there(t) && tv.catalog.line() == null);
    }

    /** A TV without a Home has them in its own copy. */
    @Test public void inTheBackup() throws Exception {
        Item t = tv.catalog.channels.get(0);
        tv.edit((e, f) -> e.hide(f.of(t), true), good -> { });
        until("hidden", () -> !there(t));
        android.content.SharedPreferences couch = app.getSharedPreferences("couch", Context.MODE_PRIVATE);
        String copy = Backup.make(tv, couch);
        tv.edit((e, f) -> e.hide(f.of(t), false), good -> { });
        until("back", () -> there(t));
        Backup.restore(tv, couch, copy);
        assertFalse(tv.home.records.rules(tv.who()).hidden.isEmpty()); assertTrue("the next Home is told", tv.home.records.waiting());
        JSONObject old = new JSONObject(copy);
        old.remove("channels");
        Backup.restore(tv, couch, old.toString());
        assertTrue("one from before has none", tv.home.records.rules(tv.who()).empty());
    }

    @Test public void aWholeCategory() throws Exception {
        TvDb.Cat c = null;
        for (TvDb.Cat x : tv.catalog.cats) if (x.kind == Item.LIVE && x.count > 1 && !x.adult && !x.hidden) { c = x; break; }
        final TvDb.Cat of = c;
        live("cat:" + c.service + ":" + c.id);
        int all = tv.catalog.channels.size();
        hold("Hide all of " + c.name);
        until("hidden", () -> tv.catalog.channels.size() < all);
        for (Item t : tv.catalog.channels) for (Item v = t; v != null; v = v.next) assertFalse(v.cat >= 0 && tv.catalog.cats.get(v.cat) == of);
        live("Hidden");
        hold("Show all of " + c.name);
        until("back", () -> tv.catalog.channels.size() == all);
    }

    @Test public void ownGroups() throws Exception {
        live("All channels");
        Item a = guide().rows().get(0), b = guide().rows().get(1), d = guide().rows().get(2);
        hold("In a group"); click("New group"); type("Mornings");
        until("the group", () -> ChannelMenu.own(tv).size() == 1 && ChannelMenu.own(tv).get(0).channels.size() == 1);
        live("All channels");
        View n = find(app.getWindow().getDecorView(), "New group"); n.performClick(); idle(); type("Sport with dad");
        until("the second one", () -> ChannelMenu.own(tv).size() == 2);
        guide().requestFocus(); idle();
        press(OK, DOWN, DOWN, OK);
        assertTrue(shows("Sport with dad, 2")); picture("live_fill");
        press(BACK);
        until("filled", () -> ChannelMenu.own(tv).get(1).channels.size() == 2);
        assertTrue(shows("Sport with dad")); picture("live_own");
        assertTrue(ChannelMenu.own(tv).get(1).channels.get(0).is(a)); assertTrue(ChannelMenu.own(tv).get(1).channels.get(1).is(d));
        // Its order: the second one goes up.
        String own = ChannelMenu.own(tv).get(1).id;
        live("own:" + own);
        press(DOWN); hold("Move"); picture("live_lifted"); press(UP, OK);
        until("moved", () -> ChannelMenu.own(tv, own).channels.get(0).is(d));
        // The groups themselves.
        ((ChannelsScreen) app.screen()).liftGroup(own); idle();
        press(UP, OK);
        until("first", () -> ChannelMenu.own(tv).get(0).id.equals(own));
        hold("In a group"); picture("live_in_group"); click("Mornings"); press(BACK);
        until("in both", () -> ChannelMenu.own(tv).get(1).channels.size() == 2);
        tv.edit((e, f) -> e.removeGroup(own), good -> { });
        until("gone", () -> ChannelMenu.own(tv).size() == 1);
    }

    @Test public void moving() throws Exception {
        live("All channels");
        List<String> want = names();
        java.util.Collections.sort(want, Catalog::natural);
        Item t = guide().channel();
        List<Item> was = new ArrayList<>(guide().rows());
        hold("Move"); press(DOWN, DOWN, OK);
        until("moved", () -> tv.catalog.line() != null);
        idle();
        assertTrue(guide().rows().get(2).is(t)); assertTrue(guide().rows().get(0).is(was.get(1)));
        live("All channels");
        assertTrue("still there on a new page", guide().rows().get(2).is(t));
        hold("Move"); press(DOWN, BACK);
        assertEquals("Back leaves it", was.get(1).name, guide().rows().get(0).name);
    }

    @Test public void nameGuideAndHours() throws Exception {
        long now = System.currentTimeMillis();
        Item t = null;
        for (Item x : tv.catalog.channels) if (x.epg != null && !tv.shows(x, now, now + 1).isEmpty()) { t = x; break; }
        final Item of = t;
        TvDb.Show s = tv.shows(t, now, now + 1).get(0);
        live("All channels");
        ((ChannelsScreen) app.screen()).more(t, null); idle(); click("Name"); type("Zebra crossing");
        until("another name", () -> names().contains("Zebra crossing"));
        assertEquals("Zebra crossing", tv.catalog.search("zebra cros", 1, 5).hits.get(0).item.name);
        assertEquals("the lists stay as the service says", of.name, tv.catalog.get(of.key()).name);
        Item r = tv.catalog.head(tv.catalog.get(t.key()));
        ((ChannelsScreen) app.screen()).more(r, null); idle(); click("Times");
        until("the hours", () -> shows("This channel")); press(RIGHT, RIGHT); picture("live_times");
        assertTrue(shows("1 hour later"));
        until("moved", () -> tv.catalog.head(tv.catalog.get(of.key())).moved == 60);
        assertEquals(s.start + 3600000L, tv.shows(tv.catalog.head(tv.catalog.get(t.key())), s.start + 3600000L, s.start + 3600001L).get(0).start);
        press(BACK);
        ((ChannelsScreen) app.screen()).more(tv.catalog.head(tv.catalog.get(t.key())), null); idle(); View sound = find(app.panel(), "Sound"); while (!sound.isFocusable()) sound = (View) sound.getParent(); sound.requestFocus(); press(RIGHT, RIGHT, RIGHT); picture("live_louder");
        assertTrue(shows("+6 dB"));
        until("louder", () -> { Item x = tv.catalog.head(tv.catalog.get(of.key())); return x.gain == 6 && x.moved == 60; });
        press(BACK);
        ((ChannelsScreen) app.screen()).more(tv.catalog.head(tv.catalog.get(t.key())), null); idle(); click("Guide");
        until("the guides", () -> shows("No guide")); picture("live_guides");
        click("No guide");
        until("none", () -> { Item x = tv.catalog.head(tv.catalog.get(of.key())); return x.chosen && x.epg == null && tv.shows(x, now, now + 1).isEmpty(); });
        // One that no channel of the service has: its programmes were left out, and are fetched now.
        assertFalse("the guide says what its channels are called", tv.db.guides(of.service).isEmpty());
        List<TvDb.Show> had = tv.db.shows(of.service, of.epg, now, now + 1);
        tv.db.getWritableDatabase().execSQL("DELETE FROM prog WHERE epg=?", new Object[]{of.epg});
        Item last = null;
        for (Item x : tv.catalog.channels) if (!x.is(of) && x.service == of.service) last = x;
        final Item other = last;
        tv.edit((e, f) -> { ChannelRules.Said w = new ChannelRules.Said(); w.guide = of.epg; return e.say(f.at(other), w); }, good -> { });
        until("fetched", () -> { Item x = tv.catalog.head(tv.catalog.get(other.key())); return x.chosen && !tv.shows(x, now, now + 1).isEmpty(); });
        assertEquals(had.get(0).title, tv.shows(tv.catalog.head(tv.catalog.get(other.key())), now, now + 1).get(0).title);
        // Only the admin says such things.
        Tv.Person noor = tv.add("Noor", "cat", false);
        tv.become(noor);
        until("theirs", () -> tv.catalog.linedFor == noor.id);
        assertTrue("for everybody", names().contains("Zebra crossing"));
        live("All channels"); hold(null);
        assertTrue(shows("Only you")); assertFalse(shows("Everyone here"));
    }
}
