package dev.couch.browser;

import dev.couch.browser.Entries.Channel;
import dev.couch.browser.Entries.Index;
import dev.couch.browser.Entries.Ref;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collection;
import java.util.Collections;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/**
 * Live TV as a household and a person want it: other names, guides and hours of channels for everybody; hidden channels, own groups and an own order for one person.
 * The rules are in docs/home.md, "Live TV"; apps/core/tests/channels.json has examples. ChannelEdits changes them.
 */
final class ChannelRules {
    /** A category of channels. */
    static final class Group {
        final String sid, id, name;
        Group(String sid, String id, String name) { this.sid = sid; this.id = id; this.name = name; }
    }
    /** What the household says of one channel; null as the service says. */
    static final class Said {
        String name, guide;
        Integer shift;
        /** Decibels louder than it comes, and minutes after the guide that its earlier programmes begin; 0 as it comes. */
        int gain, past;
        boolean empty() { return name == null && guide == null && shift == null && gain == 0 && past == 0; }
        Said copy() { Said s = new Said(); s.name = name; s.guide = guide; s.shift = shift; s.gain = gain; s.past = past; return s; }
    }
    static final class Own { String id, name; long at; List<Ref> items = new ArrayList<>(); }
    /** Channels that were moved: behind the first one, or before the second one when the first is gone. */
    static final class Run { Ref after, before; List<Ref> items = new ArrayList<>(); }
    /** A group with the places of its channels. */
    static final class Shown { String id, name; List<Integer> channels = new ArrayList<>(); }

    /** What comes of it. Numbers are places in the list of channels that was given. */
    static final class Seen {
        final List<Integer> order = new ArrayList<>(), hidden = new ArrayList<>();
        List<Integer> groups;
        final List<Shown> own = new ArrayList<>();
        final Map<Integer, String> names = new HashMap<>(), guides = new HashMap<>();
        final Map<Integer, Integer> shifts = new HashMap<>(), gains = new HashMap<>(), pasts = new HashMap<>();
    }

    static final int DAY = 24 * 60, GAIN = 12, PAST = 120;
    static final String[] KINDS = {"chan", "hide", "group", "order", "episodes"};
    static boolean takes(String key) { int c = key.indexOf('|'); return Arrays.asList(KINDS).contains(c < 0 ? key : key.substring(0, c)); }

    final String who;
    /** By service: entry and what is said, in the order of their keys. */
    final Map<String, Map<String, Said>> said = new TreeMap<>(Records::bytes);
    final Map<String, Integer> shifts = new HashMap<>();
    /** By service: hidden ones, and those that are shown though their category is hidden. */
    final Map<String, List<List<String>>> hidden = new TreeMap<>(Records::bytes);
    /** By service: id and name of each hidden category. */
    final Map<String, List<String[]>> groups = new TreeMap<>(Records::bytes);
    final List<Own> own = new ArrayList<>();
    final List<Run> runs = new ArrayList<>();
    final Map<String, JSONObject> episodes = new TreeMap<>(Records::bytes);

    /** `records`: key and value of each one that is not removed; others than these kinds are passed over. */
    ChannelRules(String who, Map<String, String> records) {
        this.who = who;
        Map<String, String> l = new TreeMap<>(Records::bytes);
        l.putAll(records);
        for (Map.Entry<String, String> r : l.entrySet()) if (takes(r.getKey())) try { read(r.getKey(), new JSONObject(r.getValue())); } catch (JSONException e) { /* nothing that can be read */ }
        Collections.sort(own, (a, b) -> a.at != b.at ? Long.compare(a.at, b.at) : Records.bytes(a.id, b.id));
    }

    boolean empty() { return said.isEmpty() && shifts.isEmpty() && hidden.isEmpty() && groups.isEmpty() && own.isEmpty() && runs.isEmpty(); }

