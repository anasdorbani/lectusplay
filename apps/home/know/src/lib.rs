//! What is known outside about films and shows: TMDB with the owner's key, and without one TVmaze, Wikidata, Wikipedia and Wikimedia Commons.
//! It gets a name and a year, never a file name, and knows nothing of the library. Everything asked is kept, so the same is not asked twice.
//!
//! Only official interfaces are asked, never a page. What each place wants in return, and `Facts.from` and `credit` say for the app:
//! - TMDB (<https://www.themoviedb.org/api-terms-of-use>, <https://www.themoviedb.org/about/logos-attribution>): a key of the owner's own, not for making money, nothing kept
//!   for more than six months, its logo smaller than the app's own, and under About or Credits: "This product uses the TMDB API but is not endorsed or certified by TMDB."
//! - TVmaze (<https://www.tvmaze.com/api>): CC BY-SA, so its name with a link to tvmaze.com; at most 20 questions in 10 seconds.
//! - Wikipedia (<https://foundation.wikimedia.org/wiki/Policy:Terms_of_Use>): CC BY-SA 4.0, so its name with a link to the article.
//! - Wikidata (<https://www.wikidata.org/wiki/Wikidata:Licensing>): CC0, nothing is asked for; it is named all the same.
//! - Wikimedia Commons (<https://commons.wikimedia.org/wiki/Commons:Reusing_content_outside_Wikimedia>): each file has its own licence; `credit` of the picture has the maker and
//!   the licence and has to be shown with it. Only public domain, CC0, CC BY and CC BY-SA are taken.
//! - All of Wikimedia (<https://www.mediawiki.org/wiki/Wikimedia_APIs/Rate_limits>, <https://foundation.wikimedia.org/wiki/Policy:Wikimedia_Foundation_User-Agent_Policy>): the name of
//!   the program and an address to complain to. Without the address, which only its
//!   owner can give (`CONTACT` in ask.rs), about 10 questions a minute are answered, with it 200; and a pause when told so.
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, RwLock};

mod ask;
mod commons;
mod data;
mod facts;
mod item;
mod keep;
mod many;
mod maze;
mod open;
mod sure;
mod tidy;
mod tmdb;
mod wiki;
pub use facts::*;

use ask::{Asker, Fail, Got, Place};
pub use ask::{Lane, set_lane};
use keep::{DAY, Keep, MONTH};
use sure::{SURE, is_sure, is_tied};

/// Asks outside, and keeps what it was told.
pub struct Know {
    keep: Keep,
    asker: Asker,
    /// Only for tests: a server that stands in for all places.
    base: String,
    place: RwLock<(String, String)>,
    tmdb: RwLock<String>,
    /// What was asked in the last minutes, for a title and many at once.
    items: Mutex<HashMap<String, Arc<item::Item>>>,
    things: Mutex<HashMap<(String, String), data::Thing>>,
    files: Mutex<HashMap<(u32, String), Option<Picture>>>,
}

/// What is asked for a title: its sort, name, year or 0, and the numbers an NFO has.
pub type Title = (Sort, String, i32, BTreeMap<String, String>);

fn said<T>(r: Got<T>) -> Result<T, String> {
    r.map_err(|e| e.to_string())
}

