package dev.couch.browser;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.IOException;
import java.util.ArrayList;
import java.util.Collections;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.TimeUnit;

/**
 * What is popular, new, alike and well reviewed. Wikipedia, Wikidata and TVmaze always answer (see Open);
 * TMDB, Trakt and OMDb add to that once the user has typed in a key of their own.
 */
final class Discover {
    /** One title as TMDB knows it. */
    static final class Card {
        byte kind;
        int id, genres;
        short year;
        float rating;
        String name, other, about = "", poster, wide, article, note;
        /** The same title in the user's own service, if it is there. */
        Item item;
        /** A wide picture was asked for already. */
        boolean sought;

        String meta() {
            StringBuilder b = new StringBuilder(kind == Item.MOVIE ? "Movie" : "Show");
            if (year > 0) b.append(", ").append(year);
            int n = 0;
            for (int g = 0; g < Titles.GENRES.length && n < 2; g++) if ((genres >> g & 1) == 1) { b.append(", ").append(Titles.GENRES[g].toLowerCase(java.util.Locale.ROOT)); n++; }
            if (note != null) b.append(", ").append(note);
            if (rating > 0) b.append(", rated ").append(Math.round(rating * 10) / 10f);
            return b.toString();
        }
    }

    static final class Row { final String name; final List<Card> cards; Row(String name, List<Card> cards) { this.name = name; this.cards = cards; } }
    static final class Review { String who, from, day, text; int mark; }
    static final class Scores {
        /** Where from, and the mark as that place writes it. */
        final Map<String, String> marks = new LinkedHashMap<>();
        final List<Review> reviews = new ArrayList<>();
        /** What critics said, told by Wikipedia. */
        final List<String> said = new ArrayList<>();
        boolean omdb;
        String about = "";
        /** All that was written, what critics said first. */
        List<Review> all() {
            List<Review> l = new ArrayList<>(reviews);
            if (!said.isEmpty()) { Review r = new Review(); r.who = "What critics said"; r.from = "Wikipedia"; r.day = ""; r.text = String.join("\n\n", said); l.add(0, r); }
            return l;
        }
        /** Where the marks and the words are from. */
        java.util.Set<String> from() {
            java.util.Set<String> l = new java.util.LinkedHashSet<>();
            if (marks.containsKey("Rotten Tomatoes") || marks.containsKey("IMDb") || marks.containsKey("Metacritic")) l.add("Wikidata");
            if (omdb) l.add("OMDb");
            if (!said.isEmpty()) l.add("Wikipedia (CC BY-SA)");
            for (String n : new String[]{"TMDB", "TVmaze", "Trakt"}) if (marks.containsKey(n)) l.add(n);
            return l;
        }
        boolean any() { return !reviews.isEmpty() || !said.isEmpty() || marks.size() > 1; }
    }

    private static final long HALF_DAY = 12 * 3600000L, WEEK = 7 * 86400000L, EVER = Long.MAX_VALUE / 2;
    // TMDB's own numbers for what we call Action, Comedy and so on: for movies, then for shows.
    private static final int[][] KINDS = {{3, 10751, 10751}, {2, 16, 10762}, {4, 10402, 0}, {5, 99, 99}, {7, 28, 10759}, {8, 35, 35}, {9, 18, 18}, {10, 27, 0}, {11, 53, 9648}, {12, 80, 80},
            {13, 878, 10765}, {14, 10749, 0}, {15, 37, 37}, {16, 10752, 10768}, {17, 16, 16}, {19, 0, 10764}, {0, 0, 10763}, {7, 12, 0}, {13, 14, 0}, {16, 36, 0}, {11, 9648, 0}};

    private final Tv tv;
    final Open open;
    /** Everything about seasons, episodes and people. */
    final Deep deep;
    final Seasons seasons;
    final Life life;
    /** Films in cinemas soon, on TV tonight, award winners and short ones; and the rows of Home as they were made ready last. */
    final Soon soon;
    final HomeRows.Kept rowsOfHome;
    /** For Home. Null until fetched. */
    volatile List<Row> home;
    /** Whether they were chosen for a child. */
    volatile boolean homeKids;
    private volatile long homeTime;
    private volatile Catalog homeOf, knownOf;
    /** Titles of the user's service that TMDB described lately, for the big picture. */
    private final Map<String, Card> known = Collections.synchronizedMap(new LinkedHashMap<>());

    Discover(Tv tv, android.content.res.AssetManager assets) { this.tv = tv; open = new Open(tv, assets); deep = new Deep(tv, this); seasons = new Seasons(deep, this); life = new Life(deep, this); soon = new Soon(tv, this); rowsOfHome = new HomeRows.Kept(tv, this); }

    boolean on() { return tv.on("discover", true); }
    boolean tmdb() { return !tv.set("tmdb.key", "").isEmpty(); }
    private boolean trakt() { return !tv.set("trakt.id", "").isEmpty(); }

    // ---------------------------------------------------------------- asking

