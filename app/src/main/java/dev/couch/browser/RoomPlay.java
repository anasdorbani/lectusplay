package dev.couch.browser;

import org.json.JSONException;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.Collections;
import java.util.List;

/** Keeps the player of this TV with its room: four times a second it looks where the others are (docs/home.md, "What a device does"). */
@androidx.media3.common.util.UnstableApi
final class RoomPlay {
    private final Rooms rooms;
    private final Engine e;
    private int step = -1;
    private final List<Long> costs = new ArrayList<>(), looks = new ArrayList<>();
    private boolean fixing, tells;
    /** On its way since then, to this place. */
    private long left = -1, to;
    private String said = "";
    private long saidAt;
    private int saidStep = -1;

    RoomPlay(Rooms rooms, Engine e) { this.rooms = rooms; this.e = e; }

    private long cost() { long n = 0; for (long c : costs) n += c; return costs.isEmpty() ? 1000 : n / costs.size(); }
    /** Something else is opened now: it has to find its place again. */
    void anew() { step = -1; looks.clear(); left = -1; }
    boolean loads() { return !e.ready() || e.waiting() || left >= 0; }

    void tick() {
        Rooms.Room r = rooms.room;
        if (r == null) return;
        if (r.title.optBoolean("live")) { step = r.place.step; am(e.ready() && !e.waiting()); return; }
        if (e.ready() && rooms.clock.knows()) follow(r);
        am(!loads() && step == r.place.step);
    }

    private void follow(Rooms.Room r) {
        if (e.ended()) return;
        long now = rooms.now(), ms = e.position();
        arrive(ms);
        long at = r.place.now(now);
        looks.add(ms - at);
        if (looks.size() > 5) looks.remove(0);
        List<Long> l = new ArrayList<>(looks);
        Collections.sort(l);
        Rooms.Me m = new Rooms.Me();
        m.ms = at + l.get(l.size() / 2); m.step = step; m.plays = !e.paused(); m.loads = e.waiting() || left >= 0; m.speeds = true; m.fixing = fixing; m.cost = cost();
        long[] d = Rooms.follow(r.place, m, now);
        switch ((int) d[0]) {
            case Rooms.JUMP:
                long most = e.length();
                to = most > 0 ? Math.min(d[1], Math.max(0, most - 1000)) : d[1];
                step = r.place.step;
                looks.clear();
                left = Rooms.here();
                speed(1);
                e.seek(to);
                e.pause(!r.place.runs);
                break;
            case Rooms.STAND: speed(1); if (!e.paused()) { e.pause(true); looks.clear(); } break;
            case Rooms.PLAY: speed(d[1] / 100f); if (e.paused()) { e.pause(false); looks.clear(); } break;
            default:
        }
    }

    private void speed(float v) { fixing = v != 1; if (Math.abs(e.speed() - v) > .001f) e.speed(v); }

    /** After a jump it is there once the picture stands or moves at the new place. How long that took counts for the next one. */
    private void arrive(long ms) {
        if (left < 0) return;
        long took = Rooms.here() - left;
        if (e.waiting() || took < 150) return;
        boolean there = !e.paused() ? ms > to && ms < to + 5000 : Math.abs(ms - to) < 1500;
        if (!there && took < 15000) return;
        left = -1;
        if (there && !e.paused()) { costs.add(Math.max(0, took - (ms - to))); if (costs.size() > 3) costs.remove(0); }
    }

    /** Tells how it is here: at once when that changes, else every five seconds. */
    private void am(boolean ready) {
        String how = ready ? "in" : "loading";
        long now = Rooms.here();
        if (tells && now - saidAt < 10000 || how.equals(said) && step == saidStep && now - saidAt < 5000) return;
        said = how; saidAt = now; saidStep = step; tells = true;
        try { rooms.say("am", new JSONObject().put("is", how).put("at", Math.max(0, e.position())).put("step", Math.max(0, step)).put("trip", rooms.clock.trip()), w -> tells = false); }
        catch (JSONException x) { throw new IllegalStateException(x); }
    }

    /** Out of the room: it plays on as it is meant. */
    void over() { anew(); said = ""; if (fixing) e.speed(1); fixing = false; }
}
