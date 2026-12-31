//! Asking a place outside without being a burden to it: one question at a time, not too many in a while, and a rest when it is busy or down.

use lectusplay_core::{Cancel, ProblemKind, fetch_all};
use std::cell::Cell;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// Where to complain, as Wikimedia would like it: a page or an address, never one of the owner without their word. While it is empty Wikimedia answers
/// about 10 questions a minute, otherwise 200 (<https://www.mediawiki.org/wiki/Wikimedia_APIs/Rate_limits>).
const CONTACT: &str = "";
const AGENT: &str = concat!("LectusPlay/", env!("CARGO_PKG_VERSION"), " (home server)");
/// Longer than this nobody waits; the place is left alone meanwhile.
const PATIENCE: u32 = 30;
/// What works in the background can wait longer.
const LONG: u32 = 180;

/// Who asks. It goes with the thread.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lane {
    /// Somebody waits for the answer: before all others.
    #[default]
    Waiting,
    /// Never waits for a slow place: that is an error at once.
    Quick,
    /// In the background.
    Behind,
    /// Fetches what somebody looks at: before the background too, but it stays in line while the place rests.
    Looking,
}
/// Why a picture did not come.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Miss {
    /// It never will: there is none, it is too large or no picture.
    Gone,
    /// It was asked for, and the place did not give it.
    Refused,
    /// Nobody asked: the place rests. That says nothing about the picture.
    Rests,
}
thread_local!(static LANE: Cell<Lane> = const { Cell::new(Lane::Waiting) });
pub fn set_lane(l: Lane) {
    LANE.set(l);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Tmdb,
    Maze,
    /// Wikidata, Commons and every Wikipedia: they count together, and with their pictures.
    Wiki,
    /// Wikidata's query service. It counts with the others, but may be down alone.
    Query,
    TmdbPictures,
    MazePictures,
    WikiPictures,
}

impl Place {
    fn name(self) -> &'static str {
        match self {
            Place::Tmdb | Place::TmdbPictures => "TMDB",
            Place::Maze | Place::MazePictures => "TVmaze",
            Place::Wiki | Place::WikiPictures | Place::Query => "Wikipedia",
        }
    }
    fn is_pictures(self) -> bool {
        matches!(self, Place::TmdbPictures | Place::MazePictures | Place::WikiPictures)
    }
    pub fn is_wiki(self) -> bool {
        matches!(self, Place::Wiki | Place::Query | Place::WikiPictures)
    }
    fn gate(self) -> usize {
        if self.is_wiki() { Place::Wiki as usize } else { self as usize }
    }
    /// So many questions in so many tenths of a second.
    fn pace(self) -> (usize, u32) {
        match self {
            // Its rule: 20 in 10 seconds.
            Place::Maze => (18, 100),
            Place::Wiki | Place::Query | Place::WikiPictures => {
                if is_slow() {
                    (10, 610)
                } else {
                    (10, 36)
                }
            }
            Place::Tmdb | Place::TmdbPictures => (30, 10),
            Place::MazePictures => (10, 10),
        }
    }
}
/// Whether Wikimedia answers only a few questions a minute.
pub fn is_slow() -> bool {
    CONTACT.is_empty()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fail {
    /// It answered: there is no such thing.
    Gone,
    /// The key is not good.
    Key,
    /// It is busy or down.
    Down(Place),
    /// It was a moment ago, so nobody asked.
    Rests(Place),
    Large,
    Stopped,
}
/// The code, the headers and what came.
type Answer = (u16, Vec<(String, String)>, Vec<u8>);
pub type Got<T> = Result<T, Fail>;

impl std::fmt::Display for Fail {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Fail::Gone => f.write_str("Nothing is known about this."),
            Fail::Key => f.write_str("TMDB does not know this key. Copy the API key again."),
            Fail::Down(p) | Fail::Rests(p) => write!(f, "{} does not answer at the moment. Try again later.", p.name()),
            Fail::Large => f.write_str("That is too large."),
            Fail::Stopped => f.write_str("Stopped."),
        }
    }
}

