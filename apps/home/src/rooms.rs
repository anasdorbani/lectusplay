//! `/v1/together`: watching together. The rooms and their rules are in apps/home/together; here is what they have to know of people and of time.

use super::media::title::{may_see, person};
use super::{Ask, Home, No};
use crate::keep::now;
use crate::records::Json;
use lectusplay_together::{By, House, Together};
use serde_json::Value;
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

pub struct Rooms {
    home: Weak<Home>,
    all: Together,
    /// Somebody looks after them, which is only while there are any.
    tended: Mutex<bool>,
}

struct Here(Weak<Home>);
impl House for Here {
    fn may_see(&self, who: &str, title: &Value) -> bool {
        self.0.upgrade().is_some_and(|h| may_see(&h, who, title))
    }
    fn is(&self, who: &str) -> bool {
        self.0.upgrade().is_some_and(|h| h.keep.is_admin(who) || h.keep.value(&format!("person|{who}")).is_some() || h.care.guests.of(who).is_some())
    }
    fn told(&self) {
        if let Some(h) = self.0.upgrade() {
            h.keep.tell();
        }
    }
}

pub fn open(home: &Arc<Home>) {
    // The date only at the start: a clock that is set must not move a film.
    let (date, start) = (now(), Instant::now());
    let clock = Arc::new(move || date + start.elapsed().as_millis() as i64);
    let _ = home.rooms.set(Rooms { home: Arc::downgrade(home), all: Together::new(Box::new(Here(Arc::downgrade(home))), clock), tended: Mutex::default() });
}

pub(super) fn is_it(path: &str) -> bool {
    path.strip_prefix("/v1/together").is_some_and(|r| r.is_empty() || r.starts_with('/'))
}

/// `who` has to be looked at before.
fn by(home: &Home, device: String, who: String) -> By {
    let name = home.name_of(&device);
    By { device, name, who }
}

pub(super) fn answer(home: &Home, a: &Ask, body: &Value) -> Result<Value, No> {
    let (mut device, mut who) = person(home, a)?;
    // An app that is only in front hears of an ask this way, and of all that happens in its room.
    if let Some(mark) = super::part_of(&a.query, "mark").filter(|_| a.method == "GET" && a.path == "/v1/together") {
        let n = News::with(home, &device, &who, mark.parse().unwrap_or(0));
        home.keep.wait_until(Duration::from_secs(10), &|| n.is_new(home));
        (device, who) = person(home, a)?;
    }
    ask(home, &device, &who, &a.method, &a.path, body)
}
pub(super) fn ask(home: &Home, device: &str, who: &str, method: &str, path: &str, body: &Value) -> Result<Value, No> {
    let r = home.rooms.get().ok_or((404, "path"))?;
    let path = path.split('?').next().unwrap_or("").strip_prefix("/v1/together").ok_or((404, "path"))?;
    let (code, v) = r.all.answer(&by(home, device.into(), who.into()), if method == "HEAD" { "GET" } else { method }, path, body);
    r.tend();
    if code == 200 {
        return Ok(v);
    }
    let why = ["limit", "asked", "room", "step", "live", "many", "path"].into_iter().find(|w| v["why"] == *w).unwrap_or("bad");
    Err((code, why).into())
}

impl Rooms {
    /// Looks after the rooms once a second until there are none any more.
    fn tend(&self) {
        let held = || self.tended.lock().unwrap_or_else(|e| e.into_inner());
        let mut t = held();
        if *t || self.all.empty() {
            return;
        }
        let h = self.home.clone();
        *t = std::thread::Builder::new().name("rooms".into()).stack_size(512 << 10).spawn(move || run(&h)).is_ok();
    }
    fn over(&self) -> bool {
        let mut t = self.tended.lock().unwrap_or_else(|e| e.into_inner());
        *t = !self.all.empty();
        !*t
    }
}

fn run(home: &Weak<Home>) {
    let (mut since, mut had) = (0, None);
    while let Some(h) = home.upgrade() {
        let Some(r) = h.rooms.get() else { return };
        let mut other = false;
        since = h.keep.newer(since, &mut |k, _, _| other |= ["service|", "limit|", "person|", "rule|"].iter().any(|s| k.starts_with(s)));
        let mut devices: Vec<(String, String)> = h.keep.devices().into_iter().map(|(id, d)| (id, d.who)).chain(h.care.guests.devices()).collect();
        devices.sort_unstable();
        let is = Some((devices, h.library.get().map(|s| s.now().shelf.rev)));
        if other || is != had {
            had = is;
            let l = had.as_ref().map_or(&[][..], |x| &x.0);
            r.all.look_again(|b| l.iter().any(|(id, who)| *id == b.device && (who.is_empty() || *who == b.who || h.keep.is_admin(who))));
        }
        r.all.tick();
        if r.over() || !h.keep.waits_for(since, Duration::from_secs(1)) {
            return;
        }
    }
}

/// What a device that waits has of the rooms: `&together=<mark>&who=<person>`.
pub struct News {
    by: By,
    mark: u64,
}
impl News {
    pub(super) fn of(home: &Home, a: &Ask) -> Result<Option<News>, No> {
        let Some(mark) = super::part_of(&a.query, "together") else { return Ok(None) };
        let (device, who) = person(home, a)?;
        Ok(Some(News::with(home, &device, &who, mark.parse().unwrap_or(0))))
    }
    pub fn with(home: &Home, device: &str, who: &str, mark: u64) -> News {
        News { by: by(home, device.into(), who.into()), mark }
    }
    /// Quick, and it asks nobody: those who wait are held meanwhile.
    pub fn is_new(&self, home: &Home) -> bool {
        home.rooms.get().is_some_and(|r| r.all.mark(&self.by) != self.mark)
    }
    pub fn view(&self, home: &Home) -> (u64, Json) {
        let v = home.rooms.get().map_or(Value::Null, |r| r.all.view(&self.by));
        (v["mark"].as_u64().unwrap_or(0), Json::read(&v.to_string()).unwrap_or(Json::Null))
    }
}
