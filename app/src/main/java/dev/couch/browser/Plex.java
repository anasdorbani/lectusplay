package dev.couch.browser;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

import okhttp3.HttpUrl;
import okhttp3.MediaType;
import okhttp3.Protocol;
import okhttp3.Request;
import okhttp3.RequestBody;
import okhttp3.Response;
import okhttp3.ResponseBody;

/**
 * Plex. The rest of the app speaks to every media server as to Jellyfin; what it asks a Plex Media Server is put into the words of Plex right before it leaves, and the answer
 * comes back in those of Jellyfin. So pages, lists, marks and the player know nothing of it. By the description at developer.plex.tv, as apps/core/src/jellyfin/plex.rs.
 */
final class Plex {
    /** Where somebody signs in. Tests have one of their own. */
    static volatile String at = "https://plex.tv";
    private static final String LIBRARY = "com.plexapp.plugins.library";
    /** The key of each server, by its address. */
    private static volatile Map<String, String> stored = new HashMap<>();
    private static final Map<String, String> fresh = new ConcurrentHashMap<>();
    /** Of a file by its number: where it lies. And of an item: how long it is, in ms. Of the small pictures: where they are and how far apart. */
    private static final Map<String, String> files = new ConcurrentHashMap<>(), pictures = new ConcurrentHashMap<>();
    private static final Map<String, Long> lengths = new ConcurrentHashMap<>();
    /** What the app asks of Jellyfin. Everything else, such as a stream the server makes, goes to Plex as it is. */
    private static final Pattern ASKS = Pattern.compile("/(UserViews|Items|Users|Shows|MediaSegments|UserPlayedItems|UserItems|Sessions|Videos|LiveTv|LiveStreams|Branding)(/.*|$)");

    private static final Pattern FILE = Pattern.compile("/Videos/([^/]+)/stream.*");

    static void set(Map<String, String> servers) { stored = servers; }
    static void forget() { stored = new HashMap<>(); fresh.clear(); files.clear(); pictures.clear(); lengths.clear(); at = "https://plex.tv"; }

    /** What it wants to see with every request. */
    static String[] hello(String key) {
        String[] h = {"Accept", "application/json", "X-Plex-Product", "LectusPlay", "X-Plex-Version", Keys.version, "X-Plex-Client-Identifier", Keys.device, "X-Plex-Device-Name", Keys.name(), "X-Plex-Platform", "Android"};
        if (key.isEmpty()) return h;
        String[] k = java.util.Arrays.copyOf(h, h.length + 2);
        k[h.length] = "X-Plex-Token"; k[h.length + 1] = key;
        return k;
    }

    // ---------------------------------------------------------------- plex.tv

    private static JSONObject tv(String method, String path, String key) throws Sync.Problem {
        String t = raw(method, path, key);
        try { return t.trim().isEmpty() ? new JSONObject() : new JSONObject(t); } catch (JSONException e) { throw none(); }
    }
    private static Sync.Problem none() { return new Sync.Problem("server", "No answer from plex.tv. Is the TV connected to the internet?", "No answer"); }
    private static String raw(String method, String path, String key) throws Sync.Problem {
        Request.Builder q = new Request.Builder().url(at + "/api/v2" + path).header("User-Agent", Http.agent);
        head(q, key);
        q.method(method, method.equals("GET") ? null : RequestBody.create(new byte[0], null));
        try (Response r = Http.call(q.build(), 20000).execute()) {
            String b = new String(Http.all(r.body().byteStream(), 8 << 20), StandardCharsets.UTF_8);
            switch (r.code()) {
                case 401: throw new Sync.Problem("login", "Plex has signed this TV out. Sign in again.", "Sign in again");
                case 403: throw new Sync.Problem("login", "That PIN is not right.", "Wrong PIN");
                case 404: throw new Sync.Problem("server", "The code is too old. Ask for a new one.", "Too old");
                case 429: throw new Sync.Problem("server", "Plex asks for a break. Try again in a few minutes.", "Error 429");
                default: if (r.code() >= 300) throw new Sync.Problem("server", "plex.tv answered with error " + r.code() + ". Try again later.", "Error " + r.code());
            }
            return b;
        } catch (IOException e) { throw none(); }
    }

    /** Four letters for plex.tv/link. */
    static Jellyfin.Code code() throws Sync.Problem {
        JSONObject o = tv("POST", "/pins", "");
        Jellyfin.Code c = new Jellyfin.Code();
        c.code = Play.text(o, "code"); c.secret = Play.text(o, "id");
        if (c.code.isEmpty() || c.secret.isEmpty()) throw new Sync.Problem("server", "plex.tv gave no code. Try again later.");
        return c;
    }

    static final class Person { String uuid = "", name = "", id = "", key = ""; boolean pin; }

    /** Who typed the code, or null as long as nobody did. */
    static Person agreed(Jellyfin.Code c) throws Sync.Problem {
        String key = Play.text(tv("GET", "/pins/" + Http.enc(c.secret) + "?code=" + Http.enc(c.code), ""), "authToken");
        if (key.isEmpty()) return null;
        JSONObject u = tv("GET", "/user", key);
        Person p = new Person();
        p.key = key; p.id = Play.text(u, "id"); p.name = name(u);
        return p;
    }
    private static String name(JSONObject u) { for (String k : new String[]{"friendlyName", "title", "username"}) if (!Play.text(u, k).isEmpty()) return Play.text(u, k); return ""; }

    /** The people of their Plex Home; nobody when they are alone. */
    static List<Person> people(Person by) {
        List<Person> l = new ArrayList<>();
        try {
            for (JSONObject u : Deep.list(tv("GET", "/home/users", by.key).opt("users"))) {
                Person p = new Person();
                p.uuid = Play.text(u, "uuid"); p.name = name(u); p.pin = yes(u, "protected");
                if (!p.uuid.isEmpty() && !p.name.isEmpty()) l.add(p);
            }
        } catch (Sync.Problem e) { Tv.log("no plex home", e); }
        return l.size() > 1 ? l : new ArrayList<>();
    }

