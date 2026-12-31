//! Rooms with devices that are none: each with a clock that is wrong, a line that takes its time, and a player that is not exact. Time is made up, so an hour takes a moment.

use lectusplay_together::*;
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicI64, Ordering::SeqCst};
use std::sync::{Arc, Mutex};

const T: i64 = 1_798_700_000_000;

struct Limits(Arc<Mutex<Vec<(String, String)>>>);
impl House for Limits {
    fn may_see(&self, who: &str, title: &Value) -> bool {
        !self.0.lock().unwrap().iter().any(|(w, t)| w == who && title["name"] == t.as_str())
    }
    fn is(&self, who: &str) -> bool {
        who != "nobody"
    }
}
struct Home {
    t: Together,
    now: Arc<AtomicI64>,
    limits: Arc<Mutex<Vec<(String, String)>>>,
}
fn home() -> Home {
    let (now, limits) = (Arc::new(AtomicI64::new(T)), Arc::new(Mutex::new(vec![])));
    let n = now.clone();
    Home { t: Together::new(Box::new(Limits(limits.clone())), Arc::new(move || n.load(SeqCst))), now, limits }
}
fn by(who: &str) -> By {
    By { device: format!("{who}-tv"), name: "Living room".into(), who: who.into() }
}
fn film() -> Value {
    json!({"sid": "aa", "kind": 1, "id": "7", "name": "Metropolis", "ms": 9_000_000})
}
impl Home {
    fn go(&self, ms: i64) {
        for _ in 0..ms / 1000 {
            self.now.fetch_add(1000, SeqCst);
            self.t.tick();
        }
        self.now.fetch_add(ms % 1000, SeqCst);
    }
    fn say(&self, who: &str, path: &str, v: Value) -> (u16, Value) {
        self.t.answer(&by(who), "POST", path, &v)
    }
    fn room(&self, who: &str) -> Value {
        self.t.view(&by(who))["room"].clone()
    }
    fn am(&self, who: &str, is: &str, at: i64) {
        let r = self.room(who);
        assert_eq!(self.say(who, &format!("/{}/am", r["id"].as_str().unwrap()), json!({"is": is, "at": at, "step": r["step"], "trip": 20})).0, 200);
    }
    /// All are there and it runs.
    fn started(&self, l: &[&str]) -> String {
        let r = self.say(l[0], "", json!({"title": film(), "ask": &l[1..]}));
        assert_eq!(r.0, 200, "{}", r.1);
        let id = r.1["room"]["id"].as_str().unwrap().to_string();
        l[1..].iter().for_each(|w| assert_eq!(self.say(w, &format!("/{id}/in"), json!({})).0, 200));
        l.iter().for_each(|w| self.am(w, "in", 0));
        assert_eq!(self.room(l[0])["runs"], true);
        id
    }
}

#[test]
fn the_examples_hold() {
    let v: Value = serde_json::from_str(include_str!("together.json")).unwrap();
    for c in v["follow"].as_array().unwrap() {
        let (r, m) = (&c["room"], &c["me"]);
        let (n, b) = (|v: &Value| v.as_i64().unwrap(), |v: &Value| v.as_bool().unwrap());
        let r = Place { at: n(&r["at"]), when: n(&r["when"]), runs: b(&r["runs"]), step: n(&r["step"]) as u64 };
        let m = Me { ms: n(&m["ms"]), step: n(&m["step"]) as u64, plays: b(&m["plays"]), loads: b(&m["loads"]), speeds: b(&m["speeds"]), fixing: b(&m["fixing"]), cost: n(&m["cost"]) };
        let is = match follow(&r, &m, n(&c["now"])) {
            Do::Play(s) => json!(["play", s]),
            Do::Stand => json!(["stand"]),
            Do::Jump(t) => json!(["jump", t]),
            Do::Wait => json!(["wait"]),
        };
        assert_eq!(is, c["do"], "{}", c["name"]);
    }
}

