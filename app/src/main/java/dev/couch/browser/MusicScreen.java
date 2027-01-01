package dev.couch.browser;

import android.annotation.SuppressLint;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/** Music of LectusPlay Home: what was heard last, playlists, artists and albums. */
@SuppressLint("ViewConstructor")
@androidx.media3.common.util.UnstableApi
final class MusicScreen extends ShelfPage implements Music.Heard {
    static final int COVER = 250;
    private android.view.View playing;

    MusicScreen(MainActivity app) {
        super(app, "music", "Music");
        tool("Search", R.drawable.ic_search, () -> app.ask("Search your music", "Artist, album or song", "", s -> { if (!s.trim().isEmpty()) app.go(new MusicList(app, "Search", s.trim())); }));
        tv.music.hear(this, true);
        music();
        load();
    }
    @Override public void music() {
        if (tv.music.active() == (playing != null)) return;
        if (playing != null) { if (playing.hasFocus()) word(); head.removeView(playing); playing = null; } else playing = tool("Now playing", R.drawable.ic_headphones, () -> app.go(new NowScreen(app)));
    }
    @Override public void closed() { super.closed(); tv.music.hear(this, false); }
    @Override public void again() { load(); }

    private void load() { ask(this::rows, "No music here yet. Add a folder with music to LectusPlay Home."); }

    private List<Covers.Row> rows() throws Exception {
        Yours y = tv.yours;
        List<Yours.Thing> fresh = y.items("MusicAlbum", "sortBy", "DateCreated", "sortOrder", "Descending", "limit", "20"), lists = y.lists(),
            artists = y.things("/Artists/AlbumArtists", "limit", "40", "sortBy", "SortName"), loved = y.items("Audio", "filters", "IsFavorite", "limit", "1"),
            heard = y.items("Audio", "filters", "IsPlayed", "sortBy", "PlayCount,DatePlayed", "sortOrder", "Descending", "limit", "3"), genres = y.things("/MusicGenres", "limit", "30");
        List<Covers.Row> l = new ArrayList<>();
        Map<String, Yours.Thing> by = new LinkedHashMap<>();
        for (Yours.Thing t : fresh) by.put(t.id, t);
        for (Yours.Thing t : lists) by.put(t.id, t);
        List<Covers.Tile> last = new ArrayList<>(), own = new ArrayList<>();
        StringBuilder missing = new StringBuilder();
        String[] had = tv.set("heardlast:" + tv.who(), "").split(",");
        for (String id : had) if (!id.isEmpty() && !by.containsKey(id)) missing.append(missing.length() > 0 ? "," : "").append(id);
        if (missing.length() > 0) for (Yours.Thing t : y.items("MusicAlbum", "ids", missing.toString())) by.put(t.id, t);
        for (String id : had) if (by.containsKey(id)) last.add(tile(app, by.get(id)));
        if (!loved.isEmpty()) own.add(tile(app, Yours.own("Loved", "Favourites")));
        if (heard.size() == 3) own.add(tile(app, Yours.own("Heard", "Heard most")));
        for (Yours.Thing t : lists) own.add(tile(app, t));
        if (!last.isEmpty()) l.add(new Covers.Row("Continue", "", last, COVER, COVER, true));
        if (!own.isEmpty()) l.add(new Covers.Row("Playlists", "", own, COVER, COVER, true));
        if (!fresh.isEmpty()) l.add(new Covers.Row("New albums", "", all(tiles(app, fresh), "All albums", "MusicAlbum"), COVER, COVER, true));
        if (!artists.isEmpty()) l.add(new Covers.Row("Artists", "", all(tiles(app, artists), "All artists", "MusicArtist"), COVER, COVER, true));
        if (!genres.isEmpty()) l.add(new Covers.Row("Genres", "", tiles(app, genres), COVER, 120, false));
        return l;
    }
    private List<Covers.Tile> all(List<Covers.Tile> l, String name, String type) { l.add(new Covers.Tile(name, "", null, () -> app.go(new MusicList(app, name, type.equals("MusicAlbum") ? null : "")))); return l; }

