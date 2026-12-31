package dev.couch.browser;

import android.annotation.SuppressLint;
import android.view.View;
import android.view.ViewGroup;
import android.widget.LinearLayout;
import android.widget.TextView;

import androidx.annotation.NonNull;
import androidx.recyclerview.widget.LinearLayoutManager;
import androidx.recyclerview.widget.RecyclerView;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;

/** One movie, or one show with its seasons. */
@SuppressLint("ViewConstructor")
final class TitleScreen extends Page {
    /** Where the words begin. */
    private static final int LEFT = Ui.LEFT;
    private final Item item;
    private final TextView title, plot, wait;
    private final android.widget.FrameLayout name;
    /** What comes by going down. */
    private final Under under;
    private static final int GOOD = 1, PEOPLE = 2, WROTE = 3, AWARDS = 4, ABOUT = 5, EXTRAS = 6, SET = 7, LIKE = 8, FROM = 9;
    private Told told;
    /** Shapes for the story, and for the episodes or the films like this one. */
    private final Bones lines, tiles;
    private final LinearLayout meta, buttons;
    private LinearLayout seasons, order;
    private RecyclerView list;
    private final Season rows = new Season();
    private String trailer = "", poster;
    private List<Play.Episode> episodes = new ArrayList<>();
    /** What can be done with them. */
    private Episodes parts;
    private int season = -1, next = -1, asked;
    /** Asked for with the play key: starts as soon as it is known which episode comes next. */
    boolean playNow;
    /** The version whose files play, out of all that this title has. */
    private Item from;
    private final List<Item> versions;

