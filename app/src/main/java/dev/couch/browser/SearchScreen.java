package dev.couch.browser;

import android.annotation.SuppressLint;
import android.graphics.Bitmap;
import android.text.SpannableString;
import android.util.Patterns;
import android.view.KeyEvent;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import java.util.ArrayList;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/** One search for everything: titles, channels, programmes, history, and the web. */
@SuppressLint("ViewConstructor")
final class SearchScreen extends Page implements Typing.Asks {
    private static String kept = "", keptIn = "Everything";
    private final Typing typing;
    private final LinearLayout scopes, out;
    private final ScrollView scroll;
    private String scope, query = "";
    private int asked;
    private String ran;
    private boolean finding;
    private final boolean adding;

    SearchScreen(MainActivity app, String scope) {
        super(app, "Search");
        theme();
        boolean has = !tv.services.isEmpty();
        this.scope = scope != null ? scope : "Everything";
        adding = "Web".equals(scope);
        if (!this.scope.equals(keptIn)) kept = "";
        keptIn = this.scope;
        typing = new Typing(app, ask(), true, new Typing.Says() {
            @Override public void changed(String s) { query = kept = s; settle(220, SearchScreen.this::run); }
            @Override public void done() { firstResult(); }
            @Override public PhonePage.Want want(PhonePage.Typed t) {
                return adding ? new PhonePage.Want("text", "Add a website", "Address, or words to search", "Open on the TV", true, t)
                        : new PhonePage.Want("text", "Search on the TV", tv.services.isEmpty() ? "Address, or words to search" : "A name, or a few words about it", "Show the results", false, t);
            }
            @Override public void typed(String s, boolean send) { SearchScreen.this.typed(s, send); }
        });
        addView(typing, ui.at(Ui.LEFT, 54, 440, -2));
        scopes = ui.line();
        String[] names = has ? new String[]{"Everything", "Movies", "Shows", "Channels", "History", "Web"} : new String[]{"Everything", "History", "Web"};
        List<String> all6 = java.util.Arrays.asList("Everything", "Movies", "Shows", "Channels", "History", "Web");
        int[] icons = {R.drawable.ic_grid, R.drawable.ic_film, R.drawable.ic_shows, R.drawable.ic_tv, R.drawable.ic_history, R.drawable.ic_globe};
        for (String s : names) scope(s, icons[all6.indexOf(s)]);
        Ui.closeEnds(scopes);
        addView(scopes, ui.at(636, 50, -2, 60));
        scroll = ui.scroller(70);
        Ui.clip(scroll);
        out = ui.column();
        out.setPadding(0, ui.px(12), 0, ui.px(80));
        scroll.addView(out);
        addView(scroll, ui.at(630, 130, 1290, -1));
        set(kept);
        run();
    }

    /** From the phone, letter by letter, and once more when it is sent. */
    @Override public String label() { return adding ? "Add a website on the TV" : "Search on the TV"; }
    @Override public String words() { return query; }
    @Override public void typed(String s, boolean send) {
        if (closed) return;
        if (send && adding && !s.trim().isEmpty()) { app.enter(s, true); return; }
        if (!s.equals(query)) { if (out.hasFocus()) focusFirst(); set(s); }
        if (send && !query.trim().isEmpty()) firstResult();
    }

    /** An icon for each place to search; the chosen one shows its name. */
    private void scope(String s, int icon) {
        LinearLayout t = ui.tool(s, icon, 60, 0, () -> { choose(s); firstResult(); });
        t.setTag(s);
        View.OnFocusChangeListener had = t.getOnFocusChangeListener();
        t.setOnFocusChangeListener((v, on) -> { had.onFocusChange(v, on); paint(t, on); if (on) settle(260, () -> { if (t.isFocused()) choose(s); }); });
        menu(t);
        scopes.addView(t, ui.lp(-2, 60, scopes.getChildCount() == 0 ? 0 : 8, 0));
        paint(t, false);
    }

