//! From what the names say to the items of the library: the same film twice is one with versions, episodes find their show, and all that was known before stays.

use crate::beside::{self, Whose};
use crate::casts::Cast;
use crate::hand::Hand;
use crate::known::{Kept, number};
use crate::shape::{One, Says};
use crate::tree::{Entry, Tree, entry, hex, is_video, join, split};
use crate::{File, Folder, FolderKind, Item, Layer, Mark, Rest, merge, names};
use lectusplay_convert::{Inside, Range, What};
use lectusplay_core::folder::{same, show_ids, split_name};
use lectusplay_core::{LANGUAGES, language_of_code};
use lectusplay_know::{Facts, Look, Picture, Sort};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;

type Old = HashMap<String, Kept>;
type Attic = HashMap<String, (i64, Kept)>;

/// One of the files with where it is.
pub(crate) struct At<'a> {
    pub folder: usize,
    pub one: &'a One,
    pub entry: &'a Entry,
    pub id: String,
}
impl<'a> At<'a> {
    pub fn dir(&self) -> &'a str {
        split(&self.one.way).0
    }
    pub fn stem(&self) -> &'a str {
        split_name(split(&self.one.way).1).0
    }
}

pub(crate) struct Builder<'a> {
    pub folders: &'a [Folder],
    trees: &'a BTreeMap<String, Tree>,
    pub old: &'a Old,
    attic: &'a Attic,
    hand: &'a Hand,
    /// Which item had a file.
    had: HashMap<&'a str, &'a str>,
    pub taken: HashSet<String>,
    pub out: Old,
}

pub fn build(folders: &[Folder], trees: &BTreeMap<String, Tree>, shapes: &[(usize, Arc<Vec<One>>)], old: &Old, attic: &Attic, hand: &Hand, casts: &[Cast]) -> Old {
    let mut had = HashMap::new();
    for k in attic.values().map(|x| &x.1).chain(old.values()) {
        for f in &k.item.files {
            had.insert(f.id.as_str(), k.item.id.as_str());
        }
    }
    let mut b = Builder { folders, trees, old, attic, hand, had, taken: HashSet::new(), out: HashMap::with_capacity(old.len()) };
    let (mut films, mut episodes, mut videos, mut extras, mut songs, mut photos, mut books) = (vec![], vec![], vec![], vec![], vec![], vec![], vec![]);
    for (n, l) in shapes {
        let Some(tree) = trees.get(&folders[*n].id) else { continue };
        for one in l.iter() {
            let Some(e) = entry(tree, &one.way) else { continue };
            let at = At { folder: *n, one, entry: e, id: hex(&e.id) };
            match &one.what {
                Says::Video { .. } if folders[*n].kind == FolderKind::Photos => photos.push(at),
                Says::Film { .. } => films.push(at),
                Says::Episode(_) => episodes.push(at),
                Says::Video { .. } => videos.push(at),
                Says::Extra { .. } => extras.push(at),
                Says::Song { .. } => songs.push(at),
                Says::Photo { .. } => photos.push(at),
                Says::Book | Says::AudioBook { .. } => books.push(at),
            }
        }
    }
    let mut owners = Owners::default();
    b.shows(episodes, &mut owners);
    b.films(films, &mut owners);
    for v in videos {
        if let Says::Video { title, date } = &v.one.what {
            let id = b.names(&[vec![(v.id.as_str(), v.entry.added)]]).remove(0);
            let name = Facts { name: Some(title.clone()), date: date.clone(), year: date.as_ref().and_then(|d| d[..4].parse().ok()), ..Facts::default() };
            b.put(Sort::Video, id, "", name, &[v], None, String::new());
        }
    }
    b.extras(extras, &owners);
    b.music(songs);
    b.photos(photos);
    b.books(books);
    b.podcasts(casts);
    b.out
}

/// Whose a folder is, for extras.
#[derive(Default)]
struct Owners {
    /// By folder: the items, and how the names of their files begin.
    by_dir: HashMap<(usize, String), Vec<(String, String)>>,
}
impl Owners {
    fn add(&mut self, folder: usize, dir: &str, id: &str, stem: &str) {
        let l = self.by_dir.entry((folder, dir.into())).or_default();
        if !l.iter().any(|x| x.0 == id && x.1 == stem) {
            l.push((id.into(), stem.into()));
        }
    }
    fn of(&self, folder: usize, dir: &str, begins: &str) -> Option<&str> {
        let mut dir = dir;
        loop {
            if let Some(l) = self.by_dir.get(&(folder, dir.to_string())) {
                let named = l.iter().filter(|x| !begins.is_empty() && !x.1.is_empty() && (x.1.starts_with(begins) || begins.starts_with(&x.1))).max_by_key(|x| x.1.len());
                let one = l.first().filter(|f| l.iter().all(|x| x.0 == f.0));
                if let Some(x) = named.or(one) {
                    return Some(&x.0);
                }
            }
            if dir.is_empty() {
                return None;
            }
            dir = split(dir).0;
        }
    }
}

