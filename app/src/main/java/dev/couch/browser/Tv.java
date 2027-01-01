package dev.couch.browser;

import android.content.Context;
import android.content.SharedPreferences;
import android.os.Build;
import android.os.Handler;
import android.os.Looper;
import android.util.Log;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.IOException;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/** The user's TV services and everything known about them, shared by all screens. */
final class Tv {
    interface Work<T> { T run() throws Exception; }
    interface Then<T> { void on(T result, Exception why); }

    /** `face` and `color` are names in Faces. What else is stored with somebody, maybe by a newer version, is kept in `all`. */
    static final class Person { int id; String name, face, color; int tone; boolean kids; private JSONObject all; }

    private static Tv one;
    static synchronized Tv get(Context c) { if (one == null) one = new Tv(c.getApplicationContext()); return one; }
    /** The one that is there, or null. */
    static Tv there() { return one; }
    /** Tests start afresh each time. */
    static synchronized void reset() { one = null; ChannelsScreen.forget(); HomeFilms.forget(); Portal.forget(); Shared.forget(); Plex.forget(); }

    final Context c;
    final TvDb db;
    final Handler main = new Handler(Looper.getMainLooper());
    final SharedPreferences prefs;
    volatile Catalog catalog = Catalog.empty();
    volatile Sync sync;
    /** What to tell once when a service was moved to another address, or null. */
    volatile String moved;
    /** Something is playing: no moment to change anything under it. */
    volatile java.util.function.BooleanSupplier watching = () -> false;
    final News news = new News(this);
    final OwnLists own = new OwnLists(this);
    final Online online = new Online(this);
    final Games games = new Games(this);
    final SportArt sportArt = new SportArt(this);
    final Scores scores = new Scores(this);
    final Rooms rooms = new Rooms(this);
    final Yours yours = new Yours(this);
    final Music music = new Music(this);
    /** What was watched, kept the same on the user's own server. */
    final Marks marks = new Marks(this);
    /** Set by the app: where days and names come from that the service leaves out. */
    volatile Discover discover;
    volatile List<TvDb.Service> services;
    /** The other devices of this home. */
    final Home home;
    final Tapes tapes = new Tapes(this);
    /** What is being fetched right now, in words, or null. */
    volatile String doing;
    volatile boolean ready;
    volatile Sync.Problem trouble;
    /** The service whose login was just accepted, until the screen has taken note; its lists are still to come. */
    volatile int signed;
    /** The latest loading of a service, step by step, or null when nothing was loaded since the start. */
    volatile Status status;
    /** Which service is being updated, and what went wrong with each the last time. */
    volatile int at;
    final java.util.Map<Integer, Sync.Problem> troubles = new java.util.concurrent.ConcurrentHashMap<>();
    private final java.util.Set<Integer> waiting = java.util.concurrent.ConcurrentHashMap.newKeySet();
    boolean unlocked;
    /** Whom the app is shown as, by the admin, without leaving a trace; or null. */
    private volatile Person seeing;
    /** Who came in as they should: with their PIN, if they have one. */
    private volatile int entered = -1;
    private volatile int let = -1;
    /** The lists shown, or being read, are what this allows; null before the first time. The services in it, or null for all. */
    private volatile String asked;
    private volatile java.util.Set<Integer> mine;
    /** Opening what is stored has its own thread, so that signing in never waits for it. */
    private final ExecutorService slow = Executors.newSingleThreadExecutor(), opening = Executors.newSingleThreadExecutor(), quick = Executors.newFixedThreadPool(3);
    private final List<Runnable> watchers = new ArrayList<>();

    private Tv(Context c) {
        this.c = c;
        db = new TvDb(c);
        db.open = () -> unlocked && adults();
        db.limits = this::limits;
        db.me = this::who;
        HomeFilms.who = this::who;
        HomeFilms.admin = this::admin;
        HomeFilms.limited = n -> limits(n).any();
        db.tongues = () -> new int[]{spoken(), Titles.spoken(java.util.Locale.getDefault().getLanguage()), 1};
        prefs = c.getSharedPreferences("tv", Context.MODE_PRIVATE);
        Faces.start(c);                                             // before anybody is asked for: people have faces
        Limits.children(this, people());
        Pins.settle(this);
        if (!Pins.has(this, who())) entered = who();
        for (int id : db.single()) forget(id);
        services = db.services();
        home = new Home(this);
        home.records.limited = () -> main.post(this::limited);
        Keys.start(c);
        sync = new Sync(db);
        sync.marks = marks;
        db.heard = marks::soon;
        sync.moved = (s, a) -> { moved = s.name + " now uses " + Store.host(a); changed(); };
        sync.may = s -> on("fastest:" + s.id, true) && !watching.getAsBoolean() && Recorder.running().isEmpty();
        for (TvDb.Service s : services) if (!s.off && Ways.many(s)) main.postDelayed(() -> { if (System.currentTimeMillis() - prefs.getLong("ways:" + s.id, 0) > 6 * 3600000L) { prefs.edit().putLong("ways:" + s.id, System.currentTimeMillis()).apply(); sync.check(s, false); } ask(() -> sync.find(s, Ways.now(s)), null); }, 3000);      // known before the first film is opened
        Http.dir = c.getCacheDir();
        java.io.File[] left = Http.dir.listFiles((d, n) -> n.startsWith("list") && n.endsWith(".part"));      // the app was closed in the middle of one
        if (left != null) for (java.io.File f : left) f.delete();
        Http.wantedText(db.info("wanted", 90 * 86400000L));
        if (!prefs.getString("agent", "").isEmpty()) Http.agent = prefs.getString("agent", "");
        if (services.isEmpty()) ready = true; else opening.execute(this::load);
        slow.execute(() -> {
            db.getWritableDatabase().delete("info", "time<?", new String[]{"" + (System.currentTimeMillis() - 90 * 86400000L)});
            Sync.clean(db.getWritableDatabase());                   // left by an update that was cut off
            refreshOld();
        });
        main.postDelayed(new Runnable() { @Override public void run() { if (watching == null || !watching.getAsBoolean()) slow.execute(Tv.this::refreshOld); main.postDelayed(this, 3600000L); } }, 3600000L);
    }

