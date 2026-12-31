package dev.couch.browser;

import android.database.Cursor;

import java.util.Locale;

/** How far a service is with loading, step by step. Written by the thread that loads, read by the screen. */
final class Status implements Sync.Progress {
    static final int WAIT = 0, RUN = 1, DONE = 2, FAIL = 3, NONE = 4;
    static final String SIGN = "Sign in", READY = "Getting ready", GUIDE = "TV guide";

    static final class Step {
        final String name;
        final int icon, share;
        volatile int state, count, before;
        volatile String why, said, brief;
        Step(String name, int icon, int share) { this.name = name; this.icon = icon; this.share = share; }
    }

    /** Thrown where an update can end without harm, once somebody asked for it. */
    static final class Stop extends RuntimeException { Stop() { super("stopped", null, false, false); } }

    /** Somebody asked to stop this one, and maybe to begin again after it. */
    volatile boolean stopped, again;
    private final java.util.Set<okhttp3.Call> calls = java.util.concurrent.ConcurrentHashMap.newKeySet();

    /** From any thread. What waits for the network ends at once, the rest at the next title. */
    void halt() { stopped = true; for (okhttp3.Call c : calls) c.cancel(); }
    void check() { if (stopped) throw new Stop(); }
    void opened(okhttp3.Call c) { calls.add(c); if (stopped) c.cancel(); }
    void closed(okhttp3.Call c) { calls.remove(c); }

    volatile int id;
    final String service;
    final Step[] steps;
    volatile Step now;
    /** Bytes of the list being fetched. total is 0 when the server does not say. */
    volatile long read, total;
    /** A long list comes in whole first (the first half of its step) and is read from a file then (the second half). */
    volatile boolean whole, file;
    volatile boolean over;
    volatile long ended;
    volatile String trouble;
    /** What is happening right now, and since when. */
    private volatile String note = "Starting", server = "";
    private volatile long noted = System.currentTimeMillis(), waits;
    final long began = noted;

    /** Only the guide, when the lists are still good. */
    static Status guide(TvDb.Service s) { return new Status(s, new Step[]{new Step(GUIDE, R.drawable.ic_calendar, 100)}); }

    private Status(TvDb.Service s, Step[] steps) { id = s.id; service = s.name.trim().isEmpty() ? "your TV" : s.name; this.steps = steps; }

    Status(TvDb.Service s) {
        id = s.id;
        service = s.name.trim().isEmpty() ? "your TV" : s.name;
        steps = s.signs() ? new Step[]{new Step(SIGN, R.drawable.ic_key, 3), new Step("Channels", R.drawable.ic_tv, 12), new Step("Movies", R.drawable.ic_film, 40), new Step("Shows", R.drawable.ic_shows, 20), new Step(READY, R.drawable.ic_layers, 10), new Step(GUIDE, R.drawable.ic_calendar, 15)}
                : s.folder() ? new Step[]{new Step("Films", R.drawable.ic_film, 80), new Step(READY, R.drawable.ic_layers, 20)}
                : new Step[]{new Step("Playlist", R.drawable.ic_link, 65), new Step(READY, R.drawable.ic_layers, 15), new Step(GUIDE, R.drawable.ic_calendar, 20)};
    }

    /** How much there was the last time, to tell how far it is. Takes a moment with long lists, so not on the screen's thread. */
    Status had(TvDb.Service s, TvDb db) {
        if (s.id == 0) return this;
        try (Cursor c = db.getReadableDatabase().rawQuery("SELECT kind,COUNT(*) FROM item WHERE service=? GROUP BY kind", new String[]{"" + s.id})) {
            while (c.moveToNext()) if (s.signs()) steps[1 + c.getInt(0)].before = c.getInt(1); else steps[0].before += c.getInt(1);
        }
        return this;
    }

    @Override public void say(String what) { note = what; noted = System.currentTimeMillis(); waits = 0; }
    /** Asked a server, which has not answered yet. */
    void calling(String host) {
        Step s = now;
        server = host;
        say("Looking for " + host);
    }
    void connecting() { say("Connecting to " + server); }
    /** The question is out; now it is up to them. */
    void sent() {
        Step s = now;
        say(s == null || s.name.equals(SIGN) ? "Login sent to " + server : "Asked " + server + " for " + (s.name.equals(GUIDE) ? "the TV guide" : s.name.toLowerCase(Locale.ROOT)));
        waits = noted;
    }
    /** The service knows this login. */
    void signed(TvDb.Service s) {
        String until = s.expires > 0 ? ", until " + new java.text.SimpleDateFormat("d MMMM yyyy", Locale.US).format(new java.util.Date(s.expires)) : "";
        if (steps[0].name.equals(SIGN)) steps[0].said = "Accepted" + until;
        say("Signed in");
    }
    void answered() { say("Connected"); }

