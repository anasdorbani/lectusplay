package dev.couch.browser;

import android.animation.ValueAnimator;
import android.annotation.SuppressLint;
import android.graphics.Bitmap;
import android.graphics.BitmapShader;
import android.graphics.Canvas;
import android.graphics.Matrix;
import android.graphics.Paint;
import android.graphics.RectF;
import android.graphics.Shader;
import android.view.View;

/**
 * The large artwork behind a page, melting into black at the left and the bottom, and the light it casts on the whole page:
 * the page is black, and what is highlighted lights it. Made for a small graphics chip: one picture, one ready-made fade
 * and one tiny blurred copy stretched over the page, no live blur and no layers.
 */
@SuppressLint("ViewConstructor")
final class Backdrop extends View {
    /** A picture ready to draw, and its light. */
    static final class Art {
        final Bitmap picture, light;
        final boolean tall;
        final int tone;
        private BitmapShader shader;
        Art(Bitmap picture, Bitmap light, boolean tall, int tone) { this.picture = picture; this.light = light; this.tall = tall; this.tone = tone; }
    }

    private static final int W = 192, H = 82;
    /** How far down the picture goes; the light goes on to the bottom. */
    private static final int LOW = 820;
    private static Bitmap normal, strong, glow;
    private final Paint paint = new Paint(Paint.FILTER_BITMAP_FLAG), tint = new Paint(Paint.FILTER_BITMAP_FLAG), round = new Paint(Paint.ANTI_ALIAS_FLAG | Paint.FILTER_BITMAP_FLAG);
    private final Matrix fit = new Matrix();
    private final RectF box = new RectF(), card = new RectF();
    private final Ui ui;
    private final Bitmap fade;
    private final boolean more;
    private Art now, old;
    /** No standing poster: the page has pictures there. */
    boolean plain;
    private float mix = 1, dim = 1;
    private ValueAnimator run;

    /** Strong: for pages with a list on top of the picture. */
    Backdrop(MainActivity app, boolean more) {
        super(app);
        ui = app.ui;
        this.more = more;
        if (more && strong == null) strong = fade(true); else if (!more && normal == null) normal = fade(false);
        fade = more ? strong : normal;
        tint.setColor(Ui.INK);
        shine.setXfermode(new android.graphics.PorterDuffXfermode(android.graphics.PorterDuff.Mode.ADD));
        if (glow == null) glow = glow();
        setFocusable(false);
    }

    // ---------------------------------------------------------------- the light

    private static final int LW = 64, LH = 36;
    private final Paint shine = new Paint(Paint.FILTER_BITMAP_FLAG);
    /** Either a picture's own light, or one plain colour, or 0 for none. */
    private Bitmap light, lightWas;
    private int tone, toneWas, wanted;
    private float turn = 1;
    private ValueAnimator turning;

    /** How strong the light is at a spot: it comes from the upper right, where the picture is, and leaves the menu dark. */
    private static float falls(float x, float y) { return soft(0.05f, 0.62f, x) * (1 - 0.62f * soft(0.3f, 1, y)); }

    private static Bitmap glow() {
        int[] p = new int[LW * LH];
        for (int y = 0; y < LH; y++) for (int x = 0; x < LW; x++) {
            float u = x / (LW - 1f), v = y / (LH - 1f), far = (float) Math.hypot((u - 0.82f) * 1.15f, v - 0.12f);
            p[y * LW + x] = Math.round(255 * falls(u, v) * (1 - soft(0.05f, 0.95f, far))) << 24 | 0xFFFFFF;
        }
        return Bitmap.createBitmap(p, LW, LH, Bitmap.Config.ARGB_8888);
    }

