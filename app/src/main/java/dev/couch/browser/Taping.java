package dev.couch.browser;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;
import java.util.Locale;

/** Record, the whole series, and what to do when too much is wanted at once: on Home where it can, else on this TV. */
final class Taping {
    private static JSONObject json(Object... kv) {
        JSONObject o = new JSONObject();
        try { for (int i = 0; i < kv.length; i += 2) o.put((String) kv[i], kv[i + 1]); } catch (JSONException e) { throw new IllegalStateException(e); }
        return o;
    }
    private static boolean may(MainActivity app) { return app.tv.limits().record && app.tv.seeing() == null; }

    /** "21:40", "tomorrow, 21:40", "Friday, 21:00", "Friday 8 Jan, 21:00". */
    static String when(long t) {
        String day = Tv.day(t);
        boolean far = Math.abs(t - System.currentTimeMillis()) > 6 * 86400000L;
        return (day.equals("today") ? "" : day + (far ? " " + new java.text.SimpleDateFormat("d MMM", Locale.US).format(new java.util.Date(t)) : "") + ", ") + Tv.clock(t);
    }
    private static String large(String s) { return s.isEmpty() ? s : Ui.first(s) + s.substring(1); }

    // ---------------------------------------------------------------- one programme

    /** The rows for a programme of the guide, in the panel about it. */
    static void rows(MainActivity app, Item channel, TvDb.Show s, List<SidePanel.Item> l) {
        Tv tv = app.tv;
        Tapes.Tape t = tv.tapes.on() ? tv.tapes.at(channel, s) : null;
        if (t != null && !t.mine) { l.add(new SidePanel.Item(t.now() ? "Is being recorded" : "Will be recorded", R.drawable.ic_record, null, () -> { })); return; }
        if (t != null && !t.now() && t.will.equals("lost")) { clash(app, t, l); return; }
        if (t != null) {
            l.add(new SidePanel.Item(t.now() ? "Stop recording" : "Don\u2019t record", R.drawable.ic_off, null, () -> undo(app, t)));
            Tapes.Tape r = tv.tapes.all().rule(t.rule);
            if (r != null && r.kind.equals("series")) l.add(new SidePanel.Item("The series", R.drawable.ic_layers, null, () -> rules(app, r)));
            return;
        }
        if (!may(app)) return;
        l.add(new SidePanel.Item("Record", R.drawable.ic_record, null, () -> app.record(channel, s)));
        if (tv.tapes.able(channel) != null && s.title != null && !s.title.trim().isEmpty()) l.add(new SidePanel.Item("Whole series", R.drawable.ic_layers, null, () -> record(app, channel, s, "series")));
    }

    /** False when no Home can do it, and the TV has to. `kind` is "once", "series", "time" or "week". */
    static boolean record(MainActivity app, Item channel, TvDb.Show s, String kind) {
        Tv tv = app.tv;
        Item v = tv.tapes.able(channel);
        if (v == null) return false;
        String title = s.title == null || s.title.trim().isEmpty() ? channel.name : s.title;
        tv.tapes.send("POST", "", json("kind", kind.equals("week") ? "time" : kind, "week", kind.equals("week") ? weekday(s.start) : 0, "sid", tv.service(v.service).sid, "channel", v.xid, "start", s.start, "stop", s.stop, "title", title, "about", s.text == null ? "" : s.text), (o, why) -> {
            if (why != null) { app.say(why, R.drawable.ic_alert, 5000); return; }
            List<Tapes.Tape> l = new ArrayList<>();
            Tapes.read(o.optJSONArray("planned"), l);
            Tapes.Tape p = l.isEmpty() ? null : l.get(0);
            for (Tapes.Tape x : l) if (x.will.equals("lost") && x.mine && (kind.equals("series") ? x.start - System.currentTimeMillis() < 7 * 86400000L : x == p)) { asks(app, x); return; }
            app.say(kind.equals("series") ? "New episodes of " + title + " will be recorded"
                : p != null && !p.rule.equals(o.optString("id")) ? title + " will be recorded already, " + when(p.start)
                : s.stop <= System.currentTimeMillis() ? title + " will be fetched from the service"
                : s.start <= System.currentTimeMillis() ? "Recording " + title : title + " will be recorded " + at(p == null ? s.start : p.start), R.drawable.ic_record, 4000);
        });
        return true;
    }

