package dev.couch.browser;

import android.content.ContentValues;
import android.content.Context;
import android.database.Cursor;
import android.database.DatabaseUtils;
import android.database.sqlite.SQLiteDatabase;
import android.database.sqlite.SQLiteOpenHelper;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/** Everything about the user's TV services, kept only on the device. */
final class TvDb extends SQLiteOpenHelper {
    static final class Service {
        int id, screens, used;
        String kind = "xtream", name = "", server = "", user = "", pass = "", guide = "", zone = "", status = "", foundGuide = "";
        long expires, updated;
        boolean hls;
        /** Switched off in Settings: it stays here with everything it has, but nothing of it shows and nothing connects to it. */
        boolean off;
        /** Other addresses for the same login, one on each line. */
        String more = "";
        /** What the user's own server calls itself and this user, one on each line: they name its titles on every device. */
        String ids = "";
        /** Its name on every device of the home, see Records. */
        String sid = "";
        Service copy() {
            Service s = new Service();
            s.id = id; s.screens = screens; s.used = used; s.kind = kind; s.name = name; s.server = server; s.user = user; s.pass = pass; s.guide = guide; s.zone = zone; s.status = status; s.foundGuide = foundGuide;
            s.expires = expires; s.updated = updated; s.hls = hls; s.more = more; s.off = off; s.ids = ids; s.sid = sid;
            return s;
        }
        boolean xtream() { return "xtream".equals(kind); }
        /** A Stalker portal: a login like the others, with a MAC address as its username. */
        boolean portal() { return xtream() && Portal.is(user, pass); }
        /** An Xtream service, which counts its screens and makes its addresses in the one known way. */
        boolean panel() { return xtream() && !portal(); }
        /** Jellyfin, Emby or Plex: "pass" is then the key this TV got when somebody signed in, never a password. */
        boolean jellyfin() { return "jellyfin".equals(kind); }
        /** A Plex Media Server, see Plex. Everything but signing in goes as with Jellyfin. */
        boolean plex() { return jellyfin() && ids.endsWith("\nplex"); }
        /** The films on LectusPlay Home. */
        boolean folder() { return "folder".equals(kind); }
        /** What belongs under "TV services": the library of Home has a page of its own. */
        boolean apart() { return folder() && library(); }
        /** Single links, kept as a small playlist in "server". */
        boolean link() { return "link".equals(kind); }
        /** LectusPlay Home has a library there, not only a list of its files: it speaks as Jellyfin does. */
        boolean library() { return folder() && ids.endsWith("\nlibrary"); }
        /** Answers the questions of Jellyfin. */
        boolean speaks() { return jellyfin() || library(); }
        /** Somebody has to sign in. */
        boolean signs() { return xtream() || jellyfin(); }
        /** It can be asked about one title. */
        boolean tells() { return signs() || library(); }
    }

    static final class Cat {
        int service, lang, genres, count;
        byte kind;
        String id, name;
        boolean adult, hidden;
    }

    static final class Show {
        long start, stop;
        String title, text;
        boolean at(long t) { return start <= t && t < stop; }
        /** The same, so many minutes later. */
        Show moved(int minutes) { if (minutes == 0) return this; Show s = new Show(); s.start = start + minutes * 60000L; s.stop = stop + minutes * 60000L; s.title = title; s.text = text; return s; }
    }

    static final class Watched {
        String key, parent, title, sub, icon;
        /** The key of the version that played last, where that is known: "Continue" goes on in it. */
        String ver;
        byte kind;
        int pos, len;
        long time;
        boolean done;
        int left() { return Math.max(0, len - pos); }
        /** The show of an episode, or the title itself. */
        String whole() { return parent == null || parent.isEmpty() ? key : parent; }
    }

    static final class Saved { String list, key, name, icon; long time; }

    static final class Todo {
        long id, start, stop, bytes;
        boolean record;
        int service;
        String key, channel, title, state, file, note;
    }

    TvDb(Context c) { super(c, "tv.db", null, 11); setWriteAheadLoggingEnabled(true); Ways.forget(); }

    @Override public void onCreate(SQLiteDatabase d) {
        d.execSQL("CREATE TABLE service(id INTEGER PRIMARY KEY, kind TEXT, name TEXT, server TEXT, user TEXT, pass TEXT, guide TEXT, foundguide TEXT, zone TEXT, status TEXT, expires INTEGER, screens INTEGER, used INTEGER, updated INTEGER, hls INTEGER, more TEXT, way TEXT, off INTEGER)");
        d.execSQL("CREATE TABLE cat(service INTEGER, kind INTEGER, id TEXT, name TEXT, lang INTEGER, genres INTEGER, adult INTEGER, hidden INTEGER, ord INTEGER, n INTEGER, PRIMARY KEY(service, kind, id))");
        d.execSQL("CREATE TABLE item(id INTEGER PRIMARY KEY, service INTEGER, kind INTEGER, xid TEXT, name TEXT, cat TEXT, icon TEXT, year INTEGER, rating REAL, added INTEGER, lang INTEGER, quality INTEGER, adult INTEGER, num INTEGER, archive INTEGER, epg TEXT, genres INTEGER, ext TEXT, url TEXT, about TEXT, extra INTEGER, season INTEGER, tag TEXT)");
        d.execSQL("CREATE INDEX item_x ON item(service, kind, xid)");
        d.execSQL("CREATE TABLE part(service INTEGER, show TEXT, season INTEGER, num INTEGER, id TEXT, title TEXT, url TEXT)");
        d.execSQL("CREATE INDEX part_s ON part(service, show)");
        d.execSQL("CREATE TABLE prog(service INTEGER, epg TEXT, start INTEGER, stop INTEGER, title TEXT, text TEXT)");
        d.execSQL("CREATE INDEX prog_t ON prog(service, epg, start)");
        d.execSQL("CREATE TABLE info(key TEXT PRIMARY KEY, json TEXT, time INTEGER)");
        d.execSQL("CREATE TABLE saved(who INTEGER, list TEXT, key TEXT, name TEXT, icon TEXT, time INTEGER, PRIMARY KEY(who, list, key))");
        d.execSQL("CREATE TABLE watched(who INTEGER, key TEXT, parent TEXT, title TEXT, sub TEXT, icon TEXT, kind INTEGER, pos INTEGER, len INTEGER, time INTEGER, done INTEGER, ver TEXT, PRIMARY KEY(who, key))");
        d.execSQL("CREATE TABLE todo(id INTEGER PRIMARY KEY, record INTEGER, service INTEGER, key TEXT, channel TEXT, title TEXT, start INTEGER, stop INTEGER, state TEXT, file TEXT, bytes INTEGER, note TEXT)");
        newer(d);
    }

