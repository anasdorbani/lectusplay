package dev.couch.browser;

import android.annotation.SuppressLint;

import java.util.ArrayList;
import java.util.List;

/** Books and audiobooks of LectusPlay Home. */
@SuppressLint("ViewConstructor")
@androidx.media3.common.util.UnstableApi
final class BooksScreen extends ShelfPage {
    static final String BOTH = "Book,AudioBook";
    private static final String[] KIND = {"lectusKind", "books,audiobooks", "fields", "People"};

    BooksScreen(MainActivity app) {
        super(app, "books", "Books");
        tool("Search", R.drawable.ic_search, () -> app.ask("Search your books", "Title or writer", "", s -> { if (!s.trim().isEmpty()) find(s.trim()); }));
        load();
    }
    private void load() {
        ask(() -> {
            List<Covers.Row> l = new ArrayList<>();
            List<Yours.Thing> on = things("filters", "IsResumable", "sortBy", "DatePlayed", "sortOrder", "Descending", "limit", "20"), fresh = things("sortBy", "DateCreated", "sortOrder", "Descending", "limit", "16"), all = things("sortBy", "SortName", "limit", "2000");
            if (!on.isEmpty()) l.add(new Covers.Row("Continue", "", tiles(app, on), 200, 300, true));
            if (all.size() > 12) l.add(new Covers.Row("New", "", tiles(app, fresh), 200, 300, true));
            Covers c = new Covers(app);
            c.grid("All books", tiles(app, all), 200, 300);
            l.addAll(c.rows);
            return l;
        }, "No books here yet. Add a folder with books to LectusPlay Home.");
    }
    private void find(String s) { ask(() -> { Covers c = new Covers(app); c.grid("\u201c" + s + "\u201d", tiles(app, things("searchTerm", s, "limit", "100")), 200, 300); return new ArrayList<>(c.rows); }, "Nothing found"); }
    private List<Yours.Thing> things(String... q) throws Exception { String[] a = java.util.Arrays.copyOf(KIND, KIND.length + q.length); System.arraycopy(q, 0, a, KIND.length, q.length); return tv.yours.items(BOTH, a); }
    static List<Covers.Tile> tiles(MainActivity app, List<Yours.Thing> l) { List<Covers.Tile> r = new ArrayList<>(); for (Yours.Thing t : l) r.add(new Covers.Tile(t.name, t.maker(), t.picture(480), () -> app.go(new BookScreen(app, t))).part(t.part())); return r; }
    @Override public void again() { load(); }
}
