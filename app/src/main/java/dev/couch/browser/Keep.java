package dev.couch.browser;

import java.io.File;
import java.io.IOException;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/**
 * What Home, Movies and Shows were made of last, in small files beside the copy of the lists: the next start reads it instead of working it out again.
 * Titles are written as their place in the lists, so a file only counts for the very lists it was made from.
 */
final class Keep {
    private Keep() { }

    private interface Put { void on(Snapshot.Out o) throws IOException; }
    private interface Take<T> { T on(Snapshot.In in) throws IOException; }

    private static void write(File f, long stamp, Put w) {
        if (f != null) try (Snapshot.Out o = new Snapshot.Out(f, stamp)) { w.on(o); o.done(); } catch (IOException | RuntimeException e) { Tv.log("keeping " + f.getName(), e); }
    }
    private static <T> T read(File f, long stamp, Take<T> r) {
        if (f == null || !f.exists()) return null;
        try (Snapshot.In in = new Snapshot.In(f)) { if (in.stamp != stamp) return null; T t = r.on(in); in.done(); return t; } catch (IOException | RuntimeException e) { Tv.log("the copy of " + f.getName(), e); return null; }
    }
    private static long stamp(Catalog c, String more) { long h = c.mark(); for (int i = 0; i < more.length(); i++) h = (h ^ more.charAt(i)) * 0x100000001b3L; return h; }

    private static void put(Snapshot.Out o, String s) throws IOException { o.n(s == null ? 0 : 1); if (s != null) o.s(s); }
    private static String text(Snapshot.In in) throws IOException { return in.n() == 0 ? null : in.s(); }
    private static void put(Snapshot.Out o, Item t) throws IOException { o.n(t == null ? -1 : t.at); }
    private static Item item(Snapshot.In in, Catalog c) throws IOException { int n = (int) in.n(); return n < 0 ? null : c.title(n); }
    private static void put(Snapshot.Out o, List<Item> l) throws IOException { o.n(l.size()); for (Item t : l) put(o, t); }
    private static List<Item> items(Snapshot.In in, Catalog c) throws IOException { List<Item> l = new ArrayList<>(); for (int n = (int) in.n(); n > 0; n--) l.add(item(in, c)); return l; }
    private static void put(Snapshot.Out o, TvDb.Show s) throws IOException { o.n(s == null ? 0 : 1); if (s == null) return; o.n(s.start); o.n(s.stop); put(o, s.title); put(o, s.text); }
    private static TvDb.Show show(Snapshot.In in) throws IOException { if (in.n() == 0) return null; TvDb.Show s = new TvDb.Show(); s.start = in.n(); s.stop = in.n(); s.title = text(in); s.text = text(in); return s; }

    private static void put(Snapshot.Out o, Discover.Card c) throws IOException {
        o.n(c == null ? 0 : 1);
        if (c == null) return;
        o.n(c.kind); o.n(c.id); o.n(c.genres); o.n(c.year); o.n(Float.floatToIntBits(c.rating));
        for (String s : new String[]{c.name, c.other, c.about, c.poster, c.wide, c.article, c.note}) put(o, s);
        put(o, c.item);
    }
    private static Discover.Card card(Snapshot.In in, Catalog of) throws IOException {
        if (in.n() == 0) return null;
        Discover.Card c = new Discover.Card();
        c.kind = (byte) in.n(); c.id = (int) in.n(); c.genres = (int) in.n(); c.year = (short) in.n(); c.rating = Float.intBitsToFloat((int) in.n());
        c.name = text(in); c.other = text(in); c.about = text(in); c.poster = text(in); c.wide = text(in); c.article = text(in); c.note = text(in);
        c.item = item(in, of);
        return c;
    }

    private static void put(Snapshot.Out o, Soon.Airing a) throws IOException { o.n(a == null ? 0 : 1); if (a == null) return; put(o, a.channel); put(o, a.film); put(o, a.show); }
    private static Soon.Airing airing(Snapshot.In in, Catalog c) throws IOException { if (in.n() == 0) return null; Soon.Airing a = new Soon.Airing(); a.channel = item(in, c); a.film = item(in, c); a.show = show(in); return a; }

    // ---------------------------------------------------------------- what is popular and new, found in the lists

    static void rows(Catalog c, byte kind, String of, Discover.Rows r, List<Discover.Card> known) {
        write(c.beside("hot" + kind), stamp(c, of), o -> {
            put(o, r.hot); put(o, r.out);
            o.n(r.types.size());
            for (Map.Entry<Integer, List<Item>> e : r.types.entrySet()) { o.n(e.getKey()); put(o, e.getValue()); }
            o.n(known.size());
            for (Discover.Card x : known) put(o, x);
        });
    }
    /** Also what is known about the titles in them. */
    static Discover.Rows rows(Catalog c, byte kind, String of, List<Discover.Card> known) {
        return read(c.beside("hot" + kind), stamp(c, of), in -> {
            Discover.Rows r = new Discover.Rows();
            r.hot = items(in, c); r.out = items(in, c);
            for (int n = (int) in.n(); n > 0; n--) { int g = (int) in.n(); r.types.put(g, items(in, c)); }
            for (int n = (int) in.n(); n > 0; n--) known.add(card(in, c));
            return r;
        });
    }

    // ---------------------------------------------------------------- films on TV tonight

    static void evening(Catalog c, String of, List<Soon.Airing> l) { write(c.beside("evening"), stamp(c, of), o -> { o.n(l.size()); for (Soon.Airing a : l) put(o, a); }); }
    static List<Soon.Airing> evening(Catalog c, String of) { return read(c.beside("evening"), stamp(c, of), in -> { List<Soon.Airing> l = new ArrayList<>(); for (int n = (int) in.n(); n > 0; n--) l.add(airing(in, c)); return l; }); }

