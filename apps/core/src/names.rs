//! Reads the messy names TV services use: language, quality and year come out, a clean title stays. The same as Titles.java.

use crate::Kind;
use crate::java::plain;
use crate::java::{is_letter, is_letter_or_digit, is_space, len16, lower, rx, trim, upper};
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

/// The kinds of titles and channels; `genres` numbers have one bit for each, in this order.
pub const GENRES: [&str; 22] = [
    "News",
    "Sports",
    "Kids",
    "Family",
    "Music",
    "Documentaries",
    "Movies",
    "Action",
    "Comedy",
    "Drama",
    "Horror",
    "Thriller",
    "Crime",
    "Sci-fi",
    "Romance",
    "Western",
    "War and history",
    "Animation",
    "Faith",
    "Reality",
    "Classics",
    "General",
];

const WORDS: [&[&str]; 22] = [
    &["news", "info", "actualit", "nachricht", "notici", "haber", "اخبار", "أخبار"],
    &["sport", "football", "soccer", "nba", "nfl", "nhl", "ufc", "boxing", "tennis", "cricket", "golf", "racing", "futbol", "deporte", "رياض"],
    &["kid", "child", "cartoon", "enfant", "jeunesse", "infantil", "kinder", "cocuk", "toon", "اطفال", "أطفال"],
    &["family", "famil"],
    &["music", "musique", "musik", "concert", "radio", "اغاني", "موسيق"],
    &["document", "docu", "nature", "discovery", "وثائق"],
    &["movie", "cinema", "film", "cine", "pelicula", "kino", "افلام", "أفلام"],
    &["action", "adventure", "aventur", "martial", "superhero"],
    &["comed", "humour", "humor", "komod", "sitcom"],
    &["drama", "drame"],
    &["horror", "horreur", "terror"],
    &["thriller", "suspense", "mystery", "mystere", "misterio"],
    &["crime", "criminal", "policier", "krimi", "gangster", "noir"],
    &["sci-fi", "science fiction", "science-fiction", "sci fi", "scifi", "fantasy", "fantastique"],
    &["romance", "romantic", "love", "amour"],
    &["western"],
    &["war", "histor", "guerre", "guerra"],
    &["animat", "anime"],
    &["relig", "islam", "christian", "church", "faith", "quran", "gospel", "قرآن", "دين"],
    &["reality", "tele-realit", "talk show"],
    &["classic", "silent", "retro", "vintage"],
    &["general", "entertain", "variety"],
];

/// Languages by their number. 0 is not known, the last is several at once.
pub const LANGUAGES: [&str; 37] = [
    "",
    "English",
    "French",
    "Arabic",
    "Spanish",
    "German",
    "Italian",
    "Portuguese",
    "Dutch",
    "Turkish",
    "Polish",
    "Russian",
    "Romanian",
    "Greek",
    "Swedish",
    "Norwegian",
    "Danish",
    "Finnish",
    "Hindi",
    "Persian",
    "Kurdish",
    "Albanian",
    "Serbian and Croatian",
    "Bulgarian",
    "Hungarian",
    "Czech",
    "Hebrew",
    "Chinese",
    "Japanese",
    "Korean",
    "Urdu",
    "Tamil",
    "Punjabi",
    "Bengali",
    "Vietnamese",
    "Thai",
    "Many languages",
];
/// The same languages in two letters, for small marks and for the settings.
pub const LANGUAGE_CODES: [&str; 37] = [
    "", "EN", "FR", "AR", "ES", "DE", "IT", "PT", "NL", "TR", "PL", "RU", "RO", "EL", "SV", "NO", "DA", "FI", "HI", "FA", "KU", "SQ", "SR", "BG", "HU", "CS", "HE", "ZH", "JA", "KO", "UR", "TA", "PA",
    "BN", "VI", "TH", "MULTI",
];
/// The number for several languages at once.
pub const MANY: u8 = 36;

/// What `Name::extra` and `Title::extra` say, one bit each.
pub mod mark {
    pub const HDR: u16 = 1;
    pub const DOLBY: u16 = 2;
    pub const HEVC: u16 = 4;
    pub const THREE_D: u16 = 8;
    /// Filmed in a cinema.
    pub const CAM: u16 = 16;
    pub const SUBS: u16 = 32;
    pub const DUB: u16 = 64;
    pub const US: u16 = 128;
    pub const UK: u16 = 256;
    pub const AU: u16 = 512;
    /// Other languages as well.
    pub const ALSO: u16 = 1024;
    /// The year is not from the name, so it may be that of the latest season.
    pub const GUESS: u16 = 2048;
    /// Three bits for the age it is made for, when the service says so; see limits.rs.
    pub const AGE: u16 = 7 << 12;
}
use mark::*;

