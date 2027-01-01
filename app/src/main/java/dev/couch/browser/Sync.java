package dev.couch.browser;

import android.content.ContentValues;
import android.database.Cursor;
import android.database.DatabaseUtils;
import android.database.sqlite.SQLiteDatabase;
import android.database.sqlite.SQLiteStatement;
import android.util.JsonReader;
import android.util.JsonToken;
import android.util.Xml;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;
import org.xmlpull.v1.XmlPullParser;
import org.xmlpull.v1.XmlPullParserException;

import java.io.BufferedInputStream;
import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** Fetches channels, movies, shows and the guide from the user's own service. */
final class Sync {
    interface Progress {
        void at(String words);
        default void say(String what) { }
        default void count(int n) { }
        /** Why in a sentence or two, and in a few words. */
        default void failed(String why, String brief) { }
        /** Some of this kind is new, the rest is from before. */
        default void partly() { }
        /** One kind is stored and can be used, whatever happens to the rest. */
        default void saved(int kind) { }
    }

    /** Something the user can act on, already in plain words. */
    static final class Problem extends Exception {
        final String kind, brief;
        Problem(String kind, String words) { this(kind, words, kind.equals("expired") ? "Ended" : kind.equals("login") ? "Login refused" : "No answer"); }
        /** Brief: the same in a word or two, for beside an address. */
        Problem(String kind, String words, String brief) { super(words); this.kind = kind; this.brief = brief; }
    }

    private final TvDb db;
    Sync(TvDb db) { this.db = db; }

    // ---------------------------------------------------------------- login

    /** Accepts what people paste: with or without http, with a player page on the end, or a whole playlist link. */
    static void tidy(TvDb.Service s) {
        if (s.link()) return;                                        // a small playlist, not an address
        if (!s.xtream()) { s.server = web(s.server); if (s.jellyfin() || s.folder()) s.server = s.server.replaceAll("/+$", ""); return; }
        s.user = s.user.trim();
        s.pass = s.pass.trim();
        java.util.LinkedHashMap<String, String> l = new java.util.LinkedHashMap<>();       // each only once
        boolean first = true;
        for (String x : (s.server + "\n" + s.more).split("(?i)\\s+|[,;|]+(?=\\s|https?://)|(?<=[^=\\s])(?=https?://)")) for (String y : x.indexOf('?') >= 0 ? new String[]{x} : x.split("[,;|]+")) {
            if (y.isEmpty() || l.size() >= Ways.MOST) continue;
            String a = bare(s, y, first);
            okhttp3.HttpUrl u = okhttp3.HttpUrl.parse(a);
            if (!first && (u == null || !u.host().matches("localhost|.*[\\w-]\\.[\\w-].*|.*:.*"))) continue;      // words between the addresses
            first = false;
            if (!l.containsKey(Ways.base(a))) l.put(Ways.base(a), a);
        }
        List<String> all = new ArrayList<>(l.values());
        s.server = all.isEmpty() ? "" : all.remove(0);
        s.more = android.text.TextUtils.join("\n", all);
        if (s.portal()) s.user = Portal.mac(s.user);                 // always in the same letters: it is the name of the login on every device
    }

    private static String web(String a) { a = a.trim(); return a.isEmpty() || a.matches("(?i)https?://.*") ? a : "http://" + a; }

    /** One address without anything after it. A login inside the link counts when it is the first, or when there is none yet. */
    private static String bare(TvDb.Service s, String a, boolean first) {
        a = web(a);
        android.net.Uri u = android.net.Uri.parse(a);
        try {
            String user = u.getQueryParameter("username"), pass = u.getQueryParameter("password");
            if (user != null && pass != null && (first || s.user.isEmpty())) { s.user = user; s.pass = pass; }
        } catch (UnsupportedOperationException ignored) { }
        int q = a.indexOf('?');
        if (q > 0) a = a.substring(0, q);
        return a.replaceAll("(?i)/(get|player_api|panel_api|xmltv|c|index|portal)(\\.php|\\.html)?/?$", "").replaceAll("/+$", "");
    }

    private static String api(TvDb.Service s, String action) {
        return s.server + "/player_api.php?username=" + Http.enc(s.user) + "&password=" + Http.enc(s.pass) + (action == null ? "" : "&action=" + action);
    }

    /** Checks the login and reads what the service says about it. */
    void login(TvDb.Service s) throws Problem {
        tidy(s);
        if (s.jellyfin()) Jellyfin.check(s);
        if (!s.xtream()) return;
        String tried = Ways.now(s);
        if (Ways.many(s) && s.id != 0) check(s, false);
        try { sign(s, null); } catch (Problem e) {
            Status t = Http.meter.get();
            if (e.kind.equals("expired") || !Ways.many(s) || s.id == 0 || t != null && t.stopped) throw e;
            if (t != null) t.say("Trying your other addresses");
            if (find(s, tried) == Ways.NONE) throw e.kind.equals("server") ? new Problem("server", none(Ways.all(s).size())) : e;
            sign(s, null);
        }
    }

    private static String none(int n) { return "None of your " + n + " addresses answered. Check your internet or VPN, or ask your provider."; }

    /** Checks a login somebody just typed, at exactly these addresses. The first that takes it becomes the first of the list. */
    void enter(TvDb.Service s) throws Problem {
        tidy(s);
        if (!s.xtream()) return;
        List<String> l = Ways.all(s);
        if (l.size() == 1) { sign(s, new Ways.Probe()); return; }
        Status t = Http.meter.get();
        if (t != null) t.say("Trying " + l.size() + " addresses");
        TvDb.Service ok = race(s, l, 0, true);
        checked.put(s.user + "\n" + String.join("\n", new java.util.TreeSet<>(l)), Net.now());
        l.remove(ok.server);
        s.server = ok.server;
        s.more = android.text.TextUtils.join("\n", l);
        s.status = ok.status; s.expires = ok.expires; s.screens = ok.screens; s.used = ok.used; s.zone = ok.zone; s.hls = ok.hls;
        if (t != null) t.signed(s);
    }

    // ---- more than one address

    interface Moved { void to(TvDb.Service s, String address); }
    volatile Moved moved = (s, a) -> { };
    private final Object finding = new Object();
    private final Map<Integer, long[]> found = new java.util.HashMap<>();
    /** So long is it known, in ms, that none works, and that the one in use does. The second is short: it may stop right after it was asked. */
    static final int AGAIN = 15000, SURE = 3000;

    /** After something failed at one address: looks for one that takes this login and uses it from now on. Many can ask at once; only one looks. Off the screen's thread. */
    int find(TvDb.Service s, String tried) {
        if (s.id == 0 || !Ways.many(s)) return Ways.NONE;
        synchronized (finding) {
            String now = Ways.now(s);
            if (!now.equals(tried)) return Ways.MOVED;
            long[] had = found.get(s.id);
            if (had != null && had[2] == Net.turn && had[3] == s.more.hashCode() && Net.now() - had[0] < (had[1] == Ways.SAME ? SURE : AGAIN)) return (int) had[1];
            int got = Ways.NONE;
            if (Net.online) try {
                List<String> l = Ways.all(s);
                l.remove(now);
                l.sort(java.util.Comparator.comparingInt(x -> Ways.ms(s, x)));       // the ones that were quick before are asked first
                l.add(0, now);
                String a = race(s, l, 1200, false).server;
                got = a.equals(now) ? Ways.SAME : Ways.MOVED;
                if (got == Ways.MOVED) { Tv.log("address: " + Store.host(now) + " is down, now " + Store.host(a), null); use(s, a); }
            } catch (Problem e) { Tv.log("address: none works", e); }
            found.put(s.id, new long[]{Net.now(), got == Ways.MOVED ? Ways.SAME : got, Net.turn, s.more.hashCode()});
            if (got != Ways.SAME) check(s, true);
            return got;
        }
    }

    void use(TvDb.Service s, String address) { db.way(s.id, address); moved.to(s, address); }

    private static TvDb.Service at(TvDb.Service s, String address) { TvDb.Service c = s.copy(); c.server = address; c.more = ""; return c; }

