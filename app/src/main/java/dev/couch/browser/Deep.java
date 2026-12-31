package dev.couch.browser;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;
import org.json.JSONTokener;

import java.io.IOException;
import java.util.ArrayList;
import java.util.Collections;
import java.util.Iterator;
import java.util.List;
import java.util.concurrent.Callable;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import java.util.regex.Pattern;

/**
 * What else is known of a film or show: awards, money, places, and when the next episode comes. Seasons and episodes are in Seasons, somebody's life in Life.
 * The same rules as in the core (apps/core/src/discover): what nobody has is empty, whoever does not answer is left out, and nothing is made up.
 */
final class Deep {
    static final long DAY = 86400000L, WEEK = 7 * DAY, MONTH = 30 * DAY;
    static final String MAZE = "TVmaze (CC BY-SA)";
    static final Pattern IMDB = Pattern.compile("tt\\d{5,10}");
    /** Names in English, or those that are the same everywhere. */
    static final String LABELS = "SERVICE wikibase:label{bd:serviceParam wikibase:language \"en,mul\"}";

    static final class Award {
        String name = "";
        /** For a title who got it, for a person what for; or "". */
        String of = "";
        int year;
        /** Otherwise it was only named for it. */
        boolean won;
        private String is() { return name + "\n" + year + "\n" + of; }
        @Override public String toString() { return name + " " + year + (won ? " won" : " named") + (of.isEmpty() ? "" : " " + of); }
    }
    static final class Money {
        long amount;
        /** "USD", or its name when it has no such code; "worldwide", a country, or "" when it is not said. */
        String currency = "", place = "";
        @Override public String toString() { return amount + " " + currency + (place.isEmpty() ? "" : " " + place); }
    }
    static final class More {
        /** Won ones first, then the newest. */
        List<Award> awards = new ArrayList<>();
        final List<Money> budget = new ArrayList<>(), income = new ArrayList<>();
        /** Where it was filmed, and what it is based on. */
        final List<String> languages = new ArrayList<>(), countries = new ArrayList<>(), places = new ArrayList<>(), after = new ArrayList<>(), music = new ArrayList<>(), companies = new ArrayList<>(), from = new ArrayList<>();
        /** Of a show, as TVmaze calls it: "Running", "Ended"; and the channel or service it was made for. */
        String state = "", on = "";
        /** The next episode, or null; its number is 0 for a special. */
        Seasons.Episode next;
    }

    /** A show at the places that have episodes. */
    static final class Show {
        /** What TVmaze says, with its seasons, its cast and what comes next; or empty. */
        JSONObject maze = new JSONObject();
        String imdb = "";
        int tmdb;
        int id() { return maze.optInt("id"); }
        boolean over() { return "Ended".equals(maze.optString("status")); }
        List<JSONObject> seasons() { return list(inside(maze, "seasons")); }
        /** The last one that began. */
        int newest() {
            int n = 0;
            for (JSONObject s : seasons()) { String d = Play.text(s, "premiereDate"); if (!d.isEmpty() && d.length() <= 10 && d.compareTo(day(0)) <= 0) n = Math.max(n, s.optInt("number")); }
            return n;
        }
        /** Nothing new comes in this season. */
        boolean past(int n) { return over() || n > 0 && n < newest(); }
        /** Its marks have settled too: it ended more than a month ago. */
        boolean done(int n) {
            String end = "";
            for (JSONObject s : seasons()) if (s.optInt("number", -1) == n) { end = Play.text(s, "endDate"); break; }
            return past(n) && end.compareTo(day(30)) < 0;
        }
    }

    final Tv tv;
    private final Discover discover;
    Deep(Tv tv, Discover d) { this.tv = tv; discover = d; }

    // ---------------------------------------------------------------- reading answers

