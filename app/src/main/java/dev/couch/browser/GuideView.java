package dev.couch.browser;

import android.annotation.SuppressLint;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.graphics.RectF;
import android.graphics.Typeface;
import android.text.TextPaint;
import android.text.TextUtils;
import android.view.KeyEvent;
import android.view.View;
import android.view.animation.DecelerateInterpolator;
import android.widget.ImageView;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;

/**
 * Channels down the side, each with what is on now. One step to the right the highlight goes into the programmes: the names draw together, the time opens along
 * the top and the programmes slide in, and back again.
 * Drawn as one view, so a thousand channels scroll as easily as ten.
 */
@SuppressLint("ViewConstructor")
final class GuideView extends View {
    interface Listener {
        void focus(Item channel, TvDb.Show show);
        void press(Item channel, TvDb.Show show);
        void more(Item channel, TvDb.Show show);
        /** Left the grid to the left, or over the top. */
        void leave(boolean up);
    }

    private static final Object NONE = new Object();
    static final long HALF = 1800000L, SPAN = 4 * HALF;
    private static final int IN = 12, GRID = 340;
    /** For the levels groups, channels, programmes, and beside the keyboard of the search: where the rows begin, how wide the names are, how high a row is, how far the programmes are open, and how bright all is. */
    private static final float[][] PLACES = {{342, 54, 480, 92, 0, 0.72f}, {10, 130, 560, 92, 0, 1}, {12, 480, 324, 84, 1, 1}, {496, 130, 520, 92, 0, 1}};
    private int level = 1;
    private float[] place = PLACES[1].clone();
    private android.animation.ValueAnimator opening;
    /** Where the highlight is drawn, on its way to the row. */
    private float glide;
    private final Map<Item, Object> lines = new HashMap<>();
    private final MainActivity app;
    private final Ui ui;
    private final Tv tv;
    private final Listener listener;
    private final TextPaint text = new TextPaint(Paint.ANTI_ALIAS_FLAG);
    private final Paint fill = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final RectF box = new RectF();
    private final Typeface medium, semi, bold;
    private List<Item> rows = new ArrayList<>();
    /** Picked up to be put somewhere else: up and down move it. */
    private Item lifted;
    /** Which ones have a tick, while a group is filled; else null. */
    private Set<String> ticks;
    /** Hidden just now: its row says so until the highlight moves on. */
    private Item away;
    void lift(Item t) { lifted = t; if (t != null) { rows = new ArrayList<>(rows); deep = false; } invalidate(); }
    void ticks(Set<String> l) { ticks = l; if (l != null && deep) names(); invalidate(); }
    void away(Item t) { away = t; invalidate(); }
    /** The channel beside the highlighted one in this list, or null. */
    Item beside(int way) { return row + way < 0 || row + way >= rows.size() ? null : rows.get(row + way); }
    List<Item> rows() { return rows; }
    private int row;
    private float top, dragFrom;
    private long from, low, cursor;
    private android.animation.ValueAnimator slide;
    private final Map<Item, List<TvDb.Show>> shows = new HashMap<>();
    private final Set<Item> asked = new HashSet<>();
    private final Map<Item, ImageView> marks = new HashMap<>();
    private Set<String> planned = new HashSet<>();
    private boolean held;
    /** True while the highlight is on a programme instead of on a channel. */
    private boolean deep;
    private final android.graphics.Path sign = new android.graphics.Path();
    /** Words as they were last cut to fit, by whose they are. */
    private static final class Cut { String all; CharSequence shown; float full, room; int size; }
    private final Map<Object, Cut> cuts = new HashMap<>();
    private final Map<Item, String> numbers = new HashMap<>();
    private final android.util.LongSparseArray<String> clocks = new android.util.LongSparseArray<>();

    GuideView(MainActivity app, Listener l) {
        super(app);
        this.app = app;
        ui = app.ui;
        tv = app.tv;
        listener = l;
        Ui.press(this);
        medium = ui.text("", 1, 500, 0).getTypeface();
        semi = ui.text("", 1, 600, 0).getTypeface();
        bold = ui.text("", 1, 700, 0).getTypeface();
        today();
        plans();
    }

    static long half(long t) { return t / HALF * HALF; }

