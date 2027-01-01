package dev.couch.browser;

import android.annotation.SuppressLint;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.graphics.drawable.Drawable;
import android.graphics.drawable.GradientDrawable;
import android.view.Gravity;
import android.view.View;
import android.view.animation.DecelerateInterpolator;
import android.widget.FrameLayout;
import android.widget.ImageView;
import android.widget.TextView;

/** A card on Home. It grows and gains a white ring when highlighted. */
@SuppressLint("ViewConstructor")
final class HomeTile extends FrameLayout {
    static final int ICON = 0, WIDE = 1, POSTER = 2, CHANNEL = 3, TOP = 4, SOON = 5, TONIGHT = 6, APP = 7, MATCH = 8, PILL = 9;
    /** How large each is, on the 1920 canvas. */
    static final int[] W = {176, 312, 213, 312, 337, 403, 403, 213, 403, -1}, H = {200, 176, 317, 176, 317, 302, 138, 120, 302, 64};
    private static final int FACE = 227;

    private final MainActivity app;
    private final Ui ui;
    private final int type;
    private final GradientDrawable ring = new GradientDrawable();
    /** The part with the ring around it, and what is inside that. */
    private final FrameLayout card, face;
    private ImageView picture, mark;
    private TextView name, note, more;
    private View shade;
    private Ui.Bar done;
    private Line line;
    private Number number;
    private FrameLayout bell;
    /** A match: the badges of its sides, and where the card says that it is live. */
    private ImageView one, two;
    private TextView pill, place, score;
    private HomeRows.Entry e;

    HomeTile(MainActivity app, int type) {
        super(app);
        this.app = app;
        this.type = type;
        ui = app.ui;
        Ui.press(this);
        int g = ui.px(Poster.GAP);
        setClipChildren(false);
        setClipToPadding(false);
        setLayoutParams(new androidx.recyclerview.widget.RecyclerView.LayoutParams(type == PILL ? -2 : ui.px(W[type]) + 2 * g, -1));
        ring.setStroke(ui.px(6), Color.WHITE);
        ring.setCornerRadius(ui.px(type == ICON ? 34 : type == PILL ? 42 : 28));
        ring.setAlpha(0);                                            // always there: adding it on focus would lay the row out again
        face = new FrameLayout(app);
        face.setClipToOutline(true);
        boolean apart = type == TOP || type == SOON || type == MATCH;                 // the ring is around the picture alone
        card = apart ? new FrameLayout(app) : this;
        if (type == TOP) addView(number = new Number(ui), new LayoutParams(ui.px(200), ui.px(H[TOP]) + 2 * g));
        if (apart) {
            card.setClipChildren(false);
            addView(card, type == TOP ? new LayoutParams(ui.px(213) + 2 * g, ui.px(H[TOP]) + 2 * g, Gravity.END) : new LayoutParams(-1, ui.px(FACE) + 2 * g));
        }
        card.setPadding(g, g, g, g);
        if (type == ICON) face.setForeground(ring); else card.setBackground(ring);
        switch (type) {
            case ICON: icon(); break;
            case CHANNEL: channel(); break;
            case SOON: soon(); break;
            case MATCH: match(); break;
            case TONIGHT: tonight(); break;
            case APP: app(); break;
            case PILL: pill(); break;
            default: poster();
        }
        if (type != ICON) card.addView(face, new LayoutParams(-1, -1));
        setOnFocusChangeListener((v, on) -> {
            ring.setAlpha(on ? 255 : 0);
            if (type == ICON) name.setTextColor(on ? Color.WHITE : Ui.SOFT);
            setZ(on ? 1 : 0);
            float s = on ? type == ICON ? 1.1f : 1.07f : 1;
            View grows = apart ? card : this;
            grows.animate().scaleX(s).scaleY(s).setDuration(150).setInterpolator(new DecelerateInterpolator()).start();
            if (focus != null) focus.on(on);
        });
    }
    interface Focus { void on(boolean on); }
    Focus focus;

    // ---------------------------------------------------------------- building

    private ImageView image(ImageView.ScaleType how) { ImageView v = new ImageView(app); v.setScaleType(how); return v; }

