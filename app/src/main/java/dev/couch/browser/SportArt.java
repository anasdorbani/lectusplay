package dev.couch.browser;

import org.json.JSONObject;

/**
 * The colours of who plays, and the symbol of each sport. No badge of a club or a league and no photo of an event is shown or asked for: they belong to others.
 * The colours of the large leagues' teams are known by heart (assets/teams.json, written by apps/pack/teams.py), others come with the score or from the name.
 * The same rules as in apps/lectusplay/lib/sport_art.dart.
 */
final class SportArt {
    /** What one match looks like. */
    static final class Look { int one, two; }

    private final Tv tv;
    private JSONObject teams;
    SportArt(Tv tv) { this.tv = tv; }

    Look look(String home, String away, String sport, Scores.Score s) {
        Look l = new Look();
        l.one = colour(home, sport, s == null ? 0 : s.one);
        l.two = away.isEmpty() ? l.one : colour(away, sport, s == null ? 0 : s.two);
        if (!away.isEmpty() && near(l.one, l.two)) l.two = Ui.mix(l.two, 0xFF000000, .5f);
        return l;
    }
    private static boolean near(int a, int b) { int d = 0; for (int s = 0; s < 24; s += 8) d += Math.abs((a >> s & 255) - (b >> s & 255)); return d < 60; }

    private int colour(String team, String sport, int told) {
        for (String k : known(sport, Games.key(team)).split("\\|")) { int c = tone("#" + k); if (c != 0) return c; }
        return told != 0 ? told : Games.colour(team);
    }
    private synchronized String known(String sport, String key) {
        if (teams == null) try (java.io.InputStream in = tv.c.getAssets().open("teams.json")) { teams = new JSONObject(new String(Http.all(in, 1 << 20), java.nio.charset.StandardCharsets.UTF_8)); } catch (java.io.IOException | org.json.JSONException e) { teams = new JSONObject(); }
        JSONObject of = teams.optJSONObject(sport.isEmpty() ? "Football" : sport);
        return of == null ? "" : of.optString(key);
    }
    /** "#123a7a" as a ground for white words, or 0 for white, black and what is no colour. */
    static int tone(String s) {
        int c;
        try { c = android.graphics.Color.parseColor(s); } catch (RuntimeException e) { return 0; }
        int r = c >> 16 & 255, g = c >> 8 & 255, b = c & 255, light = (r * 3 + g * 6 + b) / 10;
        return light > 205 || light < 14 ? 0 : Ui.mix(c | 0xFF000000, 0xFF000000, light > 130 ? .5f : .25f);
    }

    /** What stands for a race, a fight night or a tournament. */
    static int symbol(String sport) {
        switch (sport) {
            case "American football": return R.drawable.ic_sport_american;
            case "Baseball": return R.drawable.ic_sport_baseball;
            case "Basketball": return R.drawable.ic_sport_basketball;
            case "Cricket": return R.drawable.ic_sport_cricket;
            case "Cycling": return R.drawable.ic_sport_cycling;
            case "Fighting": return R.drawable.ic_sport_fighting;
            case "Football": return R.drawable.ic_sport_football;
            case "Golf": return R.drawable.ic_sport_golf;
            case "Handball and volleyball": return R.drawable.ic_sport_volleyball;
            case "Ice hockey": return R.drawable.ic_sport_hockey;
            case "Racing": return R.drawable.ic_sport_racing;
            case "Rugby": return R.drawable.ic_sport_rugby;
            case "Tennis": return R.drawable.ic_sport_tennis;
            default: return R.drawable.ic_sport_any;
        }
    }
}
