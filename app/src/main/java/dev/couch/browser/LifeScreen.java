package dev.couch.browser;

import android.annotation.SuppressLint;
import android.view.View;
import android.widget.TextView;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.IOException;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/** Somebody of a film or show: who they are, what they are in here, and what they are known for. */
@SuppressLint("ViewConstructor")
final class LifeScreen extends Page {
    private final Under under;
    private final TextView line, about;
    private final Bones bones;

    /** What is known of them and their films here, each with their part in it. */
    private static final class Here { String line = "", about = "", pic; List<Deep.Award> awards = new ArrayList<>(); final Map<Item, String> films = new LinkedHashMap<>(); final List<String> from = new ArrayList<>(), credits = new ArrayList<>(); }
    private static final int HERE = 0, KNOWN = 1, FROM = 2;
    private final android.widget.LinearLayout cup;
    private Here here;
    private Life.Person told;

    /** "in" is the title they were found by: it says which one of that name is meant. */
    LifeScreen(MainActivity app, Told.Role who, TvDb.Service of, Item in) {
        super(app, in.kind == Item.MOVIE ? "Movies" : "Shows");
        backdrop(false);
        under = new Under(this, 580, 3);
        under.name(who.name, null);
        android.widget.LinearLayout h = ui.column();
        h.addView(ui.title(who.name, who.name.length() > 24 ? 60 : 92), ui.lp(-1, -2, 0, 0));
        line = ui.text(who.job.isEmpty() ? "" : who.job, 28, 600, Ui.TEXT);
        h.addView(line, ui.lp(-1, 38, 0, 12));
        about = ui.text("", 28, 500, Ui.SOFT);
        about.setMaxLines(4);
        about.setEllipsize(android.text.TextUtils.TruncateAt.END);
        about.setLineSpacing(0, 1.25f);
        h.addView(about, ui.lp(-1, -2, 0, 14));
        cup = ui.line();
        h.addView(cup, ui.lp(-1, 56, -22, 12));
        under.head.addView(h, ui.lp(880, -2, Ui.LEFT, 120));
        addView(under, new LayoutParams(-1, -1));
        bones = new Bones(app).shelf(580, 232, 348);
        addView(bones, new LayoutParams(-1, -1));
        bones.start();
        behind(who.pic == null ? null : who.pic.replace("maxWidth=300", "maxWidth=720"), who.name);
        ground(ui.tone(who.name, who.pic));
        tv.ask(() -> look(who, of), (l, why) -> {
            if (closed) return;
            bones.stop();
            here = l == null ? new Here() : l;
            if (here.pic != null) behind(here.pic, who.name);
            if (here.films.isEmpty()) under.put(HERE, "Nothing with " + who.name + " here", false, () -> { android.widget.LinearLayout r = ui.line(); r.addView(ui.pill("Back", 60, 26, Ui.GLASS, Ui.TEXT, app::onBackPressed), ui.lp(-2, 60, Ui.LEFT, 16)); return r; });
            else {
                List<Item> films = new ArrayList<>(here.films.keySet());
                under.put(HERE, "In your home", false, () -> Rows.films(app, films, 232, 348, t -> { String p = here.films.get(t); return p == null || p.isEmpty() ? t.year > 0 ? "" + t.year : "" : p; }));
            }
            if (!here.awards.isEmpty() && cup.getChildCount() == 0) cup(here.awards, who.name);
            words(who);
            if (!hasFocus() || findFocus() == rested) post(this::focusFirst);
        });
        if (app.discover.on()) tv.calmly(() -> app.discover.life.person(who.name, in.kind, in.name, in.year), (p, why) -> {
            if (closed || p == null) return;
            told = p;
            if (who.pic == null && (here == null || here.pic == null) && !p.picture.isEmpty()) behind(p.picture, who.name);
            if (!p.awards.isEmpty()) cup(p.awards, who.name);
            words(who);
            known(p);
        });
    }

    /** The best of the awards in one line; a press shows all. */
    private void cup(List<Deep.Award> l, String who) {
        Deep.Award a = l.get(0);
        int more = l.size() - 1;
        boolean had = cup.hasFocus();
        cup.removeAllViews();
        android.widget.LinearLayout b = ui.button(a.name + (a.year > 0 ? " " + a.year : "") + (more > 0 ? ", and " + more + " more" : ""), R.drawable.ic_cup, 56, 0, () -> Rows.awards(app, l, who));
        cup.addView(b, ui.lp(-2, 56, 0, 0));
        menu(b);
        if (a.won) {
            android.widget.ImageView gold = (android.widget.ImageView) b.getChildAt(0);
            OnFocusChangeListener lit = b.getOnFocusChangeListener();
            b.setOnFocusChangeListener((v, on) -> { lit.onFocusChange(v, on); gold.setImageTintList(android.content.res.ColorStateList.valueOf(Loading.WARN)); });
            gold.setImageTintList(android.content.res.ColorStateList.valueOf(Loading.WARN));
        }
        if (had) b.requestFocus();
    }

