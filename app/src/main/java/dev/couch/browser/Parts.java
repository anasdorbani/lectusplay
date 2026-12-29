package dev.couch.browser;

import org.json.JSONObject;

import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Collections;
import java.util.Iterator;
import java.util.List;
import java.util.Locale;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** The intro, the recap and the credits of a film or an episode: where they are, in ms. Never guessed. */
final class Parts {
    static final int INTRO = 0, RECAP = 1, CREDITS = 2;
    static final String[] SAVED = {"intro:", "recap:", "credits:"};

    static final class Part {
        final int kind;
        final long from, to;
        Part(int kind, long from, long to) { this.kind = kind; this.from = from; this.to = to; }
        @Override public String toString() { return kind + ":" + from + "-" + to; }
    }

    static final class Chapter {
        final long from, to;                    // to is -1 when the file does not say
        final String name;
        Chapter(long from, long to, String name) { this.from = from; this.to = to; this.name = name; }
    }

    // ---- names

    private static final Pattern IS_INTRO = Pattern.compile("(the )?(intro|opening( (credits?|titles?|theme|song|sequence))?|(main |opening )?titles?( (sequence|credits))|main titles?|nc ?op|op|theme song|generique( de debut| debut)?|vorspann|abertura)"),
            IS_RECAP = Pattern.compile("(the )?(recap|previously( on( .*)?)?|last time( on( .*)?)?|the story so far|precedemment( dans .*)?|was bisher geschah|resumen|anteriormente)"),
            IS_CREDITS = Pattern.compile("(the )?(outro|credits?( roll)?|(end|ending|closing|final)( (credits?|titles?|theme|song|sequence))|ending|nc ?ed|ed|generique (de )?fin|abspann|creditos( finales)?)");

    /** What a chapter's name says it is, or -1. "Opening credits" is the intro, "Chapter 3" is nothing. */
    static int kind(String name) {
        if (name == null) return -1;
        String n = java.text.Normalizer.normalize(name, java.text.Normalizer.Form.NFD).replaceAll("\\p{M}", "").toLowerCase(Locale.ROOT).replaceAll("[^\\p{L}\\p{N}]+", " ").trim();
        n = n.replaceFirst("^(chapter |chapitre |kapitel )?\\d+ (?=\\D)", "").replaceFirst("(?<=\\D) ?\\d+[a-z]?$", "").trim();
        return IS_INTRO.matcher(n).matches() ? INTRO : IS_RECAP.matcher(n).matches() ? RECAP : IS_CREDITS.matcher(n).matches() ? CREDITS : -1;
    }

    // ---- the three places times come from

    static List<Part> chapters(List<Chapter> l, long length) {
        List<Part> out = new ArrayList<>();
        for (int i = 0; i < l.size(); i++) {
            Chapter c = l.get(i);
            int k = kind(c.name);
            if (k >= 0) add(out, k, c.from, i + 1 < l.size() ? l.get(i + 1).from : c.to > c.from ? c.to : length, length);
        }
        return out;
    }

    private static final Pattern FIELD = Pattern.compile("(?:skip|marker|chapter)?s?(intro|opening|recap|previously|outro|credits?|endcredits|ending)(start|from|begin|end|to|stop|finish)(?:time|at|s|sec|secs|seconds|ms|offset)?");

    /** Times a service sends with a film or an episode, under whatever name: intro_start, "outro": {"start": 1300}, skip_intro_end... */
    static List<Part> sent(JSONObject o, long length) {
        List<Part> out = new ArrayList<>();
        if (o == null) return out;
        long[][] at = {{-1, -1}, {-1, -1}, {-1, -1}};
        read(o, "", at, length, 0);
        for (int k = 0; k < 3; k++) {
            if (k == INTRO && at[k][0] < 0 && at[k][1] > 0) at[k][0] = 0;
            if (at[k][0] >= 0 && (at[k][1] > at[k][0] || k == CREDITS)) add(out, k, at[k][0], at[k][1] > at[k][0] ? at[k][1] : length, length);
        }
        return out;
    }

    static boolean tells(JSONObject o) {
        long[][] at = {{-1, -1}, {-1, -1}, {-1, -1}};
        read(o, "", at, 0, 0);
        for (long[] a : at) if (a[0] >= 0 || a[1] >= 0) return true;
        return false;
    }

