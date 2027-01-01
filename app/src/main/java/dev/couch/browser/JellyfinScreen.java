package dev.couch.browser;

import android.annotation.SuppressLint;
import android.content.Context;
import android.graphics.drawable.GradientDrawable;
import android.text.InputType;
import android.view.KeyEvent;
import android.view.View;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputMethodManager;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.TextView;

import java.util.ArrayList;
import java.util.List;

/** Signing in to a Plex, Jellyfin or Emby server: which one, then with a code or with a password. */
@SuppressLint("ViewConstructor")
final class JellyfinScreen extends Page {
    private static final int FIND = 0, CODE = 1, PASSWORD = 2, PLEX = 3;
    private final LinearLayout all;
    private final TextView say;
    private final List<EditText> fields = new ArrayList<>();
    private TvDb.Service service = new TvDb.Service();
    /** The number of the service whose login is changed, or 0. */
    private final int id;
    private int step;
    private boolean busy, hidden = true, coded;
    /** Every step makes the answers to the one before worthless. */
    private int turn;
    private View first, side;
    private EditText typed;
    private Runnable poll;

    JellyfinScreen(MainActivity app, TvDb.Service change) {
        super(app, null);
        theme();
        ground(0xFF6D28D9);
        id = change == null ? 0 : change.id;
        all = ui.column();
        addView(all, ui.at(Ui.LEFT, 110, 940, -2));
        say = ui.text("", 28, 600, 0xFFFFC857);
        say.setLineSpacing(0, 1.2f);
        if (change == null) find(); else if (change.plex()) { service = change.copy(); plex(); } else { service = change.copy(); find(); meet(change.server, change.user); }
    }

    private void clear(String title) {
        turn++;
        removeCallbacks(poll);
        busy = false;
        fields.clear();
        typed = null;
        first = null;
        if (side != null) removeView(side);
        side = null;
        all.removeAllViews();
        all.addView(ui.title(title, 68));
        say.setText("");
    }

    // ---------------------------------------------------------------- which server

    private void find() {
        clear("Media server");
        step = FIND;
        final int mine = turn;
        LinearLayout found = ui.column();
        TextView look = ui.text("Looking for servers in your home\u2026", 28, 500, Ui.SOFT);
        all.addView(look, ui.lp(-1, -2, 0, 24));
        all.addView(found, ui.lp(-1, -2, 0, 12));
        View type = ui.button("Type the address", R.drawable.ic_server, 76, Ui.GLASS, () -> app.askLong("Address of your server", "192.168.1.5", "", v -> { if (!v.trim().isEmpty()) meet(v, ""); }));
        LinearLayout b = ui.line();
        b.addView(first = type, ui.lp(-2, 76, 0, 0));
        b.addView(ui.button("Sign in to Plex", R.drawable.ic_play, 76, Ui.GLASS, () -> { service = new TvDb.Service(); plex(); focusFirst(); }), ui.lp(-2, 76, 14, 0));
        Ui.closeEnds(b);
        all.addView(b, ui.lp(-1, 76, 0, 24));
        all.addView(say, ui.lp(-1, -2, 0, 24));
        tv.ask(() -> Jellyfin.find(4000, f -> post(() -> {
            if (closed || mine != turn) return;
            boolean none = found.getChildCount() == 0;
            Line l = new Line(f.name, Store.host(f.address.split(" ")[0]), R.drawable.ic_server, () -> meet(f.address, ""));
            found.addView(l, ui.lp(-1, 112, 0, none ? 0 : 14));
            if (none && first.isFocused()) l.requestFocus();
            if (none) first = l;
        })), (l, why) -> { if (!closed && mine == turn) look.setText(l == null || l.isEmpty() ? Net.shut(app) ? "Your VPN keeps the TV away from your home network. Allow LAN connections in the VPN app." : "No server answered by itself. Type its address." : "In your home"); });
    }

