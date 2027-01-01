//! All channels, movies and shows the user kept, in memory, with the versions of one title joined. Never changes once made. The same as Catalog.java.

use crate::java::{len16, rx, upper};
use crate::lists::{Entry, List};
use crate::names::{self, LANGUAGE_CODES, LANGUAGES, MANY, group_key, mark, same};
use crate::{Category, Kind, apps, groups};
use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, OnceLock};

const NONE: u32 = u32::MAX;

/// Stands before a tag that is the name of an edition, as somebody gave it.
pub(crate) const EDITION: char = '=';

/// How a catalog is put together.
#[derive(Clone, Debug)]
pub struct CatalogOptions {
    /// The same film in 4K, HD and with French titles is one film with three versions.
    pub merge: bool,
    /// The best quality first among versions.
    pub best_first: bool,
    /// Whether titles for adults are in it.
    pub adult: bool,
    /// Categories the user left out.
    pub hidden: Vec<CategoryKey>,
    /// What the user calls each service, only used to tell versions apart.
    pub service_names: Vec<ServiceName>,
    /// What the admin set for who watches; None for the admin.
    pub limited: Option<crate::limits::Limited>,
    /// The languages the viewer wants titles in, the first one most: of several copies that one stands for all.
    pub languages: Vec<u8>,
}

