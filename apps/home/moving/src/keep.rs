//! What moving remembers between runs, one pair of files for each server: `<number>.json` has who is who and how far the last run came, `<number>.left` what is not here yet and the lists.
//! No password, no token, no address, and of a file only its way inside the library.

use crate::find::Why;
use crate::theirs::{Kind, Wanted};
use crate::{Count, Plan};
use lectusplay_core::sid;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

/// How far a run came.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Mark {
    pub plan: Plan,
    /// The place in the order of the people; after them come collections and changes by hand.
    pub person: usize,
    pub step: usize,
    pub at: u64,
    /// Where the page before began, and the counts then: a new start goes back there, as what was seen meanwhile moves the pages.
    pub back: Option<(u64, Count)>,
    pub counts: Vec<Count>,
    pub collections: usize,
    pub problems: Vec<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Base {
    pub kind: Kind,
    pub server: String,
    /// Who somebody there is here.
    pub people: BTreeMap<String, String>,
    /// Their names there.
    pub names: BTreeMap<String, String>,
    pub run: u64,
    pub mark: Option<Mark>,
    /// When the last one ended.
    pub last: i64,
}

/// What somebody did with a title.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Act {
    /// Seconds; `when` in milliseconds.
    Seen {
        pos: i64,
        len: i64,
        done: bool,
        when: i64,
    },
    Loved {
        when: i64,
    },
}

/// A title that somebody has there and that is not here.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Left {
    pub person: String,
    pub act: Act,
    pub wanted: Wanted,
    #[serde(default)]
    pub show_id: String,
    pub why: Why,
    pub run: u64,
}

/// A piece of a playlist or a collection.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Entry {
    /// What records call it, and the item of the library when it is one.
    Here(String, String),
    Not(Box<Wanted>, String, Why),
}

/// A playlist or a collection as it was brought.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Listed {
    /// Their number of the person; "" for a collection.
    pub person: String,
    pub name: String,
    pub about: String,
    pub when: i64,
    /// What it was made of there.
    pub theirs: String,
    /// What was brought, to see whether somebody changed it here since.
    pub brought: String,
    /// The collection here.
    pub ours: String,
    pub entries: Vec<Entry>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Line {
    Left(String, Option<Left>),
    List(String, Option<Listed>),
}

pub(crate) struct Kept {
    path: PathBuf,
    pub base: Base,
    pub left: HashMap<String, Left>,
    pub lists: BTreeMap<String, Listed>,
    /// What the file does not have yet.
    new: Vec<Line>,
}

fn private(o: &mut OpenOptions) -> &mut OpenOptions {
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(o, 0o600);
    o
}
/// Whole, or not at all.
fn write(path: &Path, f: impl FnOnce(&mut io::BufWriter<File>) -> io::Result<()>) -> io::Result<()> {
    let new = path.with_extension("new");
    let mut w = io::BufWriter::new(private(OpenOptions::new().create(true).write(true).truncate(true)).open(&new)?);
    f(&mut w)?;
    w.flush()?;
    w.get_ref().sync_all()?;
    fs::rename(new, path)
}

impl Kept {
    pub fn open(dir: &Path, server: &str) -> io::Result<Kept> {
        fs::create_dir_all(dir)?;
        // Its number is not ours, so it does not become a file name as it is.
        Ok(Kept::read(dir.join(format!("{}.json", sid(server)))))
    }
    /// Of every server that something came from.
    pub fn all(dir: &Path) -> Vec<Kept> {
        let Ok(l) = fs::read_dir(dir) else { return vec![] };
        let mut l: Vec<PathBuf> = l.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect();
        l.sort();
        l.into_iter().map(Kept::read).collect()
    }
    /// What cannot be read is as if it were not there: everything can be brought again.
    fn read(path: PathBuf) -> Kept {
        let base = fs::read(&path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let mut k = Kept { base, left: HashMap::new(), lists: BTreeMap::new(), new: vec![], path };
        if let Ok(f) = File::open(k.path.with_extension("left")) {
            for l in BufReader::new(f).split(b'\n').map_while(Result::ok) {
                match serde_json::from_slice(&l) {
                    Ok(Line::Left(key, Some(v))) => drop(k.left.insert(key, v)),
                    Ok(Line::Left(key, None)) => drop(k.left.remove(&key)),
                    Ok(Line::List(key, Some(v))) => drop(k.lists.insert(key, v)),
                    Ok(Line::List(key, None)) => drop(k.lists.remove(&key)),
                    Err(_) => {}
                }
            }
        }
        k
    }

    pub fn leave(&mut self, key: String, l: Left) {
        self.new.push(Line::Left(key.clone(), Some(l.clone())));
        self.left.insert(key, l);
    }
    pub fn found(&mut self, key: &str) {
        if self.left.remove(key).is_some() {
            self.new.push(Line::Left(key.into(), None));
        }
    }
    pub fn list(&mut self, key: &str, l: Listed) {
        self.new.push(Line::List(key.into(), Some(l.clone())));
        self.lists.insert(key.into(), l);
    }

    /// Puts down what is new.
    pub fn save(&mut self) -> io::Result<()> {
        if !self.new.is_empty() {
            let mut b = vec![];
            // A line that broke off when the power went is ended first.
            b.push(b'\n');
            for l in self.new.drain(..) {
                serde_json::to_writer(&mut b, &l)?;
                b.push(b'\n');
            }
            private(OpenOptions::new().create(true).append(true)).open(self.path.with_extension("left"))?.write_all(&b)?;
        }
        write(&self.path, |w| Ok(serde_json::to_writer(w, &self.base)?))
    }
    /// The same, and the long file without what no longer counts.
    pub fn tidy(&mut self) -> io::Result<()> {
        self.save()?;
        write(&self.path.with_extension("left"), |w| {
            for (k, v) in &self.left {
                serde_json::to_writer(&mut *w, &Line::Left(k.clone(), Some(v.clone())))?;
                w.write_all(b"\n")?;
            }
            for (k, v) in &self.lists {
                serde_json::to_writer(&mut *w, &Line::List(k.clone(), Some(v.clone())))?;
                w.write_all(b"\n")?;
            }
            Ok(())
        })
    }
}
