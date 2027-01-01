package dev.couch.browser;

import android.annotation.SuppressLint;

import java.util.ArrayList;
import java.util.List;

/** Photos of LectusPlay Home by their days, the newest first, or those of one folder. */
@SuppressLint("ViewConstructor")
@androidx.media3.common.util.UnstableApi
final class PhotosScreen extends ShelfPage {
    private static final int WIDE = 1920 - Ui.LEFT - 90, HIGH = 320, STEP = 200;
    private final Yours.Thing album;
    final List<Yours.Thing> all = new ArrayList<>();
    private int year, asked;
    private boolean loved, over, busy;
    private String day = "";

    PhotosScreen(MainActivity app, Yours.Thing album) {
        super(app, album == null ? "photos" : null, album == null ? "Photos" : album.name);
        this.album = album;
        tool("Slideshow", R.drawable.ic_play, () -> { if (!all.isEmpty()) app.go(new PhotoScreen(app, this, 0, true)); });
        if (album == null) tool("Which ones", R.drawable.ic_filter, this::which);
        covers.end = this::more;
        load();
    }

    private void load() {
        all.clear(); over = busy = false; day = ""; asked = 0;
        covers.rows.clear();
        ask(() -> {
            List<Covers.Row> l = new ArrayList<>();
            if (year == 0 && !loved) {
                List<Yours.Thing> a = new ArrayList<>();
                for (Yours.Thing t : album == null ? tv.yours.items("PhotoAlbum", "lectusKind", "photos", "fields", "RecursiveItemCount", "sortBy", "PremiereDate,DateCreated", "sortOrder", "Descending", "limit", "40")
                    : tv.yours.things("/Items", "includeItemTypes", "PhotoAlbum", "lectusKind", "photos", "fields", "RecursiveItemCount", "parentId", album.id, "sortBy", "SortName", "limit", "300")) if (count(t) > 0) a.add(t);
                List<Covers.Tile> t = new ArrayList<>();
                for (Yours.Thing x : a) t.add(new Covers.Tile(x.name, Yours.count(count(x), "photo"), x.picture(360), () -> app.go(new PhotosScreen(app, x))));
                if (!t.isEmpty()) l.add(new Covers.Row("Albums", "", t, 300, 200, true));
            }
            l.addAll(lay(next()));
            return l;
        }, "No photos here yet. Add a folder with photos to LectusPlay Home.");
    }
    private static int count(Yours.Thing t) { return t.o.has("RecursiveItemCount") ? t.o.optInt("RecursiveItemCount") : t.o.optInt("ChildCount"); }

    private List<Yours.Thing> next() throws Exception {
        List<String> q = new ArrayList<>(java.util.Arrays.asList("includeItemTypes", "Photo,Video", "lectusKind", "photos", "recursive", "" + (album == null), "sortBy", "PremiereDate,SortName", "sortOrder", "Descending,Ascending", "startIndex", "" + asked, "limit", "" + STEP));
        if (album != null) { q.add("parentId"); q.add(album.id); }
        if (year > 0) { q.add("years"); q.add("" + year); }
        if (loved) { q.add("isFavorite"); q.add("true"); }
        List<Yours.Thing> l = tv.yours.things("/Items", q.toArray(new String[0]));
        asked += l.size();
        over = l.size() < STEP;
        return l;
    }
    private void more() {
        if (over || busy || closed || asked == 0) return;
        busy = true;
        tv.calmly(() -> lay(next()), (l, why) -> {
            busy = false;
            if (closed || l == null) return;
            int had = covers.rows.size();
            covers.rows.addAll(l);
            covers.notifyItemRangeInserted(had, l.size());
        });
    }

    /** Rows as wide as the page, each photo whole. */
    private List<Covers.Row> lay(List<Yours.Thing> l) {
        List<Covers.Row> rows = new ArrayList<>();
        for (int i = 0; i < l.size(); ) {
            int to = i;
            String d = l.get(i).day();
            while (to < l.size() && l.get(to).day().equals(d)) to++;
            for (int a = i; a < to; ) {
                float sum = 0;
                int b = a;
                while (b < to && (b == a || sum * HIGH + 24 * (b - a) < WIDE)) sum += l.get(b++).shape();
                float room = WIDE - 24 * (b - a - 1), h = Math.min(HIGH, room / sum);
                if (b == to && sum * HIGH < room) h = HIGH;
                List<Covers.Tile> t = new ArrayList<>();
                for (int k = a; k < b; k++) { Yours.Thing p = l.get(k); final int n = all.size(); all.add(p); t.add(new Covers.Tile(p.video() ? "Video" : Yours.date(p.day()), "", p.picture(400), () -> app.go(new PhotoScreen(app, this, n, false))).wide(Math.max(80, Math.round(p.shape() * h)))); }
                rows.add(new Covers.Row(a == i && !d.equals(day) ? Yours.date(d) : "", a == i && album == null ? l.get(a).text("Album") : "", t, 0, Math.round(h), false));
                a = b;
            }
            day = d;
            i = to;
        }
        return rows;
    }

    private void which() {
        tv.atOnce(() -> { List<Integer> y = new ArrayList<>(); org.json.JSONArray a = tv.yours.ask("/Items/Filters", "includeItemTypes", "Photo").optJSONArray("Years"); for (int i = 0; a != null && i < a.length(); i++) if (a.optInt(i) > 0) y.add(a.optInt(i)); java.util.Collections.sort(y, java.util.Collections.reverseOrder()); return y; }, (y, why) -> {
            List<SidePanel.Item> l = new ArrayList<>();
            l.add(SidePanel.Item.check("All of them", null, year == 0 && !loved, () -> pick(0, false)));
            l.add(SidePanel.Item.check("Favourites", null, loved, () -> pick(0, true)));
            if (y != null) for (int n : y) l.add(SidePanel.Item.check("" + n, null, n == year, () -> pick(n, false)));
            app.openPanel("Which photos", null, l);
        });
    }
    private void pick(int y, boolean l) { year = y; loved = l; load(); }
}
