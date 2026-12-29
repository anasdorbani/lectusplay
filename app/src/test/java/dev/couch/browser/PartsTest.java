package dev.couch.browser;

import static org.junit.Assert.*;

import org.json.JSONObject;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.annotation.Config;

import java.io.File;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

/** Where the intro, the recap and the credits are said to be. */
@RunWith(RobolectricTestRunner.class)
@Config(sdk = 30)
public class PartsTest {
    private static final long MIN = 60000, LONG = 45 * MIN;

    @Test public void readsChapterNames() {
        for (String n : new String[]{"Intro", "INTRO", "Opening", "OP", "OP1", "NCOP", "Opening Credits", "Main Titles", "Title Sequence", "02 - Intro", "Chapter 2: Opening", "G\u00e9n\u00e9rique"}) assertEquals(n, Parts.INTRO, Parts.kind(n));
        for (String n : new String[]{"Recap", "Previously on The Keeper's Log", "Previously", "Last time on"}) assertEquals(n, Parts.RECAP, Parts.kind(n));
        for (String n : new String[]{"Credits", "End Credits", "Ending", "ED", "ED 2", "Outro", "Closing credits", "Abspann"}) assertEquals(n, Parts.CREDITS, Parts.kind(n));
        for (String n : new String[]{"", null, "Chapter 1", "Part A", "3", "The opening of the vault", "Introduction to magic", "Operation", "Ed and Nancy", "Happy ending?!  maybe", "Preview", "The End of the road", "Edition"}) assertEquals("" + n, -1, Parts.kind(n));
    }

    private static List<Parts.Chapter> list(Object... a) {
        List<Parts.Chapter> l = new ArrayList<>();
        for (int i = 0; i < a.length; i += 2) l.add(new Parts.Chapter(((Number) a[i]).longValue(), -1, (String) a[i + 1]));
        return l;
    }

    @Test public void onlyBelievableChapters() {
        assertEquals("[1:0-40000, 0:40000-130000, 2:2580000-2700000]", Parts.chapters(list(0, "Recap", 40000, "Intro", 130000, "Part A", 43 * MIN, "Credits"), LONG).toString());
        assertEquals("a first chapter of twenty minutes is the film", "[]", Parts.chapters(list(0, "Opening", 20 * MIN, "The heist"), 100 * MIN).toString());
        assertEquals("credits are at the end", "[]", Parts.chapters(list(0, "Credits", MIN, "Film"), LONG).toString());
        assertEquals("[]", Parts.chapters(list(0, "Intro"), 0).toString());
    }

    @Test public void readsWhatServicesSend() throws Exception {
        assertEquals("[0:62000-150000, 2:2580000-2700000]", Parts.sent(new JSONObject("{\"title\":\"x\",\"info\":{\"intro_start\":\"62\",\"intro_end\":\"00:02:30\",\"credits_start\":2580}}"), LONG).toString());
        assertEquals("[0:62000-150000]", Parts.sent(new JSONObject("{\"skip_intro\":{\"start\":62000,\"end\":150000},\"credits\":\"Ada Marsh\"}"), 200000).toString());
        assertEquals("[1:0-30000]", Parts.sent(new JSONObject("{\"recapStartTime\":0,\"recapEndTime\":30.0}"), LONG).toString());
        assertEquals("[0:0-90000]", Parts.sent(new JSONObject("{\"introEndMs\":90000}"), LONG).toString());
        for (String s : new String[]{"{}", "{\"intro\":\"An old friend\",\"credits\":12,\"start\":\"10\",\"end\":\"20\"}", "{\"intro_start\":null,\"intro_end\":\"\"}", "{\"info\":{\"start\":\"5\",\"stop\":\"9\"}}"}) {
            assertEquals(s, "[]", Parts.sent(new JSONObject(s), LONG).toString());
            assertFalse(s, Parts.tells(new JSONObject(s)));
        }
    }

    @Test public void firstSourceWinsForEachKind() {
        List<Parts.Part> file = Parts.chapters(list(10000, "Intro", 70000, "Film"), LONG), marked = Parts.marked("20-50", "0-9", "95", LONG);
        assertEquals("[0:10000-70000, 1:0-9000, 2:2605000-2700000]", Parts.choose(file, new ArrayList<>(), marked).toString());
        assertEquals("half a mark is no mark", "[]", Parts.marked("20", "", "", LONG).toString());
        List<Parts.Part> l = Parts.choose(file, marked);
        assertEquals(Parts.INTRO, Parts.at(l, 10000).kind);
        assertNull(Parts.at(l, 69000));
        assertNull(Parts.at(l, 100000));
        assertEquals(30000, Parts.tail(LONG)); assertEquals(28800, Parts.tail(24 * MIN)); assertEquals(8000, Parts.tail(50000));
    }

    /** Fed in odd sizes, the way a network does it. */
    private static String read(File f, int step) throws Exception {
        byte[] b = Files.readAllBytes(f.toPath());
        StringBuilder s = new StringBuilder();
        Parts.Reader r = new Parts.Reader(l -> { for (Parts.Chapter c : l) s.append(c.from / 1000).append(' ').append(c.name).append(", "); });
        for (int at = 0; at < Math.min(b.length, 3 << 20); at += step) r.feed(at, Arrays.copyOfRange(b, at, Math.min(b.length, at + step)), 0, Math.min(step, b.length - at));
        return s.toString();
    }

    @Test public void readsChaptersInFiles() throws Exception {
        File d = new File("../tests/media");
        org.junit.Assume.assumeTrue(new File(d, "chap.mkv").exists());
        for (int step : new int[]{7, 100, 65536, 3 << 20}) {
            assertEquals("0 Previously on, 12 Opening, 45 Chapter 1, 150 End Credits, ", read(new File(d, "chap.mkv"), step));
            assertEquals("0 Recap, 5 Intro, 15 Part A, 38 Credits, 44 Preview, ", read(new File(d, "chap.mp4"), step));
        }
        assertEquals("", read(new File(d, "film.mkv"), 4096));
        assertEquals("", read(new File(d, "live0.ts"), 4096));
    }
}