    private void paint(View t, boolean on) {
        boolean me = t.getTag().equals(scope);
        t.setBackground(ui.round(on ? Ui.HI : me ? Ui.CHOSEN : 0, 30));
        Ui.gone(((LinearLayout) t).getChildAt(1), !on && !me);
    }

    private void choose(String s) {
        if (s.equals(scope)) return;
        scope = s;
        typing.hint(ask());
        for (int i = 0; i < scopes.getChildCount(); i++) { View t = scopes.getChildAt(i); paint(t, t.isFocused()); }
        run();
    }

    private String ask() {
        switch (scope) {
            case "Movies": return "Search movies";
            case "Shows": return "Search shows";
            case "Channels": return "Search channels";
            case "History": return "Search your history";
            case "Web": return "Address or words";
            default: return tv.services.isEmpty() ? "Address or words" : "Search everything";
        }
    }

    void set(String s) { typing.set(s); }

    /** Android has a method for this, but only from version 12 on, and Fire TVs have 11 or less. */
    private static boolean media(int k) {
        return k >= KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE && k <= KeyEvent.KEYCODE_MEDIA_FAST_FORWARD || k == KeyEvent.KEYCODE_MEDIA_PLAY || k == KeyEvent.KEYCODE_MEDIA_PAUSE || k == KeyEvent.KEYCODE_MEDIA_RECORD || k == KeyEvent.KEYCODE_HEADSETHOOK;
    }

    @Override public boolean key(KeyEvent e) { return !(out.hasFocus() && media(e.getKeyCode())) && typing.key(e); }
    @Override public boolean back() { return typing.back(); }

    // ---------------------------------------------------------------- finding

    private static final class Results { Catalog.Found titles; List<TvDb.Soon> soon = new ArrayList<>(); Map<String, List<Object>> history = new LinkedHashMap<>(); }

    private void run() {
        final int mine = ++asked;
        final String q = query.trim(), s = scope;
        ran = query;
        finding = !q.isEmpty();
        if (q.isEmpty()) { ideas(); return; }
        final List<Store.Page> pages = new ArrayList<>(app.store.history);
        tv.ask(() -> {
            Results r = new Results();
            Catalog c = tv.catalog;
            boolean every = s.equals("Everything");
            int kinds = every ? 7 : s.equals("Channels") ? 1 : s.equals("Movies") ? 2 : s.equals("Shows") ? 4 : 0;
            r.titles = kinds == 0 ? new Catalog.Found() : c.search(q, kinds, every ? 80 : 120);
            for (List<Catalog.Hit> l : java.util.Arrays.asList(r.titles.hits, r.titles.others)) for (int i = l.size() - 1; i >= 0; i--) if (!tv.ok(l.get(i).item)) l.remove(i);
            String as = r.titles.instead != null ? r.titles.instead : q;
            if ((every || s.equals("Channels")) && q.length() > 2) {
                long now = System.currentTimeMillis();
                r.soon = tv.db.soon(as, now, now + 2 * 86400000L, 60);
                for (int i = r.soon.size() - 1; i >= 0; i--) if (c.score(as, r.soon.get(i).show.title) == 0) r.soon.remove(i);        // "art" is not in "Party"
                if (r.soon.size() > (every ? 6 : 30)) r.soon = r.soon.subList(0, every ? 6 : 30);
            }
            if (every || s.equals("History")) history(r, c, as, pages, every ? 4 : 60);
            return r;
        }, (r, why) -> { if (mine != asked) return; finding = false; if (!closed && r != null) show(q, r); });
    }

