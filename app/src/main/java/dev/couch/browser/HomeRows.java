package dev.couch.browser;

import android.graphics.Bitmap;

import java.util.ArrayList;
import java.util.Collections;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;

/**
 * What Home shows, made ready away from the screen's thread and kept for each person: a page that opens only draws it.
 * What was watched last is read when Home opens, as it must be right at once; everything else is made again when the lists, the guide, the suggestions or the evening changed.
 */
final class HomeRows {
    static final String CONTINUE = "Continue", CHANNELS = "Channels you watch", TOP = "Top 10 this week", FILMS = "Films for you", SHOWS = "Shows for you", CINEMAS = "Soon in cinemas", NOW = "On now", TONIGHT = "Films on TV tonight",
            SPORT = "Sport today", NEW = "New films", EPISODES = "New episodes", APPS = "Streaming services", AWARDS = "Award winners", SHORT = "Short enough for tonight", SEEN_FILMS = "Films you watched", SEEN_SHOWS = "Shows you watched";
    /** From top to bottom. The other app has the same rows in the same order. What fits the time of year stands before "Soon in cinemas". */
    static final List<String> ORDER = java.util.Arrays.asList(CONTINUE, CHANNELS, TOP, FILMS, SHOWS, "Christmas movies", "Scary movies", CINEMAS, NOW, SPORT, TONIGHT, NEW, EPISODES, APPS, AWARDS, SHORT, SEEN_FILMS, SEEN_SHOWS);

    /** One tile, whatever it stands for. What it does is found out when it is pressed, so one that is kept holds on to no page. */
    static final class Entry {
        String key, name, label, sub = "", story = "", url, picture, page;
        Discover.Card card;
        /** For the first start: the poster of a suggestion, next to the words. */
        String scene;
        Map<String, String> marks;
        /** Pictures of it that did not come. */
        Set<String> none;
        /** The title in the service; a channel; a new show. */
        Item item, preview, fresh;
        /** The new episode, on the picture. */
        String note = "";
        /** The channel's logo, beside a film. */
        String logo;
        /** "Out now", above the name. */
        String badge = "";
        Bitmap mark;
        int tone, icon;
        float part;
        boolean channel;
        /** Which sport a match is of. */
        String sport = "";
        /** What is on there, as far as it is known. */
        TvDb.Show show;
        Soon.Film film;
        Soon.Airing airing;
        Games.Game game;
        From app;
        byte kind;
        Runnable press, more, play;
    }

    static final class Row {
        final String name, note;
        final int type;
        final List<Entry> all;
        Row(String name, String note, int type, List<Entry> all) { this.name = name; this.note = note; this.type = type; this.all = all; }
    }

    // ---------------------------------------------------------------- what is kept

    static final class Kept {
        private final Tv tv;
        private final Discover d;
        private final Map<Integer, HomeRows> by = new LinkedHashMap<Integer, HomeRows>() { @Override protected boolean removeEldestEntry(Map.Entry<Integer, HomeRows> e) { return size() > 4; } };
        private final Set<Integer> making = new java.util.HashSet<>();
        /** What was on each channel when somebody looked last, so that it is there at once the next time. */
        final Map<Item, TvDb.Show> on = Collections.synchronizedMap(new LinkedHashMap<Item, TvDb.Show>() { @Override protected boolean removeEldestEntry(Map.Entry<Item, TvDb.Show> e) { return size() > 400; } });
        Kept(Tv tv, Discover d) { this.tv = tv; this.d = d; }

        /** What is there for who sits here now, or null. Never what was made from other lists. */
        synchronized HomeRows now() { HomeRows r = by.get(tv.who()); return r != null && r.of == tv.catalog && r.kids == tv.me().kids ? r : null; }

