package dev.couch.browser;

import android.annotation.SuppressLint;
import android.content.res.ColorStateList;
import android.graphics.Color;
import android.graphics.drawable.GradientDrawable;
import android.view.Gravity;
import android.view.KeyEvent;
import android.view.View;
import android.view.animation.DecelerateInterpolator;
import android.widget.FrameLayout;
import android.widget.ImageView;
import android.widget.TextView;

import java.util.ArrayList;
import java.util.List;

/** The menu: a strip of icons at the left. While the highlight is in it, it lies open over the page, with names. */
@SuppressLint("ViewConstructor")
final class SideMenu extends FrameLayout {
    private static final int LEFT = 40, WIDE = 320, TALL = 64, STEP = 68, ICON = 34, TIME = 200;
    private ImageView sign;
    /** While the opening brings the logo here, its place is empty, also when the page is built again meanwhile. */
    static boolean away;
    void sign() { sign.setVisibility(away ? INVISIBLE : VISIBLE); sign.setAlpha(open ? 1 : QUIET); }
    private static final float QUIET = 0.62f;
    /** Where the logo is. */
    static final int SIGN_X = LEFT + 40 - 30, SIGN_Y = 53;
    private final Page page;
    private final Ui ui;
    /** The page's own colour under the icons, for what slides below them, and the dark that covers the page. */
    private final View under, shade;
    private final Layer icons, names;
    private final List<Place> places = new ArrayList<>();
    private Place here;
    private View bar;
    private boolean open;

    /** Fades as a whole without an extra picture in memory. */
    private static final class Layer extends FrameLayout {
        Layer(MainActivity app) { super(app); }
        @Override public boolean hasOverlappingRendering() { return false; }
    }

    private final class Place extends View {
        final View icon;
        final TextView name;
        Place(MainActivity app, String label, View icon, int top, boolean now, Runnable go) {
            super(app);
            this.icon = icon;
            name = ui.text(label, 28, 600, Ui.SOFT);
            Ui.oneLine(name);
            Ui.press(this);
            setContentDescription(label);
            setOnClickListener(v -> go.run());
            SideMenu.this.addView(this, ui.at(LEFT, top, WIDE, TALL));
            icons.addView(icon, ui.at(LEFT + (80 - ICON) / 2, top + (TALL - ICON) / 2, ICON, ICON));
            LayoutParams p = ui.at(LEFT + 80, top, WIDE - 90, TALL);
            name.setGravity(Gravity.CENTER_VERTICAL);
            names.addView(name, p);
            if (now) {
                here = this;
                setId(R.id.nav_here);
                bar = new View(app);
                bar.setBackground(ui.round(Ui.LINE, 3));
                icons.addView(bar, ui.at(LEFT - 12, top + 16, 5, TALL - 32));
            }
            places.add(this);
            paint(false);
        }
        void paint(boolean on) {
            setBackground(on ? ui.round(Ui.HI, 20) : null);
            int tone = on ? Ui.ON : this == here ? Ui.LINE : Ui.SOFT;
            name.setTextColor(tone);
            if (icon instanceof ImageView) ((ImageView) icon).setImageTintList(ColorStateList.valueOf(tone)); else if (icon instanceof Loading.Ring) ((Loading.Ring) icon).lit(on);
            icon.setAlpha(open || this == here ? 1 : QUIET);
            if (this == here && bar != null) bar.setAlpha(on ? 0 : 1);
        }
        @Override protected void onFocusChanged(boolean on, int way, android.graphics.Rect r) { super.onFocusChanged(on, way, r); paint(on); }
    }

