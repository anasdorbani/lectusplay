package dev.couch.browser;

import android.net.Uri;
import android.util.JsonReader;

import androidx.media3.common.C;
import androidx.media3.common.MediaItem;
import androidx.media3.common.MimeTypes;

import java.io.IOException;
import java.io.InputStreamReader;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Locale;
import java.util.Set;
import java.util.regex.Matcher;

/** What LectusPlay Home has to watch. With a library (docs/library.md) it is asked as a Jellyfin server is; one without only has the list of its files (docs/home.md). Both take the key this TV got when it joined. */
@androidx.media3.common.util.UnstableApi
final class HomeFilms {
    private HomeFilms() { }

    /** Home may stand somewhere else now, or have given this TV a new key. True when the service was put right. */
    static boolean follow(Tv tv, TvDb.Service s, String at, String id, String key) {
        String server = HomeWays.base(at);
        if (key.isEmpty() || at.isEmpty() || !s.ids.isEmpty() && !home(s).equals(id) || s.server.equals(server) && s.pass.equals(key)) return false;
        String was = s.server;
        s.server = server; s.pass = key; if (s.ids.isEmpty()) s.ids = id;
        if (s.id > 0) { if (tv.db.keep(s) && s.library() && !was.equals(server)) tv.db.moved(s.id, was + "/media/", server + "/media/"); tv.services = tv.db.services(); }
        return true;
    }

    static void follow(Tv tv) { for (TvDb.Service s : tv.services) if (s.folder()) follow(tv, s, tv.home.at(), tv.home.id(), tv.home.token()); }

    static TvDb.Service service(String at, String id, String key, String name) {
        TvDb.Service s = new TvDb.Service();
        s.kind = "folder"; s.server = HomeWays.base(at); s.ids = id; s.pass = key; s.name = name; s.status = "Active";
        return s;
    }

    // ---------------------------------------------------------------- the library

    static final String NONE = "There are no films on LectusPlay Home yet. Start it with the folder they are in.";
    /** Whose limits count; set by the app. */
    static volatile java.util.function.IntSupplier who = () -> 0, admin = () -> 0;
    /** Whether the admin set limits for this person. */
    static volatile java.util.function.IntPredicate limited = n -> false;
    /** In place of a name: nobody is told, and Home takes whose device this is. */
    private static final String NOBODY = "-";

    /** The number of the Home a service belongs to. */
    static String home(TvDb.Service s) { return s.ids.split("\n")[0]; }
    /** The person it is asked for: who watches, or the one a copy names. "" lets Home say who, on a TV that may only name one; but somebody with limits is named there too, and then rather gets nothing than too much. */
    static String me(TvDb.Service s) {
        if (!s.user.isEmpty()) return s.user.equals(NOBODY) ? "" : s.user;
        int n = who.getAsInt();
        return s.ids.contains("\nown\n") && !limited.test(n) ? "" : "" + n;
    }
    /** A copy that stays with who watches now, for several questions that belong together. */
    static TvDb.Service as(TvDb.Service s) {
        if (!s.library()) return s;
        TvDb.Service a = s.copy();
        String me = me(s);
        a.user = me.isEmpty() ? NOBODY : me;
        return a;
    }
    /** An address of Home with who asks in it: Home itself looks at what they may see. */
    static String by(TvDb.Service s, String url) {
        String me = s.library() ? me(s) : "";
        return me.isEmpty() || url.contains("userId=") ? url : url + (url.contains("?") ? "&" : "?") + "userId=" + me;
    }
    /** What the details of a title are kept under. Home does not tell everybody the same. */
    static String card(TvDb.Service s, Item t) { return s.library() ? t.key() + "@" + me(s) : t.key(); }

    /** The lists here are for everybody, and each sees what is theirs. So they are asked for as the admin, if this TV may. */
    static TvDb.Service whole(TvDb.Service s) throws IOException {
        TvDb.Service a = s.copy();
        a.user = "" + admin.getAsInt();
        try { Jellyfin.shelves(a); return a; } catch (Http.Refused e) { if (e.code != 403) throw e; }
        a.ids = s.ids = home(s) + "\nown\nlibrary";
        a.user = NOBODY;
        return a;
    }

