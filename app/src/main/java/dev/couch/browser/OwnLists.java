package dev.couch.browser;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.IOException;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** What somebody keeps at Trakt, MDBList and Simkl: their lists as rows of Home, what they have seen there, and what they thought of it. The same questions as in apps/core/src/discover/own.rs. */
final class OwnLists {
    static final String[] PLACES = {"trakt", "mdblist", "simkl"};
    private static final long FRESH = 3 * 3600000L, EVER = Long.MAX_VALUE / 2;
    private static final int PAGES = 8;
    private static final String[][] SIMKL = {{"plantowatch", "Plan to watch"}, {"watching", "Watching"}, {"hold", "On hold"}, {"completed", "Completed"}, {"dropped", "Dropped"}};

    static final class One {
        final String from, id, name;
        final int count;
        One(String from, String id, String name, int count) { this.from = from; this.id = id; this.name = name; this.count = count; }
        String key() { return from + ":" + id; }
    }

    private final Tv tv;
    OwnLists(Tv tv) { this.tv = tv; }

    static String called(String from) { return from.equals("trakt") ? "Trakt" : from.equals("mdblist") ? "MDBList" : from.equals("simkl") ? "Simkl" : "TMDB"; }
    private static String key(String from) { return from.equals("mdblist") ? "mdblist.key" : from + ".token"; }
    boolean in(String from) { return !tv.set(key(from), "").isEmpty(); }
    boolean any() { for (String p : PLACES) if (in(p)) return true; return false; }
    void leave(String from) { for (String k : new String[]{"token", "refresh", "until", "key"}) tv.keep(from + "." + k, ""); }

    // ---------------------------------------------------------------- those on Home

    List<One> onHome() {
        List<One> l = new ArrayList<>();
        try { JSONArray a = new JSONArray(tv.set("ownrows:" + tv.who(), "[]")); for (int i = 0; i < a.length(); i++) { JSONArray x = a.getJSONArray(i); l.add(new One(x.getString(0), x.getString(1), x.getString(2), 0)); } } catch (JSONException e) { Tv.log("own rows", e); }
        return l;
    }
    void put(List<One> l) {
        JSONArray a = new JSONArray();
        for (One o : l) a.put(new JSONArray().put(o.from).put(o.id).put(o.name));
        tv.keep("ownrows:" + tv.who(), a.toString());
    }
    /** What its row is called: two of one name say where they are from. */
    static String row(List<One> all, One o) { int n = 0; for (One x : all) if (x.name.equals(o.name)) n++; return n > 1 || HomeRows.ORDER.contains(o.name) ? o.name + " at " + called(o.from) : o.name; }
    /** The place of a row among these, or -1. */
    static int place(Tv tv, String name) { List<One> l = tv.own.onHome(); for (int i = 0; i < l.size(); i++) if (row(l, l.get(i)).equals(name)) return i; return -1; }

    private String kept(One o) { return "you/" + tv.who() + "/list/" + o.from + "/" + o.id; }
    /** Changes with the lists on Home and with what is in them. */
    String mark() { StringBuilder b = new StringBuilder(); for (One o : onHome()) { String s = tv.db.info(kept(o), EVER); b.append(o.key()).append(s == null ? 0 : s.hashCode()); } return "" + b.toString().hashCode(); }

    /** What of a list is here, in its own order. Only from what came before. */
    List<Item> here(One o) {
        List<Discover.Card> cards = new ArrayList<>();
        String s = tv.db.info(kept(o), EVER);
        try { JSONArray a = new JSONArray(s == null ? "[]" : s); for (int i = 0; i < a.length(); i++) cards.add(card(a.getJSONArray(i).getInt(0), a.getJSONArray(i).getString(1), a.getJSONArray(i).getInt(2))); } catch (JSONException e) { Tv.log("a list", e); }
        tv.catalog.match(cards);
        List<Item> l = new ArrayList<>();
        for (Discover.Card c : cards) if (c.item != null && !l.contains(c.item) && tv.ok(c.item)) l.add(c.item);
        return l;
    }
    /** Asks for those that are old. True when something changed. Not on the screen's thread. */
    boolean fetch() {
        String was = mark();
        for (One o : onHome()) if (tv.db.info(kept(o), FRESH) == null) try {
            JSONArray a = new JSONArray();
            for (Discover.Card c : cards(o.from, o.id, new String[1])) a.put(new JSONArray().put((int) c.kind).put(c.name).put((int) c.year));
            tv.db.info(kept(o), a.toString());
        } catch (IOException | JSONException e) { Tv.log("a list of " + o.from, e); }
        return !was.equals(mark());
    }

