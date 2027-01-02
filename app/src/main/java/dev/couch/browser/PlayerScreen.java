package dev.couch.browser;

import android.annotation.SuppressLint;
import android.content.ActivityNotFoundException;
import android.content.Intent;
import android.content.res.ColorStateList;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.drawable.GradientDrawable;
import android.net.Uri;
import android.view.Gravity;
import android.view.KeyEvent;
import android.view.View;
import android.view.ViewGroup;
import android.widget.FrameLayout;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;

import androidx.media3.common.C;
import androidx.media3.common.util.UnstableApi;

import java.util.ArrayList;
import java.util.List;

/** The controls over the picture. The picture itself is behind this view, in the engine's stage. */
@UnstableApi @SuppressLint("ViewConstructor")
final class PlayerScreen extends FrameLayout implements Screen, Engine.Host {
    private final MainActivity app;
    private final Ui ui;
    private final Tv tv;
    private final Engine engine;
    private Play play;

    /** Darkness only where words are, so the picture stays what it is: at the top, at the bottom, and less of it while only the line shows. */
    private final View high, low, foot;
    private final FrameLayout top, bar, mark;
    private final LinearLayout head;
    private final TextView title, sub, rated, story, clock, ends, time, aimed, name;
    private final TextView chapter, sent;
    /** Over the knob while it moves: the picture of that moment, its time, the name of the chapter. */
    private final LinearLayout aiming;
    private final Sheets.Window small;
    private final ImageView star;
    private final TextView calmTitle, calmSub, hint;
    private final LinearLayout heading, left, middle, right, choices;
    private final FrameLayout buttons;
    /** All buttons from left to right, whichever group they stand in. */
    private final List<View> tools = new ArrayList<>();
    private ImageView pause;
    private Shelf shelf;
    private long shelfAt;
    private final Timeline line;
    private final Sign sign;
    private long signUntil;
    private ImageView record, goLive;
    /** The icon that was used last: Down comes back to it. */
    private String used;
    private final View spinner;
    private TextView number;
    private LinearLayout card;
    private Readout details;
    private boolean detailsOn;
    private final LinearLayout net;
    private final TextView flow;
    private long slow;
    private String trouble;
    private boolean open;
    private long hideAt, aim = -1;
    private int saved;
    private TvDb.Show show, after;
    private long guideFor;
    private boolean stay, scrobbled;
    private int digits = -1;
    static long sleepAt;

    PlayerScreen(MainActivity app, Engine engine) {
        super(app);
        this.app = app;
        this.engine = engine;
        ui = app.ui;
        tv = app.tv;
        setFocusable(true);
        if (android.os.Build.VERSION.SDK_INT >= 26) setDefaultFocusHighlightEnabled(false);

        high = shade(GradientDrawable.Orientation.TOP_BOTTOM, 330, 0xDB, Gravity.TOP);
        low = shade(GradientDrawable.Orientation.BOTTOM_TOP, 600, 0xF0, Gravity.BOTTOM);
        foot = shade(GradientDrawable.Orientation.BOTTOM_TOP, 320, 0xCC, Gravity.BOTTOM);

        top = layer(new FrameLayout(app));
        right(top, clock = over(ui.title("", 48)), 54);
        right(top, ends = over(ui.text("", 28, 500, Ui.SOFT)), 114);
        net = ui.line();
        net.addView(ui.icon(R.drawable.ic_low, Loading.WARN), ui.lp(26, 26, 0, 0));
        net.addView(flow = over(ui.text("", 24, 600, Loading.WARN)), ui.lp(-2, -2, 12, 0));
        net.setVisibility(GONE);
        right(top, net, 160);
        detailsOn = tv.on("details", false);
        addView(top, new LayoutParams(-1, ui.px(300)));

        // What it is, at the top left.
        heading = ui.column();
        LinearLayout facts = ui.line();
        title = over(ui.title("", 48));
        Ui.oneLine(title);
        sub = over(ui.text("", 28, 500, Ui.SOFT));
        Ui.oneLine(sub);
        sub.setMaxWidth(ui.px(1180));
        rated = over(ui.text("", 28, 600, Ui.SOFT));
        star = ui.icon(R.drawable.ic_star_full, Loading.WARN);
        facts.addView(sub);
        facts.addView(star, ui.lp(26, 26, 24, 0));
        facts.addView(rated, ui.lp(-2, -2, 10, 0));
        heading.addView(title, ui.lp(-1, -2, 0, 0));
        heading.addView(facts, ui.lp(-1, 40, 0, 4));
        top.addView(heading, ui.at(EDGE, 54, 1340, -2));

        // Paused for a while: the poster, the name and the story.
        head = layer(ui.line());
        head.setGravity(Gravity.BOTTOM);
        mark = new FrameLayout(app);
        mark.setClipToOutline(true);
        head.addView(mark, ui.lp(200, 300, 0, 0));
        LinearLayout words = ui.column();
        calmTitle = over(ui.title("", 64));
        Ui.oneLine(calmTitle);
        calmSub = over(ui.text("", 28, 600, Ui.TEXT));
        Ui.oneLine(calmSub);
        story = over(ui.text("", 28, 500, Ui.SOFT));
        story.setLines(2);                                        // the same height with one line, or while it is on its way
        story.setEllipsize(android.text.TextUtils.TruncateAt.END);
        story.setLineSpacing(0, 1.25f);
        words.addView(calmTitle, ui.lp(-1, -2, 0, 0));
        words.addView(calmSub, ui.lp(-1, 40, 0, 10));
        words.addView(story, ui.lp(1060, -2, 0, 10));
        head.addView(words, new LinearLayout.LayoutParams(0, -2, 1));
        LayoutParams hp = new LayoutParams(-1, ui.px(300), Gravity.BOTTOM);
        hp.setMargins(ui.px(EDGE), 0, ui.px(EDGE), ui.px(77));
        addView(head, hp);

        // The time, under it the line, under that the buttons in three groups, and at the very bottom what Down brings.
        bar = layer(new FrameLayout(app));
        line = new Timeline();
        bar.addView(line, ui.at(EDGE - Timeline.PAD, 42, 1920 - 2 * EDGE + 2 * Timeline.PAD, 48));
        time = over(ui.text("", 28, 600, Ui.TEXT));
        Ui.oneLine(time);
        bar.addView(time, ui.at(EDGE, 0, 1300, 40));             // of one size, so a new second only draws and never measures
        sent = ui.text("LIVE", 20, 700, Ui.TEXT);                // the red mark of the event cards, before the time of a channel
        sent.setGravity(Gravity.CENTER);
        sent.setBackground(ui.round(0xFFE5263A, 8));
        sent.setVisibility(GONE);
        bar.addView(sent, ui.at(EDGE, 4, 66, 32));
        aimed = over(ui.text("", 34, 700, Ui.TEXT));
        aimed.setGravity(Gravity.CENTER);
        chapter = over(ui.text("", 26, 500, Ui.SOFT));
        chapter.setGravity(Gravity.CENTER);
        Ui.oneLine(chapter);
        aiming = ui.column();
        aiming.setGravity(Gravity.CENTER_HORIZONTAL);
        aiming.setVisibility(INVISIBLE);
        aiming.addView(small = new Sheets.Window(app), new LinearLayout.LayoutParams(-2, -2));
        aiming.addView(aimed, ui.lp(-1, 46, 0, 18));
        aiming.addView(chapter, ui.lp(-1, 36, 0, 0));
        buttons = new FrameLayout(app);
        buttons.setClipChildren(false);
        left = ui.line(); middle = ui.line(); right = ui.line();
        buttons.addView(left, new LayoutParams(-2, -1, Gravity.START));
        buttons.addView(middle, new LayoutParams(-2, -1, Gravity.CENTER_HORIZONTAL));
        buttons.addView(right, new LayoutParams(-2, -1, Gravity.END));
        bar.addView(buttons, ui.at(EDGE, 104, 1920 - 2 * EDGE, PLAY));
        hint = over(ui.text("", 26, 600, Ui.SOFT));
        ui.trail(hint, R.drawable.ic_down, 26, 10, Ui.SOFT);
        bar.addView(hint, ui.at(EDGE, 268, -2, 40));
        buttons.setVisibility(INVISIBLE);
        hint.setVisibility(INVISIBLE);
        name = ui.text("", 26, 600, Ui.TEXT);
        name.setBackground(ui.round(Ui.alpha(Ui.mix(Ui.INK, Ui.HI, 0.1f), 0xF0), 12));
        name.setPadding(ui.px(16), ui.px(8), ui.px(16), ui.px(8));
        name.setVisibility(INVISIBLE);
        LayoutParams wp = new LayoutParams(-2, -2, Gravity.BOTTOM);
        wp.bottomMargin = ui.px(BAR - 268);
        bar.addView(name, wp);
        choices = ui.line();
        choices.setVisibility(GONE);
        LayoutParams asks = ui.at(0, 96, -2, 76);           // where "Next episode" stands too
        asks.gravity = Gravity.END | Gravity.TOP;
        asks.rightMargin = ui.px(EDGE);
        bar.addView(choices, asks);
        addView(bar, new LayoutParams(-1, ui.px(BAR), Gravity.BOTTOM));
        LayoutParams ap = new LayoutParams(ui.px(AIMED), -2, Gravity.BOTTOM);
        ap.bottomMargin = ui.px(BAR + 6);
        addView(aiming, ap);

        android.widget.ProgressBar turning = new android.widget.ProgressBar(app);
        turning.setIndeterminateTintList(ColorStateList.valueOf(Ui.TEXT));
        spinner = turning;
        spinner.setVisibility(GONE);
        addView(spinner, middle(96, 96, 0));
        sign = new Sign();
        sign.setVisibility(INVISIBLE);
        addView(sign, middle(120, 120, 0));
        number = ui.title("", 72);
        over(number);
        right(this, number, 196);
        number.setVisibility(GONE);
    }

    /** Nothing important is nearer to the side than this. */
    private static final int EDGE = 96, BAR = 330, ICON = 84, PLAY = 104, AIMED = 480;
    /** So much lower the line stands while nothing else is there. */
    private static final int SINK = 170;

    /** Fades as a whole without a second drawing surface: nothing in it covers anything else. */
    private static <T extends ViewGroup> T layer(T f) {
        f.setClipChildren(false);
        f.forceHasOverlappingRendering(false);
        f.setVisibility(INVISIBLE);
        return f;
    }

    /** The middle of what the words leave free. */
    private LayoutParams middle(int w, int h, int under) {
        LayoutParams p = new LayoutParams(w > 0 ? ui.px(w) : w, h > 0 ? ui.px(h) : h, Gravity.CENTER);
        p.bottomMargin = ui.px(40 - under);
        return p;
    }

    private View shade(GradientDrawable.Orientation from, int height, int most, int edge) {
        View v = new View(app);
        v.setBackground(new GradientDrawable(from, new int[]{Ui.alpha(Ui.INK, most), Ui.alpha(Ui.INK, most * 7 / 10), Ui.alpha(Ui.INK, most / 3), Ui.alpha(Ui.INK, 0)}));
        v.forceHasOverlappingRendering(false);
        v.setVisibility(INVISIBLE);
        addView(v, new LayoutParams(-1, ui.px(height), edge));
        return v;
    }

    /** Words straight on the picture stay readable on snow. */
    private TextView over(TextView t) { t.setShadowLayer(ui.px(10), 0, ui.px(2), Ui.alpha(Ui.INK, 0xA6)); return t; }

