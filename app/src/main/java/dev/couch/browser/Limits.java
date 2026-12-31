package dev.couch.browser;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.util.Calendar;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;
import java.util.TreeSet;

/**
 * What the admin set for one person: which services, groups and titles they see, how long, and what they may do (docs/home.md, "Admin").
 * This is the one place that answers "may this person see it", as a condition inside the questions to the database, so everything made from their answers keeps to it.
 */
final class Limits {
    static final int[] AGES = {0, 7, 12, 16, 18};
    /** In the morning a new day of watching begins. */
    private static final int MORNING = 6 * 60;

    /** The groups of one service and kind: only these, or all but these. */
    static final class Group {
        boolean only;
        final Set<String> ids = new TreeSet<>();
        boolean sees(String id) { return ids.contains(id) == only; }
        /** What both let through. */
        static Group both(Group a, Group b) {
            if (a == null || b == null) return a == null ? b : a;
            Group g = new Group(), x = a.only ? a : b, y = x == a ? b : a;
            g.only = x.only;
            for (String i : x.ids) if (!g.only || y.sees(i)) g.ids.add(i);
            if (!g.only) g.ids.addAll(y.ids);
            return g;
        }
        /** The condition on a row that this hides. One that lies in several folders is seen when one of them is. */
        String hides() {
            StringBuilder b = new StringBuilder("ifnull(cat,'') ").append(only ? "NOT IN " : "IN ").append(list(ids)), of = new StringBuilder("ifnull(cats,'')");
            for (String i : ids) if (only) b.append(" AND instr(ifnull(cats,''),").append(line(i)).append(")=0"); else of.insert(0, "replace(").append(',').append(line(i)).append(",'')");
            return only ? b.toString() : b.append(" AND ").append(of).append("=''").toString();
        }
        private static String line(String id) { return "char(10)||'" + id.replace("'", "''") + "'||char(10)"; }
    }

    /** Null: all, also those added later. */
    Set<String> services;
    /** By "<sid>:<kind>". */
    final Map<String, Group> groups = new TreeMap<>();
    /** -1: any. */
    int age = -1;
    boolean unrated = true, record = true, settings = true;
    /** Minutes a day, or 0. */
    int minutes;
    /** Minutes after midnight, or -1. */
    int until = -1;
    /** What a newer version may have written there too. */
    private JSONObject all = new JSONObject();

    // ---------------------------------------------------------------- where they are kept

    /** The admin has none, whatever is written there. */
    static Limits of(Tv tv, int who) { return who == tv.admin() ? new Limits() : read(tv.db.kept("limit|" + who)); }

    static Limits read(JSONObject o) {
        Limits l = new Limits();
        if (o == null) return l;
        l.all = o;
        JSONArray a = o.optJSONArray("services");
        if (a != null) l.services = strings(a);
        JSONObject g = o.optJSONObject("groups");
        if (g != null) for (java.util.Iterator<String> i = g.keys(); i.hasNext(); ) {
            String k = i.next();
            JSONObject x = g.optJSONObject(k);
            if (x == null || !k.matches(".*:[0-2]")) continue;
            Group n = new Group();
            n.only = "only".equals(x.optString("mode"));
            if (x.optJSONArray("ids") != null) n.ids.addAll(strings(x.optJSONArray("ids")));
            l.groups.put(k, n);
        }
        l.age = o.isNull("age") ? -1 : o.optInt("age", -1);
        l.unrated = o.optBoolean("unrated", true);
        l.minutes = Math.max(0, o.optInt("minutes"));
        l.until = minute(o.optString("until"));
        l.record = o.optBoolean("record", true);
        l.settings = o.optBoolean("settings", true);
        return l;
    }
    private static Set<String> strings(JSONArray a) { Set<String> s = new TreeSet<>(); for (int i = 0; i < a.length(); i++) s.add(a.optString(i)); return s; }
    private static int minute(String s) { if (!s.matches("\\d{1,2}:\\d{2}")) return -1; String[] p = s.split(":"); return (Integer.parseInt(p[0]) * 60 + Integer.parseInt(p[1])) % 1440; }

