package dev.couch.browser;

import android.database.Cursor;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.IOException;
import java.text.SimpleDateFormat;
import java.util.ArrayList;
import java.util.Calendar;
import java.util.Collections;
import java.util.Date;
import java.util.HashMap;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;

/**
 * What Home shows besides the lists themselves: films that come to cinemas soon and the bell on them, films on TV tonight, award winners and short films.
 * Asked for behind the scenes at most once a day and kept; reading it never goes online.
 */
final class Soon {
    private static final long DAY = 86400000L, WEEK = 7 * DAY, EVER = Long.MAX_VALUE / 2;

    /** A film that is not in the service yet and cannot be played. */
    static final class Film {
        int id;
        /** "2027-01-16", in this TV's country. */
        String name, day, genre = "", about = "", wide, poster, trailer = "";
        int year() { return day.length() > 3 ? Integer.parseInt(day.substring(0, 4)) : 0; }
        /** "16 January". */
        String when() { try { return new SimpleDateFormat("d MMMM", Locale.US).format(form().parse(day)); } catch (java.text.ParseException e) { return day; } }
        JSONObject json() throws JSONException { return new JSONObject().put("i", id).put("n", name).put("d", day).put("g", genre).put("a", about).put("w", wide).put("p", poster).put("t", trailer); }
        static Film of(JSONObject o) {
            Film f = new Film();
            f.id = o.optInt("i"); f.name = o.optString("n"); f.day = o.optString("d"); f.genre = o.optString("g"); f.about = o.optString("a"); f.trailer = o.optString("t");
            f.wide = o.has("w") ? o.optString("w") : null; f.poster = o.has("p") ? o.optString("p") : null;
            return f;
        }
    }

    /** A film on a channel this evening; `film` is the same one in the service, if it is there. */
    static final class Airing { Item channel, film; TvDb.Show show; }

    private final Tv tv;
    private final Discover d;
    Soon(Tv tv, Discover d) { this.tv = tv; this.d = d; }

    private static SimpleDateFormat form() { return new SimpleDateFormat("yyyy-MM-dd", Locale.US); }
    private static String day(long t) { return form().format(new Date(t)); }
    static String region() { String s = Locale.getDefault().getCountry(); return s.matches("[A-Z]{2}") ? s : "US"; }

    /** Changes when something new was fetched. */
    volatile int turn;
    /** The same after a restart. */
    int mark() { if (turn == 0) { String s = tv.db.info("home/turn", EVER); if (s != null) turn = Integer.parseInt(s); } return turn; }
    private interface Ask { void on() throws IOException, JSONException; }

    /** Asks for all that is older than a day. Each on its own: one that is down does not matter, and is asked again the next time. True when something new came. */
    boolean fetch() {
        String done = "home/day/" + region(), now = d.tmdb() ? "key" : "none";
        if (now.equals(tv.db.info(done, DAY - 3600000L))) return false;
        boolean all = true;
        // What is popular and new this week: until now it came only when Movies or Shows were opened.
        for (byte k = Item.MOVIE; k <= Item.SERIES; k++) d.warm(k, BrowseScreen.seen(tv, k, new ArrayList<>()), new ArrayList<>());
        for (Ask a : new Ask[]{this::cinemas, () -> d.open.awards(true), () -> d.raw("discover/movie", SHORT, Item.MOVIE, 5, WEEK, true), () -> d.open.brief(true)}) try { a.on(); } catch (IOException | JSONException | RuntimeException e) { all = false; Tv.log("for home", e); }
        if (all) tv.db.info(done, now);
        mark();
        turn++;
        tv.db.info("home/turn", "" + turn);
        return true;
    }

    // ---------------------------------------------------------------- soon in cinemas, from TMDB with a key

    private String key() { return "home/cinemas/" + region(); }

