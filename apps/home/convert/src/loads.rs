//! Smaller files for downloads: one after the other, each made once however many devices want it. While somebody plays, ffmpeg stands still. The list is on the disk; what was not finished when Home ended begins anew.

use crate::later::Film;
use crate::marks::STOPPED;
use crate::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Size {
    /// As it is at home.
    #[default]
    Best,
    /// Looks the same on a phone: some 4 GB for two hours.
    Good,
    /// For a long trip: some 1.4 GB for two hours, which is enough for 480 lines in H.264 and 720 in HEVC.
    Small,
}

/// What a device wants to take along.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Order {
    pub film: Film,
    pub can: Can,
    pub size: Size,
    /// The sound that plays by itself, and subtitles when they are pictures: those are drawn. Those that are text all come along.
    pub sound: Option<u32>,
    pub subtitle: Option<Sub>,
}

/// One size, for the question how large.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Offer {
    pub size: Size,
    /// About so many.
    pub bytes: u64,
    /// The file of the library itself.
    pub same: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    #[default]
    Waits,
    Making,
    Ready,
    Failed,
}

/// How far one is.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Load {
    /// "" when the device takes the file of the library itself: then there is nothing to wait for.
    pub id: String,
    /// The number of the film.
    pub key: String,
    pub size: Size,
    pub state: State,
    /// 0 to 1.
    pub part: f32,
    /// How many are made before it.
    pub before: usize,
    /// Why it stands still: "busy" while somebody plays, "full", "away" when the film is not there, "ffmpeg", or "".
    pub waits: &'static str,
    /// About so many, or exactly when it is ready.
    pub bytes: u64,
    pub words: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct One {
    order: Order,
    /// Who wants it, and when they had all of it; 0 for not yet.
    who: BTreeMap<String, i64>,
    state: State,
    bytes: u64,
    words: String,
    /// How often it was begun.
    tries: u32,
    ready: i64,
    /// Its place in the row.
    turn: u64,
}

#[derive(Default)]
struct Now {
    all: BTreeMap<String, One>,
    part: f32,
    waits: BTreeMap<String, &'static str>,
    away: BTreeMap<String, Instant>,
}

/// Gets one that is ready or failed, and who wanted it.
pub type Tell = Box<dyn Fn(&Load, &[String]) + Send + Sync>;

pub struct Loads {
    all: Arc<Converter>,
    dir: PathBuf,
    told: Tell,
    clock: Box<dyn Fn() -> i64 + Send + Sync>,
    now: Mutex<Now>,
    bell: Condvar,
    over: AtomicBool,
    thread: Mutex<Option<JoinHandle<()>>>,
}

const DAY: i64 = 24 * 3600;
/// So long it stays after everybody has it, for somebody who wants it again; and when nobody ever fetched it.
const HAD: i64 = 3 * DAY;
const LEFT: i64 = 14 * DAY;
const MOST: usize = 500;
const AWAY: Duration = Duration::from_secs(600);
const GB: u64 = 1_000_000_000;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// How it becomes that size on this device, and how large that is about.
fn plan(o: &Order, set: &Settings) -> (Plan, u64) {
    let i = &o.film.inside;
    let (most, high) = match o.size {
        Size::Best => (None, None),
        Size::Good => (Some(4_500_000), Some(1080)),
        // At most so many lines: with too few bits for them it becomes 480.
        Size::Small => (Some(1_450_000), Some(720)),
    };
    let want = |most, high| Want { sound: o.sound, subtitle: o.subtitle.clone(), most, high, from: 0 };
    // One that is hardly larger is better than one made anew.
    let same = decide(i, &o.can, &want(most.map(|m| m * 3 / 2), high), set);
    if same.how == How::AsItIs {
        return (same, o.film.size);
    }
    // In the new file words are text; pictures of words have to be drawn.
    let text = |codec: &str| Words { codec: codec.into(), inside: false, beside: true };
    let can = Can { words: ["subrip", "webvtt", "ass"].map(text).into(), ..o.can.clone() };
    let p = decide(i, &can, &want(most, high), set);
    let others = i.of(What::Audio).count().saturating_sub(1) as u64 * 128_000;
    (p.clone(), (p.bits + others) / 8 * i.ms / 1000)
}

