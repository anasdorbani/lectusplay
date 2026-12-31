//! Which programme is which: what a guide writes into its names, whether two are the same episode, and whether one is new.

use crate::types::{Airing, Rule};
pub use lectusplay_core::folder::same;

/// How long after its first showing an episode still counts as new.
const FRESH: i64 = 14 * 86_400_000;

/// The number of "S01E02", "S1 E2", "s01.e02" or "1x02", and where it stands.
pub fn numbers(s: &str) -> Option<(i32, i32, std::ops::Range<usize>)> {
    let b = s.as_bytes();
    let digits = |mut i: usize, most: usize| {
        let from = i;
        while i < b.len() && i - from < most && b[i].is_ascii_digit() {
            i += 1;
        }
        s.get(from..i).and_then(|x| x.parse::<i32>().ok()).map(|n| (n, i))
    };
    let free = |i: usize| i == 0 || !b[i - 1].is_ascii_alphanumeric();
    let ends = |i: usize| i >= b.len() || !b[i].is_ascii_alphanumeric();
    let skip = |mut i: usize| {
        while i < b.len() && b" ._-:,".contains(&b[i]) {
            i += 1;
        }
        i
    };
    for i in 0..b.len() {
        if !free(i) {
            continue;
        }
        if b[i] | 32 == b's'
            && let Some((season, j)) = digits(i + 1, 4)
        {
            let j = skip(j);
            if b.get(j).is_some_and(|c| c | 32 == b'e') {
                let k = if b.get(j + 1).is_some_and(|c| c | 32 == b'p') { j + 2 } else { j + 1 };
                if let Some((n, end)) = digits(skip(k), 4).filter(|x| ends(x.1)) {
                    return Some((season, n, i..end));
                }
            }
        }
        if let Some((season, j)) = digits(i, 2)
            && b.get(j) == Some(&b'x')
            && let Some((n, end)) = digits(j + 1, 3).filter(|x| x.1 - j > 2 && ends(x.1))
        {
            return Some((season, n, i..end));
        }
    }
    None
}

const NEW: [&str; 6] = ["ᴺᵉʷ", "ⁿᵉʷ", "ᴺᴱᵂ", "(new)", "[new]", "*new*"];
const OLD: [&str; 6] = ["(r)", "[r]", "(repeat)", "[repeat]", "(rpt)", "ᴿ"];

fn cut(t: &mut String, marks: &[&str]) -> bool {
    let mut any = false;
    for m in marks {
        // Small letters are as long as large ones for these marks.
        if let Some(i) = t.to_ascii_lowercase().find(&m.to_ascii_lowercase()) {
            t.replace_range(i..i + m.len(), " ");
            any = true;
        }
    }
    any
}

/// Takes out of the name of a programme what does not belong to it: "New: Harbour Tales S01E02 Fog ᴺᵉʷ".
pub fn tidy(a: &mut Airing) {
    let mut t = std::mem::take(&mut a.title);
    if cut(&mut t, &NEW) {
        a.new = Some(true);
    }
    if cut(&mut t, &OLD) && a.new.is_none() {
        a.new = Some(false);
    }
    if t.get(..5).is_some_and(|x| x.eq_ignore_ascii_case("new: ")) {
        t.drain(..5);
        a.new = Some(true);
    }
    if let Some((season, n, at)) = numbers(&t) {
        let clean = |s: &str| s.trim_matches(|c: char| c.is_whitespace() || "-:.,|()[]".contains(c)).to_string();
        let (name, sub) = (clean(&t[..at.start]), clean(&t[at.end..]));
        if !name.is_empty() {
            if a.number.is_none() {
                (a.season, a.number) = (Some(season), Some(n));
            }
            if a.sub.is_empty() {
                a.sub = sub;
            }
            t = name;
        }
    } else if a.number.is_none() {
        // Many guides have it only in the first or last words of the story, or in the name of the episode.
        let near = |s: &str| {
            let (first, last) = (s.chars().take(40).collect::<String>(), s.chars().rev().take(40).collect::<Vec<_>>().into_iter().rev().collect::<String>());
            numbers(&first).or_else(|| numbers(&last))
        };
        if let Some((season, n, _)) = near(&a.sub).or_else(|| near(&a.about)) {
            (a.season, a.number) = (Some(season), Some(n));
        }
    }
    a.title = t.split_whitespace().collect::<Vec<_>>().join(" ");
    if a.number == Some(0) && a.season.unwrap_or(0) == 0 {
        (a.season, a.number) = (None, None);
    }
}

/// Whether both are of one series.
pub fn series(a: &Airing, b: &Airing) -> bool {
    if a.sid == b.sid && !a.series.is_empty() && !b.series.is_empty() {
        return a.series == b.series;
    }
    let t = same(&a.title);
    // Names in letters that have no plain form are compared as they are.
    if t.is_empty() { !a.title.is_empty() && a.title == b.title } else { t == same(&b.title) }
}

