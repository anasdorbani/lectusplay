package dev.couch.browser;

import android.content.ContentValues;
import android.database.Cursor;

import java.io.IOException;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/**
 * What was watched, the same here and on the user's own server. For every title it is remembered what both sides last agreed on, so it is known which side has something new;
 * when both have, the later one counts. Only the person who added the server takes part. A title that other services have too is still one title.
 */
final class Marks {
    /** So many of the latest are looked at now and then; the first time it is all of them. */
    private static final int LATEST = 200, ALL = 20000;

    private final Tv tv;
    private final ExecutorService line = Executors.newSingleThreadExecutor();
    /** Films came with the lists, which have not been opened yet. */
    private final Map<Integer, List<Jellyfin.Place>> came = new java.util.concurrent.ConcurrentHashMap<>();
    private volatile Thread mine;
    private volatile long looked = -600000;
    volatile int turns;
    /** A film or an episode is open. Channels, and the small picture on Home, have no places. */
    volatile java.util.function.BooleanSupplier film = () -> false;

    Marks(Tv tv) { this.tv = tv; }

    /** Whose places they are. */
    int who(TvDb.Service s) {
        String w = tv.set("marks:" + s.id, "");
        if (w.isEmpty()) tv.keep("marks:" + s.id, w = "" + tv.who());
        return Integer.parseInt(w);
    }
    /** Whether what is watched now is told to the server. */
    boolean tells(TvDb.Service s) { return tv.seeing() == null && s.jellyfin() && tv.on("keep:tv", true) && who(s) == tv.who(); }

    private final Runnable go = () -> line.execute(this::run);

    /** Something was watched or marked; a little later, because more often follows at once. */
    void soon() {
        if (Thread.currentThread() == mine) return;
        tv.main.removeCallbacks(go);
        tv.main.postDelayed(go, 3000);
    }

    /** The app is in front again. */
    void look() { if (Net.now() - looked > 60000) soon(); }

    private void run() {
        mine = Thread.currentThread();
        try {
            if (!tv.on("keep:tv", true)) { came.clear(); return; }
            boolean any = false, later = false;
            for (TvDb.Service s : tv.services) if (s.jellyfin() && !s.off && s.updated > 0) {
                // Not under a film: its place goes to the server anyway. And not while the lists are being changed.
                if (!tv.ready || film.getAsBoolean() || tv.busy(s) && !Status.GUIDE.equals(tv.status.now == null ? "" : tv.status.now.name)) { later = true; continue; }
                any |= exchange(s);
            }
            looked = Net.now();
            if (later) tv.main.postDelayed(go, 10000);
            if (any) tv.changed();
        } catch (RuntimeException e) { Tv.log("marks", e);
        } finally { mine = null; turns++; }
    }

    // ---------------------------------------------------------------- one side and the other

    /** Seen, or a place in seconds; neither when it was not begun. */
    static final class State {
        final int pos; final boolean done;
        State(int pos, boolean done) { this.pos = pos; this.done = done; }
        /** Servers forget the first minutes and count the last ones as seen, so both sides are read like that. */
        static State of(int pos, int len, boolean done) { return done || len > 0 && pos >= len * 0.9 ? new State(0, true) : new State(len > 0 && pos < len * 0.05 ? 0 : pos, false); }
        boolean is(State o) { return done == o.done && (pos == 0) == (o.pos == 0) && Math.abs(pos - o.pos) <= 15; }
        boolean none() { return !done && pos == 0; }
    }
    private static final State NONE = new State(0, false);

    /** What to do: nothing, take what the server has, or tell it what is here. */
    static final int SAME = 0, TAKE = 1, TELL = 2;
    static int decide(State here, long hereAt, State there, long thereAt, State agreed, boolean gone) {
        if (here.is(there)) return SAME;
        boolean fresh = !there.is(agreed), own = !here.is(agreed);
        if (gone && here.none()) return fresh && !there.none() ? TAKE : SAME;      // taken out of the lists here, which says nothing about the server
        if (fresh && own) return thereAt >= hereAt && thereAt > 0 || hereAt == 0 ? TAKE : TELL;
        return fresh ? TAKE : TELL;
    }

    private static final class Agreed { State state = NONE; boolean gone; String row; }

