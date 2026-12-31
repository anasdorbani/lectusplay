//! The calls under `/v1/recordings`: see the top of the crate.

use crate::plan::{Planned, Will, Wish};
use crate::recorder::{Kept, Recorder, random};
use crate::same;
use crate::source::held;
use crate::types::*;
use crate::{feed::World, tuner, words};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::path::Path;
use std::sync::atomic::Ordering::SeqCst;
use std::time::Duration;

const DAY: i64 = 86_400_000;

type Answer = Result<Value, (u16, &'static str)>;

/// Only this is taken from outside; the rest of a rule is Home's to know.
#[derive(Deserialize)]
struct New {
    #[serde(default)]
    kind: Kind,
    sid: String,
    channel: String,
    start: i64,
    stop: i64,
    #[serde(default)]
    title: String,
    #[serde(default)]
    sub: String,
    #[serde(default)]
    about: String,
}

fn short(s: &str, most: usize) -> String {
    s.chars().filter(|c| !c.is_control()).take(most).collect()
}

/// Changes what a rule says, as far as it is good.
fn change(r: &mut Rule, v: &Map<String, Value>) -> Result<(), (u16, &'static str)> {
    let bad = (400, "bad");
    let yes = |k: &str, to: &mut bool| -> Result<(), (u16, &'static str)> {
        if let Some(x) = v.get(k) {
            *to = x.as_bool().ok_or(bad)?;
        }
        Ok(())
    };
    yes("only_new", &mut r.only_new)?;
    yes("any_channel", &mut r.any_channel)?;
    yes("same_time", &mut r.same_time)?;
    let number = |k: &str, most: u64| v.get(k).map(|x| x.as_u64().filter(|n| *n <= most).ok_or(bad)).transpose();
    if let Some(n) = number("keep", 1000)? {
        r.keep = n as u32;
    }
    if let Some(n) = number("days", 3650)? {
        r.days = n as u32;
    }
    if let Some(n) = number("week", 127)? {
        r.week = n as u8;
    }
    for (k, to, most) in [("before", &mut r.before, 180), ("after", &mut r.after, 360)] {
        match v.get(k) {
            None => {}
            Some(Value::Null) => *to = None,
            Some(x) => *to = Some(x.as_u64().filter(|n| *n <= most).ok_or(bad)? as u32),
        }
    }
    Ok(())
}

fn of_airing(a: &Airing) -> Map<String, Value> {
    let v = json!({"sid": a.sid, "channel": a.channel, "name": a.name, "start": a.start, "stop": a.stop, "title": a.title, "sub": a.sub, "about": a.about, "season": a.season, "number": a.number, "picture": a.picture, "film": a.film, "date": a.date});
    if let Value::Object(m) = v { m } else { Map::new() }
}
fn with(mut m: Map<String, Value>, v: Value) -> Value {
    if let Value::Object(o) = v {
        m.extend(o);
    }
    Value::Object(m)
}
fn of_planned(p: &Planned, mine: bool) -> Value {
    let clash = p.clash.as_ref().map(|c| json!({"at": c.at, "wanted": c.wanted, "most": c.most, "others": c.others, "again": c.again.iter().map(|a| json!({"sid": a.sid, "channel": a.channel, "name": a.name, "start": a.start, "stop": a.stop})).collect::<Vec<_>>()}));
    with(
        of_airing(&p.airing),
        json!({"id": p.id, "rule": p.rule, "mine": mine, "will": p.will, "from": p.from, "to": p.to, "moved": p.moved, "past": p.past, "gone": p.gone, "head": p.title, "words": p.words, "clash": clash}),
    )
}
fn of_rule(r: &Rule, mine: bool) -> Value {
    with(
        of_airing(&r.airing),
        json!({"id": r.id, "kind": r.kind, "mine": mine, "only_new": r.only_new, "any_channel": r.any_channel, "same_time": r.same_time, "keep": r.keep, "days": r.days, "before": r.before, "after": r.after, "week": r.week}),
    )
}

impl Recorder {
    /// Answers a call: the code, and what is said.
    pub fn answer(&self, by: &By, method: &str, path: &str, body: &Value) -> (u16, Value) {
        let path = path.split('?').next().unwrap_or("").strip_prefix("/v1/recordings").unwrap_or("-");
        let p: Vec<&str> = path.split('/').skip(1).filter(|x| !x.is_empty()).collect();
        let r = match (method, p.as_slice()) {
            _ if !path.is_empty() && !path.starts_with('/') => Err((404, "path")),
            ("GET", []) => Ok(self.list(by)),
            (_, ["settings" | "tuners" | "look"]) if !by.admin => Err((403, "own")),
            ("GET", ["settings"]) => Ok(json!(self.all.set())),
            ("PUT", ["settings"]) => self.put_settings(body),
            ("POST", ["tuners"]) => Ok(self.tuners(body)),
            ("POST", ["look"]) => {
                self.look();
                Ok(json!({}))
            }
            ("DELETE", [id]) => self.of(by, id).and_then(|r| self.delete(&r)),
            ("DELETE", ["rule", id]) => self.rule_of(by, id).and_then(|r| {
                self.stop_rule(&r.id);
                self.keep(|s| s.no_rule(&r.id))
            }),
            // All else is recording.
            _ if !by.admin && !self.all.home.may_record(&by.who) => Err((403, "record")),
            ("POST", []) => self.add(by, body),
            ("PUT", ["rule", id]) => self.rule_of(by, id).and_then(|mut r| {
                change(&mut r, body.as_object().ok_or((400, "bad"))?)?;
                let r = self.keep(|s| s.rule(r));
                self.all.replan();
                r
            }),
            ("POST", ["order"]) => self.order(by, body),
            ("POST", ["skip", id]) => self.planned_of(by, id).and_then(|p| {
                let w = (body["skip"] != false).then_some(Wish::Skip);
                let r = self.keep(|s| s.wish(&p.id, w));
                self.all.replan();
                r
            }),
            ("POST", ["take", id]) => self.planned_of(by, id).and_then(|p| self.take(by, &p, body)),
            ("POST", ["stop", id]) => self.of(by, id).and_then(|r| self.stop(&r)),
            ("PUT", [id]) => self.of(by, id).and_then(|r| self.put(r, body)),
            _ => Err((404, "path")),
        };
        r.map_or_else(|(code, why)| (code, json!({"why": why})), |v| (200, v))
    }

    /// Writes something down and says so, when nothing is locked any more.
    fn keep(&self, f: impl FnOnce(&mut Kept) -> std::io::Result<()>) -> Answer {
        let r = f(&mut held(&self.all.state));
        r.map_err(|_| (507, "room"))?;
        self.all.changed();
        Ok(json!({}))
    }

    fn list(&self, by: &By) -> Value {
        let (set, all, rules) = {
            let s = held(&self.all.state);
            (s.set.clone(), s.recordings.values().filter(|r| r.state != State::Gone).cloned().collect::<Vec<_>>(), s.rules.clone())
        };
        let may = |a: &Airing| by.admin || self.all.may_see(&by.who, a);
        let mine = |who: &str| by.admin || by.who == who;
        let mut l: Vec<Recording> = all.into_iter().filter(|r| may(&r.airing)).collect();
        // What runs first, then the newest.
        l.sort_by_key(|r| (r.state != State::Now, std::cmp::Reverse(r.from)));
        let tapes = held(&self.all.tapes).clone();
        let recordings: Vec<Value> = l
            .iter()
            .map(|r| {
                let is = tapes.get(&r.id).map(|t| t.stand());
                let (bytes, seconds, missing) = is.map_or((r.bytes, r.length, r.missing), |i| (i.bytes, i.seconds as u32, (i.missing / 1000) as u32));
                with(
                    of_airing(&r.airing),
                    json!({"id": r.id, "rule": r.rule, "state": r.state, "mine": mine(&r.who), "from": r.from, "to": r.to, "seconds": seconds, "bytes": bytes, "missing": missing, "late": r.late, "holes": r.holes, "parts": r.parts, "words": r.words, "keep": r.keep, "until": r.until, "past": r.past, "marks": r.marks}),
                )
            })
            .collect();
        let planned = self.planned();
        let planned: Vec<Value> = planned.iter().filter(|p| may(&p.airing)).map(|p| of_planned(p, mine(&p.who))).collect();
        let series: Vec<Value> = rules.iter().filter(|r| (r.kind == Kind::Series || r.week > 0) && may(&r.airing)).map(|r| of_rule(r, mine(&r.who))).collect();
        let (used, free) = self.all.space();
        json!({"recordings": recordings, "planned": planned, "series": series, "space": {"used": used, "limit": (set.limit as u64) << 30, "free": free, "spare": (set.free as u64) << 30}})
    }

    fn of(&self, by: &By, id: &str) -> Result<Recording, (u16, &'static str)> {
        let r = held(&self.all.state).recordings.get(id).filter(|r| r.state != State::Gone).cloned().ok_or((404, "path"))?;
        if by.admin || r.who == by.who { Ok(r) } else { Err((403, "own")) }
    }
    fn rule_of(&self, by: &By, id: &str) -> Result<Rule, (u16, &'static str)> {
        let r = held(&self.all.state).rules.iter().find(|r| r.id == id).cloned().ok_or((404, "path"))?;
        if by.admin || r.who == by.who { Ok(r) } else { Err((403, "own")) }
    }
    fn planned_of(&self, by: &By, id: &str) -> Result<Planned, (u16, &'static str)> {
        let p = held(&self.all.plan).iter().find(|p| p.id == id).cloned().ok_or((404, "path"))?;
        if by.admin || p.who == by.who { Ok(p) } else { Err((403, "own")) }
    }

    fn add(&self, by: &By, body: &Value) -> Answer {
        let n = New::deserialize(body).map_err(|_| (400, "bad"))?;
        let now = self.all.now();
        if n.start <= 0 || n.stop <= n.start || n.stop - n.start > DAY || n.start > now + 400 * DAY || n.kind != Kind::Time && same::same(&n.title).is_empty() && n.title.trim().is_empty() {
            return Err((400, "bad"));
        }
        let s = self.all.source(&n.sid).ok_or((404, "channel"))?;
        // Its channels say what somebody may see. When it does not answer now, it is recorded when it does.
        let _ = s.load(Duration::from_secs(86_400), &self.all.cancel);
        let channel = s.channel(&n.channel);
        if s.known() && channel.is_none() {
            return Err((404, "channel"));
        }
        let mut a = Airing { sid: n.sid, channel: n.channel, start: n.start, stop: n.stop, title: short(&n.title, 300), sub: short(&n.sub, 300), about: short(&n.about, 2000), ..Airing::default() };
        a.name = channel.as_ref().map(|c| c.title.name.clone()).unwrap_or_default();
        if n.kind == Kind::Time {
            if a.title.trim().is_empty() {
                a.title.clone_from(&a.name);
            }
        } else {
            same::tidy(&mut a);
            // The guide knows more than the app.
            if let Some(f) = self.all.find(&a) {
                a = f;
            }
        }
        if !by.admin && !self.all.may_see(&by.who, &a) {
            return Err((404, "channel"));
        }
        let mut r = Rule { id: random(), who: by.who.clone(), kind: n.kind, airing: a, made: now, ..Rule::default() };
        if let Some(m) = body.as_object() {
            change(&mut r, m)?;
        }
        if r.kind != Kind::Time {
            r.week = 0;
        }
        // Behind all others, but one recording is more than one of a series.
        let id = {
            let mut s = held(&self.all.state);
            let twice = s.rules.iter().find(|x| {
                x.who == r.who
                    && x.kind == r.kind
                    && if r.kind == Kind::Series {
                        same::series(&x.airing, &r.airing)
                    } else {
                        (&x.airing.sid, &x.airing.channel, x.airing.start) == (&r.airing.sid, &r.airing.channel, r.airing.start)
                    }
            });
            if let Some(x) = twice {
                r.id.clone_from(&x.id);
                (r.order, r.made) = (x.order, x.made);
            } else if r.kind == Kind::Series {
                r.order = s.rules.iter().map(|x| x.order + 1).max().unwrap_or(0).max(1000);
            } else {
                r.order = s.rules.iter().filter(|x| x.kind != Kind::Series).map(|x| x.order + 1).max().unwrap_or(0);
            }
            let id = r.id.clone();
            s.rule(r.clone()).map_err(|_| (507, "room"))?;
            id
        };
        self.all.replan();
        let plan = self.planned();
        let mut l: Vec<Value> = plan.iter().filter(|p| p.rule == id).map(|p| of_planned(p, true)).collect();
        if l.is_empty() && r.kind == Kind::Once {
            // Somebody has it already, maybe at another time.
            let same = |p: &&Planned| same::series(&p.airing, &r.airing) && same::episode(&p.airing, &r.airing);
            l.extend(plan.iter().find(same).map(|p| of_planned(p, by.admin || p.who == by.who)));
        }
        if l.is_empty() && r.kind != Kind::Series && r.airing.stop <= now {
            let _ = held(&self.all.state).no_rule(&id);
            return Err((409, "over"));
        }
        self.all.tend_now.store(true, SeqCst);
        self.all.changed();
        Ok(json!({"id": id, "planned": l}))
    }

    fn order(&self, by: &By, body: &Value) -> Answer {
        let ids: Vec<&str> = body["ids"].as_array().ok_or((400, "bad"))?.iter().filter_map(Value::as_str).collect();
        let l = ids.iter().map(|id| self.rule_of(by, id)).collect::<Result<Vec<_>, _>>()?;
        // They change places among themselves, and those of others stay where they are.
        let mut places: Vec<i64> = l.iter().map(|r| r.order).collect();
        places.sort_unstable();
        for i in 1..places.len() {
            places[i] = places[i].max(places[i - 1] + 1);
        }
        for (r, order) in l.into_iter().zip(places) {
            held(&self.all.state).rule(Rule { order, ..r }).map_err(|_| (507, "room"))?;
        }
        self.all.replan();
        self.keep(|_| Ok(()))
    }

    fn take(&self, by: &By, p: &Planned, body: &Value) -> Answer {
        let (sid, channel, start) = (body["sid"].as_str().ok_or((400, "bad"))?, body["channel"].as_str().ok_or((400, "bad"))?, body["start"].as_i64().ok_or((400, "bad"))?);
        let r = self.rule_of(by, &p.rule)?;
        if r.kind == Kind::Once {
            let of = Airing { sid: sid.into(), channel: channel.into(), start, ..r.airing.clone() };
            let a = self.all.find(&of).filter(|a| by.admin || self.all.may_see(&by.who, a)).ok_or((404, "path"))?;
            self.keep(|s| s.rule(Rule { airing: a, ..r }))?;
        } else {
            self.keep(|s| s.wish(&p.id, Some(Wish::Take(sid.into(), channel.into(), start))))?;
        }
        self.all.replan();
        Ok(json!({}))
    }

    fn stop(&self, r: &Recording) -> Answer {
        if r.state != State::Now {
            return Err((404, "path"));
        }
        {
            let mut s = held(&self.all.state);
            if let Some(x) = s.recordings.get(&r.id).cloned() {
                s.keep(Recording { stopped: true, ..x });
            }
        }
        if let Some(t) = held(&self.all.tapes).get(&r.id) {
            t.stop();
        }
        self.keep(|_| Ok(()))
    }
    /// What runs for a rule that is taken back ends too.
    fn stop_rule(&self, id: &str) {
        let l: Vec<Recording> = held(&self.all.state).recordings.values().filter(|r| r.rule == id && r.state == State::Now).cloned().collect();
        l.iter().for_each(|r| drop(self.stop(r)));
    }

    fn delete(&self, r: &Recording) -> Answer {
        if r.state == State::Now {
            self.stop(r)?;
            // Its connection still writes; when it is over the file goes with the rest.
            for _ in 0..100 {
                if !held(&self.all.tapes).contains_key(&r.id) || self.all.over.load(SeqCst) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
        }
        if !self.all.delete(&r.id) {
            return Err((500, "file"));
        }
        self.keep(|_| Ok(()))
    }

    fn put(&self, r: Recording, body: &Value) -> Answer {
        let mut s = held(&self.all.state);
        let mut r = s.recordings.get(&r.id).cloned().ok_or((404, "path"))?;
        if let Some(k) = body.get("keep") {
            r.keep = k.as_bool().ok_or((400, "bad"))?;
        }
        if let Some(d) = body.get("days") {
            let d = d.as_i64().filter(|d| (0..=3650).contains(d)).ok_or((400, "bad"))?;
            r.until = if d == 0 { 0 } else { self.all.now() + d * DAY };
        }
        s.keep(r);
        drop(s);
        self.keep(|_| Ok(()))
    }

    fn put_settings(&self, body: &Value) -> Answer {
        let Value::Object(b) = body else { return Err((400, "bad")) };
        let had = self.all.set();
        let Value::Object(mut m) = json!(had) else { return Err((400, "bad")) };
        m.extend(b.iter().filter(|x| m.contains_key(x.0)).map(|(k, v)| (k.clone(), v.clone())).collect::<Vec<_>>());
        let set = Settings::deserialize(Value::Object(m)).map_err(|_| (400, "bad"))?;
        if set.before > 180 || set.after > 360 || set.screens.values().any(|n| *n > 64) || !set.zone.is_empty() && !words::known(&set.zone) {
            return Err((400, "bad"));
        }
        if set.folder != had.folder && !set.folder.is_empty() {
            let p = Path::new(&set.folder);
            if !p.is_absolute() || p.components().any(|c| c.as_os_str() == "..") {
                return Err((400, "folder"));
            }
            // Whether Home may write there is found out now and not at night.
            let probe = p.join(format!(".lectusplay-{}", random()));
            if std::fs::create_dir_all(p).and_then(|()| std::fs::write(&probe, b"")).and_then(|()| std::fs::remove_file(&probe)).is_err() {
                return Err((400, "folder"));
            }
        }
        {
            let mut s = held(&self.all.state);
            s.store.set("set", &set).map_err(|_| (507, "room"))?;
            s.set = set.clone();
        }
        self.all.replan();
        self.all.changed();
        Ok(json!(set))
    }

    fn tuners(&self, body: &Value) -> Value {
        let l = match body["address"].as_str().map(str::trim).filter(|a| !a.is_empty()) {
            Some(a) => tuner::look(a.trim_start_matches("http://").trim_end_matches('/'), &self.all.cancel).into_iter().collect(),
            None => tuner::find(None, &self.all.cancel),
        };
        json!({"found": l})
    }

    /// Whether anything of this is lost, to say it where it is seen.
    pub fn lost(&self) -> usize {
        held(&self.all.plan).iter().filter(|p| p.will == Will::Lost).count()
    }
}