    private void right(FrameLayout in, View v, int y) {
        LayoutParams p = new LayoutParams(-2, -2, Gravity.END);
        p.setMargins(0, ui.px(y), ui.px(EDGE), 0);
        in.addView(v, p);
    }

    // ---- what is on the screen: everything, only the line while it moves, or nothing

    private boolean peek;

    private void layers() {
        boolean all = open && !calm, asks = askedAt > 0;
        fade(high, open || shelf != null);
        fade(top, open || shelf != null);
        heading.setVisibility(calm ? INVISIBLE : VISIBLE);
        fade(low, open);
        fade(head, open && calm);
        fade(foot, peek);
        fade(bar, all || peek);
        fade(buttons, all && !asks);
        fade(hint, all && !asks && hint.length() > 0);
        float low = peek && !open ? ui.px(SINK) : 0;
        if (all || peek) bar.animate().translationY(low).start();
        aiming.setTranslationY(low);
        line.setVisibility(asks ? INVISIBLE : VISIBLE);
        time.setVisibility(asks ? INVISIBLE : VISIBLE);
        placeTip();
        engine.lift(shelf != null ? 0.46f : open ? 0.36f : peek ? 0.12f : 0);
    }

    private void fade(View v, boolean on) {
        if (Boolean.valueOf(on).equals(v.getTag()) || !on && v.getTag() == null) return;
        v.setTag(on);
        v.animate().cancel();
        float down = v == bar ? ui.px(24) : 0;
        if (on && v.getVisibility() != VISIBLE) { v.setAlpha(0); v.setTranslationY(v == bar && peek && !open ? ui.px(SINK) : down); v.setVisibility(VISIBLE); }
        v.animate().alpha(on ? 1 : 0).translationY(on ? 0 : v == bar ? v.getTranslationY() + down : down).setDuration(180).withEndAction(on ? null : () -> v.setVisibility(INVISIBLE)).start();
    }

    /** Only the line, for as long as it moves and a moment after. */
    private void peek() {
        if (open || shelf != null || card != null) return;
        peek = true;
        layers();
        removeCallbacks(unpeek);
        postDelayed(unpeek, 1300);
    }
    private final Runnable unpeek = this::unpeek;
    private void unpeek() {
        removeCallbacks(unpeek);
        if (!peek) return;
        if (aim >= 0) { postDelayed(unpeek, 1300); return; }
        peek = false;
        layers();
    }

    // ---------------------------------------------------------------- starting

    void start(Play p, long from) {
        if (p != play) saveProgress(false);
        play = p;
        engine.host = this;
        begin();
        engine.play(p, from);
        along();
        app.keepOn(true);
        if (p.ask && from > 30000 && !p.live()) ask(from);
        open(true);
    }

    /** With others, if this TV is in a room. */
    void along() { if (tv.rooms.room == null && together == null) return; if (together == null) together = new Together(app, this, engine); if (play != null) together.began(play); }
    private Together together;
    Play play() { return play; }
    boolean opened() { return open; }
    /** What the button shows while all wait for somebody. */
    void stands(boolean want) { refresh(); }
    private void seek(long ms) { if (together == null || !together.seek(ms)) engine.seek(ms); }
    private void together() {
        if (together != null && together.on()) together.people();
        else Together.ask(app, tv.rooms.title(play, engine.length()), engine.position(), true, new java.util.LinkedHashSet<>(), null);
    }

    /** Takes over something that is already playing, such as the small picture in the guide. */
    void adopt(Play p) {
        play = p;
        engine.host = this;
        engine.volume(1);
        begin();
        app.keepOn(true);
        open(true);
    }

    private void begin() {
        shelf(false);
        dropCard();
        dropTip();
        unask();
        calm(false);
        tipKind = -1;
        tipFor = 0;
        tipGone = stay = scrobbled = stepping = false;
        used = null;
        parts = null;
        film = null;
        saved = 0;
        aim = -1;
        show = after = null;
        guideFor = 0;
        if (play.live()) { tv.keep("last", play.key); tv.db.watch(tv.who(), watched(0, 0, false)); }
        fill();
        removeCallbacks(tick);
        post(tick);
        if (play.kind != Item.MOVIE || play.file != null || play.now() == null || !play.now().service.tells()) return;
        final Play mine = play;
        tv.ask(() -> tv.sync.info(mine.now().service, mine.now().item).optJSONObject("info"), (o, why) -> {
            if (o == null || play != mine) return;
            film = o;
            parts = null;
            if (story.length() == 0 && !Play.text(o, "plot").isEmpty()) {
                story.setText(Play.text(o, "plot"));
                story.setAlpha(0);
                story.animate().alpha(1).setDuration(200).start();
            }
            if (facts.isEmpty()) facts = Play.text(o, "genre").toLowerCase(java.util.Locale.ROOT);
            refresh();
        });
    }

    /** Facts, marks and story from what the lists and the title's page already have. What comes later only fades in. */
    private void about() {
        Play.Episode e = play.episode();
        String text = "", rate = "";
        boolean coming = false;
        facts = play.sub == null ? "" : play.sub;
        if (e != null) {
            String when = e.note("");
            String of = play.item == null || title(play).equals(play.item.name) ? "" : play.item.name + ", ";
            facts = (of.isEmpty() ? e.place() : of + e.place().substring(0, 1).toLowerCase(java.util.Locale.ROOT) + e.place().substring(1)) + (when.isEmpty() ? "" : ", " + when);
            text = e.plot == null ? "" : e.plot;            // its own or none: that of the show is about something else
            rate = mark(e.rating);
        } else if (play.past != null) text = play.past.text == null ? "" : play.past.text;
        else if (play.kind == Item.MOVIE && play.file == null && play.item != null) {
            text = BrowseScreen.plotOf(tv.db.more(play.item.id)[3]);
            rate = mark(play.item.rating);
            facts = Tv.kinds(play.item);
            coming = play.now() != null && play.now().service.tells();
            String had = coming ? tv.db.info(HomeFilms.card(play.now().service, play.now().item), 30 * 86400000L) : null;
            if (had != null) try {
                org.json.JSONObject o = new org.json.JSONObject(had).optJSONObject("info");
                if (o != null) {
                    if (text.isEmpty()) text = Play.text(o, "plot");
                    if (facts.isEmpty()) facts = Play.text(o, "genre").toLowerCase(java.util.Locale.ROOT);
                    if (o.optInt("duration_secs") > 0) facts += (facts.isEmpty() ? "" : ", ") + Tv.minutes(o.optInt("duration_secs"));
                }
            } catch (org.json.JSONException bad) { /* it is asked for again */ }
        }
        story.animate().cancel();
        story.setAlpha(1);
        story.setText(text);
        Ui.gone(story, text.isEmpty() && !coming);
        Loading.set(rated, rate);
        Ui.gone(star, rate.isEmpty());
    }

    /** The mark beside the star; for the tests. */
    String rated() { return rated.getText().toString(); }
    private static String mark(float r) { return !(r > 0) ? "" : r == (int) r ? "" + (int) r : "" + Math.round(r * 10) / 10f; }

    // ---- "continue or from the start"; without an answer it continues

    private static final long ANSWER = 6000;
    private long askedAt;

    private void ask(long from) {
        engine.pause(true);
        askedAt = android.os.SystemClock.uptimeMillis();
        choice("From the start", R.drawable.ic_restart, false);
        choice("Continue from " + SeekBarView.clock((int) (from / 1000)), R.drawable.ic_play, true).to(1, ANSWER);
        Ui.closeEnds(choices);
        choices.setVisibility(VISIBLE);
        layers();
        if (open) focusControls();
    }

    private Fill choice(String label, int icon, boolean go) {
        LinearLayout b = ui.button(label, icon, 76, 0, () -> answer(go));
        Fill f = filled(b, 0);
        choices.addView(b, ui.lp(-2, 76, choices.getChildCount() == 0 ? 0 : 16, 0));
        return f;
    }

    private void answer(boolean go) {
        unask();
        if (!go) engine.seek(0);
        engine.pause(false);
        hideAt = stays();
        focusControls();
        refresh();
    }

    /** When the controls go away again. */
    private long stays() { return android.os.SystemClock.uptimeMillis() + Long.parseLong(app.tv.set("panelhide", "5")) * 1000; }

    private void unask() {
        askedAt = 0;
        choices.removeAllViews();
        choices.setVisibility(GONE);
        layers();
    }

    // ---- paused for a while: only the poster, the name, the story and what is left

    private boolean calm;

    private void calm(boolean on) {
        if (calm == on) return;
        calm = on;
        if (on) requestFocus();                                   // the buttons go away
        layers();
        refresh();
    }

    /** What the episode is about, or else the show. */
    @Override public void focusFirst() { if (shelf != null) shelf.focusFirst(); else if (open) focusControls(); else requestFocus(); }

    @Override public void again() { engine.host = this; app.full(); app.keepOn(!engine.paused()); if (shelf != null) shelf.focusFirst(); else requestFocus(); }

    @Override public void closed() {
        if (together != null) together.close();
        removeCallbacks(tick);
        removeCallbacks(landing);
        removeCallbacks(jump);
        removeCallbacks(unpeek);
        removeCallbacks(redraw);
        saveProgress(true);
        if (engine.host == this) engine.host = null;
        app.keepOn(false);
    }

    // ---------------------------------------------------------------- what the engine says

    @Override public void changed() {
        if (play == null) return;
        if (engine.player != null && engine.player.isPlaying()) {
            if (trouble != null) dropCard();
            if (!scrobbled) { scrobbled = true; scrobble("start"); }
        }
        app.keepOn(!engine.paused());
        refresh();
    }

    @Override public void trouble(String kind) {
        if (card != null && kind.equals(trouble)) return;               // still the same; leave the highlight where it is
        String name = play.live() ? play.item.name : play.title;
        if (kind.equals("screens")) {
            TvDb.Service s = play.now().service;
            card("Too many screens", "Your service allows " + (s.screens == 1 ? "1 screen" : s.screens + " screens") + " at a time and " + (s.screens == 1 ? "another one is" : "they are all") + " on. Stop it there, then try again. After a change of VPN it can also be your own last connection, which is counted for about 5 minutes.", kind);
        } else if (kind.equals("expired")) card("This subscription has ended", "Renew it with your provider, then try again.", kind);
        else if (kind.equals("format")) card(name + " can\u2019t be shown here", "This Fire TV has no decoder for it. Another player or another version may work.", kind);
        else card(play.live() ? name + " isn\u2019t sending a picture" : name + " won\u2019t open", play.live() ? "The channel may be down. We\u2019ll keep trying while you wait." : "The service did not send it. Try again, or pick another version.", kind);
    }

    @Override public void ended() {
        if (play.next() != null && tv.on("autonext", true) && !stay) { step(1); return; }
        app.pop();
    }

