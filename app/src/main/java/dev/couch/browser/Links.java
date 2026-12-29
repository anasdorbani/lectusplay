package dev.couch.browser;

import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.util.Locale;

import okhttp3.Response;

/** Single links to a film or a channel. All of them together are one small playlist, kept like a service of its own. */
final class Links {
    private Links() { }

    static final class Look { boolean film, list; String name = "", url; }

    /** Opens the link for a moment to see what it is. Off the screen's thread. */
    static Look look(String typed) throws Sync.Problem {
        String url = typed.trim();
        if (!url.matches("(?i)https?://\\S+")) { if (url.isEmpty() || url.contains("://") || url.matches(".*\\s.*") || !url.contains(".")) throw new Sync.Problem("server", "Type a link that begins with http:// or https://."); url = "http://" + url; }
        Look l = new Look();
        l.url = url;
        String path = url.replaceAll("[?#].*$", "").replaceAll("/+$", ""), last = android.net.Uri.decode(path.substring(path.lastIndexOf('/') + 1));
        l.name = Titles.safe(last.isEmpty() ? Store.host(url) : last.replaceAll("(.)\\.\\w{2,4}$", "$1").replace('_', ' '), Item.MOVIE).title;
        try (Response r = Http.connect(null, url, 12000, "Accept", "*/*")) {
            if (r.code() >= 400) throw new Sync.Problem("server", "That link answered with error " + r.code() + ". Check it, or try again later.");
            String type = String.valueOf(r.header("Content-Type")).toLowerCase(Locale.ROOT), t = start(r);
            if (t.startsWith("#EXTM3U")) {
                if (!t.contains("#EXT-X-")) { l.list = true; return l; }
                l.film = ends(r.request().url().toString(), t);
            } else if (type.contains("html") || t.trim().toLowerCase(Locale.ROOT).matches("(?s)<(!doctype html|html).*")) throw new Sync.Problem("server", "That is a web page. This needs the link of the film or channel itself.");
            else l.film = path.matches("(?i).*\\.(mkv|mp4|avi|mov|m4v|webm|wmv|flv|mpd)") || r.header("Content-Length") != null || r.header("Content-Range") != null;
        } catch (IOException | IllegalArgumentException e) { throw new Sync.Problem("server", "No answer from " + Store.host(url) + ". Check the link and your Wi-Fi."); }
        return l;
    }

    private static String start(Response r) throws IOException {
        InputStream in = r.body().byteStream();
        byte[] b = new byte[65536];
        int n = in.read(b);
        if (n > 6 && new String(b, 0, 7, StandardCharsets.UTF_8).equals("#EXTM3U")) for (int k; n < b.length && (k = in.read(b, n, b.length - n)) > 0; ) n += k;
        return n <= 0 ? "" : new String(b, 0, n, StandardCharsets.UTF_8);
    }

    /** A list of short pieces that has an end is a film. */
    private static boolean ends(String url, String t) {
        if (t.contains("#EXT-X-ENDLIST") || t.contains("PLAYLIST-TYPE:VOD")) return true;
        if (!t.contains("#EXT-X-STREAM-INF")) return false;
        for (String x : t.split("\n")) if (!x.trim().isEmpty() && !x.startsWith("#")) try {
            String to = new java.net.URL(new java.net.URL(url), x.trim()).toString();
            String part = Http.text(to);
            return part.contains("#EXT-X-ENDLIST") || part.contains("PLAYLIST-TYPE:VOD");
        } catch (IOException e) { return false; }
        return false;
    }

    static String key(String url) { return Integer.toHexString(url.hashCode()); }

    private static TvDb.Service own(Tv tv) { for (TvDb.Service s : tv.services) if (s.link()) return s.copy(); return null; }

    /** The service with this link in it, to be given to Tv.add. */
    static TvDb.Service with(Tv tv, Look l, String name) {
        TvDb.Service s = own(tv);
        if (s == null) { s = new TvDb.Service(); s.kind = "link"; s.name = "Links"; }
        s.server = without(s.server, key(l.url)) + line(l.url, name, l.film);
        return s;
    }

    private static String without(String list, String xid) {
        StringBuilder b = new StringBuilder();
        String front = "";
        for (String x : list.split("\n")) {
            if (x.trim().isEmpty()) continue;
            if (x.startsWith("#EXTINF")) { front = x + "\n"; continue; }
            if (!key(x.trim()).equals(xid)) b.append(front).append(x).append('\n');
            front = "";
        }
        return b.toString();
    }

    /** For the other devices, and back: [{name, url, live}]. */
    static org.json.JSONArray all(String list) throws org.json.JSONException {
        org.json.JSONArray a = new org.json.JSONArray();
        String front = "";
        for (String x : list.split("\n")) {
            if (x.startsWith("#EXTINF")) front = x;
            else if (!x.trim().isEmpty() && !x.startsWith("#")) { a.put(new org.json.JSONObject().put("name", front.substring(front.indexOf(',') + 1)).put("url", x.trim()).put("live", !front.contains("tvg-type=\"movie\""))); front = ""; }
        }
        return a;
    }
    static String list(org.json.JSONArray a) {
        StringBuilder b = new StringBuilder();
        for (int i = 0; a != null && i < a.length(); i++) {
            org.json.JSONObject o = a.optJSONObject(i);
            String url = o == null ? "" : o.optString("url").trim();
            if (url.matches("(?i)https?://\\S+")) b.append(line(url, o.optString("name"), !o.optBoolean("live")));
        }
        return b.toString();
    }
    private static String line(String url, String name, boolean film) { return "#EXTINF:-1 tvg-type=\"" + (film ? "movie" : "live") + "\" group-title=\"Links\"," + name.replaceAll("[\\r\\n]+", " ").trim() + "\n" + url + "\n"; }

    static int count(TvDb.Service s) { int n = 0; for (String x : s.server.split("\n")) if (!x.isEmpty() && !x.startsWith("#")) n++; return n; }

    /** Takes one out; the last one takes the service with it. */
    static void remove(Tv tv, Item t, Runnable then) {
        TvDb.Service s = own(tv);
        if (s == null) return;
        s.server = without(s.server, t.xid);
        if (count(s) == 0) tv.remove(s, then); else tv.add(s, (x, why) -> then.run());
    }
}
