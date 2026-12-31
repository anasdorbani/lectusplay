package dev.couch.browser;

import android.view.View;
import android.view.ViewGroup;
import android.widget.TextView;

import androidx.annotation.NonNull;
import androidx.recyclerview.widget.GridLayoutManager;
import androidx.recyclerview.widget.LinearLayoutManager;
import androidx.recyclerview.widget.RecyclerView;

import java.util.List;

/** Long lists that only build what is on screen. */
final class Lists {
    static final class Cell extends RecyclerView.ViewHolder { Cell(View v) { super(v); } }
    interface Bind { void on(Line l, int i); }
    interface On { void on(Item t); }

    static RecyclerView make(MainActivity app, RecyclerView.LayoutManager m) {
        final boolean across = m instanceof LinearLayoutManager && ((LinearLayoutManager) m).getOrientation() == RecyclerView.HORIZONTAL;
        RecyclerView v = new RecyclerView(app) {
            /** At the end of a row the highlight stays. Left of the first one is the menu. */
            @Override public View focusSearch(View from, int way) {
                View to = super.focusSearch(from, way);
                if (way == View.FOCUS_LEFT && across && to != null && to.getId() == R.id.nav_here && getChildCount() > 0 && !canScrollHorizontally(-1)) return to;
                boolean side = way == View.FOCUS_RIGHT || way == View.FOCUS_LEFT && across;
                return side && to != null && findContainingItemView(to) == null ? from : to;
            }
            /** With quick keys the highlight gets ahead of the scrolling. A tile out of sight would be taken away, and the highlight with it. */
            @Override public void requestChildFocus(View child, View focused) {
                super.requestChildFocus(child, focused);
                if (isComputingLayout()) return;
                int size = across ? child.getWidth() : child.getHeight(), room = across ? getWidth() : getHeight(), at = across ? child.getLeft() : child.getTop();
                int d = at > room - size / 2 ? at - room + size / 2 : at < -size / 2 ? at + size / 2 : 0;
                if (d == 0 || size == 0) return;
                stopScroll();
                scrollBy(across ? d : 0, across ? 0 : d);
                RecyclerView.LayoutManager l = getLayoutManager();
                if (l != null && child.getParent() == this) l.requestChildRectangleOnScreen(this, child, new android.graphics.Rect(0, 0, child.getWidth(), child.getHeight()), false);
            }
        };
        v.setLayoutManager(m);
        v.setItemAnimator(null);
        v.setClipChildren(false);
        v.setClipToPadding(false);
        v.setFocusable(false);
        v.setOverScrollMode(View.OVER_SCROLL_NEVER);
        return v;
    }

    static RecyclerView column(MainActivity app) { return make(app, new LinearLayoutManager(app)); }

    static void focus(RecyclerView v, int i) {
        v.scrollToPosition(i);
        v.post(() -> focus(v, i, 6));
    }

    /** A row that was filled a moment ago has its tiles only after the next frame. */
    private static void focus(RecyclerView v, int i, int tries) {
        RecyclerView.ViewHolder h = v.findViewHolderForAdapterPosition(i);
        if (h != null) h.itemView.requestFocus(); else if (tries > 0 && v.isAttachedToWindow()) v.postOnAnimation(() -> focus(v, i, tries - 1));
    }

    /** Rows of words with an optional picture. */
    static final class Rows extends RecyclerView.Adapter<Cell> {
        private final MainActivity app;
        private final int height, rest;
        int count;
        private final Bind bind;
        Rows(MainActivity app, int height, int rest, int count, Bind bind) { this.app = app; this.height = height; this.rest = rest; this.count = count; this.bind = bind; }
        @NonNull @Override public Cell onCreateViewHolder(@NonNull ViewGroup p, int type) {
            Line l = new Line(app, rest);
            RecyclerView.LayoutParams lp = new RecyclerView.LayoutParams(-1, app.ui.px(height));
            lp.bottomMargin = app.ui.px(10);
            l.setLayoutParams(lp);
            return new Cell(l);
        }
        @Override public void onBindViewHolder(@NonNull Cell c, int i) { Line l = (Line) c.itemView; l.focus = null; l.part(0); bind.on(l, i); }
        @Override public int getItemCount() { return count; }
    }