    /** Null when it is not at hand and may not be fetched. An old answer is better than none. */
    JSONObject get(String path, String query, long age, boolean fetch) throws IOException, JSONException {
        String key = tv.set("tmdb.key", "");
        if (key.isEmpty()) return null;
        String name = "tmdb/" + path + "?" + query, had = tv.db.info(name, age);
        if (!fetch && had == null) had = tv.db.info(name, EVER);
        if (had != null) return had.equals("{}") ? null : new JSONObject(had);
        if (!fetch) return null;
        try {
            String got = call(path, query, key);
            JSONObject o = new JSONObject(got);
            tv.db.info(name, got);
            return o;
        } catch (IOException | JSONException e) {
            if (e instanceof Http.Refused && ((Http.Refused) e).code == 404) { tv.db.info(name, "{}"); return null; }      // there is no such thing: not asked again each time
            had = tv.db.info(name, EVER);
            if (had != null) return new JSONObject(had);
            throw e;
        }
    }

    private String call(String path, String query, String key) throws IOException {
        boolean old = key.length() < 60;                          // short keys go in the address, long tokens in a header
        String u = tv.base("tmdb", "https://api.themoviedb.org") + "/3/" + path + "?" + (old ? "api_key=" + Http.enc(key) + "&" : "") + query;
        return old ? Http.polite(u, 20000) : Http.polite(u, 20000, "Authorization", "Bearer " + key);
    }

    /** Null when the key works, otherwise what to say. */
    String check(String key) {
        try { call("configuration", "", key); return null; }
        catch (Http.Refused e) { return e.code == 401 ? "TMDB does not know this key. Copy the API key again." : "TMDB answered with an error. Try again later."; }
        catch (IOException e) { return "TMDB could not be reached. Check the internet connection."; }
    }

    String picture(String path, String size) { return path == null || path.isEmpty() || path.equals("null") ? null : tv.base("tmdbimg", "https://image.tmdb.org") + "/t/p/" + size + path; }

    private static int genres(JSONArray a, boolean movie) {
        int g = 0;
        for (int i = 0; a != null && i < a.length(); i++) for (int[] k : KINDS) if (k[movie ? 1 : 2] == a.optInt(i) && a.optInt(i) != 0 && k[0] != 2) g |= 1 << k[0];
        return g;
    }

    Card card(JSONObject o, byte kind) {
        Card c = new Card();
        String type = o.optString("media_type");
        c.kind = type.equals("movie") ? Item.MOVIE : type.equals("tv") ? Item.SERIES : kind;
        boolean movie = c.kind == Item.MOVIE;
        c.id = o.optInt("id");
        c.name = o.optString(movie ? "title" : "name");
        c.other = o.optString(movie ? "original_title" : "original_name");
        String day = o.optString(movie ? "release_date" : "first_air_date");
        c.year = day.matches("\\d{4}.*") ? Short.parseShort(day.substring(0, 4)) : 0;
        c.rating = (float) o.optDouble("vote_average", 0);
        c.about = o.isNull("overview") ? "" : o.optString("overview");
        c.poster = o.isNull("poster_path") ? null : picture(o.optString("poster_path"), "w342");
        c.wide = o.isNull("backdrop_path") ? null : picture(o.optString("backdrop_path"), "w1280");
        c.genres = genres(o.optJSONArray("genre_ids"), movie);
        return c;
    }

    /** A list, best first. Cards of the user's own titles have them filled in. */
    private List<Card> list(String path, String query, byte kind, int pages, long age, boolean fetch) throws IOException, JSONException { return found(raw(path, query, kind, pages, age, fetch)); }
    List<Card> raw(String path, String query, byte kind, int pages, long age, boolean fetch) throws IOException, JSONException {
        List<Card> l = new ArrayList<>();
        Set<String> had = new HashSet<>();
        for (int p = 1; p <= pages; p++) {
            JSONObject o = get(path, query + (query.isEmpty() ? "" : "&") + "language=en-US&page=" + p, age, fetch);
            JSONArray a = o == null ? null : o.optJSONArray("results");
            if (a == null || a.length() == 0) break;
            for (int i = 0; i < a.length(); i++) {
                JSONObject x = a.getJSONObject(i);
                if (x.optBoolean("adult") || "person".equals(x.optString("media_type"))) continue;
                Card c = card(x, kind);
                if (!c.name.isEmpty() && had.add(c.kind + "/" + c.id)) l.add(c);
            }
            if (p >= o.optInt("total_pages", 1)) break;
        }
        return l;
    }

    /** Fills in which of these the user's service has. */
    List<Card> found(List<Card> l) {
        tv.catalog.match(l);
        for (Card c : l) if (c.item != null) learn(c);
        return l;
    }

    private void learn(Card c) {
        if (c.about.isEmpty() && c.wide == null) return;
        if (known.size() > 3000) known.clear();
        Card had = known.get(c.item.key());
        if (had == null || had.wide == null) known.put(c.item.key(), c);
    }