    /** True when it had to go back to the present. */
    boolean now() {
        long t = System.currentTimeMillis();
        if (!deep && from == half(t)) return false;
        names();
        return true;
    }

    /** Back to the names of the channels, and to the present unless another day is open. */
    private void names() {
        deep = false;
        long t = System.currentTimeMillis();
        if (!today(t)) { today(); return; }
        from = half(t);
        cursor = t;
        invalidate();
        tell();
    }
    private boolean today(long t) { return t >= low && t < low + 86400000L; }
    boolean deep() { return deep; }

    /** What was on before, for channels the service keeps. */
    void earlier() {
        TvDb.Show s = at(System.currentTimeMillis());
        deep = true;
        time((s != null ? s.start : half(System.currentTimeMillis())) - 1);
    }

    void today() { deep = false; from = half(System.currentTimeMillis()); low = from - 12 * 3600000L; cursor = System.currentTimeMillis(); clear(); }

    /** Another day, at about the same time of day. */
    void day(int days) {
        if (days == 0) { today(); return; }
        java.util.Calendar c = java.util.Calendar.getInstance();
        c.add(java.util.Calendar.DAY_OF_YEAR, days);
        deep = true;                                               // another day is opened for its programmes
        low = half(Tv.midnight(c));
        from = half(c.getTimeInMillis());
        cursor = from;
        clear();
    }

    void clear() { shows.clear(); asked.clear(); cuts.clear(); clocks.clear(); invalidate(); if (isFocused()) tell(); }

    void plans() {
        planned = new HashSet<>();
        for (TvDb.Todo t : tv.db.todos()) if (t.state.equals("wait") || t.state.equals("now")) planned.add(t.key + "@" + t.start + (t.record ? "r" : "b"));
        for (Tapes.Tape t : tv.tapes.all().planned) if (!t.will.equals("skip")) plan(t);
        for (Tapes.Tape t : tv.tapes.all().done) if (t.now()) plan(t);
        invalidate();
    }
    private void plan(Tapes.Tape t) { Item c = tv.tapes.channel(t); if (c != null) planned.add(c.key() + "@" + t.start + "r"); }
    private final Runnable taped = this::plans;
    @Override protected void onAttachedToWindow() { super.onAttachedToWindow(); tv.tapes.watch(taped); plans(); }
    @Override protected void onDetachedFromWindow() { super.onDetachedFromWindow(); tv.tapes.unwatch(taped); }

    /** Goes to a channel by its number; false when it is not in this list. */
    boolean number(int n) { for (int i = 0; i < rows.size(); i++) if (rows.get(i).num == n) { move(i); return true; } return false; }

    /** The programme each channel was found for, while something is searched. */
    private Map<Item, TvDb.Show> found = new HashMap<>();
    void found(Map<Item, TvDb.Show> m) { found = m; }
    static String when(TvDb.Show s) { return Tv.day(s.start) + " " + Tv.clock(s.start); }

    void rows(List<Item> l, Item keep) {
        rows = l;
        row = 0;
        for (int i = 0; keep != null && i < l.size(); i++) if (l.get(i).contains(keep)) row = i;
        if (opening != null) opening.end();                       // it was on its way with the old list
        if (slide != null) slide.cancel();
        top = clamp(row - 2);
        glide = row;
        marks.clear();
        asked.clear();
        cuts.clear();
        numbers.clear();
        invalidate();
    }

    int size() { return rows.size(); }
    Item channel() { return rows.isEmpty() ? null : rows.get(row); }

    /** The highlighted programme; for a channel, what is on now. */
    TvDb.Show show() {
        TvDb.Show f = deep || channel() == null ? null : found.get(channel());
        return f != null && f.stop > System.currentTimeMillis() ? f : at(deep ? cursor : System.currentTimeMillis());
    }

    private TvDb.Show at(long t) {
        List<TvDb.Show> l = channel() == null ? null : shows.get(channel());
        if (l != null) for (TvDb.Show s : l) if (s.at(t)) return s;
        return null;
    }

    private void tell() { listener.focus(channel(), show()); }

    private int visible() { return Math.max(1, (int) ((getHeight() - ui.px(PLACES[level][1])) / ui.px(PLACES[level][3]))); }
    private float clamp(float t) { return Math.max(0, Math.min(t, Math.max(0, rows.size() - visible()))); }

