package dev.couch.browser;

import android.animation.ObjectAnimator;
import android.annotation.SuppressLint;
import android.view.View;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import androidx.recyclerview.widget.RecyclerView;

import java.util.function.Supplier;

/**
 * A page that goes down: what matters most on the first screen, then rows in a fixed order, each only when there is something for it.
 * It moves by whole rows. Rows further down are built a moment later, so that opening the page only draws what is seen.
 */
@SuppressLint("ViewConstructor")
final class Under extends ScrollView {
    /** Where a row stands when the page has gone down to it; the small name is above. */
    private static final int TOP = 160;
    private final Page page;
    private final Ui ui;
    final LinearLayout sheet, head;
    private final LinearLayout[] rows;
    private final boolean[] words;
    private int at;
    private View name;

    /** `high`: where the first row begins. */
    Under(Page page, int high, int rows) {
        super(page.app);
        this.page = page;
        ui = page.ui;
        setFocusable(false);
        setVerticalScrollBarEnabled(false);
        setOverScrollMode(OVER_SCROLL_NEVER);
        setClipChildren(false);
        sheet = ui.column();
        sheet.setPadding(0, 0, 0, ui.px(700));                      // so that the last row can go up as well
        head = ui.column();
        head.setMinimumHeight(ui.px(high));
        sheet.addView(head, new LinearLayout.LayoutParams(-1, -2));
        this.rows = new LinearLayout[rows];
        words = new boolean[rows];
        for (int i = 0; i < rows; i++) { this.rows[i] = ui.column(); this.rows[i].setVisibility(GONE); sheet.addView(this.rows[i], ui.lp(-1, -2, 0, 0)); }
        addView(sheet, new LayoutParams(-1, -2));
    }

    /** What stands at the top once the first screen is gone. */
    void name(String title, String logo) {
        if (name != null) page.removeView(name);
        if (logo == null) { TextView t = ui.title(title, 40); Ui.oneLine(t); name = t; }
        else {
            ImageView i = new ImageView(page.app);
            i.setScaleType(ImageView.ScaleType.FIT_START);
            i.setContentDescription(title);
            page.app.pics.into(i, logo, ui.px(400), b -> { });
            android.widget.FrameLayout f = new android.widget.FrameLayout(page.app);
            f.addView(i);
            name = f;
        }
        name.setAlpha(at > ui.px(130) ? 1 : 0);
        page.addView(name, ui.at(Ui.LEFT, 60, 1000, 50));
    }

    /** Fills a row. `only`: it is just there to be read, and comes into view with the row after it. */
    void put(int i, String title, boolean only, Supplier<View> make) {
        int above = 0;
        for (int k = 0; k < i; k++) if (rows[k].getVisibility() == VISIBLE) above++;
        words[i] = only;
        if (above < 2) fill(i, title, make); else postDelayed(() -> { if (!page.closed) fill(i, title, make); }, 500 + 100L * i);
    }
    private void fill(int i, String title, Supplier<View> make) {
        LinearLayout r = rows[i];
        boolean had = r.hasFocus();
        r.removeAllViews();
        if (title != null) r.addView(ui.text(title, 30, 600, Ui.TEXT), ui.lp(-2, 40, Ui.LEFT, 0));
        r.setClipChildren(false);
        r.addView(make.get(), ui.lp(-1, -2, 0, title == null ? 0 : 14));       // the ring of a picture grows, and the title stays free
        r.setPadding(0, 0, 0, ui.px(48));
        r.setVisibility(VISIBLE);
        if (had) r.requestFocus();
    }
    void drop(int i) { rows[i].removeAllViews(); rows[i].setVisibility(GONE); }
    View row(int i) { return rows[i]; }

    // ---------------------------------------------------------------- going down

    /** The page itself says where it stands. */
    @Override protected int computeScrollDeltaToGetChildRectOnScreen(android.graphics.Rect r) { return 0; }
    @Override public boolean arrowScroll(int way) { return false; }

    /** Up and down come to where a row was left, the first time to its beginning, and not to whatever is nearest. */
    @Override public View focusSearch(View from, int way) {
        View v = super.focusSearch(from, way);
        RecyclerView l = v == null || way != FOCUS_DOWN && way != FOCUS_UP ? null : list(v);
        if (l == null || l == list(from)) return v;
        View was = left.get(l);
        if (was != null && was.isShown() && list(was) == l) return was;
        for (int i = 0; i < l.getChildCount(); i++) { View c = l.getChildAt(i); if (c.getLeft() < 0) continue; java.util.ArrayList<View> f = c.getFocusables(FOCUS_DOWN); if (!f.isEmpty()) return f.get(0); }
        return v;
    }
    private final java.util.Map<RecyclerView, View> left = new java.util.HashMap<>();
    private static RecyclerView list(View v) {
        for (android.view.ViewParent p = v.getParent(); p != null; p = p.getParent()) if (p instanceof RecyclerView) return (RecyclerView) p;
        return null;
    }

    @Override public void requestChildFocus(View child, View focused) {
        super.requestChildFocus(child, focused);
        RecyclerView l = list(focused);
        if (l != null) left.put(l, focused);
        if (head.hasFocus()) { to(0); return; }
        for (int i = 0; i < rows.length; i++) if (rows[i].hasFocus()) { to(place(i)); return; }
    }

    private int place(int i) {
        int top = rows[i].getTop(), end = rows[i].getBottom() - ui.px(48);
        for (int k = i - 1; k >= 0 && end - rows[k].getTop() < getHeight() - ui.px(TOP); k--) if (rows[k].getVisibility() == VISIBLE) { if (!words[k]) break; top = rows[k].getTop(); }
        int first = end - getHeight() + ui.px(16);                 // what shows it whole with the first screen still there
        if (first <= ui.px(130)) return Math.max(0, first);
        return at > ui.px(130) && top - at >= ui.px(TOP) - 1 && end - at <= getHeight() ? at : top - ui.px(TOP);
    }

    private void to(int y) {
        if (y == at) return;
        at = y;
        boolean down = y > ui.px(130);
        ObjectAnimator a = ObjectAnimator.ofInt(this, "scrollY", y);
        a.setInterpolator(Veil.EASE);
        a.setDuration(340).start();
        if (name != null) name.animate().alpha(down ? 1 : 0).setDuration(200).start();
        if (page.back != null) page.back.dim(down);
        // What is left of a row under the small name would only disturb it.
        for (int i = -1; i < rows.length; i++) { View v = i < 0 ? head : rows[i]; v.animate().alpha(down && v.getTop() - y < ui.px(TOP) - 1 ? 0 : 1).setDuration(200).start(); }
    }
    int at() { return at; }
}
