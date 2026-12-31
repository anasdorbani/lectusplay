package dev.couch.browser;

import android.annotation.SuppressLint;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.widget.FrameLayout;
import android.widget.LinearLayout;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.TreeSet;
import java.util.function.Consumer;

/** Everybody, and what the admin allows the one who is highlighted. Only the admin has this page. */
@SuppressLint("ViewConstructor")
final class PeopleScreen extends Page {
    private final LinearLayout left, right;
    private int at;
    private List<TvDb.Cat> cats;
    /** Who can sign in on other devices, as Home says; null until it has. */
    private java.util.Map<Integer, String> logins;

    PeopleScreen(MainActivity app, Tv.Person who) {
        super(app, "Settings");
        theme();
        at = who == null ? tv.who() : who.id;
        addView(ui.title("People", 60), ui.at(Ui.LEFT, 50, -2, -2));
        left = ui.column();
        android.widget.ScrollView all = ui.scroller(120);
        all.setClipChildren(true);
        all.addView(left);
        addView(all, ui.at(Ui.LEFT - 28, 170, 600, 1080 - 170));
        right = ui.column();
        addView(right, ui.at(830, 140, 1000, -2));
        fill();
        tv.ask(() -> tv.db.cats(), (l, why) -> { cats = l; if (l != null && !closed) again(); });
        logins();
    }

    private void logins() { tv.ask(() -> tv.home.logins(), (m, why) -> { logins = m; if (m != null && !closed && app.screen() == this) refill(); }); }

    private Tv.Person person() { List<Tv.Person> l = tv.people(); for (Tv.Person p : l) if (p.id == at) return p; at = l.get(0).id; return l.get(0); }

    // ---------------------------------------------------------------- everybody

    private void fill() { person(); people(); card(); }

    private void people() {
        left.removeAllViews();
        for (Tv.Person p : tv.people()) {
            Line l = new Line(app, 0);
            l.addView(new Faces.Face(app, p.face, p.color), 0, Line.room(ui, 69));
            l.words(p.name, tv.admin(p.id) ? "Admin" : brief(tv.limits(p.id)), "");
            l.setTag(p.id);
            l.focus = on -> { if (!on && p.id == at) l.setBackground(ui.round(Ui.CHOSEN, 20)); if (on && p.id != at) settle(120, () -> { if (l.isFocused()) { at = p.id; paint(); card(); } }); };
            l.press(() -> { at = p.id; paint(); card(); first(); }, null);
            left.addView(l, ui.lp(-1, 105, 0, left.getChildCount() == 0 ? 0 : 6));
        }
        Line add = new Line(app, 0);
        FrameLayout f = new FrameLayout(app);
        android.graphics.drawable.GradientDrawable ring = ui.round(0, 35);
        ring.setStroke(ui.px(2), Ui.alpha(Ui.TEXT, 0x40));
        f.setBackground(ring);
        f.addView(ui.icon(R.drawable.ic_plus, Ui.TEXT), new FrameLayout.LayoutParams(ui.px(28), ui.px(28), Gravity.CENTER));
        add.addView(f, 0, Line.room(ui, 69));
        add.words("Add", null, "");
        add.press(() -> app.go(new PersonScreen(app, null, p -> at = p.id)), null);
        left.addView(add, ui.lp(-1, 105, 0, 6));
        menu(left.getChildAt(0));
        paint();
    }

    private Line chosen() { View v = left.findViewWithTag(at); return (Line) (v == null ? left.getChildAt(0) : v); }
    private void paint() { for (int i = 0; i < left.getChildCount(); i++) { View v = left.getChildAt(i); if (!v.isFocused()) v.setBackground(ui.round(v == chosen() ? Ui.CHOSEN : 0, 20)); } }