impl Default for CatalogOptions {
    fn default() -> Self {
        CatalogOptions { merge: true, best_first: true, adult: false, hidden: Vec::new(), service_names: Vec::new(), limited: None, languages: vec![1] }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CategoryKey {
    pub service: u16,
    pub kind: Kind,
    pub id: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServiceName {
    pub service: u16,
    pub name: String,
}

/// A channel, a movie or a show, with all that is known about it.
#[derive(Clone, Debug, PartialEq)]
pub struct Title {
    /// Its place in this catalog, for the questions below. Not the same in the next catalog; `key` is.
    pub number: u32,
    /// "service:kind:id", to remember it by.
    pub key: String,
    pub service: u16,
    pub kind: Kind,
    /// What the service calls it, for addresses.
    pub id: String,
    pub name: String,
    pub year: i32,
    /// An index into [`LANGUAGES`].
    pub language: u8,
    pub quality: u8,
    /// See [`mark`].
    pub extra: u16,
    pub season: u8,
    pub tag: Option<String>,
    /// One bit for each of [`names::GENRES`].
    pub genres: u32,
    pub rating: f32,
    /// In seconds since 1970.
    pub added: i64,
    pub adult: bool,
    /// Its place in [`Catalog::categories`].
    pub category: Option<u32>,
    pub channel_number: i32,
    /// How many days back a channel can be watched.
    pub archive_days: u8,
    /// The guide's name for a channel.
    pub epg: Option<String>,
    pub icon: Option<String>,
    /// The end of a file's name; for a channel of a playlist, how its past is asked for.
    pub extension: Option<String>,
    /// Where it plays, when the list says so itself.
    pub url: Option<String>,
    pub plot: Option<String>,
    pub people: Option<String>,
    /// How many versions there are, this one included.
    pub versions: u32,
    /// What is inside, in a few letters: "4K", then "EN  FR  IT  +2".
    pub quality_mark: String,
    pub language_mark: String,
}

/// One version of a title, with only what tells it from the others: "English, 4K HDR".
#[derive(Clone, Debug, PartialEq)]
pub struct Version {
    pub title: Title,
    pub label: String,
    /// The name of its edition as the label says it, such as "Director's cut"; "" when it has none.
    pub edition: String,
}

/// A smaller group of channels, such as "Sky Sports" inside Sports.
#[derive(Clone, Debug, PartialEq)]
pub struct ChannelGroup {
    pub name: String,
    /// Numbers of titles.
    pub channels: Vec<u32>,
}

/// A streaming service and how much of it is there.
#[derive(Clone, Debug, PartialEq)]
pub struct AppShelf {
    /// Its place in [`crate::streaming_apps`].
    pub app: u8,
    pub name: String,
    pub count: u32,
    /// The three best known, by number.
    pub top: Vec<u32>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Order {
    /// As the service has them.
    #[default]
    Service,
    /// By letters, but numbers as numbers: Sport 2 comes before Sport 11.
    Name,
    Rating,
    Year,
    Newest,
    /// What many countries carry is what people know.
    Known,
}

/// Which titles to list.
#[derive(Clone, Debug, Default)]
pub struct Filter {
    pub kind: Kind,
    /// A place in [`Catalog::categories`]; any version counts.
    pub category: Option<u32>,
    /// A place in [`names::GENRES`].
    pub genre: Option<u8>,
    pub language: Option<u8>,
    /// A place in [`crate::streaming_apps`].
    pub app: Option<u8>,
    pub order: Order,
}

/// What may differ from the list: the first of several versions stands for all of them.
#[derive(Clone)]
pub(crate) struct Node {
    row: u32,
    name_row: u32,
    /// The next version.
    next: u32,
    /// The place of its title in `all`.
    pub(crate) head: u32,
    pub(crate) added: i32,
    pub(crate) genres: u32,
    pub(crate) rating: f32,
    pub(crate) cat: i32,
    list: u16,
    name_list: u16,
    pub(crate) year: i16,
    pub(crate) kind: Kind,
}

pub struct Catalog {
    lists: Vec<Arc<List>>,
    pub(crate) nodes: Vec<Node>,
    /// The titles: the first node of each.
    pub(crate) all: Vec<u32>,
    /// A number for each name, so that many names can be looked up in one pass.
    pub(crate) hashes: Vec<u64>,
    /// The same for what other versions of a title are called, with its place in `all`. Sorted.
    pub(crate) called: Vec<(u64, u32)>,
    kinds: [Vec<u32>; 3],
    cats: Vec<Category>,
    /// A plain table instead of a map: with a hundred thousand titles that saves a lot of memory.
    keys: Vec<u32>,
    names: HashMap<u16, String>,
    best: bool,
    pub(crate) index: OnceLock<crate::search::Index>,
    cat_apps: OnceLock<Vec<Option<u8>>>,
}

pub(crate) fn hash(s: &str) -> u64 {
    hash_on(0, s.as_bytes())
}
/// Goes on with a sum, or begins with 0.
pub(crate) fn hash_on(sum: u64, b: &[u8]) -> u64 {
    b.iter().fold(if sum == 0 { 0xcbf29ce484222325 } else { sum }, |h, b| (h ^ *b as u64).wrapping_mul(0x100000001b3))
}

impl Catalog {
    /// Puts lists together. The words to search by are made by the first search, or by [`Catalog::prepare_search`].
    pub fn new(lists: Vec<Arc<List>>, options: &CatalogOptions) -> Catalog {
        let mut lists: Vec<_> = lists.into_iter().take(u16::MAX as usize).collect();
        lists.sort_by_key(|l| l.service);
        let limits = options.limited.as_ref().map(|l| &l.limits);
        lists.retain(|l| limits.is_none_or(|x| x.service(l.service)));
        let adult = options.adult && !limits.is_some_and(|x| x.young());
        let hidden: HashSet<(u16, Kind, &str)> = options.hidden.iter().map(|h| (h.service, h.kind, h.id.as_str())).collect();
        let mut c = Catalog {
            nodes: Vec::with_capacity(lists.iter().map(|l| l.rows.len()).sum()),
            all: Vec::new(),
            hashes: Vec::new(),
            called: Vec::new(),
            kinds: Default::default(),
            cats: Vec::new(),
            keys: Vec::new(),
            names: options.service_names.iter().map(|s| (s.service, s.name.clone())).collect(),
            best: options.best_first,
            index: OnceLock::new(),
            cat_apps: OnceLock::new(),
            lists,
        };
        for l in &c.lists {
            let rules = limits.map(|x| x.of(l.service));
            c.cats.extend(l.cats.iter().filter(|x| x.count > 0 && !rules.as_ref().is_some_and(|r| r.hides_all(x))).cloned());
        }
        c.cats.sort_by_key(|x| (x.service, x.kind));
        let place: HashMap<(u16, Kind, &str), i32> = c.cats.iter().enumerate().map(|(i, x)| ((x.service, x.kind, x.id.as_str()), i as i32)).collect();
        for (li, l) in c.lists.iter().enumerate() {
            let rules = limits.map(|x| x.of(l.service));
            let old = options.limited.as_ref().map_or(vec![], |x| x.limits.too_old(l, &x.ages));
            let out: HashSet<(Kind, &str)> = l.cats.iter().filter(|x| rules.as_ref().is_some_and(|r| r.hides_all(x))).map(|x| (x.kind, x.id.as_str())).collect();
            // Which category each word of the list is, for each kind; -2 for one that is left out.
            let at: Vec<[i32; 3]> = l
                .words
                .iter()
                .map(|w| {
                    [Kind::Live, Kind::Movie, Kind::Series].map(|k| {
                        if hidden.contains(&(l.service, k, w.as_str())) || out.contains(&(k, w.as_str())) || rules.as_ref().is_some_and(|r| r.hides(k, w)) {
                            -2
                        } else {
                            place.get(&(l.service, k, w.as_str())).copied().unwrap_or(-1)
                        }
                    })
                })
                .collect();
            for (i, r) in l.rows.iter().enumerate() {
                let cat = if r.cat == 0 && rules.is_none() { -1 } else { at[r.cat as usize][r.kind as usize] };
                if cat == -2 || r.adult && !adult || old.get(i) == Some(&true) {
                    continue;
                }
                c.nodes.push(Node {
                    row: i as u32,
                    name_row: i as u32,
                    next: NONE,
                    head: 0,
                    added: r.added,
                    genres: r.genres,
                    rating: r.rating,
                    cat,
                    list: li as u16,
                    name_list: li as u16,
                    year: r.year,
                    kind: r.kind,
                });
            }
        }
        let lists = &c.lists;
        c.nodes.sort_by_key(|n| {
            let l = &lists[n.list as usize];
            (l.service, n.kind, l.rows[n.row as usize].num)
        });
        c.learn();
        c.join_versions(options.merge, &options.languages);
        c
    }

    fn join_versions(&mut self, merge: bool, languages: &[u8]) {
        let keys = self.same_names(merge);
        let mut live: HashMap<(u8, &str), u32> = HashMap::new();
        let mut place: HashMap<(Kind, &str), usize> = HashMap::new();
        let mut named: Vec<Vec<u32>> = Vec::new();
        let mut inside = vec![false; self.nodes.len()];
        if merge {
            for (i, key) in keys.iter().enumerate() {
                let i = i as u32;
                if self.nodes[i as usize].kind == Kind::Live {
                    if len16(key) < 2 {
                        continue;
                    }
                    let first = *live.entry((self.entry(i).language, key)).or_insert(i);
                    if first != i {
                        self.join(first, i);
                        inside[i as usize] = true;
                    }
                } else {
                    let kind = self.nodes[i as usize].kind;
                    let at = *place.entry((kind, key)).or_insert_with(|| {
                        named.push(Vec::new());
                        named.len() - 1
                    });
                    named[at].push(i);
                }
            }
            self.translated(&place, &mut named);
            let films = named.into_iter().flat_map(|l| if l.len() > 1 { self.apart(&l) } else { vec![l] }).filter(|g| !g.is_empty()).collect();
            for mut g in self.works(films) {
                if g.len() < 2 {
                    continue;
                }
                self.first_of(&mut g, languages);
                for &t in g.iter().skip(1) {
                    self.join(g[0], t);
                    inside[t as usize] = true;
                }
            }
        }
        self.all = (0..self.nodes.len() as u32).filter(|&i| !inside[i as usize]).collect();
        self.all.shrink_to_fit();
        self.hashes = Vec::with_capacity(self.all.len());
        for at in 0..self.all.len() {
            let first = self.all[at];
            let n = &self.nodes[first as usize];
            // What was worked out above is still right, but for "&" and names taken over from another version.
            let name = self.name(first);
            let known = merge && n.kind != Kind::Live && n.row == n.name_row && !name.contains('&') || merge && n.kind == Kind::Live;
            self.hashes.push(if known { hash(&keys[first as usize]) } else { hash(&same(name)) });
            self.kinds[n.kind as usize].push(first);
            let mut v = first;
            while v != NONE {
                if merge && v != first && self.nodes[v as usize].kind != Kind::Live && (keys[v as usize] != keys[first as usize] || self.name(v).contains('&') != self.name(first).contains('&')) {
                    self.called.push((hash(&same(self.name(v))), at as u32));
                }
                self.nodes[v as usize].head = at as u32;
                v = self.nodes[v as usize].next;
            }
        }
        self.called.sort_unstable();
    }

    /// Whether any version of a title is called this; as [`same`] has it.
    pub(crate) fn is_called(&self, first: u32, name: &str) -> bool {
        same(self.name(first)) == name || self.nodes[first as usize].kind != Kind::Live && self.chain(first).skip(1).any(|v| same(self.name(v)) == name)
    }

    /// The names as they are compared; most of the work of joining, so on several threads.
    fn same_names(&self, merge: bool) -> Vec<String> {
        if !merge {
            return Vec::new();
        }
        in_pieces(self.nodes.len(), |r| r.map(|i| if self.nodes[i].kind == Kind::Live { same(self.name(i as u32)) } else { group_key(self.name(i as u32)) }).collect::<Vec<_>>()).concat()
    }

    // ---- one title

    pub(crate) fn entry(&self, i: u32) -> &Entry {
        let n = &self.nodes[i as usize];
        &self.lists[n.list as usize].rows[n.row as usize]
    }
    fn list(&self, i: u32) -> &List {
        &self.lists[self.nodes[i as usize].list as usize]
    }
    pub(crate) fn icon(&self, i: u32) -> &str {
        self.list(i).str(self.entry(i).icon)
    }
    pub(crate) fn name(&self, i: u32) -> &str {
        let n = &self.nodes[i as usize];
        let l = &self.lists[n.name_list as usize];
        l.str(l.rows[n.name_row as usize].name)
    }
    fn xid(&self, i: u32) -> &str {
        self.list(i).str(self.entry(i).xid)
    }
    /// The people of a title, each version by itself.
    pub(crate) fn people(&self, i: u32) -> &str {
        self.list(i).str(self.entry(i).about).split_once('\n').map_or("", |x| x.1)
    }
    pub(crate) fn chain(&self, first: u32) -> impl Iterator<Item = u32> + '_ {
        std::iter::successors(Some(first), |&i| Some(self.nodes[i as usize].next).filter(|&n| n != NONE))
    }
    /// The nodes in the order the service sent them.
    pub(crate) fn as_sent(&self) -> Vec<u32> {
        let mut l: Vec<u32> = (0..self.nodes.len() as u32).collect();
        l.sort_by_key(|&i| (self.nodes[i as usize].list, self.nodes[i as usize].row));
        l
    }

    pub(crate) fn title(&self, i: u32) -> Title {
        let (n, e, l) = (&self.nodes[i as usize], self.entry(i), self.list(i));
        let some = |s: &str| (!s.is_empty()).then(|| s.to_string());
        let about = l.str(e.about);
        let (plot, people) = about.split_once('\n').unwrap_or((about, ""));
        let (mut best, mut langs, mut versions): (u8, Vec<u8>, u32) = (0, Vec::new(), 0);
        for v in self.chain(i) {
            let v = self.entry(v);
            versions += 1;
            best = best.max(v.quality);
            if v.language > 0 && !langs.contains(&v.language) {
                langs.push(v.language);
            }
        }
        let mut language_mark = langs.iter().take(3).map(|&x| LANGUAGE_CODES[x as usize]).collect::<Vec<_>>().join("  ");
        if langs.len() > 3 {
            language_mark += &format!("  +{}", langs.len() - 3);
        }
        Title {
            number: i,
            key: format!("{}:{}:{}", l.service, n.kind as u8, l.str(e.xid)),
            service: l.service,
            kind: n.kind,
            id: l.str(e.xid).into(),
            name: self.name(i).into(),
            year: n.year as i32,
            language: e.language,
            quality: e.quality,
            extra: e.extra & !mark::AGE,
            season: e.season,
            tag: l.word(e.tag).map(|t| t.trim_start_matches(EDITION).into()),
            genres: n.genres,
            rating: n.rating,
            added: n.added as i64,
            adult: e.adult,
            category: u32::try_from(n.cat).ok(),
            channel_number: e.num,
            archive_days: if n.kind == Kind::Live { e.archive.min(30) as u8 } else { 0 },
            epg: l.word(e.epg).map(Into::into),
            icon: some(if n.kind == Kind::Live { self.icon(i) } else { self.chain(i).map(|v| self.icon(v)).find(|s| !s.is_empty()).unwrap_or("") }),
            extension: l.word(e.ext).map(Into::into),
            url: some(l.str(e.url)),
            plot: some(plot),
            people: some(people),
            versions,
            quality_mark: if best > 1 { names::quality_name(best).into() } else { String::new() },
            language_mark,
        }
    }

    /// The title with this number.
    pub fn get(&self, number: u32) -> Option<Title> {
        ((number as usize) < self.nodes.len()).then(|| self.title(number))
    }

    fn spot(service: u16, kind: Kind, xid: &str) -> usize {
        let h = hash(xid) ^ ((service as u64) << 2 | kind as u64).wrapping_mul(0x9e3779b97f4a7c15);
        (h ^ h >> 29) as usize
    }

    fn learn(&mut self) {
        let mut t = vec![NONE; (self.nodes.len() * 2).next_power_of_two().max(16)];
        for i in 0..self.nodes.len() as u32 {
            let mut p = Self::spot(self.list(i).service, self.nodes[i as usize].kind, self.xid(i)) & (t.len() - 1);
            while t[p] != NONE {
                p = (p + 1) & (t.len() - 1);
            }
            t[p] = i;
        }
        self.keys = t;
    }

    /// The title a `key` stands for.
    pub fn find_key(&self, key: &str) -> Option<Title> {
        let mut p = key.splitn(3, ':');
        let service: u16 = p.next()?.parse().ok()?;
        let kind = match p.next()? {
            "0" => Kind::Live,
            "1" => Kind::Movie,
            "2" => Kind::Series,
            _ => return None,
        };
        let xid = p.next()?;
        let mut p = Self::spot(service, kind, xid) & (self.keys.len() - 1);
        while self.keys[p] != NONE {
            let i = self.keys[p];
            if self.list(i).service == service && self.nodes[i as usize].kind == kind && self.xid(i) == xid {
                return Some(self.title(i));
            }
            p = (p + 1) & (self.keys.len() - 1);
        }
        None
    }

    /// The entry shown in lists that stands for this title and its other versions.
    pub fn head(&self, number: u32) -> Option<Title> {
        let n = self.nodes.get(number as usize)?;
        Some(self.title(self.all[n.head as usize]))
    }

    // ---- joining

    /// "Slow Horses – Ein Fall für Jackson Lamb" is Slow Horses: a second name that only translations have, for something of the same year.
    /// If the long name exists in English or in a list for everybody, it is a title of its own, such as "Dexter: New Blood".
    fn translated(&self, place: &HashMap<(Kind, &str), usize>, named: &mut [Vec<u32>]) {
        let mut to: Vec<(usize, usize)> = Vec::new();
        for (at, l) in named.iter().enumerate() {
            let name = self.name(l[0]);
            if !name.contains(' ') {
                continue;
            }
            let Some(m) = SUBTITLE.find(name) else { continue };
            if ENGLISH.is_match(m.str(2)) {
                continue;
            }
            let kind = self.nodes[l[0] as usize].kind;
            let Some(&base) = place.get(&(kind, group_key(m.str(1)).as_str())) else { continue };
            if base == at {
                continue;
            }
            let all = l.iter().all(|&t| {
                let (y, lang) = (self.nodes[t as usize].year, self.entry(t).language);
                y > 0 && named[base].iter().any(|&b| self.nodes[b as usize].year == y) && lang > 1 && lang != 3 && lang != MANY
            });
            if all {
                to.push((at, base));
            }
        }
        // Several second names of one title are added in the order the TV app has them, that of Java's HashMap: it only shows among versions of equal worth.
        let room = (4..40).map(|n| 1usize << n).find(|c| named.len() <= c / 4 * 3).unwrap_or(16) as u32;
        to.sort_by_cached_key(|&(at, _)| {
            let t = named[at][0];
            let key = format!("{}{}", self.nodes[t as usize].kind as u8, group_key(self.name(t)));
            let h = crate::java::hash_code(&key);
            (h ^ h >> 16) & (room - 1)
        });
        let bases: HashSet<usize> = to.iter().map(|x| x.1).collect();
        for (at, base) in to {
            if !bases.contains(&at) {
                let l = std::mem::take(&mut named[at]);
                named[base].extend(l);
            }
        }
    }

    /// Titles with one name, split into the films they are: the same year, or one beside it. Without a year it joins only when there is no doubt.
    fn apart(&self, l: &[u32]) -> Vec<Vec<u32>> {
        let year = |t: u32| self.nodes[t as usize].year;
        let extra = |t: u32| self.entry(t).extra;
        let guess = |t: u32| extra(t) & mark::GUESS != 0;
        let mut out: Vec<Vec<u32>> = Vec::new();
        let mut years: BTreeMap<i16, usize> = BTreeMap::new();
        // A date beside a show may be that of its latest season; the year in a name counts more.
        let named = l.iter().any(|&t| self.nodes[t as usize].kind == Kind::Series && year(t) > 0 && !guess(t));
        for &t in l {
            if year(t) > 0 && !(named && guess(t)) {
                *years.entry(year(t)).or_default() += 1;
            }
        }
        let mut of: HashMap<i16, usize> = HashMap::new();
        while let Some((&top, _)) = years.iter().max_by_key(|(y, n)| (**n, Reverse(**y))) {
            for y in top - 1..=top.saturating_add(1) {
                if years.remove(&y).is_some() {
                    of.insert(y, out.len());
                }
            }
            out.push(Vec::new());
        }
        if out.len() != 1 {
            out.push(Vec::new());
        }
        let rest = out.len() - 1;
        for &t in l {
            let g = if year(t) == 0 { rest } else { of.get(&year(t)).copied().unwrap_or(rest) };
            out[g].push(t);
        }
        // Without years "(US)" and "(UK)" tell two shows apart.
        const LANDS: u16 = mark::US | mark::UK | mark::AU;
        if out.len() == 1 && out[rest].iter().any(|&t| year(t) > 0) {
            return out;
        }
        let seen = out[rest].iter().fold(0, |s, &t| s | extra(t) & LANDS);
        if seen.count_ones() < 2 {
            return out;
        }
        let rest = out.pop().unwrap_or_default();
        for land in [0, mark::US, mark::UK, mark::AU] {
            let g: Vec<u32> = rest.iter().copied().filter(|&t| extra(t) & LANDS == land).collect();
            if !g.is_empty() {
                out.push(g);
            }
        }
        out
    }

    /// Keeps the first one, so it can stand for all versions; the preferred version goes first behind it.
    fn join(&mut self, first: u32, t: u32) {
        let (f, x) = (first as usize, t as usize);
        let add = self.nodes[x].clone();
        let (fe, te) = (self.entry(first).clone(), self.entry(t).clone());
        let n = &mut self.nodes[f];
        n.genres |= add.genres;
        n.added = n.added.max(add.added);
        if n.rating == 0.0 {
            n.rating = add.rating;
        }
        if n.kind == Kind::Live && te.archive > 0 && fe.archive == 0 {
            let next = std::mem::replace(&mut n.next, t);
            self.nodes[x].next = next;
            return;
        }
        if n.kind != Kind::Live {
            if n.year == 0 || fe.extra & mark::GUESS != 0 && te.extra & mark::GUESS == 0 && add.year > 0 {
                n.year = add.year;
            }
            let loud = |s: &str| s == upper(s);
            if loud(self.name(first)) && !loud(self.name(t)) && self.same_name(first, t) {
                let n = &mut self.nodes[f];
                n.name_list = add.name_list;
                n.name_row = add.name_row;
            }
        }
        let rank = |e: &Entry| e.quality * 2 + (e.language == 1) as u8;
        let mut p = first;
        loop {
            let next = self.nodes[p as usize].next;
            if next == NONE || self.best && rank(self.entry(next)) < rank(&te) {
                break;
            }
            p = next;
        }
        self.nodes[x].next = self.nodes[p as usize].next;
        self.nodes[p as usize].next = t;
    }

    // ---- versions

    /// Versions of a title, the one to play first at the front: in the language asked for (0 for none), then the others one language after the other.
    pub fn versions(&self, number: u32, language: u8) -> Vec<Version> {
        if number as usize >= self.nodes.len() {
            return Vec::new();
        }
        let l = self.sorted_versions(number, language);
        let edition = |i: u32| {
            let tag = self.list(i).word(self.entry(i).tag).unwrap_or("");
            tag.strip_prefix(EDITION).or(Some(tag).filter(|t| crate::names::is_cut(t))).unwrap_or("").to_string()
        };
        self.labels(&l).into_iter().zip(&l).map(|(label, &i)| Version { title: self.title(i), label, edition: edition(i) }).collect()
    }

    pub(crate) fn sorted_versions(&self, first: u32, language: u8) -> Vec<u32> {
        let mut l: Vec<u32> = self.chain(first).collect();
        let head = self.entry(first);
        if head.kind == Kind::Live {
            if self.best {
                l.sort_by_key(|&i| Reverse(self.entry(i).quality));
            }
            return l;
        }
        let first = if language > 0 && l.iter().any(|&i| self.entry(i).language == language) { language } else { head.language };
        let turn = |e: &Entry| {
            (if e.language == first {
                0
            } else if e.language == MANY {
                1
            } else if e.language == 0 {
                99
            } else {
                e.language as i32 + 1
            }) * 2
                + (e.extra & mark::SUBS != 0) as i32
        };
        let worth = |e: &Entry| {
            let has = |m: u16, n: i32| if e.extra & m != 0 { n } else { 0 };
            has(mark::CAM, -64) + e.quality as i32 * 8 + has(mark::THREE_D, -4) + has(mark::DOLBY, 2) + has(mark::HDR, 1)
        };
        l.sort_by_key(|&i| {
            let e = self.entry(i);
            (turn(e), e.season, if self.best { -worth(e) } else { 0 })
        });
        l
    }

    /// What tells versions apart, and only that: "English, 4K HDR", "French with subtitles".
    pub(crate) fn labels(&self, l: &[u32]) -> Vec<String> {
        const BASE: usize = 3;
        let p: Vec<[String; 8]> = l
            .iter()
            .map(|&i| {
                let (e, list) = (self.entry(i), self.list(i));
                let has = |m: u16| e.extra & m != 0;
                let mut lang = LANGUAGES.get(e.language as usize).copied().unwrap_or("").to_string();
                if has(mark::SUBS) {
                    lang = if lang.is_empty() { "With subtitles".into() } else { lang + " with subtitles" };
                }
                let light = if has(mark::DOLBY) {
                    "Dolby Vision"
                } else if has(mark::HDR) {
                    "HDR"
                } else {
                    ""
                };
                let mut q = [names::quality_name(e.quality), light, if has(mark::THREE_D) { "3D" } else { "" }].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" ");
                if has(mark::CAM) {
                    q = if q.is_empty() { "filmed in a cinema".into() } else { q + ", filmed in a cinema" };
                }
                [
                    lang,
                    if e.season > 0 { format!("season {}", e.season) } else { String::new() },
                    q,
                    list.word(e.tag).unwrap_or("").trim_start_matches(EDITION).into(),
                    if has(mark::ALSO) {
                        "many languages"
                    } else if has(mark::DUB) {
                        "dubbed"
                    } else {
                        ""
                    }
                    .into(),
                    if has(mark::HEVC) { "HEVC".into() } else { String::new() },
                    self.cats.get(self.nodes[i as usize].cat as usize).map(|c| c.name.clone()).unwrap_or_default(),
                    self.names.get(&list.service).cloned().unwrap_or_default(),
                ]
                .map(|s| crate::java::trim(&s.replace(['✪', '★'], "")).to_string()) // stars a service puts before its names
            })
            .collect();
        let n = l.len();
        let mut out = vec![String::new(); n];
        // The name somebody gave an edition is always said, also when the quality alone would do.
        let edition: Vec<bool> = l.iter().map(|&i| n > 1 && self.list(i).word(self.entry(i).tag).is_some_and(|t| t.starts_with(EDITION))).collect();
        #[allow(clippy::needless_range_loop)]
        for k in 0..8 {
            let add: Vec<bool> = (0..n).map(|i| (0..n).any(|j| (k < BASE || out[i] == out[j]) && p[i][k] != p[j][k]) || k == 3 && edition[i]).collect();
            for i in 0..n {
                if !add[i] {
                    continue;
                }
                let s = if p[i][k].is_empty() && k == 0 { "Unknown language" } else { p[i][k].as_str() };
                if s.is_empty() {
                    continue;
                }
                if out[i].is_empty() {
                    let f = s.chars().next().map_or(0, char::len_utf8);
                    out[i] = upper(&s[..f]) + &s[f..];
                } else {
                    out[i] = format!("{}, {s}", out[i]);
                }
            }
        }
        // One alone has nothing to be told from: how good it is can still be said.
        if n == 1 && out[0].is_empty() && !p[0][2].is_empty() {
            out[0] = p[0][2].clone();
        }
        let mut count: HashMap<String, usize> = HashMap::new();
        for s in &mut out {
            let c = count.entry(s.clone()).or_default();
            *c += 1;
            if s.is_empty() {
                *s = if n > 1 { format!("Version {c}") } else { "Version".into() };
            } else if *c > 1 {
                *s = format!("{s}, number {c}");
            }
        }
        out
    }

    // ---- lists

    /// How many titles there are, versions counted as one.
    pub fn len(&self) -> usize {
        self.all.len()
    }
    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }
    pub fn count(&self, kind: Kind) -> usize {
        self.kinds[kind as usize].len()
    }
    pub fn categories(&self) -> &[Category] {
        &self.cats
    }
    /// The language of each channel that is not for adults only.
    pub(crate) fn live_languages(&self) -> impl Iterator<Item = u8> {
        self.kinds[0].iter().map(|&i| self.entry(i)).filter(|e| !e.adult).map(|e| e.language)
    }

    /// Titles in some order, a page at a time; and how many there are in all.
    pub fn list_titles(&self, f: &Filter, from: usize, most: usize) -> (Vec<Title>, usize) {
        let l = self.filtered(f);
        (l.iter().skip(from).take(most).map(|&i| self.title(i)).collect(), l.len())
    }

    pub(crate) fn filtered(&self, f: &Filter) -> Vec<u32> {
        let node = |i: u32| &self.nodes[i as usize];
        let mut l: Vec<u32> = self.kinds[f.kind as usize]
            .iter()
            .copied()
            .filter(|&i| {
                f.genre.is_none_or(|g| node(i).genres >> g & 1 == 1)
                    && f.category.is_none_or(|c| self.chain(i).any(|v| node(v).cat == c as i32))
                    && f.language.is_none_or(|x| self.chain(i).any(|v| self.entry(v).language == x))
                    && f.app.is_none_or(|a| self.apps_of(i) >> a & 1 == 1)
            })
            .collect();
        match f.order {
            Order::Service => {}
            Order::Name => l.sort_by_cached_key(|&i| natural(self.name(i))),
            Order::Rating => l.sort_by(|&a, &b| node(b).rating.total_cmp(&node(a).rating)),
            Order::Year => l.sort_by_key(|&i| Reverse(node(i).year)),
            Order::Newest => l.sort_by_key(|&i| Reverse(node(i).added)),
            Order::Known => self.by_known(&mut l),
        }
        l
    }

    fn by_known(&self, l: &mut [u32]) {
        let node = |i: u32| &self.nodes[i as usize];
        // The bits of a number, turned so that they sort as it does.
        let bits = |f: f32| (f.to_bits() as i32) ^ ((f.to_bits() as i32 >> 31) as u32 >> 1) as i32;
        l.sort_by_cached_key(|&i| (Reverse(self.chain(i).count()), Reverse(bits(node(i).rating))));
    }

    /// The streaming services a title is on, one bit for each of [`crate::streaming_apps`]: by the categories of all its versions, and by marks in their names.
    pub fn apps_of(&self, number: u32) -> u64 {
        let cats = self.cat_apps.get_or_init(|| self.cats.iter().map(|c| apps::streaming_app(&c.name)).collect());
        let mut m = 0;
        for v in self.chain(number) {
            if let Some(Some(a)) = cats.get(self.nodes[v as usize].cat as usize) {
                m |= 1 << a;
            }
            if let Some(a) = self.list(v).word(self.entry(v).tag).and_then(tag_app) {
                m |= 1 << a;
            }
        }
        m
    }

    /// The streaming services with at least five movies or shows, the best known first.
    pub fn app_shelves(&self, kind: Kind) -> Vec<AppShelf> {
        let mut l: Vec<u32> = self.kinds[kind as usize].iter().copied().filter(|&i| !self.entry(i).adult).collect();
        self.by_known(&mut l);
        let on: Vec<u64> = l.iter().map(|&i| self.apps_of(i)).collect();
        let mut out: Vec<AppShelf> = (0..crate::streaming_apps().len())
            .filter_map(|a| {
                let count = on.iter().filter(|&&m| m >> a & 1 == 1).count() as u32;
                let top = || l.iter().zip(&on).take(3000).filter(|x| x.1 >> a & 1 == 1).take(3).map(|x| *x.0).collect();
                (count >= 5).then(|| AppShelf { app: a as u8, name: apps::name(a).into(), count, top: top() })
            })
            .collect();
        out.sort_by_key(|x| if (x.app as usize) < apps::KNOWN { (0, x.app as u32) } else { (1, u32::MAX - x.count) });
        out
    }

    /// The smaller groups among the channels of one genre, largest first; empty when they would not help.
    pub fn channel_groups(&self, genre: u8) -> Vec<ChannelGroup> {
        let l: Vec<u32> = self.kinds[0].iter().copied().filter(|&i| !self.entry(i).adult && self.nodes[i as usize].genres >> genre & 1 == 1).collect();
        let names: Vec<(&str, Option<usize>)> = l.iter().map(|&i| (self.name(i), usize::try_from(self.nodes[i as usize].cat).ok())).collect();
        groups::split(&names, &self.cats).into_iter().map(|(name, at)| ChannelGroup { name, channels: at.into_iter().map(|k| l[k]).collect() }).collect()
    }

    /// Memory in bytes, without the lists, which may be shared.
    pub fn memory(&self) -> usize {
        self.nodes.capacity() * size_of::<Node>()
            + self.all.capacity() * 4
            + self.hashes.capacity() * 8
            + self.called.capacity() * 16
            + self.keys.capacity() * 4
            + self.kinds.iter().map(|k| k.capacity() * 4).sum::<usize>()
            + self.index.get().map_or(0, |i| i.memory())
    }
}

/// The service a mark in a name stands for; there are only a few different marks.
fn tag_app(tag: &str) -> Option<u8> {
    static SEEN: std::sync::Mutex<Option<HashMap<String, Option<u8>>>> = std::sync::Mutex::new(None);
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    let seen = seen.get_or_insert_default();
    if let Some(a) = seen.get(tag) {
        return *a;
    }
    let a = apps::streaming_app(tag);
    if seen.len() < 5000 {
        seen.insert(tag.into(), a);
    }
    a
}

/// What to sort a name by, as the TV app's `Catalog.natural` does: signs before the first letter or digit don't count, numbers are numbers,
/// capitals are small letters, and names that are still the same go by their plain characters.
pub(crate) fn natural(name: &str) -> (Vec<u16>, Utf16<'_>) {
    let mut key = Vec::with_capacity(name.len());
    let start = name.find(crate::java::is_letter_or_digit).unwrap_or(name.len());
    let mut rest = &name[start..];
    while let Some(c) = rest.chars().next() {
        if c.is_ascii_digit() {
            // A number sorts among other characters as a digit does, then by how long it is, then by its digits.
            let end = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
            let digits = rest[..end].trim_start_matches('0');
            key.extend([u16::from(b'0'), digits.len().min(0xffff) as u16]);
            key.extend(digits.bytes().map(u16::from));
            rest = &rest[end..];
        } else {
            key.extend(crate::java::small(c).encode_utf16(&mut [0; 2]).iter());
            rest = &rest[c.len_utf8()..];
        }
    }
    (key, Utf16(name))
}

/// Text in the order of Java's `compareTo`.
#[derive(PartialEq, Eq)]
pub(crate) struct Utf16<'a>(&'a str);
impl Ord for Utf16<'_> {
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        self.0.encode_utf16().cmp(o.0.encode_utf16())
    }
}
impl PartialOrd for Utf16<'_> {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}

