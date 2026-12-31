//! The plan: what is recorded when, made anew whenever something changes. It knows nothing but what it is given, so every case can be tried without waiting for it.
//!
//! One rule after the other, the most important first, gets a place for each of its episodes. Channels that are recorded at the same time each need a screen of the service; what overlaps on one channel shares one. An episode without a place takes another showing of it; then a series that is in the way moves, when its episode comes again; and what still has no place is said, with the other times. The minutes before and after are only given where there is room.

use crate::same::{self, episode, is_new};
use crate::types::{Airing, Kind, Recording, Rule, Settings, State};
use crate::words;
use jiff::tz::TimeZone;
use serde::Serialize;
use std::collections::HashMap;

const MINUTE: i64 = 60_000;
const DAY: i64 = 86_400_000;

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Clash {
    /// When, how many wanted to be recorded then, and how many the service allows.
    pub at: i64,
    pub wanted: usize,
    pub most: u32,
    /// The other ones, by their ids.
    pub others: Vec<String>,
    /// When the same comes again and there is room.
    pub again: Vec<Airing>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Will {
    #[default]
    Record,
    /// There is no screen for it.
    Lost,
    /// Somebody left it out.
    Skip,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Planned {
    /// The same as long as the rule and the episode are.
    pub id: String,
    pub rule: String,
    pub who: String,
    pub airing: Airing,
    pub from: i64,
    pub to: i64,
    pub will: Will,
    /// It takes a later showing, as there was no screen for the first one.
    pub moved: bool,
    /// It was sent already, and comes from what the service keeps.
    pub past: bool,
    /// The guide has something else at this time now.
    pub gone: bool,
    /// For people: "Three at once on Friday, 21:00", and a sentence.
    pub title: String,
    pub words: String,
    pub clash: Option<Clash>,
}

/// What somebody said about one episode.
#[derive(Clone, Debug, PartialEq, serde::Deserialize, Serialize)]
pub enum Wish {
    Skip,
    /// This showing: service, channel, begin.
    Take(String, String, i64),
}

pub struct Ask<'a> {
    pub now: i64,
    pub rules: &'a [Rule],
    pub airings: &'a [Airing],
    pub recordings: &'a [Recording],
    pub wishes: &'a HashMap<String, Wish>,
    /// How many screens a service has.
    pub screens: &'a dyn Fn(&str) -> u32,
    /// How many days back a channel can be watched.
    pub archive: &'a dyn Fn(&str, &str) -> u32,
    /// Whether the guide of this channel goes over this time.
    pub covers: &'a dyn Fn(&str, &str, i64) -> bool,
    /// Whether the library has it.
    pub have: &'a dyn Fn(&Airing) -> bool,
    /// Whether the person may have it.
    pub may: &'a dyn Fn(&str, &Airing) -> bool,
    pub zone: &'a TimeZone,
    pub set: &'a Settings,
}

/// An episode, and when it is shown.
struct Wanted<'a> {
    rule: &'a Rule,
    id: String,
    /// The best first.
    times: Vec<Airing>,
    /// Only the first of the times is what was asked for; the others are only told.
    fixed: bool,
    gone: bool,
    wish: Option<&'a Wish>,
}

struct Placed {
    wanted: usize,
    time: usize,
    from: i64,
    to: i64,
}

fn hash(s: &str) -> String {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    s.bytes().for_each(|b| h = (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    format!("{h:016x}")
}

/// What makes an episode this one, for its id.
fn key(a: &Airing) -> String {
    let name = |s: &str| Some(same::same(s)).filter(|s| !s.is_empty());
    if let Some(n) = a.number {
        return format!("{}x{n}", a.season.unwrap_or(-1));
    }
    if !a.part.is_empty() {
        return format!("p{}", a.part);
    }
    name(&a.sub).or_else(|| name(&a.about).filter(|t| t.len() >= 24)).unwrap_or_else(|| if a.film { "film".into() } else { format!("{}@{}", a.channel, a.start) })
}

fn pads(r: &Rule, s: &Settings) -> (i64, i64) {
    (r.before.unwrap_or(s.before).min(180) as i64 * MINUTE, r.after.unwrap_or(s.after).min(360) as i64 * MINUTE)
}

/// Where a programme is now that was at `a.start` when somebody wanted it. None when it stands where it was, or nobody knows.
pub fn moved<'a>(a: &Airing, l: impl IntoIterator<Item = &'a Airing>) -> Option<&'a Airing> {
    let here = |b: &&Airing| b.sid == a.sid && b.channel == a.channel && same::series(a, b) && same::told(a, b) != Some(false);
    l.into_iter().filter(here).filter(|b| (b.start - a.start).abs() <= 8 * 60 * MINUTE).min_by_key(|b| (b.start - a.start).abs())
}

