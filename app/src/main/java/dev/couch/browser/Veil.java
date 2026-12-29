package dev.couch.browser;

import android.animation.ValueAnimator;
import android.annotation.SuppressLint;
import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.RectF;
import android.view.View;
import android.view.animation.PathInterpolator;

/**
 * Lies between the picture of live TV and the page over it: the edges of the picture melt into black, and black covers it until it is there.
 * It also moves the picture between its place on the page and the whole screen. The picture keeps its full size all the time and is only scaled,
 * so nothing is cut and the player never notices.
 */
@SuppressLint("ViewConstructor")
final class Veil extends View {
    static final PathInterpolator EASE = new PathInterpolator(0.22f, 0.8f, 0.24f, 1);
    static final int MOVE = 340;
    private static final int W = 160, H = 90;
    private static Bitmap edges;
    private final Paint paint = new Paint(Paint.FILTER_BITMAP_FLAG), black = new Paint();
    private final RectF box = new RectF();
    private View picture;
    /** Left, top and width as parts of the screen, how soft the edges are, and how much is covered. */
    private final float[] now = {0, 0, 1, 0};
    private float cover = 1;
    private ValueAnimator moving, covering;

    Veil(Context c) {
        super(c);
        setFocusable(false);
        paint.setColor(0xFF000000);
        if (edges == null) edges = edges();
    }

    void picture(View v) { picture = v; v.setPivotX(0); v.setPivotY(0); put(); }

    private static float soft(float v) { float t = Math.max(0, Math.min(1, v)); return t * t * (3 - 2 * t); }

    private static Bitmap edges() {
        byte[] a = new byte[W * H];
        for (int y = 0; y < H; y++) for (int x = 0; x < W; x++) {
            float left = soft(x / (W - 1f) / 0.36f), low = soft((1 - y / (H - 1f)) / 0.46f);
            a[y * W + x] = (byte) Math.round(255 * (1 - left * low));
        }
        Bitmap b = Bitmap.createBitmap(W, H, Bitmap.Config.ALPHA_8);
        java.nio.ByteBuffer all = java.nio.ByteBuffer.allocate(b.getRowBytes() * H);
        for (int y = 0; y < H; y++) { all.position(y * b.getRowBytes()); all.put(a, y * W, W); }
        all.rewind();
        b.copyPixelsFromBuffer(all);
        return b;
    }

    /** To this place. With soft edges it is part of the page, without them it is the whole screen. */
    void to(float left, float top, float width, boolean soft, boolean slowly) {
        float[] want = {left, top, width, soft ? 1 : 0}, was = now.clone();
        if (moving != null) moving.cancel();
        if (!slowly || !isAttachedToWindow() || java.util.Arrays.equals(want, was)) { System.arraycopy(want, 0, now, 0, 4); put(); return; }
        moving = ValueAnimator.ofFloat(0, 1);
        moving.setDuration(MOVE);
        moving.setInterpolator(EASE);
        moving.addUpdateListener(v -> { float t = (float) v.getAnimatedValue(); for (int i = 0; i < 4; i++) now[i] = was[i] + (want[i] - was[i]) * t; put(); });
        moving.start();
    }

    void cover(boolean on, int ms) {
        float want = on ? 1 : 0;
        if (covering != null) covering.cancel();
        if (ms == 0 || !isAttachedToWindow() || cover == want) { cover = want; invalidate(); return; }
        covering = ValueAnimator.ofFloat(cover, want);
        covering.setDuration(ms);
        covering.addUpdateListener(v -> { cover = (float) v.getAnimatedValue(); invalidate(); });
        covering.start();
    }

    @Override protected void onSizeChanged(int w, int h, int a, int b) { put(); }

    private void put() {
        invalidate();
        if (picture == null || getWidth() == 0) return;
        picture.setScaleX(now[2]);
        picture.setScaleY(now[2]);
        picture.setTranslationX(now[0] * getWidth());
        picture.setTranslationY(now[1] * getHeight());
    }

    @Override public boolean hasOverlappingRendering() { return false; }

    @Override protected void onDraw(Canvas c) {
        int w = getWidth(), h = getHeight();
        box.set(now[0] * w, now[1] * h, (now[0] + now[2]) * w, (now[1] + now[2]) * h);
        if (cover < 1 && now[3] > 0) {
            int a = Math.round(255 * now[3]);
            paint.setAlpha(a);
            c.drawBitmap(edges, null, box, paint);
            black.setColor(a << 24);                                // the picture may be a moment behind while it moves
            float more = w / 40f;
            c.drawRect(box.left - more, box.top, box.left, box.bottom + more, black);
            c.drawRect(box.left, box.bottom, box.right, box.bottom + more, black);
        }
        if (cover > 0) { black.setColor(Math.round(255 * cover) << 24); c.drawRect(box, black); }
    }
}
