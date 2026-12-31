package dev.couch.browser;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.IOException;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/** Films that belong together, as a server of the user's own has them. Asked for once a day, when somebody looks at a title. */
final class Sets {
    static final class One {
        String name, about;
        /** Keys of the lists with the minutes each lasts, in the order of the story. */
        final Map<String, Integer> films = new LinkedHashMap<>();

        /** Those that this person may see, as they are in the lists now. */
        List<Item> here(Catalog c) { List<Item> l = new ArrayList<>(); for (String k : films.keySet()) { Item t = c.head(c.get(k)); if (t != null && !l.contains(t)) l.add(t); } return l; }
        int minutes(List<Item> of) { int n = 0; for (Item h : of) for (Item v = h; v != null; v = v.next) { Integer m = films.get(v.key()); if (m != null) { n += m; break; } } return n; }
    }

    private static String key(TvDb.Service s) { return "sets/" + s.id + "/" + s.sid; }
    /** The library has changed. */
    static void forget(Tv tv, TvDb.Service s) { tv.db.info(key(s), ""); }

    /** The one with this title and at least one other that is here; or null. */
    static One with(Tv tv, Item t) throws IOException, JSONException {
        for (Item v = t; v != null; v = v.next) {
            TvDb.Service s = tv.service(v.service);
            if (s == null || !s.speaks()) continue;
            for (One o : all(tv, s)) if (o.films.containsKey(v.key()) && o.here(tv.catalog).size() > 1) return o;
        }
        return null;
    }

    private static synchronized List<One> all(Tv tv, TvDb.Service s) throws IOException, JSONException {
        String had = tv.db.info(key(s), 86400000L);
        if (had == null || had.isEmpty()) {
            had = ask(HomeFilms.whole(s)).toString();
            tv.db.info(key(s), had);
        }
        List<One> l = new ArrayList<>();
        JSONArray a = new JSONArray(had);
        for (int i = 0; i < a.length(); i++) {
            JSONObject x = a.getJSONObject(i), f = x.getJSONObject("films");
            JSONArray order = x.getJSONArray("order");
            One o = new One();
            o.name = x.optString("name"); o.about = x.optString("about");
            for (int k = 0; k < order.length(); k++) o.films.put(s.id + ":" + order.getString(k), f.optInt(order.getString(k)));
            l.add(o);
        }
        return l;
    }

    private static JSONArray ask(TvDb.Service s) throws IOException, JSONException {
        JSONArray l = new JSONArray(), all = page(s, "&Recursive=true&IncludeItemTypes=BoxSet&Fields=Overview&SortBy=SortName&EnableImages=false&Limit=200");
        for (int i = 0; i < all.length(); i++) {
            JSONObject b = all.getJSONObject(i), films = new JSONObject();
            JSONArray in = page(s, "&ParentId=" + b.optString("Id") + "&SortBy=PremiereDate,ProductionYear&SortOrder=Ascending&EnableImages=false&Limit=200"), order = new JSONArray();
            for (int k = 0; k < in.length(); k++) {
                String key = Jellyfin.key(s, in.getJSONObject(k));
                if (key == null || films.has(key)) continue;
                order.put(key);
                films.put(key, in.getJSONObject(k).optLong("RunTimeTicks") / 600000000);
            }
            if (order.length() > 1) l.put(new JSONObject().put("name", b.optString("Name")).put("about", Play.text(b, "Overview")).put("films", films).put("order", order));
        }
        return l;
    }
    private static JSONArray page(TvDb.Service s, String what) throws IOException {
        JSONArray a = Jellyfin.json(s, "/Items?userId=" + Jellyfin.me(s) + "&EnableUserData=false" + what).optJSONArray("Items");
        return a == null ? new JSONArray() : a;
    }
}
