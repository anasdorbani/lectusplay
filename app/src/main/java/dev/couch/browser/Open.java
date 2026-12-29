package dev.couch.browser;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Collections;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** Open sources that need no key: Wikipedia (what people read about, what critics said), Wikidata (new titles, marks) and TVmaze (episodes). */
final class Open {
    private static final long HALF_DAY = 12 * 3600000L, WEEK = 7 * 86400000L, EVER = Long.MAX_VALUE / 2;
    // Never the name a user may have set for their provider.
    private static final String[] WHO = {"User-Agent", "LectusPlay/1.0 (Android TV app)"};
    private final Tv tv;
    private final android.content.res.AssetManager assets;
    private List<Discover.Card> known;

    Open(Tv tv, android.content.res.AssetManager assets) { this.tv = tv; this.assets = assets; }

    private static String text(String url, int wait) throws IOException {
        if (url.contains("wikipedia.org/")) return new String(Http.modern(url, 8 << 20), StandardCharsets.UTF_8);
        try (InputStream in = Http.open(url, wait, WHO)) { return new String(Http.all(in, 8 << 20), StandardCharsets.UTF_8); }
    }

    private interface Make { String on() throws IOException, JSONException; }

    /** The stored answer while fresh; otherwise a new one; the old one when that fails. */
    private String kept(String key, long age, boolean fetch, Make m) throws IOException, JSONException {
        String had = tv.db.info(key, fetch ? age : EVER);
        if (had != null || !fetch) return had;
        try { String s = m.on(); tv.db.info(key, s); return s; }
        catch (IOException | JSONException e) { had = tv.db.info(key, EVER); if (had != null) return had; throw e; }
    }

    private String wiki() { return tv.base("wiki", "https://en.wikipedia.org"); }
    private String data(String q) throws IOException { return text(tv.base("wikidata", "https://query.wikidata.org") + "/sparql?format=json&query=" + Http.enc(q), 70000); }

    // ---------------------------------------------------------------- popular: what people read about

    private static final Pattern FILM = Pattern.compile("(?i)\\bfilm\\b"), SHOW = Pattern.compile("(?i)\\b(television|tv|web|anime|streaming) (mini)?series\\b|\\bsitcom\\b|\\bminiseries\\b|\\b(drama|comedy|crime|thriller|fantasy|animated) series\\b|\\btelevision (show|sitcom|programme)\\b"),
            NOT = Pattern.compile("(?i)\\b(actor|actress|director|producer|writer|filmmaker|composer|singer|critic|comedian|born|upcoming|film series|franchise|festival|awards?|soundtrack|character|video game|novel|studio|company|list of)\\b"), YEAR = Pattern.compile("\\b(19[0-9]\\d|20\\d\\d)\\b");

    /** Films and shows among the articles read most over the last days. */
    List<Discover.Card> popular(boolean fetch) throws IOException, JSONException {
        Map<String, Discover.Card> all = new LinkedHashMap<>();
        final Map<String, Integer> views = new HashMap<>();
        java.text.SimpleDateFormat f = new java.text.SimpleDateFormat("yyyy/MM/dd", java.util.Locale.US);
        f.setTimeZone(java.util.TimeZone.getTimeZone("UTC"));
        for (int back = 0; back < 3; back++) {
            String day = f.format(new java.util.Date(System.currentTimeMillis() - back * 86400000L)), got;
            try { got = kept("wiki/read/" + day, back == 0 ? HALF_DAY : EVER, fetch, () -> films(text(wiki() + "/api/rest_v1/feed/featured/" + day, 25000))); }
            catch (IOException | JSONException e) { if (back == 2 && all.isEmpty()) throw e; continue; }
            JSONArray a = got == null ? new JSONArray() : new JSONArray(got);
            for (int i = 0; i < a.length(); i++) {
                JSONObject o = a.getJSONObject(i);
                String t = o.getString("t");
                Integer had = views.get(t);
                views.put(t, (had == null ? 0 : had) + o.getInt("v"));
                if (!all.containsKey(t)) all.put(t, card(t, o.getString("d"), o.optString("x"), o.optString("p")));
            }
        }
        List<String> l = new ArrayList<>(all.keySet());
        Collections.sort(l, (a, b) -> views.get(b) - views.get(a));
        List<Discover.Card> out = new ArrayList<>();
        for (String t : l) out.add(all.get(t));
        return out;
    }

