package dev.couch.browser;

import android.net.Uri;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.File;
import java.util.ArrayList;
import java.util.Collections;
import java.util.Iterator;
import java.util.List;

/** One thing to play, with everything the player needs to know about it. */
final class Play {
    static final class Episode {
        String id, title, ext, url, pic, plot;
        int season, num, secs;
        /** When it was first shown, as "2026-12-14", or empty; and when the service got it, in milliseconds. */
        String day = "";
        long added;
        float rating;
        /** Under the name: how long or how far, and when it was first shown. */
        String note(String state) { String d = Tv.day(day), s = state.isEmpty() && secs > 0 ? Tv.minutes(secs) : state; return s.isEmpty() || d.isEmpty() ? s + d : s + ", " + d; }
        /** What the service sent, kept only when it says where the intro or the credits are. */
        JSONObject sent;
        String key(Item show) { return show.key() + ":" + id; }
        String place() { return "Season " + season + ", episode " + num; }
    }

    static final class Version {
        Item item;
        TvDb.Service service;
        String url, ext, source;
        /** Only what tells it from the others. */
        String label = "Version";
        /** The file of the episode being watched, when this is not the version the other episodes come from. */
        Episode episode;
        /** Every episode it has, for the same case. */
        List<Episode> all;
        /** The height the server brings it down to, or 0 for the film as it is. */
        int convert;
        String label() { return label; }
    }

    byte kind;
    String key, parent = "", title, sub = "", icon;
    int year;
    /** The entry in the lists, and all its versions, best first. */
    Item item;
    final List<Version> versions = new ArrayList<>();
    int version;
    /** The version asked for, which "Try again" goes back to; and the one before it, for when it does not open. */
    int chosen, back = -1;
    /** The version the viewer wants for every episode of the show, when that is not the one the list of episodes comes from. */
    Version wish;
    /** Which size of the picture suits the line, and which of its sounds is wanted, or -1. */
    final Fit fit = new Fit();
    int sound = -1;
    /** It was not chosen just now, so one episode that does not open says nothing about the others. */
    boolean settled;
    List<Episode> episodes = Collections.emptyList();
    int at = -1;
    File file;
    TvDb.Todo recording;
    /** A programme that was on earlier, from the service's archive. */
    TvDb.Show past;
    boolean pastOther;
    /** Channels to step through with up and down. */
    List<Item> around = Collections.emptyList();
    /** What that list is called; null means all channels. */
    String group;
    /** Titles like this one in the user's own service, once looked up. */
    List<Item> like;
    String subtitleFile;
    /** Whether to ask "continue or from the start" when there is a place to go on from. */
    boolean ask;
    Play ask() { ask = true; return this; }

    boolean live() { return kind == Item.LIVE && file == null && past == null; }
    Version now() { return versions.isEmpty() ? null : versions.get(version); }
    Episode episode() { return at < 0 || at >= episodes.size() ? null : episodes.get(at); }
    Episode next() { return at < 0 || at + 1 >= episodes.size() ? null : episodes.get(at + 1); }

    static Play of(Tv tv, Item t) {
        Play p = new Play();
        p.kind = t.kind;
        p.item = tv.catalog.head(t);
        p.key = p.item.key();
        p.title = t.name;
        p.year = t.year;
        List<Item> all = versions(tv, p.item);
        List<String> labels = tv.catalog.labels(all);
        Item pick = t.kind == Item.MOVIE ? before(tv, p.item) : null;
        for (int i = 0; i < all.size(); i++) {
            Item v = all.get(i);
            TvDb.Service s = tv.service(v.service);
            if (s == null) continue;
            String[] m = tv.db.more(v.id);
            Version x = new Version();
            x.item = v; x.service = s; x.label = labels.get(i); x.ext = m[1]; x.url = m[2];
            if (!s.xtream()) { x.source = m[1]; x.url = m[2]; }
            p.versions.add(x);
            if (p.icon == null) p.icon = m[0];
            if (v == t && t != p.item) p.version = p.versions.size() - 1;
            if (v == pick && t == p.item) p.versions.add(0, p.versions.remove(p.versions.size() - 1));      // in front, so the others are still tried when it fails
        }
        Playing.lower(p);
        return p;
    }

