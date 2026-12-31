package dev.couch.browser;

import java.util.HashMap;
import java.util.Locale;
import java.util.Map;

/** The age a title is for, from what a service writes: "PG-13", "TV-MA", "FSK 16", "12+", "GB-15". */
final class Ages {
    private Ages() { }
    private static final Map<String, Integer> KNOWN = new HashMap<>();
    static {
        String[] l = {"0 G TV-G TV-Y U ATP AL TP TOUSPUBLICS L ALL E APTA", "7 PG TV-PG TV-Y7 TV-Y7-FV GP", "12 PG-13 TV-14 12A M/12", "16 R M MA15+ R16", "18 NC-17 TV-MA X XXX R18 R18+ R21 NC17 ADULT"};
        for (String s : l) { String[] p = s.split(" "); for (int i = 1; i < p.length; i++) KNOWN.put(p[i], Integer.parseInt(p[0])); }
    }

    /** Null when nothing is known. A number between two steps counts as it is. */
    static Integer of(String s) {
        if (s == null) return null;
        String t = s.trim().toUpperCase(Locale.ROOT);
        if (t.isEmpty() || t.matches("NR|UR|N/A|NOT RATED|UNRATED|NULL|NONE")) return null;
        Integer n = KNOWN.get(t.replace(" ", ""));
        if (n == null && t.matches("[A-Z]{2}[-/: ].+")) n = KNOWN.get(t.substring(3).trim());       // with the country in front
        if (n != null) return n;
        java.util.regex.Matcher m = java.util.regex.Pattern.compile("(?:^|[^0-9])(\\d{1,2})(?:[^0-9]|$)").matcher(t);
        return m.find() && Integer.parseInt(m.group(1)) <= 21 ? Integer.valueOf(Math.min(18, Integer.parseInt(m.group(1)))) : null;
    }

    /** The same as LectusPlay Home counts it (apps/core/src/limits.rs): "PG-13" is 13 there. So nothing of its library is in the lists here that it would refuse. */
    static Integer home(String s) {
        if (s == null) return null;
        String up = s.trim().toUpperCase(Locale.ROOT), m = up;
        java.util.regex.Matcher d = java.util.regex.Pattern.compile("[0-9]+").matcher(up);
        if (d.find() && d.group().length() < 10) return Math.min(18, Integer.parseInt(d.group()));
        boolean tv = up.startsWith("TV-");
        if (tv) m = up.substring(3); else if (up.matches("(?!NC)..[-:/].+")) m = up.substring(3);
        while (m.startsWith("TV-")) m = m.substring(3);
        switch (m) {
            case "G": case "Y": case "U": case "AL": case "L": case "TP": case "T": case "ALL": case "A": case "E": case "TOUS PUBLICS": return 0;
            case "PG": case "GP": return 7;
            case "M": return tv ? null : Integer.valueOf(16);
            case "R": return 16;
            case "MA": case "X": case "XXX": return 18;
            default: return null;
        }
    }
}
