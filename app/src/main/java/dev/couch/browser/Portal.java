package dev.couch.browser;

import android.util.JsonReader;
import android.util.JsonToken;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.nio.charset.StandardCharsets;
import java.text.SimpleDateFormat;
import java.util.ArrayList;
import java.util.Date;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.atomic.AtomicInteger;

/** Stalker portals: a service that knows a viewer by the MAC address of their box. Kept like an Xtream login with that address as its username, and asked as its own boxes do; the other apps have the same in apps/core/src/portal.rs. */
final class Portal {
    /** A portal answers no one else. */
    static final String AGENT = "Mozilla/5.0 (QtEmbedded; U; Linux; C) AppleWebKit/533.3 (KHTML, like Gecko) MAG200 stbapp ver: 2 rev: 250 Safari/533.3";
    private static final String[] ENDS = {"/portal.php", "/server/load.php", "/stalker_portal/server/load.php"};
    /** Lists come in pages of about 14: so many are asked for at the same time, and never more pages than this. */
    private static final int ATONCE = 6, PAGES = 10000;
    private static final long HOUR = 3600000L;

    /** "00-1a-79-12-34-56" and the like as "00:1A:79:12:34:56"; null when it is something else. Twelve digits in a row are more likely a username. */
    static String mac(String typed) {
        String t = typed == null ? "" : typed.trim(), hex = t.replaceAll("[:\\-. ]", "").toUpperCase(Locale.ROOT);
        int signs = t.length() - hex.length();
        if (!hex.matches("[0-9A-F]{12}") || signs != 0 && signs != 5 || signs == 0 && hex.matches("\\d+")) return null;
        return hex.replaceAll("(..)(?!$)", "$1:");
    }

    /** Its password is empty, or "name:password" where a portal asks for those, too. */
    static boolean is(String user, String pass) { return (pass.isEmpty() || pass.indexOf(':') >= 0) && mac(user) != null; }

    /** What its name on every device is worked out from: many portals may know the same MAC address. */
    static String name(TvDb.Service s) { okhttp3.HttpUrl u = okhttp3.HttpUrl.parse(s.server); return "portal\n" + s.user + "\n" + (u == null ? "" : u.host()); }

    // ---------------------------------------------------------------- asking

    /** Where it takes questions, which differs from portal to portal, and the key it gave. */
    private static final class Session { final String address, at, token; Session(String address, String at, String token) { this.address = address; this.at = at; this.token = token; } }
    private static final Map<String, Session> sessions = new ConcurrentHashMap<>();
    /** The name of each channel in guides, by service. */
    private static final Map<Integer, Map<String, String>> known = new ConcurrentHashMap<>();
    static void forget() { sessions.clear(); known.clear(); made.clear(); }

    private static InputStream open(Object owner, String at, String query, TvDb.Service s, String token, int wait) throws IOException {
        List<String> h = new ArrayList<>(java.util.Arrays.asList("User-Agent", AGENT, "X-User-Agent", "Model: MAG250; Link: WiFi",
                "Cookie", "mac=" + Http.enc(s.user) + "; stb_lang=en; timezone=" + Http.enc(java.util.TimeZone.getDefault().getID())));
        if (!token.isEmpty()) { h.add("Authorization"); h.add("Bearer " + token); }
        return Http.open(owner, at + "?" + query + "&JsHttpRequest=1-xml", wait, h.toArray(new String[0]));
    }

    /** One question and the "js" of its answer. */
    private static Object question(Object owner, String at, String query, TvDb.Service s, String token, int wait) throws IOException {
        String t;
        try (InputStream in = open(owner, at, query, s, token, wait)) { t = new String(Http.all(in, 16 << 20), StandardCharsets.UTF_8); }
        // It comes as plain words, with a good code.
        if (t.length() < 200 && t.toLowerCase(Locale.ROOT).contains("authorization failed")) throw new Http.Refused(401, "");
        try { Object js = new JSONObject(t).opt("js"); if (js == null) throw new Odd(); return js; } catch (JSONException e) { throw new Odd(); }
    }
    /** It answered, but not as a portal does. */
    private static final class Odd extends IOException { Odd() { super("not a portal"); } }

    private static JSONObject object(Object js) { return js instanceof JSONObject ? (JSONObject) js : new JSONObject(); }
    private static String text(JSONObject o, String k) { return o.isNull(k) ? "" : o.optString(k).trim(); }

