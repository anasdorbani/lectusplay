package dev.couch.browser;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.util.concurrent.TimeUnit;
import java.util.zip.GZIPInputStream;

import okhttp3.Call;
import okhttp3.ConnectionSpec;
import okhttp3.EventListener;
import okhttp3.OkHttpClient;
import okhttp3.Request;
import okhttp3.Response;

/** Small web requests. */
final class Http {
    static final class Refused extends IOException {
        final int code;
        final String body;
        /** Seconds to leave it alone, as it says itself; -1 when it does not. */
        final int rest;
        Refused(int code, String body) { this(code, body, null); }
        Refused(int code, String body, String rest) {
            super("answer " + code);
            this.code = code; this.body = body;
            this.rest = rest == null ? -1 : rest.trim().matches("\\d{1,9}") ? Integer.parseInt(rest.trim()) : 60;       // it may be a day and time
        }
    }

    static final String NAME = "LectusPlay/1.0 (Android)";
    static volatile String agent = NAME;

    /** What a playlist says its servers want to be told: by host, the User-Agent and the Referer, either may be empty. */
    static final java.util.Map<String, String[]> wanted = new java.util.concurrent.ConcurrentHashMap<>();
    static String wantedText() { StringBuilder b = new StringBuilder(); for (java.util.Map.Entry<String, String[]> e : wanted.entrySet()) b.append(e.getKey()).append('\t').append(e.getValue()[0]).append('\t').append(e.getValue()[1]).append('\n'); return b.toString(); }
    static void wantedText(String s) { if (s != null) for (String l : s.split("\n")) { String[] p = l.split("\t", -1); if (p.length == 3) wanted.put(p[0], new String[]{p[1], p[2]}); } }
    /** Only what may stand in a header. */
    private static String clean(String s) { return s == null ? "" : s.replaceAll("[^\\x20-\\x7e]", "").trim(); }
    static void want(String url, String agent, String from) {
        agent = clean(agent); from = clean(from);
        okhttp3.HttpUrl u = okhttp3.HttpUrl.parse(url);
        if (u != null && wanted.size() < 500 && !(agent.isEmpty() && from.isEmpty())) wanted.put(u.host(), new String[]{agent, from});
    }

    /** Set by the thread that loads a service: how much of the answer has come in. */
    static final ThreadLocal<Status> meter = new ThreadLocal<>();

    /** Everything open now and since when, so that it can be dropped at once from any thread. */
    private static final java.util.Map<Call, Long> live = new java.util.concurrent.ConcurrentHashMap<>();
    private static OkHttpClient client;

    private static synchronized OkHttpClient client() {
        if (client == null) client = new OkHttpClient.Builder().addInterceptor(Http::behind).addNetworkInterceptor(c -> c.proceed(Keys.sign(c.request()))).readTimeout(20, TimeUnit.SECONDS)
                .connectionSpecs(java.util.Arrays.asList(new ConnectionSpec.Builder(ConnectionSpec.COMPATIBLE_TLS).allEnabledCipherSuites().allEnabledTlsVersions().build(), ConnectionSpec.CLEARTEXT))
                .eventListener(new EventListener() {
                    @Override public void callEnd(Call c) { gone(c); }
                    // These come on the thread that asked, so the meter is the right one.
                    @Override public void connectStart(Call c, java.net.InetSocketAddress a, java.net.Proxy p) { Status s = meter.get(); if (s != null) s.connecting(); }
                    @Override public void requestHeadersEnd(Call c, Request r) { Status s = meter.get(); if (s != null) s.sent(); }
                    @Override public void callFailed(Call c, IOException e) { gone(c); }
                }).build();
        return client;
    }

    private static void gone(Call c) { live.remove(c); Status s = meter.get(); if (s != null) s.closed(c); }

    /** An address that has to be asked for right before it plays, such as a channel of a portal. Everything that reads a stream comes through here. */
    private static Response behind(okhttp3.Interceptor.Chain c) throws IOException {
        Request r = c.request();
        String url = r.url().toString();
        if (Plex.asks(url)) return Plex.answer(c);
        boolean portal = Portal.asks(url);
        Tv tv = Tv.there();
        if (!portal && !Shared.asks(url) || tv == null) return c.proceed(r);
        Status was = meter.get();
        meter.remove();                                              // the questions are not the list that is loading
        try {
            for (boolean again = false; ; again = true) {
                String to = portal ? Portal.real(tv, url) : Shared.real(tv, url);
                boolean by = portal || Portal.asks(to);
                if (!portal && by) to = Portal.real(tv, to);
                if (c.call().isCanceled()) throw new IOException("Canceled");
                Request.Builder q = r.newBuilder().url(to);
                if (by) q.header("User-Agent", Portal.AGENT);
                Response got = c.proceed(q.build());
                if (!portal || again || got.code() < 400 || !Portal.over(url)) return got;
                got.close();                                         // the link of a while ago is worth nothing any more
            }
        } catch (Refused e) {
            return new Response.Builder().request(r).protocol(okhttp3.Protocol.HTTP_1_1).code(e.code > 0 ? e.code : 502).message("no link").body(okhttp3.ResponseBody.create(e.body == null ? "" : e.body, null)).build();
        } catch (IllegalArgumentException e) { throw new IOException("not a usable address", e); }
        finally { if (was != null) meter.set(was); }
    }

