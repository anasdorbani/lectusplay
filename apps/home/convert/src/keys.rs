//! Where the key frames of a film are, for pieces that begin at them. Files of today have a list of them, which is read here itself: that takes a moment even for the largest film, where ffprobe would read all of it.

use crate::cut::CLOCK;
use crate::tools::{command, complaints, input, pour, run};
use crate::{Inside, Tools, net};
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::Path;
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Keys {
    /// All, on the clock of the plan, counted from the begin of the film.
    At(Vec<i64>),
    /// Not all are known, but at least every few seconds there is one.
    Often,
}

/// None: they are too far apart, or nobody can say where they are.
pub(crate) fn keys(t: &Tools, path: &Path, i: &Inside) -> Option<Keys> {
    let end = i.ms as i64 * CLOCK / 1000;
    let listed = match i.container.as_str() {
        "matroska" | "webm" => cues(path),
        "mp4" => table(path),
        _ => None,
    };
    if let Some(l) = listed.filter(|l| !l.is_empty()) {
        let from = begins(t, path)?;
        let mut l: Vec<i64> = l.into_iter().map(|k| k - from).collect();
        l.sort_unstable();
        l.dedup();
        if apart(&l, end) <= 40 * CLOCK {
            return Some(Keys::At(l));
        }
    }
    scan(t, path, i, Duration::from_secs(5))
}

fn apart(l: &[i64], end: i64) -> i64 {
    l.windows(2).map(|w| w[1] - w[0]).chain(l.first().copied()).chain(l.last().map(|x| end - x)).max().unwrap_or(i64::MAX)
}

/// What ffmpeg takes for the begin of the file.
pub(crate) fn begins(t: &Tools, path: &Path) -> Option<i64> {
    let limit = Duration::from_secs(20);
    let s: f64 = match &t.ffprobe {
        Some(p) => {
            let o = run(command(p, false).args(["-v", "error", "-show_entries", "format=start_time", "-of", "csv=p=0"]).args(input(path)), limit, 1 << 16, &|| false).ok()?;
            String::from_utf8_lossy(&o.out).trim().parse().unwrap_or(0.)
        }
        None => {
            let mut held = crate::tools::begin(command(&t.ffmpeg, false).args(["-hide_banner", "-nostdin"]).args(input(path))).ok()?;
            let s = complaints(held.0.stderr.take()?).recv_timeout(limit).ok()?;
            s.split("start: ").nth(1).and_then(|x| x.split(',').next()?.trim().parse().ok()).unwrap_or(0.)
        }
    };
    Some((s * CLOCK as f64).round() as i64)
}

/// Reads through the file, for as long as somebody would wait.
fn scan(t: &Tools, path: &Path, i: &Inside, limit: Duration) -> Option<Keys> {
    let p = t.ffprobe.as_ref()?;
    let from = begins(t, path)?;
    let mut c = command(p, false);
    c.args(["-v", "error", "-select_streams", &i.picture()?.index.to_string(), "-show_entries", "packet=pts_time,flags", "-of", "csv=p=0"]).args(input(path));
    let (mut all, mut rest, until) = (vec![], Vec::new(), Instant::now() + limit);
    let mut last = 0;
    let whole = pour(&mut c, limit + Duration::from_secs(5), &|| Instant::now() > until, &mut |b| {
        rest.extend_from_slice(b);
        while let Some(n) = rest.iter().position(|x| *x == b'\n') {
            let l: Vec<u8> = rest.drain(..=n).collect();
            let l = String::from_utf8_lossy(&l);
            let mut f = l.trim().split(',');
            if let Some(at) = f.next().and_then(|x| x.parse::<f64>().ok()).map(|x| (x * CLOCK as f64).round() as i64 - from) {
                last = last.max(at);
                if f.next().is_some_and(|x| x.starts_with('K')) {
                    all.push(at);
                }
            }
        }
        Ok(())
    })
    .is_ok();
    all.sort_unstable();
    all.dedup();
    let end = if whole { i.ms as i64 * CLOCK / 1000 } else { last };
    match apart(&all, end) {
        a if whole && a <= 40 * CLOCK => Some(Keys::At(all)),
        a if a <= 7 * CLOCK / 2 && all.len() > 10 => Some(Keys::Often),
        _ => None,
    }
}

// ---- Matroska

