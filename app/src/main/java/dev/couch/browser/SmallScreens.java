package dev.couch.browser;

import android.annotation.SuppressLint;
import android.graphics.Color;
import android.view.Gravity;
import android.view.KeyEvent;
import android.view.View;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import java.util.ArrayList;
import java.util.Collections;
import java.util.List;

/** Screens with one simple job each. */
final class SmallScreens {
    private SmallScreens() { }

    // ---------------------------------------------------------------- what to keep

    /** After connecting: which languages and kinds of channel to keep. */
    @SuppressLint("ViewConstructor")
    static final class Choose extends Page {
        private final List<TvDb.Cat> cats = tv.db.cats();
        private final LinearLayout also;
        private LinearLayout langs, kinds;
        private View first;

        Choose(MainActivity app) {
            super(app, "Home");
            for (java.util.Iterator<TvDb.Cat> i = cats.iterator(); i.hasNext(); ) { TvDb.Service s = tv.service(i.next().service); if (s == null || s.off || s.folder()) i.remove(); }      // one's own films are neither channels nor sorted by language
            theme();
            addView(ui.title("What do you watch?", 60), ui.at(Ui.LEFT, 50, -2, -2));
            int[] n = new int[Titles.LANGS.length], g = new int[Titles.GENRES.length];
            for (TvDb.Cat c : cats) { if (c.adult) continue; if (c.lang < n.length) n[c.lang] += c.count; if (c.kind == Item.LIVE) for (int i = 0; i < g.length; i++) if ((c.genres >> i & 1) == 1) g[i] += c.count; }
            List<Integer> spoken = order(n), sorts = order(g);
            if (spoken.size() == 1 && spoken.get(0) == 0) spoken.clear();       // nobody said any
            if (!spoken.isEmpty()) langs = part("Languages", Ui.LEFT);
            if (!sorts.isEmpty()) kinds = part("Channels", spoken.isEmpty() ? Ui.LEFT : 720);
            also = part("Also", Ui.LEFT + 564 * ((spoken.isEmpty() ? 0 : 1) + (sorts.isEmpty() ? 0 : 1)));
            for (int i : spoken) check(langs, i == 0 ? "Not said" : Titles.LANGS[i], String.format(java.util.Locale.US, "%,d", n[i]), () -> shown(i, -1), on -> set(i, -1, on));
            for (int i : sorts) check(kinds, Titles.GENRES[i], String.format(java.util.Locale.US, "%,d", g[i]), () -> shown(-1, i), on -> set(-1, i, on));
            check(also, "Hide repeats", "", () -> tv.on("merge", true), on -> tv.keep("merge", on));
            check(also, "Best quality first", "", () -> tv.on("best", true), on -> tv.keep("best", on));
            LinearLayout b = ui.line();
            b.addView(ui.button("Done", R.drawable.ic_check, 76, Ui.GLASS, this::done));
            b.addView(ui.button("Keep everything", R.drawable.ic_layers, 76, Ui.GLASS, () -> { for (TvDb.Cat c : cats) c.hidden = false; done(); }), ui.lp(-2, 76, 14, 0));
            b.addView(ui.button("Choose single categories", R.drawable.ic_check_list, 76, Ui.GLASS, this::single), ui.lp(-2, 76, 14, 0));
            addView(b, ui.at(Ui.LEFT, 946, -2, 76));
        }

        private LinearLayout part(String name, int x) {
            addView(ui.text(name, 28, 600, Ui.TEXT), ui.at(x, 166, -2, -2));
            ScrollView s = ui.scroller(30);
            Ui.clip(s);
            LinearLayout l = ui.column();
            s.addView(l);
            addView(s, ui.at(x - 28, 214, 540, 688));
            return l;
        }

        private static List<Integer> order(int[] n) {
            List<Integer> l = new ArrayList<>();
            for (int i = 0; i < n.length; i++) if (n[i] > 0) l.add(i);
            Collections.sort(l, (a, b) -> n[b] - n[a]);
            return l;
        }

