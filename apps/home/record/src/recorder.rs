//! Puts it all together: a thread that looks at the clock, one that keeps the guides new, one that finishes what was recorded, and one for each connection.

use crate::ear::{Ear, Heard};
use crate::feed::{Feed, World};
use crate::files;
use crate::guide::Want;
use crate::plan::{Planned, Will, Wish};
use crate::source::{Source, held};
use crate::store::Store;
use crate::tape::{Stand, Tape};
use crate::types::*;
use lectusplay_convert::{Tools, find_tools};
use lectusplay_core::Cancel;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime};

pub(crate) const MINUTE: i64 = 60_000;
pub(crate) const DAY: i64 = 86_400_000;
pub(crate) const GB: u64 = 1 << 30;
/// So much of a disk is never used, whatever the settings say.
pub(crate) const LEAST: u64 = 300 << 20;

/// Without an ffmpeg it is looked for again so often.
const AGAIN: Duration = Duration::from_secs(30);

/// The ffmpeg that was found, and when somebody looked. One may come later: the admin lets Home get it.
pub(crate) struct Found(Mutex<(Option<Tools>, Instant)>);
impl Found {
    pub(crate) fn get(&self, dir: &Path) -> Option<Tools> {
        let mut t = held(&self.0);
        if t.0.is_none() && t.1.elapsed() > AGAIN {
            *t = (find_tools(dir), Instant::now());
        }
        t.0.clone()
    }
}

/// How many bytes of a disk are free, None when nobody knows.
pub type Free = Box<dyn Fn(&Path) -> Option<u64> + Send + Sync>;

pub struct Setup {
    /// The data folder of Home: all is in `record/` there, and in `recordings/` when the settings name no other folder.
    pub data: PathBuf,
    pub tools: Option<Tools>,
    /// For tests: another clock, another disk, and how often the clock is looked at.
    pub clock: Option<Clock>,
    pub free: Option<Free>,
    pub tick: Duration,
}
impl Setup {
    pub fn new(data: &Path, tools: Option<Tools>) -> Setup {
        Setup { data: data.into(), tools, clock: None, free: None, tick: Duration::from_secs(1) }
    }
}

/// So long a screen is waited for that somebody is just leaving.
const LEAVES: Duration = Duration::from_millis(2500);

/// Why somebody can't watch through Home.
#[derive(Debug, PartialEq)]
pub enum Deaf {
    /// There is no such service.
    None,
    /// All its screens are in use, with other channels.
    Busy,
}
pub struct Listening {
    ear: Arc<Ear>,
    feed: Arc<Feed>,
}
impl Listening {
    pub fn next(&self, most: Duration) -> Heard {
        self.ear.next(most)
    }
}
impl Drop for Listening {
    fn drop(&mut self) {
        self.ear.leave();
        self.feed.nudge(0);
    }
}

/// Records from the TV services of a home. See the top of this crate.
pub struct Recorder {
    pub(crate) all: Arc<All>,
    threads: Mutex<Vec<JoinHandle<()>>>,
}

pub(crate) struct Kept {
    pub store: Store,
    pub rules: Vec<Rule>,
    pub recordings: BTreeMap<String, Recording>,
    pub wishes: HashMap<String, Wish>,
    pub set: Settings,
}
impl Kept {
    pub fn rule(&mut self, r: Rule) -> io::Result<()> {
        self.store.set(&format!("rule|{}", r.id), &r)?;
        match self.rules.iter_mut().find(|x| x.id == r.id) {
            Some(x) => *x = r,
            None => self.rules.push(r),
        }
        Ok(())
    }
    pub fn no_rule(&mut self, id: &str) -> io::Result<()> {
        self.store.put(&format!("rule|{id}"), Value::Null)?;
        self.rules.retain(|r| r.id != id);
        let gone: Vec<String> = self.wishes.keys().filter(|k| k.strip_prefix(id).is_some_and(|r| r.starts_with('-'))).cloned().collect();
        for w in gone {
            self.wish(&w, None)?;
        }
        Ok(())
    }
    pub fn wish(&mut self, id: &str, w: Option<Wish>) -> io::Result<()> {
        self.store.set(&format!("wish|{id}"), &w)?;
        match w {
            Some(w) => drop(self.wishes.insert(id.into(), w)),
            None => drop(self.wishes.remove(id)),
        }
        Ok(())
    }
    /// What cannot be written down stays right in memory, so nothing stops because a disk is full.
    pub fn keep(&mut self, r: Recording) {
        let _ = self.store.set(&format!("rec|{}", r.id), &r);
        self.recordings.insert(r.id.clone(), r);
    }
    pub fn forget(&mut self, id: &str) {
        let _ = self.store.put(&format!("rec|{id}"), Value::Null);
        self.recordings.remove(id);
    }
}