    /** Blurs a picture down to its light. Slow, so off the screen's thread. */
    static Bitmap light(Bitmap b, boolean tall) {
        // Only the upper part of a tall one, where faces and skies are.
        int w = b.getWidth(), h = Math.min(b.getHeight(), Math.max(1, tall ? w * 9 / 10 : b.getHeight()));
        Bitmap s = Bitmap.createBitmap(b, 0, 0, w, h);
        while (s.getWidth() > LW * 2) { Bitmap n = Bitmap.createScaledBitmap(s, s.getWidth() / 2, Math.max(1, s.getHeight() / 2), true); if (s != b && s != n) s.recycle(); s = n; }
        Bitmap n = Bitmap.createScaledBitmap(s, LW, LH, true);
        if (s != b && s != n) s.recycle();
        int[] p = new int[LW * LH];
        n.getPixels(p, 0, LW, 0, 0, LW, LH);
        if (n != b) n.recycle();
        for (int k = 0; k < 3; k++) { blur(p, LW, LH, 1, LW, 6); blur(p, LH, LW, LW, 1, 5); }
        float[] c = new float[3];
        for (int y = 0; y < LH; y++) for (int x = 0; x < LW; x++) {
            int i = y * LW + x;
            float u = x / (LW - 1f), v = y / (LH - 1f), m = falls(u, v);
            // Where the picture itself shows it needs no light on top.
            float down = v * 1080 / LOW;
            if (!tall && down < 1) m *= 1 - 0.9f * soft(0.32f, 0.84f, u) * (1 - soft(0.42f, 0.97f, down));
            android.graphics.Color.colorToHSV(p[i], c);
            float colourful = Math.min(1, c[1] * 1.8f);              // pale pictures would only make a grey fog, so they shine less
            c[1] = Math.min(0.92f, c[1] * (1.6f - 0.45f * colourful));
            c[2] = Math.min(0.52f, 0.08f + c[2] * 0.52f) * (0.38f + 0.62f * colourful) * m;       // a white poster must not take the words away
            // Only as solid as it is bright: the same on black, and a video under the page still shows through.
            int a = Math.round(255 * c[2]);
            c[2] = 1;
            p[i] = a == 0 ? 0 : android.graphics.Color.HSVToColor(a, c);
        }
        return Bitmap.createBitmap(p, LW, LH, Bitmap.Config.ARGB_8888);
    }

    /** One pass along lines of n pixels, step apart. */
    private static void blur(int[] p, int n, int lines, int step, int next, int r) {
        int[] o = new int[n];
        for (int l = 0; l < lines; l++) {
            int a = l * next, R = 0, G = 0, B = 0, d = 2 * r + 1;
            for (int i = -r; i <= r; i++) { int c = p[a + Math.max(0, Math.min(n - 1, i)) * step]; R += c >> 16 & 255; G += c >> 8 & 255; B += c & 255; }
            for (int i = 0; i < n; i++) {
                o[i] = 0xFF000000 | R / d << 16 | G / d << 8 | B / d;
                int in = p[a + Math.min(n - 1, i + r + 1) * step], out = p[a + Math.max(0, i - r) * step];
                R += (in >> 16 & 255) - (out >> 16 & 255); G += (in >> 8 & 255) - (out >> 8 & 255); B += (in & 255) - (out & 255);
            }
            for (int i = 0; i < n; i++) p[a + i * step] = o[i];
        }
    }

    /** The colour of what is highlighted, for the time without a picture. 0 is darkness. */
    void tone(int colour) { wanted = colour == 0 ? 0 : Ui.shine(colour); if (now == null) shine(true); }

    /** The light of a moving picture that somebody else shows on this page. Null: back to the plain colour. */
    void cast(Bitmap b) { cast = b; if (now == null) shine(true); }
    private Bitmap cast;
    /** The plain colour is weaker where a picture shows. */
    void weak(boolean on) { float to = on ? 0.2f : 1; if (to == much) return; much = to; invalidate(); }
    private float much = 1;

    private void shine(boolean slowly) {
        Bitmap b = now == null ? cast : now.light;
        int c = b == null ? wanted : 0;
        if (b == light && c == tone) return;
        if (turning != null) turning.cancel();
        lightWas = light; toneWas = tone;
        light = b; tone = c;
        turn = slowly && isAttachedToWindow() ? 0 : 1;
        invalidate();
        if (turn == 1) { lightWas = null; toneWas = 0; return; }
        turning = ValueAnimator.ofFloat(0, 1);
        turning.setDuration(750);
        turning.setInterpolator(new android.view.animation.DecelerateInterpolator(1.6f));
        turning.addUpdateListener(v -> { turn = (float) v.getAnimatedValue(); if (turn >= 1) { lightWas = null; toneWas = 0; } invalidate(); });
        turning.start();
    }

    /** The new light drifts in from the right while the old one goes out. */
    private void shine(Canvas c, Bitmap b, int colour, float much, float drift) {
        if (b == null && colour == 0 || much <= 0) return;
        Bitmap p = b != null ? b : glow;
        float s = 1.06f + 0.22f * drift, w = getWidth() * s, h = getHeight() * s;
        fit.setScale(w / p.getWidth(), h / p.getHeight());
        fit.postTranslate(getWidth() - w + getWidth() * 0.1f * drift, -h * 0.02f);
        shine.setAlpha(Math.round(255 * Math.min(1, much)));
        shine.setColorFilter(b != null ? null : new android.graphics.PorterDuffColorFilter(colour, android.graphics.PorterDuff.Mode.SRC_IN));
        c.drawBitmap(p, fit, shine);
    }