    @Override public void onUpgrade(SQLiteDatabase d, int from, int to) {
        for (String c : new String[]{"off INTEGER", "more TEXT", "way TEXT"}) add(d, "service", c);
        for (String c : new String[]{"extra INTEGER", "season INTEGER", "tag TEXT"}) add(d, "item", c);
        add(d, "watched", "ver TEXT");
        newer(d);
        if (from < 2) d.execSQL("UPDATE service SET updated=0");       // names are read better now: fetch the lists again soon
    }

    /** What came after version 5. Only what is missing is added, so it does not matter from which version somebody comes, or what was added first. */
    private static void newer(SQLiteDatabase d) {
        add(d, "service", "ids TEXT");
        add(d, "item", "age INTEGER");                              // null: not known
        add(d, "item", "cats TEXT");                                // a show in several folders of Home: the others, see Limits
        add(d, "item", "work INTEGER");                             // TMDB's number, where the service says it
        d.execSQL("CREATE TABLE IF NOT EXISTS mark(key TEXT PRIMARY KEY, who INTEGER, row TEXT, pos INTEGER, done INTEGER, gone INTEGER)");      // what this TV and the user's own server last agreed on
        // For Home: its records and which row each belongs to, and every row that changed here since it was told, whoever changed it.
        add(d, "service", "sid TEXT");
        d.execSQL("CREATE TABLE IF NOT EXISTS home(k TEXT PRIMARY KEY, t INTEGER, v TEXT, send INTEGER, row TEXT)");
        d.execSQL("CREATE INDEX IF NOT EXISTS home_r ON home(row)");
        d.execSQL("CREATE TABLE IF NOT EXISTS guide(service INTEGER, epg TEXT, names TEXT, PRIMARY KEY(service, epg))");
        d.execSQL("CREATE TABLE IF NOT EXISTS kept(k TEXT PRIMARY KEY, t INTEGER, v TEXT)");
        d.execSQL("CREATE TABLE IF NOT EXISTS touched(tab TEXT, who INTEGER, key TEXT, old INTEGER, PRIMARY KEY(tab, who, key))");
        for (String[] t : new String[][]{{"w_in", "INSERT", "watched", "NEW"}, {"w_out", "DELETE", "watched", "OLD"}, {"w_ver", "UPDATE OF ver", "watched", "NEW"}, {"s_in", "INSERT", "saved", "NEW"}, {"s_out", "DELETE", "saved", "OLD"}}) {
            boolean w = t[2].equals("watched");
            d.execSQL("CREATE TRIGGER IF NOT EXISTS told_" + t[0] + " AFTER " + t[1] + " ON " + t[2] + " WHEN " + (w ? t[3] + "." + TOLD : t[3] + ".list IN ('mine','fav')")
                    + " BEGIN INSERT OR REPLACE INTO touched(tab,who,key,old) VALUES(" + (w ? "'seen'" : t[3] + ".list") + "," + t[3] + ".who," + t[3] + ".key,0); END");
        }
    }

    /** Films and episodes; channels, recordings and past programmes stay on this TV. */
    static final String TOLD = "kind IN (1,2)";

    private static void add(SQLiteDatabase d, String table, String column) {
        try (Cursor c = d.rawQuery("PRAGMA table_info(" + table + ")", null)) { while (c.moveToNext()) if (c.getString(1).equals(column.split(" ")[0])) return; }
        d.execSQL("ALTER TABLE " + table + " ADD COLUMN " + column);
    }

    /** The names as they are read now. Raised whenever Titles learns something, so that stored lists profit without being fetched again. */
    private static final String NAMES = "6";
    private volatile boolean tidied, tidying;

    /** False while stored names are from an older version. They are shown as they are until tidy() is through; cleaning them while the lists are read takes more memory than a Fire TV has. */
    boolean tidied() { return tidied || (tidied = NAMES.equals(info("names", Long.MAX_VALUE))); }

