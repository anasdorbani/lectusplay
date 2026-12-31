//! Who watches now, and what was watched: by day and person, for a year, only for admins. A person can be left out; then nothing of theirs is kept.
//! It comes from what players say while they play, and from the records of places, which the apps bring anyway.

use super::copies::write_whole;
use super::{held, random};
use crate::keep::hex;
use crate::records::Json;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan, Zoned};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs::{self, OpenOptions};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// A player that says nothing for so long is gone, in milliseconds.
const GONE: i64 = 120_000;
/// Whoever goes on with the same within this time still sits there.
const REST: i64 = 600_000;
/// Seconds that somebody has to watch before it counts, and after which it is written again.
const COUNTS: i64 = 60;
const AGAIN: i64 = 300;
const DAY: i64 = 86_400_000;
const DAYS: i64 = 366;

/// What somebody plays.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Play {
    pub who: String,
    /// The film, the show or the channel; `sub` is the episode ("S1 E2 First light") or what is on.
    pub name: String,
    pub sub: String,
    /// "1x2" of an episode, to know it again however it is called.
    pub number: String,
    pub live: bool,
    /// "direct", "sound" or "converted"; "" when nobody said it.
    pub way: String,
    /// Seconds.
    pub at: i64,
    pub length: i64,
    pub paused: bool,
}
impl Play {
    fn same(&self, o: &Play) -> bool {
        self.who == o.who && self.number == o.number && self.live == o.live && self.name.to_lowercase() == o.name.to_lowercase()
    }
}

struct Sitting {
    id: String,
    device: String,
    play: Play,
    from: i64,
    last: i64,
    secs: i64,
    /// So much of it is in the file.
    kept: i64,
    /// The player says itself what it does; a record adds nothing to that.
    said: bool,
    over: bool,
}

/// A line of the file. A later one with the same `id` counts instead.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Line {
    id: String,
    who: String,
    device: String,
    name: String,
    sub: String,
    live: bool,
    from: i64,
    secs: i64,
}

#[derive(Default)]
struct All {
    off: BTreeSet<String>,
    now: Vec<Sitting>,
    /// The last place of each title, by the hash of its key: when, and where in seconds.
    places: HashMap<u64, (i64, i64)>,
}
pub struct Watched {
    dir: PathBuf,
    all: Mutex<All>,
}

fn day_of(t: i64) -> Date {
    Timestamp::from_millisecond(t).unwrap_or_default().to_zoned(TimeZone::system()).date()
}
fn number_of(k: &str) -> u64 {
    let mut h = DefaultHasher::new();
    k.hash(&mut h);
    h.finish()
}