    private static Discover.Card card(int kind, String name, int year) { Discover.Card c = new Discover.Card(); c.kind = (byte) kind; c.name = name; c.year = (short) year; return c; }

    // ---------------------------------------------------------------- asking

    /** In the viewer's words. */
    static String why(String from, Exception e) {
        int c = e instanceof Http.Refused ? ((Http.Refused) e).code : 0;
        String n = called(from);
        return c == 401 || c == 403 ? n + " did not accept this. Sign in again." : c == 404 ? n + " does not have this list, or it is private." : c == 420 || c == 426 || c == 429 ? n + " says it is too much for now. Try again later." : n + " did not answer. Try again in a while.";
    }

    private String at(String from) { return from.equals("trakt") ? tv.base("trakt", "https://api.trakt.tv") : from.equals("simkl") ? tv.base("simkl", "https://api.simkl.com") : tv.base("mdblist", "https://api.mdblist.com"); }
    private String url(String from, String path) {
        String more = path.indexOf('?') < 0 ? "?" : "&";
        return at(from) + path + (from.equals("trakt") ? "" : from.equals("simkl") ? more + "client_id=" + Http.enc(tv.set("simkl.id", "")) + "&app-name=lectusplay&app-version=1.0" : more + "apikey=" + Http.enc(tv.set("mdblist.key", "")));
    }
    private String[] head(String from) throws IOException, JSONException {
        if (from.equals("mdblist")) return new String[]{"Content-Type", "application/json"};
        if (in(from)) renew(from);
        String token = tv.set(from + ".token", "");
        List<String> l = new ArrayList<>();
        if (from.equals("trakt")) java.util.Collections.addAll(l, "trakt-api-version", "2", "trakt-api-key", tv.set("trakt.id", ""));
        java.util.Collections.addAll(l, "Content-Type", "application/json");
        if (!token.isEmpty()) java.util.Collections.addAll(l, "Authorization", "Bearer " + token);
        return l.toArray(new String[0]);
    }
    private Object ask(String from, String path) throws IOException, JSONException { return new org.json.JSONTokener(Http.polite(url(from, path), 20000, head(from))).nextValue(); }
    private boolean tell(String from, String path, JSONObject o) {
        try { Http.post(url(from, path), o.toString(), head(from)); return true; } catch (Http.Refused e) { Tv.log(from + " said no", e); return e.code == 409; } catch (IOException | JSONException e) { Tv.log("not told", e); return false; }
    }
    /** All pages of a list. Some places send everything at once, whatever page is asked for. */
    private List<JSONObject> pages(String from, String path) throws IOException, JSONException {
        List<JSONObject> all = new ArrayList<>();
        for (int p = 1; p <= PAGES; p++) {
            List<JSONObject> l = Deep.list(ask(from, path + (path.indexOf('?') < 0 ? "?" : "&") + "page=" + p + "&limit=250"));
            if (l.isEmpty() || p > 1 && l.get(0).toString().equals(all.get(0).toString())) break;
            all.addAll(l);
            if (l.size() != 250) break;
        }
        return all;
    }