    /** Pictures of movies and shows. */
    static final class Posters extends RecyclerView.Adapter<Cell> {
        private final MainActivity app;
        private final int w, h;
        List<Item> items;
        On focus, press, more;
        /** A last tile that leads to all of them. */
        String all;
        Runnable open;
        boolean top;
        /** New ones: each show says which episode came last. */
        boolean fresh;
        Posters(MainActivity app, int w, int h, List<Item> items) { this.app = app; this.w = w; this.h = h; this.items = items; }
        @NonNull @Override public Cell onCreateViewHolder(@NonNull ViewGroup p, int type) { return new Cell(new Poster(app, w, h)); }
        @Override public void onBindViewHolder(@NonNull Cell c, int i) {
            Poster p = (Poster) c.itemView;
            if (i == items.size()) { p.setTag(null); p.set(all, null, 0); p.focus = null; p.setOnClickListener(v -> open.run()); p.setOnLongClickListener(null); p.setLongClickable(false); p.setTag(R.id.play, null); return; }
            Item t = items.get(i);
            p.set(t, app.tv.db.more(t.id)[0]);
            p.setTag(t);
            if (fresh) app.tv.news.want(t, n -> { if (p.getTag() == t) p.note(n.label()); });
            p.focus = on -> { if (on && focus != null) focus.on(t); };
            p.setOnClickListener(v -> { if (press != null) press.on(t); else { app.openTitle(t); if (fresh && app.screen() instanceof TitleScreen) ((TitleScreen) app.screen()).aim(app.tv.news.of(t)); } });
            p.setTag(R.id.play, (Runnable) () -> app.playTitle(t));
            p.setOnLongClickListener(v -> { if (more != null) more.on(t); else app.titleOptions(t); return true; });
        }
        @Override public int getItemCount() { return items.size() + (open != null && !items.isEmpty() ? 1 : 0); }
    }

    static final class Shelf { List<From.Shown> from; String all; boolean fresh; final String name, note; final List<Item> items; Shelf(String name, String note, List<Item> items) { this.name = name; this.note = note; this.items = items; } }

    /** How high the tile of a streaming service is. */
    static final int SERVICE = 120;

    /** One heading and one sideways row per shelf. */
    static final class Shelves extends RecyclerView.Adapter<Cell> {
        private final MainActivity app;
        List<Shelf> shelves;
        /** Where the highlight is. */
        Shelf on;
        On focus;
        interface Open { void on(Shelf s); }
        Open open;
        interface Service { void on(From.Shown s, int at, boolean press); }
        Service service;
        @Override public int getItemViewType(int i) { return shelves.get(i).from != null ? 1 : 0; }
        private final RecyclerView.RecycledViewPool pool = new RecyclerView.RecycledViewPool();
        Shelves(MainActivity app, List<Shelf> shelves) { this.app = app; this.shelves = shelves; pool.setMaxRecycledViews(0, 24); }
        @NonNull @Override public Cell onCreateViewHolder(@NonNull ViewGroup p, int type) {
            Ui ui = app.ui;
            android.widget.LinearLayout l = ui.column();
            l.addView(ui.text("", 28, 600, Ui.TEXT), ui.lp(-1, 36, Ui.LEFT, 4));
            LinearLayoutManager m = new LinearLayoutManager(app, LinearLayoutManager.HORIZONTAL, false);
            m.setInitialPrefetchItemCount(8);
            RecyclerView r = make(app, m);
            if (type == 0) r.setRecycledViewPool(pool);
            r.setPadding(ui.px(Ui.LEFT - Poster.GAP), 0, ui.px(96), 0);
            l.addView(r, ui.lp(-1, (type == 1 ? SERVICE : 317) + 24, 0, type == 1 ? 2 : 12));
            l.setLayoutParams(new RecyclerView.LayoutParams(-1, ui.px(type == 1 ? SERVICE + 84 : 408)));
            return new Cell(l);
        }
        @Override public void onBindViewHolder(@NonNull Cell c, int i) {
            android.widget.LinearLayout l = (android.widget.LinearLayout) c.itemView;
            Shelf s = shelves.get(i);
            android.text.SpannableString t = new android.text.SpannableString(s.name + (s.note == null ? "" : "   " + s.note));
            if (s.note != null) t.setSpan(new android.text.style.ForegroundColorSpan(Ui.DIM), s.name.length(), t.length(), 0);
            ((TextView) l.getChildAt(0)).setText(t);
            if (s.from != null) {
                ((RecyclerView) l.getChildAt(1)).setAdapter(new RecyclerView.Adapter<Cell>() {
                    @NonNull @Override public Cell onCreateViewHolder(@NonNull ViewGroup v, int type) { return new Cell(new Poster(app, 213, SERVICE)); }
                    @Override public void onBindViewHolder(@NonNull Cell x, int at) {
                        Poster t = (Poster) x.itemView;
                        From.Shown f = s.from.get(at);
                        t.set(f.from());
                        t.focus = on -> { if (on && service != null) service.on(f, x.getBindingAdapterPosition(), false); };
                        t.setOnClickListener(v -> service.on(f, x.getBindingAdapterPosition(), true));
                    }
                    @Override public int getItemCount() { return s.from.size(); }
                });
                return;
            }
            Posters p = new Posters(app, 213, 317, s.items);
            p.focus = x -> { on = s; if (focus != null) focus.on(x); };
            p.all = s.all;
            p.fresh = s.fresh;
            p.open = s.all == null ? null : () -> open.on(s);
            ((RecyclerView) l.getChildAt(1)).setAdapter(p);
        }
        @Override public int getItemCount() { return shelves.size(); }
    }

    static GridLayoutManager grid(MainActivity app, int across) { return new GridLayoutManager(app, across); }
}