        /** Makes them again behind the scenes, if anything is different by now. `then` hears of it when there is something else to show. */
        void refresh(String watched, Runnable then) {
            final int who = tv.who();
            final HomeRows had = now();
            final String is = stamp(), all = is + watched;
            // One that is poor is made again, but not each time the page is drawn: a small service never has more.
            boolean lately = had != null && had.made > 0 && had.stamp.startsWith(all) && android.os.SystemClock.elapsedRealtime() - had.made < Math.max(quiet, 5000);
            if (!tv.ready || tv.catalog.isEmpty() || lately || had != null && had.stamp.equals(all) && !had.poor()) return;
            synchronized (this) { if (!making.add(who)) return; }
            Tv.Person p = null;
            for (Tv.Person x : tv.people()) if (x.id == who) p = x;
            final Tv.Person me = p;
            final Tv.Work<HomeRows> make = () -> {
                try {
                    if (me == null) return null;
                    HomeRows was = had;
                    if (was == null) was = tv.as(me, () -> read()) ? by(who) : null;      // the lists were there before Home was
                    if (was != null && was != had) { if (was.stamp.equals(all) && !was.poor()) return was; tv.main.post(then); }
                    final HomeRows from = was;
                    HomeRows r = tv.as(me, () -> new HomeRows(tv, d, from));
                    r.stamp = r.failed ? all + POOR : all;
                    r.made = android.os.SystemClock.elapsedRealtime();
                    synchronized (this) { by.put(who, r); }
                    Keep.home(r.of, who, all, r.kids, r.hero, r.rows);
                    return r;
                } finally { synchronized (this) { making.remove(who); } }
            };
            final Tv.Then<HomeRows> done = (r, why) -> {
                // The lists were read again meanwhile: this one is not shown, and nobody else asks for another.
                if (r != null && tv.who() == who && now() == null) { refresh(watched, then); return; }
                if (r != null && (had == null || !had.stamp.startsWith(is) || had.poor())) then.run();
                if (r != null && !r.poor()) tries = 0;
                else if (tries++ < 3) tv.main.postDelayed(() -> { if (tv.who() == who) refresh(watched, then); }, Math.max(quiet * 3, 5500) * tries);      // whatever did not answer may do so in a moment
            };
            // With something to show already, this waits until the start is over, and then runs behind everything else.
            if (had == null) tv.ask(make, done); else tv.main.postDelayed(() -> tv.calmly(make, done), Math.max(0, born + quiet - android.os.SystemClock.elapsedRealtime()));
        }
        /** For so long after the start the app is left in peace. */
        static long quiet = 10000;
        private int tries;
        private final long born = android.os.SystemClock.elapsedRealtime();
        private synchronized HomeRows by(int who) { return by.get(who); }

        /** Takes what was kept for who sits here, if it belongs to the lists that are shown. Not on the screen's thread. */
        boolean read() {
            final int who = tv.who();
            final Catalog c = tv.catalog;
            if (c.isEmpty() || now() != null) return false;
            long t = System.nanoTime();
            HomeRows r = new HomeRows(tv, d, c);
            r.stamp = Keep.home(c, who, r.kids, r.hero, r.rows);
            if (r.stamp == null) return false;
            synchronized (this) { by.put(who, r); }
            Tv.log("home read in " + (System.nanoTime() - t) / 1000000 + " ms, " + r.hero.size() + " at the top, " + r.rows.keySet() + (r.poor() ? ", poor" : ""), null);
            return true;
        }

        /** Changes with everything but what this person watched. */
        private String stamp() {
            StringBuilder b = new StringBuilder();
            b.append(tv.catalog.mark()).append('/').append(d.homeMark()).append('/').append(tv.own.mark()).append('/').append(tv.set("teams:" + tv.who(), "").hashCode()).append('/').append(d.on()).append(tv.me().kids).append(d.soon.mark()).append('/').append(tv.set("region:home:" + tv.who(), "")).append('/').append((System.currentTimeMillis() + java.util.TimeZone.getDefault().getOffset(System.currentTimeMillis()) - 4 * 3600000L) / 86400000L);
            for (TvDb.Service s : tv.services) b.append(',').append(tv.set("guide:" + s.id, ""));
            return b.append('|').toString();
        }
    }

    String stamp = "";
    /** At the end of the stamp: something was missing, so it is not the last word. */
    private static final String POOR = "?";
    private boolean failed;
    /** When, since the TV was switched on; 0 for one that was read. */
    private long made;
    /** Less than there should be: shown until there is better, and made again soon. */
    boolean poor() { return failed || stamp.endsWith(POOR) || !kids && !(of.movies.isEmpty() && of.shows.isEmpty()) && Collections.disjoint(rows.keySet(), TITLES); }
    private static final List<String> TITLES = java.util.Arrays.asList(TOP, FILMS, SHOWS, NEW, EPISODES);
    final Catalog of;
    final boolean kids;
    /** New titles for the large picture at the top. */
    final List<Entry> hero = new ArrayList<>();
    final Map<String, Row> rows = new HashMap<>();

