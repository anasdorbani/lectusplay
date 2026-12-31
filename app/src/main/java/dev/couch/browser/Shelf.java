package dev.couch.browser;

import android.annotation.SuppressLint;
import android.content.res.ColorStateList;
import android.graphics.drawable.GradientDrawable;
import android.view.Gravity;
import android.view.KeyEvent;
import android.view.View;
import android.view.ViewGroup;
import android.view.animation.DecelerateInterpolator;
import android.widget.FrameLayout;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import androidx.annotation.NonNull;
import androidx.media3.common.util.UnstableApi;
import androidx.recyclerview.widget.LinearLayoutManager;
import androidx.recyclerview.widget.RecyclerView;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;

/** Rises from the bottom while something plays: the episodes of a show, films like this one, or the channels. */
@UnstableApi @SuppressLint("ViewConstructor")
final class Shelf extends FrameLayout {
    static final int NONE = 0, EPISODES = 1, LIKE = 2, CHANNELS = 3;
    private static final int LEFT = 96, HEAD = 560, ROW = 640;
    private static final String RECENT = "Watched lately", FAVOURITES = "Favourites", ALL = "All channels";

    private static final class Card {
        String name = "", note = "", picture;
        float part;
        boolean now;
        int episode;
        Item item;
        TvDb.Watched seen;
    }
    /** A line of the dropdown. */
    private static final class Choice {
        final String name, note, key;
        Choice(String name, String note, String key) { this.name = name; this.note = note; this.key = key; }
    }

    private final MainActivity app;
    private final Ui ui;
    private final Tv tv;
    private final PlayerScreen host;
    private final Play play;
    private final int what;
    private final FrameLayout body;
    private LinearLayout button;
    private TextView label;
    private final RecyclerView list;
    private final TextView name, story, empty;
    private final Cards adapter = new Cards();
    private List<Card> cards = new ArrayList<>();
    private List<Choice> choices = new ArrayList<>();
    private String chosen = "";
    private ScrollView menu;
    private LinearLayout rows;
    private int at;
    private boolean gone;

    static int kind(Play p) {
        if (p == null || p.file != null || p.item == null) return NONE;
        return p.live() ? CHANNELS : p.past != null ? NONE : p.item.kind == Item.SERIES && !p.episodes.isEmpty() ? EPISODES : p.kind == Item.MOVIE ? LIKE : NONE;
    }
    static String title(int kind) { return kind == EPISODES ? "Episodes" : kind == LIKE ? "More like this" : "Channels"; }

    /** Whether titles like it can be shown. */
    static boolean alike(Play p) { return p != null && p.file == null && p.past == null && p.item != null && p.item.kind != Item.LIVE; }

    Shelf(MainActivity app, PlayerScreen host, Play play, int what) {
        super(app);
        this.app = app;
        this.host = host;
        this.play = play;
        ui = app.ui;
        tv = app.tv;
        this.what = what;
        setClipChildren(false);
        View shade = new View(app);
        shade.setBackground(new GradientDrawable(GradientDrawable.Orientation.TOP_BOTTOM, new int[]{0x00000000, 0xD9000000, 0xF5000000, 0xF8000000, 0xFA000000}));
        LayoutParams sp = new LayoutParams(-1, ui.px(700), Gravity.BOTTOM);
        addView(shade, sp);
        body = new FrameLayout(app);
        body.setClipChildren(false);
        addView(body, new LayoutParams(-1, -1));

        list = Lists.make(app, new LinearLayoutManager(app, LinearLayoutManager.HORIZONTAL, false));
        list.setPadding(ui.px(LEFT - Poster.GAP), 0, ui.px(LEFT), 0);
        body.addView(list, ui.at(0, ROW, -1, 330));
        name = ui.text("", 32, 700, Ui.TEXT);
        Ui.oneLine(name);
        story = ui.text("", 26, 500, Ui.SOFT);
        story.setEllipsize(android.text.TextUtils.TruncateAt.END);
        body.addView(name, ui.at(LEFT, 950, 1500, -2));
        body.addView(story, ui.at(LEFT, 976, 1500, -2));
        empty = ui.text("", 28, 500, Ui.SOFT);
        body.addView(empty, ui.at(LEFT, ROW + 40, 1500, -2));

        fill();
        if (choices.size() > 1) {
            button = ui.button(label(chosen), 0, 64, 0, this::drop);
            label = (TextView) button.getChildAt(0);
            ImageView arrow = ui.icon(R.drawable.ic_down, Ui.TEXT);
            button.addView(arrow, ui.lp(28, 28, 12, 0));
            button.setOnFocusChangeListener((v, on) -> {
                button.setBackground(on ? ui.round(Ui.TEXT, 32) : null);
                label.setTextColor(on ? Ui.INK : Ui.TEXT);
                arrow.setImageTintList(ColorStateList.valueOf(on ? Ui.INK : Ui.TEXT));
            });
            button.setBackground(null);
            body.addView(button, ui.at(LEFT - 26, HEAD, -2, 64));      // its words stand over the first card
        } else body.addView(ui.title(choices.isEmpty() ? title(what) : choices.get(0).name, 38), ui.at(LEFT, HEAD + 10, -2, -2));

        setAlpha(0);
        body.setTranslationY(ui.px(220));
        animate().alpha(1).setDuration(160).start();
        body.animate().translationY(0).setDuration(240).setInterpolator(new DecelerateInterpolator(1.8f)).start();
    }