    /** Once after such a change, behind everything else: the stored names of movies and shows go through Titles again, a few at a time. */
    boolean tidy() {
        synchronized (this) { if (tidied() || tidying) return false; tidying = true; }
        try {
            long t0 = System.nanoTime();
            SQLiteDatabase d = getWritableDatabase();
            int changed = 0;
            try (android.database.sqlite.SQLiteStatement u = d.compileStatement("UPDATE item SET name=?,year=?,lang=?,quality=?,extra=?,season=?,tag=? WHERE id=?")) {
                // The names are taken apart before anything is locked, and each piece is written at once, so nobody waits long.
                for (int from = 0, had = 1; had > 0; ) {
                    had = 0;
                    List<Object[]> l = new ArrayList<>();
                    try (Cursor c = d.rawQuery("SELECT id,kind,name,year,lang,quality,extra,season,tag FROM item WHERE id>? ORDER BY id LIMIT 500", new String[]{"" + from})) {
                        while (c.moveToNext()) {
                            had++;
                            from = c.getInt(0);
                            Item t = new Item();
                            t.kind = (byte) c.getInt(1); t.name = c.getString(2); t.year = (short) c.getInt(3); t.lang = (byte) c.getInt(4); t.quality = (byte) c.getInt(5); t.extra = (short) c.getInt(6); t.season = (byte) c.getInt(7); t.tag = c.getString(8);
                            if (clean(t)) l.add(new Object[]{t.name, (int) t.year, (int) t.lang, (int) t.quality, (int) t.extra, (int) t.season, t.tag, from});
                        }
                    }
                    if (l.isEmpty()) continue;
                    changed += l.size();
                    d.beginTransactionNonExclusive();
                    try {
                        for (Object[] r : l) {
                            for (int i = 0; i < r.length; i++) if (r[i] == null) u.bindNull(i + 1); else if (r[i] instanceof String) u.bindString(i + 1, (String) r[i]); else u.bindLong(i + 1, (Integer) r[i]);
                            u.executeUpdateDelete();
                        }
                        d.setTransactionSuccessful();
                    } finally { d.endTransaction(); }
                    android.os.SystemClock.sleep(40);              // the player and the lists go first
                }
            }
            if (android.util.Log.isLoggable("Couch", android.util.Log.DEBUG)) android.util.Log.d("Couch", changed + " names tidied in " + (System.nanoTime() - t0) / 1000000 + " ms");
            for (String table : new String[]{"watched", "saved"}) {
                String column = table.equals("saved") ? "name" : "title";
                List<String[]> l = new ArrayList<>();
                try (Cursor c = d.rawQuery("SELECT DISTINCT " + column + ",CAST(substr(key,instr(key,':')+1,1) AS INTEGER) FROM " + table, null)) {
                    while (c.moveToNext()) { Item t = new Item(); t.name = c.getString(0); t.kind = (byte) c.getInt(1); String was = t.name; if (clean(t)) l.add(new String[]{t.name, was, "%:" + t.kind + ":%"}); }
                }
                for (String[] r : l) d.execSQL("UPDATE " + table + " SET " + column + "=? WHERE " + column + "=? AND key LIKE ?", r);
            }
            info("names", NAMES);
            tidied = true;
            return true;
        } finally { tidying = false; }
    }

    /** Reads a stored name again; true when there was something to take out of it. */
    static boolean clean(Item t) {
        if (t.name == null || t.kind == Item.LIVE && t.name.indexOf('ˢ') < 0 && t.name.indexOf('ᶠ') < 0) return false;       // channels keep their names, but for marks once read by half
        Titles.Name n = Titles.safe(t.name, t.kind);
        if (n.title.equals(t.name)) return false;
        t.name = n.title;
        if (n.year > 0 && (t.year == 0 || (t.extra & Titles.GUESS) != 0)) { t.year = (short) n.year; t.extra &= ~Titles.GUESS; }
        if (n.lang > 0) t.lang = (byte) n.lang;
        if (n.quality > t.quality) t.quality = (byte) n.quality;
        if (n.season > 0) t.season = (byte) n.season;
        if (t.tag == null) t.tag = n.tag;
        t.extra |= n.extra;
        return true;
    }

    /** Held while lists are read or replaced, so that nobody reads half of the old and half of the new. */
    final Object lists = new Object();

    // ---- services

    List<Service> services() {
        List<Service> l = new ArrayList<>();
        Map<Integer, String> ways = new HashMap<>();
        try (Cursor c = getReadableDatabase().rawQuery("SELECT id,kind,name,server,user,pass,guide,foundguide,zone,status,expires,screens,used,updated,hls,more,way,off,ids,sid FROM service ORDER BY id", null)) {
            while (c.moveToNext()) {
                Service s = new Service();
                s.id = c.getInt(0); s.kind = c.getString(1); s.name = c.getString(2); s.server = c.getString(3); s.user = c.getString(4); s.pass = c.getString(5);
                s.guide = c.getString(6); s.foundGuide = c.getString(7); s.zone = c.getString(8); s.status = c.getString(9);
                s.expires = c.getLong(10); s.screens = c.getInt(11); s.used = c.getInt(12); s.updated = c.getLong(13); s.hls = c.getInt(14) == 1;
                s.more = c.isNull(15) ? "" : c.getString(15);
                if (!c.isNull(16)) ways.put(s.id, c.getString(16));
                s.off = c.getInt(17) == 1;
                s.ids = c.isNull(18) ? "" : c.getString(18);
                s.sid = c.isNull(19) ? "" : c.getString(19);
                l.add(s);
            }
        }
        // Worked out once and kept: a changed password does not make it another service.
        for (Service s : l) if (s.sid.isEmpty() && !(s.sid = Records.sid(s)).isEmpty()) getWritableDatabase().execSQL("UPDATE service SET sid=? WHERE id=?", new Object[]{s.sid, s.id});
        Ways.set(l, ways);
        Keys.set(l);
        return l;
    }

