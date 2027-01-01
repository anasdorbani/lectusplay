package dev.couch.browser;

import dev.couch.browser.ChannelRules.Said;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.function.Consumer;
import org.json.JSONObject;

/** What can be changed about a channel, in two short lists: only for the person here (their face), and for everyone in the house (admins only). DESIGN.md, "Channels: a face or a house". */
final class ChannelMenu {
    private final MainActivity app;
    private final Tv tv;
    private final ChannelsScreen page;
    ChannelMenu(MainActivity app, ChannelsScreen page) { this.app = app; tv = app.tv; this.page = page; }

    /** A service that has not said its name yet has no rules. */
    static boolean can(Tv tv, Item t) { return t != null && tv.sids().containsKey((int) t.service); }

    /** `group` is what is open: a category can be hidden as a whole. */
    void add(List<SidePanel.Item> l, Item t, String group) {
        if (!can(tv, t)) return;
        l.add(SidePanel.Item.head("Only you").before(new Faces.Face(app, tv.me().face, tv.me().color)));
        TvDb.Cat c = t.cat < 0 ? null : tv.catalog.cats.get(t.cat);
        if (group.equals(ChannelsScreen.HIDDEN)) {
            l.add(new SidePanel.Item("Show it again", R.drawable.ic_eye, null, () -> hide(t, false)));
            Lineup line = tv.catalog.line();
            if (c != null && line != null && line.cats.contains(c.service + ":" + c.id)) l.add(new SidePanel.Item("Show all of " + c.name, R.drawable.ic_eye, null, () -> hide(c, false)));
        } else {
            l.add(new SidePanel.Item("Hide", R.drawable.ic_eye_off, null, () -> { page.away(t); hide(t, true); }));
            if (c != null && group.startsWith("cat:")) l.add(new SidePanel.Item("Hide all of " + c.name, R.drawable.ic_eye_off, null, () -> hide(c, true)));
            l.add(new SidePanel.Item("In a group", R.drawable.ic_layers, null, () -> groups(t)));
            if (page.canMove()) l.add(new SidePanel.Item("Move", R.drawable.ic_order, null, () -> page.lift(t)));
        }
        if (!tv.isAdmin()) return;
        android.widget.ImageView house = app.ui.icon(R.drawable.ic_home, Ui.DIM);
        l.add(SidePanel.Item.head("Everyone here").before(house));
        l.add(new SidePanel.Item("Name", R.drawable.ic_tag, null, () -> app.ask("Name of this channel", "Empty is the name from your service", t.name, v -> say(t, false, s -> s.name = v.trim().isEmpty() ? null : v.trim()))));
        l.add(new SidePanel.Item("Guide", R.drawable.ic_calendar, null, () -> guide(t, null)));
        l.add(new SidePanel.Item("Times", R.drawable.ic_clock, t.moved == 0 ? null : words(t.moved), () -> times(t)));
        l.add(tune("Sound", R.drawable.ic_sound, t.gain, 2, ChannelRules.GAIN, ChannelMenu::loud, n -> app.louder(t, n), (s, n) -> s.gain = n, t));
        if (t.archive > 0) l.add(tune("Replays", R.drawable.ic_history, t.past, 1, 30, n -> n == 0 ? "On time" : Math.abs(n) + " min " + (n > 0 ? "later" : "earlier"), n -> { }, (s, n) -> s.past = n, t));
    }

    static String loud(int db) { return db == 0 ? "As it comes" : (db > 0 ? "+" : "-") + Math.abs(db) + " dB"; }
    /** Left and right, at once; it is written when the highlight has rested. */
    private SidePanel.Item tune(String name, int icon, int now, int step, int most, java.util.function.IntFunction<String> words, java.util.function.IntConsumer show, java.util.function.ObjIntConsumer<Said> how, Item t) {
        int[] to = {now};
        Runnable later = () -> say(t, false, s -> how.accept(s, to[0]));
        SidePanel.Item i = new SidePanel.Item(name, icon, words.apply(now), null);
        i.shift = n -> {
            to[0] = Math.max(-most, Math.min(most, to[0] + n * step));
            show.accept(to[0]);
            tv.main.removeCallbacks(later);
            tv.main.postDelayed(later, 700);
            return words.apply(to[0]);
        };
        return i;
    }

    // ---- only for this person