    /** In a few words. */
    private String brief(Limits l) {
        if (!l.any()) return "Everything";
        List<String> w = new ArrayList<>();
        if (l.services != null) w.add(services(l));
        if (l.age >= 0) w.add(w.isEmpty() ? Limits.age(l.age) : l.age == 0 ? "for everybody" : "up to " + l.age);
        if (l.minutes > 0) w.add(Limits.span(l.minutes) + " a day"); else if (l.until >= 0) w.add("until " + Limits.clock(l.until));
        if (w.isEmpty()) w.add(l.groups.isEmpty() ? "Everything" : "Chosen groups");
        String s = String.join(", ", w);
        return s.substring(0, 1).toUpperCase(java.util.Locale.ROOT) + s.substring(1);
    }
    private String services(Limits l) {
        if (l.services == null) return "All";
        List<String> n = new ArrayList<>();
        for (TvDb.Service s : tv.services) if (l.sees(s)) n.add(s.name);
        return n.isEmpty() ? "None" : n.size() > 2 ? n.size() + " of " + tv.services.size() : String.join(", ", n);
    }

    // ---------------------------------------------------------------- one of them

    private void card() {
        final Tv.Person p = person();
        final boolean boss = tv.admin(p.id);
        right.removeAllViews();
        LinearLayout h = ui.line();
        h.setPadding(ui.px(24), 0, ui.px(24), 0);
        h.addView(new Faces.Face(app, p.face, p.color), ui.lp(126, 126, 0, 0));
        android.widget.TextView n = ui.title(p.name, 48);
        Ui.oneLine(n);
        LinearLayout.LayoutParams wide = new LinearLayout.LayoutParams(0, -2, 1);
        wide.leftMargin = ui.px(30);
        h.addView(n, wide);
        if (!boss) h.addView(tool("See it as " + p.name, R.drawable.ic_eye, () -> app.seeAs(p)));
        h.addView(tool("Name and picture", R.drawable.ic_pencil, () -> app.go(new PersonScreen(app, p, x -> { }))));
        if (!boss) {
            h.addView(tool("Make admin", R.drawable.ic_key, () -> { if (tv.home.joined()) right(p, true); else hand(p); }));
            h.addView(tool("Remove", R.drawable.ic_trash, () -> remove(p)));
        } else if (tv.home.joined() && tv.admins().size() > 1) h.addView(tool("Take admin away", R.drawable.ic_key, () -> right(p, false)));
        right.addView(h, ui.lp(-1, 126, 0, 0));
        final Limits l = tv.limits(p.id);
        if (!boss) {
            row(R.drawable.ic_server, "TV services", services(l), () -> chooseServices(p));
            row(R.drawable.ic_list, "What " + p.name + " sees", groups(l), () -> app.go(new PickScreen(app, p)));
            row(R.drawable.ic_user, "Age", Limits.age(l.age), () -> chooseAge(p));
            row(R.drawable.ic_timer, "Time", l.time(), () -> chooseTime(p));
        }
        row(R.drawable.ic_padlock, "PIN to come in", tv.hasPin(p.id) ? "On" : "Off", () -> pin(p));
        { final String had = logins == null || logins.get(p.id) == null ? "" : logins.get(p.id); row(R.drawable.ic_key, "Password", logins == null ? "" : had.isEmpty() ? "Not set" : "Set", () -> app.askAdmin("Only the admin changes this.", () -> app.go(new LoginScreen(app, p.id, p.name, had, x -> { if (logins == null) logins = new java.util.HashMap<>(); if (x == null) logins.remove(p.id); else logins.put(p.id, x); app.pop(); })))); }
        if (!boss) {
            flip(R.drawable.ic_record, "Recording", l.record, x -> x.record = !x.record);
            flip(R.drawable.ic_gear, "May change settings", l.settings, x -> x.settings = !x.settings);
        }
    }

    private String groups(Limits l) {
        if (l.groups.isEmpty() && !l.young()) return "Everything";
        if (cats == null) return "";
        int all = 0, some = 0;
        for (TvDb.Cat c : cats) { TvDb.Service s = tv.service(c.service); if (s == null || s.off || c.hidden || !l.sees(s) || c.adult && !tv.db.open.yes()) continue; all++; if (l.sees(s, c)) some++; }
        return some == all ? "Everything" : some + " of " + all + " groups";
    }