    private void icon() {
        mark = image(ImageView.ScaleType.FIT_CENTER);
        face.addView(mark, new LayoutParams(ui.px(88), ui.px(88), Gravity.CENTER));
        addView(face, new LayoutParams(ui.px(148), ui.px(148), Gravity.CENTER_HORIZONTAL));
        name = ui.text("", 24, 600, Ui.SOFT);
        Ui.oneLine(name);
        name.setGravity(Gravity.CENTER);
        addView(name, new LayoutParams(-1, ui.px(30), Gravity.BOTTOM));
    }

    /** A sport to choose: one press and the page shows nothing else. */
    private void pill() {
        name = ui.text("", 26, 600, Color.WHITE);
        name.setGravity(Gravity.CENTER);
        name.setSingleLine(true);
        name.setPadding(ui.px(28), 0, ui.px(28), ui.px(2));
        face.addView(name, new LayoutParams(-2, -1));
    }

    private void poster() {
        picture = image(ImageView.ScaleType.CENTER_CROP);
        mark = image(ImageView.ScaleType.FIT_CENTER);
        shade = new View(app);
        done = new Ui.Bar(app);
        name = ui.text("", 24, 700, Color.WHITE);
        note = ui.text("", 21, 700, Color.WHITE);
        Ui.oneLine(note);
        note.setPadding(ui.px(16), 0, ui.px(12), ui.px(13));
        name.setEllipsize(android.text.TextUtils.TruncateAt.END);
        face.addView(picture, new LayoutParams(-1, -1));
        face.addView(shade, new LayoutParams(-1, ui.px(type == WIDE ? 124 : 84), Gravity.BOTTOM));
        face.addView(name, new LayoutParams(-1, -2, Gravity.BOTTOM));
        face.addView(note, new LayoutParams(-1, -2, Gravity.BOTTOM));
        LayoutParams m = new LayoutParams(ui.px(44), ui.px(44), Gravity.TOP | Gravity.START);
        m.setMargins(ui.px(12), ui.px(12), 0, 0);
        face.addView(mark, m);
        LayoutParams d = new LayoutParams(-1, ui.px(6), Gravity.BOTTOM);
        d.setMargins(ui.px(16), 0, ui.px(16), ui.px(16));
        face.addView(done, d);
    }

    /** The logo in the upper part, what is on and how far it is below. */
    private void channel() {
        more = ui.text("", 34, 700, Color.WHITE);                    // its name, while there is no logo
        more.setGravity(Gravity.CENTER);
        more.setMaxLines(2);
        more.setEllipsize(android.text.TextUtils.TruncateAt.END);
        LayoutParams p = new LayoutParams(-1, ui.px(96));
        p.setMargins(ui.px(24), ui.px(14), ui.px(24), 0);
        face.addView(more, p);
        picture = image(ImageView.ScaleType.FIT_CENTER);
        p = new LayoutParams(-1, ui.px(88));
        p.setMargins(ui.px(40), ui.px(20), ui.px(40), 0);
        face.addView(picture, p);
        name = ui.text("", 22, 600, Color.WHITE);
        Ui.oneLine(name);
        p = new LayoutParams(-1, -2, Gravity.BOTTOM);
        p.setMargins(ui.px(18), 0, ui.px(18), ui.px(31));
        face.addView(name, p);
        p = new LayoutParams(-1, ui.px(4), Gravity.BOTTOM);
        p.setMargins(ui.px(18), 0, ui.px(18), ui.px(17));
        face.addView(line = new Line(app), p);
    }

