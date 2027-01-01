package dev.couch.browser;

import android.annotation.SuppressLint;
import android.content.res.ColorStateList;
import android.view.Gravity;
import android.view.View;
import android.widget.FrameLayout;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;

/** What there is to add: six ways, each with its own next page. */
@SuppressLint("ViewConstructor")
final class Sources extends Page {
    private static final int WIDE = 540, HIGH = 253, GAP = 24, TOP = 407, TONE = 0xFF6D28D9;
    private final View[] cards = new View[6];

    Sources(MainActivity app) {
        super(app, Start.going(app.tv) ? null : "Home");
        theme();
        ground(TONE);
        addView(ui.title("Add what you watch", 68), ui.at(Ui.LEFT, 290, -2, -2));
        card(0, "TV service", "Xtream login", R.drawable.ic_tv, () -> login("xtream"));
        card(1, "Playlist", "M3U link", R.drawable.ic_menu, () -> login("m3u"));
        card(2, "Media server", "Plex, Jellyfin or Emby", R.drawable.ic_server, () -> app.go(new JellyfinScreen(app, null)));
        card(3, "Folder", "Films on LectusPlay Home", R.drawable.ic_folder, this::folder);
        card(4, "Link", "One film or channel", R.drawable.ic_link, this::link);
        card(5, "From another device", "Everything you have there", R.drawable.ic_sync, () -> Start.join(app));      // SYNC: the page of the sync goes behind Start.join
        if (tv.home.joined() && tv.services.isEmpty()) {
            if (tv.home.web()) addView(ui.text("Or add it in any browser at " + tv.home.page() + ". It then comes here by itself.", 28, 500, Ui.SOFT), ui.at(Ui.LEFT, TOP + 2 * HIGH + GAP + 36, 1500, -2));
            Loading.every(this, () -> { if (!closed && !tv.services.isEmpty() && app.screen() == this && app.panel() == null) app.goHome(); });      // it did
        }
        for (int i = 0; i < 3; i++) menu(cards[i]);
        for (int i = 0; i < 6; i++) {
            if (i % 3 == 2) cards[i].setNextFocusRightId(cards[i].getId());
            if (i > 2) cards[i].setNextFocusDownId(cards[i].getId());
            if (menu == null && i % 3 == 0) cards[i].setNextFocusLeftId(cards[i].getId());
        }
    }

    private void card(int n, String name, String sub, int icon, Runnable press) {
        FrameLayout c = new FrameLayout(app);
        ImageView i = ui.icon(icon, Ui.TEXT);
        c.addView(i, ui.at(32, 32, 46, 46));
        LinearLayout w = ui.column();
        TextView a = ui.text(name, 30, 700, Ui.TEXT), b = ui.text(sub, 24, 500, Ui.SOFT);
        Ui.oneLine(a);
        Ui.oneLine(b);
        w.addView(a);
        w.addView(b, ui.lp(-2, -2, 0, 8));
        FrameLayout.LayoutParams p = new FrameLayout.LayoutParams(-1, -2, Gravity.BOTTOM);
        p.setMargins(ui.px(32), 0, ui.px(32), ui.px(32));
        c.addView(w, p);
        c.setBackground(ui.round(Ui.GLASS, 30));
        c.setContentDescription(name);
        c.setId(generateViewId());
        Ui.press(c);
        c.setOnClickListener(v -> press.run());
        c.setOnFocusChangeListener((v, on) -> {
            c.setBackground(ui.round(on ? Ui.HI : Ui.GLASS, 30));
            a.setTextColor(on ? Ui.ON : Ui.TEXT);
            b.setTextColor(on ? Ui.alpha(Ui.ON, 0xB3) : Ui.SOFT);
            i.setImageTintList(ColorStateList.valueOf(on ? Ui.ON : Ui.TEXT));
        });
        addView(cards[n] = c, ui.at(Ui.LEFT + n % 3 * (WIDE + GAP), TOP + n / 3 * (HIGH + GAP), WIDE, HIGH));
    }

    private void login(String kind) { TvDb.Service s = new TvDb.Service(); s.kind = kind; app.go(new ConnectScreen(app, s)); }