    TitleScreen(MainActivity app, Item t) {
        super(app, t.kind == Item.MOVIE ? "Movies" : "Shows");
        item = t;
        boolean show = t.kind == Item.SERIES;
        versions = Play.versions(tv, t);
        from = Play.version(tv, t);
        String[] m = tv.db.more(t.id);
        poster = m[0];
        LinearLayout left = ui.column();
        int size = show ? t.name.length() > 36 ? 44 : t.name.length() > 26 ? 56 : t.name.length() > 20 ? 68 : 84 : t.name.length() > 32 ? 52 : t.name.length() > 24 ? 60 : t.name.length() > 17 ? 72 : 92;
        title = ui.title(t.name, size);
        title.setMaxLines(show ? 1 : 2);
        title.setEllipsize(android.text.TextUtils.TruncateAt.END);
        name = new android.widget.FrameLayout(app);
        name.addView(title, new android.widget.FrameLayout.LayoutParams(-1, -2));
        left.addView(name);
        meta = ui.line();
        left.addView(meta, ui.lp(-1, 38, 0, show ? 8 : 12));
        marks = ui.line();
        left.addView(marks, ui.lp(-2, 52, -14, 8));
        Ui.gone(marks, !app.discover.on());
        plot = ui.text(BrowseScreen.plotOf(m[3]), 28, 500, Ui.SOFT);
        plot.setMaxLines(show ? 2 : 3);
        plot.setEllipsize(android.text.TextUtils.TruncateAt.END);
        plot.setLineSpacing(0, 1.2f);
        android.widget.FrameLayout story = new android.widget.FrameLayout(app);
        story.addView(plot, new android.widget.FrameLayout.LayoutParams(-1, -2));
        lines = new Bones(app).words(0, 8, 900, 2, 40);
        story.addView(lines, new android.widget.FrameLayout.LayoutParams(-1, ui.px(plot.length() > 0 ? 1 : 80)));
        if (plot.length() == 0) lines.start();
        left.addView(story, ui.lp(-1, -2, 0, 10));
        tiles = new Bones(app);
        buttons = ui.line();
        wait = ui.text("", 28, 500, Ui.SOFT);
        setBackgroundColor(ground);
        backdrop(show);
        ground(ui.tone(t.name, poster));
        left.addView(buttons, ui.lp(-1, 76, 0, 24));
        under = new Under(this, show ? 690 : 758, 10);
        under.name(t.name, null);
        under.head.addView(left, ui.lp(show ? 1100 : 960, -2, LEFT, show ? 124 : 176));
        addView(under, new LayoutParams(-1, -1));
        if (show) {
            LinearLayout page = ui.column();
            android.widget.HorizontalScrollView s = ui.strip(120);
            s.setPadding(ui.px(LEFT - 20), 0, ui.px(20), 0);
            seasons = ui.line();
            s.addView(seasons);
            order = ui.tool(tv.set("turned:" + tv.who() + ":" + t.key(), "").equals("1") ? "Newest first" : "Oldest first", R.drawable.ic_order, 60, Ui.GLASS, this::turn);
            LinearLayout top = ui.line();
            top.addView(s, new LinearLayout.LayoutParams(0, ui.px(60), 1));
            top.addView(order, ui.lp(-2, 60, 0, 0));
            top.setPadding(0, 0, ui.px(96), 0);
            page.addView(top, ui.lp(-1, 60, 0, 0));
            android.widget.FrameLayout f = new android.widget.FrameLayout(app);
            f.setClipChildren(false);
            list = Lists.make(app, new LinearLayoutManager(app, LinearLayoutManager.HORIZONTAL, false));
            list.setPadding(ui.px(LEFT - Poster.GAP), 0, ui.px(96), 0);
            list.setAdapter(rows);
            f.addView(list, new android.widget.FrameLayout.LayoutParams(-1, -1));
            f.addView(wait, ui.at(LEFT, 24, 1200, -2));
            f.addView(tiles, new android.widget.FrameLayout.LayoutParams(-1, -1));
            page.addView(f, ui.lp(-1, 328, 0, 6));
            under.put(0, null, false, () -> page);
            for (int i = 0; i < 5; i++) { int x = LEFT + i * 396; tiles.box(x, 12, 372, 208, 18).box(x, 250, 270, 20, 10).box(x, 284, 120, 20, 10); }
            tiles.start();
        }
        told = Told.of(new JSONObject());
        tv.ask(() -> alike(), (l, why) -> { if (!closed && l != null && !l.isEmpty()) under.put(LIKE, "More like this", false, () -> Rows.films(app, l, 218, 327, x -> x.year > 0 ? "" + x.year : "")); });
        tv.ask(() -> Sets.with(tv, item), (o, why) -> {
            if (closed || o == null) return;
            List<Item> films = o.here(tv.catalog);
            under.put(SET, o.name, false, () -> set(o, films));
        });
        facts("");
        final Discover.Card known = app.discover.known(t);
        final String wide = known != null && known.wide != null ? known.wide : Jellyfin.wide(tv, from);
        if (wide != null) { sure = true; behind(wide, t.name); } else behind(poster, t.name);
        fill();
        load();
    }

    /** With one version its marks stand here; with more, the button of versions says it. */
    private void facts(String more) {
        String f = scores != null && !scores.marks.isEmpty() ? Tv.kinds(item) : Tv.facts(item);
        BrowseScreen.marks(ui, meta, f + (f.isEmpty() || more.isEmpty() ? "" : ", ") + more, versions.size() > 1 ? null : item, 28);
        if (!told.age.isEmpty()) meta.addView(ui.chip(told.age), ui.lp(-2, -2, 20, 0));
    }

    // ---------------------------------------------------------------- versions

    /** One button says which version it is and opens the list of all. */
    private View version(int h) {
        LinearLayout b = ui.button(tv.catalog.labels(versions).get(versions.indexOf(from)), 0, h, Ui.GLASS, () ->
            app.openPanel("Versions", item.name, Versions.rows(tv, versions, from, tv.several() ? v -> tv.service(v.service) == null ? null : tv.service(v.service).name : null, (v, name) -> choose(v))));
        android.widget.ImageView down = ui.icon(R.drawable.ic_down, Ui.TEXT);
        b.addView(down, ui.lp(28, 28, 12, 0));
        View.OnFocusChangeListener lit = b.getOnFocusChangeListener();
        b.setOnFocusChangeListener((v, on) -> { lit.onFocusChange(v, on); down.setImageTintList(android.content.res.ColorStateList.valueOf(on ? Ui.ON : Ui.TEXT)); });
        b.setContentDescription("Version: " + b.getContentDescription());
        return b;
    }