    /** Wait is for the answer and for each piece of it, in ms; 0 for the usual. */
    static Call call(Request r, int wait) {
        boolean probe = r.tag() instanceof Ways.Probe;
        String asked = r.url().toString(), real = probe ? asked : Ways.real(asked);
        if (!real.equals(asked)) r = r.newBuilder().url(real).build();
        String[] w = wanted.get(r.url().host());
        if (w != null) {
            Request.Builder q = r.newBuilder();
            if (!w[0].isEmpty() && agent.equals(NAME)) q.header("User-Agent", w[0]);
            if (!w[1].isEmpty()) q.header("Referer", w[1]);
            r = q.build();
        }
        OkHttpClient.Builder b = client().newBuilder().connectTimeout(probe || Net.recent() || Ways.spare(real) ? 6 : 12, TimeUnit.SECONDS);
        b.readTimeout(Net.recent() ? 10 : 20, TimeUnit.SECONDS);
        if (wait > 0) b.readTimeout(wait, TimeUnit.MILLISECONDS).followRedirects(false);
        if (probe) b.readTimeout(8, TimeUnit.SECONDS);
        if (r.tag() instanceof Meter.Owner) b.addInterceptor(((Meter.Owner) r.tag()).meter());
        Call c = b.build().newCall(r);
        live.put(c, Net.now());
        Status s = meter.get();
        if (s != null) s.opened(c);
        return c;
    }

    /** Closes what was opened before a moment, and forgets connections kept for later: they went with the old network. */
    static void dropBefore(long before) {
        OkHttpClient old;
        synchronized (Http.class) { old = client; client = null; }
        for (java.util.Map.Entry<Call, Long> e : live.entrySet()) if (e.getValue() < before) e.getKey().cancel();
        if (old != null) new Thread(() -> old.connectionPool().evictAll()).start();
    }

    /** Closes everything this owner has open. The service counts a connection until it is closed, so this must not wait for anything. */
    static void drop(Object owner) { for (Call c : live.keySet()) if (c.request().tag() == owner) { live.remove(c); c.cancel(); } }

    /** Closes every stream but these owners', and the connections kept open for later. */
    static void dropOthers(Object a, Object b) {
        for (Call c : live.keySet()) { Object o = c.request().tag(); if (o != null && o != a && o != b) { live.remove(c); c.cancel(); } }
        OkHttpClient now;
        synchronized (Http.class) { now = client; }
        if (now != null) new Thread(() -> now.connectionPool().evictAll()).start();
    }

    static Response connect(Object owner, String url, int wait, String... headers) throws IOException {
        for (int hop = 0; hop < 6; hop++) {
            if (!url.regionMatches(true, 0, "http", 0, 4)) throw new IOException("not a web address");
            Response r;
            try {
                Request.Builder q = new Request.Builder().url(url).tag(owner).header("User-Agent", agent);
                for (int i = 0; i + 1 < headers.length; i += 2) q.header(headers[i], headers[i + 1]);
                r = call(q.build(), wait).execute();
            } catch (RuntimeException e) { throw new IOException("not a usable address", e); }     // such as port 99999
            int code = r.code();
            if (code < 300 || code > 399 || code == 304) return r;
            String to = r.header("Location");
            r.close();
            if (to == null) throw new Refused(code, "");
            URL u = r.request().url().url(), next = new URL(u, to);
            if (!next.getHost().equals(u.getHost())) headers = open(headers);     // keys are for the first server only
            url = next.toString();
        }
        throw new IOException("too many redirects");
    }

    private static String[] open(String[] headers) {
        java.util.List<String> l = new java.util.ArrayList<>();
        for (int i = 0; i + 1 < headers.length; i += 2) if (headers[i].equals("User-Agent") || headers[i].startsWith("Accept")) { l.add(headers[i]); l.add(headers[i + 1]); }
        return l.toArray(new String[0]);
    }

    /** Where long lists wait until they are read; null reads them straight from the network. */
    static volatile java.io.File dir;
    interface Again { void in(int turn); }