static CODES: LazyLock<HashMap<&str, u8>> = LazyLock::new(|| {
    let l: [&str; 36] = [
        "EN ENG UK US USA GB AU NZ IE CA ENGLISH",
        "FR FRA FRE QC FRENCH FRANCE",
        "AR ARA ARABIC MA DZ TN EG SA AE LB IQ SY MBC BEIN OSN",
        "ES ESP SPA MX LATINO LAT SPANISH SPAIN",
        "DE GER DEU AT CH GERMAN GERMANY",
        "IT ITA ITALIAN ITALY",
        "PT POR BR PORTUGAL BRAZIL",
        "NL BE DUTCH",
        "TR TUR TURKISH TURKEY",
        "PL POL POLISH POLAND",
        "RU RUS RUSSIAN",
        "RO ROM ROMANIA",
        "GR EL GRE GREEK GREECE",
        "SE SW SWE SV SWEDISH SWEDEN",
        "NO NOR NORWAY",
        "DK DA DAN DENMARK",
        "FI FIN FINLAND",
        "IN HI HIN HINDI INDIA",
        "FA IR PER PERSIAN IRAN",
        "KU KURD KURDISH",
        "AL ALB SQ ALBANIA",
        "EXYU EX-YU RS HR BA SRB CRO",
        "BG BUL BULGARIA",
        "HU HUN HUNGARY",
        "CZ CS SK CZECH",
        "HE IL ISRAEL",
        "CN ZH TW HK CHINA",
        "JP JA JAPAN",
        "KR KO KOREA KOREAN",
        "PK UR URDU PAKISTAN",
        "TA TAMIL",
        "PA PUNJABI",
        "BD BN BANGLA BENGALI",
        "VN VI VIETNAM",
        "TH THAI",
        "MULTI MULTISUB VOSTFR+EN",
    ];
    l.iter().enumerate().flat_map(|(i, c)| c.split(' ').map(move |c| (c, i as u8 + 1))).collect()
});

/// The language a code or an English name in capitals stands for.
pub(crate) fn code(s: &str) -> Option<u8> {
    CODES.get(s).copied()
}

rx! {
    PREFIX = new(r"^\s*[|\[(┃│▶]*\s*(?:(?:4K|UHD|FHD|HD|VIP|24/7)\s*[-|:]\s*)?([A-Za-z]{2,3}(?:-[A-Za-z]{2,3})?|[A-Z]{4,8})\s*(?:[|\])┃│:▶•]+\s*[-|:]*|\s-+|-+\s|[-_]\s)\s*(?=\S)", false);
    OWNER = new(r"^\W*(BEIN|MBC|OSN)\s*[-|:]", false);
    QUALITY = new(r"[\[(|]?\s*(?<![\p{L}\d])(8K|4K|UHD|2160p?|FHD|1080[pi]?|HD|720p?|SD|480p?|576p?|HEVC|H\.?26[45]|X26[45]|HDR10?\+?|DV|DOLBY VISION|50\s?FPS|60\s?FPS|RAW|VIP|MULTI[- ]?(?:SUBS?|AUDIO)?|DUAL|VOSTFR|VOST|VF|TRUEFRENCH|WEB-?DL|BLU-?RAY|BACKUP|LQ|HQ)(?![\p{L}\d])\s*[\])|]?", true);
    EPISODE = whole(r"^(.*?)[\s\-_.|]*(?:S\s?(\d{1,2})\s*[\s.\-_]?E\s?(\d{1,4})|(?<!\d)(\d{1,2})x(\d{1,3})(?!\d))\b[\s\-_.:|]*(.*)$", true);
    FIRST = new("^(4KL?|UHD|uhd|hd|DB)\\s+(?=[\\p{L}\\d(\"'¡¿#].)", false);
    HEAD = new(r"^[\s|\[(]*([\p{L}\d+][\p{L}\d+/&., \-]{0,17}?)\s*(?:([|\])]+)[\s\-|:]*|:\s*|\s[-–]+\s*|-+\s+)(?=\S)", false);
    TAIL = new(r"^(.*\S)\s*[\[({|]\s*([^\[\](){}|]{1,40}?)[\s\])}|]*$", false);
    DASH = new(r"^(.*\S)\s+[-–]\s+(\S.{0,24})$", false);
    SPAN = new(r"^((?:19|20)\d\d)(?:\s*[-–/]\s*(?:(?:19|20)\d\d)?)?$", false);
    INSIDE = new(r"[\[(]\s*((?:19|20)\d\d)(?:\s*[-–]\s*(?:(?:19|20)\d\d)?)?\s*[\])]", false);
    RELEASE = new(r"^(.*\S)[\s\[(]+((?:19|20)\d\d)[\])\s]+([^\s\[\](){}|][^\[\](){}|]*)$", false);
    AFTER = whole(r"\S.*(?<!\d)(?:19|20)\d\d(?!\d)\W*$", false);
    SEASON = new(r"^(.*\S)[\s\-|,(\[:]+(?:S|Season|Saison|Staffel|Temporada|Stagione|Sezon|الموسم)\s?(\d{1,2})(\s?-\s?S?\d{1,2})?[)\]]?$", true);
    CUT = whole(r"(?:the )?(?:extended|director.?s|uncut|unrated|remastered|theatrical|imax|open matte|restored|colou?ri[sz]ed)(?: (?:cut|edition|version))?", true);
    ID = whole(r"(?:(?:tmdb|imdb|tvdb)(?:id)?[-=: ]*)?(?:tt)?\d{5,}", true);
    TWO = new(r"(?<![\p{L}\d])(?:(dolby[ .]?vision)|(dolby[ .]?atmos)|(blu[- .]ray)|(web[- .]?dl)|(web[- .]rip)|h[ .]?(26[45])|(multi|dual)[- .]?(subs?|audio|lang(?:ues?|uages?)?)|(\d\d)\s(fps)|(ex)-(yu)|(apple|canal|hbo) (tv\+?|\+|max)|(prime|amazon) (?:prime|video)|(ultra[ -]?hd)|(full[ -]?hd))(?![\p{L}\d])", true);
    STUCK = new(r"(?<=[\p{L}\d)\]])-(?=(?:4K|UHD|FHD|HD|HEVC|\d{3,4}p)(?![\p{L}\d]))", true);
    GLUED = new("^(.*[\\p{L}\\p{N}\\p{M}!?.)\\]'$’\"%*+…])(\\s*_\\s*|\\s*-+|\\s+)(\\p{L}{2,5})$", false);
    BEFORE_YEAR = whole(r".*(?:^|\s)(?:of|in|since|space:)", true);
    HOLLOW = new(r"[\[(]\s*[\])]", false);
    SIGNS = new(r"(?:(?<=\s)|^)[▶►●•★☆✪](?:️)?|[▶►●•★☆✪](?=\s|$)", false);
    ADULT = new(r"(?<![\p{L}\d])(xxx|adults?|18\+|\+18|porn\w*|erotic\w*)(?![\p{L}\d])", true);
    S_NUMBER = whole(r"S\d\d", true);
}