    /** Whatever is on, on a channel without a guide or at another time than its programmes: from when, how long, and every week or not. */
    static void time(MainActivity app, Item channel) {
        long[] at = {(System.currentTimeMillis() / 900000 + 1) * 900000, 60};
        boolean[] week = {false};
        SidePanel.Item[] tick = {null};
        List<SidePanel.Item> l = new ArrayList<>();
        l.add(SidePanel.Item.shift("Day", large(Tv.day(at[0])), by -> { long t = at[0] + by * 86400000L; if (t > System.currentTimeMillis() - 900000 && t < System.currentTimeMillis() + 14 * 86400000L) at[0] = t; return large(when(at[0]).replaceFirst(",? ?[0-9:]+$", "")).isEmpty() ? "Today" : large(when(at[0]).replaceFirst(",? ?[0-9:]+$", "")); }));
        l.add(SidePanel.Item.shift("Begins", Tv.clock(at[0]), by -> { long t = at[0] + by * 900000L; if (t > System.currentTimeMillis() - 900000) at[0] = t; return Tv.clock(at[0]); }));
        l.add(SidePanel.Item.shift("How long", Tv.minutes((int) at[1] * 60), by -> { at[1] = Math.max(15, Math.min(720, at[1] + by * 15)); return Tv.minutes((int) at[1] * 60); }));
        l.add(tick[0] = SidePanel.Item.check("Every week", null, false, () -> { week[0] = tick[0].checked = !week[0]; app.panel().check(tick[0]); }).keep());
        l.add(new SidePanel.Item("Record", R.drawable.ic_record, null, () -> {
            TvDb.Show s = new TvDb.Show();
            s.title = channel.name; s.start = at[0]; s.stop = at[0] + at[1] * 60000;
            record(app, channel, s, week[0] ? "week" : "time");
        }));
        app.openPanel("Record a time", channel.name, l);
    }
    /** 1 is Monday, 2 Tuesday, 4 Wednesday. */
    static int weekday(long t) {
        java.util.Calendar c = java.util.Calendar.getInstance();
        c.setTimeInMillis(t);
        return 1 << (c.get(java.util.Calendar.DAY_OF_WEEK) + 5) % 7;
    }
    private static String at(long t) { return Tv.day(t).equals("today") ? "at " + Tv.clock(t) : when(t); }

    /** Not this one: a running one ends, one of a series is left out, and one that stands alone is forgotten. */
    static void undo(MainActivity app, Tapes.Tape t) {
        Tapes.Tape r = app.tv.tapes.all().rule(t.rule);
        if (t.now()) app.tv.tapes.send("POST", "/stop/" + t.id, json(), said(app, "Stopped. What is there stays"));
        else if (r != null) app.tv.tapes.send("POST", "/skip/" + t.id, json("skip", true), said(app, "Left out"));
        else app.tv.tapes.send("DELETE", "/rule/" + t.rule, null, said(app, "Not recorded"));
    }
    private static Tapes.Then said(MainActivity app, String done) { return (o, why) -> { if (why != null) app.say(why, R.drawable.ic_alert, 5000); else if (done != null) app.say(done, R.drawable.ic_check, 3000); }; }

    // ---------------------------------------------------------------- too many at once

    static void asks(MainActivity app, Tapes.Tape t) {
        List<SidePanel.Item> l = new ArrayList<>();
        clash(app, t, l);
        app.openPanel(t.head.isEmpty() ? t.title + " is not recorded" : t.head, t.words.isEmpty() ? null : t.words, l);
    }
    private static void clash(MainActivity app, Tapes.Tape t, List<SidePanel.Item> l) {
        Tapes tapes = app.tv.tapes;
        for (Tapes.Again a : t.again.subList(0, Math.min(4, t.again.size()))) l.add(new SidePanel.Item(large(when(a.start)), R.drawable.ic_clock, a.sid.equals(t.sid) && a.channel.equals(t.channel) ? null : a.name,
            () -> tapes.send("POST", "/take/" + t.id, json("sid", a.sid, "channel", a.channel, "start", a.start), said(app, t.title + " will be recorded " + at(a.start)))));
        List<Tapes.Tape> others = new ArrayList<>();
        for (String id : t.others) { Tapes.Tape o = tapes.all().planned(id); if (o != null && o.mine) others.add(o); }
        if (!others.isEmpty()) l.add(new SidePanel.Item("Leave out another one", R.drawable.ic_list, null, () -> {
            List<SidePanel.Item> m = new ArrayList<>();
            for (Tapes.Tape o : others) m.add(new SidePanel.Item(o.title, R.drawable.ic_off, o.name + ", " + when(o.start), () -> undo(app, o)));
            app.openPanel("Which one?", "It is not recorded this time. \u201c" + t.title + "\u201d takes its place.", m);
        }));
        l.add(new SidePanel.Item("Leave this one out", R.drawable.ic_off, null, () -> undo(app, t)));
    }

