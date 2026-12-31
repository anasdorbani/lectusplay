package dev.couch.browser;

import android.graphics.Bitmap;

/** What the dots of a picture say about it. The phone and computer app decides the same way (apps/lectusplay/lib/pixels.dart). */
final class Pixels {
    private Pixels() { }

    /**
     * Whether a drawn name can stand on the black page: its ground is see-through, and it is not itself dark.
     * Of the dots along its four edges at least a quarter must be see-through, and all dots that are there must be a quarter bright on average.
     */
    static boolean stands(Bitmap b) {
        int w = b == null ? 0 : b.getWidth(), h = b == null ? 0 : b.getHeight();
        if (w < 2 || h < 2 || !b.hasAlpha()) return false;
        if (w > 240) { h = Math.max(2, h * 240 / w); w = 240; b = Bitmap.createScaledBitmap(b, w, h, true); }
        int[] p = new int[w * h];
        b.getPixels(p, 0, w, 0, 0, w, h);
        return stands(p, w, h);
    }
    static boolean stands(int[] p, int w, int h) {
        int clear = 0, edge = 0;
        double there = 0, light = 0;
        for (int y = 0; y < h; y++) for (int x = 0; x < w; x++) {
            int c = p[y * w + x], a = c >>> 24;
            if (x == 0 || y == 0 || x == w - 1 || y == h - 1) { edge++; if (a < 26) clear++; }
            if (a < 26) continue;
            there += a;
            light += a * bright(c);
        }
        return clear * 4 >= edge && there > 0 && light / there >= 0.25;
    }
    private static double bright(int c) { return ((c >> 16 & 255) * 0.299 + (c >> 8 & 255) * 0.587 + (c & 255) * 0.114) / 255; }

    /**
     * How much of the width a black bar takes at the left, and the same at the right, of an old picture that somebody made wide: 0 for none.
     * Both sides must be black from top to bottom, about as wide as each other, between 4 and 30 of 100, with something between them.
     */
    static float bars(Bitmap b) {
        int w = b.getWidth(), h = b.getHeight(), l = 0, r = 0;
        if (w < 25 || h < 2) return 0;
        int[] line = new int[h];
        while (l < w / 2 && black(b, l, line)) l++;
        if (l * 25 < w) return 0;
        while (r < w / 2 && black(b, w - 1 - r, line)) r++;
        float wide = Math.max(l, r) / (float) w;
        return r * 25 < w || wide > 0.3f || Math.abs(l - r) / (float) w > 0.03f ? 0 : wide;
    }
    private static boolean black(Bitmap b, int x, int[] line) {
        int h = line.length, step = Math.max(1, h / 60);
        b.getPixels(line, 0, 1, x, 0, 1, h);
        for (int y = 0; y < h; y += step) if (bright(line[y]) > 0.07) return false;
        return true;
    }
    /** The picture without such bars, or itself. */
    static Bitmap trim(Bitmap b) {
        int cut = b == null ? 0 : (int) Math.ceil(bars(b) * b.getWidth());
        return cut == 0 ? b : Bitmap.createBitmap(b, cut, 0, b.getWidth() - 2 * cut, b.getHeight());
    }
}
