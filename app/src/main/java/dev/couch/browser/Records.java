package dev.couch.browser;

import android.content.ContentValues;
import android.database.Cursor;
import android.database.sqlite.SQLiteDatabase;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collection;
import java.util.HashMap;
import java.util.HashSet;
import java.util.IdentityHashMap;
import java.util.Iterator;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeSet;

/**
 * What the devices of one home tell each other, as docs/home.md has it: the lists here become records, and records become lists again.
 * Triggers in the database note every row that changes, whoever changes it, so nothing is missed and nothing is searched through.
 * Off the screen's thread, and one at a time.
 */
final class Records {
    /** What takes part, in the order of the switches. */
    static final int SEEN = 0, LIST = 1, SERVICE = 2, SETTING = 3;
    /** Where a record stands here: in step, or still to be done. Titles have their row in the lists instead. */
    private static final String HERE = "here", NEW = "new";
    static final int MOST = 1000;
    private static final int PIECE = 200, LONG = 60 << 10;

    static final class Rec {
        String k, v, row;
        long t;
        Rec(String k, long t, String v) { this.k = k; this.t = t; this.v = v; }
        String who() { return k.split("\\|", 3)[1]; }
        /** The part after the person. */
        String rest() { return k.split("\\|", 3)[2]; }
        JSONObject json() { try { return v == null ? new JSONObject() : new JSONObject(v); } catch (JSONException e) { return new JSONObject(); } }
    }

    private final Tv tv;
    private final TvDb db;
    final boolean[] on = {true, true, true, false};
    /** How far the clock at home is before this one. */
    volatile long ahead;
    /** Another person sat down: what they watched last comes first. */
    volatile boolean person;
    /** Something in Continue is different now. */
    boolean went;
    /** Asked for already since the start. */
    private final Set<String> asked = new HashSet<>();

    Records(Tv tv) { this.tv = tv; db = tv.db; }

    long now() { return System.currentTimeMillis() + ahead; }

    // ---------------------------------------------------------------- the rule

    static String sid(String of) {
        try {
            byte[] h = java.security.MessageDigest.getInstance("SHA-256").digest(of.getBytes(StandardCharsets.UTF_8));
            StringBuilder b = new StringBuilder();
            for (int i = 0; i < 8; i++) b.append(Character.forDigit(h[i] >> 4 & 15, 16)).append(Character.forDigit(h[i] & 15, 16));
            return b.toString();
        } catch (java.security.NoSuchAlgorithmException e) { throw new IllegalStateException(e); }
    }

    /** The name of a service on every device; empty as long as its own server has not said who it is. */
    static String sid(TvDb.Service s) {
        switch (s.kind) {
            case "xtream": return sid(s.portal() ? Portal.name(s) : "xtream\n" + s.user + "\n" + s.pass);
            case "m3u": return sid("m3u\n" + s.server);
            case "link": return sid("link");
            case "folder": { String id = s.ids.split("\n")[0]; return id.isEmpty() ? "" : sid("folder\n" + id); }
            case "jellyfin": { String[] p = s.ids.split("\n"); return p.length < 2 || p[0].isEmpty() ? "" : sid((s.plex() ? "plex\n" : "jellyfin\n") + p[0] + "\n" + p[1]); }
            default: return "";
        }
    }

    /** The same text on every device: names in order, no spaces. */
    static String text(Object o) { StringBuilder b = new StringBuilder(); text(b, o); return b.toString(); }
    private static void text(StringBuilder b, Object o) {
        if (o == null || o == JSONObject.NULL) b.append("null");
        else if (o instanceof JSONObject) {
            // In the order of their bytes, which for names like these is that of their letters.
            TreeSet<String> names = new TreeSet<>(Records::bytes);
            for (Iterator<String> i = ((JSONObject) o).keys(); i.hasNext(); ) names.add(i.next());
            String sep = "{";
            for (String n : names) { b.append(sep); quote(b, n); text(b.append(':'), ((JSONObject) o).opt(n)); sep = ","; }
            b.append(names.isEmpty() ? "{}" : "}");
        } else if (o instanceof JSONArray) {
            JSONArray a = (JSONArray) o;
            b.append('[');
            for (int i = 0; i < a.length(); i++) text(i > 0 ? b.append(',') : b, a.opt(i));
            b.append(']');
        } else if (o instanceof Number || o instanceof Boolean) b.append(o);
        else quote(b, String.valueOf(o));
    }

