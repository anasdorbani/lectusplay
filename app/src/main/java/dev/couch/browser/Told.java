package dev.couch.browser;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.IOException;
import java.util.ArrayList;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Locale;
import java.util.Set;

/** What is known of a title besides its story: who is in it, what comes with it, a few facts, and where all of that is from. */
final class Told {
    static final class Role {
        /** Its number on the server, or "". */
        String id = "";
        String name = "", part = "", pic;
        /** "Actor", "Director", "Writer" and so on. */
        String job = "";
        /** Under the name: whom they play, or what they did. */
        String line() { return !part.isEmpty() ? part : job.equals("Actor") ? "" : job; }
    }
    static final class Extra {
        String id = "", name = "", pic, url = "";
        int secs;
    }

    final List<Role> roles = new ArrayList<>();
    final List<Extra> extras = new ArrayList<>();
    /** A word and what it is: "Made in", "Norway". */
    final List<String[]> facts = new ArrayList<>();
    final Set<String> from = new LinkedHashSet<>();
    /** Who made the pictures, and their licence. */
    final List<String> credits = new ArrayList<>();
    /** What Home knows itself. */
    final List<Mark> marks = new ArrayList<>();
    List<Deep.Award> awards = new ArrayList<>();
    String tagline = "", logo, age = "", plot = "";
    /** The service said nothing but names. */
    boolean plain = true;

    // ---------------------------------------------------------------- from a server

    /** Adds what Jellyfin, Emby or Home says of a title to its details as the app keeps them. */
    static void add(TvDb.Service s, JSONObject o, JSONObject to) throws JSONException {
        String id = o.optString("Id");
        JSONArray roles = new JSONArray(), l = o.optJSONArray("People");
        Set<String> had = new LinkedHashSet<>();
        for (int i = 0; l != null && i < l.length() && roles.length() < 40; i++) {
            JSONObject p = l.optJSONObject(i);
            String name = Play.text(p, "Name").trim(), job = Play.text(p, "Type").equals("GuestStar") ? "Actor" : Play.text(p, "Type");
            if (name.isEmpty() || !had.add(name + "\n" + job)) continue;
            String tag = Play.text(p, "PrimaryImageTag");
            roles.put(new JSONObject().put("id", Play.text(p, "Id")).put("name", name).put("part", Play.text(p, "Role").trim()).put("job", job).put("pic", tag.isEmpty() ? "" : picture(s, Play.text(p, "Id"), "Primary", tag, 300)));
        }
        to.put("roles", roles).put("tagline", first(o, "Taglines")).put("age", Play.text(o, "OfficialRating"));
        String logo = o.optJSONObject("ImageTags") == null ? "" : o.optJSONObject("ImageTags").optString("Logo");
        if (!logo.isEmpty()) to.put("logo", picture(s, id, "Logo", logo, 800));
        JSONArray facts = new JSONArray(), from = new JSONArray(), pages = o.optJSONArray("ExternalUrls");
        fact(facts, "Original name", Play.text(o, "OriginalTitle").equals(Play.text(o, "Name")) ? "" : Play.text(o, "OriginalTitle"));
        fact(facts, "Made in", list(o.optJSONArray("ProductionLocations"), 2));
        fact(facts, "Made by", list(o.optJSONArray("Studios"), 2));
        JSONArray said = o.optJSONArray("LectusFrom");
        for (int i = 0; said != null && i < said.length(); i++) from.put(said.optString(i));
        for (int i = 0; said == null && pages != null && i < pages.length(); i++) from.put(Play.text(pages.optJSONObject(i), "Name"));
        to.put("facts", facts).put("from", from);
        if (o.optJSONArray("LectusCredits") != null) to.put("credits", o.optJSONArray("LectusCredits"));
        for (String k : new String[]{"LectusMarks", "LectusAwards"}) if (o.optJSONArray(k) != null) to.put(k, o.optJSONArray(k));
        JSONArray extras = new JSONArray();
        had.clear();
        // A server that says it has none is not asked.
        for (String what : new String[]{"LocalTrailers", "SpecialFeatures"}) if (o.optInt(what.equals("LocalTrailers") ? "LocalTrailerCount" : "SpecialFeatureCount", 1) > 0) try {
            Object a = new org.json.JSONTokener(Jellyfin.send(s, "GET", Jellyfin.emby(s) ? "/Users/" + Jellyfin.me(s) + "/Items/" + id + "/" + what : "/Items/" + id + "/" + what + "?userId=" + Jellyfin.me(s), null)).nextValue();
            JSONArray all = a instanceof JSONArray ? (JSONArray) a : a instanceof JSONObject ? ((JSONObject) a).optJSONArray("Items") : null;
            for (int i = 0; all != null && i < all.length() && extras.length() < 30; i++) {
                JSONObject x = all.optJSONObject(i), tags = x == null ? null : x.optJSONObject("ImageTags");
                if (x == null || Play.text(x, "Id").isEmpty() || !had.add(Play.text(x, "Id"))) continue;
                String tag = tags == null ? "" : tags.optString("Primary"), name = Play.text(x, "Name").trim();
                extras.put(new JSONObject().put("id", Jellyfin.brief(s, Play.text(x, "Id"))).put("name", name.isEmpty() ? "Trailer" : name).put("secs", x.optLong("RunTimeTicks") / 10000000).put("pic", tag.isEmpty() ? "" : picture(s, Play.text(x, "Id"), "Primary", tag, 480)));
            }
        } catch (IOException e) { Tv.log("no " + what, e); }
        to.put("extras", extras);
    }