    /** Null when nothing is limited. */
    JSONObject json() {
        try {
            JSONObject o = new JSONObject(all.toString());
            for (String k : new String[]{"services", "groups", "age", "unrated", "minutes", "until", "record", "settings"}) o.remove(k);
            if (services != null) o.put("services", new JSONArray(services));
            JSONObject g = new JSONObject();
            for (Map.Entry<String, Group> e : groups.entrySet()) if (e.getValue().only || !e.getValue().ids.isEmpty()) g.put(e.getKey(), new JSONObject().put("mode", e.getValue().only ? "only" : "not").put("ids", new JSONArray(e.getValue().ids)));
            if (g.length() > 0) o.put("groups", g);
            if (age >= 0) o.put("age", age);
            if (!unrated) o.put("unrated", false);
            if (minutes > 0) o.put("minutes", minutes);
            if (until >= 0) o.put("until", clock(until));
            if (!record) o.put("record", false);
            if (!settings) o.put("settings", false);
            return o.length() == 0 ? null : o;
        } catch (JSONException e) { throw new IllegalStateException(e); }
    }

    void save(Tv tv, int who) { tv.db.keep("limit|" + who, json()); tv.limited(); }
    boolean any() { return json() != null; }
    /** Whether anybody has some. */
    static boolean anybody(Tv tv) { for (Tv.Person p : tv.people()) if (of(tv, p.id).any()) return true; return false; }

    /** What a child starts with, once: whoever takes it away later is not asked again. Written as very old, so that what the admin chose on another device counts. */
    static void children(Tv tv, List<Tv.Person> people) {
        for (Tv.Person p : people) {
            String k = "child:" + p.id;
            if (!p.kids) { if (tv.on(k, false)) tv.prefs.edit().remove(k).apply(); continue; }
            if (tv.on(k, false)) continue;
            if (tv.db.kept("limit|" + p.id) == null) tv.db.keep("limit|" + p.id, "{\"age\":12,\"record\":false,\"settings\":false}", 1);
            tv.prefs.edit().putString(k, "true").apply();
        }
    }

    // ---------------------------------------------------------------- what they see

    /** What a service is called in limits. */
    static String sid(TvDb.Service s) { return s.sid == null || s.sid.isEmpty() ? "#" + s.id : s.sid; }
    private static final String SID = "ifnull(nullif(sid,''),'#'||id)";
    private static String list(Set<String> l) { StringBuilder b = new StringBuilder("("); for (String s : l) b.append(b.length() == 1 ? "'" : ",'").append(s.replace("'", "''")).append('\''); return b.append(')').toString(); }

    boolean young() { return age >= 0 && age < 18; }

    /** The condition on rows of "item", beginning with AND, or nothing. The plus signs keep Android from choosing a slower way through the table. */
    String where() {
        StringBuilder b = new StringBuilder();
        if (services != null) b.append(" AND +service IN (SELECT id FROM service WHERE ").append(SID).append(" IN ").append(list(services)).append(')');
        for (Map.Entry<String, Group> e : groups.entrySet()) {
            Group g = e.getValue();
            if (!g.only && g.ids.isEmpty()) continue;
            int cut = e.getKey().lastIndexOf(':');
            String sid = e.getKey().substring(0, cut), kind = e.getKey().substring(cut + 1);
            b.append(hidden(sid, kind, "", g));
            // A folder of the library that is hidden for films is hidden for shows too (docs/library.md).
            if (kind.equals("" + Item.MOVIE)) b.append(hidden(sid, "" + Item.SERIES, " AND kind='folder' AND ids LIKE '%library'", Group.both(g, groups.get(sid + ":" + Item.SERIES))));
        }
        if (young()) b.append(" AND +adult=0");
        if (age >= 0) b.append(" AND (+kind=0 OR age IS NULL OR age<=").append(age).append(')');
        if (!unrated) b.append(" AND (+kind=0 OR age IS NOT NULL)");
        return b.toString();
    }

    private static String hidden(String sid, String kind, String more, Group g) {
        return " AND NOT (+kind=" + kind + " AND +service IN (SELECT id FROM service WHERE " + SID + "='" + sid.replace("'", "''") + "'" + more + ") AND " + g.hides() + ")";
    }

    /** The same for the key of a title, "3:1:1234", as other tables have it. */
    String key(String key) {
        String w = where();
        return w.isEmpty() ? "" : " AND EXISTS (SELECT 1 FROM item WHERE service=CAST(substr(" + key + ",1,instr(" + key + ",':')-1) AS INTEGER) AND kind=CAST(substr(" + key + ",instr(" + key + ",':')+1,1) AS INTEGER) AND xid=substr(" + key + ",instr(" + key + ",':')+3)" + w + ")";
    }

