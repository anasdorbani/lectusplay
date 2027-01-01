package dev.couch.browser;

import android.os.SystemClock;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.IOException;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Set;

/** Watching together (docs/home.md): the room this TV is in, who asks, and the clock of Home. {@link RoomPlay} keeps the player with it. */
final class Rooms {
    /** Where a room is. Another `step`: somebody moved in time, or it is another title. */
    static final class Place {
        long at, when;
        boolean runs;
        int step;
        long now(long now) { return runs ? at + Math.max(0, now - when) : at; }
    }
    static final class Along { String who, device, name, is; }
    static final class Room {
        String id, saidWho, saidWhat;
        JSONObject title;
        /** What the button shows. With it and a place that does not run, the room waits for those in `waits`. */
        boolean want;
        Place place = new Place();
        final List<String> waits = new ArrayList<>(), asked = new ArrayList<>();
        final List<Along> people = new ArrayList<>();
        int said;
        String key() { return title.optString("key"); }
        boolean has(String who) { for (Along a : people) if (a.who.equals(who)) return true; return asked.contains(who); }
    }
    static final class Ask { String room, from; JSONObject title; String id() { return "room:" + room; } }

    // ---------------------------------------------------------------- what a device does to stay with its room, as in apps/home/together/src/follow.rs

    static final int PLAY = 0, STAND = 1, JUMP = 2, WAIT = 3;
    static final class Me { long ms; int step; boolean plays, loads, speeds, fixing; long cost = 1000; }

    /** What to do, and how fast in hundredths or where to. */
    static long[] follow(Place r, Me m, long now) {
        long to = r.now(now), cost = r.runs ? Math.max(0, Math.min(5000, m.cost)) : 0;
        if (m.step != r.step) return new long[]{JUMP, to + cost};
        if (m.loads) return new long[]{WAIT, 0};
        long d = m.ms - to;                                         // more than 0: ahead of the others
        if (!r.runs || now < r.when) return Math.abs(d) > 2000 ? new long[]{JUMP, to} : new long[]{STAND, 0};
        if (d > 5000 || d < (m.speeds ? -1000 : -2000)) return new long[]{JUMP, to + cost};
        if (d > 1000 || !m.plays && d > 25) return new long[]{STAND, 0};
        if (!m.speeds) return d > 500 ? new long[]{STAND, 0} : new long[]{PLAY, 100};
        if (Math.abs(d) <= (m.fixing ? 25 : 80)) return new long[]{PLAY, 100};
        long n = Math.min((Math.abs(d) + 99) / 100, 5);
        return new long[]{PLAY, d > 0 ? 100 - n : 100 + n};
    }

    /** How far the clock of Home is ahead: the quickest answer of the last ten minutes is the best one. */
    static final class Clock {
        private final ArrayDeque<long[]> heard = new ArrayDeque<>();
        void heard(long sent, long home, long got) {
            if (got < sent) return;
            if (heard.size() >= 8) heard.poll();
            heard.add(new long[]{got, got - sent, home - (sent + (got - sent) / 2)});
        }
        private long[] best() { long[] b = null; for (long[] h : heard) if (heard.getLast()[0] - h[0] < 600000 && (b == null || h[1] < b[1])) b = h; return b; }
        boolean knows() { return !heard.isEmpty(); }
        long ahead() { long[] b = best(); return b == null ? 0 : b[2]; }
        long trip() { long[] b = best(); return b == null ? 0 : b[1]; }
    }

    // ---------------------------------------------------------------- the room

    interface Heard { void rooms(); }

    private final Tv tv;
    volatile Room room;
    volatile List<Ask> asks = new ArrayList<>();
    final Clock clock = new Clock();
    private volatile long mark;
    private volatile int who = -1;
    private final List<Heard> ears = new ArrayList<>();
    private final Set<String> put = new LinkedHashSet<>();
    private final Runnable listen = this::listen;
    private int clocks;

    Rooms(Tv tv) { this.tv = tv; }

    void hear(Heard h, boolean on) { ears.remove(h); if (on) ears.add(h); }
    static long here() { return SystemClock.elapsedRealtime(); }
    long now() { return here() + clock.ahead(); }

    /** Somebody else could ask, and Home knows rooms. */
    boolean can() { return tv.home.joined() && !tv.home.away() && tv.people().size() > 1 && tv.seeing() == null; }

    /** For the question Home answers as soon as something is new. */
    String since() { int w = tv.who(); if (w != who) { who = w; mark = 0; } return "&together=" + mark; }