    /** Fetches all of a long list before any of it is read. A Fire TV needs a minute or more to go through one, and many services hang up on whoever reads that slowly.
     *  One that is cut off is asked for again. When it never comes whole, the longest part is given, and reading past its end fails. */
    static InputStream whole(String url, int wait, boolean json, Again again) throws IOException {
        java.io.File d = dir;
        if (d == null || d.getUsableSpace() < 300L << 20) return open(url, wait);
        Status s = meter.get();
        java.io.File best = null;
        IOException cut = null;
        try {
            for (int turn = 1; turn <= 3; turn++) {
                if (turn > 1) { again.in(turn); android.os.SystemClock.sleep(turn * 700); again.in(turn); }
                java.io.File f = java.io.File.createTempFile("list", ".part", d);
                long at = System.nanoTime(), n = 0;
                IOException bad = null;
                if (s != null) { s.whole = true; s.file = false; s.read = s.total = 0; }
                try (Response r = ask(null, url, wait); InputStream in = s == null ? r.body().byteStream() : counted(r.body().byteStream(), s, r.header("Content-Length")); java.io.FileOutputStream o = new java.io.FileOutputStream(f)) {
                    byte[] b = new byte[65536];
                    for (int k; (k = in.read(b)) > 0; n += k) { if (n > 400L << 20) throw new Refused(0, "too large"); o.write(b, 0, k); }
                    if (r.header("Content-Length") == null && !"chunked".equalsIgnoreCase(r.header("Transfer-Encoding"))) complete(f, json);      // nothing else would tell
                } catch (IOException e) { bad = e; }
                Tv.log("list: " + (n >> 10) + " KB in " + (System.nanoTime() - at) / 1000000 + " ms, turn " + turn + (bad == null ? "" : ", cut: " + bad.getClass().getSimpleName()), null);
                if (bad == null || best == null || f.length() > best.length()) { if (best != null) best.delete(); best = f; } else f.delete();
                cut = bad;
                if (bad == null || bad instanceof Refused && ((Refused) bad).code < 500 || n == 0 && !(bad instanceof Refused)) break;
            }
            if (cut != null && best.length() == 0) throw cut;
            InputStream in = new java.io.FileInputStream(best);
            if (s != null) { in = counted(in, s, "" + best.length()); s.file = true; }
            final IOException end = cut;
            if (end != null) in = new java.io.FilterInputStream(in) {
                @Override public int read() throws IOException { int b = in.read(); if (b < 0) throw end; return b; }
                @Override public int read(byte[] b, int from, int n) throws IOException { int got = in.read(b, from, n); if (got < 0) throw end; return got; }
            };
            try { return unpack(in); } catch (IOException e) { in.close(); throw e; }
        } finally { if (best != null) best.delete(); }                 // what is open stays readable; nothing is left behind
    }

    private static void complete(java.io.File f, boolean json) throws IOException {
        int last = 0;
        try (InputStream in = unpack(new java.io.FileInputStream(f))) {
            byte[] b = new byte[65536];
            for (int k; (k = in.read(b)) > 0; ) for (int i = k - 1; i >= 0; i--) if (b[i] > ' ') { last = b[i]; break; }
        }
        if (json && last == ',' ) throw new java.io.EOFException("cut off");
        if (json && last != ']' && last != '}' && f.length() > 65536) throw new java.io.EOFException("cut off");
    }

    static InputStream open(String url, int wait, String... headers) throws IOException {
        return open(null, url, wait, headers);
    }

    static InputStream open(Object owner, String url, int wait, String... headers) throws IOException {
        Response r = ask(owner, url, wait, headers);
        Status s = meter.get();
        InputStream in = r.body().byteStream();
        try { return unpack(s == null ? in : counted(in, s, r.header("Content-Length"))); } catch (IOException e) { r.close(); throw e; }
    }

    private static Response ask(Object owner, String url, int wait, String... headers) throws IOException {
        String[] h = java.util.Arrays.copyOf(headers, headers.length + 2);
        h[headers.length] = "Accept-Encoding";
        h[headers.length + 1] = "gzip";
        Status s = meter.get();
        if (s != null) s.calling(Store.host(owner == null ? Ways.real(url) : url));
        Response r = connect(owner, url, wait, h);
        if (s != null) s.answered();
        if (r.code() >= 400) {
            String body = "";
            try { body = new String(all(r.body().byteStream(), 4096), StandardCharsets.UTF_8); } catch (IOException ignored) { }
            r.close();
            throw new Refused(r.code(), body, r.header("Retry-After"));
        }
        return r;
    }

    /** Looks at the bytes: servers forget to say that something is packed, or say so when it is not. */
    static InputStream unpack(InputStream raw) throws IOException {
        InputStream in = new java.io.BufferedInputStream(raw, 65536);
        in.mark(2);
        int a = in.read(), b = a < 0 ? -1 : in.read();
        in.reset();
        return a == 0x1f && b == 0x8b ? new GZIPInputStream(in, 65536) : in;
    }

