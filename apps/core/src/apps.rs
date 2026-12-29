//! The streaming services a list files its titles under: "✪ original disney+", "hbo-max", "amazon prime vod" and a mark such as "NF" in a name all say one of these. The same as From.java.

use crate::java::{is_letter_or_digit, is_mark, is_space, rx, trim};
use std::sync::LazyLock;

/// A streaming service.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StreamingApp {
    pub name: String,
    /// The colour of its tile, 0xRRGGBB.
    pub colour: u32,
}

/// The best known ones come first, in this order; at most 64. Name, colour, what says so.
const ALL: [(&str, u32, &str); 52] = [
    ("Netflix", 0xB80710, "netflix|نتفلكس"),
    ("HBO Max", 0x2A1A6E, r"\bhbo\b|^(?:original )?max$"),
    ("Disney+", 0x0B2A6B, "disney|ديزني"),
    ("Prime Video", 0x0A6CA8, r"amazon|\bprime\b"),
    ("Apple TV+", 0x2C2C31, r"\bapp(?:le|el)\b"),
    ("Paramount+", 0x0A4FC4, "paramount(?! pictures)"),
    ("Hulu", 0x0C7A4A, r"\bhulu\b"),
    ("Peacock", 0x26262B, r"\bpeacock\b"),
    ("Discovery+", 0x1B3FA8, r"\bdiscovery ?(?:\+|plus)"),
    ("SkyShowtime", 0x4B1E8F, r"\bsky ?showtime\b"),
    ("Sky", 0x0B3F8F, r"\bsky\b(?! ?(?:showtime|sports?))"),
    ("Starz", 0x17383F, r"\bstarz"),
    ("Showtime", 0x8F0F12, r"(?<!sky )(?<!sky)\bshowtime\b"),
    ("Crunchyroll", 0xC2540A, "crunchyroll"),
    ("Canal+", 0x1C1C20, r"\bcanal ?\+|\bmy ?canal\b"),
    ("TF1+", 0x16308A, r"\b(?:my ?)?tf1\b"),
    ("Viaplay", 0x7A1238, r"\bviaplay\b"),
    ("Movistar+", 0x0A5E86, r"\bmovistar\b"),
    ("Atresplayer", 0xA8360C, r"\batres ?player\b"),
    ("Mediaset", 0x173A7A, r"\bmediaset\b"),
    ("RaiPlay", 0x10406E, r"\brai(?:play)?\b"),
    ("ZDF", 0xA8480A, r"\bzdf\b"),
    ("ARD", 0x0F2F66, r"\bard\b"),
    ("Joyn", 0x4A1C8A, r"\bjoyn\b"),
    ("Videoland", 0x9C1530, r"\bvideoland\b"),
    ("NPO", 0xA84E0A, r"\bnpo\b"),
    ("Globoplay", 0xA3122A, r"\bgloboplay\b"),
    ("Kinopoisk", 0xB24708, r"\bkinopoisk\b"),
    ("tabii", 0x0E6E5C, r"\btabii\b"),
    ("BluTV", 0x0F5C9C, r"\bblu ?tv\b"),
    ("Exxen", 0x7A6A08, r"\bexxen\b"),
    ("GAİN", 0x8A1450, "^gain$"),
    ("TV+", 0x135E9A, r"^tv\+$"),
    ("Shahid", 0x0C6B5E, r"\bshahid\b|شاهد"),
    ("TOD", 0x4A1A78, r"\btod\b|تود"),
    ("OSN+", 0x5C1A6E, r"\bosn\b"),
    ("DStv", 0x0C5A9E, r"\bdstv\b"),
    ("Showmax", 0x7A1660, r"\bshowmax\b"),
    ("BritBox", 0x123A6E, r"\bbritbox\b"),
    ("BET+", 0x33333A, r"\bbet\b"),
    ("Crave", 0x0A5F96, r"\bcrave\b"),
    ("Lionsgate+", 0x3A2A10, r"\blionsgate ?\+"),
    ("TV4 Play", 0x9C1A20, r"\btv4\b"),
    ("TV 2 Play", 0x6E1A8A, r"\btv ?2\b"),
    ("Ruutu", 0x0F6E66, r"\bruutu\b"),
    ("Strim", 0x3C2A8C, r"\bstrim\b"),
    ("VG+", 0x9C1414, r"^vg\+$"),
    ("Telia Play", 0x5A1A8A, r"\btelia\b"),
    ("Voyo", 0x1A4A9C, r"\bvoyo\b"),
    ("StarDustTV", 0x5C1A5C, r"\bstardust ?tv\b"),
    ("DramaBite", 0x8A2440, r"\bdramabite\b"),
    ("NetShort", 0x7A1A2A, r"\bnetshort\b"),
];
/// So many are shown in the order above; the others by how much they have.
pub(crate) const KNOWN: usize = 14;

static SAYS: LazyLock<Vec<crate::java::Rx>> = LazyLock::new(|| ALL.iter().map(|x| crate::java::Rx::new(x.2, true)).collect());
rx! { ANY = new(".", false); }

/// All of them; the numbers used elsewhere are places in this list.
pub fn streaming_apps() -> Vec<StreamingApp> {
    ALL.iter().map(|x| StreamingApp { name: x.0.into(), colour: x.1 }).collect()
}

pub(crate) fn name(i: usize) -> &'static str {
    ALL[i].0
}

/// Which one a category's or a mark's words mean. "hbo hulu apple tv" is three at once, so it says nothing about a title.
pub fn streaming_app(words: &str) -> Option<u8> {
    if !ANY.is_match(words) {
        return None;
    }
    let mut s = String::with_capacity(words.len());
    for c in words.chars() {
        match c {
            'ـ' | '✪' | '★' => {}
            c if is_space(c) || c == '-' || c == '_' => {
                if !s.ends_with(' ') {
                    s.push(' ');
                }
            }
            // The other ways to write these letters, which Java takes for the same.
            'İ' | 'ı' => s.push('i'),
            'ſ' => s.push('s'),
            '\u{212a}' => s.push('k'),
            // An accent on nothing is no part of a word.
            c if is_mark(c) && !s.ends_with(|x| is_letter_or_digit(x) || is_mark(x)) => s.push('\u{1}'),
            c => s.push(c),
        }
    }
    let s = trim(&s);
    let mut one = None;
    for (i, says) in SAYS.iter().enumerate() {
        if says.is_match(s) {
            if one.is_some() {
                return None;
            }
            one = Some(i as u8);
        }
    }
    one
}
