package dev.couch.browser;

import android.annotation.SuppressLint;
import android.view.Gravity;
import android.view.View;
import android.widget.FrameLayout;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;

import androidx.recyclerview.widget.RecyclerView;

import java.util.ArrayList;
import java.util.List;

/** One book: to read, to hear, and what else there is by who wrote it. */
@SuppressLint("ViewConstructor")
@androidx.media3.common.util.UnstableApi
final class BookScreen extends Page {
    private Yours.Thing t;
    private final LinearLayout words;
    private LinearLayout keys;
    private final Covers more;
    private final RecyclerView list;

    BookScreen(MainActivity app, Yours.Thing t) {
        super(app, "My list");
        this.t = t;
        theme();
        FrameLayout f = new FrameLayout(app);
        f.setBackground(ui.round(Ui.toneOf(t.name), 20));
        f.setClipToOutline(true);
        TextView n = ui.text(t.name, 40, 700, Ui.on(Ui.toneOf(t.name)));
        n.setPadding(ui.px(28), ui.px(32), ui.px(28), 0);
        f.addView(n, new LayoutParams(-1, -2, Gravity.TOP));
        ImageView cover = new ImageView(app);
        cover.setScaleType(ImageView.ScaleType.CENTER_CROP);
        f.addView(cover, new LayoutParams(-1, -1));
        addView(f, ui.at(Ui.LEFT, 90, 330, 495));
        String pic = t.picture(720);
        ground(Ui.toneOf(t.name));
        if (pic != null) app.pics.into(cover, pic, ui.px(330), new Pics.Got() { @Override public void on(android.graphics.Bitmap b) { n.setVisibility(INVISIBLE); ui.learn(pic, b); ground(ui.tone(t.name, pic)); } });
        words = ui.column();
        addView(words, ui.at(560, 100, 1180, -2));
        more = new Covers(app);
        list = Lists.column(app);
        list.setAdapter(more);
        addView(list, ui.at(0, 650, -1, -1));
        fill();
        load();
    }

    private void fill() {
        boolean had = keys != null && keys.hasFocus();
        words.removeAllViews();
        TextView a = ui.title(t.name, 76);
        a.setMaxLines(2);
        a.setEllipsize(android.text.TextUtils.TruncateAt.END);
        words.addView(a);
        if (!t.maker().isEmpty()) words.addView(ui.text(t.maker(), 32, 600, Ui.TEXT), ui.lp(-1, -2, 0, 6));
        List<String> f = new ArrayList<>();
        if (t.o.optInt("ProductionYear") > 0) f.add("" + t.o.optInt("ProductionYear"));
        if (!t.text("SeriesName").isEmpty()) f.add(t.text("SeriesName") + (t.o.optInt("IndexNumber") > 0 ? " " + t.o.optInt("IndexNumber") : ""));
        if (t.ms() > 0) f.add(Yours.length(t.ms()) + " to listen");
        List<String> read = new ArrayList<>();
        for (org.json.JSONObject p : Yours.all(t.o.optJSONArray("People"))) if (p.optString("Type").equals("Reader") || p.optString("Role").equals("Reader")) read.add(p.optString("Name"));
        if (!read.isEmpty()) f.add("read by " + android.text.TextUtils.join(", ", read));
        if (!f.isEmpty()) words.addView(ui.text(android.text.TextUtils.join(", ", f), 27, 500, Ui.SOFT), ui.lp(-1, -2, 0, 8));
        String about = t.text("Overview").trim();
        if (!about.isEmpty()) { TextView s = ui.text(about, 27, 500, Ui.SOFT); s.setLineSpacing(0, 1.2f); s.setMaxLines(4); s.setEllipsize(android.text.TextUtils.TruncateAt.END); words.addView(s, ui.lp(1040, -2, 0, 18)); }
        keys = ui.line();
        boolean begun = t.part() > 0;
        String label = t.heard() ? begun ? "Go on listening" : "Listen" : begun ? "Go on reading" : "Read";
        keys.addView(ui.button(label, t.heard() ? R.drawable.ic_headphones : R.drawable.ic_book, 76, Ui.HI, () -> open(begun)), ui.lp(-2, 76, 0, 0));
        if (begun) keys.addView(ui.dot("From the start", R.drawable.ic_restart, 76, () -> open(false)), ui.lp(76, 76, 14, 0));
        ImageView h = ui.dot(t.loved ? "Remove from favourites" : "Add to favourites", t.loved ? R.drawable.ic_heart_full : R.drawable.ic_heart, 76, () -> { tv.yours.love(t, !t.loved); ImageView v = (ImageView) findFocus(); if (v != null) v.setImageResource(t.loved ? R.drawable.ic_heart_full : R.drawable.ic_heart); });
        keys.addView(h, ui.lp(76, 76, 14, 0));
        if (begun) keys.addView(ui.text(Math.max(1, Math.round(t.part() * 100)) + " %", 27, 600, Ui.SOFT), ui.lp(-2, -2, 22, 0));
        words.addView(keys, ui.lp(-2, 92, 0, 26));
        if (had) keys.getChildAt(0).requestFocus();
    }

    private int asked;
    private void load() {
        final int turn = ++asked;
        tv.atOnce(() -> tv.yours.one(t.id), (x, why) -> { if (closed || x == null || turn != asked) return; t = x; fill(); });
        if (!t.by().isEmpty()) tv.calmly(() -> tv.yours.items(BooksScreen.BOTH, "lectusKind", "books,audiobooks", "fields", "People", "person", t.by().get(0), "sortBy", "ProductionYear,SortName", "limit", "40"), (l, why) -> {
            if (closed || l == null) return;
            l.removeIf(x -> x.id.equals(t.id));
            if (l.isEmpty()) return;
            more.rows.clear();
            more.rows.add(new Covers.Row("More by " + t.by().get(0), "", BooksScreen.tiles(app, l), 176, 264, true));
            more.notifyDataSetChanged();
        });
    }

    private void open(boolean on) {
        if (t.heard()) { tv.music.read(t, on ? t.user().optLong("PlaybackPositionTicks") / 10000 : 0); app.go(new NowScreen(app)); }
        else app.go(new ReadScreen(app, t, !on));
    }
    @Override public void again() { load(); }
    @Override public void focusFirst() { keys.getChildAt(0).requestFocus(); }
}