    /** What Home records in a minute needs the screen that plays here: whoever watches chooses. */
    static void need(MainActivity app, Tapes.Need n) {
        if (n == null) return;
        List<SidePanel.Item> l = new ArrayList<>();
        l.add(new SidePanel.Item("Stop watching", R.drawable.ic_stop, "It is recorded", app::onBackPressed));
        l.add(new SidePanel.Item("Go on watching", R.drawable.ic_play, "It is not recorded", () -> app.tv.tapes.send("POST", "/skip/" + n.id, json("skip", true), said(app, "Not recorded this time"))));
        app.openPanel("A recording begins", n.words, l);
    }

    // ---------------------------------------------------------------- the rules of a series

    private static final int[] KEEP = {0, 3, 5, 10, 20}, MINUTES = {-1, 0, 1, 2, 5, 10, 15, 30, 60};
    private static String minutes(int n) { return n < 0 ? "As in Settings" : n == 0 ? "No" : n + " min"; }
    private static int step(int[] of, int now, int by) { int i = 0; while (i < of.length - 1 && of[i] < now) i++; return of[Math.max(0, Math.min(of.length - 1, i + by))]; }

    static void rules(MainActivity app, Tapes.Tape r) {
        Tapes tapes = app.tv.tapes;
        String path = "/rule/" + r.id;
        List<SidePanel.Item> l = new ArrayList<>();
        SidePanel.Item[] ticks = new SidePanel.Item[2];
        if (r.kind.equals("series")) l.add(ticks[0] = SidePanel.Item.check("Only new episodes", null, r.onlyNew, () -> {
            r.onlyNew = ticks[0].checked = !r.onlyNew; app.panel().check(ticks[0]);
            tapes.send("PUT", path, json("only_new", r.onlyNew), said(app, null));
        }).keep());
        l.add(shift(app, "Keep", () -> r.count == 0 ? "All" : "The last " + r.count, by -> r.count = step(KEEP, r.count, by), () -> json("keep", r.count), path));
        l.add(shift(app, "Begin earlier", () -> minutes(r.before), by -> r.before = step(MINUTES, r.before, by), () -> json("before", r.before < 0 ? JSONObject.NULL : r.before), path));
        l.add(shift(app, "End later", () -> minutes(r.after), by -> r.after = step(MINUTES, r.after, by), () -> json("after", r.after < 0 ? JSONObject.NULL : r.after), path));
        if (r.kind.equals("series")) l.add(ticks[1] = SidePanel.Item.check("On any channel", null, r.anyChannel, () -> {
            r.anyChannel = ticks[1].checked = !r.anyChannel; app.panel().check(ticks[1]);
            tapes.send("PUT", path, json("any_channel", r.anyChannel), said(app, null));
        }).keep());
        l.add(new SidePanel.Item("Stop recording it", R.drawable.ic_off, "What is there stays", () -> tapes.send("DELETE", path, null, said(app, r.title + " is not recorded any more"))));
        app.openPanel(r.title, r.name + ", " + new java.text.SimpleDateFormat("EEEE", Locale.US).format(new java.util.Date(r.start)) + "s " + Tv.clock(r.start), l);
    }

    private interface Step { void by(int n); }
    private interface Get<T> { T get(); }
    /** What is chosen last is sent, a moment after the last press. */
    private static SidePanel.Item shift(MainActivity app, String name, Get<String> now, Step step, Get<JSONObject> body, String path) {
        Runnable send = () -> app.tv.tapes.send("PUT", path, body.get(), said(app, null));
        return SidePanel.Item.shift(name, now.get(), by -> {
            step.by(by);
            app.tv.main.removeCallbacks(send);
            app.tv.main.postDelayed(send, 700);
            return now.get();
        });
    }

    // ---------------------------------------------------------------- one recording

    /** Something that is still to come. */
    static void plan(MainActivity app, Tapes.Tape t) {
        List<SidePanel.Item> l = new ArrayList<>();
        if (t.mine) l.add(new SidePanel.Item("Don\u2019t record", R.drawable.ic_off, null, () -> undo(app, t)));
        Tapes.Tape r = app.tv.tapes.all().rule(t.rule);
        if (r != null && r.mine && r.kind.equals("series")) l.add(new SidePanel.Item("The series", R.drawable.ic_layers, null, () -> rules(app, r)));
        if (l.isEmpty()) l.add(new SidePanel.Item("Somebody else asked for it", R.drawable.ic_record, null, () -> { }));
        app.openPanel(t.title, (t.sub.isEmpty() ? "" : t.sub + ". ") + t.name + ", " + when(t.start), l);
    }

