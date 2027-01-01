package dev.couch.browser;

import android.view.Gravity;
import android.view.View;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.TextView;

import org.json.JSONException;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Set;

/** Watching together in the player: the faces at the top, what somebody did, and the keys that count for all. */
@androidx.media3.common.util.UnstableApi
final class Together implements Rooms.Heard {
    private final MainActivity app;
    private final PlayerScreen screen;
    private final Engine engine;
    private final Rooms rooms;
    private final RoomPlay along;
    private final LinearLayout sign;
    private final TextView words;
    private String in, shown = "", fetching = "";
    private int said;
    private long saidAt;
    private boolean over;
    private final Runnable tick = this::tick;

    Together(MainActivity app, PlayerScreen screen, Engine engine) {
        this.app = app; this.screen = screen; this.engine = engine;
        rooms = app.tv.rooms;
        along = new RoomPlay(rooms, engine);
        sign = app.ui.line();
        sign.setPadding(app.ui.px(8), app.ui.px(8), app.ui.px(8), app.ui.px(8));
        words = app.ui.text("", 26, 600, Ui.TEXT);
        sign.setVisibility(View.GONE);
        FrameLayout.LayoutParams p = new FrameLayout.LayoutParams(-2, -2, Gravity.TOP | Gravity.START);
        p.leftMargin = app.ui.px(88);
        p.topMargin = app.ui.px(46);
        screen.addView(sign, p);
        rooms.hear(this, true);
    }

    /** This player shows what the room watches. */
    boolean on() { return in != null && rooms.room != null && rooms.room.id.equals(in); }

    /** Another title begins here. From the room it is the one of all; chosen here, all go along. */
    void began(Play p) {
        along.anew();
        Rooms.Room r = rooms.room;
        if (r == null) { in = null; return; }
        JSONObject t = rooms.title(p, 0);
        if (t == null) { leave(); return; }
        in = r.id;
        if (said == 0) said = r.said;
        if (!t.optString("key").equals(r.key()) && !Rooms.same(app.tv, r.title, p)) try { rooms.say("title", new JSONObject().put("title", t).put("at", 0).put("step", r.place.step), this::told); } catch (JSONException e) { throw new IllegalStateException(e); }
        rooms();
        app.tv.main.removeCallbacks(tick);
        tick();
    }
    private void told(String why) { if (why != null && !over) app.say(why, R.drawable.ic_alert, 4000); }

    private void tick() {
        if (over || !on()) return;
        if (fetching.isEmpty()) along.tick();
        Ui.gone(sign, !screen.opened() && Rooms.here() - saidAt > 5000 && !waiting());
        app.tv.main.postDelayed(tick, 250);
    }
    private boolean waiting() { Rooms.Room r = rooms.room; return r != null && r.want && !r.place.runs && !r.waits.isEmpty(); }

    @Override public void rooms() {
        if (over) return;
        Rooms.Room r = rooms.room;
        if (in != null && (r == null || !r.id.equals(in))) { in = null; along.over(); Ui.gone(sign, true); if (r == null) app.say("You watch on alone", R.drawable.ic_users, 2500); return; }
        if (r == null || in == null) return;
        if (!r.key().equals(key()) && !Rooms.same(app.tv, r.title, screen.play()) && !fetching.equals(r.key())) {
            final String k = fetching = r.key();
            rooms.open(r.title, (p, why) -> {
                if (over || !fetching.equals(k)) return;
                fetching = "";
                if (p == null) { app.say(why, R.drawable.ic_off, 4000); leave(); return; }
                if (on()) app.watch(p, rooms.room.place.now(rooms.now()));
            });
        }
        if (r.said != said) { said = r.said; if (!("" + app.tv.who()).equals(r.saidWho)) { shown = rooms.name(r.saidWho) + did(r.saidWhat); saidAt = Rooms.here(); } }
        faces(r);
        screen.stands(r.want);
    }
    private String key() { JSONObject t = rooms.title(screen.play(), 0); return t == null ? "" : t.optString("key"); }
    private static String did(String what) {
        switch (what == null ? "" : what) {
            case "in": return " is here";
            case "no": return " can\u2019t now";
            case "out": return " left";
            case "pause": return " paused";
            case "go": return " plays on";
            case "to": return " moved in time";
            case "title": return " chose this";
            default: return "";
        }
    }

    private void faces(Rooms.Room r) {
        Ui ui = app.ui;
        sign.removeAllViews();
        Set<String> who = new LinkedHashSet<>();
        for (Rooms.Along a : r.people) who.add(a.who);
        int n = 0;
        for (String w : who) if (n++ < 6) sign.addView(face(app, w), ui.lp(60, 60, n == 1 ? 0 : -12, 0));
        words.setText(waiting() ? "Waiting for " + rooms.names(r.waits) : Rooms.here() - saidAt < 5000 ? shown : who.size() < 2 && !r.asked.isEmpty() ? "Asked " + rooms.names(r.asked) : "");
        Ui.gone(words, words.length() == 0);
        sign.setBackground(words.length() == 0 ? null : ui.round(0x99000000, 38));
        LinearLayout.LayoutParams p = ui.lp(-2, -2, 18, 0);
        p.rightMargin = ui.px(18);
        sign.addView(words, p);
        sign.setContentDescription("Watching together: " + rooms.names(who));
        if (words.length() > 0 && !waiting()) app.tv.main.postDelayed(() -> { if (!over && rooms.room != null && on()) faces(rooms.room); }, 5100);
    }

