package dev.couch.browser;

import android.database.Cursor;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.Comparator;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;

/** All channels, movies and shows the user kept, in memory, and the search over them. Never changes once made, but for who looks at the channels (line). */
final class Catalog {
    final List<Item> movies = new ArrayList<>(), shows = new ArrayList<>();
    private final List<Item> whole = new ArrayList<>();
    /** The channels as this person wants them. */
    volatile List<Item> channels = whole;
    private volatile Lineup line;
    /** Whose channels they are. */
    volatile int linedFor = -1;
    /** All channels as the services have them. */
    List<Item> whole() { return whole; }
    /** What this person made of them; null when it is nothing. */
    Lineup line() { return line; }
    void line(Lineup l) {
        if (l == null && line == null) return;
        line = l;
        channels = l == null ? whole : l.channels;
        named = l == null ? null : l.named;
        subs = null; regions = null;
    }
    final List<TvDb.Cat> cats;
    /** The smaller groups inside Sports, News and so on, once somebody asked for them. */
    volatile Map<String, List<Groups.Sub>> subs;
    /** The channels by language, see Regions. */
    volatile List<Groups.Sub> regions;
    /** The channels by name, worked out together with the groups. */
    volatile List<Item> named;
    private Item[] keys = new Item[1];
    private int known;
    private final Map<Integer, String> services = new HashMap<>();
    /** Every word used in names, and in the names of actors and directors, with the titles that have it. */
    private volatile Words words = new Words(), people = new Words();
    private Item[] all = new Item[0];
    /** A number for each name, so that many names can be looked up in one pass. */
    private int[] names = new int[0];
    private final TvDb db;

    /** Words in order, so that all with the same beginning are next to each other. */
    private static final class Words {
        private Map<String, Ints> index = new HashMap<>();
        String[] all = new String[0];
        int[][] where = new int[0][];
        void add(String w, int n) { Ints v = index.get(w); if (v == null) index.put(w, v = new Ints()); v.add(n); }
        void close() {
            all = index.keySet().toArray(new String[0]);
            Arrays.sort(all);
            where = new int[all.length][];
            for (int i = 0; i < all.length; i++) { Ints v = index.get(all[i]); where[i] = Arrays.copyOf(v.a, v.n); }
            index = null;
        }
        void keep(Snapshot.Out o) throws java.io.IOException {
            o.n(all.length);
            for (int i = 0; i < all.length; i++) {
                o.s(all[i]);
                int[] l = where[i].clone();
                Arrays.sort(l);
                o.n(l.length);
                int was = 0;
                for (int v : l) { o.n(v - was); was = v; }
            }
        }
        static Words read(Snapshot.In in, int most) throws java.io.IOException {
            Words w = new Words();
            w.index = null;
            int n = (int) in.n();
            w.all = new String[n];
            w.where = new int[n][];
            for (int i = 0; i < n; i++) {
                w.all[i] = in.s();
                int[] l = w.where[i] = new int[(int) in.n()];
                int at = 0;
                for (int k = 0; k < l.length; k++) { l[k] = at += (int) in.n(); if (at < 0 || at >= most) throw new java.io.IOException("not a title"); }
            }
            return w;
        }
        boolean has(String w) { return Arrays.binarySearch(all, w) >= 0; }
        boolean begins(String w) { int i = Arrays.binarySearch(all, w); return i >= 0 || -i - 1 < all.length && all[-i - 1].startsWith(w); }
        /** Notes in which titles a word is, or a word that begins like it. */
        void mark(String w, int bit, int[] whole, int[] begun) {
            int i = Arrays.binarySearch(all, w);
            if (i >= 0) for (int n : where[i]) whole[n] |= bit;
            if (begun != null) for (i = i < 0 ? -i - 1 : i + 1; i < all.length && all[i].startsWith(w); i++) for (int n : where[i]) begun[n] |= bit;
        }
    }

    private static final class Ints {
        int[] a = new int[4];
        int n;
        void add(int v) { if (n > 0 && a[n - 1] == v) return; if (n == a.length) a = Arrays.copyOf(a, n * 2); a[n++] = v; }
    }

    static Catalog empty() { return new Catalog(null, false, false, false); }

    Catalog(TvDb db, boolean merge, boolean best, boolean adult) { this(db, merge, best, adult, null, new Limits()); }
    Catalog(TvDb db, boolean merge, boolean best, boolean adult, java.io.File place) { this(db, merge, best, adult, place, new Limits()); }

    /** Where the copy of the lists is, or null; and what tells whether it belongs to what is in the database. */
    private final java.io.File place;
    private long stamp;
    /** Taken from the copy: nothing needed sorting. */
    boolean copied;
    private boolean worded;

