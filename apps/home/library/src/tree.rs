//! What lies in the folders: names, sizes and times. A second look only reads folders and never opens a film.

use crate::FolderKind;
use lectusplay_core::folder::{PICTURES, SUBS, VIDEO, split_name};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::fs::{self, Metadata};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::UNIX_EPOCH;

pub const SOUND: [&str; 14] = ["mp3", "flac", "m4a", "aac", "ogg", "oga", "opus", "wav", "wma", "ac3", "eac3", "dts", "mka", "thd"];
const MORE_SUBS: [&str; 2] = ["sup", "idx"];
const DEEPEST: usize = 12;
const DAY: i64 = 86_400;

/// Nothing for files that have no number of their own, such as a picture.
pub type Id = [u8; 16];
pub const NO_ID: Id = [0; 16];

pub fn hex(id: &Id) -> String {
    id.iter().map(|b| format!("{b:02x}")).collect()
}
pub fn unhex(s: &str) -> Option<Id> {
    let mut id = NO_ID;
    if s.len() != 32 || !s.is_ascii() {
        return None;
    }
    for (i, b) in id.iter_mut().enumerate() {
        *b = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(id)
}

/// A file. In the index it is a short list, there are many of them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(from = "(String, u64, i64, u64, String, i64)", into = "(String, u64, i64, u64, String, i64)")]
pub struct Entry {
    pub name: String,
    pub size: u64,
    pub changed: i64,
    pub node: u64,
    pub id: Id,
    pub added: i64,
}
impl From<(String, u64, i64, u64, String, i64)> for Entry {
    fn from(t: (String, u64, i64, u64, String, i64)) -> Entry {
        Entry { name: t.0, size: t.1, changed: t.2, node: t.3, id: unhex(&t.4).unwrap_or(NO_ID), added: t.5 }
    }
}
impl From<Entry> for (String, u64, i64, u64, String, i64) {
    fn from(e: Entry) -> Self {
        (e.name, e.size, e.changed, e.node, if e.id == NO_ID { String::new() } else { hex(&e.id) }, e.added)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Dir {
    /// Milliseconds since 1970.
    pub changed: i64,
    /// The disk it is on.
    pub disk: u64,
    pub subs: Vec<String>,
    /// In the order of their names.
    pub files: Vec<Entry>,
    /// What an ".ignore" here says, also for the folders below.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<String>,
    /// Since when it is empty though things were in it, in seconds; 0 when it is not.
    #[serde(skip_serializing_if = "is_zero")]
    pub empty: i64,
}
fn is_zero(n: &i64) -> bool {
    *n == 0
}

/// Each folder by its way from the top, which is "" itself.
pub type Tree = BTreeMap<String, Arc<Dir>>;

impl Dir {
    pub fn get(&self, name: &str) -> Option<&Entry> {
        self.files.binary_search_by(|e| e.name.as_str().cmp(name)).ok().map(|i| &self.files[i])
    }
    /// The files whose names begin so.
    pub fn starting<'a>(&'a self, with: &str) -> impl Iterator<Item = &'a Entry> + use<'a> {
        let with = with.to_string();
        let i = self.files.partition_point(|e| e.name < with);
        self.files[i..].iter().take_while(move |e| e.name.starts_with(&with))
    }
}
pub fn join(dir: &str, name: &str) -> String {
    if dir.is_empty() { name.into() } else { format!("{dir}/{name}") }
}
pub fn split(way: &str) -> (&str, &str) {
    way.rsplit_once('/').unwrap_or(("", way))
}
pub fn entry<'a>(t: &'a Tree, way: &str) -> Option<&'a Entry> {
    let (dir, name) = split(way);
    t.get(dir)?.get(name)
}
/// A folder and all below it.
pub fn below<'a>(t: &'a Tree, way: &'a str) -> impl Iterator<Item = (&'a String, &'a Arc<Dir>)> {
    let deep = format!("{way}/");
    // What sorts between "a" and "a/" ("a b", "a-b") is not below it.
    let all = way.is_empty();
    t.range(way.to_string()..).take_while(move |(k, _)| all || k.starts_with(way)).filter(move |(k, _)| all || *k == way || k.starts_with(&deep))
}

