package dev.couch.browser;

import android.database.Cursor;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.HashMap;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** Finds matches in the guide: "Cup: Harbour City v Northgate" on three channels is one match with three channels. The same rules as in apps/core/src/events.rs. */
final class Games {
    /** What a match is called in the lists, with the words that tell it. The first that fits counts, so the narrow ones come first. */
    private static final String[][] SPORTS = {
            {"American football", "nfl|american football|college football|ncaa football|super bowl|cfl"},
            {"Basketball", "nba|wnba|basketball|basket|euroleague|ncaab|eurocup"},
            {"Ice hockey", "nhl|ice hockey|hockey|khl|stanley cup|eishockey"},
            {"Baseball", "mlb|baseball|world series"},
            {"Tennis", "tennis|atp|wta|wimbledon|roland garros|davis cup"},
            {"Cricket", "cricket|ipl|t20|odi|ashes|the hundred|test match"},
            {"Rugby", "rugby|six nations|super league|top 14|nrl|premiership rugby"},
            {"Racing", "formula 1|formula one|f1|grand prix|motogp|moto2|moto3|nascar|indycar|rally|wrc|superbike|formula e|le mans"},
            {"Fighting", "ufc|boxing|boxe|mma|bellator|pfl|kickboxing|wrestling|wwe|aew"},
            {"Golf", "golf|pga|ryder cup|the masters"},
            {"Cycling", "cycling|tour de france|giro|vuelta|cyclisme|ciclismo"},
            {"Handball and volleyball", "handball|volleyball|volley"},
            {"Football", "football|soccer|fussball|fu\u00dfball|f\u00fatbol|futbol|calcio|voetbal|futebol|premier league|champions league|europa league|conference league|nations league|championship|la liga|laliga|serie a|serie b|bundesliga|ligue 1|ligue 2|eredivisie|super lig|s\u00fcper lig|fa cup|efl|carabao cup|dfb|coupe de france|copa|mls|fifa|uefa|afcon|euro qualifier|world cup|saudi pro league"}};
    private static final Pattern[] TELLS = new Pattern[SPORTS.length];
    static { for (int i = 0; i < TELLS.length; i++) TELLS[i] = words(SPORTS[i][1]); }
    /** Not the match itself. */
    private static final Pattern NOT = words("highlights|classic|classics|replay|rewind|review|preview|best of|greatest|magazine|repeat|build up|build-up|countdown|post match|post-match|pre match|pre-match|documentary|r\u00e9sum\u00e9|the story|press conference");
    private static final Pattern RACE = words("grand prix|race|qualifying|sprint|practice"),
            FIGHT = words("ufc \\d+|ufc on|fight night|fight week|main card|prelims|undercard|title fight|world title|boxing live|live boxing|championship boxing|wrestlemania|smackdown|monday night raw|wwe raw|wwe nxt|aew dynamite|aew collision|royal rumble|summerslam"), ROUND = words("round \\d|day \\d+|stage \\d+|final|finals|semi-final|semi-finals|semifinal|semifinals|quarter-final|quarter-finals|open|masters|championship|invitational|tour"), TIME = Pattern.compile("\\d[\\d:]*(:[\\d:]*[apmhuket]*|[apmhuket]+)");
    private static final Set<String> PLAIN = new HashSet<>(Arrays.asList("fc", "afc", "cf", "sc", "ac", "bc", "the", "utd", "united", "club", "de")), LIVE = new HashSet<>(Arrays.asList("live", "live:", "live!", "new:", "uhd", "4k", "hd", "fhd"));
    private static Pattern words(String l) { return Pattern.compile("(?<![\\p{L}\\p{N}])(?:" + l + ")(?![\\p{L}\\p{N}])"); }

    static final class Game {
        String home, away = "", league = "", sport = "";
        long start, stop;
        /** Every place that shows it. */
        final List<Soon.Airing> on = new ArrayList<>();
        String name() { return away.isEmpty() ? home : home + " v " + away; }
        boolean now(long t) { return start == 0 || start <= t && t < stop; }
        boolean has(java.util.Collection<String> teams) { for (String s : teams) if (key(s).equals(key(home)) || !away.isEmpty() && key(s).equals(key(away))) return true; return false; }
        /** The place to watch it: where it is on by now, otherwise where it comes first. */
        Soon.Airing best(long t) { for (Soon.Airing a : on) if (start == 0 || a.show.at(t)) return a; return on.get(0); }
    }