        private boolean match(TvDb.Cat c, int lang, int genre) { return lang >= 0 ? c.lang == lang : c.kind == Item.LIVE && (c.genres >> genre & 1) == 1; }
        private boolean shown(int lang, int genre) { for (TvDb.Cat c : cats) if (match(c, lang, genre) && !c.hidden) return true; return false; }
        private void set(int lang, int genre, boolean on) { for (TvDb.Cat c : cats) if (match(c, lang, genre)) c.hidden = !on; for (LinearLayout l : new LinearLayout[]{langs, kinds}) if (l != null) for (int i = 0; i < l.getChildCount(); i++) ((Runnable) l.getChildAt(i).getTag()).run(); }

        private interface Is { boolean on(); }
        private interface Set { void on(boolean on); }

        private void check(LinearLayout into, String name, String note, Is is, Set set) {
            LinearLayout l = ui.line();
            Ui.press(l);
            l.setPadding(ui.px(28), 0, ui.px(28), 0);
            ImageView box = ui.icon(R.drawable.ic_check, Color.WHITE);
            box.setPadding(ui.px(7), ui.px(7), ui.px(7), ui.px(7));
            l.addView(box, ui.lp(40, 40, 0, 0));
            TextView a = ui.text(name, 30, 600, Ui.TEXT), b = ui.text(note, 24, 500, Ui.DIM);
            Ui.oneLine(a);
            LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(0, -2, 1);
            p.leftMargin = ui.px(20);
            l.addView(a, p);
            l.addView(b);
            Runnable paint = () -> {
                boolean on = is.on(), f = l.isFocused();
                l.setBackground(ui.round(f ? Ui.HI : 0, 20));
                a.setTextColor(f ? Ui.ON : Ui.TEXT);
                b.setTextColor(f ? Ui.ON_SOFT : Ui.DIM);
                android.graphics.drawable.GradientDrawable g = ui.round(on ? 0xFF1F7A5A : 0, 10);
                if (!on) g.setStroke(ui.px(3), Ui.DIM);
                box.setBackground(g);
                box.setImageAlpha(on ? 255 : 0);
                l.setContentDescription(name + (on ? ", on" : ", off"));
            };
            l.setTag(paint);
            l.setOnFocusChangeListener((v, on) -> paint.run());
            l.setOnClickListener(v -> { set.on(!is.on()); paint.run(); });
            paint.run();
            if (into.getChildCount() == 0) menu(l);
            into.addView(l, ui.lp(-1, 88, 0, into.getChildCount() == 0 ? 0 : 6));
            if (first == null) first = l;
        }

        private void single() {
            List<SidePanel.Item> l = new ArrayList<>();
            int k = -1;
            for (TvDb.Cat c : cats) {
                if (c.adult && !tv.db.open.yes()) continue;
                if (c.service * 3 + c.kind != k) {
                    k = c.service * 3 + c.kind;
                    TvDb.Service s = tv.several() ? tv.service(c.service) : null;
                    l.add(SidePanel.Item.head((c.kind == Item.LIVE ? "Channels" : c.kind == Item.MOVIE ? "Movies" : "Shows") + (s == null ? "" : ", " + s.name)));
                }
                if (l.size() < 500) l.add(SidePanel.Item.shift(c.name, c.hidden ? "Off" : "On", s -> { c.hidden = !c.hidden; return c.hidden ? "Off" : "On"; }));
            }
            app.openPanel("Categories", "OK switches one on or off", l);
        }

        private void done() {
            tv.ask(() -> { tv.db.hide(cats); return true; }, (x, why) -> { tv.reload(); app.goHome(); });
        }

        @Override public void focusFirst() { if (first != null) first.requestFocus(); }
    }

    // ---------------------------------------------------------------- PIN