    /** Takes turns between lists, so that no single source decides. The same title from two places becomes one, with the best of both. */
    static List<Card> mix(List<List<Card>> all) {
        List<Card> l = new ArrayList<>();
        Map<String, Card> by = new java.util.HashMap<>();
        for (int i = 0, any = 1; any > 0; i++) {
            any = 0;
            for (List<Card> a : all) {
                if (i >= a.size()) continue;
                any++;
                Card c = a.get(i);
                String n = c.kind + "/" + Titles.same(c.name);
                Card o = null;
                for (int y = -1; o == null && y <= 1; y++) o = by.get(n + (c.year + y));
                if (o == null) { by.put(n + c.year, c); l.add(c); continue; }
                if (o.id == 0) o.id = c.id;
                if (o.wide == null) o.wide = c.wide;
                if (o.poster == null) o.poster = c.poster;
                if (o.about.isEmpty()) o.about = c.about;
                if (o.article == null || o.article.isEmpty()) o.article = c.article;
                if (o.rating == 0) o.rating = c.rating;
                if (o.note == null) o.note = c.note;
                o.genres |= c.genres;
                if (o.item == null) o.item = c.item;
            }
        }
        return l;
    }

    private interface Ask { List<Card> on() throws IOException, JSONException; }

    /** Every source that answers; one that is down does not matter. */
    private List<Card> all(Ask... from) { return found(gather(from)); }
    private List<Card> gather(Ask... from) {
        List<List<Card>> l = new ArrayList<>();
        if (on()) for (Ask a : from) try { long t = System.nanoTime(); l.add(a.on()); t = (System.nanoTime() - t) / 1000000; if (t > 300) Tv.log("a source took " + t + " ms", null); } catch (IOException | JSONException | RuntimeException e) { Tv.log("one source did not answer", e); }
        return mix(l);
    }

    private static List<Card> only(List<Card> l, byte kind) { List<Card> o = new ArrayList<>(); for (Card c : l) if (c.kind == kind) o.add(c); return o; }

    String[] traktHead() { return new String[]{"trakt-api-version", "2", "trakt-api-key", tv.set("trakt.id", ""), "Content-Type", "application/json"}; }
    String traktAt() { return tv.base("trakt", "https://api.trakt.tv"); }

    /** What people on Trakt are watching at this moment. */
    private List<Card> trakt(byte kind, boolean fetch) throws IOException, JSONException {
        List<Card> l = new ArrayList<>();
        if (!trakt()) return l;
        boolean movie = kind == Item.MOVIE;
        String name = "trakt/trending/" + kind, got = tv.db.info(name, fetch ? HALF_DAY : EVER);
        if (got == null && fetch) { got = Http.polite(traktAt() + (movie ? "/movies" : "/shows") + "/trending?limit=60&extended=full", 20000, traktHead()); new JSONArray(got); tv.db.info(name, got); }
        JSONArray a = got == null ? new JSONArray() : new JSONArray(got);
        for (int i = 0; i < a.length(); i++) {
            JSONObject o = a.getJSONObject(i).optJSONObject(movie ? "movie" : "show");
            if (o == null) continue;
            Card c = new Card();
            c.kind = kind; c.name = o.optString("title"); c.year = (short) o.optInt("year"); c.about = o.isNull("overview") ? "" : o.optString("overview"); c.rating = (float) o.optDouble("rating", 0);
            c.genres = Titles.genres(String.valueOf(o.opt("genres"))) & ~(Titles.MOVIES | Titles.NEWS | Titles.SPORTS);
            JSONObject id = o.optJSONObject("ids");
            if (id != null) c.id = id.optInt("tmdb");
            l.add(c);
        }
        return l;
    }

    static List<Item> mine(List<Card> l) {
        Set<Item> out = new java.util.LinkedHashSet<>();
        for (Card c : l) if (c.item != null && !c.item.adult) out.add(c.item);
        return new ArrayList<>(out);
    }

    Card known(Item t) { return known.get(t.key()); }

    // ---------------------------------------------------------------- lists of the user's own titles

    private static String word(byte kind) { return kind == Item.MOVIE ? "movie" : "tv"; }

    List<Item> popular(byte kind, boolean fetch) {
        return mine(all(() -> list("trending/" + word(kind) + "/week", "", kind, 5, HALF_DAY, fetch), () -> only(open.popular(fetch), kind), () -> trakt(kind, fetch), () -> list(word(kind) + "/popular", "", kind, 3, HALF_DAY, fetch)));
    }

    List<Item> latest(byte kind, boolean fetch) {
        return mine(all(() -> list(kind == Item.MOVIE ? "movie/now_playing" : "tv/on_the_air", "", kind, 5, HALF_DAY, fetch), () -> kind == Item.SERIES ? open.episodes(fetch) : new ArrayList<>(), () -> open.latest(kind, fetch)));
    }

    /** Most popular first within one kind, such as horror: what TMDB says, then this year's, then the well known. */
    List<Item> type(byte kind, int genre, int pages, boolean fetch) {
        List<Item> l = new ArrayList<>();
        if (!on()) return l;
        for (int[] k : KINDS) {
            int id = k[kind == Item.MOVIE ? 1 : 2];
            if (k[0] != genre || id == 0) continue;
            for (Item t : mine(all(() -> list("discover/" + word(kind), "sort_by=popularity.desc&include_adult=false&vote_count.gte=50&with_genres=" + id, kind, pages, 2 * HALF_DAY, fetch)))) if (!l.contains(t)) l.add(t);
        }
        List<Card> more = new ArrayList<>();
        for (Card c : all(() -> only(open.popular(fetch), kind), () -> open.latest(kind, fetch))) if ((c.genres >> genre & 1) == 1) more.add(c);
        for (Card c : wellKnown()) if (c.kind == kind && (c.genres >> genre & 1) == 1) more.add(c);
        for (Item t : mine(more)) if (!l.contains(t)) l.add(t);
        return l;
    }

