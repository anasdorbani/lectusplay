package dev.couch.browser;

import android.annotation.SuppressLint;
import android.view.Gravity;
import android.view.View;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;

import org.json.JSONException;
import org.json.JSONObject;

import java.util.List;

/** A new folder for the library: first what is in it, then where it is on the computer of LectusPlay Home. */
@SuppressLint("ViewConstructor")
final class FolderScreen extends Page {
    private final LinearLayout out;
    private final TextView title, way;
    private final String kind;
    /** The folder that is open, and the one around it; "" for the first question. */
    private String path = "", up = "";
    private View use;
    private boolean sent;

    /** What is in it. */
    FolderScreen(MainActivity app) { this(app, null); }
    /** Where it is. */
    private FolderScreen(MainActivity app, String kind) {
        super(app, "Settings");
        this.kind = kind;
        theme();
        clock.setVisibility(GONE);
        int k = java.util.Arrays.asList(LibraryScreen.KINDS).indexOf(kind);
        addView(title = ui.title(kind == null ? "What is in the folder?" : "Where are your " + (k == 2 ? "movies and shows" : LibraryScreen.NAMES[k].toLowerCase(java.util.Locale.ROOT)) + "?", 60), ui.at(Ui.LEFT, 50, -2, -2));
        way = ui.text("", 28, 600, Ui.SOFT);
        Ui.oneLine(way);
        way.setEllipsize(android.text.TextUtils.TruncateAt.START);
        out = ui.column();
        if (kind == null) { addView(out, ui.at(Ui.LEFT, 220, 1674, -2)); kinds(); return; }
        addView(way, ui.at(Ui.LEFT, 164, 1100, 40));
        android.widget.ScrollView s = ui.scroller(80);
        Ui.clip(s);
        out.setPadding(0, 0, 0, ui.px(80));
        s.addView(out);
        addView(s, ui.at(Ui.LEFT - 16, 236, 1690, -1));
        open("");
    }

    private void kinds() {
        LinearLayout row = null;
        for (int i = 0; i < 8; i++) {
            final int n = i;
            if (i % 4 == 0) out.addView(row = ui.line(), ui.lp(-1, 300, 0, i == 0 ? 0 : 24));
            LinearLayout c = ui.column();
            Ui.press(c);
            c.setPadding(ui.px(42), ui.px(44), ui.px(20), 0);
            ImageView icon = ui.icon(LibraryScreen.ICONS[i], Ui.TEXT);
            c.addView(icon, ui.lp(64, 64, 0, 0));
            TextView name = ui.text(LibraryScreen.NAMES[i], 32, 600, Ui.TEXT);
            Ui.oneLine(name);
            c.addView(name, ui.lp(-1, -2, 0, 108));
            c.setContentDescription(LibraryScreen.NAMES[i]);
            c.setBackground(ui.round(Ui.RAISED, 40));
            c.setOnFocusChangeListener((v, on) -> { c.setBackground(ui.round(on ? Ui.HI : Ui.RAISED, 40)); name.setTextColor(on ? Ui.ON : Ui.TEXT); icon.setImageTintList(android.content.res.ColorStateList.valueOf(on ? Ui.ON : Ui.TEXT)); });
            c.setOnClickListener(v -> app.go(new FolderScreen(app, LibraryScreen.KINDS[n])));
            if (i < 4) menu(c);
            row.addView(c, ui.lp(401, 300, i % 4 == 0 ? 0 : 24, 0));
            if (i % 4 == 3) Ui.closeEnds(row);
        }
    }

    // ---------------------------------------------------------------- where it is

    private void open(String to) {
        tv.ask(() -> tv.home.admin("GET", "/v1/library/places?path=" + Http.enc(to), null), (o, why) -> {
            if (closed) return;
            if (o == null) { app.say(Home.says(why), R.drawable.ic_alert, 4500); if (out.getChildCount() == 0) again(to); return; }
            String from = path;
            path = o.optString("path");
            up = o.optString("up");
            fill(Deep.list(o.opt("folders")), from);
        });
    }
    private void again(String to) { View b = ui.button("Try again", R.drawable.ic_reload, 66, Ui.GLASS, () -> { out.removeAllViews(); open(to); }); out.addView(b, ui.lp(-2, 66, 16, 26)); b.requestFocus(); }

    /** The last part of a path, on any computer. */
    static String last(String p) { String[] l = p.split("[/\\\\]+"); return l.length == 0 ? "" : l[l.length - 1]; }

    private void fill(List<JSONObject> folders, String from) {
        out.removeAllViews();
        if (use != null) removeView(use);
        use = null;
        StringBuilder b = new StringBuilder(tv.home.name());
        for (String s : path.split("[/\\\\]+")) if (!s.isEmpty()) b.append("  \u203a  ").append(s);
        way.setText(b);
        String name = last(path);
        if (!name.isEmpty()) {
            use = ui.button("Use \u201c" + name + "\u201d", R.drawable.ic_check, 66, Ui.CHOSEN, this::take);
            LayoutParams p = ui.at(0, 150, -2, 66);
            p.gravity = Gravity.END;
            p.rightMargin = ui.px(90);
            menu(use);
            addView(use, p);
        }
        View to = null;
        for (JSONObject f : folders) {
            Line l = new Line(app, 0);
            l.words(f.optString("name"), "", "");
            l.icon(R.drawable.ic_folder);
            l.addView(ui.icon(R.drawable.ic_right, Ui.SOFT), ui.lp(28, 28, 20, 0));
            l.press(() -> open(f.optString("path")), null);
            if (f.optString("path").equals(from)) to = l;
            out.addView(l, ui.lp(-1, 82, 0, out.getChildCount() == 0 ? 0 : 4));
        }
        if (folders.isEmpty()) out.addView(ui.text(use == null ? "There is no folder here" : "No folder in this one", 28, 500, Ui.SOFT), ui.lp(-1, -2, 26, 16));
        if (to != null) to.requestFocus(); else focusFirst();
    }

    private void take() {
        if (sent) return;
        sent = true;
        final JSONObject o = new JSONObject();
        try { o.put("name", "").put("path", path).put("kind", kind); } catch (JSONException e) { throw new IllegalStateException(e); }
        tv.ask(() -> tv.home.admin("POST", "/v1/library/folders", o), (x, why) -> {
            sent = false;
            if (x == null) { app.say(Home.says(why), R.drawable.ic_alert, 5000); return; }
            if (closed || app.screen() != this) return;
            app.say(last(path) + " is added. LectusPlay looks through it now", R.drawable.ic_check, 4000);
            app.pop();                                                // this one, and the question before it
            if (app.screen() instanceof FolderScreen) app.pop();
        });
    }

    /** One folder up; from the top Back leaves the page. */
    @Override public boolean back() {
        if (kind == null || up.isEmpty() || up.equals(path)) return false;
        open(up);
        return true;
    }
    @Override public void focusFirst() {
        if (kind == null) { ((LinearLayout) out.getChildAt(0)).getChildAt(0).requestFocus(); return; }
        if (out.getChildCount() > 0 && out.getChildAt(0).isFocusable()) out.getChildAt(0).requestFocus(); else if (use != null) use.requestFocus(); else rest();
    }
}