    /** Asks all of them; the first that takes the login wins. The first of the list begins this much earlier, in ms. All: the others are heard out too, for the dots. */
    private TvDb.Service race(TvDb.Service s, List<String> l, int head, boolean all) throws Problem {
        final Ways.Probe p = new Ways.Probe();
        final java.util.concurrent.BlockingQueue<Object> q = new java.util.concurrent.LinkedBlockingQueue<>();
        Status t = Http.meter.get();
        Problem why = null;
        int out = 0;
        if (all) for (String a : l) Ways.mark(s, a, Ways.ASKED, "Checking\u2026");
        try {
            for (int in = 0; in < l.size(); ) {
                if (out < l.size() && out - in < ATONCE && (out == 0 || head <= 0 || in > 0)) {
                    String a = l.get(out++);
                    TvDb.Service c = at(s, a);
                    new Thread(() -> { Object got; if (all) got = ask(s, a, p); else try { sign(c, p); got = c; } catch (Problem e) { got = e; } catch (RuntimeException e) { got = new Problem("server", "Not a usable address."); } q.add(got); }, "address").start();
                    continue;
                }
                Object o = q.poll(100, java.util.concurrent.TimeUnit.MILLISECONDS);
                if (t != null && t.stopped) throw new Problem("server", "Stopped");
                head -= 100;
                if (o instanceof TvDb.Service) { if (all) hear(s, l.subList(out, l.size()), p, null); return (TvDb.Service) o; }
                if (o == null) continue;
                in++;
                Problem e = (Problem) o;
                if (why == null || e.kind.equals("expired") || why.kind.equals("server")) why = e;
            }
            throw why.kind.equals("server") ? new Problem("server", none(l.size())) : why;
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
            throw new Problem("server", "Stopped");
        } finally { if (!all || t != null && t.stopped) Http.drop(p); }
    }

    private final Map<String, Long> checked = new java.util.concurrent.ConcurrentHashMap<>();

    /** Asks every address in the background, each for itself; Ways.mark tells how it did. Not again within a minute, unless somebody wants to see it. */
    void check(TvDb.Service s, boolean now) {
        if (!s.xtream()) return;
        String key = s.user + "\n" + String.join("\n", new java.util.TreeSet<>(Ways.all(s)));
        Long had = checked.get(key);
        if (!Net.online || had != null && Net.now() - had < (now ? 3000 : 60000)) return;
        checked.put(key, Net.now());
        List<String> l = new ArrayList<>(Ways.all(s));
        l.remove(Ways.now(s));
        l.add(0, Ways.now(s));
        for (String a : l) Ways.mark(s, a, Ways.ASKED, "Checking\u2026");
        hear(s, l, new Ways.Probe(), () -> fastest(s));
    }

    /** So many are asked at the same time: a long list all at once is a lot for a small VPN. */
    private static final int ATONCE = 6;
    private void hear(TvDb.Service s, List<String> l, Ways.Probe p, Runnable end) {
        java.util.Queue<String> q = new java.util.concurrent.ConcurrentLinkedQueue<>(l);
        final int n = Math.min(ATONCE, l.size());
        java.util.concurrent.atomic.AtomicInteger left = new java.util.concurrent.atomic.AtomicInteger(n);
        for (int i = 0; i < n; i++) new Thread(() -> { for (String a; (a = q.poll()) != null; ) ask(s, a, p); if (left.decrementAndGet() == 0 && end != null) end.run(); }, "address").start();
    }

    /** Whether the fastest address may be chosen for this service right now: the viewer has not picked one, and nothing is playing. */
    interface May { boolean change(TvDb.Service s); }
    volatile May may = s -> false;

    /** Goes over to an address that answers much sooner. The best few are measured twice more, one after the other, so that a single slow answer changes nothing. */
    private void fastest(TvDb.Service s) {
        String now = Ways.now(s);
        if (s.id == 0 || !Ways.many(s) || !may.change(s) || Ways.ms(s, now) == Integer.MAX_VALUE) return;
        List<String> l = new ArrayList<>();
        for (String a : Ways.all(s)) if (!a.equals(now) && Ways.ms(s, a) < Ways.ms(s, now)) l.add(a);
        if (l.isEmpty()) return;
        l.sort(java.util.Comparator.comparingInt(a -> Ways.ms(s, a)));
        String best = null;
        int least = time(s, now), had = least;
        for (String a : l.subList(0, Math.min(3, l.size()))) { int ms = time(s, a); if (ms < least) { least = ms; best = a; } }
        if (best == null || had == Integer.MAX_VALUE || !clearly(had, least) || !may.change(s) || !now.equals(Ways.now(s)) || !Ways.all(s).contains(best)) return;
        Tv.log("address: " + Store.host(best) + " answers in " + least + " ms, " + Store.host(now) + " in " + had, null);
        use(s, best);
    }
    private int time(TvDb.Service s, String a) { int ms = Integer.MAX_VALUE; for (int i = 0; i < 2; i++) { ask(s, a, new Ways.Probe()); ms = Math.min(ms, Ways.ms(s, a)); } return ms; }
    /** A third less, and by enough to notice. */
    static boolean clearly(int had, int ms) { return had - ms >= 80 && ms <= had * 2L / 3; }

    /** One address, and what came of it. */
    private Object ask(TvDb.Service s, String a, Ways.Probe p) {
        TvDb.Service c = at(s, a);
        long t = Net.now();
        try { sign(c, p); Ways.works(s, a, Net.now() - t); return c; }
        catch (Problem e) { Ways.mark(s, a, Ways.FAILED, e.brief); return e; }
        catch (RuntimeException e) { Ways.mark(s, a, Ways.FAILED, "No answer"); return new Problem("server", "Not a usable address."); }
    }

    /** What the service says to a question about one thing. */
    private String text(TvDb.Service s, String action) throws IOException {
        String tried = Ways.now(s);
        try { return sound(Http.text(api(s, action))); } catch (IOException e) {
            if (find(s, tried) != Ways.MOVED) throw e;
            return sound(Http.text(api(s, action)));
        }
    }
    /** An address that was given up often shows a page instead. */
    private static String sound(String t) throws IOException { String x = t.trim(); if (!x.startsWith("{") && !x.startsWith("[")) throw new IOException("not an answer"); return t; }

    private void sign(TvDb.Service s, Ways.Probe probe) throws Problem {
        String t, at = probe == null ? Ways.now(s) : s.server;
        try {
            if (s.portal()) {
                Portal.sign(s, at, probe);
                Status m = Http.meter.get();
                if (m != null) m.signed(s);
                return;
            }
            t = probe == null ? Http.text(api(s, null)) : Http.probe(probe, api(s, null));
        } catch (Http.Refused e) {
            throw e.code == 401 || e.code == 403 ? new Problem("login", "The server answered, but not to this username and password. Check capital letters.")
                    : new Problem("server", "The server answered with error " + e.code + ". Check the address, or try again later.", "Error " + e.code);
        } catch (IOException | IllegalArgumentException e) {
            if (away(e)) throw new Problem("server", Store.host(at) + " hung up without an answer. Some services turn VPN servers away: try another one in your VPN app.", "Turned away");
            throw new Problem("server", "No answer from " + Store.host(at) + ". Check the address and your Wi-Fi.", e instanceof java.net.UnknownHostException ? "Not found" : "No answer");
        }
        try {
            JSONObject o = new JSONObject(t), u = o.optJSONObject("user_info"), v = o.optJSONObject("server_info");
            if (u == null || "0".equals(u.optString("auth", "1"))) throw new Problem("login", "The server answered, but not to this username and password. Check capital letters.");
            s.status = u.optString("status", "Active");
            s.expires = number(u.optString("exp_date")) * 1000;
            s.screens = (int) number(u.optString("max_connections"));
            s.used = (int) number(u.optString("active_cons"));
            Tv.log("the service counts " + s.used + " of " + s.screens + " screens in use", null);
            if (v != null) s.zone = v.isNull("timezone") ? "" : v.optString("timezone", "");
            JSONArray f = u.optJSONArray("allowed_output_formats");
            if (f != null && f.length() > 0 && !f.toString().contains("\"ts\"")) s.hls = true;
            if (s.expires > 0 && s.expires < System.currentTimeMillis() || s.status.equalsIgnoreCase("Expired")) throw new Problem("expired", "This subscription has ended. Renew it with your provider, then try again.");
            if (s.status.equalsIgnoreCase("Banned") || s.status.equalsIgnoreCase("Disabled")) throw new Problem("login", "Your provider has switched this login off.");
        } catch (JSONException e) {
            throw new Problem("server", "That address answered, but it is not an Xtream service.", "Not a TV service");
        }
        Status t2 = Http.meter.get();
        if (t2 != null) t2.signed(s);
    }

