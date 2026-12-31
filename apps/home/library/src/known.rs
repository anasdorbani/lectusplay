//! All that is known, while it is worked on. Readers never see this but a [`Shelf`] made of it.

use crate::shape::{self, One, unit_of};
use crate::tree::{Entry, Id, NO_ID, Tree, hex, is_sound, is_video, join, split};
use crate::{Folder, Item, Shelf, merge, names};
use lectusplay_core::folder::{same, split_name};
use lectusplay_know::Sort;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;

/// The first 16 bytes of SHA-256.
pub fn number(of: &str) -> Id {
    let mut id = NO_ID;
    id.copy_from_slice(&Sha256::digest(of.as_bytes())[..16]);
    id
}
/// What a file is called when it is seen for the first time (docs/library.md).
pub fn file_number(folder: &str, way: &str) -> Id {
    if folder == "films" { number(way) } else { number(&format!("{folder}/{way}")) }
}

/// An item and what is only needed to work on it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Kept {
    pub item: Arc<Item>,
    pub order: String,
    /// Which NFO file was read, and how it was then; 0 for none.
    pub nfo: u64,
    /// The one that should be read, when that is another.
    pub todo: Option<(u64, String)>,
    /// When somebody outside was asked about it, in seconds; 0 for never.
    pub asked: i64,
    /// Who knows it, and under which number.
    pub source: (String, String),
}

/// A file that is not there any more: when it comes back or turns up elsewhere it is known again.
#[derive(Clone, Debug)]
pub struct Gone {
    pub folder: String,
    pub way: String,
    pub entry: Entry,
    pub since: i64,
}
const REMEMBER: i64 = 30 * 86_400;

#[derive(Default)]
pub struct Known {
    pub folders: Vec<Folder>,
    pub trees: BTreeMap<String, Tree>,
    /// The folders whose disk is not there.
    pub away: HashSet<String>,
    pub items: HashMap<String, Kept>,
    pub gone: Vec<Gone>,
    /// Those that are not in the index yet.
    pub fresh_gone: Vec<Gone>,
    /// Items that lost their last file: they come back with everything when the file does.
    pub attic: HashMap<String, (i64, Kept)>,
    pub(crate) shapes: HashMap<(String, String), Arc<Vec<One>>>,
    // ---- what changed since it was last written, and since the last shelf
    pub dirty_items: BTreeSet<String>,
    pub dirty_dirs: BTreeSet<(String, String)>,
    pub new_shape: bool,
    pub new_facts: BTreeSet<String>,
    pub rev: u64,
}

impl Known {
    /// Puts a new tree in the place of the old one. Gives the numbers of files that are new, and where files went that were known: (folder, way, number).
    pub fn put(&mut self, folder: &str, mut tree: Tree, now: i64) -> (Vec<Id>, Vec<(String, Id)>) {
        let old = self.trees.remove(folder).unwrap_or_default();
        let has = |t: &Tree, way: &str| crate::tree::entry(t, way).is_some();
        // What went.
        let mut gone = vec![];
        for (dir, d) in &old {
            if tree.get(dir).is_some_and(|n| Arc::ptr_eq(n, d)) {
                continue;
            }
            for e in d.files.iter().filter(|e| e.id != NO_ID) {
                let way = join(dir, &e.name);
                if !has(&tree, &way) {
                    gone.push(Gone { folder: folder.into(), way, entry: e.clone(), since: now });
                }
            }
        }
        self.gone.retain(|g| now - g.since < REMEMBER);
        self.fresh_gone.extend(gone.iter().cloned());
        self.gone.extend(gone);
        // What came.
        let mut fresh = vec![];
        for (dir, d) in &tree {
            if old.get(dir).is_some_and(|o| Arc::ptr_eq(o, d)) {
                continue;
            }
            fresh.extend(d.files.iter().filter(|e| e.id == NO_ID && (is_video(&e.name) || is_sound(&e.name))).map(|e| (dir.clone(), e.name.clone())));
        }
        let (mut new, mut moved) = (vec![], vec![]);
        if !fresh.is_empty() {
            let mut used: HashSet<Id> = self.trees.values().chain([&tree]).flat_map(|t| t.values()).flat_map(|d| &d.files).map(|e| e.id).filter(|i| *i != NO_ID).collect();
            // It may have gone to another folder of the library before that one was looked at.
            let mut elsewhere: Vec<Gone> = vec![];
            let sizes: HashSet<(u64, i64)> = fresh.iter().filter_map(|(d, n)| tree.get(d)?.get(n)).filter(|e| e.size > 0).map(|e| (e.size, e.changed)).collect();
            for (id, t) in &self.trees {
                let Some(root) = self.folders.iter().find(|f| f.id == *id).map(|f| f.path.clone()).filter(|_| !self.away.contains(id)) else { continue };
                for (dir, d) in t {
                    for e in d.files.iter().filter(|e| e.id != NO_ID && sizes.contains(&(e.size, e.changed))) {
                        let way = join(dir, &e.name);
                        if !std::path::Path::new(&root).join(&way).exists() {
                            elsewhere.push(Gone { folder: id.clone(), way, entry: e.clone(), since: now });
                        }
                    }
                }
            }
            for g in &elsewhere {
                used.remove(&g.entry.id);
            }
            for (dir, name) in fresh {
                let Some(e) = tree.get_mut(&dir).map(Arc::make_mut).and_then(|d| d.files.iter_mut().find(|e| e.name == name)) else { continue };
                let way = join(&dir, &name);
                let known = self.gone.iter().chain(&elsewhere).filter(|g| !used.contains(&g.entry.id)).filter_map(|g| Some((again(g, folder, &way, e)?, g))).max_by_key(|x| x.0).map(|x| x.1.clone());
                e.id = match &known {
                    Some(g) => {
                        e.added = g.entry.added;
                        g.entry.id
                    }
                    None => (0..).map(|n| if n == 0 { file_number(folder, &way) } else { number(&format!("{folder}/{way}\n{n}")) }).find(|i| !used.contains(i)).unwrap_or(NO_ID),
                };
                used.insert(e.id);
                match known {
                    Some(g) => {
                        self.gone.retain(|x| x.entry.id != g.entry.id);
                        if g.folder != folder {
                            self.take_out(&g);
                        }
                        if e.id != file_number(folder, &way) {
                            moved.push((format!("{folder}/{way}"), e.id));
                        }
                    }
                    None => new.push(e.id),
                }
            }
        }
        // What has to be looked at again, and written.
        for dir in old.keys().chain(tree.keys()).collect::<BTreeSet<_>>() {
            let same = matches!((old.get(dir), tree.get(dir)), (Some(a), Some(b)) if Arc::ptr_eq(a, b));
            if !same {
                self.shapes.remove(&(folder.to_string(), unit_of(dir).to_string()));
                self.dirty_dirs.insert((folder.into(), dir.clone()));
            }
        }
        self.trees.insert(folder.into(), tree);
        (new, moved)
    }

