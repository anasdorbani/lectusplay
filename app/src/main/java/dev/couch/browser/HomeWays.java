package dev.couch.browser;

import android.content.SharedPreferences;
import android.os.SystemClock;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.IOException;
import java.net.Inet4Address;
import java.net.InetSocketAddress;
import java.net.NetworkInterface;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.Locale;
import java.util.concurrent.CompletionService;
import java.util.concurrent.ExecutorCompletionService;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import java.util.concurrent.TimeUnit;

import javax.crypto.Mac;
import javax.crypto.spec.SecretKeySpec;

import okhttp3.MediaType;
import okhttp3.Request;
import okhttp3.RequestBody;
import okhttp3.Response;

/**
 * The addresses of the Home this TV has joined, at home and from outside, and which of them it is right now (docs/home.md, "Away from home").
 * In another house the same address is somebody else: before anything with the token goes there, it has to prove that it is Home. The same rule as in apps/core.
 */
final class HomeWays {
    /** An answer counts so long, in the same network. */
    private static final long SURE = 60000;
    private static final int GAP = 250, WHO = 4000, KEEP = 4;

    private final Home home;
    private final Tv tv;
    private final SharedPreferences own;
    private final Object asking = new Object();
    private volatile String good = "";
    private volatile long when;
    private volatile int turn = -1;
    static volatile HomeWays joined;

    HomeWays(Home home, Tv tv, SharedPreferences own) { this.home = home; this.tv = tv; this.own = own; joined = this; }

    // ---------------------------------------------------------------- an address

    /** Always the same letters for the same place: "192.168.1.20:18333", "https://films.example.org/lectusplay". Null when it cannot be one. */
    static String read(String typed) {
        String t = typed.trim();
        boolean https = t.regionMatches(true, 0, "https://", 0, 8);
        String rest = https ? t.substring(8) : t.regionMatches(true, 0, "http://", 0, 7) ? t.substring(7) : t;
        int e = 0;
        while (e < rest.length() && "/?#".indexOf(rest.charAt(e)) < 0) e++;
        String at = rest.substring(0, e), path = rest.substring(e), host = at;
        int port = https ? 443 : Home.PORT, c = at.lastIndexOf(':');
        // An IPv6 address without a port has other colons, and no brackets around them.
        if (c >= 0 && (at.indexOf(':') == c || at.charAt(c - 1) == ']')) {
            host = at.substring(0, c);
            if (!at.substring(c + 1).matches("\\d{1,5}")) return null;
            port = Integer.parseInt(at.substring(c + 1));
            if (port < 1 || port > 65535) return null;
        }
        String six = host.replaceAll("^\\[+|\\]+$", "");
        if (six.indexOf(':') >= 0) {
            okhttp3.HttpUrl u = six.matches("[0-9A-Fa-f:.]+") ? okhttp3.HttpUrl.parse("http://[" + six + "]/") : null;
            if (u == null) return null;
            host = "[" + u.host() + "]";
        } else host = host.toLowerCase(Locale.ROOT);
        if (host.isEmpty() || host.length() > 253 || !host.matches("[a-z0-9._\\-\\[\\]:]+")) return null;
        if (!https) return host + ":" + port;
        path = path.replaceFirst("[?#].*$", "").replaceFirst("/+$", "");
        if (path.length() > 100 || !path.matches("[A-Za-z0-9/._~-]*") || path.contains("//") || path.matches("(.*/)?\\.\\.(/.*)?")) return null;
        return "https://" + host + (port == 443 ? "" : ":" + port) + path;
    }
    /** What a call begins with. */
    static String base(String at) { return at.startsWith("https://") ? at : "http://" + at; }
    /** What somebody typed. A name that only a home network has is asked without a lock, any other place only with one. */
    static String typed(String s) {
        String at = read(s);
        if (at == null || at.startsWith("https://")) return at;
        String host = at.substring(0, at.lastIndexOf(':'));
        if (host.startsWith("[") || host.matches("[\\d.]+")) return Home.near(at);
        if (host.indexOf('.') < 0 || host.matches(".*\\.(local|lan|home|internal|home\\.arpa|ts\\.net)")) return at;
        return s.trim().toLowerCase(Locale.ROOT).startsWith("http://") ? null : read("https://" + s.trim());
    }
    /** Something listens there. Nobody waits long for an address where nobody is. */
    static boolean open(String at, int ms) {
        okhttp3.HttpUrl u = okhttp3.HttpUrl.parse(base(at));
        if (u == null) return false;
        try (Socket s = new Socket()) { s.connect(new InetSocketAddress(u.host(), u.port()), ms); return true; } catch (IOException | RuntimeException e) { return false; }
    }
    /** This TV has an address of Tailscale. */
    static boolean tailscale() {
        try {
            for (NetworkInterface n : Collections.list(NetworkInterface.getNetworkInterfaces())) for (java.net.InetAddress a : Collections.list(n.getInetAddresses()))
                if (a instanceof Inet4Address && a.getAddress()[0] == 100 && (a.getAddress()[1] & 0xC0) == 64 && n.isUp()) return true;
        } catch (IOException | RuntimeException e) { Tv.log("own addresses", e); }
        return false;
    }

