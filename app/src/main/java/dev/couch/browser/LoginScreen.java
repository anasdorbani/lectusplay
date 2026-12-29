package dev.couch.browser;

import android.annotation.SuppressLint;
import android.view.Gravity;
import android.view.KeyEvent;
import android.view.View;
import android.widget.LinearLayout;

/** Makes or changes the name and password somebody signs in with on other devices. */
@SuppressLint("ViewConstructor")
final class LoginScreen extends Page {
    private final LoginForm form;
    /** With the name that counts from now on, or null for none. */
    interface Done { void on(String name); }
    private final Done done;
    private final boolean first;

    /** `had` is the name so far, empty for none. `first`: the admin's, right after the first device joined; it can wait. */
    LoginScreen(MainActivity app, int who, String name, String had, boolean first, Done done) {
        super(app, null);
        theme();
        this.done = done;
        this.first = first;
        LinearLayout l = ui.column();
        l.addView(ui.title(first ? "Make your login" : name.isEmpty() ? "Sign in" : "Sign in for " + name, 68));
        android.widget.TextView t = ui.text(first ? "With it you sign in on your other devices." : "On other devices this name and password open the app as " + name + ".", 30, 500, Ui.SOFT);
        t.setLineSpacing(0, 1.3f);
        l.addView(t, ui.lp(-1, -2, 0, 22));
        LoginForm[] f = {null};
        f[0] = form = new LoginForm(app, had.isEmpty() ? name : had, "Save", true, (n, p) -> tv.ask(() -> { tv.home.login(who, n, p); return n; }, (x, why) -> {
            if (closed) return;
            if (why != null) { f[0].wrong(why instanceof Home.No ? why.getMessage() : tv.home.trouble()); return; }
            app.say(x + " can sign in now", R.drawable.ic_check, 4000);
            done.on(x);
        }));
        l.addView(form, ui.lp(620, -2, 0, 40));
        if (first || !had.isEmpty()) {
            View b = first ? ui.button("Later", R.drawable.ic_next, 76, Ui.GLASS, () -> done.on(null)) : ui.button("Take it away", R.drawable.ic_trash, 76, Ui.GLASS, () -> tv.ask(() -> { tv.home.logout(who); return true; }, (x, why) -> {
                if (closed) return;
                if (why != null) form().wrong(why instanceof Home.No ? why.getMessage() : tv.home.trouble()); else done.on(null);
            }));
            l.addView(b, ui.lp(-2, 76, 0, 8));
        }
        LayoutParams p = new LayoutParams(ui.px(900), -2, Gravity.CENTER);
        addView(l, p);
    }
    private LoginForm form() { return form; }

    @Override public void focusFirst() { form.focus(); }
    @Override public boolean key(KeyEvent e) { return Start.mute(e); }
    @Override public boolean back() { if (!first) return false; done.on(null); return true; }
    @Override public void closed() { form.close(); super.closed(); }
}
