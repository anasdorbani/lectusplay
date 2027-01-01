package dev.couch.browser;

import static org.junit.Assert.*;

import android.content.Context;
import android.content.SharedPreferences;
import android.database.Cursor;
import android.database.sqlite.SQLiteDatabase;

import androidx.test.platform.app.InstrumentationRegistry;

import org.junit.After;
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
import java.nio.file.Files;
import java.security.MessageDigest;
import java.util.ArrayList;
import java.util.List;
import java.util.TreeMap;
import java.util.concurrent.TimeUnit;

/** This version over a TV that had an early one: one person, several services, history, lists and a PIN. All of it stays, and that person is the admin. */
@RunWith(RobolectricTestRunner.class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = 30, qualifiers = "w960dp-h540dp-land-xhdpi")
public class UpgradeTest {
    @org.junit.Before public void start() { Updates.at = "http://127.0.0.1:8099/none/latest"; }              // never the real releases
    /** The tables word for word as the early one made them (version 5). */
    private static final String[] OLD = {
            "CREATE TABLE service(id INTEGER PRIMARY KEY, kind TEXT, name TEXT, server TEXT, user TEXT, pass TEXT, guide TEXT, foundguide TEXT, zone TEXT, status TEXT, expires INTEGER, screens INTEGER, used INTEGER, updated INTEGER, hls INTEGER, more TEXT, way TEXT, off INTEGER)",
            "CREATE TABLE cat(service INTEGER, kind INTEGER, id TEXT, name TEXT, lang INTEGER, genres INTEGER, adult INTEGER, hidden INTEGER, ord INTEGER, n INTEGER, PRIMARY KEY(service, kind, id))",
            "CREATE TABLE item(id INTEGER PRIMARY KEY, service INTEGER, kind INTEGER, xid TEXT, name TEXT, cat TEXT, icon TEXT, year INTEGER, rating REAL, added INTEGER, lang INTEGER, quality INTEGER, adult INTEGER, num INTEGER, archive INTEGER, epg TEXT, genres INTEGER, ext TEXT, url TEXT, about TEXT, extra INTEGER, season INTEGER, tag TEXT)",
            "CREATE INDEX item_x ON item(service, kind, xid)",
            "CREATE TABLE part(service INTEGER, show TEXT, season INTEGER, num INTEGER, id TEXT, title TEXT, url TEXT)",
            "CREATE INDEX part_s ON part(service, show)",
            "CREATE TABLE prog(service INTEGER, epg TEXT, start INTEGER, stop INTEGER, title TEXT, text TEXT)",
            "CREATE INDEX prog_t ON prog(service, epg, start)",
            "CREATE TABLE info(key TEXT PRIMARY KEY, json TEXT, time INTEGER)",
            "CREATE TABLE saved(who INTEGER, list TEXT, key TEXT, name TEXT, icon TEXT, time INTEGER, PRIMARY KEY(who, list, key))",
            "CREATE TABLE watched(who INTEGER, key TEXT, parent TEXT, title TEXT, sub TEXT, icon TEXT, kind INTEGER, pos INTEGER, len INTEGER, time INTEGER, done INTEGER, ver TEXT, PRIMARY KEY(who, key))",
            "CREATE TABLE todo(id INTEGER PRIMARY KEY, record INTEGER, service INTEGER, key TEXT, channel TEXT, title TEXT, start INTEGER, stop INTEGER, state TEXT, file TEXT, bytes INTEGER, note TEXT)"};
    private static final String[] TABLES = {"service", "cat", "item", "part", "prog", "info", "saved", "watched", "todo"};

    private ActivityController<MainActivity> on;
    private MainActivity app;
    private static Context c() { return RuntimeEnvironment.getApplication(); }
    private static SharedPreferences prefs() { return c().getSharedPreferences("tv", 0); }

    private void open() { Tv.reset(); on = Robolectric.buildActivity(MainActivity.class).setup(); app = on.get(); idle(); }
    @After public void close() {
        if (on == null) return;
        try { on.pause().stop().destroy(); } catch (RuntimeException already) { /* closed by the test */ }
        ShadowLooper.idleMainLooper(1000, TimeUnit.MILLISECONDS);
        on = null;
    }
    private static void idle() { ShadowLooper.idleMainLooper(700, TimeUnit.MILLISECONDS); }
    private interface Is { boolean now() throws Exception; }
    private static void until(String what, Is x) throws Exception { boolean is = false; for (int i = 0; i < 400 && !(is = x.now()); i++) { Thread.sleep(50); ShadowLooper.idleMainLooper(50, TimeUnit.MILLISECONDS); } assertTrue(what, is || x.now()); idle(); }

