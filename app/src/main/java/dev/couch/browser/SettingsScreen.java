package dev.couch.browser;

import android.annotation.SuppressLint;
import android.graphics.Color;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import java.util.ArrayList;
import java.util.List;

/** Everything that can be changed, by subject. */
@SuppressLint("ViewConstructor")
final class SettingsScreen extends Page {
    private static final String[] PARTS = {"Library", "TV services", "Your devices", "Look", "Player", "Subtitles", "Channels and guide", "Remote", "People and PIN", "Connected accounts", "Backup", "About"};
    private static final int[] ICONS = {R.drawable.ic_film, R.drawable.ic_tv, R.drawable.ic_sync, R.drawable.ic_palette, R.drawable.ic_player, R.drawable.ic_subs, R.drawable.ic_calendar, R.drawable.ic_remote, R.drawable.ic_users, R.drawable.ic_key, R.drawable.ic_disk, R.drawable.ic_info};
    private static String part = PARTS[1];
    private final LinearLayout parts;
    final LinearLayout out;
    private final Devices devices = new Devices(this);
    private final ScrollView scroll;

    SettingsScreen(MainActivity app, String open) {
        super(app, "Settings");
        theme();
        if (open != null) part = open;
        addView(ui.title("Settings", 60), ui.at(Ui.LEFT, 50, -2, -2));
        parts = ui.column();
        for (String s : PARTS) if (!shows(part) && shows(s)) part = s;
        for (String s : PARTS) {
            if (!shows(s)) continue;
            TextView t = ui.text(s, 30, 600, Ui.SOFT);
            Ui.press(t);
            t.setGravity(android.view.Gravity.CENTER_VERTICAL);
            t.setPadding(ui.px(28), 0, ui.px(16), 0);
            t.setTag(s);
            ui.lead(t, ICONS[java.util.Arrays.asList(PARTS).indexOf(s)], 30, 18, Ui.SOFT);
            t.setOnFocusChangeListener((v, on) -> { paint(t, on); if (on) settle(180, () -> { if (t.isFocused()) open(s); }); });
            t.setOnClickListener(v -> { open(s); if (s.equals("Library")) app.go(new LibraryScreen(app)); else focusRow(0); });
            if (parts.getChildCount() == 0) menu(t);
            parts.addView(t, ui.lp(-1, 69, 0, parts.getChildCount() == 0 ? 0 : 4));
        }
        addView(parts, ui.at(Ui.LEFT - 28, 160, 440, -2));
        scroll = ui.scroller(80);
        Ui.clip(scroll);
        out = ui.column();
        out.setPadding(0, 0, 0, ui.px(80));
        scroll.addView(out);
        addView(scroll, ui.at(630, 160, 1194, -1));
        fill();
    }

    /** What only the admin decides, others do not find here at all. Who may change nothing has the look and the subtitles. */
    private boolean shows(String part) {
        if (part.equals("Library") && LibraryScreen.of(tv) == null) return false;
        if (tv.isAdmin()) return true;
        return !java.util.Arrays.asList("Library", "TV services", "Your devices", "People and PIN", "Backup").contains(part) && (tv.limits().settings || part.equals("Look") || part.equals("Subtitles"));
    }

    @Override void changed() { if (part.equals("TV services")) fill(); }

    private void paint(TextView t, boolean on) { t.setBackground(on ? ui.round(Ui.HI, 20) : t.getTag().equals(part) ? ui.round(Ui.CHOSEN, 20) : null); t.setTextColor(on ? Ui.ON : Ui.SOFT); Ui.leadTone(t, on ? Ui.ON : Ui.SOFT); }

    private void open(String s) {
        if (s.equals(part)) return;
        part = s;
        for (int i = 0; i < parts.getChildCount(); i++) { TextView t = (TextView) parts.getChildAt(i); paint(t, t.isFocused()); }
        scroll.scrollTo(0, 0);
        fill();
    }

    // ---------------------------------------------------------------- rows

    /** Flat rows: icon, name, and what it is set to. What it does shows while it is highlighted. */
    Line row(int icon, String name, String sub, String value, Runnable go) {
        Line l = new Line(app, 0);
        l.words(name, sub, value).press(go, null);
        l.right.setTextColor(Ui.SOFT);
        if (icon != 0) l.icon(icon);
        out.addView(l.hint(), ui.lp(-1, 92, 0, out.getChildCount() == 0 ? 0 : 4));
        return l;
    }

    /** Its icon turns for as long as the row is there. */
    private static void turning(Line l) { turning(l.getChildAt(0)); }
    static void turning(View i) {
        android.animation.ObjectAnimator a = android.animation.ObjectAnimator.ofFloat(i, View.ROTATION, 0, 360);
        a.setDuration(1100);
        a.setInterpolator(new android.view.animation.LinearInterpolator());
        a.setRepeatCount(android.animation.ValueAnimator.INFINITE);
        i.addOnAttachStateChangeListener(new View.OnAttachStateChangeListener() {
            @Override public void onViewAttachedToWindow(View v) { a.start(); }
            @Override public void onViewDetachedFromWindow(View v) { a.cancel(); }
        });
    }

    void words(String s) { TextView t = ui.text(s, 26, 500, Ui.SOFT); t.setLineSpacing(0, 1.25f); out.addView(t, ui.lp(1100, -2, 20, out.getChildCount() == 0 ? 10 : 24)); }

    private void toggle(int icon, String name, String sub, String key, boolean standard) { toggle(icon, name, sub, key, standard, null); }
    private void toggle(int icon, String name, String sub, String key, boolean standard, Runnable then) {
        Ui.Switch[] s = {null};
        Line l = row(icon, name, sub, "", () -> { boolean on = !tv.on(key, standard); tv.keep(key, on); s[0].set(on); said((View) s[0].getParent(), name, on); if (then != null) then.run(); });
        s[0] = l.flip(tv.on(key, standard));
        said(l, name, tv.on(key, standard));
    }
    static void said(View l, String name, boolean on) { l.setContentDescription(name + (on ? ", on" : ", off")); }

