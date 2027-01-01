//! The eyes of Home on itself: who came and went, what plays, whether folders and disks are there. It looks every few seconds, so nothing else has to know of it.

use super::watched::Play;
use super::{Care, diary, disks, guests, held, watched};
use crate::keep::now;
use crate::records::Json;
use crate::web::Home;
use crate::web::screens::left::{Does, left};
use lectusplay_library::know::Sort;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::sync::Weak;
use std::time::{Duration, Instant};

const LOOK: Duration = Duration::from_secs(5);
/// Folders and disks, which may sleep.
const FAR: Duration = Duration::from_secs(300);
/// New titles are told together, when no more came for so long.
const QUIET: Duration = Duration::from_secs(60);
const LONG: Duration = Duration::from_secs(900);
/// So many are told one by one.
const ONE_BY_ONE: usize = 3;

/// What was there at the last look.
pub struct Eyes {
    rev: u64,
    people: BTreeMap<String, String>,
    admins: Vec<String>,
    /// Name, and who signed in on it.
    devices: BTreeMap<String, (String, String)>,
    asks: HashSet<String>,
    wrong: usize,
    away: BTreeSet<String>,
    far: Option<Instant>,
    day: i64,
    /// Whose time of the day is used up, and on which one that was.
    over: BTreeMap<String, i64>,
}

fn people(home: &Home) -> BTreeMap<String, String> {
    let mut l = BTreeMap::new();
    home.keep.newer(0, &mut |k, _, v| {
        if let (Some(w), Some(v)) = (k.strip_prefix("person|"), v.and_then(Json::read)) {
            l.insert(w.to_string(), v.str("name").to_string());
        }
    });
    l
}
fn devices(home: &Home) -> BTreeMap<String, (String, String)> {
    home.keep.devices().into_iter().map(|(id, d)| (id, (d.name, d.who))).collect()
}

impl Eyes {
    /// What is there now is no news.
    pub fn open(home: &Home) -> Eyes {
        let rev = home.keep.newer(0, &mut |k, t, v| {
            if k.starts_with("seen|") {
                home.care.watched.known(k, t, v);
            }
        });
        let people = people(home);
        held(&home.care.names).clone_from(&people);
        Eyes { rev, people, admins: home.keep.admins(), devices: devices(home), asks: HashSet::new(), wrong: 0, away: BTreeSet::new(), far: None, day: 0, over: BTreeMap::new() }
    }

    fn look(&mut self, home: &Home) {
        let (c, t) = (&home.care, now());
        let (mut began, mut others, mut used) = (vec![], false, BTreeSet::new());
        self.rev = home.keep.newer(self.rev, &mut |k, when, v| {
            if k.starts_with("seen|") {
                began.extend(c.watched.place(k, when, v, t));
            }
            used.extend(k.strip_prefix("used|").and_then(|k| k.split('|').next()).map(String::from));
            others |= k.starts_with("person|") || k.starts_with("rule|");
        });
        // Before those who play: somebody may be new.
        if others {
            self.people(home);
        }
        began.iter().for_each(|p| c.plays_or_stops("plays", p, ""));
        c.watched.look(t).iter().for_each(|p| c.plays_or_stops("stops", p, ""));
        self.limits(home, used);
        self.devices(home);
        self.new_titles(c, home);
        guests::tidy(home);
        if self.far.is_none_or(|f| f.elapsed() > FAR) {
            self.far = Some(Instant::now());
            self.folders(home);
            for (what, with) in held(&c.disks).look(&disks::list(home)) {
                c.happened(what, with);
            }
        }
        if self.day != t / 86_400_000 {
            self.day = t / 86_400_000;
            c.watched.tidy(&self.people.keys().cloned().chain(home.keep.admins()).chain(c.guests.people()).collect(), t);
        }
    }

