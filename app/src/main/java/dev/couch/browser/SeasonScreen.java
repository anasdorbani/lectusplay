package dev.couch.browser;

import android.annotation.SuppressLint;
import android.graphics.drawable.GradientDrawable;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.widget.FrameLayout;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;

import androidx.annotation.NonNull;
import androidx.recyclerview.widget.RecyclerView;

import java.util.List;

/** One season: what it is at the left, its episodes with their marks at the right. OK plays, holding OK opens the page of an episode. */
@SuppressLint("ViewConstructor")
final class SeasonScreen extends Page {
    private final Episodes of;
    private final int number;
    private final RecyclerView list;
    private final Rows rows = new Rows();
    private final LinearLayout left, order, logo;
    private final ImageView poster;
    private List<Integer> here;
    private Seasons.Season told;
    /** The one place all marks in the list are from, and the best episode by it. */
    private String source = "";
    private Seasons.Episode best;

    SeasonScreen(MainActivity app, Episodes of, int number) {
        super(app, "Shows");
        this.of = of;
        this.number = number;
        here = of.of(number);
        backdrop(false);
        back.plain = true;                                          // its poster stands at the left
        clock.setVisibility(GONE);                                  // the logo of the marks stands there
        String pic = tv.db.more(of.show.id)[0];
        poster = new ImageView(app);
        poster.setScaleType(ImageView.ScaleType.CENTER_CROP);
        poster.setBackground(ui.round(Ui.RAISED, 18));
        poster.setClipToOutline(true);
        poster.setCropToPadding(true);
        addView(poster, ui.at(Ui.LEFT, 100, 250, 375));
        left = ui.column();
        addView(left, ui.at(Ui.LEFT, 500, 560, -2));
        order = ui.tool("", R.drawable.ic_order, 60, Ui.GLASS, this::turn);
        addView(order, ui.at(790, 66, -2, 60));
        menu(order);
        logo = ui.line();
        LayoutParams p = ui.at(0, 80, -2, 34);
        p.gravity = Gravity.END;
        p.rightMargin = ui.px(116);
        addView(logo, p);
        list = Lists.column(app);
        list.setPadding(0, 0, 0, ui.px(60));
        list.setAdapter(rows);
        addView(list, ui.at(764, 146, 1066, -1));
        show(pic);
        behind(pic, of.show.name);
        ground(ui.tone(of.show.name, pic));
        words();
        Lists.focus(list, first());
        if (app.discover.on()) tv.outside(() -> app.discover.seasons.season(of.show.name, of.show.year, number), (s, why) -> {
            if (closed || s == null) return;
            told = s;
            if (!s.picture.isEmpty()) show(s.picture);
            pick();
            words();
            rows.notifyItemRangeChanged(0, here.size(), "");
        });
    }

    private void show(String pic) { app.pics.into(poster, pic, ui.px(500), b -> { }); }

    /** Which place has a mark for most of them. */
    private void pick() {
        int most = 0;
        source = "";
        for (String from : new String[]{"TVmaze", "IMDb", "TMDB", "Trakt"}) {
            int n = 0;
            for (int i : here) { Seasons.Episode x = known(i); if (x != null && Mark.at(x.marks, from) != null) n++; }
            if (n > most) { most = n; source = from; }
        }
        best = null;
        float top = 0;
        for (int i : here) { Seasons.Episode x = known(i); Mark m = x == null ? null : Mark.at(x.marks, source); if (m != null && m.ten() > top) { top = m.ten(); best = x; } }
        if (most < 3) best = null;
        logo.removeAllViews();
        if (most > 0) logo.addView(ui.source(source, "", 30));
    }
    private Seasons.Episode known(int n) { return told == null ? null : Episodes.told(of.all.get(n), told.episodes); }