    private void history(Results r, Catalog c, String q, List<Store.Page> pages, int max) {
        List<Object[]> l = new ArrayList<>();
        for (Store.Page p : pages) { float s = c.score(q, p.title + " " + Store.host(p.url)); if (s > 0) l.add(new Object[]{s, p, nameOf(p)}); }
        for (TvDb.Watched w : tv.db.recent(tv.who(), 400)) {
            float s = c.score(q, w.title + " " + (w.sub == null ? "" : w.sub));
            TvDb.Service v = s > 0 ? tv.service(Integer.parseInt(w.key.split(":")[0].replaceAll("\\D", "0"))) : null;
            if (v != null) l.add(new Object[]{s, w, v.name});
        }
        Collections.sort(l, (a, b) -> Float.compare((float) b[0], (float) a[0]));
        for (Object[] o : l.subList(0, Math.min(max, l.size()))) {
            List<Object> x = r.history.get((String) o[2]);
            if (x == null) r.history.put((String) o[2], x = new ArrayList<>());
            x.add(o[1]);
        }
    }

    private String nameOf(Store.Page p) { String n = app.brands.name(p.url); return n.isEmpty() ? Store.host(p.url) : n; }

    // ---------------------------------------------------------------- showing

    private void heading(CharSequence s) { out.addView(ui.text(s, 28, 600, Ui.TEXT), ui.lp(-1, -2, 20, out.getChildCount() == 0 ? 0 : 26)); }
    private void line(View v) { out.addView(v, ui.lp(1196, 108, 0, 6)); }

    private void ideas() {
        out.removeAllViews();
        ground(theme);
        String[] had = tv.set("searches:" + tv.who(), "").split("\n");
        if (!had[0].isEmpty()) {
            heading("Searched before");
            Flow f = new Flow(app, ui.px(12), ui.px(12));
            for (String s : had) f.addView(ui.pill(s, 60, 26, Ui.GLASS, Ui.TEXT, () -> { set(s); firstResult(); }));
            out.addView(f, ui.lp(1176, -2, 20, 16));
        }
        TextView t = ui.text(tv.services.isEmpty() || adding ? "An address such as archive.org, or any words" : "A name, an actor, a director or a kind such as \u201chorror\u201d", 28, 500, Ui.SOFT);
        t.setLineSpacing(0, 1.25f);
        out.addView(t, ui.lp(1000, -2, 20, out.getChildCount() == 0 ? 0 : 30));
        rows();
    }

    private Object from;
    /** The rows of Home under it, from which somebody can begin without typing. */
    private void rows() {
        HomeRows home = app.discover == null || tv.services.isEmpty() ? null : app.discover.rowsOfHome.now();
        from = home == null ? tv.catalog : home;
        boolean every = scope.equals("Everything"), films = every || scope.equals("Movies"), shows = every || scope.equals("Shows");
        if (tv.services.isEmpty() || !films && !shows) return;
        int n = 0;
        if (home != null) for (String name : new String[]{HomeRows.TOP, HomeRows.FILMS, HomeRows.SHOWS, HomeRows.NEW, HomeRows.EPISODES}) for (HomeRows.Row r : home.rows.values()) if (r.name.equals(name)) {
            List<Item> l = new ArrayList<>();
            for (HomeRows.Entry e : r.all) l.add(e.item);
            n += row(name, l, films, shows);
        }
        if (n > 0) return;
        if (films) row(HomeRows.NEW, tv.catalog.front(Item.MOVIE).fresh, true, false);
        if (shows) row("New shows", tv.catalog.front(Item.SERIES).fresh, false, true);
    }
    private int row(String name, List<Item> all, boolean films, boolean shows) {
        List<Item> l = new ArrayList<>();
        for (Item t : all) if (l.size() < 12 && t != null && (t.kind == Item.MOVIE ? films : t.kind == Item.SERIES && shows) && tv.ok(t) && !l.contains(t)) l.add(t);
        if (l.isEmpty()) return 0;
        posters(name, l, false);
        return 1;
    }
    /** The lists were loaded only now, or are others: only while nobody typed or is in them. */
    @Override void changed() {
        if (closed || !query.trim().isEmpty() || out.findFocus() != null) return;
        HomeRows home = app.discover == null ? null : app.discover.rowsOfHome.now();
        if (from != (home == null ? tv.catalog : home)) ideas();
    }

