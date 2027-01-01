package dev.couch.browser;

import org.json.JSONArray;
import org.json.JSONObject;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;

/**
 * How it stands, in which minute and in which competition, with the signs of both sides. Read from the scoreboard that ESPN's own pages use: it needs no key,
 * but nobody promises that it stays, so everything works without it. It is asked for a sport and never for a team. Settings, Live TV turns it off.
 */
final class Scores {
    static final class Score {
        /** "pre", "in" or "post". */
        String state = "", minute = "", league = "", home = "", away = "", homeSign, awaySign;
        int one, two;
        long start;
        private String[] homeNames, awayNames;
        private Score of;
        /** One and the same for every name that a match has. */
        Score match() { return of == null ? this : of; }
        boolean live() { return state.equals("in"); }
        boolean over() { return state.equals("post"); }
        /** "2 - 1", or "" before it begins. */
        String says() { return state.equals("pre") || home.isEmpty() || away.isEmpty() ? "" : home + " - " + away; }
        private Score turned() {
            Score s = new Score();
            s.of = this; s.state = state; s.minute = minute; s.league = league; s.start = start; s.home = away; s.away = home; s.homeSign = awaySign; s.awaySign = homeSign; s.one = two; s.two = one;
            return s;
        }
    }

    private static final Map<String, String[]> FROM = new HashMap<>();
    static {
        FROM.put("Football", new String[]{"soccer/all"});
        FROM.put("American football", new String[]{"football/nfl", "football/college-football"});
        FROM.put("Basketball", new String[]{"basketball/nba", "basketball/mens-college-basketball"});
        FROM.put("Ice hockey", new String[]{"hockey/nhl"});
        FROM.put("Baseball", new String[]{"baseball/mlb"});
        FROM.put("Tennis", new String[]{"tennis/atp", "tennis/wta"});
        FROM.put("Fighting", new String[]{"mma/ufc"});
    }
    private static final long SOON = 55000, CALM = 10 * 60000, NEAR = 3 * 3600000L + 1800000;
    private final Tv tv;
    private final Map<String, List<Score>> by = new HashMap<>();
    private final Map<String, Long> read = new HashMap<>();
    Scores(Tv tv) { this.tv = tv; }
    boolean on() { return tv.on("scores", true); }

    /** What is known by now, without asking anybody. A repeat at another hour gets none: nobody wants to hear the end of it. */
    Score of(String home, String away, String sport, long start) {
        if (away.isEmpty() || !on()) return null;
        String[] from = FROM.get(sport);
        List<Score> all = new ArrayList<>();
        synchronized (by) { for (Map.Entry<String, List<Score>> e : by.entrySet()) if (from == null ? sport.isEmpty() : java.util.Arrays.asList(from).contains(e.getKey())) all.addAll(e.getValue()); }
        long at = start == 0 ? System.currentTimeMillis() : start;
        String a = Games.key(home), b = Games.key(away);
        for (Score s : all) {
            if (Math.abs(s.start - at) > (start == 0 ? NEAR + 1800000 : NEAR)) continue;
            if (same(a, s.homeNames) && same(b, s.awayNames)) return s;
            if (same(b, s.homeNames) && same(a, s.awayNames)) return s.turned();
        }
        return null;
    }
    static boolean same(String key, String[] names) {
        for (String n : names) if (n.equals(key) || Math.min(n.length(), key.length()) > 3 && (n.contains(key) || key.contains(n))) return true;
        return false;
    }

    /** Reads the scoreboards of the sports that are on by now or within hours. Not on the screen's thread. True when something came. */
    boolean load(List<HomeRows.Entry> all) {
        if (!on()) return false;
        final long now = System.currentTimeMillis();
        Set<String> want = new HashSet<>();
        for (HomeRows.Entry e : all) {
            long at = e.airing == null ? 0 : e.airing.show.start;
            if (e.note.isEmpty() || at > now + 12 * 3600000L) continue;
            String[] f = FROM.get(e.sport.isEmpty() ? "Football" : e.sport);
            if (f != null) want.addAll(java.util.Arrays.asList(f));
        }
        boolean any = false;
        for (String f : want) {
            boolean live = false;
            synchronized (by) { List<Score> l = by.get(f); if (l != null) for (Score s : l) live |= s.live() || s.state.equals("pre") && s.start < now + 120000 && s.start > now - NEAR; }
            Long had = read.get(f);
            if (had != null && now - had < (live ? SOON : CALM)) continue;
            read.put(f, now);
            try {
                List<Score> l = parse(new JSONObject(Http.polite(tv.base("scores", "https://site.api.espn.com") + "/apis/site/v2/sports/" + f + "/scoreboard", 12000)), f.startsWith("soccer"));
                synchronized (by) { by.put(f, l); }
                any = true;
            } catch (java.io.IOException | org.json.JSONException | RuntimeException e) { /* then the cards stand without it */ }
        }
        return any;
    }