    static Person be(Person by, Person who, String pin) throws Sync.Problem {
        JSONObject o;
        try { o = tv("POST", "/home/users/" + Http.enc(who.uuid) + "/switch" + (who.pin ? "?pin=" + Http.enc(pin) : ""), by.key); }
        catch (Sync.Problem e) { throw who.pin && e.kind.equals("login") ? new Sync.Problem("login", "That PIN is not right.", "Wrong PIN") : e; }      // it says that nobody is signed in
        Person p = new Person();
        p.key = Play.text(o, "authToken"); p.id = Play.text(o, "id"); p.name = who.name; p.uuid = who.uuid;
        if (p.key.isEmpty()) throw new Sync.Problem("server", "Plex did not let this person in. Try again later.");
        return p;
    }

    static final class Server { String id = "", name = "", key = ""; final List<String> ways = new ArrayList<>(); /** How many of them answer now; those come first. */ int there; }

    /** Every server this person may use, those that answer from here before the others. */
    static List<Server> servers(String key) throws Sync.Problem {
        List<Server> l = new ArrayList<>();
        try {
            for (JSONObject s : Deep.list(new JSONArray(raw("GET", "/resources?includeHttps=1&includeRelay=1", key)))) {
                Server x = new Server();
                x.id = Play.text(s, "clientIdentifier"); x.name = Play.text(s, "name"); x.key = Play.text(s, "accessToken");
                if (!("," + Play.text(s, "provides") + ",").contains(",server,") || x.id.isEmpty() || x.key.isEmpty()) continue;
                List<JSONObject> c = Deep.list(s.opt("connections"));
                java.util.Collections.sort(c, (a, b) -> far(a) - far(b));
                reach(x, c);
                l.add(x);
            }
        } catch (JSONException e) { throw none(); }
        java.util.Collections.sort(l, (a, b) -> (a.there > 0 ? 0 : 1) - (b.there > 0 ? 0 : 1));
        return l;
    }
    /** 0 at home, 1 from outside, 2 over the servers of Plex. */
    private static int far(JSONObject c) { return yes(c, "relay") ? 2 : yes(c, "local") ? 0 : 1; }

    private static void reach(Server s, List<JSONObject> l) {
        String[] good = new String[l.size()];
        Thread[] all = new Thread[l.size()];
        for (int i = 0; i < all.length; i++) {
            final int n = i;
            final JSONObject c = l.get(i);
            (all[i] = new Thread(() -> {
                String uri = Play.text(c, "uri").replaceAll("/+$", "");
                if (is(uri, s.id)) good[n] = uri;
                // Some routers do not let the name of a plex.direct address through; at home the same place answers without a certificate.
                else if (yes(c, "local") && !Play.text(c, "address").contains(":")) { String plain = "http://" + Play.text(c, "address") + ":" + Play.text(c, "port"); if (is(plain, s.id)) good[n] = plain; }
            }, "plex")).start();
        }
        for (Thread t : all) try { t.join(); } catch (InterruptedException e) { Thread.currentThread().interrupt(); return; }
        for (String g : good) if (g != null && !s.ways.contains(g)) s.ways.add(g);
        s.there = s.ways.size();
        for (JSONObject c : l) { String u = Play.text(c, "uri").replaceAll("/+$", ""); if (!u.isEmpty() && !s.ways.contains(u)) s.ways.add(u); }
    }
    private static boolean is(String address, String id) {
        try (Response r = Http.connect(new Ways.Probe(), address + "/identity", 6000, "Accept", "application/json")) {
            return r.code() < 300 && id.equals(Play.text(box(new JSONObject(new String(Http.all(r.body().byteStream(), 1 << 16), StandardCharsets.UTF_8))), "machineIdentifier"));
        } catch (IOException | JSONException | RuntimeException e) { return false; }
    }

    /** Puts a server and somebody on it into a service. The key for plex.tv itself is not kept. */
    static void enter(TvDb.Service s, Server at, Person who) {
        s.kind = "jellyfin"; s.server = at.ways.get(0); s.more = android.text.TextUtils.join("\n", at.ways.subList(1, at.ways.size()));
        s.ids = at.id + "\n" + who.id + "\nplex"; s.user = who.name; s.pass = at.key; s.status = "Active"; s.zone = "";
        if (s.name.trim().isEmpty()) s.name = at.name.isEmpty() ? "Plex" : at.name;
        knows(s);
    }
    private static void knows(TvDb.Service s) { fresh.put(Ways.base(s.server), s.pass); }

    /** It has another address since yesterday, as many have from outside: plex.tv knows the new one. True when it was found. */
    static boolean moved(TvDb.Service s) {
        try {
            for (Server x : servers(s.pass)) if (x.id.equals(s.ids.split("\n")[0]) && x.there > 0) { s.server = x.ways.get(0); s.more = android.text.TextUtils.join("\n", x.ways.subList(1, x.ways.size())); knows(s); return true; }
        } catch (Sync.Problem e) { Tv.log("where it is now", e); }
        return false;
    }

    static void check(TvDb.Service s) throws IOException, Sync.Problem {
        knows(s);
        try { Jellyfin.json(s, "/Users/Me"); } catch (IOException e) {
            if (e instanceof Http.Refused && (((Http.Refused) e).code == 401 || ((Http.Refused) e).code == 403) || !moved(s)) throw e;
            Jellyfin.json(s, "/Users/Me");
        }
    }

    // ---------------------------------------------------------------- in between

