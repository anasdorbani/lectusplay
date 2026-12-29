//! The languages or regions of channels, for the chips above Live TV and "On now". Regions.java of the TV app does the same.
//!
//! What a channel is in: the mark before its name ("FR: ", "|IT|", a flag), then that of its category, both read by [`crate::names`];
//! when they say nothing, the words and letters here, first of the category, then of the channel. The answer is a place in [`LANGUAGES`], and is kept with the lists.

use crate::java::{is_letter, plain};
use crate::names::{LANGUAGE_CODES, LANGUAGES, MANY};
use crate::{Catalog, Kind};
use std::collections::HashMap;
use std::sync::LazyLock;

type Table = LazyLock<HashMap<&'static str, u8>>;
fn table(l: &'static [(&str, &str)]) -> HashMap<&'static str, u8> {
    l.iter().flat_map(|(code, words)| words.split(' ').map(move |w| (w, LANGUAGE_CODES.iter().position(|c| c == code).unwrap_or(0) as u8))).collect()
}

/// Languages by their name, in English, French and themselves; without accents.
static SPOKEN: Table = LazyLock::new(|| {
    table(&[
        ("EN", "english anglais anglaise"),
        ("FR", "french francais francaise francophone"),
        ("AR", "arabic arabe arab arabia"),
        ("ES", "spanish espanol espagnol castellano latino latinos"),
        ("DE", "german deutsch allemand"),
        ("IT", "italian italiano italien"),
        ("PT", "portuguese portugues portugais"),
        ("NL", "dutch nederlands neerlandais vlaams flemish"),
        ("TR", "turkish turkce turc"),
        ("PL", "polish polski polonais"),
        ("RU", "russian russe"),
        ("RO", "romanian romana roumain"),
        ("EL", "greek grec"),
        ("SV", "swedish svenska suedois"),
        ("NO", "norwegian norsk norvegien"),
        ("DA", "danish dansk danois"),
        ("FI", "finnish suomi finnois"),
        ("HI", "hindi"),
        ("FA", "persian farsi persan"),
        ("KU", "kurdish kurde kurdi"),
        ("SQ", "albanian shqip albanais"),
        ("SR", "serbian croatian bosnian srpski hrvatski serbe croate"),
        ("BG", "bulgarian bulgare"),
        ("HU", "hungarian magyar hongrois"),
        ("CS", "czech cesky tcheque"),
        ("HE", "hebrew hebreu"),
        ("ZH", "chinese mandarin cantonese chinois"),
        ("JA", "japanese japonais"),
        ("KO", "korean coreen"),
        ("UR", "urdu"),
        ("TA", "tamil"),
        ("PA", "punjabi"),
        ("BN", "bengali bangla"),
        ("VI", "vietnamese vietnamien"),
        ("TH", "thai"),
    ])
});

/// Countries, by the language most of their channels speak.
static PLACES: Table = LazyLock::new(|| {
    table(&[
        ("EN", "england britain british scotland wales ireland usa america american canada australia angleterre irlande"),
        ("FR", "france quebec"),
        (
            "AR",
            "morocco maroc algeria algerie tunisia tunisie egypt egypte saudi emirates lebanon liban iraq irak syria syrie jordan jordanie palestine kuwait qatar oman yemen libya libye sudan maghreb",
        ),
        ("ES", "spain espana espagne mexico mexique argentina colombia chile peru venezuela ecuador"),
        ("DE", "germany deutschland allemagne austria osterreich autriche"),
        ("IT", "italy italia italie"),
        ("PT", "portugal brazil brasil bresil"),
        ("NL", "netherlands nederland holland belgium belgie belgique"),
        ("TR", "turkey turkiye turquie"),
        ("PL", "poland polska pologne"),
        ("RU", "russia russie"),
        ("RO", "romania roumanie moldova"),
        ("EL", "greece grece hellas cyprus"),
        ("SV", "sweden sverige suede"),
        ("NO", "norway norge norvege"),
        ("DA", "denmark danmark danemark"),
        ("FI", "finland finlande"),
        ("HI", "india inde"),
        ("FA", "iran afghanistan"),
        ("KU", "kurdistan"),
        ("SQ", "albania shqiperia kosovo albanie"),
        ("SR", "serbia srbija croatia hrvatska bosnia yugoslavia"),
        ("BG", "bulgaria bulgarie"),
        ("HU", "hungary hongrie"),
        ("CS", "czechia slovakia"),
        ("HE", "israel"),
        ("ZH", "china chine taiwan"),
        ("JA", "japan japon"),
        ("KO", "korea coree"),
        ("UR", "pakistan"),
        ("BN", "bangladesh"),
        ("VI", "vietnam"),
        ("TH", "thailand thailande"),
    ])
});

/// Letters that only one of the languages here is written in.
fn letters(c: char) -> Option<&'static str> {
    Some(match c {
        '\u{600}'..='\u{6ff}' => "AR",
        '\u{370}'..='\u{3ff}' => "EL",
        '\u{590}'..='\u{5ff}' => "HE",
        '\u{900}'..='\u{97f}' => "HI",
        '\u{980}'..='\u{9ff}' => "BN",
        '\u{a00}'..='\u{a7f}' => "PA",
        '\u{b80}'..='\u{bff}' => "TA",
        '\u{e00}'..='\u{e7f}' => "TH",
        '\u{3040}'..='\u{30ff}' => "JA",
        '\u{4e00}'..='\u{9fff}' => "ZH",
        '\u{ac00}'..='\u{d7af}' => "KO",
        _ => return None,
    })
}