pub fn is_video(name: &str) -> bool {
    VIDEO.contains(&split_name(name).1.as_str())
}
pub fn is_sound(name: &str) -> bool {
    SOUND.contains(&split_name(name).1.as_str())
}
/// What is counted while the folders are looked through.
pub fn is_title(kind: FolderKind, name: &str) -> bool {
    match kind {
        FolderKind::Photos => crate::photos::is_photo(name) || is_video(name),
        FolderKind::Books | FolderKind::AudioBooks => is_book(name) || is_sound(name) || split_name(name).1 == "m4b",
        FolderKind::Podcasts => false,
        _ => is_video(name) || is_sound(name),
    }
}
pub fn is_book(name: &str) -> bool {
    crate::pages::BOOKS.contains(&split_name(name).1.as_str())
}
pub fn wanted(kind: FolderKind, name: &str) -> bool {
    let e = split_name(name).1;
    let e = e.as_str();
    if kind == FolderKind::Podcasts {
        return false;
    }
    VIDEO.contains(&e)
        || SUBS.contains(&e)
        || PICTURES.contains(&e)
        || SOUND.contains(&e)
        || MORE_SUBS.contains(&e)
        || e == "nfo"
        || e == "lrc"
        || is_title(kind, name)
        || e == "opf" && matches!(kind, FolderKind::Books | FolderKind::AudioBooks)
}

pub enum Mode {
    /// Every folder and the size and time of every file.
    Full,
    /// Only folders whose time changed.
    Quick,
    /// Only these, and what is new in them.
    Only(HashSet<String>),
}

pub struct Walk<'a> {
    pub root: &'a Path,
    pub kind: FolderKind,
    pub old: &'a Tree,
    pub mode: Mode,
    pub now: i64,
    /// Files that changed in the last so many seconds are still being written.
    pub settle: i64,
    pub stop: &'a dyn Fn() -> bool,
    /// How many files there are so far.
    pub on: &'a dyn Fn(u64),
}

#[derive(Debug, Default)]
pub struct Walked {
    pub tree: Tree,
    /// Its disk is not there: the tree is the old one.
    pub gone: bool,
    /// Where files are still being written: look again soon.
    pub waiting: HashSet<String>,
    pub stopped: bool,
    count: u64,
}

struct Told {
    dir: bool,
    size: u64,
    changed: i64,
    ms: i64,
    node: u64,
    disk: u64,
    touched: i64,
}
fn told(m: &Metadata) -> Told {
    let since = m.modified().ok().map_or(0, |t| t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64));
    #[cfg(unix)]
    let (node, disk, touched) = {
        use std::os::unix::fs::MetadataExt;
        (m.ino(), m.dev(), m.ctime())
    };
    #[cfg(not(unix))]
    let (node, disk, touched) = (0, 0, 0);
    Told { dir: m.is_dir(), size: m.len(), changed: since / 1000, ms: since, node, disk, touched }
}