    // ---- settings

    String set(String key, String standard) { return prefs.getString(key, standard); }
    /** Its own name: with the same name as the reader, words were never saved. */
    void keep(String key, Object value) { if (seeing != null && Looper.myLooper() == Looper.getMainLooper()) return; prefs.edit().putString(key, String.valueOf(value)).apply(); }
    boolean on(String key, boolean standard) { return "true".equals(prefs.getString(key, "" + standard)); }
    int num(String key, int standard) { try { return Integer.parseInt(prefs.getString(key, "" + standard)); } catch (NumberFormatException e) { return standard; } }

    // ---- work off the screen's thread

    <T> void ask(Work<T> w, Then<T> then) { ask(quick, w, then); }

    /** For what nobody waits for: the screen, the remote and the pictures go first. */
    <T> void calmly(Work<T> w, Then<T> then) { ask(calm, w, then); }
    private final ExecutorService calm = Executors.newFixedThreadPool(2, Tv::behind);
    /** For places outside, whose answers can take long: what the lists and the player need does not wait behind them. */
    <T> void outside(Work<T> w, Then<T> then) { ask(world, w, then); }
    private final ExecutorService world = Executors.newFixedThreadPool(3, Tv::behind);

    /** For what somebody wants to see now: it begins at once, whatever else is asked. */
    <T> void atOnce(Work<T> w, Then<T> then) { ask(first, w, then); }
    private final ExecutorService first = Executors.newCachedThreadPool();

    static Thread behind(Runnable r) { return new Thread(() -> { android.os.Process.setThreadPriority(android.os.Process.THREAD_PRIORITY_BACKGROUND); r.run(); }, "calm"); }

    private <T> void ask(ExecutorService on, Work<T> w, Then<T> then) {
        on.execute(() -> {
            T r = null;
            Exception x = null;
            try { r = w.run(); } catch (Exception e) { x = e; if (Log.isLoggable("Couch", Log.DEBUG)) Log.d("Couch", "work failed", e); }
            final T got = r;
            final Exception why = x;
            if (then != null) main.post(() -> then.on(got, why));
        });
    }

    static void log(String what, Exception e) { if (Log.isLoggable("Couch", Log.DEBUG)) Log.d("Couch", what, e); }

    void watch(Runnable r) { watchers.add(r); }
    void unwatch(Runnable r) { watchers.remove(r); }
    void changed() { main.post(() -> { for (Runnable r : new ArrayList<>(watchers)) r.run(); }); }

    // ---- loading and updating

    /** Something newer is stored than what is shown. */
    private volatile boolean stale;
    private final Object loads = new Object();
    private void load() {
        long t = System.nanoTime();
        final Catalog c;
        stale = false;
        synchronized (loads) {                                       // the one that starts last has the newest lists, and stays
            services = db.services();
            final Person p = me();
            final Limits l = limits(p.id);
            final String view = asked = view(p), few = l.where();
            c = new Catalog(db, on("merge", true), on("best", true), adults(p), new java.io.File(this.c.getNoBackupFilesDir(), few.isEmpty() ? "lists" : "lists." + p.id), l);
            if (!view(me()).equals(view)) { reload(); return; }      // somebody else sat down meanwhile
            java.util.Set<Integer> some = l.services == null ? null : new java.util.HashSet<>();
            if (some != null) for (TvDb.Service s : services) if (l.sees(s)) some.add(s.id);
            mine = some;
            line(c, p.id);
            catalog = c;
            SharedPreferences.Editor e = prefs.edit();
            if (few.isEmpty()) for (TvDb.Service s : services) if (!s.off) e.putString("n:" + s.id, count(c.channels, s) + "," + count(c.movies, s) + "," + count(c.shows, s));
            e.apply();
            if (discover != null) discover.rowsOfHome.read();          // Home as it was made last, whole at once: before anybody looks
            ready = true;
        }
        if (Log.isLoggable("Couch", Log.DEBUG)) Log.d("Couch", c.size() + " titles " + (c.copied ? "read" : "sorted") + " in " + (System.nanoTime() - t) / 1000000 + " ms");
        changed();
        opening.execute(() -> { android.os.Process.setThreadPriority(android.os.Process.THREAD_PRIORITY_BACKGROUND); try { c.keepLists(); c.keepFronts(); c.finish(); if (Log.isLoggable("Couch", Log.DEBUG)) Log.d("Couch", "search ready after " + (System.nanoTime() - t) / 1000000 + " ms"); c.keepWords(); } finally { android.os.Process.setThreadPriority(android.os.Process.THREAD_PRIORITY_DEFAULT); } if (!db.tidied()) background(); });
    }

    private void background() {
        Thread t = new Thread(() -> { try { if (db.tidy()) reload(); } catch (RuntimeException e) { log("tidying", e); } }, "tidy");      // what is left is done at the next start
        t.setPriority(Thread.MIN_PRIORITY);
        t.start();
    }

    private static int count(List<Item> l, TvDb.Service s) { int n = 0; for (Item t : l) if (t.service == s.id) n++; return n; }
    /** How many channels, movies and shows: known at once, also while the lists are being opened. */
    int[] counts(TvDb.Service s) {
        String[] p = set("n:" + s.id, "").split(",");
        int[] n = new int[3];
        for (int i = 0; i < 3 && p.length == 3; i++) n[i] = Integer.parseInt(p[i]);
        return n;
    }