struct Show<'a> {
    title: String,
    year: i32,
    ids: BTreeMap<String, String>,
    dirs: Vec<(usize, String)>,
    /// Whether the title is from a folder.
    good: bool,
    /// What 0.3.0 called it, and how often.
    keys: BTreeMap<String, usize>,
    parts: Vec<At<'a>>,
}

impl<'a> Builder<'a> {
    pub fn was(&self, id: &str) -> Option<&'a Kept> {
        self.old.get(id).or_else(|| self.attic.get(id).map(|x| &x.1))
    }
    pub fn tree(&self, folder: usize) -> &'a Tree {
        // Every file came out of one of these.
        self.trees.get(&self.folders[folder].id).expect("a folder with files has a tree")
    }

    /// The numbers of items by their files (number and time it came): the ones they had, otherwise that of the first file.
    pub fn names(&mut self, groups: &[Vec<(&str, i64)>]) -> Vec<String> {
        let mut out: Vec<Option<String>> = vec![None; groups.len()];
        // First those that still have the file they are named after.
        for own in [true, false] {
            for (g, o) in groups.iter().zip(&mut out).filter(|x| x.1.is_none()) {
                // The first of them, when it still is one: somebody who joins films keeps the one that was named first.
                let lead = g.first().filter(|(f, _)| own && self.had.get(f) == Some(f) && !self.taken.contains(*f)).map(|(f, _)| (*f, *f));
                let best = lead.or_else(|| {
                    g.iter()
                        .filter_map(|(f, _)| self.had.get(f).map(|i| (*i, *f)))
                        .filter(|(i, f)| (!own || i == f) && !self.taken.contains(*i))
                        .min_by_key(|(i, _)| (self.was(i).map_or(0, |k| k.item.added), *i))
                });
                if let Some((i, _)) = best {
                    self.taken.insert(i.into());
                    *o = Some(i.into());
                }
            }
        }
        for (g, o) in groups.iter().zip(&mut out).filter(|x| x.1.is_none()) {
            let mut l = g.clone();
            l.sort_by_key(|x| x.1);
            let id = l.iter().map(|x| x.0.to_string()).chain((0..).map(|n| hex(&number(&format!("{}\n{n}", g[0].0))))).find(|i| !self.taken.contains(i)).unwrap_or_default();
            self.taken.insert(id.clone());
            *o = Some(id);
        }
        out.into_iter().flatten().collect()
    }

    /// The numbers of albums: what they are made of, best first, and the items in them. Each keeps the one it had with most of its items, also under another name.
    pub fn numbers(&mut self, l: &[(Vec<String>, Vec<&str>)]) -> Vec<String> {
        let mut had: Vec<(usize, usize, &str)> = vec![];
        for (n, (_, items)) in l.iter().enumerate() {
            let mut votes: BTreeMap<&str, usize> = BTreeMap::new();
            for k in items.iter().filter_map(|i| self.was(i)).filter(|k| !k.item.parent.is_empty()) {
                *votes.entry(&k.item.parent).or_default() += 1;
            }
            had.extend(votes.into_iter().map(|(id, v)| (v, n, id)));
        }
        had.sort_by_key(|x| (std::cmp::Reverse(x.0), x.1));
        let mut out: Vec<Option<String>> = vec![None; l.len()];
        for (_, n, id) in had {
            if out[n].is_none() && self.taken.insert(id.into()) {
                out[n] = Some(id.into());
            }
        }
        for ((of, _), o) in l.iter().zip(&mut out).filter(|x| x.1.is_none()) {
            let last = of.last().cloned().unwrap_or_default();
            *o = of.iter().cloned().chain((1..).map(|n| format!("{last}\n{n}"))).map(|i| hex(&number(&i))).find(|i| self.taken.insert(i.clone()));
        }
        out.into_iter().flatten().collect()
    }

    // ---- films

    fn films(&mut self, mut l: Vec<At<'a>>, owners: &mut Owners) {
        l.sort_by(|a, b| (a.folder, &a.one.way).cmp(&(b.folder, &b.one.way)));
        struct Group<'a> {
            title: String,
            year: i32,
            ids: BTreeMap<String, String>,
            own: Option<(usize, String)>,
            files: Vec<At<'a>>,
        }
        // The years a title has in one folder: a file without one is that film.
        let mut years: HashMap<(usize, &str, String), HashSet<i32>> = HashMap::new();
        for a in &l {
            if let Says::Film { title, year, .. } = &a.one.what
                && *year > 0
            {
                years.entry((a.folder, a.dir(), same(title))).or_default().insert(*year);
            }
        }
        let known: Vec<i32> = l
            .iter()
            .map(|a| match &a.one.what {
                Says::Film { title, year: 0, .. } => years.get(&(a.folder, a.dir(), same(title))).filter(|y| y.len() == 1).and_then(|y| y.iter().next().copied()).unwrap_or(0),
                Says::Film { year, .. } => *year,
                _ => 0,
            })
            .collect();
        drop(years);
        let mut groups: Vec<Group<'a>> = vec![];
        let mut by_name: HashMap<(usize, String, i32, String), usize> = HashMap::new();
        let mut by_id: HashMap<(usize, String, String), usize> = HashMap::new();
        for (a, year) in l.into_iter().zip(known) {
            let Says::Film { title, ids, own, .. } = &a.one.what else { continue };
            let plain = same(title);
            let plain = if plain.is_empty() { title.to_lowercase() } else { plain };
            // Without a year the same name elsewhere can be another film.
            let key = (a.folder, plain, year, if year == 0 { own.clone().unwrap_or_else(|| a.dir().into()) } else { String::new() });
            let alone = self.hand.parted.contains(&a.id);
            let other = |g: &Group| ids.iter().any(|(k, v)| g.ids.get(k).is_some_and(|x| x != v));
            let at = ids.iter().find_map(|(k, v)| by_id.get(&(a.folder, k.clone(), v.clone()))).or_else(|| by_name.get(&key).filter(|g| !other(&groups[**g]))).filter(|_| !alone).copied();
            let at = at.unwrap_or_else(|| {
                groups.push(Group { title: title.clone(), year, ids: BTreeMap::new(), own: None, files: vec![] });
                groups.len() - 1
            });
            if !alone {
                by_name.entry(key).or_insert(at);
            }
            for (k, v) in ids {
                if !alone {
                    by_id.entry((a.folder, k.clone(), v.clone())).or_insert(at);
                }
                groups[at].ids.entry(k.clone()).or_insert_with(|| v.clone());
            }
            if groups[at].own.is_none() {
                groups[at].own = own.clone().map(|o| (a.folder, o));
            }
            groups[at].files.push(a);
        }
        // What somebody said is one film.
        let of: HashMap<String, usize> =
            if self.hand.joined.is_empty() { HashMap::new() } else { groups.iter().enumerate().flat_map(|(n, g)| g.files.iter().map(move |f| (f.id.clone(), n))).collect() };
        for l in &self.hand.joined {
            let mut at: Vec<usize> = vec![];
            for g in l.iter().filter_map(|f| of.get(f)) {
                if !at.contains(g) {
                    at.push(*g);
                }
            }
            for n in at.iter().skip(1) {
                let files = std::mem::take(&mut groups[*n].files);
                groups[at[0]].files.extend(files);
            }
            // The one that was named first gives its number.
            if let Some(g) = at.first().map(|n| &mut groups[*n])
                && let Some(n) = l.iter().find_map(|f| g.files.iter().position(|x| x.id == *f))
            {
                g.files[..=n].rotate_right(1);
            }
        }
        groups.retain(|g| !g.files.is_empty());
        let ids = {
            let files: Vec<Vec<(&str, i64)>> = groups.iter().map(|g| g.files.iter().map(|f| (f.id.as_str(), f.entry.added)).collect()).collect();
            self.names(&files)
        };
        for (g, id) in groups.into_iter().zip(ids) {
            for f in &g.files {
                owners.add(f.folder, f.dir(), &id, f.stem());
                if let Says::Film { own: Some(o), .. } = &f.one.what {
                    owners.add(f.folder, o, &id, f.stem());
                }
            }
            let name = Facts { name: Some(g.title), year: Some(g.year).filter(|y| *y > 0), ids: g.ids, ..Facts::default() };
            self.put(Sort::Movie, id, "", name, &g.files, g.own.as_ref().map(|o| o.1.as_str()), String::new());
        }
    }

    // ---- shows

    fn shows(&mut self, mut l: Vec<At<'a>>, owners: &mut Owners) {
        l.sort_by(|a, b| (a.folder, &a.one.way).cmp(&(b.folder, &b.one.way)));
        fn said<'x>(a: &At<'x>) -> Option<&'x names::Episode> {
            let one: &'x One = a.one;
            if let Says::Episode(e) = &one.what { Some(e) } else { None }
        }
        // A show where only some files say the year is one show.
        let mut years: HashMap<String, HashSet<i32>> = HashMap::new();
        for e in l.iter().filter_map(said).filter(|e| e.year > 0) {
            years.entry(same(&e.show)).or_default().insert(e.year);
        }
        let old_names = show_ids(l.iter().filter(|a| self.folders[a.folder].id == "films").filter_map(said).filter(|e| !e.key.is_empty()).map(|e| e.key.clone()));
        let mut shows: Vec<Show<'a>> = vec![];
        let mut by_name: HashMap<(String, i32), usize> = HashMap::new();
        let mut by_id: HashMap<(String, String), usize> = HashMap::new();
        for a in l {
            let Some(e) = said(&a) else { continue };
            let plain = same(&e.show);
            let year = if e.year > 0 { e.year } else { years.get(&plain).filter(|y| y.len() == 1).and_then(|y| y.iter().next().copied()).unwrap_or(0) };
            let at = e.ids.iter().find_map(|(k, v)| by_id.get(&(k.clone(), v.clone()))).or_else(|| by_name.get(&(plain.clone(), year))).copied().unwrap_or_else(|| {
                shows.push(Show { title: e.show.clone(), year, ids: BTreeMap::new(), dirs: vec![], good: false, keys: BTreeMap::new(), parts: vec![] });
                shows.len() - 1
            });
            by_name.entry((plain, year)).or_insert(at);
            let s = &mut shows[at];
            for (k, v) in &e.ids {
                by_id.entry((k.clone(), v.clone())).or_insert(at);
                s.ids.entry(k.clone()).or_insert_with(|| v.clone());
            }
            if e.deep > 0 {
                let above: Vec<&str> = a.dir().split('/').collect();
                let dir = (a.folder, above[..(above.len() + 1).saturating_sub(e.deep).clamp(1, above.len())].join("/"));
                if !s.dirs.contains(&dir) {
                    s.dirs.push(dir);
                }
                if !std::mem::replace(&mut s.good, true) {
                    s.title.clone_from(&e.show);
                }
            }
            if self.folders[a.folder].id == "films" && !e.key.is_empty() {
                *s.keys.entry(e.key.clone()).or_default() += 1;
            }
            s.parts.push(a);
        }
        // What somebody said is one show.
        for l in &self.hand.shows {
            let mut to: Option<usize> = None;
            for key in l {
                let Some(n) = shows.iter().position(|s| !s.parts.is_empty() && show_key(&s.title, s.year) == *key) else { continue };
                let Some(to) = to else {
                    to = Some(n);
                    continue;
                };
                let parts = std::mem::take(&mut shows[n].parts);
                shows[to].parts.extend(parts);
                let dirs = std::mem::take(&mut shows[n].dirs);
                shows[to].dirs.extend(dirs);
            }
        }
        shows.retain(|s| !s.parts.is_empty());
        let ids = self.show_numbers(&shows);
        let mut called: HashSet<String> = HashSet::new();
        // Names that were given stay; then those of 0.3.0; then new ones.
        let mut names: Vec<String> = ids.iter().map(|i| self.was(i).map(|k| k.item.old.clone()).filter(|o| !o.is_empty() && called.insert(o.clone())).unwrap_or_default()).collect();
        for (s, n) in shows.iter().zip(&mut names).filter(|x| x.1.is_empty()) {
            let most = s.keys.iter().max_by_key(|x| (x.1, std::cmp::Reverse(x.0)));
            if let Some(o) = most.and_then(|k| old_names.get(k.0)).filter(|o| !called.contains(*o)) {
                called.insert(o.clone());
                n.clone_from(o);
            }
        }
        for (s, n) in shows.iter().zip(&mut names).filter(|x| x.1.is_empty()) {
            let plain = same(&s.title);
            if let Some(o) = [plain.clone(), format!("{plain}-{}", s.year)].into_iter().find(|o| !called.contains(o)) {
                called.insert(o.clone());
                *n = o;
            }
        }
        for ((s, id), old) in shows.into_iter().zip(ids).zip(names) {
            self.show(s, id, old, owners);
        }
    }

    fn show_numbers(&mut self, shows: &[Show]) -> Vec<String> {
        let key = |f: &Facts| (same(f.name.as_deref().unwrap_or("")), f.year.unwrap_or(0));
        let by_key: HashMap<(String, i32), &str> = self.old.values().filter(|k| k.item.sort == Sort::Show).map(|k| (key(&k.item.layers.name), k.item.id.as_str())).collect();
        let mut out: Vec<Option<String>> = vec![None; shows.len()];
        for (s, o) in shows.iter().zip(&mut out) {
            if let Some(i) = by_key.get(&(same(&s.title), s.year)).filter(|i| !self.taken.contains(**i)) {
                self.taken.insert(i.to_string());
                *o = Some(i.to_string());
            }
        }
        for (s, o) in shows.iter().zip(&mut out).filter(|x| x.1.is_none()) {
            // It is called another way now: most of its files say who it was.
            let mut votes: BTreeMap<&str, usize> = BTreeMap::new();
            for i in s.parts.iter().filter_map(|p| self.had.get(p.id.as_str())).filter_map(|i| self.was(i)).map(|k| k.item.show.as_str()).filter(|i| !i.is_empty() && !self.taken.contains(*i)) {
                *votes.entry(i).or_default() += 1;
            }
            let id = votes.into_iter().max_by_key(|x| x.1).map(|x| x.0.to_string());
            let folder = s.parts.first().map_or("", |p| self.folders[p.folder].id.as_str());
            let id = id.unwrap_or_else(|| hex(&number(&format!("show\n{folder}\n{}/{}", same(&s.title), s.year))));
            self.taken.insert(id.clone());
            *o = Some(id);
        }
        out.into_iter().flatten().collect()
    }

    fn show(&mut self, s: Show<'a>, id: String, old: String, owners: &mut Owners) {
        let mut seasons: BTreeMap<i32, BTreeMap<(i32, i32), Vec<At<'a>>>> = BTreeMap::new();
        // Episodes somebody put in another place, by their files.
        let placed: HashMap<&str, &Facts> = self.hand.facts.values().filter(|(o, _)| o.sort == Sort::Episode).flat_map(|(o, f)| o.files.iter().map(move |x| (x.as_str(), f))).collect();
        for a in s.parts {
            let Says::Episode(e) = &a.one.what else { continue };
            // An NFO that was read knows the place better than the name.
            let was = self.had.get(a.id.as_str()).and_then(|i| self.was(i)).filter(|k| k.item.sort == Sort::Episode);
            let nfo = was.map(|k| &k.item.layers.nfo);
            // "137" of all seasons is the 12th of the fifth, when somebody outside knows that.
            let place = was.and_then(|k| k.place).filter(|p| e.absolute && p.0 == e.number);
            let hand = self.had.get(a.id.as_str()).and_then(|i| self.hand.facts.get(*i)).map(|h| &h.1).or_else(|| placed.get(a.id.as_str()).copied());
            let season = hand.and_then(|h| h.season).or_else(|| nfo.and_then(|n| n.season)).or(place.map(|p| p.1)).unwrap_or(e.season);
            let number = hand.and_then(|h| h.number).or_else(|| nfo.and_then(|n| n.number)).or(place.map(|p| p.2)).unwrap_or(e.number);
            seasons
                .entry(season)
                .or_default()
                .entry((
                    number,
                    if number == e.number {
                        e.last
                    } else if place.is_some_and(|p| p.2 == number) && e.last > 0 {
                        e.last - e.number + number
                    } else {
                        0
                    },
                ))
                .or_default()
                .push(a);
        }
        let first = seasons.values().flat_map(|x| x.values()).flatten().map(|a| a.entry.added).min().unwrap_or(0);
        let folder = seasons.values().flat_map(|x| x.values()).flatten().map(|a| a.folder).min().unwrap_or(0);
        for (f, d) in &s.dirs {
            owners.add(*f, d, &id, "");
        }
        let all = |kinds: &dyn Fn(usize, &str) -> Vec<Picture>, dirs: &[(usize, String)]| dirs.iter().flat_map(|(f, d)| kinds(*f, d)).collect::<Vec<_>>();
        let pictures = |f: usize, d: &str, w: Whose| beside::all(self.tree(f), Path::new(&self.folders[f].path), d, &[w]);
        let show_pictures = all(&|f, d| pictures(f, d, Whose::Folder), &s.dirs);
        let nfo = s.dirs.iter().find_map(|(f, d)| self.nfo(*f, d, &["tvshow.nfo"]));
        // What each season and episode needs, worked out before anything is put away.
        let mut lists = vec![];
        for (n, parts) in seasons {
            let mut dirs: Vec<(usize, String)> = vec![];
            for a in parts.values().flatten() {
                let d = (a.folder, a.dir().to_string());
                if names::season(split(&d.1).1).is_some() && !s.dirs.contains(&d) && !dirs.contains(&d) {
                    dirs.push(d);
                }
            }
            let mut p = all(&|f, d| pictures(f, d, Whose::Season(n)), &s.dirs);
            p.extend(all(&|f, d| pictures(f, d, Whose::Folder), &dirs));
            let nfo = dirs.iter().find_map(|(f, d)| self.nfo(*f, d, &["season.nfo"]));
            lists.push((n, p, nfo, parts));
        }
        let of = |k: &Folder| k.id.clone();
        let show_folder = of(&self.folders[folder]);
        let name = Facts { name: Some(s.title), year: Some(s.year).filter(|y| *y > 0), ids: s.ids, ..Facts::default() };
        self.keep(Item { id: id.clone(), sort: Sort::Show, folder: show_folder.clone(), old, added: first, ..Item::default() }, name, show_pictures, nfo);
        for (n, p, nfo, parts) in lists {
            let season = hex(&number(&format!("season\n{id}\n{n}")));
            self.taken.insert(season.clone());
            let added = parts.values().flatten().map(|a| a.entry.added).min().unwrap_or(0);
            let name = Facts { name: Some(if n == 0 { "Specials".into() } else { format!("Season {n}") }), season: Some(n), ..Facts::default() };
            self.keep(Item { id: season.clone(), sort: Sort::Season, folder: show_folder.clone(), parent: id.clone(), show: id.clone(), added, ..Item::default() }, name, p, nfo);
            let ids = {
                let files: Vec<Vec<(&str, i64)>> = parts.values().map(|l| l.iter().map(|f| (f.id.as_str(), f.entry.added)).collect()).collect();
                self.names(&files)
            };
            for (((number, last), l), eid) in parts.into_iter().zip(ids) {
                let e = l.iter().filter_map(|a| if let Says::Episode(e) = &a.one.what { Some(e) } else { None }).max_by_key(|e| !e.title.is_empty());
                let (title, date) = e.map(|e| (e.title.clone(), e.date.clone())).unwrap_or_default();
                let title = if title.is_empty() { if date.is_empty() { format!("Episode {number}") } else { date.clone() } } else { title };
                let name = Facts { name: Some(title), season: Some(n), number: Some(number), last: Some(last).filter(|l| *l > 0), date: Some(date).filter(|d| !d.is_empty()), ..Facts::default() };
                self.put(Sort::Episode, eid, &season, name, &l, None, id.clone());
            }
        }
    }

    // ---- extras

    fn extras(&mut self, l: Vec<At<'a>>, owners: &Owners) {
        for a in l {
            let Says::Extra { kind, title, owner, begins } = &a.one.what else { continue };
            let Some(parent) = owners.of(a.folder, owner, begins).map(String::from) else { continue };
            let id = self.names(&[vec![(a.id.as_str(), a.entry.added)]]).remove(0);
            let name = Facts { name: Some(title.clone()), ..Facts::default() };
            let kind = kind.to_string();
            self.put(Sort::Extra, id.clone(), &parent, name, &[a], None, String::new());
            if let Some(k) = self.out.get_mut(&id)
                && k.item.extra != kind
            {
                Arc::make_mut(&mut k.item).extra = kind;
            }
        }
    }

    // ---- putting them away

    /// An item with files. `own`: the folder that is only for it.
    #[allow(clippy::too_many_arguments)]
    pub fn put(&mut self, sort: Sort, id: String, parent: &str, name: Facts, l: &[At<'a>], own: Option<&str>, show: String) {
        let was = self.was(&id);
        let folder = l[0].folder;
        let mut files: Vec<File> = l.iter().map(|a| self.file(a, folder)).collect();
        tell_apart(&mut files);
        files.sort_by_key(|f| std::cmp::Reverse(rank(f)));
        let first = &l[0];
        let mut p = vec![];
        for a in l {
            let whose = if sort == Sort::Episode { Whose::Episode(a.stem()) } else { Whose::Named(a.stem()) };
            p.extend(beside::all(self.tree(a.folder), Path::new(&self.folders[a.folder].path), a.dir(), &[whose]));
        }
        if let Some(o) = own {
            p.extend(beside::all(self.tree(first.folder), Path::new(&self.folders[first.folder].path), o, &[Whose::Folder]));
        }
        // Of a video of the family nobody else has a picture, so it is one out of itself.
        if sort == Sort::Video && p.is_empty() && is_video(&first.one.way) {
            p.push(Picture { look: Look::Poster, at: beside::at(Path::new(&self.folders[first.folder].path), &first.one.way), ..Picture::default() });
        }
        let nfo = l.iter().find_map(|a| self.nfo(a.folder, a.dir(), &[&format!("{}.nfo", a.stem())])).or_else(|| {
            let o = own?;
            let d = self.tree(first.folder).get(o)?;
            let named = format!("{}.nfo", split(o).1);
            // The only one there is meant, whatever its name.
            let only = Some(d.files.iter().filter(|e| split_name(&e.name).1 == "nfo").collect::<Vec<_>>()).filter(|l| l.len() == 1).map(|l| l[0].name.clone()).unwrap_or_default();
            self.nfo(first.folder, o, &["movie.nfo", &named, &only]).or_else(|| self.nfo(first.folder, &join(o, "VIDEO_TS"), &["VIDEO_TS.nfo"]))
        });
        let added = was.map(|k| k.item.added).filter(|a| *a > 0).unwrap_or_else(|| l.iter().map(|a| a.entry.added).min().unwrap_or(0));
        let extra = was.map(|k| k.item.extra.clone()).unwrap_or_default();
        self.keep(Item { id, sort, folder: self.folders[first.folder].id.clone(), parent: parent.into(), show, files, added, extra, ..Item::default() }, name, p, nfo);
    }

    /// The first of these NFO files that is there: how it is now, and where.
    pub fn nfo(&self, folder: usize, dir: &str, names: &[&str]) -> Option<(u64, String)> {
        let d = self.tree(folder).get(dir)?;
        let e = names.iter().find_map(|n| d.files.iter().find(|e| e.name.eq_ignore_ascii_case(n)))?;
        let way = join(dir, &e.name);
        Some((stamp(&self.folders[folder].path, &way, e.size, e.changed), join(&self.folders[folder].id, &way)))
    }

    /// With what was known about it before.
    pub fn keep(&mut self, mut i: Item, name: Facts, pictures: Vec<Picture>, nfo: Option<(u64, String)>) {
        let was = self.was(&i.id).filter(|k| k.item.sort == i.sort);
        let mut k = Kept::default();
        if let Some(w) = was {
            (k.nfo, k.asked, k.level, k.source, k.place) = (w.nfo, w.asked, w.level, w.source.clone(), w.place);
            i.layers.nfo = w.item.layers.nfo.clone();
            // Another name is another question.
            let o = &w.item.layers.name;
            if (&o.name, o.year, &o.ids) == (&name.name, name.year, &name.ids)
                || matches!(i.sort, Sort::Season | Sort::Episode) && (o.season, o.number, o.last) == (name.season, name.number, name.last)
            {
                i.layers.outside = w.item.layers.outside.clone();
                i.layers.plug = w.item.layers.plug.clone();
                i.sure = w.item.sure;
            } else {
                (k.asked, k.level, k.source) = Default::default();
            }
            k.tags.clone_from(&w.tags);
            if i.sort != Sort::Artist {
                i.members.clone_from(&w.item.members);
            }
        }
        if let Some((_, f)) = self.hand.facts.get(&i.id) {
            i.layers.hand = f.clone().into();
        }
        if self.hand.matches.get(&i.id).is_some_and(|m| m.1 == "none") {
            i.sure = -1.0;
        }
        // Pictures beside it come from the listing each time; those the NFO names stay behind them.
        i.layers.nfo.pictures.retain(|p| !beside::is_beside(&p.at));
        i.layers.nfo.pictures.splice(0..0, pictures);
        match nfo {
            Some((stamp, way)) if stamp != k.nfo => k.todo = Some((stamp, way)),
            None if k.nfo > 0 => {
                k.nfo = 0;
                i.layers.nfo = Layer::from(Facts { pictures: std::mem::take(&mut i.layers.nfo.pictures).into_iter().filter(|p| beside::is_beside(&p.at)).collect(), ..Facts::default() });
            }
            _ => {}
        }
        i.layers.name = name.into();
        // Nothing new: the old one stays, which costs nothing.
        if let Some(w) = was
            && same_item(&w.item, &i)
        {
            (k.item, k.order) = (w.item.clone(), w.order.clone());
        } else {
            k.order = merge::finish(&mut i);
            k.item = Arc::new(i);
        }
        self.out.insert(k.item.id.clone(), k);
    }

    pub fn file(&self, a: &At, folder: usize) -> File {
        let was = self.had.get(a.id.as_str()).and_then(|i| self.was(i)).and_then(|k| k.item.files.iter().find(|f| f.id == a.id));
        let mut f = File {
            id: a.id.clone(),
            way: a.one.way.clone(),
            size: a.entry.size,
            changed: a.entry.changed,
            added: a.entry.added,
            node: a.entry.node,
            edition: self.hand.editions.get(&a.id).unwrap_or(&a.one.edition).clone(),
            parts: a.one.parts.clone(),
            ..File::default()
        };
        if let Some(w) = was.filter(|w| (w.size, w.changed) == (f.size, f.changed) && w.parts == f.parts) {
            f.inside = w.inside.clone();
            f.broken.clone_from(&w.broken);
            f.marks.clone_from(&w.marks);
        }
        let tree = self.tree(a.folder);
        for w in f.parts.iter().filter(|w| is_video(w)) {
            let Some(e) = entry(tree, w) else { continue };
            let (dir, name) = split(w);
            let beside = beside::words_and_sounds(tree, dir, split_name(name).0);
            let new = Rest { id: hex(&e.id), way: w.clone(), size: e.size, changed: e.changed, beside, ..Rest::default() };
            let had = was.and_then(|x| x.rest.iter().find(|r| (&r.id, r.size, r.changed) == (&new.id, new.size, new.changed)));
            f.rest.push(match had {
                Some(r) => Rest { inside: r.inside.clone(), broken: r.broken, ..new },
                None => new,
            });
        }
        if a.folder != folder {
            f.folder.clone_from(&self.folders[a.folder].id);
        }
        f.marks = marks(std::mem::take(&mut f.marks), self.hand.marks.get(&a.id));
        f.label = label(&f.inside, &a.one.label);
        f.beside = beside::words_and_sounds(self.tree(a.folder), a.dir(), a.stem());
        f.beside.extend(self.hand.words.get(&a.id).into_iter().flatten().cloned());
        f
    }
}

