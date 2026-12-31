//! Where the intro and the credits are: chapters that are called so, the same sound in several episodes of a season, and white words on black at the end. Better none than a wrong one.

use crate::sound::{Print, STEP_MS, listen, same, secs};
use crate::tools::{ffmpeg, input, pour};
use crate::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub(crate) const STOPPED: &str = "Stopped.";

/// A place in a film, in ms.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Found {
    /// "intro", "recap", "credits", "preview", "advert".
    pub kind: String,
    pub from: u64,
    pub to: u64,
    /// 1: the file says so itself.
    pub sure: f32,
}

const MIN: u64 = 60_000;
/// Shorter ones are the signs of studios; longer ones are the same episode twice.
const INTRO: (u64, u64) = (15_000, 3 * MIN);
const CREDITS: (u64, u64) = (15_000, 6 * MIN);
/// Each episode is compared with so many before it and behind it: a show may change its intro.
const NEAR: usize = 6;

/// What chapters with a name say.
pub fn named_marks(i: &Inside) -> Vec<Found> {
    let what = |n: &str| {
        let n = n.trim().to_lowercase();
        Some(match n.trim_end_matches(|c: char| c.is_ascii_digit() || c == ' ') {
            "intro" | "introduction" | "opening" | "opening credits" | "opening titles" | "main titles" | "op" | "title sequence" => "intro",
            "recap" | "previously" | "previously on" | "last time" => "recap",
            "credits" | "end credits" | "closing credits" | "ending" | "ed" | "outro" | "end titles" => "credits",
            "preview" | "next time" | "next episode" | "next" => "preview",
            "advert" | "adverts" | "advertisement" | "commercial" | "commercials" => "advert",
            _ => return None,
        })
    };
    let end = |n: usize| i.chapters.get(n + 1).map_or(i.ms, |c| c.ms);
    i.chapters.iter().enumerate().filter_map(|(n, c)| Some(Found { kind: what(&c.name)?.into(), from: c.ms, to: end(n), sure: 1. })).filter(|m| m.to > m.from + 1000).collect()
}

/// What was read out of one file. Kept, it saves hearing a whole season again for one new episode.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Heard {
    /// Which of its sounds.
    pub sound: u32,
    pub first: Option<Print>,
    pub last: Option<Print>,
    pub written: Option<Vec<Found>>,
}

/// The episodes of one season in their order, or a single film. One after the other, and only with what others leave over. An error means that this file could not be read (or that `cancel` said so), an empty list that there is nothing to find.
pub fn find_marks(t: &Tools, l: &[(PathBuf, Inside)], cancel: &dyn Fn() -> bool) -> Vec<Result<Vec<Found>, String>> {
    find_more(t, l, &mut vec![Heard::default(); l.len()], &mut |_, _| {}, cancel)
}

