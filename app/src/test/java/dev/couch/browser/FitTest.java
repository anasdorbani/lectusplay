package dev.couch.browser;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;

import org.junit.Test;

/** Which size of the picture suits the line. The clock counts in half seconds, as in the player. */
public class FitTest {
    private static final long MOVIE = 40000000;
    private long t = 1000;

    /** So many seconds of the same; says the size at the end. */
    private int go(Fit f, double seconds, boolean waits, boolean begins, long speed, long line, long ahead) {
        int r = f.now;
        for (int i = 0; i < seconds * 2; i++, t += 500) r = f.look(t, waits, begins, speed, line, ahead, 2160, MOVIE);
        return r;
    }
    private int plays(Fit f, double seconds, long line) { return go(f, seconds, false, false, 0, line, 60000); }
    private int stands(Fit f, double seconds, long speed) { return go(f, seconds, true, false, speed, 0, 0); }

    @Test public void goesDownWhenThePictureStops() {
        Fit f = new Fit();
        assertEquals(0, plays(f, 60, 0));
        assertEquals("a short stop is no reason", 0, stands(f, 2, 11000000));
        assertEquals(0, plays(f, 120, 0));
        assertEquals("what fits at once, not step by step", 1080, stands(f, 3.5, 11000000));
        plays(f, 120, 0);
        assertEquals(480, stands(f, 3.5, 2000000));
        assertEquals("nothing is smaller", 480, stands(f, 60, 500000));
        f = new Fit();
        assertEquals("the smallest, however slow", 480, stands(f, 3.5, 100000));
        f = new Fit();
        assertEquals("nothing comes at all: that is not the size", 0, stands(f, 60, 0));
        f = new Fit();
        plays(f, 20, 0); stands(f, 1, 6000000); plays(f, 20, 0);
        assertEquals("the second stop in a minute", 720, stands(f, 1.5, 6000000));
        f = new Fit();
        assertEquals("the beginning may take longer", 0, go(f, 9, true, true, 6000000, 0, 0));
        assertEquals(720, go(f, 2, true, true, 6000000, 0, 0));
    }

    @Test public void goesUpCarefully() {
        Fit f = new Fit();
        plays(f, 10, 0);
        assertEquals(480, stands(f, 3.5, 3000000));
        assertEquals("not so soon", 480, plays(f, 170, 200000000));
        assertEquals("nor with little in hand", 480, go(f, 60, false, false, 0, 200000000, 5000));
        assertEquals("nor when it would only just fit", 480, plays(f, 60, 5000000));
        assertEquals(720, plays(f, 1, 9000000));
        assertEquals(0, plays(f, 200, 70000000));
        // Too early: it comes down again, and waits twice as long before it tries once more.
        assertEquals(1080, stands(f, 3.5, 12000000));
        assertEquals(1080, plays(f, 350, 70000000));
        assertEquals(0, plays(f, 20, 70000000));
        f.pick(720, true); f.broken = true;
        assertEquals("the film itself does not open here", 1080, plays(f, 1000, 200000000));
    }

    @Test public void theViewersChoiceStays() {
        Fit f = new Fit();
        f.pick(720, false);
        assertEquals(720, stands(f, 60, 100000));
        assertEquals(720, plays(f, 4000, 200000000));
        f.pick(0, false);
        assertEquals(0, stands(f, 60, 100000));
        f.pick(0, true); f.stuck = true;
        assertEquals("the server made nothing smaller of it", 0, stands(f, 60, 100000));
    }

    @Test public void slowOnlyWhenItIsKnown() {
        Fit f = new Fit();
        assertFalse("it loads in good time, so nothing is known", f.slow(false)); assertTrue("it waits", f.slow(true));
        f.now = 720; assertTrue("made smaller since it waited", f.slow(false));
        f.broken = true; assertFalse("made since this TV cannot open it", f.slow(false));
        f.broken = false; f.auto = false; assertFalse("the viewer chose it", f.slow(false));
    }

    @Test public void onlySizesThatHelp() {
        assertTrue(Fit.helps(1080, 2160, MOVIE)); assertTrue(Fit.helps(480, 2160, 0));
        assertTrue("the same height in fewer bits", Fit.helps(1080, 1080, 30000000)); assertFalse(Fit.helps(1080, 1080, 9000000)); assertFalse(Fit.helps(1080, 1080, 0));
        assertFalse("no larger than it is", Fit.helps(1080, 720, 30000000));
        assertFalse("it has fewer bits already", Fit.helps(720, 1080, 3000000)); assertTrue(Fit.helps(480, 1080, 3000000));
        assertTrue("nothing is known", Fit.helps(1080, 0, 0));
    }

    @Test public void words() {
        assertEquals("40 Mbit/s", Fit.speed(40000000)); assertEquals("8 Mbit/s", Fit.speed(8000000)); assertEquals("1.5 Mbit/s", Fit.speed(1500000)); assertEquals("10 Mbit/s", Fit.speed(9960000));
        Fit f = new Fit();
        assertEquals("This TV does not know this kind of picture, so Home converts it.", Fit.why(f, "VideoCodecNotSupported,AudioCodecNotSupported", "Home", "movie"));
        assertEquals("This TV does not play the episode as it is, so your server converts it.", Fit.why(f, "", "your server", "episode"));
        f.now = 720;
        assertEquals("The connection is slow just now, so Home makes the movie smaller.", Fit.why(f, "VideoResolutionNotSupported", "Home", "movie"));
        f.auto = false;
        assertEquals("Your server makes the movie smaller, as you chose.", Fit.why(f, "", "your server", "movie"));
    }
}