/// "thekeeperslog/2019": what a show is known by.
pub fn show_key(name: &str, year: i32) -> String {
    format!("{}/{year}", same(name))
}

/// How an NFO file is now, in one number. 0 stands for none, and 1 for one that has to be read again.
pub fn stamp(root: &str, way: &str, size: u64, changed: i64) -> u64 {
    let n = number(&format!("{root}/{way}\n{size}\n{changed}"));
    n[..8].iter().fold(0, |a, b| a << 8 | *b as u64) | 3
}

/// What a person said counts before what the file says, and that before what was found.
pub fn marks(mut l: Vec<Mark>, hand: Option<&Vec<Mark>>) -> Vec<Mark> {
    l.retain(|m| m.by != "hand");
    l.extend(hand.into_iter().flatten().cloned());
    let rank = |m: &Mark| ["hand", "file"].iter().position(|b| *b == m.by).unwrap_or(2);
    let best: HashMap<String, usize> = l.iter().fold(HashMap::new(), |mut b, m| {
        let r = b.entry(m.what.clone()).or_insert(9);
        *r = rank(m).min(*r);
        b
    });
    l.retain(|m| best.get(&m.what) == Some(&rank(m)));
    l.sort_by(|a, b| (a.from, a.to, &a.what).cmp(&(b.from, b.to, &b.what)));
    l
}

