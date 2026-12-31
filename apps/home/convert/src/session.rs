//! One film for one device, in pieces. The list of all pieces is there from the begin; ffmpeg makes them from wherever somebody looks, and waits when it is far ahead, as nobody takes what it writes.

use crate::converter::Converter;
use crate::cut::{Bounds, CLOCK, Cutter, Made, Shared};
use crate::job::{self, Job, seconds};
use crate::tools::{complaints, said};
use crate::way::{Chip, NOTHING, Way};
use crate::*;
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::process::{Child, Stdio};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, Weak};
use std::time::{Duration, Instant};

/// So much is made before somebody asks for it, and so much is kept behind them.
const AHEAD: i64 = 60 * CLOCK;
const BEHIND: i64 = 45 * CLOCK;
const MOST_BYTES: u64 = 400 << 20;
/// A piece that comes within this time is waited for; for a later one ffmpeg begins there.
const REACH: i64 = 12 * CLOCK;

pub struct Session {
    pub(crate) key: String,
    /// The key of the one that has this one as a smaller size, or its own.
    pub(crate) main: String,
    pub(crate) source: PathBuf,
    pub(crate) inside: Inside,
    pub(crate) plan: Plan,
    /// It differs when pieces of the film as it is were not possible.
    pub(crate) asked_for: Plan,
    ways: OnceLock<Vec<Way>>,
    owner: Weak<Converter>,
    folder: PathBuf,
    bounds: Bounds,
    step: i64,
    shared: Shared,
    from: u32,
    state: Mutex<State>,
    bell: Condvar,
    smaller: Vec<Plan>,
    sizes: Mutex<Vec<Option<Arc<Session>>>>,
    lines: Mutex<Option<Arc<Vec<Line>>>>,
}

#[derive(Default)]
struct State {
    /// Has pieces on the disk or somebody at work.
    awake: bool,
    run: Option<Run>,
    runs: u64,
    head: Option<Vec<u8>>,
    /// The pieces that are there, and their size.
    done: BTreeMap<u32, u64>,
    asked: u32,
    touched: Option<Instant>,
    /// Which way through the computer works.
    way: usize,
    failed: Option<(Instant, String)>,
    gone: bool,
}

struct Run {
    id: u64,
    next: u32,
    child: Option<Arc<Mutex<Child>>>,
    began: Instant,
    /// How long it waited for somebody to look.
    waited: Duration,
    /// When it last gave something.
    moved: Instant,
    /// Since when it waits.
    waits: Option<Instant>,
    first: i64,
    over: bool,
    words: String,
}
impl Drop for Run {
    fn drop(&mut self) {
        if let Some(c) = &self.child {
            end(c);
        }
    }
}