    /** Films that come to cinemas in this country within four months. */
    private void cinemas() throws IOException, JSONException {
        if (!d.tmdb() || tv.db.info(key(), DAY - 3600000L) != null) return;
        String region = region(), from = day(System.currentTimeMillis() + DAY), to = day(System.currentTimeMillis() + 120 * DAY);
        JSONObject o = d.get("discover/movie", "region=" + region + "&release_date.gte=" + from + "&release_date.lte=" + to + "&with_release_type=2%7C3&sort_by=popularity.desc&include_adult=false&include_video=false&language=en-US&page=1", DAY, true);
        JSONArray a = o == null ? null : o.optJSONArray("results"), out = new JSONArray();
        for (int i = 0; a != null && i < a.length() && out.length() < 14; i++) {
            JSONObject x = a.getJSONObject(i);
            Discover.Card c = d.card(x, Item.MOVIE);
            if (x.optBoolean("adult") || c.name.isEmpty() || c.wide == null) continue;
            Film f = new Film();
            f.id = c.id; f.name = c.name; f.about = c.about; f.wide = c.wide; f.poster = c.poster; f.day = x.optString("release_date");
            for (int g = 0; g < Titles.GENRES.length; g++) if ((c.genres >> g & 1) == 1) { f.genre = Titles.GENRES[g].toLowerCase(Locale.ROOT); break; }
            JSONObject more = null;
            try { more = d.get("movie/" + c.id, "language=en-US&append_to_response=videos,release_dates", WEEK, true); } catch (IOException | JSONException e) { Tv.log("one film", e); }
            if (more != null) { f.trailer = Discover.trailer(more); String day = first(more, region); if (!day.isEmpty()) f.day = day; }
            if (f.day.compareTo(from) >= 0) out.put(f.json());
        }
        if (o != null) tv.db.info(key(), out.toString());
    }

    /** The first day in this country's cinemas, few of them or many; "" when it is not said. */
    private static String first(JSONObject film, String region) {
        JSONObject r = film.optJSONObject("release_dates");
        JSONArray a = r == null ? null : r.optJSONArray("results");
        String best = "";
        for (int i = 0; a != null && i < a.length(); i++) {
            JSONObject x = a.optJSONObject(i);
            JSONArray l = x == null || !region.equals(x.optString("iso_3166_1")) ? null : x.optJSONArray("release_dates");
            for (int k = 0; l != null && k < l.length(); k++) {
                JSONObject y = l.optJSONObject(k);
                String s = y == null || y.optInt("type") != 2 && y.optInt("type") != 3 ? "" : y.optString("release_date");
                if (s.length() >= 10 && (best.isEmpty() || s.compareTo(best) < 0)) best = s.substring(0, 10);
            }
        }
        return best;
    }

    /** As they were asked for last, the soonest first, without those that are out by now or in the service already. */
    List<Film> films(Catalog c) {
        List<Film> l = new ArrayList<>();
        String had = d.tmdb() ? tv.db.info(key(), EVER) : null, today = day(System.currentTimeMillis());
        if (had == null) return l;
        try { JSONArray a = new JSONArray(had); for (int i = 0; i < a.length(); i++) { Film f = Film.of(a.getJSONObject(i)); if (f.day.compareTo(today) > 0) l.add(f); } } catch (JSONException e) { Tv.log("soon", e); }
        Item[] in = found(c, l);
        for (int i = l.size() - 1; i >= 0; i--) if (in[i] != null) l.remove(i);
        Collections.sort(l, (a, b) -> a.day.compareTo(b.day));
        return l;
    }

    private static Item[] found(Catalog c, List<Film> l) {
        List<Discover.Card> cards = new ArrayList<>();
        for (Film f : l) { Discover.Card k = new Discover.Card(); k.kind = Item.MOVIE; k.name = f.name; k.year = (short) f.year(); cards.add(k); }
        c.match(cards);
        Item[] in = new Item[l.size()];
        // Without a year it may be an old film of that name.
        for (int i = 0; i < in.length; i++) { Item t = cards.get(i).item; in[i] = t != null && t.year > 0 && !t.adult ? t : null; }
        return in;
    }

    // ---------------------------------------------------------------- the bell: "Tell me when I can watch it"

    /** For how long a film that came stands first among the new ones. */
    private static final long NEWS = 2 * WEEK;
    private String bells() { return "bells:" + tv.who(); }
    private JSONArray rung() { try { return new JSONArray(tv.set(bells(), "[]")); } catch (JSONException e) { return new JSONArray(); } }

    boolean bell(Film f) { JSONArray a = rung(); for (int i = 0; i < a.length(); i++) if (a.optJSONObject(i).optInt("i") == f.id) return true; return false; }

