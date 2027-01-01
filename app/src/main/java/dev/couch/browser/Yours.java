package dev.couch.browser;

import android.net.Uri;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.IOException;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Locale;

/** Music, photos and books of LectusPlay Home (docs/library.md), for whoever watches now. */
final class Yours {
    static final List<String> ALL = Arrays.asList("music", "photos", "books");

    /** A song, an album, an artist, a playlist, a photo, a folder of photos or a book. */
    static final class Thing {
        final JSONObject o;
        final String id, name, type, at;
        /** One file of an audiobook in several. */
        String file = "";
        boolean loved;
        Thing(JSONObject o, String at) { this.o = o; this.at = at; id = o.optString("Id"); name = o.optString("Name"); type = o.optString("Type"); loved = user().optBoolean("IsFavorite"); }
        JSONObject user() { JSONObject u = o.optJSONObject("UserData"); return u == null ? new JSONObject() : u; }
        String text(String k) { return o.isNull(k) ? "" : o.optString(k); }
        long ms() { return o.optLong("RunTimeTicks") / 10000; }
        boolean song() { return type.equals("Audio"); }
        boolean heard() { return type.equals("AudioBook"); }
        boolean book() { return heard() || type.equals("Book"); }
        boolean video() { return type.equals("Video"); }

        /** Who made it: artists, or the writers of a book. */
        List<String> by() {
            List<String> l = new ArrayList<>();
            for (JSONObject p : all(o.optJSONArray("People"))) if (book() && (p.optString("Type").equals("Author") || p.optString("Role").equals("Author"))) l.add(p.optString("Name"));
            if (l.isEmpty()) for (JSONObject p : makers()) l.add(p.optString("Name"));
            return l;
        }
        List<JSONObject> makers() { JSONArray a = o.optJSONArray("ArtistItems"); return all(a != null && a.length() > 0 && song() ? a : o.optJSONArray("AlbumArtists")); }
        String maker() { return android.text.TextUtils.join(", ", by()); }

        private String tag() { JSONObject t = o.optJSONObject("ImageTags"); return t == null ? "" : t.optString("Primary"); }
        String picture(int high) {
            String own = tag(), above = text("AlbumPrimaryImageTag");
            if (own.isEmpty() && above.isEmpty()) return null;
            return at + "/media/Items/" + (own.isEmpty() ? text("AlbumId") : id) + "/Images/Primary?tag=" + (own.isEmpty() ? above : own) + "&maxHeight=" + high + "&quality=90";
        }
        String large() { return tag().isEmpty() ? null : at + "/media/Items/" + id + "/Images/Primary?tag=" + tag() + "&maxWidth=1920&maxHeight=1920&quality=92"; }

        float shape() { float w = o.optInt("Width"), h = o.optInt("Height"); return w > 0 && h > 0 ? Math.max(.5f, Math.min(2.6f, w / h)) : video() ? 16 / 9f : 4 / 3f; }
        /** "2026-08-09" and "2026-08-09T14:03". */
        String taken() { String t = text("LectusTaken"); return t.isEmpty() ? text("PremiereDate").length() >= 10 ? text("PremiereDate").substring(0, 10) : "" : t; }
        String day() { String t = taken(); return t.length() >= 10 ? t.substring(0, 10) : ""; }

        float part() {
            if (user().optBoolean("Played")) return 0;
            double p = user().optDouble("PlayedPercentage", 0);
            return (float) (p > 0 ? p / 100 : ms() > 0 ? user().optLong("PlaybackPositionTicks") / 10000f / ms() : 0);
        }
        List<Thing> parts() {
            List<Thing> l = new ArrayList<>();
            for (JSONObject p : all(o.optJSONArray("LectusParts"))) try {
                Thing t = new Thing(new JSONObject(o.toString()).put("RunTimeTicks", p.optLong("RunTimeTicks")), at);
                t.file = p.optString("Id");
                l.add(t);
            } catch (JSONException e) { throw new IllegalStateException(e); }
            if (l.isEmpty()) l.add(this);
            return l;
        }
    }