    private void pick(int icon, String name, String sub, String key, String standard, String[] values, String[] labels, Runnable then) {
        int at = Math.max(0, java.util.Arrays.asList(values).indexOf(tv.set(key, standard)));
        row(icon, name, sub, labels[at], () -> {
            List<SidePanel.Item> l = new ArrayList<>();
            for (int i = 0; i < values.length; i++) { final int n = i; l.add(SidePanel.Item.check(labels[i], null, i == at, () -> { tv.keep(key, values[n]); if (then != null) then.run(); fill(); })); }
            app.openPanel(name, null, l);
        });
    }

    void fill() {
        int had = -1;
        int side = 0;
        for (int i = 0; i < out.getChildCount(); i++) if (out.getChildAt(i).hasFocus()) { had = i; side = side(i); }
        out.removeAllViews();
        switch (part) {
            case "Library": library(); break;
            case "TV services": services(); break;
            case "Your devices": devices.fill(); break;
            case "Look": look(); break;
            case "Player": player(); break;
            case "Subtitles": subtitles(); break;
            case "Channels and guide": channels(); break;
            case "Remote": remote(); break;
            case "People and PIN": people(); break;
            case "Connected accounts": accounts(); break;
            case "Backup": backup(); break;
            default: about();
        }
        // The icon at the end comes and goes: without it the highlight goes to its row.
        if (had >= 0 && !(side > 0 && beside(had, side))) focusRow(had);
    }

    /** What takes the highlight in a row, or null for words. */
    private static View lead(View v) { if (v.isFocusable()) return v; List<View> l = PAIR.equals(v.getTag()) ? v.getFocusables(View.FOCUS_DOWN) : java.util.Collections.emptyList(); return l.isEmpty() ? null : l.get(0); }
    /** Which of the things side by side in a row is highlighted. */
    private int side(int i) { View v = i < 0 ? null : out.getChildAt(i); return v != null && PAIR.equals(v.getTag()) ? ((LinearLayout) v).indexOfChild(((LinearLayout) v).getFocusedChild()) : 0; }
    private boolean beside(int i, int n) {
        View v = i < 0 ? null : out.getChildAt(i);
        View to = v != null && PAIR.equals(v.getTag()) ? ((LinearLayout) v).getChildAt(n) : null;
        return to != null && to.requestFocus();
    }
    static final String PAIR = "pair";

    /** Puts an icon at the end of the last row: only the icon, since the row beside it tells what it is about. */
    private void also(Line l, String name, int icon, Runnable go) {
        android.view.ViewGroup.LayoutParams room = l.getLayoutParams();
        out.removeView(l);
        LinearLayout b = ui.line();
        b.setTag(PAIR);
        b.addView(l, new LinearLayout.LayoutParams(0, -1, 1));
        LinearLayout t = ui.tool(name, icon, 72, 0, go);
        View.OnFocusChangeListener had = t.getOnFocusChangeListener();
        t.setOnFocusChangeListener((v, on) -> { had.onFocusChange(v, on); t.getChildAt(1).setVisibility(GONE); });
        t.setPadding(ui.px(10), 0, ui.px(10), 0);
        t.getChildAt(0).setLayoutParams(ui.lp(52, 52, 0, 0));
        b.addView(t, ui.lp(72, 72, 12, 0));
        out.addView(b, room);
    }

    void focusRow(int i) {
        for (int k = 0; k < out.getChildCount(); k++) { View v = lead(out.getChildAt((i + k) % out.getChildCount())); if (v != null) { v.requestFocus(); return; } }
    }

    private void fact(LinearLayout l, int icon, String s) { l.addView(ui.icon(icon, Ui.SOFT), ui.lp(28, 28, 36, 0)); l.addView(ui.text(s, 26, 600, Ui.SOFT), ui.lp(-2, -2, 12, 0)); }

    // ---------------------------------------------------------------- the parts

    /** The rest is a page of its own. */
    private void library() {
        TvDb.Service s = LibraryScreen.of(tv);
        int[] n = s == null ? new int[3] : tv.counts(s);
        row(R.drawable.ic_folder, "Your movies, shows and folders", "On " + tv.home.name(), "", () -> app.go(new LibraryScreen(app)));
        words(Status.number(n[1]) + (n[1] == 1 ? " movie and " : " movies and ") + Status.number(n[2]) + (n[2] == 1 ? " show" : " shows") + " on this TV.");
        if (s != null) one(s);
    }

