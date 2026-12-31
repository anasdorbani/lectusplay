//! The shelf of the library with what is worked out from it once: orders, words to search in, ages, people. Kept until the library has a new shelf.

use super::No;
use super::convert::Convert;
use super::near::Lines;
use super::places::Known;
use super::sessions::Playing;
use super::small::Left;
use super::users::Quick;
use lectusplay_library::know::{Look, Role, Sort};
use lectusplay_library::{Item, Library, Shelf, Shown, sort_name};
use lectusplay_lists::core::age_of;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

/// Orders that are kept: an app asks for the same one page after page.
const ORDERS: usize = 24;

/// Where everything comes from: the library, or in tests a shelf made by hand.
pub struct Stock {
    from: From,
    index: Mutex<Option<Arc<Index>>>,
    pub places: Known,
    pub playing: Playing,
    pub lines: Lines,
    pub quick: Quick,
    pub left: Left,
    convert: OnceLock<Arc<Convert>>,
}
enum From {
    Library(Arc<Library>),
    #[cfg(test)]
    Hand {
        shelf: Arc<Shelf>,
        picture: Option<std::path::PathBuf>,
        others: bool,
    },
}
impl Stock {
    pub fn new(l: Arc<Library>) -> Stock {
        Stock {
            from: From::Library(l),
            index: Mutex::default(),
            places: Known::default(),
            playing: Playing::default(),
            lines: Lines::default(),
            quick: Quick::default(),
            left: Left::default(),
            convert: OnceLock::new(),
        }
    }
    #[cfg(test)]
    pub fn by_hand(shelf: Shelf, picture: Option<std::path::PathBuf>, others: bool) -> Stock {
        Stock {
            from: From::Hand { shelf: Arc::new(shelf), picture, others },
            index: Mutex::default(),
            places: Known::default(),
            playing: Playing::default(),
            lines: Lines::default(),
            quick: Quick::default(),
            left: Left::default(),
            convert: OnceLock::new(),
        }
    }
    /// Converting begins with the folder where its pieces lie.
    pub fn converts(self, dir: &std::path::Path) -> Stock {
        self.left.at(dir.join("apps.json"));
        let _ = self.convert.set(Arc::new(Convert::open(dir)));
        self
    }
    pub(in crate::web) fn convert(&self) -> Result<&Arc<Convert>, No> {
        self.convert.get().ok_or(No::Why(404, "converter"))
    }
    /// For the admin.
    pub fn library(&self) -> Option<Arc<Library>> {
        match &self.from {
            From::Library(l) => Some(l.clone()),
            #[cfg(test)]
            From::Hand { .. } => None,
        }
    }
    pub fn stop(&self) {
        if let Some(l) = self.convert.get().and_then(|v| v.later.get()) {
            l.stop();
        }
        if let Some(l) = self.convert.get().and_then(|v| v.loads.get()) {
            l.stop();
        }
        match &self.from {
            From::Library(l) => l.stop(),
            #[cfg(test)]
            From::Hand { .. } => {}
        }
    }
    fn shelf(&self) -> Arc<Shelf> {
        match &self.from {
            From::Library(l) => l.shelf(),
            #[cfg(test)]
            From::Hand { shelf, .. } => shelf.clone(),
        }
    }
    /// Whether apps made for Jellyfin may come in.
    pub fn others(&self) -> bool {
        match &self.from {
            From::Library(l) => l.settings().others,
            #[cfg(test)]
            From::Hand { others, .. } => *others,
        }
    }
    pub fn picture(&self, id: &str, look: Look, n: usize, wide: u32, high: u32) -> Option<Shown> {
        match &self.from {
            From::Library(l) => l.picture(id, look, n, wide, high),
            #[cfg(test)]
            From::Hand { picture, .. } => picture.clone().map(|path| Shown { path, kind: "image/jpeg", tag: format!("{id}{look:?}{n}{wide}{high}") }),
        }
    }
    pub fn person_picture(&self, name: &str, wide: u32) -> Option<Shown> {
        match &self.from {
            From::Library(l) => l.person_picture(name, wide),
            #[cfg(test)]
            From::Hand { picture, .. } => picture.clone().map(|path| Shown { path, kind: "image/jpeg", tag: format!("{name}{wide}") }),
        }
    }
    /// The shelf as it is now.
    pub fn now(&self) -> Arc<Index> {
        let s = self.shelf();
        let mut i = self.index.lock().unwrap_or_else(|e| e.into_inner());
        match &*i {
            Some(x) if Arc::ptr_eq(&x.shelf, &s) => x.clone(),
            _ => i.insert(Arc::new(Index::new(s))).clone(),
        }
    }
}

/// Somebody who is in films.
pub struct Someone {
    pub name: String,
    pub picture: String,
    /// Its maker and licence, when they must be named.
    pub credit: String,
    /// Where they are, by the place on the shelf.
    pub items: Vec<u32>,
}