    private static void read(JSONObject o, String above, long[][] at, long length, int deep) {
        for (Iterator<String> i = o.keys(); i.hasNext(); ) {
            String key = i.next(), k = above + key.toLowerCase(Locale.ROOT).replaceAll("[^a-z]", "");
            Object v = o.opt(key);
            if (v instanceof JSONObject) { if (deep < 2) read((JSONObject) v, FIELD.matcher(k + "start").matches() ? k : "", at, length, deep + 1); continue; }
            Matcher m = FIELD.matcher(k);
            if (!m.matches()) continue;
            long t = time(v, k.endsWith("ms"), length);
            if (t < 0) continue;
            String w = m.group(1), e = m.group(2);
            int kind = w.equals("intro") || w.equals("opening") ? INTRO : w.equals("recap") || w.equals("previously") ? RECAP : CREDITS;
            at[kind][e.equals("start") || e.equals("from") || e.equals("begin") ? 0 : 1] = t;
        }
    }

    /** "95", 95.5, "0:01:35" or ms, all to ms; -1 when it is not a time. */
    static long time(Object v, boolean ms, long length) {
        String s = String.valueOf(v).trim();
        if (s.matches("\\d{1,2}(:\\d{2}){1,2}([.,]\\d+)?")) {
            long t = 0;
            for (String p : s.split("[.,]")[0].split(":")) t = t * 60 + Long.parseLong(p);
            return t * 1000;
        }
        if (!s.matches("\\d{1,9}(\\.\\d+)?")) return -1;
        double d = Double.parseDouble(s);
        return Math.round(ms || length > 0 && d * 1000 > length + 60000 ? d : d * 1000);
    }

    /** What the viewer marked: "12-50" in seconds. Credits are kept as seconds before the end, since episodes differ in length. */
    static List<Part> marked(String intro, String recap, String credits, long length) {
        List<Part> out = new ArrayList<>();
        String[] all = {intro, recap};
        for (int k = 0; k < 2; k++) if (all[k] != null && all[k].matches("\\d{1,6}-\\d{1,6}")) { String[] p = all[k].split("-"); add(out, k, Long.parseLong(p[0]) * 1000, Long.parseLong(p[1]) * 1000, length); }
        if (credits != null && credits.matches("\\d{1,6}")) add(out, CREDITS, length - Long.parseLong(credits) * 1000, length, length);
        return out;
    }

    /** Only believable ones: a film's first chapter called "Opening" may be twenty minutes of story. */
    private static void add(List<Part> out, int kind, long from, long to, long length) {
        if (length <= 0) return;
        to = Math.min(to, length);
        if (from < 0 || to - from < 3000) return;
        if (kind != CREDITS && (to - from > 300000 || from > length / 2)) return;
        if (kind == CREDITS && (from < length / 2 || to - from > 1200000)) return;
        out.add(new Part(kind, from, to));
    }

    /** For each kind, the first source that knows it. */
    @SafeVarargs static List<Part> choose(List<Part>... sources) {
        List<Part> out = new ArrayList<>();
        for (int k = 0; k < 3; k++) for (List<Part> s : sources) {
            int n = out.size();
            for (Part p : s) if (p.kind == k) out.add(p);
            if (out.size() > n) break;
        }
        return out;
    }

    static Part at(List<Part> l, long ms) { for (Part p : l) if (ms >= p.from && ms < p.to - 1500) return p; return null; }

    /** With no better knowledge the end is the last half minute, or 2 % of something short. */
    static long tail(long length) { return Math.max(8000, Math.min(30000, length / 50)); }

    // ---------------------------------------------------------------- chapters inside the file

    /** Looks on while the player reads the start of a file, and picks out its chapters. It never asks the service for anything itself. */
    static final class Reader {
        interface Found { void on(List<Chapter> l); }
        private static final int MOST = 256 << 10;
        private final Found found;
        private byte[] hold = new byte[16];
        private int have, want;                    // want: the size of the piece being kept, or 0 while reading its header
        private long next;                         // where the next piece starts
        private int file;                          // 1 Matroska, 2 MP4
        private boolean done;

        Reader(Found found) { this.found = found; }

        synchronized void feed(long at, byte[] b, int off, int n) {
            while (!done) {
                long from = next + have;
                if (at > from || at + n <= from) return;                  // not there yet, or jumped ahead
                int skip = (int) (from - at), k = Math.min(n - skip, hold.length - have);
                System.arraycopy(b, off + skip, hold, have, k);
                have += k;
                while (!done && have == hold.length) piece();
            }
        }

