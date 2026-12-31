//! What a film or channel is made of, read from its first bytes: a browser plays a picture without its sound and says nothing, so this has to be known before.

use crate::records::{Json, map, number, text};

#[derive(Default, Clone, PartialEq, Debug)]
pub struct Sound {
    pub codec: String,
    pub lang: String,
    pub name: String,
    pub channels: u32,
}
#[derive(Default, Clone, PartialEq, Debug)]
pub struct Inside {
    /// `mkv`, `mp4` or `ts`.
    pub kind: &'static str,
    pub picture: String,
    pub sounds: Vec<Sound>,
    /// In milliseconds, 0 when it does not say.
    pub length: u64,
}
impl Inside {
    pub fn json(&self) -> Json {
        let l = self.sounds.iter().map(|s| map([("codec", text(&s.codec)), ("lang", text(&s.lang)), ("name", text(&s.name)), ("channels", number(s.channels))]));
        map([("kind", text(self.kind)), ("picture", text(&self.picture)), ("length", number(self.length)), ("sounds", Json::List(l.collect()))])
    }
}

pub enum Look {
    Done(Inside),
    /// Its facts begin there, and are that long.
    At(u64, u64),
    /// More of the beginning is needed.
    More,
    /// Something else, or broken.
    No,
}

pub fn look(b: &[u8]) -> Look {
    match b {
        [0x1a, 0x45, 0xdf, 0xa3, ..] => mkv(b),
        [_, _, _, _, b'f', b't', b'y', b'p', ..] => mp4(b),
        [0x47, ..] => ts(b),
        // As discs have it: four bytes more before each packet.
        [_, _, _, _, 0x47, ..] if b.get(196).is_none_or(|b| *b == 0x47) => ts(&b.as_chunks::<192>().0.iter().flat_map(|p| &p[4..]).copied().collect::<Vec<_>>()),
        _ => Look::No,
    }
}

// ---- Matroska and WebM

/// The number at the beginning, how long it is, and whether it says "unknown". An id keeps its first bit.
fn vint(b: &[u8], id: bool) -> Option<(u64, usize, bool)> {
    let n = b.first()?.leading_zeros() as usize + 1;
    if n > if id { 4 } else { 8 } || b.len() < n {
        return None;
    }
    let first = if id { b[0] } else { b[0] & (0xffu16 >> n) as u8 };
    let v = b[1..n].iter().fold(first as u64, |v, b| v << 8 | *b as u64);
    Some((v, n, !id && v == (1u64 << (7 * n)) - 1))
}
/// Its elements as far as they are there: id, what is in it, and whether that is all of it.
fn elements(mut b: &[u8]) -> impl Iterator<Item = (u64, &[u8], bool)> {
    std::iter::from_fn(move || {
        let (id, n, _) = vint(b, true)?;
        let (long, m, open) = vint(&b[n..], false)?;
        let rest = &b[n + m..];
        let end = if open { rest.len() } else { usize::try_from(long).ok()?.min(rest.len()) };
        let whole = !open && long <= rest.len() as u64;
        b = &rest[end..];
        Some((id, &rest[..end], whole))
    })
}
fn word(b: &[u8]) -> String {
    String::from_utf8_lossy(b).trim_end_matches('\0').chars().filter(|c| !c.is_control()).take(80).collect()
}
fn count(b: &[u8]) -> u64 {
    b.iter().take(8).fold(0, |v, b| v << 8 | *b as u64)
}