    /** What `limits` keeps from this person is never read, so nothing made from these lists has it. */
    Catalog(TvDb db, boolean merge, boolean best, boolean adult, java.io.File place, Limits limits) {
        this.db = db;
        this.place = place;
        cats = db == null ? new ArrayList<>() : db.cats();
        if (db == null) return;
        StringBuilder out = new StringBuilder("0");
        for (TvDb.Service s : db.services()) { services.put(s.id, s.name); if (s.off) { out.append(',').append(s.id); for (java.util.Iterator<TvDb.Cat> i = cats.iterator(); i.hasNext(); ) if (i.next().service == s.id) i.remove(); } }
        final String few = limits.where();
        if (!few.isEmpty()) for (TvDb.Service s : db.services()) for (java.util.Iterator<TvDb.Cat> i = cats.iterator(); i.hasNext(); ) { TvDb.Cat c = i.next(); if (c.service == s.id && !limits.sees(s, c)) i.remove(); }
        if (place != null) {
            stamp = stamp(merge, best, adult);
            if (!few.isEmpty()) stamp = mix(mix(stamp, few.hashCode()), String.valueOf(db.info("ages", Long.MAX_VALUE / 2)).hashCode());
            if (read()) { copied = true; index = new java.util.concurrent.FutureTask<>(this::index, null); return; }
        }
        Map<Integer, Map<String, Integer>> places = new HashMap<>();
        for (int i = 0; i < cats.size(); i++) { TvDb.Cat c = cats.get(i); Map<String, Integer> m = places.get(c.service * 4 + c.kind); if (m == null) places.put(c.service * 4 + c.kind, m = new HashMap<>()); m.put(c.id, i); }
        Map<String, Item> same = new HashMap<>();
        Map<String, List<Item>> named = new HashMap<>();
        List<Item> list = new ArrayList<>();
        List<Item> rows = new ArrayList<>();
        Works works = new Works(Integer.MAX_VALUE);
        // A few thousand at a time, each from where the last one stopped. Read as one long answer, Android sorts and skips everything again for every 2 MB: a minute with a large service.
        synchronized (db.lists) {
            for (int from = 0, had = 1; had > 0; ) {
                had = 0;
                try (Cursor c = db.getReadableDatabase().rawQuery("SELECT id,service,kind,xid,name,cat,year,rating,added,lang,quality,adult,num,archive,epg,genres,extra,season,tag" + (merge ? CLUES : "") + " FROM item WHERE id>? AND +service>0 AND +service NOT IN (" + out + ")" + (adult ? "" : " AND +adult=0") + few + " ORDER BY id LIMIT 4000", new String[]{"" + from})) {
                    while (c.moveToNext()) {
                        had++;
                        Item t = new Item();
                        t.id = from = c.getInt(0); t.service = (short) c.getInt(1); t.kind = (byte) c.getInt(2);
                        Map<String, Integer> m = places.get(t.service * 4 + t.kind);
                        Integer cat = m == null ? null : m.get(c.getString(5));
                        if (cat != null && cats.get(cat).hidden) continue;
                        t.cat = (short) (cat == null ? -1 : cat);
                        t.xid = c.getString(3); t.name = c.getString(4); t.year = (short) c.getInt(6); t.rating = c.getFloat(7); t.added = c.getInt(8);
                        t.lang = (byte) c.getInt(9); t.quality = (byte) c.getInt(10); t.adult = c.getInt(11) == 1; t.num = c.getInt(12); t.archive = (byte) Math.min(30, c.getInt(13)); t.epg = c.isNull(14) ? null : c.getString(14).intern(); t.genres = c.getInt(15);
                        t.extra = (short) c.getInt(16); t.season = (byte) c.getInt(17); t.tag = c.isNull(18) ? null : c.getString(18).intern();
                        t.at = rows.size();
                        if (merge && t.kind != Item.LIVE) { String pic = c.getString(19); t.bare = pic == null; works.add(t, t.at, c.getInt(21), pic, c.getString(20)); }
                        rows.add(t);
                    }
                }
            }
        }
        List<Item> read = merge ? new ArrayList<>(rows) : null;
        Collections.sort(rows, (x, y) -> x.service != y.service ? x.service - y.service : x.kind != y.kind ? x.kind - y.kind : x.num != y.num ? Integer.compare(x.num, y.num) : Integer.compare(x.id, y.id));
        for (Item t : rows) {
            learn(t);
            // The same film in 4K, HD and with French titles is one film with three versions.
            if (merge && t.kind == Item.LIVE) {
                String plain = Titles.same(t.name), id = "/" + t.lang + "/" + plain;
                t.hash = plain.hashCode();
                Item first = plain.length() > 1 ? same.get(id) : null;
                if (first != null) { join(first, t, best); continue; }
                same.put(id, t);
            } else if (merge) {
                String plain = Titles.group(t.name);
                if (t.name.indexOf('&') < 0) t.hash = plain.hashCode();
                String id = t.kind + plain;
                if (id.length() > 1) { List<Item> l = named.get(id); if (l == null) named.put(id, l = new ArrayList<>(2)); l.add(t); }
            }
            list.add(t);
        }
        translated(named);
        Set<Item> inside = java.util.Collections.newSetFromMap(new java.util.IdentityHashMap<>());
        List<List<Item>> films = new ArrayList<>(named.size());
        for (List<Item> l : named.values()) if (l.size() > 1) { for (List<Item> g : apart(l)) if (!g.isEmpty()) films.add(g); } else films.add(l);
        final int[] tongues = db.tongues.get();
        List<List<Item>> bare = new ArrayList<>();
        for (List<Item> g : merge ? works.join(read, films) : films) if (g.size() > 1) {
            Works.front(g, tongues);
            for (int i = 1; i < g.size(); i++) { join(g.get(0), g.get(i), best); inside.add(g.get(i)); }
            if (g.get(0).bare) bare.add(g);
        }
        lend(bare);
        if (!inside.isEmpty()) { List<Item> l = new ArrayList<>(list.size()); for (Item t : list) if (!inside.contains(t)) l.add(t); list = l; }
        all = list.toArray(new Item[0]);
        names = new int[all.length];
        long[] calls = new long[known];
        int many = 0;
        for (int n = 0; n < all.length; n++) {
            Item t = all[n];
            names[n] = t.hash != 0 ? t.hash : Titles.same(t.name).hashCode();
            if (t.kind != Item.LIVE) for (Item v = t; v != null; v = v.next) { int h = v == t ? names[n] : v.hash != 0 ? v.hash : Titles.same(v.name).hashCode(); if (v == t || h != names[n]) calls[many++] = (long) h << 32 | n; }
            for (Item v = t; v != null; v = v.next) v.at = n;
            (t.kind == Item.LIVE ? whole : t.kind == Item.MOVIE ? movies : shows).add(t);
        }
        called = Arrays.copyOf(calls, many);
        Arrays.sort(called);
        index = new java.util.concurrent.FutureTask<>(this::index, null);
    }

    /** What tells that two titles are one: the picture, the people and TMDB's number. Channels have none of it. */
    private static final String CLUES = ",CASE WHEN kind>0 THEN icon END,CASE WHEN kind>0 AND instr(about,char(10))>0 THEN substr(about,instr(about,char(10))+1,90) END,work";
    /** What the films and shows are called, in every version of them: the number of the name, then the place of the title. Sorted. */
    private long[] called = new long[0];

    /** Another number for other lists, the same one after a restart. */
    long mark() { return stamp != 0 ? stamp : System.identityHashCode(this); }
    /** A file beside the copy of the lists, for what is worked out from them; null when there is none. */
    java.io.File beside(String name) { return place == null ? null : new java.io.File(place.getParentFile(), name); }
    /** The title at Item.at. */
    Item title(int at) { return all[at]; }

    /** The one that stands for all came without a picture: it gets that of another version, for good. */
    private void lend(List<List<Item>> bare) {
        if (bare.isEmpty()) return;
        android.database.sqlite.SQLiteDatabase d = db.getWritableDatabase();
        d.beginTransactionNonExclusive();
        try {
            for (List<Item> l : bare) for (Item t : l) if (!t.bare) { d.execSQL("UPDATE item SET icon=(SELECT icon FROM item WHERE id=?) WHERE id=?", new Object[]{t.id, l.get(0).id}); break; }
            d.setTransactionSuccessful();
        } catch (RuntimeException e) { Tv.log("pictures", e); } finally { d.endTransaction(); }
    }

    /** The words to search by take as long as the lists themselves, so the lists are shown first. Whoever searches before that waits for it. */
    private java.util.concurrent.FutureTask<Void> index;
    void finish() {
        if (index == null) return;
        int busy = indexing;                                        // behind everything else until now; somebody waits for it here
        if (busy != 0 && busy != android.os.Process.myTid()) try { android.os.Process.setThreadPriority(busy, android.os.Process.THREAD_PRIORITY_DEFAULT); } catch (RuntimeException e) { /* it is through */ }
        index.run();                                                // only the first one does anything
        try { index.get(); } catch (InterruptedException e) { Thread.currentThread().interrupt(); } catch (java.util.concurrent.ExecutionException e) { Tv.log("search words", (Exception) e.getCause()); }
    }

    private static final int FORMAT = 3;

    /** Another number as soon as anything the lists are made of is different: every update gives its titles new ids. */
    private long stamp(boolean merge, boolean best, boolean adult) {
        long h = (FORMAT * 2 + (db.tidied() ? 1 : 0)) * 8 + (merge ? 4 : 0) + (best ? 2 : 0) + (adult ? 1 : 0);
        for (int l : db.tongues.get()) h = mix(h, l);
        for (TvDb.Service s : db.services()) h = mix(mix(mix(h, s.off ? -s.id : s.id), s.updated), (s.kind + s.server + s.user).hashCode());
        for (TvDb.Cat c : cats) h = mix(mix(mix(h, c.service * 4 + c.kind), (c.id + "/" + c.name).hashCode()), c.lang * 64L + c.genres * 16384L + c.count * 4L + (c.adult ? 2 : 0) + (c.hidden ? 1 : 0));
        try (Cursor c = db.getReadableDatabase().rawQuery("SELECT (SELECT id FROM item WHERE +service>0 ORDER BY id DESC LIMIT 1),(SELECT id FROM item WHERE +service>0 ORDER BY id LIMIT 1)", null)) { c.moveToNext(); h = mix(mix(h, c.getLong(0)), c.getLong(1)); }
        return h;
    }
    private static long mix(long h, long v) { h = (h ^ v) * 0x9E3779B97F4A7C15L; return h ^ h >>> 29; }