    static View face(MainActivity app, String who) {
        for (Tv.Person p : app.tv.people()) if (who.equals("" + p.id)) return new Faces.Face(app, p.face, p.color);
        FrameLayout f = new FrameLayout(app);
        f.setBackground(app.ui.round(Ui.RAISED, 30));
        f.addView(app.ui.icon(R.drawable.ic_user, Ui.TEXT), new FrameLayout.LayoutParams(app.ui.px(34), app.ui.px(34), Gravity.CENTER));
        return f;
    }

    // ---------------------------------------------------------------- the keys count for all

    /** True when it was said to the room, which then does it. */
    boolean toggle() {
        if (!on()) return false;
        Rooms.Room r = rooms.room;
        boolean pause = r.want;
        if (pause && r.place.runs) engine.pause(true);
        rooms.say(pause ? "pause" : "go", Rooms.at(engine.position()), this::told);
        return true;
    }
    boolean seek(long to) {
        if (!on()) return false;
        if (rooms.room.title.optBoolean("live")) return true;
        rooms.say("to", Rooms.at(to), this::told);
        return true;
    }
    void leave() { if (rooms.room == null) return; rooms.leave(); in = null; along.over(); Ui.gone(sign, true); }
    void close() { over = true; rooms.hear(this, false); app.tv.main.removeCallbacks(tick); if (in != null) rooms.leave(); }

    // ---------------------------------------------------------------- panels

    /** The row in the menus of a title and of the player, or null when there is nobody to ask. */
    static SidePanel.Item row(MainActivity app, JSONObject title, Runnable press) {
        if (title == null || !app.tv.rooms.can()) return null;
        Rooms.Room r = app.tv.rooms.room;
        return new SidePanel.Item("Watch together", R.drawable.ic_users, r == null ? null : "" + r.people.size(), press);
    }

    /** Who is in, one more, and out. */
    void people() {
        Rooms.Room r = rooms.room;
        if (r == null || !on()) { ask(app, rooms.title(screen.play(), engine.length()), engine.position(), true, new LinkedHashSet<>(), null); return; }
        List<SidePanel.Item> l = new ArrayList<>();
        for (Rooms.Along a : r.people) l.add(new SidePanel.Item(rooms.name(a.who), R.drawable.ic_user, a.is.equals("loading") ? "Loading" : a.is.equals("lost") ? "No connection" : a.device, this::people));
        for (String w : r.asked) l.add(new SidePanel.Item(rooms.name(w), R.drawable.ic_clock, "Asked", this::people));
        boolean more = false;
        for (Tv.Person p : app.tv.people()) more |= !r.has("" + p.id);
        if (more) l.add(new SidePanel.Item("One more", R.drawable.ic_plus, null, () -> ask(app, r.title, 0, true, new LinkedHashSet<>(), null)));
        l.add(new SidePanel.Item("Watch on alone", R.drawable.ic_remove, null, this::leave));
        app.openPanel("Watching together", null, l);
    }

    /** Whom to ask. In a room it asks one more; with `plays` the title is open already. */
    static void ask(MainActivity app, JSONObject title, long at, boolean plays, Set<String> chosen, String last) {
        final Rooms rooms = app.tv.rooms;
        final Rooms.Room r = rooms.room;
        final boolean more = r != null && plays && r.key().equals(title.optString("key"));
        List<SidePanel.Item> l = new ArrayList<>();
        for (Tv.Person p : app.tv.people()) {
            final String w = "" + p.id;
            if (p.id == app.tv.who() || more && r.has(w)) continue;
            SidePanel.Item i = SidePanel.Item.check(p.name, null, chosen.contains(w), () -> { if (!chosen.remove(w)) chosen.add(w); ask(app, title, at, plays, chosen, w); });
            if (w.equals(last)) i.front();
            l.add(i);
        }
        if (!chosen.isEmpty()) l.add(new SidePanel.Item(more ? "Ask " + rooms.names(chosen) : "Start with " + rooms.names(chosen), R.drawable.ic_play, null, () -> start(app, title, at, plays, more, new ArrayList<>(chosen))));
        app.openPanel(more ? "One more" : "Watch together", "Everyone sees the same moment", l);
    }

    private static void start(MainActivity app, JSONObject title, long at, boolean plays, boolean more, List<String> who) {
        final Rooms rooms = app.tv.rooms;
        if (more) { rooms.more(who, why -> { if (why != null) app.say(why, R.drawable.ic_alert, 4000); }); return; }
        if (plays) { rooms.begin(title, at, who, why -> { if (why != null) app.say(why, R.drawable.ic_alert, 4000); else if (app.screen() instanceof PlayerScreen) app.tv.main.post(((PlayerScreen) app.screen())::along); }); return; }
        rooms.open(title, (p, bad) -> {
            if (p == null) { app.say(bad, R.drawable.ic_off, 4000); return; }
            rooms.begin(title, at, who, why -> { if (why != null) app.say(why, R.drawable.ic_alert, 4000); else app.tv.main.post(() -> app.watch(p, at)); });
        });
    }

    /** "Watch too". */
    static void join(MainActivity app, Rooms.Ask a) {
        final Rooms rooms = app.tv.rooms;
        app.say("Opening\u2026", R.drawable.ic_users, 6000);
        rooms.open(a.title, (p, bad) -> {
            if (p == null) { app.say(bad, R.drawable.ic_off, 4000); rooms.no(a); return; }
            rooms.join(a, why -> {
                app.hush();
                if (why != null) app.say(why, R.drawable.ic_alert, 4000);
                else app.tv.main.post(() -> app.watch(p, rooms.room == null ? 0 : rooms.room.place.now(rooms.now())));
            });
        });
    }
}
