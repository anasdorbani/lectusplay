package dev.couch.browser;

import android.util.JsonReader;
import android.util.JsonToken;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.net.DatagramPacket;
import java.net.DatagramSocket;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.InterfaceAddress;
import java.net.NetworkInterface;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Collections;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;

import okhttp3.MediaType;
import okhttp3.Request;
import okhttp3.RequestBody;
import okhttp3.Response;

/** What is asked of a Jellyfin or Emby server, or of the library of LectusPlay Home, which answers as Jellyfin does. The first two are cousins: most questions are the same, some have moved. */
final class Jellyfin {
    static final long TICK = 10000000L;
    /** So many titles are asked for at a time. */
    static final int PAGE = 500;

    static boolean emby(TvDb.Service s) { return s.ids.endsWith("\nemby"); }
    /** Where its questions are asked. */
    static String base(TvDb.Service s) { return s.library() ? s.server + "/media" : s.server; }
    static String me(TvDb.Service s) { if (s.library()) return HomeFilms.me(s); String[] p = s.ids.split("\n"); return p.length > 1 ? p[1] : ""; }

    // ---------------------------------------------------------------- asking

    static String text(TvDb.Service s, String path) throws IOException { HomeWays.enter(s); return Http.text(base(s) + path, Keys.hello(s.pass)); }
    static JSONObject json(TvDb.Service s, String path) throws IOException { return read(text(s, path)); }
    private static JSONObject read(String t) throws IOException { try { return new JSONObject(t); } catch (JSONException e) { throw new IOException("not an answer"); } }
    /** The first of these that the server knows: newer versions moved some answers and dropped the old place later. */
    private static JSONObject either(TvDb.Service s, String now, String before) throws IOException {
        if (emby(s)) return json(s, before);
        try { return json(s, now); } catch (Http.Refused e) { if (e.code != 404 && e.code != 405) throw e; return json(s, before); }
    }

    /** Tells the server something; what it answers, or nothing. */
    static String send(TvDb.Service s, String method, String path, JSONObject body) throws IOException {
        HomeWays.enter(s);
        Request.Builder q;
        try { q = new Request.Builder().url(base(s) + path).header("User-Agent", Http.agent); } catch (IllegalArgumentException e) { throw new IOException("not a usable address"); }
        String[] h = Keys.hello(s.pass);
        for (int i = 0; i < h.length; i += 2) q.header(h[i], h[i + 1]);
        q.method(method, method.equals("GET") ? null : RequestBody.create(body == null ? new byte[0] : body.toString().getBytes(StandardCharsets.UTF_8), body == null ? null : MediaType.parse("application/json")));
        try (Response r = Http.call(q.build(), 20000).execute()) {
            byte[] b = Http.all(r.body().byteStream(), 8 << 20);
            if (r.code() >= 300) throw new Http.Refused(r.code(), "");
            return new String(b, StandardCharsets.UTF_8);
        }
    }

    /** In the viewer's words. */
    static Sync.Problem problem(IOException e, String server) {
        int code = e instanceof Http.Refused ? ((Http.Refused) e).code : 0;
        if (code == 401 || code == 403) return new Sync.Problem("login", "The server no longer knows this TV. Sign in again.", "Sign in again");
        if (code > 0) return new Sync.Problem("server", "The server answered with error " + code + ". Try again in a while.", "Error " + code);
        return new Sync.Problem("server", "No answer from " + Store.host(server) + ". Check that it is on, and your Wi-Fi.");
    }

    // ---------------------------------------------------------------- finding a server

    static final class Found { String name, address, id; boolean emby; }

    /** Where to ask who is there; null for every network this TV is in. */
    static InetSocketAddress[] targets;

    /** Servers at home answer a call to everybody. Takes as long as given, in ms; each is told as soon as it is known. */
    static List<Found> find(int ms, java.util.function.Consumer<Found> on) {
        List<Found> l = new ArrayList<>();
        try (DatagramSocket s = new DatagramSocket()) {
            s.setBroadcast(true);
            List<InetSocketAddress> to = new ArrayList<>();
            if (targets != null) Collections.addAll(to, targets);
            else if (!Tv.trial()) {
                to.add(new InetSocketAddress(InetAddress.getByName("255.255.255.255"), 7359));
                for (NetworkInterface n : Collections.list(NetworkInterface.getNetworkInterfaces())) for (InterfaceAddress a : n.getInterfaceAddresses()) if (a.getBroadcast() != null) to.add(new InetSocketAddress(a.getBroadcast(), 7359));
            }
            long end = Net.now() + ms, again = 0;
            byte[] b = new byte[4096];
            for (long now; (now = Net.now()) < end; ) {
                if (now >= again) {                                  // such calls get lost easily
                    again = now + 900;
                    for (InetSocketAddress a : to) for (String q : new String[]{"Who is JellyfinServer?", "who is EmbyServer?"}) {
                        byte[] m = q.getBytes(StandardCharsets.UTF_8);
                        try { s.send(new DatagramPacket(m, m.length, a)); } catch (IOException e) { /* not on this network */ }
                    }
                }
                s.setSoTimeout((int) Math.max(1, Math.min(end, again) - now));
                DatagramPacket p = new DatagramPacket(b, b.length);
                try { s.receive(p); } catch (java.net.SocketTimeoutException e) { continue; }
                try {
                    JSONObject o = new JSONObject(new String(p.getData(), 0, p.getLength(), StandardCharsets.UTF_8));
                    Found f = new Found();
                    f.id = o.optString("Id"); f.name = o.optString("Name", "Media server"); f.address = o.optString("Address");
                    boolean had = f.id.isEmpty();
                    for (Found x : l) had |= x.id.equals(f.id);
                    // A server in a container often tells an address that only works inside it.
                    String from = "http://" + p.getAddress().getHostAddress() + ":8096";
                    if (f.address.isEmpty()) f.address = from; else if (!Store.host(f.address).startsWith(p.getAddress().getHostAddress())) f.address += " " + from;
                    if (!had) { l.add(f); if (on != null) on.accept(f); }
                } catch (JSONException e) { Tv.log("not a server", e); }
            }
        } catch (IOException e) { Tv.log("nobody can be called here", e); }
        return l;
    }