    /** Titles are kept from this person: what the lists do not have is not spoken of, since it may be one of those. */
    private final boolean few;
    private final Tv tv;
    private final Discover d;

    /** Empty, for what was kept. */
    private HomeRows(Tv tv, Discover d, Catalog of) {
        this.tv = tv;
        this.d = d;
        this.of = of;
        kids = tv.me().kids;
        few = !tv.limits().where().isEmpty();
    }

    /** `had` is what was shown until now, or null. */
    private HomeRows(Tv tv, Discover d, HomeRows had) {
        this(tv, d, tv.catalog);
        long t = System.nanoTime();
        part(had, this::watched);
        part(had, () -> Regions.all(of));
        final List<Item> here = new ArrayList<>();
        if (!kids) part(had, () -> here.addAll(d.soon.here(of)));
        if (d.on() && !kids) {
            part(had, this::hero);
            if (failed && hero.isEmpty() && had != null && had.of == of) hero.addAll(had.hero);
            part(had, () -> {
            List<Item> top = turns(d.rows(Item.MOVIE).hot, d.rows(Item.SERIES).hot);
            if (top.size() >= 5) titles(TOP, null, HomeTile.TOP, top, 10, 5);
            }, TOP);
        }
        part(had, () -> forYou(Item.MOVIE, FILMS), FILMS);
        part(had, () -> forYou(Item.SERIES, SHOWS), SHOWS);
        part(had, () -> { List<OwnLists.One> l = tv.own.onHome(); for (OwnLists.One o : l) titles(OwnLists.row(l, o), OwnLists.called(o.from), HomeTile.POSTER, tv.own.here(o), 60, 1); });
        final List<Discover.Row> world = d.on() && d.homeKids == kids ? d.home : null;
        if (world != null) part(had, () -> season(world));
        else if (had != null && had.of == of && d.on()) for (Row r : had.rows.values()) if (Discover.season(r.name)) rows.put(r.name, r);      // it is asked for again a moment after the start
        if (!kids && !few && d.on()) part(had, () -> {
            List<Entry> l = new ArrayList<>();
            for (Soon.Film f : d.soon.films(of)) l.add(entry(f));
            put(CINEMAS, null, HomeTile.SOON, l, 3);
        }, CINEMAS);
        part(had, () -> put(NOW, null, HomeTile.CHANNEL, channels(tv, kids, Regions.chosen(tv, "home")), 1), NOW);
        if (!kids) part(had, () -> {
            List<Entry> l = new ArrayList<>();
            for (Games.Game g : tv.games.today()) if (l.size() < 24) l.add(entry(g));
            put(SPORT, null, HomeTile.MATCH, l, 1);
        }, SPORT);
        if (!kids) part(had, () -> {
            List<Entry> l = new ArrayList<>();
            for (Soon.Airing a : d.soon.tonight(of)) if (l.size() < 24) l.add(entry(a));
            put(TONIGHT, null, HomeTile.TONIGHT, l, 1);
        }, TONIGHT);
        part(had, () -> {
        List<Item> l = new ArrayList<>(here);
        if (d.on()) l.addAll(d.rows(Item.MOVIE).out);
        l.addAll(of.front(Item.MOVIE).fresh);
        titles(NEW, null, HomeTile.POSTER, l, 24, 3);
        }, NEW);
        part(had, () -> {
        List<Item> l = new ArrayList<>();
        if (d.on()) l.addAll(d.rows(Item.SERIES).out);
        l.addAll(of.front(Item.SERIES).fresh);
        for (int i = l.size() - 1; i >= 0; i--) if (tv.news.old(l.get(i))) l.remove(i);
        titles(EPISODES, null, HomeTile.POSTER, l, 24, 3);
        if (rows.containsKey(EPISODES)) for (Entry e : rows.get(EPISODES).all) { e.fresh = e.item; News.New n = tv.news.of(e.item); if (n != null) e.note = n.label(); }
        }, EPISODES);
        part(had, this::apps, APPS);
        if (!kids && d.on()) {
            part(had, () -> titles(AWARDS, null, HomeTile.POSTER, d.soon.awards(), 24, 3), AWARDS);
            part(had, () -> titles(SHORT, "Under 90 minutes", HomeTile.POSTER, d.soon.brief(), 24, 3), SHORT);
        }
        if (of.movies.isEmpty() && of.shows.isEmpty() && world != null && !few) for (Discover.Row r : world) if (!rows.containsKey(r.name)) {      // a service with channels alone: what the world watches can be looked up
            List<Entry> x = new ArrayList<>();
            for (Discover.Card c : r.cards) if (x.size() < 24) x.add(entry(tv, c));
            put(r.name, null, HomeTile.POSTER, x, 3);
        }
        // Nothing of what the world watches: it was not fetched yet, or did not answer.
        if (!kids && d.on() && !(of.movies.isEmpty() && of.shows.isEmpty()) && d.nothing()) { failed = true; if (had != null && had.of == of && had.rows.containsKey(TOP)) rows.put(TOP, had.rows.get(TOP)); }
        Tv.log("home made ready in " + (System.nanoTime() - t) / 1000000 + " ms, " + hero.size() + " at the top, " + rows.keySet() + (poor() ? ", poor" : ""), null);
    }