    /** Goes to the portal as its box does: takes a key, shows the MAC address, and reads what the portal says about it. */
    private static JSONObject enter(TvDb.Service s, String address, Object owner, Session[] out) throws IOException {
        IOException last = new Odd();
        for (String end : ENDS) {
            String at = address + end, token;
            try { token = text(object(question(owner, at, "type=stb&action=handshake&token=", s, "", 20000)), "token"); }
            catch (Http.Refused | Odd e) { if (!(e instanceof Http.Refused && ((Http.Refused) e).code == 404) || last instanceof Odd) last = e; continue; }      // anything else: nobody is there, and the other ways lead to the same place
            if (token.isEmpty()) continue;
            String profile = "type=stb&action=get_profile&hd=1&num_banks=2&stb_type=MAG250&auth_second_step=0";
            JSONObject j = object(question(owner, at, profile, s, token, 20000));
            int dot = s.pass.indexOf(':');
            if (text(j, "status").equals("2") && dot >= 0) {
                question(owner, at, "type=stb&action=do_auth&login=" + Http.enc(s.pass.substring(0, dot)) + "&password=" + Http.enc(s.pass.substring(dot + 1)), s, token, 20000);
                j = object(question(owner, at, profile, s, token, 20000));
            }
            out[0] = new Session(address, at, token);
            return j;
        }
        throw last;
    }
    private static boolean nobody(JSONObject j) { String id = text(j, "id"); return id.isEmpty() || id.equals("0"); }

    private static Sync.Problem unknown() { return new Sync.Problem("login", "The portal answered, but it does not know this MAC address. Check it, or ask your provider."); }

    /** Checks the MAC address at s.server and reads what the portal says about it. */
    static void sign(TvDb.Service s, String address, Object owner) throws Sync.Problem, IOException {
        Session[] out = new Session[1];
        JSONObject j, more = new JSONObject();
        try { j = enter(s, address, owner, out); }
        catch (Http.Refused e) { if (e.code == 401 || e.code == 403) throw unknown(); if (e.code == 404) throw none(); throw e; }
        catch (Odd e) { throw none(); }
        if (text(j, "status").equals("2")) throw new Sync.Problem("login", "This portal also wants a username and a password. Type those you got from your provider.");
        if (nobody(j)) throw unknown();
        if (text(j, "blocked").equals("1")) throw new Sync.Problem("login", "Your provider has switched this MAC address off.");
        try { more = object(question(owner, out[0].at, "type=account_info&action=get_main_info", s, out[0].token, 20000)); } catch (IOException e) { /* it says so elsewhere, or not at all */ }
        s.status = "Active"; s.screens = s.used = 0; s.expires = 0; s.zone = "";
        for (String w : new String[]{text(j, "expire_billing_date"), text(more, "end_date"), text(more, "phone")}) if (s.expires == 0) s.expires = ends(w);
        if (s.expires > 0 && s.expires < System.currentTimeMillis()) throw new Sync.Problem("expired", "This subscription has ended. Renew it with your provider, then try again.");
        sessions.put(key(s), out[0]);
    }
    private static Sync.Problem none() { return new Sync.Problem("server", "That address answered, but it is not a Stalker portal. It often ends in /c/.", "Not a portal"); }

    /** The end of a subscription, in the ways portals write it. */
    static long ends(String w) {
        for (String f : new String[]{"yyyy-MM-dd", "MMMM d, yyyy"}) try {
            SimpleDateFormat x = new SimpleDateFormat(f, Locale.US);
            x.setLenient(false);
            long t = x.parse(w).getTime();
            return t < 946684800000L ? 0 : t + 24 * HOUR - 1000;
        } catch (java.text.ParseException ignored) { }
        return 0;
    }

    private static String key(TvDb.Service s) { return s.user + "\n" + s.pass + "\n" + s.id; }

    private final Sync sync;
    private final TvDb.Service s;
    private final Status meter = Http.meter.get();
    Portal(Sync sync, TvDb.Service s) { this.sync = sync; this.s = s; }

