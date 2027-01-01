package dev.couch.browser;

import android.annotation.SuppressLint;
import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.BitmapShader;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.RectF;
import android.graphics.Shader;
import android.util.LruCache;
import android.view.View;

import androidx.core.graphics.PathParser;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/**
 * The characters people choose from, each painted in the colour of whoever chose it. Drawn from design/brand/faces.json, which is
 * copied to the assets: which characters and colours there are, and their order, stand only there. Every device has the same ones.
 */
final class Faces {
    /** A layer's colour is a colour, or the number of a tone of the person's colour, which no real colour is as small as. */
    private static final class One { int[] colours; Path[] paths; }
    private static final Map<String, One> all = new HashMap<>();
    private static final Map<String, int[]> tones = new HashMap<>();
    private static List<String> names, colours;
    private static Context app;
    private static final LruCache<String, Bitmap> drawn = new LruCache<String, Bitmap>(6 << 20) { @Override protected int sizeOf(String k, Bitmap b) { return b.getByteCount(); } };

    private Faces() { }

    static void start(Context c) { app = c; }

    /** In the order in which they are offered. */
    static synchronized List<String> names() { read(); return names; }
    static synchronized List<String> colours() { read(); return colours; }

    /** For somebody who never chose one. Any number will do: after the first, people have large random ones. */
    static String of(int who) { return at(names(), who); }
    static String colour(int who) { return at(colours(), who); }
    private static String at(List<String> l, int who) { return l.get(Math.floorMod(who, l.size())); }

    /** What to show for what is stored: a name this version does not know, maybe from a newer one, counts as none. */
    static String known(List<String> of, String name, int who) { return of.contains(name) ? name : at(of, who); }

    /** What to store: a newer version's choice stays, as long as nobody made another one here. */
    static String keep(List<String> of, String was, String now, int who) { return !was.isEmpty() && !of.contains(was) && at(of, who).equals(now) ? was : known(of, now, who); }

    /** The first one that nobody has yet. */
    static String free(List<String> of, List<String> taken) {
        for (String n : of) if (!taken.contains(n)) return n;
        return of.get(0);
    }

    /** Versions before the pictures showed a person as a colour. It is still stored for them. */
    static int tone(Context c, String name) { return ground(colour(Math.max(0, names().indexOf(name)))); }
    /** The colour itself, as a circle has it. */
    static synchronized int ground(String colour) { read(); return tones(colour)[0]; }
    private static int[] tones(String colour) { int[] t = tones.get(colour); return t != null ? t : tones.get(colours.get(0)); }

    private static void read() {
        if (names != null) return;
        try (InputStream in = app.getAssets().open("faces.json")) {
            java.io.ByteArrayOutputStream o = new java.io.ByteArrayOutputStream();
            byte[] b = new byte[8192];
            for (int n; (n = in.read(b)) > 0; ) o.write(b, 0, n);
            JSONObject f = new JSONObject(new String(o.toByteArray(), StandardCharsets.UTF_8));
            List<String> c = new ArrayList<>(), order = new ArrayList<>();
            for (int i = 0; i < f.getJSONArray("colors").length(); i++) {
                JSONObject x = f.getJSONArray("colors").getJSONObject(i);
                int[] t = new int[x.getJSONArray("tones").length()];
                for (int k = 0; k < t.length; k++) t[k] = Color.parseColor(x.getJSONArray("tones").getString(k));
                c.add(x.getString("name"));
                tones.put(c.get(i), t);
            }
            for (int i = 0; i < f.getJSONArray("faces").length(); i++) {
                JSONArray l = f.getJSONArray("faces").getJSONObject(i).getJSONArray("layers");
                One x = new One();
                x.colours = new int[l.length()];
                x.paths = new Path[l.length()];
                for (int k = 0; k < l.length(); k++) {
                    Object is = l.getJSONArray(k).get(0);
                    x.colours[k] = is instanceof Number ? ((Number) is).intValue() : Color.parseColor(is.toString());
                    x.paths[k] = PathParser.createPathFromPathData(l.getJSONArray(k).getString(1));
                }
                order.add(f.getJSONArray("faces").getJSONObject(i).getString("name"));
                all.put(order.get(i), x);
            }
            colours = c;
            names = order;
        } catch (IOException | JSONException e) { throw new IllegalStateException(e); }
    }