    static List<Covers.Tile> tiles(MainActivity app, List<Yours.Thing> l) { List<Covers.Tile> r = new ArrayList<>(); for (Yours.Thing t : l) r.add(tile(app, t)); return r; }
    static Covers.Tile tile(MainActivity app, Yours.Thing t) {
        String sub = t.type.equals("MusicAlbum") || t.song() ? t.maker() : t.type.equals("Playlist") && t.o.optInt("ChildCount") > 0 ? Yours.count(t.o.optInt("ChildCount"), "song") : "";
        Runnable open = t.song() ? () -> app.tv.music.play(java.util.Collections.singletonList(t), 0, t.name) : () -> app.go(new AlbumScreen(app, t));
        return new Covers.Tile(t.name, sub, t.picture(360), open).more(() -> options(app, t)).of(t);
    }

    /** What can be done with a song, an album, an artist or a playlist. */
    static void options(MainActivity app, Yours.Thing t) {
        Tv tv = app.tv;
        List<SidePanel.Item> l = new ArrayList<>();
        l.add(new SidePanel.Item("Play", R.drawable.ic_play, null, () -> with(app, t, x -> tv.music.play(x, 0, t.name))));
        if (!t.song()) l.add(new SidePanel.Item("Shuffle", R.drawable.ic_dice, null, () -> with(app, t, x -> tv.music.mix(x, t.name))));
        if (tv.music.active() && tv.music.book == null) {
            l.add(new SidePanel.Item("Play next", R.drawable.ic_next, null, () -> with(app, t, x -> { tv.music.after(x, false); app.say("Plays next", R.drawable.ic_ok, 2000); })));
            l.add(new SidePanel.Item("Add to the queue", R.drawable.ic_list, null, () -> with(app, t, x -> { tv.music.after(x, true); app.say("Added", R.drawable.ic_ok, 2000); })));
        }
        boolean own = t.type.equals("Loved") || t.type.equals("Heard") || t.type.equals("MusicGenre");
        if (!own && !t.type.equals("Playlist")) {
            l.add(new SidePanel.Item(t.loved ? "Remove from favourites" : "Add to favourites", t.loved ? R.drawable.ic_heart_full : R.drawable.ic_heart, null, () -> { tv.yours.love(t, !t.loved); app.say(t.loved ? "Added to favourites" : "Removed", t.loved ? R.drawable.ic_heart_full : R.drawable.ic_heart, 2000); }));
            l.add(new SidePanel.Item("Add to a playlist", R.drawable.ic_save, null, () -> lists(app, t)));
            l.add(new SidePanel.Item("Play songs like this", R.drawable.ic_layers, null, () -> tv.atOnce(() -> tv.yours.things("/Items/" + t.id + "/InstantMix", "limit", "100"), (x, why) -> { if (x == null || x.isEmpty()) app.say("Nothing like it here", R.drawable.ic_off, 3000); else tv.music.play(x, 0, "Like " + t.name); })));
        }
        if (t.song() && !t.text("AlbumId").isEmpty() && !(app.screen() instanceof AlbumScreen)) l.add(new SidePanel.Item("Open the album", R.drawable.ic_open, null, () -> open(app, t.text("AlbumId"))));
        if (!t.type.equals("MusicArtist")) for (org.json.JSONObject m : t.makers()) { if (l.size() < 9) l.add(new SidePanel.Item(m.optString("Name"), R.drawable.ic_user, null, () -> open(app, m.optString("Id")))); }
        if (t.type.equals("Playlist")) {
            l.add(new SidePanel.Item("Rename", R.drawable.ic_pencil, null, () -> app.ask("New name", t.name, t.name, s -> { if (!s.trim().isEmpty()) change(app, "POST", "/Playlists/" + t.id, "{\"Name\":" + org.json.JSONObject.quote(s.trim()) + "}"); })));
            l.add(new SidePanel.Item("Delete", R.drawable.ic_trash, null, () -> {
                List<SidePanel.Item> q = new ArrayList<>();
                q.add(new SidePanel.Item("Keep it", R.drawable.ic_remove, null, () -> { }));
                q.add(new SidePanel.Item("Delete the playlist", R.drawable.ic_trash, null, () -> change(app, "DELETE", "/Items/" + t.id, null)));
                app.openPanel("Delete " + t.name + "?", "The songs stay.", q);
            }));
        }
        app.openPanel(t.name, t.maker(), l);
    }
    private static void change(MainActivity app, String method, String path, String body) {
        app.tv.ask(() -> app.tv.yours.tell(method, path, body == null ? null : new org.json.JSONObject(body)), (o, why) -> {
            if (why != null) { app.say(Home.says(why), R.drawable.ic_alert, 4000); return; }
            if (app.screen() instanceof AlbumScreen) app.pop(); else if (app.screen() instanceof Screen) ((Screen) app.screen()).again();
        });
    }
    static void open(MainActivity app, String id) { app.tv.atOnce(() -> app.tv.yours.one(id), (t, why) -> { if (t == null) app.say(Home.says(why), R.drawable.ic_alert, 4000); else app.go(new AlbumScreen(app, t)); }); }