    /// Once a day for each of them, when the last minute was counted.
    fn limits(&mut self, home: &Home, used: BTreeSet<String>) {
        let (now, c) = (jiff::Zoned::now(), &home.care);
        let day = i64::from(now.date().day_of_year());
        for w in used.iter().filter(|w| left(home, w, &now, Does::Watches).is_some_and(|l| l <= 0)) {
            if self.over.insert(w.clone(), day) != Some(day) {
                c.happened("limit_over", json!({"person": self.people.get(w).cloned().unwrap_or_default(), "who": w}));
            }
        }
    }

    fn people(&mut self, home: &Home) {
        let (c, new, admins) = (&home.care, people(home), home.keep.admins());
        // The first ones of a Home are no news.
        if !self.people.is_empty() {
            for (w, name) in new.iter().filter(|x| !self.people.contains_key(x.0)) {
                c.happened("person_new", json!({"person": name, "who": w}));
            }
        }
        for (w, name) in self.people.iter().filter(|x| !new.contains_key(x.0)) {
            c.happened("person_gone", json!({"person": name, "who": w}));
            // Podcast episodes that only they kept may go.
            if let Some(l) = home.library.get().and_then(|s| s.library()) {
                let _ = l.forget_keeper(w);
            }
        }
        let name = |w: &String| new.get(w).cloned().unwrap_or_default();
        if new.len() > 1 {
            admins.iter().filter(|w| !self.admins.contains(w)).for_each(|w| c.happened("admin_new", json!({"person": name(w), "who": w})));
            self.admins.iter().filter(|w| !admins.contains(w) && new.contains_key(*w)).for_each(|w| c.happened("admin_gone", json!({"person": name(w), "who": w})));
        }
        held(&c.names).clone_from(&new);
        (self.people, self.admins) = (new, admins);
    }

    fn devices(&mut self, home: &Home) {
        let (c, new) = (&home.care, devices(home));
        for (id, (name, who)) in &new {
            let had = self.devices.get(id);
            if had.is_none_or(|h| h.1 != *who) {
                match self.people.get(who).filter(|_| !who.is_empty()) {
                    Some(p) => c.happened("signed_in", json!({"device": name, "person": p, "who": who})),
                    None if had.is_none() => c.happened("joined", json!({"device": name})),
                    None => {}
                }
            }
        }
        for (_, (name, _)) in self.devices.iter().filter(|x| !new.contains_key(x.0)) {
            c.happened("left", json!({"device": name}));
        }
        self.devices = new;
        let (asks, wrong) = {
            let a = home.keep.all();
            (a.open(), a.wrong.len())
        };
        for a in asks.iter().filter(|a| !self.asks.contains(&a.id)) {
            c.happened("asks", json!({"device": a.name, "kind": a.kind}));
        }
        self.asks = asks.into_iter().map(|a| a.id).collect();
        // Once for each time it comes to that.
        if wrong >= 5 && self.wrong < 5 {
            c.happened("wrong", json!({}));
        }
        self.wrong = wrong;
    }

    fn folders(&mut self, home: &Home) {
        let Some(l) = home.library.get().and_then(|s| s.library()) else { return };
        let all = l.folder_states();
        for f in &all {
            if !f.there && self.away.insert(f.id.clone()) {
                home.care.happened("folder_gone", json!({"folder": f.name}));
            } else if f.there && self.away.remove(&f.id) {
                home.care.happened("folder_back", json!({"folder": f.name}));
            }
        }
        self.away.retain(|id| all.iter().any(|f| f.id == *id));
    }

