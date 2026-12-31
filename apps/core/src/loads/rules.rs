//! What may stay and what goes, without looking at any clock or disk.

use super::item::One;
use super::{LoadFollow, LoadOf};
use crate::records::{Json, map, number, text};
use crate::{Episode, Kind};

/// What the owner of the device wants.
#[derive(Clone, Debug, PartialEq)]
pub struct LoadRules {
    /// Never over a connection that costs.
    pub wifi_only: bool,
    /// No more than so many GB in all; 0 for as many as there is room.
    pub most_gb: u32,
    /// The size that was chosen the first time.
    pub size: super::LoadSize,
    /// Films and episodes go when whoever wanted them has seen them. For episodes that come by themselves the show has its own word.
    pub seen_go: bool,
    /// After so many days here a film goes, seen or not; 0 for never.
    pub days: u32,
}
impl Default for LoadRules {
    fn default() -> LoadRules {
        LoadRules { wifi_only: true, most_gb: 0, size: Default::default(), seen_go: true, days: 0 }
    }
}
impl LoadRules {
    pub(super) fn json(&self) -> Json {
        map([("wifi_only", Json::Bool(self.wifi_only)), ("most_gb", number(self.most_gb)), ("size", text(self.size.word())), ("seen_go", Json::Bool(self.seen_go)), ("days", number(self.days))])
    }
    pub(super) fn read(j: &Json) -> LoadRules {
        let n = |k: &str| j.int(k).and_then(|n| u32::try_from(n).ok()).unwrap_or(0);
        LoadRules { wifi_only: j.yes("wifi_only"), most_gb: n("most_gb"), size: super::LoadSize::read(j.str("size")), seen_go: j.yes("seen_go"), days: n("days") }
    }
}

/// How far somebody is in a film.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LoadPlace {
    /// Seconds.
    pub pos: i64,
    pub len: i64,
    pub done: bool,
    /// Milliseconds since 1970.
    pub at: i64,
}

/// The device itself needs some room, too.
pub(super) const SPARE: u64 = 1_000_000_000;
const GB: u64 = 1_000_000_000;
const DAY: i64 = 86_400_000;
/// Somebody may have pressed the wrong button.
const SURE: i64 = 10 * 60_000;

/// Whether `bytes` more fit beside the `used` ones: "limit" when the owner does not want so many, "full" when there is no room.
pub(super) fn fits(r: &LoadRules, used: u64, bytes: u64, free: Option<u64>) -> Result<(), &'static str> {
    if r.most_gb > 0 && used.saturating_add(bytes) > r.most_gb as u64 * GB {
        return Err("limit");
    }
    if free.is_some_and(|f| f < bytes.saturating_add(SPARE)) { Err("full") } else { Ok(()) }
}

/// Whether it is time that this one goes for this person.
pub(super) fn is_over(r: &LoadRules, o: &One, follow: Option<&LoadFollow>, since: i64, place: Option<LoadPlace>, now: i64) -> bool {
    if o.of.song.is_some() {
        return false;
    }
    if o.here > 0 && r.days > 0 && now - o.here > r.days as i64 * DAY {
        return true;
    }
    let goes = follow.map_or(r.seen_go, |f| f.seen_go);
    // One that was wanted again after it was seen stays until it is seen again.
    goes && place.is_some_and(|p| p.done && p.at > since && now - p.at > SURE)
}

/// The episodes somebody will want next: from the one they are in, or the one after the last they saw. `place` says how far they are in one.
pub(super) fn next<'a>(all: &'a [Episode], first: &str, count: usize, place: impl Fn(&Episode) -> Option<LoadPlace>) -> Vec<&'a Episode> {
    let last = all.iter().enumerate().filter_map(|(n, e)| place(e).filter(|p| p.done || p.pos > 0).map(|p| (p.at, n, p.done))).max();
    let from = match last {
        Some((_, n, done)) => n + done as usize,
        None => all.iter().position(|e| !first.is_empty() && e.id == first).or_else(|| all.iter().position(|e| e.season > 0)).unwrap_or(0),
    };
    // Specials come last in the list: nobody means them when the last season ends.
    let special = all.get(from).is_some_and(|e| e.season == 0) && last.is_some_and(|l| all[l.1].season > 0);
    let some = all.get(from..).unwrap_or(&[]).iter().filter(|e| e.season > 0 || !special).filter(|e| !place(e).is_some_and(|p| p.done));
    some.take(count).collect()
}