    /** Writes it, and gives a new one its number. One Home is one service: whoever adds it a second time writes the first. */
    void save(Service s) {
        ContentValues v = values(s);
        SQLiteDatabase d = getWritableDatabase();
        d.beginTransaction();
        try {
            if (s.folder() && (s.id == 0 || !any("SELECT 1 FROM service WHERE id=?", "" + s.id))) { int had = home(s); if (had > 0) s.id = had; }
            if (s.id == 0 || d.update("service", v, "id=?", new String[]{"" + s.id}) == 0) {
                if (s.id > 0) v.put("id", s.id);
                s.id = (int) d.insert("service", null, v);
            }
            d.setTransactionSuccessful();
        } finally { d.endTransaction(); }
    }
    /** For what ran while the service may have been taken out: that does not bring it back. False when it is gone. */
    boolean keep(Service s) { return getWritableDatabase().update("service", values(s), "id=?", new String[]{"" + s.id}) > 0; }

    /** The number this Home has as a service here, or 0. */
    int home(Service s) {
        for (Service o : services()) if (o.folder() && (o.ids.isEmpty() || HomeFilms.home(o).equals(HomeFilms.home(s)))) return o.id;
        return 0;
    }

    /**
     * Puts a Home that stands here twice together, with what was watched and saved on either; the later place counts. Gives the numbers that are free now.
     * Up to 0.3.0 two that wrote at the same moment could make two of it.
     */
    List<Integer> single() {
        List<Integer> free = new ArrayList<>();
        java.util.Map<String, Integer> one = new java.util.HashMap<>();
        List<Service> l = new ArrayList<>();
        for (Service s : services()) if (s.folder() && !s.ids.isEmpty()) l.add(s);
        java.util.Collections.sort(l, (a, b) -> (a.updated > 0) != (b.updated > 0) ? a.updated > 0 ? -1 : 1 : a.id - b.id);
        for (Service s : l) {
            Integer to = one.get(HomeFilms.home(s));
            if (to == null) { one.put(HomeFilms.home(s), s.id); continue; }
            SQLiteDatabase d = getWritableDatabase();
            d.beginTransaction();
            try {
                String all = s.id + ":%", rest = "'" + to + "'||substr(%s," + ((s.id + "").length() + 1) + ")";
                for (String t : new String[]{"watched", "saved"}) {
                    String key = String.format(rest, "x.key"), same = " AND x.who=" + t + ".who" + (t.equals("saved") ? " AND x.list=saved.list" : "");
                    d.execSQL("DELETE FROM " + t + " WHERE EXISTS(SELECT 1 FROM " + t + " x WHERE x.key LIKE ? AND " + key + "=" + t + ".key AND x.time>" + t + ".time" + same + ")", new Object[]{all});
                    d.execSQL("UPDATE OR IGNORE " + t + " SET key=" + String.format(rest, "key") + " WHERE key LIKE ?", new Object[]{all});
                }
                for (String c : new String[]{"parent", "ver"}) d.execSQL("UPDATE watched SET " + c + "=" + String.format(rest, c) + " WHERE " + c + " LIKE ?", new Object[]{all});
                remove(s.id);
                d.setTransactionSuccessful();
            } finally { d.endTransaction(); }
            free.add(s.id);
        }
        return free;
    }

    private static ContentValues values(Service s) {
        ContentValues v = new ContentValues();
        v.put("kind", s.kind); v.put("name", s.name); v.put("server", s.server); v.put("user", s.user); v.put("pass", s.pass); v.put("guide", s.guide); v.put("foundguide", s.foundGuide);
        v.put("zone", s.zone); v.put("status", s.status); v.put("expires", s.expires); v.put("screens", s.screens); v.put("used", s.used); v.put("updated", s.updated); v.put("hls", s.hls ? 1 : 0); v.put("more", s.more); v.put("ids", s.ids);
        if (!s.sid.isEmpty()) v.put("sid", s.sid);
        return v;
    }

    /** The address in use, also after a restart. */
    void way(int service, String address) {
        Ways.use(service, address);
        ContentValues v = new ContentValues();
        v.put("way", address);
        getWritableDatabase().update("service", v, "id=?", new String[]{"" + service});
    }

    /** On its own, so that an update that began before does not switch it back. */
    void off(int service, boolean off) { getWritableDatabase().execSQL("UPDATE service SET off=? WHERE id=?", new Object[]{off ? 1 : 0, service}); }

    void remove(int service) {
        Ways.drop(service);
        SQLiteDatabase d = getWritableDatabase();
        d.beginTransaction();
        try {
            for (String t : new String[]{"cat", "item", "part", "prog", "guide"}) d.delete(t, "service=?", new String[]{"" + service});
            d.delete("service", "id=?", new String[]{"" + service});
            for (String t : new String[]{"saved", "watched", "info", "mark"}) d.delete(t, "key LIKE ?", new String[]{service + ":%"});
            d.delete("todo", "service=? AND state IN ('wait')", new String[]{"" + service});
            // Its lists went with it, not because somebody removed them: at home they stay.
            d.delete("touched", "key LIKE ?", new String[]{service + ":%"});
            d.execSQL("UPDATE home SET row=NULL WHERE row LIKE ?", new Object[]{"%|" + service + ":%"});
            d.setTransactionSuccessful();
        } finally {
            d.endTransaction();
        }
    }

    // ---- categories

    List<Cat> cats() {
        List<Cat> l = new ArrayList<>();
        try (Cursor c = getReadableDatabase().rawQuery("SELECT service,kind,id,name,lang,genres,adult,hidden,n FROM cat ORDER BY service,kind,ord", null)) {
            while (c.moveToNext()) {
                Cat k = new Cat();
                k.service = c.getInt(0); k.kind = (byte) c.getInt(1); k.id = c.getString(2); k.name = c.getString(3); k.lang = c.getInt(4);
                k.genres = c.getInt(5); k.adult = c.getInt(6) == 1; k.hidden = c.getInt(7) == 1; k.count = c.getInt(8);
                l.add(k);
            }
        }
        return l;
    }

