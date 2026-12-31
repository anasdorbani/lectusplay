package dev.couch.browser;

import android.annotation.SuppressLint;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.TextView;

import java.util.Locale;

/** Where a skip on a web page will land: the player's line, with the time under it. */
@SuppressLint("ViewConstructor")
final class SeekBarView extends LinearLayout {
    private final TextView time;
    private final View line;
    private float part;

    SeekBarView(MainActivity app) {
        super(app);
        final Ui ui = app.ui;
        setOrientation(VERTICAL);
        setBackground(ui.round(Ui.alpha(Ui.INK, 0xB3), 28));      // a page can have any colour
        setPadding(ui.px(32), ui.px(18), ui.px(32), ui.px(26));
        time = ui.text("", 28, 600, Ui.TEXT);
        final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
        line = new View(app) {
            @Override protected void onDraw(Canvas c) { line(c, paint, ui, ui.px(16), getWidth() - ui.px(16), getHeight() / 2f, part, 0, 0, null, ui.px(13)); }
        };
        addView(line, new LayoutParams(-1, ui.px(40)));
        addView(time, ui.lp(-2, -2, 16, 6));
    }

    void set(int seconds, int length) {
        String s = clock(seconds);
        android.text.SpannableString x = new android.text.SpannableString(s + " / " + clock(length));
        x.setSpan(new android.text.style.ForegroundColorSpan(Ui.SOFT), s.length(), x.length(), 0);
        time.setText(x);
        part = length <= 0 ? 0 : Math.min(1f, seconds / (float) length);
        line.invalidate();
    }

    /** The line of the player and of web pages: thin, what is loaded a little lighter, a white knob where it is. */
    static void line(Canvas c, Paint paint, Ui ui, float l, float r, float mid, float at, float from, float to, float[] cuts, float knob) {
        float h = ui.px(4), w = r - l, x = l + w * at;
        paint.setColor(0x4DFFFFFF);
        c.drawRoundRect(l, mid - h, r, mid + h, h, h, paint);
        if (to > from) {
            // In front of the knob it starts at the knob's edge, or a minute of a long film would hide behind it.
            float end = to > at ? Math.min(r, l + w * to + knob) : l + w * to;
            paint.setColor(0x73FFFFFF);
            c.drawRoundRect(l + w * from, mid - h, end, mid + h, h, h, paint);
        }
        paint.setColor(Ui.LINE);
        c.drawRoundRect(l, mid - h, Math.max(x, l + h), mid + h, h, h, paint);
        // Small gaps where a chapter begins.
        paint.setColor(0xFF000000);
        if (cuts != null) for (float f : cuts) c.drawRect(l + w * f - ui.px(2), mid - h, l + w * f + ui.px(3), mid + h, paint);
        paint.setColor(Ui.TEXT);
        c.drawCircle(x, mid, knob, paint);
    }

    static String clock(int s) {
        return s >= 3600 ? String.format(Locale.US, "%d:%02d:%02d", s / 3600, s / 60 % 60, s % 60)
                : String.format(Locale.US, "%d:%02d", s / 60, s % 60);
    }
}