    @Override protected void onFocusChanged(boolean on, int d, android.graphics.Rect r) { super.onFocusChanged(on, d, r); invalidate(); if (on) tell(); }

    /** What comes after the highlighted programme. */
    List<TvDb.Show> next(int n) {
        List<TvDb.Show> l = channel() == null ? null : shows.get(channel()), out = new ArrayList<>();
        TvDb.Show s = show();
        long t = s == null ? System.currentTimeMillis() : s.stop - 1;
        if (l != null) for (TvDb.Show x : l) if (x.start >= t && out.size() < n) out.add(x);
        return out;
    }

    /** Groups 0, channels 1, programmes 2: everything moves to its place there. */
    void level(int to, boolean slowly) {
        level = to;
        if (opening != null) opening.cancel();
        if (slide != null) slide.cancel();
        final float[] was = place.clone(), want = PLACES[to];
        final float t0 = top, t1 = keep(top), g0 = glide;
        if (!slowly || !isAttachedToWindow()) { place = want.clone(); top = t1; glide = row; invalidate(); return; }
        opening = android.animation.ValueAnimator.ofFloat(0, 1);
        opening.setDuration(Veil.MOVE);
        opening.setInterpolator(Veil.EASE);
        opening.addUpdateListener(a -> {
            float t = (float) a.getAnimatedValue();
            for (int i = 0; i < place.length; i++) place[i] = was[i] + (want[i] - was[i]) * t;
            top = t0 + (t1 - t0) * t;
            glide = g0 + (row - g0) * t;
            invalidate();
        });
        opening.start();
    }
    private float keep(float t) { int v = visible(); return clamp(row < t + 1 ? row - 1 : row > t + v - 2 ? row - v + 2 : t); }

    // ---------------------------------------------------------------- keys

    @Override public boolean onKeyDown(int k, KeyEvent e) {
        if (rows.isEmpty()) return super.onKeyDown(k, e);
        if (lifted != null && k != KeyEvent.KEYCODE_DPAD_CENTER && k != KeyEvent.KEYCODE_ENTER && k != KeyEvent.KEYCODE_BACK) {
            int to = row + (k == KeyEvent.KEYCODE_DPAD_UP ? -1 : k == KeyEvent.KEYCODE_DPAD_DOWN ? 1 : 0);
            if (to != row && to >= 0 && to < rows.size()) { java.util.Collections.swap(rows, row, to); move(to); }
            return true;
        }
        switch (k) {
            case KeyEvent.KEYCODE_DPAD_UP:
                if (row == 0) { if (e.getRepeatCount() == 0) listener.leave(true); return true; }
                move(row - 1);
                return true;
            case KeyEvent.KEYCODE_DPAD_DOWN: if (row < rows.size() - 1) move(row + 1); return true;
            case KeyEvent.KEYCODE_PAGE_UP:
            case KeyEvent.KEYCODE_CHANNEL_UP:
            case KeyEvent.KEYCODE_MEDIA_REWIND: move(Math.max(0, row - visible())); return true;
            case KeyEvent.KEYCODE_PAGE_DOWN:
            case KeyEvent.KEYCODE_CHANNEL_DOWN:
            case KeyEvent.KEYCODE_MEDIA_FAST_FORWARD: move(Math.min(rows.size() - 1, row + visible())); return true;
            case KeyEvent.KEYCODE_DPAD_LEFT: {
                if (!deep) { if (e.getRepeatCount() == 0) listener.leave(false); return true; }
                TvDb.Show s = show();
                long t = System.currentTimeMillis();
                if (s != null ? s.at(t) : half(cursor) == half(t)) { names(); return true; }       // time never runs back by itself: earlier() does that
                long to = s != null ? s.start - 1 : half(cursor) - 1;
                Item c = channel();
                boolean kept = false;                              // earlier programmes, where the service keeps them
                for (Item v = c; v != null; v = v.next) kept |= v.archive > 0;
                if (to < low || !kept && to < t) { names(); return true; }
                time(to);
                return true;
            }
            case KeyEvent.KEYCODE_DPAD_RIGHT: {
                if (!deep) {
                    List<TvDb.Show> l = shows.get(channel());
                    if (l == null || l.isEmpty() || ticks != null) return true;     // nothing to go into
                    TvDb.Show f = show();
                    deep = true;
                    if (f != null && f.start > System.currentTimeMillis()) { time(f.start); return true; }      // to the programme that was searched
                    if (today(System.currentTimeMillis())) cursor = System.currentTimeMillis();
                    invalidate();
                    tell();
                    return true;
                }
                TvDb.Show s = show();
                long to = s != null ? s.stop : half(cursor) + HALF;
                if (to < System.currentTimeMillis() + 5 * 86400000L) time(to);
                return true;
            }
            case KeyEvent.KEYCODE_DPAD_CENTER:
            case KeyEvent.KEYCODE_ENTER:
                if (e.getRepeatCount() == 0) { held = false; e.startTracking(); }
                return true;
        }
        return super.onKeyDown(k, e);
    }

