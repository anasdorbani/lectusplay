package dev.couch.browser;

/** Counts what somebody watches, also in the small pictures beside a list, and ends it when their time is over. */
final class Minutes {
    private final MainActivity app;
    private final Tv tv;
    private long last;
    private long counted;
    private int who = -1;
    private boolean played, told, runs;
    /** The tests have no picture that moves. */
    java.util.function.BooleanSupplier plays;
    private final Runnable tick = this::tick;

    Minutes(MainActivity app) { this.app = app; tv = app.tv; plays = app::playing; }

    void start() { runs = true; last = 0; played = false; tick(); }
    void stop() { runs = false; tv.main.removeCallbacks(tick); }

    /** Every two seconds while the app is in front. A pause does not count. */
    void tick() {
        tv.main.removeCallbacks(tick);
        if (!runs) return;
        tv.main.postDelayed(tick, 2000);
        long now = android.os.SystemClock.uptimeMillis();
        boolean moves = plays.getAsBoolean();
        if (tv.seeing() != null || tv.isAdmin()) { counted = 0; last = 0; played = false; told = false; return; }
        if (tv.who() != who) { who = tv.who(); counted = 0; told = false; played = false; }
        if (played && moves && last > 0) counted += Math.min(5000, now - last);
        last = now;
        played = moves;
        long time = System.currentTimeMillis();
        while (counted >= 60000) { counted -= 60000; Limits.watched(tv, who, time); }
        Limits l = Limits.of(tv, who);
        if (!l.timed()) { told = false; return; }
        int left = l.left(tv, who, time);
        if (left == 0) app.timeOver();
        else if (left > 5) told = false;
        else if (!told && app.screen() instanceof PlayerScreen) { told = true; app.say(left == 1 ? "1 minute left" : left + " minutes left", R.drawable.ic_timer, 6000); }
    }
}
