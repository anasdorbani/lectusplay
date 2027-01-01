package dev.couch.browser;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.util.ArrayList;
import java.util.List;

/** Subtitles, which need no key, and Trakt, which works only with the keys the user typed in. */
final class Online {
    private final Tv tv;
    private String token;
    Online(Tv tv) { this.tv = tv; }

    // ---- subtitles

    static final class Subs { long file; int downloads, fps; boolean deaf; String lang, release, url, from; int season, num; }

    /** The codes the open source uses for the languages offered here. */
    private static final java.util.Map<String, String> THREE = new java.util.HashMap<>();
    static { String[] c = {"en", "eng", "fr", "fra fre", "ar", "ara", "es", "spa spn", "de", "deu ger", "it", "ita", "pt-pt", "por pob", "tr", "tur"}; for (int i = 0; i < c.length; i += 2) THREE.put(c[i], c[i + 1]); }

    /** With the user's own OpenSubtitles key that is asked first. Without one, or when it has nothing, a source that is open to everybody. Fps is that of the picture times 1000, or 0. */
    List<Subs> find(Play p, String lang, int fps) throws IOException, JSONException {
        if (subtitles()) try { List<Subs> l = own(p, lang); if (!l.isEmpty()) return l; } catch (IOException | JSONException e) { Tv.log("OpenSubtitles", e); }
        IOException bad = null;
        List<Subs> l = new ArrayList<>();
        try { l.addAll(free(p, lang, fps)); } catch (IOException e) { bad = e; }
        if (subdl()) try { l.addAll(subdl(p, lang)); bad = null; } catch (IOException e) { Tv.log("SubDL", e); if (l.isEmpty()) bad = e; }
        if (l.isEmpty() && bad != null) throw bad;
        return l;
    }

    boolean subdl() { return !tv.set("subdl.key", "").isEmpty(); }

    /** SubDL answers only with a key of the user's own. Its files come zipped, sometimes a whole season in one. */
    private List<Subs> subdl(Play p, String lang) throws IOException, JSONException {
        Play.Episode e = p.episode();
        String id = imdb(p);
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
        java.util.Collections.sort(l, (x, y) -> rank(x, 0) - rank(y, 0));
        return l;
    }

    private String asked = "";
    private JSONArray answer;

    private synchronized List<Subs> free(Play p, String lang, int fps) throws IOException, JSONException {
        Play.Episode e = p.episode();
        String id = imdb(p);
        List<Subs> l = new ArrayList<>();
        if (id.isEmpty()) return l;
        String at = e != null ? "series/" + id + ":" + e.season + ":" + e.num : "movie/" + id;
        if (!at.equals(asked)) {                                      // all languages come at once
            answer = new JSONObject(Http.text(tv.base("subs", "https://opensubtitles-v3.strem.io") + "/subtitles/" + at + ".json")).optJSONArray("subtitles");
            asked = answer == null || answer.length() == 0 ? "" : at;
        }
        List<String> codes = java.util.Arrays.asList(THREE.getOrDefault(lang, lang).split(" "));
        for (int i = 0; answer != null && i < answer.length(); i++) {
            JSONObject o = answer.getJSONObject(i);
            String url = o.optString("url"), name = o.optString("subtitleFileName");
            if (!codes.contains(o.optString("lang")) || !url.startsWith("http")) continue;
            Subs s = new Subs();
            s.url = url;
            s.file = Math.abs((long) url.hashCode());
            s.lang = lang;
            s.fps = o.optInt("fpsMilli");
            s.release = name.replaceAll("(?i)\\.(srt|sub|ass|ssa|vtt)$", "");
            s.deaf = s.release.matches("(?i).*(?:\\b(?:HI|SDH|CC)\\b|hearing).*");
            l.add(s);
        }
        java.util.Collections.sort(l, (a, b) -> rank(a, fps) - rank(b, fps));      // as they came otherwise: the source has the best first
        return new ArrayList<>(l.subList(0, Math.min(15, l.size())));
    }
    /** Lines made for another speed of the picture drift away from the voices. */
    private static int rank(Subs s, int fps) { return (fps > 0 && s.fps > 0 && Math.abs(s.fps - fps) > 100 ? 2 : 0) + (s.deaf ? 1 : 0); }

    /** The number of a title at IMDb, by its name and year; "" when nobody knows it. */
    String imdb(Play p) throws IOException, JSONException {
        boolean show = p.episode() != null;
        String name = p.item == null ? p.title : p.item.name, plain = Titles.same(name), key = "imdb/" + (show ? 2 : 1) + "/" + plain + "/" + p.year, had = tv.db.info(key, 90L * 86400000);
        if (had != null) return had;
        String id = "", second = "";
        IOException bad = null;
        try {
            JSONArray a = new JSONObject(Http.text(tv.base("meta", "https://v3-cinemeta.strem.io") + "/catalog/" + (show ? "series" : "movie") + "/top/search=" + Http.enc(name) + ".json")).optJSONArray("metas");
            for (int i = 0; a != null && i < a.length() && id.isEmpty(); i++) {
                JSONObject o = a.getJSONObject(i);
                String t = o.optString("id"), y = o.optString("releaseInfo");
                if (!t.matches("tt\\d{5,10}") || !Titles.same(o.optString("name")).equals(plain)) continue;
                int year = y.matches("\\d{4}.*") ? Integer.parseInt(y.substring(0, 4)) : 0;
                if (p.year == 0 || year == 0 || Math.abs(year - p.year) < 2) id = t;
                else if (show && second.isEmpty()) second = t;         // services often give the year of the last season
            }
        } catch (IOException e) { bad = e; }
        if (id.isEmpty()) id = second;
        if (id.isEmpty()) try { id = new Open(tv, tv.c.getAssets()).title(show ? Item.SERIES : Item.MOVIE, name, p.year, null, null).optString("imdb"); } catch (IOException e) { if (bad == null) bad = e; }
        if (!id.matches("tt\\d{5,10}")) { if (bad != null) throw bad; return ""; }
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