    fn new_titles(&mut self, c: &Care, home: &Home) {
        let ids = {
            let mut f = held(&c.fresh);
            if f.0.is_empty() || f.2.elapsed() < c.quiet() && f.1.elapsed() < LONG {
                return;
            }
            std::mem::take(&mut f.0)
        };
        let Some(shelf) = home.library.get().and_then(|s| s.library()).map(|l| l.shelf()) else { return };
        let of = |id: &str| shelf.items.iter().find(|i| i.id == id);
        // Several episodes of one show are one piece of news.
        let mut l: BTreeMap<String, (Value, usize)> = BTreeMap::new();
        for i in ids.iter().filter_map(|id| of(id)) {
            let show = Some(i).filter(|i| i.sort == Sort::Episode).and_then(|i| of(&i.show));
            let top = show.unwrap_or(i);
            let sub = if show.is_some() { format!("S{} E{}", i.facts.season.unwrap_or(0), i.facts.number.unwrap_or(0)) } else { String::new() };
            let name = top.facts.name.as_deref().unwrap_or("");
            let one = json!({"name": diary::both(name, &sub), "title": name, "episode": sub, "year": top.facts.year, "kind": top.sort});
            l.entry(top.id.clone()).and_modify(|x| x.1 += 1).or_insert((one, 1));
        }
        if l.len() > ONE_BY_ONE {
            return c.happened("new_many", json!({"count": ids.len()}));
        }
        for (mut with, n) in l.into_values() {
            if n > 1 {
                with["name"] = format!("{}, {n} episodes", with["title"].as_str().unwrap_or("")).into();
                with["episode"] = "".into();
                with["count"] = n.into();
            }
            c.happened("new", with);
        }
    }
}

impl Care {
    fn quiet(&self) -> Duration {
        if self.hurry { Duration::from_secs(1) } else { QUIET }
    }
    /// Films, episodes and albums that came into the library.
    pub fn came(&self, ids: Vec<String>) {
        let mut f = held(&self.fresh);
        if f.0.is_empty() {
            f.1 = Instant::now();
        }
        f.2 = Instant::now();
        f.0.extend(ids);
    }
    /// Only for messages: what was watched has a list of its own.
    pub fn plays_or_stops(&self, what: &str, p: &Play, device: &str) {
        let known = held(&self.names).get(&p.who).cloned();
        let person = known.or_else(|| self.stranger(&p.who).map(String::from)).unwrap_or_default();
        self.happened(what, json!({"person": person, "name": diary::both(&p.name, &p.sub), "title": p.name, "episode": p.sub, "live": p.live, "device": device}));
    }
}

pub fn run(home: &Weak<Home>, mut eyes: Eyes) {
    loop {
        let Some(h) = home.upgrade() else { return };
        if !h.keep.waits_for(eyes.rev, LOOK) || h.care.again() {
            return;
        }
        eyes.look(&h);
        // Not after every single record while many come.
        drop(h);
        std::thread::sleep(Duration::from_millis(300));
    }
}

/// `GET /v1/care/watched`, and what is changed about it.
pub fn answer(home: &Home, method: &str, query: &str, body: &Value) -> Result<Value, super::No> {
    let c = &home.care;
    let disk = |e: std::io::Error| super::in_words(super::Bad::Disk(e.to_string()));
    let part = |k: &str| super::super::part_of(query, k).unwrap_or("").to_string();
    match method {
        "GET" => {}
        "PUT" => {
            let l = body["off"].as_array().ok_or(super::no(400, "bad"))?;
            c.watched.leave_out(&c.data, l.iter().filter_map(|w| w.as_str().map(String::from)).collect()).map_err(disk)?;
        }
        "DELETE" => c.watched.clear(&part("who")).map_err(disk)?,
        _ => return Err(super::no(404, "path")),
    }
    let (people, devices) = (people(home), devices(home));
    let person = |w: &str| people.get(w).cloned().or_else(|| c.stranger(w).map(String::from)).unwrap_or_default();
    let device = |d: &str| devices.get(d).map(|x| x.0.clone()).or_else(|| c.keys.name(d)).or_else(|| c.guests.name(d)).unwrap_or_default();
    let last = part("until").parse().unwrap_or_else(|_| watched::today());
    let days = c.watched.days(last, part("days").parse().unwrap_or(7), &if method == "DELETE" { String::new() } else { part("who") }, &person, &device);
    Ok(json!({"now": c.watched.now(now(), &person, &device), "days": days, "off": c.watched.off()}))
}