    @Override public boolean onKeyLongPress(int k, KeyEvent e) { held = true; listener.more(channel(), show()); return true; }

    @Override public boolean onKeyUp(int k, KeyEvent e) {
        if (k == KeyEvent.KEYCODE_DPAD_CENTER || k == KeyEvent.KEYCODE_ENTER) { if (!held && e.isTracking() && !e.isCanceled() && channel() != null) listener.press(channel(), show()); return true; }
        return super.onKeyUp(k, e);
    }

    private void move(int to) {
        row = to;
        final float want = keep(top), t0 = top, g0 = glide;
        if (opening != null && opening.isRunning()) opening.end();
        if (slide != null) slide.cancel();
        slide = android.animation.ValueAnimator.ofFloat(0, 1);
        slide.setDuration(150);
        slide.setInterpolator(new DecelerateInterpolator(1.8f));
        slide.addUpdateListener(a -> { float t = (float) a.getAnimatedValue(); top = t0 + (want - t0) * t; glide = g0 + (to - g0) * t; invalidate(); });
        slide.start();
        invalidate();
        tell();
    }

    private void time(long to) {
        cursor = to;
        TvDb.Show s = show();
        long start = s == null ? half(to) : s.start;
        while (to >= from + SPAN - HALF / 2) from += HALF;
        while (Math.max(start, low) < from && from > low) from -= HALF;
        if (s != null && s.stop > from + SPAN && s.start >= from + HALF) from = Math.min(half(s.start), half(s.stop - SPAN) + HALF);
        cursor = Math.max(cursor, s == null ? low : Math.max(s.start, low));
        invalidate();
        tell();
    }

    // ---------------------------------------------------------------- programmes

    private void need(int first, int last) {
        List<Item> some = null;
        for (int i = Math.max(0, first - 4); i <= Math.min(rows.size() - 1, last + 8); i++) if (asked.add(rows.get(i))) { if (some == null) some = new ArrayList<>(); some.add(rows.get(i)); }
        if (some == null) return;
        final List<Item> l = some;
        final long a = low, b = Math.max(low + 86400000L, System.currentTimeMillis() + 5 * 86400000L);
        tv.ask(() -> { Map<Item, List<TvDb.Show>> m = new HashMap<>(); for (Item t : l) m.put(t, tv.shows(t, a, b)); return m; }, (m, why) -> {
            if (m == null || a != low) return;
            boolean mine = channel() != null && m.containsKey(channel());
            shows.putAll(m);
            invalidate();
            if (mine) tell();
        });
    }

    private Bitmap mark(Item t) {
        ImageView v = marks.get(t);
        if (v == null) {
            final ImageView made = v = new ImageView(app);
            marks.put(t, v);
            final String url = tv.db.more(t.id)[0];
            v.setTag(ui.logos.of(t.name, url));                     // what stands behind it
            app.pics.into(v, url, ui.px(60), b -> { invalidate(); ui.logos.ask(tv, t.name, url, b, c -> { made.setTag(c); invalidate(); }); });
        }
        return v.getDrawable() instanceof android.graphics.drawable.BitmapDrawable ? ((android.graphics.drawable.BitmapDrawable) v.getDrawable()).getBitmap() : null;
    }

    // ---------------------------------------------------------------- drawing

