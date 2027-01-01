package dev.couch.browser;

import android.graphics.Color;
import android.graphics.Outline;
import android.view.Gravity;
import android.view.KeyEvent;
import android.view.View;
import android.view.ViewGroup;
import android.view.ViewOutlineProvider;
import android.view.animation.DecelerateInterpolator;
import android.view.animation.LinearInterpolator;
import android.widget.FrameLayout;
import android.widget.HorizontalScrollView;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;

import androidx.annotation.NonNull;
import androidx.media3.common.util.UnstableApi;
import androidx.recyclerview.widget.LinearLayoutManager;
import androidx.recyclerview.widget.RecyclerView;

import dev.couch.browser.HomeRows.Entry;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/**
 * Home: artwork of the highlighted title fills the screen. New titles come first and change by themselves, then rows of what was watched, channels and suggestions.
 * What was watched is read when the page opens; the other rows were made ready before (HomeRows) or come in a moment later, without moving the highlight.
 * The Websites section is the same page with sites on it instead.
 * Only the rows near the highlight exist as views.
 */
@UnstableApi
final class HomeScreen extends Page implements MainActivity.Shows {
    /** Where the highlight was: row and tile, or "f" for the featured title. */
    static String lastFocused, lastSite;
    private static int lastPlace;
    /** The Websites section. */
    final boolean web;
    /** Rows for this kind of person, or null while there are none. */
    private final List<Discover.Row> suggested;
    private static int slide;
    /** Until somebody moves, a featured title that arrives late still takes first place. */
    static boolean moved;

    /** Where the highlighted row stands, and where the first one does below the new titles, which stand higher for that. */
    private static final int TOP = 592, FEATURED = 628, HIGHER = 106, HEAD = 36, CHIPS = 58, GAP = 16;

    /** A row: what is in it, where it is on the page, and its views as long as it is near. */
    private final class Rail {
        final String name, note;
        final int type;
        final List<Entry> all;
        /** The languages above it. */
        List<Groups.Sub> langs = java.util.Collections.emptyList();
        View head;
        RecyclerView list;
        HorizontalScrollView chips;
        /** Where it begins, on the 1920 canvas, and which tile was highlighted. */
        int y, place;
        Rail(HomeRows.Row r) { this(r.name, r.note, r.type, r.all); }
        Rail(String name, String note, int type, List<Entry> all) { this.name = name; this.note = note; this.type = type; this.all = new ArrayList<>(all); }
        int head() { return type == HomeTile.PILL ? 0 : langs.isEmpty() ? HEAD : CHIPS; }
        int high() { return head() + GAP + HomeTile.H[type] + 2 * Poster.GAP; }

        void fill() {
            if (list != null) return;
            LinearLayout h = ui.line();
            if (type != HomeTile.PILL) h.addView(ui.text(name, 28, 600, Ui.TEXT), ui.lp(-2, -2, 0, 0));
            if (note != null) h.addView(ui.text(note, 24, 500, Ui.SOFT), ui.lp(-2, -2, 18, 0));
            if (!langs.isEmpty()) h.addView(chips = chips(this), ui.lp(-2, CHIPS, 28, 0));
            head = h;
            list = Lists.make(app, new LinearLayoutManager(app, LinearLayoutManager.HORIZONTAL, false));
            LinearLayoutManager m = (LinearLayoutManager) list.getLayoutManager();
            m.setInitialPrefetchItemCount(6);
            m.setRecycleChildrenOnDetach(true);
            list.setRecycledViewPool(pool);
            list.setPadding(ui.px(Ui.LEFT - Poster.GAP), 0, ui.px(96), 0);
            rows.addView(head, ui.at(Ui.LEFT, 0, -2, head()));
            rows.addView(list, ui.at(0, 0, -1, HomeTile.H[type] + 2 * Poster.GAP));
            boolean on = seen(this);
            for (View v : new View[]{head, list}) { v.setSelected(on); v.setAlpha(on ? 1 : 0); }
            put();
            list.setAdapter(new Tiles(this));
            if (place > 0) list.scrollToPosition(place);
        }
        void put() { if (list == null) return; head.setTranslationY(ui.px(y)); list.setTranslationY(ui.px(y + head() + GAP)); }
        void drop() { if (list == null || list.hasFocus() || head.hasFocus()) return; rows.removeView(head); rows.removeView(list); list.setAdapter(null); head = null; list = null; chips = null; }
        /** From what was watched, and so read by the page itself. */
        boolean own;
        boolean holds() { return list != null && (list.hasFocus() || head.hasFocus()); }
    }
    private final RecyclerView.RecycledViewPool pool = new RecyclerView.RecycledViewPool();

    private Rail rail(String name) { for (Rail r : rails) if (r.name.equals(name)) return r; return null; }

    private final FrameLayout art, live;
    private final ImageView cardIcon;
    private final TextView noPicture, badge, title, detail, story;
    /** First start: two more posters beside the one in the background. */
    private final ImageView[] wall = new ImageView[2];
    private final FrameLayout rows;
    private final LinearLayout words, marks;
    private final List<Rail> rails = new ArrayList<>();
    private final List<Entry> featured = new ArrayList<>();
    /** The buttons below a new title, and the marks of how many there are. */
    private LinearLayout feature, dots;
    private View play;
    private HomeRows ready;
    private Entry at;
    private int line = -2;

    /** Live TV as it opens: what is live now fills the screen, then what comes, then the channels. Null on the other pages. */
    private List<Entry> events;
    private final boolean apart;
    private static String lastEvent;

    HomeScreen(MainActivity app, boolean web) { this(app, web, null); }
    HomeScreen(MainActivity app, boolean web, List<Entry> events) {
        super(app, web ? "Websites" : events != null ? "Live TV" : "Home");
        this.web = web;
        this.events = events;
        apart = web || events != null;
        List<Discover.Row> all = app.discover.home;
        suggested = all != null && app.discover.homeKids == tv.me().kids ? all : null;
        backdrop(false);

        art = new FrameLayout(app);
        art.setClipToOutline(true);
        art.setOutlineProvider(new ViewOutlineProvider() {
            @Override public void getOutline(View v, Outline o) { o.setRoundRect(0, 0, v.getWidth(), v.getHeight(), ui.px(28)); }
        });
        art.setVisibility(INVISIBLE);
        cardIcon = new ImageView(app);
        cardIcon.setScaleType(ImageView.ScaleType.FIT_CENTER);
        art.addView(cardIcon, new LayoutParams(ui.px(200), ui.px(200), Gravity.CENTER));
        noPicture = ui.text("", 28, 600, Ui.SOFT);
        noPicture.setGravity(Gravity.CENTER);
        art.addView(noPicture, new LayoutParams(-1, -1));
        live = new FrameLayout(app);
        live.setDescendantFocusability(FOCUS_BLOCK_DESCENDANTS);
        live.setAlpha(0);
        art.addView(live, new LayoutParams(-1, -1));
        addView(art, ui.at(988, 100, 836, 470));                      // 16:9, so the whole page shows

        LinearLayout hero = words = ui.column();
        hero.setGravity(Gravity.BOTTOM);
        badge = ui.text("", 25, 600, Ui.LINE);
        Ui.oneLine(badge);
        hero.addView(badge, ui.lp(-1, -2, 0, 0));
        title = ui.title("", 88);
        title.setMaxLines(2);
        title.setEllipsize(android.text.TextUtils.TruncateAt.END);
        hero.addView(title, ui.lp(-1, -2, 0, 10));
        detail = ui.text("", 28, 600, Ui.TEXT);
        Ui.oneLine(detail);
        hero.addView(detail, ui.lp(-1, -2, 0, 16));
        marks = ui.line();
        marks.setVisibility(GONE);
        hero.addView(marks, ui.lp(-1, 32, 0, 16));
        story = ui.text("", 28, 500, Ui.SOFT);
        story.setMaxLines(2);
        story.setEllipsize(android.text.TextUtils.TruncateAt.END);
        story.setLineSpacing(0, 1.2f);
        hero.addView(story, ui.lp(-1, -2, 0, 14));
        addView(hero, ui.at(Ui.LEFT, 64, 800, 476));

        rows = new FrameLayout(app);
        rows.setClipChildren(false);
        addView(rows, ui.at(0, 0, -1, 7000));
        pool.setMaxRecycledViews(HomeTile.POSTER, 24);
        if (web) { sites(); pages(); }
        else if (events != null) events();
        else if (tv.services.isEmpty()) { start(); own(); if (app.discover.on() && app.discover.homeOld() && tv.seated()) app.loadSuggestions(); }
        else {
            if (app.discover.on() && app.discover.homeOld() && tv.seated()) app.loadSuggestions();
            if (tv.seated()) { app.loadOwnSoon(); new AutoBackup(app).look(); }
            ready = app.discover.rowsOfHome.now();
            own();
            if (ready != null) { for (HomeRows.Row r : ready.rows.values()) if (!(r = fresh(r)).all.isEmpty()) rails.add(new Rail(r)); feature(); } else some();
            sort();
            Sync.Problem no = tv.first() == null ? null : tv.troubles.get(tv.first().id);
            if (no != null && empty() && tv.ready && tv.doing == null && tv.catalog.isEmpty()) broken(no);
            app.discover.rowsOfHome.refresh(watched, () -> { View s = app.screen(); if (s instanceof HomeScreen) ((HomeScreen) s).weave(false); else if (s instanceof WhoScreen) ((WhoScreen) s).weave(); });
        }
        stand();
        if (!apart) postDelayed(crests, 1200);
    }
    private final Runnable crests = () -> { Rail r = rail(HomeRows.SPORT); if (r != null && !closed) badges(r.all); };