/// Work on many titles, shared by a few threads; the pieces come back in order.
pub(crate) fn in_pieces<T: Send>(n: usize, work: impl Fn(std::ops::Range<usize>) -> T + Sync) -> Vec<T> {
    let threads = if n < 4000 { 1 } else { std::thread::available_parallelism().map_or(2, |x| x.get()).clamp(1, 6) };
    let size = n.div_ceil(threads).max(1);
    if threads == 1 {
        return vec![work(0..n)];
    }
    std::thread::scope(|s| {
        let l: Vec<_> = (0..threads).map(|i| (i * size).min(n)..((i + 1) * size).min(n)).map(|r| s.spawn(|| work(r))).collect();
        l.into_iter().map(|h| h.join().unwrap_or_else(|e| std::panic::resume_unwind(e))).collect()
    })
}

rx! {
    SUBTITLE = new(r"^(.{4,}?)(?:\s[-–—]|\s?:)\s(.+)$", false);
    ENGLISH = new(r"(?<!\p{L})(?:the|of|and|with|without|part|chapter|vol)(?!\p{L})|^\P{L}+$", true);
}

#[cfg(test)]
mod tests {
    use super::natural;

    #[test]
    fn numbers_as_numbers() {
        // Each one comes before the next.
        for l in [
            &["Sport", "Sport 1", "Sport 2", "Sport 11"][..],
            &["Sport 2 FHD", "sport 02 HD", "Sport 2 HD+"],
            &["Boxing", "|UK| Arena"],
            &["Arena", "|UK| Boxing"],
            &["", "***", "007", "7", "Seven"],
            &["Canal", "canal", "CANAL +"],
            &["S 99999999999999999998", "S 99999999999999999999", "S 100000000000000000000"],
            &["Sport 1", "Sport a", "Sport é"],
            &["STRASSE", "Straße"],
        ] {
            for w in l.windows(2) {
                assert!(natural(w[0]) < natural(w[1]), "{:?} before {:?}", w[0], w[1]);
            }
        }
        assert!(natural("Sport 2") == natural("Sport 2"));
    }
}