    // ---------------------------------------------------------------- sport of the next days

    /** Also counts when the guide is a newer one by now: what has ended is left out anyway, and the new guide is read behind it. */
    static void games(Catalog c, List<Games.Game> l) {
        write(c.beside("games"), stamp(c, "1"), o -> {
            o.n(l.size());
            for (Games.Game g : l) { for (String s : new String[]{g.home, g.away, g.league, g.sport}) o.s(s); o.n(g.start); o.n(g.stop); o.n(g.on.size()); for (Soon.Airing a : g.on) put(o, a); }
        });
    }
    static List<Games.Game> games(Catalog c) {
        return read(c.beside("games"), stamp(c, "1"), in -> {
            List<Games.Game> l = new ArrayList<>();
            for (int n = (int) in.n(); n > 0; n--) {
                Games.Game g = new Games.Game();
                g.home = in.s(); g.away = in.s(); g.league = in.s(); g.sport = in.s(); g.start = in.n(); g.stop = in.n();
                for (int i = (int) in.n(); i > 0; i--) g.on.add(airing(in, c));
                l.add(g);
            }
            return l;
        });
    }

    // ---------------------------------------------------------------- Home

    static void home(Catalog c, int who, String stamp, boolean kids, List<HomeRows.Entry> hero, Map<String, HomeRows.Row> rows) {
        write(c.beside("home." + who), stamp(c, kids ? "k2" : "2"), o -> {
            o.s(stamp);
            entries(o, hero);
            o.n(rows.size());
            for (HomeRows.Row r : rows.values()) { o.s(r.name); put(o, r.note); o.n(r.type); entries(o, r.all); }
            List<Groups.Sub> langs = Regions.all(c);
            o.n(langs.size());
            for (Groups.Sub s : langs) { o.s(s.name); put(o, s.items); }
        });
    }

    /** The stamp it was made with, or null when there is nothing for these lists. */
    static String home(Catalog c, int who, boolean kids, List<HomeRows.Entry> hero, Map<String, HomeRows.Row> rows) {
        return read(c.beside("home." + who), stamp(c, kids ? "k2" : "2"), in -> {
            String stamp = in.s();
            List<HomeRows.Entry> top = entries(in, c);
            Map<String, HomeRows.Row> all = new LinkedHashMap<>();
            for (int n = (int) in.n(); n > 0; n--) { String name = in.s(), note = text(in); int type = (int) in.n(); all.put(name, new HomeRows.Row(name, note, type, entries(in, c))); }
            List<Groups.Sub> langs = new ArrayList<>();
            for (int n = (int) in.n(); n > 0; n--) { Groups.Sub s = new Groups.Sub(in.s()); s.items.addAll(items(in, c)); langs.add(s); }
            if (c.regions == null) c.regions = langs;
            hero.addAll(top);
            rows.putAll(all);
            return stamp;
        });
    }

    private static void entries(Snapshot.Out o, List<HomeRows.Entry> l) throws IOException {
        o.n(l.size());
        for (HomeRows.Entry e : l) {
            for (String s : new String[]{e.key, e.name, e.label, e.sub, e.story, e.picture, e.note, e.logo, e.badge, e.sport}) put(o, s);
            o.n(e.tone); o.n(e.icon); o.n(e.kind); o.n(e.channel ? 1 : 0); o.n(e.app == null ? 0 : 1);
            put(o, e.item); put(o, e.preview); put(o, e.fresh);
            put(o, e.card); put(o, e.show); put(o, e.airing);
            try { put(o, e.film == null ? null : e.film.json().toString()); } catch (org.json.JSONException x) { throw new IOException(x); }
            o.n(e.marks == null ? 0 : e.marks.size());
            if (e.marks != null) for (Map.Entry<String, String> m : e.marks.entrySet()) { o.s(m.getKey()); o.s(m.getValue()); }
        }
    }

    private static List<HomeRows.Entry> entries(Snapshot.In in, Catalog c) throws IOException {
        List<HomeRows.Entry> l = new ArrayList<>();
        for (int n = (int) in.n(); n > 0; n--) {
            HomeRows.Entry e = new HomeRows.Entry();
            e.key = text(in); e.name = text(in); e.label = text(in); e.sub = text(in); e.story = text(in); e.picture = text(in); e.note = text(in); e.logo = text(in); e.badge = text(in); e.sport = text(in); if (e.sport == null) e.sport = "";
            e.tone = (int) in.n(); e.icon = (int) in.n(); e.kind = (byte) in.n(); e.channel = in.n() == 1;
            if (in.n() == 1) e.app = From.ALL[e.icon];
            e.item = item(in, c); e.preview = item(in, c); e.fresh = item(in, c);
            e.card = card(in, c); e.show = show(in); e.airing = airing(in, c);
            String film = text(in);
            try { if (film != null) e.film = Soon.Film.of(new org.json.JSONObject(film)); } catch (org.json.JSONException x) { throw new IOException(x); }
            int marks = (int) in.n();
            if (marks > 0) { e.marks = new LinkedHashMap<>(); while (marks-- > 0) { String k = in.s(); e.marks.put(k, in.s()); } }
            if (e.channel) HomeRows.on(e, e.show);                  // it may be over by now
            if (e.airing == null || e.airing.show.stop > System.currentTimeMillis() + 5 * 60000) l.add(e);
        }
        return l;
    }
}