    /** The lists somebody has at one place. */
    List<One> lists(String from) throws IOException, JSONException {
        Map<String, One> l = new LinkedHashMap<>();
        if (from.equals("trakt")) {
            l.put("watchlist", new One(from, "watchlist", "Watchlist", 0));
            l.put("recommended", new One(from, "recommended", "Recommended", 0));
            for (JSONObject x : Deep.list(ask(from, "/users/me/lists?limit=100"))) { String s = Play.text(Deep.in(x, "ids"), "slug"); if (!s.isEmpty()) l.put("me/" + s, new One(from, "me/" + s, Play.text(x, "name"), x.optInt("item_count"))); }
            try {
                for (JSONObject y : pages(from, "/users/likes/lists")) {
                    JSONObject x = Deep.in(y, "list");
                    String s = Play.text(Deep.in(x, "ids"), "slug"), who = Play.text(Deep.in(Deep.in(x, "user"), "ids"), "slug");
                    if (!s.isEmpty() && !who.isEmpty()) l.put(who + "/" + s, new One(from, who + "/" + s, Play.text(x, "name"), x.optInt("item_count")));
                }
            } catch (IOException e) { Tv.log("no liked lists", e); }
        } else if (from.equals("mdblist")) {
            l.put("watchlist", new One(from, "watchlist", "Watchlist", 0));
            List<JSONObject> o = Deep.list(ask(from, "/lists/user"));
            try { Object x = ask(from, "/lists/liked?limit=100"); o.addAll(Deep.list(x instanceof JSONObject ? ((JSONObject) x).opt("lists") : x)); } catch (IOException e) { Tv.log("no liked lists", e); }
            for (JSONObject x : o) if (x.optInt("id") > 0 && !l.containsKey("" + x.optInt("id"))) l.put("" + x.optInt("id"), new One(from, "" + x.optInt("id"), Play.text(x, "name"), x.optInt("items")));
        } else {
            ask(from, "/sync/activities");                           // only to find out whether the sign-in still counts
            for (String[] s : SIMKL) l.put(s[0], new One(from, s[0], s[1], 0));
        }
        return new ArrayList<>(l.values());
    }

    private static final Object[][] WAYS = {{Pattern.compile("(?i)mdblist\\.com/lists/([\\w.%-]+)/([\\w.%-]+)"), "mdblist"}, {Pattern.compile("(?i)trakt\\.tv/users/([\\w.%-]+)/lists/([\\w.%-]+)"), "trakt"},
            {Pattern.compile("(?i)trakt\\.tv/users/([\\w.%-]+)/(watchlist)"), "trakt"}, {Pattern.compile("(?i)themoviedb\\.org/list/(\\d+)()"), "tmdb"}};
    /** The list behind an address, whoever made it. */
    One behind(String link) throws IOException, JSONException, Sync.Problem {
        for (Object[] w : WAYS) {
            Matcher m = ((Pattern) w[0]).matcher(link);
            if (!m.find()) continue;
            String from = (String) w[1], id = from.equals("tmdb") ? m.group(1) : m.group(1) + "/" + m.group(2), name[] = {""};
            if (from.equals("trakt") && tv.set("trakt.id", "").isEmpty()) throw new Sync.Problem("key", "Lists of Trakt need your free client ID. Add it under Trakt first.");
            if (from.equals("tmdb") && tv.set("tmdb.key", "").isEmpty()) throw new Sync.Problem("key", "Lists of TMDB need your free key. Add it under TMDB first.");
            try { int n = cards(from, id, name).size(); String s = name[0].isEmpty() ? (from.equals("tmdb") ? id : m.group(2)).replace('-', ' ').trim() : name[0]; return new One(from, id, s.isEmpty() ? called(from) : s.substring(0, 1).toUpperCase(java.util.Locale.ROOT) + s.substring(1), n); }
            catch (IOException e) { throw new Sync.Problem("server", why(from, e)); }
        }
        throw new Sync.Problem("link", "This is not the address of a list at Trakt, MDBList or TMDB.");
    }

    /** A film or show inside of what a list says. Episodes and seasons count as their show. */
    private static Discover.Card one(JSONObject x) {
        JSONObject f = x.optJSONObject("movie"), o = f != null ? f : x.has("show") ? Deep.in(x, "show") : Deep.in(x, "anime");
        return card(f != null ? Item.MOVIE : Item.SERIES, Play.text(o, "title"), o.optInt("year"));
    }
    private static void add(List<Discover.Card> l, Discover.Card c) { if (!c.name.isEmpty()) l.add(c); }
    private static Discover.Card mdb(JSONObject x) { return card(Play.text(x, "mediatype").equals("movie") ? Item.MOVIE : Item.SERIES, Play.text(x, "title"), x.optInt("release_year")); }