    /** The picture of a trailer, with the day and the bell below it. */
    private void match() {
        picture = image(ImageView.ScaleType.CENTER_CROP);
        face.addView(picture, new LayoutParams(-1, -1));
        shade = new View(app);
        shade.setBackground(new android.graphics.drawable.GradientDrawable(android.graphics.drawable.GradientDrawable.Orientation.TOP_BOTTOM, new int[]{0x40000000, 0x26000000, 0xB3000000}));
        face.addView(shade, new LayoutParams(-1, -1));
        one = image(ImageView.ScaleType.FIT_CENTER);
        two = image(ImageView.ScaleType.FIT_CENTER);
        face.addView(one, new LayoutParams(ui.px(112), ui.px(112), Gravity.CENTER));
        face.addView(two, new LayoutParams(ui.px(112), ui.px(112), Gravity.CENTER));
        pill = ui.text("", 20, 700, Color.WHITE);
        pill.setPadding(ui.px(11), ui.px(3), ui.px(11), ui.px(4));
        LayoutParams q = new LayoutParams(-2, -2);
        q.setMargins(ui.px(14), ui.px(14), 0, 0);
        face.addView(pill, q);
        score = ui.text("", 40, 800, Color.WHITE);
        score.setShadowLayer(ui.px(8), 0, ui.px(1), 0x80000000);
        q = new LayoutParams(-2, -2, Gravity.CENTER);
        q.bottomMargin = ui.px(16);
        face.addView(score, q);
        place = ui.text("", 19, 600, Color.WHITE);
        place.setPadding(ui.px(10), ui.px(4), ui.px(10), ui.px(5));
        place.setBackground(ui.round(0x99000000, 8));
        place.setMaxWidth(ui.px(230));
        Ui.oneLine(place);
        q = new LayoutParams(-2, -2, Gravity.BOTTOM | Gravity.END);
        q.setMargins(0, 0, ui.px(14), ui.px(30));
        face.addView(place, q);
        line = new Line(app);
        LayoutParams p = new LayoutParams(-1, ui.px(6), Gravity.BOTTOM);
        p.setMargins(ui.px(18), 0, ui.px(18), ui.px(16));
        face.addView(line, p);
        bell = new FrameLayout(app);
        bell.setBackground(ui.round(0x73000000, 24));
        bell.addView(ui.icon(R.drawable.ic_heart_full, Color.WHITE), new LayoutParams(ui.px(24), ui.px(24), Gravity.CENTER));
        p = new LayoutParams(ui.px(48), ui.px(48), Gravity.END);
        p.setMargins(0, ui.px(12), ui.px(12), 0);
        face.addView(bell, p);
        name = ui.text("", 25, 600, Color.WHITE);
        Ui.oneLine(name);
        p = new LayoutParams(-1, -2);
        p.setMargins(ui.px(Poster.GAP), ui.px(FACE + Poster.GAP + 17), ui.px(Poster.GAP), 0);
        addView(name, p);
        more = ui.text("", 22, 500, Ui.SOFT);
        Ui.oneLine(more);
        p = new LayoutParams(-1, -2);
        p.setMargins(ui.px(Poster.GAP), ui.px(FACE + Poster.GAP + 48), ui.px(Poster.GAP), 0);
        addView(more, p);
    }