    /** Keeps only films and shows, in few words, from a day's most read articles. */
    static String films(String feed) throws JSONException {
        JSONObject m = new JSONObject(feed).optJSONObject("mostread");
        JSONArray a = m == null ? null : m.optJSONArray("articles"), out = new JSONArray();
        for (int i = 0; a != null && i < a.length(); i++) {
            JSONObject o = a.getJSONObject(i), p = o.optJSONObject("thumbnail");
            String d = o.optString("description"), t = o.optString("normalizedtitle");
            if (NOT.matcher(d).find() || t.startsWith("List of") || !FILM.matcher(d).find() && !SHOW.matcher(d).find()) continue;
            out.put(new JSONObject().put("t", t).put("d", d).put("v", o.optInt("views")).put("x", o.optString("extract")).put("p", p == null ? "" : p.optString("source")));
        }
        return out.toString();
    }

    private static Discover.Card card(String article, String about, String extract, String picture) {
        Discover.Card c = new Discover.Card();
        c.article = article;
        c.name = article.replaceAll("\\s*\\((?:[^()]*\\b)?(film|series|miniseries|sitcom|show|TV)[^()]*\\)$", "");
        c.kind = SHOW.matcher(about).find() ? Item.SERIES : Item.MOVIE;
        Matcher y = YEAR.matcher(about);
        if (y.find()) c.year = Short.parseShort(y.group());
        else { y = YEAR.matcher(extract.substring(0, Math.min(220, extract.length()))); if (y.find()) c.year = Short.parseShort(y.group()); }
        int stop = extract.indexOf(". ");
        c.genres = kinds(about + " " + (stop > 0 ? extract.substring(0, stop) : extract));
        c.about = extract;
        c.poster = picture.startsWith("http") ? picture : null;
        return c;
    }

    /** Our kinds from words such as "supernatural horror film"; nothing about news or children by accident. */
    private static int kinds(String words) { return Titles.genres(words) & ~(Titles.NEWS | Titles.SPORTS | Titles.MOVIES | 1 << 21 | 1 << 18); }

    // ---------------------------------------------------------------- new and well known, from Wikidata

    /** Titles that came out in the last year or so, most talked about first. */
    List<Discover.Card> latest(byte kind, boolean fetch) throws IOException, JSONException {
        final boolean movie = kind == Item.MOVIE;
        String got = kept("wikidata/new/" + kind, 3 * 2 * HALF_DAY, fetch, () -> {
            java.text.SimpleDateFormat f = new java.text.SimpleDateFormat("yyyy-MM-dd", java.util.Locale.US);
            long now = System.currentTimeMillis();
            String from = f.format(new java.util.Date(now - 400 * 86400000L)), to = f.format(new java.util.Date(now)), day = movie ? "P577" : "P580";
            JSONArray a = rows(data("SELECT DISTINCT ?f ?n WHERE{?f wdt:P31 wd:" + (movie ? "Q11424" : "Q5398426") + ";wdt:" + day + " ?d;wikibase:sitelinks ?n. FILTER(?d>\"" + from + "T00:00:00Z\"^^xsd:dateTime&&?d<\"" + to + "T00:00:00Z\"^^xsd:dateTime) FILTER(?n>" + (movie ? 5 : 3) + ")}"));
            List<JSONObject> l = new ArrayList<>();
            for (int i = 0; i < a.length(); i++) l.add(a.getJSONObject(i));
            Collections.sort(l, (x, y) -> number(y, "n") - number(x, "n"));
            return described(l, day, from.substring(0, 4), 200);
        });
        return cards(got, kind);
    }

    /** Films of one kind by its Wikidata number, such as Christmas films, most known first. */
    List<Discover.Card> about(String genre) throws IOException, JSONException {
        return cards(kept("wikidata/about/" + genre, 2 * WEEK, true, () -> {
            JSONArray a = rows(data("SELECT DISTINCT ?f ?n WHERE{?f wdt:P31 wd:Q11424;wdt:P136 wd:" + genre + ";wikibase:sitelinks ?n. FILTER(?n>" + (genre.equals("Q200092") ? 45 : 14) + ")}"));
            List<JSONObject> l = new ArrayList<>();
            for (int i = 0; i < a.length(); i++) l.add(a.getJSONObject(i));
            Collections.sort(l, (x, y) -> number(y, "n") - number(x, "n"));
            return described(l, "P577", "1900", 60);
        }), Item.MOVIE);
    }

