package dev.couch.browser;

import org.json.JSONException;
import org.json.JSONObject;

import java.io.IOException;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;

/** One stream of a channel for everybody at home: LectusPlay Home fetches it once, and the service sees one screen (docs/home.md, "One screen for everybody"). The admin turns it on for a service. */
final class Shared {
    private static final String HOST = "http://shared.invalid/";
    /** Where each of them plays without Home. */
    private static final Map<String, String> direct = new ConcurrentHashMap<>();
    /** Until when Home is left alone, after it did not answer. */
    private static volatile long rest;
    static void forget() { direct.clear(); rest = 0; }

    static boolean on(Tv tv, TvDb.Service s) {
        if (s.sid.isEmpty() || !tv.home.joined()) return false;
        Records.Rec r = tv.home.records.get("share|" + s.sid);
        return r != null && r.v != null && r.json().optBoolean("on");
    }
    static void set(Tv tv, TvDb.Service s, boolean on) { try { tv.home.records.put(java.util.Collections.singletonMap("share|" + s.sid, on ? new JSONObject().put("on", true) : null)); } catch (JSONException e) { throw new IllegalStateException(e); } }
    /** Only Home can do it, with those, and only the admin chooses. */
    static boolean can(Tv tv, TvDb.Service s) { return tv.home.joined() && tv.isAdmin() && !s.sid.isEmpty() && (s.xtream() || s.kind.equals("m3u")); }

    /** In place of the address of a channel: it is asked for right before it plays. */
    static String by(TvDb.Service s, Item t, String at) {
        Tv tv = Tv.there();
        if (tv == null || at == null || t.kind != Item.LIVE || tv.home.away() || Net.now() < rest || !on(tv, s)) return at;
        String url = HOST + s.id + "/" + Http.enc(t.xid);
        if (direct.size() > 200) direct.clear();
        direct.put(url, at);
        return url;
    }
    static boolean asks(String url) { return url.startsWith(HOST); }

    /** Where it plays by Home, or at the service itself when Home cannot. Not on the screen's thread. */
    static String real(Tv tv, String url) throws IOException {
        okhttp3.HttpUrl u = okhttp3.HttpUrl.get(url);
        String at = direct.get(url);
        TvDb.Service s = tv.service(Integer.parseInt(u.pathSegments().get(0)));
        if (at == null || s == null) throw new IOException("no such channel");
        if (Net.now() < rest) return at;
        try { return tv.home.shared(s.sid, u.pathSegments().get(1)); }
        catch (IOException e) {
            if (!(e instanceof Http.Refused)) rest = Net.now() + 60000;
            Tv.log("a channel by Home", e);
            return at;
        }
    }
}
