package dev.couch.browser;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;

/** The episodes of a show as they are here, and what can be done with them: the same on the show's page, on that of a season and of an episode. */
final class Episodes {
    final MainActivity app;
    private final Tv tv;
    final Item show, from;
    final List<Play.Episode> all;
    private Map<String, TvDb.Watched> seen;

    /** "from" is the version whose files play. */
    Episodes(MainActivity app, Item show, Item from, List<Play.Episode> all) { this.app = app; tv = app.tv; this.show = show; this.from = from; this.all = all; look(); }

    /** What was watched, read anew. */
    void look() { seen = Play.seen(tv, show); }
    TvDb.Watched watched(Play.Episode e) { return seen.get(e.season + "x" + e.num); }
    boolean done(Play.Episode e) { TvDb.Watched w = watched(e); return w != null && w.done; }
    /** Where it goes on, in seconds, or 0 for the beginning. */
    int resume(Play.Episode e) { TvDb.Watched w = watched(e); return w == null || w.done || w.pos <= 30 ? 0 : w.pos; }
    float part(Play.Episode e) { TvDb.Watched w = watched(e); return w == null ? 0 : w.done ? 1 : w.pos > 30 && w.len > 0 ? w.pos / (float) w.len : 0; }

    /** A name of its own, or "": many services only send "Episode 5" or the name of the file. */
    static String title(Play.Episode e) { return e.title.matches("(?i)(episode|folge|ep\\.?|e)?\\s*0*" + e.num) ? "" : e.title; }
    static String name(Play.Episode e) { return e.num + ". " + (e.title.isEmpty() ? "Episode " + e.num : e.title); }

    /** The one that is meant here among those the open places know: by its name first, then by its number, unless the days say it is another one. */
    static Seasons.Episode told(Play.Episode e, List<Seasons.Episode> l) {
        String name = Titles.same(title(e));
        if (!name.isEmpty()) for (Seasons.Episode x : l) if (x.season == e.season && Titles.same(x.name).equals(name)) return x;
        Long day = Deep.day(e.day);
        for (Seasons.Episode x : l) if (x.season == e.season && x.number == e.num) {
            Long other = Deep.day(x.date);
            return day != null && other != null && Math.abs(day - other) > 3 && !name.isEmpty() && !x.name.isEmpty() ? null : x;
        }
        return null;
    }
    int find(int season, int number) { for (int i = 0; i < all.size(); i++) if (all.get(i).season == season && all.get(i).num == number) return i; return -1; }

    // ---------------------------------------------------------------- playing

    /** In the version that was watched last, when it has this episode. */
    void start(Page page, int n, int at) {
        Item last = Play.last(tv, show);
        if (last == null || last == from) { app.watch(Play.episode(tv, show, from, all, n).ask(), at * 1000L); return; }
        app.say("Opening\u2026", R.drawable.ic_play, 6000);
        tv.atOnce(() -> Play.wanted(tv, show, from, all, n), (p, why) -> {
            if (page.closed || app.screen() != page) return;
            app.hush();
            if (p != null) app.watch(p.ask(), at * 1000L);
        });
    }

    /** What is not needed every day. "then" draws the page again. */
    void options(Page page, int n, Runnable then) {
        Play.Episode e = all.get(n);
        boolean done = done(e);
        List<SidePanel.Item> o = new ArrayList<>();
        if (resume(e) > 0) o.add(new SidePanel.Item("Play from the start", R.drawable.ic_play, null, () -> start(page, n, 0)));
        o.add(new SidePanel.Item(done ? "Mark as not watched" : "Mark as watched", R.drawable.ic_check, null, () -> { if (done) forget(e); else watchedNow(e); look(); then.run(); }));
        o.add(new SidePanel.Item("Mark everything up to here", R.drawable.ic_check, null, () -> { for (int k = 0; k <= n; k++) watchedNow(all.get(k)); look(); then.run(); }));
        app.openPanel(name(e), show.name, o);
    }
    private void forget(Play.Episode e) {
        for (Item v = show; v != null; v = v.next) for (TvDb.Watched x : tv.db.parts(tv.who(), v.key()).values()) if (Play.place(x).equals(e.season + "x" + e.num)) tv.db.unwatch(tv.who(), x.key);
    }
    private void watchedNow(Play.Episode e) {
        TvDb.Watched w = new TvDb.Watched();
        w.key = e.key(show); w.parent = show.key(); w.title = show.name; w.sub = e.place(); w.icon = tv.db.more(show.id)[0]; w.kind = Item.SERIES; w.len = w.pos = e.secs; w.time = System.currentTimeMillis(); w.done = true;
        tv.db.watch(tv.who(), w);
    }

    // ---------------------------------------------------------------- their order

    private String key() { return "turned:" + tv.who() + ":" + show.key(); }
    private String title() { TvDb.Service s = tv.service(show.service); return s == null || s.sid.isEmpty() ? null : s.sid + ":2:" + show.xid; }
    /** Newest first: kept for this show and this person, on every device. Only on this TV for a service that has not said its name. */
    boolean turned() { return tv.set(key(), "").equals("1") || title() != null && tv.newestFirst(title(), show.name, show.year); }
    void turn() {
        boolean yes = !turned();
        tv.keep(key(), yes && title() == null ? "1" : "");
        if (title() != null) tv.newestFirst(title(), show.name, show.year, yes);
    }
    /** The places of a season's episodes in "all", in that order. */
    List<Integer> of(int season) {
        List<Integer> l = new ArrayList<>();
        for (int i = 0; i < all.size(); i++) if (all.get(i).season == season) l.add(i);
        if (turned()) java.util.Collections.reverse(l);
        return l;
    }
}
