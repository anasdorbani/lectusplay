package dev.couch.browser;

import android.annotation.SuppressLint;
import android.content.Context;
import android.graphics.drawable.GradientDrawable;
import android.text.InputType;
import android.view.Gravity;
import android.view.KeyEvent;
import android.view.View;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputMethodManager;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.TextView;

import java.util.ArrayList;
import java.util.List;

/** Typing something in: a TV service login, or a single value. The phone can do it too. */
@SuppressLint("ViewConstructor")
final class ConnectScreen extends Page {
    interface Done { void on(String value); }
    private final LinearLayout form;
    private final TextView say;
    private final List<EditText> fields = new ArrayList<>();
    private TvDb.Service service;
    private boolean hidden = true, busy;
    /** The fields are those of a portal: a MAC address in place of a username. */
    private boolean portal;
    private Done done;
    private View go;
    private LinearLayout steps;
    private Card card;
    private View side, ways;

    /** A service to add or change. */
    ConnectScreen(MainActivity app, TvDb.Service s) {
        super(app, "Home");
        theme();
        service = s.copy();                                         // what is typed here counts once the service has taken it
        form = ui.column();
        addView(form, ui.at(Ui.LEFT, 110, 940, -2));
        say = ui.text("", 28, 600, 0xFFFFC857);
        say.setLineSpacing(0, 1.2f);
        portal = s.portal();
        phone(new PhonePage.Want(portal ? "portal" : s.kind));
        login();
    }

    /** One value. */
    ConnectScreen(MainActivity app, String title, String example, String value, boolean phone, Done done) {
        super(app, null);
        theme();
        this.done = done;
        form = ui.column();
        addView(form, ui.at(Ui.LEFT, 110, 940, -2));
        say = ui.text("", 28, 600, Ui.SOFT);
        form.addView(ui.title(title, 64));
        field("", example, value, false, 0);
        go = ui.button("Save", R.drawable.ic_check, 76, Ui.GLASS, this::send);
        form.addView(go, ui.lp(-2, 76, 0, 30));
        go.setId(generateViewId());
        fields.get(0).setNextFocusDownId(go.getId());
        if (!phone) return;
        phone(new PhonePage.Want("text", title, "Type or paste it here", "Save on the TV", true, (s, send) -> { EditText f = fields.get(0); f.setText(s); f.setSelection(f.length()); if (send) send(); }));
        card.want.text = value;
    }

    private void login() {
        form.removeAllViews();
        fields.clear();
        boolean x = service.xtream();
        form.addView(ui.title(service.id > 0 ? "Change login" : "Add your TV service", 68));
        if (service.id == 0) {
            LinearLayout k = ui.line();
            View a = ui.pill("Xtream login", 58, 26, x && !portal ? Ui.CHOSEN : Ui.GLASS, Ui.TEXT, () -> kind("xtream")), c = ui.pill("Portal", 58, 26, portal ? Ui.CHOSEN : Ui.GLASS, Ui.TEXT, () -> kind("portal")), b = ui.pill("Playlist link", 58, 26, x ? Ui.GLASS : Ui.CHOSEN, Ui.TEXT, () -> kind("m3u"));
            ui.lead((TextView) a, R.drawable.ic_server, 26, 14, Ui.TEXT);
            ui.lead((TextView) b, R.drawable.ic_link, 26, 14, Ui.TEXT);
            ui.lead((TextView) c, R.drawable.ic_tv, 26, 14, Ui.TEXT);
            menu(a);
            menu(b);
            menu(c);
            k.addView(a, ui.lp(-2, 58, 0, 0));
            k.addView(b, ui.lp(-2, 58, 12, 0));
            k.addView(c, ui.lp(-2, 58, 12, 0));
            form.addView(k, ui.lp(-1, 58, 0, 28));
        }
        if (portal) {
            int dot = service.pass.indexOf(':');
            field("Portal address", "http://portal.example.com/c/", String.join(" ", Ways.all(service)).trim(), false, R.drawable.ic_server);
            field("MAC address your provider knows", "00:1A:79:12:34:56", service.user, false, R.drawable.ic_monitor);
            field("Username, only if the portal asks for one", "", dot < 0 ? "" : service.pass.substring(0, dot), false, R.drawable.ic_user);
            field("Password, only if the portal asks for one", "", dot < 0 ? "" : service.pass.substring(dot + 1), hidden, R.drawable.ic_key);
        } else if (x) {
            field("Server address, or several with a space between", "http://tv.example.com:8080", String.join(" ", Ways.all(service)).trim(), false, R.drawable.ic_server);
            field("Username", "", service.user, false, R.drawable.ic_user);
            field("Password", "", service.pass, hidden, R.drawable.ic_key);
        } else {
            field("Playlist link", "http://tv.example.com/list.m3u", service.server, false, R.drawable.ic_link);
            field("Guide link (XMLTV), if you have one", "", service.guide, false, R.drawable.ic_calendar);
        }
        LinearLayout b = ui.line();
        go = ui.button("Connect", R.drawable.ic_check, 76, Ui.GLASS, this::send);
        b.addView(go, ui.lp(-2, 76, 0, 0));
        if (x) b.addView(ui.button(hidden ? "Show password" : "Hide password", hidden ? R.drawable.ic_eye : R.drawable.ic_eye_off, 76, Ui.GLASS, () -> { keep(); hidden = !hidden; login(); go.requestFocus(); }), ui.lp(-2, 76, 14, 0));
        form.addView(b, ui.lp(-1, 76, 0, 28));
        form.addView(say, ui.lp(-1, -2, 0, 22));
    }