    private Agreed agreed(String key) {
        Agreed a = new Agreed();
        try (Cursor c = tv.db.getReadableDatabase().rawQuery("SELECT pos,done,gone,row FROM mark WHERE key=?", new String[]{key})) { if (c.moveToNext()) { a.state = new State(c.getInt(0), c.getInt(1) == 1); a.gone = c.getInt(2) == 1; a.row = c.getString(3); } }
        return a;
    }
    private void agree(int who, String key, String row, State s) {
        if (s.none()) { tv.db.getWritableDatabase().delete("mark", "key=?", new String[]{key}); return; }
        ContentValues v = new ContentValues();
        v.put("key", key); v.put("who", who); v.put("row", row); v.put("pos", s.pos); v.put("done", s.done ? 1 : 0); v.put("gone", 0);
        tv.db.getWritableDatabase().replace("mark", null, v);
    }

    /** What is here of this server's titles, by the server's own numbers. A title goes by its first version here, which may be another service's. */
    private Map<String, TvDb.Watched> here(TvDb.Service s, int who, String only, Map<Item, Item> heads, Map<String, List<Play.Episode>> shows) {
        Map<String, TvDb.Watched> m = new LinkedHashMap<>();
        for (TvDb.Watched w : tv.db.films(who)) {
            boolean part = w.parent != null && !w.parent.isEmpty();
            String title = part ? w.parent : w.key;
            Item own = null;
            for (Item v = heads.get(tv.catalog.get(title)); v != null && own == null; v = v.next) if (v.service == s.id) own = v;
            if (own == null || only != null && !own.xid.equals(only)) continue;
            String key;
            if (!part) key = s.id + ":1:" + Jellyfin.film(own.xid);
            else if (w.key.startsWith(own.key() + ":")) key = w.key;
            else {
                List<Play.Episode> l = shows.get(own.xid);
                if (l == null) {
                    try { l = shows.size() > 20 ? new ArrayList<>() : Play.episodes(tv.sync.info(s, own), own.name); } catch (Exception e) { l = new ArrayList<>(); }
                    shows.put(own.xid, l);
                }
                int i = Play.find(l, w);
                if (i < 0) continue;
                key = own.key() + ":" + l.get(i).id;
            }
            TvDb.Watched had = m.get(key);
            if (had == null || w.time > had.time) m.put(key, w);
        }
        return m;
    }

    /** The first version of every title this server has a version of. Looking each one up alone would take long with 20,000 of them. */
    private Map<Item, Item> heads(TvDb.Service s, boolean films) {
        Map<Item, Item> m = new java.util.IdentityHashMap<>();
        for (List<Item> l : films ? java.util.Arrays.asList(tv.catalog.movies, tv.catalog.shows) : java.util.Collections.singletonList(tv.catalog.shows)) for (Item h : l) {
            boolean own = false;
            for (Item v = h; v != null; v = v.next) own |= v.service == s.id;
            if (own) for (Item v = h; v != null; v = v.next) m.put(v, h);
        }
        return m;
    }

    private static State state(TvDb.Watched w) { return w == null ? NONE : State.of(w.pos, w.len, w.done); }

    /** The server's word about some titles. True when something changed here. */
    private synchronized boolean hear(TvDb.Service s, int who, List<Jellyfin.Place> l, Map<String, TvDb.Watched> here, Map<Item, Item> heads, Map<String, State> tell) {
        boolean any = false;
        for (Jellyfin.Place p : l) {
            boolean part = p.show != null && !p.show.isEmpty();
            Item own = tv.catalog.get(s.id + (part ? ":2:" + p.show : ":1:" + p.id)), head = own == null ? null : heads.get(own);
            if (head == null) continue;
            String key = part ? own.key() + ":" + p.id : s.id + ":1:" + p.id;
            TvDb.Watched w = here.get(key);
            State there = State.of(p.pos, p.len, p.done), mineNow = state(w);
            Agreed a = agreed(key);
            switch (decide(mineNow, w == null ? 0 : w.time, there, p.time, a.state, a.gone)) {
                case SAME: if (!a.gone && (!a.state.is(there) || w != null && !w.key.equals(a.row))) agree(who, key, w == null ? key : w.key, there); break;
                case TELL: tell.put(key, mineNow); break;
                default:
                    any = true;
                    if (there.none()) { if (w != null) tv.db.unwatch(who, w.key); here.remove(key); agree(who, key, null, there); break; }
                    TvDb.Watched n = new TvDb.Watched();
                    n.key = w != null ? w.key : part ? head.key() + ":" + p.id : head.key();
                    n.parent = part ? head.key() : "";
                    n.title = head.name;
                    n.sub = part ? "Season " + p.season + ", episode " + p.num + (p.title == null || p.title.isEmpty() ? "" : ", " + p.title) : "";
                    n.icon = tv.db.more(head.id)[0]; n.kind = head.kind; n.pos = there.done ? 0 : p.pos; n.len = p.len; n.done = there.done;
                    n.time = p.time > 0 ? p.time : System.currentTimeMillis() - 30 * 86400000L;
                    tv.db.watch(who, n);
                    here.put(key, n);
                    agree(who, key, n.key, there);
            }
        }
        return any;
    }