#[derive(Default)]
pub(crate) struct Shown {
    pub want: Want,
    pub airings: Vec<Airing>,
    pub spans: HashMap<(String, String), (i64, i64)>,
    /// The guide on the disk is another one than this was read from.
    pub old: bool,
}

pub(crate) struct All {
    pub home: Box<dyn Home>,
    pub dir: PathBuf,
    pub data: PathBuf,
    pub clock: Clock,
    pub ffmpeg: Found,
    pub free: Free,
    pub state: Mutex<Kept>,
    pub sources: Mutex<Vec<Arc<Source>>>,
    pub feeds: Mutex<Vec<(Arc<Feed>, JoinHandle<()>)>>,
    pub tapes: Mutex<HashMap<String, Arc<Tape>>>,
    pub shown: Mutex<Shown>,
    pub plan: Mutex<Vec<Planned>>,
    /// One plan is made at a time.
    pub planning: Mutex<()>,
    /// What waits to be finished.
    pub after: Mutex<VecDeque<String>>,
    /// Fetched from the past, and given up as somebody needs the screen.
    pub again: Mutex<HashSet<String>>,
    pub dirty: AtomicBool,
    pub poked: AtomicBool,
    pub guides_now: AtomicBool,
    /// Something new is wanted, so the guide may be needed.
    pub tend_now: AtomicBool,
    pub room: AtomicBool,
    pub over: AtomicBool,
    pub cancel: Cancel,
    pub wake: (Mutex<u64>, Condvar),
}

pub(crate) fn random() -> String {
    let mut b = [0u8; 6];
    let _ = getrandom::getrandom(&mut b);
    b.iter().map(|x| format!("{x:02x}")).collect()
}

impl World for All {
    fn now(&self) -> i64 {
        (self.clock)()
    }
    fn source(&self, sid: &str) -> Option<Arc<Source>> {
        held(&self.sources).iter().find(|s| s.sid == sid).cloned()
    }
    fn room(&self) -> bool {
        self.room.load(SeqCst)
    }
    fn over(&self, t: &Arc<Tape>) {
        // Home ends: it goes on with it when it starts again.
        if self.over.load(SeqCst) {
            return;
        }
        let is = t.stand();
        if let Some(id) = t.id.strip_suffix('+') {
            // It is there until all is written down, or another one would begin meanwhile.
            self.mended(id, t, &is);
            held(&self.tapes).remove(&t.id);
            return self.poke();
        }
        held(&self.tapes).remove(&t.id);
        if held(&self.again).remove(&t.id) {
            held(&self.state).forget(&t.id);
            let _ = fs::remove_file(&t.path);
            return self.poke();
        }
        let failed = {
            let mut s = held(&self.state);
            let Some(mut r) = s.recordings.get(&t.id).cloned() else { return };
            self.learn(&mut r, &is);
            r.ended = if r.past { r.to } else { self.now().min(r.to) };
            r.to = r.ended.max(r.from);
            r.words = is.words.clone();
            let failed = is.bytes == 0;
            r.state = if failed { State::Failed } else { State::Packing };
            if failed && r.words.is_empty() {
                r.words = "The channel sent nothing.".into();
            }
            let words = r.words.clone();
            s.keep(r);
            failed.then_some(words)
        };
        match failed {
            Some(words) => {
                let _ = fs::remove_file(&t.path);
                self.home.told(Event::Failed { id: t.id.clone(), words });
            }
            None => held(&self.after).push_back(t.id.clone()),
        }
        self.dirty.store(true, SeqCst);
        self.poke();
    }
}

