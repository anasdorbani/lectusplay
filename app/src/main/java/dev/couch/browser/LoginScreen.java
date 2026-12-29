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

    /** `had` is the name so far, empty for none. */
    LoginScreen(MainActivity app, int who, String name, String had, Done done) {
        super(app, null);
        theme();
        this.done = done;
        LinearLayout l = ui.column();
        l.addView(ui.title(name.isEmpty() ? "Password" : "Password for " + name, 68));
        android.widget.TextView t = ui.text("With it " + (name.isEmpty() ? "you sign" : name + " signs") + " in on any other device" + (tv.home.joined() ? "." : ", once this TV has a home."), 30, 500, Ui.SOFT);
        t.setLineSpacing(0, 1.3f);
        l.addView(t, ui.lp(-1, -2, 0, 22));
        LoginForm[] f = {null};
        f[0] = form = new LoginForm(app, had.isEmpty() ? name : had, "Save", true, (n, p) -> tv.ask(() -> { tv.home.login(who, n, p); return n; }, (x, why) -> {
            if (closed) return;
            if (why != null) { f[0].wrong(why instanceof Home.No ? why.getMessage() : tv.home.trouble()); return; }
            app.say(tv.home.joined() ? x + " can sign in now" : "Saved", R.drawable.ic_check, 4000);
            done.on(x);
        }));
        l.addView(form, ui.lp(620, -2, 0, 40));
        if (!had.isEmpty()) {
            View b = ui.button("Take it away", R.drawable.ic_trash, 76, Ui.GLASS, () -> tv.ask(() -> { tv.home.logout(who); return true; }, (x, why) -> {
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
    @Override public void closed() { form.close(); super.closed(); }
}