    /** Each part on its own: when one fails the others are there all the same, and its row stays as it was. */
    private void part(HomeRows had, Runnable make, String... names) {
        try { make.run(); }
        catch (RuntimeException e) {
            Tv.log("a part of home failed", e);
            failed = true;
            for (String s : names) if (had != null && had.of == of && had.rows.containsKey(s) && !rows.containsKey(s)) rows.put(s, had.rows.get(s));
        }
    }

    private void put(String name, String note, int type, List<Entry> l, int least) { if (l.size() >= least) rows.put(name, new Row(name, note, type, l)); }

    private void titles(String name, String note, int type, List<Item> from, int most, int least) {
        List<Entry> l = new ArrayList<>();
        Works.Once once = new Works.Once();
        final boolean fresh = !SUGGESTED.contains(name);
        for (Item t : new LinkedHashSet<>(from)) if (l.size() < most && !t.adult && fits(t)) {
            Entry e = entry(tv, d, t);
            if ((fresh || !seen.has(e)) && once.add(e)) l.add(e);
        }
        put(name, note, type, l, least);
    }

    /** What this person began or watched, whatever name it had there: it is not suggested again. */
    private final Works.Once seen = new Works.Once();
    static final Set<String> SUGGESTED = new java.util.HashSet<>(java.util.Arrays.asList(FILMS, SHOWS, AWARDS, SHORT));
    private void watched() {
        for (TvDb.Watched w : tv.db.recent(tv.who(), 120)) {
            Item t = w.kind == Item.LIVE ? null : of.head(of.get(w.whole()));
            if (t == null || t.kind == Item.LIVE) continue;
            Discover.Card k = d.known(t);
            seen.note(t.kind, k == null ? 0 : k.id, w.icon, t.name, t.year);
            seen.note(t.kind, 0, tv.db.more(t.id)[0], t.name, t.year);
        }
    }

    /** In a Kids profile only what is made for them. */
    private boolean fits(Item t) { return !kids || (t.genres & (Titles.KIDS | Titles.FAMILY)) != 0; }

    static <T> List<T> turns(List<T> a, List<T> b) {
        List<T> l = new ArrayList<>();
        for (int i = 0; i < Math.max(a.size(), b.size()); i++) { if (i < a.size()) l.add(a.get(i)); if (i < b.size()) l.add(b.get(i)); }
        return l;
    }

