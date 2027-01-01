package dev.couch.browser;

import android.widget.LinearLayout;
import android.widget.TextView;

import java.util.ArrayList;
import java.util.List;

/** The words at the top of the place with the heart: My list, Music, Photos and Books, as far as Home has any. */
final class YoursHead {
    static final String[] NAMES = {"My list", "Music", "Photos", "Books"};

    /** Null when there is only My list, whose page then looks as always. */
    static LinearLayout words(MainActivity app, Page page, String now) {
        List<String> kinds = app.tv.yours.kinds();
        if (kinds.isEmpty()) return null;
        LinearLayout l = app.ui.line();
        List<String> all = new ArrayList<>();
        all.add("list");
        all.addAll(kinds);
        for (String k : all) {
            TextView t = app.ui.title(NAMES[k.equals("list") ? 0 : Yours.ALL.indexOf(k) + 1], 44);
            boolean here = k.equals(now);
            t.setTextColor(here ? Ui.TEXT : Ui.DIM);
            t.setPadding(app.ui.px(16), 0, app.ui.px(16), 0);
            t.setGravity(android.view.Gravity.CENTER_VERTICAL);
            Ui.press(t);
            t.setOnFocusChangeListener((v, on) -> { t.setBackground(on ? app.ui.round(Ui.HI, 18) : null); t.setTextColor(on ? Ui.ON : here ? Ui.TEXT : Ui.DIM); });
            t.setOnClickListener(v -> { if (!here) open(app, k); });
            page.menu(t);
            l.addView(t, app.ui.lp(-2, 64, l.getChildCount() == 0 ? -16 : 8, 0));
        }
        return l;
    }

    static void open(MainActivity app, String k) {
        switch (k) {
            case "music": app.show(new MusicScreen(app)); break;
            case "photos": app.show(new PhotosScreen(app, null)); break;
            case "books": app.show(new BooksScreen(app)); break;
            default: app.showMyList();
        }
        if (app.screen() instanceof Page) ((Page) app.screen()).post(() -> { if (app.screen() instanceof ShelfPage) ((ShelfPage) app.screen()).word(); });
    }
}