    /** Kept for this title, for all episodes of a show. The highlight goes to Play. */
    private void choose(Item v) {
        boolean other = v != from;
        from = v;
        Play.pick(tv, item, v);
        fill();
        View play = buttons.findViewWithTag("play");
        if (other && item.kind == Item.SERIES) { chosen = true; reload(); }
        else if (play != null) play.requestFocus();
    }
    /** A show's episodes come from another version now: the highlight stays up here. */
    private boolean chosen;

    private void reload() {
        episodes = new ArrayList<>();
        rows.here = new ArrayList<>();
        rows.notifyDataSetChanged();
        wait.setText("");
        tiles.start();
        episodes();
    }

    /** Up and down between the rows go to what is chosen there, not to whatever is nearest. */
    private void wire() {
        View tab = seasons == null ? null : seasons.findViewWithTag(season);
        if (tab != null && tab.getId() == NO_ID) tab.setId(generateViewId());
        for (int i = 0; i < buttons.getChildCount(); i++) buttons.getChildAt(i).setNextFocusDownId(tab != null ? tab.getId() : NO_ID);
        View first = buttons.getChildAt(0);
        if (first == null) return;
        if (first.getId() == NO_ID) first.setId(generateViewId());
        for (int i = 0; seasons != null && i < seasons.getChildCount(); i++) seasons.getChildAt(i).setNextFocusUpId(first.getId());
        rows.up = tab != null ? tab.getId() : first.getId();
        for (int i = 0; list != null && i < list.getChildCount(); i++) ((ViewGroup) list.getChildAt(i)).getChildAt(0).setNextFocusUpId(rows.up);
    }

    private List<Item> alike() { return alike(app, item); }

    static List<Item> alike(MainActivity app, Item item) {
        List<Item> l = new ArrayList<>();
        try { l = app.discover.like(item, true); } catch (java.io.IOException | JSONException e) { Tv.log("alike", e); }
        for (int i = l.size() - 1; i >= 0; i--) if (l.get(i).contains(item)) l.remove(i);
        for (Item t : app.tv.catalog.like(item, 20)) if (l.size() < 24 && !l.contains(t)) l.add(t);
        return l;
    }

    private void load() {
        TvDb.Service s = tv.service(from.service);
        if (item.kind == Item.SERIES) episodes();
        if (s == null || !s.tells()) { online(null); return; }
        tv.ask(() -> tv.sync.info(s, from).optJSONObject("info"), (o, why) -> {
            if (closed) return;
            if (o != null) {
                describe(Play.text(o, "plot"), Play.text(o, "genre"), o.optInt("duration_secs"));
                trailer = Play.text(o, "youtube_trailer");
                told = Told.of(o);
                known();
                String wide = BrowseScreen.backdrop(o);
                if (wide != null && !sure) { sure = true; behind(wide, item.name); }
                remember(o);
                fill();
            }
            online(o == null ? null : Play.text(o, "tmdb_id"));
        });
    }

    private void episodes() {
        final int mine = ++asked;
        final Item v = from;
        tv.ask(() -> Play.episodes(tv, v), (l, why) -> {
            if (closed || mine != asked) return;
            if (l == null || l.isEmpty()) tiles.stop(); else tiles.stop(list);
            if (l == null || l.isEmpty()) { wait.setText(why != null ? "Your service did not send the episodes. Go back and try again." : versions.size() > 1 ? "This version has no episodes yet. Try another one." : "This show has no episodes yet."); seasons.removeAllViews(); wire(); return; }
            wait.setText("");
            Tv.log("episodes after " + (System.nanoTime() - began) / 1000000 + " ms", null);
            episodes = l;
            tv.keep("eps:" + item.key(), l.size());
            refresh();
            tv.outside(() -> Play.dates(tv, item, l, true), (any, no) -> { if (any != null && any && !closed && episodes == l) rows.words(); });
        });
    }