    /** What was begun or watched, also a moment ago: the rows may be from before that, and it is not suggested any more. */
    private final Works.Once begun = new Works.Once();
    private HomeRows.Row fresh(HomeRows.Row r) {
        if (!HomeRows.SUGGESTED.contains(r.name)) return r;
        List<Entry> l = new ArrayList<>();
        for (Entry e : r.all) if (!begun.has(e)) l.add(e);
        return l.size() == r.all.size() ? r : new HomeRows.Row(r.name, r.note, r.type, l);
    }

    /** In the order they always have; a row that has no place in it keeps its own. */
    private void sort() {
        java.util.Collections.sort(rails, (a, b) -> place(a) - place(b));
        for (Rail r : rails) if (r.name.equals(HomeRows.NOW)) r.langs = ready == null ? java.util.Collections.emptyList() : Regions.of(tv);
    }
    /** The rows that stand here now, from the top. */
    List<String> lines() { List<String> l = new ArrayList<>(); for (Rail r : rails) l.add(r.name); return l; }
    private int place(Rail r) { int i = HomeRows.ORDER.indexOf(r.name), n = i >= 0 ? -1 : OwnLists.place(app.tv, r.name); return n >= 0 ? HomeRows.ORDER.indexOf(HomeRows.SHOWS) * 100 + 1 + n : (i < 0 ? HomeRows.ORDER.size() : i) * 100; }
    private void stand() { int y = 0; for (Rail r : rails) { r.y = y; r.put(); y += r.high() + 26; } }

    /** Some channels, for the moment until the rows are made. */
    private void some() {
        List<Entry> l = new ArrayList<>();
        for (Item t : tv.catalog.channels) { if (l.size() == 12) break; if (tv.ok(t) && !t.adult && (!tv.me().kids || (t.genres & (Titles.KIDS | Titles.FAMILY)) != 0)) l.add(HomeRows.channel(tv, t)); }
        if (!l.isEmpty()) rails.add(new Rail(HomeRows.NOW, null, HomeTile.CHANNEL, l));
    }

    /** The rows are made, or made anew: they come in around the highlight, which stays where it is. Until somebody pressed a key it goes to the best place. `under`: this page still waits below "Who's watching?", which keeps the highlight. */
    void weave(boolean under) {
        HomeRows now = app.discover.rowsOfHome.now();
        if (closed || apart || now == null || now == ready || tv.services.isEmpty()) return;
        if (empty() && !under) { if (now.rows.isEmpty() && now.hero.isEmpty()) ready = now; else app.redrawHome(this); return; }
        ready = now;
        final Rail here = line >= 0 && line < rails.size() ? rails.get(line) : null;
        final boolean held = here != null && here.holds(), mine = findFocus() == null || held || feature != null && feature.hasFocus();
        Map<String, Rail> had = new HashMap<>();
        for (Rail r : rails) had.put(r.name, r);
        rails.clear();
        for (HomeRows.Row r : now.rows.values()) {
            if ((r = fresh(r)).all.isEmpty()) continue;
            Rail x = had.remove(r.name);
            // The row with the highlight stays as it is while somebody uses it.
            if (x != null && (x == here && touched || same(x.all, r.all) && x.langs.isEmpty() == !r.name.equals(HomeRows.NOW))) rails.add(x);
            else { if (x != null) away(x); rails.add(new Rail(r)); }
        }
        for (Rail x : had.values()) if (x.own || x == here && touched) rails.add(x); else away(x);
        Rail keep = here != null && rails.contains(here) ? here : null;
        sort();
        stand();
        boolean first = feature == null;
        if (first) feature();
        line = -2;
        if (under) { at = null; ready(); return; }
        if (touched || !mine) shift(keep != null ? rails.indexOf(keep) : feature != null && here == null ? -1 : 0);
        else { if (wish != null) lastFocused = wish; focusFirst(); }
        if (at == null) postDelayed(filled, 300);
        wish = null;
        arrived();
    }
    private void away(Rail x) { if (x.list == null) return; rows.removeView(x.head); rows.removeView(x.list); x.head = null; x.list = null; }
    private static boolean same(List<Entry> a, List<Entry> b) {
        if (a.size() != b.size()) return false;
        for (int i = 0; i < a.size(); i++) if (!a.get(i).key.equals(b.get(i).key)) return false;
        return true;
    }
    /** Somebody pressed a key on this page; and where the highlight belongs, when that row is still to come. */
    private boolean touched;
    private String wish;

    /** A film with a bell came into the lists: said once. */
    private void arrived() {
        String s = apart || !tv.seated() ? null : app.discover.soon.arrived();
        if (s != null) app.say(s + " is here. You can watch it now", R.drawable.ic_bell, 6000);
    }

    // ---------------------------------------------------------------- what is on the page

    /** The sport that Live TV shows alone, or "" for all of them. */
    static String sport = "";
    private static final String SPORTS = "Sports";

    private Scores.Score score(Entry e) { return tv.scores.of(e.label, e.note, e.sport, e.airing.show.start); }
    /** The competition: what the scoreboard says, otherwise the guide. */
    private String cup(Entry e) { Scores.Score s = score(e); return s != null && !s.league.isEmpty() ? s.league : e.sub.equals(e.sport) ? "" : e.sub; }
    private static String sportOf(Entry e) { return e.sport.isEmpty() ? "Other" : e.sport; }

