package dev.couch.browser;

import android.annotation.SuppressLint;
import android.graphics.Typeface;
import android.text.SpannableStringBuilder;
import android.text.Spanned;
import android.text.style.RelativeSizeSpan;
import android.text.style.StyleSpan;
import android.text.style.SubscriptSpan;
import android.text.style.SuperscriptSpan;
import android.text.style.TypefaceSpan;
import android.view.Gravity;
import android.view.KeyEvent;
import android.view.View;
import android.widget.FrameLayout;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;

/** Reads a book on the TV: text in large letters, page by page, or the pages of a PDF or a comic as pictures. Home takes the book apart (docs/library.md, "Reading"). */
@SuppressLint("ViewConstructor")
@androidx.media3.common.util.UnstableApi
final class ReadScreen extends FrameLayout implements Screen {
    private static final String[] SIZES = {"30", "36", "42", "50", "60"};
    private static final int FOOT = 84, TOP = 70;
    private final MainActivity app;
    private final Ui ui;
    private final Tv tv;
    private final Yours.Thing book;
    private final ScrollView scroll;
    private final LinearLayout text;
    private final ImageView page;
    private final TextView foot, trouble;
    private String pass = "", at = "";
    private final List<Integer> parts = new ArrayList<>();
    private List<JSONObject> chapters = new ArrayList<>();
    private int pages, part, letters;
    private boolean back, wide, closed, busy;
    private final List<int[]> pieces = new ArrayList<>();          // where each view begins, in letters
    private final Runnable keep = this::keep;

    ReadScreen(MainActivity app, Yours.Thing book, boolean start) {
        super(app);
        this.app = app; this.book = book;
        ui = app.ui; tv = app.tv;
        setBackgroundColor(Ui.INK);
        setFocusable(true);
        if (android.os.Build.VERSION.SDK_INT >= 26) setDefaultFocusHighlightEnabled(false);
        scroll = new ScrollView(app);
        scroll.setVerticalScrollBarEnabled(false);
        scroll.setFocusable(false);
        scroll.setSmoothScrollingEnabled(false);
        text = ui.column();
        text.setPadding(0, 0, 0, ui.px(1080));
        scroll.addView(text);
        LayoutParams p = new LayoutParams(ui.px(1180), ui.px(1080 - TOP - FOOT), Gravity.CENTER_HORIZONTAL);
        p.topMargin = ui.px(TOP);
        addView(scroll, p);
        page = new ImageView(app);
        page.setScaleType(ImageView.ScaleType.FIT_CENTER);
        addView(page, new LayoutParams(-1, -1, Gravity.CENTER_HORIZONTAL));
        foot = ui.text("", 24, 500, Ui.DIM);
        LayoutParams f = new LayoutParams(-2, -2, Gravity.BOTTOM | Gravity.CENTER_HORIZONTAL);
        f.bottomMargin = ui.px(26);
        addView(foot, f);
        trouble = ui.text("Opening\u2026", 30, 500, Ui.SOFT);
        addView(trouble, new LayoutParams(-2, -2, Gravity.CENTER));
        app.keepOn(true);
        tv.atOnce(() -> { String b = tv.yours.base(); return new Object[]{tv.yours.ask("/Items/" + book.id + "/Read"), b}; }, (o, why) -> {
            if (closed) return;
            if (o == null) { String w = why instanceof Http.Refused && ((Http.Refused) why).code == 409 ? said(((Http.Refused) why).body) : Home.says(why); trouble.setText(w); return; }
            JSONObject r = (JSONObject) o[0];
            at = (String) o[1];
            pass = r.optString("Pass");
            back = r.optBoolean("Back");
            pages = r.optInt("Pages");
            JSONArray n = r.optJSONArray("Parts");
            for (int i = 0; n != null && i < n.length(); i++) parts.add(n.optInt(i));
            chapters = Yours.all(r.optJSONArray("Chapters"));
            JSONObject q = start ? null : r.optJSONObject("Place");
            if (q != null && q.optBoolean("Done")) q = null;
            if (parts.isEmpty() && pages == 0) { trouble.setText("There is nothing in this book"); return; }
            open(q == null ? 0 : q.optInt("Part"), q == null ? 0 : q.optInt("At"), false);
        });
    }
    private static String said(String body) { try { return new JSONObject(body).optString("why", "This book does not open"); } catch (JSONException e) { return "This book does not open"; } }

