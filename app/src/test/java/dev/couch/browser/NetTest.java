package dev.couch.browser;

import static org.junit.Assert.*;

import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.annotation.Config;

import java.io.OutputStream;
import java.net.InetAddress;
import java.net.ServerSocket;
import java.net.Socket;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;

/** Coming back after the network changed, and services that still count the old connection. */
@RunWith(RobolectricTestRunner.class)
@Config(sdk = 30)
public class NetTest {
    @Test public void waitsLongerEachTime() {
        int[] want = {1, 2, 4, 8, 10, 10, 10};
        for (int i = 0; i < want.length; i++) assertEquals(want[i], Net.pause(i + 1));
        int sum = 0, n = 0;
        while (sum < Net.SOON / 1000) sum += Net.pause(++n);
        assertTrue("about twenty tries in three minutes, not hundreds: " + n, n > 15 && n < 25);
    }

    @Test public void knowsWhichAnswersMeanInUse() {
        for (int c : new int[]{401, 403, 405, 406, 429, 458, 461, 509}) assertTrue("" + c, Net.refused(c));
        for (int c : new int[]{0, 200, 302, 404, 410, 500, 502, 503}) assertFalse("" + c, Net.refused(c));
        assertEquals(1, Net.busy(1, 1)); assertEquals(1, Net.busy(3, 2));
        assertEquals(0, Net.busy(0, 1)); assertEquals(0, Net.busy(1, 4));
        assertEquals("a service that names no limit says nothing", -1, Net.busy(5, 0));
    }

    /** Measured on a real service, twice: 5 minutes, during which it answered 458 to the new address. */
    @Test public void waitsAsLongAsAServiceKeepsCounting() {
        assertTrue(Net.lasts(458) > (5 * 60 + 2) * 1000L);
        for (int c : new int[]{429, 458, 509}) assertEquals("" + c, Net.KEPT, Net.lasts(c));
        for (int c : new int[]{0, 401, 403, 404, 500}) assertEquals("a plain no is not waited for that long: " + c, 60000, Net.lasts(c));
    }

    /** Answers "no" the first times, then sends a stream. Counts how many connections are open at the same time. */
    private static final class Service extends Thread {
        final ServerSocket in = new ServerSocket(0, 9, InetAddress.getByName("127.0.0.1"));
        final List<Long> asked = Collections.synchronizedList(new ArrayList<>());
        final int no;
        volatile int open, most;
        Service(int no) throws Exception { this.no = no; setDaemon(true); start(); }
        String url() { return "http://127.0.0.1:" + in.getLocalPort() + "/live/u/p/1.ts"; }
        @Override public void run() {
            try { while (true) { Socket s = in.accept(); new Thread(() -> serve(s)).start(); } } catch (Exception ignored) { }
        }
        private void serve(Socket s) {
            asked.add(System.currentTimeMillis());
            boolean yes = asked.size() > no;
            if (yes) synchronized (this) { most = Math.max(most, ++open); }
            try (OutputStream o = s.getOutputStream()) {
                s.getInputStream().read(new byte[4096]);
                o.write((yes ? "HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n" : "HTTP/1.1 458 Limit\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").getBytes());
                byte[] b = new byte[LiveBuffer.PACKET * 20];
                for (int i = 0; i < b.length; i += LiveBuffer.PACKET) { b[i] = 0x47; b[i + 1] = 0x1f; b[i + 2] = (byte) 0xff; b[i + 3] = 0x10; }
                while (yes) { o.write(b); o.flush(); Thread.sleep(20); }
            } catch (Exception ignored) {
            } finally { if (yes) synchronized (this) { open--; } }
        }
    }

    private static final class Heard implements LiveBuffer.Listener {
        final List<Integer> down = Collections.synchronizedList(new ArrayList<>());
        volatile int up;
        @Override public void other(boolean playlist) { fail("it is a plain stream"); }
        @Override public void down(int code, int tries) { down.add(code); }
        @Override public void up() { up++; }
    }

    private interface Check { boolean ok(); }
    private static void until(String what, int ms, Check c) throws Exception {
        for (long end = System.currentTimeMillis() + ms; !c.ok(); Thread.sleep(10)) if (System.currentTimeMillis() > end) fail(what);
    }

    @Test public void keepsAskingWhileTheOldConnectionCounts() throws Exception {
        Service s = new Service(2);
        Heard h = new Heard();
        LiveBuffer b = new LiveBuffer(s.url(), null, 1 << 20, h);
        b.start();
        until("a picture after two refusals", 9000, () -> h.up == 1);
        assertEquals("[458, 458]", h.down.toString());
        long one = s.asked.get(1) - s.asked.get(0), two = s.asked.get(2) - s.asked.get(1);
        assertTrue(one + " " + two, one > 900 && one < 1900 && two > 1900 && two < 2900);
        b.close();
        until("closed at once", 1000, () -> s.open == 0);
        s.in.close();
    }

    @Test public void triesNowWhenAsked() throws Exception {
        Service s = new Service(3);
        Heard h = new Heard();
        LiveBuffer b = new LiveBuffer(s.url(), null, 1 << 20, h);
        b.start();
        for (int i = 1; i < 4; i++) { final int n = i; until("refused " + n, 3000, () -> h.down.size() == n && b.next() > 0); b.hurry(); }
        until("a picture without the pauses", 900, () -> h.up == 1);
        b.close();
        s.in.close();
    }

    @Test public void changeOfNetworkMakesOneNewConnection() throws Exception {
        Service s = new Service(0);
        Heard h = new Heard();
        LiveBuffer b = new LiveBuffer(s.url(), null, 1 << 20, h);
        b.start();
        until("playing", 5000, () -> h.up == 1);
        Net.turn++;
        Http.dropBefore(Long.MAX_VALUE);
        until("playing again soon", 1500, () -> h.up == 2);
        assertEquals("never two at once", 1, s.most);
        b.close();
        LiveBuffer c = new LiveBuffer(s.url(), null, 1 << 20, h);      // the next channel, at once
        c.start();
        until("the next one", 1500, () -> h.up == 3);
        c.close();
        s.in.close();
    }
}