    /** The latest films and shows that this service has. An old film that came lately, or to cinemas once more, is not new. */
    private void hero() {
        final int since = java.util.Calendar.getInstance().get(java.util.Calendar.YEAR) - 1;
        List<List<Entry>> two = new ArrayList<>();
        Works.Once once = new Works.Once();
        for (byte k = Item.MOVIE; k <= Item.SERIES; k++) {
            Set<Item> from = new LinkedHashSet<>(d.rows(k).out);
            from.addAll(of.front(k).fresh);
            List<Entry> wide = new ArrayList<>(), rest = new ArrayList<>();
            for (Item t : from) {
                if (t.adult || k == Item.MOVIE && t.year < since || wide.size() >= HERO) continue;
                if (k == Item.SERIES && tv.news.old(t)) continue;
                Entry e = entry(tv, d, t);
                if (e.picture == null || !once.add(e)) continue;
                News.New n = tv.news.of(t);
                e.badge = k == Item.MOVIE ? "Out now" : n != null && n.first == 1 && n.season > 1 ? "New season" : "New episode";
                (e.card.wide != null ? wide : rest).add(e);
            }
            wide.addAll(rest);
            two.add(wide.subList(0, Math.min(HERO, wide.size())));
        }
        for (Entry e : turns(two.get(0), two.get(1))) if (hero.size() < HERO) { e.marks = d.marks(e.card.kind, e.card.name, e.card.year); hero.add(e); }
    }
    private static final int HERO = 8;

    private void forYou(byte kind, String name) {
        List<Item> seen = BrowseScreen.seen(tv, kind, new ArrayList<>()), l = new ArrayList<>(d.forYou(seen, kind));
        l.removeAll(seen);
        titles(name, seen.isEmpty() ? null : "Because you watched " + seen.get(0).name, HomeTile.POSTER, l, 24, 3);
    }

    /** Films for Christmas or Halloween, as far as the service has them. */
    private void season(List<Discover.Row> world) {
        for (Discover.Row r : world) if (Discover.season(r.name)) titles(r.name, null, HomeTile.POSTER, Discover.mine(r.cards), 24, 4);
    }

    /** What the lists have from each streaming service. Its page opens where there is more of it. */
    private void apps() {
        if (kids) return;
        Map<Integer, Entry> by = new java.util.TreeMap<>();
        Map<Integer, int[]> n = new HashMap<>();
        List<Integer> order = new ArrayList<>();
        for (byte k = Item.MOVIE; k <= Item.SERIES; k++) for (From.Shown s : of.front(k).on) {
            int[] c = n.get(s.which);
            if (c == null) { n.put(s.which, c = new int[3]); order.add(s.which); }
            c[k] = s.count;
            Entry e = by.get(s.which);
            if (e == null) { by.put(s.which, e = new Entry()); e.app = s.from(); e.key = "app/" + s.which; e.name = e.app.name; e.tone = e.app.tone; e.icon = s.which; }
            StringBuilder b = new StringBuilder(e.story);
            for (Item t : s.top) if (b.length() < 90) b.append(b.length() == 0 ? "" : ", ").append(t.name);
            e.story = b.toString();
        }
        List<Entry> l = new ArrayList<>();
        for (int w : order) {
            int[] c = n.get(w);
            Entry e = by.get(w);
            e.kind = c[2] > c[1] ? Item.SERIES : Item.MOVIE;
            e.sub = (c[1] > 0 ? Status.number(c[1]) + " movies" : "") + (c[1] > 0 && c[2] > 0 ? ", " : "") + (c[2] > 0 ? Status.number(c[2]) + " shows" : "");
            l.add(e);
        }
        Collections.sort(l, (a, b) -> a.icon - b.icon);
        put(APPS, null, HomeTile.APP, l, 2);
    }

    // ---------------------------------------------------------------- single cards

    static Entry entry(Tv tv, Discover d, Item t) {
        String[] m = tv.db.more(t.id);
        Discover.Card k = d.known(t);
        Entry e = new Entry();
        e.key = t.key(); e.item = t; e.kind = t.kind; e.name = t.name;
        e.picture = m[0] != null && !m[0].isEmpty() ? m[0] : picture(tv, t, k);
        e.sub = Tv.facts(t);
        e.story = k != null && !k.about.isEmpty() ? k.about : BrowseScreen.plotOf(m[3]);
        e.card = card(t, k);
        return e;
    }

    /** The poster of a title: that of another copy when its own is missing, or the one TMDB is known to have. */
    static String picture(Tv tv, Item t, Discover.Card k) {
        for (Item v = t; v != null; v = v.next) { String s = tv.db.more(v.id)[0]; if (s != null && !s.isEmpty()) return s; }
        return k == null ? null : k.poster;
    }