    /** A wide picture is there already, better than the poster. */
    private boolean sure;
    private final long began = System.nanoTime();

    // ---------------------------------------------------------------- what comes by going down

    /** People, facts and extras, as far as they are known by now. */
    private void known() {
        about();
        if (told.logo != null && logo == null) {
            logo = new android.widget.ImageView(app);
            logo.setVisibility(INVISIBLE);
            logo.setScaleType(android.widget.ImageView.ScaleType.FIT_START);
            logo.setAdjustViewBounds(true);
            logo.setMaxHeight(ui.px(item.kind == Item.SERIES ? 100 : 130));
            logo.setContentDescription(item.name);
            name.addView(logo, new android.widget.FrameLayout.LayoutParams(-2, ui.px(item.kind == Item.SERIES ? 100 : 130)));
            // One on a white square, or a black one, would be a box on the black page: the name is written then.
            app.pics.into(logo, told.logo, ui.px(760), b -> tv.ask(() -> Pixels.stands(b), (can, why) -> {
                if (closed || can == null || !can) return;
                title.setVisibility(GONE);
                logo.setVisibility(VISIBLE);
                under.name(item.name, told.logo);
            }));
        }
        if (!told.roles.isEmpty()) under.put(PEOPLE, item.kind == Item.MOVIE ? "Cast" : "Cast and makers", false, () -> Rows.people(app, Told.once(told.roles), r -> app.go(new LifeScreen(app, r, tv.service(from.service), item))));
        List<String[]> f = new ArrayList<>(told.facts);
        if (!f.isEmpty() || !told.tagline.isEmpty()) under.put(ABOUT, item.kind == Item.MOVIE ? "About the movie" : "About the show", true, () -> {
            LinearLayout l = ui.column();
            if (!told.tagline.isEmpty()) l.addView(ui.text(told.tagline, 28, 500, Ui.SOFT), ui.lp(1300, -2, LEFT, 10));
            if (!f.isEmpty()) l.addView(Rows.facts(app, f));
            return l;
        });
        if (!told.awards.isEmpty()) under.put(AWARDS, "Awards", false, () -> Rows.awards(app, told.awards));
        if (!told.extras.isEmpty()) under.put(EXTRAS, "Trailers and extras", false, () -> Rows.extras(app, told.extras, poster, this::extra));
        from();
    }
    private android.widget.ImageView logo;

    /** Where all of it is from, and who made the pictures. */
    private void from() {
        java.util.Set<String> l = new java.util.LinkedHashSet<>(told.from);
        if (scores != null) l.addAll(scores.from());
        if (!l.isEmpty() || !told.credits.isEmpty()) under.put(FROM, null, false, () -> Rows.from(app, l, told.credits));
    }

    /** The marks, which open what is behind them, and what people wrote. */
    private void said() {
        Rows.marks(ui, marks, scores.marks, scores.any() ? () -> reviews(null) : null);
        List<Discover.Review> l = scores.all();
        if (!l.isEmpty()) under.put(WROTE, "What people wrote", false, () -> Rows.wrote(app, l, this::reviews));
        from();
    }
    private void reviews(Discover.Review r) {
        ReviewsScreen s = new ReviewsScreen(app, item.name, ui.tone(item.name, poster), scores);
        app.go(s);
        if (r != null) s.open(r);
    }

    private void extra(Told.Extra x) {
        Play p = Play.extra(tv, from, x, item.name);
        if (p != null) app.watch(p, 0);
    }