pub(crate) struct Ebml<R> {
    pub r: R,
}
impl<R: Read + Seek> Ebml<R> {
    fn number(&mut self, keep: bool) -> Option<u64> {
        let mut b = [0; 1];
        self.r.read_exact(&mut b).ok()?;
        let more = b[0].leading_zeros() as usize;
        if more > 7 {
            return None;
        }
        let mut v = if keep { b[0] as u64 } else { b[0] as u64 & (0x7f >> more) };
        let mut all = !keep && v == 0x7f >> more;
        for _ in 0..more {
            self.r.read_exact(&mut b).ok()?;
            v = v << 8 | b[0] as u64;
            all &= b[0] == 0xff;
        }
        Some(if all { u64::MAX } else { v })
    }
    /// The next part: its name, where its inside begins, and how long that is.
    pub fn head(&mut self) -> Option<(u64, u64, u64)> {
        let id = self.number(true)?;
        let long = self.number(false)?;
        Some((id, self.r.stream_position().ok()?, long))
    }
    pub fn inside(&mut self, long: u64) -> Option<Vec<u8>> {
        if long > 64 << 20 {
            return None;
        }
        let mut b = vec![0; long as usize];
        self.r.read_exact(&mut b).ok()?;
        Some(b)
    }
}
/// The parts of a small one that is in memory.
pub(crate) fn parts(b: &[u8]) -> Vec<(u64, &[u8])> {
    let mut e = Ebml { r: std::io::Cursor::new(b) };
    let mut l = vec![];
    while let Some((id, at, long)) = e.head() {
        let Some(x) = b.get(at as usize..(at.saturating_add(long)).min(b.len() as u64) as usize) else { break };
        l.push((id, x));
        e.r.set_position(at.saturating_add(long));
    }
    l
}
pub(crate) fn whole(b: &[u8]) -> u64 {
    b.iter().take(8).fold(0, |a, x| a << 8 | *x as u64)
}

fn cues(path: &Path) -> Option<Vec<i64>> {
    let mut e = Ebml { r: BufReader::new(net::open(path).ok()?) };
    let (id, at, long) = e.head()?;
    if id != 0x1A45_DFA3 {
        return None;
    }
    e.r.seek(SeekFrom::Start(at + long)).ok()?;
    let (id, segment, _) = e.head()?;
    if id != 0x1853_8067 {
        return None;
    }
    let (mut scale, mut track, mut found, mut lists) = (1_000_000, None, None, vec![]);
    for _ in 0..64 {
        let Some((id, at, long)) = e.head() else { break };
        match id {
            // SeekHead: where the others are.
            0x114D_9B74 => {
                for (_, s) in parts(&e.inside(long)?).iter().filter(|p| p.0 == 0x4DBB) {
                    let p = parts(s);
                    let get = |id| p.iter().find(|x| x.0 == id).map(|x| whole(x.1));
                    if let (Some(name), Some(place)) = (get(0x53AB), get(0x53AC)) {
                        lists.push((name, segment.saturating_add(place)));
                    }
                }
            }
            0x1549_A966 => scale = parts(&e.inside(long)?).iter().find(|p| p.0 == 0x2A_D7B1).map_or(scale, |p| whole(p.1)),
            0x1654_AE6B => {
                for (_, t) in parts(&e.inside(long)?).iter().filter(|p| p.0 == 0xAE) {
                    let p = parts(t);
                    let get = |id| p.iter().find(|x| x.0 == id).map(|x| whole(x.1));
                    if get(0x83) == Some(1) && track.is_none() {
                        track = get(0xD7);
                    }
                }
            }
            0x1C53_BB6B => {
                found = Some(e.inside(long)?);
                break;
            }
            // The film itself begins.
            0x1F43_B675 => break,
            _ => {}
        }
        if long == u64::MAX || e.r.seek(SeekFrom::Start(at.checked_add(long)?)).is_err() {
            break;
        }
    }
    let track = track?;
    let b = match found {
        Some(b) => b,
        None => {
            e.r.seek(SeekFrom::Start(lists.iter().find(|l| l.0 == 0x1C53_BB6B)?.1)).ok()?;
            let (id, _, long) = e.head()?;
            if id != 0x1C53_BB6B {
                return None;
            }
            e.inside(long)?
        }
    };
    let mut l = vec![];
    for (_, c) in parts(&b).iter().filter(|p| p.0 == 0xBB) {
        let c = parts(c);
        let ours = c.iter().filter(|p| p.0 == 0xB7).any(|p| parts(p.1).iter().any(|x| x.0 == 0xF7 && whole(x.1) == track));
        if let (true, Some(t)) = (ours, c.iter().find(|p| p.0 == 0xB3)) {
            l.push((whole(t.1) as i128 * scale as i128 * CLOCK as i128 / 1_000_000_000) as i64);
        }
    }
    Some(l)
}

// ---- mp4

pub(crate) fn n32(b: &[u8], at: usize) -> Option<i64> {
    Some(u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?) as i64)
}
pub(crate) fn n64(b: &[u8], at: usize) -> Option<i64> {
    Some(i64::from_be_bytes(b.get(at..at + 8)?.try_into().ok()?))
}
pub(crate) fn find<'a>(b: &'a [u8], path: &[&[u8; 4]]) -> Option<&'a [u8]> {
    path.iter().try_fold(b, |b, name| all(b, name).into_iter().next())
}
pub(crate) fn all<'a>(mut b: &'a [u8], name: &[u8; 4]) -> Vec<&'a [u8]> {
    let mut l = vec![];
    while let Some(n) = n32(b, 0) {
        let Some((one, rest)) = b.split_at_checked(n as usize) else { break };
        if one.len() < 8 {
            break;
        }
        if &one[4..8] == name {
            l.push(&one[8..]);
        }
        b = rest;
    }
    l
}