    private View tool(String name, int icon, Runnable go) {
        LinearLayout t = ui.tool(name, icon, 69, Ui.GLASS, go);
        t.setLayoutParams(ui.lp(-2, 69, 24, 0));
        return t;
    }
    private Line row(int icon, String name, String value, Runnable go) {
        Line l = new Line(app, 0);
        l.words(name, "", value).press(go, null);
        l.icon(icon);
        right.addView(l.hint(), ui.lp(-1, 96, 0, right.getChildCount() == 1 ? 18 : 2));
        return l;
    }
    private void flip(int icon, String name, boolean on, Consumer<Limits> change) {
        final Tv.Person p = person();
        Line l = row(icon, name, "", () -> set(p, change));
        l.flip(on);
        SettingsScreen.said(l, name, on);
    }
    private void first() { for (int i = 1; i < right.getChildCount(); i++) { right.getChildAt(i).requestFocus(); return; } }

    @Override public View focusSearch(View from, int way) {
        View to = super.focusSearch(from, way);
        if (way == FOCUS_LEFT && inside(from, right) && (to == null || !inside(to, right))) return chosen();
        if (way == FOCUS_RIGHT && inside(from, left)) { if (from.getTag() instanceof Integer && (int) from.getTag() != at) { at = (int) from.getTag(); paint(); card(); } return from.getTag() == null ? from : right.getChildAt(1); }
        return to;
    }
    private static boolean inside(View v, View in) { for (Object p = v; p instanceof View; p = ((View) p).getParent()) if (p == in) return true; return false; }

    // ---------------------------------------------------------------- changing it

    private void set(Tv.Person p, Consumer<Limits> change) { set(app, p, change, this::refill); }

    /** The first limit asks for the admin's PIN: without one everybody could come in as the admin. */
    static void set(MainActivity app, Tv.Person p, Consumer<Limits> change, Runnable then) {
        Limits l = app.tv.limits(p.id);
        change.accept(l);
        Runnable save = () -> { l.save(app.tv, p.id); then.run(); };
        if (l.any() && !app.tv.hasPin()) app.go(new SmallScreens.Pin(app, true, d -> { app.tv.pin(d); save.run(); }).asks("Choose your PIN", "Four digits. Without it, everybody could come in as you and change this.")); else save.run();
    }

    /** With the highlight where it was, or where it goes back to when a panel or another page is over this one. */
    private void refill() {
        if (closed) return;
        View on = findFocus(), before = app.before(), was = on != null ? on : isAttachedToWindow() ? before : (View) getTag(R.id.stay);
        int row = place(right, was), list = place(left, was), tool = row == 0 ? place((ViewGroup) right.getChildAt(0), was) : 0;
        Object who = list < 0 ? null : left.getChildAt(list).getTag();
        fill();
        View now = null;
        if (row == 0) { LinearLayout h = (LinearLayout) right.getChildAt(0); now = h.getChildAt(Math.min(tool, h.getChildCount() - 1)); }
        else if (row > 0) now = right.getChildAt(Math.min(row, right.getChildCount() - 1));
        else if (list >= 0) now = who == null ? left.getChildAt(left.getChildCount() - 1) : chosen();
        if (now == null) return;
        if (on != null) now.requestFocus(); else if (isAttachedToWindow()) app.before(now); else setTag(R.id.stay, now);
    }
    /** Which child of `in` is this view or has it inside, or -1. */
    private static int place(ViewGroup in, View v) {
        while (v != null && v.getParent() != in) v = v.getParent() instanceof View ? (View) v.getParent() : null;
        return v == null ? -1 : in.indexOfChild(v);
    }

