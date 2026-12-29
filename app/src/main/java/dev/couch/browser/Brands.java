package dev.couch.browser;

import android.content.Context;
import android.content.SharedPreferences;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.Color;
import android.net.Uri;
import android.os.Build;
import android.os.Handler;
import android.os.Looper;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** Each site's own icon, colour, name and cover picture, read from the site and kept on the device. */
final class Brands {
    /** Run inside a loaded page: works for sites that build their page with scripts. */
    static final String READ_PAGE = "(()=>{const q=s=>(document.querySelector(s)||{}).content||'';return JSON.stringify({h:location.href,"
            + "i:[...document.querySelectorAll('link[rel~=icon],link[rel^=apple-touch-icon]')].map(l=>[l.href,l.getAttribute('sizes')||'',l.rel]),"
            + "t:q('meta[name=theme-color]'),m:q('meta[property=\"og:image\"]'),"
            + "n:q('meta[property=\"og:site_name\"]')||q('meta[name=application-name]')})})()";
    private static final long FRESH = 7 * 86400000L;
    private static final int NEUTRAL = 0xFF4A5060;

    private final SharedPreferences prefs;
    private final File dir;
    private final Handler main = new Handler(Looper.getMainLooper());
    private final ExecutorService net = Executors.newFixedThreadPool(3);
    private final Map<String, Bitmap> icons = new HashMap<>();
    private final List<String> busy = new ArrayList<>();

    Brands(Context c) {
        prefs = c.getSharedPreferences("brands", Context.MODE_PRIVATE);
        dir = new File(c.getFilesDir(), "brands");
        dir.mkdirs();
    }

    int tone(String url) { return prefs.getInt("tone:" + Store.host(url), Ui.tone(url)); }

    String name(String url) { return prefs.getString("name:" + Store.host(url), ""); }

    Bitmap icon(String url) {
        String h = Store.host(url);
        Bitmap b = icons.get(h);
        if (b == null && prefs.contains("tone:" + h)) {
            b = BitmapFactory.decodeFile(file(h, "icon").getPath());
            if (b != null) icons.put(h, b);
        }
        return b;
    }

    /** The picture the site offers for link previews. Call off the main thread. */
    Bitmap cover(String url) {
        File f = file(Store.host(url), "cover");
        return f.exists() ? BitmapFactory.decodeFile(f.getPath()) : null;
    }

    private File file(String host, String kind) { return new File(dir, host.replaceAll("[^A-Za-z0-9.-]", "_") + "." + kind); }

    private boolean start(String host) {
        if (Build.FINGERPRINT.contains("robolectric") || net.isShutdown() || busy.contains(host)
                || System.currentTimeMillis() - prefs.getLong("at:" + host, 0) < FRESH) return false;
        busy.add(host);
        return true;
    }

    /** Reads the site's home page in the background. {@code changed} runs on the main thread if something new was found. */
    void fetch(String url, Runnable changed) {
        String host = Store.host(url);
        if (!start(host)) return;
        net.execute(() -> {
            JSONObject o = null;
            try {
                o = parse(new String(get(url, 400_000, false), StandardCharsets.UTF_8), url);
            } catch (IOException | JSONException e) {
                // Icons at the usual addresses may still work.
            }
            finishSafely(host, url, o, changed);
        });
    }

    /** Uses what {@link #READ_PAGE} returned. */
    void learn(String url, String result, Runnable changed) {
        String host = Store.host(url);
        final JSONObject o;
        try {
            o = new JSONObject(new JSONArray("[" + result + "]").getString(0));
        } catch (JSONException e) {
            return;
        }
        // The page may have changed while we asked: never give one site another's icon.
        if (!Store.host(o.optString("h")).equals(host) || !start(host)) return;
        net.execute(() -> finishSafely(host, url, o, changed));
    }

    /** Websites can send anything; a bad icon or tag must never take the app down. */
    private void finishSafely(String host, String url, JSONObject o, Runnable changed) {
        try {
            finish(host, url, o, changed);
        } catch (RuntimeException e) {
            android.util.Log.w("Couch", "Could not read the brand of " + host, e);
            main.post(() -> busy.remove(host));
        }
    }