    private void services() {
        List<TvDb.Service> all = new ArrayList<>();
        for (TvDb.Service s : tv.services) if (!s.apart()) all.add(s);
        if (tv.people().size() > 1 && !all.isEmpty()) row(R.drawable.ic_users, "Who sees which", "For each service", "", () -> app.go(new ServicesScreen(app)));
        for (TvDb.Service s : all) {
            LinearLayout b = ui.line();
            b.setPadding(ui.px(20), 0, ui.px(32), 0);
            LinearLayout w = ui.column();
            TextView called = ui.title(s.name, 44);
            if (s.off) called.setTextColor(Ui.SOFT);
            w.addView(called);
            String until = s.expires > 0 ? "Until " + new java.text.SimpleDateFormat("d MMMM yyyy", java.util.Locale.US).format(new java.util.Date(s.expires)) : s.link() ? Links.count(s) == 1 ? "1 link" : Links.count(s) + " links" : Store.host(Ways.now(s));
            LinearLayout f = ui.line();
            f.addView(ui.text(s.off ? "Off" : until, 26, 600, Ui.SOFT));
            Status on = tv.status;
            Sync.Problem no = tv.troubles.get(s.id);
            if (s.signs() && !s.off) fact(f, R.drawable.ic_key, on != null && on.id == s.id && !on.over && on.now != null && on.now.name.equals(Status.SIGN) ? "Signing in\u2026" : no != null && no.kind.equals("login") ? "Login refused" : no != null && no.kind.equals("expired") ? "Ended" : no != null ? "No answer" : s.status.isEmpty() ? "Not signed in" : "Signed in");
            if (s.screens > 0 && !s.off) fact(f, R.drawable.ic_monitor, s.screens + (s.screens == 1 ? " screen" : " screens"));
            int[] n = tv.counts(s);
            if (!s.folder()) fact(f, R.drawable.ic_tv, String.format(java.util.Locale.US, "%,d", n[0]));
            fact(f, R.drawable.ic_film, String.format(java.util.Locale.US, "%,d", n[1]));
            fact(f, R.drawable.ic_shows, String.format(java.util.Locale.US, "%,d", n[2]));
            w.addView(f, ui.lp(-2, -2, 0, 14));
            b.addView(w, ui.lp(-2, -2, 0, 0));
            out.addView(b, ui.lp(-1, 132, 0, out.getChildCount() == 0 ? 0 : 40));
            one(s);
        }
        Status fresh = tv.status;
        if (fresh != null && !fresh.over && tv.service(fresh.id) == null) out.addView(new Loading.Card(app), ui.lp(1140, -2, 20, out.getChildCount() == 0 ? 0 : 40));      // just added, not in the list yet
        else if (all.isEmpty()) words("Watch a TV service you already have.");
        row(R.drawable.ic_plus, all.isEmpty() ? "Add a TV service" : "Add another service", "Xtream, playlist, Jellyfin, a folder or a link", "", () -> app.go(new Sources(app)));
        if (!tv.services.isEmpty()) pick(R.drawable.ic_timer, "Update by itself", "Your lists stay on the TV until then", "refresh", "never", new String[]{"never", "week", "day", "12h", "6h", "start"}, new String[]{"Only when I ask", "Every week", "Every day", "Every 12 hours", "Every 6 hours", "Each time the app starts"}, null);
    }

    /** What can be done with one of them. */
    private void one(TvDb.Service s) {
        if (tv.services.size() > 1) {
            Line l = row(R.drawable.ic_monitor, s.apart() ? "Show them on this TV" : "Use this service", s.off ? "Its lists and history are kept" : "Off hides it, and keeps its login, lists and history", "", () -> {
                if (!tv.use(s, s.off)) { app.say("Turn on another one first", R.drawable.ic_alert, 3000); return; }
                app.dropEngine();
                if (s.off) app.say(tv.several() ? s.name + " is off" : "Only " + tv.first().name + " is on now", R.drawable.ic_check, 3000);
            });
            l.flip(!s.off);
            said(l, s.apart() ? "Show them on this TV" : "Use " + s.name, !s.off);
        }
        if (s.off) { if (!s.apart()) gone(s); return; }
        if (Shared.can(tv, s)) {
            final boolean[] on = {Shared.on(tv, s)};
            Ui.Switch[] w = {null};
            Line l = row(R.drawable.ic_users, "One screen for everybody", "Whoever watches the same channel shares it through your Home. Only if your service allows it.", "", () -> { on[0] = !on[0]; Shared.set(tv, s, on[0]); w[0].set(on[0]); said((View) w[0].getParent(), "One screen for everybody", on[0]); });
            w[0] = l.flip(on[0]);
            said(l, "One screen for everybody", on[0]);
        }
        Sync.Problem p = tv.troubles.get(s.id);
        Status st = tv.status;
        boolean busy = tv.busy(s), next = tv.queued(s);
        boolean halt = busy && st.stopped, held = st != null && st.id == s.id && st.over && st.stopped;
        Line up = row(R.drawable.ic_reload, halt ? st.again ? "Restarting" : "Stopping" : busy ? "Restart update" : next ? "Next to update" : "Update now", halt ? "" : busy ? "From the beginning" : next ? "Starts when the other one is done" : held ? "Stopped. What was here before is still here" : p != null ? p.getMessage() : "Channels, movies and shows",
                busy || next ? "" : s.updated == 0 ? "Never" : String.valueOf(MainActivity.ago(s.updated)), () -> { if (tv.busy(s)) { if (!tv.status.stopped) tv.restart(s); } else tv.updateNow(s); });
        if (busy || next) turning(up);
        if (next || busy && !halt) also(up, "Stop update", R.drawable.ic_stop, () -> tv.stop(s));
        // Under the button, so that the button stays where it is when this comes.
        if (st != null && st.id == s.id && (!st.over || st.wrong() != null || System.currentTimeMillis() - st.ended < 60000)) out.addView(new Loading.Card(app), ui.lp(1100, -2, 58, 14));
        if (!s.link() && !s.folder()) row(R.drawable.ic_calendar, "Guide link", s.guide.isEmpty() ? s.tells() || !s.foundGuide.isEmpty() ? "Uses the one from your service" : "None" : s.guide, s.guide.isEmpty() ? "" : "Own", () -> app.askLong("Guide link (XMLTV)", "http://example.com/guide.xml", s.guide, v -> { s.guide = v.trim(); tv.db.save(s); tv.updateNow(s); }));
        if (s.apart()) return;                                  // its name, its folders and who sees them: LibraryScreen
        if (!s.folder()) row(R.drawable.ic_languages, "Languages and categories", null, "", () -> app.go(new SmallScreens.Choose(app)));
        row(R.drawable.ic_tag, "Name", null, s.name, () -> app.ask("Name of this service", "My TV", s.name, v -> { if (!v.trim().isEmpty()) { s.name = v.trim(); tv.db.save(s); tv.reload(); } }));
        if (s.xtream()) {
            if (Ways.many(s)) tv.sync.check(s, false);
            Line at = row(R.drawable.ic_server, "Addresses", Ways.many(s) ? "Another takes over when one stops" : "Add others for the same login, in case this one stops working", Ways.many(s) ? Ways.all(s).size() + ", using " + Store.host(Ways.now(s)) : Store.host(s.server), () -> addresses(s.id));
            if (Ways.many(s)) { List<String> all = Ways.all(s); int dot = all.size() > 10 ? 10 : 18; at.addView(new Loading.Dots(app, s, all), at.indexOfChild(at.right), ui.lp(dot * 3 / 2 * all.size() - dot / 2, dot, 0, 0)); ((LinearLayout.LayoutParams) at.right.getLayoutParams()).leftMargin = ui.px(20); }
        }
        if (s.jellyfin()) row(R.drawable.ic_key, "Sign in again", s.user, "", () -> app.go(new JellyfinScreen(app, s)));
        else if (!s.link() && !s.folder()) row(R.drawable.ic_key, "Change login", null, "", () -> app.go(new ConnectScreen(app, s)));
        gone(s);
    }

