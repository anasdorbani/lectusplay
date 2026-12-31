package dev.couch.browser;

import android.graphics.Color;
import android.graphics.drawable.GradientDrawable;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.widget.FrameLayout;
import android.widget.HorizontalScrollView;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;

import androidx.annotation.NonNull;
import androidx.recyclerview.widget.LinearLayoutManager;
import androidx.recyclerview.widget.RecyclerView;

import java.util.List;

/** The rows under a title: people in rounds, trailers and extras, films with a line below, what people wrote, a few facts. */
final class Rows {
    interface On<T> { void on(T t); }
    interface Line { String of(Item t); }

    private static RecyclerView across(MainActivity app, int gap) {
        RecyclerView r = Lists.make(app, new LinearLayoutManager(app, LinearLayoutManager.HORIZONTAL, false));
        r.setPadding(app.ui.px(Ui.LEFT - gap), 0, app.ui.px(96 - gap), 0);
        return r;
    }

    // ---------------------------------------------------------------- people

    private static final int FACE = 136, WIDE = 216;

    /** Two letters of a name: "RC". */
    static String letters(String name) {
        String[] p = name.trim().split("[\\s-]+");
        return Ui.first(p[0]) + (p.length > 1 ? Ui.first(p[p.length - 1]) : "");
    }

    /** Somebody in a round, with the name and the part below. */
    private static final class Face extends LinearLayout {
        final TextView letters, name, part;
        final ImageView picture;
        Face(MainActivity app) {
            super(app);
            Ui ui = app.ui;
            setOrientation(VERTICAL);
            setGravity(Gravity.CENTER_HORIZONTAL);
            setClipChildren(false);
            Ui.press(this);
            FrameLayout ring = new FrameLayout(app), face = new FrameLayout(app);
            GradientDrawable g = ui.round(0, FACE / 2 + 8);
            g.setStroke(ui.px(4), Color.WHITE);
            g.setAlpha(0);
            ring.setBackground(g);
            face.setBackground(ui.round(0xFF241B33, FACE / 2));
            face.setClipToOutline(true);
            letters = ui.text("", 44, 700, 0xFFC9C2D6);
            letters.setGravity(Gravity.CENTER);
            face.addView(letters, new FrameLayout.LayoutParams(-1, -1));
            picture = new ImageView(app);
            picture.setScaleType(ImageView.ScaleType.CENTER_CROP);
            face.addView(picture, new FrameLayout.LayoutParams(-1, ui.px(FACE * 5 / 4)));        // a face is in the upper part of a portrait
            FrameLayout.LayoutParams in = new FrameLayout.LayoutParams(ui.px(FACE), ui.px(FACE), Gravity.CENTER);
            ring.addView(face, in);
            addView(ring, ui.lp(FACE + 16, FACE + 16, 0, 0));
            name = ui.text("", 24, 600, Ui.TEXT);
            part = ui.text("", 24, 500, Ui.SOFT);
            name.setGravity(Gravity.CENTER);
            part.setGravity(Gravity.CENTER);
            Ui.oneLine(name);
            part.setMaxLines(2);
            part.setEllipsize(android.text.TextUtils.TruncateAt.END);
            addView(name, ui.lp(WIDE - 12, -2, 0, 10));
            addView(part, ui.lp(WIDE - 24, -2, 0, 2));
            setOnFocusChangeListener((v, on) -> { g.setAlpha(on ? 255 : 0); ring.animate().scaleX(on ? 1.06f : 1).scaleY(on ? 1.06f : 1).setDuration(150).start(); });
        }
    }

