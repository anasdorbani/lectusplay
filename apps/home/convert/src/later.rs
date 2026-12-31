//! What is made ahead of time, while nobody watches: small pictures for the timeline, one for each chapter, and where intro and credits are. One thread and one ffmpeg, which gets only what others leave over. All that is done is on the disk, so it goes on after a restart where it was.

use crate::kept::{DAY, Fail, Kept, folder, read_heard, size, write_heard};
use crate::marks::find_more;
use crate::*;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// One film, or a song.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Film {
    /// Its number: small hex.
    pub key: String,
    pub path: PathBuf,
    pub inside: Inside,
    pub size: u64,
    pub changed: i64,
    /// Seconds since 1970, when it came.
    pub added: i64,
    /// Whoever gets the marks has those of this file already.
    pub marked: bool,
    /// Only how loud it is has to be found out.
    pub song: bool,
}

/// What came out. Never a list with nothing in it.
#[derive(Clone, Debug, PartialEq)]
pub enum Told {
    /// Without what the names of chapters say.
    Marks(String, Vec<Found>),
    /// There are pictures of this one now.
    Pictures(String),
}

/// For the admin.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Doing {
    /// The file, and "marks", "pictures" or "loudness".
    pub key: String,
    pub what: String,
    /// How many files are left.
    pub left: usize,
    /// Why it waits: "never", "night", "busy", "ffmpeg"; "full" when there is no more room for pictures; "" when it does not.
    pub waits: &'static str,
    pub bytes: u64,
}

const WIDE: u32 = 320;
const EVERY: u64 = 10_000;
const CHAPTER: u32 = 480;
/// Seconds since 1970, and the hour of the day here.
type Clock = Box<dyn Fn() -> (i64, i8) + Send + Sync>;
/// So long something is new, in seconds.
const NEW: i64 = 2 * DAY;
/// So long nobody may watch before it begins.
const REST: Duration = Duration::from_secs(60);
/// A film that is not there may be on a disk that is off.
const AWAY: Duration = Duration::from_secs(3600);

#[derive(Default)]
struct Now {
    films: Arc<Vec<Vec<Film>>>,
    /// The list is new.
    fresh: bool,
    soon: VecDeque<String>,
    kept: HashMap<String, Kept>,
    away: HashMap<String, Instant>,
    told: HashSet<String>,
    doing: Doing,
}

pub struct Later {
    all: Arc<Converter>,
    dir: PathBuf,
    busy: Box<dyn Fn() -> bool + Send + Sync>,
    told: Box<dyn Fn(Told) + Send + Sync>,
    clock: Clock,
    rest: Duration,
    now: Mutex<Now>,
    bell: Condvar,
    over: AtomicBool,
    thread: Mutex<Option<JoinHandle<()>>>,
}

enum Job {
    Marks(Vec<Film>, u64),
    Pictures(Film),
    Loud(Film),
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}
fn time() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}
/// The same as long as the same episodes are in a season.
fn sum(l: &[Film]) -> u64 {
    let mut h = DefaultHasher::new();
    l.iter().for_each(|f| (&f.key, f.size, f.changed).hash(&mut h));
    h.finish()
}

impl Later {
    /// `dir` is only for this. `busy` says when it may not work, beside what [`Converter`] knows itself. `told` is called from its thread.
    pub fn open(all: Arc<Converter>, dir: PathBuf, busy: Box<dyn Fn() -> bool + Send + Sync>, told: Box<dyn Fn(Told) + Send + Sync>) -> Arc<Later> {
        Later::open_with(all, dir, busy, told, Box::new(|| (time(), jiff::Zoned::now().hour())), REST)
    }
    pub(crate) fn open_with(all: Arc<Converter>, dir: PathBuf, busy: Box<dyn Fn() -> bool + Send + Sync>, told: Box<dyn Fn(Told) + Send + Sync>, clock: Clock, rest: Duration) -> Arc<Later> {
        let l = Arc::new(Later { all, dir, busy, told, clock, rest, now: Mutex::default(), bell: Condvar::new(), over: AtomicBool::new(false), thread: Mutex::default() });
        let me = Arc::downgrade(&l);
        let work = move || {
            let mut quiet = Instant::now();
            // Held only for one round, so that it ends when nobody else has it.
            while let Some(l) = me.upgrade().filter(|l| !l.over.load(Ordering::SeqCst)) {
                l.round(&mut quiet);
            }
        };
        *lock(&l.thread) = std::thread::Builder::new().name("later".into()).spawn(work).ok();
        l
    }

