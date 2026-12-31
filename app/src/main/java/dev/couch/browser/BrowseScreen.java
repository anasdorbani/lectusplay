package dev.couch.browser;

import android.annotation.SuppressLint;
import android.view.KeyEvent;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.TextView;

import androidx.recyclerview.widget.LinearLayoutManager;
import androidx.recyclerview.widget.RecyclerView;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.Set;

/** Movies or shows: the highlighted title large, rows by kind below. Choices are behind one icon. */
@SuppressLint("ViewConstructor")
final class BrowseScreen extends Page {
    static final String[] SORTS = {"Popular", "Newest added", "Name", "Rating", "Year"}, SORT_KEYS = {"popular", "new", "name", "rating", "year"};
    private static final String[] YEARS = {"Any", "2020s", "2010s", "2000s", "Older"}, RATINGS = {"Any", "6 and up", "7 and up", "8 and up"}, QUALITIES = {"Any", "4K", "HD"};
    /** Remembered while the app runs. */
    private static final class Filter { int sort = -1, year, rating, quality, lang; /** One of From.ALL, from 1. */ int from; boolean set() { return year + rating + quality + lang + from > 0; } }
    private static final Filter[] filters = {new Filter(), new Filter(), new Filter()};

    private final byte kind;
    private final Filter filter;
    private static final String START = "For you";
    private final LinearLayout hero, tool, meta, seek;
    private final TextView title, plot, choice, empty;
    private volatile List<Integer> kinds = new ArrayList<>();
    /** The row to come back to from "see all". */
    private int row, tile;
    private final RecyclerView list;
    private final Bones bones;
    private final Lists.Shelves shelves;
    private final Lists.Posters grid;
    private String chosen = START;
    private TvDb.Cat category;
    private Item shown;
    /** The title or the service that is highlighted. */
    private Object lit;
    private boolean started, wantsFocus;

    /** From Home: the page opens with what one streaming service has. */
    static void service(byte kind, int which) { Filter f = filters[kind] = new Filter(); f.from = which + 1; }

    BrowseScreen(MainActivity app, byte kind) {
        super(app, kind == Item.MOVIE ? "Movies" : "Shows");
        this.kind = kind;
        filter = filters[kind];
        backdrop(false);
        LinearLayout head = ui.line();
        head.addView(ui.title(kind == Item.MOVIE ? "Movies" : "Shows", 44));
        choice = ui.text("", 44, 600, Ui.DIM);
        choice.setLetterSpacing(-0.025f);
        Ui.oneLine(choice);
        choice.setMaxWidth(ui.px(1000));
        head.addView(choice, ui.lp(-2, -2, 20, 0));
        tool = ui.tool("Filter", R.drawable.ic_filter, 60, 0, this::filters);
        menu(tool);
        head.addView(tool, ui.lp(-2, 60, 16, 0));
        LinearLayout any = ui.tool("Surprise me", R.drawable.ic_dice, 60, 0, this::surprise);
        menu(any);
        head.addView(any, ui.lp(-2, 60, 8, 0));
        addView(head, ui.at(Ui.LEFT, 44, -2, 60));
        seek = seek(kind == Item.MOVIE ? "Movies" : "Shows", Ui.GLASS);
        seek.setNextFocusLeftId(any.getId());
        any.setNextFocusRightId(seek.getId());
        hero = ui.column();
        title = ui.title("", 76);
        title.setMaxLines(2);
        title.setEllipsize(android.text.TextUtils.TruncateAt.END);
        meta = ui.line();
        plot = ui.text("", 28, 500, Ui.SOFT);
        plot.setMaxLines(3);
        plot.setEllipsize(android.text.TextUtils.TruncateAt.END);
        plot.setLineSpacing(0, 1.2f);
        hero.addView(title, ui.lp(-1, -2, 0, 0));
        episode = ui.text("", 30, 600, Ui.TEXT);
        Ui.oneLine(episode);
        came = ui.text("", 26, 500, Ui.SOFT);
        Ui.oneLine(came);
        hero.addView(episode, ui.lp(-1, -2, 0, 10));
        hero.addView(came, ui.lp(-1, -2, 0, 2));
        news(null);
        hero.addView(meta, ui.lp(-1, 38, 0, 12));
        hero.addView(plot, ui.lp(-1, -2, 0, 14));
        addView(hero, ui.at(Ui.LEFT, 156, 960, -2));
        empty = ui.text("", 30, 500, Ui.SOFT);
        addView(empty, ui.at(Ui.LEFT, 480, 1200, -2));

        list = Lists.column(app);
        shelves = new Lists.Shelves(app, new ArrayList<>());
        shelves.focus = this::present;
        shelves.open = x -> { row = shelves.shelves.indexOf(x); wantsFocus = true; choose(x.name, null); };
        shelves.service = (s, at, press) -> {
            if (!press) { present(s); return; }
            for (int i = 0; i < shelves.shelves.size(); i++) if (shelves.shelves.get(i).from != null) row = i;
            tile = at;
            wantsFocus = true;
            filter.from = s.which + 1;
            refilter();
        };
        grid = new Lists.Posters(app, 213, 317, new ArrayList<>());
        grid.focus = this::present;
        Ui.clip(list);
        addView(list, ui.at(0, ROWS, -1, -1));
        bones = new Bones(app);
        addView(bones, ui.at(0, 0, -1, -1));
        load();
    }