impl Know {
    /// `dir` is a folder only for this. `stand_in` is "", but for tests: a server that stands in for all places, each under a name of its own:
    /// /tmdb, /tmdbimg, /tvmaze, /wikidata, /query, /commons and /wiki/<language>.
    pub fn open(dir: PathBuf, stand_in: &str) -> Know {
        Know {
            keep: Keep::open(dir),
            asker: Asker::new(!stand_in.is_empty()),
            base: stand_in.trim_end_matches('/').into(),
            place: RwLock::new(("en".into(), "US".into())),
            tmdb: RwLock::default(),
            items: Mutex::default(),
            things: Mutex::default(),
            files: Mutex::default(),
        }
    }
    /// The owner's language and country: "fr", "CA". What is no code stays as it was.
    pub fn set_language(&self, language: &str, country: &str) {
        let (language, country) = (language.trim().to_lowercase(), country.trim().to_uppercase());
        let mut p = self.place.write().unwrap_or_else(|e| e.into_inner());
        if (2..=3).contains(&language.len()) && language.bytes().all(|b| b.is_ascii_lowercase()) {
            p.0 = if language == "no" { "nb".into() } else { language };
        }
        if country.len() == 2 && country.bytes().all(|b| b.is_ascii_uppercase()) {
            p.1 = country;
        }
    }
    /// Tries the key first; "" takes it away, and all that came with it, as TMDB wants.
    pub fn set_tmdb(&self, key: &str) -> Result<(), String> {
        let key = key.trim();
        if !key.is_empty() {
            said(self.tmdb_try(key))?;
        }
        let mut k = self.tmdb.write().unwrap_or_else(|e| e.into_inner());
        *k = key.into();
        if key.is_empty() {
            self.keep.forget("tmdb");
        }
        Ok(())
    }
    /// The key as it was tried before, without asking: for the start, when there may be no internet yet.
    pub fn use_tmdb(&self, key: &str) {
        *self.tmdb.write().unwrap_or_else(|e| e.into_inner()) = key.trim().into();
    }
    /// Ends every wait, for good.
    pub fn stop(&self) {
        self.asker.stop();
    }

