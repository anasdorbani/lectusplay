package dev.couch.browser;

import android.annotation.SuppressLint;
import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.view.View;

import java.nio.charset.StandardCharsets;

/** Makes QR codes for short links: bytes, error correction level M, versions 1 to 6 (106 bytes at most). */
final class Qr {
    private Qr() { }

    /** By version: blocks, and data and check bytes in each block. */
    private static final int[] BLOCKS = {0, 1, 1, 1, 2, 2, 4}, DATA = {0, 16, 28, 44, 32, 43, 27}, CHECK = {0, 10, 16, 26, 18, 24, 16};

    /** True is a dark module: [row][column], without the quiet zone. */
    static boolean[][] make(String text) {
        byte[] in = text.getBytes(StandardCharsets.UTF_8);
        int v = 1;
        while (v <= 6 && BLOCKS[v] * DATA[v] - 2 < in.length) v++;
        if (v > 6) throw new IllegalArgumentException("too long for a QR code");
        byte[] bits = codewords(in, v);
        int n = 17 + 4 * v;
        boolean[][] dark = new boolean[n][n], fixed = new boolean[n][n];
        frame(dark, fixed, v);
        int i = 0;
        for (int right = n - 1; right > 0; right -= 2) {
            if (right == 6) right--;                                    // the timing column is skipped
            boolean up = (n - 1 - (right < 6 ? right + 1 : right)) / 2 % 2 == 0;
            for (int k = 0; k < n; k++) for (int c = right; c > right - 2; c--) {
                int r = up ? n - 1 - k : k;
                if (fixed[r][c]) continue;
                dark[r][c] = i < bits.length * 8 && (bits[i >> 3] >> 7 - (i & 7) & 1) == 1;
                i++;
            }
        }
        int best = 0, least = Integer.MAX_VALUE;
        for (int m = 0; m < 8; m++) {
            mask(dark, fixed, m);
            format(dark, m);
            int p = penalty(dark);
            if (p < least) { least = p; best = m; }
            mask(dark, fixed, m);
        }
        mask(dark, fixed, best);
        format(dark, best);
        return dark;
    }

    private static byte[] codewords(byte[] in, int v) {
        int blocks = BLOCKS[v], each = DATA[v], check = CHECK[v], total = blocks * each;
        byte[] data = new byte[total];
        // Mode 0100, an 8 bit length, then the bytes: everything sits half a byte off.
        data[0] = (byte) (0x40 | in.length >> 4);
        data[1] = (byte) (in.length << 4);
        for (int i = 0; i < in.length; i++) { data[i + 1] |= (byte) ((in[i] & 255) >> 4); data[i + 2] = (byte) (in[i] << 4); }
        for (int i = in.length + 2, k = 0; i < total; i++, k++) data[i] = (byte) (k % 2 == 0 ? 0xEC : 0x11);
        int[] gen = new int[check];                                     // without the leading 1
        gen[check - 1] = 1;
        for (int i = 0, root = 1; i < check; i++, root = times(root, 2))
            for (int j = 0; j < check; j++) gen[j] = times(gen[j], root) ^ (j + 1 < check ? gen[j + 1] : 0);
        byte[] out = new byte[total + blocks * check];
        for (int b = 0; b < blocks; b++) {
            int[] rest = new int[check];
            for (int i = 0; i < each; i++) {
                int x = data[b * each + i] & 255, f = x ^ rest[0];
                out[i * blocks + b] = (byte) x;
                for (int j = 0; j < check; j++) rest[j] = (j + 1 < check ? rest[j + 1] : 0) ^ times(gen[j], f);
            }
            for (int j = 0; j < check; j++) out[total + j * blocks + b] = (byte) rest[j];
        }
        return out;
    }

    private static int times(int a, int b) {
        int r = 0;
        for (; b > 0; b >>= 1) { if ((b & 1) == 1) r ^= a; a <<= 1; if (a > 255) a ^= 0x11D; }
        return r;
    }

