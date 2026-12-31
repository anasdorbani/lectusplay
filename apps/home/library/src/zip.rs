//! Reads files out of a ZIP, which EPUB and CBZ are. Nothing in it is believed: sizes and places are checked, and only as much is unpacked as was asked for.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

const MOST: usize = 20_000;
/// The list of all files in it.
const LIST: u64 = 16 << 20;

pub struct Zip {
    file: File,
    entries: Vec<Entry>,
}
struct Entry {
    name: String,
    at: u64,
    packed: u64,
    how: u16,
}

fn n16(b: &[u8], at: usize) -> Option<u64> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?) as u64)
}
fn n32(b: &[u8], at: usize) -> Option<u64> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?) as u64)
}
fn n64(b: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_le_bytes(b.get(at..at + 8)?.try_into().ok()?))
}

impl Zip {
    pub fn open(path: &Path) -> Option<Zip> {
        let mut file = File::open(path).ok()?;
        let len = file.metadata().ok()?.len();
        let tail = part(&mut file, len.saturating_sub(66_000), 66_000)?;
        let end = tail.windows(4).rposition(|w| w == b"PK\x05\x06")?;
        let (mut size, mut at) = (n32(&tail, end + 12)?, n32(&tail, end + 16)?);
        if at == u32::MAX as u64 || size == u32::MAX as u64 {
            // Larger than 4 GB: the true numbers stand in a record of their own.
            let w = end.checked_sub(20).filter(|w| tail[*w..].starts_with(b"PK\x06\x07"))?;
            let r = part(&mut file, n64(&tail, w + 8)?, 56)?;
            (size, at) = (n64(&r, 40)?, n64(&r, 48)?);
        }
        let list = part(&mut file, at, size.min(LIST))?;
        let (mut entries, mut i) = (vec![], 0);
        while list.get(i..i + 4) == Some(b"PK\x01\x02") && entries.len() < MOST {
            let l = |at| n16(&list, i + at).map(|n| n as usize);
            let (name, more, words) = (l(28)?, l(30)?, l(32)?);
            let Some(n) = list.get(i + 46..i + 46 + name) else { break };
            let e = Entry { name: String::from_utf8_lossy(n).replace('\\', "/"), at: n32(&list, i + 42)?, packed: n32(&list, i + 20)?, how: l(10)? as u16 };
            if e.at < u32::MAX as u64 && e.packed < u32::MAX as u64 {
                entries.push(e);
            }
            i += 46 + name + more + words;
        }
        (!entries.is_empty()).then_some(Zip { file, entries })
    }
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.entries.iter().map(|e| e.name.as_str())
    }
    /// One of the files, when it is not larger than `most`.
    pub fn read(&mut self, name: &str, most: u64) -> Option<Vec<u8>> {
        let e = self.entries.iter().find(|e| e.name == name).or_else(|| self.entries.iter().find(|e| e.name.eq_ignore_ascii_case(name)))?;
        let head = part(&mut self.file, e.at, 30).filter(|h| h.starts_with(b"PK\x03\x04"))?;
        let begin = e.at + 30 + n16(&head, 26)? + n16(&head, 28)?;
        self.file.seek(SeekFrom::Start(begin)).ok()?;
        let packed = (&mut self.file).take(e.packed);
        let mut out = vec![];
        match e.how {
            0 => packed.take(most + 1).read_to_end(&mut out),
            8 => flate2::read::DeflateDecoder::new(packed).take(most + 1).read_to_end(&mut out),
            _ => return None,
        }
        .ok()?;
        (out.len() as u64 <= most).then_some(out)
    }
}

/// Up to so many bytes from a place in a file.
pub fn part(f: &mut File, at: u64, most: u64) -> Option<Vec<u8>> {
    f.seek(SeekFrom::Start(at)).ok()?;
    let mut b = vec![];
    f.take(most).read_to_end(&mut b).ok()?;
    Some(b)
}
