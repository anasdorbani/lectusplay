package dev.couch.browser;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.os.Handler;
import android.os.Looper;
import android.util.LruCache;
import android.widget.ImageView;

import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.util.Arrays;
import java.util.Map;
import java.util.concurrent.LinkedBlockingDeque;
import java.util.concurrent.ThreadPoolExecutor;
import java.util.concurrent.TimeUnit;

/** Posters and channel marks: small in memory, kept on disk, newest request first. */
final class Pics {
    interface Got { void on(Bitmap b); /** There is none, or it did not come. */ default void none() { } }

    private static final long DISK = 90L << 20;
    private final File dir;
    private final Handler main = new Handler(Looper.getMainLooper());
    private final LruCache<String, Bitmap> memory = new LruCache<String, Bitmap>(28 << 20) {
        @Override protected int sizeOf(String k, Bitmap b) { return b.getByteCount(); }
    };
    /** Pictures that did not come, and until when not to ask again: long when there is none, short when the network was away. */
    private final Map<String, Long> bad = new java.util.concurrent.ConcurrentHashMap<>();
    private boolean bad(String url) { Long until = bad.get(url); return until != null && until > android.os.SystemClock.elapsedRealtime(); }
    private void bad(String url, boolean gone) { bad.put(url, android.os.SystemClock.elapsedRealtime() + (gone ? 6 * 3600000L : 20000)); }
    /** Another network may reach what this one did not. */
    void forgive() { bad.clear(); tries.clear(); }

    /** How often a picture of LectusPlay Home was not there yet: it fetches them from outside when they are asked for, and says 404 until it has them (docs/library.md). */
    private final Map<String, Integer> tries = new java.util.concurrent.ConcurrentHashMap<>();
    private static final int TRIES = 5;
    private static boolean home(String url) { return url.contains("/media/Items/") && url.contains("/Images/"); }
    /** Asked again after 4 seconds, then 8, 16 and so on; then only when the title is shown again after half an hour. */
    private synchronized void later(String url) {
        if (bad(url)) return;                                       // two places asked at once: that is one try
        Integer had = tries.get(url);
        int n = had == null ? 1 : had + 1;
        tries.put(url, n);
        bad.put(url, android.os.SystemClock.elapsedRealtime() + (n <= TRIES ? 4000L << n - 1 : 30 * 60000L));
    }
    /** Does it when the picture may be there, if it can still come and the view still wants it. */
    private void again(android.view.View v, String url, Runnable r) {
        Integer n = url == null ? null : tries.get(url);
        if (url != null && n == null && !bad(url) && file(url).exists()) { main.post(() -> { if (url.equals(v.getTag(R.id.picture))) r.run(); }); return; }      // somebody else asked at the same time, and got it
        Long until = n == null || n > TRIES ? null : bad.get(url);
        if (until != null) main.postDelayed(() -> { if (url.equals(v.getTag(R.id.picture))) r.run(); }, Math.max(0, until - android.os.SystemClock.elapsedRealtime()) + 50);
    }

    /** `slowly`: for what was not there before, since Home lets each of them wait for some seconds. The others go past them. */
    private final ThreadPoolExecutor pool, calm, slowly;
    private ThreadPoolExecutor line(String url) { return file(url).exists() ? pool : slow(url) ? calm : tries.containsKey(url) ? slowly : pool; }
    private long last;
    private volatile int fetched;

    Pics(Context c) {
        dir = new File(c.getCacheDir(), "pics");
        dir.mkdirs();
        pool = new ThreadPoolExecutor(4, 4, 10, TimeUnit.SECONDS, new LinkedBlockingDeque<Runnable>() {
            @Override public boolean offer(Runnable r) { return super.offerFirst(r); }      // what is on screen now matters most
        });
        // Wikipedia’s picture server refuses bursts, so its pictures come one after the other.
        calm = new ThreadPoolExecutor(1, 1, 10, TimeUnit.SECONDS, new LinkedBlockingDeque<Runnable>() {
            @Override public boolean offer(Runnable r) { return super.offerFirst(r); }
        });
        slowly = new ThreadPoolExecutor(2, 2, 10, TimeUnit.SECONDS, new LinkedBlockingDeque<>());
        slowly.setRejectedExecutionHandler(new ThreadPoolExecutor.DiscardPolicy());
        slowly.allowCoreThreadTimeOut(true);
        // A picture asked for after the screen has closed is simply not fetched.
        pool.setRejectedExecutionHandler(new ThreadPoolExecutor.DiscardPolicy());
        calm.setRejectedExecutionHandler(new ThreadPoolExecutor.DiscardPolicy());
        calm.allowCoreThreadTimeOut(true);
        pool.allowCoreThreadTimeOut(true);
        java.util.concurrent.ThreadFactory low = r -> new Thread(() -> { android.os.Process.setThreadPriority(4); r.run(); }, "pics");      // after the thread that draws
        pool.setThreadFactory(low);
        calm.setThreadFactory(low);
        slowly.setThreadFactory(low);
        pool.execute(this::tidy);
    }