    /** What a page shows of all this. Looked up in the user's list in one go and kept: a page that opens again only has to draw it. */
    static final class Rows { private Catalog of; /** The popular ones of this week were not there yet. */ boolean early; List<Item> hot = new ArrayList<>(), out = new ArrayList<>(); final Map<Integer, List<Item>> types = new java.util.HashMap<>(); boolean same(Rows o) { return hot.equals(o.hot) && out.equals(o.out) && types.equals(o.types); } }
    private final Rows[] rows = new Rows[3];
    private final Object[] turns = {new Object(), new Object(), new Object()};
    private final long[] warmed = new long[3];
    private final Catalog[] warmedOf = new Catalog[3];

    /** From what is stored; nothing is fetched. */
    Rows rows(byte kind) {
        synchronized (turns[kind]) {
            Rows r = rows[kind];
            if (r != null && r.of == tv.catalog) return r;
            final Catalog c = tv.catalog;
            List<Card> cards = new ArrayList<>();
            r = Keep.rows(c, kind, asked(), cards);
            if (r == null || r.hot.isEmpty()) return rows[kind] = build(kind);
            r.of = c;
            for (Card x : cards) learn(x);
            return rows[kind] = r;
        }
    }
    /** What the world watches this week was not fetched yet, neither films nor shows. */
    boolean nothing() { return rows(Item.MOVIE).early && rows(Item.SERIES).early; }
    /** What was made too early is made again when it is asked for. */
    private void late() { for (int k = 1; k < 3; k++) synchronized (turns[k]) { if (rows[k] != null && rows[k].early) rows[k] = null; } }
    private final int[] begun = new int[3], kept = new int[3];
    private String asked() { return "" + on() + tmdb() + trakt(); }

    private Rows build(byte kind) {
        long t = System.nanoTime();
        final int nth;
        synchronized (begun) { nth = ++begun[kind]; }
        Rows r = new Rows();
        final Catalog of = r.of = tv.catalog;
        if (!on()) return r;
        List<Card> hot = gather(() -> raw("trending/" + word(kind) + "/week", "", kind, 5, HALF_DAY, false), () -> only(open.popular(false), kind), () -> trakt(kind, false), () -> raw(word(kind) + "/popular", "", kind, 3, HALF_DAY, false));
        List<Card> out = gather(() -> raw(kind == Item.MOVIE ? "movie/now_playing" : "tv/on_the_air", "", kind, 5, HALF_DAY, false), () -> kind == Item.SERIES ? open.episodes(false) : new ArrayList<>(), () -> open.latest(kind, false));
        List<Card> any = gather(() -> only(open.popular(false), kind), () -> open.latest(kind, false)), every = new ArrayList<>(hot);
        Map<Integer, List<Card>> by = new java.util.HashMap<>();
        if (tmdb()) for (int[] k : KINDS) {
            int id = k[kind == Item.MOVIE ? 1 : 2];
            if (id == 0) continue;
            List<Card> x = gather(() -> raw("discover/" + word(kind), "sort_by=popularity.desc&include_adult=false&vote_count.gte=50&with_genres=" + id, kind, 2, 2 * HALF_DAY, false)), had = by.get(k[0]);
            if (had == null) by.put(k[0], x); else had.addAll(x);
            every.addAll(x);
        }
        every.addAll(out);
        every.addAll(any);
        found(every);
        r.early = hot.isEmpty();
        r.hot = mine(hot);
        r.out = mine(out);
        List<Card> known = wellKnown();
        for (int g = 0; g < Titles.GENRES.length; g++) {
            List<Card> l = new ArrayList<>();
            if (by.get(g) != null) l.addAll(by.get(g));
            for (Card c : any) if ((c.genres >> g & 1) == 1) l.add(c);
            for (Card c : known) if (c.kind == kind && (c.genres >> g & 1) == 1) l.add(c);
            List<Item> x = mine(l);
            r.types.put(g, new ArrayList<>(x.subList(0, Math.min(40, x.size()))));
        }
        Tv.log("suggestions matched in " + (System.nanoTime() - t) / 1000000 + " ms", null);
        if (r.early || r.hot.isEmpty() && r.out.isEmpty()) return r;            // not everything was fetched yet
        Set<Item> all = new java.util.LinkedHashSet<>(r.hot);
        all.addAll(r.out);
        for (List<Item> l : r.types.values()) all.addAll(l);
        List<Card> cards = new ArrayList<>();
        for (Item x : all) { Card k = known(x); if (k != null && k.item == x) cards.add(k); }
        // Two can be at it at once: the one that began first knows less, and does not take the place of the other.
        synchronized (begun) { if (of == tv.catalog && kept[kind] < nth) { kept[kind] = nth; Keep.rows(of, kind, asked(), r, cards); } }
        return r;
    }

