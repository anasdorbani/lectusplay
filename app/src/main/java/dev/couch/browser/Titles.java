package dev.couch.browser;

import java.text.Normalizer;
import java.util.Arrays;
import java.util.HashMap;
import java.util.HashSet;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** Reads the messy names TV services use: language, quality and year come out, a clean title stays. */
final class Titles {
    static final String[] GENRES = {"News", "Sports", "Kids", "Family", "Music", "Documentaries", "Movies", "Action", "Comedy", "Drama", "Horror",
            "Thriller", "Crime", "Sci-fi", "Romance", "Western", "War and history", "Animation", "Faith", "Reality", "Classics", "General"};
    static final int NEWS = 1, SPORTS = 2, KIDS = 4, FAMILY = 8, MUSIC = 16, DOCS = 32, MOVIES = 64;
    private static final String[] WORDS = {
            "news|info|actualit|nachricht|notici|haber|اخبار|أخبار",
            "sport|football|soccer|nba|nfl|nhl|ufc|boxing|tennis|cricket|golf|racing|futbol|deporte|رياض",
            "kid|child|cartoon|enfant|jeunesse|infantil|kinder|cocuk|toon|اطفال|أطفال",
            "family|famil",
            "music|musique|musik|concert|radio|اغاني|موسيق",
            "document|docu|nature|discovery|وثائق",
            "movie|cinema|film|cine|pelicula|kino|افلام|أفلام",
            "action|adventure|aventur|martial|superhero",
            "comed|humour|humor|komod|sitcom",
            "drama|drame",
            "horror|horreur|terror",
            "thriller|suspense|mystery|mystere|misterio",
            "crime|criminal|policier|krimi|gangster|noir",
            "sci-fi|science fiction|science-fiction|sci fi|scifi|fantasy|fantastique",
            "romance|romantic|love|amour",
            "western",
            "war|histor|guerre|guerra",
            "animat|anime",
            "relig|islam|christian|church|faith|quran|gospel|قرآن|دين",
            "reality|tele-realit|talk show",
            "classic|silent|retro|vintage",
            "general|entertain|variety"};
    private static final Pattern[] GENRE = new Pattern[WORDS.length];
    static {
        // At the start of a word, so "award" is not a war film and "kinder" is not "kind".
        for (int i = 0; i < WORDS.length; i++) GENRE[i] = Pattern.compile("(?<![\\p{L}])(?:" + WORDS[i] + ")");
    }

    static final String[] LANGS = {"", "English", "French", "Arabic", "Spanish", "German", "Italian", "Portuguese", "Dutch", "Turkish", "Polish", "Russian",
            "Romanian", "Greek", "Swedish", "Norwegian", "Danish", "Finnish", "Hindi", "Persian", "Kurdish", "Albanian", "Serbian and Croatian", "Bulgarian",
            "Hungarian", "Czech", "Hebrew", "Chinese", "Japanese", "Korean", "Urdu", "Tamil", "Punjabi", "Bengali", "Vietnamese", "Thai", "Many languages"};
    /** The same languages in two letters, for small marks and for the settings. */
    static final String[] SHORT = {"", "EN", "FR", "AR", "ES", "DE", "IT", "PT", "NL", "TR", "PL", "RU", "RO", "EL", "SV", "NO", "DA", "FI", "HI", "FA", "KU", "SQ", "SR", "BG", "HU", "CS", "HE", "ZH", "JA", "KO", "UR", "TA", "PA", "BN", "VI", "TH", "MULTI"};
    static final int MANY = 36;
    static final Map<String, Integer> CODES = new HashMap<>();
    private static void codes(int lang, String... c) { for (String s : c) CODES.put(s, lang); }
    static {
        codes(1, "EN", "ENG", "UK", "US", "USA", "GB", "AU", "NZ", "IE", "CA", "ENGLISH"); codes(2, "FR", "FRA", "FRE", "QC", "FRENCH", "FRANCE");
        codes(3, "AR", "ARA", "ARABIC", "MA", "DZ", "TN", "EG", "SA", "AE", "LB", "IQ", "SY", "MBC", "BEIN", "OSN"); codes(4, "ES", "ESP", "SPA", "MX", "LATINO", "LAT", "SPANISH", "SPAIN");
        codes(5, "DE", "GER", "DEU", "AT", "CH", "GERMAN", "GERMANY"); codes(6, "IT", "ITA", "ITALIAN", "ITALY"); codes(7, "PT", "POR", "BR", "PORTUGAL", "BRAZIL"); codes(8, "NL", "BE", "DUTCH");
        codes(9, "TR", "TUR", "TURKISH", "TURKEY"); codes(10, "PL", "POL", "POLISH", "POLAND"); codes(11, "RU", "RUS", "RUSSIAN"); codes(12, "RO", "ROM", "ROMANIA"); codes(13, "GR", "EL", "GRE", "GREEK", "GREECE");
        codes(14, "SE", "SW", "SWE", "SV", "SWEDISH", "SWEDEN"); codes(15, "NO", "NOR", "NORWAY"); codes(16, "DK", "DA", "DAN", "DENMARK"); codes(17, "FI", "FIN", "FINLAND"); codes(18, "IN", "HI", "HIN", "HINDI", "INDIA");
        codes(19, "FA", "IR", "PER", "PERSIAN", "IRAN"); codes(20, "KU", "KURD", "KURDISH"); codes(21, "AL", "ALB", "SQ", "ALBANIA"); codes(22, "EXYU", "EX-YU", "RS", "HR", "BA", "SRB", "CRO"); codes(23, "BG", "BUL", "BULGARIA");
        codes(24, "HU", "HUN", "HUNGARY"); codes(25, "CZ", "CS", "SK", "CZECH"); codes(26, "HE", "IL", "ISRAEL"); codes(27, "CN", "ZH", "TW", "HK", "CHINA"); codes(28, "JP", "JA", "JAPAN"); codes(29, "KR", "KO", "KOREA", "KOREAN");
        codes(30, "PK", "UR", "URDU", "PAKISTAN"); codes(31, "TA", "TAMIL"); codes(32, "PA", "PUNJABI"); codes(33, "BD", "BN", "BANGLA", "BENGALI"); codes(34, "VN", "VI", "VIETNAM"); codes(35, "TH", "THAI"); codes(36, "MULTI", "MULTISUB", "VOSTFR+EN");
    }