    @SuppressLint("ViewConstructor")
    static final class Pin extends Page {
        interface Got { void on(String digits); }
        private final TextView head, say;
        private final LinearLayout dots, all;
        private String typed = "", before;
        private View first;
        private final boolean making;
        private final Got got;
        /** Whose PIN it is: any admin's, or that of one person. */
        private List<Tv.Person> whose;
        private boolean quick() { for (Tv.Person p : whose) if (!Pins.quick(tv, p.id)) return false; return true; }
        private boolean right(String t) { for (Tv.Person p : whose) if (Pins.is(tv, p.id, t)) return true; return false; }

        /** Making asks for a new PIN twice; otherwise the right one must be typed. */
        Pin(MainActivity app, boolean making, Got got) {
            super(app, null);
            theme();
            this.making = making;
            this.got = got;
            whose = tv.admins();
            LinearLayout c = all = ui.column();
            c.setGravity(Gravity.CENTER_HORIZONTAL);
            c.addView(ui.icon(R.drawable.ic_lock, Ui.TEXT), ui.lp(64, 64, 0, 0));
            head = ui.title(making ? "Choose a PIN" : "Enter your PIN", 68);
            c.addView(head, ui.lp(-2, -2, 0, 20));
            say = ui.text(making ? "Four digits. It guards adult titles and leaving a Kids profile." : "This is hidden behind the PIN you chose.", 28, 500, Ui.SOFT);
            c.addView(say, ui.lp(-2, -2, 0, 16));
            dots = ui.line();
            c.addView(dots, ui.lp(-2, 40, 0, 30));
            for (int r = 0; r < 2; r++) {
                LinearLayout l = ui.line();
                for (int i = 1; i <= 5; i++) {
                    String d = "" + (r * 5 + i) % 10;
                    TextView t = ui.text(d, 38, 700, Ui.TEXT);
                    t.setGravity(Gravity.CENTER);
                    Ui.press(t);
                    t.setBackground(ui.round(Ui.GLASS, 20));
                    t.setOnFocusChangeListener((v, on) -> { t.setBackground(ui.round(on ? Ui.HI : Ui.GLASS, 20)); t.setTextColor(on ? Ui.ON : Ui.TEXT); });
                    t.setOnClickListener(v -> digit(d));
                    l.addView(t, ui.lp(124, 104, i == 1 ? 0 : 14, 0));
                    if (first == null) first = t;
                }
                Ui.closeEnds(l);
                c.addView(l, ui.lp(-2, 104, 0, r == 0 ? 36 : 14));
            }
            c.addView(ui.text("You can also use the number keys on your remote.", 26, 500, Ui.DIM), ui.lp(-2, -2, 0, 36));
            LayoutParams p = new LayoutParams(-2, -2, Gravity.CENTER);
            addView(c, p);
            paint();
        }

        /** Asked before somebody's Home opens: with their picture. */
        Pin of(Tv.Person p) {
            whose = java.util.Collections.singletonList(p);
            all.removeViewAt(0);
            all.addView(new Faces.Face(app, p.face, p.color), 0, ui.lp(170, 170, 0, 0));
            say.setText(tv.admin(p.id) ? "It guards what only you decide." : "It opens what is " + p.name + "\u2019s.");
            return this;
        }

        /** What a new one is for. */
        Pin asks(String title, String why) { head.setText(ask = title); say.setText(why); return this; }
        private String ask = "Choose a PIN";

        /** One that only somebody else can check, such as Plex. */
        Pin given(String title, String why) { once = true; head.setText(title); say.setText(why); return this; }
        private boolean once;

        /** Somebody else sits here. */
        Pin says(String why) { whose = tv.admins(); head.setText(whose.size() > 1 ? "Enter an admin’s PIN" : "Enter the admin’s PIN"); say.setText(why); return this; }

        private void paint() {
            dots.removeAllViews();
            for (int i = 0; i < 4; i++) {
                View v = new View(app);
                android.graphics.drawable.GradientDrawable g = ui.round(i < typed.length() ? Color.WHITE : 0, 15);
                g.setStroke(ui.px(3), Color.WHITE);
                v.setBackground(g);
                dots.addView(v, ui.lp(30, 30, i == 0 ? 0 : 20, 0));
            }
        }

