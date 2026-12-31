//! What is known, on the disk. Each change is a line at the end, so little is written; a line that says "all of it" ends what belongs together.
//! After a kill at any moment the last whole piece counts. When much of it is old it is written anew beside and takes the place by a rename.

use crate::known::{Gone, Kept, Known};
use crate::tags::Tags;
use crate::tree::{Dir, Entry};
use crate::{Item, merge};
use serde::{Deserialize, Serialize};
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufRead, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Goes up when an older program could not read it.
const VERSION: u32 = 1;
const PIECE: usize = 4 << 20;

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Line {
    #[serde(skip_serializing_if = "Option::is_none")]
    version: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    item: Option<Arc<Item>>,
    #[serde(skip_serializing_if = "is_zero")]
    nfo: u64,
    /// An NFO that was not read yet: the folder is not looked into again after a start.
    #[serde(skip_serializing_if = "Option::is_none")]
    todo: Option<(u64, String)>,
    #[serde(skip_serializing_if = "is_zero_i")]
    asked: i64,
    #[serde(skip_serializing_if = "is_none")]
    level: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    source: Option<(String, String)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    place: Option<(i32, i32, i32)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tags: Option<Arc<Tags>>,
    /// An item that went.
    #[serde(skip_serializing_if = "Option::is_none")]
    off: Option<String>,
    /// The id of a folder, and a way in it; without `dir` that is not there any more.
    #[serde(skip_serializing_if = "Option::is_none")]
    at: Option<(String, String)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    dir: Option<Arc<Dir>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    gone: Option<(String, String, Entry, i64)>,
    /// All before this belongs together and is whole. The number of the shelf.
    #[serde(skip_serializing_if = "Option::is_none")]
    whole: Option<u64>,
}
fn is_zero(n: &u64) -> bool {
    *n == 0
}
fn is_none(n: &u8) -> bool {
    *n == 0
}
fn is_zero_i(n: &i64) -> bool {
    *n == 0
}

/// A folder and a way in it.
type Place = (String, String);
/// One piece to write.
pub struct Piece {
    items: Vec<(String, Option<Kept>)>,
    dirs: Vec<(Place, Option<Arc<Dir>>)>,
    gone: Vec<Gone>,
    rev: u64,
}
impl Piece {
    /// What changed since the last one, or all.
    pub fn of(k: &mut Known, all: bool) -> Option<Piece> {
        let (items, dirs) = (std::mem::take(&mut k.dirty_items), std::mem::take(&mut k.dirty_dirs));
        if !all && items.is_empty() && dirs.is_empty() {
            return None;
        }
        Some(if all {
            Piece {
                items: k.items.iter().map(|(i, x)| (i.clone(), Some(x.clone()))).collect(),
                dirs: k.trees.iter().flat_map(|(f, t)| t.iter().map(|(w, d)| ((f.clone(), w.clone()), Some(d.clone())))).collect(),
                gone: k.gone.clone(),
                rev: k.rev,
            }
        } else {
            Piece {
                items: items.into_iter().map(|i| (i.clone(), k.items.get(&i).cloned())).collect(),
                dirs: dirs.into_iter().map(|at| (at.clone(), k.trees.get(&at.0).and_then(|t| t.get(&at.1)).cloned())).collect(),
                gone: std::mem::take(&mut k.fresh_gone),
                rev: k.rev,
            }
        })
    }
    fn lines(&self) -> usize {
        self.items.len() + self.dirs.len() + self.gone.len()
    }
    fn write(&self, w: &mut impl Write) -> io::Result<()> {
        let mut put = |l: Line| -> io::Result<()> {
            serde_json::to_writer(&mut *w, &l)?;
            w.write_all(b"\n")
        };
        for (id, k) in &self.items {
            put(match k {
                Some(k) => Line {
                    item: Some(k.item.clone()),
                    nfo: k.nfo,
                    todo: k.todo.clone(),
                    asked: k.asked,
                    level: k.level,
                    place: k.place,
                    tags: k.tags.clone(),
                    source: Some(k.source.clone()).filter(|s| !s.0.is_empty()),
                    ..Line::default()
                },
                None => Line { off: Some(id.clone()), ..Line::default() },
            })?;
        }
        for (at, dir) in &self.dirs {
            put(Line { at: Some(at.clone()), dir: dir.clone(), ..Line::default() })?;
        }
        for g in &self.gone {
            put(Line { gone: Some((g.folder.clone(), g.way.clone(), g.entry.clone(), g.since)), ..Line::default() })?;
        }
        put(Line { whole: Some(self.rev), ..Line::default() })
    }
}

