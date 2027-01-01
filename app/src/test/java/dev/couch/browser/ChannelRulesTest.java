package dev.couch.browser;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertNotNull;
import static org.junit.Assert.assertTrue;
import static org.junit.Assert.fail;

import dev.couch.browser.ChannelRules.Group;
import dev.couch.browser.ChannelRules.Said;
import dev.couch.browser.ChannelRules.Seen;
import dev.couch.browser.Entries.Channel;
import java.io.File;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Random;
import java.util.TreeMap;
import org.json.JSONArray;
import org.json.JSONObject;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.annotation.Config;

/** Channels as a home and a person want them, against apps/core/tests/channels.json, which was made without this code. */
@RunWith(RobolectricTestRunner.class)
@Config(sdk = 30, application = android.app.Application.class)
public class ChannelRulesTest {
    private static JSONObject vectors() throws Exception {
        for (File d = new File("").getAbsoluteFile(); d != null; d = d.getParentFile()) { File f = new File(d, "apps/core/tests/channels.json"); if (f.exists()) return new JSONObject(new String(Files.readAllBytes(f.toPath()), "UTF-8")); }
        throw new AssertionError("no channels.json");
    }
    private static Channel channel(JSONObject c) { return new Channel(c.optString("sid"), c.optString("id"), c.optString("name"), c.optInt("quality"), c.optString("guide"), c.optString("group"), c.optBoolean("limited")); }
    private static String sorted(Map<Integer, ?> m) throws Exception { JSONObject o = new JSONObject(); for (Map.Entry<Integer, ?> e : m.entrySet()) o.put("" + e.getKey(), e.getValue()); return Records.text(o); }

    @Test public void theSameAsEverywhere() throws Exception {
        JSONObject v = vectors();
        JSONArray l = v.getJSONArray("entries");
        assertTrue(l.length() >= 8);
        for (int i = 0; i < l.length(); i++) assertEquals(l.getJSONObject(i).getString("entry"), Entries.of(channel(l.getJSONObject(i).getJSONObject("channel"))));
        l = v.getJSONArray("cases");
        assertTrue(l.length() >= 22);
        for (int i = 0; i < l.length(); i++) {
            JSONObject x = l.getJSONObject(i), w = x.getJSONObject("gives");
            String name = x.getString("name");
            List<Channel> c = new ArrayList<>();
            List<Group> g = new ArrayList<>();
            Map<String, String> r = new HashMap<>();
            JSONArray a = x.getJSONArray("channels");
            for (int k = 0; k < a.length(); k++) c.add(channel(a.getJSONObject(k)));
            a = x.getJSONArray("groups");
            for (int k = 0; k < a.length(); k++) { JSONObject o = a.getJSONObject(k); g.add(new Group(o.getString("sid"), o.getString("id"), o.getString("name"))); }
            a = x.getJSONArray("records");
            for (int k = 0; k < a.length(); k++) r.put(a.getJSONObject(k).getString("k"), a.getJSONObject(k).get("v").toString());
            Seen s = new ChannelRules(x.getString("who"), r).see(c, g);
            assertEquals(name, w.getJSONArray("order").toString(), new JSONArray(s.order).toString());
            assertEquals(name, w.getJSONArray("hidden").toString(), new JSONArray(s.hidden).toString());
            assertEquals(name, w.getJSONArray("groups").toString(), new JSONArray(s.groups).toString());
            assertEquals(name, Records.text(w.getJSONObject("names")), sorted(s.names));
            assertEquals(name, Records.text(w.getJSONObject("guides")), sorted(s.guides));
            assertEquals(name, Records.text(w.getJSONObject("shifts")), sorted(s.shifts));
            JSONArray own = new JSONArray();
            for (ChannelRules.Shown o : s.own) own.put(new JSONObject().put("id", o.id).put("name", o.name).put("channels", new JSONArray(o.channels)));
            assertEquals(name, Records.text(w.getJSONArray("own")), Records.text(own));
        }
        l = v.getJSONArray("suggest");
        assertTrue(l.length() >= 4);
        for (int i = 0; i < l.length(); i++) {
            JSONObject x = l.getJSONObject(i);
            List<Guess.Name> g = new ArrayList<>();
            JSONArray a = x.getJSONArray("guide");
            for (int k = 0; k < a.length(); k++) { List<String> n = new ArrayList<>(); for (int m = 0; m < a.getJSONArray(k).getJSONArray(1).length(); m++) n.add(a.getJSONArray(k).getJSONArray(1).getString(m)); g.add(new Guess.Name(a.getJSONArray(k).getString(0), n)); }
            assertEquals(x.getString("name"), x.getJSONArray("gives").toString(), new JSONArray(Guess.guides(x.getString("name"), g)).toString());
        }
    }

