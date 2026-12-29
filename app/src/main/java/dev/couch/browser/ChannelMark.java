package dev.couch.browser;

import android.annotation.SuppressLint;
import android.view.Gravity;
import android.widget.FrameLayout;
import android.widget.ImageView;
import android.widget.TextView;

/** A channel's logo on a rounded tile in its own colour; until it is there, or without one, its first letter. */
@SuppressLint("ViewConstructor")
final class ChannelMark extends FrameLayout {
    private final MainActivity app;
    private final int size;
    private final TextView letter;
    private ImageView logo;
    private Item shown;

    ChannelMark(MainActivity app, int size) {
        super(app);
        this.app = app;
        this.size = size;
        letter = app.ui.text("", size / 2, 700, Ui.TEXT);
        letter.setGravity(Gravity.CENTER);
        addView(letter, new LayoutParams(-1, -1));
    }

    void set(Item t) {
        if (t == shown) return;
        shown = t;
        if (logo != null) { removeView(logo); logo = null; }
        Ui.gone(this, t == null);
        if (t == null) return;
        final String url = app.tv.db.more(t.id)[0];
        int tone = app.ui.logos.of(t.name, url);
        letter.setText(Ui.first(t.name));
        letter.setTextColor(Ui.on(tone));
        letter.setVisibility(VISIBLE);
        setBackground(Logo.tile(app.ui, tone, size / 4));
        ImageView v = logo = new ImageView(app);
        v.setScaleType(ImageView.ScaleType.FIT_CENTER);
        LayoutParams p = new LayoutParams(-1, -1);
        int in = app.ui.px(size * 0.08f);
        p.setMargins(in, in, in, in);
        addView(v, p);
        app.pics.into(v, url, app.ui.px(size), b -> { if (v != logo || b == null) return; letter.setVisibility(INVISIBLE); app.ui.logos.ask(app.tv, t.name, url, b, c -> { if (v == logo) setBackground(Logo.tile(app.ui, c, size / 4)); }); });
    }
}