    /// Everything there is, the most important first: the episodes of a season together and in their order, everything else alone. It takes the place of what was said before, and what is not in it any more is thrown away after a week.
    pub fn want(&self, mut l: Vec<Vec<Film>>) {
        l.iter_mut().for_each(|l| l.retain(|f| folder(&self.dir, &f.key).is_some()));
        l.retain(|l| !l.is_empty());
        let mut n = lock(&self.now);
        n.films = Arc::new(l);
        n.fresh = true;
        self.bell.notify_all();
    }
    /// Somebody asked for the pictures of this one: it comes next.
    pub fn soon(&self, key: &str) {
        let mut n = lock(&self.now);
        n.soon.retain(|k| k != key);
        n.soon.push_front(key.into());
        n.soon.truncate(20);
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

    /// The sheets for the timeline, when they are made.
    pub fn tiles(&self, key: &str) -> Option<Tiles> {
        self.kept(key)?.tiles
    }
    pub fn sheet(&self, key: &str, n: u32) -> Option<PathBuf> {
        self.tiles(key).filter(|t| n < t.sheets)?;
        Some(folder(&self.dir, key)?.join(format!("{n}.jpg")))
    }
    /// The picture of a chapter, counted from 0.
    pub fn chapter(&self, key: &str, n: u32) -> Option<PathBuf> {
        self.kept(key)?.chapters?.contains(&n).then_some(())?;
        Some(folder(&self.dir, key)?.join(format!("c{n}.jpg")))
    }
    /// What was found in this one, without what the names of chapters say.
    pub fn marks(&self, key: &str) -> Vec<Found> {
        self.kept(key).map_or(Vec::new(), |k| k.marks)
    }
    /// By how many dB to make this song louder for -18 LUFS, when it was measured.
    pub fn loud(&self, key: &str) -> Option<f32> {
        // Only what is remembered: this is asked for each song of a long list.
        lock(&self.now).kept.get(key)?.loud?.gain
    }
    pub fn doing(&self) -> Doing {
        lock(&self.now).doing.clone()
    }

    fn kept(&self, key: &str) -> Option<Kept> {
        if let Some(k) = lock(&self.now).kept.get(key) {
            return Some(k.clone());
        }
        // Not remembered: anybody may ask for any number.
        Some(Kept::read(&folder(&self.dir, key)?))
    }
    fn keep(&self, key: &str, change: impl FnOnce(&mut Kept)) {
        let Some(at) = folder(&self.dir, key) else { return };
        let mut n = lock(&self.now);
        let k = n.kept.entry(key.into()).or_insert_with(|| Kept::read(&at));
        change(k);
        let k = k.clone();
        drop(n);
        if let Err(e) = k.write(&at) {
            eprintln!("What is made ahead of time cannot be kept: {e}");
        }
    }

    /// Why nothing may be done now.
    fn waits(&self) -> &'static str {
        match self.all.settings().later {
            When::Never => "never",
            _ if self.all.busy() || self.all.making.load(Ordering::SeqCst) || (self.busy)() => "busy",
            _ => "",
        }
    }
    /// Whether what is old may be done now, too.
    fn all_of_it(&self) -> bool {
        self.all.settings().later != When::Night || (1..6).contains(&(self.clock)().1)
    }

    fn round(self: &Arc<Self>, quiet: &mut Instant) {
        let fresh = std::mem::take(&mut lock(&self.now).fresh);
        if fresh {
            self.look_over();
        }
        let (job, by_day, left, full) = self.next();
        let mut waits = self.waits();
        if waits == "busy" {
            *quiet = Instant::now();
        } else if waits.is_empty() && quiet.elapsed() < self.rest {
            waits = "busy";
        }
        let tools = self.all.tools();
        if waits.is_empty() && tools.is_none() {
            waits = "ffmpeg";
        }
        if waits.is_empty() && job.is_none() && left > 0 {
            waits = "night";
        }
        let bytes = {
            let mut n = lock(&self.now);
            let bytes = n.kept.values().map(|k| k.bytes).sum();
            n.doing = Doing { left, waits: if !waits.is_empty() || !full { waits } else { "full" }, bytes, ..Doing::default() };
            bytes
        };
        let (Some(job), Some(t), "") = (job, tools, waits) else {
            let n = lock(&self.now);
            if !n.fresh && !self.over.load(Ordering::SeqCst) {
                drop(self.bell.wait_timeout(n, (self.rest / 4).min(Duration::from_secs(5))));
            }
            return;
        };
        let (key, what) = match &job {
            Job::Marks(l, _) => (l[0].key.clone(), "marks"),
            Job::Pictures(f) => (f.key.clone(), "pictures"),
            Job::Loud(f) => (f.key.clone(), "loudness"),
        };
        lock(&self.now).doing = Doing { key, what: what.into(), left, waits: "", bytes };
        // Also when only this thread still knows of it.
        let cancel = || self.over.load(Ordering::SeqCst) || Arc::strong_count(self) == 1 || !self.waits().is_empty() || !(by_day || self.all_of_it());
        match job {
            Job::Marks(l, with) => self.find(&t, &l, with, &cancel),
            Job::Pictures(f) => self.draw(&t, &f, &cancel),
            Job::Loud(f) => match loudness(&t, &f.path, &f.inside, &cancel) {
                _ if cancel() => {}
                Ok(gain) => self.keep(&f.key, |k| (k.loud, k.no_loud) = (Some(kept::Loud { gain }), Fail::default())),
                Err(e) => self.failed(&f, e, |k| &mut k.no_loud),
            },
        }
    }

