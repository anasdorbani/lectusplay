package dev.couch.browser;

import android.content.Context;
import android.media.AudioManager;
import android.os.SystemClock;
import android.view.KeyEvent;
import android.view.View;
import android.view.inputmethod.EditorInfo;
import android.widget.EditText;

import androidx.media3.common.util.UnstableApi;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.FutureTask;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;

/** What the phone can do here: press keys, find and play titles, type, and open places. It may do what the remote may do, and nothing more. */
@UnstableApi final class Handset {
    private final MainActivity app;
    private final Tv tv;
    private final AudioManager sound;
    /** The phone gets a number for each picture; the addresses can hold a login and stay here. */
    private final Map<String, String> pictures = new LinkedHashMap<String, String>(64, 0.75f, true) {
        @Override protected boolean removeEldestEntry(Map.Entry<String, String> e) { return size() > 1500; }
    };

    Handset(MainActivity app) { this.app = app; tv = app.tv; sound = (AudioManager) app.getSystemService(Context.AUDIO_SERVICE); }

    /** The phone has the same colours as the TV. */
    static byte[] painted(byte[] page) {
        String[] c = new String[6];
        int[] v = {Ui.HI, Ui.ON, Ui.LINE, Ui.RAISED, Ui.BUTTON, Ui.DIM};
        for (int i = 0; i < 6; i++) c[i] = String.format(java.util.Locale.US, "#%06x", v[i] & 0xFFFFFF);
        return new String(page, java.nio.charset.StandardCharsets.UTF_8).replace("--a:#7c3aed;--o:#ffffff;--l:#a375f2;--r:#1b0d34;--b:#32175f;--d:#b5adc3", "--a:" + c[0] + ";--o:" + c[1] + ";--l:" + c[2] + ";--r:" + c[3] + ";--b:" + c[4] + ";--d:" + c[5]).getBytes(java.nio.charset.StandardCharsets.UTF_8);
    }

    private interface Job<T> { T run() throws JSONException; }
    /** Does something on the screen's thread and waits for it. */
    private <T> T here(Job<T> j) throws JSONException {
        FutureTask<T> f = new FutureTask<>(j::run);
        tv.main.post(f);
        try { return f.get(4, TimeUnit.SECONDS); }
        catch (ExecutionException e) { if (e.getCause() instanceof JSONException) throw (JSONException) e.getCause(); Tv.log("handset", (Exception) e.getCause()); throw new JSONException("not done"); }
        catch (InterruptedException | TimeoutException e) { f.cancel(false); throw new JSONException("busy"); }
    }

    /** Text or the bytes of a picture; null when there is no such thing. */
    Object answer(String path, Map<String, String> f) throws JSONException {
        switch (path) {
            case "/state": return here(this::state).toString();
            case "/home": return closed() ? "{}" : home().toString();
            case "/find": return closed() ? "{\"groups\":[]}" : find(f.get("q")).toString();
            case "/about": return closed() ? null : about(f.get("key"));
            case "/pic": { String url; synchronized (pictures) { url = pictures.get(String.valueOf(f.get("id"))); } return url == null ? null : app.pics.bytes(url, 360); }
            case "/do": return here(() -> act(f));
            default: return null;
        }
    }

    /** While the TV asks who is there or for the PIN, the phone is only a remote. */
    private boolean closed() throws JSONException { return here(() -> asking()); }
    private boolean asking() { View s = app.screen(); return s instanceof WhoScreen || s instanceof PersonScreen || s instanceof WelcomeScreen || s instanceof SmallScreens.Pin || s instanceof TimeUpScreen || tv.locked(); }

    private String picture(String url) {
        if (url == null || url.isEmpty()) return "";
        String id = Integer.toHexString(url.hashCode()) + Integer.toHexString((url + "x").hashCode());
        synchronized (pictures) { pictures.put(id, url); }
        return id;
    }

    // ---------------------------------------------------------------- what the phone shows

