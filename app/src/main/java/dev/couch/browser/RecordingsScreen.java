package dev.couch.browser;

import android.annotation.SuppressLint;
import android.graphics.Color;
import android.view.View;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import java.util.ArrayList;
import java.util.List;

/** What is planned, and what was recorded. */
@SuppressLint("ViewConstructor")
final class RecordingsScreen extends Page {
    private final LinearLayout out, left;

    RecordingsScreen(MainActivity app) {
        super(app, "Live TV");
        theme();
        left = ui.column();
        addView(left, ui.at(Ui.LEFT, 50, 420, -2));
        ScrollView s = ui.scroller(80);
        Ui.clip(s);
        out = ui.column();
        out.setPadding(0, 0, 0, ui.px(80));
        s.addView(out);
        addView(s, ui.at(630, 60, 1194, -1));
        fill();
        if (tv.tapes.on()) tv.tapes.look(null);
    }

    @Override void changed() { fill(); }
    private final Runnable taped = this::fill;
    @Override protected void onAttachedToWindow() { super.onAttachedToWindow(); tv.tapes.watch(taped); }
    @Override protected void onDetachedFromWindow() { super.onDetachedFromWindow(); tv.tapes.unwatch(taped); }

    /** How much is used and how much is left, on Home or on this TV. */
    private void room(String name, long used, long free) {
        if (name != null) left.addView(ui.text(name, 26, 600, Ui.TEXT), ui.lp(-1, -2, 0, 44));
        FrameLayout bar = new FrameLayout(app);
        bar.setBackground(ui.round(0x40FFFFFF, 5));
        View d = new View(app);
        d.setBackground(ui.round(Ui.LINE, 5));
        bar.addView(d, new LayoutParams(ui.px(420 * used / (float) Math.max(1, used + free)), ui.px(10)));
        left.addView(bar, ui.lp(420, 10, 0, name == null ? 44 : 18));
        left.addView(ui.text((used == 0 ? "Nothing" : Tv.bytes(used)) + " used, " + Tv.bytes(free) + " free", 26, name == null ? 600 : 500, name == null ? Ui.TEXT : Ui.SOFT), ui.lp(-1, -2, 0, name == null ? 20 : 14));
        left.addView(ui.text("Room for " + Tv.minutes((int) (free / 700000)) + " of HD", 26, 500, Ui.SOFT), ui.lp(-1, -2, 0, 10));
    }

    private static final String[] ORDERS = {"new", "old", "name", "channel", "size"}, CALLED = {"Newest first", "Oldest first", "By name", "By channel", "Largest first"};
    private int order() { return Math.max(0, java.util.Arrays.asList(ORDERS).indexOf(tv.set("tapeorder", "new"))); }
    private void order(Runnable then) {
        List<SidePanel.Item> l = new ArrayList<>();
        for (int i = 0; i < ORDERS.length; i++) { final String k = ORDERS[i]; l.add(SidePanel.Item.check(CALLED[i], null, i == order(), () -> { tv.keep("tapeorder", k); then.run(); })); }
        app.openPanel("Order of the recordings", null, l);
    }
    private static String plain(String s) { return s == null ? "" : s.toLowerCase(java.util.Locale.ROOT); }

    /** Those that are marked for deleting, or null while nobody is choosing. */
    private java.util.Set<String> marked;
    private void mark(String k) { if (!marked.remove(k)) marked.add(k); fill(); }
    /** Everything that is marked goes, after one question. */
    private void delete() {
        final java.util.Set<String> these = new java.util.HashSet<>(marked);
        if (these.isEmpty()) { marked = null; fill(); return; }
        List<SidePanel.Item> l = new ArrayList<>();
        l.add(new SidePanel.Item("Keep them", R.drawable.ic_remove, null, () -> { }));
        l.add(new SidePanel.Item("Delete " + these.size(), R.drawable.ic_trash, null, () -> {
            marked = null;
            for (TvDb.Todo t : tv.db.todos(tv.limits())) if (these.contains("here/" + t.id)) Recorder.delete(tv, t);
            for (Tapes.Tape t : tv.tapes.all().done) if (these.contains("home/" + t.id)) tv.tapes.send("DELETE", "/" + t.id, null, (o, why) -> { if (why != null) app.say(why, R.drawable.ic_alert, 5000); });
            fill();
        }));
        app.openPanel(these.size() == 1 ? "Delete one recording?" : "Delete " + these.size() + " recordings?", "They cannot be brought back.", l);
    }