#[test]
fn asked_and_in() {
    let h = home();
    let r = h.say("sam", "", json!({"title": film(), "at": 5000, "ask": ["noor", "alex", "nobody", "sam"]}));
    let id = r.1["room"]["id"].as_str().unwrap().to_string();
    assert_eq!((r.0, &r.1["room"]["asked"], &r.1["room"]["runs"], &r.1["room"]["at"]), (200, &json!(["noor", "alex"]), &json!(false), &json!(5000)));
    let v = h.t.view(&by("noor"));
    assert_eq!((v["asks"][0]["from"].as_str(), v["asks"][0]["title"]["name"].as_str(), v["room"].is_null()), (Some("sam"), Some("Metropolis"), true));
    // Sam is ready, but waits for the others for a while.
    h.am("sam", "in", 5000);
    assert_eq!((h.room("sam")["runs"].clone(), h.room("sam")["waits"].clone()), (json!(false), json!(["alex", "noor"])));
    let mark = h.t.mark(&by("noor"));
    assert_eq!(h.say("noor", &format!("/{id}/in"), json!({})).1["asks"], json!([]));
    assert!(h.t.mark(&by("noor")) > mark);
    assert_eq!(h.say("alex", &format!("/{id}/no"), json!({})).0, 200);
    assert_eq!((h.room("sam")["said"]["who"].as_str(), h.room("sam")["said"]["what"].as_str()), (Some("alex"), Some("no")));
    h.am("noor", "loading", 0);
    assert_eq!(h.room("sam")["waits"], json!(["noor"]));
    h.am("noor", "in", 5000);
    let r = h.room("sam");
    assert_eq!((&r["runs"], r["when"].as_i64(), &r["at"], r["people"].as_array().unwrap().len()), (&json!(true), Some(T + 700), &json!(5000), 2), "{r}");
    // Who was not asked, and what is not there.
    assert_eq!((h.say("alex", &format!("/{id}/in"), json!({})).0, h.say("alex", &format!("/{id}/to"), json!({"at": 1})).0, h.say("sam", "/x/in", json!({})).0), (403, 404, 404));
    // The last one takes the light out.
    assert_eq!(h.say("noor", &format!("/{id}/out"), json!({})).1["room"], Value::Null);
    assert_eq!(h.say("sam", &format!("/{id}/out"), json!({})).0, 200);
    assert_eq!(h.say("sam", &format!("/{id}/go"), json!({})).0, 404);
}

#[test]
fn nobody_comes() {
    let h = home();
    let id = h.say("sam", "", json!({"title": film(), "ask": ["noor", "alex"]})).1["room"]["id"].as_str().unwrap().to_string();
    h.am("sam", "in", 0);
    for _ in 0..5 {
        h.go(10_000);
        h.am("sam", "in", 0);
    }
    assert_eq!(h.room("sam")["runs"], false);
    h.go(10_000);
    h.am("sam", "in", 0);
    assert_eq!(h.room("sam")["runs"], true, "a minute is enough");
    // Noor comes later: the room does not stop for that.
    assert_eq!(h.say("noor", &format!("/{id}/in"), json!({})).1["room"]["runs"], true);
    // Alex never says a word.
    for _ in 0..60 {
        h.go(10_000);
        h.am("sam", "in", 0);
        h.am("noor", "in", 0);
    }
    assert_eq!((h.t.view(&by("alex"))["asks"].clone(), h.room("sam")["runs"].clone()), (json!([]), json!(true)));
    // Or whoever began it does not want to wait.
    let id = h.say("sam", "", json!({"title": film(), "ask": ["alex"]})).1["room"]["id"].as_str().unwrap().to_string();
    h.am("sam", "in", 0);
    assert_eq!(h.say("sam", &format!("/{id}/go"), json!({})).1["room"]["runs"], true);
}