    /** Every row of a table in the columns the early one had. */
    private static List<String> rows(SQLiteDatabase d, String table, String columns) {
        List<String> l = new ArrayList<>();
        try (Cursor c = d.rawQuery("SELECT " + columns + " FROM " + table + " ORDER BY " + columns, null)) {
            while (c.moveToNext()) { StringBuilder b = new StringBuilder(); for (int i = 0; i < c.getColumnCount(); i++) b.append(c.isNull(i) ? "-" : c.getString(i)).append('|'); l.add(b.toString()); }
        }
        return l;
    }
    private static String columns(SQLiteDatabase d, String table) {
        List<String> l = new ArrayList<>();
        try (Cursor c = d.rawQuery("PRAGMA table_info(" + table + ")", null)) { while (c.moveToNext()) l.add(c.getString(1)); }
        return String.join(",", l);
    }

    @Test public void onePersonWithoutAName() throws Exception { upgrade(null); }
    @Test public void onePersonWithAName() throws Exception { upgrade("[{\"id\":0,\"name\":\"Anna\",\"tone\":-14714534,\"kids\":false}]"); }

    private void upgrade(String people) throws Exception {
        InstrumentationRegistry.getInstrumentation().setInTouchMode(false);
        android.os.SystemClock.setCurrentTimeMillis(1798239600000L);
        for (String p : new String[]{"couch", "phones", "home", "tv"}) c().getSharedPreferences(p, 0).edit().clear().commit();
        prefs().edit().putString("discover", "false").putString("intro", "false").putString("start", "done").putString("adult", "true").commit();
        // Lists as they come from a service, put into the tables of the early one.
        open();
        for (String u : new String[]{"test", "two"}) { app.tv.add(TvTest.service(u, "x"), (s, why) -> { }); until("service " + u, () -> app.tv.ready && app.tv.doing == null && app.tv.status.over); }
        int titles = app.tv.catalog.size(), channels = app.tv.catalog.channels.size();
        Item film = app.tv.catalog.movies.get(0), heart = app.tv.catalog.movies.get(1), show = app.tv.catalog.shows.get(0), channel = app.tv.catalog.channels.get(0);
        close();
        File now = c().getDatabasePath("tv.db"), aside = new File(now.getPath() + ".aside");
        Tv.reset();
        try (SQLiteDatabase d = SQLiteDatabase.openDatabase(now.getPath(), null, SQLiteDatabase.OPEN_READWRITE)) { d.rawQuery("PRAGMA wal_checkpoint(TRUNCATE)", null).close(); }
        Files.copy(now.toPath(), aside.toPath(), java.nio.file.StandardCopyOption.REPLACE_EXISTING);
        c().deleteDatabase("tv.db");
        TreeMap<String, String> columns = new TreeMap<>();
        TreeMap<String, List<String>> before = new TreeMap<>();
        try (SQLiteDatabase d = c().openOrCreateDatabase("tv.db", 0, null)) {
            for (String s : OLD) d.execSQL(s);
            for (String t : TABLES) columns.put(t, columns(d, t));
            d.execSQL("ATTACH DATABASE ? AS new", new Object[]{aside.getPath()});
            for (String t : TABLES) d.execSQL("INSERT INTO main." + t + "(" + columns.get(t) + ") SELECT " + columns.get(t) + " FROM new." + t);
            d.execSQL("DETACH DATABASE new");
            d.execSQL("INSERT INTO service(id,kind,name,server,user,pass,guide,updated,off) VALUES(9,'xtream','Switched off','http://off.example','u','p','',1798239000000,1)");
            d.execSQL("UPDATE service SET name='First', more='http://other.example:8080' WHERE id=" + film.service);
            long t = 1798200000000L;
            d.execSQL("INSERT INTO watched VALUES(0,?,'',?,'','',1,300,5000,?,0,NULL)", new Object[]{film.key(), film.name, t});
            d.execSQL("INSERT INTO watched VALUES(0,?,?,?,'Season 1, episode 2, Two','',2,60,1500,?,0,NULL)", new Object[]{show.key() + ":7002", show.key(), show.name, t + 1});
            d.execSQL("INSERT INTO watched VALUES(0,?,'',?,'','',0,0,0,?,0,NULL)", new Object[]{channel.key(), channel.name, t + 2});
            d.execSQL("INSERT INTO watched VALUES(0,?,'',?,'','',1,5000,5000,?,1,NULL)", new Object[]{heart.key(), heart.name, t + 3});
            for (String[] s : new String[][]{{"mine", heart.key(), heart.name}, {"fav", channel.key(), channel.name}, {"Date night", film.key(), film.name}}) d.execSQL("INSERT INTO saved VALUES(0,?,?,?,'',?)", new Object[]{s[0], s[1], s[2], t});
            d.execSQL("UPDATE cat SET hidden=1 WHERE rowid IN (SELECT rowid FROM cat WHERE kind=1 AND service=" + film.service + " AND n>0 AND id<>(SELECT cat FROM item WHERE id=" + film.id + ") LIMIT 1)");
            d.execSQL("INSERT INTO todo(record,service,key,channel,title,start,stop,state) VALUES(0,?,?,?,'The late show',?,?,'wait')", new Object[]{channel.service, channel.key(), channel.name, System.currentTimeMillis() + 86400000L, System.currentTimeMillis() + 90000000L});
            d.setVersion(5);
            for (String x : TABLES) before.put(x, rows(d, x, columns.get(x)));
        }
        aside.delete();
        // Its settings; what this version writes for itself is not there. The PIN as the early one made it.
        String salt = "5b0c1d1e-0000-4000-8000-000000000000";
        SharedPreferences.Editor e = prefs().edit().clear().putString("discover", "false").putString("intro", "false").putString("who", "0").putString("salt", salt).putString("pin", hash(salt, "4711")).putString("adult", "true")
                .putString("last", channel.key()).putString("lists:0", "\nDate night").putString("searches:0", "[\"moon\"]").putString("audiolang", "fr").putString("subsize", "Large").putString("chorder", "number").putString("theme", "Purple").putString("tmdb.key", "k");
        if (people != null) e.putString("people", people);
        e.commit();
        TreeMap<String, Object> kept = new TreeMap<>(prefs().getAll());
        for (File f : c().getNoBackupFilesDir().listFiles()) if (f.getName().startsWith("lists")) Files.write(f.toPath(), "from another version".getBytes());

        for (int start = 1; start <= 2; start++) {
            open();
            Tv tv = app.tv;
            String at = "start " + start;
            until("the lists", () -> tv.ready && !tv.catalog.isEmpty() && tv.doing == null);
            assertFalse("no welcome: this TV is in use", app.screen() instanceof WelcomeScreen);
            assertEquals(at, 1, tv.people().size());
            assertEquals(at, people == null ? "Me" : "Anna", tv.me().name);
            assertEquals(at, 0, tv.who());
            assertTrue(at, tv.isAdmin());
            assertFalse(at, tv.limits().any());
            assertTrue("a PIN is asked at the start now, the one from before too", tv.locked() && app.screen() instanceof WhoScreen);
            assertTrue(at, tv.hasPin()); assertTrue(at, tv.pinIs("4711")); assertFalse(at, tv.pinIs("1234"));
            assertEquals(at, 3, tv.services.size());
            assertEquals(at, "First", tv.service(film.service).name);
            assertEquals(at, "http://other.example:8080", tv.service(film.service).more);
            assertTrue(at, tv.service(9).off);
            for (TvDb.Service s : tv.services) assertEquals(at, 16, s.sid.length());
            assertEquals(at, channels, tv.catalog.channels.size());
            assertTrue(at + ": " + tv.catalog.size() + " of " + titles, tv.catalog.size() <= titles && tv.catalog.size() > titles / 2);      // one group is hidden
            assertEquals(at, 300, tv.db.one(0, film.key()).pos);
            assertEquals(at, 4, tv.db.recent(0, 50).size());
            assertTrue(at, tv.db.has(0, "mine", heart.key()) && tv.db.has(0, "fav", channel.key()) && tv.db.has(0, "Date night", film.key()));
            SQLiteDatabase d = tv.db.getReadableDatabase();
            for (String t : TABLES) if (!t.equals("info") && !t.equals("prog")) assertEquals(at + ", " + t, before.get(t), rows(d, t, columns.get(t)));
            for (String k : kept.keySet()) if (!k.equals("pin") && !k.equals("people")) assertEquals(at + ", " + k, kept.get(k), prefs().getAll().get(k));
            assertFalse("alone, it keeps to itself", tv.home.joined());
            close();
        }
    }

    /** How the early one kept a PIN. */
    private static String hash(String salt, String digits) throws Exception { return android.util.Base64.encodeToString(MessageDigest.getInstance("SHA-256").digest((salt + digits).getBytes()), android.util.Base64.NO_WRAP); }
}
