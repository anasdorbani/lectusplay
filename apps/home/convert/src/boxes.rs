//! Reading the stream of an mp4 in fragments, as ffmpeg writes it, and writing pieces of it anew. Times are whole numbers on the scale of their track.

use std::io::{self, Read};

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Track {
    pub id: u32,
    pub video: bool,
    pub scale: i64,
    /// "avc1", "hvc1", "mp4a", "ac-3", "ec-3", ".mp3"
    pub codec: String,
    /// avcC, hvcC or the settings of AAC, for ts and for a picture that comes from another encoder.
    pub setup: Vec<u8>,
    /// What an edit list takes off at the front.
    pub shift: i64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Sample {
    /// When it is seen or heard.
    pub at: i64,
    pub long: i64,
    pub key: bool,
    pub data: Vec<u8>,
}

pub(crate) enum Part {
    /// The head of the file, and its tracks.
    Head(Vec<u8>, Vec<Track>),
    /// Samples of each track, in the order of the file.
    Samples(Vec<(u32, Vec<Sample>)>),
}

fn n32(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?))
}
fn n64(b: &[u8], at: usize) -> Option<i64> {
    Some(i64::from_be_bytes(b.get(at..at + 8)?.try_into().ok()?))
}

/// The boxes in `b`: name and inside.
fn boxes(mut b: &[u8]) -> impl Iterator<Item = (&[u8], &[u8])> {
    std::iter::from_fn(move || {
        let n = n32(b, 0)? as usize;
        let n = if n == 0 { b.len() } else { n };
        let (one, rest) = b.split_at_checked(n)?;
        b = rest;
        Some((one.get(4..8)?, one.get(8..)?))
    })
}
fn find<'a>(b: &'a [u8], path: &[&[u8; 4]]) -> Option<&'a [u8]> {
    path.iter().try_fold(b, |b, name| boxes(b).find(|(t, _)| t == name).map(|x| x.1))
}

pub(crate) struct Reader<R> {
    r: R,
    head: Vec<u8>,
    tracks: Vec<Track>,
    moof: Option<(Vec<u8>, usize)>,
}

/// No fragment is larger than this: it holds a fifth of a second, or one picture.
const LARGEST: usize = 512 << 20;