impl All {
    pub fn poke(&self) {
        *held(&self.wake.0) += 1;
        self.wake.1.notify_all();
    }
    /// Waits, but no longer than until something happens.
    fn rest(&self, most: Duration) {
        let g = held(&self.wake.0);
        let had = *g;
        drop(self.wake.1.wait_timeout_while(g, most, |n| *n == had && !self.over.load(SeqCst)));
    }
    pub fn folder(&self, set: &Settings) -> PathBuf {
        if set.folder.is_empty() { self.data.join("recordings") } else { PathBuf::from(&set.folder) }
    }
    pub(crate) fn hidden(&self, set: &Settings) -> PathBuf {
        self.folder(set).join(files::HIDDEN)
    }
    pub fn set(&self) -> Settings {
        held(&self.state).set.clone()
    }
    pub fn screens(&self, set: &Settings, sid: &str) -> u32 {
        let said = self.source(sid).map_or(0, |s| s.screens());
        // One, when nobody says it: that is right for most services and wrong for none.
        set.screens.get(sid).copied().filter(|n| *n > 0).unwrap_or(said).max(1)
    }
    pub(crate) fn archive(&self, sid: &str, channel: &str) -> u32 {
        self.source(sid).and_then(|s| s.channel(channel)).map_or(0, |c| c.title.archive_days as u32)
    }
    pub fn tools(&self) -> Option<Tools> {
        self.ffmpeg.get(&self.data.join("tools"))
    }
    pub fn may_see(&self, who: &str, a: &Airing) -> bool {
        let c = self.source(&a.sid).and_then(|s| s.channel(&a.channel));
        self.home.may_see(who, a, c.as_ref().map_or("", |c| c.group.as_str()), c.as_ref().is_some_and(|c| c.title.adult))
    }

    pub(crate) fn learn(&self, r: &mut Recording, is: &Stand) {
        r.bytes = is.bytes;
        r.length = is.seconds as u32;
        if is.began > 0 {
            r.began = is.began;
        }
        if r.past {
            r.missing = (((r.to - r.from) / 1000) as u32).saturating_sub(r.length + 5);
        } else {
            r.late = if r.began > 0 { ((r.began - r.from) / 1000).max(0) as u32 } else { 0 };
            r.missing = (is.missing / 1000) as u32;
            r.holes.clone_from(&is.holes);
        }
    }

    // ---- recording

    /// The thread that looks at the clock.
    fn watch(self: &Arc<Self>, tick: Duration) {
        let (mut planned, mut tidied, mut looked) = (0, 0, None::<Instant>);
        let mut warned: HashSet<String> = HashSet::new();
        while !self.over.load(SeqCst) {
            let now = self.now();
            if self.poked.swap(false, SeqCst) {
                self.look_at_services();
                self.dirty.store(true, SeqCst);
            }
            if self.dirty.swap(false, SeqCst) || (now - planned).abs() >= MINUTE {
                planned = now;
                self.replan();
            }
            if looked.is_none_or(|t| t.elapsed() > Duration::from_secs(2).min(tick * 2)) {
                looked = Some(Instant::now());
                self.room.store(self.make_room(0), SeqCst);
            }
            self.begin_due(now, &mut warned);
            self.remember();
            {
                let mut f = held(&self.feeds);
                f.iter().for_each(|x| x.0.nudge(now));
                f.retain(|x| !x.1.is_finished());
            }
            if (now - tidied).abs() >= MINUTE {
                tidied = now;
                self.tidy(now);
            }
            self.rest(tick);
        }
    }