    private void gone(TvDb.Service s) {
        row(R.drawable.ic_trash, "Remove " + s.name, "Your saved titles from it go too", "", () -> {
            List<SidePanel.Item> l = new ArrayList<>();
            l.add(new SidePanel.Item("Keep it", R.drawable.ic_open, null, () -> { }));
            l.add(new SidePanel.Item("Remove", R.drawable.ic_remove, null, () -> { app.dropEngine(); app.say("Removing " + s.name + "\u2026", R.drawable.ic_remove, 3000); tv.remove(s, () -> { if (!closed) app.showSettings("TV services"); }); }));
            app.openPanel("Remove " + s.name + "?", "Its login, lists and history are deleted from this Fire TV. Your subscription is not affected.", l);
        });
    }

    /** Every address with how it does right now. */
    private void addresses(int id) { addresses(id, true); }
    private void addresses(int id, boolean look) {
        TvDb.Service s = tv.service(id);
        if (s == null || closed) return;
        List<String> all = Ways.all(s);
        String now = Ways.now(s);
        List<SidePanel.Item> l = new ArrayList<>();
        for (String a : all) {
            SidePanel.Item x = new SidePanel.Item(Ways.name(a), a.equals(now) ? R.drawable.ic_check : R.drawable.ic_server, "Checking\u2026", () -> address(id, a));
            x.end = new Loading.Dots(app, s, java.util.Collections.singletonList(a));
            l.add(x);
        }
        final String auto = "fastest:" + id;
        if (all.size() > 1) l.add(new SidePanel.Item("Use the fastest", R.drawable.ic_speed, tv.on(auto, true) ? "On" : "Off", () -> { tv.keep(auto, !tv.on(auto, true)); post(() -> addresses(id)); }));
        l.add(new SidePanel.Item("Add addresses", R.drawable.ic_plus, null, () -> app.askLong("Other addresses for this login", "http://tv2.example.com:8080", "", v -> {
            TvDb.Service x = tv.service(id);
            int n = x == null || v.isEmpty() ? 0 : tv.more(x, v);
            app.say(n == 0 ? "No new address in that" : n == 1 ? "1 address added" : n + " addresses added", n == 0 ? R.drawable.ic_alert : R.drawable.ic_check, 3000);
        })));
        final List<SidePanel.Item> rows = new ArrayList<>(l.subList(0, all.size()));
        if (all.size() > 6) java.util.Collections.rotate(l, l.size() - all.size());       // not below a long list
        final String how = "When the one in use stops working, LectusPlay looks through the others and goes on with one that works.";
        app.openPanel("Addresses", all.size() > 1 ? how : "Your service may have given you more than one. Add them all, and LectusPlay uses one that works.", l);
        final SidePanel p = app.panel();
        if (look) tv.sync.check(s, true);
        boolean[] gone = {false};
        long[] dark = {0};
        Loading.every(p, () -> {
            if (!Ways.now(s).equals(now) && !gone[0]) { gone[0] = true; post(() -> { if (app.panel() == p) addresses(id, false); }); return; }
            int bad = 0, good = 0;
            for (String a : all) { Ways.Mark m = Ways.mark(s, a); if (m == null) continue; if (m.state == Ways.FAILED) bad++; if (m.state == Ways.WORKS) good++; }
            if (good > 0) { dark[0] = 0; if (all.size() > 1) p.under(how); }
            else if (bad < all.size()) dark[0] = 0;
            else if (dark[0] == 0) { dark[0] = Net.now(); if (all.size() > 1) p.under("None of them answers. It may be the internet or the VPN. LectusPlay keeps looking."); }
            else if (Net.now() - dark[0] > 12000) tv.sync.check(s, true);
            for (int i = 0; i < all.size(); i++) {
                Ways.Mark m = Ways.mark(s, all.get(i));
                if (m == null) continue;
                boolean used = all.get(i).equals(now);
                p.value(rows.get(i), used && m.state == Ways.WORKS ? "In use, " + m.words : m.words);
                if (!used || m.state != Ways.FAILED || all.size() < 2 || gone[0]) continue;
                gone[0] = true;
                tv.ask(() -> tv.sync.find(s, now), (r, why) -> { if (r != null && r == Ways.MOVED && app.panel() == p) addresses(id); });
            }
        });
    }