    /** Whose letters stand there comes from the name: the page may be older than the guide. */
    private void setMatch() {
        final long now = System.currentTimeMillis();
        final boolean duel = !e.note.isEmpty(), on = e.airing.show.start > 0 && e.airing.show.at(now);      // a channel's name alone does not tell whether it is on
        final Scores.Score s = app.tv.scores.of(e.label, e.note, e.sport, e.airing.show.start);
        final SportArt.Look k = app.tv.sportArt.look(e.label, e.note, e.sub, e.sport, s);
        face.setBackground(new Games.Duel(ui, e.label, e.note, k, ui.px(18)));
        // Two sides stand on their colours; an evening of sport has the picture of its series.
        // Without badges, two players have the picture of their sport too, rather than letters.
        final boolean scene = k.back != null && (!duel || k.home == null && k.away == null);
        badge(picture, scene ? k.back : null, ui.px(W[type]));
        Ui.gone(shade, !scene);
        badge(one, k.home, ui.px(116));
        badge(two, duel ? k.away : null, ui.px(116));
        float side = ui.px(W[type]) / 4f;
        one.setTranslationX(duel ? -side : 0);
        one.setTranslationY(ui.px(-8));
        two.setTranslationY(ui.px(-8));
        two.setTranslationX(side);
        final boolean red = s == null ? on : s.live();
        pill.setText(s != null && !s.minute.isEmpty() ? s.minute : red ? "LIVE" : e.airing.show.start == 0 ? "Event" : Tv.clock(e.airing.show.start));
        pill.setBackground(ui.round(red ? 0xFFE5263A : 0x99000000, 8));
        score.setText(s == null ? "" : s.says());
        boolean shows = score.length() > 0;
        score.setTextSize(android.util.TypedValue.COMPLEX_UNIT_PX, ui.px(score.length() > 6 ? 31 : 40));
        for (ImageView v : new ImageView[]{one, two}) { v.setScaleX(shows ? .84f : 1); v.setScaleY(shows ? .84f : 1); v.setTranslationX((v == one ? -1 : 1) * (!duel ? 0 : shows ? side * 1.2f : side)); }
        Ui.gone(place, true);                                         // the line below says it
        name.setText(e.name);
        boolean mine = app.tv.games.follows(e.label) || !e.note.isEmpty() && app.tv.games.follows(e.note);
        more.setText(s != null && !s.league.isEmpty() ? s.league + ", " + HomeRows.where(e) : HomeRows.when(e, now));
        line.part(on ? Math.max(.01f, (float) (now - e.airing.show.start) / (e.airing.show.stop - e.airing.show.start)) : 0);
        Ui.gone(bell, !mine);
        setContentDescription(e.name + ", " + (score.length() > 0 ? score.getText() + ", " : "") + more.getText() + (mine ? ", your team" : ""));
    }

    private void badge(ImageView v, String url, int width) {
        Ui.gone(v, url == null);
        if (url == null) { v.setTag(R.id.picture, null); v.setImageDrawable(null); } else app.pics.into(v, url, width, null);
    }
    /** A badge came in since it was drawn. */
    private void setPill() {
        boolean on = e.part > 0;
        android.text.SpannableString s = new android.text.SpannableString(e.name + "  " + e.label);
        s.setSpan(new android.text.style.ForegroundColorSpan(on ? 0xFF6B6672 : Ui.DIM), e.name.length(), s.length(), 0);
        name.setText(s);
        name.setTextColor(on ? 0xFF0B0A0E : Color.WHITE);
        face.setBackground(ui.round(on ? Color.WHITE : Ui.GLASS, 32));
        setContentDescription(e.name + ", " + e.label + (on ? ", chosen" : ""));
    }
    void again() { if (type == MATCH && e != null) setMatch(); }

    private void soon() {
        picture = image(ImageView.ScaleType.CENTER_CROP);
        face.addView(picture, new LayoutParams(-1, -1));
        ImageView play = ui.icon(R.drawable.ic_play, Color.WHITE);
        play.setBackground(ui.round(0x99000000, 32));
        int in = ui.px(19);
        play.setPadding(in, in, in, in);
        face.addView(play, new LayoutParams(ui.px(64), ui.px(64), Gravity.CENTER));
        name = ui.text("", 25, 600, Color.WHITE);
        Ui.oneLine(name);
        LayoutParams p = new LayoutParams(ui.px(403 - 76), -2);
        p.setMargins(ui.px(Poster.GAP), ui.px(FACE + Poster.GAP + 17), 0, 0);
        addView(name, p);
        more = ui.text("", 22, 500, Ui.SOFT);
        Ui.oneLine(more);
        p = new LayoutParams(ui.px(403 - 76), -2);
        p.setMargins(ui.px(Poster.GAP), ui.px(FACE + Poster.GAP + 48), 0, 0);
        addView(more, p);
        bell = new FrameLayout(app);
        bell.addView(mark = ui.icon(R.drawable.ic_bell, Color.WHITE), new LayoutParams(ui.px(28), ui.px(28), Gravity.CENTER));
        p = new LayoutParams(ui.px(56), ui.px(56), Gravity.END);
        p.setMargins(0, ui.px(FACE + Poster.GAP + 17), ui.px(Poster.GAP), 0);
        addView(bell, p);
    }

