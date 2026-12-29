package dev.couch.browser;

import android.os.SystemClock;

import java.util.ArrayList;
import java.util.List;

/** What comes from Home while the app is open: a new place in Continue, and devices that want to join. */
@androidx.media3.common.util.UnstableApi
final class HomeNews implements Home.Watcher {
    private final MainActivity app;
    private final Runnable look = this::look;
    /** The question on the screen now. */
    private static String open;
    private static SidePanel panel;

    HomeNews(MainActivity app) { this.app = app; }

    @Override public void went() { if (app.screen() instanceof HomeScreen) ((HomeScreen) app.screen()).continued(); }

    @Override public void asks(List<Home.Ask> l) {
        boolean still = false;
        for (Home.Ask a : l) still |= a.id.equals(open);
        if (open != null && !still) { if (app.panel() != null && app.panel() == panel) app.closePanel(); open = null; panel = null; }      // answered elsewhere, or too late
        look();
    }

    /** Never over a film or a page where something is typed: there it is a short note, or waits. */
    private void look() {
        app.tv.main.removeCallbacks(look);
        List<Home.Ask> l = app.tv.home.asks();
        if (l.isEmpty() || MainActivity.showing != app) return;
        android.view.View s = app.screen();
        boolean film = s == null || s instanceof PlayerScreen || s instanceof MultiScreen;
        boolean later = !film && (!app.calm() || s instanceof ConnectScreen || s instanceof JoinScreen || s instanceof SmallScreens.Pin || s instanceof WelcomeScreen || s instanceof WhoScreen || s instanceof PersonScreen || s instanceof SearchScreen);
        if (later) { app.tv.main.postDelayed(look, 2000); return; }
        for (Home.Ask a : l) if (app.tv.home.first(a)) {
            if (film) { app.say(a.name + " wants to join. " + (app.tv.isAdmin() ? "Answer in Settings, Your devices" : "The admin can let it in"), R.drawable.ic_sync, 6000); return; }
            ask(app, a);
            if (l.size() > 1) app.tv.main.postDelayed(look, 2000);
            return;
        }
    }

    static void ask(MainActivity app, Home.Ask a) {
        final long at = SystemClock.uptimeMillis();
        List<SidePanel.Item> l = new ArrayList<>();
        // It may come up just as somebody presses OK for something else: that press does not count.
        l.add(new SidePanel.Item("Let it in", R.drawable.ic_check, a.match, () -> { if (SystemClock.uptimeMillis() - at < 700) ask(app, a); else app.needAdmin("Only the admin lets devices in.", () -> answer(app, a, true)); }).front());
        boolean admin = app.tv.isAdmin();                           // a no counts on every device, so it is the admin's too
        l.add(new SidePanel.Item(admin ? "No" : "Not now", R.drawable.ic_remove, null, () -> { if (SystemClock.uptimeMillis() - at < 700) ask(app, a); else if (admin) answer(app, a, false); }));
        app.openPanel("Let " + a.name + " in?", "It shows the number " + a.match + ". It gets your lists and your TV services.", l);
        open = a.id;
        panel = app.panel();
    }

    private static void answer(MainActivity app, Home.Ask a, boolean in) {
        open = null;
        panel = null;
        app.tv.ask(() -> app.tv.home.let(a, in), (ok, why) -> {
            if (why != null) app.say(app.tv.home.trouble(), R.drawable.ic_alert, 4000);
            else if (!ok) app.say(a.name + " no longer asks", R.drawable.ic_info, 3000);
            else if (in) app.say(a.name + " is in", R.drawable.ic_check, 3000);
        });
    }
}