    /** A trailer or something else that lies beside a title on the server. It has no place in the lists, so nothing is remembered of it. */
    static Play extra(Tv tv, Item of, Told.Extra x, String title) {
        TvDb.Service s = tv.service(of.service);
        if (s == null) return null;
        Play p = new Play();
        Version v = new Version();
        v.item = new Item(); v.item.service = of.service; v.item.kind = Item.MOVIE; v.item.xid = x.id; v.item.name = x.name;
        v.service = s;
        p.kind = Item.MOVIE; p.key = "extra:" + x.id; p.title = x.name; p.sub = title; p.icon = x.pic;
        p.versions.add(v);
        return p;
    }

    static List<Item> versions(Tv tv, Item head) { return Catalog.versions(head, tv.on("best", true), tv.spoken()); }

    /** The version chosen for this title before, or null. */
    static Item picked(Tv tv, Item head) {
        for (Item v = head; v != null; v = v.next) {
            String k = tv.set("pick:" + v.key(), "");
            if (!k.isEmpty()) for (Item o = head; o != null; o = o.next) if (o.key().equals(k)) return o;
        }
        return null;
    }
    static void pick(Tv tv, Item head, Item v) {
        android.content.SharedPreferences.Editor e = tv.prefs.edit();
        for (Item o = head; o != null; o = o.next) e.remove("pick:" + o.key());
        e.putString("pick:" + head.key(), v.key()).apply();
        tv.db.anyVersion(tv.who(), head);
    }
    /** The version of this title with that key, or null when the service no longer has it. */
    static Item version(Item head, String key) {
        for (Item v = head; v != null && key != null; v = v.next) if (v.key().equals(key)) return v;
        return null;
    }
    /** The version a film goes on in: the one that played last, else the one chosen; null when there is neither. */
    private static Item before(Tv tv, Item film) {
        TvDb.Watched last = null;
        for (Item v = film; v != null; v = v.next) {
            TvDb.Watched w = tv.db.one(tv.who(), v.key());
            if (w != null && version(film, w.ver) != null && (last == null || w.time > last.time)) last = w;
        }
        return last != null ? version(film, last.ver) : picked(tv, film);
    }
    static Item version(Tv tv, Item head) { Item v = head.kind == Item.MOVIE ? before(tv, head) : picked(tv, head); return v != null ? v : versions(tv, head).get(0); }

    /** Episodes seen in any version of a show, by season and number: another version has other files. */
    static java.util.Map<String, TvDb.Watched> seen(Tv tv, Item head) {
        java.util.Map<String, TvDb.Watched> m = new java.util.HashMap<>();
        for (Item v = head; v != null; v = v.next) for (TvDb.Watched w : tv.db.parts(tv.who(), v.key()).values()) {
            String k = place(w);
            TvDb.Watched had = m.get(k);
            if (had == null || w.time > had.time) m.put(k, w);
        }
        return m;
    }
    private static final java.util.regex.Pattern PLACE = java.util.regex.Pattern.compile("(?i)^Season (\\d+), episode (\\d+)");
    static String place(TvDb.Watched w) { java.util.regex.Matcher m = PLACE.matcher(w.sub == null ? "" : w.sub); return m.find() ? m.group(1) + "x" + m.group(2) : w.key; }
    static int find(List<Episode> l, TvDb.Watched w) {
        for (int i = 0; i < l.size(); i++) if ((l.get(i).season + "x" + l.get(i).num).equals(place(w))) return i;
        for (int i = 0; i < l.size(); i++) if (w.key.endsWith(":" + l.get(i).id)) return i;
        return -1;
    }

    static Play episode(Tv tv, Item show, List<Episode> all, int at) { return episode(tv, show, version(tv, show), all, at); }

    /** The show keeps the place, the version only says which files play. */
    static Play episode(Tv tv, Item show, Item from, List<Episode> all, int at) {
        Play p = new Play();
        p.kind = Item.SERIES;
        p.item = show;
        p.year = show.year;
        Version x = new Version();
        x.item = from;
        x.service = tv.service(from.service);
        p.versions.add(x);
        p.episodes = all;
        p.icon = tv.db.more(show.id)[0];
        p.go(at);
        return p;
    }

