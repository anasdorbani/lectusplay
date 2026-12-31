//! One screen that somebody uses: what was given to it, where it is, and what is written of it. A thread looks at it once a second for as long as it plays.

use super::left::{Does, count, left};
use super::{Home, held};
use crate::web::media::Me;
use crate::web::media::tickets;
use crate::web::media::title::{Card, Thing};
use jiff::Zoned;
use lectusplay_cast::{Item, Now, Order, Player, Screen, Sort, State};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

/// So often a place is written while it plays.
const EVERY: Duration = Duration::from_secs(10);
/// A screen that does nothing more is let go after this long; until then the remote shows how it ended.
const REST: Duration = Duration::from_secs(60);
/// So often it is looked at whether it is still allowed.
const LOOK: Duration = Duration::from_secs(5);
/// It was switched off, or taken out of the house.
const LOST: Duration = Duration::from_secs(600);

pub struct One {
    pub id: String,
    pub screen: Screen,
    pub player: Player,
    /// Held by the one who gives it something new.
    pub busy: Mutex<()>,
    /// When somebody used it last; nothing once it was let go.
    pub used: Mutex<Option<Instant>>,
    pub given: Mutex<Option<Given>>,
}

/// What it plays, for whom, and who began it.
pub struct Given {
    pub who: String,
    pub device: String,
    /// `Item::id` is the place in this list.
    pub items: Vec<(Item, Thing, Card)>,
    /// What the app calls each of them.
    pub names: Vec<String>,
    /// Nothing of it plays any more.
    pub over: bool,
    /// Home ended it: "limit" or "time".
    pub why: &'static str,
    last: Option<Last>,
    wrote: Instant,
}
/// Where it was, the last time.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Last {
    item: usize,
    ms: u64,
    long: u64,
    plays: bool,
    at: Instant,
}
impl Last {
    /// Where it is by now, when nobody touched it.
    fn now(&self) -> u64 {
        let ms = self.ms + if self.plays { self.at.elapsed().as_millis() as u64 } else { 0 };
        if self.long > 0 { ms.min(self.long) } else { ms }
    }
}

impl Given {
    pub fn new(who: &str, device: &str, items: Vec<(Item, Thing, Card)>, names: Vec<String>) -> Given {
        Given { who: who.into(), device: device.into(), items, names, over: false, why: "", last: None, wrote: Instant::now() }
    }
    fn write(&mut self, home: &Home, l: Last, ms: u64) {
        self.wrote = Instant::now();
        if let Some((i, t, c)) = self.items.get(l.item)
            && !matches!(i.sort, Sort::Photo | Sort::Live)
        {
            // Somebody who was removed meanwhile, or a film that is gone.
            let _ = t.write(home, &self.who, c, ms, l.long);
        }
    }
    /// Follows the screen, and writes the place of the one that ended or was left.
    fn look(&mut self, home: &Home, n: &Now) {
        if self.over {
            return;
        }
        let item = n.item.parse().ok().filter(|i| *i < self.items.len());
        let runs = matches!(n.state, State::Loading | State::Playing | State::Paused);
        if let Some(l) = self.last.filter(|l| !runs || item != Some(l.item)) {
            // The last word before the end is a little old.
            let whole = l.long > 0 && (n.state == State::Ended || runs && l.now() + 3000 > l.long);
            self.write(home, l, if whole { l.long } else { l.now() });
            self.last = None;
        }
        if !runs {
            return self.end(home);
        }
        let (Some(item), true) = (item, matches!(n.state, State::Playing | State::Paused)) else { return };
        let plays = n.state == State::Playing;
        let had = self.last.replace(Last { item, ms: n.ms, long: if n.length > 0 { n.length } else { self.items[item].0.ms }, plays, at: Instant::now() });
        if !plays && had.is_none_or(|h| h.plays) || plays && self.wrote.elapsed() >= EVERY {
            self.last.into_iter().for_each(|l| self.write(home, l, l.ms));
        }
    }
    /// Its tickets are of no use any more.
    fn end(&mut self, home: &Home) {
        self.over = true;
        let me = Me::holds(&self.device, &self.who);
        for (i, ..) in &self.items {
            if let Some(t) = ticket(&i.url) {
                let _ = tickets::ask(home, &me, "", "DELETE", &format!("/v1/tickets/{t}"), &Value::Null, None, 0);
            }
        }
    }
    /// Another film comes to the same screen.
    pub fn leave(mut self, home: &Home) {
        if let Some(l) = self.last.take().filter(|_| !self.over) {
            self.write(home, l, l.now());
        }
        if !self.over {
            self.end(home);
        }
    }
    fn does(&self) -> Does {
        if matches!(self.items.first(), Some((Item { sort: Sort::Song, .. }, ..))) { Does::Listens } else { Does::Watches }
    }
    pub fn is_for(&self, home: &Home, who: &str) -> bool {
        self.over || who == self.who || self.items.iter().all(|i| i.1.is_for(home, who))
    }
}
pub fn ticket(url: &str) -> Option<&str> {
    url.split_once("/s/")?.1.split('/').next()
}

