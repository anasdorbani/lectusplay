package dev.couch.browser;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Locale;

/**
 * Which titles are the same work under another name. A service lists a show once for each language, each time as it is called there:
 * "Harbour Lights" and "Luces del puerto". They are one when TMDB has one number for them, when they show the same poster,
 * or when the same people play in them in the same year and only the language differs.
 */
final class Works {
    /** More titles than this with one picture: it stands for "no picture". */
    private static final int MANY = 12;
    private static final int PLACE = 20;
    private static final long REST = (1L << PLACE) - 1;

    // One number for each clue, with the place of the title in the last bits: sorted, equal clues stand side by side. No maps, as there can be a hundred thousand of them.
    private final long[][] clues = new long[3][];
    private final int[] n = new int[3];
    Works(int most) { for (int i = 0; i < 3; i++) clues[i] = new long[Math.min(most, 1024)]; }

    private void add(int which, long clue, int at) {
        if (clue == 0 || at > REST) return;
        if (n[which] == clues[which].length) clues[which] = Arrays.copyOf(clues[which], n[which] * 2);
        clues[which][n[which]++] = clue << PLACE | at;
    }

    /** `at` is the place of the title in the list that join() gets. */
    void add(Item t, int at, int tmdb, String picture, String people) {
        if (tmdb > 0) add(0, sum(t.kind, "" + tmdb), at);
        String p = picture(picture);
        if (p != null) add(1, sum(t.kind, p), at);
        String who = t.year > 0 ? people(people) : null;
        if (who != null) add(2, sum(t.kind, t.year + who), at);
    }

    /** The groups, with those of one work put together: each keeps the place of its first. */
    List<List<Item>> join(List<Item> all, List<List<Item>> groups) {
        int[] of = new int[all.size()], up = new int[groups.size()];
        Arrays.fill(of, -1);
        for (int g = 0; g < up.length; g++) { up[g] = g; for (Item t : groups.get(g)) of[t.at] = g; }
        int[] near = new int[MANY];
        boolean any = false;
        for (int c = 0; c < 3; c++) {
            long[] a = clues[c];
            Arrays.sort(a, 0, n[c]);
            for (int i = 0, end; i < n[c]; i = end) {
                for (end = i + 1; end < n[c] && a[end] >>> PLACE == a[i] >>> PLACE; end++) { }
                int k = 0;
                boolean many = false;
                for (int x = i; x < end && !many; x++) {
                    int g = of[(int) (a[x] & REST)];
                    if (g < 0) continue;
                    g = root(up, g);
                    boolean had = false;
                    for (int y = 0; y < k; y++) had |= near[y] == g;
                    if (had) continue;
                    if (k == MANY) many = true; else near[k++] = g;
                }
                if (many) continue;
                for (int x = 0; x < k; x++) for (int y = x + 1; y < k; y++) {
                    int p = root(up, near[x]), q = root(up, near[y]);
                    if (p == q || !fit(groups.get(near[x]), groups.get(near[y]), c == 2)) continue;
                    up[Math.max(p, q)] = Math.min(p, q);
                    any = true;
                }
            }
        }
        if (!any) return groups;
        List<List<Item>> out = new ArrayList<>(groups.size());
        int[] to = new int[up.length];
        for (int g = 0; g < up.length; g++) {
            int r = root(up, g);
            if (r == g) { to[g] = out.size(); out.add(groups.get(g)); } else out.get(to[r]).addAll(groups.get(g));
        }
        return out;
    }

    private static int root(int[] up, int g) { while (up[g] != g) g = up[g] = up[up[g]]; return g; }

    /** Nothing speaks against it. "Part 1" and "Part 2" may share a poster, and so may an old film and the new one of that name. */
    private static boolean fit(List<Item> a, List<Item> b, boolean translated) {
        Item x = a.get(0), y = b.get(0);
        if (!digits(x.name).equals(digits(y.name))) return false;
        int i = year(a), j = year(b);
        if (i > 0 && j > 0 && Math.abs(i - j) > 1) return false;
        final int lands = Titles.US | Titles.UK | Titles.AU;
        if ((x.extra & lands) != 0 && (y.extra & lands) != 0 && (x.extra & lands) != (y.extra & lands)) return false;
        if (!translated) return true;
        long l = 0;
        for (Item t : a) { if (t.lang <= 0) return false; l |= 1L << t.lang; }
        for (Item t : b) if (t.lang <= 0 || (l >> t.lang & 1) == 1) return false;
        return true;
    }

    /** The year that is sure: the date beside a show may be that of its latest season. */
    private static int year(List<Item> l) { for (Item t : l) if (t.year > 0 && (t.kind == Item.MOVIE || (t.extra & Titles.GUESS) == 0)) return t.year; return 0; }

    static String digits(String s) {
        StringBuilder b = null;
        for (int i = 0; i < s.length(); i++) if (Character.isDigit(s.charAt(i))) { if (b == null) b = new StringBuilder(); b.append(s.charAt(i)); }
        return b == null ? "" : b.toString();
    }