    static View people(MainActivity app, List<Told.Role> l, On<Told.Role> press) {
        int gap = (WIDE - FACE) / 2;
        RecyclerView r = across(app, gap);
        r.setAdapter(new RecyclerView.Adapter<Lists.Cell>() {
            @NonNull @Override public Lists.Cell onCreateViewHolder(@NonNull ViewGroup p, int type) {
                Face f = new Face(app);
                f.setLayoutParams(new RecyclerView.LayoutParams(app.ui.px(WIDE), -1));
                return new Lists.Cell(f);
            }
            @Override public void onBindViewHolder(@NonNull Lists.Cell c, int i) {
                Face f = (Face) c.itemView;
                Told.Role x = l.get(i);
                f.letters.setText(letters(x.name));
                f.name.setText(x.name);
                f.part.setText(x.line());
                f.setContentDescription(x.name + (x.line().isEmpty() ? "" : ", " + x.line()));
                app.pics.into(f.picture, x.pic, app.ui.px(FACE * 2), b -> { });
                f.setOnClickListener(v -> press.on(x));
            }
            @Override public int getItemCount() { return l.size(); }
        });
        FrameLayout box = new FrameLayout(app);
        box.setClipChildren(false);
        box.addView(r, new FrameLayout.LayoutParams(-1, app.ui.px(256)));
        return box;
    }

    // ---------------------------------------------------------------- pictures with two lines below

    private abstract static class Tiles extends RecyclerView.Adapter<Lists.Cell> {
        final MainActivity app;
        final int w, h;
        final boolean play;
        Tiles(MainActivity app, int w, int h, boolean play) { this.app = app; this.w = w; this.h = h; this.play = play; }
        @NonNull @Override public Lists.Cell onCreateViewHolder(@NonNull ViewGroup g, int type) {
            Ui ui = app.ui;
            LinearLayout l = ui.column();
            Poster p = new Poster(app, w, h);
            l.addView(p, new LinearLayout.LayoutParams(-2, -2));
            if (play) {
                ImageView i = ui.icon(R.drawable.ic_play, Color.WHITE);
                i.setBackground(ui.round(0x99000000, 30));
                i.setPadding(ui.px(17), ui.px(17), ui.px(17), ui.px(17));
                p.addView(i, new FrameLayout.LayoutParams(ui.px(60), ui.px(60), Gravity.CENTER));
            }
            TextView a = ui.text("", 24, 600, Ui.TEXT), b = ui.text("", 24, 500, Ui.SOFT);
            Ui.oneLine(a);
            Ui.oneLine(b);
            l.addView(a, ui.lp(w, -2, Poster.GAP, 12));
            l.addView(b, ui.lp(w, -2, Poster.GAP, 3));
            l.setLayoutParams(new RecyclerView.LayoutParams(-2, -2));
            return new Lists.Cell(l);
        }
        Poster bind(Lists.Cell c, String name, String line, String pic) {
            LinearLayout l = (LinearLayout) c.itemView;
            Poster p = (Poster) l.getChildAt(0);
            p.set(name, pic, 0);
            ((TextView) l.getChildAt(1)).setText(name);
            ((TextView) l.getChildAt(2)).setText(line);
            return p;
        }
    }

    static View extras(MainActivity app, List<Told.Extra> l, String without, On<Told.Extra> press) {
        RecyclerView r = across(app, Poster.GAP);
        r.setAdapter(new Tiles(app, 350, 197, true) {
            @Override public void onBindViewHolder(@NonNull Lists.Cell c, int i) {
                Told.Extra x = l.get(i);
                bind(c, x.name, x.secs > 0 ? x.secs < 60 ? x.secs + " s" : Tv.minutes(x.secs) : "", x.pic == null ? without : x.pic).setOnClickListener(v -> press.on(x));
            }
            @Override public int getItemCount() { return l.size(); }
        });
        r.setLayoutParams(new ViewGroup.LayoutParams(-1, app.ui.px(308)));
        return box(app, r, 308);
    }

    static View films(MainActivity app, List<Item> l, int w, int h, Line line) {
        RecyclerView r = across(app, Poster.GAP);
        r.setAdapter(new Tiles(app, w, h, false) {
            @Override public void onBindViewHolder(@NonNull Lists.Cell c, int i) {
                Item t = l.get(i);
                Poster p = bind(c, t.name, line.of(t), app.tv.db.more(t.id)[0]);
                p.setOnClickListener(v -> app.openTitle(t));
                p.setOnLongClickListener(v -> { app.titleOptions(t); return true; });
                p.setTag(R.id.play, (Runnable) () -> app.playTitle(t));
            }
            @Override public int getItemCount() { return l.size(); }
        });
        return box(app, r, h + 112);
    }

