//! Cuts what comes from ffmpeg into pieces. Where a piece begins is decided once, for the picture by its key frames and for the sound by the first sample that anybody saw there, so pieces of different runs fit together: no picture and no sound twice, none missing.

use crate::Kind;
use crate::boxes::{self, Part, Reader, Sample, Track};
use crate::ts;
use std::collections::{BTreeMap, VecDeque};
use std::io::Read;
use std::sync::Mutex;

/// The clock of the plan, as in ts.
pub(crate) const CLOCK: i64 = 90_000;

/// The stream begins so late, on the clock: pictures are decoded before they are seen, and nothing has a time below 0.
pub(crate) fn front(kind: Kind, copied: bool) -> i64 {
    match kind {
        Kind::Ts => ts::FRONT,
        Kind::Fmp4 if copied => CLOCK / 5,
        Kind::Fmp4 => CLOCK / 10,
    }
}

/// The begin of every piece on the clock, and the end of the last.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Bounds(pub Vec<i64>);
impl Bounds {
    pub fn even(ms: u64, step: i64) -> Bounds {
        let end = (ms.max(1) as i64) * CLOCK / 1000;
        let mut l: Vec<i64> = (0..).map(|n| n * step).take_while(|t| *t < end).collect();
        // A last piece of nothing would only be a wait.
        if l.len() > 1 && end - l[l.len() - 1] < CLOCK / 4 {
            l.pop();
        }
        l.push(end);
        Bounds(l)
    }
    /// At the first key frame that is at least `step` after the last one.
    pub fn at_keys(keys: &[i64], ms: u64, step: i64) -> Bounds {
        let end = (ms.max(1) as i64) * CLOCK / 1000;
        let mut l = vec![0];
        for k in keys {
            if *k >= l[l.len() - 1] + step && *k < end - CLOCK / 4 {
                l.push(*k);
            }
        }
        l.push(end);
        Bounds(l)
    }
    pub fn count(&self) -> u32 {
        self.0.len() as u32 - 1
    }
    pub fn start(&self, n: u32) -> i64 {
        self.0.get(n as usize).copied().unwrap_or(i64::MAX)
    }
    pub fn long(&self, n: u32) -> i64 {
        self.0.get(n as usize + 1).map_or(0, |e| e - self.start(n))
    }
    pub fn at(&self, t: i64) -> u32 {
        (self.0.partition_point(|s| *s <= t).max(1) as u32 - 1).min(self.count() - 1)
    }
    pub fn longest(&self) -> i64 {
        self.0.windows(2).map(|w| w[1] - w[0]).max().unwrap_or(0)
    }
}

/// What all runs of one session share.
#[derive(Default)]
pub(crate) struct Shared {
    /// Where the sound of a piece begins, on its own scale.
    sounds: Mutex<BTreeMap<u32, i64>>,
    /// The tracks as the first run made them, which is what the device was told.
    pub tracks: Mutex<Vec<Track>>,
}

pub(crate) struct Cutter<'a> {
    pub bounds: &'a Bounds,
    pub shared: &'a Shared,
    pub kind: Kind,
    /// The picture is that of the file: key frames may be a little beside their place in the index.
    pub copied: bool,
    tracks: Vec<Track>,
    /// The piece that is filled now.
    now: u32,
    begun: bool,
    video: Vec<Sample>,
    /// Pieces whose pictures are all there, with where the next one goes on.
    seen: VecDeque<(u32, Vec<Sample>, Option<i64>)>,
    sound: VecDeque<Sample>,
    pub pictures: u64,
}

type Give<'g> = dyn FnMut(Made) -> Result<(), String> + 'g;
pub(crate) enum Made {
    Head(Vec<u8>),
    Piece(u32, Vec<u8>),
}

impl<'a> Cutter<'a> {
    pub fn new(bounds: &'a Bounds, shared: &'a Shared, kind: Kind, copied: bool, first: u32) -> Self {
        Cutter { bounds, shared, kind, copied, tracks: vec![], now: first, begun: false, video: vec![], seen: VecDeque::new(), sound: VecDeque::new(), pictures: 0 }
    }

    /// Reads to the end, and then asks `well` whether ffmpeg came to the end of the film. `Err` with what is wrong with the stream, or what `give` said.
    pub fn run(&mut self, r: impl Read, give: &mut Give, well: &mut dyn FnMut() -> Result<(), String>) -> Result<(), String> {
        let mut r = Reader::new(r);
        loop {
            match r.next() {
                Ok(None) => break,
                Ok(Some(Part::Head(b, t))) => {
                    self.tracks = t;
                    let mut l = self.shared.tracks.lock().unwrap_or_else(|e| e.into_inner());
                    if l.is_empty() {
                        l.clone_from(&self.tracks);
                        drop(l);
                        give(Made::Head(b))?;
                    }
                }
                Ok(Some(Part::Samples(l))) => {
                    for (id, l) in l {
                        match self.tracks.iter().find(|t| t.id == id).map(|t| (t.video, t.scale)) {
                            Some((true, scale)) => l.into_iter().try_for_each(|s| self.see(s, scale))?,
                            Some(_) => self.sound.extend(l),
                            None => {}
                        }
                    }
                    self.finish(false, give)?;
                }
                Err(_) => return Err("The stream broke off.".into()),
            }
        }
        well()?;
        if self.tracks.is_empty() {
            return Err("There is nothing in it from here on.".into());
        }
        // All pieces up to the last one, even when there is nothing in them any more: they are in the list.
        if self.tracks.iter().any(|t| t.video) {
            let l = std::mem::take(&mut self.video);
            self.seen.push_back((self.now, l, None));
            self.seen.extend((self.now + 1..self.bounds.count()).map(|n| (n, vec![], None)));
        }
        self.finish(true, give)
    }

