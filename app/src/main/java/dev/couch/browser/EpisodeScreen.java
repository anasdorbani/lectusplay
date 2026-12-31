package dev.couch.browser;

import android.annotation.SuppressLint;
import android.graphics.LinearGradient;
import android.graphics.Shader;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.TextView;

import java.util.ArrayList;
import java.util.List;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** One episode in depth, behind holding OK. One that was not seen yet keeps its end to itself: a sentence of the story, nobody's part, and what people wrote waits. */
@SuppressLint("ViewConstructor")
final class EpisodeScreen extends Page {
    private static final int WHO = 0, MADE = 1, WROTE = 2, PICTURES = 3, FROM = 4;
    private final Episodes of;
    private final int n;
    private final Play.Episode e;
    private final Under under;
    private final Bones bones;
    private final TextView title, story, rest;
    private final LinearLayout meta, marks, buttons;
    /** What the open places know, what the server says, and what people wrote. */
    private Seasons.Episode told;
    private Told server;
    private Discover.Scores scores;
    /** Somebody wants the whole story, or what people wrote, before having seen it. */
    private boolean read, said;
    private boolean answered;
    /** The story of the show, which is not that of the episode. */
    private final String about;

    EpisodeScreen(MainActivity app, Episodes of, int n) {
        super(app, "Shows");
        this.of = of;
        this.n = n;
        e = of.all.get(n);
        backdrop(true);
        under = new Under(this, 762, 5);
        LinearLayout h = ui.column();
        TextView where = ui.text(of.show.name + ", " + e.place().toLowerCase(java.util.Locale.ROOT), 28, 600, Ui.SOFT);
        Ui.oneLine(where);
        h.addView(where, ui.lp(-1, 38, 0, 0));
        title = ui.title("", 92);
        Ui.oneLine(title);
        h.addView(title, ui.lp(-1, -2, 0, 0));
        meta = ui.line();
        h.addView(meta, ui.lp(-1, 38, 0, 10));
        marks = ui.line();
        h.addView(marks, ui.lp(-2, 52, -14, 8));
        story = words();
        rest = words();
        h.addView(story, ui.lp(900, -2, 0, 8));
        h.addView(rest, ui.lp(900, -2, 0, 0));
        buttons = ui.line();
        h.addView(buttons, ui.lp(-1, 76, 0, 26));
        under.head.addView(h, ui.lp(1640, -2, Ui.LEFT, 148));
        addView(under, new LayoutParams(-1, -1));
        bones = new Bones(app);
        for (int i = 0; i < 5; i++) bones.box(Ui.LEFT + i * 216, 820, 136, 136, 68);
        addView(bones, new LayoutParams(-1, -1));
        String pic = tv.db.more(of.show.id)[0];
        if (e.pic != null && !e.pic.isEmpty()) behind(e.pic, of.show.name);
        about = BrowseScreen.plotOf(tv.db.more(of.show.id)[3]);
        ground(ui.tone(of.show.name, pic));
        fill();
        TvDb.Service s = tv.service(of.from.service);
        boolean asks = s != null && s.speaks();
        if (!asks && !app.discover.on()) return;
        bones.start();
        if (asks) tv.ask(() -> Told.episode(s, e.id), (t, why) -> { if (closed || t == null) return; server = t; fill(); });
        if (!app.discover.on()) { answered = true; return; }
        tv.outside(() -> app.discover.seasons.episode(of.show.name, of.show.year, e), (t, why) -> { if (closed) return; answered = true; told = t; if (t != null && (e.pic == null || e.pic.isEmpty()) && !t.still.isEmpty()) behind(t.still, of.show.name); fill(); });
    }

    private TextView words() { TextView t = ui.text("", 28, 500, Ui.SOFT); t.setLineSpacing(0, 1.25f); t.setEllipsize(android.text.TextUtils.TruncateAt.END); return t; }

    private static final Pattern END = Pattern.compile("(?<!\\b(?:Mr|Mrs|Ms|Dr|St|Jr|Sr|vs|No|Lt|[A-Z]))[.!?\u2026][\"\u201d\u2019)]*\\s+(?=\\S)");
    /** Its first sentence and the rest, which may be "". */
    static String[] sentence(String story) {
        Matcher m = END.matcher(story);
        return m.find() && m.end() < story.length() ? new String[]{story.substring(0, m.end()).trim(), story.substring(m.end()).trim()} : new String[]{story.trim(), ""};
    }

    // ---------------------------------------------------------------- the first screen