    void reload() { opening.execute(this::load); }

    // ---- channels as the household and this person want them (ChannelRules)

    /** What is said about them now; read again whenever the channels are put together. */
    volatile ChannelRules rules = new ChannelRules("", java.util.Collections.emptyMap());
    Map<Integer, String> sids() { Map<Integer, String> m = new HashMap<>(); for (TvDb.Service s : services) if (!s.sid.isEmpty()) m.put(s.id, s.sid); return m; }

    private void line(Catalog c, int who) {
        ChannelRules r = home.records.rules(who);
        rules = r;
        c.linedFor = who;
        // Whatever is wrong with these, the lists open.
        try { c.line(r.empty() ? null : new Lineup(c, sids(), r)); guides(r); } catch (RuntimeException e) { log("own channels", e); }
    }
    boolean newestFirst(String title, String name, int year) { return rules.newestFirst(title, name, year); }
    void newestFirst(String title, String name, int year, boolean yes) {
        home.records.put(ChannelEdits.newestFirst(rules, title, name, year, yes));
        rules = home.records.rules(who());
        db.wrote.run();
    }
    interface Edit { Map<String, org.json.JSONObject> by(ChannelEdits e, Lineup.Flat f) throws ChannelEdits.TooMany; }
    /** Changes something about channels, and shows them so. `then` gets false when it is more than a record can hold. */
    void edit(Edit what, java.util.function.Consumer<Boolean> then) {
        opening.execute(() -> {
            boolean good = true;
            synchronized (loads) {
                if (ready) try {
                    int who = who();
                    Lineup.Flat f = Lineup.flat(catalog, sids(), ChannelsScreen.byName(this));
                    home.records.put(what.by(new ChannelEdits(home.records.rules(who), f.channels, f.groups), f));
                    line(catalog, who);
                } catch (ChannelEdits.TooMany e) { good = false; } catch (RuntimeException e) { log("changing channels", e); good = false; }
            }
            db.wrote.run();
            changed();
            final boolean g = good;
            main.post(() -> then.accept(g));
        });
    }
    /** The records about channels are others now, or somebody else sits here. */
    void lined() {
        opening.execute(() -> {
            synchronized (loads) { if (ready) line(catalog, who()); }
            changed();
        });
    }
    /** A guide that somebody chose may not be here yet: only those of the channels are kept. Fetched once for all that are new. */
    private void guides(ChannelRules r) {
        for (TvDb.Service s : services) {
            if (s.off || !r.said.containsKey(s.sid) || s.updated == 0 || Sync.guideUrl(s).isEmpty()) continue;
            boolean missing = false;
            for (ChannelRules.Said x : r.said.get(s.sid).values())
                if (x.guide != null && !x.guide.isEmpty() && fetched.add(s.id + "/" + x.guide)) missing |= !db.any("SELECT 1 FROM prog WHERE service=? AND epg=?", "" + s.id, x.guide);
            if (missing) slow.execute(() -> { Status t = status = Status.guide(s); guide(s, t); t.end(null); changed(); });
        }
    }
    private final java.util.Set<String> fetched = java.util.Collections.synchronizedSet(new java.util.HashSet<>());

    private boolean lookedOnce;
    private static int hours(String every) { return every.equals("week") ? 7 * 24 : every.equals("12h") ? 12 : every.equals("6h") ? 6 : 24; }

    /** At the start, and every hour. The lists stay as they are until somebody asks for new ones, unless they chose otherwise in Settings or the first loading was cut off. */
    private void refreshOld() {
        String every = set("refresh", "never");
        for (TvDb.Service s : services) {
            if (off(s.id)) continue;
            long age = System.currentTimeMillis() - s.updated;
            if (s.updated == 0 && !on("held:" + s.id, false) || !every.equals("never") && (every.equals("start") ? !lookedOnce && age > 600000 : age > hours(every) * 3600000L)) update(s, false, s.updated == 0, null);
            else if (s.updated > 0 && guideDue(s)) { Status t = status = Status.guide(s); guide(s, t); t.end(null); changed(); }
        }
        lookedOnce = true;
    }

    /** A guide only covers some days. A new one is fetched when it has nearly run out, and not again and again from a service without one. */
    private boolean guideDue(TvDb.Service s) {
        if (Sync.guideUrl(s).isEmpty()) return false;
        String[] p = set("guide:" + s.id, "").split(",");
        long now = System.currentTimeMillis(), tried = p.length == 2 ? Long.parseLong(p[0]) : 0, ends = p.length == 2 ? Long.parseLong(p[1]) : db.guideEnds(s.id);
        return now - tried > 12 * 3600000L && ends < now + 6 * 3600000L;
    }