    /** One well rated title that was not watched yet. */
    private void surprise() {
        tv.ask(() -> HomeRows.surprise(tv, kind), (t, why) -> {
            if (closed || app.screen() != this) return;
            if (t == null) app.say("Nothing here that you have not seen", R.drawable.ic_dice, 3000); else app.openTitle(t);
        });
    }

    @Override void changed() { load(); }
    private static final int ROWS = 520, GRID = 284;

    /** Rows have the highlighted title large above them; a grid has it in one line, for two rows of pictures. */
    private void room(boolean rows) {
        ((LayoutParams) list.getLayoutParams()).topMargin = ui.px(rows ? ROWS : GRID);
        ((LayoutParams) hero.getLayoutParams()).topMargin = ui.px(rows ? 156 : 146);
        ((LayoutParams) hero.getLayoutParams()).width = ui.px(rows ? 960 : 1400);
        title.setMaxLines(rows ? 2 : 1);
        Ui.gone(plot, !rows);
        list.requestLayout();
        grown = rows;
        back.plain = !rows;
        back.invalidate();
    }
    private boolean grown = true;

    /** Popular first when TMDB can say what is. */
    private int sort() { return filter.sort >= 0 ? filter.sort : app.discover.on() ? 0 : 1; }

    private List<Item> all() { return kind == Item.MOVIE ? tv.catalog.movies : tv.catalog.shows; }

    /** What is chosen now, beside the name of the page. */
    private void say() {
        StringBuilder b = new StringBuilder(category != null ? category.name : home() || chosen.equals("All") && filter.set() ? "" : chosen);
        for (String x : new String[]{filter.from > 0 ? From.ALL[filter.from - 1].name : "", filter.lang > 0 ? Titles.LANGS[filter.lang] : "", filter.quality > 0 ? QUALITIES[filter.quality] : "", filter.year > 0 ? YEARS[filter.year] : "", filter.rating > 0 ? RATINGS[filter.rating] : ""})
            if (!x.isEmpty()) b.append(b.length() == 0 ? "" : ", ").append(x);
        choice.setText(b);
        Ui.gone(choice, b.length() == 0);
    }

    /** The page as it opens: rows by kind. */
    private boolean home() { return chosen.equals(START) && category == null; }

    private void choose(String s, TvDb.Cat c) {
        if (s.equals(chosen) && c == category) return;
        chosen = s;
        category = c;
        load();
    }

    // ---------------------------------------------------------------- what to show

