package dev.couch.browser;

import static org.junit.Assert.*;

import android.content.ContentValues;

import org.junit.After;
import org.junit.Before;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.RuntimeEnvironment;
import org.robolectric.annotation.Config;

import java.util.List;
import java.util.stream.Collectors;

/** Seasons, episodes, people and awards from the open places, with the same answers and the same expectations as apps/core/tests/discover.rs. */
@RunWith(RobolectricTestRunner.class)
@Config(sdk = 30)
public class DeepTest {
    private Tv tv;
    private Places web;

    @Before public void start() throws Exception { fresh(Places.file("fog_signal.txt")); }
    @After public void stop() throws Exception { web.close(); }

    private Discover fresh(List<String[]> rules) throws Exception {
        if (web != null) web.close();
        tv = Tv.get(RuntimeEnvironment.getApplication());
        tv.db.getWritableDatabase().delete("info", null, null);
        web = new Places(tv, rules);
        return tv.discover = new Discover(tv, RuntimeEnvironment.getApplication().getAssets());
    }
    private void keys() { tv.keep("tmdb.key", "K"); tv.keep("omdb.key", "O"); tv.keep("trakt.id", "C"); }
    private static String said(List<Mark> l) { return l.stream().map(Mark::toString).collect(Collectors.joining(", ")); }
    /** As if all of it had been asked that many days ago. */
    private void later(int days) { ContentValues v = new ContentValues(); v.put("time", System.currentTimeMillis() - days * 86400000L); tv.db.getWritableDatabase().update("info", v, null, null); }

    @Test public void seasonsAndEpisodesWithoutAKey() {
        Seasons d = tv.discover.seasons;
        Seasons.Season s = d.season("Fog Signal", 1931, 1);
        assertEquals("1|A keeper waits.|https://p.test/s1.jpg|1931-04-02|1931-06-01", s.number + "|" + s.about + "|" + s.picture + "|" + s.date + "|" + s.ended);
        assertEquals("the 100 without a scale is not taken", "Rotten Tomatoes 91%, Mean of 2 episodes at TVmaze 7.6", said(s.marks));
        assertEquals("no special, and nothing made up", "1 TVmaze 8.1; 2 TVmaze 7.0; 3 ", s.episodes.stream().map(e -> e.number + " " + said(e.marks)).collect(Collectors.joining("; ")));
        assertEquals(8.1f, s.episodes.get(0).marks.get(0).value, 0.001f);
        assertEquals(10f, s.episodes.get(0).marks.get(0).of, 0);
        assertEquals(",,season", s.episodes.stream().map(e -> e.finale).collect(Collectors.joining(",")));
        assertEquals("[TVmaze (CC BY-SA), Wikidata]", s.from.toString());
        Seasons.Episode e = d.episode("Fog Signal", 1931, 1, 1);
        assertEquals("First Light|The lamp is lit.|30|https://p.test/e1.jpg|1", e.name + "|" + e.about + "|" + e.minutes + "|" + e.still + "|" + e.stills.size());
        assertEquals("[Finn Lens] [Cora Ink] 0", e.director + " " + e.writer + " " + e.reviews.size());
        assertEquals("[Eve Guest, A Sailor]", e.guests.toString());
        assertEquals("https://p.test/eve.jpg", e.guests.get(0).picture);
        e = d.episode("Fog Signal", 1931, 1, 3);
        assertEquals("nothing of the show stands in its place", "Another Order|||0|0", e.name + "|" + e.about + "|" + e.still + "|" + e.stills.size() + "|" + e.guests.size());
        assertNull("another number", d.episode("Fog Signal", 1931, 1, 9));
        assertNull("another show", d.episode("Fog Signal", 1950, 1, 1));
        assertEquals("it goes on", "", d.season("Fog Signal", 1931, 2).episodes.get(0).finale);
        List<Seasons.Season> l = d.all("Fog Signal", 1931);
        assertEquals("1  Rotten Tomatoes 91%, Mean of 2 episodes at TVmaze 7.6; 2 Storm ", l.stream().map(x -> x.number + " " + x.name + " " + said(x.marks)).collect(Collectors.joining("; ")));
        assertEquals("given along, for the dots", 3, l.get(0).episodes.size());
        assertEquals("one question for a season", "1 1 0 0 0", web.count("/tvmaze/seasons/51/") + " " + web.count("/tvmaze/seasons/52/") + " " + web.count("/trakt/") + " " + web.count("/tmdb/") + " " + web.count("/omdb/"));

        // Two days later only what goes on is asked again. After forty all of it.
        later(2);
        assertEquals(3, d.season("Fog Signal", 1931, 1).episodes.size()); d.season("Fog Signal", 1931, 2);
        assertEquals("1 2", web.count("/tvmaze/seasons/51/") + " " + web.count("/tvmaze/seasons/52/"));
        later(40);
        d.season("Fog Signal", 1931, 1); d.season("Fog Signal", 1931, 2);
        assertEquals("2 3", web.count("/tvmaze/seasons/51/") + " " + web.count("/tvmaze/seasons/52/"));
        for (String q : web.asked) assertTrue(q, q.contains("User-Agent: LectusPlay/1.0 (Android TV app)\n") && !q.contains("Referer") && !q.contains("Cookie"));
    }

