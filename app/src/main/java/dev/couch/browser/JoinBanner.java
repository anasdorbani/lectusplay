package dev.couch.browser;

import android.annotation.SuppressLint;
import android.graphics.drawable.GradientDrawable;
import android.os.SystemClock;
import android.view.Gravity;
import android.view.KeyEvent;
import android.view.View;
import android.view.animation.PathInterpolator;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.TextView;

/**
 * The small banner at the top right: somebody wants to join, or has joined. It lies over everything, a film too, and stops nothing.
 * Over a film it leaves the remote alone and says which key opens the answers; elsewhere it has them open at once.
 */
@SuppressLint("ViewConstructor")
@androidx.media3.common.util.UnstableApi
final class JoinBanner extends FrameLayout {
    interface Answer { void on(boolean in); }

    private final MainActivity app;
    private final Ui ui;
    private final LinearLayout keys;
    private final TextView under;
    private final TextView[] buttons = new TextView[2];
    private final Answer answer;
    private final Runnable away;
    private final String where;
    private View before;
    private long opened;
    private boolean over;

    /** Without a question it only tells something: `ask` is null then. */
    JoinBanner(MainActivity app, String title, int icon, Home.Ask ask, String no, Answer answer, Runnable away) {
        super(app);
        this.app = app;
        this.answer = answer;
        this.away = away;
        ui = app.ui;
        final boolean room = ask != null && "room".equals(ask.kind);
        where = ask == null ? "" : room ? ask.name : "The same number is on " + ("tv".equals(ask.kind) ? "the TV" : "computer".equals(ask.kind) ? "the computer" : "tablet".equals(ask.kind) ? "the tablet" : "browser".equals(ask.kind) ? "the browser" : "the phone");
        LinearLayout box = ui.column();
        GradientDrawable g = ui.round(0xFF1A1426, 30);
        g.setStroke(ui.px(2), 0x1AFFFFFF);
        box.setBackground(g);
        box.setPadding(ui.px(30), ui.px(24), ui.px(30), ui.px(24));
        LinearLayout l = ui.line();
        FrameLayout round = new FrameLayout(app);
        round.setBackground(ui.round(Ui.alpha(Ui.HI, 0x8C), 38));
        round.addView(ui.icon(icon, Ui.TEXT), new LayoutParams(ui.px(42), ui.px(42), Gravity.CENTER));
        l.addView(round, ui.lp(76, 76, 0, 0));
        LinearLayout w = ui.column();
        TextView t = ui.text(title, 30, 700, Ui.TEXT);
        t.setMaxLines(2);
        t.setEllipsize(android.text.TextUtils.TruncateAt.END);
        w.addView(t);
        LinearLayout b = ui.line();
        View key = keyCap();
        key.setTag("key");
        b.addView(key, ui.lp(46, 32, 0, 0));
        under = ui.text("Menu to answer", 25, 500, Ui.SOFT);
        b.addView(under, ui.lp(-2, -2, 12, 0));
        if (ask != null) w.addView(b, ui.lp(-2, -2, 0, 8));
        LinearLayout.LayoutParams p = ask == null ? ui.lp(-2, -2, 24, 0) : new LinearLayout.LayoutParams(0, -2, 1);
        p.leftMargin = ui.px(24);
        p.rightMargin = ui.px(ask == null ? 12 : 24);
        l.addView(w, p);
        if (room) under.setText(ask.name + ", Menu to answer");
        if (ask != null && !room) l.addView(ui.text(ask.match, 58, 700, Ui.TEXT));
        box.addView(l, ui.lp(-1, -2, 0, 0));
        keys = ui.line();
        if (ask != null) {
            buttons[0] = ui.pill(room ? "Watch too" : "Let it in", 68, 27, Ui.GLASS, Ui.TEXT, () -> press(true));
            buttons[1] = ui.pill(no, 68, 27, Ui.GLASS, Ui.TEXT, () -> press(false));
            keys.addView(buttons[0], new LinearLayout.LayoutParams(0, ui.px(68), 1));
            LinearLayout.LayoutParams q = new LinearLayout.LayoutParams(-2, ui.px(68));
            q.leftMargin = ui.px(18);
            keys.addView(buttons[1], q);
        }
        keys.setVisibility(GONE);
        box.addView(keys, ui.lp(-1, -2, 0, 24));
        LayoutParams at = new LayoutParams(ask == null ? -2 : ui.px(720), -2, Gravity.TOP | Gravity.END);
        at.topMargin = ui.px(46);
        at.rightMargin = ui.px(58);
        addView(box, at);
        // Over pages that are opened later, too.
        setTranslationZ(ui.px(60));
        setAccessibilityLiveRegion(ACCESSIBILITY_LIVE_REGION_ASSERTIVE);
        setContentDescription(ask == null ? title : title + ". " + ask.match.replaceAll("(.)", "$1 "));
        box.setTranslationX(ui.px(120));
        box.setAlpha(0);
        box.animate().translationX(0).alpha(1).setDuration(260).setInterpolator(new PathInterpolator(.22f, .8f, .24f, 1)).start();
    }