#[test]
fn pause_and_move() {
    let h = home();
    let id = h.started(&["sam", "noor"]);
    h.go(10_700);
    let p = |who: &str, what: &str, v: Value| h.say(who, &format!("/{id}/{what}"), v);
    let r = p("noor", "pause", json!({"at": 9_900})).1["room"].clone();
    assert_eq!((&r["at"], &r["runs"], &r["want"], r["said"]["what"].as_str()), (&json!(9_900), &json!(false), &json!(false), Some("pause")));
    h.go(5000);
    assert_eq!(p("sam", "go", json!({})).1["room"]["at"], 9_900);
    h.go(1700);
    assert_eq!(p("sam", "pause", json!({"at": 5_000_000})).1["room"]["at"], 10_900, "somebody who is elsewhere does not take all along");
    // Somebody moves while it stands: it stands there.
    let r = p("sam", "to", json!({"at": 60_000})).1["room"].clone();
    assert_eq!((&r["at"], &r["step"], &r["waits"]), (&json!(60_000), &json!(2), &json!(["noor", "sam"])));
    // What was said about the place before does not count.
    assert_eq!(h.say("noor", &format!("/{id}/am"), json!({"is": "in", "step": 1})).1["room"]["waits"], json!(["noor", "sam"]));
    p("sam", "go", json!({}));
    h.am("sam", "in", 60_000);
    assert_eq!(h.room("sam")["runs"], false);
    h.am("noor", "in", 60_000);
    assert_eq!(h.room("sam")["runs"], true);
    assert_eq!((p("sam", "to", json!({"at": -5})).0, p("sam", "to", json!({"at": 1e9})).1["room"]["at"].clone()), (400, json!(9_000_000)));
    // Both apps want the next episode at the same moment.
    let next = json!({"title": {"name": "Next", "ms": 5000}, "step": h.room("sam")["step"]});
    assert_eq!((p("sam", "title", next.clone()).0, p("noor", "title", next).0), (200, 409));
    assert_eq!((h.room("noor")["title"]["name"].as_str(), h.room("noor")["at"].as_i64()), (Some("Next"), Some(0)));
    h.am("sam", "in", 0);
    h.am("noor", "in", 0);
    h.go(14_000);
    assert_eq!(p("sam", "pause", json!({})).1["room"]["at"], 5000, "not beyond the end");
}

#[test]
fn a_slow_one_is_waited_for() {
    let h = home();
    h.started(&["sam", "noor", "alex"]);
    let all = |is: &str, at: i64| ["sam", "noor"].iter().for_each(|w| h.am(w, is, at));
    h.go(10_700);
    h.am("alex", "loading", 9_200);
    let r = h.room("sam");
    assert_eq!((&r["runs"], &r["want"], &r["at"], &r["waits"], r["people"][2]["is"].as_str()), (&json!(false), &json!(true), &json!(9_200), &json!(["alex"]), Some("loading")));
    h.go(4000);
    h.am("alex", "in", 9_200);
    assert_eq!((&h.room("sam")["runs"], &h.room("sam")["at"]), (&json!(true), &json!(9_200)));
    // It takes too long: the others go on after a minute, and it comes later.
    all("in", 0);
    h.go(1000);
    h.am("alex", "loading", 0);
    for _ in 0..6 {
        assert_eq!(h.room("sam")["runs"], false);
        all("in", 0);
        h.am("alex", "loading", 0);
        h.go(10_000);
    }
    all("in", 0);
    assert_eq!((h.room("sam")["runs"].clone(), h.room("sam")["waits"].clone()), (json!(true), json!([])));
    h.am("alex", "in", 0);
    // It has to play for a while before anybody waits for it again.
    h.go(5000);
    h.am("alex", "loading", 0);
    assert_eq!(h.room("sam")["runs"], true);
    h.am("alex", "in", 0);
    all("in", 0);
    // The third time, and then no more.
    h.go(11_000);
    h.am("alex", "loading", 0);
    assert_eq!(h.room("sam")["runs"], false);
    h.am("alex", "in", 0);
    h.am("alex", "loading", 0);
    assert_eq!(h.room("sam")["runs"], true, "a bad line does not stop everybody all the time");
}

#[test]
fn somebody_is_gone() {
    let h = home();
    let id = h.started(&["sam", "noor"]);
    h.am("noor", "loading", 0);
    for _ in 0..2 {
        h.go(8000);
        h.am("sam", "in", 0);
    }
    assert_eq!((h.room("sam")["people"][1]["is"].as_str(), h.room("sam")["runs"].clone()), (Some("lost"), json!(true)));
    let mark = h.t.mark(&by("sam"));
    h.am("noor", "in", 0);
    assert!(h.t.mark(&by("sam")) > mark && h.room("sam")["people"][1]["is"] == "in");
    for _ in 0..31 {
        h.go(10_000);
        h.am("sam", "in", 0);
    }
    assert_eq!((h.room("sam")["people"].as_array().unwrap().len(), h.say("noor", &format!("/{id}/am"), json!({})).0), (1, 404));
    h.go(400_000);
    assert_eq!(h.t.view(&by("sam"))["room"], Value::Null);
}