    /** The version last chosen for a show while it played, or null when nothing but the one from its page counts. */
    static Item last(Tv tv, Item show) {
        TvDb.Watched last = null;
        for (Item v = show; v != null; v = v.next) for (TvDb.Watched w : tv.db.parts(tv.who(), v.key()).values()) if (version(show, w.ver) != null && (last == null || w.time > last.time)) last = w;
        return last == null ? null : version(show, last.ver);
    }

    /** An episode in the version last chosen. "all" are the episodes of "from", which plays what that version does not have. Reads from the service. */
    static Play wanted(Tv tv, Item show, Item from, List<Episode> all, int at) {
        Play p = episode(tv, show, from, all, at);
        Item last = last(tv, show);
        if (last == null || last == from || tv.service(last.service) == null) return p;
        try {
            List<Item> every = versions(tv, show);
            p.wish = other(tv, last, tv.catalog.labels(every).get(every.indexOf(last)), episodes(tv, last));
            p.go(at);
        } catch (Exception e) { Tv.log("version", e); }
        return p;
    }

    void go(int episode) {
        at = episode;
        Episode e = episodes.get(at);
        parent = item.key();
        key = e.key(item);
        title = e.title.isEmpty() ? "Episode " + e.num : e.title;
        sub = item.name + ", " + e.place().toLowerCase(java.util.Locale.ROOT);
        subtitleFile = null;
        if (versions.size() > 1) versions.subList(1, versions.size()).clear();
        version = chosen = 0;
        back = -1;
        settled = true;
        Playing.lower(this);
        int n = wish == null ? -1 : add(wish);
        if (n > 0) { version = chosen = n; back = 0; }             // should it not open, the show's own plays
        int k = fit.now == 0 ? -1 : sized(fit.now);                // the line is no better than a moment ago
        if (k > 0) { back = fit.broken ? -1 : version; version = chosen = k; } else fit.now = 0;
    }

    /** Where the version lies whose file plays, also when the server makes something smaller of it. */
    int real() {
        Version v = now();
        if (v == null || v.convert == 0) return version;
        for (int i = 0; i < versions.size(); i++) if (versions.get(i).item == v.item && versions.get(i).convert == 0) return i;
        return 0;
    }

    /** Where what plays now lies in this height, 0 for as it is; -1 when nobody makes it smaller. */
    int sized(int high) {
        int r = real();
        if (high == 0 || versions.isEmpty()) return r;
        Version of = versions.get(r);
        if (!of.service.speaks()) return -1;
        for (int i = 0; i < versions.size(); i++) {
            Version v = versions.get(i);
            if (v.convert != high) continue;
            v.item = of.item; v.service = of.service; v.ext = of.ext; v.episode = of.episode; v.all = of.all;
            return i;
        }
        return -1;
    }
    boolean sizes() { return file == null && past == null && !live() && sized(Fit.HIGH[Fit.HIGH.length - 1]) > 0; }
    private static long later(Item t) { return t == null ? 0 : t.past * 60000L; }
    private int files() { int n = 0; for (Version v : versions) if (v.convert == 0) n++; return n; }

    /** Whether another version can be chosen while it plays. */
    boolean swaps() { return file == null && past == null && item != null && (kind == Item.MOVIE ? files() > 1 : episode() != null && (item.next != null || files() > 1)); }

    /** The same episode in another version's list, or -1. */
    int same(List<Episode> l) {
        Episode e = episode();
        for (int i = 0; e != null && i < l.size(); i++) if (l.get(i).season == e.season && l.get(i).num == e.num) return i;
        return -1;
    }

    static Version other(Tv tv, Item v, String label, List<Episode> all) {
        Version x = new Version();
        x.item = v; x.service = tv.service(v.service); x.label = label; x.all = all;
        return x;
    }

    /** Puts a version among those of this episode and says where; -1 when it does not have the episode. */
    int add(Version x) {
        int n = same(x.all);
        if (n < 0) return -1;
        x.episode = x.all.get(n);
        versions.add(x);
        return versions.size() - 1;
    }

