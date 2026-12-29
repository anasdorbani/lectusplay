package dev.couch.browser;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/**
 * The languages or regions of channels, for the chips above "On now" and for Live TV. regions.rs of the other app does the same.
 * What a channel is in: the mark before its name ("FR: ", "|IT|", a flag), then that of its category, both read by Titles;
 * when they say nothing, the words and letters here, first of the category, then of the channel.
 */
final class Regions {
    private static final Map<String, Integer> SPOKEN = new HashMap<>(), PLACES = new HashMap<>();
    private static void put(Map<String, Integer> to, String code, String words) { int l = Arrays.asList(Titles.SHORT).indexOf(code); for (String w : words.split(" ")) to.put(w, l); }
    static {
        // Languages by their name, in English, French and themselves; without accents.
        for (String s : new String[]{"EN english anglais anglaise", "FR french francais francaise francophone", "AR arabic arabe arab arabia", "ES spanish espanol espagnol castellano latino latinos",
                "DE german deutsch allemand", "IT italian italiano italien", "PT portuguese portugues portugais", "NL dutch nederlands neerlandais vlaams flemish", "TR turkish turkce turc",
                "PL polish polski polonais", "RU russian russe", "RO romanian romana roumain", "EL greek grec", "SV swedish svenska suedois", "NO norwegian norsk norvegien", "DA danish dansk danois",
                "FI finnish suomi finnois", "HI hindi", "FA persian farsi persan", "KU kurdish kurde kurdi", "SQ albanian shqip albanais", "SR serbian croatian bosnian srpski hrvatski serbe croate",
                "BG bulgarian bulgare", "HU hungarian magyar hongrois", "CS czech cesky tcheque", "HE hebrew hebreu", "ZH chinese mandarin cantonese chinois", "JA japanese japonais", "KO korean coreen",
                "UR urdu", "TA tamil", "PA punjabi", "BN bengali bangla", "VI vietnamese vietnamien", "TH thai"}) put(SPOKEN, s.substring(0, 2), s.substring(3));
        // Countries, by the language most of their channels speak.
        for (String s : new String[]{"EN england britain british scotland wales ireland usa america american canada australia angleterre irlande", "FR france quebec",
                "AR morocco maroc algeria algerie tunisia tunisie egypt egypte saudi emirates lebanon liban iraq irak syria syrie jordan jordanie palestine kuwait qatar oman yemen libya libye sudan maghreb",
                "ES spain espana espagne mexico mexique argentina colombia chile peru venezuela ecuador", "DE germany deutschland allemagne austria osterreich autriche", "IT italy italia italie",
                "PT portugal brazil brasil bresil", "NL netherlands nederland holland belgium belgie belgique", "TR turkey turkiye turquie", "PL poland polska pologne", "RU russia russie", "RO romania roumanie moldova",
                "EL greece grece hellas cyprus", "SV sweden sverige suede", "NO norway norge norvege", "DA denmark danmark danemark", "FI finland finlande", "HI india inde", "FA iran afghanistan", "KU kurdistan",
                "SQ albania shqiperia kosovo albanie", "SR serbia srbija croatia hrvatska bosnia yugoslavia", "BG bulgaria bulgarie", "HU hungary hongrie", "CS czechia slovakia", "HE israel", "ZH china chine taiwan",
                "JA japan japon", "KO korea coree", "UR pakistan", "BN bangladesh", "VI vietnam", "TH thailand thailande"}) put(PLACES, s.substring(0, 2), s.substring(3));
    }

    /** Letters that only one of the languages here is written in. */
    private static String letters(char c) {
        return c >= 0x600 && c <= 0x6ff ? "AR" : c >= 0x370 && c <= 0x3ff ? "EL" : c >= 0x590 && c <= 0x5ff ? "HE" : c >= 0x900 && c <= 0x97f ? "HI" : c >= 0x980 && c <= 0x9ff ? "BN" : c >= 0xa00 && c <= 0xa7f ? "PA"
                : c >= 0xb80 && c <= 0xbff ? "TA" : c >= 0xe00 && c <= 0xe7f ? "TH" : c >= 0x3040 && c <= 0x30ff ? "JA" : c >= 0x4e00 && c <= 0x9fff ? "ZH" : c >= 0xac00 && c <= 0xd7af ? "KO" : null;
    }