    private final class Line extends LinearLayout {
        Line(String name, String about, int icon, Runnable press) {
            super(JellyfinScreen.this.app);
            setGravity(android.view.Gravity.CENTER_VERTICAL);
            setPadding(ui.px(32), 0, ui.px(32), 0);
            android.widget.ImageView i = ui.icon(icon, Ui.TEXT);
            addView(i, ui.lp(38, 38, 0, 0));
            LinearLayout w = ui.column();
            TextView a = ui.text(name, 32, 700, Ui.TEXT), b = ui.text(about, 24, 500, Ui.SOFT);
            Ui.oneLine(a);
            w.addView(a);
            if (!about.isEmpty()) w.addView(b, ui.lp(-2, -2, 0, 6));
            addView(w, ui.lp(-1, -2, 26, 0));
            Ui.press(this);
            setContentDescription(name);
            setBackground(ui.round(Ui.GLASS, 26));
            setOnClickListener(v -> press.run());
            setOnFocusChangeListener((v, on) -> {
                setBackground(ui.round(on ? Ui.HI : Ui.GLASS, 26));
                a.setTextColor(on ? Ui.ON : Ui.TEXT);
                b.setTextColor(on ? Ui.alpha(Ui.ON, 0xB3) : Ui.SOFT);
                i.setImageTintList(android.content.res.ColorStateList.valueOf(on ? Ui.ON : Ui.TEXT));
            });
        }
    }

    private void meet(String address, String user) {
        if (busy) return;
        busy = true;
        final int mine = ++turn;
        TvDb.Service s = new TvDb.Service();
        s.kind = "jellyfin"; s.server = address; s.user = user;
        say.setTextColor(Ui.SOFT);
        say.setText("Asking " + Store.host(Jellyfin.ways(address).isEmpty() ? address : Jellyfin.ways(address).get(0)) + "\u2026");
        final Jellyfin.Code[] code = new Jellyfin.Code[1];
        tv.ask(() -> { Jellyfin.meet(s); code[0] = Jellyfin.code(s); return Jellyfin.people(s); }, (l, why) -> {
            if (closed || mine != turn) return;
            busy = false;
            if (why != null) { wrong(why); return; }
            service = s;
            coded = code[0] != null;
            if (coded) code(code[0]); else password(l);
            focusFirst();
        });
    }

    private void wrong(Exception why) { say.setTextColor(0xFFFFC857); say.setText(why instanceof Sync.Problem ? why.getMessage() : "That did not work. Try again."); }

    // ---------------------------------------------------------------- with a code

    private void code(Jellyfin.Code c) {
        clear(service.zone.isEmpty() ? "Sign in" : service.zone);
        step = CODE;
        TextView how = ui.text("Open Jellyfin on your phone or computer. In its settings, choose Quick Connect and type:", 30, 500, Ui.SOFT);
        how.setLineSpacing(0, 1.25f);
        all.addView(how, ui.lp(820, -2, 0, 26));
        TextView big = ui.title(c.code.length() == 6 ? c.code.substring(0, 3) + " " + c.code.substring(3) : c.code, 150);
        big.setContentDescription("Code " + c.code);
        all.addView(big, ui.lp(-2, -2, 0, 34));
        all.addView(ui.text("The TV goes on by itself.", 28, 500, Ui.SOFT), ui.lp(-1, -2, 0, 30));
        LinearLayout b = ui.line();
        b.addView(first = ui.button("Use a password", R.drawable.ic_key, 76, Ui.GLASS, () -> { final int now = ++turn; tv.ask(() -> Jellyfin.people(service), (l, why) -> { if (!closed && now == turn) { password(l); focusFirst(); } }); }), ui.lp(-2, 76, 0, 0));
        all.addView(b, ui.lp(-1, 76, 0, 34));
        all.addView(say, ui.lp(-1, -2, 0, 24));
        final int mine = turn;
        poll = () -> tv.ask(() -> Jellyfin.agreed(service, c), (yes, why) -> {
            if (closed || mine != turn) return;
            if (yes != null && yes) { signed(); return; }
            // The code is only good for a few minutes; then there is a new one.
            if (why instanceof Http.Refused && ((Http.Refused) why).code < 500 || why instanceof Sync.Problem) { tv.ask(() -> Jellyfin.code(service), (n, no) -> { if (closed || mine != turn) return; if (n != null) { code(n); focusFirst(); } else { say.setText("The code is too old."); } }); return; }
            postDelayed(poll, 2000);
        });
        postDelayed(poll, 2000);
    }

