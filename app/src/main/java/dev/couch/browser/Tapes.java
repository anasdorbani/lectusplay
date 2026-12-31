package dev.couch.browser;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.IOException;
import java.util.ArrayList;
import java.util.List;

/** What LectusPlay Home records (docs/home.md, "Recordings"). Where no Home does it, the TV records itself: see Recorder. */
final class Tapes {
    /** Another time or channel for the same programme. */
    static final class Again { String sid = "", channel = "", name = ""; long start; }

    /** Something recorded, something planned, or the rule of a series. */
    static final class Tape {
        String id = "", rule = "", kind = "", state = "", will = "", title = "", sub = "", about = "", sid = "", channel = "", name = "", picture = "", head = "", words = "", item = "";
        boolean mine, keep, onlyNew, anyChannel, clash, seen;
        long start, stop, from, bytes;
        int season = -1, number = -1, seconds, missing, count;
        /** Minutes, or -1 for what the settings say. */
        int before = -1, after = -1;
        final List<String> others = new ArrayList<>();
        final List<Again> again = new ArrayList<>();
        boolean now() { return state.equals("now"); }
        boolean playable() { return !item.isEmpty(); }
    }

    static final class All {
        /** Whose view it is; -1 before anything was read. */
        int who = -1;
        final List<Tape> done = new ArrayList<>(), planned = new ArrayList<>(), series = new ArrayList<>();
        long used, limit, free;
        Tape planned(String id) { for (Tape t : planned) if (t.id.equals(id)) return t; return null; }
        Tape rule(String id) { for (Tape t : series) if (t.id.equals(id)) return t; return null; }
    }

    private final Tv tv;
    private volatile All all = new All();
    /** Changes with everything that happens to recordings; asked for again then. */
    volatile long mark;
    /** Told on the screen's thread when there is something else to show. */
    private final List<Runnable> watchers = new ArrayList<>();

    Tapes(Tv tv) { this.tv = tv; }

    /** Whether the Home of this TV records. It stays so while Home is away: then it says that, and nothing is recorded here in silence. */
    boolean on() { return tv.home.joined() && !tv.home.id().isEmpty() && tv.home.id().equals(tv.set("tapes", "")); }
    /** What is known for whoever sits here. */
    All all() {
        All a = all;
        if (!on()) return new All();
        if (a.who == tv.who()) return a;
        if (asked != tv.who()) { asked = tv.who(); tv.calmly(() -> { load(); return null; }, null); }     // somebody else sits here now
        return new All();
    }
    private volatile int asked = -1;

    /** Recorded in a minute, on a service whose screens are all taken. */
    static final class Need { String id = "", sid = "", words = ""; }
    private volatile List<Need> needs = new ArrayList<>();
    private final java.util.Set<String> said = new java.util.HashSet<>();
    void needs(JSONArray a) {
        List<Need> l = new ArrayList<>();
        for (int i = 0; a != null && i < a.length(); i++) {
            JSONObject o = a.optJSONObject(i);
            if (o == null || text(o, "words").isEmpty()) continue;
            Need n = new Need();
            n.id = text(o, "id"); n.sid = text(o, "sid"); n.words = text(o, "words");
            l.add(n);
        }
        boolean had = !needs.isEmpty();
        needs = l;
        if (had || !l.isEmpty()) tell();
    }
    /** What needs the service that plays something here, once; null when nothing does. */
    Need need(int service) {
        TvDb.Service s = tv.service(service);
        for (Need n : needs) if (s != null && !n.sid.isEmpty() && n.sid.equals(s.sid) && said.add(n.id)) return n;
        return null;
    }

    void watch(Runnable r) { watchers.add(r); }
    void unwatch(Runnable r) { watchers.remove(r); }
    private void tell() { tv.main.post(() -> { for (Runnable r : new ArrayList<>(watchers)) r.run(); }); }

    // ---------------------------------------------------------------- asking

    /** Who asks. A TV that belongs to one person may only name that one, so it names nobody; but somebody with limits is named there too, and then rather gets nothing than too much. */
    private volatile boolean alone;
    private boolean named() { return !alone || HomeFilms.limited.test(tv.who()); }
    private String path(String p) { return "/v1/recordings" + p + (named() ? "?userId=" + tv.who() : ""); }
    private JSONObject ask(String method, String p, JSONObject body) throws IOException {
        try { return tv.home.admin(method, path(p), body); }
        catch (Http.Refused e) {
            if (alone || e.code != 403 || !method.equals("GET")) throw e;
            alone = true;
            if (named()) throw e;
            return tv.home.admin(method, path(p), body);
        }
    }

    /** Reads it all again. Not on the screen's thread. */
    void load() throws IOException {
        if (!tv.home.joined()) return;
        int who = tv.who();
        String home = tv.home.id();
        JSONObject o;
        try { o = ask("GET", "", null); }
        catch (Http.Refused e) {
            if (e.code == 404) { boolean had = on(); tv.keep("tapes", ""); all = new All(); if (had) tell(); return; }
            throw e;
        }
        All a = new All();
        a.who = who;
        read(o.optJSONArray("recordings"), a.done);
        read(o.optJSONArray("planned"), a.planned);
        read(o.optJSONArray("series"), a.series);
        JSONObject s = o.optJSONObject("space");
        if (s != null) { a.used = s.optLong("used"); a.limit = s.optLong("limit"); a.free = Math.max(0, s.optLong("free") - s.optLong("spare")); }
        for (Tape t : a.done) t.seen = t.playable() && tv.db.any("SELECT 1 FROM watched WHERE who=? AND done=1 AND key LIKE ?", "" + who, "%:" + Jellyfin.brief(id(t)));
        all = a;
        if (!home.equals(tv.set("tapes", ""))) tv.keep("tapes", home);
        tell();
    }
    private static String id(Tape t) { return t.item.replace("-", ""); }