/// A name taken apart.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Name {
    pub title: String,
    /// An index into [`LANGUAGES`].
    pub language: u8,
    /// 0 when it is not said.
    pub year: i32,
    /// 4 = 4K, 3 = full HD, 2 = HD, 1 = standard, 0 = not said.
    pub quality: u8,
    /// See [`mark`].
    pub extra: u16,
    /// Which season it is when only one is inside.
    pub season: u8,
    /// Where it is from or which cut it is, such as "Netflix".
    pub tag: Option<String>,
    pub(crate) weak: bool,
}

/// Takes one name apart, as far as its kind has such marks.
pub fn read_name(raw: &str, kind: Kind) -> Name {
    match kind {
        Kind::Live => channel(raw),
        Kind::Movie => title(raw, false),
        Kind::Series => title(raw, true),
    }
}

fn channel(raw: &str) -> Name {
    let mut n = Name::default();
    let small = small(raw);
    let mut s = trim(&small);
    if let Some(m) = PREFIX.find(s)
        && let Some(l) = code(&upper(m.str(1)))
    {
        n.language = l;
        s = &s[m.end()..];
    }
    let t = QUALITY.replace(s, |m| {
        let q = upper(m.str(1));
        if m.start() == 0 && m.end() == s.len() {
            return m.str(0).to_string();
        }
        n.quality = n.quality.max(quality_of(&q));
        if q.starts_with('V') && q != "VIP" {
            n.language = 2;
        }
        " ".into()
    });
    let t = HOLLOW.replace(&t, |_| " ".into());
    let t = wide(&t);
    let t = t.trim_start_matches(|c: char| is_space(c) || "-|:_.*#=".contains(c));
    // A rare kind of line end stays, what is before it goes.
    let (t, end) = t.split_at(t.trim_end_matches(['\u{85}', '\u{2028}', '\u{2029}']).len().max(t.char_indices().next_back().map_or(0, |x| x.0)));
    let (t, end) = if matches!(end, "\u{85}" | "\u{2028}" | "\u{2029}") { (t.to_string(), end) } else { (format!("{t}{end}"), "") };
    let t = t.trim_end_matches(|c: char| is_space(c) || "-|:_*#=".contains(c));
    n.title = if t.is_empty() && end.is_empty() { trim(raw).to_string() } else { format!("{t}{end}") };
    if let Some(m) = OWNER.find(raw)
        && !n.title.starts_with(m.str(1))
    {
        n.title = format!("{} {}", m.str(1), n.title);
    }
    n
}

fn quality_of(q: &str) -> u8 {
    if q.starts_with("8K") || q.starts_with("4K") || q == "UHD" || q.starts_with("2160") || q.starts_with("4320") {
        4
    } else if q == "FHD" || q.starts_with("1080") {
        3
    } else if q == "HD" || q.starts_with("720") {
        2
    } else if q == "SD" || q.starts_with("480") || q.starts_with("576") || q.starts_with("360") || q == "LQ" {
        1
    } else {
        0
    }
}

// ---------------------------------------------------------------- names of movies and shows