    @Test public void seasonsAndEpisodesWithKeys() {
        keys();
        Seasons d = tv.discover.seasons;
        Seasons.Season s = d.season("Fog Signal", 1931, 1);
        assertEquals("Rotten Tomatoes 91%, TMDB 75%, Trakt 81% (70), Mean of 2 episodes at TVmaze 7.6", said(s.marks));
        assertEquals("each mark at its own episode, however it is counted there, and none that nobody voted for",
                "First Light: IMDb 8.8, TMDB 84% (20), TVmaze 8.1, Trakt 79% (50); Rocks: TVmaze 7.0; Another Order: TMDB 60% (4), Trakt 70% (9)", s.episodes.stream().map(e -> e.name + ": " + said(e.marks)).collect(Collectors.joining("; ")));
        Seasons.Episode e = d.episode("Fog Signal", 1931, 1, 1);
        assertEquals("[Eve Guest, A Sailor, Max Extra, Cook]", e.guests.toString());
        assertEquals("A quiet start that I liked a lot.|Well played by everybody.", e.reviews.stream().map(r -> r.text).collect(Collectors.joining("|")));
        assertEquals(3, e.stills.size());
        assertTrue(e.stills.get(1), e.stills.get(1).endsWith("/t/p/original/a.jpg"));
        assertEquals("[TVmaze (CC BY-SA), TMDB, Trakt, OMDb (CC BY-NC)]", e.from.toString());
        assertEquals("1 1 1", web.count("/omdb/") + " " + web.count("/tmdb/3/tv/77/season/1?") + " " + web.count("/trakt/shows/tt0000005/seasons/1?"));
        try (android.database.Cursor c = tv.db.getReadableDatabase().rawQuery("SELECT key, json FROM info", null)) { while (c.moveToNext()) assertFalse(c.getString(0), (c.getString(0) + c.getString(1)).matches("(?s).*api_?key.*")); }
    }