    // ---------------------------------------------------------------- Plex: a code, who it is, and which server

    private void plex() {
        clear("Plex");
        step = PLEX;
        final int mine = turn;
        say.setTextColor(Ui.SOFT);
        say.setText("Asking Plex\u2026");
        all.addView(say, ui.lp(-1, -2, 0, 24));
        all.addView(first = ui.button("Back", R.drawable.ic_back, 76, Ui.GLASS, app::pop), ui.lp(-2, 76, 0, 34));
        tv.ask(Plex::code, (c, why) -> {
            if (closed || mine != turn) return;
            if (why != null) { again(why); return; }
            letters(c);
            focusFirst();
        });
    }

    /** What went wrong, and another go. */
    private void again(Exception why) {
        clear("Plex");
        all.addView(say, ui.lp(-1, -2, 0, 24));
        wrong(why);
        all.addView(first = ui.button("Try again", R.drawable.ic_sync, 76, Ui.GLASS, () -> { plex(); focusFirst(); }), ui.lp(-2, 76, 0, 34));
        focusFirst();
    }

    private void letters(Jellyfin.Code c) {
        clear("Plex");
        TextView how = ui.text("Open plex.tv/link on your phone or computer, sign in to Plex and type:", 30, 500, Ui.SOFT);
        how.setLineSpacing(0, 1.25f);
        all.addView(how, ui.lp(820, -2, 0, 26));
        TextView big = ui.title(c.code, 150);
        big.setLetterSpacing(0.12f);
        big.setContentDescription("Code " + c.code);
        all.addView(big, ui.lp(-2, -2, 0, 34));
        all.addView(ui.text("The TV goes on by itself.", 28, 500, Ui.SOFT), ui.lp(-1, -2, 0, 30));
        all.addView(first = ui.button("New code", R.drawable.ic_sync, 76, Ui.GLASS, () -> { plex(); focusFirst(); }), ui.lp(-2, 76, 0, 34));
        all.addView(say, ui.lp(-1, -2, 0, 24));
        final int mine = turn;
        final int[] quiet = {0};
        poll = () -> tv.ask(() -> Plex.agreed(c), (p, why) -> {
            if (closed || mine != turn) return;
            if (p != null) { who(p); return; }
            // A moment without the internet is no reason to give up.
            if (why != null && (!(why instanceof Sync.Problem) || !"No answer".equals(((Sync.Problem) why).brief) || ++quiet[0] > 5)) { again(why); return; }
            if (why == null) quiet[0] = 0;
            postDelayed(poll, 2000);
        });
        postDelayed(poll, 2000);
    }

    private void wait(String what) {
        clear("Plex");
        all.addView(ui.text(what, 30, 500, Ui.SOFT), ui.lp(-1, -2, 0, 26));
        all.addView(first = ui.button("Back", R.drawable.ic_back, 76, Ui.GLASS, app::pop), ui.lp(-2, 76, 0, 34));
        focusFirst();
    }

    private void who(Plex.Person by) {
        wait("Asking Plex\u2026");
        final int mine = turn;
        tv.ask(() -> Plex.people(by), (l, why) -> {
            if (closed || mine != turn) return;
            if (l == null || l.isEmpty()) { servers(by); return; }
            persons(by, l, null);
        });
    }

    private void persons(Plex.Person by, List<Plex.Person> l, Exception why) {
        clear("Who are you?");
        for (Plex.Person p : l.subList(0, Math.min(6, l.size()))) {
            Line x = new Line(p.name, p.pin ? "With a PIN" : "", R.drawable.ic_user, () -> {
                if (p.pin) app.go(new SmallScreens.Pin(app, false, d -> be(by, p, d, l)).given("The PIN of " + p.name, "The one they have at Plex.")); else be(by, p, "", l);
            });
            all.addView(x, ui.lp(-1, 104, 0, first == null ? 28 : 14));
            if (first == null) first = x;
        }
        all.addView(say, ui.lp(-1, -2, 0, 24));
        if (why != null) wrong(why);
        focusFirst();
    }

    private void be(Plex.Person by, Plex.Person who, String pin, List<Plex.Person> all) {
        wait("Asking Plex\u2026");
        final int mine = turn;
        tv.ask(() -> Plex.be(by, who, pin), (p, why) -> { if (closed || mine != turn) return; if (why != null) persons(by, all, why); else servers(p); });
    }

