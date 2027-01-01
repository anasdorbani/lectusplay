//! The library of LectusPlay Home (docs/library.md): folders of this computer, what lies in them, and what is known about it.
#![forbid(unsafe_code)]

mod ahead;
mod around;
mod beside;
mod books;
mod build;
mod casts;
mod edit;
mod episodes;
mod feed;
mod hand;
mod index;
mod item;
mod known;
mod lanes;
mod leaves;
mod look;
mod merge;
mod music;
mod names;
#[cfg(test)]
mod names_test;
mod nfo;
mod pages;
mod photos;
mod pictures;
mod plugged;
mod podcasts;
mod reach;
pub mod reading;
mod reading_page;
mod reads;
mod sets;
mod settings;
mod shape;
mod still;
mod tags;
mod tree;
mod types;
mod watch;
mod words;
mod work;
mod write;
mod xml;
mod zip;
pub use casts::{Fetch, PodcastState};
pub use item::*;
pub use leaves::{Leaves, fit, leaf, leaves};
pub use lectusplay_convert as convert;
pub use lectusplay_know as know;
pub use names::order as sort_name;
pub use plugged::Lacks;
pub use types::*;
pub use words::{Said, Words};

use convert::Inside;
use index::{Index, Piece};
use know::{Know, Look, Sort};
use known::Known;
use look::{Want, Wants};
use pictures::Pictures;
use serde_json::Value;
use settings::Set;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering::SeqCst};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, RwLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// How what is in a file is found out.
#[doc(hidden)]
pub struct Probe {
    /// Whether there is a program for it.
    pub ready: Box<dyn Fn() -> bool + Send + Sync>,
    #[allow(clippy::type_complexity)]
    pub read: Box<dyn Fn(&Path) -> Result<Inside, String> + Send + Sync>,
    /// A photo as JPEG that this program cannot open itself.
    pub still: pictures::Still,
}

pub struct Library {
    dir: PathBuf,
    told: Box<dyn Fn(Event) + Send + Sync>,
    know: Know,
    images: Pictures,
    /// Folders where no NFO files can be written.
    no_nfo: Mutex<HashSet<String>>,
    probe: Probe,
    pods: podcasts::Pods,
    /// New songs and books nobody was told of yet, by their files.
    fresh: Mutex<HashSet<String>>,
    set: Mutex<Set>,
    known: Mutex<Known>,
    shelf: RwLock<Arc<Shelf>>,
    /// Taken before `known`, never the other way round.
    index: Mutex<Index>,
    /// Whether the index could be believed.
    trusted: bool,
    wants: Mutex<Wants>,
    /// The folders that tell by themselves what changes.
    watched: Mutex<HashSet<String>>,
    bell: Condvar,
    work_lock: Mutex<()>,
    work: Condvar,
    /// What the threads do now, the most important first.
    does: Mutex<[Option<State>; 3]>,
    /// Titles that only Wikimedia knows, and which of the two threads that ask do so now; see lanes.rs.
    slow: Mutex<HashSet<String>>,
    lanes: AtomicU8,
    /// Which of them has not seen yet that there is something new.
    handed: AtomicU8,
    /// When a state was told last, and when a look ended.
    last: Mutex<(Option<Instant>, i64)>,
    faces: Mutex<(u64, HashMap<String, String>)>,
    /// Seconds a file has to lie still.
    settle: i64,
    /// Tests: waits are short.
    quick: bool,
    over: AtomicBool,
    threads: Mutex<Vec<JoinHandle<()>>>,
}

type Done = Result<(), String>;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}
/// Seconds since 1970.
fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

impl Library {
    /// Reads what was known, so the shelf is full at once. Nothing is looked at before [`Library::begin`].
    pub fn open(o: Open) -> io::Result<Arc<Library>> {
        // Beside the library, where Home may have put one itself.
        let own = o.dir.parent().unwrap_or(&o.dir).join("tools");
        let tools: Arc<Mutex<Option<convert::Tools>>> = Arc::default();
        let t = tools.clone();
        let still = tools.clone();
        let still = move |p: &Path| still::jpeg(&lock(&still).clone()?, p);
        let ready = move || {
            let mut t = lock(&t);
            if t.is_none() {
                *t = convert::find_tools(&own);
            }
            t.is_some()
        };
        let read = move |p: &Path| {
            let t = lock(&tools).clone().ok_or("There is no ffmpeg.")?;
            convert::probe(&t, p)
        };
        Self::open_with(o, Probe { ready: Box::new(ready), read: Box::new(read), still: Arc::new(still) }, 5)
    }

