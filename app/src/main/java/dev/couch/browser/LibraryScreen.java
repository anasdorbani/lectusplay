package dev.couch.browser;

import android.annotation.SuppressLint;
import android.view.Gravity;
import android.view.View;
import android.widget.FrameLayout;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Locale;

/** The library of LectusPlay Home, for the admin: its folders and who sees them, how far Home is with looking through them, and what it needs somebody for (docs/library.md). */
@SuppressLint("ViewConstructor")
final class LibraryScreen extends Page {
    static final String[] KINDS = {"films", "shows", "mixed", "home", "music", "photos", "books", "audiobooks", "podcasts"};
    static final String[] NAMES = {"Movies", "Shows", "Movies and shows", "Home videos", "Music", "Photos", "Books", "Audiobooks", "Podcasts"};
    static final int[] ICONS = {R.drawable.ic_film, R.drawable.ic_shows, R.drawable.ic_layers, R.drawable.ic_video, R.drawable.ic_music, R.drawable.ic_image, R.drawable.ic_book, R.drawable.ic_headphones, R.drawable.ic_mic};
    private static final String[] ONE = {"movie", "show", "title", "video", "song", "photo", "book", "audiobook", "episode"};
    private static final String[] LANGUAGES = {"en", "de", "fr", "es", "it", "nl", "pt", "pl", "sv", "da", "nb", "fi", "cs", "tr", "ar", "ja", "ko", "zh"};
    private static final String[] COUNTRIES = {"US", "GB", "CA", "AU", "DE", "FR", "ES", "IT", "NL", "BE", "CH", "AT", "PT", "BR", "MX", "PL", "SE", "DK", "NO", "FI", "IE", "TR", "JP"};

    private final LinearLayout out, going;
    private final TextView what, far;
    private final View done, track;
    private final View add;
    private JSONObject now, converter;
    /** What the rows were made from, so that they are only made anew when something in them changed. */
    private String drawn = "";

    /** The service whose library it is, or null when there is none here to change. */
    static TvDb.Service of(Tv tv) { if (tv.home.joined()) for (TvDb.Service s : tv.services) if (s.library() && !s.off) return s; return null; }

    LibraryScreen(MainActivity app) {
        super(app, "Settings");
        theme();
        clock.setVisibility(GONE);
        addView(ui.title("Library", 60), ui.at(Ui.LEFT, 50, -2, -2));
        LinearLayout top = ui.line();
        top.addView(add = ui.tool("Add a folder", R.drawable.ic_plus, 70, Ui.CHOSEN, () -> app.go(new FolderScreen(app))), ui.lp(-2, 70, 0, 0));
        View more = ui.tool("More", R.drawable.ic_more, 70, Ui.GLASS, () -> more(null));
        top.addView(more, ui.lp(-2, 70, 16, 0));
        Ui.closeEnds(top);
        menu(add);
        menu(more);
        LayoutParams p = ui.at(0, 46, -2, 70);
        p.gravity = Gravity.END;
        p.rightMargin = ui.px(90);
        addView(top, p);

        going = ui.column();
        LinearLayout l = ui.line();
        ImageView turns = ui.icon(R.drawable.ic_reload, Ui.LINE);
        SettingsScreen.turning(turns);
        l.addView(turns, ui.lp(28, 28, 0, 0));
        l.addView(what = ui.text("", 27, 600, Ui.TEXT), new LinearLayout.LayoutParams(0, -2, 1));
        ((LinearLayout.LayoutParams) what.getLayoutParams()).leftMargin = ui.px(20);
        l.addView(far = ui.text("", 26, 500, Ui.SOFT));
        going.addView(l, ui.lp(-1, 40, 0, 0));
        FrameLayout bar = new FrameLayout(app);
        track = new View(app);
        track.setBackground(ui.round(0x40FFFFFF, 3));
        done = new View(app);
        done.setBackground(ui.round(Ui.LINE, 3));
        bar.addView(track, new FrameLayout.LayoutParams(-1, -1));
        bar.addView(done, new FrameLayout.LayoutParams(0, -1));
        going.addView(bar, ui.lp(-1, 5, 0, 14));
        going.setVisibility(GONE);
        addView(going, ui.at(Ui.LEFT + 10, 162, 1638, -2));

        android.widget.ScrollView s = ui.scroller(80);
        Ui.clip(s);
        out = ui.column();
        out.setPadding(0, 0, 0, ui.px(80));
        s.addView(out);
        addView(s, ui.at(Ui.LEFT - 16, 236, 1690, -1));
        look();
    }

