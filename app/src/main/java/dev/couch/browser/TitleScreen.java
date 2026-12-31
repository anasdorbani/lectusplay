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
import java.util.Map;

/** One movie, or one show with its seasons. */
@SuppressLint("ViewConstructor")
final class TitleScreen extends Page {
    /** Where the words begin, and how far down the page does. */
    private static final int LEFT = Ui.LEFT, TOP = 92;
    private final Item item;
    private final TextView plot, people, wait;
    /** Shapes for the story, and for the episodes or the films like this one. */
    private final Bones lines, tiles;
    private final LinearLayout meta, buttons;
    private LinearLayout seasons;
    private RecyclerView list;
    private final Season rows = new Season();
    private String trailer = "", poster;
    private List<Play.Episode> episodes = new ArrayList<>();
    private Map<String, TvDb.Watched> seen = new java.util.HashMap<>();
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
        LinearLayout page = ui.column(), left = ui.column();
        TextView title = ui.title(t.name, show ? t.name.length() > 36 ? 44 : t.name.length() > 26 ? 56 : 68 : t.name.length() > 32 ? 52 : t.name.length() > 24 ? 60 : t.name.length() > 17 ? 72 : 92);
        title.setMaxLines(show ? 1 : 2);
        title.setEllipsize(android.text.TextUtils.TruncateAt.END);
        left.addView(title);
        meta = ui.line();
        left.addView(meta, ui.lp(-1, 38, 0, show ? 8 : 12));
        plot = ui.text(BrowseScreen.plotOf(m[3]), show ? 26 : 28, 500, Ui.SOFT);
        plot.setMaxLines(show ? 2 : 3);
        plot.setEllipsize(android.text.TextUtils.TruncateAt.END);
        plot.setLineSpacing(0, 1.2f);
        android.widget.FrameLayout story = new android.widget.FrameLayout(app);
        story.addView(plot, new android.widget.FrameLayout.LayoutParams(-1, -2));
        lines = new Bones(app).words(0, 8, show ? 1000 : 900, show ? 2 : 3, 34);
        story.addView(lines, new android.widget.FrameLayout.LayoutParams(-1, ui.px(plot.length() > 0 ? 1 : show ? 70 : 104)));
        if (plot.length() == 0) lines.start();
        left.addView(story, ui.lp(-1, -2, 0, show ? 10 : 14));
        tiles = new Bones(app);
        people = ui.text("", 24, 500, Ui.SOFT);
        Ui.oneLine(people);
        left.addView(people, ui.lp(-1, -2, 0, show ? 8 : 12));
        marks = ui.line();
        if (app.discover.on()) left.addView(marks, ui.lp(-1, 38, 0, show ? 8 : 14));
        buttons = ui.line();
        wait = ui.text("", 28, 500, Ui.SOFT);
        setBackgroundColor(ground);
        backdrop(show);
        ground(ui.tone(t.name, poster));
        left.addView(buttons, ui.lp(-1, show ? 68 : 76, 0, show ? 16 : 26));
        page.addView(left, ui.lp(show ? 1200 : 1050, -2, LEFT, 0));
        if (show) {
            android.widget.HorizontalScrollView s = ui.strip(120);
            s.setPadding(ui.px(LEFT), 0, ui.px(96), 0);
            seasons = ui.line();
            s.addView(seasons);
            page.addView(s, ui.lp(-1, 56, 0, 18));
            android.widget.FrameLayout f = new android.widget.FrameLayout(app);
            f.setClipChildren(false);
            list = Lists.make(app, new LinearLayoutManager(app, LinearLayoutManager.HORIZONTAL, false));
            list.setPadding(ui.px(LEFT - Poster.GAP), 0, ui.px(96), 0);
            list.setAdapter(rows);
            f.addView(list, new android.widget.FrameLayout.LayoutParams(-1, -1));
            f.addView(wait, ui.at(LEFT, 24, 1200, -2));
            f.addView(tiles, new android.widget.FrameLayout.LayoutParams(-1, -1));
            page.addView(f, ui.lp(-1, 324, 0, 8));
            addView(page, ui.at(0, TOP + 80, -1, -2));
            for (int i = 0; i < 5; i++) { int x = LEFT + i * 408; tiles.box(x, 12, 384, 216, 18).box(x, 246, 270, 20, 10).box(x, 280, 120, 20, 10); }
            tiles.start();
        } else {
            addView(page, ui.at(0, TOP + 10, -1, -2));
            addView(ui.text("More like this", 28, 600, Ui.TEXT), ui.at(LEFT, 712, -2, -2));
            RecyclerView more = Lists.make(app, new LinearLayoutManager(app, LinearLayoutManager.HORIZONTAL, false));
            more.setPadding(ui.px(LEFT - Poster.GAP), 0, ui.px(96), 0);
            addView(more, ui.at(0, 750, -1, 300));
            addView(tiles.tiles(LEFT, 12, 180, 268, 9), ui.at(0, 750, -1, 300));
            tiles.start();
            tv.ask(() -> alike(), (l, why) -> { if (closed) return; if (l != null) more.setAdapter(new Lists.Posters(app, 180, 268, l)); tiles.stop(more); });
        }
        facts("");
        final Discover.Card known = app.discover.known(t);
        final String wide = known != null && known.wide != null ? known.wide : Jellyfin.wide(tv, from);
        if (wide != null) { sure = true; behind(wide, t.name); } else behind(poster, t.name);
        fill();
        load();
    }

    /** With one version its marks stand here; with more, the button of versions says it. */
    private void facts(String more) {
        String f = Tv.facts(item);
        BrowseScreen.marks(ui, meta, f + (f.isEmpty() || more.isEmpty() ? "" : ", ") + more, versions.size() > 1 ? null : item, 28);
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
                describe(Play.text(o, "plot"), Play.text(o, "genre"), o.optInt("duration_secs"), Play.text(o, "director"), Play.text(o, "cast"));
                trailer = Play.text(o, "youtube_trailer");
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
            tv.ask(() -> Play.dates(tv, item, l, true), (any, no) -> { if (any != null && any && !closed && episodes == l) rows.words(); });
        });
    }

    /** A wide picture is there already, better than the poster. */
    private boolean sure;
    private final long began = System.nanoTime();

    boolean hasTrailer() { return item.kind == Item.MOVIE || !trailer.isEmpty(); }

    private int length, count;
    private String kinds = "";

    private void about() {
        String m = length > 0 && item.kind == Item.MOVIE ? Tv.minutes(length) : count > 0 ? count + (count == 1 ? " season" : " seasons") : "";
        facts(m + (m.isEmpty() || kinds.isEmpty() ? "" : ", ") + kinds);
    }

    private String cast = "";

    /** The story is there, or there is none. */
    private void told() {
        if (!lines.on()) return;
        lines.stop(plot);
        lines.getLayoutParams().height = ui.px(1);
        lines.requestLayout();
    }

    private void describe(String p, String genre, int secs, String director, String actors) {
        if (!p.isEmpty()) { plot.setText(p); told(); }
        if (secs > 0) length = secs;
        if (item.genres == 0 && !genre.isEmpty()) kinds = genre.toLowerCase(java.util.Locale.ROOT);
        about();
        if (!actors.isEmpty()) cast = actors;
        String[] a = cast.split("\\s*,\\s*");
        String who = a.length == 0 || a[0].isEmpty() ? "" : a.length == 1 ? a[0] : a[0] + " and " + a[1];
        String d = director.isEmpty() ? "" : "Directed by " + director.split("\\s*,\\s*")[0];
        if (!d.isEmpty() || !who.isEmpty()) people.setText(d.isEmpty() ? "With " + who : who.isEmpty() ? d : d + ", with " + who);
    }

    /** Lets search find this title by its story and its actors from now on. */
    private void remember(JSONObject o) {
        String about = Sync.about(Play.text(o, "plot"), Play.text(o, "cast"), Play.text(o, "director"));
        if (about.length() > 10) tv.ask(() -> { if (tv.db.more(item.id)[3] == null) tv.db.about(item.id, about); return null; }, null);
    }

    private Discover.Scores scores;
    private final LinearLayout marks;

    private void online(String id) {
        if (!app.discover.on()) { told(); return; }
        if (!sure && item.kind == Item.SERIES) tv.ask(() -> app.discover.art(item.kind, item.name, item.year, 0), (w, why) -> { if (w != null && !sure && !closed) { sure = true; behind(w, item.name); } });
        tv.ask(() -> { int n = id != null && id.matches("[1-9]\\d{0,8}") ? Integer.parseInt(id) : app.discover.id(item, true); return app.discover.details(item.kind, n); }, (o, why) -> {
            if (closed) return;
            if (o != null) more(o);
            tv.ask(() -> app.discover.scores(item.kind, item.name, item.year, null, o), (s, no) -> {
                if (closed) return;
                if (s == null) { told(); return; }
                scores = s;
                if (plot.getText().length() == 0) plot.setText(s.about);
                told();
                ui.marks(marks, s.marks, 6, item.kind == Item.SERIES ? 28 : 34);
                fill();
            });
        });
    }

    private void more(JSONObject o) {
        StringBuilder c = new StringBuilder();
        String director = "";
        JSONObject cr = o.optJSONObject("credits");
        JSONArray ca = cr == null ? null : cr.optJSONArray("cast"), w = cr == null ? null : cr.optJSONArray("crew");
        for (int i = 0; ca != null && i < Math.min(8, ca.length()); i++) c.append(i > 0 ? ", " : "").append(ca.optJSONObject(i).optString("name"));
        for (int i = 0; w != null && i < w.length(); i++) if ("Director".equals(w.optJSONObject(i).optString("job"))) { director = w.optJSONObject(i).optString("name"); break; }
        describe(Play.text(o, "overview"), "", o.optInt("runtime") * 60, director, c.toString());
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
        int h = item.kind == Item.MOVIE ? 76 : 68;
        if (item.kind == Item.MOVIE) {
            int at = resume();
            add("play", ui.button(at > 30 ? "Resume" : "Play", R.drawable.ic_play, h, Ui.CHOSEN, () -> play(at > 30 ? at : 0)), h);
            if (at > 30) add("again", ui.tool("Start again", R.drawable.ic_reload, h, Ui.GLASS, () -> play(0)), h);
        } else if (next >= 0 && next < episodes.size()) {
            Play.Episode e = episodes.get(next);
            TvDb.Watched w = watched(e);
            boolean part = w != null && !w.done && w.pos > 30;
            add("play", ui.button((part ? "Resume " : "Play ") + e.place().toLowerCase(java.util.Locale.ROOT), R.drawable.ic_play, h, Ui.CHOSEN, () -> start(next, part ? w.pos : 0)), h);
        }
        if (versions.size() > 1) add("version", version(h), h);
        if (hasTrailer()) add("trailer", ui.tool("Trailer", R.drawable.ic_trailer, h, Ui.GLASS, this::trailer), h);
        boolean in = tv.db.has(tv.who(), TvDb.MINE, item.key());
        add("save", ui.tool(in ? "Saved" : "Save", in ? R.drawable.ic_heart_full : R.drawable.ic_heart, h, Ui.GLASS, () -> { app.save(item, TvDb.MINE); fill(); }), h);
        if (scores != null && scores.any()) add("reviews", ui.tool("Reviews", R.drawable.ic_list, h, Ui.GLASS, () -> app.go(new ReviewsScreen(app, item.name, ui.tone(item.name, poster), scores))), h);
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

    private TvDb.Watched watched(Play.Episode e) { return seen.get(e.season + "x" + e.num); }
    private void start(int n, int at) {
        Item last = Play.last(tv, item);
        if (last == null || last == from) { app.watch(Play.episode(tv, item, from, episodes, n).ask(), at * 1000L); return; }
        final List<Play.Episode> all = episodes;
        app.say("Opening\u2026", R.drawable.ic_play, 6000);
        tv.ask(() -> Play.wanted(tv, item, from, all, n), (p, why) -> {
            if (closed || app.screen() != this) return;
            app.hush();
            if (p != null) app.watch(p.ask(), at * 1000L);
        });
    }

    /** Opened from the new episodes: the page starts at the one that came. */
    private News.New aim;
    void aim(News.New n) { aim = n; }

    private void refresh() {
        seen = Play.seen(tv, item);
        // The episode to go on with: after the last one watched.
        long last = 0;
        next = 0;
        while (next < episodes.size() - 1 && episodes.get(next).season == 0) next++;      // nobody begins with the specials
        if (episodes.get(next).season == 0) next = 0;
        for (int i = 0; i < episodes.size(); i++) {
            TvDb.Watched w = watched(episodes.get(i));
            if (w != null && w.time > last) { last = w.time; next = w.done && i + 1 < episodes.size() ? i + 1 : i; }
        }
        List<Integer> nums = new ArrayList<>();
        for (Play.Episode e : episodes) if (!nums.contains(e.season)) nums.add(e.season);
        boolean first = season < 0, on = seasons.hasFocus();
        if (first || !nums.contains(season)) season = first && aim != null && nums.contains(aim.to) ? aim.to : episodes.get(next).season;
        seasons.removeAllViews();
        for (int n : nums) {
            int all = 0, done = 0;
            for (Play.Episode e : episodes) if (e.season == n) { all++; TvDb.Watched w = watched(e); if (w != null && w.done) done++; }
            String name = n == 0 ? "Specials" : "Season " + n;
            TextView t = ui.pill(done == all ? name + ", watched" : done > 0 ? name + ", " + done + " of " + all : nums.size() == 1 ? name + ", " + all + (all == 1 ? " episode" : " episodes") : name, 56, 26, 0, Ui.SOFT, () -> { season = n; showSeason(0, true); mark(); });
            t.setTag(n);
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

    private void paint(TextView t, boolean on) { t.setBackground(ui.round(on ? Ui.HI : (int) t.getTag() == season ? Ui.CHOSEN : 0, 28)); t.setTextColor(on ? Ui.ON : Ui.SOFT); }
    private void mark() {
        for (int i = 0; i < seasons.getChildCount(); i++) { TextView v = (TextView) seasons.getChildAt(i); paint(v, v.isFocused()); }
        wire();
    }

    private List<Integer> here() { List<Integer> l = new ArrayList<>(); for (int i = 0; i < episodes.size(); i++) if (episodes.get(i).season == season) l.add(i); return l; }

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
            l.addView(new Poster(app, 384, 216), new LinearLayout.LayoutParams(-2, -2));
            TextView a = ui.text("", 24, 600, Ui.TEXT), b = ui.text("", 24, 500, Ui.DIM);
            Ui.oneLine(a);
            Ui.oneLine(b);
            l.addView(a, ui.lp(384, -2, Poster.GAP, 6));
            l.addView(b, ui.lp(384, -2, Poster.GAP, 4));
            l.setLayoutParams(new RecyclerView.LayoutParams(-2, -2));
            return new Lists.Cell(l);
        }
        @Override public void onBindViewHolder(@NonNull Lists.Cell c, int i) {
            LinearLayout l = (LinearLayout) c.itemView;
            final int n = here.get(i);
            final Play.Episode e = episodes.get(n);
            final TvDb.Watched w = watched(e);
            boolean part = w != null && !w.done && w.pos > 30;
            String name = name(e);
            Poster p = (Poster) l.getChildAt(0);
            p.set(name, e.pic == null || e.pic.isEmpty() ? poster : e.pic, w != null && w.done ? 1 : part && w.len > 0 ? w.pos / (float) w.len : 0);
            ((TextView) l.getChildAt(1)).setText(name);
            ((TextView) l.getChildAt(2)).setText(e.note(w != null && w.done ? "Watched" : part ? Tv.minutes(w.left()) + " left" : ""));
            p.setNextFocusUpId(up);
            p.setOnClickListener(v -> start(n, part ? w.pos : 0));
            p.setOnLongClickListener(v -> { episodeOptions(name, e, n, w); return true; });
        }
        /** Names and days came later: only the words change, and the highlight stays. */
        void words() {
            for (int i = 0; i < list.getChildCount(); i++) {
                int at = list.getChildAdapterPosition(list.getChildAt(i));
                if (at < 0 || at >= here.size()) continue;
                Play.Episode e = episodes.get(here.get(at));
                TvDb.Watched w = watched(e);
                ((TextView) ((ViewGroup) list.getChildAt(i)).getChildAt(1)).setText(name(e));
                ((TextView) ((ViewGroup) list.getChildAt(i)).getChildAt(2)).setText(e.note(w != null && w.done ? "Watched" : w != null && w.pos > 30 ? Tv.minutes(w.left()) + " left" : ""));
            }
        }
        @Override public int getItemCount() { return here.size(); }
    }

    private static String name(Play.Episode e) { return e.num + ". " + (e.title.isEmpty() ? "Episode " + e.num : e.title); }

    private void episodeOptions(String name, Play.Episode e, int n, TvDb.Watched w) {
        List<SidePanel.Item> o = new ArrayList<>();
        o.add(new SidePanel.Item("Play from the start", R.drawable.ic_play, null, () -> start(n, 0)));
        o.add(new SidePanel.Item(w != null && w.done ? "Mark as not watched" : "Mark as watched", R.drawable.ic_check, null, () -> {
            if (w != null && w.done) { for (Item v = item; v != null; v = v.next) for (TvDb.Watched x : tv.db.parts(tv.who(), v.key()).values()) if (Play.place(x).equals(e.season + "x" + e.num)) tv.db.unwatch(tv.who(), x.key); } else watchedNow(e);
            refresh();
        }));
        o.add(new SidePanel.Item("Mark everything up to here", R.drawable.ic_check, null, () -> { for (int k = 0; k <= n; k++) watchedNow(episodes.get(k)); refresh(); }));
        String day = Tv.day(e.day), about = (day.isEmpty() ? "" : "Released " + day + ". ") + (e.plot == null ? "" : e.plot);
        app.openPanel(name, about.isEmpty() ? null : about.trim(), o);
    }

    private void watchedNow(Play.Episode e) {
        TvDb.Watched w = new TvDb.Watched();
        w.key = e.key(item); w.parent = item.key(); w.title = item.name; w.sub = e.place(); w.icon = poster; w.kind = Item.SERIES; w.len = w.pos = e.secs; w.time = System.currentTimeMillis(); w.done = true;
        tv.db.watch(tv.who(), w);
    }

    // ---------------------------------------------------------------- focus

    @Override public void focusFirst() { buttons.getChildAt(0).requestFocus(); }
    @Override public void again() {
        Item now = Play.version(tv, item);
        if (now != from && versions.contains(now)) { from = now; if (item.kind == Item.SERIES) { fill(); season = -1; reload(); return; } }
        fill();
        if (item.kind == Item.SERIES && !episodes.isEmpty()) { season = -1; refresh(); }
    }
}