    #[doc(hidden)]
    pub fn open_with(o: Open, probe: Probe, settle: i64) -> io::Result<Arc<Library>> {
        std::fs::create_dir_all(&o.dir)?;
        let set = settings::load(&o.dir, &o.films);
        let know = Know::open(o.dir.join("know"), &o.outside);
        know.set_language(&set.open.language, &set.open.country);
        know.use_tmdb(&set.key);
        let mut known = Known { folders: set.folders.clone(), words: o.dir.join("words"), ..Known::default() };
        let (index, trusted) = Index::open(&o.dir, &mut known);
        let moved = std::fs::read(o.dir.join("moved.json")).ok().and_then(|b| serde_json::from_slice::<BTreeMap<String, String>>(&b).ok()).unwrap_or_default();
        known.moved = moved.into_iter().filter_map(|(k, v)| Some((k, tree::unhex(&v)?))).collect();
        known.hand = hand::Hand::open(&o.dir)?;
        known.sets = set.open.sets;
        known.write = set.open.nfo;
        // What was said just before a kill may not be in the index yet.
        known.hand_again(now());
        // A folder that was taken away while Home did not run.
        let ids: Vec<String> = known.trees.keys().filter(|t| !known.folders.iter().any(|f| f.id == **t)).cloned().collect();
        if !ids.is_empty() {
            ids.iter().for_each(|i| drop(known.trees.remove(i)));
            known.build(now());
        }
        known.podcasts = set.podcasts.iter().map(|s| casts::Cast::open(&o.dir, s)).collect();
        if !known.podcasts.is_empty() {
            known.build(now());
        }
        known.new_shape = true;
        let shelf = known.shelf(&Shelf::default());
        Ok(Arc::new(Library {
            images: Pictures::open(o.dir.join("pictures"), probe.still.clone(), Duration::from_millis(if o.outside.is_empty() { 60_000 } else { 600 }))?,
            quick: !o.outside.is_empty(),
            pods: podcasts::Pods::new(&o.outside),
            no_nfo: Mutex::default(),
            dir: o.dir,
            told: o.told,
            know,
            probe,
            set: Mutex::new(set),
            known: Mutex::new(known),
            shelf: RwLock::new(Arc::new(shelf)),
            index: Mutex::new(index),
            trusted,
            wants: Mutex::default(),
            watched: Mutex::default(),
            bell: Condvar::new(),
            work_lock: Mutex::default(),
            work: Condvar::new(),
            does: Mutex::default(),
            slow: Mutex::default(),
            lanes: AtomicU8::new(0),
            handed: AtomicU8::new(0),
            last: Mutex::default(),
            faces: Mutex::default(),
            fresh: Mutex::default(),
            settle,
            over: AtomicBool::new(false),
            threads: Mutex::default(),
        }))
    }

    /// The first look, and everything that goes on by itself after it.
    pub fn begin(self: &Arc<Self>) {
        let mut l = lock(&self.threads);
        if !l.is_empty() || self.over.load(SeqCst) {
            return;
        }
        for f in self.folders() {
            self.want(&f.id, if self.trusted { Want::Quick } else { Want::Full });
        }
        for (name, run) in [
            ("looker", Library::looker as fn(Arc<Library>)),
            ("reader", Library::reader),
            ("asker", Library::asker),
            ("slow asker", Library::slow_asker),
            ("keeper", Library::keeper),
            ("watcher", Library::watcher),
            ("pictures", |l| l.fetcher(false)),
            ("slow pictures", |l| l.fetcher(true)),
            ("ahead", |l| l.ahead(false)),
            ("slow ahead", |l| l.ahead(true)),
            ("podcasts", Library::podcaster),
            ("episodes", Library::episoder),
        ] {
            let me = self.clone();
            match std::thread::Builder::new().name(format!("library {name}")).spawn(move || run(me)) {
                Ok(h) => l.push(h),
                Err(e) => eprintln!("The library cannot work: {e}"),
            }
        }
    }
    /// Ends all threads and writes what is not written yet.
    pub fn stop(&self) {
        self.over.store(true, SeqCst);
        self.know.stop();
        self.pods.stop();
        self.bell.notify_all();
        drop(lock(&self.work_lock));
        self.work.notify_all();
        let l = std::mem::take(&mut *lock(&self.threads));
        for h in l {
            // It may be one of them that calls this.
            if h.thread().id() != std::thread::current().id() {
                let _ = h.join();
            }
        }
        self.save();
    }