    private Session session(Session old) throws IOException {
        String now = Ways.now(s);
        // Many questions begin at once, and only one of them opens the door.
        synchronized (sessions) {
            Session had = sessions.get(key(s));
            if (had != null && had.address.equals(now) && had != old) return had;
            Session[] out = new Session[1];
            if (nobody(enter(s, now, null, out))) throw new Http.Refused(401, "");
            sessions.put(key(s), out[0]);
            return out[0];
        }
    }

    private interface Ask<T> { T at(Session x) throws IOException; }
    /** Asks, with a new key when the old one is no longer taken, and elsewhere when the address stopped. */
    private <T> T ask(Ask<T> a) throws IOException {
        Session old = null;
        for (int keys = 0, moves = 0, tries = 0; ; ) {
            if (meter != null) meter.check();
            String now = Ways.now(s);
            try { old = session(old); T t = a.at(old); return t; }
            catch (IOException e) {
                int code = e instanceof Http.Refused ? ((Http.Refused) e).code : -1;
                if (meter != null && meter.stopped) throw e;
                if ((code == 401 || code == 403) && keys == 0 && old != null) { keys++; continue; }
                // So many small questions: one that is lost is asked again.
                if (tries < 2 && (code == 429 || code >= 500 || code < 0 && !(e instanceof Odd))) { tries++; android.os.SystemClock.sleep(400L * tries); old = null; continue; }
                if (moves < 2 && sync.find(s, now) == Ways.MOVED) { moves++; old = null; continue; }
                throw e;
            }
        }
    }
    private Object ask(String query, int wait) throws IOException { return ask(x -> question(null, x.at, query, s, x.token, wait)); }

    // ---------------------------------------------------------------- lists

    private static final Set<String> CHANNEL = set("id", "name", "cmd", "number", "logo", "tv_genre_id", "censored", "use_http_tmp_link", "use_load_balancing", "enable_tv_archive", "tv_archive", "archive", "tv_archive_duration", "xmltv_id"),
            TITLE = set("id", "name", "cmd", "screenshot_uri", "description", "actors", "director", "year", "rating_imdb", "rating_kinopoisk", "category_id", "genres_str", "category", "added", "censored", "tmdb_id", "series");
    private static Set<String> set(String... s) { return new HashSet<>(java.util.Arrays.asList(s)); }

    private interface Row { void on(Map<String, String> r); }
    private static final class Page { final List<Map<String, String>> rows = new ArrayList<>(); int all, each; }

    /** Reads a long answer one entry at a time: all channels at once can be more than this TV has room for. */
    private Page read(String query, Set<String> want, Row on, int wait) throws IOException {
        return ask(x -> {
            Page p = new Page();
            try (JsonReader r = new JsonReader(new InputStreamReader(open(null, x.at, query, s, x.token, wait), StandardCharsets.UTF_8))) {
                r.setLenient(true);
                if (r.peek() != JsonToken.BEGIN_OBJECT) { String w = r.peek() == JsonToken.STRING ? r.nextString() : ""; throw w.toLowerCase(Locale.ROOT).startsWith("authorization") ? new Http.Refused(401, "") : new Odd(); }
                r.beginObject();
                while (r.hasNext()) if (r.nextName().equals("js")) answer(r, p, want, on); else r.skipValue();
            } catch (IllegalStateException | NumberFormatException e) { throw new Odd(); }
            return p;
        });
    }
    private static void answer(JsonReader r, Page p, Set<String> want, Row on) throws IOException {
        if (r.peek() == JsonToken.BEGIN_ARRAY) { entries(r, p, want, on); return; }
        if (r.peek() != JsonToken.BEGIN_OBJECT) { r.skipValue(); return; }
        r.beginObject();
        while (r.hasNext()) {
            String n = r.nextName();
            JsonToken t = r.peek();
            boolean plain = t == JsonToken.STRING || t == JsonToken.NUMBER;
            if (n.equals("total_items") && plain) p.all = (int) number(r.nextString());
            else if (n.equals("max_page_items") && plain) p.each = (int) number(r.nextString());
            else if (n.equals("data") && (t == JsonToken.BEGIN_ARRAY || t == JsonToken.BEGIN_OBJECT)) entries(r, p, want, on);
            else r.skipValue();
        }
        r.endObject();
    }
    private static void entries(JsonReader r, Page p, Set<String> want, Row on) throws IOException {
        boolean list = r.peek() == JsonToken.BEGIN_ARRAY;
        if (list) r.beginArray(); else r.beginObject();
        while (r.hasNext()) {
            if (!list) r.nextName();
            if (r.peek() != JsonToken.BEGIN_OBJECT) { r.skipValue(); continue; }
            Map<String, String> m = new HashMap<>();
            r.beginObject();
            while (r.hasNext()) {
                String n = r.nextName();
                JsonToken t = r.peek();
                if (!want.contains(n)) r.skipValue();
                else if (t == JsonToken.STRING || t == JsonToken.NUMBER) m.put(n, r.nextString().trim());
                else if (t == JsonToken.BOOLEAN) m.put(n, r.nextBoolean() ? "1" : "0");
                else if (t == JsonToken.BEGIN_ARRAY) {                 // the numbers of its episodes
                    StringBuilder b = new StringBuilder();
                    r.beginArray();
                    while (r.hasNext()) if (r.peek() == JsonToken.NUMBER || r.peek() == JsonToken.STRING) { String x = r.nextString().trim(); if (x.matches("\\d{1,6}")) b.append(b.length() > 0 ? "," : "").append(x); } else r.skipValue();
                    r.endArray();
                    m.put(n, b.toString());
                } else r.skipValue();
            }
            r.endObject();
            if (on != null) on.on(m); else p.rows.add(m);
        }
        if (list) r.endArray(); else r.endObject();
    }

