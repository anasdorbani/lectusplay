package dev.couch.browser;

import android.annotation.SuppressLint;
import android.content.res.ColorStateList;
import android.graphics.Color;
import android.graphics.drawable.GradientDrawable;
import android.view.Gravity;
import android.view.KeyEvent;
import android.view.View;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;

import java.util.List;

/** "Who's watching?": Home of the highlighted person is made ready behind the page. */
@SuppressLint("ViewConstructor")
final class WhoScreen extends Page {
    /** So many are seen at once, with "Add". More go on to the right. */
    static final int MOST = 7;
    private static final int EDGE = 110;
    private final TextView head;
    private final LinearLayout row, change;
    /** Nothing is before this page. */
    private final boolean first;
    private int size, want;
    /** `placed`: the highlight is where it belongs. While the row is filled the system puts it on any of them. */
    private boolean changing, gone, placed;
    /** Home of `homeOf`, unseen, and what it was made from. */
    private HomeScreen home;
    private Tv.Person at, homeOf;
    private Object homeFrom, homeWith;

    WhoScreen(MainActivity app, boolean first) {
        super(app, null);
        this.first = first;
        want = tv.who();
        tv.keep("metwho", true);
        ImageView sign = new ImageView(app);
        sign.setImageResource(R.drawable.brand);
        LayoutParams p = ui.at(0, 60, 60, 48);
        p.gravity = Gravity.CENTER_HORIZONTAL;
        addView(sign, p);
        head = ui.title("", 76);
        head.setGravity(Gravity.CENTER);
        addView(head, ui.at(0, 291, -1, -2));
        row = ui.line();
        row.setGravity(Gravity.CENTER_HORIZONTAL);
        row.setClipChildren(false);
        android.widget.HorizontalScrollView all = ui.strip(EDGE + 90);
        all.setFillViewport(true);
        all.addView(row);
        addView(all, ui.at(0, 474, -1, 340));
        change = ui.tool("Change people", R.drawable.ic_pencil, 62, Ui.GLASS, this::change);
        LayoutParams q = ui.at(0, 0, -2, 62);
        q.gravity = Gravity.END | Gravity.BOTTOM;
        q.rightMargin = ui.px(58);
        q.bottomMargin = ui.px(43);
        addView(change, q);
        change.setId(generateViewId());
        change.setNextFocusLeftId(change.getId());
        change.setNextFocusRightId(change.getId());
        change.setNextFocusDownId(change.getId());
        fill();
    }

    // ---------------------------------------------------------------- the people

    private void fill() {
        placed = false;
        row.removeAllViews();
        List<Tv.Person> l = tv.people();
        boolean add = !changing;
        int n = Math.min(MOST, l.size() + (add ? 1 : 0)), gap = n > 5 ? 44 : 56;
        size = Math.min(250, (1700 - gap * (n - 1)) / n);
        row.setPadding(l.size() + (add ? 1 : 0) > MOST ? ui.px(EDGE) : 0, 0, l.size() + (add ? 1 : 0) > MOST ? ui.px(EDGE) : 0, 0);
        head.setText(changing ? "Who do you want to change?" : "Who\u2019s watching?");
        for (Tv.Person p : l) {
            Faces.Face f = new Faces.Face(app, p.face, p.color);
            // Only where a PIN will be asked now.
            tile(p.name, f, changing ? R.drawable.ic_pencil : asked(p) ? R.drawable.ic_padlock : 0, gap, () -> pick(p), () -> { if (here(p)) edit(p); else app.needChange(first, () -> edit(p)); }, p);
        }
        if (add) {
            android.widget.FrameLayout f = new android.widget.FrameLayout(app);
            f.setBackground(empty(false));
            f.addView(plus = ui.icon(R.drawable.ic_plus, Ui.SOFT), new LayoutParams(ui.px(size * 0.3f), ui.px(size * 0.3f), Gravity.CENTER));
            tile("Add", f, 0, gap, () -> app.needChange(first, () -> app.go(new PersonScreen(app, null, x -> want = x.id))), null, null);
        }
        Ui.closeEnds(row);
    }

    private ImageView plus;
    /** The place where nobody is yet. */
    private GradientDrawable empty(boolean on) { GradientDrawable g = ui.round(0, size / 2); g.setStroke(ui.px(on ? 6 : 2), on ? Color.WHITE : 0x33FFFFFF); return g; }