    void hide(List<Cat> cats) {
        SQLiteDatabase d = getWritableDatabase();
        d.beginTransaction();
        try {
            for (Cat c : cats) d.execSQL("UPDATE cat SET hidden=? WHERE service=? AND kind=? AND id=?", new Object[]{c.hidden ? 1 : 0, c.service, c.kind, c.id});
            d.setTransactionSuccessful();
        } finally {
            d.endTransaction();
        }
    }

    // ---- details of one title, read when needed

    /** icon, ext, url, about */
    String[] more(int item) {
        try (Cursor c = getReadableDatabase().rawQuery("SELECT icon,ext,url,about FROM item WHERE id=?", new String[]{"" + item})) {
            return c.moveToNext() ? new String[]{c.getString(0), c.getString(1), c.getString(2), c.getString(3)} : new String[4];
        }
    }

    String info(String key, long maxAge) {
        try (Cursor c = getReadableDatabase().rawQuery("SELECT json FROM info WHERE key=? AND time>?", new String[]{key, "" + (System.currentTimeMillis() - maxAge)})) {
            return c.moveToNext() ? c.getString(0) : null;
        } catch (RuntimeException e) { return null; }             // a very long answer does not fit in Android's window
    }

    void info(String key, String json) {
        ContentValues v = new ContentValues();
        v.put("key", key); v.put("json", json); v.put("time", System.currentTimeMillis());
        getWritableDatabase().replace("info", null, v);
    }

    /** Pictures go by the address of their server, which has another one now. */
    void moved(int service, String was, String now) {
        SQLiteDatabase d = getWritableDatabase();
        for (String c : new String[]{"icon", "url"}) d.execSQL("UPDATE item SET " + c + "=replace(" + c + ",?,?) WHERE service=? AND " + c + " LIKE ?", new Object[]{was, now, service, was + "%"});
        for (String t : new String[]{"watched", "saved"}) d.execSQL("UPDATE " + t + " SET icon=replace(icon,?,?) WHERE icon LIKE ?", new Object[]{was, now, was + "%"});
        unsaid(service);
    }
    /** What titles of a service said about themselves: they are asked again. */
    void unsaid(int service) { getWritableDatabase().delete("info", "key LIKE ?", new String[]{service + ":%"}); }

    void about(int item, String about) { getWritableDatabase().execSQL("UPDATE item SET about=? WHERE id=?", new Object[]{about, item}); }

    // ---- guide

    List<Show> shows(int service, String epg, long from, long to) {
        List<Show> l = new ArrayList<>();
        if (epg == null || epg.isEmpty()) return l;
        try (Cursor c = getReadableDatabase().rawQuery("SELECT start,stop,title,text FROM prog WHERE service=? AND epg=? AND start<? AND start>? AND stop>? ORDER BY start",
                new String[]{"" + service, epg, "" + to, "" + (from - 12 * 3600000L), "" + from})) {
            long end = 0;
            while (c.moveToNext()) {
                Show s = new Show();
                s.start = c.getLong(0); s.stop = c.getLong(1); s.title = c.getString(2); s.text = c.getString(3);
                if (s.start < end) continue;                // services sometimes send the same hour twice
                end = s.stop;
                l.add(s);
            }
        }
        return l;
    }

    /** When the guide runs out for half of the channels, or 0 without a guide. */
    long guideEnds(int service) {
        List<Long> l = new ArrayList<>();
        try (Cursor c = getReadableDatabase().rawQuery("SELECT MAX(stop) FROM prog WHERE service=? GROUP BY epg", new String[]{"" + service})) { while (c.moveToNext()) l.add(c.getLong(0)); }
        java.util.Collections.sort(l);
        return l.isEmpty() ? 0 : l.get(l.size() / 2);
    }

    boolean hasGuide() {
        try (Cursor c = getReadableDatabase().rawQuery("SELECT 1 FROM prog WHERE service>0 LIMIT 1", null)) { return c.moveToNext(); }
    }

    /** Guides that somebody chose for a channel of this service (ChannelRules). */
    java.util.Set<String> chosen(String sid) {
        java.util.Set<String> l = new java.util.HashSet<>();
        try (Cursor c = getReadableDatabase().rawQuery("SELECT v FROM home WHERE v IS NOT NULL AND k LIKE ?", new String[]{"chan|" + sid + "|%"})) {
            while (c.moveToNext()) try { String g = ChannelRules.str(new org.json.JSONObject(c.getString(0)), "guide"); if (!g.isEmpty()) l.add(g); } catch (org.json.JSONException e) { /* nothing that can be read */ }
        }
        return l;
    }

    /** What the channels of a guide are called there, to choose one by hand. */
    void named(int service, java.util.Map<String, java.util.Set<String>> names) {
        SQLiteDatabase d = getWritableDatabase();
        d.beginTransactionNonExclusive();
        try {
            d.delete("guide", "service=?", new String[]{"" + service});
            for (java.util.Map.Entry<String, java.util.Set<String>> e : names.entrySet()) d.execSQL("INSERT INTO guide(service,epg,names) VALUES(?,?,?)", new Object[]{service, e.getKey(), String.join("\n", e.getValue())});
            d.setTransactionSuccessful();
        } finally { d.endTransaction(); }
    }
    List<Guess.Name> guides(int service) {
        List<Guess.Name> l = new ArrayList<>();
        try (Cursor c = getReadableDatabase().rawQuery("SELECT epg,names FROM guide WHERE service=? ORDER BY epg", new String[]{"" + service})) { while (c.moveToNext()) l.add(new Guess.Name(c.getString(0), java.util.Arrays.asList(c.getString(1).split("\n")))); }
        return l;
    }