    /** The server was reached and closed the line itself, which is not the same as nobody being there. */
    private static boolean away(Exception e) {
        return e instanceof java.io.EOFException || e.getCause() instanceof java.io.EOFException
                || e instanceof java.net.SocketException && !(e instanceof java.net.ConnectException || e instanceof java.net.NoRouteToHostException) && String.valueOf(e.getMessage()).contains("reset");
    }

    private static long number(String s) {
        try { return s == null || s.isEmpty() ? 0 : (long) Double.parseDouble(s); } catch (NumberFormatException e) { return 0; }
    }

    private static float decimal(String s) {
        try { return s == null || s.isEmpty() ? 0 : Float.parseFloat(s.replace(',', '.')); } catch (NumberFormatException e) { return 0; }
    }

    // ---------------------------------------------------------------- lists

    void update(TvDb.Service s, Progress p) throws Problem { update(s, p, ""); }

    /** Fetches each kind beside what is there and swaps it in when it is complete, so a failed or interrupted update leaves the old lists. The database is never held while waiting for the network.
     *  Got: the kinds that are already here from a first loading that was cut off. */
    void update(TvDb.Service s, Progress p, String got) throws Problem {
        SQLiteDatabase d = db.getWritableDatabase();
        String row = row(d, s.id);
        login(s);
        int[] old = new int[3];
        try (Cursor c = d.rawQuery("SELECT kind,COUNT(*) FROM item WHERE service=? GROUP BY kind", new String[]{"" + s.id})) { while (c.moveToNext()) old[c.getInt(0)] = c.getInt(1); }
        boolean[] keep = new boolean[3];
        Set<Integer> off = new HashSet<>(), on = new HashSet<>();          // languages left out stay out, also in new categories
        for (TvDb.Cat c : db.cats()) if (c.service == s.id && c.lang > 0) (c.hidden ? off : on).add(c.lang);
        off.removeAll(on);
        clean(d);
        Writer w = new Writer(d, s.id);
        try {
            if (s.xtream()) {
                String[][] parts = {{"get_live_categories", "get_live_streams", "Channels"}, {"get_vod_categories", "get_vod_streams", "Movies"}, {"get_series_categories", "get_series", "Shows"}};
                int failed = 0;
                IOException why = null;
                final Portal portal = s.portal() ? new Portal(this, s) : null;
                if (portal != null) got = "";                        // shows can lie among its films
                for (byte k = 0; k < 3; k++) {
                    p.at(parts[k][2]);
                    if (got.indexOf('0' + k) >= 0 && old[k] > 0) { keep[k] = true; p.count(old[k]); continue; }
                    final byte kind = k;
                    boolean half = false;
                    try {
                        if (portal != null) portal.cats(kind, w);
                        else rows(api(s, parts[k][0]), WANT_CAT, r -> w.cat(kind, r.get("category_id"), r.get("category_name")));
                    } catch (IOException e) {                          // the titles still load, with the categories known from before
                        for (TvDb.Cat c : db.cats()) if (c.service == s.id && c.kind == k) w.known(c);
                    }
                    try {
                        final int from = w.count;
                        if (portal != null) { if (!portal.list(kind, w, () -> p.count(w.count - from))) throw new java.io.EOFException("some pages never came"); }
                        else rows(api(s, parts[k][1]), WANT, r -> { w.item(kind, r); p.count(w.count - from); }, turn -> p.say("The connection was cut, trying again (" + turn + " of 3)"));
                    } catch (IOException e) {
                        Tv.log(parts[k][2] + " cut after " + w.n[k], e);
                        why = e;
                        int came = w.n[k];
                        String what = parts[k][2].toLowerCase(java.util.Locale.ROOT), cause = cause(e, what);
                        if (came == 0) {
                            failed++;
                            keep[k] = true;
                            p.failed(cause + (old[k] > 0 ? " The ones from before are still there." : " Update again later."), old[k] > 0 ? "Kept as before" : "Not loaded");
                        } else {                                      // what came is new, the rest stays as it was
                            half = true;
                            if (old[k] > 0) w.fill(k, db.cats());
                            p.failed(cause + " " + Status.number(came) + " came in" + (old[k] > 0 ? " and are updated, the others are as before." : ". Update again for the rest."), Status.number(came) + (old[k] > 0 ? " updated" : " so far"));
                        }
                    }
                    if (w.n[k] == 0 && old[k] > 0 && !keep[k]) {      // a server in trouble answers with an empty list
                        keep[k] = true;
                        p.failed("Your service sent no " + parts[k][2].toLowerCase(java.util.Locale.ROOT) + " this time, so the ones from before are kept.", "Kept as before");
                    }
                    if (keep[k] || w.n[k] == 0) continue;
                    if (!half) p.say("Saving " + Status.number(w.n[k]) + " " + parts[k][2].toLowerCase(java.util.Locale.ROOT));
                    w.flush();
                    put(d, w, s, row, k, off);
                    keep[k] = true;
                    if (half) p.partly(); else p.saved(k);
                }
                if (failed == 3 || w.count == 0 && got.isEmpty()) throw new Problem("server", why == null ? "Your service answered, but its lists are empty." : "Your service did not send its lists. Try again in a while.");
            } else if (s.jellyfin()) {
                own(s, w, p, got, old, keep, row, off);
            } else if (s.folder()) {
                p.at("Films");
                if (HomeFilms.asks(s)) own(s, w, p, got, old, keep, row, off); else HomeFilms.list(s, w, p);
            } else {
                p.at("Playlist");
                try {
                    playlist(s, w, p);
                    if (!Http.wanted.isEmpty()) db.info("wanted", Http.wantedText());
                } catch (IOException e) {
                    if (w.count == 0 || w.count < old[0] + old[1] + old[2]) throw e;
                }
                if (w.count == 0) throw new Problem("server", "No channels in that link. Check that it opens a playlist (M3U).");
            }
            if (!s.tells()) p.say("Saving " + Status.number(w.count) + " titles");
            w.flush();
            for (byte k = 0; k < 3; k++) if (!keep[k]) put(d, w, s, row, k, off);
            s.updated = System.currentTimeMillis();
            for (TvDb.Service x : db.services()) if (x.id == s.id) { s.name = x.name; s.guide = x.guide; s.more = x.more; }      // may have been changed meanwhile
            db.keep(s);
        } catch (IOException e) {
            if (s.jellyfin() || s.folder()) throw Jellyfin.problem(e, s.server);
            throw new Problem("server", "No answer from " + Store.host(Ways.now(s)) + ". Check the address and your Wi-Fi.");
        } finally {
            w.close();
            clean(d);
        }
    }

