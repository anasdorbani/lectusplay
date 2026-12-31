package dev.couch.browser;

import android.annotation.SuppressLint;
import android.graphics.Color;
import android.graphics.drawable.GradientDrawable;
import android.view.Gravity;
import android.view.View;
import android.view.animation.DecelerateInterpolator;
import android.widget.FrameLayout;
import android.widget.ImageView;
import android.widget.TextView;

/** A title's picture. It shows its name on a colour until the picture arrives, or when there is none. */
@SuppressLint("ViewConstructor")
final class Poster extends FrameLayout {
    static final int GAP = 12;
    interface Focus { void on(boolean on); }
    /** How far words stand below one of this height, so that the ring does not touch them when it grows. */
    static int below(int h) { return Math.round((h + 2 * GAP) * 0.035f) + 8; }
    private final MainActivity app;
    private final FrameLayout face;
    private final ImageView picture;
    private final TextView name, note;
    private final View shade;
    private final Ui.Bar done;
    private final GradientDrawable ring = new GradientDrawable();
    private final int w, h;
    /** A channel: its mark on its colour, not a poster. */
    private boolean logo;
    Focus focus;

    Poster(MainActivity app, int w, int h) {
        super(app);
        this.app = app;
        this.w = w;
        this.h = h;
        Ui ui = app.ui;
        Ui.press(this);
        int g = ui.px(GAP);
        setPadding(g, g, g, g);
        setClipToPadding(false);
        ring.setCornerRadius(ui.px(28));
        ring.setStroke(ui.px(6), Color.WHITE);
        ring.setAlpha(0);
        setBackground(ring);                                       // always there: adding it on focus would lay the row out again
        face = new FrameLayout(app);
        face.setClipToOutline(true);
        picture = new ImageView(app);
        picture.setScaleType(ImageView.ScaleType.CENTER_CROP);
        name = ui.text("", w > 180 ? 24 : 20, 700, Color.WHITE);
        name.setMaxLines(4);
        name.setEllipsize(android.text.TextUtils.TruncateAt.END);
        name.setPadding(ui.px(16), ui.px(16), ui.px(16), ui.px(16));
        face.addView(name, new LayoutParams(-1, -2, h > w ? Gravity.BOTTOM : Gravity.CENTER_VERTICAL));
        face.addView(picture, new LayoutParams(-1, -1));
        shade = new View(app);
        shade.setBackground(Ui.fade(0));
        face.addView(shade, new LayoutParams(-1, ui.px(84), Gravity.BOTTOM));
        note = ui.text("", 21, 700, Color.WHITE);
        Ui.oneLine(note);
        note.setPadding(ui.px(16), 0, ui.px(12), ui.px(13));
        face.addView(note, new LayoutParams(-1, -2, Gravity.BOTTOM));
        done = new Ui.Bar(app);
        LayoutParams d = new LayoutParams(-1, ui.px(6), Gravity.BOTTOM);
        d.setMargins(ui.px(16), 0, ui.px(16), ui.px(16));
        face.addView(done, d);
        addView(face, new LayoutParams(ui.px(w), ui.px(h)));
        setOnFocusChangeListener((v, on) -> {
            ring.setAlpha(on ? 255 : 0);
            setZ(on ? 1 : 0);
            animate().scaleX(on ? 1.07f : 1).scaleY(on ? 1.07f : 1).setDuration(150).setInterpolator(new DecelerateInterpolator()).start();
            if (focus != null) focus.on(on);
        });
    }

    /** The still of an episode: one with black bars at its sides fills the card without them. */
    void still(String title, String url, float part) { trim = true; set(title, url, part); }
    private boolean trim;

    void set(String title, String url, float part) {
        Ui ui = app.ui;
        setContentDescription(title);
        name.setText(title);
        final int tone = logo ? ui.logos.of(title, url) : Ui.toneOf(title);
        name.setTextColor(Ui.on(tone));
        // Grey while the picture is on its way; its colour and its name only when there is none.
        name.setVisibility(logo ? VISIBLE : INVISIBLE);
        face.setBackground(logo ? Logo.card(ui, tone, w, 18) : new Bones.Tile(ui));
        Pics.Got got = new Pics.Got() {
            @Override public void on(android.graphics.Bitmap b) { name.setVisibility(INVISIBLE); ui.learn(url, b); if (!logo) face.setBackground(ui.round(Ui.RAISED, 18)); else ui.logos.ask(app.tv, title, url, b, c -> { if (url.equals(picture.getTag(R.id.picture))) face.setBackground(Logo.card(ui, c, w, 18)); }); }
            @Override public void none() { name.setVisibility(VISIBLE); if (!logo) face.setBackground(ui.round(tone, 18)); }
        };
        if (trim) app.pics.still(picture, url, ui.px(w), got); else app.pics.into(picture, url, ui.px(w), got);
        Ui.gone(shade, part <= 0);
        note.setText("");
        done.part(part);
    }

    /** Which episode is new, in the dark lower edge of the picture. */
    void note(String s) {
        note.setText(s);
        Ui.gone(shade, s.isEmpty());
        setContentDescription(name.getText() + (s.isEmpty() ? "" : ", " + s));
    }

    /** A channel's mark, whole, on its colour. */
    void mark(String title, String url, float part) {
        logo = true;
        int g = app.ui.px(44);
        picture.setScaleType(ImageView.ScaleType.FIT_CENTER);
        picture.setPadding(g, g, g, g);
        set(title, url, part);
    }

    void set(Item t, String url) { set(t.name, url, 0); }

    /** A streaming service: its logo, or its name. */
    void set(From f) {
        Ui ui = app.ui;
        setContentDescription(f.name);
        face.setBackground(ui.round(f.tone, 18));
        name.setText(f.name);
        name.setTextColor(Color.WHITE);
        // One word stays on one line: a long one is drawn smaller.
        name.setTextSize(android.util.TypedValue.COMPLEX_UNIT_PX, ui.px(28));
        float longest = 0;
        for (String w : f.name.split(" ")) longest = Math.max(longest, name.getPaint().measureText(w));
        if (longest > ui.px(168)) name.setTextSize(android.util.TypedValue.COMPLEX_UNIT_PX, ui.px(28) * ui.px(168) / longest);
        name.setGravity(Gravity.CENTER);
        name.setVisibility(f.logo == 0 ? VISIBLE : INVISIBLE);
        Ui.gone(shade, true);
        note.setText("");
        done.part(0);
        if (f.logo == 0) { picture.setImageDrawable(null); return; }
        android.graphics.drawable.Drawable d = app.getDrawable(f.logo);
        boolean whole = d.getIntrinsicWidth() == 426;                  // twice as large as the tile: it has its own background
        picture.setScaleType(whole ? ImageView.ScaleType.CENTER_CROP : ImageView.ScaleType.FIT_CENTER);
        picture.setLayoutParams(whole ? new LayoutParams(-1, -1) : new LayoutParams(ui.px(d.getIntrinsicWidth() / 2), ui.px(d.getIntrinsicHeight() / 2), Gravity.CENTER));
        picture.setImageDrawable(d);
    }
}