    private static final Pattern PREFIX = Pattern.compile("^\\s*[|\\[(\\u2503\\u2502\\u25b6]*\\s*(?:(?:4K|UHD|FHD|HD|VIP|24/7)\\s*[-|:]\\s*)?([A-Za-z]{2,3}(?:-[A-Za-z]{2,3})?|[A-Z]{4,8})\\s*(?:[|\\])\\u2503\\u2502:\\u25b6\\u2022]+\\s*[-|:]*|\\s-+|-+\\s|[-_]\\s)\\s*(?=\\S)");
    /** These stand for a language, but are a name as well. */
    private static final Pattern OWNER = Pattern.compile("^\\W*(BEIN|MBC|OSN)\\s*[-|:]");
    private static final Pattern QUALITY = Pattern.compile("(?i)[\\[(|]?\\s*(?<![\\p{L}\\d])(8K|4K|UHD|2160p?|FHD|1080[pi]?|HD|720p?|SD|480p?|576p?|HEVC|H\\.?26[45]|X26[45]|HDR10?\\+?|DV|DOLBY VISION|50\\s?FPS|60\\s?FPS|RAW|VIP|MULTI[- ]?(?:SUBS?|AUDIO)?|DUAL|VOSTFR|VOST|VF|TRUEFRENCH|WEB-?DL|BLU-?RAY|BACKUP|LQ|HQ)(?![\\p{L}\\d])\\s*[\\])|]?");
    static final Pattern EPISODE = Pattern.compile("(?i)^(.*?)[\\s\\-_.|]*(?:S\\s?(\\d{1,2})\\s*[\\s.\\-_]?E\\s?(\\d{1,4})|(?<!\\d)(\\d{1,2})x(\\d{1,3})(?!\\d))\\b[\\s\\-_.:|]*(.*)$");

    static final class Name {
        String title;
        int lang, year;
        /** 4 = 4K, 3 = full HD, 2 = HD, 1 = standard, 0 = not said. */
        int quality;
        /** HDR and the other marks below, and which season it is when only one is inside. */
        int extra, season;
        /** Where it is from or which cut it is, such as "Netflix". */
        String tag;
        private boolean weak;
    }

    /** In front of a name with a line or a dash behind them; they say nothing the app could use. */
    private static final Set<String> DUMB = new HashSet<>(Arrays.asList("AF", "SC", "AP"));

    static Name read(String raw, boolean channel) { return channel ? channel(raw) : title(raw, false); }

    /** One name nobody could foresee must not cost the whole list. */
    static Name safe(String raw, byte kind) {
        try { return kind == Item.LIVE ? channel(raw) : title(raw, kind == Item.SERIES); }
        catch (RuntimeException e) { Tv.log("name", e); Name n = new Name(); n.title = raw.trim(); return n; }
    }