    /** The user's own server. What it answers counts, also when it is nothing; only a kind that was cut off stays as it was. */
    private void own(TvDb.Service s, Writer w, Progress p, String got, int[] old, boolean[] keep, String row, Set<Integer> off) throws IOException, Problem {
        final boolean home = s.library();                            // films and shows in one step, and what was watched is in the records
        final TvDb.Service all = home ? HomeFilms.whole(s) : s;
        List<Jellyfin.Shelf> shelves = Jellyfin.shelves(all);
        List<Jellyfin.Place> places = new ArrayList<>();
        String[] names = {"Channels", "Movies", "Shows"};
        IOException why = null;
        int failed = 0;
        for (byte k = 0; k < 3; k++) {
            if (home && k == Item.LIVE) continue;
            if (!home) p.at(names[k]);
            if (got.indexOf('0' + k) >= 0 && old[k] > 0) { keep[k] = true; p.count(old[k]); continue; }
            try { Jellyfin.list(all, shelves, k, w, p, home ? null : places); } catch (IOException e) {
                Tv.log(names[k] + " cut after " + w.n[k], e);
                why = e;
                failed++;
                w.drop(k);
                keep[k] = true;
                p.failed(cause(e, names[k].toLowerCase(java.util.Locale.ROOT)).replace("Your service", "Your server") + (old[k] > 0 ? " The ones from before are still there." : " Update again later."), old[k] > 0 ? "Kept as before" : "Not loaded");
                continue;
            }
            if (w.n[k] > 0) p.say("Saving " + Status.number(w.n[k]) + " " + names[k].toLowerCase(java.util.Locale.ROOT));
            w.flush();
            put(db.getWritableDatabase(), w, s, row, k, off);
            keep[k] = true;
            p.saved(k);
        }
        if (failed == (home ? 2 : 3)) throw why;
        if (w.count == 0 && failed == 0 && got.isEmpty()) throw new Problem("server", home ? HomeFilms.NONE : "Your server answered, but there are no films, shows or channels for " + s.user + ".");
        if (home) db.unsaid(s.id); else marks.films(s, places);
    }
    /** What was watched, also on other devices; set by the app. */
    volatile Marks marks;

    private void put(SQLiteDatabase d, Writer w, TvDb.Service s, String row, byte k, Set<Integer> off) throws Problem {
        synchronized (db.lists) {
            d.beginTransactionNonExclusive();
            try {
                if (!row.equals(row(d, s.id)) || !w.swap(k, off)) throw new Problem("server", "This service was changed while its lists were loading. Update it again.");
                d.setTransactionSuccessful();
            } finally {
                d.endTransaction();
            }
        }
    }

    /** What went wrong, in words for the viewer. */
    private static String cause(IOException e, String what) {
        if (e instanceof Http.Refused && ((Http.Refused) e).code > 0) return "Your service answered with error " + ((Http.Refused) e).code + " when asked for its " + what + ".";
        if (e instanceof java.net.SocketTimeoutException) return "Your service stopped answering while sending its " + what + ".";
        if (e instanceof java.net.UnknownHostException || e instanceof java.net.ConnectException) return "Your service could not be reached for its " + what + ".";
        if ("not a list".equals(e.getMessage())) return "Your service did not send a list of " + what + ".";
        return "Your service cut the connection while sending its " + what + ".";
    }

    /** What is being fetched waits under the service's number below zero. Only one update runs at a time. */
    static void clean(SQLiteDatabase d) { for (String t : new String[]{"item", "part"}) d.delete(t, "service<0", null); }

    private static String row(SQLiteDatabase d, int id) {
        try (Cursor c = d.rawQuery("SELECT kind,server,user,pass FROM service WHERE id=?", new String[]{"" + id})) { return c.moveToNext() ? c.getString(0) + "\n" + c.getString(1) + "\n" + c.getString(2) + "\n" + c.getString(3) : ""; }
    }

    private static final Set<String> WANT_CAT = set("category_id", "category_name"),
            WANT = set("num", "name", "title", "stream_id", "series_id", "stream_icon", "cover", "rating", "added", "last_modified", "category_id", "container_extension",
                    "tv_archive", "tv_archive_duration", "epg_channel_id", "direct_source", "is_adult", "plot", "cast", "genre", "director", "releaseDate", "release_date", "year", "tmdb", "tmdb_id");
    private static Set<String> set(String... s) { return new HashSet<>(java.util.Arrays.asList(s)); }

    interface Row { void on(Map<String, String> r); }

    /** Reads a long list one entry at a time. Some servers send an object of entries instead of a list, or numbers as words. */
    static void rows(String url, Set<String> want, Row on) throws IOException { rows(Http.open(url, 90000), want, on); }
    private static void rows(String url, Set<String> want, Row on, Http.Again again) throws IOException { rows(Http.whole(url, 90000, true, again), want, on); }
    private static void rows(InputStream in, Set<String> want, Row on) throws IOException {
        try (JsonReader r = new JsonReader(new InputStreamReader(new BufferedInputStream(in, 65536), StandardCharsets.UTF_8))) {
            r.setLenient(true);
            Map<String, String> m = new HashMap<>();
            JsonToken t = r.peek();
            if (t == JsonToken.BEGIN_ARRAY) { r.beginArray(); while (r.hasNext()) one(r, want, on, m); }
            else if (t == JsonToken.BEGIN_OBJECT) { r.beginObject(); while (r.hasNext()) { if (r.nextName().equals("user_info")) throw new IOException("not a list"); one(r, want, on, m); } }
            else throw new IOException("not a list");
        } catch (IllegalStateException | NumberFormatException e) {
            throw new IOException(e);
        }
    }

    private static void one(JsonReader r, Set<String> want, Row on, Map<String, String> m) throws IOException {
        if (r.peek() != JsonToken.BEGIN_OBJECT) { r.skipValue(); return; }
        m.clear();
        r.beginObject();
        while (r.hasNext()) {
            String n = r.nextName();
            JsonToken t = r.peek();
            if (want.contains(n) && (t == JsonToken.STRING || t == JsonToken.NUMBER)) m.put(n, r.nextString());
            else if (want.contains(n) && t == JsonToken.BOOLEAN) m.put(n, r.nextBoolean() ? "1" : "0");
            else r.skipValue();
        }
        r.endObject();
        on.on(m);
    }

    static final class Writer {
        final int service;
        final SQLiteDatabase d;
        final SQLiteStatement item, cat, part;
        final Map<String, int[]> cats = new LinkedHashMap<>();       // lang, genres, adult, count, quality, subtitles
        private final Map<String, String> names = new HashMap<>();
        private final List<Object[]> waiting = new ArrayList<>(), parts = new ArrayList<>();
        final int[] n = new int[3];
        int count;
        /** The age that the next title is for, where the service says so. */
        Integer age;
        /** TMDB's number for it, where the service says so. */
        Integer work;
        /** The other folders it lies in, see Jellyfin.also. */
        String also;

        Writer(SQLiteDatabase d, int service) {
            this.d = d; this.service = service;
            item = d.compileStatement("INSERT INTO item(service,kind,xid,name,cat,icon,year,rating,added,lang,quality,adult,num,archive,epg,genres,ext,url,about,extra,season,tag,age,work,cats) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)");
            cat = d.compileStatement("INSERT OR REPLACE INTO cat(service,kind,id,name,lang,genres,adult,hidden,ord,n) VALUES(?,?,?,?,?,?,?,?,?,?)");
            part = d.compileStatement("INSERT INTO part(service,show,season,num,id,title,url) VALUES(?,?,?,?,?,?,?)");
        }

        void close() { item.close(); cat.close(); part.close(); }

        void cat(byte kind, String id, String name) {
            if (id == null || name == null || cats.containsKey(kind + ":" + id)) return;
            names.put(kind + ":" + id, Titles.category(name));
            cats.put(kind + ":" + id, new int[]{Titles.language(name), Titles.genres(Titles.category(name)), Titles.adult(name) ? 1 : 0, 0, kind == Item.LIVE ? 0 : Titles.read(name, true).quality, name.toUpperCase(java.util.Locale.ROOT).contains("VOST") ? Titles.SUBS : 0});
        }

        /** What came of one kind was cut off, and is not wanted. */
        void drop(byte kind) { flush(); d.delete("item", "service=? AND kind=?", new String[]{"" + -service, "" + kind}); count -= n[kind]; n[kind] = 0; for (Map.Entry<String, int[]> e : cats.entrySet()) if (e.getKey().charAt(0) - '0' == kind) e.getValue()[3] = 0; }