    private static java.io.File words(java.io.File f) { return new java.io.File(f.getPath() + ".words"); }

    private boolean read() {
        if (!place.exists()) return false;
        try (Snapshot.In in = new Snapshot.In(place)) {
            if (in.stamp != stamp) return false;
            int n = (int) in.n(), every = (int) in.n();
            keys = new Item[Math.max(1024, Integer.highestOneBit(Math.max(1, every)) * 4)];
            Item[] l = new Item[n];
            int[] h = new int[n];
            for (int i = 0; i < n; i++) {
                Item last = null;
                for (int v = (int) in.n(); v > 0; v--) {
                    Item t = new Item();
                    t.id = (int) in.n(); t.added = (int) in.n(); t.genres = (int) in.n(); t.num = (int) in.n(); t.service = (short) in.n(); t.year = (short) in.n(); t.cat = (short) in.n();
                    int few = (int) in.n();
                    t.kind = (byte) (few & 3); t.adult = (few & 4) != 0; t.quality = (byte) (few >> 3 & 15); t.lang = (byte) (few >> 7);
                    t.archive = (byte) in.n(); t.season = (byte) in.n(); t.extra = (short) in.n(); t.rating = Float.intBitsToFloat((int) in.n());
                    t.xid = in.s(); t.name = in.s(); t.epg = in.word(); t.tag = in.word();
                    if (last == null) l[i] = t; else last.next = t;
                    last = t;
                    t.at = i;
                    put(t);
                }
                h[i] = (int) in.n();
            }
            long[] c = new long[(int) in.n()];
            long at = 0;
            for (int i = 0; i < c.length; i++) c[i] = at += in.n();
            in.done();
            called = c;
            for (Item t : l) (t.kind == Item.LIVE ? whole : t.kind == Item.MOVIE ? movies : shows).add(t);
            known = every;
            names = h;
            all = l;
            return true;
        } catch (java.io.IOException | RuntimeException e) {
            Tv.log("the copy of the lists", e);
            whole.clear(); movies.clear(); shows.clear();
            keys = new Item[1];
            known = 0;
            return false;
        }
    }

    /** Writes the copy for the next start. Away from the screen's thread, after finish(). */
    void keep() { keepLists(); keepWords(); }
    void keepLists() {
        if (place == null) return;
        if (!copied) try (Snapshot.Out o = new Snapshot.Out(place, stamp)) {
            o.n(all.length);
            o.n(known);
            for (int i = 0; i < all.length; i++) {
                int v = 0;
                for (Item t = all[i]; t != null; t = t.next) v++;
                o.n(v);
                for (Item t = all[i]; t != null; t = t.next) {
                    o.n(t.id); o.n(t.added); o.n(t.genres); o.n(t.num); o.n(t.service); o.n(t.year); o.n(t.cat);
                    o.n(t.kind | (t.adult ? 4 : 0) | t.quality << 3 | t.lang << 7);
                    o.n(t.archive); o.n(t.season); o.n(t.extra); o.n(Float.floatToIntBits(t.rating));
                    o.s(t.xid); o.s(t.name); o.word(t.epg); o.word(t.tag);
                }
                o.n(names[i]);
            }
            o.n(called.length);
            long at = 0;
            for (long c : called) { o.n(c - at); at = c; }
            o.done();
        } catch (java.io.IOException e) {
            Tv.log("keeping the lists", e);                         // such as a full disk: the next start sorts them again
        }
    }
    void keepWords() {
        if (place != null && !worded) try (Snapshot.Out o = new Snapshot.Out(words(place), stamp)) { words.keep(o); people.keep(o); o.done(); } catch (java.io.IOException e) { Tv.log("keeping the words", e); }
    }

    private volatile int indexing;
    private void index() { indexing = android.os.Process.myTid(); try { words(); } finally { indexing = 0; } }
    private void words() {
        if (copied) try (Snapshot.In in = new Snapshot.In(words(place))) {
            if (in.stamp == stamp) {
                Words a = Words.read(in, all.length), b = Words.read(in, all.length);
                in.done();
                words = a;
                people = b;
                worded = true;
                return;
            }
        } catch (java.io.IOException | RuntimeException e) { Tv.log("the copy of the words", e); }
        Words w = new Words(), p = new Words();
        android.util.SparseIntArray at = new android.util.SparseIntArray(known);
        for (int n = 0; n < all.length; n++) {
            for (String x : spelt(all[n].name)) w.add(x, n);
            for (Item v = all[n]; v != null; v = v.next) { at.append(v.id, n); if (v.kind != Item.LIVE && !v.name.equals(all[n].name)) for (String x : spelt(v.name)) w.add(x, n); }
        }
        w.close();
        words = w;
        java.util.BitSet done = new java.util.BitSet(all.length);
        for (int from = 0, had = 1; had > 0; ) {
            had = 0;
            try (Cursor c = db.getReadableDatabase().rawQuery("SELECT id,about FROM item WHERE id>? AND +service>0 AND about IS NOT NULL ORDER BY id LIMIT 2000", new String[]{"" + from})) {
                while (c.moveToNext()) {
                    had++;
                    int n = at.get(from = c.getInt(0), -1);
                    if (n < 0 || done.get(n)) continue;
                    String about = c.getString(1);
                    about = about.indexOf('\n') >= 0 ? about.substring(about.indexOf('\n') + 1) : about.substring(BrowseScreen.plotOf(about).length());
                    if (about.isEmpty()) continue;
                    done.set(n);
                    for (String x : split(about)) p.add(x, n);
                }
            }
        }
        p.close();
        people = p;
    }

    private static final java.util.regex.Pattern SUBTITLE = java.util.regex.Pattern.compile("^(.{4,}?)(?:\\s[-\u2013\u2014]|\\s?:)\\s(.+)$"), ENGLISH = java.util.regex.Pattern.compile("(?i)(?<!\\p{L})(?:the|of|and|with|without|part|chapter|vol)(?!\\p{L})|^\\P{L}+$");

    /**
     * "Slow Horses \u2013 Ein Fall f\u00fcr Jackson Lamb" is Slow Horses: a second name that only translations have, for something of the same year.
     * If the long name exists in English or in a list for everybody, it is a title of its own, such as "Dexter: New Blood".
     */
    static void translated(Map<String, List<Item>> named) {
        Map<String, List<Item>> to = new java.util.LinkedHashMap<>();
        for (Map.Entry<String, List<Item>> e : named.entrySet()) {
            Item a = e.getValue().get(0);
            java.util.regex.Matcher m = a.name.indexOf(' ') < 0 ? null : SUBTITLE.matcher(a.name);
            if (m == null || !m.find() || ENGLISH.matcher(m.group(2)).find()) continue;
            List<Item> base = named.get(a.kind + Titles.group(m.group(1)));
            if (base == null || base == e.getValue()) continue;
            boolean all = true;
            for (Item t : e.getValue()) {
                boolean year = false;
                for (Item b : base) year |= t.year > 0 && b.year == t.year;
                all &= year && t.lang > 1 && t.lang != 3 && t.lang != Titles.MANY;
            }
            if (all) to.put(e.getKey(), base);
        }
        for (Map.Entry<String, List<Item>> e : to.entrySet()) if (!to.containsValue(named.get(e.getKey()))) e.getValue().addAll(named.remove(e.getKey()));
    }