    private void fill() {
        int had = -1;
        for (int i = 0; i < out.getChildCount(); i++) if (out.getChildAt(i).isFocused()) had = i;
        out.removeAllViews();
        left.removeAllViews();
        List<TvDb.Todo> all = tv.db.todos(tv.limits());
        long used = 0, free = Math.max(0, Recorder.dir(app).getUsableSpace() - Recorder.SPARE);
        for (TvDb.Todo t : all) if (t.file != null) used += new java.io.File(t.file).length();
        left.addView(ui.title("Recordings", 60));
        boolean home = tv.tapes.on();
        Tapes.All a = tv.tapes.all();
        if (home) room("On LectusPlay Home", a.used, a.limit > 0 ? Math.max(0, Math.min(a.free, a.limit - a.used)) : a.free);
        if (!home || used > 0) room(home ? "On this TV" : null, used, free);
        List<Tapes.Tape> clash = new ArrayList<>(), now = new ArrayList<>(), soon = new ArrayList<>(), done = new ArrayList<>();
        for (Tapes.Tape t : a.planned) if (t.will.equals("lost")) clash.add(t); else if (!t.will.equals("skip")) soon.add(t);
        for (Tapes.Tape t : a.done) (t.now() ? now : done).add(t);
        java.util.Comparator<Tapes.Tape> first = (x, y) -> Long.compare(x.start, y.start);
        clash.sort(first); now.sort(first); soon.sort(first); done.sort(first.reversed());
        switch (order()) {
            case 1: done.sort(first); break;
            case 2: done.sort((x, y) -> plain(x.title).compareTo(plain(y.title))); break;
            case 3: done.sort((x, y) -> plain(x.name).compareTo(plain(y.name))); break;
            case 4: done.sort((x, y) -> Long.compare(y.bytes, x.bytes)); break;
            default:
        }
        int kept = 0;
        for (Tapes.Tape t : done) if (t.mine && !t.now()) kept++;
        for (TvDb.Todo t : all) if (!t.state.equals("wait") && !t.state.equals("now")) kept++;
        if (kept > 1) {
            left.addView(ui.button(CALLED[order()], R.drawable.ic_order, 64, Ui.GLASS, () -> order(this::fill)), ui.lp(-2, 64, 0, 34));
            left.addView(ui.button(marked == null ? "Delete several" : marked.isEmpty() ? "Done" : "Delete " + marked.size(), R.drawable.ic_trash, 64, Ui.GLASS, () -> { if (marked != null) { delete(); return; } marked = new java.util.HashSet<>(); fill(); app.say("OK marks a recording", R.drawable.ic_check, 3000); }), ui.lp(-2, 64, 0, 14));
        } else marked = null;
        tapes("Not everything fits", clash);
        now.addAll(soon.subList(0, Math.min(SOON, soon.size())));
        tapes("Now and coming up", now);
        section(now.isEmpty() ? "Now and coming up" : "On this TV", all, true);
        tapes("Recorded", done);
        section(done.isEmpty() ? "Recorded" : "Recorded on this TV", all, false);
        tapes("Series", a.series);
        if (home && tv.home.joined() && tv.isAdmin()) {
            Line r = new Line(app, 0);
            r.icon(R.drawable.ic_gear);
            r.words("Settings", "Room, adverts, tuners at home", "");
            r.press(() -> Taping.settings(app), () -> Taping.settings(app));
            out.addView(r, ui.lp(-1, 104, 0, 34));
        }
        if (out.getChildCount() == 0) {
            TextView t = ui.text("Nothing recorded yet. Hold OK on a programme in the guide.", 30, 500, Ui.SOFT);
            t.setLineSpacing(0, 1.25f);
            out.addView(t, ui.lp(1000, -2, 20, 110));
            out.addView(ui.button("Open the guide", R.drawable.ic_calendar, 76, Ui.GLASS, app::showChannels), ui.lp(-2, 76, 20, 34));
        }
        if (had >= 0 || findFocus() == null && isAttachedToWindow()) { View v = had < 0 ? null : out.getChildAt(Math.min(had, out.getChildCount() - 1)); if (v != null && v.isFocusable()) v.requestFocus(); else focusFirst(); }
    }

    /** So many of what comes are shown. */
    private static final int SOON = 40;

