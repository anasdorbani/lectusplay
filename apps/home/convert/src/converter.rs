//! All sessions of this Home, and what its computer can do.

use crate::cut::{Bounds, CLOCK};
use crate::keys::{self, Keys};
use crate::tools::Has;
use crate::trial;
use crate::way::{Chip, NOTHING, Tone, Way};
use crate::*;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::time::{Duration, Instant, SystemTime};

pub(crate) const NO_FFMPEG: &str = "Home needs ffmpeg for this, and it is not there. The admin can let Home get it.";

/// What is converted now.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Going {
    pub key: String,
    /// 1: just as fast as it plays.
    pub speed: f32,
    pub fps: f32,
    /// Where somebody watches.
    pub percent: f32,
    pub hardware: String,
    pub plan: Plan,
    /// What is wrong, when something is.
    pub words: Option<String>,
}

type Program = (Tools, Arc<Has>);
type Place = (PathBuf, u64, Option<SystemTime>);

pub struct Converter {
    dir: PathBuf,
    tools: PathBuf,
    set: Mutex<Settings>,
    program: Mutex<Option<Option<Program>>>,
    report: Mutex<Option<Report>>,
    testing: Mutex<()>,
    sessions: Mutex<HashMap<String, Arc<Session>>>,
    /// Ways that did not work for a kind of picture.
    bad: Mutex<HashSet<(Way, String)>>,
    /// Those that were tried with the begin of a channel and worked.
    good: Mutex<HashSet<(Way, String)>>,
    /// So many channels are made anew now.
    pub(crate) channels: AtomicUsize,
    keys: Mutex<Vec<(Place, Option<Keys>)>>,
    hurry: AtomicU8,
    /// A file for a download is made.
    pub(crate) making: AtomicBool,
    count: AtomicU64,
}