    private void words() {
        left.removeAllViews();
        TextView show = ui.text(of.show.name, 28, 600, Ui.SOFT);
        Ui.oneLine(show);
        left.addView(show, ui.lp(-1, -2, 0, 0));
        String name = number == 0 ? "Specials" : "Season " + number;
        left.addView(ui.title(name, 72), ui.lp(-1, -2, 0, 0));
        int out = 0, all = here.size();
        if (told != null) { for (Seasons.Episode x : told.episodes) if (x.out()) out++; all = Math.max(all, told.episodes.size()); }
        int y = told == null ? 0 : Deep.year(told.date);
        TextView line = ui.text((y > 0 ? y + ", " : "") + (out > 0 && out < all ? out + " of " + all + " episodes so far" : all + (all == 1 ? " episode" : " episodes")), 27, 600, Ui.TEXT);
        left.addView(line, ui.lp(-1, -2, 0, 12));
        if (told == null) return;
        if (!told.name.isEmpty()) left.addView(ui.text(told.name, 27, 600, Ui.SOFT), ui.lp(-1, -2, 0, 8));
        java.util.Map<String, String> m = new java.util.LinkedHashMap<>();
        Mark mean = null;
        for (Mark x : told.marks) if (Ui.logo(x.from, x.mark) != 0) m.put(x.from, x.mark); else mean = x;
        LinearLayout l = ui.line();
        ui.marks(l, m, 3, 34);
        if (!m.isEmpty()) left.addView(l, ui.lp(-1, 34, 0, 18));
        else if (mean != null) left.addView(ui.text(mean.mark + ", " + mean.from.toLowerCase(java.util.Locale.ROOT).replace("tvmaze", "TVmaze"), 24, 600, Ui.SOFT), ui.lp(-1, -2, 0, 14));
        String own = Play.own(told.about, BrowseScreen.plotOf(tv.db.more(of.show.id)[3]));
        TextView about = ui.text(own, 28, 500, Ui.SOFT);
        about.setMaxLines(5);
        about.setEllipsize(android.text.TextUtils.TruncateAt.END);
        about.setLineSpacing(0, 1.25f);
        if (!own.isEmpty()) left.addView(about, ui.lp(-1, -2, 0, 18));
    }

    private int first() { for (int i = 0; i < here.size(); i++) { int k = of.turned() ? here.size() - 1 - i : i; if (!of.done(of.all.get(here.get(k)))) return k; } return 0; }
    private void turn() {
        of.turn();
        here = of.of(number);
        order();
        rows.notifyDataSetChanged();
        list.scrollToPosition(0);
    }
    private void order() { String s = of.turned() ? "Newest first" : "Oldest first"; ((TextView) order.getChildAt(1)).setText(s); order.setContentDescription(s); }

    /** Picture, name, day and length, whether it was seen, and its mark. */
    private final class Row extends LinearLayout {
        final ImageView still, star, check;
        final TextView name, line, mark;
        final LinearLayout hold;
        final Ui.Bar part;
        Row() {
            super(app);
            setGravity(Gravity.CENTER_VERTICAL);
            Ui.press(this);
            setPadding(ui.px(26), 0, ui.px(26), 0);
            FrameLayout f = new FrameLayout(app);
            f.setBackground(ui.round(Ui.RAISED, 14));
            f.setClipToOutline(true);
            still = new ImageView(app);
            still.setScaleType(ImageView.ScaleType.CENTER_CROP);
            f.addView(still, new FrameLayout.LayoutParams(-1, -1));
            part = new Ui.Bar(app);
            FrameLayout.LayoutParams b = new FrameLayout.LayoutParams(-1, ui.px(6), Gravity.BOTTOM);
            b.setMargins(ui.px(10), 0, ui.px(10), ui.px(9));
            f.addView(part, b);
            addView(f, ui.lp(214, 120, 0, 0));
            LinearLayout w = ui.column(), first = ui.line();
            name = ui.text("", 29, 600, Ui.TEXT);
            Ui.oneLine(name);
            name.setMaxWidth(ui.px(430));
            first.addView(name);
            star = ui.icon(R.drawable.ic_star_full, Loading.WARN);
            first.addView(star, ui.lp(26, 26, 12, 0));
            w.addView(first);
            line = ui.text("", 24, 500, Ui.SOFT);
            Ui.oneLine(line);
            w.addView(line, ui.lp(-1, -2, 0, 5));
            LayoutParams wp = new LayoutParams(0, -2, 1);
            wp.leftMargin = ui.px(34);
            addView(w, wp);
            hold = ui.line();
            hold.addView(ui.icon(R.drawable.ic_info, Ui.ON), ui.lp(28, 28, 0, 0));
            hold.addView(ui.text("Hold OK", 24, 600, Ui.ON), ui.lp(-2, -2, 12, 0));
            addView(hold, ui.lp(-2, -2, 20, 0));
            check = ui.icon(R.drawable.ic_check, Ui.SOFT);
            addView(check, ui.lp(30, 30, 30, 0));
            mark = ui.text("", 30, 700, Ui.TEXT);
            mark.setGravity(Gravity.END);
            addView(mark, ui.lp(84, -2, 12, 0));
            GradientDrawable g = ui.round(Ui.HI, 28);
            g.setAlpha(0);
            setBackground(g);
            hold.setVisibility(INVISIBLE);
            setOnFocusChangeListener((v, on) -> {
                g.setAlpha(on ? 255 : 0);
                hold.setVisibility(on ? VISIBLE : INVISIBLE);
                name.setTextColor(on ? Ui.ON : Ui.TEXT); mark.setTextColor(on ? Ui.ON : Ui.TEXT); line.setTextColor(on ? Ui.ON_SOFT : Ui.SOFT);
            });
            RecyclerView.LayoutParams lp = new RecyclerView.LayoutParams(-1, ui.px(152));
            lp.bottomMargin = ui.px(6);
            setLayoutParams(lp);
        }
    }