    /** Best Picture, best international film, Palme d'Or, Golden Lion, Golden Bear, and BAFTA's best film; the best known winners first. */
    List<Discover.Card> awards(boolean fetch) throws IOException, JSONException { return which("awards", "VALUES ?w{wd:Q102427 wd:Q105304 wd:Q179808 wd:Q209459 wd:Q154590 wd:Q139184} ?f wdt:P166 ?w.", 400, fetch); }
    /** Films under 90 minutes. */
    List<Discover.Card> brief(boolean fetch) throws IOException, JSONException { return which("short", "?f wdt:P2047 ?m. FILTER(?m>=45&&?m<90) ?f wikibase:sitelinks ?k. FILTER(?k>24)", 300, fetch); }
    private List<Discover.Card> which(String key, String is, int most, boolean fetch) throws IOException, JSONException {
        return cards(kept("wikidata/" + key, 2 * WEEK, fetch, () -> {
            JSONArray a = rows(data("SELECT DISTINCT ?f ?n WHERE{" + is + " ?f wdt:P31 wd:Q11424;wikibase:sitelinks ?n.}"));
            List<JSONObject> l = new ArrayList<>();
            for (int i = 0; i < a.length(); i++) l.add(a.getJSONObject(i));
            Collections.sort(l, (x, y) -> number(y, "n") - number(x, "n"));
            JSONArray out = new JSONArray();
            for (int i = 0; i < Math.min(most, l.size()); i += 200) { JSONArray some = new JSONArray(described(l.subList(i, Math.min(l.size(), Math.min(most, i + 200))), "P577", "1900", 200)); for (int k = 0; k < some.length(); k++) out.put(some.get(k)); }
            return out.toString();
        }), Item.MOVIE);
    }

    /** Name, year, kinds and article of titles that are only numbers so far. */
    private String described(List<JSONObject> l, String day, String since, int most) throws IOException, JSONException {
        StringBuilder ids = new StringBuilder();
        Map<String, Integer> order = new HashMap<>();
        for (JSONObject o : l.subList(0, Math.min(most, l.size()))) { String q = value(o, "f"); order.put(q, order.size()); ids.append(" wd:").append(q.substring(q.lastIndexOf('/') + 1)); }
        if (order.isEmpty()) return "[]";
        JSONArray a = rows(data("SELECT ?f ?l ?a (MIN(?d) AS ?y) (GROUP_CONCAT(DISTINCT ?gl;separator=\", \") AS ?g) WHERE{VALUES ?f{" + ids + "} ?f rdfs:label ?l FILTER(lang(?l)=\"en\") OPTIONAL{?f wdt:" + day + " ?d} OPTIONAL{?f wdt:P136/rdfs:label ?gl FILTER(lang(?gl)=\"en\")} OPTIONAL{?a schema:about ?f;schema:isPartOf <https://en.wikipedia.org/>}} GROUP BY ?f ?l ?a"));
        JSONObject[] sorted = new JSONObject[order.size()];
        for (int i = 0; i < a.length(); i++) {
            JSONObject o = a.getJSONObject(i);
            Integer n = order.get(value(o, "f"));
            // An old film shown again in cinemas is not new.
            if (n == null || value(o, "y").compareTo(since) < 0) continue;
            String page = value(o, "a");
            sorted[n] = new JSONObject().put("l", value(o, "l")).put("y", value(o, "y").substring(0, 4)).put("g", value(o, "g")).put("a", page.isEmpty() ? "" : java.net.URLDecoder.decode(page.substring(page.lastIndexOf("/wiki/") + 6).replace("+", "%2B"), "UTF-8").replace('_', ' '));
        }
        JSONArray out = new JSONArray();
        for (JSONObject o : sorted) if (o != null) out.put(o);
        return out.toString();
    }