    private List<Discover.Card> cards(String from, String id, String[] name) throws IOException, JSONException {
        List<Discover.Card> l = new ArrayList<>(), b = new ArrayList<>();
        if (from.equals("trakt") && id.equals("recommended")) {
            for (JSONObject x : Deep.list(ask(from, "/recommendations/movies?limit=50"))) add(l, card(Item.MOVIE, Play.text(x, "title"), x.optInt("year")));
            for (JSONObject x : Deep.list(ask(from, "/recommendations/shows?limit=50"))) add(b, card(Item.SERIES, Play.text(x, "title"), x.optInt("year")));
            return HomeRows.turns(l, b);
        }
        if (from.equals("trakt")) {
            String[] w = id.split("/", 2);
            String at = id.equals("watchlist") ? "/sync/watchlist" : w[1].equals("watchlist") ? "/users/" + w[0] + "/watchlist" : "/users/" + w[0] + "/lists/" + w[1] + "/items";
            if (at.endsWith("/items")) name[0] = Play.text(Deep.object(ask(from, at.substring(0, at.length() - 6))), "name");
            for (JSONObject x : pages(from, at)) add(l, one(x));
            return l;
        }
        if (from.equals("mdblist")) {
            if (!in(from)) { for (JSONObject x : Deep.list(new org.json.JSONTokener(Http.polite(tv.base("mdbpage", "https://mdblist.com") + "/lists/" + id + "/json", 20000)).nextValue())) add(l, mdb(x)); return l; }
            List<JSONObject> all = new ArrayList<>();
            for (int p = 0; p < PAGES; p++) {
                Object o = ask(from, (id.equals("watchlist") ? "/watchlist/items" : "/lists/" + id + "/items") + "?limit=250&offset=" + p * 250);
                List<JSONObject> x = Deep.list(o);
                if (o instanceof JSONObject) { x.addAll(Deep.list(((JSONObject) o).opt("movies"))); x.addAll(Deep.list(((JSONObject) o).opt("shows"))); }
                all.addAll(x);
                if (x.size() < 250) break;
            }
            // Films and shows come apart; the rank puts them back together.
            java.util.Collections.sort(all, (x, y) -> x.optInt("rank") - y.optInt("rank"));
            for (JSONObject x : all) add(l, mdb(x));
            return l;
        }
        if (from.equals("simkl")) {
            for (String kind : new String[]{"movies", "shows", "anime"}) {
                if (kind.equals("movies") && id.matches("watching|hold")) continue;
                for (JSONObject x : Deep.list(Deep.object(ask(from, "/sync/all-items/" + kind + "/" + id)).opt(kind))) add(kind.equals("movies") ? l : b, one(x));
            }
            return HomeRows.turns(l, b);
        }
        for (int p = 1; p <= PAGES; p++) {
            JSONObject o = new JSONObject(Http.polite(tv.base("tmdb", "https://api.themoviedb.org/3") + "/list/" + id + "?language=en-US&page=" + p + "&api_key=" + Http.enc(tv.set("tmdb.key", "")), 20000));
            name[0] = Play.text(o, "name");
            List<JSONObject> x = Deep.list(o.opt("items"));
            for (JSONObject i : x) { boolean show = Play.text(i, "media_type").equals("tv"); if (!Play.text(i, "media_type").equals("person")) add(l, card(show ? Item.SERIES : Item.MOVIE, Play.text(i, show ? "name" : "title"), Deep.year(Play.text(i, show ? "first_air_date" : "release_date")))); }
            if (x.isEmpty() || p >= o.optInt("total_pages", 1)) break;
        }
        return l;
    }

    // ---------------------------------------------------------------- what was seen there