    /** Titles with one name, split into the films they are: the same year, or one beside it. Without a year it joins only when there is no doubt. */
    static List<List<Item>> apart(List<Item> l) {
        List<List<Item>> out = new ArrayList<>();
        java.util.TreeMap<Integer, Integer> years = new java.util.TreeMap<>();
        // A date beside a show may be that of its latest season; the year in a name counts more.
        boolean named = false;
        for (Item t : l) named |= t.kind == Item.SERIES && t.year > 0 && (t.extra & Titles.GUESS) == 0;
        for (Item t : l) if (t.year > 0 && !(named && (t.extra & Titles.GUESS) != 0)) { Integer n = years.get((int) t.year); years.put((int) t.year, n == null ? 1 : n + 1); }
        Map<Integer, List<Item>> of = new HashMap<>();
        while (!years.isEmpty()) {
            int top = years.firstKey();
            for (Map.Entry<Integer, Integer> e : years.entrySet()) if (e.getValue() > years.get(top)) top = e.getKey();
            List<Item> g = new ArrayList<>();
            out.add(g);
            for (int y = top - 1; y <= top + 1; y++) if (years.remove(y) != null) of.put(y, g);
        }
        List<Item> rest = out.size() == 1 ? out.get(0) : new ArrayList<>();
        if (out.size() != 1) out.add(rest);
        for (Item t : l) { List<Item> g = of.get((int) t.year); (t.year == 0 || g == null ? rest : g).add(t); }
        // Without years "(US)" and "(UK)" tell two shows apart.
        final int lands = Titles.US | Titles.UK | Titles.AU;
        int seen = 0;
        for (Item t : rest) { if (out.size() == 1 && t.year > 0) return out; seen |= t.extra & lands; }
        if (Integer.bitCount(seen) < 2) return out;
        out.remove(rest);
        for (int land : new int[]{0, Titles.US, Titles.UK, Titles.AU}) { List<Item> g = new ArrayList<>(); for (Item t : rest) if ((t.extra & lands) == land) g.add(t); if (!g.isEmpty()) out.add(g); }
        return out;
    }

    /** Keeps the list object of the first one, so it can stand for all versions; the preferred version goes first inside it. */
    private static void join(Item first, Item t, boolean best) {
        first.genres |= t.genres;
        first.added = Math.max(first.added, t.added);
        if (first.rating == 0) first.rating = t.rating;
        if (t.archive > first.archive && first.kind == Item.LIVE && first.archive == 0) { t.next = first.next; first.next = t; return; }
        if (first.kind != Item.LIVE) {
            if (first.year == 0 || (first.extra & Titles.GUESS) != 0 && (t.extra & Titles.GUESS) == 0 && t.year > 0) first.year = t.year;
            if (first.name.equals(first.name.toUpperCase(java.util.Locale.ROOT)) && !t.name.equals(t.name.toUpperCase(java.util.Locale.ROOT)) && Titles.group(first.name).equals(Titles.group(t.name))) { first.name = t.name; first.hash = t.hash; }
        }
        Item p = first;
        while (p.next != null && (!best || rank(p.next) >= rank(t))) p = p.next;
        t.next = p.next;
        p.next = t;
    }

    private static int rank(Item t) { return t.quality * 2 + (t.lang == 1 ? 1 : 0); }

    static List<Item> versions(Item t, boolean best) { return versions(t, best, 0); }

    /** Versions, the one to play first at the front: in the language asked for, then the others one language after the other. */
    static List<Item> versions(Item t, boolean best, int lang) {
        List<Item> l = new ArrayList<>();
        boolean has = false;
        for (Item i = t; i != null; i = i.next) { l.add(i); has |= i.lang == lang; }
        if (t.kind == Item.LIVE) { if (best) Collections.sort(l, (a, b) -> b.quality - a.quality); return l; }
        final int first = lang > 0 && has ? lang : t.lang;
        Collections.sort(l, (a, b) -> {
            int x = turn(a, first), y = turn(b, first);
            if (x != y) return x - y;
            if (a.season != b.season) return a.season - b.season;
            return best ? worth(b) - worth(a) : 0;
        });
        return l;
    }
    private static int turn(Item t, int first) { return (t.lang == first ? 0 : t.lang == Titles.MANY ? 1 : t.lang == 0 ? 99 : t.lang + 1) * 2 + ((t.extra & Titles.SUBS) != 0 ? 1 : 0); }
    private static int worth(Item t) { return ((t.extra & Titles.CAM) != 0 ? -64 : 0) + t.quality * 8 + ((t.extra & Titles.THREE_D) != 0 ? -4 : 0) + ((t.extra & Titles.DOLBY) != 0 ? 2 : 0) + ((t.extra & Titles.HDR) != 0 ? 1 : 0); }

    /** What tells versions apart, and only that: "English, 4K HDR", "French with subtitles". */
    List<String> labels(List<Item> l) {
        final int n = l.size(), base = 3;
        String[][] p = new String[n][];
        for (int i = 0; i < n; i++) {
            Item t = l.get(i);
            int x = t.extra;
            String lang = t.lang > 0 && t.lang < Titles.LANGS.length ? Titles.LANGS[t.lang] : "", light = (x & Titles.DOLBY) != 0 ? "Dolby Vision" : (x & Titles.HDR) != 0 ? "HDR" : "";
            if ((x & Titles.SUBS) != 0) lang = lang.isEmpty() ? "With subtitles" : lang + " with subtitles";
            String q = (Titles.quality(t.quality) + " " + light).trim();
            if ((x & Titles.THREE_D) != 0) q = (q + " 3D").trim();
            if ((x & Titles.CAM) != 0) q = q.isEmpty() ? "filmed in a cinema" : q + ", filmed in a cinema";
            if ((x & Titles.EDITION) != 0 && t.tag != null) q = q.isEmpty() ? t.tag : t.tag + ", " + q;
            p[i] = new String[]{lang, t.season > 0 ? "season " + t.season : "", q, t.tag, (x & Titles.ALSO) != 0 ? "many languages" : (x & Titles.DUB) != 0 ? "dubbed" : "", (x & Titles.HEVC) != 0 ? "HEVC" : "", t.cat >= 0 && t.cat < cats.size() ? cats.get(t.cat).name : "", service(t.service)};
        }
        for (String[] x : p) for (int k = 0; k < x.length; k++) if (x[k] != null) x[k] = x[k].replaceAll("[\u272a\u2605]", "").trim();      // stars a service puts before its names
        List<String> out = new ArrayList<>(Collections.nCopies(n, ""));
        for (int k = 0; k < p[0].length; k++) {
            boolean[] add = new boolean[n];
            for (int i = 0; i < n; i++) for (int j = 0; j < n; j++) if ((k < base || out.get(i).equals(out.get(j))) && !(p[i][k] == null ? "" : p[i][k]).equals(p[j][k] == null ? "" : p[j][k])) add[i] = true;
            for (int i = 0; i < n; i++) if (add[i]) {
                String s = p[i][k] == null ? "" : p[i][k], had = out.get(i);
                if (s.isEmpty() && k == 0) s = "Unknown language";
                if (!s.isEmpty()) out.set(i, had.isEmpty() ? s.substring(0, 1).toUpperCase(java.util.Locale.ROOT) + s.substring(1) : had + ", " + s);
            }
        }
        Map<String, Integer> count = new HashMap<>();
        for (int i = 0; i < n; i++) {
            String s = out.get(i);
            Integer c = count.get(s);
            count.put(s, c == null ? c = 1 : ++c);
            if (s.isEmpty()) out.set(i, n > 1 ? "Version " + c : "Version"); else if (c > 1) out.set(i, s + ", number " + c);
        }
        return out;
    }