    fn begin_due(self: &Arc<Self>, now: i64, warned: &mut HashSet<String>) {
        let l = held(&self.plan).clone();
        for p in l.iter().filter(|p| p.will == Will::Record && !p.past) {
            if p.from <= now && p.to > now {
                self.begin(p, now);
            } else if p.from > now && p.from <= now + MINUTE && !warned.contains(&p.id) {
                warned.insert(p.id.clone());
                let sid = &p.airing.sid;
                let watching = self.home.watching(sid);
                let heard = held(&self.feeds).iter().any(|f| f.0.sid == *sid && f.0.only_heard());
                let shared = held(&self.feeds).iter().any(|f| f.0.sid == *sid && f.0.channel == p.airing.channel && !f.0.is_over());
                if (watching > 0 || heard) && !shared && self.lines(sid) + watching >= self.screens(&self.set(), sid) {
                    self.home.told(Event::Needs {
                        sid: sid.clone(),
                        id: p.id.clone(),
                        words: format!("“{}” is recorded in a minute, and needs this screen.", p.airing.title),
                        airing: Box::new(p.airing.clone()),
                    });
                }
            }
        }
        // What was sent already waits until there is a screen that nobody needs.
        let idle = |sid: &str| {
            let soon = l.iter().any(|p| p.will == Will::Record && !p.past && p.airing.sid == sid && p.from < now + 2 * MINUTE && p.to > now);
            let any = held(&self.feeds).iter().any(|f| f.0.past.is_some() && !f.0.is_over());
            !any && !soon && self.lines(sid) + self.home.watching(sid) < self.screens(&self.set(), sid)
        };
        if let Some(p) = l.iter().find(|p| p.past && p.will == Will::Record && p.airing.stop + 2 * MINUTE < now && idle(&p.airing.sid)) {
            return self.begin(p, now);
        }
        let mend = held(&self.state).recordings.values().find(|r| r.mend && r.state == State::Done && r.airing.stop + 2 * MINUTE < now).cloned();
        if let Some(r) = mend.filter(|r| idle(&r.airing.sid) && !held(&self.tapes).contains_key(&format!("{}+", r.id))) {
            let path = self.hidden(&self.set()).join(format!("{}-again.ts", r.id));
            let _ = fs::remove_file(&path);
            match Tape::open(&format!("{}+", r.id), &path, i64::MAX, Stand::default()) {
                Ok(t) => self.feed(&r.airing.sid, &r.airing.channel, Some((r.from, r.to)), Arc::new(t)),
                Err(_) => held(&self.state).keep(Recording { mend: false, ..r }),
            }
        }
    }

    /// How many connections there are to a service.
    pub fn lines(&self, sid: &str) -> u32 {
        held(&self.feeds).iter().filter(|f| f.0.sid == sid && !f.0.is_over()).count() as u32
    }

    fn begin(self: &Arc<Self>, p: &Planned, now: i64) {
        let set = self.set();
        let mut r = Recording { id: random(), rule: p.rule.clone(), who: p.who.clone(), airing: p.airing.clone(), from: p.from, to: p.to, past: p.past, parts: 1, ..Recording::default() };
        let rule = {
            let s = held(&self.state);
            // It began already, and the plan is not made anew yet.
            if s.recordings.values().any(|x| x.rule == r.rule && x.airing.channel == r.airing.channel && x.airing.start == r.airing.start) {
                return;
            }
            s.rules.iter().find(|x| x.id == r.rule).cloned()
        };
        let Some(rule) = rule else { return };
        if r.past {
            r.from -= rule.before.unwrap_or(set.before) as i64 * MINUTE;
            r.to = (r.to + rule.after.unwrap_or(set.after) as i64 * MINUTE).min(now);
        }
        if rule.days > 0 {
            r.until = r.to + rule.days as i64 * DAY;
        }
        let path = self.hidden(&set).join(format!("{}.ts", r.id));
        r.file = path.to_string_lossy().into_owned();
        self.dirty.store(true, SeqCst);
        let fail = |mut r: Recording, words: &str| {
            (r.state, r.words, r.ended) = (State::Failed, words.into(), now);
            let id = r.id.clone();
            held(&self.state).keep(r);
            self.home.told(Event::Failed { id, words: words.into() });
        };
        // A disk that is not there now: nothing goes to another one in its place.
        if !set.folder.is_empty() && !Path::new(&set.folder).is_dir() {
            return fail(r, "The folder for recordings is not there.");
        }
        if !self.make_room(0) {
            return fail(r, "There is no room left for recordings.");
        }
        // What was found a moment ago may be from before a change of the settings.
        self.room.store(true, SeqCst);
        let t = match Tape::open(&r.id, &path, if r.past { i64::MAX } else { r.to }, Stand::default()) {
            Ok(t) => Arc::new(t),
            Err(_) => return fail(r, "The folder for recordings can't be written."),
        };
        let (id, sid, channel, past) = (r.id.clone(), r.airing.sid.clone(), r.airing.channel.clone(), r.past.then_some((r.from, r.to)));
        held(&self.state).keep(r);
        held(&self.plan).retain(|x| x.id != p.id);
        self.feed(&sid, &channel, past, t);
        self.home.told(Event::Began(id));
    }