impl<R: Read> Reader<R> {
    pub fn new(r: R) -> Self {
        Reader { r, head: vec![], tracks: vec![], moof: None }
    }
    /// None at the end.
    pub fn next(&mut self) -> io::Result<Option<Part>> {
        let bad = || io::Error::from(io::ErrorKind::InvalidData);
        loop {
            let mut h = [0; 8];
            let mut n = 0;
            while n < 8 {
                match self.r.read(&mut h[n..])? {
                    0 if n == 0 => return Ok(None),
                    0 => return Err(io::ErrorKind::UnexpectedEof.into()),
                    k => n += k,
                }
            }
            let mut long = u32::from_be_bytes([h[0], h[1], h[2], h[3]]) as usize;
            let mut whole = h.to_vec();
            if long == 1 {
                let mut l = [0; 8];
                self.r.read_exact(&mut l)?;
                whole.extend(l);
                long = usize::try_from(u64::from_be_bytes(l)).map_err(|_| bad())?;
            }
            if long < whole.len() || long > LARGEST {
                return Err(bad());
            }
            let head = whole.len();
            let more = (long - head) as u64;
            if (&mut self.r).take(more).read_to_end(&mut whole)? as u64 != more {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            match &h[4..] {
                b"ftyp" => self.head = whole,
                b"moov" => {
                    self.tracks = boxes(&whole[8..]).filter(|b| b.0 == b"trak").filter_map(|b| track(b.1)).collect();
                    let mut all = std::mem::take(&mut self.head);
                    all.extend(without_edits(&whole));
                    return Ok(Some(Part::Head(all, self.tracks.clone())));
                }
                b"moof" => self.moof = Some((whole, head)),
                b"mdat" => {
                    let Some((moof, inside)) = self.moof.take() else { continue };
                    return Ok(Some(Part::Samples(self.samples(&moof, inside, &whole).ok_or_else(bad)?)));
                }
                _ => {}
            }
        }
    }

    /// Places in the data are counted from the begin of the moof.
    fn samples(&self, moof: &[u8], inside: usize, mdat: &[u8]) -> Option<Vec<(u32, Vec<Sample>)>> {
        let mut all = vec![];
        for (_, b) in boxes(&moof[inside..]).filter(|b| b.0 == b"traf") {
            let h = find(b, &[b"tfhd"])?;
            let (flags, id) = (n32(h, 0)? & 0xff_ffff, n32(h, 4)?);
            let mut at = 8 + if flags & 1 != 0 { 8 } else { 0 } + if flags & 2 != 0 { 4 } else { 0 };
            let mut given = |bit| -> Option<u32> {
                if flags & bit == 0 {
                    return Some(0);
                }
                at += 4;
                n32(h, at - 4)
            };
            let (long, size, mark) = (given(8)?, given(16)?, given(32)?);
            let t = find(b, &[b"tfdt"])?;
            let mut now = if t[0] == 0 { n32(t, 4)? as i64 } else { n64(t, 4)? };
            let shift = self.tracks.iter().find(|t| t.id == id).map_or(0, |t| t.shift);
            let mut l = vec![];
            for (_, r) in boxes(b).filter(|b| b.0 == b"trun") {
                let (flags, count) = (n32(r, 0)?, n32(r, 4)?);
                let mut at = 8;
                let mut one = || {
                    at += 4;
                    n32(r, at - 4)
                };
                let mut place = if flags & 1 != 0 { usize::try_from((one()? as i32 as i64) - moof.len() as i64).ok()? } else { 8 };
                let first = if flags & 4 != 0 { Some(one()?) } else { None };
                for n in 0..count {
                    let long = if flags & 0x100 != 0 { one()? } else { long };
                    let size = if flags & 0x200 != 0 { one()? } else { size } as usize;
                    let mark = if flags & 0x400 != 0 { one()? } else { first.filter(|_| n == 0).unwrap_or(mark) };
                    let later = if flags & 0x800 != 0 { one()? as i32 as i64 } else { 0 };
                    l.push(Sample { at: now + later - shift, long: long as i64, key: mark & 0x1_0000 == 0, data: mdat.get(place..place.checked_add(size)?)?.to_vec() });
                    place += size;
                    now += long as i64;
                }
            }
            all.push((id, l));
        }
        Some(all)
    }
}

fn track(b: &[u8]) -> Option<Track> {
    let h = find(b, &[b"tkhd"])?;
    let id = n32(h, if h.first()? == &1 { 20 } else { 12 })?;
    let h = find(b, &[b"mdia", b"mdhd"])?;
    let scale = n32(h, if h.first()? == &1 { 20 } else { 12 })? as i64;
    let video = find(b, &[b"mdia", b"hdlr"])?.get(8..12)? == b"vide";
    let (name, entry) = boxes(find(b, &[b"mdia", b"minf", b"stbl", b"stsd"])?.get(8..)?).next()?;
    let codec = String::from_utf8_lossy(name).into_owned();
    let inside = entry.get(if video { 78 } else { 28 }..).unwrap_or(&[]);
    let setup = boxes(inside).find(|(t, _)| [b"avcC", b"hvcC", b"esds"].iter().any(|x| t == x)).map(|(t, x)| if t == b"esds" { aac(x) } else { x.to_vec() }).unwrap_or_default();
    // An empty edit puts something in front, a real one takes something off.
    let shift = find(b, &[b"edts", b"elst"]).map_or(0, |e| {
        let wide = e.first() == Some(&1);
        let count = n32(e, 4).unwrap_or(0).min(4) as usize;
        (0..count).filter_map(|n| if wide { n64(e, 8 + n * 20 + 8) } else { n32(e, 8 + n * 12 + 4).map(|x| x as i32 as i64) }).find(|x| *x >= 0).unwrap_or(0)
    });
    (scale > 0).then_some(Track { id, video, scale, codec, setup, shift })
}

/// The settings of AAC lie in a few boxes of another kind.
fn aac(b: &[u8]) -> Vec<u8> {
    let mut at = 4;
    while let Some(&tag) = b.get(at) {
        at += 1;
        let mut long = 0;
        while let Some(&x) = b.get(at) {
            at += 1;
            long = long << 7 | (x & 0x7f) as usize;
            if x & 0x80 == 0 {
                break;
            }
        }
        match tag {
            3 => at += 3,
            4 => at += 13,
            5 => return b.get(at..at + long).unwrap_or(&[]).to_vec(),
            _ => at += long,
        }
    }
    vec![]
}

/// The times in the pieces are the real ones, so no edit list may move them.
fn without_edits(moov: &[u8]) -> Vec<u8> {
    let mut o = vec![];
    for (name, b) in boxes(&moov[8..]) {
        if name == b"trak" {
            let l: Vec<u8> = boxes(b).filter(|x| x.0 != b"edts").flat_map(|(t, x)| wrap(t, x)).collect();
            o.extend(wrap(b"trak", &l));
        } else {
            o.extend(wrap(name, b));
        }
    }
    wrap(b"moov", &o)
}

fn wrap(name: &[u8], b: &[u8]) -> Vec<u8> {
    let mut o = ((b.len() + 8) as u32).to_be_bytes().to_vec();
    o.extend(name);
    o.extend(b);
    o
}

/// The order in which pictures are decoded gets times of its own: those of the pictures themselves, sorted. So the end of a piece is always the begin of the next one, whichever run of ffmpeg made it.
pub(crate) fn clocked(l: &[Sample], next: Option<i64>) -> Vec<(i64, i64)> {
    let mut t: Vec<i64> = l.iter().map(|s| s.at).collect();
    t.sort_unstable();
    let usual = l.last().map_or(0, |s| s.long);
    (0..t.len()).map(|n| (t[n], t.get(n + 1).copied().or(next).map_or(usual, |x| (x - t[n]).max(0)))).collect()
}

/// One piece: the tracks with their samples, where the video goes on, and where the piece begins.
/// Everything is seen `front` later (in 1/90000 seconds): so no picture has to be decoded after it is seen, which some players take for a delay of the picture.
pub(crate) fn piece(number: u32, front: i64, tracks: &[(&Track, &[Sample], Option<i64>, i64)]) -> Vec<u8> {
    let mut trafs: Vec<(Vec<u8>, usize)> = vec![];
    for (t, l, next, from) in tracks {
        let mut b = wrap(b"tfhd", &[&0x02_0000u32.to_be_bytes()[..], &t.id.to_be_bytes()].concat());
        let times = if t.video { clocked(l, *next) } else { l.iter().map(|s| (s.at, s.long)).collect() };
        let front = front * t.scale / 90_000;
        let start = (times.first().map_or(*from, |x| x.0) + if t.video { 0 } else { front }).max(0);
        b.extend(wrap(b"tfdt", &[&[1, 0, 0, 0][..], &start.to_be_bytes()].concat()));
        let mut r = 0x0100_0f01u32.to_be_bytes().to_vec();
        r.extend((l.len() as u32).to_be_bytes());
        r.extend([0; 4]);
        for (s, (at, long)) in l.iter().zip(&times) {
            r.extend((*long as u32).to_be_bytes());
            r.extend((s.data.len() as u32).to_be_bytes());
            r.extend(if s.key { 0x0200_0000u32 } else { 0x0101_0000 }.to_be_bytes());
            r.extend(((s.at - at + if t.video { front } else { 0 }) as i32).to_be_bytes());
        }
        let place = b.len() + 8 + 8;
        b.extend(wrap(b"trun", &r));
        trafs.push((b, place));
    }
    let mfhd = wrap(b"mfhd", &[[0; 4], (number + 1).to_be_bytes()].concat());
    let head = 8 + mfhd.len() + trafs.iter().map(|t| t.0.len() + 8).sum::<usize>();
    let mut moof = mfhd;
    let mut data = head + 8;
    for ((mut b, place), (_, l, ..)) in trafs.into_iter().zip(tracks) {
        b[place..place + 4].copy_from_slice(&(data as u32).to_be_bytes());
        data += l.iter().map(|s| s.data.len()).sum::<usize>();
        moof.extend(wrap(b"traf", &b));
    }
    let mut o = wrap(b"styp", b"msdh\0\0\0\0msdhmsix");
    o.extend(wrap(b"moof", &moof));
    o.extend(((data - head) as u32).to_be_bytes());
    o.extend(b"mdat");
    for (_, l, ..) in tracks {
        l.iter().for_each(|s| o.extend(&s.data));
    }
    o
}

/// What stands at the front of a picture so that it can be decoded alone (SPS, PPS and for HEVC the VPS).
pub(crate) fn heads(t: &Track) -> Vec<Vec<u8>> {
    let b = &t.setup;
    let mut l = vec![];
    let mut take = |at: &mut usize| -> Option<()> {
        let n = u16::from_be_bytes([*b.get(*at)?, *b.get(*at + 1)?]) as usize;
        l.push(b.get(*at + 2..*at + 2 + n)?.to_vec());
        *at += 2 + n;
        Some(())
    };
    let mut go = || -> Option<()> {
        if t.codec.starts_with("avc") {
            let mut at = 6;
            (0..b.get(5)? & 31).try_for_each(|_| take(&mut at))?;
            let n = *b.get(at)?;
            at += 1;
            (0..n).try_for_each(|_| take(&mut at))
        } else {
            let mut at = 23;
            for _ in 0..*b.get(22)? {
                let n = u16::from_be_bytes([*b.get(at + 1)?, *b.get(at + 2)?]);
                at += 3;
                (0..n).try_for_each(|_| take(&mut at))?;
            }
            Some(())
        }
    };
    let _ = go();
    l
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn there_and_back() {
        let t = Track { id: 1, video: true, scale: 90000, codec: "avc1".into(), ..Track::default() };
        let a = Track { id: 2, scale: 48000, codec: "mp4a".into(), ..Track::default() };
        let s = |at, key, d: &[u8]| Sample { at, long: 10, key, data: d.to_vec() };
        let v = [s(100, true, b"key"), s(130, false, b"last"), s(110, false, b"b"), s(120, false, b"bb")];
        let au = [s(5, true, b"xyz"), s(15, true, b"w")];
        let p = piece(3, 0, &[(&t, &v, Some(145), 100), (&a, &au, None, 0)]);
        let mut r = Reader::new(&p[..]);
        let Some(Part::Samples(l)) = r.next().unwrap() else { panic!() };
        assert_eq!(l[0].1.iter().map(|s| (s.at, s.key, s.data.clone())).collect::<Vec<_>>(), v.iter().map(|s| (s.at, s.key, s.data.clone())).collect::<Vec<_>>());
        assert_eq!(l[0].1[3].long, 15);
        assert_eq!(l[1].1, au);
        assert!(r.next().unwrap().is_none());
        // Cut off anywhere, it is an error and nothing worse.
        for n in 1..p.len() {
            let mut r = Reader::new(&p[..n]);
            while let Ok(Some(_)) = r.next() {}
        }
    }
}