#[test]
fn limits() {
    let h = home();
    h.limits.lock().unwrap().push(("kids".into(), "Metropolis".into()));
    assert_eq!(h.say("kids", "", json!({"title": film()})), (403, json!({"why": "limit"})));
    let v = h.say("sam", "", json!({"title": film(), "ask": ["kids", "noor"]})).1;
    assert_eq!(v["room"]["asked"], json!(["noor"]));
    let id = v["room"]["id"].as_str().unwrap().to_string();
    // A new limit while they watch.
    h.say("noor", &format!("/{id}/in"), json!({}));
    h.limits.lock().unwrap().push(("noor".into(), "Next".into()));
    assert_eq!(h.say("sam", &format!("/{id}/title"), json!({"title": {"name": "Next"}, "step": 1})).0, 403);
    h.limits.lock().unwrap().push(("noor".into(), "Metropolis".into()));
    h.t.look_again(|_| true);
    assert_eq!((h.room("noor"), h.room("sam")["people"].as_array().unwrap().len()), (Value::Null, 1));
    h.t.look_again(|b| b.who != "sam");
    assert_eq!(h.room("sam"), Value::Null);
}

#[test]
fn a_channel() {
    let h = home();
    let r = h.say("sam", "", json!({"title": {"name": "Regatta", "live": true}, "ask": ["noor"]})).1["room"].clone();
    let id = r["id"].as_str().unwrap().to_string();
    assert_eq!((&r["runs"], h.say("sam", &format!("/{id}/to"), json!({"at": 5})).0), (&json!(true), 409), "nobody waits, and nobody moves in it");
    assert_eq!(h.say("sam", &format!("/{id}/title"), json!({"title": {"name": "Tides", "live": true}, "step": 1})).1["room"]["title"]["name"], "Tides");
}

#[test]
fn strange_calls() {
    let h = home();
    let id = h.started(&["sam"]);
    for v in [
        json!(null),
        json!([]),
        json!({"title": 5, "at": "x", "ask": 5, "step": -1, "is": 7, "trip": -4e300}),
        json!({"title": {"name": "x".repeat(5000)}}),
        json!({"at": 1e300, "trip": 1e300, "title": {"ms": -5, "live": 7}}),
    ] {
        for p in ["", "/", "/x", "//", "/x/in"].iter().map(|p| p.to_string()).chain(["in", "no", "ask", "pause", "go", "to", "title", "am", "what"].iter().map(|w| format!("/{id}/{w}"))) {
            for m in ["GET", "POST", "PUT"] {
                h.t.answer(&by("sam"), m, &p, &v);
                h.t.answer(&By::default(), m, &p, &v);
            }
        }
        h.go(3000);
    }
    for i in 0..200 {
        h.say(&format!("p{i}"), "", json!({"title": film()}));
    }
    assert_eq!(h.say("p300", "", json!({"title": film()})).0, 429);
}

// ---- devices