    private void open(int n, int letter, boolean end) {
        part = Math.max(0, Math.min((parts.isEmpty() ? pages : parts.size()) - 1, n));
        if (parts.isEmpty()) {
            Ui.gone(scroll, true);
            trouble.setText("");
            page.setScrollY(0);
            fit();
            app.pics.into(page, sheet(part), 1920, new Pics.Got() { @Override public void on(android.graphics.Bitmap b) { fit(); } @Override public void none() { trouble.setText("This page does not open"); } });
            if (part + 1 < pages) app.pics.ahead(sheet(part + 1));
            foot();
            later();
            return;
        }
        Ui.gone(page, true);
        busy = true;
        final int mine = part;
        tv.atOnce(() -> new JSONArray(tv.home.raw("GET", "/media/Items/" + book.id + "/Read/" + mine + "?userId=" + tv.who())), (a, why) -> {
            busy = false;
            if (closed || mine != part) return;
            if (a == null) { trouble.setText(Home.says(why)); return; }
            trouble.setText("");
            lay(a);
            scroll.post(() -> { if (end) scroll.scrollTo(0, Math.max(0, last() - scroll.getHeight())); else scroll.scrollTo(0, y(letter)); snap(); foot(); later(); });
        });
    }
    private String sheet(int n) { return at + "/media/Items/" + book.id + "/Read/page/" + n + "?width=" + (wide ? 1920 : 1600) + "&pass=" + pass; }
    private void fit() {
        LayoutParams p = (LayoutParams) page.getLayoutParams();
        Drawable d = new Drawable(page.getDrawable());
        p.width = -1; p.height = wide && d.tall > 0 ? Math.round(getWidth() * .72f * d.tall) : -1;
        if (wide) p.width = Math.round(getWidth() * .72f);
        page.setLayoutParams(p);
        page.setTranslationY(0);
    }
    private static final class Drawable { float tall; Drawable(android.graphics.drawable.Drawable d) { if (d != null && d.getIntrinsicWidth() > 0) tall = d.getIntrinsicHeight() / (float) d.getIntrinsicWidth(); } }

