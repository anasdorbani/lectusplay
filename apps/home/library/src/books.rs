//! Books and audiobooks: which files are one book, and what is known about it.

use crate::beside::{self, Whose};
use crate::build::{At, Builder};
use crate::music::{base, folder_says, inner};
use crate::pages::BOOKS;
use crate::shape::{One, Says};
use crate::tags::Tags;
use crate::tree::{Tree, below, is_book, is_sound, join, split};
use crate::{Item, More, names};
use lectusplay_convert::Inside;
use lectusplay_core::folder::split_name;
use lectusplay_know::{Facts, Job, Look, Picture, Role, Sort};
use regex::Regex;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::LazyLock;

static PLACE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^\d{1,3}(?:\D|$)|(?:^|\D)\d{1,3}$|\b(?:part|pt|chapter|kapitel|chapitre|track|disc|cd)[\s._-]*\d{1,3}\b").expect("place"));

fn is_whole(name: &str) -> bool {
    split_name(name).1 == "m4b"
}

pub fn shape(tree: &Tree, unit: &str) -> Vec<One> {
    let mut to = vec![];
    // By the folder of the book, the sounds with their disc.
    let mut sounds: BTreeMap<String, Vec<(i32, String, String)>> = BTreeMap::new();
    let dirs: Vec<&str> = if unit.is_empty() { vec![""] } else { below(tree, unit).map(|x| x.0.as_str()).collect() };
    let one = |way: String, parts: Vec<String>, what: Says| One { way, parts, edition: String::new(), label: String::new(), what };
    for dir in dirs {
        let Some(d) = tree.get(dir) else { continue };
        for e in &d.files {
            let way = join(dir, &e.name);
            if is_book(&e.name) {
                to.push(one(way, vec![], Says::Book));
            } else if is_sound(&e.name) || is_whole(&e.name) {
                let (base, disc) = base(dir);
                sounds.entry(base).or_default().push((disc, names::order(split_name(&e.name).0), way));
            }
        }
    }
    for (base, mut l) in sounds {
        l.sort();
        let stem = |w: &str| split_name(split(w).1).0.to_string();
        let discs = l.iter().all(|x| x.0 > 0);
        // An M4B is mostly a whole book, and "Harbour 2.m4b" the next one.
        let place = |w: &str| if is_whole(w) { names::part(&stem(w)).is_some() } else { PLACE.is_match(&stem(w)) };
        let parts = l.len() > 1 && !base.is_empty() && (discs || l.iter().filter(|x| place(&x.2)).count() * 2 > l.len());
        if parts {
            let mut ways = l.into_iter().map(|x| x.2);
            let Some(first) = ways.next() else { continue };
            to.push(one(first, ways.collect(), Says::AudioBook { base }));
        } else {
            to.extend(l.into_iter().map(|x| one(x.2, vec![], Says::AudioBook { base: String::new() })));
        }
    }
    to
}

/// What the file says, as facts.
pub fn facts(t: &Tags) -> Facts {
    let some = |s: &String| Some(s.clone()).filter(|s| !s.is_empty());
    let role = |job: Job, part: &'static str| move |n: &String| Role { name: n.clone(), part: part.into(), job, ..Role::default() };
    Facts {
        name: some(&t.title),
        sort: some(&t.sort),
        about: some(&t.about),
        year: t.year(),
        date: some(&t.date).filter(|d| d.len() == 10),
        genres: t.genres.clone(),
        studios: some(&t.publisher).into_iter().collect(),
        people: t.artists.iter().map(role(Job::Writer, "Author")).chain(t.composers.iter().map(role(Job::Actor, "Reader"))).collect(),
        collection: some(&t.album).map(|s| (s, String::new())),
        number: Some(t.track).filter(|n| *n > 0),
        ids: t.ids.iter().filter(|(k, _)| *k == "isbn").map(|(k, v)| (k.clone(), v.clone())).collect(),
        ..Facts::default()
    }
}

impl<'a> Builder<'a> {
    pub(crate) fn books(&mut self, mut l: Vec<At<'a>>) {
        l.sort_by(|a, b| (a.folder, &a.one.way).cmp(&(b.folder, &b.one.way)));
        // The same name as EPUB and PDF is one book.
        let mut groups: BTreeMap<(usize, &str, String), Vec<At<'a>>> = BTreeMap::new();
        for a in l {
            let sound = matches!(a.one.what, Says::AudioBook { .. });
            let name = if sound { split(&a.one.way).1.to_string() } else { a.stem().to_lowercase() };
            groups.entry((a.folder, a.dir(), name)).or_default().push(a);
        }
        let mut groups: Vec<Vec<At<'a>>> = groups.into_values().collect();
        let kind = |a: &At| BOOKS.iter().position(|b| *b == split_name(&a.one.way).1).unwrap_or(9);
        groups.iter_mut().for_each(|g| g.sort_by_key(kind));
        let ids = {
            // With the parts: a book keeps its number when there is a new first one.
            let part = |a: &At, w: &str| crate::tree::entry(self.tree(a.folder), w).map(|e| (crate::tree::hex(&e.id), e.added));
            let all: Vec<Vec<(String, i64)>> =
                groups.iter().map(|g| g.iter().flat_map(|a| std::iter::once((a.id.clone(), a.entry.added)).chain(a.one.parts.iter().filter_map(|w| part(a, w)))).collect()).collect();
            let files: Vec<Vec<(&str, i64)>> = all.iter().map(|g| g.iter().map(|x| (x.0.as_str(), x.1)).collect()).collect();
            self.names(&files)
        };
        for (g, id) in groups.into_iter().zip(ids) {
            self.book(id, &g);
        }
    }