    /** The address of the server a question is for, or null when it is for no Plex server or already in its words. */
    private static String server(String url) {
        if (stored.isEmpty() && fresh.isEmpty()) return null;
        for (Map<String, String> m : java.util.Arrays.asList(stored, fresh)) for (String b : m.keySet()) if (url.startsWith(b) && url.length() > b.length() && url.charAt(b.length()) == '/') return b;
        return null;
    }
    private static String key(String server) { String k = stored.get(server); return k != null ? k : fresh.get(server); }
    static boolean asks(String url) { String b = server(url); return b != null && ASKS.matcher(path(url.substring(b.length()))).matches(); }
    private static String path(String rest) { int i = rest.indexOf('?'); return i < 0 ? rest : rest.substring(0, i); }

    private interface Way { Response go(Request r) throws IOException; }

    static Response answer(okhttp3.Interceptor.Chain c) throws IOException {
        Request r = c.request();
        String url = r.url().toString(), base = server(url);
        try {
            String to = place(base, r.url(), url.substring(base.length()));
            Matcher film = to == null ? FILE.matcher(path(url.substring(base.length()))) : null;
            if (film != null && film.matches()) {                    // nobody has asked about it since the start
                Plex x = new Plex(base, key(base), c::proceed);
                JSONArray l = x.sources(x.one(film.group(1), ""));
                if (l.length() > 0 && files.get(base + "\n" + l.getJSONObject(0).optString("Id")) != null) files.put(base + "\n" + film.group(1), files.get(base + "\n" + l.getJSONObject(0).optString("Id")));
                to = some(place(base, r.url(), url.substring(base.length())), "");
            }
            if (to != null) {
                if (to.isEmpty()) return said(r, 404, "");
                Request.Builder q = r.newBuilder().url(to).removeHeader("Authorization").removeHeader("X-Emby-Token");
                if (to.startsWith(base)) q.header("X-Plex-Token", key(base));
                return c.proceed(q.build());
            }
            return said(r, 200, new Plex(base, key(base), c::proceed).on(r));
        } catch (Http.Refused e) { return said(r, e.code, "");
        } catch (JSONException e) { throw new IOException("not an answer", e);
        } catch (IllegalArgumentException e) { throw new IOException("not a usable address", e); }
    }
    private static Response said(Request r, int code, String text) { return new Response.Builder().request(r).protocol(Protocol.HTTP_1_1).code(code).message("").body(ResponseBody.create(text, MediaType.parse("application/json"))).build(); }

    /** Where a picture, a file or words lie, "" when that is not known, and null for a question. */
    private static String place(String base, HttpUrl u, String rest) {
        List<String> p = u.pathSegments().subList(HttpUrl.get(base + "/").pathSegments().size() - 1, u.pathSegments().size());
        if (p.get(0).equals("Items") && p.size() > 3 && p.get(2).equals("Images")) {
            String of = open(u.queryParameter("tag"));
            if (of.startsWith("http")) return of;
            int wide = Jellyfin.number(u.queryParameter("maxWidth"));
            if (wide <= 0) wide = 480;
            boolean tall = p.get(3).equals("Primary");
            return of.isEmpty() ? "" : base + "/photo/:/transcode?width=" + wide + "&height=" + (tall ? wide * 3 / 2 : wide * 9 / 16) + "&minSize=1&upscale=0&url=" + Http.enc(of);
        }
        if (!p.get(0).equals("Videos") || p.size() < 3) return null;
        if (p.get(2).startsWith("stream")) { String f = files.get(base + "\n" + some(u.queryParameter("mediaSourceId"), p.get(1))); return f == null ? null : base + f; }
        if (p.get(2).equals("Trickplay")) {
            String f = pictures.get(base + "\n" + u.queryParameter("mediaSourceId"));
            return f == null ? "" : base + "/library/parts/" + f.split("/")[0] + "/indexes/sd/" + Long.parseLong(p.get(4).replaceAll("\\D", "")) * Long.parseLong(f.split("/")[1]);
        }
        return p.size() > 4 && p.get(3).equals("Subtitles") ? base + "/library/streams/" + p.get(4) : null;
    }
    private static String some(String s, String or) { return s == null || s.isEmpty() ? or : s; }

    /** For a player that is no part of this app: the real address, with the key. */
    static String given(String url, TvDb.Service s) {
        String b = server(url), to = b == null ? null : asks(url) ? place(b, HttpUrl.get(url), url.substring(b.length())) : url;
        return to == null || to.isEmpty() ? url : to + (to.indexOf('?') < 0 ? '?' : '&') + "X-Plex-Token=" + Http.enc(s.pass);
    }

    /** The place of a picture as one word that fits into any address, and back. */
    private static String word(String place) { return android.util.Base64.encodeToString(place.getBytes(StandardCharsets.UTF_8), android.util.Base64.URL_SAFE | android.util.Base64.NO_WRAP | android.util.Base64.NO_PADDING); }
    private static String open(String word) { try { return word == null ? "" : new String(android.util.Base64.decode(word, android.util.Base64.URL_SAFE), StandardCharsets.UTF_8); } catch (IllegalArgumentException e) { return ""; } }

    // ---------------------------------------------------------------- one question

    private final String base, key;
    private final Way way;
    private Plex(String base, String key, Way way) { this.base = base; this.key = key; this.way = way; }

    private static void head(Request.Builder q, String key) { String[] h = hello(key); for (int i = 0; i < h.length; i += 2) q.header(h[i], h[i + 1]); }

    private String text(String method, String path) throws IOException {
        Request.Builder q = new Request.Builder().url(base + path).header("User-Agent", Http.agent).method(method, method.equals("GET") ? null : RequestBody.create(new byte[0], null));
        head(q, key);
        try (Response r = way.go(q.build())) {
            if (r.code() >= 300) throw new Http.Refused(r.code(), "");
            return new String(Http.all(r.body().byteStream(), 64 << 20), StandardCharsets.UTF_8);
        }
    }
    private JSONObject get(String path) throws IOException { try { return box(new JSONObject(text("GET", path))); } catch (JSONException e) { throw new IOException("not an answer"); } }
    /** What is only said and has no answer worth reading. */
    private void say(String path) throws IOException { text("GET", path); }

