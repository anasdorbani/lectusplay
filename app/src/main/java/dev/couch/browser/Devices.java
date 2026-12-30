package dev.couch.browser;

import android.annotation.SuppressLint;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.os.SystemClock;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.TextView;

import java.util.ArrayList;
import java.util.List;

/** The part "Your devices" of the settings: who has joined, the code for one more, and what takes part. */
final class Devices {
    private static final String[] NAMES = {"Progress and history", "My list and favourites", "TV services and their passwords", "Settings"};
    private static final int[] ICONS = {R.drawable.ic_history, R.drawable.ic_heart, R.drawable.ic_server, R.drawable.ic_gear};

    private final SettingsScreen page;
    private final MainActivity app;
    private final Ui ui;
    private final Tv tv;
    private final Home home;
    private List<Home.Device> all = new ArrayList<>();
    private Home.Code code;
    private boolean digits, asking, coding;
    private long looked, tried;
    private String drawn = "";
    /** This TV becomes the home, or stops being it. What went wrong with that. Its address, looked up now and then. The row it is in. */
    private boolean turning;
    private String wrong = "", at;
    private long atLooked;
    private int row;

    Devices(SettingsScreen page) { this.page = page; app = page.app; ui = page.ui; tv = page.tv; home = tv.home; }

    void fill() {
        final boolean here = HomeHere.on(tv);
        drawn = state();
        if (!home.joined() && here) {
            here();
            if (!turning) page.row(R.drawable.ic_sync, "Connect this TV", "So that the others get what is here", "", () -> app.go(new JoinScreen(app, () -> app.showSettings("Your devices"))));
            return;
        }
        if (!home.joined()) {
            page.words(home.removed() ? "Another device took this TV out. What is here stays here." : "Keep your place, your lists and your services the same on every device. Nothing leaves your home.");
            page.row(R.drawable.ic_sync, "Connect your devices", "With LectusPlay Home, a small program on a computer at home", "", () -> app.go(new JoinScreen(app, () -> app.showSettings("Your devices"))));
            if (HomeHere.there(tv)) here();
            return;
        }
        if (home.here()) here();
        else { head(); if (home.web()) page.words("Open LectusPlay in any browser: " + home.page()); }
        for (Home.Ask a : home.asks()) page.row(icon(a.kind), "Let " + a.name + " in?", "It shows the number " + a.match, a.match, () -> HomeNews.ask(app, a));
        for (Home.Device d : all) device(d);
        if (!home.away()) card();                                   // nobody could join now
        tells();
        for (int i = 0; i < NAMES.length; i++) {
            final int n = i;
            Ui.Switch[] s = {null};
            Line l = page.row(ICONS[i], NAMES[i], null, "", () -> { boolean on = !home.on(n); home.on(n, on); s[0].set(on); SettingsScreen.said((View) s[0].getParent(), NAMES[n], on); });
            s[0] = l.flip(home.on(i));
            SettingsScreen.said(l, NAMES[i], home.on(i));
        }
        if (!home.here()) page.row(R.drawable.ic_remove, "Leave " + home.name(), "What is on this TV stays here", "", () -> {
            List<SidePanel.Item> l = new ArrayList<>();
            l.add(new SidePanel.Item("Leave", R.drawable.ic_remove, null, () -> { home.leave(); page.fill(); page.focusRow(0); }));
            l.add(new SidePanel.Item("Stay", R.drawable.ic_check, null, () -> { }).front());
            app.openPanel("Leave " + home.name() + "?", "This TV and your other devices then go their own ways", l);
        });
    }

    private void tells() {
        Ui.Switch[] s = {null};
        Line l = page.row(R.drawable.ic_bell, "Notifications", "When a device wants to join, or has joined", "", () -> { boolean on = !home.tells(); home.tells(on); s[0].set(on); SettingsScreen.said((View) s[0].getParent(), "Notifications", on); app.news().turned(); });
        ((LinearLayout.LayoutParams) l.getLayoutParams()).topMargin = ui.px(28);
        s[0] = l.flip(home.tells());
        SettingsScreen.said(l, "Notifications", home.tells());
    }