    boolean sees(TvDb.Service s) { return services == null || services.contains(sid(s)); }
    /** A group in the lists. */
    boolean sees(TvDb.Service s, TvDb.Cat c) {
        Group g = groups.get(sid(s) + ":" + c.kind);
        if (s.library() && c.kind == Item.SERIES) g = Group.both(g, groups.get(sid(s) + ":" + Item.MOVIE));
        return (g == null || g.sees(c.id)) && sees(s) && !(c.adult && young());
    }

    // ---------------------------------------------------------------- how long

    boolean timed() { return minutes > 0 || until >= 0; }
    static String clock(int m) { return String.format(java.util.Locale.US, "%d:%02d", m / 60, m % 60); }
    static String date(long t) { return new java.text.SimpleDateFormat("yyyy-MM-dd", java.util.Locale.US).format(new java.util.Date(t)); }
    private static int minuteOf(long t) { Calendar c = Calendar.getInstance(); c.setTimeInMillis(t); return c.get(Calendar.HOUR_OF_DAY) * 60 + c.get(Calendar.MINUTE); }
    /** After midnight it is still the evening before. */
    private static long evening(long t) { return minuteOf(t) < MORNING ? t - 6 * 3600000L : t; }
    /** Minutes gone since `until`; below 0 when it is still to come. */
    private int late(long now) { int m = minuteOf(now), end = until < MORNING ? until + 1440 : until; return (m < MORNING ? m + 1440 : m) - end; }

    private static int sum(Tv tv, String start) { int n = 0; for (JSONObject o : tv.db.keptAll(start).values()) n += o.optInt("min"); return n; }
    /** On all devices. */
    static int used(Tv tv, int who, long now) { return sum(tv, "used|" + who + "|" + date(now) + "|"); }
    private static int more(Tv tv, int who, long day) { JSONObject o = tv.db.kept("more|" + who + "|" + date(day)); return o == null ? 0 : o.optInt("min"); }

    /** Minutes they can still watch; 0 when it is over, and a very large number without an end. */
    int left(Tv tv, int who, long now) {
        int n = Integer.MAX_VALUE;
        if (minutes > 0) n = minutes + more(tv, who, now) - used(tv, who, now);
        if (until >= 0) n = Math.min(n, more(tv, who, evening(now)) - late(now));
        return Math.max(0, n);
    }

    /** So many minutes from now on, whichever of the two had ended it. */
    void give(Tv tv, int who, long now, int min) {
        Map<Long, Integer> days = new TreeMap<>();
        if (minutes > 0) days.put(now, Math.max(more(tv, who, now), used(tv, who, now) - minutes) + min);
        if (until >= 0 && late(now) + min > more(tv, who, evening(now))) {
            long day = evening(now);
            int need = late(now) + min;
            if (days.containsKey(day)) need = Math.max(need, days.get(day));
            days.put(day, need);
        }
        for (Map.Entry<Long, Integer> d : days.entrySet()) try { tv.db.keep("more|" + who + "|" + date(d.getKey()), new JSONObject().put("min", d.getValue())); } catch (JSONException e) { throw new IllegalStateException(e); }
    }

    /** One more minute was watched on this device. */
    static void watched(Tv tv, int who, long now) {
        String k = "used|" + who + "|" + date(now) + "|" + tv.home.me();
        JSONObject had = tv.db.kept(k);
        try { tv.db.keep(k, new JSONObject().put("min", (had == null ? 0 : had.optInt("min")) + 1)); } catch (JSONException e) { throw new IllegalStateException(e); }
        if (had == null) tv.db.old(date(now - 7 * 86400000L));
    }

    // ---------------------------------------------------------------- in words

    static String span(int m) { return m % 60 == 0 ? m / 60 + " h" : m < 60 ? m + " min" : m / 60 + " h " + m % 60 + " min"; }
    String time() { String a = minutes > 0 ? span(minutes) + " a day" : "", b = until >= 0 ? "until " + clock(until) : ""; return a.isEmpty() && b.isEmpty() ? "No limit" : a.isEmpty() ? "Until " + clock(until) : b.isEmpty() ? a : a + ", " + b; }
    static String age(int a) { return a < 0 ? "Any" : a == 0 ? "For everybody" : "Up to " + a; }
}