    private final String[] youOf = new String[3];
    private final int[] youWho = new int[3];
    private final Catalog[] youIn = new Catalog[3];
    private final List<List<Item>> you = new ArrayList<>(java.util.Arrays.asList(null, null, null));
    /** For this person: worked out again only when they watched or saved something else, and then behind the scenes, for the next visit. */
    List<Item> forYou(List<Item> seen, byte kind) {
        final Catalog c = tv.catalog;
        final int who = tv.who();
        StringBuilder b = new StringBuilder();
        for (Item t : seen) b.append(' ').append(t.id);
        synchronized (you) {
            if (youIn[kind] == c && youWho[kind] == who) {
                List<Item> had = you.get(kind);
                if (b.toString().equals(youOf[kind])) return had;
                tv.calmly(() -> suggest(seen, kind, c, who, b.toString()), null);
                List<Item> rest = new ArrayList<>(had);
                rest.removeAll(seen);
                return rest;
            }
        }
        return suggest(seen, kind, c, who, b.toString());
    }

    private List<Item> suggest(List<Item> seen, byte kind, Catalog c, int who, String of) {
        List<Item> l = new ArrayList<>();
        try { l = forYou(seen, kind, false); } catch (IOException | JSONException e) { Tv.log("for you", e); }
        for (Item t : seen.isEmpty() ? c.front(kind).rated : c.forYou(seen, kind, 40)) if (l.size() < 40 && !l.contains(t)) l.add(t);
        synchronized (you) { youIn[kind] = c; youWho[kind] = who; youOf[kind] = of; you.set(kind, l); }
        return l;
    }

    /** The well-known titles, matched once for each state of the user's service. */
    private synchronized List<Card> wellKnown() {
        List<Card> l = open.known();
        Catalog c = tv.catalog;
        if (knownOf != c) { for (Card x : l) x.item = null; c.match(l); knownOf = c; }
        return l;
    }

    /** What people who liked this also liked, as far as the service has it. */
    List<Item> like(Item t, boolean fetch) throws IOException, JSONException {
        int id = id(t, fetch);
        return id == 0 || !on() ? new ArrayList<>() : mine(list(word(t.kind) + "/" + id + "/recommendations", "", t.kind, 2, WEEK, fetch));
    }

    /** Suggestions from the last few titles watched or saved, taking turns between them. */
    List<Item> forYou(List<Item> seen, byte kind, boolean fetch) throws IOException, JSONException {
        List<List<Item>> all = new ArrayList<>();
        if (!on()) return new ArrayList<>();
        for (Item t : seen) if (t.kind == kind && all.size() < 4) all.add(like(t, fetch));
        List<Item> l = new ArrayList<>();
        for (int i = 0, any = 1; any > 0; i++) {
            any = 0;
            for (List<Item> a : all) if (i < a.size()) { any++; if (!l.contains(a.get(i)) && !seen.contains(a.get(i))) l.add(a.get(i)); }
        }
        return l;
    }

    /** Fetches everything a page shows, a few at a time, so that showing it needs no waiting. True when something new came. */
    boolean warm(byte kind, List<Item> seen, List<Integer> genres) {
        long t = System.nanoTime(), now = android.os.SystemClock.elapsedRealtime();
        final Catalog c = tv.catalog;
        synchronized (turns[kind]) {                                // once in a while is enough, not at each visit
            if (warmedOf[kind] == c && now - warmed[kind] < 30 * 60000) return false;
            warmedOf[kind] = c; warmed[kind] = now;
        }
        ExecutorService pool = Executors.newFixedThreadPool(5, Tv::behind);
        List<java.util.concurrent.Callable<Object>> work = new ArrayList<>();
        work.add(() -> popular(kind, true));
        work.add(() -> latest(kind, true));
        for (int i = 0; i < Math.min(4, seen.size()); i++) { final Item x = seen.get(i); work.add(() -> like(x, true)); }
        for (int g : genres) work.add(() -> type(kind, g, 2, true));
        boolean any = false;
        try {
            for (java.util.concurrent.Future<Object> f : pool.invokeAll(work, 40, TimeUnit.SECONDS)) try { any |= !((List<?>) f.get()).isEmpty(); } catch (java.util.concurrent.ExecutionException | java.util.concurrent.CancellationException e) { Tv.log("tmdb", e); }
        } catch (InterruptedException e) { Thread.currentThread().interrupt(); }
        pool.shutdownNow();
        Tv.log("suggestions in " + (System.nanoTime() - t) / 1000000 + " ms", null);
        if (!any) { warmedOf[kind] = null; return false; }           // no network: again at the next visit
        Rows fresh = build(kind), had;
        synchronized (turns[kind]) { had = rows[kind]; rows[kind] = fresh; }
        synchronized (you) { youIn[kind] = null; }
        return had == null || !fresh.same(had) || tmdb() && !seen.isEmpty();
    }

    // ---------------------------------------------------------------- Home

    private volatile long homeTried;
    boolean homeOld() {
        long now = System.currentTimeMillis();
        return on() && (home == null || now - homeTime > HALF_DAY || homeOf != tv.catalog) && (homeOf != tv.catalog || now - homeTried > 10 * 60000);
    }

