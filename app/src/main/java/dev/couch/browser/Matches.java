package dev.couch.browser;

import java.util.ArrayList;
import java.util.List;

/** The panels for matches: where one is shown, which teams to follow, and all of the week. */
final class Matches {
    private final MainActivity app;
    private final Tv tv;
    private final Runnable then;
    Matches(MainActivity app, Runnable then) { this.app = app; tv = app.tv; this.then = then; }

    void open(String key, String name) {
        tv.ask(() -> { for (Games.Game g : tv.games.week()) if (key.equals("match/" + g.start + "/" + g.name())) return g; return null; }, (g, why) -> { if (g != null) show(g); else app.say(name + " is over", R.drawable.ic_off, 3000); });
    }

    private void show(Games.Game g) {
        final long now = System.currentTimeMillis();
        List<SidePanel.Item> l = new ArrayList<>();
        boolean later = g.start > now;
        for (Soon.Airing a : g.on) if (tv.ok(a.channel)) {
            final Soon.Airing x = a;
            String at = g.start == 0 || a.show.start == g.start || a.show.at(now) ? null : Tv.clock(a.show.start);
            if (!later) l.add(new SidePanel.Item(a.channel.name, R.drawable.ic_play, at, () -> app.playTitle(x.channel)));
        }
        if (later) {
            final Soon.Airing a = g.on.get(0);
            TvDb.Todo had = null;
            for (TvDb.Todo t : tv.db.todos()) if (!t.record && t.state.equals("wait") && t.start == a.show.start && t.key.equals(a.channel.key())) had = t;
            final TvDb.Todo plan = had;
            if (plan == null) l.add(new SidePanel.Item("Remind me at " + Tv.clock(a.show.start), R.drawable.ic_bell, null, () -> { Recorder.add(app, tv, a.channel, a.show, false); app.say("We\u2019ll remind you at " + Tv.clock(a.show.start), R.drawable.ic_bell, 3000); }));
            else l.add(new SidePanel.Item("Don\u2019t remind me", R.drawable.ic_off, null, () -> Recorder.cancel(app, tv, plan)));
            l.add(SidePanel.Item.head("Shown on"));
            for (Soon.Airing x : g.on) if (tv.ok(x.channel)) l.add(new SidePanel.Item(x.channel.name, R.drawable.ic_tv, x.show.start == g.start ? null : Tv.clock(x.show.start), () -> app.playTitle(x.channel)));
        }
        if (!g.away.isEmpty()) {
            l.add(SidePanel.Item.head("Your teams"));
            for (String t : new String[]{g.home, g.away}) l.add(follow(t));
        }
        l.add(new SidePanel.Item("All matches this week", R.drawable.ic_calendar, null, this::week));
        app.openPanel(g.name(), (g.start == 0 ? "On now" : g.now(now) ? "Since " + Tv.clock(g.start) : Tv.day(g.start) + " at " + Tv.clock(g.start)) + (g.league.isEmpty() ? g.sport.isEmpty() ? "" : ", " + g.sport : ", " + g.league), l);
    }

    private SidePanel.Item follow(String team) {
        final boolean on = tv.games.follows(team);
        return SidePanel.Item.check("Follow " + team, null, on, () -> {
            tv.games.follow(team, !on);
            then.run();
            if (!on) tv.ask(() -> tv.games.tell(app), (n, why) -> app.say(n != null && n > 0 ? team + " stands first on Home. We\u2019ll remind you of " + (n == 1 ? "the next match." : n + " matches.") : team + " stands first on Home.", R.drawable.ic_heart_full, 4000));
        });
    }

    /** Followed teams first, then day by day. */
    void week() {
        tv.ask(tv.games::week, (all, why) -> {
            if (all == null) return;
            List<SidePanel.Item> l = new ArrayList<>();
            List<String> teams = tv.games.teams();
            String day = "";
            final long now = System.currentTimeMillis();
            for (int mine = 1; mine >= 0; mine--) for (Games.Game g : all) if (g.has(teams) == (mine == 1) && tv.ok(g.on.get(0).channel) && l.size() < 200) {
                String d = mine == 1 ? "Your teams" : g.now(now) ? "On now" : Tv.day(g.start);
                if (!d.equals(day)) l.add(SidePanel.Item.head(day = d));
                l.add(new SidePanel.Item(g.name(), 0, g.start == 0 || g.now(now) ? "Now" : (mine == 1 ? Tv.day(g.start) + " " : "") + Tv.clock(g.start), () -> show(g)));
            }
            l.add(SidePanel.Item.head("Teams"));
            l.add(new SidePanel.Item("Follow a team by name", R.drawable.ic_plus, null, () -> app.ask("Name of the team", "Harbour City", "", s -> { if (!s.trim().isEmpty()) { tv.games.follow(s, true); then.run(); tv.ask(() -> tv.games.tell(app), (n, w) -> app.say(s.trim() + " stands first on Home.", R.drawable.ic_heart_full, 3000)); } })));
            for (String t : teams) l.add(SidePanel.Item.check(t, null, true, () -> { tv.games.follow(t, false); then.run(); }));
            final boolean bell = tv.on("teamsbell", true);
            l.add(SidePanel.Item.check("Remind me before their matches", null, bell, () -> tv.keep("teamsbell", !bell)));
            for (SidePanel.Item i : l) if (!i.head) { i.front(); break; }
            app.openPanel("Sport", "Matches from your guide", l);
        });
    }
}