    void bell(Film f, boolean on) {
        JSONArray a = rung(), out = new JSONArray();
        try {
            for (int i = 0; i < a.length(); i++) if (a.getJSONObject(i).optInt("i") != f.id) out.put(a.getJSONObject(i));
            if (on) out.put(new JSONObject().put("i", f.id).put("n", f.name).put("d", f.day));
        } catch (JSONException e) { return; }
        tv.keep(bells(), out);
    }

    /** Films with a bell that came into the lists, the last one first. Notes when each came. */
    List<Item> here(Catalog c) {
        List<Item> l = new ArrayList<>();
        JSONArray a = rung(), out = new JSONArray();
        if (a.length() == 0 || c.movies.isEmpty()) return l;
        try {
            List<Film> films = new ArrayList<>();
            for (int i = 0; i < a.length(); i++) films.add(Film.of(a.getJSONObject(i)));
            Item[] in = found(c, films);
            boolean other = false;
            for (int i = 0; i < in.length; i++) {
                JSONObject o = a.getJSONObject(i);
                if (in[i] != null && !o.has("at")) { o.put("at", System.currentTimeMillis()); other = true; }
                if (o.has("at") && o.optLong("at") < System.currentTimeMillis() - NEWS) { other = true; continue; }
                if (in[i] != null) l.add(0, in[i]);
                out.put(o);
            }
            if (other) tv.keep(bells(), out);
        } catch (JSONException e) { Tv.log("bells", e); }
        return l;
    }

    /** The name of a film that came and that this person has not been told about, or null. Says it only once. */
    String arrived() {
        JSONArray a = rung();
        for (int i = 0; i < a.length(); i++) {
            JSONObject o = a.optJSONObject(i);
            if (o == null || !o.has("at") || o.optBoolean("told")) continue;
            try { o.put("told", true); } catch (JSONException e) { return null; }
            tv.keep(bells(), a);
            return o.optString("n");
        }
        return null;
    }

    // ---------------------------------------------------------------- award winners and short films

    private static final String SHORT = "sort_by=vote_average.desc&include_adult=false&vote_count.gte=400&with_runtime.gte=45&with_runtime.lte=89";

    List<Item> awards() {
        try { return Discover.mine(d.found(d.open.awards(false))); } catch (IOException | JSONException e) { return new ArrayList<>(); }
    }

    /** Under 90 minutes and rated 7 or more, the best first. */
    List<Item> brief() {
        List<Discover.Card> l = new ArrayList<>();
        try { l.addAll(d.raw("discover/movie", SHORT, Item.MOVIE, 5, WEEK, false)); } catch (IOException | JSONException e) { Tv.log("short films", e); }
        try { l.addAll(d.open.brief(false)); } catch (IOException | JSONException e) { Tv.log("short films", e); }
        d.found(l);
        final Map<Item, Float> marks = new LinkedHashMap<>();
        for (Discover.Card c : l) if (c.item != null && !c.item.adult) { float r = c.item.rating > 0 ? c.item.rating : c.rating; if (r >= 7 && !marks.containsKey(c.item)) marks.put(c.item, r); }
        List<Item> out = new ArrayList<>(marks.keySet());
        Collections.sort(out, (a, b) -> Float.compare(marks.get(b), marks.get(a)));
        return out;
    }

    // ---------------------------------------------------------------- films on TV tonight

    private List<Airing> evening;
    private Catalog eveningOf;
    private long eveningAt, eveningTill;

    /** From 18:00 to 02:00: programmes as long as a film that are named like one that is known. Each film once, where it comes first. Read from the guide once an evening. */
    List<Airing> tonight(Catalog c) { return tonight(c, System.currentTimeMillis()); }
    synchronized List<Airing> tonight(Catalog c, long now) {
        Calendar k = Calendar.getInstance();
        k.setTimeInMillis(now);
        k.add(Calendar.HOUR_OF_DAY, -4);                             // after midnight it is still the same evening
        long start = Tv.midnight(k) + 18 * 3600000L, till = 0;
        for (TvDb.Service s : tv.services) till = till * 31 + tv.set("guide:" + s.id, "").hashCode();        // a new guide came
        if (eveningOf != c || eveningAt != start || eveningTill != till) {
            String of = start + "/" + till;
            evening = Keep.evening(c, of);
            if (evening == null) Keep.evening(c, of, evening = read(c, start, start + 8 * 3600000L));
            eveningOf = c; eveningAt = start; eveningTill = till;
        }
        List<Airing> l = new ArrayList<>();
        for (Airing a : evening) if (a.show.stop > now + 5 * 60000) l.add(a);
        return l;
    }