        void known(TvDb.Cat c) {
            if (cats.containsKey(c.kind + ":" + c.id)) return;
            names.put(c.kind + ":" + c.id, c.name);
            cats.put(c.kind + ":" + c.id, new int[]{c.lang, c.genres, c.adult ? 1 : 0, 0, 0, 0});
        }

        void item(byte kind, Map<String, String> r) {
            String id = kind == Item.SERIES ? r.get("series_id") : r.get("stream_id"), raw = r.get("name");
            if (raw == null || raw.trim().isEmpty()) raw = r.get("title");
            if (id == null || raw == null || raw.trim().isEmpty() || raw.matches("[#=\\-*\\s].*[#=*]{2,}\\s*$")) return;      // "##### SPORT #####" is a heading, not a channel
            Titles.Name n = Titles.safe(raw, kind);
            if (n.year == 0 && kind != Item.LIVE) {
                String y = r.get("year"); if (y == null || y.length() < 4) y = r.get("releaseDate"); if (y == null || y.length() < 4) y = r.get("release_date");
                if (y != null && y.length() >= 4) { n.year = (int) number(y.substring(0, 4)); n.extra |= Titles.GUESS; }
            }
            String about = about(r.get("plot"), r.get("cast"), r.get("director"));
            long tmdb = number(r.get("tmdb") != null ? r.get("tmdb") : r.get("tmdb_id"));
            work = kind != Item.LIVE && tmdb > 0 && tmdb < Integer.MAX_VALUE ? (int) tmdb : null;
            String added = r.get("added") != null ? r.get("added") : r.get("last_modified");
            put(kind, id, n, r.get("category_id"), kind == Item.SERIES ? r.get("cover") : r.get("stream_icon"), decimal(r.get("rating")), number(added), "1".equals(r.get("is_adult")), (int) number(r.get("num")),
                    number(r.get("tv_archive")) > 0 ? Math.max(1, (int) number(r.get("tv_archive_duration"))) : 0, r.get("epg_channel_id"), r.get("genre"), r.get("container_extension"), r.get("direct_source"), about);
        }

        void put(byte kind, String id, Titles.Name n, String catId, String icon, float rating, long added, boolean adult, int num, int archive, String epg, String genre, String ext, String url, String about) {
            int[] c = cats.get(kind + ":" + catId);
            if (c != null) c[3]++;
            int g = (c == null ? 0 : c[1]) | (genre == null ? 0 : Titles.genres(genre));
            waiting.add(new Object[]{-service, kind, id, n.title, some(catId), some(icon), n.year, Math.min(10, rating), Math.min(Integer.MAX_VALUE, added), n.lang > 0 ? n.lang : c == null ? 0 : c[0],
                    n.quality > 0 || c == null ? n.quality : c[4], adult || c != null && c[2] == 1 ? 1 : 0, num, archive, epg == null ? null : some(epg.trim().toLowerCase(java.util.Locale.ROOT)), g, some(ext), some(url), some(about),
                    n.extra | (c == null ? 0 : c[5]), n.season, n.tag, age, work, also});
            age = null;
            work = null;
            also = null;
            this.n[kind]++;
            count++;
            if (waiting.size() >= 500) flush();
        }

        /** Adds what was there before and did not come this time. */
        void fill(byte kind, List<TvDb.Cat> before) {
            flush();
            for (TvDb.Cat c : before) if (c.service == service && c.kind == kind) known(c);
            String columns = "kind,xid,name,cat,icon,year,rating,added,lang,quality,adult,num,archive,epg,genres,ext,url,about,extra,season,tag,age,work,cats",
                    rest = " FROM item WHERE service=" + service + " AND kind=" + kind + " AND xid NOT IN (SELECT xid FROM item WHERE service=" + -service + " AND kind=" + kind + ")";
            try (Cursor c = d.rawQuery("SELECT cat,COUNT(*)" + rest + " GROUP BY cat", null)) {
                while (c.moveToNext()) { int[] x = cats.get(kind + ":" + c.getString(0)); if (x != null) x[3] += c.getInt(1); n[kind] += c.getInt(1); }
            }
            d.execSQL("INSERT INTO item(service," + columns + ") SELECT " + -service + "," + columns + rest);
        }

        void part(Object... row) { parts.add(row); if (parts.size() >= 500) flush(); }

        private static String some(String s) { return s == null || s.isEmpty() ? null : s; }

        void flush() { Sync.flush(d, item, waiting); Sync.flush(d, part, parts); }

        /** Puts what was fetched in the place of what was there. False when some of it is gone. */
        boolean swap(byte kind, Set<Integer> off) {
            Map<String, Boolean> hidden = new HashMap<>();
            try (Cursor c = d.rawQuery("SELECT id,hidden FROM cat WHERE service=? AND kind=?", new String[]{"" + service, "" + kind})) { while (c.moveToNext()) hidden.put(c.getString(0), c.getInt(1) == 1); }
            String[] which = {"" + service, "" + kind}, fresh = {"" + -service, "" + kind};
            ContentValues v = new ContentValues();
            v.put("service", service);
            // What was learned from a title's own page stays with it.
            String known = "SELECT xid FROM item WHERE service=" + service + " AND kind=" + kind + " AND age IS NOT NULL";
            if (kind != Item.LIVE && DatabaseUtils.longForQuery(d, "SELECT EXISTS(" + known + ")", null) > 0)
                d.execSQL("UPDATE item SET age=(SELECT o.age FROM item o WHERE o.service=" + service + " AND o.kind=" + kind + " AND o.xid=item.xid) WHERE service=" + -service + " AND kind=" + kind + " AND age IS NULL AND xid IN (" + known + ")");
            d.delete("item", "service=? AND kind=?", which);
            if (d.update("item", v, "service=? AND kind=?", fresh) != n[kind]) return false;
            if (kind == Item.SERIES) { d.delete("part", "service=?", new String[]{"" + service}); d.update("part", v, "service=?", new String[]{"" + -service}); }
            d.delete("cat", "service=? AND kind=?", which);
            int order = 0;
            for (Map.Entry<String, int[]> e : cats.entrySet()) {
                int[] c = e.getValue();
                if (e.getKey().charAt(0) - '0' != kind || c[3] == 0) continue;
                String id = e.getKey().substring(2);
                Boolean was = hidden.get(id);
                bind(cat, new Object[]{service, kind, id, names.get(e.getKey()), c[0], c[1], c[2], (was != null ? was : off.contains(c[0])) ? 1 : 0, order++, c[3]});
                cat.executeInsert();
            }
            return true;
        }
    }

    private static void bind(SQLiteStatement s, Object[] row) {
        for (int i = 0; i < row.length; i++) {
            Object o = row[i];
            if (o == null) s.bindNull(i + 1); else if (o instanceof byte[]) s.bindBlob(i + 1, (byte[]) o); else if (o instanceof Float) s.bindDouble(i + 1, (Float) o);
            else if (o instanceof Number) s.bindLong(i + 1, ((Number) o).longValue()); else s.bindString(i + 1, (String) o);
        }
    }

    /** Writes some rows in one short go: whoever else wants to save something never waits long. */
    private static void flush(SQLiteDatabase d, SQLiteStatement s, List<Object[]> rows) {
        if (rows.isEmpty()) return;
        d.beginTransactionNonExclusive();
        try {
            for (Object[] r : rows) { bind(s, r); s.executeInsert(); }
            d.setTransactionSuccessful();
        } finally {
            d.endTransaction();
        }
        rows.clear();
    }

    /** The story on the first line, the people on the second: a search looks for names only. */
    static String about(String plot, String cast, String director) {
        String a = plot == null ? "" : clip(plot, 260).replace('\n', ' ').trim(), b = join(cast, director).replace('\n', ' ');
        return b.isEmpty() ? a : a + "\n" + b;
    }

    static String clip(String s, int n) { return s == null ? null : s.length() <= n ? s : s.substring(0, n); }
    static String join(String... parts) {
        StringBuilder b = new StringBuilder();
        for (String s : parts) if (s != null && !s.trim().isEmpty()) b.append(b.length() > 0 ? ". " : "").append(s.trim());
        return b.toString();
    }

