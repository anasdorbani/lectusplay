//! What is on the other server, in one form for all three kinds of it.

use lectusplay_library::FolderKind;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Jellyfin,
    Emby,
    Plex,
}
impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Jellyfin => "Jellyfin",
            Kind::Emby => "Emby",
            Kind::Plex => "Plex",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum What {
    #[default]
    Film,
    Show,
    Episode,
    /// Somebody's own video.
    Video,
    Song,
    Channel,
    /// A season, a person, an album: LectusPlay has no place for it in a list.
    Other,
}

/// All that helps to find a title in LectusPlay.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Wanted {
    pub what: What,
    pub name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub original: String,
    /// 0 when nobody knows.
    pub year: i32,
    /// "imdb", "tmdb", "tvdb"
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub ids: BTreeMap<String, String>,
    /// Its file inside the folder of the library there, with "/". Never more, as what is above it is nobody's business.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub way: String,
    /// In bytes, 0 when it was not asked.
    pub size: u64,
    /// The show of an episode.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub show: Option<Box<Wanted>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub season: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub number: Option<i32>,
    /// The last one of several episodes in one file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last: Option<i32>,
    /// "2024-05-03"
    #[serde(skip_serializing_if = "String::is_empty")]
    pub date: String,
}

/// A title as one person has it there.
#[derive(Clone, Debug, Default)]
pub struct Theirs {
    pub id: String,
    pub wanted: Wanted,
    /// The number of its show there.
    pub show_id: String,
    /// When it came into the library there. Milliseconds since 1970, as `when`.
    pub added: i64,
    pub when: i64,
    /// Seconds.
    pub pos: i64,
    pub len: i64,
    pub done: bool,
    pub loved: bool,
    /// 0 to 10.
    pub stars: Option<f32>,
}

/// A playlist or a collection, without what is in it.
#[derive(Clone, Debug, Default)]
pub struct Bunch {
    pub id: String,
    pub name: String,
    pub about: String,
    /// When something was last added to it, 0 when the server does not say.
    pub when: i64,
    /// This person may delete it.
    pub own: bool,
    /// The number of the set at TMDB.
    pub set: String,
    pub picture: bool,
}

/// What was changed by hand, as `PUT /v1/library/item/<id>` takes it.
#[derive(Clone, Debug, Default)]
pub struct Changed {
    pub title: Theirs,
    pub change: serde_json::Map<String, serde_json::Value>,
    pub picture: bool,
}

/// One piece of a long list.
#[derive(Debug)]
pub struct Page<T> {
    pub items: Vec<T>,
    /// Where the next one begins.
    pub next: Option<u64>,
    /// How much of the list is behind, 0 to 1.
    pub share: f32,
    /// So many could not be read.
    pub bad: usize,
}
impl<T> Default for Page<T> {
    fn default() -> Self {
        Page { items: vec![], next: None, share: 1., bad: 0 }
    }
}
impl<T> Page<T> {
    pub(crate) fn map<U>(self, f: impl FnMut(T) -> Option<U>) -> Page<U> {
        Page { items: self.items.into_iter().filter_map(f).collect(), next: self.next, share: self.share, bad: self.bad }
    }
}

