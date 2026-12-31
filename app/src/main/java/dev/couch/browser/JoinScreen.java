package dev.couch.browser;

import android.annotation.SuppressLint;
import android.view.Gravity;
import android.view.KeyEvent;
import android.view.View;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.TextView;

import java.io.IOException;
import java.util.ArrayList;

/**
 * Joins the other devices of this home: finds LectusPlay Home by itself, shows a code for the phone, and goes on when somebody has let this TV in.
 * `done` runs once people and lists are here; the services come after that.
 */
@SuppressLint("ViewConstructor")
final class JoinScreen extends Page {
    private final Home home = tv.home;
    private final Runnable done;
    private final FrameLayout box;
    /** Goes up with every page here: what answers a page that is gone is not listened to. */
    private int turn;
    private Home.Search search;
    private Home.Found at;
    private int asked;
    private View first;
    private Runnable up;
    private TextView[] boxes;
    private String typed;
    /** Name and password, beside the code for the phone. While they are there, nothing that happens to the code takes the page away. */
    private LoginForm form;
    private Qr.Code qr;
    private TextView by;
    private boolean lost;
    /** Who signed in with a password. */
    private String who;

    JoinScreen(MainActivity app, Runnable done) {
        super(app, null);
        theme();
        this.done = done;
        box = new FrameLayout(app);
        addView(box, new LayoutParams(-1, -1));
        look();
    }

    @Override public void closed() { super.closed(); turn++; if (form != null) form.close(); if (search != null) search.stop(); if (!home.joined()) home.stopAsking(); }
    @Override public void focusFirst() { if (form != null) form.focus(); else if (first != null) first.requestFocus(); else rest(); }
    @Override public boolean back() { if (up == null) return false; up.run(); return true; }
    @Override public boolean key(KeyEvent e) {
        int k = e.getKeyCode();
        if (boxes == null) return Start.mute(e);
        if (k < KeyEvent.KEYCODE_0 || k > KeyEvent.KEYCODE_9) return Start.mute(e);
        if (e.getAction() == KeyEvent.ACTION_DOWN && e.getRepeatCount() == 0) digit(k - KeyEvent.KEYCODE_0);
        return true;
    }

    /** Off the screen's thread, and not in the way of the app's own work: some of it waits for half a minute. */
    private <T> void work(Tv.Work<T> w, Tv.Then<T> then) {
        final int mine = turn;
        new Thread(() -> {
            T r = null;
            Exception x = null;
            try { r = w.run(); } catch (Exception e) { x = e; Tv.log("joining", e); }
            final T got = r;
            final Exception why = x;
            tv.main.post(() -> { if (mine == turn && !closed) then.on(got, why); });
        }, "join").start();
    }

    // ---------------------------------------------------------------- pages

    private void clear() {
        turn++;
        up = null;
        boxes = null;
        first = null;
        if (form != null) form.close();
        form = null;
        box.removeAllViews();
    }

    private LinearLayout page(String title, String words) {
        clear();
        back.tone(0);
        LinearLayout l = ui.column();
        TextView t = ui.title(title, 68);
        t.setLineSpacing(0, 1.05f);
        l.addView(t, ui.lp(-1, -2, 0, 0));
        if (words != null) l.addView(say(words), ui.lp(-1, -2, 0, 26));
        return l;
    }
    private TextView say(String s) { TextView t = ui.text(s, 30, 500, Ui.SOFT); t.setLineSpacing(0, 1.3f); return t; }
    private void put(LinearLayout l) { box.addView(l, new LayoutParams(ui.px(1100), -2, Gravity.CENTER)); }

    private LinearLayout ways(LinearLayout to, int top) { LinearLayout w = ui.line(); to.addView(w, ui.lp(-2, 76, 0, top)); return w; }
    private void way(LinearLayout w, String name, int icon, Runnable go) {
        View b = ui.button(name, icon, 76, Ui.GLASS, go);
        w.addView(b, ui.lp(-2, 76, w.getChildCount() == 0 ? 0 : 14, 0));
        if (first == null) first = b;
    }
    private void ready() { if (isAttachedToWindow()) focusFirst(); }

