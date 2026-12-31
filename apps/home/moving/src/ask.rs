//! Questions to the other server: one at a time, with a rest after each, and again when it was only busy.

use crate::theirs::Page;
use lectusplay_core::{Cancel, Problem, ProblemKind, fetch};
use serde_json::Value;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

pub(crate) fn held<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Titles in one answer.
pub(crate) const PAGE: u64 = 200;
const LARGEST: u64 = 64 << 20;
/// So many titles in a row may be broken before it is the server that is.
const BROKEN: usize = 20;

/// Why there is no answer.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum No {
    Stopped,
    /// The token is not good, or not good enough.
    Login,
    Gone,
    /// 5xx.
    Broken(u16),
    Refused(u16),
    /// Nobody there: in words.
    Away(String),
    Strange,
    /// Something of our own went wrong, in a sentence.
    Own(String),
}

pub(crate) fn problem(kind: ProblemKind, words: impl Into<String>, brief: &str) -> Problem {
    Problem { kind, words: words.into(), brief: brief.into() }
}
pub(crate) fn stopped() -> Problem {
    problem(ProblemKind::Cancelled, "Stopped.", "Stopped")
}

impl No {
    /// `who` is "Jellyfin", "Emby" or "Plex".
    pub fn words(self, who: &str) -> Problem {
        let server = |w: String, b: &str| problem(ProblemKind::Server, w, b);
        match self {
            No::Stopped => stopped(),
            No::Login => problem(ProblemKind::Login, format!("{who} no longer takes this login. Sign in again; it goes on where it was."), "Login refused"),
            No::Gone => server(format!("{who} no longer has that."), "Not there"),
            No::Broken(c) => server(format!("{who} has a problem of its own (error {c}). Try again later; it goes on where it was."), "Error there"),
            No::Refused(c) => server(format!("{who} answered with error {c}."), "Error there"),
            No::Away(w) => server(w, "No answer"),
            No::Strange => server(format!("{who} gave an answer that cannot be read."), "Strange answer"),
            No::Own(w) => server(w, "Not saved"),
        }
    }
}

/// One server and who asks. It holds a token, so it is never printed.
pub(crate) struct Line {
    pub base: String,
    pub agent: String,
    pub headers: Vec<(String, String)>,
    pub cancel: Mutex<Cancel>,
}

impl Line {
    pub fn cancel(&self) -> Cancel {
        held(&self.cancel).clone()
    }
    /// False when it was stopped meanwhile.
    pub fn rest(&self, d: Duration) -> bool {
        let (c, end) = (self.cancel(), Instant::now() + d);
        while !c.is_cancelled() && Instant::now() < end {
            std::thread::sleep(end.saturating_duration_since(Instant::now()).min(Duration::from_millis(100)));
        }
        !c.is_cancelled()
    }

    pub fn say(&self, method: &str, path: &str, more: &[(&str, &str)], body: &str) -> Result<(u16, Vec<u8>), No> {
        let mut h: Vec<(&str, &str)> = self.headers.iter().map(|x| (x.0.as_str(), x.1.as_str())).chain(more.iter().copied()).collect();
        h.push(("Accept", "application/json"));
        if !body.is_empty() {
            h.push(("Content-Type", "application/json"));
        }
        let from = Instant::now();
        let r = fetch(&format!("{}{path}", self.base), &self.agent, method, &h, body, 90, LARGEST, &self.cancel());
        // Others watch films from that server at this moment.
        self.rest((from.elapsed() / 4).min(Duration::from_millis(400)));
        r.map_err(|p| if p.kind == ProblemKind::Cancelled { No::Stopped } else { No::Away(p.words) })
    }

    fn once(&self, path: &str, more: &[(&str, &str)]) -> Result<Vec<u8>, No> {
        match self.say("GET", path, more, "")? {
            (200..=299, b) => Ok(b),
            (401 | 403, _) => Err(No::Login),
            (404, _) => Err(No::Gone),
            (c @ 500.., _) => Err(No::Broken(c)),
            (c, _) => Err(No::Refused(c)),
        }
    }

    /// Asks up to three times when the server is only busy or starting.
    pub fn bytes(&self, path: &str, more: &[(&str, &str)]) -> Result<Vec<u8>, No> {
        let mut wait = 1;
        loop {
            match self.once(path, more) {
                Err(No::Broken(502..=504) | No::Away(_)) if wait < 10 => {
                    if !self.rest(Duration::from_secs(wait)) {
                        return Err(No::Stopped);
                    }
                    wait *= 4;
                }
                r => return r,
            }
        }
    }
    pub fn get(&self, path: &str, more: &[(&str, &str)]) -> Result<Value, No> {
        serde_json::from_slice(&self.bytes(path, more)?).map_err(|_| No::Strange)
    }

    /// One page of a list from `start` on. A single broken title breaks a whole page on some servers: then it asks for fewer until only that one is left out.
    /// `ask` gives the titles from a place on, at most so many, and how many there are in all.
    pub fn page(start: u64, mut ask: impl FnMut(u64, u64) -> Result<(Vec<Value>, u64), No>) -> Result<Page<Value>, No> {
        let (mut most, mut at, mut bad) = (PAGE, start, 0);
        loop {
            match ask(at, most) {
                Ok((items, of)) => {
                    let n = items.len() as u64;
                    let next = Some(at + n).filter(|x| n > 0 && *x < of);
                    return Ok(Page { items, next, share: if of == 0 { 1. } else { ((at + n) as f32 / of as f32).min(1.) }, bad });
                }
                Err(No::Broken(_) | No::Strange) if most > 1 => most = (most / 6).max(1),
                Err(No::Broken(_)) if bad < BROKEN => {
                    bad += 1;
                    at += 1;
                }
                Err(e) => return Err(e),
            }
        }
    }
}

/// For a query: everything but letters, digits and "-._".
pub(crate) fn enc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-._".contains(&b) { o.push(b as char) } else { o += &format!("%{b:02X}") }
    }
    o
}

// ---------------------------------------------------------------- reading JSON

pub(crate) fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or("")
}
/// Also when it is written as a text: Plex does both.
pub(crate) fn int(v: &Value, k: &str) -> Option<i64> {
    match v.get(k)? {
        Value::Number(n) => n.as_i64().or_else(|| n.as_f64().map(|x| x as i64)),
        Value::String(s) => s.parse().ok(),
        _ => None,
    }
}
pub(crate) fn yes(v: &Value, k: &str) -> bool {
    matches!(v.get(k), Some(Value::Bool(true))) || v.get(k).is_some_and(|x| !x.is_boolean()) && int(v, k) == Some(1)
}
pub(crate) fn list<'a>(v: &'a Value, k: &str) -> &'a [Value] {
    v.get(k).and_then(Value::as_array).map_or(&[], Vec::as_slice)
}
pub(crate) fn take(v: &mut Value, k: &str) -> Vec<Value> {
    match v.get_mut(k).map(Value::take) {
        Some(Value::Array(l)) => l,
        _ => vec![],
    }
}
/// A text or a number as a text.
pub(crate) fn word(v: &Value, k: &str) -> String {
    match v.get(k) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}