    static void options(MainActivity app, Tapes.Tape t) {
        Tapes tapes = app.tv.tapes;
        List<SidePanel.Item> l = new ArrayList<>();
        if (t.now()) {
            Item c = tapes.channel(t);
            if (c != null) l.add(new SidePanel.Item("Watch", R.drawable.ic_play, null, () -> app.playTitle(c)));
            if (t.mine) l.add(new SidePanel.Item("Stop recording", R.drawable.ic_stop, null, () -> undo(app, t)));
        } else {
            if (t.playable()) l.add(new SidePanel.Item("Watch", R.drawable.ic_play, null, () -> play(app, t)));
            if (t.mine && !t.state.equals("failed")) {
                SidePanel.Item[] keep = {null};
                l.add(keep[0] = SidePanel.Item.check("Keep it", "Never deleted to make room", t.keep, () -> {
                    t.keep = keep[0].checked = !t.keep; app.panel().check(keep[0]);
                    tapes.send("PUT", "/" + t.id, json("keep", t.keep), said(app, null));
                }).keep());
            }
        }
        Tapes.Tape r = tapes.all().rule(t.rule);
        if (r != null && r.mine) l.add(new SidePanel.Item("The series", R.drawable.ic_layers, null, () -> rules(app, r)));
        if (t.mine && !t.now()) l.add(new SidePanel.Item("Delete", R.drawable.ic_trash, t.bytes > 0 ? Tv.bytes(t.bytes) : null, () -> tapes.send("DELETE", "/" + t.id, null, said(app, "Deleted"))));
        StringBuilder about = new StringBuilder(t.name + ", " + when(t.start));
        if (!t.sub.isEmpty()) about.insert(0, t.sub + ". ");
        if (!t.words.isEmpty()) about.append(". ").append(t.words);
        else if (t.missing >= 30) about.append(". ").append(Tv.minutes(t.missing)).append(t.missing < 120 ? " is missing" : " are missing");
        app.openPanel(t.title, about.toString(), l);
    }

    /** The library plays it, so that its place, its sounds and its adverts are those of the film or the episode. */
    static void play(MainActivity app, Tapes.Tape t) {
        Tv tv = app.tv;
        TvDb.Service s = LibraryScreen.of(tv);
        if (s == null || !t.playable()) { app.say(s == null ? "The library of LectusPlay Home is not on this TV" : "It is not ready yet", R.drawable.ic_off, 4000); return; }
        app.say("Opening\u2026", R.drawable.ic_play, 6000);
        tv.atOnce(() -> {
            TvDb.Service as = HomeFilms.as(s);
            JSONObject o = Jellyfin.item(as, t.item);
            String show = Play.text(o, "SeriesId"), key = Jellyfin.key(as, show.isEmpty() ? o : Jellyfin.item(as, show));
            TvDb.Watched w = new TvDb.Watched();
            Item in = key == null ? null : tv.catalog.head(tv.catalog.get(s.id + ":" + key));
            if (in == null) return null;                            // the lists here do not have it yet
            w.kind = in.kind;
            w.key = show.isEmpty() ? in.key() : in.key() + ":" + Jellyfin.brief(as, t.item.replace("-", ""));
            w.parent = show.isEmpty() ? null : in.key();
            TvDb.Watched had = tv.db.one(tv.who(), w.key);
            if (had != null && !had.done) { w.pos = had.pos; w.len = had.len; }
            w.title = t.title; w.sub = "";
            return w;
        }, (w, why) -> {
            app.hush();
            if (why != null) { app.say(Tapes.says(why), R.drawable.ic_alert, 5000); return; }
            if (w != null) { app.resume(w); return; }
            Told.Extra x = new Told.Extra();
            x.id = t.item; x.name = t.title; x.pic = t.picture.isEmpty() ? null : t.picture;
            Item of = new Item();
            of.service = (short) s.id;
            Play p = Play.extra(tv, of, x, t.sub.isEmpty() ? t.name : t.sub);
            if (p != null) app.watch(p, 0);
        });
    }

    // ---------------------------------------------------------------- Settings