    private static String sport(String low) { for (int i = 0; i < TELLS.length; i++) if (TELLS[i].matcher(low).find()) return SPORTS[i][0]; return ""; }

    /** Without the small raised letters that guides put behind a title, and without what stands in brackets. */
    private static String clean(String title) {
        StringBuilder b = new StringBuilder();
        int deep = 0;
        for (int i = 0; i < title.length(); i++) {
            char c = title.charAt(i);
            if (c == '(' || c == '[') deep++;
            else if (c == ')' || c == ']') deep = Math.max(0, deep - 1);
            else if (deep > 0 || c >= '\u02b0' && c <= '\u02ff' || c >= '\u1d2c' && c <= '\u1d6a' || c >= '\u1d9b' && c <= '\u1dbf' || c >= '\u2070' && c <= '\u209f') continue;
            else if (c == '|') b.append(" - "); else b.append(c == '\u2013' || c == '\u2014' ? '-' : Character.isWhitespace(c) ? ' ' : c);
        }
        StringBuilder o = new StringBuilder();
        for (String w : b.toString().split(" ")) if (!w.isEmpty() && !LIVE.contains(w.toLowerCase(Locale.ROOT))) o.append(o.length() > 0 ? " " : "").append(w);
        return o.toString();
    }

    /** "ACE EV 22 - NFL: ..." and "EVENT 04: ...": the number of the channel is no part of the match. */
    private static String unnumbered(String s) {
        String[] w = s.split(" ");
        for (int i = 0; i < 3 && i + 2 < w.length; i++) if (SLOT.contains(w[i].toLowerCase(Locale.ROOT)) && w[i + 1].matches("\\d+[-:]*"))
            return trim(s.substring(s.indexOf(w[i + 1], s.indexOf(w[i]) + w[i].length()) + w[i + 1].length()), " -:");
        return s;
    }
    private static final Pattern NUMBER = Pattern.compile("^.{0,16}?\\b(?:ev|evt|event|ppv) \\d+\\b", Pattern.CASE_INSENSITIVE);
    private static final Set<String> SLOT = new HashSet<>(Arrays.asList("ev", "evt", "event", "ppv"));
    private static final Pattern WHEN = Pattern.compile("(20\\d\\d)-(\\d\\d)-(\\d\\d) (\\d\\d):(\\d\\d)");
    /** When the event begins that a channel is there for, or 0. Services write this in world time: "... (2026-12-27 21:05:00)". */
    static long when(String channel) {
        Matcher m = WHEN.matcher(channel);
        if (!m.find()) return 0;
        java.util.Calendar c = new java.util.GregorianCalendar(java.util.TimeZone.getTimeZone("UTC"));
        c.clear();
        c.set(Integer.parseInt(m.group(1)), Integer.parseInt(m.group(2)) - 1, Integer.parseInt(m.group(3)), Integer.parseInt(m.group(4)), Integer.parseInt(m.group(5)));
        return c.getTimeInMillis();
    }
    /** What to call such a channel beside its event, which its name says all over again: "ACE EV 22". */
    static String place(String channel) {
        Matcher n = NUMBER.matcher(channel);
        if (n.find() && channel.length() > n.end() + 6) return n.group().trim();
        int a = channel.indexOf('|'), b = channel.indexOf(':'), i = a < 0 ? b : b < 0 ? a : Math.min(a, b);
        return i > 2 && i < 24 && channel.length() > 24 && (WHEN.matcher(channel).find() || channel.toLowerCase(Locale.ROOT).contains(" v") || channel.contains(" @ ")) ? channel.substring(0, i).trim() : channel;
    }

    private static boolean time(String w) { return TIME.matcher(w.toLowerCase(Locale.ROOT)).matches(); }
    private static String side(String s) {
        s = trim(s, " -,:.");
        int letters = 0;
        for (int i = 0; i < s.length(); i++) if (Character.isLetter(s.charAt(i))) letters++;
        return s.length() > 1 && s.length() < 42 && s.split(" ").length < 7 && letters > 1 ? s : null;
    }
    private static String trim(String s, String of) { int a = 0, b = s.length(); while (a < b && of.indexOf(s.charAt(a)) >= 0) a++; while (b > a && of.indexOf(s.charAt(b - 1)) >= 0) b--; return s.substring(a, b); }