fn mkv(b: &[u8]) -> Look {
    let Some((_, segment, _)) = elements(b).find(|e| e.0 == 0x18538067) else { return Look::More };
    let (mut o, mut scale, mut long, mut had) = (Inside { kind: "mkv", ..Inside::default() }, 1_000_000u64, 0f64, false);
    for (id, e, whole) in elements(segment) {
        match id {
            0x1549a966 if whole => {
                for (id, e, _) in elements(e) {
                    match (id, e.len()) {
                        (0x2ad7b1, _) => scale = count(e),
                        (0x4489, 4) => long = f32::from_be_bytes(e.try_into().unwrap_or_default()) as f64,
                        (0x4489, 8) => long = f64::from_be_bytes(e.try_into().unwrap_or_default()),
                        _ => {}
                    }
                }
            }
            0x1654ae6b if whole => {
                had = true;
                elements(e).filter(|e| e.0 == 0xae).for_each(|e| track(e.1, &mut o));
            }
            // The film itself: what was not said before it is somewhere else.
            0x1f43b675 => break,
            _ => {}
        }
    }
    o.length = (long * scale as f64 / 1e6).clamp(0., 1e9) as u64;
    if had { Look::Done(o) } else { Look::More }
}
fn track(b: &[u8], o: &mut Inside) {
    let (mut kind, mut codec, mut s) = (0, String::new(), Sound { lang: "eng".into(), channels: 1, ..Sound::default() });
    let mut better = false;
    for (id, e, _) in elements(b) {
        match id {
            0x83 => kind = count(e),
            0x86 => codec = word(e),
            0x22b59c if !better => s.lang = word(e),
            0x22b59d => (s.lang, better) = (word(e), true),
            0x536e => s.name = word(e),
            0xe1 => s.channels = elements(e).find(|e| e.0 == 0x9f).map_or(1, |e| count(e.1) as u32),
            _ => {}
        }
    }
    let is = |l: &[(&str, &str)]| l.iter().find(|x| codec.starts_with(x.0)).map_or(codec.to_ascii_lowercase(), |x| x.1.to_string());
    match kind {
        1 if o.picture.is_empty() => {
            o.picture = is(&[
                ("V_MPEG4/ISO/AVC", "h264"),
                ("V_MPEGH/ISO/HEVC", "hevc"),
                ("V_AV1", "av1"),
                ("V_VP9", "vp9"),
                ("V_VP8", "vp8"),
                ("V_MPEG2", "mpeg2"),
                ("V_MPEG1", "mpeg1"),
                ("V_MPEG4", "mpeg4"),
                ("V_MS", "vfw"),
            ]);
        }
        2 => {
            s.codec = is(&[
                ("A_AAC", "aac"),
                ("A_AC3", "ac3"),
                ("A_EAC3", "eac3"),
                ("A_DTS", "dts"),
                ("A_TRUEHD", "truehd"),
                ("A_MPEG/L3", "mp3"),
                ("A_MPEG/", "mp2"),
                ("A_OPUS", "opus"),
                ("A_VORBIS", "vorbis"),
                ("A_FLAC", "flac"),
                ("A_PCM", "pcm"),
            ]);
            o.sounds.push(s);
        }
        _ => {}
    }
}

// ---- MP4 and MOV

/// The boxes as far as they are there: name, what is in it, where it begins, and how long it is with its head.
fn boxes(b: &[u8]) -> impl Iterator<Item = ([u8; 4], &[u8], u64, u64)> {
    let mut at = 0usize;
    std::iter::from_fn(move || {
        let h = b.get(at..at + 8)?;
        let (mut long, mut head) = (count(&h[..4]), 8);
        if long == 1 {
            (long, head) = (count(b.get(at + 8..at + 16)?), 16);
        } else if long == 0 {
            long = (b.len() - at) as u64;
        }
        if long < head as u64 {
            return None;
        }
        let (from, end) = (at, usize::try_from(long).ok().and_then(|l| at.checked_add(l))?);
        at = end;
        Some((h[4..8].try_into().unwrap_or_default(), b.get(from + head..end.min(b.len())).unwrap_or_default(), from as u64, long))
    })
}
/// The box down this path.
fn down<'a>(b: &'a [u8], path: &[&[u8; 4]]) -> Option<&'a [u8]> {
    path.iter().try_fold(b, |b, p| boxes(b).find(|x| x.0 == **p).map(|x| x.1))
}