    /** The line and the story, from the server first and then from the open places; and whom to thank for them. */
    private void words(Told.Role who) {
        if (told != null && !told.born.isEmpty()) {
            List<String> jobs = told.jobs.subList(0, Math.min(2, told.jobs.size()));
            String job = jobs.isEmpty() ? who.job : String.join(" and ", jobs);
            line.setText((job.isEmpty() ? "Born" : Ui.first(job) + job.substring(1) + ", born") + " " + told.born.substring(0, 4) + (told.bornIn.isEmpty() ? "" : " in " + told.bornIn) + (told.died.isEmpty() ? "" : ", died " + told.died.substring(0, 4)));
        } else if (here != null && !here.line.isEmpty()) line.setText(here.line);
        about.setText(here != null && !here.about.isEmpty() ? here.about : told != null ? told.about : "");
        List<String> from = new ArrayList<>(), credits = new ArrayList<>();
        if (here != null) { from.addAll(here.from); credits.addAll(here.credits); }
        if (told != null) { for (String f : told.from) Deep.add(from, f); if (!told.credit.isEmpty()) Deep.add(credits, "Portrait: " + told.credit); }
        if (!from.isEmpty() || !credits.isEmpty()) under.put(FROM, null, false, () -> Rows.from(app, from, credits));
    }

    private void known(Life.Person p) {
        List<Discover.Card> cards = new ArrayList<>();
        List<Life.Work> l = new ArrayList<>();
        Map<Life.Work, Item> own = new LinkedHashMap<>();
        for (Life.Work w : p.works) { Discover.Card c = new Discover.Card(); c.kind = w.kind; c.name = w.name; c.year = (short) w.year; cards.add(c); }
        tv.catalog.match(cards);
        // A child only sees what is here for a child.
        for (int i = 0; i < cards.size(); i++) { Item t = cards.get(i).item; if (t != null) own.put(p.works.get(i), t); if ((t != null || !tv.me().kids) && l.size() < 24) l.add(p.works.get(i)); }
        if (!l.isEmpty()) under.put(KNOWN, "Best known for", false, () -> Rows.works(app, l, own));
    }

    private Here look(Told.Role who, TvDb.Service of) throws IOException, JSONException {
        Here l = new Here();
        if (of != null && of.speaks() && !who.id.isEmpty()) try {
            TvDb.Service s = HomeFilms.as(of);
            JSONObject o = Jellyfin.item(s, who.id);
            l.about = Play.text(o, "Overview");
            for (String k : new String[]{"LectusFrom", "LectusCredits"}) { JSONArray a = o.optJSONArray(k); for (int i = 0; a != null && i < a.length(); i++) Deep.add(k.equals("LectusFrom") ? l.from : l.credits, a.optString(i)); }
            String born = Play.text(o, "PremiereDate"), died = Play.text(o, "EndDate");
            if (born.length() >= 4 && !born.startsWith("0")) l.line = (who.job.isEmpty() ? "Born " : who.job + ", born ") + born.substring(0, 4) + (o.optJSONArray("ProductionLocations") == null || o.optJSONArray("ProductionLocations").optString(0).isEmpty() ? "" : " in " + o.optJSONArray("ProductionLocations").optString(0)) + (died.length() >= 4 && !died.startsWith("0") ? ", died " + died.substring(0, 4) : "");
            l.awards = Told.awards(o);
            JSONObject tags = o.optJSONObject("ImageTags");
            if (tags != null && !tags.optString("Primary").isEmpty()) l.pic = Told.picture(s, who.id, "Primary", tags.optString("Primary"), 720);
            JSONArray a = Jellyfin.json(s, "/Items?userId=" + Jellyfin.me(s) + "&PersonIds=" + Http.enc(who.id) + "&Recursive=true&IncludeItemTypes=Movie,Series&SortBy=ProductionYear&SortOrder=Descending&Fields=People&EnableUserData=false&Limit=60").optJSONArray("Items");
            for (int i = 0; a != null && i < a.length(); i++) {
                String k = Jellyfin.key(s, a.getJSONObject(i)), part = "";
                Item t = k == null ? null : tv.catalog.head(tv.catalog.get(of.id + ":" + k));
                JSONArray p = a.getJSONObject(i).optJSONArray("People");
                for (int n = 0; p != null && n < p.length() && part.isEmpty(); n++) if (who.name.equals(Play.text(p.optJSONObject(n), "Name"))) { part = Play.text(p.optJSONObject(n), "Role"); if (part.isEmpty() && !"Actor".equals(Play.text(p.optJSONObject(n), "Type"))) part = Play.text(p.optJSONObject(n), "Type"); }
                if (t != null) l.films.put(t, part);
            }
        } catch (Http.Refused e) { Tv.log("nobody of that number", e); }
        // The other services only say names.
        for (Catalog.Hit h : tv.catalog.search(who.name, 1 << Item.MOVIE | 1 << Item.SERIES, 60).others) {
            Item t = tv.catalog.head(h.item);
            String said = t == null ? null : tv.db.more(t.id)[3];
            if (said != null && said.contains(who.name) && !l.films.containsKey(t)) l.films.put(t, "");
        }
        return l;
    }

    private View rested;
    @Override public void focusFirst() {
        View r = under.row(0);
        if (r.getVisibility() == VISIBLE && r.requestFocus()) return;
        rest();
        rested = findFocus();
        if (r.getVisibility() == VISIBLE) post(() -> { if (!closed && findFocus() == rested) r.requestFocus(); });
    }
}
