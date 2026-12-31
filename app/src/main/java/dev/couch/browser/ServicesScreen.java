package dev.couch.browser;

import android.annotation.SuppressLint;
import android.content.res.ColorStateList;
import android.view.View;
import android.widget.FrameLayout;
import android.widget.ImageView;
import android.widget.LinearLayout;

import java.util.ArrayList;
import java.util.List;

/** The TV services, with the faces of who sees each one. Only the admin has this page. */
@SuppressLint("ViewConstructor")
final class ServicesScreen extends Page {
    private final LinearLayout out;
    private final View add;

    ServicesScreen(MainActivity app) {
        super(app, "Settings");
        theme();
        clock.setVisibility(GONE);
        addView(ui.title("TV services", 60), ui.at(Ui.LEFT, 50, -2, -2));
        LayoutParams p = ui.at(0, 52, -2, 70);
        p.gravity = android.view.Gravity.END;
        p.rightMargin = ui.px(90);
        addView(add = ui.tool("Add another service", R.drawable.ic_plus, 70, Ui.CHOSEN, () -> app.go(new Sources(app))), p);
        menu(add);
        android.widget.ScrollView s = ui.scroller(80);
        Ui.clip(s);
        out = ui.column();
        out.setPadding(0, 0, 0, ui.px(80));
        s.addView(out);
        addView(s, ui.at(Ui.LEFT - 16, 180, 1690, -1));
        fill();
    }

    private void fill() {
        out.removeAllViews();
        List<Tv.Person> people = tv.people();
        for (TvDb.Service s : tv.services) if (!s.apart()) {
            Line l = new Line(app, 0);
            ImageView i = ui.icon(s.jellyfin() ? R.drawable.ic_play : s.folder() ? R.drawable.ic_folder : s.link() ? R.drawable.ic_link : R.drawable.ic_server, Ui.TEXT);
            l.addView(i, 0, Line.room(ui, 48));
            l.focus = on -> i.setImageTintList(ColorStateList.valueOf(on ? Ui.ON : Ui.TEXT));
            l.words(s.name, about(s), "");
            l.addView(faces(app, people, p -> tv.limits(p.id).sees(s)), ui.lp(-2, 60, 0, 0));
            Ui.Switch w = l.flip(!s.off);
            w.setLayoutParams(ui.lp(74, 42, 60, 0));
            l.press(() -> open(s, null), null);
            l.setTag(s.id);
            SettingsScreen.said(l, s.name, !s.off);
            out.addView(l, ui.lp(-1, 125, 0, out.getChildCount() == 0 ? 0 : 12));
        }
    }

    /** Those who see something, close together. */
    static LinearLayout faces(MainActivity app, List<Tv.Person> people, java.util.function.Predicate<Tv.Person> sees) {
        LinearLayout f = app.ui.line();
        for (Tv.Person p : people) if (sees.test(p)) {
            FrameLayout ring = new FrameLayout(app);
            ring.setBackground(app.ui.round(Ui.INK, 30));
            int e = app.ui.px(3);
            ring.setPadding(e, e, e, e);
            ring.addView(new Faces.Face(app, p.face, p.color), new FrameLayout.LayoutParams(-1, -1));
            f.addView(ring, app.ui.lp(60, 60, f.getChildCount() == 0 ? 0 : -18, 0));
        }
        return f;
    }

    private String about(TvDb.Service s) {
        if (s.off) return "Off";
        int[] n = tv.counts(s);
        String[] k = {"channels", "movies", "shows"};
        List<String> l = new ArrayList<>();
        for (int i = 0; i < 3; i++) if (n[i] > 0) l.add(Status.number(n[i]) + " " + (n[i] == 1 ? k[i].substring(0, k[i].length() - 1) : k[i]));
        return l.isEmpty() ? s.updated == 0 ? "No lists yet" : "Updated " + MainActivity.ago(s.updated) : String.join(", ", l);
    }

    private void open(TvDb.Service s, Tv.Person front) {
        List<SidePanel.Item> l = new ArrayList<>();
        l.add(new SidePanel.Item(s.off ? "Turn on" : "Turn off", s.off ? R.drawable.ic_check : R.drawable.ic_off, s.off ? null : "Its lists are kept", () -> {
            if (!tv.use(s, s.off)) { app.say("Turn on another one first", R.drawable.ic_alert, 3000); return; }
            app.dropEngine();
            refill();
        }));
        l.add(new SidePanel.Item("Update, name and login", R.drawable.ic_gear, null, () -> app.showSettings("TV services")));
        List<Tv.Person> people = tv.people();
        if (people.size() > 1) l.add(SidePanel.Item.head("Who sees it"));
        for (Tv.Person p : people) if (p.id != tv.admin()) {
            SidePanel.Item i = SidePanel.Item.check(p.name, null, tv.limits(p.id).sees(s), () -> PeopleScreen.service(app, p, s, () -> { refill(); open(s, p); }));
            if (front != null && front.id == p.id) i.front();
            l.add(i);
        }
        if (front == null) l.get(0).front();
        app.openPanel(s.name, about(s), l);
    }

    private void refill() {
        if (closed) return;
        View f = findFocus();
        Object had = f == null ? null : f.getTag();
        fill();
        View v = had == null ? null : out.findViewWithTag(had);
        if (v != null) v.requestFocus();
    }

    @Override void changed() { refill(); }
    @Override public void focusFirst() { if (out.getChildCount() > 0) out.getChildAt(0).requestFocus(); else add.requestFocus(); }
    @Override public void again() { refill(); }
}