    private void card(String head, String words, String kind) {
        dropCard();
        shelf(false);
        app.closePanel();
        trouble = kind;
        spinner.setVisibility(GONE);
        LinearLayout c = ui.line(), text = ui.column();
        c.setGravity(Gravity.CENTER);
        c.setBackgroundColor(Ui.alpha(Ui.INK, 0xBF));
        text.addView(ui.title(head, 44));
        TextView w = ui.text(words, 28, 500, Ui.SOFT);
        w.setLineSpacing(0, 1.2f);
        text.addView(w, ui.lp(-1, -2, 0, 16));
        LinearLayout b = ui.line();
        View first = way(b, "Try again", R.drawable.ic_reload, () -> { dropCard(); requestFocus(); engine.retry(); });
        if (kind.equals("screens")) way(b, "Close the others", R.drawable.ic_unplug, this::onlyThis);
        else if (play.live() && play.around.size() > 1) way(b, "Next channel", R.drawable.ic_next, () -> zap(1));
        else if (play.swaps() || !play.sizes() && play.versions.size() > 1) way(b, "Other version", R.drawable.ic_list, this::versions);
        else if (play.sizes()) way(b, "Other picture", R.drawable.ic_monitor, this::size);
        else way(b, "Go back", R.drawable.ic_back, app::onBackPressed);
        text.addView(b, ui.lp(-1, 76, 0, 32));
        c.addView(text, ui.lp(920, -2, 0, 0));
        card = c;
        open(false);
        addView(c, new LayoutParams(-1, -1));
        first.requestFocus();
    }

    private View way(LinearLayout in, String label, int icon, Runnable press) {
        LinearLayout b = ui.button(label, icon, 76, 0, press);
        filled(b, Ui.FAINT);
        in.addView(b, ui.lp(-2, 76, in.getChildCount() == 0 ? 0 : 16, 0));
        return b;
    }

    private void dropCard() {
        boolean had = card != null && card.hasFocus();
        if (card != null) removeView(card);
        card = null;
        trouble = null;
        if (had) requestFocus();
    }

    // ---------------------------------------------------------------- every half second

    private final Runnable tick = new Runnable() {
        @Override public void run() {
            if (play == null) return;
            long now = android.os.SystemClock.uptimeMillis();
            if (askedAt > 0 && now > askedAt + ANSWER && app.quiet()) answer(true);
            if (open && askedAt == 0 && now > hideAt && app.quiet()) { if (!engine.paused()) open(false); else if (card == null) calm(true); }
            engine.watchPicture();
            if (trouble == null) engine.fit();
            if (shelf != null && now > shelfAt + 20000 && !engine.paused() && app.quiet()) shelf(false);
            if (saved == 8 && Shelf.alike(play)) like(play, null);          // early, so that it is there when asked for
            refresh();
            if (++saved % 30 == 0) saveProgress(false);
            if (sleepAt > 0 && System.currentTimeMillis() > sleepAt) { sleepAt = 0; app.goHome(); app.moveTaskToBack(true); return; }      // the TV can switch itself off now
            engine.mark();
            postDelayed(this, 500);
        }
    };

    /** One line in the middle while the connection comes back. */
    private TextView note;
    private void note(String s) {
        if (note == null && s == null) return;
        if (note == null) {
            note = ui.text("", 28, 600, Ui.TEXT);
            over(note);
            LayoutParams p = new LayoutParams(-2, -2, Gravity.CENTER);
            p.topMargin = ui.px(120);                          // between the turning ring and the name
            addView(note, p);
        }
        if (s != null) note.setText(s);
        Ui.gone(note, s == null || card != null);
    }

    private void refresh() {
        if (play == null) return;
        boolean wait = engine.waiting() && trouble == null, paused = engine.paused();
        if (headset != null) headset.tell(String.valueOf(title.getText()), String.valueOf(sub.getText()), play.live(), paused || trouble != null, wait, engine.position(), engine.length());
        long t = android.os.SystemClock.uptimeMillis();
        if (!wait) slow = 0; else if (slow == 0) slow = t;
        String n = engine.note(true);
        if (n == null && slow > 0 && t - slow > 2500 && play.file == null) { long v = engine.meter().rate(3000, Net.now()); n = v > 0 ? "Loading at " + Engine.mbps(v) : "Waiting for the server"; }
        note(n);
        // Numbers of the network only when it is the trouble. All of them are in More.
        String f = n == null && !calm && engine.tight() && tv.on("netline", true) ? engine.flow() : null;
        Ui.gone(net, f == null);
        if (f != null) Loading.set(flow, f);
        // The ring, once waiting takes longer than a blink; the sign otherwise, but not before there is a picture.
        boolean ring = wait && t - slow >= BLINK;
        if (wait && !ring) { removeCallbacks(redraw); postDelayed(redraw, BLINK); }
        spinner.setVisibility(ring ? VISIBLE : GONE);
        sign.play(paused);
        if (pause != null) face(pause, paused ? "Play" : "Pause", paused ? R.drawable.ic_play : R.drawable.ic_pause);
        Loading.set(clock, Tv.clock(System.currentTimeMillis()));
        fade(sign, !ring && trouble == null && askedAt == 0 && shelf == null && !detailsOn && t < signUntil && !open);
        if (play.live()) liveTimes(); else filmTimes();
        if (detailsOn) showDetails();
        offers();
    }

    private static final int BLINK = 250;
    private final Runnable redraw = this::refresh;

    /** The time on the picture, and quietly what it is part of. */
    private void time(String now, String of) {
        String s = now + of;
        if (s.contentEquals(time.getText())) return;
        android.text.SpannableString x = new android.text.SpannableString(s);
        x.setSpan(new android.text.style.ForegroundColorSpan(Ui.SOFT), now.length(), s.length(), 0);
        time.setText(x);
    }

    /** Where a jump will land, over the knob while it moves. */
    private void aimed(String s, float part, String of) {
        boolean on = aim >= 0 && (peek || open);
        aiming.setVisibility(on ? VISIBLE : INVISIBLE);
        if (aim < 0) return;
        Loading.set(aimed, s);
        Loading.set(chapter, of);
        Ui.gone(chapter, of.isEmpty());
        if (!play.live()) small.show(aim);
        float x = ui.px(EDGE) + (getWidth() - 2 * ui.px(EDGE)) * Math.max(0, Math.min(1, part)) - ui.px(AIMED) / 2f;
        // At the ends the time stays over the knob as long as nothing wider is there.
        float room = small.sheets() != null ? ui.px(EDGE) : ui.px(130) - ui.px(AIMED) / 2f;
        aiming.setTranslationX(Math.max(room, Math.min(getWidth() - ui.px(AIMED) - room, x)));
    }

    private void filmTimes() {
        long at = aim >= 0 ? aim : engine.position(), len = engine.length();
        String here = SeekBarView.clock((int) (at / 1000));
        Ui.gone(sent, true);
        time.setTranslationX(0);
        String part = chapter(at);
        time(here, (len > 0 ? " / " + SeekBarView.clock((int) (len / 1000)) : "") + (part.isEmpty() ? "" : "    " + part));
        float of = Math.max(1, len);
        line.set(at / of, engine.position() / of, engine.loaded() / of);
        if (cutsFrom != engine.chapters || cutsLen != len) cut(len);
        small.use(engine.sheets(), engine.from());
        if (peek || open) small.ahead(at);
        aimed(here, at / of, chapter(at));
        Loading.set(ends, len > 0 ? "Ends " + Tv.clock(System.currentTimeMillis() + (long) ((len - at) / engine.speed())) : "");
        Loading.set(sub, facts);
        if (calm) Loading.set(calmSub, len > 0 ? (facts.isEmpty() ? "" : facts + ", ") + Tv.minutes((int) ((len - at) / 1000)) + " left" : facts);
    }

    /** The episode has its own name on top. Without one the show stands there. */
    private static String title(Play p) { Play.Episode e = p.episode(); return e != null && e.title.isEmpty() && p.item != null ? p.item.name : p.title; }

    /** Where chapters begin, as parts of the whole. Those too close together to be seen are left out. */
    private void cut(long len) {
        cutsFrom = engine.chapters; cutsLen = len;
        float[] l = new float[cutsFrom.size()];
        int n = 0;
        float last = 0;
        for (Parts.Chapter c : cutsFrom) { float f = len <= 0 ? 0 : c.from / (float) len; if (f - last < 0.008f || f > 0.992f) continue; l[n++] = last = f; }
        cuts = java.util.Arrays.copyOf(l, n);
    }
    private float[] cuts = {};
    private List<Parts.Chapter> cutsFrom;
    private long cutsLen;

    private String chapter(long at) {
        String s = "";
        for (Parts.Chapter c : engine.chapters) if (c.from <= at) s = c.name; else break;
        return s;
    }

    private void liveTimes() {
        long now = System.currentTimeMillis(), behind = aim >= 0 ? aim : engine.behind(), at = now - behind;
        if (Math.abs(at - guideFor) > 60000 || show != null && !show.at(at)) {          // what is on the picture, which may be behind
            guideFor = at;
            List<TvDb.Show> l = tv.shows(play.item, at, at + 6 * 3600000L);
            show = !l.isEmpty() && l.get(0).at(at) ? l.get(0) : null;
            after = l.size() > (show == null ? 0 : 1) ? l.get(show == null ? 0 : 1) : null;
        }
        Loading.set(title, show != null ? show.title : play.item.name);
        Loading.set(calmTitle, title.getText().toString());
        String c = (play.item.num > 0 ? play.item.num + " " : "") + play.item.name;
        boolean late = behind > 12000;
        Loading.set(sub, show == null ? play.item.num > 0 ? "Channel " + play.item.num : "" : c + ", " + Tv.clock(show.start) + " to " + Tv.clock(show.stop));
        Loading.set(calmSub, sub.getText().toString());
        String text = show == null || show.text == null ? "" : show.text;
        Loading.set(story, text);
        Ui.gone(story, text.isEmpty());
        long a = show != null ? show.start : now - Math.max(60000, engine.room()), b = show != null ? show.stop : now;
        boolean marked = !late && askedAt == 0;
        Ui.gone(sent, !marked);
        time.setTranslationX(marked ? ui.px(82) : 0);
        long left = show == null ? 0 : Math.max(1, (show.stop - now) / 60000);
        time(late ? "-" + SeekBarView.clock((int) (behind / 1000)) : show == null ? "" : left < 60 ? left + " min left" : left / 60 + " h " + (left % 60 > 0 ? left % 60 + " min " : "") + "left",
            after != null ? "    Then " + after.title : "");
        float len = Math.max(1, b - a), part = (at - a) / len;
        line.set(part, (now - engine.room() - a) / len, (now - a) / len);
        aimed(aim == 0 ? "Live" : "-" + SeekBarView.clock((int) (behind / 1000)), part, "");
        boolean rec = recording();
        if (rec != (ends.getCompoundDrawables()[0] != null)) {
            if (rec) ui.lead(ends, R.drawable.ic_record, 24, 10, REC); else ends.setCompoundDrawables(null, null, null, null);
            ends.setTextColor(rec ? REC : Ui.SOFT);
        }
        Loading.set(ends, rec ? "Recording" : show != null ? "Ends " + Tv.clock(show.stop) : "");
        if (record != null) face(record, rec ? "Stop recording" : "Record", rec ? R.drawable.ic_stop : R.drawable.ic_record);
        if (goLive != null && (goLive.getVisibility() == VISIBLE) != late) {
            if (!late && goLive.hasFocus()) focusControls();
            Ui.gone(goLive, !late);
        }
    }

    private static final int REC = 0xFFFF8A7A;

    // ---------------------------------------------------------------- controls