    // ---------------------------------------------------------------- asking Home

    private final Runnable look = this::look;
    /** Home is asked often while it is busy, else now and then. */
    private void look() {
        removeCallbacks(look);
        if (closed) return;
        tv.ask(() -> new JSONObject[]{tv.home.admin("GET", "/v1/library", null), converter()}, (x, why) -> {
            if (closed) return;
            if (x != null) { now = x[0]; converter = x[1]; }
            fill(why);
            postDelayed(look, now != null && busy() ? 2000 : 15000);
        });
    }
    /** A Home can have a library and nothing that converts. */
    private JSONObject converter() { try { return tv.home.admin("GET", "/v1/converter", null); } catch (java.io.IOException e) { Tv.log("no converter", e); return null; } }
    private boolean busy() { return Deep.in(now, "scan").optBoolean("on") || converter != null && (converter.optBoolean("testing") || Deep.in(converter, "getting").optBoolean("on")); }

    /** Something is done there, then the page says how it is now. */
    private void send(String method, String path, JSONObject body, String said) {
        tv.ask(() -> tv.home.admin(method, path, body), (o, why) -> {
            if (why != null) app.say(Home.says(why), R.drawable.ic_alert, 4500); else if (said != null) app.say(said, R.drawable.ic_check, 3000);
            look();
        });
    }
    private static JSONObject body(Object... l) { JSONObject o = new JSONObject(); try { for (int i = 0; i + 1 < l.length; i += 2) o.put((String) l[i], l[i + 1]); } catch (JSONException e) { throw new IllegalStateException(e); } return o; }

    // ---------------------------------------------------------------- the page

    private void fill(Exception why) {
        if (now == null) {
            if (out.getChildCount() == 0 && why != null) {
                out.addView(ui.text(Home.says(why), 30, 600, Ui.TEXT), ui.lp(-1, -2, 26, 20));
                View again = ui.button("Try again", R.drawable.ic_reload, 66, Ui.GLASS, () -> { out.removeAllViews(); look(); });
                out.addView(again, ui.lp(-2, 66, 16, 26));
                if (!hasFocus() || add.isFocused()) again.requestFocus();
            }
            return;
        }
        scan(Deep.in(now, "scan"));
        String is = now.opt("folders") + " " + now.opt("counts") + words(converter) + who();
        if (is.equals(drawn)) return;
        drawn = is;
        View f = findFocus();
        Object had = f == null ? null : f.getTag();
        boolean first = out.getChildCount() == 0;
        out.removeAllViews();
        int unsure = Deep.in(now, "counts").optInt("unsure");
        if (unsure > 0) {
            Line l = line("unsure", 0, unsure == 1 ? "1 title needs you" : Status.number(unsure) + " titles need you", "Which movie or show is it?");
            FrameLayout room = new FrameLayout(app);
            View dot = new View(app);
            dot.setBackground(ui.round(Loading.WARN, 8));
            room.addView(dot, new FrameLayout.LayoutParams(ui.px(16), ui.px(16), Gravity.CENTER));
            l.addView(room, 0, Line.room(ui, 48));
            l.press(() -> app.go(new MatchScreen(app)), null);
            l.addView(ui.icon(R.drawable.ic_right, Ui.SOFT), ui.lp(30, 30, 34, 0));
        }
        List<Tv.Person> people = tv.people();
        for (JSONObject x : Deep.list(now.opt("folders"))) {
            int k = kind(x);
            boolean there = x.optBoolean("there", true);
            Line l = line("folder:" + x.optString("id"), there ? ICONS[k] : R.drawable.ic_disk, x.optString("name"), there ? count(x, k) : "Not connected. Nothing is lost");
            l.addView(ServicesScreen.faces(app, people, p -> sees(p, x)), ui.lp(-2, 60, 0, 0));
            l.addView(ui.icon(R.drawable.ic_right, Ui.SOFT), ui.lp(30, 30, 34, 0));
            l.press(() -> open(x, null), null);
        }
        if (Deep.list(now.opt("folders")).isEmpty()) line("none", R.drawable.ic_plus, "Add your first folder", "Movies, shows, music, photos or books on " + tv.home.name()).press(() -> app.go(new FolderScreen(app)), null);
        if (converter != null) line("converter", R.drawable.ic_cpu, "Converting", words(converter)).press(this::converting, null);
        View to = had == null ? null : out.findViewWithTag(had);
        if (to != null) to.requestFocus(); else if (first && (!hasFocus() || add.isFocused()) || f != null && !f.isAttachedToWindow()) focusFirst();
    }
    private Line line(String tag, int icon, String name, String sub) {
        Line l = new Line(app, 0);
        if (icon != 0) l.addView(ui.icon(icon, Ui.TEXT), 0, Line.room(ui, 48));
        l.words(name, sub, "");
        l.setTag(tag);
        l.setContentDescription(name + ". " + sub);
        out.addView(l, ui.lp(-1, 106, 0, out.getChildCount() == 0 ? 0 : 5));
        return l;
    }

