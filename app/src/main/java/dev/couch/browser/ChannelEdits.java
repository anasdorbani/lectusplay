package dev.couch.browser;

import dev.couch.browser.ChannelRules.Group;
import dev.couch.browser.ChannelRules.Own;
import dev.couch.browser.ChannelRules.Run;
import dev.couch.browser.ChannelRules.Said;
import dev.couch.browser.Entries.Channel;
import dev.couch.browser.Entries.Index;
import dev.couch.browser.Entries.Ref;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collection;
import java.util.Collections;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;
import java.util.TreeSet;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/** Changes the rules of ChannelRules: each gives the records that are others now, a null for one that goes. Channels are places in the list that was given. */
final class ChannelEdits {
    /** More than a record can hold: about 3,400 channels in one group, or moved by hand. */
    static final class TooMany extends Exception { }
    private static final int LONG = 60000;

    private final ChannelRules r;
    private final List<Channel> channels;
    private final List<Group> groups;
    private final Index ix;

    ChannelEdits(ChannelRules r, List<Channel> channels, List<Group> groups) { this.r = r; this.channels = channels; this.groups = groups; ix = new Index(channels, null); }

    private static JSONObject map(Object... l) {
        JSONObject o = new JSONObject();
        try { for (int i = 0; i < l.length; i += 2) if (l[i + 1] != null) o.put((String) l[i], l[i + 1]); } catch (JSONException e) { throw new IllegalArgumentException(e); }
        return o;
    }
    private static JSONObject some(JSONObject o) { return o.length() == 0 ? null : o; }
    private static Map<String, JSONObject> one(String k, JSONObject v) { Map<String, JSONObject> m = new LinkedHashMap<>(); m.put(k, v); return m; }
    private static String clip(String s) { String t = s.trim(); return t.length() <= 200 ? t : t.substring(0, Character.isHighSurrogate(t.charAt(199)) ? 199 : 200); }
    private Ref ref(int i) { return new Ref(channels.get(i).sid, ix.all[i]); }

    // ---- for everybody

    /** The entries of all records about one channel, the one that counts first. */
    private List<String> of(int which) {
        String sid = channels.get(which).sid;
        Map<String, Said> m = r.said.get(sid);
        List<String> l = new ArrayList<>(), late = new ArrayList<>();
        if (m == null) return l;
        List<String> e = new ArrayList<>(m.keySet());
        int[] found = ix.find(ChannelRules.refs(sid, e));
        for (int i = 0; i < found.length; i++) if (found[i] == which) l.add(e.get(i)); else if (found[i] == -2 - which) late.add(e.get(i));
        l.addAll(late);
        return l;
    }
    /** What the household says of this channel now. */
    Said said(int which) { List<String> l = of(which); return l.isEmpty() ? new Said() : r.said.get(channels.get(which).sid).get(l.get(0)); }

    /** Another name, guide or time. What is null is as the service says. */
    Map<String, JSONObject> say(int which, Said s) {
        Channel c = channels.get(which);
        List<String> had = of(which);
        Map<String, JSONObject> l = new LinkedHashMap<>();
        for (int i = 1; i < had.size(); i++) l.put("chan|" + c.sid + "|" + had.get(i), null);
        JSONObject v = some(map("name", s.name == null || s.name.trim().isEmpty() ? null : clip(s.name), "guide", s.guide, "shift", s.shift, "gain", s.gain == 0 ? null : (Integer) s.gain, "past", s.past == 0 ? null : (Integer) s.past));
        if (v != null || !had.isEmpty()) l.put("chan|" + c.sid + "|" + (had.isEmpty() ? ix.all[which] : had.get(0)), v);
        return l;
    }
    /** The guide of a whole service, moved by minutes. */
    static Map<String, JSONObject> sayShift(String sid, int minutes) { return one("chan|" + sid, minutes == 0 ? null : map("shift", minutes)); }

    // ---- for one person