    // ---------------------------------------------------------------- the proof

    private static byte[] mac(byte[] key, String of) {
        try { Mac m = Mac.getInstance("HmacSHA256"); m.init(new SecretKeySpec(key, "HmacSHA256")); return m.doFinal(of.getBytes(StandardCharsets.UTF_8)); }
        catch (java.security.GeneralSecurityException e) { throw new IllegalStateException(e); }
    }
    static String hex(byte[] b) { StringBuilder s = new StringBuilder(); for (byte x : b) s.append(Character.forDigit(x >> 4 & 15, 16)).append(Character.forDigit(x & 15, 16)); return s.toString(); }
    private static byte[] key(String token) {
        try { return mac(java.security.MessageDigest.getInstance("SHA-256").digest(token.getBytes(StandardCharsets.UTF_8)), "lectusplay proof"); }
        catch (java.security.NoSuchAlgorithmException e) { throw new IllegalStateException(e); }
    }
    static String who(String token, String nonce, String at) { return hex(mac(key(token), "device\n" + nonce + "\n" + at)); }
    static String proof(String token, String nonce, String at, String id) { return hex(mac(key(token), "home\n" + nonce + "\n" + at + "\n" + id)); }

    /** Whether the Home of this token is at an address. It gets a question that only that one can answer, and never the token. */
    private boolean meets(String at, String token, String id) {
        byte[] b = new byte[16];
        new java.security.SecureRandom().nextBytes(b);
        String nonce = hex(b);
        try {
            if (!open(at, WHO)) return false;
            JSONObject q = new JSONObject().put("nonce", nonce).put("at", at).put("who", who(token, nonce, at));
            Request r = new Request.Builder().url(base(at) + "/v1/prove").tag(asking).header("User-Agent", Http.NAME).post(RequestBody.create(Records.text(q), MediaType.parse("application/json"))).build();
            try (Response a = Http.call(r, WHO).execute()) {
                if (a.code() != 200 || a.body() == null) return false;
                String said = new JSONObject(new String(Http.all(a.body().byteStream(), 1 << 16), StandardCharsets.UTF_8)).optString("proof");
                return java.security.MessageDigest.isEqual(said.getBytes(StandardCharsets.UTF_8), proof(token, nonce, at, id).getBytes(StandardCharsets.UTF_8));
            }
        } catch (IOException | JSONException | RuntimeException e) { Tv.log("not home at an address", e); return false; }
    }
    /** For an address that a search found. */
    boolean meets(String at) { return meets(at, home.token(), home.id()); }

    // ---------------------------------------------------------------- what is known

    /** This Home can prove itself. Once it has, nobody who cannot is taken for it any more. */
    boolean proves() { return own.getBoolean("proves", false); }
    /** Its `hello` says that it can. */
    void greeted(boolean proof) { if (proof && !proves()) { own.edit().putBoolean("proves", true).apply(); lost(); } }
    String mark() { return own.getString("ways.mark", ""); }

