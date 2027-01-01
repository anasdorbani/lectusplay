package dev.couch.browser;

import android.annotation.SuppressLint;
import android.view.ViewGroup;
import android.widget.LinearLayout;
import android.widget.TextView;

import androidx.annotation.NonNull;
import androidx.recyclerview.widget.LinearLayoutManager;
import androidx.recyclerview.widget.RecyclerView;

import java.util.ArrayList;
import java.util.List;

/** Rows of pictures with their names below: albums, books and photos. Only what is on the screen is there. */
final class Covers extends RecyclerView.Adapter<Lists.Cell> {
    static final class Tile {
        final String name, sub, url;
        final Runnable press;
        Runnable more, lit;
        float part;
        int w;
        Object of;
        Tile(String name, String sub, String url, Runnable press) { this.name = name; this.sub = sub; this.url = url; this.press = press; }
        Tile more(Runnable r) { more = r; return this; }
        Tile part(float p) { part = p; return this; }
        Tile wide(int w) { this.w = w; return this; }
        Tile of(Object o) { of = o; return this; }
    }
    static final class Row {
        final String head, note;
        final List<Tile> tiles;
        final int w, h;
        final boolean names;
        Row(String head, String note, List<Tile> tiles, int w, int h, boolean names) { this.head = head; this.note = note; this.tiles = tiles; this.w = w; this.h = h; this.names = names; }
        private int high() { return (head.isEmpty() ? 0 : 50) + h + 24 + (names ? 76 : 0); }
    }

    final List<Row> rows = new ArrayList<>();
    interface Lit { void on(Tile t); }
    Lit lit;
    /** The last rows are near. */
    Runnable end;
    private final MainActivity app;
    private final RecyclerView.RecycledViewPool pool = new RecyclerView.RecycledViewPool();

    Covers(MainActivity app) { this.app = app; }

    /** A whole grid: rows of as many as fit. */
    void grid(String head, List<Tile> l, int w, int h) {
        int n = Math.max(1, (1920 - Ui.LEFT - 90 + 20) / (w + 20));
        for (int i = 0; i < l.size(); i += n) rows.add(new Row(i == 0 ? head : "", "", l.subList(i, Math.min(l.size(), i + n)), w, h, true));
    }

    @NonNull @Override public Lists.Cell onCreateViewHolder(@NonNull ViewGroup p, int type) {
        Ui ui = app.ui;
        LinearLayout l = ui.column(), head = ui.line();
        head.addView(ui.text("", 28, 600, Ui.TEXT));
        head.addView(ui.text("", 26, 500, Ui.SOFT), ui.lp(-2, -2, 14, 0));
        l.addView(head, ui.lp(-1, 48, Ui.LEFT, 0));
        RecyclerView r = Lists.make(app, new LinearLayoutManager(app, LinearLayoutManager.HORIZONTAL, false));
        r.setRecycledViewPool(pool);
        r.setPadding(ui.px(Ui.LEFT - Poster.GAP), 0, ui.px(90), 0);
        l.addView(r, ui.lp(-1, 10, 0, 0));
        l.setLayoutParams(new RecyclerView.LayoutParams(-1, -2));
        return new Lists.Cell(l);
    }

    @Override public void onBindViewHolder(@NonNull Lists.Cell c, int i) {
        Row x = rows.get(i);
        Ui ui = app.ui;
        LinearLayout l = (LinearLayout) c.itemView, head = (LinearLayout) l.getChildAt(0);
        ((TextView) head.getChildAt(0)).setText(x.head);
        ((TextView) head.getChildAt(1)).setText(x.note);
        Ui.gone(head, x.head.isEmpty());
        RecyclerView r = (RecyclerView) l.getChildAt(1);
        r.getLayoutParams().height = ui.px(x.h + 24 + (x.names ? 84 : 0));
        r.setAdapter(new Tiles(x));
        ((RecyclerView.LayoutParams) l.getLayoutParams()).bottomMargin = ui.px(x.names ? i + 1 < rows.size() && rows.get(i + 1).head.isEmpty() ? 6 : 26 : i + 1 < rows.size() && !rows.get(i + 1).head.isEmpty() ? 26 : -10);
        if (end != null && i > rows.size() - 4) r.post(() -> { if (end != null) end.run(); });
    }
    @Override public int getItemCount() { return rows.size(); }

    private final class Tiles extends RecyclerView.Adapter<Lists.Cell> {
        private final Row x;
        Tiles(Row x) { this.x = x; }
        private int wide(int i) { return x.tiles.get(i).w > 0 ? x.tiles.get(i).w : x.w; }
        @Override public int getItemViewType(int i) { return wide(i) * 4000 + x.h * 2 + (x.names ? 1 : 0); }
        @SuppressLint("ClickableViewAccessibility")
        @NonNull @Override public Lists.Cell onCreateViewHolder(@NonNull ViewGroup p, int type) {
            Ui ui = app.ui;
            int w = type / 4000, h = type % 4000 / 2;
            LinearLayout l = ui.column();
            l.addView(new Poster(app, w, h));
            if (type % 2 == 1) {
                TextView a = ui.text("", 25, 600, Ui.TEXT), b = ui.text("", 23, 500, Ui.SOFT);
                Ui.oneLine(a); Ui.oneLine(b);
                l.addView(a, ui.lp(w, 34, Poster.GAP, 14));
                l.addView(b, ui.lp(w, 32, Poster.GAP, 0));
            }
            l.setLayoutParams(new RecyclerView.LayoutParams(-2, -1));
            return new Lists.Cell(l);
        }
        @Override public void onBindViewHolder(@NonNull Lists.Cell c, int i) {
            Tile t = x.tiles.get(i);
            LinearLayout l = (LinearLayout) c.itemView;
            Poster p = (Poster) l.getChildAt(0);
            p.set(t.name, t.url, t.part);
            p.setTag(t);
            p.focus = on -> { if (on && lit != null) lit.on(t); };
            p.setOnClickListener(v -> t.press.run());
            p.setLongClickable(t.more != null);
            p.setOnLongClickListener(t.more == null ? null : v -> { t.more.run(); return true; });
            p.setLongClickable(t.more != null);
            if (x.names) { ((TextView) l.getChildAt(1)).setText(t.name); ((TextView) l.getChildAt(2)).setText(t.sub); }
        }
        @Override public int getItemCount() { return x.tiles.size(); }
    }
}
