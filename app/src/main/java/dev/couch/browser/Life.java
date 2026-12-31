package dev.couch.browser;

import org.json.JSONException;
import org.json.JSONObject;

import java.io.IOException;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.TreeSet;

/** Somebody of a film or show: their life, awards and works, from Wikidata and Wikipedia, with a free picture. */
final class Life {
    /** A film or show they had a part in. */
    static final class Work {
        byte kind;
        int year, known;
        /** Whom they play, or "". */
        String name = "", part = "";
        /** "Actor", "Voice", "Director", "Writer", "Creator", "Composer", "Producer". */
        final List<String> jobs = new ArrayList<>();
        /** Only those that were asked for before; none is fetched for this. */
        final List<Mark> marks = new ArrayList<>();
    }
    static final class Person {
        String name = "";
        /** The known title or the day of birth says that it is this one. Otherwise it is the only one of this name who works in film. */
        boolean sure;
        /** "1908-03-17", "1908-03" or "1908", as exact as it is known. */
        String born = "", bornIn = "", died = "", diedIn = "", about = "";
        final List<String> jobs = new ArrayList<>(), from = new ArrayList<>();
        List<Deep.Award> awards = new ArrayList<>();
        /** The best known first. */
        List<Work> works = new ArrayList<>();
        /** Who made the picture and its licence: to be shown with it. */
        String picture = "", credit = "";
    }

    private final Deep deep;
    private final Discover discover;
    Life(Deep deep, Discover discover) { this.deep = deep; this.discover = discover; }

    /** For between the quotes of a question. */
    private static String quoted(String s) {
        String t = s.replaceAll("\\p{Cntrl}", "");
        return t.substring(0, Math.min(120, t.length())).replace("\\", "\\\\").replace("\"", "\\\"");
    }
    /** A day as exact as Wikidata knows it. */
    private static String exact(JSONObject o) {
        String v = Deep.value(o, "v"), x = Deep.value(o, "x");
        int most = x.equals("11") ? 10 : x.equals("10") ? 7 : x.equals("9") ? 4 : 0;
        return most > 0 && v.length() >= most && Character.isDigit(v.charAt(0)) ? v.substring(0, most) : "";
    }
    /** The first paragraphs of an article, whole sentences. */
    static String brief(String s) {
        StringBuilder o = new StringBuilder();
        for (String p : s.split("\n")) {
            p = p.trim();
            if (p.isEmpty()) continue;
            if (o.length() == 0) {
                if (p.length() > 900) { int i = p.lastIndexOf(". ", 899); p = p.substring(0, i < 0 ? 900 : i + 1); }
                o.append(p);
            } else if (o.length() + p.length() < 900) o.append("\n\n").append(p);
            else break;
        }
        return o.toString();
    }