    static List<JSONObject> list(Object a) {
        List<JSONObject> l = new ArrayList<>();
        if (a instanceof JSONArray) for (int i = 0; i < ((JSONArray) a).length(); i++) { JSONObject o = ((JSONArray) a).optJSONObject(i); if (o != null) l.add(o); }
        return l;
    }
    static JSONObject object(Object o) { return o instanceof JSONObject ? (JSONObject) o : new JSONObject(); }
    static JSONObject in(JSONObject o, String k) { return object(o.opt(k)); }
    static Object inside(JSONObject o, String k) { return in(o, "_embedded").opt(k); }
    static List<JSONObject> bindings(Object j) { return list(in(object(j), "results").opt("bindings")); }
    static String value(JSONObject o, String k) { return Play.text(in(o, k), "value"); }
    /** A name, or "" when Wikidata has only a number for it. */
    static String label(JSONObject o, String k) { String s = value(o, k); return s.matches("Q\\d+") || s.startsWith("http") ? "" : s; }
    static boolean item(String q) { return q.matches("Q\\d{1,11}"); }
    static int year(String day) { return day.matches("(?s)\\d{4}.*") ? Integer.parseInt(day.substring(0, 4)) : 0; }
    static String web(String url) { return url.startsWith("http") ? url : ""; }
    static void add(List<String> l, String s) { if (!s.isEmpty() && !l.contains(s)) l.add(s); }
    private static java.text.SimpleDateFormat days() {
        java.text.SimpleDateFormat f = new java.text.SimpleDateFormat("yyyy-MM-dd", java.util.Locale.US);
        f.setTimeZone(java.util.TimeZone.getTimeZone("UTC"));
        f.setLenient(false);
        return f;
    }
    static String day(int back) { return days().format(new java.util.Date(System.currentTimeMillis() - back * DAY)); }
    /** The number of a day, or null. */
    static Long day(String s) {
        if (!s.matches("(?s)\\d{4}-\\d\\d-\\d\\d.*")) return null;
        try { return days().parse(s.substring(0, 10)).getTime() / DAY; } catch (java.text.ParseException e) { return null; }
    }

    // ---------------------------------------------------------------- asking

    interface Ask { String on() throws IOException, JSONException; }

    /** Asks and keeps the answer; NULL when nobody has it. An old answer is better than none. */
    Object deep(String key, long age, Ask ask) throws IOException, JSONException {
        String had = tv.db.info(key, age);
        if (had == null) try {
            try { had = ask.on(); } catch (Http.Refused e) { if (e.code != 404) throw e; had = "null"; }
            new JSONTokener(had).nextValue();
            tv.db.info(key, had);
        } catch (IOException | JSONException e) { had = tv.db.info(key, Long.MAX_VALUE / 2); if (had == null) throw e; }
        return new JSONTokener(had).nextValue();
    }

    String maze() { return tv.base("tvmaze", "https://api.tvmaze.com"); }
    /** TVmaze sends much that nobody here reads, and a long answer does not fit in the window of the database. */
    String maze(String path) throws IOException, JSONException { Object j = new JSONTokener(Open.text(maze() + path, 25000)).nextValue(); slim(j); return j.toString(); }
    private static final String[] UNREAD = {"_links", "url", "medium", "airstamp", "airtime", "updated", "gender", "country", "deathday", "schedule", "weight", "dvdCountry"};
    private static void slim(Object j) {
        if (j instanceof JSONArray) for (int i = 0; i < ((JSONArray) j).length(); i++) slim(((JSONArray) j).opt(i));
        if (!(j instanceof JSONObject)) return;
        JSONObject o = (JSONObject) j;
        for (String k : UNREAD) o.remove(k);
        for (Iterator<String> i = o.keys(); i.hasNext(); ) slim(o.opt(i.next()));
    }
    String sparql(String q) throws IOException { return Open.text(tv.base("wikidata", "https://query.wikidata.org") + "/sparql?format=json&query=" + Http.enc(q), 70000); }
    JSONObject tmdb(String path, String query, long age) throws IOException, JSONException { return discover.get(path, query, age, true); }
    Object trakt(String path, long age) throws IOException, JSONException {
        return tv.set("trakt.id", "").isEmpty() ? JSONObject.NULL : deep("trakt/" + path, age, () -> Http.polite(discover.traktAt() + "/" + path, 20000, discover.traktHead()));
    }
    String picture(String path, String size) { String s = discover.picture(path, size); return s == null ? "" : s; }

    /** All at once, as each is another place. Null for whoever does not answer. */
    @SafeVarargs static List<Object> together(Callable<Object>... work) {
        ExecutorService pool = Executors.newFixedThreadPool(work.length, Tv::behind);
        List<Object> l = new ArrayList<>();
        try {
            for (Future<Object> f : pool.invokeAll(java.util.Arrays.asList(work))) try { l.add(f.get()); } catch (ExecutionException e) { Tv.log("a place did not answer", e.getCause() instanceof Exception ? (Exception) e.getCause() : e); l.add(null); }
        } catch (InterruptedException e) { Thread.currentThread().interrupt(); while (l.size() < work.length) l.add(null); }
        pool.shutdownNow();
        return l;
    }

    // ---------------------------------------------------------------- finding a show

