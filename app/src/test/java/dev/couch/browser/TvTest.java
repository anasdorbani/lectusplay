package dev.couch.browser;

import static org.junit.Assert.*;

import android.content.Context;

import org.junit.Before;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.RuntimeEnvironment;
import org.robolectric.annotation.Config;

import java.util.List;

/** Names, updates, the guide and search, against the pretend service in tests/fake_tv.py. */
@RunWith(RobolectricTestRunner.class)
@Config(sdk = 30)
public class TvTest {
    private TvDb db;
    private Sync sync;

    @Before public void start() throws Exception {
        Context c = RuntimeEnvironment.getApplication();
        db = new TvDb(c);
        sync = new Sync(db);
        Http.dir = c.getCacheDir();
    }

    private static void name(String raw, boolean channel, String title, int lang, int year, int quality) {
        Titles.Name n = Titles.read(raw, channel);
        assertEquals(raw, title + "/" + lang + "/" + year + "/" + quality, n.title + "/" + n.lang + "/" + n.year + "/" + n.quality);
    }

    @Test public void readsMessyNames() {
        name("EN - The General (1926) [4K]", false, "The General", 1, 1926, 4);
        name("|FR| Nosferatu (1922) VOSTFR", false, "Nosferatu", 2, 1922, 0);
        name("UK: Pitch One FHD", true, "Pitch One", 1, 0, 3);
        name("UK| PITCH ONE ᴴᴰ", true, "PITCH ONE", 1, 0, 2);
        name("UK| PITCH ONE ˢᴰ", true, "PITCH ONE", 1, 0, 1);
        name("PITCH ONE ˢ D", true, "PITCH ONE", 0, 0, 1);
        name("UK| PITCH ONE ᶠᴴᴰ", true, "PITCH ONE", 1, 0, 3);
        name("UK| PITCH ONE ᴴᴰ ʳᵃʷ", true, "PITCH ONE", 1, 0, 2);
        name("[DE] Metropolis 1927 1080p", false, "Metropolis", 5, 1927, 3);
        name("1917 (2019)", false, "1917", 0, 2019, 0);
        name("2012", false, "2012", 0, 0, 0);
        name("It (2017)", false, "It", 0, 2017, 0);
        name("The HD Murders", false, "The HD Murders", 0, 0, 0);
        name("Blade Runner 2049 (2017)", false, "Blade Runner 2049", 0, 2017, 0);
        name("4K-EN - Charade - 1963", false, "Charade", 1, 1963, 4);
        name("HBO", true, "HBO", 0, 0, 0);
        name("Go - Kart (2020)", false, "Go - Kart", 0, 2020, 0);
        name(null, true, "", 0, 0, 0);
        name("  ", false, "", 0, 0, 0);
        assertEquals("Action & adventure", Titles.category("|EN| ACTION & ADVENTURE"));
        assertEquals(1, Titles.language("English Movies")); assertEquals(3, Titles.language("افلام عربية")); assertEquals(2, Titles.language("FR | COMEDIE"));
        assertEquals("Award shows are not war films", 0, Titles.genres("Awards"));
        assertTrue(Titles.adult("XXX") && Titles.adult("Adults 18+") && !Titles.adult("Adulting 101"));
    }

    private static String groups(String[] cats, String... names) {
        List<TvDb.Cat> c = new java.util.ArrayList<>();
        for (String n : cats) { TvDb.Cat k = new TvDb.Cat(); k.name = Titles.category(n); k.lang = Titles.language(n); c.add(k); }
        List<Item> l = new java.util.ArrayList<>();
        for (String n : names) {
            int at = n.indexOf('@');
            Item t = new Item();
            t.xid = "" + l.size(); t.name = Titles.read(at < 0 ? n : n.substring(at + 1), true).title; t.cat = (short) (at < 0 ? -1 : n.charAt(0) - '0');
            l.add(t);
        }
        StringBuilder b = new StringBuilder();
        for (Groups.Sub s : Groups.split(l, c)) b.append(b.length() > 0 ? ", " : "").append(s.name).append(' ').append(s.items.size());
        return b.toString();
    }

    @Test public void findsBrandsInChannelNames() {
        assertEquals("beIN Sports 6, Sky Sports 4, Canal+ 3, ESPN 3, RMC Sport 3, Other 4", groups(new String[0],
                "AR: beIN SPORTS 1 HD", "BEIN SPORTS MAX 4", "|AR| beIN Sports 2 FHD", "AR beIN SPORTS 3", "\u0628\u064a \u0627\u0646 \u0633\u0628\u0648\u0631\u062a 4", "BEIN: SPORTS 5 4K",
                "|UK| SKY SPORTS F1 FHD", "UK: Sky Sports News", "UK| Sky Sports Golf HD", "SKY SPORTS CRICKET",
                "FR| Canal+ Sport HD", "FR - CANAL+ FOOT", "FR: Canal Plus Sport 360", "US: ESPN 2", "ESPN", "US| ESPN2 HD", "FR| RMC Sport 1", "RMC SPORT 3 UHD", "FR: RMC Sport 2",
                "Sport 1", "SPORT 2", "Sports 3 HD", "Channel 4"));
        assertEquals("Arabic names, with and without the word for channel", "\u0627\u0644\u0645\u064a\u0646\u0627\u0621 4, Other 8", groups(new String[0],
                "AR: \u0642\u0646\u0627\u0629 \u0627\u0644\u0645\u064a\u0646\u0627\u0621 1", "\u0627\u0644\u0645\u064a\u0646\u0627\u0621 2 HD", "AR| \u0627\u0644\u0645\u064a\u0646\u0627\u0621 \u0663", "\u0627\u0644\u0645\u064a\u0646\u0627\u0621 4",
                "Aa", "Bb", "Cc", "Dd", "Ee", "Ff", "Gg", "Hh"));
        assertEquals("what is left goes by category", "English 5, Harbour 4, Rowing 3, Other 1", groups(new String[]{"EN | SPORTS", "EN | ROWING"},
                "0@Harbour 1", "0@HARBOUR 2", "1@Harbour 3", "0@Harbour 4", "0@Pitch One", "0@Stade Un", "0@Court Two", "0@Live 1", "0@Live 2", "1@Oar", "1@Regatta", "1@Eight Men", "Lone"));
        assertEquals("one group is no choice", "", groups(new String[0], "A1", "A2", "A3", "A4", "A5", "A6", "A7", "A8", "A9", "B1", "B2", "B3", "B4"));
        assertEquals("too few to split", "", groups(new String[0], "Harbour 1", "Harbour 2", "Harbour 3", "Pitch 1", "Pitch 2", "Pitch 3"));
    }

    /** More titles than are read in one go: none is lost or twice there, and they keep their order. */
    @Test public void readsLongListsInPieces() throws Exception {
        TvDb.Service s = service("test", "x");
        db.save(s);
        android.database.sqlite.SQLiteDatabase d = db.getWritableDatabase();
        d.beginTransaction();
        for (int i = 0; i < 9001; i++) d.execSQL("INSERT INTO item(service,kind,xid,name,num,adult,about) VALUES(?,1,?,?,?,?,?)", new Object[]{i % 10 == 9 ? -s.id : s.id, "x" + i, "Title number " + i + "x", 9001 - i, i % 100 == 0 ? 1 : 0, "A story.\nZelda Marsh" + i});
        d.setTransactionSuccessful();
        d.endTransaction();
        Catalog c = new Catalog(db, true, true, false);
        assertEquals(9001 - 900 - 91, c.movies.size());
        for (int i = 1; i < c.movies.size(); i++) assertTrue(c.movies.get(i - 1).num < c.movies.get(i).num);
        assertEquals("people are found too, though their names are read later", "Title number 8998x", c.search("Zelda Marsh8998", 7, 5).others.get(0).item.name);
    }

    private static String all(Catalog c) {
        StringBuilder b = new StringBuilder();
        for (List<Item> l : java.util.Arrays.asList(c.channels, c.movies, c.shows)) for (Item h : l) { b.append('\n'); for (Item t = h; t != null; t = t.next) b.append(t.key()).append('|').append(t.name).append('|').append(t.id).append(' ').append(t.added).append(' ').append(t.genres).append(' ').append(t.num).append(' ').append(t.year).append(' ').append(t.cat).append(' ').append(t.lang).append(' ').append(t.quality).append(' ').append(t.archive).append(' ').append(t.season).append(' ').append(t.extra).append(' ').append(t.adult).append(' ').append(t.rating).append(' ').append(t.epg).append(' ').append(t.tag).append(';'); }
        return b.toString();
    }

    private static Play.Episode came(int season, int num, long added, String day) { Play.Episode e = new Play.Episode(); e.season = season; e.num = num; e.added = added * 1000; e.day = day; e.title = "T" + num; return e; }

    /** Which episode is the news: the last one the service got, a whole season as one, and the last in order when it does not say. */
    @Test public void theLatestEpisode() {
        java.util.List<Play.Episode> l = new java.util.ArrayList<>();
        assertNull(News.latest(l, 0));
        for (int i = 1; i < 5; i++) l.add(came(1, i, 1000000 + i * 700000, "2020-01-0" + i));
        News.New n = News.latest(l, 5);
        assertEquals("S1 E4|Season 1, episode 4, T4|2020-01-04", n.brief() + "|" + n.words() + "|" + n.day);
        l.add(0, came(1, 0, 9000000, "2020-02-01"));                                       // an older one that came later
        assertEquals("S1 E0", News.latest(l, 5).brief());
        for (int i = 1; i < 9; i++) l.add(came(2, i, 90000000 + i, ""));
        n = News.latest(l, 5);
        assertEquals("S2 E1\u20138|Season 2, episodes 1 to 8", n.brief() + "|" + n.words());
        for (Play.Episode e : l) e.added = 90000000000L;
        assertEquals("Seasons 1 to 2", News.latest(l, 5).words());
        for (Play.Episode e : l) e.added = 0;
        n = News.latest(l, 1700000000000L);
        assertEquals("S2 E8", n.brief());
        assertEquals("Added " + Tv.date(1700000000000L), n.dates());
        assertEquals("14 Dec 2026", Tv.day("2026-12-14")); assertEquals("1 Feb 2026", Tv.day("2026-2-1 10:00:00"));
        for (String bad : new String[]{null, "", "0000-00-00", "1970-01-01", "soon", "2026-13-40"}) assertEquals("", Tv.day(bad));
        assertEquals("today", Tv.date(System.currentTimeMillis()));
        n.day = "2999-01-01"; assertFalse(n.dates().contains("2999"));
        n.day = "2023-11-01"; assertEquals("Added " + Tv.date(1700000000000L) + ", released 1 Nov 2023", n.dates()); assertEquals("S2 E8  Nov 2023", n.label());
        Play.Episode e = came(1, 1, 0, "2026-12-14");
        assertEquals("14 Dec 2026", e.note("")); e.secs = 2940; assertEquals("49 min, 14 Dec 2026", e.note("")); assertEquals("Watched, 14 Dec 2026", e.note("Watched"));
        e.day = "?"; assertEquals("49 min", e.note(""));
    }

