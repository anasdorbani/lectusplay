package dev.couch.browser;

import android.annotation.SuppressLint;
import android.graphics.Color;
import android.view.KeyEvent;
import android.view.View;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import androidx.media3.common.util.UnstableApi;

import java.util.ArrayList;
import java.util.Collections;
import java.util.List;

/**
 * Live TV. The picture of the highlighted channel is part of the page, and three levels unfold beside it: the groups, the channels with what is on now,
 * and the programmes. The picture gives them room, and grows to the whole screen without a cut. The search puts a keyboard in place of the groups:
 * the list follows what is typed, and the best match plays already.
 */
@UnstableApi @SuppressLint("ViewConstructor")
final class ChannelsScreen extends Page implements GuideView.Listener, MainActivity.Shows, Typing.Asks {
    static String group;
    /** The group whose second level is open, what is chosen in it ("" is all of it), and the last choice in each. */
    private static String wide, sub = "";
    private static final java.util.Map<String, String> last = new java.util.HashMap<>();
    /** Somebody else came in: their Live TV starts with all channels, not where the other one was. */
    static void forget() { group = wide = null; sub = ""; last.clear(); }
    /** The next Live TV starts here. */
    static void start(String g) { forget(); group = g; }
    List<Item> list = new ArrayList<>();
    private List<Item> sorting;
    private final LinearLayout groups;
    private final TextView date, heading, where, tip, title, begins, ends, left, about, empty, words;
    private final Bones bones;
    private final View done, column;
    private final LinearLayout head, facts, times, next, wait;
    private final ChannelMark mark, sign;
    private final android.widget.ImageView sound;
    private final LinearLayout seek, order;
    private final GuideView guide;
    private int day;
    private Item shown;
    private boolean started;

    ChannelsScreen(MainActivity app) {
        super(app, "Live TV");
        backdrop(true);
        setBackground(null);                                        // the picture lies behind the page
        ScrollView s = ui.scroller(60);
        Ui.clip(s);
        groups = ui.column();
        s.addView(groups);
        groups.setPadding(0, ui.px(54), 0, ui.px(54));
        addView(column = s, ui.at(Ui.LEFT - 26, 0, 306, -1));
        heading = ui.title("", 38);
        Ui.oneLine(heading);
        addView(heading, ui.at(156, 60, 540, -2));

        // While a channel comes: its sign, where its picture will be.
        wait = ui.column();
        wait.setGravity(android.view.Gravity.CENTER_HORIZONTAL);
        wait.addView(sign = new ChannelMark(app, 132), ui.lp(132, 132, 0, 0));
        words = ui.text("", 26, 600, Ui.SOFT);
        words.setGravity(android.view.Gravity.CENTER);
        wait.addView(words, ui.lp(-2, -2, 0, 24));
        wait.setAlpha(0);
        addView(wait, ui.at(0, 0, 640, -2));

        head = ui.column();
        head.setPivotX(0);
        head.setPivotY(0);
        facts = ui.column();
        LinearLayout top = ui.line();
        top.addView(mark = new ChannelMark(app, 46), ui.lp(46, 46, 0, 0));
        where = ui.text("", 26, 600, Ui.TEXT);
        Ui.oneLine(where);
        top.addView(where, ui.lp(-2, -2, 16, 0));
        top.addView(sound = ui.icon(R.drawable.ic_sound, Ui.TEXT), ui.lp(30, 30, 18, 0));
        tip = ui.text("OK again for full screen", 24, 500, Ui.SOFT);
        top.addView(tip, ui.lp(-2, -2, 18, 0));
        Ui.gone(sound, true);
        Ui.gone(tip, true);
        title = ui.title("", 64);
        Ui.oneLine(title);
        times = ui.line();
        begins = ui.text("", 24, 600, Ui.SOFT);
        ends = ui.text("", 24, 600, Ui.SOFT);
        left = ui.text("", 24, 500, Ui.DIM);
        Ui.oneLine(left);
        FrameLayout bar = new FrameLayout(app);
        bar.setBackground(ui.round(0x40FFFFFF, 3));
        done = new View(app);
        done.setBackground(ui.round(Ui.LINE, 3));
        bar.addView(done, new LayoutParams(0, ui.px(6)));
        times.addView(begins);
        times.addView(bar, ui.lp(440, 6, 20, 0));
        times.addView(ends, ui.lp(-2, -2, 20, 0));
        times.addView(left, ui.lp(-2, -2, 34, 0));
        about = ui.text("", 28, 500, Ui.DIM);
        about.setMaxLines(3);
        about.setEllipsize(android.text.TextUtils.TruncateAt.END);
        about.setLineSpacing(0, 1.15f);
        next = ui.line();
        next.setGravity(android.view.Gravity.TOP);
        facts.addView(top, ui.lp(-1, 46, 0, 0));
        facts.addView(title, ui.lp(-1, -2, 0, 14));
        facts.addView(times, ui.lp(-1, 34, 0, 18));
        facts.addView(about, ui.lp(-1, -2, 0, 24));
        facts.addView(next, ui.lp(-1, -2, 0, 52));
        head.addView(facts, ui.lp(-1, -2, 0, 0));
        addView(head, ui.at(0, 0, 1040, -2));

        clock.setVisibility(GONE);                                  // the programmes show the time
        seek = seek("Channels", 0x66000000);                        // over the picture
        LinearLayout tools = ui.line();
        LayoutParams at = (LayoutParams) seek.getLayoutParams();
        removeView(seek);
        order = ui.tool("", R.drawable.ic_order, 60, 0x66000000, this::reorder);
        menu(order);
        orderPaint();
        spoken = ui.tool("", R.drawable.ic_languages, 60, 0x66000000, this::languages);
        menu(spoken);
        // The way back to what is live: here, first in the groups, and with the Back key for who came from there.
        Runnable way = () -> { View b = ui.button(LIVE, R.drawable.ic_left, 60, 0x66000000, app::showLive); menu(b); LinearLayout.LayoutParams p = ui.lp(-2, 60, 0, 0); p.rightMargin = ui.px(14); tools.addView(b, 0, p); };
        if (liveThere()) way.run();
        else if (tv.on("livefirst", true) && !tv.me().kids) tv.ask(() -> tv.games.week().size(), (n, why) -> { if (isAttachedToWindow() && liveThere()) { way.run(); fillGroups(); } });
        tools.addView(spoken, ui.lp(-2, 60, 0, 0));
        tools.addView(order, ui.lp(-2, 60, 14, 0));
        tools.addView(seek, ui.lp(-2, 60, 14, 0));
        tools.setZ(6);
        addView(tools, at);

        guide = new GuideView(app, this);
        for (View v : new View[]{head, facts}) v.forceHasOverlappingRendering(false);
        addView(guide, ui.at(134, 0, 1690, -1));
        bones = new Bones(app);
        for (int i = 0; i < 10; i++) bones.box(12, i * 92 + 12, 60, 60, 15).box(90, i * 92 + 18, 200 + i * 97 % 160, 22, 11).box(90, i * 92 + 50, 280 + i * 61 % 140, 18, 9);
        addView(bones, ui.at(144, 130, 560, 950));
        date = ui.text("", 26, 600, Ui.TEXT);
        addView(date, ui.at(156, 429, -2, 44));
        empty = ui.text("", 30, 500, Ui.SOFT);
        empty.setLineSpacing(0, 1.25f);
        addView(empty, ui.at(486, 130, 1000, -2));
        lay(false);
        fillDays();
        fillGroups();
    }

    // ---------------------------------------------------------------- the three levels

    /** Where the picture is: left, top, width. */
    private static final float[][] PICTURE = {{760, 0, 1160}, {640, 0, 1280}, {1000, 0, 920}, {960, 0, 960}};
    /** Where the words about the programme are, and how large. */
    private static final float[][] WORDS = {{1016, 612, 0.81f}, {800, 612, 1}, {156, 66, 0.84f}, {1190, 540, 0.66f}};
    /** Groups, channels, programmes, 3 while something is typed; -1 before the first. */
    private int level = -1;
    /** The picture is growing to the whole screen, and the page is going. */
    private boolean leaving;

    @Override public float[] place() { return PICTURE[Math.max(0, level)]; }