impl Walk<'_> {
    pub fn go(&self) -> Walked {
        let mut w = Walked::default();
        let mut been = HashSet::new();
        // Real folders first, so that a link never takes the place of one.
        let mut links = vec![];
        match fs::metadata(self.root) {
            Ok(m) if m.is_dir() => self.look("", self.root, &told(&m), &[], &mut been, &mut links, &mut w),
            _ => w.gone = true,
        }
        while let Some((way, path, rules)) = links.pop() {
            if let Ok(m) = fs::metadata(&path) {
                self.look(&way, &path, &told(&m), &rules, &mut been, &mut links, &mut w);
            }
        }
        // A place without its disk is an empty folder. It counts as empty after a day.
        let had = self.old.values().any(|d| !d.files.is_empty());
        if !w.gone && had && !w.tree.values().any(|d| !d.files.is_empty()) {
            let old = self.old.get("");
            let since = old.map_or(0, |d| d.empty);
            let other = old.is_some_and(|d| w.tree.get("").is_none_or(|n| n.disk != d.disk));
            if other || since == 0 || self.now - since < DAY {
                w.gone = true;
                w.tree.clone_from(self.old);
                if let Some(d) = w.tree.get_mut("").filter(|_| since == 0 && !other) {
                    Arc::make_mut(d).empty = self.now;
                }
            }
        }
        if w.gone && w.tree.is_empty() || w.stopped {
            w.tree.clone_from(self.old);
        }
        w
    }

    /// What was known of a folder and all below it stays.
    fn keep(&self, way: &str, w: &mut Walked) {
        w.tree.extend(below(self.old, way).map(|(k, d)| (k.clone(), d.clone())));
    }

    #[allow(clippy::too_many_arguments)]
    fn look(&self, way: &str, path: &Path, m: &Told, rules: &[String], been: &mut HashSet<(u64, u64, PathBuf)>, links: &mut Vec<(String, PathBuf, Vec<String>)>, w: &mut Walked) {
        if w.stopped || (self.stop)() {
            w.stopped = true;
            return;
        }
        // A link can lead back to where it came from.
        let who = if m.node > 0 { (m.disk, m.node, PathBuf::new()) } else { (0, 0, fs::canonicalize(path).unwrap_or_default()) };
        if way.split('/').count() > DEEPEST || !been.insert(who) {
            return;
        }
        let old = self.old.get(way);
        let same = match &self.mode {
            Mode::Full => false,
            Mode::Quick => old.is_some_and(|d| d.changed == m.ms && d.disk == m.disk),
            Mode::Only(l) => old.is_some() && !l.contains(way),
        };
        let mut linked = vec![];
        let dir = if let (true, Some(d)) = (same, old) {
            d.clone()
        } else {
            match self.read(way, path, m, rules, old, w, &mut linked) {
                Ok(d) => d,
                Err(ErrorKind::NotFound) => return,
                // It cannot be read now: nothing is thrown away for that.
                Err(_) => return self.keep(way, w),
            }
        };
        w.count += dir.files.iter().filter(|e| is_title(self.kind, &e.name)).count() as u64;
        (self.on)(w.count);
        // The disk that was here is off.
        if let Some(o) = old
            && o.disk != dir.disk
            && dir.files.is_empty()
            && dir.subs.is_empty()
            && !way.is_empty()
            && below(self.old, way).any(|(_, d)| !d.files.is_empty())
        {
            return self.keep(way, w);
        }
        let rules: Vec<String> = rules.iter().chain(&dir.rules).cloned().collect();
        let subs = dir.subs.clone();
        w.tree.insert(way.into(), dir);
        for s in subs {
            let (sub, p) = (join(way, &s), path.join(&s));
            // Nothing below it is asked for: no need to even touch the disk.
            if let Mode::Only(l) = &self.mode
                && self.old.contains_key(&sub)
                && !l.iter().any(|x| x == &sub || x.starts_with(&format!("{sub}/")))
            {
                self.keep(&sub, w);
                continue;
            }
            let link = linked.contains(&s) || same && fs::symlink_metadata(&p).is_ok_and(|m| m.file_type().is_symlink());
            if link {
                links.push((sub, p, rules.clone()));
            } else {
                match fs::metadata(&p) {
                    Ok(m) if m.is_dir() => self.look(&sub, &p, &told(&m), &rules, been, links, w),
                    Err(e) if e.kind() != ErrorKind::NotFound => self.keep(&sub, w),
                    _ => {}
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn read(&self, way: &str, path: &Path, m: &Told, rules: &[String], old: Option<&Arc<Dir>>, w: &mut Walked, linked: &mut Vec<String>) -> Result<Arc<Dir>, ErrorKind> {
        let mut names = vec![];
        for e in fs::read_dir(path).map_err(|e| e.kind())? {
            let e = e.map_err(|e| e.kind())?;
            // Names that are no text cannot be asked for either.
            if let Ok(n) = e.file_name().into_string() {
                names.push((n, e));
            }
        }
        let mut d = Dir { changed: m.ms, disk: m.disk, ..Dir::default() };
        if names.iter().any(|n| n.0 == ".nomedia") {
            return Ok(Arc::new(d));
        }
        if names.iter().any(|n| n.0 == ".ignore") {
            let text = fs::read(path.join(".ignore")).map(|b| String::from_utf8_lossy(&b[..b.len().min(64 << 10)]).into_owned()).unwrap_or_default();
            d.rules = text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).map(Into::into).collect();
            if d.rules.is_empty() {
                return Ok(Arc::new(d));
            }
        }
        let rules: Vec<&str> = rules.iter().chain(&d.rules).map(String::as_str).collect();
        for (n, e) in names {
            if n.starts_with(['.', '$', '@', '#']) || ["lost+found", "System Volume Information", "RECYCLER"].contains(&n.as_str()) || ignored(&rules, &n) {
                continue;
            }
            let link = e.file_type().is_ok_and(|t| t.is_symlink());
            let folder = e.file_type().is_ok_and(|t| t.is_dir());
            if folder {
                d.subs.push(n);
                continue;
            }
            if !link && !wanted(self.kind, &n) {
                continue;
            }
            let Ok(t) = fs::metadata(e.path()).map(|m| told(&m)) else { continue };
            if t.dir {
                linked.push(n.clone());
                d.subs.push(n);
                continue;
            }
            if !wanted(self.kind, &n) {
                continue;
            }
            let was = old.and_then(|o| o.get(&n));
            if was.is_some_and(|x| (x.size, x.changed) == (t.size, t.changed)) {
                d.files.push(Entry { node: t.node, ..was.cloned().unwrap_or_default() });
                continue;
            }
            let age = self.now - t.changed.max(t.touched);
            if self.settle > 0 && !self.old.is_empty() && (-5..self.settle).contains(&age) {
                w.waiting.insert(way.into());
                d.files.extend(was.cloned());
                continue;
            }
            // The first look takes the time of the file; later ones the moment it came.
            let first = if self.old.is_empty() { t.changed.clamp(0, self.now) } else { self.now };
            d.files.push(Entry { name: n, size: t.size, changed: t.changed, node: t.node, id: was.map_or(NO_ID, |x| x.id), added: was.map_or(first, |x| x.added) });
        }
        d.files.sort_by(|a, b| a.name.cmp(&b.name));
        d.subs.sort();
        // While a file is still written the folder has to be read again, whatever its time says.
        if w.waiting.contains(way) {
            d.changed = 0;
        }
        Ok(old.filter(|o| ***o == d).cloned().unwrap_or_else(|| Arc::new(d)))
    }
}

/// The lines of an ".ignore": "*.ts", "raw", "old/", and "!kept.mkv" for one that is wanted after all.
fn ignored(rules: &[&str], name: &str) -> bool {
    let mut is = false;
    for r in rules {
        let (r, no) = r.strip_prefix('!').map_or((*r, false), |r| (r, true));
        if fits(r.trim_matches('/').as_bytes(), name.as_bytes()) {
            is = !no;
        }
    }
    is
}
/// "*" for anything and "?" for one sign, without trying every way.
fn fits(p: &[u8], s: &[u8]) -> bool {
    let (mut i, mut j, mut star) = (0, 0, None);
    while j < s.len() {
        if i < p.len() && p[i] == b'*' {
            star = Some((i, j));
            i += 1;
        } else if i < p.len() && (p[i] == b'?' || p[i].eq_ignore_ascii_case(&s[j])) {
            i += 1;
            j += 1;
        } else if let Some((a, b)) = star {
            star = Some((a, b + 1));
            i = a + 1;
            j = b + 1;
        } else {
            return false;
        }
    }
    p[i..].iter().all(|c| *c == b'*')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_things() {
        assert!(fits(b"*.ts", b"a.TS") && fits(b"r?w", b"raw") && !fits(b"raw", b"rawer") && fits(b"*a*b*", b"xxaxxb") && !fits(b"", b"a"));
        assert!(ignored(&["*.mkv", "!b.mkv"], "a.mkv") && !ignored(&["*.mkv", "!b.mkv"], "b.mkv"));
        let id = [7; 16];
        assert_eq!((unhex(&hex(&id)), unhex("x"), unhex(&"é".repeat(16))), (Some(id), None, None));
        let mut t = Tree::new();
        for k in ["", "a", "a b", "a/x", "a/x/y", "ab"] {
            t.insert(k.into(), Arc::default());
        }
        assert_eq!(below(&t, "a").map(|x| x.0.as_str()).collect::<Vec<_>>(), ["a", "a/x", "a/x/y"]);
        assert_eq!(below(&t, "").count(), 6);
    }
}