    /** The film's poster, when it begins and where, on the channel's colour. */
    private void tonight() {
        picture = image(ImageView.ScaleType.CENTER_CROP);
        face.addView(picture, new LayoutParams(ui.px(93), -1));
        android.widget.LinearLayout l = ui.column();
        l.setGravity(Gravity.CENTER_VERTICAL);
        note = ui.text("", 28, 700, Color.WHITE);
        name = ui.text("", 23, 600, Color.WHITE);
        more = ui.text("", 21, 500, Color.WHITE);
        for (TextView t : new TextView[]{note, name, more}) { Ui.oneLine(t); l.addView(t, ui.lp(-1, -2, 0, t == note ? 0 : 7)); }
        LayoutParams p = new LayoutParams(-1, -1);
        p.setMargins(ui.px(93 + 21), 0, ui.px(16), 0);
        face.addView(l, p);
    }

    private void app() {
        name = ui.text("", 28, 700, Color.WHITE);
        name.setGravity(Gravity.CENTER);
        face.addView(name, new LayoutParams(-1, -1));
        picture = image(ImageView.ScaleType.FIT_CENTER);
        face.addView(picture, new LayoutParams(-1, -1));
    }

    // ---------------------------------------------------------------- showing

    void set(HomeRows.Entry to, int place) {
        e = to;
        setContentDescription(e.label != null && e.channel ? e.label + (e.show == null ? "" : ", " + e.name) : e.name);
        switch (type) {
            case ICON: setIcon(); break;
            case CHANNEL: setChannel(); break;
            case SOON: setSoon(); break;
            case MATCH: setMatch(); break;
            case PILL: setPill(); break;
            case TONIGHT: setTonight(); break;
            case APP: setApp(); break;
            default: setPoster();
        }
        if (number != null) number.set(place + 1);
    }

    private void setIcon() {
        face.setBackground(ui.round(e.tone, 34));
        name.setText(e.label != null ? e.label : e.name);
        boolean own = e.mark == null;
        mark.setImageTintList(own ? android.content.res.ColorStateList.valueOf(Color.WHITE) : null);
        if (own && e.icon == 0) mark.setImageDrawable(null); else if (own) mark.setImageResource(e.icon); else mark.setImageBitmap(e.mark);
        int p = ui.px(own ? 14 : 10);
        mark.setPadding(p, p, p, p);
        mark.setBackground(own ? null : ui.round(Color.WHITE, 20));
    }

    private void setPoster() {
        final HomeRows.Entry mine = e;
        final boolean poster = type != WIDE;
        final int tone = tone(ui, e);
        face.setBackground(ui.round(poster ? Ui.panel(tone) : tone, 18));
        name.setText(e.label != null ? e.label : e.name);
        boolean own = e.mark == null && e.icon != 0;
        mark.setVisibility(e.mark == null && !own ? GONE : VISIBLE);
        mark.setImageTintList(own ? android.content.res.ColorStateList.valueOf(Color.WHITE) : null);
        if (own) mark.setImageResource(e.icon); else mark.setImageBitmap(e.mark);
        mark.setBackground(own ? null : ui.round(Color.WHITE, 10));
        int in = own ? 0 : ui.px(5);
        mark.setPadding(in, in, in, in);
        LayoutParams mp = (LayoutParams) mark.getLayoutParams();
        mp.gravity = own ? Gravity.CENTER_HORIZONTAL | Gravity.TOP : Gravity.TOP | Gravity.START;
        mp.width = mp.height = ui.px(own ? 56 : 44);
        mp.topMargin = ui.px(own ? 40 : 12);
        mp.leftMargin = own ? 0 : ui.px(12);
        mark.setLayoutParams(mp);
        name.setVisibility(VISIBLE);
        name.setMaxLines(poster ? 4 : 1);
        name.setPadding(ui.px(16), ui.px(8), ui.px(16), ui.px(e.part > 0 ? 30 : 14));
        // The name lies on the picture itself, in a darkness without an edge.
        note.setText(e.note);
        if (e.fresh != null) app.tv.news.want(e.fresh, x -> { if (e == mine) { note.setText(mine.note = x.label()); Ui.gone(shade, false); } });
        Ui.gone(shade, poster ? e.part <= 0 && e.note.isEmpty() : e.page == null && e.picture == null);
        shade.setBackground(Ui.fade(tone));
        final boolean coming = poster && e.picture != null && e.picture.startsWith("http");
        if (coming) { name.setVisibility(INVISIBLE); face.setBackground(new Bones.Tile(ui)); }
        app.pics.into(picture, e.picture, ui.px(213), new Pics.Got() {
            @Override public void on(Bitmap b) { if (poster) { name.setVisibility(INVISIBLE); face.setBackground(ui.round(Ui.RAISED, 18)); } ui.learn(mine.picture, b); }
            @Override public void none() { if (coming) { name.setVisibility(VISIBLE); face.setBackground(ui.round(Ui.panel(tone), 18)); } if (poster) other(mine); }
        });
        done.part(e.part);
        if (e.page != null) app.background(() -> {
            Bitmap b = app.preview(mine.page, 2);
            if (b != null) post(() -> { if (e == mine) picture.setImageBitmap(b); });
        });
    }

