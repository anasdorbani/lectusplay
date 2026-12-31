//! Pieces as MPEG-TS, for devices that do not take mp4. The counters of its packets begin at 0 in every piece and end there, so pieces of different runs follow each other as one stream.

use crate::boxes::{Sample, Track, clocked, heads};

const PMT: u16 = 0x1000;
/// The stream begins at 10 seconds: what is decoded before it is seen needs times below.
pub(crate) const FRONT: i64 = 900_000;
/// Pictures are decoded this much before they are seen, in 1/90000 seconds. It is more than any order of pictures needs.
const AHEAD: i64 = 27_000;

fn crc(b: &[u8]) -> u32 {
    b.iter().fold(u32::MAX, |c, x| (0..8).fold(c ^ (*x as u32) << 24, |c, _| c << 1 ^ if c >> 31 == 1 { 0x04c1_1db7 } else { 0 }))
}

struct Out {
    o: Vec<u8>,
    count: [u8; 4],
}

impl Out {
    fn head(&mut self, pid: u16, slot: usize, first: bool, more: bool) {
        self.o.extend([0x47, (first as u8) << 6 | (pid >> 8) as u8, pid as u8, if more { 0x30 } else { 0x10 } | self.count[slot]]);
        self.count[slot] = (self.count[slot] + 1) & 15;
    }
    fn table(&mut self, pid: u16, slot: usize, b: &[u8]) {
        self.head(pid, slot, true, false);
        let at = self.o.len();
        self.o.push(0);
        self.o.extend(b);
        self.o.extend(crc(b).to_be_bytes());
        self.o.resize(at + 184, 0xff);
    }
    /// One sample in packets. `even`: so many more that the counter ends at 0.
    fn pes(&mut self, pid: u16, slot: usize, b: &[u8], clock: Option<i64>, key: bool, even: bool) {
        let mut left = b;
        let mut first = true;
        // How many packets it takes at the least, and how many there shall be.
        let need = |n: usize, first: bool| (n + if first && clock.is_some() { 8 } else { 0 }).div_ceil(184);
        let mut packets = need(left.len(), true);
        if even {
            packets += (16 - (self.count[slot] as usize + packets) % 16) % 16;
        }
        while !left.is_empty() {
            let clock = clock.filter(|_| first);
            let least = if clock.is_some() { 8 } else { 0 };
            // Spread over the packets that are left, the last ones hold a little.
            let mut n = left.len().min(184 - least);
            let after = packets.saturating_sub(1);
            if after > 0 && left.len() - n < after {
                n = left.len().saturating_sub(after).max(1);
            }
            let stuff = 184 - n;
            self.head(pid, slot, first, stuff > 0);
            if stuff > 0 {
                self.o.push(stuff as u8 - 1);
                if stuff > 1 {
                    let end = self.o.len() + stuff - 1;
                    self.o.push(if clock.is_some() { 0x10 } else { 0 } | if first && key { 0x40 } else { 0 });
                    if let Some(c) = clock {
                        let c = c.max(0) as u64 & 0x1_ffff_ffff;
                        self.o.extend([(c >> 25) as u8, (c >> 17) as u8, (c >> 9) as u8, (c >> 1) as u8, (c as u8 & 1) << 7 | 0x7e, 0]);
                    }
                    self.o.resize(end, 0xff);
                }
            }
            self.o.extend(&left[..n]);
            left = &left[n..];
            packets = after;
            first = false;
        }
    }
}

fn stamp(mark: u8, t: i64) -> [u8; 5] {
    let t = t as u64 & 0x1_ffff_ffff;
    [mark << 4 | (t >> 29) as u8 & 14 | 1, (t >> 22) as u8, (t >> 14) as u8 | 1, (t >> 7) as u8, (t << 1) as u8 | 1]
}

fn pes(stream: u8, at: i64, decode: Option<i64>, b: &[u8]) -> Vec<u8> {
    let head = if decode.is_some() { 10 } else { 5 };
    let long = if stream == 0xe0 || b.len() + head + 3 > 0xffff { 0 } else { (b.len() + head + 3) as u16 };
    let mut o = vec![0, 0, 1, stream, (long >> 8) as u8, long as u8, 0x84, if decode.is_some() { 0xc0 } else { 0x80 }, head as u8];
    o.extend(stamp(if decode.is_some() { 3 } else { 2 }, at));
    if let Some(d) = decode {
        o.extend(stamp(1, d));
    }
    o.extend(b);
    o
}