    // ---------------------------------------------------------------- playlists

    private static final Pattern ATTR = Pattern.compile("([a-zA-Z0-9_-]+)=(?:\"([^\"]*)\"|'([^']*)')"), BARE = Pattern.compile("([a-zA-Z0-9_-]+)=([^\\s\"']+)()");
    private static String value(Matcher m) { return m.group(2) != null ? m.group(2) : m.group(3); }

    private void playlist(TvDb.Service s, Writer w, Progress p) throws IOException {
        Map<String, String> shows = new HashMap<>();
        try (BufferedReader r = s.link() ? new BufferedReader(new java.io.StringReader(s.server)) : new BufferedReader(new InputStreamReader(Http.whole(s.server, 90000, false, turn -> p.say("The connection was cut, trying again (" + turn + " of 3)")), StandardCharsets.UTF_8), 65536)) {
            Map<String, String> a = new HashMap<>();
            String name = null, group = null, agent = null, from = null;
            int n = 0;
            for (String l; (l = r.readLine()) != null; ) {
                l = l.trim();
                if (l.startsWith("\ufeff")) l = l.substring(1);
                if (l.startsWith("#EXTM3U")) {
                    Matcher m = ATTR.matcher(l);
                    while (m.find()) if (m.group(1).toLowerCase(java.util.Locale.ROOT).matches("url-tvg|x-tvg-url|tvg-url") && value(m).matches("\\s*[^,\\s].*")) s.foundGuide = value(m).split(",")[0].trim();
                } else if (l.startsWith("#EXT-X-TARGETDURATION") && w.count == 0) {
                    return;                                           // the pieces of one stream, not a list of channels
                } else if (l.startsWith("#EXTINF")) {
                    a.clear();
                    Matcher m = ATTR.matcher(l);
                    int end = 0;
                    while (m.find()) { a.put(m.group(1).toLowerCase(java.util.Locale.ROOT), value(m)); end = m.end(); }
                    int c = l.indexOf(',', end);
                    if (end == 0 && c > 0) for (m = BARE.matcher(l.substring(0, c)); m.find(); ) a.put(m.group(1).toLowerCase(java.util.Locale.ROOT), m.group(2));
                    name = c < 0 ? "" : l.substring(c + 1).trim();
                    if (name.isEmpty()) name = a.get("tvg-name");
                    if (a.get("group-title") != null) group = a.get("group-title");
                } else if (l.regionMatches(true, 0, "#EXTVLCOPT:http-user-agent=", 0, 27)) {
                    agent = l.substring(27);
                } else if (l.regionMatches(true, 0, "#EXTVLCOPT:http-referrer=", 0, 25)) {
                    from = l.substring(25);
                } else if (l.startsWith("#EXTGRP:")) {
                    group = l.substring(8).trim();
                } else if (!l.isEmpty() && !l.startsWith("#") && (name != null || l.matches("(?i)(https?|rtmps?|rtsp|udp|rtp|mms)://\\S.*"))) {
                    String key = Integer.toHexString(l.hashCode());
                    int bar = l.indexOf('|');                         // "address|User-Agent=...": the rest is not part of the address
                    if (bar > 0) {
                        for (String o : l.substring(bar + 1).split("&")) {
                            int is = o.indexOf('=');
                            String k = is < 0 ? "" : o.substring(0, is).trim(), v = is < 0 ? "" : android.net.Uri.decode(o.substring(is + 1));
                            if (k.equalsIgnoreCase("User-Agent")) agent = v; else if (k.equalsIgnoreCase("Referer")) from = v;
                        }
                        l = l.substring(0, bar).trim();
                    }
                    if (agent != null || from != null) { Http.want(l, agent, from); agent = from = null; }
                    if (name == null || name.isEmpty()) { String u = android.net.Uri.decode(l.replaceAll("[?#].*$", "").replaceAll("/+$", "")); name = u.substring(u.lastIndexOf('/') + 1).replaceAll("(.)\\.\\w{2,4}$", "$1"); a.clear(); }
                    String path = l.replaceAll("[?#].*$", "").toLowerCase(java.util.Locale.ROOT);
                    Matcher ep = Titles.EPISODE.matcher(name);
                    boolean file = path.matches(".*\\.(mkv|mp4|avi|mov|m4v|webm|wmv|flv)$") || path.contains("/movie/") || path.contains("/series/");
                    if (a.get("tvg-type") != null && s.link()) file = a.get("tvg-type").equals("movie");       // seen when it was added
                    byte kind = !file ? Item.LIVE : ep.matches() && !ep.group(1).trim().isEmpty() ? Item.SERIES : Item.MOVIE;
                    String cat = group == null || group.isEmpty() ? "Other" : group;
                    w.cat(kind, cat, cat);
                    n++;
                    p.count(n);
                    String icon = a.get("tvg-logo");
                    if (kind == Item.SERIES) {
                        Titles.Name t = Titles.title(ep.group(1), true);
                        String plain = Titles.same(t.title), which = plain + "/" + (t.lang > 0 ? t.lang : Titles.language(cat)) + "/" + t.quality + "/" + t.extra, id = shows.get(which);
                        if (id == null) {                             // each language is a show of its own; the first one keeps the plain name
                            shows.put(which, id = shows.containsValue(plain) ? which : plain);
                            w.put(kind, id, t, cat, icon, 0, 0, false, n, 0, null, null, null, null, null);
                        }
                        String se = ep.group(2) != null ? ep.group(2) : ep.group(4), no = ep.group(3) != null ? ep.group(3) : ep.group(5);
                        w.part(-w.service, id, number(se), number(no), key, ep.group(6) == null ? "" : ep.group(6), l);
                    } else {
                        int days = (int) number(a.get("catchup-days") != null ? a.get("catchup-days") : a.get("tvg-rec"));
                        w.put(kind, key, kind == Item.LIVE ? Titles.read(name, true) : Titles.title(name, false), cat, icon, 0, 0, false, a.get("tvg-chno") != null ? (int) number(a.get("tvg-chno")) : n,
                                a.get("catchup-source") != null || days > 0 ? Math.max(1, days) : 0, a.get("tvg-id"), null, a.get("catchup-source"), l, null);
                    }
                    name = null;
                    group = null;
                }
            }
        }
    }

    // ---------------------------------------------------------------- guide

    static String guideUrl(TvDb.Service s) {
        if (!s.guide.isEmpty()) return s.guide;
        if (s.jellyfin()) return s.server + "/LiveTv/Programs";
        if (s.link() || s.folder()) return "";
        if (s.portal()) return s.server + "/portal.php";
        if (s.xtream()) return s.server + "/xmltv.php?username=" + Http.enc(s.user) + "&password=" + Http.enc(s.pass);
        return s.foundGuide;
    }

