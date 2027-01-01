package dev.couch.browser;

import android.content.Context;
import android.content.SharedPreferences;
import android.os.SystemClock;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.IOException;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.HashSet;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Set;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;

import okhttp3.MediaType;
import okhttp3.Request;
import okhttp3.RequestBody;
import okhttp3.Response;

/**
 * LectusPlay Home, the small program on a computer at home that keeps all devices together (docs/home.md): finds it, joins, and keeps in step with it while the app is in front.
 * A TV that has not joined does nothing here: no thread, no call.
 */
final class Home {
    static final int PORT = 18333;
    static final String[] KINDS = {"seen", "list", "service", "set"};

    static final class Found { String at, id, name; boolean fresh, logins, web, library, proof; long ahead; }
    static final class Device { String id, name, kind; long seen; boolean here; }
    /** A device that wants to join. */
    static final class Ask { String id, name, kind, match; }
    /** What a new device shows: scanned by a phone, or let in by whoever has the app open. */
    static final class Door { String ask, secret, match, link; long until; }
    static final class Code { String digits, link; long until; }

    /** The app, while it is in front. Both come on the screen's thread. */
    interface Watcher { void went(); void asks(List<Ask> l); void came(String name, String kind); }

    /** In words that can be shown. */
    static final class No extends IOException { final String kind; No(String kind, String words) { super(words); this.kind = kind; } }

    static final String AWAY = "LectusPlay Home does not answer. Is its computer on?";
    static final String VPN = "Your VPN keeps the TV away from your home network. Allow LAN connections in the VPN app.";

    private final Tv tv;
    private final SharedPreferences own;
    final Records records;
    private volatile String token;
    private volatile boolean front, away, busy;
    final HomeWays ways;
    private volatile long same;
    private volatile Watcher watcher;
    private volatile List<Ask> asks = new ArrayList<>();
    private final Set<String> shown = Collections.synchronizedSet(new HashSet<>());
    private Work work;
    private Catalog settled;
    private Runnable next;

    Home(Tv tv) {
        this.tv = tv;
        own = tv.c.getSharedPreferences("home", Context.MODE_PRIVATE);      // not in a backup: another TV is another device
        token = own.getString("token", "");
        same = own.getLong("same", 0);
        records = new Records(tv);
        ways = new HomeWays(this, tv, own);
        records.ahead = own.getLong("ahead", 0);
        for (int i = 0; i < KINDS.length; i++) records.on[i] = own.getBoolean("on:" + KINDS[i], i != Records.SETTING);
        tv.db.wrote = () -> poke(1000);
    }

    // ---------------------------------------------------------------- what is known

    boolean joined() { return !token.isEmpty(); }
    /** Another device let this one go. */
    boolean removed() { return own.getBoolean("removed", false); }
    String name() { return own.getString("name", "LectusPlay Home"); }
    String at() { return own.getString("at", ""); }
    String id() { return own.getString("home", ""); }
    String token() { return token; }
    boolean away() { return away; }
    boolean busy() { return busy; }
    /** When everything was last the same here and there; 0 for never. */
    long same() { return same; }
    List<Ask> asks() { List<Ask> l = new ArrayList<>(asks); l.removeIf(a -> a.id.equals(knocked)); return l; }
    /** What this TV asked itself with its code for the phone. */
    private volatile String knocked = "";
    boolean on(int kind) { return own.getBoolean("on:" + KINDS[kind], kind != Records.SETTING); }

    /** Why nothing gets through, in one sentence. */
    String trouble() { return here() ? HomeHere.why().isEmpty() ? "LectusPlay Home is starting on this TV." : HomeHere.why() : Net.shut(tv.c) ? VPN : AWAY; }

    /** The one this TV has joined is itself. */
    boolean here() { return joined() && at().equals(HomeHere.own(tv)); }
    /** Whether LectusPlay itself opens at its address in a browser: on a server or a computer, but not on a TV or a phone, nor on a server of 0.1.0. */
    boolean web() { return joined() && own.getBoolean("web", false); }
    /** What somebody types in a browser then. */
    String page() { return at(); }
    /** An address as other devices need it, for what they scan or type. */
    private String out(String at) { String a = HomeHere.address(tv); return a != null && HomeHere.on(tv) ? a : at; }

    void on(int kind, boolean yes) {
        own.edit().putBoolean("on:" + KINDS[kind], yes).apply();
        Work w = work;
        if (w != null) w.run(() -> { records.take(kind, yes); poke(0); }); else records.take(kind, yes);
    }

    String me() {
        String id = own.getString("id", "");
        if (id.isEmpty()) {
            byte[] b = new byte[8];
            new java.security.SecureRandom().nextBytes(b);
            StringBuilder s = new StringBuilder();
            for (byte x : b) s.append(String.format("%02x", x));
            own.edit().putString("id", id = s.toString()).commit();
        }
        return id;
    }
    private JSONObject device() throws JSONException { return new JSONObject().put("id", me()).put("name", Keys.name()).put("kind", "tv"); }

    // ---------------------------------------------------------------- asking it

    /** Dropped together when the app goes away. */
    private final Object waits = new Object(), calls = new Object();

