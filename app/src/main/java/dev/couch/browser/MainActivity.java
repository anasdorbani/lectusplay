package dev.couch.browser;

import android.app.Activity;
import android.content.Context;
import android.content.res.ColorStateList;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.Color;
import android.graphics.Rect;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.os.Message;
import android.content.Intent;
import android.text.format.DateUtils;
import android.util.Log;
import android.util.Patterns;
import android.view.Gravity;
import android.view.KeyEvent;
import android.view.PixelCopy;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowManager;
import android.view.inputmethod.InputMethodManager;
import android.webkit.CookieManager;
import android.webkit.PermissionRequest;
import android.webkit.RenderProcessGoneDetail;
import android.webkit.WebChromeClient;
import android.webkit.WebResourceError;
import android.webkit.WebResourceRequest;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.ProgressBar;
import android.widget.TextView;

import androidx.webkit.WebViewCompat;
import androidx.webkit.WebViewFeature;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

@androidx.media3.common.util.UnstableApi
public class MainActivity extends Activity {
    /** The app, while it is on screen. */
    static MainActivity showing;
    private static final String DESKTOP_UA =
            "Mozilla/5.0 (X11; Linux x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/%s Safari/537.36";

    private final Handler main = new Handler(Looper.getMainLooper());
    private final ExecutorService worker = Executors.newSingleThreadExecutor();
    private final Runnable dropPill = this::hidePill;
    Store store;
    Ui ui;
    Brands brands;
    Tv tv;
    Pics pics;
    Online online;
    Discover discover;
    private Engine engine;
    /** The user chose this channel, so moving the highlight must not change it. */
    private boolean chosen;
    private final List<View> below = new ArrayList<>();
    private PhonePage phone;
    /** The QR code on the screen now, and the last one there was. */
    private ConnectScreen.Card card, lastCard;
    private final Runnable tvChanged = this::tvChanged;
    private String liveUrl, wantLive;
    private boolean liveReady, freshStart;
    private FrameLayout liveHolder;
    private String navScript;
    private FrameLayout root;
    private View screen;
    /** The large picture shown last. */
    Backdrop.Art art;
    /** The colour of what is on the screen now. */
    int ground() { return screen instanceof Page ? ((Page) screen).ground : Ui.INK; }
    SidePanel panel;
    private View focusBefore;
    private View pill;
    private WebView web;
    private WebView spare;
    private ProgressBar progress;
    private View fullscreen;
    private WebChromeClient.CustomViewCallback fullscreenDone;
    /** The menu lies open; a new page takes it over and closes it. An arrow is being held. */
    boolean menuOpen, held;
    private String blockedPopup;
    private long openedAt;