    private void look() {
        at = null;
        asked = 0;
        if (search != null) search.stop();
        if (HomeHere.on(app.tv)) { here(); return; }
        LinearLayout l = page("Looking for your devices", "LectusPlay Home keeps them together. It runs on a computer at home.");
        Ui.Bar bar = new Ui.Bar(app);
        l.addView(bar, ui.lp(760, 12, 0, 44));
        way(ways(l, 48), "Type its address", R.drawable.ic_keyboard, this::address);
        put(l);
        ready();
        final Home.Search s = search = home.search();
        final int mine = turn;
        Loading.every(bar, () -> {
            bar.part(Math.max(0.02f, s.part()));
            if (mine != turn || closed || !s.over) return;
            if (s.found.isEmpty()) none(); else if (s.found.size() == 1) take(s.found.get(0)); else several(s);
        });
    }

    /** Nothing to look for: the others join this one. It has to be let in itself when somebody took it out. */
    private void here() {
        if (!home.joined()) { wait("One moment"); work(home::itself, (f, why) -> { if (f != null) take(f); else wrong(why, this::look); }); return; }
        LinearLayout l = page("This TV is the home", "Your other devices join it. The code for them is in Settings, Your devices.");
        way(ways(l, 48), "Your devices", R.drawable.ic_sync, () -> app.showSettings("Your devices"));
        put(l);
        ready();
    }

    private void none() {
        boolean shut = Net.shut(app), alone = PhonePage.address() == null;
        LinearLayout l = page("LectusPlay Home was not found", shut ? Home.VPN : alone ? "This TV is not on a home network. Connect it to your Wi-Fi first." : "Is the computer it runs on switched on, and on the same network as this TV?");
        LinearLayout w = ways(l, 48);
        if (shut && app.hasVpnApp()) way(w, "Open the VPN app", R.drawable.ic_open, app::openVpn);
        way(w, "Search again", R.drawable.ic_reload, this::look);
        way(w, "Type its address", R.drawable.ic_keyboard, this::address);
        put(l);
        ready();
    }

    private void several(Home.Search s) {
        LinearLayout l = page("Which one is yours?", null);
        for (Home.Found f : new ArrayList<>(s.found)) {
            Line r = new Line(app, 0);
            r.words(f.name, null, shown(f.at)).press(() -> take(f), null);
            r.right.setTextColor(Ui.SOFT);
            r.icon(R.drawable.ic_server);
            l.addView(r, ui.lp(-1, 92, 0, first == null ? 36 : 4));
            if (first == null) first = r;
        }
        put(l);
        ready();
    }

    private String place(Home.Found f) { return HomeHere.on(app.tv) && f.at.equals(HomeHere.own(app.tv)) ? "This TV" : shown(f.at); }
    static String shown(String at) { return at.startsWith("https://") ? at.substring(8) : at.endsWith(":" + Home.PORT) ? at.substring(0, at.lastIndexOf(':')) : at; }

    private void address() {
        if (search != null) search.stop();
        if (form == null) turn++;                                   // what the search finds now must not come under the keyboard
        app.ask("Address of LectusPlay Home", "192.168.1.20", typed == null ? "" : typed, s -> {
            typed = s.trim();
            if (typed.isEmpty()) { if (form == null) look(); return; }
            wait("Asking " + typed);
            work(() -> home.look(typed), (f, why) -> { if (f != null) take(f); else wrong(why, this::address); });
        });
    }
    /** Back from typing without a word: the search begins again, since what it showed is over. */
    @Override public void again() { if (at == null && boxes == null && search != null && search.stopped && search.over) look(); }

    private void wait(String what) {
        LinearLayout l = page(what, null);
        View i = ui.icon(R.drawable.ic_sync, Ui.TEXT);
        l.addView(i, 0, ui.lp(84, 84, 0, 0));
        ((LinearLayout.LayoutParams) l.getChildAt(1).getLayoutParams()).topMargin = ui.px(34);
        SettingsScreen.turning(i);
        put(l);
        ready();
    }

    private void wrong(Exception why, Runnable again) {
        boolean shut = Net.shut(app);
        LinearLayout l = page("That did not work", why instanceof Home.No ? why.getMessage() : home.trouble());
        LinearLayout w = ways(l, 48);
        if (shut && app.hasVpnApp()) way(w, "Open the VPN app", R.drawable.ic_open, app::openVpn);
        way(w, "Try again", R.drawable.ic_reload, again);
        if (at != null && !home.joined()) way(w, "Type a code", R.drawable.ic_keyboard, this::code);
        put(l);
        ready();
    }