    private int asked;
    private void load() {
        final int mine = ++asked;
        final long began = System.nanoTime();
        final String s = chosen;
        final boolean front = home() && !filter.set();
        say();
        final TvDb.Cat c = category;
        final boolean first = list.getAdapter() == null || front != grown;      // nothing to keep looking at meanwhile
        if (!tv.ready || all().isEmpty() && tv.doing != null) { say(tv.doing == null ? "" : tv.doing + "\u2026"); shapes(true, tv.doing == null); return; }
        if (all().isEmpty()) { bones.stop(); say(kind == Item.MOVIE ? "This service has no movies." : "This service has no shows."); return; }
        if (first) { if (list.getAdapter() != null) list.setAdapter(null); shapes(front, true); }
        tv.ask(() -> front ? shelves() : Collections.singletonList(new Lists.Shelf(c != null ? c.name : s, null, sorted(s, c))), (l, why) -> {
            if (mine != asked || closed) return;
            if (l == null) { bones.stop(); return; }
            boolean had = list.hasFocus();
            empty.setText("");
            if (front != grown) room(front);
            if (front) {
                shelves.shelves = l;
                list.setLayoutManager(new LinearLayoutManager(app) {
                    /** The highlighted row always comes to the same place. */
                    @Override public boolean requestChildRectangleOnScreen(@androidx.annotation.NonNull RecyclerView v, @androidx.annotation.NonNull View row, @androidx.annotation.NonNull android.graphics.Rect r, boolean now, boolean seen) {
                        int d = getDecoratedTop(row) - getPaddingTop();
                        if (d == 0) return false;
                        if (now) v.scrollBy(0, d); else v.smoothScrollBy(0, d, new android.view.animation.DecelerateInterpolator(1.8f), 220);
                        return true;
                    }
                });
                list.setPadding(0, ui.px(8), 0, ui.px(1080 - ROWS - 8 - 400));
                list.setAdapter(shelves);
            } else {
                grid.items = l.get(0).items;
                grid.fresh = kind == Item.SERIES && (s.equals("New") || SORT_KEYS[sort()].equals("new"));
                if (grid.items.isEmpty()) say(filter.set() ? "Nothing matches." : "Nothing here yet.");
                list.setLayoutManager(Lists.grid(app, 7));
                list.setPadding(ui.px(Ui.LEFT - Poster.GAP), ui.px(20), ui.px(96 - Poster.GAP), ui.px(80));
                list.setAdapter(grid);
            }
            if ((!started || had || wantsFocus) && !menu.isOpen()) list.post(this::focusList);
            started = true;
            list.post(() -> list.post(() -> Tv.log("page " + kind + (front ? "" : " " + grid.items.size()) + " ready in " + (System.nanoTime() - began) / 1000000 + " ms", null)));
            bones.stop(hero, list);
            if (!front && !had && !grid.items.isEmpty()) { boolean w = wantsFocus; present(grid.items.get(0)); wantsFocus = w; }
            if (app.panel() != null) count();
            if (front) list.postDelayed(this::warm, 200);
        });
    }

    private void shapes(boolean rows, boolean title) {
        bones.clear();
        if (rows) { if (title) bones.hero(156); bones.shelf(ROWS + 12, 213, 317).shelf(ROWS + 412, 213, 120); }
        else { if (title) bones.box(Ui.LEFT, 160, 620, 62, 18).box(Ui.LEFT, 248, 400, 22, 11); for (int y = 0; y < 3; y++) for (int x = 0; x < 7; x++) bones.box(Ui.LEFT + Math.round(x * (1920 - Ui.LEFT - 96 + 2 * Poster.GAP) / 7f), GRID + 32 + y * 341, 213, 317, 18); }
        if (title) { this.title.setText(""); meta.removeAllViews(); plot.setText(""); }
        bones.start();
    }

    private void say(String s) {
        empty.setText(s);
        shelves.shelves = new ArrayList<>();
        grid.items = new ArrayList<>();
        list.setAdapter(null);
        title.setText("");
        meta.removeAllViews();
        plot.setText("");
        noPicture();
        if (findFocus() == null) focusFirst();
    }

