package dev.couch.browser;

import android.annotation.SuppressLint;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.view.Gravity;
import android.view.KeyEvent;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.TextView;

import java.util.ArrayList;
import java.util.List;

/**
 * How good the episodes are: one row for each season, one dot for each episode, the better the larger and brighter. All from one place and on a fixed scale.
 * One view draws them all; the highlight goes from dot to dot. Where they are too small for that, it goes from season to season.
 */
@SuppressLint("ViewConstructor")
final class Dots extends View {
    interface On { void on(int season, int number); }
    static final String FROM = "TVmaze";
    private static final int LABEL = 176, WIDE = 800, MOST = 14;
    private final Ui ui;
    private final List<Seasons.Season> rows;
    private final int slot, high;
    /** Too small to go to one by one. */
    final boolean tight;
    /** The highlight; -1 is the name of the season. */
    private int row, at;
    private final Paint p = new Paint(Paint.ANTI_ALIAS_FLAG), words = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final TextView say;
    private final android.widget.ImageView still;
    private final LinearLayout card, marks;
    private final MainActivity app;
    private final Seasons.Episode best;

    /** The row, or null when too few episodes have a mark to say anything. */
    static View make(MainActivity app, List<Seasons.Season> all, On press) {
        int n = 0;
        List<Seasons.Season> l = new ArrayList<>();
        for (Seasons.Season s : all) if (!s.episodes.isEmpty()) l.add(0, s);
        if (l.size() > MOST) l = l.subList(0, MOST);
        for (Seasons.Season s : l) for (Seasons.Episode e : s.episodes) if (Mark.at(e.marks, FROM) != null) n++;
        if (n < 3) return null;
        Dots d = new Dots(app, l, press);
        LinearLayout r = app.ui.line();
        r.setGravity(Gravity.TOP);
        r.addView(d, app.ui.lp(LABEL + WIDE + 40, d.high * d.rows.size(), Ui.LEFT - 20, 12));
        r.addView(d.card, app.ui.lp(-2, -2, 34, 4));
        return r;
    }

    private Dots(MainActivity app, List<Seasons.Season> rows, On press) {
        super(app);
        this.app = app;
        this.rows = rows;
        ui = app.ui;
        int most = 1;
        Seasons.Episode top = null;
        for (Seasons.Season s : rows) { most = Math.max(most, s.episodes.size()); for (Seasons.Episode e : s.episodes) if (ten(e) > (top == null ? 0 : ten(top))) top = e; }
        best = top;
        slot = Math.min(80, WIDE / most);
        tight = slot < 44;
        high = rows.size() > 6 || tight ? 46 : 80;
        TextView t = ui.text("", 27, 600, Ui.SOFT);
        words.setTypeface(t.getTypeface());
        words.setTextSize(t.getTextSize());
        card = ui.line();
        card.setGravity(Gravity.CENTER_VERTICAL);
        still = new android.widget.ImageView(app);
        still.setScaleType(android.widget.ImageView.ScaleType.CENTER_CROP);
        still.setBackground(ui.round(Ui.RAISED, 16));
        still.setClipToOutline(true);
        still.setCropToPadding(true);
        card.addView(still, ui.lp(360, 203, 0, 0));
        LinearLayout c = ui.column();
        say = ui.text("", 24, 600, Ui.TEXT);
        say.setLineSpacing(0, 1.2f);
        say.setMaxLines(5);
        c.addView(say, ui.lp(300, -2, 0, 0));
        marks = ui.line();
        c.addView(marks, ui.lp(-2, 34, 0, 10));
        card.addView(c, ui.lp(-2, -2, 30, 0));
        Ui.press(this);
        setOnClickListener(v -> { Seasons.Season s = rows.get(row); press.on(s.number, tight || at < 0 ? 0 : s.episodes.get(at).number); });
        setOnFocusChangeListener((v, on) -> { invalidate(); tell(); });
        for (int i = 0; best != null && i < rows.size(); i++) if (rows.get(i).episodes.contains(best)) { row = i; at = tight ? -1 : rows.get(i).episodes.indexOf(best); }
        tell();
    }

    private static float ten(Seasons.Episode e) { Mark m = Mark.at(e.marks, FROM); return m == null ? 0 : m.ten(); }

