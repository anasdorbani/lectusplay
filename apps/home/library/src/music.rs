//! From songs to albums and artists. What stands in the files counts, and names of files and folders only where they say nothing.

use crate::beside::{self, Whose};
use crate::build::{At, Builder};
use crate::shape::{One, Says};
use crate::tags::Tags;
use crate::tree::{Tree, below, hex, is_sound, join, split};
use crate::{Item, More, Named, names};
use lectusplay_convert::Inside;
use lectusplay_core::folder::{same, split_name};
use lectusplay_know::{Facts, Job, Look, Picture, Role, Sort};
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, LazyLock};

pub const VARIOUS: &str = "Various Artists";
static NUMBERED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:(\d)[-.])?(\d{1,3})(\s*[-._)]+\s*|\s+)(\S.*)$").expect("numbered"));
static DISC: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(.*?)[\s._(\[-]+(?:cd|disc|disk)[\s._-]*(\d{1,2})[)\]]?$").expect("disc"));
static YEAR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*[(\[]?((?:19|20)\d\d)[)\]]?\s*[-._ ]\s*(\S.*)$|^(.*\S)\s*[(\[]((?:19|20)\d\d)[)\]]\s*$").expect("year"));
static BRACKETS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s*[\[{][^\]}]*[\]}]\s*$").expect("brackets"));

/// The songs of one folder at the top and all below it.
pub fn shape(tree: &Tree, unit: &str) -> Vec<One> {
    let mut to = vec![];
    let dirs: Vec<&str> = if unit.is_empty() { vec![""] } else { below(tree, unit).map(|x| x.0.as_str()).collect() };
    for dir in dirs {
        let Some(d) = tree.get(dir) else { continue };
        let l: Vec<&str> = d.files.iter().filter(|e| is_sound(&e.name)).map(|e| e.name.as_str()).collect();
        // "99 Lamps" is a name, unless the others have numbers, too.
        let many = l.len() > 2 && l.iter().filter(|n| NUMBERED.is_match(n)).count() * 2 > l.len();
        for name in l {
            let stem = split_name(name).0;
            let c = NUMBERED.captures(stem).filter(|c| many || c[2].starts_with('0') || !c[3].trim().is_empty());
            let (disc, number, title) = c.map_or((0, 0, stem), |c| (c.get(1).map_or(0, |d| d.as_str().parse().unwrap_or(0)), c[2].parse().unwrap_or(0), c.get(4).map_or(stem, |t| t.as_str())));
            let title = title.replace('_', " ").split_whitespace().collect::<Vec<_>>().join(" ");
            to.push(One { way: join(dir, name), parts: vec![], edition: String::new(), label: String::new(), what: Says::Song { title, disc, number } });
        }
    }
    to
}

/// The folder of an album without the one of its disc, and which disc that is.
fn base(dir: &str) -> (String, i32) {
    let (above, last) = split(dir);
    if let Some(n) = names::part_folder(last) {
        return (above.into(), n as i32);
    }
    // "Songs of the Pier CD2"
    match DISC.captures(last) {
        Some(c) => (join(above, &c[1]), c[2].parse().unwrap_or(0)),
        None => (dir.into(), 0),
    }
}

/// "Ada Example - Songs of the Pier (1999) [FLAC]": who, what and when.
fn folder_says(base: &str) -> (Option<String>, String, i32) {
    let (above, last) = split(base);
    let mut name = BRACKETS.replace_all(last, "").to_string();
    let mut year = 0;
    if let Some(c) = YEAR.captures(&name) {
        let (y, n) = (c.get(1).or(c.get(4)), c.get(2).or(c.get(3)));
        year = y.and_then(|y| y.as_str().parse().ok()).unwrap_or(0);
        name = n.map_or(String::new(), |n| n.as_str().into());
    }
    let who = split(above).1;
    let mut by = Some(who.to_string()).filter(|w| !w.is_empty());
    if let Some((a, b)) = name.clone().split_once(" - ")
        && by.as_ref().is_none_or(|w| same(w) == same(a))
    {
        (by, name) = (Some(a.trim().into()), b.trim().into());
    }
    (by, if name.is_empty() { last.into() } else { name }, year)
}