    /** Sinks again and takes itself away. */
    void leave() {
        if (gone) return;
        gone = true;
        removeCallbacks(tell);
        animate().alpha(0).setDuration(160).start();
        body.animate().translationY(ui.px(160)).setDuration(160).withEndAction(() -> { if (getParent() != null) ((ViewGroup) getParent()).removeView(this); }).start();
    }

    // ---------------------------------------------------------------- what is on it

    private String label(String key) { for (Choice c : choices) if (c.key.equals(key)) return c.name; return title(what); }

    private void fill() {
        if (what == EPISODES) {
            seasons();
            Play.Episode e = play.episode();
            season(e == null ? play.episodes.get(0).season : e.season);
        } else if (what == CHANNELS) {
            groups();
            channels(chosen);
        } else like();
    }

    private void seasons() {
        choices = new ArrayList<>();
        Map<String, TvDb.Watched> seen = Play.seen(tv, play.item);
        for (int i = 0; i < play.episodes.size(); ) {
            int s = play.episodes.get(i).season, all = 0, done = 0;
            for (; i < play.episodes.size() && play.episodes.get(i).season == s; i++) { all++; TvDb.Watched w = seen.get(s + "x" + play.episodes.get(i).num); if (w != null && w.done) done++; }
            choices.add(new Choice(s == 0 ? "Specials" : "Season " + s, done == all ? "Watched" : done > 0 ? done + " of " + all : all == 1 ? "1 episode" : all + " episodes", "" + s));
        }
    }

    private void season(int s) {
        chosen = "" + s;
        cards = new ArrayList<>();
        Map<String, TvDb.Watched> seen = Play.seen(tv, play.item);
        String poster = tv.db.more(play.item.id)[0];
        int next = -1;
        for (int i = 0; i < play.episodes.size(); i++) {
            Play.Episode e = play.episodes.get(i);
            if (e.season != s) continue;
            Card c = new Card();
            TvDb.Watched w = c.seen = seen.get(e.season + "x" + e.num);
            c.episode = i;
            c.name = e.num + ". " + (e.title.isEmpty() ? "Episode " + e.num : e.title);
            c.picture = e.pic == null || e.pic.isEmpty() ? poster : e.pic;
            c.now = i == play.at;
            boolean part = w != null && !w.done && w.pos > 30;
            c.part = c.now ? host.part() : w != null && w.done ? 1 : part && w.len > 0 ? w.pos / (float) w.len : 0;
            c.note = e.note(c.now ? "Playing" : w != null && w.done ? "Watched" : part ? Tv.minutes(w.left()) + " left" : "");
            if (c.now || next < 0 && (w == null || !w.done)) next = cards.size();
            cards.add(c);
        }
        at = Math.max(0, next);
        put();
    }

    private void like() {
        cards = new ArrayList<>();
        if (play.like == null) {
            empty.setText(play.item.kind == Item.SERIES ? "Looking for shows like this\u2026" : "Looking for films like this\u2026");
            put();
            host.like(play, () -> { if (!gone) { like(); if (host.isFocused()) focusFirst(); } });
            return;
        }
        for (Item t : play.like) {
            if (!tv.ok(t)) continue;
            Card c = new Card();
            c.item = t;
            c.name = t.name;
            c.picture = tv.db.more(t.id)[0];
            cards.add(c);
        }
        at = 0;
        empty.setText(cards.isEmpty() ? "Nothing like it in your service" : "");
        put();
    }