    private static Name channel(String raw) {
        Name n = new Name();
        String s = raw == null ? "" : small(raw).trim();
        Matcher m = PREFIX.matcher(s);
        if (m.find()) {
            Integer l = CODES.get(m.group(1).toUpperCase(Locale.ROOT));
            if (l != null) { n.lang = l; s = s.substring(m.end()); }
        }
        StringBuffer b = new StringBuffer();
        m = QUALITY.matcher(s);
        while (m.find()) {
            String q = m.group(1).toUpperCase(Locale.ROOT);
            if (m.start() == 0 && m.end() == s.length()) { m.appendReplacement(b, Matcher.quoteReplacement(m.group())); continue; }
            int v = q.startsWith("8K") || q.startsWith("4K") || q.equals("UHD") || q.startsWith("2160") ? 4 : q.equals("FHD") || q.startsWith("1080") ? 3
                    : q.equals("HD") || q.startsWith("720") ? 2 : q.equals("SD") || q.startsWith("480") || q.startsWith("576") || q.equals("LQ") ? 1 : 0;
            n.quality = Math.max(n.quality, v);
            if (q.startsWith("V") && !q.equals("VIP")) n.lang = 2;
            m.appendReplacement(b, " ");
        }
        m.appendTail(b);
        s = b.toString();
        s = s.replaceAll("[\\[(]\\s*[\\])]", " ").replaceAll("\\s{2,}", " ").replaceAll("^[\\s\\-|:_.*#=]+|[\\s\\-|:_*#=]+$", "");
        n.title = s.isEmpty() ? (raw == null ? "" : raw.trim()) : s;
        if (raw != null && (m = OWNER.matcher(raw)).find() && !n.title.startsWith(m.group(1))) n.title = m.group(1) + " " + n.title;
        return n;
    }

    // ---------------------------------------------------------------- names of movies and shows

    static final int HDR = 1, DOLBY = 2, HEVC = 4, THREE_D = 8, CAM = 16, SUBS = 32, DUB = 64, US = 128, UK = 256, AU = 512, ALSO = 1024, GUESS = 2048, EDITION = 4096;
    private static Set<String> set(String s) { return new HashSet<>(Arrays.asList(s.split(" "))); }
    /** Said about the file and never part of a title, however they are written. */
    private static final Set<String> CLEAR = set("8K 4K UHD 4320P 2160P 2160 FHD 1080P 1080I 1080 HD 720P 720 576P 480P 360P HEVC H265 X265 H264 X264 AVC AV1 10BIT 8BIT HDR HDR10 HDR10+ HLG DV WEBDL WEBRIP BLURAY BRRIP BDRIP DVDRIP HDTV HDRIP REMUX "
            + "HDCAM HDTS CAMRIP TELESYNC MULTISUB MULTISUBS MULTIAUDIO MULTILANG DUALAUDIO VOSTFR VOST VOSTEN SUBFRENCH STFR TRUEFRENCH VF VFF VFQ VFI VF2 3D HSBS SBS HOU 50FPS 60FPS ATMOS DTS AAC AC3 EAC3 DDP DDP5 DD5");
    /** Words that can also be a title: they count in brackets, or in capitals next to the title. */
    private static final Set<String> VAGUE = set("MULTI DUAL SUB SUBS SUBBED SUBTITLED SUBTITLES DUB DUBBED WEB CAM TS SD RAW VIP HQ LQ VO OV OMU BACKUP LATINO");
    private static final Set<String> WEAK = set("US USA UK GB AU NZ IE CA BE CH AT IN MX BR MA DZ TN EG SA AE LB IQ SY MBC BEIN OSN QC"), LAST = set("FR EN ENG FRA DE GER ES ESP ITA TR NL AR PL PT RU LAT"), SURE = set("FR EN ENG FRA ESP ITA MULTI");
    private static final Map<String, String> FROM = new HashMap<>();
    private static void from(String name, String... c) { for (String s : c) FROM.put(s, name); }
    static {
        from("Netflix", "NF", "NETFLIX", "NFLX"); from("Disney+", "D+", "DSNP", "DISNEY", "DISNEY+"); from("TOD", "TOD"); from("DStv", "DSTV", "DST"); from("Prime Video", "AZ", "AMZ", "AMZN", "AMAZON", "PRIME", "APV", "PV"); from("Max", "MAX", "HMAX", "HBO", "HBOMAX"); from("Hulu", "HULU");
        from("Apple TV+", "ATV", "ATV+", "ATVP", "APPLE", "A+", "APPLETV", "APPLETV+"); from("Paramount+", "PMTP", "P+", "PARAMOUNT", "PARAMOUNT+"); from("Peacock", "PCOK", "PEACOCK"); from("Shahid", "SHAHID"); from("OSN", "OSN", "OSN+");
        from("Starz", "STARZ", "STARZPLAY"); from("Showtime", "SHO", "SHOWTIME"); from("Crunchyroll", "CRUNCHYROLL"); from("Sky", "SKY"); from("Canal+", "CANAL", "CANAL+", "C+"); from("Discovery+", "DISCOVERY", "DISCOVERY+"); from("Viaplay", "VIAPLAY"); from("iPlayer", "IPLAYER");
    }
    private static final Pattern FIRST = Pattern.compile("^(4KL?|UHD|uhd|hd|DB)\\s+(?=[\\p{L}\\d(\"'\u00a1\u00bf#].)");
    private static final Pattern HEAD = Pattern.compile("^[\\s|\\[(]*([\\p{L}\\d+][\\p{L}\\d+/&., \\-]{0,17}?)\\s*(?:([|\\])]+)[\\s\\-|:]*|:\\s*|\\s[-\u2013]+\\s*|-+\\s+)(?=\\S)"),
            TAIL = Pattern.compile("^(.*\\S)\\s*[\\[({|]\\s*([^\\[\\](){}|]{1,40}?)[\\s\\])}|]*$"), DASH = Pattern.compile("^(.*\\S)\\s+[-\u2013]\\s+(\\S.{0,24})$"), BETWEEN = Pattern.compile("[\\s/&,|\\-]+"),
            SPAN = Pattern.compile("^((?:19|20)\\d\\d)(?:\\s*[-\u2013/]\\s*(?:(?:19|20)\\d\\d)?)?$"), INSIDE = Pattern.compile("[\\[(]\\s*((?:19|20)\\d\\d)(?:\\s*[-\u2013]\\s*(?:(?:19|20)\\d\\d)?)?\\s*[\\])]"),
            RELEASE = Pattern.compile("^(.*\\S)[\\s\\[(]+((?:19|20)\\d\\d)[\\])\\s]+([^\\s\\[\\](){}|][^\\[\\](){}|]*)$"), AFTER = Pattern.compile("\\S.*(?<!\\d)(?:19|20)\\d\\d(?!\\d)\\W*$"),
            SEASON = Pattern.compile("(?i)^(.*\\S)[\\s\\-|,(\\[:]+(?:S|Season|Saison|Staffel|Temporada|Stagione|Sezon|\u0627\u0644\u0645\u0648\u0633\u0645)\\s?(\\d{1,2})(\\s?-\\s?S?\\d{1,2})?[)\\]]?$"),
            CUT = Pattern.compile("(?i)(?:the )?(?:extended|director.?s|uncut|unrated|remastered|theatrical|imax|open matte|restored|colou?ri[sz]ed)(?: (?:cut|edition|version))?"), ID = Pattern.compile("(?i)(?:(?:tmdb|imdb|tvdb)(?:id)?[-=: ]*)?(?:tt)?\\d{5,}"),
            ARABIC = Pattern.compile("[\\u0600-\\u06ff\\u0750-\\u077f\\ufb50-\\ufdff\\ufe70-\\ufefc]+"), HIDDEN = Pattern.compile("[\\u200b-\\u200f\\u202a-\\u202e\\u2060-\\u2069\\ufeff]"),
            TWO = Pattern.compile("(?i)(?<![\\p{L}\\d])(?:(dolby[ .]?vision)|(dolby[ .]?atmos)|(blu[- .]ray)|(web[- .]?dl)|(web[- .]rip)|h[ .]?(26[45])|(multi|dual)[- .]?(subs?|audio|lang(?:ues?|uages?)?)|(\\d\\d)\\s(fps)|(ex)-(yu)|(apple|canal|hbo) (tv\\+?|\\+|max)|(prime|amazon) (?:prime|video)|(ultra[ -]?hd)|(full[ -]?hd))(?![\\p{L}\\d])"),
            STUCK = Pattern.compile("(?i)(?<=[\\p{L}\\d)\\]])-(?=(?:4K|UHD|FHD|HD|HEVC|\\d{3,4}p)(?![\\p{L}\\d]))");