    // ---------------------------------------------------------------- signing in

    /** What somebody may mean by "192.168.1.5" or "media.example.com". Several, with spaces between them, are tried as they are. */
    static List<String> ways(String typed) {
        List<String> l = new ArrayList<>();
        for (String a : typed.trim().split("[\\s,;]+")) {
            a = a.replaceAll("(?i)(/web(/.*)?|/index\\.html.*|/#.*|\\?.*)$", "").replaceAll("/+$", "");
            if (a.isEmpty()) continue;
            if (a.matches("(?i)https?://.*")) { l.add(a); if (a.matches("(?i)http://[^/:]+")) l.add(a + ":8096"); continue; }
            boolean port = a.matches("[^/]*:\\d+(/.*)?");
            l.add("http://" + a);
            l.add("https://" + a);
            if (!port && a.indexOf('/') < 0) l.add("http://" + a + ":8096");
        }
        return l;
    }

    /** Finds out where the server is and what it is, and puts that into the service. */
    static void meet(TvDb.Service s) throws Sync.Problem {
        List<String> l = ways(s.server);
        if (l.isEmpty()) throw new Sync.Problem("server", "Type the address of your server first.");
        java.util.concurrent.BlockingQueue<Object> q = new java.util.concurrent.LinkedBlockingQueue<>();
        for (String a : l) new Thread(() -> {
            try (Response r = Http.connect(null, a + "/System/Info/Public", 8000, Keys.hello(""))) {
                if (r.code() >= 400) throw new Http.Refused(r.code(), "");
                JSONObject o = new JSONObject(new String(Http.all(r.body().byteStream(), 1 << 20), StandardCharsets.UTF_8));
                if (o.optString("Id").isEmpty() || o.optString("Version").isEmpty()) throw new IOException("something else");
                String at = r.request().url().toString();           // it may have sent us on, such as to https
                q.add(new Object[]{at.replaceAll("(?i)/System/Info/Public.*$", ""), o});
            } catch (IOException | JSONException | RuntimeException e) { q.add(e); }
        }, "address").start();
        boolean other = false;
        try {
            for (int i = 0; i < l.size(); i++) {
                Object o = q.poll(15, java.util.concurrent.TimeUnit.SECONDS);
                if (o == null) break;
                if (!(o instanceof Object[])) { other |= o instanceof Http.Refused || o instanceof JSONException; continue; }
                JSONObject v = (JSONObject) ((Object[]) o)[1];
                s.server = (String) ((Object[]) o)[0];
                s.zone = v.optString("ServerName");
                s.ids = v.optString("Id") + "\n" + (v.has("ProductName") ? "" : "\nemby");
                return;
            }
        } catch (InterruptedException e) { Thread.currentThread().interrupt(); }
        String where = Store.host(l.get(0));
        throw other ? new Sync.Problem("server", where + " answered, but it is not a Jellyfin or Emby server. For Plex, sign in with a code.") : new Sync.Problem("server", "No answer from " + where + ". Check the address, and that the server is on.");
    }

    /** The people the server shows on its own sign-in page. */
    static List<String> people(TvDb.Service s) {
        List<String> l = new ArrayList<>();
        try { JSONArray a = new JSONArray(Http.text(s.server + "/Users/Public", Keys.hello(""))); for (int i = 0; i < a.length(); i++) l.add(a.getJSONObject(i).optString("Name")); } catch (IOException | JSONException e) { Tv.log("people", e); }
        return l;
    }

    /** The password is only for this moment: from then on the key the server gives counts. */
    static void enter(TvDb.Service s, String password) throws Sync.Problem {
        try {
            s.pass = "";
            entered(s, new JSONObject(send(s, "POST", "/Users/AuthenticateByName", new JSONObject().put("Username", s.user.trim()).put("Pw", password))));
        } catch (Http.Refused e) {
            throw e.code == 401 || e.code == 403 || e.code == 400 ? new Sync.Problem("login", "The server does not know this name with this password.") : problem(e, s.server);
        } catch (IOException e) { throw problem(e, s.server);
        } catch (JSONException e) { throw new Sync.Problem("server", "The server gave a strange answer. Try again."); }
    }

