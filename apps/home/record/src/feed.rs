//! One connection to a service, for all recordings that want this channel now. When it breaks another one takes its place, for as long as somebody wants it.

use crate::ear::{Ear, Near};
use crate::hls::{self, No, Piece, Playlist};
use crate::source::{Address, Source, held};
use crate::tape::Tape;
use lectusplay_core::{Cancel, Passed};
use std::collections::HashMap;
use std::io::Read;
use std::sync::atomic::{AtomicU16, AtomicU64, Ordering::SeqCst};
use std::sync::mpsc::{RecvTimeoutError, sync_channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// A connection that is silent for so long is given up. Real channels send all the time.
const SILENT: Duration = Duration::from_secs(8);
const TICK: Duration = Duration::from_millis(100);

/// What a feed needs from around it.
pub trait World: Send + Sync {
    fn now(&self) -> i64;
    fn source(&self, sid: &str) -> Option<Arc<Source>>;
    /// Whether there is room for more.
    fn room(&self) -> bool;
    fn over(&self, t: &Arc<Tape>);
}

pub struct Feed {
    pub sid: String,
    pub channel: String,
    /// From when to when, for something that was sent already.
    pub past: Option<(i64, i64)>,
    /// None once it is over.
    tapes: Mutex<Option<Vec<Arc<Tape>>>>,
    /// What ends the connection of now, and whether all is over.
    line: Mutex<(Cancel, bool)>,
    /// The last piece of a list that was taken.
    seq: Mutex<Option<u64>>,
    /// What an MP4 in pieces begins with.
    head: Mutex<Vec<u8>>,
    /// Who watches it, and the last seconds for whoever comes. Locked in this order: tapes, near, ears.
    near: Mutex<Near>,
    ears: Mutex<Vec<Arc<Ear>>>,
    /// All that came, and what the service answered last when it was no.
    came: AtomicU64,
    said: AtomicU16,
}

/// Why a connection ended.
#[derive(Debug, PartialEq)]
enum End {
    /// It just stopped, after something came or before.
    Broke,
    /// Everything there is came.
    Whole,
    Refused(u16),
    /// It will never work.
    Never(&'static str),
}

const PROTECTED: &str = "This channel is protected, so it can't be recorded.";
const APART: &str = "This channel sends its sound separately, which can't be recorded yet.";

impl Feed {
    pub fn new(sid: &str, channel: &str, past: Option<(i64, i64)>, t: Option<Arc<Tape>>) -> Feed {
        Feed {
            sid: sid.into(),
            channel: channel.into(),
            past,
            tapes: Mutex::new(Some(t.into_iter().collect())),
            line: Mutex::default(),
            seq: Mutex::default(),
            head: Mutex::default(),
            near: Mutex::default(),
            ears: Mutex::default(),
            came: AtomicU64::new(0),
            said: AtomicU16::new(0),
        }
    }
    /// Somebody who watches. None when it has ended a moment ago, or is no channel as it is sent now.
    pub fn hear(&self) -> Option<Arc<Ear>> {
        let l = held(&self.tapes);
        l.as_ref().filter(|_| self.past.is_none())?;
        let (near, e) = (held(&self.near), Arc::new(Ear::default()));
        near.begin().iter().for_each(|p| e.say(p));
        held(&self.ears).push(e.clone());
        Some(e)
    }
    /// Only people watch it, nobody records.
    pub fn only_heard(&self) -> bool {
        held(&self.tapes).as_ref().is_some_and(Vec::is_empty)
    }
    /// False when it has ended a moment ago, so that another one is needed.
    pub fn add(&self, t: Arc<Tape>) -> bool {
        held(&self.tapes).as_mut().map(|l| l.push(t)).is_some()
    }
    pub fn has(&self, t: &Arc<Tape>) -> bool {
        held(&self.tapes).as_ref().is_some_and(|l| l.iter().any(|x| Arc::ptr_eq(x, t)))
    }
    pub fn is_over(&self) -> bool {
        held(&self.tapes).is_none()
    }
    /// Ends at once, with all that is in it.
    pub fn stop(&self) {
        let mut l = held(&self.line);
        l.1 = true;
        l.0.cancel();
    }
    /// Wakes it when it waits for a service and nobody wants anything any more.
    pub fn nudge(&self, now: i64) {
        if held(&self.tapes).as_ref().is_some_and(|l| l.iter().all(|t| t.full(now)) && !held(&self.ears).iter().any(|e| e.here())) {
            held(&self.line).0.cancel();
        }
    }
    fn stopped(&self) -> bool {
        held(&self.line).1
    }
    fn fresh(&self) -> Cancel {
        let mut l = held(&self.line);
        if !l.1 {
            l.0 = Cancel::new();
        }
        l.0.clone()
    }

    fn all(&self) -> Vec<Arc<Tape>> {
        held(&self.tapes).clone().unwrap_or_default()
    }
    /// Lets those go that are done. True when nobody is left.
    fn trim(&self, w: &dyn World) -> bool {
        let (now, stop) = (w.now(), self.stopped());
        let gone: Vec<Arc<Tape>> = {
            let mut g = held(&self.tapes);
            let Some(l) = g.as_mut() else { return true };
            let (gone, stay): (Vec<_>, Vec<_>) = l.drain(..).partition(|t| stop || t.full(now));
            let mut ears = held(&self.ears);
            ears.retain(|e| {
                !stop && e.here() || {
                    e.over(self.said.load(SeqCst));
                    false
                }
            });
            if stay.is_empty() && ears.is_empty() {
                *g = None
            } else {
                *l = stay
            }
            gone
        };
        for t in &gone {
            t.close(now);
            w.over(t);
        }
        self.is_over()
    }
    fn write(&self, b: &[u8], w: &dyn World) {
        let (now, head) = (w.now(), held(&self.head).clone());
        for t in self.all().iter().filter(|t| !t.full(now)) {
            if !head.is_empty() && t.bytes() == 0 {
                t.write(&head, now, true);
            }
            t.write(b, now, w.room());
        }
        self.came.fetch_add(b.len() as u64, SeqCst);
        if self.past.is_none() {
            let mut near = held(&self.near);
            let l = near.take(b, now, &head);
            held(&self.ears).iter().for_each(|e| l.iter().for_each(|p| e.say(p)));
        }
    }
    fn broke(&self) {
        held(&self.near).broke();
        self.all().iter().for_each(|t| t.broke());
    }
    fn trouble(&self, words: &str) {
        self.all().iter().for_each(|t| t.trouble(words));
    }
    /// Waits in small steps. True when nobody wants anything any more.
    fn wait(&self, d: Duration, w: &dyn World) -> bool {
        let end = Instant::now() + d;
        loop {
            if self.trim(w) {
                return true;
            }
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return false;
            }
            std::thread::sleep(left.min(TICK));
        }
    }

    pub fn run(&self, w: &dyn World) {
        if self.past.is_some() {
            self.run_past(w);
        } else {
            self.run_live(w);
        }
        // Whatever happened, everybody hears that it is over.
        let left = held(&self.tapes).take().unwrap_or_default();
        for t in left {
            t.close(w.now());
            w.over(&t);
        }
        held(&self.ears).drain(..).for_each(|e| e.over(self.said.load(SeqCst)));
    }

    fn run_live(&self, w: &dyn World) {
        let mut bad = 0u32;
        while !self.trim(w) {
            let cancel = self.fresh();
            let Some(s) = w.source(&self.sid) else {
                self.trouble("This TV service is not there any more.");
                if self.wait(Duration::from_secs(1), w) {
                    return;
                }
                continue;
            };
            // Its channels are needed once; when one is missing, maybe they are others by now.
            if s.channel(&self.channel).is_none() {
                let _ = s.load(if s.known() { Duration::from_secs(60) } else { Duration::ZERO }, &cancel);
            }
            let (before, came) = (self.bytes(), self.came.load(SeqCst));
            let end = match s.live(&self.channel, bad % 4 == 3) {
                Some(a) => self.once(&s, &a, &cancel, w),
                None => {
                    self.trouble(if s.known() { "The TV service does not have this channel any more." } else { "The TV service did not answer." });
                    End::Broke
                }
            };
            cancel.cancel();
            if self.trim(w) {
                return;
            }
            self.broke();
            let only = self.only_heard();
            bad = if if only { self.came.load(SeqCst) > came } else { self.bytes() > before } { 0 } else { bad + 1 };
            self.said.store(if let End::Refused(n) = end { n } else { 0 }, SeqCst);
            // People see that it does not work, and press again; only a recording has to go on trying.
            if only && bad > 2 {
                return;
            }
            match end {
                End::Never(words) => {
                    self.trouble(words);
                    return;
                }
                End::Refused(401 | 403 | 407 | 429 | 456 | 458) => self.trouble("The TV service did not let Home in. Maybe too many watch at once."),
                End::Refused(_) if bad > 0 => self.trouble("The channel sent nothing."),
                _ if bad > 0 => self.trouble("The TV service did not answer."),
                _ => {}
            }
            if bad > 0 {
                s.other_address(bad > 1, &self.fresh());
            }
            // At first at once, then more and more slowly.
            let pause = Duration::from_millis([300, 300, 500, 500, 1000, 1000, 2000, 4000].get(bad as usize).copied().unwrap_or(8000));
            if self.wait(pause, w) {
                return;
            }
        }
    }

    fn bytes(&self) -> u64 {
        self.all().iter().map(|t| t.bytes()).sum()
    }

    /// What was sent already. When it is cut it goes on where it was.
    fn run_past(&self, w: &dyn World) {
        let (Some((from, to)), Some(t)) = (self.past, self.all().first().cloned()) else { return };
        let (mut other, mut empty) = (false, 0);
        for turn in 0..30 {
            let cancel = self.fresh();
            let Some(s) = w.source(&self.sid) else { return };
            if s.channel(&self.channel).is_none() {
                let _ = s.load(Duration::ZERO, &cancel);
            }
            let had = t.stand().seconds;
            // Services count the past in whole minutes.
            let begin = (from + had as i64 * 1000) / 60_000 * 60_000;
            let Some(a) = s.past(&self.channel, begin, to, other) else { return t.trouble("The TV service does not have this channel any more.") };
            let end = self.once(&s, &a, &cancel, w);
            cancel.cancel();
            if self.trim(w) {
                return;
            }
            let is = t.stand();
            let whole = is.seconds * 1000. >= (to - from) as f64 * 0.97 - 5000.;
            if let End::Never(words) = end {
                return t.trouble(words);
            }
            if whole || end != End::Broke && !is.is_ts {
                return;
            }
            t.broke();
            if is.seconds > had + 5. {
                empty = 0;
            } else {
                empty += 1;
                other = !other;
            }
            if empty >= 4 || turn == 29 {
                return t.trouble(if is.bytes == 0 { "The TV service does not have this programme any more." } else { "The TV service sent only a part of it." });
            }
            if self.wait(Duration::from_millis(500 << empty.min(4)), w) {
                return;
            }
        }
    }

    /// One connection, from its begin to its end.
    fn once(&self, s: &Source, a: &Address, cancel: &Cancel, w: &dyn World) -> End {
        let Ok(mut p) = s.open(a, "", cancel) else { return End::Broke };
        if !matches!(p.code, 200 | 206) {
            return End::Refused(p.code);
        }
        // The first piece can be shorter than the word that tells a list from a film.
        let (mut first, mut b) = (vec![], [0; 4096]);
        while first.len() < 400 {
            match p.read(&mut b) {
                Ok(0) | Err(_) => break,
                Ok(n) => first.extend_from_slice(&b[..n]),
            }
        }
        if first.is_empty() {
            return End::Broke;
        }
        if first.starts_with(b"#EXTM3U") || first.starts_with(b"\xef\xbb\xbf#EXTM3U") {
            let url = p.url.clone();
            let text = rest(p, first, 4 << 20);
            return text.map_or(End::Broke, |t| self.pieces(s, a, url, String::from_utf8_lossy(&t).into_owned(), cancel, w));
        }
        // A page or a message in place of a channel.
        if first.trim_ascii_start().starts_with(b"<") || first.trim_ascii_start().starts_with(b"{") || p.head("content-type").starts_with("text/html") {
            return End::Refused(404);
        }
        self.write(&first, w);
        self.stream(p, cancel, w)
    }

    /// A thread reads, so that a service that says nothing holds up nobody.
    fn stream(&self, mut p: Passed, cancel: &Cancel, w: &dyn World) -> End {
        let (tell, told) = sync_channel::<Option<Vec<u8>>>(16);
        let r = std::thread::Builder::new().name("record-line".into()).spawn(move || {
            let mut b = vec![0; 64 << 10];
            loop {
                let x = match p.read(&mut b) {
                    Ok(0) => None,
                    Ok(n) => Some(b[..n].to_vec()),
                    Err(_) => break,
                };
                let end = x.is_none();
                if tell.send(x).is_err() || end {
                    break;
                }
            }
        });
        if r.is_err() {
            return End::Broke;
        }
        let mut heard = Instant::now();
        loop {
            match told.recv_timeout(TICK) {
                Ok(Some(b)) => {
                    heard = Instant::now();
                    self.write(&b, w);
                }
                Ok(None) => return End::Whole,
                Err(RecvTimeoutError::Disconnected) => return End::Broke,
                Err(_) if heard.elapsed() > SILENT => return End::Broke,
                Err(_) => {}
            }
            if cancel.is_cancelled() || self.trim(w) {
                return End::Broke;
            }
        }
    }

    /// A channel that comes as a list of pieces.
    fn pieces(&self, s: &Source, a: &Address, mut url: String, mut text: String, cancel: &Cancel, w: &dyn World) -> End {
        let get = |url: &str, range: &str, most: usize| -> Result<(String, Vec<u8>), End> {
            let p = s.open(&Address { url: url.into(), agent: a.agent.clone(), headers: a.headers.clone() }, range, cancel).map_err(|_| End::Broke)?;
            if !matches!(p.code, 200 | 206) {
                return Err(End::Refused(p.code));
            }
            let (at, whole) = (p.url.clone(), p.code == 200 && !range.is_empty());
            let mut b = rest(p, vec![], most).ok_or(End::Broke)?;
            // It sent all, whatever was asked.
            if whole && let Some((from, to)) = range.strip_prefix("bytes=").and_then(|r| r.split_once('-')).and_then(|(a, b)| Some((a.parse::<usize>().ok()?, b.parse::<usize>().ok()?))) {
                b = b.get(from..=to).ok_or(End::Broke)?.to_vec();
            }
            Ok((at, b))
        };
        let mut keys: HashMap<String, [u8; 16]> = HashMap::new();
        let (mut map, mut deep, mut bad, mut news) = (None, 0, 0, Instant::now());
        loop {
            let (target, list, over) = match hls::read(&url, &text) {
                Ok(Playlist::Master(to)) if deep < 4 => {
                    deep += 1;
                    match get(&to, "", 4 << 20) {
                        Ok((at, b)) => (url, text) = (at, String::from_utf8_lossy(&b).into_owned()),
                        Err(e) => return e,
                    }
                    continue;
                }
                Ok(Playlist::Pieces { target, list, over }) => (target, list, over),
                Err(No::Protected) => return End::Never(PROTECTED),
                Err(No::Apart) => return End::Never(APART),
                _ => return End::Broke,
            };
            let had = *held(&self.seq);
            let new: Vec<&Piece> = match had {
                // The last two, as they are what is sent now.
                None if over || self.past.is_some() => list.iter().collect(),
                None => list.iter().skip(list.len().saturating_sub(2)).collect(),
                // The service counts anew.
                Some(n) if list.last().is_some_and(|p| p.seq < n) => list.iter().collect(),
                Some(n) => list.iter().filter(|p| p.seq > n).collect(),
            };
            if had.is_some_and(|n| new.first().is_some_and(|p| p.seq != n + 1)) {
                self.broke();
            }
            for p in new {
                let mut take = || -> Result<Vec<u8>, End> {
                    let mut b = get(&p.url, &p.range, 200 << 20)?.1;
                    if let Some(k) = &p.key {
                        let key = match keys.get(&k.url) {
                            Some(k) => *k,
                            None => {
                                let b = get(&k.url, "", 4096)?.1;
                                let b: [u8; 16] = b.try_into().map_err(|_| End::Never(PROTECTED))?;
                                keys.insert(k.url.clone(), b);
                                b
                            }
                        };
                        if !hls::open(&key, &hls::iv_of(p), &mut b) {
                            return Err(End::Broke);
                        }
                    }
                    Ok(b)
                };
                let mut r = take();
                for _ in 0..2 {
                    if matches!(r, Ok(_) | Err(End::Never(_))) || self.wait(Duration::from_millis(300), w) || cancel.is_cancelled() {
                        break;
                    }
                    r = take();
                }
                *held(&self.seq) = Some(p.seq);
                match r {
                    Ok(b) => {
                        if p.fresh {
                            self.all().iter().for_each(|t| t.restart());
                            held(&self.near).restart();
                        }
                        if p.map != map {
                            if let Some((u, range)) = &p.map {
                                match get(u, range, 4 << 20) {
                                    Ok((_, b)) => *held(&self.head) = b,
                                    Err(e) => return e,
                                }
                            }
                            map.clone_from(&p.map);
                        }
                        self.write(&b, w);
                        news = Instant::now();
                    }
                    Err(e @ End::Never(_)) => return e,
                    // This one is lost; the next one says how much is missing.
                    Err(_) => self.broke(),
                }
                if cancel.is_cancelled() || self.trim(w) {
                    return End::Broke;
                }
            }
            if over {
                return End::Whole;
            }
            if news.elapsed().as_secs_f64() > target * 3. + 6. {
                return End::Broke;
            }
            if self.wait(Duration::from_secs_f64((target / 2.).clamp(0.3, 3.)), w) {
                return End::Broke;
            }
            match get(&url, "", 4 << 20) {
                Ok((_, b)) => (text, bad) = (String::from_utf8_lossy(&b).into_owned(), 0),
                Err(e) => {
                    bad += 1;
                    if bad > 2 {
                        return e;
                    }
                }
            }
        }
    }
}

/// All of something small; none when it was cut.
fn rest(p: Passed, mut b: Vec<u8>, most: usize) -> Option<Vec<u8>> {
    p.take(most as u64).read_to_end(&mut b).ok()?;
    (b.len() < most).then_some(b)
}

/// When a tape ends now; it may end later than was thought.
pub fn until(t: &Tape, to: i64) {
    t.to.store(to, SeqCst);
}
