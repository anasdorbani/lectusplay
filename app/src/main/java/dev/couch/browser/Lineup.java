package dev.couch.browser;

import dev.couch.browser.ChannelRules.Group;
import dev.couch.browser.ChannelRules.Seen;
import dev.couch.browser.Entries.Channel;
import java.util.ArrayList;
import java.util.Collections;
import java.util.HashMap;
import java.util.HashSet;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;

/** The channels of the lists as one person wants them (ChannelRules). The lists themselves stay as they are: what is different is a copy. */
final class Lineup {
    static final class Own { String id, name; final List<Item> channels = new ArrayList<>(); }

    /** What is shown, in their order; by name only when they moved channels, else null. */
    final List<Item> channels, named;
    /** What they hid by itself or with its category, to bring it back. */
    final List<Item> hidden = new ArrayList<>();
    final List<Own> own = new ArrayList<>();
    /** Hidden categories, as "service:id". */
    final Set<String> cats = new HashSet<>();
    /** What stands in the lists for a channel that is different: by its place there, null when none of it is shown. */
    final Map<Integer, Item> other = new HashMap<>();
    /** Channels with another name, for the search. */
    final List<Item> renamed = new ArrayList<>();

    /** What the rules are put on: every version of every channel, in one order. */
    static final class Flat {
        final List<Item> items = new ArrayList<>();
        final List<Channel> channels = new ArrayList<>();
        final List<Group> groups = new ArrayList<>();
        final List<TvDb.Cat> cats = new ArrayList<>();
        private Map<String, Integer> at;
        /** The place of this version of a channel, or -1. */
        int at(Item t) {
            if (at == null) { at = new HashMap<>(); for (int i = 0; i < items.size(); i++) at.put(items.get(i).key(), i); }
            Integer i = at.get(t.key());
            return i == null ? -1 : i;
        }
        /** The places of all versions of a channel. */
        List<Integer> of(Item t) { List<Integer> l = new ArrayList<>(); for (Item v = t; v != null; v = v.next) { int i = at(v); if (i >= 0) l.add(i); } return l; }
    }
    static Flat flat(Catalog c, Map<Integer, String> sids, boolean byName) {
        Flat f = new Flat();
        for (Item t : c.whole()) for (Item v = t; v != null; v = v.next) if (!sid(sids, v.service).isEmpty()) f.items.add(v);
        Collections.sort(f.items, (a, b) -> a.service != b.service ? a.service - b.service : a.num != b.num ? Integer.compare(a.num, b.num) : Integer.compare(a.id, b.id));
        if (byName) Collections.sort(f.items, Catalog.order("name"));
        for (Item v : f.items) f.channels.add(new Channel(sid(sids, v.service), v.xid, v.name, v.quality, v.epg, v.cat < 0 ? "" : c.cats.get(v.cat).id, false));
        for (TvDb.Cat x : c.cats) if (x.kind == Item.LIVE && !sid(sids, x.service).isEmpty()) { f.cats.add(x); f.groups.add(new Group(sid(sids, x.service), x.id, x.name)); }
        return f;
    }
    private static String sid(Map<Integer, String> sids, int service) { String s = sids.get(service); return s == null ? "" : s; }

    Lineup(Catalog c, Map<Integer, String> sids, ChannelRules r) {
        Flat f = flat(c, sids, false);
        Seen s = r.see(f.channels, f.groups);
        for (int g : s.groups) cats.add(f.cats.get(g).service + ":" + f.cats.get(g).id);
        Set<Item> gone = new HashSet<>(), touched = new HashSet<>();
        for (int i : s.hidden) gone.add(f.items.get(i));
        Map<Item, Integer> place = new HashMap<>();
        for (Map<Integer, ?> m : new Map[]{s.names, s.guides, s.shifts, s.gains, s.pasts}) for (int i : m.keySet()) touched.add(f.items.get(i));
        touched.addAll(gone);
        if (!touched.isEmpty()) for (int i = 0; i < f.items.size(); i++) if (touched.contains(f.items.get(i))) place.put(f.items.get(i), i);
        // The first version that is shown stands for all of them.
        Map<Item, Item> front = new HashMap<>();
        for (Item h : c.whole()) {
            boolean same = true;
            for (Item v = h; v != null; v = v.next) same &= !touched.contains(v);
            Item shown = h, away = null;
            if (!same) {
                shown = null;
                Item last = null, end = null;
                for (Item v = h; v != null; v = v.next) {
                    Item x = v.copy();
                    Integer i = place.get(v);
                    if (i != null) {
                        if (s.names.containsKey(i)) { x.name = s.names.get(i); x.hash = 0; }
                        if (s.guides.containsKey(i)) { x.epg = s.guides.get(i).isEmpty() ? null : s.guides.get(i); x.chosen = true; }
                        if (s.shifts.containsKey(i)) x.moved = (short) (int) s.shifts.get(i);
                        if (s.gains.containsKey(i)) x.gain = (byte) (int) s.gains.get(i);
                        if (s.pasts.containsKey(i)) x.past = (byte) (int) s.pasts.get(i);
                    }
                    if (gone.contains(v)) { if (away == null) away = x; else end.next = x; end = x; }
                    else { if (shown == null) { shown = x; if (!x.name.equals(v.name)) renamed.add(x); } else last.next = x; last = x; }
                }
                other.put(h.at, shown);
            }
            if (shown != null) front.put(first(h, gone), shown);
            if (away != null) hidden.add(away);
        }
        channels = inOrder(f, s, new HashMap<>(front), c);
        named = r.runs.isEmpty() ? null : byName(c, sids, r, front);
        Map<Item, Item> any = new HashMap<>();
        if (!s.own.isEmpty()) for (Item h : c.whole()) { Item x = other.containsKey(h.at) ? other.get(h.at) : h; for (Item v = h; v != null; v = v.next) if (!gone.contains(v)) any.put(v, x); }
        for (ChannelRules.Shown g : s.own) {
            Own o = new Own();
            o.id = g.id; o.name = g.name;
            Set<Item> l = new LinkedHashSet<>();
            for (int i : g.channels) { Item x = any.get(f.items.get(i)); if (x != null) l.add(x); }
            o.channels.addAll(l);
            own.add(o);
        }
    }
    private static Item first(Item h, Set<Item> gone) { for (Item v = h; v != null; v = v.next) if (!gone.contains(v)) return v; return null; }

    private static List<Item> inOrder(Flat f, Seen s, Map<Item, Item> front, Catalog c) {      // empties `front`
        List<Item> l = new ArrayList<>(front.size());
        for (int i : s.order) { Item x = front.remove(f.items.get(i)); if (x != null) l.add(x); }
        if (!front.isEmpty()) for (Item h : c.whole()) { Item x = front.get(h); if (x != null) l.add(x); }      // of a service that has not said its name yet
        return l;
    }
    private static List<Item> byName(Catalog c, Map<Integer, String> sids, ChannelRules r, Map<Item, Item> front) {
        Flat f = flat(c, sids, true);
        return inOrder(f, r.see(f.channels, f.groups), new HashMap<>(front), c);
    }
}