    private static List<Discover.Card> cards(String got, byte kind) throws JSONException {
        List<Discover.Card> l = new ArrayList<>();
        JSONArray a = got == null ? new JSONArray() : new JSONArray(got);
        for (int i = 0; i < a.length(); i++) {
            JSONObject o = a.getJSONObject(i);
            Discover.Card c = new Discover.Card();
            c.kind = kind; c.name = o.getString("l"); c.year = (short) o.optInt("y"); c.genres = kinds(o.optString("g")); c.article = o.optString("a"); c.about = "";
            l.add(c);
        }
        return l;
    }

    /** Well-known titles of all times, a list that comes with the app. */
    synchronized List<Discover.Card> known() {
        if (known != null) return known;
        List<Discover.Card> l = new ArrayList<>();
        try (BufferedReader r = new BufferedReader(new InputStreamReader(assets.open("known.txt"), StandardCharsets.UTF_8))) {
            for (String s; (s = r.readLine()) != null; ) {
                String[] p = s.split("\t", -1);
                if (p.length < 4) continue;
                Discover.Card c = new Discover.Card();
                c.kind = p[0].equals("m") ? Item.MOVIE : Item.SERIES; c.name = p[1]; c.year = Short.parseShort(p[2]); c.genres = kinds(p[3]); c.about = "";
                l.add(c);
            }
        } catch (IOException e) { Tv.log("known", e); }
        return known = l;
    }

    /** Adds the picture and the story from Wikipedia to cards that have neither, up to 20 at a time. */
    void fill(List<Discover.Card> l) throws IOException, JSONException {
        StringBuilder names = new StringBuilder();
        Map<String, Discover.Card> by = new HashMap<>();
        for (Discover.Card c : l) if (c.article != null && !c.article.isEmpty() && c.about.isEmpty() && by.size() < 20) { by.put(c.article, c); names.append(names.length() > 0 ? "|" : "").append(c.article); }
        if (by.isEmpty()) return;
        String got = kept("wiki/fill/" + names, WEEK, true, () -> text(wiki() + "/w/api.php?action=query&format=json&formatversion=2&redirects=1&prop=pageimages%7Cextracts&piprop=thumbnail&pithumbsize=500&pilimit=20&pilicense=any&exintro=1&explaintext=1&exlimit=20&titles=" + Http.enc(names.toString()), 25000));
        JSONObject q = new JSONObject(got).optJSONObject("query");
        if (q == null) return;
        Map<String, String> back = new HashMap<>();
        JSONArray moved = q.optJSONArray("redirects");
        for (int i = 0; moved != null && i < moved.length(); i++) back.put(moved.getJSONObject(i).optString("to"), moved.getJSONObject(i).optString("from"));
        JSONArray a = q.optJSONArray("pages");
        for (int i = 0; a != null && i < a.length(); i++) {
            JSONObject o = a.getJSONObject(i), p = o.optJSONObject("thumbnail");
            String t = o.optString("title");
            Discover.Card c = by.get(t);
            if (c == null) c = by.get(back.get(t));
            if (c == null) continue;
            c.about = o.optString("extract").replace('\n', ' ');
            if (p != null) c.poster = p.optString("source");
        }
    }

    // ---------------------------------------------------------------- episodes, from TVmaze