    private void scan(JSONObject s) {
        boolean on = s.optBoolean("on");
        going.setVisibility(on ? VISIBLE : GONE);
        ((LayoutParams) ((View) out.getParent()).getLayoutParams()).topMargin = ui.px(on ? 236 : 170);
        ((View) out.getParent()).requestLayout();
        if (!on) return;
        String words = s.optString("words"), in = "";
        for (JSONObject x : Deep.list(now.opt("folders"))) if (x.optString("id").equals(s.optString("folder"))) in = x.optString("name");
        long n = s.optLong("done"), of = s.optLong("of");
        boolean whole = !words.isEmpty() && Character.isDigit(words.charAt(0));       // "312 of 900 looked up, slow without a key"
        what.setText(whole ? words : !in.isEmpty() ? "Looking through " + in : words.isEmpty() ? "Looking through your folders" : words);
        far.setText(whole ? "" : of > 0 ? Status.number((int) n) + " of " + Status.number((int) of) : n > 0 ? Status.number((int) n) : "");
        Ui.gone(track, of <= 0);
        done.getLayoutParams().width = of <= 0 ? 0 : Math.round(ui.px(1638) * Math.min(1f, n / (float) of));
        done.requestLayout();
    }

    /** One that a newer Home knows and this app does not counts titles, as the mixed one. */
    static int kind(JSONObject folder) { int k = Arrays.asList(KINDS).indexOf(folder.optString("kind")); return k < 0 ? 2 : k; }
    private String count(JSONObject x, int k) {
        int n = x.optInt("count"), shows = 0;
        if (n == 0) return "Nothing in it yet";
        String s = Status.number(n) + " " + ONE[k] + (n == 1 ? "" : "s");
        for (JSONObject o : Deep.list(now.opt("folders"))) if (o.optString("kind").equals("shows") || o.optString("kind").equals("mixed")) shows++;
        int e = Deep.in(now, "counts").optInt("episodes");
        return k == 1 && shows == 1 && e > 0 ? s + ", " + Status.number(e) + (e == 1 ? " episode" : " episodes") : s;
    }

    // ---------------------------------------------------------------- who sees a folder

    /** Home keeps a folder from somebody in the group of films, one with shows in that of shows as well (docs/library.md). */
    private boolean sees(Tv.Person p, JSONObject folder) {
        TvDb.Service s = of(tv);
        Limits l = tv.limits(p.id);
        if (s == null || !l.sees(s)) return false;
        String id = folder.optString("id");
        Limits.Group a = l.groups.get(Limits.sid(s) + ":1"), b = kind(folder) == 1 ? l.groups.get(Limits.sid(s) + ":2") : null;
        return (a == null || a.sees(id)) && (b == null || b.sees(id));
    }
    static void show(Limits l, String sid, JSONObject folder, boolean on) {
        for (int k = 1; k <= (kind(folder) == 1 || kind(folder) == 2 ? 2 : 1); k++) {
            Limits.Group g = l.groups.get(sid + ":" + k);
            if (g == null) l.groups.put(sid + ":" + k, g = new Limits.Group());
            if (on == g.only) g.ids.add(folder.optString("id")); else g.ids.remove(folder.optString("id"));
        }
    }
    private String who() { StringBuilder b = new StringBuilder(); for (Tv.Person p : tv.people()) b.append(p.id).append(p.name).append(p.face).append(p.color).append(tv.limits(p.id).json()); return b.toString(); }