    /** The sports to choose from, what is live, what comes today by sport or by competition, the channels, then the coming days. */
    private void events() {
        List<Entry> live = arrange();
        for (Entry e : live) if (featured.size() < 6) featured.add(e);
        if (featured.isEmpty() && !events.isEmpty()) featured.add(events.get(0));
        slide = 0;
        feature();
        badges(events);
        post(scored);
    }
    /** What a sport has to show: the one that is live, otherwise the next. */
    private void preview(String of) {
        Entry best = null;
        for (Entry x : events) if (of.equals("All sports") || sportOf(x).equals(of)) { if (best == null || onAir(x) && !onAir(best)) best = x; }
        if (best != null) present(best);
    }
    /** A match that the guide and the name of a channel call differently is one match, when the scoreboard says so. */
    private static List<Entry> once(Tv tv, List<Entry> l) {
        List<Entry> out = new ArrayList<>();
        Map<Scores.Score, Integer> had = new java.util.IdentityHashMap<>();
        for (Entry e : l) {
            Scores.Score s = e.game == null ? null : tv.scores.of(e.label, e.note, e.sport, e.airing.show.start);
            Integer i = s == null ? null : had.get(s.match());
            if (i == null) { if (s != null) had.put(s.match(), out.size()); out.add(e); continue; }
            Games.Game a = out.get(i).game, b = e.game, of = a.start > 0 || b.start == 0 ? a : b, g = new Games.Game();
            g.home = of.home; g.away = of.away; g.league = of.league; g.sport = of.sport; g.start = of.start; g.stop = of.stop;
            g.on.addAll(of.on);
            g.on.addAll(of == a ? b.on : a.on);
            out.set(i, HomeRows.entry(g));
        }
        return out;
    }
    /** Makes the rows, and says what belongs on top. */
    private List<Entry> arrange() {
        events = once(tv, events);
        final long now = System.currentTimeMillis();
        java.util.Calendar k = java.util.Calendar.getInstance();
        k.add(java.util.Calendar.HOUR_OF_DAY, -5);
        final long night = Tv.midnight(k) + 86400000L + 5 * 3600000L;
        Map<String, Integer> many = new java.util.LinkedHashMap<>();
        for (Entry e : events) { Integer n = many.get(sportOf(e)); many.put(sportOf(e), n == null ? 1 : n + 1); }
        if (!many.containsKey(sport)) sport = "";
        if (many.size() > 1) {
            List<String> names = new ArrayList<>(many.keySet());
            java.util.Collections.sort(names, (a, b) -> a.equals("Other") != b.equals("Other") ? a.equals("Other") ? 1 : -1 : many.get(b) - many.get(a));
            names.add(0, "");
            List<Entry> pills = new ArrayList<>();
            for (String n : names) {
                Entry p = new Entry();
                p.key = "sport/" + n; p.name = n.isEmpty() ? "All sports" : n; p.label = "" + (n.isEmpty() ? events.size() : many.get(n)); p.part = n.equals(sport) ? 1 : 0;
                p.press = () -> { if (!sport.equals(n)) { sport = n; app.show(new HomeScreen(app, false, events)); } };
                pills.add(p);
            }
            rails.add(new Rail(SPORTS, null, HomeTile.PILL, pills));
        }
        List<Entry> live = new ArrayList<>(), later = new ArrayList<>(), named = new ArrayList<>();
        Map<String, List<Entry>> days = new java.util.LinkedHashMap<>(), parts = new java.util.LinkedHashMap<>();
        for (Entry e : events) {
            if (!sport.isEmpty() && !sportOf(e).equals(sport)) continue;
            long at = e.airing.show.start;
            if (onAir(e)) live.add(e);
            else if (at == 0 || at <= now) named.add(e);          // only the name of a channel tells of it, and not when
            else if (at < night) later.add(e);
            else { String d = cap(Tv.day(at)); List<Entry> l = days.get(d); if (l == null) days.put(d, l = new ArrayList<>()); if (l.size() < 40) l.add(e); }
        }
        // What is played this minute first, what has ended last.
        final Map<Entry, Integer> rank = new java.util.IdentityHashMap<>();
        for (Entry e : live) { Scores.Score s = score(e); rank.put(e, s == null ? 1 : s.live() ? 0 : s.over() ? 3 : 2); }
        java.util.Collections.sort(live, (a, b) -> rank.get(a) - rank.get(b));
        if (!live.isEmpty()) rails.add(new Rail("Live now", null, HomeTile.MATCH, live));
        for (Entry e : later) { String p = sport.isEmpty() ? sportOf(e) : cup(e); List<Entry> l = parts.get(p); if (l == null) parts.put(p, l = new ArrayList<>()); l.add(e); }
        List<Entry> rest = new ArrayList<>();
        for (Map.Entry<String, List<Entry>> p : parts.entrySet())
            if (parts.size() > 1 && !p.getKey().isEmpty() && !p.getKey().equals("Other") && (sport.isEmpty() || p.getValue().size() > 1)) rails.add(new Rail(p.getKey(), "Later today", HomeTile.MATCH, p.getValue())); else rest.addAll(p.getValue());
        if (!rest.isEmpty()) rails.add(new Rail("Later today", null, HomeTile.MATCH, rest));
        if (!named.isEmpty()) rails.add(new Rail("Event channels", null, HomeTile.MATCH, named));
        HomeRows had = app.discover.rowsOfHome.now();
        if (sport.isEmpty()) for (String s : new String[]{HomeRows.CHANNELS, HomeRows.NOW}) { HomeRows.Row r = had == null ? null : had.rows.get(s); if (r != null && !r.all.isEmpty()) rails.add(new Rail(r)); }
        for (Map.Entry<String, List<Entry>> d : days.entrySet()) rails.add(new Rail(d.getKey(), null, HomeTile.MATCH, d.getValue()));
        return !live.isEmpty() ? live : !later.isEmpty() ? later : named;
    }
    /** How it stands, asked again every minute while the page is open. The first answer also knows the competitions. */
    private final Runnable scored = this::scores;
    private boolean told;
    private void scores() {
        removeCallbacks(scored);
        if (closed || !tv.scores.on()) return;
        tv.ask(() -> tv.scores.load(events), (any, why) -> {
            if (closed) return;
            if (any != null && any) {
                if (!told && line == -1) { for (Rail r : rails) away(r); rails.clear(); arrange(); stand(); line = -3; shift(-1); }
                told = true;
                again(rails);
                if (at != null && match(at)) { detail(at); if (at.picture == null && look(at)) paint(); }
            }
            postDelayed(scored, 60000);
        });
    }
    private void again(List<Rail> l) { for (Rail r : l) if (r.type == HomeTile.MATCH && r.list != null) for (int i = 0; i < r.list.getChildCount(); i++) ((HomeTile) r.list.getChildAt(i)).again(); }
    /** Badges that are not known yet come in one after the other. */
    private void badges(List<Entry> l) {
        tv.sportArt.want(l, () -> {
            if (closed) return;
            again(rails);
            if (at != null && at.airing != null && at.key.startsWith("match/") && at.picture == null) { Entry e = at; if (look(e)) paint(); }
        });
    }
    private boolean look(Entry e) { e.picture = tv.sportArt.look(e.label, e.note, e.sub, e.sport, score(e)).back; return e.picture != null; }
    private static boolean match(Entry e) { return e.airing != null && e.key.startsWith("match/"); }

    /** The new titles, with what can be done with them. */
    private void feature() {
        if (events == null) { featured.clear(); if (ready != null) featured.addAll(ready.hero); }
        if (feature != null) { removeView(feature); removeView(dots); feature = null; }
        if (featured.isEmpty()) return;
        slide %= featured.size();
        feature = ui.line();
        if (events != null) {
            play = tool(ui.button("Watch", R.drawable.ic_play, 68, Ui.GLASS, () -> play(featured.get(slide))), "f", 0);
            tool(ui.button("All channels", R.drawable.ic_tv, 68, Ui.GLASS, () -> { app.showChannels(); ChannelsScreen.fromLive = true; }), "f:all", 16);
            tool(ui.tool("Search", R.drawable.ic_search, 68, Ui.GLASS, () -> app.showSearch("Channels")), "f:search", 16);
            tool(ui.tool("Sport of the week", R.drawable.ic_calendar, 68, Ui.GLASS, () -> new Matches(app, this::again).week()), "f:week", 16);
        } else {
        play = tool(ui.button("Play", R.drawable.ic_play, 68, Ui.GLASS, () -> play(featured.get(slide))), "f", 0);
        tool(ui.tool("Trailer", R.drawable.ic_trailer, 68, Ui.GLASS, () -> trailer(featured.get(slide))), "f:trailer", 16);
        tool(ui.tool("My list", R.drawable.ic_heart, 68, Ui.GLASS, () -> { Item t = featured.get(slide).item; app.save(t, TvDb.MINE); heart(t); }), "f:list", 16);
        tool(ui.tool("More", R.drawable.ic_more, 68, Ui.GLASS, () -> more(featured.get(slide))), "f:more", 16);
        }
        addView(feature, ui.at(Ui.LEFT, 462, -2, 68));
        dots = ui.line();
        for (int i = 0; i < featured.size(); i++) {
            FrameLayout d = new FrameLayout(app);
            View full = new View(app);
            full.setBackgroundColor(Color.WHITE);
            full.setPivotX(0);
            d.addView(full, new LayoutParams(-1, -1));
            d.setBackground(ui.round(0x59FFFFFF, 3));
            d.setClipToOutline(true);
            dots.addView(d, ui.lp(12, 5, i == 0 ? 0 : 10, 0));
        }
        if (featured.size() > 1) addView(dots, ui.at(Ui.LEFT, 566, -2, 5));
    }