/// Without `facts`, which are made of the rest.
fn same_item(a: &Item, b: &Item) -> bool {
    a.layers == b.layers
        && a.files == b.files
        && (a.sort, a.added, a.sure) == (b.sort, b.added, b.sure)
        && [&a.folder, &a.old, &a.parent, &a.show, &a.extra] == [&b.folder, &b.old, &b.parent, &b.show, &b.extra]
        && a.members == b.members
        && a.more == b.more
}

/// "4K HDR", from what is in the file, or else from its name.
pub fn label(i: &Inside, name: &str) -> String {
    let Some(p) = i.picture() else { return name.into() };
    let mut l = vec![];
    // Wide films are less high than their name says.
    l.push(match (p.wide, p.high) {
        (w, h) if w >= 3200 || h >= 1800 => "4K",
        (w, h) if w >= 1800 || h >= 1000 => "Full HD",
        (w, h) if w >= 1200 || h >= 700 => "HD",
        (0, 0) => "",
        _ => "Standard",
    });
    l.push(match p.range {
        Range::Sdr => "",
        Range::Dolby => "Dolby Vision",
        Range::Plus => "HDR10+",
        _ => "HDR",
    });
    if name.split(' ').any(|w| w == "3D") {
        l.push("3D");
    }
    l.retain(|x| !x.is_empty());
    let mut l = l.join(" ");
    // The language stands behind the rest in a name.
    if let Some(w) = name.split(' ').next_back().filter(|w| !w.is_empty() && lectusplay_core::LANGUAGES.contains(w)) {
        l = format!("{l} {w}").trim().into();
    }
    l
}