    /** Follows the highlight: whatever has it decides the level. */
    private void lay(boolean slowly) {
        int to = typing != null && typing.hasFocus() ? 3 : groups.hasFocus() ? 0 : guide.isFocused() ? guide.deep() ? 2 : 1 : date.isFocused() ? 2 : Math.max(0, level);
        if (leaving || to == level) return;
        int from = level;
        level = to;
        slowly &= isAttachedToWindow() && from >= 0;
        if (to != 2 && day != 0) { day = 0; removeCallbacks(turn); datePaint(); }
        put(column, to == 0 ? 1 : 0, to == 0 ? 0 : -90, 0, slowly);
        if (typing != null) put(typing, to == 3 ? 1 : 0, to == 3 ? 0 : -90, 0, slowly);
        put(heading, to == 1 ? 1 : 0, to == 0 ? 330 : to == 3 ? 484 : 0, to == 2 ? -30 : 0, slowly);
        put(date, to == 2 ? 1 : 0, 0, to == 2 ? 0 : -60, slowly);
        empty.setTranslationX(ui.px(to == 3 ? 154 : 0));
        put(bones, bones.on() ? 1 : 0, to == 0 ? 332 : to == 3 ? 486 : 0, to == 0 ? -76 : 0, false);
        guide.level(to, slowly);
        float[] w = WORDS[to];
        head.animate().cancel();
        Runnable there = () -> {
            head.setTranslationX(ui.px(w[0]));
            head.setTranslationY(ui.px(w[1]));
            head.setScaleX(w[2]);
            head.setScaleY(w[2]);
            Ui.gone(next, level != 1 && level != 3);
            Ui.gone(about, level != 2 || about.length() == 0);
        };
        if (!slowly) { there.run(); head.setAlpha(1); }
        else if (from != 2 && to != 2) {                            // beside each other: it slides along
            Ui.gone(next, to != 1 && to != 3);
            head.animate().alpha(1).translationX(ui.px(w[0])).translationY(ui.px(w[1])).scaleX(w[2]).scaleY(w[2]).setStartDelay(0).setDuration(Veil.MOVE).setInterpolator(Veil.EASE).withEndAction(null).start();
        } else head.animate().alpha(0).setStartDelay(0).setDuration(90).setInterpolator(Veil.EASE).withEndAction(() -> {      // it would cross the channels: goes here, comes there
            there.run();
            head.setTranslationY(ui.px(w[1] + 26));
            head.animate().alpha(1).translationY(ui.px(w[1])).setDuration(Veil.MOVE - 90).withEndAction(null).start();
        }).start();
        middle(slowly);
        if (from >= 0) app.place(this, slowly);
    }

    private void put(View v, float alpha, float x, float y, boolean slowly) {
        v.forceHasOverlappingRendering(false);                      // nothing in them overlaps, so fading needs no layer of its own
        v.animate().cancel();
        if (!slowly) { v.setAlpha(alpha); v.setTranslationX(ui.px(x)); v.setTranslationY(ui.px(y)); return; }
        v.animate().alpha(alpha).translationX(ui.px(x)).translationY(ui.px(y)).setDuration(Veil.MOVE).setInterpolator(Veil.EASE).start();
    }

    /** The sign of the channel that is coming stands in the middle of its picture. */
    private void middle(boolean slowly) {
        float[] b = place();
        float x = ui.px(b[0] + b[2] / 2 - 320), y = ui.px(b[2] * 9 / 16 * 0.42f - 66), k = b[2] / 1280;
        wait.setPivotX(ui.px(320));
        wait.setPivotY(ui.px(66));
        if (!slowly) { wait.setTranslationX(x); wait.setTranslationY(y); wait.setScaleX(k); wait.setScaleY(k); return; }
        wait.animate().translationX(x).translationY(y).scaleX(k).scaleY(k).setDuration(Veil.MOVE).setInterpolator(Veil.EASE).start();
    }

    @Override public void requestChildFocus(View child, View focused) { super.requestChildFocus(child, focused); if (seek != null && empty != null) lay(true); }

    // ---------------------------------------------------------------- the picture

    private android.animation.ObjectAnimator breath;
    private boolean covered = true;

    private boolean late;
    private final Runnable slow = this::slow;
    private void slow() {
        if (closed || breath == null || words.length() > 0 && !late) return;
        late = true;
        postDelayed(slow, 4000);                                    // the VPN may come on meanwhile
        words.setText(app.hasVpnApp() && !Net.path(app).endsWith("VPN") ? "No answer yet, and your VPN is off" : "Your service has not answered yet");
    }
    @Override public void words(String s) { late = false; words.setText(s); }

    /** Shows the picture once it is there; until then the sign of its channel, which breathes while it is on its way. */
    @Override public void picture() {
        if (closed || empty == null) return;
        boolean seen = app.pictured() && (app.chosen() != null || shown == null || app.showing(shown));
        if (seen == covered) {
            covered = !seen;
            app.cover(covered, covered ? 200 : 420);
            sign.animate().alpha(covered ? 1 : 0).setDuration(covered ? 200 : 260).start();
            words.animate().alpha(covered ? 1 : 0).setDuration(200).start();
            back.weak(seen);
            removeCallbacks(cast);
            if (seen) postDelayed(cast, 300); else back.cast(null);
        }
        wait.setAlpha(shown == null ? 0 : 1);
        boolean coming = covered && app.showing(shown) && (words.length() == 0 || late);
        if (coming && breath == null) {
            breath = android.animation.ObjectAnimator.ofFloat(wait, "alpha", 1, 0.4f);
            breath.setDuration(800);
            breath.setRepeatMode(android.animation.ValueAnimator.REVERSE);
            breath.setRepeatCount(android.animation.ValueAnimator.INFINITE);
            breath.start();
            postDelayed(slow, 7000);
        } else if (!coming && breath != null) { removeCallbacks(slow); if (late) { late = false; words.setText(""); } breath.cancel(); breath = null; wait.setAlpha(1); }
        Item c = app.chosen();
        boolean mine = c != null && shown != null && shown.contains(c);
        Ui.gone(sound, !mine);
        if (!mine) Ui.gone(tip, true);
    }

    /** The page is lit by what is on: a tiny look at the picture every few seconds. */
    private final Runnable cast = this::cast;
    private void cast() {
        if (closed || covered || !isAttachedToWindow()) return;
        app.look(b -> tv.ask(() -> Backdrop.light(b, false), (l, why) -> { if (l != null && !closed && !covered) back.cast(l); }));
        postDelayed(cast, 3000);
    }

    private final Runnable minute = this::minute;
    /** Time goes on, also when nobody presses anything. */
    private void minute() {
        if (closed || !isAttachedToWindow()) return;
        if (guide.size() > 0) { fill(guide.channel(), guide.show()); guide.invalidate(); }
        postDelayed(minute, 30000);
    }
    @Override protected void onAttachedToWindow() { super.onAttachedToWindow(); removeCallbacks(minute); postDelayed(minute, 30000); }
    @Override protected void onDetachedFromWindow() { super.onDetachedFromWindow(); removeCallbacks(minute); removeCallbacks(cast); if (breath != null) { breath.cancel(); breath = null; } }

    /** Where the highlight was before it went up to the search. */
    private View from;

    @Override void changed() { fillGroups(); guide.clear(); guide.plans(); }

    // ---------------------------------------------------------------- groups

    static final String[] ORDER = {"News", "Sports", "Movies", "Kids", "Family", "Documentaries", "Music", "Drama", "Comedy", "Reality", "Faith", "General"};

