//! All that is known, while it is worked on. Readers never see this but a [`Shelf`] made of it.

use crate::hand::{Hand, Of};
use crate::shape::{self, One, unit_of};
use crate::tags::Tags;
use crate::tree::{Entry, Id, NO_ID, Tree, hex, is_title, is_video, join, split};
use crate::{Folder, FolderKind, Item, Layer, Shelf, merge, names};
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
    /// For a file that counts from the first of all seasons, "Night Boat - 137": that number, and the season and number it is.
    pub place: Option<(i32, i32, i32)>,
    /// When somebody outside was asked about it, in seconds; 0 for never.
    pub asked: i64,
    /// How much of what they know is here, see `Know::level`.
    pub level: u8,
    /// Who knows it, and under which number.
    pub source: (String, String),
    /// What a sound file says; None before it was read.
    pub tags: Option<Arc<Tags>>,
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
    /// What people said.
    pub hand: Hand,
    pub podcasts: Vec<crate::casts::Cast>,
    /// Where brought subtitles are.
    pub words: std::path::PathBuf,
    /// The numbers of files that are not those of their ways, "<folder>/<way>": for when the index has to be made again.
    pub moved: BTreeMap<String, Id>,
    pub dirty_moved: bool,
    /// Whether films of one set become a collection, and whether that has to be looked at again.
    pub sets: bool,
    pub dirty_sets: bool,
    /// Whether NFO files are written, and for which items that has to be looked at again.
    pub write: bool,
    pub to_write: BTreeSet<String>,
}

