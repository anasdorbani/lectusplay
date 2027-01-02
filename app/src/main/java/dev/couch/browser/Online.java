package dev.couch.browser;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.util.ArrayList;
import java.util.List;

/** Subtitles and Trakt. Both work only with the keys the user typed in. */
final class Online {
    private final Tv tv;
    private String token;
    Online(Tv tv) { this.tv = tv; }

    // ---- subtitles

    static final class Subs { long file; int downloads; boolean deaf; String lang, release, url, from; int season, num; }

    /** Only with a key of the user's own: both places want to know who asks. */
    boolean ready() { return subtitles() || subdl(); }
    List<Subs> find(Play p, String lang) throws IOException, JSONException {
        if (subtitles()) try { List<Subs> l = own(p, lang); if (!l.isEmpty() || !subdl()) return l; } catch (IOException | JSONException e) { Tv.log("OpenSubtitles", e); if (!subdl()) throw e; }
        return subdl() ? subdl(p, lang) : new ArrayList<>();
    }

    boolean subdl() { return !tv.set("subdl.key", "").isEmpty(); }

    /** SubDL answers only with a key of the user's own. Its files come zipped, sometimes a whole season in one. */
    private List<Subs> subdl(Play p, String lang) throws IOException, JSONException {
        Play.Episode e = p.episode();
        String id = "";
        try { id = imdb(p); } catch (IOException | JSONException x) { Tv.log("The number of a title", x); }      // then by its name
        String q = "/subtitles?" + (id.isEmpty() ? "film_name=" + Http.enc(p.item == null ? p.title : p.item.name) + (p.year > 0 && e == null ? "&year=" + p.year : "") : "imdb_id=" + id)
                + (e == null ? "&type=movie" : "&type=tv&season_number=" + e.season + "&episode_number=" + e.num) + "&languages=" + lang.substring(0, 2).toUpperCase(java.util.Locale.ROOT) + "&subs_per_page=30&api_key=" + Http.enc(tv.set("subdl.key", ""));
        JSONArray a = new JSONObject(Http.text(tv.base("subdl", "https://api.subdl.com/api/v1") + q)).optJSONArray("subtitles");
        List<Subs> l = new ArrayList<>();
        for (int i = 0; a != null && i < a.length() && l.size() < 10; i++) {
            JSONObject o = a.getJSONObject(i);
            String url = o.optString("url");
            int num = o.optInt("episode");
            if (url.isEmpty() || e != null && num > 0 && num != e.num) continue;
            Subs s = new Subs();
            s.url = url.startsWith("http") ? url : tv.base("subdl", "https://dl.subdl.com") + (url.startsWith("/") ? "" : "/") + url;
            s.file = Math.abs((long) s.url.hashCode());
            s.lang = lang;
            s.from = "SubDL";
            s.deaf = o.optBoolean("hi");
            s.release = o.optString("release_name");
            if (e != null) { s.season = e.season; s.num = e.num; s.file = s.file * 1000 + e.num; }
            l.add(s);
        }
        java.util.Collections.sort(l, (x, y) -> (x.deaf ? 1 : 0) - (y.deaf ? 1 : 0));
        return l;
    }

    /** The number of a title at IMDb, by its name and year; "" when nobody knows it. */
    String imdb(Play p) throws IOException, JSONException {
        boolean show = p.episode() != null;
        String name = p.item == null ? p.title : p.item.name, plain = Titles.same(name), key = "imdb/" + (show ? 2 : 1) + "/" + plain + "/" + p.year, had = tv.db.info(key, 90L * 86400000);
        if (had != null) return had;
        String id = new Open(tv, tv.c.getAssets()).title(show ? Item.SERIES : Item.MOVIE, name, p.year, null, null).optString("imdb");
        if (!id.matches("tt\\d{5,10}")) return "";
        tv.db.info(key, id);
        return id;
    }

    boolean subtitles() { return !tv.set("os.key", "").isEmpty(); }
    private String os() { return tv.base("os", "https://api.opensubtitles.com/api/v1"); }