    /// Shows what the others found, a little at a time, and writes it down.
    fn keeper(self: Arc<Self>) {
        let (mut shown, mut saved, begun) = (Instant::now(), Instant::now(), Instant::now());
        while !self.over.load(SeqCst) {
            std::thread::sleep(Duration::from_millis(if self.quick { 20 } else { 250 }));
            // In the first minutes somebody waits for it; later it only costs.
            let pause = if self.quick { Duration::ZERO } else { Duration::from_secs(if begun.elapsed().as_secs() < 600 { 2 } else { 10 }) };
            if shown.elapsed() >= pause && lock(&self.known).is_new() {
                self.publish();
                shown = Instant::now();
            }
            if saved.elapsed().as_secs() >= 20 {
                self.save();
                saved = Instant::now();
            }
        }
    }

    pub(crate) fn publish(&self) {
        let rev = {
            let mut k = lock(&self.known);
            if !k.is_new() {
                return;
            }
            let last = self.shelf();
            let s = k.shelf(&last);
            let rev = s.rev;
            *self.shelf.write().unwrap_or_else(|e| e.into_inner()) = Arc::new(s);
            rev
        };
        (self.told)(Event::Changed(rev));
    }
    fn save(&self) {
        let mut x = lock(&self.index);
        let (p, all) = {
            let mut k = lock(&self.known);
            let live = k.items.len() + k.trees.values().map(|t| t.len()).sum::<usize>();
            let all = x.is_old(live);
            let moved = std::mem::take(&mut k.dirty_moved).then(|| k.moved.iter().map(|(k, v)| (k.clone(), tree::hex(v))).collect::<BTreeMap<_, _>>());
            if let Some(b) = moved.and_then(|m| serde_json::to_vec(&m).ok())
                && settings::write_whole(&self.dir.join("moved.json"), &b, false).is_err()
            {
                k.dirty_moved = true;
            }
            (Piece::of(&mut k, all), all)
        };
        let Some(p) = p else { return };
        if let Err(e) = if all { x.write_all(p) } else { x.write(p) } {
            eprintln!("The library could not be written: {e}");
        }
    }
    /// What one of the threads does now; None for nothing.
    fn doing(&self, who: usize, s: Option<State>) {
        // Each beginning and each end is told, and between them a little.
        let end = s.is_none();
        let turn = std::mem::replace(&mut lock(&self.does)[who], s).is_none() || end;
        {
            let mut l = lock(&self.last);
            if !turn && l.0.is_some_and(|t| t.elapsed() < Duration::from_millis(500)) {
                return;
            }
            l.0 = Some(Instant::now());
        }
        (self.told)(Event::Scan(self.state()));
    }

    // ---- what there is

    pub fn shelf(&self) -> Arc<Shelf> {
        self.shelf.read().unwrap_or_else(|e| e.into_inner()).clone()
    }
    pub fn folders(&self) -> Vec<Folder> {
        lock(&self.set).folders.clone()
    }
    /// The folders as the admin sees them: whether they are there, and how much is in them.
    pub fn folder_states(&self) -> Vec<FolderState> {
        let s = self.shelf();
        let mut n: HashMap<&str, usize> = HashMap::new();
        for i in s.items.iter().filter(|i| matches!(i.sort, Sort::Movie | Sort::Show | Sort::Video | Sort::Song | Sort::Photo | Sort::Book | Sort::AudioBook | Sort::Podcast)) {
            *n.entry(&i.folder).or_default() += 1;
        }
        let away = lock(&self.known).away.clone();
        self.folders().iter().map(|f| FolderState::of(f, !away.contains(&f.id) && Path::new(&f.path).is_dir(), n.get(f.id.as_str()).copied().unwrap_or(0))).collect()
    }
    pub fn counts(&self) -> Counts {
        let mut c = Counts::default();
        for i in &self.shelf().items {
            match i.sort {
                Sort::Movie => c.movies += 1,
                Sort::Show => c.shows += 1,
                Sort::Episode => c.episodes += 1,
                Sort::Video => c.videos += 1,
                Sort::Extra => c.extras += 1,
                Sort::Collection => c.collections += 1,
                Sort::Artist => c.artists += 1,
                Sort::Album => c.albums += 1,
                Sort::Song => c.songs += 1,
                Sort::Photo => c.photos += 1,
                Sort::Book => c.books += 1,
                Sort::AudioBook => c.audiobooks += 1,
                Sort::Podcast => c.podcasts += 1,
                _ => {}
            }
        }
        c.unsure = lock(&self.known).items.values().filter(|k| work::is_unsure(k)).count();
        c
    }
    /// Titles nobody outside knows for sure.
    pub fn unsure(&self) -> Vec<Arc<Item>> {
        let k = lock(&self.known);
        let mut l: Vec<_> = k.items.values().filter(|k| work::is_unsure(k)).collect();
        l.sort_by(|a, b| a.order.cmp(&b.order));
        l.into_iter().map(|k| k.item.clone()).collect()
    }
    /// Questions to Wikimedia since the start, and how often it said that it is too much.
    pub fn asked(&self) -> (u32, u32) {
        self.know.asked()
    }
    pub fn state(&self) -> State {
        let last = lock(&self.last).1;
        let s = lock(&self.does).iter().flatten().next().cloned().unwrap_or_default();
        State { last, ..s }
    }

