//! Whoever watches a channel through Home: a connection that is there already has room for them, so the service sees one screen however many watch.

use crate::source::held;
use crate::ts::Joint;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

/// Who takes so little that this much waits for them is let go: they come back to what is sent now.
const MOST: usize = 24 << 20;
/// What is kept for whoever comes next, and of a channel that does not say where its pictures begin.
const KEPT: usize = 12 << 20;
const BLIND: usize = 1 << 20;
const PACKET: usize = 188;

type Part = Arc<[u8]>;

#[derive(Default)]
struct Waits {
    parts: VecDeque<Part>,
    size: usize,
    over: Option<u16>,
}
#[derive(Default)]
pub struct Ear {
    waits: Mutex<Waits>,
    wake: Condvar,
    gone: AtomicBool,
}
#[derive(Debug, PartialEq)]
pub enum Heard {
    Part(Part),
    Nothing,
    /// It is over, with what the service answered last, or 0.
    Over(u16),
}
impl Ear {
    pub(crate) fn say(&self, p: &Part) {
        let mut w = held(&self.waits);
        if w.over.is_some() {
            return;
        }
        w.size += p.len();
        w.parts.push_back(p.clone());
        if w.size > MOST {
            *w = Waits { over: Some(0), ..Waits::default() };
        }
        self.wake.notify_all();
    }
    pub(crate) fn over(&self, code: u16) {
        held(&self.waits).over.get_or_insert(code);
        self.wake.notify_all();
    }
    pub(crate) fn leave(&self) {
        self.gone.store(true, SeqCst);
    }
    pub(crate) fn here(&self) -> bool {
        !self.gone.load(SeqCst)
    }
    pub(crate) fn next(&self, most: Duration) -> Heard {
        let w = held(&self.waits);
        let (mut w, _) = self.wake.wait_timeout_while(w, most, |w| w.parts.is_empty() && w.over.is_none()).unwrap_or_else(|e| e.into_inner());
        match w.parts.pop_front() {
            Some(p) => {
                w.size -= p.len();
                Heard::Part(p)
            }
            None => w.over.map_or(Heard::Nothing, Heard::Over),
        }
    }
}

