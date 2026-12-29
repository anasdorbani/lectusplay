package dev.couch.browser;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.HashMap;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;

/** Splits a group such as Sports into smaller ones: by the brand in the channel names, then by the service's own categories. */
final class Groups {
    static final class Sub {
        final String name;
        final List<Item> items = new ArrayList<>();
        Sub(String name) { this.name = name; }
    }

    static final String OTHER = "Other";
    private static final int BRAND = 3, LEAST = 12, MOST = 40;

    /** Words that say what a channel is, not whose it is. */
    private static final Set<String> PLAIN = new HashSet<>(Arrays.asList(("sport channel tv live news movie cinema cine film kid music radio event ppv match game football soccer tennis golf racing boxing cricket basketball "
            + "the al el la le les los das der die canal canale kanal chaine kanali world national international local general entertainment documentary docu family action comedy drama series show classic premium plus extra max "
            + "new best top free test open info league cup club team hit night day one two three four five six seven eight nine ten "
            + "قناة قنوات رياضة الرياضة الرياضية رياضية اخبار الاخبار الاخبارية افلام اطفال موسيقى مسلسلات دراما القناة العربية").split(" ")));
    private static final Set<String> COUNT = new HashSet<>(Arrays.asList("one two three four five six seven eight nine ten".split(" ")));
    private static final Set<String> TAGS = new HashSet<>(Arrays.asList("hd fhd uhd qhd sd hq lq 4k 8k hevc h264 h265 x264 x265 hdr hdr10 1080p 1080i 720p 576p 480p 50fps 60fps raw vip backup multi".split(" ")));
    /** The same word written another way: what is compared, and what is shown. */
    private static final Map<String, String[]> SAME = new HashMap<>();
    private static void same(String key, String shown, String... ways) { for (String w : ways) SAME.put(w, new String[]{key, shown}); }
    static {
        same("sport", null, "sports"); same("movie", null, "movies"); same("channel", null, "channels"); same("kid", null, "kids"); same("event", null, "events"); same("film", null, "films");
        same("sport", "Sports", "سبورت", "سبورتس");
        same("bein", "beIN", "bein", "be in", "بي ان", "بين"); same("canal+", "Canal+", "canal+", "canal plus", "canal +");
        same("espn", "ESPN", "espn"); same("dazn", "DAZN", "dazn"); same("supersport", "SuperSport", "supersport"); same("eurosport", "Eurosport", "eurosport", "يوروسبورت");
        same("sky", "Sky", "sky"); same("fox", "Fox", "fox"); same("mbc", "MBC", "mbc", "ام بي سي"); same("jazeera", "Al Jazeera", "الجزيرة"); same("jazeera", "Al Jazeera", "al jazeera");
    }

    /** The first words of a name, for comparing and for showing. A number ends them. */
    private static final class Words {
        final List<String> key = new ArrayList<>(4), shown = new ArrayList<>(4);
        /** How many of them say whose channel it is: 0 when they don't. */
        int own;
    }

    private static Words read(String name) {
        List<String> raw = new ArrayList<>(6), low = new ArrayList<>(6);
        int n = name == null ? 0 : name.length();
        for (int i = 0; i < n && raw.size() < 7; ) {
            int e = i;
            while (e < n && (part(name.charAt(e)) || name.charAt(e) == '+' || e > i && e + 1 < n && "&'\u2019".indexOf(name.charAt(e)) >= 0 && part(name.charAt(e + 1)))) e++;
            if (e == i) { i++; continue; }
            raw.add(name.substring(i, e));
            low.add(Titles.plain(name.substring(i, e)));
            i = e;
        }
        Words w = new Words();
        for (int i = 0; i < raw.size() && w.key.size() < 4; i++) {
            String s = raw.get(i), k = low.get(i);
            String[] other = null;
            for (int len = Math.min(3, raw.size() - i); len > 1 && other == null; len--) if ((other = SAME.get(String.join(" ", low.subList(i, i + len)))) != null) i += len - 1;
            if (other == null) {
                if (TAGS.contains(k) || k.equals("+")) continue;
                int e = k.length(), x = s.length();
                while (e > 0 && Character.isDigit(k.charAt(e - 1))) e--;
                if (e == 0) { if (w.key.isEmpty()) continue; else break; }              // "24/7 ..." or "... 3"
                boolean number = e >= 3 && e < k.length();                               // "ESPN2", but not "TF1"
                if (number) { while (Character.isDigit(s.charAt(x - 1))) x--; k = k.substring(0, e); s = s.substring(0, x); }
                if (w.key.isEmpty() && k.length() == 2 && i + 1 < raw.size() && s.equals(s.toUpperCase(Locale.ROOT)) && Titles.CODES.containsKey(s) && !k.equals("al") && !k.equals("el")) continue;     // "AR beIN 1"
                if (TAGS.contains(k)) continue;
                other = SAME.get(k);
                if (other == null && k.length() > 1 && k.endsWith("+")) k = k.substring(0, k.length() - 1);
                w.key.add(other == null ? k : other[0]);
                w.shown.add(other == null || other[1] == null ? s : other[1]);
                if (number) break;
            } else { w.key.add(other[0]); w.shown.add(other[1]); }
        }
        while (w.key.size() > 1 && (w.key.get(0).equals("قناة") || w.key.get(0).equals("قنوات"))) { w.key.remove(0); w.shown.remove(0); }
        if (!w.key.isEmpty() && !plain(w.key.get(0))) w.own = 1;
        else if (w.key.size() > 1 && (!plain(w.key.get(1)) || w.key.get(0).equals("sport") && w.key.get(1).equals("tv"))) w.own = 2;
        return w;
    }