    // ---- folders and settings

    pub fn add_folder(&self, name: &str, path: &str, kind: FolderKind) -> Result<Folder, String> {
        let f = {
            let mut s = lock(&self.set);
            let mut new = s.clone();
            let f = new.add(name, path, kind)?;
            new.save(&self.dir)?;
            *s = new;
            f
        };
        self.folders_are_new();
        self.want(&f.id, Want::Full);
        Ok(f)
    }
    pub fn change_folder(&self, id: &str, name: Option<&str>, path: Option<&str>, kind: Option<FolderKind>) -> Done {
        let other = {
            let mut s = lock(&self.set);
            let mut new = s.clone();
            let path = path.map(|p| new.fits(p, id)).transpose()?;
            let f = new.folders.iter_mut().find(|f| f.id == id).ok_or("This folder is not in the library.")?;
            if f.fixed && path.as_ref().is_some_and(|p| *p != f.path) {
                return Err("This folder is given when Home starts, and can only be changed there.".into());
            }
            if kind.is_some_and(|k| k != f.kind && (k == FolderKind::Podcasts || f.kind == FolderKind::Podcasts)) {
                return Err("Podcasts have a folder of their own. Add another folder instead.".into());
            }
            let old = f.clone();
            if let Some(n) = name.map(str::trim).filter(|n| !n.is_empty()) {
                f.name = n.into();
            }
            f.path = path.unwrap_or(std::mem::take(&mut f.path));
            f.kind = kind.unwrap_or(f.kind);
            let other = f.path != old.path || f.kind != old.kind;
            new.save(&self.dir)?;
            *s = new;
            other
        };
        self.folders_are_new();
        if other {
            let mut k = lock(&self.known);
            k.shape_again(Some(id));
            k.build(now());
            drop(k);
            self.want(id, Want::Full);
        }
        self.publish();
        Ok(())
    }
    /// Out of the library; no file is touched.
    pub fn remove_folder(&self, id: &str) -> Done {
        {
            let mut s = lock(&self.set);
            let mut new = s.clone();
            match new.folders.iter().find(|f| f.id == id) {
                None => return Err("This folder is not in the library.".into()),
                Some(f) if f.fixed => return Err("This folder is given when Home starts, and can only be taken away there.".into()),
                _ => {}
            }
            new.folders.retain(|f| f.id != id);
            if new.open.before == id {
                new.open.before.clear();
            }
            new.podcasts.retain(|p| p.folder != id);
            new.save(&self.dir)?;
            *s = new;
        }
        self.folders_are_new();
        {
            let mut k = lock(&self.known);
            k.put(id, tree::Tree::new(), now());
            k.trees.remove(id);
            k.away.remove(id);
            let (gone, stay): (Vec<_>, Vec<_>) = std::mem::take(&mut k.podcasts).into_iter().partition(|c| c.sub.folder == id);
            k.podcasts = stay;
            gone.iter().for_each(|c| c.forget(&self.dir));
            k.build(now());
        }
        self.publish();
        self.save();
        Ok(())
    }
    fn folders_are_new(&self) {
        let l = self.folders();
        let mut k = lock(&self.known);
        k.folders = l;
        k.new_shape = true;
    }
    /// Folders of this computer to choose from; "" begins at the top.
    pub fn places(&self, path: &str) -> Result<Places, String> {
        settings::places(path)
    }
    pub fn settings(&self) -> Settings {
        lock(&self.set).open.clone()
    }
    /// Any of the settings; `tmdb` is the key, "" takes it away. The error is "key" when TMDB does not know it.
    pub fn set_settings(&self, change: Value) -> Done {
        let key = change.get("tmdb").and_then(Value::as_str).map(|k| k.trim().to_string());
        if let Some(k) = &key {
            self.know.set_tmdb(k).map_err(|_| "key")?;
        }
        let again = {
            let mut s = lock(&self.set);
            let mut new = s.clone();
            new.change(&change)?;
            if let Some(k) = key {
                new.key = k;
            }
            new.open.tmdb = !new.key.is_empty();
            let again = new.key != s.key || (&new.open.language, &new.open.country) != (&s.open.language, &s.open.country);
            new.save(&self.dir)?;
            *s = new;
            again
        };
        if again {
            let s = self.settings();
            self.know.set_language(&s.language, &s.country);
            // With a key others are asked.
            lock(&self.slow).clear();
            let mut k = lock(&self.known);
            let ids: Vec<String> = k.items.values().filter(|k| k.asked > 0).map(|k| k.item.id.clone()).collect();
            for i in ids {
                k.change(&i, |k, _| (k.asked, k.level) = (0, 0));
            }
        }
        {
            let mut k = lock(&self.known);
            let s = self.settings();
            k.dirty_sets |= std::mem::replace(&mut k.sets, s.sets) != s.sets;
            if std::mem::replace(&mut k.write, s.nfo) != s.nfo {
                lock(&self.no_nfo).clear();
                k.to_write = if s.nfo { k.items.keys().cloned().collect() } else { Default::default() };
            }
        }
        self.publish();
        self.news();
        Ok(())
    }
    /// Looks now, in the background. `all` reads every file again.
    pub fn scan(self: &Arc<Self>, folder: Option<&str>, all: bool) {
        for f in self.folders().iter().filter(|f| folder.is_none_or(|x| x == f.id)) {
            self.want(&f.id, if all { Want::All } else { Want::Full });
        }
    }