    // ---------------------------------------------------------------- being let in

    private void take(Home.Found f) {
        at = f;
        if (!f.fresh) { if (f.logins) sign(); else knock(); return; }
        if (HomeHere.on(app.tv) && f.at.equals(HomeHere.own(app.tv))) { account(); return; }
        // Nobody can let the first one in; and it is told what leaves this TV.
        LinearLayout l = page(f.name, "Found at " + shown(f.at) + ". This TV would be the first to join. Its people, lists, history and TV services with their passwords are then kept on that computer, and nowhere else.");
        LinearLayout w = ways(l, 48);
        way(w, "Join", R.drawable.ic_check, this::account);
        way(w, "Not now", R.drawable.ic_back, app::pop);
        put(l);
        ready();
    }

    // ---------------------------------------------------------------- the first account there

    /** From the password that is kept here. When there is none, it is chosen now. */
    private void account() {
        if (home.known()) { wait("Joining " + at.name); setUp(null); return; }
        final Tv tv = app.tv;
        LinearLayout l = page("Choose a password", "You sign in with it on your other devices.");
        l.addView(form = new LoginForm(app, tv.set("people", "").isEmpty() ? "" : name(tv.admin()), "Join", true, (n, p) -> {
            final LoginForm f = form;
            work(() -> { home.login(tv.admin(), n, p); return true; }, (ok, why) -> { if (why != null) f.wrong(why instanceof Home.No ? why.getMessage() : home.trouble()); else setUp(f); });
        }), ui.lp(620, -2, 0, 40));
        way(ways(l, 26), "Without an account", R.drawable.ic_next, () -> {
            wait("Joining " + at.name);
            work(() -> { home.join(at, ""); return true; }, (ok, why) -> {
                if (ok != null) meet();
                else if (why instanceof Home.No && ((Home.No) why).kind.equals("code")) { at.fresh = false; asked = 0; knock(); }      // somebody was faster
                else wrong(why, this::account);
            });
        });
        put(l);
        ready();
    }

    private void setUp(LoginForm f) {
        final boolean bare = app.tv.set("people", "").isEmpty() && app.tv.services.isEmpty();
        work(() -> home.setUp(at), (w, why) -> {
            if (w != null) { if (bare) who = w; meet(); return; }
            if (!at.fresh) { app.say(why.getMessage(), R.drawable.ic_info, 6000); take(at); return; }
            String no = why instanceof Home.No ? why.getMessage() : home.trouble();
            if (f != null) f.wrong(no); else wrong(why, this::account);
        });
    }

    // ---------------------------------------------------------------- name and password

    private void sign() {
        clear();
        back.tone(0);
        qr = new Qr.Code(app, ui);
        qr.setAlpha(0.12f);
        qr.setBackground(ui.round(0xFFFFFFFF, 48));
        box.addView(qr, ui.at(260, 203, 520, 520));
        box.addView(ui.title("Scan with your phone", 40), ui.at(260, 756, 600, -2));
        by = ui.text("", 27, 500, Ui.SOFT);
        by.setLineSpacing(0, 1.25f);
        box.addView(by, ui.at(260, 842, 600, -2));
        View line = new View(app);
        line.setBackgroundColor(Ui.alpha(Ui.TEXT, 0x26));
        box.addView(line, ui.at(910, 230, 2, 620));
        LinearLayout l = ui.column();
        l.addView(ui.title("Sign in", 68));
        Line h = new Line(app, 0);
        h.words(at.name, search != null && search.found.contains(at) ? "On this network" : place(at), "").press(this::places, null);
        h.icon(R.drawable.ic_server);
        h.addView(ui.icon(R.drawable.ic_down, Ui.SOFT), ui.lp(30, 30, 0, 0));
        h.setId(View.generateViewId());
        LinearLayout.LayoutParams wide = ui.lp(660, 100, 0, 24);
        wide.leftMargin = -ui.px(20);
        l.addView(h, wide);
        l.addView(form = new LoginForm(app, "", "Sign in", false, this::login), ui.lp(620, -2, 0, 26));
        box.addView(l, ui.at(1041, 180, 680, -2));
        ready();
        asked = 0;
        knock();
    }

    private void login(String name, String password) {
        final LoginForm f = form;
        work(() -> home.login(at, name, password), (w, why) -> {
            if (why != null) { f.wrong(why instanceof Home.No ? why.getMessage() : home.trouble()); return; }
            who = w;
            home.stopAsking();
            meet();
        });
    }

