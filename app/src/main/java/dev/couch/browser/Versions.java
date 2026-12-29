package dev.couch.browser;

import java.util.ArrayList;
import java.util.List;

/** The versions of a title as one list: a long one stands in groups, each under its language. */
final class Versions {
    interface Pick { void on(Item v, String name); }
    interface Note { String of(Item v); }
    private static final int SHORT = 5;

    private Versions() { }

    /** l: the viewer's own language comes first, as Play.versions gives it. note: a word at the end of a row, or null. */
    static List<SidePanel.Item> rows(Tv tv, List<Item> l, Item now, Note note, Pick p) {
        List<String> names = tv.catalog.labels(l);
        boolean groups = false;
        if (l.size() > SHORT) for (Item v : l) if (v.lang != l.get(0).lang) groups = true;
        List<SidePanel.Item> out = new ArrayList<>();
        List<Integer> done = new ArrayList<>();
        for (Item head : l) {
            if (groups && done.contains((int) head.lang)) continue;
            done.add((int) head.lang);
            String lang = head.lang > 0 && head.lang < Titles.LANGS.length ? Titles.LANGS[head.lang] : "";
            if (groups) out.add(SidePanel.Item.head(lang.isEmpty() ? "Unknown language" : lang));
            for (int i = 0; i < l.size(); i++) {
                final Item v = l.get(i);
                if (groups && v.lang != head.lang) continue;
                final String name = names.get(i);
                out.add(SidePanel.Item.check(groups ? rest(name, lang.isEmpty() ? "Unknown language" : lang) : name, note == null ? null : note.of(v), v == now, () -> p.on(v, name)));
            }
            if (!groups) break;
        }
        return out;
    }

    /** "French with subtitles, Full HD" under French is "With subtitles, Full HD". */
    static String rest(String name, String lang) {
        if (!name.startsWith(lang)) return name;
        String s = name.substring(lang.length()).replaceFirst("^[,\\s]+", "");
        return s.isEmpty() ? "Standard" : s.substring(0, 1).toUpperCase(java.util.Locale.ROOT) + s.substring(1);
    }
}