    /** The picture is missing, or did not come: another one for the same title. */
    private void other(HomeRows.Entry mine) {
        if (mine.card == null || mine.none != null && mine.none.size() > 3) return;
        if (mine.none == null) mine.none = new java.util.HashSet<>();
        if (!mine.none.add(String.valueOf(mine.picture))) return;
        final java.util.Set<String> none = new java.util.HashSet<>(mine.none);
        app.tv.calmly(() -> app.discover.poster(mine.card, none), (s, why) -> { if (s == null) return; mine.picture = s; if (e == mine) setPoster(); });
    }

    private void setChannel() {
        final HomeRows.Entry mine = e;
        int c = ui.logos.of(e.label, e.picture);
        face.setBackground(Logo.card(ui, c, W[CHANNEL], 18));
        more.setText(e.label);
        more.setVisibility(VISIBLE);
        words(c);
        app.pics.into(picture, e.picture, ui.px(232), b -> {
            more.setVisibility(INVISIBLE);
            final boolean known = ui.logos.known(mine.picture) != 0;
            ui.logos.ask(app.tv, mine.label, mine.picture, b, n -> {
                if (e != mine) return;
                if (!known) turn(face, Logo.card(ui, n, W[CHANNEL], 18));
                words(n);
            });
        });
        now();
    }

    /** The colour of the logo, seen for the first time: it comes softly. */
    private void turn(View v, Drawable to) {
        android.graphics.drawable.TransitionDrawable t = new android.graphics.drawable.TransitionDrawable(new Drawable[]{v.getBackground(), to});
        v.setBackground(t);
        t.startTransition(200);
    }

    private void words(int ground) {
        int c = Logo.words(ground);
        name.setTextColor(c);
        more.setTextColor(c);
        line.on(c);
    }

    /** What is on may change while the card stands there. */
    void now() {
        if (type != CHANNEL || e == null) return;
        name.setText(e.show == null ? "" : e.name);
        line.part(e.part);
        setContentDescription(e.label + (e.show == null ? "" : ", " + e.name));
    }

    private void setSoon() {
        face.setBackground(new Bones.Tile(ui));
        name.setText(e.name);
        more.setText(e.sub);
        setContentDescription(e.name + ", in cinemas " + e.sub);
        app.pics.into(picture, e.picture, ui.px(W[SOON]), b -> face.setBackground(ui.round(Ui.RAISED, 18)));
        rung();
    }

    void rung() { if (type == SOON && e != null) { boolean on = app.discover.soon.bell(e.film); bell.setBackground(ui.round(on ? Ui.HI : Ui.GLASS, 28)); mark.setImageTintList(android.content.res.ColorStateList.valueOf(on ? Ui.ON : Color.WHITE)); } }