    /** Takes a movie's or a show's name apart: the title, and everything the service wrote around it. */
    static Name title(String raw, boolean show) {
        Name n = new Name();
        String s = raw == null ? "" : tidy(raw);
        if (s.isEmpty()) { n.title = ""; return n; }
        s = STUCK.matcher(two(s)).replaceAll(" ");
        for (int i = 0; i < 4; i++) {
            Matcher m = HEAD.matcher(s);
            if (!m.find() || ENDS.containsKey(upper(s.substring(m.end())))) break;      // "De Spa -NL", "Fi -fr"
            boolean strong = m.group(2) != null;
            if (!all(n, m.group(1), strong || m.start(1) > 0 && s.charAt(0) != ' ')) {
                if (!strong || m.group(2).indexOf('|') < 0 || !m.group(1).matches("[A-Z0-9+]{2,6}")) break;
                if (n.tag == null) n.tag = m.group(1);                // "XYZ| Title": some mark of the service's own
            }
            s = s.substring(m.end());
        }
        Matcher f = FIRST.matcher(s);                                 // "4K Detroit"
        if (f.find()) { if (f.group(1).equals("DB")) n.extra |= DUB; else n.quality = Math.max(n.quality, f.group(1).equals("hd") ? 2 : 4); s = s.substring(f.end()); }
        s = dots(s);
        s = latin(n, s);
        Matcher m = RELEASE.matcher(s);
        if (m.find() && CLEAR.contains(upper(word(m.group(3))))) {      // "Title 2021 1080p WEB-DL x264-SOMEONE"
            n.year = Integer.parseInt(m.group(2));
            rest(n, m.group(3));
            s = m.group(1);
        }
        s = ends(s);
        for (int i = 0; i < 14; i++) {
            String t = less(n, s, show);
            if (t == null || ends(t).isEmpty()) break;
            s = ends(t);
        }
        if (n.year == 0) {
            m = INSIDE.matcher(s);
            int from = -1, to = -1;
            while (m.find()) if (m.start() > 0) { from = m.start(); to = m.end(); n.year = Integer.parseInt(m.group(1)); }
            if (from > 0) s = s.substring(0, from) + " " + s.substring(to);
        }
        s = dots(ends(close(s)));
        n.title = s.isEmpty() ? raw.trim() : s;
        return n;
    }

