package dev.couch.browser;

import android.annotation.SuppressLint;
import android.graphics.Bitmap;
import android.text.format.DateFormat;
import android.text.format.DateUtils;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import java.util.ArrayList;
import java.util.List;

/** What was watched and opened, kept apart for every site and every TV service. */
@SuppressLint("ViewConstructor")
final class HistoryScreen extends Page {
    static String place;
    private final LinearLayout places, list;
    private final TextView title;
    private final LinearLayout head;
    private final View find;
    private View firstPlace;

    HistoryScreen(MainActivity app) {
        super(app, "History");
        theme();
        addView(ui.title("History", 60), ui.at(Ui.LEFT, 50, -2, -2));
        find = ui.button("Search", R.drawable.ic_search, 76, Ui.GLASS, app::showSearch);      // only while there is no history
        menu(find);
        addView(find, ui.at(Ui.LEFT, 250, -2, 76));
        ScrollView s = ui.scroller(40);
        Ui.clip(s);
        places = ui.column();
        s.addView(places);
        addView(s, ui.at(Ui.LEFT, 148, 420, -1));
        head = ui.line();
        title = ui.title("", 48);
        Ui.oneLine(title);
        title.setMaxWidth(ui.px(700));
        LinearLayout top = ui.line();
        top.addView(title);
        top.addView(head, ui.lp(-2, 60, 16, 0));
        addView(top, ui.at(650, 50, -2, 60));
        ScrollView r = ui.scroller(80);
        Ui.clip(r);
        list = ui.column();
        list.setPadding(0, 0, 0, ui.px(80));
        r.addView(list);
        addView(r, ui.at(630, 172, 1194, -1));
        fill();
    }

    private void fill() {
        places.removeAllViews();
        firstPlace = null;
        List<TvDb.Watched> all = tv.db.recent(tv.who(), 400);
        List<String> names = new ArrayList<>();
        for (TvDb.Service s : tv.services) {
            int n = 0;
            for (TvDb.Watched w : all) if (w.key.startsWith(s.id + ":")) n++;
            if (n > 0) { names.add("tv:" + s.id); place("tv:" + s.id, s.name, n + " watched", null); }
        }
        if (!tv.me().kids) for (String h : app.store.hosts()) {
            Store.Page p = app.store.of(h).get(0);
            String name = app.brands.name(p.url);
            names.add(h);
            int n = app.store.of(h).size();
            place(h, name.isEmpty() ? h : name, n + (n == 1 ? " page" : " pages"), app.brands.icon(p.url));
        }
        if (place == null || !names.contains(place)) place = names.isEmpty() ? null : names.get(0);
        open(place);
    }

    private void place(String id, String name, String sub, Bitmap icon) {
        Line l = new Line(app, 0);
        l.mark(name, null, icon).words(name, sub, "");
        l.setTag(id);
        l.focus = on -> { if (on && !id.equals(place)) settle(180, () -> { if (l.isFocused()) open(id); }); };
        l.press(() -> { open(id); if (list.getChildCount() > 1) firstRow().requestFocus(); }, () -> clear(id, name));
        if (firstPlace == null) firstPlace = l;
        places.addView(l, ui.lp(-1, 100, 0, 8));
    }

    private View firstRow() { for (int i = 0; i < list.getChildCount(); i++) if (list.getChildAt(i).isFocusable()) return list.getChildAt(i); return find; }