    private void fill() {
        boolean seen = of.done(e);
        String own = Episodes.title(e), name = !own.isEmpty() ? own : told != null && !told.name.isEmpty() ? told.name : "Episode " + e.num;
        if (!name.contentEquals(title.getText())) {
            title.setTextSize(android.util.TypedValue.COMPLEX_UNIT_PX, ui.px(name.length() > 34 ? 56 : name.length() > 24 ? 72 : 92));
            title.setText(name);
            under.name(name + "   " + e.place(), null);
        }
        meta.removeAllViews();
        String day = Tv.day(e.day.isEmpty() && told != null ? told.date : e.day);
        int secs = e.secs > 0 ? e.secs : told != null ? told.minutes * 60 : 0;
        String end = told == null ? "" : told.finale.equals("series") ? "the last of all" : told.finale.equals("season") ? "the last of its season" : "";
        List<String> l = new ArrayList<>();
        for (String x : new String[]{day, secs > 0 ? Tv.minutes(secs) : "", end}) if (!x.isEmpty()) l.add(x);
        meta.addView(ui.text(String.join(", ", l), 27, 600, Ui.TEXT));
        if (seen) { meta.addView(ui.icon(R.drawable.ic_check, Ui.SOFT), ui.lp(32, 32, l.isEmpty() ? 0 : 26, 0)); meta.addView(ui.text("Seen", 27, 600, Ui.SOFT), ui.lp(-2, -2, 10, 0)); }

        scores = scores();
        boolean open = seen || said;
        Rows.marks(ui, marks, scores.marks, open && scores.any() ? () -> reviews(null) : null);
        Ui.gone(marks, scores.marks.isEmpty());

        String all = "";
        for (String x : new String[]{e.plot, server == null ? "" : server.plot, told == null ? "" : told.about}) if (all.isEmpty()) all = Play.own(x, about);
        String[] two = seen || read ? new String[]{all, ""} : sentence(all);
        story.setMaxLines(two[1].isEmpty() ? read ? 6 : 3 : 2);
        story.setText(two[0]);
        // The rest melts away.
        Ui.gone(rest, two[1].isEmpty());
        rest.setMaxLines(1);
        rest.setEllipsize(null);
        rest.setText(two[1]);
        rest.getPaint().setShader(new LinearGradient(0, 0, 0, rest.getLineHeight(), Ui.alpha(Ui.SOFT, 0xB0), Ui.alpha(Ui.SOFT, 0), Shader.TileMode.CLAMP));
        buttons(seen, !two[1].isEmpty());
        rows(seen, open);
    }

    private Discover.Scores scores() {
        Discover.Scores s = new Discover.Scores();
        List<Mark> l = new ArrayList<>();
        if (told != null) { l.addAll(told.marks); s.reviews.addAll(told.reviews); }
        if (server != null) l.addAll(server.marks);
        for (Mark m : Mark.sorted(l)) s.marks.put(m.from, m.mark);
        return s;
    }

    private void buttons(boolean seen, boolean more) {
        Object had = null;
        for (int i = 0; i < buttons.getChildCount(); i++) if (buttons.getChildAt(i).isFocused()) had = buttons.getChildAt(i).getTag();
        buttons.removeAllViews();
        int at = of.resume(e), h = 76;
        add("play", ui.button(at > 0 ? "Continue" : seen ? "Play again" : "Play", R.drawable.ic_play, h, Ui.CHOSEN, () -> of.start(this, n, at)), 0);
        boolean in = tv.db.has(tv.who(), TvDb.MINE, of.show.key());
        add("save", ui.tool(in ? "Saved" : "Save the show", in ? R.drawable.ic_heart_full : R.drawable.ic_heart, h, Ui.GLASS, () -> { app.save(of.show, TvDb.MINE); fill(); }), 14);
        add("more", ui.tool("More", R.drawable.ic_more, h, Ui.GLASS, () -> of.options(this, n, this::fill)), 14);
        if (more) add("read", ui.button("Read all of it", R.drawable.ic_eye, h, Ui.GLASS, () -> { read = true; fill(); }), 14);
        if (n > 0 && (of.all.get(n - 1).season > 0 || e.season == 0)) add("before", ui.button(Episodes.name(of.all.get(n - 1)), R.drawable.ic_left, h, Ui.GLASS, () -> beside(n - 1)), more ? 14 : 44);
        if (n + 1 < of.all.size()) {
            LinearLayout b = ui.button(Episodes.name(of.all.get(n + 1)), 0, h, Ui.GLASS, () -> beside(n + 1));
            android.widget.ImageView i = ui.icon(R.drawable.ic_right, Ui.TEXT);
            b.addView(i, ui.lp(28, 28, 12, 0));
            OnFocusChangeListener lit = b.getOnFocusChangeListener();
            b.setOnFocusChangeListener((v, on) -> { lit.onFocusChange(v, on); i.setImageTintList(android.content.res.ColorStateList.valueOf(on ? Ui.ON : Ui.TEXT)); });
            add("after", b, 14);
        }
        for (int i = 0; i < buttons.getChildCount(); i++) { View b = buttons.getChildAt(i); if (b.getTag().equals("before") || b.getTag().equals("after")) for (int k = 0; k < ((LinearLayout) b).getChildCount(); k++) if (((LinearLayout) b).getChildAt(k) instanceof TextView) ((TextView) ((LinearLayout) b).getChildAt(k)).setMaxWidth(ui.px(more ? 310 : 380)); }
        Ui.closeEnds(buttons);
        if (had != null) { View v = buttons.findViewWithTag(had); (v == null ? buttons.getChildAt(0) : v).requestFocus(); }
    }
    private void add(String name, View b, int gap) {
        b.setTag(name);
        if (marks.getVisibility() != VISIBLE || !marks.isFocusable()) menu(b);
        buttons.addView(b, ui.lp(-2, 76, gap, 0));
    }
    /** In the place of this one: Back goes to where the first was opened. */
    private void beside(int to) { app.instead(new EpisodeScreen(app, of, to)); }

