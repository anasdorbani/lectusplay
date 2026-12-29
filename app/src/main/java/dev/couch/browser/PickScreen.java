package dev.couch.browser;

import android.annotation.SuppressLint;
import android.content.res.ColorStateList;
import android.view.View;
import android.view.ViewGroup;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;

import androidx.annotation.NonNull;
import androidx.recyclerview.widget.GridLayoutManager;
import androidx.recyclerview.widget.RecyclerView;

import java.util.ArrayList;
import java.util.List;
import java.util.TreeSet;

/** Which groups somebody sees: a tick for each, and what happens with those that are still to come. */
@SuppressLint("ViewConstructor")
final class PickScreen extends Page {
    private static final String[] KINDS = {"Channels", "Movies", "Shows"};
    private static final int HEAD = 0, GROUP = 1, NEW = 2;
    private final Tv.Person who;
    private final LinearLayout tabs;
    private final RecyclerView grid;
    private final GridLayoutManager two;
    private final Cells cells = new Cells();
    private final View all, none, seek;
    private List<TvDb.Cat> cats;
    /** What is on the page: a service's name, a group, or null for the switch at the end. */
    private final List<Object> rows = new ArrayList<>();
    private Limits l;
    private byte kind = Item.LIVE;
    private String words = "";

    PickScreen(MainActivity app, Tv.Person who) {
        super(app, "Settings");
        theme();
        this.who = who;
        l = tv.limits(who.id);
        clock.setVisibility(GONE);
        addView(ui.title("What " + who.name + " sees", 60), ui.at(Ui.LEFT, 50, -2, -2));
        addView(new Faces.Face(app, who.face, who.color), ui.at(1746, 48, 84, 84));
        tabs = ui.line();
        for (byte k = 0; k < 3; k++) {
            final byte n = k;
            TextView t = ui.pill(KINDS[k], 66, 28, Ui.GLASS, Ui.TEXT, () -> tab(n));
            t.setOnFocusChangeListener((v, on) -> paint(t, n, on));
            menu(t);
            tabs.addView(t, ui.lp(-2, 66, k == 0 ? 0 : 12, 0));
        }
        addView(tabs, ui.at(Ui.LEFT - 16, 170, -2, 66));
        LinearLayout ways = ui.line();
        ways.addView(seek = ui.tool("Search groups", R.drawable.ic_search, 66, Ui.GLASS, () -> app.ask("Search groups", "Sport", words, v -> { words = v.trim(); fill(); })), ui.lp(-2, 66, 0, 0));
        ways.addView(all = ui.pill("All", 66, 28, Ui.GLASS, Ui.TEXT, () -> every(true)), ui.lp(-2, 66, 12, 0));
        ways.addView(none = ui.pill("None", 66, 28, Ui.GLASS, Ui.TEXT, () -> every(false)), ui.lp(-2, 66, 12, 0));
        for (View v : new View[]{seek, all, none}) menu(v);
        none.setNextFocusRightId(none.getId());
        LayoutParams p = ui.at(0, 170, -2, 66);
        p.gravity = android.view.Gravity.END;
        p.rightMargin = ui.px(90);
        addView(ways, p);
        two = new GridLayoutManager(app, 2);
        two.setSpanSizeLookup(new GridLayoutManager.SpanSizeLookup() { @Override public int getSpanSize(int i) { return cells.getItemViewType(i) == GROUP ? 1 : 2; } });
        grid = Lists.make(app, two);
        grid.setClipToPadding(true);
        Ui.clip(grid);
        grid.setPadding(0, 0, 0, ui.px(60));
        grid.setAdapter(cells);
        addView(grid, ui.at(Ui.LEFT - 16, 262, 1690, -1));
        paint();
        tv.ask(() -> tv.db.cats(), (c, why) -> { if (closed || c == null) return; cats = c; fill(); });
    }

    private void paint(TextView t, byte k, boolean on) { t.setBackground(ui.round(on ? Ui.HI : k == kind ? Ui.TEXT : Ui.GLASS, 33)); t.setTextColor(on ? Ui.ON : k == kind ? Ui.INK : Ui.TEXT); }
    private void paint() { for (byte k = 0; k < 3; k++) { TextView t = (TextView) tabs.getChildAt(k); paint(t, k, t.isFocused()); } }

