package dev.couch.browser;

import android.net.Uri;

import androidx.media3.common.C;
import androidx.media3.common.util.UnstableApi;
import androidx.media3.datasource.BaseDataSource;
import androidx.media3.datasource.DataSpec;

import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.io.InterruptedIOException;
import java.io.OutputStream;
import java.io.RandomAccessFile;
import java.util.ArrayList;
import java.util.List;

/**
 * Keeps the last minutes of a live channel, so it can be paused and wound back, with a single connection to the service.
 * The channel is written round and round into one file. A list of times says where each moment starts.
 */
final class LiveBuffer implements Meter.Owner {
    interface Listener {
        /** Not a plain stream after all: a playlist that the player must read itself, or some other file type. */
        void other(boolean playlist);
        /** Nothing is coming in. The code is the server's answer, or 0. */
        void down(int code, int tries);
        void up();
    }

    static final int PACKET = 188;
    Meter meter = new Meter();
    @Override public Meter meter() { return meter; }
    private final String url;
    private final Listener listener;
    private final long size;
    private final File file;
    private final RandomAccessFile disk;
    private final byte[] memory;
    private long written;
    private final List<long[]> marks = new ArrayList<>();         // time, place
    private final List<Long> breaks = new ArrayList<>();
    private long time;                                            // how much has been received, in ms
    private volatile boolean closed;
    private volatile OutputStream copy;
    private volatile int turn;                                    // one more each time the connection is made anew at once
    private volatile long next;                                   // when it is tried again, or 0 while it is being tried

    LiveBuffer(String url, File dir, long size, Listener listener) throws IOException {
        this.url = url;
        this.listener = listener;
        this.size = Math.max(4 << 20, size) / PACKET * PACKET;
        if (dir == null) {
            memory = new byte[(int) this.size];
            file = null; disk = null;
        } else {
            memory = null;
            dir.mkdirs();
            File[] old = dir.listFiles();
            if (old != null) for (File f : old) f.delete();
            file = new File(dir, "live" + System.nanoTime());
            disk = new RandomAccessFile(file, "rw");
        }
    }

    void start() {
        final int mine = turn;
        new Thread(() -> run(mine), "live").start();
    }

    /** Tries again now instead of after the pause. A connection that is working or being made is left alone. */
    synchronized void hurry() { if (next > 0 && !closed) { turn++; next = 0; notifyAll(); start(); } }

    /** When the next try comes, by Net.now(); 0 while one is going on. */
    long next() { return next; }
    private volatile long began;
    private volatile boolean refused;
    /** Since when the channel has been coming in, or 0. */
    long began() { return began; }
    /** The service said no, so it does not count this connection. */
    boolean refused() { return refused; }

    void close() {
        closed = true;
        copy(null);
        Http.drop(this);                                          // before anything else is opened: the service may allow only one
        new Thread(() -> {
            synchronized (this) {
                notifyAll();
                try { if (disk != null) disk.close(); } catch (IOException ignored) { }
                if (file != null) file.delete();
            }
        }).start();
    }

    /** Also writes everything from now on somewhere else: how a channel being watched is recorded. */
    void copy(OutputStream o) { copy = o; }

    // ---- times

    synchronized long newest() { return time; }
    synchronized long oldest() { return marks.isEmpty() ? 0 : marks.get(0)[0]; }

    /** The start of the moment at or just before t: {time, place}. */
    synchronized long[] find(long t) {
        long[] best = marks.isEmpty() ? new long[]{0, Math.max(0, written - size)} : marks.get(0);
        for (long[] m : marks) if (m[0] <= t) best = m; else break;
        return best;
    }

    /** After a break in the stream: where to carry on, or null when this was the real end. */
    synchronized long[] after(long place) {
        for (long b : breaks) if (b > place) {
            for (long[] m : marks) if (m[1] >= b) return m;
            return new long[]{time, b};
        }
        return null;
    }

    // ---- receiving

    private boolean over(int mine) { return closed || turn != mine; }

    private void run(int mine) {
        int tries = 0, no = 0;
        while (!over(mine)) {
            int way = Net.turn;
            int code = 0;
            boolean got = false;
            long before = written;
            try (okhttp3.Response r = Http.connect(this, url, 15000, "Accept", "*/*")) {
                code = r.code();
                r.body().source().timeout().timeout(10, java.util.concurrent.TimeUnit.SECONDS);        // a channel never pauses this long
                try {
                    if (code < 400 && !over(mine)) receive(r.body().byteStream(), written > 0, mine);
                } finally { Http.drop(this); }                    // at once, or the rest would be waited for
            } catch (Other o) {
                if (!over(mine)) listener.other(o.playlist);
                return;
            } catch (IOException | RuntimeException e) { Tv.log("live: " + e, null); }
            if (over(mine)) return;
            got = written > before || way != Net.turn;            // cut by a change of network: no reason to wait
            tries = got ? 1 : tries + 1;
            no = code < 400 ? 0 : no + 1;
            began = 0;
            refused = no > 0;
            long wait = no > 0 ? Net.pause(no) * 1000L : tries == 1 ? 300 : Net.pause(tries - 1) * 1000L;
            synchronized (this) {
                if (over(mine)) return;
                next = Net.now() + wait;
                listener.down(code, tries);
                try { while (!over(mine) && next > Net.now()) wait(Math.max(1, next - Net.now())); } catch (InterruptedException e) { return; }
                if (over(mine)) return;
                next = 0;
            }
        }
    }

    private static final class Other extends IOException { final boolean playlist; Other(boolean p) { playlist = p; } }