    /** Puts a picture in a view, unless the view has moved on to something else by then. */
    void into(ImageView v, String url, int width, Got also) { into(v, url, width, false, also); }
    /** The same without black bars at the sides, which old series have in their pictures. */
    void still(ImageView v, String url, int width, Got also) { into(v, url, width, true, also); }
    private void into(ImageView v, String url, int width, boolean trim, Got also) {
        v.setTag(R.id.picture, url);
        v.setImageBitmap(null);
        v.animate().cancel();
        v.setAlpha(1f);
        if (url == null || !url.startsWith("http") || bad(url)) { if (also != null) also.none(); again(v, url, () -> into(v, url, width, trim, also)); return; }
        String key = url + "@" + (width > 400 ? 2 : 1) + (trim ? "t" : "");
        Bitmap b = memory.get(key);
        if (b != null) { v.setImageBitmap(b); if (also != null) also.on(b); return; }
        line(url).execute(() -> {
            if (!url.equals(v.getTag(R.id.picture))) return;
            Bitmap all = read(url, width), got = all == null || !trim ? all : Pixels.trim(all);
            if (got == null) { main.post(() -> { if (!url.equals(v.getTag(R.id.picture))) return; if (also != null) also.none(); again(v, url, () -> into(v, url, width, trim, also)); }); return; }
            memory.put(key, got);
            got.prepareToDraw();                                    // to the graphics chip now, not in the frame that first shows it
            hand(() -> {
                if (!url.equals(v.getTag(R.id.picture))) return;
                v.setImageBitmap(got);
                v.setAlpha(0f);
                v.animate().alpha(1).setDuration(200).start();
                if (also != null) also.on(got);
            });
        });
    }

    /** Ready pictures wait here for a frame of their own: a page that opens with thirty at once would stand still for a moment. */
    private final java.util.ArrayDeque<Runnable> ready = new java.util.ArrayDeque<>();
    private void hand(Runnable r) { main.post(() -> { ready.add(r); if (ready.size() == 1) main.post(next); }); }
    private final Runnable next = this::next;
    private void next() {
        Runnable r = ready.poll();
        if (r != null) r.run();
        if (!ready.isEmpty()) main.postDelayed(next, 16);
    }

    /** The last few large pictures; the newest is what the page behind a player or panel still shows. */
    private final LruCache<String, Backdrop.Art> large = new LruCache<>(4);
    interface Large { void on(Backdrop.Art a, boolean atOnce); }

    /** A picture for the background of a page, made ready off the main thread. Asked for again by url, the last request wins. */
    void behind(Backdrop v, String url, Large then) {
        v.setTag(R.id.picture, url);
        if (url == null || !url.startsWith("http") || bad(url)) { then.on(null, false); again(v, url, () -> behind(v, url, then)); return; }
        Backdrop.Art had = large.get(url);
        if (had != null) { then.on(had, true); return; }
        line(url).execute(() -> {
            if (!url.equals(v.getTag(R.id.picture))) return;
            Backdrop.Art a = null;
            Bitmap b = read(url, 1280, true);
            try {
                if (b != null) {
                    boolean tall = b.getHeight() > b.getWidth() * 0.8f;
                    if (!tall) { Bitmap n = Pixels.trim(b); if (n != b) b.recycle(); b = n; }
                    if (b.getWidth() > 1280) { Bitmap n = Bitmap.createScaledBitmap(b, 1280, 1280 * b.getHeight() / b.getWidth(), true); b.recycle(); b = n; }
                    int tone = Brands.colour(b, "");
                    Bitmap light = Backdrop.light(b, tall);
                    // In the graphics chip's own memory: nothing to copy while the page moves, and nothing on the app's heap.
                    Bitmap hard = android.os.Build.VERSION.SDK_INT >= 26 ? b.copy(Bitmap.Config.HARDWARE, false) : null;
                    if (hard != null) b.recycle();
                    a = new Backdrop.Art(hard != null ? hard : b, light, tall, tone);
                }
            } catch (RuntimeException | OutOfMemoryError e) { Tv.log("large picture", null); }
            if (a != null) large.put(url, a);
            final Backdrop.Art got = a;
            main.post(() -> { if (!url.equals(v.getTag(R.id.picture))) return; then.on(got, false); if (got == null) again(v, url, () -> behind(v, url, then)); });
        });
    }