    private static JSONObject box(JSONObject o) { JSONObject b = o.optJSONObject("MediaContainer"); return b == null ? o : b; }
    private static List<JSONObject> things(JSONObject o) { List<JSONObject> l = Deep.list(o.opt("Metadata")); return l.isEmpty() ? Deep.list(o.opt("Directory")) : l; }
    private static boolean yes(JSONObject o, String k) { String v = Play.text(o, k); return v.equals("true") || v.equals("1"); }

    private String on(Request r) throws IOException, JSONException {
        HttpUrl u = r.url();
        List<String> p = u.pathSegments().subList(HttpUrl.get(base + "/").pathSegments().size() - 1, u.pathSegments().size());
        String what = p.get(0), id = p.size() > 1 ? p.get(1) : "", more = p.size() > 2 ? p.get(2) : "", method = r.method();
        JSONObject sent = new JSONObject();
        if (r.body() != null && r.body().contentLength() > 0) { okio.Buffer b = new okio.Buffer(); r.body().writeTo(b); sent = new JSONObject(b.readUtf8()); }
        switch (what) {
            case "Users": {
                if (!id.equals("Me")) throw new Http.Refused(404, "");
                get("/");
                return "{}";
            }
            case "UserViews": {
                JSONArray l = new JSONArray();
                for (String kind : new String[]{"movie", "show"}) for (String[] s : sections(kind)) l.put(new JSONObject().put("Id", s[0]).put("Name", s[1]).put("CollectionType", kind.equals("show") ? "tvshows" : "movies"));
                return list(l, l.length());
            }
            case "Items":
                if (id.isEmpty()) return many(u);
                if (more.equals("PlaybackInfo")) return play(id, sent);
                if (more.equals("SpecialFeatures")) return extras(one(id, "?includeExtras=1")).toString();
                if (more.equals("LocalTrailers")) return "[]";
                if (!more.isEmpty()) throw new Http.Refused(404, "");
                return (id.startsWith("p") ? person(id) : whole(one(id, "?includeChapters=1&includeExtras=1&includeGuids=1&includeMarkers=1"))).toString();
            case "Shows": return pages("/library/metadata/" + Http.enc(id) + "/allLeaves", u);
            case "MediaSegments": {
                JSONArray l = new JSONArray();
                for (JSONObject m : Deep.list(one(id, "?includeMarkers=1").opt("Marker"))) {
                    String k = Play.text(m, "type");
                    if (!k.equals("intro") && !k.equals("credits") || m.optLong("endTimeOffset") <= m.optLong("startTimeOffset")) continue;
                    l.put(new JSONObject().put("Type", k.equals("intro") ? "Intro" : "Outro").put("StartTicks", m.optLong("startTimeOffset") * 10000).put("EndTicks", m.optLong("endTimeOffset") * 10000));
                }
                return list(l, l.length());
            }
            case "UserPlayedItems": say("/:/" + (method.equals("DELETE") ? "unscrobble" : "scrobble") + "?key=" + Http.enc(film(id)) + "&identifier=" + LIBRARY); return "";
            case "UserItems": at(film(id), "stopped", sent.optLong("PlaybackPositionTicks") / 10000, length(film(id)), ""); return "";
            case "Sessions": {
                if (!id.equals("Playing")) return "";                // signing out: the key stays Plex's own matter
                String of = film(sent.optString("ItemId"));
                at(of, more.equals("Stopped") ? "stopped" : sent.optBoolean("IsPaused") ? "paused" : "playing", sent.optLong("PositionTicks") / 10000, length(of), sent.optString("PlaySessionId"));
                return "";
            }
            case "Videos":
                if (id.equals("ActiveEncodings")) { say("/video/:/transcode/universal/stop?session=" + Http.enc(some(u.queryParameter("playSessionId"), ""))); return ""; }
                throw new Http.Refused(404, "");
            case "LiveTv": return list(new JSONArray(), 0);
            default: return "";
        }
    }

    private static String list(JSONArray l, int all) throws JSONException { return new JSONObject().put("Items", l).put("TotalRecordCount", all).toString(); }
    private static String film(String id) { return Jellyfin.film(id); }

    private void at(String id, String state, long ms, long length, String session) throws IOException {
        say("/:/timeline?ratingKey=" + Http.enc(id) + "&key=" + Http.enc("/library/metadata/" + id) + "&identifier=" + LIBRARY + "&state=" + state + "&time=" + Math.max(0, ms) + "&duration=" + length + (session.isEmpty() ? "" : "&X-Plex-Session-Identifier=" + Http.enc(session)));
    }
    private long length(String id) throws IOException {
        Long had = lengths.get(base + "\n" + id);
        if (had != null) return had;
        return keep(one(id, "")).optLong("duration");
    }
    private JSONObject keep(JSONObject o) {
        if (lengths.size() > 3000) lengths.clear();
        lengths.put(base + "\n" + Play.text(o, "ratingKey"), o.optLong("duration"));
        return o;
    }

    private JSONObject one(String id, String more) throws IOException {
        List<JSONObject> l = things(get("/library/metadata/" + Http.enc(film(id)) + more));
        if (l.isEmpty()) throw new Http.Refused(404, "");
        return l.get(0);
    }

    private List<String[]> sections(String kind) throws IOException {
        List<String[]> l = new ArrayList<>();
        for (JSONObject s : Deep.list(get("/library/sections").opt("Directory"))) if (Play.text(s, "type").equals(kind) && !Play.text(s, "key").isEmpty()) l.add(new String[]{Play.text(s, "key"), Play.text(s, "title")});
        return l;
    }

