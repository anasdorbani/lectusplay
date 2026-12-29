package dev.couch.browser;

import android.annotation.SuppressLint;
import android.content.Context;
import android.graphics.drawable.GradientDrawable;
import android.text.InputType;
import android.text.method.PasswordTransformationMethod;
import android.view.Gravity;
import android.view.KeyEvent;
import android.view.View;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputMethodManager;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;

/** Name, password and a button, with what is wrong right below. The phone remote types into both fields. 620 wide. */
@SuppressLint("ViewConstructor")
final class LoginForm extends LinearLayout {
    interface Go { void with(String name, String password); }
    /** A field whose words never leave the TV, also not while they can be read on it. */
    static final String SECRET = "secret";

    private final MainActivity app;
    private final Ui ui;
    private final EditText name, password;
    private final TextView button, say;
    private final String does;
    private final boolean fresh;
    private final Go go;
    private boolean busy;

    /** `fresh`: a password is chosen here, not typed again. */
    LoginForm(MainActivity app, String had, String does, boolean fresh, Go go) {
        super(app);
        this.app = app;
        this.does = does;
        this.fresh = fresh;
        this.go = go;
        ui = app.ui;
        setOrientation(VERTICAL);
        name = field("Name", had, 0);
        addView(name, ui.lp(-1, 88, 0, 16));
        password = field(fresh ? "New password" : "Password", "", 34);
        Secret f = new Secret(app, password);
        final ImageView eye = f.eye;
        addView(f, ui.lp(-1, 88, 0, 16));
        button = (TextView) ui.pill(does, 88, 30, Ui.GLASS, Ui.TEXT, this::send);
        button.setId(generateViewId());
        addView(button, ui.lp(-1, 88, 0, 48));
        say = ui.text("", 27, 600, 0xFFFFC857);
        say.setLineSpacing(0, 1.2f);
        say.setMinLines(2);
        addView(say, ui.lp(-1, -2, 0, 20));
        eye.setNextFocusUpId(name.getId());
        eye.setNextFocusDownId(button.getId());
        name.setNextFocusDownId(password.getId());
        password.setNextFocusUpId(name.getId());
        password.setNextFocusDownId(button.getId());
        button.setNextFocusUpId(password.getId());
    }

    private EditText field(String label, String value, int gap) {
        addView(ui.text(label, 26, 600, Ui.SOFT), ui.lp(-1, -2, 0, gap));
        EditText f = new EditText(app);
        f.setTextSize(android.util.TypedValue.COMPLEX_UNIT_PX, ui.px(31));
        f.setTextColor(Ui.TEXT);
        f.setSingleLine(true);
        f.setInputType(InputType.TYPE_CLASS_TEXT | (gap > 0 ? InputType.TYPE_TEXT_VARIATION_PASSWORD : InputType.TYPE_TEXT_VARIATION_PERSON_NAME));
        f.setTypeface(ui.text("", 1, 600, 0).getTypeface());
        f.setImeOptions(EditorInfo.IME_FLAG_NO_EXTRACT_UI | (gap > 0 ? EditorInfo.IME_ACTION_DONE : EditorInfo.IME_ACTION_NEXT));
        f.setPadding(ui.px(30), 0, ui.px(30), 0);
        f.setText(value);
        f.setSelection(f.length());
        f.setSaveEnabled(false);
        f.setBackground(box(false));
        f.setContentDescription(label);
        f.setId(generateViewId());
        f.setOnFocusChangeListener((v, on) -> f.setBackground(box(on)));
        f.setOnClickListener(v -> ime(f, true));
        // Up and Down leave the field at once; Android would first move the cursor to an end of the words.
        f.setOnKeyListener((v, k, e) -> {
            if (k != KeyEvent.KEYCODE_DPAD_UP && k != KeyEvent.KEYCODE_DPAD_DOWN) return false;
            View n = e.getAction() == KeyEvent.ACTION_DOWN ? f.focusSearch(k == KeyEvent.KEYCODE_DPAD_UP ? FOCUS_UP : FOCUS_DOWN) : null;
            if (n != null) n.requestFocus();
            return true;
        });
        f.setOnEditorActionListener((v, a, key) -> {
            if (key != null && key.getAction() != KeyEvent.ACTION_DOWN) return true;
            if (f == name) { password.requestFocus(); ime(password, true); } else { ime(f, false); send(); }
            return true;
        });
        return f;
    }

    private GradientDrawable box(boolean on) { GradientDrawable g = ui.round(Ui.GLASS, 24); if (on) g.setStroke(ui.px(4), 0xFFFFFFFF); return g; }

    private void ime(View f, boolean on) {
        InputMethodManager m = (InputMethodManager) app.getSystemService(Context.INPUT_METHOD_SERVICE);
        if (on) m.showSoftInput(f, 0); else m.hideSoftInputFromWindow(getWindowToken(), 0);
    }

    /** A field for a password, with the eye in it. */
    static final class Secret extends FrameLayout {
        final ImageView eye;
        private final EditText password;
        private final Ui ui;

        Secret(MainActivity app, EditText password) {
            super(app);
            ui = app.ui;
            this.password = password;
            password.setTag(SECRET);
            if (password.getId() == NO_ID) password.setId(generateViewId());
            addView(password, new LayoutParams(-1, -1));
            eye = new ImageView(app);
            eye.setScaleType(ImageView.ScaleType.CENTER);
            Ui.press(eye);
            eye.setId(generateViewId());
            eye.setOnFocusChangeListener((v, on) -> light());
            eye.setOnClickListener(v -> { hide(password.getTransformationMethod() == null); light(); });
            LayoutParams e = new LayoutParams(ui.px(72), ui.px(72), Gravity.END | Gravity.CENTER_VERTICAL);
            e.rightMargin = ui.px(8);
            addView(eye, e);
            password.setPadding(ui.px(30), 0, ui.px(96), 0);
            // Right goes to the eye from the end of the words; it lies inside the field, where Android does not look.
            password.setNextFocusRightId(eye.getId());
            eye.setNextFocusLeftId(password.getId());
            eye.setNextFocusRightId(eye.getId());
            hide(true);
            light();
        }

        private void hide(boolean yes) {
            int at = password.getSelectionEnd();
            password.setTransformationMethod(yes ? PasswordTransformationMethod.getInstance() : null);
            password.setSelection(Math.max(0, Math.min(at, password.length())));
            eye.setImageResource(yes ? R.drawable.ic_eye : R.drawable.ic_eye_off);
            eye.setContentDescription(yes ? "Show the password" : "Hide the password");
        }
        private void light() { boolean on = eye.isFocused(); eye.setBackground(on ? ui.round(Ui.HI, 18) : null); eye.setImageTintList(android.content.res.ColorStateList.valueOf(on ? Ui.ON : Ui.SOFT)); }
    }

    private void send() {
        if (busy) return;
        String n = name.getText().toString().trim(), p = password.getText().toString();
        if (n.isEmpty()) { wrong("Type the name first."); name.requestFocus(); return; }
        if (p.codePointCount(0, p.length()) < (fresh ? Login.SHORTEST : 1)) { wrong(fresh ? "The password needs at least " + Login.SHORTEST + " characters." : "Type the password first."); password.requestFocus(); return; }
        ime(this, false);
        busy = true;
        say.setText("");
        button.setText("One moment");
        button.requestFocus();
        go.with(n, p);
    }

    /** It did not work: said right here, and everything typed stays. */
    void wrong(String words) { busy = false; button.setText(does); say.setText(words); }
    void focus() { (name.length() == 0 ? name : password).requestFocus(); }
    void close() { ime(this, false); }
}