    private void kind(String k) { keep(); card.want.part = k; portal = k.equals("portal"); service.kind = portal ? "xtream" : k; login(); form.post(() -> fields.get(0).requestFocus()); }

    private void keep() {
        if (done != null) return;
        service.server = text(0);
        service.more = "";
        if (service.xtream()) { service.user = text(1); service.pass = portal ? text(2).isEmpty() && text(3).isEmpty() ? "" : text(2) + ":" + text(3) : text(2); } else service.guide = text(1);
    }

    private String text(int i) { return fields.get(i).getText().toString().trim(); }

    private void field(String label, String example, String value, boolean secret, int icon) {
        if (!label.isEmpty()) form.addView(ui.text(label, 26, 600, Ui.SOFT), ui.lp(-1, -2, 0, fields.isEmpty() ? 24 : 18));
        EditText f = new EditText(app);
        f.setTypeface(ui.text("", 1, 500, 0).getTypeface());
        f.setTextSize(android.util.TypedValue.COMPLEX_UNIT_PX, ui.px(34));
        f.setTextColor(0xFFFFFFFF);
        f.setHintTextColor(Ui.DIM);
        f.setHint(example);
        f.setSingleLine(true);
        f.setInputType(InputType.TYPE_CLASS_TEXT | (secret ? InputType.TYPE_TEXT_VARIATION_PASSWORD : InputType.TYPE_TEXT_VARIATION_URI));
        f.setTypeface(ui.text("", 1, 500, 0).getTypeface());
        f.setImeOptions(EditorInfo.IME_ACTION_NEXT | EditorInfo.IME_FLAG_NO_EXTRACT_UI);
        f.setPadding(ui.px(32), 0, ui.px(32), 0);
        f.setText(value);
        f.setSelection(f.length());                                 // one goes on behind it, and Down leaves at once
        if (icon != 0) ui.lead(f, icon, 32, 22, Ui.SOFT);
        f.setBackground(box(false));
        f.setContentDescription(label);
        f.setOnFocusChangeListener((v, on) -> f.setBackground(box(on)));
        f.setOnClickListener(v -> ime(f, true));
        final int n = fields.size();
        f.setOnEditorActionListener((v, a, key) -> {
            if (key != null && key.getAction() != KeyEvent.ACTION_DOWN) return true;
            if (n + 1 < fields.size()) { fields.get(n + 1).requestFocus(); ime(fields.get(n + 1), true); } else { ime(f, false); go.requestFocus(); }
            return true;
        });
        fields.add(f);
        form.addView(f, ui.lp(-1, 84, 0, label.isEmpty() ? 34 : 10));
    }

    private GradientDrawable box(boolean on) { GradientDrawable g = ui.round(Ui.GLASS, 22); if (on) g.setStroke(ui.px(5), 0xFFFFFFFF); return g; }

    private void ime(View f, boolean on) {
        InputMethodManager m = (InputMethodManager) getContext().getSystemService(Context.INPUT_METHOD_SERVICE);
        if (on) m.showSoftInput(f, 0); else m.hideSoftInputFromWindow(getWindowToken(), 0);
    }

    private void send() {
        ime(go, false);
        if (done != null) { String v = text(0); Done d = done; app.pop(); d.on(v); return; }
        if (busy) return;
        keep();
        if (portal && !service.server.isEmpty()) {
            if (Portal.mac(service.user) == null) { say.setText("A MAC address has six pairs, such as 00:1A:79:12:34:56."); return; }
        } else if (service.server.isEmpty() || service.xtream() && (service.user.isEmpty() || service.pass.isEmpty())) { say.setText("Fill in every field first."); return; }
        connect(service);
    }

    /** A login that came from the phone. False when this screen asks for something else. */
    boolean login(TvDb.Service s) {
        if (done != null) return false;
        if (busy) return true;
        service = s;
        portal = s.portal();
        login();
        go.requestFocus();
        connect(s);
        return true;
    }