    /** Hides these channels, or brings them back. */
    Map<String, JSONObject> hide(Collection<Integer> which, boolean yes) {
        List<Integer> gone = r.hiddenGroups(groups);
        Set<String> whole = ChannelRules.keys(groups, gone), twins = new HashSet<>();
        boolean[] was = r.out(channels, groups, gone, ix);
        Set<Integer> l = new TreeSet<>(which);
        for (int i : l) was[i] = yes;
        // A name that another channel has, too, which is still shown: then only the number counts, or that one would go when this one is gone.
        if (yes) for (int i = 0; i < was.length; i++) if (!was[i]) twins.add(channels.get(i).sid + "|" + Entries.name(ix.all[i]));
        List<Object[]> add = new ArrayList<>();
        for (int i : l) {
            Channel c = channels.get(i);
            String e = ix.all[i];
            if (whole.contains(c.sid + "|" + c.group) != yes) add.add(new Object[]{c.sid, yes ? 0 : 1, twins.contains(c.sid + "|" + Entries.name(e)) ? e.substring(0, 9) + Entries.DOTS : e});
        }
        return parts((i, n) -> l.contains(i), add);
    }
    private interface Drop { boolean is(int channel, int list); }
    /** The records of single channels without those that `drop` names, by channel and by list (0 hidden, 1 shown), and with these. */
    private Map<String, JSONObject> parts(Drop drop, List<Object[]> add) {
        Map<String, List<TreeSet<String>>> parts = new TreeMap<>();
        Set<String> touched = new TreeSet<>();
        for (Map.Entry<String, List<List<String>>> m : r.hidden.entrySet()) for (int n = 0; n < 2; n++) {
            List<String> l = m.getValue().get(n);
            int[] found = ix.find(ChannelRules.refs(m.getKey(), l));
            for (int i = 0; i < found.length; i++) {
                String at = m.getKey() + "|" + l.get(i).charAt(0);
                if (found[i] != Index.NO && drop.is(Index.place(found[i]), n)) touched.add(at); else part(parts, at).get(n).add(l.get(i));
            }
        }
        for (Object[] a : add) { String at = a[0] + "|" + ((String) a[2]).charAt(0); touched.add(at); part(parts, at).get((int) a[1]).add((String) a[2]); }
        Map<String, JSONObject> out = new LinkedHashMap<>();
        for (String at : touched) {
            List<TreeSet<String>> two = part(parts, at);
            out.put("hide|" + r.who + "|" + at, some(map("hide", two.get(0).isEmpty() ? null : String.join("", two.get(0)), "show", two.get(1).isEmpty() ? null : String.join("", two.get(1)))));
        }
        return out;
    }
    private static List<TreeSet<String>> part(Map<String, List<TreeSet<String>>> m, String at) { List<TreeSet<String>> l = m.get(at); if (l == null) m.put(at, l = Arrays.asList(new TreeSet<>(), new TreeSet<>())); return l; }

    /** Hides whole categories with all that will ever be in them, or brings them back. A channel in them that was hidden by itself stays so. */
    Map<String, JSONObject> hideGroups(Collection<Integer> which, boolean yes) {
        Map<String, List<Group>> by = new TreeMap<>();
        for (int g : which) { List<Group> l = by.get(groups.get(g).sid); if (l == null) by.put(groups.get(g).sid, l = new ArrayList<>()); l.add(groups.get(g)); }
        Map<String, JSONObject> out = new LinkedHashMap<>();
        for (Map.Entry<String, List<Group>> m : by.entrySet()) {
            List<String[]> now = new ArrayList<>();
            if (r.groups.get(m.getKey()) != null) now.addAll(r.groups.get(m.getKey()));
            for (Group g : m.getValue()) now.removeIf(x -> x[0].equals(g.id) || Entries.tidy(x[1]).equals(Entries.tidy(g.name)));
            if (yes) for (Group g : m.getValue()) now.add(new String[]{g.id, g.name});
            Collections.sort(now, (a, b) -> a[0].equals(b[0]) ? Records.bytes(a[1], b[1]) : Records.bytes(a[0], b[0]));
            JSONArray l = new JSONArray();
            for (String[] x : now) l.put(new JSONArray(Arrays.asList(x)));
            out.put("hide|" + r.who + "|" + m.getKey() + "|groups", now.isEmpty() ? null : map("groups", l));
        }
        // What was still shown of them no longer is.
        Set<String> of = ChannelRules.keys(groups, which);
        out.putAll(parts((i, n) -> n == 1 && of.contains(channels.get(i).sid + "|" + channels.get(i).group), Collections.emptyList()));
        return out;
    }

