package dev.couch.browser;

import android.annotation.SuppressLint;
import android.view.KeyEvent;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import java.util.ArrayList;
import java.util.List;

/** Saved titles, favourite channels, and the lists the user made. */
@SuppressLint("ViewConstructor")
final class MyListScreen extends Page {
    private static String chosen = TvDb.MINE;
    private final LinearLayout out;
    private final TextView choice;
    private final View tool;
    private final ScrollView scroll;

    MyListScreen(MainActivity app) {
        super(app, "My list");
        theme();
        LinearLayout head = ui.line();
        LinearLayout words = YoursHead.words(app, this, "list");
        head.addView(words != null ? words : ui.title("My list", 44));
        // What Home has of music, photos and books may be known only now.
        tv.yours.look(() -> { if (!closed && app.screen() == this && !out().hasFocus()) app.showMyList(); });
        choice = ui.title("", 44);
        choice.setTextColor(Ui.DIM);
        head.addView(choice, ui.lp(-2, -2, 20, 0));
        tool = ui.tool("Lists", R.drawable.ic_layers, 60, 0, this::lists);
        menu(tool);
        head.addView(tool, ui.lp(-2, 60, 16, 0));
        addView(head, ui.at(Ui.LEFT, 44, -2, 60));
        scroll = ui.scroller(90);
        Ui.clip(scroll);
        out = ui.column();
        out.setPadding(0, ui.px(10), 0, ui.px(80));
        scroll.addView(out);
        addView(scroll, ui.at(0, 128, -1, -1));
        fill();
    }

    private LinearLayout out() { return out; }
    @Override void changed() { fill(); }

    private List<View> targets() { ArrayList<View> l = new ArrayList<>(); out.addFocusables(l, FOCUS_DOWN); return l; }

    private void fill() {
        int had = out.hasFocus() ? targets().indexOf(out.findFocus()) : -1;
        if (!chosen.equals(TvDb.MINE) && !chosen.equals(TvDb.FAV) && !tv.lists().contains(chosen)) chosen = TvDb.MINE;
        if (had >= 0) tool.requestFocus();
        show();
        List<View> l = targets();
        if (had >= 0 && !l.isEmpty()) l.get(Math.min(had, l.size() - 1)).requestFocus();
    }

    private void lists() {
        List<String> l = new ArrayList<>();
        l.add(TvDb.MINE);
        l.add(TvDb.FAV);
        l.addAll(tv.lists());
        List<SidePanel.Item> p = new ArrayList<>();
        for (String s : l) p.add(SidePanel.Item.check(name(s), null, s.equals(chosen), () -> { choose(s); focusFirst(); }));
        p.add(new SidePanel.Item("New list", R.drawable.ic_plus, null, () -> app.ask("Name the new list", "Date night", "", s -> { if (s.trim().isEmpty()) return; chosen = tv.addList(s); fill(); focusFirst(); app.say("Hold OK on any title, then choose Add to a list", R.drawable.ic_save, 5000); })));
        if (l.indexOf(chosen) > 1) p.add(new SidePanel.Item("Rename or delete", R.drawable.ic_pencil, chosen, () -> drop(chosen)));
        app.openPanel("Lists", null, p, false);
    }

    static String name(String list) { return list.equals(TvDb.MINE) ? "Everything saved" : list.equals(TvDb.FAV) ? "Channels" : list; }

    private void choose(String s) {
        if (s.equals(chosen)) return;
        chosen = s;
        show();
    }

    private void drop(String s) {
        List<SidePanel.Item> l = new ArrayList<>();
        l.add(new SidePanel.Item("Keep it", R.drawable.ic_open, null, () -> { }));
        l.add(new SidePanel.Item("Rename", R.drawable.ic_list, null, () -> app.ask("New name", s, s, v -> { if (!v.trim().isEmpty()) { chosen = tv.renameList(s, v); fill(); } })));
        l.add(new SidePanel.Item("Delete the list", R.drawable.ic_remove, null, () -> { tv.dropList(s); chosen = TvDb.MINE; fill(); focusFirst(); }));
        app.openPanel(s, "Deleting the list keeps its titles in your service.", l);
    }

    private void heading(String s) { out.addView(ui.text(s, 28, 600, Ui.TEXT), ui.lp(-1, -2, Ui.LEFT, out.getChildCount() == 0 ? 0 : 28)); }