/// Pictures with a mark in front of each part instead of its size.
fn marked(t: &Track, s: &Sample, heads: &[Vec<u8>]) -> Vec<u8> {
    let hevc = !t.codec.starts_with("avc");
    let mut o = vec![0, 0, 0, 1];
    o.extend(if hevc { &[0x46, 1, 0x50][..] } else { &[9, 0xf0] });
    let mut put = |b: &[u8]| {
        o.extend([0, 0, 0, 1]);
        o.extend(b);
    };
    if s.key {
        heads.iter().for_each(|h| put(h));
    }
    let mut b = &s.data[..];
    while let Some((n, rest)) = b.split_at_checked(4) {
        let n = (u32::from_be_bytes([n[0], n[1], n[2], n[3]]) as usize).min(rest.len());
        let one = &rest[..n];
        // The mark at the begin of a picture is there already.
        let kind = one.first().map_or(0, |x| if hevc { x >> 1 & 63 } else { x & 31 });
        if n > 0 && kind != if hevc { 35 } else { 9 } {
            put(one);
        }
        b = &rest[n..];
    }
    o
}

/// The head that AAC has in such a stream.
fn adts(setup: &[u8], n: usize) -> [u8; 7] {
    let (a, b) = (setup.first().copied().unwrap_or(0x11), setup.get(1).copied().unwrap_or(0x90));
    let (kind, rate, channels) = ((a >> 3).clamp(1, 4), (a & 7) << 1 | b >> 7, b >> 3 & 15);
    let n = n + 7;
    [0xff, 0xf1, (kind - 1) << 6 | rate << 2 | channels >> 2, (channels & 3) << 6 | (n >> 11) as u8 & 3, (n >> 3) as u8, (n << 5) as u8 | 0x1f, 0xfc]
}

pub(crate) fn piece(tracks: &[(&Track, &[Sample], Option<i64>)]) -> Vec<u8> {
    let mut o = Out { o: vec![], count: [0; 4] };
    let pid = |n: usize| 0x100 + n as u16;
    let video = tracks.iter().position(|t| t.0.video);
    let mut b = vec![2, 0xb0, 0, 0, 1, 0xc1, 0, 0, 0xe0 | (pid(video.unwrap_or(0)) >> 8) as u8, pid(video.unwrap_or(0)) as u8, 0xf0, 0];
    for (n, (t, ..)) in tracks.iter().enumerate() {
        let (kind, more): (u8, &[u8]) = match t.codec.as_str() {
            "avc1" | "avc3" => (0x1b, &[]),
            "hvc1" | "hev1" => (0x24, &[5, 4, b'H', b'E', b'V', b'C']),
            "ac-3" => (0x81, &[5, 4, b'A', b'C', b'-', b'3']),
            "ec-3" => (0x87, &[5, 4, b'E', b'A', b'C', b'3']),
            ".mp3" => (3, &[]),
            "mp4a" if t.setup.is_empty() => (3, &[]),
            _ => (0x0f, &[]),
        };
        b.extend([kind, 0xe0 | (pid(n) >> 8) as u8, pid(n) as u8, 0xf0, more.len() as u8]);
        b.extend(more);
    }
    b[2] = (b.len() + 4 - 3) as u8;
    // Sixteen times, so their counters end at 0 as well: that is 6 KB.
    for _ in 0..16 {
        o.table(0, 2, &[0, 0xb0, 13, 0, 1, 0xc1, 0, 0, 0, 1, 0xe0 | (PMT >> 8) as u8, PMT as u8]);
        o.table(PMT, 3, &b);
    }
    // All samples by the time they are decoded.
    let mut l: Vec<(i64, usize, usize, i64)> = vec![];
    for (n, (t, s, next)) in tracks.iter().enumerate() {
        let times: Vec<i64> = if t.video { clocked(s, *next).iter().map(|x| x.0 - AHEAD * t.scale / 90000).collect() } else { s.iter().map(|s| s.at).collect() };
        l.extend(s.iter().zip(times).enumerate().map(|(k, (s, d))| {
            let to = |x: i64| x * 90000 / t.scale + FRONT;
            let at = to(s.at);
            (to(d).min(at), n, k, at)
        }));
    }
    // Sounds go a little earlier than their time, as the pictures do.
    l.sort_by_key(|x| (if tracks[x.1].0.video { x.0 } else { x.0 - AHEAD }, x.1, x.2));
    let heads: Vec<Vec<Vec<u8>>> = tracks.iter().map(|t| if t.0.video { heads(t.0) } else { vec![] }).collect();
    let timer = video.unwrap_or(0);
    for (decode, n, k, at) in l {
        let (t, s, _) = tracks[n];
        let last = k + 1 == s.len();
        let s = &s[k];
        let whole = if t.video {
            pes(0xe0, at, Some(decode), &marked(t, s, &heads[n]))
        } else if t.codec == "mp4a" && !t.setup.is_empty() {
            pes(0xc0, at, None, &[&adts(&t.setup, s.data.len())[..], &s.data].concat())
        } else {
            pes(if matches!(t.codec.as_str(), "ac-3" | "ec-3") { 0xbd } else { 0xc0 }, at, None, &s.data)
        };
        o.pes(pid(n), n, &whole, (n == timer).then_some(decode - AHEAD), s.key, last);
    }
    o.o
}