    private void show(String q, Results r) {
        out.removeAllViews();
        scroll.scrollTo(0, 0);
        if (r.titles.instead != null) {
            SpannableString s = new SpannableString("Showing results for " + r.titles.instead);
            s.setSpan(new android.text.style.StyleSpan(android.graphics.Typeface.BOLD), 20, s.length(), 0);
            out.addView(ui.text(s, 28, 500, Ui.SOFT), ui.lp(-1, -2, 20, 0));
        }
        boolean every = scope.equals("Everything"), address = !q.contains(" ") && Patterns.WEB_URL.matcher(q).matches();
        if (scope.equals("Web") || every && address) web(q, address);
        List<Item> movies = new ArrayList<>(), channels = new ArrayList<>(), others = new ArrayList<>(), more = new ArrayList<>();
        for (Catalog.Hit h : r.titles.hits) (h.item.kind == Item.LIVE ? channels : movies).add(h.item);
        for (Catalog.Hit h : r.titles.others) (h.item.kind == Item.LIVE ? more : others).add(h.item);
        String of = scope.equals("Movies") ? "Movies" : scope.equals("Shows") ? "Shows" : "Movies and shows";
        if (every) {
            if (!r.titles.hits.isEmpty()) {
                Item b = r.titles.hits.get(0).item;
                best(b);
                movies.remove(b);
                channels.remove(b);
            }
            if (!movies.isEmpty()) posters(of, movies.subList(0, Math.min(15, movies.size())), false);
            if (!channels.isEmpty()) { heading("Channels"); for (Item t : channels.subList(0, Math.min(3, channels.size()))) channel(t); }
            if (!others.isEmpty()) posters("By actor, director or kind", others.subList(0, Math.min(15, others.size())), false);
        } else if (scope.equals("Channels")) {
            for (Item t : channels.subList(0, Math.min(40, channels.size()))) channel(t);
            if (!more.isEmpty()) { heading("Channels of this kind"); for (Item t : more.subList(0, Math.min(20, more.size()))) channel(t); }
        } else {
            if (!movies.isEmpty()) posters(of, movies.subList(0, Math.min(60, movies.size())), true);
            if (!others.isEmpty()) posters("By actor, director or kind", others.subList(0, Math.min(30, others.size())), true);
        }
        List<TvDb.Soon> soon = new ArrayList<>();
        long since = System.currentTimeMillis();
        for (TvDb.Soon x : r.soon) {
            Item c = tv.catalog.channel(x.service, x.epg);
            if (c == null || !tv.ok(c)) continue;
            for (Item v = c; v != null; v = v.next) if (v.moved != 0 && v.service == x.service && x.epg.equals(v.epg)) { TvDb.Soon y = new TvDb.Soon(); y.service = x.service; y.epg = x.epg; y.show = x.show.moved(v.moved); x = y; break; }
            if (x.show.stop > since) soon.add(x);
        }
        if (!soon.isEmpty()) {
            heading("On now and soon");
            for (TvDb.Soon x : soon) {
                Item t = tv.catalog.channel(x.service, x.epg);
                boolean now = x.show.at(System.currentTimeMillis());
                Line l = new Line(app, 0);
                l.channel(t.name, tv.db.more(t.id)[0]).words(x.show.title, t.name + (now ? ", on now until " + Tv.clock(x.show.stop) : ", " + Tv.day(x.show.start) + " at " + Tv.clock(x.show.start)), now ? "Watch" : "Remind me");
                l.press(() -> { used(); if (now) live(t); else { Recorder.add(app, tv, t, x.show, false); app.say("We\u2019ll remind you at " + Tv.clock(x.show.start), R.drawable.ic_bell, 3000); } }, null);
                line(l);
            }
        }
        if (every && !r.history.isEmpty()) heading("From your history");
        for (Map.Entry<String, List<Object>> e : r.history.entrySet()) {
            if (!every) heading(e.getKey());
            for (Object o : e.getValue()) {
                Line l = new Line(app, 0);
                if (o instanceof Store.Page) {
                    Store.Page p = (Store.Page) o;
                    Bitmap i = app.brands.icon(p.url);
                    l.mark(nameOf(p), null, i).words(p.title, Store.host(p.url), MainActivity.ago(p.time)).press(() -> { used(); app.open(p.url); }, () -> app.historyOptions(p));
                } else {
                    TvDb.Watched w = (TvDb.Watched) o;
                    l.mark(w.title, w.icon, null).words(w.title, HistoryScreen.state(w), MainActivity.ago(w.time)).press(() -> { used(); app.resume(w); }, null);
                }
                line(l);
            }
        }
        if (out.getChildCount() == (r.titles.instead == null ? 0 : 1)) out.addView(ui.text(scope.equals("History") ? "Nothing in your history matches." : tv.doing != null ? tv.doing + ". Try again in a moment." : "Nothing found.", 28, 500, Ui.SOFT), ui.lp(-1, -2, 20, 0));
        if (r.titles.hits.isEmpty() && r.titles.others.isEmpty() && (scope.equals("Movies") || scope.equals("Shows") || scope.equals("Channels"))) out.addView(ui.button("Search everything", R.drawable.ic_search, 72, Ui.GLASS, () -> { choose("Everything"); firstResult(); }), ui.lp(-2, 72, 20, 24));
        if (every && !address) { heading("The web"); web(q, false); }
    }