    /** For the large picture behind the words. */
    static Discover.Card card(Item t, Discover.Card k) {
        Discover.Card c = new Discover.Card();
        c.kind = t.kind; c.name = t.name; c.year = t.year; c.item = t;
        if (k != null) { c.id = k.id; c.wide = k.wide; }
        return c;
    }

    static Entry entry(Tv tv, Discover.Card c) {
        Entry e = new Entry();
        e.card = c; e.item = c.item; e.kind = c.kind;
        e.key = c.kind + "/" + c.name;
        e.name = c.name;
        e.picture = c.poster != null || c.item == null ? c.poster : tv.db.more(c.item.id)[0];
        e.sub = brief(c);
        e.story = c.about;
        return e;
    }

    /** Year, kinds and mark, without words around them. */
    private static String brief(Discover.Card c) {
        String s = c.meta();
        int cut = s.indexOf(", "), r = s.lastIndexOf(", rated ");
        String mark = r < 0 ? "" : "\u2605 " + s.substring(r + 8);
        s = cut < 0 || cut == r ? "" : s.substring(cut + 2, r < 0 ? s.length() : r);
        return s.isEmpty() ? mark : mark.isEmpty() ? s : s + "   " + mark;
    }

    private static Entry entry(Soon.Film f) {
        Entry e = new Entry();
        e.film = f; e.kind = Item.MOVIE;
        e.key = "soon/" + f.id; e.name = f.name; e.picture = f.wide; e.story = f.about;
        e.sub = f.when() + (f.genre.isEmpty() ? "" : ", " + f.genre);
        e.badge = "In cinemas " + f.when() + ", not in your service yet";
        Discover.Card c = new Discover.Card();
        c.kind = Item.MOVIE; c.id = f.id; c.name = f.name; c.year = (short) f.year(); c.wide = f.wide; c.poster = f.poster; c.about = f.about;
        e.card = c;
        return e;
    }

    private Entry entry(Soon.Airing a) {
        Entry e = a.film != null ? entry(tv, d, a.film) : new Entry();
        e.airing = a; e.item = a.film; e.kind = Item.MOVIE;
        e.key = a.channel.key() + "@" + a.show.start;
        e.label = a.film != null ? a.film.name : a.show.title;
        e.name = e.label;
        String about = a.show.text == null ? "" : a.show.text;
        if (e.story.isEmpty()) e.story = about;
        e.badge = Tv.clock(a.show.start) + ", " + a.channel.name;
        e.logo = tv.db.more(a.channel.id)[0];
        return e;
    }

    /** A match: its two sides are in `label` and `note`, the sport or league in `sub`, and the first place that shows it in `airing`. */
    static Entry entry(Games.Game g) {
        Entry e = new Entry();
        Soon.Airing b = g.best(System.currentTimeMillis()), a = new Soon.Airing();
        a.channel = b.channel; a.show = new TvDb.Show();
        a.show.start = g.start; a.show.stop = g.stop; a.show.title = g.name(); a.show.text = b.show.text;
        e.game = g;
        e.airing = a; e.kind = Item.LIVE; e.key = "match/" + g.start + "/" + g.name();
        e.name = g.name(); e.label = g.home; e.note = g.away; e.sport = g.sport; if (g.now(System.currentTimeMillis())) e.preview = b.channel; e.sub = g.league.isEmpty() ? g.sport : g.league;
        e.story = a.show.text == null ? "" : a.show.text;
        e.tone = Games.colour(g.home);
        e.badge = (e.sub.isEmpty() ? "" : e.sub + ", ") + Games.place(a.channel.name) + (g.on.size() > 1 ? " and " + (g.on.size() - 1) + " more" : "");
        return e;
    }
    /** "Harbour Sport and 2 more". */
    static String where(Entry e) { return e.sub.isEmpty() ? e.badge : e.badge.substring(e.sub.length() + 2); }
    /** "Since 19:45, Harbour Sport and 2 more". */
    static String when(Entry e, long now) {
        TvDb.Show s = e.airing.show;
        String on = where(e);
        return s.start == 0 ? on : (s.at(now) ? "Since " : "") + Tv.clock(s.start) + ", " + on;
    }

    // ---------------------------------------------------------------- channels

    private static Map<Item, TvDb.Show> seen(Tv tv) { return tv.discover.rowsOfHome.on; }

