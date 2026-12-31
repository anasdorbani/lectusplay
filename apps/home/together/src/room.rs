//! The rooms, as Home keeps them. Only in memory: when Home starts anew, everybody watches on alone.

use crate::follow::Place;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

/// Whoever has not been heard of for so long is not waited for any more, and is out after the second.
const LOST: i64 = 15_000;
const GONE: i64 = 300_000;
/// So long a room waits for somebody, and for those who were asked at its begin.
const PATIENCE: i64 = 60_000;
/// One that came later has to play for so long before the others wait for it.
const STEADY: i64 = 10_000;
/// Somebody asked hears of it for so long.
const ASKED: i64 = 600_000;
const ROOMS: usize = 50;
const PEOPLE: usize = 20;

/// Who asks: Home knows it from the token.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct By {
    pub device: String,
    /// "Living room"
    pub name: String,
    pub who: String,
}

/// What Home gives.
pub trait House: Send + Sync {
    /// Whether this person may watch this title: their services, folders, groups and age.
    fn may_see(&self, _who: &str, _title: &Value) -> bool {
        true
    }
    /// Whether there is such a person.
    fn is(&self, _who: &str) -> bool {
        true
    }
    /// Something is new for somebody who waits.
    fn told(&self) {}
}

struct Member {
    by: By,
    /// It can show the picture at the place of the room.
    ready: bool,
    /// Since then it is, or is not.
    since: i64,
    /// Nobody waits for it: it came later, or took too long.
    late: bool,
    lost: bool,
    heard: i64,
    /// How long a question takes, there and back.
    trip: i64,
    /// When the others had to wait for it.
    waited: Vec<i64>,
}

struct Ask {
    who: String,
    from: String,
    at: i64,
}