    private View tool(LinearLayout b, String tag, int gap) {
        b.setTag(tag);
        b.setTag(R.id.play, (Runnable) () -> play(featured.get(slide)));
        menu(b);
        feature.addView(b, ui.lp(-2, 68, gap, 0));
        OnFocusChangeListener had = b.getOnFocusChangeListener();
        b.setOnFocusChangeListener((v, on) -> {
            had.onFocusChange(v, on);
            if (!on) { rest(false); return; }
            if (events != null) lastEvent = "f"; else lastFocused = "f";
            shift(-1);
            turnTo(slide, false);
        });
        b.setOnLongClickListener(v -> { more(featured.get(slide)); return true; });
        return b;
    }

    private void heart(Item t) {
        if (events != null) return;
        ImageView i = (ImageView) ((LinearLayout) feature.getChildAt(2)).getChildAt(0);
        i.setImageResource(tv.db.has(tv.who(), TvDb.MINE, t.key()) ? R.drawable.ic_heart_full : R.drawable.ic_heart);
    }

    /** How long a new title stays, and how often they go round while nobody presses anything. */
    private static final int STAY = 8000, ROUNDS = 3;
    private int turns;
    private boolean larger;
    private final Runnable turn = () -> { if (!still()) turnTo(slide + 1, true); };

    /** It moves by itself only while the highlight is on Play and nothing lies over the page. */
    private boolean still() {
        return closed || feature == null || events != null && tv.on("preview", true) || featured.size() < 2 || !play.isFocused() || app.panel() != null || !isAttachedToWindow() || turns >= ROUNDS * featured.size()
                || android.os.Build.VERSION.SDK_INT >= 26 && !android.animation.ValueAnimator.areAnimatorsEnabled();
    }

    /** Shows another new title; by itself it melts in slowly. */
    private void turnTo(int i, boolean itself) {
        removeCallbacks(turn);
        if (closed) return;
        slide = (i + featured.size()) % featured.size();
        turns = itself ? turns + 1 : 0;
        Entry e = featured.get(slide);
        back.over = itself ? 700 : 260;
        present(e);
        heart(e.item);
        for (int k = 0; k < dots.getChildCount(); k++) {
            ViewGroup d = (ViewGroup) dots.getChildAt(k);
            d.getLayoutParams().width = ui.px(k == slide ? 40 : 12);
            View full = d.getChildAt(0);
            full.animate().cancel();
            full.setScaleX(0);
        }
        dots.requestLayout();
        View full = ((ViewGroup) dots.getChildAt(slide)).getChildAt(0);
        if (still()) { full.setScaleX(1); return; }
        full.animate().scaleX(1).setDuration(STAY).setInterpolator(new LinearInterpolator()).start();
        larger = !larger;                                            // in, then out again: it never jumps
        float s = larger ? 1.05f : 1;
        back.animate().scaleX(s).scaleY(s).setDuration(STAY + 700).setInterpolator(new LinearInterpolator()).start();
        // The next one is fetched ahead, so that turning is instant.
        Entry n = featured.get((slide + 1) % featured.size());
        postDelayed(() -> { String p = n.card != null && n.card.wide != null ? n.card.wide : n.picture; if (!closed && p != null) app.pics.ahead(p); }, 1500);
        postDelayed(turn, STAY);
    }

    /** The highlight went elsewhere: the picture stands still. */
    private void rest(boolean now) {
        removeCallbacks(turn);
        if (feature == null) return;
        for (int k = 0; k < dots.getChildCount(); k++) { View v = ((ViewGroup) dots.getChildAt(k)).getChildAt(0); v.animate().cancel(); v.setScaleX(k == slide ? 1 : 0); }
        larger = false;
        back.over = 260;
        back.animate().scaleX(1).scaleY(1).setDuration(now ? 0 : 400).setInterpolator(new DecelerateInterpolator()).start();
    }

    // ---------------------------------------------------------------- what a card does

    private void press(Entry e) {
        if (e.press != null) e.press.run();
        else if (e.film != null) soon(e);
        else if (e.key.startsWith("match/")) new Matches(app, this::again).open(e.key, e.name);
        else if (e.airing != null) tonight(e);
        else if (e.app != null) { BrowseScreen.service(e.kind, e.icon); app.showBrowse(e.kind); }
        else if (e.item != null) { app.openTitle(e.item); if (e.fresh != null && app.screen() instanceof TitleScreen) ((TitleScreen) app.screen()).aim(tv.news.of(e.fresh)); }
        else app.openCard(e.card);
    }

    private void more(Entry e) {
        if (e.more != null) e.more.run();
        else if (e.film != null || e.airing != null || e.item == null) { if (e.app == null && e.press == null) press(e); }
        else app.titleOptions(e.item);
    }

    private void play(Entry e) {
        if (e.play != null) e.play.run();
        else if (match(e) && e.preview != null) app.playTitle(e.airing.channel);
        else if (e.item != null && e.airing == null && e.press == null) app.playTitle(e.item);
        else press(e);
    }

    private void clip(String key, String name, int year) { app.open(key == null || key.isEmpty() ? "https://www.youtube.com/results?search_query=" + Http.enc(name + (year > 0 ? " " + year : "") + " trailer") : "https://www.youtube.com/watch?v=" + key); }

    private void trailer(Entry e) {
        app.say("Opening\u2026", R.drawable.ic_trailer, 6000);
        final Discover.Card c = e.card;
        tv.ask(() -> { org.json.JSONObject o = app.discover.details(c.kind, c.id != 0 ? c.id : app.discover.id(c.kind, c.name, c.year, true)); return o == null ? "" : Discover.trailer(o); }, (s, why) -> { if (!closed && app.screen() == this) clip(s, c.name, c.year); });
    }

    /** A film that is not out yet: there is nothing to play, and it says so. */
    private void soon(Entry e) {
        final Soon.Film f = e.film;
        List<SidePanel.Item> l = new ArrayList<>();
        l.add(new SidePanel.Item("Trailer", R.drawable.ic_trailer, null, () -> clip(f.trailer, f.name, f.year())));
        l.add(SidePanel.Item.check("Tell me when I can watch it", null, app.discover.soon.bell(f), () -> { app.discover.soon.bell(f, !app.discover.soon.bell(f)); rung(); }));
        l.add(new SidePanel.Item("Search the web", R.drawable.ic_search, null, () -> app.enter(f.name + " " + f.year(), false)));
        app.openPanel(f.name, "In cinemas from " + f.when() + ". Your service does not have it yet." + (f.about.isEmpty() ? "" : " " + f.about), l);
    }
    private void rung() { Rail r = rail(HomeRows.CINEMAS); if (r != null && r.list != null) for (int i = 0; i < r.list.getChildCount(); i++) ((HomeTile) r.list.getChildAt(i)).rung(); }

    private void tonight(Entry e) {
        final Item t = e.airing.channel;
        final TvDb.Show s = e.airing.show;
        if (s.at(System.currentTimeMillis())) { app.openTitle(t); return; }
        TvDb.Todo had = null;
        for (TvDb.Todo x : tv.db.todos()) if (!x.record && x.state.equals("wait") && x.start == s.start && x.key.equals(t.key())) had = x;
        final TvDb.Todo plan = had;
        List<SidePanel.Item> l = new ArrayList<>();
        if (plan == null) l.add(new SidePanel.Item("Remind me at " + Tv.clock(s.start), R.drawable.ic_bell, null, () -> { Recorder.add(app, tv, t, s, false); app.say("We\u2019ll remind you at " + Tv.clock(s.start), R.drawable.ic_bell, 3000); }));
        else l.add(new SidePanel.Item("No reminder", R.drawable.ic_off, null, () -> Recorder.cancel(app, tv, plan)));
        l.add(new SidePanel.Item("Watch " + t.name + " now", R.drawable.ic_play, null, () -> app.playTitle(t)));
        if (e.item != null) l.add(new SidePanel.Item("Watch the film from my service", R.drawable.ic_film, null, () -> app.openTitle(e.item)));
        app.openPanel(e.name, Tv.clock(s.start) + " to " + Tv.clock(s.stop) + ", " + t.name + (e.story.isEmpty() ? "" : ". " + e.story), l);
    }