    private static void entered(TvDb.Service s, JSONObject o) throws JSONException {
        JSONObject u = o.getJSONObject("User");
        s.kind = "jellyfin";
        s.pass = o.getString("AccessToken");
        s.user = u.getString("Name");
        boolean emby = emby(s);
        s.ids = o.optString("ServerId", s.ids.split("\n")[0]) + "\n" + u.getString("Id") + (emby ? "\nemby" : "");
        s.status = "Active";
        if (s.name.trim().isEmpty()) s.name = s.zone.isEmpty() ? emby ? "Emby" : "Jellyfin" : s.zone;
        s.zone = "";
    }

    /** Six digits for the TV, and what the server knows them by. */
    static final class Code { String code, secret; }

    /** Null when this server has no Quick Connect, or it is switched off. */
    static Code code(TvDb.Service s) {
        if (emby(s)) return null;
        s.pass = "";
        try {
            if (!text(s, "/QuickConnect/Enabled").trim().equalsIgnoreCase("true")) return null;
            String t;
            try { t = send(s, "POST", "/QuickConnect/Initiate", null); } catch (Http.Refused e) { if (e.code != 405 && e.code != 404) throw e; t = text(s, "/QuickConnect/Initiate"); }
            JSONObject o = new JSONObject(t);
            Code c = new Code();
            c.code = o.getString("Code"); c.secret = o.getString("Secret");
            return c;
        } catch (IOException | JSONException e) { Tv.log("no quick connect", e); return null; }
    }

    /** Whether somebody has said yes to the code. Then the service is ready to be added. */
    static boolean agreed(TvDb.Service s, Code c) throws IOException, Sync.Problem {
        JSONObject o = json(s, "/QuickConnect/Connect?secret=" + Http.enc(c.secret));
        if (!o.optBoolean("Authenticated")) return false;
        try { entered(s, new JSONObject(send(s, "POST", "/Users/AuthenticateWithQuickConnect", new JSONObject().put("Secret", c.secret)))); } catch (JSONException e) { throw new Sync.Problem("server", "The server gave a strange answer. Try again."); }
        return true;
    }

    /** Whether the key still counts. */
    static void check(TvDb.Service s) throws Sync.Problem {
        if (s.plex()) try { Plex.check(s); } catch (IOException e) { throw problem(e, s.server); }
        else try {
            JSONObject o = either(s, "/Users/Me", "/Users/" + me(s));
            if (!o.optString("Id").isEmpty() && !o.optString("Id").equals(me(s))) throw new Sync.Problem("login", "The server knows this TV as somebody else. Sign in again.");
        } catch (IOException e) { throw problem(e, s.server); }
        Status t = Http.meter.get();
        if (t != null) t.signed(s);
    }

    /** The key is given back, so that the TV is gone from the server's list of devices. */
    static void leave(TvDb.Service s) { try { send(s, "POST", "/Sessions/Logout", null); } catch (IOException e) { Tv.log("logout", e); } }

    // ---------------------------------------------------------------- lists

    /** Folder: what its titles are grouped by here. */
    static final class Shelf { String id, name, type, folder; }

    static List<Shelf> shelves(TvDb.Service s) throws IOException {
        JSONArray a = either(s, "/UserViews?userId=" + me(s), "/Users/" + me(s) + "/Views").optJSONArray("Items");
        List<Shelf> l = new ArrayList<>();
        for (int i = 0; a != null && i < a.length(); i++) {
            JSONObject o = a.optJSONObject(i);
            Shelf x = new Shelf();
            x.id = o.optString("Id"); x.folder = o.optString("LectusFolder", x.id); x.name = o.optString("Name"); x.type = o.isNull("CollectionType") ? "" : o.optString("CollectionType").toLowerCase(Locale.ROOT);
            l.add(x);
        }
        return l;
    }

    private static String kinds(Shelf x, byte kind) {
        switch (x.type) {
            case "movies": return kind == Item.MOVIE ? "Movie" : null;
            case "tvshows": return kind == Item.SERIES ? "Series" : null;
            case "homevideos": return kind == Item.MOVIE ? "Movie,Video" : null;
            case "musicvideos": return kind == Item.MOVIE ? "MusicVideo" : null;
            case "": case "mixed": case "folders": case "unknown": return kind == Item.MOVIE ? "Movie,Video" : "Series";
            default: return null;                                    // music, books, collections of what is on the other shelves
        }
    }

    interface Row { void on(Map<String, String> r) throws IOException; }