    /** What this person watched or saved of one kind, the last first; and what of it goes on. */
    static List<Item> seen(MainActivity app, byte kind, List<Item> going) { return seen(app.tv, kind, going); }
    static List<Item> seen(Tv tv, byte kind, List<Item> going) {
        List<Item> seen = new ArrayList<>();
        Catalog c = tv.catalog;
        for (TvDb.Watched w : tv.db.recent(tv.who(), 60)) {
            if (w.kind != kind) continue;
            Item t = c.head(c.get(w.parent == null || w.parent.isEmpty() ? w.key : w.parent));
            if (t == null || seen.contains(t) || !tv.ok(t)) continue;
            seen.add(t);
            if (!w.done || kind == Item.SERIES) going.add(t);
        }
        for (TvDb.Saved s : tv.db.saved(tv.who(), TvDb.MINE)) { Item t = c.head(c.get(s.key)); if (t != null && t.kind == kind && !seen.contains(t)) seen.add(t); }
        return seen;
    }

    private List<Lists.Shelf> shelves() {
        List<Lists.Shelf> l = new ArrayList<>();
        List<Item> going = new ArrayList<>(), seen = seen(app, kind, going);
        Catalog c = tv.catalog;
        if (!going.isEmpty()) l.add(new Lists.Shelf("Continue", null, going));
        // The rest is there already: from the last update, and from what was matched when the app started.
        Catalog.Front f = c.front(kind);
        Discover.Rows r = app.discover.rows(kind);
        if (r.hot.size() > 2) l.add(new Lists.Shelf("Popular now", "This week", cut(r.hot)));
        if (f.on.size() > 1) { Lists.Shelf s = new Lists.Shelf("Services", null, new ArrayList<>()); s.from = f.on; l.add(Math.min(1, l.size()), s); }
        List<Item> out = new ArrayList<>(cut(r.out));
        if (kind == Item.SERIES) for (int i = out.size() - 1; i >= 0; i--) if (tv.news.old(out.get(i))) out.remove(i);
        if (out.size() > 2) l.add(new Lists.Shelf(kind == Item.MOVIE ? "Just released" : "New episodes", null, out));
        l.add(new Lists.Shelf(seen.isEmpty() ? "Best rated" : "For you", seen.isEmpty() ? null : "Because you watched " + seen.get(0).name, app.discover.forYou(seen, kind)));
        l.add(new Lists.Shelf("Added lately", null, f.fresh));
        if (kind == Item.SERIES) for (Lists.Shelf s : l) s.fresh = s.name.equals("New episodes") || s.name.equals("Added lately");
        kinds = f.kinds;
        for (int g : f.kinds) {
            java.util.Set<Item> x = new java.util.LinkedHashSet<>();
            if (r.types.get(g) != null) x.addAll(r.types.get(g));
            x.addAll(f.lately.get(g));
            if (x.isEmpty()) continue;
            Lists.Shelf s = new Lists.Shelf(Titles.GENRES[g], null, cut(new ArrayList<>(x)));
            s.all = "All " + Titles.GENRES[g].toLowerCase(java.util.Locale.ROOT);
            l.add(s);
        }
        this.seen = seen;
        return l;
    }

    private volatile List<Item> seen = new ArrayList<>();
    private static List<Item> cut(List<Item> l) { return l.subList(0, Math.min(40, l.size())); }

    private boolean warmed;
    /** Asks TMDB for all rows once, and shows them if the highlight has not moved on by then. */
    private void warm() {
        if (warmed || !app.discover.on()) return;
        warmed = true;
        List<Integer> genres = new ArrayList<>();
        for (int g : kinds) if (genres.size() < 14) genres.add(g);
        final Object at = lit;
        tv.ask(() -> app.discover.warm(kind, seen, genres), (any, why) -> { if (any != null && any && !closed && home() && (lit == at || at == null || !list.hasFocus())) load(); });
    }