    private void setTonight() {
        final HomeRows.Entry mine = e;
        int c = ui.logos.of(e.airing.channel.name, e.logo);
        if (Logo.pale(c)) c = Ui.mix(c, Ui.INK, 0.72f);               // white words on all of them
        face.setBackground(Logo.card(ui, c, W[TONIGHT], 18));
        note.setText(Tv.clock(e.airing.show.start));
        name.setText(e.name);
        more.setText(e.airing.channel.name);
        setContentDescription(e.name + ", " + e.badge);
        boolean has = e.picture != null && e.picture.startsWith("http");
        Ui.gone(picture, !has);
        ((LayoutParams) ((View) name.getParent()).getLayoutParams()).leftMargin = ui.px(has ? 93 + 21 : 21);
        ((View) name.getParent()).requestLayout();
        app.pics.into(picture, e.picture, ui.px(93), b -> ui.learn(mine.picture, b));
    }

    private void setApp() {
        From f = e.app;
        face.setBackground(ui.round(f.tone, 18));
        name.setText(f.name);
        name.setTextSize(android.util.TypedValue.COMPLEX_UNIT_PX, ui.px(28));
        float w = name.getPaint().measureText(f.name);
        if (w > ui.px(180)) name.setTextSize(android.util.TypedValue.COMPLEX_UNIT_PX, ui.px(28) * ui.px(180) / w);
        name.setVisibility(f.logo == 0 ? VISIBLE : INVISIBLE);
        if (f.logo == 0) { picture.setImageDrawable(null); return; }
        Drawable d = app.getDrawable(f.logo);
        boolean whole = d.getIntrinsicWidth() == 426;                // twice as large as the tile: it has its own background
        picture.setScaleType(whole ? ImageView.ScaleType.CENTER_CROP : ImageView.ScaleType.FIT_CENTER);
        picture.setLayoutParams(whole ? new LayoutParams(-1, -1) : new LayoutParams(ui.px(d.getIntrinsicWidth() / 2), ui.px(d.getIntrinsicHeight() / 2), Gravity.CENTER));
        picture.setImageDrawable(d);
    }

    /** The colour that lights the page while this is highlighted. */
    static int tone(Ui ui, HomeRows.Entry e) {
        if (e.tone != 0) return e.tone;
        if (e.channel) return ui.logos.of(e.label, e.picture);
        if (e.airing != null && e.item == null) return ui.logos.of(e.airing.channel.name, e.logo);
        return ui.tone(e.name, e.picture);
    }

    // ---------------------------------------------------------------- small things

    /** How far a programme is: a thin line in the colour of the words. */
    private static final class Line extends View {
        private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
        private int c = Color.WHITE;
        private float part;
        Line(MainActivity app) { super(app); }
        void on(int colour) { c = colour; invalidate(); }
        void part(float p) { part = Math.min(1, p); setVisibility(p <= 0 ? INVISIBLE : VISIBLE); invalidate(); }
        @Override protected void onDraw(Canvas x) {
            float w = getWidth(), h = getHeight();
            paint.setColor(Ui.alpha(c, 0x4D));
            x.drawRoundRect(0, 0, w, h, h / 2, h / 2, paint);
            paint.setColor(c);
            x.drawRoundRect(0, 0, Math.max(h, w * part), h, h / 2, h / 2, paint);
        }
    }

    /** The place among the ten, as a large outline behind the poster. */
    private static final class Number extends View {
        private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
        private final Ui ui;
        private final android.graphics.Path line = new android.graphics.Path();
        Number(Ui ui) {
            super(ui.c);
            this.ui = ui;
            paint.setStyle(Paint.Style.STROKE);
            paint.setStrokeWidth(ui.px(4));
            paint.setStrokeJoin(Paint.Join.ROUND);
            paint.setColor(Ui.LINE);
            paint.setTypeface(ui.face(700));
        }
        void set(int n) {
            paint.setTextSize(ui.px(n > 9 ? 200 : 260));
            line.reset();
            float x = ui.px(Poster.GAP), y = ui.px(H[TOP] + Poster.GAP);
            for (char c : ("" + n).toCharArray()) {
                android.graphics.Path one = new android.graphics.Path();
                paint.getTextPath("" + c, 0, 1, x, y, one);
                one.op(one, android.graphics.Path.Op.UNION);         // the font draws its strokes across each other
                line.addPath(one);
                x += paint.measureText("" + c) * 0.86f;
            }
            invalidate();
        }
        @Override protected void onDraw(Canvas c) { c.drawPath(line, paint); }
    }
}
