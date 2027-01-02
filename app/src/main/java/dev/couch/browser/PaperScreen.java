package dev.couch.browser;

import android.annotation.SuppressLint;
import android.view.KeyEvent;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

/** A long text that came with the app: the terms, privacy, or a licence. Down and Up turn it, Back closes it. site/make.py writes the first two from docs. */
@SuppressLint("ViewConstructor")
final class PaperScreen extends Page {
    private final ScrollView scroll;

    /** Several files become one page. */
    PaperScreen(MainActivity app, String... files) {
        super(app, null);
        scroll = new ScrollView(app);
        scroll.setVerticalScrollBarEnabled(false);
        scroll.setFocusable(true);
        if (android.os.Build.VERSION.SDK_INT >= 26) scroll.setDefaultFocusHighlightEnabled(false);
        LinearLayout all = ui.column();
        all.setPadding(0, ui.px(70), 0, ui.px(120));
        for (String f : files) for (String s : parts(text(app, f))) {
            final boolean top = s.startsWith("# "), head = s.startsWith("## ");
            TextView t = top ? ui.title(s.substring(2), 56) : head ? ui.title(s.substring(3), 36) : ui.text(s, 28, 500, Ui.SOFT);
            if (!top && !head) t.setLineSpacing(0, 1.3f);
            all.addView(t, ui.lp(1240, -2, 0, top ? 0 : head ? 44 : s.startsWith("\u2022") ? 10 : 18));
        }
        scroll.addView(all);
        addView(scroll, ui.at(Ui.LEFT, 0, 1300, -1));
    }

    static String text(android.content.Context c, String file) {
        try (java.io.InputStream in = c.getAssets().open("legal/" + file)) { return new String(Http.all(in, 1 << 20), java.nio.charset.StandardCharsets.UTF_8); } catch (java.io.IOException e) { return ""; }
    }

    /** What is written in the simple way of docs: headings stay marked, a table's line becomes a sentence, and of a link its words. Everything else, such as a licence, stays as it is. */
    static java.util.List<String> parts(String s) {
        java.util.List<String> l = new java.util.ArrayList<>();
        for (String p : s.split("\n\\s*\n")) {
            if (p.trim().isEmpty()) continue;
            if (!p.startsWith("|") && !p.startsWith("- ")) { l.add(plain(p.replaceAll("\\s+$", ""))); continue; }
            int row = 0;
            for (String r : p.split("\n")) {
                if (r.startsWith("- ")) { l.add("\u2022 " + plain(r.substring(2))); continue; }
                String[] c = r.replaceAll("^\\|\\s*|\\s*\\|\\s*$", "").split("\\s*\\|\\s*");
                if (row++ > 1 && c.length > 2) l.add("\u2022 " + plain(c[0] + ": " + c[1] + ". " + c[2] + "."));
            }
        }
        return l;
    }
    private static String plain(String s) { return s.replaceAll("\\[([^]]+)]\\([^)]+\\)", "$1").replace("**", ""); }

    @Override public boolean key(KeyEvent e) {
        final boolean down = e.getKeyCode() == KeyEvent.KEYCODE_DPAD_DOWN, up = e.getKeyCode() == KeyEvent.KEYCODE_DPAD_UP;
        if (!down && !up) return false;
        if (e.getAction() == KeyEvent.ACTION_DOWN) scroll.smoothScrollBy(0, ui.px(down ? 420 : -420));
        return true;
    }
    @Override public void focusFirst() { scroll.requestFocus(); }
}