/// The language the words of a name speak of; 0 when they don't. A language counts before a country: "France 24 Arabic" is Arabic.
pub(crate) fn told(name: &str) -> u8 {
    // A flag is two letters: read as a mark, as everywhere.
    let mut flag = name.chars().filter(|c| ('\u{1f1e6}'..='\u{1f1ff}').contains(c)).map(|c| (b'A' + (c as u32 - 0x1f1e6) as u8) as char);
    if let (Some(a), Some(b)) = (flag.next(), flag.next())
        && let Some(l) = crate::names::code(&format!("{a}{b}"))
    {
        return l;
    }
    let s = plain(name);
    let words = || s.split(|c: char| !is_letter(c)).filter(|w| !w.is_empty());
    let of = |t: &Table| words().find_map(|w| t.get(w).or_else(|| t.get(w.strip_suffix('s')?)).copied()); // "françaises"
    let script = || {
        // Kana among other signs is Japanese, not Chinese.
        let l: Vec<&str> = name.chars().filter_map(letters).collect();
        let c = if l.contains(&"JA") { "JA" } else { l.first()? };
        LANGUAGE_CODES.iter().position(|x| *x == c).map(|i| i as u8)
    };
    of(&SPOKEN).or_else(|| of(&PLACES)).or_else(script).unwrap_or(0)
}

/// The places in [`LANGUAGES`] of these codes, such as "fr" or "pt-BR", or names, in their order and each once.
pub fn own_languages(codes: &[String]) -> Vec<u8> {
    let mut l = Vec::new();
    for c in codes {
        let two = c.split(['-', '_']).next().unwrap_or("");
        let named = LANGUAGES.iter().position(|x| !x.is_empty() && x.eq_ignore_ascii_case(c));
        let n = named.map_or_else(|| crate::names::language_of_code(if two.eq_ignore_ascii_case("nb") { "no" } else { two }), |i| i as u8);
        if n > 0 && n != MANY && !l.contains(&n) {
            l.push(n);
        }
    }
    l
}

impl Catalog {
    /// The languages of the channels and how many there are in each: first those in `own`, in that order, then the largest first. None when there are not at least two.
    /// [`crate::Filter::language`] lists the channels of one.
    pub fn regions(&self, own: &[u8]) -> Vec<(u8, u32)> {
        let mut n = [0u32; LANGUAGES.len()];
        for t in self.live_languages() {
            if let Some(x) = n.get_mut(t as usize) {
                *x += 1;
            }
        }
        let mut l: Vec<(u8, u32)> = (1..MANY).map(|i| (i, n[i as usize])).filter(|x| x.1 > 0).collect();
        l.sort_by_key(|&(i, n)| (own.iter().position(|&o| o == i).unwrap_or(usize::MAX), u32::MAX - n, i));
        if l.len() < 2 { Vec::new() } else { l }
    }
}

/// The name of a region, as the chips show it.
pub fn region_name(language: u8) -> &'static str {
    if language == MANY { "" } else { LANGUAGES.get(language as usize).copied().unwrap_or("") }
}

/// The language of a channel of the list: its own, its category's, or what the words say.
pub(crate) fn of_channel(kind: Kind, own: u8, name: &str) -> u8 {
    if own > 0 || kind != Kind::Live { own } else { told(name) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_names_say() {
        for (name, code) in [
            ("Canada Sports", "EN"),
            ("Chaînes françaises", "FR"),
            ("\u{1f1eb}\u{1f1f7} Cinéma", "FR"),
            ("\u{1f1ec}\u{1f1e7} News", "EN"),
            ("Maroc", "AR"),
            ("Harbour 24 France Arabic", "AR"),
            ("Türkiye", "TR"),
            ("Österreich", "DE"),
            ("قناة الميناء", "AR"),
            ("Ειδήσεις", "EL"),
            ("ニュース日本", "JA"),
            ("新闻", "ZH"),
            ("Sports", ""),
            ("Indiana outdoors", ""),
            ("", ""),
        ] {
            assert_eq!(LANGUAGE_CODES[told(name) as usize], code, "{name}");
        }
        for t in [&SPOKEN, &PLACES] {
            assert!(t.values().all(|&x| x > 0 && x < MANY), "a code that is not there");
        }
        assert!(SPOKEN.keys().chain(PLACES.keys()).all(|w| plain(w) == *w), "a word that can't be found");
    }

    #[test]
    fn whose_languages() {
        let l = |c: &[&str]| own_languages(&c.iter().map(|c| c.to_string()).collect::<Vec<_>>());
        assert_eq!(l(&["fr-CA", "en_US", "fr", "xx", "", "Arabic", "nb"]), [2, 1, 3, 15]);
        assert_eq!(region_name(2), "French");
        assert_eq!(region_name(MANY), "");
    }
}