    /** What plays now is what the viewer wants: for the film, or for every episode of the show. */
    void want(Tv tv) {
        Version x = versions.get(real());
        settled = false;
        if (kind == Item.MOVIE) { pick(tv, item, x.item); return; }
        wish = real() == 0 ? null : x;
        // The page of the show follows too, unless episodes would be missing there.
        boolean whole = true;
        if (wish != null) {
            java.util.Set<String> has = new java.util.HashSet<>();
            for (Episode e : x.all) has.add(e.season + "x" + e.num);
            for (Episode e : episodes) whole &= has.contains(e.season + "x" + e.num);
        }
        if (whole) pick(tv, item, x.item); else tv.db.anyVersion(tv.who(), item);
    }

    /** What is remembered with the place, so that it goes on like this; null when there is nothing special. */
    String ver() { return !swaps() ? null : kind == Item.MOVIE ? now().item.key() : wish == null ? null : wish.item.key(); }

    static Play past(Tv tv, Item t, TvDb.Show s) {
        Play p = of(tv, t);
        for (int i = 0; i < p.versions.size(); i++) if (p.versions.get(i).item.archive > 0) { p.version = i; break; }
        p.past = s;
        p.key = p.item.key() + "@" + s.start / 1000;
        p.title = s.title;
        p.sub = t.name + ", " + Tv.day(s.start) + " at " + Tv.clock(s.start);
        return p;
    }

    static Play recorded(TvDb.Todo r) {
        Play p = new Play();
        p.kind = Item.LIVE;
        p.file = new File(r.file);
        p.recording = r;
        p.key = "rec:" + r.id;
        p.title = r.title;
        p.sub = r.channel + ", " + Tv.day(r.start);
        return p;
    }

    /** Where it plays from. For a programme from the archive, "skip" seconds into it. */
    String url(long skip, boolean playlist) {
        if (file != null) return Uri.fromFile(file).toString();
        Version v = now();
        if (v == null) return null;
        if (past != null) return Sync.past(v.service, v.item, v.service.xtream() ? null : v.source, v.url, past.start + (v.service.portal() ? 0 : skip * 1000) + later(v.item), Math.min(System.currentTimeMillis(), past.stop + 120000 + later(v.item)), pastOther);
        Episode e = v.episode != null ? v.episode : episode();
        if (e != null) return e.url != null ? e.url : Sync.episode(v.service, e.id, e.ext);
        String at = Sync.play(v.service, v.item, v.ext, v.url, playlist);
        return live() && !playlist ? Shared.by(v.service, v.item, at) : at;
    }

    // ---- reading episodes

    static List<Episode> episodes(Tv tv, Item show) throws Exception {
        TvDb.Service s = tv.service(show.service);
        List<Episode> l = new ArrayList<>();
        if (s == null) return l;
        if (!s.tells()) {
            try (android.database.Cursor c = tv.db.getReadableDatabase().rawQuery("SELECT season,num,id,title,url FROM part WHERE service=? AND show=? ORDER BY season,num", new String[]{"" + s.id, show.xid})) {
                while (c.moveToNext()) {
                    Episode e = new Episode();
                    e.season = c.getInt(0); e.num = c.getInt(1); e.id = c.getString(2); e.title = c.getString(3); e.url = s.folder() ? s.server + c.getString(4) : c.getString(4);
                    l.add(e);
                }
            }
            return l;
        }
        JSONObject all = tv.sync.info(s, show);
        l = episodes(all, show.name);
        own(l, all.optJSONObject("info") == null ? "" : text(all.optJSONObject("info"), "plot"), show.rating);
        own(l, BrowseScreen.plotOf(tv.db.more(show.id)[3]), show.rating);
        String poster = tv.db.more(show.id)[0];
        for (Episode e : l) if (e.pic != null && e.pic.equals(poster)) e.pic = "";
        dates(tv, show, l, false);
        return l;
    }

    /** Some services put the story and the mark of the show where those of the episode should be. They would stand there as if they were about it. */
    static void own(List<Episode> l, String story, float rating) {
        boolean marks = l.size() > 2 && rating > 0;
        for (Episode e : l) {
            e.plot = own(e.plot, story);
            marks &= Math.abs(e.rating - rating) < 0.05f;
        }
        if (marks) for (Episode e : l) e.rating = 0;
    }