    private void show() {
        choice.setText(chosen.equals(TvDb.MINE) ? "" : name(chosen));
        Ui.gone(choice, chosen.equals(TvDb.MINE));
        out.removeAllViews();
        scroll.scrollTo(0, 0);
        List<Item> titles = new ArrayList<>(), channels = new ArrayList<>();
        for (TvDb.Saved s : tv.db.saved(tv.who(), chosen)) {
            Item t = tv.catalog.head(tv.catalog.get(s.key));
            if (t != null && tv.ok(t)) (t.kind == Item.LIVE ? channels : titles).add(t);
        }
        if (chosen.equals(TvDb.MINE)) for (Item t : tv.favourites()) if (channels.size() < 6) channels.add(t);
        if (chosen.equals(TvDb.FAV)) java.util.Collections.reverse(channels);
        if (chosen.equals(TvDb.MINE)) news(titles);
        if (!titles.isEmpty()) { heading(chosen.equals(TvDb.MINE) ? "Saved" : name(chosen)); posters(titles); }
        if (!channels.isEmpty()) {
            heading("Channels");
            LinearLayout r = null;
            for (int i = 0; i < channels.size(); i++) {
                Item t = channels.get(i);
                if (i % 2 == 0) out.addView(r = ui.line(), ui.lp(-1, 116, Ui.LEFT - 20, 12));
                Line l = new Line(app, 0);
                l.channel(t.name, tv.db.more(t.id)[0]).words((t.num > 0 ? t.num + " " : "") + t.name, tv.onNow(t), "");
                l.press(() -> { Play p = Play.of(tv, t); p.around = channels; p.group = "Favourites"; app.watch(p, 0); }, () -> app.titleOptions(t));
                r.addView(l, ui.lp(824, 116, i % 2 == 0 ? 0 : 20, 0));
            }
        }
        if (chosen.equals(TvDb.MINE)) {
            List<Item> seen = new ArrayList<>();
            for (TvDb.Watched w : tv.db.recent(tv.who(), 60)) {
                Item t = w.kind == Item.LIVE ? null : tv.catalog.head(tv.catalog.get(w.parent == null || w.parent.isEmpty() ? w.key : w.parent));
                if (t != null && !seen.contains(t) && tv.ok(t) && seen.size() < 21) seen.add(t);
            }
            if (!seen.isEmpty()) { heading("Watched recently"); posters(seen); }
        }
        if (out.getChildCount() == 0) {
            TextView t = ui.text(!tv.ready ? "Loading\u2026" : chosen.equals(TvDb.FAV) ? "No favourite channels yet. Hold OK on one to add it." : !chosen.equals(TvDb.MINE) ? "This list is empty. Hold OK on a title to add it." : "Nothing saved yet. Hold OK on a title to save it.", 30, 500, Ui.SOFT);
            out.addView(t, ui.lp(1200, -2, Ui.LEFT, 20));
        }
        if (findFocus() == null && isAttachedToWindow()) focusFirst();
    }

    /** Saved shows with episodes that came after the last one watched. */
    private void news(List<Item> titles) {
        LinearLayout r = null;
        for (Item t : titles) {
            if (t.kind != Item.SERIES) continue;
            int all = tv.num("eps:" + t.key(), 0), seen = 0;
            TvDb.Watched last = null;
            for (TvDb.Watched w : tv.db.parts(tv.who(), t.key()).values()) { if (w.done) seen++; if (last == null || w.time > last.time) last = w; }
            int left = all - seen;
            if (last == null || left <= 0 && t.added * 1000L < last.time) continue;
            if (r == null) { heading("Shows to go on with"); out.addView(r = ui.line(), ui.lp(-1, 144, Ui.LEFT - 20, 12)); }
            if (r.getChildCount() == 3) break;
            Line l = new Line(app, 0);
            l.picture(t.name, tv.db.more(t.id)[0]).words(t.name, t.added * 1000L > last.time ? "New episodes" : left + (left == 1 ? " episode left" : " episodes left"), "").press(() -> app.openTitle(t), null);
            r.addView(l, ui.lp(542, 144, r.getChildCount() == 0 ? 0 : 21, 0));
        }
    }

    private void posters(List<Item> l) {
        for (int i = 0; i < l.size(); i += 7) {
            LinearLayout r = ui.line();
            for (Item t : l.subList(i, Math.min(l.size(), i + 7))) {
                Poster p = new Poster(app, 213, 317);
                p.set(t, tv.db.more(t.id)[0]);
                p.setOnClickListener(v -> app.openTitle(t));
                p.setTag(R.id.play, (Runnable) () -> app.playTitle(t));
                p.setOnLongClickListener(v -> { app.titleOptions(t); return true; });
                r.addView(p);
            }
            out.addView(r, ui.lp(-1, 341, Ui.LEFT - Poster.GAP, 10));
        }
    }

    @Override public boolean key(KeyEvent e) {
        View f = out.findFocus();
        boolean up = e.getKeyCode() == KeyEvent.KEYCODE_MENU && (f == null || !f.isLongClickable());
        if (!up) return false;
        if (e.getAction() == KeyEvent.ACTION_DOWN && e.getRepeatCount() == 0) lists();
        return true;
    }
    @Override public boolean back() { if (chosen.equals(TvDb.MINE)) return false; choose(TvDb.MINE); focusFirst(); return true; }
    @Override public void focusFirst() { List<View> l = targets(); (l.isEmpty() ? tool : l.get(0)).requestFocus(); }
    @Override public void again() { fill(); if (findFocus() == null) focusFirst(); }
}