    // A plain table instead of a map: with a hundred thousand titles that saves a lot of memory.
    private static int spot(int service, int kind, String xid) { int h = (xid.hashCode() * 31 + kind) * 31 + service; return h ^ h >>> 15; }

    private void learn(Item t) {
        if (++known * 2 > keys.length) {
            Item[] old = keys;
            keys = new Item[Math.max(1024, old.length * 2)];
            for (Item o : old) if (o != null) put(o);
        }
        put(t);
    }

    private void put(Item t) {
        int i = spot(t.service, t.kind, t.xid) & keys.length - 1;
        while (keys[i] != null) i = i + 1 & keys.length - 1;
        keys[i] = t;
    }

    Item get(String key) {
        String[] p = key == null ? new String[0] : key.split(":", 3);
        if (p.length < 3 || !p[0].matches("\\d+") || !p[1].matches("\\d") || known == 0) return null;
        int service = Integer.parseInt(p[0]), kind = Integer.parseInt(p[1]);
        for (int i = spot(service, kind, p[2]) & keys.length - 1; keys[i] != null; i = i + 1 & keys.length - 1)
            if (keys[i].service == service && keys[i].kind == kind && keys[i].xid.equals(p[2])) return keys[i];
        return null;
    }

    // ---- what Movies and Shows open with

    /** All that only depends on the list itself. It is worked out once when an update ends and read back at every start. */
    static final class Front {
        /** How many titles each kind and each language has, and the kinds with any, the largest first. */
        final int[] count = new int[Titles.GENRES.length], langs = new int[128];
        List<Integer> kinds = new ArrayList<>();
        List<Item> fresh = new ArrayList<>(), rated = new ArrayList<>();
        /** The newest of each kind. */
        final List<List<Item>> lately = new ArrayList<>();
        List<From.Shown> on = new ArrayList<>();
    }
    private static final int ROW = 40;
    private final Front[] fronts = new Front[3];
    private boolean looked;

    Front front(byte kind) {
        synchronized (fronts) {
            if (!looked) { looked = true; readFronts(); }
            if (fronts[kind] == null) fronts[kind] = work(kind);
            return fronts[kind];
        }
    }

    private Front work(byte kind) {
        long began = System.nanoTime();
        Front f = new Front();
        List<Item> l = new ArrayList<>();
        for (Item t : kind == Item.MOVIE ? movies : shows) {
            for (Item v = t; v != null; v = v.next) if (v.lang >= 0) f.langs[v.lang]++;
            if (t.adult) continue;
            l.add(t);
            for (int g = 0; g < f.count.length; g++) if ((t.genres >> g & 1) == 1) f.count[g]++;
        }
        for (int g = 0; g < f.count.length; g++) { f.lately.add(new ArrayList<>()); if (f.count[g] > 0 && g != 6 && g != 21) f.kinds.add(g); }
        Collections.sort(f.kinds, (a, b) -> f.count[b] - f.count[a]);
        Collections.sort(l, order("known"));
        f.on = From.of(this, l, l.subList(0, Math.min(3000, l.size())));
        Collections.sort(l, order("rating"));
        f.rated = new ArrayList<>(l.subList(0, Math.min(ROW, l.size())));
        Collections.sort(l, order("new"));
        f.fresh = new ArrayList<>(l.subList(0, Math.min(ROW, l.size())));
        for (Item t : l) for (int g = 0; g < f.count.length; g++) if ((t.genres >> g & 1) == 1 && f.lately.get(g).size() < ROW) f.lately.get(g).add(t);
        Tv.log("rows of " + l.size() + " titles in " + (System.nanoTime() - began) / 1000000 + " ms", null);
        return f;
    }

    private java.io.File rows() { return new java.io.File(place.getPath() + ".rows"); }

    /** Works them out if that has not happened since the last update, and keeps them for the next start. */
    void keepFronts() {
        front(Item.MOVIE);
        front(Item.SERIES);
        if (place == null) return;
        synchronized (fronts) {
            try (Snapshot.In in = new Snapshot.In(rows())) { if (in.stamp == mix(stamp, From.version())) return; } catch (java.io.IOException e) { /* not there yet */ }
            Map<Item, Integer> at = new java.util.IdentityHashMap<>();
            for (Front f : fronts) if (f != null) {
                List<List<Item>> all = new ArrayList<>(f.lately);
                all.add(f.fresh); all.add(f.rated);
                for (From.Shown s : f.on) all.add(s.top);
                for (List<Item> l : all) for (Item t : l) at.put(t, -1);
            }
            for (int i = 0; i < all.length; i++) if (at.containsKey(all[i])) at.put(all[i], i);
            try (Snapshot.Out o = new Snapshot.Out(rows(), mix(stamp, From.version()))) {
                byte[] s = serving();
                o.n(s.length);
                for (byte b : s) o.n(b);
                o.n(marks.size());
                for (Map.Entry<String, Integer> e : marks.entrySet()) { o.s(e.getKey()); o.n(e.getValue()); }
                for (int kind = 1; kind < 3; kind++) {
                    Front f = fronts[kind];
                    for (int n : f.count) o.n(n);
                    for (int n : f.langs) o.n(n);
                    o.n(f.kinds.size());
                    for (int k : f.kinds) o.n(k);
                    put(o, f.fresh, at); put(o, f.rated, at);
                    for (List<Item> l : f.lately) put(o, l, at);
                    o.n(f.on.size());
                    for (From.Shown x : f.on) { o.n(x.which); o.n(x.count); put(o, x.top, at); }
                }
                o.done();
            } catch (java.io.IOException e) { Tv.log("keeping the rows", e); }
        }
    }
    private static void put(Snapshot.Out o, List<Item> l, Map<Item, Integer> at) throws java.io.IOException { o.n(l.size()); for (Item t : l) o.n(at.get(t)); }
    private List<Item> take(Snapshot.In in) throws java.io.IOException { List<Item> l = new ArrayList<>(); for (int n = (int) in.n(); n > 0; n--) l.add(all[(int) in.n()]); return l; }

    private void readFronts() {
        if (place == null || !rows().exists()) return;
        try (Snapshot.In in = new Snapshot.In(rows())) {
            if (in.stamp != mix(stamp, From.version())) return;
            byte[] s = new byte[(int) in.n()];
            for (int i = 0; i < s.length; i++) s[i] = (byte) in.n();
            Map<String, Integer> m = new HashMap<>();
            for (int n = (int) in.n(); n > 0; n--) { String w = in.s(); m.put(w, (int) in.n()); }
            Front[] got = new Front[3];
            for (int kind = 1; kind < 3; kind++) {
                Front f = got[kind] = new Front();
                for (int i = 0; i < f.count.length; i++) f.count[i] = (int) in.n();
                for (int i = 0; i < f.langs.length; i++) f.langs[i] = (int) in.n();
                for (int n = (int) in.n(); n > 0; n--) f.kinds.add((int) in.n());
                f.fresh = take(in); f.rated = take(in);
                for (int i = 0; i < f.count.length; i++) f.lately.add(take(in));
                for (int n = (int) in.n(); n > 0; n--) { int which = (int) in.n(), count = (int) in.n(); f.on.add(new From.Shown(which, count, take(in))); }
            }
            in.done();
            if (s.length != cats.size()) return;
            serving = s;
            marks.putAll(m);
            fronts[1] = got[1]; fronts[2] = got[2];
        } catch (java.io.IOException | RuntimeException e) { Tv.log("the copy of the rows", e); }
    }