fn mp4(b: &[u8]) -> Look {
    let mut end = 0;
    for (name, inside, at, long) in boxes(b) {
        end = at + long;
        if &name == b"moov" {
            return if (b.len() as u64) < at + long { Look::At(at, long) } else { Look::Done(moov(inside)) };
        }
    }
    // The facts of many films are behind them.
    if end > b.len() as u64 { Look::At(end, 0) } else { Look::More }
}
/// Of a box that was asked for by itself.
pub fn moov_at(b: &[u8]) -> Look {
    match boxes(b).next() {
        Some((n, inside, _, long)) if &n == b"moov" => {
            if (b.len() as u64) < long {
                Look::At(0, long)
            } else {
                Look::Done(moov(inside))
            }
        }
        Some((_, _, _, long)) => Look::At(long, 0),
        None => Look::No,
    }
}
/// Its scale and length: the box has short or long numbers.
fn time(b: &[u8]) -> Option<(u64, u64, &[u8])> {
    if b.first()? == &1 { Some((count(b.get(20..24)?), count(b.get(24..32)?), b.get(32..)?)) } else { Some((count(b.get(12..16)?), count(b.get(16..20)?), b.get(20..)?)) }
}
fn moov(b: &[u8]) -> Inside {
    let mut o = Inside { kind: "mp4", ..Inside::default() };
    if let Some((scale, long, _)) = down(b, &[b"mvhd"]).and_then(time) {
        o.length = long.saturating_mul(1000) / scale.max(1);
    }
    for (_, t, ..) in boxes(b).filter(|x| &x.0 == b"trak") {
        let kind = down(t, &[b"mdia", b"hdlr"]).and_then(|h| h.get(8..12)).unwrap_or_default();
        let Some(e) = down(t, &[b"mdia", b"minf", b"stbl", b"stsd"]).and_then(|s| boxes(s.get(8..)?).next()) else { continue };
        if kind == b"vide" && o.picture.is_empty() {
            o.picture = match &e.0 {
                b"avc1" | b"avc3" => "h264".into(),
                b"hvc1" | b"hev1" | b"dvh1" | b"dvhe" => "hevc".into(),
                b"av01" => "av1".into(),
                b"vp09" => "vp9".into(),
                b"mp4v" => "mpeg4".into(),
                n => word(n),
            };
        } else if kind == b"soun" {
            let codec = match &e.0 {
                // It says in there which of the family it is.
                b"mp4a" => match esds(e.1) {
                    Some(0x69 | 0x6b) => "mp3",
                    Some(0xa5) => "ac3",
                    Some(0xa6) => "eac3",
                    Some(0xa9) => "dts",
                    _ => "aac",
                }
                .into(),
                b"ac-3" => "ac3".into(),
                b"ec-3" => "eac3".into(),
                b"dtsc" | b"dtsh" | b"dtsl" | b"dtse" => "dts".into(),
                b"Opus" => "opus".into(),
                b"fLaC" => "flac".into(),
                b".mp3" => "mp3".into(),
                n => word(n),
            };
            let l = down(t, &[b"mdia", b"mdhd"]).and_then(time).and_then(|x| Some(count(x.2.get(..2)?) as u16)).unwrap_or(0);
            let lang: String = [10, 5, 0].iter().map(|n| (0x60 + (l >> n & 31) as u8) as char).filter(char::is_ascii_lowercase).collect();
            let channels = e.1.get(16..18).map_or(0, |c| count(c) as u32);
            o.sounds.push(Sound { codec, lang, name: String::new(), channels });
        }
    }
    o
}
/// The kind of sound that the description names.
fn esds(b: &[u8]) -> Option<u8> {
    let mut b = b.windows(4).position(|w| w == b"esds").and_then(|at| b.get(at + 8..))?;
    loop {
        let tag = *b.first()?;
        // The length is in up to four bytes.
        let n = b[1..].iter().take(4).position(|b| b & 0x80 == 0)? + 2;
        b = b.get(n..)?;
        match tag {
            3 => b = b.get(3..)?,
            4 => return b.first().copied(),
            _ => return None,
        }
    }
}

// ---- MPEG-TS