    private void finish(String host, String url, JSONObject o, Runnable changed) {
        Bitmap icon = null;
        for (String u : iconUrls(o, url)) {
            icon = picture(u, 160);
            if (icon != null && icon.getWidth() >= 16) break;
            icon = null;
        }
        if (icon != null) save(icon, file(host, "icon"), Bitmap.CompressFormat.PNG);
        String cover = o == null ? "" : o.optString("m");
        if (!cover.isEmpty()) {
            Bitmap c = picture(resolve(url, cover), 1040);
            if (c != null && c.getWidth() >= 400) save(c, file(host, "cover"), Bitmap.CompressFormat.JPEG);
        }
        final Bitmap found = icon;
        final int tone = icon == null ? 0 : colour(icon, o == null ? "" : o.optString("t"));
        main.post(() -> {
            busy.remove(host);
            if (found == null) return;                     // try again next time
            icons.put(host, found);
            String n = o == null ? "" : o.optString("n").trim();
            prefs.edit().putInt("tone:" + host, tone).putString("name:" + host, n.length() > 30 ? "" : n)
                    .putLong("at:" + host, System.currentTimeMillis()).apply();
            changed.run();
        });
    }

    // ---- reading the page

    private static final Pattern TAG = Pattern.compile("<(link|meta)\\b([^>]*)>", Pattern.CASE_INSENSITIVE);
    private static final Pattern ATTR = Pattern.compile("([a-zA-Z:-]+)\\s*=\\s*(\"([^\"]*)\"|'([^']*)'|([^\\s\"'>]+))");

    static JSONObject parse(String html, String base) throws JSONException {
        JSONObject o = new JSONObject();
        JSONArray list = new JSONArray();
        o.put("i", list);
        Matcher m = TAG.matcher(html);
        while (m.find()) {
            Map<String, String> a = new HashMap<>();
            Matcher x = ATTR.matcher(m.group(2));
            while (x.find()) {
                String v = x.group(3) != null ? x.group(3) : x.group(4) != null ? x.group(4) : x.group(5);
                a.put(x.group(1).toLowerCase(), v.replace("&amp;", "&"));
            }
            if (m.group(1).equalsIgnoreCase("link")) {
                String rel = a.containsKey("rel") ? a.get("rel").toLowerCase() : "";
                if (a.containsKey("href") && (rel.contains("apple-touch-icon") || (" " + rel + " ").contains(" icon "))) {
                    list.put(new JSONArray().put(resolve(base, a.get("href"))).put(a.containsKey("sizes") ? a.get("sizes") : "").put(rel));
                }
                continue;
            }
            String k = a.containsKey("property") ? a.get("property") : a.get("name"), v = a.get("content");
            if (k == null || v == null) continue;
            switch (k.toLowerCase()) {
                case "theme-color": if (!o.has("t")) o.put("t", v); break;
                case "og:image": if (!o.has("m")) o.put("m", v); break;
                case "og:site_name": o.put("n", v); break;
                case "application-name": if (!o.has("n")) o.put("n", v); break;
            }
        }
        return o;
    }

    /** Best icon first: big enough to look sharp on a TV, then smaller ones, then the usual addresses. */
    static List<String> iconUrls(JSONObject o, String url) {
        List<String> out = new ArrayList<>();
        List<Integer> score = new ArrayList<>();
        JSONArray a = o == null ? null : o.optJSONArray("i");
        for (int i = 0; a != null && i < a.length(); i++) {
            JSONArray e = a.optJSONArray(i);
            String u = e.optString(0);
            if (u.isEmpty() || u.startsWith("data:") || Uri.parse(u).getPath() == null || Uri.parse(u).getPath().endsWith(".svg")) continue;
            Matcher m = Pattern.compile("(\\d+)x\\d+").matcher(e.optString(1));
            int size = e.optString(2).contains("apple") ? 180 : 32;
            while (m.find()) size = Math.max(m.start() == 0 ? 0 : size, Integer.parseInt(m.group(1)));
            int s = Math.min(size, 192), at = 0;
            while (at < score.size() && score.get(at) >= s) at++;
            out.add(at, u);
            score.add(at, s);
        }
        out.add(resolve(url, "/apple-touch-icon.png"));
        out.add(resolve(url, "/favicon.ico"));
        return out;
    }