/// What somebody may see there.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Limits {
    /// The highest age: 0, 7, 12, 16 or 18.
    pub age: Option<u8>,
    /// Titles without an age are hidden.
    pub known_only: bool,
    /// The libraries they may see, by their numbers there; None for all.
    pub folders: Option<Vec<String>>,
    /// Limits there that LectusPlay cannot take over.
    pub more: bool,
}
impl Limits {
    pub fn any(&self) -> bool {
        self.age.is_some() || self.known_only || self.folders.is_some()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Person {
    /// Their number there.
    pub id: String,
    /// "" when the server only says a number.
    pub name: String,
    pub admin: bool,
    /// May not sign in there any more.
    pub off: bool,
    pub picture: bool,
    pub limits: Limits,
    pub films: u64,
    pub episodes: u64,
    /// The last thing they saw, for somebody without a name.
    pub last: String,
    /// Only what was seen can be read for them (Plex).
    pub seen_only: bool,
}

/// A library there.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Shelves {
    pub id: String,
    /// Another number it goes by (Emby).
    #[serde(skip)]
    pub other: String,
    pub name: String,
    /// None for what LectusPlay has no folder for.
    pub kind: Option<FolderKind>,
    pub paths: Vec<String>,
}

/// The way of a file inside the library it lies in; its last three parts when that is not known.
pub fn way_of(path: &str, roots: &[String]) -> String {
    let path = path.replace('\\', "/");
    let inside = roots.iter().filter_map(|r| path.strip_prefix(r.trim_end_matches('/'))?.strip_prefix('/')).min_by_key(|x| x.len());
    if let Some(x) = inside.filter(|x| !x.is_empty()) {
        return x.into();
    }
    let l: Vec<&str> = path.split('/').filter(|x| !x.is_empty()).collect();
    l[l.len().saturating_sub(3)..].join("/")
}

/// Milliseconds since 1970 of "2024-05-03T19:12:33.1234567Z"; 0 for what is not a time. Emby leaves the "Z" out at times.
pub fn time(s: &str) -> i64 {
    let n = |a: usize, b: usize| s.get(a..b).filter(|x| x.bytes().all(|c| c.is_ascii_digit())).and_then(|x| x.parse::<i64>().ok());
    let (Some(y), Some(m), Some(d)) = (n(0, 4), n(5, 7), n(8, 10)) else { return 0 };
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) || y < 1971 {
        return 0;
    }
    // Days of the civil calendar, with March as the first month.
    let (y, m) = if m > 2 { (y, m - 3) } else { (y - 1, m + 9) };
    let (era, yoe) = (y / 400, y % 400);
    let days = era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + (153 * m + 2) / 5 + d - 1 - 719_468;
    let (h, mi, se) = (n(11, 13).unwrap_or(0), n(14, 16).unwrap_or(0), n(17, 19).unwrap_or(0));
    let frac: String = s.get(19..).and_then(|x| x.strip_prefix('.')).unwrap_or("").chars().take_while(char::is_ascii_digit).chain("000".chars()).take(3).collect();
    let rest = s.get(19..).unwrap_or("").trim_start_matches('.').trim_start_matches(|c: char| c.is_ascii_digit());
    let away = match (rest.get(..1), rest.get(1..3).and_then(|x| x.parse::<i64>().ok()), rest.get(4..6).and_then(|x| x.parse::<i64>().ok())) {
        (Some(sign @ ("+" | "-")), Some(h), m) => (h * 60 + m.unwrap_or(0)) * if sign == "+" { 1 } else { -1 },
        _ => 0,
    };
    ((days * 24 + h) * 60 + mi - away) * 60_000 + se * 1000 + frac.parse::<i64>().unwrap_or(0)
}

/// "Nosferatu (1922)" and 1922: a server that knows nothing about a film calls it as its file.
pub fn tidy(name: &str, year: &mut i32) -> String {
    if let Some((n, y)) = name.trim().strip_suffix(')').and_then(|x| x.rsplit_once(" ("))
        && let Some(y) = y.parse::<i32>().ok().filter(|y| y.to_string().len() == 4 && (*year == 0 || *y == *year))
    {
        *year = y;
        return n.trim().into();
    }
    name.trim().into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times() {
        assert_eq!(time("2024-05-03T19:12:33.0000000Z"), 1_714_763_553_000);
        assert_eq!(time("2024-05-03T19:12:33.125"), 1_714_763_553_125);
        assert_eq!(time("2024-05-03T21:12:33+02:00"), 1_714_763_553_000);
        assert_eq!(time("2024-02-29"), 1_709_164_800_000);
        for x in ["", "0001-01-01T00:00:00.0000000Z", "2024-13-01", "yesterday", "2024-é5-03"] {
            assert_eq!(time(x), 0, "{x}");
        }
    }

    #[test]
    fn ways() {
        let roots = ["/media/films/".to_string(), "/media".into(), "D:/Films".into()];
        assert_eq!(way_of("/media/films/A (1920)/A.mkv", &roots), "A (1920)/A.mkv");
        assert_eq!(way_of("D:\\Films\\A\\A.mkv", &roots), "A/A.mkv");
        assert_eq!(way_of("/home/somebody/private/x/A/A.mkv", &roots), "x/A/A.mkv");
        assert_eq!(way_of("", &roots), "");
    }

    #[test]
    fn names() {
        let mut y = 0;
        assert_eq!((tidy("Nosferatu (1922)", &mut y), y), ("Nosferatu".into(), 1922));
        let mut y = 1999;
        assert_eq!((tidy("The Lamp (1922)", &mut y), y), ("The Lamp (1922)".into(), 1999));
        assert_eq!(tidy("Bench (Part 2)", &mut y), "Bench (Part 2)");
    }
}
