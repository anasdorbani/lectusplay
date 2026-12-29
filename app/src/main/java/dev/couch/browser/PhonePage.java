package dev.couch.browser;

import org.json.JSONException;
import org.json.JSONObject;

import java.io.BufferedInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.Inet4Address;
import java.net.InetAddress;
import java.net.NetworkInterface;
import java.net.ServerSocket;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import java.security.SecureRandom;
import java.util.Collections;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/** The remote control for the user's phone: a page on the home network only. A new phone needs the code shown on the TV; after that it is known until the TV forgets it. */
final class PhonePage {
    interface Host {
        /** Handles a form and says how it went, in words for the phone. Called off the screen's thread. */
        String send(Want w, Map<String, String> form);
        String backup() throws JSONException;
        /** The page itself, and the files that belong to it. Null when there is no such file. */
        byte[] file(String path);
        /** Anything else the phone asks: text, bytes, or null. */
        Object ask(String path, Map<String, String> form) throws JSONException;
        void joined(String name);
    }

    interface Typed { void on(String text, boolean send); }

    /** The phones that were let in. Only a print of each one's pass is kept, apart from the settings, so a backup does not carry it. */
    static final class Phones {
        private final android.content.SharedPreferences prefs;
        private final SecureRandom dice = new SecureRandom();
        Phones(android.content.SharedPreferences p) { prefs = p; }

        private static String print(String pass) {
            try { return android.util.Base64.encodeToString(java.security.MessageDigest.getInstance("SHA-256").digest(pass.getBytes(StandardCharsets.UTF_8)), android.util.Base64.NO_WRAP); }
            catch (java.security.NoSuchAlgorithmException e) { throw new IllegalStateException(e); }
        }
        synchronized String add(String name) {
            byte[] b = new byte[24];
            dice.nextBytes(b);
            String pass = android.util.Base64.encodeToString(b, android.util.Base64.URL_SAFE | android.util.Base64.NO_WRAP | android.util.Base64.NO_PADDING);
            Map<String, ?> all = prefs.getAll();
            android.content.SharedPreferences.Editor e = prefs.edit();
            if (all.size() >= 10) { String old = null; for (Map.Entry<String, ?> x : all.entrySet()) if (old == null || String.valueOf(x.getValue()).compareTo(String.valueOf(all.get(old))) < 0) old = x.getKey(); e.remove(old); }
            e.putString(print(pass), String.format(java.util.Locale.US, "%014d", System.currentTimeMillis()) + name).commit();
            return pass;
        }
        boolean knows(String pass) { return pass != null && !pass.isEmpty() && prefs.contains(print(pass)); }
        boolean any() { return !prefs.getAll().isEmpty(); }
        /** Such as "iPhone, Android phone". */
        String names() {
            java.util.TreeMap<String, Integer> m = new java.util.TreeMap<>();
            for (Object v : prefs.getAll().values()) m.merge(String.valueOf(v).substring(14), 1, Integer::sum);
            StringBuilder b = new StringBuilder();
            for (Map.Entry<String, Integer> e : m.entrySet()) b.append(b.length() == 0 ? "" : ", ").append(e.getKey()).append(e.getValue() > 1 ? " \u00d7" + e.getValue() : "");
            return b.toString();
        }
        void forget() { prefs.edit().clear().commit(); }
    }

    static String kind(String agent) {
        String a = String.valueOf(agent);
        return a.contains("iPhone") ? "iPhone" : a.contains("iPad") ? "iPad" : a.contains("Android") ? "Android phone" : "Computer";
    }

    /** What the phone should show first: "xtream", "m3u", "keys", "backup", or "text" for one box that types on the TV. */
    static final class Want {
        volatile String part, text = "";
        final String title, label, button;
        final boolean url;
        final Typed typed;
        Want(String part) { this(part, "", "", "", false, null); }
        Want(String part, String title, String label, String button, boolean url, Typed typed) { this.part = part; this.title = title; this.label = label; this.button = button; this.url = url; this.typed = typed; }
    }