    /** The show of this name and time; one of another time is another show. */
    Show show(String name, int y) throws IOException, JSONException {
        final String tidy = Titles.same(name);
        Exception bad = null;
        int id = 0;
        Show show = new Show();
        try {
            id = number(deep("tvmaze/id/" + tidy + "/" + y, WEEK, () -> {
                int near = 0, best = 0;
                for (JSONObject x : list(new JSONTokener(Open.text(maze() + "/search/shows?q=" + Http.enc(name), 15000)).nextValue())) {
                    JSONObject s = in(x, "show");
                    int first = year(Play.text(s, "premiered"));
                    if (!Titles.same(Play.text(s, "name")).equals(tidy) || y != 0 && first != 0 && Math.abs((long) first - y) > 1) continue;
                    // The very year first: two of one name can be a year apart.
                    if (best == 0 && first == y) best = s.optInt("id");
                    if (near == 0) near = s.optInt("id");
                }
                return "" + (best != 0 ? best : near);
            }));
        } catch (IOException | JSONException e) { bad = e; }
        if (id == 0) try {
            // Under another name there: Wikipedia may know it, and with it the number.
            JSONObject j = object(deep("open/show/" + tidy + "/" + y, WEEK, () -> {
                String[] page = discover.open.page(Item.SERIES, name, y, null);
                if (page == null) return "null";
                List<JSONObject> l = bindings(new JSONTokener(sparql("SELECT ?m ?i WHERE{OPTIONAL{wd:" + page[1] + " wdt:P8600 ?m} OPTIONAL{wd:" + page[1] + " wdt:P345 ?i}} LIMIT 1")).nextValue());
                return l.isEmpty() ? "null" : new JSONObject().put("m", value(l.get(0), "m")).put("i", value(l.get(0), "i")).toString();
            }));
            show.imdb = j.optString("i");
            id = number(j.optString("m"));
            bad = null;
        } catch (IOException | JSONException e) { bad = e; }
        if (id != 0) {
            final int n = id;
            final Ask ask = () -> maze("/shows/" + n + "?embed[]=seasons&embed[]=nextepisode&embed[]=cast");
            try {
                show.maze = object(deep("tvmaze/show/" + n, MONTH, ask));
                if (show.id() != 0 && !show.over()) show.maze = object(deep("tvmaze/show/" + n, DAY, ask));      // it goes on: asked again after a day
            } catch (IOException | JSONException e) { bad = e; }
            String i = Play.text(in(show.maze, "externals"), "imdb");
            if (IMDB.matcher(i).matches()) show.imdb = i;
        }
        if (!IMDB.matcher(show.imdb).matches()) show.imdb = "";
        if (discover.tmdb()) try {
            JSONObject o = show.imdb.isEmpty() ? null : tmdb("find/" + show.imdb, "external_source=imdb_id", MONTH);
            List<JSONObject> l = o == null ? new ArrayList<>() : list(o.opt("tv_results"));
            show.tmdb = l.isEmpty() ? 0 : l.get(0).optInt("id");
            // Only when name and year are right.
            if (show.tmdb == 0) for (Discover.Card c : discover.raw("search/tv", "query=" + Http.enc(name), Item.SERIES, 1, MONTH, true))
                if ((Titles.same(c.name).equals(tidy) || Titles.same(c.other).equals(tidy)) && (y == 0 || c.year == 0 || Math.abs((long) c.year - y) < 2)) { show.tmdb = c.id; break; }
        } catch (IOException | JSONException e) { if (bad == null) bad = e; }
        if (show.id() == 0 && show.tmdb == 0 && show.imdb.isEmpty()) { if (bad instanceof IOException) throw (IOException) bad; if (bad != null) throw (JSONException) bad; }
        return show;
    }
    private static int number(Object o) { try { return Math.max(0, Integer.parseInt(String.valueOf(o))); } catch (NumberFormatException e) { return 0; } }

    /** The number a title has at Wikidata, or "". */
    String itemOf(byte kind, String name, int y) throws IOException, JSONException {
        String q = String.valueOf(deep("open/item/" + kind + "/" + Titles.same(name) + "/" + y, 4 * WEEK, () -> { String[] p = discover.open.page(kind, name, y, null); return JSONObject.quote(p == null ? "" : p[1]); }));
        return item(q) ? q : "";
    }

    // ---------------------------------------------------------------- awards and facts

    /** Rows with k ("won" or "named"), vLabel, t and wLabel. One that was won is not said again as named. */
    static List<Award> awards(List<JSONObject> rows) {
        List<Award> l = new ArrayList<>();
        java.util.Set<String> had = new java.util.HashSet<>(), won = new java.util.HashSet<>();
        for (JSONObject x : rows) {
            Award a = new Award();
            a.name = label(x, "vLabel"); a.year = year(value(x, "t")); a.won = value(x, "k").equals("won"); a.of = label(x, "wLabel");
            if (a.name.isEmpty() || !had.add(a.is() + a.won)) continue;
            if (a.won) won.add(a.is());
            l.add(a);
        }
        l.removeIf(a -> !a.won && won.contains(a.is()));
        Collections.sort(l, (a, b) -> a.won != b.won ? a.won ? -1 : 1 : b.year - a.year);
        return l;
    }