    /** Fetches the lists, then the guide. Call off the screen's thread. */
    private void update(TvDb.Service s, boolean first, boolean rest, Runnable listed) {
        waiting.remove(s.id);
        if (s.folder()) HomeFilms.follow(this, s, home.at(), home.id(), home.token());
        if (!first && (service(s.id) == null || off(s.id))) {      // removed or switched off while this was waiting its turn
            if (status != null && status.id == s.id && !status.over) { status.end(null); doing = null; changed(); }
            return;
        }
        if (status == null || status.over || status.id != s.id) status = new Status(s);
        Status t = status;
        Http.meter.set(t);
        if (t.now == null && s.signs()) t.at(Status.SIGN);
        doing = "Getting your lists";
        at = s.id;
        trouble = null;
        troubles.remove(s.id);
        changed();
        quick.execute(() -> t.had(s, db));
        final String got = rest ? set("got:" + s.id, "") : "";
        if (!rest) keep("got:" + s.id, "");
        prefs.edit().remove("held:" + s.id).apply();
        try {
            boolean[] part = {false};
            final long shelf = HomeFilms.shelf;
            Sync.Progress p = new Sync.Progress() {
                @Override public void at(String w) { t.check(); t.at(w); doing = "Getting " + w.toLowerCase(java.util.Locale.ROOT); changed(); }
                @Override public void count(int n) { t.check(); t.count(n); }
                @Override public void saved(int kind) { stale = true; keep("got:" + s.id, set("got:" + s.id, "") + kind); if (catalog.size() == 0 && (beginning(s) || s.updated == 0)) reload(); }       // whoever just began can start with these
                @Override public void say(String what) { t.check(); t.say(what); }
                @Override public void failed(String why, String brief) { t.check(); part[0] = true; t.failed(why, brief); }
                @Override public void partly() { stale = true; }
            };
            int turn = Net.turn;
            String way = Ways.now(s);
            try {
                sync.update(s, p, got);
                if (part[0] && (Net.moved(turn) || sync.find(s, way) == Ways.MOVED)) sync.update(s, p, set("got:" + s.id, ""));
            } catch (Sync.Problem e) {
                if (t.stopped || !e.kind.equals("server") || !Net.moved(turn) && sync.find(s, way) != Ways.MOVED) throw e;
                sync.update(s, p, set("got:" + s.id, ""));                 // once more over the new network, or at the other address
            }
            keep("got:" + s.id, "");
            if (s.folder()) HomeFilms.came(this, s, shelf);
            t.at(Status.READY);
            load();
            marks.soon();
            news.ahead(catalog.front(Item.SERIES).fresh);
            if (listed != null) listed.run();
            if (!t.stopped && !s.folder()) guide(s, t);      // films have none
        } catch (Status.Stop e) {
            stopped(s, t);
        } catch (Sync.Problem e) {
            if (t.stopped) stopped(s, t);
            else { trouble = e; if (first && !beginning(s)) db.remove(s.id); else troubles.put(s.id, e); services = db.services(); }
        } catch (RuntimeException e) {
            Log.w("Couch", "update failed", e);
            trouble = new Sync.Problem("server", "Something in the lists from this service could not be read.");
            if (first && !beginning(s)) { db.remove(s.id); services = db.services(); } else troubles.put(s.id, trouble);
        } finally {
            Http.meter.remove();
            t.end(trouble == null ? null : trouble.getMessage());
            doing = null;
            changed();
            if (t.again) updateNow(s);
            else if (stale) reload();
        }
    }

    /** What had come in completely is kept, the rest is as before. It does not begin again by itself. */
    private void stopped(TvDb.Service s, Status t) {
        services = db.services();
        if (!t.again) keep("held:" + s.id, true);
    }

    private void guide(TvDb.Service s, Status t) {
        doing = "Getting the guide";
        t.at(Status.GUIDE);
        boolean mine = Http.meter.get() == null;
        if (mine) Http.meter.set(t);
        at = s.id;
        changed();
        try {
            int n, turn = Net.turn;
            String way = Ways.now(s);
            Sync.Progress p = new Sync.Progress() {
                @Override public void at(String w) { }
                @Override public void count(int n) { t.check(); t.count(n); }
                @Override public void say(String what) { t.check(); t.say(what); }
            };
            try { n = sync.guide(s, num("guideback", 3), 5, p); } catch (IOException e) { if (t.stopped || !Net.moved(turn) && sync.find(s, way) != Ways.MOVED) throw e; n = sync.guide(s, num("guideback", 3), 5, p); }
            if (n == 0) t.none("None sent");
            keep("guide:" + s.id, System.currentTimeMillis() + "," + db.guideEnds(s.id));
            if (Log.isLoggable("Couch", Log.DEBUG)) Log.d("Couch", n + " programmes");
        } catch (IOException | RuntimeException e) {
            if (Log.isLoggable("Couch", Log.DEBUG)) Log.d("Couch", "no guide", e);
            keep("guide:" + s.id, System.currentTimeMillis() + "," + db.guideEnds(s.id));
            if (!t.stopped) t.failed("The TV guide from your service could not be read. Channels still play. Try again later, or set another guide link.", "Not updated");
        }
        if (mine) Http.meter.remove();
        doing = null;
        changed();
    }

    /** After a backup was put back. */
    void again() {
        SharedPreferences.Editor e = prefs.edit();
        for (String k : prefs.getAll().keySet()) if (k.matches("(n|got|guide|held):\\d+")) e.remove(k);      // true for the lists that were here, not for the ones to come
        e.apply();
        services = db.services(); catalog = Catalog.empty(); ready = services.isEmpty(); if (!ready) { opening.execute(this::load); slow.execute(this::refreshOld); }
    }

    /** Shows on the screen at once, even when something else has to finish first. */
    void updateNow(TvDb.Service s) {
        if (busy(s) || !waiting.add(s.id)) return;
        if (status == null || status.over) {
            Status t = status = new Status(s);
            if (doing != null) t.say("Finishing something else first");
            doing = "Starting";
            at = s.id;
        }
        changed();
        slow.execute(() -> { if (waiting.remove(s.id)) update(s, false, false, null); });       // unless it was stopped meanwhile
    }

    /** Ends the update of a service, or takes it out of the queue. The lists from before stay. */
    void stop(TvDb.Service s) {
        Status t = status;
        boolean mine = t != null && !t.over && t.id == s.id;
        if (waiting.remove(s.id)) {                                 // nothing has begun yet
            if (mine) { t.halt(); t.end(null); doing = null; }
        } else if (mine) {
            t.again = false;
            t.halt();
        }
        changed();
    }