    private View set(Sets.One o, List<Item> films) {
        LinearLayout l = ui.column();
        l.addView(Rows.films(app, films, 218, 327, x -> x.year > 0 ? "" + x.year : ""));
        l.addView(ui.pill("All of " + o.name, 56, 26, Ui.GLASS, Ui.TEXT, () -> app.go(new SetScreen(app, o, films))), ui.lp(-2, 56, LEFT, 4));
        return l;
    }

    // ---------------------------------------------------------------- the order of the episodes

    private void turn() {
        if (parts == null) return;
        parts.turn();
        ((TextView) order.getChildAt(1)).setText(parts.turned() ? "Newest first" : "Oldest first");
        order.setContentDescription(parts.turned() ? "Newest first" : "Oldest first");
        showSeason(0, false);
    }

    boolean hasTrailer() { return item.kind == Item.MOVIE || !trailer.isEmpty(); }

    private int length, count;
    private String kinds = "";

    private void about() {
        String m = length > 0 && item.kind == Item.MOVIE ? Tv.minutes(length) : count > 0 ? count + (count == 1 ? " season" : " seasons") : "";
        facts(m + (m.isEmpty() || kinds.isEmpty() ? "" : ", ") + kinds);
    }

    /** The story is there, or there is none. */
    private void told() {
        if (!lines.on()) return;
        lines.stop(plot);
        lines.getLayoutParams().height = ui.px(1);
        lines.requestLayout();
    }

    private void describe(String p, String genre, int secs) {
        if (!p.isEmpty()) { plot.setText(p); told(); }
        if (secs > 0) length = secs;
        if (item.genres == 0 && !genre.isEmpty()) kinds = genre.toLowerCase(java.util.Locale.ROOT);
        about();
    }

    /** Lets search find this title by its story and its actors from now on. */
    private void remember(JSONObject o) {
        String about = Sync.about(Play.text(o, "plot"), Play.text(o, "cast"), Play.text(o, "director"));
        if (about.length() > 10) tv.ask(() -> { if (tv.db.more(item.id)[3] == null) tv.db.about(item.id, about); return null; }, null);
    }

    private Discover.Scores scores;
    private final LinearLayout marks;

    private void online(String id) {
        if (!app.discover.on()) {
            told();
            if (!told.marks.isEmpty()) { scores = new Discover.Scores(); own(); marks.setVisibility(VISIBLE); about(); said(); }
            return;
        }
        if (!sure && item.kind == Item.SERIES) tv.outside(() -> app.discover.art(item.kind, item.name, item.year, 0), (w, why) -> { if (w != null && !sure && !closed) { sure = true; behind(w, item.name); } });
        tv.outside(() -> { int n = id != null && id.matches("[1-9]\\d{0,8}") ? Integer.parseInt(id) : app.discover.id(item, true); return app.discover.details(item.kind, n); }, (o, why) -> {
            if (closed) return;
            if (o != null) more(o);
            tv.outside(() -> app.discover.scores(item.kind, item.name, item.year, null, o), (s, no) -> {
                if (closed) return;
                deep();
                if (s == null) { told(); return; }
                scores = s;
                own();
                if (plot.getText().length() == 0) plot.setText(s.about);
                told();
                about();
                said();
                fill();
            });
        });
    }

    /** The marks Home knows, where nobody else said one; in the same order as always. */
    private void own() {
        List<Mark> l = new ArrayList<>();
        for (java.util.Map.Entry<String, String> m : scores.marks.entrySet()) l.add(new Mark(m.getKey(), m.getValue(), 0));
        l.addAll(told.marks);
        scores.marks.clear();
        for (Mark m : Mark.sorted(l)) scores.marks.put(m.from, m.mark);
    }

