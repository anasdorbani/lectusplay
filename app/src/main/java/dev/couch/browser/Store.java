package dev.couch.browser;

import android.content.Context;
import android.content.SharedPreferences;
import android.net.Uri;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;

/** Sites and history, kept only on the device. */
final class Store {
    static final class Page {
        final String url;
        String title;
        long time;

        Page(String url, String title, long time) {
            this.url = url;
            this.title = title;
            this.time = time;
        }
    }

    private static final int MAX_HISTORY = 600, MAX_SITE = 60;
    private final SharedPreferences prefs;
    final List<Page> sites;
    final List<Page> history;

    Store(Context c) {
        prefs = c.getSharedPreferences("couch", Context.MODE_PRIVATE);
        history = load("history");
        sites = load("sites");
        if (!prefs.contains("sites")) {
            sites.add(new Page("https://www.youtube.com/", "YouTube", 0));
            sites.add(new Page("https://tubitv.com/", "Tubi", 0));
            sites.add(new Page("https://pluto.tv/", "Pluto TV", 0));
            sites.add(new Page("https://archive.org/details/movies", "Internet Archive", 0));
            save("sites", sites);
        }
    }

    boolean flag(String key) { return prefs.getBoolean(key, false); }
    void flag(String key, boolean value) { prefs.edit().putBoolean(key, value).apply(); }

    void addSite(String url, String title) {
        for (Page p : sites) if (p.url.replaceAll("/$", "").equals(url.replaceAll("/$", ""))) return;
        sites.add(new Page(url, title, 0));
        save("sites", sites);
    }

    void rename(Page p, String title) { p.title = title; save("sites", sites); }
    void removeSite(Page p) { sites.remove(p); save("sites", sites); }

    /** Each site keeps its own history, so a busy one cannot push out the others. */
    boolean keeps(String host) { return !prefs.getBoolean("off:" + host, false); }
    void keep(String host, boolean on) { prefs.edit().putBoolean("off:" + host, !on).apply(); }

    List<String> hosts() {
        List<String> l = new ArrayList<>();
        for (Page p : history) if (!l.contains(host(p.url))) l.add(host(p.url));
        return l;
    }

    /** Pages of one site, newest first. Its front page counts only when there is nothing else. */
    List<Page> of(String host) {
        List<Page> l = new ArrayList<>(), front = new ArrayList<>();
        for (Page p : history) if (host(p.url).equals(host)) (front(p.url) ? front : l).add(p);
        return l.isEmpty() ? front : l;
    }

    static boolean front(String url) {
        Uri u = Uri.parse(url);
        return (u.getPath() == null || u.getPath().length() < 2) && u.getQuery() == null;
    }

    void clear(String host) {
        for (int i = history.size() - 1; i >= 0; i--) if (host(history.get(i).url).equals(host)) history.remove(i);
        save("history", history);
    }

    SharedPreferences prefs() { return prefs; }

    void visit(String url, String title) {
        if (!keeps(host(url))) return;
        for (int i = 0; i < history.size(); i++) {
            if (history.get(i).url.equals(url)) { history.remove(i); break; }
        }
        history.add(0, new Page(url, title == null || title.isEmpty() ? host(url) : title, System.currentTimeMillis()));
        int same = 0;
        for (int i = 0; i < history.size(); i++) if (host(history.get(i).url).equals(host(url)) && ++same > MAX_SITE) history.remove(i--);
        while (history.size() > MAX_HISTORY) history.remove(history.size() - 1);
        save("history", history);
    }

    void retitle(String url, String title) {
        if (title == null || title.isEmpty()) return;
        for (Page p : history) if (p.url.equals(url)) { p.title = title; save("history", history); return; }
    }

    /** A page that did not open is not history. */
    void unvisit(String url) { if (!history.isEmpty() && history.get(0).url.equals(url) && System.currentTimeMillis() - history.get(0).time < 60000) removeHistory(history.get(0)); }
    void removeHistory(Page p) { history.remove(p); save("history", history); }
    void clearHistory() { history.clear(); save("history", history); }

    static String host(String url) {
        String h = Uri.parse(url).getHost();
        if (h == null) return url;
        return h.startsWith("www.") ? h.substring(4) : h;
    }

    private List<Page> load(String key) {
        List<Page> out = new ArrayList<>();
        try {
            JSONArray a = new JSONArray(prefs.getString(key, "[]"));
            for (int i = 0; i < a.length(); i++) {
                JSONObject o = a.getJSONObject(i);
                out.add(new Page(o.getString("u"), o.optString("t"), o.optLong("d")));
            }
        } catch (JSONException e) {
            out.clear();
        }
        return out;
    }

    private void save(String key, List<Page> pages) {
        JSONArray a = new JSONArray();
        try {
            for (Page p : pages) a.put(new JSONObject().put("u", p.url).put("t", p.title).put("d", p.time));
        } catch (JSONException e) {
            return;
        }
        prefs.edit().putString(key, a.toString()).apply();
    }
}