    /** Days the service leaves out come from TVmaze, but not those of another show. */
    @Test public void daysFromTvmaze() throws Exception {
        try (Odd o = new Odd()) {
            Tv tv = Tv.get(RuntimeEnvironment.getApplication());
            tv.keep("test.tvmaze", o.at());
            tv.discover = new Discover(tv, RuntimeEnvironment.getApplication().getAssets());
            o.put("singlesearch", "{\"name\":\"Slow Harbour\",\"premiered\":\"2022-04-01\",\"_embedded\":{\"episodes\":[{\"season\":1,\"number\":2,\"name\":\"Fog\",\"airdate\":\"2022-04-08\"},{\"season\":1,\"number\":null}]}}");
            assertEquals("2022-04-08 Fog", String.join(" ", tv.discover.open.aired("Slow Harbour", 2022, true).get("1x2")));
            assertTrue(tv.discover.open.aired("Slow Harbour", 1999, true).isEmpty());
            assertTrue(tv.discover.open.aired("Fast Harbour", 0, true).isEmpty());
            Item t = new Item(); t.kind = Item.SERIES; t.name = "Slow Harbour"; t.year = 2022;
            java.util.List<Play.Episode> l = new java.util.ArrayList<>(java.util.Arrays.asList(came(1, 1, 0, "2022-04-01"), came(1, 2, 0, "")));
            l.get(1).title = "";
            assertTrue(Play.dates(tv, t, l, false));
            assertEquals("2022-04-08 Fog", l.get(1).day + " " + l.get(1).title);
            assertFalse(Play.dates(tv, t, l, false));
        }
    }

    /** The copy that makes a start quick is the same as the real thing, and is only used while it belongs to it. */
    @Test public void theCopyOfTheLists() throws Exception {
        java.io.File f = new java.io.File(RuntimeEnvironment.getApplication().getNoBackupFilesDir(), "lists-test"), words = new java.io.File(f.getPath() + ".words");
        Catalog c = load(service("many", "x"));
        Catalog a = new Catalog(db, true, true, false, f);
        assertFalse(a.copied);
        a.finish(); a.keep();
        Catalog b = new Catalog(db, true, true, false, f);
        assertTrue(b.copied);
        // The rows of Movies and Shows: worked out once, then read back the same; not from a file that was cut off.
        assertTrue(rows(a).length() > 50);
        a.keepFronts();
        java.io.File r = new java.io.File(f.getPath() + ".rows");
        assertTrue(r.exists());
        assertEquals(rows(a), rows(new Catalog(db, true, true, false, f)));
        byte[] whole = java.nio.file.Files.readAllBytes(r.toPath());
        java.nio.file.Files.write(r.toPath(), java.util.Arrays.copyOf(whole, whole.length / 2));
        assertEquals(rows(a), rows(new Catalog(db, true, true, false, f)));
        r.delete();
        assertEquals(all(a), all(b));
        for (String q : new String[]{"loki", "keeper", "cary grant", "lokki", "39 steps", "\u0644\u0648\u0643\u064a"}) {
            List<Catalog.Hit> x = a.search(q, 7, 50).hits, y = b.search(q, 7, 50).hits;
            assertEquals(q, x.size(), y.size());
            for (int i = 0; i < x.size(); i++) assertEquals(x.get(i).item.key() + x.get(i).level, y.get(i).item.key() + y.get(i).level);
            assertEquals(q, a.search(q, 7, 50).others.size(), b.search(q, 7, 50).others.size());
        }
        Item t = b.movies.get(3);
        assertSame(t, b.head(b.get(t.key())));
        assertFalse("other settings, other lists", new Catalog(db, true, true, true, f).copied);
        assertFalse(new Catalog(db, false, true, false, f).copied);
        // Half a file, or one with rubbish in it, is as good as none.
        byte[] good = java.nio.file.Files.readAllBytes(f.toPath());
        for (int cut : new int[]{0, 1, 12, good.length / 2, good.length - 1}) { java.nio.file.Files.write(f.toPath(), java.util.Arrays.copyOf(good, cut)); Catalog x = new Catalog(db, true, true, false, f); assertFalse("" + cut, x.copied); assertEquals(all(a), all(x)); }
        byte[] bad = good.clone(); for (int i = 40; i < bad.length; i += 7) bad[i] ^= 0x55;
        java.nio.file.Files.write(f.toPath(), bad);
        assertEquals(a.size(), new Catalog(db, true, true, false, f).size());
        java.nio.file.Files.write(f.toPath(), good);
        assertTrue(words.delete());
        b = new Catalog(db, true, true, false, f);
        assertTrue(b.copied && !b.search("loki", 7, 5).hits.isEmpty());
        b.keep();
        assertTrue("made again", words.exists());
        // Hiding a language, or an update, makes it out of date.
        List<TvDb.Cat> cats = db.cats();
        cats.get(0).hidden = true;
        db.hide(cats);
        assertFalse(new Catalog(db, true, true, false, f).copied);
        cats.get(0).hidden = false;
        db.hide(cats);
        assertTrue(new Catalog(db, true, true, false, f).copied);
        sync.update(db.services().get(0), w -> { });
        assertFalse(new Catalog(db, true, true, false, f).copied);
    }

    private static String rows(Catalog c) {
        StringBuilder b = new StringBuilder();
        for (byte k = 1; k < 3; k++) {
            Catalog.Front f = c.front(k);
            b.append(f.kinds).append(java.util.Arrays.toString(f.count)).append(java.util.Arrays.toString(f.langs));
            java.util.List<java.util.List<Item>> l = new java.util.ArrayList<>(f.lately);
            l.add(f.fresh); l.add(f.rated);
            for (From.Shown s : f.on) { b.append(s.which).append('/').append(s.count); l.add(s.top); }
            for (java.util.List<Item> x : l) { b.append('|'); for (Item t : x) b.append(t.key()).append(' '); }
        }
        return b.toString();
    }

    /** A server in trouble answers with an empty list. */
    @Test public void anEmptyListDoesNotReplaceAGoodOne() throws Exception {
        Catalog c = load(service("test", "x"));
        TvDb.Service s = db.services().get(0);
        s.user = "hollow";
        db.save(s);
        String[] why = {""};
        sync.update(s, new Sync.Progress() { @Override public void at(String w) { } @Override public void failed(String w, String brief) { why[0] += w; } });
        assertEquals(c.channels.size(), new Catalog(db, true, true, true).channels.size());
        assertTrue(why[0], why[0].contains("no channels"));
    }

    @Test public void splitsTwentyThousandChannelsQuickly() {
        List<Item> l = new java.util.ArrayList<>();
        for (int i = 0; i < 20000; i++) { Item t = new Item(); t.xid = "" + i; t.cat = -1; t.name = "Brand" + (char) ('a' + i % 26) + (char) ('a' + i / 26 % 26) + " SPORTS " + i; l.add(t); }
        long t = System.nanoTime();
        List<Groups.Sub> s = Groups.split(l, new java.util.ArrayList<>());
        long ms = (System.nanoTime() - t) / 1000000;
        System.out.println("20,000 channels split in " + ms + " ms");
        assertEquals("40 and the rest", 41, s.size());
        assertTrue(ms < 1500);
    }

    @Test public void readsTimes() {
        assertEquals(1766695500000L, Sync.time("20251225204500 +0000"));
        assertEquals(1766695500000L - 3600000, Sync.time("20251225204500 +0100"));
        assertEquals(0, Sync.time("soon"));
        TvDb.Service s = new TvDb.Service();
        s.server = "tv.example.com:8080/get.php?username=ann&password=b%26c&type=m3u_plus";
        Sync.tidy(s);
        assertEquals("http://tv.example.com:8080 ann b&c", s.server + " " + s.user + " " + s.pass);
        s.zone = "Europe/London";
        Item i = new Item(); i.xid = "7";
        assertEquals("http://tv.example.com:8080/timeshift/ann/b%26c/90/2026-07-01:21-00/7.ts", Sync.past(s, i, null, null, Sync.time("20260701200000 +0000"), Sync.time("20260701213000 +0000"), false));
    }

    static TvDb.Service service(String user, String pass) {
        TvDb.Service s = new TvDb.Service();
        s.name = "My TV"; s.server = "127.0.0.1:8099"; s.user = user; s.pass = pass;
        return s;
    }

    private Catalog load(TvDb.Service s) throws Exception {
        db.save(s);
        sync.update(s, w -> { });
        return new Catalog(db, true, true, true);
    }

    private static String top(Catalog c, String q) { List<Catalog.Hit> h = c.search(q, 7, 5).hits; return h.isEmpty() ? "nothing" : h.get(0).item.name; }

    @Test public void updatesAndSearches() throws Exception {
        TvDb.Service s = service("test", "x");
        Catalog c = load(s);
        assertEquals(4, s.screens);
        assertTrue(s.expires > System.currentTimeMillis());
        assertEquals("13 channels, 19 movies, 3 shows", c.channels.size() + " channels, " + c.movies.size() + " movies, " + c.shows.size() + " shows");
        Item night = c.search("night of the living dead", 7, 1).hits.get(0).item;
        assertEquals(3, Catalog.versions(night, true).size());
        assertEquals("4K", Catalog.versions(night, true).get(0).quality());
        assertEquals("The General", top(c, "generl"));
        assertEquals("general", c.search("generl", 7, 5).instead);
        assertEquals("Metropolis", top(c, "metro"));
        assertEquals("a story is not a name", "nothing", top(c, "lighthouse"));
        assertEquals("nothing", top(c, "old zombie movie"));
        assertEquals("a kind stands apart", 0, c.search("horror", 7, 9).hits.size());
        assertTrue((c.search("horror movies", 7, 9).others.get(0).item.genres & 1 << 10) != 0);
        assertEquals("Nosferatu", top(c, "nosfaratu"));
        boolean actor = false;
        assertTrue(c.search("ada marsh", 7, 5).hits.isEmpty());
        for (Catalog.Hit h : c.search("ada marsh", 7, 5).others) actor |= h.item.name.equals("The Keeper's Log");
        assertTrue(actor);
        assertTrue(c.search("", 7, 5).hits.isEmpty() && c.search("!!", 7, 5).hits.isEmpty());
        assertFalse(c.like(night, 5).isEmpty());
        assertSame(night, c.head(c.get(night.next.key())));
        assertNull(c.get("nonsense"));
        assertTrue(sync.guide(s, 2, 2) > 500);
        long now = System.currentTimeMillis();
        List<TvDb.Show> l = db.shows(s.id, "pitch", now, now + 3600000 * 3);
        assertTrue(l.get(0).at(now));
        assertFalse(db.soon("harbour city", now, now + 86400000L, 5).isEmpty());
        assertTrue(db.soon("%", now, now + 86400000L, 5).isEmpty());
        // Leaving a language out survives the next update.
        List<TvDb.Cat> cats = db.cats();
        for (TvDb.Cat k : cats) k.hidden = k.lang == 2;
        db.hide(cats);
        sync.update(s, w -> { });
        for (Item i : new Catalog(db, true, true, true).channels) assertNotEquals(2, i.lang);
        // A failed update keeps what was there.
        Http.text("http://127.0.0.1:8099/test/break?w=api");
        try { sync.update(s, w -> { }); fail(); } catch (Sync.Problem e) { assertEquals("server", e.kind); } finally { Http.text("http://127.0.0.1:8099/test/break?w="); }
        assertFalse(new Catalog(db, true, true, true).isEmpty());
    }

    @Test public void saysWhyALoginFails() throws Exception {
        try { sync.login(service("test", "wrong")); fail(); } catch (Sync.Problem e) { assertEquals("login", e.kind); }
        TvDb.Service s = service("a", "b");
        s.server = "127.0.0.1:1";
        try { sync.login(s); fail(); } catch (Sync.Problem e) { assertEquals("server", e.kind); }
        s.server = "127.0.0.1:8099/list.m3u";
        try { sync.login(s); fail(); } catch (Sync.Problem e) { assertEquals("server", e.kind); }
    }