    private void read(String k, JSONObject v) {
        String[] p = k.split("\\|", 4);
        if (p[0].equals("chan")) {
            Integer n = shift(v);
            if (p.length == 2 && n != null) shifts.put(p[1], n);
            if (p.length != 3 || !Entries.good(p[2])) return;
            Said s = new Said();
            s.name = v.opt("name") instanceof String ? str(v, "name").trim() : null;
            if (s.name != null && s.name.isEmpty()) s.name = null;
            s.guide = v.opt("guide") instanceof String ? str(v, "guide").trim() : null;
            s.shift = n;
            s.gain = within(v, "gain", GAIN); s.past = within(v, "past", PAST);
            Map<String, Said> m = said.get(p[1]);
            if (m == null) said.put(p[1], m = new TreeMap<>(Records::bytes));
            m.put(p[2], s);
            return;
        }
        if (p.length < 2 || who.isEmpty() || !p[1].equals(who)) return;
        if (p[0].equals("hide") && p.length == 4 && p[3].equals("groups")) {
            List<String[]> l = new ArrayList<>();
            for (Object x : list(v, "groups")) if (x instanceof JSONArray && ((JSONArray) x).opt(0) instanceof String && ((JSONArray) x).opt(1) instanceof String) l.add(new String[]{((JSONArray) x).optString(0), ((JSONArray) x).optString(1)});
            groups.put(p[2], l);
        } else if (p[0].equals("hide") && p.length == 4) {
            List<List<String>> two = hidden.get(p[2]);
            if (two == null) hidden.put(p[2], two = Arrays.asList(new ArrayList<>(), new ArrayList<>()));
            two.get(0).addAll(Entries.split(str(v, "hide")));
            two.get(1).addAll(Entries.split(str(v, "show")));
        } else if (p[0].equals("group") && p.length == 3) {
            Own g = new Own();
            g.id = p[2]; g.name = str(v, "name"); g.at = whole(v, "at") == null ? 0 : whole(v, "at");
            for (Ref r : Entries.refs(v.optJSONArray("of"), str(v, "items"))) if (r != null) g.items.add(r);
            own.add(g);
        } else if (p[0].equals("order") && p.length == 2) {
            for (Object x : list(v, "runs")) if (x instanceof String) {
                List<Ref> l = Entries.refs(v.optJSONArray("of"), (String) x);
                if (l.size() < 2) continue;
                Run r = new Run();
                r.after = l.get(0); r.before = l.get(1);
                for (Ref i : l.subList(2, l.size())) if (i != null) r.items.add(i);
                runs.add(r);
            }
        } else if (p[0].equals("episodes") && p.length > 2 && str(v, "first").equals("new")) episodes.put(k.substring(p[0].length() + p[1].length() + 2), v);
    }

    static String str(JSONObject v, String k) { Object o = v.opt(k); return o instanceof String ? (String) o : ""; }
    static Long whole(JSONObject v, String k) { Object o = v.opt(k); return o instanceof Integer || o instanceof Long ? ((Number) o).longValue() : null; }
    private static Integer shift(JSONObject v) { Long n = whole(v, "shift"); return n == null || Math.abs(n) > DAY ? null : (Integer) n.intValue(); }
    private static int within(JSONObject v, String k, int most) { Long n = whole(v, k); return n == null || Math.abs(n) > most ? 0 : n.intValue(); }
    private static List<Object> list(JSONObject v, String k) { List<Object> l = new ArrayList<>(); JSONArray a = v.optJSONArray(k); for (int i = 0; a != null && i < a.length(); i++) l.add(a.opt(i)); return l; }

    /** Whether this person wants the newest episode of a show first. `title` is `<sid>:2:<xid>`; its name and year find it with another number. */
    boolean newestFirst(String title, String name, int year) {
        if (episodes.containsKey(title)) return true;
        for (JSONObject v : episodes.values()) if (same(v, name, year)) return true;
        return false;
    }
    static boolean same(JSONObject v, String name, int year) {
        String n = Titles.same(name);
        Long y = whole(v, "year");
        return !n.isEmpty() && (y == null ? 0 : y) == year && Titles.same(str(v, "name")).equals(n);
    }

    /** Puts all of it on a list of channels, which is in the order that the person chose for all lists (by number or name). */
    Seen see(List<Channel> channels, List<Group> all) {
        Set<String> sids = new HashSet<>(said.keySet());
        sids.addAll(hidden.keySet());
        for (Own g : own) for (Ref r : g.items) sids.add(r.sid);
        for (Ref r : moved()) sids.add(r.sid);
        Index ix = new Index(channels, sids);
        Seen s = new Seen();
        for (Map.Entry<String, Map<String, Said>> m : said.entrySet()) {
            int[] found = ix.find(refs(m.getKey(), m.getValue().keySet()));
            int n = 0;
            for (Said x : m.getValue().values()) {
                int i = found[n++];
                if (i < 0) continue;
                if (x.name != null) s.names.put(i, x.name);
                if (x.guide != null) s.guides.put(i, x.guide);
                if (x.shift != null) s.shifts.put(i, x.shift);
                if (x.gain != 0) s.gains.put(i, x.gain);
                if (x.past != 0) s.pasts.put(i, x.past);
            }
        }
        if (!shifts.isEmpty()) for (int i = 0; i < channels.size(); i++) { Integer n = shifts.get(channels.get(i).sid); if (n != null && !s.shifts.containsKey(i)) s.shifts.put(i, n); }
        s.shifts.values().removeIf(n -> n == 0);

        s.groups = hiddenGroups(all);
        boolean[] out = out(channels, all, s.groups, ix);
        for (int i : line(ix, channels.size())) if (!channels.get(i).limited) (out[i] ? s.hidden : s.order).add(i);
        for (Own g : own) {
            Shown x = new Shown();
            x.id = g.id; x.name = g.name;
            for (int i : ix.find(g.items)) if (i >= 0 && !out[i] && !channels.get(i).limited && !x.channels.contains(i)) x.channels.add(i);
            s.own.add(x);
        }
        return s;
    }

