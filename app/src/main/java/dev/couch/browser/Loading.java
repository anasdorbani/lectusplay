package dev.couch.browser;

import android.annotation.SuppressLint;
import android.content.Context;
import android.content.res.ColorStateList;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.view.View;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;

import java.util.List;

/** What shows how far loading is: a ring in the menu, a line along the top of the screen, and a card with every step. */
@SuppressLint("ViewConstructor")
final class Loading {
    static final int GOOD = 0xFF5FD38D, WARN = 0xFFFFC857;

    /** What the search in the menu looks through: everything, but for the pages without a search of their own. */
    static String scope(String screen) {
        if (screen == null) return null;
        switch (screen) { case "History": return screen; case "Websites": return "Web"; default: return null; }
    }

    private static String text(TextView t) { return t.getText().toString(); }
    static void set(TextView t, String s) { if (!text(t).equals(s)) t.setText(s); }

    /** Looks again a few times a second, only while on screen. */
    static void every(View v, Runnable r) {
        Runnable again = new Runnable() { @Override public void run() { r.run(); v.postDelayed(this, 300); } };
        v.addOnAttachStateChangeListener(new View.OnAttachStateChangeListener() {
            @Override public void onViewAttachedToWindow(View x) { v.removeCallbacks(again); v.post(again); }
            @Override public void onViewDetachedFromWindow(View x) { v.removeCallbacks(again); }
        });
        if (v.isAttachedToWindow()) v.postDelayed(again, 300);
        r.run();
    }

    private static final int BUSY = 0xFFFF9F43, BAD = 0xFFFF5C5C;

    /** A dot for each address of a service: orange while it is asked, green when it works, red when it does not. */
    static final class Dots extends View {
        private final Paint p = new Paint(Paint.ANTI_ALIAS_FLAG);
        private final TvDb.Service s;
        private final List<String> all;
        private String was = "";

        Dots(Context c, TvDb.Service s, List<String> all) {
            super(c);
            this.s = s;
            this.all = all;
            every(this, () -> { StringBuilder b = new StringBuilder(); for (String a : all) { Ways.Mark m = Ways.mark(s, a); b.append(m == null ? -1 : m.state); } if (!was.contentEquals(b)) { was = b.toString(); invalidate(); } });
        }

        @Override protected void onDraw(Canvas c) {
            float h = getHeight(), x = 0;
            boolean busy = false;
            for (String a : all) {
                Ways.Mark m = Ways.mark(s, a);
                int state = m == null ? -1 : m.state;
                p.setColor(state == Ways.WORKS ? GOOD : state == Ways.FAILED ? BAD : state == Ways.ASKED ? BUSY : 0x59FFFFFF);
                if (state == Ways.ASKED) { busy = true; p.setAlpha(205 + (int) (50 * Math.sin(System.currentTimeMillis() % 1200 / 1200f * 2 * Math.PI))); }
                c.drawCircle(x + h / 2, h / 2, h / 2, p);
                x += h * 1.5f;
            }
            if (busy) postInvalidateDelayed(50);
        }
    }

    /** Every address with its dot, while a login is tried. */
    static final class Addresses extends LinearLayout {
        Addresses(MainActivity app, TvDb.Service s) {
            super(app);
            Ui ui = app.ui;
            setOrientation(VERTICAL);
            List<String> all = Ways.all(s);
            addView(ui.title("Addresses", 38));
            int high = Math.max(30, Math.min(54, 880 / all.size())), size = high < 40 ? 22 : 26;      // all of them fit
            TextView[] right = new TextView[all.size()];
            for (int i = 0; i < right.length; i++) {
                LinearLayout l = ui.line();
                l.addView(new Dots(app, s, all.subList(i, i + 1)), ui.lp(18, 18, 0, 0));
                TextView name = ui.text(Ways.name(all.get(i)), size, 600, Ui.TEXT);
                Ui.oneLine(name);
                LayoutParams p = new LayoutParams(0, -2, 1);
                p.leftMargin = ui.px(18);
                p.rightMargin = ui.px(14);
                l.addView(name, p);
                l.addView(right[i] = ui.text("", size - 2, 500, Ui.SOFT));
                addView(l, ui.lp(-1, high, 0, i == 0 ? 18 : 0));
            }
            every(this, () -> { for (int i = 0; i < right.length; i++) { Ways.Mark m = Ways.mark(s, all.get(i)); set(right[i], m == null ? "" : m.words); } });
        }
    }