    /** In place of an address: the Home this TV has joined, wherever it is now. */
    private static final String MINE = "";
    private String call(Object owner, String at, String method, String path, JSONObject body, int wait) throws IOException {
        if (!at.isEmpty()) return say(owner, at, method, path, body, wait);
        if (!joined()) throw new IOException("no home");
        boolean fresh = !ways.sure();
        at = ways.reach();
        try { String s = say(owner, at, method, path, body, wait); ways.held(at); return s; }
        catch (Http.Refused e) { ways.held(at); throw e; }
        catch (IOException e) {
            // This TV may have come into another network just now. What can be asked twice is asked again, by another way.
            if (!ways.proves() || here()) throw e;
            ways.lost();
            if (fresh || "Canceled".equals(e.getMessage()) || !method.equals("GET") && !path.equals("/v1/sync")) throw e;
            return say(owner, ways.reach(), method, path, body, wait);
        }
    }
    private String say(Object owner, String at, String method, String path, JSONObject body, int wait) throws IOException {
        Request.Builder q = new Request.Builder().url(HomeWays.base(at) + path).tag(owner).header("User-Agent", Http.NAME);
        // The token goes to nobody but the one it is from.
        if (joined() && at.equals(at()) && !path.startsWith("/v1/hello") && !path.startsWith("/v1/join") && !path.matches("/v1/login(/.*)?")) q.header("Authorization", "Bearer " + token);
        q.method(method, body == null ? null : RequestBody.create(Records.text(body), MediaType.parse("application/json")));
        try (Response r = Http.call(q.build(), wait).execute()) {
            byte[] b = r.body() == null ? new byte[0] : Http.all(r.body().byteStream(), 8 << 20);
            String s = new String(b, java.nio.charset.StandardCharsets.UTF_8);
            if (r.code() != 200) throw new Http.Refused(r.code(), s);
            return s;
        }
    }
    private JSONObject ask(Object owner, String at, String method, String path, JSONObject body, int wait) throws IOException {
        try { return new JSONObject(call(owner, at, method, path, body, wait)); } catch (JSONException e) { throw new IOException("not an answer", e); }
    }
    private JSONObject ask(String method, String path, JSONObject body) throws IOException { return ask(calls, MINE, method, path, body, 15000); }

    /** What the admin does with the library and the converter (docs/library.md). Not on the screen's thread; a question to the internet may take Home a while. */
    JSONObject admin(String method, String path, JSONObject body) throws IOException {
        return ask(calls, MINE, method, path, body == null && !method.equals("GET") && !method.equals("DELETE") ? new JSONObject() : body, 40000);
    }
    /** The same, for an answer that is not an object. */
    String raw(String method, String path) throws IOException { return call(calls, MINE, method, path, null, 40000); }
    /** Where a channel plays for everybody at once (docs/home.md, "One screen for everybody"). Good for a short while. */
    String shared(String sid, String channel) throws IOException {
        int who = tv.who();
        JSONObject o = new JSONObject();
        try { o.put("sid", sid).put("channel", channel); } catch (JSONException e) { throw new IllegalStateException(e); }
        String at = ask(new Object(), MINE, "POST", "/v1/shared?userId=" + who, o, 20000).optString("at");
        if (!at.startsWith("/")) throw new IOException("no address");
        return HomeWays.base(ways.reach()) + at;
    }
    /** Why Home did not do it, as a sentence. */
    static String says(Exception e) {
        if (!(e instanceof Http.Refused)) return "LectusPlay Home does not answer";
        String w = why((Http.Refused) e);
        if (w.contains(" ")) return w;                              // Home's own sentence
        switch (w) {
            case "own": return "Only a device of the admin may change this";
            case "path": return "This LectusPlay Home has no library";
            case "item": return "That title is not there any more";
            default: return "That did not work";
        }
    }

    private static String why(Http.Refused e) { try { return new JSONObject(e.body).optString("why"); } catch (JSONException x) { return ""; } }

    /** Null when something else answers there. */
    private Found hello(String at, int ms) throws IOException {
        if (!HomeWays.open(at, ms)) return null;
        JSONObject o = ask(calls, at, "GET", "/v1/hello", null, 4000);
        if (!"lectusplay-home".equals(o.optString("app"))) return null;
        if (o.optInt("v") > 1) throw new No("new", "That LectusPlay Home is newer than this app. Update LectusPlay first.");
        Found f = new Found();
        f.at = at; f.id = o.optString("id"); f.name = o.optString("name", "LectusPlay Home"); f.fresh = o.optBoolean("new"); f.logins = o.optBoolean("logins"); f.web = o.optBoolean("web"); f.proof = o.optInt("proof") > 0; f.library = o.optBoolean("library");
        f.ahead = o.optLong("now") > 0 ? o.optLong("now") - System.currentTimeMillis() : 0;
        return f;
    }

    // ---------------------------------------------------------------- finding it

    /** Looks at every address beside this TV. */
    final class Search {
        final List<Found> found = Collections.synchronizedList(new ArrayList<>());
        private final AtomicInteger done = new AtomicInteger();
        private volatile int all = 1;
        volatile boolean over, stopped;
        float part() { return over ? 1 : done.get() / (float) all; }
        void stop() { stopped = true; }
        int asked() { return done.get(); }

