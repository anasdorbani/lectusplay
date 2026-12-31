//! Finds a title of the other server on the shelf of LectusPlay: by its file, by its numbers at IMDb and the like, by name and year. Never guesses: what is not sure is said so.

use crate::theirs::{Wanted, What};
use lectusplay_core::group_key;
use lectusplay_library::know::Sort;
use lectusplay_library::{Item, Shelf};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// Why a title is not brought.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Why {
    /// Nothing like it is there.
    Missing,
    /// The name is there, with another year.
    Year,
    /// The name is there, but one of the two has no year.
    NoYear,
    /// Several could be it.
    Several,
    /// Its numbers belong to two different titles.
    Numbers,
    /// The show is there, this episode is not.
    Episode,
    /// The file here has more than this one episode.
    Half,
    /// The file there had several episodes, so the place says nothing about one of them.
    Double,
    /// It has nothing to be known by.
    Nameless,
    /// The channel is in none of the TV services of this home.
    Channel,
}
impl Why {
    pub fn words(self) -> &'static str {
        match self {
            Why::Missing => "It is not in your folders.",
            Why::Year => "There is a title with this name, but from another year.",
            Why::NoYear => "There is a title with this name, but its year is not known, so it may be another one.",
            Why::Several => "Several titles have this name.",
            Why::Numbers => "Its numbers at IMDb and TMDB belong to two different titles here.",
            Why::Episode => "The show is there, but not this episode.",
            Why::Half => "The file here has several episodes, and only one of them was seen.",
            Why::Double => "The file there had several episodes, so the place in it cannot be told.",
            Why::Nameless => "The other server does not know its name.",
            Why::Channel => "No TV service here has this channel.",
        }
    }
}