/// The same with what is known of each already; `keep` gets what is new at once, so nothing is lost when it is stopped.
pub(crate) fn find_more(t: &Tools, l: &[(PathBuf, Inside)], had: &mut [Heard], keep: &mut dyn FnMut(usize, &Heard), cancel: &dyn Fn() -> bool) -> Vec<Result<Vec<Found>, String>> {
    let mut o: Vec<Result<Vec<Found>, String>> = l.iter().map(|(_, i)| Ok(named_marks(i))).collect();
    let has = |m: &Result<Vec<Found>, String>, kind: &str| m.as_ref().map_or(true, |m| m.iter().any(|m| m.kind == kind));
    if l.len() > 1 {
        let language = spoken(l);
        for (kind, bounds) in [("intro", INTRO), ("credits", CREDITS)] {
            if o.iter().all(|m| has(m, kind)) {
                continue;
            }
            let places: Vec<(u64, u64)> = l.iter().map(|(_, i)| if kind == "intro" { first(i.ms) } else { last(i.ms) }).collect();
            let mut prints: Vec<Print> = Vec::new();
            for (n, (p, i)) in l.iter().enumerate() {
                let Some(sound) = sound(i, &language) else {
                    prints.push(Print::new());
                    continue;
                };
                let h = &mut had[n];
                if h.sound != sound {
                    (h.sound, h.first, h.last) = (sound, None, None);
                }
                let place = if kind == "intro" { &mut h.first } else { &mut h.last };
                if place.is_none() && o[n].is_ok() {
                    match listen(t, p, sound, places[n].0, places[n].1, cancel) {
                        Ok(x) => {
                            *place = Some(x);
                            keep(n, h);
                        }
                        Err(e) => o[n] = Err(e),
                    }
                }
                let h = &had[n];
                prints.push(if kind == "intro" { &h.first } else { &h.last }.clone().unwrap_or_default());
            }
            let found = agreed(&prints, &places, bounds, cancel);
            if cancel() {
                break;
            }
            for (n, m) in found.into_iter().enumerate() {
                if has(&o[n], kind) {
                    continue;
                }
                let (Some((from, to, sure)), Ok(o)) = (m, &mut o[n]) else { continue };
                let i = &l[n].1;
                let (from, mut to) = (near_chapter(i, from), near_chapter(i, to));
                if kind == "credits" && i.ms.saturating_sub(to) < 20_000 {
                    to = i.ms;
                }
                o.push(Found { kind: kind.into(), from: if from < 1000 { 0 } else { from }, to, sure });
            }
        }
    }
    for (n, (p, i)) in l.iter().enumerate() {
        if cancel() {
            o[n] = Err(STOPPED.into());
        }
        if !has(&o[n], "credits") {
            if had[n].written.is_none() {
                match written(t, p, i, cancel) {
                    Ok(x) => {
                        had[n].written = Some(x);
                        keep(n, &had[n]);
                    }
                    Err(e) => o[n] = Err(e),
                }
            }
            if let (Ok(o), Some(x)) = (&mut o[n], &had[n].written) {
                o.extend(x.iter().cloned());
            }
        }
        if let Ok(o) = &mut o[n] {
            o.sort_by_key(|m| (m.from, m.to));
        }
    }
    o
}

/// Where an intro can be: in the first quarter, at least five and at most ten minutes, never behind the middle.
fn first(ms: u64) -> (u64, u64) {
    (0, (ms / 4).clamp(5 * MIN, 10 * MIN).min(ms / 2))
}
fn last(ms: u64) -> (u64, u64) {
    let long = (ms / 4).clamp(4 * MIN, 8 * MIN).min(ms / 2);
    (ms - long, long)
}

/// The language that most of them have: others have another voice over the same music.
fn spoken(l: &[(PathBuf, Inside)]) -> String {
    let mut count: HashMap<&str, usize> = HashMap::new();
    for (_, i) in l {
        let mut own: Vec<&str> = i.of(What::Audio).filter(|s| !s.comment).map(|s| s.language.as_str()).collect();
        own.sort_unstable();
        own.dedup();
        own.into_iter().for_each(|s| *count.entry(s).or_default() += 1);
    }
    count.into_iter().max_by_key(|(s, n)| (*n, *s)).map_or("", |x| x.0).into()
}

fn sound(i: &Inside, language: &str) -> Option<u32> {
    let all = || i.of(What::Audio).filter(|s| !s.comment);
    // One that is too short has nothing to skip.
    all().find(|s| s.language == language).or(all().next()).filter(|_| i.ms >= 2 * MIN).map(|s| s.index)
}

