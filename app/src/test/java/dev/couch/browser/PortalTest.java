package dev.couch.browser;

import static org.junit.Assert.*;

import org.json.JSONObject;
import org.junit.Before;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.RuntimeEnvironment;
import org.robolectric.annotation.Config;

import java.util.List;

/** A Stalker portal, asked at tests/fake_portal.py. Needs tests/fake_tv.py. */
@RunWith(RobolectricTestRunner.class)
@Config(sdk = 30)
public class PortalTest {
    private static final String AT = "http://127.0.0.1:8099";
    private Tv tv;

    @Before public void start() throws Exception {
        Http.dir = RuntimeEnvironment.getApplication().getCacheDir();
        Http.text(AT + "/test/portal?forget=1");
        Tv.reset();
        tv = Tv.get(RuntimeEnvironment.getApplication());
    }

    private static TvDb.Service portal(String mac, String pass) {
        TvDb.Service s = new TvDb.Service();
        s.name = "Portal"; s.server = AT + "/c/"; s.user = mac; s.pass = pass;
        Sync.tidy(s);
        return s;
    }
    private String refused(String mac, String pass) throws Exception {
        try { tv.sync.login(portal(mac, pass)); return "in"; } catch (Sync.Problem e) { return e.getMessage(); }
    }
    /** How much came from where it plays, and that it is no page. */
    private static int plays(String url) throws Exception {
        try (okhttp3.Response r = Http.connect("x", url, 10000)) {
            assertEquals(url, 200, r.code());
            byte[] b = new byte[4000];
            int n = r.body().byteStream().read(b);
            assertNotEquals('<', b[0]);
            return n;
        }
    }

    @Test public void readsMacAddresses() {
        for (String s : new String[]{"00:1a:79:12:34:5f", "00-1A-79-12-34-5F", "001A7912345f", " 00 1A 79 12 34 5f "}) assertEquals(s, "00:1A:79:12:34:5F", Portal.mac(s));
        for (String s : new String[]{"", "ann", "001122334455", "00:1A:79:12:34", "00:1A:79:12:34:5G", null}) assertNull(s, Portal.mac(s));
        TvDb.Service s = portal("00-1a-79-00-00-01", "");
        assertTrue(s.portal() && s.xtream() && !s.panel());
        assertEquals(AT, s.server);
        assertEquals("portal\n00:1A:79:00:00:01\n127.0.0.1", Portal.name(s));
        assertFalse("somebody with a password is no box", portal("001A79000001", "secret").portal());
        assertEquals("http://x.test/a.ts", Portal.bare("ffmpeg http://x.test/a.ts -y"));
        assertFalse(Portal.ready("ffrt http://localhost/ch/5_"));
        assertEquals(0, Portal.ends("0000-00-00 00:00:00"));
        assertTrue(Portal.ends("March 4, 2031, 12:00 am") > 1900000000000L);
    }

    @Test public void knowsWhoMayComeIn() throws Exception {
        assertEquals("in", refused("00:1A:79:00:00:01", ""));
        assertTrue(refused("00:1A:79:00:00:02", "").contains("also wants a username"));
        assertEquals("in", refused("00:1A:79:00:00:02", "ann:lamp"));
        assertTrue(refused("00:1A:79:00:00:03", "").contains("has ended"));
        assertTrue(refused("00:1A:79:00:00:09", "").contains("does not know this MAC"));
    }

    @Test public void loadsAndPlaysEverything() throws Exception {
        TvDb.Service s = portal("00:1A:79:00:00:01", "");
        tv.sync.login(s);
        tv.db.save(s);
        tv.services.add(s);
        Http.text(AT + "/test/portal?lose=9");                           // it cuts the line now and then
        try { tv.sync.update(s, w -> { }); } finally { Http.text(AT + "/test/portal?lose=0"); }
        Catalog c = new Catalog(tv.db, true, true, true);
        assertTrue(c.channels.size() + "", c.channels.size() > 10);
        assertTrue(c.movies.size() + "", c.movies.size() > 10);
        Item tide = null, show = null, film = null, straight = null, asks = null, keeps = null;
        for (Item t : c.shows) if (t.name.contains("Tidemark")) tide = t; else show = t;
        for (Item t : c.movies) film = t;
        for (Item h : c.channels) for (Item t = h; t != null; t = t.next) {
            String url = tv.db.more(t.id)[2];
            if (url.startsWith("http")) straight = t; else asks = t;
            if (t.archive > 0) keeps = t;
        }
        assertNotNull("a show among the films", tide);
        for (Item t : new Item[]{straight, asks, film}) assertTrue(plays(Sync.play(s, t, null, tv.db.more(t.id)[2], false)) > 0);
        // Keys that are worth nothing any more are asked for again.
        Http.text(AT + "/test/portal?forget=1");
        assertTrue(plays(Sync.play(s, asks, null, tv.db.more(asks.id)[2], false)) > 0);

        for (Item t : new Item[]{tide, show}) {
            JSONObject o = tv.sync.info(s, t).getJSONObject("episodes");
            String season = o.keys().next();
            JSONObject e = o.getJSONArray(season).getJSONObject(0);
            assertTrue(t.name, plays(Sync.episode(s, e.getString("id"), e.getString("container_extension"))) > 0);
        }

        
        long now = System.currentTimeMillis();
        tv.sync.guide(s, 1, 2);
        int with = 0;
        for (Item h : c.channels) if (!tv.shows(h, now, now + 1).isEmpty()) with++;
        assertTrue("channels with a guide: " + with, with > 3);
        tv.sync.guideOf(s, keeps);
        TvDb.Show was = null;
        for (TvDb.Show p : tv.shows(keeps, now - 86400000L, now)) if (p.stop < now) was = p;
        assertNotNull("what was on yesterday", was);
        assertTrue(plays(Sync.past(s, keeps, null, tv.db.more(keeps.id)[2], was.start, was.stop, false)) > 0);
    }
}