        void run() {
            List<String> l = around();
            all = Math.max(1, l.size());
            ExecutorService many = Executors.newFixedThreadPool(Math.max(1, Math.min(48, l.size())));
            for (String at : l) many.execute(() -> {
                try { Found f = stopped ? null : hello(at, 500); if (f != null) add(f); } catch (IOException e) { Tv.log("no home at an address", e); }
                done.incrementAndGet();
            });
            many.shutdown();
            try { many.awaitTermination(40, TimeUnit.SECONDS); } catch (InterruptedException e) { Thread.currentThread().interrupt(); }
            over = true;
        }
        /** A computer with two addresses in the house answers twice, and is one Home. */
        void add(Found f) { synchronized (found) { for (Found x : found) if (x.id.equals(f.id)) return; found.add(f); } }
    }

    Search search() {
        Search s = new Search();
        new Thread(s::run, "home search").start();
        return s;
    }

    private List<String> around() {
        String test = tv.base("home", "");
        if (!test.isEmpty()) return new ArrayList<>(Arrays.asList(test.split(",")));
        List<String> l = new ArrayList<>();
        String me = Tv.trial() ? null : PhonePage.address();
        if (me == null) return l;
        String net = me.substring(0, me.lastIndexOf('.') + 1);
        for (int i = 1; i < 255; i++) if (!me.startsWith(net + i + ":")) l.add(net + i + ":" + PORT);
        return l;
    }

    /** An address somebody typed, as host and port, or null when it is not one at home: nothing is ever sent further away. */
    static String near(String typed) {
        String s = typed.trim().replaceFirst("(?i)^http://", "").replaceFirst("/.*$", "");
        java.util.regex.Matcher m = java.util.regex.Pattern.compile("(\\d{1,3})\\.(\\d{1,3})\\.(\\d{1,3})\\.(\\d{1,3})(?::(\\d{1,5}))?").matcher(s);
        if (!m.matches()) return null;
        int[] n = new int[4];
        for (int i = 0; i < 4; i++) if ((n[i] = Integer.parseInt(m.group(i + 1))) > 255) return null;
        boolean near = n[0] == 10 || n[0] == 172 && (n[1] & 0xF0) == 16 || n[0] == 192 && n[1] == 168 || n[0] == 169 && n[1] == 254 || n[0] == 100 && (n[1] & 0xC0) == 64;
        int port = m.group(5) == null ? PORT : Integer.parseInt(m.group(5));
        return near && port > 0 && port < 65536 ? n[0] + "." + n[1] + "." + n[2] + "." + n[3] + ":" + port : null;
    }

    /** Off the screen's thread. */
    Found look(String typed) throws No {
        String at = !tv.base("home", "").isEmpty() ? typed : HomeWays.typed(typed);
        if (at == null) throw new No("address", "That is not an address of a Home. It looks like 192.168.1.20 or https://films.example.org.");
        try {
            Found f = hello(at, 3000);
            if (f != null) return f;
        } catch (No e) { throw e; } catch (IOException e) { Tv.log("typed address", e); }
        throw new No("away", Net.shut(tv.c) ? VPN : "LectusPlay Home does not answer there.");
    }

    // ---------------------------------------------------------------- joining. All off the screen's thread.

    /** Asks to be let in. Null when nobody has joined yet: then no one is asked. */
    Door knock(Found f) throws IOException {
        JSONObject o;
        try { o = ask(calls, f.at, "POST", "/v1/ask", new JSONObject().put("device", device()), 8000); }
        catch (JSONException e) { throw new IOException(e); }
        catch (Http.Refused e) { if (e.code == 409) return null; if (e.code == 403 && why(e).equals("away")) throw new No("away", "From outside nobody can be asked. Sign in, or type a code from a device that has joined."); throw e.code == 429 ? new No("many", "Too many devices asked. Type a code, or try again in an hour.") : e; }
        Door d = new Door();
        d.ask = o.optString("ask"); d.secret = o.optString("secret"); d.match = o.optString("match"); d.until = SystemClock.elapsedRealtime() + 290000;
        knocked = d.ask;
        d.link = HomeWays.base(f.at.equals(HomeHere.own(tv)) ? out(f.at) : o.optString("at", f.at)) + "/a#" + d.ask;
        return d;
    }

    /** Waits a while. "yes" when this TV was let in and has joined, else "wait", "no" or "old". */
    String answer(Found f, Door d) throws IOException {
        JSONObject o;
        try { o = ask(calls, f.at, "GET", "/v1/ask/" + d.ask + "?secret=" + d.secret, null, 35000); }
        catch (Http.Refused e) { if (e.code == 404) return "old"; throw e; }
        if (o.optString("state").equals("yes")) in(f, o.optString("token"));
        return o.optString("state", "old");
    }
    /** Nobody waits for an answer any more. */
    void stopAsking() { Http.drop(calls); }

    /** With six digits, or none for the first device. */
    void join(Found f, String code) throws IOException {
        try { in(f, ask(calls, f.at, "POST", "/v1/join", new JSONObject().put("code", code).put("device", device()), 8000).optString("token")); }
        catch (JSONException e) { throw new IOException(e); }
        catch (Http.Refused e) { throw e.code == 403 && why(e).equals("code") ? new No("code", "That code is wrong or too old. Look at the other device again.") : e; }
    }