    private void words(Canvas c, Object whose, String s, float x, float mid, float room, int size, Typeface f, int color) {
        if (room < ui.px(20) || s == null || s.isEmpty()) return;
        text.setTypeface(f);
        text.setTextSize(ui.px(size));
        text.setColor(dim(color));
        Cut k = cuts.get(whose);
        if (k == null) { if (cuts.size() > 600) cuts.clear(); cuts.put(whose, k = new Cut()); }
        // The highlighted words are bolder, so a little wider.
        int look = f == medium ? size : -size;
        if (!s.equals(k.all) || k.size != look) { k.all = s; k.size = look; k.full = text.measureText(s); k.room = -1; }
        if (k.room != room) { k.room = room; k.shown = k.full <= room ? s : TextUtils.ellipsize(s, text, room, TextUtils.TruncateAt.END); }
        c.drawText(k.shown, 0, k.shown.length(), x, mid - (text.ascent() + text.descent()) / 2, text);
    }

    private final Map<TvDb.Show, String> laters = new HashMap<>();
    private String later(TvDb.Show s) { String w = laters.get(s); if (w == null) { if (laters.size() > 300) laters.clear(); laters.put(s, w = when(s) + ", " + s.title); } return w; }

    /** How much of the colours is there while things appear and go. */
    private float seen = 1;
    private int dim(int c) { float k = seen * place[5]; return k >= 1 ? c : Math.round((c >>> 24) * Math.max(0, k)) << 24 | c & 0xFFFFFF; }

    @Override public boolean hasOverlappingRendering() { return false; }

    private String clock(long t) {
        t = t / 60000 * 60000;
        String s = clocks.get(t);
        if (s == null) { if (clocks.size() > 60) clocks.clear(); clocks.put(t, s = Tv.clock(t)); }
        return s;
    }