    private static final String LIVE = "Live events";
    /** Opened from the page of what is live. */
    static boolean fromLive;
    private boolean liveThere() { return tv.on("livefirst", true) && !tv.me().kids && !tv.games.coming().isEmpty(); }
    private void fillGroups() {
        View at = groups.getFocusedChild();
        Object had = at == null ? null : at.getTag() == null ? "" : at.getTag();
        groups.removeAllViews();
        sort();
        List<String> l = new ArrayList<>();
        l.add("Favourites");
        List<Lineup.Own> own = new ArrayList<>(ChannelMenu.own(tv));
        if (liftedGroup != null) Collections.sort(own, (a, b) -> Integer.compare(places.indexOf(a.id), places.indexOf(b.id)));
        for (Lineup.Own g : own) l.add("own:" + g.id);
        l.add("All channels");
        if (!Regions.of(tv).isEmpty()) l.add(LANGUAGES);
        spokenPaint();
        int any = 0;
        for (Item t : tv.catalog.channels) if (!t.adult) any |= t.genres;
        kinds.clear();
        for (String g : ORDER) if ((any >> java.util.Arrays.asList(Titles.GENRES).indexOf(g) & 1) == 1) kinds.add(g);
        final GroupBook book = new GroupBook(tv, false);
        l.addAll(book.shown(kinds));
        if (tv.adults()) l.add("Adult");
        int gone = tv.catalog.line() == null ? 0 : tv.catalog.line().hidden.size();
        if (gone > 0) l.add(HIDDEN);
        boolean cat = group != null && group.startsWith("cat:");
        if (cat) { cat = false; for (TvDb.Cat c : tv.catalog.cats) cat |= ("cat:" + c.service + ":" + c.id).equals(group); }      // its service may be off by now
        if (group == null || !l.contains(group) && !cat) { group = tv.favourites().isEmpty() ? "All channels" : "Favourites"; sub = ""; }
        if (!group.equals(wide)) wide = null;
        if (tv.catalog.subs != null) {                              // an update may have taken it away
            boolean there = false;
            for (Groups.Sub x : subs(group)) there |= x.name.equals(sub);
            if (!there) sub = "";
            if (subs(group).isEmpty()) wide = null;
        }
        if (liveThere()) add(LIVE, false, app::showLive);
        boolean named = !tv.sids().isEmpty();
        for (String g : l) {
            if (g.equals(HIDDEN)) continue;
            if (g.equals("All channels") && named) {
                add("New group", false, () -> menuOf().make(null));
                View line = new View(app);
                line.setBackgroundColor(Ui.GLASS);
                groups.addView(line, ui.lp(-1, 2, 0, 10));
            }
            add(g, true, () -> choose(g, ""));
            if (g.equals(wide)) rows(g, groups.getChildCount());
        }
        add("Categories", false, this::categories);
        add("Recordings", false, app::showRecordings);
        if (book.changed()) add("Groups", false, this::book);
        if (gone > 0) {
            add(HIDDEN, true, () -> choose(HIDDEN, ""));
            TextView t = groups.findViewWithTag(HIDDEN);
            t.setCompoundDrawables(null, null, new End("" + gone, false), null);
            t.setContentDescription(HIDDEN + ", " + gone);
            paint(t, false);
        }
        choose(group, sub);
        if (had != null) { View v = groups.findViewWithTag(had); if (v != null) v.requestFocus(); else leave(false); }
    }

    // ---- the second level

    private List<Groups.Sub> subs(String g) {
        if (g.equals(LANGUAGES)) return Regions.of(tv);
        java.util.Map<String, List<Groups.Sub>> m = tv.catalog.subs;
        List<Groups.Sub> l = m == null ? null : m.get(g);
        return l == null ? Collections.emptyList() : l;
    }

    /** Once for each list of channels, away from the screen's thread. */
    private void sort() {
        final Catalog c = tv.catalog;
        if (c.subs != null || c.channels == sorting || c.channels.isEmpty()) return;
        final List<Item> of = sorting = c.channels;
        tv.ask(() -> { List<Item> l = new ArrayList<>(of); Collections.sort(l, Catalog.order("name")); if (c.channels != of) return null; if (c.named == null) c.named = l; Regions.all(c); return c.subs = Groups.all(c, ORDER); }, (m, why) -> { if (!closed && c == tv.catalog) fillGroups(); });
    }

    /** The groups by kind that this service has, in the usual order. */
    private final List<String> kinds = new ArrayList<>();
    /** Brings back what was left out, or everything as it was. */
    private void book() {
        final GroupBook b = new GroupBook(tv, false);
        List<SidePanel.Item> l = new ArrayList<>();
        List<String> off = b.off();
        for (String g : b.sorted(kinds)) l.add(SidePanel.Item.check(b.name(g), null, !off.contains(g), () -> { b.turn(g, off.contains(g)); fillGroups(); book(); }));
        l.add(new SidePanel.Item("As it was", R.drawable.ic_reload, null, () -> { b.clear(); fillGroups(); }));
        app.openPanel("Groups", "Only for you", l);
    }

    private static String tag(String g, String s) { return g.equals(wide) ? g + "/" + s : g; }

    private void rows(String g, int at) {
        List<Groups.Sub> l = subs(g);
        if (l.isEmpty()) return;
        int all = 0;
        for (Groups.Sub s : l) all += s.items.size();
        row(g, "", "All " + g.toLowerCase(java.util.Locale.ROOT), all, at++);
        for (Groups.Sub s : l) row(g, s.name, s.name, s.items.size(), at++);
    }

    private void row(String g, String s, String words, int count, int at) {
        TextView t = ui.text(words, 25, 600, Ui.SOFT);
        Ui.oneLine(t);
        Ui.press(t);
        t.setGravity(android.view.Gravity.CENTER_VERTICAL | android.view.Gravity.LEFT);
        t.setPadding(ui.px(46), 0, ui.px(16), 0);
        t.setTag(g + "/" + s);
        t.setContentDescription(words + ", " + count);
        t.setCompoundDrawablePadding(ui.px(10));
        t.setCompoundDrawables(null, null, new End("" + count, false), null);
        t.setOnClickListener(v -> { take(t); if (guide.size() > 0) guide.requestFocus(); });
        t.setOnFocusChangeListener((v, on) -> { paint(t, on); if (on) settle(260, () -> { if (t.isFocused()) take(t); }); });
        paint(t, false);
        groups.addView(t, at, ui.lp(-1, 54, 0, 4));
    }

    /** Shows what this line of the left column stands for. */
    private void take(View v) {
        String s = v == null ? null : (String) v.getTag();
        if (s == null || s.startsWith("!") || s.equals("Adult") || s.equals(HIDDEN) && !tv.unlocked && hiddenLocked(tv)) return;
        int i = s.startsWith("cat:") ? -1 : s.indexOf('/');
        String g = i < 0 ? s : s.substring(0, i), x = i < 0 ? "" : s.substring(i + 1);
        if (i > 0) last.put(g, x);
        if (!g.equals(group) || !x.equals(sub)) choose(g, x);
    }

    private void open(String g) {
        wide = g;
        View head = groups.findViewWithTag(g);
        rows(g, groups.indexOfChild(head) + 1);
        String s = last.get(g);
        choose(g, s != null && groups.findViewWithTag(g + "/" + s) != null ? s : "");
        arrow((TextView) head);
        View to = groups.findViewWithTag(g + "/" + sub);
        to.post(to::requestFocus);
    }

    /** Takes the second level away; what is highlighted below it stays where it is on the screen. */
    private void shut() {
        String g = wide;
        wide = null;
        if (g == null) return;
        View f = groups.getFocusedChild(), head = groups.findViewWithTag(g);
        int at = f == null ? 0 : groups.indexOfChild(f), gone = 0;
        for (int i = groups.getChildCount() - 1; i >= 0; i--) if (String.valueOf(groups.getChildAt(i).getTag()).startsWith(g + "/")) {
            if (i < at) gone += groups.getChildAt(i).getHeight() + ui.px(4);
            groups.removeViewAt(i);
        }
        ((View) groups.getParent()).scrollBy(0, -Math.min(gone, ((View) groups.getParent()).getScrollY()));
        if (head != null) arrow((TextView) head);
    }

    private void arrow(TextView t) {
        String g = (String) t.getTag();
        t.setCompoundDrawables(null, null, subs(g).isEmpty() ? null : new End(null, g.equals(wide)), null);
        paint(t, t.isFocused());
    }

