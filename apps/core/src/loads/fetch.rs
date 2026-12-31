//! One file over the network into one on the disk, which goes on where it was cut off, and the look whether it is whole.

use super::LoadFrom;
use crate::Cancel;
use crate::net::{Passed, pass};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Why a file is not whole yet.
#[derive(Debug)]
pub(super) enum Cut {
    /// Somebody stopped it, or it may not go on now.
    Stopped,
    /// It is another file than the one that was begun.
    Changed,
    Full,
    /// No good connection: again later.
    Line,
    /// 401.
    Login,
    /// It is not there, or not for this device; with the code.
    No(u16),
    /// What comes is no film that can be kept.
    Never(&'static str),
    /// The folder is gone, or its disk is broken.
    Disk,
}

/// How far a file is. `tag` is the server's word for this very file, "" when it has none.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Part {
    pub have: u64,
    /// 0 when nobody said.
    pub bytes: u64,
    pub tag: String,
    pub end: String,
}

/// So much is written before it is made sure that it is on the disk.
const PIECE: u64 = 8 << 20;
pub(super) const PART: &str = "film.part";

pub(super) fn get(from: &LoadFrom, range: &str, cancel: &Cancel) -> Result<Passed, Cut> {
    pass(&from.url, &from.agent, &from.headers, range, &(Arc::new(|_: &str, _| true) as crate::Guard), cancel).map_err(|_| if cancel.is_cancelled() { Cut::Stopped } else { Cut::Line })
}
fn refused(code: u16) -> Cut {
    match code {
        401 => Cut::Login,
        408 | 425 | 429 | 500.. => Cut::Line,
        c => Cut::No(c),
    }
}
/// ("bytes 5-9/10") from where, and how long the whole file is.
fn range_of(p: &Passed) -> Option<(u64, u64)> {
    let (a, all) = p.head("content-range").strip_prefix("bytes ")?.split_once('/')?;
    Some((a.split('-').next()?.parse().ok()?, all.parse().unwrap_or(0)))
}
fn tag_of(p: &Passed) -> String {
    let t = p.head("etag").trim_start_matches("W/");
    if t.is_empty() { p.head("last-modified").into() } else { t.into() }
}

/// What kind of file begins like this. None for what is no film and no song: a page, a playlist.
pub(super) fn kind_of(b: &[u8]) -> Option<&'static str> {
    let at = |n: usize, w: &[u8]| b.get(n..n + w.len()) == Some(w);
    Some(match b {
        _ if at(4, b"ftyp") || at(4, b"moov") => "mp4",
        _ if at(0, &[0x1a, 0x45, 0xdf, 0xa3]) => "mkv",
        _ if at(0, b"RIFF") && at(8, b"WAVE") => "wav",
        _ if at(0, b"RIFF") => "avi",
        _ if at(0, b"fLaC") => "flac",
        _ if at(0, b"OggS") => "ogg",
        // With its name in front, or right away: a frame of layer three.
        _ if at(0, b"ID3") || matches!(b, [0xff, x, ..] if x & 0xe6 == 0xe2) => "mp3",
        _ if at(0, &[0x47]) && (b.len() < 189 || at(188, &[0x47])) => "ts",
        _ if at(0, &[0, 0, 1, 0xba]) => "mpg",
        _ if at(0, b"\x30\x26\xb2\x75") => "wmv",
        _ if at(0, b"FLV") => "flv",
        // Text of any kind: "#EXTM3U", "<html", "{".
        _ if b.iter().take(64).all(|c| (9..=13).contains(c) || (32..127).contains(c)) => return None,
        _ => "bin",
    })
}

fn no_room(e: io::Error) -> Cut {
    if matches!(e.kind(), io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded | io::ErrorKind::FileTooLarge) { Cut::Full } else { Cut::Disk }
}