    /** For the admin: where recordings go, how much room they take, and tuners in the house. */
    static void settings(MainActivity app) {
        app.tv.ask(() -> app.tv.home.admin("GET", "/v1/recordings/settings", null), (o, why) -> { if (why != null) app.say(Tapes.says(why), R.drawable.ic_alert, 5000); else settings(app, o); });
    }
    private static final int[] ROOM = {0, 50, 100, 200, 500, 1000, 2000, 4000};
    private static void settings(MainActivity app, JSONObject o) {
        List<SidePanel.Item> l = new ArrayList<>();
        String path = "/settings";
        l.add(shift(app, "Room it may take", () -> o.optInt("limit") == 0 ? "All that is free" : o.optInt("limit") >= 1000 ? o.optInt("limit") / 1000 + " TB" : o.optInt("limit") + " GB", by -> put(o, "limit", step(ROOM, o.optInt("limit"), by)), () -> json("limit", o.optInt("limit")), path));
        for (String[] k : new String[][]{{"before", "Begin earlier"}, {"after", "End later"}}) l.add(shift(app, k[1], () -> minutes(o.optInt(k[0])), by -> put(o, k[0], Math.max(0, step(MINUTES, o.optInt(k[0]), by))), () -> json(k[0], o.optInt(k[0])), path));
        SidePanel.Item[] t = {null};
        l.add(t[0] = SidePanel.Item.check("Find adverts", "To skip them", o.optBoolean("adverts"), () -> {
            put(o, "adverts", t[0].checked = !o.optBoolean("adverts")); app.panel().check(t[0]);
            app.tv.tapes.send("PUT", path, json("adverts", t[0].checked), said(app, null));
        }).keep());
        String folder = o.isNull("folder") ? "" : o.optString("folder");
        l.add(new SidePanel.Item("Folder", R.drawable.ic_folder, folder.isEmpty() ? "Beside its data" : folder, () -> app.ask("Folder for recordings, on LectusPlay Home", "/srv/recordings", folder, v -> {
            app.onBackPressed();
            app.tv.tapes.send("PUT", path, json("folder", v.trim()), said(app, "Recordings go there from now on"));
        })));
        l.add(new SidePanel.Item("Find tuners", R.drawable.ic_search, "HDHomeRun", () -> tuners(app)));
        app.openPanel("Recording", "By LectusPlay Home, for everybody", l);
    }
    private static void put(JSONObject o, String k, Object v) { try { o.put(k, v); } catch (JSONException e) { throw new IllegalStateException(e); } }

    private static void tuners(MainActivity app) {
        app.say("Looking around at home\u2026", R.drawable.ic_search, 8000);
        app.tv.ask(() -> app.tv.home.admin("POST", "/v1/recordings/tuners", null), (o, why) -> {
            app.hush();
            if (why != null) { app.say(Tapes.says(why), R.drawable.ic_alert, 5000); return; }
            JSONArray a = o.optJSONArray("found");
            List<SidePanel.Item> l = new ArrayList<>();
            for (int i = 0; a != null && i < a.length(); i++) {
                JSONObject t = a.optJSONObject(i);
                String url = t == null ? "" : t.optString("url");
                if (!url.startsWith("http")) continue;
                String name = t.optString("name").isEmpty() ? "Tuner" : t.optString("name");
                boolean had = false;
                for (TvDb.Service s : app.tv.services) had |= s.server.equals(url);
                int n = t.optJSONArray("channels") == null ? 0 : t.optJSONArray("channels").length();
                if (had) l.add(new SidePanel.Item(name, R.drawable.ic_check, "Is here", () -> { }));
                else l.add(new SidePanel.Item(name, R.drawable.ic_plus, n > 0 ? n + (n == 1 ? " channel" : " channels") : null, () -> {
                    TvDb.Service s = new TvDb.Service();
                    s.kind = "m3u"; s.name = name; s.server = url;
                    app.say(name + " is added\u2026", R.drawable.ic_plus, 4000);
                    app.tv.add(s, (x, no) -> { if (no != null) app.say(no.getMessage() == null ? "That did not work" : no.getMessage(), R.drawable.ic_alert, 5000); });
                }));
            }
            if (l.isEmpty()) l.add(new SidePanel.Item("Look again", R.drawable.ic_reload, null, () -> tuners(app)));
            app.openPanel("Tuners at home", a == null || a.length() == 0 ? "None was found. It has to be on, and in the same network as LectusPlay Home." : "Their channels become a TV service.", l);
        });
    }
}
