package dev.couch.browser;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.HashSet;
import java.util.List;
import java.util.Set;

/** Which channel of a guide a channel may be, by their names (docs/home.md, "Choosing a guide"). */
final class Guess {
    /** A channel of a guide: its id in small letters, and what it is called there. */
    static final class Name {
        final String id;
        final List<String> names;
        Name(String id, List<String> names) { this.id = id; this.names = names; }
    }
    /** Words about the picture, which say nothing of the channel. */
    private static final Set<String> PICTURE = new HashSet<>(Arrays.asList("hd fhd uhd qhd sd hq lq 4k 8k hevc h264 h265 50fps".split(" ")));

    /** Its letters and digits, all pairs of neighbours in order, and its numbers alone. */
    private final String all, numbers;
    private final int[] pairs;

    private Guess(String name) {
        StringBuilder kept = new StringBuilder(), whole = new StringBuilder();
        for (String w : words(Titles.plain(name).replace("+", " plus "))) { whole.append(w); if (!PICTURE.contains(w)) kept.append(w); }
        all = (kept.length() == 0 ? whole : kept).toString();
        numbers = all.replaceAll("\\D+", " ").trim();
        int[] l = all.codePoints().toArray();
        pairs = new int[Math.max(0, l.length - 1)];
        for (int i = 0; i < pairs.length; i++) pairs[i] = l[i] * 0x110001 + l[i + 1];
        Arrays.sort(pairs);
    }
    private static List<String> words(String s) {
        List<String> l = new ArrayList<>();
        for (int i = 0, from = 0; i <= s.length(); i++) if (i == s.length() || !Character.isLetterOrDigit(s.charAt(i))) { if (i > from) l.add(s.substring(from, i)); from = i + 1; }
        return l;
    }

    /** 0 to 100. */
    private int like(Guess o) {
        if (all.isEmpty() || o.all.isEmpty()) return 0;
        if (all.equals(o.all)) return 100;
        int n = 0;
        for (int i = 0, k = 0; i < pairs.length && k < o.pairs.length; ) if (pairs[i] == o.pairs[k]) { n++; i++; k++; } else if (pairs[i] < o.pairs[k]) i++; else k++;
        int s = 198 * n / Math.max(1, pairs.length + o.pairs.length);
        return numbers.equals(o.numbers) ? s : Math.max(0, s - 30);
    }

    /** The likeliest first, as places in `guide`; what is under 30 is left out. `name` is what the service says. */
    static List<Integer> guides(String name, List<Name> guide) {
        Guess me = new Guess(name);
        List<int[]> l = new ArrayList<>();
        for (int i = 0; i < guide.size(); i++) {
            Name g = guide.get(i);
            int dot = g.id.lastIndexOf('.'), best = me.like(new Guess(dot > 0 && g.id.codePointCount(dot + 1, g.id.length()) <= 3 ? g.id.substring(0, dot) : g.id));      // "regatta.uk": the country is not its name
            for (String n : g.names) best = Math.max(best, me.like(new Guess(n)));
            if (best >= 30) l.add(new int[]{i, best});
        }
        Collections.sort(l, (a, b) -> b[1] - a[1]);
        List<Integer> out = new ArrayList<>();
        for (int[] x : l) out.add(x[0]);
        return out;
    }
}