    private void tab(byte k) { if (k == kind) return; kind = k; words = ""; paint(); fill(); }

    private String at(TvDb.Service s) { return Limits.sid(s) + ":" + kind; }
    private Limits.Group group(Limits l, TvDb.Service s) { Limits.Group g = l.groups.get(at(s)); if (g == null) l.groups.put(at(s), g = new Limits.Group()); return g; }
    private List<TvDb.Service> services() { List<TvDb.Service> n = new ArrayList<>(); for (TvDb.Service s : tv.services) if (!s.off && l.sees(s)) n.add(s); return n; }
    private List<TvDb.Cat> of(TvDb.Service s) { List<TvDb.Cat> n = new ArrayList<>(); if (cats != null) for (TvDb.Cat c : cats) if (c.service == s.id && c.kind == kind && !c.hidden && !(c.adult && (l.young() || !tv.db.open.yes()))) n.add(c); return n; }

    private void fill() {
        rows.clear();
        List<TvDb.Service> some = services();
        int many = 0;
        for (TvDb.Service s : some) {
            List<TvDb.Cat> n = new ArrayList<>();
            for (TvDb.Cat c : of(s)) if (words.isEmpty() || tv.catalog.score(words, c.name) > 0) n.add(c);
            many += of(s).size();
            if (n.isEmpty()) continue;
            if (some.size() > 1) rows.add(s);
            rows.addAll(n);
        }
        if (!rows.isEmpty() && words.isEmpty()) rows.add(null);
        else if (rows.isEmpty() && cats != null) rows.add(words.isEmpty() ? "Nothing of this kind" : "No group is called \u201c" + words + "\u201d");
        Ui.gone(seek, many <= 20 && words.isEmpty());
        Ui.gone(all, many == 0);
        Ui.gone(none, many == 0);
        cells.notifyDataSetChanged();
        grid.scrollToPosition(0);
    }

    // ---------------------------------------------------------------- changing it

    private void change(java.util.function.Consumer<Limits> c) { PeopleScreen.set(app, who, c, () -> { l = tv.limits(who.id); cells.notifyItemRangeChanged(0, rows.size(), true); }); }

    private void one(TvDb.Cat c) {
        final boolean on = !l.sees(tv.service(c.service), c);
        change(x -> put(x, c, on));
    }
    private void put(Limits x, TvDb.Cat c, boolean on) { Limits.Group g = group(x, tv.service(c.service)); if (on == g.only) g.ids.add(c.id); else g.ids.remove(c.id); }

    /** Everything of this kind, also what the page keeps to itself (a locked adult group). With a search, only what it found. */
    private void every(boolean on) {
        List<Object> some = new ArrayList<>(rows);
        if (words.isEmpty() && cats != null) for (TvDb.Service s : services()) for (TvDb.Cat c : cats) if (c.service == s.id && c.kind == kind) some.add(c);
        change(x -> { for (Object o : some) if (o instanceof TvDb.Cat) put(x, (TvDb.Cat) o, on); });
    }

    private boolean fresh() { for (TvDb.Service s : services()) { Limits.Group g = l.groups.get(at(s)); if (g != null && g.only) return false; } return true; }
    /** What is seen now stays as it is. */
    private void turn() {
        final boolean hide = fresh();
        change(x -> { for (TvDb.Service s : services()) {
            TreeSet<String> ids = new TreeSet<>();
            for (TvDb.Cat c : cats) if (c.service == s.id && c.kind == kind && l.sees(s, c) == hide) ids.add(c.id);
            Limits.Group g = group(x, s);
            g.only = hide;
            g.ids.clear();
            g.ids.addAll(ids);
        } });
    }

    // ---------------------------------------------------------------- the rows

