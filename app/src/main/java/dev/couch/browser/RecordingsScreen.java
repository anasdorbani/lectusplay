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
    }

    @Override void changed() { fill(); }

    private void fill() {
        int had = -1;
        for (int i = 0; i < out.getChildCount(); i++) if (out.getChildAt(i).isFocused()) had = i;
        out.removeAllViews();
        left.removeAllViews();
        List<TvDb.Todo> all = tv.db.todos(tv.limits());
        long used = 0, free = Math.max(0, Recorder.dir(app).getUsableSpace() - Recorder.SPARE);
        for (TvDb.Todo t : all) if (t.file != null) used += new java.io.File(t.file).length();
        left.addView(ui.title("Recordings", 60));
        FrameLayout bar = new FrameLayout(app);
        bar.setBackground(ui.round(0x40FFFFFF, 5));
        View d = new View(app);
        d.setBackground(ui.round(Ui.LINE, 5));
        bar.addView(d, new LayoutParams(ui.px(420 * used / (float) Math.max(1, used + free)), ui.px(10)));
        left.addView(bar, ui.lp(420, 10, 0, 44));
        left.addView(ui.text((used == 0 ? "Nothing" : Tv.bytes(used)) + " used, " + Tv.bytes(free) + " free", 26, 600, Ui.TEXT), ui.lp(-1, -2, 0, 20));
        left.addView(ui.text("Room for " + Tv.minutes((int) (free / 700000)) + " of HD", 26, 500, Ui.SOFT), ui.lp(-1, -2, 0, 10));
        section("Now and coming up", all, true);
        section("Recorded", all, false);
        if (out.getChildCount() == 0) {
            TextView t = ui.text("Nothing recorded yet. Hold OK on a programme in the guide.", 30, 500, Ui.SOFT);
            t.setLineSpacing(0, 1.25f);
            out.addView(t, ui.lp(1000, -2, 20, 110));
            out.addView(ui.button("Open the guide", R.drawable.ic_calendar, 76, Ui.GLASS, app::showChannels), ui.lp(-2, 76, 20, 34));
        }
        if (had >= 0 || findFocus() == null && isAttachedToWindow()) { View v = had < 0 ? null : out.getChildAt(Math.min(had, out.getChildCount() - 1)); if (v != null && v.isFocusable()) v.requestFocus(); else focusFirst(); }
    }

    private void section(String name, List<TvDb.Todo> all, boolean coming) {
        List<TvDb.Todo> l = new ArrayList<>();
        for (TvDb.Todo t : all) if ((t.state.equals("wait") || t.state.equals("now")) == coming) l.add(t);
        if (!coming) java.util.Collections.reverse(l);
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