    /** Awards, facts and how good the episodes are. Nobody waits for them. */
    private void deep() {
        tv.calmly(() -> app.discover.deep.more(item.kind, item.name, item.year), (m, why) -> { if (closed || m == null) return; told.more(m); known(); });
        if (item.kind == Item.SERIES) tv.calmly(() -> app.discover.seasons.all(item.name, item.year), (l, why) -> {
            if (closed || l == null) return;
            View v = Dots.make(app, l, this::dot);
            if (v != null) under.put(GOOD, "How good the episodes are", false, () -> v);
        });
    }
    /** To the page of an episode, or of a season when there is no number. */
    private void dot(int season, int number) {
        int n = parts == null ? -1 : number == 0 ? parts.of(season).size() - 1 : parts.find(season, number);
        if (n < 0) app.say(number == 0 ? "This season is not here" : "This episode is not here", R.drawable.ic_info, 2500);
        else app.go(number == 0 ? new SeasonScreen(app, parts, season) : new EpisodeScreen(app, parts, n));
    }

    private void more(JSONObject o) {
        StringBuilder c = new StringBuilder();
        String director = "";
        JSONObject cr = o.optJSONObject("credits");
        JSONArray ca = cr == null ? null : cr.optJSONArray("cast"), w = cr == null ? null : cr.optJSONArray("crew");
        for (int i = 0; ca != null && i < Math.min(8, ca.length()); i++) c.append(i > 0 ? ", " : "").append(ca.optJSONObject(i).optString("name"));
        for (int i = 0; w != null && i < w.length(); i++) if ("Director".equals(w.optJSONObject(i).optString("job"))) { director = w.optJSONObject(i).optString("name"); break; }
        describe(Play.text(o, "overview"), "", o.optInt("runtime") * 60);
        told.tmdb(o, app.discover);
        known();
        if (trailer.isEmpty()) trailer = Discover.trailer(o);
        String b = app.discover.wide(o);
        if (b != null && !sure) { sure = true; behind(b, item.name); }
        try { remember(new JSONObject().put("plot", o.optString("overview")).put("cast", c.toString()).put("director", director)); } catch (JSONException ignored) { }
        fill();
    }

    // ---------------------------------------------------------------- buttons

    private int resume() { TvDb.Watched w = watched(); return w == null || w.done ? 0 : w.pos; }
    private TvDb.Watched watched() {
        for (Item v = item; v != null; v = v.next) { TvDb.Watched w = tv.db.one(tv.who(), v.key()); if (w != null) return w; }
        return null;
    }

    private void begin() {
        View b = buttons.findViewWithTag("play");
        if (!playNow || closed || b == null) return;
        playNow = false;
        b.performClick();
    }

    private void fill() {
        Object had = null;
        for (int i = 0; i < buttons.getChildCount(); i++) if (buttons.getChildAt(i).isFocused()) had = buttons.getChildAt(i).getTag();
        buttons.removeAllViews();
        int h = 76;
        if (item.kind == Item.MOVIE) {
            int at = resume();
            add("play", ui.button(at > 30 ? "Resume" : "Play", R.drawable.ic_play, h, Ui.CHOSEN, () -> play(at > 30 ? at : 0)), h);
            if (at > 30) add("again", ui.tool("Start again", R.drawable.ic_reload, h, Ui.GLASS, () -> play(0)), h);
        } else if (next >= 0 && next < episodes.size()) {
            Play.Episode e = episodes.get(next);
            int at = parts.resume(e);
            add("play", ui.button((at > 0 ? "Continue" : "Play") + " S" + e.season + " E" + e.num, R.drawable.ic_play, h, Ui.CHOSEN, () -> parts.start(this, next, at)), h);
        }
        if (versions.size() > 1) add("version", version(h), h);
        if (hasTrailer()) add("trailer", ui.tool("Trailer", R.drawable.ic_trailer, h, Ui.GLASS, this::trailer), h);
        boolean in = tv.db.has(tv.who(), TvDb.MINE, item.key());
        add("save", ui.tool(in ? "Saved" : "Save", in ? R.drawable.ic_heart_full : R.drawable.ic_heart, h, Ui.GLASS, () -> { app.save(item, TvDb.MINE); fill(); }), h);
        add("more", ui.tool("More", R.drawable.ic_more, h, Ui.GLASS, () -> app.titleOptions(item)), h);
        Ui.closeEnds(buttons);
        wire();
        if (playNow) post(this::begin);
        if (had != null) { View v = buttons.findViewWithTag(had); (v == null ? buttons.getChildAt(0) : v).requestFocus(); }
    }