    /** Brings a picture onto the disk before it is needed. */
    void ahead(String url) { if (url.startsWith("http") && !bad(url) && !file(url).exists()) line(url).execute(() -> { try { fetch(url); } catch (IOException | RuntimeException e) { if (notYet(url, e)) later(url); Tv.log("ahead", null); } }); }
    private static boolean notYet(String url, Throwable e) { return home(url) && e instanceof Http.Refused && ((Http.Refused) e).code == 404; }

    private File file(String url) { return new File(dir, Integer.toHexString(url.hashCode()) + Integer.toHexString((url + "x").hashCode())); }

    /** The picture's file, downloaded if need be. */
    private File fetch(String url) throws IOException {
        File f = file(url);
        if (f.exists()) return f;
        File t = new File(dir, f.getName() + "." + Thread.currentThread().getId());
        // Straight to the disk: some services send posters of several megabytes, and four come at once.
        try (InputStream in = slow(url) ? new java.io.ByteArrayInputStream(calmly(url)) : Http.open(url, 15000); FileOutputStream o = new FileOutputStream(t)) {
            byte[] b = new byte[16384];
            long all = 0;
            for (int n; (n = in.read(b)) > 0; o.write(b, 0, n)) if ((all += n) > 10 << 20) throw new IOException("too large");
        } catch (IOException | RuntimeException e) { t.delete(); throw e; }
        if (!t.renameTo(f)) t.delete();
        tries.remove(url);
        bad.remove(url);
        if (++fetched % 400 == 0) tidy();                      // the app may stay open for weeks
        return f;
    }

    /** Small enough for a phone, or null. Not on the screen's thread. */
    @SuppressWarnings("deprecation") byte[] bytes(String url, int width) {
        Bitmap b = read(url, width);
        if (b == null) return null;
        java.io.ByteArrayOutputStream o = new java.io.ByteArrayOutputStream();
        b.compress(Bitmap.CompressFormat.WEBP, 82, o);
        b.recycle();
        return o.toByteArray();
    }

    /** Read here and now, for what needs no place in the memory of posters. Not on the screen's thread. */
    Bitmap now(String url, int most) { return bad(url) ? null : read(url, most); }

    private Bitmap read(String url, int width) { return read(url, width, false); }

    private Bitmap read(String url, int most, boolean fine) {
        try {
            File f = fetch(url);
            f.setLastModified(System.currentTimeMillis());
            BitmapFactory.Options o = new BitmapFactory.Options();
            o.inJustDecodeBounds = true;
            BitmapFactory.decodeFile(f.getPath(), o);
            if (o.outWidth <= 0) { f.delete(); bad(url, true); return null; }
            o.inJustDecodeBounds = false;
            // A poster is shown a quarter as wide as the screen at most, however large its file is.
            int width = fine && o.outHeight > o.outWidth * 0.8f ? 360 : most;
            o.inSampleSize = 1;
            while (o.outWidth / (o.inSampleSize * 2) >= width) o.inSampleSize *= 2;
            if (!fine && !"image/png".equals(o.outMimeType) && !"image/webp".equals(o.outMimeType)) o.inPreferredConfig = Bitmap.Config.RGB_565;
            Bitmap b = BitmapFactory.decodeFile(f.getPath(), o);
            if (b == null) bad(url, true);
            return b;
        } catch (IOException | RuntimeException | OutOfMemoryError e) {
            if (notYet(url, e)) later(url);
            else bad(url, e instanceof Http.Refused && ((Http.Refused) e).code < 500 && ((Http.Refused) e).code != 429);
            Tv.log("picture " + url, e instanceof Exception ? (Exception) e : null);
            return null;
        }
    }

    private static boolean slow(String url) { return url.contains("wikimedia.org/"); }

    private byte[] calmly(String url) throws IOException {
        for (int i = 0; ; i++) {
            try {
                Thread.sleep(Math.max(0, last + 60 - System.currentTimeMillis()));
                last = System.currentTimeMillis();
                return Http.modern(url, 6 << 20);
            } catch (Http.Refused e) {
                Tv.log("asked to wait: " + e.code + " " + url, null);
                if (e.code != 429 || i == 4) throw e;
                try { Thread.sleep(1200 << i); } catch (InterruptedException x) { throw new IOException(x); }
            } catch (InterruptedException e) { throw new IOException(e); }
        }
    }

    private void tidy() {
        File[] l = dir.listFiles();
        if (l == null) return;
        long n = 0;
        for (File f : l) n += f.length();
        if (n < DISK) return;
        final java.util.HashMap<File, Long> age = new java.util.HashMap<>();
        for (File f : l) age.put(f, f.lastModified());
        Arrays.sort(l, (a, b) -> Long.compare(age.get(a), age.get(b)));
        for (File f : l) { if (n < DISK / 2) break; n -= f.length(); f.delete(); }
    }

    void trim() { memory.evictAll(); large.evictAll(); }
    void close() { pool.shutdownNow(); calm.shutdownNow(); slowly.shutdownNow(); }
}