pub struct Index {
    path: PathBuf,
    file: Option<File>,
    /// Lines in the file, and how many there would be if it were new.
    lines: usize,
}

impl Index {
    /// Fills `k`. The second is false when there was nothing to read, or not all of it could be believed: then every folder is looked at in full.
    pub fn open(dir: &Path, k: &mut Known) -> (Index, bool) {
        let path = dir.join("index");
        let _ = fs::remove_file(dir.join("index.new"));
        let mut x = Index { path, file: None, lines: 0 };
        let good = match x.read(k) {
            Ok(end) => {
                // What was cut off while it was written goes.
                x.file = OpenOptions::new().write(true).open(&x.path).ok().filter(|f| f.set_len(end).is_ok()).and_then(|_| OpenOptions::new().append(true).open(&x.path).ok());
                x.file.is_some()
            }
            Err(_) => {
                *k = Known { folders: std::mem::take(&mut k.folders), words: std::mem::take(&mut k.words), ..Known::default() };
                if x.path.exists() {
                    let _ = fs::rename(&x.path, x.path.with_extension("old"));
                }
                false
            }
        };
        (x, good)
    }

    /// Where the last whole piece ends.
    fn read(&mut self, k: &mut Known) -> io::Result<u64> {
        let bad = || io::Error::from(io::ErrorKind::InvalidData);
        let mut r = BufReader::with_capacity(1 << 20, File::open(&self.path)?);
        let mut first = vec![];
        r.read_until(b'\n', &mut first)?;
        if serde_json::from_slice::<Line>(&first).ok().and_then(|l| l.version) != Some(VERSION) {
            return Err(bad());
        }
        let threads = std::thread::available_parallelism().map_or(2, |n| n.get()).clamp(1, 4);
        let (mut at, mut whole) = (first.len() as u64, first.len() as u64);
        let mut waiting: Vec<Line> = vec![];
        loop {
            // Several threads read the lines, one puts them away in their order.
            let mut pieces: Vec<Vec<u8>> = vec![];
            for _ in 0..threads {
                let mut p = Vec::with_capacity(PIECE + 4096);
                while p.len() < PIECE && r.read_until(b'\n', &mut p)? > 0 {}
                if p.is_empty() {
                    break;
                }
                pieces.push(p);
            }
            if pieces.is_empty() {
                break;
            }
            let read: Vec<Vec<(usize, Option<Line>)>> = std::thread::scope(|s| {
                let l: Vec<_> = pieces
                    .iter()
                    .map(|p| {
                        s.spawn(move || {
                            let one = |l: &[u8]| (l.len(), if l.ends_with(b"\n") { serde_json::from_slice::<Line>(l).ok().map(ready) } else { None });
                            p.split_inclusive(|b| *b == b'\n').map(one).collect()
                        })
                    })
                    .collect();
                l.into_iter().map(|h| h.join().unwrap_or_default()).collect()
            });
            for (len, line) in read.into_iter().flatten() {
                at += len as u64;
                // A broken line ends it: what comes behind may stand on it.
                let Some(l) = line else { return if whole > first.len() as u64 { Ok(whole) } else { Err(bad()) } };
                self.lines += 1;
                if let Some(rev) = l.whole {
                    waiting.drain(..).for_each(|l| put(k, l));
                    k.rev = k.rev.max(rev);
                    whole = at;
                } else {
                    waiting.push(l);
                }
            }
        }
        Ok(whole)
    }