/// The three sizes for one film on one device.
pub fn offers(o: &Order, set: &Settings) -> Vec<Offer> {
    let one = |size| {
        let (p, bytes) = plan(&Order { size, ..o.clone() }, set);
        Offer { size, bytes, same: p.how == How::AsItIs }
    };
    [Size::Best, Size::Good, Size::Small].map(one).into()
}

impl Loads {
    /// `dir` is only for this. `told` gets each one that is ready or failed, and who wanted it.
    pub fn open(all: Arc<Converter>, dir: PathBuf, told: Tell) -> Arc<Loads> {
        Loads::open_with(all, dir, told, Box::new(|| SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)))
    }
    pub(crate) fn open_with(all: Arc<Converter>, dir: PathBuf, told: Tell, clock: Box<dyn Fn() -> i64 + Send + Sync>) -> Arc<Loads> {
        let mut had: BTreeMap<String, One> = fs::read(dir.join("list.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        had.retain(|id, o| is_id(id) && (o.state != State::Ready || dir.join(format!("{id}.mp4")).is_file()));
        had.values_mut().filter(|o| o.state == State::Making).for_each(|o| o.state = State::Waits);
        // What was half made, and what nobody knows.
        for f in fs::read_dir(&dir).into_iter().flatten().flatten() {
            let name = f.file_name().to_string_lossy().into_owned();
            if name.starts_with(".words-") {
                let _ = fs::remove_dir_all(f.path());
            } else if name.split_once('.').is_some_and(|(id, end)| is_id(id) && (end != "mp4" || !had.get(id).is_some_and(|o| o.state == State::Ready))) {
                let _ = fs::remove_file(f.path());
            }
        }
        let l = Loads { all, dir, told, clock, now: Mutex::new(Now { all: had, ..Now::default() }), bell: Condvar::new(), over: AtomicBool::new(false), thread: Mutex::default() };
        let l = Arc::new(l);
        let me = Arc::downgrade(&l);
        let work = move || {
            while let Some(l) = me.upgrade().filter(|l| !l.over.load(Ordering::SeqCst)) {
                l.round();
            }
        };
        *lock(&l.thread) = std::thread::Builder::new().name("loads".into()).spawn(work).ok();
        l
    }

    /// `who` is a device. Asking again for the same gives the same one; one that failed begins anew.
    pub fn ask(&self, who: &str, o: Order) -> Result<Load, String> {
        let (p, bytes) = plan(&o, &self.all.settings());
        if p.how == How::AsItIs {
            return Ok(Load { key: o.film.key, size: o.size, state: State::Ready, part: 1., bytes, ..Load::default() });
        }
        let room = self.all.settings().loads_gb as u64 * GB;
        if bytes > room {
            return Err("There is not enough room for it where Home keeps such files.".into());
        }
        let mut h = DefaultHasher::new();
        (&o.film.key, o.film.size, o.film.changed, format!("{p:?}")).hash(&mut h);
        let id = format!("{:016x}", h.finish());
        let mut n = lock(&self.now);
        if n.all.len() >= MOST && !n.all.contains_key(&id) {
            return Err("Too many are waiting already.".into());
        }
        let turn = n.all.values().map(|o| o.turn).max().unwrap_or(0) + 1;
        n.away.remove(&id);
        let one = n.all.entry(id.clone()).or_insert_with(|| One { bytes, turn, ..One::default() });
        if one.state == State::Failed {
            (one.state, one.tries, one.turn, one.words) = (State::Waits, 0, turn, String::new());
        }
        one.order = o;
        one.who.insert(who.into(), 0);
        self.save(&n);
        self.bell.notify_all();
        load(&n, &id).ok_or_else(|| STOPPED.into())
    }
    /// All of one device, in their order.
    pub fn of(&self, who: &str) -> Vec<Load> {
        self.list(|o| o.who.contains_key(who))
    }
    /// For the admin.
    pub fn everything(&self) -> Vec<Load> {
        self.list(|_| true)
    }
    fn list(&self, which: impl Fn(&One) -> bool) -> Vec<Load> {
        let n = lock(&self.now);
        let mut l: Vec<(&String, &One)> = n.all.iter().filter(|x| which(x.1)).collect();
        l.sort_by_key(|x| x.1.turn);
        l.iter().filter_map(|x| load(&n, x.0)).collect()
    }
    /// The file, when it is ready and this device asked for it. Its name ends with ".mp4".
    pub fn file(&self, who: &str, id: &str) -> Option<PathBuf> {
        lock(&self.now).all.get(id).filter(|o| o.state == State::Ready && o.who.contains_key(who))?;
        Some(self.dir.join(format!("{id}.mp4")))
    }
    /// The device has all of it.
    pub fn had(&self, who: &str, id: &str) {
        let (mut n, now) = (lock(&self.now), (self.clock)());
        if let Some(t) = n.all.get_mut(id).filter(|o| o.state == State::Ready).and_then(|o| o.who.get_mut(who)) {
            *t = now;
            self.save(&n);
        }
    }
    /// The device does not want it any more. When nobody else does it ends at once, and its file goes.
    pub fn stop_one(&self, who: &str, id: &str) {
        let mut n = lock(&self.now);
        let Some(o) = n.all.get_mut(id) else { return };
        o.who.remove(who);
        if o.who.is_empty() {
            self.away_with(&mut n, id);
        }
        self.save(&n);
        self.bell.notify_all();
    }
    /// Ends, and waits until the ffmpeg of it is gone.
    pub fn stop(&self) {
        self.over.store(true, Ordering::SeqCst);
        self.bell.notify_all();
        if let Some(t) = lock(&self.thread).take().filter(|t| t.thread().id() != std::thread::current().id()) {
            let _ = t.join();
        }
    }

    fn away_with(&self, n: &mut Now, id: &str) {
        n.all.remove(id);
        n.waits.remove(id);
        let _ = fs::remove_file(self.dir.join(format!("{id}.mp4")));
    }
    fn save(&self, n: &Now) {
        let r = fs::create_dir_all(&self.dir).map_err(|e| e.to_string()).and_then(|_| files::write(&self.dir.join("list.json"), &serde_json::to_vec(&n.all).unwrap_or_default()));
        if let Err(e) = r {
            eprintln!("The list of downloads cannot be kept: {e}");
        }
    }

    /// Takes away what is old, and more of what everybody has when `need` would not fit. Whether it fits then.
    fn tidy(&self, n: &mut Now, need: u64) -> bool {
        let now = (self.clock)();
        let ready = |o: &One| o.state == State::Ready;
        // When the last one had it, or None.
        let had = |o: &One| o.who.values().copied().min().filter(|t| *t > 0).and(o.who.values().copied().max());
        let old: Vec<String> = n.all.iter().filter(|(_, o)| ready(o) && had(o).map_or(now - o.ready > LEFT, |t| now - t > HAD)).map(|x| x.0.clone()).collect();
        let mut any = !old.is_empty();
        old.iter().for_each(|id| self.away_with(n, id));
        let room = self.all.settings().loads_gb as u64 * GB;
        let used = |n: &Now| n.all.values().filter(|o| ready(o)).map(|o| o.bytes).sum::<u64>();
        while need > 0 && used(n) + need > room {
            let first = n.all.iter().filter(|(_, o)| ready(o)).filter_map(|(id, o)| Some((had(o)?, id.clone()))).min();
            let Some((_, id)) = first else { break };
            self.away_with(n, &id);
            any = true;
        }
        // Not each time, as it looks every few seconds.
        if any {
            self.save(n);
        }
        used(n) + need <= room
    }

    fn round(self: &Arc<Self>) {
        let wait = |n: MutexGuard<'_, Now>| {
            if !self.over.load(Ordering::SeqCst) {
                drop(self.bell.wait_timeout(n, Duration::from_secs(if cfg!(test) { 1 } else { 5 })));
            }
        };
        let mut n = lock(&self.now);
        n.away.retain(|_, t| t.elapsed() < AWAY);
        n.waits.clear();
        self.tidy(&mut n, 0);
        let mut l: Vec<(u64, String)> = n.all.iter().filter(|(id, o)| o.state == State::Waits && !n.away.contains_key(*id)).map(|(id, o)| (o.turn, id.clone())).collect();
        l.sort();
        let gone: Vec<String> = n.away.keys().cloned().collect();
        n.waits.extend(gone.into_iter().map(|id| (id, "away")));
        let Some((_, id)) = l.into_iter().next() else { return wait(n) };
        let one = n.all[&id].clone();
        let why = if self.all.tools().is_none() {
            "ffmpeg"
        } else if self.all.busy() {
            "busy"
        } else if !one.order.film.path.is_file() {
            n.away.insert(id.clone(), Instant::now());
            return;
        } else if !self.tidy(&mut n, one.bytes) {
            "full"
        } else {
            ""
        };
        if !why.is_empty() {
            n.waits.insert(id, why);
            return wait(n);
        }
        // Before it begins: one that brings Home down is not begun for ever.
        n.part = 0.;
        if let Some(o) = n.all.get_mut(&id) {
            o.tries += 1;
            o.state = State::Making;
        }
        self.save(&n);
        drop(n);
        let r = if one.tries >= 5 { Err("It was begun five times and never came to its end.".into()) } else { self.make(&id, &one) };
        self.done(&id, r);
    }

    fn make(self: &Arc<Self>, id: &str, one: &One) -> Result<u64, String> {
        let to = self.dir.join(format!("{id}.mp4"));
        let p = plan(&one.order, &self.all.settings()).0;
        // Also when only this thread still knows of it.
        let cancel = || self.over.load(Ordering::SeqCst) || Arc::strong_count(self) == 1 || !lock(&self.now).all.contains_key(id);
        // As long as nothing is taken from it, ffmpeg stands still, and playing has the computer for itself.
        let on = |x: f32| {
            lock(&self.now).part = x;
            while self.all.busy() && !cancel() {
                lock(&self.now).waits.insert(id.into(), "busy");
                std::thread::sleep(Duration::from_millis(200));
            }
            lock(&self.now).waits.remove(id);
        };
        self.all.making.store(true, Ordering::SeqCst);
        let r = self.all.whole(&one.order.film.path, &one.order.film.inside, &p, &to, &on, &cancel);
        self.all.making.store(false, Ordering::SeqCst);
        r?;
        fs::metadata(&to).map(|m| m.len()).map_err(|e| e.to_string())
    }

    fn done(&self, id: &str, r: Result<u64, String>) {
        let mut n = lock(&self.now);
        let over = self.over.load(Ordering::SeqCst);
        let Some(o) = n.all.get_mut(id) else {
            // Nobody wanted it any more just when it was ready.
            let _ = fs::remove_file(self.dir.join(format!("{id}.mp4")));
            return;
        };
        match r {
            Ok(bytes) => (o.state, o.bytes, o.ready, o.words) = (State::Ready, bytes, (self.clock)(), String::new()),
            // Home ends: that is not the fault of the film.
            Err(e) if over || e == STOPPED => (o.state, o.tries) = (State::Waits, o.tries.saturating_sub(1)),
            Err(e) => (o.state, o.words) = (State::Failed, e),
        }
        let (state, who) = (o.state, o.who.keys().cloned().collect::<Vec<_>>());
        self.save(&n);
        let l = load(&n, id);
        drop(n);
        if let Some(l) = l.filter(|_| state != State::Waits) {
            (self.told)(&l, &who);
        }
    }
}

fn is_id(s: &str) -> bool {
    s.len() == 16 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn load(n: &Now, id: &str) -> Option<Load> {
    let o = n.all.get(id)?;
    Some(Load {
        id: id.into(),
        key: o.order.film.key.clone(),
        size: o.order.size,
        state: o.state,
        part: match o.state {
            State::Making => n.part,
            State::Ready => 1.,
            _ => 0.,
        },
        before: n.all.values().filter(|x| matches!(x.state, State::Waits | State::Making) && x.turn < o.turn && o.state == State::Waits).count(),
        waits: n.waits.get(id).copied().unwrap_or(""),
        bytes: o.bytes,
        words: o.words.clone(),
    })
}

impl Drop for Loads {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
#[path = "loads_tests.rs"]
mod tests;