    /** How much of the page's colour covers each spot. */
    private static Bitmap fade(boolean more) {
        byte[] a = new byte[W * H];
        float[] across = new float[W];
        for (int x = 0; x < W; x++) across[x] = 1 - 0.96f * (1 - soft(0.32f, 0.84f, x / (W - 1f)));
        for (int y = 0; y < H; y++) {
            float v = y / (H - 1f), low = soft(0.42f, 0.97f, v), top = 0.6f * (1 - soft(0, 0.2f, v));      // the clock stays readable on white
            float down = (1 - low) * (1 - top) * (more ? 0.34f : 1);
            for (int x = 0; x < W; x++) a[y * W + x] = (byte) Math.round(255 * (1 - across[x] * down));
        }
        Bitmap b = Bitmap.createBitmap(W, H, Bitmap.Config.ALPHA_8);
        java.nio.ByteBuffer all = java.nio.ByteBuffer.allocate(b.getRowBytes() * H);
        for (int y = 0; y < H; y++) { all.position(y * b.getRowBytes()); all.put(a, y * W, W); }
        all.rewind();
        b.copyPixelsFromBuffer(all);
        return b;
    }

    private static float soft(float from, float to, float v) { float t = Math.max(0, Math.min(1, (v - from) / (to - from))); return t * t * (3 - 2 * t); }

    /** How long one picture melts into the next; a long one also when the next is ready at once. */
    int over = 260;
    /** Null takes the picture away. */
    void show(Art a, boolean slowly) {
        if (a == now) return;
        slowly |= over > 260;
        if (run != null) run.cancel();
        old = slowly ? now : null;
        now = a;
        mix = slowly ? 0 : 1;
        shine(slowly);
        invalidate();
        if (!slowly) return;
        run = ValueAnimator.ofFloat(0, 1);
        run.setDuration(over);
        run.addUpdateListener(v -> { mix = (float) v.getAnimatedValue(); if (mix >= 1) old = null; invalidate(); });
        run.start();
    }

    /** The page has gone down: the picture itself gets darker. Its fade stays whole, so it still ends without an edge. */
    void dim(boolean on) {
        float to = on ? 0.3f : 1;
        if (dimming != null) dimming.cancel();
        if (dim == to) return;
        if (!isAttachedToWindow()) { dim = to; return; }
        dimming = ValueAnimator.ofFloat(dim, to);
        dimming.setDuration(340);
        dimming.addUpdateListener(v -> { dim = (float) v.getAnimatedValue(); invalidate(); });
        dimming.start();
    }
    private ValueAnimator dimming;

    @Override public boolean hasOverlappingRendering() { return false; }

    @Override protected void onDraw(Canvas c) {
        box.set(0, 0, getWidth(), ui.px(LOW));
        boolean one = now != null && !now.tall, two = old != null && !old.tall;
        if (one || two) {
            c.save();
            c.clipRect(box);
            if (two) wide(c, old, (one ? 1 - (dim < 1 ? mix : 0) : 1 - mix) * dim);
            if (one) wide(c, now, mix * dim);
            c.drawBitmap(fade, null, box, tint);
            c.restore();
        }
        shine(c, lightWas, toneWas, (1 - turn) * (lightWas == null ? much : 1) * dim, 0);
        shine(c, light, tone, turn * (light == null ? much : 1) * dim, cast != null && lightWas != null ? 0 : 1 - turn);
        if (old != null) tall(c, old, (1 - mix) * dim);
        if (now != null) tall(c, now, mix * dim);
    }

    private void wide(Canvas c, Art a, float alpha) {
        Bitmap b = a.picture;
        // Fills the width; of what is too high, the upper part stays, where faces are.
        float s = Math.max(box.width() / b.getWidth(), box.height() / b.getHeight());
        fit.setScale(s, s);
        fit.postTranslate((box.width() - b.getWidth() * s) / 2, (box.height() - b.getHeight() * s) * 0.2f);
        paint.setAlpha(Math.round(255 * alpha));
        c.drawBitmap(b, fit, paint);
    }

    /** A poster stands at the right, whole. */
    private void tall(Canvas c, Art a, float alpha) {
        if (!a.tall || more || plain) return;
        float h = ui.px(456), w = Math.min(ui.px(520), h * a.picture.getWidth() / a.picture.getHeight());
        h = w * a.picture.getHeight() / a.picture.getWidth();
        float x = ui.px(1824) - w, y = ui.px(100);
        card.set(x, y, x + w, y + h);
        if (a.shader == null) {
            a.shader = new BitmapShader(a.picture, Shader.TileMode.CLAMP, Shader.TileMode.CLAMP);
            fit.setScale(w / a.picture.getWidth(), h / a.picture.getHeight());
            fit.postTranslate(x, y);
            a.shader.setLocalMatrix(fit);
        }
        round.setShader(a.shader);
        round.setAlpha(Math.round(255 * alpha));
        c.drawRoundRect(card, ui.px(22), ui.px(22), round);
    }
}