    /** {number at Wikidata, "sure" or ""}; null for nobody, or when several could be meant. */
    private String[] who(String name, byte kind, String work, int y) throws IOException, JSONException {
        final String tidy = Titles.same(name);
        JSONObject j = Deep.object(deep.deep("person/" + tidy + "/" + kind + "/" + Titles.same(work) + "/" + y, Deep.MONTH, () -> {
            String item = work.isEmpty() ? "" : deep.itemOf(kind, work, y);
            if (!item.isEmpty()) {
                TreeSet<String> l = new TreeSet<>();
                for (JSONObject o : Deep.bindings(read(deep.sparql("SELECT DISTINCT ?p ?l WHERE{wd:" + item + " wdt:P161|wdt:P725|wdt:P57|wdt:P58|wdt:P170|wdt:P86|wdt:P162 ?p.?p rdfs:label|skos:altLabel ?l FILTER(lang(?l) IN(\"en\",\"mul\"))}"))))
                    if (Titles.same(Deep.value(o, "l")).equals(tidy)) l.add(Deep.value(o, "p"));
                if (l.size() == 1) return found(l.first(), true);
            }
            // Not named there: those of this name who work in film and television.
            String n = quoted(name);
            List<JSONObject> l = Deep.bindings(read(deep.sparql("SELECT DISTINCT ?p ?b WHERE{VALUES ?l{\"" + n + "\"@en \"" + n + "\"@mul}VALUES ?o{wd:Q33999 wd:Q10800557 wd:Q10798782 wd:Q2259451 wd:Q2405480 wd:Q2526255 wd:Q28389 wd:Q3282637 wd:Q36834 wd:Q245068}"
                    + "?p rdfs:label|skos:altLabel ?l;wdt:P31 wd:Q5;wdt:P106 ?o.OPTIONAL{?p wdt:P569 ?b}}")));
            if (kind == Item.SERIES && !work.isEmpty()) try {
                for (JSONObject c : Deep.list(Deep.inside(deep.show(work, y).maze, "cast"))) {
                    String b = Play.text(Deep.in(c, "person"), "birthday");
                    if (b.length() == 10 && Titles.same(Play.text(Deep.in(c, "person"), "name")).equals(tidy)) for (JSONObject o : l) if (Deep.value(o, "b").startsWith(b)) return found(Deep.value(o, "p"), true);
                }
            } catch (IOException | JSONException e) { Tv.log("no cast", e); }
            TreeSet<String> all = new TreeSet<>();
            // Nobody works in a film before being born.
            for (JSONObject o : l) { if (y > 0 && Deep.year(Deep.value(o, "b")) >= y) return found("", false); all.add(Deep.value(o, "p")); }
            return found(all.size() == 1 ? all.first() : "", false);
        }));
        return Deep.item(j.optString("q")) ? new String[]{j.optString("q"), j.optBoolean("sure") ? "sure" : ""} : null;
    }
    private static String found(String q, boolean sure) throws JSONException { return new JSONObject().put("q", q.substring(q.lastIndexOf('/') + 1)).put("sure", sure).toString(); }
    private static Object read(String s) throws JSONException { return new org.json.JSONTokener(s).nextValue(); }

    /** Somebody, found by a title they had a part in. Null when it is not clear who is meant. Not on the screen's thread. */
    Person person(String name, byte kind, String work, int y) {
        try {
            String[] who = who(name, kind, work, y);
            return who == null ? null : person(name, who[0], !who[1].isEmpty());
        } catch (IOException | JSONException | RuntimeException e) { Tv.log("nobody found", e); return null; }
    }

    private Person person(String name, String q, boolean sure) {
        Person p = new Person();
        p.name = name; p.sure = sure;
        List<Object> got = Deep.together(() -> life(q), () -> works(q));
        String page = "", file = "";
        List<JSONObject> given = new ArrayList<>();
        for (JSONObject o : Deep.bindings(got.get(0))) {
            String l = Deep.label(o, "vLabel"), v = Deep.value(o, "v");
            switch (Deep.value(o, "k")) {
                case "job": Deep.add(p.jobs, l); break;
                case "bornin": if (p.bornIn.isEmpty()) p.bornIn = l; break;
                case "diedin": if (p.diedIn.isEmpty()) p.diedIn = l; break;
                case "born": if (exact(o).length() > p.born.length()) p.born = exact(o); break;
                case "died": if (exact(o).length() > p.died.length()) p.died = exact(o); break;
                case "picture": if (file.isEmpty()) file = v; break;
                case "page": page = v; break;
                case "name": if (!v.isEmpty()) p.name = v; break;
                case "won": case "named": given.add(o); break;
                default:
            }
        }
        p.awards = Deep.awards(given);
        p.works = sorted(Deep.bindings(got.get(1)));
        if (got.get(0) != null || got.get(1) != null) Deep.add(p.from, "Wikidata");
        try { p.about = story(page); } catch (IOException | JSONException e) { Tv.log("no story", e); }
        if (!p.about.isEmpty()) Deep.add(p.from, "Wikipedia (CC BY-SA)");
        try { portrait(p, file); } catch (IOException | JSONException e) { Tv.log("no portrait", e); }
        if (!p.picture.isEmpty()) Deep.add(p.from, "Wikimedia Commons");
        return p;
    }