    /** With a name and a password. Gives the number of the person this TV belongs to now. */
    String login(Found f, String name, String password) throws IOException {
        try {
            JSONObject o = ask(calls, f.at, "POST", "/v1/login", new JSONObject().put("name", name.trim()), 8000);
            String nonce = o.optString("nonce"), salt = o.optString("salt");
            int rounds = o.optInt("rounds");
            // Fewer rounds would make the password easy to guess from the proof: whoever asks for that is not a Home of ours.
            if (rounds < Login.ROUNDS || rounds > 20 * Login.ROUNDS || !nonce.matches("[0-9a-f]{32}") || !salt.matches("[0-9a-f]{32}")) throw new No("new", "This app and that LectusPlay Home do not fit together. Update both.");
            JSONObject r = ask(calls, f.at, "POST", "/v1/login/" + nonce, new JSONObject().put("proof", Login.proof(Login.key(password, salt, rounds), nonce, me())).put("device", device()), 8000);
            in(f, r.optString("token"));
            // Nobody has to let this TV in any more: the question goes away on the other devices.
            if (!knocked.isEmpty()) try { ask("POST", "/v1/ask/" + knocked, new JSONObject().put("ok", false)); } catch (IOException e) { Tv.log("the question from before", e); }
            return r.optString("who");
        } catch (JSONException | java.security.GeneralSecurityException e) { throw new IOException(e);
        } catch (Http.Refused e) {
            if (e.code == 403) throw new No("login", "The name or the password is wrong.");
            if (e.code == 429) throw new No("many", "Too many tries. Wait " + wait(e) + ", then try again.");
            throw e;
        }
    }
    private static String wait(Http.Refused e) {
        int s = 0;
        try { s = new JSONObject(e.body).optInt("wait"); } catch (JSONException x) { Tv.log("wait", x); }
        return s <= 0 ? "a few minutes" : s <= 60 ? "a minute" : (s + 59) / 60 + " minutes";
    }

    /** What somebody signs in with on other devices, as long as this TV has no home: name, salt, rounds and stored, never the password. */
    private JSONObject own(int who) { return tv.db.kept("login|" + who); }
    private void own(int who, JSONObject l) { tv.db.keep("login|" + who, l); }
    private static String plain(String name) { return java.text.Normalizer.normalize(name.trim(), java.text.Normalizer.Form.NFC).toLowerCase(java.util.Locale.ROOT); }

    /**
     * The first account on a home where nobody is yet, from what this TV keeps: nothing is typed again, and the admin keeps number, name and picture.
     * Gives that number, or null when there is no password here to make it with.
     */
    String setUp(Found f) throws IOException {
        final int who = tv.admin();
        final boolean known = !tv.set("people", "").isEmpty();      // else nobody has said yet who they are: that comes from the login then
        JSONObject l = own(who);
        if (l == null) return null;
        Tv.Person p = null;
        for (Tv.Person x : tv.people()) if (x.id == who) p = x;
        try {
            JSONObject b = new JSONObject(l.toString()).put("device", device());
            if (known && p != null) b.put("who", "" + who).put("face", p.face).put("color", p.color);
            JSONObject o = ask(calls, f.at, "POST", "/v1/setup", b, 8000);
            in(f, o.optString("token"));
            String is = o.optString("who", "" + who);
            // The home calls the person like the login. When the two differ here, the person's name counts, before anything is compared.
            if (known && p != null && !p.name.equals(l.optString("name"))) {
                JSONObject s = sync(0, new ArrayList<>());
                JSONArray set = s.getJSONArray("set");
                for (int i = 0; i < set.length(); i++) if (set.getJSONObject(i).optString("k").equals("person|" + is))
                    sync(s.optLong("rev"), Collections.singletonList(new Records.Rec("person|" + is, set.getJSONObject(i).optLong("t") + 1, Records.text(set.getJSONObject(i).getJSONObject("v").put("name", p.name)))));
            }
            return is;
        } catch (JSONException e) { throw new IOException(e);
        } catch (Http.Refused e) {
            if (e.code == 403) { f.fresh = false; throw new No("own", "Somebody was faster: that home has an account now. Sign in there."); }
            if (e.code != 404 && e.code != 401 || joined()) throw e;
            join(f, "");                                            // a home from before there was this: the login goes there after the lists
            return "" + who;
        }
    }

    /** The admin has a password here, for the first account of a home. */
    boolean known() { return own(tv.admin()) != null; }

    /** The passwords that people here made before there was a home. What the home has counts. */
    private void bring() throws IOException {
        java.util.Map<String, JSONObject> all = tv.db.keptAll("login|");
        if (all.isEmpty() || !joined()) return;
        java.util.Map<Integer, String> there = logins();
        for (java.util.Map.Entry<String, JSONObject> e : all.entrySet()) {
            int who = Integer.parseInt(e.getKey().substring(6));
            if (!there.containsKey(who)) try { call(calls, MINE, "PUT", "/v1/logins/" + who, e.getValue(), 8000); }
            catch (Http.Refused x) { if (x.code == 401 || x.code >= 500) throw x; Tv.log("a login the home does not take", x); }
            own(who, null);
        }
    }