pub(super) fn of_episode(show: &LoadOf, e: &Episode) -> LoadOf {
    LoadOf { kind: Kind::Series, episode: Some(super::LoadEpisode { season: e.season, number: e.number, id: e.id.clone(), name: e.title.clone() }), ..show.clone() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn show() -> Vec<Episode> {
        let e = |season, number| Episode { id: format!("{season}x{number}"), season, number, ..Episode::default() };
        vec![e(1, 1), e(1, 2), e(1, 3), e(2, 1), e(2, 2), e(0, 1)]
    }
    fn ids(first: &str, count: usize, seen: &[(&str, bool, i64)]) -> Vec<String> {
        let place = |e: &Episode| seen.iter().find(|s| s.0 == e.id).map(|s| LoadPlace { pos: 60, len: 1200, done: s.1, at: s.2 });
        next(&show(), first, count, place).into_iter().map(|e| e.id.clone()).collect()
    }

    #[test]
    fn which_come_next() {
        assert_eq!(ids("", 3, &[]), ["1x1", "1x2", "1x3"]);
        assert_eq!(ids("1x3", 2, &[]), ["1x3", "2x1"]);
        assert_eq!(ids("1x3", 2, &[("1x1", true, 5)]), ["1x2", "1x3"], "what was seen says more");
        assert_eq!(ids("", 2, &[("1x1", true, 5), ("1x2", false, 9)]), ["1x2", "1x3"]);
        assert_eq!(ids("", 2, &[("2x1", true, 5), ("1x1", true, 9)]), ["1x2", "1x3"], "the last one counts, not the highest");
        assert_eq!(ids("", 3, &[("1x2", true, 5), ("1x1", true, 9)]), ["1x3", "2x1", "2x2"]);
        assert_eq!(ids("", 3, &[("2x2", true, 9)]), [""; 0], "the specials are not the end of it");
        assert_eq!(ids("0x1", 3, &[]), ["0x1"]);
    }

    #[test]
    fn what_goes() {
        let r = LoadRules::default();
        let o = One { here: 1000, ..One::default() };
        let seen = |at| Some(LoadPlace { done: true, at, ..LoadPlace::default() });
        let m = 60_000;
        assert!(is_over(&r, &o, None, 0, seen(m), 20 * m));
        assert!(!is_over(&r, &o, None, 0, seen(m), 5 * m), "it may have been a mistake");
        assert!(!is_over(&r, &o, None, 2 * m, seen(m), 20 * m), "wanted again after it was seen");
        assert!(!is_over(&r, &o, None, 0, Some(LoadPlace { pos: 900, at: m, ..LoadPlace::default() }), 20 * m));
        let f = LoadFollow { seen_go: false, ..LoadFollow::default() };
        assert!(!is_over(&r, &o, Some(&f), 0, seen(m), 20 * m));
        let r = LoadRules { days: 7, ..r };
        assert!(is_over(&r, &o, Some(&f), 0, None, 8 * DAY) && !is_over(&r, &o, None, 0, None, 6 * DAY));
        assert!(!is_over(&r, &One::default(), None, 0, None, 80 * DAY), "it is not here yet");
    }

    #[test]
    fn room() {
        let r = LoadRules { most_gb: 10, ..LoadRules::default() };
        assert_eq!(fits(&r, 8 * GB, 2 * GB, None), Ok(()));
        assert_eq!(fits(&r, 8 * GB, 2 * GB + 1, None), Err("limit"));
        assert_eq!(fits(&r, 0, 2 * GB, Some(2 * GB)), Err("full"));
        assert_eq!(fits(&LoadRules::default(), u64::MAX, 1, Some(GB + 1)), Ok(()));
        assert_eq!(LoadRules::read(&r.json()), r);
    }
}