type Set = LazyLock<HashSet<&'static str>>;
macro_rules! set {
    ($s:expr) => {
        LazyLock::new(|| $s.split(' ').collect())
    };
}
/// Said about the file and never part of a title, however they are written.
static CLEAR: Set = set!(
    "8K 4K UHD 4320P 2160P 2160 FHD 1080P 1080I 1080 HD 720P 720 576P 480P 360P HEVC H265 X265 H264 X264 AVC AV1 10BIT 8BIT HDR HDR10 HDR10+ HLG DV WEBDL WEBRIP BLURAY BRRIP BDRIP DVDRIP HDTV HDRIP REMUX HDCAM HDTS CAMRIP TELESYNC MULTISUB MULTISUBS MULTIAUDIO MULTILANG DUALAUDIO VOSTFR VOST VOSTEN SUBFRENCH STFR TRUEFRENCH VF VFF VFQ VFI VF2 3D HSBS SBS HOU 50FPS 60FPS ATMOS DTS AAC AC3 EAC3 DDP DDP5 DD5"
);
/// Words that can also be a title: they count in brackets, or in capitals next to the title.
static VAGUE: Set = set!("MULTI DUAL SUB SUBS SUBBED SUBTITLED SUBTITLES DUB DUBBED WEB CAM TS SD RAW VIP HQ LQ VO OV OMU BACKUP LATINO");
static WEAK: Set = set!("US USA UK GB AU NZ IE CA BE CH AT IN MX BR MA DZ TN EG SA AE LB IQ SY MBC BEIN OSN QC");
static LAST: Set = set!("FR EN ENG FRA DE GER ES ESP ITA TR NL AR PL PT RU LAT");
static SURE: Set = set!("FR EN ENG FRA ESP ITA MULTI");
/// In front of a name with a line or a dash behind them; they say nothing the app could use.
static DUMB: Set = set!("AF SC AP");
/// Language codes that are words when they are not all in capitals.
static WORDY: Set = set!("It Us No Be In He Ma At Da El Al Pa Ta Ro Sa Se Per Dan Pol Rom");
static FROM: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| {
    [
        ("Netflix", "NF NETFLIX NFLX"),
        ("Disney+", "D+ DSNP DISNEY DISNEY+"),
        ("TOD", "TOD"),
        ("DStv", "DSTV DST"),
        ("Prime Video", "AZ AMZ AMZN AMAZON PRIME APV PV"),
        ("Max", "MAX HMAX HBO HBOMAX"),
        ("Hulu", "HULU"),
        ("Apple TV+", "ATV ATV+ ATVP APPLE A+ APPLETV APPLETV+"),
        ("Paramount+", "PMTP P+ PARAMOUNT PARAMOUNT+"),
        ("Peacock", "PCOK PEACOCK"),
        ("Shahid", "SHAHID"),
        ("OSN", "OSN OSN+"),
        ("Starz", "STARZ STARZPLAY"),
        ("Showtime", "SHO SHOWTIME"),
        ("Crunchyroll", "CRUNCHYROLL"),
        ("Sky", "SKY"),
        ("Canal+", "CANAL CANAL+ C+"),
        ("Discovery+", "DISCOVERY DISCOVERY+"),
        ("Viaplay", "VIAPLAY"),
        ("iPlayer", "IPLAYER"),
    ]
    .iter()
    .flat_map(|(n, c)| c.split(' ').map(move |c| (c, *n)))
    .collect()
});

fn is_arabic(c: char) -> bool {
    matches!(c, '\u{600}'..='\u{6ff}' | '\u{750}'..='\u{77f}' | '\u{fb50}'..='\u{fdff}' | '\u{fe70}'..='\u{fefc}')
}
fn arabic(w: &str) -> bool {
    !w.is_empty() && w.chars().all(is_arabic)
}

/// Takes a movie's or a show's name apart: the title, and everything the service wrote around it.
fn title(raw: &str, show: bool) -> Name {
    let mut n = Name::default();
    let s = tidy(raw);
    if s.is_empty() {
        return n;
    }
    let s = two(&s);
    let mut s = if s.contains('-') { STUCK.replace(&s, |_| " ".into()).into_owned() } else { s };
    for _ in 0..4 {
        let Some(m) = HEAD.find(&s) else { break };
        if ENDS.contains_key(upper(&s[m.end()..]).as_str()) {
            break; // "De Spa -NL", "Fi -fr"
        }
        let (first, signs) = (m.str(1), m.get(2));
        let strong = signs.is_some();
        if !all(&mut n, first, strong || m.start_of(1) > Some(0) && !s.starts_with(' ')) {
            if !signs.is_some_and(|x| x.contains('|')) || !(2..=6).contains(&first.len()) || !first.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'+') {
                break;
            }
            n.tag.get_or_insert_with(|| first.to_string()); // "XYZ| Title": some mark of the service's own
        }
        s = s[m.end()..].to_string();
    }
    if let Some(m) = FIRST.find(&s) {
        // "4K Detroit"
        match m.str(1) {
            "DB" => n.extra |= DUB,
            "hd" => n.quality = n.quality.max(2),
            _ => n.quality = 4,
        }
        s = s[m.end()..].to_string();
    }
    let s = dots(&s);
    let mut s = latin(&mut n, s);
    if let Some(m) = RELEASE.find(&s)
        && CLEAR.contains(upper(word(m.str(3))).as_str())
    {
        // "Title 2021 1080p WEB-DL x264-SOMEONE"
        n.year = m.str(2).parse().unwrap_or(0);
        rest(&mut n, m.str(3));
        s = m.str(1).to_string();
    }
    let mut s = ends(&s).to_string();
    for _ in 0..14 {
        let Some(t) = less(&mut n, &s, show) else { break };
        let t = ends(&t);
        if t.is_empty() {
            break;
        }
        s = t.to_string();
    }
    if n.year == 0 && s.contains(['(', '[']) {
        let mut cut = None;
        let mut from = 0;
        while let Some(m) = INSIDE.find_at(&s, from) {
            if m.start() > 0 {
                cut = Some((m.start(), m.end()));
                n.year = m.str(1).parse().unwrap_or(0);
            }
            from = m.end();
        }
        if let Some((a, b)) = cut {
            s = format!("{} {}", &s[..a], &s[b..]);
        }
    }
    let s = dots(ends(&close(&s)));
    n.title = if s.is_empty() { trim(raw).to_string() } else { s };
    n
}