    /** A line that fills up, with one piece for each step. */
    static final class Bar extends View {
        private final Tv tv;
        private final Paint p = new Paint(Paint.ANTI_ALIAS_FLAG);
        private final boolean top;
        private Status s;

        Bar(Context c, Tv tv, boolean top) {
            super(c);
            this.tv = tv;
            this.top = top;
            every(this, () -> {
                Status n = tv.status;
                boolean draw = n != null && (!n.over || s != null && !s.over);
                s = n;
                if (top) setVisibility(n != null && !n.over ? VISIBLE : INVISIBLE);
                if (draw) invalidate();
            });
        }

        @Override protected void onDraw(Canvas c) {
            if (s == null) return;
            float w = getWidth(), h = getHeight(), gap = top ? 0 : h * 0.6f, r = top ? 0 : h / 2, x = 0, room = w - gap * (s.steps.length - 1);
            for (Status.Step t : s.steps) {
                float e = x + room * t.share / 100, part = s.part(t);
                p.setColor(0x2EFFFFFF);
                c.drawRoundRect(x, 0, e, h, r, r, p);
                p.setColor(t.state == Status.FAIL ? WARN : t.state == Status.RUN ? Ui.LINE : GOOD);
                if (part > 0) c.drawRoundRect(x, 0, x + (e - x) * part, h, r, r, p);
                if (t.state == Status.RUN && part < 0) {            // nobody knows how much is left: something moves along it
                    float at = System.currentTimeMillis() % 1100 / 1100f, wide = (e - x) * 0.4f, from = x - wide + (e - x + wide) * at;
                    p.setColor(Ui.LINE);
                    c.drawRoundRect(Math.max(x, from), 0, Math.min(e, from + wide), h, r, r, p);
                    postInvalidateDelayed(33);
                }
                x = e + gap;
            }
            if (s.now == null && !s.over) postInvalidateDelayed(33);
        }
    }

    /** In the menu on every screen: a ring that fills up, a tick when all is there, or a warning. */
    static final class Ring extends View {
        private final Tv tv;
        private final Ui ui;
        private final Paint p = new Paint(Paint.ANTI_ALIAS_FLAG);
        private final android.graphics.RectF box = new android.graphics.RectF();
        private final android.graphics.drawable.Drawable tick, alert, halt;
        private boolean lit, run, halted;
        private String wrong;
        private float share;
        /** What to say beside it, and under it while it fills. */
        String words = "", part = "", about = "";
        Runnable told;

        Ring(MainActivity app) {
            super(app);
            tv = app.tv;
            ui = app.ui;
            tick = app.getDrawable(R.drawable.ic_done).mutate();
            alert = app.getDrawable(R.drawable.ic_alert).mutate();
            halt = app.getDrawable(R.drawable.ic_stop).mutate();
            p.setStyle(Paint.Style.STROKE);
            p.setStrokeCap(Paint.Cap.ROUND);
        }

        boolean shown() { return !tv.services.isEmpty() || tv.status != null && (run || wrong != null); }
        void lit(boolean on) { lit = on; invalidate(); }

        void look() {
            Status s = tv.status;
            run = s != null && !s.over || s == null && !tv.ready;
            wrong = s == null || run ? null : s.wrong();
            halted = s != null && s.over && s.stopped;
            share = s == null ? 0 : s.all();
            boolean fresh = s != null && s.over && System.currentTimeMillis() - s.ended < 12000;
            words = run ? s == null ? "Loading" : s.words() : wrong != null ? "Problem" : halted ? "Stopped" : fresh ? "Loaded" : "Up to date";
            part = run && s != null ? Math.round(share * 100) + "%" : "";
            about = run ? "Loading, " + words : wrong != null ? "Problem: " + wrong : halted ? "The update was stopped" : "Everything is loaded";
            if (told != null) told.run();
            setAlpha(run || wrong != null || fresh || lit ? 1 : 0.62f);
            invalidate();
        }

