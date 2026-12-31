package dev.couch.browser;

import org.json.JSONException;
import org.json.JSONObject;

import java.io.IOException;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/** The seasons and episodes of a show, with the marks of every place that has some. A whole season is one question for each place. */
final class Seasons {
    /** Somebody in one episode. */
    static final class Played {
        String name = "", part = "", picture = "";
        @Override public String toString() { return name + ", " + part; }
    }
    static final class Episode {
        int season, number, minutes;
        String name = "", about = "";
        /** "2008-01-20", or "". */
        String date = "";
        /** A picture from it, and all there are on the page of one episode. */
        String still = "";
        final List<String> stills = new ArrayList<>();
        List<Mark> marks = new ArrayList<>();
        /** "series", "season" or "middle" for the end of all, of its season, or before a long break; otherwise "". */
        String finale = "";
        final List<Played> guests = new ArrayList<>();
        final List<String> director = new ArrayList<>(), writer = new ArrayList<>(), from = new ArrayList<>();
        /** Only on the page of one episode. */
        List<Discover.Review> reviews = new ArrayList<>();
        /** It was shown already, as far as is known. */
        boolean out() { return date.isEmpty() || date.compareTo(Deep.day(0)) <= 0; }
    }
    static final class Season {
        int number;
        String name = "", about = "", picture = "", date = "", ended = "";
        List<Mark> marks = new ArrayList<>();
        /** In a list of seasons only what TVmaze says. */
        List<Episode> episodes = new ArrayList<>();
        final List<String> from = new ArrayList<>();
    }

    private final Deep deep;
    private final Discover discover;
    Seasons(Deep deep, Discover discover) { this.deep = deep; this.discover = discover; }

    // ---------------------------------------------------------------- what TVmaze says

    private static String picture(JSONObject j) { return Deep.web(Play.text(Deep.in(j, "image"), "original")); }

    private static Episode maze(JSONObject j, int n) {
        Episode e = new Episode();
        e.season = n; e.number = j.optInt("number");
        if (e.number < 1) return null;                              // a special: every place counts them another way
        e.name = Play.text(j, "name"); e.about = Open.plain(Play.text(j, "summary")); e.date = Play.text(j, "airdate"); e.minutes = j.optInt("runtime"); e.still = picture(j);
        mark(e.marks, Mark.ofTen("TVmaze", Deep.in(j, "rating"), "average"));
        for (JSONObject g : Deep.list(Deep.inside(j, "guestcast"))) {
            JSONObject who = Deep.in(g, "person"), as = Deep.in(g, "character");
            Played p = new Played();
            p.name = Play.text(who, "name"); p.part = Play.text(as, "name"); p.picture = picture(who).isEmpty() ? picture(as) : picture(who);
            if (!p.name.isEmpty()) e.guests.add(p);
        }
        for (JSONObject g : Deep.list(Deep.inside(j, "guestcrew"))) made(e, Play.text(g, "guestCrewType"), Play.text(Deep.in(g, "person"), "name"));
        e.from.add(Deep.MAZE);
        return e;
    }
    private static void made(Episode e, String job, String name) {
        if (job.equals("Director")) Deep.add(e.director, name);
        else if (job.matches("Writer|Teleplay|Story|Screenplay")) Deep.add(e.writer, name);
    }
    private static void mark(List<Mark> l, Mark m) { if (m != null) l.add(m); }
    private static Season season(JSONObject j) {
        Season s = new Season();
        s.number = j.optInt("number");
        if (s.number < 1) return null;
        s.name = Play.text(j, "name"); s.about = Open.plain(Play.text(j, "summary")); s.picture = picture(j); s.date = Play.text(j, "premiereDate"); s.ended = Play.text(j, "endDate");
        s.from.add(Deep.MAZE);
        return s;
    }

    // ---------------------------------------------------------------- the same episode at two places

    /** Whether two places mean the same episode by one number: places count in different ways, and a mark must not land on the wrong one. */
    private static boolean fits(Episode a, String name, String date) {
        Long x = Deep.day(a.date), y = Deep.day(date);
        boolean days = x != null && y != null, names = !a.name.isEmpty() && !name.isEmpty();
        return days && Math.abs(x - y) < 3 || names && Titles.same(a.name).equals(Titles.same(name)) || !days && !names;
    }

