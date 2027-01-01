package dev.couch.browser;

import android.annotation.SuppressLint;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.view.View;

/** A thin line that says how far something is. With the highlight it gets a knob, and left and right move it. */
@SuppressLint("ViewConstructor")
final class SoundLine extends View {
    private final Ui ui;
    private final Paint p = new Paint(Paint.ANTI_ALIAS_FLAG);
    private float part;
    SoundLine(MainActivity app) { super(app); ui = app.ui; Ui.press(this); setOnFocusChangeListener((v, on) -> invalidate()); }
    void part(float f) { f = Math.max(0, Math.min(1, f)); if (Math.abs(f - part) * getWidth() < .5f && f != 0) return; part = f; invalidate(); }
    @Override protected void onDraw(Canvas c) {
        float pad = ui.px(14), w = getWidth() - 2 * pad, y = getHeight() / 2f, h = ui.px(isFocused() ? 5 : 3);
        p.setColor(0x38FFFFFF);
        c.drawRoundRect(pad, y - h, pad + w, y + h, h, h, p);
        p.setColor(Ui.HI);
        c.drawRoundRect(pad, y - h, pad + w * part, y + h, h, h, p);
        if (isFocused()) { p.setColor(Ui.TEXT); c.drawCircle(pad + w * part, y, ui.px(13), p); }
    }
}