    private void fill() {
        View was = buttons.findFocus();
        CharSequence had = was == null ? null : was.getContentDescription();
        for (LinearLayout g : new LinearLayout[]{left, middle, right}) g.removeAllViews();
        tools.clear();
        record = goLive = null;
        fade(name, false);
        ends.setCompoundDrawables(null, null, null, null);
        ends.setTextColor(Ui.SOFT);
        boolean live = play.live(), zaps = live && play.around.size() > 1, show = play.episodes.size() > 1;
        int kind = Shelf.kind(play);
        title.setText(title(play));
        calmTitle.setText(title.getText());
        about();
        Play.Episode e = play.episode();
        boolean channel = live || play.past != null;
        String art = e != null && (play.icon == null || play.icon.isEmpty()) ? e.pic : play.icon;      // of an episode the poster of its show
        art(channel ? play.item.name : null, art);
        // What it is, and whether it is kept.
        if (play.item != null && play.file == null) {
            more(channel ? play.item.name : null, art);
        }
        if (live) { goLive = tool(left, "Go live", R.drawable.ic_live, () -> { aim = 0; land(); refresh(); }); goLive.setVisibility(GONE); }
        else if (play.past != null && System.currentTimeMillis() < play.past.stop) tool(left, "Go live", R.drawable.ic_live, () -> app.watch(Play.of(tv, play.item), 0));
        // What everybody looks for, in the middle.
        if (zaps) tool(middle, "Previous channel", R.drawable.ic_previous, () -> zap(-1));
        else if (show) dim(tool(middle, "Previous episode", R.drawable.ic_previous, () -> step(-1)), play.at < 1);
        else if (!live) tool(middle, "Back 10 seconds", R.drawable.ic_back10, () -> nudge(-10000));
        pause = tool(middle, "Pause", R.drawable.ic_pause, this::press);
        if (zaps) tool(middle, "Next channel", R.drawable.ic_following, () -> zap(1));
        else if (show) dim(tool(middle, "Next episode", R.drawable.ic_following, () -> step(1)), play.next() == null);
        else if (!live) tool(middle, "Forward 10 seconds", R.drawable.ic_forward10, () -> nudge(10000));
        // How it is shown and heard.
        if (play.swaps()) tool(right, "Versions", R.drawable.ic_version, this::versions);
        tool(right, "Audio", R.drawable.ic_sound, this::audio);
        tool(right, "Subtitles", R.drawable.ic_subs, this::subtitles);
        if (live && tv.limits().record) record = tool(right, "Record", R.drawable.ic_record, () -> { if (!stopRecording()) record(); });
        tool(right, "Settings", R.drawable.ic_gear, this::more);
        hint.setText(kind == Shelf.NONE ? "" : Shelf.title(kind));
        layers();
        refresh();
        if (!open || !app.quiet() || card != null || askedAt > 0) return;
        // The highlight stays on the same button, so channels can be stepped through.
        for (View v : tools) if (had != null && had.equals(v.getContentDescription()) && v.isFocusable()) { v.requestFocus(); return; }
        focusControls();
    }

    /** The poster, or for a channel its mark. */
    private void art(String channel, String url) {
        int w = channel != null ? 132 : 200, h = channel != null ? 132 : 300;
        mark.setLayoutParams(ui.lp(w, h, 0, 0));
        mark.setBackground(ui.round(channel != null ? 0 : Ui.RAISED, channel != null ? 24 : 16));
        frame(channel != null || url != null && !url.isEmpty());
        View l = channel == null ? null : ui.letter(channel, w);
        if (l != null) mark.addView(l, new LayoutParams(-1, -1));
        ImageView i = new ImageView(app);
        i.setScaleType(channel != null ? ImageView.ScaleType.FIT_CENTER : ImageView.ScaleType.CENTER_CROP);
        mark.addView(i, new LayoutParams(-1, -1));
        app.pics.into(i, url, ui.px(channel != null ? w : 540), new Pics.Got() {      // a still is wide, and only its middle shows
            @Override public void on(android.graphics.Bitmap b) { if (l != null) l.setVisibility(INVISIBLE); frame(true); }
            @Override public void none() { if (channel == null) frame(false); }       // Home may still be fetching it: then it comes later
        });
    }
    /** Without a picture the words begin where it would have been. */
    private void frame(boolean on) {
        Ui.gone(mark, !on);
        View words = (View) calmTitle.getParent();
        ((LinearLayout.LayoutParams) words.getLayoutParams()).leftMargin = on ? ui.px(36) : 0;
        words.requestLayout();
    }
    /** For tests: whether the picture has its place. */
    boolean framed() { return mark.getVisibility() == VISIBLE; }

    /** Every button has its own soft ground, and the one that is highlighted turns white. */
    private ImageView tool(LinearLayout in, String label, int icon, Runnable press) {
        int size = in == middle && middle.getChildCount() == 1 || icon == R.drawable.ic_pause ? PLAY : ICON;
        ImageView[] me = {null};
        ImageView v = me[0] = ui.dot(label, icon, size, () -> { used = moves(me[0].getContentDescription()) ? null : me[0].getContentDescription().toString(); press.run(); });
        if (size == PLAY) { int p = ui.px(27); v.setPadding(p, p, p, p); }
        v.setBackground(ui.round(GROUND, size / 2));
        v.setOnFocusChangeListener((x, on) -> {
            v.setBackground(ui.round(on ? Ui.TEXT : GROUND, size / 2));
            v.setImageTintList(ColorStateList.valueOf(on ? Ui.INK : Ui.TEXT));
            named(v, on);
        });
        put(in, v, size, size);
        return v;
    }
    private static final int GROUND = 0x24FFFFFF;
    private void put(LinearLayout in, View v, int w, int h) { in.addView(v, ui.lp(w, h, in.getChildCount() == 0 ? 0 : 16, 0)); tools.add(v); }

    /** The picture of it in a circle, and the way to its story. */
    private void more(String channel, String url) {
        LinearLayout b = ui.button("About", 0, ICON, GROUND, this::story);
        b.setPadding(ui.px(10), 0, ui.px(32), 0);
        FrameLayout f = new FrameLayout(app);
        f.setBackground(ui.round(Ui.RAISED, 32));
        f.setClipToOutline(true);
        View l = channel == null ? null : ui.letter(channel, 64);
        if (l != null) f.addView(l, new LayoutParams(-1, -1));
        ImageView i = new ImageView(app);
        i.setScaleType(channel != null ? ImageView.ScaleType.FIT_CENTER : ImageView.ScaleType.CENTER_CROP);
        f.addView(i, new LayoutParams(-1, -1));
        app.pics.into(i, url, ui.px(132), new Pics.Got() {
            @Override public void on(android.graphics.Bitmap x) { if (l != null) l.setVisibility(INVISIBLE); i.setImageBitmap(Faces.circle(x, ui.px(64), Ui.RAISED, channel == null)); }
            @Override public void none() { if (channel == null) Ui.gone(f, true); }
        });
        b.addView(f, 0, ui.lp(64, 64, 0, 0));
        TextView t = (TextView) b.getChildAt(1);
        ((LinearLayout.LayoutParams) t.getLayoutParams()).leftMargin = ui.px(18);
        b.setOnFocusChangeListener((v, on) -> { b.setBackground(ui.round(on ? Ui.TEXT : GROUND, ICON / 2)); t.setTextColor(on ? Ui.INK : Ui.TEXT); });
        put(left, b, -2, ICON);
    }

    private void story() {
        used = "About";
        List<SidePanel.Item> l = new ArrayList<>();
        final Item t = play.item;
        boolean channel = play.live() || play.past != null;
        if (!channel) l.add(new SidePanel.Item(play.episode() != null ? "Open the show" : "Open its page", R.drawable.ic_open, null, () -> { app.pop(); app.openTitle(t); }));
        else l.add(new SidePanel.Item("Guide", R.drawable.ic_calendar, null, app::showChannels));
        if (play.item != null) {
            boolean in = tv.db.has(tv.who(), kept(), play.item.key());
            l.add(new SidePanel.Item(in ? "Saved" : kept().equals(TvDb.FAV) ? "Add to favourites" : "Save to My list", in ? R.drawable.ic_heart_full : R.drawable.ic_heart, null, () -> app.save(play.item, kept())));
        }
        if (Shelf.alike(play)) l.add(new SidePanel.Item(Shelf.title(Shelf.LIKE), R.drawable.ic_layers, null, () -> shelf(Shelf.LIKE)));
        String text = story.getText().toString(), under = sub.getText().toString() + (rated.length() > 0 ? ", rated " + rated.getText() : "");
        open(false);
        app.openPanel(title.getText().toString(), under + (text.isEmpty() ? "" : "\n\n" + text), l, false);
        if (app.panel() != null) app.panel().tall();
    }

    private String kept() { return play.live() || play.past != null ? TvDb.FAV : TvDb.MINE; }

    private static void dim(View v, boolean on) { v.setAlpha(on ? 0.3f : 1); v.setFocusable(!on); }

    /** Everybody knows these. */
    private static boolean moves(CharSequence name) { String s = name.toString(); return s.equals("Play") || s.equals("Pause") || s.startsWith("Previous ") || s.startsWith("Next ") || s.endsWith(" 10 seconds"); }

    /** The name of the highlighted icon, under it. */
    private void named(View v, boolean on) {
        CharSequence s = v.getContentDescription();
        if (!on || moves(s)) { fade(name, false); return; }
        name.setText(s);
        fade(name, true);
        name.post(() -> {                                         // when both have their places
            if (!v.isFocused()) return;
            float x = buttons.getLeft() + ((View) v.getParent()).getLeft() + v.getLeft() + (v.getWidth() - name.getWidth()) / 2f;
            name.setTranslationX(Math.min(Math.max(ui.px(EDGE - 40), x), getWidth() - ui.px(EDGE - 40) - name.getWidth()));
        });
    }

    private void face(ImageView tool, String label, int icon) {
        if (label.contentEquals(tool.getContentDescription())) return;
        tool.setContentDescription(label);
        tool.setImageResource(icon);
        if (tool.isFocused()) named(tool, true);
    }

    private void focusControls() { View v = askedAt > 0 ? choices.getChildAt(1) : pause; (v == null ? line : v).requestFocus(); }

    /** Down from the line: the button that was used last, or else the one in the middle. */
    private void focusIcons() {
        for (View v : tools) if (used != null && used.contentEquals(v.getContentDescription()) && v.getVisibility() == VISIBLE && v.isFocusable()) { v.requestFocus(); return; }
        focusControls();
    }

    /** One button to the left or to the right, past those that do nothing now. */
    private void beside(int by) {
        for (int i = tools.indexOf(buttons.findFocus()) + by; i >= 0 && i < tools.size(); i += by) {
            View v = tools.get(i);
            if (v.getVisibility() == VISIBLE && v.isFocusable()) { v.requestFocus(); return; }
        }
    }

    // ---- the shelf at the bottom

    void shelf(boolean on) { shelf(on ? Shelf.kind(play) : Shelf.NONE); }

    void alike() { if (shelf != null) shelf(false); if (Shelf.alike(play)) shelf(Shelf.LIKE); }
    String key() { return play == null ? "" : play.key; }
    /** From the phone: a place on the line. */
    void to(long ms) { if (play != null && !play.live() && engine.length() > 0) { seek(Math.min(ms, engine.length() - 1000)); if (shelf == null) open(true); refresh(); } }