    /** However a list of addresses is typed or pasted. */
    @Test public void readsSeveralAddresses() {
        TvDb.Service s = new TvDb.Service();
        s.server = " a.example.com:8080, HTTP://B.example.com/ ;c.example.com"; s.user = "ann"; s.pass = "b";
        s.more = "a.example.com:8080/\nhttp://d.example.com/get.php?username=eve&password=x;y&type=m3u\nhttp://e.example.comhttps://f.example.com:443/player_api.php\n\n!!";
        Sync.tidy(s);
        assertEquals("http://a.example.com:8080 HTTP://B.example.com http://c.example.com http://d.example.com http://e.example.com https://f.example.com:443", String.join(" ", Ways.all(s)));
        assertEquals("the login stays the typed one", "ann b", s.user + " " + s.pass);
        String was = s.server + s.more;
        Sync.tidy(s);
        assertEquals(was, s.server + s.more);
        s.server = "http://a.example.com/get.php?username=eve&password=x;y,z&type=m3u"; s.more = "";
        Sync.tidy(s);
        assertEquals("http://a.example.com eve x;y,z", s.server + " " + s.user + " " + s.pass + s.more);
    }

    private static final String GONE = "http://127.0.0.1:1";

    /** The address in use goes down: another one of the list takes over, for everything, and also after a restart. */
    @Test public void anotherAddressTakesOver() throws Exception {
        try (Odd a = new Odd(); Odd b = new Odd(); Odd page = new Odd()) {
            for (Odd o : new Odd[]{a, b}) {
                o.put("get_vod_streams", movies(0, 5));
                o.put("get_vod_info", "{\"info\":{\"plot\":\"" + (o == a ? "A" : "B") + "\"}}");
            }
            page.put("player_api", "<html>This name is for sale</html>");
            TvDb.Service s = odd(a, "xtream");
            s.more = GONE + "\n" + page.at() + "\n" + b.at();
            db.save(s);
            sync.update(s, w -> { });
            Catalog c = now();
            assertEquals(5, c.movies.size());
            assertEquals(a.at(), Ways.now(s));
            assertEquals("A", sync.info(s, c.movies.get(0)).getJSONObject("info").getString("plot"));
            String[] told = {null};
            sync.moved = (x, to) -> told[0] = to;

            a.close();
            assertEquals("B", sync.info(s, c.movies.get(1)).getJSONObject("info").getString("plot"));
            assertEquals(b.at(), Ways.now(s));
            assertEquals(b.at(), told[0]);
            assertEquals("what is stored stays written for the first", a.at(), db.services().get(0).server);
            assertEquals(b.at() + "/movie/u/p/3.mkv", Ways.real(Sync.play(s, c.movies.get(3), "mkv", null, false)));
            assertEquals(b.at() + "/logo.png", Ways.real(a.at() + "/logo.png"));
            assertEquals("only whole addresses", a.at() + "1/logo.png", Ways.real(a.at() + "1/logo.png"));
            assertEquals("the works of this one are asked at once", Ways.MOVED, sync.find(s, a.at()));
            sync.login(s);
            sync.update(s, w -> { });

            db.close();
            db = new TvDb(RuntimeEnvironment.getApplication());
            sync = new Sync(db);
            s = db.services().get(0);
            assertEquals("after a restart too", b.at(), Ways.now(s));
            assertEquals("sorted lists stay as they are", 5, now().movies.size());

            // And now none is left: it says so, and does not look again and again.
            b.close();
            try { sync.login(s); fail(); } catch (Sync.Problem e) { assertTrue(e.getMessage(), e.getMessage().startsWith("None of your 4 addresses")); }
            long t = System.nanoTime();
            assertEquals(Ways.NONE, sync.find(s, b.at()));
            assertTrue(System.nanoTime() - t < 50000000L);
            assertEquals(b.at(), Ways.now(s));
        }
    }

    /** A title that fails at a working address is no reason to change it, and a silent address does not hold up the others. */
    @Test public void changesOnlyWhenTheAddressIsDown() throws Exception {
        try (Odd a = new Odd(); Odd b = new Odd()) {
            a.send("get_vod_info", "404 Not Found", "", new byte[0], 0);
            b.put("get_vod_info", "{\"info\":{}}");
            TvDb.Service s = odd(a, "xtream");
            s.more = b.at();
            Sync.tidy(s); db.save(s); db.services();
            Item t = new Item(); t.kind = Item.MOVIE; t.xid = "5"; t.service = (short) s.id;
            try { sync.info(s, t); fail(); } catch (java.io.IOException e) { assertEquals(a.at(), Ways.now(s)); }

            java.util.concurrent.CountDownLatch end = new java.util.concurrent.CountDownLatch(1);
            a.on("player_api", o -> end.await(20, java.util.concurrent.TimeUnit.SECONDS));
            sync = new Sync(db);
            long at = System.nanoTime();
            assertEquals(Ways.MOVED, sync.find(s, a.at()));
            assertTrue((System.nanoTime() - at) / 1000000 + " ms", System.nanoTime() - at < 4e9);
            assertEquals(b.at(), Ways.now(s));

            // Typed again with the silent one in front: the one that answers comes first.
            TvDb.Service n = service("u", "p");
            n.server = a.at() + " " + b.at();
            sync.enter(n);
            end.countDown();
            assertEquals(b.at() + " " + a.at(), n.server + " " + n.more);
            assertEquals(1, n.screens);
            b.put("player_api", "{\"user_info\":{\"auth\":0}}");
            n.more = GONE;
            try { sync.enter(n); fail(); } catch (Sync.Problem e) { assertEquals("the answer that says most", "login", e.kind); }
        }
    }

    /** A server that hangs up, as some do to a VPN, is not the same as nobody being there. */
    @Test public void saysWhatAnAddressDid() throws Exception {
        try (Odd busy = new Odd(); Odd page = new Odd(); java.net.ServerSocket shut = new java.net.ServerSocket(0, 9, java.net.InetAddress.getByName("127.0.0.1"))) {
            Thread t = new Thread(() -> { try { while (true) try (java.net.Socket c = shut.accept()) { c.getInputStream().read(new byte[4096]); } } catch (java.io.IOException e) { /* closed */ } });
            t.setDaemon(true); t.start();
            busy.send("player_api", "503 Busy", "", new byte[0], 0);
            page.put("player_api", "<html>For sale</html>");
            String hung = "http://127.0.0.1:" + shut.getLocalPort();
            TvDb.Service s = service("u", "p");
            s.server = hung; s.more = busy.at() + " " + page.at() + " " + GONE;
            Sync.tidy(s);
            try { sync.enter(s); fail(); } catch (Sync.Problem e) { assertEquals("server", e.kind); }
            assertEquals("Turned away", Ways.mark(s, hung).words);
            assertEquals("Error 503", Ways.mark(s, busy.at()).words);
            assertEquals("Not a TV service", Ways.mark(s, page.at()).words);
            assertEquals("No answer", Ways.mark(s, GONE).words);
        }
    }

    /** A long list is asked a few at a time, and every one of them gets its dot, also those after the first that works. */
    @Test public void aLongListOfAddresses() throws Exception {
        java.util.concurrent.atomic.AtomicInteger in = new java.util.concurrent.atomic.AtomicInteger(), most = new java.util.concurrent.atomic.AtomicInteger();
        java.util.List<Odd> all = new java.util.ArrayList<>();
        try {
            StringBuilder b = new StringBuilder();
            for (int i = 0; i < 23; i++) {
                Odd o = new Odd();
                all.add(o);
                slow(o, 60, in, most);
                b.append(o.at()).append(' ');
            }
            TvDb.Service s = service("long", "p");
            s.server = b.toString();
            sync.enter(s);
            assertEquals(23, Ways.all(s).size());
            for (int i = 0; i < 100; i++) { boolean busy = false; for (String a : Ways.all(s)) busy |= Ways.mark(s, a).state == Ways.ASKED; if (!busy) break; Thread.sleep(50); }
            for (String a : Ways.all(s)) assertEquals(a, Ways.WORKS, Ways.mark(s, a).state);
            assertTrue(most.get() + " at once", most.get() <= 12);
        } finally { for (Odd o : all) o.close(); }
    }

    private static void slow(Odd o, long ms, java.util.concurrent.atomic.AtomicInteger in, java.util.concurrent.atomic.AtomicInteger most) {
        byte[] b = "{\"user_info\":{\"auth\":1,\"status\":\"Active\",\"max_connections\":\"1\"}}".getBytes();
        o.on("player_api", x -> { most.accumulateAndGet(in.incrementAndGet(), Math::max); Thread.sleep(ms); in.decrementAndGet(); x.write(("HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: " + b.length + "\r\n\r\n").getBytes()); x.write(b); });
    }

    /** An address that answers much sooner is used, but not while something plays, not after the viewer picked one, and not for a few ms. */
    @Test public void usesTheFastestAddress() throws Exception {
        assertTrue(Sync.clearly(600, 300));
        assertFalse("too little", Sync.clearly(600, 500));
        assertFalse("nobody notices", Sync.clearly(90, 20));
        java.util.concurrent.atomic.AtomicInteger in = new java.util.concurrent.atomic.AtomicInteger();
        try (Odd a = new Odd(); Odd b = new Odd(); Odd c = new Odd()) {
            slow(a, 500, in, in); slow(b, 380, in, in); slow(c, 20, in, in);
            TvDb.Service s = odd(a, "xtream");
            s.more = b.at() + " " + c.at() + " " + GONE;
            Sync.tidy(s); db.save(s); db.services();
            boolean[] may = {false};
            java.util.concurrent.atomic.AtomicInteger asked = new java.util.concurrent.atomic.AtomicInteger();
            sync.may = x -> { asked.incrementAndGet(); return may[0]; };
            sync.check(s, true);
            for (int i = 0; i < 100 && asked.get() == 0; i++) Thread.sleep(50);
            Thread.sleep(200);
            assertEquals("something is playing", a.at(), Ways.now(s));
            may[0] = true;
            sync = new Sync(db);
            sync.may = x -> true;
            String[] told = {null};
            sync.moved = (x, to) -> { told[0] = to; };
            sync.check(s, true);
            for (int i = 0; i < 200 && told[0] == null; i++) Thread.sleep(50);
            assertEquals(c.at(), told[0]);
            assertEquals(c.at(), Ways.now(s));
        }
    }

    @Test public void readsPlaylists() throws Exception {
        TvDb.Service s = service("", "");
        s.kind = "m3u"; s.server = "127.0.0.1:8099/list.m3u";
        Catalog c = load(s);
        assertEquals("13 1 1", c.channels.size() + " " + c.movies.size() + " " + c.shows.size());
        assertTrue(sync.guide(s, 1, 1) > 100);
    }

    @Test public void copesWithSixtyThousandTitles() throws Exception {
        long t = System.nanoTime();
        Catalog c = load(service("big", "x"));
        System.out.println("60,000 titles read in " + (System.nanoTime() - t) / 1000000 + " ms, " + c.size() + " kept");
        for (int i = 0; i < 5; i++) c.search("the paper engne", 7, 50);
        t = System.nanoTime();
        assertFalse(c.search("silnt river of the forest", 7, 50).hits.isEmpty());
        long ms = (System.nanoTime() - t) / 1000000;
        System.out.println("search took " + ms + " ms");
        assertTrue(ms < 400);
        for (String q : new String[]{"t", "the", "paper", "the paper e", "golden river"}) {
            for (int i = 0; i < 20; i++) c.search(q, 7, 80);
            t = System.nanoTime();
            for (int i = 0; i < 10; i++) c.search(q, 7, 80);
            ms = (System.nanoTime() - t) / 10000000;
            System.out.println("search for " + q + " took " + ms + " ms");
            assertTrue(q, ms < 30);
        }
    }

    // ---------------------------------------------------------------- versions and exact names

