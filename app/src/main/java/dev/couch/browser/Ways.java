package dev.couch.browser;

import java.util.ArrayList;
import java.util.Collections;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/** Several addresses for one login. Everything stored and asked is written for the first one; each request then goes to the one in use. So nothing has to be fetched or sorted again when it changes. */
final class Ways {
    /** What came of looking for a working one: none, the one in use works, or another one is in use now. */
    static final int NONE = -1, SAME = 0, MOVED = 1;
    static final int MOST = 30;

    /** The owner of a request that goes exactly where it says, to see whether an address works. */
    static final class Probe { }

    /** How an address did the last time it was asked, with a few words about it. */
    static final class Mark { final int state, ms; final String words; Mark(int state, String words, int ms) { this.state = state; this.words = words; this.ms = ms; } }
    static final int ASKED = 0, WORKS = 1, FAILED = 2;
    private static final Map<String, Mark> marks = new java.util.concurrent.ConcurrentHashMap<>();
    static void mark(TvDb.Service s, String address, int state, String words) { marks.put(s.user + "\n" + base(address), new Mark(state, words, Integer.MAX_VALUE)); }
    static void works(TvDb.Service s, String address, long ms) { marks.put(s.user + "\n" + base(address), new Mark(WORKS, ms + " ms", (int) ms)); }
    /** How long it took to answer the last time; the longest of all when it did not. */
    static int ms(TvDb.Service s, String address) { Mark m = mark(s, address); return m == null ? Integer.MAX_VALUE : m.ms; }
    static Mark mark(TvDb.Service s, String address) { return marks.get(s.user + "\n" + base(address)); }

    private static final Map<Integer, String> chosen = new HashMap<>();
    private static List<TvDb.Service> known = Collections.emptyList();
    /** From an address that is not in use to the one that is. */
    private static volatile Map<String, String> to = Collections.emptyMap();
    private static volatile List<String> spare = Collections.emptyList();

    static List<String> all(TvDb.Service s) {
        List<String> l = new ArrayList<>();
        l.add(s.server);
        if (s.xtream()) for (String x : s.more.split("\n")) if (!x.isEmpty()) l.add(x);
        return l;
    }

    static boolean many(TvDb.Service s) { return s.xtream() && !s.more.isEmpty(); }

    /** The address in use. */
    static synchronized String now(TvDb.Service s) { String a = chosen.get(s.id); return a != null && s.id != 0 && all(s).contains(a) ? a : s.server; }

    /** The same address always in the same letters, so that it can be compared. */
    static String base(String a) { okhttp3.HttpUrl u = okhttp3.HttpUrl.parse(a); return u == null ? a : u.toString().replaceAll("/+$", ""); }

    /** Without what is the same everywhere. */
    static String name(String a) { return a.replaceFirst("(?i)^https?://(www\\.)?", ""); }

    static synchronized void forget() { chosen.clear(); marks.clear(); known = Collections.emptyList(); sort(); }
    static synchronized void drop(int id) { chosen.remove(id); }

    /** The services as they are stored. What was chosen since the start counts more than what is stored. */
    static synchronized void set(List<TvDb.Service> l, Map<Integer, String> stored) {
        known = l;
        for (Map.Entry<Integer, String> e : stored.entrySet()) if (!chosen.containsKey(e.getKey())) chosen.put(e.getKey(), e.getValue());
        sort();
    }

    static synchronized void use(int id, String address) { chosen.put(id, address); sort(); }

    private static void sort() {
        Map<String, String> m = new LinkedHashMap<>();
        List<String> l = new ArrayList<>();
        for (TvDb.Service s : known) {
            if (!many(s)) continue;
            String now = base(now(s));
            if (m.containsKey(now)) now = m.get(now);                 // two logins at one provider: never one step after another
            for (String a : all(s)) { String b = base(a); l.add(b); if (!b.equals(now) && !m.containsKey(b) && !m.containsValue(b)) m.put(b, now); }
        }
        to = m;
        spare = l;
    }

    private static boolean at(String url, String base) { return url.startsWith(base) && (url.length() == base.length() || "/?".indexOf(url.charAt(base.length())) >= 0); }

    /** Where a request really goes. */
    static String real(String url) {
        Map<String, String> m = to;
        if (m.isEmpty()) return url;
        okhttp3.HttpUrl u = okhttp3.HttpUrl.parse(url);
        if (u == null) return url;
        String s = u.toString();
        for (Map.Entry<String, String> e : m.entrySet()) if (at(s, e.getKey())) return e.getValue() + s.substring(e.getKey().length());
        return url;
    }

    /** There are others to try, so this one is not waited for as long. */
    static boolean spare(String url) { for (String b : spare) if (at(url, b)) return true; return false; }
}