    /** The first word, or "" when there are only signs. */
    private static String word(String s) { for (String w : s.split("[\\s\\])\\-|]+")) if (!w.isEmpty()) return w; return ""; }

    /** Marks some services glue to the end of every name ("Loki_fr", "Slow Horses-it", "Barry MX"), and what they say: a language, "+" for subtitles, "*" for dubbed, or where it is from. */
    private static final Map<String, String> ENDS = new HashMap<>();
    private static void end(String... c) { for (String x : c) { int i = x.indexOf('='); ENDS.put(x.substring(0, i), x.substring(i + 1)); } }
    static {
        end("SUB=+", "MSUB=+", "ESUB=+", "VOST=+", "DUB=*", "ENG=EN", "EN=EN", "FR=FR", "TR=TR", "NL=NL", "QB=FR", "ESP=ES", "ES=ES", "IT=IT", "DE=DE", "PL=PL", "IND=HI", "IN=HI", "SE=SV", "NO=NO", "FN=FI", "ALB=SQ", "EX=RS", "IR=FA", "MULTI=MULTI", "ARA=AR",
                "AS=", "AF=", "SC=", "AM=", "AP=", "NF=Netflix", "MX=Max", "AMZ=Prime Video", "VP=Viaplay", "KP=Kinopoisk", "JN=Joyn", "TB=tabii", "ATSP=Atresplayer", "PIXAR=", "CAM=CAM", "TS=CAM");
    }
    /** After a hyphen, in small letters: "drive-in" and "as-is" stay whole. After a space, in small letters: nothing that could be a word. In capitals after a space: these are never a word, so the title before them may be in capitals as well. */
    private static final Set<String> SMALL = set("it fr eng esp sub de dub vost multi nl pl tr msub esub ara"), LAST_SMALL = set("esub fr dub eng"), NEVER = set("NF MX AMZ VP KP JN TB ATSP ESUB MSUB ALB FN QB");
    private static final Pattern GLUED = Pattern.compile("^(.*[\\p{L}\\p{N}\\p{M}!?.)\\]'$\u2019\"%*+\u2026])(\\s*_\\s*|\\s*-+|\\s+)(\\p{L}{2,5})$");

    private static String glued(Name n, String s) {
        Matcher m = GLUED.matcher(s);
        if (!m.find()) return null;
        String before = m.group(1), by = m.group(2), w = m.group(3), u = upper(w), what = ENDS.get(u);
        if (what == null || before.length() < 2) return null;
        boolean line = by.indexOf('_') >= 0, dash = by.indexOf('-') >= 0, caps = w.equals(u), loud = before.equals(upper(before)) && !before.equals(before.toLowerCase(Locale.ROOT));
        if (!line && !(caps ? !loud || NEVER.contains(u) : dash ? SMALL.contains(w) : LAST_SMALL.contains(w))) return null;
        if (what.equals("+")) { n.extra |= SUBS; if (u.equals("VOST") && n.lang == 0) say(n, 2); }
        else if (what.equals("*")) n.extra |= DUB;
        else if (what.equals("CAM")) n.extra |= CAM;
        else if (what.length() == 2 || what.equals("MULTI")) { if (n.lang == 0 || n.weak) say(n, CODES.get(what)); }
        else if (!what.isEmpty() && n.tag == null) n.tag = what;
        return before;
    }

    /** One thing less at the end, or null when only the title is left. */
    private static String less(Name n, String s, boolean show) {
        Matcher m;
        if (show && (m = SEASON.matcher(s)).find()) { if (m.group(3) == null) n.season = Integer.parseInt(m.group(2)); return m.group(1); }
        m = TAIL.matcher(s);
        if (m.find()) {
            String in = m.group(2);
            if (year(n, in, true) || ID.matcher(in).matches()) return m.group(1);
            if (CUT.matcher(in).matches()) { n.tag = in.substring(0, 1).toUpperCase(Locale.ROOT) + in.substring(1).toLowerCase(Locale.ROOT); return m.group(1); }
            if (all(n, in, true)) { String u = upper(in); n.extra |= u.equals("US") || u.equals("USA") ? US : u.equals("UK") || u.equals("GB") ? UK : u.equals("AU") ? AU : 0; return m.group(1); }
            if (!s.endsWith(in)) return null;
        }
        m = DASH.matcher(s);
        if (m.find() && (year(n, m.group(2), true) || all(n, m.group(2), false))) return m.group(1);
        String cut = glued(n, s);
        if (cut != null) return cut;
        int i = s.lastIndexOf(' ');
        if (i < 1) return null;
        String w = s.substring(i + 1), before = s.substring(0, i);
        if (w.length() == 4 && SPAN.matcher(w).matches()) return !before.matches("(?i).*(?:^|\\s)(?:of|in|since|space:)") && year(n, w, false) ? before : null;
        String u = upper(w);
        boolean known = CLEAR.contains(u) || ARABIC.matcher(w).matches() || AFTER.matcher(before).matches() && (VAGUE.contains(u) || LAST.contains(u))
                || w.equals(u) && (SURE.contains(u) || (VAGUE.contains(u) || LAST.contains(u)) && !before.equals(upper(before)));
        return known && all(n, w, true) ? before : null;
    }

