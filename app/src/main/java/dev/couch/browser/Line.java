package dev.couch.browser;

import android.annotation.SuppressLint;
import android.graphics.Bitmap;
import android.graphics.Color;
import android.view.View;
import android.view.ViewGroup;
import android.widget.FrameLayout;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;

/** One row of a list: picture, two lines of words, and something on the right. White when highlighted. */
@SuppressLint("ViewConstructor")
final class Line extends LinearLayout {
    interface Focus { void on(boolean on); }
    private final MainActivity app;
    private final Ui ui;
    final TextView title, sub, right;
    private final FrameLayout art;
    private final ImageView picture;
    private TextView letter;
    private final View track, done;
    private final int rest;
    private int pictureWidth;
    Focus focus;
    private boolean hint;
    private Ui.Switch flip;

    Line(MainActivity app, int rest) {
        super(app);
        this.app = app;
        this.rest = rest;
        ui = app.ui;
        setGravity(android.view.Gravity.CENTER_VERTICAL);
        Ui.press(this);
        setPadding(ui.px(20), 0, ui.px(32), 0);
        art = new FrameLayout(app);
        art.setClipToOutline(true);
        picture = new ImageView(app);
        picture.setScaleType(ImageView.ScaleType.CENTER_CROP);
        art.addView(picture, new FrameLayout.LayoutParams(-1, -1));
        art.setVisibility(GONE);
        addView(art, ui.lp(164, 92, 0, 0));
        LinearLayout words = ui.column();
        title = ui.text("", 30, 600, Ui.TEXT);
        sub = ui.text("", 24, 500, Ui.DIM);
        Ui.oneLine(title);
        Ui.oneLine(sub);
        words.addView(title);
        words.addView(sub, ui.lp(-1, -2, 0, 5));
        FrameLayout bar = new FrameLayout(app);
        track = new View(app);
        done = new View(app);
        bar.addView(track, new FrameLayout.LayoutParams(ui.px(420), ui.px(6)));
        bar.addView(done, new FrameLayout.LayoutParams(0, ui.px(6)));
        track.setVisibility(GONE);
        done.setVisibility(GONE);
        bar.setVisibility(GONE);                                    // it would push the words up
        words.addView(bar, ui.lp(-2, -2, 0, 8));
        LayoutParams wp = new LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1);
        wp.leftMargin = ui.px(12);
        wp.rightMargin = ui.px(24);
        addView(words, wp);
        right = ui.text("", 26, 500, Ui.TEXT);
        addView(right);
        setBackground(ui.round(rest, 20));
        setOnFocusChangeListener((v, on) -> {
            setBackground(on ? ui.round(Ui.HI, 20) : ui.round(rest, 20));
            title.setTextColor(on ? Ui.ON : Ui.TEXT);
            right.setTextColor(on ? Ui.ON : hint ? Ui.SOFT : Ui.TEXT);
            sub.setTextColor(on ? Ui.ON_SOFT : Ui.DIM);
            track.setBackgroundColor(on ? Ui.alpha(Ui.ON, 0x4D) : 0x40FFFFFF);
            done.setBackgroundColor(on ? Ui.ON : Ui.LINE);
            if (hint) Ui.gone(sub, !on || sub.length() == 0);
            if (flip != null) flip.lit(on);
            if (focus != null) focus.on(on);
        });
    }

    Line words(CharSequence a, CharSequence b, CharSequence c) {
        title.setText(a);
        sub.setText(b);
        Ui.gone(sub, b == null || b.length() == 0);
        right.setText(c);
        setContentDescription(a);
        return this;
    }

    /** The second line only shows while the row is highlighted. */
    Line hint() { hint = true; Ui.gone(sub, !isFocused() || sub.length() == 0); return this; }

    /** A switch at the end. */
    Ui.Switch flip(boolean on) { addView(flip = new Ui.Switch(app, on), ui.lp(66, 36, 0, 0)); return flip; }

    /** A source's own logo in front. */
    Line logo(int res) {
        ImageView i = new ImageView(app);
        i.setImageResource(res);
        i.setScaleType(ImageView.ScaleType.FIT_CENTER);
        addView(i, 0, ui.lp(56, 32, 0, 0));
        return this;
    }

    /** Somebody's picture in front, where other rows have their icon. */
    Line face(Tv.Person p) { addView(new Faces.Face(app, p.face, p.color), 0, ui.lp(48, 48, 4, 0)); return this; }

    /** For something round in front, with a little more air before the words. */
    static LayoutParams room(Ui ui, int size) { LayoutParams p = ui.lp(size, size, 4, 0); p.rightMargin = ui.px(12); return p; }

    /** 0 hides the bar. */
    Line part(float p) {
        Ui.gone((View) track.getParent(), p <= 0);
        Ui.gone(track, p <= 0);
        Ui.gone(done, p <= 0);
        track.setBackgroundColor(0x40FFFFFF);
        done.setBackgroundColor(Ui.LINE);
        done.getLayoutParams().width = ui.px(420 * Math.min(1, p));
        done.requestLayout();
        return this;
    }

    private void room(int w, int h, int radius) {
        pictureWidth = w;
        art.setVisibility(VISIBLE);
        art.setLayoutParams(ui.lp(w, h, 0, 0));
        ((LayoutParams) ((View) title.getParent()).getLayoutParams()).leftMargin = ui.px(26);
        art.setBackground(ui.round(0, radius));
    }

    private void letter(String name, int size) {
        if (letter == null) { letter = ui.text("", size, 700, Color.WHITE); letter.setGravity(android.view.Gravity.CENTER); art.addView(letter, 0, new FrameLayout.LayoutParams(-1, -1)); }
        letter.setText(Ui.first(name));
        letter.setTextColor(Ui.on(Ui.toneOf(name)));
        letter.setVisibility(VISIBLE);
    }

    /** A wide picture with rounded corners. */
    Line picture(String name, String url) {
        room(164, 92, 14);
        art.setBackground(ui.round(Ui.toneOf(name), 14));
        letter(name, 40);
        picture.setScaleType(ImageView.ScaleType.CENTER_CROP);
        app.pics.into(picture, url, ui.px(pictureWidth), b -> { if (letter != null) letter.setVisibility(INVISIBLE); });
        return this;
    }

    private boolean logo;
    /** A channel's logo, on its own colour. */
    Line channel(String name, String url) { logo = true; mark(name, url, null); logo = false; return this; }

    /** A small square mark. */
    Line mark(String name, String url, Bitmap ready) {
        room(60, 60, 12);
        final boolean own = logo;
        art.setBackground(own ? Logo.tile(ui, ui.logos.of(name, url), 12) : ui.round(ready != null ? Color.WHITE : Ui.toneOf(name), 12));
        letter(name, 30);
        if (own) letter.setTextColor(Ui.on(ui.logos.of(name, url)));
        picture.setScaleType(ImageView.ScaleType.FIT_CENTER);
        int p = ui.px(6);
        picture.setPadding(p, p, p, p);
        if (ready != null) { picture.setTag(R.id.picture, null); picture.setImageBitmap(ready); letter.setVisibility(INVISIBLE); }
        else app.pics.into(picture, url, ui.px(60), b -> {
            letter.setVisibility(INVISIBLE);
            if (own) ui.logos.ask(app.tv, name, url, b, c -> { if (url.equals(picture.getTag(R.id.picture))) art.setBackground(Logo.tile(ui, c, 12)); }); else art.setBackground(ui.round(Ui.RAISED, 12));
        });
        return this;
    }

    /** A plain icon in front. */
    Line icon(int res) {
        ImageView i = ui.icon(res, Ui.SOFT);
        addView(i, 0, ui.lp(32, 32, 12, 0));
        ((LayoutParams) i.getLayoutParams()).rightMargin = ui.px(12);
        Focus had = focus;
        focus = on -> { i.setImageTintList(android.content.res.ColorStateList.valueOf(on ? Ui.ON : Ui.SOFT)); if (had != null) had.on(on); };
        return this;
    }

    void picture(Bitmap b) { picture.setImageBitmap(b); if (letter != null) letter.setVisibility(INVISIBLE); }

    Line press(Runnable run, Runnable more) {
        setOnClickListener(v -> run.run());
        setOnLongClickListener(more == null ? null : v -> { more.run(); return true; });
        setTag(R.id.stay, more);
        return this;
    }
}
