package dev.couch.browser;

import android.annotation.SuppressLint;
import android.view.View;
import android.widget.LinearLayout;

import java.util.List;

/** Films that belong together, in the order of their story. The button plays the next one that was not seen. */
@SuppressLint("ViewConstructor")
final class SetScreen extends Page {
    private final List<Item> films;
    private final LinearLayout buttons;
    private final Under under;

    SetScreen(MainActivity app, Sets.One of, List<Item> films) {
        super(app, "Movies");
        this.films = films;
        backdrop(true);
        under = new Under(this, 428, 1);
        LinearLayout h = ui.column();
        h.addView(ui.title(of.name, of.name.length() > 24 ? 60 : 92), ui.lp(-1, -2, 0, 0));
        int all = of.minutes(films);
        h.addView(ui.text(films.size() + " movies" + (all > 0 ? ", " + Tv.minutes(all * 60) : ""), 28, 600, Ui.TEXT), ui.lp(-1, 38, 0, 8));
        buttons = ui.line();
        h.addView(buttons, ui.lp(-1, 76, 0, 24));
        under.head.addView(h, ui.lp(1500, -2, Ui.LEFT, 88));
        addView(under, new LayoutParams(-1, -1));
        String pic = tv.db.more(films.get(0).id)[0], wide = Jellyfin.wide(tv, films.get(0));
        behind(wide != null ? wide : pic, of.name);
        ground(ui.tone(of.name, pic));
        fill();
        row();
    }

    private void row() { under.put(0, null, false, () -> Rows.films(app, films, 320, 480, t -> (t.year > 0 ? "" + t.year : "") + (seen(t) ? t.year > 0 ? ", seen" : "Seen" : ""))); }

    private TvDb.Watched place(Item t) { for (Item v = t; v != null; v = v.next) { TvDb.Watched w = tv.db.one(tv.who(), v.key()); if (w != null) return w; } return null; }
    private boolean seen(Item t) { TvDb.Watched w = place(t); return w != null && w.done; }

    private void fill() {
        Item next = films.get(0);
        for (Item t : films) if (!seen(t)) { next = t; break; }
        final Item go = next;
        TvDb.Watched w = place(go);
        int at = w == null || w.done || w.pos <= 30 ? 0 : w.pos;
        boolean on = buttons.hasFocus();
        buttons.removeAllViews();
        LinearLayout play = ui.button((at > 0 ? "Resume " : "Play ") + go.name, R.drawable.ic_play, 76, Ui.CHOSEN, () -> { Play p = Play.of(tv, go); if (!p.versions.isEmpty()) app.watch(p.ask(), at * 1000L); });
        buttons.addView(play, ui.lp(-2, 76, 0, 0));
        boolean all = true;
        for (Item t : films) all &= tv.db.has(tv.who(), TvDb.MINE, t.key());
        final boolean in = all;
        buttons.addView(ui.tool(in ? "Saved" : "Save all", in ? R.drawable.ic_heart_full : R.drawable.ic_heart, 76, Ui.GLASS, () -> {
            for (Item t : films) tv.db.put(tv.who(), TvDb.MINE, t.key(), t.name, null, !in);
            app.say(in ? "Removed" : "Saved to My list", in ? R.drawable.ic_heart : R.drawable.ic_heart_full, 2000);
            fill();
            buttons.getChildAt(1).requestFocus();
        }), ui.lp(-2, 76, 14, 0));
        for (int i = 0; i < buttons.getChildCount(); i++) menu(buttons.getChildAt(i));
        Ui.closeEnds(buttons);
        if (on) focusFirst();
    }

    @Override public void focusFirst() { buttons.getChildAt(0).requestFocus(); }
    @Override public void again() { fill(); row(); }
}