    /** Marks here what was seen there, at its own time, and gives how many titles that were. Not on the screen's thread. */
    int bring(String from) throws IOException, JSONException {
        List<JSONObject> all = new ArrayList<>();
        if (from.equals("trakt")) { all.addAll(pages(from, "/sync/watched/movies")); all.addAll(pages(from, "/sync/watched/shows")); }
        else if (from.equals("simkl")) {
            all.addAll(Deep.list(Deep.object(ask(from, "/sync/all-items/movies/completed")).opt("movies")));
            for (String k : new String[]{"shows", "anime"}) all.addAll(Deep.list(Deep.object(ask(from, "/sync/all-items/" + k + "?extended=full&include_all_episodes=yes")).opt(k)));
        }
        List<Discover.Card> cards = new ArrayList<>();
        for (JSONObject x : all) cards.add(one(x));
        tv.catalog.match(cards);
        final int who = tv.who();
        int n = 0;
        java.util.Set<Item> had = new java.util.HashSet<>();
        for (int i = 0; i < all.size() && tv.who() == who; i++) {
            Item t = cards.get(i).item;
            if (t == null || !had.add(t)) continue;
            long when = Jellyfin.when(Play.text(all.get(i), "last_watched_at"));
            if (when == 0) when = System.currentTimeMillis();
            if (t.kind == Item.MOVIE) {
                TvDb.Watched w = tv.db.one(who, t.key());
                if (w == null || !w.done) { tv.db.watch(who, seen(t.key(), null, t, null, 0, when)); n++; }
                continue;
            }
            java.util.Set<String> want = new java.util.HashSet<>();
            for (JSONObject s : Deep.list(all.get(i).opt("seasons"))) for (JSONObject e : Deep.list(s.opt("episodes"))) if (s.optInt("number") > 0 && e.optInt("number") > 0) want.add(s.optInt("number") + "x" + e.optInt("number"));
            if (want.isEmpty()) continue;
            boolean some = false;
            try {
                Map<String, TvDb.Watched> parts = tv.db.parts(who, t.key());
                for (Play.Episode e : Play.episodes(tv, t)) {
                    TvDb.Watched w = parts.get(e.key(t));
                    if (!want.contains(e.season + "x" + e.num) || w != null && w.done) continue;
                    tv.db.watch(who, seen(e.key(t), t.key(), t, e.place(), e.secs, when));
                    some = true;
                }
            } catch (Exception e) { Tv.log("the episodes of " + t.name, e); }
            if (some) n++;
        }
        return n;
    }
    private TvDb.Watched seen(String key, String parent, Item t, String sub, int len, long when) {
        TvDb.Watched w = new TvDb.Watched();
        w.key = key; w.parent = parent; w.title = t.name; w.sub = sub; w.icon = tv.db.more(t.id)[0]; w.kind = t.kind; w.len = w.pos = len; w.time = when; w.done = true;
        return w;
    }

    // ---------------------------------------------------------------- what they thought of it, and what plays

    int rated(Item t) { try { return Integer.parseInt(tv.set("rated:" + tv.who() + ":" + t.key(), "0")); } catch (NumberFormatException e) { return 0; } }
    /** Out of ten; 0 takes it back. It is told wherever they are signed in. */
    void rate(Item t, int mark) {
        tv.keep("rated:" + tv.who() + ":" + t.key(), mark == 0 ? "" : "" + mark);
        if (tv.me().kids || !any()) return;
        tv.outside(() -> {
            for (String p : PLACES) if (in(p)) {
                JSONObject o = title(p, t.kind, t.name, t.year);
                if (o == null) continue;
                if (mark > 0) o.put("rating", mark);
                tell(p, mark > 0 ? "/sync/ratings" : "/sync/ratings/remove", new JSONObject().put(t.kind == Item.MOVIE ? "movies" : "shows", new JSONArray().put(o)));
            }
            return true;
        }, null);
    }
    /** A title as these places know it. MDBList knows them only by their number, so there it can be null. */
    private JSONObject title(String from, byte kind, String name, int year) throws JSONException {
        String imdb = "";
        try { imdb = new Open(tv, tv.c.getAssets()).title(kind, name, year, null, null).optString("imdb"); } catch (IOException | RuntimeException e) { Tv.log("no number", e); }
        if (from.equals("mdblist") && imdb.isEmpty()) return null;
        JSONObject o = new JSONObject().put("title", name);
        if (year > 0) o.put("year", year);
        return imdb.isEmpty() ? o : o.put("ids", new JSONObject().put("imdb", imdb));
    }