    private void groups() {
        choices = new ArrayList<>();
        chosen = "";
        String own = play.group == null || play.group.isEmpty() ? ALL : play.group;
        int any = 0;
        for (Item t : tv.catalog.channels) if (!t.adult) any |= t.genres;
        List<String> l = new ArrayList<>();
        l.add(RECENT);
        if (!tv.favourites().isEmpty()) l.add(FAVOURITES);
        l.add(ALL);
        for (String g : ChannelsScreen.ORDER) if ((any >> java.util.Arrays.asList(Titles.GENRES).indexOf(g) & 1) == 1) l.add(g);
        if (!l.contains(own) && play.around.size() > 1) l.add(0, own);      // such as one network, or one of the service's categories
        for (String g : l) choices.add(new Choice(g, "", g));
        chosen = l.contains(own) ? own : ALL;
    }

    private List<Item> of(String g) {
        if (g.equals(play.group) && play.around.size() > 1) return play.around;
        if (!g.equals(RECENT)) return ChannelsScreen.in(tv, g);
        List<Item> l = new ArrayList<>();
        l.add(play.item);
        for (TvDb.Watched w : tv.db.recent(tv.who(), 60)) {
            Item t = w.kind == Item.LIVE ? tv.catalog.head(tv.catalog.get(w.key)) : null;
            if (t != null && !l.contains(t) && l.size() < 20) l.add(t);
        }
        return l;
    }

    private void channels(String g) {
        chosen = g;
        cards = new ArrayList<>();
        at = 0;
        for (Item t : of(g)) {
            if (!tv.ok(t)) continue;
            Card c = new Card();
            c.item = t;
            c.name = (t.num > 0 ? t.num + " " : "") + t.name;
            c.now = t.contains(play.item);
            if (c.now) at = cards.size();
            cards.add(c);
        }
        empty.setText(cards.isEmpty() ? "No channels here" : "");
        put();
    }

    private void put() {
        boolean like = what == LIKE;
        name.setText("");
        story.setText("");
        story.setMaxLines(like ? 1 : 2);
        story.setTranslationY(like ? ui.px(16) : 0);
        list.setAdapter(null);
        list.setAdapter(adapter);
        list.scrollToPosition(at);
    }

    /** What is said below about the highlighted card, once the highlight rests. */
    private final Runnable tell = this::tell;
    private void tell() {
        if (gone || at >= cards.size()) return;
        Card c = cards.get(at);
        if (what == EPISODES) { String p = play.episodes.get(c.episode).plot; story.setText(p == null ? "" : p); return; }
        if (what == LIKE) {
            String f = Tv.facts(c.item), p = BrowseScreen.plotOf(tv.db.more(c.item.id)[3]);
            name.setText(c.name);
            story.setText(f + (f.isEmpty() || p.isEmpty() ? "" : ". ") + p);
            return;
        }
        long n = System.currentTimeMillis();
        List<TvDb.Show> l = tv.shows(c.item, n, n + 6 * 3600000L);
        TvDb.Show on = !l.isEmpty() && l.get(0).at(n) ? l.get(0) : null, then = l.size() > (on == null ? 0 : 1) ? l.get(on == null ? 0 : 1) : null;
        story.setText((on == null ? "" : "Until " + Tv.clock(on.stop) + ". ") + (then == null ? "" : (on == null ? Tv.clock(then.start) + " " : "Then ") + then.title));
    }

    private void press(Card c) {
        if (c.now) { host.shelf(false); return; }
        if (what == EPISODES) host.go(c.episode, false);
        else if (what == LIKE) { if (c.item.kind == Item.SERIES) app.pop(); app.playTitle(c.item); }
        else host.change(c.item, of(chosen), chosen.equals(RECENT) ? null : chosen);
    }

