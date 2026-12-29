package dev.couch.browser;

import java.io.BufferedOutputStream;
import java.io.Closeable;
import java.io.EOFException;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/** The lists as they were put together last, in one small file each, so that a start reads them instead of sorting everything again. Only a copy: the database is what counts, and a copy that does not belong to it is not used. */
final class Snapshot {
    private Snapshot() { }

    static final class Out implements Closeable {
        private final OutputStream o;
        private final File to, part;
        private final Map<String, Integer> known = new HashMap<>();
        private boolean done;

        Out(File f, long stamp) throws IOException {
            to = f;
            part = new File(f.getPath() + ".part");
            o = new BufferedOutputStream(new FileOutputStream(part), 1 << 16);
            n(stamp);
        }
        void n(long v) throws IOException { v = v << 1 ^ v >> 63; while ((v & ~0x7fL) != 0) { o.write((int) (v & 0x7f | 0x80)); v >>>= 7; } o.write((int) v); }
        void s(String s) throws IOException { byte[] b = s.getBytes(StandardCharsets.UTF_8); n(b.length == s.length() ? b.length : -b.length); o.write(b); }
        /** One of a few words that come again and again, or null. */
        void word(String s) throws IOException {
            if (s == null) { n(0); return; }
            Integer i = known.get(s);
            if (i != null) { n(i); return; }
            known.put(s, known.size() + 1);
            n(known.size());
            s(s);
        }
        /** Only a whole file takes the place of the old one. */
        void done() throws IOException { n(END); o.flush(); done = true; }
        @Override public void close() throws IOException { o.close(); if (!done || !part.renameTo(to)) part.delete(); }
    }

    private static final int END = 77177;

    static final class In implements Closeable {
        private final InputStream i;
        private final byte[] b = new byte[1 << 17];
        private int at, end;
        private final List<String> known = new ArrayList<>();
        final long stamp;

        In(File f) throws IOException { i = new FileInputStream(f); stamp = n(); }
        private void more() throws IOException { end = i.read(b, 0, b.length); at = 0; if (end <= 0) { end = 0; throw new EOFException(); } }
        long n() throws IOException {
            long v = 0;
            for (int by = 0; by < 70; by += 7) {
                if (at == end) more();
                int c = b[at++];
                v |= (long) (c & 0x7f) << by;
                if (c >= 0) return v >>> 1 ^ -(v & 1);
            }
            throw new IOException("not a number");
        }
        String s() throws IOException {
            int n = (int) n(), size = Math.abs(n);
            if (size > 1 << 20) throw new IOException("not a text");
            if (end - at >= size) { String s = new String(b, at, size, n >= 0 ? StandardCharsets.ISO_8859_1 : StandardCharsets.UTF_8); at += size; return s; }
            byte[] t = new byte[size];
            for (int k = 0; k < size; ) { if (at == end) more(); int g = Math.min(size - k, end - at); System.arraycopy(b, at, t, k, g); k += g; at += g; }
            return new String(t, n >= 0 ? StandardCharsets.ISO_8859_1 : StandardCharsets.UTF_8);
        }
        String word() throws IOException {
            int n = (int) n();
            if (n == 0) return null;
            if (n == known.size() + 1) known.add(s().intern());
            return known.get(n - 1);
        }
        void done() throws IOException { if (n() != END) throw new IOException("cut off"); }
        @Override public void close() throws IOException { i.close(); }
    }
}