    /** An evening or a day of sport that is not one side against another. */
    private static boolean single(String kind, String low) {
        return kind.equals("Racing") ? RACE.matcher(low).find() : kind.equals("Fighting") ? FIGHT.matcher(low).find() : (kind.equals("Tennis") || kind.equals("Golf") || kind.equals("Cycling")) && ROUND.matcher(low).find();
    }

    /** Reads a title. `more` is what the guide says below it, `sure` that the channel is one for sports: elsewhere "Kramer vs. Kramer" is a film. */
    static Game read(String title, String more, boolean sure) {
        String s = unnumbered(clean(title)), low = s.toLowerCase(Locale.ROOT);
        if (low.length() != s.length() || NOT.matcher(low).find()) return null;
        String of = sport(low), kind = !of.isEmpty() || more == null ? of : sport(more.substring(0, Math.min(160, more.length())).toLowerCase(Locale.ROOT));
        int from = -1, to = 0;
        for (String w : new String[]{" vs. ", " vs ", " v. ", " v ", " @ "}) if ((from = low.indexOf(w)) >= 0) { to = from + w.length(); break; }
        if (from >= 0) { if (!sure && of.isEmpty()) return null; }
        // "Fussball: Hafenstadt - Nordtor": a line between two names says it only together with a sport.
        else if (sure && !of.isEmpty() && !of.equals("Racing") && s.contains(": ") && low.split(" - ", -1).length == 2) { from = low.indexOf(" - "); to = from + 3; }
        else if (sure && single(kind, low)) {
            Game g = new Game();
            g.home = side(s);
            int at = s.lastIndexOf(": ");
            if (g.home == null) g.home = side(s.substring(at + 1));
            // "FIA F1 World Championship 2026: Harbour Grand Prix - Friday practice"
            if (g.home == null && s.indexOf(" - ", at + 1) > 0) g.home = side(s.substring(at + 1, s.indexOf(" - ", at + 1)));
            if (g.home != null && g.home.length() < s.length() - 12 && at > 0) { String rest = s.substring(s.indexOf(g.home) + g.home.length()); g.league = trim(s.substring(0, at) + (rest.length() > 3 ? ", " + trim(rest, " -:,") : ""), " -:,"); if (g.league.length() > 60) g.league = g.league.substring(0, 60); }
            g.sport = kind;
            return g.home == null ? null : g;
        } else return null;
        String left = s.substring(0, from), right = s.substring(to), before = "", after = "";
        int cut = Math.max(left.lastIndexOf(": ") < 0 ? -1 : left.lastIndexOf(": ") + 2, left.lastIndexOf(" - ") < 0 ? -1 : left.lastIndexOf(" - ") + 3);
        if (cut > 0) { before = left.substring(0, cut); left = left.substring(cut); }
        // "NHL 7pm Redmoor v Vale", "UFC 6/8PM Hale v Brook": the hour stands before the names.
        String[] l = left.split(" ");
        for (int i = l.length - 2; i >= 0; i--) if (time(l[i].substring(l[i].lastIndexOf('/') + 1))) { left = android.text.TextUtils.join(" ", Arrays.copyOfRange(l, i + 1, l.length)); break; }
        int end = -1, skip = 0;
        for (String w : new String[]{": ", " - ", ", ", " @ ", ". "}) { int i = right.indexOf(w); if (i >= 0 && (end < 0 || i < end)) { end = i; skip = w.length(); } }
        if (end >= 0) { after = right.substring(end + skip); right = right.substring(0, end); }
        StringBuilder r = new StringBuilder();
        for (String w : right.split(" ")) { if (time(w)) break; r.append(r.length() > 0 ? " " : "").append(w); }
        Game g = new Game();
        g.home = side(left); g.away = side(r.toString()); g.sport = kind;
        if (g.home == null || g.away == null || g.home.equalsIgnoreCase(g.away)) return null;
        for (String x : new String[]{before, after}) {
            x = trim(x, " -:,");
            boolean no = x.isEmpty();
            for (String w : x.split(" ")) no |= time(w);
            if (!no) { g.league = x.substring(0, Math.min(60, x.length())).replaceFirst(" - \\d{1,3}$", ""); break; }
        }
        return g;
    }