    /** "Use this TV as the home", for a TV that has not joined another one. */
    private void here() {
        final boolean on = HomeHere.on(tv);
        final String name = on && !turning ? "This TV is the home" : "Use this TV as the home";
        String sub = turning ? "One moment" : !wrong.isEmpty() ? wrong : !on ? "The others stay in step while it is plugged in" : HomeHere.up() ? at == null ? "No home network" : at : HomeHere.why().isEmpty() ? "Starting" : HomeHere.why();
        Line l = page.row(R.drawable.ic_tv, name, sub, "", () -> { if (!turning) turn(!on); });
        if (turning) SettingsScreen.turning(l.getChildAt(0));
        l.flip(on);
        SettingsScreen.said(l, name, on);
        row = page.out.indexOfChild(l);
        if (on && !turning && at != null) page.words("Open http://" + at + " on any device to get LectusPlay there, then sign in with your name and password.");
        Loading.every(l.right, this::look);
    }

    private void turn(boolean on) {
        if (!on) {
            List<SidePanel.Item> l = new ArrayList<>();
            l.add(new SidePanel.Item("Stop", R.drawable.ic_remove, null, () -> turned(() -> { home.unsettle(); return null; })));
            l.add(new SidePanel.Item("Go on", R.drawable.ic_check, null, () -> { }).front());
            app.openPanel("Stop being the home?", "Every device keeps what it has, but they no longer stay in step", l);
            return;
        }
        turned(() -> {
            return home.settle() == null ? null : () -> app.go(new JoinScreen(app, () -> app.showSettings("Your devices")));
        });
    }

    /** Draws the rows again, with the highlight on that switch, unless somebody has gone on to another part of the settings. */
    private void stay() {
        View f = page.findFocus();
        boolean mine = f == null || page.out.findFocus() != null || app.panel() != null;
        page.fill();
        if (mine) { page.focusRow(row); page.post(() -> { if (!page.closed && page.out.findFocus() == null && app.panel() == null) page.focusRow(row); }); }
    }

    /** Starting and ending take a moment, and must not hold up the app's other work. What comes back is where it goes on, if anywhere. */
    private void turned(Tv.Work<Runnable> w) {
        turning = true;
        wrong = "";
        stay();
        new Thread(() -> {
            Runnable r = null;
            String no = "";
            try { r = w.run(); } catch (Exception e) { Tv.log("this TV as the home", e); no = e instanceof Home.No ? e.getMessage() : home.trouble(); }
            final Runnable then = r;
            final String why = no;
            tv.main.post(() -> {
                turning = false;
                wrong = why;
                atLooked = 0;
                if (page.closed || app.screen() != page) return;
                stay();
                if (then != null) then.run();
            });
        }, "join").start();
    }