    /** What the phone shows about it. */
    org.json.JSONObject tell() throws org.json.JSONException {
        if (play == null) return null;
        boolean live = play.live();
        Play.Episode e = play.episode();
        String under = live ? show != null && show.at(System.currentTimeMillis()) ? show.title + ", until " + Tv.clock(show.stop) : tv.onNow(play.item) : e != null && play.item != null ? "S" + e.season + " E" + e.num + ", " + play.item.name : play.sub == null ? "" : play.sub;
        return new org.json.JSONObject().put("title", e != null && !e.title.isEmpty() ? e.title : play.title).put("sub", under).put("pic", play.icon == null ? "" : play.icon).put("live", live).put("paused", engine.paused())
                .put("prev", live ? play.around.size() > 1 : play.at > 0).put("next", live ? play.around.size() > 1 : play.next() != null).put("list", Shelf.kind(play) == Shelf.EPISODES || Shelf.kind(play) == Shelf.CHANNELS).put("alike", Shelf.alike(play))
                .put("pos", engine.position() / 1000).put("len", Math.max(0, engine.length() / 1000));
    }

    private void shelf(int kind) {
        boolean on = kind != Shelf.NONE;
        if (on == (shelf != null)) return;
        if (on) {
            open(false);
            shelfAt = android.os.SystemClock.uptimeMillis();
            shelf = new Shelf(app, this, play, kind);
            addView(shelf, new LayoutParams(-1, -1));
            hold();
            shelf.focusFirst();
        } else {
            Shelf s = shelf;
            boolean had = s.hasFocus();
            shelf = null;
            if (had) requestFocus();
            s.leave();
        }
        layers();
    }

    /** The highlight waits on the screen itself until there is something to highlight. */
    void hold() { requestFocus(); }
    void controls() { shelf(false); open(true); }
    /** How much of this was seen. */
    float part() { long n = engine.length(); return n > 0 ? engine.position() / (float) n : 0; }

    void like(Play p, Runnable then) {
        if (p.like != null) { if (then != null) then.run(); return; }
        tv.ask(() -> TitleScreen.alike(app, p.item), (l, why) -> { if (p.like == null) p.like = l == null ? new ArrayList<>() : l; if (then != null) then.run(); });
    }

    private void open(boolean on) {
        if (on) shelf(false);
        hideAt = stays();
        if (on == open) { if (on && calm) { calm(false); focusControls(); } return; }
        open = on;
        used = null;
        peek = false;
        if (!on && aim >= 0) land();
        calm(false);
        layers();
        placeTip();
        if (on) focusControls();
        else if (tip != null && (tipKind == NEXT || tipFor < 10000)) tip.requestFocus();
        else requestFocus();
        refresh();
    }

    void toggle() {
        if (together != null && together.toggle()) { hideAt = stays(); return; }
        engine.pause(!engine.paused());
        scrobble(engine.paused() ? "pause" : "start");
        hideAt = stays();
        signUntil = android.os.SystemClock.uptimeMillis() + 700;
        removeCallbacks(redraw);
        postDelayed(redraw, 710);
        refresh();
    }

    /** OK on the picture or on the line: pauses and shows everything, or plays on and lets it fade. */
    private void press() {
        if (engine.hurry()) return;
        toggle();
        open(engine.paused());
    }

    /** How far rewind and fast forward go. */
    private int jumpMs() { return tv.num("keys.jump", 30) * 1000; }

    @Override public boolean key(KeyEvent e) {
        int k = e.getKeyCode();
        boolean down = e.getAction() == KeyEvent.ACTION_DOWN, once = down && e.getRepeatCount() == 0;
        if (down) hideAt = stays();
        if (askedAt > 0) {
            if (k == KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE || k == KeyEvent.KEYCODE_MEDIA_PLAY) { if (once) answer(true); return true; }
            return k != KeyEvent.KEYCODE_DPAD_LEFT && k != KeyEvent.KEYCODE_DPAD_RIGHT && k != KeyEvent.KEYCODE_DPAD_CENTER && k != KeyEvent.KEYCODE_ENTER && k != KeyEvent.KEYCODE_BACK;
        }
        if (calm && k != KeyEvent.KEYCODE_BACK) {
            boolean ok = k == KeyEvent.KEYCODE_DPAD_CENTER || k == KeyEvent.KEYCODE_ENTER;
            if (once) { calm(false); focusControls(); if (ok) press(); }
            if (ok || k >= KeyEvent.KEYCODE_DPAD_UP && k <= KeyEvent.KEYCODE_DPAD_RIGHT) { eaten = k; return true; }
        }
        if (k == eaten) { if (!down) eaten = 0; if (!down || !once) return true; eaten = 0; }
        if (shelf != null) { shelfAt = android.os.SystemClock.uptimeMillis(); if (shelf.key(e)) return true; }
        switch (k) {
            case KeyEvent.KEYCODE_MENU: if (once) more(); return true;
            case KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE: if (once) { toggle(); if (shelf == null) open(engine.paused()); } return true;
            case KeyEvent.KEYCODE_MEDIA_PLAY: if (once && engine.paused()) { toggle(); if (shelf == null) open(false); } return true;
            case KeyEvent.KEYCODE_MEDIA_PAUSE: if (once && !engine.paused()) { toggle(); if (shelf == null) open(true); } return true;
            case KeyEvent.KEYCODE_MEDIA_FAST_FORWARD: move(e, jumpMs()); return true;
            case KeyEvent.KEYCODE_MEDIA_REWIND: move(e, -jumpMs()); return true;
            case KeyEvent.KEYCODE_MEDIA_NEXT: if (once) { if (play.live()) zap(1); else if (play.next() != null) step(1); } return true;
            case KeyEvent.KEYCODE_MEDIA_PREVIOUS: if (once) { if (play.live()) zap(-1); else if (play.at > 0) step(-1); } return true;
            case KeyEvent.KEYCODE_CHANNEL_UP: if (once) zap(1); return true;
            case KeyEvent.KEYCODE_CHANNEL_DOWN: if (once) zap(-1); return true;
            case KeyEvent.KEYCODE_LAST_CHANNEL: if (once) lastChannel(); return true;
            case KeyEvent.KEYCODE_INFO: if (once) { detailsOn = !detailsOn; tv.keep("details", detailsOn); showDetails(); } return true;
            case KeyEvent.KEYCODE_CAPTIONS: if (once) subtitles(); return true;
            case KeyEvent.KEYCODE_MEDIA_AUDIO_TRACK: if (once) audio(); return true;
            case KeyEvent.KEYCODE_MEDIA_STOP: if (once) app.pop(); return true;
            case KeyEvent.KEYCODE_MEDIA_RECORD: if (once && play.live() && tv.limits().record && !recording()) record(); return true;
        }
        if (play.live() && k >= KeyEvent.KEYCODE_0 && k <= KeyEvent.KEYCODE_9) { if (once) digit(k - KeyEvent.KEYCODE_0); return true; }
        if (open && shelf == null && card == null) {
            boolean icons = buttons.hasFocus(), offer = tip != null && tip.hasFocus();
            switch (k) {
                case KeyEvent.KEYCODE_DPAD_UP:
                    if (once) { if (icons) line.requestFocus(); else if (tip != null && !offer) tip.requestFocus(); }
                    return true;
                case KeyEvent.KEYCODE_DPAD_DOWN: if (once) { if (offer) line.requestFocus(); else if (!icons) focusIcons(); else if (Shelf.kind(play) != Shelf.NONE) shelf(true); } return true;
                case KeyEvent.KEYCODE_DPAD_LEFT:
                case KeyEvent.KEYCODE_DPAD_RIGHT: if (icons) { if (down) beside(k == KeyEvent.KEYCODE_DPAD_LEFT ? -1 : 1); return true; } move(e, k == KeyEvent.KEYCODE_DPAD_LEFT ? -pace(e.getRepeatCount()) : pace(e.getRepeatCount())); return true;
                case KeyEvent.KEYCODE_DPAD_CENTER:
                case KeyEvent.KEYCODE_ENTER: if (findFocus() != this) return false; if (once) press(); return true;
            }
        }
        if (open || shelf != null || card != null || findFocus() != this && (tip == null || !tip.hasFocus())) return false;
        // Nothing on screen but the picture.
        if (play.live() && play.around.size() > 1 && tv.set("keys.updown", "list").equals("zap") && (k == KeyEvent.KEYCODE_DPAD_UP || k == KeyEvent.KEYCODE_DPAD_DOWN)) { if (once) zap(k == KeyEvent.KEYCODE_DPAD_UP ? 1 : -1); return true; }
        switch (k) {
            case KeyEvent.KEYCODE_DPAD_UP: if (once) { if (Shelf.kind(play) == Shelf.CHANNELS) shelf(true); else { open(true); line.requestFocus(); } } return true;
            case KeyEvent.KEYCODE_DPAD_DOWN: if (once) open(true); return true;
            case KeyEvent.KEYCODE_DPAD_LEFT:
            case KeyEvent.KEYCODE_DPAD_RIGHT: move(e, k == KeyEvent.KEYCODE_DPAD_LEFT ? -pace(e.getRepeatCount()) : pace(e.getRepeatCount())); return true;
            case KeyEvent.KEYCODE_DPAD_CENTER:
            case KeyEvent.KEYCODE_ENTER:
                if (tip != null && tip.hasFocus()) return false;
                if (once) { if (tv.set("keys.ok", "pause").equals("pause")) press(); else if (!engine.hurry()) open(true); }
                return true;
        }
        return false;
    }

    private int eaten;                          // the key that ended the calm view does nothing else

    @Override public boolean back() {
        if (askedAt > 0) return false;
        if (digits >= 0) { digits = -1; number.setVisibility(GONE); return true; }
        if (shelf != null) { if (!shelf.back()) shelf(false); return true; }
        if (aim >= 0) { aim = -1; removeCallbacks(landing); if (!open) unpeek(); refresh(); return true; }       // stays where it was
        if (open) { open(false); return true; }
        if (tip != null) { tipGone = true; stay |= tipKind == NEXT; dropTip(); return true; }
        return false;
    }

    /** Taps add up and land when they stop; a held key goes faster and lands when it is let go. */
    private void move(KeyEvent e, long ms) {
        if (e.getAction() == KeyEvent.ACTION_DOWN) { along = e.getRepeatCount() > 0; skipBy(ms); return; }
        if (aim < 0) return;
        removeCallbacks(landing);
        if (along) land(); else postDelayed(landing, 550);
        along = false;
    }
    private boolean along;

    private void skipBy(long ms) {
        if (play.live()) {
            if (engine.room() < 5000 && ms < 0) { app.say("This channel can\u2019t be wound back", R.drawable.ic_off, 2500); return; }
            aim = Math.max(0, Math.min(engine.room() - 2000, (aim >= 0 ? aim : engine.behind()) - ms));
            if (aim < 5000 && ms > 0) aim = 0;
        } else {
            long len = engine.length();
            aim = Math.max(0, (aim >= 0 ? aim : engine.position()) + ms);
            if (len > 0) aim = Math.min(aim, len - 1000);
        }
        peek();
        removeCallbacks(landing);
        postDelayed(landing, 1500);                               // should the end of the press never come
        refresh();
    }

    /** A press of a button: several are one jump. */
    private void nudge(long ms) { skipBy(ms); removeCallbacks(landing); postDelayed(landing, 550); }

    private static long pace(int repeat) { return repeat > 30 ? 60000 : repeat > 10 ? 30000 : 10000; }

    private final Runnable landing = this::land;
    private void land() {
        removeCallbacks(landing);
        if (aim < 0) return;
        long to = aim;
        aim = -1;
        if (!play.live()) seek(to);
        else if (to == 0) engine.goLive();
        else if (engine.buffer() != null) engine.seek(engine.buffer().newest() - to);
        else engine.seek(engine.length() - to);
    }