    private JSONObject state() throws JSONException {
        View s = app.screen();
        JSONObject o = new JSONObject().put("tv", !tv.services.isEmpty()).put("page", app.where()).put("vol", !sound.isVolumeFixed()).put("part", app.want() == null ? "" : app.want().part);
        long left = PlayerScreen.sleepAt - System.currentTimeMillis();
        o.put("sleep", left > 0 ? (left + 59999) / 60000 : 0);
        Status st = tv.status;
        if (st != null && !st.over) o.put("busy", st.stopped ? st.live() : "Updating, " + Math.round(st.all() * 100) + "%");
        long when = 0;
        for (TvDb.Service v : tv.services) if (!v.off) when = Math.max(when, v.updated);
        if (when > 0) o.put("updated", String.valueOf(MainActivity.ago(when)));
        if (s instanceof PersonScreen) o.put("field", field());     // a name may be typed here
        if (asking()) return o;
        if (s instanceof PlayerScreen) { JSONObject n = ((PlayerScreen) s).tell(); if (n != null) o.put("now", n.put("pic", picture(n.optString("pic")))); }
        o.put("field", field());
        List<TvDb.Watched> l = going(1);
        if (!l.isEmpty()) o.put("last", l.get(0).title);
        Item c = lastChannel();
        if (c != null) o.put("lastch", c.name);
        return o;
    }

    /** Where words are wanted on the TV right now, or null. */
    private JSONObject field() throws JSONException {
        PhonePage.Want w = app.want();
        if (w != null && w.typed != null) return new JSONObject().put("id", "w" + System.identityHashCode(w)).put("label", w.title).put("text", w.text).put("url", w.url).put("now", true);
        View s = app.screen(), f = app.focused();
        if (s instanceof Typing.Asks && ((Typing.Asks) s).label() != null) return new JSONObject().put("id", "s" + System.identityHashCode(s)).put("label", ((Typing.Asks) s).label()).put("text", ((Typing.Asks) s).words());
        if (!(f instanceof EditText)) return null;
        EditText t = (EditText) f;
        boolean secret = LoginForm.SECRET.equals(t.getTag()) || t.getTransformationMethod() instanceof android.text.method.PasswordTransformationMethod;
        return new JSONObject().put("id", "e" + System.identityHashCode(t)).put("label", t.getContentDescription() != null ? t.getContentDescription() : "Type on the TV").put("text", secret ? "" : t.getText().toString()).put("url", true).put("secret", secret);
    }

    private JSONObject card(Item t, String sub, float part) throws JSONException {
        return new JSONObject().put("key", t.key()).put("title", t.name).put("sub", sub).put("live", t.kind == Item.LIVE).put("part", part).put("pic", picture(tv.db.more(t.id)[0]));
    }
    private JSONArray cards(List<Item> l, int most) throws JSONException {
        JSONArray a = new JSONArray();
        for (Item t : l) if (tv.ok(t) && a.length() < most) a.put(t.kind == Item.LIVE ? channel(t) : card(t, t.year > 0 ? "" + t.year : "", 0));
        return a;
    }
    private JSONObject channel(Item t) throws JSONException {
        long n = System.currentTimeMillis();
        List<TvDb.Show> l = tv.shows(t, n, n + 1);
        TvDb.Show s = l.isEmpty() ? null : l.get(0);
        return card(t, s == null ? "" : s.title, s == null ? 0 : (n - s.start) / (float) Math.max(1, s.stop - s.start));
    }

    private List<TvDb.Watched> going(int most) {
        List<TvDb.Watched> l = new ArrayList<>();
        java.util.Set<Object> had = new java.util.HashSet<>();
        for (TvDb.Watched w : tv.db.recent(tv.who(), 60)) {
            if (l.size() >= most) break;
            if (w.kind == Item.LIVE && w.len == 0 || !had.add(w.whole())) continue;
            Item t = tv.catalog.head(tv.catalog.get(w.whole()));
            if (t != null && t.kind != Item.LIVE && !had.add(t) || w.done && w.kind != Item.SERIES) continue;
            if (t == null || tv.ok(t)) l.add(w);
        }
        return l;
    }