struct Room {
    id: String,
    title: Value,
    /// Everybody wants it to play.
    want: bool,
    place: Place,
    /// It ran once.
    begun: bool,
    members: Vec<Member>,
    asks: Vec<Ask>,
    /// The room waits for those who were asked until then.
    patient: i64,
    /// Who did what, the last time: its number, the person, what.
    said: (u64, String, &'static str),
}

#[derive(Default)]
struct Rooms {
    l: Vec<Room>,
    n: u64,
    /// The number of the last change that a device (`d:`) or a person (`w:`) has to know.
    marks: HashMap<String, u64>,
}

pub struct Together {
    house: Box<dyn House>,
    clock: Arc<dyn Fn() -> i64 + Send + Sync>,
    rooms: Mutex<Rooms>,
}

type Answer = Result<(), (u16, &'static str)>;

impl Room {
    fn live(&self) -> bool {
        self.title["live"] == true
    }
    /// Where it is, not beyond its end.
    fn now(&self, now: i64) -> i64 {
        let ms = self.title["ms"].as_i64().filter(|m| *m > 0).unwrap_or(i64::MAX);
        self.place.now(now).min(ms)
    }
    fn waits_for(&self, m: &Member, now: i64) -> bool {
        !m.ready && !m.late && !m.lost && now - m.since < PATIENCE
    }
    /// The persons it waits for.
    fn waited(&self, now: i64) -> Vec<&str> {
        if self.live() {
            return vec![];
        }
        let mut l: Vec<&str> = self.members.iter().filter(|m| self.waits_for(m, now)).map(|m| m.by.who.as_str()).collect();
        if !self.begun && now < self.patient {
            l.extend(self.asks.iter().map(|a| a.who.as_str()));
        }
        l.sort_unstable();
        l.dedup();
        l
    }
    /// Runs when all are ready, stands when somebody is not. True when that changed.
    fn settle(&mut self, now: i64) -> bool {
        for i in 0..self.members.len() {
            let m = &self.members[i];
            if !m.ready && !m.late && !self.waits_for(m, now) {
                self.members[i].late = true;
            }
        }
        let run = self.want && self.waited(now).is_empty();
        if run == self.place.runs {
            return false;
        }
        self.place.at = self.now(now);
        self.place.runs = run;
        self.place.when = now;
        if run {
            // Everybody has to hear of it first.
            let far = self.members.iter().filter(|m| !m.lost).map(|m| m.trip * 2).max().unwrap_or(0);
            self.place.when += far.clamp(700, 3000);
            self.begun = true;
        }
        true
    }
    /// All have to go to another place, and are waited for there.
    fn move_to(&mut self, at: i64, now: i64) {
        self.place = Place { at, when: now, runs: false, step: self.place.step + 1 };
        for m in &mut self.members {
            (m.ready, m.late, m.since) = (false, false, now);
        }
    }
}

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}
/// A time that is one.
fn ms(v: &Value, k: &str) -> Option<i64> {
    v[k].as_f64().filter(|n| (0. ..=1e10).contains(n)).map(|n| n as i64)
}
/// What is watched, as the app wrote it: Home only reads `ms` and `live`, and asks [`House::may_see`].
fn title(v: &Value) -> Result<Value, (u16, &'static str)> {
    let t = &v["title"];
    if t.is_object() && t.to_string().len() <= 4000 { Ok(t.clone()) } else { Err((400, "bad")) }
}

impl Rooms {
    /// All in this room have to know something.
    fn touch(&mut self, i: usize) {
        self.n += 1;
        let n = self.n;
        for m in &self.l[i].members {
            self.marks.insert(format!("d:{}", m.by.device), n);
        }
    }
    fn tell(&mut self, key: String) {
        self.n += 1;
        self.marks.insert(key, self.n);
    }
    fn say(&mut self, i: usize, who: &str, what: &'static str) {
        self.l[i].said = (self.l[i].said.0 + 1, who.into(), what);
        self.touch(i);
    }
    fn ask(&mut self, i: usize, from: &str, who: Vec<String>, now: i64) {
        for w in who {
            let r = &mut self.l[i];
            if r.asks.iter().all(|a| a.who != w) && r.members.iter().all(|m| m.by.who != w) && r.asks.len() < PEOPLE {
                r.asks.push(Ask { who: w.clone(), from: from.into(), at: now });
                self.tell(format!("w:{w}"));
            }
        }
        self.touch(i);
    }
    /// Takes a device out of every room but `but`. An empty room is over.
    fn leave(&mut self, device: &str, but: &str, now: i64) {
        for i in (0..self.l.len()).rev() {
            if self.l[i].id == but {
                continue;
            }
            let Some(m) = self.l[i].members.iter().position(|m| m.by.device == device) else { continue };
            let m = self.l[i].members.remove(m);
            self.tell(format!("d:{device}"));
            self.l[i].settle(now);
            self.say(i, &m.by.who, "out");
            self.end(i);
        }
    }
    fn end(&mut self, i: usize) {
        if self.l[i].members.is_empty() {
            for a in self.l.remove(i).asks {
                self.tell(format!("w:{}", a.who));
            }
        }
    }
}

impl Together {
    /// `clock` must never be set back, or a room jumps: the date at the start of the program and what an `Instant` says since.
    pub fn new(house: Box<dyn House>, clock: Arc<dyn Fn() -> i64 + Send + Sync>) -> Together {
        Together { house, clock, rooms: Mutex::default() }
    }
    fn held(&self) -> MutexGuard<'_, Rooms> {
        self.rooms.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Then nobody has to look after them.
    pub fn empty(&self) -> bool {
        self.held().l.is_empty()
    }

    /// The number of the last thing this device has to know. It waits as long as it has this one already.
    pub fn mark(&self, by: &By) -> u64 {
        let r = self.held();
        let of = |k: String| r.marks.get(&k).copied().unwrap_or(0);
        of(format!("d:{}", by.device)).max(of(format!("w:{}", by.who)))
    }