    private List<Subs> own(Play p, String lang) throws IOException, JSONException {
        Play.Episode e = p.episode();
        // The service wants its questions in alphabetical order and lower case.
        String q = "?" + (e != null ? "episode_number=" + e.num + "&" : "") + "languages=" + lang + "&order_by=download_count&query=" + Http.enc((p.item == null ? p.title : p.item.name).toLowerCase(java.util.Locale.ROOT)).replace("%20", "+")
                + (e != null ? "&season_number=" + e.season : "") + (e == null && p.year > 0 ? "&year=" + p.year : "");
        JSONArray a = new JSONObject(Http.text(os() + "/subtitles" + q, "Api-Key", tv.set("os.key", ""), "Accept", "application/json")).optJSONArray("data");
        List<Subs> l = new ArrayList<>();
        for (int i = 0; a != null && i < a.length() && l.size() < 12; i++) {
            JSONObject o = a.getJSONObject(i).optJSONObject("attributes");
            JSONArray f = o == null ? null : o.optJSONArray("files");
            if (f == null || f.length() == 0) continue;
            Subs s = new Subs();
            s.file = f.getJSONObject(0).optLong("file_id");
            s.downloads = o.optInt("download_count");
            s.deaf = o.optBoolean("hearing_impaired");
            s.lang = o.optString("language");
            s.release = o.optString("release");
            l.add(s);
        }
        return l;
    }

    String fetch(Subs s, File dir) throws IOException, JSONException {
        if (s.url != null) return save(s.url, s, dir);
        String key = tv.set("os.key", ""), user = tv.set("os.user", ""), pass = tv.set("os.pass", "");
        boolean old = token != null;
        if (token == null && !user.isEmpty() && !pass.isEmpty())
            token = new JSONObject(Http.post(os() + "/login", new JSONObject().put("username", user).put("password", pass).toString(), "Api-Key", key)).optString("token");
        String body = new JSONObject().put("file_id", s.file).put("sub_format", "srt").toString();
        String r;
        try {
            r = token == null ? Http.post(os() + "/download", body, "Api-Key", key) : Http.post(os() + "/download", body, "Api-Key", key, "Authorization", "Bearer " + token);
        } catch (Http.Refused e) {
            if (e.code != 401 || !old) throw e;
            token = null;                                    // it lasts a day: sign in again
            return fetch(s, dir);
        }
        String link = new JSONObject(r).optString("link");
        if (!link.startsWith("http")) throw new IOException("no file");
        return save(link, s, dir);
    }

    private static String save(String link, Subs s, File dir) throws IOException {
        dir.mkdirs();
        File f = new File(dir, s.file + ".srt");
        byte[] b;
        try (java.io.InputStream in = Http.open(link, 20000)) { b = Http.all(in, 4 << 20); }
        if (b.length > 3 && b[0] == 'P' && b[1] == 'K') b = unzip(b, s);
        if (b.length == 0) throw new IOException("empty");
        b = readable(b, s.lang);
        try (FileOutputStream o = new FileOutputStream(f)) { o.write(b); }
        return f.getPath();
    }

    /** The lines for this episode, or the first ones there are. */
    private static byte[] unzip(byte[] zip, Subs s) throws IOException {
        byte[] first = null;
        java.util.regex.Pattern mine = java.util.regex.Pattern.compile("(?i)(?:s0*" + s.season + "[ ._-]*e(?:p)?0*" + s.num + "|\\b0*" + s.season + "x0*" + s.num + ")(?!\\d)");
        int files = 0;
        try (java.util.zip.ZipInputStream in = new java.util.zip.ZipInputStream(new java.io.ByteArrayInputStream(zip), java.nio.charset.StandardCharsets.ISO_8859_1)) {
            for (java.util.zip.ZipEntry e; (e = in.getNextEntry()) != null && files < 200; ) {
                if (e.isDirectory() || !e.getName().toLowerCase(java.util.Locale.ROOT).endsWith(".srt")) continue;
                files++;
                boolean this_ = s.num > 0 && mine.matcher(e.getName()).find();
                if (first != null && !this_) continue;
                byte[] b = Http.all(in, 4 << 20);
                if (this_) return b;
                first = b;
            }
        }
        // A pack without this episode: the lines of another one would be wrong.
        if (first == null || s.num > 0 && files > 1) throw new IOException("not in the file");
        return first;
    }

