//! Asking a place outside without being a burden to it: one question at a time, not too many in a while, and a rest when it is busy or down.

use lectusplay_core::{Cancel, ProblemKind, fetch_all};
use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Says who asks and where to complain, as Wikimedia wants it. Nothing about the owner.
const AGENT: &str = concat!("LectusPlay/", env!("CARGO_PKG_VERSION"), " (https://github.com/anasdorbani/lectusplay)");
/// Longer than this nobody waits; the place is left alone meanwhile.
const PATIENCE: u32 = 30;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Tmdb,
    Maze,
    /// Wikidata, Commons and every Wikipedia: they count together.
    Wiki,
    TmdbPictures,
    MazePictures,
    WikiPictures,
}

impl Place {
    fn name(self) -> &'static str {
        match self {
            Place::Tmdb | Place::TmdbPictures => "TMDB",
            Place::Maze | Place::MazePictures => "TVmaze",
            Place::Wiki | Place::WikiPictures => "Wikipedia",
        }
    }
    /// So many questions in so many tenths of a second.
    fn pace(self) -> (usize, u32) {
        match self {
            // Its rule: 20 in 10 seconds.
            Place::Maze => (18, 100),
            // Its rule: 200 in a minute.
            Place::Wiki | Place::WikiPictures => (10, 36),
            Place::Tmdb | Place::TmdbPictures => (30, 10),
            Place::MazePictures => (10, 10),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fail {
    /// It answered: there is no such thing.
    Gone,
    /// The key is not good.
    Key,
    /// It is busy or down, or was a moment ago.
    Down(Place),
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
            Fail::Down(p) => write!(f, "{} does not answer at the moment. Try again later.", p.name()),
            Fail::Large => f.write_str("That is too large."),
            Fail::Stopped => f.write_str("Stopped."),
        }
    }
}

#[derive(Default)]
struct Gate {
    asked: VecDeque<Instant>,
    /// Nobody asks before this.
    rest: Option<Instant>,
    /// Questions without an answer, one after the other.
    fails: u32,
}

pub struct Asker {
    stop: Cancel,
    gates: [Mutex<Gate>; 6],
    second: Duration,
}

impl Asker {
    /// Against a stand-in time goes a hundred times faster.
    pub fn new(test: bool) -> Asker {
        Asker { stop: Cancel::new(), gates: Default::default(), second: Duration::from_millis(if test { 10 } else { 1000 }) }
    }
    pub fn stop(&self) {
        self.stop.cancel();
    }

    /// Waits for so many seconds, for a place that says in its own way that it is busy.
    pub fn pause(&self, seconds: u32) -> Got<()> {
        self.sleep(self.second * seconds)
    }
    fn sleep(&self, d: Duration) -> Got<()> {
        let end = Instant::now() + d;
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
    /// Where a redirect leads, without going there.
    pub fn leads(&self, place: Place, url: &str) -> Got<String> {
        self.go(place, url, &[], 1 << 16)?.1.into_iter().find(|h| h.0 == "location").map(|h| h.1).ok_or(Fail::Gone)
    }

    fn go(&self, place: Place, url: &str, headers: &[(&str, &str)], most: u64) -> Got<Answer> {
        // Held until the answer is there: that is what makes it one at a time.
        let mut g = self.gates[place as usize].lock().unwrap_or_else(|e| e.into_inner());
        for again in 0..3 {
            if self.stop.is_cancelled() {
                return Err(Fail::Stopped);
            }
            if g.rest.is_some_and(|t| t > Instant::now()) {
                return Err(Fail::Down(place));
            }
            let (many, tenths) = place.pace();
            if g.asked.len() >= many
                && let Some(first) = g.asked.pop_front()
            {
                self.sleep((self.second * tenths / 10).saturating_sub(first.elapsed()))?;
            }
            g.asked.push_back(Instant::now());
            // One more byte than allowed, to see that there is more.
            let wait = match fetch_all(url, AGENT, "GET", headers, "", 30, most.saturating_add(1), &self.stop) {
                Ok(a @ (200..=399, ..)) => {
                    g.fails = 0;
                    return if a.2.len() as u64 > most { Err(Fail::Large) } else { Ok(a) };
                }
                Ok((code @ (429 | 500..), heads, _)) => {
                    let said = heads.iter().find(|h| h.0 == "retry-after").and_then(|h| h.1.trim().parse::<u32>().ok());
                    // At least five seconds when it does not say how long.
                    if matches!(code, 429 | 503) { said.unwrap_or(5 << again).clamp(1, 3600) } else { 1 }
                }
                Ok((code @ (400 | 401 | 404 | 410 | 414 | 422), ..)) => {
                    g.fails = 0;
                    return Err(if code == 401 { Fail::Key } else { Fail::Gone });
                }
                // It does not want us, which says nothing about what was asked.
                Ok(_) => PATIENCE + 30,
                Err(p) if p.kind == ProblemKind::Cancelled => return Err(Fail::Stopped),
                Err(_) => 1,
            };
            if wait > PATIENCE {
                g.rest = Some(Instant::now() + self.second * wait);
                return Err(Fail::Down(place));
            }
            if again < 2 {
                self.sleep(self.second * wait)?;
            }
        }
        // One strange question does not close a place, three do: for a minute, then two, up to an hour.
        g.fails += 1;
        if g.fails >= 3 {
            g.rest = Some(Instant::now() + self.second * (60 << (g.fails - 3).min(6)).min(3600));
        }
        Err(Fail::Down(place))
    }
}