        private void piece() {
            if (want > 0) {
                List<Chapter> l = new ArrayList<>();
                try { if (file == 1) atoms(hold, 0, want, l); else list(hold, l); } catch (RuntimeException broken) { l.clear(); }
                Collections.sort(l, (x, y) -> Long.compare(x.from, y.from));
                done = true;
                hold = null;
                if (!l.isEmpty()) found.on(l);
                return;
            }
            if (file == 0) file = u(hold, 0, 4) == 0x1A45DFA3L ? 1 : u(hold, 4, 4) == 0x66747970L ? 2 : 0;      // "ftyp"
            long id, size, head;
            boolean in, take;
            if (file == 1) {
                int a = width(hold[0]), c = a > 4 ? 9 : width(hold[a]);
                if (a > 4 || c > 8) { done = true; return; }
                id = u(hold, 0, a);
                size = u(hold, a, c) & (1L << 7 * c) - 1;
                head = a + c;
                in = id == 0x18538067L; take = id == 0x1043A770L;
                if (id == 0x1F43B675L || !in && size == (1L << 7 * c) - 1) { done = true; return; }                // the film itself starts
            } else if (file == 2) {
                size = u(hold, 0, 4); id = u(hold, 4, 4); head = 8;
                if (size == 1) { size = u(hold, 8, 8); head = 16; }
                in = id == 0x6D6F6F76L || id == 0x75647461L; take = id == 0x6368706CL;                             // moov, udta, chpl
                size -= head;
                if (size < 0) { done = true; return; }
            } else { done = true; return; }
            boolean keep = take && size <= MOST && size > 0;
            long step = in || keep ? head : head + size;
            byte[] had = hold;
            if (keep) hold = new byte[want = (int) size];
            have = (int) Math.max(0, Math.min(had.length - step, hold.length));        // part of the next piece came along
            if (have > 0) System.arraycopy(had, (int) step, hold, 0, have);
            next += step;
        }

        private static int width(byte b) { return Integer.numberOfLeadingZeros(b & 0xff) - 23; }
        private static long u(byte[] b, int at, int n) { long v = 0; for (int i = 0; i < n; i++) v = v << 8 | b[at + i] & 0xff; return v; }

        /** Chapters, editions and atoms are nested; only the first edition counts. */
        private static void atoms(byte[] b, int at, int end, List<Chapter> out) {
            boolean edition = false;
            while (at < end) {
                int a = width(b[at]), c = width(b[at + a]);
                long id = u(b, at, a);
                int from = at + a + c, to = (int) Math.min(end, from + (u(b, at + a, c) & (1L << 7 * c) - 1));
                if (id == 0x45B9 && !edition) { edition = true; atoms(b, from, to, out); }
                else if (id == 0xB6) atom(b, from, to, out);
                at = to;
            }
        }

        private static void atom(byte[] b, int at, int end, List<Chapter> out) {
            long start = 0, stop = -1;
            String name = "";
            while (at < end) {
                int a = width(b[at]), c = width(b[at + a]);
                long id = u(b, at, a);
                int from = at + a + c, to = (int) Math.min(end, from + (u(b, at + a, c) & (1L << 7 * c) - 1));
                if (id == 0x91) start = u(b, from, to - from) / 1000000;
                else if (id == 0x92) stop = u(b, from, to - from) / 1000000;
                else if (id == 0x80 && name.isEmpty()) for (int p = from; p < to; ) {
                    int x = width(b[p]), y = width(b[p + x]), s = p + x + y, e = (int) Math.min(to, s + (u(b, p + x, y) & (1L << 7 * y) - 1));
                    if (u(b, p, x) == 0x85) name = new String(b, s, e - s, StandardCharsets.UTF_8);
                    p = e;
                }
                at = to;
            }
            out.add(new Chapter(start, stop, name));
        }

        private static void list(byte[] b, List<Chapter> out) {
            int at = b[0] == 0 ? 4 : 8, n = b[at++] & 0xff;
            for (int i = 0; i < n && at + 9 <= b.length; i++) {
                int len = b[at + 8] & 0xff;
                out.add(new Chapter(u(b, at, 8) / 10000, -1, new String(b, at + 9, Math.min(len, b.length - at - 9), StandardCharsets.UTF_8)));
                at += 9 + len;
            }
        }
    }
}