    // ---------------------------------------------------------------- the languages above "On now"

    private HorizontalScrollView chips(Rail r) {
        LinearLayout l = ui.line();
        String now = Regions.chosen(tv, "home");
        for (int i = -1; i < r.langs.size(); i++) {
            final String key = i < 0 ? "" : r.langs.get(i).name;
            TextView t = ui.text(i < 0 ? "All" : key, 23, 600, Ui.TEXT);
            t.setGravity(Gravity.CENTER);
            t.setPadding(ui.px(24), 0, ui.px(24), 0);
            Ui.press(t);
            t.setTag("chip:" + key);
            t.setSelected(key.equals(now));
            chip(t, false);
            t.setOnFocusChangeListener((v, on) -> {
                chip(t, on);
                removeCallbacks(take);
                if (!on) return;
                shift(rails.indexOf(r));
                if (!r.all.isEmpty()) lastFocused = r.name + "|" + r.all.get(0).key;
                taking = key;
                postDelayed(take, 260);
            });
            t.setOnClickListener(v -> { removeCallbacks(take); take(key); r.place = 0; go(rails.indexOf(r)); });
            l.addView(t, ui.lp(-2, CHIPS, i < 0 ? 0 : 10, 0));
        }
        HorizontalScrollView s = new HorizontalScrollView(app);
        s.setHorizontalScrollBarEnabled(false);
        s.setFocusable(false);
        s.setOverScrollMode(OVER_SCROLL_NEVER);
        s.addView(l, new LayoutParams(-2, -1));
        return s;
    }
    private void chip(TextView t, boolean on) {
        boolean chosen = t.isSelected();
        t.setBackground(ui.round(on ? Ui.HI : chosen ? 0xE6FFFFFF : Ui.GLASS, CHIPS / 2));
        t.setTextColor(on ? Ui.ON : chosen ? Ui.INK : Ui.TEXT);
    }
    private static View chip(Rail r) {
        ViewGroup l = (ViewGroup) r.chips.getChildAt(0);
        for (int i = 0; i < l.getChildCount(); i++) if (l.getChildAt(i).isSelected()) return l.getChildAt(i);
        return l.getChildAt(0);
    }

    private String taking = "";
    private final Runnable take = () -> take(taking);
    /** Another language: its channels take the place of the others once they are known. */
    private void take(String name) {
        final Rail r = rail(HomeRows.NOW);
        if (closed || r == null || r.chips == null || name.equals(Regions.chosen(tv, "home"))) return;
        Regions.choose(tv, "home", name);
        ViewGroup l = (ViewGroup) r.chips.getChildAt(0);
        for (int i = 0; i < l.getChildCount(); i++) { TextView t = (TextView) l.getChildAt(i); t.setSelected(t.getTag().equals("chip:" + name)); chip(t, t.isFocused()); }
        final boolean kids = tv.me().kids;
        final HomeRows of = ready;
        tv.ask(() -> HomeRows.channels(tv, kids, name), (x, why) -> {
            if (x == null || x.isEmpty() || !name.equals(Regions.chosen(tv, "home"))) return;
            if (of != null) of.rows.put(HomeRows.NOW, new HomeRows.Row(HomeRows.NOW, null, HomeTile.CHANNEL, x));
            if (closed || rail(HomeRows.NOW) != r) return;
            boolean in = r.list != null && r.list.hasFocus();
            r.all.clear();
            r.all.addAll(x);
            r.place = 0;
            if (r.list == null) return;
            // The highlight is already among them: it waits beside them for a moment, so that it is never lost.
            if (in) chip(r).requestFocus();
            r.list.getAdapter().notifyDataSetChanged();
            r.list.scrollToPosition(0);
            if (in) Lists.focus(r.list, 0);
        });
    }

    // ---------------------------------------------------------------- what is on, on the cards of channels

    private final Runnable look = this::look;
    private void look() {
        removeCallbacks(look);
        if (closed || apart) return;
        final List<Entry> l = new ArrayList<>();
        for (Rail r : rails) if (r.type == HomeTile.CHANNEL) l.addAll(r.all);
        if (l.isEmpty()) return;
        postDelayed(look, 60000);
        tv.ask(() -> HomeRows.look(tv, l), (on, why) -> {
            if (on == null || closed) return;
            for (int i = 0; i < l.size(); i++) HomeRows.on(l.get(i), on.get(i));
            for (Rail r : rails) if (r.type == HomeTile.CHANNEL && r.list != null) for (int i = 0; i < r.list.getChildCount(); i++) ((HomeTile) r.list.getChildAt(i)).now();
            if (at != null && at.channel) { title(at); detail(at); }
        });
    }

    private void sites() {
        List<Entry> l = new ArrayList<>();
        for (Store.Page p : app.store.sites) {
            Entry e = new Entry();
            e.key = e.url = p.url; e.name = p.title; e.tone = app.brands.tone(p.url); e.mark = app.brands.icon(p.url); e.sub = siteDetail(p);
            e.press = () -> app.open(p.url);
            e.more = () -> app.siteOptions(p);
            l.add(e);
        }
        l.add(plain("add", "Add a site", "", () -> app.showSearch("Web")));
        rails.add(new Rail("My sites", null, HomeTile.ICON, l));
    }

    /** Before there is a TV service: how to add one. */
    private void start() {
        List<Entry> l = new ArrayList<>();
        l.add(plain("addtv", "Add your TV service", "Or a playlist, Jellyfin, a folder, a link", () -> app.go(new Sources(app))));
        Home home = app.tv.home;
        Entry e = null;
        if (home.web()) {
            String say = "Open " + home.page() + " in any browser and add it there. It then comes here by itself.";
            e = plain("join", "On another device", say, () -> app.say(say, R.drawable.ic_globe, 10000));
            e.icon = R.drawable.ic_globe;
        } else if (!home.joined()) {
            e = plain("join", "From another device", "Your people, lists and services, as they are there", () -> app.go(new JoinScreen(app, app::goHome)));
            e.icon = R.drawable.ic_sync;
        }
        if (e != null && app.tv.isAdmin()) l.add(e);
        e = plain("phone", "Type it on your phone", "Scan the code and fill it in there", app::showPhone);
        e.icon = R.drawable.ic_phone;
        l.add(e);
        e = plain("web", "Websites", "Any site, with the remote", app::showWebsites);
        e.icon = R.drawable.ic_desktop;
        l.add(e);
        String scene = scene();
        for (Entry x : l) { x.tone = 0xFF3F5FB5; x.story = x.sub; x.sub = ""; x.scene = scene; }
        rails.add(new Rail("Start here", null, HomeTile.WIDE, l));
    }

    /** The first service has not brought anything: why, and what helps. */
    private void broken(Sync.Problem no) {
        final TvDb.Service s = tv.first();
        List<Entry> l = new ArrayList<>();
        Entry e = plain("again", "Try again", "", () -> tv.updateNow(s));
        e.icon = R.drawable.ic_reload;
        l.add(e);
        boolean typed = s.xtream() || s.kind.equals("m3u");          // the login or the link may be wrong
        e = plain("change", typed ? "Change it" : "Add another one", "", () -> app.needAdmin("Only the admin changes this.", () -> app.go(typed ? new ConnectScreen(app, s) : new Sources(app))));
        e.icon = typed ? R.drawable.ic_key : R.drawable.ic_plus;
        l.add(e);
        for (Entry x : l) { x.tone = 0xFF3F5FB5; x.story = no.getMessage(); }
        Rail r = new Rail(s.name, null, HomeTile.WIDE, l);
        r.own = true;
        rails.add(r);
    }

