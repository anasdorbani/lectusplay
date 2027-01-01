package dev.couch.browser;

import android.annotation.SuppressLint;
import android.content.res.ColorStateList;
import android.graphics.Color;
import android.view.Gravity;
import android.view.KeyEvent;
import android.view.View;
import android.view.animation.DecelerateInterpolator;
import android.widget.FrameLayout;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import java.util.List;

/** Slides in from the right; used for menus, choices and confirmations. */
@SuppressLint("ViewConstructor")
final class SidePanel extends FrameLayout {
    /** Moves a value one step down (-1) or up (1), and says what it is now. */
    interface Shift { String by(int step); }
    interface Pick { void on(int index); }

    static final class Item {
        final String label, value;
        final int icon;
        final Runnable run;
        /** Something small at the very end of the row. */
        View end;
        /** Something small before the words of a heading. */
        View before;
        boolean head, checked, checks, keep;
        Shift shift;
        /** Opens everything a shift goes through. */
        Runnable list;
        String[] options;
        int chosen;
        Pick pick;

        Item(String label, int icon, String value, Runnable run) {
            this.label = label;
            this.icon = icon;
            this.value = value;
            this.run = run;
        }

        Item before(View v) { before = v; return this; }
        static Item head(String label) { Item i = new Item(label, 0, null, null); i.head = true; return i; }
        static Item check(String label, String value, boolean on, Runnable run) { Item i = new Item(label, 0, value, run); i.checks = true; i.checked = on; return i; }
        static Item shift(String label, String value, Shift s) { Item i = new Item(label, 0, value, null); i.shift = s; return i; }
        /** A row of small buttons, one of them chosen. The panel stays open. */
        static Item chips(String label, String[] options, int chosen, Pick p) { Item i = new Item(label, 0, null, null); i.options = options; i.chosen = chosen; i.pick = p; return i; }
        boolean warn;
        /** What is at the end of the row is too much just now. */
        Item warn(boolean on) { warn = on; return this; }
        Item keep() { keep = true; return this; }
        boolean front;
        /** The panel opens with this one highlighted. */
        Item front() { front = true; return this; }
    }

    private final MainActivity app;
    private final Ui ui;
    /** The highlight and the words on it: white over a film, like the player's icons, and the theme's colour elsewhere. */
    private final int hi, on, soft;
    private View first, chosen;
    /** Where Back goes instead of closing. */
    Runnable up;
    private final java.util.Map<Item, TextView> values = new java.util.HashMap<>();
    /** What is at the end of a row can change while the panel is open. */
    /** The words under the title. */
    private TextView under;
    /** They may be a whole story. */
    void tall() { if (under != null) { under.setMaxLines(16); under.setTextColor(Ui.SOFT); under.setLineSpacing(0, 1.2f); } }
    void under(String s) { if (under != null) Loading.set(under, s); }
    private final java.util.Map<Item, View> ticks = new java.util.HashMap<>();
    /** Its tick is as `checked` says now. */
    void check(Item i) { View v = ticks.get(i); if (v != null) v.setVisibility(i.checked ? VISIBLE : INVISIBLE); }
    void value(Item i, String s) { TextView t = values.get(i); if (t != null) Loading.set(t, s); }
    /** A line at the bottom that can change while the panel is open. */
    final TextView note;

    SidePanel(MainActivity app, String title, String sub, List<Item> items, boolean dim, boolean still) {
        super(app);
        this.app = app;
        ui = app.ui;
        boolean film = app.screen() instanceof PlayerScreen;
        hi = film ? Ui.TEXT : Ui.HI;
        on = film ? Ui.INK : Ui.ON;
        soft = film ? Ui.alpha(Ui.INK, 0xCC) : Ui.ON_SOFT;
        if (dim) setBackgroundColor(0x660A0B0E);
        LinearLayout box = ui.column();
        TextView t = ui.text(title, 44, 700, Ui.TEXT);
        t.setMaxLines(2);
        t.setEllipsize(android.text.TextUtils.TruncateAt.END);
        t.setPadding(ui.px(28), 0, ui.px(28), 0);
        box.addView(t);
        if (sub != null) {
            TextView s = ui.text(sub, 26, 500, Ui.DIM);
            s.setMaxLines(3);
            s.setEllipsize(android.text.TextUtils.TruncateAt.END);
            s.setPadding(ui.px(28), 0, ui.px(28), 0);
            box.addView(under = s, ui.lp(-1, -2, 0, 10));
        }
        boolean start = true;
        for (Item i : items) {
            if (i.head) {
                TextView h = ui.text(i.label, 26, 600, Ui.DIM);
                h.setPadding(ui.px(i.before == null ? 28 : 14), 0, 0, 0);
                if (i.before == null) box.addView(h, ui.lp(-1, -2, 0, start ? 30 : 26));
                else {
                    LinearLayout r = ui.line();
                    r.addView(i.before, ui.lp(34, 34, 28, 0));
                    r.addView(h);
                    box.addView(r, ui.lp(-1, -2, 0, start ? 30 : 26));
                }
            } else if (i.options != null) {
                TextView h = ui.text(i.label, 26, 600, Ui.DIM);
                h.setPadding(ui.px(28), 0, 0, 0);
                box.addView(h, ui.lp(-1, -2, 0, start ? 30 : 24));
                box.addView(chips(i), ui.lp(-1, -2, 28, 14));
            } else {
                View r = row(i);
                box.addView(r, ui.lp(-1, items.size() > 9 ? 74 : 84, 0, start ? 36 : 8));
                if (first == null) first = r;
                if (i.front || i.checked && chosen == null) chosen = r;
            }
            start = false;
        }
        note = ui.text("", 26, 500, Ui.DIM);
        note.setPadding(ui.px(28), ui.px(26), ui.px(28), 0);
        note.setVisibility(GONE);
        box.addView(note);
        ScrollView s = ui.scroller(60);
        s.setClipToPadding(true);
        Ui.clip(s);
        s.addView(box);
        FrameLayout card = new FrameLayout(app);
        int g = app.ground(), base = Color.rgb(Color.red(g) * 6 / 10, Color.green(g) * 6 / 10, Color.blue(g) * 6 / 10), rgb = base & 0xFFFFFF;
        card.setBackground(new android.graphics.drawable.GradientDrawable(android.graphics.drawable.GradientDrawable.Orientation.LEFT_RIGHT, new int[]{rgb, 0xA0000000 | rgb, 0xF2000000 | rgb, 0xFC000000 | rgb, base, base, base}));
        card.setPadding(ui.px(230), ui.px(84), ui.px(64), 0);
        box.setPadding(0, 0, 0, ui.px(70));
        card.addView(s);
        LayoutParams p = new LayoutParams(ui.px(900), -1, Gravity.END);
        addView(card, p);
        if (still) return;                                          // in place of another one
        setAlpha(0);
        animate().alpha(1).setDuration(160).start();
        card.setTranslationX(ui.px(120));
        card.animate().translationX(0).setDuration(220).setInterpolator(new DecelerateInterpolator(1.8f)).start();
    }

