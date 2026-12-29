package dev.couch.browser;

import android.annotation.SuppressLint;
import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.graphics.drawable.GradientDrawable;
import android.text.Editable;
import android.text.InputFilter;
import android.text.InputType;
import android.text.TextWatcher;
import android.view.KeyEvent;
import android.view.View;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputMethodManager;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.TextView;

import org.json.JSONException;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;
import java.util.function.Consumer;

/** Somebody's name and picture: the first person, with a password if they want one, a new one, or one to change. */
@SuppressLint("ViewConstructor")
final class PersonScreen extends Page {
    private static final int X = 748;
    /** The first time. With a service already the lists load below and Home comes after it; else `alone`, and what to watch comes after it. */
    private final boolean first, alone;
    private final Tv.Person who;
    private final Consumer<Tv.Person> then;
    private final Faces.Face large;
    private final EditText name;
    /** Only the first time, and it may stay empty: for signing in on other devices once there is a home. The app never asks for it, that is what the PIN is for. */
    private EditText password;
    private TextView say;
    private final Faces.Face[] faces = new Faces.Face[Faces.names().size()], colours = new Faces.Face[Faces.colours().size()];
    private final LinearLayout child;
    private final TextView go;
    private final Ui.Switch flip;
    private String face, color;
    private boolean kids, waiting, gone;
    // Only the first time.
    private LinearLayout loading;
    private TextView count, wrong, again;

    /** The first time. */
    PersonScreen(MainActivity app) { this(app, true, null, null); }
    /** Null: somebody new. */
    PersonScreen(MainActivity app, Tv.Person who, Consumer<Tv.Person> then) { this(app, false, who, then); }

    private PersonScreen(MainActivity app, boolean first, Tv.Person who, Consumer<Tv.Person> then) {
        super(app, null);
        this.first = first;
        alone = first && tv.services.isEmpty();
        this.who = who;
        this.then = then;
        String called = who == null ? "" : who.name;
        List<String> had = new ArrayList<>();
        if (!first) for (Tv.Person p : tv.people()) had.add(p.face);
        face = who == null ? Faces.free(Faces.names(), had) : who.face;
        color = who != null ? who.color : first ? Faces.colour(0) : tv.freeColour();
        kids = who != null && who.kids;
        if (first) try {                                            // what was typed before the app was closed
            JSONObject o = new JSONObject(tv.set("draft", "{}"));
            called = o.optString("name");
            if (Faces.names().contains(o.optString("face"))) face = o.optString("face");
            if (Faces.colours().contains(o.optString("color"))) color = o.optString("color");
            kids = o.optBoolean("kids");
        } catch (JSONException ignored) { }

        addView(large = new Faces.Face(app, face, color), ui.at(262, 360, 360, 360));
        addView(ui.title(first ? "Create your account" : who == null ? "Who is it?" : "Change " + who.name, 68), ui.at(X, 143, 910, -2));
        name = new EditText(app);
        name.setTypeface(ui.face(600));
        name.setTextSize(android.util.TypedValue.COMPLEX_UNIT_PX, ui.px(31));
        name.setTextColor(Color.WHITE);
        name.setHintTextColor(Ui.DIM);
        name.setHint("Name");
        name.setSingleLine(true);
        name.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_CAP_WORDS | InputType.TYPE_TEXT_VARIATION_PERSON_NAME);
        name.setTypeface(ui.face(600));
        name.setFilters(new InputFilter[]{new InputFilter.LengthFilter(24)});
        name.setImeOptions(EditorInfo.IME_ACTION_DONE | EditorInfo.IME_FLAG_NO_EXTRACT_UI);
        name.setPadding(ui.px(24), 0, ui.px(24), 0);
        name.setContentDescription("Name");
        name.setText(called);
        name.setSelection(name.length());
        name.setBackground(box(false));
        name.setOnFocusChangeListener((v, on) -> name.setBackground(box(on)));
        name.setOnClickListener(v -> ime(true));
        name.setOnEditorActionListener((v, a, k) -> {
            if (k != null && k.getAction() != KeyEvent.ACTION_DOWN) return true;
            if (password != null) { password.requestFocus(); ime(true); return true; }
            ime(false);
            chosenColour().requestFocus();
            return true;
        });
        name.addTextChangedListener(new TextWatcher() {
            @Override public void beforeTextChanged(CharSequence s, int a, int b, int c) { }
            @Override public void onTextChanged(CharSequence s, int a, int b, int c) { }
            @Override public void afterTextChanged(Editable s) { draft(); }
        });
        name.setId(generateViewId());
        addView(name, ui.at(X, 260, first ? 480 : 686, 94));
        if (first) secret();