fn past(a: &Airing, q: &Ask) -> bool {
    a.stop <= q.now && a.stop > q.now - (q.archive)(&a.sid, &a.channel) as i64 * DAY
}

/// The programmes by name and by series, as each rule only wants a few of thousands.
struct Index<'a> {
    names: HashMap<String, Vec<&'a Airing>>,
    series: HashMap<&'a str, Vec<&'a Airing>>,
}
impl<'a> Index<'a> {
    fn new(l: &'a [Airing]) -> Index<'a> {
        let mut x = Index { names: HashMap::new(), series: HashMap::new() };
        for a in l {
            x.names.entry(same::same(&a.title)).or_default().push(a);
            if !a.series.is_empty() {
                x.series.entry(&a.series).or_default().push(a);
            }
        }
        x
    }
    fn of(&self, a: &Airing) -> Vec<&'a Airing> {
        let mut l = self.names.get(&same::same(&a.title)).cloned().unwrap_or_default();
        l.extend(self.series.get(a.series.as_str()).into_iter().flatten().filter(|b| same::same(&b.title) != same::same(&a.title)));
        l.sort_by_key(|b| b.start);
        l
    }
}

fn wishes<'a>(q: &'a Ask) -> Vec<Wanted<'a>> {
    let index = Index::new(q.airings);
    let mut out: Vec<Wanted> = vec![];
    let mut rules: Vec<&Rule> = q.rules.iter().collect();
    rules.sort_by_key(|r| (r.order, r.made));
    let had = |r: &Rule, a: &Airing| q.recordings.iter().any(|x| (x.rule == r.id || r.kind == Kind::Series && same::series(&x.airing, a)) && counts(x, a) && episode(&x.airing, a));
    let mut push = |rule: &'a Rule, times: Vec<Airing>, fixed: bool, gone: bool, k: String| {
        let id = format!("{}-{}", rule.id, &hash(&k)[..8]);
        out.push(Wanted { rule, wish: q.wishes.get(&id), id, times, fixed, gone });
    };
    for r in rules {
        let airings = index.of(&r.airing);
        match r.kind {
            Kind::Once => {
                // One that should be on by now is only looked for as long as it would last: the next one of its name is another one.
                let found = moved(&r.airing, airings.iter().copied()).filter(|b| r.airing.start > q.now || b.start < r.airing.stop);
                let a = found.unwrap_or(&r.airing).clone();
                if a.stop + pads(r, q.set).1 <= q.now && !past(&a, q) || q.recordings.iter().any(|x| x.rule == r.id) {
                    continue;
                }
                let gone = found.is_none() && a.start > q.now && (q.covers)(&a.sid, &a.channel, a.start);
                let mut again: Vec<Airing> =
                    airings.iter().copied().filter(|b| b.start > q.now && b.start != a.start && same::series(&a, b) && episode(&a, b) && (q.may)(&r.who, b)).cloned().collect();
                again.sort_by_key(|b| (b.start, b.channel != a.channel));
                again.insert(0, a);
                push(r, again, true, gone, "once".into());
            }
            Kind::Time => {
                let of = &r.airing;
                let l = if r.week == 0 { vec![(of.start, of.stop)] } else { words::weekly(of.start, of.stop, r.week, q.now, 15, q.zone) };
                for (start, stop) in l {
                    let a = Airing { start, stop, ..of.clone() };
                    if (stop > q.now || past(&a, q)) && !q.recordings.iter().any(|x| x.rule == r.id && x.airing.start == start) {
                        push(r, vec![a], true, false, start.to_string());
                    }
                }
            }
            Kind::Series => {
                let all: Vec<&Airing> = airings.into_iter().filter(|a| same::wanted(r, a, q.zone) && (q.may)(&r.who, a)).collect();
                let marked = same::marks(all.iter().copied());
                let mut l: Vec<Vec<Airing>> = vec![];
                for a in all {
                    let there = a.stop > q.now || past(a, q) && a.start >= r.made;
                    if !there || r.only_new && !is_new(a, marked) || had(r, a) {
                        continue;
                    }
                    match l.iter_mut().find(|e| episode(&e[0], a)) {
                        Some(e) => e.push(a.clone()),
                        None => l.push(vec![a.clone()]),
                    }
                }
                l.retain(|e| !(q.have)(&e[0]));
                for e in &mut l {
                    // What was sent already comes last, as it is not sure that the service still has it.
                    e.sort_by_key(|a| (a.stop <= q.now, a.start < q.now - 5 * MINUTE, a.start, (&a.sid, &a.channel) != (&r.airing.sid, &r.airing.channel)));
                }
                l.sort_by_key(|e| e[0].start);
                for e in l {
                    let k = key(&e[0]);
                    push(r, e, false, false, k);
                }
            }
        }
    }
    // Two people who want the same get it once.
    let (mut l, mut names): (Vec<Wanted>, HashMap<String, Vec<usize>>) = (vec![], HashMap::new());
    for w in out {
        let of = names.entry(same::same(&w.times[0].title)).or_default();
        let other = |o: &Wanted| o.rule.id != w.rule.id && o.wish != Some(&Wish::Skip) && w.rule.kind != Kind::Time && o.rule.kind != Kind::Time;
        if !of.iter().map(|i| &l[*i]).any(|o| other(o) && same::series(&o.times[0], &w.times[0]) && episode(&o.times[0], &w.times[0])) {
            of.push(l.len());
            l.push(w);
        }
    }
    l
}