    static List<Score> parse(JSONObject o, boolean football) {
        List<Score> out = new ArrayList<>();
        JSONObject of = first(o.optJSONArray("leagues"));
        JSONArray events = o.optJSONArray("events");
        for (int i = 0; events != null && i < events.length(); i++) {
            JSONObject e = events.optJSONObject(i);
            if (e == null) continue;
            JSONArray groups = e.optJSONArray("groupings");
            if (groups == null) { add(out, e.optJSONArray("competitions"), football ? null : of == null ? "" : of.optString("abbreviation", of.optString("name"))); continue; }
            for (int g = 0; g < groups.length(); g++) add(out, groups.optJSONObject(g).optJSONArray("competitions"), e.optString("name"));
        }
        return out;
    }
    private static JSONObject first(JSONArray l) { return l == null ? null : l.optJSONObject(0); }

    private static void add(List<Score> out, JSONArray l, String league) {
        for (int i = 0; l != null && i < l.length(); i++) {
            JSONObject c = l.optJSONObject(i), status = c == null ? null : c.optJSONObject("status"), type = status == null ? null : status.optJSONObject("type");
            JSONArray two = c == null ? null : c.optJSONArray("competitors");
            if (type == null || two == null || two.length() != 2) continue;
            JSONObject a = two.optJSONObject(0), b = two.optJSONObject(1);
            if (a == null || b == null) continue;
            if (a.optString("homeAway").equals("away") && b.optString("homeAway").equals("home")) { JSONObject x = a; a = b; b = x; }
            Score s = new Score();
            s.homeNames = names(a); s.awayNames = names(b);
            s.start = time(c.optString("date"));
            if (s.homeNames.length == 0 || s.awayNames.length == 0 || s.start == 0) continue;
            s.state = type.optString("state");
            String d = type.optString("shortDetail");
            s.minute = s.over() ? "Ended" : s.live() ? d.replaceFirst("^(.*) - (.*)$", "$2 $1") : "";
            if (s.minute.length() > 14) s.minute = "";
            s.league = league == null ? c.optString("altGameNote").split(",")[0] : league;
            s.home = points(a); s.away = points(b);
            s.homeSign = sign(a); s.awaySign = sign(b);
            s.one = colour(a); s.two = colour(b);
            out.add(s);
        }
    }
    private static String[] names(JSONObject side) {
        JSONObject t = side.optJSONObject("team"), p = side.optJSONObject("athlete");
        Set<String> l = new java.util.LinkedHashSet<>();
        if (t != null) for (String k : new String[]{"displayName", "shortDisplayName", "name", "location"}) l.add(Games.key(t.optString(k)));
        if (p != null) for (String k : new String[]{"displayName", "fullName"}) l.add(Games.key(p.optString(k)));
        l.remove(""); l.remove("tbd");
        return l.toArray(new String[0]);
    }
    /** Points and goals; in tennis the sets won. */
    private static String points(JSONObject side) {
        if (!side.optString("score").isEmpty()) return side.optString("score");
        JSONArray sets = side.optJSONArray("linescores");
        if (sets == null) return "";
        int n = 0;
        for (int i = 0; i < sets.length(); i++) if (sets.optJSONObject(i) != null && sets.optJSONObject(i).optBoolean("winner")) n++;
        return "" + n;
    }
    /** The badge of a team, or the flag of a player, no larger than a card needs it. */
    private static String sign(JSONObject side) {
        JSONObject t = side.optJSONObject("team"), p = side.optJSONObject("athlete"), flag = p == null ? null : p.optJSONObject("flag");
        String s = t != null ? t.optString("logo") : flag != null ? flag.optString("href") : "";
        String at = "https://a.espncdn.com/i/";
        return s.startsWith(at) ? small(s.substring(at.length())) : s.startsWith("http") ? s : null;
    }
    static String small(String picture) { return "https://a.espncdn.com/combiner/i?img=/i/" + picture + "&w=200&h=200"; }
    private static int colour(JSONObject side) {
        JSONObject t = side.optJSONObject("team");
        if (t != null) for (String k : new String[]{"color", "alternateColor"}) { int c = SportArt.tone("#" + t.optString(k)); if (c != 0) return c; }
        return 0;
    }
    /** "2027-01-01T20:00Z". */
    private static long time(String s) { return s.length() < 16 ? 0 : Games.when(s.substring(0, 10) + " " + s.substring(11)); }
}
