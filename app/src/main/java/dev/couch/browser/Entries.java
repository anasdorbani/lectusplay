package dev.couch.browser;

import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import org.json.JSONArray;

/** A channel in sixteen letters, as docs/home.md has it: enough to find it again by its number, or by its name and guide when the service gave it another number. */
final class Entries {
    static final String LETTERS = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_", DOTS = ".......", NONE = ".................";

    /** A channel of a service, as its list has it. */
    static final class Channel {
        final String sid, id, name, guide, group;
        final int quality;
        /** The admin does not let this person see it. It takes part, so that a rule never goes to another one in its place. */
        final boolean limited;
        Channel(String sid, String id, String name, int quality, String guide, String group, boolean limited) {
            this.sid = sid; this.id = id; this.name = name; this.quality = quality; this.limited = limited;
            this.guide = guide == null ? "" : guide; this.group = group == null ? "" : group;
        }
    }

    /** A channel in a record: its service and its entry. */
    static final class Ref {
        final String sid, e;
        Ref(String sid, String e) { this.sid = sid; this.e = e; }
        @Override public boolean equals(Object o) { return o instanceof Ref && ((Ref) o).e.equals(e) && ((Ref) o).sid.equals(sid); }
        @Override public int hashCode() { return sid.hashCode() * 31 + e.hashCode(); }
    }

    private Entries() { }

    static byte[] utf(String s) { return s.getBytes(StandardCharsets.UTF_8); }

    /** FNV-1a with 64 bits, stirred once more at the end so that all of its bits are good. */
    private static long hash(String s) {
        long h = 0xcbf29ce484222325L;
        for (byte b : utf(s)) h = (h ^ b & 255) * 0x100000001b3L;
        h = (h ^ h >>> 33) * 0xff51afd7ed558ccdL;
        h = (h ^ h >>> 33) * 0xc4ceb9fe1a85ec53L;
        return h ^ h >>> 33;
    }
    private static void letters(StringBuilder b, String of, int n) { long h = hash(of); while (n-- > 0) b.append(LETTERS.charAt((int) (h >>> 6 * n) & 63)); }

    /** Without spaces and signs below them, and with small letters from A to Z. */
    static String tidy(String s) {
        StringBuilder b = new StringBuilder(s.length());
        for (int i = 0; i < s.length(); i++) { char c = s.charAt(i); if (c > ' ') b.append(c >= 'A' && c <= 'Z' ? (char) (c + 32) : c); }
        return b.toString();
    }

    static String of(Channel c) {
        String called = tidy(c.name) + "\n" + c.quality;
        StringBuilder b = new StringBuilder(16);
        letters(b, c.id, 5); letters(b, called, 2); letters(b, c.guide, 2); letters(b, called + "\n" + c.guide, 7);
        return b.toString();
    }
    static String number(String e) { return e.substring(0, 5); }
    static String name(String e) { return e.substring(9); }

    static boolean good(String e) {
        if (e.length() != 16) return false;
        for (int i = 0; i < (e.endsWith(DOTS) ? 9 : 16); i++) if (LETTERS.indexOf(e.charAt(i)) < 0) return false;
        return true;
    }

    /** So many letters each. Letters that are none of ours count as many bytes as they have, as in every other language. */
    private static List<String> cut(String s, int n) {
        String b = new String(utf(s), StandardCharsets.ISO_8859_1);
        List<String> l = new ArrayList<>(b.length() / n);
        for (int i = 0; i + n <= b.length(); i += n) l.add(b.substring(i, i + n));
        return l;
    }
    /** One behind the other; what is none is left out. */
    static List<String> split(String s) { List<String> l = cut(s, 16); l.removeIf(e -> !good(e)); return l; }

    /** Seventeen letters each: which service of `of`, and the channel. Null for seventeen dots and what is no channel. */
    static List<Ref> refs(JSONArray of, String s) {
        List<Ref> l = new ArrayList<>();
        for (String x : cut(s, 17)) {
            Object sid = of == null ? null : of.opt(LETTERS.indexOf(x.charAt(0)));
            l.add(sid instanceof String && good(x.substring(1)) ? new Ref((String) sid, x.substring(1)) : null);
        }
        return l;
    }
    /** The other way round; `of` gets what is new to it. Null when they are from more than 64 services. */
    static String write(List<String> of, List<Ref> l) {
        StringBuilder b = new StringBuilder(l.size() * 17);
        for (Ref r : l) {
            if (r == null) { b.append(NONE); continue; }
            int i = of.indexOf(r.sid);
            if (i < 0) { i = of.size(); of.add(r.sid); }
            if (i > 63) return null;
            b.append(LETTERS.charAt(i)).append(r.e);
        }
        return b.toString();
    }

    /** The channels by their numbers and by their names, for the services that are asked for. */
    static final class Index {
        static final int NO = -1;
        /** The entry of each channel; null for those of other services. */
        final String[] all;
        private final Map<String, int[]> ways = new HashMap<>();

        /** `sids` null: all of them. */
        Index(List<Channel> channels, Set<String> sids) {
            all = new String[channels.size()];
            for (int i = 0; i < all.length; i++) {
                Channel c = channels.get(i);
                if (sids != null && !sids.contains(c.sid)) continue;
                String e = all[i] = of(c);
                add(c.sid + "/" + number(e), i);
                add(c.sid + "|" + name(e), i);
            }
        }
        private void add(String k, int i) {
            int[] had = ways.get(k), l = had == null ? new int[1] : Arrays.copyOf(had, had.length + 1);
            l[l.length - 1] = i;
            ways.put(k, l);
        }
        private int[] at(String k) { int[] l = ways.get(k); return l == null ? new int[0] : l; }

        /** The place that a value of `find` speaks of, also when another entry had it already. */
        static int place(int f) { return f < NO ? -2 - f : f; }

        /**
         * The place of each channel, NO, or -2 less its place when another entry had it already.
         * First all with the same number, name and guide, then the others by name and guide, then by number and one of the two.
         */
        int[] find(List<Ref> l) {
            int[] out = new int[l.size()], first = new int[out.length];
            Map<Ref, Integer> once = new HashMap<>();
            for (int i = 0; i < out.length; i++) { out[i] = NO; Integer had = once.get(l.get(i)); if (had == null) once.put(l.get(i), had = i); first[i] = had; }
            Set<Integer> given = new HashSet<>();
            for (int step = 1; step <= 3; step++) for (int i = 0; i < out.length; i++) {
                if (first[i] != i || out[i] != NO) continue;
                Ref r = l.get(i);
                int c = NO;
                for (int x : at(step == 2 ? r.sid + "|" + name(r.e) : r.sid + "/" + number(r.e))) {
                    String e = all[x];
                    if (step == 1 ? name(e).equals(name(r.e)) : step == 2 ? !given.contains(x) : e.regionMatches(5, r.e, 5, 2) || e.regionMatches(7, r.e, 7, 2)) { c = x; break; }
                }
                if (c != NO) out[i] = given.add(c) ? c : -2 - c;
            }
            for (int i = 0; i < out.length; i++) out[i] = out[first[i]];
            return out;
        }
    }
}
