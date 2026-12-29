package dev.couch.browser;

import android.content.Context;
import android.content.SharedPreferences;
import android.graphics.Bitmap;
import android.graphics.Color;
import android.graphics.drawable.GradientDrawable;

/**
 * What stands behind a channel's logo: the logo's own main colour, as dark or as light as it takes for the logo to stand out.
 * Measured once from the small picture and kept with its address, so that the next time it is there before the logo.
 */
final class Logo {
    /** How many are kept; then it begins anew. */
    private static final int MOST = 5000, SIDE = 40;
    private final SharedPreferences kept;
    private int many = -1;

    Logo(Context c) { kept = c.getSharedPreferences("logos", Context.MODE_PRIVATE); }

    private static String key(String url) { return Integer.toHexString(url.hashCode()) + Integer.toHexString((url + "x").hashCode()); }

    /** The colour from last time, or 0. */
    int known(String url) { return url == null ? 0 : kept.getInt(key(url), 0); }
    /** The colour from last time, or one made from the name. */
    int of(String name, String url) { int c = known(url); return c != 0 ? c : Ui.toneOf(name); }

    /** The colour of a logo that just came: at once when it is known, else measured away from the screen's thread. */
    void ask(Tv tv, String name, String url, Bitmap b, java.util.function.IntConsumer then) {
        int c = known(url);
        if (c != 0) then.accept(c); else tv.ask(() -> learn(name, url, b), (n, why) -> { if (n != null) then.accept(n); });
    }

    /** Measures the logo, unless that was done before. */
    synchronized int learn(String name, String url, Bitmap b) {
        int c = known(url);
        if (c != 0 || url == null || b == null) return c != 0 ? c : Ui.toneOf(name);
        c = ground(b, Ui.toneOf(name));
        SharedPreferences.Editor e = kept.edit();
        if (many < 0) many = kept.getAll().size();
        if (++many > MOST) { e.clear(); many = 0; }
        e.putInt(key(url), c).apply();
        return c;
    }

    // ---------------------------------------------------------------- measuring

    /** Marks a picture that brings its own plain ground along: the card goes on in it. */
    private static final int PLAIN = 0xFE;
    static boolean plain(int c) { return Color.alpha(c) == PLAIN; }

    /** `own` is the channel's colour, for a logo without any. */
    static int ground(Bitmap b, int own) {
        Bitmap s = Bitmap.createScaledBitmap(b, SIDE, SIDE, true);
        int[] p = new int[SIDE * SIDE];
        s.getPixels(p, 0, SIDE, 0, 0, SIDE, SIDE);
        if (s != b) s.recycle();
        int edge = edge(p);
        if (edge != 0) return Ui.alpha(edge, PLAIN);
        float[] weight = new float[24], hsv = new float[3];
        float[][] sum = new float[24][3];
        double[] light = new double[p.length];
        int solid = 0, dim = 0;
        for (int x : p) {
            if (Color.alpha(x) < 160) continue;
            light[solid++] = light(x);
            if (light(x) < 0.08) dim++;
            Color.colorToHSV(x, hsv);
            if (hsv[1] < 0.3f || hsv[2] < 0.2f) continue;            // white, black and grey say nothing
            int h = (int) (hsv[0] / 15) % 24;
            float w = hsv[1] * hsv[2];
            weight[h] += w;
            sum[h][0] += Color.red(x) * w; sum[h][1] += Color.green(x) * w; sum[h][2] += Color.blue(x) * w;
        }
        int top = 0;
        for (int i = 1; i < 24; i++) if (weight[i] > weight[top]) top = i;
        boolean colourful = solid > 0 && weight[top] > solid * 0.03f;
        int main = colourful ? Color.rgb(Math.round(sum[top][0] / weight[top]), Math.round(sum[top][1] / weight[top]), Math.round(sum[top][2] / weight[top])) : own;
        // The brightest tone of it on which nearly all of the logo can be seen, and white words too; else the darkest one, or a light one for a dark logo.
        Color.colorToHSV(main, hsv);
        hsv[1] = Math.min(0.92f, hsv[1] * 1.1f);
        double best = -1;
        int dark = main;
        for (hsv[2] = 0.74f; hsv[2] > 0.17f; hsv[2] -= 0.04f) {
            int c = Color.HSVToColor(hsv);
            if (apart(1, light(c)) < 4) continue;
            double n = seen(light, solid, c);
            if (n > best + 0.02) { best = n; dark = c; }
            if (n >= 0.9) break;
        }
        int pale = Ui.mix(main, Color.WHITE, 0.86f);
        if (!colourful && dim > solid * 0.6f) return pale;           // black on nothing
        return best >= 0.6 || best >= seen(light, solid, pale) ? dark : pale;
    }

