package dev.couch.browser;

import android.annotation.SuppressLint;
import android.graphics.Color;
import android.view.KeyEvent;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import java.util.Map;

/** What critics and viewers thought: the marks large, then what people wrote. OK opens a whole review. */
@SuppressLint("ViewConstructor")
final class ReviewsScreen extends Page {
    private final ScrollView scroll, whole;
    private final LinearLayout out;
    private final TextView text;
    private View from;

    ReviewsScreen(MainActivity app, String name, int tone, Discover.Scores s) {
        super(app, null);
        theme();
        ground(tone);
        LinearLayout left = ui.column();
        TextView t = ui.title(name, name.length() > 26 ? 48 : name.length() > 14 ? 64 : 80);
        t.setMaxLines(3);
        left.addView(t, ui.lp(-1, -2, 0, 0));
        for (Map.Entry<String, String> m : s.marks.entrySet()) {
            LinearLayout r = ui.line();
            TextView v = ui.title(m.getValue(), 60);
            LinearLayout logo = ui.line();
            logo.addView(ui.source(m.getKey(), m.getValue(), 48), ui.lp(-2, Ui.logo(m.getKey(), m.getValue()) == 0 ? -2 : 48, 0, 0));
            r.addView(logo, ui.lp(190, -1, 0, 0));
            r.addView(v);
            left.addView(r, ui.lp(-1, 84, 0, left.getChildCount() == 1 ? 28 : 4));
        }
        java.util.Set<String> from = new java.util.LinkedHashSet<>();
        if (s.marks.containsKey("Rotten Tomatoes") || s.marks.containsKey("IMDb") || s.marks.containsKey("Metacritic")) from.add("Wikidata");
        if (s.omdb) from.add("OMDb");
        if (!s.said.isEmpty()) from.add("Wikipedia (CC BY-SA)");
        for (String n : new String[]{"TMDB", "TVmaze", "Trakt"}) if (s.marks.containsKey(n)) from.add(n);
        TextView by = ui.text(android.text.TextUtils.join(", ", from), 24, 500, Ui.DIM);
        by.setLineSpacing(0, 1.2f);
        left.addView(by, ui.lp(-1, -2, 0, 28));
        addView(left, ui.at(96, 130, 500, -2));

        scroll = ui.scroller(80);
        Ui.clip(scroll);
        out = ui.column();
        out.setPadding(0, ui.px(20), 0, ui.px(80));
        scroll.addView(out);
        addView(scroll, ui.at(660, 100, 1164, -1));
        whole = ui.scroller(0);
        text = ui.text("", 32, 500, Ui.TEXT);
        text.setLineSpacing(0, 1.35f);
        text.setPadding(0, ui.px(30), 0, ui.px(100));
        whole.addView(text);
        Ui.press(whole);
        whole.setClickable(false);
        whole.setVisibility(GONE);
        Ui.clip(whole);
        addView(whole, ui.at(660, 100, 1100, -1));

        java.util.List<Discover.Review> all = new java.util.ArrayList<>(s.reviews);
        if (!s.said.isEmpty()) {
            Discover.Review r = new Discover.Review();
            r.who = "What critics said"; r.from = "Wikipedia"; r.day = ""; r.text = android.text.TextUtils.join("\n\n", s.said);
            all.add(0, r);
        }
        for (Discover.Review r : all) {
            LinearLayout c = ui.column();
            Ui.press(c);
            c.setPadding(ui.px(36), ui.px(28), ui.px(36), ui.px(30));
            TextView who = ui.text(r.who, 30, 700, Ui.TEXT), mark = ui.text(r.mark > 0 ? r.mark + "/10" : "", 30, 700, Ui.TEXT), what = ui.text(r.text, 28, 500, Ui.SOFT);
            what.setMaxLines(4);
            what.setEllipsize(android.text.TextUtils.TruncateAt.END);
            what.setLineSpacing(0, 1.25f);
            Ui.oneLine(who);
            LinearLayout h = ui.line();
            h.addView(who, new LinearLayout.LayoutParams(0, -2, 1));
            h.addView(mark, ui.lp(-2, -2, 24, 0));
            View from1 = ui.source(r.from, "", 30);
            h.addView(from1, ui.lp(-2, Ui.logo(r.from, "") == 0 ? -2 : 30, 20, 0));
            c.addView(h, ui.lp(-1, -2, 0, 0));
            c.addView(what, ui.lp(-1, -2, 0, 12));
            c.setBackground(ui.round(0, 26));
            c.setOnFocusChangeListener((v, on) -> { c.setBackground(ui.round(on ? Ui.HI : 0, 26)); who.setTextColor(on ? Ui.ON : Ui.TEXT); mark.setTextColor(on ? Ui.ON : Ui.TEXT); tint(from1, r.from, on); what.setTextColor(on ? Ui.ON_SOFT : Ui.SOFT); });
            c.setOnClickListener(v -> read(c, r));
            out.addView(c, ui.lp(-1, -2, 0, out.getChildCount() == 0 ? 0 : 8));
        }
        if (all.isEmpty()) {
            TextView none = ui.text("No written reviews found.", 30, 500, Ui.SOFT);
            none.setFocusable(true);
            out.addView(none, ui.lp(-1, -2, 20, 10));
        }
    }

    /** The name of a source, or a logo that is only white, turns dark on the white card. */
    private static void tint(View v, String from, boolean on) {
        if (v instanceof TextView) ((TextView) v).setTextColor(on ? Ui.ON : Ui.SOFT);
        else if (from.equals("Trakt")) ((android.widget.ImageView) v).setColorFilter(on ? Ui.ON : 0, on ? android.graphics.PorterDuff.Mode.SRC_IN : android.graphics.PorterDuff.Mode.DST);
    }

    private void read(View c, Discover.Review r) {
        from = c;
        text.setText((r.who + (r.mark > 0 ? ", " + r.mark + "/10" : "") + (r.day.isEmpty() ? "" : ", " + r.day) + " \u00b7 " + r.from + "\n\n" + r.text));
        whole.scrollTo(0, 0);
        whole.setVisibility(VISIBLE);
        scroll.setVisibility(GONE);
        whole.requestFocus();
    }

    @Override public boolean key(KeyEvent e) {
        if (whole.getVisibility() != VISIBLE) return false;
        int k = e.getKeyCode();
        if (k == KeyEvent.KEYCODE_DPAD_UP || k == KeyEvent.KEYCODE_DPAD_DOWN) { if (e.getAction() == KeyEvent.ACTION_DOWN) whole.smoothScrollBy(0, ui.px(k == KeyEvent.KEYCODE_DPAD_DOWN ? 420 : -420)); return true; }
        if (k == KeyEvent.KEYCODE_DPAD_CENTER || k == KeyEvent.KEYCODE_ENTER) { if (e.getAction() == KeyEvent.ACTION_UP) back(); return true; }
        return false;
    }

    @Override public boolean back() {
        if (whole.getVisibility() != VISIBLE) return false;
        whole.setVisibility(GONE);
        scroll.setVisibility(VISIBLE);
        if (from != null) from.requestFocus();
        return true;
    }

    @Override public void focusFirst() { out.getChildAt(0).requestFocus(); }
}