    private List<Airing> read(Catalog c, long from, long to) {
        long t0 = System.nanoTime();
        List<TvDb.Soon> all = new ArrayList<>();
        Map<String, Discover.Card> by = new HashMap<>();
        // The guide has an index by channel, and none by time: only the channels that can show films are asked for, many at once.
        Map<String, Item> channels = new HashMap<>();
        Map<Short, Set<String>> guides = new LinkedHashMap<>();
        for (Item t : c.channels) if (!t.adult && (t.genres & (Titles.NEWS | Titles.SPORTS)) == 0) for (Item v = t; v != null; v = v.next) for (String e : new String[]{v.epg, "#" + v.xid}) if (e != null && !e.isEmpty() && !channels.containsKey(v.service + "/" + e)) {
            channels.put(v.service + "/" + e, t);
            Set<String> l = guides.get(v.service);
            if (l == null) guides.put(v.service, l = new java.util.LinkedHashSet<>());
            l.add(e);
        }
        for (Map.Entry<Short, Set<String>> g : guides.entrySet()) {
            List<String> l = new ArrayList<>(g.getValue());
            for (int i = 0; i < l.size() && all.size() < 20000; i += 400) {
                String[] some = l.subList(i, Math.min(i + 400, l.size())).toArray(new String[0]);
                try (Cursor q = tv.db.getReadableDatabase().rawQuery("SELECT epg,start,stop,title,text FROM prog WHERE service=" + g.getKey() + " AND epg IN (?" + new String(new char[some.length - 1]).replace("\0", ",?") + ") AND start>=" + from + " AND start<" + to + " AND stop-start BETWEEN 4200000 AND 14400000 AND title<>''", some)) {
                    while (q.moveToNext()) {
                        TvDb.Soon s = new TvDb.Soon();
                        s.service = g.getKey(); s.epg = q.getString(0); s.show = new TvDb.Show();
                        Item of = channels.get(s.service + "/" + s.epg);
                        long late = of == null ? 0 : of.moved * 60000L;
                        s.show.start = q.getLong(1) + late; s.show.stop = q.getLong(2) + late; s.show.title = q.getString(3); s.show.text = q.getString(4);
                        all.add(s);
                        if (!by.containsKey(s.show.title)) { Titles.Name n = Titles.safe(s.show.title, Item.MOVIE); Discover.Card k = new Discover.Card(); k.kind = Item.MOVIE; k.name = n.title; k.year = (short) n.year; by.put(s.show.title, k); }
                    }
                }
            }
        }
        if (all.isEmpty()) return new ArrayList<>();
        c.match(new ArrayList<>(by.values()));
        Set<String> known = new HashSet<>();                         // well-known films, also when the service does not have them
        for (Discover.Card x : d.open.known()) if (x.kind == Item.MOVIE) known.add(Titles.same(x.name));
        Collections.sort(all, (a, b) -> Long.compare(a.show.start, b.show.start));
        List<Airing> l = new ArrayList<>();
        Set<String> had = new HashSet<>();
        for (TvDb.Soon s : all) {
            Item channel = channels.get(s.service + "/" + s.epg);
            Discover.Card x = by.get(s.show.title);
            String plain = Titles.same(x.name);
            if (channel == null || x.item != null && x.item.adult) continue;
            // Named like a film, or on a film channel and named like a well-known one.
            if (x.item == null && !(known.contains(plain) && (channel.genres & Titles.MOVIES) != 0) || plain.length() < 2 || !had.add(plain)) continue;
            Airing a = new Airing();
            a.channel = channel; a.film = x.item; a.show = s.show;
            l.add(a);
            if (l.size() == 40) break;
        }
        Tv.log("films tonight: " + l.size() + " of " + all.size() + " in " + (System.nanoTime() - t0) / 1000000 + " ms", null);
        return l;
    }
}