    private void open(String id) {
        place = id;
        for (int i = 0; i < places.getChildCount(); i++) { View v = places.getChildAt(i); if (!v.isFocused()) v.setBackground(v.getTag().equals(id) ? ui.round(Ui.CHOSEN, 20) : null); }
        Ui.gone(find, id != null);
        list.removeAllViews();
        head.removeAllViews();
        if (id == null) {
            title.setText("Nothing here yet");
            TextView t = ui.text("What you watch and open shows up here.", 28, 500, Ui.SOFT);
            list.addView(t, ui.lp(900, -2, 20, 0));
            return;
        }
        String day = null;
        if (id.startsWith("tv:")) {
            TvDb.Service s = tv.service(Integer.parseInt(id.substring(3)));
            title.setText(s == null ? "" : s.name);
            back.show(null, true);
            ground(theme);
            int n = 0;
            for (TvDb.Watched w : tv.db.recent(tv.who(), 400)) {
                if (!w.key.startsWith(id.substring(3) + ":") || n++ > 100) continue;
                day = day(day, w.time);
                Line l = new Line(app, 0);
                l.picture(w.title, w.icon).words(w.title, state(w), Tv.clock(w.time));
                l.press(() -> app.resume(w), () -> app.watchedOptions(w, this::reopen));
                add(l);
            }
            heading(tv.on("keep:tv", true), () -> { tv.keep("keep:tv", !tv.on("keep:tv", true)); reopen(); }, () -> clear(id, title.getText().toString()));
        } else {
            List<Store.Page> l = app.store.of(id);
            if (l.isEmpty()) { fill(); return; }
            title.setText(name(id));
            back.show(null, true);
            ground(app.brands.tone(l.get(0).url));
            for (Store.Page p : l) {
                day = day(day, p.time);
                Line r = new Line(app, 0);
                r.picture(p.title, null).words(p.title, Store.host(p.url) + short_(p.url), Tv.clock(p.time));
                app.background(() -> { if (closed) return; Bitmap a = app.preview(p.url, 4), b = a != null ? a : app.brands.cover(p.url); if (b != null) r.post(() -> r.picture(b)); });
                r.press(() -> app.open(p.url), () -> app.historyOptions(p));
                add(r);
            }
            heading(app.store.keeps(id), () -> { app.store.keep(id, !app.store.keeps(id)); reopen(); }, () -> clear(id, name(id)));
        }
    }

    private String name(String host) { String n = app.brands.name("https://" + host + "/"); return n.isEmpty() ? host : n; }
    private static String short_(String url) { String p = android.net.Uri.parse(url).getPath(); return p == null || p.length() < 2 ? "" : p; }

    private void add(View l) { list.addView(l, ui.lp(-1, 124, 0, 6)); }

    private String day(String before, long t) {
        String d = DateUtils.isToday(t) ? "Today" : DateUtils.isToday(t + DateUtils.DAY_IN_MILLIS) ? "Yesterday" : DateFormat.format("EEEE, d MMMM", t).toString();
        if (!d.equals(before)) list.addView(ui.text(d, 26, 600, Ui.SOFT), ui.lp(-2, -2, 20, before == null ? 0 : 24));
        return d;
    }

    static String state(TvDb.Watched w) {
        String a = w.sub == null ? "" : w.sub;
        if (w.kind == Item.LIVE && w.len == 0) return "Live channel";
        String b = w.done ? "watched to the end" : w.pos > 30 ? "stopped at " + Tv.minutes(w.pos) : "";
        return a.isEmpty() ? b.isEmpty() ? "" : b.substring(0, 1).toUpperCase(java.util.Locale.ROOT) + b.substring(1) : b.isEmpty() ? a : a + ", " + b;
    }

    private void heading(boolean keeps, Runnable stop, Runnable clear) {
        View a = ui.tool(keeps ? "Stop keeping history" : "Keep history again", keeps ? R.drawable.ic_off : R.drawable.ic_history, 60, 0, stop), b = ui.tool("Clear", R.drawable.ic_trash, 60, 0, clear);
        menu(a);
        menu(b);
        head.addView(a, ui.lp(-2, 60, 0, 0));
        head.addView(b, ui.lp(-2, 60, 8, 0));
    }

    private void reopen() { fill(); View v = findViewWithTag(place); if (v != null) v.requestFocus(); else focusFirst(); }

    private void clear(String id, String name) {
        List<SidePanel.Item> l = new ArrayList<>();
        l.add(new SidePanel.Item("Keep it", R.drawable.ic_open, null, () -> { }));
        l.add(new SidePanel.Item("Clear", R.drawable.ic_remove, null, () -> {
            if (id.startsWith("tv:")) tv.db.unwatchAll(tv.who(), Integer.parseInt(id.substring(3)));
            else { for (Store.Page p : app.store.history) if (Store.host(p.url).equals(id)) app.forgetPicture(p.url); app.store.clear(id); }
            reopen();
        }));
        l.add(new SidePanel.Item("Clear all history", R.drawable.ic_remove, null, () -> {
            for (Store.Page p : app.store.history) app.forgetPicture(p.url);
            app.store.clearHistory();
            tv.db.unwatchAll(tv.who());
            tv.keep("searches:" + tv.who(), "");
            reopen();
        }));
        app.openPanel("Clear history of " + name + "?", "Saved titles and sites stay. Where you stopped is forgotten.", l);
    }

    @Override public void focusFirst() { View v = place == null ? null : findViewWithTag(place); (v != null ? v : find).requestFocus(); }
    @Override public void again() { fill(); }
}