    private void web(String q, boolean address) {
        if (address) {
            Line a = new Line(app, 0);
            a.mark(q, null, null).words("Open " + q, "Website", "").press(() -> app.enter(q, false), null);
            line(a);
            Line b = new Line(app, 0);
            b.mark("+", null, null).words("Open and keep on Home", q, "").press(() -> app.enter(q, true), null);
            line(b);
        }
        for (Store.Page p : app.store.sites) if (tv.catalog.score(q, p.title + " " + Store.host(p.url).replace('.', ' ')) > 0.7f) {
            Line l = new Line(app, 0);
            l.mark(p.title, null, app.brands.icon(p.url)).words(p.title, Store.host(p.url), "On Home").press(() -> app.open(p.url), null);
            line(l);
        }
        Line w = new Line(app, 0);
        w.mark("Web", null, null).words("Search the web", "\u201c" + q + "\u201d", "").press(() -> { used(); app.open("https://duckduckgo.com/?q=" + Http.enc(q)); }, null);
        line(w);
    }

    private void best(Item t) {
        String[] m = tv.db.more(t.id);
        LinearLayout l = ui.line();
        l.setGravity(android.view.Gravity.TOP);
        if (t.kind == Item.LIVE) l.addView(ui.letter(t.name, 160), ui.lp(160, 160, 20, 12));
        else { Poster p = new Poster(app, 200, 296); p.set(t, m[0]); p.setOnClickListener(v -> go(t)); l.addView(p, ui.lp(224, 320, 8, 0)); }
        LinearLayout w = ui.column();
        w.addView(ui.text("Best match", 26, 500, Ui.SOFT));
        TextView n = ui.title(t.name, 52);
        n.setMaxLines(2);
        w.addView(n, ui.lp(-1, -2, 0, 8));
        LinearLayout facts = ui.line();
        BrowseScreen.marks(ui, facts, t.kind == Item.LIVE ? "Channel" + (t.num > 0 ? " " + t.num : "") + (tv.onNow(t).isEmpty() ? "" : ", " + tv.onNow(t) + " is on now") : Tv.facts(t), t.kind == Item.LIVE ? null : t, 26);
        w.addView(facts, ui.lp(-1, 38, 0, 8));
        LinearLayout b = ui.line();
        b.addView(ui.button(t.kind == Item.LIVE ? "Watch" : t.kind == Item.SERIES ? "Episodes" : "Play", R.drawable.ic_play, 72, Ui.GLASS, () -> { if (t.kind == Item.MOVIE) { used(); app.playMovie(t); } else go(t); }));
        if (t.kind == Item.MOVIE) b.addView(ui.button("Details", 0, 72, Ui.GLASS, () -> go(t)), ui.lp(-2, 72, 14, 0));
        w.addView(b, ui.lp(-1, 72, 0, 22));
        l.addView(w, ui.lp(900, -2, 28, 14));
        out.addView(l, ui.lp(-1, -2, 0, 0));
        ground(ui.tone(t.name, m[0]));
    }