    /** The episode a place means, or a new one when none has this number. Null when the number means another one here. */
    private static Episode at(List<Episode> l, int season, int number, String name, String date) {
        if (number < 1) return null;
        for (Episode e : l) if (e.number == number) {
            if (fits(e, name, date)) return e;
            // Counted another way: by its name then.
            if (!name.isEmpty()) for (Episode o : l) if (Titles.same(o.name).equals(Titles.same(name))) return o;
            return null;
        }
        Episode e = new Episode();
        e.season = season; e.number = number; e.date = date.length() >= 10 ? date.substring(0, 10) : "";
        l.add(e);
        return e;
    }

    // ---------------------------------------------------------------- marks of a season

    /** Of the seasons that have an item of their own at Wikidata. Of a mark without a scale nobody knows what it says. */
    private Map<Integer, List<Mark>> own(String imdb, long age) throws IOException, JSONException {
        Map<Integer, List<Mark>> out = new HashMap<>();
        if (imdb.isEmpty()) return out;
        Object j = deep.deep("wikidata/seasons/" + imdb, age, () -> deep.sparql("SELECT ?n ?v ?b ?d WHERE{?f wdt:P345 \"" + imdb + "\". ?s p:P179 ?x. ?x ps:P179 ?f;pq:P1545 ?n. ?s p:P444 ?r. ?r ps:P444 ?v;pq:P447 ?b. OPTIONAL{?r pq:P585 ?d}}"));
        Map<Integer, org.json.JSONArray> by = new HashMap<>();
        for (JSONObject o : Deep.bindings(j)) try {
            int n = Integer.parseInt(Deep.value(o, "n"));
            if (!by.containsKey(n)) by.put(n, new org.json.JSONArray());
            by.get(n).put(o);
        } catch (NumberFormatException ignored) { }
        for (Map.Entry<Integer, org.json.JSONArray> s : by.entrySet()) {
            List<Mark> l = new ArrayList<>();
            for (Map.Entry<String, String> m : Open.wikidata(new JSONObject().put("results", new JSONObject().put("bindings", s.getValue()))).entrySet()) l.add(new Mark(m.getKey(), m.getValue(), 0));
            out.put(s.getKey(), l);
        }
        return out;
    }

    /** Its own marks, and the mean of its episodes at TVmaze under a name that says so. */
    private static void finish(Season s, Object trakt, Map<Integer, List<Mark>> own, List<Episode> episodes) {
        for (JSONObject x : Deep.list(trakt)) if (x.optInt("number", -1) == s.number) {
            Mark m = Mark.percent("Trakt", x, "rating", "votes");
            if (m != null) { s.marks.add(m); Deep.add(s.from, "Trakt"); }
            break;
        }
        List<Mark> more = own == null ? null : own.get(s.number);
        if (more != null) { s.marks.addAll(more); Deep.add(s.from, "Wikidata"); }
        int n = 0;
        float sum = 0;
        for (Episode e : episodes) { Mark m = Mark.at(e.marks, "TVmaze"); if (m != null) { n++; sum += m.value; } }
        // Half of them at least, or it says nothing about the season.
        if (n > 1 && n * 2 >= episodes.size()) s.marks.add(new Mark("Mean of " + n + " episodes at TVmaze", String.format(java.util.Locale.ROOT, "%.1f", sum / n), 0));
        s.marks = Mark.sorted(s.marks);
    }

    // ---------------------------------------------------------------- all seasons

    /** All seasons with their marks, to see where a show is good. Everything about their episodes is in season(). */
    List<Season> all(String name, int y) {
        List<Season> l = new ArrayList<>();
        final Deep.Show s;
        try { s = deep.show(name, y); } catch (IOException | JSONException | RuntimeException e) { Tv.log("no seasons", e); return l; }
        long age = s.over() ? Deep.MONTH : Deep.DAY;
        List<Object> got = Deep.together(
                () -> s.id() == 0 ? null : deep.deep("tvmaze/episodes/" + s.id(), age, () -> deep.maze("/shows/" + s.id() + "/episodes")),
                () -> s.tmdb == 0 ? null : deep.tmdb("tv/" + s.tmdb, "language=en-US", age),
                () -> s.imdb.isEmpty() ? null : deep.trakt("shows/" + s.imdb + "/seasons?extended=full", age),
                () -> own(s.imdb, age));
        for (JSONObject x : s.seasons()) { Season one = season(x); if (one != null) l.add(one); }
        for (JSONObject x : Deep.list(Deep.object(got.get(1)).opt("seasons"))) {
            int n = x.optInt("season_number");
            if (n < 1) continue;
            Season at = null;
            for (Season o : l) if (o.number == n) { at = o; break; }
            if (at == null) { at = new Season(); at.number = n; l.add(at); }
            tmdb(at, x);
        }
        for (JSONObject x : Deep.list(got.get(0))) { Episode e = maze(x, x.optInt("season")); if (e != null) for (Season o : l) if (o.number == e.season) o.episodes.add(e); }
        for (Season o : l) finish(o, got.get(2), marks(got.get(3)), o.episodes);
        l.sort((a, b) -> Integer.compare(a.number, b.number));
        return l;
    }
    @SuppressWarnings("unchecked") private static Map<Integer, List<Mark>> marks(Object o) { return (Map<Integer, List<Mark>>) o; }