        // The colour follows the highlight and repaints everybody at once; the row is entered at the one they have.
        final int wide = Math.min(92, 920 / colours.length);
        for (int i = 0; i < colours.length; i++) {
            final int at = i;
            final String n = Faces.colours().get(i);
            Faces.Face f = colours[i] = round("", n, n);
            f.setOnFocusChangeListener((v, on) -> { grow(f, on); if (on && !color.equals(n)) { color = n; draft(); near(at); } paint(); });
            addView(f, ui.at(X + i * wide, 388, wide - 27, wide - 27));
        }

        // Two rows, however many there are.
        final int half = (faces.length + 1) / 2, step = Math.min(156, 936 / half);
        for (int i = 0; i < faces.length; i++) {
            final String n = Faces.names().get(i);
            Faces.Face f = faces[i] = round(n, color, n.substring(0, 1).toUpperCase(java.util.Locale.ROOT) + n.substring(1));
            f.setOnFocusChangeListener((v, on) -> { grow(f, on); paint(); });
            f.setOnClickListener(v -> {
                face = n;
                paint();
                large.animate().scaleX(1.05f).scaleY(1.05f).setDuration(110).withEndAction(() -> large.animate().scaleX(1).scaleY(1).setDuration(160).start()).start();
                draft();
            });
            addView(f, ui.at(X + i % half * step, 488 + i / half * 156, step - 26, step - 26));
        }

        child = ui.line();
        Ui.press(child);
        child.setId(generateViewId());
        child.setPadding(ui.px(16), 0, ui.px(20), 0);
        child.addView(flip = new Ui.Switch(app, kids), ui.lp(46, 28, 0, 0));
        TextView c = ui.text("For a child", 25, 600, Ui.TEXT);
        child.addView(c, ui.lp(-2, -2, 14, 0));
        said();
        child.setOnFocusChangeListener((v, on) -> { child.setBackground(on ? ui.round(Ui.HI, 26) : null); c.setTextColor(on ? Ui.ON : Ui.TEXT); flip.lit(on); });
        child.setOnClickListener(v -> { kids = !kids; flip.set(kids); said(); draft(); });
        addView(child, ui.at(X - 16, 797, -2, 52));

        LinearLayout last = ui.line();
        last.addView(go = ui.pill(alone ? "Continue" : first ? "Start watching" : who == null ? "Add" : "Save", 75, 28, Ui.CHOSEN, Ui.TEXT, this::go), ui.lp(-2, 75, 0, 0));
        if (first && !alone) {
            last.addView(again = ui.pill("Try again", 75, 28, Ui.GLASS, Ui.TEXT, this::retry), ui.lp(-2, 75, 14, 0));
            Ui.gone(again, true);
        } else if (who != null && who.id != tv.admin() && tv.people().size() > 1) last.addView(ui.tool("Remove", R.drawable.ic_trash, 75, Ui.GLASS, this::remove), ui.lp(-2, 75, 14, 0));
        addView(last, ui.at(X, 872, -2, 75));