    static final int PORT = 8090;
    private final Host host;
    final Phones phones;
    private final SecureRandom dice = new SecureRandom();
    private ExecutorService pool;
    private ServerSocket server;
    volatile Want want;
    volatile String code;
    private int wrong;
    private long locked;

    PhonePage(Host host, Phones phones) { this.host = host; this.phones = phones; fresh(); }

    synchronized void fresh() {
        code = String.format(java.util.Locale.US, "%04d", dice.nextInt(10000));
        wrong = 0;
    }

    void open() throws IOException {
        server = new ServerSocket();
        server.setReuseAddress(true);
        server.bind(new java.net.InetSocketAddress(PORT), 16);
        // Phones open spare connections that say nothing, and each holds a thread until it times out.
        final ExecutorService pool = this.pool = Executors.newFixedThreadPool(8);
        final ServerSocket s = server;
        new Thread(() -> {
            while (!s.isClosed()) try {
                Socket k = s.accept();
                try { pool.execute(() -> { try { k.setSoTimeout(10000); answer(k); } catch (IOException | RuntimeException ignored) { } finally { end(k); } }); }
                catch (RuntimeException closing) { end(k); }                                // came in just as the page closed
            } catch (IOException | RuntimeException e) { return; }
        }, "phone").start();
    }

    private static void end(Socket k) { try { k.close(); } catch (IOException ignored) { } }

    boolean running() { return server != null && server.isBound() && !server.isClosed(); }

    void close() {
        try { if (server != null) server.close(); } catch (IOException ignored) { }
        if (pool != null) pool.shutdown();
    }

    static String address() {
        try {
            // The home network first: a VPN also has an address, but the phone cannot reach that one.
            List<NetworkInterface> all = Collections.list(NetworkInterface.getNetworkInterfaces());
            Collections.sort(all, (a, b) -> Boolean.compare(b.getName().matches("(wlan|eth).*"), a.getName().matches("(wlan|eth).*")));
            for (NetworkInterface n : all) if (n.isUp() && !n.isLoopback() && !n.isPointToPoint())
                for (InetAddress a : Collections.list(n.getInetAddresses())) if (a instanceof Inet4Address && a.isSiteLocalAddress()) return a.getHostAddress() + ":" + PORT;
        } catch (IOException ignored) { }
        return null;
    }

    private void answer(Socket k) throws IOException {
        InetAddress from = k.getInetAddress();
        if (!from.isSiteLocalAddress() && !from.isLoopbackAddress()) return;
        InputStream in = new BufferedInputStream(k.getInputStream());
        String first = line(in);
        String[] r = first.split(" ");
        if (r.length < 2) return;
        Map<String, String> head = new HashMap<>();
        for (String l; !(l = line(in)).isEmpty(); ) {
            int c = l.indexOf(':');
            if (c > 0 && head.size() < 60) head.put(l.substring(0, c).toLowerCase(java.util.Locale.ROOT), l.substring(c + 1).trim());
        }
        String at = head.get("host");
        if (at == null || !at.matches("(\\d+\\.\\d+\\.\\d+\\.\\d+|localhost)(:\\d+)?")) return;       // reached by a made-up name: not ours
        OutputStream out = k.getOutputStream();
        if (r[0].equals("GET")) {
            String p = r[1].replaceAll("[?#].*", "");
            byte[] b = host.file(p);
            if (b == null) reply(out, 404, "text/plain", "Not here");
            else reply(out, 200, p.endsWith(".ttf") ? "font/ttf" : p.endsWith(".png") ? "image/png" : "text/html; charset=utf-8", b, !p.equals("/"));
            return;
        }
        if (!r[0].equals("POST")) return;
        int n;
        try { n = Integer.parseInt(head.get("content-length")); } catch (NumberFormatException e) { return; }
        if (n < 0 || n > 4 << 20) { reply(out, 413, "text/plain", "Too large"); return; }
        byte[] body = new byte[n];
        for (int i = 0; i < n; ) { int x = in.read(body, i, n - i); if (x < 0) return; i += x; }
        Map<String, String> form = new HashMap<>();
        try {
            JSONObject o = new JSONObject(new String(body, StandardCharsets.UTF_8));
            for (java.util.Iterator<String> i = o.keys(); i.hasNext(); ) { String key = i.next(); form.put(key, o.optString(key)); }
        } catch (JSONException e) {
            reply(out, 400, "text/plain", "Not understood");
            return;
        }
        if (r[1].equals("/unlock")) { unlock(out, form.get("code"), kind(head.get("user-agent"))); return; }
        if (!phones.knows(head.get("x-pass"))) { reply(out, 403, "text/plain", "Type the code from the TV again."); return; }
        try {
            // The file holds passwords, and putting one back changes everything: only while somebody has the code open on the TV.
            boolean whole = r[1].equals("/backup") || "restore".equals(form.get("what"));
            if (whole && want == null) { reply(out, 409, "text/plain; charset=utf-8", "Open Phone remote on the TV first."); return; }
            Object o = r[1].equals("/backup") ? host.backup() : r[1].equals("/send") ? host.send(want, form) : host.ask(r[1], form);
            if (o == null) reply(out, 404, "text/plain", "Not here");
            else if (o instanceof byte[]) reply(out, 200, "image/webp", (byte[]) o, false);
            else reply(out, 200, "text/plain; charset=utf-8", (String) o);
        } catch (JSONException e) {
            reply(out, 500, "text/plain", "That did not work.");
        }
    }