    /** What stands at the end of a line: how many, or an arrow for a group that opens. */
    private final class End extends android.graphics.drawable.Drawable {
        private final android.graphics.Paint p = new android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG);
        private final String n;
        private final boolean open;
        End(String n, boolean open) {
            this.n = n;
            this.open = open;
            p.setTypeface(ui.text("", 1, 500, 0).getTypeface());
            p.setTextSize(ui.px(22));
            p.setStrokeWidth(ui.px(3));
            p.setStrokeCap(android.graphics.Paint.Cap.ROUND);
            setBounds(0, 0, n == null ? ui.px(20) : (int) Math.ceil(p.measureText(n)), ui.px(24));
        }
        void color(int c) { p.setColor(c); invalidateSelf(); }
        @Override public void draw(android.graphics.Canvas c) {
            android.graphics.Rect b = getBounds();
            float x = b.exactCenterX(), y = b.exactCenterY(), a = ui.px(6), k = ui.px(3);
            if (n != null) c.drawText(n, b.left, y - (p.ascent() + p.descent()) / 2, p);
            else if (open) { c.drawLine(x - a, y - k, x, y + k, p); c.drawLine(x, y + k, x + a, y - k, p); }
            else { c.drawLine(x - k, y - a, x + k, y, p); c.drawLine(x + k, y, x - k, y + a, p); }
        }
        @Override public void setAlpha(int a) { }
        @Override public void setColorFilter(android.graphics.ColorFilter f) { }
        @Override public int getOpacity() { return android.graphics.PixelFormat.TRANSLUCENT; }
    }

    private void add(String g, boolean live, Runnable go) {
        Lineup.Own mine = g.startsWith("own:") ? ChannelMenu.own(tv, g.substring(4)) : null;
        final boolean kind = live && kinds.contains(g);
        TextView t = ui.text(mine != null ? mine.name : kind ? new GroupBook(tv, false).name(g) : g, 28, 600, Ui.SOFT);
        Ui.oneLine(t);
        Ui.press(t);
        t.setGravity(android.view.Gravity.CENTER_VERTICAL);
        t.setPadding(ui.px(26), 0, ui.px(16), 0);
        t.setTag(live ? g : "!" + g);
        t.setOnClickListener(v -> {
            if (live && g.equals(wide)) { shut(); choose(g, ""); return; }
            if (live && !subs(g).isEmpty()) { open(g); return; }
            go.run();
            if (live && !g.equals("Adult") && guide.size() > 0) guide.requestFocus();
        });
        t.setOnFocusChangeListener((v, on) -> {
            paint(t, on);
            if (on && live && !g.equals("Adult")) settle(260, () -> { if (t.isFocused()) take(t); });
        });
        if (live) arrow(t);
        else {
            if (g.equals(LIVE)) { android.graphics.drawable.Drawable d = app.getDrawable(R.drawable.ic_left); d.setBounds(0, 0, ui.px(28), ui.px(28)); d.setTint(Ui.LINE); t.setCompoundDrawablePadding(ui.px(10)); t.setCompoundDrawables(d, null, null, null); }
            paint(t, false);
        }
        if (kind) t.setOnLongClickListener(v -> { GroupBook b = new GroupBook(tv, false); b.menu(app, g, g, b.shown(kinds), true, () -> { if (!closed) fillGroups(); }); return true; });
        if (mine != null) {
            android.graphics.drawable.BitmapDrawable face = new android.graphics.drawable.BitmapDrawable(getResources(), Faces.get(tv.me().face, tv.me().color, ui.px(34)));
            face.setBounds(0, 0, ui.px(34), ui.px(34));
            t.setCompoundDrawablePadding(ui.px(14));
            t.setCompoundDrawables(face, null, mine.id.equals(liftedGroup) ? new End("\u2195", false) : null, null);
            paint(t, false);
            t.setOnLongClickListener(v -> { if (liftedGroup == null && filling == null) menuOf().group(mine); return true; });
        }
        groups.addView(t, ui.lp(-1, 64, 0, groups.getChildCount() == 0 ? 0 : 6));
    }

    private void paint(TextView t, boolean on) {
        t.setBackground(on ? ui.round(Ui.HI, 18) : t.getTag().equals(tag(group, sub)) ? ui.round(Ui.CHOSEN, 18) : null);
        t.setTextColor(on ? Ui.ON : t.getTag().equals(wide) ? Ui.TEXT : Ui.SOFT);
        android.graphics.drawable.Drawable d = t.getCompoundDrawables()[2];
        if (d instanceof End) ((End) d).color(on ? Ui.ON : Ui.DIM);
    }

    /** The channels of the group, or of the smaller group chosen in it. */
    private List<Item> list() {
        if (hits != null) return hits;
        List<Item> all = whole();
        String s = Regions.chosen(tv, "live");
        if (s.isEmpty()) return all;
        java.util.Set<Item> of = new java.util.HashSet<>();
        for (Groups.Sub x : Regions.of(tv)) if (x.name.equals(s)) of.addAll(x.items);
        List<Item> l = new ArrayList<>();
        for (Item t : all) if (of.contains(t)) l.add(t);
        return l;
    }
    private List<Item> whole() {
        if (!sub.isEmpty()) for (Groups.Sub s : subs(group)) if (s.name.equals(sub)) {
            List<Item> l = new ArrayList<>(s.items);
            if (byName(tv)) { List<Item> n = tv.catalog.named; if (n == null) Collections.sort(l, Catalog.order("name")); else { java.util.Set<Item> in = new java.util.HashSet<>(l); l.clear(); for (Item t : n) if (in.contains(t)) l.add(t); } }
            return l;
        }
        return in(tv, group);
    }

    /** The name of the list on the screen. */
    private String name() {
        if (hits != null) return "\u201c" + sought + "\u201d";
        if (filling != null) return filling.name + ", " + filling.channels.size();
        if (!sub.isEmpty()) return sub;
        if (group.startsWith("own:") && ChannelMenu.own(tv, group.substring(4)) != null) return ChannelMenu.own(tv, group.substring(4)).name;
        if (group.startsWith("cat:")) for (TvDb.Cat c : tv.catalog.cats) if (("cat:" + c.service + ":" + c.id).equals(group)) return new GroupBook(tv, true).name(c.name);
        return kinds.contains(group) ? new GroupBook(tv, false).name(group) : group;
    }

    // ---------------------------------------------------------------- the search

    /** What is searched, or null; and what was found for it. */
    private String sought;
    private List<Item> hits;
    private Typing typing;
    private volatile int asked;
    private final Runnable find = this::find;

    @Override public String label() { return sought == null ? null : "Search channels and programmes"; }
    @Override public String words() { return typing == null ? "" : typing.words(); }
    @Override public void typed(String s, boolean send) {
        if (closed || typing == null) return;
        if (!s.equals(typing.words())) { if (!typing.hasFocus()) typing.focusFirst(); typing.set(s); }
        if (send && !s.trim().isEmpty()) { removeCallbacks(find); go = true; find(); }
    }

    void search() {
        if (typing == null) {
            typing = new Typing(app, "Channel or programme", false, new Typing.Says() {
                @Override public void changed(String s) { removeCallbacks(find); postDelayed(find, 160); }
                @Override public void done() { removeCallbacks(find); go = true; find(); }
                @Override public PhonePage.Want want(PhonePage.Typed t) { return new PhonePage.Want("text", "Search channels and programmes", "A channel, or what is on", "Show the results", false, t); }
                @Override public void typed(String s, boolean send) { ChannelsScreen.this.typed(s, send); }
            });
            typing.setAlpha(0);
            addView(typing, ui.at(Ui.LEFT, 54, 440, -2));
        }
        typing.setVisibility(VISIBLE);
        sought = "";
        started = true;
        typing.set("");
        typing.focusFirst();
    }

    /** Back to the list as it was, with the highlight where it is now. */
    private void unsearch() {
        Item keep = guide.channel();
        removeCallbacks(find);
        asked++;
        looking = false;
        sought = null;
        hits = null;
        guide.found(new java.util.HashMap<>());
        if (keep != null && !has(list(), keep)) { group = "All channels"; sub = ""; wide = null; fillGroups(); }
        show(keep);
        if (guide.size() > 0) guide.requestFocus(); else leave(false);
        typing.setVisibility(INVISIBLE);
    }

    /** Written: the highlight goes to what was found as soon as it is there. */
    private boolean go;
    private void find() {
        if (closed || sought == null) return;
        final String q = typing.words().trim();
        final int mine = ++asked;
        sought = q;
        if (q.isEmpty()) { looking = false; hits = null; guide.found(new java.util.HashMap<>()); show(null); went(); return; }
        final Catalog c = tv.catalog;
        looking = true;
        if (hits == null) { hits = new ArrayList<>(); show(null); }
        // The names come at once. The guide is long, so its programmes follow, unless more was typed by then.
        tv.ask(() -> names(c, q), (f, why) -> {
            if (closed || mine != asked || f == null) return;
            boolean more = q.length() > 2;
            looking = more;
            hits = f.list(null, null);
            guide.found(new java.util.HashMap<>());
            if (!hits.isEmpty() || !more) { show(null); went(); }
            if (more) tv.ask(() -> mine != asked ? null : programmes(c, f, q, () -> mine != asked), (p, w) -> {
                if (closed || mine != asked) return;
                looking = false;
                if (p == null) { show(guide.channel()); return; }
                Item at = hits.isEmpty() ? null : guide.channel();
                java.util.Map<Item, TvDb.Show> on = new java.util.HashMap<>();
                hits = f.list(p, on);
                guide.found(on);
                show(at);
                went();
            });
        });
    }
    private boolean looking;
    private void went() { if (go && guide.size() > 0) guide.requestFocus(); go = false; }

    /** What was found by name: the number, the names, and channels of that kind. */
    private static final class Names {
        final java.util.LinkedHashSet<Item> named = new java.util.LinkedHashSet<>();
        final List<Item> kind = new ArrayList<>();
        String as;
        /** Channels of that name first, then those with such a programme now, then channels of that kind, then programmes still to come. */
        List<Item> list(List<Object[]> programmes, java.util.Map<Item, TvDb.Show> on) {
            java.util.LinkedHashSet<Item> l = new java.util.LinkedHashSet<>(named);
            long now = System.currentTimeMillis();
            for (int k = 0; k < 2; k++) {
                if (programmes != null) for (Object[] o : programmes) {
                    TvDb.Show s = (TvDb.Show) o[1];
                    if (s.start <= now == (k == 0) && (k == 0 && !on.containsKey(o[0]) || !l.contains(o[0]))) { l.add((Item) o[0]); on.put((Item) o[0], s); }     // one found by its name says what is on now
                }
                if (k == 0) l.addAll(kind);
            }
            return new ArrayList<>(l);
        }
    }

    private Names names(Catalog c, String q) {
        Names n = new Names();
        if (q.matches("\\d{1,5}")) for (Item t : c.channels) if (t.num == Integer.parseInt(q) && tv.ok(t)) n.named.add(t);
        Catalog.Found f = c.search(q, 1, 200);
        Collections.sort(f.hits, (a, b) -> a.level != b.level ? a.level - b.level : Catalog.natural(a.item.name, b.item.name));
        for (Catalog.Hit h : f.hits) if (tv.ok(h.item)) n.named.add(h.item);
        for (Catalog.Hit h : f.others) if (tv.ok(h.item)) n.kind.add(h.item);
        n.as = f.instead != null && !f.hits.isEmpty() ? f.instead : q;
        return n;
    }

    private List<Object[]> programmes(Catalog c, Names f, String q, java.util.function.BooleanSupplier stop) {
        long began = System.nanoTime(), now = System.currentTimeMillis();
        List<Object[]> l = new ArrayList<>();
        List<TvDb.Soon> all = tv.db.soon(f.as, now, now + 5 * 86400000L, 500, stop);
        long read = System.nanoTime();
        java.util.Map<String, Item[]> by = new java.util.HashMap<>();
        for (int i = all.size() - 1; i >= 0; i--) { TvDb.Soon x = all.get(i); if (c.score(f.as, x.show.title) == 0) all.remove(i); else by.put(x.epg, null); }      // "art" is not in "Party"
        if (!by.isEmpty()) for (Item t : c.channels) for (Item v = t; v != null; v = v.next) if (v.epg != null && by.containsKey(v.epg)) {     // once through the channels, not once for each programme
            Item[] had = by.get(v.epg), more = had == null ? new Item[2] : java.util.Arrays.copyOf(had, had.length + 2);
            more[more.length - 2] = t;
            more[more.length - 1] = v;
            by.put(v.epg, more);
        }
        for (TvDb.Soon x : all) { Item[] a = by.get(x.epg); if (a != null) for (int i = 0; i < a.length; i += 2) if (a[i + 1].service == x.service && tv.ok(a[i])) { TvDb.Show s = x.show.moved(a[i + 1].moved); if (s.stop > now) l.add(new Object[]{a[i], s}); } }
        Tv.log("programmes: " + all.size() + ", read in " + (read - began) / 1000000 + " ms, all in " + (System.nanoTime() - began) / 1000000 + " ms", null);
        return l;
    }

    /** The keys of the search know only each other, the list beside them and the menu. */
    private boolean typingKey(KeyEvent e) {
        int k = e.getKeyCode(), way = k == KeyEvent.KEYCODE_DPAD_UP ? FOCUS_UP : k == KeyEvent.KEYCODE_DPAD_DOWN ? FOCUS_DOWN : k == KeyEvent.KEYCODE_DPAD_LEFT ? FOCUS_LEFT : k == KeyEvent.KEYCODE_DPAD_RIGHT ? FOCUS_RIGHT : 0;
        if (way == 0) return typing.key(e);
        if (e.getAction() != KeyEvent.ACTION_DOWN) return true;
        View n = android.view.FocusFinder.getInstance().findNextFocus(typing, typing.findFocus(), way);
        if (n != null) n.requestFocus();
        else if (way == FOCUS_RIGHT && guide.size() > 0) guide.requestFocus();
        else if (way == FOCUS_LEFT && e.getRepeatCount() == 0) menu.here().requestFocus();
        return true;
    }

    // ---------------------------------------------------------------- order

    static boolean byName(Tv tv) { return tv.set("chorder", "name").equals("name"); }
    private void orderPaint() { String s = byName(tv) ? "By name" : "By number"; ((TextView) order.getChildAt(1)).setText(s); order.setContentDescription("Order: " + s.toLowerCase(java.util.Locale.ROOT)); }
    /** The channels of one language only, in whichever group. */
    private static final String LANGUAGES = "Languages";
    private LinearLayout spoken;
    private void spokenPaint() {
        String s = Regions.chosen(tv, "live");
        Ui.gone(spoken, Regions.of(tv).isEmpty());
        ((TextView) spoken.getChildAt(1)).setText(s.isEmpty() ? "Language or region" : s);
        spoken.setContentDescription("Language or region" + (s.isEmpty() ? "" : ": " + s));
        if (!spoken.isFocused()) ((android.widget.ImageView) spoken.getChildAt(0)).setImageTintList(android.content.res.ColorStateList.valueOf(s.isEmpty() ? Ui.TEXT : Ui.LINE));
    }
    private void languages() {
        String now = Regions.chosen(tv, "live");
        List<SidePanel.Item> l = new ArrayList<>();
        l.add(SidePanel.Item.check("All", null, now.isEmpty(), () -> spoken("")));
        for (Groups.Sub s : Regions.of(tv)) l.add(SidePanel.Item.check(s.name, "" + s.items.size(), s.name.equals(now), () -> spoken(s.name)));
        app.openPanel("Language or region", "Only these channels, in every group", l);
    }
    private void spoken(String name) { Regions.choose(tv, "live", name); app.closePanel(); spokenPaint(); show(guide.channel()); }

    private void reorder() {
        tv.keep("chorder", byName(tv) ? "number" : "name");
        orderPaint();
        show(guide.channel());
    }

    private static boolean has(List<Item> l, Item t) { if (t != null) for (Item i : l) if (i.contains(t)) return true; return false; }

    static List<Item> in(Tv tv, String g) {
        List<Item> l = new ArrayList<>();
        if (g.equals("Favourites")) return tv.favourites();
        if (g.equals(HIDDEN)) return tv.catalog.line() == null ? l : tv.catalog.line().hidden;
        if (g.startsWith("own:")) { Lineup.Own o = ChannelMenu.own(tv, g.substring(4)); return o == null ? l : new ArrayList<>(o.channels); }
        int k = java.util.Arrays.asList(Titles.GENRES).indexOf(g);
        List<Item> named = byName(tv) ? tv.catalog.named : null;
        for (Item t : named != null ? named : tv.catalog.channels) {
            if (g.equals("Adult") ? !t.adult : t.adult) continue;
            if (g.startsWith("cat:")) { for (Item v = t; v != null; v = v.next) if (v.cat >= 0 && ("cat:" + tv.catalog.cats.get(v.cat).service + ":" + tv.catalog.cats.get(v.cat).id).equals(g)) { l.add(t); break; } }
            else if (k < 0 || (t.genres >> k & 1) == 1) l.add(t);
        }
        if (byName(tv) && named == null) Collections.sort(l, Catalog.order("name"));
        return l;
    }

    private void choose(String g, String s) {
        if (g.equals("Adult") && !tv.unlocked) { app.needPin(() -> { choose("Adult", ""); guide.requestFocus(); }); return; }
        // Somebody said that even looking at them needs the PIN.
        if (g.equals(HIDDEN) && !tv.unlocked && hiddenLocked(tv)) { app.needPin(() -> { if (app.screen() instanceof ChannelsScreen) { ((ChannelsScreen) app.screen()).choose(HIDDEN, ""); } }); return; }
        if (!g.equals(wide)) shut();
        group = g;
        sub = s;
        for (int i = 0; i < groups.getChildCount(); i++) if (groups.getChildAt(i) instanceof TextView) { TextView t = (TextView) groups.getChildAt(i); paint(t, t.isFocused()); }
        Item keep = guide.channel();
        if (keep == null) keep = tv.catalog.get(tv.set("last", ""));
        show(keep);
    }

    private void show(Item keep) {
        String g = group;
        List<Item> l = list = list();
        if (away != null && !has(l, away)) { l = list = new ArrayList<>(l); l.add(Math.min(awayAt, l.size()), away); keep = away; }
        guide.away(away);
        heading.setText(name());
        guide.rows(l, app.chosen() == null || hits != null || has(l, keep) ? keep : app.chosen());
        guide.setVisibility(l.isEmpty() ? INVISIBLE : VISIBLE);
        if (l.isEmpty() && (!tv.ready || tv.doing != null || hits != null && looking)) bones.start(); else bones.stop();
        empty.setText(!l.isEmpty() || bones.on() ? "" : hits != null ? "No channel or programme like that." : g.startsWith("own:") ? "Nothing in this group yet. Hold OK on its name to choose channels." : g.equals("Favourites") ? "No favourites yet. Hold OK on a channel to add it here." : "No channels here.");
        head.setVisibility(l.isEmpty() ? INVISIBLE : VISIBLE);
        if (l.isEmpty()) { shown = null; sign.set(null); picture(); }
        else if (!guide.isFocused()) focus(guide.channel(), guide.show());
        if (!started && !l.isEmpty() && isAttachedToWindow() && !menu.isOpen()) focusFirst();
    }

    private void categories() { categories(false); }
    /** `change`: OK on one changes its place and its name instead of opening it. */
    private void categories(boolean change) {
        final GroupBook b = new GroupBook(tv, true);
        final java.util.Map<String, TvDb.Cat> by = new java.util.LinkedHashMap<>();
        for (TvDb.Cat c : tv.catalog.cats) if (c.kind == Item.LIVE && !c.hidden && !c.adult && by.size() < 400) by.put("cat:" + c.service + ":" + c.id, c);
        final List<String> order = b.sorted(new ArrayList<>(by.keySet()));
        List<SidePanel.Item> l = new ArrayList<>();
        for (String k : order) {
            final TvDb.Cat c = by.get(k);
            String n = b.name(c.name) + (c.lang > 0 && !c.name.contains(Titles.LANGS[c.lang]) ? ", " + Titles.LANGS[c.lang] : "");
            if (change) l.add(new SidePanel.Item(n, R.drawable.ic_order, null, () -> b.menu(app, k, c.name, order, false, () -> { })));
            else l.add(SidePanel.Item.check(n, "" + c.count, k.equals(group), () -> { choose(k, ""); if (guide.size() > 0) guide.requestFocus(); }));
        }
        if (!change && by.size() > 1) l.add(new SidePanel.Item("Change order and names", R.drawable.ic_order, null, () -> categories(true)));
        if (change && b.changed()) l.add(new SidePanel.Item("As it was", R.drawable.ic_reload, null, b::clear));
        app.openPanel(change ? "Order and names" : "Categories", change ? "Only for you" : b.changed() ? "In your order" : "As your service sorts them", l);
    }

    // ---------------------------------------------------------------- hiding, moving, filling a group

    static final String HIDDEN = "Hidden";
    static boolean hiddenLocked(Tv tv) { return tv.hasPin() && tv.on("hiddenpin", false); }
    private ChannelMenu changes;
    private ChannelMenu menuOf() { if (changes == null) changes = new ChannelMenu(app, this); return changes; }

    /** Hidden just now, and where it was: its row undoes it until the highlight moves on. */
    private Item away;
    private int awayAt;
    void away(Item t) { away = t; awayAt = Math.max(0, list.indexOf(t)); guide.away(t); }

    private Item lifted;
    /** Favourites stand as they were added, and what is found as it fits. */
    boolean canMove() { return hits == null && !group.equals("Favourites") && !group.equals(HIDDEN) && !group.equals("Adult") && list.size() > 1; }
    void lift(Item t) {
        lifted = t;
        guide.lift(t);
        guide.requestFocus();
        app.say("Up and down move it, OK puts it down", R.drawable.ic_order, 4000);
    }
    /** Puts it down beside the one above it, in its group or in all lists of this person. */
    private void down() {
        Item t = lifted, over = guide.beside(-1), under = guide.beside(1);
        List<Item> now = guide.rows();
        lifted = null;
        guide.lift(null);
        list = now;
        java.util.function.Consumer<Boolean> done = good -> { if (!good) { app.say("That is more than one list can hold", R.drawable.ic_alert, 4000); show(t); } };
        Lineup.Own g = group.startsWith("own:") ? ChannelMenu.own(tv, group.substring(4)) : null;
        if (g != null) menuOf().put(g.id, g.name, new ArrayList<>(now));
        else tv.edit((e, f) -> { int i = f.at(t), by = f.at(over != null ? over : under); return i < 0 || by < 0 ? Collections.emptyMap() : e.place(i, by, over != null); }, done);
    }

    private String liftedGroup;
    private List<String> places = new ArrayList<>();
    void liftGroup(String id) {
        places = new ArrayList<>();
        for (Lineup.Own g : ChannelMenu.own(tv)) places.add(g.id);
        liftedGroup = id;
        fillGroups();
        View v = groups.findViewWithTag("own:" + id);
        if (v != null) v.requestFocus();
        app.say("Up and down move it, OK puts it down", R.drawable.ic_order, 4000);
    }
    private void groupKey(int k) {
        int at = places.indexOf(liftedGroup), to = at + (k == KeyEvent.KEYCODE_DPAD_UP ? -1 : k == KeyEvent.KEYCODE_DPAD_DOWN ? 1 : 0);
        if (to != at && to >= 0 && to < places.size()) { Collections.swap(places, at, to); fillGroups(); }
        if (k != KeyEvent.KEYCODE_DPAD_CENTER && k != KeyEvent.KEYCODE_ENTER) return;
        List<String> l = new ArrayList<>(places);
        liftedGroup = null;
        fillGroups();
        tv.edit((e, f) -> e.orderGroups(l), good -> { });
    }

    /** The group that is being filled: OK gives and takes a tick, in any list, and Back ends it. */
    private Lineup.Own filling;
    void fill(String id, String name, List<Item> has) {
        filling = new Lineup.Own();
        filling.id = id; filling.name = name;
        filling.channels.addAll(has);
        choose("All channels", "");
        tick(null);
        guide.requestFocus();
        app.say("OK puts a channel in, Back when you are done", R.drawable.ic_check_list, 5000);
    }
    private void tick(Item t) {
        if (t != null && !filling.channels.removeIf(x -> x.is(t))) filling.channels.add(t);
        java.util.Set<String> l = new java.util.HashSet<>();
        for (Item x : filling.channels) l.add(x.key());
        guide.ticks(l);
        heading.setText(name());
    }
    private void filled() {
        Lineup.Own g = filling;
        filling = null;
        guide.ticks(null);
        group = "own:" + g.id; sub = "";
        menuOf().put(g.id, g.name, g.channels);
    }

    // ---------------------------------------------------------------- days

    /** One line over the guide with the day in it: left and right go through the days. */
    private void fillDays() {
        Ui.press(date);
        date.setGravity(android.view.Gravity.CENTER_VERTICAL);
        date.setOnClickListener(v -> { if (guide.size() > 0) guide.requestFocus(); });
        date.setOnFocusChangeListener((v, on) -> datePaint());
        menu(date);
        datePaint();
    }

    private void datePaint() {
        boolean on = date.isFocused();
        String s = Tv.day(System.currentTimeMillis() + day * 86400000L);
        s = s.substring(0, 1).toUpperCase(java.util.Locale.ROOT) + s.substring(1);
        date.setText(on ? (day > -past() ? "\u2039   " : "    ") + s + (day < 4 ? "   \u203a" : "") : s);
        date.setContentDescription(s);
        date.setPadding(on ? ui.px(20) : 0, 0, on ? ui.px(20) : 0, 0);
        date.setBackground(on ? ui.round(Ui.HI, 22) : null);
        date.setTextColor(on ? Ui.ON : Ui.TEXT);
    }

    private int past() { return Math.min(7, tv.num("guideback", 3)); }

    private void pick(int d) {
        if (d == day || d < -past() || d > 4) return;
        day = d;
        datePaint();
        if (d == 0) { removeCallbacks(turn); guide.day(0); } else { removeCallbacks(turn); postDelayed(turn, 160); }
    }
    private final Runnable turn = this::turn;
    private void turn() { if (!closed) guide.day(day); }

    // ---------------------------------------------------------------- the highlighted programme

    @Override public void focus(Item t, TvDb.Show s) {
        if (t == null) return;
        if (away != null && !t.is(away)) { away = null; guide.away(null); post(() -> { if (!closed && lifted == null) show(guide.channel()); }); }
        lay(true);
        long now = System.currentTimeMillis();
        boolean on = s != null && s.at(now) || s == null && day == 0;
        fill(t, s);
        if (!app.store.flag("guidehint")) { app.store.flag("guidehint", true); app.say("OK watches, right shows the programmes. Hold OK for more.", R.drawable.ic_ok, 6000); }
        if (t != shown) {
            shown = t;
            mark.set(t);
            sign.set(t);
            words.setText("");
            facts.animate().cancel();                               // the words change softly, however fast the highlight moves
            facts.setAlpha(0.35f);
            facts.animate().alpha(1).setDuration(200).start();
            ground(ui.logos.of(t.name, tv.db.more(t.id)[0]));
            picture();
            if (s == null) settle(900, () -> fetchGuide(t));
            plays = on;
            removeCallbacks(play);
            postDelayed(play, level == 3 ? 1400 : 900);
        }
    }

    /** Whether the highlighted channel is one to show: not beside a programme of another time. */
    private boolean plays;
    private final Runnable play = this::play;
    private void play() { if (!closed && shown != null && plays && isAttachedToWindow() && (guide.isFocused() || level == 3)) app.preview(shown, this); }
    @Override public void awake() { words(""); picture(); removeCallbacks(play); postDelayed(play, 600); }

    /** The words about a programme. */
    private void fill(Item t, TvDb.Show s) {
        long now = System.currentTimeMillis();
        boolean on = s != null && s.at(now);
        where.setText(s == null ? "" : t.name);
        title.setText(s == null ? t.name : s.title);
        times.setVisibility(s == null ? INVISIBLE : VISIBLE);
        if (s != null) {
            begins.setText(Tv.clock(s.start));
            ends.setText(Tv.clock(s.stop));
            left.setText(on ? left(s.stop - now) : s.stop < now ? kept(t, s) ? "Still available" : "No longer available" : Tv.day(s.start));
            done.getLayoutParams().width = Math.round(ui.px(440) * Math.max(0, Math.min(1, (now - s.start) / (float) (s.stop - s.start))));
            done.requestLayout();
        }
        about.setText(s == null || s.text == null ? "" : s.text);
        Ui.gone(about, level != 2 || about.length() == 0);
        next.removeAllViews();
        for (TvDb.Show x : guide.next(3)) {
            LinearLayout l = ui.column();
            l.addView(ui.text(Tv.clock(x.start), 22, 600, Ui.LINE));
            TextView n = ui.text(x.title, 26, 600, Ui.TEXT);
            Ui.oneLine(n);
            n.setMaxWidth(ui.px(300));
            l.addView(n, ui.lp(-2, -2, 0, 5));
            next.addView(l, ui.lp(-2, -2, next.getChildCount() == 0 ? 0 : 56, 0));
        }
    }

    private static String left(long ms) {
        long m = (ms + 59999) / 60000;
        return m < 60 ? m + " min left" : m / 60 + " h" + (m % 60 == 0 ? "" : " " + m % 60 + " min") + " left";
    }

    private final java.util.Set<Item> tried = new java.util.HashSet<>();
    private void fetchGuide(Item t) {
        if (closed || !tried.add(t)) return;
        TvDb.Service s = tv.service(t.service);
        // The guide of a portal begins now: what a channel keeps is asked for by itself.
        if (!(s != null && s.portal() && t.archive > 0) && !tv.shows(t, System.currentTimeMillis(), System.currentTimeMillis() + 1).isEmpty()) return;
        if (s == null || !s.xtream()) return;
        tv.ask(() -> { tv.sync.guideOf(s, t); return true; }, (x, why) -> { if (x != null && !closed) guide.clear(); });
    }

    private static boolean kept(Item t, TvDb.Show s) { for (Item v = t; v != null; v = v.next) if (v.archive > 0 && s.start > System.currentTimeMillis() - v.archive * 86400000L) return true; return false; }

    @Override public void press(Item t, TvDb.Show s) {
        if (lifted != null) { down(); return; }
        if (filling != null) { tick(t); return; }
        if (away != null && t.is(away)) { away = null; menuOf().hide(t, false); return; }
        long now = System.currentTimeMillis();
        if (s == null || s.at(now)) { if (t.contains(app.chosen())) live(t); else small(t); return; }
        if (s.start > now) { more(t, s); return; }
        if (kept(t, s)) app.watch(Play.past(tv, t, s), 0);
        else app.say("Your service does not keep this programme", R.drawable.ic_off, 3000);
    }

    /** The first OK: beside the channels, with sound, whatever is highlighted next. */
    private void small(Item t) {
        Play p = Play.of(tv, t);
        p.around = list;
        p.group = name();
        app.choose(p, this);
        guide.invalidate();
        focus(t, guide.show());
        Ui.gone(tip, app.chosen() == null);
        tip.animate().cancel();
        tip.setAlpha(1);
        tip.animate().alpha(0).setStartDelay(6000).setDuration(300).start();
    }

    private void live(Item t) {
        Play p = Play.of(tv, t);
        p.around = list;
        p.group = name();
        if (leaving) return;
        if (!app.grow(t)) { app.watch(p, 0); return; }
        // The page steps aside while the picture grows; then the player takes over the very same picture.
        leaving = true;
        for (View v : new View[]{column, heading, date, guide, head, menu, seek, order, back}) v.animate().alpha(0).setStartDelay(0).setDuration(200).withEndAction(null).start();
        postDelayed(() -> { leaving = false; if (!closed && isAttachedToWindow()) app.watch(p, 0); }, Veil.MOVE);
    }

    /** After the whole screen: the page comes back while the picture goes to its place. */
    private void returns() {
        int l = Math.max(0, level);
        level = -1;
        for (View v : new View[]{guide, menu, seek, order, back}) { v.animate().cancel(); v.setAlpha(0); v.animate().alpha(1).setStartDelay(0).setDuration(Veil.MOVE).start(); }
        level = l == 0 ? 1 : 0;
        lay(false);
        if (level != l) { level = -1; lay(false); }
        facts.setAlpha(0);
        facts.animate().alpha(1).setStartDelay(0).setDuration(Veil.MOVE).start();
    }

    @Override public void more(Item t, TvDb.Show s) {
        if (t == null || lifted != null || filling != null || away != null) return;
        long now = System.currentTimeMillis();
        List<SidePanel.Item> l = new ArrayList<>();
        boolean on = s == null || s.at(now);
        if (on) l.add(new SidePanel.Item("Watch", R.drawable.ic_play, null, () -> live(t)));
        if (s != null && s.start < now && kept(t, s)) l.add(new SidePanel.Item(on ? "From the start" : "Watch", R.drawable.ic_back, null, () -> app.watch(Play.past(tv, t, s), 0)));
        TvDb.Todo plan = null;
        if (s != null) for (TvDb.Todo x : tv.db.todos()) if (x.key.equals(t.key()) && x.start == s.start && (x.state.equals("wait") || x.state.equals("now"))) plan = x;
        final TvDb.Todo p = plan;
        boolean tape = p != null && !p.record;                      // a reminder does not stand in the way of a recording
        if (p != null) l.add(new SidePanel.Item(p.record ? p.state.equals("now") ? "Stop recording" : "Don\u2019t record" : "Don\u2019t remind me", R.drawable.ic_off, null, () -> { Recorder.cancel(app, tv, p); postDelayed(guide::plans, 300); }));
        if ((p == null || tape) && s != null && (s.stop > now || kept(t, s) && tv.tapes.able(t) != null)) {
            Taping.rows(app, t, s, l);
            if (p == null && s.start > now) l.add(new SidePanel.Item("Remind me", R.drawable.ic_bell, null, () -> { Recorder.add(app, tv, t, s, false); guide.plans(); app.say("We\u2019ll remind you at " + Tv.clock(s.start), R.drawable.ic_bell, 3000); }));
        }
        if (on && tv.limits().record && tv.tapes.able(t) != null) l.add(new SidePanel.Item("Record a time", R.drawable.ic_clock, null, () -> Taping.time(app, t)));
        boolean past = false;
        for (Item v = t; v != null; v = v.next) past |= v.archive > 0;
        if (on && past && day == 0) l.add(new SidePanel.Item("Earlier programmes", R.drawable.ic_history, null, () -> { guide.requestFocus(); guide.earlier(); }));
        boolean fav = tv.db.has(tv.who(), TvDb.FAV, t.key());
        l.add(new SidePanel.Item(fav ? "Remove from favourites" : "Add to favourites", fav ? R.drawable.ic_heart_full : R.drawable.ic_heart, null, () -> { app.save(t, TvDb.FAV); if ("Favourites".equals(group)) choose(group, ""); }));
        l.add(new SidePanel.Item("Add to a list", R.drawable.ic_save, null, () -> app.pickList(t)));
        l.add(new SidePanel.Item("Watch 2 or 4 channels", R.drawable.ic_grid, null, () -> app.showMulti(t)));
        if (!guide.deep()) menuOf().add(l, t, hits != null || !sub.isEmpty() ? "" : group);
        app.openPanel(s == null ? t.name : s.title, s == null ? null : t.name, l);
    }

    @Override public void leave(boolean up) {
        if (up && guide.deep()) { date.requestFocus(); return; }
        if (up) { from = guide; seek.requestFocus(); return; }
        if (sought != null) { typing.focusFirst(); return; }
        for (int i = 0; i < groups.getChildCount(); i++) if (tag(group, sub).equals(groups.getChildAt(i).getTag())) { groups.getChildAt(i).requestFocus(); return; }
        View head = groups.findViewWithTag(group);
        (head != null ? head : groups.getChildAt(0)).requestFocus();
    }

    /** Back ends the channel in the corner, goes from the programmes to the channels, then to the groups, closes the second level, then out. */
    @Override public boolean back() {
        if (lifted != null) { Item t = lifted; lifted = null; guide.lift(null); show(t); return true; }
        if (liftedGroup != null) { liftedGroup = null; fillGroups(); return true; }
        if (filling != null) { filled(); return true; }
        if (typing != null && typing.hasFocus()) { if (!typing.back()) unsearch(); return true; }
        if (sought != null && app.chosen() == null && guide.isFocused() && !guide.deep()) { typing.focusFirst(); return true; }
        if (app.chosen() != null) {
            app.hideVideo();
            covered = true;
            back.weak(false);
            back.cast(null);
            sign.setAlpha(1);
            words.setAlpha(1);
            words.setText("");
            picture();
            guide.invalidate();
            if (guide.size() > 0) focus(guide.channel(), guide.show());
            return true;
        }
        if (wide != null && groups.hasFocus()) {
            View head = groups.findViewWithTag(wide);
            head.requestFocus();
            choose(group, "");
            shut();
            return true;
        }
        if (liveThere() && (groups.hasFocus() || fromLive && guide.isFocused() && !guide.deep() && day == 0)) { app.showLive(); return true; }
        if (date.isFocused()) { pick(0); if (guide.size() > 0) guide.requestFocus(); return true; }
        if (!guide.isFocused()) return false;
        if (day != 0) { pick(0); return true; }
        if (guide.now()) return true;
        leave(false);
        return true;
    }

    private int digits = -1;
    private final Runnable jump = this::jump;
    private void jump() {
        int n = digits;
        digits = -1;
        if (closed) return;
        if (guide.number(n)) { guide.requestFocus(); return; }
        for (Item t : tv.catalog.channels) if (t.num == n && tv.ok(t)) { choose("All channels", ""); show(t); guide.requestFocus(); return; }
        app.say("No channel " + n, R.drawable.ic_off, 2500);
    }

    @Override public boolean key(KeyEvent e) {
        if (leaving) return true;
        if (lifted != null && !guide.isFocused()) return true;
        if (typing != null && typing.hasFocus()) return typingKey(e);
        int d = e.getKeyCode() - KeyEvent.KEYCODE_0;
        if (d >= 0 && d <= 9) {
            if (e.getAction() != KeyEvent.ACTION_DOWN || e.getRepeatCount() > 0) return true;
            digits = digits < 0 ? d : (digits * 10 + d) % 100000;
            app.say("Channel " + digits, R.drawable.ic_tv, 1500);
            removeCallbacks(jump);
            postDelayed(jump, 1300);
            return true;
        }
        if ((e.getKeyCode() == KeyEvent.KEYCODE_CHANNEL_UP || e.getKeyCode() == KeyEvent.KEYCODE_CHANNEL_DOWN || e.getKeyCode() == KeyEvent.KEYCODE_MEDIA_FAST_FORWARD || e.getKeyCode() == KeyEvent.KEYCODE_MEDIA_REWIND) && guide.size() > 0 && !guide.isFocused() && !groups.hasFocus()) { if (e.getAction() == KeyEvent.ACTION_DOWN) guide.requestFocus(); return true; }
        if (date.isFocused() && (e.getKeyCode() == KeyEvent.KEYCODE_DPAD_LEFT || e.getKeyCode() == KeyEvent.KEYCODE_DPAD_RIGHT)) {
            if (e.getAction() == KeyEvent.ACTION_DOWN) pick(day + (e.getKeyCode() == KeyEvent.KEYCODE_DPAD_LEFT ? -1 : 1));
            return true;
        }
        boolean down = e.getAction() == KeyEvent.ACTION_DOWN;
        if (liftedGroup != null && e.getKeyCode() != KeyEvent.KEYCODE_BACK) { if (down) groupKey(e.getKeyCode()); return true; }
        if (e.getKeyCode() == KeyEvent.KEYCODE_DPAD_UP && (date.isFocused() || groups.getChildCount() > 0 && groups.getChildAt(0).isFocused())) { if (down && e.getRepeatCount() == 0) { from = findFocus(); seek.requestFocus(); } return true; }
        if (seek.isFocused() && e.getKeyCode() == KeyEvent.KEYCODE_DPAD_LEFT) { if (down) order.requestFocus(); return true; }
        if (order.isFocused() && e.getKeyCode() == KeyEvent.KEYCODE_DPAD_RIGHT) { if (down) seek.requestFocus(); return true; }
        if ((seek.isFocused() || order.isFocused()) && (e.getKeyCode() == KeyEvent.KEYCODE_DPAD_DOWN || e.getKeyCode() == KeyEvent.KEYCODE_DPAD_LEFT)) {
            if (down) { if (from != null && from.isAttachedToWindow() && from.isShown()) from.requestFocus(); else focusFirst(); }
            return true;
        }
        if (e.getKeyCode() == KeyEvent.KEYCODE_MENU && guide.isFocused()) { if (e.getAction() == KeyEvent.ACTION_DOWN && e.getRepeatCount() == 0) more(guide.channel(), guide.show()); return true; }
        if (e.getKeyCode() == KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE || e.getKeyCode() == KeyEvent.KEYCODE_MEDIA_PLAY) {
            if (e.getAction() != KeyEvent.ACTION_DOWN || e.getRepeatCount() > 0) return true;
            Item t = guide.isFocused() ? guide.channel() : app.chosen();
            TvDb.Show s = guide.isFocused() ? guide.show() : null;
            if (t != null && s != null && s.stop <= System.currentTimeMillis() && kept(t, s)) app.watch(Play.past(tv, t, s), 0); else if (t != null) live(t);
            return true;
        }
        if (e.getAction() == KeyEvent.ACTION_DOWN && e.getKeyCode() == KeyEvent.KEYCODE_DPAD_RIGHT && groups.hasFocus()) take(groups.getFocusedChild());
        // Down from the day, or right from the groups, always lands in the guide.
        if (e.getAction() == KeyEvent.ACTION_DOWN && guide.size() > 0 && (e.getKeyCode() == KeyEvent.KEYCODE_DPAD_DOWN && date.isFocused() || e.getKeyCode() == KeyEvent.KEYCODE_DPAD_RIGHT && groups.hasFocus())) { guide.requestFocus(); return true; }
        return false;
    }

    @Override public void focusFirst() {
        started = true;
        if (guide.size() > 0) guide.requestFocus(); else if (groups.getChildCount() > 1) groups.getChildAt(1).requestFocus();
        app.corner(this);
    }

    @Override public void again() {
        leaving = false;
        app.corner(this);
        Item now = app.chosen();
        if (now != null && !has(list(), now)) choose("All channels", "");
        show(now != null ? now : guide.channel());
        guide.plans();
        if (now != null && day == 0) guide.now();
        if (guide.size() > 0) focus(guide.channel(), guide.show());
        returns();
    }
}
