package dev.couch.browser;

import java.util.HashMap;
import java.util.List;
import java.util.Map;

import okhttp3.HttpUrl;
import okhttp3.Request;

/** What the user's own servers want to see with every request: who is asking. It goes beside the address, never into it, so that no list, log or error has it; and only to the server it belongs to. */
final class Keys {
    /** This TV, made once and kept in the settings. */
    static volatile String device = "0000000000000000", version = "2";
    /** Not in the settings that a backup carries over: two TVs with one name would sign each other out. */
    static void start(android.content.Context c) {
        android.content.SharedPreferences p = c.getSharedPreferences("device", android.content.Context.MODE_PRIVATE);
        String id = p.getString("id", "");
        if (id.isEmpty()) p.edit().putString("id", id = String.format("%016x", new java.security.SecureRandom().nextLong())).apply();
        device = id;
        version = Updates.mine(c);
    }

    private static volatile Map<String, String[]> all = new HashMap<>();

    /** The services as they are stored. */
    static void set(List<TvDb.Service> l) {
        Map<String, String[]> m = new HashMap<>();
        Map<String, String> plex = new HashMap<>();
        for (TvDb.Service s : l) if (s.plex()) { m.put(Ways.base(s.server), new String[]{"X-Plex-Token", s.pass}); plex.put(Ways.base(s.server), s.pass); } else if ((s.jellyfin() || s.folder()) && !s.pass.isEmpty()) m.put(Ways.base(s.server), s.folder() ? new String[]{"Authorization", "Bearer " + s.pass} : hello(s.pass));
        all = m;
        Plex.set(plex);
    }

    /** How a player says who it is to Jellyfin, which reads the first, and to Emby, which wants the second as well. */
    static String[] hello(String key) {
        String who = "MediaBrowser Client=\"LectusPlay\", Device=\"" + name() + "\", DeviceId=\"" + device + "\", Version=\"" + version + "\"";
        return key.isEmpty() ? new String[]{"Authorization", who} : new String[]{"Authorization", who + ", Token=\"" + key + "\"", "X-Emby-Token", key};
    }

    static String name() { String m = String.valueOf(android.os.Build.MODEL).replaceAll("[^\\w .()-]", "").trim(); return m.isEmpty() || m.startsWith("AFT") ? "Fire TV" : m; }

    /** Runs for every step a request takes, so a key does not follow it to another server. */
    static Request sign(Request r) {
        Map<String, String[]> m = all;
        if (m.isEmpty()) return r;
        String url = r.url().toString();
        for (Map.Entry<String, String[]> e : m.entrySet()) {
            String b = e.getKey();
            if (!url.startsWith(b) || url.length() > b.length() && "/?".indexOf(url.charAt(b.length())) < 0 || r.header("Authorization") != null) continue;
            Request.Builder q = r.newBuilder();
            for (int i = 0; i < e.getValue().length; i += 2) q.header(e.getValue()[i], e.getValue()[i + 1]);
            return q.build();
        }
        return r;
    }

    /** An address without what a server wrote into it. */
    static String bare(String url) {
        HttpUrl u = HttpUrl.parse(url);
        if (u == null) return url;
        HttpUrl.Builder b = u.newBuilder();
        for (String n : u.queryParameterNames()) if (n.equalsIgnoreCase("ApiKey") || n.equalsIgnoreCase("api_key") || n.equalsIgnoreCase("token")) b.removeAllQueryParameters(n);
        return b.build().toString();
    }

    /** For another player, which can't say who it is: the only place where the key is part of the address. */
    static String given(String url, TvDb.Service s) {
        if (s != null && s.plex()) return Plex.given(url, s);
        HttpUrl u = s == null || s.pass.isEmpty() || !(s.jellyfin() || s.folder()) ? null : HttpUrl.parse(url);
        return u == null ? url : u.newBuilder().setQueryParameter(s.folder() ? "token" : s.ids.endsWith("emby") ? "api_key" : "ApiKey", s.pass).build().toString();
    }
}