    fn book(&mut self, id: String, g: &[At<'a>]) {
        let a = &g[0];
        let was = self.was(&id);
        let (tags, sound) = (was.and_then(|k| k.tags.clone()).unwrap_or_default(), matches!(a.one.what, Says::AudioBook { .. }));
        let folder = match &a.one.what {
            Says::AudioBook { base } if !base.is_empty() => base.as_str(),
            _ => "",
        };
        // What the names say, for what the file does not.
        let (by, title, year) = folder_says(&if folder.is_empty() { join(split(a.dir()).1, a.stem()) } else { folder.to_string() });
        let mut f = facts(&tags);
        f.name.get_or_insert(title.replace('_', " "));
        if f.year.is_none() && year > 0 {
            f.year = Some(year);
        }
        // The folder above a single file may be anything.
        if f.people.is_empty()
            && let Some(by) = by.filter(|b| !folder.is_empty() || a.stem().contains(&format!("{b} - ")))
        {
            f.people.push(Role { name: by, part: "Author".into(), job: Job::Writer, ..Role::default() });
        }
        let files: Vec<_> = g
            .iter()
            .map(|a| {
                let mut f = self.file(a, a.folder);
                f.beside.clear();
                f
            })
            .collect();
        let parts = was.filter(|_| files[0].inside != Inside::default()).and_then(|k| k.item.more.as_ref()).map(|m| m.parts.clone()).unwrap_or_default();
        let ms = if parts.is_empty() { files[0].inside.ms } else { parts.iter().map(|p| p.ms).sum() };
        f.minutes = Some((ms / 60_000) as u32).filter(|m| *m > 0);

        // Pictures and OPF files beside it; those with a common name only when nothing else is there.
        let root = Path::new(&self.folders[a.folder].path);
        let tree = self.tree(a.folder);
        let mut p = beside::all(tree, root, a.dir(), &[Whose::Named(a.stem())]);
        let mut dirs = vec![];
        if !folder.is_empty() {
            dirs.push(folder);
        }
        if !dirs.contains(&a.dir()) && !a.dir().is_empty() {
            dirs.push(a.dir());
        }
        dirs.retain(|d| tree.get(*d).is_some_and(|x| x.files.iter().filter(|e| is_book(&e.name) || is_sound(&e.name) || is_whole(&e.name)).all(|e| ours(g, &join(d, &e.name)))));
        for d in &dirs {
            p.extend(beside::all(tree, root, d, &[Whose::Folder]));
        }
        if !p.iter().any(|p| p.look == Look::Poster) && tags.cover {
            p.push(self.inner_of(a));
        }
        let named = format!("{}.opf", a.stem());
        let nfo = self.nfo(a.folder, a.dir(), &[&named]).or_else(|| dirs.iter().find_map(|d| self.nfo(a.folder, d, &["metadata.opf"])));
        let more = (!parts.is_empty()).then(|| Box::new(More { parts, ..More::default() }));
        let added = was.map(|k| k.item.added).filter(|a| *a > 0).unwrap_or_else(|| g.iter().map(|a| a.entry.added).min().unwrap_or(0));
        let sort = if sound { Sort::AudioBook } else { Sort::Book };
        self.keep(Item { id, sort, folder: self.folders[a.folder].id.clone(), files, added, more, ..Item::default() }, f, p, nfo);
    }
    fn inner_of(&self, a: &At) -> Picture {
        inner(&self.path(a))
    }
}

/// Whether a file is one of a book, also as a part.
fn ours(g: &[At], way: &str) -> bool {
    g.iter().any(|a| a.one.way == way || a.one.parts.iter().any(|p| p == way))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::Entry;
    use std::sync::Arc;

    fn said(unit: &str, ways: &[&str]) -> Vec<String> {
        let mut t = Tree::new();
        for w in ways {
            let (d, n) = split(w);
            let mut up = d;
            while !up.is_empty() {
                up = split(up).0;
                t.entry(up.into()).or_default();
            }
            Arc::make_mut(t.entry(d.into()).or_default()).files.push(Entry { name: n.into(), ..Entry::default() });
        }
        shape(&t, unit).into_iter().map(|o| format!("{}+{}", o.way, o.parts.len())).collect()
    }

    #[test]
    fn what_is_one_book() {
        assert_eq!(said("A", &["A/Fog/01.mp3", "A/Fog/02.mp3", "A/Fog/10.mp3", "A/Fog/cover.jpg"]), ["A/Fog/01.mp3+2"]);
        assert_eq!(said("A", &["A/Fog/CD1/b 1.mp3", "A/Fog/CD1/b 2.mp3", "A/Fog/CD2/a.mp3"]), ["A/Fog/CD1/b 1.mp3+2"]);
        assert_eq!(said("A", &["A/Fog.mp3", "A/Lamps.mp3", "A/Rain.mp3"]), ["A/Fog.mp3+0", "A/Lamps.mp3+0", "A/Rain.mp3+0"]);
        assert_eq!(said("A", &["A/Harbour 1.m4b", "A/Harbour 2.m4b"]), ["A/Harbour 1.m4b+0", "A/Harbour 2.m4b+0"]);
        assert_eq!(said("A", &["A/Fog Part 1.m4b", "A/Fog Part 2.m4b"]), ["A/Fog Part 1.m4b+1"]);
        assert_eq!(said("A", &["A/Fog.epub", "A/Fog.pdf", "A/x.mkv"]), ["A/Fog.epub+0", "A/Fog.pdf+0"]);
        // Files at the top never belong together.
        assert_eq!(said("", &["01.mp3", "02.mp3"]), ["01.mp3+0", "02.mp3+0"]);
    }
}
