package dev.couch.browser;

import android.annotation.SuppressLint;
import android.view.Gravity;
import android.view.KeyEvent;
import android.widget.LinearLayout;

/** Their time is over: somebody else can watch, or the admin gives a little more. */
@SuppressLint("ViewConstructor")
final class TimeUpScreen extends Page {
    private final LinearLayout ways;

    TimeUpScreen(MainActivity app) {
        super(app, null);
        final Tv.Person me = tv.me();
        LinearLayout c = ui.column();
        c.setGravity(Gravity.CENTER_HORIZONTAL);
        c.addView(new Faces.Face(app, me.face, me.color), ui.lp(250, 250, 0, 0));
        c.addView(ui.title("That\u2019s it for today", 76), ui.lp(-2, -2, 0, 40));
        ways = ui.line();
        ways.addView(ui.pill("Someone else", 84, 32, Ui.GLASS, Ui.TEXT, () -> app.show(new WhoScreen(app, true))), ui.lp(-2, 84, 0, 0));
        ways.addView(ui.button("30 minutes more", R.drawable.ic_padlock, 84, Ui.GLASS, () -> app.askAdmin("It gives " + me.name + " 30 minutes more.", () -> {
            tv.limits(me.id).give(tv, me.id, System.currentTimeMillis(), 30);
            app.showHome();
        })), ui.lp(-2, 84, 18, 0));
        Ui.closeEnds(ways);
        c.addView(ways, ui.lp(-2, -2, 0, 40));
        addView(c, new LayoutParams(-2, -2, Gravity.CENTER));
    }

    @Override public boolean key(KeyEvent e) { return Start.mute(e); }
    @Override public boolean back() { app.finish(); return true; }
    @Override public void focusFirst() { ways.getChildAt(0).requestFocus(); }
}