    /** Shows with an episode today or yesterday, best known first. */
    List<Discover.Card> episodes(boolean fetch) throws IOException, JSONException {
        String got = kept("tvmaze/today", HALF_DAY, fetch, () -> {
            java.text.SimpleDateFormat f = new java.text.SimpleDateFormat("yyyy-MM-dd", java.util.Locale.US);
            String b = tv.base("tvmaze", "https://api.tvmaze.com"), day = f.format(new java.util.Date()), before = f.format(new java.util.Date(System.currentTimeMillis() - 86400000L));
            Map<Integer, JSONObject> all = new LinkedHashMap<>();
            IOException bad = null;
            for (String u : new String[]{"/schedule/web?date=" + day, "/schedule/web?date=" + before, "/schedule?country=US&date=" + before, "/schedule?country=GB&date=" + day}) try {
                JSONArray a = new JSONArray(text(b + u, 25000));
                for (int i = 0; i < a.length(); i++) {
                    JSONObject e = a.getJSONObject(i), em = e.optJSONObject("_embedded"), s = em != null ? em.optJSONObject("show") : e.optJSONObject("show");
                    if (s == null || all.containsKey(s.optInt("id")) || !s.optString("type").matches("Scripted|Animation|Documentary|Reality")) continue;
                    JSONObject im = s.optJSONObject("image"), r = s.optJSONObject("rating");
                    all.put(s.optInt("id"), new JSONObject().put("n", s.optString("name")).put("w", s.optInt("weight")).put("y", s.isNull("premiered") ? "" : s.optString("premiered")).put("g", s.optJSONArray("genres")).put("t", s.optString("type"))
                            .put("p", im == null ? "" : im.optString("original")).put("r", r == null || r.isNull("average") ? 0 : r.optDouble("average")).put("x", plain(s.optString("summary"))).put("e", e.optInt("season") + "/" + e.optInt("number")));
                }
            } catch (IOException e) { bad = e; }
            if (all.isEmpty() && bad != null) throw bad;
            List<JSONObject> l = new ArrayList<>(all.values());
            Collections.sort(l, (x, y) -> y.optInt("w") - x.optInt("w"));
            return new JSONArray(l.subList(0, Math.min(80, l.size()))).toString();
        });
        List<Discover.Card> l = new ArrayList<>();
        JSONArray a = got == null ? new JSONArray() : new JSONArray(got);
        for (int i = 0; i < a.length(); i++) {
            JSONObject o = a.getJSONObject(i);
            Discover.Card c = new Discover.Card();
            c.kind = Item.SERIES; c.name = o.optString("n"); c.about = o.optString("x"); c.rating = (float) o.optDouble("r", 0);
            c.year = o.optString("y").length() >= 4 ? Short.parseShort(o.optString("y").substring(0, 4)) : 0;
            c.poster = o.optString("p").startsWith("http") ? o.optString("p") : null;
            c.genres = kinds(String.valueOf(o.opt("g")) + " " + o.optString("t"));
            String[] e = o.optString("e").split("/");
            if (e.length == 2 && !e[1].equals("0") && e[0].length() < 4) c.note = "season " + e[0] + ", episode " + e[1];
            l.add(c);
        }
        return l;
    }

    /** When each episode of a show was first shown, and its name: "2x5" to {"2026-12-14", "Fog Signal"}. */
    Map<String, String[]> aired(String name, int year, boolean fetch) throws IOException, JSONException {
        String got = kept("tvmaze/aired/" + Titles.same(name) + "/" + year, WEEK, fetch, () -> {
            JSONObject o;
            try { o = new JSONObject(text(tv.base("tvmaze", "https://api.tvmaze.com") + "/singlesearch/shows?embed=episodes&q=" + Http.enc(name), 15000)); }
            catch (Http.Refused e) { if (e.code == 404) return "[]"; throw e; }
            String first = o.isNull("premiered") ? "" : o.optString("premiered");
            // Another show of a similar name would give wrong days.
            boolean same = Titles.same(o.optString("name")).equals(Titles.same(name)) && (year == 0 || first.length() < 4 || Math.abs(Integer.parseInt(first.substring(0, 4)) - year) < 2);
            JSONObject em = o.optJSONObject("_embedded");
            JSONArray a = em == null ? null : em.optJSONArray("episodes"), l = new JSONArray();
            for (int i = 0; same && a != null && i < a.length(); i++) {
                JSONObject e = a.getJSONObject(i);
                if (!e.isNull("number")) l.put(new JSONArray().put(e.optInt("season") + "x" + e.optInt("number")).put(e.isNull("airdate") ? "" : e.optString("airdate")).put(e.isNull("name") ? "" : e.optString("name")));
            }
            return l.toString();
        });
        Map<String, String[]> m = new HashMap<>();
        JSONArray a = got == null ? new JSONArray() : new JSONArray(got);
        for (int i = 0; i < a.length(); i++) { JSONArray e = a.getJSONArray(i); m.put(e.getString(0), new String[]{e.getString(1), e.getString(2).matches("(?i)episode \\d+|TBA") ? "" : e.getString(2)}); }
        return m;
    }