    private byte[] serving() {
        byte[] s = serving;
        if (s == null) { s = new byte[cats.size()]; for (int i = 0; i < s.length; i++) s[i] = (byte) From.in(cats.get(i).name); serving = s; }
        return s;
    }

    private volatile byte[] serving;
    private final Map<String, Integer> marks = new java.util.concurrent.ConcurrentHashMap<>();
    /** The streaming services a title is on, one bit for each of From.ALL: by the categories of all its versions, and by marks in their names. */
    long from(Item t) {
        byte[] s = serving();
        long m = 0;
        for (Item v = t; v != null; v = v.next) {
            if (v.cat >= 0 && v.cat < s.length && s[v.cat] >= 0) m |= 1L << s[v.cat];
            if (v.tag != null) { Integer i = marks.get(v.tag); if (i == null) marks.put(v.tag, i = From.in(v.tag)); if (i >= 0) m |= 1L << i; }
        }
        return m;
    }

    /** The entry shown in lists that stands for this title and its other versions. A channel that is hidden still has one, as the service says. */
    Item head(Item t) {
        if (t == null) return null;
        Item x = t.kind == Item.LIVE ? seen(t) : null;
        if (x != null) return x;
        if (t.at < all.length && all[t.at].contains(t)) return all[t.at];
        for (Item h : t.kind == Item.LIVE ? whole : t.kind == Item.MOVIE ? movies : shows) if (h.contains(t)) return h;
        return t;
    }
    /** A title as this person sees it, or null for a channel they hid. */
    Item seen(Item t) {
        Lineup l = line;
        if (l == null || t.kind != Item.LIVE || !l.other.containsKey(t.at)) return t;
        return l.other.get(t.at);
    }
    /** Finds these titles in the user's service, by name and year. */
    void match(List<Discover.Card> cards) {
        for (Discover.Card c : cards) for (String s : new String[]{c.name, c.other}) {
            if (s == null || s == c.other && s.equals(c.name)) continue;
            String p = Titles.same(s);
            if (p.isEmpty()) continue;
            long h = (long) p.hashCode() << 32;
            for (int i = from(h); i < called.length && called[i] >> 32 == h >> 32; i++) {
                Item t = all[(int) called[i]];
                if (t.kind != c.kind || t.year > 0 && c.year > 0 && Math.abs(t.year - c.year) > 1 || c.item != null && off(t, c) >= off(c.item, c)) continue;
                for (Item v = t; v != null; v = v.next) if (p.equals(Titles.same(v.name))) { c.item = t; break; }
            }
        }
    }
    private int from(long h) { int i = Arrays.binarySearch(called, h); return i < 0 ? -i - 1 : i; }
    private static int off(Item t, Discover.Card c) { return t.year == 0 || c.year == 0 ? 2 : Math.abs(t.year - c.year); }

    boolean isEmpty() { return all.length == 0; }
    String service(int id) { String s = services.get(id); return s == null ? "" : s; }
    int size() { return all.length; }

    Item channel(int service, String epg) {
        for (Item t : channels) for (Item v = t; v != null; v = v.next) if (v.service == service && epg.equals(v.epg)) return t;
        return null;
    }

    // ---------------------------------------------------------------- search

    static List<String> split(String s) {
        List<String> l = new ArrayList<>();
        String t = Titles.plain(s);
        int from = -1;
        for (int i = 0; i <= t.length(); i++) {
            boolean in = i < t.length() && (Character.isLetterOrDigit(t.charAt(i)) || quote(t.charAt(i)) && from >= 0);
            if (in && from < 0) from = i;
            if (!in && from >= 0) { l.add(t.substring(from, i).replace("'", "").replace("\u2019", "")); from = -1; }
        }
        return l;
    }
    private static boolean quote(char c) { return c == '\'' || c == '\u2019'; }

    /** The words of a name, and the other ways to type them: "Loki's" is also "loki", "Spider-Man" also "spiderman". */
    private static List<String> spelt(String name) {
        List<String> l = split(name);
        boolean odd = false;
        for (int i = 0; i < name.length() && !odd; i++) odd = quote(name.charAt(i)) || name.charAt(i) == '-' || name.charAt(i) == '.';
        if (odd) for (String p : Titles.plain(name).split("[\\s,:;/()]+")) {
            if (p.endsWith("'s") || p.endsWith("\u2019s")) l.addAll(split(p.substring(0, p.length() - 2)));
            String whole = Titles.same(p);
            if (whole.length() > 1 && !l.contains(whole)) l.add(whole);
        }
        return l;
    }

    private static final Set<String> SMALL = new HashSet<>(Arrays.asList("a an the of in on at to for with and or from le la les l un une de du des d et el los las y il lo gli i der die das und".split(" "))),
            ARTICLE = new HashSet<>(Arrays.asList("a an the le la les l el los las il lo gli i der die das".split(" "))), PLAIN = new HashSet<>(Arrays.asList("movie movies film films show shows series channel channels".split(" ")));

    static final class Hit {
        final Item item;
        /** 0 the very title, 1 it but for "The", 2 begins with the words, 3 has them all, 4 and 5 the same while the last word is being typed. */
        final int level;
        Hit(Item item, int level) { this.item = item; this.level = level; }
    }

    static final class Found {
        /** By name, and apart from those the titles with an actor, a director or a kind of that name. */
        final List<Hit> hits = new ArrayList<>(), others = new ArrayList<>();
        /** What the words were taken to mean, when they were misspelt. */
        String instead;
    }

    /** The titles called that, the closest name first. Spelling mistakes are only looked at when nothing has the words as they are. */
    Found search(String query, int kinds, int max) {
        Found f = words(query, kinds, max);
        Lineup l = line;
        if (l == null || (kinds & 1) == 0) return f;
        // Channels as this person sees them, also by the names that the household gave them.
        Set<Item> had = new HashSet<>();
        for (List<Hit> some : java.util.Arrays.asList(f.hits, f.others)) for (int i = some.size() - 1; i >= 0; i--) {
            Item x = seen(some.get(i).item);
            if (x == null) some.remove(i); else { some.set(i, new Hit(x, some.get(i).level)); had.add(x); }
        }
        for (Item t : l.renamed) if (!had.contains(t) && score(query, t.name) > 0) f.hits.add(new Hit(t, 2));
        Collections.sort(f.hits, (a, b) -> a.level - b.level);
        return f;
    }
    private Found words(String query, int kinds, int max) {
        Found f = new Found();
        List<String> q = split(query);
        if (q.isEmpty() || all.length == 0) return f;
        finish();
        if (q.size() > 30) q = q.subList(0, 30);
        if (find(f, q, kinds, max)) return f;
        List<String> strong = new ArrayList<>(q);
        strong.removeAll(SMALL);
        if (!strong.isEmpty() && strong.size() < q.size() && find(f, strong, kinds, max)) return f;
        List<List<String>> tries = new ArrayList<>();
        tries.add(new ArrayList<>());
        boolean changed = false;
        for (int i = 0; i < q.size(); i++) {
            String w = q.get(i);
            boolean last = i == q.size() - 1;
            if (w.length() < 4 || words.has(w) || people.has(w) || last && (words.begins(w) || people.begins(w))) { for (List<String> t : tries) t.add(w); continue; }
            List<String> near = near(w, last);
            if (near.isEmpty()) return f;
            changed = true;
            List<List<String>> more = new ArrayList<>();
            for (List<String> t : tries) for (String x : near) if (more.size() < 12) { List<String> y = new ArrayList<>(t); y.add(x); more.add(y); }
            tries = more;
        }
        if (changed) for (List<String> t : tries) if (find(f, t, kinds, max)) { f.instead = String.join(" ", t); return f; }
        return f;
    }