/// Whether this recording is reason enough not to record it again.
fn counts(x: &Recording, a: &Airing) -> bool {
    let this = x.airing.sid == a.sid && x.airing.channel == a.channel && x.airing.start == a.start;
    match x.state {
        State::Now | State::Packing | State::Gone => true,
        // One that did not work is tried again when it comes again, but not on and on at the same time.
        State::Done => this || !x.poor(),
        State::Failed => this,
    }
}

struct Table<'a> {
    q: &'a Ask<'a>,
    wanted: &'a [Wanted<'a>],
    placed: Vec<Placed>,
    running: Vec<&'a Recording>,
}

impl Table<'_> {
    fn airing(&self, p: &Placed) -> &Airing {
        &self.wanted[p.wanted].times[p.time]
    }
    /// All that needs a screen of this service between two times: channel, from, to, and the id.
    fn busy(&self, sid: &str, from: i64, to: i64) -> Vec<(&str, i64, i64, &str)> {
        let r = self.running.iter().filter(|r| r.from < to && r.to > from && r.airing.sid == sid).map(|r| (r.airing.channel.as_str(), r.from, r.to, r.id.as_str()));
        let p = self.placed.iter().filter(|p| p.from < to && p.to > from && self.airing(p).sid == sid && self.airing(p).stop > self.q.now);
        r.chain(p.map(|p| (self.airing(p).channel.as_str(), p.from, p.to, self.wanted[p.wanted].id.as_str()))).collect()
    }
    /// The first moment at which there are too many, and how many channels there are then with this one.
    fn full(&self, sid: &str, channel: &str, from: i64, to: i64) -> Option<(i64, usize)> {
        let (l, most) = (self.busy(sid, from, to), (self.q.screens)(sid).max(1) as usize);
        let mut moments: Vec<i64> = l.iter().map(|x| x.1).filter(|t| *t > from && *t < to).chain([from]).collect();
        moments.sort_unstable();
        moments.into_iter().find_map(|t| {
            let mut at: Vec<&str> = l.iter().filter(|x| x.1 <= t && x.2 > t).map(|x| x.0).chain([channel]).collect();
            at.sort_unstable();
            at.dedup();
            (at.len() > most).then_some((t, at.len()))
        })
    }
    fn fits(&self, a: &Airing) -> bool {
        a.stop <= self.q.now || self.full(&a.sid, &a.channel, a.start.max(self.q.now), a.stop).is_none()
    }
    fn place(&mut self, wanted: usize, time: usize) {
        let a = &self.wanted[wanted].times[time];
        self.placed.push(Placed { wanted, time, from: a.start, to: a.stop });
    }
    /// The first of its times that has room.
    fn find(&self, w: &Wanted) -> Option<usize> {
        if let Some(Wish::Take(sid, channel, start)) = w.wish
            && let Some(i) = w.times.iter().position(|a| (&a.sid, &a.channel, a.start) == (sid, channel, *start))
            && self.fits(&w.times[i])
        {
            return Some(i);
        }
        w.times.iter().take(if w.fixed { 1 } else { usize::MAX }).position(|a| self.fits(a))
    }
    /// Moves a series that is in the way to another showing.
    fn make_way(&mut self, i: usize) -> bool {
        let w = &self.wanted[i];
        for (t, a) in w.times.iter().enumerate().take(if w.fixed { 1 } else { usize::MAX }) {
            for n in 0..self.placed.len() {
                let p = &self.placed[n];
                let (o, b) = (&self.wanted[p.wanted], self.airing(p));
                if o.fixed || matches!(o.wish, Some(Wish::Take(..))) || b.sid != a.sid || b.start >= a.stop || b.stop <= a.start {
                    continue;
                }
                let was = self.placed.remove(n);
                if self.fits(a) {
                    self.place(i, t);
                    if let Some(k) = o.times.iter().position(|x| self.fits(x)) {
                        self.place(was.wanted, k);
                        return true;
                    }
                    self.placed.pop();
                }
                self.placed.insert(n, was);
            }
        }
        false
    }
    /// The minutes before and after, as many as there is room for.
    fn pad(&mut self) {
        let mut l: Vec<usize> = (0..self.placed.len()).collect();
        l.sort_by_key(|&n| self.placed[n].wanted);
        for n in l {
            let a = self.airing(&self.placed[n]).clone();
            if a.stop <= self.q.now {
                continue;
            }
            let (before, after) = pads(self.wanted[self.placed[n].wanted].rule, self.q.set);
            for (most, first) in [(after, false), (before, true)] {
                let mut k = most;
                while k > 0 {
                    let (from, to) = if first { (a.start - k, a.start) } else { (a.stop, a.stop + k) };
                    if self.full(&a.sid, &a.channel, from, to).is_none() {
                        break;
                    }
                    k -= MINUTE;
                }
                let p = &mut self.placed[n];
                if first { p.from = a.start - k.max(0) } else { p.to = a.stop + k.max(0) }
            }
        }
    }
}

