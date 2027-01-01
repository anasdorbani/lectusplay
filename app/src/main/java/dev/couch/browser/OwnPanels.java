package dev.couch.browser;

import java.util.ArrayList;
import java.util.List;

/** The panels for lists and accounts at Trakt, MDBList and Simkl. */
final class OwnPanels {
    private final MainActivity app;
    private final Tv tv;
    private final Runnable then;
    OwnPanels(MainActivity app, Runnable then) { this.app = app; tv = app.tv; this.then = then; }

    /** Those on Home first, in their order, then what else there is. */
    void lists() {
        app.say("Asking for your lists\u2026", R.drawable.ic_reload, 8000);
        tv.outside(() -> {
            List<List<OwnLists.One>> all = new ArrayList<>();
            String no = null;
            for (String p : OwnLists.PLACES) if (tv.own.in(p)) try { all.add(tv.own.lists(p)); } catch (java.io.IOException e) { no = OwnLists.why(p, e); }
            return new Object[]{all, no};
        }, (r, why) -> {
            app.hush();
            @SuppressWarnings("unchecked") List<List<OwnLists.One>> all = r == null ? new ArrayList<>() : (List<List<OwnLists.One>>) r[0];
            if (r == null || r[1] != null) app.say(r == null ? "Your lists did not answer. Try again in a while." : (String) r[1], R.drawable.ic_off, 5000);
            show(all);
        });
    }

    private void show(List<List<OwnLists.One>> there) {
        final List<OwnLists.One> mine = tv.own.onHome();
        List<SidePanel.Item> l = new ArrayList<>();
        java.util.Set<String> on = new java.util.HashSet<>();
        if (!mine.isEmpty()) l.add(SidePanel.Item.head("On Home"));
        for (int i = 0; i < mine.size(); i++) {
            final int n = i;
            final OwnLists.One o = mine.get(i);
            on.add(o.key());
            l.add(new SidePanel.Item(o.name, R.drawable.ic_list, OwnLists.called(o.from), () -> one(mine, n, there)));
        }
        for (List<OwnLists.One> p : there) {
            boolean first = true;
            for (OwnLists.One o : p) if (!on.contains(o.key())) {
                if (first) l.add(SidePanel.Item.head(OwnLists.called(o.from)));
                first = false;
                l.add(new SidePanel.Item(o.name, R.drawable.ic_plus, o.count > 0 ? "" + o.count : null, () -> { mine.add(o); put(mine); show(there); }));
            }
        }
        l.add(SidePanel.Item.head("From somebody else"));
        l.add(new SidePanel.Item("Add a list by its link", R.drawable.ic_link, null, this::byLink));
        app.openPanel("Lists on Home", tv.own.any() || !mine.isEmpty() ? "Only titles that you have are in them." : "Sign in to Trakt, MDBList or Simkl for your own lists.", l);
    }

    private void one(List<OwnLists.One> mine, int n, List<List<OwnLists.One>> there) {
        List<SidePanel.Item> l = new ArrayList<>();
        if (n > 0) l.add(new SidePanel.Item("Move up", R.drawable.ic_up, null, () -> { mine.add(n - 1, mine.remove(n)); put(mine); show(there); }));
        if (n + 1 < mine.size()) l.add(new SidePanel.Item("Move down", R.drawable.ic_down, null, () -> { mine.add(n + 1, mine.remove(n)); put(mine); show(there); }));
        l.add(new SidePanel.Item("Take off Home", R.drawable.ic_remove, null, () -> { mine.remove(n); put(mine); show(there); }));
        app.openPanel(mine.get(n).name, OwnLists.called(mine.get(n).from), l);
        app.panel().up = () -> show(there);
    }

    private void put(List<OwnLists.One> l) { tv.own.put(l); app.loadOwn(); then.run(); }

    private void byLink() {
        app.askLong("Link of a list at Trakt, MDBList or TMDB", "mdblist.com/lists/somebody/silent-films", "", v -> {
            if (v.trim().isEmpty()) return;
            app.say("Looking for the list\u2026", R.drawable.ic_reload, 8000);
            tv.outside(() -> tv.own.behind(v.trim()), (o, why) -> {
                app.hush();
                if (o == null) { app.say(why instanceof Sync.Problem ? why.getMessage() : "That did not work. Try again in a while.", R.drawable.ic_off, 5000); return; }
                List<OwnLists.One> l = tv.own.onHome();
                for (OwnLists.One x : l) if (x.key().equals(o.key())) { app.say(o.name + " is on Home already", R.drawable.ic_ok, 3000); return; }
                l.add(o);
                put(l);
                app.say(o.name + " is on Home", R.drawable.ic_ok, 3000);
            });
        });
    }

    /** What can be done with an account where somebody is signed in. */
    void account(String from) {
        String name = OwnLists.called(from);
        List<SidePanel.Item> l = new ArrayList<>();
        l.add(new SidePanel.Item("Lists on Home", R.drawable.ic_list, null, this::lists));
        if (!from.equals("mdblist")) l.add(new SidePanel.Item("Bring what you have seen", R.drawable.ic_eye, null, () -> bring(from, name)));
        l.add(new SidePanel.Item("Sign out", R.drawable.ic_remove, null, () -> { tv.own.leave(from); then.run(); }));
        app.openPanel(name, "What you watch here is told there.", l);
    }

    private void bring(String from, String name) {
        app.say("Bringing what you have seen from " + name + "\u2026", R.drawable.ic_reload, 60000);
        tv.outside(() -> tv.own.bring(from), (n, why) -> {
            app.hush();
            if (n == null) app.say(OwnLists.why(from, why), R.drawable.ic_off, 5000);
            else app.say(n == 0 ? "Nothing new. All of it is marked already." : n == 1 ? "One title is marked as watched now." : n + " titles are marked as watched now.", R.drawable.ic_ok, 4000);
        });
    }

    /** Out of ten; the chosen one again takes it back. */
    void rate(Item t) {
        final int now = tv.own.rated(t);
        List<SidePanel.Item> l = new ArrayList<>();
        for (int i = 10; i > 0; i--) { final int n = i; SidePanel.Item x = SidePanel.Item.check(n + " of 10", null, n == now, () -> { tv.own.rate(t, n == now ? 0 : n); app.say(n == now ? "Your mark is gone" : t.name + ": " + n + " of 10", R.drawable.ic_star, 2500); }); l.add(n == (now == 0 ? 7 : now) ? x.front() : x); }
        StringBuilder b = new StringBuilder();
        for (String p : OwnLists.PLACES) if (tv.own.in(p)) b.append(b.length() > 0 ? ", " : "").append(OwnLists.called(p));
        app.openPanel("How was it?", b.length() > 0 ? t.name + ". Also told to " + b + "." : t.name, l);
    }
}
