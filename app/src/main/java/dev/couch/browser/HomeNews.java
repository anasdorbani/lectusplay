package dev.couch.browser;

import android.os.SystemClock;
import android.view.View;

import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Deque;
import java.util.List;

/** What comes from Home while the app is open: a new place in Continue, devices that want to join, and those that have. */
@androidx.media3.common.util.UnstableApi
final class HomeNews implements Home.Watcher {
    /** Over a film a question does not stay for minutes: it comes back when the film is over. */
    static final int FILM = 20000;
    static final int CAME = 4000;

    private final MainActivity app;
    private final Runnable look = this::look, hide = this::hide, done = this::done;
    private JoinBanner banner;
    /** The question in the banner now, and the one that made way for the film. */
    private String open, later = "";
    private final Deque<String[]> came = new ArrayDeque<>();
    /** Whom this TV let in a moment ago: said already. */
    private String said = "";
    private long saidAt;

    HomeNews(MainActivity app) { this.app = app; }
    private final Rooms.Heard rooms = () -> asks(app().tv.home.asks());
    private MainActivity app() { return app; }
    /** Questions to watch along come as soon as the app is in front. */
    void begin() { app.tv.rooms.hear(rooms, true); }

    /** For the keys of the remote. */
    JoinBanner banner() { return banner; }

    @Override public void went() { if (app.screen() instanceof HomeScreen) ((HomeScreen) app.screen()).continued(); }

    @Override public void asks(List<Home.Ask> l) {
        boolean still = false;
        for (Home.Ask a : l) still |= a.id.equals(open);
        for (Rooms.Ask a : app.tv.rooms.asks) still |= a.id().equals(open);
        if (open != null && !still) drop();                         // answered elsewhere, or too late
        look();
    }

    @Override public void came(String name, String kind) {
        if (!app.tv.home.tells() || name.equals(said) && SystemClock.uptimeMillis() - saidAt < 30000) return;
        came.add(new String[]{name, kind});
        look();
    }

    /** The switch in Settings was turned. */
    void turned() { if (!app.tv.home.tells()) { drop(); came.clear(); } look(); }

    void close() { app.tv.rooms.hear(rooms, false); drop(); app.tv.main.removeCallbacks(look); came.clear(); }

    private void drop() {
        app.tv.main.removeCallbacks(hide);
        app.tv.main.removeCallbacks(done);
        if (banner != null) banner.close();
        banner = null;
        open = null;
    }
    private void hide() { if (banner != null && !banner.open()) { later = open == null ? "" : open; drop(); look(); } }
    private void done() { drop(); look(); }

    /** Something plays, in a small picture too, or a website is open. */
    private boolean film() { View s = app.screen(); return s == null || s instanceof PlayerScreen || s instanceof MultiScreen || app.tv.watching.getAsBoolean(); }

    private void look() {
        app.tv.main.removeCallbacks(look);
        Home home = app.tv.home;
        if (MainActivity.showing != app || !home.tells()) return;
        if (banner != null) {
            // The film is over, and the question still there.
            if (open != null && !banner.open()) { if (mayTake()) banner.ask(); else app.tv.main.postDelayed(look, 2000); }
            return;
        }
        if (!came.isEmpty() && app.settled()) {
            String[] c = came.poll();
            show(new JoinBanner(app, c[0] + " is connected", Devices.icon(c[1]), null, null, null, null));
            app.tv.main.postDelayed(done, CAME);
            return;
        }
        boolean waits = !came.isEmpty();
        Rooms rooms = app.tv.rooms;
        for (Rooms.Ask a : rooms.asks) if (!rooms.wasPut(a)) {
            waits = true;
            if (!app.settled() || personal() || app.tv.locked() || !app.tv.ready) continue;
            Home.Ask q = new Home.Ask();
            q.id = a.id(); q.kind = "room"; q.name = a.title.optString("name"); q.match = "";
            show(new JoinBanner(app, rooms.name(a.from) + " wants to watch with you", R.drawable.ic_users, q, "Not now", in -> { rooms.put(a); done(); if (in) Together.join(app, a); else rooms.no(a); }, () -> { rooms.put(a); done(); }));
            open = a.id();
            if (mayTake()) banner.ask(); else app.tv.main.postDelayed(look, 2000);
            return;
        }
        for (Home.Ask a : home.asks()) if (!home.wasPut(a)) {
            waits = true;
            if (!app.settled() || personal() || film() && a.id.equals(later)) continue;
            boolean admin = app.tv.isAdmin();                       // a no counts on every device, so it is the admin's too
            show(new JoinBanner(app, a.name + " wants to join", Devices.icon(a.kind), a, admin ? "No" : "Not now",
                in -> { home.put(a); done(); if (in) app.needAdmin("Only the admin lets devices in.", () -> answer(app, a, true)); else if (admin) answer(app, a, false); },
                () -> { home.put(a); done(); }));
            open = a.id;
            if (mayTake()) banner.ask();
            else { if (!a.id.equals(later)) app.tv.main.postDelayed(hide, FILM); app.tv.main.postDelayed(look, 2000); }
            return;
        }
        if (waits) app.tv.main.postDelayed(look, 2000);
    }

    /** Somebody says who they are, or types a PIN. */
    private boolean personal() {
        View s = app.screen();
        return s instanceof ConnectScreen || s instanceof JoinScreen || s instanceof SmallScreens.Pin || s instanceof WelcomeScreen || s instanceof WhoScreen || s instanceof PersonScreen;
    }
    /** Whether it may have the highlight by itself: never over a film, a website or where something is typed. */
    private boolean mayTake() { return !film() && app.calm() && !personal() && !(app.screen() instanceof SearchScreen); }

    private void show(JoinBanner b) { banner = b; app.over(b); }

    /** The question as a panel, for a row of Settings, Your devices. */
    static void ask(MainActivity app, Home.Ask a) {
        app.tv.home.put(a);
        List<SidePanel.Item> l = new ArrayList<>();
        l.add(new SidePanel.Item("Let it in", R.drawable.ic_check, a.match, () -> app.needAdmin("Only the admin lets devices in.", () -> answer(app, a, true))).front());
        boolean admin = app.tv.isAdmin();
        l.add(new SidePanel.Item(admin ? "No" : "Not now", R.drawable.ic_remove, null, () -> { if (admin) answer(app, a, false); }));
        app.openPanel("Let " + a.name + " in?", "It shows the number " + a.match + ". It gets your lists and your TV services.", l);
    }

    private static void answer(MainActivity app, Home.Ask a, boolean in) {
        app.tv.ask(() -> app.tv.home.let(a, in), (ok, why) -> {
            if (why != null) app.say(app.tv.home.trouble(), R.drawable.ic_alert, 4000);
            else if (!ok) app.say(a.name + " no longer asks", R.drawable.ic_info, 3000);
            else if (in) app.news().let(a);
        });
    }
    private void let(Home.Ask a) {
        if (!app.tv.home.tells()) { app.say(a.name + " is connected", R.drawable.ic_check, 3000); return; }
        said = "";
        came(a.name, a.kind);
        said = a.name;
        saidAt = SystemClock.uptimeMillis();
    }
}