    private static void loki(String raw, boolean show, String lang, int year, String rest) {
        Titles.Name n = Titles.title(raw, show);
        int x = n.extra;
        String s = Titles.quality(n.quality) + ((x & Titles.HDR) != 0 ? " HDR" : "") + ((x & Titles.DOLBY) != 0 ? " DV" : "") + ((x & Titles.HEVC) != 0 ? " HEVC" : "") + ((x & Titles.THREE_D) != 0 ? " 3D" : "") + ((x & Titles.CAM) != 0 ? " CAM" : "")
                + ((x & Titles.SUBS) != 0 ? " subs" : "") + ((x & Titles.DUB) != 0 ? " dub" : "") + ((x & Titles.ALSO) != 0 ? " also" : "") + (n.season > 0 ? " s" + n.season : "") + (n.tag == null ? "" : " " + n.tag);
        assertEquals(raw, "loki/" + lang + "/" + year + "/" + rest, Titles.group(n.title) + "/" + Titles.SHORT[n.lang] + "/" + n.year + "/" + s.trim());
    }

    @Test public void takesNamesApart() {
        Object[][] all = {{"EN - Loki (2021)", "EN", 2021, ""}, {"IT| Loki", "IT", 0, ""}, {"Loki [4K]", "", 0, "4K"}, {"Loki 4K HDR", "", 0, "4K HDR"}, {"Loki (MULTI)", "MULTI", 0, ""}, {"NF - Loki", "", 0, "Netflix"},
                {"D+ - Loki (US)", "EN", 0, "Disney+"}, {"Loki VOSTFR", "FR", 0, "subs"}, {"Loki - 2021", "", 2021, ""}, {"Loki 2021 FHD", "", 2021, "Full HD"}, {"4K-EN - Loki", "EN", 0, "4K"}, {"Loki (2021) (IT)", "IT", 2021, ""},
                {"Loki HEVC", "", 0, "HEVC"}, {"Loki \u1d34\u1d30", "", 0, "HD"}, {"AMZ| Loki", "", 0, "Prime Video"}, {"Loki.2021.1080p.WEB-DL", "", 2021, "Full HD"}, {"Loki.2021.2160p.WEB-DL.DDP5.1.HDR.H.265-GROUP", "", 2021, "4K HDR HEVC"},
                {"Loki (2021) (2021)", "", 2021, ""}, {"Loki 2021 (2021)", "", 2021, ""}, {"Loki (2021-2023)", "", 2021, ""}, {"Loki [4K] (2021)", "", 2021, "4K"}, {"Loki | 4K | EN", "EN", 0, "4K"}, {"[FR] LOKI (2021) [MULTI-SUB]", "FR", 2021, "subs"},
                {"EN-4K - Loki", "EN", 0, "4K"}, {"\u2503FR\u2503 Loki 4K Dolby Vision", "FR", 0, "4K DV"}, {"\ud83c\uddeb\ud83c\uddf7 Loki", "FR", 0, ""}, {"AR - Loki \u0644\u0648\u0643\u064a (2021)", "AR", 2021, ""}, {"\u0644\u0648\u0643\u064a Loki 2021 \u0645\u062a\u0631\u062c\u0645", "AR", 2021, "subs"},
                {"Loki (French)", "FR", 0, ""}, {"Loki (English Dubbed)", "EN", 0, "dub"}, {"Loki 3D", "", 0, "3D"}, {"Loki HDCAM", "", 0, "CAM"}, {"Loki FR", "FR", 0, ""}, {"Loki 2021 TRUEFRENCH 720p", "FR", 2021, "HD"}, {"DE: Loki", "DE", 0, ""},
                {"EN - NF - Loki", "EN", 0, "Netflix"}, {"Loki (Extended Cut) 1080p", "", 0, "Full HD Extended cut"}, {"FR - Loki (MULTI)", "FR", 0, "also"}, {"Loki-4K", "", 0, "4K"}, {"Loki Ultra HD", "", 0, "4K"}, {"Loki_2021_FHD", "", 2021, "Full HD"}, {"XYZ| Loki", "", 0, "XYZ"}, {"ES | Loki [LATINO]", "ES", 0, ""}};
        for (Object[] a : all) loki((String) a[0], false, (String) a[1], (int) a[2], (String) a[3]);
        loki("|FR| LOKI S01", true, "FR", 0, "s1");
        loki("Loki (2021) S02 FHD", true, "", 2021, "Full HD s2");
        loki("EN - Loki - Season 1 (4K)", true, "EN", 0, "4K s1");
        // What belongs to a title stays.
        for (String t : new String[]{"[REC]", "(500) Days", "Loki 2", "It - Chapter Two", "Spider-Man", "S.W.A.T.", "Us", "Cam", "3D", "Dual", "Open Season 3", "Made in USA", "The HD Murders", "WALL\u2022E", "Mr. Robot", "Dune: Part Two", "Mad Max: Fury", "This Is Us", "\u0642\u0646\u0627\u0629 \u0627\u0644\u0645\u064a\u0646\u0627\u0621"})
            assertEquals(Titles.group(t), Titles.group(Titles.title(t, false).title));
        assertEquals("Wonder Woman 1984/2020", Titles.title("Wonder Woman 1984 (2020)", false).title + "/" + Titles.title("Wonder Woman 1984 (2020)", false).year);
        assertEquals("Class of 1999", Titles.title("Class of 1999", false).title);
        assertEquals("FR", Titles.SHORT[Titles.language("FILMS FR 4K")]);
        assertEquals(3, Titles.spoken("ar"));
    }

    private static String list(String id, String... names) { StringBuilder b = new StringBuilder(); for (String n : names) b.append(b.length() == 0 ? "" : ",").append("{\"name\":\"").append(n).append("\",\"").append(id).append("\":").append(++at).append(",\"category_id\":\"7\"}"); return "[" + b + "]"; }
    private static int at;
    private static String found(Catalog c, String q) { StringBuilder b = new StringBuilder(); for (Catalog.Hit h : c.search(q, 7, 50).hits) b.append(b.length() == 0 ? "" : ", ").append(h.item.name); return b.toString(); }

    @Test public void findsNamesExactly() throws Exception {
        try (Odd o = new Odd()) {
            o.put("get_vod_streams", list("stream_id", "Lokitas", "Look It", "The Lok", "Low Key", "Thor: Loki's Return", "Loki Rises", "EN - Loki 4K", "Loki (2021)", "Loki", "The Spider-Man", "Fast & Loud", "Loki 2", "Loki (1998)"));
            o.put("get_series", list("series_id", "EN - Loki (2021)", "|FR| LOKI S01"));
            Catalog c = load(odd(o, "xtream"));
            assertEquals("Loki, Loki, Loki, Loki, Loki 2, Loki Rises, Thor: Loki's Return, Lokitas", found(c, "loki").replace("Loki Rises, Loki 2", "Loki 2, Loki Rises"));
            assertNull(c.search("loki", 7, 50).instead);
            assertEquals("Loki, Loki", found(c, "loki 2021"));
            assertEquals("The Lok", found(c, "lok").split(", ")[0]);
            assertEquals("The Spider-Man", found(c, "spiderman")); assertEquals("The Spider-Man", found(c, "spider man"));
            assertEquals("Thor: Loki's Return", found(c, "lokis ret"));
            Catalog.Found f = c.search("lokk", 7, 50);
            assertTrue(f.instead, f.instead.startsWith("lok"));
            assertEquals("loki", c.search("lpki", 7, 50).instead);
            assertEquals(0, c.score("loki", "Look It"), 0);
            assertTrue(c.score("loki", "Thor: Loki's Return") > 0.7f);
        }
    }

    @Test public void putsVersionsTogether() throws Exception {
        try (Odd o = new Odd()) {
            o.put("get_vod_categories", "[{\"category_id\":\"7\",\"category_name\":\"NEW\"}]");
            o.put("get_vod_streams", list("stream_id", "|FR| LOKI", "EN - Loki (2021)", "Loki 4K HDR EN", "IT| Loki (2022)", "Loki VOSTFR", "4K-EN - Loki", "Loki 2", "Loki.2021.1080p.WEB-DL", "Metropolis (1927)", "Metropolis (2001)", "Metropolis"));
            o.put("get_series", list("series_id", "Loki (2021)", "|FR| LOKI S01", "The Office (US)", "The Office (UK)").replace("\"name\":\"|FR| LOKI S01\"", "\"releaseDate\":\"2023-10-05\",\"name\":\"|FR| LOKI S01\""));
            Catalog c = load(odd(o, "xtream"));
            assertEquals("loki, loki 2, and three called Metropolis", 5, c.movies.size());
            assertEquals(3, c.shows.size());
            Item t = c.movies.get(0);
            assertEquals("Loki 2021", t.name + " " + t.year);
            assertEquals("the language of this TV first", "[4K, EN  FR  IT]", java.util.Arrays.toString(t.marks()));
            assertEquals("[English, 4K HDR, English, 4K, English, French, French with subtitles, Italian, Unknown language, Full HD]", c.labels(Catalog.versions(t, true, 1)).toString());
            assertEquals("Italian", c.labels(Catalog.versions(t, true, 6)).get(0));
            // Only what differs, and equal ones get more words.
            Item a = new Item(), b = new Item(), d = new Item();
            a.cat = b.cat = d.cat = -1; a.lang = b.lang = d.lang = 1; a.quality = b.quality = d.quality = 4; b.tag = "Netflix"; d.tag = "Netflix";
            assertEquals("[Version 1, Netflix, Netflix, number 2]", c.labels(java.util.Arrays.asList(a, b, d)).toString());
            Play.pick(Tv.get(RuntimeEnvironment.getApplication()), t, t.next);
            assertSame(t.next, Play.picked(Tv.get(RuntimeEnvironment.getApplication()), t));
        } finally { Tv.reset(); }
    }

    @Test public void opensTheDatabaseOfTheVersionBefore() {
        Context c = RuntimeEnvironment.getApplication();
        db.close();
        c.deleteDatabase("tv.db");
        android.database.sqlite.SQLiteDatabase d = c.openOrCreateDatabase("tv.db", 0, null);
        new TvDb(c).onCreate(d);
        d.execSQL("DROP TABLE item");
        d.execSQL("DROP TABLE service");
        d.execSQL("DROP TABLE watched");
        d.execSQL("CREATE TABLE watched(who INTEGER, key TEXT, parent TEXT, title TEXT, sub TEXT, icon TEXT, kind INTEGER, pos INTEGER, len INTEGER, time INTEGER, done INTEGER, PRIMARY KEY(who, key))");
        d.execSQL("CREATE TABLE service(id INTEGER PRIMARY KEY, kind TEXT, name TEXT, server TEXT, user TEXT, pass TEXT, guide TEXT, foundguide TEXT, zone TEXT, status TEXT, expires INTEGER, screens INTEGER, used INTEGER, updated INTEGER, hls INTEGER)");
        d.execSQL("CREATE TABLE item(id INTEGER PRIMARY KEY, service INTEGER, kind INTEGER, xid TEXT, name TEXT, cat TEXT, icon TEXT, year INTEGER, rating REAL, added INTEGER, lang INTEGER, quality INTEGER, adult INTEGER, num INTEGER, archive INTEGER, epg TEXT, genres INTEGER, ext TEXT, url TEXT, about TEXT, sense BLOB)");
        d.execSQL("INSERT INTO service(id,kind,name,server,user,pass,guide,foundguide,zone,status,updated) VALUES(1,'xtream','x','h','u','p','','','','',5)");
        d.execSQL("INSERT INTO item(service,kind,xid,name,year,rating,added,lang,quality,adult,num,archive,genres,about,sense) VALUES(1,1,'7','Loki',2021,8,1,1,4,0,1,0,0,'A story. Ada Marsh, Tom Reed. Drama',x'00')");
        d.execSQL("INSERT INTO watched(who,key,title) VALUES(0,'1:1:7','Loki')");
        d.setVersion(1);
        d.close();
        db = new TvDb(c);
        assertEquals("fetched again soon", 0, db.services().get(0).updated);
        Catalog k = new Catalog(db, true, true, true);
        assertEquals("Loki", found(k, "loki"));
        assertEquals("Loki", k.search("ada marsh", 7, 5).others.get(0).item.name);
        TvDb.Watched w = db.one(0, "1:1:7");
        w.ver = "1:1:8";
        db.watch(0, w);
        assertEquals("1:1:8", db.one(0, "1:1:7").ver);
    }