    private void address(int id, String a) {
        TvDb.Service s = tv.service(id);
        if (s == null) return;
        List<SidePanel.Item> l = new ArrayList<>();
        if (!a.equals(Ways.now(s))) l.add(new SidePanel.Item("Use this one", R.drawable.ic_check, null, () -> tv.ask(() -> { tv.keep("fastest:" + id, false); tv.sync.use(s, a); return true; }, (r, why) -> addresses(id))));
        if (Ways.many(s)) l.add(new SidePanel.Item("Remove", R.drawable.ic_trash, null, () -> { tv.less(s, a); post(() -> addresses(id)); }));
        l.add(new SidePanel.Item("Back", R.drawable.ic_back, null, () -> addresses(id)));
        app.openPanel(Ways.name(a), a.equals(Ways.now(s)) ? "In use" : null, l);
        app.panel().up = () -> addresses(id);
    }

    /** The colours as dots; the name is that of the one highlighted, or else the chosen one. */
    private void look() {
        TextView name = ui.text(Ui.theme, 26, 600, Ui.SOFT);
        LinearLayout h = ui.line();
        h.setPadding(ui.px(20), 0, ui.px(32), 0);
        h.addView(ui.text("Colour", 30, 600, Ui.TEXT), new LinearLayout.LayoutParams(0, -2, 1));
        h.addView(name);
        out.addView(h, ui.lp(-1, 72, 0, 0));
        LinearLayout b = ui.line();
        b.setTag(PAIR);
        b.setPadding(ui.px(20), 0, 0, 0);
        b.setClipChildren(false);
        b.setClipToPadding(false);
        for (int i = 0; i < Ui.THEMES.length; i++) {
            final String t = Ui.THEMES[i];
            final int tone = Ui.tone(i);
            android.widget.ImageView v = ui.icon(R.drawable.ic_check, t.equals(Ui.theme) ? Ui.on(tone) : 0);
            v.setPadding(ui.px(26), ui.px(26), ui.px(26), ui.px(26));
            v.setContentDescription(t);
            Ui.press(v);
            // A ring with a gap, so that it also shows round the white one.
            android.graphics.drawable.GradientDrawable ring = ui.round(0, 46), dot = ui.round(tone, 36);
            android.graphics.drawable.LayerDrawable l = new android.graphics.drawable.LayerDrawable(new android.graphics.drawable.Drawable[]{ring, dot});
            int in = ui.px(10);
            l.setLayerInset(1, in, in, in, in);
            v.setBackground(l);
            v.setOnFocusChangeListener((x, on) -> { ring.setStroke(on ? ui.px(5) : 0, Color.WHITE); name.setText(on ? t : Ui.theme); });
            v.setOnClickListener(x -> { if (!t.equals(Ui.theme)) app.theme(t); });
            b.addView(v, ui.lp(92, 92, i == 0 ? 0 : 20, 0));
        }
        out.addView(b, ui.lp(-1, 110, 0, 0));
        if (!tv.isAdmin()) row(0, "Your name and picture", null, tv.me().name, () -> app.go(new PersonScreen(app, tv.me(), p -> { }))).face(tv.me());
        if (tv.isAdmin() || tv.limits().settings) {
            toggle(R.drawable.ic_play, "Opening animation", null, "intro", true);
            pick(R.drawable.ic_shape, "Screen edges", "When your TV cuts off the edges", "edges", "0", new String[]{"0", "2", "4", "6"}, new String[]{"As they are", "A little smaller", "Smaller", "Smallest"}, app::edges);
            if (MainActivity.canStart(app)) toggle(R.drawable.ic_tv, "Start with the TV", "Needs the right to show over other apps", "startboot", false, app::mayStart);
            toggle(R.drawable.ic_info, "Ask before closing", "When you press Back on Home", "askclose", false);
        }
    }
    /** To the colour in use. */
    void focusTheme() { ((LinearLayout) out.getChildAt(1)).getChildAt(java.util.Arrays.asList(Ui.THEMES).indexOf(Ui.theme)).requestFocus(); }

    private void player() {
        pick(R.drawable.ic_cpu, "Decoder", "Software is slower, but can fix a broken picture", "decoder", "auto", new String[]{"auto", "software"}, new String[]{"Automatic", "Software"}, app::dropEngine);
        pick(R.drawable.ic_cloud, "Loading ahead", "More helps slow Wi-Fi; channels start later", "buffer", "normal", new String[]{"normal", "large"}, new String[]{"Normal", "More"}, app::dropEngine);
        pick(R.drawable.ic_monitor, "Highest quality", null, "maxheight", "0", new String[]{"0", "1080", "720", "480"}, new String[]{"Automatic", "1080p", "720p", "480p"}, app::dropEngine);
        toggle(R.drawable.ic_film, "Match the film\u2019s frame rate", "Smoother; the screen may go black for a second", "matchrate", false);
        toggle(R.drawable.ic_star, "Best quality first", "Plays 4K or HD before other versions", "best", true, tv::reload);
        toggle(R.drawable.ic_copy, "Hide repeats", "One entry for each title", "merge", true, tv::reload);
        toggle(R.drawable.ic_low, "Show the download speed", "In the player, while the connection is too slow", "netline", true);
        toggle(R.drawable.ic_skip, "Play the next episode by itself", null, "autonext", true);
        pick(R.drawable.ic_sound, "Sound language", "Used when a film has more than one", "audiolang", "", new String[]{"", "en", "fr", "ar", "es", "de", "it", "pt", "tr"}, new String[]{"As the film comes", "English", "French", "Arabic", "Spanish", "German", "Italian", "Portuguese", "Turkish"}, app::dropEngine);
        pick(R.drawable.ic_shape, "Picture shape", null, "shape", "Fit", Engine.SHAPES, Engine.SHAPES, app::dropEngine);
        pick(R.drawable.ic_timer, "Hide the controls after", null, "panelhide", "5", new String[]{"3", "5", "10"}, new String[]{"3 seconds", "5 seconds", "10 seconds"}, null);
        row(R.drawable.ic_servercog, "Name sent to servers", "Only change this if your provider asks for it", tv.set("agent", "").isEmpty() ? "Standard" : "Own", () -> app.askLong("Name sent to servers (User-Agent)", Http.NAME, tv.set("agent", ""), v -> { tv.keep("agent", v.trim()); Http.agent = v.trim().isEmpty() ? Http.NAME : v.trim(); }));
    }