    private void head() {
        LinearLayout b = ui.line();
        b.setTag(SettingsScreen.PAIR);
        b.setPadding(ui.px(20), 0, 0, 0);
        b.addView(ui.icon(R.drawable.ic_server, Ui.TEXT), ui.lp(56, 56, 0, 0));
        LinearLayout w = ui.column();
        w.addView(ui.title(home.name(), 40));
        LinearLayout f = ui.line();
        Dot dot = new Dot(app);
        f.addView(dot, ui.lp(14, 14, 0, 0));
        TextView t = ui.text("", 26, 500, Ui.SOFT);
        t.setLineSpacing(0, 1.15f);
        f.addView(t, ui.lp(-2, -2, 14, 0));
        w.addView(f, ui.lp(-1, -2, 0, 12));
        LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(0, -2, 1);
        p.leftMargin = ui.px(26);
        p.rightMargin = ui.px(26);
        b.addView(w, p);
        LinearLayout go = ui.tool("Sync now", R.drawable.ic_reload, 72, Ui.GLASS, () -> { home.now(); looked = 0; });
        View.OnFocusChangeListener had = go.getOnFocusChangeListener();
        go.setOnFocusChangeListener((v, on) -> { had.onFocusChange(v, on); go.getChildAt(1).setVisibility(View.GONE); });
        b.addView(go, ui.lp(72, 72, 0, 0));
        page.out.addView(b, ui.lp(-1, 120, 0, 0));
        if (home.away() && Net.shut(app) && app.hasVpnApp()) page.row(R.drawable.ic_open, "Open the VPN app", null, "", app::openVpn);
        View turned = go.getChildAt(0);
        Loading.every(t, () -> {
            if (home.joined()) {
                String at = JoinScreen.shown(home.at());
                Loading.set(t, home.away() ? home.trouble() : home.busy() || home.same() == 0 ? at + ". Getting everything" : at + ". Up to date, " + lower(String.valueOf(MainActivity.ago(home.same()))));
                dot.tone(home.away() ? Dot.BAD : home.busy() || home.same() == 0 ? Dot.BUSY : Loading.GOOD);
                turned.setRotation(home.busy() ? (SystemClock.uptimeMillis() % 1200) * 0.3f : 0);
            }
            look();
        });
    }
    private static String lower(String s) { return s.isEmpty() ? s : s.substring(0, 1).toLowerCase(java.util.Locale.ROOT) + s.substring(1); }

    static int icon(String kind) { return "tv".equals(kind) ? R.drawable.ic_tv : "computer".equals(kind) ? R.drawable.ic_desktop : "browser".equals(kind) ? R.drawable.ic_globe : R.drawable.ic_phone; }

    private void device(Home.Device d) {
        boolean now = d.here || System.currentTimeMillis() - d.seen < 90000;
        Line l = page.row(icon(d.kind), d.name, d.here ? null : "Take it out", d.here ? "This TV" : now ? "Now" : String.valueOf(MainActivity.ago(d.seen)), () -> {
            if (d.here) return;
            List<SidePanel.Item> o = new ArrayList<>();
            o.add(new SidePanel.Item("Take out", R.drawable.ic_remove, null, () -> { drop(d); }));
            o.add(new SidePanel.Item("Keep", R.drawable.ic_check, null, () -> { }).front());
            app.openPanel("Take out " + d.name + "?", "It keeps what it has, and needs a new code to come back", o);
        });
        Dot dot = new Dot(app);
        dot.tone(now ? Loading.GOOD : Dot.IDLE);
        l.addView(dot, ui.lp(14, 14, 20, 0));
    }

    private void drop(Home.Device d) {
        tv.ask(() -> { home.letGo(d); return true; }, (ok, why) -> { if (ok == null) app.say(home.trouble(), R.drawable.ic_alert, 4000); looked = 0; });
    }

    /** The code for one more device. */
    private void card() {
        LinearLayout b = ui.line();
        b.setTag(SettingsScreen.PAIR);
        b.setBackground(ui.round(Ui.RAISED, 28));
        b.setPadding(ui.px(28), 0, ui.px(28), 0);
        LinearLayout w = ui.column();
        if (digits) {
            w.addView(ui.text("Type this on the new device", 28, 600, Ui.SOFT), ui.lp(-2, -2, 0, 0));
            w.addView(ui.title(code == null || code.digits.length() != 6 ? "\u2026" : code.digits.substring(0, 3) + " " + code.digits.substring(3), 116), ui.lp(-2, -2, 0, 14));
        } else {
            Qr.Code qr = new Qr.Code(app, ui);
            if (code != null && !code.link.isEmpty()) qr.show(code.link); else qr.setAlpha(0.12f);
            b.addView(qr, ui.lp(246, 246, 0, 0));
            w.addView(ui.text("Add a phone or tablet", 34, 700, Ui.TEXT), ui.lp(-2, -2, 0, 0));
            w.addView(ui.text("Point its camera here", 28, 500, Ui.SOFT), ui.lp(-2, -2, 0, 12));
        }
        w.addView(ui.pill(digits ? "Show the picture" : "Type a code", 64, 27, Ui.GLASS, Ui.TEXT, () -> { digits = !digits; refill(digits ? "Show the picture" : "Type a code"); }), ui.lp(-2, 64, 0, 24));
        b.addView(w, ui.lp(-2, -2, digits ? 12 : 40, 0));
        page.out.addView(b, ui.lp(-1, 302, 0, 24));
    }