    /** A name without what one guide writes and another leaves out. */
    private static boolean same(String a, String b) { return a.equals(b) || Math.min(a.length(), b.length()) > 3 && (a.contains(b) || b.contains(a)); }
    /** The same two sides, in any order, within three hours. */
    static boolean same(Game a, Game b, long now) {
        if (a.away.isEmpty() || b.away.isEmpty() || Math.abs((a.start == 0 ? now : a.start) - (b.start == 0 ? now : b.start)) >= 3 * 3600000L) return false;
        final String x = key(a.home), y = key(a.away), v = key(b.home), w = key(b.away);
        return same(x, v) && same(y, w) || same(x, w) && same(y, v);
    }
    static String key(String name) {
        StringBuilder all = new StringBuilder(), some = new StringBuilder();
        for (String w : name.toLowerCase(Locale.ROOT).split("[^\\p{L}\\p{N}]+")) { all.append(w); if (!PLAIN.contains(w)) some.append(w); }
        return some.length() == 0 ? all.toString() : some.toString();
    }

    // ---------------------------------------------------------------- from the guide

    private static final long NEAR = 75 * 60000, DAY = 86400000L, LONG = 4 * 3600000L;
    private final Tv tv;
    private volatile List<Game> week = new ArrayList<>();
    private Catalog of;
    private String stamp = "";
    Games(Tv tv) { this.tv = tv; }

    private volatile String from = "";
    /** The services that are on now. What was found in others is not on here: nobody can watch it. */
    void from(List<TvDb.Service> all) {
        StringBuilder b = new StringBuilder();
        for (TvDb.Service s : all) if (!s.off) b.append(s.id).append(',');
        String now = b.toString();
        synchronized (Keep.class) { if (!now.equals(from)) { from = now; week = new ArrayList<>(); begun = null; } }
    }

    private Catalog begun;
    /** What was found the last time, until the guide is read: that takes a while after the start. Not on the screen's thread. */
    void begin() {
        synchronized (Keep.class) {
            Catalog c = tv.catalog;
            if (begun == c) return;
            begun = c;
            List<Game> l = week.isEmpty() ? Keep.games(c) : null;
            if (l != null && week.isEmpty()) week = l;
        }
    }
    /** All of the next seven days, the soonest first. Read again when the guide is another, and every few hours. Not on the screen's thread. */
    synchronized List<Game> week() {
        final Catalog c = tv.catalog;
        final long now = System.currentTimeMillis();
        StringBuilder b = new StringBuilder().append(now / (6 * 3600000L));
        for (TvDb.Service s : tv.services) b.append(',').append(tv.set("guide:" + s.id, ""));
        if (of != c || !stamp.equals(b.toString())) {
            begin();
            final String had = from;
            List<Game> l = find(c, now);
            synchronized (Keep.class) { if (had.equals(from)) week = l; }      // otherwise another service was chosen meanwhile, and it is read again
            of = c; stamp = b.toString();
            Keep.games(c, l);
        }
        List<Game> l = new ArrayList<>();
        for (Game g : week) if (g.start == 0 || g.stop > now) l.add(g);
        return l;
    }