    private Item lastChannel() {
        View s = app.screen();
        String here = s instanceof PlayerScreen ? ((PlayerScreen) s).key() : "";
        for (TvDb.Watched w : tv.db.recent(tv.who(), 30)) {
            Item t = w.kind == Item.LIVE ? tv.catalog.head(tv.catalog.get(w.key)) : null;
            if (t != null && tv.ok(t) && !t.key().equals(here)) return t;
        }
        return null;
    }

    private static String left(TvDb.Watched w) { return w.pos > 30 && !w.done && w.len > 0 ? (w.sub == null || w.sub.isEmpty() ? "" : w.sub + ", ") + Tv.minutes(w.left()) + " left" : w.sub == null ? "" : w.sub; }

    private JSONObject home() throws JSONException {
        JSONArray going = new JSONArray();
        List<Item> seen = new ArrayList<>(), mine = new ArrayList<>();
        for (TvDb.Watched w : going(14)) {
            going.put(new JSONObject().put("key", w.key).put("way", "resume").put("title", w.title).put("sub", left(w)).put("live", false).put("part", w.len > 0 && !w.done ? w.pos / (float) w.len : 0).put("pic", picture(w.icon)));
            Item t = tv.catalog.head(tv.catalog.get(w.parent == null || w.parent.isEmpty() ? w.key : w.parent));
            if (t != null) seen.add(t);
        }
        for (TvDb.Saved s : tv.db.saved(tv.who(), TvDb.MINE)) { Item t = tv.catalog.head(tv.catalog.get(s.key)); if (t != null) mine.add(t); }
        return new JSONObject().put("going", going).put("channels", cards(tv.favourites(), 30)).put("mine", cards(mine, 40))
                .put("movies", cards(app.discover.forYou(seen, Item.MOVIE), 20)).put("shows", cards(app.discover.forYou(seen, Item.SERIES), 20));
    }

    private JSONObject find(String words) throws JSONException {
        String q = PhonePage.plain(words, 200).trim();
        JSONArray groups = new JSONArray();
        JSONObject o = new JSONObject().put("groups", groups);
        if (q.isEmpty()) return o;
        Catalog.Found r = tv.catalog.search(q, 7, 80);
        if (r.instead != null) o.put("instead", r.instead);
        byte[] kinds = {Item.SERIES, Item.MOVIE, Item.LIVE};
        String[] names = {"Shows", "Movies", "Channels"};
        List<JSONObject> l = new ArrayList<>();
        int[] place = new int[3];
        for (int k = 0; k < 3; k++) {
            JSONArray a = new JSONArray();
            place[k] = 999;
            List<Catalog.Hit> all = new ArrayList<>(r.hits);
            all.addAll(r.others);
            for (int i = 0; i < all.size() && a.length() < 12; i++) {
                Item t = all.get(i).item;
                if (t.kind != kinds[k] || !tv.ok(t)) continue;
                if (a.length() == 0) place[k] = i;
                a.put(t.kind == Item.LIVE ? channel(t) : card(t, Tv.facts(t), 0));
            }
            l.add(new JSONObject().put("name", names[k]).put("items", a));
        }
        for (int n = 0; n < 3; n++) { int best = 0; for (int k = 1; k < 3; k++) if (place[k] < place[best]) best = k; if (place[best] < 999) groups.put(l.get(best)); place[best] = 1000; }      // the kind with the closest name first
        return o;
    }

    private Item item(String key) { Item t = key == null ? null : tv.catalog.head(tv.catalog.get(key)); return t != null && tv.ok(t) ? t : null; }