    private void tmdb(Season s, JSONObject x) {
        String name = Play.text(x, "name");
        if (s.name.isEmpty() && !name.equals("Season " + s.number)) s.name = name;
        if (s.about.isEmpty()) s.about = Play.text(x, "overview");
        if (s.date.isEmpty()) s.date = Play.text(x, "air_date");
        if (s.picture.isEmpty()) s.picture = deep.picture(Play.text(x, "poster_path"), "w780");
        mark(s.marks, Mark.percent("TMDB", x, "vote_average", ""));
        Deep.add(s.from, "TMDB");
    }

    // ---------------------------------------------------------------- one season

    /** One season with all its episodes. What nobody has is empty; whoever does not answer is left out. */
    Season season(String name, int y, int n) {
        try { return season(deep.show(name, y), n); }
        catch (IOException | JSONException | RuntimeException e) { Tv.log("no season", e); Season s = new Season(); s.number = n; return s; }
    }

    private Season season(Deep.Show s, int n) {
        long age = s.done(n) ? Deep.MONTH : Deep.DAY;
        Season o = null;
        int at = 0;
        for (JSONObject x : s.seasons()) if (x.optInt("number", -1) == n) { o = season(x); at = x.optInt("id"); break; }
        if (o == null) { o = new Season(); o.number = n; }
        final int id = at;
        String omdb = deep.tv.set("omdb.key", "");
        List<Object> got = Deep.together(
                () -> id == 0 ? null : deep.deep("tvmaze/season/" + id, age, () -> deep.maze("/seasons/" + id + "/episodes?embed[]=guestcast&embed[]=guestcrew")),
                () -> s.tmdb == 0 ? null : deep.tmdb("tv/" + s.tmdb + "/season/" + n, "language=en-US", age),
                () -> s.imdb.isEmpty() ? null : deep.trakt("shows/" + s.imdb + "/seasons/" + n + "?extended=full", age),
                () -> s.imdb.isEmpty() ? null : deep.trakt("shows/" + s.imdb + "/seasons?extended=full", age),
                () -> s.imdb.isEmpty() || omdb.isEmpty() ? null : deep.deep("omdb/" + s.imdb + "/" + n, age, () -> Http.polite(deep.tv.base("omdb", "https://www.omdbapi.com") + "/?i=" + s.imdb + "&Season=" + n + "&apikey=" + Http.enc(omdb), 20000)),
                () -> own(s.imdb, age));
        List<Episode> l = o.episodes;
        for (JSONObject x : Deep.list(got.get(0))) { Episode e = maze(x, n); if (e != null) l.add(e); }
        if (got.get(1) instanceof JSONObject) {
            tmdb(o, (JSONObject) got.get(1));
            for (JSONObject x : Deep.list(((JSONObject) got.get(1)).opt("episodes"))) tmdb(l, x, n);
        }
        for (JSONObject x : Deep.list(got.get(2))) {
            Episode e = at(l, n, x.optInt("number"), Play.text(x, "title"), Play.text(x, "first_aired"));
            if (e == null) continue;
            if (e.name.isEmpty()) e.name = Play.text(x, "title");
            if (e.about.isEmpty()) e.about = Play.text(x, "overview");
            mark(e.marks, Mark.percent("Trakt", x, "rating", "votes"));
            String t = Play.text(x, "episode_type");
            if (e.finale.isEmpty()) e.finale = t.equals("series_finale") ? "series" : t.equals("season_finale") ? "season" : t.equals("mid_season_finale") ? "middle" : "";
            Deep.add(e.from, "Trakt");
        }
        for (JSONObject x : Deep.list(Deep.object(got.get(4)).opt("Episodes"))) {
            Mark m = Mark.ofTen("IMDb", x, "imdbRating");
            Episode e = m == null ? null : at(l, n, x.optInt("Episode"), Play.text(x, "Title"), Play.text(x, "Released"));
            if (e != null) { e.marks.add(m); Deep.add(e.from, "OMDb (CC BY-NC)"); }
        }
        l.sort((a, b) -> Integer.compare(a.number, b.number));
        for (Episode e : l) e.marks = Mark.sorted(e.marks);
        // The last one of a season that is over.
        Episode last = l.isEmpty() ? null : l.get(l.size() - 1);
        if (last != null && s.past(n) && !last.date.isEmpty() && last.out() && !last.finale.equals("middle") && !last.finale.equals("series")) last.finale = s.over() && n >= s.newest() ? "series" : "season";
        finish(o, got.get(3), marks(got.get(5)), l);
        for (Episode e : l) for (String f : e.from) Deep.add(o.from, f);
        return o;
    }

