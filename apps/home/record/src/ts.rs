//! Joins what comes over several connections into one stream. Each connection has its own clock; the file needs one that runs on, or its length is wrong and nobody can move in it.
//! The same as `Counted` in Recorder.java, and besides it finds the very place where a service goes on.

use std::io::{self, Write};

const P: usize = 188;
const ROUND: i64 = 1 << 33;
/// Ticks of the clock in a second.
const SECOND: i64 = 90_000;
/// A clock that jumps further than this was set anew.
const JUMP: i64 = 10 * SECOND;
/// So much is looked through for the clock of a new connection.
const LOOK: usize = 1 << 20;

fn apart(a: i64, b: i64) -> i64 {
    let d = (a - b) & (ROUND - 1);
    if d > ROUND / 2 { d - ROUND } else { d }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Sort {
    /// Nothing came yet.
    Open,
    Ts,
    /// Something else, written as it is.
    Plain,
}

pub struct Joint {
    rest: Vec<u8>,
    sort: Sort,
    /// Added to every time of this connection.
    shift: i64,
    /// The last time as it came, the first and the greatest as they were written.
    last: Option<i64>,
    first: Option<i64>,
    end: Option<i64>,
    /// A new connection, whose clock is not known yet.
    fresh: bool,
    /// The last PCR as it came, and how many packets followed it.
    pcr: Option<i64>,
    since: usize,
    /// The service sends again what is there already: up to this PCR, and so many packets behind it.
    again: Option<(i64, usize)>,
    /// How far the clock of the service went on between two connections, in ms, until somebody takes it.
    pub between: Option<i64>,
}

impl Default for Joint {
    fn default() -> Joint {
        Joint { rest: vec![], sort: Sort::Open, shift: 0, last: None, first: None, end: None, fresh: true, pcr: None, since: 0, again: None, between: None }
    }
}

impl Joint {
    /// Goes on with a file whose first and last bytes these are.
    pub fn after(head: &[u8], tail: &[u8]) -> Joint {
        let mut j = Joint::default();
        if head.is_empty() {
            return j;
        }
        if !is_ts(head) {
            j.sort = Sort::Plain;
            return j;
        }
        j.sort = Sort::Ts;
        j.fresh = false;
        for (part, whole) in [(head, false), (tail, true)] {
            let mut b = part[..part.len() / P * P].to_vec();
            for p in b.as_chunks_mut::<P>().0.iter_mut().filter(|p| p[0] == 0x47) {
                if j.packet(p) {
                    j.since = 0;
                } else {
                    j.since += 1;
                }
                if !whole && j.end.is_some() {
                    break;
                }
            }
            // The clock between the two parts does not matter.
            j.shift = 0;
            j.last = None;
        }
        j.join();
        j
    }

    /// What comes now is from a new connection.
    pub fn join(&mut self) {
        self.rest.clear();
        self.fresh = true;
        self.again = None;
        self.between = None;
    }

    /// The next piece has a clock of its own, and nothing is missing.
    pub fn restart(&mut self) {
        self.join();
        self.pcr = None;
    }

    /// Seconds from the first to the last picture.
    pub fn seconds(&self) -> f64 {
        self.first.zip(self.end).map_or(0., |(a, b)| apart(b, a).max(0) as f64 / SECOND as f64)
    }
    pub fn is_ts(&self) -> bool {
        self.sort != Sort::Plain
    }
    /// Something was written for sure since the last [`Joint::join`].
    pub fn goes(&self) -> bool {
        self.sort == Sort::Plain || !self.fresh && self.again.is_none()
    }

    fn moved(&mut self, v: i64) -> i64 {
        if let Some(l) = self.last
            && apart(v, l).abs() > JUMP
        {
            self.shift = self.end.unwrap_or(v) + SECOND / 25 - v;
        }
        self.last = Some(v);
        let o = (v + self.shift) & (ROUND - 1);
        if self.first.is_none() {
            self.first = Some(o);
        }
        if self.end.is_none_or(|e| apart(o, e) > 0) {
            self.end = Some(o);
        }
        o
    }

    /// Puts the times in a packet right. True when it had a PCR.
    fn packet(&mut self, b: &mut [u8; P]) -> bool {
        let pcr = pcr(b);
        if let Some(v) = pcr {
            self.pcr = Some(v);
            let v = self.moved(v);
            b[6] = (v >> 25) as u8;
            b[7] = (v >> 17) as u8;
            b[8] = (v >> 9) as u8;
            b[9] = (v >> 1) as u8;
            b[10] = b[10] & 0x7f | ((v & 1) << 7) as u8;
        }
        let kind = b[3] >> 4 & 3;
        let at = 4 + if kind & 2 != 0 { 1 + b[4] as usize } else { 0 };
        // Only where a piece of picture or sound begins, and only when it is not scrambled.
        if b[1] & 0x40 == 0 || kind & 1 == 0 || b[3] & 0xc0 != 0 || at + 19 > P || b[at..at + 3] != [0, 0, 1] {
            return pcr.is_some();
        }
        if !matches!(b[at + 3], 0xbd | 0xfd | 0xc0..=0xef) {
            return pcr.is_some();
        }
        if b[at + 7] & 0x80 != 0 {
            self.stamp(&mut b[at + 9..at + 14]);
        }
        if b[at + 7] & 0x40 != 0 {
            self.stamp(&mut b[at + 14..at + 19]);
        }
        pcr.is_some()
    }

    fn stamp(&mut self, b: &mut [u8]) {
        let v = (b[0] as i64 & 0x0e) << 29 | (b[1] as i64) << 22 | (b[2] as i64 & 0xfe) << 14 | (b[3] as i64) << 7 | b[4] as i64 >> 1;
        let v = self.moved(v);
        b[0] = b[0] & 0xf1 | (v >> 29 & 0x0e) as u8;
        b[1] = (v >> 22) as u8;
        b[2] = (v >> 14) as u8 | 1;
        b[3] = (v >> 7) as u8;
        b[4] = (v << 1) as u8 | 1;
    }

    /// The first clock of a new connection says where the service goes on.
    fn settle(&mut self, v: i64, long: i64) {
        self.fresh = false;
        let Some(end) = self.end else { return };
        if let Some(had) = self.pcr {
            let d = apart(v, had);
            // The same clock as before, when it fits to the time that went by.
            if d >= -90 * SECOND && d <= long * 90 + 15 * SECOND {
                self.between = Some(d.max(0) / 90);
                if d <= 0 {
                    self.again = Some((had, self.since));
                    return;
                }
                if d < SECOND {
                    return;
                }
            }
        }
        self.shift = end + SECOND / 25 - v;
        self.last = Some(v);
    }

    /// Takes a piece and writes what is whole. `long`: so many ms went by since the connection before.
    pub fn feed(&mut self, d: &[u8], long: i64, out: &mut dyn Write) -> io::Result<u64> {
        if self.sort == Sort::Plain {
            self.fresh = false;
            out.write_all(d)?;
            return Ok(d.len() as u64);
        }
        self.rest.extend_from_slice(d);
        if self.sort == Sort::Open {
            if self.rest.len() < P * 3 {
                return Ok(0);
            }
            if !self.rest.windows(P * 2 + 1).take(P * 8).any(|w| w[0] == 0x47 && w[P] == 0x47 && w[P * 2] == 0x47) {
                self.sort = Sort::Plain;
                let all = std::mem::take(&mut self.rest);
                return self.feed(&all, long, out);
            }
            self.sort = Sort::Ts;
        }
        if self.fresh {
            match first_pcr(&self.rest) {
                Some(v) => self.settle(v, long),
                None if self.rest.len() < LOOK => return Ok(0),
                None => {
                    self.fresh = false;
                    self.last = None;
                }
            }
        }
        let mut b = std::mem::take(&mut self.rest);
        let (mut at, mut from, mut n) = (0, 0, 0);
        while b.len() - at >= P * 2 {
            if b[at] != 0x47 || b[at + P] != 0x47 {
                // Something is lost: on to the next place where packets begin.
                out.write_all(&b[from..at])?;
                n += at - from;
                at += 1;
                while b.len() - at > P && !(b[at] == 0x47 && b[at + P] == 0x47) {
                    at += 1;
                }
                from = at;
                continue;
            }
            let (Some(p), true) = (b[at..at + P].first_chunk_mut::<P>(), true) else { break };
            if let Some((until, behind)) = self.again {
                // The very same packets as before the break, up to where it was.
                let here = pcr(p).map(|v| apart(v, until));
                if here.is_none_or(|d| d < 0) && !(here.is_none() && self.pcr.is_none()) {
                    at += P;
                    from = at;
                    continue;
                }
                if here == Some(0) {
                    self.again = None;
                    self.skip(&b, &mut at, behind + 1);
                    from = at;
                    self.pcr = Some(until);
                    self.since = behind;
                    continue;
                }
                self.again = None;
            }
            if self.packet(p) {
                self.since = 0;
            } else {
                self.since += 1;
            }
            at += P;
        }
        out.write_all(&b[from..at.min(b.len())])?;
        n += at.min(b.len()) - from;
        b.drain(..at.min(b.len()));
        self.rest = b;
        Ok(n as u64)
    }

    /// Leaves out so many packets, or those that are there: what comes twice then is a moment, and players go over it.
    fn skip(&self, b: &[u8], at: &mut usize, n: usize) {
        for _ in 0..n {
            if b.len() - *at < P * 2 || b[*at] != 0x47 {
                break;
            }
            *at += P;
        }
    }

    /// The last packet, for which no other one came.
    pub fn finish(&mut self, out: &mut dyn Write) -> io::Result<u64> {
        let mut b = std::mem::take(&mut self.rest);
        if self.sort != Sort::Ts || self.fresh || self.again.is_some() || b.len() < P || b[0] != 0x47 {
            return Ok(0);
        }
        b.truncate(P);
        if let Some(p) = b.first_chunk_mut::<P>() {
            self.packet(p);
        }
        out.write_all(&b)?;
        Ok(P as u64)
    }
}

pub fn is_ts(b: &[u8]) -> bool {
    b.len() > P && b[0] == 0x47 && b[P] == 0x47
}

fn pcr(b: &[u8]) -> Option<i64> {
    (b[3] & 0x20 != 0 && b[4] >= 7 && b[5] & 0x10 != 0).then(|| (b[6] as i64) << 25 | (b[7] as i64) << 17 | (b[8] as i64) << 9 | (b[9] as i64) << 1 | b[10] as i64 >> 7)
}

fn first_pcr(b: &[u8]) -> Option<i64> {
    let mut at = 0;
    while at + P * 2 <= b.len() {
        if b[at] != 0x47 || b[at + P] != 0x47 {
            at += 1;
            continue;
        }
        if let Some(v) = pcr(&b[at..at + P]) {
            return Some(v);
        }
        at += P;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `n` packets, each with a PCR 40 ms after the one before, a number in it, and two without between them.
    fn stream(from: i64, n: i64) -> Vec<u8> {
        let mut o = vec![];
        for i in from..from + n {
            let v = (i * 3600) & (ROUND - 1);
            let mut p = [0xffu8; P];
            p[..11].copy_from_slice(&[0x47, 0x01, 0, 0x30, 7, 0x10, (v >> 25) as u8, (v >> 17) as u8, (v >> 9) as u8, (v >> 1) as u8, ((v & 1) << 7) as u8 | 0x7e]);
            p[12..20].copy_from_slice(&i.to_be_bytes());
            o.extend(p);
            for k in 1..3u8 {
                let mut p = [k; P];
                p[..4].copy_from_slice(&[0x47, 0x01, 0, 0x10]);
                p[12..20].copy_from_slice(&i.to_be_bytes());
                o.extend(p);
            }
        }
        o
    }
    fn ids(b: &[u8]) -> Vec<i64> {
        b.as_chunks::<P>().0.iter().map(|p| i64::from_be_bytes(p[12..20].try_into().unwrap())).collect()
    }
    fn clocks(b: &[u8]) -> Vec<i64> {
        b.as_chunks::<P>().0.iter().filter_map(|p| pcr(p)).collect()
    }

    #[test]
    fn one_stream_in_any_pieces() {
        let s = stream(5, 60);
        for size in [1, 7, 188, 500, 9999] {
            let (mut j, mut o) = (Joint::default(), vec![]);
            for c in s.chunks(size) {
                j.feed(c, 0, &mut o).unwrap();
            }
            j.finish(&mut o).unwrap();
            assert!(o == s, "{size}");
            assert!((j.seconds() - 59. * 0.04).abs() < 0.001);
        }
    }

    #[test]
    fn a_service_that_goes_on_or_sends_something_again() {
        for (next, between) in [(200, 0), (180, 0), (500, 300 * 40 + 40)] {
            let (mut j, mut o) = (Joint::default(), vec![]);
            j.feed(&stream(0, 200), 0, &mut o).unwrap();
            let written = o.len();
            j.join();
            j.feed(&stream(next, 200), 20_000, &mut o).unwrap();
            let l = ids(&o);
            if next < 500 {
                // Nothing twice and nothing missing, but for what was cut in the middle of a packet.
                assert!(l.windows(2).all(|w| (0..=1).contains(&(w[1] - w[0]))), "{next}");
                let c = clocks(&o);
                assert!(c.windows(2).all(|w| w[1] - w[0] == 3600), "{next}");
            } else {
                assert_eq!(l[written / P], 500);
                assert!(clocks(&o).windows(2).all(|w| w[1] - w[0] <= 7200));
            }
            assert!((j.between.unwrap() - between).abs() <= 40, "{:?}", j.between);
        }
    }

    #[test]
    fn another_clock_and_a_round() {
        let (mut j, mut o) = (Joint::default(), vec![]);
        // The clock begins again at 0 after 2^33.
        j.feed(&stream(ROUND / 3600 - 50, 100), 0, &mut o).unwrap();
        assert!(j.seconds() > 3.9 && j.seconds() < 4.1);
        j.join();
        j.feed(&stream(1_000_000, 100), 5000, &mut o).unwrap();
        assert!(j.seconds() > 7.9 && j.seconds() < 8.2 && j.between.is_none(), "{} {:?}", j.seconds(), j.between);
        // It jumps in the middle of a connection.
        j.feed(&stream(5, 100), 0, &mut o).unwrap();
        assert!(j.seconds() > 11.9 && j.seconds() < 12.3);
    }

    #[test]
    fn going_on_with_a_file() {
        let mut o = vec![];
        let mut j = Joint::default();
        j.feed(&stream(0, 300), 0, &mut o).unwrap();
        let mut j = Joint::after(&o[..P * 100], &o[o.len() - P * 100..]);
        assert!((j.seconds() - 12.).abs() < 0.2, "{}", j.seconds());
        j.feed(&stream(290, 300), 3000, &mut o).unwrap();
        assert!(clocks(&o).windows(2).all(|w| w[1] - w[0] == 3600));
        assert!((j.seconds() - 23.6).abs() < 0.2);
    }

    #[test]
    fn rubbish_does_no_harm() {
        let (mut j, mut o) = (Joint::default(), vec![]);
        let mut s = stream(0, 50);
        s.splice(P * 20..P * 20, [1, 2, 3]);
        j.feed(&s, 0, &mut o).unwrap();
        assert_eq!(ids(&o).len(), o.len() / P);
        assert!(o.len() >= P * 146);
        for bad in [&[0x47u8; 5000][..], &[0; 5000], &[0xff; 5000], b"#EXT", b""] {
            let (mut j, mut o) = (Joint::default(), vec![]);
            j.feed(bad, 0, &mut o).unwrap();
            j.join();
            j.feed(bad, 9, &mut o).unwrap();
            j.finish(&mut o).unwrap();
        }
        let (mut j, mut o) = (Joint::default(), vec![]);
        j.feed(&[7; 600], 0, &mut o).unwrap();
        assert!(!j.is_ts() && o.len() == 600);
    }
}