    /** Fetches the rows for Home. The slow one, new movies, comes last, and Home is told each time. */
    void home(boolean kids, Runnable part) {
        Tv.log("home asked", null);
        final Catalog c = tv.catalog;
        final boolean titles = !c.movies.isEmpty() || !c.shows.isEmpty();      // then Home only takes from here what fits the time of year
        homeTried = System.currentTimeMillis();
        List<Row> l = new ArrayList<>();
        if (kids) {
            if (tmdb()) {
                l.add(new Row("Family movies", all(() -> list("discover/movie", "sort_by=popularity.desc&include_adult=false&certification_country=US&certification.lte=PG&with_genres=10751", Item.MOVIE, 1, HALF_DAY, true))));
                l.add(new Row("Shows for kids", all(() -> list("discover/tv", "sort_by=popularity.desc&include_adult=false&with_genres=10762", Item.SERIES, 1, HALF_DAY, true))));
            }
        } else {
            List<Card> hot = all(() -> open.popular(true), () -> list("trending/all/week", "", Item.MOVIE, 2, HALF_DAY, true), () -> trakt(Item.MOVIE, true), () -> trakt(Item.SERIES, true));
            l.add(new Row("Popular movies", only(hot, Item.MOVIE)));
            final List<Card> shows = only(hot, Item.SERIES);
            if (shows.size() > 5) l.add(new Row("Popular shows", shows));
            l.add(new Row("New episodes", all(() -> open.episodes(true), () -> list("tv/on_the_air", "", Item.SERIES, 1, HALF_DAY, true))));
            boolean ready = false;
            try { ready = !open.latest(Item.MOVIE, false).isEmpty(); } catch (IOException | JSONException ignored) { }
            if (!ready) { homeOf = c; homeKids = kids; home = new ArrayList<>(l); if (!titles) part.run(); }
            List<Card> fresh = all(() -> list("movie/now_playing", "", Item.MOVIE, 1, HALF_DAY, true), () -> open.latest(Item.MOVIE, true));
            fresh = new ArrayList<>(fresh.subList(0, Math.min(24, fresh.size())));
            try { open.fill(fresh); } catch (IOException | JSONException e) { Tv.log("pictures", e); }
            for (int i = fresh.size() - 1; i >= 0; i--) if (fresh.get(i).poster == null && fresh.get(i).wide == null) fresh.remove(i);
            for (Card x : fresh) if (x.item != null) learn(x);
            l.add(1, new Row("New movies", fresh));
            homeOf = c; homeKids = kids; home = new ArrayList<>(l); if (!titles) part.run();
            if (shows.size() <= 5) {                      // Wikipedia alone names few shows: this year's best known ones join them
                List<Card> more = all(() -> shows, () -> open.latest(Item.SERIES, true));
                more = new ArrayList<>(more.subList(0, Math.min(20, more.size())));
                try { open.fill(more); } catch (IOException | JSONException e) { Tv.log("pictures", e); }
                open.dress(more);
                for (int i = more.size() - 1; i >= 0; i--) if (more.get(i).poster == null && more.get(i).wide == null) more.remove(i);
                l.add(l.size() - 1, new Row("Popular shows", more));
            }
            // What fits the time of year.
            int day = java.util.Calendar.getInstance().get(java.util.Calendar.MONTH) * 100 + java.util.Calendar.getInstance().get(java.util.Calendar.DAY_OF_MONTH);
            String about = day >= 1101 && day <= 1131 ? "Q28026639" : day >= 915 && day <= 931 ? "Q200092" : null;
            if (about != null) {
                List<Card> season = all(() -> open.about(about));
                season = new ArrayList<>(season.subList(0, Math.min(40, season.size())));
                try { open.fill(season); open.fill(season); } catch (IOException | JSONException e) { Tv.log("pictures", e); }
                // Only films about Christmas, not every one that happens to be set then.
                if (day >= 1101) for (int i = season.size() - 1; i >= 0; i--) { String s = season.get(i).about; if (!s.substring(0, Math.min(200, s.length())).contains("Christmas")) season.remove(i); }
                for (int i = season.size() - 1; i >= 0; i--) if (season.get(i).poster == null) season.remove(i);
                l.add(0, new Row(day >= 1101 ? "Christmas movies" : "Scary movies", season));
            }
        }
        boolean any = false;
        for (Row r : l) any |= !r.cards.isEmpty();
        homeOf = c;
        if (any) { homeTime = System.currentTimeMillis(); homeKids = kids; home = l; }
        late();
        StringBuilder m = new StringBuilder();
        if (any) for (Row r : l) if (season(r.name)) for (Card x : r.cards) m.append(x.name).append('\n');
        boolean other = any && !homeMark().equals("" + m.toString().hashCode());
        if (other) tv.db.info("home/mark", homeMark = "" + m.toString().hashCode());
        if (!titles || other) part.run();
        if (!kids && soon.fetch()) part.run();
        Tv.log("home done in " + (System.currentTimeMillis() - homeTried) + " ms", null);
    }

