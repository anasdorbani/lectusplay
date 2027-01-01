package dev.couch.browser;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.regex.Pattern;

/**
 * Badges, colours and pictures for what is on in sport. The teams of the large leagues are known by heart (assets/teams.json, written by apps/pack/teams.py), the others come from TheSportsDB. Only the name of a team leaves the TV, slowly (about ten a minute are free) and once a month;
 * what is known stands there at once, the rest comes in. Series such as Formula 1 are known by heart (assets/leagues.json). The same rules as in apps/core/src/sport_art.rs.
 */
final class SportArt {
    /** What one match looks like. Any part can be missing. */
    static final class Look {
        String home, away, back;
        int one, two;
    }
    private static final class League { Pattern words; String badge; final List<String> backs = new ArrayList<>(); }

    private static final long MONTH = 30 * 86400000L, WEEK = 7 * 86400000L, GAP = 6500;
    private static final Map<String, String> SPORTS = new java.util.HashMap<>();
    static {
        for (String[] s : new String[][]{{"Football", "Soccer"}, {"American football", "American Football"}, {"Basketball", "Basketball"}, {"Ice hockey", "Ice Hockey"}, {"Baseball", "Baseball"}, {"Cricket", "Cricket"}, {"Rugby", "Rugby"}, {"Handball and volleyball", "Handball Volleyball"}, {"", ""}}) SPORTS.put(s[0], s[1]);
    }
    private final Tv tv;
    private List<League> leagues;
    private final Set<String> asked = new HashSet<>();
    private final java.util.concurrent.ExecutorService line = java.util.concurrent.Executors.newSingleThreadExecutor(Tv::behind);
    private final android.os.Handler main = new android.os.Handler(android.os.Looper.getMainLooper());
    private long last;
    SportArt(Tv tv) { this.tv = tv; }
    boolean on() { return tv.on("sportart", true); }

    private static String key(String team, String sport) { return "sport:" + Games.key(team) + "/" + sport; }

    /** What is known by now, without asking anybody. */
    Look look(String home, String away, String league, String sport) { return look(home, away, league, sport, null); }
    /** With the score of this very match its signs are sure; otherwise they come from the name of each team. */
    Look look(String home, String away, String league, String sport, Scores.Score s) {
        Look l = new Look();
        l.one = Games.colour(home);
        l.two = away.isEmpty() ? l.one : Games.colour(away);
        if (on()) {
            JSONObject a = known(home, sport), b = away.isEmpty() ? null : known(away, sport);
            if (a != null) { l.home = text(a, "badge"); l.back = text(a, "back"); l.one = colour(a, l.one); }
            if (b != null) { l.away = text(b, "badge"); if (l.back == null) l.back = text(b, "back"); l.two = colour(b, l.two); }
            if (s != null) {
                if (s.homeSign != null) l.home = s.homeSign;
                if (s.awaySign != null) l.away = s.awaySign;
                if (a == null && s.one != 0) l.one = s.one;
                if (b == null && s.two != 0) l.two = s.two;
            }
            League g = league(((s == null ? "" : s.league + " ") + league + " " + home + " " + away).toLowerCase(Locale.ROOT));
            if (g != null) {
                if (away.isEmpty()) l.home = g.badge;
                if (l.back == null && !g.backs.isEmpty()) l.back = g.backs.get((home.hashCode() & 0xFFFF) % g.backs.size());
            }
        }
        if (!away.isEmpty() && near(l.one, l.two)) l.two = Ui.mix(l.two, 0xFF000000, .5f);
        return l;
    }
    private static boolean near(int a, int b) { int d = 0; for (int s = 0; s < 24; s += 8) d += Math.abs((a >> s & 255) - (b >> s & 255)); return d < 60; }
    private static String text(JSONObject o, String k) { String s = o.optString(k); return s.startsWith("http") ? s : null; }
    /** A team's own colour, dark enough for its badge and white words. */
    private static int colour(JSONObject o, int other) {
        for (String k : new String[]{"one", "two"}) try {
            int c = tone(o.optString(k));
            if (c != 0) return c;
        } catch (RuntimeException e) { /* none is written there */ }
        return other;
    }
    /** "#123a7a" as a ground for white words, or 0 for white, black and what is no colour. */
    static int tone(String s) {
        int c;
        try { c = android.graphics.Color.parseColor(s); } catch (RuntimeException e) { return 0; }
        int r = c >> 16 & 255, g = c >> 8 & 255, b = c & 255, light = (r * 3 + g * 6 + b) / 10;
        return light > 205 || light < 14 ? 0 : Ui.mix(c | 0xFF000000, 0xFF000000, light > 130 ? .5f : .25f);
    }

    private JSONObject known(String team, String sport) {
        JSONObject t = team(team, sport);
        if (t != null) return t;
        try { String s = tv.db.info(key(team, sport), MONTH); return s == null || s.equals("-") ? null : new JSONObject(s); } catch (org.json.JSONException e) { return null; }
    }

