package dev.couch.browser;

import android.annotation.SuppressLint;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.TextView;

import androidx.recyclerview.widget.RecyclerView;

import java.util.List;

/** A page of covers that come from Home: words or a name at the top, and rows below. */
@SuppressLint("ViewConstructor")
abstract class ShelfPage extends Page {
    interface Ask { List<Covers.Row> rows() throws Exception; }
    final Covers covers;
    final RecyclerView list;
    final LinearLayout head;
    private final LinearLayout words;
    private final TextView empty;
    private View again;
    private boolean wants = true;
    private int place;

    /** `kind`: its word at the top is lit; otherwise `name` stands there. */
    ShelfPage(MainActivity app, String kind, String name) {
        super(app, "My list");
        theme();
        head = ui.line();
        words = kind == null ? null : YoursHead.words(app, this, kind);
        if (words != null) head.addView(words); else head.addView(ui.title(name, 44));
        addView(head, ui.at(Ui.LEFT, 44, -2, 64));
        covers = new Covers(app);
        covers.lit = t -> settle(120, () -> { if (!closed) ground(ui.tone(t.name, t.url)); });
        list = Lists.column(app);
        list.setPadding(0, ui.px(8), 0, ui.px(60));
        list.setAdapter(covers);
        Ui.clip(list);
        addView(list, ui.at(0, 132, -1, -1));
        empty = ui.text("", 30, 500, Ui.SOFT);
        addView(empty, ui.at(Ui.LEFT, 190, 1300, -2));
    }

    View tool(String label, int icon, Runnable r) {
        View v = ui.tool(label, icon, 60, 0, r);
        menu(v);
        head.addView(v, ui.lp(-2, 60, 16, 0));
        return v;
    }

    /** Asks Home, and shows what it says. */
    void ask(Ask a, String none) {
        if (covers.rows.isEmpty()) empty.setText("");
        tv.atOnce(a::rows, (l, why) -> {
            if (closed) return;
            if (l == null) { Tv.log("shelf", why); fail(why, () -> ask(a, none)); return; }
            if (again != null) { removeView(again); again = null; }
            boolean had = list.hasFocus();
            if (had) { View f = list.findFocus(); place = f == null ? 0 : Math.max(0, list.getChildAdapterPosition(list.findContainingItemView(f))); }
            covers.rows.clear();
            covers.rows.addAll(l);
            covers.notifyDataSetChanged();
            empty.setText(l.isEmpty() ? none : "");
            if (l.isEmpty()) { if (wants) word(); } else if (had || wants && app.calm()) Lists.focus(list, had ? Math.min(place, l.size() - 1) : 0);
            wants = false;
        });
    }
    private void fail(Exception why, Runnable r) {
        empty.setText(Home.says(why));
        if (again != null) removeView(again);
        again = ui.pill("Try again", 72, 28, Ui.GLASS, Ui.TEXT, r);
        addView(again, ui.at(Ui.LEFT, 260, -2, 72));
        again.requestFocus();
    }

    /** The highlight on the word of this page. */
    void word() {
        if (words == null) { if (head.getChildCount() > 1) head.getChildAt(1).requestFocus(); else if (menu != null) menu.enter(); return; }
        for (int i = 0; i < words.getChildCount(); i++) if (((TextView) words.getChildAt(i)).getCurrentTextColor() == Ui.TEXT) { words.getChildAt(i).requestFocus(); return; }
        words.getChildAt(0).requestFocus();
    }

    @Override public void focusFirst() { if (covers.rows.isEmpty()) { wants = true; if (again != null) again.requestFocus(); else word(); } else Lists.focus(list, 0); }
    @Override public boolean back() {
        if (list.hasFocus() && list.canScrollVertically(-1)) { list.scrollToPosition(0); Lists.focus(list, 0); return true; }
        return false;
    }
}