    private static long number(String s) { try { return s == null || s.isEmpty() ? 0 : (long) Double.parseDouble(s); } catch (NumberFormatException e) { return 0; } }
    private static float decimal(String s) { try { return s == null || s.isEmpty() ? 0 : Float.parseFloat(s.replace(',', '.')); } catch (NumberFormatException e) { return 0; } }
    private static String of(Map<String, String> r, String k) { String v = r.get(k); return v == null ? "" : v; }

    /** Every page of a list. They go on as they come; the same title twice, from a list that changes while it is read, counts once. False when some never came. */
    private boolean pages(String query, Set<String> want, Row on) throws IOException {
        Set<String> had = new HashSet<>();
        Page first = read(query + "&p=1", want, null, 60000);
        for (Map<String, String> r : first.rows) if (had.add(of(r, "id"))) on.on(r);
        int got = first.rows.size();
        if (got == 0 || first.all <= got) return true;
        int each = Math.max(first.each, got), pages = Math.min(PAGES, (first.all + each - 1) / each);
        AtomicInteger next = new AtomicInteger(2), lost = new AtomicInteger();
        // In their order, and never more waiting than a few: the first of the portal is the newest.
        TreeMap<Integer, List<Map<String, String>>> come = new TreeMap<>();
        int[] at = {2};
        List<Thread> l = new ArrayList<>();
        for (int i = 0; i < Math.min(ATONCE, pages - 1); i++) {
            Thread t = new Thread(() -> {
                // When one after the other is lost there is nobody there any more.
                for (int p; (p = next.getAndIncrement()) <= pages && lost.get() <= 5 && (meter == null || !meter.stopped); ) {
                    List<Map<String, String>> rows = null;
                    try { rows = read(query + "&p=" + p, want, null, 60000).rows; } catch (IOException | RuntimeException e) { lost.incrementAndGet(); }
                    synchronized (come) { come.put(p, rows == null ? new ArrayList<>() : rows); come.notifyAll(); }
                }
                synchronized (come) { come.notifyAll(); }
            }, "portal");
            l.add(t);
            t.start();
        }
        try {
            while (at[0] <= pages) {
                List<Map<String, String>> rows;
                synchronized (come) {
                    while ((rows = come.remove(at[0])) == null) { if (!alive(l) && !come.containsKey(at[0])) break; come.wait(500); }
                }
                if (rows == null) { if (at[0] > pages || come.isEmpty() && !alive(l)) break; at[0]++; continue; }
                at[0]++;
                for (Map<String, String> r : rows) if (had.add(of(r, "id"))) on.on(r);
            }
        } catch (InterruptedException e) { Thread.currentThread().interrupt(); throw new IOException("stopped"); }
        finally { next.set(pages + 1); }
        if (meter != null) meter.check();
        return lost.get() == 0 && at[0] > pages;
    }
    private static boolean alive(List<Thread> l) { for (Thread t : l) if (t.isAlive()) return true; return false; }