    /** A whole view, from wherever it comes. One that was overtaken on its way does not count. */
    void take(JSONObject o, int whose) {
        if (o == null || whose != tv.who()) return;
        long m = o.optLong("mark");
        Room r = room(o.optJSONObject("room"));
        List<Ask> l = new ArrayList<>();
        JSONArray a = o.optJSONArray("asks");
        for (int i = 0; a != null && i < a.length(); i++) {
            JSONObject x = a.optJSONObject(i), t = x == null ? null : x.optJSONObject("title");
            if (t == null) continue;
            Ask q = new Ask();
            q.room = x.optString("room"); q.from = x.optString("from"); q.title = t;
            l.add(q);
        }
        tv.main.post(() -> {
            if (whose != tv.who() || m < mark && whose == who) return;
            who = whose;
            mark = m;
            set(r, l);
        });
    }

    private void set(Room r, List<Ask> l) {
        boolean had = room != null;
        room = r;
        asks = l;
        if (r != null && !had) { clocks = 0; tv.main.removeCallbacks(listen); listen(); }
        if (r == null) tv.main.removeCallbacks(listen);
        for (Heard h : new ArrayList<>(ears)) h.rooms();
    }

    static Room room(JSONObject o) {
        if (o == null || o.optJSONObject("title") == null || o.optString("id").isEmpty()) return null;
        Room r = new Room();
        r.id = o.optString("id");
        r.title = o.optJSONObject("title");
        r.want = o.optBoolean("want");
        r.place.at = o.optLong("at"); r.place.when = o.optLong("when"); r.place.runs = o.optBoolean("runs"); r.place.step = o.optInt("step");
        all(o.optJSONArray("waits"), r.waits);
        all(o.optJSONArray("asked"), r.asked);
        JSONArray p = o.optJSONArray("people");
        for (int i = 0; p != null && i < p.length(); i++) {
            JSONObject x = p.optJSONObject(i);
            if (x == null) continue;
            Along a = new Along();
            a.who = x.optString("who"); a.device = x.optString("device"); a.name = x.optString("name"); a.is = x.optString("is");
            r.people.add(a);
        }
        JSONObject s = o.optJSONObject("said");
        if (s != null) { r.said = s.optInt("n"); r.saidWho = s.optString("who"); r.saidWhat = s.optString("what"); }
        return r;
    }
    private static void all(JSONArray a, List<String> l) { for (int i = 0; a != null && i < a.length(); i++) if (!l.contains(a.optString(i))) l.add(a.optString(i)); }

    /** Compares the clocks: three times at the start, then once a minute. */
    private void listen() {
        if (room == null) return;
        final long sent = here();
        tv.atOnce(() -> tv.home.admin("GET", "/v1/together/now", null).getLong("now"), (n, why) -> {
            if (n != null) clock.heard(sent, n, here());
            tv.main.removeCallbacks(listen);
            if (room != null) tv.main.postDelayed(listen, n == null ? 2000 : ++clocks < 3 ? 100 : 60000);
        });
    }

    // ---------------------------------------------------------------- what somebody here does

    private JSONObject call(String path, JSONObject body) throws IOException {
        int w = tv.who();
        JSONObject o = tv.home.admin("POST", "/v1/together" + path + "?who=" + w, body == null ? new JSONObject() : body);
        take(o, w);
        return o;
    }

    interface Then { void on(String why); }
    private void go(String path, JSONObject body, Then then) { tv.atOnce(() -> call(path, body), (o, why) -> { if (then != null) then.on(why == null ? null : words(why)); }); }

    void begin(JSONObject title, long at, List<String> ask, Then then) {
        try { go("", new JSONObject().put("title", title).put("at", at).put("ask", new JSONArray(ask)), then); } catch (JSONException e) { throw new IllegalStateException(e); }
    }
    void more(List<String> ask, Then then) { Room r = room; if (r != null) try { go("/" + r.id + "/ask", new JSONObject().put("ask", new JSONArray(ask)), then); } catch (JSONException e) { throw new IllegalStateException(e); } }
    void join(Ask a, Then then) { go("/" + a.room + "/in", null, then); }
    void no(Ask a) { go("/" + a.room + "/no", null, null); }

