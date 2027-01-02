package dev.couch.browser;

import android.annotation.SuppressLint;
import android.content.Context;
import android.graphics.BitmapFactory;
import android.graphics.Canvas;
import android.graphics.LinearGradient;
import android.graphics.Paint;
import android.graphics.Shader;
import android.view.KeyEvent;
import android.view.View;
import android.view.animation.DecelerateInterpolator;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;

/** The very first page: posters, and two ways to begin. */
@SuppressLint("ViewConstructor")
final class WelcomeScreen extends Page {
    private final LinearLayout ways;

    WelcomeScreen(MainActivity app) {
        super(app, null);
        ImageView wall = new ImageView(app);
        wall.setScaleType(ImageView.ScaleType.CENTER_CROP);
        wall.setAlpha(0f);
        addView(wall, new LayoutParams(-1, -1));
        addView(new Shade(app), new LayoutParams(-1, -1));
        // Read off the screen's thread, since the opening runs meanwhile. It drifts into place once and then stands still, which costs nothing.
        tv.ask(() -> { BitmapFactory.Options o = new BitmapFactory.Options(); o.inPreferredConfig = android.graphics.Bitmap.Config.RGB_565; o.inScaled = false; return BitmapFactory.decodeResource(app.getResources(), R.drawable.wall, o); }, (b, why) -> {
            if (closed || b == null) return;
            wall.setImageBitmap(b);
            wall.setScaleX(1.04f);
            wall.setScaleY(1.04f);
            wall.setTranslationX(ui.px(18));
            wall.animate().alpha(0.75f).scaleX(1).scaleY(1).translationX(0).setDuration(1600).setInterpolator(new DecelerateInterpolator(1.6f)).start();
        });
        LinearLayout logo = ui.line();
        ImageView sign = new ImageView(app);
        sign.setImageResource(R.drawable.brand);
        logo.addView(sign, ui.lp(78, 62, 0, 0));
        logo.addView(ui.title("LectusPlay", 50), ui.lp(-2, -2, 9, 0));
        addView(logo, ui.at(125, 528, -2, 66));
        TextView t = ui.title("Everything you watch,\nin one place", 84);
        t.setLineSpacing(ui.px(94) - t.getPaint().getFontMetricsInt(null), 1);
        addView(t, ui.at(125, 628, -2, -2));
        ways = ui.line();
        ways.addView(ui.pill("Get started", 80, 29, Ui.GLASS, Ui.TEXT, () -> Start.begin(app)), ui.lp(-2, 80, 0, 0));
        ways.addView(ui.pill("Sign in to my home", 80, 29, Ui.GLASS, Ui.TEXT, () -> Start.join(app)), ui.lp(-2, 80, 14, 0));
        Ui.closeEnds(ways);
        for (int i = 0; i < 2; i++) { menu(ways.getChildAt(i)); ways.getChildAt(i).setNextFocusDownId(ways.getChildAt(i).getId()); }
        addView(ways, ui.at(125, 860, -2, 80));
        addView(ui.text("By starting you agree to the terms of use. Add only what you have the right to watch. Settings, About has the terms and privacy.", 22, 500, Ui.DIM), ui.at(125, 966, -2, -2));
    }

    /** Black under the words, and along the lower edge. */
    private static final class Shade extends View {
        private final Paint across = new Paint(), up = new Paint();
        Shade(Context c) { super(c); }
        @Override protected void onSizeChanged(int w, int h, int a, int b) {
            across.setShader(new LinearGradient(0, 0, w, 0, new int[]{0xFF000000, 0xFF000000, 0xDB000000, 0x1A000000, 0x1A000000}, new float[]{0, 0.08f, 0.34f, 0.8f, 1}, Shader.TileMode.CLAMP));
            up.setShader(new LinearGradient(0, h, 0, h * 0.6f, 0xFF000000, 0, Shader.TileMode.CLAMP));
        }
        @Override protected void onDraw(Canvas c) { c.drawPaint(across); c.drawRect(0, getHeight() * 0.6f, getWidth(), getHeight(), up); }
        @Override public boolean hasOverlappingRendering() { return false; }
    }

    @Override public boolean key(KeyEvent e) { return Start.mute(e); }
    /** Nothing is before this. */
    @Override public boolean back() { app.finish(); return true; }
    @Override public void focusFirst() { ways.getChildAt(0).requestFocus(); }
}