/// What a name is compared by, also one of signs only.
fn key(name: &str) -> String {
    let s = same(name);
    if s.is_empty() { name.trim().to_lowercase() } else { s }
}
/// The number of an artist is made of the name, so it is the same in every folder.
fn artist_id(name: &str) -> String {
    hex(&crate::known::number(&format!("artist\n{}", key(name))))
}
fn named(l: &[String]) -> Vec<Named> {
    l.iter().map(|n| Named { name: n.clone(), id: artist_id(n) }).collect()
}
/// What most of them say; of equals the first.
fn most<T: Ord + Clone>(l: impl Iterator<Item = T>) -> Option<T> {
    let mut n: BTreeMap<T, (usize, usize)> = BTreeMap::new();
    for (at, x) in l.enumerate() {
        n.entry(x).or_insert((0, at)).0 += 1;
    }
    n.into_iter().max_by_key(|(_, (n, at))| (*n, std::cmp::Reverse(*at))).map(|x| x.0)
}
fn often<'a>(l: impl Iterator<Item = &'a String>, up_to: usize) -> Vec<String> {
    let mut n: Vec<(usize, &String)> = vec![];
    for x in l {
        match n.iter_mut().find(|y| y.1 == x) {
            Some(y) => y.0 += 1,
            None => n.push((1, x)),
        }
    }
    n.sort_by_key(|x| std::cmp::Reverse(x.0));
    n.into_iter().take(up_to).map(|x| x.1.clone()).collect()
}

struct Song<'a> {
    at: At<'a>,
    id: String,
    tags: Arc<Tags>,
    title: String,
    /// The folder of its album.
    base: String,
    disc: i32,
    track: i32,
    /// "" for one that stands alone.
    album: String,
    artists: Vec<String>,
    album_artists: Vec<String>,
    /// Nobody read it yet: it belongs nowhere until then.
    new: bool,
}

/// The folder of an album, the places of its songs, and these.
type Copy<'a> = (String, HashSet<(i32, i32)>, Vec<Song<'a>>);

#[derive(Default)]
struct Artist {
    name: String,
    sort: String,
    id: String,
    added: i64,
    genres: Vec<String>,
    /// Year, name and number of the albums, and a picture of each.
    albums: Vec<(i32, String, String, Option<Picture>)>,
    songs: Vec<String>,
    dirs: BTreeSet<(usize, String)>,
}

impl<'a> Builder<'a> {
    pub(crate) fn music(&mut self, l: Vec<At<'a>>) {
        if l.is_empty() {
            return;
        }
        let mut songs = self.songs(l);
        let mut groups: BTreeMap<(usize, String, String), Vec<Song<'a>>> = BTreeMap::new();
        let mut alone = vec![];
        self.album_artists(&mut songs);
        for s in songs {
            if s.album.is_empty() {
                alone.push(s);
            } else {
                groups.entry((s.at.folder, key(&s.album), s.album_artists.first().map(|a| key(a)).unwrap_or_default())).or_default().push(s);
            }
        }
        let mut artists: BTreeMap<String, Artist> = BTreeMap::new();
        let mut albums = vec![];
        for ((folder, album, by), mut l) in groups {
            l.sort_by(|a, b| (&a.base, a.disc, a.track, &a.at.one.way).cmp(&(&b.base, b.disc, b.track, &b.at.one.way)));
            // The same songs again in another folder are another copy of the album.
            let mut copies: Vec<Copy<'a>> = vec![];
            for s in l {
                match copies.iter_mut().find(|c| c.0 == s.base) {
                    Some(c) => c.2.push(s),
                    None => copies.push((s.base.clone(), HashSet::new(), vec![s])),
                }
            }
            copies.iter_mut().for_each(|c| c.1 = c.2.iter().filter(|s| s.track > 0).map(|s| (s.disc.max(1), s.track)).collect());
            let mut whole: Vec<Copy<'a>> = vec![];
            for c in copies {
                match whole.first_mut().filter(|w| w.1.is_disjoint(&c.1)) {
                    Some(w) => {
                        w.1.extend(c.1);
                        w.2.extend(c.2);
                    }
                    None => whole.push(c),
                }
            }
            albums.extend(whole.into_iter().map(|(base, _, l)| (folder, format!("{album}\n{by}"), base, l)));
        }
        let ids = self.album_numbers(&albums);
        for ((folder, _, _, l), id) in albums.into_iter().zip(ids) {
            self.album(id, folder, l, &mut artists);
        }
        for s in alone {
            let p = if s.tags.cover { vec![inner(&self.path(&s.at))] } else { vec![] };
            credit(&mut artists, &s, None);
            self.song(s, "", "", None, p);
        }
        for (id, a) in artists {
            self.artist(id, a);
        }
    }