    // ---------------------------------------------------------------- as long as it is on the screen

    /** All that the rows are made of. */
    private String state() {
        if (atLooked == 0 || SystemClock.elapsedRealtime() - atLooked > 5000) { at = HomeHere.address(tv); atLooked = SystemClock.elapsedRealtime(); }
        StringBuilder b = new StringBuilder().append(HomeHere.on(tv)).append(HomeHere.up()).append(HomeHere.why()).append(at).append(turning).append(wrong).append(home.joined()).append(home.web()).append(home.away()).append(code == null ? "" : code.digits);
        for (Home.Ask a : home.asks()) b.append('\n').append(a.id);
        for (Home.Device d : all) b.append('\n').append(d.id).append(d.name).append(d.here || System.currentTimeMillis() - d.seen < 90000 ? "now" : MainActivity.ago(d.seen));
        return b.toString();
    }

    private void look() {
        if (MainActivity.showing != app || page.closed || app.screen() != page) return;
        long now = SystemClock.elapsedRealtime();
        if (home.joined() && !home.away()) {
            if (!coding && (code == null || now > code.until) && now - tried > 3000) {
                coding = true;
                tried = now;
                tv.ask(home::code, (c, why) -> { coding = false; if (c != null) code = c; });
            }
            if (!asking && (looked == 0 || now - looked > 5000)) {
                asking = true;
                looked = now;
                tv.ask(home::devices, (l, why) -> {
                    asking = false;
                    if (l == null) return;
                    java.util.Set<String> had = new java.util.HashSet<>();
                    for (Home.Device d : all) had.add(d.id);
                    boolean more = false;
                    for (Home.Device d : l) if (!had.isEmpty() && !had.contains(d.id)) { more = true; if (!home.knowsWhoCame()) app.say(d.name + " has joined", R.drawable.ic_check, 4000); }
                    if (more) { code = null; tried = 0; }            // it is used up
                    all = l;
                });
            }
        }
        if (!drawn.equals(state()) && app.panel() == null) refill(null);      // a panel gives the highlight back to its row
    }

    /** Draws the rows again; the highlight stays on what it was on, also when rows came above it. */
    private void refill(String name) {
        View f = page.out.findFocus();
        String was = name != null ? name : f == null ? null : label(f);
        page.fill();
        if (was == null) return;
        for (View v : page.out.getFocusables(View.FOCUS_DOWN)) if (was.equals(label(v))) { v.requestFocus(); return; }
        if (was.contains("TV as the home") || was.contains("TV is the home")) page.focusRow(row);      // its words changed
    }
    private static String label(View v) { return v.getContentDescription() != null ? v.getContentDescription().toString() : v instanceof TextView ? ((TextView) v).getText().toString() : ""; }

    /** What the words beside it say, as a colour. */
    @SuppressLint("ViewConstructor")
    static final class Dot extends View {
        static final int BUSY = 0xFFFF9F43, BAD = 0xFFFF5C5C, IDLE = 0x59FFFFFF;
        private final Paint p = new Paint(Paint.ANTI_ALIAS_FLAG);
        Dot(MainActivity app) { super(app); p.setColor(IDLE); }
        void tone(int c) { if (p.getColor() != c) { p.setColor(c); invalidate(); } }
        @Override protected void onDraw(Canvas c) { c.drawCircle(getWidth() / 2f, getHeight() / 2f, Math.min(getWidth(), getHeight()) / 2f, p); }
    }
}