    private void open(JSONObject x, Tv.Person front) {
        final String id = x.optString("id"), at = "/v1/library/folders/" + id, name = x.optString("name");
        final TvDb.Service s = of(tv);
        List<SidePanel.Item> l = new ArrayList<>();
        l.add(new SidePanel.Item("Look through it now", R.drawable.ic_reload, null, () -> send("POST", "/v1/library/scan", body("folder", id), "Looking through " + name)));
        l.add(new SidePanel.Item("Name", R.drawable.ic_pencil, name, () -> app.ask("Name of this folder", "Movies", name, v -> { if (!v.trim().isEmpty()) send("PUT", at, body("name", v.trim()), null); })));
        // One for podcasts belongs to Home, which writes them there: none is changed from or to it.
        if (!x.optString("kind").equals("podcasts")) l.add(new SidePanel.Item("What is in it", ICONS[kind(x)], NAMES[kind(x)], () -> {
            List<SidePanel.Item> k = new ArrayList<>();
            for (int i = 0; i < 8; i++) { final String to = KINDS[i]; k.add(SidePanel.Item.check(NAMES[i], null, i == kind(x), () -> send("PUT", at, body("kind", to), null))); }
            app.openPanel("What is in it", name, k);
            app.panel().up = () -> open(x, null);
        }));
        List<Tv.Person> people = tv.people();
        if (people.size() > 1 && s != null) {
            l.add(SidePanel.Item.head("Who sees it"));
            for (Tv.Person p : people) if (p.id != tv.admin()) {
                boolean on = sees(p, x);
                // Who may not see anything of Home gets that first, under TV services.
                SidePanel.Item i = SidePanel.Item.check(p.name, null, on, () -> {
                    if (!tv.limits(p.id).sees(s)) { app.say("Nothing from " + s.name + " is open to " + p.name + ". Change that under TV services", R.drawable.ic_info, 5000); return; }
                    PeopleScreen.set(app, p, n -> show(n, Limits.sid(s), x, !on), () -> { if (closed) return; fill(null); open(x, p); });
                });
                if (front != null && front.id == p.id) i.front();
                l.add(i);
            }
        }
        // The one Home was started with is given there.
        if (!x.optBoolean("fixed")) l.add(new SidePanel.Item("Take out of LectusPlay", R.drawable.ic_trash, null, () -> {
            List<SidePanel.Item> k = new ArrayList<>();
            k.add(new SidePanel.Item("Keep it", R.drawable.ic_open, null, () -> { }));
            k.add(new SidePanel.Item("Take it out", R.drawable.ic_remove, null, () -> send("DELETE", at, null, name + " is taken out")));
            app.openPanel("Take out " + name + "?", "Your files stay where they are. Only LectusPlay does not show them any more.", k);
        }));
        app.openPanel(name, x.optString("path"), l);
    }

    // ---------------------------------------------------------------- what is needed seldom