    private void subtitles() {
        pick(R.drawable.ic_subs, "Show subtitles", "The language to use when there is a choice", "sublang", "off", new String[]{"off", "en", "fr", "ar", "es", "de", "it", "pt", "tr"}, new String[]{"Off", "English", "French", "Arabic", "Spanish", "German", "Italian", "Portuguese", "Turkish"}, app::dropEngine);
        Runnable style = app::styleSubtitles;
        pick(R.drawable.ic_type, "Size", null, "subsize", "Medium", Engine.SIZES, Engine.SIZES, style);
        pick(R.drawable.ic_palette, "Colour", null, "subcolor", "White", Engine.COLORS, Engine.COLORS, style);
        pick(R.drawable.ic_square, "Background", null, "subback", "Box", Engine.BACKS, Engine.BACKS, style);
        pick(R.drawable.ic_low, "Position", null, "subplace", "Low", new String[]{"Low", "High"}, new String[]{"Low", "High"}, style);
    }

    private void channels() {
        toggle(R.drawable.ic_pause, "Pause and wind back live TV", "Keeps the last minutes while you watch", "rewind", true, app::dropEngine);
        toggle(R.drawable.ic_corner, "Show channels while browsing", "The highlighted channel plays beside the list", "preview", true);
        toggle(R.drawable.ic_calendar, "Live events first", "Live TV opens with what is on in sport", "livefirst", true);
        toggle(R.drawable.ic_channel, "Start on the last channel", "Opens it as soon as the app starts", "startlast", false);
        pick(R.drawable.ic_order, "Order of channels", null, "chorder", "name", new String[]{"name", "number"}, new String[]{"By name", "By number"}, null);
        pick(R.drawable.ic_calendar, "Keep the guide for", "For programmes your service still has", "guideback", "3", new String[]{"1", "3", "7"}, new String[]{"1 day back", "3 days back", "7 days back"}, () -> { for (TvDb.Service s : tv.services) tv.updateNow(s); });
        pick(R.drawable.ic_clock, "Record a little longer", "In case a programme runs late", "extra", "3", new String[]{"0", "3", "10", "30"}, new String[]{"No", "3 minutes", "10 minutes", "30 minutes"}, null);
        row(R.drawable.ic_record, "Recordings", null, "", app::showRecordings);
        Lineup mine = tv.catalog.line();
        if (mine != null && !mine.hidden.isEmpty()) row(R.drawable.ic_eye_off, "Hidden channels", "Only you do not see them", "" + mine.hidden.size(), () -> { ChannelsScreen.start(ChannelsScreen.HIDDEN); app.showChannels(); });
    }

    private void remote() {
        pick(R.drawable.ic_order, "Up and down on a channel", "While nothing covers the picture", "keys.updown", "list", new String[]{"list", "zap"}, new String[]{"Channel list", "Change channel"}, null);
        pick(R.drawable.ic_ok, "OK while watching", null, "keys.ok", "pause", new String[]{"pause", "show"}, new String[]{"Pause", "Show controls"}, null);
        pick(R.drawable.ic_forward10, "Rewind and fast forward", null, "keys.jump", "30", new String[]{"10", "30", "60", "300"}, new String[]{"10 s", "30 s", "1 min", "5 min"}, null);
        out.addView(ui.text("On every page", 28, 600, Ui.TEXT), ui.lp(-1, -2, 20, 30));
        String[][] k = {{"Play", "Plays what is highlighted"}, {"Menu, or hold OK", "Options, and remove from Continue"}, {"Rewind, fast forward", "Jump five places"}, {"Channel up, down", "Change channel, or open the guide"}, {"Numbers", "Go to that channel in Live TV"}};
        int[] i = {R.drawable.ic_play, R.drawable.ic_list, R.drawable.ic_forward10, R.drawable.ic_channel, R.drawable.ic_grid};
        for (int n = 0; n < k.length; n++) {
            LinearLayout l = ui.line();
            l.addView(ui.icon(i[n], Ui.SOFT), ui.lp(34, 34, 20, 0));
            l.addView(ui.text(k[n][0], 28, 600, Ui.SOFT), ui.lp(420, -2, 20, 0));
            l.addView(ui.text(k[n][1], 28, 500, Ui.SOFT));
            out.addView(l, ui.lp(-1, 60, 0, n == 0 ? 8 : 0));
        }
    }