    private static int in(Map<String, Integer> m, String[] words) {
        for (String w : words) { Integer l = m.get(w); if (l == null && w.endsWith("s")) l = m.get(w.substring(0, w.length() - 1)); if (l != null) return l; }
        return 0;
    }

    /** The language the words of a name speak of; 0 when they don't. A language counts before a country: "France 24 Arabic" is Arabic. */
    static int told(String name) {
        if (name == null || name.isEmpty()) return 0;
        StringBuilder flag = new StringBuilder();                    // a flag is two letters
        for (int i = 0; i < name.length() && flag.length() < 2; i += Character.charCount(name.codePointAt(i))) { int c = name.codePointAt(i); if (c >= 0x1F1E6 && c <= 0x1F1FF) flag.append((char) ('A' + c - 0x1F1E6)); }
        Integer l = flag.length() == 2 ? Titles.CODES.get(flag.toString()) : null;
        if (l != null) return l;
        String[] words = Titles.plain(name).split("[^\\p{L}]+");
        int n = in(SPOKEN, words);
        if (n == 0) n = in(PLACES, words);
        if (n > 0) return n;
        String first = null;
        for (int i = 0; i < name.length(); i++) { String c = letters(name.charAt(i)); if ("JA".equals(c)) { first = c; break; } if (first == null) first = c; }      // kana among other signs is Japanese, not Chinese
        return first == null ? 0 : Arrays.asList(Titles.SHORT).indexOf(first);
    }

    /** All channels by language, the largest first, and never the ones for adults. Takes a moment with many channels, so not on the screen's thread. */
    static List<Groups.Sub> all(Catalog c) {
        List<Groups.Sub> had = c.regions;
        if (had != null) return had;
        int[] cats = new int[c.cats.size()];
        for (int i = 0; i < cats.length; i++) if (c.cats.get(i).kind == Item.LIVE) cats[i] = c.cats.get(i).lang > 0 ? c.cats.get(i).lang : told(c.cats.get(i).name);
        Groups.Sub[] by = new Groups.Sub[Titles.LANGS.length];
        for (Item t : c.channels) {
            if (t.adult) continue;
            int l = t.lang > 0 ? t.lang : t.cat >= 0 && t.cat < cats.length && cats[t.cat] > 0 ? cats[t.cat] : told(t.name);
            if (l <= 0 || l >= by.length || l == Titles.MANY) continue;
            if (by[l] == null) by[l] = new Groups.Sub(Titles.LANGS[l]);
            by[l].items.add(t);
        }
        List<Groups.Sub> l = new ArrayList<>();
        for (Groups.Sub s : by) if (s != null) l.add(s);
        Collections.sort(l, (a, b) -> b.items.size() - a.items.size());
        return c.regions = l;
    }

    /** As they are shown: this person's own languages first. None when there are not at least two. */
    static List<Groups.Sub> of(Tv tv) {
        List<Groups.Sub> all = tv.catalog.regions;
        if (all == null || all.size() < 2) return Collections.emptyList();
        List<Groups.Sub> l = new ArrayList<>();
        for (int own : new int[]{tv.spoken(), Titles.spoken(java.util.Locale.getDefault().getLanguage())}) for (Groups.Sub s : all) if (own > 0 && s.name.equals(Titles.LANGS[own]) && !l.contains(s)) l.add(s);
        for (Groups.Sub s : all) if (!l.contains(s)) l.add(s);
        return l;
    }

    /** What this person chose last in one place ("home" or "live"): a language that is there, or "" for all. */
    static String chosen(Tv tv, String where) { String s = tv.set("region:" + where + ":" + tv.who(), ""); for (Groups.Sub x : of(tv)) if (x.name.equals(s)) return s; return ""; }
    static void choose(Tv tv, String where, String name) { tv.keep("region:" + where + ":" + tv.who(), name); }
}
