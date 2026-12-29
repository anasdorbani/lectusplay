package dev.couch.browser;

import com.sun.net.httpserver.HttpServer;

import java.io.*;
import java.net.InetSocketAddress;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.util.*;

import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.RuntimeEnvironment;
import org.robolectric.annotation.Config;

/** Not a test: writes down what the real Java app makes of the golden questions, for apps/core/tests/golden.rs. */
@RunWith(RobolectricTestRunner.class)
@Config(sdk = 30, manifest = Config.NONE)
public class Golden {
    private static final String IN = System.getProperty("golden");

    private static String in(String s) { StringBuilder b = new StringBuilder(); for (int i = 0; i < s.length(); i++) if (s.startsWith("\\u", i)) { b.append((char) Integer.parseInt(s.substring(i + 2, i + 6), 16)); i += 5; } else b.append(s.charAt(i)); return b.toString(); }
    /** Safe in one field of one line. */
    private static String f(Object o) {
        if (o == null) return "\\0";
        String s = o.toString();
        StringBuilder b = new StringBuilder();
        for (int i = 0; i < s.length(); i++) { char c = s.charAt(i); if (c < ' ' || c == '\\' || c == 0x7f || c == 0x85 || c == 0x2028 || c == 0x2029) b.append(String.format("\\u%04x", (int) c)); else b.append(c); }
        return b.toString();
    }
    private static String row(Object... l) { StringBuilder b = new StringBuilder(); for (int i = 0; i < l.length; i++) b.append(i > 0 ? "\t" : "").append(f(l[i])); return b.append('\n').toString(); }
    private static String n(Titles.Name n) { return n.title + "|" + n.lang + "|" + n.year + "|" + n.quality + "|" + n.extra + "|" + n.season + "|" + n.tag; }
    private static String name(String raw, byte kind) { try { return n(kind == Item.LIVE ? Titles.read(raw, true) : Titles.title(raw, kind == Item.SERIES)); } catch (RuntimeException e) { return "EXCEPTION " + e.getClass().getSimpleName(); } }

    @Test public void names() throws Exception {
        try (Writer o = Files.newBufferedWriter(Paths.get(IN, "names.out"))) {
            for (String l : Files.readAllLines(Paths.get(IN, "names.txt"))) {
                String s = in(l);
                Titles.Name m = Titles.safe(s, Item.MOVIE);
                String cat;
                try { cat = Titles.category(s); } catch (RuntimeException e) { cat = "EXCEPTION"; }
                java.util.regex.Matcher e = Titles.EPISODE.matcher(s);
                String ep = "-";
                if (e.matches()) ep = e.group(1) + "|" + e.group(2) + "|" + e.group(3) + "|" + e.group(4) + "|" + e.group(5) + "|" + e.group(6);
                o.write(row(l, name(s, Item.MOVIE), name(s, Item.SERIES), name(s, Item.LIVE), Titles.group(m.title), Titles.plain(s), Titles.same(s), cat, Titles.language(s), Titles.genres(s), Titles.adult(s), From.in(s), Titles.spoken(s), Titles.asked(Titles.plain(s)), String.join(" ", Catalog.split(s)), ep));
            }
        }
    }

    /** Which line of names.txt comes where, sorted by name. */
    @Test public void order() throws Exception {
        List<String> l = Files.readAllLines(Paths.get(IN, "names.txt"));
        Item[] t = new Item[l.size()];
        Map<Item, Integer> at = new IdentityHashMap<>();
        for (int i = 0; i < t.length; i++) { t[i] = new Item(); t[i].name = in(l.get(i)); at.put(t[i], i); }
        Arrays.sort(t, Catalog.order("name"));
        try (Writer o = Files.newBufferedWriter(Paths.get(IN, "order.out"))) { for (Item x : t) o.write(at.get(x) + "\n"); }
    }

    private static HttpServer serve(Path set) throws IOException {
        HttpServer h = HttpServer.create(new InetSocketAddress("127.0.0.1", 0), 0);
        h.createContext("/", x -> {
            String q = "" + x.getRequestURI().getQuery(), p = x.getRequestURI().getPath();
            int a = q.indexOf("action=");
            byte[] b;
            if (p.endsWith("player_api.php") && a < 0) b = "{\"user_info\":{\"auth\":1,\"status\":\"Active\",\"exp_date\":null,\"max_connections\":\"2\"},\"server_info\":{\"timezone\":\"Europe/Paris\"}}".getBytes(StandardCharsets.UTF_8);
            else { Path f = set.resolve(a >= 0 ? q.substring(a + 7) + ".json" : p.substring(1)); b = Files.exists(f) ? Files.readAllBytes(f) : new byte[0]; }
            x.sendResponseHeaders(200, b.length == 0 ? -1 : b.length);
            if (b.length > 0) x.getResponseBody().write(b);
            x.close();
        });
        h.setExecutor(java.util.concurrent.Executors.newCachedThreadPool());
        h.start();
        return h;
    }

    private static String key(Item t) { return t == null ? null : t.kind + ":" + t.xid; }
    private static String keys(List<Item> l) { StringBuilder b = new StringBuilder(); for (Item t : l) b.append(b.length() > 0 ? " " : "").append(key(t)); return b.toString(); }