    /** Films on LectusPlay Home need nothing more than being joined to it. */
    private void folder() {
        Home h = tv.home;
        if (!h.joined()) { app.say("Connect this TV to LectusPlay Home first", R.drawable.ic_sync, 5000); Start.join(app); return; }
        TvDb.Service s = HomeFilms.service(h.at(), h.id(), h.token(), h.name());
        for (TvDb.Service o : tv.services) if (o.folder() && HomeFilms.home(o).equals(s.ids)) { s.id = o.id; s.name = o.name; s.ids = o.ids; }
        app.go(new Load(app, s));
    }

    private void link() {
        app.askLong("Link to a film or a channel", "http://example.com/film.mp4", "", typed -> {
            if (typed.trim().isEmpty()) return;
            app.say("Looking at the link\u2026", R.drawable.ic_link, 15000);
            tv.ask(() -> Links.look(typed), (l, why) -> {
                if (closed) return;
                app.hush();
                if (l == null) { app.say(why instanceof Sync.Problem ? why.getMessage() : "That link can\u2019t be used.", R.drawable.ic_alert, 6000); return; }
                if (l.list) { TvDb.Service s = new TvDb.Service(); s.kind = "m3u"; s.server = l.url; app.say("That is a playlist with several in it", R.drawable.ic_menu, 5000); app.go(new ConnectScreen(app, s)); return; }
                app.ask(l.film ? "Name of the film" : "Name of the channel", l.film ? "Film" : "Channel", l.name, name -> app.go(new Load(app, Links.with(tv, l, name.trim().isEmpty() ? l.name : name))));
            });
        });
    }

    @Override public void focusFirst() { (last != null && last.isAttachedToWindow() && last != menu ? last : cards[0]).requestFocus(); }

    // ---------------------------------------------------------------- after it: the lists come in

    /** Loads what was just added and says how far it is. */
    @SuppressLint("ViewConstructor")
    static final class Load extends Page {
        private final TvDb.Service s;
        private final LinearLayout all;
        private View first;

        Load(MainActivity app, TvDb.Service s) {
            super(app, null);
            this.s = s;
            theme();
            all = ui.column();
            addView(all, ui.at(Ui.LEFT, 110, 940, -2));
            begin();
        }

        private void begin() {
            final boolean fresh = s.id == 0;
            tv.add(s, (x, why) -> {
                if (closed) return;
                if (why != null) { if (fresh) s.id = 0; failed(why); return; }
                if (tv.status != null && tv.status.stopped) { app.goHome(); return; }
                app.goHome();
            });
            final Status mine = tv.status;
            all.removeAllViews();
            all.addView(ui.title("Loading " + s.name, 68));
            all.addView(new Loading.Card(app), ui.lp(-1, -2, 0, 30));
            LinearLayout b = ui.line();
            b.addView(first = ui.button("Carry on, it loads by itself", R.drawable.ic_home, 76, Ui.GLASS, app::goHome), ui.lp(-2, 76, 0, 0));
            b.addView(ui.button("Stop", R.drawable.ic_stop, 76, Ui.GLASS, mine::halt), ui.lp(-2, 76, 20, 0));
            all.addView(b, ui.lp(-2, 76, 0, 28));
            Ui.closeEnds(b);
            first.requestFocus();
        }

        private void failed(Exception why) {
            all.removeAllViews();
            all.addView(ui.title(s.name + " did not load", 68));
            TextView t = ui.text(why.getMessage(), 28, 600, 0xFFFFC857);
            t.setLineSpacing(0, 1.2f);
            all.addView(t, ui.lp(-1, -2, 0, 30));
            LinearLayout b = ui.line();
            b.addView(first = ui.button("Try again", R.drawable.ic_reload, 76, Ui.GLASS, this::begin), ui.lp(-2, 76, 0, 0));
            b.addView(ui.button("Back", R.drawable.ic_back, 76, Ui.GLASS, app::pop), ui.lp(-2, 76, 20, 0));
            all.addView(b, ui.lp(-2, 76, 0, 28));
            Ui.closeEnds(b);
            first.requestFocus();
        }

        @Override public void focusFirst() { first.requestFocus(); }
    }
}