    /** Reads the whole guide, keeping only the user's channels and a few days. Returns how many programmes were kept. */
    int guide(TvDb.Service s, int daysBack, int daysOn) throws IOException { return guide(s, daysBack, daysOn, w -> { }); }
    int guide(TvDb.Service s, int daysBack, int daysOn, Progress p) throws IOException {
        String url = guideUrl(s);
        if (url.isEmpty()) return 0;
        Set<String> mine = new HashSet<>();
        try (Cursor c = db.getReadableDatabase().rawQuery("SELECT DISTINCT epg FROM item WHERE service=? AND kind=0 AND epg IS NOT NULL", new String[]{"" + s.id})) { while (c.moveToNext()) mine.add(c.getString(0)); }
        mine.addAll(db.chosen(s.sid));
        long now = System.currentTimeMillis(), from = now - daysBack * 86400000L, to = now + daysOn * 86400000L;
        SQLiteDatabase d = db.getWritableDatabase();
        d.delete("prog", "service<0", null);
        int n = 0, had = 0;
        boolean open = false;
        Map<String, Set<String>> names = new java.util.TreeMap<>();
        List<Object[]> rows = new ArrayList<>();
        SQLiteStatement st = d.compileStatement("INSERT INTO prog(service,epg,start,stop,title,text) VALUES(" + (-s.id) + ",?,?,?,?,?)");
        try {
            if (s.portal() && s.guide.isEmpty()) {
                final int[] k = {0};
                new Portal(this, s).guide((epg, start, stop, title, text) -> { rows.add(new Object[]{epg, start, stop, title, text}); p.count(++k[0]); if (rows.size() >= 1000) flush(d, st, rows); }, from, to);
                n = k[0];
            } else if (s.jellyfin() && s.guide.isEmpty()) {
                final int[] k = {0};
                if (!mine.isEmpty()) Jellyfin.guide(s, new ArrayList<>(mine), from, to, (epg, start, stop, title, text) -> { rows.add(new Object[]{epg, start, stop, title, text}); p.count(++k[0]); if (rows.size() >= 1000) flush(d, st, rows); });
                n = k[0];
            } else try (InputStream got = Http.whole(url, 120000, false, turn -> p.say("The connection was cut, trying again (" + turn + " of 3)"))) {
                InputStream in = Http.unpack(got);                    // some are packed twice
                XmlPullParser x = Xml.newPullParser();
                x.setFeature(XmlPullParser.FEATURE_PROCESS_NAMESPACES, false);
                try { x.setFeature("http://xmlpull.org/v1/doc/features.html#relaxed", true); } catch (XmlPullParserException ignored) { }      // "Tom & Jerry" is common
                x.setInput(in, null);
                String epg = null, title = null, text = null, called = null;
                long start = 0, stop = 0;
                for (int e = x.next(); e != XmlPullParser.END_DOCUMENT; e = x.next()) {
                    if (e == XmlPullParser.START_TAG) {
                        String t = x.getName();
                        if (t.equals("programme")) {
                            epg = x.getAttributeValue(null, "channel");
                            epg = epg == null ? "" : epg.trim().toLowerCase(java.util.Locale.ROOT);
                            start = time(x.getAttributeValue(null, "start"));
                            stop = time(x.getAttributeValue(null, "stop"));
                            title = text = null;
                            if (!mine.contains(epg) || start == 0 || start > to || (stop == 0 ? start < from : stop < from || stop <= start)) epg = null;
                        } else if (t.equals("channel")) {
                            called = x.getAttributeValue(null, "id");
                            called = called == null ? "" : clip(called.trim().toLowerCase(java.util.Locale.ROOT), 200);
                            if (called.isEmpty() || names.size() >= 60000) called = null; else if (!names.containsKey(called)) names.put(called, new java.util.LinkedHashSet<>());
                        } else if (called != null && epg == null && t.equals("display-name")) {
                            String name = words(x).trim().replace('\n', ' ');
                            if (!name.isEmpty() && names.get(called).size() < 4) names.get(called).add(clip(name, 100));
                        } else if (epg != null && title == null && t.equals("title")) title = words(x);
                        else if (epg != null && text == null && t.equals("desc")) text = clip(words(x), 400);
                    } else if (e == XmlPullParser.END_TAG && epg != null && "programme".equals(x.getName())) {
                        rows.add(new Object[]{epg, start, stop, title == null ? "" : title, text});
                        open |= stop == 0;
                        n++;
                        p.count(n);
                        epg = null;
                        if (rows.size() >= 1000) flush(d, st, rows);
                    }
                }
            } catch (XmlPullParserException e) {
                if (n == 0) throw new IOException("not a guide", e);     // a guide cut short is still worth having
            } catch (IOException e) {
                try (Cursor c = d.rawQuery("SELECT COUNT(*) FROM prog WHERE service=? AND stop>=?", new String[]{"" + s.id, "" + from})) { if (c.moveToNext()) had = c.getInt(0); }
                if (n == 0 || n < had) throw e;
            }
            p.say("Saving the TV guide");
            if (!names.isEmpty()) db.named(s.id, names);
            flush(d, st, rows);
            if (n == 0) return 0;
            // The end may be left out: then it lasts until the next one.
            if (open) d.execSQL("UPDATE prog SET stop=COALESCE((SELECT MIN(p.start) FROM prog p WHERE p.service=prog.service AND p.epg=prog.epg AND p.start>prog.start),start+3600000) WHERE service=? AND stop=0", new Object[]{-s.id});
            // A few channels at a time, so that nobody waits long to save something.
            List<String> all = new ArrayList<>();
            try (Cursor c = d.rawQuery("SELECT DISTINCT epg FROM prog WHERE service IN(?,?)", new String[]{"" + s.id, "" + -s.id})) { while (c.moveToNext()) all.add(c.getString(0)); }
            for (int i = 0; i < all.size(); ) {
                d.beginTransactionNonExclusive();
                try {
                    for (int k = 0; k < 40 && i < all.size(); k++, i++) {
                        d.delete("prog", "service=? AND epg=?", new String[]{"" + s.id, all.get(i)});
                        d.execSQL("UPDATE prog SET service=? WHERE service=? AND epg=?", new Object[]{s.id, -s.id, all.get(i)});
                    }
                    d.setTransactionSuccessful();
                } finally {
                    d.endTransaction();
                }
            }
            return n;
        } finally {
            st.close();
            d.delete("prog", "service<0", null);
        }
    }

    private static String words(XmlPullParser x) throws IOException, XmlPullParserException {
        return x.next() == XmlPullParser.TEXT ? x.getText().trim() : "";
    }

    /** "20261225204500 +0100" */
    static long time(String s) {
        if (s == null) return 0;
        s = s.trim().replace(":", "");
        if (s.length() < 12) return 0;
        try {
            java.util.Calendar c = java.util.Calendar.getInstance(java.util.TimeZone.getTimeZone("UTC"));
            c.clear();
            c.set(Integer.parseInt(s.substring(0, 4)), Integer.parseInt(s.substring(4, 6)) - 1, Integer.parseInt(s.substring(6, 8)), Integer.parseInt(s.substring(8, 10)), Integer.parseInt(s.substring(10, 12)),
                    s.length() >= 14 && Character.isDigit(s.charAt(12)) ? Integer.parseInt(s.substring(12, 14)) : 0);
            long t = c.getTimeInMillis();
            int z = Math.max(s.lastIndexOf('+'), s.lastIndexOf('-'));
            if (z >= 8 && s.length() >= z + 5) t -= (s.charAt(z) == '-' ? -1 : 1) * (Integer.parseInt(s.substring(z + 1, z + 3)) * 60L + Integer.parseInt(s.substring(z + 3, z + 5))) * 60000L;
            return t;
        } catch (NumberFormatException e) {
            return 0;
        }
    }

    /** One channel's programmes, for services without a full guide. */
    void guideOf(TvDb.Service s, Item t) throws IOException, JSONException {
        if (!s.xtream()) return;
        if (s.portal()) { pages(s, t, new Portal(this, s).guideOf(t)); return; }
        JSONArray l = null;
        try { l = new JSONObject(text(s, "get_simple_data_table&stream_id=" + Http.enc(t.xid))).optJSONArray("epg_listings"); } catch (IOException | JSONException ignored) { }
        if (l == null || l.length() == 0) l = new JSONObject(text(s, "get_short_epg&limit=12&stream_id=" + Http.enc(t.xid))).optJSONArray("epg_listings");
        if (l == null || l.length() == 0) return;
        SQLiteDatabase d = db.getWritableDatabase();
        d.beginTransactionNonExclusive();
        try {
            d.delete("prog", "service=? AND epg=?", new String[]{"" + s.id, "#" + t.xid});
            for (int i = 0; i < l.length(); i++) {
                JSONObject o = l.optJSONObject(i);
                if (o == null) continue;
                long start = stamp(s, o, "start_timestamp", "start"), stop = stamp(s, o, "stop_timestamp", "end");
                if (start == 0 || stop <= start) continue;
                d.execSQL("INSERT INTO prog(service,epg,start,stop,title,text) VALUES(?,?,?,?,?,?)", new Object[]{s.id, "#" + t.xid, start, stop,
                        o.isNull("title") ? "" : b64(o.optString("title")), o.isNull("description") ? "" : clip(b64(o.optString("description")), 400)});
            }
            d.setTransactionSuccessful();
        } finally {
            d.endTransaction();
        }
    }