    /** Makes or changes a group: its name, and its channels in their order. What is in it but not shown now stays in it. `id` is 16 hex, made once. */
    Map<String, JSONObject> putGroup(String id, String name, List<Integer> members) throws TooMany {
        Own old = null;
        long next = 0;
        for (Own g : r.own) { if (g.id.equals(id)) old = g; next = Math.max(next, g.at + 1); }
        Set<Integer> had = new java.util.LinkedHashSet<>(members);
        List<Ref> l = new ArrayList<>();
        for (int i : had) l.add(ref(i));
        if (old != null) {
            boolean[] out = r.out(channels, groups, r.hiddenGroups(groups), ix);
            int[] found = ix.find(old.items);
            Ref last = null;                                        // behind the one it stood behind
            for (int k = 0; k < found.length; k++) {
                int f = found[k];
                boolean unseen = f >= 0 && (out[f] || channels.get(f).limited);
                if (f == Index.NO || unseen && !had.contains(f)) { l.add(last == null ? 0 : l.indexOf(last) + 1, old.items.get(k)); last = old.items.get(k); }
                else if (f >= 0 && !unseen && had.contains(f)) last = ref(f);      // the same channel, maybe with another entry by now
            }
        }
        Own g = new Own();
        g.id = id; g.name = name; g.at = old == null ? next : old.at; g.items = l;
        return group(g, g.at);
    }
    private Map<String, JSONObject> group(Own g, long at) throws TooMany {
        List<String> of = new ArrayList<>();
        String items = Entries.write(of, g.items);
        if (items == null) throw new TooMany();
        return fits(one("group|" + r.who + "|" + g.id, map("at", at, "items", items, "name", clip(g.name), "of", new JSONArray(of))));
    }
    Map<String, JSONObject> removeGroup(String id) { return one("group|" + r.who + "|" + id, null); }
    /** The groups in this order. */
    Map<String, JSONObject> orderGroups(List<String> ids) throws TooMany {
        Map<String, JSONObject> l = new LinkedHashMap<>();
        for (Own g : r.own) { int at = ids.indexOf(g.id); if (at < 0) at = ids.size(); if (at != g.at) l.putAll(group(g, at)); }
        return l;
    }

    /** Moves a channel in the order of this person: before or behind another one. */
    Map<String, JSONObject> place(int which, int by, boolean behind) throws TooMany {
        List<Integer> line = new ArrayList<>();
        for (int i : r.line(ix, channels.size())) line.add(i);
        if (by != which) { line.remove((Integer) which); int at = line.indexOf(by); line.add(at < 0 ? line.size() : at + (behind ? 1 : 0), which); }
        boolean[] fixed = longest(line);
        List<Run> l = new ArrayList<>();
        // What is not in the lists now, such as a service that is off, keeps about its place for when it comes back.
        int[] found = ix.find(r.moved());
        int f = 0;
        for (Run x : r.runs) {
            int ends = (x.after == null ? 0 : 1) + (x.before == null ? 0 : 1);
            boolean lost = ends > 0;
            for (int k = 0; k < ends; k++) lost &= found[f++] == Index.NO;
            Run kept = new Run();
            kept.after = x.after; kept.before = x.before;
            for (Ref i : x.items) { int at = found[f++]; if (at == Index.NO || lost && at != which) kept.items.add(i); }
            if (!kept.items.isEmpty()) l.add(kept);
        }
        int last = -1;
        for (int i = 0; i < line.size(); ) {
            if (fixed[line.get(i)]) { last = line.get(i++); continue; }
            Run x = new Run();
            x.after = last < 0 ? null : ref(last);
            while (i < line.size() && !fixed[line.get(i)]) x.items.add(ref(line.get(i++)));
            x.before = i < line.size() ? ref(line.get(i)) : null;
            l.add(x);
        }
        List<String> of = new ArrayList<>();
        JSONArray runs = new JSONArray();
        for (Run x : l) {
            List<Ref> all = new ArrayList<>(Arrays.asList(x.after, x.before));
            all.addAll(x.items);
            String s = Entries.write(of, all);
            if (s == null) throw new TooMany();
            runs.put(s);
        }
        return fits(one("order|" + r.who, l.isEmpty() ? null : map("of", new JSONArray(of), "runs", runs)));
    }
    /** Which ones can stay where they are, so that as few as possible are moved: the longest row that only goes up. */
    private static boolean[] longest(List<Integer> l) {
        int[] ends = new int[l.size()], from = new int[l.size()];
        int n = 0;
        for (int x : l) {
            int p = -1 - Arrays.binarySearch(ends, 0, n, x);        // each number comes once, so it is never found
            from[x] = p == 0 ? -1 : ends[p - 1];
            ends[p] = x;
            if (p == n) n++;
        }
        boolean[] fixed = new boolean[l.size()];
        for (int x = n == 0 ? -1 : ends[n - 1]; x >= 0; x = from[x]) fixed[x] = true;
        return fixed;
    }

    /** The newest episode of a show first, or the oldest again. */
    static Map<String, JSONObject> newestFirst(ChannelRules r, String title, String name, int year, boolean yes) {
        if (yes) return one("episodes|" + r.who + "|" + title, map("first", "new", "name", name, "year", year));
        Map<String, JSONObject> l = new LinkedHashMap<>();
        for (Map.Entry<String, JSONObject> e : r.episodes.entrySet()) if (e.getKey().equals(title) || ChannelRules.same(e.getValue(), name, year)) l.put("episodes|" + r.who + "|" + e.getKey(), null);
        return l;
    }

    private static Map<String, JSONObject> fits(Map<String, JSONObject> l) throws TooMany { for (JSONObject v : l.values()) if (v != null && Entries.utf(Records.text(v)).length > LONG) throw new TooMany(); return l; }
}