    static boolean season(String row) { return row.equals("Christmas movies") || row.equals("Scary movies"); }
    private volatile String homeMark;
    /** Changes when Home has something else to show from here. After a start it is what it was, until the rows are fetched again. */
    String homeMark() {
        if (tv.catalog.movies.isEmpty() && tv.catalog.shows.isEmpty()) return "world" + System.identityHashCode(home);
        String s = homeMark;
        if (s == null) { s = tv.db.info("home/mark", EVER); homeMark = s = s == null ? "" + "".hashCode() : s; }
        return s;
    }

    /** Another picture for a title whose own is missing or does not come: from another copy of it, or from what TMDB or TVmaze say. Null when there is none. Not on the screen's thread. */
    String poster(Card c, Set<String> not) {
        for (Item v = c.item; v != null; v = v.next) { String s = tv.db.more(v.id)[0]; if (s != null && s.startsWith("http") && !not.contains(s)) return s; }
        Card k = c.item == null ? null : known(c.item);
        if (k != null && k.poster != null && !not.contains(k.poster)) return k.poster;
        if (!on()) return null;
        try {
            int id = c.id != 0 ? c.id : tmdb() ? id(c.kind, c.name, c.year, true) : 0;
            JSONObject o = id == 0 ? null : details(c.kind, id);
            String s = o == null || o.isNull("poster_path") ? null : picture(o.optString("poster_path"), "w342");
            if (s == null && c.kind == Item.SERIES) s = open.pictures(c.name, c.year)[0];
            return s == null || s.isEmpty() || not.contains(s) ? null : s;
        } catch (IOException | JSONException | RuntimeException e) { Tv.log("a poster", e); return null; }
    }

    /** Somebody else of the same kind sat down: what everybody gets stays, what was made for one person goes. */
    void other() { List<Row> had = home; long tried = homeTried; forget(); home = had; homeTried = tried; }

    void forget() { home = null; homeTried = 0; for (int k = 1; k < 3; k++) synchronized (turns[k]) { rows[k] = null; warmedOf[k] = null; } synchronized (you) { youIn[1] = youIn[2] = null; } }

    // ---------------------------------------------------------------- one title

    /** TMDB's number for a title of the service: by name and year. 0 when it has none. */
    int id(Item t, boolean fetch) throws IOException, JSONException {
        Card c = known(t);
        return c != null && c.id != 0 ? c.id : id(t.kind, t.name, t.year, fetch);
    }

    int id(byte kind, String name, int year, boolean fetch) throws IOException, JSONException {
        JSONObject o = get("search/" + word(kind), "query=" + Http.enc(name) + (year > 0 ? (kind == Item.SERIES ? "&first_air_date_year=" : "&year=") + year : ""), 30 * 2 * HALF_DAY, fetch);
        JSONArray r = o == null ? null : o.optJSONArray("results");
        return r == null || r.length() == 0 ? 0 : r.getJSONObject(0).optInt("id");
    }

    JSONObject details(byte kind, int id) throws IOException, JSONException { return id == 0 ? null : get(word(kind) + "/" + id, "language=en-US&append_to_response=credits,videos,external_ids,reviews", WEEK, true); }

    String wide(JSONObject o) { return o.isNull("backdrop_path") ? null : picture(o.optString("backdrop_path"), "w1280"); }

    /** A wide picture of a title: from TMDB with a key, for shows also from TVmaze. Null when there is none. */
    String art(byte kind, String name, int year, int id) {
        if (!on()) return null;
        try {
            JSONObject o = tmdb() ? details(kind, id != 0 ? id : id(kind, name, year, true)) : null;
            String s = o == null ? null : wide(o);
            return s != null || kind != Item.SERIES ? s : open.pictures(name, year)[1];
        } catch (IOException | JSONException | RuntimeException e) { Tv.log("artwork", e); return null; }
    }

    static String trailer(JSONObject o) {
        JSONObject vs = o.optJSONObject("videos");
        JSONArray v = vs == null ? null : vs.optJSONArray("results");
        String any = "";
        for (int i = 0; v != null && i < v.length(); i++) {
            JSONObject x = v.optJSONObject(i);
            if (!"YouTube".equals(x.optString("site"))) continue;
            if ("Trailer".equals(x.optString("type"))) return x.optString("key");
            if (any.isEmpty()) any = x.optString("key");
        }
        return any;
    }