    private void tile(String name, View face, int mark, int gap, Runnable go, Runnable more, Tv.Person p) {
        LinearLayout c = ui.column();
        c.setGravity(Gravity.CENTER_HORIZONTAL);
        Ui.press(c);
        c.addView(face, ui.lp(size, size, 0, 0));
        LinearLayout w = ui.line();
        TextView n = ui.text(name, 32, 600, Ui.SOFT);
        Ui.oneLine(n);
        n.setMaxWidth(ui.px(size - (mark == 0 ? 0 : 38)));
        w.addView(n);
        ImageView i = mark == 0 ? null : ui.icon(mark, Ui.SOFT);
        if (i != null) w.addView(i, ui.lp(28, 28, 10, 0));
        c.addView(w, ui.lp(-2, 40, 0, 32));
        c.setContentDescription(name);
        c.setPivotX(ui.px(size) / 2f);
        c.setPivotY(ui.px(size) / 2f);
        c.setOnFocusChangeListener((v, on) -> {
            if (gone) return;
            if (face instanceof Faces.Face) ((Faces.Face) face).ring(on ? ui.px(6) : 0, on ? ui.px(6) : 0); else { face.setBackground(empty(on)); plus.setImageTintList(ColorStateList.valueOf(on ? Color.WHITE : Ui.SOFT)); }
            n.setTextColor(on ? Color.WHITE : Ui.SOFT);
            if (i != null) i.setImageTintList(ColorStateList.valueOf(on ? Color.WHITE : Ui.SOFT));
            c.animate().scaleX(on ? 1.06f : 1).scaleY(on ? 1.06f : 1).setDuration(150).start();
            if (!on) return;
            change.setNextFocusUpId(c.getId());
            if (p == null) return;
            if (!placed) return;
            want = p.id;
            at = p;
            settle(300, this::prepare);
        });
        c.setOnClickListener(v -> { if (!gone) go.run(); });
        c.setOnLongClickListener(more == null ? null : v -> { if (!gone) more.run(); return true; });
        c.setTag(p);
        c.setId(generateViewId());
        c.setNextFocusUpId(c.getId());
        c.setNextFocusDownId(change.getId());
        row.addView(c, ui.lp(size, -2, row.getChildCount() == 0 ? 0 : gap, 0));
    }

    /** The one who sits here already does not type it again. */
    private boolean here(Tv.Person p) { return !first && p.id == tv.who() && tv.seeing() == null && !tv.locked(); }
    private boolean asked(Tv.Person p) { return !here(p) && (tv.hasPin(p.id) || tv.hasPin() && !tv.unlocked && tv.limits().any() && !tv.limits(p.id).any()); }

    private void change() { app.needChange(first, this::changeNow); }
    private void changeNow() {
        List<Tv.Person> l = tv.people();
        if (l.size() == 1) { edit(l.get(0)); return; }
        changing(!changing);
        focusFirst();
    }

    private void changing(boolean on) {
        changing = on;
        ((ImageView) change.getChildAt(0)).setImageResource(on ? R.drawable.ic_check : R.drawable.ic_pencil);
        ((TextView) change.getChildAt(1)).setText(on ? "Done" : "Change people");
        change.setContentDescription(on ? "Done" : "Change people");
        fill();
    }

    private void edit(Tv.Person p) { want = p.id; app.go(new PersonScreen(app, p, x -> want = x.id)); }

    // ---------------------------------------------------------------- Home behind it

    /** Also when more titles came in, or somebody was changed. */
    private void prepare() {
        if (closed || gone || at == null || changing || app.screen() != this || asked(at) || !tv.same(at)) return;      // nothing of somebody's before their PIN, and never from other lists than theirs
        if (home != null && homeOf.id == at.id && homeOf.kids == at.kids && homeFrom == tv.catalog && homeWith == app.discover.home) return;
        drop();
        homeOf = at;
        homeFrom = tv.catalog;
        homeWith = app.discover.home;
        home = tv.as(at, () -> new HomeScreen(app, false));
        app.under(home);
        home.ready();
    }

    /** The rows of Home are made: they have to be in the page before it is seen. */
    void weave() { if (home != null && !gone) tv.as(homeOf, () -> { home.weave(true); return null; }); }

    private void drop() {
        if (home == null) return;
        home.closed();
        app.gone(home);
        home = null;
    }

    @Override void changed() { settle(500, this::prepare); }

    // ---------------------------------------------------------------- choosing

    private void pick(Tv.Person p) {
        if (changing) { edit(p); return; }
        if (here(p)) enter(p); else app.enter(p, () -> enter(p));
    }

    private void enter(Tv.Person p) {
        if (gone) return;
        if (home != null && homeOf.id != p.id) drop();
        at = p;
        gone = true;
        boolean other = p.id != tv.who();
        if (p.kids != tv.me().kids) app.discover.forget(); else if (other) app.discover.other();
        if (tv.sit(p)) drop();
        if (home == null) { home = new HomeScreen(app, false); app.under(home); home.ready(); }
        HomeScreen h = home;
        home = null;
        View mine = null;
        for (int i = 0; i < row.getChildCount(); i++) { View v = row.getChildAt(i); if (v.getTag() instanceof Tv.Person && ((Tv.Person) v.getTag()).id == p.id) mine = v; }
        app.reveal(h, this, mine, first);
        app.tick();
    }

    // ---------------------------------------------------------------- the rest of a page

    @Override public boolean key(KeyEvent e) { return Start.mute(e); }

    @Override public boolean back() {
        if (gone) return true;
        if (changing) { changing(false); focusFirst(); return true; }
        if (!first) return false;
        app.finish();
        return true;
    }

    @Override public void focusFirst() {
        View v = row.getChildAt(0);
        for (int i = 0; i < row.getChildCount(); i++) if (row.getChildAt(i).getTag() instanceof Tv.Person && ((Tv.Person) row.getChildAt(i).getTag()).id == want) v = row.getChildAt(i);
        placed = true;
        if (v.isFocused()) v.getOnFocusChangeListener().onFocusChange(v, true); else v.requestFocus();
    }
    @Override public void again() { if (tv.people().size() < 2 && changing) changing(false); else fill(); focusFirst(); }
    @Override public void closed() { super.closed(); drop(); }
    /** Back would close the app. */
    boolean leaves() { return first && !changing; }
    /** For the tests: whose Home is ready. */
    int ready() { return home == null ? -1 : homeOf.id; }
}