    void hide(Item t, boolean yes) { tv.edit((e, f) -> e.hide(f.of(t), yes), this::many); }
    private void hide(TvDb.Cat c, boolean yes) {
        tv.edit((e, f) -> { List<Integer> l = new ArrayList<>(); for (int i = 0; i < f.cats.size(); i++) if (f.cats.get(i).service == c.service && f.cats.get(i).id.equals(c.id)) l.add(i); return e.hideGroups(l, yes); }, this::many);
        app.say(c.name + (yes ? " is hidden" : " is back"), yes ? R.drawable.ic_eye_off : R.drawable.ic_eye, 3000);
    }
    private void many(boolean good) { if (!good) app.say("That is more than one list can hold", R.drawable.ic_alert, 4000); }

    static List<Lineup.Own> own(Tv tv) { Lineup l = tv.catalog.line(); return l == null ? new ArrayList<>() : l.own; }
    static Lineup.Own own(Tv tv, String id) { for (Lineup.Own g : own(tv)) if (g.id.equals(id)) return g; return null; }

    /** As many as they like: the panel stays open, and Back is enough. */
    private void groups(Item t) {
        List<SidePanel.Item> l = new ArrayList<>();
        for (Lineup.Own g : own(tv)) {
            boolean in = false;
            for (Item x : g.channels) in |= x.is(t);
            SidePanel.Item[] me = new SidePanel.Item[1];
            me[0] = SidePanel.Item.check(g.name, null, in, () -> {
                boolean yes = me[0].checked = !me[0].checked;
                app.panel().check(me[0]);
                // As the group is when it is written: another device may have changed it.
                Lineup.Own now = own(tv, g.id);
                List<Item> m = new ArrayList<>((now == null ? g : now).channels);
                m.removeIf(x -> x.is(t));
                if (yes) m.add(t);
                put(g.id, g.name, m);
            }).keep();
            l.add(me[0]);
        }
        l.add(new SidePanel.Item("New group", R.drawable.ic_plus, null, () -> make(t)));
        app.openPanel("In a group", t.name, l);
    }
    void put(String id, String name, List<Item> members) {
        tv.edit((e, f) -> { List<Integer> l = new ArrayList<>(); for (Item x : members) { int i = f.at(x); if (i >= 0) l.add(i); } return e.putGroup(id, name, l); }, this::many);
    }
    /** A new group, with this channel in it or, without one, to be filled now. */
    void make(Item with) {
        app.ask("Name of the group", "Mornings", "", v -> {
            if (v.trim().isEmpty()) return;
            String id = String.format(java.util.Locale.ROOT, "%016x", new java.security.SecureRandom().nextLong());
            List<Item> l = new ArrayList<>();
            if (with != null) l.add(with);
            put(id, v.trim(), l);
            if (with == null) page.fill(id, v.trim(), l); else app.say("In " + v.trim(), R.drawable.ic_check, 2500);
        });
    }
    void group(Lineup.Own g) {
        List<SidePanel.Item> l = new ArrayList<>();
        l.add(new SidePanel.Item("Choose channels", R.drawable.ic_check_list, null, () -> page.fill(g.id, g.name, g.channels)));
        l.add(new SidePanel.Item("Name", R.drawable.ic_tag, null, () -> app.ask("Name of the group", "Mornings", g.name, v -> { if (!v.trim().isEmpty()) put(g.id, v.trim(), g.channels); })));
        if (own(tv).size() > 1) l.add(new SidePanel.Item("Move", R.drawable.ic_order, null, () -> page.liftGroup(g.id)));
        l.add(new SidePanel.Item("Remove the group", R.drawable.ic_remove, null, () -> tv.edit((e, f) -> e.removeGroup(g.id), this::many)));
        app.openPanel(g.name, "The channels stay where they are", l);
    }

    // ---- for everyone here

    /** Every version of the channel says the same, or it would change its name with its quality. */
    private void say(Item t, boolean one, Consumer<Said> how) {
        tv.edit((e, f) -> {
            Map<String, JSONObject> m = new LinkedHashMap<>();
            for (Item v = t; v != null; v = v.next) {
                int i = one && v.service != t.service ? -1 : f.at(v);
                if (i < 0) continue;
                Said s = e.said(i).copy();
                how.accept(s);
                m.putAll(e.say(i, s));
            }
            return m;
        }, this::many);
    }