    // ---------------------------------------------------------------- lifecycle

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        getWindow().setBackgroundDrawable(new android.graphics.drawable.ColorDrawable(Ui.INK));      // the logo was only for the start
        store = new Store(this);
        ui = new Ui(this);
        Ui.theme(Tv.get(this).set("theme", ""));
        brands = new Brands(this);
        navScript = asset("tvnav.js");
        root = new FrameLayout(this);
        root.setBackgroundColor(Ui.INK);
        setContentView(root);
        edges();
        // The keyboard comes only when asked for, not over a QR code when the app comes back.
        getWindow().setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_ADJUST_PAN | WindowManager.LayoutParams.SOFT_INPUT_STATE_ALWAYS_HIDDEN);
        tv = Tv.get(this);
        tv.watching = () -> { Engine e = engine; return e != null && e.active(); };
        tv.marks.film = () -> { Engine e = engine; Play p = e == null ? null : e.play; return p != null && !p.live(); };
        pics = new Pics(this);
        online = tv.online;
        tv.discover = discover = new Discover(tv, getAssets());
        tv.watch(tvChanged);
        minutes = new Minutes(this);
        Recorder.tap = key -> {
            Engine e = engine;
            Play p = e == null ? null : e.play;
            return p != null && p.live() && p.key.equals(key) ? e.buffer() : null;
        };
        tv.ask(() -> { Recorder.restore(this, tv); return null; }, null);
        HomeHere.again(tv);
        Start.open(this, state != null);                          // Home, or a page that comes before it
        wantLast = screen instanceof HomeScreen && tv.on("startlast", false);
        tvChanged();
        if (state == null && tv.on("intro", true) && (android.os.Build.VERSION.SDK_INT < 26 || android.animation.ValueAnimator.areAnimatorsEnabled())) greet();
        if (state == null) main.postDelayed(() -> { if (!isDestroyed()) Updates.look(this, false); }, 6000);
    }

    // ---------------------------------------------------------------- a new version

    private Updates.Fresh fresh;
    private boolean updating;
    /** Says so on Home only: never over a film, a question or the opening. */
    void offer(Updates.Fresh f, boolean now) {
        fresh = f;
        if (updating || !now && (intro != null || panel != null || !(screen instanceof HomeScreen) || !below.isEmpty() || web != null || showing != this)) { main.removeCallbacks(offering); if (!updating) main.postDelayed(offering, 5000); return; }
        List<SidePanel.Item> l = new ArrayList<>();
        l.add(new SidePanel.Item("Update now", R.drawable.ic_reload, Tv.bytes(f.size), () -> update(f)).front());
        l.add(new SidePanel.Item("Later", R.drawable.ic_clock, null, () -> Updates.later(tv, f)));
        openPanel("LectusPlay " + f.version + " is ready", f.news.isEmpty() ? "Your lists and places stay" : android.text.TextUtils.join("\n", f.news), l);
    }
    private final Runnable offering = () -> { if (fresh != null && !isDestroyed()) offer(fresh, false); };

    private void update(Updates.Fresh f) {
        if (updating) return;
        if (!Updates.mayInstall(this)) {
            say("Turn on LectusPlay here, then come back", R.drawable.ic_info, 6000);
            try { startActivity(Updates.permission(this)); wantsUpdate = true; } catch (RuntimeException e) { say("Allow LectusPlay to install apps in the TV settings", R.drawable.ic_alert, 6000); }
            return;
        }
        updating = true;
        say("Getting LectusPlay " + f.version, R.drawable.ic_reload, 60000);
        new Thread(() -> {
            String bad = null;
            java.io.File apk = null;
            try { apk = Updates.fetch(getApplicationContext(), f, p -> { if (p % 5 == 0) main.post(() -> say("Getting LectusPlay " + f.version + ", " + p + "%", R.drawable.ic_reload, 60000)); }); }
            catch (java.io.IOException | RuntimeException e) { bad = "The update did not arrive whole. Try again."; }
            final java.io.File done = apk;
            final String why = bad;
            main.post(() -> {
                updating = false;
                if (isDestroyed()) return;
                if (why != null) { say(why, R.drawable.ic_alert, 5000); return; }
                say("Installing LectusPlay " + f.version, R.drawable.ic_reload, 20000);
                try { Updates.install(this, done, x -> say(x, R.drawable.ic_alert, 5000)); } catch (java.io.IOException | RuntimeException e) { say("The new version could not be installed", R.drawable.ic_alert, 5000); }
            });
        }, "update").start();
    }
    private boolean wantsUpdate;

    private Intro intro;
    private void sign(boolean away) { SideMenu.away = away; if (screen instanceof Page && ((Page) screen).menu != null) ((Page) screen).menu.sign(); }
    void greet() {
        boolean menu = !(screen instanceof Page) || ((Page) screen).menu != null;       // where the logo flies to
        if (menu) sign(true);
        addContentView(intro = new Intro(this, ((ViewGroup) findViewById(android.R.id.content)).getChildAt(0), !menu, () -> {
            sign(false);
            if (intro != null) ((ViewGroup) intro.getParent()).removeView(intro);
            intro = null;
        }), new ViewGroup.LayoutParams(-1, -1));
    }

    private boolean wantLast;

    private final Net.Watcher net = this::net;
    private final HomeNews homeNews = new HomeNews(this);
    /** Nothing lies over the page, so a question may. */
    boolean calm() { return settled() && web == null; }
    /** No question or menu is open, and the app has begun. */
    boolean settled() { return intro == null && panel == null && showing == this; }
    HomeNews news() { return homeNews; }
    /** Over all pages, also those that are opened later. */
    void over(View v) { root.addView(v, new FrameLayout.LayoutParams(-1, -1)); }
    /** The rest of this press is for nobody. */
    void eat() { cut = true; }
    private void net(boolean moved) {
        if (moved && Net.online) { pics.forgive(); tv.home.net(); }
        if (engine != null) engine.net(moved);
        if (screen instanceof MultiScreen) ((MultiScreen) screen).net(moved);
    }

    private boolean asking;
    private long ownAsked;
    /** The lists of Trakt and the others that stand on Home, when they are old. */
    void loadOwn() {
        if (tv.own.onHome().isEmpty()) return;
        tv.outside(tv.own::fetch, (ok, why) -> { if (ok != null && ok && screen instanceof HomeScreen) { main.removeCallbacks(redrawHome); redrawHome.run(); } });
    }
    void loadOwnSoon() { long now = System.currentTimeMillis(); if (now - ownAsked < 600000) return; ownAsked = now; loadOwn(); }

    void loadSuggestions() {
        if (asking) return;
        asking = true;
        final boolean kids = tv.me().kids;
        final Runnable draw = () -> main.post(() -> { if (screen instanceof WhoScreen) ((Page) screen).changed(); if (screen instanceof HomeScreen) { main.removeCallbacks(redrawHome); redrawHome.run(); } });
        tv.calmly(() -> { discover.home(kids, draw); return true; }, (ok, why) -> {
            asking = false;
            if (tv.ready) tv.calmly(() -> { for (byte k = Item.MOVIE; k <= Item.SERIES; k++) { discover.rows(k); discover.forYou(BrowseScreen.seen(this, k, new ArrayList<>()), k); } List<Item> l = new ArrayList<>(tv.catalog.front(Item.SERIES).fresh), on = discover.rows(Item.SERIES).out; l.addAll(on.subList(0, Math.min(40, on.size()))); tv.news.ahead(l); return null; }, null);      // so that Movies and Shows open at once
            if (kids != tv.me().kids) { discover.forget(); draw.run(); }       // somebody else sat down meanwhile
        });
    }

    /** A title the user's own service does not have. */
    void openCard(Discover.Card c) {
        say("Opening\u2026", R.drawable.ic_open, 6000);
        tv.outside(() -> discover.details(c.kind, c.id != 0 ? c.id : discover.id(c.kind, c.name, c.year, true)), (o, why) -> {
            hush();
            List<SidePanel.Item> l = new ArrayList<>();
            String clip = o == null ? "" : Discover.trailer(o);
            l.add(new SidePanel.Item("Trailer", R.drawable.ic_trailer, null, () -> open(clip.isEmpty() ? "https://www.youtube.com/results?search_query=" + Http.enc(c.name + " trailer") : "https://www.youtube.com/watch?v=" + clip)));
            l.add(new SidePanel.Item("Reviews", R.drawable.ic_list, null, () -> reviews(c, o)));
            l.add(new SidePanel.Item("Search the web", R.drawable.ic_search, null, () -> enter(c.name + (c.year > 0 ? " " + c.year : ""), false)));
            openPanel(c.name, c.meta() + ". " + c.about, l);
        });
    }

    private void reviews(Discover.Card c, org.json.JSONObject o) {
        say("Getting reviews\u2026", R.drawable.ic_list, 15000);
        final View at = screen;
        tv.outside(() -> discover.scores(c.kind, c.name, c.year, c.article, o), (s, no) -> {
            hush();
            if (screen != at) return;
            if (s == null || s.marks.isEmpty() && !s.any()) say("No reviews found for this title", R.drawable.ic_off, 3000);
            else go(new ReviewsScreen(this, c.name, ui.tone(c.name, c.wide != null ? c.wide : c.poster), s));
        });
    }

    private void tvChanged() {
        String moved = tv.moved;
        if (moved != null) { tv.moved = null; say(moved, R.drawable.ic_server, 4000); }
        if (Start.signed(this)) return;
        if (tv.ready && wantLast) {
            wantLast = false;
            Item t = tv.catalog.head(tv.catalog.get(tv.set("last", "")));
            if (t != null && tv.ok(t) && screen instanceof HomeScreen && below.isEmpty()) { Play p = Play.of(tv, t); p.around = tv.catalog.channels; watch(p, 0); return; }
        }
        if (screen instanceof HomeScreen) { main.removeCallbacks(redrawHome); main.postDelayed(redrawHome, 300); }
    }

    @Override protected void onStart() {
        super.onStart();
        showing = this;
        Net.on(this, net);                                        // first: it may have changed while the app was away
        tv.home.start(homeNews);
        homeNews.begin();
        serve();
        tv.marks.look();
        HomeFilms.follow(tv);
        if (screen instanceof MultiScreen) ((MultiScreen) screen).rest(false);
        if (engine != null && screen instanceof PlayerScreen) engine.wake();
        if (screen instanceof Shows) ((Shows) screen).awake();
        if (away) { away = false; Start.back(this); }
        minutes.start();
    }
    private boolean away;
    Minutes minutes;
    /** For the tests, and right after somebody sat down. */
    void tick() { minutes.tick(); }

    @Override protected void onStop() {
        super.onStop();
        away = true;
        minutes.stop();
        tv.leave();
        Start.left(tv);
        if (showing == this) showing = null;
        if (tv.hasPin()) { tv.unlocked = false; art = null; }                     // the next one to pick up the remote has to know it too
        Net.off(net);
        tv.home.stop(homeNews);
        homeNews.close();
        if (phone != null) phone.close();
        if (screen instanceof MultiScreen) ((MultiScreen) screen).rest(true);
        if (engine == null) return;
        if (screen instanceof PlayerScreen) engine.suspend(); else hideVideo();
    }

    @Override protected void onPause() {
        super.onPause();
        if (web != null) { media("pause"); web.onPause(); }
        if (spare != null) spare.onPause();
        CookieManager.getInstance().flush();
    }

    @Override protected void onResume() {
        super.onResume();
        if (web != null) web.onResume();
        if (wantsUpdate) { wantsUpdate = false; if (fresh != null && Updates.mayInstall(this)) update(fresh); }
    }

    @Override protected void onDestroy() {
        SideMenu.away = false;
        closeAll();
        closeWeb();
        dropSpare();
        dropEngine();
        if (phone != null) phone.close();
        tv.unwatch(tvChanged);
        pics.close();
        worker.shutdownNow();
        brands.close();
        super.onDestroy();
    }

    // ---------------------------------------------------------------- keys

    private boolean cut;
    @Override public boolean dispatchKeyEvent(KeyEvent e) {
        if (intro != null && e.getAction() == KeyEvent.ACTION_DOWN) { cut = true; intro.skip(); return true; }
        if (cut) { if (e.getAction() == KeyEvent.ACTION_UP) cut = false; return true; }        // the rest of that press
        int k = e.getKeyCode();
        boolean down = e.getAction() == KeyEvent.ACTION_DOWN;
        if (down && engine != null && engine.quiet) engine.wake();             // somebody is there
        if (panel == null && homeNews.banner() != null && homeNews.banner().key(e)) return true;
        if (panel != null) {
            if (k == KeyEvent.KEYCODE_MENU) { if (down && e.getRepeatCount() == 0) closePanel(); return true; }
            return super.dispatchKeyEvent(e);
        }
        held = down && e.getRepeatCount() > 0;
        if (screen instanceof Screen && !inMenu() && ((Screen) screen).key(e)) return true;
        if (tv.music.plays() && soundKey(e)) return true;
        if (screen instanceof Page && k == KeyEvent.KEYCODE_MENU) {
            View f = root.findFocus();
            if (down && e.getRepeatCount() == 0 && !inMenu()) { if (f != null && f.isLongClickable()) f.performLongClick(); else if (((Page) screen).menu != null) ((Page) screen).menu.enter(); }
            return true;
        }
        if (screen instanceof HomeScreen && k == KeyEvent.KEYCODE_MENU) {
            if (down && e.getRepeatCount() == 0) ((HomeScreen) screen).menuKey();
            return true;
        }
        if ((screen instanceof Page || screen instanceof HomeScreen || screen instanceof PlayerScreen || screen instanceof MultiScreen) && remote(k, down, e.getRepeatCount())) return true;
        if (web != null && screen == null) {
            switch (k) {
                case KeyEvent.KEYCODE_MENU:
                    if (down && e.getRepeatCount() == 0) showMenu();
                    return true;
                case KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE:
                case KeyEvent.KEYCODE_MEDIA_PLAY:
                case KeyEvent.KEYCODE_MEDIA_PAUSE:
                    if (down && e.getRepeatCount() == 0) media(k == KeyEvent.KEYCODE_MEDIA_PAUSE ? "pause" : "toggle");
                    return true;
                case KeyEvent.KEYCODE_MEDIA_FAST_FORWARD:
                    if (down) media("fwd");
                    return true;
                case KeyEvent.KEYCODE_MEDIA_REWIND:
                    if (down) media("back");
                    return true;
                case KeyEvent.KEYCODE_DPAD_UP:
                case KeyEvent.KEYCODE_DPAD_DOWN:
                case KeyEvent.KEYCODE_DPAD_LEFT:
                case KeyEvent.KEYCODE_DPAD_RIGHT:
                case KeyEvent.KEYCODE_DPAD_CENTER:
                case KeyEvent.KEYCODE_ENTER:
                    // Always goes to the page, including while its video covers the screen.
                    if (fullscreen != null) fullscreen.dispatchKeyEvent(e); else web.dispatchKeyEvent(e);
                    return true;
            }
        }
        return super.dispatchKeyEvent(e);
    }

    /** Everything a little smaller, for a TV that cuts off the edges. */
    void edges() { float k = 1 - Integer.parseInt(Tv.get(this).set("edges", "0")) / 100f; root.setScaleX(k); root.setScaleY(k); }

    /** Since Android 10 an app opens itself only with the right to be over others. A Fire TV has no page to give it. */
    static boolean canStart(Context c) {
        if (android.os.Build.VERSION.SDK_INT < 29 || android.provider.Settings.canDrawOverlays(c)) return true;
        android.content.ComponentName at = overlays(c).resolveActivity(c.getPackageManager());
        return at != null && !at.getClassName().contains("Dummy");
    }
    private static Intent overlays(Context c) { return new Intent(android.provider.Settings.ACTION_MANAGE_OVERLAY_PERMISSION, Uri.parse("package:" + c.getPackageName())); }
    void mayStart() {
        if (!tv.on("startboot", false) || android.os.Build.VERSION.SDK_INT < 29 || android.provider.Settings.canDrawOverlays(this)) return;
        try { startActivity(overlays(this)); } catch (RuntimeException e) { tv.keep("startboot", false); }
    }

    private void leave() {
        if (!tv.on("askclose", false)) { super.onBackPressed(); return; }
        List<SidePanel.Item> l = new ArrayList<>();
        l.add(new SidePanel.Item("Stay", R.drawable.ic_home, null, this::closePanel));
        l.add(new SidePanel.Item("Close", R.drawable.ic_off, null, () -> { closePanel(); super.onBackPressed(); }));
        openPanel("Close LectusPlay?", null, l);
    }

    @Override public void onBackPressed() {
        if (panel != null) { Runnable up = panel.up; if (up != null) up.run(); else closePanel(); return; }
        if (tv.seeing() != null && below.isEmpty() && web == null && screen instanceof HomeScreen && !((HomeScreen) screen).web) { Tv.Person p = tv.seeing(); show(new PeopleScreen(this, p)); return; }
        SideMenu menu = screen instanceof Page ? ((Page) screen).menu : null;
        if (inMenu()) {                                           // one step up: from a page to Home, from Home out
            if (!below.isEmpty() || web != null) menu.leave();
            else if (screen instanceof HomeScreen && !((HomeScreen) screen).web) leave();
            else goHome();
            return;
        }
        if (screen instanceof Screen && ((Screen) screen).back()) return;
        if (!below.isEmpty()) { pop(); return; }
        if (screen != null && web != null) { closeAll(); web.requestFocus(); return; }
        if (menu != null) { menu.enter(); return; }
        if (screen != null) { showHome(); return; }
        if (fullscreen != null) { exitFullscreen(); return; }
        if (web != null) {
            savePreview();
            if (canGoBack()) web.goBack(); else showWebsites();
            return;
        }
        super.onBackPressed();
    }

    /** Keys that mean the same thing on every page. */
    /** What is heard goes on under all pages, so its keys work on all of them. */
    boolean soundKey(KeyEvent e) {
        if (!tv.music.active() || screen instanceof PlayerScreen || screen instanceof MultiScreen || web != null && screen == null) return false;
        boolean once = e.getAction() == KeyEvent.ACTION_DOWN && e.getRepeatCount() == 0;
        switch (e.getKeyCode()) {
            case KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE: if (once) tv.music.toggle(); return true;
            case KeyEvent.KEYCODE_MEDIA_PLAY: if (once && !tv.music.plays()) tv.music.toggle(); return true;
            case KeyEvent.KEYCODE_MEDIA_PAUSE: if (once) tv.music.pause(); return true;
            case KeyEvent.KEYCODE_MEDIA_NEXT: if (once) tv.music.next(); return true;
            case KeyEvent.KEYCODE_MEDIA_PREVIOUS: if (once) tv.music.previous(); return true;
            case KeyEvent.KEYCODE_MEDIA_STOP: if (once) tv.music.stop(); return true;
        }
        return false;
    }
    long soundSleep;
    private final Runnable soundOff = () -> { soundSleep = 0; tv.music.pause(); };
    void sleepSound(int minutes) { tv.main.removeCallbacks(soundOff); soundSleep = minutes == 0 ? 0 : System.currentTimeMillis() + minutes * 60000L; if (minutes > 0) tv.main.postDelayed(soundOff, minutes * 60000L); }
    android.os.Handler main() { return tv.main; }

    private boolean remote(int k, boolean down, int again) {
        boolean once = down && again == 0;
        switch (k) {
            case KeyEvent.KEYCODE_GUIDE: case KeyEvent.KEYCODE_TV:
            case KeyEvent.KEYCODE_CHANNEL_UP: case KeyEvent.KEYCODE_CHANNEL_DOWN:
                if (screen instanceof ConnectScreen) return true;
                if (once && !(screen instanceof ChannelsScreen) && !tv.services.isEmpty()) showChannels();
                return true;
            case KeyEvent.KEYCODE_SEARCH: if (once && !(screen instanceof SearchScreen)) showSearch(); return true;
            case KeyEvent.KEYCODE_INFO: { View f = root.findFocus(); if (once && f != null && f.isLongClickable()) f.performLongClick(); return true; }
            case KeyEvent.KEYCODE_MEDIA_PLAY: case KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE: {
                View f = root.findFocus();
                if (!once || f == null || inMenu()) return true;
                Object p = f.getTag(R.id.play);
                if (p instanceof Runnable) ((Runnable) p).run();
                else if (!(screen instanceof SettingsScreen || screen instanceof ConnectScreen)) f.performClick();
                return true;
            }
            case KeyEvent.KEYCODE_MEDIA_FAST_FORWARD: case KeyEvent.KEYCODE_MEDIA_REWIND: {
                if (!down || again % 4 != 0 || inMenu()) return true;
                boolean on = k == KeyEvent.KEYCODE_MEDIA_FAST_FORWARD, across = screen instanceof HomeScreen || screen instanceof BrowseScreen || screen instanceof TitleScreen;
                int step = across ? on ? KeyEvent.KEYCODE_DPAD_RIGHT : KeyEvent.KEYCODE_DPAD_LEFT : on ? KeyEvent.KEYCODE_DPAD_DOWN : KeyEvent.KEYCODE_DPAD_UP;
                int way = across ? on ? View.FOCUS_RIGHT : View.FOCUS_LEFT : on ? View.FOCUS_DOWN : View.FOCUS_UP;
                for (int i = 0; i < 5; i++) {
                    View f = root.findFocus(), to = f == null ? null : f.focusSearch(way);
                    if (to == null || to == f || to.getId() == R.id.nav_here || !to.isShown()) break;          // the end of the row, not the menu
                    // Android moves the highlight itself only for keys from outside.
                    if (!dispatchKeyEvent(new KeyEvent(KeyEvent.ACTION_DOWN, step))) to.requestFocus(way);
                    if (inMenu() || panel != null) break;
                }
                return true;
            }
        }
        return false;
    }

    /** Plays a title without going to its page first: a film where it stopped, a show at its next episode. */
    void playTitle(Item t) {
        if (t.kind == Item.LIVE) resumeLive(t);
        else if (t.kind == Item.MOVIE) playMovie(t);
        else { TitleScreen s = new TitleScreen(this, t); s.playNow = true; go(s); }
    }

    private boolean inMenu() { return screen instanceof Page && ((Page) screen).menu != null && ((Page) screen).menu.hasFocus(); }
    /** Not opened from another page. */
    boolean top() { return below.isEmpty(); }

    private void media(String cmd) {
        if (web != null) web.evaluateJavascript("window.__couchNav&&__couchNav.media('" + cmd + "')", null);
    }

    // ---------------------------------------------------------------- browser

    void open(String url) { needPinIfKids(() -> load(url)); }

    private void load(String url) {
        if (tv.locked()) { show(new WhoScreen(this, true)); return; }
        openedAt = android.os.SystemClock.uptimeMillis();
        closePanel();
        boolean ready = false;
        if (web == null) {
            ready = spare != null && url.equals(liveUrl);
            createWeb();
        }
        closeAll();
        if (ready) {
            // The live preview is this very page: just give it the whole screen.
            if (web.getUrl() != null && isWeb(Uri.parse(web.getUrl()))) store.visit(web.getUrl(), web.getTitle());
            if (liveReady) web.clearHistory(); else freshStart = true;
            main.postDelayed(shoot, 5000);
            if (Log.isLoggable("Couch", Log.DEBUG)) Log.d("Couch", "adopted live page, ready=" + liveReady);
        } else {
            freshStart = true;
            web.loadUrl(url);
        }
        liveUrl = null;
        web.requestFocus();
        if (!store.flag("hinted")) {
            store.flag("hinted", true);
            pill("Arrows move the highlight. OK opens. Menu for options.", R.drawable.ic_ok, 7000);
        }
    }

    private void createWeb() {
        main.removeCallbacks(loadLive);
        main.removeCallbacks(restLive);
        web = spare != null ? spare : buildWeb();
        spare = null;
        if (web.getParent() != null) ((ViewGroup) web.getParent()).removeView(web);
        web.setScaleX(1);
        web.setScaleY(1);
        web.setFocusable(true);
        web.setFocusableInTouchMode(true);
        web.onResume();
        mute(web, false);
        web.getSettings().setMediaPlaybackRequiresUserGesture(false);
        root.addView(web, 0, new FrameLayout.LayoutParams(-1, -1));
        progress = new ProgressBar(this, null, android.R.attr.progressBarStyleHorizontal);
        progress.setProgressTintList(ColorStateList.valueOf(Ui.LINE));
        root.addView(progress, 1, new FrameLayout.LayoutParams(-1, ui.px(8), Gravity.TOP));
    }

    /** Starts the web engine while the user is still choosing, so the first site opens sooner. */
    private void warmUp() {
        if (web != null || spare != null || isFinishing()) return;
        spare = buildWeb();
        spare.loadUrl("about:blank");
    }

    // ---- live preview: the highlighted site, loaded quietly in Home's panel

    void livePreview(String url, FrameLayout holder) {
        main.removeCallbacks(loadLive);
        main.removeCallbacks(restLive);
        wantLive = url;
        liveHolder = holder;
        if (url != null) main.postDelayed(loadLive, url.equals(liveUrl) ? 150 : 900);
    }

    /** A preview left on screen should not keep the processor busy. */
    private final Runnable restLive = () -> { if (spare != null) spare.onPause(); };

    private final Runnable loadLive = () -> {
        if (web != null || wantLive == null || !(screen instanceof HomeScreen) || panel != null || isFinishing()) return;
        if (spare == null) spare = buildWeb();
        if (spare.getParent() != liveHolder) {
            if (spare.getParent() != null) ((ViewGroup) spare.getParent()).removeView(spare);
            // Laid out at full size and shrunk, so opening it needs no new layout.
            spare.setPivotX(0);
            spare.setPivotY(0);
            float s = ui.px(836) / (float) root.getWidth();
            spare.setScaleX(s);
            spare.setScaleY(s);
            spare.setFocusable(false);
            liveHolder.addView(spare, new FrameLayout.LayoutParams(root.getWidth(), root.getHeight()));
        }
        spare.onResume();
        mute(spare, true);
        spare.getSettings().setMediaPlaybackRequiresUserGesture(true);   // a preview must not start a film or lose its place
        if (wantLive.equals(liveUrl)) {
            if (liveReady) ((HomeScreen) screen).showLive();
        } else {
            liveUrl = wantLive;
            liveReady = false;
            applyLayout(spare);
            spare.loadUrl(liveUrl);
        }
        main.postDelayed(restLive, 20000);
    };

    private void reveal(WebView v, String shown) {
        if (v == spare && shown != null && shown.equals(wantLive) && shown.equals(liveUrl) && screen instanceof HomeScreen) ((HomeScreen) screen).showLive();
    }

    private static void mute(WebView w, boolean on) {
        if (WebViewFeature.isFeatureSupported(WebViewFeature.MUTE_AUDIO)) WebViewCompat.setAudioMuted(w, on);
    }

    /** New icon or colour for a site: redraw Home if nobody is in the middle of something. */
    private void brandChanged(String url) {
        for (Store.Page p : store.sites) {
            String n = brands.name(p.url);
            if (Store.host(p.url).equals(Store.host(url)) && p.title.equals(Store.host(p.url)) && !n.isEmpty()) store.rename(p, n);
        }
        main.removeCallbacks(redrawHome);
        main.postDelayed(redrawHome, 500);
    }

    private final Runnable redrawHome = this::redraw;
    private void redraw() {
        if (!(screen instanceof HomeScreen)) return;
        View f = root.findFocus();
        // Not under an open panel, nor while somebody is in the menu: then a little later.
        if (panel == null && (f == null || f.getTag() != null || ((HomeScreen) screen).empty())) redrawHome((HomeScreen) screen); else main.postDelayed(redrawHome, 1500);
    }

    private void dropSpare() {
        if (spare != null) {
            if (spare.getParent() != null) ((ViewGroup) spare.getParent()).removeView(spare);
            spare.destroy();
        }
        spare = null;
        liveUrl = null;
    }

    @Override public void onTrimMemory(int level) {
        super.onTrimMemory(level);
        if (level >= TRIM_MEMORY_BACKGROUND || level == TRIM_MEMORY_RUNNING_CRITICAL) { pics.trim(); if (web == null) dropSpare(); }
    }

    /** The blank page used for warming up is not somewhere to go back to. */
    private boolean canGoBack() {
        if (!web.canGoBack()) return false;
        android.webkit.WebBackForwardList l = web.copyBackForwardList();
        int i = l.getCurrentIndex();
        return i > 0 && !"about:blank".equals(l.getItemAtIndex(i - 1).getUrl());
    }

    private WebView buildWeb() {
        final WebView w = new WebView(this);
        if (Build.PRODUCT.startsWith("sdk")) WebView.setWebContentsDebuggingEnabled(true);   // emulator only, for tests
        w.setFocusable(true);
        w.setFocusableInTouchMode(true);
        WebSettings s = w.getSettings();
        s.setJavaScriptEnabled(true);
        s.setDomStorageEnabled(true);
        s.setNeedInitialFocus(false);
        s.setMediaPlaybackRequiresUserGesture(false);
        s.setSupportMultipleWindows(true);
        s.setJavaScriptCanOpenWindowsAutomatically(false);
        s.setAllowFileAccess(false);
        s.setAllowContentAccess(false);
        s.setMixedContentMode(WebSettings.MIXED_CONTENT_COMPATIBILITY_MODE);
        applyLayout(w);
        CookieManager.getInstance().setAcceptThirdPartyCookies(w, true);

        final boolean early = WebViewFeature.isFeatureSupported(WebViewFeature.DOCUMENT_START_SCRIPT);
        if (early) WebViewCompat.addDocumentStartJavaScript(w, navScript, Collections.singleton("*"));

        if (WebViewFeature.isFeatureSupported(WebViewFeature.WEB_MESSAGE_LISTENER)) {
            WebViewCompat.addWebMessageListener(w, "__couchHost", Collections.singleton("*"),
                    (v, m, origin, mainFrame, reply) -> { if (v == web) fromPage(m.getData()); });
        }

        w.setWebViewClient(new WebViewClient() {
            @Override public boolean shouldOverrideUrlLoading(WebView v, WebResourceRequest r) {
                return !isWeb(r.getUrl());
            }

            @Override public void onPageCommitVisible(WebView v, String url) {
                if (v == spare) {
                    if (!isWeb(Uri.parse(url)) || liveUrl == null) return;
                    liveReady = true;
                    final String shown = liveUrl;
                    main.postDelayed(() -> reveal(v, shown), 4000);        // slow page: show what there is
                    return;
                }
                if (freshStart) { freshStart = false; v.clearHistory(); }
                // adb shell setprop log.tag.Couch DEBUG
                if (openedAt > 0 && Log.isLoggable("Couch", Log.DEBUG)) {
                    Log.d("Couch", "visible after " + (android.os.SystemClock.uptimeMillis() - openedAt) + " ms");
                }
                openedAt = 0;
            }

            @Override public void onPageFinished(WebView v, String url) {
                if (!early) v.evaluateJavascript(navScript, null);
                if (isWeb(Uri.parse(url))) v.evaluateJavascript(Brands.READ_PAGE, r -> brands.learn(url, r, () -> brandChanged(url)));
                if (v == spare && liveReady) {
                    final String shown = liveUrl;
                    main.postDelayed(() -> reveal(v, shown), 400);
                }
                if (v != web) return;
                store.retitle(url, v.getTitle());
                main.removeCallbacks(shoot);
                main.postDelayed(shoot, 8000);
            }

            @Override public void doUpdateVisitedHistory(WebView v, String url, boolean reload) {
                if (v != web) return;
                if (!reload && isWeb(Uri.parse(url)) && !url.equals(failed)) store.visit(url, v.getTitle());
                main.removeCallbacks(shoot);
                main.postDelayed(shoot, 9000);
            }

            @Override public void onReceivedError(WebView v, WebResourceRequest r, WebResourceError e) {
                if (v == spare && r.isForMainFrame()) liveUrl = null;     // keep the icon instead of an error page
                if (v != web || !r.isForMainFrame()) return;
                failed = r.getUrl().toString();
                store.unvisit(failed);
                pill("Could not open " + Store.host(failed), R.drawable.ic_remove, 5000);
                main.post(() -> { if (v != web) return; if (v.canGoBack()) v.goBack(); else showWebsites(); });          // not Android's own error page
            }

            @Override public boolean onRenderProcessGone(WebView v, RenderProcessGoneDetail d) {
                if (v == spare) { dropSpare(); return true; }
                showWebsites();
                pill("That page stopped working and was closed", R.drawable.ic_remove, 5000);
                return true;
            }
        });

        w.setWebChromeClient(new WebChromeClient() {
            // A preview on Home may not put questions on the screen.
            @Override public boolean onJsAlert(WebView v, String url, String text, android.webkit.JsResult r) { return hush(v, r); }
            @Override public boolean onJsConfirm(WebView v, String url, String text, android.webkit.JsResult r) { return hush(v, r); }
            @Override public boolean onJsBeforeUnload(WebView v, String url, String text, android.webkit.JsResult r) { return hush(v, r); }
            @Override public boolean onJsPrompt(WebView v, String url, String text, String value, android.webkit.JsPromptResult r) { return hush(v, r); }
            private boolean hush(WebView v, android.webkit.JsResult r) {
                if (v == web) return false;
                r.cancel();
                return true;
            }

            @Override public void onProgressChanged(WebView v, int p) {
                if (v != web) return;
                progress.setProgress(p);
                progress.setVisibility(p < 100 ? View.VISIBLE : View.GONE);
            }

            @Override public void onReceivedTitle(WebView v, String title) {
                if (v == web && v.getUrl() != null) store.retitle(v.getUrl(), title);
            }

            @Override public void onShowCustomView(View view, CustomViewCallback done) {
                if (fullscreen != null || web == null) { done.onCustomViewHidden(); return; }
                fullscreen = view;
                fullscreenDone = done;
                view.setBackgroundColor(Color.BLACK);
                root.addView(view, new FrameLayout.LayoutParams(-1, -1));
                getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
                view.requestFocus();
            }

            @Override public void onHideCustomView() { exitFullscreen(); }

            @Override public Bitmap getDefaultVideoPoster() {
                return Bitmap.createBitmap(1, 1, Bitmap.Config.ARGB_8888);
            }

            @Override public void onPermissionRequest(PermissionRequest r) {
                // Protected playback only; never camera or microphone.
                for (String x : r.getResources()) {
                    if (PermissionRequest.RESOURCE_PROTECTED_MEDIA_ID.equals(x)) { r.grant(new String[]{x}); return; }
                }
                r.deny();
            }

            @Override public boolean onCreateWindow(WebView v, boolean dialog, boolean gesture, Message result) {
                if (v != web) return false;
                // Find out where the new window wants to go, then decide.
                final WebView probe = new WebView(MainActivity.this);
                final Runnable drop = probe::destroy;
                main.postDelayed(drop, 10000);
                probe.setWebViewClient(new WebViewClient() {
                    @Override public boolean shouldOverrideUrlLoading(WebView p, WebResourceRequest r) {
                        main.removeCallbacks(drop);
                        main.post(drop);
                        popup(r.getUrl());
                        return true;
                    }
                });
                ((WebView.WebViewTransport) result.obj).setWebView(probe);
                result.sendToTarget();
                return true;
            }
        });
        return w;
    }

    private void popup(Uri target) {
        if (web == null || !isWeb(target)) return;
        String url = target.toString();
        String here = web.getUrl() == null ? "" : web.getUrl();
        if (store.flag("popups") || Store.host(url).equals(Store.host(here))) { web.loadUrl(url); return; }
        blockedPopup = url;
        pill("Pop-up blocked: " + Store.host(url) + ". Press Menu to open it.", R.drawable.ic_popup, 5000);
    }

    private static boolean isWeb(Uri u) {
        return "http".equalsIgnoreCase(u.getScheme()) || "https".equalsIgnoreCase(u.getScheme());
    }

    private void applyLayout(WebView w) {
        WebSettings s = w.getSettings();
        boolean desktop = store.flag("desktop");
        String ua = null;
        if (desktop) {
            java.util.regex.Matcher m = java.util.regex.Pattern.compile("Chrome/([0-9.]+)")
                    .matcher(WebSettings.getDefaultUserAgent(this));
            ua = String.format(DESKTOP_UA, m.find() ? m.group(1) : "120.0.0.0");
        }
        s.setUserAgentString(ua);
        s.setUseWideViewPort(true);
        s.setLoadWithOverviewMode(true);
    }

    private void exitFullscreen() {
        if (fullscreen == null) return;
        root.removeView(fullscreen);
        fullscreen = null;
        keepOn(false);
        fullscreenDone.onCustomViewHidden();
        if (web != null) web.requestFocus();
    }

    private void closeWeb() {
        main.removeCallbacksAndMessages(null);
        hidePill();
        exitFullscreen();
        if (web == null) return;
        WebView w = web;
        web = null;
        root.removeView(w);
        root.removeView(progress);
        w.destroy();
        blockedPopup = null;
    }

    void goHome() {
        closeWeb();
        CookieManager.getInstance().flush();
        showHome();
    }

    /** The section for websites: the user's sites and the pages opened lately. */
    void showWebsites() { needPinIfKids(this::websites); }

    private void websites() {
        closeWeb();
        CookieManager.getInstance().flush();
        show(new HomeScreen(this, true));
        main.postDelayed(this::warmUp, 400);
        main.postDelayed(() -> { for (Store.Page p : store.sites) brands.fetch(p.url, () -> brandChanged(p.url)); }, 1500);
    }

    void redrawHome(HomeScreen old) { if (old.live()) showLive(old); else show(new HomeScreen(this, old.web)); }

    // ---------------------------------------------------------------- page previews

    private final Runnable shoot = this::savePreview;

    /** Saved picture of a page, or null. */
    Bitmap preview(String url, int shrink) {
        File f = previewFile(url);
        if (!f.exists()) return null;
        BitmapFactory.Options o = new BitmapFactory.Options();
        o.inSampleSize = shrink;
        Bitmap b = BitmapFactory.decodeFile(f.getPath(), o);
        return b == null || blank(b) ? null : b;
    }

    /** A page that had not drawn anything yet: one flat colour all over. */
    static boolean blank(Bitmap b) {
        int first = b.getPixel(b.getWidth() / 2, b.getHeight() / 2);
        for (int y = 1; y < 24; y++) for (int x = 1; x < 40; x++) {
            if (b.getPixel(b.getWidth() * x / 40, b.getHeight() * y / 24) != first) return false;
        }
        return true;
    }

    private File previewFile(String url) {
        return new File(getCacheDir(), "p" + Integer.toHexString(url.hashCode()) + ".jpg");
    }

    private void savePreview() {
        if (web == null || web.getUrl() == null || fullscreen != null || screen != null || panel != null || pill != null || Build.VERSION.SDK_INT < 26 || !hasWindowFocus()) return;
        final File f = previewFile(web.getUrl());
        final Bitmap b = Bitmap.createBitmap(960, 540, Bitmap.Config.RGB_565);
        PixelCopy.request(getWindow(), new Rect(0, 0, root.getWidth(), root.getHeight()), b, result -> {
            if (result != PixelCopy.SUCCESS || blank(b)) return;
            worker.execute(() -> {
                try (FileOutputStream o = new FileOutputStream(f)) {
                    b.compress(Bitmap.CompressFormat.JPEG, 80, o);
                } catch (IOException ignored) {
                    f.delete();
                }
            });
        }, main);
    }

    // ---------------------------------------------------------------- native screens

    /** Puts a page unseen under the one on the screen. */
    void under(View v) { v.setVisibility(View.INVISIBLE); root.addView(v, screen == null ? root.getChildCount() : root.indexOfChild(screen), new FrameLayout.LayoutParams(-1, -1)); }
    void gone(View v) { root.removeView(v); }

    /** Home, ready under the page that asked who is there, takes over: the chosen picture grows and that page fades, so nothing black comes in between. */
    void reveal(HomeScreen home, View cover, View picture, boolean start) {
        closePanel();
        hidePill();
        if (web != null) closeWeb();
        dropSpare();
        for (View v : below) ((Screen) v).closed();
        below.clear();
        art = null;
        HomeScreen.lastFocused = null;
        screen = home;
        home.setVisibility(View.VISIBLE);
        hideVideo();
        ((ViewGroup) cover).setDescendantFocusability(ViewGroup.FOCUS_BLOCK_DESCENDANTS);
        focusScreen();
        ((Screen) cover).closed();
        if (picture != null) picture.animate().scaleX(1.45f).scaleY(1.45f).setDuration(460).setInterpolator(Veil.EASE).start();
        cover.animate().alpha(0).setStartDelay(100).setDuration(360).withLayer().withEndAction(() -> root.removeView(cover)).start();
        if (discover.homeOld()) loadSuggestions();
        if (start && tv.on("startlast", false)) { wantLast = true; tvChanged(); }
    }

    void show(View v) {
        closePanel();
        hidePill();
        closeAll();
        if (tv.seeing() != null && v instanceof PeopleScreen) tv.see(null);
        // In a Kids profile the PIN opens one place, not everything after it.
        if (tv.me().kids && !(v instanceof SettingsScreen) && !(v instanceof HomeScreen && ((HomeScreen) v).web)) tv.unlocked = false;
        place(v);
    }

    /** Puts a screen on top; Back returns to the one before. */
    void go(View v) {
        closePanel();
        hidePill();
        if (screen != null) { screen.setTag(R.id.stay, root.findFocus()); below.add(screen); root.removeView(screen); }
        place(v);
    }

    /** Another page in the place of this one: Back goes where it went before. */
    void instead(View v) {
        closePanel();
        hidePill();
        root.removeView(screen);
        ((Screen) screen).closed();
        place(v);
    }

    void pop() {
        if (below.isEmpty()) { showHome(); return; }
        closePanel();
        if (tv.locked() && !open(below.get(below.size() - 1))) { show(new WhoScreen(this, true)); return; }
        View old = screen, v = below.remove(below.size() - 1);
        root.removeView(old);
        ((Screen) old).closed();
        screen = v;
        root.addView(v, new FrameLayout.LayoutParams(-1, -1));
        if (!(v instanceof ChannelsScreen) && !(v instanceof PlayerScreen)) hideVideo();
        Object f = v.getTag(R.id.stay);
        if (f instanceof View && ((View) f).isAttachedToWindow()) ((View) f).requestFocus(); else focusScreen();
        ((Screen) v).again();
        if (root.findFocus() == null) focusScreen();
    }

    private void closeAll() {
        if (screen != null) { root.removeView(screen); ((Screen) screen).closed(); }
        for (View v : below) ((Screen) v).closed();
        below.clear();
        screen = null;
    }

    /** What may be shown while nobody has typed the PIN of whoever sits here. */
    private static boolean open(View v) { return v instanceof WhoScreen || v instanceof SmallScreens.Pin || v instanceof WelcomeScreen; }
    /** The one way to the screen for every page, so the PIN is asked here, whatever wanted the page: the remote, a phone, a link or the start. */
    private void place(View v) {
        if (tv.locked() && !open(v)) {
            ((Screen) v).closed();
            for (View b : below) ((Screen) b).closed();
            below.clear();
            v = new WhoScreen(this, true);
        }
        screen = v;
        if (!(v instanceof PlayerScreen) && !(v instanceof ChannelsScreen)) hideVideo();
        root.addView(v, new FrameLayout.LayoutParams(-1, -1));
        if (root.isAttachedToWindow()) focusScreen(); else root.post(this::focusScreen);
    }

    void focusScreen() {
        if (screen instanceof Screen) ((Screen) screen).focusFirst();
    }

    void showHome() {
        if (Start.going(tv)) { Start.open(this, true); return; }  // the first time goes on where it was
        dropSpare();                                              // the web engine only takes memory while websites are in use
        show(new HomeScreen(this, false));
    }
    void showHistory() { media("pause"); show(new HistoryScreen(this)); }
    void showSearch() { showSearch(null); }
    void showSearch(String scope) {
        if ("Channels".equals(scope) && !tv.services.isEmpty()) {      // channels are searched where they are watched
            if (!(screen instanceof ChannelsScreen)) showChannels();
            if (screen instanceof ChannelsScreen) ((ChannelsScreen) screen).search();
            return;
        }
        media("pause");
        show(new SearchScreen(this, scope));
    }
    /** Live TV: first what is live, when the guide knows of anything; otherwise all channels. */
    void showLive() { showLive(null); }
    /** [old]: the page that is drawn again. When somebody has gone on to another one meanwhile, that one stays. */
    private void showLive(HomeScreen old) {
        media("pause");
        HomeScreen.sport = "";
        if (tv.me().kids || !tv.on("livefirst", true)) { showChannels(); return; }
        tv.atOnce(() -> {
            tv.games.begin();
            // The very first time nothing is known yet: a moment for the guide, and then the channels, which show the way here as soon as it is read.
            if (tv.games.coming().isEmpty()) {
                Thread t = new Thread(() -> tv.games.week());
                t.start();
                t.join(3000);
            }
            List<HomeRows.Entry> l = new ArrayList<>();
            for (Games.Game g : tv.games.coming()) if (l.size() < 220) l.add(HomeRows.entry(g));
            return l;
        }, (l, why) -> {
            if (old != null && screen != old) return;
            if (l == null || l.isEmpty()) showChannels(); else show(new HomeScreen(this, false, l));
        });
        tv.ask(() -> tv.games.week().size(), (n, why) -> { });      // read again for the next time, when the guide is a new one
    }
    void showChannels() { ChannelsScreen.fromLive = false; media("pause"); show(new ChannelsScreen(this)); }
    void showSettings(String part) { media("pause"); show(new SettingsScreen(this, part)); }
    /** Everything is drawn anew in that colour, and the highlight stays on it. */
    void theme(String name) {
        tv.keep("theme", name);
        Ui.theme(name);
        SettingsScreen s = new SettingsScreen(this, "Look");
        show(s);
        s.post(s::focusTheme);
    }
    void showRecordings() { go(new RecordingsScreen(this)); }
    void showPhone() { showPhone(tv.services.isEmpty() ? "xtream" : "keys"); }
    /** Opens the phone page at one part: "xtream", "keys" or "backup". */
    void showPhone(String part) { go(new SmallScreens.Phone(this, part)); }
    /** Its own place in the menu. */
    void showRemote() { media("pause"); show(new SmallScreens.Phone(this, "remote")); }
    void showMyList() { media("pause"); show(new MyListScreen(this)); }
    void showSites() { media("pause"); showWebsites(); }
    void showBrowse(byte kind) { media("pause"); show(new BrowseScreen(this, kind)); }
    void openTitle(Item t) { if (t.kind == Item.LIVE) resumeLive(t); else go(new TitleScreen(this, t)); }

    void showMulti(Item t) {
        closeWeb();
        dropSpare();
        hideVideo();
        if (screen instanceof PlayerScreen) pop();
        go(new MultiScreen(this, t));
    }

    // ---------------------------------------------------------------- playing

    /** What plays now gets louder at once. */
    void louder(Item t, int db) { if (engine != null) engine.lift(t, db); }
    private Engine engine() {
        if (engine == null) {
            engine = new Engine(this, tv, false);
            engine.stage.setVisibility(View.GONE);
            root.addView(engine.stage, 0, new FrameLayout.LayoutParams(-1, -1));
            veil = new Veil(this);
            veil.setVisibility(View.GONE);
            root.addView(veil, 1, new FrameLayout.LayoutParams(-1, -1));
            veil.picture(engine.stage);
        }
        return engine;
    }

    void dropEngine() { if (engine != null) { engine.release(); engine = null; root.removeView(veil); veil = null; } }
    /** Over the picture of live TV and under the page: it places the picture and melts its edges. */
    private Veil veil;
    void styleSubtitles() { if (engine != null) engine.styleSubtitles(); }

    /** Plays something on the whole screen. */
    void watch(Play p, long from) {
        if (p.file == null && p.versions.isEmpty()) return;
        if (tv.locked()) { showHome(); return; }
        if (web != null) { WebView w = web; web = null; root.removeView(w); root.removeView(progress); w.destroy(); }
        tv.music.pause();
        dropSpare();                                              // a film and a website together are too much for a small TV
        if (screen instanceof MultiScreen) pop();
        Engine e = engine();
        chosen = true;
        e.volume(1);
        boolean same = p.live() && e.active() && e.showing(p.item) && e.stage.getVisibility() == View.VISIBLE;      // hidden: it found no picture
        if (same) { e.play.around = p.around; e.play.group = p.group; }
        if (!(screen instanceof PlayerScreen)) go(new PlayerScreen(this, e)); else closePanel();
        full();
        if (same) ((PlayerScreen) screen).adopt(e.play); else ((PlayerScreen) screen).start(p, from);
    }

    /** A page with the picture of a channel in it. */
    interface Shows {
        /** Left, top and width, in the pixels of the design. */
        float[] place();
        void words(String s);
        /** Something changed: is there a picture now? */
        void picture();
        /** Back from another app, such as the VPN one: the picture was let go and may be asked for again. */
        void awake();
    }

    void full() {
        boolean grows = engine.stage.getVisibility() == View.VISIBLE && veil.getVisibility() == View.VISIBLE && engine.pictured();
        engine.stage.setVisibility(View.VISIBLE);
        veil.cover(false, 0);
        veil.to(0, 0, 1, false, grows);
        if (screen != null) screen.bringToFront();
        if (panel != null) panel.bringToFront();
        if (pill != null) pill.bringToFront();
    }

    /** The picture of the guide grows to the whole screen. False when there is none to grow. */
    boolean grow(Item t) {
        if (!pictured() || !engine.showing(t)) return false;
        veil.to(0, 0, 1, false, true);
        return true;
    }

    boolean pictured() { return engine != null && engine.play != null && engine.play.live() && engine.pictured() && engine.stage.getVisibility() == View.VISIBLE; }
    /** Whether the picture on the guide is of this channel, or on its way. */
    boolean showing(Item t) { return engine != null && engine.showing(t); }
    void look(java.util.function.Consumer<Bitmap> to) { if (pictured()) engine.look(to); }

    /** Moves the picture to its place on the guide, and covers it as long as it is not there. */
    void place(Shows page, boolean slowly) {
        if (engine == null || engine.stage.getVisibility() != View.VISIBLE) return;
        float[] b = page.place();
        veil.setVisibility(View.VISIBLE);
        veil.to(b[0] / 1920, b[1] / 1080, b[2] / 1920, true, slowly);
    }
    void cover(boolean on, int ms) { if (veil != null) veil.cover(on, ms); }

    /** What was being watched keeps playing in the guide. */
    void corner(Shows page) {
        if (engine != null && engine.active() && engine.play.live()) {
            boolean shown = engine.stage.getVisibility() == View.VISIBLE && engine.pictured();
            engine.host = small(page);
            engine.volume(chosen ? 1 : 0);
            engine.pause(false);
            engine.lift(0);
            engine.stage.setVisibility(View.VISIBLE);
            place(page, shown);
            keepOn(true);
        } else hideVideo();
        page.picture();
    }

    /** The channel the user picked, or null while the picture only follows the highlight. */
    Item chosen() { return chosen && engine != null && engine.active() && engine.play.live() ? engine.play.item : null; }

    /** Plays a channel on the guide, with sound, until another one is picked. */
    void choose(Play p, Shows page) {
        if (p.versions.isEmpty()) return;
        Engine e = engine();
        if (!e.showing(p.item) || e.stage.getVisibility() != View.VISIBLE) { page.words(""); e.play(p, 0); }
        chosen = true;
        corner(page);
    }

    /** Shows the highlighted channel, unless the user picked one to keep. */
    void preview(Item t, Shows page) {
        if (!tv.on("preview", true) || t.adult || panel != null || isFinishing() || showing != this || engine != null && engine.active() && chosen) return;
        Engine e = engine();
        if (!e.showing(t)) { page.words(""); e.play(Play.of(tv, t), 0); }
        corner(page);
    }

    private Engine.Host small(Shows page) {
        return new Engine.Host() {
            private boolean told;
            @Override public void changed() {
                if (engine == null) return;
                if (engine.stage.getVisibility() != View.VISIBLE && engine.player != null && engine.player.isPlaying()) { page.words(""); engine.stage.setVisibility(View.VISIBLE); place(page, false); }     // it came back after a while
                String n = engine.note(false);
                if (n != null || told) page.words(n == null ? "" : n);
                told = n != null;
                page.picture();
            }
            @Override public void picture() { page.picture(); }
            @Override public void ended() { }
            @Override public void trouble(String kind) { page.words("No picture right now"); if (engine != null) engine.stage.setVisibility(View.GONE); page.picture(); }
        };
    }

    void hideVideo() {
        chosen = false;
        if (engine == null) return;
        engine.host = null;
        engine.stop();
        engine.stage.setVisibility(View.GONE);
        veil.setVisibility(View.GONE);
        veil.cover(true, 0);
        keepOn(false);
    }

    void keepOn(boolean on) {
        if (on) getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON); else getWindow().clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
    }

    private void resumeLive(Item t) { Play p = Play.of(tv, t); p.around = tv.catalog.channels; watch(p, 0); }

    void playMovie(Item t) {
        TvDb.Watched w = null;
        for (Item v = t; v != null && w == null; v = v.next) w = tv.db.one(tv.who(), v.key());
        watch(Play.of(tv, t).ask(), w == null || w.done ? 0 : w.pos * 1000L);
    }

    /** Goes on with something from history. */
    void resume(TvDb.Watched w) {
        long at = w.done ? 0 : w.pos * 1000L;
        if (w.key.startsWith("rec:")) { TvDb.Todo r = tv.db.todo(Long.parseLong(w.key.substring(4))); if (r != null && r.file != null) watch(Play.recorded(r), at); else say("This recording was deleted", R.drawable.ic_off, 3000); return; }
        int past = w.key.indexOf('@');
        Item t = tv.catalog.head(tv.catalog.get(w.parent != null && !w.parent.isEmpty() ? w.parent : past > 0 ? w.key.substring(0, past) : w.key));
        if (t == null) { say(tv.ready ? "Your service no longer has this" : "Loading your titles\u2026", R.drawable.ic_off, 3000); return; }
        if (past > 0) {
            TvDb.Show s = new TvDb.Show();
            s.title = w.title; s.start = Long.parseLong(w.key.substring(past + 1)) * 1000; s.stop = s.start + w.len * 1000L;
            watch(Play.past(tv, t, s), at);
        } else if (t.kind == Item.LIVE) resumeLive(t);
        else if (t.kind == Item.MOVIE) watch(Play.of(tv, t).ask(), at);
        else {
            say("Opening\u2026", R.drawable.ic_play, 6000);
            Item from = Play.version(tv, t);
            tv.atOnce(() -> { List<Play.Episode> l = Play.episodes(tv, from); int i = Play.find(l, w); return i < 0 ? null : Play.wanted(tv, t, from, l, i); }, (p, why) -> {
                hush();
                if (p != null) watch(p.ask(), at); else openTitle(t);
            });
        }
    }

    void record(Item t, TvDb.Show s) { record(t, s, "once"); }
    void record(Item t, TvDb.Show s, String kind) {
        if (!tv.limits().record || tv.seeing() != null) return;
        if (Taping.record(this, t, s, kind)) return;
        if (Recorder.dir(this).getUsableSpace() < Recorder.SPARE + (200L << 20)) { say("The Fire TV is too full to record", R.drawable.ic_off, 4000); return; }
        Recorder.add(this, tv, t, s, true);
        String here = tv.tapes.on() ? " on this TV" : "";                // Home does not have this channel
        say(s.start <= System.currentTimeMillis() ? "Recording " + s.title + here : s.title + " will be recorded" + here + " at " + Tv.clock(s.start), R.drawable.ic_record, 3500);
    }

    void remind(TvDb.Todo t) {
        Item i = tv.catalog.head(tv.catalog.get(t.key));
        if (i == null || engine != null && screen instanceof PlayerScreen && engine.showing(i)) return;
        List<SidePanel.Item> l = new ArrayList<>();
        l.add(new SidePanel.Item("Not now", R.drawable.ic_remove, null, () -> { }));
        l.add(new SidePanel.Item("Watch", R.drawable.ic_play, null, () -> resumeLive(i)));
        openPanel(t.title + " is starting", "On " + t.channel, l);
    }

    // ---------------------------------------------------------------- lists, PIN, phone

    void save(Item t, String list) {
        boolean in = tv.db.has(tv.who(), list, t.key());
        tv.db.put(tv.who(), list, t.key(), t.name, null, !in);
        say(in ? "Removed" : list.equals(TvDb.FAV) ? "Added to favourites" : "Saved to " + (list.equals(TvDb.MINE) ? "My list" : list), in ? R.drawable.ic_heart : R.drawable.ic_heart_full, 2000);
        if (screen instanceof MyListScreen) ((Screen) screen).again();
    }

    void pickList(Item t) {
        List<SidePanel.Item> l = new ArrayList<>();
        for (String s : tv.lists()) l.add(SidePanel.Item.check(s, null, tv.db.has(tv.who(), s, t.key()), () -> save(t, s)));
        l.add(new SidePanel.Item("New list", R.drawable.ic_plus, null, () -> ask("Name the new list", "Date night", "", s -> { if (!s.trim().isEmpty()) save(t, tv.addList(s)); })));
        openPanel("Add to a list", t.name, l);
    }

    void titleOptions(Item t) {
        List<SidePanel.Item> l = new ArrayList<>();
        String list = t.kind == Item.LIVE ? TvDb.FAV : TvDb.MINE;
        if (t.kind == Item.LIVE) l.add(new SidePanel.Item("Watch", R.drawable.ic_play, null, () -> resumeLive(t)));
        if (t.kind == Item.MOVIE) l.add(new SidePanel.Item("Play", R.drawable.ic_play, null, () -> playMovie(t)));
        if (t.kind != Item.LIVE && !(screen instanceof TitleScreen)) l.add(new SidePanel.Item("Details", R.drawable.ic_open, null, () -> openTitle(t)));
        if (t.kind != Item.SERIES) {
            org.json.JSONObject what = tv.rooms.title(Play.of(tv, t), 0);
            SidePanel.Item with = Together.row(this, what, () -> Together.ask(this, what, 0, false, new java.util.LinkedHashSet<>(), null));
            if (with != null) l.add(with);
        }
        boolean in = tv.db.has(tv.who(), list, t.key());
        l.add(new SidePanel.Item(t.kind == Item.LIVE ? in ? "Remove from favourites" : "Add to favourites" : in ? "Remove from My list" : "Save to My list", in ? R.drawable.ic_heart_full : R.drawable.ic_heart, null, () -> { save(t, list); if (screen instanceof MyListScreen || screen instanceof TitleScreen) ((Screen) screen).again(); }));
        l.add(new SidePanel.Item("Add to a list", R.drawable.ic_save, null, () -> pickList(t)));
        if (t.kind != Item.LIVE && !tv.me().kids) { int r = tv.own.rated(t); l.add(new SidePanel.Item("Rate it", r > 0 ? R.drawable.ic_star_full : R.drawable.ic_star, r > 0 ? r + " of 10" : null, () -> new OwnPanels(this, () -> { }).rate(t))); }
        if (screen instanceof TitleScreen && ((TitleScreen) screen).hasTrailer()) l.add(new SidePanel.Item("Trailer", R.drawable.ic_trailer, null, ((TitleScreen) screen)::trailer));
        if (t.kind != Item.LIVE && tv.db.seen(tv.who(), t)) l.add(new SidePanel.Item("Remove from Continue", R.drawable.ic_trash, null, () -> {
            tv.db.unwatch(tv.who(), t);
            tv.db.leave(tv.who());
            forgotten(t.name);
            if (screen instanceof BrowseScreen) ((BrowseScreen) screen).changed(); else if (screen instanceof HomeScreen) redrawHome((HomeScreen) screen); else if (screen instanceof Screen) ((Screen) screen).again();
        }));
        else if (t.kind == Item.MOVIE) {
            l.add(new SidePanel.Item("Mark as watched", R.drawable.ic_check, null, () -> {
                { TvDb.Watched n = new TvDb.Watched(); n.key = t.key(); n.title = t.name; n.icon = tv.db.more(t.id)[0]; n.kind = t.kind; n.time = System.currentTimeMillis(); n.done = true; tv.db.watch(tv.who(), n); }
                if (screen instanceof TitleScreen) ((Screen) screen).again();
            }));
        }
        if (tv.service(t.service) != null && tv.service(t.service).link()) l.add(new SidePanel.Item("Remove this link", R.drawable.ic_trash, null, () -> { say("Removing " + t.name + "\u2026", R.drawable.ic_trash, 2500); Links.remove(tv, t, this::goHome); }));
        openPanel(t.name, Tv.meta(t), l);
    }

    private void forgotten(String name) { say(name + " removed from history", R.drawable.ic_trash, 2500); }

    /** On the Continue row: removing means the whole title, so that it does not come back as the episode before. */
    void goingOptions(TvDb.Watched w) {
        List<SidePanel.Item> l = new ArrayList<>();
        Item t = tv.catalog.head(tv.catalog.get(w.parent != null && !w.parent.isEmpty() ? w.parent : w.key));
        l.add(new SidePanel.Item("Continue", R.drawable.ic_play, null, () -> resume(w)));
        if (t != null && t.kind != Item.LIVE) l.add(new SidePanel.Item("Details", R.drawable.ic_open, null, () -> openTitle(t)));
        l.add(new SidePanel.Item("Remove from Continue", R.drawable.ic_trash, null, () -> {
            if (t != null && w.key.indexOf('@') < 0) tv.db.unwatch(tv.who(), t);
            tv.db.unwatch(tv.who(), w.parent != null && !w.parent.isEmpty() ? w.parent : w.key);
            tv.db.leave(tv.who());
            forgotten(w.title);
            if (screen instanceof HomeScreen) redrawHome((HomeScreen) screen);
        }));
        openPanel(w.title, w.sub, l);
    }

    void watchedOptions(TvDb.Watched w, Runnable then) {
        List<SidePanel.Item> l = new ArrayList<>();
        l.add(new SidePanel.Item(w.kind == Item.LIVE ? "Watch" : "Continue", R.drawable.ic_play, null, () -> resume(w)));
        Item t = tv.catalog.head(tv.catalog.get(w.parent != null && !w.parent.isEmpty() ? w.parent : w.key));
        if (t != null && t.kind != Item.LIVE) l.add(new SidePanel.Item("Details", R.drawable.ic_open, null, () -> openTitle(t)));
        l.add(new SidePanel.Item("Remove from history", R.drawable.ic_trash, null, () -> { tv.db.unwatch(tv.who(), w.key); tv.db.leave(tv.who()); then.run(); }));
        if (w.parent != null && !w.parent.isEmpty()) l.add(new SidePanel.Item("Remove all its episodes", R.drawable.ic_trash, null, () -> { if (t != null) tv.db.unwatch(tv.who(), t); tv.db.unwatch(tv.who(), w.parent); tv.db.leave(tv.who()); forgotten(w.title); then.run(); }));
        openPanel(w.title, w.sub, l);
    }

    void ask(String title, String example, String value, ConnectScreen.Done done) { go(new ConnectScreen(this, title, example, value, false, done)); }
    /** For keys and links, which are too long for a remote: with the QR code for the phone. */
    void askLong(String title, String example, String value, ConnectScreen.Done done) { go(new ConnectScreen(this, title, example, value, true, done)); }

    void makePin(Runnable then) { go(new SmallScreens.Pin(this, true, d -> { tv.pin(d); tv.unlocked = true; then.run(); })); }
    void needPin(Runnable then) {
        if (tv.unlocked) then.run();
        else if (!tv.hasPin()) makePin(then);
        else go(new SmallScreens.Pin(this, false, d -> { tv.unlocked = true; then.run(); }));
    }
    /** Always asks, even when adult titles are open. */
    void askPin(Runnable then) { go(new SmallScreens.Pin(this, false, d -> { tv.unlocked = true; then.run(); })); }
    /** For what only the admin decides, whoever sits here. Without a PIN everybody could come in as the admin anyway. */
    void needAdmin(String why, Runnable then) { if (tv.isAdmin()) then.run(); else askAdmin(why, then); }
    /** The same, but the admin has to type it too: whoever holds the remote now may be somebody else. */
    void askAdmin(String why, Runnable then) {
        if (!tv.hasPin()) { then.run(); return; }
        Tv.Person a = tv.me();
        for (Tv.Person p : tv.people()) if (p.id == tv.admin()) a = p;
        go(new SmallScreens.Pin(this, false, d -> then.run()).of(a).says(why));
    }
    /** People are changed by the admin; before anybody has said who they are, that takes the PIN. */
    void needChange(boolean nobody, Runnable then) { if (nobody) askAdmin("Only the admin changes people.", then); else needAdmin("Only the admin changes people.", then); }
    /** `then` runs when this person may come in: at once, or after their PIN. */
    void enter(Tv.Person p, Runnable then) {
        if (tv.hasPin(p.id)) go(new SmallScreens.Pin(this, false, d -> { tv.let(p); then.run(); }).of(p));
        else if (tv.hasPin() && !tv.unlocked && tv.limits().any() && !tv.limits(p.id).any()) askAdmin("It guards leaving " + tv.me().name + ".", then);      // a child does not become somebody without limits
        else then.run();
    }
    /** The app as somebody has it, until Back on their Home. */
    void seeAs(Tv.Person p) {
        dropEngine();
        tv.see(p);
        showHome();
        say("This is what " + p.name + " sees. Back ends it.", R.drawable.ic_eye, 5000);
    }
    void needPinIfSet(Runnable then) { if (tv.hasPin()) needPin(then); else then.run(); }

    /** After a login worked: choose what to keep the first time. */
    void connected(boolean fresh) { if (fresh) show(new SmallScreens.Choose(this)); else showSettings("TV services"); }

    private PhonePage phonePage() {
        if (phone != null) return phone;
        final Handset hand = new Handset(this);
        return phone = new PhonePage(new PhonePage.Host() {
            @Override public String send(PhonePage.Want w, java.util.Map<String, String> f) { return fromPhone(w, f); }
            @Override public String backup() throws org.json.JSONException { return guarded("restore") != null ? guarded("restore") : Backup.make(tv, store.prefs()); }
            @Override public byte[] file(String path) {
                switch (path) {
                    case "/": return Handset.painted(bytes("remote.html"));
                    case "/500.ttf": case "/600.ttf": case "/700.ttf": return bytes("fonts" + path);
                    case "/icon.png": try (InputStream in = getResources().openRawResource(R.drawable.app_icon_purple)) { return all(in); } catch (IOException e) { return null; }
                    default: return null;
                }
            }
            @Override public Object ask(String path, java.util.Map<String, String> f) throws org.json.JSONException {
                return path.equals("/do") && of(f, "what").matches("xtream|m3u|ways|site|os|subdl|trakt|mdblist|simkl|tmdb|omdb|guide|restore") ? fromPhone(null, f) : hand.answer(path, f);
            }
            @Override public void joined(String name) { main.post(() -> say(name + " is connected", R.drawable.ic_phone, 3000)); }
        }, new PhonePage.Phones(getSharedPreferences("phones", MODE_PRIVATE)));
    }

    PhonePage.Phones phones() { return phonePage().phones; }
    void newCode() { phonePage().fresh(); }
    PhonePage.Want want() { return card == null ? null : card.want; }
    View screen() { return screen; }
    View focused() { return root.findFocus(); }
    /** Whether Back would close the app. */
    boolean leaving() { return panel == null && (screen instanceof WelcomeScreen || screen instanceof WhoScreen && ((WhoScreen) screen).leaves()) || panel == null && web == null && below.isEmpty() && screen instanceof HomeScreen && !((HomeScreen) screen).web && inMenu(); }

    /** The page in words, for the phone. */
    String where() {
        View s = screen;
        return s instanceof PlayerScreen || s instanceof MultiScreen ? "Watching" : s instanceof HomeScreen ? ((HomeScreen) s).web ? "Websites" : "Home" : s instanceof ChannelsScreen ? "Live TV" : s instanceof BrowseScreen ? "Browsing"
                : s instanceof TitleScreen ? "About a title" : s instanceof SearchScreen ? "Search" : s instanceof SettingsScreen ? "Settings" : s instanceof MyListScreen ? "My list" : s instanceof HistoryScreen ? "History"
                : s instanceof RecordingsScreen ? "Recordings" : s == null && web != null ? "Website" : "";
    }

    /** A Kids profile cannot change the setup from a phone either. */
    private String guarded(String what) {
        if (tv.locked()) return "Choose on the TV who is watching first.";
        if (what.matches("text|site") || tv.isAdmin() || !tv.hasPin()) return null;
        return what.matches("xtream|m3u|ways|guide|restore") || !tv.limits().settings ? "Only the admin can do this. Choose them on the TV first." : null;
    }

    private void serve() { if (phones().any() && !phone.running()) try { phone.open(); } catch (IOException e) { phone.close(); Tv.log("phone", e); } }

    /** The phone page, running for a QR code that is on the screen. Null when it cannot start. */
    PhonePage phoneFor(ConnectScreen.Card c) {
        phonePage();
        if (!phone.running() && lastCard != c) phone.fresh();
        card = lastCard = c;
        phone.want = c.want;
        if (!phone.running()) try { phone.open(); } catch (IOException e) { phone.close(); return null; }
        return phone;
    }

    /** The VPN apps here. Most keep their service to themselves, so the known ones are looked for by name; the manifest lists the same. */
    static final String[] VPNS = {"ch.protonvpn.android", "com.nordvpn.android", "com.expressvpn.vpn", "com.surfshark.vpnclient.android", "com.privateinternetaccess.android", "de.mobileconcepts.cyberghost", "com.windscribe.vpn", "net.mullvad.mullvadvpn", "com.ixolit.ipvanish", "com.wireguard.android", "net.openvpn.openvpn", "de.blinkt.openvpn", "com.tailscale.ipn", "com.cloudflare.onedotonedotonedotone"};
    private java.util.Collection<String> vpnApps() {
        java.util.Set<String> l = new java.util.LinkedHashSet<>();
        for (android.content.pm.ResolveInfo r : getPackageManager().queryIntentServices(new Intent("android.net.VpnService"), 0))
            if (r.serviceInfo != null && start(r.serviceInfo.packageName) != null) l.add(r.serviceInfo.packageName);
        for (String v : VPNS) if (start(v) != null) l.add(v);
        return l;
    }
    private Intent start(String app) { Intent i = getPackageManager().getLeanbackLaunchIntentForPackage(app); return i != null ? i : getPackageManager().getLaunchIntentForPackage(app); }
    boolean hasVpnApp() { return !vpnApps().isEmpty(); }

    /** Android does not say which VPN app is the one connected, so with several it asks. */
    void openVpn() {
        java.util.List<SidePanel.Item> l = new ArrayList<>();
        for (String at : vpnApps()) {
            CharSequence name = at;
            try { name = getPackageManager().getApplicationInfo(at, 0).loadLabel(getPackageManager()); } catch (android.content.pm.PackageManager.NameNotFoundException ignored) { }
            l.add(new SidePanel.Item(name.toString(), R.drawable.ic_open, null, () -> { try { startActivity(start(at)); } catch (RuntimeException e) { say("That app did not open.", R.drawable.ic_alert, 3000); } }));
        }
        if (l.size() == 1) l.get(0).run.run(); else if (!l.isEmpty()) openPanel("Your VPN app", null, l);
    }

    /** The page stops with its QR code, unless the next screen shows one right away. */
    void phoneGone(ConnectScreen.Card c) {
        if (card != c) return;
        card = null;
        if (phone != null) phone.want = null;
        main.post(() -> { if (card == null && phone != null && !phone.phones.any()) phone.close(); });
    }

    private static String of(java.util.Map<String, String> f, String k) { String v = f.get(k); return v == null ? "" : k.equals("data") ? v : PhonePage.plain(v, 4000).trim(); }

    private String fromPhone(PhonePage.Want w, java.util.Map<String, String> f) {
        String no = guarded(of(f, "what"));
        if (no != null) return no;
        switch (of(f, "what")) {
            case "text": {
                if (w == null || w.typed == null) return "The TV is not asking for this now.";
                String t = PhonePage.plain(f.get("text"), w.url ? 4000 : 200);
                boolean send = !of(f, "done").isEmpty();
                main.post(() -> { if (card != null && card.want == w) w.typed.on(t, send); });
                return send ? "Sent to the TV." : "";
            }
            case "portal":
            case "xtream":
            case "m3u": {
                TvDb.Service s = new TvDb.Service();
                s.kind = of(f, "what"); s.name = of(f, "name"); s.server = of(f, "server"); s.user = of(f, "user"); s.pass = of(f, "pass"); s.guide = of(f, "guide"); s.more = of(f, "more");
                if (s.server.isEmpty()) return "Fill in the address first.";
                if (s.kind.equals("portal")) {
                    if (Portal.mac(s.user) == null) return "A MAC address has six pairs, such as 00:1A:79:12:34:56.";
                    s.kind = "xtream";
                    String name = of(f, "login");
                    s.pass = name.isEmpty() && s.pass.isEmpty() ? "" : name + ":" + s.pass;
                }
                Sync.tidy(s);
                for (TvDb.Service o : tv.services) if (o.kind.equals(s.kind) && o.user.equals(s.user) && !java.util.Collections.disjoint(Ways.all(o), Ways.all(s))) { s.id = o.id; if (s.xtream()) { s.more += "\n" + String.join("\n", Ways.all(o)); Sync.tidy(s); } }
                main.post(() -> { if (!(screen instanceof ConnectScreen) || !((ConnectScreen) screen).login(s)) { ConnectScreen c = new ConnectScreen(this, s); show(c); c.login(s); } });
                return "Sent. The TV is connecting now.";
            }
            case "ways": {
                TvDb.Service s = null;
                for (TvDb.Service o : tv.services) if (s == null && !o.off && o.xtream()) s = o;
                if (s == null) return "Add your Xtream login first.";
                int n = tv.more(s, of(f, "more"));
                return n == 0 ? "No new address in that." : "Added " + n + (n == 1 ? " address" : " addresses") + " to " + s.name + ".";
            }
            case "site": main.post(() -> enter(of(f, "url"), true)); return "Opening on the TV.";
            case "os": tv.keep("os.key", of(f, "key")); tv.keep("os.user", of(f, "user")); tv.keep("os.pass", of(f, "pass")); return "Saved.";
            case "subdl": tv.keep("subdl.key", of(f, "key")); return "Saved.";
            case "trakt": tv.keep("trakt.id", of(f, "id")); tv.keep("trakt.secret", of(f, "secret")); tv.keep("trakt.token", ""); return "Saved. Now sign in on the TV: Settings, Connected accounts, Trakt.";
            case "tmdb": {
                no = of(f, "key").isEmpty() ? null : discover.check(of(f, "key"));
                if (no != null) return no;
                tv.keep("tmdb.key", of(f, "key"));
                discover.forget();
                return "Saved. TMDB now adds to suggestions and reviews.";
            }
            case "mdblist": { String bad = tv.own.check(of(f, "key").trim()); if (bad != null) return bad; tv.keep("mdblist.key", of(f, "key").trim()); return "Saved. Choose your lists on the TV: Settings, Connected accounts."; }
            case "simkl": tv.own.leave("simkl"); tv.keep("simkl.id", of(f, "id").trim()); return "Saved. Now sign in on the TV: Settings, Connected accounts, Simkl.";
            case "omdb": tv.keep("omdb.key", of(f, "key")); return "Saved.";
            case "guide":
                if (tv.services.isEmpty()) return "Add a TV service first.";
                TvDb.Service one = tv.first();
                one.guide = of(f, "url");
                tv.db.save(one);
                tv.updateNow(one);
                return "Saved. The TV is getting the guide.";
            case "restore":
                try { Backup.restore(tv, store.prefs(), of(f, "data")); } catch (org.json.JSONException e) { return "That file is not a backup from this app."; }
                main.post(() -> { tv.again(); recreate(); });
                return "Restored. The TV is starting again.";
            default: return "Not understood.";
        }
    }

    /** From one of its own backups. How those are made stays as it is. */
    void restored(String text) {
        java.util.Map<String, String> mine = new java.util.HashMap<>();
        for (String k : new String[]{"where", "url", "user", "pass", "last"}) mine.put("auto." + k, tv.set("auto." + k, ""));
        try { Backup.restore(tv, store.prefs(), text); } catch (org.json.JSONException e) { say("That file is not a backup from this app.", R.drawable.ic_off, 4000); return; }
        for (java.util.Map.Entry<String, String> e : mine.entrySet()) tv.keep(e.getKey(), e.getValue());
        tv.again(); recreate();
    }

    /** The last address that did not open. */
    private String failed;

    // ---------------------------------------------------------------- side panel

    /** A picture moves right now, in the player or beside a list. */
    boolean playing() { return engine != null && engine.player != null && engine.player.isPlaying() || screen instanceof MultiScreen; }
    /** No more today: the page that says so takes the place of everything. */
    void timeOver() {
        if (screen instanceof TimeUpScreen || screen instanceof WhoScreen || screen instanceof SmallScreens.Pin || screen instanceof PersonScreen) return;
        dropEngine();
        if (web != null) closeWeb();
        show(new TimeUpScreen(this));
    }

    void needPinIfKids(Runnable r) { if (tv.me().kids) needPinIfSet(r); else r.run(); }

    SidePanel panel() { return panel; }
    boolean quiet() { return panel == null; }
    void say(String words, int icon, int ms) { pill(words, icon, ms); }
    void hush() { hidePill(); }
    void forgetPicture(String url) { previewFile(url).delete(); }

    void openPanel(String title, String sub, List<SidePanel.Item> items) { openPanel(title, sub, items, true); }

    void openPanel(String title, String sub, List<SidePanel.Item> items, boolean dim) {
        boolean still = panel != null;
        View was = focusBefore;
        closePanel();
        focusBefore = still && was != null && was.isAttachedToWindow() ? was : root.findFocus();
        panel = new SidePanel(this, title, sub, items, dim, still);
        root.addView(panel, new FrameLayout.LayoutParams(-1, -1));
        panel.focusFirst();
    }

    /** Where the highlight of the page goes once the panel over it closes, or null; a page that is drawn anew meanwhile puts another view there. */
    View before() { return panel == null ? null : focusBefore; }
    void before(View v) { if (panel != null) focusBefore = v; }

    void closePanel() {
        if (panel == null) return;
        SidePanel p = panel;
        panel = null;
        if (focusBefore != null && focusBefore.isAttachedToWindow()) focusBefore.requestFocus(); else if (screen != null) focusScreen();
        focusBefore = null;
        root.removeView(p);
    }

    private void showMenu() {
        savePreview();
        final String url = web.getUrl();
        String title = web.getTitle();
        if (title == null || title.isEmpty() || title.startsWith("http")) title = url == null ? "Page" : Store.host(url);
        final String name = title;
        List<SidePanel.Item> l = new ArrayList<>();
        if (blockedPopup != null) {
            final String u = blockedPopup;
            l.add(new SidePanel.Item("Open " + Store.host(u), R.drawable.ic_popup, null, () -> { blockedPopup = null; web.loadUrl(u); }));
        }
        l.add(new SidePanel.Item("Websites", R.drawable.ic_home, null, this::showWebsites));
        if (url != null) l.add(new SidePanel.Item("Save to My sites", R.drawable.ic_save, null, () -> {
            store.addSite(url, name);
            pill("Saved to My sites", R.drawable.ic_save, 2500);
        }));
        l.add(new SidePanel.Item("Search or enter address", R.drawable.ic_search, null, this::showSearch));
        l.add(new SidePanel.Item("Reload", R.drawable.ic_reload, null, () -> web.reload()));
        l.add(new SidePanel.Item("History", R.drawable.ic_history, null, this::showHistory));
        l.add(new SidePanel.Item("Desktop layout", R.drawable.ic_desktop, store.flag("desktop") ? "On" : "Off", () -> {
            store.flag("desktop", !store.flag("desktop"));
            applyLayout(web);
            web.reload();
        }));
        l.add(new SidePanel.Item("Allow pop-ups", R.drawable.ic_popup, store.flag("popups") ? "On" : "Off",
                () -> store.flag("popups", !store.flag("popups"))));
        openPanel(name, url == null ? null : Store.host(url), l);
    }

    void siteOptions(Store.Page p) {
        List<SidePanel.Item> l = new ArrayList<>();
        l.add(new SidePanel.Item("Open", R.drawable.ic_open, null, () -> open(p.url)));
        l.add(new SidePanel.Item("Remove from My sites", R.drawable.ic_remove, null, () -> { store.removeSite(p); showWebsites(); }));
        openPanel(p.title, Store.host(p.url), l);
    }

    void historyOptions(Store.Page p) {
        List<SidePanel.Item> l = new ArrayList<>();
        l.add(new SidePanel.Item("Open", R.drawable.ic_open, null, () -> open(p.url)));
        l.add(new SidePanel.Item("Save to My sites", R.drawable.ic_save, null, () -> {
            store.addSite(p.url, p.title);
            if (screen instanceof HomeScreen) redrawHome((HomeScreen) screen);
        }));
        boolean all = screen instanceof HomeScreen;                 // one card there stands for the whole site
        l.add(new SidePanel.Item(all ? "Remove from Continue" : "Remove from history", R.drawable.ic_trash, null, () -> {
            if (all) { String h = Store.host(p.url); for (Store.Page x : store.history) if (Store.host(x.url).equals(h)) forgetPicture(x.url); store.clear(h); forgotten(h); }
            else { store.removeHistory(p); previewFile(p.url).delete(); }
            if (screen instanceof HomeScreen) redrawHome((HomeScreen) screen); else if (screen instanceof HistoryScreen) { ((Screen) screen).again(); focusScreen(); }
        }));
        openPanel(p.title, Store.host(p.url), l);
    }

    void enter(String raw, boolean save) {
        String t = raw.trim();
        if (t.isEmpty()) return;
        if (tv.me().kids && tv.hasPin() && !tv.unlocked) { needPin(() -> enter(raw, save)); return; }
        String url;
        boolean search = false;
        if (t.matches("(?i)https?://.+")) url = t;
        else if (!t.contains(" ") && Patterns.WEB_URL.matcher(t).matches()) url = "https://" + t;
        else { url = "https://duckduckgo.com/?q=" + Uri.encode(t); search = true; }
        if (save && !search) store.addSite(url, Store.host(url));
        open(url);
    }

    // ---------------------------------------------------------------- message pill

    private void pill(String words, int icon, int ms) {
        hidePill();
        LinearLayout l = ui.line();
        l.setBackground(ui.round(Ui.INK, 48));
        l.setPadding(ui.px(44), ui.px(24), ui.px(44), ui.px(24));
        l.addView(ui.icon(icon, Ui.TEXT), ui.lp(34, 34, 0, 0));
        l.addView(ui.text(words, 30, 600, Ui.TEXT), ui.lp(-2, -2, 22, 0));
        FrameLayout.LayoutParams p = new FrameLayout.LayoutParams(-2, -2, Gravity.BOTTOM | Gravity.CENTER_HORIZONTAL);
        p.bottomMargin = ui.px(72);
        pill = l;
        root.addView(l, p);
        main.postDelayed(dropPill, ms);
    }

    private void hidePill() {
        main.removeCallbacks(dropPill);
        if (pill != null) root.removeView(pill);
        pill = null;
    }

    private void showSeek(int seconds, int length) {
        if (!(pill instanceof SeekBarView)) {
            hidePill();
            FrameLayout.LayoutParams p = new FrameLayout.LayoutParams(ui.px(1500), -2, Gravity.BOTTOM | Gravity.CENTER_HORIZONTAL);
            p.bottomMargin = ui.px(150);                   // clear of the player's own buttons
            pill = new SeekBarView(this);
            root.addView(pill, p);
        }
        main.removeCallbacks(dropPill);
        main.postDelayed(dropPill, 1800);
        ((SeekBarView) pill).set(seconds, length);
    }

    /** Fixed words from the page script, or "seek:position:length" in seconds; anything else is ignored. */
    void fromPage(String m) {
        if (web == null || screen != null || m == null) return;
        if (m.matches("seek:\\d{1,6}:\\d{1,6}")) {
            String[] n = m.split(":");
            showSeek(Integer.parseInt(n[1]), Integer.parseInt(n[2]));
            return;
        }
        switch (m) {
            case "pause": pill("Paused", R.drawable.ic_ok, 1100); break;
            case "play": pill("Playing", R.drawable.ic_ok, 1100); break;
            case "text": web.requestFocus();
                ((InputMethodManager) getSystemService(Context.INPUT_METHOD_SERVICE)).showSoftInput(web, 0);
        }
    }

    // ---------------------------------------------------------------- helpers

    static CharSequence ago(long t) {
        if (System.currentTimeMillis() - t < DateUtils.MINUTE_IN_MILLIS) return "just now";
        String s = DateUtils.getRelativeTimeSpanString(t, System.currentTimeMillis(), DateUtils.MINUTE_IN_MILLIS).toString();
        return s.equals("Yesterday") ? "yesterday" : s;
    }

    void background(Runnable r) { worker.execute(r); }

    private String asset(String name) { return new String(bytes(name), StandardCharsets.UTF_8); }
    private byte[] bytes(String name) { try (InputStream in = getAssets().open(name)) { return all(in); } catch (IOException e) { throw new IllegalStateException(e); } }
    private static byte[] all(InputStream in) throws IOException {
        ByteArrayOutputStream o = new ByteArrayOutputStream();
        byte[] b = new byte[8192];
        for (int n; (n = in.read(b)) > 0; ) o.write(b, 0, n);
        return o.toByteArray();
    }
}