    /** What the Menu key of the remote looks like. */
    private View keyCap() {
        FrameLayout f = new FrameLayout(app);
        f.setBackground(ui.round(0x33FFFFFF, 16));
        f.addView(ui.icon(R.drawable.ic_menu, Ui.TEXT), new LayoutParams(ui.px(22), ui.px(22), Gravity.CENTER));
        return f;
    }

    boolean open() { return keys.getVisibility() == VISIBLE; }

    /** The answers, with the highlight on "Let it in". */
    void ask() {
        if (open() || answer == null || over) return;
        opened = SystemClock.uptimeMillis();
        before = app.focused();
        findViewWithTag("key").setVisibility(GONE);
        ((LinearLayout.LayoutParams) under.getLayoutParams()).leftMargin = 0;
        under.setText(where);
        keys.setVisibility(VISIBLE);
        buttons[0].requestFocus();
    }

    /** True when the key was for the banner. */
    boolean key(KeyEvent e) {
        int k = e.getKeyCode();
        boolean once = e.getAction() == KeyEvent.ACTION_DOWN && e.getRepeatCount() == 0;
        if (over || answer == null) return false;
        if (!open()) {
            if (k != KeyEvent.KEYCODE_MENU) return false;
            if (once) ask();
            return true;
        }
        // A page that was drawn anew took the highlight: it comes back with the next arrow.
        boolean here = buttons[0].hasFocus() || buttons[1].hasFocus();
        switch (k) {
            case KeyEvent.KEYCODE_DPAD_LEFT: if (once) buttons[0].requestFocus(); return true;
            case KeyEvent.KEYCODE_DPAD_RIGHT: if (once) buttons[here ? 1 : 0].requestFocus(); return true;
            case KeyEvent.KEYCODE_DPAD_UP: case KeyEvent.KEYCODE_DPAD_DOWN: if (once && !here) buttons[0].requestFocus(); return true;
            case KeyEvent.KEYCODE_DPAD_CENTER: case KeyEvent.KEYCODE_ENTER: case KeyEvent.KEYCODE_NUMPAD_ENTER:
                // It may come up just as somebody presses OK for something else: that press does not count.
                if (once && here && SystemClock.uptimeMillis() - opened > 700) { app.eat(); press(buttons[0].hasFocus()); }
                return true;
            case KeyEvent.KEYCODE_BACK: case KeyEvent.KEYCODE_ESCAPE: case KeyEvent.KEYCODE_MENU:
                if (once) { app.eat(); close(); away.run(); }
                return true;
        }
        return false;
    }

    private void press(boolean in) { if (over) return; close(); answer.on(in); }

    /** It slides out, and the highlight goes back to where it was. */
    void close() {
        if (over) return;
        over = true;
        boolean had = hasFocus();
        for (View b : buttons) if (b != null) b.setFocusable(false);
        if (had && app.panel() == null) { if (before != null && before.isAttachedToWindow() && before.isShown()) before.requestFocus(); else app.focusScreen(); }
        getChildAt(0).animate().translationX(ui.px(120)).alpha(0).setDuration(180).withEndAction(() -> app.gone(this)).start();
    }
}