    private static void frame(boolean[][] dark, boolean[][] fixed, int v) {
        int n = dark.length;
        for (int i = 0; i < n; i++) { dark[6][i] = dark[i][6] = i % 2 == 0; fixed[6][i] = fixed[i][6] = true; }
        int[][] corners = {{3, 3}, {3, n - 4}, {n - 4, 3}};
        for (int[] c : corners) for (int y = -4; y <= 4; y++) for (int x = -4; x <= 4; x++) {
            int r = c[0] + y, k = c[1] + x, far = Math.max(Math.abs(x), Math.abs(y));
            if (r < 0 || k < 0 || r >= n || k >= n) continue;
            dark[r][k] = far != 2 && far != 4;
            fixed[r][k] = true;
        }
        if (v > 1) for (int y = -2; y <= 2; y++) for (int x = -2; x <= 2; x++) { dark[n - 7 + y][n - 7 + x] = Math.max(Math.abs(x), Math.abs(y)) != 1; fixed[n - 7 + y][n - 7 + x] = true; }
        for (int i = 0; i < 9; i++) fixed[8][i] = fixed[i][8] = true;                       // room for the format bits
        for (int i = 0; i < 8; i++) fixed[8][n - 1 - i] = fixed[n - 1 - i][8] = true;
    }

    private static void format(boolean[][] dark, int mask) {
        int rest = mask, n = dark.length;                               // level M is 00, so only the mask counts
        for (int i = 0; i < 10; i++) rest = rest << 1 ^ (rest >> 9) * 0x537;
        int bits = (mask << 10 | rest) ^ 0x5412;
        for (int i = 0; i < 15; i++) {
            boolean on = (bits >> i & 1) == 1;
            if (i < 6) dark[i][8] = on; else if (i < 8) dark[i + 1][8] = on; else if (i == 8) dark[8][7] = on; else dark[8][14 - i] = on;
            if (i < 8) dark[8][n - 1 - i] = on; else dark[n - 15 + i][8] = on;
        }
        dark[n - 8][8] = true;
    }

    static boolean flips(int mask, int r, int c) {
        switch (mask) {
            case 0: return (r + c) % 2 == 0;
            case 1: return r % 2 == 0;
            case 2: return c % 3 == 0;
            case 3: return (r + c) % 3 == 0;
            case 4: return (r / 2 + c / 3) % 2 == 0;
            case 5: return r * c % 2 + r * c % 3 == 0;
            case 6: return (r * c % 2 + r * c % 3) % 2 == 0;
            default: return ((r + c) % 2 + r * c % 3) % 2 == 0;
        }
    }

    private static void mask(boolean[][] dark, boolean[][] fixed, int m) {
        for (int r = 0; r < dark.length; r++) for (int c = 0; c < dark.length; c++) if (!fixed[r][c]) dark[r][c] ^= flips(m, r, c);
    }

    /** How hard this would be to read: long runs, blocks, false corners, and too much of one colour. */
    private static int penalty(boolean[][] d) {
        int n = d.length, p = 0, all = 0;
        for (int way = 0; way < 2; way++) for (int a = 0; a < n; a++) {
            int run = 0, seen = 0;
            for (int b = 0; b < n; b++) {
                boolean on = way == 0 ? d[a][b] : d[b][a];
                run = b > 0 && on == ((seen & 1) == 1) ? run + 1 : 1;
                if (run == 5) p += 3; else if (run > 5) p++;
                seen = (seen << 1 | (on ? 1 : 0)) & 0x7FF;
                if (b >= 10 && (seen == 0x5D0 || seen == 0x05D)) p += 40;
                if (way == 0 && on) all++;
            }
        }
        for (int r = 1; r < n; r++) for (int c = 1; c < n; c++) if (d[r][c] == d[r - 1][c] && d[r][c] == d[r][c - 1] && d[r][c] == d[r - 1][c - 1]) p += 3;
        return p + Math.abs(all * 20 - n * n * 10) / (n * n) * 10;
    }

    /** Dark on a white card, every module the same number of whole pixels, with the quiet zone readers need. */
    @SuppressLint("ViewConstructor")
    static final class Code extends View {
        private final Paint ink = new Paint();
        private boolean[][] dark;

        Code(Context c, Ui ui) { super(c); setBackground(ui.round(0xFFFFFFFF, 20)); ink.setColor(0xFF000000); setContentDescription("QR code"); }

        void show(String text) { dark = make(text); invalidate(); }

        @Override protected void onDraw(Canvas c) {
            if (dark == null) return;
            int n = dark.length, one = Math.min(getWidth(), getHeight()) / (n + 8), x = (getWidth() - n * one) / 2, y = (getHeight() - n * one) / 2;
            for (int r = 0; r < n; r++) for (int k = 0; k < n; k++) if (dark[r][k]) c.drawRect(x + k * one, y + r * one, x + (k + 1) * one, y + (r + 1) * one, ink);
        }
    }
}