    private List<Item> sorted(String s, TvDb.Cat c) {
        int g = java.util.Arrays.asList(Titles.GENRES).indexOf(s);
        List<Item> l = new ArrayList<>();
        for (Item t : all()) {
            if (s.equals("Adult") ? !t.adult : t.adult) continue;
            boolean in = c == null ? g < 0 || (t.genres >> g & 1) == 1 : false;
            if (c != null) for (Item v = t; v != null; v = v.next) in |= v.cat >= 0 && tv.catalog.cats.get(v.cat).id.equals(c.id) && v.service == c.service;
            if (in && fits(t)) l.add(t);
        }
        boolean popular = sort() == 0 && !s.equals("New") && c == null;
        Collections.sort(l, Catalog.order(s.equals("New") ? "new" : filter.from > 0 && filter.sort <= 0 ? "known" : sort() == 0 && !app.discover.on() ? "rating" : SORT_KEYS[sort()]));
        if (popular && app.discover.on()) {
            Set<Item> first = new java.util.LinkedHashSet<>(g >= 0 ? app.discover.type(kind, g, 5, true) : app.discover.popular(kind, true)), in = new java.util.HashSet<>(l);
            first.retainAll(in);
            l.removeAll(first);
            l.addAll(0, first);
        }
        return s.equals("New") && l.size() > 300 ? l.subList(0, 300) : l;
    }

    private boolean fits(Item t) {
        if (filter.from > 0 && (tv.catalog.from(t) >> filter.from - 1 & 1) == 0) return false;
        if (filter.year > 0 && !(filter.year == 1 ? t.year >= 2020 : filter.year == 2 ? t.year / 10 == 201 : filter.year == 3 ? t.year / 10 == 200 : t.year > 0 && t.year < 2000)) return false;
        if (filter.rating > 0 && t.rating < 5 + filter.rating) return false;
        if (filter.quality == 0 && filter.lang == 0) return true;
        for (Item v = t; v != null; v = v.next) if ((filter.quality == 0 || (filter.quality == 1 ? v.quality == 4 : v.quality >= 2)) && (filter.lang == 0 || v.lang == filter.lang)) return true;
        return false;
    }

    // ---------------------------------------------------------------- panels