    /** The other ways in, and the other homes. */
    private void places() {
        java.util.List<SidePanel.Item> l = new ArrayList<>();
        if (search != null) for (Home.Found f : new ArrayList<>(search.found)) if (f != at) l.add(new SidePanel.Item(f.name, R.drawable.ic_server, shown(f.at), () -> take(f)));
        if (lost) l.add(new SidePanel.Item("New QR code", R.drawable.ic_qr, null, () -> { asked = 0; knock(); }));
        l.add(new SidePanel.Item("Type a code", R.drawable.ic_keyboard, null, this::code));
        l.add(new SidePanel.Item("Type its address", R.drawable.ic_link, null, this::address));
        l.add(new SidePanel.Item("Search again", R.drawable.ic_reload, null, this::look));
        app.openPanel(at.name, place(at), l);
    }

    /** The code for the phone is over; signing in goes on. */
    private void lose(String words) { lost = true; qr.setAlpha(0.12f); by.setText(words); }

    // ---------------------------------------------------------------- let in by somebody

    private void knock() {
        if (asked >= 3 && form != null) { lose("This code is over. OK on " + at.name + " makes a new one."); return; }
        if (asked++ >= 3) { over("Nobody let this TV in yet"); return; }       // Home takes no more than ten an hour
        if (asked == 1 && form == null) wait("Asking " + at.name);
        work(() -> { Home.Door d = home.knock(at); return d == null ? new Home.Door() : d; }, (d, why) -> {
            if (why != null && form != null) lose(why instanceof Home.No ? why.getMessage() : home.trouble());
            else if (why != null) { if (why instanceof Http.Refused && ((Http.Refused) why).code == 404) code(); else wrong(why, () -> { asked = 0; knock(); }); }
            else if (d.ask == null) { at.fresh = true; take(at); }
            else if (form != null) { lost = false; qr.show(d.link); qr.setAlpha(1); by.setText("Nothing to type. Your phone shows " + d.match + " too."); listen(d); }
            else door(d);
        });
    }

    private void door(Home.Door d) {
        clear();
        back.tone(Ui.HI);
        Qr.Code qr = new Qr.Code(app, ui);
        qr.show(d.link);
        box.addView(qr, ui.at(246, 300, 480, 480));
        LinearLayout l = ui.column();
        l.addView(ui.title("Scan with your phone", 76));
        l.addView(say("Or press \u201cLet it in\u201d on any device\nwhere LectusPlay is open"), ui.lp(-1, -2, 0, 40));
        LinearLayout n = ui.line();
        n.addView(ui.title(d.match, 92));
        n.addView(ui.text("This number shows there too", 27, 500, Ui.SOFT), ui.lp(-2, -2, 30, 0));
        l.addView(n, ui.lp(-1, -2, 0, 52));
        way(ways(l, 56), "Type a code", R.drawable.ic_keyboard, this::code);
        LayoutParams p = new LayoutParams(ui.px(960), -2, Gravity.CENTER_VERTICAL);
        p.leftMargin = ui.px(870);
        box.addView(l, p);
        ready();
        listen(d);
    }

    private void listen(Home.Door d) {
        work(() -> home.answer(at, d), (s, why) -> {
            if (why != null) { if (++misses < 4) postDelayed(new Again(d), 2000); else if (form != null) lose(home.trouble()); else wrong(why, () -> { asked = misses = 0; knock(); }); return; }
            misses = 0;
            if (s.equals("yes")) meet();
            else if (s.equals("no")) { if (form != null) lose("This TV was not let in."); else over("This TV was not let in"); }
            else if (s.equals("old") || android.os.SystemClock.elapsedRealtime() > d.until) knock();
            else listen(d);
        });
    }
    private int misses;
    private final class Again implements Runnable {
        private final Home.Door d;
        private final int mine = turn;
        Again(Home.Door d) { this.d = d; }
        @Override public void run() { if (mine == turn && !closed) listen(d); }
    }

    private void over(String what) {
        LinearLayout l = page(what, null);
        LinearLayout w = ways(l, 48);
        way(w, "Ask again", R.drawable.ic_reload, () -> { asked = 0; knock(); });
        way(w, "Type a code", R.drawable.ic_keyboard, this::code);
        put(l);
        ready();
    }