    /** What the server says of one episode. Not on the screen's thread. */
    static Told episode(TvDb.Service s, String id) throws IOException, JSONException {
        if (id == null || id.isEmpty()) return null;                 // without a number the answer would be that of something else
        JSONObject o = Jellyfin.item(s, Jellyfin.film(s, id)), to = new JSONObject();
        add(s, o.put("LocalTrailerCount", 0).put("SpecialFeatureCount", 0), to);
        return of(to.put("plot", Play.text(o, "Overview")));
    }

    static String picture(TvDb.Service s, String id, String kind, String tag, int wide) { return Jellyfin.base(s) + "/Items/" + id + "/Images/" + kind + "?tag=" + Http.enc(tag) + "&maxWidth=" + wide + "&quality=85"; }
    private static String first(JSONObject o, String k) { JSONArray a = o.optJSONArray(k); return a == null ? "" : a.optString(0).trim(); }
    private static void fact(JSONArray to, String what, String is) { if (!is.isEmpty()) to.put(new JSONArray().put(what).put(is)); }
    /** "Norway and Canada", of names or of things with a name. */
    private static String list(JSONArray a, int most) {
        List<String> l = new ArrayList<>();
        for (int i = 0; a != null && i < a.length() && l.size() < most; i++) {
            JSONObject x = a.optJSONObject(i);
            String n = x == null ? a.optString(i) : x.has("english_name") ? Play.text(x, "english_name") : x.has("Name") ? Play.text(x, "Name") : Play.text(x, "name");
            if (!n.trim().isEmpty()) l.add(n.trim());
        }
        return String.join(" and ", l);
    }

    /** Everybody once, with all they did: "Creator, narrator". */
    static List<Role> once(List<Role> all) {
        List<Role> l = new ArrayList<>();
        for (Role r : all) {
            Role had = null;
            for (Role x : l) if (!x.id.isEmpty() && !r.id.isEmpty() ? x.id.equals(r.id) : Titles.same(x.name).equals(Titles.same(r.name))) { had = x; break; }
            if (had == null) { Role o = new Role(); o.id = r.id; o.name = r.name; o.part = r.part; o.job = r.job; o.pic = r.pic; l.add(o); continue; }
            String more = r.line(), line = had.line();
            if (r.part.isEmpty() || WORK.matcher(more).matches()) more = more.toLowerCase(Locale.ROOT);
            if (!more.isEmpty() && !(", " + line.toLowerCase(Locale.ROOT) + ",").contains(", " + more.toLowerCase(Locale.ROOT) + ",")) had.part = line.isEmpty() ? r.line() : line + ", " + more;
            if (had.pic == null) had.pic = r.pic;
            if (had.id.isEmpty()) had.id = r.id;
        }
        return l;
    }
    /** What somebody does in a film without being anybody in it. */
    private static final java.util.regex.Pattern WORK = java.util.regex.Pattern.compile("(?i)narrator|host|presenter|announcer|voice|self|himself|herself|themselves");

    /** Each place once, however many asked it: "TVmaze" and "TVmaze (CC BY-SA)" are the same, and the one with its licence stays. */
    static List<String> places(java.util.Collection<String> from) {
        java.util.Map<String, String> o = new java.util.LinkedHashMap<>();
        for (String f : from) {
            String s = f.trim(), k = s.split(" \\(")[0].trim(), had = o.get(k);
            if (!k.isEmpty() && (had == null || had.length() < s.length())) o.put(k, s);
        }
        return new ArrayList<>(o.values());
    }

    // ---------------------------------------------------------------- as it is kept

