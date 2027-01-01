package dev.couch.browser;

import android.annotation.SuppressLint;

import java.util.ArrayList;
import java.util.List;

/** All albums (`find` null), all artists (empty), or what somebody searched for. */
@SuppressLint("ViewConstructor")
@androidx.media3.common.util.UnstableApi
final class MusicList extends ShelfPage {
    MusicList(MainActivity app, String name, String find) {
        super(app, null, find == null || find.isEmpty() ? name : "\u201c" + find + "\u201d");
        ask(() -> {
            Yours y = tv.yours;
            Covers c = new Covers(app);
            int w = MusicScreen.COVER;
            if (find == null) c.grid("", MusicScreen.tiles(app, y.items("MusicAlbum", "sortBy", "SortName", "limit", "2000")), w, w);
            else if (find.isEmpty()) c.grid("", MusicScreen.tiles(app, y.things("/Artists/AlbumArtists", "sortBy", "SortName", "limit", "2000")), w, w);
            else {
                List<Yours.Thing> a = y.things("/Artists", "searchTerm", find, "limit", "20"), b = y.items("MusicAlbum", "searchTerm", find, "limit", "40"), s = y.items("Audio", "searchTerm", find, "limit", "60");
                if (!a.isEmpty()) c.rows.add(new Covers.Row("Artists", "", MusicScreen.tiles(app, a), w, w, true));
                if (!b.isEmpty()) c.rows.add(new Covers.Row("Albums", "", MusicScreen.tiles(app, b), w, w, true));
                if (!s.isEmpty()) c.grid("Songs", MusicScreen.tiles(app, s), w, w);
            }
            return new ArrayList<>(c.rows);
        }, "Nothing found");
    }
}