/// Fetches what is missing in `dir`. `told` gets how far it is whenever a piece is safe; `goes` is asked all the time with how much is there and says what stops it.
pub(super) fn film(from: &LoadFrom, dir: &Path, p: &mut Part, cancel: &Cancel, told: &mut dyn FnMut(&Part), goes: &mut dyn FnMut(&Part, u64) -> Result<(), Cut>) -> Result<(), Cut> {
    fs::create_dir_all(dir).map_err(no_room)?;
    let mut f = OpenOptions::new().read(true).write(true).create(true).truncate(false).open(dir.join(PART)).map_err(no_room)?;
    // What was written after the last word of it may be holes after a power failure.
    let long = f.metadata().map_err(|_| Cut::Disk)?.len();
    p.have = p.have.min(long);
    f.set_len(p.have).map_err(|_| Cut::Disk)?;
    if p.have > 0 && p.have == p.bytes {
        return same(from, p, cancel);
    }
    let mut a = get(from, &format!("bytes={}-", p.have), cancel)?;
    let tag = tag_of(&a);
    let other = |bytes: u64| p.have > 0 && (tag != p.tag || bytes != p.bytes);
    let bytes = match a.code {
        206 => {
            let (at, bytes) = range_of(&a).ok_or(Cut::Line)?;
            if at != p.have || other(bytes) {
                return Err(Cut::Changed);
            }
            bytes
        }
        200 => {
            // It cannot go on in the middle of a file: from the beginning.
            p.have = 0;
            a.head("content-length").parse().unwrap_or(0)
        }
        416 => return Err(Cut::Changed),
        c => return Err(refused(c)),
    };
    (p.bytes, p.tag) = (bytes, tag);
    f.set_len(p.have).and_then(|_| f.seek(SeekFrom::Start(p.have))).map_err(|_| Cut::Disk)?;
    let (mut b, mut at) = (vec![0; 1 << 16], p.have);
    let r = loop {
        if let Err(c) = goes(p, at) {
            break Err(c);
        }
        let n = match a.read(&mut b) {
            Ok(0) if p.bytes > 0 && at != p.bytes => break Err(Cut::Line),
            Ok(0) => break Ok(()),
            Ok(n) => n,
            Err(_) => break Err(if cancel.is_cancelled() { Cut::Stopped } else { Cut::Line }),
        };
        if at == 0 {
            match kind_of(&b[..n]) {
                Some(k) => p.end = k.into(),
                None => break Err(Cut::Never("It only plays as a stream and cannot be taken along.")),
            }
        }
        if let Err(e) = f.write_all(&b[..n]) {
            break Err(no_room(e));
        }
        at += n as u64;
        if at - p.have >= PIECE {
            if let Err(e) = f.sync_data() {
                break Err(no_room(e));
            }
            p.have = at;
            told(p);
        }
    };
    // Also when it was cut off: nothing that came is fetched twice.
    if f.sync_data().is_ok() && !matches!(r, Err(Cut::Full | Cut::Never(_))) {
        p.have = at;
    }
    told(p);
    r?;
    p.bytes = at;
    same(from, p, cancel)
}

/// It came whole; whether it is still the same file there. Otherwise its end may be of another one than its beginning.
fn same(from: &LoadFrom, p: &Part, cancel: &Cancel) -> Result<(), Cut> {
    if p.tag.is_empty() {
        return Ok(());
    }
    let a = get(from, &format!("bytes={}-", p.bytes.saturating_sub(1)), cancel)?;
    match a.code {
        206 if tag_of(&a) == p.tag && range_of(&a).is_some_and(|r| r.1 == p.bytes) => Ok(()),
        200 if tag_of(&a) == p.tag => Ok(()),
        200 | 206 | 416 => Err(Cut::Changed),
        c => Err(refused(c)),
    }
}

/// Gives it its real name when it is whole by what it says of itself. From then on it counts as here.
pub(super) fn finish(dir: &Path, p: &Part) -> io::Result<bool> {
    let part = dir.join(PART);
    let mut f = File::open(&part)?;
    if f.metadata()?.len() != p.bytes || !whole(&mut f, &p.end, p.bytes) {
        return Ok(false);
    }
    f.sync_all().or_else(|_| OpenOptions::new().write(true).open(&part)?.sync_all())?;
    fs::rename(&part, dir.join(format!("film.{}", p.end)))?;
    sync(dir);
    Ok(true)
}
/// So that a new name is still there after a power failure.
pub(super) fn sync(_dir: &Path) {
    #[cfg(unix)]
    let _ = File::open(_dir).and_then(|d| d.sync_all());
}
/// How the name of the whole film in this folder ends.
pub(super) fn ready(dir: &Path) -> Option<String> {
    film_in(dir)?.extension().map(|e| e.to_string_lossy().into_owned())
}
fn film_in(dir: &Path) -> Option<PathBuf> {
    fs::read_dir(dir).ok()?.flatten().map(|f| f.path()).find(|f| f.file_stem().is_some_and(|s| s == "film") && !f.extension().is_some_and(|e| e == "part" || e == "new"))
}

