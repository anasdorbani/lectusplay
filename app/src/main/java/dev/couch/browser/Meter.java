package dev.couch.browser;

import androidx.annotation.NonNull;

import java.io.IOException;

import okhttp3.Interceptor;
import okhttp3.Response;
import okhttp3.ResponseBody;

/** Counts what comes in for one thing being played, whichever way it is fetched. */
final class Meter implements Interceptor {
    /** Marks a request as belonging to something that is measured. */
    interface Owner { Meter meter(); }

    private static final int STEP = 500, KEPT = 240;             // two minutes, in half seconds
    private final long[] came = new long[KEPT], when = new long[KEPT];
    private long first = -1, total, best;
    /** The last answer: its code, how long the server took, who sent it, and how large the file is (0 when not said). */
    volatile int code, took;
    volatile String host = "", failed = "";
    volatile long size;

    synchronized void add(long bytes, long now) {
        long t = now / STEP;
        int i = (int) (t % KEPT);
        if (first < 0) first = now;
        if (when[i] != t) { when[i] = t; came[i] = 0; }
        came[i] += bytes;
        total += bytes;
    }

    static String megabytes(long b) { return b >= 1000000000 ? String.format(java.util.Locale.US, "%.2f GB", b / 1e9) : b >= 10000000 ? b / 1000000 + " MB" : String.format(java.util.Locale.US, "%.1f MB", b / 1e6); }

    synchronized long total() { return total; }

    /** Bits a second over the last while. The half second going on now is left out: it is not full yet. */
    synchronized long rate(int ms, long now) {
        if (first < 0) return 0;
        long t = now / STEP, n = Math.max(1, Math.min(ms / STEP, t - first / STEP)), sum = 0;
        for (long k = t - n; k < t; k++) { int i = (int) (k % KEPT); if (k >= 0 && when[i] == k) sum += came[i]; }
        long r = sum * 8000 / (n * STEP);
        if (ms <= 3000 && t - first / STEP >= 2) best = Math.max(best, r);
        return r;
    }

    synchronized long best() { return best; }
    synchronized long age(long now) { return first < 0 ? 0 : now - first; }

    /** Bits a second for each of the last seconds, oldest first. */
    synchronized float[] seconds(int n, long now) {
        float[] r = new float[n];
        long t = now / 1000 * (1000 / STEP);
        for (int s = 0; s < n; s++) for (int h = 0; h < 1000 / STEP; h++) {
            long k = t - (n - s) * (1000L / STEP) + h;
            int i = (int) (Math.max(0, k) % KEPT);
            if (k >= 0 && when[i] == k) r[s] += came[i] * 8f;
        }
        return r;
    }

    @NonNull @Override public Response intercept(@NonNull Chain chain) throws IOException {
        long t = Net.now();
        Response r;
        try { r = chain.proceed(chain.request()); }
        catch (IOException e) { failed = e.getClass().getSimpleName(); throw e; }
        took = (int) (Net.now() - t);
        code = r.code();
        host = r.request().url().host();
        failed = "";
        ResponseBody b = r.body();
        if (b == null) return r;
        String range = r.header("Content-Range");
        long all = b.contentLength();
        if (range != null) try { all = Long.parseLong(range.substring(range.indexOf('/') + 1).trim()); } catch (NumberFormatException ignored) { }
        if (code < 300 && all > 0) size = all;
        okio.Source in = new okio.ForwardingSource(b.source()) {
            @Override public long read(@NonNull okio.Buffer sink, long most) throws IOException {
                long n = super.read(sink, most);
                if (n > 0) add(n, Net.now());
                return n;
            }
        };
        return r.newBuilder().body(ResponseBody.create(okio.Okio.buffer(in), b.contentType(), b.contentLength())).build();
    }
}