    private void options(Card c) {
        List<SidePanel.Item> l = new ArrayList<>();
        if (what == EPISODES) {
            Play.Episode e = play.episodes.get(c.episode);
            boolean done = c.seen != null && c.seen.done;
            l.add(new SidePanel.Item("Play from the start", R.drawable.ic_restart, null, () -> host.go(c.episode, true)));
            if (!c.now) l.add(new SidePanel.Item(done ? "Mark as not watched" : "Mark as watched", R.drawable.ic_check, null, () -> {
                if (done) { for (Item v = play.item; v != null; v = v.next) for (TvDb.Watched x : tv.db.parts(tv.who(), v.key()).values()) if (Play.place(x).equals(e.season + "x" + e.num)) tv.db.unwatch(tv.who(), x.key); }
                else {
                    TvDb.Watched w = new TvDb.Watched();
                    w.key = e.key(play.item); w.parent = play.item.key(); w.title = play.item.name; w.sub = e.place(); w.icon = tv.db.more(play.item.id)[0]; w.kind = Item.SERIES; w.len = w.pos = e.secs; w.time = System.currentTimeMillis(); w.done = true;
                    tv.db.watch(tv.who(), w);
                }
                int here = at;
                seasons();
                season(e.season);
                at = here;
                focusFirst();
            }));
        } else {
            boolean live = what == CHANNELS;
            String kept = live ? TvDb.FAV : TvDb.MINE;
            boolean in = tv.db.has(tv.who(), kept, c.item.key());
            if (!live) l.add(new SidePanel.Item("Details", R.drawable.ic_open, null, () -> { app.pop(); app.openTitle(c.item); }));
            l.add(new SidePanel.Item(live ? in ? "Remove from favourites" : "Add to favourites" : in ? "Remove from My list" : "Save to My list", in ? R.drawable.ic_heart_full : R.drawable.ic_heart, null, () -> app.save(c.item, kept)));
        }
        app.openPanel(c.name, null, l, false);
    }

    private final class Cards extends RecyclerView.Adapter<Lists.Cell> {
        private int w() { return what == LIKE ? 180 : 384; }
        @NonNull @Override public Lists.Cell onCreateViewHolder(@NonNull ViewGroup p, int type) {
            LinearLayout l = ui.column();
            l.addView(new Poster(app, w(), what == LIKE ? 268 : 216), new LinearLayout.LayoutParams(-2, -2));
            if (what != LIKE) {
                TextView a = ui.text("", 26, 600, Ui.TEXT), b = ui.text("", 24, 500, Ui.DIM);
                Ui.oneLine(a);
                Ui.oneLine(b);
                l.addView(a, ui.lp(384, -2, Poster.GAP, Poster.below(216)));
                l.addView(b, ui.lp(384, -2, Poster.GAP, 2));
            }
            l.setLayoutParams(new RecyclerView.LayoutParams(-2, -2));
            return new Lists.Cell(l);
        }
        @Override public void onBindViewHolder(@NonNull Lists.Cell h, int i) {
            LinearLayout l = (LinearLayout) h.itemView;
            final Card c = cards.get(i);
            Poster p = (Poster) l.getChildAt(0);
            if (what == CHANNELS) {
                if (c.picture == null) c.picture = tv.db.more(c.item.id)[0];
                long n = System.currentTimeMillis();
                List<TvDb.Show> on = tv.shows(c.item, n, n + 1);
                TvDb.Show s = on.isEmpty() ? null : on.get(0);
                c.note = s == null ? "" : s.title;
                p.mark(c.name, c.picture, s == null ? 0 : (n - s.start) / (float) Math.max(1, s.stop - s.start));
            } else if (what == EPISODES) p.still(c.name, c.picture, c.part); else p.set(c.name, c.picture, c.part);
            if (what != LIKE) {
                TextView a = (TextView) l.getChildAt(1);
                a.setText(c.name);
                if (c.now) ui.lead(a, R.drawable.ic_play, 24, 8, Ui.TEXT); else a.setCompoundDrawables(null, null, null, null);
                ((TextView) l.getChildAt(2)).setText(c.note);
            }
            p.focus = on -> { if (!on) return; at = h.getBindingAdapterPosition() < 0 ? at : h.getBindingAdapterPosition(); removeCallbacks(tell); postDelayed(tell, 120); };
            p.setOnClickListener(v -> press(c));
            p.setOnLongClickListener(v -> { options(c); return true; });
        }
        @Override public int getItemCount() { return cards.size(); }
    }

    // ---------------------------------------------------------------- the dropdown