    /** The heading also says which one is highlighted and what it comes in, as pictures do not. */
    private void posters(String name, List<Item> l, boolean grid) {
        LinearLayout h = ui.line(), about = ui.line();
        h.addView(ui.text(name, 28, 600, Ui.TEXT));
        h.addView(about, ui.lp(-1, -2, 28, 0));
        out.addView(h, ui.lp(1176, 38, 20, out.getChildCount() == 0 ? 0 : 24));
        int per = grid ? 5 : l.size();
        for (int i = 0; i < l.size(); i += per) {
            LinearLayout r = ui.line();
            for (Item t : l.subList(i, Math.min(l.size(), i + per))) {
                Poster p = grid ? new Poster(app, 213, 317) : new Poster(app, 168, 250);
                p.set(t, tv.db.more(t.id)[0]);
                p.focus = on -> { if (on) { String f = Tv.facts(t); BrowseScreen.marks(ui, about, t.name + (f.isEmpty() ? "" : ", " + f), t, 24); } else about.removeAllViews(); };
                p.setOnClickListener(v -> go(t));
                p.setTag(R.id.play, (Runnable) () -> { used(); if (t.kind == Item.LIVE) live(t); else app.playTitle(t); });
                p.setOnLongClickListener(v -> { app.titleOptions(t); return true; });
                r.addView(p);
            }
            if (grid) { out.addView(r, ui.lp(-1, 341, 8, 0)); continue; }
            android.widget.HorizontalScrollView s = ui.strip(120);
            s.setPadding(0, 0, ui.px(96), 0);
            s.addView(r);
            out.addView(s, ui.lp(-1, 274, 8, 4));
        }
    }

    private void channel(Item t) {
        Line l = new Line(app, 0);
        String on = tv.onNow(t);
        l.channel(t.name, tv.db.more(t.id)[0]).words(t.name, (t.num > 0 ? "Channel " + t.num : "Channel") + (on.isEmpty() ? "" : ", " + on + " is on now"), "Watch").press(() -> { used(); live(t); }, () -> app.titleOptions(t));
        line(l);
    }

    private void live(Item t) { Play p = Play.of(tv, t); p.around = tv.catalog.channels; app.watch(p, 0); }
    private void go(Item t) { used(); if (t.kind == Item.LIVE) live(t); else app.openTitle(t); }

    /** Keeps a search that led somewhere. */
    private void used() {
        String q = query.trim();
        StringBuilder b = new StringBuilder(q);
        int n = 1;
        for (String s : tv.set("searches:" + tv.who(), "").split("\n")) if (!s.isEmpty() && !s.equals(q) && n++ < 8) b.append('\n').append(s);
        tv.keep("searches:" + tv.who(), b);
    }

    private void firstResult() {
        if (!query.equals(ran)) run();
        settle(420, () -> { if (finding) { firstResult(); return; } View v = out.findFocus(); if (v == null) { java.util.ArrayList<View> l = new java.util.ArrayList<>(); out.addFocusables(l, FOCUS_DOWN); if (!l.isEmpty()) l.get(0).requestFocus(); else focusFirst(); } });
    }

    @Override public void focusFirst() { typing.focusFirst(); }
    @Override public void closed() { typing.ime(false); super.closed(); }
}
