package dev.couch.browser;

import android.annotation.SuppressLint;
import android.view.Gravity;
import android.view.View;
import android.widget.FrameLayout;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;

import androidx.recyclerview.widget.RecyclerView;

import java.util.ArrayList;
import java.util.List;

/** An album, an artist, a genre or a playlist: its cover at the left, its songs at the right. */
@SuppressLint("ViewConstructor")
@androidx.media3.common.util.UnstableApi
final class AlbumScreen extends Page implements Music.Heard {
    private final Yours.Thing of;
    private final LinearLayout keys;
    private final ImageView cover;
    private final TextView facts, story;
    private final RecyclerView list;
    private final Lists.Rows rows;
    private List<Yours.Thing> songs = new ArrayList<>();
    private final LinearLayout albums;

    AlbumScreen(MainActivity app, Yours.Thing of) {
        super(app, "My list");
        this.of = of;
        theme();
        FrameLayout f = new FrameLayout(app);
        f.setBackground(ui.round(Ui.toneOf(of.name), 22));
        f.setClipToOutline(true);
        TextView n = ui.text(of.name, 44, 700, Ui.on(Ui.toneOf(of.name)));
        n.setPadding(ui.px(28), 0, ui.px(28), ui.px(28));
        f.addView(n, new LayoutParams(-1, -2, Gravity.BOTTOM));
        cover = new ImageView(app);
        cover.setScaleType(ImageView.ScaleType.CENTER_CROP);
        f.addView(cover, new LayoutParams(-1, -1));
        addView(f, ui.at(Ui.LEFT, 130, 420, 420));
        LinearLayout w = ui.column();
        TextView t = ui.title(of.name, 48);
        t.setMaxLines(2);
        t.setEllipsize(android.text.TextUtils.TruncateAt.END);
        w.addView(t);
        facts = ui.text(of.maker(), 28, 600, Ui.SOFT);
        facts.setMaxLines(2);
        w.addView(facts, ui.lp(-1, -2, 0, 8));
        story = ui.text(of.text("Overview"), 24, 500, Ui.DIM);
        story.setMaxLines(4);
        story.setEllipsize(android.text.TextUtils.TruncateAt.END);
        Ui.gone(story, story.length() == 0);
        w.addView(story, ui.lp(-1, -2, 0, 10));
        keys = ui.line();
        keys.addView(ui.button("Play", R.drawable.ic_play, 72, Ui.HI, () -> play(0)), ui.lp(-2, 72, 0, 0));
        keys.addView(ui.dot("Shuffle", R.drawable.ic_dice, 72, () -> { if (!songs.isEmpty()) { MusicScreen.remember(tv, of); tv.music.mix(songs, of.name); app.go(new NowScreen(app)); } }), ui.lp(72, 72, 14, 0));
        keys.addView(ui.dot("More", R.drawable.ic_more, 72, () -> MusicScreen.options(app, of)), ui.lp(72, 72, 14, 0));
        w.addView(keys, ui.lp(-2, 84, 0, 22));
        addView(w, ui.at(Ui.LEFT, 576, 440, -2));
        albums = ui.column();
        list = Lists.column(app);
        list.setPadding(0, ui.px(16), 0, ui.px(60));
        rows = new Lists.Rows(app, 84, 0, 0, this::row);
        list.setAdapter(rows);
        Ui.clip(list);
        addView(list, ui.at(700, 114, 1920 - 700 - 90, -1));
        String pic = of.picture(720);
        if (pic != null) { app.pics.into(cover, pic, ui.px(420), new Pics.Got() { @Override public void on(android.graphics.Bitmap b) { n.setVisibility(INVISIBLE); ui.learn(pic, b); ground(ui.tone(of.name, pic)); } }); } else ground(Ui.toneOf(of.name));
        tv.music.hear(this, true);
        load();
    }

    private void load() {
        tv.atOnce(() -> tv.yours.songs(of), (l, why) -> {
            if (closed) return;
            if (l == null) { app.say(Home.says(why), R.drawable.ic_alert, 5000); return; }
            songs = l;
            long ms = 0;
            for (Yours.Thing t : l) ms += t.ms();
            List<String> f = new ArrayList<>();
            if (!of.maker().isEmpty()) f.add(of.maker());
            if (of.o.optInt("ProductionYear") > 0) f.add("" + of.o.optInt("ProductionYear"));
            f.add(Yours.count(l.size(), "song") + (ms > 0 ? ", " + Yours.length(ms) : ""));
            facts.setText(android.text.TextUtils.join("\n", f.size() > 2 ? java.util.Arrays.asList(f.get(0), f.get(1) + ", " + f.get(2)) : f));
            rows.count = l.size();
            rows.notifyDataSetChanged();
        });
    }

    private void row(Line r, int i) {
        Yours.Thing t = songs.get(i), on = tv.music.now();
        boolean album = of.type.equals("MusicAlbum"), here = on != null && on.id.equals(t.id);
        r.words(t.name, album ? t.maker().equals(of.maker()) ? "" : t.maker() : t.maker(), SeekBarView.clock((int) (t.ms() / 1000)));
        r.icon(here ? R.drawable.ic_headphones : t.loved ? R.drawable.ic_heart_full : R.drawable.ic_music);
        r.press(() -> play(i), () -> MusicScreen.options(app, t));
    }
    private void play(int i) { if (songs.isEmpty()) return; MusicScreen.remember(tv, of); tv.music.play(songs, i, of.name); app.go(new NowScreen(app)); }

    @Override public void music() { if (closed) return; for (int i = 0; i < list.getChildCount(); i++) { View v = list.getChildAt(i); int n = list.getChildAdapterPosition(v); if (v instanceof Line && n >= 0 && n < songs.size()) { boolean f = v.hasFocus(); row((Line) v, n); if (f) v.requestFocus(); } } }
    @Override public void again() { load(); music(); }
    @Override public void closed() { super.closed(); tv.music.hear(this, false); }
    @Override public void focusFirst() { keys.getChildAt(0).requestFocus(); }
}