    /** In the order of Home. */
    List<String> known() { return list("ways"); }
    /** Those this TV joined by, or that somebody typed. */
    private List<String> extra() { return list("ways.own"); }
    private List<String> list(String k) {
        List<String> l = new ArrayList<>();
        try { JSONArray a = new JSONArray(own.getString(k, "[]")); for (int i = 0; i < a.length(); i++) if (read(a.optString(i)) != null) l.add(a.optString(i)); } catch (JSONException e) { Tv.log(k, e); }
        return l;
    }
    /** What Home says about its addresses takes the place of the list before. */
    void learn(JSONObject o) {
        JSONArray a = o.optJSONArray("addresses"), b = new JSONArray();
        String mark = o.optString("at");
        if (a == null || mark.isEmpty() || mark.equals(mark())) return;
        for (int i = 0; i < a.length() && b.length() < 16; i++) { String at = read(a.optJSONObject(i) == null ? "" : a.optJSONObject(i).optString("at")); if (at != null) b.put(at); }
        own.edit().putString("ways", b.toString()).putString("ways.mark", mark).apply();
    }
    void also(String at) {
        List<String> l = extra();
        if (known().contains(at) || l.contains(at)) return;
        l.add(0, at);
        own.edit().putString("ways.own", new JSONArray(l.subList(0, Math.min(KEEP, l.size()))).toString()).apply();
    }
    /** Another Home, or none. */
    static SharedPreferences.Editor forget(SharedPreferences.Editor e) { return e.remove("ways").remove("ways.own").remove("ways.mark").remove("proves"); }

    // ---------------------------------------------------------------- which one it is

    boolean sure() { return !proves() || good.equals(home.at()) && turn == Net.turn && SystemClock.elapsedRealtime() - when < SURE; }
    /** It answered just now. */
    void held(String at) { if (at.equals(good)) when = SystemClock.elapsedRealtime(); }
    void lost() { good = ""; }

    /** Where Home is now, made sure of. Off the screen's thread. */
    String reach() throws IOException {
        if (home.here() || sure()) return home.at();
        synchronized (this) {
            if (sure()) return home.at();
            String token = home.token(), id = home.id(), was = home.at();
            int now = Net.turn;
            boolean fresh = turn != now;
            List<String> l = new ArrayList<>(known());
            for (String x : extra()) if (!l.contains(x)) l.add(x);
            l.remove(was);
            l.add(fresh && !l.isEmpty() ? 1 : 0, was);              // in another network the best one is as likely as the last one
            String at = first(l, fresh, token, id);
            if (!token.equals(home.token())) throw new IOException("another home");
            if (at == null) throw new IOException("home is nowhere");
            good = at; when = SystemClock.elapsedRealtime(); turn = now;
            if (!at.equals(was)) {
                own.edit().putString("at", at).apply();
                tv.main.post(() -> { HomeFilms.follow(tv); tv.changed(); });
            }
            return at;
        }
    }

    /** They are asked one after the other without waiting for the one before; the first that is Home counts. */
    private String first(List<String> l, boolean fresh, String token, String id) throws IOException {
        ExecutorService many = Executors.newFixedThreadPool(Math.max(1, l.size()));
        CompletionService<Integer> said = new ExecutorCompletionService<>(many);
        try {
            int asked = 0, over = 0, best = -1;
            long end = 0;
            while (over < l.size()) {
                if (asked < l.size() && best < 0) { final int n = asked++; said.submit(() -> meets(l.get(n), token, id) ? n : -1); }
                boolean both = fresh && asked == 1 && l.size() > 1;
                Future<Integer> f = both ? said.poll() : best >= 0 ? said.poll(Math.max(0, end - SystemClock.elapsedRealtime()), TimeUnit.MILLISECONDS) : asked < l.size() ? said.poll(GAP, TimeUnit.MILLISECONDS) : said.take();
                if (f == null) { if (best >= 0) return l.get(best); continue; }
                over++;
                int n = f.get();
                if (n < 0) { if (best >= 0 && over == asked) return l.get(best); continue; }
                if (!fresh || n == 0) return l.get(n);
                // A better one gets a moment more.
                if (best < 0) end = SystemClock.elapsedRealtime() + 300;
                best = best < 0 ? n : Math.min(best, n);
                if (over == asked) return l.get(best);
            }
            return best < 0 ? null : l.get(best);
        } catch (InterruptedException e) { Thread.currentThread().interrupt(); throw new IOException("stopped", e);
        } catch (java.util.concurrent.ExecutionException e) { throw new IOException(e);
        } finally { many.shutdownNow(); Http.drop(asking); }
    }

    /** Before anything is asked of the library of this Home: its address, made sure of. */
    static void enter(TvDb.Service s) throws IOException {
        HomeWays w = joined;
        if (w == null || !s.folder() || !w.home.joined() || !w.proves() || !HomeFilms.home(s).equals(w.home.id())) return;
        String at = w.reach();
        s.server = base(at); s.pass = w.home.token();
    }
}