    /// For a person who looks for the right one: up to 20, the best first.
    pub fn search(&self, sort: Sort, name: &str, year: i32) -> Result<Vec<Found>, String> {
        let sort = if sort == Sort::Show { sort } else { Sort::Movie };
        let s = said(self.kept(&format!("{}/{name}", self.about("search", sort, year)), DAY, || {
            let l = self.search_all(sort, name, year)?;
            Ok(if l.is_empty() { String::new() } else { serde_json::to_string(&l).unwrap_or_default() })
        }))?;
        Ok(serde_json::from_str(&s).unwrap_or_default())
    }
    /// The best one, or None when nobody knows it. With an id that is known (tmdb, imdb, tvdb, tvmaze, wikidata) it is that one, and sure.
    pub fn best(&self, sort: Sort, name: &str, year: i32, ids: &BTreeMap<String, String>) -> Result<Option<Found>, String> {
        if !matches!(sort, Sort::Movie | Sort::Show) {
            return Ok(None);
        }
        for (from, id) in ids.iter().filter(|(_, id)| !id.trim().is_empty()) {
            match self.by_id(sort, from, id.trim()) {
                Ok(f) => return Ok(Some(f)),
                Err(Fail::Gone) => {}
                Err(e) => return Err(e.to_string()),
            }
        }
        let s = said(self.kept(&self.best_key(sort, name, year), MONTH, || {
            let f = self.best_all(sort, name, year)?;
            Ok(f.map_or(String::new(), |f| serde_json::to_string(&f).unwrap_or_default()))
        }))?;
        Ok(serde_json::from_str(&s).ok())
    }
    /// Asks for up to 50 films at once what `best` and `first` will be asked for one by one. Says for each whether they answer now without asking anybody;
    /// for the others the search is needed, one by one. With a key nothing is asked: TMDB is quick.
    pub fn ahead(&self, titles: &[Title]) -> Result<Vec<bool>, String> {
        said(self.ahead_all(titles))
    }
    fn ahead_all(&self, titles: &[Title]) -> Got<Vec<bool>> {
        let titles = &titles[..titles.len().min(data::MANY)];
        if !self.key().is_empty() {
            return Ok(vec![false; titles.len()]);
        }
        let property = |from: &str| match from {
            "imdb" => Some("P345"),
            "tmdb" => Some("P4947"),
            "tvdb" => Some("P12196"),
            _ => None,
        };
        // Numbers first: an NFO knows better than a name.
        let numbers = |t: &Title| -> Vec<(&'static str, String)> { t.3.iter().filter_map(|(from, id)| Some((property(from)?, id.trim().to_string()))).filter(|x| !x.1.is_empty()).collect() };
        let films = |t: &&Title| t.0 == Sort::Movie;
        // The query service may be down alone: then they are searched for one by one.
        let down = |r: Fail| if r == Fail::Down(Place::Query) { Ok(vec![false; titles.len()]) } else { Err(r) };
        if let Err(e) = self.numbered(&titles.iter().filter(films).flat_map(numbers).collect::<Vec<_>>()) {
            return down(e);
        }
        let known = |p: &str, v: &str| self.keep.get(&format!("open/id/{p}/{v}"), MONTH).filter(|q| !q.is_empty());
        let given: Vec<Option<String>> = titles.iter().map(|t| t.3.get("wikidata").cloned().or_else(|| numbers(t).iter().find_map(|(p, v)| known(p, v)))).collect();
        let had = |t: &Title| self.keep.get(&self.best_key(t.0, &t.1, t.2), MONTH);
        let new: Vec<(String, i32)> = titles.iter().zip(&given).filter(|(t, g)| films(t) && g.is_none() && had(t).is_none()).map(|(t, _)| (t.1.clone(), t.2)).collect();
        if !new.is_empty() {
            match self.data_many(Sort::Movie, &new) {
                Err(e) => return down(e),
                Ok(l) => {
                    for ((n, y), f) in new.iter().zip(&l).filter_map(|(t, f)| Some((t, f.as_ref()?))) {
                        self.keep.put(&self.best_key(Sort::Movie, n, *y), &serde_json::to_string(f).unwrap_or_default());
                    }
                }
            }
        }
        let keys: Vec<Option<String>> = titles
            .iter()
            .zip(given)
            .map(|(t, g)| g.or_else(|| serde_json::from_str::<Found>(&had(t)?).ok().filter(|f| f.from == "wikidata" && f.sure >= SURE).map(|f| f.key)))
            .zip(titles)
            .map(|(k, t)| k.filter(|_| t.0 == Sort::Movie))
            .collect();
        let l: Vec<String> = keys.iter().flatten().cloned().collect();
        self.items(&l)?;
        let got = self.open_many(Sort::Movie, &l, 1)?;
        Ok(keys.iter().map(|k| k.as_ref().is_some_and(|k| got.contains_key(k))).collect())
    }

    /// What is known of a title now, or the first of it: enough to show, with as few questions as can be. `raise` brings the rest.
    pub fn first(&self, sort: Sort, from: &str, key: &str) -> Result<Facts, String> {
        said(match (from, sort) {
            (_, Sort::Collection) if key.starts_with('Q') => self.open_set(key, 1),
            ("wikidata", Sort::Movie | Sort::Show) => self.open_facts(sort, key, 1),
            ("tvmaze", Sort::Show) => self.maze_first(key),
            _ => return self.facts(sort, from, key),
        })
    }
    /// How much of a title is there: 1 the first of it with its story, 2 also the names of its people, 3 all.
    pub fn level(&self, sort: Sort, from: &str, key: &str) -> u8 {
        match (from, sort) {
            ("tvmaze", Sort::Show) => self.maze_level(key),
            ("wikidata", Sort::Movie | Sort::Show) => self.open_had(sort, key).map_or(1, |h| h.0),
            (_, Sort::Collection) if key.starts_with('Q') => self.open_had(sort, key).map_or(1, |h| h.0),
            _ => 3,
        }
    }
    /// Brings up to 50 titles to this level: place, number. What was reached is kept, also when it fails.
    pub fn raise(&self, titles: &[(Sort, String, String)], level: u8) -> Result<(), String> {
        let of = |s: Sort, from: &str| -> Vec<String> { titles.iter().filter(|t| t.0 == s && (t.1 == from || s == Sort::Collection)).map(|t| t.2.clone()).collect() };
        said((|| {
            self.maze_join(&of(Sort::Show, "tvmaze"), level)?;
            for s in [Sort::Movie, Sort::Show, Sort::Collection] {
                self.open_many(s, &of(s, "wikidata"), level)?;
            }
            Ok(())
        })())
    }

    /// Whether an error only says that Wikimedia does not answer now, or that this thread does not wait for it.
    pub fn is_wiki_away(e: &str) -> bool {
        e == Fail::Down(Place::Wiki).to_string()
    }
    /// Whether much has to be asked at places that answer only a few questions a minute.
    pub fn is_slow(&self) -> bool {
        ask::is_slow() && self.key().is_empty()
    }
    /// Questions to Wikimedia so far, and how often it said that it is too much.
    pub fn asked(&self) -> (u32, u32) {
        use std::sync::atomic::Ordering::Relaxed;
        (self.asker.asked.load(Relaxed), self.asker.refused.load(Relaxed))
    }
    /// Whether this picture comes from Wikimedia, where all questions count together.
    pub fn is_shared(&self, at: &str) -> bool {
        self.picture_place(at).is_some_and(Place::is_wiki)
    }
    /// Whether the place of this picture wants to be left alone now, which says nothing about the picture.
    pub fn is_resting(&self, at: &str) -> bool {
        self.picture_place(at).is_some_and(|p| self.asker.rests(p))
    }

    /// Everything about one, by the place and the number that `Found` has.
    pub fn facts(&self, sort: Sort, from: &str, key: &str) -> Result<Facts, String> {
        said(match (from, sort) {
            (_, Sort::Collection) => return self.collection(key),
            (_, Sort::Season | Sort::Episode) => Err(Fail::Gone),
            ("tmdb", _) if !self.key().is_empty() => self.tmdb_facts(sort, key),
            // The key was taken away, or it came from somewhere else: the open places know TMDB's numbers, too.
            ("tmdb", _) => self.by_id(sort, from, key).and_then(|f| if f.from == "tvmaze" { self.maze_facts(&f.key) } else { self.open_facts(sort, &f.key, 3) }),
            ("tvmaze", _) => self.maze_facts(key),
            ("wikidata", _) => self.open_facts(sort, key, 3),
            _ => Err(Fail::Gone),
        })
    }
    /// A season and its episodes. An episode without a number is a special. No episodes when there is no such season.
    pub fn season(&self, from: &str, key: &str, n: i32) -> Result<(Facts, Vec<Facts>), String> {
        said(match from {
            "tmdb" if !self.key().is_empty() => self.tmdb_season(key, n),
            "tvmaze" => self.maze_season(key, n),
            _ => self.by_id(Sort::Show, from, key).and_then(|f| if f.from == "tvmaze" { self.maze_season(&f.key, n) } else { Err(Fail::Gone) }),
        })
    }
    /// A set of films: its number at TMDB, or "Q..." at Wikidata.
    pub fn collection(&self, key: &str) -> Result<Facts, String> {
        said(if key.starts_with('Q') { self.open_set(key, 3) } else { self.tmdb_set(key) })
    }
    fn picture_place(&self, at: &str) -> Option<Place> {
        const HOSTS: [(&str, Place); 4] = [
            ("https://image.tmdb.org/", Place::TmdbPictures),
            ("https://static.tvmaze.com/", Place::MazePictures),
            ("https://upload.wikimedia.org/", Place::WikiPictures),
            ("https://thumb.wikimedia.org/", Place::WikiPictures),
        ];
        match self.base.as_str() {
            "" => HOSTS.iter().find(|h| at.starts_with(h.0)).map(|h| h.1),
            b => at.strip_prefix(b).filter(|r| r.starts_with('/')).map(|r| if r.starts_with("/pictures/thumb/") { Place::WikiPictures } else { Place::MazePictures }),
        }
    }
    /// A picture, only from the places this asks. Fails when it is larger than `most`.
    pub fn picture(&self, at: &str, most: u64) -> Result<Vec<u8>, String> {
        let place = self.picture_place(at).ok_or("Pictures do not come from there.")?;
        let b = said(self.asker.ask(place, at, &[], most))?;
        let good = b.starts_with(&[0xff, 0xd8]) || b.starts_with(b"\x89PNG") || b.starts_with(b"GIF8") || b.starts_with(b"RIFF") || b.trim_ascii_start().starts_with(b"<");
        if good { Ok(b) } else { Err("That is not a picture.".into()) }
    }

    // ---- which place is asked

    fn search_all(&self, sort: Sort, name: &str, year: i32) -> Got<Vec<Found>> {
        let mut l = if self.key().is_empty() { vec![] } else { self.tmdb_search(sort, name, year)? };
        if l.is_empty() && sort == Sort::Show {
            l = self.maze_search(name, year)?;
        }
        if l.is_empty() || sort == Sort::Movie && self.key().is_empty() {
            l = self.data_search(sort, name, year, 20)?;
            self.data_pictures(&mut l)?;
        }
        l.truncate(20);
        Ok(l)
    }

    fn best_all(&self, sort: Sort, name: &str, year: i32) -> Got<Option<Found>> {
        let mut l = vec![];
        if !self.key().is_empty() {
            match self.tmdb_search(sort, name, year) {
                // The key ended: go on without.
                Err(Fail::Key) => {}
                r => l = r?,
            }
        }
        let mut open = !is_sure(&l) && !is_tied(&l);
        if sort == Sort::Show && open {
            let m = self.maze_search(name, year)?;
            open = !is_sure(&m) && !is_tied(&m);
            l.extend(m.into_iter().next());
        }
        if open && let Some(f) = self.data_search(sort, name, year, 10)?.into_iter().next() {
            // Known here under a name the others do not have: they have more about it.
            let better = if f.sure >= SURE { self.elsewhere(sort, &f)? } else { None };
            l.push(better.unwrap_or(f));
        }
        Ok(l.into_iter().reduce(|a, b| if b.sure > a.sure { b } else { a }))
    }
    /// The same title where more is known of it than at Wikidata.
    fn elsewhere(&self, sort: Sort, f: &Found) -> Got<Option<Found>> {
        let i = self.item(&f.key)?;
        let tmdb = i.one(if sort == Sort::Show { "P4983" } else { "P4947" }).filter(|_| !self.key().is_empty());
        for (from, id) in [("tmdb", tmdb), ("tvmaze", i.one("P8600").filter(|_| sort == Sort::Show))] {
            if let Some(id) = id {
                match self.by_id(sort, from, id) {
                    Err(Fail::Gone | Fail::Key) => {}
                    r => return r.map(|r| Some(Found { sure: f.sure, ..r })),
                }
            }
        }
        Ok(None)
    }

    fn by_id(&self, sort: Sort, from: &str, id: &str) -> Got<Found> {
        let show = sort == Sort::Show;
        if !self.key().is_empty() {
            match self.tmdb_by_id(sort, from, id) {
                Err(Fail::Gone | Fail::Key) => {}
                r => return r,
            }
        }
        if show {
            let key = match from {
                "tvmaze" => id.to_string(),
                "imdb" => self.maze_lookup("imdb", id)?,
                "tvdb" => self.maze_lookup("thetvdb", id)?,
                _ => String::new(),
            };
            if !key.is_empty() {
                return self.maze_one(&key);
            }
        }
        let key = match from {
            "wikidata" => id.to_string(),
            "imdb" => self.with_id("P345", id)?,
            "tmdb" => self.with_id(if show { "P4983" } else { "P4947" }, id)?,
            "tvdb" => self.with_id(if show { "P4835" } else { "P12196" }, id)?,
            _ => String::new(),
        };
        let i = self.item(&key)?;
        if show && let Some(k) = i.one("P8600") {
            return self.maze_one(k);
        }
        let l = self.place().0;
        Ok(Found {
            from: "wikidata".into(),
            key: i.key.clone(),
            name: i.name(&l).into(),
            original: i.original().unwrap_or("").into(),
            year: i.year(sort),
            about: i.described(&l),
            sure: 1.0,
            ..Default::default()
        })
    }

    // ---- small things

    fn place(&self) -> (String, String) {
        self.place.read().unwrap_or_else(|e| e.into_inner()).clone()
    }
    fn key(&self) -> String {
        self.tmdb.read().unwrap_or_else(|e| e.into_inner()).clone()
    }
    fn at(&self, name: &str, real: &str) -> String {
        if self.base.is_empty() { real.into() } else { format!("{}/{name}", self.base) }
    }
    /// With a key the answers are others, and go with it.
    fn about(&self, what: &str, sort: Sort, year: i32) -> String {
        let (l, c) = self.place();
        format!("{}/{what}/{sort:?}/{l}/{c}/{year}", if self.key().is_empty() { "open" } else { "tmdb" })
    }
    fn best_key(&self, sort: Sort, name: &str, year: i32) -> String {
        format!("{}/{}", self.about("best", sort, year), name.trim().to_lowercase())
    }
    /// The kept answer while it is fresh, otherwise a new one, and the old one when nobody answers. "" when there is nothing.
    fn kept(&self, key: &str, age: u64, make: impl FnOnce() -> Got<String>) -> Got<String> {
        if let Some(s) = self.keep.get(key, age) {
            return Ok(s);
        }
        let s = match make() {
            Err(Fail::Gone) => String::new(),
            Err(e @ Fail::Down(_)) => return self.keep.old(key).ok_or(e),
            s => s?,
        };
        self.keep.put(key, &s);
        Ok(s)
    }
}