/// A device with a player, somewhere. All of its times are made up from the one true time.
struct Device {
    by: By,
    /// How wrong its clock is, and how long a word takes there and back.
    wrong: i64,
    there: i64,
    back: i64,
    /// A jump takes so long.
    load: i64,
    speeds: bool,
    clock: Clock,
    // The player.
    ms: f64,
    speed: f64,
    until: i64,
    loading: bool,
    me: Me,
    room: Value,
    looks: VecDeque<i64>,
    /// On its way to it: when it comes, and what.
    post: VecDeque<(i64, Value)>,
    out: VecDeque<(i64, String, Value)>,
    mark: u64,
    said: i64,
    jumps: usize,
}
impl Device {
    fn new(who: &str, wrong: i64, there: i64, back: i64, load: i64, speeds: bool) -> Device {
        Device {
            by: by(who),
            wrong,
            there,
            back,
            load,
            speeds,
            clock: Clock::default(),
            ms: 0.,
            speed: 0.,
            until: 0,
            loading: false,
            me: Me { cost: 1000, ..Me::default() },
            room: Value::Null,
            looks: VecDeque::new(),
            post: VecDeque::new(),
            out: VecDeque::new(),
            mark: 0,
            said: 0,
            jumps: 0,
        }
    }
    fn send(&mut self, now: i64, what: &str, v: Value) {
        let id = self.room["id"].as_str().unwrap_or("").to_string();
        self.out.push_back((now + self.there, format!("/{id}/{what}"), v));
    }
    fn jump(&mut self, to: i64, now: i64) {
        (self.ms, self.speed, self.loading, self.until) = (to as f64, 0., true, now + self.load);
        self.looks.clear();
        self.jumps += 1;
    }
    /// Ten milliseconds go by.
    fn step(&mut self, h: &Home, now: i64) {
        while self.out.front().is_some_and(|x| x.0 <= now) {
            let (_, p, v) = self.out.pop_front().unwrap();
            h.t.answer(&self.by, "POST", &p, &v);
        }
        // What is new leaves Home at once.
        let m = h.t.mark(&self.by);
        if m != self.mark {
            self.mark = m;
            self.post.push_back((now + self.back, h.t.view(&self.by)));
        }
        while self.post.front().is_some_and(|x| x.0 <= now) {
            self.room = self.post.pop_front().unwrap().1["room"].clone();
        }
        // The clocks are compared now and then.
        if now % 10_000 == 0 || self.clock.trip() == 0 {
            let here = now + self.wrong;
            self.clock.heard(here, now + self.there, here + self.there + self.back);
        }
        self.ms += 10. * self.speed;
        if self.loading && now >= self.until {
            self.loading = false;
            self.me.cost = self.load;
            self.tell(now);
        }
        if self.room.is_null() || now % 50 != 0 {
            return;
        }
        // A player tells its place roughly.
        self.looks.push_back(self.ms as i64 + [0, 15, -20, 5, -5][(now / 50 % 5) as usize]);
        if self.looks.len() > 5 {
            self.looks.pop_front();
        }
        let mut l: Vec<i64> = self.looks.iter().copied().collect();
        l.sort_unstable();
        let r = Place { at: self.room["at"].as_i64().unwrap(), when: self.room["when"].as_i64().unwrap(), runs: self.room["runs"] == true, step: self.room["step"].as_u64().unwrap() };
        self.me = Me { ms: l[l.len() / 2], plays: self.speed > 0., loads: self.loading, speeds: self.speeds, fixing: self.speed != 1. && self.speed != 0., ..self.me };
        match follow(&r, &self.me, now + self.wrong + self.clock.ahead()) {
            Do::Play(s) => self.speed = s as f64 / 100.,
            Do::Stand => self.speed = 0.,
            Do::Jump(to) => {
                self.jump(to, now);
                self.me.step = r.step;
                self.tell(now);
            }
            Do::Wait => {}
        }
        if now - self.said >= 5000 {
            self.tell(now);
        }
    }
    fn tell(&mut self, now: i64) {
        self.said = now;
        let v = json!({"is": if self.loading { "loading" } else { "in" }, "at": self.ms as i64, "step": self.me.step, "trip": self.clock.trip()});
        self.send(now, "am", v);
    }
}

fn run(h: &Home, l: &mut [Device], ms: i64) {
    for _ in 0..ms / 10 {
        let now = h.now.fetch_add(10, SeqCst) + 10;
        if now % 1000 == 0 {
            h.t.tick();
        }
        l.iter_mut().for_each(|d| d.step(h, now));
    }
}
fn apart(l: &[Device]) -> i64 {
    let of = |f: fn(f64, f64) -> f64| l.iter().map(|d| d.ms).reduce(f).unwrap();
    (of(f64::max) - of(f64::min)) as i64
}