    // ---------------------------------------------------------------- the clues

    /**
     * What tells a picture from all others. Files from TMDB have a long name of their own, which is the same at every size and in every copy;
     * a short one such as "12.jpg" only counts with its whole address.
     */
    static String picture(String url) {
        if (url == null || !url.startsWith("http")) return null;
        String file = file(url);
        if (file != null) return file;
        int end = url.indexOf('?');
        return end < 0 ? url : url.substring(url.lastIndexOf('/', end) + 1, end).indexOf('.') < 0 ? url : url.substring(0, end);
    }
    /** The long name, or null when it is not one. */
    static String file(String url) {
        if (url == null) return null;
        int end = url.indexOf('?');
        if (end < 0) end = url.length();
        int from = url.lastIndexOf('/', end - 1) + 1, dot = url.lastIndexOf('.', end - 1);
        if (dot <= from) dot = end;
        if (dot - from < 20) return null;
        boolean digit = false, letter = false;
        for (int i = from; i < dot; i++) { char c = url.charAt(i); digit |= c >= '0' && c <= '9'; letter |= Character.isLetter(c); if (!Character.isLetterOrDigit(c)) return null; }
        return letter && (digit || mixed(url, from, dot)) ? url.substring(from, dot) : null;
    }
    private static boolean mixed(String s, int from, int to) { String x = s.substring(from + 1, to); return !x.equals(x.toLowerCase(Locale.ROOT)) && !x.equals(x.toUpperCase(Locale.ROOT)); }

    /** The first three who play in it, or null when fewer are named: one comedian can have two shows in a year. */
    private static String people(String s) {
        if (s == null) return null;
        String[] p = s.split(",", 4);
        if (p.length < 3) return null;
        StringBuilder b = new StringBuilder();
        for (int i = 0; i < 3; i++) { String x = Titles.same(p[i]); if (x.length() < 3) return null; b.append('/').append(x); }
        return b.toString();
    }

    /** 43 bits, never 0. */
    private static long sum(byte kind, String s) {
        long h = 0xcbf29ce484222325L ^ kind;
        for (int i = 0; i < s.length(); i++) h = (h ^ s.charAt(i)) * 0x100000001b3L;
        h ^= h >>> 29;
        return h >>> 21 | 1;
    }

    // ---------------------------------------------------------------- the copy that stands for all

    /** The first of a title: in the language this person wants most, and of those one with a picture. */
    static void front(List<Item> l, int[] tongues) {
        int best = 0;
        for (int i = 1; i < l.size(); i++) if (turn(l.get(i), tongues) < turn(l.get(best), tongues)) best = i;
        if (best > 0) l.add(0, l.remove(best));
    }
    private static int turn(Item t, int[] tongues) {
        int r = tongues.length + 2;
        if (t.lang == Titles.MANY) r = tongues.length; else if (t.lang == 0) r = tongues.length + 1;
        for (int i = 0; i < tongues.length; i++) if (tongues[i] > 0 && tongues[i] == t.lang) { r = i; break; }
        return r * 2 + (t.bare ? 1 : 0);
    }

    // ---------------------------------------------------------------- one row

    /** Keeps a row to one card for each work, also where the lists are not put together: by TMDB's number, the poster, or the name and year. */
    static final class Once {
        private final java.util.Set<String> had = new java.util.HashSet<>();
        /** False when it is there already. */
        boolean add(byte kind, int tmdb, String picture, String name, int year) {
            List<String> l = clues(kind, tmdb, picture, name, year);
            for (String s : l) if (had.contains(s)) return false;
            note(l, kind, name, year);
            return true;
        }
        void note(byte kind, int tmdb, String picture, String name, int year) { note(clues(kind, tmdb, picture, name, year), kind, name, year); }
        boolean add(HomeRows.Entry e) { return add(e.kind, e.card == null ? 0 : e.card.id, e.picture, e.name, e.card == null ? 0 : e.card.year); }
        boolean has(HomeRows.Entry e) { for (String s : clues(e.kind, e.card == null ? 0 : e.card.id, e.picture, e.name, e.card == null ? 0 : e.card.year)) if (had.contains(s)) return true; return false; }
        private void note(List<String> l, byte kind, String name, int year) {
            had.addAll(l);
            if (year > 0) { String p = kind + "n" + Titles.group(name); had.add(p + (year - 1)); had.add(p + (year + 1)); }
        }
        private static List<String> clues(byte kind, int tmdb, String picture, String name, int year) {
            List<String> l = new ArrayList<>();
            if (tmdb > 0) l.add(kind + "t" + tmdb);
            String f = file(picture);
            if (f != null) l.add(kind + "p" + f + "/" + digits(name));
            l.add(kind + "n" + Titles.group(name) + (year > 0 ? year : ""));
            return l;
        }
    }
}