    /** Records as a device has them. */
    private final Map<String, String> kept = new TreeMap<>();
    private void put(Map<String, JSONObject> l) {
        for (Map.Entry<String, JSONObject> e : l.entrySet()) if (e.getValue() == null) assertNotNull(e.getKey() + " was not there", kept.remove(e.getKey())); else kept.put(e.getKey(), Records.text(e.getValue()));
    }
    private List<Channel> c = new ArrayList<>();
    private final List<Group> g = Arrays.asList(new Group("aa", "1", "Sports"), new Group("aa", "2", "News"));
    private ChannelRules rules() { return new ChannelRules("5", kept); }
    private ChannelEdits edit() { return new ChannelEdits(rules(), c, g); }
    private Seen see() { return rules().see(c, g); }
    private void few() { String[] n = {"Pitch One", "Court Two", "Regatta", "Velo", "Harbour News", "Weather"}; for (int i = 0; i < 6; i++) c.add(new Channel("aa", "" + (i + 1), n[i], 0, "", i < 4 ? "1" : "2", false)); }
    private static List<Integer> l(Integer... n) { return Arrays.asList(n); }

    @Test public void changing() throws Exception {
        few();
        // For everybody.
        Said s = new Said();
        s.name = "  The river "; s.shift = -30;
        put(edit().say(2, s));
        assertEquals("The river", see().names.get(2)); assertEquals(-30, (int) see().shifts.get(2)); assertEquals("The river", edit().said(2).name);
        // Its number is another one now: the same record is written, not a second one.
        c.set(2, new Channel("aa", "77", "Regatta", 0, "", "1", false));
        s.guide = "regatta.uk";
        put(edit().say(2, s));
        assertEquals(1, kept.size()); assertEquals("regatta.uk", see().guides.get(2));
        put(edit().say(2, new Said()));
        assertTrue(kept.toString(), kept.isEmpty());
        Said loud = new Said();
        loud.gain = 6; loud.past = -2;
        put(edit().say(2, loud));
        assertEquals(6, (int) see().gains.get(2)); assertEquals(-2, (int) see().pasts.get(2)); assertEquals(null, see().names.get(2)); assertEquals(6, edit().said(2).copy().gain);
        loud.gain = loud.past = 0;
        put(edit().say(2, loud));
        assertTrue(kept.toString(), kept.isEmpty());
        put(ChannelEdits.sayShift("aa", 60)); assertEquals(6, see().shifts.size());
        put(ChannelEdits.sayShift("aa", 0)); assertTrue(kept.isEmpty());
        // Hiding, alone and as a category.
        put(edit().hide(l(1, 4), true));
        assertEquals(l(0, 2, 3, 5), see().order); assertEquals(l(1, 4), see().hidden);
        put(edit().hideGroups(l(0), true));
        assertEquals(l(5), see().order);
        put(edit().hide(l(2), false));
        assertEquals(l(2, 5), see().order);
        put(edit().hideGroups(l(0), false));
        assertEquals("hidden by itself stays hidden", l(0, 2, 3, 5), see().order);
        put(edit().hide(l(1, 4), false));
        assertTrue(kept.toString(), kept.isEmpty());
        // Groups keep what is hidden, at its place.
        put(edit().putGroup("00000000000000aa", "Sport with dad", l(3, 0, 2)));
        put(edit().putGroup("00000000000000bb", "Mornings", l(4)));
        put(edit().hide(l(0), true));
        assertEquals(l(3, 2), see().own.get(0).channels);
        put(edit().putGroup("00000000000000aa", "Sport", l(3, 2, 1)));
        put(edit().hide(l(0), false));
        assertEquals(l(3, 0, 2, 1), see().own.get(0).channels); assertEquals("Sport", see().own.get(0).name);
        put(edit().orderGroups(Arrays.asList("00000000000000bb", "00000000000000aa")));
        assertEquals("Mornings", see().own.get(0).name);
        put(edit().removeGroup("00000000000000aa")); put(edit().removeGroup("00000000000000bb"));
        assertTrue(kept.isEmpty());
        // Two channels alike: hiding one never hides the other, also when the first is gone.
        c.add(new Channel("aa", "9", "Velo", 0, "", "1", false));
        put(edit().hide(l(3), true));
        c.remove(3);
        assertEquals(6, see().order.size());
        // Newest first.
        kept.clear();
        put(ChannelEdits.newestFirst(rules(), "aa:2:7", "The Keeper's Log", 1931, true));
        assertTrue(rules().newestFirst("aa:2:7", "", 0)); assertTrue(rules().newestFirst("bb:2:1", "The keeper's log", 1931)); assertTrue(!rules().newestFirst("bb:2:1", "The keeper's log", 1932));
        put(ChannelEdits.newestFirst(rules(), "bb:2:1", "The Keeper's Log", 1931, false));
        assertTrue(kept.isEmpty());
    }