    /** Ends the update and does it from the beginning. */
    void restart(TvDb.Service s) {
        Status t = status;
        if (!busy(s) || waiting.contains(s.id)) { updateNow(s); return; }
        t.again = true;
        t.halt();
        changed();
        if (t.over && waiting.isEmpty()) updateNow(s);              // it ended by itself in this very moment
    }

    /** Being updated now. */
    boolean busy(TvDb.Service s) { Status t = status; return t != null && !t.over && t.id == s.id; }
    /** Waiting for another one to finish. */
    boolean queued(TvDb.Service s) { return waiting.contains(s.id) && !busy(s); }

    /** Checks a login, saves it and fetches everything. */
    void add(TvDb.Service s, Then<TvDb.Service> then) {
        if (s.id != 0) stop(s);                                     // with the old login
        Status t = new Status(s);
        if (doing != null) t.say("Finishing something else first");
        status = t;
        changed();
        slow.execute(() -> {
            Sync.Problem p = null;
            boolean[] told = {false};
            Http.meter.set(t);
            if (s.signs()) t.at(Status.SIGN);
            try {
                sync.enter(s);
                if (s.name.trim().isEmpty()) s.name = services.isEmpty() ? "My TV" : Store.host(s.server);
                // Home's own films may have come from its records in the same moment.
                if (s.id == 0 && s.folder()) s.id = db.home(s);
                boolean fresh = s.id == 0;
                db.save(s);
                db.way(s.id, s.server);
                db.off(s.id, false);                                // somebody signs in to use it
                services = db.services();
                t.id = s.id;
                status = t;
                if (s.sid.isEmpty()) signed = s.id;                 // one from another device has its name already: nobody typed it here
                changed();
                if (fresh && services.size() == 1) load();
                update(s, fresh, false, () -> { told[0] = true; main.post(() -> then.on(s, null)); });        // the guide can follow while the user goes on
                p = trouble;
            } catch (Sync.Problem e) {
                p = t.stopped ? new Sync.Problem("stopped", "Stopped before the service had answered. Nothing was changed.") : e;
                t.end(t.stopped ? null : e.getMessage());
            } finally {
                Http.meter.remove();
            }
            if (told[0]) return;
            final Sync.Problem why = p;
            main.post(() -> then.on(s, why));
        });
    }

    /** More addresses for the same login, as somebody typed or pasted them. How many were new. */
    int more(TvDb.Service s, String text) {
        int had = Ways.all(s).size();
        s.more += "\n" + text;
        Sync.tidy(s);
        int n = Ways.all(s).size() - had;
        if (n > 0) { db.save(s); services = db.services(); sync.check(s, true); changed(); }
        return n;
    }

    /** Takes one address out; never the last. */
    void less(TvDb.Service s, String address) {
        List<String> l = Ways.all(s);
        if (l.size() < 2 || !l.remove(address)) return;
        String now = Ways.now(s);
        s.server = l.remove(0);
        s.more = android.text.TextUtils.join("\n", l);
        db.save(s);
        if (now.equals(address)) db.way(s.id, s.server);
        services = db.services();
        changed();
    }

    private final java.util.concurrent.atomic.AtomicInteger switches = new java.util.concurrent.atomic.AtomicInteger();
    private final ExecutorService switching = Executors.newSingleThreadExecutor();

    /** Shows a service or leaves it out. Its login, lists and history stay either way. False when it is the only one that is on. */
    boolean use(TvDb.Service s, boolean on) {
        int n = 0;
        for (TvDb.Service x : services) if (!x.off && x.id != s.id) n++;
        if (!on && n == 0) return false;
        s.off = !on;
        if (!on) stop(s); else prefs.edit().remove("held:" + s.id).apply();
        final int turn = switches.incrementAndGet();
        switching.execute(() -> {                                   // kept at once: another load may be reading the services right now
            db.off(s.id, !on);
            opening.execute(() -> { if (turn == switches.get()) load(); });      // two in a row need one new list
            if (on) slow.execute(this::refreshOld);
        });
        changed();
        return true;
    }

    boolean off(int id) { TvDb.Service s = service(id); return s != null && s.off; }
    /** The first one that is on, or null. */
    TvDb.Service first() { for (TvDb.Service s : services) if (!s.off) return s; return null; }
    /** More than one is on, so it helps to say what comes from where. */
    boolean several() { int n = 0; for (TvDb.Service s : services) if (!s.off && sees(s)) n++; return n > 1; }
    /** Whether whoever watches has this one. */
    boolean sees(TvDb.Service s) { java.util.Set<Integer> l = mine; return l == null || l.contains(s.id); }

    void remove(TvDb.Service s, Runnable then) {
        stop(s);
        slow.execute(() -> {
            if (s.jellyfin()) quick.execute(() -> Jellyfin.leave(s));
            home.removed(s);
            db.remove(s.id);
            troubles.remove(s.id);
            services = db.services();
            if (first() == null && !services.isEmpty()) db.off(services.get(0).id, false);       // one is always on
            forget(s.id);
            load();
            main.post(then);
        });
    }
    /** The next service may get the same number, so nothing may be left under it. */
    private void forget(int id) {
        SharedPreferences.Editor e = prefs.edit();
        for (String k : prefs.getAll().keySet()) if (k.startsWith("eps:" + id + ":") || k.equals("n:" + id) || k.equals("got:" + id) || k.equals("guide:" + id) || k.equals("held:" + id) || k.equals("marks:" + id) || k.equals("marked:" + id) || k.equals("films:" + id)) e.remove(k);
        if (set("last", "").startsWith(id + ":")) e.remove("last");
        e.apply();
    }

