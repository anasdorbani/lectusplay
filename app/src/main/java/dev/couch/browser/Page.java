package dev.couch.browser;

import android.annotation.SuppressLint;
import android.view.View;
import android.widget.FrameLayout;

/** A screen with the menu at its left, whose background takes the colour of what is highlighted. */
@SuppressLint("ViewConstructor")
abstract class Page extends FrameLayout implements Screen {
    final MainActivity app;
    final Ui ui;
    final Tv tv;
    int ground = Ui.INK;
    boolean closed;
    /** Large artwork, on the pages that have it. */
    Backdrop back;
    /** The menu, on pages that have a place in it, and what was highlighted on the page last. */
    SideMenu menu;
    View last, clock;
    private final Runnable watcher = this::changed;

    Page(MainActivity app, String here) {
        super(app);
        this.app = app;
        ui = app.ui;
        tv = app.tv;
        setBackgroundColor(ground);
        setClipChildren(false);
        if (here != null) {
            menu = new SideMenu(app, this, here);
            menu.ground(ground);
            menu.setZ(20);                                          // over all that the page adds later
            addView(menu, new LayoutParams(-1, -1));
            clock = clock();
        }
        tv.watch(watcher);
    }

    /** New titles or a new guide arrived. */
    void changed() { }

    @Override public void closed() {
        closed = true;
        tv.unwatch(watcher);
    }

    /** The colour of what is highlighted: it lights the page until its picture is there. The page itself stays black. */
    void ground(int tone) { if (back != null) back.tone(tone == theme ? 0 : tone); }

    /** Puts artwork behind the page. Goes in first, so everything else is on top. */
    void backdrop(boolean strong) {
        back = new Backdrop(app, strong);
        addView(back, 0, new LayoutParams(-1, -1));
    }

    int theme = Ui.HI;
    /** For pages without a picture of their own: black, and lit only by what is highlighted there. */
    void theme() {
        backdrop(true);
    }

    private String behind;
    /** Shows a picture there and takes over its colour. Nothing found: the page keeps the colour of its name. */
    void behind(String url, String name) {
        if (url == null || url.equals(behind)) return;
        behind = url;
        app.pics.behind(back, url, (a, atOnce) -> {
            if (closed) return;
            back.show(a, !atOnce);
            if (a != null) app.art = a;
            if (a != null) tint(a.tone); else behind = null;
        });
    }
    /** The colour of the picture that just came. */
    void tint(int tone) { ground(tone); }
    void noPicture() { behind = null; back.setTag(R.id.picture, null); back.show(null, true); }

    /** Runs once the highlight has rested somewhere for a moment. */
    private Runnable waiting;
    void settle(int ms, Runnable r) {
        removeCallbacks(waiting);
        waiting = r;
        postDelayed(r, ms);
    }

    /** At the top of the page: up goes nowhere. */
    void menu(View v) { if (v.getId() == NO_ID) v.setId(generateViewId()); v.setNextFocusUpId(v.getId()); }

    /** The time, small, in the corner. */
    /** Search inside this section, always at the top right, beside the clock. */
    android.widget.LinearLayout seek(String scope, int rest) {
        android.widget.LinearLayout b = ui.tool("Search " + scope.toLowerCase(java.util.Locale.ROOT), R.drawable.ic_search, 60, rest, () -> app.showSearch(scope));
        menu(b);
        b.setNextFocusRightId(b.getId());
        OnFocusChangeListener had = b.getOnFocusChangeListener();
        b.setOnFocusChangeListener((v, on) -> { had.onFocusChange(v, on); clock.setAlpha(on ? 0 : 1); });      // its name needs the room
        LayoutParams p = ui.at(0, 36, -2, 60);
        p.gravity = android.view.Gravity.END;
        p.rightMargin = ui.px(96);
        b.setZ(6);
        addView(b, p);
        ((LayoutParams) clock.getLayoutParams()).rightMargin = ui.px(96 + 60 + 26);
        return b;
    }

    private View clock() {
        android.widget.TextClock t = new android.widget.TextClock(app);
        android.widget.TextView style = ui.text("", 26, 600, Ui.SOFT);
        t.setTypeface(style.getTypeface());
        t.setTextSize(android.util.TypedValue.COMPLEX_UNIT_PX, style.getTextSize());
        t.setTextColor(Ui.SOFT);
        t.setIncludeFontPadding(false);
        t.setFormat12Hour("H:mm");
        LayoutParams p = ui.at(0, 54, -2, -2);
        p.gravity = android.view.Gravity.END;
        p.rightMargin = ui.px(96);
        t.setZ(5);
        addView(t, p);
        return t;
    }

    // ---------------------------------------------------------------- the menu

    @Override public void setBackgroundColor(int c) { super.setBackgroundColor(c); if (menu != null) menu.ground(c); }

    @Override public void requestChildFocus(View child, View focused) {
        super.requestChildFocus(child, focused);
        if (menu == null) return;
        if (child != menu) last = focused;
        menu.set(child == menu, false);
    }

    /** Left of the leftmost thing is the menu. A held key stops before it. */
    @Override public View focusSearch(View from, int way) {
        View to = super.focusSearch(from, way);
        if (menu == null || way != FOCUS_LEFT || to != null && to != from && beside(from, to)) return to;
        return app.held ? from : menu.here();
    }

    private final int[] a = new int[2], b = new int[2];
    private boolean beside(View from, View to) {
        from.getLocationInWindow(a);
        to.getLocationInWindow(b);
        return b[0] + to.getWidth() <= a[0] + ui.px(40);
    }

    private View rest;
    /** Holds the highlight, unseen, while there is nothing to highlight yet. */
    void rest() {
        if (rest == null) { rest = new View(app); Ui.press(rest); addView(rest, ui.at(Ui.LEFT, 540, 1, 1)); }
        rest.requestFocus();
    }
}