    static Entry channel(Tv tv, Item t) {
        Entry e = new Entry();
        e.key = t.key(); e.channel = true; e.preview = e.item = t; e.label = t.name;
        e.picture = tv.db.more(t.id)[0];
        on(e, seen(tv).get(t));
        return e;
    }

    /** Puts what is on into the card; nothing when it is over. */
    static void on(Entry e, TvDb.Show s) {
        long now = System.currentTimeMillis();
        if (s != null && !s.at(now)) s = null;
        e.show = s;
        e.name = s == null || s.title.isEmpty() ? e.label : s.title;
        e.sub = s == null ? "" : e.label + ", until " + Tv.clock(s.stop);
        e.story = s == null || s.text == null ? "" : s.text;
        e.part = s == null ? 0 : (now - s.start) / (float) Math.max(1, s.stop - s.start);
    }

    /** Looks up what is on now, where that is not known or over. Not on the screen's thread. */
    static List<TvDb.Show> look(Tv tv, List<Entry> l) {
        long now = System.currentTimeMillis();
        List<TvDb.Show> out = new ArrayList<>();
        Map<Item, TvDb.Show> on = seen(tv);
        for (Entry e : l) {
            TvDb.Show s = on.get(e.preview);
            if (s == null || !s.at(now)) { List<TvDb.Show> x = tv.shows(e.preview, now, now + 1); s = x.isEmpty() ? null : x.get(0); if (s != null) on.put(e.preview, s); }
            out.add(s);
        }
        return out;
    }

    /** One broadcast on two channels, or on one that is there more than once (HD, 4K, a spare). */
    static boolean same(Entry a, Entry b) {
        TvDb.Show x = a.show, y = b.show;
        if (x == null || y == null || x.start != y.start || x.stop != y.stop || !x.title.equalsIgnoreCase(y.title)) return false;
        String e = a.preview.epg, s = x.text == null ? "" : x.text;
        return e != null && !e.isEmpty() && e.equalsIgnoreCase(b.preview.epg) || a.picture != null && !a.picture.isEmpty() && a.picture.equals(b.picture) || s.length() > 40 && s.equals(y.text);
    }

    /** Up to 24 channels, of one language or of all: one of each kind in turn, those with a guide first. Each programme once. */
    static List<Entry> channels(Tv tv, boolean kids, String region) {
        List<Item> all = tv.catalog.channels;
        for (Groups.Sub s : Regions.of(tv)) if (s.name.equals(region)) all = s.items;
        Set<Item> out = new LinkedHashSet<>();
        for (int pass = 0; pass < 2; pass++) {
            Map<Integer, List<Item>> by = new LinkedHashMap<>();
            for (Item t : all) {
                if ((t.epg != null && !t.epg.isEmpty()) != (pass == 0) || t.adult || kids && (t.genres & (Titles.KIDS | Titles.FAMILY)) == 0) continue;
                List<Item> l = by.get(Integer.lowestOneBit(t.genres));
                if (l == null) by.put(Integer.lowestOneBit(t.genres), l = new ArrayList<>());
                if (l.size() < 72) l.add(t);
            }
            for (int i = 0; i < 72; i++) for (List<Item> l : by.values()) if (i < l.size() && out.size() < 72) out.add(l.get(i));
        }
        List<Entry> l = new ArrayList<>();
        next: for (Item t : out) {
            if (l.size() == 24) break;
            Entry e = channel(tv, t);
            on(e, look(tv, Collections.singletonList(e)).get(0));
            for (Entry o : l) if (same(o, e)) continue next;
            l.add(e);
        }
        return l;
    }

    /** One well rated title that this person has not seen; null when there is none. Not on the screen's thread. */
    static Item surprise(Tv tv, byte kind) {
        Set<Item> seen = new java.util.HashSet<>(BrowseScreen.seen(tv, kind, new ArrayList<>()));
        boolean kids = tv.me().kids;
        for (float least : new float[]{7, 0}) {
            Item one = null;
            int n = 0;
            for (Item t : kind == Item.MOVIE ? tv.catalog.movies : tv.catalog.shows)
                if (t.rating >= least && !t.adult && !seen.contains(t) && (!kids || (t.genres & (Titles.KIDS | Titles.FAMILY)) != 0) && Math.random() * ++n < 1) one = t;
            if (one != null) return one;
        }
        return null;
    }
}
