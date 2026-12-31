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

/** Somebody of a film or show: who they are, and what they are in here. */
@SuppressLint("ViewConstructor")
final class LifeScreen extends Page {
    private final Under under;
    private final TextView line, about;
    private final Bones bones;

    /** What is known of them and their films here, each with their part in it. */
    private static final class Life { String line = "", about = "", pic; final Map<Item, String> films = new LinkedHashMap<>(); }

    LifeScreen(MainActivity app, Told.Role who, TvDb.Service of, String here) {
        super(app, here);
        backdrop(false);
        under = new Under(this, 580, 1);
        android.widget.LinearLayout h = ui.column();
        h.addView(ui.title(who.name, who.name.length() > 24 ? 60 : 92), ui.lp(-1, -2, 0, 0));
        line = ui.text(who.job.isEmpty() ? "" : who.job, 28, 600, Ui.TEXT);
        h.addView(line, ui.lp(-1, 38, 0, 12));
        about = ui.text("", 28, 500, Ui.SOFT);
        about.setMaxLines(4);
        about.setEllipsize(android.text.TextUtils.TruncateAt.END);
        about.setLineSpacing(0, 1.25f);
        h.addView(about, ui.lp(-1, -2, 0, 14));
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
            if (l == null || l.films.isEmpty()) { under.put(0, "Nothing with " + who.name + " here", false, () -> { TextView t = ui.pill("Back", 60, 26, Ui.GLASS, Ui.TEXT, app::onBackPressed); android.widget.LinearLayout r = ui.line(); r.addView(t, ui.lp(-2, 60, Ui.LEFT, 16)); return r; }); focusFirst(); return; }
            if (!l.line.isEmpty()) line.setText(l.line);
            about.setText(l.about);
            if (l.pic != null) behind(l.pic, who.name);
            List<Item> films = new ArrayList<>(l.films.keySet());
            under.put(0, "In your home", false, () -> Rows.films(app, films, 232, 348, t -> { String p = l.films.get(t); return p == null || p.isEmpty() ? t.year > 0 ? "" + t.year : "" : p; }));
            if (!hasFocus() || findFocus() == rested) post(this::focusFirst);
        });
    }

    private Life look(Told.Role who, TvDb.Service of) throws IOException, JSONException {
        Life l = new Life();
        if (of != null && of.speaks() && !who.id.isEmpty()) try {
            TvDb.Service s = HomeFilms.as(of);
            JSONObject o = Jellyfin.item(s, who.id);
            l.about = Play.text(o, "Overview");
            String born = Play.text(o, "PremiereDate"), died = Play.text(o, "EndDate");
            if (born.length() >= 4 && !born.startsWith("0")) l.line = who.job + ", born " + born.substring(0, 4) + (died.length() >= 4 && !died.startsWith("0") ? ", died " + died.substring(0, 4) : "");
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