    /** The one colour all around the picture, or 0. */
    private static int edge(int[] p) {
        long r = 0, g = 0, b = 0;
        int n = 0;
        for (int i = 0; i < p.length; i++) if (rim(i)) { if (Color.alpha(p[i]) < 250) return 0; r += Color.red(p[i]); g += Color.green(p[i]); b += Color.blue(p[i]); n++; }
        int c = Color.rgb((int) (r / n), (int) (g / n), (int) (b / n)), off = 0;
        for (int i = 0; i < p.length; i++) if (rim(i) && Math.max(Math.abs(Color.red(p[i]) - Color.red(c)), Math.max(Math.abs(Color.green(p[i]) - Color.green(c)), Math.abs(Color.blue(p[i]) - Color.blue(c)))) > 22) off++;
        return off > n / 20 ? 0 : c;
    }
    private static boolean rim(int i) { int x = i % SIDE, y = i / SIDE; return x == 0 || y == 0 || x == SIDE - 1 || y == SIDE - 1; }

    private static double seen(double[] light, int n, int ground) {
        double g = light(ground);
        int k = 0;
        for (int i = 0; i < n; i++) if (apart(light[i], g) >= 1.9) k++;
        return n == 0 ? 1 : k / (double) n;
    }
    private static final double[] LIN = new double[256];
    static { for (int i = 0; i < 256; i++) LIN[i] = Math.pow(i / 255.0, 2.2); }
    private static double light(int c) { return 0.2126 * LIN[Color.red(c)] + 0.7152 * LIN[Color.green(c)] + 0.0722 * LIN[Color.blue(c)]; }
    /** From 1, the same, to 21, black and white. */
    static double apart(double a, double b) { return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05); }
    static double apart(int a, int b) { return apart(light(a), light(b)); }

    // ---------------------------------------------------------------- drawing

    static boolean pale(int c) { return light(c) > 0.4; }
    /** Words on it: white, or a dark tone of the same colour. */
    static int words(int c) { return pale(c) ? Ui.mix(c, Ui.INK, 0.86f) : Ui.TEXT; }

    /** For a wide card: the light comes from the upper left. */
    static GradientDrawable card(Ui ui, int c, int width, int radius) {
        int solid = Ui.alpha(c, 0xFF);
        GradientDrawable g = new GradientDrawable();
        if (plain(c)) {
            // The upper part is the picture's own colour, so that the picture has no edge.
            g.setOrientation(GradientDrawable.Orientation.TOP_BOTTOM);
            int low = pale(c) ? Ui.mix(solid, Ui.INK, 0.12f) : light(c) < 0.02 ? Ui.RAISED : Ui.mix(solid, Ui.INK, 0.45f);
            g.setColors(new int[]{solid, solid, solid, solid, Ui.mix(solid, low, 0.5f), low});
        } else {
            g.setGradientType(GradientDrawable.RADIAL_GRADIENT);
            g.setGradientCenter(0.18f, 0);
            g.setGradientRadius(ui.px(width) * 0.96f);
            g.setColors(new int[]{solid, Ui.mix(solid, Ui.INK, pale(c) ? 0.2f : 0.6f)});
        }
        g.setCornerRadius(ui.px(radius));
        return g;
    }

    /** For a small square mark. */
    static GradientDrawable tile(Ui ui, int c, int radius) {
        int solid = Ui.alpha(c, 0xFF);
        GradientDrawable g = new GradientDrawable(GradientDrawable.Orientation.TL_BR, new int[]{solid, plain(c) ? solid : Ui.mix(solid, Ui.INK, pale(c) ? 0.12f : 0.3f)});
        g.setCornerRadius(ui.px(radius));
        return g;
    }
}
