package dev.couch.browser;

import org.json.JSONException;
import org.json.JSONObject;

import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Collection;
import java.util.Collections;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/** Which episodes of a show came last to the user's service. The lists only say that something changed; this asks once for each change, and keeps it. */
final class News {
    static final class New {
        int season, to, first, last;
        String title = "", day = "";
        /** In milliseconds. */
        long added;

        /** For a tile: "S2 E5", "S2 E1-8", "S1-3". */
        String brief() { return to > season ? "S" + season + "\u2013" + to : "S" + season + " E" + first + (last > first ? "\u2013" + last : ""); }
        String words() {
            if (to > season) return "Seasons " + season + " to " + to;
            return (season == 0 ? "Special" : "Season " + season + ", episode") + (last > first ? "s " + first + " to " + last : " " + first) + (title.isEmpty() || last > first ? "" : ", " + title);
        }
        /** "Added today, released 14 Dec 2026". */
        String dates() {
            String r = day.compareTo(new java.text.SimpleDateFormat("yyyy-MM-dd", java.util.Locale.US).format(new java.util.Date())) > 0 ? "" : Tv.day(day);      // some services write a day that is still to come
            return added <= 0 ? r.isEmpty() ? "" : "Released " + r : "Added " + Tv.date(added) + (r.isEmpty() ? "" : ", released " + r);
        }
        /** For a tile: the episode, and when it came. */
        String label() { return brief() + (added > 0 ? "  " + Tv.date(added).replace("yesterday", new java.text.SimpleDateFormat("d MMM", java.util.Locale.US).format(new java.util.Date(added))).replaceFirst("^\\d+ (\\w+ \\d{4})$", "$1") : ""); }

        String json() throws JSONException { return new JSONObject().put("s", season).put("t", to).put("f", first).put("l", last).put("n", title).put("d", day).put("a", added).toString(); }
        static New of(JSONObject o) {
            New n = new New();
            n.season = o.optInt("s"); n.to = o.optInt("t"); n.first = o.optInt("f"); n.last = o.optInt("l"); n.title = o.optString("n"); n.day = o.optString("d"); n.added = o.optLong("a");
            return n;
        }
    }
    interface Got { void on(New n); }
    private static final class Job { Item t; int who; final List<Got> then = new ArrayList<>(); }

    private final Tv tv;
    final Map<String, New> known = Collections.synchronizedMap(new HashMap<>());
    private final Map<String, Long> failed = Collections.synchronizedMap(new HashMap<>());
    private final ArrayDeque<Job> jobs = new ArrayDeque<>();
    private Thread worker;

    News(Tv tv) { this.tv = tv; }

    /** With the time of the change in it: a newer change is another question. */
    static String key(Item t) { return "new:" + t.key() + ":" + t.added; }

    /** Of a library not everybody sees the same episodes. */
    private String mine(Item t) {
        for (Item v = t; v != null; v = v.next) { TvDb.Service s = tv.service(v.service); if (s != null && s.library()) return key(t) + "@" + tv.who(); }
        return key(t);
    }

    /** What is known already, or null. */
    New of(Item t) {
        if (t == null || t.kind != Item.SERIES) return null;
        String k = mine(t);
        New n = known.get(k);
        if (n != null) return n;
        String had = tv.db.info(k, Long.MAX_VALUE / 2);
        if (had == null) return null;
        try { known.put(k, n = New.of(new JSONObject(had))); } catch (JSONException e) { return null; }
        return n;
    }

    /** Shown somewhere today, but the service got nothing of it for two weeks: no news here. What is not known yet stays. */
    boolean old(Item t) { New n = of(t); return n != null && n.added < System.currentTimeMillis() - 14 * 86400000L; }

    /** For what is on the screen: asked before everything else. */
    void want(Item t, Got then) {
        if (t == null || t.kind != Item.SERIES) return;
        New n = of(t);
        if (n != null) then.on(n); else add(t, then);
    }

    /** For what will be looked at soon. Not on the screen's thread. */
    void ahead(Collection<Item> l) { for (Item t : l) if (t != null && t.kind == Item.SERIES && of(t) == null) add(t, null); }

    private void add(Item t, Got then) {
        Long bad = failed.get(mine(t));
        if (bad != null && System.currentTimeMillis() - bad < 600000) return;
        synchronized (jobs) {
            Job j = null;
            int who = tv.who();
            for (Job x : jobs) if (x.t == t && x.who == who) j = x;
            if (j == null) { j = new Job(); j.t = t; j.who = who; if (then == null) jobs.addLast(j); }
            if (then != null) { j.then.add(then); jobs.remove(j); jobs.addFirst(j); }
            while (jobs.size() > 160) jobs.removeLast();
            if (worker != null) return;
            worker = new Thread(this::work, "news");
            worker.setPriority(Thread.MIN_PRIORITY);
            worker.start();
        }
    }

    private void work() {
        while (true) {
            Job j;
            synchronized (jobs) { j = jobs.pollFirst(); if (j == null) { worker = null; return; } }
            final New got = tv.as(j.who, () -> find(j.t));
            if (got != null && !j.then.isEmpty()) tv.main.post(() -> { for (Got g : j.then) g.on(got); });
        }
    }

    private New find(Item t) {
        New n = of(t);
        String k = mine(t);
        if (n == null) try {
            n = ask(t);
            if (n != null) Tv.log("news: " + n.brief() + ", " + n.dates(), null);
            if (n != null) { known.put(k, n); tv.db.info(k, n.json()); } else failed.put(k, System.currentTimeMillis());
        } catch (Exception e) { failed.put(k, System.currentTimeMillis()); Tv.log("news", e); }
        return n;
    }

    private New ask(Item t) throws Exception {
        // The first of several versions carries the time of the latest change; the one it comes from has the episode.
        Item from = t;
        for (Item v = t.next; v != null; v = v.next) if (v.added == t.added) { from = v; break; }
        TvDb.Service s = tv.service(from.service);
        if (s == null) return null;
        List<Play.Episode> l = s.tells() ? Play.episodes(tv.sync.series(s, from), from.name) : Play.episodes(tv, from);
        Play.dates(tv, t, l, false);
        return latest(l, t.added * 1000L);
    }

    /** Several that came together, such as a whole season, are one piece of news. */
    static New latest(List<Play.Episode> l, long changed) {
        if (l.isEmpty()) return null;
        long max = 0;
        for (Play.Episode e : l) max = Math.max(max, e.added);
        Play.Episode end = null;
        New n = new New();
        if (max == 0) {
            for (Play.Episode e : l) if (end == null || e.season > 0) end = e;                  // in order, and specials are not the latest
            n.season = n.to = end.season; n.first = n.last = end.num;
            n.added = changed;
        } else {
            n.season = Integer.MAX_VALUE;
            for (Play.Episode e : l) if (e.added > max - 6 * 3600000L) { n.season = Math.min(n.season, e.season); n.to = Math.max(n.to, e.season); end = e; }
            n.first = Integer.MAX_VALUE;
            for (Play.Episode e : l) if (e.added > max - 6 * 3600000L && e.season == n.to) { n.first = Math.min(n.first, e.num); n.last = Math.max(n.last, e.num); }
            if (n.season == 0 && n.to > 0) n.season = 1;                                          // everything at once, with its specials
            n.season = Math.min(n.season, n.to);
            n.added = max;
        }
        n.title = end.title;
        n.day = end.day;
        return n;
    }
}