/// The first word, or "" when there are only signs.
fn word(s: &str) -> &str {
    s.split(|c: char| is_space(c) || "])-|".contains(c)).find(|w| !w.is_empty()).unwrap_or("")
}

/// Marks some services glue to the end of every name ("Loki_fr", "Slow Horses-it", "Barry MX"), and what they say: a language, "+" for subtitles, "*" for dubbed, or where it is from.
static ENDS: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| {
    "SUB=+ MSUB=+ ESUB=+ VOST=+ DUB=* ENG=EN EN=EN FR=FR TR=TR NL=NL QB=FR ESP=ES ES=ES IT=IT DE=DE PL=PL IND=HI IN=HI SE=SV NO=NO FN=FI ALB=SQ EX=RS IR=FA MULTI=MULTI ARA=AR AS= AF= SC= AM= AP= NF=Netflix MX=Max AMZ=Prime_Video VP=Viaplay KP=Kinopoisk JN=Joyn TB=tabii ATSP=Atresplayer PIXAR= CAM=CAM TS=CAM"
        .split(' ')
        .filter_map(|x| x.split_once('='))
        .map(|(a, b)| (a, if b == "Prime_Video" { "Prime Video" } else { b }))
        .collect()
});
/// After a hyphen, in small letters: "drive-in" and "as-is" stay whole. After a space, in small letters: nothing that could be a word. In capitals after a space: these are never a word, so the title before them may be in capitals as well.
static SMALL: Set = set!("it fr eng esp sub de dub vost multi nl pl tr msub esub ara");
static LAST_SMALL: Set = set!("esub fr dub eng");
static NEVER: Set = set!("NF MX AMZ VP KP JN TB ATSP ESUB MSUB ALB FN QB");

fn loud(s: &str) -> bool {
    s == upper(s)
}

fn glued(n: &mut Name, s: &str) -> Option<String> {
    // Cheap first: letters at the very end, two to five of them.
    let tail = s.len() - s.trim_end_matches(is_letter).len();
    if !(2..=20).contains(&tail) {
        return None;
    }
    let m = GLUED.find(s)?;
    let (before, by, w) = (m.str(1), m.str(2), m.str(3));
    let u = upper(w);
    let what = *ENDS.get(u.as_str())?;
    if len16(before) < 2 {
        return None;
    }
    let caps = w == u;
    if !by.contains('_') {
        let ok = if caps {
            NEVER.contains(u.as_str()) || !(loud(before) && before != lower(before))
        } else if by.contains('-') {
            SMALL.contains(w)
        } else {
            LAST_SMALL.contains(w)
        };
        if !ok {
            return None;
        }
    }
    match what {
        "+" => {
            n.extra |= SUBS;
            if u == "VOST" && n.language == 0 {
                say(n, 2);
            }
        }
        "*" => n.extra |= DUB,
        "CAM" => n.extra |= CAM,
        "" => {}
        x if x.len() == 2 || x == "MULTI" => {
            if n.language == 0 || n.weak {
                say(n, code(x).unwrap_or(0));
            }
        }
        x => {
            n.tag.get_or_insert_with(|| x.to_string());
        }
    }
    Some(before.to_string())
}

/// One thing less at the end, or None when only the title is left.
fn less(n: &mut Name, s: &str, show: bool) -> Option<String> {
    if show && let Some(m) = SEASON.find(s) {
        if m.get(3).is_none() {
            n.season = m.str(2).parse().unwrap_or(0);
        }
        return Some(m.str(1).to_string());
    }
    if s.contains(['[', '(', '{', '|'])
        && let Some(m) = TAIL.find(s)
    {
        let (before, inside) = (m.str(1), m.str(2));
        if year(n, inside, true) || ID.is_match(inside) {
            return Some(before.to_string());
        }
        if CUT.is_match(inside) {
            n.tag = Some(first_big(inside));
            return Some(before.to_string());
        }
        if all(n, inside, true) {
            n.extra |= match upper(inside).as_str() {
                "US" | "USA" => US,
                "UK" | "GB" => UK,
                "AU" => AU,
                _ => 0,
            };
            return Some(before.to_string());
        }
        if !s.ends_with(inside) {
            return None;
        }
    }
    if let Some(m) = DASH.find(s)
        && (year(n, m.str(2), true) || all(n, m.str(2), false))
    {
        return Some(m.str(1).to_string());
    }
    if let Some(cut) = glued(n, s) {
        return Some(cut);
    }
    let i = s.rfind(' ').filter(|&i| i > 0)?;
    let (before, w) = (&s[..i], &s[i + 1..]);
    if w.len() == 4 && SPAN.is_match(w) {
        return (!BEFORE_YEAR.is_match(before) && year(n, w, false)).then(|| before.to_string());
    }
    let u = upper(w);
    let x = u.as_str();
    let some = || VAGUE.contains(x) || LAST.contains(x);
    let known = CLEAR.contains(x) || arabic(w) || some() && AFTER.is_match(before) || w == u && (SURE.contains(x) || some() && !loud(before));
    (known && all(n, w, true)).then(|| before.to_string())
}

/// "Extended cut".
fn first_big(s: &str) -> String {
    let i = s.chars().next().map_or(0, char::len_utf8);
    upper(&s[..i]) + &lower(&s[i..])
}