    static Told of(JSONObject o) {
        Told t = new Told();
        JSONArray l = o.optJSONArray("roles");
        for (int i = 0; l != null && i < l.length(); i++) {
            JSONObject x = l.optJSONObject(i);
            Role r = new Role();
            r.id = x.optString("id"); r.name = x.optString("name"); r.part = x.optString("part"); r.job = x.optString("job"); r.pic = some(x.optString("pic"));
            t.roles.add(r);
        }
        t.plain = l == null;
        if (t.roles.isEmpty()) { t.names(Play.text(o, "cast"), "Actor"); t.names(Play.text(o, "director"), "Director"); }
        l = o.optJSONArray("extras");
        for (int i = 0; l != null && i < l.length(); i++) {
            JSONObject x = l.optJSONObject(i);
            Extra e = new Extra();
            e.id = x.optString("id"); e.name = x.optString("name"); e.secs = x.optInt("secs"); e.pic = some(x.optString("pic"));
            t.extras.add(e);
        }
        l = o.optJSONArray("facts");
        for (int i = 0; l != null && i < l.length(); i++) t.facts.add(new String[]{l.optJSONArray(i).optString(0), l.optJSONArray(i).optString(1)});
        l = o.optJSONArray("from");
        for (int i = 0; l != null && i < l.length(); i++) if (!l.optString(i).isEmpty()) t.from.add(l.optString(i));
        l = o.optJSONArray("credits");
        for (int i = 0; l != null && i < l.length(); i++) t.credits.add(l.optString(i));
        for (JSONObject x : Deep.list(o.opt("LectusMarks"))) { Mark m = Mark.told(x); if (m != null) t.marks.add(m); }
        t.awards = awards(o);
        t.plot = Play.text(o, "plot");
        t.tagline = o.optString("tagline"); t.logo = some(o.optString("logo")); t.age = o.optString("age");
        return t;
    }
    /** Those Home knows, of a title or of somebody; what was won comes first. */
    static List<Deep.Award> awards(JSONObject o) {
        List<Deep.Award> l = new ArrayList<>();
        for (JSONObject x : Deep.list(o.opt("LectusAwards"))) { Deep.Award a = new Deep.Award(); a.name = Play.text(x, "Name"); a.of = Play.text(x, "Of"); a.year = x.optInt("Year"); a.won = x.optBoolean("Won"); if (!a.name.isEmpty()) l.add(a); }
        l.sort((a, b) -> a.won != b.won ? a.won ? -1 : 1 : b.year - a.year);
        return l;
    }
    private static String some(String s) { return s.isEmpty() ? null : s; }

    private void names(String all, String job) {
        for (String n : all.split("\\s*,\\s*")) if (!n.trim().isEmpty() && roles.size() < 20) { Role r = new Role(); r.name = n.trim(); r.job = job; roles.add(r); }
    }

    // ---------------------------------------------------------------- from TMDB

    /** What the service did not say itself. */
    void tmdb(JSONObject o, Discover d) {
        JSONObject cr = o.optJSONObject("credits");
        if (plain && cr != null) {
            List<Role> l = new ArrayList<>();
            JSONArray cast = cr.optJSONArray("cast"), crew = cr.optJSONArray("crew");
            for (int i = 0; cast != null && i < Math.min(20, cast.length()); i++) l.add(role(cast.optJSONObject(i), "Actor", d));
            for (int i = 0; crew != null && i < crew.length(); i++) if ("Director".equals(crew.optJSONObject(i).optString("job"))) l.add(role(crew.optJSONObject(i), "Director", d));
            if (!l.isEmpty()) { roles.clear(); roles.addAll(l); plain = false; }
        }
        if (tagline.isEmpty()) tagline = Play.text(o, "tagline");
        fact("Language", list(o.optJSONArray("spoken_languages"), 2));
        fact("Made in", list(o.optJSONArray("production_countries"), 2));
        fact("Cost", money(o.optLong("budget")));
        fact("Earned", money(o.optLong("revenue")));
        from.add("TMDB");
    }
    /** From Wikidata: what nobody said yet. */
    void more(Deep.More m) {
        if (m.next != null && !m.next.date.isEmpty()) fact("Next episode", (m.next.number > 0 ? "S" + m.next.season + " E" + m.next.number + ", " : "") + Tv.day(m.next.date));
        fact("Made for", m.on);
        fact("Language", and(m.languages));
        fact("Made in", and(m.countries));
        fact("Filmed at", and(m.places));
        fact("After", and(m.after));
        fact("Music", and(m.music));
        if (!m.budget.isEmpty()) fact("Cost", money(m.budget.get(0)));
        Deep.Money all = m.income.isEmpty() ? null : m.income.get(0);
        for (Deep.Money x : m.income) if (x.place.equals("worldwide")) { all = x; break; }
        if (all != null) fact("Earned", money(all));
        if (!m.awards.isEmpty()) awards = m.awards;
        from.addAll(m.from);
    }
    private static String and(List<String> l) { return String.join(" and ", l.subList(0, Math.min(2, l.size()))); }
    private static String money(Deep.Money m) { String s = money(m.amount); return s.isEmpty() || m.currency.equals("USD") ? s : s.substring(1) + " " + m.currency; }
    private static Role role(JSONObject x, String job, Discover d) {
        Role r = new Role();
        r.name = Play.text(x, "name"); r.job = job; r.part = job.equals("Actor") ? Play.text(x, "character") : "";
        r.pic = x.isNull("profile_path") ? null : d.picture(x.optString("profile_path"), "w185");
        return r;
    }
    void fact(String what, String is) {
        if (is.isEmpty()) return;
        for (String[] f : facts) if (f[0].equals(what)) return;
        facts.add(new String[]{what, is});
    }
    /** "$12 million", or nothing for sums nobody would put in a film. */
    static String money(long n) { return n < 100000 ? "" : n < 1000000 ? "$" + n / 1000 + ",000" : n < 10000000 && n / 100000 % 10 > 0 ? String.format(Locale.ROOT, "$%.1f million", n / 1e6) : n < 1000000000 ? "$" + n / 1000000 + " million" : String.format(Locale.ROOT, "$%.1f billion", n / 1e9); }
}