    @Test public void peopleAndMore() {
        Life life = tv.discover.life;
        assertTrue("named in the film itself", life.person("Brigitte Helm", Item.MOVIE, "Metropolis", 1927).sure);
        // Two of this name: the one with the day of birth that TVmaze has for this show.
        Life.Person p = life.person("Ann Pilot", Item.SERIES, "Fog Signal", 1931);
        assertTrue(p.sure);
        assertEquals("1901-02-03|Halifax|1980|Ann Pilot was an actor.\n\nShe kept lamps.", p.born + "|" + p.bornIn + "|" + p.died + "|" + p.about);
        assertEquals("https://p.test/ann.jpg|A. Maker, CC BY-SA 4.0, Wikimedia Commons", p.picture + "|" + p.credit);
        assertEquals("[Best Keeper 1933 won Fog Signal]", p.awards.toString());
        assertEquals("Metropolis 1927 Maria [Actor, Director]: ; Fog Signal 1931  [Actor]: ", works(p));
        assertEquals("[Wikidata, Wikipedia (CC BY-SA), Wikimedia Commons]", p.from.toString());
        // Marks that are there already are shown, and none is asked for.
        tv.discover.scores(Item.MOVIE, "Metropolis", 1927, null, null);
        assertEquals("Metropolis 1927 Maria [Actor, Director]: Rotten Tomatoes 97%; Fog Signal 1931  [Actor]: ", works(life.person("Ann Pilot", Item.SERIES, "Fog Signal", 1931)));
        assertNull("two of this name, and nothing that says which", life.person("Ann Pilot", Item.MOVIE, "Metropolis", 1927));

        Deep.More m = tv.discover.deep.more(Item.SERIES, "Fog Signal", 1931);
        assertEquals("[English] [Canada] [Halifax] [] [Thea Note] [Radio Tower]", m.languages + " " + m.countries + " " + m.places + " " + m.after + " " + m.music + " " + m.companies);
        assertEquals("[8000 USD] [21000 old crown worldwide]", m.budget + " " + m.income);
        assertEquals("[Best Keeper 1933 won Ann Pilot, Golden Lamp 1932 won, Silver Lamp 0 named]", m.awards.toString());
        assertEquals("Harbour TV Running 2 3 High Water 2099-01-02", m.on + " " + m.state + " " + m.next.season + " " + m.next.number + " " + m.next.name + " " + m.next.date);
        assertEquals("[TVmaze (CC BY-SA), Wikidata]", m.from.toString());
        m = tv.discover.deep.more(Item.MOVIE, "Metropolis", 1927);
        assertTrue(m.state.isEmpty() && m.next == null && m.awards.size() == 3);
    }
    private static String works(Life.Person p) { return p.works.stream().map(w -> w.name + " " + w.year + " " + w.part + " " + w.jobs + ": " + said(w.marks)).collect(Collectors.joining("; ")); }

    @Test public void strangeAnswers() throws Exception {
        for (String t : new String[]{"", "[]", "{}", "null", "5", "\"x\"", "{", "[null,[],{\"number\":\"x\"}]",
                "{\"id\":5,\"_embedded\":[1],\"seasons\":{},\"episodes\":[{\"episode_number\":-1},{\"episode_number\":2147483647}],\"results\":{\"bindings\":[{},5]},\"query\":{\"pages\":[{}]}}"}) {
            Discover d = fresh(java.util.Collections.singletonList(new String[]{"GET", t}));
            keys();
            assertEquals(Integer.MAX_VALUE, d.seasons.season("Fog Signal", 1931, Integer.MAX_VALUE).number);
            assertNotNull(d.seasons.all("\"\\ \u00e9", Integer.MIN_VALUE / 2));
            d.seasons.episode("Fog Signal", 0, 1, 1);
            assertNull(d.life.person("Ann \"Pilot\\", Item.MOVIE, "Metropolis", 1927));
            assertNotNull(d.deep.more(Item.SERIES, "", 0));
        }
    }

    /** Too much: left alone as long as it says, and asked again when that is short. */
    @Test public void placesThatWantToBeLeftAlone() throws Exception {
        for (Object[] x : new Object[][]{{"!429", 1}, {"!429 600", 1}, {"!503 600", 1}, {"!429 1", 2}}) {
            Discover d = fresh(Places.file("fog_signal.txt", new String[]{"generator=search", (String) x[0]}));
            for (int i = 0; i < 3; i++) { assertNull(d.life.person("Brigitte Helm", Item.MOVIE, "Metropolis", 1927)); if (x[0].equals("!429 1")) break; }
            assertEquals((String) x[0], x[1], web.count("/wiki/"));
            assertEquals("the others are still asked", 3, d.seasons.season("Fog Signal", 1931, 1).episodes.size());
        }
    }

    /** Too busy is not "nobody knows it": it is not kept, and asked again. */
    @Test public void aBusySearchIsNotKept() throws Exception {
        Discover d = fresh(Places.file("fog_signal.txt", new String[]{"generator=search", "{\"error\":{\"code\":\"cirrussearch-too-busy-error\"}}"}));
        assertNull(d.life.person("Brigitte Helm", Item.MOVIE, "Metropolis", 1927));
        assertEquals(3, web.count("/wiki/"));
        web.rules(Places.file("fog_signal.txt"));
        assertNotNull(d.life.person("Brigitte Helm", Item.MOVIE, "Metropolis", 1927));
    }
}