    /** Reads a long list piece by piece, one entry at a time. What is inside an entry gets a name like "UserData.Played". */
    static int pages(TvDb.Service s, String path, int most, Row on) throws IOException {
        int n = 0;
        for (int total = Integer.MAX_VALUE; n < total && n < most; ) {
            int[] got = {0, -1};
            HomeWays.enter(s);
            try (JsonReader r = new JsonReader(new InputStreamReader(Http.open(base(s) + path + "&StartIndex=" + n + "&Limit=" + Math.min(PAGE, most - n), 60000, Keys.hello(s.pass)), StandardCharsets.UTF_8))) {
                r.beginObject();
                while (r.hasNext()) {
                    String k = r.nextName();
                    if (k.equals("Items")) { r.beginArray(); Map<String, String> m = new HashMap<>(); while (r.hasNext()) { m.clear(); entry(r, "", m); on.on(m); got[0]++; } r.endArray(); }
                    else if (k.equals("TotalRecordCount") && r.peek() == JsonToken.NUMBER) got[1] = r.nextInt();
                    else r.skipValue();
                }
            } catch (IllegalStateException | NumberFormatException e) { throw new IOException("not a list", e); }
            n += got[0];
            if (got[0] == 0 || got[0] < PAGE && got[1] <= n) break;
            if (got[1] > 0) total = got[1];
        }
        return n;
    }

    private static final Set<String> INSIDE = new HashSet<>(java.util.Arrays.asList("UserData", "ImageTags", "ProviderIds"));
    private static void entry(JsonReader r, String front, Map<String, String> m) throws IOException {
        r.beginObject();
        while (r.hasNext()) {
            String k = r.nextName();
            JsonToken t = r.peek();
            if (t == JsonToken.STRING || t == JsonToken.NUMBER) m.put(front + k, r.nextString());
            else if (t == JsonToken.BOOLEAN) m.put(front + k, r.nextBoolean() ? "1" : "0");
            else if (t == JsonToken.BEGIN_OBJECT && INSIDE.contains(k)) entry(r, k + ".", m);
            else if (t == JsonToken.BEGIN_ARRAY && (k.equals("Genres") || k.equals("BackdropImageTags") || k.equals("LectusFolders"))) {
                StringBuilder b = new StringBuilder();
                r.beginArray();
                while (r.hasNext()) if (r.peek() == JsonToken.STRING) b.append(b.length() > 0 ? ", " : "").append(r.nextString()); else r.skipValue();
                r.endArray();
                m.put(k, b.toString());
            } else r.skipValue();
        }
        r.endObject();
    }

    static int number(String s) { try { return s == null ? 0 : (int) Double.parseDouble(s); } catch (NumberFormatException e) { return 0; } }
    private static long ticks(String s) { try { return s == null ? 0 : Long.parseLong(s) / TICK; } catch (NumberFormatException e) { return 0; } }
    /** "2026-12-28T20:15:00.0000000Z" */
    static long when(String s) { if (s == null || s.startsWith("0001")) return 0; String d = s.replaceAll("\\D", ""); return d.length() < 14 ? 0 : Sync.time(d.substring(0, 14)); }
    private static int quality(int width) { return width >= 3000 ? 4 : width >= 1700 ? 3 : width >= 1200 ? 2 : width > 0 ? 1 : 0; }
    private static String image(TvDb.Service s, Map<String, String> r) {
        String t = r.get("ImageTags.Primary");
        return t == null ? null : base(s) + "/Items/" + r.get("Id") + "/Images/Primary?maxWidth=480&quality=90&tag=" + t;
    }

    private static String wide(TvDb.Service s, Map<String, String> r) {
        String t = r.get("BackdropImageTags");
        return t == null || t.isEmpty() ? null : wide(s, r.get("Id"), t.split(", ")[0]);
    }
    private static String wide(TvDb.Service s, String id, String tag) { return base(s) + "/Items/" + id + "/Images/Backdrop/0?maxWidth=1280&quality=85&tag=" + tag; }
    /** The wide picture that came with the lists, or null. Such a title has no address of its own, so it is kept in that place. */
    static String wide(Tv tv, Item t) {
        for (Item v = t; v != null; v = v.next) {
            TvDb.Service s = tv.service(v.service);
            String u = s == null || !s.speaks() || v.kind == Item.LIVE ? null : tv.db.more(v.id)[2];
            if (u != null) return u;
        }
        return null;
    }

    /** Where somebody is in a film or an episode, as the server has it. */
    static final class Place { String id, show, title; int season, num, pos, len; boolean done; long time; }
    static Place place(Map<String, String> r) {
        Place p = new Place();
        p.id = r.get("Id"); p.show = r.get("SeriesId"); p.title = r.get("Name");
        p.season = number(r.get("ParentIndexNumber")); p.num = number(r.get("IndexNumber"));
        p.pos = (int) ticks(r.get("UserData.PlaybackPositionTicks")); p.len = (int) ticks(r.get("RunTimeTicks"));
        p.done = "1".equals(r.get("UserData.Played"));
        p.time = when(r.get("UserData.LastPlayedDate"));
        return p;
    }