    /** A show's own pictures at TVmaze: {poster, wide}, each may be null. */
    String[] pictures(String name, int year) throws IOException, JSONException {
        String s = kept("tvmaze/pictures/" + Titles.same(name) + "/" + year, 2 * WEEK, true, () -> {
            JSONObject o;
            try { o = new JSONObject(text(tv.base("tvmaze", "https://api.tvmaze.com") + "/singlesearch/shows?embed=images&q=" + Http.enc(name), 15000)); }
            catch (Http.Refused e) { if (e.code == 404) return "|"; throw e; }
            String first = o.isNull("premiered") ? "" : o.optString("premiered"), wide = "";
            JSONObject em = o.optJSONObject("_embedded"), im = o.optJSONObject("image");
            JSONArray a = em == null ? null : em.optJSONArray("images");
            if (!Titles.same(o.optString("name")).equals(Titles.same(name)) || year > 0 && first.length() >= 4 && Math.abs(Integer.parseInt(first.substring(0, 4)) - year) > 1) return "|";
            for (int i = 0; a != null && i < a.length() && wide.isEmpty(); i++) {
                JSONObject x = a.getJSONObject(i), r = x.optJSONObject("resolutions"), big = r == null ? null : r.optJSONObject("original");
                if ("background".equals(x.optString("type")) && big != null) wide = big.optString("url");
            }
            return (im == null ? "" : im.optString("original")) + "|" + wide;
        });
        int cut = s.indexOf('|');
        return new String[]{cut > 4 ? s.substring(0, cut) : null, s.length() - cut > 5 ? s.substring(cut + 1) : null};
    }

    /** Proper posters for shows, where Wikipedia mostly has a title card. A few each second at most, as TVmaze asks. */
    void dress(List<Discover.Card> l) {
        for (Discover.Card c : l) if (c.kind == Item.SERIES && c.wide == null) try {
            long t = System.currentTimeMillis();
            String[] p = pictures(c.name, c.year);
            if (p[0] != null) c.poster = p[0];
            c.wide = p[1];
            c.sought = true;
            if (System.currentTimeMillis() - t > 30) Thread.sleep(Math.max(0, 550 - (System.currentTimeMillis() - t)));
        } catch (IOException | JSONException | RuntimeException e) { Tv.log("pictures of " + c.name, null); }
        catch (InterruptedException e) { Thread.currentThread().interrupt(); return; }
    }

    static String plain(String html) { return html == null || html.equals("null") ? "" : html.replaceAll("<[^>]{1,300}>", "").replace("&amp;", "&").replace("&quot;", "\"").replace("&#39;", "'").replace("&nbsp;", " ").trim(); }

    // ---------------------------------------------------------------- marks and critics

    /** What Wikipedia, Wikidata and TVmaze know of a title: {imdb, marks:{name:mark}, said:[paragraphs], about, article}. Never null. */
    JSONObject title(byte kind, String name, int year, String article, String imdb) throws IOException, JSONException {
        return new JSONObject(kept("open/" + kind + "/" + Titles.same(name) + "/" + year, 2 * WEEK, true, () -> {
            JSONObject out = new JSONObject(), marks = new JSONObject();
            JSONArray said = new JSONArray();
            String id = imdb == null ? "" : imdb, q = "";
            IOException bad = null;
            int good = 0;
            if (kind == Item.SERIES) try {
                JSONObject s = new JSONObject(text(tv.base("tvmaze", "https://api.tvmaze.com") + "/singlesearch/shows?q=" + Http.enc(name), 15000)), r = s.optJSONObject("rating"), ex = s.optJSONObject("externals");
                String first = s.isNull("premiered") ? "" : s.optString("premiered");
                if (Titles.same(s.optString("name")).equals(Titles.same(name)) && (year == 0 || first.length() < 4 || Math.abs(Integer.parseInt(first.substring(0, 4)) - year) < 2)) {
                    if (r != null && !r.isNull("average")) marks.put("TVmaze", "" + r.optDouble("average"));
                    if (id.isEmpty() && ex != null && !ex.isNull("imdb")) id = ex.optString("imdb");
                    out.put("about", plain(s.optString("summary")));
                }
                good++;
            } catch (Http.Refused e) { if (e.code != 404) bad = e; else good++; } catch (IOException e) { bad = e; }
            try {
                String[] page = page(kind, name, year, article);
                if (page != null) {
                    q = page[1];
                    out.put("article", page[0]);
                    JSONArray p = new JSONObject(text(wiki() + "/w/api.php?action=query&format=json&formatversion=2&redirects=1&prop=extracts&explaintext=1&titles=" + Http.enc(page[0]), 25000)).getJSONObject("query").getJSONArray("pages");
                    String x = p.getJSONObject(0).optString("extract");
                    int cut = x.indexOf("\n==");
                    out.put("about", (cut > 0 ? x.substring(0, cut) : x.substring(0, Math.min(700, x.length()))).trim());
                    String c = critics(x);
                    for (Map.Entry<String, String> m : marks(c).entrySet()) marks.put(m.getKey(), m.getValue());
                    for (String s : c.split("\n+")) if (s.length() > 60 && said.length() < 6) said.put(s.trim());
                }
                good++;
            } catch (IOException e) { bad = e; }
            if (!q.isEmpty() || id.matches("tt\\d{5,10}")) try {
                JSONObject d = new JSONObject(data("SELECT ?v ?b ?d ?i WHERE{" + (q.isEmpty() ? "?f wdt:P345 \"" + id + "\"." : "BIND(wd:" + q + " AS ?f)") + "OPTIONAL{?f wdt:P345 ?i} OPTIONAL{?f p:P444 ?r.?r ps:P444 ?v;pq:P447 ?b.FILTER(?b IN(wd:Q105584,wd:Q37312,wd:Q150248))OPTIONAL{?r pq:P585 ?d}}}"));
                for (Map.Entry<String, String> m : wikidata(d).entrySet()) marks.put(m.getKey(), m.getValue());
                JSONArray a = d.getJSONObject("results").getJSONArray("bindings");
                if (id.isEmpty() && a.length() > 0) id = value(a.getJSONObject(0), "i");
                good++;
            } catch (IOException e) { bad = e; }
            if (good == 0 && bad != null) throw bad;                // nothing answered: try again next time
            return out.put("imdb", id).put("marks", marks).put("said", said).toString();
        }));
    }