    static List<Ref> refs(String sid, Collection<String> entries) { List<Ref> l = new ArrayList<>(entries.size()); for (String e : entries) l.add(new Ref(sid, e)); return l; }

    /** All entries of the runs, in the order they are written. */
    List<Ref> moved() { List<Ref> l = new ArrayList<>(); for (Run r : runs) { if (r.after != null) l.add(r.after); if (r.before != null) l.add(r.before); l.addAll(r.items); } return l; }

    /** Each hidden category goes to the one with its name and number, else its name, else its number. */
    List<Integer> hiddenGroups(List<Group> all) {
        Set<Integer> l = new java.util.TreeSet<>();
        for (Map.Entry<String, List<String[]>> m : groups.entrySet()) for (String[] g : m.getValue()) {
            String name = Entries.tidy(g[1]);
            int both = -1, named = -1, numbered = -1;
            for (int i = all.size() - 1; i >= 0; i--) {
                Group x = all.get(i);
                if (!x.sid.equals(m.getKey())) continue;
                boolean n = Entries.tidy(x.name).equals(name), id = x.id.equals(g[0]);
                if (n && id) both = i;
                if (n) named = i;
                if (id) numbered = i;
            }
            int i = both >= 0 ? both : named >= 0 ? named : numbered;
            if (i >= 0) l.add(i);
        }
        return new ArrayList<>(l);
    }
    /** The names of categories, to look channels up by. */
    static Set<String> keys(List<Group> all, Collection<Integer> which) { Set<String> l = new HashSet<>(); for (int i : which) l.add(all.get(i).sid + "|" + all.get(i).id); return l; }

    /** Which channels this person hid. */
    boolean[] out(List<Channel> channels, List<Group> all, List<Integer> hiddenGroups, Index ix) {
        Set<String> whole = keys(all, hiddenGroups);
        boolean[] out = new boolean[channels.size()];
        if (!whole.isEmpty()) for (int i = 0; i < out.length; i++) out[i] = whole.contains(channels.get(i).sid + "|" + channels.get(i).group);
        for (Map.Entry<String, List<List<String>>> m : hidden.entrySet()) for (int k = 1; k >= 0; k--) for (int i : ix.find(refs(m.getKey(), m.getValue().get(k)))) if (i >= 0) out[i] = k == 0;
        return out;
    }

    /** All channels in the order of this person, also what is hidden. */
    int[] line(Index ix, int n) {
        int[] l = new int[n];
        for (int i = 0; i < n; i++) l[i] = i;
        if (runs.isEmpty() || n == 0) return l;
        int[] found = ix.find(moved());
        // A chain: place n is its begin, and its end.
        int[] after = new int[n + 1], before = new int[n + 1];
        for (int i = 0; i <= n; i++) { after[i] = i == n ? 0 : i + 1; before[i] = i == 0 ? n : i - 1; }
        int f = 0;
        for (Run r : runs) {
            int a = r.after == null ? -1 : found[f++], b = r.before == null ? -1 : found[f++], from = f;
            f += r.items.size();
            int at = a >= 0 ? a : b >= 0 ? before[b] : r.after == null ? n : -1;
            if (at < 0) continue;
            for (int k = from; k < f; k++) {
                int i = found[k];
                if (i < 0) continue;
                if (i != at) {
                    after[before[i]] = after[i]; before[after[i]] = before[i];
                    int q = after[at];
                    after[at] = i; before[i] = at; after[i] = q; before[q] = i;
                }
                at = i;
            }
        }
        int k = 0;
        for (int i = after[n]; i != n; i = after[i]) l[k++] = i;
        return l;
    }
}