impl Known {
    /// Puts a new tree in the place of the old one. Gives the numbers of files that are new.
    pub fn put(&mut self, folder: &str, mut tree: Tree, now: i64) -> Vec<Id> {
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
        let kind = self.folders.iter().find(|f| f.id == folder).map(|f| f.kind).unwrap_or_default();
        for g in &gone {
            self.dirty_moved |= self.moved.remove(&format!("{folder}/{}", g.way)).is_some();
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
            fresh.extend(d.files.iter().filter(|e| e.id == NO_ID && is_title(kind, &e.name)).map(|e| (dir.clone(), e.name.clone())));
        }
        let mut new = vec![];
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
                let known = self
                    .gone
                    .iter()
                    .chain(&elsewhere)
                    .filter(|g| !used.contains(&g.entry.id))
                    .filter_map(|g| Some((again(g, folder, kind, &way, e, now)?, g)))
                    .max_by_key(|x| x.0)
                    .map(|x| x.1.clone());
                e.id = match &known {
                    Some(g) => {
                        e.added = g.entry.added;
                        g.entry.id
                    }
                    None => (0..).map(|n| if n == 0 { file_number(folder, &way) } else { number(&format!("{folder}/{way}\n{n}")) }).find(|i| !used.contains(i)).unwrap_or(NO_ID),
                };
                used.insert(e.id);
                if e.id != file_number(folder, &way) {
                    self.moved.insert(format!("{folder}/{way}"), e.id);
                    self.dirty_moved = true;
                }
                match known {
                    Some(g) => {
                        self.gone.retain(|x| x.entry.id != g.entry.id);
                        if g.folder != folder {
                            self.take_out(&g);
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
        new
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
        let mut items = crate::build::build(&self.folders, &self.trees, &all, &self.items, &self.attic, &self.hand, &self.podcasts);
        self.podcasts.iter_mut().for_each(|c| c.new = false);
        self.dirty_sets = true;
        self.attic.retain(|id, (since, _)| !items.contains_key(id) && now - *since < 86_400);
        let old = std::mem::take(&mut self.items);
        for id in items.keys().filter(|id| !old.contains_key(*id)) {
            self.touched(id);
            self.new_shape = true;
        }
        for (id, k) in old {
            // Those are made of the others afterwards.
            if k.item.sort == Sort::Collection {
                items.insert(id, k);
                continue;
            }
            match items.get(&id) {
                Some(n) if Arc::ptr_eq(&n.item, &k.item) && (n.asked, n.level, n.nfo, n.place, &n.todo) == (k.asked, k.level, k.nfo, k.place, &k.todo) => continue,
                Some(_) => {}
                None => {
                    self.attic.insert(id.clone(), (now, k));
                }
            }
            self.touched(&id);
            self.new_shape = true;
        }
        self.items = items;
        self.strays();
    }

    /// Puts what people said on the items, when these come from the index.
    pub fn hand_again(&mut self, now: i64) {
        let h = &self.hand;
        let other = |k: &Kept| {
            h.facts.get(&k.item.id).map_or(k.item.layers.hand != Layer::default(), |f| *k.item.layers.hand != f.1)
                || h.matches.get(&k.item.id).is_some_and(|m| if m.1 == "none" { k.item.sure >= 0.0 } else { (&k.source.0, &k.source.1) != (&m.1, &m.2) })
        };
        let ids: Vec<String> = self.items.values().filter(|k| other(k)).map(|k| k.item.id.clone()).collect();
        let files = self.items.values().flat_map(|k| &k.item.files);
        let files = files
            .filter(|f| h.editions.contains_key(&f.id) || h.marks.contains_key(&f.id))
            .any(|f| h.editions.get(&f.id).is_some_and(|e| *e != f.edition) || h.marks.contains_key(&f.id) != f.marks.iter().any(|m| m.by == "hand"));
        for id in ids {
            self.say_again(&id);
        }
        if files || !self.hand.joined.is_empty() || !self.hand.parted.is_empty() || !self.hand.shows.is_empty() {
            self.build(now);
        }
    }
    fn say_again(&mut self, id: &str) {
        let facts = self.hand.facts.get(id).map(|f| f.1.clone()).unwrap_or_default();
        let which = self.hand.matches.get(id).map(|m| (m.1.clone(), m.2.clone()));
        self.change(id, |k, i| {
            i.layers.hand = facts.into();
            match which {
                Some((from, _)) if from == "none" => {
                    i.sure = -1.0;
                    i.layers.outside = Layer::default();
                }
                Some(s) if s != k.source => k.asked = 0,
                _ => {}
            }
        });
    }
    /// What was said of items that have another number now: they are found by their files.
    fn strays(&mut self) {
        let said = self.hand.facts.values().map(|x| &x.0).chain(self.hand.matches.values().map(|x| &x.0));
        let lost: Vec<Of> = said.filter(|o| !self.items.contains_key(&o.id) && !o.files.is_empty()).cloned().collect();
        if lost.is_empty() {
            return;
        }
        let by_file: HashMap<&str, &Arc<Item>> = self.items.values().flat_map(|k| k.item.files.iter().map(|f| (f.id.as_str(), &k.item))).collect();
        let now: Vec<(Of, String)> = lost
            .into_iter()
            .filter_map(|o| {
                let i = o.files.iter().find_map(|f| by_file.get(f.as_str()))?;
                let id = match o.sort {
                    Sort::Show => &i.show,
                    Sort::Season | Sort::Album | Sort::PhotoAlbum => &i.parent,
                    _ => &i.id,
                };
                let id = self.items.get(id).filter(|k| k.item.sort == o.sort)?.item.id.clone();
                Some((o, id))
            })
            .collect();
        drop(by_file);
        for (o, id) in now {
            self.hand.is_now(&o.id, &id);
            self.say_again(&id);
        }
    }

    fn touched(&mut self, id: &str) {
        self.dirty_items.insert(id.into());
        if self.write {
            self.to_write.insert(id.into());
        }
    }
    /// An NFO of our own is there now: it is known, so that nobody reads it again.
    pub fn wrote(&mut self, id: &str, folder: &str, way: &str, size: u64, changed: i64, now: i64) {
        let Some(root) = self.folders.iter().find(|f| f.id == folder).map(|f| f.path.clone()) else { return };
        let (dir, name) = split(way);
        if let Some(d) = self.trees.get_mut(folder).and_then(|t| t.get_mut(dir)).map(Arc::make_mut) {
            let e = Entry { name: name.into(), size, changed, added: now, ..Entry::default() };
            match d.files.binary_search_by(|x| x.name.as_str().cmp(name)) {
                Ok(n) => d.files[n] = Entry { added: d.files[n].added, ..e },
                Err(n) => d.files.insert(n, e),
            }
            self.dirty_dirs.insert((folder.into(), dir.into()));
        }
        if let Some(k) = self.items.get_mut(id) {
            k.nfo = crate::build::stamp(&root, way, size, changed);
            self.dirty_items.insert(id.into());
        }
    }

    /// Changes one item. Nothing happens when it is gone.
    pub fn change(&mut self, id: &str, f: impl FnOnce(&mut Kept, &mut Item)) {
        let Some(k) = self.items.get_mut(id) else { return };
        let mut item = (*k.item).clone();
        f(k, &mut item);
        let order = merge::finish(&mut item);
        self.new_shape |= order != k.order || item.files.len() != k.item.files.len()
            // Songs stand by disc and track.
            || item.sort == Sort::Song && (item.facts.season, item.facts.number) != (k.item.facts.season, k.item.facts.number)
            || item.sort == Sort::Photo && item.more != k.item.more;
        self.dirty_sets |= item.facts.collection != k.item.facts.collection || item.sort != Sort::Collection && !same_pictures(&item, &k.item);
        k.order = order;
        if item != *k.item {
            k.item = Arc::new(item);
            self.new_facts.insert(id.into());
        }
        self.touched(id);
    }

    pub fn is_new(&self) -> bool {
        self.new_shape || self.dirty_sets || !self.new_facts.is_empty()
    }

    /// The next shelf. As long as no item came or went it shares the maps of the last.
    pub fn shelf(&mut self, last: &Shelf) -> Shelf {
        self.rev += 1;
        if std::mem::take(&mut self.dirty_sets) {
            crate::sets::gather(self);
        }
        let changed = std::mem::take(&mut self.new_facts);
        if !std::mem::take(&mut self.new_shape) && last.folders == self.folders {
            let mut items = last.items.clone();
            for id in changed {
                if let (Some(i), Some(k)) = (last.by_id.get(&id), self.items.get(&id)) {
                    items[*i] = k.item.clone();
                }
            }
            return Shelf { rev: self.rev, folders: self.folders.clone(), items, words: self.words.clone(), by_id: last.by_id.clone(), inside: last.inside.clone() };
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
            for f in &i.files {
                more(&f.id, n);
                more(&f.id[..16.min(f.id.len())], n);
                let tree = self.trees.get(i.folder_of(f));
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
        // Seasons by number with the specials last, then episodes by number, photos by their time behind the albums, podcasts the newest first, and extras by name as they are.
        let place = |n: &usize| {
            let i = &items[*n];
            let s = i.facts.season.unwrap_or(0);
            let taken = match i.sort {
                Sort::Photo | Sort::Video => {
                    let own = i.more.as_ref().and_then(|m| m.photo.as_ref()).map(|p| p.taken.as_str()).filter(|t| !t.is_empty());
                    // One without a day stands last.
                    own.or(i.facts.date.as_deref()).unwrap_or("~")
                }
                _ => "",
            };
            (
                i.sort == Sort::Extra,
                i.sort != Sort::PhotoAlbum,
                if i.sort == Sort::PodcastEpisode { -i.added } else { 0 },
                if s == 0 || i.sort == Sort::PodcastEpisode { i32::MAX } else { s },
                i.facts.number.unwrap_or(0),
                taken,
                *n,
            )
        };
        inside.values_mut().for_each(|l| l.sort_by(|a, b| place(a).cmp(&place(b))));
        Shelf { rev: self.rev, folders: self.folders.clone(), items, words: self.words.clone(), by_id: Arc::new(by_id), inside: Arc::new(inside) }
    }
}

/// How sure it is that a new file is one that went: higher is surer.
fn again(g: &Gone, folder: &str, kind: FolderKind, way: &str, e: &Entry, now: i64) -> Option<u8> {
    let (was, is) = (&g.entry, e);
    if g.folder == folder && g.way == way {
        return Some(9);
    }
    let name = was.name == is.name;
    if was.size > 0 && (was.size, was.changed) == (is.size, is.changed) {
        let node = was.node > 0 && was.node == is.node;
        // "movie.mkv" is in many folders: then the folder has to say the same, too.
        let same_name = name && (!lectusplay_core::folder::is_weak(split_name(&is.name).0) || says(kind, split(&g.way)) == says(kind, split(way)));
        return match (same_name, node) {
            (true, true) => Some(8),
            (_, true) => Some(7),
            (true, _) => Some(6),
            _ => None,
        };
    }
    // A better copy of the same film or episode in its place: only when both names say plainly that it is the same.
    let (a, b) = (split(&g.way), split(way));
    // A song as FLAC in the place of the MP3.
    if matches!(kind, FolderKind::Music | FolderKind::Books | FolderKind::AudioBooks) {
        return (g.folder == folder && a.0 == b.0 && split_name(a.1).0 == split_name(b.1).0).then_some(3);
    }
    if kind == FolderKind::Photos {
        return None;
    }
    if g.folder != folder || a.0 != b.0 || a.0.is_empty() || !is_video(way) {
        return None;
    }
    let said = says(kind, a).filter(|x| Some(x) == says(kind, b).as_ref())?;
    let ids = |n: &str| names::film(split_name(n).0).ids;
    let (x, y) = (ids(a.1), ids(b.1));
    let other = x.iter().any(|(k, v)| y.iter().any(|(l, w)| k == l && v != w));
    // Without a year only when it is changed right away: later it can be another film of that name.
    let sure = said.1 > 0 || said.2 >= 0 || g.since == now;
    (sure && !other).then_some(3)
}
/// The film or episode a name means, or None when it does not say that plainly.
fn says(kind: FolderKind, (dir, name): (&str, &str)) -> Option<(String, i32, i32, i32, String)> {
    let above: Vec<String> = dir.split('/').filter(|a| !a.is_empty()).map(Into::into).collect();
    let stem = split_name(name).0;
    if kind == FolderKind::Home || names::extra(stem, u64::MAX).is_some() || above.iter().any(|a| names::extras_folder(a).is_some()) {
        return None;
    }
    if kind != FolderKind::Films
        && let Some(e) = names::episode(&above, stem, kind == FolderKind::Shows)
    {
        return Some((same(&e.show), e.year, e.season, e.number, format!("{}-{}", e.last, e.date)));
    }
    let mut f = names::film(stem);
    if lectusplay_core::folder::is_weak(stem) {
        // "movie" is what its folder is, but "title 1" and "title 2" are not the same.
        let own = names::film(above.last()?);
        (f.title, f.year) = (own.title, own.year);
        let end = stem.trim_end_matches(|c: char| c.is_ascii_digit());
        if end.len() < stem.len() {
            return None;
        }
    }
    let part = names::part(stem).map_or(0, |p| p.1 as i32);
    Some((same(&f.title), f.year, -1, part, String::new())).filter(|x| !x.0.is_empty())
}

fn same_pictures(a: &Item, b: &Item) -> bool {
    a.facts.pictures.first() == b.facts.pictures.first()
}

/// SHA-256 in hex.
pub fn sum(b: &[u8]) -> String {
    Sha256::digest(b).iter().map(|b| format!("{b:02x}")).collect()
}