    /** Who can sign in, by the number of the person. */
    java.util.Map<Integer, String> logins() throws IOException {
        java.util.Map<Integer, String> m = new java.util.HashMap<>();
        if (!joined()) { for (java.util.Map.Entry<String, JSONObject> e : tv.db.keptAll("login|").entrySet()) m.put(Integer.parseInt(e.getKey().substring(6)), e.getValue().optString("name")); return m; }
        try {
            JSONArray a = new JSONArray(call(calls, MINE, "GET", "/v1/logins", null, 8000));
            for (int i = 0; i < a.length(); i++) m.put(Integer.parseInt(a.getJSONObject(i).optString("who", "-1")), a.getJSONObject(i).optString("name"));
        } catch (JSONException | NumberFormatException e) { throw new IOException("not an answer", e); }
        return m;
    }
    /** Makes or changes what somebody signs in with. */
    void login(int who, String name, String password) throws IOException {
        try {
            JSONObject l = Login.make(name, password);
            if (joined()) { call(calls, MINE, "PUT", "/v1/logins/" + who, l, 8000); return; }
            for (java.util.Map.Entry<Integer, String> e : logins().entrySet()) if (e.getKey() != who && plain(e.getValue()).equals(plain(name))) throw new No("name", "Somebody else has that name already.");
            own(who, l);
        }
        catch (JSONException | java.security.GeneralSecurityException e) { throw new IOException(e); }
        catch (Http.Refused e) { throw refused(e); }
    }
    void logout(int who) throws IOException { own(who, null); if (joined()) try { call(calls, MINE, "DELETE", "/v1/logins/" + who, null, 8000); } catch (Http.Refused e) { if (e.code != 404) throw refused(e); } }
    private static IOException refused(Http.Refused e) { return e.code == 409 ? new No("name", "Somebody else has that name already.") : e.code == 403 ? new No("admin", "Only a device of the admin can change that.") : e.code == 404 ? new No("old", "That LectusPlay Home is too old for this. Update it first.") : e; }

    private void in(Found f, String key) throws IOException {
        if (key.length() != 64) throw new IOException("no token");
        synchronized (records) { records.forget(); records.ahead = f.ahead; }
        away = false;
        same = 0;
        HomeWays.forget(own.edit()).putBoolean("proves", f.proof && !f.at.equals(HomeHere.own(tv))).putString("ways.own", new JSONArray().put(f.at).toString()).putString("home", f.id).putString("name", f.name).putString("at", f.at).putLong("ahead", records.ahead).putBoolean("web", f.web).remove("same").remove("removed").putString("token", key).commit();
        token = key;
    }

    // ---------------------------------------------------------------- this TV as the home. Off the screen's thread.

    /** Starts it and joins it. Null when all is well, else the home where somebody has to type first: a password for its first account, or theirs, since the key of this TV is gone. */
    Found settle() throws IOException {
        HomeHere.start(tv);
        Found f = itself();
        try {
            if (f.fresh) { if (setUp(f) == null) return f; }
            else if (f.id.equals(own.getString("here.home", "")) && !own.getString("here.key", "").isEmpty()) in(f, own.getString("here.key", ""));
            else return f;
            meet();
        } catch (No | Http.Refused e) {
            // Somebody was faster on its page, or took this TV out of it.
            if (e instanceof Http.Refused && ((Http.Refused) e).code != 401) throw e;
            token = "";
            own.edit().remove("token").remove("here.key").commit();
            f.fresh = false;
            return f;
        }
        return null;
    }

    /** The home on this TV. */
    Found itself() throws IOException {
        Found f = hello(HomeHere.own(tv), 3000);
        if (f == null) throw new No("here", HomeHere.why().isEmpty() ? "LectusPlay Home did not start. Try again." : HomeHere.why());
        return f;
    }

    /** This TV is not the home any more. It keeps its key: when it is the home again, nobody else could let it in. */
    void unsettle() {
        if (here()) {
            String key = token, id = id();
            token = "";
            Http.drop(calls);
            end();
            own.edit().putString("here.home", id).putString("here.key", key).remove("ways").remove("ways.own").remove("ways.mark").remove("proves").remove("token").remove("home").remove("at").remove("name").remove("same").remove("removed").commit();
            asks = new ArrayList<>();
            synchronized (records) { records.forget(); }
        }
        HomeHere.stop(tv);
        tv.changed();
    }

    /** The home on this TV answers again. */
    void back() { if (front && here()) now(); }

    /** The first exchange: people, lists and all that. Services come after it, since they take a while. Off the screen's thread. */
    void meet() throws IOException {
        Work w = begin();
        IOException[] no = {null};
        java.util.concurrent.CountDownLatch done = new java.util.concurrent.CountDownLatch(1);
        w.run(() -> { try { turn(false); bring(); } catch (IOException e) { no[0] = e; } catch (RuntimeException e) { no[0] = new IOException(e); } finally { done.countDown(); } poke(300); });
        try { if (!done.await(120, TimeUnit.SECONDS)) throw new IOException("too slow"); } catch (InterruptedException e) { Thread.currentThread().interrupt(); }
        if (no[0] != null) throw no[0];
    }