impl One {
    /// It stays for a while. False when it is too late for that.
    pub fn keep(&self) -> bool {
        let mut u = held(&self.used);
        if u.is_some() {
            *u = Some(Instant::now());
        }
        u.is_some()
    }
    /// Nobody used it for a while, so it ends.
    fn rests(&self) -> bool {
        let mut u = held(&self.used);
        if u.is_some_and(|u| u.elapsed() < REST) {
            return false;
        }
        *u = None;
        true
    }
    /// For the remote. Who may not see what plays only hears that something does.
    pub fn json(&self, home: &Home, who: &str) -> Value {
        let (n, g) = (self.player.now(), held(&self.given));
        let state = match n.state {
            State::Idle => "idle",
            State::Loading => "loading",
            State::Playing => "playing",
            State::Paused => "paused",
            State::Ended => "ended",
            State::Failed => "failed",
            State::Other => "other",
        };
        let mut o = json!({"screen": self.id, "name": self.screen.name, "state": state, "away": n.away, "volume": n.volume, "muted": n.muted, "why": "", "items": []});
        let Some(g) = &*g else { return o };
        if !g.is_for(home, who) {
            o["hidden"] = true.into();
            return o;
        }
        let item: Option<usize> = n.item.parse().ok().filter(|i| *i < g.items.len());
        let sort = |i: &Item| match i.sort {
            Sort::Film => "film",
            Sort::Song => "song",
            Sort::Photo => "photo",
            Sort::Live => "live",
        };
        o["who"] = g.who.as_str().into();
        o["why"] = g.why.into();
        o["item"] = item.into();
        (o["ms"], o["length"]) = (n.ms.into(), if n.length > 0 { n.length } else { item.map_or(0, |i| g.items[i].0.ms) }.into());
        o["words"] = n.words.into();
        o["items"] = g.items.iter().zip(&g.names).map(|((i, ..), id)| json!({"id": id, "title": i.title, "line": i.line, "ms": i.ms, "sort": sort(i), "words": i.words.iter().map(|w| json!({"name": w.name, "language": w.language})).collect::<Vec<_>>()})).collect();
        o
    }

    /// Whether whoever began it may still see it, and has time left.
    fn why_not(&self, home: &Home) -> &'static str {
        let g = held(&self.given);
        let Some(g) = g.as_ref().filter(|g| !g.over) else { return "" };
        let here = home.is_in(&g.device);
        // What a service has was looked at when it began; its ticket ends when a new limit forbids it.
        if !here || g.items.iter().any(|(_, t, _)| !t.item.is_empty() && !t.is_for(home, &g.who)) {
            return "limit";
        }
        if left(home, &g.who, &Zoned::now(), g.does()).is_some_and(|l| l <= 0) { "time" } else { "" }
    }
}

/// Until it does nothing more, or Home ends.
pub fn run(home: &Weak<Home>, one: &Arc<One>) {
    let (mut since, mut heard, mut looked) = (0, Instant::now(), Instant::now());
    let (mut watched, mut last) = (Duration::ZERO, Instant::now());
    loop {
        since = one.player.wait(since, Duration::from_secs(1)).0;
        let Some(h) = home.upgrade().filter(|h| !h.keep.all().over) else { return };
        let mut runs = false;
        let who = held(&one.given).as_mut().map(|g| {
            let mut n = one.player.now();
            if !n.away {
                heard = Instant::now();
            } else if heard.elapsed() > LOST {
                n.state = State::Idle;
            }
            g.look(&h, &n);
            runs = !g.over;
            (n.state == State::Playing && !g.over && g.does() == Does::Watches).then(|| g.who.clone())
        });
        // Minutes that somebody watched, for the limit of a day.
        let went = std::mem::replace(&mut last, Instant::now()).elapsed();
        if let Some(who) = who.flatten() {
            watched += went.min(Duration::from_secs(5));
            if watched >= Duration::from_secs(60) {
                watched -= Duration::from_secs(60);
                count(&h, &who, &Zoned::now());
            }
        }
        if looked.elapsed() >= LOOK {
            looked = Instant::now();
            let why = one.why_not(&h);
            if !why.is_empty() {
                if let Some(g) = held(&one.given).as_mut() {
                    g.why = why;
                }
                let _ = one.player.tell(Order::Stop);
            }
        }
        if runs {
            one.keep();
        } else if one.busy.try_lock().is_ok() && one.rests() {
            return h.screens.let_go(one);
        }
    }
}