    @Override protected void onDraw(Canvas c) {
        int w = getWidth(), gap = ui.px(8);
        float ox = ui.px(place[0]), head = ui.px(place[1]), names = ui.px(place[2]), rh = ui.px(place[3]), open = place[4];
        float side = ox + ui.px(GRID) + (1 - open) * ui.px(150), per = (w - ox - ui.px(GRID)) / SPAN;
        long now = System.currentTimeMillis();
        boolean clockIn = now >= from && now < from + SPAN;
        if (open > 0) {
            seen = open;
            float clockAt = Math.max(side, side + (now - from) * per - ui.px(30)), y = head - ui.px(29);
            for (long t = from; t < from + SPAN; t += HALF) {
                float x = side + (t - from) * per + ui.px(4);
                boolean near = clockIn && x < clockAt + ui.px(84) && x + ui.px(84) > clockAt;       // room for the clock
                if (!near) words(c, clock(t), clock(t), x, y, w, 24, semi, Ui.DIM);
            }
            if (clockIn) {
                float x = side + (now - from) * per;
                words(c, this, clock(now), clockAt, y, w, 24, bold, 0xFFFFC857);
                fill.setColor(dim(0xFFFFC857));
                c.drawRect(x - 1, head - ui.px(10), x + ui.px(3) - 1, head, fill);
            }
            seen = 1;
        }
        int first = Math.max(0, (int) top), last = Math.min(rows.size() - 1, first + (int) ((getHeight() - head) / rh) + 1);
        need(first, last);
        Item playing = app.chosen();
        boolean at = isFocused() && !deep;
        c.save();
        c.clipRect(0, head, w, getHeight());
        if (!rows.isEmpty()) {                                       // the highlight glides from channel to channel
            float y = head + (glide - top) * rh;
            box.set(ox, y, ox + names, y + rh - gap);
            fill.setColor(dim(at ? Ui.HI : playing == null || deep ? Ui.CHOSEN : Ui.GLASS));
            c.drawRoundRect(box, ui.px(18), ui.px(18), fill);
        }
        for (int i = first; i <= last; i++) {
            Item t = rows.get(i);
            float y = head + (i - top) * rh, mid = y + (rh - gap) / 2f;
            boolean mineRow = i == row && isFocused() && deep, name = i == row && at, corner = playing != null && t.contains(playing);
            // The channel that plays with sound keeps a softer colour.
            if (corner && i != row) {
                box.set(ox, y, ox + names, y + rh - gap);
                fill.setColor(dim(Ui.CHOSEN));
                c.drawRoundRect(box, ui.px(18), ui.px(18), fill);
            }
            float m = ui.px(60), in = ox + ui.px(IN);
            box.set(in, mid - m / 2, in + m, mid + m / 2);
            Bitmap b = mark(t);
            int own = Ui.alpha((Integer) marks.get(t).getTag(), 0xFF);
            fill.setColor(dim(own));
            c.drawRoundRect(box, ui.px(12), ui.px(12), fill);
            if (b != null) {
                float k = Math.min(m * 0.86f / b.getWidth(), m * 0.86f / b.getHeight()), bw = b.getWidth() * k / 2, bh = b.getHeight() * k / 2;
                box.set(in + m / 2 - bw, mid - bh, in + m / 2 + bw, mid + bh);
                fill.setFilterBitmap(true);
                fill.setColor(dim(Color.WHITE));
                c.drawBitmap(b, null, box, fill);
            } else {
                text.setTextAlign(Paint.Align.CENTER);
                words(c, marks.get(t), Ui.first(t.name), in + m / 2, mid, m, 30, bold, Ui.on(own));
                text.setTextAlign(Paint.Align.LEFT);
            }
            float nx = in + m + ui.px(18), end0 = ox + names - ui.px(18);
            List<TvDb.Show> l = shows.get(t);
            if (t == lifted) {                                       // an arrow up and one down
                float ax = end0 - ui.px(12), k = ui.px(8);
                fill.setColor(dim(name ? Ui.ON : Ui.TEXT));
                fill.setStyle(Paint.Style.STROKE);
                fill.setStrokeWidth(ui.px(4));
                fill.setStrokeCap(Paint.Cap.ROUND);
                for (int s = -1; s <= 1; s += 2) { c.drawLine(ax - k, mid + s * k, ax, mid + s * 2 * k, fill); c.drawLine(ax, mid + s * 2 * k, ax + k, mid + s * k, fill); }
                fill.setStyle(Paint.Style.FILL);
                end0 -= ui.px(38);
            } else if (ticks != null) {
                float r = ui.px(15), ax = end0 - r;
                boolean yes = ticks.contains(t.key());
                fill.setColor(dim(name ? Ui.ON : yes ? Ui.TEXT : Ui.DIM));
                fill.setStyle(Paint.Style.STROKE);
                fill.setStrokeWidth(ui.px(yes ? 4 : 2));
                fill.setStrokeCap(Paint.Cap.ROUND);
                if (yes) { c.drawLine(ax - r * 0.7f, mid, ax - r * 0.1f, mid + r * 0.6f, fill); c.drawLine(ax - r * 0.1f, mid + r * 0.6f, ax + r, mid - r * 0.7f, fill); } else c.drawCircle(ax, mid, r, fill);
                fill.setStyle(Paint.Style.FILL);
                end0 -= ui.px(44);
            } else if (name && l != null && !l.isEmpty()) {          // there is more to the right
                float ax = end0 - ui.px(6), k = ui.px(8);
                fill.setColor(dim(Ui.ON));
                fill.setStyle(Paint.Style.STROKE);
                fill.setStrokeWidth(ui.px(4));
                fill.setStrokeCap(Paint.Cap.ROUND);
                c.drawLine(ax - k / 2, mid - k, ax + k / 2, mid, fill);
                c.drawLine(ax + k / 2, mid, ax - k / 2, mid + k, fill);
                fill.setStyle(Paint.Style.FILL);
                end0 -= ui.px(26);
            }
            // Under the name: what is on now, or the number of the channel once its programmes stand beside it.
            TvDb.Show on = null;
            if (l != null) for (int k = 0; on == null && k < l.size(); k++) if (l.get(k).at(now)) on = l.get(k);
            String num = t.num > 0 ? numbers.get(t) : null;
            if (t.num > 0 && num == null) numbers.put(t, num = "" + t.num);
            TvDb.Show f = found.isEmpty() ? null : found.get(t);
            if (f != null && f.stop > now) on = f;
            boolean second = t == away || (open > 0.5f ? num != null : on != null || num != null);
            words(c, t, t.name, nx, second ? mid - ui.px(15) : mid, end0 - nx, 27, semi, name ? Ui.ON : Ui.TEXT);
            if (t == away) words(c, away, "Hidden. OK brings it back", nx, mid + ui.px(17), end0 - nx, 22, medium, name ? Ui.ON_SOFT : Ui.DIM);
            else if (second) {
                seen = Math.abs(1 - 2 * open);
                Object line = lines.get(t);
                if (line == null) { if (lines.size() > 600) lines.clear(); lines.put(t, line = new Object()); }
                words(c, open > 0.5f ? num : line, open > 0.5f || on == null ? num : on.start > now ? later(on) : on.title, nx, mid + ui.px(17), end0 - nx, 22, medium, name ? Ui.ON_SOFT : i == row || corner ? Ui.SOFT : Ui.DIM);
                seen = 1;
            }
            if (corner) playing(c, in, m, mid);
            if (open <= 0) continue;

            seen = open;
            long end = from;
            if (l != null) for (int k = 0; k < l.size(); k++) {
                TvDb.Show s = l.get(k);
                if (s.stop <= from || s.start >= from + SPAN) continue;
                if (s.start > end) block(c, t, null, end, s.start, y, rh - gap, per, side, now, mineRow);
                block(c, t, s, s.start, s.stop, y, rh - gap, per, side, now, mineRow);
                end = s.stop;
            }
            if (end < from + SPAN) block(c, t, null, end, from + SPAN, y, rh - gap, per, side, now, mineRow);
            if (clockIn && y + rh - gap > head) { float x = side + (now - from) * per; fill.setColor(dim(0xFFFFC857)); c.drawRect(x - 1, y + rh - gap, x + ui.px(3) - 1, y + rh, fill); }
            seen = 1;
        }
        c.restore();
    }