    /** Guides that channels of a service have, by the names of those channels. */
    List<Guess.Name> used(int service) {
        List<Guess.Name> l = new ArrayList<>();
        try (Cursor c = getReadableDatabase().rawQuery("SELECT epg,MIN(name) FROM item WHERE service=? AND kind=0 AND epg IS NOT NULL GROUP BY epg", new String[]{"" + service})) { while (c.moveToNext()) l.add(new Guess.Name(c.getString(0), java.util.Collections.singletonList(c.getString(1)))); }
        return l;
    }

    static final class Soon { int service; String epg; Show show; }

    /** Programmes on now or soon whose title has these words. */
    List<Soon> soon(String words, long from, long to, int max) { return soon(words, from, to, max, () -> false); }
    List<Soon> soon(String words, long from, long to, int max, java.util.function.BooleanSupplier stop) {
        List<Soon> l = new ArrayList<>();
        try (Cursor c = getReadableDatabase().rawQuery("SELECT service,epg,start,stop,title,text FROM prog WHERE service>0 AND stop>? AND start<? AND title LIKE ? ESCAPE '\\'" + channels() + " ORDER BY start LIMIT " + max,
                new String[]{"" + from, "" + to, "%" + words.replace("\\", "").replace("%", "\\%").replace("_", "\\_") + "%"})) {
            while (!stop.getAsBoolean() && c.moveToNext()) {
                Soon s = new Soon();
                s.service = c.getInt(0); s.epg = c.getString(1); s.show = new Show();
                s.show.start = c.getLong(2); s.show.stop = c.getLong(3); s.show.title = c.getString(4); s.show.text = c.getString(5);
                l.add(s);
            }
        }
        return l;
    }

    /** What each person may see, and who watches now. */
    java.util.function.IntFunction<Limits> limits = w -> new Limits();
    java.util.function.IntSupplier me = () -> 0;
    /** The languages the person here wants titles in, the first one most: of several copies that one stands for all. */
    java.util.function.Supplier<int[]> tongues = () -> new int[]{Titles.spoken(java.util.Locale.getDefault().getLanguage()), 1};
    private String channels() { String w = limits.apply(me.getAsInt()).where(); return w.isEmpty() ? "" : " AND service||'/'||epg IN (SELECT service||'/'||epg FROM item WHERE service IN (SELECT id FROM service) AND kind=0 AND epg IS NOT NULL" + w + ")"; }

    /** For this person nothing is written now, or null. What comes from other devices is, always inside a transaction. */
    volatile Integer still;
    private boolean still(int who) { Integer s = still; return s != null && s == who && !getWritableDatabase().inTransaction(); }

    // ---- lists, each person's own

    static final String MINE = "mine", FAV = "fav";

    /** Not what belongs to a service that is switched off. */
    private static final String ON = " AND CAST(substr(key,1,instr(key,':')-1) AS INTEGER) NOT IN (SELECT id FROM service WHERE off=1)";

    List<Saved> saved(int who, String list) {
        List<Saved> l = new ArrayList<>();
        try (Cursor c = getReadableDatabase().rawQuery("SELECT list,key,name,icon,time FROM saved WHERE who=?" + (list == null ? "" : " AND list=?") + ON + limits.apply(who).key("saved.key") + " ORDER BY time DESC",
                list == null ? new String[]{"" + who} : new String[]{"" + who, list})) {
            while (c.moveToNext()) {
                Saved s = new Saved();
                s.list = c.getString(0); s.key = c.getString(1); s.name = c.getString(2); s.icon = c.getString(3); s.time = c.getLong(4);
                l.add(s);
            }
        }
        return l;
    }

    /** Lists the person made, such as "Date night". */
    List<String> lists(int who) {
        List<String> l = new ArrayList<>();
        try (Cursor c = getReadableDatabase().rawQuery("SELECT list, MIN(time) FROM saved WHERE who=? AND list NOT IN ('mine','fav') GROUP BY list ORDER BY 2", new String[]{"" + who})) {
            while (c.moveToNext()) l.add(c.getString(0));
        }
        return l;
    }

    boolean has(int who, String list, String key) {
        try (Cursor c = getReadableDatabase().rawQuery("SELECT 1 FROM saved WHERE who=? AND list=? AND key=?", new String[]{"" + who, list, key})) { return c.moveToNext(); }
    }

    void put(int who, String list, String key, String name, String icon, boolean in) { put(who, list, key, name, icon, in, System.currentTimeMillis()); }
    void put(int who, String list, String key, String name, String icon, boolean in, long time) {
        if (still(who)) return;
        SQLiteDatabase d = getWritableDatabase();
        if (!in) { d.delete("saved", "who=? AND list=? AND key=?", new String[]{"" + who, list, key}); wrote.run(); return; }
        ContentValues v = new ContentValues();
        v.put("who", who); v.put("list", list); v.put("key", key); v.put("name", name); v.put("icon", icon); v.put("time", time);
        d.replace("saved", null, v);
        wrote.run();
    }

    Saved saved(int who, String list, String key) {
        try (Cursor c = getReadableDatabase().rawQuery("SELECT name,icon,time FROM saved WHERE who=? AND list=? AND key=?", new String[]{"" + who, list, key})) {
            if (!c.moveToNext()) return null;
            Saved s = new Saved();
            s.list = list; s.key = key; s.name = c.getString(0); s.icon = c.getString(1); s.time = c.getLong(2);
            return s;
        }
    }