/// For each the place that several others have too, whatever their own time for it is.
fn agreed(l: &[Print], places: &[(u64, u64)], (least, most): (u64, u64), cancel: &dyn Fn() -> bool) -> Vec<Option<(u64, u64, f32)>> {
    // By episode: from, to, and which other one says it.
    let mut said: Vec<Vec<(u64, u64, usize)>> = vec![Vec::new(); l.len()];
    // The first bits of a sound compare with what was before, and the last look ahead.
    let ms = |n: usize, long: usize| ((n as u64).saturating_sub(3) * STEP_MS, (n + long) as u64 * STEP_MS + 125);
    for a in 0..l.len() {
        for b in a + 1..l.len().min(a + 1 + NEAR) {
            if cancel() {
                return vec![None; l.len()];
            }
            let both = same(&l[a], &l[b], ((least - 1000) / STEP_MS) as usize);
            // The same episode twice, as in 1080p and in 4K, says nothing.
            if both.iter().any(|s| s.long * 3 >= l[a].len().min(l[b].len()) * 2) {
                continue;
            }
            for s in both {
                let (x, y) = (ms(s.a, s.long), ms(s.b, s.long));
                if (least..=most).contains(&(x.1 - x.0)) {
                    said[a].push((x.0, x.1, b));
                    said[b].push((y.0, y.1, a));
                }
            }
        }
    }
    // Two alone only have each other. Of more, three have to have it.
    let votes = if l.len() == 2 { 1 } else { 2 };
    let like = |a: &(u64, u64, usize), b: &(u64, u64, usize)| {
        let both = a.1.min(b.1).saturating_sub(a.0.max(b.0));
        both * 4 >= (a.1.max(b.1) - a.0.min(b.0)) * 3
    };
    said.iter()
        .zip(places)
        .map(|(own, (at, long))| {
            let best = own.iter().map(|c| own.iter().filter(|o| like(c, o)).collect::<Vec<_>>()).max_by_key(|g| (others(g), g.iter().map(|x| x.1 - x.0).sum::<u64>() / g.len() as u64))?;
            let n = others(&best);
            let (from, to) = (middle(best.iter().map(|x| x.0)), middle(best.iter().map(|x| x.1)));
            // At the edge of what was heard it may go on.
            let cut = if *at == 0 { to + 2000 > *long } else { from < 2000 };
            (n >= votes && !cut && (l.len() > 2 || to - from >= least + 5000)).then(|| (at + from, at + to, if votes == 1 { 0.6 } else { (0.6 + 0.1 * n as f32).min(0.95) }))
        })
        .collect()
}

fn others(l: &[&(u64, u64, usize)]) -> usize {
    let mut o: Vec<usize> = l.iter().map(|x| x.2).collect();
    o.sort_unstable();
    o.dedup();
    o.len()
}
fn middle(l: impl Iterator<Item = u64>) -> u64 {
    let mut l: Vec<u64> = l.collect();
    l.sort_unstable();
    l.get(l.len() / 2).copied().unwrap_or(0)
}

/// Chapters without a name still begin where something begins.
fn near_chapter(i: &Inside, at: u64) -> u64 {
    i.chapters.iter().map(|c| c.ms).filter(|c| c.abs_diff(at) <= 1500).min_by_key(|c| c.abs_diff(at)).unwrap_or(at)
}

// ---- words on black

const SIZE: (usize, usize) = (320, 180);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Seen {
    Words,
    Black,
    Other,
}

/// Even black with thin bright things on it, in several lines: close lines of words leave little more than half of it black. A scene at night is dark but never even.
fn seen(b: &[u8]) -> Seen {
    let mut count = [0usize; 256];
    b.iter().for_each(|x| count[*x as usize] += 1);
    let ground = (0..40).max_by_key(|n| count[*n]).unwrap_or(0);
    let even: usize = count[ground.saturating_sub(4)..=ground + 4].iter().sum();
    let bright: usize = count[ground + 40..].iter().sum();
    if even * 1000 >= b.len() * 997 {
        return Seen::Black;
    }
    let edges = |l: &[u8]| l.windows(2).filter(|w| (w[0] as usize > ground + 40) != (w[1] as usize > ground + 40)).count();
    let lines = b.as_chunks::<{ SIZE.0 }>().0.iter().filter(|l| edges(*l) >= 6).count();
    if even * 20 >= b.len() * 11 && bright * 500 >= b.len() && bright * 20 <= b.len() * 7 && lines >= 4 { Seen::Words } else { Seen::Other }
}