    /** A white line round the logo and a small play sign: this one is in the corner, with sound. */
    private void playing(Canvas c, float in, float m, float mid) {
        float line = ui.px(4), r = ui.px(13), x = in + m - r + ui.px(5), y = mid + m / 2 - r + ui.px(4);
        box.set(in + line / 2, mid - m / 2 + line / 2, in + m - line / 2, mid + m / 2 - line / 2);
        fill.setColor(dim(Color.WHITE));
        fill.setStyle(Paint.Style.STROKE);
        fill.setStrokeWidth(line);
        c.drawRoundRect(box, ui.px(11), ui.px(11), fill);
        fill.setStyle(Paint.Style.FILL);
        c.drawCircle(x, y, r, fill);
        fill.setColor(dim(Ui.INK));
        sign.rewind();
        sign.moveTo(x - r * 0.32f, y - r * 0.5f);
        sign.lineTo(x + r * 0.56f, y);
        sign.lineTo(x - r * 0.32f, y + r * 0.5f);
        sign.close();
        c.drawPath(sign, fill);
    }

    private void block(Canvas c, Item t, TvDb.Show s, long a, long b, float y, float h, float per, float side, long now, boolean mineRow) {
        float x1 = side + (Math.max(a, from) - from) * per, x2 = side + (Math.min(b, from + SPAN) - from) * per - ui.px(6);
        if (x2 - x1 < 2) return;
        boolean on = mineRow && cursor >= a && cursor < b, live = now >= a && now < b;
        fill.setColor(dim(on ? Ui.HI : live ? Ui.GLASS : Ui.FAINT));
        box.set(x1, y, x2, y + h);
        c.drawRoundRect(box, ui.px(12), ui.px(12), fill);
        float x = x1 + ui.px(20), mid = y + h / 2;
        int color = on ? Ui.ON : b <= now && t.archive == 0 ? Ui.DIM : Ui.TEXT;
        if (s != null) {
            String k = planned.isEmpty() ? "" : t.key() + "@" + s.start;
            if (planned.contains(k + "r")) { fill.setColor(dim(0xFFE5533D)); c.drawCircle(x + ui.px(8), mid, ui.px(9), fill); x += ui.px(30); }
            else if (planned.contains(k + "b")) { fill.setColor(dim(0xFFFFC857)); c.drawCircle(x + ui.px(8), mid, ui.px(9), fill); x += ui.px(30); }
            else if (b <= now && t.archive > 0 && x2 - x1 > ui.px(110)) { words(c, "\u21ba", "\u21ba", x, mid, ui.px(40), 26, semi, color); x += ui.px(34); }
        }
        words(c, s == null ? NONE : s, s == null ? shows.get(t) == null ? "" : "No programme details" : s.title, x, mid, x2 - x - ui.px(12), 26, on ? semi : medium, s == null && !on ? Ui.DIM : color);
    }
}