    // ---- pictures

    /// The picture of an item, at most so wide and high (0 for any), as a file on this computer.
    /// One from outside that is not here yet is waited for a few seconds. After that there is none, and it is there when somebody asks again.
    pub fn picture(&self, id: &str, look: Look, index: usize, wide: u32, high: u32) -> Option<Shown> {
        let s = self.shelf();
        let i = s.find(id)?;
        let l = i.facts.pictures.iter().filter(|p| p.look == look).map(|p| p.at.as_str());
        let until = self.patience();
        if index > 0 {
            return self.images.shown(l.clone().nth(index)?, &self.know, wide, high, until);
        }
        // One that is gone, or was not given when it was asked for, gives way to the next, but only for the first place.
        let (bad, good): (Vec<&str>, Vec<&str>) = l.partition(|at| self.images.is_refused(at));
        good.into_iter().chain(bad).find_map(|at| self.images.shown(at, &self.know, wide, high, until))
    }
    /// Where a photo was taken, north and east in degrees. It is read out of the file each time and kept nowhere. Whoever asks has to make sure that the person may see the photo.
    pub fn photo_place(&self, id: &str) -> Option<(f64, f64)> {
        let s = self.shelf();
        let i = s.find(id).filter(|i| i.sort == Sort::Photo)?;
        photos::place(&s.path(i, i.files.first()?)?)
    }
    /// The words of a song: from the LRC file beside it, or out of the file itself.
    pub fn words(&self, id: &str) -> Option<Words> {
        let s = self.shelf();
        let i = s.find(id).filter(|i| i.sort == Sort::Song)?;
        let path = s.path(i, i.files.first()?)?;
        let beside = ["lrc", "LRC", "Lrc"].iter().map(|e| path.with_extension(e)).find(|p| std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.len() <= words::LARGEST));
        let read = beside.and_then(|p| std::fs::read(p).ok()).map(|b| words::read(&nfo::text_of(&b))).filter(|w| !w.lines.is_empty());
        read.or_else(|| tags::words(&path).map(|w| words::read(&w))).filter(|w| !w.lines.is_empty())
    }
    /// Whether a picture was fetched already; nobody is asked.
    pub fn has_picture(&self, at: &str) -> bool {
        self.images.is_here(at)
    }
    pub fn person_picture(&self, name: &str, wide: u32) -> Option<Shown> {
        let s = self.shelf();
        let plain = lectusplay_core::folder::same(name);
        let at = {
            let mut l = lock(&self.faces);
            if l.0 != s.rev || l.1.is_empty() {
                let mut m = HashMap::new();
                for p in s.items.iter().flat_map(|i| &i.facts.people).filter(|p| !p.picture.is_empty()) {
                    m.entry(lectusplay_core::folder::same(&p.name)).or_insert_with(|| p.picture.clone());
                }
                *l = (s.rev, m);
            }
            l.1.get(&plain)?.clone()
        };
        self.images.shown(&at, &self.know, wide, 0, self.patience())
    }
    /// Until when somebody waits for a picture from outside.
    fn patience(&self) -> Option<Instant> {
        let going = self.settings().outside && !lock(&self.threads).is_empty();
        going.then(|| Instant::now() + Duration::from_secs(if self.quick { 1 } else { 5 }))
    }
}