    private void servers(Plex.Person p) {
        wait("Looking for your servers\u2026");
        final int mine = turn;
        tv.ask(() -> Plex.servers(p.key), (l, why) -> {
            if (closed || mine != turn) return;
            if (why != null) { again(why); return; }
            if (l.isEmpty()) { again(new Sync.Problem("server", "There is no Plex server with this account. Somebody can share theirs with you at plex.tv.")); return; }
            // Signing in again is for the same server.
            if (id != 0) for (Plex.Server s : l) if (s.there > 0 && s.id.equals(service.ids.split("\n")[0])) { take(s, p); return; }
            if (l.size() == 1 && l.get(0).there > 0) { take(l.get(0), p); return; }
            clear("Your servers");
            for (Plex.Server s : l.subList(0, Math.min(6, l.size()))) {
                Line x = new Line(s.name, s.there > 0 ? "Answers" : "Does not answer", R.drawable.ic_server, () -> { if (s.there > 0) take(s, p); else wrong(new Sync.Problem("server", s.name + " does not answer. Check that it is on.")); });
                all.addView(x, ui.lp(-1, 104, 0, first == null ? 28 : 14));
                if (first == null) first = x;
            }
            all.addView(say, ui.lp(-1, -2, 0, 24));
            focusFirst();
        });
    }

    private void take(Plex.Server s, Plex.Person p) { Plex.enter(service, s, p); signed(); }

    // ---------------------------------------------------------------- with a password

    private void password(List<String> people) {
        clear(service.zone.isEmpty() ? "Sign in" : service.zone);
        step = PASSWORD;
        if (people != null && !people.isEmpty()) {
            LinearLayout l = ui.line();
            for (String n : people.subList(0, Math.min(5, people.size()))) {
                TextView p = ui.pill(n, 58, 26, Ui.GLASS, Ui.TEXT, () -> { fields.get(0).setText(n); fields.get(1).requestFocus(); });
                Ui.oneLine(p);
                p.setMaxWidth(ui.px(300));
                l.addView(p, ui.lp(-2, 58, l.getChildCount() == 0 ? 0 : 12, 0));
            }
            Ui.closeEnds(l);
            for (int i = 0; i < l.getChildCount(); i++) menu(l.getChildAt(i));
            all.addView(l, ui.lp(-1, 58, 0, 28));
        }
        field("Name", service.user, R.drawable.ic_user, false);
        field("Password", "", R.drawable.ic_key, hidden);
        LinearLayout b = ui.line();
        b.addView(ui.button("Sign in", R.drawable.ic_check, 76, Ui.GLASS, this::send), ui.lp(-2, 76, 0, 0));
        b.addView(ui.tool(hidden ? "Show password" : "Hide password", hidden ? R.drawable.ic_eye : R.drawable.ic_eye_off, 76, Ui.GLASS, this::flip), ui.lp(-2, 76, 14, 0));
        if (coded) b.addView(ui.tool("Use a code", R.drawable.ic_phone, 76, Ui.GLASS, () -> { final int now = ++turn; tv.ask(() -> Jellyfin.code(service), (c, why) -> { if (!closed && now == turn && c != null) { code(c); focusFirst(); } }); }), ui.lp(-2, 76, 14, 0));
        Ui.closeEnds(b);
        all.addView(b, ui.lp(-1, 76, 0, 30));
        all.addView(say, ui.lp(-1, -2, 0, 24));
        first = fields.get(service.user.isEmpty() ? 0 : 1);
        phone();
    }

    private void flip() {
        hidden = !hidden;
        EditText f = fields.get(1);
        f.setInputType(InputType.TYPE_CLASS_TEXT | (hidden ? InputType.TYPE_TEXT_VARIATION_PASSWORD : InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD));
        f.setTypeface(ui.face(500));
        f.setSelection(f.length());
    }