    @Test public void services() throws Exception {
        File[] sets = new File(IN, "sets").listFiles(File::isDirectory);
        Arrays.sort(sets);
        for (File set : sets) {
            boolean list = new File(set, "list.m3u").exists(), big = set.getName().equals("big");
            HttpServer h = serve(set.toPath());
            TvDb db = new TvDb(RuntimeEnvironment.getApplication());
            db.getWritableDatabase().execSQL("DELETE FROM item"); db.getWritableDatabase().execSQL("DELETE FROM cat"); db.getWritableDatabase().execSQL("DELETE FROM service"); db.getWritableDatabase().execSQL("DELETE FROM part");
            Sync sync = new Sync(db);
            Http.dir = RuntimeEnvironment.getApplication().getCacheDir();
            TvDb.Service s = new TvDb.Service();
            s.name = "My TV"; s.user = "u"; s.pass = "p"; s.kind = list ? "m3u" : "xtream"; s.server = "http://127.0.0.1:" + h.getAddress().getPort() + (list ? "/list.m3u" : "");
            db.save(s);
            sync.update(s, w -> { });
            try (Writer o = Files.newBufferedWriter(new File(set, "java.out").toPath())) {
                for (TvDb.Cat c : db.cats()) o.write(row("cat", c.kind, c.id, c.name, c.lang, c.genres, c.adult, c.count));
                if (!big) {
                    try (android.database.Cursor c = db.getReadableDatabase().rawQuery("SELECT kind,xid,name,cat,icon,year,rating,added,lang,quality,adult,num,archive,epg,genres,ext,url,about,extra,season,tag FROM item WHERE service=? ORDER BY id", new String[]{"" + s.id})) {
                        while (c.moveToNext()) { Object[] r = new Object[22]; r[0] = "item"; for (int i = 0; i < 21; i++) r[i + 1] = i == 6 ? (Object) Math.round(c.getFloat(6) * 1000) : c.isNull(i) ? null : c.getString(i); o.write(row(r)); }
                    }
                    try (android.database.Cursor c = db.getReadableDatabase().rawQuery("SELECT show,season,num,id,title,url FROM part ORDER BY rowid", null)) { while (c.moveToNext()) o.write(row("part", c.getString(0), c.getInt(1), c.getInt(2), c.getString(3), c.getString(4), c.getString(5))); }
                }
                for (int m = 0; m < (big ? 1 : 3); m++) {
                    boolean merge = m != 2, best = m == 0, adult = m == 0;
                    Catalog c = new Catalog(db, merge, best, adult);
                    o.write(row("catalog", merge, best, adult, c.channels.size(), c.movies.size(), c.shows.size()));
                    if (!big) for (List<Item> l : Arrays.asList(c.channels, c.movies, c.shows)) for (Item t : l) {
                        List<Item> all = new ArrayList<>();
                        for (Item v = t; v != null; v = v.next) all.add(v);
                        o.write(row("title", keys(all), t.name, t.year, t.genres, t.added, Math.round(t.rating * 1000), String.join("|", t.marks()), Long.toString(c.from(t)), c.cats.size() > t.cat && t.cat >= 0 ? c.cats.get(t.cat).id : null));
                        if (all.size() > 1 && m == 0) for (int lang : new int[]{0, 1, 2}) { List<Item> v = Catalog.versions(t, true, lang); o.write(row("versions", lang, keys(v), String.join("|", c.labels(v)))); }
                    }
                    if (m == 0) for (List<Item> l : Arrays.asList(c.channels, c.movies, c.shows)) { List<Item> by = new ArrayList<>(l); by.sort(Catalog.order("name")); o.write(row("order", keys(by))); }
                    if (m == 0) {
                        Map<String, List<Groups.Sub>> g = Groups.all(c, Titles.GENRES);
                        for (String x : Titles.GENRES) for (Groups.Sub y : g.get(x)) o.write(row("group", x, y.name, keys(y.items)));
                        for (byte k = 1; k < 3; k++) for (From.Shown x : c.front(k).on) o.write(row("on", k, x.from().name, x.count, keys(x.top)));
                    }
                    for (String q : Files.readAllLines(new File(set, "queries.txt").toPath())) for (int kinds : m == 0 ? new int[]{7, 2} : new int[]{7}) {
                        Catalog.Found r = c.search(q, kinds, 50);
                        StringBuilder a = new StringBuilder(), b = new StringBuilder();
                        for (Catalog.Hit x : r.hits) a.append(x.level).append('/').append(key(x.item)).append(' ');
                        for (Catalog.Hit x : r.others) b.append(x.level).append('/').append(key(x.item)).append(' ');
                        o.write(row("search", q, kinds, a, b, r.instead));
                    }
                }
                if (new File(set, "episodes.txt").exists()) for (String l : Files.readAllLines(new File(set, "episodes.txt").toPath())) {
                    for (Play.Episode e : Play.episodes(new org.json.JSONObject(l), "The Keeper's Log")) o.write(row("episode", e.id, e.season, e.num, e.title, e.ext, e.secs, e.pic == null ? "" : e.pic, e.plot == null ? "" : e.plot, Tv.day(e.day).isEmpty() ? "" : e.day, e.added));
                }
                if (new File(set, "guide.xml").exists()) {
                    s.foundGuide = "http://127.0.0.1:" + h.getAddress().getPort() + "/guide.xml";
                    sync.guide(s, 20000, 20000);
                    try (android.database.Cursor c = db.getReadableDatabase().rawQuery("SELECT epg,start,stop,title,text FROM prog ORDER BY epg,start,title", null)) { while (c.moveToNext()) o.write(row("prog", c.getString(0), c.getLong(1), c.getLong(2), c.getString(3), c.isNull(4) ? null : c.getString(4))); }
                }
            }
            h.stop(0);
            db.close();
        }
    }
}