    private void tapes(String name, List<Tapes.Tape> l) {
        if (l.isEmpty()) return;
        out.addView(ui.text(name, 28, 600, Ui.TEXT), ui.lp(-1, -2, 20, out.getChildCount() == 0 ? 0 : 30));
        for (Tapes.Tape t : l) {
            boolean rule = name.equals("Series"), lost = t.will.equals("lost"), coming = !rule && t.state.isEmpty();
            Line r = new Line(app, 0);
            Item c = tv.tapes.channel(t);
            r.picture(t.name, c == null ? null : tv.db.more(c.id)[0]);
            String when = t.name + ", " + (rule ? "from " : "") + Taping.when(t.start);
            r.words(t.title, (t.sub.isEmpty() ? "" : t.sub + ". ") + (lost && !t.words.isEmpty() ? t.words : when),
                    rule ? t.onlyNew ? "New episodes" : "Every episode" : t.now() ? "Recording now" : lost ? "Choose" : coming ? "Will record" : t.state.equals("failed") ? "Not recorded" : t.state.equals("packing") ? "Nearly ready" : t.seen ? "Watched" : Tv.bytes(t.bytes));
            Runnable more = rule ? () -> { if (t.mine) Taping.rules(app, t); } : lost ? () -> Taping.asks(app, t) : coming ? () -> Taping.plan(app, t) : () -> Taping.options(app, t);
            if (marked != null && name.equals("Recorded") && t.mine) { boolean in = marked.contains("home/" + t.id); r.icon(in ? R.drawable.ic_ok : R.drawable.ic_trash); r.setAlpha(in ? 1 : .6f); r.press(() -> mark("home/" + t.id), () -> mark("home/" + t.id)); out.addView(r, ui.lp(-1, 124, 0, 8)); continue; }
            r.press(() -> { if (!coming && !rule && !lost && t.playable() && !t.now()) Taping.play(app, t); else more.run(); }, more);
            out.addView(r, ui.lp(-1, 124, 0, 8));
        }
    }

    private void section(String name, List<TvDb.Todo> all, boolean coming) {
        List<TvDb.Todo> l = new ArrayList<>();
        for (TvDb.Todo t : all) if ((t.state.equals("wait") || t.state.equals("now")) == coming) l.add(t);
        if (!coming) {
            java.util.Collections.reverse(l);
            switch (order()) {
                case 1: java.util.Collections.reverse(l); break;
                case 2: l.sort((x, y) -> plain(x.title).compareTo(plain(y.title))); break;
                case 3: l.sort((x, y) -> plain(x.channel).compareTo(plain(y.channel))); break;
                case 4: l.sort((x, y) -> Long.compare(y.bytes, x.bytes)); break;
                default:
            }
        }
        if (l.isEmpty()) return;
        out.addView(ui.text(name, 28, 600, Ui.TEXT), ui.lp(-1, -2, 20, out.getChildCount() == 0 ? 0 : 30));
        for (TvDb.Todo t : l) {
            Line r = new Line(app, 0);
            boolean now = t.state.equals("now");
            Item c = tv.catalog.get(t.key);
            r.picture(t.channel, c == null ? null : tv.db.more(c.id)[0]);
            TvDb.Watched w = coming ? null : tv.db.one(tv.who(), "rec:" + t.id);
            r.words(t.title, t.channel + ", " + Tv.day(t.start) + " at " + Tv.clock(t.start) + (coming ? "" : ", " + Tv.minutes((int) ((t.stop - t.start) / 1000))) + (t.note == null ? "" : ". " + t.note),
                    now ? "Recording now" : coming ? t.record ? "Will record" : "Reminder" : t.state.equals("failed") ? "Not recorded" : Tv.bytes(t.bytes));
            if (marked != null && !coming) { boolean in = marked.contains("here/" + t.id); r.icon(in ? R.drawable.ic_ok : R.drawable.ic_trash); r.setAlpha(in ? 1 : .6f); r.press(() -> mark("here/" + t.id), () -> mark("here/" + t.id)); out.addView(r, ui.lp(-1, 124, 0, 8)); continue; }
            r.press(() -> { if (now || !coming && t.file != null) app.watch(Play.recorded(t), w == null || w.done ? 0 : w.pos * 1000L); else options(t, coming); }, () -> options(t, coming));
            out.addView(r, ui.lp(-1, 124, 0, 8));
        }
    }

    private void options(TvDb.Todo t, boolean coming) {
        List<SidePanel.Item> l = new ArrayList<>();
        boolean now = t.state.equals("now");
        if (t.file != null) l.add(new SidePanel.Item(now ? "Watch from the start" : "Watch", R.drawable.ic_play, null, () -> app.watch(Play.recorded(t), 0)));
        if (coming) l.add(new SidePanel.Item(now ? "Stop recording" : t.record ? "Don\u2019t record" : "Don\u2019t remind me", R.drawable.ic_off, null, () -> { Recorder.cancel(app, tv, t); postDelayed(this::fill, 400); }));
        else l.add(new SidePanel.Item("Delete", R.drawable.ic_remove, t.bytes > 0 ? Tv.bytes(t.bytes) : null, () -> { Recorder.delete(tv, t); fill(); }));
        app.openPanel(t.title, t.channel, l);
    }

    @Override public void focusFirst() { for (int i = 0; i < out.getChildCount(); i++) if (out.getChildAt(i).isFocusable()) { out.getChildAt(i).requestFocus(); return; } }
    @Override public void again() { fill(); }
}