    private List<Game> find(Catalog c, long now) {
        Map<String, Item> channels = new HashMap<>();
        Map<Short, Set<String>> guides = new LinkedHashMap<>();
        Map<String, List<Game>> by = new LinkedHashMap<>();
        for (Item t : c.channels) if (!t.adult) {
            for (Item v = t; v != null; v = v.next) for (String e : new String[]{v.epg, "#" + v.xid}) if (e != null && !e.isEmpty()) {
                channels.put(v.service + "/" + e, t);
                Set<String> l = guides.get(v.service);
                if (l == null) guides.put(v.service, l = new java.util.LinkedHashSet<>());
                l.add(e);
            }
            // A channel that is there for one match and is called like it: "EVENT 4: Harbour City vs Northgate 8pm".
            Game g = (t.genres & Titles.SPORTS) == 0 ? null : read(t.name, "", true);
            final long begins = g == null ? 0 : when(t.name);
            if (begins > 0 && (begins + LONG < now || begins > now + 7 * DAY)) continue;      // the service left it there from last week
            if (g != null && (!g.away.isEmpty() || begins > 0)) { Soon.Airing a = new Soon.Airing(); a.channel = t; a.show = new TvDb.Show(); a.show.title = g.name(); a.show.start = begins; a.show.stop = begins > 0 ? begins + LONG : now + DAY; g.start = begins; g.stop = a.show.stop; g.on.add(a); put(by, g); }
        }
        for (Map.Entry<Short, Set<String>> s : guides.entrySet()) {
            List<String> l = new ArrayList<>(s.getValue());
            for (int i = 0; i < l.size(); i += 400) {
                String[] some = l.subList(i, Math.min(i + 400, l.size())).toArray(new String[0]);
                // A quick look that leaves out nearly all titles: a guide has hundreds of thousands.
                try (Cursor q = tv.db.getReadableDatabase().rawQuery("SELECT epg,start,stop,title,text FROM prog WHERE service=" + s.getKey() + " AND epg IN (?" + new String(new char[some.length - 1]).replace("\0", ",?") + ") AND stop>" + (now - 12 * 3600000L) + " AND start<" + (now + 7 * DAY)
                        + " AND (title LIKE '% v%' OR title LIKE '% @ %' OR title LIKE '% - %' OR title LIKE '%rand prix%' OR title LIKE '%formula%' OR title LIKE '%moto%' OR title LIKE '%nascar%' OR title LIKE '%indy%' OR title LIKE '%rally%' OR title LIKE '%f1%' OR title LIKE '%ufc%' OR title LIKE '%fight%' OR title LIKE '%boxing%' OR title LIKE '%main card%' OR title LIKE '%prelims%' OR title LIKE '%wwe%' OR title LIKE '%aew%' OR title LIKE '%tennis%' OR title LIKE '%golf%' OR title LIKE '%cycling%' OR title LIKE '%tour%' OR title LIKE '%atp%' OR title LIKE '%wta%' OR title LIKE '%pga%')", some)) {
                    while (q.moveToNext()) {
                        Item t = channels.get(s.getKey() + "/" + q.getString(0));
                        Game g = t == null ? null : read(q.getString(3), q.getString(4), (t.genres & Titles.SPORTS) != 0);
                        if (g == null) continue;
                        Soon.Airing a = new Soon.Airing();
                        long late = t.moved * 60000L;
                        a.channel = t; a.show = new TvDb.Show();
                        a.show.start = q.getLong(1) + late; a.show.stop = q.getLong(2) + late; a.show.title = q.getString(3); a.show.text = q.getString(4);
                        g.start = a.show.start; g.stop = a.show.stop; g.on.add(a);
                        put(by, g);
                    }
                }
            }
        }
        List<Game> out = new ArrayList<>();
        for (List<Game> l : by.values()) {
            Collections.sort(l, (a, b) -> Long.compare(a.start, b.start));
            Game had = null;
            for (Game g : l) {
                // Another channel may begin with the talk before it, or show it an hour later.
                if (had == null || g.start - had.start > NEAR) { out.add(had = g); continue; }
                Soon.Airing a = g.on.get(0);
                boolean there = false;
                for (Soon.Airing x : had.on) there |= x.channel == a.channel;
                if (!there) had.on.add(a);
                had.stop = Math.max(had.stop, g.stop);
                if (had.league.isEmpty()) had.league = g.league;
                if (had.sport.isEmpty()) had.sport = g.sport;
            }
        }
        Collections.sort(out, (a, b) -> Long.compare(a.start, b.start));
        return out;
    }
    private static void put(Map<String, List<Game>> by, Game g) {
        String[] two = {key(g.home), key(g.away)};
        Arrays.sort(two);
        List<Game> l = by.get(two[0] + "|" + two[1]);
        if (l == null) by.put(two[0] + "|" + two[1], l = new ArrayList<>());
        l.add(g);
    }

    /** What is on or comes until five in the morning, the followed teams first. */
    List<Game> today() {
        java.util.Calendar k = java.util.Calendar.getInstance();
        k.add(java.util.Calendar.HOUR_OF_DAY, -5);
        return until(week(), Tv.midnight(k) + DAY + 5 * 3600000L);
    }
    /** All that comes, from what was read last and so at once; nothing when it was not read yet. */
    List<Game> coming() { return until(week, Long.MAX_VALUE); }