fn year(n: &mut Name, s: &str, sure: bool) -> bool {
    if !s.starts_with(['1', '2']) {
        return false;
    }
    let Some(m) = SPAN.find(s) else { return false };
    let y: i32 = m.str(1).parse().unwrap_or(0);
    if y > 2035 || n.year > 0 && !sure && (n.year - y).abs() > 1 {
        return false; // "Blade Runner 2049 (2017)"
    }
    if n.year == 0 {
        n.year = y;
    }
    true
}

/// True when all of these words are marks and none is part of a title; only then they are noted.
fn all(n: &mut Name, s: &str, strong: bool) -> bool {
    let mut t = Name { language: n.language, weak: n.weak, extra: n.extra, quality: n.quality, tag: n.tag.clone(), ..Name::default() };
    let (mut first, mut first_weak, mut many) = (0, false, false);
    for w in trim(s).split(|c: char| is_space(c) || "/&,|-".contains(c)) {
        if w.is_empty() {
            continue;
        }
        t.language = 0;
        if !token(&mut t, w, strong) {
            return false;
        }
        if t.language == 0 {
            continue;
        }
        if first == 0 || first_weak && !t.weak {
            first = t.language;
            first_weak = t.weak;
        } else if !t.weak && first != t.language {
            many = true;
        }
    }
    if many {
        first = MANY;
        first_weak = false;
    }
    if first == MANY && n.language > 0 && n.language != MANY {
        n.extra |= ALSO;
    } else if first > 0 && (n.language == 0 || n.weak && !first_weak) {
        n.language = first;
        n.weak = first_weak;
    }
    n.extra |= t.extra;
    n.quality = t.quality;
    n.tag = t.tag;
    true
}

/// Notes one mark. "It" and "Us" are only languages in capitals.
fn token(n: &mut Name, w: &str, strong: bool) -> bool {
    let up = upper(w);
    let u = up.as_str();
    let caps = w == u;
    if arabic(w) {
        if !w.starts_with("مترجم") && !w.starts_with("مدبلج") {
            return false;
        }
        n.extra |= if w.starts_with("مت") { SUBS } else { DUB };
        say(n, 3);
        return true;
    }
    if CLEAR.contains(u) || VAGUE.contains(u) && (caps || strong) {
        n.quality = n.quality.max(quality_of(u));
        if u.starts_with("HDR") && u != "HDRIP" || u == "HLG" {
            n.extra |= HDR;
        } else if u == "DV" {
            n.extra |= DOLBY;
        } else if u == "HEVC" || u.ends_with("265") {
            n.extra |= HEVC;
        } else if matches!(u, "3D" | "HSBS" | "SBS" | "HOU") {
            n.extra |= THREE_D;
        } else if u.contains("CAM") || matches!(u, "TS" | "HDTS" | "TELESYNC") {
            n.extra |= CAM;
        } else if u.starts_with("VOST") || u == "SUBFRENCH" || u == "STFR" {
            n.extra |= SUBS;
            say(n, if u == "VOSTEN" { 1 } else { 2 });
        } else if u == "TRUEFRENCH" || u.starts_with("VF") {
            say(n, 2);
        } else if u.starts_with("SUB") || u.starts_with("MULTISUB") || u == "VO" || u == "OMU" {
            n.extra |= SUBS;
        } else if u.starts_with("DUB") {
            n.extra |= DUB;
        } else if u == "LATINO" {
            say(n, 4);
        } else if u.starts_with("MULTI") || u.starts_with("DUAL") {
            if n.language == 0 {
                say(n, MANY);
            } else {
                n.extra |= ALSO;
            }
        }
        return true;
    }
    if (caps || strong)
        && let Some(from) = FROM.get(u)
    {
        n.tag.get_or_insert_with(|| from.to_string());
        if u == "OSN" {
            n.language = 3;
            n.weak = true;
        }
        return true;
    }
    match code(u) {
        None if caps && DUMB.contains(u) => true,
        Some(l) if !(len16(w) < 4 && !caps && WORDY.contains(w)) => {
            n.language = l;
            n.weak = WEAK.contains(u);
            true
        }
        _ => matches!(u, "TV" | "TV+" | "+" | "VIDEO") && n.tag.is_some(),
    }
}

fn say(n: &mut Name, lang: u8) {
    n.language = lang;
    n.weak = false;
}

/// Marks out of the end of a file's name; the unknown ones do not matter there.
fn rest(n: &mut Name, s: &str) {
    for w in s.split(|c: char| is_space(c) || "[](){}|/&,-".contains(c)).filter(|w| !w.is_empty()) {
        let up = upper(w);
        let u = up.as_str();
        if CLEAR.contains(u) || VAGUE.contains(u) || FROM.contains_key(u) && w == u || len16(u) > 3 && CODES.contains_key(u) || LAST.contains(u) && w == u {
            all(n, w, true);
        }
    }
}

fn ends(s: &str) -> &str {
    s.trim_matches(|c: char| c <= ' ' || "-–|:_*#=,".contains(c))
}

/// Several spaces become one.
fn wide(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if is_space(c) && it.peek().is_some_and(|&x| is_space(x)) {
            while it.next_if(|&x| is_space(x)).is_some() {}
            o.push(' ');
        } else {
            o.push(c);
        }
    }
    o
}

