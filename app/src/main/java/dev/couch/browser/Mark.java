package dev.couch.browser;

import org.json.JSONObject;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Locale;

/** One mark of one place, on the scale of that place. None is ever worked out from another. */
final class Mark {
    private static final List<String> ORDER = Arrays.asList("Rotten Tomatoes", "IMDb", "Metacritic", "TMDB", "TVmaze", "Trakt", "CinemaScore");
    /** "TMDB", "IMDb". The mean of what a place says about single episodes says so: "Mean of 24 episodes at TVmaze". */
    final String from;
    /** As the place writes it: "8.3", "82%", "A-". */
    final String mark;
    /** The same as a number, and the highest there is: 8.3 of 10. Both 0 for letters. */
    final float value, of;
    /** How many people gave it, or 0 when that is not said. */
    final int votes;

    Mark(String from, String mark, int votes) {
        this.from = from; this.mark = mark; this.votes = votes;
        float most = mark.endsWith("%") || from.equals("Metacritic") ? 100 : 10, v = -1;
        try { v = Float.parseFloat(mark.replace("%", "")); } catch (NumberFormatException ignored) { }
        boolean good = v >= 0 && v <= most;
        value = good ? v : 0;
        of = good ? most : 0;
    }

    /** What Home says as a number, or null. TMDB and Trakt write theirs in percent. */
    static Mark told(JSONObject o) {
        String from = Play.text(o, "From");
        double v = o.optDouble("Mark", 0), of = o.optDouble("Of", 0), whole = v * 100 / of;
        if (from.isEmpty() || !(v > 0 && v <= of) || of != 10 && of != 100) return null;
        String mark = from.equals("Metacritic") ? "" + Math.round(whole) : of == 100 || from.equals("TMDB") || from.equals("Trakt") ? Math.round(whole) + "%" : String.format(Locale.ROOT, "%.1f", v);
        return new Mark(from, mark, Math.max(0, o.optInt("Votes")));
    }

    /** From 0 to 10, to compare; 0 when it is written in letters. */
    float ten() { return of > 0 ? value * 10 / of : 0; }

    /** One of ten, as TVmaze and IMDb write it, or null for nothing. */
    static Mark ofTen(String from, JSONObject o, String k) {
        double v = o == null ? 0 : o.optDouble(k, 0);
        return v > 0 && v <= 10 ? new Mark(from, String.format(Locale.ROOT, "%.1f", v), 0) : null;
    }

    /** The same as TMDB and Trakt write it on their pages: in percent. Nothing when nobody voted. */
    static Mark percent(String from, JSONObject o, String k, String votes) {
        double v = o == null ? 0 : o.optDouble(k, 0);
        return v > 0 && v <= 10 && (o.optInt(votes) > 0 || !o.has(votes)) ? new Mark(from, Math.round(v * 10) + "%", o.optInt(votes)) : null;
    }

    /** Always in the same order, each place once: the first that says something counts. */
    static List<Mark> sorted(List<Mark> l) {
        List<Mark> o = new ArrayList<>();
        for (Mark m : l) { boolean had = false; for (Mark x : o) had |= x.from.equals(m.from); if (!had) o.add(m); }
        o.sort((a, b) -> place(a) - place(b));
        return o;
    }
    private static int place(Mark m) { int i = ORDER.indexOf(m.from); return i < 0 ? ORDER.size() : i; }

    /** The mark of one place in a list, or null. */
    static Mark at(List<Mark> l, String from) { for (Mark m : l) if (m.from.equals(from)) return m; return null; }

    @Override public String toString() { return from + " " + mark + (votes > 0 ? " (" + votes + ")" : ""); }
}