    private static boolean year(Name n, String s, boolean sure) {
        Matcher m = SPAN.matcher(s);
        if (!m.find()) return false;
        int y = Integer.parseInt(m.group(1));
        if (y > 2035 || n.year > 0 && !sure && Math.abs(n.year - y) > 1) return false;      // "Blade Runner 2049 (2017)"
        if (n.year == 0) n.year = y;
        return true;
    }

    /** True when all of these words are marks and none is part of a title; only then they are noted. */
    private static boolean all(Name n, String s, boolean strong) {
        Name t = new Name();
        t.lang = n.lang; t.weak = n.weak; t.extra = n.extra; t.quality = n.quality; t.tag = n.tag;
        int first = 0;
        boolean firstWeak = false, many = false;
        for (String w : BETWEEN.split(s.trim())) {
            if (w.isEmpty()) continue;
            t.lang = 0;
            if (!token(t, w, strong)) return false;
            if (t.lang == 0) continue;
            if (first == 0 || firstWeak && !t.weak) { first = t.lang; firstWeak = t.weak; } else if (!t.weak && first != t.lang) many = true;
        }
        if (many) { first = MANY; firstWeak = false; }
        if (first == MANY && n.lang > 0 && n.lang != MANY) n.extra |= ALSO;
        else if (first > 0 && (n.lang == 0 || n.weak && !firstWeak)) { n.lang = first; n.weak = firstWeak; }
        n.extra |= t.extra; n.quality = t.quality; n.tag = t.tag;
        return true;
    }

    /** Notes one mark. "It" and "Us" are only languages in capitals. */
    private static boolean token(Name n, String w, boolean strong) {
        String u = upper(w);
        boolean caps = w.equals(u);
        if (ARABIC.matcher(w).matches()) {
            if (!w.startsWith("\u0645\u062a\u0631\u062c\u0645") && !w.startsWith("\u0645\u062f\u0628\u0644\u062c")) return false;
            n.extra |= w.startsWith("\u0645\u062a") ? SUBS : DUB; n.lang = 3; n.weak = false;
            return true;
        }
        if (CLEAR.contains(u) || VAGUE.contains(u) && (caps || strong)) {
            int q = u.startsWith("8K") || u.startsWith("4K") || u.equals("UHD") || u.startsWith("2160") || u.startsWith("4320") ? 4 : u.equals("FHD") || u.startsWith("1080") ? 3 : u.equals("HD") || u.startsWith("720") ? 2
                    : u.equals("SD") || u.startsWith("480") || u.startsWith("576") || u.startsWith("360") || u.equals("LQ") ? 1 : 0;
            n.quality = Math.max(n.quality, q);
            if (u.startsWith("HDR") && !u.equals("HDRIP") || u.equals("HLG")) n.extra |= HDR;
            else if (u.equals("DV")) n.extra |= DOLBY;
            else if (u.equals("HEVC") || u.endsWith("265")) n.extra |= HEVC;
            else if (u.equals("3D") || u.equals("HSBS") || u.equals("SBS") || u.equals("HOU")) n.extra |= THREE_D;
            else if (u.contains("CAM") || u.equals("TS") || u.equals("HDTS") || u.equals("TELESYNC")) n.extra |= CAM;
            else if (u.startsWith("VOST") || u.equals("SUBFRENCH") || u.equals("STFR")) { n.extra |= SUBS; say(n, u.equals("VOSTEN") ? 1 : 2); }
            else if (u.equals("TRUEFRENCH") || u.startsWith("VF")) say(n, 2);
            else if (u.startsWith("SUB") || u.startsWith("MULTISUB") || u.equals("VO") || u.equals("OMU")) n.extra |= SUBS;
            else if (u.startsWith("DUB")) n.extra |= DUB;
            else if (u.equals("LATINO")) say(n, 4);
            else if (u.startsWith("MULTI") || u.startsWith("DUAL")) { if (n.lang == 0) say(n, MANY); else n.extra |= ALSO; }
            return true;
        }
        if (FROM.containsKey(u) && (caps || strong)) { if (n.tag == null) n.tag = FROM.get(u); if (u.equals("OSN")) { n.lang = 3; n.weak = true; } return true; }
        Integer l = CODES.get(u);
        if (l == null && caps && DUMB.contains(u)) return true;
        if (l == null || w.length() < 4 && !caps && w.matches("It|Us|No|Be|In|He|Ma|At|Da|El|Al|Pa|Ta|Ro|Sa|Se|Per|Dan|Pol|Rom")) return u.matches("TV\\+?|\\+|VIDEO") && n.tag != null;
        n.lang = l; n.weak = WEAK.contains(u);
        return true;
    }
    private static void say(Name n, int lang) { n.lang = lang; n.weak = false; }