fn close(s: &str) -> String {
    if s.contains(['(', '[']) { wide(&HOLLOW.replace(s, |_| " ".into())) } else { wide(s) }
}

fn tidy(raw: &str) -> String {
    let mut s = raw.to_string();
    if s.chars().any(|c| c > '\u{7f}') {
        let t: String = small(&s)
            .chars()
            .filter(|c| !matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}'))
            .map(|c| match c {
                '\u{a0}' => ' ',
                '┃' | '│' | '❘' | '｜' => '|',
                c => c,
            })
            .collect();
        let t = SIGNS.replace(&t, |_| "|".into());
        s = String::with_capacity(t.len());
        let mut flag = false; // a flag is two letters
        for c in t.chars() {
            if ('\u{1f1e6}'..='\u{1f1ff}').contains(&c) {
                s.push((b'A' + (c as u32 - 0x1f1e6) as u8) as char);
                if flag {
                    s.push_str("| ");
                }
                flag = !flag;
            } else {
                s.push(c);
            }
        }
    }
    if s.contains('&') {
        s = s.replace("&amp;", "&").replace("&#39;", "'").replace("&#039;", "'").replace("&quot;", "\"");
    }
    trim(&s).to_string()
}

/// Marks written as two words become one.
fn two(s: &str) -> String {
    TWO.replace(s, |m| {
        let g = |i: usize| m.get(i);
        let whole = m.str(0);
        if g(1).is_some() {
            "DV".into()
        } else if g(2).is_some() {
            "ATMOS".into()
        } else if g(3).is_some() {
            "BLURAY".into()
        } else if g(4).is_some() {
            "WEBDL".into()
        } else if g(5).is_some() {
            "WEBRIP".into()
        } else if let Some(x) = g(6) {
            format!("H{x}")
        } else if let Some(x) = g(7) {
            upper(x) + if lower(m.str(8)).starts_with("sub") { "SUB" } else { "AUDIO" }
        } else if let Some(x) = g(9) {
            format!("{x}FPS")
        } else if g(11).is_some() {
            "EXYU".into()
        } else if g(16).is_some() {
            "4K".into()
        } else if g(17).is_some() {
            "FHD".into()
        } else if len16(&s[..m.start()]) > 3 || !loud(whole) {
            whole.into()
        } else {
            match g(13) {
                Some("HBO") => "HBOMAX",
                Some("APPLE") => "APPLETV",
                Some(_) => "CANAL+",
                None => "PRIME",
            }
            .into()
        }
    })
    .into_owned()
}

/// "Some.Film.2021.1080p.WEB-DL" has dots for spaces, "S.W.A.T." has not.
fn dots(s: &str) -> String {
    if s.contains(' ') || !s.contains(['.', '_']) {
        return s.to_string();
    }
    let mut p: Vec<&str> = s.split(['.', '_']).collect();
    while p.last().is_some_and(|x| x.is_empty()) {
        p.pop();
    }
    let words = p.len() > 2 && p.iter().all(|x| len16(x) > 1);
    let marked = p.iter().skip(1).any(|x| SPAN.is_match(x) || CLEAR.contains(upper(x).as_str()) || S_NUMBER.is_match(x));
    if !marked && !words {
        return s.to_string();
    }
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        if c != '.' && c != '_' {
            o.push(c);
        } else if !o.ends_with('\u{1}') {
            o.push('\u{1}'); // one space for a run of them
        }
    }
    trim(&two(&o.replace('\u{1}', " "))).to_string()
}

/// A title written in both Arabic and Latin letters keeps the Latin one, as most lists have it.
fn latin(n: &mut Name, s: String) -> String {
    if !s.chars().any(is_arabic) {
        return s;
    }
    let mut t = String::with_capacity(s.len());
    let mut run = String::new();
    for c in s.chars().chain(['\0']) {
        if is_arabic(c) {
            run.push(c);
            continue;
        }
        if !run.is_empty() {
            token(n, &run, true);
            run.clear();
            t.push(' ');
        }
        t.push(c);
    }
    t.pop();
    if n.language == 0 {
        n.language = 3;
    }
    let t = trim(&close(&t)).to_string();
    let named = t.split(|c: char| !is_letter(c) && c != '\'').any(|w| len16(w) > 1 && !CLEAR.contains(upper(w).as_str()) && !token(&mut Name::default(), w, true));
    if named { t } else { s }
}

/// What two lists would both call it.
pub fn group_key(title: &str) -> String {
    if title.contains('&') { same(&title.replace('&', " and ")) } else { same(title) }
}

/// Only the letters and digits of a name, small and without accents.
pub fn same(title: &str) -> String {
    if title.is_ascii() {
        return title.bytes().filter(u8::is_ascii_alphanumeric).map(|b| b.to_ascii_lowercase() as char).collect();
    }
    plain(title).chars().filter(|&c| is_letter_or_digit(c)).collect()
}

/// The language a setting such as "fr" stands for, or 0.
pub fn language_of_code(c: &str) -> u8 {
    let u = upper(c);
    match LANGUAGE_CODES.iter().skip(1).position(|x| *x == u) {
        Some(i) => i as u8 + 1,
        None if u.len() == 3 => code(&u).unwrap_or(0),
        None => 0,
    }
}