    private void chooseServices(Tv.Person p) { chooseServices(p, null); }
    private void chooseServices(Tv.Person p, TvDb.Service front) {
        Limits now = tv.limits(p.id);
        List<SidePanel.Item> l = new ArrayList<>();
        for (TvDb.Service s : tv.services) {
            boolean on = now.sees(s);
            SidePanel.Item i = SidePanel.Item.check(s.name, s.off ? "Off" : null, on, () -> service(app, p, s, () -> { refill(); chooseServices(p, s); }));
            if (front != null && front.id == s.id) i.front();
            l.add(i);
        }
        app.openPanel("TV services", now.services == null ? "All of them, and those added later" : "Only the ones with a tick", l);
    }
    /** Gives a service to somebody, or takes it away. All of them again means those to come, too. */
    static void service(MainActivity app, Tv.Person p, TvDb.Service s, Runnable then) {
        final Tv tv = app.tv;
        final TreeSet<String> n = new TreeSet<>(), all = new TreeSet<>();
        Limits now = tv.limits(p.id);
        for (TvDb.Service x : tv.services) { all.add(Limits.sid(x)); if (now.sees(x) != (x.id == s.id)) n.add(Limits.sid(x)); }
        if (n.isEmpty()) { app.say("Give " + p.name + " another one first", R.drawable.ic_alert, 3000); then.run(); return; }
        set(app, p, l -> l.services = n.containsAll(all) ? null : n, then);
    }

    private void chooseAge(Tv.Person p) {
        tv.ask(() -> tv.db.unrated(), (n, why) -> {
            if (closed || app.screen() != this) return;
            Limits now = tv.limits(p.id);
            List<SidePanel.Item> l = new ArrayList<>();
            l.add(SidePanel.Item.check("Any", null, now.age < 0, () -> set(p, x -> { x.age = -1; x.unrated = true; })));
            for (int a : Limits.AGES) l.add(SidePanel.Item.check(Limits.age(a), null, now.age == a, () -> set(p, x -> x.age = a)));
            if (now.age >= 0) {
                l.add(SidePanel.Item.head("Titles of unknown age"));
                l.add(SidePanel.Item.check("Show them", null, now.unrated, () -> set(p, x -> x.unrated = !x.unrated)));
            }
            app.openPanel("Age", n == null || n[1] == 0 || n[0] == 0 ? null : "The age is not known for " + Status.number(n[0]) + " of your " + Status.number(n[1]) + " movies and shows.", l);
        });
    }

    private static final int[] MINUTES = {0, 30, 60, 90, 120, 180, 240}, UNTIL = {-1, 18 * 60, 19 * 60, 19 * 60 + 30, 20 * 60, 20 * 60 + 30, 21 * 60, 22 * 60, 23 * 60};
    /** With the one that was chosen elsewhere, when it is not among them. */
    private static int[] with(int[] l, int n) { for (int x : l) if (x == n) return l; int[] m = Arrays.copyOf(l, l.length + 1); m[l.length] = n; Arrays.sort(m); return m; }
    private void chooseTime(Tv.Person p) {
        Limits now = tv.limits(p.id);
        int[] m = with(MINUTES, now.minutes), u = with(UNTIL, now.until);
        String[] a = new String[m.length], b = new String[u.length];
        int i = 0, j = 0;
        for (int k = 0; k < m.length; k++) { a[k] = m[k] == 0 ? "No limit" : Limits.span(m[k]); if (m[k] == now.minutes) i = k; }
        for (int k = 0; k < u.length; k++) { b[k] = u[k] < 0 ? "No end" : Limits.clock(u[k]); if (u[k] == now.until) j = k; }
        List<SidePanel.Item> l = new ArrayList<>();
        l.add(SidePanel.Item.chips("A day", a, i, k -> set(p, x -> x.minutes = m[k])));
        l.add(SidePanel.Item.chips("Until", b, j, k -> set(p, x -> x.until = u[k])));
        app.openPanel("Time", "Today: " + Limits.span(Limits.used(tv, p.id, System.currentTimeMillis())) + ". A new day begins at 6:00.", l);
    }