    private final Map<String, JSONObject> playing = new java.util.concurrent.ConcurrentHashMap<>();
    /** Tells MDBList and Simkl what plays; Trakt hears it from Online. What is start, pause or stop. */
    void watch(String what, Play p, float percent) {
        if (p.item == null || p.kind == Item.LIVE || tv.me().kids || tv.seeing() != null || !in("mdblist") && !in("simkl")) return;
        final Play.Episode e = p.episode();
        final String name = p.item.name;
        final int year = p.year;
        final byte kind = p.kind;
        tv.outside(() -> {
            for (String f : new String[]{"mdblist", "simkl"}) if (in(f)) {
                String k = f + name + year;
                JSONObject t = playing.get(k), o = new JSONObject();
                if (t == null) { t = title(f, kind, name, year); if (t == null) continue; if (playing.size() > 50) playing.clear(); playing.put(k, t); }
                t = new JSONObject(t.toString());
                // MDBList has the episode inside of its show.
                if (e == null) o.put("movie", t);
                else if (f.equals("mdblist")) o.put("show", t.put("season", new JSONObject().put("number", e.season).put("episode", new JSONObject().put("number", e.num))));
                else o.put("show", t).put("episode", new JSONObject().put("season", e.season).put("number", e.num));
                tell(f, "/scrobble/" + what, o.put("progress", Math.round(percent * 10) / 10.0));
            }
            return true;
        }, null);
    }

    // ---------------------------------------------------------------- signing in

    /** Null when the key works, otherwise what to say. */
    String check(String key) {
        try { Http.polite(at("mdblist") + "/user?apikey=" + Http.enc(key), 20000, "Content-Type", "application/json"); return null; }
        catch (Http.Refused e) { return e.code == 401 || e.code == 403 ? "MDBList does not know this key. Copy it again." : why("mdblist", e); } catch (IOException e) { return why("mdblist", e); }
    }

    private JSONObject simkl(String to, String form) throws IOException, JSONException { return new JSONObject(Http.post(at("simkl") + "/oauth2/" + to, form, "Content-Type", "application/x-www-form-urlencoded")); }
    /** As Online.traktCode. */
    String[] simklCode() throws IOException, JSONException {
        JSONObject o = simkl("device", "client_id=" + Http.enc(tv.set("simkl.id", "")) + "&scope=media%3Aread%20media%3Awrite");
        return new String[]{o.getString("device_code"), o.getString("user_code"), o.getString("verification_uri"), o.optString("interval", "5"), o.optString("expires_in", "900")};
    }
    boolean simklTry(String device) throws IOException, JSONException {
        try { keep("simkl", simkl("token", "grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Adevice_code&client_id=" + Http.enc(tv.set("simkl.id", "")) + "&device_code=" + Http.enc(device))); return true; }
        catch (Http.Refused e) { if (e.code == 429 || e.code >= 500 || e.body != null && (e.body.contains("authorization_pending") || e.body.contains("slow_down"))) return false; throw e; }
    }
    private void keep(String from, JSONObject o) throws JSONException { tv.keep(from + ".token", o.getString("access_token")); tv.keep(from + ".refresh", o.optString("refresh_token")); tv.keep(from + ".until", "" + (System.currentTimeMillis() + o.optLong("expires_in", 604800) * 1000)); }
    /** Each renewal uses up the pass for the next one, so they never run side by side. */
    private synchronized void renew(String from) throws IOException, JSONException {
        long until;
        try { until = Long.parseLong(tv.set(from + ".until", "0")); } catch (NumberFormatException e) { until = 0; }
        if (until == 0 || until > System.currentTimeMillis() + 3600000) return;
        try {
            if (from.equals("trakt")) tv.online.renew(); else keep(from, simkl("token", "grant_type=refresh_token&client_id=" + Http.enc(tv.set("simkl.id", "")) + "&refresh_token=" + Http.enc(tv.set("simkl.refresh", ""))));
        } catch (Http.Refused e) { Tv.log("not renewed", e); }        // the old one may still do
    }
}