    private void add(String name, View b, int h) {
        b.setTag(name);
        menu(b);
        buttons.addView(b, ui.lp(-2, h, buttons.getChildCount() == 0 ? 0 : 14, 0));
    }

    private void play(int at) {
        Play p = Play.of(tv, item);
        if (!p.versions.isEmpty()) app.watch(p.ask(), at * 1000L);
    }

    void trailer() {
        java.util.regex.Matcher m = java.util.regex.Pattern.compile("(?:v=|youtu\\.be/|embed/)?([A-Za-z0-9_-]{11})(?:[&?].*)?$").matcher(trailer);
        app.open(m.find() ? "https://www.youtube.com/watch?v=" + m.group(1) : "https://www.youtube.com/results?search_query=" + Http.enc(item.name + (item.year > 0 ? " " + item.year : "") + " trailer"));
    }

    // ---------------------------------------------------------------- episodes

    /** Opened from the new episodes: the page starts at the one that came. */
    private News.New aim;
    void aim(News.New n) { aim = n; }

    private void refresh() {
        parts = new Episodes(app, item, from, episodes);
        // The episode to go on with: after the last one watched.
        long last = 0;
        next = 0;
        while (next < episodes.size() - 1 && episodes.get(next).season == 0) next++;      // nobody begins with the specials
        if (episodes.get(next).season == 0) next = 0;
        for (int i = 0; i < episodes.size(); i++) {
            TvDb.Watched w = parts.watched(episodes.get(i));
            if (w != null && w.time > last) { last = w.time; next = w.done && i + 1 < episodes.size() ? i + 1 : i; }
        }
        List<Integer> nums = new ArrayList<>();
        for (Play.Episode e : episodes) if (!nums.contains(e.season)) nums.add(e.season);
        boolean first = season < 0, on = seasons.hasFocus();
        if (first || !nums.contains(season)) season = first && aim != null && nums.contains(aim.to) ? aim.to : episodes.get(next).season;
        seasons.removeAllViews();
        for (int n : nums) {
            int all = 0, done = 0;
            for (Play.Episode e : episodes) if (e.season == n) { all++; if (parts.done(e)) done++; }
            String name = n == 0 ? "Specials" : "Season " + n;
            TextView t = ui.pill(done == all ? name + ", watched" : done > 0 ? name + ", " + done + " of " + all : nums.size() == 1 ? name + ", " + all + (all == 1 ? " episode" : " episodes") : name, 56, 26, 0, Ui.SOFT, () -> { season = n; showSeason(0, true); mark(); });
            t.setTag(n);
            t.setOnLongClickListener(v -> { app.go(new SeasonScreen(app, parts, n)); return true; });
            t.setOnFocusChangeListener((v, f) -> {
                paint(t, f);
                if (f && season != n) settle(200, () -> { if (!t.isFocused()) return; season = n; showSeason(0, false); mark(); });
            });
            seasons.addView(t, ui.lp(-2, 56, nums.get(0) == n ? 0 : 8, 0));
        }
        Ui.closeEnds(seasons);
        int at = 0;
        List<Integer> here = here();
        for (int i = 0; i < here.size(); i++) if (aim != null && aim.to == season ? episodes.get(here.get(i)).num == aim.first : here.get(i) == next) at = i;
        aim = null;
        count = nums.size();
        about();
        fill();
        mark();
        showSeason(at, first && !chosen || list.hasFocus());
        if (chosen) { chosen = false; View play = buttons.findViewWithTag("play"); if (play != null && buttons.hasFocus()) play.requestFocus(); }
        if (on) seasons.findViewWithTag(season).requestFocus();
    }