    /** A name somebody has looked after stays as it is; the name of a file is read like those of other services. */
    private static Titles.Name name(TvDb.Service s, Map<String, String> r, byte kind) {
        String raw = r.get("Name").trim();
        int year = number(r.get("ProductionYear"));
        if (year == 0 && !s.library()) return Titles.safe(raw, kind);
        Titles.Name n = new Titles.Name();
        n.title = raw.endsWith("(" + year + ")") && raw.length() > 6 ? raw.substring(0, raw.length() - 6).trim() : raw;
        n.year = year;
        return n;
    }

    /** Everything of one kind. Places of films come along, for whoever wants them. */
    static void list(TvDb.Service s, List<Shelf> shelves, byte kind, Sync.Writer w, Sync.Progress p, List<Place> places) throws IOException {
        final int from = s.library() ? 0 : w.count;
        if (kind == Item.LIVE) {
            boolean live = false;
            for (Shelf x : shelves) live |= x.type.equals("livetv");
            if (!live) return;
            w.cat(kind, "live", "Live TV");
            pages(s, "/LiveTv/Channels?userId=" + me(s) + "&EnableUserData=false", 20000, r -> {
                if (r.get("Name") == null || r.get("Id") == null || "Radio".equals(r.get("ChannelType"))) return;
                String no = r.get("ChannelNumber") != null ? r.get("ChannelNumber") : r.get("Number");
                w.put(kind, r.get("Id"), Titles.safe(r.get("Name"), kind), "live", image(s, r), 0, 0, false, number(no == null ? null : no.replace('-', '.')), 0, r.get("Id"), null, null, null, null);
                p.count(w.count - from);
            });
            return;
        }
        Set<String> had = new HashSet<>();                           // the same film can stand on two shelves
        List<String> more = new ArrayList<>();
        Map<String, String[]> of = new HashMap<>();
        for (Shelf x : shelves) {
            String kinds = kinds(x, kind);
            if (kinds == null) continue;
            w.cat(kind, x.folder, x.name);
            pages(s, "/Items?userId=" + me(s) + "&ParentId=" + x.id + "&Recursive=true&IncludeItemTypes=" + kinds + "&SortBy=SortName&SortOrder=Ascending&EnableImageTypes=Primary,Backdrop&ImageTypeLimit=1"
                    + "&Fields=Overview,Genres,DateCreated,DateLastMediaAdded,ProductionYear,CommunityRating,OfficialRating,Width,Height,MediaSourceCount,PrimaryImageAspectRatio,ProviderIds", 1000000, r -> {
                String id = r.get("Id");
                if (id == null || r.get("Name") == null || r.get("Name").trim().isEmpty() || !had.add(id)) return;
                Titles.Name n = name(s, r, kind);
                if (n.quality == 0) n.quality = quality(number(r.get("Width")));
                long added = when(kind == Item.SERIES && r.get("DateLastMediaAdded") != null ? r.get("DateLastMediaAdded") : r.get("DateCreated")) / 1000;
                String rating = r.get("CommunityRating"), about = Sync.about(r.get("Overview"), null, null);
                boolean adult = "XXX".equalsIgnoreCase(r.get("OfficialRating"));
                float stars = 0;
                try { if (rating != null) stars = Float.parseFloat(rating); } catch (NumberFormatException ignored) { }
                if (kind == Item.MOVIE && number(r.get("MediaSourceCount")) > 1) { more.add(id); of.put(id, new String[]{n.title, "" + n.year, x.folder, image(s, r), "" + stars, "" + added, r.get("Genres"), about, adult ? "1" : "", r.get("OfficialRating"), wide(s, r), r.get("ProviderIds.Tmdb")}); }      // it says later which is which
                else { w.also = also(r.get("LectusFolders"), x.folder); w.age = age(s, r.get("OfficialRating")); w.work = work(r.get("ProviderIds.Tmdb")); edition(n, r.get("LectusEdition")); w.put(kind, called(s, r, kind), n, x.folder, image(s, r), stars, added, adult, 0, 0, null, r.get("Genres"), r.get("Container"), wide(s, r), about); }
                if (places != null && kind == Item.MOVIE && ("1".equals(r.get("UserData.Played")) || ticks(r.get("UserData.PlaybackPositionTicks")) > 0)) places.add(place(r));
                p.count(w.count + more.size() - from);
            });
        }
        // A film in several files is several versions, like everywhere else in the app.
        for (int i = 0; i < more.size(); i += 40) {
            JSONArray a = json(s, "/Items?userId=" + me(s) + "&Fields=MediaSources&Ids=" + String.join(",", more.subList(i, Math.min(more.size(), i + 40)))).optJSONArray("Items");
            Set<String> came = new HashSet<>();
            for (int k = 0; a != null && k < a.length(); k++) {
                JSONObject o = a.optJSONObject(k);
                String id = o.optString("Id"), f[] = of.get(id);
                if (f == null || !came.add(id)) continue;
                JSONArray files = o.optJSONArray("MediaSources");
                for (int m = 0; files != null && m < Math.max(1, files.length()); m++) {
                    String[] v = f;
                    JSONObject file = files.optJSONObject(m);
                    String in = file == null || !s.library() ? "" : file.optString("LectusFolder");
                    if (!in.isEmpty()) { v = f.clone(); v[2] = in; for (Shelf x : shelves) if (x.folder.equals(in)) w.cat(kind, in, x.name); }       // each version goes by its own folder
                    version(w, s, id, v, file, m == 0);
                }
            }
            for (String id : more.subList(i, Math.min(more.size(), i + 40))) if (!came.contains(id)) version(w, s, id, of.get(id), null, true);
        }
    }