    private View chips(Item i) {
        Flow f = new Flow(app, ui.px(12), ui.px(12));
        for (int k = 0; k < i.options.length; k++) {
            final int n = k;
            TextView t = ui.pill(i.options[k], 58, 26, 0, Ui.TEXT, () -> { });
            t.setBackground(ui.round(k == i.chosen ? Ui.CHOSEN : Ui.GLASS, 29));
            t.setOnFocusChangeListener((v, lit) -> { t.setBackground(ui.round(lit ? hi : n == i.chosen ? Ui.CHOSEN : Ui.GLASS, 29)); t.setTextColor(lit ? on : Ui.TEXT); });
            t.setOnClickListener(v -> {
                i.chosen = n;
                for (int j = 0; j < f.getChildCount(); j++) if (j != n) f.getChildAt(j).setBackground(ui.round(Ui.GLASS, 29));
                i.pick.on(n);
            });
            f.addView(t);
            if (first == null || k == i.chosen && chosen == null) { if (first == null) first = t; if (k == i.chosen) chosen = t; }
        }
        return f;
    }

    private View row(Item i) {
        LinearLayout r = ui.line();
        Ui.press(r);
        r.setPadding(ui.px(28), 0, ui.px(28), 0);
        ImageView icon = i.icon == 0 && !i.checks ? null : ui.icon(i.checks ? R.drawable.ic_check : i.icon, Ui.TEXT);
        if (icon != null) r.addView(icon, ui.lp(30, 30, 0, 0));
        if (i.checks) ticks.put(i, icon);
        if (i.checks && !i.checked) icon.setVisibility(INVISIBLE);
        TextView label = ui.text(i.label, 30, 600, Ui.TEXT);
        Ui.oneLine(label);
        LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(0, -2, 1);
        p.leftMargin = icon == null ? 0 : ui.px(24);
        r.addView(label, p);
        TextView value = ui.text(i.value == null ? "" : i.shift != null ? "\u2039  " + i.value + "  \u203a" : i.value, i.value != null && i.value.length() > 14 ? 24 : 28, 500, i.warn ? Loading.WARN : Ui.DIM);
        r.addView(value, ui.lp(-2, -2, 16, 0));
        values.put(i, value);
        if (i.end != null) r.addView(i.end, ui.lp(18, 18, 16, 0));
        r.setContentDescription(i.label);
        r.setOnClickListener(v -> { if (i.list != null) { i.list.run(); return; } if (i.shift != null) { value.setText("\u2039  " + i.shift.by(1) + "  \u203a"); return; } if (!i.keep) app.closePanel(); i.run.run(); });
        if (i.shift != null) r.setOnKeyListener((v, k, e) -> {
            if (k != KeyEvent.KEYCODE_DPAD_LEFT && k != KeyEvent.KEYCODE_DPAD_RIGHT) return false;
            if (e.getAction() == KeyEvent.ACTION_DOWN) value.setText("\u2039  " + i.shift.by(k == KeyEvent.KEYCODE_DPAD_LEFT ? -1 : 1) + "  \u203a");
            return true;
        });
        r.setOnFocusChangeListener((v, lit) -> {
            r.setBackground(lit ? ui.round(hi, 20) : null);
            label.setTextColor(lit ? on : Ui.TEXT);
            value.setTextColor(lit ? soft : i.warn ? Loading.WARN : Ui.DIM);
            if (icon != null) icon.setImageTintList(ColorStateList.valueOf(lit ? on : Ui.TEXT));
        });
        return r;
    }

    void focusFirst() { View v = chosen != null ? chosen : first; if (v != null) v.requestFocus(); }

    void note(CharSequence s) { note.setText(s); note.setVisibility(VISIBLE); }

    /** Keeps the highlight inside the panel: looks only here, or something of the page behind could be nearer than the next row. */
    @Override public View focusSearch(View from, int direction) {
        View next = android.view.FocusFinder.getInstance().findNextFocus(this, from, direction);
        return next == null ? from : next;
    }
}