    /** This TV goes on by itself, with all it has. */
    void leave() {
        String key = token, at = at(), me = me();
        token = "";
        Http.drop(calls);
        end();
        own.edit().remove("ways").remove("ways.own").remove("ways.mark").remove("proves").remove("token").remove("home").remove("at").remove("name").remove("same").remove("removed").commit();
        asks = new ArrayList<>();
        // Home is told if it can be; the other devices can let this one go too.
        new Thread(() -> {
            synchronized (records) { if (!joined()) records.forget(); }
            try (Response r = Http.call(new Request.Builder().url(HomeWays.base(at) + "/v1/devices/" + me).header("User-Agent", Http.NAME).header("Authorization", "Bearer " + key).delete().build(), 6000).execute()) { Tv.log("left home, " + r.code(), null); }
            catch (IOException | RuntimeException e) { Tv.log("leaving home", e); }
        }, "home leave").start();
    }

    private void gone() {
        token = "";
        synchronized (records) { records.forget(); }
        end();                                                      // somebody may join again, with a new one
        own.edit().remove("token").remove("same").putBoolean("removed", true).commit();
        asks = new ArrayList<>();
        tell(w -> w.asks(new ArrayList<>()));
        tv.changed();
    }

    // ---------------------------------------------------------------- the other devices. Off the screen's thread.

    Code code() throws IOException {
        JSONObject o = ask("POST", "/v1/code", new JSONObject());
        Code c = new Code();
        c.digits = o.optString("code"); c.until = SystemClock.elapsedRealtime() + 270000;
        c.link = o.optString("key").isEmpty() ? "" : HomeWays.base(here() ? out(at()) : o.optString("at", at())) + "/j#" + o.optString("key");
        return c;
    }

    List<Device> devices() throws IOException {
        List<Device> l = new ArrayList<>();
        try {
            JSONArray a = new JSONArray(call(calls, MINE, "GET", "/v1/devices", null, 8000));
            for (int i = 0; i < a.length(); i++) {
                JSONObject o = a.getJSONObject(i);
                Device d = new Device();
                d.id = o.optString("id"); d.name = o.optString("name"); d.kind = o.optString("kind"); d.seen = o.optLong("seen") - records.ahead; d.here = d.id.equals(me());
                l.add(d);
            }
        } catch (JSONException e) { throw new IOException(e); }
        catch (Http.Refused e) { if (e.code == 401) gone(); throw e; }
        Collections.sort(l, (a, b) -> a.here != b.here ? a.here ? -1 : 1 : a.name.compareToIgnoreCase(b.name));
        return l;
    }

    void letGo(Device d) throws IOException { try { call(calls, MINE, "DELETE", "/v1/devices/" + d.id, null, 8000); } catch (Http.Refused e) { if (e.code != 404) throw e; } }

    /** False when the question was over already. */
    boolean let(Ask a, boolean in) throws IOException {
        shown.add(a.id);
        List<Ask> l = new ArrayList<>();
        for (Ask x : asks) if (!x.id.equals(a.id)) l.add(x);
        asks = l;
        try { ask("POST", "/v1/ask/" + a.id, new JSONObject().put("ok", in)); return true; }
        catch (JSONException e) { throw new IOException(e); }
        catch (Http.Refused e) { if (e.code == 404) return false; throw e; }
    }
    /** This question was answered or put away here. It is still in Settings, Your devices, as long as it is open. */
    void put(Ask a) { shown.add(a.id); }
    boolean wasPut(Ask a) { return shown.contains(a.id); }

    /** The switch "Notifications". */
    boolean tells() { return own.getBoolean("notify", true); }
    void tells(boolean on) { own.edit().putBoolean("notify", on).apply(); }
    /** Home knows who came; one of 0.2.0 or before does not. */
    boolean knowsWhoCame() { return last > 0; }
    /** Who joined after this one is news. */
    private volatile long last;

    // ---------------------------------------------------------------- while the app is in front

    /** What runs from the moment the app comes to the front until it goes: one thread for the lists, one that waits for news. */
    private final class Work {
        private final java.util.concurrent.ScheduledThreadPoolExecutor lists = new java.util.concurrent.ScheduledThreadPoolExecutor(1, r -> {
            Thread t = new Thread(() -> { android.os.Process.setThreadPriority(android.os.Process.THREAD_PRIORITY_BACKGROUND); r.run(); }, "home");
            t.setDaemon(true);
            return t;
        });
        private volatile boolean over;
        private java.util.concurrent.ScheduledFuture<?> soon;
        private int tries;
        private boolean greeted;
        private Thread news;

        Work() { lists.setRemoveOnCancelPolicy(true); }

        void run(Runnable r) { try { lists.execute(() -> { try { r.run(); } catch (RuntimeException e) { android.util.Log.w("Couch", "home", e); } }); } catch (java.util.concurrent.RejectedExecutionException e) { Tv.log("home is closing", e); } }

        /** The earlier of two wishes counts. */
        synchronized void in(long ms) {
            if (over || soon != null && !soon.isDone() && soon.getDelay(TimeUnit.MILLISECONDS) <= ms) return;
            if (soon != null) soon.cancel(false);
            try { soon = lists.schedule(this::once, ms, TimeUnit.MILLISECONDS); } catch (java.util.concurrent.RejectedExecutionException e) { Tv.log("home is closing", e); }
        }

        private void once() {
            synchronized (this) { soon = null; }
            if (over || !joined()) return;
            try {
                turn(true);
                bring();
                tries = 0;
                greet();
                listen();
            } catch (Http.Refused e) {
                if (e.code == 401) { gone(); return; }
                failed(e);
            } catch (IOException e) { failed(e);
            } catch (RuntimeException e) { android.util.Log.w("Couch", "home", e); failed(e); }
        }