    private void paint(TextView t, boolean on) { t.setBackground(ui.round(on ? Ui.HI : 0, 28)); t.setTextColor(on ? Ui.ON : (int) t.getTag() == season ? Ui.TEXT : Ui.DIM); }
    private void mark() {
        for (int i = 0; i < seasons.getChildCount(); i++) { TextView v = (TextView) seasons.getChildAt(i); paint(v, v.isFocused()); }
        wire();
    }

    private List<Integer> here() { return parts == null ? new ArrayList<>() : parts.of(season); }

    private void showSeason(int at, boolean focus) {
        rows.here = here();
        list.setAdapter(rows);
        list.scrollToPosition(at);
        if (focus) list.post(() -> { RecyclerView.ViewHolder h = list.findViewHolderForAdapterPosition(at); if (h != null) ((ViewGroup) h.itemView).getChildAt(0).requestFocus(); });
    }

    /** The episodes of a season side by side: picture, name, and how far it was watched. */
    private final class Season extends RecyclerView.Adapter<Lists.Cell> {
        List<Integer> here = new ArrayList<>();
        int up = NO_ID;
        @NonNull @Override public Lists.Cell onCreateViewHolder(@NonNull ViewGroup p, int type) {
            LinearLayout l = ui.column();
            l.addView(new Poster(app, 372, 208), new LinearLayout.LayoutParams(-2, -2));
            TextView a = ui.text("", 24, 600, Ui.TEXT), b = ui.text("", 24, 500, Ui.DIM);
            Ui.oneLine(a);
            Ui.oneLine(b);
            l.addView(a, ui.lp(372, -2, Poster.GAP, Poster.below(208)));
            l.addView(b, ui.lp(372, -2, Poster.GAP, 3));
            l.setLayoutParams(new RecyclerView.LayoutParams(-2, -2));
            return new Lists.Cell(l);
        }
        @Override public void onBindViewHolder(@NonNull Lists.Cell c, int i) {
            LinearLayout l = (LinearLayout) c.itemView;
            final int n = here.get(i);
            final Play.Episode e = episodes.get(n);
            String name = Episodes.name(e);
            Poster p = (Poster) l.getChildAt(0);
            p.still(name, e.pic == null || e.pic.isEmpty() ? null : e.pic, parts.part(e));
            ((TextView) l.getChildAt(1)).setText(name);
            ((TextView) l.getChildAt(2)).setText(note(e));
            p.setNextFocusUpId(up);
            p.setOnClickListener(v -> parts.start(TitleScreen.this, n, parts.resume(e)));
            p.setOnLongClickListener(v -> { app.go(new EpisodeScreen(app, parts, n)); return true; });
        }
        /** Names and days came later: only the words change, and the highlight stays. */
        void words() {
            for (int i = 0; i < list.getChildCount(); i++) {
                int at = list.getChildAdapterPosition(list.getChildAt(i));
                if (at < 0 || at >= here.size()) continue;
                Play.Episode e = episodes.get(here.get(at));
                ((TextView) ((ViewGroup) list.getChildAt(i)).getChildAt(1)).setText(Episodes.name(e));
                ((TextView) ((ViewGroup) list.getChildAt(i)).getChildAt(2)).setText(note(e));
            }
        }
        @Override public int getItemCount() { return here.size(); }
    }

    private String note(Play.Episode e) { TvDb.Watched w = parts.watched(e); return e.note(parts.done(e) ? "Watched" : parts.resume(e) > 0 ? Tv.minutes(w.left()) + " left" : ""); }

    // ---------------------------------------------------------------- focus

    @Override public void focusFirst() { buttons.getChildAt(0).requestFocus(); }
    @Override public void again() {
        Item now = Play.version(tv, item);
        if (now != from && versions.contains(now)) { from = now; if (item.kind == Item.SERIES) { fill(); season = -1; reload(); return; } }
        fill();
        if (item.kind == Item.SERIES && !episodes.isEmpty()) { season = -1; refresh(); }
    }
}