    SideMenu(MainActivity app, Page page, String now) {
        super(app);
        this.page = page;
        ui = app.ui;
        setClipChildren(false);
        under = new View(app);
        under.setBackground(new GradientDrawable(GradientDrawable.Orientation.LEFT_RIGHT, new int[]{Color.WHITE, Color.WHITE, Color.WHITE, Color.TRANSPARENT}));
        addView(under, ui.at(0, 0, 126, -1));
        shade = new View(app);
        shade.setBackground(new GradientDrawable(GradientDrawable.Orientation.LEFT_RIGHT, new int[]{0xFF000000, 0xFC000000, 0xC8000000, 0x80000000, 0x59000000, 0x40000000}));
        shade.setAlpha(0);
        addView(shade, new LayoutParams(-1, -1));
        icons = new Layer(app);
        names = new Layer(app);

        // The sign over the icons, in line with the page's title; its name comes with the other names.
        sign = new ImageView(app);
        sign.setImageResource(R.drawable.brand);
        sign.setImageTintList(ColorStateList.valueOf(Ui.SOFT));       // the same quiet colour as the icons
        icons.addView(sign, ui.at(SIGN_X, SIGN_Y, 60, 48));
        sign();
        TextView brand = ui.title("LectusPlay", 44);
        brand.setGravity(Gravity.CENTER_VERTICAL);
        names.addView(brand, ui.at(LEFT + 78, 44, -2, 64));

        Tv tv = app.tv;
        boolean tvOn = !tv.services.isEmpty();
        int y = tvOn ? 120 : 280;
        String scope = Loading.scope(now);
        add("Search", scope == null ? "Search" : "Search " + scope.toLowerCase(java.util.Locale.ROOT), R.drawable.ic_search, y, now, () -> app.showSearch(scope));
        add("Home", "Home", R.drawable.ic_home, y += STEP, now, app::goHome);
        if (tvOn) {
            add("Live TV", "Live TV", R.drawable.ic_tv, y += STEP, now, app::showChannels);
            add("Movies", "Movies", R.drawable.ic_film, y += STEP, now, () -> app.showBrowse(Item.MOVIE));
            add("Shows", "Shows", R.drawable.ic_shows, y += STEP, now, () -> app.showBrowse(Item.SERIES));
        }
        // Music, photos and books are there, too, and may be all that somebody has.
        if (tvOn || !tv.yours.kinds().isEmpty()) add("My list", "My list", R.drawable.ic_heart, y += STEP, now, app::showMyList);
        add("History", "History", R.drawable.ic_history, y += STEP + 28, now, app::showHistory);
        add("Websites", "Websites", R.drawable.ic_globe, y += STEP, now, app::showSites);
        add("Phone remote", "Phone remote", R.drawable.ic_phone, y + STEP, now, app::showRemote);
        // Whoever watches now; a press asks again.
        face = new Faces.Face(app, tv.me().face, tv.me().color);
        whose = tv.who();
        me = new Place(app, tv.me().name, face, 784, false, () -> app.go(new WhoScreen(app, false)));
        face.setLayoutParams(ui.at(LEFT + 19, 784 + 11, 42, 42));
        Loading.Ring ring = new Loading.Ring(app);
        Place mark = new Place(app, "", ring, 856, false, () -> app.needAdmin("Only the admin changes the TV services.", () -> app.showSettings(tv.isAdmin() ? "TV services" : null)));
        TextView part = ui.text("", 24, 600, Ui.SOFT);              // under the ring while the menu is closed
        part.setGravity(Gravity.CENTER);
        addView(part, ui.at(LEFT, 914, 80, 32));
        ring.told = () -> {
            boolean on = ring.shown() && tv.isAdmin();             // how the services do is the admin's
            Ui.gone(mark, !on);
            Ui.gone(mark.name, !on);
            Ui.gone(ring, !on);
            Loading.set(mark.name, ring.words);
            Loading.set(part, open || !on ? "" : ring.part);
            mark.setContentDescription(ring.about);
        };
        add("Settings", "Settings", R.drawable.ic_gear, 962, now, () -> app.showSettings(null));
        if (here == null) (here = places.get(1)).setId(R.id.nav_here);      // a page without a place of its own
        names.setVisibility(INVISIBLE);
        names.setAlpha(0);
        addView(icons, new LayoutParams(-1, -1));
        addView(names, new LayoutParams(-1, -1));
        Loading.every(ring, ring::look);
        if (app.menuOpen) { set(true, true); post(() -> { if (!hasFocus()) set(false, false); }); }      // the page behind changed; the menu goes on closing
    }

    private void add(String key, String label, int icon, int top, String now, Runnable go) {
        boolean me = key.equals(now);
        new Place(page.app, label, ui.icon(icon, Ui.SOFT), top, me, () -> { if (me && page.app.top()) leave(); else go.run(); });
    }

    private final Faces.Face face;
    private final Place me;
    private final int whose;
    /** The name or the picture may have been changed on a page over this one. */
    @Override protected void onAttachedToWindow() {
        super.onAttachedToWindow();
        for (Tv.Person p : page.tv.people()) if (p.id == whose) { face.show(p.face, p.color); Loading.set(me.name, p.name); me.setContentDescription(p.name); }
    }

    void ground(int colour) { if (under != null) under.setBackgroundTintList(ColorStateList.valueOf(colour)); }

    boolean isOpen() { return open; }
    View here() { return here; }
    void enter() { here.requestFocus(); }

    /** Back to where the highlight was on the page. */
    void leave() {
        View v = page.last;
        if (v == null || !v.isAttachedToWindow() || !v.isShown() || !v.requestFocus()) page.focusFirst();
    }

    void set(boolean on, boolean atOnce) {
        if (on == open) return;
        open = on;
        page.app.menuOpen = on;
        for (Place p : places) p.paint(p.isFocused()); sign();
        float from = -ui.px(28);
        if (atOnce) { shade.setAlpha(1); names.setAlpha(1); names.setTranslationX(0); names.setVisibility(VISIBLE); return; }
        DecelerateInterpolator slow = new DecelerateInterpolator(1.6f);
        shade.animate().alpha(on ? 1 : 0).setDuration(TIME).setInterpolator(slow).start();
        if (on) { names.setVisibility(VISIBLE); if (names.getAlpha() == 0) names.setTranslationX(from); }
        names.animate().alpha(on ? 1 : 0).translationX(on ? 0 : from).setDuration(on ? TIME : TIME * 2 / 3).setInterpolator(slow)
                .withEndAction(() -> { if (!open) names.setVisibility(INVISIBLE); }).start();
    }

    // ---------------------------------------------------------------- keys

    @Override public boolean dispatchKeyEvent(KeyEvent e) {
        if (hasFocus() && e.getKeyCode() == KeyEvent.KEYCODE_DPAD_RIGHT) { if (e.getAction() == KeyEvent.ACTION_DOWN) leave(); return true; }
        return super.dispatchKeyEvent(e);
    }

    /** Up and down stay in the menu. */
    @Override public View focusSearch(View from, int way) {
        int step = way == FOCUS_UP ? -1 : way == FOCUS_DOWN ? 1 : 0;
        if (step != 0) for (int i = places.indexOf(from) + step; i >= 0 && i < places.size(); i += step) if (places.get(i).getVisibility() == VISIBLE) return places.get(i);
        return from;
    }

    /** Closed, it cannot be found by accident: only Left and Back lead here. */
    @Override public void addFocusables(ArrayList<View> l, int way, int mode) { if (open) super.addFocusables(l, way, mode); }
    @Override protected boolean onRequestFocusInDescendants(int way, android.graphics.Rect r) { return open && super.onRequestFocusInDescendants(way, r); }
}