/// Versions that look the same are told apart by the languages that are spoken in them: "Full HD French".
pub fn tell_apart(files: &mut [File]) {
    // Without the languages that stand at the end.
    let plain = |l: &str| {
        let mut w: Vec<&str> = l.split(' ').collect();
        while w.last().is_some_and(|w| LANGUAGES[1..].contains(&w.trim_end_matches(','))) {
            w.pop();
        }
        w.join(" ")
    };
    let spoken = |f: &File| {
        let mut l: Vec<&str> = f.inside.of(What::Audio).filter(|s| !s.comment).map(|s| LANGUAGES[language_of_code(&s.language) as usize]).filter(|l| !l.is_empty()).collect();
        let mut had = HashSet::new();
        l.retain(|x| had.insert(*x));
        l.truncate(3);
        l.join(", ")
    };
    let all: Vec<_> = files.iter().map(|f| ((f.edition.clone(), plain(&f.label)), spoken(f))).collect();
    for (f, (key, own)) in files.iter_mut().zip(&all).filter(|x| !x.1.1.is_empty()) {
        if all.iter().any(|(k, other)| k == key && !other.is_empty() && other != own) {
            f.label = format!("{} {own}", key.1).trim().into();
        }
    }
}

/// The best plays first: not in 3D, the whole and usual version, sharp, large.
pub fn rank(f: &File) -> (bool, bool, u32, u64) {
    let sharp = match f.label.split(' ').next().unwrap_or("") {
        "4K" => 4,
        "Full" => 3,
        "HD" => 2,
        "Standard" => 1,
        _ => 0,
    };
    (!f.label.contains("3D"), f.edition.is_empty(), sharp, f.size)
}