    /** One piece of a long list, as it was asked for. */
    private String pages(String path, HttpUrl u) throws IOException, JSONException {
        int from = Jellyfin.number(u.queryParameter("StartIndex")), most = Jellyfin.number(u.queryParameter("Limit"));
        JSONObject o = get(path + (path.indexOf('?') < 0 ? '?' : '&') + "X-Plex-Container-Start=" + from + "&X-Plex-Container-Size=" + (most > 0 ? most : 500));
        JSONArray l = new JSONArray();
        for (JSONObject x : things(o)) l.put(brief(x));
        return list(l, o.has("totalSize") ? o.optInt("totalSize") : from + l.length());
    }

    private String many(HttpUrl u) throws IOException, JSONException {
        String kinds = some(u.queryParameter("IncludeItemTypes"), ""), parent = some(u.queryParameter("ParentId"), ""), ids = some(u.queryParameter("Ids"), ""), filters = some(u.queryParameter("Filters"), ""), who = some(u.queryParameter("PersonIds"), "");
        int most = Jellyfin.number(u.queryParameter("Limit"));
        JSONArray l = new JSONArray();
        if (!ids.isEmpty()) {
            Map<String, JSONObject> came = new HashMap<>();
            for (JSONObject o : things(get("/library/metadata/" + ids))) came.put(Play.text(o, "ratingKey"), o);
            for (String id : ids.split(",")) { JSONObject o = came.get(id); if (o == null) try { o = one(id, ""); } catch (Http.Refused e) { if (e.code != 404) throw e; } if (o != null) l.put(brief(o).put("MediaSources", sources(o))); }
        } else if (!filters.isEmpty()) {
            boolean going = filters.equals("IsResumable");
            // The last ones first, and then come those that nobody ever opened.
            for (int k = 0; k < 2; k++) for (String[] s : sections(k == 0 ? "movie" : "show")) walk("/library/sections/" + s[0] + "/all?type=" + (k == 0 ? 1 : 4) + "&sort=lastViewedAt:desc", most, o -> {
                long at = o.optLong("viewOffset");
                boolean done = at == 0 && o.optInt("viewCount") > 0;
                if (going ? at > 0 : done) l.put(brief(o));
                return at > 0 || done || o.optLong("lastViewedAt") > 0;
            });
        } else if (!who.isEmpty()) {
            String[] w = who.substring(1).split("-");
            String did = w[1].equals("Role") ? "actor" : w[1].toLowerCase(Locale.ROOT);
            for (int k = 0; k < 2; k++) for (String[] s : sections(k == 0 ? "movie" : "show")) walk("/library/sections/" + s[0] + "/all?type=" + (k == 0 ? 1 : 2) + "&" + did + "=" + Http.enc(w[0]) + "&sort=year:desc", most, o -> { l.put(brief(o).put("People", people(o))); return true; });
        } else if (kinds.equals("BoxSet")) {
            for (String kind : new String[]{"movie", "show"}) for (String[] s : sections(kind)) walk("/library/sections/" + s[0] + "/collections", most, o -> { l.put(new JSONObject().put("Id", "c" + Play.text(o, "ratingKey")).put("Name", Play.text(o, "title")).put("Overview", Play.text(o, "summary")).put("Type", "BoxSet")); return true; });
        } else if (parent.startsWith("c")) return pages("/library/collections/" + Http.enc(parent.substring(1)) + "/children", u);
        else if (!parent.isEmpty()) return pages("/library/sections/" + Http.enc(parent) + "/all?type=" + (kinds.contains("Series") ? 2 : 1) + "&sort=titleSort", u);
        return list(l, l.length());
    }

    private interface Each { boolean on(JSONObject o) throws IOException, JSONException; }
    /** Everything a question finds, until there is enough of it. */
    private void walk(String path, int most, Each on) throws IOException, JSONException {
        for (int from = 0, n = 0; ; ) {
            JSONObject o = get(path + (path.indexOf('?') < 0 ? '?' : '&') + "X-Plex-Container-Start=" + from + "&X-Plex-Container-Size=200");
            List<JSONObject> l = things(o);
            for (JSONObject x : l) if (most > 0 && n++ >= most || !on.on(x)) return;
            from += l.size();
            if (l.isEmpty() || from >= o.optInt("totalSize", l.size() < 200 ? 0 : Integer.MAX_VALUE)) return;
        }
    }

    // ---------------------------------------------------------------- a title in the words of Jellyfin

    private static final String DAY = "yyyy-MM-dd'T'HH:mm:ss'.0000000Z'";
    private static String iso(long seconds) {
        if (seconds <= 0) return null;
        java.text.SimpleDateFormat f = new java.text.SimpleDateFormat(DAY, Locale.US);
        f.setTimeZone(java.util.TimeZone.getTimeZone("UTC"));
        return f.format(new java.util.Date(seconds * 1000));
    }
    private static JSONArray tags(JSONObject o, String k) { JSONArray l = new JSONArray(); for (JSONObject t : Deep.list(o.opt(k))) if (!Play.text(t, "tag").trim().isEmpty()) l.put(Play.text(t, "tag").trim()); return l; }
    /** What viewers give, else what critics do. */
    private static double rating(JSONObject o) { double v = o.optDouble("audienceRating", 0); return v > 0 ? v : o.optDouble("rating", 0); }
    private static int wide(JSONObject m) {
        switch (Play.text(m, "videoResolution").toLowerCase(Locale.ROOT)) { case "8k": case "4k": return 3840; case "1080": return 1920; case "720": return 1280; case "": return m.optInt("width"); default: return 720; }
    }