    private String about(String key) throws JSONException {
        Item t = item(key);
        if (t == null) return null;
        String play = "Play";
        if (t.kind == Item.LIVE) play = "Watch";
        else for (TvDb.Watched w : tv.db.recent(tv.who(), 400)) if (t.kind == Item.SERIES ? t.key().equals(w.parent) : t.key().equals(w.key)) { play = w.done && t.kind == Item.MOVIE ? "Play again" : w.done ? "Next episode" : "Continue"; break; }
        JSONObject o = t.kind == Item.LIVE ? channel(t) : card(t, Tv.meta(t), 0);
        return o.put("story", t.kind == Item.LIVE ? "" : BrowseScreen.plotOf(tv.db.more(t.id)[3])).put("play", play).put("saved", tv.db.has(tv.who(), t.kind == Item.LIVE ? TvDb.FAV : TvDb.MINE, t.key())).toString();
    }

    // ---------------------------------------------------------------- what the phone does

    private static int code(String k) {
        switch (String.valueOf(k)) {
            case "up": return KeyEvent.KEYCODE_DPAD_UP;
            case "down": return KeyEvent.KEYCODE_DPAD_DOWN;
            case "left": return KeyEvent.KEYCODE_DPAD_LEFT;
            case "right": return KeyEvent.KEYCODE_DPAD_RIGHT;
            case "ok": return KeyEvent.KEYCODE_DPAD_CENTER;
            case "back": return KeyEvent.KEYCODE_BACK;
            case "menu": return KeyEvent.KEYCODE_MENU;
            case "playpause": return KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE;
            case "rew": return KeyEvent.KEYCODE_MEDIA_REWIND;
            case "fwd": return KeyEvent.KEYCODE_MEDIA_FAST_FORWARD;
            case "prev": return KeyEvent.KEYCODE_MEDIA_PREVIOUS;
            case "next": return KeyEvent.KEYCODE_MEDIA_NEXT;
            case "subs": return KeyEvent.KEYCODE_CAPTIONS;
            case "sound": return KeyEvent.KEYCODE_MEDIA_AUDIO_TRACK;
            case "record": return KeyEvent.KEYCODE_MEDIA_RECORD;
            default: return 0;
        }
    }

    private static int number(String s, int most) { try { return Math.max(0, Math.min(most, Integer.parseInt(s))); } catch (NumberFormatException e) { return 0; } }

    /** Answers with something to read, or nothing. */
    private String act(Map<String, String> f) {
        String what = String.valueOf(f.get("what")), key = f.get("key");
        View s = app.screen();
        PlayerScreen player = s instanceof PlayerScreen ? (PlayerScreen) s : null;
        if (what.equals("key")) {
            if ("louder".equals(key) || "quieter".equals(key)) { sound.adjustStreamVolume(AudioManager.STREAM_MUSIC, "louder".equals(key) ? AudioManager.ADJUST_RAISE : AudioManager.ADJUST_LOWER, AudioManager.FLAG_SHOW_UI); return ""; }
            int k = code(key);
            if (k != 0) press(k, number(f.get("again"), 500), f.get("hold") != null);
            return "";
        }
        if (asking() && !(s instanceof PersonScreen && what.equals("text"))) return "Choose on the TV first.";
        if (what.equals("text")) return type(f.get("id"), PhonePage.plain(f.get("text"), 4000), f.get("done") != null);
        switch (what) {
            case "go": return go(String.valueOf(f.get("to")));
            case "stop": if (player != null) press(KeyEvent.KEYCODE_MEDIA_STOP, 0, false); return "";
            case "seek": if (player != null) player.to(number(f.get("to"), 360000) * 1000L); return "";
            case "list": if (player != null) player.shelf(true); return "";
            case "alike": if (player != null) player.alike(); return "";
            case "sleep": { int m = number(f.get("minutes"), 600); PlayerScreen.sleepAt = m == 0 ? 0 : System.currentTimeMillis() + m * 60000L; return m == 0 ? "" : "Stops in " + Tv.minutes(m * 60); }
            case "update": case "noupdate": if (!tv.isAdmin()) return "Only the admin does that"; if (what.equals("noupdate")) { for (TvDb.Service v : tv.services) tv.stop(v); return ""; } for (TvDb.Service v : tv.services) if (!v.off) tv.restart(v); return "";
            case "continue": { List<TvDb.Watched> l = going(1); if (l.isEmpty()) return "Nothing to continue yet"; app.resume(l.get(0)); return ""; }
            case "resume": for (TvDb.Watched w : tv.db.recent(tv.who(), 400)) if (w.key.equals(key)) { app.resume(w); return ""; } return "It is no longer there";
            case "lastchannel": { Item t = lastChannel(); if (t == null) return "No channel watched yet"; app.playTitle(t); return ""; }
        }
        Item t = item(key);
        if (t == null) return "It is no longer in your service";
        switch (what) {
            case "play": leave(t.kind == Item.SERIES); app.playTitle(t); return "";
            case "open": leave(true); app.openTitle(t); return "";
            case "save": app.save(t, t.kind == Item.LIVE ? TvDb.FAV : TvDb.MINE); return "";
        }
        return "";
    }