#[test]
fn devices_stay_together() {
    let h = home();
    // At home with a clock an hour wrong; far away over a slow line; one that cannot change its speed.
    let mut l = vec![Device::new("sam", 3_600_000, 3, 4, 300, true), Device::new("noor", -45_000, 120, 90, 1500, true), Device::new("alex", 7, 40, 160, 800, false)];
    let id = h.t.answer(&l[0].by, "POST", "", &json!({"title": film(), "ask": ["noor", "alex"]})).1["room"]["id"].as_str().unwrap().to_string();
    run(&h, &mut l, 2000);
    assert!(l.iter().all(|d| d.speed == 0.), "nobody begins alone");
    ["noor", "alex"].iter().for_each(|w| drop(h.say(w, &format!("/{id}/in"), json!({}))));
    run(&h, &mut l, 20_000);
    assert!(apart(&l[..2]) <= 100 && apart(&l) <= 600 && l.iter().all(|d| d.speed == 1.), "{:?}", l.iter().map(|d| d.ms).collect::<Vec<_>>());
    println!("apart after 20 s: {} ms, all three {} ms", apart(&l[..2]), apart(&l));
    let jumps: Vec<usize> = l.iter().map(|d| d.jumps).collect();
    assert_eq!(jumps, [1, 1, 1], "only the way to its begin");

    // One pauses; the others stand where it stands, without a jump, and go on together.
    let (now, at) = (h.now.load(SeqCst), l[1].ms as i64);
    l[1].send(now, "pause", json!({"at": at}));
    run(&h, &mut l, 3000);
    assert!(l.iter().all(|d| d.speed == 0.) && apart(&l) < 800, "{}", apart(&l));
    let now = h.now.load(SeqCst);
    l[0].send(now, "go", json!({}));
    run(&h, &mut l, 15_000);
    assert!(apart(&l[..2]) <= 100 && apart(&l) <= 600, "{}", apart(&l));
    assert_eq!(l.iter().map(|d| d.jumps).collect::<Vec<_>>(), jumps);

    // One falls behind a little, as a TV that was busy: it comes back by speed.
    l[0].ms -= 700.;
    run(&h, &mut l, 25_000);
    assert!(apart(&l[..2]) <= 100 && l[0].jumps == 1, "{}", apart(&l[..2]));

    // Its line breaks for four seconds: all wait, and it goes on where it stopped.
    let was = l[1].ms;
    let now = h.now.load(SeqCst);
    (l[1].loading, l[1].until, l[1].speed) = (true, now + 4000, 0.);
    l[1].tell(now);
    run(&h, &mut l, 2000);
    assert!(l.iter().all(|d| d.speed == 0.) && h.room("sam")["waits"] == json!(["noor"]));
    run(&h, &mut l, 15_000);
    assert!(apart(&l[..2]) <= 100 && l[1].jumps == 1 && l[1].ms - was > 10_000., "{}", apart(&l));

    // Somebody moves in time.
    let now = h.now.load(SeqCst);
    l[2].send(now, "to", json!({"at": 3_600_000}));
    run(&h, &mut l, 15_000);
    assert!(apart(&l[..2]) <= 100 && apart(&l) <= 600 && l[0].ms > 3_610_000. && l.iter().all(|d| d.jumps == 2), "{:?}", l.iter().map(|d| (d.ms, d.jumps)).collect::<Vec<_>>());

    // One more comes, and nobody has to stop for it.
    h.say("sam", &format!("/{id}/ask"), json!({"ask": ["grandma"]}));
    let before = l[0].ms;
    l.push(Device::new("grandma", 900, 30, 30, 2500, true));
    h.t.answer(&l[3].by, "POST", &format!("/{id}/in"), &json!({}));
    run(&h, &mut l, 40_000);
    assert!((l[0].ms - before - 40_000.).abs() < 300., "nobody stopped: {}", l[0].ms - before);
    assert!(l[3].jumps <= 2 && (l[3].ms - l[0].ms).abs() < 100., "{} {}", l[3].jumps, l[3].ms - l[0].ms);

    // An hour later.
    run(&h, &mut l, 3_600_000);
    let two: Vec<f64> = [0, 1, 3].iter().map(|i| l[*i].ms).collect();
    println!("after an hour: {two:?} and {} without speeds", l[2].ms);
    assert!(two.iter().all(|m| (m - two[0]).abs() <= 100.) && (l[2].ms - two[0]).abs() <= 600.);
}