    void connect(TvDb.Service s) {
        busy = true;
        final boolean fresh = s.id == 0;
        Sync.tidy(s);
        removeView(ways);
        ways = null;
        if (Ways.many(s)) addView(ways = new Loading.Addresses(app, s), ui.at(1306, 110, 518, -2));
        Ui.gone(side, ways != null);
        tv.add(s, (x, why) -> {
            busy = false;
            if (closed) return;
            if (why != null) { removeView(steps); form.setVisibility(VISIBLE); removeView(ways); Ui.gone(side, false); if (fresh) s.id = 0; service = s; say.setTextColor(0xFFFFC857); say.setText(why.getMessage()); go.requestFocus(); return; }
            if (tv.status != null && tv.status.stopped) { app.goHome(); app.showSettings("TV services"); return; }
            app.connected(fresh);
        });
        final Status mine = tv.status;
        steps = ui.column();
        steps.addView(ui.title(s.name.trim().isEmpty() ? "Loading your TV" : "Loading " + s.name, 68));
        steps.addView(new Loading.Card(app), ui.lp(-1, -2, 0, 30));
        View on = ui.button("Carry on, it loads by itself", R.drawable.ic_home, 76, Ui.GLASS, app::goHome);
        LinearLayout both = ui.line();
        both.addView(on, ui.lp(-2, 76, 0, 0));
        both.addView(ui.button("Stop", R.drawable.ic_stop, 76, Ui.GLASS, mine::halt), ui.lp(-2, 76, 20, 0));
        steps.addView(both, ui.lp(-2, 76, 0, 28));
        addView(steps, ui.at(Ui.LEFT, 110, 940, -2));
        on.requestFocus();
        form.setVisibility(INVISIBLE);
    }

    private void phone(PhonePage.Want w) {
        LinearLayout c = ui.column();
        LinearLayout h = ui.line();
        h.addView(ui.icon(R.drawable.ic_phone, Ui.TEXT), ui.lp(44, 44, 0, 0));
        h.addView(ui.title("Easier on your phone", 38), ui.lp(-2, -2, 16, 0));
        c.addView(h);
        c.addView(card = new Card(app, w, 518, false), ui.lp(-1, -2, 0, 28));
        addView(side = c, ui.at(1306, 110, 518, -2));
    }

    /** The QR code for the phone page. The page runs for as long as this is on the screen. */
    static final class Card extends LinearLayout {
        final PhonePage.Want want;
        /** What to do, under the code or wherever the screen puts it. */
        final LinearLayout words;
        private final MainActivity app;
        private final Qr.Code code;
        private final TextView how, by;
        private final View vpn;
        /** The page stays up for the phone while the code is off the screen; whoever sets this ends it. */
        boolean stay;
        private final Runnable look = this::look;
        private String shown = "";

        Card(MainActivity app, PhonePage.Want want, int size, boolean apart) {
            super(app);
            this.app = app;
            this.want = want;
            Ui ui = app.ui;
            setOrientation(VERTICAL);
            setKeepScreenOn(true);
            addView(code = new Qr.Code(app, ui), ui.lp(size, size, 0, 0));
            words = ui.column();
            words.addView(how = ui.text("", apart ? 34 : 28, 600, Ui.TEXT), ui.lp(-1, -2, 0, 0));
            words.addView(by = ui.text("", apart ? 28 : 24, 500, Ui.SOFT), ui.lp(-1, -2, 0, apart ? 18 : 10));
            words.addView(vpn = ui.button("Open the VPN app", R.drawable.ic_open, 62, Ui.GLASS, app::openVpn), ui.lp(-2, 62, 0, 24));
            Ui.gone(vpn, true);
            how.setLineSpacing(0, 1.2f);
            by.setLineSpacing(0, 1.25f);
            if (!apart) addView(words, ui.lp(-1, -2, 0, 20));
        }

        @Override protected void onWindowVisibilityChanged(int v) {
            super.onWindowVisibilityChanged(v);
            removeCallbacks(look);
            if (v == VISIBLE) look(); else if (!stay) app.phoneGone(this);
        }

        /** The code changes after too many wrong tries, and the address when the network does. */
        private void look() {
            PhonePage p = app.phoneFor(this);
            boolean shut = Net.shut(app);
            String at = PhonePage.address(), now = shut ? "vpn" : p == null || at == null ? at + "?" : at + "/#" + p.code;
            if (!now.equals(shown)) {
                shown = now;
                boolean ok = !shut && p != null && at != null;
                if (!shut && vpn.isFocused()) post(app::focusScreen);
                Ui.gone(vpn, !shut || !app.hasVpnApp());
                Ui.gone(code, !ok);
                if (ok) code.show("http://" + now);
                how.setText(shut ? "Your VPN is keeping your phone out" : ok ? "Scan with your phone\u2019s camera" : at == null ? "Connect this Fire TV to Wi-Fi to use your phone." : "The phone page could not start. It will try again.");
                by.setText(shut ? "In the VPN app\u2019s settings, allow LAN connections, then connect the VPN again. The code shows here by itself." : ok ? "The phone must be on the same Wi-Fi. No camera? Open " + at + " there and type " + p.code + "." : "");
            }
            postDelayed(look, 1000);
        }
    }

    @Override public void focusFirst() { fields.get(0).requestFocus(); if (done != null && card == null) postDelayed(() -> { if (!closed) ime(fields.get(0), true); }, 250); }
    @Override public void closed() { ime(form, false); super.closed(); }
}