/// What an mp4 says of itself, without the box around it.
pub(crate) fn moov(path: &Path) -> Option<Vec<u8>> {
    let mut f = net::open(path).ok()?;
    let mut at = 0u64;
    loop {
        f.seek(SeekFrom::Start(at)).ok()?;
        let mut h = [0; 16];
        f.read_exact(&mut h[..8]).ok()?;
        let mut long = u32::from_be_bytes([h[0], h[1], h[2], h[3]]) as u64;
        let mut head = 8;
        if long == 1 {
            f.read_exact(&mut h[8..]).ok()?;
            long = n64(&h, 8)? as u64;
            head = 16;
        }
        if &h[4..8] == b"moov" {
            if long > 256 << 20 {
                return None;
            }
            let mut b = vec![];
            f.take(long.checked_sub(head)?).read_to_end(&mut b).ok()?;
            return Some(b);
        }
        if long < head {
            return None;
        }
        at = at.checked_add(long)?;
    }
}

fn table(path: &Path) -> Option<Vec<i64>> {
    let moov = moov(path)?;
    let t = all(&moov, b"trak").into_iter().find(|t| find(t, &[b"mdia", b"hdlr"]).and_then(|h| h.get(8..12)) == Some(b"vide"))?;
    let scale = |h: &[u8]| n32(h, if h.first()? == &1 { 20 } else { 12 }).filter(|x| *x > 0);
    let own = scale(find(t, &[b"mdia", b"mdhd"])?)?;
    let film = scale(find(&moov, &[b"mvhd"])?)?;
    // What the edit list puts in front and takes away.
    let mut shift = 0;
    if let Some(e) = find(t, &[b"edts", b"elst"]) {
        let wide = e.first() == Some(&1);
        for n in 0..n32(e, 4)?.min(1000) as usize {
            let (long, from) = if wide { (n64(e, 8 + n * 20)?, n64(e, 16 + n * 20)?) } else { (n32(e, 8 + n * 12)?, n32(e, 12 + n * 12)? as i32 as i64) };
            if from >= 0 {
                shift -= from;
                break;
            }
            shift += (long as i128 * own as i128 / film as i128) as i64;
        }
    }
    let s = find(t, &[b"mdia", b"minf", b"stbl"])?;
    let runs = |b: &[u8]| -> Vec<(i64, i64)> { (0..n32(b, 4).unwrap_or(0) as usize).map_while(|n| Some((n32(b, 8 + n * 8)?, n32(b, 12 + n * 8)?))).collect() };
    let times = runs(find(s, &[b"stts"])?);
    let later = find(s, &[b"ctts"]).map(runs).unwrap_or_default();
    let Some(marks) = find(s, &[b"stss"]) else {
        // Every picture is one: one a second is enough. A file in fragments has no list at all.
        let end: i64 = times.iter().map(|x| x.0 * x.1).sum();
        return (end > 0).then(std::vec::Vec::new);
    };
    let marks: Vec<i64> = (0..n32(marks, 4)? as usize).map_while(|n| n32(marks, 8 + n * 4)).map(|n| n - 1).collect();
    let mut l = vec![];
    let (mut t, mut c) = (times.iter().copied(), later.iter().copied());
    // Where the run at hand begins: its first sample and time.
    let (mut run, mut from, mut at) = (t.next()?, 0, 0);
    let (mut off, mut offs) = (c.next().unwrap_or((i64::MAX, 0)), 0i64);
    for k in marks {
        while k >= from + run.0 {
            from += run.0;
            at += run.0 * run.1;
            match t.next() {
                Some(r) => run = r,
                None => return Some(l),
            }
        }
        while k >= offs.saturating_add(off.0) {
            offs += off.0;
            off = c.next().unwrap_or((i64::MAX, 0));
        }
        let x = at + (k - from) * run.1 + off.1 as i32 as i64 + shift;
        l.push((x as i128 * CLOCK as i128 / own as i128) as i64);
    }
    Some(l)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn strange_files_have_no_list() {
        let d = std::env::temp_dir().join(format!("keys-{}", std::process::id()));
        let mut x = 7u32;
        for n in 0..300 {
            let mut b: Vec<u8> = (0..400)
                .map(|_| {
                    x = x.wrapping_mul(1_103_515_245).wrapping_add(12345);
                    (x >> 16) as u8
                })
                .collect();
            if n % 2 == 0 {
                b[..4].copy_from_slice(&[0x1a, 0x45, 0xdf, 0xa3]);
                b[4] = 0x80;
                b[5..9].copy_from_slice(&[0x18, 0x53, 0x80, 0x67]);
            } else {
                b[..8].copy_from_slice(b"\0\0\x01\x80moov");
            }
            std::fs::write(&d, &b).unwrap();
            let _ = (cues(&d), table(&d));
        }
        let _ = std::fs::remove_file(d);
    }
}
