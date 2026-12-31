package dev.couch.browser;

import android.annotation.SuppressLint;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Outline;
import android.graphics.Paint;
import android.graphics.Rect;
import android.view.View;
import android.view.ViewOutlineProvider;

import org.json.JSONObject;

import java.util.Iterator;
import java.util.LinkedHashMap;
import java.util.Map;

/** The small pictures along a film, as the server made them: many on one sheet, one for every few seconds. */
final class Sheets {
    final int width, height, across, down, count;
    final long every;
    private final String front, back;

    private Sheets(int width, int height, int across, int down, int count, long every, String front, String back) {
        this.width = width; this.height = height; this.across = across; this.down = down; this.count = count; this.every = every; this.front = front; this.back = back;
    }

    /** What an item says of this very file, or null. */
    static Sheets of(TvDb.Service s, String id, String source, JSONObject item) {
        JSONObject all = item == null ? null : item.optJSONObject("Trickplay"), sizes = null;
        if (all == null) return null;
        for (Iterator<String> i = all.keys(); i.hasNext(); ) { String k = i.next(); if (bare(k).equals(bare(source))) sizes = all.optJSONObject(k); }
        JSONObject best = null;
        if (sizes != null) for (Iterator<String> i = sizes.keys(); i.hasNext(); ) {
            JSONObject t = sizes.optJSONObject(i.next());
            if (t != null && t.optInt("Width") > 0 && (best == null || Math.abs(t.optInt("Width") - 320) < Math.abs(best.optInt("Width") - 320))) best = t;
        }
        if (best == null) return null;
        int w = best.optInt("Width"), h = best.optInt("Height"), across = best.optInt("TileWidth"), down = best.optInt("TileHeight"), n = best.optInt("ThumbnailCount");
        long every = best.optLong("Interval");
        if (h <= 0 || across < 1 || across > 100 || down < 1 || down > 100 || n < 1 || n > 100000 || every <= 0 || (long) w * across > 20000 || (long) h * down > 20000) return null;
        return new Sheets(w, h, across, down, n, every, Jellyfin.base(s) + "/Videos/" + id + "/Trickplay/" + w + "/", ".jpg?mediaSourceId=" + Http.enc(source));
    }
    private static String bare(String id) { return id.replace("-", "").toLowerCase(java.util.Locale.ROOT); }

    int picture(long ms) { return (int) Math.max(0, Math.min(count - 1, ms / every)); }
    int sheet(long ms) { return picture(ms) / (across * down); }
    int last() { return (count - 1) / (across * down); }
    String url(TvDb.Service s, int n) { return HomeFilms.by(s, front + n + back); }

    /** The picture of one moment. It holds two sheets at most: the one it shows and the one that comes next. */
    @SuppressLint("ViewConstructor")
    static final class Window extends View {
        private static final int WIDE = 480, HIGH = 270, MOST = 6000000;
        private final MainActivity app;
        private final Paint paint = new Paint(Paint.FILTER_BITMAP_FLAG);
        private final Rect from = new Rect(), to = new Rect();
        private final Map<Integer, Bitmap> held = new LinkedHashMap<>();
        private Sheets sheets;
        private TvDb.Service service;
        private long at;
        private int loading = -1, next = -1, failed = -1;
        private long failedAt;

        Window(MainActivity app) {
            super(app);
            this.app = app;
            setOutlineProvider(new ViewOutlineProvider() { @Override public void getOutline(View v, Outline o) { o.setRoundRect(0, 0, v.getWidth(), v.getHeight(), app.ui.px(17)); } });
            setClipToOutline(true);
        }

        /** The film it is for; null lets everything go. */
        void use(Sheets s, TvDb.Service of) {
            if (s == sheets) return;
            sheets = s; service = of;
            held.clear();
            loading = next = failed = -1;
            requestLayout();
        }
        Sheets sheets() { return sheets; }

        /** Before anybody asks, so that the first move has its picture. */
        void ahead(long ms) { if (sheets != null && held.isEmpty()) load(sheets.sheet(ms)); }

        void show(long ms) {
            if (sheets == null) return;
            boolean on = ms >= at;
            at = ms;
            int n = sheets.sheet(ms);
            next = Math.max(0, Math.min(sheets.last(), n + (on ? 1 : -1)));
            load(held.containsKey(n) ? next : n);
            invalidate();
        }
        boolean ready() { return sheets != null && held.containsKey(sheets.sheet(at)); }

        private void load(int n) {
            if (loading >= 0 || held.containsKey(n) || n == failed && android.os.SystemClock.uptimeMillis() - failedAt < 20000) return;
            final Sheets mine = sheets;
            loading = n;
            int wide = mine.width * mine.across;
            final int most = (long) wide * mine.height * mine.down > MOST ? wide / 2 : wide;
            app.tv.ask(() -> app.pics.now(mine.url(service, n), most), (b, why) -> {
                if (sheets != mine) return;
                loading = -1;
                if (b == null) { failed = n; failedAt = android.os.SystemClock.uptimeMillis(); }
                else {
                    int now = mine.sheet(at);
                    for (Iterator<Integer> i = held.keySet().iterator(); held.size() > 1 && i.hasNext(); ) if (i.next() != now) i.remove();
                    while (held.size() > 1) held.remove(held.keySet().iterator().next());
                    held.put(n, b);
                    invalidate();
                }
                if (isShown()) load(held.containsKey(mine.sheet(at)) ? next : mine.sheet(at));
            });
        }

        @Override protected void onMeasure(int w, int h) {
            float f = sheets == null ? 0 : Math.min(WIDE / (float) sheets.width, HIGH / (float) sheets.height);
            setMeasuredDimension(app.ui.px(f == 0 ? 0 : Math.round(sheets.width * f)), app.ui.px(f == 0 ? 0 : Math.round(sheets.height * f)));
        }

        @Override protected void onDraw(Canvas c) {
            paint.setColor(Ui.RAISED);
            c.drawRect(0, 0, getWidth(), getHeight(), paint);          // only this window, as nothing around it cuts it off
            Bitmap b = sheets == null ? null : held.get(sheets.sheet(at));
            if (b == null) return;
            int n = sheets.picture(at) % (sheets.across * sheets.down), x = n % sheets.across, y = n / sheets.across;
            // A sheet may be stored smaller than it says, and the last one may have fewer rows.
            float s = b.getWidth() / (float) (sheets.width * sheets.across);
            from.set(Math.round(x * sheets.width * s), Math.round(y * sheets.height * s), Math.round((x + 1) * sheets.width * s), Math.round((y + 1) * sheets.height * s));
            if (from.bottom > b.getHeight() + 2) return;
            to.set(0, 0, getWidth(), getHeight());
            c.drawBitmap(b, from, to, paint);
        }
    }
}