/// What is seen from `from` on, `rate` times a second. Once a second only the key frames are read, which is quick.
fn look(t: &Tools, p: &Path, s: &Stream, from: u64, long: u64, rate: u32, cancel: &dyn Fn() -> bool) -> Result<Vec<Seen>, String> {
    let mut c = ffmpeg(t, true);
    if rate == 1 {
        c.args(["-skip_frame", "nokey"]);
    }
    c.args(["-threads", "2", "-ss", &secs(from), "-t", &secs(long), "-an", "-sn", "-dn"]).args(input(p));
    let how = format!("fps={rate}:start_time=0:round=near,scale={}:{}:flags=area,format=gray", SIZE.0, SIZE.1);
    c.args(["-map", &format!("0:{}", s.index), "-vf", &how, "-f", "rawvideo", "pipe:1"]);
    let (mut b, mut o) = (Vec::new(), Vec::new());
    pour(&mut c, Duration::from_secs(1800), cancel, &mut |x| {
        b.extend_from_slice(x);
        let whole = b.len() / (SIZE.0 * SIZE.1) * (SIZE.0 * SIZE.1);
        o.extend(b[..whole].as_chunks::<{ SIZE.0 * SIZE.1 }>().0.iter().map(|x| seen(x)));
        b.drain(..whole);
        Ok(())
    })?;
    Ok(o)
}

/// Runs of words, from and to. A scene of up to ten seconds between them belongs to it.
fn runs(l: &[Seen], least: usize) -> Vec<(usize, usize)> {
    let mut o = Vec::new();
    let (mut from, mut to, mut words, mut other) = (0, 0, 0, 0);
    for (n, s) in l.iter().chain([&Seen::Other; 11]).enumerate() {
        match s {
            Seen::Words => {
                if words == 0 {
                    from = n;
                }
                (words, to, other) = (words + 1, n + 1, 0);
            }
            Seen::Black => {}
            Seen::Other => other += 1,
        }
        if other > 10 || n >= to + 20 {
            if words > 0 && to - from >= least && words * 10 >= (to - from) * 6 {
                o.push((from, to));
            }
            (words, other) = (0, 0);
        }
    }
    o
}

/// Credits by the pictures. When a scene comes between them there are two.
fn written(t: &Tools, p: &Path, i: &Inside, cancel: &dyn Fn() -> bool) -> Result<Vec<Found>, String> {
    let Some(s) = i.picture().filter(|_| i.ms >= 2 * MIN) else { return Ok(Vec::new()) };
    let film = i.ms >= 60 * MIN;
    let long = (i.ms / 4).clamp(3 * MIN, if film { 15 } else { 5 } * MIN).min(i.ms / 2);
    let start = i.ms - long;
    let l = runs(&look(t, p, s, start, long, 1, cancel)?, if film { 45 } else { 20 });
    // The last ones go to the end, but for a scene behind them.
    if l.first().is_none_or(|r| r.0 == 0) || l.last().is_none_or(|r| (r.1 as u64) * 1000 + 4 * MIN < long) {
        return Ok(Vec::new());
    }
    let mut o = Vec::new();
    for (from, to) in l {
        let (from, to) = (start + from as u64 * 1000, start + to as u64 * 1000);
        // Now every picture around both ends, so that nothing of a scene behind it is lost.
        let near = |at: u64| Ok::<_, String>((at, look(t, p, s, at, 16_000, 4, cancel)?));
        let (at, l) = near(from.saturating_sub(12_000))?;
        let plain = l.iter().rposition(|s| *s == Seen::Other).map_or(0, |n| n + 1);
        let from = l.iter().skip(plain).position(|s| *s == Seen::Words).map_or(from, |n| at + (plain + n) as u64 * 250);
        let to = if i.ms.saturating_sub(to) < 20_000 {
            i.ms
        } else {
            let (at, l) = near(to.saturating_sub(12_000))?;
            l.iter().rposition(|s| *s == Seen::Words).map_or(to, |n| at + (n as u64 + 1) * 250)
        };
        o.push(Found { kind: "credits".into(), from: near_chapter(i, from), to: near_chapter(i, to), sure: 0.7 });
    }
    Ok(o)
}

#[cfg(test)]
#[path = "marks_tests.rs"]
pub(crate) mod tests;