/// The first table of this packet number, put together from its packets.
fn table(b: &[u8], pid: u16) -> Option<Vec<u8>> {
    let mut o: Vec<u8> = vec![];
    for p in b.as_chunks::<188>().0.iter().filter(|p| p[0] == 0x47 && u16::from_be_bytes([p[1] & 0x1f, p[2]]) == pid && p[3] & 0x10 != 0) {
        let mut d = &p[4..];
        if p[3] & 0x20 != 0 {
            d = d.get(1 + d[0] as usize..)?;
        }
        if p[1] & 0x40 != 0 {
            if !o.is_empty() {
                return None;
            }
            d = d.get(1 + *d.first()? as usize..)?;
        } else if o.is_empty() {
            continue;
        }
        o.extend(d);
        let long = 3 + (u16::from_be_bytes([*o.get(1)? & 15, *o.get(2)?]) as usize);
        if o.len() >= long {
            o.truncate(long.saturating_sub(4));
            return Some(o);
        }
    }
    None
}
/// The packets in which a channel says what it has.
fn pmt_pid(pat: &[u8]) -> Option<u16> {
    pat.get(8..).unwrap_or_default().as_chunks::<4>().0.iter().find(|p| p[..2] != [0, 0]).map(|p| u16::from_be_bytes([p[2] & 0x1f, p[3]]))
}

/// A channel without its sound, for when nobody can change it: a browser that finds one it does not know shows no picture either.
pub struct Mute<R> {
    from: R,
    pid: u16,
    /// Not a whole packet yet, and what is ready.
    rest: Vec<u8>,
    done: std::io::Cursor<Vec<u8>>,
}
impl<R: std::io::Read> Mute<R> {
    /// `first` is its beginning, which is read again.
    pub fn new(first: Vec<u8>, from: R) -> Mute<R> {
        let mut m = Mute { from, pid: table(&first, 0).and_then(|p| pmt_pid(&p)).unwrap_or(0x1fff), rest: vec![], done: std::io::Cursor::default() };
        m.take(&first);
        m
    }
    fn take(&mut self, b: &[u8]) {
        self.rest.extend(b);
        let whole = self.rest.len() / 188 * 188;
        let mut o: Vec<u8> = self.rest.drain(..whole).collect();
        for p in o.as_chunks_mut::<188>().0.iter_mut().filter(|p| p[0] == 0x47 && p[1] & 0x40 != 0 && u16::from_be_bytes([p[1] & 0x1f, p[2]]) == self.pid) {
            let _ = without_sound(p);
        }
        self.done = std::io::Cursor::new(o);
    }
}
impl<R: std::io::Read> std::io::Read for Mute<R> {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        loop {
            let n = self.done.read(b)?;
            if n > 0 || b.is_empty() {
                return Ok(n);
            }
            let mut part = vec![0; 32 << 10];
            let n = self.from.read(&mut part)?;
            if n == 0 {
                return Ok(0);
            }
            self.take(&part[..n]);
        }
    }
}
/// Every sound in this packet becomes something that nobody knows.
fn without_sound(p: &mut [u8]) -> Option<()> {
    let from = 4 + if p[3] & 0x20 != 0 { 1 + p[4] as usize } else { 0 };
    let from = from + 1 + *p.get(from)? as usize;
    let long = |b: &[u8], at: usize| Some(u16::from_be_bytes([b.get(at)? & 15, *b.get(at + 1)?]) as usize);
    let end = from + 3 + long(p, from + 1)?;
    let mut at = from + 12 + long(p, from + 10)?;
    if end > p.len() || end < from + 16 {
        return None;
    }
    while at + 5 <= end - 4 {
        if !matches!(p[at], 0x01 | 0x02 | 0x10 | 0x1b | 0x24) {
            p[at] = 0xff;
        }
        at += 5 + long(p, at + 3)?;
    }
    let sum = p[from..end - 4].iter().fold(u32::MAX, |c, b| (0..8).fold(c ^ (*b as u32) << 24, |c, _| c << 1 ^ if c >> 31 == 1 { 0x04c1_1db7 } else { 0 }));
    p[end - 4..end].copy_from_slice(&sum.to_be_bytes());
    Some(())
}