        // Up and down go through the page in the order it is read, and the pictures are entered at the chosen one.
        name.setNextFocusUpId(name.getId());
        for (int i = 0; i < colours.length; i++) {
            colours[i].setNextFocusLeftId(colours[Math.max(0, i - 1)].getId());
            colours[i].setNextFocusRightId(colours[Math.min(colours.length - 1, i + 1)].getId());
            colours[i].setNextFocusUpId(name.getId());
        }
        for (int i = 0; i < faces.length; i++) {
            faces[i].setNextFocusLeftId(faces[i % half == 0 ? i : i - 1].getId());
            faces[i].setNextFocusRightId(faces[i % half == half - 1 || i == faces.length - 1 ? i : i + 1].getId());
            if (i >= half) faces[i].setNextFocusUpId(faces[i - half].getId());
            faces[i].setNextFocusDownId(i < half ? faces[Math.min(i + half, faces.length - 1)].getId() : child.getId());
        }
        for (int i = 0; i < last.getChildCount(); i++) { View v = last.getChildAt(i); if (v.getId() == NO_ID) v.setId(generateViewId()); v.setNextFocusUpId(child.getId()); v.setNextFocusDownId(v.getId()); }
        Ui.closeEnds(last);
        child.setNextFocusDownId(go.getId());
        child.setNextFocusLeftId(child.getId());
        child.setNextFocusRightId(child.getId());
        paint();
        near(Faces.colours().indexOf(color));
        if (first && !alone) lists();
    }

    private void secret() {
        password = new EditText(app);
        password.setTextSize(android.util.TypedValue.COMPLEX_UNIT_PX, ui.px(31));
        password.setTextColor(Color.WHITE);
        password.setHintTextColor(Ui.DIM);
        password.setHint("Password, optional");
        password.setSingleLine(true);
        password.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_PASSWORD);
        password.setTypeface(ui.face(600));
        password.setImeOptions(EditorInfo.IME_ACTION_DONE | EditorInfo.IME_FLAG_NO_EXTRACT_UI);
        password.setSaveEnabled(false);
        password.setContentDescription("Password, optional");
        password.setBackground(box(false));
        password.setOnFocusChangeListener((v, on) -> password.setBackground(box(on)));
        password.setOnClickListener(v -> ime(true));
        password.setOnEditorActionListener((v, a, k) -> {
            if (k != null && k.getAction() != KeyEvent.ACTION_DOWN) return true;
            ime(false);
            if (enough()) chosenColour().requestFocus();
            return true;
        });
        LoginForm.Secret f = new LoginForm.Secret(app, password);
        addView(f, ui.at(X + 504, 260, 556, 94));
        addView(say = ui.text("", 22, 600, Loading.WARN), ui.at(X + 504, 226, 556, -2));
        name.setNextFocusRightId(password.getId());
        password.setNextFocusLeftId(name.getId());
        for (View v : new View[]{password, f.eye}) v.setNextFocusUpId(v.getId());
        name.setImeOptions(EditorInfo.IME_ACTION_NEXT | EditorInfo.IME_FLAG_NO_EXTRACT_UI);
    }
    /** Nothing, or enough of it. */
    private boolean enough() {
        String p = password.getText().toString();
        boolean ok = p.isEmpty() || p.codePointCount(0, p.length()) >= Login.SHORTEST;
        wrong(ok ? "" : "At least " + Login.SHORTEST + " characters, or none", password);
        return ok;
    }
    /** Above the field it is about. */
    private void wrong(String words, EditText at) {
        say.setText(words);
        say.setTranslationX(at == name ? -ui.px(504) : 0);
        if (!words.isEmpty()) at.requestFocus();
    }

    private Faces.Face round(String name, String colour, String says) {
        Faces.Face f = new Faces.Face(app, name, colour);
        Ui.press(f);
        f.setId(generateViewId());
        f.setContentDescription(says);
        return f;
    }
    private static void grow(View v, boolean on) { v.animate().scaleX(on ? 1.06f : 1).scaleY(on ? 1.06f : 1).setDuration(150).start(); }

    private Faces.Face chosen() { return faces[Math.max(0, Faces.names().indexOf(face))]; }
    private Faces.Face chosenColour() { return colours[Math.max(0, Faces.colours().indexOf(color))]; }

    /** Everybody in the colour, and the rings: a strong one is the highlight, a thin one what is chosen. */
    private void paint() {
        String look = face;                                         // the large one shows who is highlighted, until OK only for a look
        for (Faces.Face f : faces) { f.show(f.name, color); ring(f, f.name.equals(face)); if (f.isFocused()) look = f.name; }
        for (Faces.Face f : colours) ring(f, f.colour.equals(color));
        large.show(look, color);
        name.setNextFocusDownId(chosenColour().getId());
        for (Faces.Face f : colours) f.setNextFocusDownId(chosen().getId());
        for (int i = 0; i < (faces.length + 1) / 2; i++) faces[i].setNextFocusUpId(chosenColour().getId());
        child.setNextFocusUpId(chosen().getId());
    }
    private void ring(Faces.Face f, boolean mine) { boolean on = f.isFocused(); f.ring(on ? ui.px(4) : mine ? ui.px(3) : 0, on ? ui.px(6) : mine ? ui.px(3) : 0); }

    /** Draws everybody in the colours beside this one, so that the next press repaints without a pause. */
    private void near(int at) {
        post(() -> {
            final int s = faces[0].getWidth(), l = large.getWidth();
            final String look = face;
            if (closed || s == 0) return;
            for (int d = -1; d < 2; d += 2) if (at + d >= 0 && at + d < colours.length) {
                final String c = Faces.colours().get(at + d);
                tv.ask(() -> { for (String n : Faces.names()) Faces.get(n, c, s); return Faces.get(look, c, l); }, (b, why) -> { });
            }
        });
    }
    private void said() { child.setContentDescription("For a child" + (kids ? ", on" : ", off")); }
    private GradientDrawable box(boolean on) { GradientDrawable g = ui.round(Ui.GLASS, 18); g.setStroke(ui.px(on ? 5 : 2), on ? Color.WHITE : 0x59FFFFFF); return g; }
    private String typed() { return name.getText().toString().trim(); }

    private void draft() {
        if (!first || gone) return;
        try { tv.keep("draft", new JSONObject().put("name", name.getText().toString()).put("face", face).put("color", color).put("kids", kids)); } catch (JSONException ignored) { }
    }

    private void ime(boolean on) {
        InputMethodManager m = (InputMethodManager) getContext().getSystemService(Context.INPUT_METHOD_SERVICE);
        if (on) m.showSoftInput(password != null && password.isFocused() ? password : name, 0); else m.hideSoftInputFromWindow(getWindowToken(), 0);
    }

    // ---------------------------------------------------------------- done

    private void go() {
        ime(false);
        if (gone) return;
        if (first && !enough()) return;
        if (first && typed().isEmpty() && (password.length() > 0 || alone && !kids)) { wrong("Type your name", name); return; }
        if (alone) { mine(); Start.made(app); return; }
        if (first) { if (titles() > 0) begin(); else { if (trouble() != null) retry(); waiting = true; look(); } return; }
        if (typed().isEmpty()) { name.requestFocus(); ime(true); return; }
        if (who == null) { done(tv.add(typed(), face, color, kids)); return; }
        // Turning a child into a grown-up, or back, is what the PIN is for.
        if (kids != who.kids && !tv.isAdmin()) app.needPinIfSet(this::save); else save();
    }

    private void save() {
        List<Tv.Person> l = tv.people();
        Tv.Person mine = null;
        for (Tv.Person p : l) if (p.id == who.id) { mine = p; p.name = typed(); p.face = face; p.color = color; p.kids = kids; }
        tv.people(l);
        if (mine == null) mine = l.get(0);
        if (who.id == tv.who() && kids != who.kids) { app.discover.forget(); tv.limited(); }
        done(mine);
    }

    private void done(Tv.Person p) {
        gone = true;
        then.accept(p);
        if (p.kids && !tv.hasPin()) noPin();
        app.pop();
    }

    private void noPin() { post(() -> app.say("Choose a PIN in Settings, so that a child cannot leave this profile", R.drawable.ic_lock, 5000)); }

    private void remove() {
        List<SidePanel.Item> l = new ArrayList<>();
        l.add(new SidePanel.Item("Keep", R.drawable.ic_open, null, () -> { }));
        l.add(new SidePanel.Item("Remove", R.drawable.ic_trash, null, () -> app.needAdmin("Only the admin removes people.", () -> {
            gone = true;
            tv.remove(who);
            List<Tv.Person> all = tv.people();
            if (tv.who() == who.id) { app.discover.forget(); tv.become(all.get(0)); }
            then.accept(all.get(0));
            app.pop();
        })));
        app.openPanel("Remove " + who.name + "?", "Their lists and what they watched go too.", l);
    }

    /** From here on the app is theirs. */
    private void mine() {
        gone = true;
        List<Tv.Person> l = tv.people();
        Tv.Person me = l.get(0);
        for (Tv.Person p : l) if (p.id == tv.who()) me = p;
        me.name = !typed().isEmpty() ? typed() : alone ? "Kids" : "Me";
        me.face = face;
        me.color = color;
        me.kids = kids;
        tv.people(l);
        final String called = me.name, secret = password.getText().toString();
        final int id = me.id;
        if (!secret.isEmpty()) tv.ask(() -> { tv.home.login(id, called, secret); return true; }, (ok, why) -> { if (why != null) app.say("The password was not saved. Set it in Settings, People", R.drawable.ic_alert, 6000); });
        tv.keep("metwho", true);
        tv.keep("draft", "{}");
    }

    private void begin() {
        mine();
        tv.keep("start", Start.DONE);
        if (kids) app.discover.forget();
        HomeScreen h = new HomeScreen(app, false);
        app.under(h);
        h.ready();
        large.show(face, color);
        app.reveal(h, this, large, true);
        if (kids) noPin();
    }

    // ---------------------------------------------------------------- the lists, meanwhile

    /** A thin line and how many titles there are, in the lower edge. */
    private void lists() {
        loading = ui.line();
        loading.addView(new Track(app), new LinearLayout.LayoutParams(0, ui.px(4), 1));
        loading.addView(count = ui.text("", 21, 600, Ui.SOFT), ui.lp(-2, -2, 14, 0));
        LayoutParams p = ui.at(110, 994, -1, 28);
        p.rightMargin = ui.px(110);
        addView(loading, p);
        wrong = ui.text("", 26, 600, Loading.WARN);
        wrong.setMaxLines(2);
        LayoutParams q = ui.at(X, 964, 1000, -2);
        addView(wrong, q);
        Loading.every(this, this::look);
    }

    private int titles() { return tv.ready ? tv.catalog.size() : 0; }

    /** What the user should know, in a sentence, or null. */
    private String trouble() {
        Status s = tv.status;
        if (tv.services.isEmpty()) return s != null && s.over && s.wrong() != null ? s.wrong() : "This service is not here any more.";
        if (s != null && !s.over) return null;
        if (s != null && s.wrong() != null) return s.wrong();
        TvDb.Service one = tv.first();
        Sync.Problem p = one == null ? null : tv.troubles.get(one.id);
        return p != null ? p.getMessage() : tv.ready && titles() == 0 && tv.doing == null && s != null ? "Nothing came in yet." : null;
    }

    private void look() {
        if (closed || gone) return;
        Status s = tv.status;
        String bad = trouble();
        int n = titles(), come = 0;
        if (s != null && !s.over) for (Status.Step t : s.steps) if (!t.name.equals(Status.SIGN) && !t.name.equals(Status.READY) && !t.name.equals(Status.GUIDE)) come += t.count;
        come = Math.max(come, n);
        Loading.set(count, come == 0 ? "Loading" : Status.number(come) + (come == 1 ? " title" : " titles"));
        if (bad != null) waiting = false;
        loading.setVisibility(bad == null ? VISIBLE : INVISIBLE);
        Loading.set(wrong, bad == null ? "" : bad);
        if (bad == null && again.isFocused()) go.requestFocus();
        Ui.gone(again, bad == null);
        ((LinearLayout) go.getParent()).post(() -> Ui.closeEnds((LinearLayout) go.getParent()));
        Loading.set(go, waiting ? "Waiting for the first titles\u2026" : "Start watching");
        go.setContentDescription(go.getText());
        if (waiting && n > 0) begin();
    }

    private void retry() {
        TvDb.Service s = tv.first();
        if (s != null) tv.updateNow(s); else { tv.keep("start", Start.ADD); Start.open(app, true); return; }
        go.requestFocus();
        look();
    }

    /** Fills up as the lists come in. While nobody knows how much is left, a soft light moves along it. */
    private final class Track extends View {
        private final Paint p = new Paint(Paint.ANTI_ALIAS_FLAG);
        private float shown;
        Track(Context c) { super(c); Loading.every(this, this::invalidate); }
        @Override protected void onDraw(Canvas c) {
            Status s = tv.status;
            float w = getWidth(), h = getHeight(), r = h / 2, all = s == null ? titles() > 0 ? 1 : 0 : s.over ? 1 : s.all();
            shown = all < shown ? all : shown + (all - shown) * 0.18f;
            p.setColor(0x40FFFFFF);
            c.drawRoundRect(0, 0, w, h, r, r, p);
            p.setColor(Ui.LINE);
            if (shown > 0.001f) c.drawRoundRect(0, 0, Math.max(h, w * shown), h, r, r, p);
            boolean run = s == null ? !tv.ready : !s.over;
            if (run && (s == null || s.now == null || s.part(s.now) < 0)) {
                float at = System.currentTimeMillis() % 1600 / 1600f, wide = w * 0.12f, from = w * shown - wide + (w * (1 - shown) + wide) * at;
                p.setColor(Ui.alpha(Ui.LINE, 0x99));
                c.drawRoundRect(Math.max(w * shown, from), 0, Math.min(w, from + wide), h, r, r, p);
            }
            if (run || all - shown > 0.002f) postInvalidateDelayed(33);
        }
    }

    // ---------------------------------------------------------------- the rest of a page

    @Override public boolean key(KeyEvent e) {
        // In a field "down" would first go to the end of the word.
        if (e.getKeyCode() == KeyEvent.KEYCODE_DPAD_DOWN && (name.isFocused() || password != null && ((View) password.getParent()).hasFocus())) { if (e.getAction() == KeyEvent.ACTION_DOWN) chosenColour().requestFocus(); return true; }
        return Start.mute(e);
    }

    @Override public boolean back() {
        if (gone) return true;
        if (!first) return false;
        if (alone) { tv.keep("start", ""); app.show(new WelcomeScreen(app)); return true; }
        if (waiting) { waiting = false; look(); return true; }
        TvDb.Service s = tv.first();
        app.show(new WelcomeScreen(app));                           // "Get started" there comes straight back here
        if (trouble() != null && titles() == 0 && s != null) app.go(s.xtream() || s.kind.equals("m3u") ? new ConnectScreen(app, s) : new Sources(app));      // the login or the link may be wrong
        return true;
    }

    @Override public void focusFirst() { if (first && typed().isEmpty() || who == null && !first) name.requestFocus(); else if (first) go.requestFocus(); else name.requestFocus(); }
    @Override public void again() { }
    @Override public void closed() { ime(false); super.closed(); Faces.trim(); }
}