    private JSONObject teams;
    private synchronized JSONObject team(String team, String sport) {
        if (teams == null) try (java.io.InputStream in = tv.c.getAssets().open("teams.json")) { teams = new JSONObject(new String(Http.all(in, 1 << 20), java.nio.charset.StandardCharsets.UTF_8)); } catch (java.io.IOException | org.json.JSONException e) { teams = new JSONObject(); }
        JSONObject of = teams.optJSONObject(sport.isEmpty() ? "Football" : sport);
        String s = of == null ? "" : of.optString(Games.key(team));
        if (s.isEmpty()) return null;
        String[] p = s.split("\\|", -1);
        try { return new JSONObject().put("badge", Scores.small(p[0])).put("one", "#" + p[1]).put("two", "#" + p[2]); } catch (org.json.JSONException e) { return null; }
    }

    /** Asks for the teams nobody asked for yet, one after the other; `then` runs on the screen's thread whenever one came. */
    void want(List<HomeRows.Entry> all, Runnable then) {
        if (!on()) return;
        for (HomeRows.Entry e : all) if (!e.note.isEmpty() && SPORTS.containsKey(e.sport)) for (String t : new String[]{e.label, e.note}) {
            if (team(t, e.sport) != null) continue;
            final String k = key(t, e.sport), sport = e.sport;
            synchronized (asked) { if (!asked.add(k)) continue; }
            line.execute(() -> { if (tv.db.info(k, MONTH) != null && !("-".equals(tv.db.info(k, MONTH)) && tv.db.info(k, WEEK) == null)) return; if (fetch(t, sport, k, false)) main.post(then); });
        }
    }

    private boolean fetch(String team, String sport, String k, boolean again) {
        long wait = last + GAP - android.os.SystemClock.elapsedRealtime();
        if (last > 0 && wait > 0) android.os.SystemClock.sleep(wait);
        last = android.os.SystemClock.elapsedRealtime();
        try {
            JSONObject x = pick(new JSONObject(Http.polite(tv.base("sportsdb", "https://www.thesportsdb.com") + "/api/v1/json/123/searchteams.php?t=" + Http.enc(team), 12000)).optJSONArray("teams"), team, SPORTS.get(sport));
            tv.db.info(k, x == null ? "-" : new JSONObject().put("badge", small(x.optString("strBadge"))).put("back", x.optString("strFanart1")).put("one", x.optString("strColour1")).put("two", x.optString("strColour2")).toString());
            return x != null;
        } catch (java.io.IOException | org.json.JSONException | RuntimeException e) {
            if (e instanceof Http.Refused && ((Http.Refused) e).code == 429 && !again) { android.os.SystemClock.sleep(61000); return fetch(team, sport, k, true); }
            synchronized (asked) { asked.remove(k); }               // with the next look at the page
            return false;
        }
    }
    private static String small(String badge) { return badge.isEmpty() ? "" : badge + "/small"; }

    /** The team that is meant: of this sport, and called like that, also by one of its other names. Better none than another one. */
    static JSONObject pick(JSONArray l, String team, String sport) {
        if (l == null) return null;
        String k = Games.key(team);
        JSONObject near = null, same = null;
        for (int i = 0; i < l.length(); i++) {
            JSONObject o = l.optJSONObject(i);
            if (o == null || !sport.isEmpty() && !sport.contains(o.optString("strSport", "?"))) continue;
            if (Games.key(o.optString("strTeam")).equals(k)) {
                if (!sport.isEmpty() || o.optString("strSport").equals("Soccer")) return o;
                if (same == null) same = o;                          // the guide does not say which sport: football first, then whatever is called exactly so
            }
            if (sport.isEmpty()) continue;
            for (String s : (o.optString("strTeamAlternate") + "," + o.optString("strTeamShort") + "," + o.optString("strKeywords")).split(",")) if (near == null && !s.trim().isEmpty() && Games.key(s).equals(k)) near = o;
        }
        return same != null ? same : near;
    }

    private synchronized League league(String words) {
        if (leagues == null) {
            leagues = new ArrayList<>();
            try (java.io.InputStream in = tv.c.getAssets().open("leagues.json")) {
                JSONArray l = new JSONArray(new String(Http.all(in, 1 << 20), java.nio.charset.StandardCharsets.UTF_8));
                for (int i = 0; i < l.length(); i++) {
                    JSONObject o = l.getJSONObject(i);
                    League g = new League();
                    g.words = Pattern.compile("(?<![\\p{L}\\p{N}])(?:" + o.getString("words") + ")(?![\\p{L}\\p{N}])");
                    g.badge = o.getString("badge") + "/small";
                    JSONArray b = o.getJSONArray("backs");
                    for (int j = 0; j < b.length(); j++) g.backs.add(b.getString(j));
                    leagues.add(g);
                }
            } catch (java.io.IOException | org.json.JSONException e) { Tv.log("leagues", e); }
        }
        for (League g : leagues) if (g.words.matcher(words).find()) return g;
        return null;
    }
}