impl Watched {
    pub fn open(data: &Path) -> Watched {
        let off = fs::read(data.join("care/left-out.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Watched { dir: data.join("care/watched"), all: Mutex::new(All { off, ..All::default() }) }
    }

    /// A player says what it does. True when somebody has just begun with it.
    pub fn plays(&self, device: &str, play: &Play, t: i64) -> bool {
        let mut a = held(&self.all);
        if a.off.contains(&play.who) || play.name.is_empty() {
            return false;
        }
        // One thing at a time on each device.
        a.now.iter_mut().filter(|s| s.device == device && !s.play.same(play)).for_each(|s| s.over = true);
        // A record that came first was the same.
        if let Some(s) = a.now.iter_mut().find(|s| (s.device == device || !s.said) && s.play.same(play) && t - s.last < REST) {
            let began = s.over || t - s.last > GONE;
            if !began && !s.play.paused {
                s.secs += ((t - s.last) / 1000).max(0);
            }
            (s.device, s.play, s.last, s.over, s.said) = (device.into(), play.clone(), t, false, true);
            self.keep(s, false);
            return began;
        }
        a.now.push(Sitting { id: hex(&random::<8>()), device: device.into(), play: play.clone(), from: t, last: t, secs: 0, kept: 0, said: true, over: false });
        true
    }
    /// A player says that it ended: what it was.
    pub fn stops(&self, device: &str, t: i64) -> Option<Play> {
        let mut a = held(&self.all);
        let s = a.now.iter_mut().find(|s| s.device == device && !s.over && s.said)?;
        if !s.play.paused && t - s.last <= GONE {
            s.secs += ((t - s.last) / 1000).max(0);
        }
        (s.over, s.last) = (true, t);
        self.keep(s, true);
        Some(s.play.clone())
    }

    /// The place of a title as it was before anything is counted.
    pub fn known(&self, k: &str, t: i64, v: Option<&str>) {
        let at = v.and_then(Json::read).map_or(0, |v| place(&v));
        held(&self.all).places.insert(number_of(k), (t, at));
    }
    /// A record `seen|…` came. The play, when somebody has just begun with it.
    pub fn place(&self, k: &str, t: i64, v: Option<&str>, now: i64) -> Option<Play> {
        let v = v.and_then(Json::read);
        let at = v.as_ref().map_or(0, place);
        let mut a = held(&self.all);
        let had = a.places.insert(number_of(k), (t, at));
        let v = v?;
        let mut p = k.split('|');
        let (who, title) = (p.nth(1)?, p.next()?);
        let number = k.rsplit('|').next().filter(|n| *n != title && n.split_once('x').is_some()).unwrap_or("");
        // Old ones come from another server or from a device that was away for long; marked by hand has no place.
        if a.off.contains(who) || now - t > 2 * DAY || at == 0 {
            return None;
        }
        let (since, from) = had.unwrap_or((0, 0));
        let secs = (at - from).min(if since > 0 { (t - since) / 1000 + 30 } else { at });
        if secs < 5 {
            return None;
        }
        let ep = number.split_once('x').map_or(String::new(), |(s, e)| format!("S{s} E{e} {}", v.str("sub")).trim_end().into());
        let play = Play { who: who.into(), name: v.str("name").into(), sub: ep, number: number.into(), at, length: v.int("len").unwrap_or(0), ..Play::default() };
        if play.name.is_empty() {
            return None;
        }
        let fresh = now - t < GONE && !v.yes("done");
        if let Some(s) = a.now.iter_mut().find(|s| s.play.same(&play) && (t - s.last).abs() < REST) {
            if s.said {
                return None;
            }
            let began = s.over && fresh;
            s.secs += secs;
            (s.play, s.last, s.over) = (play.clone(), t.max(s.last), !fresh);
            self.keep(s, !fresh);
            return began.then_some(play);
        }
        let mut s = Sitting { id: hex(&random::<8>()), device: String::new(), play: play.clone(), from: t - secs * 1000, last: t, secs, kept: 0, said: false, over: !fresh };
        self.keep(&mut s, !fresh);
        a.now.push(s);
        fresh.then_some(play)
    }

    /// Lets go of those who say nothing any more: what they played.
    pub fn look(&self, t: i64) -> Vec<Play> {
        let mut a = held(&self.all);
        let mut l = vec![];
        for s in a.now.iter_mut().filter(|s| !s.over && t - s.last > GONE) {
            s.over = true;
            self.keep(s, true);
            l.push(s.play.clone());
        }
        a.now.retain(|s| t - s.last < REST);
        l
    }
    /// Home ends.
    pub fn end(&self) {
        held(&self.all).now.iter_mut().for_each(|s| self.keep(s, true));
    }

    fn file(&self, day: Date) -> PathBuf {
        self.dir.join(format!("{}.jsonl", day.strftime("%Y-%m")))
    }
    fn keep(&self, s: &mut Sitting, end: bool) {
        if s.secs < COUNTS || s.kept == s.secs || !(end || s.kept == 0 || s.secs - s.kept >= AGAIN) {
            return;
        }
        let Ok(b) = serde_json::to_string(&line(s)) else { return };
        let write = || {
            fs::create_dir_all(&self.dir)?;
            let mut o = OpenOptions::new();
            o.append(true).create(true);
            #[cfg(unix)]
            std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
            o.open(self.file(day_of(s.from)))?.write_all((b + "\n").as_bytes())
        };
        match write() {
            Ok(()) => s.kept = s.secs,
            Err(e) => eprintln!("What was watched could not be written: {e}"),
        }
    }
    fn read(at: &Path) -> BTreeMap<String, Line> {
        let t = fs::read_to_string(at).unwrap_or_default();
        t.lines().filter_map(|l| serde_json::from_str::<Line>(l).ok()).map(|l| (l.id.clone(), l)).collect()
    }

    pub fn off(&self) -> Vec<String> {
        held(&self.all).off.iter().cloned().collect()
    }
    /// Nothing more is kept of these, and what there was of them goes.
    pub fn leave_out(&self, data: &Path, off: BTreeSet<String>) -> std::io::Result<()> {
        write_whole(&data.join("care/left-out.json"), &serde_json::to_vec(&off)?)?;
        {
            let mut a = held(&self.all);
            a.now.retain(|s| !off.contains(&s.play.who));
            a.off.clone_from(&off);
        }
        self.forget(&|l| off.contains(l.who))
    }
    /// Forgets lines, and files in which nothing is left.
    pub fn forget(&self, which: &dyn Fn(&LineOf) -> bool) -> std::io::Result<()> {
        // Nobody writes meanwhile.
        let _all = held(&self.all);
        for f in fs::read_dir(&self.dir).into_iter().flatten().flatten().map(|e| e.path()) {
            let l = Self::read(&f);
            let n = l.len();
            let left: Vec<_> = l.into_values().filter(|l| !which(&LineOf { who: &l.who, from: l.from })).collect();
            if left.is_empty() {
                fs::remove_file(f)?;
            } else if left.len() < n {
                let mut b = vec![];
                for l in left {
                    serde_json::to_writer(&mut b, &l)?;
                    b.push(b'\n');
                }
                write_whole(&f, &b)?;
            }
        }
        Ok(())
    }
    /// Once a day: what is older than a year, and what is of people who are no longer here.
    pub fn tidy(&self, people: &BTreeSet<String>, now: i64) {
        held(&self.all).places.retain(|_, p| now - p.0 < 30 * DAY);
        if let Err(e) = self.forget(&|l| now - l.from > DAYS * DAY || !people.contains(l.who)) {
            eprintln!("What was watched long ago could not be removed: {e}");
        }
    }
    /// Of one person, or of all.
    pub fn clear(&self, who: &str) -> std::io::Result<()> {
        held(&self.all).now.retain_mut(|s| {
            // What goes on now begins anew.
            (s.from, s.secs, s.kept) = if who.is_empty() || s.play.who == who { (s.last, 0, 0) } else { (s.from, s.secs, s.kept) };
            true
        });
        self.forget(&|l| who.is_empty() || l.who == who)
    }

    /// Those who watch now.
    pub fn now(&self, t: i64, person: &dyn Fn(&str) -> String, device: &dyn Fn(&str) -> String) -> Vec<Value> {
        let a = held(&self.all);
        let l = a.now.iter().filter(|s| !s.over && t - s.last <= GONE);
        l.map(|s| {
            let p = &s.play;
            json!({"who": p.who, "person": person(&p.who), "device": device(&s.device), "name": p.name, "sub": p.sub, "live": p.live, "way": p.way, "at": p.at, "length": p.length, "paused": p.paused, "since": s.from})
        })
        .collect()
    }
    /// So many days up to `last`, the newest first; only those on which somebody watched.
    pub fn days(&self, last: Date, days: i64, who: &str, person: &dyn Fn(&str) -> String, device: &dyn Fn(&str) -> String) -> Vec<Value> {
        let first = last.checked_sub((days.clamp(1, DAYS) - 1).days()).unwrap_or(last);
        let mut l: BTreeMap<String, Line> = BTreeMap::new();
        let mut m = first.first_of_month();
        while m <= last {
            l.extend(Self::read(&self.file(m)));
            let Ok(next) = m.checked_add(1.month()) else { break };
            m = next;
        }
        l.extend(held(&self.all).now.iter().filter(|s| s.secs >= COUNTS).map(|s| (s.id.clone(), line(s))));
        let mut by: BTreeMap<Date, BTreeMap<String, Vec<Line>>> = BTreeMap::new();
        for x in l.into_values().filter(|x| who.is_empty() || x.who == who) {
            let d = day_of(x.from);
            if d >= first && d <= last {
                by.entry(d).or_default().entry(x.who.clone()).or_default().push(x);
            }
        }
        let minutes = |l: &[Line]| (l.iter().map(|x| x.secs).sum::<i64>() + 30) / 60;
        let one = |(who, mut l): (String, Vec<Line>)| {
            l.sort_by_key(|x| -x.from);
            let titles: Vec<_> = l.iter().map(|x| json!({"name": x.name, "sub": x.sub, "live": x.live, "from": x.from, "minutes": (x.secs + 30) / 60, "device": device(&x.device)})).collect();
            json!({"who": who, "person": person(&who), "minutes": minutes(&l), "titles": titles})
        };
        by.into_iter().rev().map(|(d, p)| json!({"day": d.to_string(), "people": p.into_iter().map(one).collect::<Vec<_>>()})).collect()
    }
}
/// What is needed to say whether a line goes.
pub struct LineOf<'a> {
    pub who: &'a str,
    pub from: i64,
}

fn line(s: &Sitting) -> Line {
    let p = &s.play;
    Line { id: s.id.clone(), who: p.who.clone(), device: s.device.clone(), name: p.name.clone(), sub: p.sub.clone(), live: p.live, from: s.from, secs: s.secs }
}
fn place(v: &Json) -> i64 {
    v.int("pos").unwrap_or(0).clamp(0, 1 << 24)
}
pub fn today() -> Date {
    Zoned::now().date()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open(n: &str) -> (PathBuf, Watched) {
        let d = std::env::temp_dir().join(format!("lp-watched-{n}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        (d.clone(), Watched::open(&d))
    }
    fn play(who: &str, name: &str) -> Play {
        Play { who: who.into(), name: name.into(), ..Play::default() }
    }
    fn days(w: &Watched, t: i64) -> Vec<(String, i64, usize)> {
        let of = |v: &Value| (v["who"].as_str().unwrap().to_string(), v["minutes"].as_i64().unwrap(), v["titles"].as_array().unwrap().len());
        w.days(day_of(t), 7, "", &|w| w.into(), &|d| d.into()).iter().flat_map(|d| d["people"].as_array().unwrap().iter().map(of).collect::<Vec<_>>()).collect()
    }
    /// Noon of today.
    fn noon() -> i64 {
        today().at(12, 0, 0, 0).to_zoned(TimeZone::system()).unwrap().timestamp().as_millisecond()
    }

    #[test]
    fn players() {
        let (d, w) = open("players");
        let t = noon();
        let gate = play("0", "The Copper Gate");
        assert!(w.plays("tv", &gate, t));
        // Every ten seconds for ten minutes, paused in the last three.
        (1..=60).for_each(|i| assert!(!w.plays("tv", &Play { paused: i > 42, at: i * 10, ..gate.clone() }, t + i * 10_000)));
        assert_eq!(w.now(t + 600_000, &|w| w.into(), &|d| d.into())[0]["at"], 600);
        // The record of the same from the same app adds nothing.
        assert_eq!(w.place("seen|0|x:1:gate", t + 610_000, Some(r#"{"name":"The copper gate","pos":600,"len":5000}"#), t + 610_000), None);
        assert_eq!(w.stops("tv", t + 600_000).map(|p| p.name), Some("The Copper Gate".into()));
        assert_eq!((days(&w, t), w.now(t + 600_000, &|w| w.into(), &|d| d.into()).len()), (vec![("0".into(), 7, 1)], 0));
        // On again within ten minutes is the same sitting, a new film is not, and one that says nothing any more ends.
        assert!(w.plays("tv", &gate, t + 700_000));
        w.plays("tv", &gate, t + 760_000);
        assert!(w.plays("tv", &play("0", "A Quiet River"), t + 770_000));
        w.plays("tv", &play("0", "A Quiet River"), t + 850_000);
        assert_eq!(w.look(t + 960_000).len(), 0);
        assert_eq!(w.look(t + 980_000).iter().map(|p| &*p.name).collect::<Vec<_>>(), ["A Quiet River"]);
        assert_eq!(days(&w, t), [("0".into(), 10, 2)]);
        w.end();
        // It is all in the file, each sitting once.
        assert_eq!(days(&Watched::open(&d), t), [("0".into(), 10, 2)]);
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn records() {
        let (d, w) = open("records");
        let t = noon();
        let v = |pos: i64, done: bool| format!(r#"{{"name":"Lantern Street","sub":"First light","pos":{pos},"len":3000,"done":{done}}}"#);
        w.known("seen|3|x:2:l|1x1", t - DAY, Some(&v(600, false)));
        let place = |t, pos, done| w.place("seen|3|x:2:l|1x1", t, Some(&v(pos, done)), t);
        assert_eq!(place(t, 630, false).map(|p| p.sub), Some("S1 E1 First light".into()));
        for i in 1..=20 {
            assert_eq!(place(t + i * 10_000, 630 + i * 10, false), None);
        }
        // A jump to the end is not watched.
        place(t + 210_000, 2990, true);
        assert_eq!(days(&w, t), [("3".into(), 5, 1)]);
        // Long ago, by hand, and nothing at all.
        for (k, t2, v) in
            [("seen|3|x:1:a", t - 3 * DAY, r#"{"name":"A","pos":900}"#), ("seen|3|x:1:b", t, r#"{"name":"B","pos":0,"done":true}"#), ("seen|3", t, "{}"), ("seen|3|x:1:c", t, r#"{"pos":900}"#)]
        {
            assert_eq!(w.place(k, t2, Some(v), t), None);
        }
        assert_eq!((days(&w, t).len(), w.place("seen|3|x:1:d", t, None, t)), (1, None));
        // A device that was away for some hours brings one that is over.
        assert_eq!(w.place("seen|3|x:1:e", t - 7_200_000, Some(r#"{"name":"E","pos":1200}"#), t), None);
        assert_eq!(days(&w, t), [("3".into(), 25, 2)]);
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn left_out_and_forgotten() {
        let (d, w) = open("out");
        let t = noon();
        for who in ["0", "3", "4"] {
            w.plays(who, &play(who, "A Quiet River"), t);
            w.plays(who, &play(who, "A Quiet River"), t + 100_000);
            w.stops(who, t + 110_000);
        }
        assert_eq!(days(&w, t).len(), 3);
        w.leave_out(&d, ["3".to_string()].into()).unwrap();
        assert!(!w.plays("3", &play("3", "A Quiet River"), t + 120_000) && w.place("seen|3|x:1:a", t, Some(r#"{"name":"A","pos":900}"#), t).is_none());
        w.look(t + DAY);
        assert_eq!((days(&w, t).len(), Watched::open(&d).off()), (2, vec!["3".to_string()]));
        assert!(!fs::read_to_string(w.file(day_of(t))).unwrap().contains(r#""who":"3""#));
        w.tidy(&["0".to_string()].into(), t);
        assert_eq!(days(&w, t).len(), 1);
        w.tidy(&["0".to_string()].into(), t + 367 * DAY);
        assert!(days(&w, t).is_empty() && fs::read_dir(&w.dir).unwrap().next().is_none());
        fs::remove_dir_all(d).unwrap();
    }
}