    /// A file that went to another folder, before the one it was in was looked at.
    fn take_out(&mut self, g: &Gone) {
        let (dir, name) = split(&g.way);
        if let Some(d) = self.trees.get_mut(&g.folder).and_then(|t| t.get_mut(dir))
            && d.get(name).is_some_and(|e| e.id == g.entry.id)
        {
            Arc::make_mut(d).files.retain(|e| e.name != name);
            self.shapes.remove(&(g.folder.clone(), unit_of(dir).to_string()));
            self.dirty_dirs.insert((g.folder.clone(), dir.into()));
        }
    }

    /// Forgets how files became titles, for all or one folder: its kind or its place changed.
    pub fn shape_again(&mut self, folder: Option<&str>) {
        self.shapes.retain(|k, _| folder.is_some_and(|f| f != k.0));
    }

    /// Makes the titles of all files, and keeps what is known about them.
    pub fn build(&mut self, now: i64) {
        let mut all = vec![];
        for (n, f) in self.folders.iter().enumerate() {
            let Some(tree) = self.trees.get(&f.id) else { continue };
            let units: BTreeSet<&str> = tree.keys().map(|k| unit_of(k)).collect();
            for u in units {
                let l = self.shapes.entry((f.id.clone(), u.to_string())).or_insert_with(|| Arc::new(shape::shape(tree, f.kind, u)));
                all.push((n, l.clone()));
            }
        }
        let items = crate::build::build(&self.folders, &self.trees, &all, &self.items, &self.attic);
        self.attic.retain(|id, (since, _)| !items.contains_key(id) && now - *since < 86_400);
        let old = std::mem::take(&mut self.items);
        for id in items.keys().filter(|id| !old.contains_key(*id)) {
            self.dirty_items.insert(id.clone());
            self.new_shape = true;
        }
        for (id, k) in old {
            match items.get(&id) {
                Some(n) if Arc::ptr_eq(&n.item, &k.item) && n.asked == k.asked && n.nfo == k.nfo => continue,
                Some(_) => {}
                None => {
                    self.attic.insert(id.clone(), (now, k));
                }
            }
            self.dirty_items.insert(id);
            self.new_shape = true;
        }
        self.items = items;
    }

    /// Changes one item. Nothing happens when it is gone.
    pub fn change(&mut self, id: &str, f: impl FnOnce(&mut Kept, &mut Item)) {
        let Some(k) = self.items.get_mut(id) else { return };
        let mut item = (*k.item).clone();
        f(k, &mut item);
        let order = merge::finish(&mut item);
        self.new_shape |= order != k.order || item.files.len() != k.item.files.len();
        k.order = order;
        if item != *k.item {
            k.item = Arc::new(item);
            self.new_facts.insert(id.into());
        }
        self.dirty_items.insert(id.into());
    }