/// Ends it and takes it off the list of the system. Only a disk that does not answer can hold it up, and then nobody waits for that.
fn end(c: &Arc<Mutex<Child>>) {
    let over = |c: &Mutex<Child>| !matches!(c.lock().unwrap_or_else(|e| e.into_inner()).try_wait(), Ok(None));
    if over(c) {
        return;
    }
    let _ = c.lock().unwrap_or_else(|e| e.into_inner()).kill();
    for _ in 0..60 {
        if over(c) {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let c = c.clone();
    std::thread::spawn(move || {
        while !over(&c) {
            std::thread::sleep(Duration::from_secs(1));
        }
    });
}

impl Run {
    fn speed(&self, b: &Bounds) -> f32 {
        let now = self.waits.map_or(Duration::ZERO, |w| w.elapsed());
        let at = self.began.elapsed().saturating_sub(self.waited + now).as_secs_f32();
        let made = (b.start(self.next).min(b.start(b.count())) - self.first) as f32 / CLOCK as f32;
        if at > 0.2 { made / at } else { 0. }
    }
}

pub(crate) struct Line {
    from: i64,
    to: i64,
    text: String,
}

impl Session {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(owner: &Arc<Converter>, key: String, source: PathBuf, inside: Inside, plan: Plan, folder: PathBuf, bounds: Bounds, step: i64, from: u64) -> Session {
        let smaller = plan::smaller(&plan);
        let from = bounds.at(from.min(1 << 40) as i64 * CLOCK / 1000);
        let sizes = Mutex::new(vec![None; smaller.len()]);
        let state = Mutex::new(State { touched: Some(Instant::now()), asked: from, ..State::default() });
        Session {
            main: key.clone(),
            key,
            source,
            inside,
            asked_for: plan.clone(),
            plan,
            ways: OnceLock::new(),
            owner: Arc::downgrade(owner),
            folder,
            bounds,
            step,
            shared: Shared::default(),
            from,
            state,
            bell: Condvar::new(),
            smaller,
            sizes,
            lines: Mutex::default(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn plan(&self) -> &Plan {
        &self.plan
    }

    // ---- the lists

    /// The list of sizes. Its lines lead to `main.m3u8`, `1/main.m3u8`, `2/main.m3u8`, and with subtitles to `words.m3u8`, beside itself.
    pub fn master(&self) -> String {
        self.master_with("")
    }
    /// `after` is put behind every address, such as "?token=...".
    pub fn master_with(&self, after: &str) -> String {
        let mut o = "#EXTM3U\n#EXT-X-VERSION:7\n#EXT-X-INDEPENDENT-SEGMENTS\n".to_string();
        let words = matches!(self.plan.subtitles, SubDo::Beside(..));
        if words {
            o += &format!("#EXT-X-MEDIA:TYPE=SUBTITLES,GROUP-ID=\"words\",NAME=\"1\",DEFAULT=YES,AUTOSELECT=YES,URI=\"words.m3u8{after}\"\n");
        }
        for (n, p) in std::iter::once(&self.plan).chain(&self.smaller).enumerate() {
            let bits = p.bits.max(64_000);
            o += &format!("#EXT-X-STREAM-INF:BANDWIDTH={},AVERAGE-BANDWIDTH={bits}", bits * 5 / 4);
            let source = self.inside.picture();
            let size = match &p.video {
                VideoDo::None => None,
                VideoDo::Copy => source.map(|s| (s.wide, s.high, s.fps)),
                VideoDo::To(v) => Some((v.wide, v.high, if v.fps > 0. { v.fps } else { source.map_or(0., |s| s.fps) })),
            };
            if let Some((w, h, fps)) = size {
                o += &format!(",RESOLUTION={w}x{h}");
                if fps > 0. {
                    o += &format!(",FRAME-RATE={fps:.3}");
                }
            }
            if let Some(c) = codecs(p, &self.inside) {
                o += &format!(",CODECS=\"{c}\"");
            }
            let hdr = match &p.video {
                VideoDo::Copy => true,
                VideoDo::To(v) => v.ten,
                VideoDo::None => false,
            };
            match source.map(|s| s.range) {
                Some(Range::Hlg) if hdr => o += ",VIDEO-RANGE=HLG",
                Some(Range::Hdr10 | Range::Plus | Range::Dolby) if hdr => o += ",VIDEO-RANGE=PQ",
                _ => {}
            }
            if words {
                o += ",SUBTITLES=\"words\"";
            }
            let way = if n > 0 { format!("{n}/") } else { String::new() };
            o += &format!("\n{way}main.m3u8{after}\n");
        }
        o
    }

    /// All pieces: `init.mp4`, then `0.m4s`, `1.m4s`, ... or `0.ts`, ...
    pub fn playlist(&self) -> String {
        self.playlist_with("")
    }
    pub fn playlist_with(&self, after: &str) -> String {
        let mut o = self.top(7);
        if self.plan.kind == Kind::Fmp4 {
            o += &format!("#EXT-X-MAP:URI=\"init.mp4{after}\"\n");
        }
        self.list(o, if self.plan.kind == Kind::Ts { "ts" } else { "m4s" }, after)
    }
    fn top(&self, version: u8) -> String {
        format!(
            "#EXTM3U\n#EXT-X-VERSION:{version}\n#EXT-X-TARGETDURATION:{}\n#EXT-X-MEDIA-SEQUENCE:0\n#EXT-X-PLAYLIST-TYPE:VOD\n#EXT-X-INDEPENDENT-SEGMENTS\n",
            (self.bounds.longest() + CLOCK - 1) / CLOCK
        )
    }
    fn list(&self, mut o: String, kind: &str, after: &str) -> String {
        for n in 0..self.bounds.count() {
            o += &format!("#EXTINF:{},\n{n}.{kind}{after}\n", seconds(self.bounds.long(n)));
        }
        o + "#EXT-X-ENDLIST\n"
    }
    /// The list of the subtitles: `0.vtt`, `1.vtt`, ...
    pub fn words_list(&self, after: &str) -> String {
        self.list(self.top(4), "vtt", after)
    }

    /// Number 0 is this one, 1 and 2 are smaller, and begin when they are asked for.
    pub fn size(self: &Arc<Self>, n: usize) -> Option<Arc<Session>> {
        if n == 0 {
            return Some(self.clone());
        }
        let plan = self.smaller.get(n - 1)?;
        let mut l = self.sizes.lock().unwrap_or_else(|e| e.into_inner());
        if l[n - 1].is_none() {
            let owner = self.owner.upgrade()?;
            let mut s =
                Session::new(&owner, format!("{}/{n}", self.key), self.source.clone(), self.inside.clone(), plan.clone(), self.folder.with_extension(n.to_string()), self.bounds.clone(), self.step, 0);
            s.smaller.clear();
            s.main.clone_from(&self.key);
            s.from = self.lock().asked;
            s.lock().asked = s.from;
            l[n - 1] = Some(Arc::new(s));
        }
        l[n - 1].clone()
    }
    pub(crate) fn family(self: &Arc<Self>) -> Vec<Arc<Session>> {
        std::iter::once(self.clone()).chain(self.sizes.lock().unwrap_or_else(|e| e.into_inner()).iter().flatten().cloned()).collect()
    }

    // ---- the pieces

    /// Somebody is still there, also when they pause.
    pub fn touch(&self) {
        // Of several sizes the one that was asked for last is the one that is watched.
        let l = self.sizes.lock().unwrap_or_else(|e| e.into_inner());
        let mut newest: &Session = self;
        for s in l.iter().flatten() {
            if s.lock().touched > newest.touched() {
                newest = s;
            }
        }
        newest.lock().touched = Some(Instant::now());
    }
    pub(crate) fn touched(&self) -> Option<Instant> {
        self.lock().touched
    }
    /// How long nobody asked for anything.
    pub(crate) fn idle(&self) -> Duration {
        self.touched().map_or(Duration::MAX, |t| t.elapsed())
    }
    /// The one that read it is gone. Another may come at once, as players do that jump; otherwise it gives way to the next film.
    pub fn left(&self) {
        let mut s = self.lock();
        s.touched = s.touched.map(|t| t.checked_sub(converter::NOBODY * 3 / 4).unwrap_or(t));
    }
    pub(crate) fn awake(&self) -> bool {
        self.lock().awake
    }
    /// Whether ffmpeg has something to do here, or waits for somebody to look.
    pub(crate) fn works(&self) -> bool {
        self.lock().run.as_ref().is_some_and(|r| !r.over)
    }

    /// The pieces from this place on, in milliseconds, to the end.
    pub fn from(&self, ms: u64) -> std::ops::Range<u32> {
        self.bounds.at((ms.min(1 << 40) as i64) * CLOCK / 1000)..self.bounds.count()
    }

    /// Where piece `n` lies. Waits until it is made.
    pub fn piece(self: &Arc<Self>, n: u32) -> Result<PathBuf, String> {
        if n >= self.bounds.count() {
            return Err("The film is over before that.".into());
        }
        {
            let mut s = self.lock();
            s.asked = n;
            s.touched = Some(Instant::now());
        }
        self.bell.notify_all();
        self.wait(n, |s| s.done.contains_key(&n).then(|| self.at(n)))
    }

    /// `init.mp4`; none for ts, and when nothing can be made.
    pub fn first(self: &Arc<Self>) -> Option<PathBuf> {
        if self.plan.kind == Kind::Ts {
            return None;
        }
        let n = self.lock().asked;
        let b = self.wait(n, |s| s.head.clone()).ok()?;
        let p = self.folder.join("init.mp4");
        // It is the same for as long as this session lives, however often its folder is emptied.
        if !p.is_file() {
            fs::create_dir_all(&self.folder).ok()?;
            fs::write(&p, b).ok()?;
        }
        Some(p)
    }

    fn at(&self, n: u32) -> PathBuf {
        self.folder.join(format!("{n}.{}", if self.plan.kind == Kind::Ts { "ts" } else { "m4s" }))
    }

    /// Begins at once, so that the first piece is there when it is asked for.
    pub(crate) fn begin(self: &Arc<Self>) -> Result<(), String> {
        let mut s = self.lock();
        if s.run.is_none() && !s.gone { self.start(&mut s, self.from) } else { Ok(()) }
    }

    fn wait<T>(self: &Arc<Self>, n: u32, there: impl Fn(&State) -> Option<T>) -> Result<T, String> {
        let until = Instant::now() + Duration::from_secs(120);
        let mut s = self.lock();
        if let Some(x) = there(&s) {
            return Ok(x);
        }
        if s.gone {
            return Err("This film was ended.".into());
        }
        if !s.run.as_ref().is_some_and(|r| !r.over) {
            // It looks at the others, so none is held meanwhile.
            drop(s);
            self.owner.upgrade().ok_or("Home is ending.")?.room(self, false)?;
            s = self.lock();
        }
        let near = |r: &Run| !r.over && n >= r.next && self.bounds.start(n) - self.bounds.start(r.next) <= REACH;
        if there(&s).is_none() && !s.run.as_ref().is_some_and(near) {
            // What went wrong a moment ago goes wrong again.
            if let Some((at, why)) = &s.failed
                && at.elapsed() < Duration::from_secs(5)
            {
                return Err(why.clone());
            }
            self.start(&mut s, n)?;
        }
        loop {
            s = self.bell.wait_timeout(s, Duration::from_millis(250)).unwrap_or_else(|e| e.into_inner()).0;
            if let Some(x) = there(&s) {
                return Ok(x);
            }
            if s.gone {
                return Err("This film was ended.".into());
            }
            match &s.run {
                None => return Err(s.failed.as_ref().map_or("It was stopped.".into(), |f| f.1.clone())),
                // Somebody jumped to another place meanwhile, and this one is not needed any more.
                Some(r) if !near(r) => return Err("The film is being watched at another place now.".into()),
                // Stuck: it ends here, and the next way is tried.
                Some(r) if r.waits.is_none() && r.moved.elapsed() > self.patience(s.way) => {
                    if let Some(c) = &r.child {
                        end(c);
                    }
                }
                _ => {}
            }
            if Instant::now() > until {
                return Err("It takes too long.".into());
            }
        }
    }

    fn patience(&self, way: usize) -> Duration {
        let last = way + 1 >= self.ways().len();
        Duration::from_secs(if last { 100 } else { 25 })
    }

    fn ways(&self) -> &[Way] {
        self.ways.get_or_init(|| match (&self.plan.video, self.owner.upgrade()) {
            (VideoDo::To(v), Some(o)) => o.ways(&self.inside, v),
            _ => vec![NOTHING],
        })
    }

    /// Ends what runs, and begins at piece `n`.
    fn start(self: &Arc<Self>, s: &mut State, n: u32) -> Result<(), String> {
        fs::create_dir_all(&self.folder).map_err(|e| files::no_room(&e))?;
        s.awake = true;
        s.failed = None;
        s.runs += 1;
        let now = Instant::now();
        s.run = Some(Run { id: s.runs, next: n, child: None, began: now, waited: Duration::ZERO, moved: now, waits: None, first: self.bounds.start(n), over: false, words: String::new() });
        let (me, id) = (self.clone(), s.runs);
        let r = std::thread::Builder::new().name("convert".into()).spawn(move || {
            if let Err(why) = me.drive(id, n) {
                let mut s = me.lock();
                if s.run.as_ref().is_some_and(|r| r.id == id) {
                    s.run = None;
                    s.failed = Some((Instant::now(), why));
                }
                drop(s);
                me.bell.notify_all();
            }
        });
        r.map(|_| ()).map_err(|e| e.to_string())
    }

    /// Goes through the ways until one works, and on from where one broke off.
    fn drive(&self, id: u64, first: u32) -> Result<(), String> {
        let owner = self.owner.upgrade().ok_or("Home is ending.")?;
        let (tools, has) = owner.program().ok_or(converter::NO_FFMPEG)?;
        let set = owner.settings();
        let words = match &self.plan.subtitles {
            SubDo::Burn(sub) => {
                self.with(id, |r| r.waits = Some(Instant::now()));
                let w = job::words_out(&tools, &self.source, &self.inside, sub, &self.folder);
                self.with(id, |r| (r.waits, r.moved, r.began) = (None, Instant::now(), Instant::now()));
                w?
            }
            _ => None,
        };
        let (mut at, mut again) = (first, 0);
        loop {
            let ways = self.ways();
            let number = self.lock().way;
            let Some(way) = ways.get(number).copied() else { return Err("This computer cannot convert this film.".into()) };
            let threads = owner.threads();
            let j = Job { tools: &tools, has: &has, set: &set, source: &self.source, inside: &self.inside, plan: &self.plan, way, threads, hurry: owner.hurry(), words, folder: &self.folder };
            let mut c = j.pieces(&self.bounds, at, self.step);
            let mut child = c.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| format!("ffmpeg does not start: {e}."))?;
            let (out, err) = (child.stdout.take().ok_or("ffmpeg does not start.")?, child.stderr.take().ok_or("ffmpeg does not start.")?);
            let err = complaints(err);
            let child = Arc::new(Mutex::new(child));
            if self.with(id, |r| (r.child, r.moved, r.words) = (Some(child.clone()), Instant::now(), way.words())).is_none() {
                end(&child);
                return Ok(());
            }
            let copied = matches!(self.plan.video, VideoDo::Copy);
            let mut cutter = Cutter::new(&self.bounds, &self.shared, self.plan.kind, copied, at);
            let from = at;
            let r = cutter.run(
                Noted { r: out, s: self, id },
                &mut |m| match m {
                    Made::Head(b) => {
                        self.lock().head.get_or_insert(b);
                        self.bell.notify_all();
                        Ok(())
                    }
                    Made::Piece(n, b) => {
                        self.put(id, n, &b)?;
                        at = n + 1;
                        self.hold(id, way, &owner)
                    }
                },
                &mut || {
                    let ok = loop {
                        match child.lock().unwrap_or_else(|e| e.into_inner()).try_wait() {
                            Ok(Some(c)) => break c.success(),
                            Ok(None) => {}
                            Err(_) => break false,
                        }
                        std::thread::sleep(Duration::from_millis(5));
                    };
                    if ok { Ok(()) } else { Err(said(&err.recv_timeout(Duration::from_secs(2)).unwrap_or_default())) }
                },
            );
            end(&child);
            let why = match r {
                Ok(()) => {
                    self.with(id, |r| r.over = true);
                    self.bell.notify_all();
                    return Ok(());
                }
                Err(e) => e,
            };
            // Somebody else runs meanwhile, or nobody any more.
            if self.with(id, |_| ()).is_none() {
                return Ok(());
            }
            if why == FULL {
                return Err("There is no room left on the disk.".into());
            }
            if why == HURRY {
                continue;
            }
            // It worked for a while: once more from there. Nothing at all came: the next way.
            if at > from {
                again = 0;
                continue;
            }
            again += 1;
            if at > first && again < 2 {
                continue;
            }
            again = 0;
            owner.is_bad(way, &self.inside);
            if number + 1 >= ways.len() {
                return Err(plain(&why, way));
            }
            self.lock().way = number + 1;
        }
    }

    /// Changes the run with this number; none when it is not the one at work any more.
    fn with<T>(&self, id: u64, f: impl FnOnce(&mut Run) -> T) -> Option<T> {
        self.lock().run.as_mut().filter(|r| r.id == id).map(f)
    }

    fn put(&self, id: u64, n: u32, b: &[u8]) -> Result<(), String> {
        let to = self.at(n);
        let half = self.folder.join(format!("{n}.{id}.part"));
        if self.with(id, |_| ()).is_none() {
            return Err("Stopped.".into());
        }
        let r = fs::write(&half, b).and_then(|_| fs::rename(&half, &to));
        if let Err(e) = r {
            let _ = fs::remove_file(half);
            return Err(if e.kind() == std::io::ErrorKind::StorageFull { FULL.into() } else { files::no_room(&e) });
        }
        let mut s = self.lock();
        if !s.run.as_ref().is_some_and(|r| r.id == id) {
            return Err("Stopped.".into());
        }
        s.done.insert(n, b.len() as u64);
        if let Some(r) = &mut s.run {
            r.next = n + 1;
            r.moved = Instant::now();
        }
        self.tidy(&mut s);
        drop(s);
        self.bell.notify_all();
        Ok(())
    }

    /// Throws away what was seen, and what lies far ahead of where somebody jumped back from.
    fn tidy(&self, s: &mut State) {
        let here = self.bounds.start(s.asked);
        let gone: Vec<u32> = s.done.keys().copied().filter(|n| self.bounds.start(*n + 1) < here - BEHIND || self.bounds.start(*n) > here + 5 * AHEAD).collect();
        for n in gone {
            s.done.remove(&n);
            let _ = fs::remove_file(self.at(n));
        }
    }

    /// Waits while it is far enough ahead. ffmpeg waits then, too, as its output is full.
    fn hold(&self, id: u64, way: Way, owner: &Converter) -> Result<(), String> {
        let soft = way.chip == Chip::Software && matches!(self.plan.video, VideoDo::To(_));
        let mut s = self.lock();
        let since = Instant::now();
        loop {
            let asked = s.asked;
            let bytes: u64 = s.done.range(asked..).map(|x| x.1).sum();
            let Some(r) = s.run.as_mut().filter(|r| r.id == id) else { return Err("Stopped.".into()) };
            // Too slow to watch: from here on with less care.
            if soft && since.elapsed() < Duration::from_millis(100) && r.began.elapsed().saturating_sub(r.waited) > Duration::from_secs(8) && r.speed(&self.bounds) < 1.15 && owner.faster() {
                (r.began, r.waited, r.first) = (Instant::now(), Duration::ZERO, self.bounds.start(r.next));
                return Err(HURRY.into());
            }
            let far = self.bounds.start(r.next.min(self.bounds.count())) - self.bounds.start(asked);
            if r.next <= asked + 2 || (far < AHEAD && bytes < MOST_BYTES) {
                r.waits = None;
                r.waited += since.elapsed();
                r.moved = Instant::now();
                return Ok(());
            }
            r.waits.get_or_insert(since);
            s = self.bell.wait_timeout(s, Duration::from_secs(1)).unwrap_or_else(|e| e.into_inner()).0;
        }
    }

    /// Ends ffmpeg and empties the folder. It wakes up when somebody asks for a piece again.
    pub(crate) fn sleep(&self) {
        let mut s = self.lock();
        s.run = None;
        s.done.clear();
        s.awake = false;
        drop(s);
        self.bell.notify_all();
        let _ = fs::remove_dir_all(&self.folder);
    }
    pub(crate) fn close(self: &Arc<Self>) {
        for s in self.family() {
            s.lock().gone = true;
            s.sleep();
        }
    }

    pub(crate) fn going(&self) -> Option<Going> {
        let s = self.lock();
        if !s.awake {
            return None;
        }
        let whole = self.bounds.start(self.bounds.count()).max(1);
        let mut g = Going {
            key: self.key.clone(),
            speed: 0.,
            fps: 0.,
            percent: (self.bounds.start(s.asked) as f32 / whole as f32 * 100.).min(100.),
            hardware: String::new(),
            plan: self.plan.clone(),
            words: None,
        };
        if let Some(r) = &s.run {
            g.speed = r.speed(&self.bounds);
            g.fps = g.speed * self.inside.picture().map_or(0., |p| p.fps);
            g.hardware = r.words.clone();
            let slow = r.began.elapsed() > Duration::from_secs(15) && !r.over && g.speed > 0. && g.speed < 1.;
            if slow && matches!(self.plan.video, VideoDo::To(_)) {
                g.words = Some("This computer is too slow to convert this film while it plays. A smaller size helps, or a device that plays the film as it is.".into());
            }
        }
        g.words = g.words.or_else(|| s.failed.as_ref().map(|f| f.1.clone()));
        Some(g)
    }

    // ---- words as a list of their own

    /// The subtitles of piece `n` as WebVTT. The first one waits until they are read out of the film.
    pub fn words(&self, n: u32) -> Result<String, String> {
        let SubDo::Beside(sub, _) = &self.plan.subtitles else { return Err("There are no subtitles.".into()) };
        let mut l = self.lines.lock().unwrap_or_else(|e| e.into_inner());
        if l.is_none() {
            let owner = self.owner.upgrade().ok_or("Home is ending.")?;
            let (tools, _) = owner.program().ok_or(converter::NO_FFMPEG)?;
            let own = self.folder.with_extension("words");
            fs::create_dir_all(&own).map_err(|e| files::no_room(&e))?;
            let r = job::vtt(&tools, &self.source, sub, &own).and_then(|p| fs::read_to_string(p).map_err(|e| e.to_string()));
            let _ = fs::remove_dir_all(&own);
            *l = Some(Arc::new(lines(&r?)));
        }
        let all = l.clone().unwrap_or_default();
        drop(l);
        let (from, to) = (self.bounds.start(n), self.bounds.start(n.saturating_add(1)));
        // Where the clock of the pieces begins.
        let front = cut::front(self.plan.kind, matches!(self.plan.video, VideoDo::Copy));
        let mut o = format!("WEBVTT\nX-TIMESTAMP-MAP=MPEGTS:{front},LOCAL:00:00:00.000\n\n");
        for x in all.iter().filter(|x| x.from < to && x.to > from) {
            o += &format!("{} --> {}\n{}\n\n", clock(x.from), clock(x.to), x.text);
        }
        Ok(o)
    }
}

const FULL: &str = "full";
const HURRY: &str = "hurry";

/// Notes that something comes.
struct Noted<'a, R> {
    r: R,
    s: &'a Session,
    id: u64,
}
impl<R: std::io::Read> std::io::Read for Noted<'_, R> {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        let n = self.r.read(b)?;
        self.s.with(self.id, |r| r.moved = Instant::now());
        Ok(n)
    }
}

/// What ffmpeg says, for people.
fn plain(why: &str, way: Way) -> String {
    let w = why.to_lowercase();
    if w.contains("no space left") {
        "There is no room left on the disk.".into()
    } else if w.contains("no such file") || w.contains("permission denied") && way.chip == Chip::Software {
        "Home cannot read the film any more.".into()
    } else if w.contains("invalid data") || w.contains("moov atom") {
        "The file is broken at this place.".into()
    } else {
        format!("The film cannot be converted: {}", why.trim_end_matches('.')) + "."
    }
}

fn clock(t: i64) -> String {
    let ms = t / 90;
    format!("{:02}:{:02}:{:02}.{:03}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000)
}
fn lines(s: &str) -> Vec<Line> {
    let time = |x: &str| x.split_whitespace().next().and_then(|x| x.split(':').try_fold(0., |a, x| x.parse::<f64>().ok().map(|x| a * 60. + x))).map(|x| (x * CLOCK as f64).round() as i64);
    let mut l: Vec<Line> = vec![];
    for block in s.replace("\r\n", "\n").split("\n\n") {
        let Some((head, text)) = block.split_once(" --> ") else { continue };
        let Some((to, text)) = text.split_once('\n') else { continue };
        if let (Some(from), Some(to)) = (time(head.lines().last().unwrap_or("")), time(to)) {
            l.push(Line { from, to, text: text.trim_end().into() });
        }
    }
    l
}

/// The names that lists have for what is in the pieces, when all of it has one.
fn codecs(p: &Plan, i: &Inside) -> Option<String> {
    let mut l = vec![];
    let h264 = |profile: u8, level: i32| format!("avc1.{profile:02X}00{level:02X}");
    match (&p.video, i.picture()) {
        (VideoDo::None, _) => {}
        (VideoDo::To(v), _) => {
            let level = match v.wide.max(v.high) {
                0..=1280 => 31,
                1281..=2048 => 42,
                _ => 51,
            };
            l.push(if v.codec == "hevc" { format!("hvc1.{}.L{}.B0", if v.ten { "2.4" } else { "1.6" }, level * 3) } else { h264(0x64, level) });
        }
        (VideoDo::Copy, Some(s)) => l.push(match s.codec.as_str() {
            "h264" if s.level > 0 => h264(
                match s.profile.as_str() {
                    "Main" => 0x4d,
                    "Baseline" | "Constrained Baseline" => 0x42,
                    "High 10" => 0x6e,
                    _ => 0x64,
                },
                s.level,
            ),
            "hevc" if s.level > 0 => format!("hvc1.{}.L{}.B0", if s.bits > 8 { "2.4" } else { "1.6" }, s.level),
            _ => return None,
        }),
        _ => return None,
    }
    let sound = match &p.sound {
        SoundDo::None => None,
        SoundDo::Copy { index } => Some(i.streams.iter().find(|s| s.index == *index)?.codec.as_str()),
        SoundDo::To { codec, .. } => Some(codec.as_str()),
    };
    l.extend(match sound {
        None => None,
        Some("aac") => Some("mp4a.40.2".to_string()),
        Some("ac3") => Some("ac-3".into()),
        Some("eac3") => Some("ec-3".into()),
        Some("mp3") => Some("mp4a.40.34".into()),
        Some("flac") => Some("fLaC".into()),
        Some("opus") => Some("Opus".into()),
        _ => return None,
    });
    (!l.is_empty()).then(|| l.join(","))
}