    private void pin(Tv.Person p) {
        final boolean boss = tv.admin(p.id);
        final Runnable make = () -> app.go(new SmallScreens.Pin(app, true, d -> { tv.pin(p.id, d); refill(); }).asks(boss ? "Choose your PIN" : "A PIN for " + p.name, boss ? "Four digits. It guards what only you decide." : "Four digits. They are asked each time " + p.name + " comes in."));
        if (!tv.hasPin(p.id)) { make.run(); return; }
        List<SidePanel.Item> l = new ArrayList<>();
        l.add(new SidePanel.Item("Change it", R.drawable.ic_lock, null, () -> { if (boss) app.askPin(make); else make.run(); }));
        l.add(new SidePanel.Item("Remove it", R.drawable.ic_trash, null, () -> { Runnable off = () -> { tv.pin(p.id, null); if (boss && tv.on("adult", false)) { tv.keep("adult", false); tv.limited(); } refill(); }; if (boss) app.askPin(off); else off.run(); }));
        app.openPanel("PIN", boss && Limits.anybody(tv) ? "Without it, everybody can come in as you." : null, l);
    }

    /** At a Home several people can be admin. Home itself keeps the last one. */
    private void right(Tv.Person p, boolean on) {
        List<SidePanel.Item> l = new ArrayList<>();
        l.add(new SidePanel.Item(on ? "Not now" : "Keep it", R.drawable.ic_open, null, () -> { }));
        l.add(new SidePanel.Item(on ? "Make " + p.name + " an admin" : "Take it away", R.drawable.ic_key, null, () -> app.askAdmin(on ? "It lets " + p.name + " change everything here." : "It takes the right from " + p.name + ".", () ->
            tv.ask(() -> { tv.home.admin("PUT", "/v1/admins/" + p.id, new org.json.JSONObject().put("admin", on)); return true; }, (ok, why) -> {
                if (why instanceof Http.Refused && ((Http.Refused) why).code == 404 && on) { hand(p); return; }      // a Home from before there could be several
                app.say(why == null ? on ? p.name + " is an admin now" : p.name + " is no longer an admin" : Home.says(why), why == null ? R.drawable.ic_check : R.drawable.ic_info, 4000);
                if (why == null) tv.home.now();
            }))));
        app.openPanel(on ? "Make " + p.name + " an admin, too?" : "Take the right from " + p.name + "?", on ? "They may then change services, people and Home itself, like you." + (tv.hasPin(p.id) ? "" : " Without a PIN anybody here can come in as " + p.name + ".") : p.name + " keeps everything of their own, and changes nothing here any more.", l);
    }

    private void hand(Tv.Person p) {
        List<SidePanel.Item> l = new ArrayList<>();
        l.add(new SidePanel.Item("Keep it", R.drawable.ic_open, null, () -> { }));
        l.add(new SidePanel.Item("Make " + p.name + " the admin", R.drawable.ic_key, null, () -> app.askAdmin("It hands everything over to " + p.name + ".", () -> {
            Runnable go = () -> { tv.admin(p); app.showHome(); app.say(p.name + " is the admin now", R.drawable.ic_check, 4000); };
            if (tv.hasPin() && !tv.hasPin(p.id)) app.go(new SmallScreens.Pin(app, true, d -> { tv.pin(p.id, d); go.run(); }).asks("A PIN for " + p.name, "Four digits. They guard what only the admin decides.")); else go.run();
        })));
        app.openPanel("Make " + p.name + " the admin?", "They look after the TV services and what everybody sees, and you no longer do.", l);
    }

    private void remove(Tv.Person p) {
        List<SidePanel.Item> l = new ArrayList<>();
        l.add(new SidePanel.Item("Keep", R.drawable.ic_open, null, () -> { }));
        l.add(new SidePanel.Item("Remove", R.drawable.ic_trash, null, () -> { tv.remove(p); at = tv.admin(); fill(); chosen().requestFocus(); }));
        app.openPanel("Remove " + p.name + "?", "Their lists and what they watched go too.", l);
    }

    // ---------------------------------------------------------------- the rest of a page

    @Override void changed() { refill(); }
    @Override public void focusFirst() { chosen().requestFocus(); }
    @Override public void again() { refill(); logins(); }
}