pub fn plan(q: &Ask) -> Vec<Planned> {
    let wanted = wishes(q);
    let running = q.recordings.iter().filter(|r| r.state == State::Now && !r.past && r.to > q.now).collect();
    let mut t = Table { q, wanted: &wanted, placed: vec![], running };
    let mut lost = vec![];
    for (i, w) in wanted.iter().enumerate() {
        if w.wish == Some(&Wish::Skip) {
            continue;
        }
        match t.find(w) {
            Some(k) => t.place(i, k),
            None if t.make_way(i) => {}
            None => lost.push(i),
        }
    }
    t.pad();
    let mut out: Vec<Planned> = vec![];
    let of = |i: usize, k: usize| {
        let (w, a) = (&wanted[i], &wanted[i].times[k]);
        Planned { id: w.id.clone(), rule: w.rule.id.clone(), who: w.rule.who.clone(), airing: a.clone(), from: a.start, to: a.stop, gone: w.gone, past: a.stop <= q.now, ..Planned::default() }
    };
    for p in &t.placed {
        let mut x = of(p.wanted, p.time);
        (x.from, x.to) = (p.from, p.to);
        x.moved = p.time > 0 && x.airing.start > wanted[p.wanted].times[0].start;
        if x.gone {
            x.words = "The guide shows something else at this time now.".into();
        } else if x.moved {
            x.words = format!("Moved from {}, as there were too many at once.", words::at(wanted[p.wanted].times[0].start, q.now, q.zone));
        }
        out.push(x);
    }
    for i in lost {
        let (w, mut x) = (&wanted[i], of(i, 0));
        let a = &x.airing;
        let (at, n) = t.full(&a.sid, &a.channel, a.start.max(q.now), a.stop).unwrap_or((a.start, 0));
        let most = (q.screens)(&a.sid).max(1);
        let again: Vec<Airing> = w.times[1..].iter().filter(|b| b.start > q.now && t.fits(b)).take(5).cloned().collect();
        let mut others: Vec<String> = t.busy(&a.sid, at, at + 1).iter().map(|b| b.3.to_string()).collect();
        others.dedup();
        x.will = Will::Lost;
        x.title = format!("{} at once on {}", words::large(&words::count(n)), words::at(at.max(a.start), q.now, q.zone));
        x.words = format!("Your TV service allows {} at once. ", words::count(most as usize))
            + &match again.first() {
                Some(b) => format!("“{}” comes again on {}.", a.title, words::at(b.start, q.now, q.zone)),
                None => format!("“{}” is not recorded, and the guide does not show it again.", a.title),
            };
        x.clash = Some(Clash { at, wanted: n, most, others, again });
        out.push(x);
    }
    for (i, w) in wanted.iter().enumerate().filter(|(_, w)| w.wish == Some(&Wish::Skip)) {
        out.push(Planned { will: Will::Skip, words: format!("“{}” is left out this time.", w.times[0].title), ..of(i, 0) });
    }
    out.sort_by(|a, b| (a.past, a.airing.start, &a.id).cmp(&(b.past, b.airing.start, &b.id)));
    out
}