    pub fn write(&mut self, p: Piece) -> io::Result<()> {
        let Some(f) = &mut self.file else { return Err(io::ErrorKind::NotFound.into()) };
        let mut w = BufWriter::with_capacity(1 << 20, &mut *f);
        p.write(&mut w)?;
        w.flush()?;
        drop(w);
        self.lines += p.lines();
        f.sync_data()
    }
    /// Whether it is time to write it anew: more than half is old.
    pub fn is_old(&self, live: usize) -> bool {
        self.file.is_none() || self.lines > live * 2 + 2000
    }
    pub fn write_all(&mut self, p: Piece) -> io::Result<()> {
        let new = self.path.with_extension("new");
        let mut w = BufWriter::with_capacity(1 << 20, File::create(&new)?);
        serde_json::to_writer(&mut w, &Line { version: Some(VERSION), ..Line::default() })?;
        w.write_all(b"\n")?;
        p.write(&mut w)?;
        w.flush()?;
        w.get_ref().sync_data()?;
        drop(w);
        // Windows does not rename over a file that is open.
        self.file = None;
        fs::rename(&new, &self.path)?;
        self.file = Some(OpenOptions::new().append(true).open(&self.path)?);
        self.lines = p.lines();
        Ok(())
    }
}

/// The work that several threads can do: all layers together.
fn ready(mut l: Line) -> Line {
    if let Some(i) = l.item.as_mut().map(Arc::make_mut) {
        // Kept for a moment where nothing else needs it: what the item is put in order by.
        l.off = Some(merge::finish(i));
        // Lists that were read have room for more, which adds up to a third of all memory.
        i.files.iter_mut().for_each(|f| {
            f.inside.streams.shrink_to_fit();
            f.inside.chapters.shrink_to_fit();
            f.beside.shrink_to_fit();
            f.parts.shrink_to_fit();
            f.rest.shrink_to_fit();
            f.marks.shrink_to_fit();
        });
        i.files.shrink_to_fit();
    }
    if let Some(d) = l.dir.as_mut().map(Arc::make_mut) {
        d.files.shrink_to_fit();
        d.subs.shrink_to_fit();
    }
    l
}
fn put(k: &mut Known, l: Line) {
    if let Some(item) = l.item {
        k.items.insert(
            item.id.clone(),
            Kept { order: l.off.unwrap_or_default(), nfo: l.nfo, asked: l.asked, level: l.level, place: l.place, tags: l.tags, source: l.source.unwrap_or_default(), todo: l.todo, item },
        );
    } else if let Some(id) = l.off {
        k.items.remove(&id);
    } else if let Some((folder, way)) = l.at {
        let t = k.trees.entry(folder).or_default();
        match l.dir {
            Some(d) => t.insert(way, d),
            None => t.remove(&way),
        };
    } else if let Some((folder, way, entry, since)) = l.gone {
        k.gone.push(Gone { folder, way, entry, since });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_still_to_read() {
        let d = std::env::temp_dir().join(format!("lp-index-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        let _ = fs::remove_file(d.join("index"));
        let (mut k, mut back) = (Known::default(), Known::default());
        let (mut x, _) = Index::open(&d, &mut k);
        let todo = Some((5, "films/a/movie.nfo".to_string()));
        k.items.insert("a".into(), Kept { todo: todo.clone(), item: Arc::new(Item { id: "a".into(), ..Item::default() }), ..Kept::default() });
        x.write_all(Piece::of(&mut k, true).unwrap()).unwrap();
        assert!(Index::open(&d, &mut back).1 && back.items["a"].todo == todo);
        fs::remove_dir_all(&d).unwrap();
    }
}