    /** What nobody has is empty. Not on the screen's thread. */
    More more(byte kind, String name, int y) {
        More m = new More();
        Show show = null;
        if (kind == Item.SERIES) try { show = show(name, y); } catch (IOException | JSONException | RuntimeException e) { Tv.log("no show", e); }
        if (show != null && show.id() != 0) {
            m.state = Play.text(show.maze, "status");
            for (String k : new String[]{"network", "webChannel"}) if (m.on.isEmpty()) m.on = Play.text(in(show.maze, k), "name");
            JSONObject n = object(inside(show.maze, "nextepisode"));
            if (Play.text(n, "airdate").compareTo(day(0)) >= 0) { m.next = new Seasons.Episode(); m.next.season = n.optInt("season"); m.next.number = n.optInt("number"); m.next.name = Play.text(n, "name"); m.next.date = Play.text(n, "airdate"); }
            add(m.from, MAZE);
        }
        final String who;
        try {
            // The number at IMDb is surer than a name.
            String q = show != null && !show.imdb.isEmpty() ? "" : itemOf(kind, name, y);
            if (q.isEmpty() && (show == null || show.imdb.isEmpty())) return m;
            who = q.isEmpty() ? "?f wdt:P345 \"" + show.imdb + "\"." : "VALUES ?f{wd:" + q + "}";
        } catch (IOException | JSONException | RuntimeException e) { Tv.log("no item", e); return m; }
        List<Object> got = together(() -> deep("more/" + who, 4 * WEEK, () -> sparql(
                "SELECT ?k ?vLabel ?a ?c ?uLabel ?pl ?plLabel WHERE{" + who + "{VALUES(?p ?k){(wdt:P364 \"language\")(wdt:P495 \"country\")(wdt:P915 \"place\")(wdt:P144 \"after\")(wdt:P86 \"music\")(wdt:P272 \"company\")}?f ?p ?v}UNION"
                + "{VALUES(?p ?q ?k){(p:P2130 psv:P2130 \"budget\")(p:P2142 psv:P2142 \"income\")}?f ?p ?s.?s ?q ?x.?x wikibase:quantityAmount ?a;wikibase:quantityUnit ?u.MINUS{?s wikibase:rank wikibase:DeprecatedRank}"
                + "OPTIONAL{?u wdt:P498 ?c}OPTIONAL{?s pq:P3005 ?pl}}" + LABELS + "}")),
            // Its own, and those its people got for it.
            () -> deep("awards/" + who, 4 * WEEK, () -> sparql(
                "SELECT DISTINCT ?k ?v ?vLabel ?t ?wLabel WHERE{" + who + "{?f p:P166 ?s.?s ps:P166 ?v BIND(\"won\" AS ?k)OPTIONAL{?s pq:P1346 ?w}}UNION{?f p:P1411 ?s.?s ps:P1411 ?v BIND(\"named\" AS ?k)OPTIONAL{?s pq:P2453 ?w}}UNION"
                + "{?s pq:P1686 ?f;ps:P166 ?v.?w p:P166 ?s BIND(\"won\" AS ?k)}UNION{?s pq:P1686 ?f;ps:P1411 ?v.?w p:P1411 ?s BIND(\"named\" AS ?k)}OPTIONAL{?s pq:P585 ?t}" + LABELS + "}LIMIT 400")));
        for (JSONObject o : bindings(got.get(0))) {
            String k = value(o, "k"), v = label(o, "vLabel");
            if (k.equals("budget") || k.equals("income")) {
                Money x = new Money();
                try { x.amount = (long) Double.parseDouble(value(o, "a")); } catch (NumberFormatException e) { continue; }
                x.currency = value(o, "c").isEmpty() ? label(o, "uLabel") : value(o, "c");
                x.place = value(o, "pl").endsWith("/Q13780930") ? "worldwide" : label(o, "plLabel");
                List<Money> to = k.equals("budget") ? m.budget : m.income;
                boolean had = false;
                for (Money b : to) had |= b.toString().equals(x.toString());
                if (x.amount > 0 && !x.currency.isEmpty() && !had) to.add(x);
                continue;
            }
            List<String> to = k.equals("language") ? m.languages : k.equals("country") ? m.countries : k.equals("place") ? m.places : k.equals("after") ? m.after : k.equals("music") ? m.music : k.equals("company") ? m.companies : null;
            if (to != null) add(to, v);
        }
        m.awards = awards(bindings(got.get(1)));
        if (!bindings(got.get(0)).isEmpty() || !bindings(got.get(1)).isEmpty()) add(m.from, "Wikidata");
        return m;
    }
}
