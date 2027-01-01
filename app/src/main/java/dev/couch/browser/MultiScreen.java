package dev.couch.browser;

import android.annotation.SuppressLint;
import android.graphics.Color;
import android.view.Gravity;
import android.view.KeyEvent;
import android.view.View;
import android.widget.FrameLayout;
import android.widget.TextView;

import androidx.media3.common.util.UnstableApi;

import java.util.ArrayList;
import java.util.List;

/** Two or four channels at once. Sound follows the highlight. */
@UnstableApi @SuppressLint("ViewConstructor")
final class MultiScreen extends FrameLayout implements Screen {
    private final MainActivity app;
    private final Ui ui;
    private final Tv tv;
    private final Square[] squares = new Square[4];
    private int at;
    private boolean first = true;

    private final class Square extends FrameLayout implements Engine.Host {
        Engine engine;
        Item item;
        final TextView label;
        final View ring;
        final int n;

        Square(int n) {
            super(MultiScreen.this.app);
            this.n = n;
            setBackgroundColor(0xFF1C1F26);
            label = ui.text("Add a channel", 26, 600, Ui.TEXT);
            label.setPadding(ui.px(24), ui.px(12), ui.px(24), ui.px(12));
            addView(label, new LayoutParams(-2, -2, Gravity.CENTER));
            ring = new View(app);
            addView(ring, new LayoutParams(-1, -1));
            Ui.press(this);
            setOnFocusChangeListener((v, on) -> {
                android.graphics.drawable.GradientDrawable g = new android.graphics.drawable.GradientDrawable();
                g.setStroke(ui.px(8), Color.WHITE);
                ring.setBackground(on ? g : null);
                if (on) { at = n; if (engine != null) hear(); }
            });
            setOnClickListener(v -> { if (item == null) pick(this); else options(this); });
            setTag(R.id.play, (Runnable) () -> { if (item == null) pick(this); else full(this); });
        }

        void set(Item t) {
            clear();
            item = t;
            engine = new Engine(app, tv, true);
            engine.host = this;
            if (isFocused() || first) hear(); else engine.volume(0);
            first = false;
            addView(engine.stage, 0, new LayoutParams(-1, -1));
            engine.play(Play.of(tv, t), 0);
            label.setText(name());
            label.setBackground(ui.round(0xD9000000, 30));
            LayoutParams p = new LayoutParams(-2, -2, Gravity.BOTTOM | Gravity.START);
            p.setMargins(ui.px(28), 0, 0, ui.px(28));
            label.setLayoutParams(p);
        }

        private String name() { return (item.num > 0 ? item.num + " " : "") + item.name; }
        private void hear() { for (Square s : squares) if (s != null && s.engine != null) s.engine.volume(s == this ? 1 : 0); }

        void clear() {
            if (engine != null) engine.release();
            engine = null;
            item = null;
            label.setText("Add a channel");
            label.setBackground(null);
            label.setLayoutParams(new LayoutParams(-2, -2, Gravity.CENTER));
        }

        @Override public void changed() {
            String n = engine == null ? null : engine.note(false);
            if (n != null) label.setText(n); else if (engine != null && engine.player != null && engine.player.isPlaying()) label.setText(name());
        }
        @Override public void ended() { }
        @Override public void trouble(String kind) {
            label.setText(kind.equals("screens") ? "Your service allows no more screens" : kind.equals("format") ? "This TV can\u2019t play one more picture" : item.name + " isn\u2019t sending a picture");
        }
    }

    MultiScreen(MainActivity app, Item first) {
        super(app);
        this.app = app;
        ui = app.ui;
        tv = app.tv;
        setBackgroundColor(Color.BLACK);
        int w = 954, h = 536;
        for (int i = 0; i < 4; i++) {
            squares[i] = new Square(i);
            addView(squares[i], ui.at(i % 2 * (w + 12), i / 2 * (h + 8), w, h));
        }
        squares[0].set(first);
    }

    private boolean has(Item t) { for (Square s : squares) if (s.item != null && s.item.contains(t)) return true; return false; }

    private void pick(Square s) {
        int on = 0;
        for (Square x : squares) if (x.item != null) on++;
        TvDb.Service v = squares[0].item == null ? null : tv.service(squares[0].item.service);
        List<SidePanel.Item> l = new ArrayList<>();
        List<Item> had = new ArrayList<>();
        if (on == 0 || s.item == null) for (org.json.JSONArray v1 : views()) {
            if (l.isEmpty()) l.add(SidePanel.Item.head("Kept views"));
            l.add(new SidePanel.Item(v1.optString(0), R.drawable.ic_grid, null, () -> post(() -> view(v1))));
        }
        l.add(SidePanel.Item.head("Favourites and recent"));
        for (Item t : tv.favourites()) add(l, had, t, s);
        for (TvDb.Watched w : tv.db.recent(tv.who(), 60)) if (w.kind == Item.LIVE && had.size() < 30) add(l, had, tv.catalog.head(tv.catalog.get(w.key)), s);
        l.add(SidePanel.Item.head("All channels"));
        int n = 0;
        for (Item t : tv.catalog.channels) if (n < 150 && tv.ok(t)) { if (add(l, had, t, s)) n++; }
        app.openPanel("Add a channel", v != null && v.screens > 0 && on >= v.screens ? "Your service allows " + v.screens + (v.screens == 1 ? " screen" : " screens") + " at a time, so one more may not play." : null, l);
    }