    /** A suggestion to look at. Its poster: wide pictures often carry large lettering, which fights with the words here. */
    private String scene() {
        List<String> l = new ArrayList<>();
        if (app.discover.on() && suggested != null) for (Discover.Row r : suggested) for (Discover.Card c : r.cards) if (c.poster != null && l.size() < 3 && !l.contains(c.poster)) l.add(c.poster);
        for (int i = 1; i < l.size(); i++) {
            ImageView v = wall[i - 1] = new ImageView(app);
            v.setScaleType(ImageView.ScaleType.CENTER_CROP);
            v.setOutlineProvider(new ViewOutlineProvider() { @Override public void getOutline(View x, Outline o) { o.setRoundRect(0, 0, x.getWidth(), x.getHeight(), ui.px(22)); } });
            v.setClipToOutline(true);
            v.setImageAlpha(i == 1 ? 150 : 70);
            addView(v, 1, ui.at(1824 - 304 - i * 328, 100, 304, 456));
            app.pics.into(v, l.get(i), ui.px(304), null);
        }
        return l.isEmpty() ? null : l.get(0);
    }

    /** Changes with what this person watched. */
    private String watched = "";

    /** The rows of what this person watched, all from one look at it. */
    private void own() {
        List<TvDb.Watched> all = tv.db.recent(tv.who(), 120);
        List<Entry> going = started(all), films = new ArrayList<>(), shows = new ArrayList<>();
        StringBuilder is = new StringBuilder();
        java.util.Set<Item> channels = new java.util.LinkedHashSet<>(), had = new java.util.HashSet<>(), again = new java.util.HashSet<>();
        for (Entry e : going) if (e.card != null) again.add(e.card.item);
        boolean other = false;
        for (TvDb.Watched w : all) {
            if (is.length() < 600) is.append(w.key).append(w.done);
            Item one = w.kind == Item.LIVE ? null : head(w.whole());
            if (one != null) begun.note(one.kind, 0, w.icon, one.name, one.year);
            if (w.kind == Item.LIVE ? channels.size() >= 16 : w.kind == Item.MOVIE ? !w.done || films.size() >= 16 : shows.size() >= 16) continue;
            int past = w.kind == Item.LIVE ? w.key.indexOf('@') : -1;    // an earlier programme counts for its channel
            Item t = head(past > 0 ? w.key.substring(0, past) : w.whole());
            if (t == null || !tv.ok(t) || t.adult) continue;
            if (w.kind == Item.LIVE) channels.add(t);
            else if (had.add(t)) { (t.kind == Item.MOVIE ? films : shows).add(HomeRows.entry(tv, app.discover, t)); other |= t.kind == Item.SERIES && !again.contains(t); }
        }
        watched = is.toString();
        own(HomeRows.CONTINUE, HomeTile.POSTER, going);
        if (tv.services.isEmpty()) return;
        for (Item t : tv.favourites()) if (channels.size() < 24 && !t.adult) channels.add(t);
        List<Entry> l = new ArrayList<>();
        for (Item t : channels) l.add(HomeRows.channel(tv, t));
        own(HomeRows.CHANNELS, HomeTile.CHANNEL, l);
        own(HomeRows.SEEN_FILMS, HomeTile.POSTER, films);
        if (other || shows.size() > 2) own(HomeRows.SEEN_SHOWS, HomeTile.POSTER, shows);      // not once more what stands in Continue
    }
    private void own(String name, int type, List<Entry> l) { if (l.isEmpty()) return; Rail r = new Rail(name, null, type, l); r.own = true; rails.add(r); }

    /** Titles found once are not looked for again. */
    private final Map<String, Item> heads = new HashMap<>();
    private Item head(String key) { if (!heads.containsKey(key)) heads.put(key, tv.catalog.head(tv.catalog.get(key))); return heads.get(key); }

    private Entry plain(String key, String name, String sub, Runnable press) {
        Entry e = new Entry();
        e.key = key; e.name = name; e.sub = sub; e.tone = Ui.BUTTON; e.icon = R.drawable.ic_plus; e.press = press;
        return e;
    }

    private String siteDetail(Store.Page p) {
        for (Store.Page h : app.store.history) if (Store.host(h.url).equals(Store.host(p.url))) return Store.host(p.url) + ", opened " + MainActivity.ago(h.time);
        return Store.host(p.url);
    }

    /** Something came from another device: the row changes in place, and the highlight stays on its title. */
    void continued() {
        if (closed || apart) return;
        Rail r = rail(HomeRows.CONTINUE);
        heads.clear();
        List<Entry> now = started(tv.db.recent(tv.who(), 120));
        if (r == null && now.isEmpty()) return;
        if (r == null || now.isEmpty()) { tv.changed(); return; }   // a row more or less: the page is drawn anew
        List<Entry> was = new ArrayList<>(r.all);
        androidx.recyclerview.widget.DiffUtil.DiffResult d = androidx.recyclerview.widget.DiffUtil.calculateDiff(new androidx.recyclerview.widget.DiffUtil.Callback() {
            @Override public int getOldListSize() { return was.size(); }
            @Override public int getNewListSize() { return now.size(); }
            @Override public boolean areItemsTheSame(int a, int b) { return same(was.get(a), now.get(b)); }
            @Override public boolean areContentsTheSame(int a, int b) { Entry x = was.get(a), y = now.get(b); return x.key.equals(y.key) && x.sub.equals(y.sub) && x.part == y.part && x.name.equals(y.name); }
        });
        r.all.clear();
        r.all.addAll(now);
        if (r.list != null) d.dispatchUpdatesTo(r.list.getAdapter());
        if (at == null || !was.contains(at)) return;
        for (Entry e : now) if (same(at, e)) {
            at = e;
            detail.setText(e.sub);
            Ui.gone(detail, e.sub.isEmpty());
            lastFocused = "Continue|" + e.key;
            return;
        }
    }
    /** One title, even when another episode or version of it is next. */
    private static boolean same(Entry a, Entry b) { return a.card != null && b.card != null ? a.card.item == b.card.item : a.key.equals(b.key); }

    private List<Entry> started(List<TvDb.Watched> from) {
        List<Entry> out = new ArrayList<>();
        java.util.Set<Object> had = new java.util.HashSet<>();     // one card for a title, whichever versions of it were watched
        if (!tv.services.isEmpty()) for (TvDb.Watched w : from) {
            if (w.kind == Item.LIVE || out.size() >= 14 || !had.add(w.whole())) continue;
            Item t = head(w.whole());
            if (t != null && t.kind != Item.LIVE && !had.add(t) || w.done && w.kind != Item.SERIES) continue;
            Entry e = new Entry();
            e.key = w.key; e.name = w.title; e.picture = w.icon; e.kind = w.kind;
            e.part = w.len > 0 && !w.done ? w.pos / (float) w.len : 0;
            e.sub = w.pos > 30 && !w.done && w.len > 0 ? (w.sub.isEmpty() ? "" : w.sub + ", ") + Tv.minutes(w.left()) + " left" : HistoryScreen.state(w);
            // The large picture and the story come from the title itself.
            if (t != null && t.kind != Item.LIVE) {
                e.name = t.name;                                  // the stored one may still carry marks of the service
                Discover.Card k = app.discover.known(t);
                e.card = HomeRows.card(t, k);
                if (e.picture == null || e.picture.isEmpty()) e.picture = HomeRows.picture(tv, t, k);
                e.story = k != null && !k.about.isEmpty() ? k.about : BrowseScreen.plotOf(tv.db.more(t.id)[3]);
            }
            e.press = () -> app.resume(w);
            e.more = () -> app.goingOptions(w);
            out.add(e);
        }
        return out;
    }

    /** One card for each site, so a site with many pages does not fill the row. */
    private void pages() {
        List<Entry> out = new ArrayList<>();
        for (String h : app.store.hosts()) {
            if (out.size() >= 14) break;
            Store.Page p = app.store.of(h).get(0);
            Entry e = new Entry();
            e.key = e.url = e.page = p.url; e.name = p.title; e.tone = app.brands.tone(p.url); e.mark = app.brands.icon(p.url);
            e.sub = Store.host(p.url) + ", " + MainActivity.ago(p.time);
            e.press = () -> app.open(p.url);
            e.more = () -> app.historyOptions(p);
            out.add(e);
        }
        if (!out.isEmpty()) rails.add(new Rail("Continue", null, HomeTile.WIDE, out));
    }

    // ---------------------------------------------------------------- moving