    /** One line for each choice: left and right change it at once, OK shows all there is. */
    private void filters() { filters(null); }
    private void filters(String at) {
        final Catalog.Front f = tv.catalog.front(kind);
        final int[] n = f.langs, g = f.count;
        kinds = f.kinds;
        List<Integer> langs = new ArrayList<>();
        for (int i = 1; i < Titles.LANGS.length; i++) if (n[i] > 0) langs.add(i);
        Collections.sort(langs, (a, b) -> n[b] - n[a]);
        langs = new ArrayList<>(langs.subList(0, Math.min(12, langs.size())));
        langs.add(0, 0);
        String[] names = new String[langs.size()];
        for (int i = 0; i < names.length; i++) names[i] = i == 0 ? "Any" : Titles.LANGS[langs.get(i)];
        List<String> l = new ArrayList<>(), much = new ArrayList<>();
        for (String x : new String[]{START, "New", "All"}) { l.add(x); much.add(""); }
        for (int k : kinds) { l.add(Titles.GENRES[k]); much.add(Status.number(g[k])); }
        if (tv.adults()) { l.add("Adult"); much.add(""); }
        List<TvDb.Cat> cats = new ArrayList<>();
        for (TvDb.Cat c : tv.catalog.cats) if (c.kind == kind && !c.hidden && !c.adult && cats.size() < 400) cats.add(c);
        String[] own = new String[cats.size() + 1], many = new String[own.length];
        own[0] = "Any"; many[0] = "";
        for (int i = 1; i < own.length; i++) { TvDb.Cat c = cats.get(i - 1); own[i] = c.name; many[i] = Status.number(c.count); }

        List<SidePanel.Item> p = new ArrayList<>();
        final List<Integer> speak = langs;
        line(p, at, "Kind", l.toArray(new String[0]), much.toArray(new String[0]), category != null ? 2 : Math.max(0, l.indexOf(home() && filter.set() ? "All" : chosen)), i -> { if (l.get(i).equals("Adult")) app.needPin(() -> choose("Adult", null)); else choose(l.get(i), null); });
        List<From.Shown> on = f.on;
        String[] whose = new String[on.size() + 1], had = new String[whose.length];
        whose[0] = "Any"; had[0] = "";
        int whoseNow = 0;
        for (int i = 1; i < whose.length; i++) { From.Shown x = on.get(i - 1); whose[i] = x.from().name; had[i] = Status.number(x.count); if (x.which == filter.from - 1) whoseNow = i; }
        if (whose.length > 2) line(p, at, "Service", whose, had, whoseNow, i -> { filter.from = i == 0 ? 0 : on.get(i - 1).which + 1; refilter(); });
        if (own.length > 2) line(p, at, "Category", own, many, category == null ? 0 : cats.indexOf(category) + 1, i -> { if (i == 0) choose("All", null); else choose(cats.get(i - 1).name, cats.get(i - 1)); });
        if (names.length > 2) line(p, at, "Language", names, null, Math.max(0, langs.indexOf(filter.lang)), i -> { filter.lang = speak.get(i); refilter(); });
        line(p, at, "Quality", QUALITIES, null, filter.quality, i -> { filter.quality = i; refilter(); });
        line(p, at, "Year", YEARS, null, filter.year, i -> { filter.year = i; refilter(); });
        line(p, at, "Rating", RATINGS, null, filter.rating, i -> { filter.rating = i; refilter(); });
        line(p, at, "Sort by", SORTS, null, sort(), i -> { filter.sort = i; refilter(); });
        if (!home() || filter.set()) p.add(new SidePanel.Item("Clear", R.drawable.ic_erase, null, () -> { clear(); wantsFocus = true; }));
        app.openPanel("Filter", null, p, false);
        count();
    }

    private void line(List<SidePanel.Item> to, String at, String name, String[] all, String[] notes, int now, SidePanel.Pick pick) {
        final int[] i = {now};
        SidePanel.Item x = SidePanel.Item.shift(name, all[now], step -> { i[0] = Math.max(0, Math.min(all.length - 1, i[0] + step)); if (!all[i[0]].equals("Adult")) settle(250, () -> pick.on(i[0])); return all[i[0]]; });
        x.list = () -> {
            List<SidePanel.Item> l = new ArrayList<>();
            for (int k = 0; k < all.length; k++) {
                final int n = k;
                SidePanel.Item c = SidePanel.Item.check(all[k], notes == null ? null : notes[k], k == i[0], () -> { pick.on(n); if (!all[n].equals("Adult")) filters(name); });
                l.add(all[k].equals("Adult") ? c : c.keep());
            }
            app.openPanel(name, null, l, false);
            app.panel().up = () -> filters(name);
        };
        if (name.equals(at)) x.front();
        to.add(x);
    }

    private void clear() { filter.from = filter.year = filter.rating = filter.quality = filter.lang = 0; filter.sort = -1; chosen = START; category = null; load(); }

    private void refilter() { if (home() && !filter.set()) choose("All", null); else load(); }

    private void count() {
        final String s = chosen;
        final TvDb.Cat c = category;
        tv.ask(() -> sorted(s, c).size(), (n, why) -> { if (n != null && app.panel() != null) app.panel().note(Status.number(n) + (kind == Item.MOVIE ? n == 1 ? " movie" : " movies" : n == 1 ? " show" : " shows")); });
    }

    // ---------------------------------------------------------------- the highlighted title