    private static String resolve(String base, String u) {
        try {
            return new URL(new URL(base), u).toString();
        } catch (IOException e) {
            return "";
        }
    }

    private static byte[] get(String url, int max, boolean whole) throws IOException {
        if (!url.startsWith("http")) throw new IOException("not a web address");
        // Also follows a site from http to https, which Android does not do by itself.
        try (okhttp3.Response r = Http.connect(null, url, 8000, "User-Agent", "Mozilla/5.0 (Linux; Android 11) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0 Safari/537.36")) {
            if (r.code() >= 400) throw new Http.Refused(r.code(), "");
            InputStream in = r.body().byteStream();
            ByteArrayOutputStream o = new ByteArrayOutputStream();
            byte[] b = new byte[16384];
            for (int n; (n = in.read(b)) > 0; ) {
                o.write(b, 0, n);
                if (o.size() > max) {
                    if (whole) throw new IOException("too large");
                    break;
                }
            }
            return o.toByteArray();
        }
    }

    private static Bitmap picture(String url, int width) {
        try {
            byte[] b = get(url, 5_000_000, true);
            BitmapFactory.Options q = new BitmapFactory.Options();
            q.inJustDecodeBounds = true;
            BitmapFactory.decodeByteArray(b, 0, b.length, q);
            if (q.outWidth <= 0) return null;
            q.inJustDecodeBounds = false;
            q.inSampleSize = Math.max(1, Integer.highestOneBit(Math.max(1, q.outWidth / width)));
            Bitmap r = BitmapFactory.decodeByteArray(b, 0, b.length, q);
            if (r == null || r.getWidth() <= width) return r;
            return Bitmap.createScaledBitmap(r, width, Math.max(1, r.getHeight() * width / r.getWidth()), true);
        } catch (IOException e) {
            return null;
        }
    }

    private static void save(Bitmap b, File f, Bitmap.CompressFormat as) {
        try (FileOutputStream o = new FileOutputStream(f)) {
            b.compress(as, 86, o);
        } catch (IOException e) {
            f.delete();
        }
    }

    /** The icon's strongest colour; else the site's declared colour; else a quiet grey for black-and-white brands. */
    static int colour(Bitmap icon, String theme) {
        Bitmap s = Bitmap.createScaledBitmap(icon, 32, 32, true);
        float[] weight = new float[24], hsv = new float[3];
        float[][] sum = new float[24][3];
        int solid = 0;
        for (int y = 0; y < 32; y++) for (int x = 0; x < 32; x++) {
            int p = s.getPixel(x, y);
            if (Color.alpha(p) < 128) continue;
            solid++;
            Color.colorToHSV(p, hsv);
            if (hsv[1] < 0.3f || hsv[2] < 0.25f) continue;
            int h = (int) (hsv[0] / 15) % 24;
            float w = hsv[1] * hsv[2];
            weight[h] += w;
            sum[h][0] += Color.red(p) * w;
            sum[h][1] += Color.green(p) * w;
            sum[h][2] += Color.blue(p) * w;
        }
        int top = 0;
        for (int i = 1; i < 24; i++) if (weight[i] > weight[top]) top = i;
        if (weight[top] > solid * 0.04f) {
            return Color.rgb(Math.round(sum[top][0] / weight[top]), Math.round(sum[top][1] / weight[top]), Math.round(sum[top][2] / weight[top]));
        }
        try {
            if (!theme.trim().matches("#[0-9a-fA-F]{6}|[a-zA-Z]+")) return NEUTRAL;
            int t = Color.parseColor(theme.trim()) | 0xFF000000;
            Color.colorToHSV(t, hsv);
            if (hsv[1] > 0.3f && hsv[2] > 0.25f) return t;
        } catch (IllegalArgumentException ignored) {
            // Not a plain colour.
        }
        return NEUTRAL;
    }

    void close() { net.shutdownNow(); }
}