    /** The categories of one kind. */
    private final List<String> groups = new ArrayList<>();
    void cats(byte kind, Sync.Writer w) throws IOException {
        groups.clear();
        try {
            for (Map<String, String> c : read("type=" + (kind == Item.LIVE ? "itv&action=get_genres" : kind == Item.MOVIE ? "vod&action=get_categories" : "series&action=get_categories"), set("id", "title"), null, 30000).rows) {
                String id = of(c, "id"), name = of(c, "title");
                if (id.isEmpty() || id.equals("*") || name.isEmpty()) continue;
                w.cat(kind, id, name);
                if (kind == Item.MOVIE) w.cat(Item.SERIES, id, name);     // shows that a portal keeps among its films
                groups.add(id);
            }
        } catch (IOException e) { if (kind != Item.SERIES) throw e; none = true; }
    }
    /** An older one knows nothing of shows: they are among the films. */
    private boolean none;

    /** Everything of one kind. False when a part of it never came. */
    boolean list(byte kind, Sync.Writer w, Runnable came) throws IOException {
        if (kind == Item.LIVE) {
            Map<String, String> names = new ConcurrentHashMap<>();
            Row on = r -> { channel(w, r, names); came.run(); };
            int had = w.n[Item.LIVE];
            try { read("type=itv&action=get_all_channels", CHANNEL, on, 120000); } catch (IOException e) { if (w.n[Item.LIVE] > had) throw e; }
            boolean whole = w.n[Item.LIVE] > had || pages("type=itv&action=get_ordered_list&genre=*&force_ch_link_check=&fav=0&sortby=number&hd=0", CHANNEL, on);
            known.put(s.id, names);
            return whole;
        }
        if (kind == Item.SERIES && none) return true;
        String of = kind == Item.MOVIE ? "vod" : "series";
        Set<String> had = new HashSet<>();
        Row on = r -> { if (had.add(of(r, "id"))) { title(w, kind, r); came.run(); } };
        boolean whole = true;
        IOException why = null;
        try { whole = pages(all(of, "*"), TITLE, on); } catch (IOException e) { why = e; }
        if (!had.isEmpty()) { if (why != null) throw why; return whole; }
        // Some give nothing for all at once.
        for (String g : groups) try { whole &= pages(all(of, g), TITLE, on); why = null; } catch (IOException e) { whole = false; if (had.isEmpty()) why = e; }
        if (had.isEmpty() && why != null && kind == Item.MOVIE) throw why;
        return whole;
    }
    private static String all(String of, String group) { return "type=" + of + "&action=get_ordered_list&movie_id=0&season_id=0&episode_id=0&category=" + Http.enc(group) + "&fav=0&sortby=added&hd=0&not_ended=0"; }

    /** The name of a channel in guides from elsewhere, or a name of its own. */
    private static String epg(Map<String, String> c) { String x = of(c, "xmltv_id").toLowerCase(Locale.ROOT); return x.isEmpty() ? "#" + of(c, "id") : x; }

    private static void channel(Sync.Writer w, Map<String, String> c, Map<String, String> names) {
        String id = of(c, "id"), cmd = of(c, "cmd");
        if (id.isEmpty() || of(c, "name").isEmpty()) return;
        names.put(id, epg(c));
        // Without the two signs the address in the list is the one that plays.
        boolean asks = of(c, "use_http_tmp_link").equals("1") || of(c, "use_load_balancing").equals("1"), keeps = false;
        for (String k : new String[]{"enable_tv_archive", "tv_archive", "archive"}) keeps |= of(c, k).equals("1");
        put(w, Item.LIVE, c, "logo", of(c, "tv_genre_id"), 0, 0, (int) number(of(c, "number")), keeps ? (int) Math.max(1, (number(of(c, "tv_archive_duration")) + 23) / 24) : 0, epg(c), "", !asks && ready(cmd) ? bare(cmd) : cmd, "");      // portals count in hours
    }

