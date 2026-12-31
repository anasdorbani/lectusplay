package dev.couch.browser;

import android.annotation.SuppressLint;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.Path;
import android.view.View;

import java.util.Collections;
import java.util.List;

/** What is coming in and what is playing, over the picture. Drawn in one go, because it changes twice a second. */
@SuppressLint("ViewConstructor")
final class Readout extends View {
    static final int W = 1130, H = 420;
    private static final int ROW = 37;
    private final Ui ui;
    private final Paint p = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Path path = new Path();
    private List<String[]> net = Collections.emptyList(), film = Collections.emptyList();
    private float[] speed = new float[0];
    private float needs;
    private String why;

    Readout(MainActivity app) { super(app); ui = app.ui; setBackground(ui.round(0xE6000000, 28)); }

    void show(List<String[]> net, List<String[]> film, float[] speed, long needs, String why) { this.why = why; this.net = net; this.film = film; this.speed = speed; this.needs = needs; invalidate(); }

    private void rows(Canvas c, List<String[]> l, int x, int y, int name, int room) {
        for (String[] s : l) {
            p.setTextSize(ui.px(24));
            p.setTypeface(ui.face(500));
            p.setColor(Ui.DIM);
            c.drawText(s[0], ui.px(x), ui.px(y), p);
            p.setTypeface(ui.face(600));
            p.setColor(s.length > 2 ? Loading.WARN : Ui.TEXT);
            String v = s[1];
            int n = p.breakText(v, true, ui.px(room - name), null);
            c.drawText(n < v.length() ? v.substring(0, Math.max(0, n - 1)) + "\u2026" : v, ui.px(x + name), ui.px(y), p);
            y += ROW;
        }
    }

    @Override protected void onDraw(Canvas c) {
        float x = ui.px(32), y = ui.px(28), w = ui.px(W - 64), h = ui.px(62), top = needs * 1.25f;
        for (float s : speed) top = Math.max(top, s);
        if (speed.length > 1 && top > 0) {
            path.rewind();
            path.moveTo(x, y + h);
            for (int i = 0; i < speed.length; i++) path.lineTo(x + w * i / (speed.length - 1), y + h - h * speed[i] / top);
            path.lineTo(x + w, y + h);
            path.close();
            p.setColor(0x8C5BB8E8);
            c.drawPath(path, p);
            if (needs > 0) { p.setColor(0xCCFFFFFF); float at = y + h - h * needs / top; c.drawRect(x, at, x + w, at + ui.px(2), p); }
        }
        p.setColor(0x33FFFFFF);
        c.drawRect(x, y + h, x + w, y + h + ui.px(2), p);
        rows(c, net, 32, 134, 166, 600);
        rows(c, film, 660, 134, 140, W - 660 - 24);
        if (why == null) return;
        p.setTextSize(ui.px(24));
        p.setTypeface(ui.face(600));
        p.setColor(Ui.TEXT);
        c.drawText(why, x, ui.px(134 + 7 * ROW), p);
    }
}