    // ---- lists the person made; one without titles yet is known only by name

    List<String> lists() {
        List<String> l = db.lists(who());
        for (String s : set("lists:" + who(), "").split("\n")) if (!s.isEmpty() && !l.contains(s)) l.add(s);
        return l;
    }

    /** Keeps the name and returns it as it will be shown. */
    String addList(String name) {
        String s = name.trim();
        if (s.equals(TvDb.MINE) || s.equals(TvDb.FAV)) s = s.substring(0, 1).toUpperCase(java.util.Locale.ROOT) + s.substring(1);
        for (String x : lists()) if (x.equalsIgnoreCase(s)) return x;
        keep("lists:" + who(), set("lists:" + who(), "") + "\n" + s);
        return s;
    }

    void dropList(String name) {
        StringBuilder b = new StringBuilder();
        for (String s : set("lists:" + who(), "").split("\n")) if (!s.isEmpty() && !s.equals(name)) b.append('\n').append(s);
        keep("lists:" + who(), b);
        db.removeList(who(), name);
    }

    String renameList(String from, String to) {
        if (to.trim().equalsIgnoreCase(from)) { db.renameList(who(), from, to.trim()); keep("lists:" + who(), ("\n" + set("lists:" + who(), "") + "\n").replace("\n" + from + "\n", "\n" + to.trim() + "\n").trim()); return to.trim(); }
        String s = addList(to);
        db.renameList(who(), from, s);
        dropList(from);
        return s;
    }

    /** What is on a channel between two times, from whichever version of it has a guide. */
    List<TvDb.Show> shows(Item t, long from, long to) {
        List<TvDb.Show> l = new ArrayList<>();
        for (Item v = t; v != null && l.isEmpty(); v = v.next) {
            long by = v.moved * 60000L;
            l = db.shows(v.service, v.epg, from - by, to - by);
            if (l.isEmpty() && !v.chosen) l = db.shows(v.service, "#" + v.xid, from - by, to - by);
            for (TvDb.Show s : l) { s.start += by; s.stop += by; }
        }
        return l;
    }

    String onNow(Item t) {
        long n = System.currentTimeMillis();
        List<TvDb.Show> l = shows(t, n, n + 1);
        return l.isEmpty() ? "" : l.get(0).title;
    }

    /** Titles that may be shown now: adult ones only after the PIN. */
    boolean ok(Item t) { return (!t.adult || unlocked) && catalog.seen(t) != null; }

    List<Item> favourites() {
        List<Item> l = new ArrayList<>();
        for (TvDb.Saved s : db.saved(who(), TvDb.FAV)) { Item t = catalog.head(catalog.get(s.key)); if (t != null && ok(t)) l.add(t); }
        java.util.Collections.reverse(l);                       // in the order they were added
        return l;
    }

    /** The language to put first: the one chosen for sound, or else the TV's own. */
    int spoken() { return Titles.spoken(set("audiolang", "").isEmpty() ? java.util.Locale.getDefault().getLanguage() : set("audiolang", "")); }

    static String meta(Item t) {
        String m = facts(t), q = t.marks()[0];
        return q.isEmpty() ? m : m.isEmpty() ? q : m + ", " + q;
    }

    /** The same without the picture quality. */
    static String facts(Item t) {
        StringBuilder b = new StringBuilder(kinds(t));
        if (t.rating > 0) b.append(b.length() > 0 ? ", " : "").append("rated ").append(t.rating == (int) t.rating ? "" + (int) t.rating : "" + Math.round(t.rating * 10) / 10f);
        return b.toString();
    }
    /** The year and at most two kinds. */
    static String kinds(Item t) {
        StringBuilder b = new StringBuilder();
        if (t.year > 0) b.append(t.year);
        int n = 0;
        for (int g = 0; g < Titles.GENRES.length - 1 && n < 2; g++) if ((t.genres >> g & 1) == 1 && !(t.kind == Item.MOVIE && Titles.GENRES[g].equals("Movies"))) { b.append(b.length() > 0 ? ", " : "").append(Titles.GENRES[g].toLowerCase(java.util.Locale.ROOT)); n++; }
        return b.toString();
    }

    TvDb.Service service(int id) { for (TvDb.Service s : services) if (s.id == id) return s; return null; }

    /** The first time is under way (Start.java): a service that was accepted then stays, also when its lists do not come, and "Try again" has something to try. */
    private boolean beginning(TvDb.Service s) { return s.id == begun || !set("start", "").isEmpty() && !set("start", "").equals(Start.DONE); }
    /** The very first service, for as long as the app is open: Home shows it already, and says there when its lists do not come. */
    volatile int begun;

    // ---- people

    List<Person> people() {
        List<Person> l = new ArrayList<>();
        try {
            JSONArray a = new JSONArray(set("people", "[]"));
            for (int i = 0; i < a.length(); i++) {
                JSONObject o = a.getJSONObject(i);
                Person p = new Person();
                p.id = o.getInt("id"); p.name = o.getString("name"); p.tone = o.optInt("tone", 0xFF1F7A5A); p.kids = o.optBoolean("kids"); p.face = o.optString("face"); p.all = o;
                p.face = Faces.known(Faces.names(), p.face, p.id);
                p.color = Faces.known(Faces.colours(), o.optString("color"), p.id);
                l.add(p);
            }
        } catch (JSONException ignored) { }
        if (l.isEmpty()) { Person p = new Person(); p.name = "Me"; p.tone = 0xFF1F7A5A; p.face = Faces.of(0); p.color = Faces.colour(0); l.add(p); }
        return l;
    }