    /// Takes the connection that is there for this channel, or makes one.
    fn feed(self: &Arc<Self>, sid: &str, channel: &str, past: Option<(i64, i64)>, t: Arc<Tape>) {
        held(&self.tapes).insert(t.id.clone(), t.clone());
        let mut l = held(&self.feeds);
        if past.is_none() {
            if l.iter().any(|f| f.0.sid == sid && f.0.channel == channel && f.0.past.is_none() && f.0.add(t.clone())) {
                return;
            }
            let there = l.iter().filter(|f| f.0.sid == sid && !f.0.is_over()).count() as u32;
            if there >= self.screens(&self.set(), sid) {
                self.past_waits(&l, sid);
            }
            // Who watches was told a minute ago that the recording needs this screen.
            if self.most(sid).is_some_and(|n| there >= n) {
                l.iter().filter(|f| f.0.sid == sid && f.0.only_heard()).for_each(|f| f.0.stop());
            }
        }
        self.run(&mut l, Arc::new(Feed::new(sid, channel, past, Some(t))));
    }
    /// What is only fetched from the past can wait.
    fn past_waits(&self, l: &[(Arc<Feed>, JoinHandle<()>)], sid: &str) {
        for f in l.iter().filter(|f| f.0.sid == sid && f.0.past.is_some() && !f.0.is_over()) {
            held(&self.again).extend(held(&self.tapes).values().filter(|x| f.0.has(x)).map(|x| x.id.clone()));
            f.0.stop();
        }
    }
    /// How many screens there are, None when nobody says it.
    fn most(&self, sid: &str) -> Option<u32> {
        let said = self.source(sid).map_or(0, |s| s.screens());
        Some(self.set().screens.get(sid).copied().filter(|n| *n > 0).unwrap_or(said)).filter(|n| *n > 0)
    }
    /// Somebody watches: with those who have this channel already, or on a screen that is free.
    fn listen(self: &Arc<Self>, sid: &str, channel: &str) -> Result<Listening, Deaf> {
        self.source(sid).ok_or(Deaf::None)?;
        let (most, end) = (self.most(sid), Instant::now() + LEAVES);
        loop {
            {
                let mut l = held(&self.feeds);
                let same = l.iter().filter(|f| f.0.sid == sid && f.0.channel == channel);
                if let Some(h) = same.filter_map(|f| f.0.hear().map(|ear| Listening { ear, feed: f.0.clone() })).next() {
                    return Ok(h);
                }
                let lines = l.iter().filter(|f| f.0.sid == sid && !f.0.is_over()).count() as u32;
                if most.is_none_or(|n| lines < n) {
                    let feed = Arc::new(Feed::new(sid, channel, None, None));
                    let ear = feed.hear().ok_or(Deaf::None)?;
                    self.run(&mut l, feed.clone());
                    return Ok(Listening { ear, feed });
                }
                self.past_waits(&l, sid);
            }
            // Whoever goes from one channel to the next leaves the last one in this moment.
            if Instant::now() > end || self.over.load(SeqCst) {
                return Err(Deaf::Busy);
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    fn run(self: &Arc<Self>, l: &mut Vec<(Arc<Feed>, JoinHandle<()>)>, f: Arc<Feed>) {
        let (g, me) = (f.clone(), self.clone());
        if let Ok(h) = std::thread::Builder::new().name("record-feed".into()).spawn(move || g.run(&*me)) {
            l.push((f, h));
        }
    }

    /// Writes down what is missing so far, for when Home stops all of a sudden.
    fn remember(&self) {
        let l: Vec<Arc<Tape>> = held(&self.tapes).values().cloned().collect();
        for t in l {
            let is = t.stand();
            let mut s = held(&self.state);
            if let Some(r) = s.recordings.get(&t.id).filter(|r| r.state == State::Now && !r.past && is.began > 0 && (r.holes != is.holes || r.began != is.began)).cloned() {
                s.keep(Recording { holes: is.holes.clone(), missing: (is.missing / 1000) as u32, began: is.began, ..r });
            }
        }
    }

    /// What ran when Home stopped goes on in the same file; what is over by now is finished.
    fn resume(self: &Arc<Self>) {
        let now = self.now();
        let (l, set) = {
            let s = held(&self.state);
            (s.recordings.values().filter(|r| r.state == State::Now).cloned().collect::<Vec<_>>(), s.set.clone())
        };
        for mut r in l {
            let path = PathBuf::from(&r.file);
            let ago = fs::metadata(&path).and_then(|m| m.modified()).ok().and_then(|t| SystemTime::now().duration_since(t).ok()).unwrap_or_default();
            let before = Stand { began: r.began, last: now - ago.as_millis() as i64, missing: r.missing as i64 * 1000, holes: r.holes.clone(), ..Stand::default() };
            r.parts += 1;
            match Tape::open(&r.id, &path, if r.past { i64::MAX } else { r.to }, before) {
                Ok(t) => {
                    let (sid, channel, past) = (r.airing.sid.clone(), r.airing.channel.clone(), r.past.then_some((r.from, r.to)));
                    let over = !r.past && r.to <= now;
                    held(&self.state).keep(r);
                    let t = Arc::new(t);
                    if over {
                        t.close(now);
                        self.over(&t);
                    } else {
                        self.feed(&sid, &channel, past, t);
                    }
                }
                Err(_) => {
                    (r.state, r.words) = (State::Failed, "The folder for recordings can't be written.".into());
                    held(&self.state).keep(r);
                }
            }
        }
        // What is left of others.
        let s = held(&self.state);
        for f in fs::read_dir(self.hidden(&set)).into_iter().flatten().flatten() {
            let n = f.file_name().to_string_lossy().into_owned();
            let ours = s.recordings.values().any(|r| Path::new(&r.file) == f.path() || matches!(r.state, State::Now | State::Packing) && n.strip_prefix(&r.id).is_some_and(|e| e.starts_with('.')));
            if !ours {
                let _ = fs::remove_file(f.path());
            }
        }
        held(&self.after).extend(s.recordings.values().filter(|r| r.state == State::Packing).map(|r| r.id.clone()));
    }

    pub fn changed(&self) {
        self.dirty.store(true, SeqCst);
        self.poke();
        self.home.told(Event::Changed);
    }
}

impl Recorder {
    /// Begins at once with what runs or ran. Drop or [`Recorder::close`] ends it, and the next one goes on with it.
    pub fn open(o: Setup, home: Box<dyn Home>) -> io::Result<Recorder> {
        let dir = o.data.join("record");
        fs::create_dir_all(&dir)?;
        let store = Store::open(&dir.join("recordings.jsonl"))?;
        let mut rules: Vec<Rule> = store.list("rule|").into_iter().map(|x| x.1).collect();
        rules.sort_by_key(|r| (r.order, r.made));
        let state = Kept { rules, recordings: store.list("rec|").into_iter().collect(), wishes: store.list("wish|").into_iter().collect(), set: store.get("set").unwrap_or_default(), store };
        let clock = o.clock.unwrap_or_else(|| Arc::new(|| SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)));
        let all = Arc::new(All {
            home,
            dir,
            data: o.data,
            clock,
            ffmpeg: Found(Mutex::new((o.tools, Instant::now()))),
            free: o.free.unwrap_or_else(|| Box::new(free)),
            state: Mutex::new(state),
            sources: Mutex::default(),
            feeds: Mutex::default(),
            tapes: Mutex::default(),
            shown: Mutex::new(Shown { old: true, ..Shown::default() }),
            plan: Mutex::default(),
            planning: Mutex::default(),
            after: Mutex::default(),
            again: Mutex::default(),
            dirty: AtomicBool::new(true),
            poked: AtomicBool::new(false),
            guides_now: AtomicBool::new(false),
            tend_now: AtomicBool::new(false),
            room: AtomicBool::new(true),
            over: AtomicBool::new(false),
            cancel: Cancel::new(),
            wake: (Mutex::new(0), Condvar::new()),
        });
        all.look_at_services();
        all.resume();
        let mut threads = vec![];
        let (a, b, c, tick) = (all.clone(), all.clone(), all.clone(), o.tick);
        threads.push(std::thread::Builder::new().name("record".into()).spawn(move || a.watch(tick))?);
        threads.push(std::thread::Builder::new().name("record-guide".into()).spawn(move || b.tend())?);
        threads.push(std::thread::Builder::new().name("record-after".into()).spawn(move || c.finish())?);
        Ok(Recorder { all, threads: Mutex::new(threads) })
    }

    /// The services, somebody's limits, or what the home says of channels are others now.
    pub fn services_changed(&self) {
        self.all.poked.store(true, SeqCst);
        self.all.poke();
    }
    /// Fetches the channels and guides now.
    pub fn look(&self) {
        self.all.guides_now.store(true, SeqCst);
    }
    /// How many screens of this service recordings use now, for whoever wants to watch.
    pub fn busy(&self, sid: &str) -> u32 {
        self.all.lines(sid)
    }
    /// Whether the service has this channel. Its list is fetched when it is not here yet: only then it is known for whom a channel is.
    pub fn knows(&self, sid: &str, channel: &str) -> bool {
        self.all.source(sid).is_some_and(|s| {
            if s.channel(channel).is_none() {
                let _ = s.load(if s.known() { Duration::from_secs(60) } else { Duration::ZERO }, &self.all.cancel);
            }
            s.channel(channel).is_some()
        })
    }
    /// A channel as it is sent now, for somebody who watches. It goes on until the answer is dropped.
    pub fn listen(&self, sid: &str, channel: &str) -> Result<Listening, Deaf> {
        self.all.listen(sid, channel)
    }
    /// Whether this person may have what was recorded there, by the category its channel has now.
    pub fn may_see(&self, who: &str, a: &Airing) -> bool {
        self.all.may_see(who, a)
    }
    /// The file of a recording, also while it grows, for `/media` and for playing.
    pub fn file(&self, id: &str) -> Option<PathBuf> {
        held(&self.all.state).recordings.get(id).map(|r| r.file.clone()).filter(|f| !f.is_empty()).map(PathBuf::from)
    }
    /// All recordings with what is known of them, for the marks of the library.
    pub fn recordings(&self) -> Vec<Recording> {
        held(&self.all.state).recordings.values().filter(|r| r.state != State::Gone).cloned().collect()
    }
    pub fn planned(&self) -> Vec<Planned> {
        held(&self.all.plan).clone()
    }
    /// Where recordings go now, to make it a folder of the library.
    pub fn folder(&self) -> PathBuf {
        self.all.folder(&self.all.set())
    }

    pub fn close(&self) {
        self.all.over.store(true, SeqCst);
        self.all.cancel.cancel();
        self.all.poke();
        for (f, h) in held(&self.all.feeds).drain(..) {
            f.stop();
            let _ = h.join();
        }
        for h in held(&self.threads).drain(..) {
            let _ = h.join();
        }
        // One that began in this very moment.
        for (f, h) in held(&self.all.feeds).drain(..) {
            f.stop();
            let _ = h.join();
        }
    }
}
impl Drop for Recorder {
    fn drop(&mut self) {
        self.close();
    }
}

/// Of the nearest folder that is there.
fn free(p: &Path) -> Option<u64> {
    p.ancestors().find(|p| p.exists()).and_then(|p| fs4::available_space(p).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_ffmpeg_that_comes_later() {
        let nowhere = Path::new("/nowhere");
        assert_eq!(find_tools(nowhere).is_some(), Found(Mutex::new((None, Instant::now().checked_sub(AGAIN * 2).unwrap()))).get(nowhere).is_some());
        // Not at every question.
        assert!(Found(Mutex::new((None, Instant::now()))).get(nowhere).is_none());
    }
}