    private JSONObject brief(JSONObject o) throws JSONException {
        keep(o);
        String type = Play.text(o, "type");
        List<JSONObject> media = Deep.list(o.opt("Media"));
        JSONObject j = new JSONObject().put("Id", Play.text(o, "ratingKey")).put("Name", Play.text(o, "title")).put("Type", type.equals("show") ? "Series" : type.equals("movie") ? "Movie" : type.equals("episode") ? "Episode" : "Video")
                .put("Overview", Play.text(o, "summary")).put("Genres", tags(o, "Genre")).put("OfficialRating", Play.text(o, "contentRating")).put("RunTimeTicks", o.optLong("duration") * 10000)
                .put("DateCreated", iso(o.optLong("addedAt"))).put("CommunityRating", rating(o) > 0 ? rating(o) : null).put("ProductionYear", o.optInt("year") > 0 ? o.optInt("year") : null)
                .put("PremiereDate", Play.text(o, "originallyAvailableAt").isEmpty() ? null : Play.text(o, "originallyAvailableAt"));
        if (!Play.text(o, "editionTitle").isEmpty()) j.put("LectusEdition", Play.text(o, "editionTitle"));
        if (!media.isEmpty()) j.put("MediaSourceCount", media.size()).put("Container", Play.text(media.get(0), "container")).put("Width", wide(media.get(0)));
        if (!Play.text(o, "thumb").isEmpty()) j.put("ImageTags", new JSONObject().put("Primary", word(Play.text(o, "thumb"))));
        if (!Play.text(o, "art").isEmpty()) j.put("BackdropImageTags", new JSONArray().put(word(Play.text(o, "art"))));
        if (type.equals("episode")) j.put("SeriesId", Play.text(o, "grandparentRatingKey")).put("SeriesName", Play.text(o, "grandparentTitle")).put("ParentIndexNumber", o.optInt("parentIndex", 1)).put("IndexNumber", o.optInt("index"));
        long at = o.optLong("viewOffset");
        j.put("UserData", new JSONObject().put("PlaybackPositionTicks", at * 10000).put("Played", at == 0 && o.optInt("viewCount") > 0).put("LastPlayedDate", iso(o.optLong("lastViewedAt"))));
        return j;
    }

    private static JSONArray people(JSONObject o) throws JSONException {
        JSONArray l = new JSONArray();
        for (String k : new String[]{"Role", "Director", "Writer", "Producer"}) for (JSONObject p : Deep.list(o.opt(k))) {
            if (Play.text(p, "tag").trim().isEmpty() || l.length() > 60) continue;
            JSONObject x = new JSONObject().put("Id", "p" + Play.text(p, "id") + "-" + k).put("Name", Play.text(p, "tag").trim()).put("Role", Play.text(p, "role").trim()).put("Type", k.equals("Role") ? "Actor" : k);
            if (!Play.text(p, "thumb").isEmpty()) x.put("PrimaryImageTag", word(Play.text(p, "thumb")));
            l.put(x);
        }
        return l;
    }

    private JSONObject whole(JSONObject o) throws JSONException {
        JSONObject j = brief(o), ids = new JSONObject();
        JSONArray pages = new JSONArray(), chapters = new JSONArray(), marks = new JSONArray(), lines = new JSONArray();
        for (JSONObject g : Deep.list(o.opt("Guid"))) {
            String[] x = Play.text(g, "id").split("://");
            if (x.length < 2 || !x[1].matches("\\w+")) continue;
            String name = x[0].equals("tmdb") ? "Tmdb" : x[0].equals("imdb") ? "Imdb" : x[0].equals("tvdb") ? "Tvdb" : "";
            if (!name.isEmpty()) { ids.put(name, x[1]); pages.put(new JSONObject().put("Name", name.equals("Imdb") ? "IMDb" : name.equals("Tmdb") ? "TMDB" : "TheTVDB")); }
        }
        List<JSONObject> c = Deep.list(o.opt("Chapter"));
        java.util.Collections.sort(c, (a, b) -> Long.compare(a.optLong("startTimeOffset"), b.optLong("startTimeOffset")));
        for (int i = 0; i < c.size(); i++) chapters.put(new JSONObject().put("StartPositionTicks", c.get(i).optLong("startTimeOffset") * 10000).put("Name", some(Play.text(c.get(i), "tag").trim(), "Chapter " + (i + 1))));
        List<JSONObject> r = Deep.list(o.opt("Rating"));
        if (r.isEmpty()) { r.add(new JSONObject().put("image", Play.text(o, "ratingImage")).put("value", o.optDouble("rating", 0))); r.add(new JSONObject().put("image", Play.text(o, "audienceRatingImage")).put("value", o.optDouble("audienceRating", 0)).put("type", "audience")); }
        for (JSONObject m : r) {
            double v = m.optDouble("value", 0);
            switch (Play.text(m, "image").split("://")[0]) {
                case "imdb": marks.put(new JSONObject().put("From", "IMDb").put("Mark", v).put("Of", 10)); break;
                case "themoviedb": marks.put(new JSONObject().put("From", "TMDB").put("Mark", v).put("Of", 10)); break;
                case "rottentomatoes": marks.put(new JSONObject().put("From", Play.text(m, "type").equals("audience") ? "Popcornmeter" : "Rotten Tomatoes").put("Mark", v * 10).put("Of", 100)); break;
                default:
            }
        }
        if (!Play.text(o, "tagline").isEmpty()) lines.put(Play.text(o, "tagline"));
        for (JSONObject i : Deep.list(o.opt("Image"))) if (Play.text(i, "type").equals("clearLogo") && !Play.text(i, "url").isEmpty()) { if (!j.has("ImageTags")) j.put("ImageTags", new JSONObject()); j.getJSONObject("ImageTags").put("Logo", word(Play.text(i, "url"))); }
        return j.put("People", people(o)).put("ProviderIds", ids).put("ExternalUrls", pages).put("Chapters", chapters).put("LectusMarks", marks).put("Taglines", lines).put("OriginalTitle", Play.text(o, "originalTitle")).put("ProductionLocations", tags(o, "Country"))
                .put("Studios", Play.text(o, "studio").isEmpty() ? new JSONArray() : new JSONArray().put(new JSONObject().put("Name", Play.text(o, "studio")))).put("LocalTrailerCount", 0).put("SpecialFeatureCount", extras(o).length()).put("Trickplay", stills(o));
    }