/// Whether the parts of an MP4 or a Matroska file end where the file does. Others are taken as they are.
fn whole(f: &mut File, end: &str, bytes: u64) -> bool {
    let mut at = 0;
    match end {
        "mp4" => {
            let mut had = false;
            while at < bytes {
                let mut h = [0; 16];
                if f.seek(SeekFrom::Start(at)).and_then(|_| f.read_exact(&mut h[..8])).is_err() {
                    // A few bytes too many do no harm.
                    return had && bytes - at < 8;
                }
                let long = match u32::from_be_bytes([h[0], h[1], h[2], h[3]]) {
                    0 => bytes - at,
                    1 if f.read_exact(&mut h[8..]).is_ok() => u64::from_be_bytes([h[8], h[9], h[10], h[11], h[12], h[13], h[14], h[15]]),
                    n => n as u64,
                };
                had |= &h[4..8] == b"moov";
                if long < 8 || long > bytes - at {
                    // Rubbish after the end, as some programs leave.
                    return had && !h[4..8].iter().all(|b| b.is_ascii_alphanumeric());
                }
                at += long;
            }
            had
        }
        "mkv" => {
            let mut h = [0; 64];
            let n = f.seek(SeekFrom::Start(0)).and_then(|_| f.read(&mut h)).unwrap_or(0);
            // The size of one element, and where it begins. None: it says that it does not know.
            let size = |at: usize| {
                let first = *h[..n].get(at)?;
                let long = first.leading_zeros() as usize + 1;
                let l = h[..n].get(at..at + long).filter(|_| long <= 8)?;
                let v = l[1..].iter().fold(first as u64 & ((1 << (8 - long)) - 1), |v, b| v << 8 | *b as u64);
                (v != (1 << (7 * long)) - 1).then_some((v, at + long))
            };
            let Some((v, from)) = size(4) else { return true };
            let segment = from.saturating_add(v as usize);
            if h[..n].get(segment..segment.saturating_add(4)) != Some(&[0x18, 0x53, 0x80, 0x67]) {
                return true;
            }
            size(segment + 4).is_none_or(|(v, from)| (from as u64).saturating_add(v) <= bytes)
        }
        _ => bytes > 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is_whole(b: &[u8], end: &str) -> bool {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let at = std::env::temp_dir().join(format!("lp-whole-{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        fs::write(&at, b).unwrap();
        let r = whole(&mut File::open(&at).unwrap(), end, b.len() as u64);
        fs::remove_file(&at).unwrap();
        r
    }
    fn part(name: &str, long: usize) -> Vec<u8> {
        let mut b = (long as u32).to_be_bytes().to_vec();
        b.extend(name.bytes());
        b.resize(long, 7);
        b
    }

    #[test]
    fn whole_or_not() {
        let film = [part("ftyp", 24), part("moov", 100), part("mdat", 500)].concat();
        assert!(is_whole(&film, "mp4") && !is_whole(&film[..600], "mp4") && !is_whole(&film[..24], "mp4") && !is_whole(&[], "mp4"));
        let mut open = film.clone();
        open[124..128].copy_from_slice(&[0; 4]);
        assert!(is_whole(&open, "mp4") && is_whole(&[&film[..], &[0; 5]].concat(), "mp4"));
        let mkv = |size: &[u8], more: usize| [&[0x1a, 0x45, 0xdf, 0xa3, 0x82, 1, 2, 0x18, 0x53, 0x80, 0x67][..], size, &vec![7; more]].concat();
        assert!(is_whole(&mkv(&[0x40, 100], 100), "mkv") && !is_whole(&mkv(&[0x40, 100], 99), "mkv"));
        assert!(is_whole(&mkv(&[0xff], 9), "mkv"), "it does not know its size");
        for b in [&[0x1a, 0x45, 0xdf, 0xa3][..], &[0x1a, 0x45, 0xdf, 0xa3, 0], &[0x1a, 0x45, 0xdf, 0xa3, 1, 255, 255, 255, 255, 255, 255, 254], &[1]] {
            let _ = (is_whole(b, "mkv"), is_whole(b, "mp4"));
        }
    }

    #[test]
    fn what_is_a_film() {
        assert_eq!(
            [&b"\0\0\0\x18ftypisom"[..], b"\x1a\x45\xdf\xa3\x01", b"#EXTM3U\n#EXT", b"<html>", b"\x47abc\x00", b"\0\x01\x02\x03\x04"].map(kind_of),
            [Some("mp4"), Some("mkv"), None, None, Some("ts"), Some("bin")]
        );
    }
}
