package dev.couch.browser;

import android.animation.ValueAnimator;
import android.annotation.SuppressLint;
import android.graphics.Canvas;
import android.graphics.ColorFilter;
import android.graphics.LinearGradient;
import android.graphics.Matrix;
import android.graphics.Paint;
import android.graphics.PixelFormat;
import android.graphics.RectF;
import android.graphics.Shader;
import android.graphics.drawable.Drawable;
import android.os.SystemClock;
import android.view.View;

import java.util.ArrayList;
import java.util.List;

/** While something loads: grey shapes where the pictures and words will be, with a soft light passing over them from left to right. */
@SuppressLint("ViewConstructor")
final class Bones extends View {
    /** Nobody sees shapes for what is there at once. */
    private static final int WAIT = 120, PASS = 1500, REST = 300;
    private static final int GREY = 0x17FFFFFF, LIGHT = 0x30FFFFFF;

    private final Ui ui;
    private final List<RectF> boxes = new ArrayList<>();
    private final List<Float> round = new ArrayList<>();
    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Matrix place = new Matrix();
    private final Shader glow;
    private boolean on;

    Bones(MainActivity app) {
        super(app);
        ui = app.ui;
        glow = glow(ui);
        paint.setShader(glow);
        setFocusable(false);
        setAlpha(0);
        setVisibility(INVISIBLE);
    }

    private static Shader glow(Ui ui) { return new LinearGradient(0, 0, ui.px(760), 0, new int[]{GREY, LIGHT, GREY}, null, Shader.TileMode.CLAMP); }

    /** One light for the whole screen, so that all shapes look like one page. */
    private static void move(Ui ui, Matrix m, Shader s, int x, int y) {
        float part = Math.min(1, (SystemClock.uptimeMillis() % (PASS + REST)) / (float) PASS);
        m.setRotate(20);
        m.postTranslate(ui.px(-1100) + part * ui.px(3400) - x, -y);
        s.setLocalMatrix(m);
    }
    private static boolean still() { return android.os.Build.VERSION.SDK_INT >= 26 && !ValueAnimator.areAnimatorsEnabled(); }

    // ---------------------------------------------------------------- shapes, in the pixels of the design

    Bones box(int x, int y, int w, int h, int r) { boxes.add(new RectF(ui.px(x), ui.px(y), ui.px(x + w), ui.px(y + h))); round.add((float) ui.px(r)); return this; }
    Bones clear() { boxes.clear(); round.clear(); return this; }
    /** Lines of words, the last one shorter. */
    Bones words(int x, int y, int w, int lines, int step) { for (int i = 0; i < lines; i++) box(x, y + i * step, i == lines - 1 && lines > 1 ? w * 3 / 5 : w, 20, 10); return this; }
    /** Tiles beside each other, as the lists place them. */
    Bones tiles(int x, int y, int w, int h, int n) { for (int i = 0; i < n; i++) box(x + i * (w + 2 * Poster.GAP), y, w, h, 18); return this; }
    /** A name and a row of tiles below it. */
    Bones shelf(int y, int w, int h) { box(Ui.LEFT, y + 7, 210, 22, 11); return tiles(Ui.LEFT, y + 48, w, h, 1 + (1920 - Ui.LEFT) / (w + 2 * Poster.GAP)); }
    /** The highlighted title, large. */
    Bones hero(int y) { box(Ui.LEFT, y + 12, 620, 62, 18); box(Ui.LEFT, y + 108, 400, 22, 11); return words(Ui.LEFT, y + 158, 900, 3, 40); }

    // ----------------------------------------------------------------

    void start() {
        if (on) return;
        on = true;
        animate().cancel();
        setVisibility(VISIBLE);
        animate().alpha(1).setStartDelay(WAIT).setDuration(180).withEndAction(null).start();
        invalidate();
    }

    /** What it stood for is there. True when the shapes were seen, so that it should come in softly. */
    boolean stop() {
        if (!on) return false;
        on = false;
        boolean seen = getAlpha() > 0.05f;
        animate().cancel();
        if (!seen) { setAlpha(0); setVisibility(INVISIBLE); return false; }
        animate().alpha(0).setStartDelay(0).setDuration(200).withEndAction(() -> { if (!on) setVisibility(INVISIBLE); }).start();
        return true;
    }

    boolean on() { return on; }

    /** Ends the shapes and lets what was loaded fade in over them. */
    void stop(View... now) {
        if (!stop()) return;
        for (int i = 0; i < now.length; i++) {
            now[i].setAlpha(0);
            now[i].animate().alpha(1).setStartDelay(i * 60L).setDuration(220).start();
        }
    }

    @Override protected void onDraw(Canvas c) {
        move(ui, place, glow, 0, 0);
        for (int i = 0; i < boxes.size(); i++) c.drawRoundRect(boxes.get(i), round.get(i), round.get(i), paint);
        if (on && !still()) postInvalidateOnAnimation();
    }

    /** The same for one tile whose picture is on its way. */
    static final class Tile extends Drawable {
        private final Ui ui;
        private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
        private final Matrix place = new Matrix();
        private final Shader glow;
        private final RectF box = new RectF();
        private final int[] at = new int[2];
        private final long since = SystemClock.uptimeMillis();
        Tile(Ui ui) { this.ui = ui; glow = glow(ui); paint.setShader(glow); }
        @Override public void draw(Canvas c) {
            Callback v = getCallback();
            boolean moves = v instanceof View && !still() && SystemClock.uptimeMillis() - since < 20000;       // a picture that never comes keeps nobody busy
            if (v instanceof View) ((View) v).getLocationOnScreen(at);
            move(ui, place, glow, at[0], at[1]);
            box.set(getBounds());
            c.drawRoundRect(box, ui.px(18), ui.px(18), paint);
            if (moves) ((View) v).postInvalidateOnAnimation();
        }
        @Override public void getOutline(android.graphics.Outline o) { o.setRoundRect(getBounds(), ui.px(18)); o.setAlpha(0); }
        @Override public void setAlpha(int a) { }
        @Override public void setColorFilter(ColorFilter f) { }
        @Override public int getOpacity() { return PixelFormat.TRANSLUCENT; }
    }
}