    private Object life(String q) throws IOException, JSONException {
        return deep.deep("person/" + q + "/life", Deep.MONTH, () -> {
            String wd = "{wd:" + q + " ";
            List<String> l = new ArrayList<>();
            for (String[] k : new String[][]{{"P106", "job"}, {"P19", "bornin"}, {"P20", "diedin"}, {"P18", "picture"}}) l.add(wd + "wdt:" + k[0] + " ?v BIND(\"" + k[1] + "\" AS ?k)}");
            for (String[] k : new String[][]{{"P569", "born"}, {"P570", "died"}}) l.add(wd + "p:" + k[0] + " ?s.?s a wikibase:BestRank;psv:" + k[0] + " ?z.?z wikibase:timeValue ?v;wikibase:timePrecision ?x BIND(\"" + k[1] + "\" AS ?k)}");
            // The name of the article comes as a label, for its address has it with signs.
            l.add("{?a schema:about wd:" + q + ";schema:isPartOf <https://en.wikipedia.org/>;schema:name ?v BIND(\"page\" AS ?k)}");
            l.add(wd + "rdfs:label ?v FILTER(lang(?v)=\"en\")BIND(\"name\" AS ?k)}");
            for (String[] k : new String[][]{{"P166", "won"}, {"P1411", "named"}}) l.add(wd + "p:" + k[0] + " ?s.?s ps:" + k[0] + " ?v BIND(\"" + k[1] + "\" AS ?k)OPTIONAL{?s pq:P585 ?t}OPTIONAL{?s pq:P1686 ?w}}");
            return deep.sparql("SELECT DISTINCT ?k ?v ?vLabel ?x ?t ?wLabel WHERE{" + android.text.TextUtils.join("UNION", l) + Deep.LABELS + "}LIMIT 600");
        });
    }

    private Object works(String q) throws IOException, JSONException {
        // The space before a dot matters: "wd:Q1.OPTIONAL" is a name.
        return deep.deep("person/" + q + "/works", Deep.MONTH, () -> deep.sparql("SELECT ?w ?wLabel ?j ?n ?d ?part ?isLabel WHERE{{SELECT ?w ?j ?n WHERE{VALUES ?j{wdt:P161 wdt:P725 wdt:P57 wdt:P58 wdt:P170 wdt:P86 wdt:P162}?w ?j wd:" + q + ";wikibase:sitelinks ?n}ORDER BY DESC(?n)LIMIT 80}"
                + "OPTIONAL{?w wdt:P31 ?is}OPTIONAL{?w wdt:P577|wdt:P580 ?d}"
                + "OPTIONAL{?w p:P161|p:P725 ?s.?s ps:P161|ps:P725 wd:" + q + " . OPTIONAL{?s pq:P4633 ?r1}OPTIONAL{?s pq:P453/rdfs:label ?r2 FILTER(lang(?r2)=\"en\")}BIND(COALESCE(?r1,?r2)AS ?part)}" + Deep.LABELS + "}"));
    }