/// The kinds a searched word asks for by name, such as "horror" or "comedies".
pub fn asked(word: &str) -> u32 {
    let mut g = 0;
    for (i, words) in WORDS.iter().enumerate().take(21) {
        for w in *words {
            if word.strip_prefix(w).is_some_and(|x| x.is_empty() || x == "s" || len16(w) > 3 && len16(x) < 6) {
                g |= 1 << i;
            }
        }
    }
    g
}

/// Raised letters such as those in fancy "HD" marks.
fn small(s: &str) -> std::borrow::Cow<'_, str> {
    const FROM: &str = "ᴬᴮᴰᴱᴳᴴᴵᴷᴸᴹᴺᴼᴾᴿᵀᵁⱽᵂ⁰¹²³⁴⁵⁶⁷⁸⁹ᵃᵇᶜᵈᵉᶠᵍʰⁱʲᵏˡᵐᵒᵖʳˢᵗᵘᵛʷˣʸᶻ";
    const TO: &[u8] = b"ABDEGHIKLMNOPRTUVW0123456789ABCDEFGHIJKLMOPRSTUVWXYZ";
    if s.is_ascii() || !s.chars().any(|c| !c.is_ascii() && FROM.contains(c)) {
        return s.into();
    }
    let s = s.replace("ˢ D", "ˢD").replace("ᶠ HD", "ᶠHD"); // stored when only the second letter was known
    let mut b = String::with_capacity(s.len());
    let mut any = false;
    for c in s.chars() {
        match FROM.chars().position(|x| x == c) {
            Some(k) => {
                if !any && !b.is_empty() && !b.ends_with(' ') {
                    b.push(' ');
                }
                any = true;
                b.push(TO[k] as char);
            }
            None => b.push(c),
        }
    }
    b.into()
}

/// The language a category's name says, or 0.
pub fn category_language(category: &str) -> u8 {
    let s = trim(category);
    if let Some(m) = PREFIX.find(s)
        && let Some(l) = code(&upper(m.str(1)))
    {
        return l;
    }
    for w in upper(s).split(|c: char| !is_letter(c) && c != '-') {
        if len16(w) > 3 {
            if w.starts_with("VOST") {
                return 2;
            }
            if let Some(l) = code(w) {
                return l;
            }
        }
    }
    if let Some(w) = s.split(|c: char| !is_letter(c)).find(|w| LAST.contains(w)) {
        return code(w).unwrap_or(0); // "FILMS FR 4K"
    }
    if s.chars().any(|c| ('\u{600}'..='\u{6ff}').contains(&c)) { 3 } else { 0 }
}

/// Which of [`GENRES`] a service's own category name stands for, one bit each.
pub fn genres(words: &str) -> u32 {
    let s = plain(words);
    let mut g = 0;
    for (i, l) in WORDS.iter().enumerate() {
        // At the start of a word, so "award" is not a war film and "kinder" is not "kind".
        if l.iter().any(|w| s.match_indices(w).any(|(at, _)| !s[..at].chars().next_back().is_some_and(is_letter))) {
            g |= 1 << i;
        }
    }
    g
}

/// Whether a service's mark says how the film was cut, such as "Extended".
pub(crate) fn is_cut(tag: &str) -> bool {
    CUT.is_match(tag)
}

/// Whether a category's name says it is for adults only.
pub fn is_adult(category: &str) -> bool {
    ADULT.is_match(category)
}

/// "|EN| ACTION & ADVENTURE" to "Action & adventure".
pub fn category_name(raw: &str) -> String {
    let t = channel(raw).title;
    if len16(&t) > 3 && loud(&t) {
        let i = t.chars().next().map_or(0, char::len_utf8);
        return t[..i].to_string() + &lower(&t[i..]);
    }
    t
}

/// "4K", "Full HD" and so on, or "".
pub fn quality_name(q: u8) -> &'static str {
    match q {
        4 => "4K",
        3 => "Full HD",
        2 => "HD",
        1 => "Standard",
        _ => "",
    }
}

/// "The Tidemark S01E03 - Low Water": what is before the numbers, season, episode, what is after them.
pub fn read_episode(name: &str) -> Option<(String, i32, i32, String)> {
    let m = EPISODE.find(name)?;
    let n = |a, b| m.get(a).or(m.get(b)).and_then(|x| x.parse().ok()).unwrap_or(0);
    Some((m.str(1).to_string(), n(2, 4), n(3, 5), m.str(6).to_string()))
}

#[doc(hidden)]
pub fn episode_groups(name: &str) -> String {
    EPISODE.find(name).map_or("-".into(), |m| (1..7).map(|i| m.get(i).unwrap_or("null")).collect::<Vec<_>>().join("|"))
}

#[cfg(test)]
mod tests {
    use crate::{Kind, read_name};

    #[test]
    fn raised_letters() {
        for (raw, language, quality) in [("UK| PITCH ONE ᴴᴰ", 1, 2), ("UK| PITCH ONE ˢᴰ", 1, 1), ("PITCH ONE ˢ D", 0, 1), ("UK| PITCH ONE ᶠᴴᴰ", 1, 3), ("UK| PITCH ONE ᴴᴰ ʳᵃʷ", 1, 2)]
        {
            let n = read_name(raw, Kind::Live);
            assert_eq!((n.title.as_str(), n.language, n.year, n.quality), ("PITCH ONE", language, 0, quality), "{raw}");
        }
    }
}
