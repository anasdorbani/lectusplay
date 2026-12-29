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

/** The films in a folder on LectusPlay Home, as docs/home.md has them. They come with the key this TV got when it joined. */
@androidx.media3.common.util.UnstableApi
final class HomeFilms {
    private HomeFilms() { }

    /** Home may stand somewhere else now, or have given this TV a new key. True when the service was put right. */
    static boolean follow(Tv tv, TvDb.Service s, String at, String id, String key) {
        String server = "http://" + at;
        if (key.isEmpty() || at.isEmpty() || !s.ids.isEmpty() && !s.ids.equals(id) || s.server.equals(server) && s.pass.equals(key)) return false;
        s.server = server; s.pass = key; s.ids = id;
        if (s.id > 0) { tv.db.save(s); tv.services = tv.db.services(); }
        return true;
    }

    static void follow(Tv tv) { for (TvDb.Service s : tv.services) if (s.folder()) follow(tv, s, tv.home.at(), tv.home.id(), tv.home.token()); }

    static TvDb.Service service(String at, String id, String key, String name) {
        TvDb.Service s = new TvDb.Service();
        s.kind = "folder"; s.server = "http://" + at; s.ids = id; s.pass = key; s.name = name; s.status = "Active";
        return s;
    }

    static void list(TvDb.Service s, Sync.Writer w, Sync.Progress p) throws IOException, Sync.Problem {
        Set<String> shows = new HashSet<>();
        try (JsonReader r = new JsonReader(new InputStreamReader(Http.open(s.server + "/v1/films", 60000, "Authorization", "Bearer " + s.pass), StandardCharsets.UTF_8))) {
            r.beginObject();
            while (r.hasNext()) {
                if (!r.nextName().equals("films")) { r.skipValue(); continue; }
                r.beginArray();
                while (r.hasNext()) { film(r, w, shows); p.count(w.count); }
                r.endArray();
            }
        } catch (IllegalStateException | NumberFormatException e) { throw new IOException("not a list", e); }
        if (w.count == 0) throw new Sync.Problem("server", "There are no films on LectusPlay Home yet. Start it with the folder they are in.");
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
