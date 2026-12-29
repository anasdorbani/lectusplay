package dev.couch.browser;

import android.view.KeyEvent;

/** Which page the app opens with: the welcome the first time, going on where somebody left it, "Who's watching?" later, or Home. */
final class Start {
    /** The steps of the first time, as they are kept in "start". Nothing kept: it never began. */
    static final String ADD = "add", WHO = "who", DONE = "done";
    /** Away for longer than this, somebody else may have sat down. */
    static final long AWAY = 30 * 60000;
    private Start() { }

    /** Where the first time stands. Whoever used the app before it had one is done with it. */
    static String step(MainActivity app) {
        Tv tv = app.tv;
        String s = tv.set("start", "");
        if (s.equals(DONE)) return s;
        boolean made = !tv.set("people", "").isEmpty();
        if (s.isEmpty() ? made || !tv.services.isEmpty() || used(app.store) : made && !tv.services.isEmpty()) { tv.keep("start", DONE); return DONE; }
        return tv.services.isEmpty() ? s.isEmpty() ? s : ADD : WHO;      // a service that went away has to be added again
    }

    /** Websites were opened or changed. */
    private static boolean used(Store s) { return !s.history.isEmpty() || s.flag("hinted") || s.sites.size() != 4; }

    /** The first time is not over yet. */
    static boolean going(Tv tv) { return !tv.set("start", "").equals(DONE); }

    /** With several people, unless somebody turned it off; alone only once, so that it is found. */
    static boolean asks(Tv tv) { return tv.on("askwho", true) && (tv.people().size() > 1 || !tv.services.isEmpty() && !tv.on("metwho", false)); }

    /** The first page. `again`: the system took the app away meanwhile and brings it back by itself. */
    static void open(MainActivity app, boolean again) {
        String s = step(app);
        if (s.equals(WHO)) app.show(new PersonScreen(app));
        else if (!s.equals(DONE)) { app.show(new WelcomeScreen(app)); if (s.equals(ADD)) add(app); }
        else if (app.tv.locked() || asks(app.tv) && (!again || longAway(app.tv))) app.show(new WhoScreen(app, true));
        else app.showHome();
    }

    static void left(Tv tv) { tv.keep("left", System.currentTimeMillis()); }
    private static boolean longAway(Tv tv) {
        long t;
        try { t = Long.parseLong(tv.set("left", "0")); } catch (NumberFormatException e) { t = 0; }
        long gone = System.currentTimeMillis() - t;
        return gone < 0 || gone > AWAY;
    }

    /** Back from the background. The page from before stays under the question. */
    static void back(MainActivity app) {
        android.view.View s = app.screen();
        if (app.tv.locked() && !going(app.tv)) { if (!(s instanceof WhoScreen)) app.show(new WhoScreen(app, true)); return; }
        if (going(app.tv) || !asks(app.tv) || !longAway(app.tv) || app.tv.watching.getAsBoolean()) return;
        if (s == null || s instanceof PlayerScreen || s instanceof MultiScreen || s instanceof ConnectScreen || s instanceof Sources || s instanceof Sources.Load || s instanceof JellyfinScreen || s instanceof WhoScreen || s instanceof PersonScreen || s instanceof SmallScreens.Pin) return;
        app.go(new WhoScreen(app, false));
    }

    /** The page where people say what they watch. */
    static void add(MainActivity app) {
        app.tv.keep("start", ADD);
        app.go(new Sources(app));
    }

    /** Everything from another device. */
    static void join(MainActivity app) { app.go(new JoinScreen(app, () -> joined(app))); }

    /** People and lists came from another device: they only have to say who is there. */
    private static void joined(MainActivity app) {
        if (!going(app.tv)) { app.goHome(); return; }
        if (app.tv.services.isEmpty() && app.tv.set("people", "").isEmpty() && !app.tv.home.records.coming()) { app.show(new WelcomeScreen(app)); add(app); return; }      // the first one there: nothing to bring
        app.tv.keep("start", DONE);
        app.show(new WhoScreen(app, true));
    }

    /** Somebody signed in with their password: that says who is there, and counts for more than a PIN. */
    static void in(MainActivity app, Tv.Person p) {
        Tv tv = app.tv;
        tv.keep("start", DONE);
        tv.keep("metwho", true);
        if (app.discover != null) app.discover.forget();
        tv.let(p);
        tv.become(p);
        app.goHome();
        app.say("Hello " + p.name, R.drawable.ic_check, 4000);
    }

    /** A login was accepted. During the first time the lists load behind "Who are you?". */
    static boolean signed(MainActivity app) {
        Tv tv = app.tv;
        if (tv.signed == 0) return false;
        tv.signed = 0;
        if (!going(tv) || tv.services.isEmpty() || app.screen() instanceof JoinScreen) return false;      // joined() goes on from there
        tv.keep("start", WHO);
        app.show(new PersonScreen(app));
        return true;
    }

    /** Keys that would open another page while the TV asks something. */
    static boolean mute(KeyEvent e) {
        switch (e.getKeyCode()) {
            case KeyEvent.KEYCODE_GUIDE: case KeyEvent.KEYCODE_TV: case KeyEvent.KEYCODE_CHANNEL_UP: case KeyEvent.KEYCODE_CHANNEL_DOWN: case KeyEvent.KEYCODE_SEARCH: return true;
            default: return false;
        }
    }
}