    /** The other folders a show lies in, each between two line breaks. */
    private static String also(String all, String but) {
        StringBuilder b = new StringBuilder();
        if (all != null) for (String f : all.split(", ")) if (!f.isEmpty() && !f.equals(but)) b.append('\n').append(f).append('\n');
        return b.length() == 0 ? null : b.toString();
    }
    private static Integer age(TvDb.Service s, String mark) { return s.library() ? Ages.home(mark) : Ages.of(mark); }
    private static Integer work(String tmdb) { int n = number(tmdb); return n > 0 ? n : null; }
    /** "Director's cut": always told, whatever else sets the versions apart. */
    private static void edition(Titles.Name n, String name) { if (name != null && !name.isEmpty()) { n.tag = name; n.extra |= Titles.EDITION; } }
    private static String some(String s, String or) { return s == null || s.isEmpty() ? or : s; }

    /** What the apps call it. In a library of Home that is what 0.3.0 called it, so every place in it is found again: the first 16 digits, for a show its tidy name. */
    private static String called(TvDb.Service s, Map<String, String> r, byte kind) { return kind == Item.SERIES && s.library() ? some(r.get("LectusId"), brief(s, r.get("Id"))) : brief(s, r.get("Id")); }
    static String brief(TvDb.Service s, String id) { return s.library() ? brief(id) : id; }
    /** A number of Home's own library, as this TV keeps it. */
    static String brief(String id) { return id.length() > 16 ? id.replace("-", "").substring(0, 16) : id; }

    /** A film or show of an answer as the lists call it, without the service: "1:34088c9357d2c4ea". Null for anything else. */
    static String key(TvDb.Service s, JSONObject o) {
        String id = Play.text(o, "Id"), type = Play.text(o, "Type"), own = Play.text(o, "LectusId");
        if (id.isEmpty() || !type.matches("Movie|Video|Series")) return null;
        return type.equals("Series") ? Item.SERIES + ":" + (s.library() && !own.isEmpty() ? own : brief(s, id)) : Item.MOVIE + ":" + brief(s, id);
    }

    /** The number of a title and of its file, as this server wants them. In a library every file is a version with a number of its own, which leads to the film as well. */
    static String film(TvDb.Service s, String xid) { return s.library() ? Http.enc(xid) : film(xid); }
    static String file(TvDb.Service s, String xid) { return s.library() ? xid : file(xid); }

    /** The number of the film, without that of the file. */
    static String film(String xid) { int i = xid.indexOf('.'); return i < 0 ? xid : xid.substring(0, i); }
    /** The number of the file, or nothing for the first. */
    static String file(String xid) { int i = xid.indexOf('.'); return i < 0 ? "" : xid.substring(i + 1); }

    /** The first file goes by the number of the film; the others are called "film.file". */
    private static void version(Sync.Writer w, TvDb.Service s, String id, String[] f, JSONObject file, boolean first) {
        if (file == null && !first) return;
        Titles.Name n = new Titles.Name();
        n.title = f[0]; n.year = Integer.parseInt(f[1]);
        if (file != null) {
            JSONObject v = picture(file);
            Titles.Name said = Titles.safe(f[0] + " " + file.optString("Name").replace(f[0], "").replaceAll("[()]", " "), Item.MOVIE);
            n.lang = said.lang; n.extra = said.extra & ~Titles.GUESS;
            n.quality = v == null ? said.quality : quality(v.optInt("Width"));
            if (v != null && !v.optString("VideoRange", "SDR").equals("SDR")) n.extra |= v.optString("VideoRangeType").startsWith("DOVI") ? Titles.DOLBY : Titles.HDR;
            n.tag = said.tag;
            edition(n, file.optString("LectusEdition"));
        }
        w.age = age(s, f[9]);
        w.work = work(f[11]);
        w.put(Item.MOVIE, first && (file == null || !s.library()) ? brief(s, id) : s.library() ? brief(s, file.optString("Id")) : id + "." + file.optString("Id"), n, f[2], f[3], Float.parseFloat(f[4]), Long.parseLong(f[5]), !f[8].isEmpty(), 0, 0, null, f[6], file == null ? null : file.optString("Container"), f[10], f[7]);
    }

    static JSONObject picture(JSONObject source) {
        JSONArray a = source.optJSONArray("MediaStreams");
        for (int i = 0; a != null && i < a.length(); i++) if ("Video".equals(a.optJSONObject(i).optString("Type"))) return a.optJSONObject(i);
        return null;
    }