#[derive(Default)]
struct Gate {
    asked: VecDeque<Instant>,
    /// Somebody asks just now.
    busy: bool,
    /// How many people wait, and how many of them went before the background since its last turn.
    waiting: usize,
    before: u32,
    /// Nobody asks before this: anybody, or only the query service.
    rest: [Option<Instant>; 2],
    /// Questions without an answer, one after the other.
    fails: [u32; 2],
    /// Good answers so far.
    good: u64,
}

pub struct Asker {
    stop: Cancel,
    gates: [(Mutex<Gate>, Condvar); 7],
    second: Duration,
    /// Questions to Wikimedia, and how often it said that it is too much.
    pub asked: AtomicU32,
    pub refused: AtomicU32,
}

/// Leaves when it goes, whatever happened.
struct Turn<'a>(&'a (Mutex<Gate>, Condvar));
impl Drop for Turn<'_> {
    fn drop(&mut self) {
        lock(&self.0.0).busy = false;
        self.0.1.notify_all();
    }
}
struct Waits<'a>(&'a (Mutex<Gate>, Condvar));
impl Drop for Waits<'_> {
    fn drop(&mut self) {
        lock(&self.0.0).waiting -= 1;
    }
}
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Asker {
    /// Against a stand-in time goes a hundred times faster.
    pub fn new(test: bool) -> Asker {
        Asker { stop: Cancel::new(), gates: Default::default(), second: Duration::from_millis(if test { 10 } else { 1000 }), asked: AtomicU32::new(0), refused: AtomicU32::new(0) }
    }
    pub fn stop(&self) {
        self.stop.cancel();
    }

    /// Waits for so many seconds, for a place that says in its own way that it is busy.
    pub fn pause(&self, seconds: u32) -> Got<()> {
        let end = Instant::now() + self.second * seconds;
        while !self.stop.is_cancelled() {
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(());
            }
            std::thread::sleep(left.min(Duration::from_millis(100)));
        }
        Err(Fail::Stopped)
    }

    pub fn ask(&self, place: Place, url: &str, headers: &[(&str, &str)], most: u64) -> Got<Vec<u8>> {
        match self.go(place, url, headers, most)? {
            (200..=299, _, b) => Ok(b),
            _ => Err(Fail::Gone),
        }
    }
    pub fn picture(&self, place: Place, url: &str, most: u64) -> Result<Vec<u8>, Miss> {
        let (code, _, b) = self.go(place, url, &[], most).map_err(|f| match f {
            Fail::Rests(_) | Fail::Stopped => Miss::Rests,
            Fail::Down(_) => Miss::Refused,
            _ => Miss::Gone,
        })?;
        if (200..=299).contains(&code) { Ok(b) } else { Err(Miss::Gone) }
    }
    /// Where a redirect leads, without going there.
    pub fn leads(&self, place: Place, url: &str) -> Got<String> {
        self.go(place, url, &[], 1 << 16)?.1.into_iter().find(|h| h.0 == "location").map(|h| h.1).ok_or(Fail::Gone)
    }
    /// How many good answers this place gave so far.
    pub fn answered(&self, place: Place) -> u64 {
        lock(&self.gates[place.gate()].0).good
    }

    /// Waits until this one may ask.
    fn turn(&self, place: Place) -> Got<Turn<'_>> {
        let (gate, lane) = (&self.gates[place.gate()], LANE.get());
        if lane == Lane::Quick && place.is_wiki() {
            return Err(Fail::Down(place));
        }
        let behind = lane == Lane::Behind;
        let _waits = (!behind).then(|| {
            lock(&gate.0).waiting += 1;
            Waits(gate)
        });
        let (many, tenths) = place.pace();
        // One is left for people.
        let many = if behind && place.is_wiki() { many - 1 } else { many };
        let patience = self.second * if matches!(lane, Lane::Behind | Lane::Looking) { LONG } else { PATIENCE };
        let mut g = lock(&gate.0);
        loop {
            if self.stop.is_cancelled() {
                return Err(Fail::Stopped);
            }
            let now = Instant::now();
            let rest = [g.rest[0], g.rest[1].filter(|_| place == Place::Query)].into_iter().flatten().max().map_or(Duration::ZERO, |t| t.saturating_duration_since(now));
            if rest > patience {
                return Err(Fail::Rests(place));
            }
            let window = self.second * tenths / 10;
            while g.asked.front().is_some_and(|t| now.duration_since(*t) >= window) {
                g.asked.pop_front();
            }
            let full = if g.asked.len() < many { Duration::ZERO } else { g.asked.get(g.asked.len() - many).map_or(Duration::ZERO, |t| (*t + window).saturating_duration_since(now)) };
            // People first, but not only people: a wall of posters would hold up all titles.
            let yields = behind && g.waiting > 0 && g.before < 2;
            let wait = rest.max(full);
            if wait.is_zero() && !g.busy && !yields {
                g.before = if behind { 0 } else { g.before + 1 };
                g.busy = true;
                g.asked.push_back(now);
                return Ok(Turn(gate));
            }
            let wait = if wait.is_zero() { Duration::from_millis(50) } else { wait.min(Duration::from_millis(100)) };
            g = gate.1.wait_timeout(g, wait).unwrap_or_else(|e| e.into_inner()).0;
        }
    }

    fn go(&self, place: Place, url: &str, headers: &[(&str, &str)], most: u64) -> Got<Answer> {
        let gate = &self.gates[place.gate()].0;
        let own = (place == Place::Query) as usize;
        let agent = if CONTACT.is_empty() { AGENT.to_string() } else { AGENT.replace("home server", CONTACT) };
        // A picture may be the only one that is refused: whoever wants it takes another one then.
        for again in 0..if place.is_pictures() { 1 } else { 3 } {
            let turn = self.turn(place)?;
            // One more byte than allowed, to see that there is more.
            let got = fetch_all(url, &agent, "GET", headers, "", 30, most.saturating_add(1), &self.stop);
            if place.is_wiki() {
                self.asked.fetch_add(1, Relaxed);
                self.refused.fetch_add(matches!(got, Ok((429, ..))) as u32, Relaxed);
            }
            let mut g = lock(gate);
            let (wait, all) = match got {
                Ok(a @ (200..=399, ..)) => {
                    g.fails[own] = 0;
                    g.good += 1;
                    drop((g, turn));
                    return if a.2.len() as u64 > most { Err(Fail::Large) } else { Ok(a) };
                }
                Ok((code @ (429 | 500..), heads, _)) => {
                    let said = heads.iter().find(|h| h.0 == "retry-after").and_then(|h| h.1.trim().parse::<u32>().ok());
                    // At least five seconds when it does not say how long. Too many questions are too many for all.
                    if matches!(code, 429 | 503) { (said.unwrap_or(5 << again).clamp(1, 3600), code == 429) } else { (1, false) }
                }
                Ok((code @ (400 | 401 | 404 | 410 | 414 | 422), ..)) => {
                    g.fails[own] = 0;
                    drop((g, turn));
                    return Err(if code == 401 { Fail::Key } else { Fail::Gone });
                }
                Ok(_) if place.is_pictures() => (1, false),
                // It does not want us, which says nothing about what was asked.
                Ok(_) => (LONG + 30, true),
                Err(p) if p.kind == ProblemKind::Cancelled => {
                    drop((g, turn));
                    return Err(Fail::Stopped);
                }
                Err(_) => (1, false),
            };
            g.rest[if all { 0 } else { own }] = Some(Instant::now() + self.second * wait);
            drop((g, turn));
        }
        // One strange question does not close a place, three do: for a minute, then two, up to an hour.
        let mut g = lock(gate);
        g.fails[own] += 1;
        if g.fails[own] >= 3 {
            g.rest[own] = Some(Instant::now() + self.second * (60 << (g.fails[own] - 3).min(6)).min(3600));
        }
        Err(Fail::Down(place))
    }
}