    void renameList(int who, String list, String to) { if (!still(who)) getWritableDatabase().execSQL("UPDATE OR REPLACE saved SET list=? WHERE who=? AND list=?", new Object[]{to, who, list}); }
    void removeList(int who, String list) { if (!still(who)) getWritableDatabase().delete("saved", "who=? AND list=?", new String[]{"" + who, list}); }

    // ---- what was watched, and where it stopped

    private List<Watched> watched(String where, String... args) {
        List<Watched> l = new ArrayList<>();
        try (Cursor c = getReadableDatabase().rawQuery("SELECT key,parent,title,sub,icon,kind,pos,len,time,done,ver FROM watched WHERE " + where, args)) {
            while (c.moveToNext()) {
                Watched w = new Watched();
                w.key = c.getString(0); w.parent = c.getString(1); w.title = c.getString(2); w.sub = c.getString(3); w.icon = c.getString(4); w.kind = (byte) c.getInt(5);
                w.pos = c.getInt(6); w.len = c.getInt(7); w.time = c.getLong(8); w.done = c.getInt(9) == 1; w.ver = c.getString(10);
                l.add(w);
            }
        }
        return l;
    }

    interface Ask { boolean yes(); }
    /** Whether adult titles may be named now. */
    Ask open = () -> true;

    /** Newest first, without adult titles while they are locked. */
    List<Watched> recent(int who, int max) {
        String k = "(CASE WHEN key LIKE 'rec:%' THEN ifnull((SELECT todo.key FROM todo WHERE todo.id=CAST(substr(watched.key,5) AS INTEGER)),'') WHEN parent<>'' THEN parent WHEN instr(key,'@')>0 THEN substr(key,1,instr(key,'@')-1) ELSE key END)";
        return watched("who=?" + (open.yes() ? "" : " AND NOT EXISTS (SELECT 1 FROM item WHERE service=CAST(substr(" + k + ",1,instr(" + k + ",':')-1) AS INTEGER) AND kind=CAST(substr(" + k + ",instr(" + k + ",':')+1,1) AS INTEGER) AND xid=substr("
                + k + ",instr(" + k + ",':')+3) AND adult=1)") + ON + limits.apply(who).key(k) + " ORDER BY time DESC LIMIT " + max, "" + who);
    }
    Watched one(int who, String key) { List<Watched> l = watched("who=? AND key=?", "" + who, key); return l.isEmpty() ? null : l.get(0); }

    Map<String, Watched> parts(int who, String show) {
        Map<String, Watched> m = new HashMap<>();
        for (Watched w : watched("who=? AND parent=?", "" + who, show)) m.put(w.key, w);
        return m;
    }

    void watch(int who, Watched w) {
        if (still(who)) return;
        ContentValues v = new ContentValues();
        v.put("who", who); v.put("key", w.key); v.put("parent", w.parent); v.put("title", w.title); v.put("sub", w.sub); v.put("icon", w.icon); v.put("kind", w.kind);
        v.put("pos", w.pos); v.put("len", w.len); v.put("time", w.time); v.put("done", w.done ? 1 : 0); v.put("ver", w.ver);
        getWritableDatabase().replace("watched", null, v);
        heard.run(); wrote.run();
    }

    /** A list that Home keeps too is different now. */
    volatile Runnable wrote = () -> { };
    /** Something was watched, marked or forgotten here. */
    volatile Runnable heard = () -> { };
    /** What was removed from the lists here is still seen on the user's own server; only its place there goes. */
    void leave(int who) { if (!still(who)) left(who, " AND done=1"); }
    /** With all: a whole history was cleared, and nothing changes on the server. */
    private void left(int who, String which) { getWritableDatabase().execSQL("UPDATE mark SET gone=1 WHERE who=?" + which + " AND row NOT IN (SELECT key FROM watched WHERE who=?)", new Object[]{who, who}); }
    /** Films and episodes, for comparing with a server. */
    List<Watched> films(int who) { return watched("who=? AND kind IN (1,2)", "" + who); }

    /** Removed on another device: that says nothing to the user's own server. */
    void cut(int who, String key) {
        getWritableDatabase().delete("watched", "who=? AND key=?", new String[]{"" + who, key});
        getWritableDatabase().execSQL("UPDATE mark SET gone=1 WHERE who=? AND row=?", new Object[]{who, key});
    }

    boolean any(String sql, String... args) { try (Cursor c = getReadableDatabase().rawQuery(sql + " LIMIT 1", args)) { return c.moveToNext(); } }

    /** Another version of something plays from now on; its place stays. */
    void version(int who, String key, String ver) {
        if (still(who)) return;
        ContentValues v = new ContentValues();
        v.put("ver", ver);
        getWritableDatabase().update("watched", v, "who=? AND key=?", new String[]{"" + who, key});
    }
    /** A version was chosen for the whole title: what played before no longer counts. */
    void anyVersion(int who, Item t) { if (still(who)) return; for (Item v = t; v != null; v = v.next) getWritableDatabase().execSQL("UPDATE watched SET ver=NULL WHERE who=? AND (key=? OR parent=?)", new Object[]{who, v.key(), v.key()}); wrote.run(); }

    void unwatch(int who, String key) { if (still(who)) return; getWritableDatabase().delete("watched", "who=? AND (key=? OR parent=?)", new String[]{"" + who, key, key}); heard.run(); wrote.run(); }
    /** Whether anything of a title was watched, in any of its versions. */
    boolean seen(int who, Item t) {
        for (Item v = t; v != null; v = v.next) if (!watched("who=? AND (key=? OR parent=?) LIMIT 1", "" + who, v.key(), v.key()).isEmpty()) return true;
        return false;
    }
    /** Every trace of a title: all versions, all episodes. */
    void unwatch(int who, Item t) { for (Item v = t; v != null; v = v.next) unwatch(who, v.key()); }
    void unwatchAll(int who, int service) { if (still(who)) return; getWritableDatabase().delete("watched", "who=? AND key LIKE ?", new String[]{"" + who, service + ":%"}); left(who, ""); wrote.run(); }