/// Nobody asked for so long: it ends, and begins again where somebody asks. After hours nobody comes back.
const IDLE: Duration = Duration::from_secs(45);
/// What nobody asked for this long gives way to the next film: whoever watches takes a piece every few seconds.
pub(crate) const NOBODY: Duration = Duration::from_secs(20);
/// Without an ffmpeg it is looked for again so often.
const AGAIN: Duration = Duration::from_secs(30);
const FORGET: Duration = Duration::from_secs(6 * 3600);
/// Another size of the same film is watched meanwhile.
const LEFT: Duration = Duration::from_secs(15);

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Converter {
    /// `dir` is emptied. Beside it lies `convert.json`, what the last test found. `tools` is where an ffmpeg lies that Home got itself.
    pub fn open(dir: PathBuf, tools: PathBuf, s: Settings) -> Arc<Converter> {
        Converter::open_with(dir, tools, s, IDLE)
    }
    pub(crate) fn open_with(dir: PathBuf, tools: PathBuf, s: Settings, idle: Duration) -> Arc<Converter> {
        for f in fs::read_dir(&dir).into_iter().flatten().flatten() {
            let p = f.path();
            let _ = if f.file_type().is_ok_and(|t| t.is_dir()) { fs::remove_dir_all(&p) } else { fs::remove_file(&p) };
        }
        let c = Arc::new(Converter {
            dir,
            tools,
            set: s.into(),
            program: Mutex::default(),
            report: Mutex::default(),
            testing: Mutex::default(),
            sessions: Mutex::default(),
            bad: Mutex::default(),
            good: Mutex::default(),
            channels: AtomicUsize::new(0),
            keys: Mutex::default(),
            hurry: AtomicU8::new(0),
            making: AtomicBool::new(false),
            count: AtomicU64::new(0),
        });
        let me = Arc::downgrade(&c);
        let _ = std::thread::Builder::new().name("convert ends".into()).spawn(move || watch(me, idle));
        c
    }

    pub fn settings(&self) -> Settings {
        lock(&self.set).clone()
    }
    /// They count for what begins from now on.
    pub fn set_settings(&self, s: Settings) {
        *lock(&self.set) = s;
        lock(&self.bad).clear();
        lock(&self.good).clear();
        *lock(&self.report) = None;
        self.hurry.store(0, Ordering::Relaxed);
    }

    /// Where [`fetch_tools`] may put an ffmpeg.
    pub fn tools_dir(&self) -> PathBuf {
        self.tools.clone()
    }
    pub(crate) fn program(&self) -> Option<Program> {
        lock(&self.program)
            .get_or_insert_with(|| {
                let t = find_tools(&self.tools_dir())?;
                let has = Arc::new(Has::of(&t));
                Some((t, has))
            })
            .clone()
    }
    pub fn tools(&self) -> Option<Tools> {
        self.program().map(|p| p.0)
    }
    /// Looks for ffmpeg again, after it was fetched.
    pub fn look_again(&self) -> Option<Tools> {
        *lock(&self.program) = None;
        *lock(&self.report) = None;
        self.tools()
    }

    fn kept(&self) -> PathBuf {
        self.dir.with_file_name("convert.json")
    }
    /// Tries what this computer can do, for some seconds, and keeps what it found.
    pub fn test(&self) -> Report {
        let _one = lock(&self.testing);
        let set = self.settings();
        let r = match self.program() {
            Some((t, has)) => trial::test(&t, &has, &set, &self.dir.join("test")),
            None => Report { words: vec![NO_FFMPEG.into()], ..Report::default() },
        };
        let _ = fs::write(self.kept(), serde_json::to_vec(&r).unwrap_or_default());
        lock(&self.bad).clear();
        *lock(&self.report) = Some(r.clone());
        r
    }
    /// What the last test found, if there was one with this ffmpeg and these settings.
    pub fn report(&self) -> Option<Report> {
        if let Some(r) = lock(&self.report).clone() {
            return Some(r);
        }
        let r: Report = serde_json::from_slice(&fs::read(self.kept()).ok()?).ok()?;
        let set = self.settings();
        if r.version != self.tools()?.version || r.asked != set.hardware || r.device != set.device {
            return None;
        }
        *lock(&self.report) = Some(r.clone());
        Some(r)
    }

    pub(crate) fn threads(&self) -> u32 {
        let cores = std::thread::available_parallelism().map_or(2, |n| n.get() as u32);
        match lock(&self.set).software_threads {
            0 => cores.div_ceil(2),
            n => n.min(cores),
        }
    }
    pub(crate) fn hurry(&self) -> u8 {
        self.hurry.load(Ordering::Relaxed)
    }
    /// False when it cannot go faster.
    pub(crate) fn faster(&self) -> bool {
        self.hurry.try_update(Ordering::Relaxed, Ordering::Relaxed, |h| (h < 2).then_some(h + 1)).is_ok()
    }

    /// All ways that may work for this picture, the best first; the processor alone is always the last.
    pub(crate) fn ways(&self, i: &Inside, to: &Picture) -> Vec<Way> {
        let (Some(p), Some((_, has))) = (i.picture(), self.program()) else { return vec![NOTHING] };
        let r = self.report();
        let set = self.settings();
        let works = |what: &str, with: &str| r.as_ref().is_none_or(|r| r.ways.iter().find(|w| w.what == what && w.with == with).is_none_or(|w| w.works));
        let map = to.tone_map && p.range != Range::Sdr;
        let mut l = vec![];
        for chip in Chip::all(set.hardware, &has).into_iter().filter(|c| trial::there(*c, &set.device)) {
            if !works(&format!("encode {}", to.codec), chip.name()) || !has.encoder(&chip.encoder(&to.codec)) {
                continue;
            }
            let tones: Vec<Tone> = if map {
                let plain = p.range != Range::Hlg && p.dolby != 5;
                trial::tones(chip, &has)
                    .into_iter()
                    .filter(|t| (plain || *t != Tone::Chip || matches!(chip, Chip::Nvenc | Chip::VideoToolbox)) && works("tone map", &trial::tone_name(chip, *t)))
                    .chain([Tone::Software])
                    .collect()
            } else {
                vec![Tone::Software]
            };
            let kind = if p.bits > 8 { format!("{}10", p.codec) } else { p.codec.clone() };
            for decode in [true, false] {
                if decode && !works(&format!("decode {kind}"), chip.name()) {
                    continue;
                }
                l.extend(tones.iter().map(|t| Way { chip, decode, tone: *t }));
            }
        }
        let bad = lock(&self.bad);
        l.retain(|w| !bad.contains(&(*w, kind(i))));
        // Mapping HDR is by far the most work: another chip that does it comes before the processor.
        l.sort_by_key(|w| map && w.tone == Tone::Software);
        l.truncate(6);
        l.push(NOTHING);
        l
    }
    pub(crate) fn is_bad(&self, w: Way, i: &Inside) {
        // Kept for later sessions; one that runs counts on its own list, which must not get shorter under it.
        if w != NOTHING {
            lock(&self.bad).insert((w, kind(i)));
        }
    }

    pub(crate) fn worked(&self, w: Way, i: &Inside) -> bool {
        lock(&self.good).contains(&(w, kind(i)))
    }
    pub(crate) fn works_well(&self, w: Way, i: &Inside) {
        lock(&self.good).insert((w, kind(i)));
    }
    /// One more channel, when there is room for it. A film that nobody asked for lately makes room by itself.
    pub(crate) fn channel_room(&self) -> Result<(), String> {
        let all: Vec<_> = lock(&self.sessions).values().filter(|o| o.plan.how == How::Converted).cloned().collect();
        let films = all.iter().filter(|o| o.family().iter().any(|f| f.works() && f.idle() < NOBODY)).count();
        let most = self.most();
        let one = self.channels.try_update(Ordering::SeqCst, Ordering::SeqCst, |n| (films + n < most).then_some(n + 1));
        one.map(drop).map_err(|n| format!("This computer is already converting {}, and more is too much for it.", films + n))
    }

    fn most(&self) -> usize {
        match self.settings().most_at_once {
            0 => {
                let chip = self.program().is_some_and(|(_, has)| {
                    let s = self.settings();
                    Chip::all(s.hardware, &has).into_iter().any(|c| trial::there(c, &s.device))
                });
                if chip && self.report().is_none_or(|r| r.hardware != "software") { 8 } else { (self.threads() as usize / 3).max(1) }
            }
            n => n as usize,
        }
    }
    /// Whether one more may begin. Those that only pack anew are little work and do not count. What nobody watches any more gives way: whoever hung up did not always say so.
    /// `new`: a film that begins, not one that goes on. The device that begins it watches no other one, and it waits until it is clear whether the others are watched.
    pub(crate) fn room(&self, s: &Session, new: bool) -> Result<(), String> {
        if s.plan.how != How::Converted {
            return Ok(());
        }
        let device = |k: &str| k.split('/').next().unwrap_or(k).to_string();
        // "device/film", of which the later parts are "device/film/p1".
        let film = |k: &str| k.split('/').take(2).collect::<Vec<_>>().join("/");
        let (mine, this) = (device(&s.key), film(&s.main));
        let began = Instant::now();
        loop {
            let others: Vec<Arc<Session>> = lock(&self.sessions).values().filter(|o| o.plan.how == How::Converted && o.key != s.main).cloned().collect();
            let at_work = others.into_iter().filter(|o| o.family().iter().any(|f| f.works()));
            let mut l: Vec<(Duration, Arc<Session>)> = at_work.map(|o| (o.family().iter().map(|f| f.idle()).min().unwrap_or_default(), o)).collect();
            let most = self.most();
            let channels = self.channels.load(Ordering::SeqCst);
            let Some(over) = (l.len() + channels + 1).checked_sub(most).filter(|n| *n > 0) else { return Ok(()) };
            l.sort_by_key(|x| std::cmp::Reverse(x.0));
            let left = |x: &&(Duration, Arc<Session>)| x.0 >= NOBODY || device(&x.1.key) == mine && (new || x.0 >= NOBODY / 2 || film(&x.1.key) == this);
            let gone: Vec<_> = l.iter().filter(left).take(over).collect();
            if gone.len() == over {
                gone.iter().flat_map(|x| x.1.family()).for_each(|f| f.sleep());
                return Ok(());
            }
            // Those that nobody asked since this began may still turn out to be left.
            if !new || l.iter().filter(|x| x.0 >= began.elapsed()).count() < over {
                return Err(if most == 1 {
                    "This computer is already converting a film, and more than one is too much for it.".into()
                } else {
                    format!("This computer is already converting {} films, and more are too much for it.", l.len() + channels)
                });
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    /// The same key with the same plan is the same session; with another plan the old one ends.
    pub fn session(self: &Arc<Self>, key: &str, source: &Path, i: &Inside, plan: &Plan, want: &Want) -> Result<Arc<Session>, String> {
        self.with(key, source, i, plan, want, true)
    }
    /// The same, but nothing is made before somebody asks for a piece.
    pub fn ready(self: &Arc<Self>, key: &str, source: &Path, i: &Inside, plan: &Plan, want: &Want) -> Result<Arc<Session>, String> {
        self.with(key, source, i, plan, want, false)
    }
    fn with(self: &Arc<Self>, key: &str, source: &Path, i: &Inside, plan: &Plan, want: &Want, begins: bool) -> Result<Arc<Session>, String> {
        let had = lock(&self.sessions).get(key).cloned();
        if let Some(s) = had {
            if s.source == source && (s.plan == *plan || s.asked_for == *plan) {
                return Ok(s);
            }
            self.end(key);
        }
        if plan.how == How::AsItIs {
            return Err("It plays as it is.".into());
        }
        let (tools, _) = self.program().ok_or(NO_FFMPEG)?;
        if i.ms == 0 {
            return Err("Nobody can say how long this film is.".into());
        }
        if !crate::net::there(source) {
            return Err("The film is not there.".into());
        }
        let mut now = plan.clone();
        let mut step = 3 * CLOCK;
        let bounds = match &plan.video {
            VideoDo::To(_) => Bounds::even(i.ms, step),
            VideoDo::None => Bounds::even(i.ms, 6 * CLOCK),
            VideoDo::Copy => match self.keys(&tools, source, i) {
                Some(Keys::At(l)) => Bounds::at_keys(&l, i.ms, 4 * CLOCK),
                Some(Keys::Often) => Bounds::even(i.ms, 6 * CLOCK),
                // Nobody knows where its pieces could begin.
                None => {
                    now = plan::instead(i, plan, want, &self.settings());
                    Bounds::even(i.ms, step)
                }
            },
        };
        if !matches!(now.video, VideoDo::To(_)) {
            step = 0;
        }
        let folder = self.dir.join(self.count.fetch_add(1, Ordering::Relaxed).to_string());
        let mut s = Session::new(self, key.into(), source.into(), i.clone(), now, folder, bounds, step, want.from);
        s.asked_for = plan.clone();
        let s = Arc::new(s);
        if begins {
            self.room(&s, true)?;
        }
        // Two that ask at the same moment get the same one.
        let mut l = lock(&self.sessions);
        if let Some(o) = l.get(key).filter(|o| o.source == source && o.asked_for == *plan) {
            return Ok(o.clone());
        }
        l.insert(key.into(), s.clone());
        drop(l);
        if begins {
            s.begin()?;
        }
        Ok(s)
    }

    fn keys(&self, t: &Tools, path: &Path, i: &Inside) -> Option<Keys> {
        let m = path.metadata().ok();
        let place = (path.to_path_buf(), m.as_ref().map_or(0, |m| m.len()), m.and_then(|m| m.modified().ok()));
        if let Some(k) = lock(&self.keys).iter().find(|k| k.0 == place) {
            return k.1.clone();
        }
        let k = keys::keys(t, path, i);
        let mut l = lock(&self.keys);
        if l.len() > 100 {
            l.remove(0);
        }
        l.push((place, k.clone()));
        k
    }

    /// One that was begun before, also when it sleeps.
    pub fn get(&self, key: &str) -> Option<Arc<Session>> {
        lock(&self.sessions).get(key).cloned()
    }
    /// Whether anything is made for somebody now.
    pub fn busy(&self) -> bool {
        let l: Vec<_> = lock(&self.sessions).values().cloned().collect();
        l.iter().any(|s| s.family().iter().any(|s| s.awake()))
    }
    /// With all that is named below it, "key/p1".
    pub fn stop(&self, key: &str) {
        let below = format!("{key}/");
        let l: Vec<_> = lock(&self.sessions).extract_if(|k, _| k == key || k.starts_with(&below)).collect();
        l.iter().for_each(|s| s.1.close());
    }
    fn end(&self, key: &str) {
        let s = lock(&self.sessions).remove(key);
        if let Some(s) = s {
            s.close();
        }
    }
    pub fn stop_all(&self) {
        let l: Vec<_> = lock(&self.sessions).drain().collect();
        l.iter().for_each(|s| s.1.close());
    }
    pub fn all(&self) -> Vec<Going> {
        let l: Vec<_> = lock(&self.sessions).values().cloned().collect();
        let mut l: Vec<Going> = l.iter().flat_map(|s| s.family()).filter_map(|s| s.going()).collect();
        l.sort_by(|a, b| a.key.cmp(&b.key));
        l
    }

    /// [`whole`], with the chip when there is one.
    pub fn whole(&self, source: &Path, i: &Inside, plan: &Plan, to: &Path, on: &dyn Fn(f32), cancel: &dyn Fn() -> bool) -> Result<(), String> {
        let (t, has) = self.program().ok_or(NO_FFMPEG)?;
        let ways = match &plan.video {
            VideoDo::To(v) => self.ways(i, v),
            _ => vec![NOTHING],
        };
        files::whole_by(&t, &has, &ways, &self.settings(), self.threads(), source, i, plan, to, on, cancel)
    }
    /// A song or a book from `ms` on, made while it is read. [`Converter::whole`] makes a file of it.
    pub fn flow(&self, source: &Path, i: &Inside, plan: &Plan, ms: u64) -> Result<Flow, String> {
        let (t, _) = self.program().ok_or(NO_FFMPEG)?;
        song::flow(&t, source, i, plan, ms)
    }
}

impl Drop for Converter {
    fn drop(&mut self) {
        self.stop_all();
    }
}

fn kind(i: &Inside) -> String {
    i.picture().map_or(String::new(), |p| format!("{} {} {:?}{}", p.codec, p.points, p.range, p.dolby))
}

/// Puts to sleep what nobody looks at. A film that pauses for long only needs its next piece to wake up.
fn watch(c: Weak<Converter>, idle: Duration) {
    let mut looked = Instant::now();
    loop {
        std::thread::sleep((idle / 10).clamp(Duration::from_millis(100), Duration::from_secs(5)));
        let Some(c) = c.upgrade() else { return };
        // Somebody may put an ffmpeg on this computer meanwhile.
        if looked.elapsed() > AGAIN {
            looked = Instant::now();
            lock(&c.program).take_if(|p| p.is_none());
        }
        let l: Vec<_> = lock(&c.sessions).values().cloned().collect();
        for s in l {
            let all = s.family();
            let old = |s: &Arc<Session>| s.idle();
            let newest = all.iter().map(old).min().unwrap_or(idle);
            for x in all.iter().filter(|x| x.awake()) {
                if old(x) >= idle || (old(x) > newest && old(x) >= LEFT.min(idle)) {
                    x.sleep();
                }
            }
            if newest > FORGET {
                c.stop(&s.key);
            }
        }
    }
}