    /** The picture as a circle, that many pixels wide; without a name only the colour. From any thread. */
    static Bitmap get(String name, String colour, int size) {
        String k = name + "/" + colour + "/" + size;
        Bitmap b = drawn.get(k);
        if (b != null) return b;
        One x;
        int[] t;
        synchronized (Faces.class) { read(); x = all.get(name); t = tones(colour); }
        Bitmap flat = Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888);
        Canvas on = new Canvas(flat);
        on.scale(size / 100f, size / 100f);
        on.drawColor(t[0]);
        Paint p = new Paint(Paint.ANTI_ALIAS_FLAG);
        for (int i = 0; x != null && i < x.paths.length; i++) { int c = x.colours[i]; p.setColor(c >= 0 && c < t.length ? t[c] : c); on.drawPath(x.paths[i], p); }
        b = Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888);
        p.setColor(0xFF000000);
        p.setShader(new BitmapShader(flat, Shader.TileMode.CLAMP, Shader.TileMode.CLAMP));      // smooth along the edge, which a clip is not
        new Canvas(b).drawCircle(size / 2f, size / 2f, size / 2f, p);
        drawn.put(k, b);
        return b;
    }

    /** Any picture as a circle on a colour: cut to fill it, or whole inside it as the logos of channels are. */
    static Bitmap circle(Bitmap of, int size, int ground, boolean fill) {
        Bitmap b = Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888), flat = Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888);
        Paint p = new Paint(Paint.ANTI_ALIAS_FLAG | Paint.FILTER_BITMAP_FLAG);
        float w = of.getWidth(), h = of.getHeight(), s = fill ? size / Math.min(w, h) : size / Math.max(w, h), x = (size - w * s) / 2, y = (size - h * s) / 2;
        Canvas on = new Canvas(flat);
        on.drawColor(ground);
        on.drawBitmap(of, null, new android.graphics.RectF(x, y, x + w * s, y + h * s), p);
        p.setShader(new BitmapShader(flat, Shader.TileMode.CLAMP, Shader.TileMode.CLAMP));
        new Canvas(b).drawCircle(size / 2f, size / 2f, size / 2f, p);
        return b;
    }

    /** After the page with all of them. */
    static void trim() { drawn.trimToSize(1 << 20); }

    /** One picture on a page, or without a name one colour. The ring lies around it, with a black gap, so that it shows on every colour. */
    @SuppressLint("ViewConstructor")
    static final class Face extends View {
        private final Paint paint = new Paint(Paint.FILTER_BITMAP_FLAG), line = new Paint(Paint.ANTI_ALIAS_FLAG);
        private final RectF box = new RectF();
        String name, colour;
        private int gap, wide;

        Face(Context c, String name, String colour) { super(c); this.name = name; this.colour = colour; line.setStyle(Paint.Style.STROKE); }

        void show(String name, String colour) { if (name.equals(this.name) && colour.equals(this.colour)) return; this.name = name; this.colour = colour; invalidate(); }
        /** In pixels; 0 is none. */
        void ring(int gap, int wide) { if (this.gap == gap && this.wide == wide) return; this.gap = gap; this.wide = wide; invalidate(); }

        @Override public boolean hasOverlappingRendering() { return wide != 0; }

        @Override protected void onDraw(Canvas c) {
            int w = getWidth();
            if (w == 0) return;
            box.set(0, 0, w, w);
            c.drawBitmap(get(name, colour, w), null, box, paint);
            if (wide == 0) return;
            line.setColor(0xFF000000);
            line.setStrokeWidth(gap + 1);
            c.drawCircle(w / 2f, w / 2f, (w + gap) / 2f, line);
            line.setColor(0xFFFFFFFF);
            line.setStrokeWidth(wide);
            c.drawCircle(w / 2f, w / 2f, (w + wide) / 2f + gap, line);
        }
    }
}
