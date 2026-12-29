package dev.couch.browser;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertTrue;

import org.junit.Test;

public class MeterTest {
    @Test public void countsAndMeasures() {
        Meter m = new Meter();
        assertEquals(0, m.rate(3000, 5000));
        for (int t = 10000; t < 20000; t += 100) m.add(100000, t);            // 1 MB a second is 8 Mbps
        assertEquals(10000000, m.total());
        assertEquals(8000000, m.rate(3000, 20000));
        assertEquals(8000000, m.best());
        assertEquals(0, m.rate(3000, 30000));                                 // nothing has come for a while
        assertEquals(8000000, m.best());
        float[] s = m.seconds(15, 20000);
        assertEquals(0, s[0], 0);
        assertEquals(8000000, s[14], 0);
        m.add(500, 10000 + 240 * 500);                                       // round once: the old half second is not counted again
        assertTrue(m.rate(500, 10000 + 241 * 500) <= 8000);
    }

    @Test public void aNewStreamIsMeasuredFromItsStart() {
        Meter m = new Meter();
        m.add(1000000, 50000); m.add(1000000, 50600);
        assertEquals(16000000, m.rate(3000, 51000));                          // two half seconds, not three seconds
    }

    @Test public void words() {
        assertEquals("3.4 MB", Meter.megabytes(3400000));
        assertEquals("412 MB", Meter.megabytes(412345678));
        assertEquals("1.93 GB", Meter.megabytes(1930000000L));
    }
}