    /// All that this device has to know.
    pub fn view(&self, by: &By) -> Value {
        let now = (self.clock)();
        let mark = self.mark(by);
        let l = self.held();
        let room = l.l.iter().find(|r| r.members.iter().any(|m| m.is(by))).map(|r| {
            let waited = r.waited(now);
            let people: Vec<Value> =
                r.members.iter().map(|m| json!({"who": m.by.who, "device": m.by.device, "name": m.by.name, "is": if m.lost { "lost" } else if m.ready { "in" } else { "loading" }})).collect();
            json!({"id": r.id, "title": r.title, "want": r.want, "at": r.place.at, "when": r.place.when, "runs": r.place.runs, "step": r.place.step, "waits": waited, "people": people,
                "asked": r.asks.iter().map(|a| a.who.as_str()).collect::<Vec<_>>(), "said": {"n": r.said.0, "who": r.said.1, "what": r.said.2}})
        });
        let asks = l.l.iter().flat_map(|r| {
            r.asks
                .iter()
                .filter(|a| a.who == by.who && !by.who.is_empty())
                .map(|a| json!({"room": r.id, "from": a.from, "title": r.title, "people": r.members.iter().map(|m| m.by.who.as_str()).collect::<Vec<_>>()}))
        });
        json!({"mark": mark, "now": now, "room": room, "asks": asks.collect::<Vec<_>>()})
    }

    /// A call below `/v1/together`; `path` is what stands behind that. Every good one gives [`Together::view`].
    pub fn answer(&self, by: &By, method: &str, path: &str, v: &Value) -> (u16, Value) {
        let p: Vec<&str> = path.trim_matches('/').split('/').collect();
        let before = self.held().n;
        let r = match (method, &p[..]) {
            ("GET", [""]) => Ok(()),
            // As short as can be, for comparing the clocks.
            ("GET", ["now"]) => return (200, json!({"now": (self.clock)()})),
            ("POST", [""]) => self.begin(by, v),
            ("POST", [id, what]) => self.does(by, id, what, v),
            _ => Err((404, "path")),
        };
        if self.held().n != before {
            self.house.told();
        }
        match r {
            Ok(()) => (200, self.view(by)),
            Err((code, why)) => (code, json!({"why": why})),
        }
    }

    /// Those of `ask` that may be asked: they are there, and may watch it.
    fn those(&self, by: &By, v: &Value, title: &Value) -> Vec<String> {
        let l = v["ask"].as_array().into_iter().flatten().filter_map(|w| w.as_str()).filter(|w| !w.is_empty() && *w != by.who).take(PEOPLE);
        l.filter(|w| self.house.is(w) && self.house.may_see(w, title)).map(String::from).collect()
    }

    fn begin(&self, by: &By, v: &Value) -> Answer {
        let t = title(v)?;
        if !self.house.may_see(&by.who, &t) {
            return Err((403, "limit"));
        }
        let ask = self.those(by, v, &t);
        let now = (self.clock)();
        let mut id = [0; 8];
        getrandom::getrandom(&mut id).map_err(|_| (500, "chance"))?;
        let id: String = id.iter().map(|b| format!("{b:02x}")).collect();
        let mut l = self.held();
        if l.l.len() >= ROOMS {
            return Err((429, "many"));
        }
        l.leave(&by.device, "", now);
        let place = Place { at: ms(v, "at").unwrap_or(0), when: now, runs: false, step: 1 };
        l.l.push(Room { id, title: t, want: true, place, begun: false, members: vec![Member::new(by, now)], asks: vec![], patient: now + PATIENCE, said: (0, by.who.clone(), "in") });
        let i = l.l.len() - 1;
        l.ask(i, &by.who, ask, now);
        l.l[i].settle(now);
        Ok(())
    }