/// Every moment that a picture or sound of these packets names, in 90,000 a second.
fn moments(b: &[u8]) -> impl Iterator<Item = u64> {
    b.as_chunks::<188>().0.iter().filter_map(|p| {
        if p[0] != 0x47 || p[1] & 0x40 == 0 {
            return None;
        }
        let d = p.get(4 + if p[3] & 0x20 != 0 { 1 + p[4] as usize } else { 0 }..)?;
        let t = d.get(9..14).filter(|_| d.starts_with(&[0, 0, 1]) && d[7] & 0x80 != 0)?;
        Some((t[0] as u64 >> 1 & 7) << 30 | (t[1] as u64) << 22 | (t[2] as u64 >> 1) << 15 | (t[3] as u64) << 7 | t[4] as u64 >> 1)
    })
}
/// How long a film of packets is, from its beginning and its end.
pub fn between(first: &[u8], last: &[u8]) -> u64 {
    let (first, last) = (packets(first), packets(last));
    match (moments(&first).min(), moments(&last).max()) {
        (Some(a), Some(b)) if b > a => (b - a) / 90,
        _ => 0,
    }
}
/// Whole packets of 188 bytes, wherever they begin and also when there are four more before each.
fn packets(b: &[u8]) -> Vec<u8> {
    for (each, head) in [(188, 0), (192, 4)] {
        if let Some(at) = (0..each).find(|at| (0..4).all(|n| b.get(at + head + n * each) == Some(&0x47))) {
            return b[at..].chunks_exact(each).flat_map(|p| &p[head..]).copied().collect();
        }
    }
    vec![]
}
fn ts(b: &[u8]) -> Look {
    let Some(pat) = table(b, 0) else { return Look::More };
    let Some(pid) = pmt_pid(&pat) else { return Look::No };
    let Some(pmt) = table(b, pid) else { return Look::More };
    let mut o = Inside { kind: "ts", ..Inside::default() };
    let long = |b: &[u8]| u16::from_be_bytes([b[0] & 15, b[1]]) as usize;
    let mut l = pmt.get(10..12).and_then(|x| pmt.get(12 + long(x)..)).unwrap_or_default();
    while l.len() >= 5 {
        let (sort, more) = (l[0], long(&l[3..5]));
        let d = l.get(5..5 + more).unwrap_or_default();
        l = l.get(5 + more..).unwrap_or_default();
        let (mut lang, mut says) = (String::new(), "");
        let mut e = d;
        while let [tag, n, rest @ ..] = e {
            let v = rest.get(..*n as usize).unwrap_or_default();
            match tag {
                0x0a => lang = word(v.get(..3).unwrap_or_default()),
                0x6a => says = "ac3",
                0x7a => says = "eac3",
                0x7b => says = "dts",
                0x7c => says = "aac",
                0x05 => match v.get(..4) {
                    Some(b"AC-3") => says = "ac3",
                    Some(b"EAC3") => says = "eac3",
                    Some(b"DTS1" | b"DTS2" | b"DTS3") => says = "dts",
                    Some(b"Opus") => says = "opus",
                    Some(b"HEVC") => says = "hevc",
                    _ => {}
                },
                _ => {}
            }
            e = rest.get(*n as usize..).unwrap_or_default();
        }
        let (picture, sound) = match sort {
            0x01 => ("mpeg1", ""),
            0x02 => ("mpeg2", ""),
            0x10 => ("mpeg4", ""),
            0x1b => ("h264", ""),
            0x24 => ("hevc", ""),
            0xea => ("vc1", ""),
            0x03 | 0x04 => ("", "mp2"),
            0x0f => ("", "aac"),
            0x11 => ("", "aac_latm"),
            0x81 => ("", "ac3"),
            0x87 | 0x84 => ("", "eac3"),
            0x82 | 0x85 | 0x86 | 0x8a if !says.is_empty() || sort != 0x86 => ("", "dts"),
            0x83 => ("", "truehd"),
            0x06 if says == "hevc" => ("hevc", ""),
            // Nothing at all is said about it: teletext and subtitles always say so.
            0x06 if d.is_empty() => ("", "other"),
            0x06 => ("", says),
            _ => ("", ""),
        };
        if o.picture.is_empty() {
            o.picture = picture.into();
        }
        if !sound.is_empty() {
            o.sounds.push(Sound { codec: sound.into(), lang, name: String::new(), channels: 0 });
        }
    }
    Look::Done(o)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn el(id: &[u8], b: &[u8]) -> Vec<u8> {
        [id, &[0x10 | (b.len() >> 24) as u8, (b.len() >> 16) as u8, (b.len() >> 8) as u8, b.len() as u8], b].concat()
    }
    fn bx(name: &[u8; 4], b: &[u8]) -> Vec<u8> {
        [&(b.len() as u32 + 8).to_be_bytes()[..], name, b].concat()
    }
    fn sound(codec: &str, lang: &str, name: &str, channels: u32) -> Sound {
        Sound { codec: codec.into(), lang: lang.into(), name: name.into(), channels }
    }

    #[test]
    fn a_matroska() {
        let info = el(&[0x15, 0x49, 0xa9, 0x66], &[el(&[0x2a, 0xd7, 0xb1], &1_000_000u32.to_be_bytes()), el(&[0x44, 0x89], &8000f64.to_be_bytes())].concat());
        let t = |kind: u8, codec: &str, more: Vec<u8>| el(&[0xae], &[el(&[0x83], &[kind]), el(&[0x86], codec.as_bytes()), more].concat());
        let tracks = el(
            &[0x16, 0x54, 0xae, 0x6b],
            &[
                t(1, "V_MPEGH/ISO/HEVC", vec![]),
                t(2, "A_EAC3", [el(&[0x22, 0xb5, 0x9c], b"fre"), el(&[0x53, 0x6e], b"VF 5.1"), el(&[0xe1], &el(&[0x9f], &[6]))].concat()),
                t(2, "A_AAC", vec![]),
                t(17, "S_TEXT/UTF8", vec![]),
            ]
            .concat(),
        );
        // Its length is not known, as in one that is still being written.
        let film = [&[0x1a, 0x45, 0xdf, 0xa3, 0x80, 0x18, 0x53, 0x80, 0x67, 0x01, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff][..], &info, &tracks, &el(&[0x1f, 0x43, 0xb6, 0x75], &[0; 90])].concat();
        let Look::Done(o) = look(&film) else { panic!() };
        assert_eq!(o, Inside { kind: "mkv", picture: "hevc".into(), sounds: vec![sound("eac3", "fre", "VF 5.1", 6), sound("aac", "eng", "", 1)], length: 8000 });
        assert!(matches!(look(&film[..60]), Look::More));
        // Whatever comes, it only says no.
        for n in 0..film.len() {
            look(&film[..n]);
            let mut f = film.clone();
            f[n] ^= 0xff;
            look(&f);
        }
    }

    #[test]
    fn an_mp4() {
        let entry = |name: &[u8; 4], more: &[u8]| bx(b"stsd", &[&[0, 0, 0, 0, 0, 0, 0, 1][..], &bx(name, &[&[0u8; 16][..], &[0, 6], &[0; 10], more].concat())].concat());
        let trak = |kind: &[u8; 4], e: Vec<u8>| {
            let mdhd = [&[0u8; 12][..], &1000u32.to_be_bytes(), &8000u32.to_be_bytes(), &((6u16 << 10 | 18 << 5 | 1).to_be_bytes()), &[0; 2]].concat();
            bx(b"trak", &bx(b"mdia", &[bx(b"mdhd", &mdhd), bx(b"hdlr", &[&[0u8; 8][..], kind, &[0; 12]].concat()), bx(b"minf", &bx(b"stbl", &e))].concat()))
        };
        let es = bx(b"esds", &[0, 0, 0, 0, 3, 0x80, 0x80, 0x80, 20, 0, 1, 0, 4, 12, 0x6b]);
        let mvhd = bx(b"mvhd", &[&[0u8; 12][..], &600u32.to_be_bytes(), &4800u32.to_be_bytes(), &[0; 80]].concat());
        let moov = bx(b"moov", &[mvhd, trak(b"vide", entry(b"avc1", &[])), trak(b"soun", entry(b"ac-3", &[])), trak(b"soun", entry(b"mp4a", &es))].concat());
        let good = Inside { kind: "mp4", picture: "h264".into(), sounds: vec![sound("ac3", "fra", "", 6), sound("mp3", "fra", "", 6)], length: 8000 };
        let head = bx(b"ftyp", b"isom0000");
        let film = [head.clone(), moov.clone(), bx(b"mdat", &[0; 50])].concat();
        assert!(matches!(look(&film), Look::Done(o) if o == good));
        // Behind the film: it says where to look, and then again how much.
        let far = [head, bx(b"mdat", &[0; 5000]), moov.clone()].concat();
        let Look::At(at, 0) = look(&far[..300]) else { panic!() };
        assert!(matches!(moov_at(&far[at as usize..at as usize + 100]), Look::At(0, n) if n == moov.len() as u64));
        assert!(matches!(moov_at(&far[at as usize..]), Look::Done(o) if o == good));
        for n in 0..film.len() {
            look(&film[..n]);
            let mut f = film.clone();
            f[n] ^= 0xff;
            look(&f);
        }
    }

    #[test]
    fn a_transport_stream() {
        let packet = |pid: u16, b: &[u8]| {
            let mut p = [&[0x47, 0x40 | (pid >> 8) as u8, pid as u8, 0x10, 0][..], b].concat();
            p.resize(188, 0xff);
            p
        };
        let section = |id: u8, b: &[u8]| [&[id, 0xb0, b.len() as u8 + 4][..], b, &[0; 4]].concat();
        let pat = packet(0, &section(0, &[0, 1, 0xc1, 0, 0, 0, 0, 0xe0, 0x10, 0, 1, 0xf0, 0x00]));
        let pmt = packet(
            0x1000,
            &section(
                2,
                &[0, 1, 0xc1, 0, 0, 0xe1, 0, 0xf0, 0, 0x1b, 0xe1, 0, 0xf0, 0, 6, 0xe1, 1, 0xf0, 9, 0x0a, 4, b'd', b'e', b'u', 0, 0x6a, 1, 0, 0x0f, 0xe1, 2, 0xf0, 0, 6, 0xe1, 3, 0xf0, 2, 0x59, 0],
            ),
        );
        let film = [packet(0x100, &[0; 9]), pat, pmt].concat();
        assert!(matches!(look(&film), Look::Done(o) if o == Inside { kind: "ts", picture: "h264".into(), sounds: vec![sound("ac3", "deu", "", 0), sound("aac", "", "", 0)], length: 0 }));
        assert!(matches!(look(&film[..376]), Look::More));
        let disc: Vec<u8> = film.chunks(188).flat_map(|p| [&[1, 2, 3, 4][..], p].concat()).collect();
        assert!(matches!(look(&disc), Look::Done(o) if o.sounds.len() == 2));
        for n in 0..film.len() {
            look(&film[..n]);
            let mut f = film.clone();
            f[n] ^= 0xff;
            look(&f);
        }
        // Without its sound, however it comes in.
        let mut mute = vec![];
        std::io::Read::read_to_end(&mut Mute::new(film[..400].to_vec(), &film[400..]), &mut mute).unwrap();
        assert!(matches!(look(&mute), Look::Done(o) if o.picture == "h264" && o.sounds.is_empty()) && mute.len() == film.len());
        let pes = |t: u64| packet(0x100, &[0, 0, 1, 0xe0, 0, 0, 0x80, 0x80, 5, 0x21 | (t >> 29) as u8 & 14, (t >> 22) as u8, (t >> 14) as u8 | 1, (t >> 7) as u8, (t << 1) as u8 | 1][1..]);
        let far = |t: u64| [vec![9; 77], pes(t), pes(t + 3600), pes(t + 7200), pes(t + 900)].concat();
        assert_eq!(between(&far(5_000_000_000)[..], &far(5_000_900_000)), 10_080);
        assert!(matches!(look(b"<html>"), Look::No) && matches!(look(&[]), Look::No));
    }
}
