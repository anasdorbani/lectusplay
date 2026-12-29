package dev.couch.browser;

import android.annotation.SuppressLint;
import android.graphics.drawable.Animatable2;
import android.graphics.drawable.AnimatedVectorDrawable;
import android.graphics.drawable.Drawable;
import android.view.View;
import android.widget.FrameLayout;
import android.widget.ImageView;

/** The opening: the logo puts itself together and flies to its place in the menu, while Home loads behind it. The system draws it on a thread of its own, so it stays smooth while the app is busy. The pictures come from design/brand/intro.py. */
@SuppressLint("ViewConstructor")
final class Intro extends FrameLayout {
    /** From the back to the front, and where each is, in units of 4 design pixels. The last number: painted that many times smaller, for what is soft or plain anyway. */
    private static final int[] PICTURES = {R.drawable.intro_night, R.drawable.intro_rings, R.drawable.intro_logo, R.drawable.intro_fly};
    private static final int[][] REGIONS = {{0, 0, 480, 270, 60}, {147, 32, 188, 188, 2}, {88, 104, 304, 74, 1}, {0, 8, 204, 158, 1}};
    /** What is behind is drawn again while the finished logo stands still, since its first picture takes long, and all of it is over at the end. */
    private static final int SEEN = 1620, OVER = 2520;
    private final AnimatedVectorDrawable[] runs = new AnimatedVectorDrawable[PICTURES.length];
    private final View under;
    private final Runnable gone;
    private boolean begun, leaving;
    /** The page has no menu for the logo to fly to: the opening ends where the logo stands, and the page comes in there. */
    private final boolean stays;

    Intro(MainActivity app, View under, boolean stays, Runnable gone) {
        super(app);
        this.under = under;
        this.gone = gone;
        this.stays = stays;
        for (int i = 0; i < PICTURES.length; i++) {
            int[] r = REGIONS[i];
            ImageView v = new ImageView(app);
            v.setImageDrawable(runs[i] = (AnimatedVectorDrawable) app.getDrawable(PICTURES[i]));
            v.setScaleType(ImageView.ScaleType.FIT_XY);
            v.setPivotX(0);
            v.setPivotY(0);
            v.setScaleX(r[4]);
            v.setScaleY(r[4]);
            addView(v, app.ui.at(r[0] * 4, r[1] * 4, r[2] * 4 / r[4], r[3] * 4 / r[4]));
        }
        // It can begin late while Home is being built, so its own end counts and not the clock.
        runs[3].registerAnimationCallback(new Animatable2.AnimationCallback() { @Override public void onAnimationEnd(Drawable d) { end(); } });
        setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS);
        under.setAlpha(0);                                          // nobody can see it yet, so the graphics chip need not draw it
    }

    @Override protected void dispatchDraw(android.graphics.Canvas c) {
        super.dispatchDraw(c);
        if (begun) return;
        begun = true;                                               // counted from the first picture on, however long the app took
        post(() -> { for (AnimatedVectorDrawable r : runs) r.start(); });
        postDelayed(() -> under.setAlpha(1), SEEN);
        if (stays) postDelayed(() -> leave(300), SEEN + 60);
        postDelayed(this::end, OVER + 2000);                        // only if the system never says it is over
    }

    private void end() { if (!leaving) { leaving = true; under.setAlpha(1); gone.run(); } }

    /** Any key ends it. */
    void skip() { leave(140); }
    private void leave(int ms) { if (!leaving) { leaving = true; under.setAlpha(1); animate().alpha(0).setDuration(ms).withEndAction(gone).start(); } }
}