    /** A story of an episode or a season; "" when it is only that of the show. */
    static String own(String p, String story) {
        p = p == null ? "" : p.trim();
        story = story == null ? "" : story.trim();
        return p.equals(story) || story.length() > 60 && p.startsWith(story) ? "" : p;
    }

    /** Days and names the service leaves out, from TVmaze. True when it had any. */
    static boolean dates(Tv tv, Item show, List<Episode> l, boolean fetch) {
        boolean any = false, some = false;
        for (Episode e : l) some |= Tv.day(e.day).isEmpty() || e.title.isEmpty();
        if (!some || tv.discover == null || !tv.discover.on()) return false;
        try {
            java.util.Map<String, String[]> m = tv.discover.open.aired(show.name, show.year, fetch);
            for (Episode e : l) {
                String[] x = m.get(e.season + "x" + e.num);
                if (x == null) continue;
                if (Tv.day(e.day).isEmpty() && !x[0].isEmpty()) { e.day = x[0]; any = true; }
                if (e.title.isEmpty() && !x[1].isEmpty()) { e.title = x[1]; any = true; }
            }
        } catch (java.io.IOException | JSONException e) { Tv.log("days", e); }
        return any;
    }

    private static long stamp(String s) { try { long n = Long.parseLong(s.trim()); return n > 100000000000L ? n : n * 1000; } catch (NumberFormatException e) { return 0; } }

    /** Services send either {"1": [...], "2": [...]} or a list of lists. */
    static List<Episode> episodes(JSONObject info, String show) throws JSONException {
        List<Episode> l = new ArrayList<>();
        Object all = info.opt("episodes");
        List<JSONArray> seasons = new ArrayList<>();
        if (all instanceof JSONObject) for (Iterator<String> i = ((JSONObject) all).keys(); i.hasNext(); ) { JSONArray a = ((JSONObject) all).optJSONArray(i.next()); if (a != null) seasons.add(a); }
        if (all instanceof JSONArray) for (int i = 0; i < ((JSONArray) all).length(); i++) { JSONArray a = ((JSONArray) all).optJSONArray(i); if (a != null) seasons.add(a); }
        for (JSONArray a : seasons) for (int i = 0; i < a.length(); i++) {
            JSONObject o = a.optJSONObject(i);
            if (o == null || o.optString("id").isEmpty()) continue;
            Episode e = new Episode();
            e.id = o.optString("id");
            e.season = o.optInt("season", 1);
            e.num = o.optInt("episode_num", i + 1);
            e.ext = o.optString("container_extension", "mp4");
            e.title = name(o.optString("title"), show);
            e.added = stamp(o.optString("added"));
            JSONObject f = o.optJSONObject("info");
            for (JSONObject x : new JSONObject[]{f, o}) for (String k : new String[]{"air_date", "releasedate", "releaseDate", "release_date"}) if (x != null && Tv.day(e.day).isEmpty()) e.day = text(x, k);
            if (f != null) { e.rating = (float) f.optDouble("rating", 0); e.secs = f.optInt("duration_secs"); e.pic = f.optString("movie_image"); e.plot = text(f, "plot"); }
            if (Parts.tells(o)) e.sent = o;
            l.add(e);
        }
        Collections.sort(l, (a, b) -> a.season != b.season ? a.season - b.season : a.num - b.num);
        return l;
    }

    static String text(JSONObject o, String k) { return o.isNull(k) ? "" : o.optString(k).trim(); }

    /** "EN - The Keeper's Log - S01E03 - A Light Offshore" to "A Light Offshore". */
    static String name(String raw, String show) {
        java.util.regex.Matcher m = Titles.EPISODE.matcher(raw == null ? "" : raw);
        String t = m.matches() ? m.group(6) : raw == null ? "" : raw;
        t = t == null ? "" : t.trim();
        return Titles.same(t).equals(Titles.same(show)) || t.matches("(?i)episode \\d+") ? "" : t;
    }
}