    private static void title(Sync.Writer w, byte kind, Map<String, String> t) {
        if (of(t, "id").isEmpty() || of(t, "name").isEmpty()) return;
        String l = of(t, "series"), cmd = of(t, "cmd");
        boolean among = kind == Item.MOVIE && !l.isEmpty();
        float rating = decimal(of(t, "rating_imdb"));
        if (rating <= 0) rating = decimal(of(t, "rating_kinopoisk"));
        long added = 0;
        try { SimpleDateFormat f = new SimpleDateFormat("yyyy-MM-dd HH:mm:ss", Locale.US); f.setTimeZone(java.util.TimeZone.getTimeZone("UTC")); added = Math.max(0, f.parse(of(t, "added")).getTime() / 1000); } catch (java.text.ParseException ignored) { }
        long work = number(of(t, "tmdb_id"));
        if (work > 0 && work < Integer.MAX_VALUE) w.work = (int) work;
        put(w, among ? Item.SERIES : kind, t, "screenshot_uri", of(t, "category_id"), rating, added, 0, 0, null, of(t, "genres_str").isEmpty() ? of(t, "category") : of(t, "genres_str"), among ? cmd + "\n" + l : kind == Item.MOVIE ? cmd : "", Sync.about(of(t, "description"), of(t, "actors"), of(t, "director")));
    }

    private static void put(Sync.Writer w, byte kind, Map<String, String> r, String picture, String cat, float rating, long added, int num, int archive, String epg, String genre, String url, String about) {
        Titles.Name n = Titles.safe(of(r, "name"), kind);
        String y = of(r, "year");
        if (n.year == 0 && kind != Item.LIVE && y.length() >= 4) { n.year = (int) number(y.substring(0, 4)); n.extra |= Titles.GUESS; }
        w.put(kind, of(r, "id"), n, cat, of(r, picture).startsWith("http") ? of(r, picture) : "", rating, added, of(r, "censored").equals("1"), num, archive, epg, genre, null, url, about);
    }

    /** "ffmpeg http://..." without what its box does with it. */
    static String bare(String cmd) {
        String c = cmd.trim();
        int i = c.indexOf("://");
        if (i < 0) return c;
        while (i > 0 && !Character.isWhitespace(c.charAt(i - 1))) i--;
        return c.substring(i).split("\\s+")[0];
    }
    /** Whether it plays as it is, without asking for a link. */
    static boolean ready(String cmd) {
        okhttp3.HttpUrl u = okhttp3.HttpUrl.parse(bare(cmd));
        return u != null && !u.host().equals("localhost") && !u.encodedPath().startsWith("/ch/");
    }

    // ---------------------------------------------------------------- guide

    /** What is on from now on, of all channels at once. */
    void guide(Jellyfin.Show on, long from, long to) throws IOException {
        long hours = Math.max(1, Math.min(168, (to - System.currentTimeMillis()) / HOUR));
        Map<String, String> names = known.get(s.id);
        if (names == null || names.isEmpty()) {
            final Map<String, String> n = new ConcurrentHashMap<>();
            read("type=itv&action=get_all_channels", CHANNEL, r -> n.put(of(r, "id"), epg(r)), 120000);
            known.put(s.id, names = n);
        }
        final Map<String, String> all = names;
        ask(x -> {
            try (JsonReader r = new JsonReader(new InputStreamReader(open(null, x.at, "type=itv&action=get_epg_info&period=" + hours, s, x.token, 120000), StandardCharsets.UTF_8))) {
                r.setLenient(true);
                if (r.peek() != JsonToken.BEGIN_OBJECT) throw new Http.Refused(401, "");
                r.beginObject();
                while (r.hasNext()) {
                    if (!r.nextName().equals("js") || r.peek() != JsonToken.BEGIN_OBJECT) { r.skipValue(); continue; }
                    r.beginObject();
                    while (r.hasNext()) {
                        if (!r.nextName().equals("data") || r.peek() != JsonToken.BEGIN_OBJECT) { r.skipValue(); continue; }
                        r.beginObject();
                        while (r.hasNext()) {
                            String epg = all.get(r.nextName());
                            if (epg == null || r.peek() != JsonToken.BEGIN_ARRAY) { r.skipValue(); continue; }
                            entries(r, new Page(), SHOW, p -> show(p, epg, from, to, on));
                        }
                        r.endObject();
                    }
                    r.endObject();
                }
            } catch (IllegalStateException | NumberFormatException e) { throw new Odd(); }
            return true;
        });
    }
    private static final Set<String> SHOW = set("id", "name", "descr", "start_timestamp", "stop_timestamp");
    private static void show(Map<String, String> p, String epg, long from, long to, Jellyfin.Show on) {
        long a = number(of(p, "start_timestamp")) * 1000, b = number(of(p, "stop_timestamp")) * 1000;
        if (a > 0 && b > a && b > from && a < to && !of(p, "name").isEmpty()) on.on(epg, a, b, of(p, "name"), of(p, "descr").isEmpty() ? null : Sync.clip(of(p, "descr"), 400));
    }