    /** Whether a row is to be seen: those above the highlight are not, and below the new titles only what fits. */
    private boolean seen(Rail r) { int i = rails.indexOf(r); return i >= line && (line >= 0 || i == 0 || FEATURED + r.y + r.head() + 60 < 1000); }

    /** Brings a row into place; -1 is the new titles, with the first row below them. */
    private void shift(int to) {
        if (to == line || to >= rails.size()) return;
        boolean first = line == -2;
        line = to;
        for (int i = Math.max(0, to); i < rails.size() && i <= to + 1; i++) rails.get(i).fill();
        removeCallbacks(near);
        postDelayed(near, first ? 600 : 280);
        int y = ui.px(to < 0 ? FEATURED : TOP - rails.get(to).y + HEAD - rails.get(to).head()), up = to < 0 ? -ui.px(HIGHER) : 0;
        if (first) { rows.setTranslationY(y); words.setTranslationY(up); }
        else {
            rows.animate().translationY(y).setDuration(240).setInterpolator(new DecelerateInterpolator(1.8f)).start();
            words.animate().translationY(up).setDuration(240).setInterpolator(new DecelerateInterpolator(1.8f)).start();
        }
        for (Rail r : rails) if (r.list != null) { see(r.head, seen(r), first); see(r.list, seen(r), first); }
        if (feature != null) { see(feature, to < 0, first); see(dots, to < 0, first); }
    }

    /** The rows just out of sight are built once the page stands still, and those far away are given back. */
    private final Runnable near = () -> {
        if (closed) return;
        if (line > 0) rails.get(line - 1).fill();
        if (line + 2 < rails.size()) rails.get(line + 2).fill();
        for (int i = 0; i < rails.size(); i++) if (Math.abs(i - line) > 4) rails.get(i).drop();
    };

    private static void see(View v, boolean on, boolean now) {
        // Selected keeps what was last asked for: the alpha itself may still be on its way.
        if (!now && v.isSelected() == on) return;
        v.setSelected(on);
        if (now) v.setAlpha(on ? 1 : 0); else v.animate().alpha(on ? 1 : 0).setDuration(140).start();
    }

    private void go(int to) {
        if (closed || to >= rails.size()) return;
        // A screen that was touched, or woken without a key, gives nothing the highlight: what is there is shown all the same.
        if (to < 0) { if (feature != null && !play.requestFocus()) { shift(-1); turnTo(slide, false); } return; }
        Rail r = rails.get(to);
        r.fill();
        // Where it was left, as each row keeps its own place.
        LinearLayoutManager m = (LinearLayoutManager) r.list.getLayoutManager();
        int i = Math.min(r.place, r.all.size() - 1);
        View v = m == null ? null : m.findViewByPosition(i);
        if (v != null) v.requestFocus(); else Lists.focus(r.list, i);
        if (at == null) postDelayed(filled, 300);
    }
    private final Runnable filled = this::filled;
    /** The top is never empty while there is something on the page. */
    private void filled() {
        if (at != null || closed || empty()) return;
        if (line < 0 && feature != null) turnTo(slide, false); else { Rail r = rails.get(Math.max(0, line)); present(r.all.get(Math.min(r.place, r.all.size() - 1))); }
    }

    boolean live() { return events != null; }
    /** How many cards are in a row; for the tests. */
    int count(String row) { Rail r = rail(row); return r == null ? 0 : r.all.size(); }
    /** The rows from top to bottom; for the tests. */
    List<String> names() { List<String> l = new ArrayList<>(); for (Rail r : rails) l.add(r.name); return l; }
    List<Entry> cards(String row) { return rail(row).all; }
    int slides() { return featured.size(); }
    List<Entry> hero() { return featured; }
    String large() { return title.getText().toString(); }
    String rowNote(String row) { Rail r = rail(row); return r == null ? null : r.note; }

    @Override public boolean key(KeyEvent e) {
        View f = findFocus();
        if (f == null && !empty()) {                              // just redrawn: Android would pick any tile, so the key only brings the highlight back
            int k = e.getKeyCode();
            if (k < KeyEvent.KEYCODE_DPAD_UP || k > KeyEvent.KEYCODE_DPAD_CENTER) return false;
            if (e.getAction() == KeyEvent.ACTION_DOWN) focusFirst();
            return true;
        }
        if (f == null || e.getAction() != KeyEvent.ACTION_DOWN) return false;
        if (empty()) return false;
        moved = touched = true;
        wish = null;
        boolean top = line < 0;
        if (top && turns >= ROUNDS * featured.size()) turnTo(slide, false);      // it had come to rest: any key wakes it
        turns = 0;
        Rail r = top ? null : rails.get(line);
        boolean chip = r != null && r.chips != null && r.chips.hasFocus();
        switch (e.getKeyCode()) {
            case KeyEvent.KEYCODE_DPAD_DOWN: if (chip) go(line); else if (line + 1 < rails.size()) go(line + 1); return true;
            case KeyEvent.KEYCODE_DPAD_UP: if (!chip && r != null && r.chips != null) chip(r).requestFocus(); else if (!top && (line > 0 || feature != null)) go(line - 1); return true;
            case KeyEvent.KEYCODE_DPAD_RIGHT:
                if (chip) { ViewGroup l = (ViewGroup) r.chips.getChildAt(0); return l.getChildAt(l.getChildCount() - 1) == f; }
                if (top && f == feature.getChildAt(feature.getChildCount() - 1)) { turnTo(slide + 1, false); return true; }      // past the last button is the next title
                return false;
            default: return false;
        }
    }

    /** All of it but the highlight, for the time another page lies over this one. No channel starts to play there. */
    void ready() {
        if (empty()) return;
        shift(feature != null ? -1 : 0);
        if (feature != null) turnTo(slide, false); else present(rails.get(0).all.get(0));
        removeCallbacks(turn);
        removeCallbacks(tvPreview);
        unseen = at != null && at.preview != null;
    }
    /** Its channel still has to start. */
    private boolean unseen;

    @Override public void focusFirst() {
        if (unseen) { unseen = false; postDelayed(tvPreview, 900); }
        post(this::arrived);
        post(look);
        String s = web ? lastSite : events != null ? lastEvent : lastFocused;
        if (s != null && (apart || moved || feature == null) && !s.startsWith("f")) {
            int cut = s.indexOf('|');
            for (Rail r : rails) {
                if (!s.substring(0, cut).equals(r.name)) continue;
                int i = 0;
                while (i < r.all.size() && !r.all.get(i).key.equals(s.substring(cut + 1))) i++;
                if (i == r.all.size()) i = Math.min(lastPlace, i - 1);       // that title is gone: whatever took its place
                r.place = i;
                shift(rails.indexOf(r));
                Lists.focus(r.list, i);
                return;
            }
            if (!apart && ready == null) wish = s;
        }
        if (rails.isEmpty() && feature == null) {               // the titles are still being read
            title.setText(tv.first() == null ? "LectusPlay" : tv.first().name);
            boolean coming = ready == null && !tv.catalog.isEmpty() && !tv.services.isEmpty();
            detail.setText(tv.doing != null ? tv.doing + "\u2026" : coming ? "" : tv.ready ? "This service has nothing to show yet." : "");
            if (!tv.ready || tv.doing != null || coming) { Bones b = new Bones(app).shelf(676, 213, 317); addView(b, ui.at(0, 0, -1, -1)); b.start(); }
            if (tv.ready && tv.doing == null && !coming) menu.enter(); else rest();
            return;
        }
        shift(feature != null ? -1 : 0);
        if (feature != null) go(-1); else post(() -> go(0));
    }

    // ---------------------------------------------------------------- the highlighted thing, large

    private void marks(Entry e) {
        Ui.gone(marks, e.marks == null);
        if (e.marks == null) return;
        ui.marks(marks, e.marks, 5, 32);
        int star = e.sub.indexOf("   \u2605");                    // the logos say it better
        if (star > 0) detail.setText(e.sub.substring(0, star));
    }

    /** At the first start the page keeps its own colour, whatever the picture is. */
    @Override void tint(int tone) { if (at == null || at.scene == null) ground(tone); }

