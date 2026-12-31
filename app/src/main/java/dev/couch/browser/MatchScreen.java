package dev.couch.browser;

import android.annotation.SuppressLint;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.TextView;

import org.json.JSONException;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;

/** The titles Home is not sure about, one after the other: which one is it, by its poster. */
@SuppressLint("ViewConstructor")
final class MatchScreen extends Page {
    private final TextView title, file, name, about;
    private final LinearLayout buttons, row;
    private final android.widget.HorizontalScrollView across;
    private final Bones bones;
    private final List<JSONObject> all = new ArrayList<>();
    private int at, asked;
    private boolean sent;

    MatchScreen(MainActivity app) {
        super(app, "Settings");
        theme();
        clock.setVisibility(GONE);
        addView(title = ui.title("Which one is it?", 60), ui.at(Ui.LEFT, 50, 1600, -2));
        file = ui.text("", 27, 500, Ui.SOFT);
        Ui.oneLine(file);
        file.setEllipsize(android.text.TextUtils.TruncateAt.MIDDLE);
        addView(file, ui.at(Ui.LEFT, 142, 1660, 40));
        buttons = ui.line();
        addView(buttons, ui.at(Ui.LEFT, 206, -2, 66));
        across = ui.strip(120);
        row = ui.line();
        row.setGravity(android.view.Gravity.TOP);
        row.setClipChildren(false);
        row.setPadding(ui.px(Ui.LEFT - Poster.GAP), 0, ui.px(96), 0);
        across.addView(row);
        addView(across, ui.at(0, 310, -1, 480));
        name = ui.text("", 32, 700, Ui.TEXT);
        Ui.oneLine(name);
        addView(name, ui.at(Ui.LEFT, 800, 1600, -2));
        about = ui.text("", 27, 500, Ui.SOFT);
        about.setMaxLines(3);
        about.setEllipsize(android.text.TextUtils.TruncateAt.END);
        about.setLineSpacing(0, 1.25f);
        addView(about, ui.at(Ui.LEFT, 850, 1400, -2));
        bones = new Bones(app).tiles(Ui.LEFT, 322, 232, 348, 7);
        addView(bones, new LayoutParams(-1, -1));
        bones.start();
        tv.ask(() -> tv.home.admin("GET", "/v1/library/unsure", null), (o, why) -> {
            if (closed) return;
            if (o == null) { bones.stop(); app.say(Home.says(why), R.drawable.ic_alert, 4500); app.pop(); return; }
            all.addAll(Deep.list(o.opt("items")));
            next();
        });
    }

    private JSONObject one() { return all.get(at); }

    /** The one that is asked about now; without any left the page goes. */
    private void next() {
        if (all.isEmpty()) { bones.stop(); app.say("Every title is known now", R.drawable.ic_check, 3000); app.pop(); return; }
        at %= all.size();
        JSONObject x = one();
        title.setText("Which one is it?" + (all.size() > 1 ? "   " + (at + 1) + " of " + all.size() : ""));
        file.setText(x.optString("file").isEmpty() ? called(x) : x.optString("file"));
        buttons.removeAllViews();
        button("Search another name", R.drawable.ic_search, () -> app.ask("What is it called?", "Name, and the year if you know it", called(x), v -> { if (!v.trim().isEmpty()) look(v.trim()); }));
        button("None of these", R.drawable.ic_off, () -> send("none", "", "It keeps the name of its file"));
        if (all.size() > 1) button("Later", R.drawable.ic_right, () -> { at++; next(); });
        Ui.closeEnds(buttons);
        look(called(x));
    }
    private static String called(JSONObject x) { return x.optString("name") + (x.optInt("year") > 0 ? " " + x.optInt("year") : ""); }
    private void button(String s, int icon, Runnable press) { View b = ui.button(s, icon, 66, Ui.GLASS, press); menu(b); buttons.addView(b, ui.lp(-2, 66, buttons.getChildCount() == 0 ? 0 : 14, 0)); }

    /** "Metropolis 1927": a year at the end is one, unless it is all there is. */
    static String[] parts(String s) { java.util.regex.Matcher m = java.util.regex.Pattern.compile("(.+?)[\\s,(]+((?:18|19|20)\\d\\d)\\)?").matcher(s.trim()); return m.matches() ? new String[]{m.group(1), m.group(2)} : new String[]{s.trim(), "0"}; }

    private void look(String words) {
        final int mine = ++asked;
        row.removeAllViews();
        across.scrollTo(0, 0);
        name.setText("");
        about.setText("");
        bones.start();
        if (!buttons.hasFocus()) buttons.getChildAt(0).requestFocus();
        String[] p = parts(words);
        String at = "/v1/library/match/" + Http.enc(one().optString("id")) + "?q=" + Http.enc(p[0]) + "&year=" + p[1];
        tv.calmly(() -> tv.home.admin("GET", at, null), (o, why) -> {
            if (closed || mine != asked) return;
            bones.stop();
            List<JSONObject> l = o == null ? new ArrayList<>() : Deep.list(o.opt("found"));
            if (l.isEmpty()) { name.setText(o == null ? Home.says(why) : "Nothing is called \u201c" + words + "\u201d"); about.setText(o == null ? "" : "Try another name, as it stands on the cover or in its own language."); return; }
            for (JSONObject x : l.subList(0, Math.min(20, l.size()))) poster(x);
            Ui.closeEnds(row);
            if (app.screen() == this && (buttons.getChildAt(0).isFocused() || !hasFocus())) row.getChildAt(0).requestFocus();
        });
    }

    private void poster(JSONObject x) {
        LinearLayout c = ui.column();
        Poster p = new Poster(app, 232, 348);
        String n = x.optString("name"), y = x.optInt("year") > 0 ? "" + x.optInt("year") : "", pic = x.optString("picture");
        p.set(n, pic.startsWith("/") ? HomeWays.base(tv.home.at()) + pic : pic.isEmpty() ? null : pic, 0);
        p.setContentDescription(n + (y.isEmpty() ? "" : ", " + y));
        p.focus = on -> { if (on) { name.setText(n); about.setText(x.optString("about")); } };
        p.setOnClickListener(v -> send(x.optString("from"), x.optString("key"), "It is " + n + (y.isEmpty() ? "" : ", " + y)));
        c.addView(p, new LinearLayout.LayoutParams(-2, -2));
        TextView a = ui.text(n, 24, 600, Ui.TEXT), b = ui.text(y, 24, 500, Ui.SOFT);
        Ui.oneLine(a);
        c.addView(a, ui.lp(232, -2, Poster.GAP, Poster.below(348)));
        c.addView(b, ui.lp(232, -2, Poster.GAP, 3));
        c.setClipChildren(false);
        row.addView(c, new LinearLayout.LayoutParams(-2, -2));
    }

    private void send(String from, String key, String said) {
        if (sent || all.isEmpty()) return;
        sent = true;
        final JSONObject x = one(), o = new JSONObject();
        try { o.put("from", from).put("key", key); } catch (JSONException e) { throw new IllegalStateException(e); }
        tv.ask(() -> tv.home.admin("POST", "/v1/library/match/" + Http.enc(x.optString("id")), o), (r, why) -> {
            sent = false;
            if (closed) return;
            if (r == null) { app.say(Home.says(why), R.drawable.ic_alert, 4500); return; }
            app.say(said, R.drawable.ic_check, 3000);
            all.remove(x);
            next();
        });
    }

    @Override public void focusFirst() { if (row.getChildCount() > 0) row.getChildAt(0).requestFocus(); else if (buttons.getChildCount() > 0) buttons.getChildAt(0).requestFocus(); else rest(); }
}