    /** Known words one or two letters away, the closest and most used first. */
    private List<String> near(String w, boolean typing) {
        final int a = w.length(), allowed = a >= 8 ? 2 : 1;
        List<Object[]> l = new ArrayList<>();
        for (Words x : new Words[]{words, people}) for (int i = 0; i < x.all.length; i++) {
            String o = x.all[i];
            int b = o.length();
            if (b < 3 || b < a - allowed || o.charAt(0) != w.charAt(0) && o.charAt(1) != w.charAt(1) && o.charAt(0) != w.charAt(1) && o.charAt(1) != w.charAt(0)) continue;
            int d = b <= a + allowed ? steps(w, o, allowed) : allowed + 1;
            if (d > allowed && typing && a >= 5 && b > a) { d = steps(w, o.substring(0, a), 1); d = d > 1 ? allowed + 1 : allowed; }      // half a word, with a mistake in it
            if (d <= allowed) l.add(new Object[]{o, d * 1000 + (o.charAt(0) == w.charAt(0) ? 0 : 500) - Math.min(400, x.where[i].length)});
        }
        Collections.sort(l, (p, r) -> (int) p[1] - (int) r[1]);
        List<String> out = new ArrayList<>();
        for (Object[] o : l) if (out.size() < 5 && !out.contains(o[0])) out.add((String) o[0]);
        return out;
    }

    /** The name of the version that is called exactly this, or that of the title. */
    private static String called(Item t, String whole) {
        if (t.kind != Item.LIVE) for (Item v = t.next; v != null; v = v.next) if (!v.name.equals(t.name) && Titles.same(v.name).equals(whole)) return v.name;
        return t.name;
    }

    private boolean find(Found f, List<String> q, int kinds, int max) {
        final int full = (1 << q.size()) - 1;
        String last = q.get(q.size() - 1), whole = String.join("", q), line = String.join(" ", q);
        int[] has = new int[all.length], begun = new int[all.length];
        for (int i = 0; i < q.size(); i++) {
            String w = q.get(i);
            words.mark(w, 1 << i, has, i == q.size() - 1 ? begun : null);
            // "loki 2021": the year is not in the name.
            if (q.size() > 1 && w.matches("(?:19|20)\\d{0,2}")) { int by = w.length() == 4 ? 1 : w.length() == 3 ? 10 : 100, y = Integer.parseInt(w); for (int n = 0; n < all.length; n++) if (all[n].year / by == y) has[n] |= 1 << i; }
        }
        final int hash = whole.hashCode();
        java.util.BitSet exact = new java.util.BitSet();
        for (int i = from((long) hash << 32); i < called.length && called[i] >> 32 == hash; i++) exact.set((int) called[i]);
        long[] rank = new long[256];
        int count = 0;
        for (int n = 0; n < all.length; n++) {
            boolean words = has[n] == full, typing = !words && (has[n] | begun[n]) == full, same = names[n] == hash;
            if (!words && !typing && !same || (kinds >> all[n].kind & 1) == 0) continue;
            String name = exact.get(n) ? called(all[n], whole) : all[n].name;
            int level = (same || name != all[n].name) && Titles.same(name).equals(whole) ? 0 : words ? 3 : typing ? 5 : 9;
            if (level == 9) continue;
            if (level > 0) { int b = begins(name, line); if (b == 1 && words) level = 1; else if (b > 0) level = b == 3 ? 4 : words ? 2 : level; }
            if (count == rank.length) rank = Arrays.copyOf(rank, count * 2);
            rank[count++] = order(all[n], level, n);
        }
        Arrays.sort(rank, 0, count);
        for (int i = 0; i < Math.min(max, count); i++) f.hits.add(new Hit(all[(int) (rank[i] & 0xfffff)], (int) (rank[i] >> 58)));

        // Actors, directors and kinds, only when the words are not just a few letters.
        int asked = 0, wanted = 0;
        boolean kind = true;
        for (String w : q) if (PLAIN.contains(w)) wanted |= w.startsWith("ch") ? 1 : w.startsWith("s") ? 4 : 2; else { int g = Titles.asked(w); kind &= g != 0; asked |= g; }
        kind &= asked != 0;
        Arrays.fill(begun, 0);
        int[] who = new int[all.length];
        if (last.length() > 2 || q.size() > 1) for (int i = 0; i < q.size(); i++) people.mark(q.get(i), 1 << i, who, i == q.size() - 1 && last.length() > 2 ? begun : null);
        int more = 0;
        for (int n = 0; n < all.length; n++) {
            Item t = all[n];
            boolean by = who[n] == full || (who[n] | begun[n]) == full;
            if (!by && !(kind && (t.genres & asked) != 0) || (kinds >> t.kind & 1) == 0 || (has[n] | (by ? 0 : begun[n])) == full || wanted != 0 && (wanted >> t.kind & 1) == 0) continue;
            if (more == rank.length) rank = Arrays.copyOf(rank, more * 2);
            rank[more++] = order(t, by ? 6 : 7, n);
        }
        Arrays.sort(rank, 0, more);
        Set<Item> had = new HashSet<>();
        for (Hit h : f.hits) had.add(h.item);
        for (int i = 0; i < more && f.others.size() < Math.min(max, 40); i++) { Item t = all[(int) (rank[i] & 0xfffff)]; if (!had.contains(t)) f.others.add(new Hit(t, (int) (rank[i] >> 58))); }
        return !f.hits.isEmpty() || !f.others.isEmpty();
    }

    /** One number to sort by: how close the name is, then the best rated, then the newest. */
    private static long order(Item t, int level, int n) {
        return (long) level << 58 | (long) (1000 - Math.max(0, Math.min(1000, Math.round(t.rating * 100)))) << 48 | (long) (4095 - Math.max(0, Math.min(4095, t.year))) << 36 | (long) (65535 - Math.max(0, Math.min(65535, t.added / 86400))) << 20 | n;
    }

    /** 1 when a name is these words but for "The", 2 when it begins with them, 3 when the last one goes on, 0 for no. */
    private static int begins(String name, String line) {
        char f = name.isEmpty() ? ' ' : Character.toLowerCase(name.charAt(0));
        if (f < 128 && Character.isLetterOrDigit(f) && f != line.charAt(0) && "atledig".indexOf(f) < 0) return 0;       // most are done here
        String s = Titles.plain(name);
        int from = 0, n = s.length();
        for (int k = 0; k < 2; k++) {
            while (from < n && !Character.isLetterOrDigit(s.charAt(from))) from++;
            int i = from, j = 0;
            for (boolean gap = false; i < n && j < line.length(); i++) {
                char c = s.charAt(i);
                if (quote(c)) continue;
                if (!Character.isLetterOrDigit(c)) { gap = true; continue; }
                if (gap && line.charAt(j) != ' ') break;
                if (gap) j++;
                gap = false;
                if (j >= line.length() || line.charAt(j) != c) break;
                j++;
            }
            if (j == line.length()) {
                while (i < n && quote(s.charAt(i))) i++;
                if (i < n && Character.isLetterOrDigit(s.charAt(i))) return 3;
                while (i < n && !Character.isLetterOrDigit(s.charAt(i))) i++;
                return i == n && k == 1 ? 1 : 2;
            }
            int e = from;
            while (e < n && e - from < 4 && Character.isLetterOrDigit(s.charAt(e))) e++;
            if (e == n || e - from > 3 || !ARTICLE.contains(s.substring(from, e))) return 0;
            from = e;
        }
        return 0;
    }