    /** One work for all its rows, with the first year it was shown. */
    private List<Work> sorted(List<JSONObject> rows) {
        Map<String, Work> by = new LinkedHashMap<>();
        for (JSONObject x : rows) {
            String name = Deep.label(x, "wLabel"), is = Deep.value(x, "isLabel").toLowerCase(Locale.ROOT), j = Deep.value(x, "j"), job;
            switch (j.substring(j.lastIndexOf('/') + 1)) {
                case "P161": job = "Actor"; break;
                case "P725": job = "Voice"; break;
                case "P57": job = "Director"; break;
                case "P58": job = "Writer"; break;
                case "P170": job = "Creator"; break;
                case "P86": job = "Composer"; break;
                case "P162": job = "Producer"; break;
                default: continue;
            }
            if (name.isEmpty() || is.contains("episode") || is.contains("season") || is.contains("film series") || is.contains("trilogy")) continue;
            boolean show = is.contains("series") || is.contains("television program") || is.contains("sitcom");
            if (!show && !is.contains("film") && !is.contains("movie")) continue;           // a play, a song, a game
            Work w = by.get(Deep.value(x, "w"));
            if (w == null) {
                by.put(Deep.value(x, "w"), w = new Work());
                w.kind = show ? Item.SERIES : Item.MOVIE; w.name = name;
                try { w.known = Integer.parseInt(Deep.value(x, "n")); } catch (NumberFormatException ignored) { }
            }
            int y = Deep.year(Deep.value(x, "d"));
            if (y > 0 && (w.year == 0 || y < w.year)) w.year = y;
            if (w.part.isEmpty()) w.part = Deep.value(x, "part");
            Deep.add(w.jobs, job);
        }
        List<Work> l = new ArrayList<>(by.values());
        l.sort((a, b) -> Integer.compare(b.known, a.known));
        for (Work w : l) {
            Map<String, String> m = discover.marks(w.kind, w.name, w.year);
            if (m != null) for (Map.Entry<String, String> k : m.entrySet()) w.marks.add(new Mark(k.getKey(), k.getValue(), 0));
        }
        return l;
    }

    /** The beginning of an article. */
    private String story(String page) throws IOException, JSONException {
        if (page.isEmpty()) return "";
        Object j = deep.deep("wiki/begin/" + page, Deep.MONTH, () -> Open.text(discover.open.wiki() + "/w/api.php?action=query&format=json&formatversion=2&redirects=1&prop=extracts&exintro=1&explaintext=1&titles=" + Http.enc(page), 25000));
        List<JSONObject> l = Deep.list(Deep.in(Deep.object(j), "query").opt("pages"));
        return l.isEmpty() ? "" : brief(Play.text(l.get(0), "extract"));
    }

    /** A picture at Commons and whom to name for it. Only free ones: one without a licence we know is not shown. */
    private void portrait(Person p, String address) throws IOException, JSONException {
        // "http://commons.wikimedia.org/wiki/Special:FilePath/Some%20name.jpg"
        int at = address.indexOf("Special:FilePath/");
        String name = at < 0 ? "" : address.substring(at + 17);
        if (name.isEmpty()) return;
        Object j = deep.deep("commons/" + name, Deep.MONTH, () -> Open.text(deep.tv.base("commons", "https://commons.wikimedia.org") + "/w/api.php?action=query&format=json&formatversion=2&prop=imageinfo&iiprop=url%7Cextmetadata&iiurlwidth=500&titles=File:" + name, 25000));
        List<JSONObject> l = Deep.list(Deep.in(Deep.object(j), "query").opt("pages")), i = l.isEmpty() ? l : Deep.list(l.get(0).opt("imageinfo"));
        if (i.isEmpty()) return;
        JSONObject said = Deep.in(i.get(0), "extmetadata");
        // Without the words that tell them where it was seen.
        String url = Deep.web(Play.text(i.get(0), "thumburl").replaceAll("\\?.*", "")), licence = said(said, "LicenseShortName"), who = said(said, "Artist");
        if (url.isEmpty() || !licence.toLowerCase(Locale.ROOT).matches("(public domain|cc0|cc[ -]by|pd|no restrictions).*")) return;
        p.picture = url;
        p.credit = (who.isEmpty() ? "" : who.substring(0, Math.min(100, who.length())) + ", ") + licence + ", Wikimedia Commons";
    }
    private static String said(JSONObject o, String k) { return Open.plain(Play.text(Deep.in(o, k), "value")).replaceAll("\\s+", " ").trim(); }
}