    /** {article, Wikidata number} of a film or show, or null when none clearly fits. */
    private String[] page(byte kind, String name, int year, String article) throws IOException, JSONException {
        String base = wiki() + "/w/api.php?action=query&format=json&formatversion=2&prop=description%7Cpageprops&ppprop=wikibase_item&redirects=1";
        String got = article != null && !article.isEmpty() ? text(base + "&titles=" + Http.enc(article), 20000)
                : text(base + "&generator=search&gsrlimit=8&gsrsearch=" + Http.enc(name + (year > 0 ? " " + year : "") + (kind == Item.MOVIE ? " film" : " television series")), 20000);
        JSONObject q = new JSONObject(got).optJSONObject("query");
        JSONArray a = q == null ? null : q.optJSONArray("pages");
        String[] best = null;
        int top = 0;
        for (int i = 0; a != null && i < a.length(); i++) {
            JSONObject o = a.getJSONObject(i), pp = o.optJSONObject("pageprops");
            String t = o.optString("title"), d = o.optString("description"), item = pp == null ? "" : pp.optString("wikibase_item");
            if (!item.matches("Q\\d+")) continue;
            if (article != null && !article.isEmpty()) return new String[]{t, item};
            String mine = Titles.same(card(t, d, "", "").name), want = Titles.same(name);
            if (!mine.equals(want) || NOT.matcher(d).find() && !d.contains("ilm by")) continue;
            boolean show = SHOW.matcher(d).find() || t.matches(".*\\((?:.* )?(TV series|miniseries|series)\\)"), film = FILM.matcher(d).find() || t.matches(".*\\((?:.* )?film\\)");
            if (kind == Item.MOVIE ? !film || show : !show) continue;
            Matcher y = YEAR.matcher(d + " " + t);
            int s = 2;
            if (year > 0 && y.find()) { int off = Math.abs(Integer.parseInt(y.group()) - year); if (off > 1 && kind == Item.MOVIE) continue; s = off == 0 ? 4 : 3; }
            if (s > top) { top = s; best = new String[]{t, item}; }
        }
        return best;
    }

    private static final Pattern HEAD = Pattern.compile("(?m)^(=+)\\s*(.+?)\\s*=+\\s*$");