    private void people() {
        row(R.drawable.ic_users, "People", "What each of them sees, their age and their time", tv.people().size() + "", () -> app.go(new PeopleScreen(app, null)));
        row(0, "Who\u2019s watching", null, tv.me().name, () -> app.go(new WhoScreen(app, false))).face(tv.me());
        toggle(R.drawable.ic_users, "Ask who\u2019s watching at the start", null, "askwho", tv.people().size() > 1);
        row(R.drawable.ic_padlock, "PIN", "Guards adult titles and leaving a Kids profile", tv.hasPin() ? "Change" : "Off", () -> {
            if (!tv.hasPin()) { app.makePin(this::fill); return; }
            List<SidePanel.Item> l = new ArrayList<>();
            l.add(new SidePanel.Item("Change it", R.drawable.ic_lock, null, () -> app.askPin(() -> app.makePin(this::fill))));
            l.add(new SidePanel.Item("Remove it", R.drawable.ic_remove, "Also hides adult titles", () -> app.askPin(() -> { boolean a = tv.on("adult", false); tv.pin(null); tv.keep("adult", false); if (a) tv.reload(); fill(); })));
            app.openPanel("PIN", null, l);
        });
        row(R.drawable.ic_eye_off, "Adult titles", tv.hasPin() ? "Shown only after the PIN" : "Choose a PIN first", tv.on("adult", false) ? "On" : "Hidden", () -> {
            Runnable flip = () -> { tv.keep("adult", !tv.on("adult", false)); tv.reload(); fill(); };
            if (tv.on("adult", false)) flip.run(); else if (tv.hasPin()) app.needPin(flip); else app.makePin(flip);
        });
        if (tv.isAdmin() || tv.hasPin()) row(R.drawable.ic_eye_off, "PIN for hidden channels", "Live TV, Hidden", ChannelsScreen.hiddenLocked(tv) ? "On" : "Off", () -> {
            Runnable flip = () -> { tv.keep("hiddenpin", !tv.on("hiddenpin", false)); tv.unlocked = false; if (!closed) fill(); };
            if (tv.hasPin()) app.askPin(flip); else app.makePin(flip);
        });
    }

    private void accounts() {
        toggle(R.drawable.ic_star, "Suggestions and reviews", "Popular titles, critics and marks", "discover", true, app.discover::forget);
        words("Optional. Each needs your own free key.");
        row(R.drawable.ic_phone, "Use my phone", "Type or paste the keys there", "", () -> app.showPhone("keys"));
        row(R.drawable.ic_subs, "OpenSubtitles", "To find subtitles online, with your own free key", app.online.subtitles() ? "Ready" : "", () -> key("OpenSubtitles API key", "os.key"));
        row(R.drawable.ic_subs, "SubDL", "To find subtitles online, with your own free key", app.online.subdl() ? "Ready" : "", () -> key("SubDL API key", "subdl.key"));
        row(0, "TMDB", "Suggestions, reviews, trailers, pictures", app.discover.tmdb() ? "Ready" : "", () -> app.askLong("TMDB API key", "", tv.set("tmdb.key", ""), v -> tv.ask(() -> v.trim().isEmpty() ? null : app.discover.check(v.trim()), (no, why) -> {
            if (no != null) { app.say(no, R.drawable.ic_off, 5000); return; }
            tv.keep("tmdb.key", v.trim());
            app.discover.forget();
            fill();
        }))).logo(R.drawable.logo_tmdb);
        row(0, "OMDb", "IMDb, Rotten Tomatoes and Metacritic marks", tv.set("omdb.key", "").isEmpty() ? "" : "Ready", () -> key("OMDb API key", "omdb.key"));
        row(0, "Trakt", "Your lists on Home, and what you watched", app.online.traktOn() ? "Signed in" : app.online.traktReady() ? "Sign in" : "", () -> {
            if (app.online.traktOn()) own().account("trakt"); else if (app.online.traktReady()) signIn("trakt"); else app.showPhone("keys");
        });
        row(R.drawable.ic_list, "MDBList", "Your lists on Home, and what you watched", tv.own.in("mdblist") ? "Ready" : "", () -> {
            if (tv.own.in("mdblist")) own().account("mdblist");
            else app.askLong("MDBList API key", "", "", v -> tv.ask(() -> v.trim().isEmpty() ? null : tv.own.check(v.trim()), (no, why) -> { if (no != null) app.say(no, R.drawable.ic_off, 5000); else { tv.keep("mdblist.key", v.trim()); fill(); } }));
        });
        row(R.drawable.ic_check, "Simkl", "Your lists on Home, and what you watched", tv.own.in("simkl") ? "Signed in" : tv.set("simkl.id", "").isEmpty() ? "" : "Sign in", () -> {
            if (tv.own.in("simkl")) own().account("simkl"); else if (!tv.set("simkl.id", "").isEmpty()) signIn("simkl"); else app.askLong("Simkl client ID", "", "", v -> { if (v.trim().isEmpty()) return; tv.keep("simkl.id", v.trim()); fill(); signIn("simkl"); });
        });
        int n = tv.own.onHome().size();
        row(R.drawable.ic_home, "Lists on Home", "From Trakt, MDBList, Simkl or a link", n == 0 ? "" : "" + n, () -> own().lists());
    }
    private OwnPanels own() { return new OwnPanels(app, () -> { if (!closed) fill(); }); }

    private void key(String title, String key) { app.askLong(title, "", tv.set(key, ""), v -> { tv.keep(key, v.trim()); fill(); }); }

    private void signIn(String from) {
        final boolean trakt = from.equals("trakt");
        final String name = OwnLists.called(from);
        app.say("Asking " + name + " for a code\u2026", R.drawable.ic_reload, 8000);
        tv.ask(() -> trakt ? app.online.traktCode() : tv.own.simklCode(), (c, why) -> {
            app.hush();
            if (c == null) { app.say(name + " did not answer. Check the client ID.", R.drawable.ic_off, 4000); return; }
            List<SidePanel.Item> l = new ArrayList<>();
            l.add(new SidePanel.Item("Cancel", R.drawable.ic_remove, null, () -> { }));
            app.openPanel(c[1], "On your phone, open " + c[2].replaceFirst("https?://", "") + " and type this code. This closes by itself.", l);
            wait(trakt, name, c, app.panel(), System.currentTimeMillis() + Integer.parseInt(c[4]) * 1000L);
        });
    }