    private static boolean part(char c) { return Character.isLetterOrDigit(c) || Character.getType(c) == Character.NON_SPACING_MARK; }
    private static boolean plain(String k) { return k.length() < 2 || PLAIN.contains(k) || k.length() > 3 && Titles.CODES.containsKey(k.toUpperCase(Locale.ROOT)) && !SAME.containsKey(k); }
    private static String brand(Words w) { return w.own == 0 ? null : w.own == 1 ? w.key.get(0) : w.key.get(0) + " " + w.key.get(1); }

    /** The words most of these channels start with, in their usual spelling. */
    private static String label(List<Words> l) {
        StringBuilder b = new StringBuilder();
        List<Words> in = l;
        for (int i = 0; i < 3; i++) {
            Map<String, Integer> n = new HashMap<>();
            String best = null;
            for (Words w : in) if (w.key.size() > i) { String k = w.key.get(i); int c = n.containsKey(k) ? n.get(k) + 1 : 1; n.put(k, c); if (best == null || c > n.get(best)) best = k; }
            if (best == null || i >= l.get(0).own && (n.get(best) * 10 < l.size() * 7 || best.length() < 2 || COUNT.contains(best))) break;
            Map<String, Integer> ways = new HashMap<>();
            String way = null;
            List<Words> next = new ArrayList<>();
            for (Words w : in) if (w.key.size() > i && w.key.get(i).equals(best)) {
                next.add(w);
                String s = w.shown.get(i);
                if (s.length() > 1 && s.equals(s.toLowerCase(Locale.ROOT)) && !s.equals(s.toUpperCase(Locale.ROOT)) || s.length() > 4 && s.equals(s.toUpperCase(Locale.ROOT))) s = s.substring(0, 1).toUpperCase(Locale.ROOT) + s.substring(1).toLowerCase(Locale.ROOT);
                int c = ways.containsKey(s) ? ways.get(s) + 1 : 1;
                ways.put(s, c);
                // "Sky" rather than "SKY" when both are there.
                boolean loud = s.equals(s.toUpperCase(Locale.ROOT)), was = way != null && way.equals(way.toUpperCase(Locale.ROOT));
                if (way == null || was && !loud || was == loud && c > ways.get(way)) way = s;
            }
            b.append(i == 0 ? "" : " ").append(way);
            in = next;
        }
        return b.toString();
    }

    /** The smaller groups, largest first and "Other" last. Empty when they would not help. */
    static List<Sub> split(List<Item> l, List<TvDb.Cat> cats) { return split(l, cats, new HashMap<>()); }

    private static List<Sub> split(List<Item> l, List<TvDb.Cat> cats, Map<Item, Words> read) {
        if (l.size() < LEAST) return Collections.emptyList();
        Map<String, List<Words>> brands = new LinkedHashMap<>();
        for (Item t : l) {
            Words w = read.get(t);
            if (w == null) read.put(t, w = read(t.name));
            String b = brand(w);
            if (b == null) continue;
            List<Words> x = brands.get(b);
            if (x == null) brands.put(b, x = new ArrayList<>());
            x.add(w);
        }
        Map<String, String> names = new HashMap<>();
        for (Map.Entry<String, List<Words>> e : brands.entrySet()) if (e.getValue().size() >= BRAND) names.put(e.getKey(), label(e.getValue()));
        String[] cat = new String[cats.size()];
        for (int i = 0; i < cat.length; i++) if (cats.get(i).kind == Item.LIVE) {
            Words w = read(cats.get(i).name);
            String b = brand(w);
            boolean says = false;                                                       // "Sports" inside Sports says nothing new
            for (String k : w.key) says |= !plain(k);
            cat[i] = names.containsKey(b) ? names.get(b) : says ? cats.get(i).name : cats.get(i).lang > 0 ? Titles.LANGS[cats.get(i).lang] : null;
        }
        Map<String, Sub> made = new LinkedHashMap<>();
        for (Item t : l) {
            String b = brand(read.get(t)), name = names.get(b);
            if (name == null) name = t.cat >= 0 && t.cat < cat.length ? cat[t.cat] : null;
            if (name == null) name = OTHER;
            String k = Titles.plain(name);
            Sub s = made.get(k);
            if (s == null) made.put(k, s = new Sub(name));
            s.items.add(t);
        }
        List<Sub> out = new ArrayList<>(made.values());
        Collections.sort(out, (a, b) -> b.items.size() - a.items.size());
        Set<Item> kept = new HashSet<>();
        for (int i = 0; i < out.size(); ) {
            Sub s = out.get(i);
            if (s.name.equals(OTHER) || s.items.size() < BRAND || i >= MOST) out.remove(i); else { kept.addAll(s.items); i++; }
        }
        Sub rest = new Sub(OTHER);
        for (Item t : l) if (!kept.contains(t)) rest.items.add(t);
        if (!rest.items.isEmpty()) out.add(rest);
        return out.size() < 2 ? Collections.emptyList() : out;
    }

    /** All of them for these groups, in one go. Takes a moment with many channels, so not on the screen's thread. */
    static Map<String, List<Sub>> all(Catalog c, String[] groups) {
        Map<String, List<Sub>> m = new HashMap<>();
        Map<Item, Words> read = new HashMap<>();
        for (String g : groups) {
            int bit = Arrays.asList(Titles.GENRES).indexOf(g);
            List<Item> l = new ArrayList<>();
            for (Item t : c.channels) if (!t.adult && (t.genres >> bit & 1) == 1) l.add(t);
            m.put(g, split(l, c.cats, read));
        }
        return m;
    }
}