    /// An album keeps its number with most of its songs, also under another name.
    fn album_numbers(&mut self, l: &[(usize, String, String, Vec<Song>)]) -> Vec<String> {
        let mut had: Vec<(usize, usize, &str)> = vec![];
        for (n, (.., songs)) in l.iter().enumerate() {
            let mut votes: BTreeMap<&str, usize> = BTreeMap::new();
            for k in songs.iter().filter_map(|s| self.was(&s.id)).filter(|k| k.item.sort == Sort::Song && !k.item.parent.is_empty()) {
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
        for ((folder, name, base, _), o) in l.iter().zip(&mut out).filter(|x| x.1.is_none()) {
            let first = format!("album\n{}\n{name}", self.folders[*folder].id);
            let more = (0..).map(|n| if n == 0 { format!("{first}\n{base}") } else { format!("{first}\n{base}\n{n}") });
            *o = [first.clone()].into_iter().chain(more).map(|i| hex(&crate::known::number(&i))).find(|i| self.taken.insert(i.clone()));
        }
        out.into_iter().flatten().collect()
    }

    fn path(&self, a: &At) -> String {
        beside::at(Path::new(&self.folders[a.folder].path), &a.one.way)
    }

    /// Each song with what is known about it.
    fn songs(&mut self, mut l: Vec<At<'a>>) -> Vec<Song<'a>> {
        l.sort_by(|a, b| (a.folder, &a.one.way).cmp(&(b.folder, &b.one.way)));
        let ids = {
            let files: Vec<Vec<(&str, i64)>> = l.iter().map(|a| vec![(a.id.as_str(), a.entry.added)]).collect();
            self.names(&files)
        };
        let mut folders: HashMap<String, (Option<String>, String, i32)> = HashMap::new();
        let mut out = vec![];
        for (at, id) in l.into_iter().zip(ids) {
            let Says::Song { title, disc, number } = &at.one.what else { continue };
            let was = self.was(&id).filter(|k| k.item.sort == Sort::Song);
            let file = was.and_then(|k| k.item.files.first());
            let tags = was.and_then(|k| k.tags.clone());
            let new = tags.is_none() && file.is_none_or(|f| f.broken.is_empty() && f.inside == Inside::default());
            let tags = tags.unwrap_or_default();
            let (base, of) = base(at.dir());
            let says = folders.entry(base.clone()).or_insert_with(|| folder_says(&base));
            let mut t = (*tags).clone();
            let track = if t.track > 0 { t.track } else { *number };
            // Some have "1" on every disc.
            let disc = if t.disc <= 1 && of > 0 { of } else { t.disc.max(if t.disc > 0 { 0 } else { *disc }) };
            // A song with a name and without an album stands alone, unless it has a place.
            if !new && t.album.is_empty() && !base.is_empty() && (t.title.is_empty() || t.track > 0) {
                t.album.clone_from(&says.1);
                if t.date.is_empty() && says.2 > 0 {
                    t.date = says.2.to_string();
                }
            }
            if t.artists.is_empty() {
                t.artists = if !t.album_artists.is_empty() { t.album_artists.clone() } else { says.0.iter().filter(|_| !new).cloned().collect() };
            }
            let title = if !t.title.is_empty() {
                t.title.clone()
            } else {
                // "Ada Example - The Pier"
                title.split_once(" - ").filter(|(a, _)| t.artists.iter().any(|x| same(x) == same(a))).map_or(title.as_str(), |x| x.1.trim()).to_string()
            };
            let (album, artists, album_artists) = (t.album.clone(), t.artists.clone(), t.album_artists.clone());
            out.push(Song { at, id, tags: Arc::new(t), title, base, disc, track, album, artists, album_artists, new });
        }
        out
    }

    /// Whose the albums are, where the files do not say it: the others in the folder may, or it is the one artist of all songs.
    fn album_artists(&self, l: &mut [Song]) {
        type Place = (usize, String, String);
        let place = |s: &Song| (s.at.folder, s.base.clone(), key(&s.album));
        let mut said: HashMap<Place, Vec<String>> = HashMap::new();
        let mut firsts: HashMap<Place, (String, bool)> = HashMap::new();
        for s in l.iter().filter(|s| !s.album.is_empty()) {
            if !s.album_artists.is_empty() {
                said.entry(place(s)).or_insert_with(|| s.album_artists.clone());
            } else {
                let a = s.artists.first().cloned().unwrap_or_default();
                let f = firsts.entry(place(s)).or_insert_with(|| (a.clone(), s.tags.various));
                f.1 |= s.tags.various || key(&f.0) != key(&a);
            }
        }
        for s in l.iter_mut().filter(|s| !s.album.is_empty() && s.album_artists.is_empty()) {
            let p = place(s);
            s.album_artists = match (said.get(&p), firsts.get(&p)) {
                (Some(a), _) => a.clone(),
                (_, Some((_, true))) => vec![VARIOUS.into()],
                (_, Some((a, _))) if !a.is_empty() => vec![a.clone()],
                _ => vec![],
            };
        }
    }

    fn album(&mut self, id: String, folder: usize, mut l: Vec<Song<'a>>, artists: &mut BTreeMap<String, Artist>) {
        l.sort_by(|a, b| (a.disc, a.track, &a.at.one.way).cmp(&(b.disc, b.track, &b.at.one.way)));
        let name = most(l.iter().map(|s| s.album.clone())).unwrap_or_default();
        let by = l.iter().map(|s| &s.album_artists).max_by_key(|a| a.len()).cloned().unwrap_or_default();
        let date = most(l.iter().map(|s| s.tags.date.clone()).filter(|d| !d.is_empty())).unwrap_or_default();
        let mut ids = BTreeMap::new();
        for k in ["musicbrainzalbum", "musicbrainzgroup", "musicbrainzalbumartist"] {
            if let Some(v) = most(l.iter().filter_map(|s| s.tags.ids.get(k).cloned())) {
                ids.insert(k.to_string(), v);
            }
        }
        // Pictures and album.nfo beside the songs, when no other album is there.
        let mut dirs: BTreeSet<&str> = BTreeSet::new();
        for s in &l {
            dirs.insert(s.at.dir());
            if self.tree(folder).contains_key(&s.base) {
                dirs.insert(&s.base);
            }
        }
        dirs.retain(|d| !d.is_empty() && self.only(folder, d, &l));
        let mut p: Vec<Picture> = dirs.iter().flat_map(|d| beside::all(self.tree(folder), Path::new(&self.folders[folder].path), d, &[Whose::Folder])).collect();
        if !p.iter().any(|p| p.look == Look::Poster) {
            p.extend(l.iter().find(|s| s.tags.cover).map(|s| inner(&self.path(&s.at))));
        }
        let nfo = dirs.iter().find_map(|d| self.nfo(folder, d, &["album.nfo"]));
        let people: Vec<String> = often(l.iter().flat_map(|s| &s.artists), 50);
        let gain = l.iter().find_map(|s| s.tags.album_gain);
        let facts = Facts {
            name: Some(name.clone()),
            sort: l.iter().map(|s| &s.tags.album_sort).find(|s| !s.is_empty()).cloned(),
            year: date.get(..4).and_then(|y| y.parse().ok()),
            date: Some(date).filter(|d| d.len() == 10),
            genres: often(l.iter().flat_map(|s| &s.tags.genres), 5),
            ids,
            ..Facts::default()
        };
        let more = More { artists: named(&people), album_artists: named(&by), gain, ..More::default() };
        let item = Item {
            id: id.clone(),
            sort: Sort::Album,
            folder: self.folders[folder].id.clone(),
            parent: by.first().map(|a| artist_id(a)).unwrap_or_default(),
            added: l.iter().map(|s| s.at.entry.added).min().unwrap_or(0),
            more: Some(Box::new(more)),
            ..Item::default()
        };
        let cover = p.iter().find(|p| p.look == Look::Poster).cloned();
        let year = facts.year.unwrap_or(0);
        self.keep(item, facts, p, nfo);
        for s in l {
            credit(artists, &s, Some((year, &name, &id, &by, &cover)));
            self.song(s, &id, &name, gain, vec![]);
        }
    }

    /// Whether all sounds of a folder belong to one album.
    fn only(&self, folder: usize, dir: &str, l: &[Song]) -> bool {
        let here = l.iter().filter(|s| s.at.dir() == dir).count();
        self.tree(folder).get(dir).is_some_and(|d| d.files.iter().filter(|e| is_sound(&e.name)).count() == here)
    }

    fn song(&mut self, s: Song<'a>, album: &str, album_name: &str, album_gain: Option<f32>, pictures: Vec<Picture>) {
        let t = &s.tags;
        let facts = Facts {
            name: Some(s.title),
            sort: Some(t.sort.clone()).filter(|s| !s.is_empty()),
            year: t.year(),
            date: Some(t.date.clone()).filter(|d| d.len() == 10),
            genres: t.genres.clone(),
            season: Some(s.disc).filter(|n| *n > 0),
            number: Some(s.track).filter(|n| *n > 0),
            people: t.composers.iter().map(|n| Role { name: n.clone(), job: Job::Composer, ..Role::default() }).collect(),
            ids: t.ids.iter().filter(|(k, _)| *k == "musicbrainz").map(|(k, v)| (k.clone(), v.clone())).collect(),
            ..Facts::default()
        };
        let lrc = format!("{}.lrc", s.at.stem());
        let words = t.words || self.tree(s.at.folder).get(s.at.dir()).is_some_and(|d| d.starting(s.at.stem()).any(|e| e.name.eq_ignore_ascii_case(&lrc)));
        let more = More { artists: named(&s.artists), album_artists: named(&s.album_artists), album: album_name.into(), gain: t.gain, album_gain, words };
        let mut file = self.file(&s.at, s.at.folder);
        file.beside.clear();
        let item = Item {
            id: s.id,
            sort: Sort::Song,
            folder: self.folders[s.at.folder].id.clone(),
            parent: album.into(),
            added: s.at.entry.added,
            files: vec![file],
            more: (!s.new).then(|| Box::new(more)),
            ..Item::default()
        };
        self.keep(item, facts, pictures, None);
    }

    fn artist(&mut self, id: String, mut a: Artist) {
        a.albums.sort_by(|x, y| (x.0 == 0, x.0, &x.1, &x.2).cmp(&(y.0 == 0, y.0, &y.1, &y.2)));
        let mut p: Vec<Picture> = a.dirs.iter().flat_map(|(f, d)| beside::all(self.tree(*f), Path::new(&self.folders[*f].path), d, &[Whose::Folder])).collect();
        if !p.iter().any(|p| p.look == Look::Poster) {
            p.extend(a.albums.iter().find_map(|x| x.3.clone()));
        }
        let nfo = a.dirs.iter().find_map(|(f, d)| self.nfo(*f, d, &["artist.nfo"]));
        let facts = Facts {
            name: Some(a.name),
            sort: Some(a.sort).filter(|s| !s.is_empty()),
            genres: often(a.genres.iter(), 5),
            ids: Some(a.id).filter(|i| !i.is_empty()).map(|i| ("musicbrainzartist".to_string(), i)).into_iter().collect(),
            ..Facts::default()
        };
        let members = a.albums.into_iter().map(|x| x.2).chain(a.songs).collect();
        self.keep(Item { id, sort: Sort::Artist, added: a.added, members, ..Item::default() }, facts, p, nfo);
    }
}

fn inner(file: &str) -> Picture {
    Picture { look: Look::Poster, at: format!("in:{}", file.trim_start_matches("file:")), ..Picture::default() }
}

/// Writes a song, and the album it is in, down with everybody who made it.
#[allow(clippy::type_complexity)]
fn credit(to: &mut BTreeMap<String, Artist>, s: &Song, album: Option<(i32, &String, &String, &Vec<String>, &Option<Picture>)>) {
    let owners: &[String] = album.map_or(&[], |a| a.3);
    let mut had: Vec<String> = vec![];
    for (n, name) in owners.iter().chain(&s.artists).enumerate() {
        let id = artist_id(name);
        if had.contains(&id) {
            continue;
        }
        had.push(id.clone());
        let a = to.entry(id).or_insert_with(|| Artist { name: name.clone(), added: s.at.entry.added, ..Artist::default() });
        a.added = a.added.min(s.at.entry.added);
        if a.genres.len() < 200 {
            a.genres.extend(s.tags.genres.iter().cloned());
        }
        let owns = n < owners.len();
        if n == 0 && owns {
            if a.sort.is_empty() {
                a.sort.clone_from(&s.tags.artist_sort);
            }
            if let Some(i) = s.tags.ids.get("musicbrainzalbumartist").filter(|_| a.id.is_empty()) {
                a.id.clone_from(i);
            }
        }
        let Some((year, title, id, ..)) = album.filter(|_| owns) else {
            a.songs.push(s.id.clone());
            continue;
        };
        if a.albums.last().is_none_or(|x| x.2 != *id) {
            a.albums.push((year, title.clone(), id.clone(), album.and_then(|x| x.4.clone())));
        }
        // Their own folder is the one that has their name.
        let mut dir = s.at.dir();
        while !dir.is_empty() {
            let (above, last) = split(dir);
            if same(last) == same(name) && !same(last).is_empty() && dir != s.base {
                a.dirs.insert((s.at.folder, dir.into()));
                break;
            }
            dir = above;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_folders_say() {
        let f = |b: &str| {
            let (a, b, c) = folder_says(b);
            (a.unwrap_or_default(), b, c)
        };
        let s = |a: &str, b: &str, y| (a.to_string(), b.to_string(), y);
        assert_eq!(f("Ada Example/Songs of the Pier (1999) [FLAC]"), s("Ada Example", "Songs of the Pier", 1999));
        assert_eq!(f("Ada Example/1999 - Songs of the Pier"), s("Ada Example", "Songs of the Pier", 1999));
        assert_eq!(f("Ada Example/Ada Example - Fog"), s("Ada Example", "Fog", 0));
        assert_eq!(f("Ada Example - Fog (2001)"), s("Ada Example", "Fog", 2001));
        assert_eq!(f("1984"), s("", "1984", 0));
        assert_eq!(f("[x]"), s("", "[x]", 0));
        assert_eq!(base("A/Fog/CD 2"), ("A/Fog".into(), 2));
        assert_eq!(base("A/Fog (Disc 1)"), ("A/Fog".into(), 1));
        assert_eq!(base("A/Fog"), ("A/Fog".into(), 0));
        assert_eq!(base("CD1"), ("".into(), 1));
    }
}