    /** From an early version: only what was watched gets a new column, and nothing is fetched again. */
    @Test public void opensTheDatabaseOfTheLastRelease() {
        Context c = RuntimeEnvironment.getApplication();
        db.close();
        c.deleteDatabase("tv.db");
        android.database.sqlite.SQLiteDatabase d = c.openOrCreateDatabase("tv.db", 0, null);
        new TvDb(c).onCreate(d);
        d.execSQL("DROP TABLE watched");
        d.execSQL("DROP TABLE service");
        d.execSQL("CREATE TABLE service(id INTEGER PRIMARY KEY, kind TEXT, name TEXT, server TEXT, user TEXT, pass TEXT, guide TEXT, foundguide TEXT, zone TEXT, status TEXT, expires INTEGER, screens INTEGER, used INTEGER, updated INTEGER, hls INTEGER, more TEXT, way TEXT)");
        d.execSQL("CREATE TABLE watched(who INTEGER, key TEXT, parent TEXT, title TEXT, sub TEXT, icon TEXT, kind INTEGER, pos INTEGER, len INTEGER, time INTEGER, done INTEGER, PRIMARY KEY(who, key))");
        d.execSQL("INSERT INTO service(id,kind,name,server,user,pass,guide,foundguide,zone,status,updated) VALUES(1,'xtream','x','h','u','p','','','','',5)");
        d.execSQL("INSERT INTO watched(who,key,title,pos) VALUES(0,'1:1:7','Loki',1200)");
        d.setVersion(3);
        d.close();
        db = new TvDb(c);
        assertEquals(5, db.services().get(0).updated);
        assertEquals(1200, db.one(0, "1:1:7").pos);
        assertNull(db.one(0, "1:1:7").ver);
        db.version(0, "1:1:7", "1:1:8");
        assertEquals("1:1:8", db.one(0, "1:1:7").ver);
    }

    /** From before services could be switched off, and all are on at first. */
    @Test public void opensTheDatabaseOf25() {
        Context c = RuntimeEnvironment.getApplication();
        db.close();
        c.deleteDatabase("tv.db");
        android.database.sqlite.SQLiteDatabase d = c.openOrCreateDatabase("tv.db", 0, null);
        new TvDb(c).onCreate(d);
        d.execSQL("DROP TABLE service");
        d.execSQL("CREATE TABLE service(id INTEGER PRIMARY KEY, kind TEXT, name TEXT, server TEXT, user TEXT, pass TEXT, guide TEXT, foundguide TEXT, zone TEXT, status TEXT, expires INTEGER, screens INTEGER, used INTEGER, updated INTEGER, hls INTEGER, more TEXT, way TEXT)");
        d.execSQL("INSERT INTO service(id,kind,name,server,user,pass,guide,foundguide,zone,status,updated) VALUES(1,'xtream','x','h','u','p','','','','',5)");
        d.execSQL("INSERT INTO watched(who,key,title,ver) VALUES(0,'1:1:7','Loki','1:1:8'),(0,'rec:4','News','')");
        d.setVersion(4);
        d.close();
        db = new TvDb(c);
        assertFalse(db.services().get(0).off);
        assertEquals("1:1:8", db.one(0, "1:1:7").ver);
        assertEquals(2, db.recent(0, 9).size());
        db.off(1, true);
        db.save(db.services().get(0));
        assertTrue("an update that ends later does not switch it on", db.services().get(0).off);
        assertEquals("a recording stays", "rec:4", db.recent(0, 9).get(0).key);
        assertEquals(1, db.recent(0, 9).size());
    }

    // ---------------------------------------------------------------- suggestions, marks and reviews

    @Test public void readsMarksFromAnArticle() throws Exception {
        String article = "A film.\n== Plot ==\nThings happen, 100% of them.\n== Reception ==\n=== Box office ===\nIt made money and was given 7 weeks in most cinemas, which is a long time for a small film.\n"
                + "=== Critical response ===\nOn the review aggregator website Rotten Tomatoes, 93% of 509 critics' reviews are positive. Metacritic assigned the film a weighted average score of 77 out of 100, based on 50 critics. "
                + "Audiences polled by CinemaScore gave the film an average grade of \"A\u2212\" on an A+ to F scale.\n== Sequel ==\nNone.";
        String c = Open.critics(article);
        assertTrue(c.startsWith("On the review") && !c.contains("None."));
        java.util.Map<String, String> m = Open.marks(c);
        assertEquals("93% 77 A-", m.get("Rotten Tomatoes") + " " + m.get("Metacritic") + " " + m.get("CinemaScore"));
        assertTrue(Open.marks("Rotten Tomatoes has it at 250%. Metacritic said little.").isEmpty());
        assertEquals("", Open.critics("No such part here."));
        assertEquals("88%", Open.marks("The film holds an 88% approval rating on Rotten Tomatoes.").get("Rotten Tomatoes"));
    }

    @Test public void readsMarksFromWikidata() throws Exception {
        String e = "http://www.wikidata.org/entity/", row = "{\"v\":{\"value\":\"%s\"},\"b\":{\"value\":\"" + e + "%s\"},\"d\":{\"value\":\"%s\"}}";
        String all = String.format(row, "7.9/10", "Q37312", "2020") + "," + String.format(row, "8,1/10", "Q37312", "2024") + "," + String.format(row, "8.3/10", "Q105584", "2024") + ","
                + String.format(row, "97 %%", "Q105584", "2023") + "," + String.format(row, "82/100", "Q150248", "") + "," + String.format(row, "junk", "Q150248", "2025");
        java.util.Map<String, String> m = Open.wikidata(new org.json.JSONObject("{\"results\":{\"bindings\":[" + all.replace("%%", "%") + "]}}"));
        assertEquals("8.1 97% 82", m.get("IMDb") + " " + m.get("Rotten Tomatoes") + " " + m.get("Metacritic"));
    }

    @Test public void keepsOnlyFilmsAndShowsFromWhatPeopleRead() throws Exception {
        String a = "{\"normalizedtitle\":\"%s\",\"description\":\"%s\",\"views\":10,\"extract\":\"x\"}";
        String l = Open.films("{\"mostread\":{\"articles\":[" + String.format(a, "A Film", "2025 film by Somebody") + "," + String.format(a, "Some Actor", "American actor in film") + ","
                + String.format(a, "A Show", "American television series") + "," + String.format(a, "A Town", "Town in Somewhere") + "," + String.format(a, "Later", "Upcoming film") + "]}}");
        assertTrue(l.contains("A Film") && l.contains("A Show") && !l.contains("Some Actor") && !l.contains("A Town") && !l.contains("Later"));
        assertEquals("[]", Open.films("{}"));
    }

    private static Discover.Card card(String name, int year, String poster, float rating) {
        Discover.Card c = new Discover.Card();
        c.kind = Item.MOVIE; c.name = name; c.year = (short) year; c.poster = poster; c.rating = rating;
        return c;
    }

    @Test public void sourcesTakeTurnsAndFillEachOther() {
        List<Discover.Card> l = Discover.mix(java.util.Arrays.asList(
                new java.util.ArrayList<>(java.util.Arrays.asList(card("Nosferatu", 1922, null, 0), card("Metropolis", 1927, "a", 0))),
                new java.util.ArrayList<>(java.util.Arrays.asList(card("The General", 1926, "b", 0), card("nosferatu", 1922, "c", 7.9f), card("Nosferatu", 2024, "d", 7))),
                new java.util.ArrayList<>()));
        assertEquals("Nosferatu, The General, Metropolis, Nosferatu", l.get(0).name + ", " + l.get(1).name + ", " + l.get(2).name + ", " + l.get(3).name);
        assertEquals("the second source had the picture", "c", l.get(0).poster);
        assertEquals(7.9f, l.get(0).rating, 0);
        assertEquals(4, l.size());
    }

    @Test public void findsSuggestionsInTheService() throws Exception {
        Catalog c = load(service("test", "x"));
        List<Discover.Card> l = java.util.Arrays.asList(card("Nosferatu", 1922, null, 0), card("Nosferatu", 2024, null, 0), card("The general", 1927, null, 0), card("A Film Nobody Has", 2026, null, 0));
        c.match(l);
        assertEquals("Nosferatu", l.get(0).item.name);
        assertNull("a remake is another film", l.get(1).item);
        assertEquals("a year apart is the same film", "The General", l.get(2).item.name);
        assertNull(l.get(3).item);
    }

    // ---------------------------------------------------------------- what real services send

    /** Answers with whatever is put in for the first word found in the address. */
    private static final class Odd implements AutoCloseable {
        interface Answer { void to(java.io.OutputStream o) throws Exception; }
        final java.net.ServerSocket s = new java.net.ServerSocket(0, 50, java.net.InetAddress.getByName("127.0.0.1"));
        final java.util.Map<String, Answer> on = new java.util.LinkedHashMap<>();
        final Thread t;
        Odd() throws Exception {
            t = new Thread(() -> { while (!s.isClosed()) try { java.net.Socket c = s.accept(); new Thread(() -> one(c)).start(); } catch (java.io.IOException e) { return; } });
            t.setDaemon(true);
            t.start();
            put("get_", "[]");
            put("player_api", "{\"user_info\":{\"auth\":1,\"status\":\"Active\",\"exp_date\":null,\"max_connections\":\"1\"},\"server_info\":{\"timezone\":\"Europe/Paris\"}}");
        }
        String at() { return "http://127.0.0.1:" + s.getLocalPort(); }
        /** The newest rule counts first. */
        void on(String word, Answer a) { java.util.Map<String, Answer> old = new java.util.LinkedHashMap<>(on); synchronized (on) { on.clear(); on.put(word, a); for (java.util.Map.Entry<String, Answer> e : old.entrySet()) if (!e.getKey().equals(word)) on.put(e.getKey(), e.getValue()); } }
        void put(String word, String body) { send(word, "200 OK", "", body.getBytes(java.nio.charset.StandardCharsets.UTF_8), 0); }
        void send(String word, String status, String head, byte[] b, int more) {
            // Android notices a length that is not kept; Java on a computer only notices it inside a chunk.
            on(word, o -> { o.write(("HTTP/1.1 " + status + "\r\nConnection: close\r\n" + head + (more > 0 ? "Transfer-Encoding: chunked\r\n\r\n" + Integer.toHexString(b.length + more) : "Content-Length: " + b.length + "\r\n") + "\r\n").getBytes()); o.write(b); });
        }
        private void one(java.net.Socket c) {
            try (java.net.Socket k = c) {
                java.io.BufferedReader r = new java.io.BufferedReader(new java.io.InputStreamReader(c.getInputStream()));
                String first = r.readLine();
                for (String l; (l = r.readLine()) != null && !l.isEmpty(); ) { }
                Answer a = null;
                synchronized (on) { for (java.util.Map.Entry<String, Answer> e : on.entrySet()) if (first.contains(e.getKey())) { a = e.getValue(); break; } }
                if (a != null) a.to(c.getOutputStream());
                c.getOutputStream().flush();
            } catch (Exception ignored) { }
        }
        /** Linux keeps a port open while somebody still waits at it, so a caller could get in after close(): gone only when the waiting thread is. */
        @Override public void close() throws Exception { s.close(); t.join(5000); }
    }