    private void tmdb(List<Episode> l, JSONObject x, int n) {
        Episode e = at(l, n, x.optInt("episode_number"), Play.text(x, "name"), Play.text(x, "air_date"));
        if (e == null) return;
        if (e.name.isEmpty()) e.name = Play.text(x, "name");
        if (e.about.isEmpty()) e.about = Play.text(x, "overview");
        if (e.date.isEmpty()) e.date = Play.text(x, "air_date");
        if (e.still.isEmpty()) e.still = deep.picture(Play.text(x, "still_path"), "original");
        if (e.minutes == 0) e.minutes = x.optInt("runtime");
        mark(e.marks, Mark.percent("TMDB", x, "vote_average", "vote_count"));
        String t = Play.text(x, "episode_type");
        if (e.finale.isEmpty()) e.finale = t.equals("finale") ? "season" : t.equals("mid_season") ? "middle" : "";
        for (JSONObject g : Deep.list(x.opt("guest_stars"))) {
            String name = Play.text(g, "name"), face = deep.picture(Play.text(g, "profile_path"), "w185");
            if (name.isEmpty()) continue;
            Played p = null;
            for (Played o : e.guests) if (Titles.same(o.name).equals(Titles.same(name))) { p = o; break; }
            if (p == null) { p = new Played(); p.name = name; e.guests.add(p); }
            if (p.part.isEmpty()) p.part = Play.text(g, "character");
            if (p.picture.isEmpty()) p.picture = face;
        }
        for (JSONObject c : Deep.list(x.opt("crew"))) made(e, Play.text(c, "job"), Play.text(c, "name"));
        Deep.add(e.from, "TMDB");
    }

    // ---------------------------------------------------------------- one episode

    /** What its season says, and with keys more pictures and what people wrote. Null when nobody knows it. */
    Episode episode(String name, int y, int season, int number) { return episode(name, y, season, l -> { for (Episode x : l) if (x.number == number) return x; return null; }); }
    /** The one that is meant by an episode of a service. */
    Episode episode(String name, int y, Play.Episode here) { return episode(name, y, here.season, l -> Episodes.told(here, l)); }

    private interface Which { Episode of(List<Episode> l); }
    private Episode episode(String name, int y, int season, Which which) {
        try {
            Deep.Show s = deep.show(name, y);
            Episode e = which.of(season(s, season).episodes);
            if (e == null) return null;
            int number = e.number;
            Deep.add(e.stills, e.still);
            // Only where the places agree on what this episode is.
            if (s.tmdb != 0 && e.from.contains("TMDB")) try {
                JSONObject j = deep.tmdb("tv/" + s.tmdb + "/season/" + season + "/episode/" + number + "/images", "", Deep.MONTH);
                int n = 0;
                for (JSONObject x : Deep.list(Deep.object(j).opt("stills"))) if (n++ < 12) Deep.add(e.stills, deep.picture(Play.text(x, "file_path"), "original"));
            } catch (IOException | JSONException x) { Tv.log("no stills", x); }
            if (e.from.contains("Trakt")) try {
                e.reviews = Discover.trakt(deep.trakt("shows/" + s.imdb + "/seasons/" + season + "/episodes/" + number + "/comments/likes?limit=10", Deep.WEEK));
            } catch (IOException | JSONException x) { Tv.log("no comments", x); }
            return e;
        } catch (IOException | JSONException | RuntimeException e) { Tv.log("no episode", e); return null; }
    }
}