    /** The player reads UTF-8 only; older files use the alphabet of their language. */
    static byte[] readable(byte[] b, String lang) {
        if (b.length > 1 && ((b[0] & 255) == 0xff && (b[1] & 255) == 0xfe || (b[0] & 255) == 0xfe && (b[1] & 255) == 0xff)) return new String(b, java.nio.charset.StandardCharsets.UTF_16).getBytes(java.nio.charset.StandardCharsets.UTF_8);
        try { java.nio.charset.StandardCharsets.UTF_8.newDecoder().decode(java.nio.ByteBuffer.wrap(b)); return b; } catch (java.nio.charset.CharacterCodingException e) { /* an older alphabet */ }
        try { return new String(b, "ar".equals(lang) ? "windows-1256" : "tr".equals(lang) ? "windows-1254" : "windows-1252").getBytes(java.nio.charset.StandardCharsets.UTF_8); } catch (java.io.UnsupportedEncodingException e) { return b; }
    }

    // ---- Trakt

    private String trakt() { return tv.base("trakt", "https://api.trakt.tv"); }
    boolean traktReady() { return !tv.set("trakt.id", "").isEmpty() && !tv.set("trakt.secret", "").isEmpty(); }
    boolean traktOn() { return !tv.set("trakt.token", "").isEmpty(); }

    /** {device code, code to type, address, seconds between tries, seconds left} */
    String[] traktCode() throws IOException, JSONException {
        JSONObject o = new JSONObject(Http.post(trakt() + "/oauth/device/code", new JSONObject().put("client_id", tv.set("trakt.id", "")).toString()));
        return new String[]{o.getString("device_code"), o.getString("user_code"), o.getString("verification_url"), o.optString("interval", "5"), o.optString("expires_in", "600")};
    }

    /** True once the user has typed the code; false while waiting. */
    boolean traktTry(String device) throws IOException, JSONException {
        try {
            keep(new JSONObject(Http.post(trakt() + "/oauth/device/token", new JSONObject().put("code", device).put("client_id", tv.set("trakt.id", "")).put("client_secret", tv.set("trakt.secret", "")).toString())));
            return true;
        } catch (Http.Refused e) {
            if (e.code == 400 || e.code == 429) return false;
            throw e;
        }
    }

    private void keep(JSONObject o) throws JSONException {
        tv.keep("trakt.token", o.getString("access_token"));
        tv.keep("trakt.refresh", o.optString("refresh_token"));
        tv.keep("trakt.until", System.currentTimeMillis() + o.optLong("expires_in", 86400) * 1000);
    }

    /** One at a time: each renewal uses up the key for the next one. */
    synchronized void renew() throws IOException, JSONException {
        if (Long.parseLong(tv.set("trakt.until", "0")) >= System.currentTimeMillis() + 3600000) return;
        keep(new JSONObject(Http.post(trakt() + "/oauth/token", new JSONObject().put("refresh_token", tv.set("trakt.refresh", "")).put("client_id", tv.set("trakt.id", "")).put("client_secret", tv.set("trakt.secret", ""))
                        .put("redirect_uri", "urn:ietf:wg:oauth:2.0:oob").put("grant_type", "refresh_token").toString())));
    }

    /** Tells Trakt what is being watched. What is one of start, pause, stop. */
    void scrobble(String what, Play p, float percent) {
        tv.own.watch(what, p, percent);
        if (!traktOn() || p.item == null || p.kind == Item.LIVE || tv.me().kids || tv.seeing() != null) return;
        final JSONObject o = new JSONObject();
        try {
            JSONObject t = new JSONObject().put("title", p.item.name);
            if (p.year > 0) t.put("year", p.year);
            Play.Episode e = p.episode();
            if (e == null) o.put("movie", t); else o.put("show", t).put("episode", new JSONObject().put("season", e.season).put("number", e.num));
            o.put("progress", Math.round(percent * 10) / 10.0);
        } catch (JSONException e) {
            return;
        }
        tv.ask(() -> {
            renew();
            return Http.post(trakt() + "/scrobble/" + what, o.toString(), "trakt-api-version", "2", "trakt-api-key", tv.set("trakt.id", ""), "Authorization", "Bearer " + tv.set("trakt.token", ""));
        }, null);
    }

}