    /** Whatever is moved where, it comes out as a plain list would have it, with few moved ones. */
    @Test public void moving() throws Exception {
        Random dice = new Random(5);
        for (int i = 0; i < 12; i++) c.add(new Channel("aa", "" + i, "Channel " + i, 0, "", "1", false));
        List<Integer> want = new ArrayList<>();
        for (int i = 0; i < 12; i++) want.add(i);
        for (int n = 0; n < 300; n++) {
            int which = dice.nextInt(12), by = dice.nextInt(12);
            boolean behind = dice.nextBoolean();
            put(edit().place(which, by, behind));
            if (which != by) { want.remove((Integer) which); want.add(want.indexOf(by) + (behind ? 1 : 0), which); }
            assertEquals(want, see().order);
        }
        for (int i = 11; i >= 0; i--) put(edit().place(i, see().order.get(0), false));
        for (int i = 0; i < 12; i++) assertEquals(i, (int) see().order.get(i));
        assertTrue("nothing is moved any more", kept.isEmpty() || rules().runs.isEmpty());
        // Too many for one record is said, and nothing is written.
        for (int i = 12; i < 4000; i++) c.add(new Channel("aa", "" + i, "Channel " + i, 0, "", "1", false));
        List<Integer> all = new ArrayList<>();
        for (int i = 0; i < 4000; i++) all.add(i);
        try { edit().putGroup("00000000000000aa", "All", all); fail(); } catch (ChannelEdits.TooMany e) { /* as it should be */ }
    }

    @Test public void strangeRecordsDoNoHarm() {
        few();
        for (String v : new String[]{"", "null", "[]", "{}", "{\"of\":5,\"runs\":[5,\"x\",\"\u00e9\"]}", "{\"of\":[5],\"runs\":[\"AAAAAAAAAAAAAAAAA\"]}", "{\"hide\":\"\u00e9\u00e9\u00e9\",\"show\":7}", "{\"groups\":[5,[],[\"1\"],[1,2]]}", "{\"shift\":\"x\",\"name\":5}", "{\"shift\":99999999999}"})
            for (String k : new String[]{"order|5", "order", "order|", "hide|5|aa|a", "hide|5|aa|groups", "hide|5", "group|5|x", "group|5", "chan", "chan|aa", "chan|aa|x", "chan|aa|AAAAAAAAAAAAAAAA", "episodes|5", "episodes|5|", "", "|||"})
                assertEquals(k + " " + v, 6, new ChannelRules("5", Collections.singletonMap(k, v)).see(c, g).order.size());
    }

    /** As many as the largest services have: quick, also on a slow TV. */
    @Test public void many() throws Exception {
        for (int i = 0; i < 30000; i++) c.add(new Channel("aa", "" + i, "Channel " + i, i % 5, "c" + i + ".uk", "" + i % 300, false));
        List<Integer> some = new ArrayList<>();
        for (int i = 0; i < 1500; i++) some.add(i * 7);
        put(edit().hide(some, true)); put(edit().putGroup("00000000000000aa", "Mine", some.subList(0, 500))); put(edit().place(20000, 3, true));
        long t = System.nanoTime();
        Seen s = see();
        System.err.println("30000 channels in " + (System.nanoTime() - t) / 1000000 + " ms");
        assertEquals(28500, s.order.size()); assertEquals(1500, s.hidden.size());
    }
}