    /** A row knows its height before it has anything, so nothing below it moves. */
    private static View box(MainActivity app, View r, int high) {
        FrameLayout b = new FrameLayout(app);
        b.setClipChildren(false);
        b.addView(r, new FrameLayout.LayoutParams(-1, app.ui.px(high)));
        return b;
    }

    // ---------------------------------------------------------------- words

    /** What critics said and people wrote, side by side; a press opens it whole. */
    static View wrote(MainActivity app, List<Discover.Review> l, On<Discover.Review> press) {
        Ui ui = app.ui;
        HorizontalScrollView s = ui.strip(120);
        LinearLayout row = ui.line();
        row.setGravity(Gravity.TOP);
        row.setPadding(ui.px(Ui.LEFT - 26), 0, ui.px(70), 0);
        for (Discover.Review r : l.subList(0, Math.min(8, l.size()))) {
            LinearLayout c = ui.column();
            Ui.press(c);
            c.setPadding(ui.px(26), ui.px(24), ui.px(26), ui.px(24));
            GradientDrawable g = ui.round(0, 34);
            g.setStroke(ui.px(4), Color.WHITE);
            g.setAlpha(0);
            c.setBackground(g);
            c.setOnFocusChangeListener((v, on) -> g.setAlpha(on ? 255 : 0));
            TextView what = ui.text(r.text.replaceAll("\\s*\\n+\\s*", " "), 26, 500, Ui.SOFT);
            what.setMaxLines(4);
            what.setEllipsize(android.text.TextUtils.TruncateAt.END);
            what.setLineSpacing(0, 1.25f);
            c.addView(what, ui.lp(-1, -2, 0, 0));
            LinearLayout by = ui.line();
            TextView who = ui.text(r.who, 24, 600, Ui.TEXT);
            Ui.oneLine(who);
            who.setMaxWidth(ui.px(300));
            by.addView(who);
            by.addView(ui.source(r.from, "", 28), ui.lp(-2, Ui.logo(r.from, "") == 0 ? -2 : 28, 18, 0));
            if (r.mark > 0) by.addView(ui.text(r.mark + "/10", 24, 700, Ui.TEXT), ui.lp(-2, -2, 16, 0));
            c.addView(by, ui.lp(-1, 34, 0, 18));
            c.setContentDescription(r.who + ", " + r.from);
            c.setOnClickListener(v -> press.on(r));
            row.addView(c, ui.lp(568, -2, row.getChildCount() == 0 ? 0 : 12, 8));
        }
        Ui.closeEnds(row);
        s.addView(row);
        return s;
    }

    static View facts(MainActivity app, List<String[]> l) {
        Ui ui = app.ui;
        LinearLayout row = ui.line();
        row.setGravity(Gravity.TOP);
        row.setPadding(ui.px(Ui.LEFT), ui.px(14), ui.px(96), 0);
        for (String[] f : l.subList(0, Math.min(5, l.size()))) {
            LinearLayout c = ui.column();
            c.addView(ui.text(f[0], 24, 500, Ui.DIM), ui.lp(-2, -2, 0, 0));
            TextView is = ui.text(f[1], 26, 600, Ui.TEXT);
            is.setMaxWidth(ui.px(340));
            is.setMaxLines(2);
            is.setEllipsize(android.text.TextUtils.TruncateAt.END);
            c.addView(is, ui.lp(-2, -2, 0, 6));
            row.addView(c, ui.lp(-2, -2, row.getChildCount() == 0 ? 0 : 64, 0));
        }
        return row;
    }

    /** One quiet line at the very end. A press tells who made the pictures. */
    static View from(MainActivity app, java.util.Collection<String> from, List<String> credits) {
        Ui ui = app.ui;
        TextView t = ui.pill(from.isEmpty() ? "Who made the pictures" : "Known from " + String.join(", ", from), 52, 24, 0, Ui.DIM, () -> {
            List<SidePanel.Item> l = new java.util.ArrayList<>();
            for (String c : credits) l.add(new SidePanel.Item(c, R.drawable.ic_image, null, () -> { }));
            if (l.isEmpty()) return;
            app.openPanel("Pictures", null, l);
        });
        LinearLayout row = ui.line();
        row.addView(t, ui.lp(-2, 52, Ui.LEFT - 24, 0));
        return row;
    }
}