    /** The pieces of one part, one below the other. */
    private void lay(JSONArray a) {
        text.removeAllViews();
        pieces.clear();
        letters = 0;
        int size = tv.num("read.size", 36);
        boolean serif = tv.on("read.serif", false);
        for (int i = 0; i < a.length(); i++) {
            JSONObject o = a.optJSONObject(i);
            if (o == null) continue;
            String kind = o.optString("kind");
            if (kind.equals("img")) {
                ImageView v = new ImageView(app);
                v.setScaleType(ImageView.ScaleType.FIT_CENTER);
                int w = Math.min(1180, o.optInt("wide", 900) > 0 ? o.optInt("wide", 900) * 2 : 900), h = o.optInt("wide") > 0 ? Math.round(w * o.optInt("high") / (float) o.optInt("wide")) : 500;
                if (h > 860) { w = Math.round(w * 860f / h); h = 860; }
                LinearLayout.LayoutParams p = ui.lp(w, h, 0, 20);
                p.gravity = Gravity.CENTER_HORIZONTAL;
                text.addView(v, p);
                pieces.add(new int[]{letters});
                app.pics.into(v, at + "/media/Items/" + book.id + "/Read/picture?name=" + android.net.Uri.encode(o.optString("src")) + "&width=1280&pass=" + pass, ui.px(w), null);
                continue;
            }
            if (kind.equals("hr")) { text.addView(new View(app), ui.lp(-1, 40, 0, 0)); pieces.add(new int[]{letters}); continue; }
            SpannableStringBuilder b = new SpannableStringBuilder(o.optString("mark").isEmpty() ? "" : o.optString("mark") + " ");
            int own = 0;
            for (JSONObject r : Yours.all(o.optJSONArray("text"))) {
                int from = b.length(), s = r.optInt("s");
                b.append(r.optString("t"));
                own += r.optString("t").length();
                if ((s & 3) > 0) b.setSpan(new StyleSpan((s & 3) == 3 ? Typeface.BOLD_ITALIC : (s & 1) > 0 ? Typeface.BOLD : Typeface.ITALIC), from, b.length(), Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
                if ((s & 12) > 0) { b.setSpan((s & 4) > 0 ? new SuperscriptSpan() : new SubscriptSpan(), from, b.length(), Spanned.SPAN_EXCLUSIVE_EXCLUSIVE); b.setSpan(new RelativeSizeSpan(.7f), from, b.length(), Spanned.SPAN_EXCLUSIVE_EXCLUSIVE); }
                if ((s & 16) > 0) b.setSpan(new TypefaceSpan("monospace"), from, b.length(), Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
            }
            boolean head = kind.length() == 2 && kind.charAt(0) == 'h';
            TextView v = ui.text(b, head ? Math.round(size * (kind.charAt(1) < '3' ? 1.5f : 1.2f)) : size, head ? 700 : 500, 0xFFDDDAE4);
            if (serif && !head) v.setTypeface(Typeface.SERIF);
            v.setLineSpacing(0, head ? 1.1f : 1.32f);
            String side = o.optString("side");
            v.setGravity(side.startsWith("c") ? Gravity.CENTER_HORIZONTAL : side.startsWith("r") || side.equals("end") ? Gravity.END : Gravity.START);
            text.addView(v, ui.lp(-1, -2, Math.min(4, o.optInt("deep")) * 40, text.getChildCount() == 0 ? 0 : head ? 44 : 22));
            pieces.add(new int[]{letters});
            letters += own;
        }
    }
    private int last() { return text.getHeight() - ui.px(1080); }
    /** Where a letter is, from the top. */
    private int y(int letter) {
        int i = 0;
        while (i + 1 < pieces.size() && pieces.get(i + 1)[0] <= letter) i++;
        if (pieces.isEmpty()) return 0;
        View v = text.getChildAt(i);
        int y = v.getTop();
        if (v instanceof TextView && ((TextView) v).getLayout() != null) { android.text.Layout l = ((TextView) v).getLayout(); y += l.getLineTop(l.getLineForOffset(Math.min(((TextView) v).length(), letter - pieces.get(i)[0]))); }
        return letter == 0 ? 0 : y;
    }
    /** The first letter that can be seen. */
    private int letter() {
        int y = scroll.getScrollY() + 2;
        for (int i = 0; i < text.getChildCount(); i++) {
            View v = text.getChildAt(i);
            if (v.getBottom() <= y) continue;
            int n = pieces.get(i)[0];
            if (v instanceof TextView && ((TextView) v).getLayout() != null && y > v.getTop()) { android.text.Layout l = ((TextView) v).getLayout(); n += l.getLineStart(l.getLineForVertical(y - v.getTop())); }
            return n;
        }
        return letters;
    }
    /** No line is cut at the lower edge: what does not fit whole is dark until the next page. */
    private void snap() {
        int from = scroll.getScrollY(), to = from + scroll.getHeight();
        scroll.setClipBounds(new android.graphics.Rect(0, from, scroll.getWidth(), from + whole(from, to) - from));
    }
    /** The lower edge of the last line that is whole. */
    private int whole(int from, int to) {
        int y = from;
        for (int i = 0; i < text.getChildCount(); i++) {
            View v = text.getChildAt(i);
            if (v.getTop() >= to) break;
            if (v.getBottom() <= from) continue;
            if (v.getBottom() <= to) { y = v.getBottom(); continue; }
            if (v instanceof TextView && ((TextView) v).getLayout() != null) { android.text.Layout l = ((TextView) v).getLayout(); for (int k = 0; k < l.getLineCount() && v.getTop() + l.getLineBottom(k) <= to; k++) y = Math.max(y, v.getTop() + l.getLineBottom(k)); }
            break;
        }
        return y > from ? y : to;
    }

    private void turn(boolean on) {
        if (busy) return;
        if (parts.isEmpty()) { int n = part + (on ? 1 : -1); if (n >= 0 && n < pages) open(n, 0, false); else if (on) end(); return; }
        int from = scroll.getScrollY(), high = scroll.getHeight();
        if (on) {
            int to = whole(from, from + high);
            if (to >= last() - 2) { if (part + 1 < parts.size()) open(part + 1, 0, false); else end(); return; }
            scroll.scrollTo(0, to);
        } else {
            if (from <= 0) { if (part > 0) open(part - 1, 0, true); return; }
            int to = Math.max(0, from - high), best = to;
            // Back to a line that begins there, so that going on shows the same page again.
            for (int i = 0; i < text.getChildCount() && to > 0; i++) { View v = text.getChildAt(i); if (v.getBottom() <= to) continue; if (v.getTop() >= to) { best = v.getTop(); break; } if (v instanceof TextView && ((TextView) v).getLayout() != null) { android.text.Layout l = ((TextView) v).getLayout(); int k = l.getLineForVertical(to - v.getTop()); best = v.getTop() + l.getLineTop(k) < to ? v.getTop() + l.getLineBottom(k) : to; } break; }
            scroll.scrollTo(0, best);
        }
        snap(); foot(); later();
    }
    private void move(boolean down) {
        if (!wide || !parts.isEmpty()) { turn(down); return; }
        float room = Math.max(0, page.getHeight() - getHeight()), y = -page.getTranslationY();
        if (down && y >= room - 1 || !down && y <= 0) { turn(down); return; }
        page.animate().translationY(-Math.max(0, Math.min(room, y + (down ? 1 : -1) * getHeight() * .7f))).setDuration(160).start();
    }
    private void end() { app.say("That was the end", R.drawable.ic_book, 3000); done = true; keep(); }
    private boolean done;

    private int share() {
        if (done) return 1000;
        if (parts.isEmpty()) return pages < 2 ? 0 : Math.min(999, 1000 * part / (pages - 1));
        long all = 0, had = 0;
        for (int i = 0; i < parts.size(); i++) { all += parts.get(i); if (i < part) had += parts.get(i); }
        return all == 0 ? 0 : (int) Math.min(999, 1000 * (had + letter()) / all);
    }
    private void foot() {
        String c = "";
        for (JSONObject o : chapters) if (o.optInt("Part") <= part) c = o.optString("Name");
        foot.setText(parts.isEmpty() ? (part + 1) + " of " + pages : (c.isEmpty() ? "" : c + ", ") + share() / 10 + " %");
        if (parts.isEmpty()) foot.setShadowLayer(ui.px(8), 0, 0, Ui.INK);
    }
    private void later() { removeCallbacks(keep); postDelayed(keep, 2500); }
    private void keep() { keep(false); }
    /** [last]: the book is closed. Its page asks where somebody is at the same moment, so it asks again when that is known. */
    private void keep(boolean last) {
        removeCallbacks(keep);
        if (parts.isEmpty() && pages == 0 || tv.seeing() != null) return;
        final JSONObject o;
        try { o = new JSONObject().put("Part", part).put("At", parts.isEmpty() ? 0 : letter()).put("Share", share()); } catch (JSONException e) { throw new IllegalStateException(e); }
        if (last) tv.atOnce(() -> tv.yours.tell("POST", "/Items/" + book.id + "/Read", o), (r, why) -> { if (app.screen() instanceof BookScreen) ((BookScreen) app.screen()).again(); });
        else tv.calmly(() -> tv.yours.tell("POST", "/Items/" + book.id + "/Read", o), (r, why) -> { });
    }

    private void more() {
        List<SidePanel.Item> l = new ArrayList<>();
        if (!chapters.isEmpty()) l.add(new SidePanel.Item("Chapters", R.drawable.ic_list, null, () -> {
            List<SidePanel.Item> c = new ArrayList<>();
            SidePanel.Item here = null;
            for (JSONObject o : chapters) { SidePanel.Item i = new SidePanel.Item(o.optString("Name"), 0, null, () -> open(o.optInt("Part"), 0, false)); if (o.optInt("Part") <= part) here = i; c.add(i); }
            if (here != null) here.front();
            app.openPanel("Chapters", book.name, c);
        }));
        if (parts.isEmpty()) {
            l.add(new SidePanel.Item(wide ? "Show the whole page" : "Larger", R.drawable.ic_shape, null, () -> { wide = !wide; open(part, 0, false); }));
            l.add(new SidePanel.Item("Go to page", R.drawable.ic_open, (part + 1) + " of " + pages, () -> app.ask("Page", "1 to " + pages, "", s -> { try { open(Integer.parseInt(s.trim()) - 1, 0, false); } catch (NumberFormatException e) { /* not a page */ } })));
        } else {
            SidePanel.Item s = new SidePanel.Item("Size of the letters", R.drawable.ic_type, size(), null);
            s.shift = d -> { int i = java.util.Arrays.asList(SIZES).indexOf("" + tv.num("read.size", 36)); tv.keep("read.size", SIZES[Math.max(0, Math.min(SIZES.length - 1, i + d))]); anew(); return size(); };
            l.add(s);
            l.add(new SidePanel.Item("Letters", R.drawable.ic_type, tv.on("read.serif", false) ? "As in books" : "Plain", () -> { tv.keep("read.serif", !tv.on("read.serif", false)); anew(); }));
        }
        app.openPanel(book.name, book.maker(), l);
    }
    private String size() { return new String[]{"Small", "Normal", "Large", "Very large", "Largest"}[Math.max(0, java.util.Arrays.asList(SIZES).indexOf("" + tv.num("read.size", 36)))]; }
    private void anew() { open(part, letter(), false); }

    @Override public void focusFirst() { requestFocus(); }
    @Override public void closed() { keep(true); closed = true; app.keepOn(false); }
    @Override public boolean key(KeyEvent e) {
        boolean once = e.getAction() == KeyEvent.ACTION_DOWN && e.getRepeatCount() % 3 == 0;
        switch (e.getKeyCode()) {
            case KeyEvent.KEYCODE_DPAD_RIGHT: case KeyEvent.KEYCODE_MEDIA_NEXT: case KeyEvent.KEYCODE_MEDIA_FAST_FORWARD: if (once) turn(!back); return true;
            case KeyEvent.KEYCODE_DPAD_LEFT: case KeyEvent.KEYCODE_MEDIA_PREVIOUS: case KeyEvent.KEYCODE_MEDIA_REWIND: if (once) turn(back); return true;
            case KeyEvent.KEYCODE_DPAD_DOWN: if (once) move(true); return true;
            case KeyEvent.KEYCODE_DPAD_UP: if (once) move(false); return true;
            case KeyEvent.KEYCODE_DPAD_CENTER: case KeyEvent.KEYCODE_ENTER: case KeyEvent.KEYCODE_MENU: if (e.getAction() == KeyEvent.ACTION_DOWN && e.getRepeatCount() == 0) more(); return true;
        }
        return false;
    }
}