        @Override protected void onDraw(Canvas c) {
            int w = getWidth(), ink = lit ? Ui.ON : Ui.TEXT;
            if (!run) {
                android.graphics.drawable.Drawable d = wrong != null ? alert : halted ? halt : tick;
                d.setTint(lit ? Ui.ON : wrong != null ? WARN : Ui.SOFT);
                d.setBounds(0, 0, w, w);
                d.draw(c);
                return;
            }
            float line = ui.px(4);
            p.setStrokeWidth(line);
            box.set(line, line, w - line, w - line);
            p.setColor(ink & 0xFFFFFF | 0x40000000);
            c.drawOval(box, p);
            p.setColor(lit ? ink : Ui.LINE);
            // It turns, so that it never looks stuck, and gets longer as more is there.
            c.drawArc(box, -90 + System.currentTimeMillis() % 1400 * 360f / 1400, Math.max(40, 330 * share), false, p);
            postInvalidateDelayed(40);
        }
    }

    /** Every step with its number, for the sign-in screen and settings. */
    static final class Card extends LinearLayout {
        Card(MainActivity app) {
            super(app);
            Ui ui = app.ui;
            Tv tv = app.tv;
            setOrientation(VERTICAL);
            Status s = tv.status;
            LinearLayout head = ui.line();
            TextView title = ui.text("", 34, 700, Ui.TEXT), all = ui.text("", 34, 700, Ui.TEXT);
            head.addView(title, new LayoutParams(0, -2, 1));
            head.addView(all);
            addView(head, ui.lp(-1, -2, 0, 0));
            addView(new Bar(app, tv, false), ui.lp(-1, 12, 0, 20));
            LinearLayout tell = ui.line();
            TextView live = ui.text("", 26, 600, Ui.SOFT), time = ui.text("", 26, 600, Ui.DIM);
            Ui.oneLine(live);
            tell.addView(live, new LayoutParams(0, -2, 1));
            tell.addView(time);
            addView(tell, ui.lp(-1, -2, 0, 16));
            TextView why = ui.text("", 26, 600, WARN);
            why.setLineSpacing(0, 1.2f);
            addView(why, ui.lp(-1, -2, 0, 16));
            TextView[] right = new TextView[s.steps.length];
            ImageView[] icons = new ImageView[s.steps.length];
            for (int i = 0; i < right.length; i++) {
                LinearLayout l = ui.line();
                l.addView(icons[i] = ui.icon(s.steps[i].icon, Ui.SOFT), ui.lp(30, 30, 0, 0));
                l.addView(ui.text(s.steps[i].name, 28, 600, Ui.TEXT), new LayoutParams(0, -2, 1));
                ((LayoutParams) l.getChildAt(1).getLayoutParams()).leftMargin = ui.px(20);
                l.addView(right[i] = ui.text("", 28, 600, Ui.SOFT));
                addView(l, ui.lp(-1, 52, 0, i == 0 ? 8 : 0));
            }
            every(this, () -> {
                String wrong = s.over ? s.wrong() : null;
                set(title, !s.over ? "Loading " + s.service : s.trouble != null ? "Could not load " + s.service : s.stopped ? "Update of " + s.service + " stopped" : wrong != null ? s.service + " is loaded, with a problem" : s.service + " is loaded");
                set(all, s.over && (s.trouble != null || s.stopped) ? "" : Math.round(s.all() * 100) + "%");
                set(why, wrong == null ? "" : wrong);
                Ui.gone(why, wrong == null);
                Ui.gone(live, s.over);
                Ui.gone(tell, s.over);
                set(live, s.live());
                set(time, s.clock());
                for (int i = 0; i < right.length; i++) {
                    int st = s.steps[i].state;
                    set(right[i], s.detail(s.steps[i]));
                    int tone = st == Status.DONE ? GOOD : st == Status.FAIL ? WARN : st == Status.RUN ? Ui.TEXT : Ui.DIM;
                    right[i].setTextColor(tone);
                    icons[i].setImageTintList(ColorStateList.valueOf(tone));
                }
            });
        }
    }
}