        /** Once, and again after it was away: an update may have brought the web app. */
        private void greet() {
            if (greeted) return;
            try {
                Found f = hello(ways.reach(), 3000);
                if (f == null || !joined() || !f.id.equals(id())) return;
                greeted = true;
                if (!here()) ways.greeted(f.proof);
                HomeFilms.met(tv, f.library);
                if (f.web == web()) return;
                own.edit().putBoolean("web", f.web).apply();
                tv.changed();
            } catch (IOException e) { Tv.log("no word from home about itself", e); }
        }

        private void failed(Exception e) {
            Tv.log("home does not answer", e);
            greeted = false;
            if (over) return;
            if (!away) { away = true; tv.changed(); }
            if ((++tries == 2 || tries == 8) && !here() && !tv.watching.getAsBoolean()) elsewhere();
            in(Math.min(60000, 2500L << Math.min(5, tries)));
        }

        /** Its computer may have got another address. */
        private void elsewhere() {
            Search s = new Search();
            s.run();
            for (Found f : s.found) if (f.id.equals(id()) && !f.at.equals(at()) && (!ways.proves() || ways.meets(f.at))) { ways.also(f.at); own.edit().putString("at", f.at).apply(); in(0); return; }
        }

        private synchronized void listen() {
            if (over || news != null && news.isAlive()) return;
            news = new Thread(this::hear, "home news");
            news.setDaemon(true);
            news.start();
        }

        /** Home answers as soon as something is new. When it does not answer at all, the lists' thread finds out why. */
        private void hear() {
            while (!over && joined() && !away) {
                long began = SystemClock.elapsedRealtime(), rev = Math.max(0, records.rev()), shelf = HomeFilms.shelf > 0 ? HomeFilms.shelf : HomeFilms.had(tv);
                try {
                    final int whose = tv.who();
                    StringBuilder known = new StringBuilder();
                    for (Ask a : asks) known.append(known.length() > 0 ? "," : "").append(a.id);
                    JSONObject o = ask(waits, MINE, "GET", "/v1/wait?since=" + rev + "&came=" + (last > 0 ? last : "") + "&library=" + shelf + "&recordings=" + tv.tapes.mark + "&who=" + whose + tv.rooms.since() + (ways.proves() ? "&at=" + ways.mark() + "&tailscale=" + (HomeWays.tailscale() ? "on" : "none") : "") + "&known=" + known, null, 40000);
                    if (over) return;
                    ways.learn(o);
                    boolean room = o.optJSONObject("together") != null;
                    if (room) { tv.rooms.take(o.optJSONObject("together"), whose); nap(20); }
                    if (o.optLong("library") > 0) HomeFilms.changed(tv, o.optLong("library"));
                    if (o.optLong("recordings") > 0) tv.tapes.changed(o.optLong("recordings"));
                    tv.tapes.needs(o.optJSONArray("needs"));
                    asked(o.optJSONArray("asks"));
                    last = o.optLong("last");
                    JSONArray came = o.optJSONArray("came");
                    for (int i = 0; came != null && i < came.length(); i++) {
                        final JSONObject c = came.optJSONObject(i);
                        if (c != null) tell(w -> w.came(c.optString("name"), c.optString("kind")));
                    }
                    if (o.optLong("rev") != rev) {
                        checked = 0;
                        in(0);
                        for (int i = 0; i < 40 && !over && records.rev() == rev; i++) nap(100);
                    } else if (!room && SystemClock.elapsedRealtime() - began < 500) nap(1000);      // never in circles
                } catch (IOException | RuntimeException e) {
                    if (over) return;
                    nap(1000);
                    checked = 0;
                    synchronized (this) { news = null; }             // it begins again when Home has answered
                    in(0);
                    return;
                }
            }
        }

        private void asked(JSONArray a) {
            List<Ask> l = new ArrayList<>();
            for (int i = 0; a != null && i < a.length(); i++) {
                JSONObject o = a.optJSONObject(i);
                if (o == null) continue;
                Ask q = new Ask();
                q.id = o.optString("ask"); q.name = o.optString("name"); q.kind = o.optString("kind"); q.match = o.optString("match");
                l.add(q);
            }
            boolean other = l.size() != asks.size();
            for (int i = 0; !other && i < l.size(); i++) other = !l.get(i).id.equals(asks.get(i).id);
            asks = l;
            if (other) tell(w -> w.asks(l));
        }

        void close() {
            over = true;
            synchronized (this) { if (soon != null) soon.cancel(false); }
            Http.drop(waits);
            // What was seen last still goes out, if Home is there.
            if (joined() && !away) try { lists.execute(() -> { try { if (joined() && records.waiting()) turn(false); } catch (IOException | RuntimeException e) { Tv.log("the last to home", e); } }); } catch (java.util.concurrent.RejectedExecutionException ignored) { }
            lists.shutdown();
        }
    }

    private interface Tell { void to(Watcher w); }
    private void tell(Tell t) { tv.main.post(() -> { Watcher w = watcher; if (w != null) t.to(w); }); }

    private static void nap(long ms) { try { Thread.sleep(ms); } catch (InterruptedException e) { Thread.currentThread().interrupt(); } }