    @Override public boolean onKeyDown(int k, KeyEvent e) {
        int r = row, c = at;
        if (k == KeyEvent.KEYCODE_DPAD_UP) r--;
        else if (k == KeyEvent.KEYCODE_DPAD_DOWN) r++;
        else if (k == KeyEvent.KEYCODE_DPAD_LEFT && !tight) c--;
        else if (k == KeyEvent.KEYCODE_DPAD_RIGHT && !tight) c++;
        else return super.onKeyDown(k, e);
        if (r < 0 || r >= rows.size() || c < -1) return super.onKeyDown(k, e);
        row = r;
        at = Math.min(c, rows.get(r).episodes.size() - 1);
        invalidate();
        tell();
        return true;
    }

    /** What stands beside them: the highlighted episode, else the best one. */
    private void tell() {
        Seasons.Episode e = isFocused() && at >= 0 ? rows.get(row).episodes.get(at) : best;
        setContentDescription(isFocused() && at < 0 ? "Season " + rows.get(row).number : "Season " + e.season + ", episode " + e.number + (ten(e) > 0 ? ", " + Mark.at(e.marks, FROM).mark : e.out() ? "" : ", not shown yet"));
        android.text.SpannableStringBuilder b = new android.text.SpannableStringBuilder(e == best ? "The best so far\n" : "");
        b.setSpan(new android.text.style.ForegroundColorSpan(Ui.LINE), 0, b.length(), 0);
        int from = b.length();
        b.append(e.number + ". ").append(e.name.isEmpty() ? "Episode " + e.number : e.name);
        b.setSpan(new android.text.style.RelativeSizeSpan(1.3f), from, b.length(), 0);
        b.append("\nSeason ").append("" + e.season).append(e.out() ? e.minutes > 0 ? ", " + e.minutes + " min" : "" : ", on " + Tv.day(e.date));
        say.setText(b);
        java.util.Map<String, String> m = new java.util.HashMap<>();
        Mark x = Mark.at(e.marks, FROM);
        if (x != null) m.put(FROM, x.mark);
        ui.marks(marks, m, 1, 30);
        removeCallbacks(picture);
        postDelayed(picture, isFocused() ? 150 : 0);                // not for every dot on the way
        showing = e;
    }
    private Seasons.Episode showing;
    private final Runnable picture = this::picture;
    private void picture() { app.pics.into(still, showing.still, ui.px(400), b -> { }); }

    @Override protected void onDraw(Canvas c) {
        float mid = ui.px(high) / 2f, left = ui.px(20);
        for (int r = 0; r < rows.size(); r++, mid += ui.px(high)) {
            Seasons.Season s = rows.get(r);
            boolean on = isFocused() && r == row && at < 0;
            if (on) { p.setStyle(Paint.Style.FILL); p.setColor(Ui.HI); c.drawRoundRect(0, mid - ui.px(22), tight ? getWidth() : ui.px(LABEL - 16), mid + ui.px(22), ui.px(22), ui.px(22), p); }
            words.setColor(on ? Ui.ON : Ui.SOFT);
            c.drawText("Season " + s.number, left, mid - (words.ascent() + words.descent()) / 2, words);
            for (int i = 0; i < s.episodes.size(); i++) {
                Seasons.Episode e = s.episodes.get(i);
                float x = left + ui.px(LABEL + slot / 2f + i * slot), q = (float) Math.pow(Math.max(0, Math.min(1, (ten(e) - 6) / 3.2f)), 1.7), big = Math.min(36, slot * 0.72f), z = ten(e) > 0 ? 10 + (big - 10) * q : 10;
                p.setStyle(e.out() ? Paint.Style.FILL : Paint.Style.STROKE);
                p.setStrokeWidth(ui.px(2.5f));
                p.setColor(ten(e) == 0 ? 0xFF6F687C : on ? Ui.ON : Ui.mix(Ui.mix(Ui.INK, Ui.LINE, 0.55f), Ui.mix(Ui.LINE, Color.WHITE, 0.45f), q));
                c.drawCircle(x, mid, ui.px(z) / 2f, p);
                if (isFocused() && r == row && i == at) { p.setStyle(Paint.Style.STROKE); p.setStrokeWidth(ui.px(4)); p.setColor(Color.WHITE); c.drawCircle(x, mid, ui.px(z) / 2f + ui.px(8), p); }
            }
        }
    }
}