    /** A service: how much is there, and what people watch on it, in front of a picture of that. */
    private void present(From.Shown s) {
        wantsFocus = false;
        news(null);
        shown = null;
        lit = s;
        removeCallbacks(deeper);
        title.setText(s.from().name);
        title.setTextSize(android.util.TypedValue.COMPLEX_UNIT_PX, ui.px(76));
        marks(ui, meta, Status.number(s.count) + (kind == Item.MOVIE ? " movies" : " shows"), null, 28);
        StringBuilder b = new StringBuilder();
        for (Item t : s.top) b.append(b.length() == 0 ? "" : ", ").append(t.name);
        plot.setText(b);
        ground(s.from().tone);
        settle(240, () -> {
            if (shown != null || closed) return;
            Item t = s.top.isEmpty() ? null : s.top.get(0);
            Discover.Card known = t == null ? null : app.discover.known(t);
            String[] m = t == null ? null : tv.db.more(t.id);
            if (known != null && known.wide != null) behind(known.wide, t.name); else if (m != null && m[0] != null && m[0].startsWith("http")) behind(m[0], t.name); else noPicture();
        });
    }

    private final TextView episode, came;
    private void news(News.New n) {
        episode.setText(n == null ? "" : n.words());
        came.setText(n == null ? "" : n.dates());
        Ui.gone(episode, n == null);
        Ui.gone(came, n == null || !grown || n.dates().isEmpty());
        if (n != null && !grown) episode.setText(n.words() + (n.dates().isEmpty() ? "" : ". " + n.dates()));
        plot.setMaxLines(n == null ? 3 : 2);
    }

    private void present(Item t) {
        wantsFocus = false;
        lit = t;
        // Among the new ones: which episode came, and when. The same show may stand in another row as well.
        boolean fresh = grown ? shelves.on != null && shelves.on.fresh : grid.fresh;
        if (!fresh || app.tv.news.of(t) == null) news(null);
        if (fresh) tv.news.want(t, n -> { if (lit == t && !closed) news(n); });
        if (t == shown) return;
        shown = t;
        title.setText(t.name);
        title.setTextSize(android.util.TypedValue.COMPLEX_UNIT_PX, ui.px(t.name.length() > 40 ? 52 : t.name.length() > 26 ? 60 : 76));
        marks(ui, meta, Tv.facts(t), t, 28);
        String[] m = tv.db.more(t.id);
        plot.setText(plotOf(m[3]));
        ground(ui.tone(t.name, m[0]));
        final Discover.Card known = app.discover.known(t);
        if (known != null && !known.about.isEmpty()) plot.setText(known.about);
        // While the highlight is moving only the words change; the picture follows once it rests.
        settle(240, () -> {
            if (shown != t || closed) return;
            final String own = known != null && known.wide != null ? known.wide : Jellyfin.wide(tv, t);
            final boolean had = own != null;
            if (had) behind(own, t.name); else if (m[0] != null && m[0].startsWith("http")) behind(m[0], t.name); else noPicture();
            final TvDb.Service s = tv.service(t.service);
            if (had) return;
            removeCallbacks(deeper);
            deeper = () -> {
                if (shown != t || closed) return;
                tv.ask(() -> {
                    JSONObject o = s == null || !s.tells() ? null : tv.sync.info(s, t).optJSONObject("info");
                    String wide = o == null ? null : backdrop(o);
                    return new String[]{o == null ? "" : Play.text(o, "plot"), wide != null ? wide : app.discover.art(t.kind, t.name, t.year, 0)};
                }, (o, why) -> {
                    if (shown != t || o == null || closed) return;
                    if (!o[0].isEmpty() && (known == null || known.about.isEmpty())) plot.setText(o[0]);
                    if (o[1] != null) behind(o[1], t.name);
                });
            };
            postDelayed(deeper, 450);
        });
    }

    private Runnable deeper = () -> { };