    /** Marks from everywhere, what critics said, and what viewers wrote. The TMDB details may be missing. */
    Scores scores(byte kind, String name, int year, String article, JSONObject o) {
        Scores s = new Scores();
        Map<String, String> m = new java.util.HashMap<>();
        JSONObject ex = o == null ? null : o.optJSONObject("external_ids");
        String imdb = ex == null || ex.isNull("imdb_id") ? "" : ex.optString("imdb_id");
        try {
            JSONObject w = open.title(kind, name, year, article, imdb), marks = w.optJSONObject("marks");
            if (imdb.isEmpty()) imdb = w.optString("imdb");
            for (java.util.Iterator<String> i = marks == null ? Collections.<String>emptyIterator() : marks.keys(); i.hasNext(); ) { String k = i.next(); m.put(k, marks.optString(k)); }
            JSONArray a = w.optJSONArray("said");
            for (int i = 0; a != null && i < a.length(); i++) s.said.add(a.optString(i));
            s.about = w.optString("about");
        } catch (IOException | JSONException | RuntimeException e) { Tv.log("open marks", e); }
        if (o != null && o.optDouble("vote_average", 0) > 0 && o.optInt("vote_count", 1) > 0) m.put("TMDB", Math.round(o.optDouble("vote_average") * 10) + "%");
        boolean real = imdb.matches("tt\\d{5,10}");
        if (real && !tv.set("omdb.key", "").isEmpty()) try {
            String k = "omdb/" + imdb, got = tv.db.info(k, WEEK);
            if (got == null) { got = Http.polite(tv.base("omdb", "https://www.omdbapi.com") + "/?i=" + imdb + "&apikey=" + Http.enc(tv.set("omdb.key", "")), 20000); new JSONObject(got); tv.db.info(k, got); }
            JSONArray a = new JSONObject(got).optJSONArray("Ratings");
            s.omdb = a != null && a.length() > 0;
            for (int i = 0; a != null && i < a.length(); i++) {
                String from = a.getJSONObject(i).optString("Source"), v = a.getJSONObject(i).optString("Value");
                m.put(from.startsWith("Internet") ? "IMDb" : from, v.replaceAll("/10+$", ""));
            }
        } catch (IOException | JSONException e) { Tv.log("omdb", e); }
        if (o != null) wrote(s, o.optJSONObject("reviews"));
        if (real && trakt()) try {
            String at = (kind == Item.MOVIE ? "/movies/" : "/shows/") + imdb, k = "trakt" + at, got = tv.db.info(k, WEEK);
            if (got == null) {
                got = new JSONObject().put("about", new JSONObject(Http.polite(traktAt() + at + "?extended=full", 20000, traktHead()))).put("said", new JSONArray(Http.polite(traktAt() + at + "/comments/likes?limit=10", 20000, traktHead()))).toString();
                tv.db.info(k, got);
            }
            JSONObject t = new JSONObject(got);
            double v = t.getJSONObject("about").optDouble("rating", 0);
            if (v > 0) m.put("Trakt", Math.round(v * 10) + "%");
            s.reviews.addAll(trakt(t.opt("said")));
        } catch (IOException | JSONException e) { Tv.log("trakt", e); }
        for (String n : new String[]{"Rotten Tomatoes", "IMDb", "Metacritic", "TMDB", "TVmaze", "Trakt", "CinemaScore"}) if (m.containsKey(n)) s.marks.put(n, m.get(n));
        if (!s.marks.isEmpty()) tv.db.info(marksKey(kind, name, year), new JSONObject(s.marks).toString());
        return s;
    }

    /** What people wrote at Trakt, without what gives a story away. */
    static List<Review> trakt(Object said) {
        List<Review> l = new ArrayList<>();
        for (JSONObject x : Deep.list(said)) {
            if (x.optBoolean("spoiler")) continue;
            Review w = new Review();
            w.who = Play.text(Deep.in(x, "user"), "username");
            if (w.who.isEmpty()) w.who = "Someone";
            w.from = "Trakt";
            w.text = tidy(Play.text(x, "comment").replaceAll("(?is)\\[spoiler\\].*?(\\[/spoiler\\]|$)", ""));
            w.mark = Deep.in(x, "user_stats").optInt("rating");
            String day = Play.text(x, "created_at");
            w.day = day.length() >= 10 ? day.substring(0, 10) : "";
            if (w.text.length() > 20) l.add(w);
        }
        return l;
    }

    private static String marksKey(byte kind, String name, int year) { return "marks/" + kind + "/" + Titles.same(name) + "/" + year; }

    /** The marks of a title that was looked at lately, or null. Never goes online. */
    Map<String, String> marks(byte kind, String name, int year) {
        String had = tv.db.info(marksKey(kind, name, year), 2 * WEEK);
        if (had == null) return null;
        Map<String, String> m = new LinkedHashMap<>();
        try { JSONObject o = new JSONObject(had); for (java.util.Iterator<String> i = o.keys(); i.hasNext(); ) { String k = i.next(); m.put(k, o.getString(k)); } } catch (JSONException e) { return null; }
        return m;
    }

    private static String tidy(String s) { return s.replaceAll("<[^>]{1,200}>", "").replaceAll("[*_]{1,3}(?=\\S)|(?<=\\S)[*_]{1,3}", "").replace("\r", "").replaceAll("\n{3,}", "\n\n").trim(); }

    private static void wrote(Scores s, JSONObject r) {
        JSONArray a = r == null ? null : r.optJSONArray("results");
        for (int i = 0; a != null && i < a.length(); i++) {
            JSONObject x = a.optJSONObject(i), d = x == null ? null : x.optJSONObject("author_details");
            if (x == null) continue;
            Review w = new Review();
            w.who = x.optString("author");
            w.from = "TMDB";
            w.text = tidy(x.optString("content"));
            w.mark = d == null || d.isNull("rating") ? 0 : (int) Math.round(d.optDouble("rating", 0));
            w.day = x.optString("created_at").length() >= 10 ? x.optString("created_at").substring(0, 10) : "";
            if (!w.text.isEmpty()) s.reviews.add(w);
        }
    }
}