    void unwatchAll(int who) { if (still(who)) return; getWritableDatabase().delete("watched", "who=?", new String[]{"" + who}); left(who, ""); wrote.run(); }

    void forget(int who) {
        getWritableDatabase().delete("saved", "who=?", new String[]{"" + who});
        getWritableDatabase().delete("watched", "who=?", new String[]{"" + who});
        for (String k : KEPT) getWritableDatabase().delete("kept", "k=? OR k LIKE ?", new String[]{k + "|" + who, k + "|" + who + "|%"});
        left(who, "");
        wrote.run();
    }

    // ---- limits, PINs, minutes watched and extra minutes, under the names they have in docs/home.md: "limit|5", "used|5|2027-01-16|<device>".
    // They work without LectusPlay Home; with it, every device has them.

    // "login|5" is what somebody signs in with, made before there was a home: never a record, it goes there by itself (Home.setUp, Home.bring).

    static final String[] KEPT = {"limit", "pin", "used", "more", "login"};
    org.json.JSONObject kept(String key) { return keptAll(key).get(key); }
    /** All whose key begins like this. */
    java.util.Map<String, org.json.JSONObject> keptAll(String start) {
        java.util.Map<String, org.json.JSONObject> m = new java.util.TreeMap<>();
        try (Cursor c = getReadableDatabase().rawQuery("SELECT k,v FROM kept WHERE substr(k,1,?)=?", new String[]{"" + start.length(), start})) {
            while (c.moveToNext()) try { m.put(c.getString(0), new org.json.JSONObject(c.getString(1))); } catch (org.json.JSONException e) { Tv.log("kept", e); }
        }
        return m;
    }
    /** Null takes it out. */
    void keep(String key, org.json.JSONObject v) { keep(key, v == null ? null : v.toString(), System.currentTimeMillis()); wrote.run(); }
    void keep(String key, String v, long time) {
        if (v == null) getWritableDatabase().delete("kept", "k=?", new String[]{key});
        else getWritableDatabase().execSQL("INSERT OR REPLACE INTO kept(k,t,v) VALUES(?,?,?)", new Object[]{key, time, v});
    }

    /** Minutes of a day count for a week. */
    void old(String day) { getWritableDatabase().execSQL("DELETE FROM kept WHERE (k LIKE 'used|%' OR k LIKE 'more|%') AND substr(substr(k,6),instr(substr(k,6),'|')+1,10)<?", new Object[]{day}); }

    /** What a title's own page said about the age it is for. */
    void age(Item t, Integer age) {
        if (age == null) return;
        ContentValues v = new ContentValues();
        v.put("age", age);
        if (getWritableDatabase().update("item", v, "service=? AND kind=? AND xid=? AND age IS NOT ?", new String[]{"" + t.service, "" + t.kind, t.xid, "" + age}) > 0) info("ages", "" + System.currentTimeMillis());
    }
    /** How many films and shows there are whose age is not known, and how many in all. */
    int[] unrated() { try (Cursor c = getReadableDatabase().rawQuery("SELECT COUNT(*)-COUNT(age),COUNT(*) FROM item WHERE +service>0 AND +kind>0", null)) { c.moveToNext(); return new int[]{c.getInt(0), c.getInt(1)}; } }

    // ---- recordings and reminders

    List<Todo> todos() { return todos(new Limits()); }
    /** Only from channels that this person has. */
    List<Todo> todos(Limits of) {
        List<Todo> l = new ArrayList<>();
        try (Cursor c = getReadableDatabase().rawQuery("SELECT id,record,service,key,channel,title,start,stop,state,file,bytes,note FROM todo WHERE 1" + of.key("todo.key") + " ORDER BY start", null)) {
            while (c.moveToNext()) {
                Todo t = new Todo();
                t.id = c.getLong(0); t.record = c.getInt(1) == 1; t.service = c.getInt(2); t.key = c.getString(3); t.channel = c.getString(4); t.title = c.getString(5);
                t.start = c.getLong(6); t.stop = c.getLong(7); t.state = c.getString(8); t.file = c.getString(9); t.bytes = c.getLong(10); t.note = c.getString(11);
                l.add(t);
            }
        }
        return l;
    }

    /** Whether this title is one of those that the limits leave. */
    boolean sees(Limits of, String key) { String w = of.key("x.k"); return w.isEmpty() || DatabaseUtils.longForQuery(getReadableDatabase(), "SELECT COUNT(*) FROM (SELECT ? AS k) x WHERE 1" + w, new String[]{key}) > 0; }

    Todo todo(long id) { for (Todo t : todos()) if (t.id == id) return t; return null; }

    void save(Todo t) {
        ContentValues v = new ContentValues();
        v.put("record", t.record ? 1 : 0); v.put("service", t.service); v.put("key", t.key); v.put("channel", t.channel); v.put("title", t.title); v.put("start", t.start); v.put("stop", t.stop);
        v.put("state", t.state); v.put("file", t.file); v.put("bytes", t.bytes); v.put("note", t.note);
        if (t.id > 0) getWritableDatabase().update("todo", v, "id=?", new String[]{"" + t.id});
        else t.id = getWritableDatabase().insert("todo", null, v);
    }

    void drop(Todo t) { getWritableDatabase().delete("todo", "id=?", new String[]{"" + t.id}); }
}