    // ---------------------------------------------------------------- going down

    private void rows(boolean seen, boolean open) {
        List<Told.Role> l = new ArrayList<>();
        if (server != null) for (Told.Role r : server.roles) if (r.job.equals("Actor")) l.add(seen ? r : bare(r));
        if (told != null) for (Seasons.Played p : told.guests) {
            boolean had = false;
            for (Told.Role r : l) had |= Titles.same(r.name).equals(Titles.same(p.name));
            if (had) continue;
            Told.Role r = new Told.Role();
            r.name = p.name; r.job = "Actor"; r.part = seen ? p.part : ""; r.pic = p.picture.isEmpty() ? null : p.picture;
            l.add(r);
        }
        if (!l.isEmpty() || answered) bones.stop();
        if (!l.isEmpty()) under.put(WHO, "In this episode", false, () -> Rows.people(app, Told.once(l), r -> app.go(new LifeScreen(app, r, tv.service(of.from.service), of.show))));
        List<String[]> made = new ArrayList<>();
        String wrote = told != null && !told.writer.isEmpty() ? names(told.writer) : jobs("Writer"), made1 = told != null && !told.director.isEmpty() ? names(told.director) : jobs("Director");
        if (!wrote.isEmpty()) made.add(new String[]{"Written by", wrote});
        if (!made1.isEmpty()) made.add(new String[]{"Directed by", made1});
        if (!made.isEmpty()) under.put(MADE, null, true, () -> Rows.facts(app, made));
        List<Discover.Review> r = scores.all();
        if (r.isEmpty()) under.drop(WROTE);
        else if (open) under.put(WROTE, "What people wrote", false, () -> Rows.wrote(app, r, this::reviews));
        else under.put(WROTE, "Reviews wait until you have seen it", false, () -> {
            LinearLayout b = ui.line();
            b.addView(ui.button("Show them now", R.drawable.ic_eye, 60, Ui.GLASS, () -> { said = true; fill(); }), ui.lp(-2, 60, Ui.LEFT, 8));
            return b;
        });
        // A picture can say how it ends.
        if (seen && told != null && told.stills.size() > 1) under.put(PICTURES, "Pictures", false, () -> Rows.pictures(app, told.stills)); else under.drop(PICTURES);
        java.util.Set<String> from = new java.util.LinkedHashSet<>();
        if (server != null) from.addAll(server.from);
        if (told != null) from.addAll(told.from);
        List<String> credits = server == null ? new ArrayList<>() : server.credits;
        if (!from.isEmpty() || !credits.isEmpty()) under.put(FROM, null, false, () -> Rows.from(app, from, credits));
    }
    private static Told.Role bare(Told.Role r) { Told.Role o = new Told.Role(); o.id = r.id; o.name = r.name; o.job = r.job; o.pic = r.pic; return o; }
    private static String names(List<String> l) { return String.join(" and ", l.subList(0, Math.min(2, l.size()))); }
    private String jobs(String job) { List<String> l = new ArrayList<>(); if (server != null) for (Told.Role r : server.roles) if (r.job.equals(job)) l.add(r.name); return names(l); }

    private void reviews(Discover.Review r) {
        ReviewsScreen s = new ReviewsScreen(app, title.getText().toString(), ui.tone(of.show.name, null), scores);
        app.go(s);
        if (r != null) s.open(r);
    }

    @Override public void focusFirst() { buttons.getChildAt(0).requestFocus(); }
    @Override public void again() { of.look(); fill(); }
}