    private static void quote(StringBuilder b, String s) {
        b.append('"');
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            int e = "\"\\\b\f\n\r\t".indexOf(c);
            if (e >= 0) b.append('\\').append("\"\\bfnrt".charAt(e));
            else if (c < ' ') b.append(String.format("\\u%04x", (int) c));
            else b.append(c);
        }
        b.append('"');
    }

    /** The order of their bytes, which every language has alike. */
    static int bytes(String a, String b) {
        byte[] x = a.getBytes(StandardCharsets.UTF_8), y = b.getBytes(StandardCharsets.UTF_8);
        for (int i = 0; i < x.length && i < y.length; i++) if (x[i] != y[i]) return (x[i] & 255) - (y[i] & 255);
        return x.length - y.length;
    }

    /** Above 0 when a wins over b: the later one, then the greater text; a removal is the smallest. */
    static int compare(long at, String a, long bt, String b) { return at != bt ? Long.compare(at, bt) : a == null || b == null ? (a == null ? 0 : 1) - (b == null ? 0 : 1) : bytes(a, b); }

    /** Title, and season x number for an episode. */
    static String[] parts(String rest) {
        int a = rest.indexOf(':'), b = rest.indexOf(':', a + 1), c = rest.lastIndexOf('|');
        if (a < 1 || b < 0) return null;
        if (!rest.startsWith("2", a + 1) || c < b || !rest.substring(c + 1).matches("\\d+x\\d+")) return new String[]{rest, null};
        return new String[]{rest.substring(0, c), rest.substring(c + 1)};
    }

    /** The number of a person here, or -1. */
    private static int who(String s) { try { return Math.max(-1, Integer.parseInt(s)); } catch (NumberFormatException e) { return -1; } }

    private boolean takes(String k) {
        int c = k.indexOf('|');
        switch (c < 0 ? "" : k.substring(0, c)) {
            case "seen": case "last": return on[SEEN];
            case "list": case "bell": return on[LIST];
            case "person": case "limit": case "pin": case "rule": return true;       // whom the rest belongs to and what they may do: no switch for that
            case "used": case "more": return !old(k);
            case "service": case "chan": case "share": return on[SERVICE];
            case "hide": case "group": case "order": case "episodes": return on[LIST];
            case "set": return on[SETTING];
            default: return false;
        }
    }

    static boolean old(String k) { return over(k, System.currentTimeMillis()); }
    /** Minutes of a day count for a week. */
    static boolean over(String k, long now) {
        if (!k.startsWith("used|") && !k.startsWith("more|")) return false;
        String[] p = k.split("\\|");
        java.util.Calendar c = java.util.Calendar.getInstance();
        c.setTimeInMillis(now);
        c.add(java.util.Calendar.DATE, -7);
        return p.length < 3 || !p[2].matches("\\d{4}-\\d\\d-\\d\\d") || p[2].compareTo(new java.text.SimpleDateFormat("yyyy-MM-dd", java.util.Locale.ROOT).format(c.getTime())) < 0;
    }

    /** The `hash` of a PIN as every device makes it: PBKDF2-HMAC-SHA256. Takes a moment: off the screen's thread. */
    static String pin(String digits, String salt) {
        try { return Login.hex(Login.slow(digits, Login.bytes(salt), 100000)); } catch (java.security.GeneralSecurityException e) { throw new IllegalStateException(e); }
    }

    // ---------------------------------------------------------------- what is kept here

    private SQLiteDatabase d() { return db.getWritableDatabase(); }

    private List<Rec> all(String where, String... args) {
        List<Rec> l = new ArrayList<>();
        try (Cursor c = d().rawQuery("SELECT k,t,v,row FROM home WHERE k<>'' AND " + where, args)) {
            while (c.moveToNext()) { Rec r = new Rec(c.getString(0), c.getLong(1), c.getString(2)); r.row = c.getString(3); l.add(r); }
        }
        return l;
    }
    Rec get(String k) { List<Rec> l = all("k=?", k); return l.isEmpty() ? null : l.get(0); }

    private void put(Rec r, boolean send) {
        ContentValues v = new ContentValues();
        v.put("k", r.k); v.put("t", r.t); v.put("v", r.v); v.put("row", r.row); v.put("send", send ? 1 : 0);
        d().replace("home", null, v);
    }
    private void row(Rec r, String row) { r.row = row; d().execSQL("UPDATE home SET row=? WHERE k=?", new Object[]{row, r.k}); }

    /** Something was changed here just now. */
    private void change(String k, JSONObject v, long t, String row) {
        String s = v == null ? null : text(v);
        if (k.getBytes(StandardCharsets.UTF_8).length > 1000 || s != null && s.getBytes(StandardCharsets.UTF_8).length > LONG) return;      // Home would refuse everything sent with it
        Rec had = get(k), r = new Rec(k, Math.max(1, had == null ? t : Math.max(t, had.t + 1)), s);
        r.row = row;
        put(r, true);
    }

    /** No first exchange has come to its end yet, or a kind was switched on since. */
    boolean first() { askAgain(); return rev() < 0; }
    long rev() { try (Cursor c = d().rawQuery("SELECT t FROM home WHERE k=''", null)) { return c.moveToNext() ? c.getLong(0) : -1; } }
    void rev(long n) { d().execSQL("INSERT OR REPLACE INTO home(k,t) VALUES('',?)", new Object[]{n}); }

    /** What was changed about channels stays, and is told to the next Home. */
    void forget() { d().delete("home", "NOT (" + LIVE + ")", null); d().execSQL("UPDATE home SET send=1,row=NULL"); d().delete("touched", null, null); asked.clear(); ruling = null; }

    /** Reading and writing both stop for what is off. When it comes back, both sides are compared from the start. */
    void take(int kind, boolean yes) {
        if (on[kind] == yes) return;
        on[kind] = yes;
        if (yes) { d().delete("home", "k=''", null); asked.clear(); return; }
        for (String k : kind == SEEN ? new String[]{"seen", "last"} : kind == LIST ? new String[]{"list", "bell", "hide", "group", "order", "episodes"} : kind == SERVICE ? new String[]{"service", "chan"} : new String[]{"set"}) d().delete("home", "k LIKE ?", new String[]{k + "|%"});
    }

    /** What Home does not know yet. */
    List<Rec> toSend() {
        List<Rec> l = all("send=1 LIMIT " + MOST), out = new ArrayList<>();
        int n = 0;
        for (Rec r : l) { n += r.k.length() + (r.v == null ? 0 : r.v.length()) + 60; if (n > 600000 && !out.isEmpty()) break; out.add(r); }
        return out;
    }
    // ---- channels as people want them: the records are all there is, nothing else is written from them

    static final String LIVE = "k LIKE 'chan|%' OR k LIKE 'hide|%' OR k LIKE 'group|%' OR k LIKE 'order|%' OR k LIKE 'episodes|%'";
    /** Some of them came from another device. */
    boolean lined;
    ChannelRules rules(int who) {
        Map<String, String> m = new HashMap<>();
        try (Cursor c = d().rawQuery("SELECT k,v FROM home WHERE v IS NOT NULL AND (" + LIVE + ")", null)) { while (c.moveToNext()) m.put(c.getString(0), c.getString(1)); }
        return new ChannelRules("" + who, m);
    }
    /** Something was changed here: the values as ChannelEdits gives them. */
    void put(Map<String, JSONObject> l) { in(() -> { for (Map.Entry<String, JSONObject> e : l.entrySet()) change(e.getKey(), e.getValue(), now(), null); }); }
    /** Somebody was removed. */
    void gone(int who) { in(() -> { for (Rec r : all("v IS NOT NULL AND (" + LIVE + ")")) if (!r.k.startsWith("chan|") && r.who().equals("" + who)) change(r.k, null, now(), null); }); }

    /** Up to 0.3.0 the records about channels were passed over, up to 0.3.1 those about admins: they are asked for once, with all others. */
    private void askAgain() {
        if (tv.prefs.getBoolean("home:rules", false)) return;
        if (rev() >= 0) d().delete("home", "k=''", null);
        tv.prefs.edit().putBoolean("home:channels", true).putBoolean("home:rules", true).apply();
    }

    private volatile Set<Integer> ruling;
    /** The admins beside the marked one. */
    Set<Integer> ruling() {
        Set<Integer> l = ruling;
        if (l != null) return l;
        l = new HashSet<>();
        for (Rec r : all("k LIKE 'rule|%' AND v IS NOT NULL")) if (r.json().optBoolean("admin") && who(r.who()) >= 0) l.add(who(r.who()));
        return ruling = l;
    }

    boolean waiting() { return tv.db.any("SELECT 1 FROM home WHERE send=1") || tv.db.any("SELECT 1 FROM touched"); }
    void sent(List<Rec> l) { in(() -> { for (Rec r : l) d().execSQL("UPDATE home SET send=0 WHERE k=? AND t=?", new Object[]{r.k, r.t}); }); }
    /** Home has lost what it had. */
    void sendAll() { d().execSQL("UPDATE home SET send=1 WHERE k<>'' AND k NOT LIKE 'rule|%'"); }

    private void in(Runnable r) {
        SQLiteDatabase d = d();
        d.beginTransactionNonExclusive();
        try { r.run(); d.setTransactionSuccessful(); } finally { d.endTransaction(); }
    }
    private interface Each<T> { void on(List<T> l); }
    /** A few at a time, so that whoever writes meanwhile does not wait long. */
    private <T> void pieces(List<T> l, Each<T> e) { for (int i = 0; i < l.size(); i += PIECE) { List<T> p = l.subList(i, Math.min(l.size(), i + PIECE)); in(() -> e.on(p)); } }

    // ---------------------------------------------------------------- from Home

    /** Takes in what came. Sent is what went out in the same call: about those Home has the last word, since it may have put their time right. */
    void take(JSONArray set, List<Rec> sent, boolean show) {
        Map<String, Long> mine = new HashMap<>();
        for (Rec r : sent) mine.put(r.k, r.t);
        List<Rec> came = new ArrayList<>();
        for (int i = 0; i < set.length(); i++) {
            JSONObject o = set.optJSONObject(i);
            if (o == null || !takes(o.optString("k"))) continue;
            JSONObject v = o.optJSONObject("v");
            came.add(new Rec(o.optString("k"), o.optLong("t"), v == null ? null : text(v)));
        }
        List<Rec> lost = new ArrayList<>();
        boolean rules = false;
        for (Rec r : came) rules |= r.k.startsWith("rule|");
        pieces(came, l -> {
            Set<String> rows = new LinkedHashSet<>();
            for (Rec r : l) {
                Rec had = get(r.k);
                boolean rule = r.k.startsWith("rule|"), word = rule || had != null && mine.containsKey(r.k) && mine.get(r.k) == had.t;      // who is an admin is only known there
                int c = had == null ? 1 : compare(r.t, r.v, had.t, had.v);
                if (c == 0) continue;
                if (c < 0 && !word) { put(had, true); continue; }
                boolean title = r.k.startsWith("seen|") || r.k.startsWith("list|");
                boolean same = had != null && java.util.Objects.equals(had.v, r.v);
                boolean live = ChannelRules.takes(r.k);
                lined |= live && !same;
                r.row = live || rule ? null : title || same ? had == null ? null : had.row : r.v == null && had == null ? null : NEW;
                put(r, false);
                if (title && !same) { if (r.row != null) rows.add(r.row); else if (r.v != null) lost.add(r); }
            }
            if (show) lay(rows);
        });
        if (rules) { ruling = null; limited.run(); }
        if (show) place(lost);
    }

    /** Puts titles into the lists. One that is not among the titles here is only kept. */
    private void place(List<Rec> l) {
        find(l);
        Set<String> rows = new LinkedHashSet<>();
        for (Rec r : l) if (r.row != null) rows.add(r.row);
        pieces(new ArrayList<>(rows), this::lay);
    }
    /** What was changed here at this moment is told first. */
    private void lay(Collection<String> rows) { for (String row : rows) if (!touched(row)) lay(row); }

    /** Looks each title up: itself, the version that was played, or one with the same name and year. */
    private void find(List<Rec> l) {
        Catalog c = tv.catalog;
        if (!tv.ready) return;
        Map<Rec, Item> found = new IdentityHashMap<>();
        Map<Rec, Discover.Card> cards = new IdentityHashMap<>();
        for (Rec r : l) {
            String[] p = r.row != null || r.v == null ? null : parts(r.rest());
            if (p == null) continue;
            JSONObject v = r.json();
            Item t = c.get(here(p[0]));
            if (t == null) t = c.get(here(v.optString("ver")));
            if (t != null) { found.put(r, t); continue; }
            byte kind = (byte) (p[0].charAt(p[0].indexOf(':') + 1) - '0');
            if (kind == Item.LIVE || v.optString("name").isEmpty()) continue;
            Discover.Card k = new Discover.Card();
            k.kind = kind; k.year = (short) v.optInt("year"); k.name = Titles.safe(v.optString("name"), kind).title;
            cards.put(r, k);
        }
        if (!cards.isEmpty()) { c.match(new ArrayList<>(cards.values())); for (Map.Entry<Rec, Discover.Card> e : cards.entrySet()) if (e.getValue().item != null) found.put(e.getKey(), e.getValue().item); }
        if (found.isEmpty()) return;
        Map<Item, Item> heads = new IdentityHashMap<>();
        for (Item t : found.values()) heads.put(t, null);
        for (List<Item> all : Arrays.asList(c.channels, c.movies, c.shows)) for (Item h : all) for (Item t = h; t != null; t = t.next) if (heads.containsKey(t)) heads.put(t, h);
        in(() -> { for (Map.Entry<Rec, Item> e : found.entrySet()) {
            Rec r = e.getKey();
            Item h = heads.get(e.getValue());
            if (h == null) continue;
            String[] p = parts(r.rest());
            String who = r.who(), key = h.key();
            if (who(who) < 0 || p[1] != null && h.kind != Item.SERIES || r.k.startsWith("seen|") && p[1] == null && h.kind != Item.MOVIE) continue;
            if (r.k.startsWith("list|")) row(r, (h.kind == Item.LIVE ? TvDb.FAV : TvDb.MINE) + "|" + who + "|" + key);
            else if (p[1] == null) row(r, "seen|" + who + "|" + key);
            else { String ep = key.equals(here(p[0])) ? r.json().optString("ep") : ""; row(r, "seen|" + who + "|" + key + ":" + (ep.isEmpty() ? p[1] : ep) + "\n" + key); }
        } });
    }

    /** The local key of a title, or null. */
    private String here(String title) {
        int c = title.indexOf(':');
        if (c > 0) for (TvDb.Service s : tv.services) if (s.sid.equals(title.substring(0, c))) return s.id + title.substring(c);
        return null;
    }
    /** The name of a title at home, or null. */
    private String title(String key) {
        int c = key == null ? -1 : key.indexOf(':');
        if (c > 0) for (TvDb.Service s : tv.services) if (key.substring(0, c).equals("" + s.id)) return s.sid.isEmpty() ? null : s.sid + key.substring(c);
        return null;
    }

    /** A title as the other devices know it, or null for what only this TV has. */
    String named(Item t) { for (Item v = t; v != null; v = v.next) { String k = title(v.key()); if (k != null && !k.startsWith("here")) return k; } return null; }
    /** The same title on this TV: itself, or one with the same name and year. */
    Item named(JSONObject o) {
        String k = o.optString("key").split("\\|")[0];
        int c = k.indexOf(':');
        if (c < 0 || c + 1 >= k.length() || !tv.ready) return null;
        String h = here(k);
        Item t = h == null ? null : tv.catalog.get(h);
        byte kind = (byte) (k.charAt(c + 1) - '0');
        if (t == null && kind != Item.LIVE && !o.optString("name").isEmpty()) {
            Discover.Card q = new Discover.Card();
            q.kind = kind; q.year = (short) o.optInt("year"); q.name = Titles.safe(o.optString("name"), kind).title;
            tv.catalog.match(new ArrayList<>(java.util.Collections.singletonList(q)));
            t = q.item;
        }
        return t == null ? null : tv.catalog.head(t);
    }

    private static String[] row(String row) { int c = row.indexOf('\n'); String[] p = (c < 0 ? row : row.substring(0, c)).split("\\|", 3); return new String[]{p[0], p[1], p[2], c < 0 ? "" : row.substring(c + 1)}; }
    private boolean touched(String row) { String[] p = row(row); return db.any("SELECT 1 FROM touched WHERE tab=? AND who=? AND key=?", p[0], p[1], p[2]); }
    private void still(String[] p) { d().delete("touched", "tab=? AND who=? AND key=?", new String[]{p[0], p[1], p[2]}); }

    /** The latest of all records about one row, a removal too. */
    private Rec best(String row) { Rec b = null; for (Rec r : all("row=?", row)) if (b == null || compare(r.t, r.v, b.t, b.v) > 0) b = r; return b; }

    /** Writes one row of the lists from the latest record about it. */
    private void lay(String row) {
        Rec r = best(row);
        if (r == null) return;
        String[] p = row(row);
        int who = Integer.parseInt(p[1]);
        JSONObject v = r.json();
        if (p[0].equals("seen")) {
            if (who == tv.who()) went = true;
            if (r.v == null) { db.cut(who, p[2]); still(p); return; }
            TvDb.Watched had = db.one(who, p[2]), w = new TvDb.Watched();
            Item t = tv.catalog.get(p[3].isEmpty() ? p[2] : p[3]);
            w.key = p[2]; w.parent = p[3]; w.kind = p[3].isEmpty() ? Item.MOVIE : Item.SERIES;
            w.title = had != null && had.title != null ? had.title : t != null ? t.name : v.optString("name");
            w.icon = had != null && had.icon != null ? had.icon : t != null ? db.more(t.id)[0] : null;
            if (w.icon == null) w.icon = HomeFilms.in(tv, r.rest(), v.optString("icon"));      // the pictures of another service may not open here
            w.sub = "";
            String[] n = parts(r.rest());
            if (n != null && n[1] != null) w.sub = "Season " + n[1].replace("x", ", episode ") + (v.optString("sub").isEmpty() ? "" : ", " + v.optString("sub"));
            w.pos = v.optInt("pos"); w.len = v.optInt("len"); w.done = v.optBoolean("done"); w.time = r.t - ahead;
            String whole = p[3].isEmpty() ? p[2] : p[3], ver = here(v.optString("ver"));
            w.ver = ver == null || ver.equals(whole) && w.kind == Item.SERIES ? null : ver;
            db.watch(who, w);
        } else {
            Item t = tv.catalog.get(p[2]);
            String icon = t != null ? db.more(t.id)[0] : HomeFilms.in(tv, r.rest(), v.optString("icon"));
            db.put(who, p[0], p[2], t != null ? t.name : v.optString("name"), icon, r.v != null, r.t - ahead);
        }
        still(p);
    }

    /** What had no place before: the lists here are others now. */
    void settle() { if (tv.ready) place(all("row IS NULL AND v IS NOT NULL AND (k LIKE 'seen|%' OR k LIKE 'list|%')")); }

    // ---------------------------------------------------------------- to Home

    /** Before the first exchange: everything here counts as from before, so the later of both sides stays. */
    void begin() {
        in(() -> {
            d().delete("touched", null, null);
            d().execSQL("INSERT INTO touched(tab,who,key,old) SELECT 'seen',who,key,1 FROM watched WHERE " + TvDb.TOLD);
            d().execSQL("INSERT INTO touched(tab,who,key,old) SELECT list,who,key,1 FROM saved WHERE list IN ('mine','fav')");
        });
    }

    /** Everything that changed here since the last time becomes a record. */
    void drain() {
        List<String[]> l = new ArrayList<>();
        try (Cursor c = d().rawQuery("SELECT tab,who,key,old FROM touched", null)) { while (c.moveToNext()) l.add(new String[]{c.getString(0), c.getString(1), c.getString(2), c.getString(3)}); }
        pieces(l, x -> { for (String[] t : x) { still(t); if (t[0].equals("seen")) { if (on[SEEN]) seen(Integer.parseInt(t[1]), t[2], t[3].equals("1")); } else if (on[LIST]) listed(t[0], Integer.parseInt(t[1]), t[2], t[3].equals("1")); } });
        in(() -> { people(); kept(); if (on[LIST]) bells(); if (on[SEEN]) last(); if (on[SERVICE]) services(); if (on[SETTING]) settings(); });
    }

    /** Every record about a row that is gone here goes too. */
    private void gone(String row) { for (Rec r : all("v IS NOT NULL AND (row=? OR row>=? AND row<?)", row, row + "\n", row + "\u000b")) change(r.k, null, now(), r.row); }

    private void seen(int who, String key, boolean old) {
        TvDb.Watched w = db.one(who, key);
        if (w == null) { if (!old) gone("seen|" + who + "|" + key); return; }
        String whole = w.whole(), title = title(whole), place = whole.equals(key) ? null : Play.place(w);
        if (title == null || place != null && !place.matches("\\d+x\\d+")) return;
        String k = "seen|" + who + "|" + title + (place == null ? "" : "|" + place), row = "seen|" + who + "|" + key + (place == null ? "" : "\n" + whole);
        Rec r = get(k), top = best(row);
        if (r != null && (top == null || compare(r.t, r.v, top.t, top.v) > 0)) top = r;
        JSONObject v = r == null ? new JSONObject() : r.json();
        try {
            Item t = tv.catalog.get(whole);
            String ver = title(w.ver);
            v.put("name", w.title == null ? "" : w.title).put("year", t != null && t.year > 0 ? t.year : v.optInt("year")).put("icon", icon(whole, w.icon)).put("pos", w.pos).put("len", w.len).put("done", w.done).put("ver", ver == null ? title : ver);
            if (place != null) {
                String sub = w.sub.replaceFirst("(?i)^Season \\d+, episode \\d+(, )?", "");
                v.put("show", title).put("sub", sub.isEmpty() ? v.optString("sub") : sub);
                String ep = key.substring(whole.length() + 1);
                if (!ep.equals(place) || v.optString("ep").isEmpty()) v.put("ep", ep);
            }
        } catch (JSONException e) { return; }
        if (r != null && r.row != null && !r.row.equals(row)) { String[] p = row(r.row); db.cut(who, p[2]); still(p); }      // the same episode under another number
        long t = w.time + ahead;
        if (top != null && t <= top.t + 60000 && same(top.json(), v) && top.v != null || top != null && old && t <= top.t) {
            if (r == null || !row.equals(r.row)) { if (r == null) { top.row = row; row(top, row); } else row(r, row); }
            if (old && t <= top.t) lay(row);
            return;
        }
        change(k, v, top != null && t <= top.t ? Math.max(now(), top.t + 1) : t, row);
    }

    private String icon(String key, String url) {
        TvDb.Service s = tv.service(Integer.parseInt(key.substring(0, key.indexOf(':'))));
        return s != null && s.folder() ? HomeFilms.out(url) : some(url);
    }
    private static boolean same(JSONObject a, JSONObject b) { return a.optInt("pos") == b.optInt("pos") && a.optInt("len") == b.optInt("len") && a.optBoolean("done") == b.optBoolean("done") && a.optString("ver").equals(b.optString("ver")); }

    private void listed(String list, int who, String key, boolean old) {
        TvDb.Saved s = db.saved(who, list, key);
        String title = title(key), row = list + "|" + who + "|" + key;
        if (s == null) { if (!old) gone(row); return; }
        if (title == null) return;
        Rec r = get("list|" + who + "|" + title), top = best(row);
        if (r != null && (top == null || compare(r.t, r.v, top.t, top.v) > 0)) top = r;
        if (top != null && (top.v != null || old && s.time + ahead <= top.t)) { if (!row.equals(top.row)) row(top, row); if (top.v == null) lay(row); return; }
        JSONObject v = r == null ? new JSONObject() : r.json();
        Item t = tv.catalog.get(key);
        try { v.put("name", s.name == null ? "" : s.name).put("year", t != null ? t.year : v.optInt("year")).put("icon", icon(key, s.icon)); } catch (JSONException e) { return; }
        change("list|" + who + "|" + title, v, s.time + ahead, row);
    }

    // ---------------------------------------------------------------- people

    /** The people as they are stored, with whatever else is known about each. */
    private JSONArray crowd() {
        try {
            JSONArray a = new JSONArray(tv.set("people", "[]"));
            if (a.length() > 0) return a;
            for (Tv.Person p : tv.people()) a.put(new JSONObject().put("id", p.id).put("name", p.name).put("tone", p.tone).put("kids", p.kids));
            return a;
        } catch (JSONException e) { return new JSONArray(); }
    }

    private void people() {
        if (tv.set("people", "").isEmpty()) return;                 // nobody has said who they are yet
        JSONArray a = crowd();
        Set<String> here = new HashSet<>();
        for (int i = 0; i < a.length(); i++) {
            JSONObject o = a.optJSONObject(i);
            String k = "person|" + o.optInt("id");
            here.add(k);
            Rec r = get(k);
            if (r != null && NEW.equals(r.row)) continue;
            JSONObject v = r == null ? new JSONObject() : r.json();
            try { v.put("name", o.optString("name")).put("kids", o.optBoolean("kids")); look(o, v); } catch (JSONException e) { continue; }
            if (r == null || !text(v).equals(r.v)) change(k, v, now(), HERE); else if (!HERE.equals(r.row)) row(r, HERE);
        }
        for (Rec r : all("k LIKE 'person|%' AND v IS NOT NULL AND row='here'")) if (!here.contains(r.k)) {
            change(r.k, null, now(), null);
            for (Rec x : theirs(r.who())) change(x.k, null, now(), x.row);
        }
    }
    private List<Rec> theirs(String who) { return all("v IS NOT NULL AND (k LIKE ? OR k LIKE ? OR k LIKE ? OR k LIKE ? OR k LIKE ? OR k IN (?,?,?))", "seen|" + who + "|%", "list|" + who + "|%", "bell|" + who + "|%", "used|" + who + "|%", "more|" + who + "|%", "last|" + who, "limit|" + who, "pin|" + who); }

    /** On the first exchange: number 2 here and number 2 at home may be different people, and the same one may have two numbers. */
    void join() {
        d().execSQL("UPDATE home SET row=NULL WHERE v IS NULL AND row='new'");       // nobody and nothing here goes because it was removed at home before
        links();
        if (tv.set("people", "").isEmpty()) return;
        JSONArray a = crowd();
        Map<Integer, Integer> to = new HashMap<>();
        Map<Integer, String> home = new HashMap<>();
        for (Rec r : all("k LIKE 'person|%' AND v IS NOT NULL AND row='new'")) if (who(r.who()) >= 0) { home.put(Integer.parseInt(r.who()), r.json().optString("name").trim()); }
        for (int i = 0; i < a.length(); i++) {
            int id = a.optJSONObject(i).optInt("id"), go = -1;
            String name = a.optJSONObject(i).optString("name").trim();
            if (id == 0 || name.equalsIgnoreCase(home.get(id))) continue;
            for (Map.Entry<Integer, String> e : home.entrySet()) if (e.getKey() != 0 && e.getValue().equalsIgnoreCase(name) && !to.containsValue(e.getKey())) go = e.getKey();
            if (go < 0 && home.containsKey(id)) do go = tv.newWho(); while (home.containsKey(go) || to.containsValue(go));
            if (go > 0) to.put(id, go);
        }
        if (to.isEmpty()) return;
        in(() -> {
            for (String t : new String[]{"watched", "saved"}) for (int turn = 0; turn < 2; turn++) for (Map.Entry<Integer, Integer> e : to.entrySet())
                d().execSQL("UPDATE OR REPLACE " + t + " SET who=? WHERE who=?", turn == 0 ? new Object[]{-1 - e.getValue(), e.getKey()} : new Object[]{e.getValue(), -1 - e.getValue()});
            for (String t : TvDb.KEPT) for (int turn = 0; turn < 2; turn++) for (Map.Entry<Integer, Integer> e : to.entrySet()) {
                String from = t + "|" + (turn == 0 ? "" + e.getKey() : "to" + e.getValue()), into = t + "|" + (turn == 0 ? "to" : "") + e.getValue();
                d().execSQL("UPDATE OR REPLACE kept SET k=?||substr(k,?) WHERE k=? OR k LIKE ?", new Object[]{into, from.length() + 1, from, from + "|%"});
            }
        });
        android.content.SharedPreferences.Editor e = tv.prefs.edit();
        for (String k : new String[]{"lists:", "searches:", "bells:"}) { Map<Integer, String> had = new HashMap<>(); for (int id : to.keySet()) { had.put(id, tv.set(k + id, "")); e.remove(k + id); } for (int id : to.keySet()) e.putString(k + to.get(id), had.get(id)); }
        try { for (int i = 0; i < a.length(); i++) { Integer n = to.get(a.optJSONObject(i).optInt("id")); if (n != null) a.optJSONObject(i).put("id", (int) n); } } catch (JSONException ignored) { }
        if (to.containsKey(tv.who())) e.putString("who", "" + to.get(tv.who()));
        e.putString("people", a.toString()).commit();
        begin();
    }

    /** Puts what came about people, the last channel and settings in its place. */
    void apply() {
        List<Rec> l = all("row='new' AND k LIKE 'person|%'");
        if (!l.isEmpty()) in(() -> {
            JSONArray a = crowd(), b = new JSONArray();
            boolean kids = tv.me().kids;
            Map<Integer, Rec> want = new java.util.TreeMap<>();
            for (Rec r : l) { row(r, r.v == null ? null : HERE); if (who(r.who()) >= 0) want.put(Integer.parseInt(r.who()), r); }
            try {
                for (int i = 0; i < a.length(); i++) { JSONObject o = a.getJSONObject(i); Rec r = want.get(o.optInt("id")); if (r != null && r.v != null) { as(o, r); want.remove(o.optInt("id")); } }
                for (Rec r : want.values()) if (r.v != null) a.put(as(new JSONObject().put("id", who(r.who())).put("tone", Faces.tone(tv.c, r.json().optString("face"))), r));
                int admin = Tv.admin(a);                            // cannot be removed: this TV says so to the others the next time
                for (int i = 0; i < a.length(); i++) { JSONObject o = a.getJSONObject(i); Rec r = want.get(o.optInt("id")); if (r == null || r.v != null || o.optInt("id") == admin) b.put(o); else leave(o.optInt("id"), r); }
            } catch (JSONException e) { return; }
            tv.prefs.edit().putString("people", b.toString()).commit();
            boolean there = false;
            for (Tv.Person p : tv.people()) there |= p.id == tv.who();
            if (!there) tv.main.post(() -> tv.become(tv.people().get(0))); else if (tv.me().kids != kids) tv.reload(); else tv.changed();
        });
        arrived();
        if (person) { person = false; for (Rec r : all("k=? AND v IS NOT NULL", "last|" + tv.who())) row(r, NEW); }
        for (Rec r : all("row='new' AND k=?", "last|" + tv.who())) {
            Item t = tv.catalog.get(here(r.json().optString("title")));
            if (t != null) tv.keep("last", t.key());
            if (tv.ready && (t != null || !coming(r.json().optString("title")))) row(r, "is " + tv.set("last", ""));
        }
        for (Rec r : all("row='new' AND k LIKE 'set|%'")) {
            for (String[] s : SETS) if (r.k.equals("set|" + s[0])) { String v = in(s, r.json().optString("v")); if (v != null && r.v != null) tv.keep(s[1], v); row(r, "is " + tv.set(s[1], "")); }
            if (NEW.equals(r.row)) row(r, null);
        }
    }
    /** Services from home that are not here yet. */
    boolean coming() { return on[SERVICE] && db.any("SELECT 1 FROM home WHERE k LIKE 'service|%' AND row='new' AND v IS NOT NULL"); }
    /** Its service is known at home, and its titles are not here yet. */
    private boolean coming(String title) {
        String sid = title.substring(0, Math.max(0, title.indexOf(':')));
        for (TvDb.Service s : tv.services) if (s.sid.equals(sid)) return s.updated == 0;
        return on[SERVICE] && db.any("SELECT 1 FROM home WHERE k=? AND row='new'", "service|" + sid);
    }
    private static JSONObject as(JSONObject o, Rec r) throws JSONException { JSONObject v = r.json(); look(v, o); return o.put("name", v.optString("name")).put("kids", v.optBoolean("kids")); }
    /** Picture and colour, as far as they are known: a device that has never heard of one takes nobody's away. */
    private static void look(JSONObject from, JSONObject to) throws JSONException { for (String k : new String[]{"face", "color"}) if (!from.optString(k).isEmpty()) to.put(k, from.optString(k)); if (from.has("admin")) to.put("admin", from.optBoolean("admin")); }
    /** Somebody was removed on another device: what is theirs goes here too. */
    private void leave(int who, Rec gone) {
        db.forget(who);
        d().delete("touched", "who=?", new String[]{"" + who});
        for (Rec x : theirs("" + who)) if (x.t <= gone.t) { x.v = null; x.t = gone.t; put(x, false); }
        if (who == tv.who()) went = true;
    }

    private void last() {
        String key = tv.set("last", ""), title = title(key), k = "last|" + tv.who();
        Rec r = get(k);
        if (person || title == null || r != null && (NEW.equals(r.row) || ("is " + key).equals(r.row))) return;
        Item t = tv.catalog.get(key);
        JSONObject v = r == null ? new JSONObject() : r.json();
        try { v.put("title", title).put("name", t == null ? "" : t.name); } catch (JSONException e) { return; }
        change(k, v, now(), "is " + key);
    }

    // ---------------------------------------------------------------- limits, PINs, minutes and bells

    /** Told after limits, PINs or minutes came from another device. */
    volatile Runnable limited = () -> { };

    private static final String KEPT = "(k LIKE 'limit|%' OR k LIKE 'pin|%' OR k LIKE 'used|%' OR k LIKE 'more|%')";
    private Map<String, Rec> words() {
        Map<String, Rec> m = new HashMap<>();
        try (Cursor c = d().rawQuery("SELECT k,t,v FROM kept WHERE k NOT LIKE 'login|%'", null)) { while (c.moveToNext()) m.put(c.getString(0), new Rec(c.getString(0), c.getLong(1), text(new Rec("", 0, c.getString(2)).json()))); }
        return m;
    }

    private void kept() {
        Map<String, Rec> here = words();
        for (Rec w : here.values()) {
            if (!takes(w.k)) { db.keep(w.k, null, 0); d().delete("home", "k=?", new String[]{w.k}); continue; }
            Rec r = get(w.k);
            if (r != null && NEW.equals(r.row)) continue;
            if (r == null || !w.v.equals(r.v)) change(w.k, w.json(), w.t + ahead, HERE); else if (!HERE.equals(r.row)) row(r, HERE);
        }
        for (Rec r : all("v IS NOT NULL AND row='here' AND " + KEPT)) if (!here.containsKey(r.k)) { if (takes(r.k)) change(r.k, null, now(), null); else d().delete("home", "k=?", new String[]{r.k}); }
    }

    /** What came goes into its place, unless it was changed here later. */
    private void arrived() {
        List<Rec> l = all("row='new' AND " + KEPT), bells = all("row='new' AND k LIKE 'bell|%'");
        if (!l.isEmpty()) {
            in(() -> {
                Map<String, Rec> here = words();
                for (Rec r : l) {
                    Rec w = here.get(r.k);
                    if (w == null || compare(w.t + ahead, w.v, r.t, r.v) <= 0) { db.keep(r.k, r.v, r.t - ahead); }
                    row(r, r.v == null ? null : HERE);
                }
            });
            limited.run();
        }
        for (Rec r : bells) {
            JSONArray a = rung(r.who()), b = new JSONArray();
            boolean had = false;
            for (int i = 0; i < a.length(); i++) { JSONObject o = a.optJSONObject(i); boolean it = o.optString("i").equals(r.rest()); had |= it; if (!it || r.v != null || o.has("at")) b.put(o); }
            try { if (r.v != null && !had && r.rest().matches("\\d{1,9}")) b.put(new JSONObject().put("i", Integer.parseInt(r.rest())).put("n", r.json().optString("name")).put("d", r.json().optString("date"))); } catch (JSONException e) { continue; }
            if (b.length() != a.length()) tv.keep("bells:" + r.who(), b);
            row(r, r.v == null ? null : HERE);
        }
    }

    private JSONArray rung(String who) { try { return new JSONArray(tv.set("bells:" + who, "[]")); } catch (JSONException e) { return new JSONArray(); } }

    /** Films that somebody waits for (Soon.java). One that came and was told about is done. */
    private void bells() {
        Set<String> here = new HashSet<>();
        for (Tv.Person p : tv.people()) {
            JSONArray a = rung("" + p.id);
            for (int i = 0; i < a.length(); i++) {
                JSONObject o = a.optJSONObject(i);
                String k = "bell|" + p.id + "|" + o.optString("i");
                if (o.optBoolean("told")) continue;
                here.add(k);
                Rec r = get(k);
                if (r != null && (r.v != null || NEW.equals(r.row)) || o.has("at")) { if (r != null && r.row == null && r.v != null) row(r, HERE); continue; }
                try { change(k, new JSONObject().put("name", o.optString("n")).put("date", o.optString("d")), now(), HERE); } catch (JSONException ignored) { }
            }
        }
        for (Rec r : all("k LIKE 'bell|%' AND v IS NOT NULL AND row='here'")) if (!here.contains(r.k)) change(r.k, null, now(), null);
    }

    // ---------------------------------------------------------------- settings

    /** Name at home, name here, then the values at home and here, where they are not the same. */
    private static final String[][] SETS = {{"language", "audiolang", "Any English French Arabic Spanish German Italian Portuguese Turkish", " en fr ar es de it pt tr"}, {"subtitles", "subsize", "Small Medium Large", "Small Medium Large"}, {"chorder", "chorder", "name number", "name number"}};
    private static String in(String[] s, String v) { int i = Arrays.asList(s[2].split(" ")).indexOf(v); return i < 0 ? null : s[3].split(" ", -1)[i]; }
    private static String out(String[] s, String v) { int i = Arrays.asList(s[3].split(" ", -1)).indexOf(v); return i < 0 ? null : s[2].split(" ")[i]; }

    private void settings() {
        for (String[] s : SETS) {
            Rec r = get("set|" + s[0]);
            String now = tv.set(s[1], ""), v = out(s, now);
            if (!tv.prefs.contains(s[1]) || v == null || r != null && (NEW.equals(r.row) || ("is " + now).equals(r.row))) continue;
            try { change("set|" + s[0], new JSONObject().put("v", v), now(), "is " + now); } catch (JSONException ignored) { }
        }
    }

    // ---------------------------------------------------------------- services

    /** The films on Home are one too, so that nobody has to add them on every device; but only those of the Home that is joined. */
    private boolean shared(TvDb.Service s) { return s.id > 0 && !s.sid.isEmpty() && (!s.folder() || HomeFilms.home(s).equals(tv.home.id())); }

    private void services() {
        for (TvDb.Service s : tv.services) {
            if (!shared(s)) continue;
            Rec r = get("service|" + s.sid);
            // What came is not in place yet; or its lists never came whole, and it may still turn out to be wrong.
            if (r != null && NEW.equals(r.row) || (r == null || r.v == null) && s.updated == 0 && !s.off) continue;
            try {
                JSONObject v = r == null ? new JSONObject() : r.json();
                boolean fresh = r == null || r.v == null;
                // Each device gets to them with its own key, which is nobody else's business. Home may have written it, with what it knows.
                if (s.folder()) {
                    if (!fresh && r.row == null) continue;           // its name counts, see install
                    if (fresh) v.put("type", s.kind).put("addresses", new JSONArray()).put("user", "").put("pass", "").put("url", "").put("guide", "").put("on", !s.off);
                    v.put("name", some(s.name));
                    if (!text(v).equals(fresh ? null : r.v)) change("service|" + s.sid, v, now(), HERE); else if (!HERE.equals(r.row)) row(r, HERE);
                    continue;
                }
                String type = s.plex() ? "plex" : s.jellyfin() && s.ids.endsWith("emby") ? "emby" : s.kind, list = s.xtream() || s.jellyfin() || s.link() ? "" : s.server;
                List<String> ways = s.xtream() || s.jellyfin() ? Ways.all(s) : new ArrayList<>();
                // A Plex server has several, and each device uses the one that answers where it is.
                if (s.plex()) { for (String a : strings(v.optJSONArray("addresses"))) if (!ways.contains(a)) ways.add(a); for (String a : s.more.split("\n")) if (!a.isEmpty() && !ways.contains(a)) ways.add(a); }
                TvDb.Service was = as(v, s.sid);
                if (was == null || ways.isEmpty() || !new HashSet<>(ways).equals(new HashSet<>(s.plex() ? strings(v.optJSONArray("addresses")) : Ways.all(was)))) v.put("addresses", new JSONArray(ways));      // their order is each device's own
                if (!v.has("addresses")) v.put("addresses", new JSONArray());
                v.put("type", type).put("name", some(s.name)).put("user", some(s.user)).put("pass", some(s.pass)).put("url", list).put("guide", some(s.guide));
                if (s.link()) v.put("links", Links.all(s.server));
                if (s.jellyfin()) { String[] n = s.ids.split("\n"); v.put("server", n[0]).put("userId", n[1]); if (!v.has("who")) v.put("who", tv.who()); }
                if (fresh) v.put("on", !s.off);
                if (!text(v).equals(r == null ? null : r.v)) change("service|" + s.sid, v, now(), HERE); else if (!HERE.equals(r.row)) row(r, HERE);
            } catch (JSONException ignored) { }
        }
    }
    private static String some(String s) { return s == null ? "" : s; }
    private static List<String> strings(JSONArray a) { List<String> l = new ArrayList<>(); for (int i = 0; a != null && i < a.length(); i++) l.add(a.optString(i)); return l; }

    /** Somebody took a service out on this TV. What was watched on it stays at home. */
    void removed(String sid) { if (on[SERVICE] && !sid.isEmpty()) { Rec r = get("service|" + sid); if (r != null && r.v != null) change(r.k, null, now(), null); } }

    /** Adds, changes and removes services as they are at home. Never under a film: then it waits for the next time. */
    void install() {
        if (!on[SERVICE]) return;
        // 0.3.0 did not know the films of Home as a service from elsewhere, and put such a record aside. It counts as new until they are here.
        Rec films = tv.home.id().isEmpty() ? null : get("service|" + sid("folder\n" + tv.home.id()));
        if (films != null && films.v != null && films.row == null) row(films, NEW);
        for (Rec r : all("k LIKE 'service|%' AND row='new'")) {
            if (tv.watching.getAsBoolean()) return;
            String sid = r.k.substring(8);
            TvDb.Service s = null;
            for (TvDb.Service x : tv.services) if (x.sid.equals(sid) || x.folder() && sid.equals(sid("folder\n" + tv.home.id())) && (x.ids.isEmpty() || HomeFilms.home(x).equals(tv.home.id()))) s = x;
            if (r.v == null) {
                final TvDb.Service go = s;
                if (s == null) row(r, null); else if (asked.add("-" + sid)) tv.main.post(() -> tv.remove(go, () -> { }));
                continue;
            }
            JSONObject v = r.json();
            TvDb.Service n = as(v, sid);
            if (n == null) { row(r, null); continue; }               // a kind this TV has nothing for
            if (s == null) s = adopt(n);
            if (s == null) { if (asked.add(n.folder() ? sid + "@" + HomeFilms.shelf : sid)) add(n, v.optBoolean("on", true)); continue; }
            if (s.updated == 0 && tv.busy(s)) continue;              // it can still turn out to be wrong
            TvDb.Service c = s.copy();
            if (s.link()) {                                          // another list has to be read again
                if (s.server.equals(n.server)) row(r, HERE); else if (asked.add("=" + r.v)) { c.server = n.server; tv.main.post(() -> tv.add(c, (x, why) -> { if (why != null) Tv.log("links from home", why); })); }
                continue;
            }
            if (!n.name.isEmpty()) c.name = n.name;
            if (!s.folder()) { c.user = n.user; c.pass = n.pass; c.guide = n.guide; }      // where Home is and the key to it: HomeFilms.follow
            if (!s.folder() && !(s.plex() && ("\n" + n.server + "\n" + n.more + "\n").contains("\n" + s.server + "\n")) && !new HashSet<>(Ways.all(c)).equals(new HashSet<>(Ways.all(n)))) { c.server = n.server; c.more = n.more; }
            boolean named = !c.name.equals(s.name), moved = !c.server.equals(s.server);
            if (!db.keep(c)) { tv.services = db.services(); continue; }      // taken out in this moment
            row(r, HERE);
            tv.services = db.services();
            if (named || moved) tv.reload(); else tv.changed();
        }
    }

    private TvDb.Service as(JSONObject v, String sid) {
        TvDb.Service s = new TvDb.Service();
        String type = v.optString("type");
        if (type.equals("folder")) {                                 // of another Home there is nothing to see here
            if (!sid.equals(sid("folder\n" + tv.home.id())) || tv.home.at().isEmpty()) return null;
            s = HomeFilms.service(tv.home.at(), tv.home.id(), tv.home.token(), v.optString("name").isEmpty() ? tv.home.name() : v.optString("name"));
            s.sid = sid;
            return s;
        }
        List<String> ways = strings(v.optJSONArray("addresses"));
        s.sid = sid; s.name = v.optString("name"); s.user = v.optString("user"); s.pass = v.optString("pass"); s.guide = v.optString("guide");
        if (type.equals("jellyfin") || type.equals("emby") || type.equals("plex")) s.ids = v.optString("server") + "\n" + v.optString("userId") + (type.equals("jellyfin") ? "" : "\n" + type);
        if (type.equals("link")) { s.kind = type; s.server = Links.list(v.optJSONArray("links")); }
        else if (type.equals("m3u")) { s.kind = type; s.server = v.optString("url"); }
        else if (type.equals("xtream") || type.equals("jellyfin") || type.equals("emby") || type.equals("plex")) { s.kind = type.equals("emby") || type.equals("plex") ? "jellyfin" : type; s.server = ways.isEmpty() ? "" : ways.remove(0); s.more = android.text.TextUtils.join("\n", ways); }
        else return null;
        return s.server.isEmpty() ? null : s;
    }

    /** The same login may have got another name when its password was changed before the devices knew each other. */
    private TvDb.Service adopt(TvDb.Service n) {
        for (TvDb.Service s : tv.services) {
            if (!s.kind.equals(n.kind) || !s.user.equals(n.user) || !s.xtream() || java.util.Collections.disjoint(Ways.all(s), Ways.all(n))) continue;
            Rec own = get("service|" + s.sid);
            if (own != null && own.v != null && !own.row.equals(HERE)) continue;
            if (own != null) change(own.k, null, now(), null);
            d().execSQL("UPDATE service SET sid=? WHERE id=?", new Object[]{n.sid, s.id});
            tv.services = db.services();
            d().execSQL("INSERT OR REPLACE INTO touched(tab,who,key,old) SELECT 'seen',who,key,1 FROM watched WHERE key LIKE ? AND " + TvDb.TOLD, new Object[]{s.id + ":%"});
            d().execSQL("INSERT OR REPLACE INTO touched(tab,who,key,old) SELECT list,who,key,1 FROM saved WHERE key LIKE ? AND list IN ('mine','fav')", new Object[]{s.id + ":%"});
            return tv.service(s.id);
        }
        return null;
    }

    /** On the first exchange: the links of both sides become one list, none is lost. */
    private void links() {
        Rec r = get("service|" + sid("link"));
        if (!on[SERVICE] || r == null || r.v == null) return;
        for (TvDb.Service s : tv.services) if (s.link()) try {
            JSONObject v = r.json();
            JSONArray a = v.optJSONArray("links"), b = Links.all(s.server);
            if (a == null) v.put("links", a = new JSONArray());
            Set<String> had = new HashSet<>();
            for (int i = 0; i < a.length(); i++) had.add(a.getJSONObject(i).optString("url"));
            int n = a.length();
            for (int i = 0; i < b.length(); i++) if (had.add(b.getJSONObject(i).optString("url"))) a.put(b.getJSONObject(i));
            if (a.length() > n) change(r.k, v, now(), NEW);
        } catch (JSONException e) { Tv.log("links", e); }
    }

    private void add(TvDb.Service s, boolean on) {
        if (!on) { db.save(s); db.off(s.id, true); tv.services = db.services(); tv.changed(); return; }
        tv.main.post(() -> tv.add(s, (x, why) -> { if (why != null) Tv.log("a service from home", why); }));
    }
}