    private void wait(boolean trakt, String name, String[] c, SidePanel p, long until) {
        postDelayed(() -> {
            if (closed || app.panel() != p) return;
            if (System.currentTimeMillis() > until) { app.closePanel(); app.say("That code ran out. Try again.", R.drawable.ic_off, 4000); return; }
            tv.ask(() -> trakt ? app.online.traktTry(c[0]) : tv.own.simklTry(c[0]), (ok, why) -> {
                if (app.panel() != p) return;
                if (ok != null && ok) { app.closePanel(); app.say("Signed in to " + name, R.drawable.ic_ok, 3000); fill(); }
                else if (why != null && !(why instanceof java.io.IOException && !(why instanceof Http.Refused))) { app.closePanel(); app.say(name + " did not accept this. Try again.", R.drawable.ic_off, 4000); }
                else wait(trakt, name, c, p, until);
            });
        }, Math.max(1, Integer.parseInt(c[3])) * 1000L);
    }

    private void backup() {
        words("One file with everything, on your phone. It holds your passwords, so keep it private.");
        final AutoBackup a = new AutoBackup(app);
        row(R.drawable.ic_sync, "Backup by itself", !a.problem().isEmpty() ? a.problem() : a.on() && a.last() > 0 ? "Last one " + Tv.day(a.last()) + " at " + Tv.clock(a.last()) : "Every day, on this TV or on your own server", a.where().equals("here") ? "On this TV" : a.on() ? "On my server" : "Off", () -> a.choose(() -> { if (!closed) fill(); }));
        if (a.on()) row(R.drawable.ic_history, "Go back to an earlier one", "The last five are kept", "", () -> a.back(() -> { }));
        row(R.drawable.ic_phone, "Save or restore with my phone", "Scan a code to open the page", "", () -> app.showPhone("backup"));
    }

    private void about() {
        long pics = 0;
        java.io.File[] f = new java.io.File(app.getCacheDir(), "pics").listFiles();
        if (f != null) for (java.io.File x : f) pics += x.length();
        String v = "";
        try { v = app.getPackageManager().getPackageInfo(app.getPackageName(), 0).versionName; } catch (android.content.pm.PackageManager.NameNotFoundException ignored) { }
        LinearLayout brand = ui.line();
        android.widget.ImageView mark = new android.widget.ImageView(app);
        mark.setImageResource(R.drawable.brand);
        brand.addView(mark, ui.lp(110, 88, 0, 0));
        brand.addView(ui.title("LectusPlay", 56), ui.lp(-2, -2, 22, 0));
        TextView version = ui.text(v, 28, 500, Ui.SOFT);
        brand.addView(version, ui.lp(-2, -2, 18, 0));
        out.addView(brand, ui.lp(-2, 100, 12, 6));
        if (!Updates.fromShop(app)) {
            row(R.drawable.ic_reload, "Look for a new version", "", "", () -> Updates.look(app, true));
            toggle(R.drawable.ic_bell, "Tell me about new versions", "When the app opens", "updates", true);
        }
        row(R.drawable.ic_image, "Space for pictures", "Posters and channel marks", Tv.bytes(pics), () -> tv.ask(() -> { java.io.File[] g = new java.io.File(app.getCacheDir(), "pics").listFiles(); if (g != null) for (java.io.File x : g) x.delete(); return true; }, (x, why) -> fill()));
        row(R.drawable.ic_info, "Terms of use", "What you may add, and what is not allowed", "", () -> app.go(new PaperScreen(app, "terms.md")));
        row(R.drawable.ic_lock, "Privacy", "What stays here, and whom the app asks", "", () -> app.go(new PaperScreen(app, "privacy.md")));
        row(R.drawable.ic_book, "Licences", "Of LectusPlay and of the parts made by others", "GPL 3.0", () -> app.go(new PaperScreen(app, "licences.txt", "gpl-3.0.txt")));
        words("LectusPlay comes empty. Add only what you have the right to watch. Playback uses Media3 (Apache 2.0) and FFmpeg audio decoders by the Jellyfin project (GPL 3.0). Icons by Lucide (ISC). This application uses TMDB and the TMDB APIs but is not endorsed, certified, or otherwise approved by TMDB. Suggestions, marks and critics\u2019 words also come from Wikidata (CC0), Wikipedia (CC BY-SA 4.0) and TVmaze (CC BY-SA 4.0).");
    }

    /** Right goes to the first row, Left back to the subject, and neither list ends in the other. */
    @Override public boolean key(android.view.KeyEvent e) {
        View f = findFocus();
        if (f == null || e.getAction() != android.view.KeyEvent.ACTION_DOWN) return false;
        int i = parts.indexOfChild(f), k = -1;
        for (int n = 0; n < out.getChildCount(); n++) if (out.getChildAt(n).hasFocus()) k = n;
        int side = side(k);
        switch (e.getKeyCode()) {
            case android.view.KeyEvent.KEYCODE_DPAD_RIGHT: if (i >= 0) { open((String) f.getTag()); focusRow(0); } else beside(k, side + 1); return i >= 0 || k >= 0;
            case android.view.KeyEvent.KEYCODE_DPAD_LEFT: if (k >= 0 && !(side > 0 && beside(k, side - 1))) focusFirst(); return k >= 0;
            case android.view.KeyEvent.KEYCODE_DPAD_DOWN:
                if (i >= 0) return i == parts.getChildCount() - 1;
                if (k < 0) return false;
                for (int n = k + 1; n < out.getChildCount(); n++) if (lead(out.getChildAt(n)) != null) return false;
                scroll.smoothScrollBy(0, ui.px(400));                 // words below the last row
                return true;
            default: return false;
        }
    }

    @Override public void focusFirst() { for (int i = 0; i < parts.getChildCount(); i++) if (part.equals(parts.getChildAt(i).getTag())) parts.getChildAt(i).requestFocus(); }
    @Override public void again() { fill(); }
}