    void people(List<Person> l) {
        JSONArray a = new JSONArray();
        try {
            for (Person p : l) {
                JSONObject o = p.all == null ? new JSONObject() : p.all;
                a.put(o.put("id", p.id).put("name", p.name).put("tone", p.tone).put("kids", p.kids).put("face", Faces.keep(Faces.names(), o.optString("face"), p.face, p.id)).put("color", Faces.keep(Faces.colours(), o.optString("color"), p.color, p.id)));
            }
        } catch (JSONException ignored) { }
        keep("people", a.toString());
        Limits.children(this, l);
    }

    /** The number of a new person: any, so that two devices never give the same one to different people (docs/home.md). The first one of all is 0. Nothing may count on small numbers. */
    int newWho() {
        while (true) {
            int n = 1 + new java.security.SecureRandom().nextInt(Integer.MAX_VALUE);
            boolean had = false;
            for (Person p : people()) had |= p.id == n;
            if (!had) return n;
        }
    }

    /** Somebody new, stored at once, in the first colour that nobody has. */
    Person add(String name, String face, boolean kids) { return add(name, face, freeColour(), kids); }
    String freeColour() { List<String> had = new ArrayList<>(); for (Person p : people()) had.add(p.color); return Faces.free(Faces.colours(), had); }
    Person add(String name, String face, String color, boolean kids) {
        List<Person> l = people();
        Person p = new Person();
        p.id = newWho(); p.name = name; p.face = face; p.color = color; p.kids = kids; p.tone = Faces.ground(color);
        l.add(p);
        people(l);
        return p;
    }

    private final ThreadLocal<Integer> as = new ThreadLocal<>();
    /** Does something as if this person sat here, such as making their Home ready while they are only highlighted. On this thread alone, and nothing is stored. */
    <T> T as(Person p, java.util.function.Supplier<T> w) { return as(p.id, w); }
    <T> T as(int id, java.util.function.Supplier<T> w) { as.set(id); try { return w.get(); } finally { as.remove(); } }
    /** Whoever is asked for now is the one who sits here. */
    boolean seated() { return as.get() == null || as.get() == here(); }
    int who() { Integer a = as.get(); return a != null ? a : here(); }
    private int here() { Person p = seeing; return p != null ? p.id : num("who", 0); }

    /** The app as this person has it, until null comes. Nothing done meanwhile is kept. */
    void see(Person p) { seeing = null; keep("seen", ""); unlocked = false; seeing = p; db.still = p == null ? null : p.id; if (!look()) changed(); }
    Person seeing() { return seeing; }

    // ---- what the admin allows (Limits)

    Limits limits() { return limits(who()); }
    Limits limits(int who) { return Limits.of(this, who); }
    /** Whether adult titles are in the lists at all. */
    boolean adults() { return adults(me()); }
    private boolean adults(Person p) { return on("adult", false) && !p.kids && !limits(p.id).young(); }
    private String view(Person p) { return adults(p) + limits(p.id).where(); }
    /** The lists that are open are right for this person too. */
    boolean same(Person p) { return services.isEmpty() || view(p).equals(asked); }
    /** Takes away what is shown at once when it is not what whoever sits here may see, and reads the lists again. */
    private boolean look() {
        if (services.isEmpty() || asked == null || same(me())) return false;
        catalog = Catalog.empty();
        ready = false;
        if (discover != null) discover.forget();
        reload();
        return true;
    }
    /** Limits were changed, here or on another device. */
    void limited() { if (!look()) changed(); }

    /** Who decides about services, people, devices and limits: the one marked, the smaller number of two, and the first person when nobody is. */
    int admin() { try { return admin(new JSONArray(set("people", "[]"))); } catch (JSONException e) { return 0; } }
    static int admin(JSONArray people) {
        int marked = Integer.MAX_VALUE, first = Integer.MAX_VALUE;
        for (int i = 0; i < people.length(); i++) { JSONObject o = people.optJSONObject(i); int id = o.optInt("id"); first = Math.min(first, id); if (o.optBoolean("admin")) marked = Math.min(marked, id); }
        return marked < Integer.MAX_VALUE ? marked : people.length() > 0 ? first : 0;
    }
    /** From now on this person decides, and nobody else. */
    void admin(Person p) {
        List<Person> l = people();
        Pins.settle(this);                                          // the old PIN stays with whoever had it
        try { for (Person x : l) if (x.all != null) x.all.put("admin", x.id == p.id); } catch (JSONException e) { throw new IllegalStateException(e); }
        people(l);
        db.keep("limit|" + p.id, null);
        limited();
    }
    /** With all that is theirs. Never the admin. */
    void remove(Person p) {
        if (p.id == admin()) return;
        List<Person> l = people();
        for (int i = l.size() - 1; i >= 0; i--) if (l.get(i).id == p.id) l.remove(i);
        people(l);
        db.forget(p.id);
        home.records.gone(p.id);
        prefs.edit().remove("pin:" + p.id).remove("child:" + p.id).apply();
        java.io.File[] f = c.getNoBackupFilesDir().listFiles((d, n) -> n.startsWith("lists." + p.id));
        if (f != null) for (java.io.File x : f) x.delete();
    }
    boolean isAdmin() { return admin(me().id); }
    /** Beside the marked one there may be others. Only a Home names them, and only as long as this TV belongs to it. */
    boolean admin(int who) { return who == admin() || home.records.ruling().contains(who); }
    List<Person> admins() { List<Person> l = new ArrayList<>(); for (Person p : people()) if (admin(p.id)) l.add(p); return l; }
    Person me() { List<Person> l = people(); for (Person p : l) if (p.id == who()) return p; return l.get(0); }

    void become(Person p) { if (!sit(p)) changed(); }