    // ---------------------------------------------------------------- channels

    private int place() { for (int i = 0; i < play.around.size(); i++) if (play.around.get(i).contains(play.item)) return i; return 0; }

    void change(Item t) {
        change(t, play.around, play.group);
    }

    void change(Item t, List<Item> around, String group) {
        Play p = Play.of(tv, t);
        p.around = around;
        p.group = group;
        start(p, 0);
    }

    private void zap(int by) {
        if (!play.live() || play.around.size() < 2) return;
        int n = play.around.size(), at = place();
        for (int i = 1; i < n; i++) { Item t = play.around.get(((at + by * i) % n + n) % n); if (tv.ok(t)) { change(t); return; } }
    }

    private void lastChannel() {
        for (TvDb.Watched w : tv.db.recent(tv.who(), 30)) {
            Item t = w.kind == Item.LIVE ? tv.catalog.head(tv.catalog.get(w.key)) : null;
            if (t != null && tv.ok(t) && !t.contains(play.item)) { change(t); return; }
        }
    }

    private void digit(int n) {
        digits = digits < 0 ? n : (digits * 10 + n) % 100000;
        number.setText(String.valueOf(digits));
        number.setVisibility(VISIBLE);
        removeCallbacks(jump);
        postDelayed(jump, 1500);
    }

    private final Runnable jump = this::jump;
    private void jump() {
        int n = digits;
        digits = -1;
        number.setVisibility(GONE);
        for (Item t : tv.catalog.channels) if (t.num == n && tv.ok(t)) { change(t); return; }
        if (n >= 0) app.say("No channel " + n, R.drawable.ic_off, 2500);
    }

    private void fromStart() {
        if (show == null) return;
        app.watch(Play.past(tv, play.item, show), 0);
    }

    // ---------------------------------------------------------------- episodes, intro, next

    private void step(int by) {
        go(play.at + by, false);
    }

    /** Another episode of the same show, from where it was left. */
    void go(int n, boolean start) {
        app.closePanel();                                         // its list is about the episode before
        saveProgress(true);
        play.go(n);
        lacks.clear();
        play.ask = true;
        TvDb.Watched w = Play.seen(tv, play.item).get(play.episode().season + "x" + play.episode().num);      // in whichever version
        start(play, start || w == null || w.done ? 0 : w.pos * 1000L);
    }

    private static final int NEXT = 3;
    private static final String[] TIPS = {"Skip intro", "Skip recap", "Skip credits", "Next episode"};
    private LinearLayout tip;
    private Fill fill;
    private int tipKind = -1;
    private long tipFor, tipTick;                  // how long it was on, in ms; standing still while paused
    private boolean tipGone, stepping;
    private List<Parts.Part> parts;
    private List<Parts.Chapter> partsFrom;
    private long partsLen;
    private org.json.JSONObject film;
    private String facts = "";

    private List<Parts.Part> parts(long len) {
        if (parts != null && partsLen == len && partsFrom == engine.chapters) return parts;
        partsLen = len;
        partsFrom = engine.chapters;
        Play.Episode e = play.episode();
        boolean show = e != null;
        return parts = Parts.choose(Parts.chapters(partsFrom, len), Parts.sent(show ? e.sent : film, len),
                show ? Parts.marked(saved(Parts.INTRO), saved(Parts.RECAP), saved(Parts.CREDITS), len) : new ArrayList<>());
    }

    private String saved(int kind) { return tv.set(Parts.SAVED[kind] + play.parent, ""); }

    /** One suggestion at a time, top right. */
    private void offers() {
        long now = android.os.SystemClock.uptimeMillis(), passed = Math.min(1000, now - tipTick), at = engine.position(), len = engine.length();
        tipTick = now;
        if (play.live() || play.past != null || play.file != null || trouble != null || aim >= 0 || len <= 0 || stepping) { dropTip(); return; }
        Parts.Part p = Parts.at(parts(len), at);
        boolean ending = p != null && p.kind == Parts.CREDITS && len - p.to < 5000;
        int want = play.next() != null && (ending || len - at <= Parts.tail(len)) ? NEXT : p == null || ending ? -1 : p.kind;
        if (want != tipKind) { dropTip(); tipKind = want; tipFor = 0; tipGone = false; }
        if (want < 0 || tipGone || want == NEXT && stay || want != NEXT && !open && shelf == null && tipFor >= 10000) { dropTip(); return; }
        if (tip == null) {
            tip = ui.button(TIPS[want], R.drawable.ic_following, 76, 0, this::takeTip);
            fill = filled(tip, Ui.alpha(Ui.INK, 0x99));
            addView(tip, new LayoutParams(-2, ui.px(76), Gravity.END | Gravity.BOTTOM));
            placeTip();
            if (!open && shelf == null && card == null && app.quiet()) tip.requestFocus();
        }
        if (engine.player != null && engine.player.isPlaying() && !open && shelf == null && app.quiet()) tipFor += passed;
        if (want != NEXT || !tv.on("autonext", true)) return;
        // Known credits: eight seconds. Otherwise the last eight seconds, so nothing is cut off.
        boolean moving = engine.player != null && engine.player.isPlaying() && !open && shelf == null;
        fill.to(Math.max(0, Math.min(1, (ending ? tipFor : 8000 - (len - at)) / 8000f + (moving ? 0.0625f : 0))), 500);
        if (ending && tipFor >= 8000) { stepping = true; post(() -> { if (stepping) step(1); }); }
    }

    private void takeTip() {
        if (tipKind == NEXT) { step(1); return; }
        Parts.Part p = Parts.at(parts(engine.length()), engine.position());
        if (p != null) seek(p.to);
        dropTip();
        refresh();
    }

    private void placeTip() {
        if (tip == null) return;
        LayoutParams p = (LayoutParams) tip.getLayoutParams();
        p.setMargins(0, 0, ui.px(EDGE), ui.px(shelf != null ? 560 : open && !calm ? BAR + 24 : peek ? BAR - SINK + 24 : 96));
        tip.setLayoutParams(p);
    }

    private void dropTip() {
        if (tip == null) return;
        boolean had = tip.hasFocus();
        LinearLayout t = tip;
        tip = null;
        if (had) { if (open) focusControls(); else requestFocus(); }
        removeView(t);
    }

    /** Words on the picture that turn white with dark words while highlighted. */
    private Fill filled(LinearLayout b, int rest) {
        Fill f = new Fill(rest);
        b.setBackground(f);
        b.setOnFocusChangeListener((v, on) -> {
            f.on = on;
            f.invalidateSelf();
            ((TextView) b.getChildAt(1)).setTextColor(on ? Ui.INK : Ui.TEXT);
            ((ImageView) b.getChildAt(0)).setImageTintList(ColorStateList.valueOf(on ? Ui.INK : Ui.TEXT));
        });
        return f;
    }

    /** The button's own ground, filling up from the left as time runs. */
    private static final class Fill extends android.graphics.drawable.Drawable {
        private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
        private final int rest;
        boolean on, runs;
        private float from, to;
        private long began, takes = 1;
        Fill(int rest) { this.rest = rest; }
        void to(float part, long ms) { runs = true; from = part(); to = part; began = android.os.SystemClock.uptimeMillis(); takes = ms; invalidateSelf(); }
        private float part() { return from + (to - from) * Math.min(1, (android.os.SystemClock.uptimeMillis() - began) / (float) takes); }
        @Override public void draw(Canvas c) {
            float part = part();
            if (part != to) invalidateSelf();
            android.graphics.Rect b = getBounds();
            float r = b.height() / 2f;
            paint.setColor(!on ? rest : runs ? Ui.alpha(Ui.TEXT, 0xA6) : Ui.TEXT);
            c.drawRoundRect(b.left, b.top, b.right, b.bottom, r, r, paint);
            if (part <= 0) return;
            c.save();
            c.clipRect(b.left, b.top, b.left + b.width() * part, b.bottom);
            paint.setColor(on ? Ui.TEXT : Ui.alpha(Ui.TEXT, 0x40));
            c.drawRoundRect(b.left, b.top, b.right, b.bottom, r, r, paint);
            c.restore();
        }
        @Override public void setAlpha(int a) { }
        @Override public void setColorFilter(android.graphics.ColorFilter f) { }
        @Override public int getOpacity() { return android.graphics.PixelFormat.TRANSLUCENT; }
    }

    // ---------------------------------------------------------------- panels

    private void panel(String title, String sub, List<SidePanel.Item> l) { open(false); app.openPanel(title, sub, l, false); }

    private void subtitles() {
        List<SidePanel.Item> l = new ArrayList<>();
        List<Engine.Track> tracks = engine.tracks(C.TRACK_TYPE_TEXT);
        boolean any = false;
        for (Engine.Track t : tracks) any |= t.on;
        l.add(SidePanel.Item.check("Off", null, !any, () -> engine.choose(C.TRACK_TYPE_TEXT, null)));
        for (Engine.Track t : tracks) l.add(SidePanel.Item.check(t.label, t.detail, t.on, () -> engine.choose(C.TRACK_TYPE_TEXT, t)));
        if (!play.live() && play.item != null) l.add(new SidePanel.Item("Find online", R.drawable.ic_search, null, () -> findSubtitles(tv.set("findlang", "en"))));
        l.add(SidePanel.Item.shift("Timing", delay(engine.textDelay()), s -> { engine.textDelay(engine.textDelay() + s * 250); return delay(engine.textDelay()); }));
        look(l);
        panel("Subtitles", null, l);
    }

    private void look(List<SidePanel.Item> l) {
        l.add(cycle("Size", "subsize", "Medium", Engine.SIZES));
        l.add(cycle("Colour", "subcolor", "White", Engine.COLORS));
        l.add(cycle("Background", "subback", "Box", Engine.BACKS));
        l.add(cycle("Position", "subplace", "Low", new String[]{"Low", "High"}));
    }

    private SidePanel.Item cycle(String label, String key, String standard, String[] all) {
        return SidePanel.Item.shift(label, tv.set(key, standard), s -> {
            int i = java.util.Arrays.asList(all).indexOf(tv.set(key, standard));
            tv.keep(key, all[(i + s + all.length) % all.length]);
            engine.styleSubtitles();
            return tv.set(key, standard);
        });
    }

    static String delay(int ms) { return ms == 0 ? "On time" : String.format(java.util.Locale.US, "%.2f s ", Math.abs(ms) / 1000f) + (ms > 0 ? "later" : "earlier"); }

    private static final String[][] LANGS = {{"en", "English"}, {"fr", "French"}, {"ar", "Arabic"}, {"es", "Spanish"}, {"de", "German"}, {"it", "Italian"}, {"pt-pt", "Portuguese"}, {"tr", "Turkish"}};