    /// What has to be done first and may be done now, whether also by day, how many files are left in all, and whether there is no room for more pictures.
    fn next(&self) -> (Option<Job>, bool, usize, bool) {
        let (s, any, now) = (self.all.settings(), self.all_of_it(), (self.clock)().0);
        let mut n = lock(&self.now);
        n.away.retain(|_, t| t.elapsed() < AWAY);
        let full = n.kept.values().map(|k| k.bytes).sum::<u64>() >= s.later_gb as u64 * 1_000_000_000;
        let nothing = Kept::default();
        let of = |f: &Film| n.kept.get(&f.key).unwrap_or(&nothing);
        let there = |f: &Film| !n.away.contains_key(&f.key);
        let draw = |f: &Film| {
            let k = of(f);
            let less = (s.timelines && k.tiles.is_none()) || (s.chapters && k.chapters.is_none() && !f.inside.chapters.is_empty());
            less && !full && f.inside.picture().is_some() && f.inside.ms > 0 && k.no_pictures.again <= now && there(f)
        };
        let new = |f: &Film| f.added > now - NEW;
        let (mut job, mut left) = (None, HashSet::<&str>::new());
        for l in n.films.iter() {
            if l.iter().any(|f| f.song) {
                for f in l.iter().filter(|f| s.loudness && of(f).loud.is_none() && of(f).no_loud.again <= now && there(f)) {
                    left.insert(f.key.as_str());
                    if new(f) || any {
                        job.get_or_insert_with(|| (Job::Loud(f.clone()), new(f)));
                    }
                }
                continue;
            }
            if s.marks {
                let with = sum(l);
                let open: Vec<&Film> = l.iter().filter(|f| of(f).with != Some(with) && of(f).no_marks.again <= now && there(f)).collect();
                // Those that were compared once were heard already, so a new episode costs little.
                let by_day = open.iter().any(|f| new(f)) && open.iter().all(|f| new(f) || of(f).with.is_some());
                if !open.is_empty() && job.is_none() && (by_day || any) {
                    job = Some((Job::Marks(l.clone(), with), by_day));
                }
                left.extend(open.iter().map(|f| f.key.as_str()));
            }
            for f in l.iter().filter(|f| draw(f)) {
                left.insert(&f.key);
                if new(f) || any {
                    job.get_or_insert_with(|| (Job::Pictures(f.clone()), new(f)));
                }
            }
        }
        let first = n.soon.iter().find_map(|k| n.films.iter().flatten().find(|f| f.key == *k && draw(f) && (new(f) || any)));
        let (job, by_day) = first.map(|f| (Job::Pictures(f.clone()), new(f))).or(job).map_or((None, false), |(j, d)| (Some(j), d));
        (job, by_day, left.len(), full)
    }

    /// The list is new: what was made of other films in the same places is thrown away, and what nobody knows any more a week later.
    fn look_over(&self) {
        let films = lock(&self.now).films.clone();
        let mut known = HashSet::new();
        for f in films.iter().flatten() {
            let Some(at) = folder(&self.dir, &f.key) else { continue };
            known.insert(f.key.as_str());
            let mut k = self.kept(&f.key).unwrap_or_default();
            if (k.size, k.changed) != (f.size, f.changed) {
                let _ = fs::remove_dir_all(&at);
                k = Kept { size: f.size, changed: f.changed, ..Kept::default() };
            } else if k.gone != 0 {
                k.gone = 0;
                let _ = k.write(&at);
            }
            let marks = k.marks.clone();
            let mut n = lock(&self.now);
            n.kept.insert(f.key.clone(), k);
            // The list of whoever wants them was made again, without them.
            let tell = !f.marked && !marks.is_empty() && n.told.insert(f.key.clone());
            drop(n);
            if tell {
                (self.told)(Told::Marks(f.key.clone(), marks));
            }
        }
        lock(&self.now).kept.retain(|k, _| known.contains(k.as_str()));
        // An empty list more likely means that something is wrong.
        if known.is_empty() {
            return;
        }
        for at in fs::read_dir(&self.dir).into_iter().flatten().flatten().flat_map(|d| fs::read_dir(d.path()).into_iter().flatten().flatten()) {
            let key = at.file_name().to_string_lossy().into_owned();
            let Some(own) = folder(&self.dir, &key).filter(|own| *own == at.path() && !known.contains(key.as_str())) else { continue };
            let mut k = Kept::read(&own);
            if k.gone == 0 {
                k.gone = time();
                let _ = k.write(&own);
            } else if time() - k.gone > 7 * DAY {
                let _ = fs::remove_dir_all(&own);
            }
        }
    }