    private List<Game> until(List<Game> all, long end) {
        final long now = System.currentTimeMillis();
        List<Game> mine = new ArrayList<>(), rest = new ArrayList<>();
        List<String> teams = teams();
        for (Game g : all) {
            if (g.start >= end || g.start > 0 && g.stop <= now) continue;
            Game x = g;
            for (Soon.Airing a : g.on) if (!tv.ok(a.channel)) { x = null; break; }
            if (x == null) {                                         // without the channels this person does not see
                x = new Game(); x.home = g.home; x.away = g.away; x.league = g.league; x.sport = g.sport; x.start = g.start; x.stop = g.stop;
                for (Soon.Airing a : g.on) if (tv.ok(a.channel)) x.on.add(a);
            }
            if (!x.on.isEmpty()) (x.has(teams) ? mine : rest).add(x);
        }
        mine.addAll(rest);
        return mine;
    }

    // ---------------------------------------------------------------- teams somebody follows

    List<String> teams() { List<String> l = new ArrayList<>(); for (String s : tv.set("teams:" + tv.who(), "").split("\n")) if (!s.isEmpty()) l.add(s); return l; }
    boolean follows(String team) { for (String s : teams()) if (key(s).equals(key(team))) return true; return false; }
    void follow(String team, boolean on) {
        List<String> l = teams();
        for (int i = l.size() - 1; i >= 0; i--) if (key(l.get(i)).equals(key(team))) l.remove(i);
        if (on) l.add(team.replace('\n', ' ').trim());
        tv.keep("teams:" + tv.who(), android.text.TextUtils.join("\n", l));
    }
    /** A reminder for each match of theirs that comes, once: one that was taken away stays away. Gives how many are new. One at a time, or a match would get two. */
    synchronized int tell(android.content.Context c) {
        List<String> teams = teams();
        if (teams.isEmpty() || !tv.on("teamsbell", true)) return 0;
        final long now = System.currentTimeMillis();
        List<String> told = new ArrayList<>(Arrays.asList(tv.set("teamstold:" + tv.who(), "").split("\n")));
        int n = 0;
        for (Game g : week()) if (g.start > now + 60000 && g.has(teams) && tv.ok(g.on.get(0).channel)) {
            String k = g.start / (6 * 3600000L) + key(g.home) + key(g.away);
            if (told.contains(k)) continue;
            told.add(k);
            Soon.Airing a = g.on.get(0);
            boolean had = false;
            for (TvDb.Todo t : tv.db.todos()) had |= t.start == a.show.start && t.key.equals(a.channel.key());
            if (!had) { Recorder.add(c, tv, a.channel, a.show, false); n++; }
        }
        if (told.size() > 200) told.subList(0, told.size() - 200).clear();
        tv.keep("teamstold:" + tv.who(), android.text.TextUtils.join("\n", told));
        return n;
    }

    /** A team's colour: always the same one, on every device. No marks of clubs, those belong to them. */
    static int colour(String name) {
        int[] l = {0xFFA93B52, 0xFF2E4A8C, 0xFF2F6B4F, 0xFFA8660F, 0xFF3A6C88, 0xFF6D3BC4, 0xFF7A4A2B, 0xFF1F6F78, 0xFF8C3D7D, 0xFF5B6770};
        int a = 7;
        String k = key(name);
        for (int i = 0; i < k.length(); i++) a = a * 31 + k.charAt(i) & 0xFFFFFF;
        return l[a % l.length];
    }
    static String letters(String name) {
        List<String> w = new ArrayList<>();
        for (String x : name.split("[\\s\\-.]+")) if (!x.isEmpty()) w.add(x);
        return w.isEmpty() ? "" : (w.size() > 1 ? w.get(0).substring(0, 1) + w.get(1).substring(0, 1) : w.get(0).substring(0, Math.min(2, w.get(0).length()))).toUpperCase(Locale.ROOT);
    }

