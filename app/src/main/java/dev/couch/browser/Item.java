package dev.couch.browser;

/** A channel, a movie or a show. Kept small: a service can have a hundred thousand of them. */
final class Item {
    static final byte LIVE = 0, MOVIE = 1, SERIES = 2;
    int id, added, genres, num;
    /** A number for the plain name, or 0 when not worked out yet. */
    int hash;
    /** The place of its title in the lists. */
    int at;
    short service, year, cat;
    byte kind, lang, quality, archive, season;
    /** Titles.HDR and the other marks. */
    short extra;
    boolean adult;
    /** It came without a picture. Only known while the lists are put together. */
    boolean bare;
    /** A guide that was chosen by hand, and the minutes that the guide is moved: more is later. See Lineup. */
    boolean chosen;
    short moved;
    /** Decibels louder than it comes, and how many minutes after the guide its earlier programmes begin. */
    byte gain, past;
    float rating;
    String xid, name, epg, tag;
    /** The same title again in another quality or language. */
    Item next;

    /** Alone, without its other versions. */
    Item copy() {
        Item t = new Item();
        t.id = id; t.added = added; t.genres = genres; t.num = num; t.hash = hash; t.at = at; t.service = service; t.year = year; t.cat = cat; t.kind = kind; t.lang = lang; t.quality = quality;
        t.archive = archive; t.season = season; t.extra = extra; t.adult = adult; t.bare = bare; t.rating = rating; t.xid = xid; t.name = name; t.epg = epg; t.tag = tag;
        return t;
    }

    String key() { return service + ":" + kind + ":" + xid; }

    boolean is(Item o) { return o != null && o.kind == kind && o.service == service && o.xid.equals(xid); }

    boolean contains(Item o) { for (Item i = this; i != null; i = i.next) if (i.is(o)) return true; return false; }

    /** What is inside, in a few letters: "4K", then "EN  FR  IT  +2". */
    String[] marks() {
        int best = 0, n = 0;
        java.util.LinkedHashSet<String> l = new java.util.LinkedHashSet<>();
        for (Item v = this; v != null; v = v.next) { best = Math.max(best, v.quality); if (v.lang > 0 && v.lang < Titles.SHORT.length) l.add(Titles.SHORT[v.lang]); }
        StringBuilder b = new StringBuilder();
        for (String s : l) if (n++ < 3) b.append(b.length() > 0 ? "  " : "").append(s);
        if (n > 3) b.append("  +").append(n - 3);
        return new String[]{best > 1 ? Titles.quality(best) : "", b.toString()};
    }

    String quality() { return Titles.quality(quality); }
}