    /** Whether this Home has a library, asked before each update: it can get one, or move to a phone that has none. */
    static boolean asks(TvDb.Service s) throws IOException {
        String said = null;
        HomeWays.enter(s);
        try { said = Http.text(s.server + "/media/System/Info/Public", "Authorization", "Bearer " + s.pass); } catch (Http.Refused e) { if (e.code >= 500) throw e; }
        boolean has;
        try { has = said != null && !new org.json.JSONObject(said).optString("LectusPlay").isEmpty(); } catch (org.json.JSONException e) { has = false; }
        s.ids = home(s) + (has ? "\n\nlibrary" : "");
        return has;
    }

    // ---------------------------------------------------------------- pictures in records

    /** A picture of Home without the address that this TV knows it by: "home:/Items/..." (docs/home.md). */
    static String out(String icon) { return icon == null ? "" : icon.replaceFirst("^https?://.+?/media/(?=Items/)", "home:/"); }
    /** Where that picture is for this TV; null for none. Older records have the address of whichever device wrote them. */
    static String in(Tv tv, String title, String icon) {
        boolean own = title.startsWith(Records.sid("folder\n" + tv.home.id()) + ":");
        if (own) icon = out(icon);
        if (icon.startsWith("home:/")) return tv.home.at().isEmpty() ? null : HomeWays.base(tv.home.at()) + "/media/" + icon.substring(6);
        return icon.startsWith("http") ? icon : null;
    }

    // ---------------------------------------------------------------- when it changed

    /** The number Home last gave its library; it goes up with every change. 0 when it has not said. */
    static volatile long shelf;
    /** So long between two updates: while Home looks through a new folder its library changes all the time. */
    static long pause = 120000;
    private static long latest = -pause;
    private static boolean wanted;
    /** For tests: what the app before was still waiting for. */
    static void forget() { wanted = false; latest = -pause; }

    /** The app that read the list, and what the library was at then. */
    private static String mark(Tv tv, long shelf) { return Updates.mine(tv.c) + " " + shelf; }
    static void came(Tv tv, TvDb.Service s, long shelf) { latest = Net.now(); Sets.forget(tv, s); tv.keep("films:" + s.id, mark(tv, shelf)); }
    /** What the lists here were read from. */
    static long had(Tv tv) {
        for (TvDb.Service s : tv.services) if (s.folder() && !s.off) {
            String m = tv.set("films:" + s.id, "");
            try { return Long.parseLong(m.substring(m.lastIndexOf(' ') + 1)); } catch (NumberFormatException e) { return 0; }
        }
        return 0;
    }

    /** Home answers, and says whether it has a library. The list is read anew when that is news, and once after an update of the app. */
    static void met(Tv tv, boolean library) {
        for (TvDb.Service s : tv.services) if (s.folder() && !s.off && s.updated > 0 && (s.library() != library || !tv.set("films:" + s.id, "").startsWith(Updates.mine(tv.c) + " "))) want(tv);
    }
    /** The library is at this number now. */
    static void changed(Tv tv, long now) {
        shelf = now;
        boolean here = false;
        for (TvDb.Service s : tv.services) here |= s.folder();
        if (!here) { tv.home.now(); return; }                       // it may have had no films when they were to be added here
        if (now > 0 && now != had(tv)) want(tv);
    }

    private static void want(Tv tv) { tv.main.post(() -> { if (!wanted) { wanted = true; tv.main.postDelayed(() -> look(tv), 3000); } }); }
    /** Quietly, one after the other, and never under a film. */
    private static void look(Tv tv) {
        long wait = latest + pause - Net.now();
        if (tv.watching.getAsBoolean() || tv.doing != null || !tv.ready || wait > 0) { tv.main.postDelayed(() -> look(tv), Math.max(5000, Math.min(wait, pause))); return; }
        wanted = false;
        latest = Net.now();
        for (TvDb.Service s : tv.services) if (s.folder() && !s.off && s.updated > 0) tv.updateNow(s);
    }

    // ---------------------------------------------------------------- the list of files

    static void list(TvDb.Service s, Sync.Writer w, Sync.Progress p) throws IOException, Sync.Problem {
        Set<String> shows = new HashSet<>();
        HomeWays.enter(s);
        try (JsonReader r = new JsonReader(new InputStreamReader(Http.open(s.server + "/v1/films", 60000, "Authorization", "Bearer " + s.pass), StandardCharsets.UTF_8))) {
            r.beginObject();
            while (r.hasNext()) {
                if (!r.nextName().equals("films")) { r.skipValue(); continue; }
                r.beginArray();
                while (r.hasNext()) { film(r, w, shows); p.count(w.count); }
                r.endArray();
            }
        } catch (IllegalStateException | NumberFormatException e) { throw new IOException("not a list", e); }
        if (w.count == 0) throw new Sync.Problem("server", NONE);
    }