    interface Songs { void on(List<Yours.Thing> l); }
    static void with(MainActivity app, Yours.Thing t, Songs then) {
        if (t.song()) { then.on(java.util.Collections.singletonList(t)); return; }
        remember(app.tv, t);
        app.tv.atOnce(() -> app.tv.yours.songs(t), (l, why) -> { if (l == null) app.say(Home.says(why), R.drawable.ic_alert, 4000); else if (l.isEmpty()) app.say("There are no songs in it", R.drawable.ic_off, 3000); else then.on(l); });
    }
    /** For "Continue": albums and playlists, the last one first. */
    static void remember(Tv tv, Yours.Thing t) {
        if (!t.type.equals("MusicAlbum") && !t.type.equals("Playlist")) return;
        StringBuilder b = new StringBuilder(t.id);
        int n = 1;
        for (String s : tv.set("heardlast:" + tv.who(), "").split(",")) if (!s.isEmpty() && !s.equals(t.id) && n++ < 12) b.append(",").append(s);
        tv.keep("heardlast:" + tv.who(), b.toString());
    }

    private static void lists(MainActivity app, Yours.Thing t) {
        app.tv.atOnce(app.tv.yours::lists, (all, why) -> {
            if (all == null) { app.say(Home.says(why), R.drawable.ic_alert, 4000); return; }
            List<SidePanel.Item> l = new ArrayList<>();
            for (Yours.Thing p : all) l.add(new SidePanel.Item(p.name, R.drawable.ic_music, null, () -> with(app, t, x -> add(app, p.id, p.name, x))));
            l.add(new SidePanel.Item("New playlist", R.drawable.ic_plus, null, () -> app.ask("Name of the playlist", "Sunday morning", "", s -> { if (!s.trim().isEmpty()) with(app, t, x -> add(app, null, s.trim(), x)); })));
            app.openPanel("Add to a playlist", t.name, l);
        });
    }
    private static void add(MainActivity app, String list, String name, List<Yours.Thing> songs) {
        app.tv.ask(() -> {
            String id = list;
            if (id == null) id = app.tv.yours.tell("POST", "/Playlists", new org.json.JSONObject().put("Name", name).put("Ids", new org.json.JSONArray())).optString("Id");
            for (int i = 0; i < songs.size(); i += 50) { StringBuilder b = new StringBuilder(); for (Yours.Thing s : songs.subList(i, Math.min(songs.size(), i + 50))) b.append(b.length() > 0 ? "," : "").append(s.id); app.tv.yours.tell("POST", "/Playlists/" + id + "/Items", new org.json.JSONObject(), "ids", b.toString()); }
            return true;
        }, (ok, why) -> app.say(why != null ? Home.says(why) : "Added to " + name, why != null ? R.drawable.ic_alert : R.drawable.ic_ok, 3000));
    }
}