    /** The same without telling the pages, for one that is made for this person already. True when the lists have to be read again. */
    boolean sit(Person p) {
        seeing = null;
        db.still = null;
        entered = let == p.id || entered == p.id || !hasPin(p.id) ? p.id : -1;
        let = -1;
        if (p.id != num("who", 0)) ChannelsScreen.forget();
        keep("who", p.id);
        unlocked = false;
        if (look()) return true;
        if (!ready || catalog.linedFor == p.id) return false;
        ChannelRules r = home.records.rules(p.id);
        if (catalog.line() == null && r.empty()) { rules = r; catalog.linedFor = p.id; return false; }
        lined();                                                    // the same lists, but they hid and moved other channels
        return true;
    }

    /** Somebody with a PIN is here by name only, and has not typed it: MainActivity shows nothing but the question then. */
    boolean locked() { int w = num("who", 0); return entered != w && hasPin(w); }
    /** Their PIN was typed, or is not needed: they may sit down. */
    void let(Person p) { let = p.id; }
    /** The TV was left alone: the PIN is asked again. */
    void leave() { let = -1; if (hasPin(num("who", 0))) entered = -1; }

    // ---- PIN

    /** Without a name it is the admin's. */
    boolean hasPin() { return hasPin(admin()); }
    boolean hasPin(int who) { return Pins.has(this, who); }
    boolean pinIs(String typed) { for (Person p : admins()) if (Pins.is(this, p.id, typed)) return true; return false; }
    void pin(String digits) { pin(admin(), digits); }
    void pin(int who, String digits) { Pins.set(this, who, digits); if (who == num("who", 0)) entered = who; }

    String hash(String digits) {
        String salt = set("salt", "");
        if (salt.isEmpty()) keep("salt", salt = java.util.UUID.randomUUID().toString());
        try {
            return android.util.Base64.encodeToString(java.security.MessageDigest.getInstance("SHA-256").digest((salt + digits).getBytes()), android.util.Base64.NO_WRAP);
        } catch (java.security.NoSuchAlgorithmException e) {
            throw new IllegalStateException(e);
        }
    }

    // ---- outside services; tests in the emulator point these at a stand-in

    /** In an emulator or a test. Such a TV looks for nobody by itself: the network it is in belongs to somebody, and so does the Home there. */
    static boolean trial() { return Build.PRODUCT.startsWith("sdk") || "robolectric".equals(Build.FINGERPRINT); }
    String base(String name, String real) {
        String test = trial() ? set("test." + name, "") : "";
        return test.isEmpty() ? real : test;
    }

    static String clock(long t) { return new java.text.SimpleDateFormat("H:mm", java.util.Locale.US).format(new java.util.Date(t)); }

    static String day(long t) {
        java.util.Calendar a = java.util.Calendar.getInstance(), b = java.util.Calendar.getInstance();
        b.setTimeInMillis(t);
        int d = Math.round((midnight(b) - midnight(a)) / 86400000f);
        return d == 0 ? "today" : d == 1 ? "tomorrow" : d == -1 ? "yesterday" : new java.text.SimpleDateFormat("EEEE", java.util.Locale.US).format(new java.util.Date(t));
    }

    static long midnight(java.util.Calendar c) {
        java.util.Calendar d = (java.util.Calendar) c.clone();
        d.set(java.util.Calendar.HOUR_OF_DAY, 0); d.set(java.util.Calendar.MINUTE, 0); d.set(java.util.Calendar.SECOND, 0); d.set(java.util.Calendar.MILLISECOND, 0);
        return d.getTimeInMillis();
    }

    /** "2026-12-14" as "14 Dec 2026"; nothing for what is not a day. */
    static String day(String s) {
        java.util.regex.Matcher m = java.util.regex.Pattern.compile("((?:19|20)\\d\\d)-(\\d\\d?)-(\\d\\d?)(?:\\D.*)?").matcher(s == null ? "" : s.trim());
        if (!m.matches() || m.group().startsWith("1970-01-01")) return "";
        int d = Integer.parseInt(m.group(3)), n = Integer.parseInt(m.group(2));
        return d < 1 || d > 31 || n < 1 || n > 12 ? "" : d + " " + "Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec".split(" ")[n - 1] + " " + m.group(1);
    }

    /** When something came: "today", "yesterday", "14 Dec", or with the year when it is another one. */
    static String date(long t) {
        java.util.Calendar now = java.util.Calendar.getInstance(), c = java.util.Calendar.getInstance();
        c.setTimeInMillis(t);
        boolean year = now.get(java.util.Calendar.YEAR) == c.get(java.util.Calendar.YEAR);
        if (year && now.get(java.util.Calendar.DAY_OF_YEAR) == c.get(java.util.Calendar.DAY_OF_YEAR)) return "today";
        now.add(java.util.Calendar.DAY_OF_YEAR, -1);
        if (now.get(java.util.Calendar.YEAR) == c.get(java.util.Calendar.YEAR) && now.get(java.util.Calendar.DAY_OF_YEAR) == c.get(java.util.Calendar.DAY_OF_YEAR)) return "yesterday";
        return new java.text.SimpleDateFormat(year ? "d MMM" : "d MMM yyyy", java.util.Locale.US).format(c.getTime());
    }

    /** Whole minutes, as on every other device: 1:30 is "1 min". */
    static String minutes(int seconds) {
        int m = Math.max(1, seconds / 60);
        return m >= 60 ? m / 60 + " h" + (m % 60 == 0 ? "" : " " + m % 60 + " min") : m + " min";
    }

    static String bytes(long b) { return b >= 1L << 30 ? String.format(java.util.Locale.US, "%.1f GB", b / (double) (1L << 30)) : Math.max(1, b >> 20) + " MB"; }
}