    /** The part of an article about what critics thought. */
    static String critics(String article) {
        String best = "";
        int rank = 0;
        Matcher m = HEAD.matcher(article);
        List<int[]> at = new ArrayList<>();
        List<String> names = new ArrayList<>();
        while (m.find()) { at.add(new int[]{m.group(1).length(), m.start(), m.end()}); names.add(m.group(2).toLowerCase(java.util.Locale.ROOT)); }
        for (int i = 0; i < at.size(); i++) {
            String n = names.get(i);
            int r = n.matches("critical (response|reception|reviews?|reaction|analysis)|critics.*") ? 3 : n.matches("reviews?|contemporary.*reviews?|response") ? 2 : n.matches(".*\\breception\\b.*") ? 1 : 0;
            if (r <= rank) continue;
            int end = article.length();
            for (int k = i + 1; k < at.size(); k++) if (at.get(k)[0] <= at.get(i)[0]) { end = at.get(k)[1]; break; }
            String s = HEAD.matcher(article.substring(at.get(i)[2], end)).replaceAll("").trim();
            if (s.length() < 80) continue;
            rank = r;
            best = s;
        }
        return best;
    }

    private static final Pattern TOMATO = Pattern.compile("(\\d{1,3})\\s?%"), META = Pattern.compile("(\\d{1,3})\\s*(?:out of|/)\\s*100"), GRADE = Pattern.compile("[\"\u201c]?\\b([A-F][+\\-\u2212\u2013]?)(?=[\"\u201d\\s,.])");

    /** Marks written out in such a text: "On Rotten Tomatoes, 93% of 509 reviews are positive". */
    static Map<String, String> marks(String text) {
        Map<String, String> l = new LinkedHashMap<>();
        for (String s : text.split("(?<=[a-z0-9%\"\u201d)]\\.)\\s+|\\n+")) {
            Matcher m;
            int at = s.indexOf("Rotten Tomatoes");
            if (at >= 0 && !l.containsKey("Rotten Tomatoes")) {
                m = TOMATO.matcher(s);
                String after = null, before = null;
                while (m.find()) if (Integer.parseInt(m.group(1)) <= 100) { if (m.start() > at && after == null) after = m.group(1); if (m.start() < at) before = m.group(1); }
                if (after != null || before != null) l.put("Rotten Tomatoes", (after != null ? after : before) + "%");
            }
            if (s.contains("Metacritic") && !l.containsKey("Metacritic")) { m = META.matcher(s); if (m.find() && Integer.parseInt(m.group(1)) <= 100) l.put("Metacritic", m.group(1)); }
            at = s.indexOf("CinemaScore");
            if (at >= 0 && !l.containsKey("CinemaScore")) { m = GRADE.matcher(s); if (m.find(at) && s.contains("grade")) l.put("CinemaScore", m.group(1).replace('\u2212', '-').replace('\u2013', '-')); }
        }
        return l;
    }

    static Map<String, String> wikidata(JSONObject o) throws JSONException {
        JSONArray a = o.getJSONObject("results").getJSONArray("bindings");
        Map<String, String> marks = new HashMap<>(), days = new HashMap<>();
        for (int i = 0; i < a.length(); i++) {
            JSONObject x = a.getJSONObject(i);
            String v = value(x, "v").trim(), b = value(x, "b"), d = value(x, "d");
            // Rotten Tomatoes has two: the share of good reviews, which everyone means, and an average out of ten.
            String name = b.endsWith("/Q105584") && v.matches("\\d{1,3}\\s?%") ? "Rotten Tomatoes" : b.endsWith("/Q37312") && v.matches("\\d{1,2}([.,]\\d)?/10") ? "IMDb" : b.endsWith("/Q150248") && v.matches("\\d{1,3}/100") ? "Metacritic" : null;
            if (name == null || days.containsKey(name) && days.get(name).compareTo(d) >= 0) continue;
            days.put(name, d);
            marks.put(name, name.equals("IMDb") ? v.replace(',', '.').replace("/10", "") : v.replace("/100", "").replace(" ", ""));
        }
        return marks;
    }

    private static JSONArray rows(String s) throws JSONException { return new JSONObject(s).getJSONObject("results").getJSONArray("bindings"); }
    static String value(JSONObject o, String k) { JSONObject v = o.optJSONObject(k); return v == null ? "" : v.optString("value"); }
    private static int number(JSONObject o, String k) { try { return Integer.parseInt(value(o, k)); } catch (NumberFormatException e) { return 0; } }
}