    /** Something in this room. What was too late is told by the view that comes; a room that is over is left. */
    void say(String what, JSONObject body, Then then) {
        Room r = room;
        if (r == null) { if (then != null) then.on(null); return; }
        tv.atOnce(() -> {
            try { return call("/" + r.id + "/" + what, body); }
            catch (Http.Refused e) {
                String why = new JSONObject(e.body.isEmpty() ? "{}" : e.body).optString("why");
                if (why.equals("room")) { tv.main.post(() -> { if (room != null && room.id.equals(r.id)) set(null, asks); }); return null; }
                if (why.equals("step")) { mark = 0; return null; }
                throw e;
            }
        }, (o, why) -> { if (then != null) then.on(why == null || what.equals("am") ? null : words(why)); });
    }
    static JSONObject at(long ms) { try { return new JSONObject().put("at", Math.max(0, ms)); } catch (JSONException e) { throw new IllegalStateException(e); } }
    void leave() {
        Room r = room;
        if (r == null) return;
        set(null, asks);
        go("/" + r.id + "/out", null, null);
    }

    private static String words(Exception e) {
        String b = e instanceof Http.Refused ? ((Http.Refused) e).body : "";
        return b.contains("\"limit\"") ? "Somebody in the room may not watch this" : b.contains("\"room\"") || b.contains("\"asked\"") ? "They have stopped watching" : b.contains("\"many\"") ? "The room is full"
            : e instanceof Http.Refused && ((Http.Refused) e).code == 404 ? "Your LectusPlay Home is too old for this" : Home.says(e);
    }

    /** A question stays until it was answered here or is over. */
    boolean wasPut(Ask a) { return put.contains(a.id()); }
    void put(Ask a) { put.add(a.id()); if (put.size() > 50) put.remove(put.iterator().next()); }

    String name(String who) {
        for (Tv.Person p : tv.people()) if (who.equals("" + p.id)) return p.name;
        Room r = room;
        if (r != null) for (Along a : r.people) if (a.who.equals(who) && !a.name.isEmpty() && who.startsWith("g")) return a.name;
        return "A guest";
    }
    /** "Noor", "Noor and Alex", "Noor, Alex and Kim". */
    String names(Iterable<String> l) {
        List<String> n = new ArrayList<>();
        for (String w : l) n.add(name(w));
        return n.size() < 2 ? n.isEmpty() ? "" : n.get(0) : android.text.TextUtils.join(", ", n.subList(0, n.size() - 1)) + " and " + n.get(n.size() - 1);
    }

    // ---------------------------------------------------------------- titles

    /** What plays, as the others know it: never an address. Null for what only this TV has. */
    JSONObject title(Play p, long length) {
        if (p == null || p.item == null || p.file != null || p.past != null || p.key != null && p.key.startsWith("extra:")) return null;
        String k = tv.home.records.named(p.item);
        if (k == null) return null;
        Play.Episode e = p.episode();
        try {
            JSONObject o = new JSONObject().put("key", e == null ? k : k + "|" + e.season + "x" + e.num).put("name", p.item.name).put("live", p.live()).put("ms", p.live() ? 0 : length > 0 ? length : e != null ? e.secs * 1000L : 0);
            if (p.item.year > 0) o.put("year", p.item.year);
            if (e != null) { o.put("season", e.season).put("number", e.num); if (!e.title.isEmpty()) o.put("sub", e.title); }
            return o;
        } catch (JSONException x) { throw new IllegalStateException(x); }
    }

    /** Two names for one title: another version of it here has another key. */
    static boolean same(Tv tv, JSONObject title, Play p) {
        if (p == null || p.item == null || title.optBoolean("live") != p.live()) return false;
        Item t = tv.home.records.named(title);
        if (t == null || !t.contains(p.item) && !p.item.contains(t)) return false;
        Play.Episode e = p.episode();
        return e == null ? title.optInt("number") == 0 : e.season == title.optInt("season") && e.num == title.optInt("number");
    }

    interface Opened { void on(Play p, String why); }
    /** The same title with what this TV may use. */
    void open(JSONObject title, Opened then) {
        Item t = tv.home.records.named(title);
        if (t == null || !tv.ok(t)) { then.on(null, "This TV does not have " + title.optString("name")); return; }
        if (t.kind != Item.SERIES) { Play p = Play.of(tv, t); if (t.kind == Item.LIVE) p.around = tv.catalog.channels; then.on(p, null); return; }
        final int s = title.optInt("season"), n = title.optInt("number");
        Item from = Play.version(tv, t);
        tv.atOnce(() -> {
            List<Play.Episode> l = Play.episodes(tv, from);
            for (int i = 0; i < l.size(); i++) if (l.get(i).season == s && l.get(i).num == n) return Play.wanted(tv, t, from, l, i);
            return null;
        }, (p, why) -> then.on(p, p != null ? null : why != null ? "That did not open. Try again." : "This TV does not have that episode"));
    }
}