    static List<JSONObject> all(JSONArray a) { List<JSONObject> l = new ArrayList<>(); for (int i = 0; a != null && i < a.length(); i++) if (a.optJSONObject(i) != null) l.add(a.optJSONObject(i)); return l; }

    private final Tv tv;
    private long asked;
    private String whose = "";
    Yours(Tv tv) { this.tv = tv; }

    /** Which of them this person has something in, as it was last. */
    List<String> kinds() {
        List<String> l = new ArrayList<>();
        if (tv.home.joined()) { List<String> had = Arrays.asList(tv.set("shelf:" + tv.who(), "").split(" ")); for (String k : ALL) if (had.contains(k)) l.add(k); }
        return l;
    }
    /** Asks Home now and then; `then` runs when it is another answer. */
    void look(Runnable then) {
        final String w = tv.who() + tv.home.at();
        if (!tv.home.joined() || w.equals(whose) && android.os.SystemClock.elapsedRealtime() - asked < 300000) return;
        whose = w; asked = android.os.SystemClock.elapsedRealtime();
        final int who = tv.who();
        tv.calmly(() -> {
            List<String> l = new ArrayList<>();
            for (JSONObject v : all(ask("/UserViews").optJSONArray("Items"))) if (v.optInt("LectusCount") > 0) l.add(v.optString("LectusKind").replace("audiobooks", "books"));
            return l;
        }, (l, why) -> {
            if (l == null) { asked -= 285000; return; }
            StringBuilder b = new StringBuilder();
            for (String k : ALL) if (l.contains(k)) b.append(b.length() > 0 ? " " : "").append(k);
            if (who != tv.who() || tv.set("shelf:" + who, "").equals(b.toString())) return;
            tv.keep("shelf:" + who, b.toString());
            then.run();
        });
    }

    // ---------------------------------------------------------------- asking, never on the screen's thread

    private String way(String path, String... q) {
        Uri.Builder b = new Uri.Builder().encodedPath("/media" + path);
        for (int i = 0; i + 1 < q.length; i += 2) b.appendQueryParameter(q[i], q[i + 1]);
        return b.appendQueryParameter("userId", "" + tv.who()).build().toString();
    }
    JSONObject ask(String path, String... q) throws IOException { return tv.home.admin("GET", way(path, q), null); }
    JSONObject tell(String method, String path, JSONObject body, String... q) throws IOException { return tv.home.admin(method, way(path, q), body); }
    String base() throws IOException { return HomeWays.base(tv.home.ways.reach()); }

    List<Thing> things(String path, String... q) throws IOException {
        String at = base();
        List<Thing> l = new ArrayList<>();
        for (JSONObject o : all(ask(path, q).optJSONArray("Items"))) l.add(new Thing(o, at));
        return l;
    }
    private static String[] with(String[] a, String... b) { String[] r = Arrays.copyOf(a, a.length + b.length); System.arraycopy(b, 0, r, a.length, b.length); return r; }
    List<Thing> items(String types, String... q) throws IOException { return things("/Items", with(new String[]{"includeItemTypes", types, "recursive", "true"}, q)); }
    Thing one(String id) throws IOException { return new Thing(ask("/Items/" + id), base()); }