    private void receive(InputStream in, boolean again, int mine) throws IOException {
        byte[] b = new byte[PACKET * 700];
        int have = 0;
        boolean first = true;
        lastClock = -1;
        lastTable = -1;
        while (true) {
            int n = in.read(b, have, b.length - have);
            if (n < 0 || over(mine)) return;
            have += n;
            if (have < PACKET * 3) continue;
            if (first) {
                int s = 0;
                while (s < PACKET * 2 && !(b[s] == 0x47 && b[s + PACKET] == 0x47)) s++;
                if (s == PACKET * 2) throw new Other(new String(b, 0, 16, "ISO-8859-1").contains("#EXT"));
                System.arraycopy(b, s, b, 0, have -= s);
                first = false;
                if (again && written > 0) synchronized (this) { breaks.add(written); }
                began = Net.now();
                refused = false;
                listener.up();
            }
            int at = 0;
            while (have - at >= PACKET) {
                if (b[at] != 0x47) {                                      // lost step: find the next packet
                    int s = at + 1;
                    while (s < have && b[s] != 0x47) s++;
                    write(b, 0, at);
                    System.arraycopy(b, s, b, 0, have -= s);
                    at = 0;
                    continue;
                }
                look(b, at, written + at);
                at += PACKET;
            }
            write(b, 0, at);
            System.arraycopy(b, at, b, 0, have -= at);
        }
    }

    private long lastClock, lastTable, lastMark, lastKey;
    private int clockPid = -1;

    /** Follows the clock inside the stream, and notes where a picture can start. */
    private void look(byte[] b, int p, long place) {
        int pid = (b[p + 1] & 0x1f) << 8 | b[p + 2] & 0xff;
        if (pid == 0) { lastTable = place; return; }
        if ((b[p + 3] & 0x20) == 0 || b[p + 4] == 0) return;
        int flags = b[p + 5];
        boolean clock = (flags & 0x10) != 0 && (b[p + 4] & 0xff) >= 7;
        if (clock) {
            long v = ((b[p + 6] & 0xffL) << 25 | (b[p + 7] & 0xffL) << 17 | (b[p + 8] & 0xffL) << 9 | (b[p + 9] & 0xffL) << 1 | (b[p + 10] & 0xffL) >> 7) / 90;
            clockPid = pid;
            synchronized (this) {
                if (lastClock >= 0) {
                    long d = v - lastClock;
                    if (d < 0 || d > 5000) { if (d < -100000000L) d = 0; else { breaks.add(lastTable >= 0 ? lastTable : place); d = 0; } }
                    time += d;
                }
                lastClock = v;
            }
        }
        boolean key = (flags & 0x40) != 0 && pid == clockPid;
        if (key) lastKey = time;
        if (key ? time - lastMark >= 400 || marks.isEmpty() : clock && time - lastKey > 8000 && time - lastMark > 1000) synchronized (this) {
            long from = lastTable >= 0 && place - lastTable < PACKET * 400L && (marks.isEmpty() || lastTable > marks.get(marks.size() - 1)[1]) ? lastTable : place;
            marks.add(new long[]{time, from});
            lastMark = time;
        }
    }

    private void write(byte[] b, int from, int n) throws IOException {
        if (n <= 0) return;
        OutputStream o = copy;
        if (o != null) try { o.write(b, from, n); } catch (IOException e) { copy = null; }
        synchronized (this) {
            if (closed) return;
            int at = (int) (written % size), one = (int) Math.min(n, size - at);
            if (memory != null) {
                System.arraycopy(b, from, memory, at, one);
                System.arraycopy(b, from + one, memory, 0, n - one);
            } else {
                disk.seek(at);
                disk.write(b, from, one);
                if (n > one) { disk.seek(0); disk.write(b, from + one, n - one); }
            }
            written += n;
            long oldest = written - size + (1 << 20);
            while (marks.size() > 1 && marks.get(0)[1] < oldest) marks.remove(0);
            while (!breaks.isEmpty() && breaks.get(0) < oldest) breaks.remove(0);
            notifyAll();
        }
    }

    // ---- playing

    /** Hands the player bytes from a place on, waiting for more when it has caught up. */
    @UnstableApi final class Source extends BaseDataSource {
        private final long start;
        private long at, end;
        private boolean open;

        Source(long start) { super(true); this.start = start; }

        @Override public long open(DataSpec s) {
            transferInitializing(s);
            at = start + s.position;
            open = true;
            transferStarted(s);
            return C.LENGTH_UNSET;
        }

        @Override public int read(byte[] b, int off, int len) throws IOException {
            if (len == 0) return 0;
            synchronized (LiveBuffer.this) {
                long until = System.currentTimeMillis() + 60000;
                while (true) {
                    end = Long.MAX_VALUE;
                    for (long x : breaks) if (x > start) { end = x; break; }
                    if (at >= end) return C.RESULT_END_OF_INPUT;
                    if (at < written) break;
                    if (closed || System.currentTimeMillis() > until) throw new IOException("stream stopped");
                    try { LiveBuffer.this.wait(1000); } catch (InterruptedException e) { Thread.currentThread().interrupt(); throw new InterruptedIOException(); }
                }
                if (at < written - size) throw new IOException("too old");
                int from = (int) (at % size), n = (int) Math.min(Math.min(len, Math.min(written, end) - at), size - from);
                if (memory != null) System.arraycopy(memory, from, b, off, n);
                else {
                    disk.seek(from);                              // not a FileChannel: that closes for good when the player interrupts its reader
                    n = disk.read(b, off, n);
                    if (n <= 0) throw new IOException("nothing there");
                }
                at += n;
                bytesTransferred(n);
                return n;
            }
        }

        @Override public Uri getUri() { return open ? Uri.parse("live://buffer") : null; }
        @Override public void close() { if (open) { open = false; transferEnded(); } }
    }
}