    /** What this person has begun or seen on any device: what is going on now, then the latest that were finished. */
    static List<Place> places(TvDb.Service s, int most) throws IOException {
        List<Place> l = new ArrayList<>();
        String what = "&Recursive=true&EnableImages=false&IncludeItemTypes=Movie,Episode,Video&SortBy=DatePlayed&SortOrder=Descending";
        Set<String> had = new HashSet<>();
        Row on = r -> { Place p = place(r); if (p.id != null && had.add(p.id)) l.add(p); };
        pages(s, "/Items?userId=" + me(s) + "&Filters=IsResumable" + what, most, on);
        pages(s, "/Items?userId=" + me(s) + "&Filters=IsPlayed" + what, most, on);
        return l;
    }

    // ---------------------------------------------------------------- guide

    interface Show { void on(String channel, long start, long stop, String title, String text); }

    static void guide(TvDb.Service s, List<String> channels, long from, long to, Show on) throws IOException {
        for (int i = 0; i < channels.size(); i += 20) {
            pages(s, "/LiveTv/Programs?userId=" + me(s) + "&ChannelIds=" + String.join(",", channels.subList(i, Math.min(channels.size(), i + 20))) + "&MinEndDate=" + iso(from) + "&MaxStartDate=" + iso(to)
                    + "&SortBy=StartDate&EnableImages=false&EnableUserData=false&Fields=Overview", 100000, r -> {
                long a = when(r.get("StartDate")), b = when(r.get("EndDate"));
                if (r.get("ChannelId") == null || a == 0 || b <= a) return;
                String title = r.get("Name") == null ? "" : r.get("Name"), part = r.get("EpisodeTitle");
                on.on(r.get("ChannelId").toLowerCase(Locale.ROOT), a, b, part == null || part.isEmpty() || part.equals(title) ? title : title + ": " + part, Sync.clip(r.get("Overview"), 400));
            });
        }
    }

    private static String iso(long t) {
        java.text.SimpleDateFormat f = new java.text.SimpleDateFormat("yyyy-MM-dd'T'HH:mm:ss'Z'", Locale.US);
        f.setTimeZone(java.util.TimeZone.getTimeZone("UTC"));
        return Http.enc(f.format(new java.util.Date(t)));
    }

    // ---------------------------------------------------------------- one title

    static JSONObject item(TvDb.Service s, String id) throws IOException { return either(s, "/Items/" + id + "?userId=" + me(s) + (s.library() ? "&fields=LectusMarks,LectusAwards" : ""), "/Users/" + me(s) + "/Items/" + id); }

    /** The details in the shape the rest of the app reads. */
    static JSONObject info(TvDb.Service s, Item t) throws IOException, JSONException {
        String id = film(s, t.xid);
        JSONObject o = item(s, id), i = new JSONObject();
        i.put("plot", Play.text(o, "Overview")).put("genre", names(o.optJSONArray("Genres"), null, 4)).put("duration_secs", o.optLong("RunTimeTicks") / TICK);
        i.put("director", names(o.optJSONArray("People"), "Director", 2)).put("cast", names(o.optJSONArray("People"), "Actor", 8));
        JSONArray wide = o.optJSONArray("BackdropImageTags"), trailers = o.optJSONArray("RemoteTrailers");
        if (wide != null && wide.length() > 0) i.put("backdrop_path", new JSONArray().put(wide(s, o.optString("Id", id), wide.optString(0))));
        for (int k = 0; trailers != null && k < trailers.length(); k++) {
            java.util.regex.Matcher m = java.util.regex.Pattern.compile("(?:v=|youtu\\.be/|embed/)([\\w-]{11})").matcher(trailers.optJSONObject(k).optString("Url"));
            if (m.find()) { i.put("youtube_trailer", m.group(1)); break; }
        }
        Told.add(s, o, i);
        JSONObject ids = o.optJSONObject("ProviderIds");
        if (ids != null) i.put("tmdb_id", ids.optString("Tmdb"));
        JSONObject r = new JSONObject().put("info", i);
        if (t.kind == Item.SERIES) r.put("episodes", episodes(s, id)); else parts(s, id, o, i);
        return r;
    }

    private static String names(JSONArray a, String type, int most) {
        StringBuilder b = new StringBuilder();
        int n = 0;
        for (int i = 0; a != null && i < a.length() && n < most; i++) {
            JSONObject o = a.optJSONObject(i);
            if (type != null && (o == null || !type.equals(o.optString("Type")))) continue;
            b.append(n++ > 0 ? ", " : "").append(o == null ? a.optString(i) : o.optString("Name"));
        }
        return b.toString();
    }