pub struct Index {
    pub shelf: Arc<Shelf>,
    words: OnceLock<Vec<String>>,
    sorted: OnceLock<Vec<String>>,
    ages: OnceLock<HashMap<String, u8>>,
    people: OnceLock<HashMap<String, Someone>>,
    albums: OnceLock<HashMap<String, Vec<u32>>>,
    orders: Mutex<HashMap<String, Arc<Vec<u32>>>>,
}

/// The number of something that is only a name: a person, a genre, a studio, the view of a folder.
pub fn named(what: &str, name: &str) -> String {
    let h = Sha256::digest(format!("{what}\n{}", name.trim().to_lowercase()));
    h.iter().take(16).map(|b| format!("{b:02x}")).collect()
}
pub fn sort_of(i: &Item) -> String {
    sort_name(i.facts.sort.as_deref().unwrap_or(i.name()))
}
/// Small letters without accents.
pub fn fold(s: &str) -> String {
    s.nfkd().filter(|c| !is_combining_mark(*c)).flat_map(char::to_lowercase).collect()
}

impl Index {
    pub fn new(shelf: Arc<Shelf>) -> Index {
        Index { shelf, words: OnceLock::new(), sorted: OnceLock::new(), ages: OnceLock::new(), people: OnceLock::new(), albums: OnceLock::new(), orders: Mutex::default() }
    }
    pub fn at(&self, i: u32) -> &Arc<Item> {
        &self.shelf.items[i as usize]
    }
    pub fn place(&self, id: &str) -> Option<u32> {
        self.shelf.by_id.get(id).map(|i| *i as u32)
    }
    /// The show of a season or an episode.
    pub fn show(&self, i: &Item) -> Option<&Arc<Item>> {
        let of = |id: &str| if id.is_empty() { None } else { self.shelf.find(id) };
        match i.sort {
            Sort::Season => of(&i.show).or_else(|| of(&i.parent)),
            Sort::Episode => of(&i.show).or_else(|| of(&i.parent).and_then(|p| if p.sort == Sort::Season { of(&p.parent) } else { Some(p) })),
            _ => None,
        }
    }
    /// From which age it is. An episode is as its show, unless it says more itself; an extra as its title.
    pub fn age(&self, i: &Item) -> Option<u8> {
        let ages = self.ages.get_or_init(|| self.shelf.items.iter().filter_map(|i| Some((i.id.clone(), age_of(i.facts.age.as_deref()?)?))).collect());
        let own = ages.get(&i.id);
        let above = self.show(i).or_else(|| if i.sort == Sort::Extra { self.shelf.find(&i.parent) } else { None }).filter(|a| a.id != i.id).and_then(|a| ages.get(&a.id));
        own.into_iter().chain(above).max().copied()
    }
    /// The name of an item to search in.
    pub fn words(&self, i: u32) -> &str {
        &self.words.get_or_init(|| self.shelf.items.iter().map(|i| fold(&format!("{}\n{}", i.name(), i.facts.original.as_deref().unwrap_or("")))).collect())[i as usize]
    }
    /// What it is put in order by: without "The" in front.
    pub fn sorted(&self, i: u32) -> &str {
        &self.sorted.get_or_init(|| self.shelf.items.iter().map(|i| sort_of(i)).collect())[i as usize]
    }
    pub fn people(&self) -> &HashMap<String, Someone> {
        self.people.get_or_init(|| {
            let mut m: HashMap<String, Someone> = HashMap::new();
            // Most names come again and again, and a number takes longer to make than to find.
            let mut ids: HashMap<&str, String> = HashMap::new();
            for (n, i) in self.shelf.items.iter().enumerate() {
                for Role { name, picture, credit, .. } in &i.facts.people {
                    let id = ids.entry(name).or_insert_with(|| named("person", name));
                    let p = m.entry(id.clone()).or_insert_with(|| Someone { name: name.trim().into(), picture: String::new(), credit: String::new(), items: vec![] });
                    if p.picture.is_empty() {
                        p.picture.clone_from(picture);
                        p.credit.clone_from(credit);
                    }
                    if p.items.last() != Some(&(n as u32)) {
                        p.items.push(n as u32);
                    }
                }
            }
            m
        })
    }
    /// The albums that are by an artist, by the number of the artist.
    pub fn albums(&self) -> &HashMap<String, Vec<u32>> {
        self.albums.get_or_init(|| {
            let mut m: HashMap<String, Vec<u32>> = HashMap::new();
            for (n, i) in self.shelf.items.iter().enumerate().filter(|x| x.1.sort == Sort::Album) {
                i.more.iter().flat_map(|m| &m.album_artists).for_each(|a| m.entry(a.id.clone()).or_default().push(n as u32));
            }
            m
        })
    }
    /// All items in the order of this name, made the first time.
    pub fn order(&self, name: &str, make: impl FnOnce() -> Vec<u32>) -> Arc<Vec<u32>> {
        if let Some(o) = self.orders.lock().unwrap_or_else(|e| e.into_inner()).get(name) {
            return o.clone();
        }
        let o = Arc::new(make());
        let mut all = self.orders.lock().unwrap_or_else(|e| e.into_inner());
        if all.len() >= ORDERS {
            all.clear();
        }
        all.insert(name.into(), o.clone());
        o
    }
}