    private void findSubtitles(String lang) {
        if (!app.online.ready()) {
            List<SidePanel.Item> l = new ArrayList<>();
            l.add(SidePanel.Item.head("This needs your own free key of OpenSubtitles or SubDL"));
            l.add(new SidePanel.Item("Type it with my phone", R.drawable.ic_phone, null, () -> app.showPhone("keys")).front());
            panel("Find subtitles", null, l);
            return;
        }
        tv.keep("findlang", lang);
        final Play mine = play;
        app.say("Looking for subtitles\u2026", R.drawable.ic_search, 8000);
        tv.ask(() -> app.online.find(mine, lang), (found, why) -> {
            if (play != mine || closedNow()) return;
            app.hush();
            List<SidePanel.Item> l = new ArrayList<>();
            String[] names = new String[LANGS.length];
            int at = 0;
            for (int i = 0; i < LANGS.length; i++) { names[i] = LANGS[i][1]; if (LANGS[i][0].equals(lang)) at = i; }
            l.add(SidePanel.Item.chips("Language", names, at, n -> { app.closePanel(); findSubtitles(LANGS[n][0]); }));
            l.add(SidePanel.Item.head(why != null ? "The subtitles could not be looked up" : found.isEmpty() ? "Nothing found in this language" : "Best match first"));
            if (why != null) l.add(new SidePanel.Item("Try again", R.drawable.ic_reload, null, () -> findSubtitles(lang)).front());
            if (found != null) for (int i = 0; i < found.size(); i++) {
                Online.Subs s = found.get(i);
                l.add(new SidePanel.Item(i == 0 ? "Best match" : s.deaf ? "For hard of hearing" : s.release.isEmpty() ? "Version " + (i + 1) : s.release, R.drawable.ic_subs, s.downloads > 0 ? String.format(java.util.Locale.US, "%,d", s.downloads) : s.from, () -> fetch(s, mine)));
                if (i == 0) l.get(l.size() - 1).front();
            }
            panel("Find subtitles", play.episode() == null ? play.title : play.sub, l);
        });
    }

    private void fetch(Online.Subs s, Play mine) {
        app.say("Getting subtitles\u2026", R.drawable.ic_subs, 8000);
        tv.ask(() -> app.online.fetch(s, new java.io.File(app.getCacheDir(), "subs")), (file, why) -> {
            if (play != mine || closedNow()) return;
            app.hush();
            if (file == null) { app.say(why instanceof Http.Refused && ((Http.Refused) why).code == 406 ? "No downloads left today at OpenSubtitles" : "Could not get these subtitles", R.drawable.ic_off, 4000); return; }
            engine.addSubtitles(file);
            app.say("Subtitles on", R.drawable.ic_subs, 2000);
        });
    }

    private boolean closedNow() { return !isAttachedToWindow(); }

    private void audio() {
        List<SidePanel.Item> l = new ArrayList<>();
        Playing g = engine.told();
        boolean made = g != null && g.converted && !play.live() && g.sounds.size() > 1;       // then only one of them comes
        for (int i = 0; made && i < g.sounds.size(); i++) { final int n = i; l.add(SidePanel.Item.check(g.sounds.get(i)[0], g.sounds.get(i)[1], i == g.sound, () -> { if (n != g.sound) engine.sound(n); })); }
        List<Engine.Track> t = made ? new ArrayList<>() : engine.tracks(C.TRACK_TYPE_AUDIO);
        for (Engine.Track x : t) l.add(SidePanel.Item.check(x.label, x.detail, x.on, () -> engine.choose(C.TRACK_TYPE_AUDIO, x)));
        l.add(soundDelay());
        panel("Audio", null, l);
    }

    private SidePanel.Item soundDelay() {
        return SidePanel.Item.shift("Sound delay", delay(engine.soundDelay()), s -> { engine.soundDelay(Math.max(-2000, Math.min(2000, engine.soundDelay() + s * 50))); return delay(engine.soundDelay()); });
    }

    private static String pace(float f) { return f == 1 ? "Normal" : (f == (int) f ? "" + (int) f : "" + f) + "x"; }

    private void speed() {
        List<SidePanel.Item> l = new ArrayList<>();
        for (float f : new float[]{0.5f, 0.75f, 1, 1.25f, 1.5f, 1.75f, 2}) l.add(SidePanel.Item.check(pace(f), null, engine.speed() == f, () -> engine.speed(f)));
        panel("Speed", null, l);
    }

    /** The same film or episode in another picture quality or language, from the same place on. For a show it holds for all episodes. */
    private void versions() {
        final Play.Episode e = play.episode();
        boolean many = tv.several();
        List<Item> all = Play.versions(tv, play.item), l = new ArrayList<>();
        if (e != null) {
            Item own = play.versions.get(0).item;
            if (all.contains(own)) play.versions.get(0).label = tv.catalog.labels(all).get(all.indexOf(own));
        }
        for (Item v : all) {
            boolean here = false;
            for (Play.Version x : play.versions) here |= x.item == v && x.convert == 0;
            if (e == null ? here : tv.service(v.service) != null && (v.season <= 0 || v.season == e.season)) l.add(v);          // not one with only another season
        }
        List<SidePanel.Item> rows = Versions.rows(tv, l, play.now().item, v -> lacks.contains(v) ? "Not there" : many ? tv.service(v.service).name : null, this::swap);
        if (l.size() == 1) for (int i = 0; i < play.versions.size(); i++) if (play.versions.get(i).item == l.get(0) && play.versions.get(i).convert == 0) { final int n = i; Play.Version v = play.versions.get(i); rows.clear(); rows.add(SidePanel.Item.check(v.label(), null, i == play.real(), () -> version(n, v.label()))); }
        panel("Versions", e == null ? play.title : play.item.name + ", " + e.place().toLowerCase(java.util.Locale.ROOT), rows);
    }

    /** How large the picture is, for what lies on a server that can make it smaller. */
    private void size() {
        final Fit f = play.fit;
        Playing g = engine.told();
        int high = g == null ? 0 : g.high;
        long bits = g == null ? 0 : g.bits, line = engine.line(), slow = engine.slow();
        List<SidePanel.Item> l = new ArrayList<>();
        l.add(SidePanel.Item.check("Automatic", !f.auto ? null : f.now == 0 ? "As it is now" : Fit.name(f.now) + " now", f.auto, () -> size(line > bits * 1.3 && bits > 0 && !f.broken ? 0 : f.now, true)));
        l.add(SidePanel.Item.check("As it is", bits > 0 ? Fit.speed(bits) : null, !f.auto && f.now == 0, () -> size(0, false)).warn(slow > 0 && bits > slow));
        for (int h : Fit.HIGH) if (h == f.now || (g == null || g.makes) && Fit.helps(h, high, bits)) l.add(SidePanel.Item.check(Fit.name(h), Fit.speed(Fit.bits(h)), !f.auto && f.now == h, () -> size(h, false)).warn(slow > 0 && Fit.bits(h) > slow));
        panel("Picture", null, l);
        String why = engine.why(), have = slow > 0 ? "You have " + Fit.speed(slow) + " now" : "";
        if (why == null && have.isEmpty() || app.panel == null) return;
        android.text.SpannableString s = new android.text.SpannableString(have + (have.isEmpty() || why == null ? "" : "\n") + (why == null ? "" : why));
        s.setSpan(new android.text.style.ForegroundColorSpan(Ui.TEXT), 0, have.length(), 0);
        app.panel.note(s);
    }

    private void size(int high, boolean auto) {
        int was = play.now().convert;
        play.fit.pick(high, auto);
        if (high == was && trouble == null) return;
        dropCard();
        requestFocus();
        saveProgress(false);
        engine.size(high);
        app.say(Fit.name(high), R.drawable.ic_monitor, 2500);
        refresh();
    }

    /** Versions that turned out not to have this episode. */
    private final java.util.Set<Item> lacks = new java.util.HashSet<>();

    private void version(int n, String name) {
        if (n == play.version && trouble == null) { used(); return; }
        dropCard();
        requestFocus();
        saveProgress(false);
        play.fit.pick(0, play.fit.auto);
        play.fit.broken = false;
        play.sound = -1;
        engine.version(n);
        used();
        app.say(name, R.drawable.ic_version, 2500);
        refresh();
    }

    /** Remembered at once, also when the viewer leaves before the new one shows a picture. */
    private void used() {
        if (!play.swaps()) return;
        play.want(tv);
        tv.db.version(tv.who(), play.key, play.ver());
    }

    private void swap(Item v, String name) {
        final Play mine = play;
        final int at = play.at;
        for (int i = 0; i < play.versions.size(); i++) if (play.versions.get(i).item == v && play.versions.get(i).convert == 0) { version(i, name); return; }
        app.say("Opening " + name, R.drawable.ic_version, 8000);
        tv.ask(() -> Play.episodes(tv, v), (l, why) -> {
            if (play != mine || play.at != at || closedNow()) return;
            app.hush();
            if (l == null) { app.say("Your service did not answer. Try again.", R.drawable.ic_off, 4000); return; }
            int n = play.add(Play.other(tv, v, name, l));
            if (n < 0) { lacks.add(v); app.say("This episode is not in " + name, R.drawable.ic_off, 4000); return; }
            version(n, name);
        });
    }

    @Override public void back(Play.Version from) {
        if (play.kind == Item.MOVIE || !play.settled) used();     // else only this episode is missing there
        app.say(from.label() + " does not open. Back to the one before.", R.drawable.ic_off, 5000);
    }

    private void quality() {
        List<SidePanel.Item> l = new ArrayList<>();
        List<Engine.Track> t = engine.tracks(C.TRACK_TYPE_VIDEO);
        l.add(SidePanel.Item.check("Automatic", null, true, () -> engine.choose(C.TRACK_TYPE_VIDEO, null)));
        if (t.size() > 1) for (Engine.Track x : t) l.add(SidePanel.Item.check(x.label, x.detail, false, () -> engine.choose(C.TRACK_TYPE_VIDEO, x)));
        panel("Quality", null, l);
    }

    void more() {
        List<SidePanel.Item> l = new ArrayList<>();
        boolean live = play.live();
        if (live) {
            if (play.item.archive > 0 && show != null) l.add(new SidePanel.Item("Start over", R.drawable.ic_restart, null, this::fromStart));
            l.add(new SidePanel.Item("Guide", R.drawable.ic_calendar, null, app::showChannels));
        } else {
            if (Shelf.kind(play) == Shelf.EPISODES && Shelf.alike(play)) l.add(new SidePanel.Item(Shelf.title(Shelf.LIKE), R.drawable.ic_layers, null, () -> shelf(Shelf.LIKE)));
            l.add(new SidePanel.Item("Speed", R.drawable.ic_speed, pace(engine.speed()), this::speed));
            if (play.sizes()) l.add(new SidePanel.Item("Picture", R.drawable.ic_monitor, null, this::size));
        }
        SidePanel.Item shape = new SidePanel.Item("Picture shape", R.drawable.ic_shape, engine.shape, null);
        shape.shift = s -> {
            int n = Engine.SHAPES.length;
            engine.shape(Engine.SHAPES[(java.util.Arrays.asList(Engine.SHAPES).indexOf(engine.shape) + s + n) % n]);
            tv.keep("shape", engine.shape);
            return engine.shape;
        };
        l.add(shape);
        if (live) l.add(new SidePanel.Item("Multi view", R.drawable.ic_grid, null, () -> app.showMulti(play.item)));
        long left = sleepAt - System.currentTimeMillis();
        l.add(new SidePanel.Item("Sleep timer", R.drawable.ic_moon, left > 0 ? Tv.minutes((int) (left / 1000) + 59) : "Off", this::sleep));
        if (play.versions.size() > 1 && !play.swaps() && !play.sizes()) l.add(new SidePanel.Item("Versions", R.drawable.ic_version, play.now().label(), this::versions));
        if (engine.tracks(C.TRACK_TYPE_VIDEO).size() > 1) l.add(new SidePanel.Item("Quality", R.drawable.ic_film, null, this::quality));
        if (play.episode() != null) { mark(l, "Intro", Parts.INTRO); mark(l, "Recap", Parts.RECAP); mark(l, "Credits", Parts.CREDITS); }
        if (play.file == null) l.add(new SidePanel.Item("Close other connections", R.drawable.ic_unplug, null, this::onlyThis));
        l.add(new SidePanel.Item("Network and picture", R.drawable.ic_info, detailsOn ? "On" : "Off", () -> { detailsOn = !detailsOn; tv.keep("details", detailsOn); showDetails(); }));
        l.add(new SidePanel.Item("Decoder", R.drawable.ic_gear, tv.set("decoder", "auto").equals("software") ? "Software" : "Auto", () -> {
            tv.keep("decoder", tv.set("decoder", "auto").equals("software") ? "auto" : "software");
            long at = play.live() ? 0 : engine.position();
            Play p = play;
            engine.suspend();
            engine.play(p, at);
        }));
        if (play.file == null) l.add(new SidePanel.Item("Other player", R.drawable.ic_open, null, this::elsewhere));
        SidePanel.Item with = Together.row(app, tv.rooms.title(play, 0), this::together);
        if (with != null) l.add(Math.min(l.size(), 1), with);
        if (together != null && together.on()) l.removeIf(i -> "Speed".equals(i.label));
        panel("Settings", null, l);
    }