/// All times of a piece later by `by`, in 1/90000 seconds: for the second file of a film that goes out as one stream.
pub fn later(b: &mut [u8], by: i64) {
    let add = |t: u64| t.wrapping_add(by as u64) & 0x1_ffff_ffff;
    for p in b.as_chunks_mut::<188>().0 {
        let (first, more, data) = (p[1] & 0x40 != 0, p[3] & 0x20 != 0, p[3] & 0x10 != 0);
        let mut at = 4;
        if more {
            if p[4] >= 7 && p[5] & 0x10 != 0 {
                let c = add((p[6] as u64) << 25 | (p[7] as u64) << 17 | (p[8] as u64) << 9 | (p[9] as u64) << 1 | p[10] as u64 >> 7);
                (p[6], p[7], p[8], p[9], p[10]) = ((c >> 25) as u8, (c >> 17) as u8, (c >> 9) as u8, (c >> 1) as u8, (c as u8 & 1) << 7 | p[10] & 0x7f);
            }
            at = 5 + p[4] as usize;
        }
        // Only a PES has times, a table does not begin like one.
        let Some(h) = p.get_mut(at..).filter(|h| first && data && h.len() >= 14 && h[..3] == [0, 0, 1]) else { continue };
        for n in 0..(h[7] >> 6).saturating_sub(1) as usize {
            let Some(t) = h.get_mut(9 + n * 5..14 + n * 5) else { break };
            let had = (t[0] as u64 >> 1 & 7) << 30 | (t[1] as u64) << 22 | (t[2] as u64 >> 1) << 15 | (t[3] as u64) << 7 | t[4] as u64 >> 1;
            t.copy_from_slice(&stamp(t[0] >> 4, add(had) as i64));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn times_go_on() {
        let v = Track { id: 1, video: true, scale: 90000, codec: "avc1".into(), ..Track::default() };
        let a = Track { id: 2, scale: 48000, codec: "mp4a".into(), setup: vec![0x11, 0x90], ..Track::default() };
        let of = |by: i64| {
            let s: Vec<Sample> = (0..5).map(|n| Sample { at: by + n * 3600, long: 3600, key: n == 0, data: [&3000u32.to_be_bytes()[..], &vec![0x41; 3000]].concat() }).collect();
            let au: Vec<Sample> = (0..9).map(|n| Sample { at: by * 48 / 90 + n * 1024, long: 1024, key: true, data: vec![7; 300] }).collect();
            piece(&[(&v, &s, None), (&a, &au, None)])
        };
        let mut b = of(0);
        later(&mut b, 90000 * 3000);
        assert_eq!(b, of(90000 * 3000));
        // Whatever comes, nothing breaks.
        later(&mut (0..1000u32).map(|x| (x * 77) as u8).collect::<Vec<_>>(), -5);
    }
    #[test]
    fn counters_come_round() {
        let v = Track { id: 1, video: true, scale: 90000, codec: "avc1".into(), ..Track::default() };
        let a = Track { id: 2, scale: 48000, codec: "mp4a".into(), setup: vec![0x11, 0x90], ..Track::default() };
        for size in [1usize, 5, 150, 176, 184, 3000, 70000] {
            let s: Vec<Sample> = (0..5).map(|n| Sample { at: n * 3600, long: 3600, key: n == 0, data: [&(size as u32).to_be_bytes()[..], &vec![0x41; size]].concat() }).collect();
            let au: Vec<Sample> = (0..9).map(|n| Sample { at: n * 1024, long: 1024, key: true, data: vec![7; size.min(500)] }).collect();
            let p = piece(&[(&v, &s, None), (&a, &au, None)]);
            assert_eq!(p.len() % 188, 0);
            let mut next = std::collections::HashMap::new();
            for k in p.chunks(188) {
                assert_eq!(k[0], 0x47);
                let pid = (k[1] as u16 & 31) << 8 | k[2] as u16;
                let c = next.entry(pid).or_insert(0u8);
                assert_eq!(k[3] & 15, *c, "{pid} {size}");
                *c = (*c + 1) & 15;
                assert!(k[3] & 0x20 == 0 || k[4] <= 183);
            }
            assert!(next.len() == 4 && next.values().all(|c| *c == 0), "{size}: {next:?}");
        }
    }
}