    private boolean exchange(TvDb.Service s) {
        final int who = who(s);
        boolean any = false, first = tv.set("marked:" + s.id, "").isEmpty();
        List<Jellyfin.Place> l = new ArrayList<>(), films;
        try { l = Jellyfin.places(s, first ? ALL : LATEST); } catch (IOException e) { Tv.log("places", e); return false; }
        films = came.remove(s.id);
        Map<Item, Item> heads = heads(s, true);
        Map<String, TvDb.Watched> here = here(s, who, null, heads, new HashMap<>());
        Map<String, State> tell = new LinkedHashMap<>();
        Set<String> heard = new HashSet<>();
        for (Jellyfin.Place p : l) heard.add(p.show == null ? s.id + ":1:" + p.id : s.id + ":2:" + p.show + ":" + p.id);
        if (films != null) {                                         // every film with a place: what is not among them has none
            for (Jellyfin.Place p : films) if (heard.add(s.id + ":1:" + p.id)) l.add(p);
            try (Cursor c = tv.db.getReadableDatabase().rawQuery("SELECT key FROM mark WHERE key LIKE ? AND gone=0", new String[]{s.id + ":1:%"})) {
                while (c.moveToNext()) if (heard.add(c.getString(0))) { Jellyfin.Place p = new Jellyfin.Place(); p.id = c.getString(0).split(":", 3)[2]; l.add(p); }
            }
        }
        any |= hear(s, who, l, here, heads, tell);
        // What is only new here: begun, seen or taken back since both sides agreed.
        for (Map.Entry<String, TvDb.Watched> e : here.entrySet()) if (!heard.contains(e.getKey())) {
            Agreed a = agreed(e.getKey());
            if (!state(e.getValue()).is(a.state)) tell.put(e.getKey(), state(e.getValue()));
        }
        List<String> less = new ArrayList<>();
        try (Cursor c = tv.db.getReadableDatabase().rawQuery("SELECT key FROM mark WHERE who=? AND key LIKE ? AND gone=0", new String[]{"" + who, s.id + ":%"})) { while (c.moveToNext()) if (!here.containsKey(c.getString(0)) && !heard.contains(c.getString(0))) less.add(c.getString(0)); }
        for (String k : less) { String[] p = k.split(":", 4); if (tv.catalog.get(p[0] + ":" + p[1] + ":" + p[2]) != null) tell.put(k, NONE); }
        for (Map.Entry<String, State> e : tell.entrySet()) {
            String k = e.getKey();
            try {
                Jellyfin.mark(s, k.substring(k.lastIndexOf(':') + 1), e.getValue().pos, e.getValue().done);
                TvDb.Watched w = here.get(k);
                agree(who, k, w == null ? null : w.key, e.getValue());
            } catch (Http.Refused x) { if (x.code == 404) agree(who, k, null, NONE); else { Tv.log("mark", x); break; }
            } catch (IOException x) { Tv.log("mark", x); break; }      // the next time, then
        }
        if (first) tv.keep("marked:" + s.id, true);
        return any;
    }

    /** From an update: every film somebody has begun or seen. */
    void films(TvDb.Service s, List<Jellyfin.Place> l) { came.put(s.id, l); }

    /** The episodes of a show have just come, each with its place. */
    void show(TvDb.Service s, Item show, org.json.JSONObject info) {
        if (!tv.on("keep:tv", true) || Thread.currentThread() == mine) return;
        int who = who(s);
        Map<Item, Item> heads = heads(s, false);
        Map<String, State> tell = new HashMap<>();
        Map<String, List<Play.Episode>> shows = new HashMap<>();
        try { shows.put(show.xid, Play.episodes(info, show.name)); } catch (org.json.JSONException e) { return; }
        if (hear(s, who, Jellyfin.places(info, show.xid), here(s, who, show.xid, heads, shows), heads, tell) || !tell.isEmpty()) soon();
    }
}