    /** What a portal knows of one channel goes where its guide already is. */
    private void pages(TvDb.Service s, Item t, List<Object[]> l) {
        if (l.isEmpty()) return;
        String epg = t.epg == null || t.chosen ? "#" + t.xid : t.epg;
        SQLiteDatabase d = db.getWritableDatabase();
        d.beginTransactionNonExclusive();
        try {
            d.delete("prog", "service=? AND epg=? AND start<=?", new String[]{"" + s.id, epg, "" + l.get(l.size() - 1)[1]});
            for (Object[] p : l) d.execSQL("INSERT INTO prog(service,epg,start,stop,title,text) VALUES(?,?,?,?,?,?)", new Object[]{s.id, epg, p[1], p[2], p[3], p[4]});
            d.setTransactionSuccessful();
        } finally { d.endTransaction(); }
    }

    private static String b64(String s) {
        try {
            String t = new String(android.util.Base64.decode(s, android.util.Base64.DEFAULT), StandardCharsets.UTF_8);
            return t.indexOf('\ufffd') >= 0 ? s : t;                   // plain words that only look packed
        } catch (IllegalArgumentException e) { return s; }
    }

    /** In seconds, or else as "2026-12-25 20:45:00" on the server's clock. */
    private static long stamp(TvDb.Service s, JSONObject o, String seconds, String words) {
        long t = number(o.optString(seconds)) * 1000;
        if (t > 0) return t;
        t = time(o.optString(words).replaceAll("\\D", ""));
        return t == 0 ? 0 : t - (s.zone.isEmpty() ? java.util.TimeZone.getDefault() : java.util.TimeZone.getTimeZone(s.zone)).getOffset(t);
    }

    // ---------------------------------------------------------------- one movie or show

    /** Up to six hours, but nothing from before the show last changed. */
    private static long age(Item t) { return Math.max(600000L, Math.min(6 * 3600000L, System.currentTimeMillis() - t.added * 1000L)); }

    /** The episodes of a show that nobody opened: read, but not kept. */
    JSONObject series(TvDb.Service s, Item t) throws IOException, JSONException {
        final TvDb.Service one = HomeFilms.as(s);
        String had = db.info(HomeFilms.card(one, t), age(t));
        if (s.speaks()) return had != null ? new JSONObject(had) : Jellyfin.info(one, t);
        if (s.portal()) { String[] m = db.more(t.id); return had != null ? new JSONObject(had) : new Portal(this, s).info(t, m[2], m[3]); }
        JSONObject o = new JSONObject(had != null ? had : text(s, "get_series_info&series_id=" + Http.enc(t.xid)));
        if (o.has("user_info") && !o.has("episodes")) throw new IOException("not the episodes");
        return o;
    }

    JSONObject info(TvDb.Service s, Item t) throws IOException, JSONException {
        final TvDb.Service one = HomeFilms.as(s);
        String key = HomeFilms.card(one, t), had = db.info(key, s.speaks() ? t.kind == Item.SERIES ? 60000 : 86400000L : t.kind == Item.SERIES ? age(t) : 30 * 86400000L);
        if (had != null) return new JSONObject(had);
        if (!s.tells()) return new JSONObject();
        try {
            if (s.speaks()) {
                JSONObject o = Jellyfin.info(one, t);
                String all = o.toString();
                if (all.length() < 600000) db.info(key, all);
                if (t.kind == Item.SERIES && s.jellyfin()) marks.show(s, t, o);
                return o;
            }
            if (s.portal()) {
                String[] m = db.more(t.id);
                JSONObject o = new Portal(this, s).info(t, m[2], m[3]);
                if (t.kind == Item.SERIES) db.info(key, o.toString());
                return o;
            }
            String got = text(s, t.kind == Item.SERIES ? "get_series_info&series_id=" + Http.enc(t.xid) : "get_vod_info&vod_id=" + Http.enc(t.xid));
            JSONObject o = new JSONObject(got);
            if (o.has("user_info") && !o.has("info")) throw new IOException("not the details");
            JSONObject about = o.optJSONObject("info");
            if (about != null) for (String k : new String[]{"mpaa_rating", "mpaa", "age"}) { Integer a = about.isNull(k) ? null : Ages.of(about.optString(k)); if (a != null) { db.age(t, a); break; } }
            if (got.length() < 600000) db.info(key, got);              // a larger row cannot be read back
            return o;
        } catch (IOException | JSONException e) {
            if (s.library() && e instanceof Http.Refused && ((Http.Refused) e).code < 500) throw e;      // not for this person any more
            had = db.info(key, Long.MAX_VALUE / 2);
            if (had != null) return new JSONObject(had);
            throw e;
        }
    }

    // ---------------------------------------------------------------- where things play

    static String play(TvDb.Service s, Item t, String ext, String url, boolean hls) {
        if (s.speaks()) return HomeFilms.by(s, Jellyfin.base(s) + "/Videos/" + Jellyfin.film(s, t.xid) + "/stream?static=true" + (Jellyfin.file(s, t.xid).isEmpty() ? "" : "&mediaSourceId=" + Jellyfin.file(s, t.xid)));      // Playing asks for the real one
        if (s.folder()) return s.server + url;
        if (!s.xtream()) return url;
        if (s.portal()) return Portal.play(s, t, url);
        if (url != null && url.startsWith("http")) return url;
        String who = "/" + Http.enc(s.user) + "/" + Http.enc(s.pass) + "/" + t.xid;
        if (t.kind == Item.LIVE) return s.server + "/live" + who + (hls || s.hls ? ".m3u8" : ".ts");
        return s.server + "/movie" + who + "." + (ext == null || ext.isEmpty() ? "mp4" : ext);
    }

    static String episode(TvDb.Service s, String id, String ext) {
        if (s.speaks()) return HomeFilms.by(s, Jellyfin.base(s) + "/Videos/" + id + "/stream?static=true");
        if (s.portal()) return Portal.episode(s, id, ext);
        return s.server + "/series/" + Http.enc(s.user) + "/" + Http.enc(s.pass) + "/" + id + "." + (ext == null || ext.isEmpty() ? "mp4" : ext);
    }

    /** A programme that already started or ended, from the service's own archive. The clock is the server's. */
    static String past(TvDb.Service s, Item t, String source, String url, long start, long stop, boolean other) {
        if (s.portal()) return Portal.past(s, t, url, start, stop, other);
        long minutes = Math.max(1, (stop - start + 59999) / 60000);
        if (!s.xtream()) {
            if (source == null || source.isEmpty()) return url + (url.contains("?") ? "&" : "?") + "utc=" + start / 1000 + "&lutc=" + System.currentTimeMillis() / 1000;
            String v = source.replace("${start}", "" + start / 1000).replace("{utc}", "" + start / 1000).replace("${end}", "" + stop / 1000).replace("{utcend}", "" + stop / 1000).replace("${timestamp}", "" + System.currentTimeMillis() / 1000)
                    .replace("{lutc}", "" + System.currentTimeMillis() / 1000).replace("{duration}", "" + minutes * 60).replace("${duration}", "" + minutes * 60);
            return v.startsWith("http") ? v : url + v;
        }
        java.text.SimpleDateFormat f = new java.text.SimpleDateFormat("yyyy-MM-dd:HH-mm", java.util.Locale.US);
        f.setTimeZone(s.zone.isEmpty() ? java.util.TimeZone.getDefault() : java.util.TimeZone.getTimeZone(s.zone));
        String at = f.format(new java.util.Date(start));
        if (other) return s.server + "/streaming/timeshift.php?username=" + Http.enc(s.user) + "&password=" + Http.enc(s.pass) + "&stream=" + t.xid + "&start=" + at + "&duration=" + minutes;
        return s.server + "/timeshift/" + Http.enc(s.user) + "/" + Http.enc(s.pass) + "/" + minutes + "/" + at + "/" + t.xid + ".ts";
    }
}