    private static TvDb.Service odd(Odd o, String kind) { TvDb.Service s = service("u", "p"); s.kind = kind; s.server = o.at() + (kind.equals("m3u") ? "/list" : ""); return s; }
    private static String movies(int from, int n) { StringBuilder b = new StringBuilder(); for (int i = from; i < from + n; i++) b.append(b.length() > 0 ? "," : "").append("{\"name\":\"Film ").append((char) ('a' + i % 26)).append(i).append("\",\"stream_id\":").append(i).append(",\"category_id\":\"7\"}"); return "[" + b + "]"; }
    private static String gz(String s) throws Exception { java.io.ByteArrayOutputStream o = new java.io.ByteArrayOutputStream(); try (java.util.zip.GZIPOutputStream g = new java.util.zip.GZIPOutputStream(o)) { g.write(s.getBytes("UTF-8")); } return new String(o.toByteArray(), "ISO-8859-1"); }
    private Catalog now() { return new Catalog(db, true, true, true); }

    @Test public void savingWhileTheListsLoadDoesNotWait() throws Exception {
        try (Odd o = new Odd()) {
            java.util.concurrent.CountDownLatch busy = new java.util.concurrent.CountDownLatch(1), go = new java.util.concurrent.CountDownLatch(1);
            o.put("get_live_streams", "[{\"name\":\"One\",\"stream_id\":1}]");
            o.on("get_vod_streams", x -> { x.write("HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n[{\"name\":\"Slow\",\"stream_id\":2},".getBytes()); x.flush(); busy.countDown(); go.await(6, java.util.concurrent.TimeUnit.SECONDS); x.write("{\"name\":\"Late\",\"stream_id\":3}]".getBytes()); });
            TvDb.Service s = odd(o, "xtream");
            db.save(s);
            Thread t = new Thread(() -> { try { sync.update(s, w -> { }); } catch (Sync.Problem e) { throw new IllegalStateException(e); } });
            t.start();
            busy.await();
            Thread.sleep(300);
            long at = System.nanoTime();
            TvDb.Watched w = new TvDb.Watched(); w.key = "1:1:9"; w.title = "x";
            db.watch(0, w);
            long ms = (System.nanoTime() - at) / 1000000;
            go.countDown();
            t.join();
            assertTrue("the screen stood still for " + ms + " ms", ms < 1500);
            assertEquals(2, now().movies.size());
        }
    }

    @Test public void aListThatFailsKeepsTheOldOne() throws Exception {
        try (Odd o = new Odd()) {
            o.put("get_live_streams", "[{\"name\":\"One\",\"stream_id\":\"1\"}]");
            o.put("get_vod_categories", "[{\"category_id\":\"7\",\"category_name\":\"XXX\"}]");
            o.put("get_vod_streams", movies(0, 30));
            TvDb.Service s = odd(o, "xtream");
            assertEquals(30, load(s).movies.size());
            List<TvDb.Cat> cats = db.cats();
            for (TvDb.Cat c : cats) c.hidden = true;
            db.hide(cats);
            // Movies answer with an error page; then stop half way; then the categories fail.
            for (String bad : new String[]{"<html>502 Bad Gateway</html>", movies(0, 30).substring(0, 700), "false", "", "{\"user_info\":{\"auth\":0}}"}) {
                o.put("get_vod_streams", bad);
                o.put("get_live_streams", "[{\"name\":\"One\",\"stream_id\":\"1\"},{\"name\":\"Two\",\"stream_id\":\"2\"}]");
                sync.update(s, w -> { });
                assertEquals(bad, 2, now().channels.size());
                for (TvDb.Cat c : db.cats()) c.hidden = false;
                try (android.database.Cursor c = db.getReadableDatabase().rawQuery("SELECT COUNT(*),SUM(adult) FROM item WHERE kind=1", null)) { c.moveToNext(); assertEquals(bad, "30 30", c.getInt(0) + " " + c.getInt(1)); }
            }
            o.put("get_vod_streams", movies(0, 31));
            o.send("get_vod_categories", "500 Oops", "", new byte[0], 0);
            sync.update(s, w -> { });
            assertEquals("still hidden", 0, now().movies.size());
            try (android.database.Cursor c = db.getReadableDatabase().rawQuery("SELECT COUNT(*),SUM(adult) FROM item WHERE kind=1", null)) { c.moveToNext(); assertEquals("31 31", c.getInt(0) + " " + c.getInt(1)); }
            try (android.database.Cursor c = db.getReadableDatabase().rawQuery("SELECT COUNT(*) FROM item WHERE service<0", null)) { c.moveToNext(); assertEquals(0, c.getInt(0)); }
        }
    }

    /** A service that hangs up in the middle: it is asked again, and what came is never thrown away. */
    @Test public void aListThatIsCutOff() throws Exception {
        try (Odd o = new Odd()) {
            o.put("get_series", "[]");
            o.put("get_live_streams", "[{\"name\":\"One\",\"stream_id\":\"1\"}]");
            o.put("get_vod_categories", "[{\"category_id\":\"7\",\"category_name\":\"Drama\"}]");
            o.put("get_vod_streams", movies(0, 30));
            TvDb.Service s = odd(o, "xtream");
            assertEquals(30, load(s).movies.size());
            List<String> said = new java.util.ArrayList<>(), wrong = new java.util.ArrayList<>();
            Sync.Progress p = new Sync.Progress() {
                @Override public void at(String w) { }
                @Override public void say(String w) { said.add(w); }
                @Override public void failed(String why, String brief) { wrong.add(brief + "|" + why); }
            };
            // Cut the first time, whole the second time.
            int[] asked = {0};
            byte[] all = movies(0, 40).getBytes("UTF-8");
            o.on("get_vod_streams", x -> { boolean cut = asked[0]++ == 0; x.write(("HTTP/1.1 200 OK\r\nConnection: close\r\nTransfer-Encoding: chunked\r\n\r\n" + Integer.toHexString(all.length) + "\r\n").getBytes()); x.write(all, 0, cut ? 900 : all.length); if (!cut) x.write("\r\n0\r\n\r\n".getBytes()); });
            sync.update(s, p);
            assertEquals(2, asked[0]);
            assertTrue("" + wrong, wrong.isEmpty());
            assertTrue("" + said, said.contains("The connection was cut, trying again (2 of 3)"));
            assertEquals(40, now().movies.size());
            // Always cut, packed: the new ones are added to the ones from before.
            byte[] z = gz(movies(30, 3000)).getBytes("ISO-8859-1");
            asked[0] = 0;
            o.on("get_vod_streams", x -> { asked[0]++; x.write("HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n".getBytes()); x.write(z, 0, z.length / 2); });
            sync.update(s, p);
            assertEquals(3, asked[0]);
            assertEquals(1, wrong.size());
            assertTrue(wrong.get(0), wrong.get(0).matches("[\\d,]+ updated\\|Your service cut the connection while sending its movies\\. .* came in and are updated, the others are as before\\."));
            int n = now().movies.size();
            assertTrue("" + n, n > 100 && n < 3030);
            try (android.database.Cursor c = db.getReadableDatabase().rawQuery("SELECT (SELECT COUNT(*) FROM item WHERE kind=1),(SELECT COUNT(DISTINCT xid) FROM item WHERE kind=1),(SELECT SUM(n) FROM cat WHERE kind=1),(SELECT COUNT(*) FROM item WHERE service<0)", null)) {
                c.moveToNext();
                assertEquals("each once", c.getInt(0), c.getInt(1));
                assertEquals(0, c.getInt(3));
            }
            // Nothing at all: as before.
            wrong.clear();
            o.send("get_vod_streams", "503 Busy", "", new byte[0], 0);
            sync.update(s, p);
            assertEquals("Kept as before|Your service answered with error 503 when asked for its movies. The ones from before are still there.", wrong.get(0));
            assertEquals(n, now().movies.size());
            assertEquals("no files left", 0, Http.dir.listFiles((d, f) -> f.endsWith(".part")).length);
        }
    }

    /** Categories as services really write them. */
    @Test public void knowsTheStreamingServices() {
        String[][] t = {{"\u272a original netflix", "Netflix"}, {"\u272a netflix kids", "Netflix"}, {"\u272a hbo-max", "HBO Max"}, {"\u272a original max", "HBO Max"}, {"Max", "HBO Max"}, {"\u272a original disney+", "Disney+"}, {"\u272a amazon-prime", "Prime Video"},
                {"\u272a original prime +", "Prime Video"}, {"\u272a apple tv+", "Apple TV+"}, {"\u272a original appel+", "Apple TV+"}, {"\u272a paramount+", "Paramount+"}, {"\u272a original paramount pictures", null}, {"\u272a sky showtime", "SkyShowtime"},
                {"\u272a sky", "Sky"}, {"sky sports", null}, {"\u272a hbo hulu apple tv", null}, {"\u272a discovery +", "Discovery+"}, {"\u272a my canal", "Canal+"}, {"\u272a tv+", "TV+"}, {"\u272a imax movies", null}, {"\u272a \u0645\u0633\u0644\u0633\u0644\u0627\u062a \u062a\u0640\u0640\u0640\u0640\u0648\u062f \u0627\u0644\u0627\u0635\u0644\u064a\u0629", "TOD"}, {"\u272a drama", null}, {"", null}, {null, null}};
        for (String[] x : t) { int i = From.in(x[0]); assertEquals(x[0], x[1], i < 0 ? null : From.ALL[i].name); }
        assertTrue(From.ALL.length < 64);
    }

    @Test public void readsOddLists() throws Exception {
        try (Odd o = new Odd()) {
            o.put("get_live_categories", "{\"0\":{\"category_id\":7,\"category_name\":\"News\"},\"1\":{\"category_id\":\"8\",\"category_name\":null}}");
            o.put("get_live_streams", "{\"0\":{\"num\":\"3\",\"name\":\"One\",\"stream_id\":1,\"category_id\":7,\"tv_archive\":true,\"tv_archive_duration\":\"7\",\"stream_icon\":null,\"epg_channel_id\":null},"
                    + "\"1\":{\"name\":null,\"stream_id\":2},\"2\":{\"name\":\"No number\"},\"3\":[],\"4\":null,\"5\":{\"name\":\"Five\",\"stream_id\":\"5\",\"category_id\":null,\"tv_archive\":\"1\",\"tv_archive_duration\":\"\"}}");
            o.put("get_vod_streams", "[{\"name\":\"A Film\",\"stream_id\":9,\"rating\":\"7,5\",\"added\":null,\"is_adult\":true,\"cast\":[],\"year\":\"N/A\"},{\"name\":\"B Film\",\"stream_id\":10,\"rating\":NaN,\"releaseDate\":\"1922-01-01\"}]");
            o.put("get_series", "false");
            Catalog c = load(odd(o, "xtream"));
            assertEquals("2 2 0", c.channels.size() + " " + c.movies.size() + " " + c.shows.size());
            Item one = c.search("one", 1, 1).hits.get(0).item;
            assertEquals("7 3 News", one.archive + " " + one.num + " " + c.cats.get(one.cat).name);
            assertEquals(1, c.search("five", 1, 1).hits.get(0).item.archive);
            assertTrue(c.search("a film", 2, 1).hits.get(0).item.adult);
            assertEquals(1922, c.search("b film", 2, 1).hits.get(0).item.year);
        }
    }

    @Test public void readsPackedAndMovedAnswers() throws Exception {
        try (Odd o = new Odd()) {
            byte[] z = gz("hello").getBytes("ISO-8859-1");
            o.send("/said", "200 OK", "Content-Encoding: gzip\r\n", z, 0);
            o.send("/unsaid", "200 OK", "Content-Type: application/x-gzip\r\n", z, 0);
            o.send("/lied", "200 OK", "Content-Encoding: gzip\r\n", "hello".getBytes(), 0);
            o.send("/moved", "302 Found", "Location: /said?x=1\r\n", new byte[0], 0);
            for (String p : new String[]{"/said", "/unsaid", "/lied", "/moved"}) assertEquals(p, "hello", Http.text(o.at() + p));
            o.put("/empty", "");
            assertEquals("", Http.text(o.at() + "/empty"));
            for (String bad : new String[]{"http://127.0.0.1:99999/list", "ftp://x/", "http://", "no address"}) try { Http.text(bad); fail(bad); } catch (java.io.IOException e) { assertNotNull(e); }
        }
    }