    private synchronized Work begin() { if (work == null) work = new Work(); return work; }
    private synchronized void end() { if (work != null) work.close(); work = null; }

    /** The app is in front. The start itself comes first. */
    void start(Watcher w) {
        watcher = w;
        front = true;
        checked = 0;
        tv.prefs.registerOnSharedPreferenceChangeListener(kept);
        tv.watch(changed);
        if (joined()) begin().in(1500);
        if (!asks.isEmpty()) tell(x -> x.asks(asks));
    }
    void stop(Watcher w) {
        if (watcher != w) return;
        watcher = null;
        front = false;
        next(null);
        tv.prefs.unregisterOnSharedPreferenceChangeListener(kept);
        tv.unwatch(changed);
        end();
    }
    /** Another network, or a VPN that went on or off. */
    void net() { if (front && joined()) { away = false; begin().in(1500); } }
    /** Somebody pressed the button. */
    void now() { checked = 0; if (joined()) begin().in(0); }

    private void poke(long ms) { Work w = work; if (w != null && front && joined() && !quiet.get()) w.in(ms); }
    /** Set on the thread that writes what came from Home: that is no news. */
    private final ThreadLocal<Boolean> quiet = new ThreadLocal<Boolean>() { @Override protected Boolean initialValue() { return false; } };

    private final Runnable changed = () -> poke(1200);
    private final SharedPreferences.OnSharedPreferenceChangeListener kept = (p, k) -> {
        if (k == null) return;
        if (k.equals("who")) sat();
        if (k.equals("who") || k.startsWith("bells:") || k.equals("people") || k.equals("last") || k.equals("audiolang") || k.equals("subsize") || k.equals("chorder")) poke(1000);
    };

    private void sat() { records.person = true; }

    // ---------------------------------------------------------------- keeping in step

    /** When Home was asked last, so that a quiet evening makes no calls but the one that waits. */
    private volatile long checked;

    /** One exchange, both ways. Only ever on the lists' thread. */
    private void turn(boolean services) throws IOException { synchronized (records) { if (joined()) exchange(services); } }

    private void exchange(boolean services) throws IOException {
        quiet.set(true);
        records.went = false;
        try {
            boolean first = records.first();
            if (first) {
                busy = true;
                records.begin();
                long rev = 0;
                for (boolean more = true; more; ) {
                    JSONObject o = sync(rev, new ArrayList<>());
                    records.take(o.optJSONArray("set"), new ArrayList<>(), false);
                    rev = o.optLong("rev");
                    more = o.optBoolean("more");
                }
                records.join();
                records.apply();
                records.drain();
                records.settle();
                records.rev(rev);
                settled = tv.catalog;
            }
            if (records.person) records.apply();
            records.drain();
            List<Records.Rec> l = records.toSend();
            long rev = records.rev();
            boolean called = first || !l.isEmpty() || away || checked == 0, ask = called;
            for (int i = 0; ask && i < 1000; i++) {
                JSONObject o = sync(rev, l);
                long now = o.optLong("rev");
                records.take(o.optJSONArray("set"), l, true);
                records.sent(l);
                if (now < rev) records.sendAll();                    // it was put back from an older copy
                records.rev(rev = now);
                l = records.toSend();
                ask = o.optBoolean("more") || !l.isEmpty();
            }
            checked = SystemClock.elapsedRealtime();
            if (settled != tv.catalog && tv.ready) { settled = tv.catalog; records.settle(); }
            records.apply();
            if (called && !records.waiting()) { same = System.currentTimeMillis(); own.edit().putLong("same", same).putLong("ahead", records.ahead).apply(); }
            if (away) { away = false; tv.changed(); }
            if (records.lined) { records.lined = false; tv.lined(); }
            if (records.went) tell(Watcher::went);
            if (services) records.install();
        } finally { quiet.set(false); busy = false; }
    }
    private JSONObject sync(long since, List<Records.Rec> l) throws IOException {
        try {
            JSONArray set = new JSONArray();
            for (Records.Rec r : l) set.put(new JSONObject().put("k", r.k).put("t", r.t).put("v", r.v == null ? JSONObject.NULL : new JSONObject(r.v)));
            long began = System.currentTimeMillis();
            JSONObject o = ask(calls, MINE, "POST", "/v1/sync", new JSONObject().put("since", since).put("set", set), 20000);
            if (!o.has("rev") || o.optJSONArray("set") == null) throw new IOException("not an answer");
            if (o.optLong("now") > 0) records.ahead = o.optLong("now") - (began + System.currentTimeMillis()) / 2;
            return o;
        } catch (JSONException e) { throw new IOException(e); }
    }

    /** Somebody took a service out on this TV. */
    void removed(TvDb.Service s) { if (joined()) records.removed(s.sid); }

    // ---------------------------------------------------------------- the player

    private String playing = "";
    /** False when a film stands where it was told last: a paused TV must not call back somebody who went on watching elsewhere. */
    boolean moved(TvDb.Watched w) {
        String now = w.key + " " + w.pos + " " + w.done;
        if (joined() && now.equals(playing)) return false;
        playing = now;
        return true;
    }

    /** While something plays, its place is told every 10 s. */
    void next(Runnable r) {
        if (next != null) tv.main.removeCallbacks(next);
        next = joined() ? r : null;
        if (next != null) tv.main.postDelayed(next, 10000);
    }
}