    private JSONArray extras(JSONObject o) throws JSONException {
        JSONArray l = new JSONArray();
        JSONObject in = o.optJSONObject("Extras");
        for (JSONObject x : Deep.list(in == null ? null : in.opt("Metadata"))) if (!Play.text(x, "ratingKey").isEmpty() && l.length() < 40) l.put(brief(x));
        return l;
    }

    /** Plex gives one small picture at a time; where they are is kept for when they are wanted. */
    private JSONObject stills(JSONObject o) throws JSONException {
        JSONObject all = new JSONObject();
        for (JSONObject m : Deep.list(o.opt("Media"))) {
            List<JSONObject> parts = Deep.list(m.opt("Part"));
            long length = o.optLong("duration");
            if (parts.size() != 1 || length <= 0 || !("," + Play.text(parts.get(0), "indexes") + ",").contains(",sd,")) continue;
            long every = (length / 900 / 10000 + 1) * 10000;
            int w = Math.max(1, m.optInt("width", 16)), h = Math.max(1, m.optInt("height", 9));
            if (pictures.size() > 500) pictures.clear();
            pictures.put(base + "\n" + Play.text(m, "id"), Play.text(parts.get(0), "id") + "/" + every);
            all.put(Play.text(m, "id"), new JSONObject().put("320", new JSONObject().put("Width", 320).put("Height", Math.max(100, Math.min(320, 320 * h / w))).put("TileWidth", 1).put("TileHeight", 1).put("ThumbnailCount", length / every + 1).put("Interval", every)));
        }
        return all;
    }

    private JSONObject person(String id) throws IOException, JSONException {
        List<JSONObject> l = things(get("/library/people/" + Http.enc(id.substring(1).split("-")[0])));
        if (l.isEmpty()) throw new Http.Refused(404, "");
        JSONObject o = l.get(0), j = new JSONObject().put("Id", id).put("Name", some(Play.text(o, "title"), Play.text(o, "tag"))).put("Overview", Play.text(o, "summary"));
        return Play.text(o, "thumb").isEmpty() ? j : j.put("ImageTags", new JSONObject().put("Primary", word(Play.text(o, "thumb"))));
    }

    // ---------------------------------------------------------------- playing

    private static String range(JSONObject v) {
        if (yes(v, "DOVIPresent")) return v.optInt("DOVIBLCompatID", 1) == 0 ? "DOVI" : "DOVIWithHDR10";
        String t = Play.text(v, "colorTrc");
        return t.equals("smpte2084") ? "HDR10" : t.equals("arib-std-b67") ? "HLG" : "SDR";
    }

    private JSONArray sources(JSONObject o) throws JSONException {
        JSONArray l = new JSONArray();
        for (JSONObject m : Deep.list(o.opt("Media"))) l.put(source(m));
        return l;
    }
    private JSONObject source(JSONObject m) throws JSONException {
        JSONArray s = new JSONArray();
        List<JSONObject> parts = Deep.list(m.opt("Part"));
        JSONObject part = parts.isEmpty() ? new JSONObject() : parts.get(0), j = new JSONObject();
        if (files.size() > 3000) files.clear();
        if (parts.size() == 1) files.put(base + "\n" + Play.text(m, "id"), Play.text(part, "key"));
        boolean picture = false;
        int first = -1;
        for (JSONObject t : Deep.list(part.opt("Stream"))) {
            int kind = t.optInt("streamType");
            JSONObject x = new JSONObject().put("Index", t.optInt("id")).put("Language", Play.text(t, "languageTag").isEmpty() ? null : Play.text(t, "languageTag")).put("Codec", Play.text(t, "codec"));
            if (kind == 1) { if (picture) continue; picture = true; x.put("Type", "Video").put("Width", wide(m)).put("Height", m.optInt("height")).put("BitDepth", t.optInt("bitDepth", 8)).put("VideoRange", range(t).equals("SDR") ? "SDR" : "HDR").put("VideoRangeType", range(t)); }
            else if (kind == 2) { if (first < 0 || yes(t, "selected")) first = t.optInt("id"); x.put("Type", "Audio").put("Channels", t.optInt("channels")).put("Title", Play.text(t, "title")); }
            else if (kind == 3) {
                boolean beside = !Play.text(t, "key").isEmpty();
                x.put("Type", "Subtitle").put("IsExternal", beside).put("DeliveryMethod", beside ? "External" : "Embed").put("IsHearingImpaired", yes(t, "hearingImpaired")).put("Title", some(Play.text(t, "title"), Play.text(t, "displayTitle")));
            } else continue;
            s.put(x);
        }
        if (!picture) s.put(new JSONObject().put("Type", "Video").put("Codec", Play.text(m, "videoCodec")).put("Width", wide(m)).put("Height", m.optInt("height")).put("VideoRange", "SDR"));
        return j.put("Id", Play.text(m, "id")).put("Name", "").put("Container", Play.text(m, "container")).put("Bitrate", m.optLong("bitrate") * 1000).put("MediaStreams", s).put("DefaultAudioStreamIndex", first);
    }