    private static void film(JsonReader r, Sync.Writer w, Set<String> shows) throws IOException {
        String id = "", name = "", folder = "", ext = "";
        long added = 0;
        StringBuilder subs = new StringBuilder();
        r.beginObject();
        while (r.hasNext()) switch (r.nextName()) {
            case "id": id = r.nextString(); break;
            case "name": name = r.nextString(); break;
            case "folder": folder = r.nextString(); break;
            case "ext": ext = r.nextString(); break;
            case "added": added = r.nextLong() / 1000; break;
            case "subs":
                r.beginArray();
                while (r.hasNext()) {
                    String n = "", called = "", kind = "";
                    r.beginObject();
                    while (r.hasNext()) switch (r.nextName()) { case "n": n = r.nextString(); break; case "name": called = r.nextString(); break; case "ext": kind = r.nextString(); break; default: r.skipValue(); }
                    r.endObject();
                    subs.append(subs.length() == 0 ? "#" : "&").append(n).append('.').append(kind).append('=').append(Http.enc(called));
                }
                r.endArray();
                break;
            default: r.skipValue();
        }
        r.endObject();
        if (id.isEmpty() || name.trim().isEmpty()) return;
        // What lies beside a film goes behind the "#", which is never sent.
        String url = "/v1/film/" + id + subs, top = folder.split("/")[0], cat = top.isEmpty() ? "Films" : top;
        Matcher m = Titles.EPISODE.matcher(name);
        String show = m.matches() ? m.group(1).trim() : "";
        if (m.matches() && show.isEmpty()) for (String f : folder.split("/")) if (!f.isEmpty() && !f.matches("(?i)(season|staffel|saison|series)\\s*\\d+|s\\d+|specials")) show = f;      // "The Keeper's Log/Season 1/S01E02"
        if (show.isEmpty()) {
            w.cat(Item.MOVIE, cat, cat);
            w.put(Item.MOVIE, id, Titles.safe(name, Item.MOVIE), cat, null, 0, added, false, 0, 0, null, null, ext, url, null);
            return;
        }
        Titles.Name t = Titles.safe(show, Item.SERIES);
        String key = Titles.same(t.title);
        if (shows.add(key)) { w.cat(Item.SERIES, cat, cat); w.put(Item.SERIES, key, t, cat, null, 0, added, false, 0, 0, null, null, null, null, null); }
        String se = m.group(2) != null ? m.group(2) : m.group(4), no = m.group(3) != null ? m.group(3) : m.group(5);
        w.part(-w.service, key, Jellyfin.number(se), Jellyfin.number(no), id, m.group(6) == null ? "" : Titles.safe(m.group(6).isEmpty() ? "-" : m.group(6), Item.MOVIE).title.replaceFirst("^-$", ""), url);
    }

    /** The subtitle files beside a film from Home. */
    static List<MediaItem.SubtitleConfiguration> subtitles(TvDb.Service s, String url) {
        List<MediaItem.SubtitleConfiguration> l = new ArrayList<>();
        int at = url.indexOf('#');
        if (!s.folder() || at < 0) return l;
        for (String x : url.substring(at + 1).split("&")) {
            String[] p = x.split("[.=]", 3);
            if (p.length < 3) continue;
            String name = Uri.decode(p[2]), code = name.toLowerCase(Locale.ROOT).split("[ ._-]")[0], label = code.matches("[a-z]{2,3}") ? name.substring(code.length()).replaceAll("^[ ._-]+", "") : name;
            l.add(new MediaItem.SubtitleConfiguration.Builder(Uri.parse(url.substring(0, at) + "/subs/" + p[0])).setMimeType(p[1].equals("vtt") ? MimeTypes.TEXT_VTT : p[1].matches("ass|ssa") ? MimeTypes.TEXT_SSA : MimeTypes.APPLICATION_SUBRIP)
                    .setLanguage(code.matches("[a-z]{2,3}") ? code : "und").setLabel(label.isEmpty() ? null : label).setRoleFlags(name.matches("(?i).*\\b(sdh|cc|hi)\\b.*") ? C.ROLE_FLAG_DESCRIBES_MUSIC_AND_SOUND : 0).setId("beside" + p[0]).build());
        }
        return l;
    }
}
