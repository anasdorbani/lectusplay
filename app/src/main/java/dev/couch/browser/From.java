package dev.couch.browser;

import java.util.ArrayList;
import java.util.List;
import java.util.regex.Pattern;

/** The streaming services a list files its titles under: "✪ original disney+", "hbo-max", "amazon prime vod" and a mark such as "NF" in a name all say one of these. */
final class From {
    final String name;
    /** The colour of its tile. The name stands on it in our own letters, never a logo: those belong to the services. */
    final int tone;
    private final Pattern says;
    private From(String name, int tone, String says) { this.name = name; this.tone = 0xFF000000 | tone; this.says = Pattern.compile(says, Pattern.CASE_INSENSITIVE | Pattern.UNICODE_CASE); }

    /** The best known ones come first, in this order; at most 63. */
    static final From[] ALL = {
            new From("Netflix", 0xB80710, "netflix|\u0646\u062a\u0641\u0644\u0643\u0633"),
            new From("HBO Max", 0x2A1A6E, "\\bhbo\\b|^(?:original )?max$"),
            new From("Disney+", 0x0B2A6B, "disney|\u062f\u064a\u0632\u0646\u064a"),
            new From("Prime Video", 0x0A6CA8, "amazon|\\bprime\\b"),
            new From("Apple TV+", 0x2C2C31, "\\bapp(?:le|el)\\b"),
            new From("Paramount+", 0x0A4FC4, "paramount(?! pictures)"),
            new From("Hulu", 0x0C7A4A, "\\bhulu\\b"),
            new From("Peacock", 0x26262B, "\\bpeacock\\b"),
            new From("Discovery+", 0x1B3FA8, "\\bdiscovery ?(?:\\+|plus)"),
            new From("SkyShowtime", 0x4B1E8F, "\\bsky ?showtime\\b"),
            new From("Sky", 0x0B3F8F, "\\bsky\\b(?! ?(?:showtime|sports?))"),
            new From("Starz", 0x17383F, "\\bstarz"),
            new From("Showtime", 0x8F0F12, "(?<!sky ?)\\bshowtime\\b"),
            new From("Crunchyroll", 0xC2540A, "crunchyroll"),
            new From("Canal+", 0x1C1C20, "\\bcanal ?\\+|\\bmy ?canal\\b"),
            new From("TF1+", 0x16308A, "\\b(?:my ?)?tf1\\b"),
            new From("Viaplay", 0x7A1238, "\\bviaplay\\b"),
            new From("Movistar+", 0x0A5E86, "\\bmovistar\\b"),
            new From("Atresplayer", 0xA8360C, "\\batres ?player\\b"),
            new From("Mediaset", 0x173A7A, "\\bmediaset\\b"),
            new From("RaiPlay", 0x10406E, "\\brai(?:play)?\\b"),
            new From("ZDF", 0xA8480A, "\\bzdf\\b"),
            new From("ARD", 0x0F2F66, "\\bard\\b"),
            new From("Joyn", 0x4A1C8A, "\\bjoyn\\b"),
            new From("Videoland", 0x9C1530, "\\bvideoland\\b"),
            new From("NPO", 0xA84E0A, "\\bnpo\\b"),
            new From("Globoplay", 0xA3122A, "\\bgloboplay\\b"),
            new From("Kinopoisk", 0xB24708, "\\bkinopoisk\\b"),
            new From("tabii", 0x0E6E5C, "\\btabii\\b"),
            new From("BluTV", 0x0F5C9C, "\\bblu ?tv\\b"),
            new From("Exxen", 0x7A6A08, "\\bexxen\\b"),
            new From("GA\u0130N", 0x8A1450, "^gain$"),
            new From("TV+", 0x135E9A, "^tv\\+$"),
            new From("Shahid", 0x0C6B5E, "\\bshahid\\b|\u0634\u0627\u0647\u062f"),
            new From("TOD", 0x4A1A78, "\\btod\\b|\u062a\u0648\u062f"),
            new From("OSN+", 0x5C1A6E, "\\bosn\\b"),
            new From("DStv", 0x0C5A9E, "\\bdstv\\b"),
            new From("Showmax", 0x7A1660, "\\bshowmax\\b"),
            new From("BritBox", 0x123A6E, "\\bbritbox\\b"),
            new From("BET+", 0x33333A, "\\bbet\\b"),
            new From("Crave", 0x0A5F96, "\\bcrave\\b"),
            new From("Lionsgate+", 0x3A2A10, "\\blionsgate ?\\+"),
            new From("TV4 Play", 0x9C1A20, "\\btv4\\b"),
            new From("TV 2 Play", 0x6E1A8A, "\\btv ?2\\b"),
            new From("Ruutu", 0x0F6E66, "\\bruutu\\b"),
            new From("Strim", 0x3C2A8C, "\\bstrim\\b"),
            new From("VG+", 0x9C1414, "^vg\\+$"),
            new From("Telia Play", 0x5A1A8A, "\\btelia\\b"),
            new From("Voyo", 0x1A4A9C, "\\bvoyo\\b"),
            new From("StarDustTV", 0x5C1A5C, "\\bstardust ?tv\\b"),
            new From("DramaBite", 0x8A2440, "\\bdramabite\\b"),
            new From("NetShort", 0x7A1A2A, "\\bnetshort\\b"),
    };

    /** Changes with the list above, so that what was worked out with an older one is not used. */
    static int version() { int h = 1; for (From f : ALL) h = h * 31 + f.name.hashCode() * 7 + f.says.pattern().hashCode(); return h; }

    /** Which one a category's or a mark's words mean, or -1. "hbo hulu apple tv" is three at once, so it says nothing about a title. */
    static int in(String words) {
        if (words == null || words.isEmpty()) return -1;
        String s = words.replaceAll("[\u0640\u272a\u2605]", "").replace('-', ' ').replace('_', ' ').replaceAll("\\s+", " ").trim();
        int one = -1;
        for (int i = 0; i < ALL.length; i++) if (ALL[i].says.matcher(s).find()) { if (one >= 0) return -1; one = i; }
        return one;
    }

    /** One service in a list, with how much is there and what to show for it. */
    static final class Shown { final int which, count; final List<Item> top; Shown(int which, int count, List<Item> top) { this.which = which; this.count = count; this.top = top; } From from() { return ALL[which]; } }

    /** What the best known ones have, then the others, the largest first. A handful of titles is not worth a tile. */
    static List<Shown> of(Catalog c, List<Item> all, List<Item> popular) {
        int[] n = new int[ALL.length];
        for (Item t : all) if (!t.adult) for (long m = c.from(t); m != 0; m &= m - 1) n[Long.numberOfTrailingZeros(m)]++;
        List<Shown> l = new ArrayList<>();
        for (int i = 0; i < n.length; i++) {
            if (n[i] < 5) continue;
            List<Item> top = new ArrayList<>();
            for (Item t : popular) if (top.size() < 3 && !t.adult && (c.from(t) >> i & 1) == 1) top.add(t);
            l.add(new Shown(i, n[i], top));
        }
        final int known = 14;
        java.util.Collections.sort(l, (a, b) -> a.which < known || b.which < known ? a.which - b.which : b.count - a.count);
        return l;
    }
}