    /** One line about this very moment, such as "Receiving movies, 3.2 MB". */
    String live() {
        long gone = (System.currentTimeMillis() - noted) / 1000;
        Step s = now;
        if (over) return trouble != null ? trouble : stopped ? "Stopped" : "Done";
        if (stopped) return again ? "Stopping, then it starts again" : "Stopping";
        if (waits > 0) return gone < 5 ? note : "Waiting for " + server + " to answer, " + gone + " s";
        if (s != null && read > 0 && note.equals("Connected")) {
            String what = s.name.equals(SIGN) ? "Checking your login" : file ? "Adding " + (s.name.equals(GUIDE) ? "the TV guide" : "your " + s.name.toLowerCase(Locale.ROOT)) : "Receiving " + (s.name.equals(GUIDE) ? "the TV guide" : s.name.toLowerCase(Locale.ROOT));
            return what + (s.name.equals(SIGN) || file ? "" : ", " + size());
        }
        return note + (gone >= 5 ? ", " + gone + " s" : "");
    }

    private String size() { return read < 100 << 10 ? Math.max(1, read >> 10) + " KB" : String.format(Locale.US, "%.1f MB", read / 1048576f); }

    /** Time since the start, "0:07". */
    String clock() { long t = Math.max(0, (over ? ended : System.currentTimeMillis()) - began) / 1000; return t / 60 + ":" + (t % 60 < 10 ? "0" : "") + t % 60; }

    @Override public void at(String name) {
        Step was = now;
        if (was != null && was.state == RUN) was.state = DONE;
        read = total = 0;
        whole = file = false;
        say(name.equals(READY) ? "Sorting your titles" : name.equals(GUIDE) ? "Asking for the TV guide" : name.equals(SIGN) ? "Signing in" : "Asking for " + (name.equals("Playlist") ? "the playlist" : name.toLowerCase(Locale.ROOT)));
        for (Step s : steps) if (s.name.equals(name)) { s.state = RUN; now = s; }
    }
    @Override public void count(int n) { if (now != null) now.count = n; }
    @Override public void failed(String why, String brief) { if (now != null) { now.why = why; now.brief = brief; now.state = FAIL; } }
    void none(String why) { if (now != null) { now.why = why; now.state = NONE; } }

    void end(String trouble) {
        if (now != null && (now.state == RUN || stopped)) { now.state = trouble != null ? FAIL : stopped ? NONE : DONE; now.why = trouble == null ? "Stopped" : trouble; }
        this.trouble = trouble;
        ended = System.currentTimeMillis();
        over = true;
    }

    /** How much of a running step is done, or -1 when nobody can tell. */
    float part(Step s) {
        if (s.state != RUN) return s.state == WAIT || s.state == NONE && stopped && s == now ? 0 : 1;
        long t = total;
        if (file) return t > 0 ? 0.5f + Math.min(0.5f, read / (float) t / 2) : 0.5f;
        if (whole) return t > 0 ? Math.min(0.5f, read / (float) t / 2) : -1;
        if (s.count == 0 && !s.name.equals(GUIDE)) return -1;
        return t > 0 ? Math.min(1, read / (float) t) : s.before > 0 ? Math.min(0.97f, s.count / (float) s.before) : -1;
    }

    float all() {
        float sum = 0;
        for (Step s : steps) sum += s.share * Math.max(0, part(s));
        return sum / 100;
    }

    /** What went wrong, or null. */
    String wrong() {
        if (trouble != null) return trouble;
        for (Step s : steps) if (s.state == FAIL) return s.why;
        return null;
    }

    static String number(int n) { return String.format(Locale.US, "%,d", n); }

    /** "Movies 45%", for the top bar. */
    String words() {
        Step s = now;
        if (stopped) return over ? "Stopped" : "Stopping";
        if (s == null) return over ? "Done" : "Starting";
        float p = part(s);
        return s.name + (p >= 0 ? " " + Math.round(p * 100) + "%" : s.count > 0 ? " " + number(s.count) : "");
    }

    private boolean known() { for (Step s : steps) if (s.before > 0) return true; return false; }

    String detail(Step s) {
        float p = part(s);
        switch (s.state) {
            case WAIT: return !over ? "Waiting" : stopped && known() ? "As before" : "Not loaded";
            case RUN: return (s.count > 0 ? number(s.count) : p < 0 ? whole && read > 0 ? size() : "Asking" : "") + (p >= 0 ? (s.count > 0 ? ", " : "") + Math.round(p * 100) + "%" : "\u2026");
            case DONE: return s.said != null ? s.said : s.count > 0 ? number(s.count) : "Done";
            case NONE: return s.why;
            default: return s.brief != null ? s.brief : s.name.equals(SIGN) ? "Not signed in" : known() ? "Not updated" : "Not loaded";
        }
    }
}