    fn find(&self, t: &Tools, l: &[Film], with: u64, cancel: &dyn Fn() -> bool) {
        let at: Vec<PathBuf> = l.iter().filter_map(|f| folder(&self.dir, &f.key)).collect();
        // A whole season on a disk that is off is not compared again and again.
        let open: Vec<&Film> = l.iter().filter(|f| self.kept(&f.key).is_none_or(|k| k.with != Some(with))).collect();
        if open.iter().all(|f| !f.path.is_file()) {
            return lock(&self.now).away.extend(open.iter().map(|f| (f.key.clone(), Instant::now())));
        }
        let mut had: Vec<_> = at.iter().map(|at| read_heard(at).unwrap_or_default()).collect();
        let files: Vec<(PathBuf, Inside)> = l.iter().map(|f| (f.path.clone(), f.inside.clone())).collect();
        let found = find_more(
            t,
            &files,
            &mut had,
            &mut |n, h| {
                // First whose it is, or it would count as that of another film after a restart.
                self.keep(&l[n].key, |_| {});
                let _ = write_heard(&at[n], h);
            },
            cancel,
        );
        if cancel() {
            return;
        }
        for (f, m) in l.iter().zip(found) {
            match m {
                Ok(m) => {
                    let m: Vec<Found> = m.into_iter().filter(|m| m.sure < 1.).collect();
                    // One more episode moves them by a hair, which is no news.
                    let near = |a: &Found, b: &Found| a.kind == b.kind && a.from.abs_diff(b.from) < 1000 && a.to.abs_diff(b.to) < 1000;
                    let had = self.kept(&f.key).unwrap_or_default().marks;
                    let same = had.len() == m.len() && had.iter().zip(&m).all(|(a, b)| near(a, b));
                    let new = !same && !m.is_empty();
                    self.keep(&f.key, |k| {
                        (k.with, k.no_marks) = (Some(with), Fail::default());
                        if !same {
                            k.marks.clone_from(&m);
                        }
                    });
                    if new {
                        lock(&self.now).told.insert(f.key.clone());
                        (self.told)(Told::Marks(f.key.clone(), m));
                    }
                }
                Err(e) => self.failed(f, e, |k| &mut k.no_marks),
            }
        }
    }

    fn draw(&self, t: &Tools, f: &Film, cancel: &dyn Fn() -> bool) {
        let (s, Some(at)) = (self.all.settings(), folder(&self.dir, &f.key)) else { return };
        let k = self.kept(&f.key).unwrap_or_default();
        let made = || -> Result<_, String> {
            let tiles = match k.tiles {
                None if s.timelines => Some(timeline(t, &f.path, &f.inside, EVERY, WIDE, 10, 10, &at, cancel)?),
                x => x,
            };
            let chapters = match k.chapters {
                None if s.chapters => Some(files::chapters(t, &f.path, &f.inside, CHAPTER, &at, cancel)?),
                x => x,
            };
            Ok((tiles, chapters))
        };
        match made() {
            _ if cancel() => {}
            Ok((tiles, chapters)) => {
                self.keep(&f.key, |k| (k.tiles, k.chapters, k.bytes, k.no_pictures) = (tiles, chapters, size(&at), Fail::default()));
                (self.told)(Told::Pictures(f.key.clone()));
            }
            Err(e) => self.failed(f, e, |k| &mut k.no_pictures),
        }
    }

    fn failed(&self, f: &Film, words: String, what: fn(&mut Kept) -> &mut Fail) {
        if f.path.is_file() {
            self.keep(&f.key, |k| what(k).add(time(), words));
        } else {
            lock(&self.now).away.insert(f.key.clone(), Instant::now());
        }
    }
}

impl Drop for Later {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
#[path = "later_tests.rs"]
mod tests;