    private void onlyThis() {
        Runnable go = () -> { if (card != null) { dropCard(); requestFocus(); engine.retry(); } engine.only(s -> app.say(s, R.drawable.ic_unplug, 6000)); };
        int n = 0;
        for (TvDb.Todo t : Recorder.running()) if (!t.key.equals(play.key)) n++;
        if (n == 0) { go.run(); return; }
        List<SidePanel.Item> l = new ArrayList<>();
        l.add(new SidePanel.Item("Keep recording", R.drawable.ic_record, null, () -> { }));
        l.add(new SidePanel.Item(n == 1 ? "Stop the recording" : "Stop " + n + " recordings", R.drawable.ic_stop, null, go));
        panel("A recording uses a connection", null, l);
    }

    /** The viewer marks a part once, for every episode: press at its start, press at its end. A third press forgets it. */
    private void mark(List<SidePanel.Item> l, String name, int kind) {
        final String in = saved(kind), key = Parts.SAVED[kind] + play.parent;
        final long ms = engine.position(), left = engine.length() - ms;
        final int at = (int) (ms / 1000);
        boolean credits = kind == Parts.CREDITS, half = !credits && in.matches("\\d+") && at > Integer.parseInt(in), full = credits ? !in.isEmpty() : in.contains("-");
        l.add(new SidePanel.Item(name, R.drawable.ic_tag, full ? "Forget" : half ? "Mark end" : "Mark start", () -> {
            if (credits && !full && left <= 0) return;
            tv.keep(key, full ? "" : credits ? "" + left / 1000 : half ? in + "-" + at : "" + at);
            parts = null;
            app.say(name + (full ? " forgotten" : credits || half ? " marked" : " starts " + SeekBarView.clock(at)), R.drawable.ic_ok, 2500);
        }));
    }

    private void sleep() {
        List<SidePanel.Item> l = new ArrayList<>();
        l.add(SidePanel.Item.check("Off", null, sleepAt == 0, () -> sleepAt = 0));
        for (int m : new int[]{15, 30, 45, 60, 90, 120}) l.add(SidePanel.Item.check(Tv.minutes(m * 60), null, false, () -> { sleepAt = System.currentTimeMillis() + m * 60000L; app.say("Stops in " + Tv.minutes(m * 60), R.drawable.ic_ok, 3000); }));
        if (play.live() && show != null) l.add(SidePanel.Item.check("When this ends", Tv.clock(show.stop), false, () -> sleepAt = show.stop + engine.behind()));
        panel("Sleep timer", null, l);
    }

    private final Runnable taped = this::taped;
    private void taped() { refresh(); Taping.need(app, play == null || !play.live() || play.item == null ? null : tv.tapes.need(play.item.service)); }
    @Override protected void onAttachedToWindow() { super.onAttachedToWindow(); tv.tapes.watch(taped); headset = new Headset(app, this::pressed); headset.on(getWindowVisibility() == VISIBLE); }
    @Override protected void onDetachedFromWindow() { super.onDetachedFromWindow(); tv.tapes.unwatch(taped); headset.close(); headset = null; }
    @Override protected void onWindowVisibilityChanged(int v) { super.onWindowVisibilityChanged(v); if (headset != null) headset.on(v == VISIBLE); }

    Headset headset;
    /** A film has no next one: then it goes on a little, or back. */
    private boolean pressed(KeyEvent e) {
        int k = e.getKeyCode();
        boolean next = k == KeyEvent.KEYCODE_MEDIA_NEXT;
        if ((next || k == KeyEvent.KEYCODE_MEDIA_PREVIOUS) && play != null && !play.live() && (next ? play.next() == null : play.at <= 0))
            e = new KeyEvent(e.getDownTime(), e.getEventTime(), e.getAction(), next ? KeyEvent.KEYCODE_MEDIA_FAST_FORWARD : KeyEvent.KEYCODE_MEDIA_REWIND, e.getRepeatCount());
        return key(e);
    }

    /** By this TV, or by Home for the whole house. */
    private boolean recording() { return Recorder.recording(play.key) != null || play.live() && play.item != null && tv.tapes.running(play.item) != null; }
    private boolean stopRecording() {
        TvDb.Todo t = Recorder.recording(play.key);
        if (t != null) { Recorder.cancel(app, tv, t); return true; }
        Tapes.Tape o = play.item == null ? null : tv.tapes.running(play.item);
        if (o == null) return false;
        if (o.mine) Taping.undo(app, o); else app.say("Somebody else asked for this recording", R.drawable.ic_record, 3500);
        return true;
    }
    private void record() {
        long now = System.currentTimeMillis();
        List<TvDb.Show> l = tv.shows(play.item, now, now + 1);           // the one on now, also when watching behind it
        TvDb.Show s = l.isEmpty() ? null : l.get(0);
        if (s == null) { s = new TvDb.Show(); s.title = play.item.name; s.start = System.currentTimeMillis(); s.stop = s.start + 2 * 3600000L; app.record(play.item, s, "time"); }
        else app.record(play.item, s);
        post(this::refresh);
    }

    private void elsewhere() {
        String url = Keys.given(play.url(engine.position() / 1000, false), play.now() == null ? null : play.now().service);
        Intent i = new Intent(Intent.ACTION_VIEW).setDataAndType(Uri.parse(url), "video/*").putExtra("title", play.title).putExtra("position", (int) engine.position());
        try { engine.pause(true); app.startActivity(Intent.createChooser(i, "Open with")); }
        catch (ActivityNotFoundException e) { app.say("No other player is installed", R.drawable.ic_off, 3500); }
    }

    private void showDetails() {
        if (!detailsOn) { if (details != null) removeView(details); details = null; return; }
        if (details == null) {
            details = new Readout(app);
            LayoutParams p = new LayoutParams(ui.px(Readout.W), ui.px(Readout.H));
            p.setMargins(ui.px(96), ui.px(54), 0, 0);
            addView(details, p);
        }
        details.show(engine.network(), engine.details(), engine.speeds(), engine.needs(), engine.why());
    }

    // ---------------------------------------------------------------- remembering

    private TvDb.Watched watched(long at, long len, boolean done) {
        TvDb.Watched w = new TvDb.Watched();
        w.key = play.key; w.parent = play.parent; w.title = play.live() ? play.item.name : play.episode() != null ? play.item.name : play.title;
        Play.Episode e = play.episode();
        w.sub = play.live() ? "Live channel" : e != null ? e.place() + (e.title.isEmpty() ? "" : ", " + e.title) : play.past != null || play.file != null ? play.sub : "";
        w.icon = play.icon; w.kind = play.kind; w.pos = (int) (at / 1000); w.len = (int) (len / 1000); w.time = System.currentTimeMillis(); w.done = done;
        w.ver = play.ver();
        return w;
    }

    private void saveProgress(boolean leaving) {
        if (play == null || play.live() || play.item == null && play.file == null || !tv.on("keep:tv", true) || tv.seeing() != null) return;
        long at = engine.position(), len = engine.length();
        if (engine.play != play || at < 5000 && !leaving || len <= 0 || at <= 0) return;
        boolean done = len - at < Math.max(20000, len / 20);
        TvDb.Watched w = watched(at, len, done);
        if (tv.home.moved(w)) tv.db.watch(tv.who(), w);
        tv.home.next(leaving ? null : () -> saveProgress(false));
        if (leaving) app.online.scrobble("stop", play, at * 100f / len);
    }

    private void scrobble(String what) { long n = engine.length(); if (n > 0) app.online.scrobble(what, play, Math.min(100, engine.position() * 100f / n)); }

    // ---------------------------------------------------------------- the line

    private final class Timeline extends View {
        /** Room at both ends for the knob. */
        static final int PAD = 16;
        private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
        private float at, from, to = 1;

        Timeline() {
            super(PlayerScreen.this.app);
            Ui.press(this);
            setContentDescription("Timeline");
            setOnFocusChangeListener((v, on) -> invalidate());
            setOnClickListener(v -> press());
        }

        void set(float at, float from, float to) { this.at = c(at); this.from = c(from); this.to = c(to); invalidate(); }
        private float c(float v) { return Math.max(0, Math.min(1, v)); }

        @Override protected void onDraw(Canvas c) { SeekBarView.line(c, paint, ui, ui.px(PAD), getWidth() - ui.px(PAD), getHeight() / 2f, at, from, to, play != null && !play.live() ? cuts : null, ui.px(isFocused() || peek ? 13 : 7)); }
    }

    /** Two bars that close into a triangle, and open again. Drawn anew only for the 150 ms this takes. */
    private final class Sign extends View {
        private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
        private final Path path = new Path();
        private android.animation.ValueAnimator turn;
        private boolean play;
        private float at;

        Sign() {
            super(PlayerScreen.this.app);
            paint.setStyle(Paint.Style.FILL_AND_STROKE);
            paint.setStrokeJoin(Paint.Join.ROUND);
        }

        void play(boolean on) {
            if (on == play) return;
            play = on;
            if (turn != null) turn.cancel();
            turn = android.animation.ValueAnimator.ofFloat(at, on ? 1 : 0);
            turn.setDuration(150);
            turn.addUpdateListener(a -> { at = (float) a.getAnimatedValue(); invalidate(); });
            turn.start();
        }

        private float to(float bars, float play) { return bars + (play - bars) * at; }

        @Override protected void onDraw(Canvas c) {
            float u = ui.px(100) / 100f;
            c.translate(getWidth() / 2f, getHeight() / 2f);
            // Left half and right half; as a triangle they meet in the middle of it.
            path.rewind();
            half(u, to(-21, -23), to(-9, 5), to(-31, -31), to(-31, -16));
            half(u, to(9, 5), to(21, 33), to(-31, -16), to(-31, 0));
            paint.setStrokeWidth(12 * u);
            paint.setColor(Ui.alpha(Ui.INK, 0x40));                // an edge, for snow
            c.drawPath(path, paint);
            paint.setStrokeWidth(5 * u);
            paint.setColor(Ui.TEXT);
            c.drawPath(path, paint);
        }

        private void half(float u, float l, float r, float a, float b) {
            path.moveTo(l * u, a * u);
            path.lineTo(r * u, b * u);
            path.lineTo(r * u, -b * u);
            path.lineTo(l * u, -a * u);
            path.close();
        }
    }
}