    // ---------------------------------------------------------------- six digits

    private void code() { code("On a device that has joined, open Settings, Your devices, Type a code."); }
    private void code(String words) {
        home.stopAsking();
        LinearLayout l = page("Type the code", words);
        l.setGravity(Gravity.CENTER_HORIZONTAL);
        for (int i = 0; i < 2; i++) ((TextView) l.getChildAt(i)).setGravity(Gravity.CENTER_HORIZONTAL);
        typed = null;
        digits = "";
        TextView[] b = new TextView[6];
        LinearLayout row = ui.line();
        for (int i = 0; i < 6; i++) {
            b[i] = ui.title("", 60);
            b[i].setGravity(Gravity.CENTER);
            b[i].setBackground(ui.round(Ui.GLASS, 18));
            row.addView(b[i], ui.lp(88, 108, i == 0 ? 0 : i == 3 ? 40 : 14, 0));
        }
        l.addView(row, ui.lp(-2, 108, 0, 44));
        for (int r = 0; r < 2; r++) {
            LinearLayout k = ui.line();
            for (int i = 1; i <= 5; i++) { final int d = (r * 5 + i) % 10; View t = pad("" + d, () -> digit(d)); k.addView(t, ui.lp(124, 96, i == 1 ? 0 : 14, 0)); if (first == null) first = t; }
            if (r == 1) k.addView(pad("", () -> { if (!digits.isEmpty()) digits = digits.substring(0, digits.length() - 1); paint(); }), ui.lp(124, 96, 14, 0));
            else { View gap = new View(app); k.addView(gap, ui.lp(124, 96, 14, 0)); }
            Ui.closeEnds(k);
            l.addView(k, ui.lp(-2, 96, 0, r == 0 ? 44 : 14));
        }
        boxes = b;
        up = () -> { asked = 0; take(at); };
        put(l);
        ready();
    }
    private String digits = "";

    private View pad(String name, Runnable go) {
        TextView t = ui.text(name, 38, 700, Ui.TEXT);
        t.setGravity(Gravity.CENTER);
        Ui.press(t);
        if (name.isEmpty()) { t.setContentDescription("Delete"); ui.lead(t, R.drawable.ic_back, 36, 0, Ui.TEXT); t.setGravity(Gravity.CENTER_VERTICAL); t.setPadding(ui.px(44), 0, 0, 0); }
        t.setBackground(ui.round(Ui.GLASS, 20));
        t.setOnFocusChangeListener((v, on) -> { t.setBackground(ui.round(on ? Ui.HI : Ui.GLASS, 20)); t.setTextColor(on ? Ui.ON : Ui.TEXT); Ui.leadTone(t, on ? Ui.ON : Ui.TEXT); });
        t.setOnClickListener(v -> go.run());
        return t;
    }
    private void paint() { for (int i = 0; i < 6; i++) boxes[i].setText(i < digits.length() ? digits.substring(i, i + 1) : ""); }
    private void digit(int d) {
        if (digits.length() >= 6) return;
        digits += d;
        paint();
        if (digits.length() == 6) { final int mine = turn; postDelayed(() -> { if (mine == turn && !closed) join(digits); }, 200); }
    }

    private void join(String code) {
        wait("Joining " + at.name);
        // One that is new again takes any code: there it is about the first account, like on every other way in.
        work(() -> { Home.Found f = home.look(at.at); if (!f.fresh) home.join(at, code); return f; }, (f, why) -> {
            if (f != null && f.fresh) take(f);
            else if (f != null) meet();
            else if (why instanceof Home.No && ((Home.No) why).kind.equals("code")) code(why.getMessage());
            else wrong(why, this::code);
        });
    }

    private void meet() {
        wait("Getting everything from your other devices");
        work(() -> { home.meet(); return true; }, (ok, why) -> {
            if (ok == null) { wrong(why, this::meet); return; }
            Tv.Person p = null;
            for (Tv.Person x : tv.people()) if (who != null && who.equals("" + x.id)) p = x;
            if (p != null && !tv.set("people", "").isEmpty()) { Start.in(app, p); return; }
            app.say("This TV has joined " + home.name(), R.drawable.ic_check, 4000);
            done.run();
        });
    }
    private String name(int id) { for (Tv.Person p : tv.people()) if (p.id == id) return p.name; return ""; }
}