/// What the guides say about whether these are the same episode of a series; none when they say too little.
pub fn told(a: &Airing, b: &Airing) -> Option<bool> {
    if let (Some(x), Some(y)) = (a.number, b.number)
        && a.season.is_some() == b.season.is_some()
    {
        return Some(x == y && a.season == b.season);
    }
    if a.sid == b.sid && !a.part.is_empty() && !b.part.is_empty() {
        return Some(a.part == b.part);
    }
    let both = |x: &str, y: &str, least: usize| {
        let (x, y) = (same(x), same(y));
        (x.len() >= least && y.len() >= least).then(|| x == y)
    };
    both(&a.sub, &b.sub, 1).or_else(|| both(&a.about, &b.about, 24))
}

pub fn episode(a: &Airing, b: &Airing) -> bool {
    // The same channel at the same time is the same, whatever a new guide calls it.
    a.sid == b.sid && a.channel == b.channel && a.start == b.start || told(a, b).unwrap_or(a.film && b.film)
}

/// Whether the guide marks what is new in this series: then all else is not.
pub fn marks<'a>(all: impl IntoIterator<Item = &'a Airing>) -> bool {
    all.into_iter().any(|a| a.new == Some(true))
}

pub fn is_new(a: &Airing, marked: bool) -> bool {
    if let Some(n) = a.new {
        return n;
    }
    let first = crate::guide::day(&a.date).unwrap_or(i64::MAX);
    !marked && a.start - first.min(a.start) < FRESH
}

/// Whether this showing is one that the rule of a series wants, but for whether it is new.
pub fn wanted(r: &Rule, a: &Airing, zone: &jiff::tz::TimeZone) -> bool {
    let of = &r.airing;
    let here = r.any_channel || a.sid == of.sid && a.channel == of.channel;
    here && series(of, a) && (!r.same_time || about(minute(of.start, zone), minute(a.start, zone)))
}

/// The minute of the day on the clock on the wall, so that summer time changes nothing.
fn minute(t: i64, zone: &jiff::tz::TimeZone) -> i32 {
    jiff::Timestamp::from_millisecond(t).map_or(0, |t| {
        let z = t.to_zoned(zone.clone());
        z.hour() as i32 * 60 + z.minute() as i32
    })
}
fn about(a: i32, b: i32) -> bool {
    let d = (a - b).rem_euclid(1440);
    d.min(1440 - d) <= 75
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(title: &str) -> Airing {
        let mut a = Airing { title: title.into(), ..Airing::default() };
        tidy(&mut a);
        a
    }

    #[test]
    fn names_of_guides() {
        let x = a("New: Harbour Tales S01E02 - Fog");
        assert_eq!((x.title.as_str(), x.sub.as_str(), x.season, x.number, x.new), ("Harbour Tales", "Fog", Some(1), Some(2), Some(true)));
        let x = a("Harbour Tales ᴺᵉʷ");
        assert_eq!((x.title.as_str(), x.new, x.number), ("Harbour Tales", Some(true), None));
        assert_eq!(a("Harbour News (R)").new, Some(false));
        assert_eq!(a("Harbour Tales 2x05").number, Some(5));
        for plain in ["The 39 Steps", "S1mple", "Apollo 13x", "1984", "Été", "", "S", "s1e", "ᴺᵉ"] {
            assert_eq!((a(plain).title.as_str(), a(plain).number), (plain, None));
        }
        let mut x = Airing { title: "Tales".into(), about: "S3 Ep12 The lamp goes out.".into(), ..Airing::default() };
        tidy(&mut x);
        assert_eq!((x.season, x.number), (Some(3), Some(12)));
    }

    #[test]
    fn the_same_episode() {
        let of = |s: Option<i32>, n: Option<i32>, sub: &str, about: &str| Airing {
            title: "Tales".into(),
            season: s,
            number: n,
            sub: sub.into(),
            about: about.into(),
            start: 5,
            channel: sub.into(),
            ..Airing::default()
        };
        let long = "The lamp goes out, and nobody knows why it did.";
        assert_eq!(told(&of(Some(1), Some(2), "Fog", ""), &of(Some(1), Some(2), "FOG!", "")), Some(true));
        assert_eq!(told(&of(Some(1), Some(2), "Fog", ""), &of(Some(2), Some(2), "Fog", "")), Some(false));
        assert_eq!(told(&of(Some(1), Some(2), "Fog", ""), &of(None, None, "Fog", "")), Some(true));
        assert_eq!(told(&of(None, None, "", long), &of(None, None, "", long)), Some(true));
        assert_eq!(told(&of(None, None, "", "News."), &of(None, None, "", "News.")), None);
        assert_eq!(told(&of(None, None, "Fog", long), &of(None, None, "Storm", long)), Some(false));
    }

    #[test]
    fn new_or_not() {
        let day = 86_400_000;
        let x = |new, date: &str| Airing { start: crate::guide::day("2026-12-31").unwrap() + day / 2, new, date: date.into(), ..Airing::default() };
        assert!(is_new(&x(None, ""), false) && !is_new(&x(None, ""), true));
        assert!(is_new(&x(None, "2026-12-30"), false) && !is_new(&x(None, "2024-05-01"), false));
        assert!(is_new(&x(Some(true), "2024-05-01"), true) && !is_new(&x(Some(false), ""), false));
    }
}