    /** Two sides of one picture, cut on a slant, each with the letters of its team. A race has one side, with the symbol of its sport. */
    static final class Duel extends android.graphics.drawable.Drawable {
        private final android.graphics.Paint p = new android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG);
        private final String a, b;
        private final int left, right;
        private final float round;
        private final boolean two;
        private final android.graphics.drawable.Drawable symbol;
        Duel(Ui ui, String home, String away, SportArt.Look k, android.graphics.drawable.Drawable symbol, float round) {
            two = !away.isEmpty();
            a = symbol == null ? letters(home) : ""; b = two ? letters(away) : ""; left = k.one; right = two ? k.two : k.one;
            this.round = round; this.symbol = symbol;
            p.setTypeface(ui.title("", 20).getTypeface());
            p.setTextAlign(android.graphics.Paint.Align.CENTER);
        }
        /** Mixed as light is, so that the middle of two colours is not mud. */
        static int mix(int a, int b, float t) {
            int o = 0xFF;
            for (int n = 16; n >= 0; n -= 8) { int x = a >> n & 255, y = b >> n & 255; o = o << 8 | (int) Math.round(Math.sqrt(x * x * (1 - t) + y * y * t)); }
            return o;
        }
        @Override public void draw(android.graphics.Canvas c) {
            android.graphics.Rect r = getBounds();
            float w = r.width(), h = r.height(), x = w / 2;
            c.save();
            c.translate(r.left, r.top);
            android.graphics.Path all = new android.graphics.Path();
            all.addRoundRect(0, 0, w, h, round, round, android.graphics.Path.Direction.CW);
            p.setColor(right);
            if (two) p.setShader(new android.graphics.LinearGradient(0, h * .25f, w, h * .75f, new int[]{left, mix(left, right, .16f), mix(left, right, .5f), mix(left, right, .84f), right}, new float[]{.16f, .33f, .5f, .67f, .84f}, android.graphics.Shader.TileMode.CLAMP));
            c.drawPath(all, p);
            // A light of its own behind each side: from above on the left, from below on the right.
            if (two) for (int i = 0; i < 2; i++) {
                int l = androidx.core.graphics.ColorUtils.blendARGB(i == 0 ? left : right, 0xFFFFFFFF, .3f) & 0xFFFFFF;
                p.setColor(0xFFFFFFFF);
                p.setShader(new android.graphics.RadialGradient(w * (i == 0 ? .16f : .84f), i == 0 ? 0 : h, w * .46f, 0x99000000 | l, l, android.graphics.Shader.TileMode.CLAMP));
                c.drawPath(all, p);
            }
            p.setColor(0xFFFFFFFF);
            p.setShader(new android.graphics.LinearGradient(0, 0, 0, h, new int[]{0x14FFFFFF, 0, 0x66000000}, null, android.graphics.Shader.TileMode.CLAMP));
            c.drawPath(all, p);
            p.setShader(null);
            if (symbol != null) { int z = Math.round(h * .25f), y = Math.round(h * .52f); symbol.setBounds(Math.round(x) - z, y - z, Math.round(x) + z, y + z); symbol.draw(c); }
            crest(c, a, !two ? x : w * .25f, h);
            crest(c, b, w * .75f, h);
            c.restore();
        }
        /** A shield with the letters: no marks of clubs, those belong to them. */
        private void crest(android.graphics.Canvas c, String s, float x, float h) {
            if (s.isEmpty()) return;
            float r = h * .21f, top = h * .29f, low = h * .78f;                // below the hour in the corner
            android.graphics.Path q = new android.graphics.Path();
            q.moveTo(x - r, top); q.quadTo(x, top - h * .04f, x + r, top);
            q.lineTo(x + r, h * .55f); q.cubicTo(x + r, h * .67f, x + r * .45f, h * .735f, x, low); q.cubicTo(x - r * .45f, h * .735f, x - r, h * .67f, x - r, h * .55f); q.close();
            p.setColor(0x33FFFFFF);
            c.drawPath(q, p);
            p.setColor(0xFFFFFFFF);
            p.setStyle(android.graphics.Paint.Style.STROKE);
            p.setStrokeWidth(h * .016f);
            c.drawPath(q, p);
            p.setStyle(android.graphics.Paint.Style.FILL);
            p.setTextSize(h * (s.length() > 2 ? .15f : .19f));
            c.drawText(s, x, h * .515f - (p.ascent() + p.descent()) / 2, p);
        }
        @Override public void setAlpha(int a) { }
        @Override public void setColorFilter(android.graphics.ColorFilter f) { }
        @Override public int getOpacity() { return android.graphics.PixelFormat.TRANSLUCENT; }
    }
}