    pub fn is_new(&self) -> bool {
        self.new_shape || !self.new_facts.is_empty()
    }

    /// The next shelf. As long as no item came or went it shares the maps of the last.
    pub fn shelf(&mut self, last: &Shelf) -> Shelf {
        self.rev += 1;
        let changed = std::mem::take(&mut self.new_facts);
        if !std::mem::take(&mut self.new_shape) && last.folders == self.folders {
            let mut items = last.items.clone();
            for id in changed {
                if let (Some(i), Some(k)) = (last.by_id.get(&id), self.items.get(&id)) {
                    items[*i] = k.item.clone();
                }
            }
            return Shelf { rev: self.rev, folders: self.folders.clone(), items, by_id: last.by_id.clone(), inside: last.inside.clone() };
        }
        let mut l: Vec<&Kept> = self.items.values().collect();
        l.sort_by(|a, b| (&a.order, a.item.facts.year, &a.item.id).cmp(&(&b.order, b.item.facts.year, &b.item.id)));
        let items: Vec<Arc<Item>> = l.into_iter().map(|k| k.item.clone()).collect();
        let mut by_id: HashMap<String, usize> = HashMap::with_capacity(items.len() * 3);
        for (n, i) in items.iter().enumerate() {
            by_id.insert(i.id.clone(), n);
        }
        let mut more = |k: &str, n: usize| {
            if !k.is_empty() && !by_id.contains_key(k) {
                by_id.insert(k.into(), n);
            }
        };
        for (n, i) in items.iter().enumerate() {
            more(&i.id[..16.min(i.id.len())], n);
            more(&i.old, n);
        }
        for (n, i) in items.iter().enumerate() {
            let tree = self.trees.get(&i.folder);
            for f in &i.files {
                more(&f.id, n);
                more(&f.id[..16.min(f.id.len())], n);
                for e in f.parts.iter().filter_map(|w| crate::tree::entry(tree?, w)) {
                    let id = hex(&e.id);
                    more(&id, n);
                    more(&id[..16], n);
                }
            }
        }
        let mut inside: HashMap<String, Vec<usize>> = HashMap::new();
        for (n, i) in items.iter().enumerate().filter(|(_, i)| !i.parent.is_empty()) {
            inside.entry(i.parent.clone()).or_default().push(n);
        }
        // Seasons by number with the specials last, then episodes by number, and extras by name as they are.
        let place = |n: &usize| {
            let i = &items[*n];
            let s = i.facts.season.unwrap_or(0);
            (i.sort == Sort::Extra, if s == 0 { i32::MAX } else { s }, i.facts.number.unwrap_or(0), *n)
        };
        inside.values_mut().for_each(|l| l.sort_by_key(place));
        Shelf { rev: self.rev, folders: self.folders.clone(), items, by_id: Arc::new(by_id), inside: Arc::new(inside) }
    }
}

/// How sure it is that a new file is one that went: higher is surer.
fn again(g: &Gone, folder: &str, way: &str, e: &Entry) -> Option<u8> {
    let (was, is) = (&g.entry, e);
    if g.folder == folder && g.way == way {
        return Some(9);
    }
    let name = was.name == is.name;
    if was.size > 0 && (was.size, was.changed) == (is.size, is.changed) {
        let node = was.node > 0 && was.node == is.node;
        return match (name, node) {
            (true, true) => Some(8),
            (_, true) => Some(7),
            (true, _) => Some(6),
            _ => None,
        };
    }
    // A better copy of the same film or episode in its place.
    let (a, b) = (split(&g.way), split(way));
    (g.folder == folder && a.0 == b.0 && !a.0.is_empty() && is_video(way) && says(a) == says(b)).then_some(3)
}
/// The film or episode a name means, for two in one folder.
fn says((dir, name): (&str, &str)) -> (String, i32, i32, i32) {
    let above: Vec<String> = dir.split('/').map(Into::into).collect();
    let stem = split_name(name).0;
    if let Some(e) = names::episode(&above, stem, false) {
        return (same(&e.show), 0, e.season, e.number);
    }
    if let Some((_, k)) = names::extra(stem, u64::MAX) {
        return (format!("{k}/{stem}"), 0, -1, 0);
    }
    let f = names::film(stem);
    let part = names::part(stem).map_or(0, |p| p.1 as i32);
    (same(&f.title), f.year, -1, part)
}

/// SHA-256 in hex.
pub fn sum(b: &[u8]) -> String {
    Sha256::digest(b).iter().map(|b| format!("{b:02x}")).collect()
}