    /** A whole day of a channel; a programme has its own number there, which its archive asks for. */
    private List<Map<String, String>> day(String channel, long t) throws IOException {
        String q = "type=epg&action=get_simple_data_table&ch_id=" + Http.enc(channel) + "&date=" + new SimpleDateFormat("yyyy-MM-dd", Locale.US).format(new Date(t)) + "&p=";
        Page first = read(q + 1, SHOW, null, 30000);
        List<Map<String, String>> l = new ArrayList<>(first.rows);
        int each = first.each > 0 ? first.each : 10;
        for (int p = 2; p <= Math.min(20, (first.all + each - 1) / each); p++) l.addAll(read(q + p, SHOW, null, 30000).rows);
        return l;
    }

    /** What a channel showed on the days that it keeps, and what comes next. */
    List<Object[]> guideOf(Item t) throws IOException {
        TreeMap<Long, Object[]> m = new TreeMap<>();
        Jellyfin.Show on = (epg, a, b, name, words) -> m.put(a, new Object[]{epg, a, b, name, words});
        long now = System.currentTimeMillis();
        String epg = "#" + t.xid;
        if (t.archive > 0) for (int d = -Math.min(7, t.archive); d <= 1; d++) try { for (Map<String, String> p : day(t.xid, now + d * 24 * HOUR)) show(p, epg, 0, Long.MAX_VALUE, on); } catch (IOException e) { Tv.log("a day of a portal", e); if (m.isEmpty() && d > -2) throw e; }
        if (m.isEmpty()) for (Map<String, String> p : read("type=itv&action=get_short_epg&ch_id=" + Http.enc(t.xid) + "&size=12", SHOW, null, 20000).rows) show(p, epg, 0, Long.MAX_VALUE, on);
        return new ArrayList<>(m.values());
    }

    // ---------------------------------------------------------------- one title

    private static final java.util.regex.Pattern DIGITS = java.util.regex.Pattern.compile("\\d+");

    /** The details of a film or a show in the words of an Xtream service. */
    JSONObject info(Item t, String url, String about) throws IOException, JSONException {
        String[] a = about == null ? new String[0] : about.split("\n", 2);
        JSONObject o = new JSONObject().put("info", new JSONObject().put("plot", a.length > 0 ? a[0] : "").put("cast", a.length > 1 ? a[1] : ""));
        if (t.kind != Item.SERIES) return o;
        TreeMap<Integer, TreeMap<Integer, JSONObject>> all = new TreeMap<>();
        int cut = url == null ? -1 : url.lastIndexOf('\n');
        if (cut >= 0) {                                              // a show among the films: its title plays every episode, by its number
            for (String n : url.substring(cut + 1).split(",")) if (!n.isEmpty()) episode(all, t, 1, Integer.parseInt(n), url.substring(0, cut), "");
        } else {
            List<Map<String, String>> l = new ArrayList<>();
            pages("type=series&action=get_ordered_list&movie_id=" + Http.enc(t.xid) + "&season_id=0&episode_id=0&category=*&fav=0&sortby=added&hd=0&not_ended=0", TITLE, l::add);
            for (int i = 0; i < l.size(); i++) {
                Map<String, String> s = l.get(i);
                String id = of(s, "id");
                java.util.regex.Matcher x = DIGITS.matcher(of(s, "name")), y = DIGITS.matcher(id.substring(id.indexOf(':') + 1));
                int n = x.find() ? Integer.parseInt(x.group()) : id.indexOf(':') >= 0 && y.find() ? Integer.parseInt(y.group()) : l.size() - i;
                for (String e : of(s, "series").split(",")) if (!e.isEmpty()) episode(all, t, n, Integer.parseInt(e), of(s, "cmd"), of(s, "screenshot_uri"));
            }
        }
        JSONObject seasons = new JSONObject();
        for (Map.Entry<Integer, TreeMap<Integer, JSONObject>> e : all.entrySet()) seasons.put("" + e.getKey(), new JSONArray(e.getValue().values()));
        return o.put("episodes", seasons);
    }
    private static void episode(TreeMap<Integer, TreeMap<Integer, JSONObject>> all, Item show, int season, int n, String cmd, String picture) throws JSONException {
        TreeMap<Integer, JSONObject> l = all.get(season);
        if (l == null) all.put(season, l = new TreeMap<>());
        if (!l.containsKey(n)) l.put(n, new JSONObject().put("id", show.xid + "-" + season + "-" + n).put("season", season).put("episode_num", n).put("title", "").put("container_extension", cmd)
                .put("info", new JSONObject().put("movie_image", picture.startsWith("http") ? picture : "")));
    }