    /** The likeliest first, each with what it says is on now where that is known here. */
    private void guide(Item t, String words) {
        tv.atOnce(() -> {
            List<Guess.Name> all = tv.db.guides(t.service);
            if (all.isEmpty()) all = tv.db.used(t.service);           // a service that sends no list of its guides
            Item was = tv.catalog.get(t.key());
            List<Object[]> l = new ArrayList<>();
            long now = System.currentTimeMillis();
            for (int i : Guess.guides(words != null ? words : was == null ? t.name : was.name, all)) {
                if (l.size() == 20) break;
                Guess.Name g = all.get(i);
                List<TvDb.Show> on = tv.db.shows(t.service, g.id, now, now + 1);
                l.add(new Object[]{g.id, g.names.isEmpty() || g.names.get(0).isEmpty() ? g.id : g.names.get(0), on.isEmpty() ? null : on.get(0).title});
            }
            return l;
        }, (l, why) -> {
            if (l == null) return;
            List<SidePanel.Item> p = new ArrayList<>();
            for (Object[] g : l) p.add(SidePanel.Item.check((String) g[1], (String) g[2], t.epg != null && t.epg.equals(g[0]), () -> say(t, true, s -> s.guide = (String) g[0])));
            p.add(new SidePanel.Item("Look for another", R.drawable.ic_search, null, () -> app.ask("Which guide?", "Its name", "", v -> { if (!v.trim().isEmpty()) guide(t, v.trim()); })));
            p.add(SidePanel.Item.check("No guide", null, t.chosen && t.epg == null, () -> say(t, true, s -> s.guide = "")));
            if (t.chosen) p.add(new SidePanel.Item("As the service says", R.drawable.ic_reload, null, () -> say(t, true, s -> s.guide = null)));
            app.openPanel("Guide for " + t.name, l.isEmpty() ? "Nothing in the guide is called like that" : null, p);
        });
    }

    static String words(int minutes) {
        int n = Math.abs(minutes);
        String s = n % 60 == 0 ? n / 60 + (n == 60 ? " hour" : " hours") : n < 60 ? n + " min" : n / 60 + " h " + n % 60 + " min";
        return minutes == 0 ? "As the guide says" : s + (minutes > 0 ? " later" : " earlier");
    }

    /** Left and right move the guide by half an hour, and the programmes move along at once. It is written when the highlight has rested. */
    private void times(Item t) {
        tv.atOnce(() -> tv.shows(t, System.currentTimeMillis() - 14 * 3600000L, System.currentTimeMillis() + 14 * 3600000L), (shows, why) -> {
            final int[] to = {t.moved, 0};
            TvDb.Service of = tv.service(t.service);
            Integer all = tv.rules.shifts.get(of == null ? "" : of.sid);
            to[1] = all == null ? 0 : all;
            Runnable[] later = new Runnable[2];
            later[0] = () -> say(t, true, s -> s.shift = to[0] == to[1] ? null : (Integer) to[0]);
            later[1] = () -> tv.edit((e, f) -> ChannelEdits.sayShift(of.sid, to[1]), this::many);
            SidePanel.Item[] me = {
                SidePanel.Item.shift("This channel", words(to[0]), n -> step(to, 0, n, later[0], () -> note(shows, to[0] - t.moved))),
                SidePanel.Item.shift("All of " + (of == null ? "" : of.name), words(to[1]), n -> step(to, 1, n, later[1], () -> { }))};
            List<SidePanel.Item> l = new ArrayList<>();
            l.add(me[0]);
            if (of != null) l.add(me[1]);
            app.openPanel("Times for " + t.name, "When the guide is some hours off", l);
            note(shows, 0);
        });
    }
    private String step(int[] to, int which, int n, Runnable later, Runnable show) {
        int want = Math.floorDiv(to[which], 30) * 30 + n * 30;
        if (Math.abs(want) <= ChannelRules.DAY) to[which] = want;
        tv.main.removeCallbacks(later);
        tv.main.postDelayed(later, 700);
        show.run();
        return words(to[which]);
    }
    private void note(List<TvDb.Show> shows, int by) {
        SidePanel p = app.panel();
        if (p == null || shows == null) return;
        StringBuilder b = new StringBuilder();
        long now = System.currentTimeMillis();
        int n = 0;
        TvDb.Show last = null;
        for (TvDb.Show x : shows) {
            TvDb.Show s = x.moved(by);
            if (s.stop <= now) { last = s; continue; }
            if (n == 0 && last != null) b.append(Tv.clock(last.start)).append("   ").append(last.title).append('\n');
            if (n++ == 4) break;
            b.append(Tv.clock(s.start)).append("   ").append(s.title).append(s.at(now) ? ", now\n" : "\n");
        }
        p.note(b.length() == 0 ? "No programmes at this time" : b.toString().trim());
    }
}