    private void more(String front) {
        if (now == null) return;
        JSONObject set = Deep.in(now, "settings");
        List<SidePanel.Item> l = new ArrayList<>();
        l.add(new SidePanel.Item("Look for new files now", R.drawable.ic_reload, null, () -> send("POST", "/v1/library/scan", body(), "Looking through your folders")));
        l.add(new SidePanel.Item("Look titles up online", R.drawable.ic_globe, set.optBoolean("outside", true) ? "On" : "Off", () -> set("outside", !set.optBoolean("outside", true))));
        l.add(new SidePanel.Item("Language", R.drawable.ic_languages, language(set.optString("language", "en")), () -> choose("Language of names and stories", "language", LANGUAGES, set.optString("language", "en"))));
        l.add(new SidePanel.Item("Age limits as in", R.drawable.ic_user, country(set.optString("country", "US")), () -> choose("Age limits as in", "country", COUNTRIES, set.optString("country", "US"))));
        l.add(new SidePanel.Item("Keep facts beside the movies", R.drawable.ic_disk, set.optBoolean("nfo") ? "On" : "Off", () -> set("nfo", !set.optBoolean("nfo"))));
        l.add(new SidePanel.Item("Read every file again", R.drawable.ic_restart, null, () -> send("POST", "/v1/library/scan", body("all", true), "Reading every file again")));
        app.openPanel("More", "Online, only the name and the year of a title are sent. Other programs can read facts kept beside the movies.", l);
    }
    private void set(String k, Object v) { send("PUT", "/v1/library/settings", body(k, v), null); }
    private static String language(String s) { String n = new Locale(s).getDisplayLanguage(Locale.ENGLISH); return n.isEmpty() ? s : n; }
    private static String country(String s) { String n = new Locale("", s).getDisplayCountry(Locale.ENGLISH); return n.isEmpty() ? s : n; }
    private void choose(String title, String key, String[] of, String is) {
        List<String> all = new ArrayList<>(Arrays.asList(of));
        if (!all.contains(is)) all.add(0, is);
        List<SidePanel.Item> l = new ArrayList<>();
        for (String x : all) l.add(SidePanel.Item.check(key.equals("country") ? country(x) : language(x), null, x.equals(is), () -> set(key, x)));
        app.openPanel(title, null, l);
        app.panel().up = () -> more(key);
    }

    /** How it is with converting, in one sentence. */
    static String words(JSONObject c) {
        if (c == null) return "";
        JSONObject get = Deep.in(c, "getting"), r = c.optJSONObject("report");
        if (get.optBoolean("on")) return "Getting ffmpeg, which it needs, " + Math.round(100 * get.optDouble("part", 0)) + "%";
        if (c.isNull("tools")) return "Not possible yet: ffmpeg is missing. Get it here";
        if (c.optBoolean("testing")) return "Trying out what this computer can do";
        int n = Deep.list(c.opt("going")).size();
        if (r == null && n == 0) return "Ready. Not tried out yet what this computer can do";
        String chip = r == null ? "" : r.optString("hardware");
        String how = chip.isEmpty() || chip.equals("software") ? "Done by the processor" : "Done by the graphics chip";
        return n == 0 ? how + ", when a device cannot play a movie as it is" : how + ", " + (n == 1 ? "1 movie" : n + " movies") + " just now";
    }
    private void converting() {
        if (converter == null) return;
        JSONObject later = Deep.in(converter, "later"), r = Deep.in(converter, "report");
        List<SidePanel.Item> l = new ArrayList<>();
        if (converter.isNull("tools")) l.add(new SidePanel.Item("Get ffmpeg", R.drawable.ic_save, null, () -> send("POST", "/v1/converter/get", null, "Getting ffmpeg")));
        else l.add(new SidePanel.Item("Try out this computer", R.drawable.ic_reload, null, () -> send("POST", "/v1/converter/test", null, "This takes about a minute")));
        l.add(SidePanel.Item.head("Pictures for the timeline and intros"));
        String when = Deep.in(converter, "settings").optString("later", "night");
        String[] keys = {"night", "quiet", "never"}, names = {"At night", "Whenever it is quiet", "Never"};
        for (int i = 0; i < 3; i++) { final String k = keys[i]; l.add(SidePanel.Item.check(names[i], null, k.equals(when), () -> send("PUT", "/v1/converter", body("later", k), null))); }
        StringBuilder b = new StringBuilder(words(converter)).append('.');
        JSONArray no = r.optJSONArray("words");
        String bad = Deep.in(converter, "getting").optString("words");
        if (!bad.isEmpty()) b.append(' ').append(bad); else if (no != null && no.length() > 0) b.append(' ').append(no.optString(0));
        int left = later.optInt("left");
        if (left > 0 && b.length() < 160) b.append(" Pictures are still to come for ").append(Status.number(left)).append(left == 1 ? " file." : " files.");
        app.openPanel("Converting", b.toString(), l);
    }

    @Override public void focusFirst() { if (out.getChildCount() > 0 && out.getChildAt(0).requestFocus()) return; if (out.getChildCount() > 1) out.getChildAt(1).requestFocus(); else add.requestFocus(); }
    @Override public void again() { look(); if (now != null) fill(null); }
    @Override public void closed() { super.closed(); removeCallbacks(look); }
}