    @Test public void readsOddPlaylists() throws Exception {
        try (Odd o = new Odd()) {
            String l = "\ufeff#EXTM3U url-tvg=\"" + o.at() + "/guide.xml\" x-tvg-url=\"\"\r\n"
                    + "#EXTINF:-1 tvg-id=\"A.uk\" tvg-name=\"Alpha\" group-title=\"News, talk\",\r\n" + o.at() + "/1.ts\r\n"
                    + "#EXTGRP:Sport\r\n#EXTINF:-1 tvg-id='B.uk',Beta\r\n#EXTVLCOPT:http-user-agent=VLC\r\n" + o.at() + "/2.ts\r\n"
                    + "#EXTINF:-1 tvg-id=C.uk group-title=Kids,Gamma, the third\r\n" + o.at() + "/3.ts\r\n"
                    + "#EXTINF:0,Old Film (1922)\r\n" + o.at() + "/film.mp4|User-Agent=VLC&Referer=http://x/\r\n"
                    + o.at() + "/Delta%20TV.ts\r\n\r\n";
            o.put("/list", l);
            TvDb.Service s = odd(o, "m3u");
            Catalog c = load(s);
            StringBuilder b = new StringBuilder();
            for (Item i : c.channels) b.append(i.name).append('/').append(i.epg).append('/').append(c.cats.get(i.cat).name).append(' ');
            assertEquals("Alpha/a.uk/News, talk Beta/b.uk/Sport Gamma, the third/c.uk/Kids Delta TV/null/Other ", b.toString());
            assertEquals("Old Film", c.movies.get(0).name);
            assertEquals(o.at() + "/film.mp4", db.more(c.movies.get(0).id)[2]);
            assertEquals(o.at() + "/guide.xml", Sync.guideUrl(s));
            // What the list asks to be sent along is sent along.
            assertEquals("VLC", Http.wanted.get("127.0.0.1")[0]);
            assertEquals("http://x/", Http.wanted.get("127.0.0.1")[1]);
            try (okhttp3.Response r = Http.connect(null, o.at() + "/list", 5000)) { assertEquals("VLC", r.request().header("User-Agent")); }
            Http.wanted.clear();
            // A length that promises more than comes: everything was there, so it counts. Half a list does not.
            o.send("/list", "200 OK", "", l.getBytes("UTF-8"), 50);
            sync.update(s, w -> { });
            assertEquals(4, now().channels.size());
            o.send("/list", "200 OK", "", l.substring(0, 300).getBytes("UTF-8"), 900);
            try { sync.update(s, w -> { }); fail(); } catch (Sync.Problem e) { assertEquals("server", e.kind); }
            assertEquals(4, now().channels.size());
            // One channel's own stream is not a list of channels.
            o.put("/list", "#EXTM3U\n#EXT-X-TARGETDURATION:6\n#EXTINF:6.0,\nseg1.ts\n#EXTINF:6.0,\nseg2.ts\n");
            try { sync.update(s, w -> { }); fail(); } catch (Sync.Problem e) { assertEquals("server", e.kind); }
            assertEquals(4, now().channels.size());
        }
    }

    private int shows(TvDb.Service s, String epg) { long n = System.currentTimeMillis(); return db.shows(s.id, epg, n - 3600000, n + 86400000L).size(); }

    @Test public void readsOddGuides() throws Exception {
        try (Odd o = new Odd()) {
            o.put("get_live_streams", "[{\"name\":\"One\",\"stream_id\":1,\"epg_channel_id\":\"One.UK \"},{\"name\":\"Two\",\"stream_id\":2,\"epg_channel_id\":\"two\"}]");
            TvDb.Service s = odd(o, "xtream");
            load(s);
            java.text.SimpleDateFormat f = new java.text.SimpleDateFormat("yyyyMMddHHmmss", java.util.Locale.US);
            f.setTimeZone(java.util.TimeZone.getTimeZone("UTC"));
            long n = System.currentTimeMillis() / 1000 * 1000;
            String a = f.format(new java.util.Date(n)), b = f.format(new java.util.Date(n + 3600000)), c = f.format(new java.util.Date(n + 7200000));
            String head = "<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?>\n<!DOCTYPE tv SYSTEM \"xmltv.dtd\">\n<tv>", one = "<programme start=\"" + a + " +0000\" channel=\"one.uk\"><title>Tom & Jerry&nbsp;caf\u00e9</title></programme><programme start=\"" + b + " +00:00\" channel=\"ONE.uk\"><title/></programme>";
            String two = "<programme start=\"" + a + "\" stop=\"" + b + "\" channel=\"two\"><title><![CDATA[A <b>]]></title><desc>x</desc></programme><programme start=\"" + b + "\" stop=\"" + c + "\" channel=\"two\"><title>B</title></programme>";
            byte[] all = (head + one + two + "</tv>").getBytes("ISO-8859-1");
            o.send("xmltv", "200 OK", "", all, 0);
            assertEquals(4, sync.guide(s, 1, 2));
            List<TvDb.Show> l = db.shows(s.id, "one.uk", n, n + 86400000L);
            assertEquals("no end given: until the next one", 2, l.size());
            assertEquals(n + 3600000, l.get(0).stop);
            assertTrue(l.get(0).title, l.get(0).title.startsWith("Tom & Jerry") && l.get(0).title.endsWith("caf\u00e9"));
            assertEquals("A <b>", db.shows(s.id, "two", n, n + 1).get(0).title);
            // Cut short: the longer old one stays, and nothing is left lying around.
            o.send("xmltv", "200 OK", "", (head + two).getBytes("ISO-8859-1"), 5000);
            try { sync.guide(s, 1, 2); fail(); } catch (java.io.IOException e) { assertNotNull(e); }
            assertEquals("2 2", shows(s, "one.uk") + " " + shows(s, "two"));
            try (android.database.Cursor q = db.getReadableDatabase().rawQuery("SELECT COUNT(*) FROM prog WHERE service<0", null)) { q.moveToNext(); assertEquals(0, q.getInt(0)); }
            // Only the length is wrong: it counts.
            db.getWritableDatabase().delete("prog", null, null);
            o.send("xmltv", "200 OK", "", java.util.Arrays.copyOf(all, all.length - 5), 5000);
            assertEquals(4, sync.guide(s, 1, 2));
            assertEquals("2 2", shows(s, "one.uk") + " " + shows(s, "two"));
        }
    }

    @Test public void readsOneChannelsGuide() throws Exception {
        try (Odd o = new Odd()) {
            TvDb.Service s = odd(o, "xtream");
            s.zone = "Europe/Paris"; Sync.tidy(s); db.save(s);
            long n = System.currentTimeMillis() / 1000 * 1000;
            java.text.SimpleDateFormat f = new java.text.SimpleDateFormat("yyyy-MM-dd HH:mm:ss", java.util.Locale.US);
            f.setTimeZone(java.util.TimeZone.getTimeZone("Europe/Paris"));
            o.put("get_simple_data_table", "[]");
            o.put("get_short_epg", "{\"epg_listings\":[null,{\"title\":\"TmV3cw==\",\"description\":null,\"start_timestamp\":\"" + n / 1000 + "\",\"stop_timestamp\":" + (n / 1000 + 1800) + "},"
                    + "{\"title\":\"Late film\",\"start\":\"" + f.format(new java.util.Date(n + 1800000)) + "\",\"end\":\"" + f.format(new java.util.Date(n + 7200000)) + "\"}]}");
            Item t = new Item(); t.xid = "5"; t.service = (short) s.id;
            sync.guideOf(s, t);
            List<TvDb.Show> l = db.shows(s.id, "#5", n, n + 86400000L);
            assertEquals(2, l.size());
            assertEquals("News/", l.get(0).title + "/" + l.get(0).text);
            assertEquals("Late film/" + (n + 1800000), l.get(1).title + "/" + l.get(1).start);
        }
    }

    @Test public void keepsOnlyUsefulDetails() throws Exception {
        try (Odd o = new Odd()) {
            TvDb.Service s = odd(o, "xtream");
            Sync.tidy(s); db.save(s);
            Item t = new Item(); t.kind = Item.MOVIE; t.xid = "5"; t.service = (short) s.id;
            o.put("get_vod_info", "{\"info\":{\"plot\":\"P\"}}");
            assertEquals("P", sync.info(s, t).getJSONObject("info").getString("plot"));
            db.getWritableDatabase().execSQL("UPDATE info SET time=time-?", new Object[]{40 * 86400000L});
            for (String bad : new String[]{"[]", "<html>", "{\"user_info\":{\"auth\":0}}"}) { o.put("get_vod_info", bad); assertEquals(bad, "P", sync.info(s, t).getJSONObject("info").getString("plot")); }
            // Larger than a database row may be when read back.
            StringBuilder b = new StringBuilder("{\"info\":{\"plot\":\"Q\"},\"x\":\"");
            for (int i = 0; i < 300000; i++) b.append("0123456789");
            o.put("get_vod_info", b + "\"}");
            t.xid = "6";
            for (int i = 0; i < 2; i++) assertEquals("Q", sync.info(s, t).getJSONObject("info").getString("plot"));
        }
    }

    @Test public void sortsManyVersions() {
        java.util.Random r = new java.util.Random(4);
        for (int round = 0; round < 300; round++) {
            Item first = null, last = null;
            for (int i = 0; i < 80; i++) { Item t = new Item(); t.kind = Item.MOVIE; t.xid = "" + i; t.lang = (byte) r.nextInt(5); t.quality = (byte) r.nextInt(5); if (first == null) first = t; else last.next = t; last = t; }
            List<Item> l = Catalog.versions(first, true);
            assertEquals(first.lang, l.get(0).lang);
            for (int i = 1; i < 80; i++) if (l.get(i).lang == first.lang) assertTrue(l.get(i - 1).lang == first.lang && l.get(i - 1).quality >= l.get(i).quality);
        }
    }

    @Test public void filmNamesThatLookLikeLanguages() {
        name("It - Chapter Two (2019)", false, "It - Chapter Two", 0, 2019, 0);
        name("IT - Metropolis (1927)", false, "Metropolis", 6, 1927, 0);
        name("Us: A Film (2019)", false, "Us: A Film", 0, 2019, 0);
        name("En - The General (1926)", false, "The General", 1, 1926, 0);
    }