    List<Thing> songs(Thing t) throws IOException {
        switch (t.type) {
            case "Playlist": { List<Thing> l = things("/Playlists/" + t.id + "/Items"); l.removeIf(x -> !x.song()); return l; }
            case "MusicArtist": return items("Audio", "artistIds", t.id, "sortBy", "Album,ParentIndexNumber,IndexNumber", "limit", "500");
            case "MusicGenre": return items("Audio", "genreIds", t.id, "sortBy", "Random", "limit", "200");
            case "Loved": return items("Audio", "filters", "IsFavorite", "sortBy", "SortName", "limit", "500");
            case "Heard": return items("Audio", "filters", "IsPlayed", "sortBy", "PlayCount,DatePlayed", "sortOrder", "Descending", "limit", "50");
            default: return items("Audio", "parentId", t.id, "sortBy", "ParentIndexNumber,IndexNumber,SortName", "limit", "500");
        }
    }
    /** Playlists with songs in them, or with nothing yet. A list of films is not for here. */
    List<Thing> lists() throws IOException {
        List<Thing> l = new ArrayList<>();
        for (Thing t : items("Playlist")) { List<Thing> in = things("/Playlists/" + t.id + "/Items"); boolean songs = in.isEmpty(); for (Thing x : in) songs |= x.song(); if (songs) l.add(t); }
        return l;
    }
    /** One that makes itself: "Loved" or "Heard". */
    static Thing own(String type, String name) { try { return new Thing(new JSONObject().put("Id", type).put("Name", name).put("Type", type), ""); } catch (JSONException e) { throw new IllegalStateException(e); } }

    void love(Thing t, boolean on) {
        t.loved = on;
        tv.ask(() -> tell(on ? "POST" : "DELETE", "/UserFavoriteItems/" + t.id, null), (o, why) -> { if (why != null) { t.loved = !on; MainActivity a = MainActivity.showing; if (a != null) a.say(Home.says(why), R.drawable.ic_alert, 4000); } });
    }

    /** Which addresses play these, good for some hours. Home makes what this TV cannot play into AAC. */
    List<String> tickets(List<Thing> l) throws IOException {
        try {
            JSONArray items = new JSONArray(), plays = new JSONArray();
            for (Thing t : l) { JSONObject o = new JSONObject().put("item", t.id); if (!t.file.isEmpty()) o.put("file", t.file); items.put(o); }
            for (String[] p : new String[][]{{"mp3", "mp3"}, {"flac", "flac"}, {"mp4,m4a", "aac"}, {"ogg", "vorbis,opus"}, {"wav", "pcm_s16le"}}) plays.put(new JSONObject().put("Type", "Audio").put("Container", p[0]).put("AudioCodec", p[1]));
            JSONObject a = tv.home.admin("POST", "/v1/tickets", new JSONObject().put("own", true).put("who", "" + tv.who()).put("items", items).put("profile", new JSONObject().put("DirectPlayProfiles", plays)));
            Uri way = Uri.parse(base());
            List<String> r = new ArrayList<>();
            for (JSONObject o : all(a.optJSONArray("items"))) {
                // Home names its address in the house; this TV goes the way it reaches Home by now.
                Uri u = Uri.parse(o.optString("url"));
                r.add(u.buildUpon().scheme(way.getScheme()).encodedAuthority(way.getEncodedAuthority()).build().toString());
            }
            if (r.size() != l.size()) throw new IOException("not all of them");
            return r;
        } catch (JSONException e) { throw new IllegalStateException(e); }
    }

    // ---------------------------------------------------------------- words

    static String count(int n, String what) { return n == 1 ? "1 " + what : String.format(Locale.US, "%,d ", n) + what + "s"; }
    static String length(long ms) { return ms < 60000 ? ms / 1000 + " s" : Tv.minutes((int) (ms / 1000)); }
    /** "Sunday, 9 August", with the year when it is another one. */
    static String date(String day) {
        if (day.length() < 10) return "Without a date";
        try {
            java.util.Date d = new java.text.SimpleDateFormat("yyyy-MM-dd", Locale.US).parse(day);
            boolean now = new java.text.SimpleDateFormat("yyyy", Locale.US).format(new java.util.Date()).equals(day.substring(0, 4));
            return new java.text.SimpleDateFormat(now ? "EEEE, d MMMM" : "EEEE, d MMMM yyyy", Locale.ENGLISH).format(d);
        } catch (java.text.ParseException e) { return day; }
    }
}