    private void drop() {
        if (menu != null) { shut(); return; }
        rows = ui.column();
        int here = 0;
        for (int i = 0; i < choices.size(); i++) {
            Choice c = choices.get(i);
            LinearLayout r = ui.line();
            Ui.press(r);
            r.setPadding(ui.px(28), 0, ui.px(28), 0);
            r.setContentDescription(c.name);
            TextView a = ui.text(c.name, 28, 600, Ui.TEXT), b = ui.text(c.note, 24, 500, Ui.DIM);
            Ui.oneLine(a);
            r.addView(a, new LinearLayout.LayoutParams(0, -2, 1));
            r.addView(b);
            r.setOnFocusChangeListener((v, on) -> { r.setBackground(on ? ui.round(Ui.TEXT, 18) : null); a.setTextColor(on ? Ui.INK : Ui.TEXT); b.setTextColor(on ? Ui.alpha(Ui.INK, 0xCC) : Ui.DIM); });
            r.setOnClickListener(v -> { shut(); pick(c); });
            if (c.key.equals(chosen)) here = i;
            rows.addView(r, ui.lp(-1, 64, 0, i == 0 ? 0 : 4));
        }
        menu = new ScrollView(app);
        menu.setVerticalScrollBarEnabled(false);
        menu.setFocusable(false);
        menu.setOverScrollMode(OVER_SCROLL_NEVER);
        menu.setBackground(ui.round(Ui.RAISED, 28));
        menu.setClipToOutline(true);
        menu.setPadding(ui.px(12), ui.px(12), ui.px(12), ui.px(12));
        menu.addView(rows);
        int high = Math.min(choices.size(), 7) * 68 + 20 + (choices.size() > 7 ? 34 : 0);         // half a line more says that it goes on
        LayoutParams p = new LayoutParams(ui.px(460), ui.px(high), Gravity.BOTTOM | Gravity.START);
        p.leftMargin = ui.px(LEFT);
        p.bottomMargin = ui.px(1080 - HEAD + 12);
        body.addView(menu, p);
        menu.setAlpha(0);
        menu.setTranslationY(ui.px(20));
        menu.animate().alpha(1).translationY(0).setDuration(150).start();
        rows.getChildAt(here).requestFocus();
    }

    private void shut() {
        if (menu == null) return;
        ScrollView m = menu;
        menu = null;
        button.requestFocus();
        body.removeView(m);
    }

    private void pick(Choice c) {
        if (!c.key.equals(chosen)) { if (what == CHANNELS) channels(c.key); else season(Integer.parseInt(c.key)); label.setText(c.name); button.setContentDescription(c.name); }
        focusFirst();
    }

    // ---------------------------------------------------------------- keys

    void focusFirst() {
        if (cards.isEmpty()) { if (button != null) button.requestFocus(); else host.hold(); return; }
        Lists.focus(list, Math.min(at, cards.size() - 1));
    }

    /** True when Back only closed the dropdown. */
    boolean back() { if (menu == null) return false; shut(); return true; }

    boolean key(KeyEvent e) {
        int k = e.getKeyCode();
        boolean down = e.getAction() == KeyEvent.ACTION_DOWN, once = down && e.getRepeatCount() == 0;
        View f = findFocus();
        if (menu != null) {
            switch (k) {
                case KeyEvent.KEYCODE_DPAD_UP: case KeyEvent.KEYCODE_DPAD_DOWN:
                    View to = rows.getChildAt(rows.indexOfChild(f) + (k == KeyEvent.KEYCODE_DPAD_UP ? -1 : 1));
                    if (down && to != null) to.requestFocus();
                    return true;
                case KeyEvent.KEYCODE_DPAD_LEFT: case KeyEvent.KEYCODE_DPAD_RIGHT: case KeyEvent.KEYCODE_MENU:
                case KeyEvent.KEYCODE_MEDIA_FAST_FORWARD: case KeyEvent.KEYCODE_MEDIA_REWIND: return true;
            }
            return false;
        }
        switch (k) {
            case KeyEvent.KEYCODE_DPAD_UP: if (once && list.hasFocus() && button != null) button.requestFocus(); return true;
            case KeyEvent.KEYCODE_DPAD_DOWN: if (once) { if (list.hasFocus() || cards.isEmpty()) host.controls(); else focusFirst(); } return true;      // Up brought it, Down puts it away
            case KeyEvent.KEYCODE_DPAD_LEFT: case KeyEvent.KEYCODE_DPAD_RIGHT:
                if (list.hasFocus()) return false;
                if (once && f == null) focusFirst();
                return true;
            case KeyEvent.KEYCODE_MEDIA_FAST_FORWARD: case KeyEvent.KEYCODE_MEDIA_REWIND:
                if (down && e.getRepeatCount() % 4 == 0 && !cards.isEmpty()) { at = Math.max(0, Math.min(cards.size() - 1, at + (k == KeyEvent.KEYCODE_MEDIA_REWIND ? -5 : 5))); focusFirst(); }
                return true;
            case KeyEvent.KEYCODE_MENU: if (once && f instanceof Poster) f.performLongClick(); return true;
        }
        return false;
    }
}