        private boolean checking;
        private void digit(String d) {
            if (typed.length() >= 4 || checking) return;
            typed += d;
            paint();
            if (typed.length() < 4) return;
            String t = typed;
            postDelayed(() -> {
                typed = "";
                if (once) { app.pop(); got.on(t); return; }
                if (!making) {
                    if (!quick()) {                   // the first time after it was chosen on another device
                        say.setText("One moment\u2026");
                        checking = true;
                        tv.ask(() -> right(t), (ok, why) -> { checking = false; if (closed) return; if (ok != null && ok) { app.pop(); got.on(t); } else say.setText("That is not it. Try again."); });
                        paint();
                        return;
                    }
                    if (right(t)) { app.pop(); got.on(t); return; }
                    say.setText("That is not it. Try again.");
                } else if (before == null) { before = t; head.setText("Type it again"); }
                else if (before.equals(t)) { app.pop(); got.on(t); return; }
                else { before = null; head.setText(ask); say.setText("Those two were not the same."); }
                paint();
            }, 150);
        }

        @Override public boolean key(KeyEvent e) {
            int k = e.getKeyCode();
            if (k >= KeyEvent.KEYCODE_0 && k <= KeyEvent.KEYCODE_9) { if (e.getAction() == KeyEvent.ACTION_DOWN && e.getRepeatCount() == 0) digit("" + (k - KeyEvent.KEYCODE_0)); return true; }
            return false;
        }

        @Override public void focusFirst() { first.requestFocus(); }
    }

    // ---------------------------------------------------------------- phone

    /** The code for the phone: the remote control in the menu, or one part of it for keys and backups. */
    @SuppressLint("ViewConstructor")
    static final class Phone extends Page {
        private final View first;
        private final TextView names;
        private final LinearLayout joined;
        private final View forget;

        Phone(MainActivity app, String part) {
            super(app, "Phone remote");
            theme();
            addView(ui.title("Phone remote", 60), ui.at(Ui.LEFT, 50, -2, -2));
            LinearLayout all = ui.line();
            ConnectScreen.Card k = new ConnectScreen.Card(app, new PhonePage.Want(part), 560, true);
            all.addView(k, ui.lp(-2, -2, 0, 0));
            LinearLayout c = ui.column();
            c.addView(k.words, ui.lp(-1, -2, 0, 0));
            joined = ui.line();
            joined.addView(ui.icon(R.drawable.ic_ok, Loading.GOOD), ui.lp(34, 34, 0, 0));
            joined.addView(names = ui.text("", 28, 600, Ui.TEXT), ui.lp(-2, -2, 16, 0));
            c.addView(joined, ui.lp(-1, -2, 0, 48));
            LinearLayout b = ui.line();
            first = ui.button("New code", R.drawable.ic_reload, 76, Ui.GLASS, app::newCode);
            menu(first);
            b.addView(first, ui.lp(-2, 76, 0, 0));
            forget = ui.button("Forget these phones", R.drawable.ic_off, 76, Ui.GLASS, () -> { first.requestFocus(); app.phones().forget(); app.newCode(); look(); app.say("The phones need a new code now", R.drawable.ic_phone, 3000); });
            menu(forget);
            b.addView(forget, ui.lp(-2, 76, 14, 0));
            c.addView(b, ui.lp(-2, 76, 0, 44));
            all.addView(c, ui.lp(780, -2, 88, 0));
            addView(all, ui.at(Ui.LEFT + 90, 230, -2, -2));
            Loading.every(this, this::look);
        }

        /** Phones can come in while this is open. */
        private void look() {
            String s = app.phones().names();
            Loading.set(names, s);
            Ui.gone(joined, s.isEmpty());
            Ui.gone(forget, s.isEmpty());
        }
        @Override public void focusFirst() { first.requestFocus(); }
    }
}