    /** Marks out of the end of a file's name; the unknown ones do not matter there. */
    private static void rest(Name n, String s) {
        for (String w : s.split("[\\s\\[\\](){}|/&,\\-]+")) if (!w.isEmpty()) { String u = upper(w); if (CLEAR.contains(u) || VAGUE.contains(u) || FROM.containsKey(u) && w.equals(u) || u.length() > 3 && CODES.containsKey(u) || LAST.contains(u) && w.equals(u)) all(n, w, true); }
    }

    private static String upper(String s) { return s.toUpperCase(Locale.ROOT); }
    private static boolean loose(char c) { return c <= ' ' || "-\u2013|:_*#=,".indexOf(c) >= 0; }
    private static String ends(String s) {
        int a = 0, b = s.length();
        while (a < b && loose(s.charAt(a))) a++;
        while (b > a && loose(s.charAt(b - 1))) b--;
        return s.substring(a, b);
    }
    private static final Pattern HOLLOW = Pattern.compile("[\\[(]\\s*[\\])]"), WIDE = Pattern.compile("\\s{2,}");
    private static String close(String s) { return WIDE.matcher(s.indexOf('(') < 0 && s.indexOf('[') < 0 ? s : HOLLOW.matcher(s).replaceAll(" ")).replaceAll(" "); }

    private static String tidy(String raw) {
        String s = raw;
        boolean odd = false;
        for (int i = 0; i < s.length() && !odd; i++) odd = s.charAt(i) > 127;
        if (odd) {
            s = HIDDEN.matcher(small(s)).replaceAll("").replace('\u00a0', ' ').replaceAll("[\u2503\u2502\u2758\uff5c]", "|").replaceAll("(?<=^|\\s)[\u25b6\u25ba\u25cf\u2022\u2605\u2606\u272a](?:\ufe0f)?|[\u25b6\u25ba\u25cf\u2022\u2605\u2606\u272a](?=\\s|$)", "|");
            StringBuilder b = new StringBuilder();                    // a flag is two letters
            boolean flag = false;
            for (int i = 0, c; i < s.length(); i += Character.charCount(c)) {
                c = s.codePointAt(i);
                if (c >= 0x1f1e6 && c <= 0x1f1ff) { b.append((char) ('A' + c - 0x1f1e6)); if (flag) b.append("| "); flag = !flag; } else b.appendCodePoint(c);
            }
            s = b.toString();
        }
        if (s.indexOf('&') >= 0) s = s.replace("&amp;", "&").replace("&#39;", "'").replace("&#039;", "'").replace("&quot;", "\"");
        return s.trim();
    }

    /** Marks written as two words become one. */
    private static String two(String s) {
        Matcher m = TWO.matcher(s);
        if (!m.find()) return s;
        StringBuffer b = new StringBuffer();
        do {
            String to = m.group(1) != null ? "DV" : m.group(2) != null ? "ATMOS" : m.group(3) != null ? "BLURAY" : m.group(4) != null ? "WEBDL" : m.group(5) != null ? "WEBRIP" : m.group(6) != null ? "H" + m.group(6)
                    : m.group(7) != null ? m.group(7).toUpperCase(Locale.ROOT) + (m.group(8).toLowerCase(Locale.ROOT).startsWith("sub") ? "SUB" : "AUDIO") : m.group(9) != null ? m.group(9) + "FPS" : m.group(11) != null ? "EXYU" : m.group(16) != null ? "4K" : m.group(17) != null ? "FHD"
                    : m.start() > 3 || !m.group().equals(upper(m.group())) ? m.group() : m.group(13) != null ? m.group(13).equals("HBO") ? "HBOMAX" : m.group(13).equals("APPLE") ? "APPLETV" : "CANAL+" : "PRIME";
            m.appendReplacement(b, Matcher.quoteReplacement(to));
        } while (m.find());
        return m.appendTail(b).toString();
    }

    /** "Some.Film.2021.1080p.WEB-DL" has dots for spaces, "S.W.A.T." has not. */
    private static String dots(String s) {
        if (s.indexOf(' ') >= 0 || s.indexOf('.') < 0 && s.indexOf('_') < 0) return s;
        String[] p = s.split("[._]");
        boolean marked = false, words = p.length > 2;
        for (int i = 0; i < p.length; i++) { words &= p[i].length() > 1; marked |= i > 0 && (SPAN.matcher(p[i]).matches() || CLEAR.contains(upper(p[i])) || p[i].matches("(?i)S\\d\\d")); }
        return marked || words ? two(s.replaceAll("[._]+", " ")).trim() : s;
    }

    /** A title written in both Arabic and Latin letters keeps the Latin one, as most lists have it. */
    private static String latin(Name n, String s) {
        Matcher m = ARABIC.matcher(s);
        if (!m.find()) return s;
        do token(n, m.group(), true); while (m.find());
        if (n.lang == 0) n.lang = 3;
        String t = close(ARABIC.matcher(s).replaceAll(" ")).trim();
        for (String w : t.split("[^\\p{L}']+")) if (w.length() > 1 && !CLEAR.contains(upper(w)) && !token(new Name(), w, true)) return t;
        return s;
    }