    // ---------------------------------------------------------------- where things play

    /** An address that nobody has: what is behind it is asked for right before it plays, by {@link #real}. */
    private static final String HOST = "http://portal.invalid/";
    static String play(TvDb.Service s, Item t, String cmd) {
        if (cmd == null) cmd = "";
        if (cmd.startsWith("http")) return cmd;
        return HOST + s.id + "/" + (t.kind == Item.LIVE ? "itv" : "vod") + "?series=&cmd=" + Http.enc(cmd.split("\n")[0]);
    }
    static String episode(TvDb.Service s, String id, String cmd) { return HOST + s.id + "/vod?series=" + id.substring(id.lastIndexOf('-') + 1) + "&cmd=" + Http.enc(cmd == null ? "" : cmd); }
    static String past(TvDb.Service s, Item t, String cmd, long start, long stop, boolean other) { return HOST + s.id + "/" + (other ? "later" : "past") + "?ch=" + Http.enc(t.xid) + "&start=" + start + "&stop=" + stop + "&cmd=" + Http.enc(cmd == null ? "" : cmd); }

    static boolean asks(String url) { return url.startsWith(HOST); }

    /** What a film's link was the last time: the player comes back for another part of it, and the link is still good. */
    private static final Map<String, String> made = new ConcurrentHashMap<>();
    static boolean over(String url) { return made.remove(url) != null; }

    /** Asks the portal for the address behind one of these. Not on the screen's thread. */
    static String real(Tv tv, String url) throws IOException {
        String had = made.get(url);
        if (had != null) return had;
        okhttp3.HttpUrl u = okhttp3.HttpUrl.get(url);
        TvDb.Service s = tv.service(Integer.parseInt(u.pathSegments().get(0)));
        if (s == null) throw new IOException("no such service");
        Portal p = new Portal(tv.sync, s);
        String of = u.pathSegments().get(1), cmd = u.queryParameter("cmd"), got;
        if (of.equals("past")) {
            long a = Long.parseLong(u.queryParameter("start")), middle = (a + Long.parseLong(u.queryParameter("stop"))) / 2;
            String id = "";
            for (Map<String, String> x : p.day(u.queryParameter("ch"), a)) if (number(of(x, "start_timestamp")) * 1000 <= middle && number(of(x, "stop_timestamp")) * 1000 > middle) id = of(x, "id");
            if (id.isEmpty()) throw new Http.Refused(404, "The portal does not keep this programme.");
            got = p.link("tv_archive", "auto /media/" + id + ".mpg", "");
        } else if (of.equals("later")) {                              // the way of servers that keep a channel without the portal knowing of it
            String live = cmd.startsWith("http") ? cmd : p.link("itv", cmd, "");
            return live + (live.indexOf('?') >= 0 ? "&" : "?") + "utc=" + Long.parseLong(u.queryParameter("start")) / 1000 + "&lutc=" + System.currentTimeMillis() / 1000;
        } else got = p.link(of, cmd, u.queryParameter("series"));
        if (!of.equals("itv")) { if (made.size() > 50) made.clear(); made.put(url, got); }
        return got;
    }

    /** A link is good for this one time. */
    private String link(String of, String cmd, String series) throws IOException {
        JSONObject j = object(ask("type=" + of + "&action=create_link&cmd=" + Http.enc(cmd) + "&series=" + series + "&forced_storage=0&disable_ad=0&download=0", 20000));
        String u = bare(text(j, "cmd")), said = text(j, "error");
        if (u.contains("://")) return u;
        throw said.equals("limit") ? new Http.Refused(429, "Your provider says that too many devices play right now.") : said.equals("access_denied") ? new Http.Refused(403, "Your subscription does not include this.") : new Http.Refused(404, "The portal gave no link for it.");
    }
}