    /** The facts of a title, then small marks for what its versions offer: the best picture and the languages. */
    static void marks(Ui ui, LinearLayout l, String facts, Item t, int size) {
        l.removeAllViews();
        TextView f = ui.text(facts, size, 600, Ui.TEXT);
        Ui.oneLine(f);
        if (!facts.isEmpty()) l.addView(f, ui.lp(-2, -2, 0, 0));
        String[] m = t == null ? new String[]{"", ""} : t.marks();
        if (!m[0].isEmpty()) {
            TextView q = ui.text(m[0], 24, 700, Ui.TEXT);
            android.graphics.drawable.GradientDrawable g = ui.round(0, 8);
            g.setStroke(ui.px(2), 0x99FFFFFF);
            q.setBackground(g);
            q.setPadding(ui.px(10), ui.px(3), ui.px(10), ui.px(3));
            l.addView(q, ui.lp(-2, -2, facts.isEmpty() ? 0 : 20, 0));
        }
        if (!m[1].isEmpty()) l.addView(ui.text(m[1], 24, 600, Ui.SOFT), ui.lp(-2, -2, l.getChildCount() == 0 ? 0 : 18, 0));
    }

    static String plotOf(String about) { return about == null ? "" : about.indexOf('\n') >= 0 ? about.substring(0, about.indexOf('\n')) : about.split("\\. (?=[A-Z][a-z]+ [A-Z][a-z]+,)")[0]; }

    static String backdrop(JSONObject o) {
        Object b = o.opt("backdrop_path");
        String s = b instanceof JSONArray ? ((JSONArray) b).optString(0) : b instanceof String ? (String) b : "";
        return s.startsWith("http") ? s : null;
    }

    @Override public boolean key(KeyEvent e) {
        boolean over = e.getKeyCode() == KeyEvent.KEYCODE_DPAD_UP && list.hasFocus() && first();
        boolean down = e.getAction() == KeyEvent.ACTION_DOWN;
        if (over) { if (down && e.getRepeatCount() == 0) tool.requestFocus(); return true; }
        if (e.getKeyCode() == KeyEvent.KEYCODE_DPAD_DOWN && (seek.isFocused() || tool.isFocused())) { if (down && list.getChildCount() > 0) list.getChildAt(0).requestFocus(); return true; }
        if (e.getKeyCode() != KeyEvent.KEYCODE_MENU) return false;
        if (down && e.getRepeatCount() == 0) filters();
        return true;
    }

    /** Back first returns to the top of a long list. */
    @Override public boolean back() {
        if (list.hasFocus() && list.canScrollVertically(-1) && list.computeVerticalScrollOffset() > ui.px(500)) { focusList(); return true; }
        if (home() && !filter.set()) return false;
        clear();
        wantsFocus = true;
        return true;
    }

    /** The highlight is in the top row, so Up leads to the filter, with the search to its right. */
    private boolean first() {
        View v = list.getFocusedChild();
        int i = v == null ? -1 : list.getChildAdapterPosition(v);
        return i >= 0 && i < (grown ? 1 : 7);
    }

    private void focusList() {
        if (list.getAdapter() == null || list.getAdapter().getItemCount() == 0) { focusFirst(); return; }
        int at = grown ? Math.max(0, Math.min(row, list.getAdapter().getItemCount() - 1)) : 0;
        if (grown) row = 0;
        if (at == 0) list.scrollToPosition(0); else ((LinearLayoutManager) list.getLayoutManager()).scrollToPositionWithOffset(at, 0);
        list.post(() -> { View v = list.getLayoutManager() == null ? null : list.getLayoutManager().findViewByPosition(at); if (v == null) v = list.getChildAt(0); if (v == null) return; v.requestFocus(); int x = grown ? tile : 0; if (grown) tile = 0; if (x > 0 && at < shelves.shelves.size() && shelves.shelves.get(at).from != null) Lists.focus((RecyclerView) ((LinearLayout) v).getChildAt(1), x); });
    }

    @Override public void focusFirst() {
        if (list.getChildCount() > 0) list.getChildAt(0).requestFocus();
        else if (!tv.ready || tv.doing != null) rest();
        else tool.requestFocus();
    }

    @Override public void again() { if (home()) shown = null; }
}