    fn does(&self, by: &By, id: &str, what: &str, v: &Value) -> Answer {
        let now = (self.clock)();
        // Home is asked before the rooms are held.
        let old = self.held().l.iter().find(|r| r.id == id).map(|r| (r.title.clone(), r.members.iter().map(|m| m.by.who.clone()).collect::<Vec<_>>())).ok_or((404, "room"))?;
        let new = if what == "title" { Some(title(v)?) } else { None };
        let ask = if what == "ask" { self.those(by, v, &old.0) } else { vec![] };
        if what == "in" && !self.house.may_see(&by.who, &old.0) {
            return Err((403, "limit"));
        }
        if let Some(t) = &new
            && !old.1.iter().all(|w| self.house.may_see(w, t))
        {
            return Err((403, "limit"));
        }

        let mut l = self.held();
        let i = l.l.iter().position(|r| r.id == id).ok_or((404, "room"))?;
        // What was just looked at has to be what is there now.
        let r = &l.l[i];
        if matches!(what, "in" | "title") && (r.title != old.0 || !r.members.iter().map(|m| &m.by.who).eq(&old.1)) {
            return Err((409, "step"));
        }
        let me = r.members.iter().position(|m| m.is(by));
        match what {
            "in" => {
                if me.is_none() {
                    let r = &l.l[i];
                    // Another device of somebody who is in needs no question.
                    if r.asks.iter().all(|a| a.who != by.who) && r.members.iter().all(|m| m.by.who != by.who) {
                        return Err((403, "asked"));
                    }
                    if r.members.len() >= PEOPLE {
                        return Err((429, "many"));
                    }
                    l.leave(&by.device, id, now);
                    let i = l.l.iter().position(|r| r.id == id).ok_or((404, "room"))?;
                    let r = &mut l.l[i];
                    r.asks.retain(|a| a.who != by.who);
                    // Somebody else took over this device.
                    r.members.retain(|m| m.by.device != by.device);
                    r.members.push(Member { late: r.begun, ..Member::new(by, now) });
                    r.settle(now);
                    l.tell(format!("w:{}", by.who));
                    l.say(i, &by.who, "in");
                }
                return Ok(());
            }
            "no" => {
                let r = &mut l.l[i];
                let had = r.asks.len();
                r.asks.retain(|a| a.who != by.who);
                if r.asks.len() == had {
                    return Err((404, "room"));
                }
                r.settle(now);
                l.tell(format!("w:{}", by.who));
                l.say(i, &by.who, "no");
                return Ok(());
            }
            _ => {}
        }
        let m = me.ok_or((404, "room"))?;
        l.l[i].members[m].heard = now;
        if std::mem::take(&mut l.l[i].members[m].lost) {
            l.touch(i);
        }
        let r = &mut l.l[i];
        let was = r.now(now);
        // Where the one who presses is counts, when that is about where the room is.
        let near = |r: &Room| ms(v, "at").filter(|a| r.live() || (a - was).abs() <= 2000).unwrap_or(was);
        match what {
            "out" => l.leave(&by.device, "", now),
            "ask" => l.ask(i, &by.who, ask, now),
            "pause" if r.want => {
                r.place.at = near(r);
                r.want = false;
                (r.place.runs, r.place.when) = (false, now);
                l.say(i, &by.who, "pause");
            }
            "go" if !r.want || !r.begun => {
                // Whoever presses it does not want to wait for those who did not come yet.
                (r.want, r.patient) = (true, now);
                r.settle(now);
                l.say(i, &by.who, "go");
            }
            "pause" | "go" => {}
            "to" => {
                if r.live() {
                    return Err((409, "live"));
                }
                let at = ms(v, "at").ok_or((400, "bad"))?.min(r.title["ms"].as_i64().filter(|m| *m > 0).unwrap_or(i64::MAX));
                r.move_to(at, now);
                l.say(i, &by.who, "to");
            }
            "title" => {
                // At the end of an episode all apps ask for the next one; the first of them counts.
                if v["step"].as_u64() != Some(r.place.step) {
                    return Err((409, "step"));
                }
                r.title = new.unwrap_or_default();
                r.want = true;
                r.move_to(ms(v, "at").unwrap_or(0), now);
                r.settle(now);
                l.say(i, &by.who, "title");
            }
            "am" => {
                if l.am(i, m, v, now) {
                    l.touch(i);
                }
            }
            _ => return Err((404, "path")),
        }
        Ok(())
    }