    fn see(&mut self, s: Sample, scale: i64) -> Result<(), String> {
        let at = s.at * CLOCK / scale;
        // Times in an index are often whole milliseconds.
        let near = if self.copied { CLOCK / 100 } else { CLOCK / 1000 };
        if !self.begun {
            if !s.key || at + near < self.bounds.start(self.now) {
                return Ok(());
            }
            self.begun = true;
        }
        if s.key {
            while self.now + 1 < self.bounds.count() && at + near >= self.bounds.start(self.now + 1) {
                let l = std::mem::take(&mut self.video);
                let next = l.iter().map(|x| x.at).max().map(|last| {
                    // Pictures that are seen before this key frame but stand behind it leave no hole.
                    let usual = l.last().map_or(0, |x| x.long);
                    if self.copied && s.at - last > usual * 3 / 2 && usual > 0 { last + usual } else { s.at }
                });
                self.seen.push_back((self.now, l, next));
                self.now += 1;
            }
        } else if !self.copied && at > self.bounds.start(self.now + 1).saturating_add(self.bounds.long(self.now).max(CLOCK) * 2) && self.now + 1 < self.bounds.count() {
            return Err("The encoder does not begin pieces where it should.".into());
        }
        self.pictures += 1;
        self.video.push(s);
        Ok(())
    }

    /// Gives every piece whose pictures and sounds are complete.
    fn finish(&mut self, end: bool, give: &mut Give) -> Result<(), String> {
        let Some(sound) = self.tracks.iter().find(|t| !t.video).cloned() else {
            while let Some((n, l, next)) = self.seen.pop_front() {
                give(Made::Piece(n, self.write(n, &l, next, None)))?;
            }
            return Ok(());
        };
        let only = !self.tracks.iter().any(|t| t.video);
        loop {
            // A film without pictures is cut by its sound alone.
            let n = if only { self.now } else { self.seen.front().map_or(u32::MAX, |s| s.0) };
            if n >= self.bounds.count() {
                return Ok(());
            }
            self.from(n, &sound);
            let upto = if n + 1 == self.bounds.count() { None } else { self.find(n + 1, &sound) };
            // The sound may have ended long before the picture.
            let late = !only && self.seen.back().and_then(|s| s.1.first()).is_some_and(|s| self.sound.is_empty() && s.at / 90 > (self.bounds.start(n + 1) / 90).saturating_add(12_000));
            let count = match upto {
                Some(k) => k,
                None if end => self.sound.len(),
                None if late => 0,
                None => return Ok(()),
            };
            let heard: Vec<Sample> = self.sound.drain(..count).collect();
            let (l, next) = if only { (vec![], None) } else { self.seen.pop_front().map(|s| (s.1, s.2)).unwrap_or_default() };
            let b = self.write(n, &l, next, Some((&sound, &heard)));
            if only {
                self.now = n + 1;
            }
            give(Made::Piece(n, b))?;
        }
    }

    /// Lets go of the sound before piece `n`.
    fn from(&mut self, n: u32, t: &Track) {
        if let Some(k) = self.find(n, t) {
            self.sound.drain(..k);
        } else {
            self.sound.clear();
        }
    }
    /// The first sample of piece `n`, if it came already.
    fn find(&mut self, n: u32, t: &Track) -> Option<usize> {
        let mut l = self.shared.sounds.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(at) = l.get(&n) {
            return self.sound.iter().position(|s| s.at + s.long / 2 >= *at);
        }
        let at = (self.bounds.start(n) as i128 * t.scale as i128 / CLOCK as i128) as i64;
        let k = self.sound.iter().position(|s| s.at >= at)?;
        l.insert(n, self.sound[k].at);
        Some(k)
    }

    fn write(&self, n: u32, video: &[Sample], next: Option<i64>, sound: Option<(&Track, &[Sample])>) -> Vec<u8> {
        let first = self.shared.tracks.lock().unwrap_or_else(|e| e.into_inner());
        let v = self.tracks.iter().find(|t| t.video);
        let mut own = vec![];
        let mut video = video;
        // Another encoder than at the begin: what it needs goes in front of each key frame, as the device only knows the first one.
        if let (Some(v), Some(f), Kind::Fmp4) = (v, first.iter().find(|t| t.video), self.kind) {
            if v.setup != f.setup {
                let head: Vec<u8> = boxes::heads(v).iter().flat_map(|h| (h.len() as u32).to_be_bytes().into_iter().chain(h.iter().copied()).collect::<Vec<u8>>()).collect();
                own = video.to_vec();
                own.iter_mut().filter(|s| s.key).for_each(|s| s.data = [&head[..], &s.data].concat());
                video = &own;
            }
        }
        match self.kind {
            Kind::Fmp4 => {
                let at = |t: &Track| (self.bounds.start(n) as i128 * t.scale as i128 / CLOCK as i128) as i64;
                let mut l = vec![];
                if let Some(t) = v.filter(|_| !video.is_empty()) {
                    l.push((t, video, next, at(t)));
                }
                if let Some((t, s)) = sound.filter(|s| !s.1.is_empty() || video.is_empty()) {
                    l.push((t, s, None, at(t)));
                }
                if l.is_empty() {
                    l.extend(v.map(|t| (t, video, None, at(t))));
                }
                boxes::piece(n, front(self.kind, self.copied), &l)
            }
            Kind::Ts => {
                let mut l = vec![];
                l.extend(v.map(|t| (t, video, next)));
                l.extend(sound.map(|(t, s)| (t, s, None)));
                ts::piece(&l)
            }
        }
    }
}