    private final class Rows extends RecyclerView.Adapter<Lists.Cell> {
        @NonNull @Override public Lists.Cell onCreateViewHolder(@NonNull ViewGroup p, int type) { return new Lists.Cell(new Row()); }
        @Override public void onBindViewHolder(@NonNull Lists.Cell c, int i, @NonNull List<Object> what) { bind((Row) c.itemView, i, what.isEmpty()); }
        @Override public void onBindViewHolder(@NonNull Lists.Cell c, int i) { bind((Row) c.itemView, i, true); }
        private void bind(Row r, int i, boolean anew) {
            int n = here.get(i);
            Play.Episode e = of.all.get(n);
            Seasons.Episode x = known(n);
            String own = Episodes.title(e), name = own.isEmpty() && x != null && !x.name.isEmpty() ? e.num + ". " + x.name : Episodes.name(e), pic = e.pic != null && !e.pic.isEmpty() ? e.pic : x == null ? null : x.still;
            r.name.setText(name);
            String day = Tv.day(e.day.isEmpty() && x != null ? x.date : e.day), len = e.secs > 0 ? Tv.minutes(e.secs) : x != null && x.minutes > 0 ? Tv.minutes(x.minutes * 60) : "";
            r.line.setText(day.isEmpty() || len.isEmpty() ? day + len : day + ", " + len);
            Mark m = x == null ? null : Mark.at(x.marks, source);
            r.mark.setText(m == null ? "" : m.mark);
            Ui.gone(r.star, x == null || x != best);
            r.check.setVisibility(of.done(e) ? VISIBLE : INVISIBLE);
            r.part.part(of.resume(e) > 0 ? of.part(e) : 0);
            r.setContentDescription(name + (of.done(e) ? ", seen" : "") + (m == null ? "" : ", " + m.mark));
            if (anew || !String.valueOf(pic).equals(r.still.getTag(R.id.picture))) app.pics.still(r.still, pic, ui.px(214), b -> { });
            r.setOnClickListener(v -> of.start(SeasonScreen.this, n, of.resume(e)));
            r.setOnLongClickListener(v -> { app.go(new EpisodeScreen(app, of, n)); return true; });
        }
        @Override public int getItemCount() { return here.size(); }
    }

    @Override public void focusFirst() { order(); if (list.getChildCount() == 0 || !list.requestFocus()) { rest(); Lists.focus(list, first()); } }
    @Override public void again() { of.look(); rows.notifyItemRangeChanged(0, here.size(), ""); }
}