    /// Once a second. What changes only because time goes by.
    pub fn tick(&self) {
        let now = (self.clock)();
        let mut l = self.held();
        let before = l.n;
        for i in (0..l.l.len()).rev() {
            let r = &mut l.l[i];
            let mut news = false;
            for m in &mut r.members {
                if !m.lost && now - m.heard > LOST {
                    m.lost = true;
                    news = true;
                }
            }
            news |= r.settle(now);
            let old: Vec<String> = r.asks.iter().filter(|a| now - a.at > ASKED).map(|a| a.who.clone()).collect();
            r.asks.retain(|a| now - a.at <= ASKED);
            let gone: Vec<String> = r.members.iter().filter(|m| now - m.heard > GONE).map(|m| m.by.device.clone()).collect();
            if news || !old.is_empty() {
                l.touch(i);
            }
            old.into_iter().for_each(|w| l.tell(format!("w:{w}")));
            for d in gone {
                l.leave(&d, "", now);
            }
        }
        let news = l.n != before;
        drop(l);
        if news {
            self.house.told();
        }
    }

    /// A device or a person was removed from the home, or somebody has a new limit: whoever may not be in a room any more leaves it, and is asked no more.
    pub fn look_again(&self, there: impl Fn(&By) -> bool) {
        let now = (self.clock)();
        let l: Vec<(By, Value)> = self.held().l.iter().flat_map(|r| r.members.iter().map(|m| (m.by.clone(), r.title.clone()))).collect();
        let out: Vec<By> = l.into_iter().filter(|(b, t)| !there(b) || !self.house.may_see(&b.who, t)).map(|x| x.0).collect();
        let asked: Vec<(String, String, Value)> = self.held().l.iter().flat_map(|r| r.asks.iter().map(|a| (r.id.clone(), a.who.clone(), r.title.clone()))).collect();
        let not: Vec<(String, String, Value)> = asked.into_iter().filter(|(_, w, t)| !self.house.is(w) || !self.house.may_see(w, t)).collect();
        if out.is_empty() && not.is_empty() {
            return;
        }
        for (id, who, _) in not {
            let mut l = self.held();
            if let Some(i) = l.l.iter().position(|r| r.id == id) {
                l.l[i].asks.retain(|a| a.who != who);
                l.l[i].settle(now);
                l.tell(format!("w:{who}"));
                l.touch(i);
            }
        }
        out.iter().for_each(|b| self.held().leave(&b.device, "", now));
        self.house.told();
    }
}

impl Member {
    fn is(&self, by: &By) -> bool {
        self.by.device == by.device && self.by.who == by.who
    }
    fn new(by: &By, now: i64) -> Member {
        Member { by: by.clone(), ready: false, since: now, late: false, lost: false, heard: now, trip: 0, waited: vec![] }
    }
}

impl Rooms {
    /// How it is with one of them. True when the others have to know.
    fn am(&mut self, i: usize, m: usize, v: &Value, now: i64) -> bool {
        let r = &mut self.l[i];
        let was = r.now(now);
        let (live, runs, step) = (r.live(), r.place.runs, r.place.step);
        let x = &mut r.members[m];
        let mut news = false;
        x.trip = ms(v, "trip").unwrap_or(0).min(5000);
        // What it says is about a place where the room is not any more.
        if v["step"].as_u64() != Some(step) {
            return news;
        }
        let ready = text(v, "is") != "loading";
        if ready != x.ready {
            news = true;
            x.ready = ready;
            let steady = now - std::mem::replace(&mut x.since, now) >= STEADY;
            if !ready {
                x.waited.retain(|t| now - t < 300_000);
                // A bad line would stop everybody again and again.
                x.late = x.late && !steady || x.waited.len() >= 3;
                if !x.late && runs && !live {
                    x.waited.push(now);
                    // It goes on where the slow one stopped, so nobody misses anything.
                    let at = ms(v, "at").filter(|a| (was - 10_000..=was).contains(a)).unwrap_or(was);
                    r.place = Place { at, when: now, runs: false, step };
                }
            }
        }
        r.settle(now) || news
    }
}