    @Test public void outsideServicesMayLeaveThingsOut() throws Exception {
        try (Odd o = new Odd()) {
            org.robolectric.shadows.ShadowBuild.setProduct("sdk");     // so that no real server is asked
            Tv.reset();
            Tv tv = Tv.get(RuntimeEnvironment.getApplication());
            for (String n : new String[]{"tvmaze", "wiki", "wikidata", "os", "tmdb"}) tv.keep("test." + n, o.at());
            // A show without a first day must not lose its marks and pictures.
            o.put("singlesearch", "{\"name\":\"Odd Show\",\"premiered\":null,\"rating\":{\"average\":7.5},\"image\":{\"original\":\"http://x/p.jpg\"},\"summary\":null}");
            Open open = new Open(tv, tv.c.getAssets());
            assertEquals("http://x/p.jpg", open.pictures("Odd Show", 2020)[0]);
            assertEquals("7.5", open.title(Item.SERIES, "Odd Show", 2020, null, null).getJSONObject("marks").getString("TVmaze"));
            // The sign-in for subtitles ends after a day.
            for (String k : new String[]{"key", "user", "pass"}) tv.keep("os." + k, k);
            int[] count = new int[2];
            o.on("/login", x -> { String b = "{\"token\":\"t" + ++count[0] + "\"}"; x.write(("HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: " + b.length() + "\r\n\r\n" + b).getBytes()); });
            o.put("/file.srt", "1");
            o.put("/download", "{\"link\":\"" + o.at() + "/file.srt\"}");
            Online on = new Online(tv);
            Online.Subs s = new Online.Subs(); s.file = 5;
            java.io.File dir = new java.io.File(tv.c.getCacheDir(), "s");
            assertNotNull(on.fetch(s, dir));
            o.on("/download", x -> { boolean first = count[1]++ == 0; String b = first ? "" : "{\"link\":\"" + o.at() + "/file.srt\"}"; x.write(("HTTP/1.1 " + (first ? "401 No" : "200 OK") + "\r\nConnection: close\r\nContent-Length: " + b.length() + "\r\n\r\n" + b).getBytes()); });
            assertNotNull(on.fetch(s, dir));
            assertEquals(2, count[0]);
            o.send("/download", "401 No", "", new byte[0], 0);
            try { on.fetch(s, dir); fail(); } catch (Http.Refused e) { assertEquals(401, e.code); }
        } finally { Tv.reset(); }
    }

    /** Subtitles need no key: the title is found by name and year, then the lines for this very episode. */
    @Test public void findsSubtitlesWithoutAKey() throws Exception {
        try (Odd o = new Odd()) {
            org.robolectric.shadows.ShadowBuild.setProduct("sdk");
            Tv.reset();
            Tv tv = Tv.get(RuntimeEnvironment.getApplication());
            for (String n : new String[]{"tvmaze", "wiki", "wikidata", "os", "meta", "subs"}) tv.keep("test." + n, o.at());
            o.put("/catalog/series/top/search=Odd%20Show.json", "{\"metas\":[{\"id\":\"tt0000009\",\"name\":\"Odd Show: More\",\"releaseInfo\":\"2020\"},{\"id\":\"tt0000001\",\"name\":\"Odd Show\",\"releaseInfo\":\"1990\"},{\"id\":\"tt0000002\",\"name\":\"Odd Show\",\"releaseInfo\":\"2020-2024\"}]}");
            String f = "{\"url\":\"" + o.at() + "/%s.srt\",\"lang\":\"%s\",\"fpsMilli\":%d,\"subtitleFileName\":\"%s.srt\"}";
            o.put("/subtitles/series/tt0000002:2:3.json", "{\"subtitles\":[" + String.format(f, "a", "eng", 25000, "Odd.Show.S02E03.PAL") + "," + String.format(f, "b", "eng", 23976, "Odd.Show.S02E03.WEB.HI") + "," + String.format(f, "c", "eng", 23976, "Odd.Show.S02E03.WEB") + "," + String.format(f, "d", "fre", 0, "Odd.Show.FR") + "]}");
            o.put("/c.srt", "1\n00:00:01,000 --> 00:00:02,000\nHello\n");
            Play p = new Play();
            p.kind = Item.SERIES; p.item = new Item(); p.item.kind = Item.SERIES; p.item.name = p.title = "Odd Show"; p.year = 2020;
            Play.Episode e = new Play.Episode(); e.id = "7"; e.season = 2; e.num = 3;
            p.episodes = java.util.Collections.singletonList(e); p.at = 0;
            Online on = new Online(tv);
            assertFalse(on.subtitles());
            List<Online.Subs> l = on.find(p, "en", 23976);
            assertEquals("the right speed first, then without sounds described", "Odd.Show.S02E03.WEB,Odd.Show.S02E03.WEB.HI,Odd.Show.S02E03.PAL", l.get(0).release + "," + l.get(1).release + "," + l.get(2).release);
            assertTrue(l.get(1).deaf);
            assertEquals(1, on.find(p, "fr", 0).size());
            assertEquals(0, on.find(p, "ar", 0).size());
            String file = on.fetch(l.get(0), new java.io.File(tv.c.getCacheDir(), "s"));
            assertTrue(new String(java.nio.file.Files.readAllBytes(java.nio.file.Paths.get(file)), "UTF-8").contains("Hello"));
            // An own key that does not work is no reason to find nothing.
            tv.keep("os.key", "old");
            o.send("languages=", "401 No", "", new byte[0], 0);
            assertEquals(3, on.find(p, "en", 0).size());
            // SubDL joins in with a key: zipped, a whole season in one file, in an old alphabet.
            tv.keep("os.key", ""); tv.keep("subdl.key", "k"); tv.keep("test.subdl", o.at());
            java.io.ByteArrayOutputStream z = new java.io.ByteArrayOutputStream();
            try (java.util.zip.ZipOutputStream x = new java.util.zip.ZipOutputStream(z)) {
                for (int i = 1; i < 5; i++) { x.putNextEntry(new java.util.zip.ZipEntry("Odd.Show.S02E0" + i + ".srt")); x.write(("1\n00:00:01,000 --> 00:00:02,000\n\u00e9t\u00e9 " + i + "\n").getBytes("windows-1252")); }
            }
            o.put("imdb_id=tt0000002&type=tv&season_number=2&episode_number=3&languages=FR", "{\"status\":true,\"subtitles\":[{\"release_name\":\"Odd.Show.S02\",\"url\":\"/subtitle/9-9.zip\"},{\"release_name\":\"Other\",\"episode\":4,\"url\":\"/subtitle/8-8.zip\"}]}");
            o.send("/subtitle/9-9.zip", "200 OK", "", z.toByteArray(), 0);
            l = on.find(p, "fr", 0);
            assertEquals("Odd.Show.FR,Odd.Show.S02", l.get(0).release + "," + l.get(1).release);
            assertEquals(2, l.size());
            file = on.fetch(l.get(1), new java.io.File(tv.c.getCacheDir(), "s"));
            assertTrue(new String(java.nio.file.Files.readAllBytes(java.nio.file.Paths.get(file)), "UTF-8").contains("\u00e9t\u00e9 3"));
            tv.keep("subdl.key", "");
            // Unknown everywhere: nothing, and no failure.
            p.item.name = "Nobody Knows This"; p.year = 0;
            o.put("/catalog/", "{\"metas\":[]}");
            o.send("singlesearch", "404 No", "", new byte[0], 0);
            o.put("/w/api.php", "{}");
            assertEquals(0, on.find(p, "en", 0).size());
        } finally { Tv.reset(); }
    }

    /** Endings some services glue to every name; and names that only look like it. */
    @Test public void endingsOfTheService() {
        for (String x : new String[]{"Loki_fr", "Loki-DE", "Loki_DE", "Loki_sub", "Loki -MULTI", "Loki IT", "Loki _IN", "Loki-esp", "Loki EX", "Loki MX", "Loki - 2021_eng", "Loki--fr", "Loki ESUB", "4K Loki", "uhd Loki", "4KL Loki", "NF - Loki", "AR - Loki - 2021_sub", "TOD - Loki", "Loki.-it", "Loki KP"})
            assertEquals(x, "loki", Titles.group(Titles.title(x, true).title));
        for (String x : new String[]{"Spider-Man", "X-Men", "Rocky II", "Rocky IV", "Ex_Machina", "Drive-in", "Black-ish", "JUNG_E", "LES EX", "Garfield, Malgr\u00e9 lui", "LOL", "Scooby-Doo", "F1", "Up", "It", "WALL-E", "Notre-Dame", "The Set-Up", "Saint-Tropez", "C'est la vie", "AI", "Hors-la-loi", "M3GAN"})
            assertEquals(x, x, Titles.title(x, false).title);
        assertEquals("FR", Titles.SHORT[Titles.title("Loki_fr", true).lang]);
        assertEquals(2021, Titles.title("Loki - 2021_eng", true).year);
        assertEquals("Fi", Titles.title("Fi -fr", true).title);
        assertEquals("De Spa", Titles.title("De Spa -NL", true).title);
        for (String x : new String[]{"", " ", "-", "_", "A 2020 )-", "Title (2020) -|- ", "2020 2021 ]", "((((", "Film 1999 ]]]", "\u0000", "_fr", "-it", "MX"}) Titles.safe(x, Item.MOVIE);
        for (String x : new String[]{"SUB", "ENG", "FR", "TR", "NL", "QB", "ESP", "IT", "DE", "PL", "IND", "SE", "NO", "FN", "ALB", "EX", "IR", "MULTI", "ARA"}) assertTrue(x, Titles.title("Some Title_" + x, true).title.equals("Some Title"));
    }

    /** Names stored by an older version are read again once, without fetching anything. */
    @Test public void storedNamesAreTidied() throws Exception {
        TvDb.Service s = service("test", "x");
        db.save(s);
        String[] names = {"Loki", "Loki_fr", "Loki-DE", "Loki - 2021_sub", "Slow Horses.-fr", "Slow Horses", "Spider-Man"};
        for (int i = 0; i < names.length; i++) db.getWritableDatabase().execSQL("INSERT INTO item(service,kind,xid,name,num,adult,year) VALUES(?,2,?,?,?,0,?)", new Object[]{s.id, "x" + i, names[i], i, i == 3 ? 0 : i < 4 ? 2021 : 2022});
        assertEquals("shown as they are until then", 7, new Catalog(db, true, true, false).shows.size());
        assertFalse(db.tidied());
        TvDb.Watched w = new TvDb.Watched();
        w.key = s.id + ":2:x1:7"; w.parent = s.id + ":2:x1"; w.title = "Loki_fr"; w.sub = ""; w.kind = Item.SERIES; w.pos = 60; w.len = 900; w.time = 5;
        db.watch(1, w);
        assertTrue(db.tidy());
        assertFalse("only once", db.tidy());
        assertTrue(db.tidied());
        assertEquals("Loki", db.recent(1, 5).get(0).title);
        Catalog c = new Catalog(db, true, true, false);
        assertEquals(3, c.shows.size());
        assertEquals("Loki", c.shows.get(0).name);
        int n = 0;
        for (Item t = c.shows.get(0); t != null; t = t.next) n++;
        assertEquals(4, n);
        assertEquals("Spider-Man", c.shows.get(2).name);
        try (android.database.Cursor q = db.getReadableDatabase().rawQuery("SELECT COUNT(*) FROM item WHERE name='Loki' AND year=2021", null)) { q.moveToNext(); assertEquals(4, q.getInt(0)); }
    }

    private static Item made(String name, int year, int lang) { Item t = new Item(); t.kind = Item.SERIES; t.name = name; t.year = (short) year; t.lang = (byte) lang; return t; }

    @Test public void translatedSecondNames() {
        java.util.Map<String, List<Item>> m = new java.util.LinkedHashMap<>();
        for (Item t : new Item[]{made("Slow Horses \u2013 Ein Fall f\u00fcr Jackson Lamb", 2022, 5), made("Slow Horses", 2022, 1), made("Dexter", 2006, 1), made("Dexter: New Blood", 2021, 2), made("Monsters", 2024, 1), made("Monsters: The Lyle Story", 2024, 4),
                made("Barbie", 2023, 1), made("Barbie: Una aventura", 2023, 4), made("Barbie: Una aventura", 2023, 1)}) { String k = t.kind + Titles.group(t.name); if (!m.containsKey(k)) m.put(k, new java.util.ArrayList<>()); m.get(k).add(t); }
        Catalog.translated(m);
        assertEquals(7, m.size());
        assertEquals("Slow Horses", m.get(Item.SERIES + "slowhorses").get(0).name);
        assertEquals(2, m.get(Item.SERIES + "slowhorses").size());
    }
}