    /** Ends what plays, so that a page does not open on top of it. */
    private void leave(boolean yes) { if (yes && (app.screen() instanceof PlayerScreen || app.screen() instanceof MultiScreen)) app.pop(); }

    private String go(String to) {
        if (tv.services.isEmpty() && !to.matches("home|history|websites")) return "Add your TV service first";
        switch (to) {
            case "home": app.goHome(); break;
            case "live": app.showChannels(); break;
            case "movies": app.showBrowse(Item.MOVIE); break;
            case "shows": app.showBrowse(Item.SERIES); break;
            case "mylist": app.showMyList(); break;
            case "recordings": leave(true); app.showRecordings(); break;
            case "history": app.showHistory(); break;
            case "websites": app.showSites(); break;
            default: return "Not understood";
        }
        return "";
    }

    private String type(String id, String text, boolean done) {
        PhonePage.Want w = app.want();
        View s = app.screen(), f = app.focused();
        if (id == null) return "";
        if (w != null && w.typed != null && id.equals("w" + System.identityHashCode(w))) { w.text = text; w.typed.on(w.url || text.length() < 200 ? text : text.substring(0, 200), done); return ""; }
        if (s instanceof Typing.Asks && ((Typing.Asks) s).label() != null && id.equals("s" + System.identityHashCode(s))) { ((Typing.Asks) s).typed(text.length() < 200 ? text : text.substring(0, 200), done); return ""; }
        if (!(f instanceof EditText) || !id.equals("e" + System.identityHashCode(f))) return "The TV is not asking for this now";
        EditText t = (EditText) f;
        if (!t.getText().toString().equals(text)) { t.setText(text); t.setSelection(t.length()); }
        if (done) t.onEditorAction(EditorInfo.IME_ACTION_NEXT);
        return "";
    }

    /** One press, as if it came from the remote. Android moves the highlight itself only for keys from outside, so that is done here. */
    private void press(int k, int again, boolean hold) {
        View f = app.focused();
        if (k == KeyEvent.KEYCODE_BACK && app.leaving()) return;                    // the phone could not open the app again
        if (hold && f != null && f.isLongClickable()) { f.performLongClick(); return; }
        long t = SystemClock.uptimeMillis();
        boolean used = app.dispatchKeyEvent(new KeyEvent(t, t, KeyEvent.ACTION_DOWN, k, again));
        int way = k == KeyEvent.KEYCODE_DPAD_UP ? View.FOCUS_UP : k == KeyEvent.KEYCODE_DPAD_DOWN ? View.FOCUS_DOWN : k == KeyEvent.KEYCODE_DPAD_LEFT ? View.FOCUS_LEFT : k == KeyEvent.KEYCODE_DPAD_RIGHT ? View.FOCUS_RIGHT : 0;
        if (!used && way != 0) {
            f = app.focused();
            View n = f == null ? null : f.focusSearch(way);
            if (n != null && n != f) n.requestFocus(way); else if (f == null) app.focusScreen();
        }
        app.dispatchKeyEvent(new KeyEvent(t, SystemClock.uptimeMillis(), KeyEvent.ACTION_UP, k, 0));
    }
}