    private static JSONObject episodes(TvDb.Service s, String show) throws IOException, JSONException {
        JSONObject all = new JSONObject();
        pages(s, "/Shows/" + show + "/Episodes?userId=" + me(s) + "&Fields=Overview,DateCreated&IsMissing=false", 20000, r -> {
            if (r.get("Id") == null || "Virtual".equals(r.get("LocationType"))) return;       // known, but not there
            try {
                int season = number(r.get("ParentIndexNumber"));
                JSONObject f = new JSONObject().put("duration_secs", ticks(r.get("RunTimeTicks"))).put("rating", r.get("CommunityRating")).put("plot", r.get("Overview")).put("movie_image", image(s, r)).put("air_date", r.get("PremiereDate") == null ? null : r.get("PremiereDate").substring(0, Math.min(10, r.get("PremiereDate").length())));
                JSONObject e = new JSONObject().put("id", brief(s, r.get("Id"))).put("title", r.get("Name")).put("season", season).put("episode_num", number(r.get("IndexNumber"))).put("container_extension", r.get("Container")).put("added", "" + when(r.get("DateCreated")) / 1000).put("info", f);
                Place p = place(r);
                if (!s.library() && (p.pos > 0 || p.done)) e.put("place", new JSONArray().put(p.pos).put(p.len).put(p.done).put(p.time));
                String k = "" + season;
                if (!all.has(k)) all.put(k, new JSONArray());
                all.getJSONArray(k).put(e);
            } catch (JSONException e) { throw new IOException(e); }
        });
        return all;
    }

    /** The places the episodes came with. */
    static List<Place> places(JSONObject info, String show) {
        List<Place> l = new ArrayList<>();
        JSONObject all = info.optJSONObject("episodes");
        if (all != null) for (java.util.Iterator<String> i = all.keys(); i.hasNext(); ) {
            JSONArray a = all.optJSONArray(i.next());
            for (int k = 0; a != null && k < a.length(); k++) {
                JSONObject e = a.optJSONObject(k);
                JSONArray at = e.optJSONArray("place");
                Place p = new Place();
                p.id = e.optString("id"); p.show = show; p.title = e.optString("title"); p.season = e.optInt("season"); p.num = e.optInt("episode_num");
                JSONObject f = e.optJSONObject("info");
                p.len = f == null ? 0 : f.optInt("duration_secs");
                if (at != null) { p.pos = at.optInt(0); p.done = at.optBoolean(2); p.time = at.optLong(3); }
                l.add(p);
            }
        }
        return l;
    }

    /** Where the intro, the recap and the credits are, added to what is known of a film or an episode. */
    static void parts(TvDb.Service s, String id, JSONObject item, JSONObject to) throws JSONException {
        if (emby(s)) {
            JSONArray a = item == null ? null : item.optJSONArray("Chapters");
            for (int i = 0; a != null && i < a.length(); i++) {
                JSONObject c = a.optJSONObject(i);
                String k = c.optString("MarkerType"), at = "" + c.optLong("StartPositionTicks") / TICK;
                if (k.equals("IntroStart")) to.put("intro_start", at); else if (k.equals("IntroEnd")) to.put("intro_end", at); else if (k.equals("CreditsStart")) to.put("credits_start", at);
            }
            return;
        }
        try {
            JSONArray a = json(s, "/MediaSegments/" + id).optJSONArray("Items");
            for (int i = 0; a != null && i < a.length(); i++) {
                JSONObject c = a.optJSONObject(i);
                if (!c.optString("Type").matches("Intro|Recap|Outro")) continue;
                String k = c.optString("Type").equals("Outro") ? "credits" : c.optString("Type").toLowerCase(Locale.ROOT);
                to.put(k + "_start", "" + c.optLong("StartTicks") / TICK).put(k + "_end", "" + c.optLong("EndTicks") / TICK);
            }
        } catch (IOException e) { Tv.log("no segments", e); }         // servers before 10.10 do not have them
    }

    static List<Parts.Chapter> chapters(JSONObject item) {
        List<Parts.Chapter> l = new ArrayList<>();
        JSONArray a = item.optJSONArray("Chapters");
        for (int i = 0; a != null && i < a.length(); i++) if (!a.optJSONObject(i).optString("Name").isEmpty()) l.add(new Parts.Chapter(a.optJSONObject(i).optLong("StartPositionTicks") / 10000, -1, a.optJSONObject(i).optString("Name")));
        return l;
    }

    // ---------------------------------------------------------------- telling

    /** Seen or not, and the place to go on from. */
    static void mark(TvDb.Service s, String id, int pos, boolean done) throws IOException {
        String u = me(s);
        if (!done) either(s, "DELETE", "/UserPlayedItems/" + id + "?userId=" + u, "/Users/" + u + "/PlayedItems/" + id, null);
        else either(s, "POST", "/UserPlayedItems/" + id + "?userId=" + u, "/Users/" + u + "/PlayedItems/" + id, null);
        if (done || pos <= 0) return;
        try { either(s, "POST", "/UserItems/" + id + "/UserData?userId=" + u, "/Users/" + u + "/Items/" + id + "/UserData", new JSONObject().put("PlaybackPositionTicks", pos * TICK).put("Played", false)); } catch (JSONException e) { throw new IOException(e); }
    }

    private static void either(TvDb.Service s, String method, String now, String before, JSONObject body) throws IOException {
        if (!emby(s)) try { send(s, method, now, body); return; } catch (Http.Refused e) { if (e.code != 404 && e.code != 405) throw e; }
        send(s, method, before, body);
    }
}