/// What was found: an item, and which of its files when that is known.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Hit {
    pub item: usize,
    pub file: Option<usize>,
    /// It is the same piece of film, so a place in it is a place here.
    pub same: bool,
    /// Its last episode is in what they have.
    pub end: bool,
}
impl Hit {
    fn whole(item: usize, file: Option<usize>) -> Hit {
        Hit { item, file, same: true, end: true }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Sorted {
    Film,
    Show,
    Episode,
    Song,
}
fn sorted(s: Sort) -> Option<Sorted> {
    match s {
        Sort::Movie | Sort::Video => Some(Sorted::Film),
        Sort::Show => Some(Sorted::Show),
        Sort::Episode => Some(Sorted::Episode),
        Sort::Song => Some(Sorted::Song),
        _ => None,
    }
}
fn wanted(w: What) -> Option<Sorted> {
    match w {
        What::Film | What::Video => Some(Sorted::Film),
        What::Show => Some(Sorted::Show),
        What::Episode => Some(Sorted::Episode),
        What::Song => Some(Sorted::Song),
        What::Channel | What::Other => None,
    }
}

/// The shelf with all that a title can be known by.
pub(crate) struct Index {
    pub shelf: Arc<Shelf>,
    files: HashMap<String, Vec<(u32, u32)>>,
    ids: HashMap<(Sorted, String), Vec<u32>>,
    names: HashMap<(Sorted, String), Vec<u32>>,
    /// Of a show, by the place of the show.
    episodes: HashMap<u32, Vec<u32>>,
    /// Shows of the other server that are known by the file of one of their episodes.
    learned: HashMap<String, u32>,
}

fn small(s: &str) -> String {
    s.to_lowercase()
}
fn number(provider: &str, id: &str) -> String {
    format!("{provider}:{}", small(id.trim()))
}

impl Index {
    pub fn new(shelf: Arc<Shelf>) -> Index {
        let mut x = Index { files: HashMap::new(), ids: HashMap::new(), names: HashMap::new(), episodes: HashMap::new(), learned: HashMap::new(), shelf: shelf.clone() };
        for (n, i) in shelf.items.iter().enumerate() {
            let Some(s) = sorted(i.sort) else { continue };
            let n = n as u32;
            for (k, f) in i.files.iter().enumerate() {
                if let Some(name) = f.way.rsplit('/').next().filter(|x| !x.is_empty()) {
                    x.files.entry(small(name)).or_default().push((n, k as u32));
                }
            }
            for (k, v) in i.facts.ids.iter().filter(|x| matches!(x.0.as_str(), "imdb" | "tmdb" | "tvdb" | "tvmaze")) {
                x.ids.entry((s, number(k, v))).or_default().push(n);
            }
            match s {
                Sorted::Film | Sorted::Show => {
                    let mut l: Vec<String> = i.facts.name.iter().chain(&i.facts.original).chain(&i.layers.name.name).map(|n| group_key(n)).filter(|k| !k.is_empty()).collect();
                    l.sort();
                    l.dedup();
                    l.into_iter().for_each(|k| x.names.entry((s, k)).or_default().push(n));
                }
                Sorted::Episode => {
                    if let Some(show) = x.show_of(i) {
                        x.episodes.entry(show).or_default().push(n);
                    }
                }
                Sorted::Song => {}
            }
        }
        x
    }
    pub fn at(&self, i: usize) -> &Arc<Item> {
        &self.shelf.items[i]
    }
    fn item(&self, i: u32) -> &Item {
        &self.shelf.items[i as usize]
    }
    fn place(&self, id: &str) -> Option<u32> {
        self.shelf.by_id.get(id).copied().filter(|i| *i < self.shelf.items.len()).map(|i| i as u32)
    }
    /// The show of an episode.
    pub fn show_of(&self, e: &Item) -> Option<u32> {
        [&e.show, &e.parent].into_iter().filter(|x| !x.is_empty()).filter_map(|x| self.place(x)).find_map(|p| match self.item(p).sort {
            Sort::Show => Some(p),
            Sort::Season => self.place(&self.item(p).parent).filter(|s| self.item(*s).sort == Sort::Show),
            _ => None,
        })
    }

    /// `show_id` is the number of the show there. The files of an episode also tell which show is which.
    pub fn find(&mut self, w: &Wanted, show_id: &str) -> Result<Vec<Hit>, Why> {
        let s = wanted(w.what).ok_or(Why::Nameless)?;
        if let Some((i, f)) = self.by_file(w) {
            if let (Some(show), false) = (self.show_of(self.item(i)), show_id.is_empty()) {
                self.learned.entry(show_id.into()).or_insert(show);
            }
            return Ok(vec![Hit::whole(i as usize, Some(f as usize))]);
        }
        match s {
            Sorted::Song => Err(Why::Missing),
            Sorted::Episode => {
                if let Some(i) = self.by_ids(s, w)? {
                    // One episode each is the same one, also when the two count in another way.
                    let one = w.last.is_none() && self.item(i).facts.last.is_none();
                    return if one { Ok(vec![Hit::whole(i as usize, None)]) } else { self.fits(w, vec![i]) };
                }
                let show = w.show.as_deref().ok_or(Why::Nameless)?;
                let show = match self.learned.get(show_id).copied() {
                    Some(x) => x,
                    None => self.title(show, Sorted::Show)?,
                };
                self.episode(w, show)
            }
            _ => {
                if s == Sorted::Show
                    && let Some(x) = self.learned.get(show_id)
                {
                    return Ok(vec![Hit::whole(*x as usize, None)]);
                }
                Ok(vec![Hit::whole(self.title(w, s)? as usize, None)])
            }
        }
    }

    /// Whether the size of its file would help: there is one with the same name, but not clearly in the same place.
    pub fn wants_size(&self, w: &Wanted) -> bool {
        w.size == 0 && !w.way.is_empty() && w.way.rsplit('/').next().is_some_and(|n| self.files.contains_key(&small(n))) && self.by_file(w).is_none()
    }

    /// The same file: the same way inside the folder, or the same name and size.
    fn by_file(&self, w: &Wanted) -> Option<(u32, u32)> {
        let way = small(&w.way);
        let theirs: Vec<&str> = way.split('/').filter(|x| !x.is_empty()).collect();
        let l = self.files.get(*theirs.last()?)?;
        let s = wanted(w.what)?;
        let mut same: Vec<(usize, bool, (u32, u32))> = vec![];
        for &(i, f) in l {
            let it = self.item(i);
            let file = &it.files[f as usize];
            // A film there may be an episode here, but never a song.
            if (sorted(it.sort) == Some(Sorted::Song)) != (s == Sorted::Song) {
                continue;
            }
            let ours = small(&file.way);
            let ours: Vec<&str> = ours.split('/').filter(|x| !x.is_empty()).collect();
            let n = ours.iter().rev().zip(theirs.iter().rev()).take_while(|(a, b)| a == b).count();
            let size = w.size > 0 && file.size == w.size;
            let all = n >= 2 && (n == ours.len() || n == theirs.len()) || n >= 3;
            // "Season 1/S01E01.mkv" is in many shows.
            let named = s != Sorted::Episode || n >= 3 || self.show_of(it).zip(w.show.as_deref()).is_some_and(|(x, y)| group_key(self.item(x).name()) == group_key(&y.name));
            if size || all && named {
                same.push((n, size, (i, f)));
            }
        }
        // The size decides before the place, and of the places the longest.
        let best = same.iter().map(|x| (x.1, x.0)).max()?;
        let mut l: Vec<(u32, u32)> = same.iter().filter(|x| (x.1, x.0) == best).map(|x| x.2).collect();
        l.dedup_by_key(|x| x.0);
        (l.len() == 1).then(|| l[0])
    }

    fn by_ids(&self, s: Sorted, w: &Wanted) -> Result<Option<u32>, Why> {
        let mut found: Option<&Vec<u32>> = None;
        for k in ["imdb", "tmdb", "tvdb", "tvmaze"] {
            let Some(l) = w.ids.get(k).and_then(|v| self.ids.get(&(s, number(k, v)))) else { continue };
            match found {
                Some(f) if !l.iter().any(|i| f.contains(i)) => return Err(Why::Numbers),
                Some(_) => {}
                None => found = Some(l),
            }
        }
        // The same film twice in the folders is the same film.
        Ok(found.map(|l| l[0]))
    }

    /// A film or a show by its numbers, then by name and year.
    fn title(&self, w: &Wanted, s: Sorted) -> Result<u32, Why> {
        if let Some(i) = self.by_ids(s, w)? {
            return Ok(i);
        }
        let mut l: Vec<u32> = vec![];
        for n in [&w.name, &w.original] {
            let k = group_key(n);
            if !k.is_empty() {
                l.extend(self.names.get(&(s, k)).into_iter().flatten().filter(|i| !l.contains(i)).copied().collect::<Vec<_>>());
            }
        }
        if w.name.is_empty() {
            return Err(Why::Nameless);
        }
        // Who has another number at the same place is another one.
        l.retain(|i| w.ids.iter().all(|(k, v)| self.item(*i).facts.ids.get(k).is_none_or(|x| x.eq_ignore_ascii_case(v))));
        if l.is_empty() {
            return Err(Why::Missing);
        }
        let year = |i: &u32| self.item(*i).facts.year.unwrap_or(0);
        if w.year == 0 {
            return Err(if l.len() > 1 { Why::Several } else { Why::NoYear });
        }
        // Some count the first showing, some the cinema a few weeks later.
        for away in [0, 1] {
            let near: Vec<u32> = l.iter().copied().filter(|i| year(i) > 0 && (year(i) - w.year).abs() <= away).collect();
            match near.len() {
                0 => {}
                1 => return Ok(near[0]),
                _ => return self.one(&near).ok_or(Why::Several),
            }
        }
        Err(if l.iter().any(|i| year(i) == 0) { Why::NoYear } else { Why::Year })
    }
    /// Several entries that are one film: a number of theirs is the same.
    fn one(&self, l: &[u32]) -> Option<u32> {
        let (first, rest) = l.split_first()?;
        let ids = &self.item(*first).facts.ids;
        rest.iter().all(|i| ids.iter().any(|(k, v)| self.item(*i).facts.ids.get(k) == Some(v))).then_some(*first)
    }

    fn episode(&self, w: &Wanted, show: u32) -> Result<Vec<Hit>, Why> {
        let l = self.episodes.get(&show).map_or(&[][..], Vec::as_slice);
        let day = |i: &u32| self.item(*i).facts.date.as_deref().and_then(|d| d.get(..10)).unwrap_or("").to_string();
        let same_day = || l.iter().copied().filter(|i| !w.date.is_empty() && day(i) == w.date).collect::<Vec<u32>>();
        if let (Some(season), Some(from)) = (w.season, w.number) {
            let to = w.last.unwrap_or(from).max(from).min(from + 50);
            let hits: Vec<u32> = l
                .iter()
                .copied()
                .filter(|i| {
                    let f = &self.item(*i).facts;
                    let (a, b) = (f.number.unwrap_or(-1), f.last.or(f.number).unwrap_or(-1));
                    f.season.unwrap_or(1) == season && a >= 0 && a <= to && b >= from
                })
                .collect();
            if let [i] = hits[..] {
                // Counted in another way: the day belongs to another episode.
                if !w.date.is_empty() && far(&day(&i), &w.date) && !same_day().is_empty() {
                    return Err(Why::Several);
                }
            }
            if !hits.is_empty() {
                return self.fits(w, hits);
            }
        }
        // Daily shows go by the day.
        match same_day()[..] {
            [i] => Ok(vec![Hit::whole(i as usize, None)]),
            [] => Err(Why::Episode),
            _ => Err(Why::Several),
        }
    }

    /// Which part of what they have each of ours is. An episode that is twice in the folders is taken once.
    fn fits(&self, w: &Wanted, l: Vec<u32>) -> Result<Vec<Hit>, Why> {
        let from = w.number.unwrap_or(0);
        let to = w.last.unwrap_or(from).max(from);
        let mut had = HashSet::new();
        let mut o: Vec<Hit> = vec![];
        for i in l {
            let f = &self.item(i).facts;
            let a = f.number.unwrap_or(from);
            let b = f.last.unwrap_or(a).max(a);
            if had.insert((a, b)) {
                o.push(Hit { item: i as usize, file: None, same: w.number.is_none() || (a, b) == (from, to), end: w.number.is_none() || b <= to });
            }
        }
        if o.is_empty() { Err(Why::Episode) } else { Ok(o) }
    }
}

/// More than a week between two days.
fn far(a: &str, b: &str) -> bool {
    let (a, b) = (crate::theirs::time(a), crate::theirs::time(b));
    a > 0 && b > 0 && (a - b).abs() > 7 * 86_400_000
}

#[cfg(test)]
#[path = "find_test.rs"]
mod tests;