    /** What two lists would both call it. */
    static String group(String title) { return same(title.indexOf('&') < 0 ? title : title.replace("&", " and ")); }

    static String plain(String s) {
        String t = s.toLowerCase(Locale.ROOT);
        boolean ascii = true;
        for (int i = 0; i < t.length() && ascii; i++) ascii = t.charAt(i) < 128;
        if (ascii) return t;
        t = Normalizer.normalize(t, Normalizer.Form.NFD);
        StringBuilder b = new StringBuilder(t.length());
        for (int i = 0; i < t.length(); i++) if (Character.getType(t.charAt(i)) != Character.NON_SPACING_MARK) b.append(t.charAt(i));
        return b.toString();
    }

    /** The language a setting such as "fr" stands for, or 0. */
    static int spoken(String code) {
        String u = upper(code);
        for (int i = 1; i < SHORT.length; i++) if (SHORT[i].equals(u)) return i;
        Integer l = u.length() == 3 ? CODES.get(u) : null;
        return l == null ? 0 : l;
    }

    /** The kinds a searched word asks for by name, such as "horror" or "comedies". */
    static int asked(String word) {
        int g = 0;
        for (int i = 0; i < WORDS.length; i++) for (String w : WORDS[i].split("\\|")) if (word.equals(w) || word.equals(w + "s") || w.length() > 3 && word.startsWith(w) && word.length() - w.length() < 6) g |= 1 << i;
        return g & ~(1 << 21);
    }

    /** Raised letters such as those in fancy "HD" marks. */
    private static String small(String s) {
        String from = "ᴬᴮᴰᴱᴳᴴᴵᴷᴸᴹᴺᴼᴾᴿᵀᵁⱽᵂ⁰¹²³⁴⁵⁶⁷⁸⁹ᵃᵇᶜᵈᵉᶠᵍʰⁱʲᵏˡᵐᵒᵖʳˢᵗᵘᵛʷˣʸᶻ", to = "ABDEGHIKLMNOPRTUVW0123456789ABCDEFGHIJKLMOPRSTUVWXYZ";
        if (s.indexOf('ˢ') >= 0 || s.indexOf('ᶠ') >= 0) s = s.replace("ˢ D", "ˢD").replace("ᶠ HD", "ᶠHD");      // stored when only the second letter was known
        StringBuilder b = null;
        for (int i = 0; i < s.length(); i++) {
            int k = from.indexOf(s.charAt(i));
            if (k < 0) { if (b != null) b.append(s.charAt(i)); continue; }
            if (b == null) { b = new StringBuilder(s.substring(0, i)); if (i > 0 && s.charAt(i - 1) != ' ') b.append(' '); }
            b.append(to.charAt(k));
        }
        return b == null ? s : b.toString();
    }

    static int language(String category) {
        String s = category.trim();
        Matcher m = PREFIX.matcher(s);
        if (m.find()) { Integer l = CODES.get(m.group(1).toUpperCase(Locale.ROOT)); if (l != null) return l; }
        for (String w : s.toUpperCase(Locale.ROOT).split("[^\\p{L}-]+")) if (w.length() > 3) { if (w.startsWith("VOST")) return 2; Integer l = CODES.get(w); if (l != null) return l; }
        for (String w : s.split("[^\\p{L}]+")) if (LAST.contains(w)) return CODES.get(w);         // "FILMS FR 4K"
        for (int i = 0; i < s.length(); i++) if (Character.UnicodeBlock.of(s.charAt(i)) == Character.UnicodeBlock.ARABIC) return 3;
        return 0;
    }

    /** Which of GENRES a service's own category name stands for, one bit each. */
    static int genres(String words) {
        String s = plain(words);
        int g = 0;
        for (int i = 0; i < GENRE.length; i++) if (GENRE[i].matcher(s).find()) g |= 1 << i;
        return g;
    }

    static boolean adult(String category) {
        return Pattern.compile("(?i)(?<![\\p{L}\\d])(xxx|adults?|18\\+|\\+18|porn\\w*|erotic\\w*)(?![\\p{L}\\d])").matcher(category).find();
    }

    /** "|EN| ACTION & ADVENTURE" to "Action & adventure". */
    static String category(String raw) {
        String t = read(raw, true).title;
        if (t.length() > 3 && t.equals(t.toUpperCase(Locale.ROOT))) t = t.charAt(0) + t.substring(1).toLowerCase(Locale.ROOT);
        return t;
    }

    static String same(String title) {
        String t = plain(title);
        StringBuilder b = new StringBuilder(t.length());
        for (int i = 0; i < t.length(); i++) if (Character.isLetterOrDigit(t.charAt(i))) b.append(t.charAt(i));
        return b.toString();
    }

    static String quality(int q) { return q == 4 ? "4K" : q == 3 ? "Full HD" : q == 2 ? "HD" : q == 1 ? "Standard" : ""; }
}