    private void field(String label, String value, int icon, boolean secret) {
        all.addView(ui.text(label, 26, 600, Ui.SOFT), ui.lp(-1, -2, 0, fields.isEmpty() ? 28 : 18));
        EditText f = new EditText(app);
        f.setTextSize(android.util.TypedValue.COMPLEX_UNIT_PX, ui.px(34));
        f.setTextColor(Ui.TEXT);
        f.setSingleLine(true);
        f.setInputType(InputType.TYPE_CLASS_TEXT | (secret ? InputType.TYPE_TEXT_VARIATION_PASSWORD : InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD));
        f.setTypeface(ui.face(500));
        f.setImeOptions(EditorInfo.IME_ACTION_NEXT | EditorInfo.IME_FLAG_NO_EXTRACT_UI);
        f.setPadding(ui.px(32), 0, ui.px(32), 0);
        f.setText(value);
        ui.lead(f, icon, 32, 22, Ui.SOFT);
        f.setBackground(box(false));
        f.setContentDescription(label);
        f.setOnFocusChangeListener((v, on) -> { f.setBackground(box(on)); if (on) typed = f; });
        f.setOnClickListener(v -> ime(f, true));
        final int n = fields.size();
        f.setOnEditorActionListener((v, a, key) -> {
            if (key != null && key.getAction() != KeyEvent.ACTION_DOWN) return true;
            next(n);
            return true;
        });
        fields.add(f);
        all.addView(f, ui.lp(-1, 84, 0, 10));
    }

    private void next(int n) {
        if (n + 1 < fields.size()) { fields.get(n + 1).requestFocus(); ime(fields.get(n + 1), true); return; }
        ime(fields.get(n), false);
        send();
    }

    private GradientDrawable box(boolean on) { GradientDrawable g = ui.round(Ui.GLASS, 22); if (on) g.setStroke(ui.px(5), Ui.TEXT); return g; }

    private void ime(View f, boolean on) {
        InputMethodManager m = (InputMethodManager) app.getSystemService(Context.INPUT_METHOD_SERVICE);
        if (on) m.showSoftInput(f, 0); else m.hideSoftInputFromWindow(getWindowToken(), 0);
    }

    /** What the phone types goes into the field that was highlighted last. */
    private void phone() {
        LinearLayout c = ui.column(), h = ui.line();
        h.addView(ui.icon(R.drawable.ic_phone, Ui.TEXT), ui.lp(44, 44, 0, 0));
        h.addView(ui.title("Easier on your phone", 38), ui.lp(-2, -2, 16, 0));
        c.addView(h);
        c.addView(new ConnectScreen.Card(app, new PhonePage.Want("text", "Sign in", "It appears in the highlighted field", "Next", true, (s, send) -> {
            if (step != PASSWORD || fields.isEmpty()) return;
            EditText f = typed == null ? fields.get(0) : typed;
            f.setText(s);
            f.setSelection(f.length());
            if (send) next(fields.indexOf(f));
        }), 518, false), ui.lp(-1, -2, 0, 28));
        addView(side = c, ui.at(1306, 110, 518, -2));
    }

    private void send() {
        if (busy) return;
        final String name = fields.get(0).getText().toString().trim(), pass = fields.get(1).getText().toString();
        if (name.isEmpty()) { wrong(new Sync.Problem("login", "Type your name on the server first.")); return; }
        busy = true;
        say.setTextColor(Ui.SOFT);
        say.setText("Signing in\u2026");
        final int mine = turn;
        service.user = name;
        tv.ask(() -> { Jellyfin.enter(service, pass); return true; }, (ok, why) -> {
            if (closed || mine != turn) return;
            busy = false;
            if (why != null) wrong(why); else signed();
        });
    }

    // ---------------------------------------------------------------- signed in

    private void signed() {
        turn++;
        TvDb.Service s = service;
        s.id = id;
        for (TvDb.Service o : tv.services) if (o.jellyfin() && (o.id == id || o.ids.equals(s.ids))) { s.id = o.id; s.name = o.name; s.guide = o.guide; }      // the same again: only the key is new
        app.pop();
        app.go(new Sources.Load(app, s));
    }

    @Override public boolean back() {
        if (step == FIND || id != 0 && step == PLEX) return false;
        find();
        focusFirst();
        return true;
    }
    @Override public void focusFirst() { if (first != null) first.requestFocus(); }
    @Override public void closed() { turn++; removeCallbacks(poll); ime(all, false); super.closed(); }
}