    /** What this TV cannot take as it is, by what it says of itself; "" when it can. */
    private static String cannot(JSONObject m, JSONObject source, JSONObject able) {
        JSONObject can = able.optJSONArray("DirectPlayProfiles") == null ? null : able.optJSONArray("DirectPlayProfiles").optJSONObject(0), v = Jellyfin.picture(source);
        if (can == null) return "";
        String video = Play.text(m, "videoCodec"), audio = Play.text(m, "audioCodec");
        if (!has(can, "Container", Play.text(m, "container"))) return "ContainerNotSupported";
        if (!has(can, "VideoCodec", video)) return "VideoCodecNotSupported";
        if (!has(can, "AudioCodec", audio.equals("pcm") ? "pcm_s16le" : audio)) return "AudioCodecNotSupported";
        for (JSONObject x : Deep.list(able.opt("CodecProfiles"))) if (x.optString("Codec").equals(video)) for (JSONObject c : Deep.list(x.opt("Conditions"))) {
            String what = c.optString("Property"), most = c.optString("Value");
            if (what.equals("Width") && m.optInt("width") > Jellyfin.number(most)) return "VideoResolutionNotSupported";
            if (what.equals("VideoBitDepth") && v != null && v.optInt("BitDepth", 8) > Jellyfin.number(most)) return "VideoBitDepthNotSupported";
            if (what.equals("VideoRangeType") && v != null && v.optString("VideoRangeType").equals(most)) return "VideoRangeTypeNotSupported";
        }
        return "";
    }
    private static boolean has(JSONObject o, String k, String x) { return x.isEmpty() || ("," + o.optString(k) + ",").contains("," + x + ","); }

    private String play(String id, JSONObject ask) throws IOException, JSONException {
        JSONObject o = keep(one(id, ""));
        List<JSONObject> media = Deep.list(o.opt("Media"));
        String want = ask.optString("MediaSourceId"), play = Long.toHexString(new java.security.SecureRandom().nextLong());
        JSONObject able = ask.optJSONObject("DeviceProfile") == null ? new JSONObject() : ask.optJSONObject("DeviceProfile");
        JSONArray l = new JSONArray();
        for (int n = 0; n < media.size(); n++) {
            JSONObject m = media.get(n), s = source(m);
            if (!want.isEmpty() && !want.equals(Play.text(m, "id"))) continue;
            List<JSONObject> parts = Deep.list(m.opt("Part"));
            if (parts.isEmpty()) continue;
            // A film on two discs only comes in one piece from the server.
            boolean whole = parts.size() > 1, direct = ask.optBoolean("EnableDirectPlay", true) && !whole;
            String why = whole ? "ContainerNotSupported" : cannot(m, s, able), made = null;
            if (!direct || !why.isEmpty()) {
                int sound = ask.optInt("AudioStreamIndex", -1);
                // The server makes the sound somebody chose last.
                if (sound >= 0) try { text("PUT", "/library/parts/" + Play.text(parts.get(0), "id") + "?audioStreamID=" + sound + "&allParts=1"); s.put("DefaultAudioStreamIndex", sound); } catch (Http.Refused e) { Tv.log("no other sound", e); s.put("DefaultAudioStreamIndex", sound); }
                String q = made(film(id), n, whole, able, ask.optLong("MaxStreamingBitrate"), play);
                try {
                    JSONObject said = get("/video/:/transcode/universal/decision?" + q);
                    if (said.optInt("generalDecisionCode", 1000) < 2000 && said.optInt("transcodeDecisionCode", 1000) < 2000) made = "/video/:/transcode/universal/start.m3u8?" + q + "&TranscodeReasons=" + why;
                } catch (Http.Refused e) { if (e.code == 401) throw e; Tv.log("it does not convert", e); }
            }
            s.put("SupportsDirectPlay", direct && (why.isEmpty() || made == null)).put("SupportsDirectStream", false).put("SupportsTranscoding", true);
            if (made != null) s.put("TranscodingUrl", made);
            l.put(s);
        }
        return new JSONObject().put("MediaSources", l).put("PlaySessionId", play).toString();
    }

    /** What to ask for when the server has to make a stream of it. */
    private String made(String id, int file, boolean whole, JSONObject able, long bits, String play) {
        int high = 1080;
        for (JSONObject x : Deep.list(able.opt("TranscodingProfiles"))) for (JSONObject c : Deep.list(x.opt("Conditions"))) if (c.optString("Property").equals("Height")) high = Math.min(1080, Math.max(240, Jellyfin.number(c.optString("Value"))));
        long k = bits <= 0 || bits > 20000000 ? 20000 : bits / 1000;
        StringBuilder q = new StringBuilder("path=" + Http.enc("/library/metadata/" + id) + "&mediaIndex=" + file + "&partIndex=" + (whole ? -1 : 0) + "&protocol=hls&directPlay=0&directStream=1&directStreamAudio=1&fastSeek=1&hasMDE=1&subtitles=none&videoQuality=100&videoResolution=" + high * 16 / 9 + "x" + high
                + "&maxVideoBitrate=" + k + "&videoBitrate=" + k + "&audioChannelCount=6&transcodeSessionId=" + play + "&session=" + play);
        // A player asks for the pieces by itself, and the server has to know that it is the same one.
        String[] h = hello("");
        for (int i = 2; i < h.length; i += 2) q.append('&').append(h[i]).append('=').append(Http.enc(h[i + 1]));
        return q + "&X-Plex-Session-Identifier=" + play + "&X-Plex-Client-Profile-Name=Generic&X-Plex-Client-Profile-Extra=" + Http.enc("add-transcode-target(type=videoProfile&context=streaming&protocol=hls&container=mpegts&videoCodec=h264&audioCodec=aac,mp3,ac3,eac3&replace=true)"
                + "+add-limitation(scope=videoCodec&scopeName=h264&type=upperBound&name=video.bitDepth&value=8&replace=true)");
    }
}