    private void title(Entry e) {
        title.setText(e.name);
        int n = e.name.length();
        title.setTextSize(android.util.TypedValue.COMPLEX_UNIT_PX, ui.px(n > 44 ? 52 : n > 30 ? 60 : n > 16 ? 72 : n > 12 ? 92 : 116));
    }
    private boolean onAir(Entry e) { Scores.Score s = score(e); return s != null && s.live() || e.airing.show.start > 0 && e.airing.show.at(System.currentTimeMillis()); }
    private static CharSequence live(String rest) {
        android.text.SpannableString s = new android.text.SpannableString("LIVE   " + rest);
        s.setSpan(new android.text.style.ForegroundColorSpan(0xFFFF5D6C), 0, 4, 0);
        return s;
    }
    /** "Since 19:45, 48 min to go", or when it begins. */
    private static String cap(String s) { return s.isEmpty() ? s : Character.toUpperCase(s.charAt(0)) + s.substring(1); }
    private static String time(Entry e) {
        TvDb.Show s = e.airing.show;
        if (s.start == 0) return "";
        long now = System.currentTimeMillis(), left = Math.max(1, (s.stop - now + 59999) / 60000);
        if (!s.at(now)) return cap(Tv.day(s.start)) + ", " + Tv.clock(s.start);
        return "Since " + Tv.clock(s.start) + ", " + (left < 60 ? "" : left / 60 + " h ") + (left % 60 == 0 ? "" : left % 60 + " min ") + "to go";
    }
    /** "2 - 1, 67', English Premier League", or since when it is on. */
    private String stands(Entry e) {
        Scores.Score s = score(e);
        if (s == null || s.says().isEmpty()) return time(e);
        return s.says() + (s.minute.isEmpty() ? "" : ", " + s.minute) + (s.league.isEmpty() ? "" : ", " + s.league);
    }
    private void detail(Entry e) {
        String s = e.film != null ? "" : match(e) ? stands(e) : e.sub;                      // a film that is not out yet says it above its name
        detail.setText(s);
        Ui.gone(detail, s.isEmpty());
        story.setText(e.story);
        Ui.gone(story, e.story.isEmpty());
    }

    private void present(Entry e) {
        if (e == at) return;
        final boolean first = at == null;
        at = e;
        badge.setText(match(e) && onAir(e) ? live(e.badge) : e.badge);
        Ui.gone(badge, e.badge.isEmpty());
        title(e);
        detail(e);
        marks(e);
        for (ImageView v : wall) if (v != null) Ui.gone(v, e.scene == null);
        if (e.fresh != null) tv.news.want(e.fresh, x -> { if (at == e && !closed) detail.setText(x.words() + (x.dates().isEmpty() ? "" : ". " + x.dates())); });

        final boolean match = match(e);
        if (match) look(e);
        back.plain = match;                                          // a match has a wide picture, or none
        boolean panel = !match && (e.url != null || e.preview != null);
        final int tone = HomeTile.tone(ui, e);
        art.setVisibility(panel ? VISIBLE : INVISIBLE);
        words("");
        if (seen) { picture(); postDelayed(stop, 220); } else { removeCallbacks(stop); app.hideVideo(); }
        removeCallbacks(tvPreview);
        if (e.preview != null) postDelayed(tvPreview, 900);
        if (panel) { art.setBackgroundColor(e.preview != null ? 0 : Ui.panel(tone));       // a channel's sign stands in the light, without a box
            if (e.channel) app.pics.into(cardIcon, e.picture, ui.px(300), null); else { cardIcon.setTag(R.id.picture, null); cardIcon.setImageBitmap(e.mark); } }
        live.animate().cancel();
        live.setAlpha(0);
        app.livePreview(e.url, live);

        if (match && e.picture == null) e.tone = tv.sportArt.look(e.label, e.note, e.sub, e.sport, score(e)).one;
        if (panel || e.picture == null && e.card == null && e.scene == null) { removeCallbacks(paint); noPicture(); ground(tone); return; }
        // While the highlight is moving only the words change; the picture follows once it rests.
        removeCallbacks(paint);
        ground(tone);
        postDelayed(paint, first ? 0 : 180);
    }

    private final Runnable paint = this::paint;
    private void paint() {
        final Entry e = at;
        if (closed || e == null) return;
        if (e.scene != null) { behind(e.scene, e.name); return; }
        final Discover.Card c = e.card;
        if (c != null && c.wide == null && c.item != null) c.wide = Jellyfin.wide(tv, c.item);
        if (c == null || c.wide != null) { behind(c == null ? e.picture : c.wide, e.name); return; }
        if (e.picture != null) behind(e.picture, e.name); else noPicture();
        if (c.sought) return;
        tv.ask(() -> app.discover.art(c.kind, c.name, c.year, c.id), (w, why) -> { c.sought = why == null; if (w == null) return; c.wide = w; if (at == e && !closed) behind(w, e.name); });
    }

    private final Runnable tvPreview = () -> { if (at != null && at.preview != null && isAttachedToWindow() && !closed) app.preview(at.preview, this); };
    /** The picture has gone behind the page's black; now it may end. */
    private final Runnable stop = this::stop;
    private void stop() { if (!closed && isAttachedToWindow() && !seen) app.hideVideo(); }
    private boolean seen;

    @Override public float[] place() { return new float[]{700, 0, 1220}; }
    @Override public void awake() { removeCallbacks(tvPreview); postDelayed(tvPreview, 600); }
    @Override public void words(String s) { noPicture.setText(s); Ui.gone(cardIcon, !s.isEmpty()); }
    /** The channel's picture melts into the page, in place of its card. */
    @Override public void picture() {
        boolean now = !closed && at != null && at.preview != null && app.showing(at.preview) && app.pictured();
        if (now == seen) return;
        seen = now;
        if (now) setBackground(null); else setBackgroundColor(ground);
        app.cover(!now, now ? 420 : 200);
        art.animate().alpha(now ? 0 : 1).setDuration(now ? 300 : 0).start();
        clock.animate().alpha(now ? 0 : 1).setDuration(now ? 300 : 0).start();      // channels have their logo there
        back.weak(now);
    }

    @Override public void closed() { super.closed(); removeCallbacks(tvPreview); removeCallbacks(stop); removeCallbacks(turn); removeCallbacks(paint); removeCallbacks(near); removeCallbacks(look); removeCallbacks(take); removeCallbacks(filled); at = null; }
    @Override public void again() { app.redrawHome(this); }
    /** Further down, Back first returns to the top. */
    @Override public boolean back() {
        if (line > 0 || line == 0 && feature != null) { go(feature != null ? -1 : 0); return true; }
        return false;
    }
    boolean empty() { return rails.isEmpty() && feature == null; }
    void showLive() { live.animate().alpha(1).setDuration(300).start(); }

    boolean menuKey() {
        View f = findFocus();
        if (f == null || f.getTag() == null || at == null) return false;
        more(at);
        return true;
    }

    // ---------------------------------------------------------------- tiles

    private final class Tiles extends RecyclerView.Adapter<Lists.Cell> {
        private final Rail r;
        Tiles(Rail r) { this.r = r; }
        @Override public int getItemViewType(int i) { return r.type; }
        @NonNull @Override public Lists.Cell onCreateViewHolder(@NonNull ViewGroup p, int type) { return new Lists.Cell(new HomeTile(app, type)); }
        @Override public int getItemCount() { return r.all.size(); }
        @Override public void onBindViewHolder(@NonNull Lists.Cell c, int i) {
            final HomeTile t = (HomeTile) c.itemView;
            final Entry e = r.all.get(i);
            t.set(e, i);
            t.setTag(r.name + "|" + e.key);
            t.setTag(R.id.play, (Runnable) () -> play(e));
            t.setOnClickListener(v -> press(e));
            t.setOnLongClickListener(v -> { more(e); return true; });
            t.focus = on -> {
                if (!on) return;
                if (web) lastSite = (String) t.getTag(); else if (events != null) lastEvent = (String) t.getTag(); else lastFocused = (String) t.getTag();
                r.place = lastPlace = r.all.indexOf(e);
                shift(rails.indexOf(r));
                if (r.type != HomeTile.PILL) present(e); else preview(e.name);
            };
        }
    }
}