    /** Another number came with the news. */
    void changed(long now) {
        if (now == mark) return;
        mark = now;
        tv.calmly(() -> { load(); return null; }, null);
    }

    /** `then` gets null, or why it did not work as a sentence. */
    void look(java.util.function.Consumer<String> then) { tv.ask(() -> { load(); return null; }, (o, why) -> { if (then != null) then.accept(why == null ? null : says(why)); }); }

    interface Then { void on(JSONObject o, String why); }
    /** Changes something, and reads again what came of it. */
    void send(String method, String path, JSONObject body, Then then) {
        tv.ask(() -> {
            JSONObject o = ask(method, path, body);
            try { load(); } catch (IOException e) { Tv.log("recordings after a change", e); }
            return o;
        }, (o, why) -> then.on(o, why == null ? null : says(why)));
    }

    static String says(Exception e) {
        if (!(e instanceof Http.Refused)) return "LectusPlay Home cannot be reached";
        String w = "";
        try { w = new JSONObject(((Http.Refused) e).body).optString("why"); } catch (JSONException x) { Tv.log("an answer without a reason", x); }
        switch (w) {
            case "record": return "You may not record here";
            case "own": return "Somebody else asked for this one";
            case "channel": return "LectusPlay Home does not have this channel";
            case "over": return "This one is over, and the service does not keep it";
            case "room": return "There is no room left for it";
            case "folder": return "LectusPlay Home may not write to that folder";
            case "path": return "That is not there any more";
            default: return "That did not work";
        }
    }

    // ---------------------------------------------------------------- reading

    private static String text(JSONObject o, String k) { return o.isNull(k) ? "" : o.optString(k).trim(); }

    static void read(JSONArray a, List<Tape> to) {
        for (int i = 0; a != null && i < a.length(); i++) {
            JSONObject o = a.optJSONObject(i);
            if (o == null || text(o, "id").isEmpty()) continue;
            Tape t = new Tape();
            t.id = text(o, "id"); t.rule = text(o, "rule"); t.kind = text(o, "kind"); t.state = text(o, "state"); t.will = text(o, "will"); t.title = text(o, "title"); t.sub = text(o, "sub"); t.about = text(o, "about");
            t.sid = text(o, "sid"); t.channel = text(o, "channel"); t.name = text(o, "name"); t.picture = text(o, "picture"); t.head = text(o, "head"); t.words = text(o, "words"); t.item = text(o, "item");
            if (t.title.isEmpty()) t.title = t.name;
            t.mine = o.optBoolean("mine"); t.keep = o.optBoolean("keep"); t.onlyNew = o.optBoolean("only_new"); t.anyChannel = o.optBoolean("any_channel");
            t.start = o.optLong("start"); t.stop = o.optLong("stop"); t.from = o.optLong("from", t.start); t.bytes = o.optLong("bytes"); t.seconds = o.optInt("seconds"); t.missing = o.optInt("missing");
            t.season = o.optInt("season", -1); t.number = o.optInt("number", -1); t.before = o.optInt("before", -1); t.after = o.optInt("after", -1);
            t.count = o.optInt("keep");
            JSONObject c = o.optJSONObject("clash");
            t.clash = c != null;
            JSONArray l = c == null ? null : c.optJSONArray("others"), m = c == null ? null : c.optJSONArray("again");
            for (int n = 0; l != null && n < l.length(); n++) t.others.add(l.optString(n));
            for (int n = 0; m != null && n < m.length(); n++) {
                JSONObject x = m.optJSONObject(n);
                if (x == null || x.optLong("start") <= 0) continue;
                Again g = new Again();
                g.sid = text(x, "sid"); g.channel = text(x, "channel"); g.name = text(x, "name"); g.start = x.optLong("start");
                t.again.add(g);
            }
            to.add(t);
        }
    }

    // ---------------------------------------------------------------- the channels of this TV

    /** The version of a channel that Home can record, or null: one of a TV service that is on Home too. */
    Item able(Item channel) {
        if (channel == null || channel.kind != Item.LIVE || !on() || !tv.home.on(Records.SERVICE)) return null;
        for (Item v = channel; v != null; v = v.next) {
            TvDb.Service s = tv.service(v.service);
            if (s != null && !s.sid.isEmpty() && (s.xtream() || s.kind.equals("m3u"))) return v;
        }
        return null;
    }
    /** The channel something is recorded from, as whoever sits here has it; null when it is not in their list. */
    Item channel(Tape t) {
        for (TvDb.Service s : tv.services) if (s.sid.equals(t.sid)) {
            Item c = tv.catalog.get(s.id + ":" + Item.LIVE + ":" + t.channel);
            c = c == null ? null : tv.catalog.head(c);
            return c == null || !tv.ok(c) ? null : c;
        }
        return null;
    }
    private boolean of(Tape t, Item channel) {
        for (Item v = channel; v != null; v = v.next) if (v.xid.equals(t.channel)) { TvDb.Service s = tv.service(v.service); if (s != null && s.sid.equals(t.sid)) return true; }
        return false;
    }
    /** What is recorded or planned of this programme. */
    Tape at(Item channel, TvDb.Show s) {
        All a = all();
        for (Tape t : a.done) if (t.now() && t.start < s.stop && s.start < t.stop && of(t, channel)) return t;
        for (Tape t : a.planned) if (!t.will.equals("skip") && Math.abs(t.start - s.start) < 60000 && of(t, channel)) return t;
        return null;
    }
    /** What runs on this channel now. */
    Tape running(Item channel) { for (Tape t : all().done) if (t.now() && of(t, channel)) return t; return null; }
}