    private static InputStream counted(InputStream in, Status s, String length) {
        long t = 0;
        try { if (length != null) t = Long.parseLong(length.trim()); } catch (NumberFormatException ignored) { }
        s.read = 0;
        s.total = t;
        return new java.io.FilterInputStream(in) {
            private long sum;
            @Override public int read() throws IOException { int b = in.read(); if (b >= 0) s.read = ++sum; return b; }
            @Override public int read(byte[] b, int from, int n) throws IOException { int got = in.read(b, from, n); if (got > 0) s.read = sum += got; return got; }
        };
    }

    /** For those who ask to be told what is calling, such as Wikipedia. */
    static byte[] modern(String url, int most) throws IOException {
        try (Response r = connect(null, url, 25000, "User-Agent", "LectusPlay/1.0 (Android TV app)")) {
            if (r.code() >= 400) throw new Refused(r.code(), "", r.header("Retry-After"));
            return all(r.body().byteStream(), most);
        }
    }

    /** Whether one certain address works. */
    static String probe(Ways.Probe p, String url) throws IOException {
        try (InputStream in = open(p, url, 8000)) { return new String(all(in, 1 << 20), StandardCharsets.UTF_8); }
    }

    static String text(String url, String... headers) throws IOException {
        try (InputStream in = open(url, 20000, headers)) { return new String(all(in, 8 << 20), StandardCharsets.UTF_8); }
    }

    /** Until when each place on the web wants to be left alone. */
    private static final java.util.Map<String, Long> resting = new java.util.concurrent.ConcurrentHashMap<>();

    /** From one of the open places. One that says it is too much is left alone as long as it wants, or a minute; a few seconds are waited for.
     *  It always hears the same plain name, never the one a user may have set for their provider. */
    static String polite(String url, int wait, String... headers) throws IOException {
        String place = url.split("/", 4)[2];
        String[] h = java.util.Arrays.copyOf(headers, headers.length + 2);
        h[headers.length] = "User-Agent";
        h[headers.length + 1] = "LectusPlay/1.0 (Android TV app)";
        for (int turn = 0; ; turn++) {
            Long until = resting.get(place);
            if (until != null && until > android.os.SystemClock.elapsedRealtime()) throw new Refused(429, "");
            try {
                if (url.contains("wikipedia.org/")) return new String(modern(url, 8 << 20), StandardCharsets.UTF_8);
                try (InputStream in = open(url, wait, h)) { return new String(all(in, 8 << 20), StandardCharsets.UTF_8); }
            } catch (Refused e) {
                if (e.code != 429 && (e.code != 503 || e.rest < 0)) throw e;
                int s = e.rest < 0 ? 60 : Math.min(e.rest, 86400);
                if (turn > 0 || s > 5) { resting.put(place, android.os.SystemClock.elapsedRealtime() + s * 1000L); throw e; }
                android.os.SystemClock.sleep(s * 1000L);
            }
        }
    }

    static String post(String url, String json, String... headers) throws IOException {
        HttpURLConnection c = (HttpURLConnection) new URL(url).openConnection();
        c.setConnectTimeout(12000);
        c.setReadTimeout(20000);
        c.setRequestMethod("POST");
        c.setDoOutput(true);
        c.setRequestProperty("User-Agent", agent);
        c.setRequestProperty("Content-Type", "application/json");
        c.setRequestProperty("Accept", "application/json");
        for (int i = 0; i + 1 < headers.length; i += 2) c.setRequestProperty(headers[i], headers[i + 1]);
        try {
            c.getOutputStream().write(json.getBytes(StandardCharsets.UTF_8));
            int code = c.getResponseCode();
            InputStream in = code >= 400 ? c.getErrorStream() : c.getInputStream();
            String body = in == null ? "" : new String(all(in, 1 << 20), StandardCharsets.UTF_8);
            if (code >= 400) throw new Refused(code, body);
            return body;
        } finally {
            c.disconnect();
        }
    }

    static byte[] all(InputStream in, int max) throws IOException {
        ByteArrayOutputStream o = new ByteArrayOutputStream();
        byte[] b = new byte[16384];
        for (int n; (n = in.read(b)) > 0; ) {
            if (o.size() + n > max) throw new IOException("too large");
            o.write(b, 0, n);
        }
        return o.toByteArray();
    }

    static String enc(String s) {
        try { return java.net.URLEncoder.encode(s, "UTF-8").replace("+", "%20"); } catch (java.io.UnsupportedEncodingException e) { throw new IllegalStateException(e); }
    }
}