    private void unlock(OutputStream out, String typed, String name) throws IOException {
        synchronized (this) {
            if (want == null) { reply(out, 403, "text/plain", "Open Phone remote on the TV to see a code."); return; }
            if (System.currentTimeMillis() < locked) { reply(out, 429, "text/plain", "Too many tries. Wait a minute, then use the new code on the TV."); return; }
            if (code.equals(typed)) { wrong = 0; reply(out, 200, "application/json; charset=utf-8", hello(name)); host.joined(name); return; }
            if (++wrong >= 5) { fresh(); locked = System.currentTimeMillis() + 60000; }
        }
        reply(out, 403, "text/plain", "That is not the code on the TV.");
    }

    private String hello(String name) {
        Want w = want;
        try { return new JSONObject().put("pass", phones.add(name)).put("part", w.part).put("title", w.title).put("label", w.label).put("button", w.button).put("url", w.url).put("text", w.text).toString(); }
        catch (JSONException e) { return "{}"; }
    }

    /** One line of plain words: nothing invisible, nothing that turns the text around, and not too long. */
    static String plain(String s, int most) {
        if (s == null) return "";
        s = s.replaceAll("[\\p{Cc}\\u2028\\u2029]+", " ").replaceAll("[\\u200E\\u200F\\u202A-\\u202E\\u2066-\\u2069\\uFEFF]", "");
        if (s.length() > most) s = s.substring(0, Character.isHighSurrogate(s.charAt(most - 1)) ? most - 1 : most);
        return s;
    }

    private static String line(InputStream in) throws IOException {
        ByteArrayOutputStream b = new ByteArrayOutputStream();
        for (int c; (c = in.read()) >= 0 && c != '\n'; ) { if (c != '\r') b.write(c); if (b.size() > 8192) throw new IOException("too long"); }
        return new String(b.toByteArray(), StandardCharsets.ISO_8859_1);
    }

    private static void reply(OutputStream out, int code, String type, String text) throws IOException {
        reply(out, code, type, text.getBytes(StandardCharsets.UTF_8), false);
    }

    private static void reply(OutputStream out, int code, String type, byte[] b, boolean keep) throws IOException {
        out.write(("HTTP/1.1 " + code + " OK\r\nContent-Type: " + type + "\r\nContent-Length: " + b.length + "\r\nCache-Control: " + (keep ? "max-age=604800" : "no-store") + "\r\nX-Content-Type-Options: nosniff\r\nContent-Security-Policy: default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src 'self' blob: data:; font-src 'self'; connect-src 'self'; base-uri 'none'; form-action 'self'\r\nX-Frame-Options: DENY\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n\r\n").getBytes(StandardCharsets.ISO_8859_1));
        out.write(b);
        out.flush();
    }
}