/// The last seconds of a channel, from a whole picture on.
#[derive(Default)]
pub(crate) struct Near {
    joint: Joint,
    last: i64,
    broke: bool,
    /// The tables that say what is in the channel.
    pat: Vec<u8>,
    pmt: Vec<u8>,
    pmt_at: Option<u16>,
    /// What an MP4 in pieces begins with.
    head: Vec<u8>,
    parts: VecDeque<(Part, bool)>,
    size: usize,
    keys: usize,
}
impl Near {
    pub fn broke(&mut self) {
        self.broke = true;
        self.joint.join();
    }
    pub fn restart(&mut self) {
        self.joint.restart();
    }
    /// What goes to everybody who is there.
    pub fn take(&mut self, d: &[u8], now: i64, head: &[u8]) -> Vec<Part> {
        let (mut b, mut news) = (vec![], vec![]);
        let _ = self.joint.feed(d, if self.last > 0 { (now - self.last).max(0) } else { 0 }, &mut b);
        if !self.broke || self.joint.goes() {
            self.broke = false;
            self.last = now;
        }
        if b.is_empty() {
            return news;
        }
        if !self.joint.is_ts() {
            if self.head != head {
                self.head = head.to_vec();
                news.push(Part::from(head));
                self.parts.clear();
                (self.size, self.keys) = (0, 0);
            }
            let p = Part::from(b);
            self.keep(p.clone(), true);
            news.push(p);
            return news;
        }
        let mut from = 0;
        for at in (0..b.len() / PACKET * PACKET).step_by(PACKET) {
            if self.begins(&b[at..at + PACKET]) {
                if at > from {
                    news.push(Part::from(&b[from..at]));
                    self.keep(news[news.len() - 1].clone(), false);
                    from = at;
                }
                // Cut behind this packet, so that the part is known by its first one.
                let end = at + PACKET;
                news.push(Part::from(&b[from..end]));
                self.keep(news[news.len() - 1].clone(), true);
                from = end;
            }
        }
        if from < b.len() {
            news.push(Part::from(&b[from..]));
            self.keep(news[news.len() - 1].clone(), false);
        }
        news
    }
    /// Learns the tables, and says whether a whole picture begins in this packet.
    fn begins(&mut self, p: &[u8]) -> bool {
        let (begin, pid) = (p[1] & 0x40 != 0, u16::from(p[1] & 0x1f) << 8 | u16::from(p[2]));
        let (more, body) = (p[3] & 0x20 != 0, p[3] & 0x10 != 0);
        let at = 4 + if more { 1 + p[4] as usize } else { 0 };
        let inside = if body { p.get(at..).unwrap_or(&[]) } else { &[] };
        if pid == 0 && begin {
            self.pat = p.to_vec();
            // The first channel in it that is none of the network.
            let t = inside.get(1 + inside.first().map_or(0, |n| *n as usize)..).unwrap_or(&[]);
            self.pmt_at = t.get(8..).unwrap_or(&[]).chunks_exact(4).find(|c| c[0] != 0 || c[1] != 0).map(|c| u16::from(c[2] & 0x1f) << 8 | u16::from(c[3]));
        } else if Some(pid) == self.pmt_at {
            if begin {
                self.pmt.clear();
            }
            if self.pmt.len() < PACKET * 8 {
                self.pmt.extend_from_slice(p);
            }
        }
        begin && more && p[4] > 0 && p[5] & 0x40 != 0 && matches!(inside, [0, 0, 1, 0xe0..=0xef, ..])
    }
    fn keep(&mut self, p: Part, key: bool) {
        self.size += p.len();
        self.keys += usize::from(key);
        self.parts.push_back((p, key));
        // From the picture before the last one on: enough to begin with at once.
        while let Some((_, k)) = self.parts.front() {
            let much = if self.keys == 0 { self.size > BLIND } else { !k || self.keys > 2 || self.size > KEPT && self.keys > 1 };
            if !much {
                break;
            }
            if let Some((p, k)) = self.parts.pop_front() {
                self.size -= p.len();
                self.keys -= usize::from(k);
            }
        }
        // One picture in so much: nobody begins there.
        if self.size > KEPT {
            self.parts.clear();
            (self.size, self.keys) = (0, 0);
        }
    }
    pub fn begin(&self) -> Vec<Part> {
        let head = if self.joint.is_ts() { [&self.pat[..], &self.pmt[..]].concat() } else { self.head.clone() };
        let head = (!head.is_empty()).then(|| Part::from(head));
        head.into_iter().chain(self.parts.iter().map(|p| p.0.clone())).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn packet(pid: u16, n: u8, key: bool) -> Vec<u8> {
        let mut p = vec![n; PACKET];
        p[..4].copy_from_slice(&[0x47, 0x40 | (pid >> 8) as u8, pid as u8, 0x10 | n & 15]);
        match pid {
            0 => p[4..17].copy_from_slice(&[0, 0, 0xb0, 13, 0, 1, 0xc1, 0, 0, 0, 1, 0xe1, 0]),
            0x100 => p[4..8].copy_from_slice(&[0, 2, 0xb0, 18]),
            _ => {
                p[3] |= 0x20;
                let t = (u32::from(n) * 3600) << 1;
                p[4..6].copy_from_slice(&[7, if key { 0x50 } else { 0x10 }]);
                p[6..12].copy_from_slice(&[(t >> 25) as u8, (t >> 17) as u8, (t >> 9) as u8, (t >> 1) as u8, 0x7e, 0]);
                p[12..16].copy_from_slice(&[0, 0, 1, 0xe0]);
            }
        }
        p
    }
    fn all(l: Vec<Part>) -> Vec<u8> {
        l.iter().flat_map(|p| p.to_vec()).collect()
    }

    #[test]
    fn whoever_comes_later_begins_with_a_picture() {
        let mut n = Near::default();
        let mut b = [packet(0, 1, false), packet(0x100, 1, false)].concat();
        for i in 0..40 {
            b.extend(packet(0x101, i, i % 10 == 0));
        }
        let said = all(n.take(&b, 1000, &[]));
        let had = said.len();
        assert!(b.starts_with(&said) && had > b.len() - 2 * PACKET);
        let l = all(n.begin());
        let of = |i: usize| &l[i * PACKET..(i + 1) * PACKET];
        assert_eq!((of(0), of(1)), (&packet(0, 1, false)[..], &packet(0x100, 1, false)[..]));
        // The picture before the last one.
        assert_eq!(of(2), packet(0x101, 20, true));
    }

    #[test]
    fn who_is_too_slow_is_let_go() {
        let (e, p) = (Ear::default(), Part::from(vec![0; 1 << 20]));
        (0..24).for_each(|_| e.say(&p));
        assert_eq!(e.next(Duration::ZERO), Heard::Part(p.clone()));
        (0..3).for_each(|_| e.say(&p));
        assert_eq!(e.next(Duration::ZERO), Heard::Over(0));
        let e = Ear::default();
        assert_eq!(e.next(Duration::from_millis(5)), Heard::Nothing);
        e.say(&p);
        e.over(403);
        assert_eq!((e.next(Duration::ZERO), e.next(Duration::ZERO)), (Heard::Part(p), Heard::Over(403)));
    }
}