    /** A round tick, filled in the colour of the theme. */
    private final class Tick extends ImageView {
        private boolean on, lit;
        Tick() { super(app); setImageResource(R.drawable.ic_check); int p = ui.px(8); setPadding(p, p, p, p); }
        void is(boolean on, boolean lit) {
            this.on = on; this.lit = lit;
            android.graphics.drawable.GradientDrawable g = ui.round(on ? lit ? Ui.ON : Ui.HI : 0, 20);
            if (!on) g.setStroke(ui.px(2), Ui.alpha(lit ? Ui.ON : Ui.TEXT, 0x66));
            setBackground(g);
            setImageTintList(ColorStateList.valueOf(!on ? 0 : lit ? Ui.HI : Ui.ON));
        }
        void lit(boolean x) { is(on, x); }
        void is(boolean x) { is(x, lit); }
    }

    private final class Cells extends RecyclerView.Adapter<Lists.Cell> {
        @Override public int getItemCount() { return rows.size(); }
        @Override public int getItemViewType(int i) { Object o = rows.get(i); return o == null ? NEW : o instanceof TvDb.Cat ? GROUP : HEAD; }
        @NonNull @Override public Lists.Cell onCreateViewHolder(@NonNull ViewGroup p, int type) {
            View v;
            if (type == HEAD) { TextView t = ui.text("", 28, 600, Ui.SOFT); t.setPadding(ui.px(24), 0, 0, 0); t.setGravity(android.view.Gravity.CENTER_VERTICAL); v = t; }
            else {
                Line l = new Line(app, 0);
                if (type == GROUP) l.addView(new Tick(), 0, Line.room(ui, 39)); else l.icon(R.drawable.ic_plus);
                v = l;
            }
            GridLayoutManager.LayoutParams lp = new GridLayoutManager.LayoutParams(-1, ui.px(type == GROUP ? 87 : type == HEAD ? 72 : 99));
            if (type == GROUP) lp.rightMargin = ui.px(18);
            if (type == NEW) lp.topMargin = ui.px(18);
            v.setLayoutParams(lp);
            return new Lists.Cell(v);
        }
        /** Only the tick is different: the row stays, and the highlight with it. */
        @Override public void onBindViewHolder(@NonNull Lists.Cell c, int i, @NonNull List<Object> why) { if (why.isEmpty()) { onBindViewHolder(c, i); return; } state(c.itemView, rows.get(i)); }
        @Override public void onBindViewHolder(@NonNull Lists.Cell c, int i) {
            Object o = rows.get(i);
            if (getItemViewType(i) == HEAD) { ((TextView) c.itemView).setText(o instanceof TvDb.Service ? ((TvDb.Service) o).name : (String) o); return; }
            Line v = (Line) c.itemView;
            if (o == null) v.words("New groups", "", "").press(PickScreen.this::turn, null);
            else {
                TvDb.Cat g = (TvDb.Cat) o;
                Tick t = (Tick) v.getChildAt(0);
                v.words(g.name, "", Status.number(g.count)).press(() -> one(g), null);
                v.focus = t::lit;
                t.lit(v.isFocused());
            }
            state(v, o);
        }
        private void state(View v, Object o) {
            if (o instanceof TvDb.Cat) { TvDb.Cat g = (TvDb.Cat) o; boolean on = l.sees(tv.service(g.service), g); ((Tick) ((Line) v).getChildAt(0)).is(on); SettingsScreen.said(v, g.name, on); return; }
            if (o != null) return;
            Line n = (Line) v;
            boolean on = fresh();
            n.sub.setText(on ? "Shown as they come" : "Hidden until you allow them");
            Ui.gone(n.sub, false);
            View last = n.getChildAt(n.getChildCount() - 1);
            if (last instanceof Ui.Switch) ((Ui.Switch) last).set(on); else n.flip(on);
            SettingsScreen.said(n, "New groups", on);
        }
    }

    /** The tabs open with OK or Down, not in passing: "All" and "None" are behind them and mean the one that is open. */
    @Override public View focusSearch(View from, int way) {
        if (way == FOCUS_DOWN && from.getParent() == tabs && tabs.indexOfChild(from) != kind) { tab((byte) tabs.indexOfChild(from)); return from; }
        View to = super.focusSearch(from, way);
        return way == FOCUS_UP && to != null && to.getParent() == tabs ? tabs.getChildAt(kind) : to;
    }

    @Override public void focusFirst() { tabs.getChildAt(kind).requestFocus(); }
    @Override public void again() { l = tv.limits(who.id); }
}