    /** Letters to add, drop, change or swap to get from one word to the other. */
    static int steps(String a, String b, int limit) {
        int n = b.length();
        int[] before = new int[n + 1], last = new int[n + 1], now = new int[n + 1];
        for (int j = 0; j <= n; j++) last[j] = j;
        for (int i = 1; i <= a.length(); i++) {
            now[0] = i;
            int low = i;
            for (int j = 1; j <= n; j++) {
                int c = a.charAt(i - 1) == b.charAt(j - 1) ? 0 : 1;
                int v = Math.min(Math.min(last[j] + 1, now[j - 1] + 1), last[j - 1] + c);
                if (i > 1 && j > 1 && a.charAt(i - 1) == b.charAt(j - 2) && a.charAt(i - 2) == b.charAt(j - 1)) v = Math.min(v, before[j - 2] + 1);
                now[j] = v;
                low = Math.min(low, v);
            }
            if (low > limit) return limit + 1;
            int[] t = before; before = last; last = now; now = t;
        }
        return last[n];
    }

    /** How well a line of text answers a search, for short lists such as history: all words must be there, the last one may be half typed. */
    float score(String query, String text) {
        List<String> q = split(query), w = spelt(text);
        if (q.isEmpty()) return 0;
        boolean whole = true;
        for (int i = 0; i < q.size(); i++) {
            String x = q.get(i);
            if (w.contains(x)) continue;
            whole = false;
            boolean some = q.size() > 1 && SMALL.contains(x);
            if (i == q.size() - 1) for (String y : w) some |= y.startsWith(x);
            if (!some) return 0;
        }
        return Titles.same(text).startsWith(String.join("", q)) ? whole ? 1 : 0.95f : whole ? 0.9f : 0.8f;
    }

    // ---------------------------------------------------------------- suggestions

    /** Close to this one: the same kinds, people they share, the time it is from, and how well it is rated. */
    List<Item> like(Item t, int max) { return near(Collections.singletonList(t), t.kind, max); }

    List<Item> forYou(List<Item> seen, byte kind, int max) {
        List<Item> s = new ArrayList<>();
        for (Item t : seen) if (t.kind != Item.LIVE && s.size() < 30) s.add(t);
        if (!s.isEmpty()) return near(s, kind, max);
        List<Item> l = new ArrayList<>(kind == Item.MOVIE ? movies : shows);
        Collections.sort(l, (a, b) -> Float.compare(b.rating, a.rating));
        return l.subList(0, Math.min(max, l.size()));
    }

    private static final int VAGUE = Titles.MOVIES | 1 << 20 | 1 << 21;
    private List<Item> near(List<Item> of, byte kind, int max) {
        float[] genre = new float[Titles.GENRES.length], shared = new float[all.length];
        int years = 0, dated = 0, langs = 0;
        for (Item t : of) {
            int g = t.genres & ~VAGUE;
            for (int i = 0; i < genre.length; i++) if ((g >> i & 1) == 1) genre[i] += 1f / Integer.bitCount(g) / of.size();
            if (t.year > 0) { years += t.year; dated++; }
            if (t.lang == of.get(0).lang) langs++;
            String about = db == null ? null : db.more(t.id)[3];
            if (about == null || about.indexOf('\n') < 0) continue;
            int n = 0;
            for (String who : about.substring(about.indexOf('\n') + 1).split("[,.]\\s+")) {
                List<String> w = split(who);
                if (w.size() < 2 || w.size() > 5 || n++ == 8) continue;
                int[] has = new int[all.length];
                for (int i = 0; i < w.size(); i++) people.mark(w.get(i), 1 << i, has, null);
                for (int k = 0; k < has.length; k++) if (has[k] == (1 << w.size()) - 1) shared[k] += 0.6f / of.size();
            }
        }
        Set<Item> not = java.util.Collections.newSetFromMap(new java.util.IdentityHashMap<>());
        for (Item t : of) not.add(head(t));
        long[] rank = new long[all.length];
        int count = 0;
        for (int n = 0; n < all.length; n++) {
            Item t = all[n];
            if (t.kind != kind || t.adult || not.contains(t)) continue;
            float s = Math.min(1.5f, shared[n]) + t.rating * 0.04f;
            int g = t.genres & ~VAGUE;
            for (int i = 0; g != 0 && i < genre.length; i++) if ((g >> i & 1) == 1) s += genre[i] / (float) Math.sqrt(Integer.bitCount(g));
            if (dated > 0 && t.year > 0) s += 0.3f - 0.01f * Math.min(30, Math.abs(t.year - years / dated));
            if (langs * 2 > of.size()) for (Item v = t; v != null; v = v.next) if (v.lang == of.get(0).lang) { s += 0.15f; break; }
            rank[count++] = (long) (1000000 - Math.round(s * 10000)) << 20 | n;
        }
        Arrays.sort(rank, 0, count);
        List<Item> l = new ArrayList<>();
        for (int i = 0; i < Math.min(max, count); i++) l.add(all[(int) (rank[i] & 0xfffff)]);
        return l;
    }

    private static int versions(Item t) { int n = 0; for (Item v = t; v != null; v = v.next) n++; return n; }
    /** By letters, but numbers as numbers: Sport 2 comes before Sport 11. */
    static int natural(String a, String b) {
        int i = 0, j = 0, n = a.length(), m = b.length();
        while (i < n && !Character.isLetterOrDigit(a.charAt(i))) i++;
        while (j < m && !Character.isLetterOrDigit(b.charAt(j))) j++;
        while (i < n && j < m) {
            char x = a.charAt(i), y = b.charAt(j);
            if (x >= '0' && x <= '9' && y >= '0' && y <= '9') {
                while (i < n && a.charAt(i) == '0') i++;
                while (j < m && b.charAt(j) == '0') j++;
                int p = i, q = j;
                while (i < n && a.charAt(i) >= '0' && a.charAt(i) <= '9') i++;
                while (j < m && b.charAt(j) >= '0' && b.charAt(j) <= '9') j++;
                if (i - p != j - q) return i - p - (j - q);
                for (; p < i; p++, q++) if (a.charAt(p) != b.charAt(q)) return a.charAt(p) - b.charAt(q);
                continue;
            }
            x = Character.toLowerCase(Character.toUpperCase(x));
            y = Character.toLowerCase(Character.toUpperCase(y));
            if (x != y) return x - y;
            i++;
            j++;
        }
        return i < n ? 1 : j < m ? -1 : a.compareTo(b);
    }

    static Comparator<Item> order(String by) {
        switch (by) {
            case "name": return (a, b) -> natural(a.name, b.name);
            case "rating": return (a, b) -> Float.compare(b.rating, a.rating);
            case "year": return (a, b) -> b.year - a.year;
            case "known": return (a, b) -> { int x = versions(a), y = versions(b); return x != y ? y - x : Float.compare(b.rating, a.rating); };      // what many countries carry is what people know
            default: return (a, b) -> Integer.compare(b.added, a.added);
        }
    }
}