    private boolean add(List<SidePanel.Item> l, List<Item> had, Item t, Square s) {
        if (t == null || had.contains(t) || has(t)) return false;
        had.add(t);
        l.add(new SidePanel.Item((t.num > 0 ? t.num + " " : "") + t.name, 0, null, () -> s.set(t)));
        return true;
    }

    // ---- views that somebody kept, each with its channels in their places

    private List<org.json.JSONArray> views() {
        List<org.json.JSONArray> l = new ArrayList<>();
        try { org.json.JSONArray a = new org.json.JSONArray(tv.set("views:" + tv.who(), "[]")); for (int i = 0; i < a.length(); i++) l.add(a.getJSONArray(i)); } catch (org.json.JSONException e) { Tv.log("views", e); }
        return l;
    }
    private void put(List<org.json.JSONArray> l) { org.json.JSONArray a = new org.json.JSONArray(); for (org.json.JSONArray v : l) a.put(v); tv.keep("views:" + tv.who(), a.toString()); }
    void keep(String name) {
        List<org.json.JSONArray> l = views();
        l.removeIf(v -> v.optString(0).equals(name));
        org.json.JSONArray v = new org.json.JSONArray().put(name);
        for (Square s : squares) v.put(s.item == null ? "" : s.item.key());
        l.add(v);
        put(l);
        app.say(name + " is kept. It is in the list when you add a channel.", R.drawable.ic_ok, 4000);
    }
    private void view(org.json.JSONArray v) {
        for (Square s : squares) s.clear();
        for (int i = 0; i < 4; i++) { Item t = tv.catalog.head(tv.catalog.get(v.optString(i + 1))); if (t != null && tv.ok(t)) squares[i].set(t); }
        for (Square s : squares) if (s.item != null) { s.requestFocus(); break; }
    }
    private void viewOptions(org.json.JSONArray v) {
        List<SidePanel.Item> l = new ArrayList<>();
        l.add(new SidePanel.Item("Open", R.drawable.ic_play, null, () -> post(() -> view(v))));
        l.add(new SidePanel.Item("Delete", R.drawable.ic_trash, null, () -> { List<org.json.JSONArray> all = views(); all.removeIf(x -> x.optString(0).equals(v.optString(0))); put(all); }));
        app.openPanel(v.optString(0), null, l);
    }

    private void full(Square s) { Play p = Play.of(tv, s.item); p.around = tv.catalog.channels; app.pop(); app.watch(p, 0); }

    private void options(Square s) {
        List<SidePanel.Item> l = new ArrayList<>();
        final Item t = s.item;
        l.add(new SidePanel.Item("Full screen", R.drawable.ic_play, null, () -> full(s)));
        l.add(new SidePanel.Item("Change channel", R.drawable.ic_list, null, () -> post(() -> pick(s))));
        l.add(new SidePanel.Item("Remove", R.drawable.ic_remove, null, s::clear));
        int on = 0;
        for (Square x : squares) if (x.item != null) on++;
        if (on > 1) l.add(new SidePanel.Item("Keep this view", R.drawable.ic_save, null, () -> app.ask("Name of the view", "Saturday football", "", v -> { if (!v.trim().isEmpty()) keep(v.trim()); })));
        for (org.json.JSONArray v : views()) { if (l.get(l.size() - 1).label.equals("Keep this view") || on < 2 && l.size() == 3) l.add(SidePanel.Item.head("Kept views")); l.add(new SidePanel.Item(v.optString(0), R.drawable.ic_grid, null, () -> post(() -> viewOptions(v)))); }
        app.openPanel(t.name, null, l);
    }

    @Override public boolean key(KeyEvent e) { return false; }
    @Override public void focusFirst() { app.keepOn(true); squares[squares[1].item == null ? 1 : at].requestFocus(); }
    /** Nothing plays on while the app is in the background. */
    void rest(boolean on) { for (Square s : squares) if (s.engine != null) { if (on) s.engine.suspend(); else s.engine.wake(); } }
    void net(boolean moved) { for (Square s : squares) if (s.engine != null) s.engine.net(moved); }
    @Override public void closed() { for (Square s : squares) s.clear(); app.keepOn(false); }
}
