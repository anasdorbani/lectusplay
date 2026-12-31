//! `/Items`: what an app looks for, in which order, and one page of it.

use super::ask::{self, Q, when};
use super::item::{Teller, is_folder, kind, media, ticks};
use super::music::artists;
use super::places::Places;
use super::shelf::{Index, fold, named};
use super::who::{May, folders};
use super::{No, Reply};
use lectusplay_library::know::Sort;
use lectusplay_library::{Item, Named};
use serde_json::{Value, json};
use std::cmp::Ordering;
use std::collections::HashSet;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

/// At most so many in one answer that did not say how many.
const PAGE: usize = 20_000;

/// The answer for a list, of which only this page is told.
pub fn page(t: &Teller, q: &Q, l: &[u32]) -> Reply {
    let (from, most) = (q.size("startindex").unwrap_or(0), q.size("limit").unwrap_or(PAGE).min(PAGE));
    let items: Vec<Value> = l.iter().skip(from).take(most).map(|i| t.tell(t.x.at(*i))).collect();
    Reply::Json(json!({"Items": items, "TotalRecordCount": l.len(), "StartIndex": from}))
}

/// What an item must be to be told.
struct Filter {
    kinds: Vec<String>,
    not: Vec<String>,
    media: Vec<String>,
    folder: Option<bool>,
    genres: HashSet<String>,
    studios: HashSet<String>,
    ages: Vec<String>,
    tags: Vec<String>,
    years: Vec<i32>,
    people: Option<HashSet<u32>>,
    /// Artists that play in it, that the album is by, that only play along, and that do not.
    artists: Vec<String>,
    whole: Vec<String>,
    along: Vec<String>,
    never: Vec<String>,
    albums: Vec<String>,
    /// The same by their names.
    named: Vec<String>,
    titled: Vec<String>,
    words: String,
    starts: String,
    from: String,
    before: String,
    rating: f64,
    changed: i64,
    begun: bool,
    done: Option<bool>,
    loved: Option<bool>,
    /// Only from folders of these kinds: their numbers.
    shelves: Option<Vec<String>>,
    /// Nothing at all fits.
    none: bool,
}
impl Filter {
    fn of(q: &Q, x: &Index) -> Filter {
        let numbers = |names: &str, ids: &str, what: &str| -> HashSet<String> { q.names(names).iter().map(|n| named(what, n)).chain(q.small(ids).iter().map(|i| ask::id(i))).collect() };
        let mut people: Vec<String> = q.list("personids").iter().map(|i| ask::id(i)).collect();
        people.extend(q.get("person").map(|n| named("person", n)));
        let ids = |k| q.list(k).iter().map(|i| ask::id(i)).collect::<Vec<String>>();
        let small = |k| q.names(k).iter().map(|n| fold(n)).collect::<Vec<String>>();
        let text = |k| fold(q.get(k).unwrap_or(""));
        let marks = q.small("filters");
        let is = |l: &[&str]| marks.iter().any(|m| l.contains(&m.as_str()));
        Filter {
            kinds: q.small("includeitemtypes"),
            not: q.small("excludeitemtypes"),
            media: q.small("mediatypes"),
            folder: match q.small("filters").iter().find(|f| f.starts_with("isfolder") || f.starts_with("isnotfolder")).map(|f| f.as_str()) {
                Some("isfolder") => Some(true),
                Some(_) => Some(false),
                None => None,
            },
            genres: numbers("genres", "genreids", "genre"),
            studios: numbers("studios", "studioids", "studio"),
            ages: q.names("officialratings").iter().map(|a| a.to_lowercase()).collect(),
            tags: q.names("tags").iter().map(|a| a.to_lowercase()).collect(),
            years: q.list("years").iter().filter_map(|y| y.parse().ok()).collect(),
            people: (!people.is_empty()).then(|| people.iter().filter_map(|p| x.people().get(p)).flat_map(|p| p.items.iter().copied()).collect()),
            artists: ids("artistids"),
            whole: ids("albumartistids"),
            along: ids("contributingartistids"),
            never: ids("excludeartistids"),
            albums: ids("albumids"),
            named: small("artists"),
            titled: small("albums"),
            words: text("searchterm"),
            starts: text("namestartswith"),
            from: text("namestartswithorgreater"),
            before: text("namelessthan"),
            rating: q.float("mincommunityrating").unwrap_or(0.),
            changed: q.get("mindatelastsaved").and_then(when).unwrap_or(0) / 1000,
            begun: is(&["isresumable"]),
            done: if is(&["isplayed"]) { Some(true) } else { q.yes("isplayed").or(is(&["isunplayed"]).then_some(false)) },
            loved: if is(&["isfavorite", "likes", "isfavoriteorlikes"]) { Some(true) } else { q.yes("isfavorite") },
            shelves: q.get("lectuskind").map(|_| {
                let l = q.small("lectuskind");
                x.shelf.folders.iter().filter(|f| json!(f.kind).as_str().is_some_and(|k| l.iter().any(|l| l == k))).map(|f| f.id.clone()).collect()
            }),
            // The library only has what is there.
            none: q.yes("ismissing") == Some(true) || q.yes("isunaired") == Some(true),
        }
    }
    fn fits(&self, x: &Index, p: &Places, n: u32, i: &Item) -> bool {
        let (k, f) = (kind(i), &i.facts);
        let own = super::podcasts::kind(i).unwrap_or(k);
        let has = |l: &[String]| l.iter().any(|t| t.eq_ignore_ascii_case(k) || t.eq_ignore_ascii_case(own));
        let any = |set: &HashSet<String>, what: &str, l: &[String]| set.is_empty() || l.iter().any(|g| set.contains(&named(what, g)));
        // What belongs to another title only comes with that.
        if i.sort == Sort::Extra || !self.kinds.is_empty() && !has(&self.kinds) || has(&self.not) {
            return false;
        }
        if !self.media.is_empty() && !self.media.iter().any(|m| m.eq_ignore_ascii_case(media(i))) || self.folder.is_some_and(|f| f != is_folder(i)) {
            return false;
        }
        if self.shelves.as_ref().is_some_and(|l| !folders(x, i).iter().any(|f| l.iter().any(|l| l == f))) {
            return false;
        }
        if self.people.as_ref().is_some_and(|p| !p.contains(&n)) || !self.years.is_empty() && !f.year.is_some_and(|y| self.years.contains(&y)) {
            return false;
        }
        if self.rating > 0. && f.rating.is_none_or(|r| (r as f64) < self.rating) || self.changed > 0 && i.added < self.changed {
            return false;
        }
        if self.begun && !p.begun(i) || self.loved.is_some_and(|l| l != p.loved.contains_key(&i.id)) || self.done.is_some_and(|d| d != p.done(x, i)) {
            return false;
        }
        let one = |l: &[String], v: &str| l.is_empty() || l.iter().any(|a| *a == v.to_lowercase());
        if !one(&self.ages, f.age.as_deref().unwrap_or("")) || !self.tags.is_empty() && !f.tags.iter().any(|t| self.tags.contains(&t.to_lowercase())) {
            return false;
        }
        if !any(&self.genres, "genre", &f.genres) || !any(&self.studios, "studio", &f.studios) {
            return false;
        }
        if !self.by(i) {
            return false;
        }
        if self.words.is_empty() && self.starts.is_empty() && self.from.is_empty() && self.before.is_empty() {
            return true;
        }
        // An app that jumps to a letter means the one it is in order by.
        let (all, w) = (x.words(n), x.sorted(n));
        self.words.split_whitespace().all(|t| all.contains(t)) && w.starts_with(&self.starts) && w >= self.from.as_str() && (self.before.is_empty() || w < self.before.as_str())
    }
}

impl Filter {
    /// Whether it is by those that were named.
    fn by(&self, i: &Item) -> bool {
        if [&self.artists, &self.whole, &self.along, &self.never, &self.albums, &self.named, &self.titled].iter().all(|l| l.is_empty()) {
            return true;
        }
        let (all, album) = artists(i);
        let has = |l: &[Named], ids: &[String]| l.iter().any(|a| ids.contains(&a.id));
        let any = |ids: &[String]| has(all, ids) || has(album, ids);
        let name = |l: &[Named]| l.iter().any(|a| self.named.contains(&fold(&a.name)));
        (self.artists.is_empty() || any(&self.artists))
            && (self.whole.is_empty() || has(album, &self.whole))
            && (self.along.is_empty() || has(all, &self.along) && !has(album, &self.along))
            && !any(&self.never)
            && (self.albums.is_empty() || self.albums.contains(&i.parent))
            && (self.named.is_empty() || name(all) || name(album))
            && (self.titled.is_empty() || i.more.as_ref().is_some_and(|m| self.titled.contains(&fold(&m.album))))
    }
}

/// Everything that fits, in its order.
pub fn found(q: &Q, x: &Index, may: &May, places: &Places) -> Result<Vec<u32>, No> {
    let f = Filter::of(q, x);
    if f.none {
        return Ok(vec![]);
    }
    let ids = q.list("ids");
    let deep = q.yes("recursive").unwrap_or(false);
    let sorted = by(q);
    // From where: some that were named, what is in something, or everything.
    let some: Option<Vec<u32>> = if !ids.is_empty() {
        Some(ids.iter().take(PAGE).filter_map(|i| x.place(&ask::id(i))).collect())
    } else {
        match q.get("parentid").map(ask::id) {
            // A folder that is not for them is not there at all.
            Some(p) if folder_of(x, &p).is_none_or(|f| !may.folder(&f)) => {
                let n = x.place(&p).ok_or((404, "item"))?;
                if !may.sees(x, x.at(n)) {
                    return Err((404, "item").into());
                }
                Some(inside(x, x.at(n), deep))
            }
            _ => None,
        }
    };
    let folder = q.get("parentid").and_then(|p| folder_of(x, &ask::id(p)));
    // Named ones are given whatever they are, also the extras of a title.
    let all = !ids.is_empty();
    let top = |i: &Item| deep || !f.kinds.is_empty() || !f.words.is_empty() || i.parent.is_empty();
    let fits = |n: &u32| {
        let i = x.at(*n);
        (all || folder.as_ref().is_none_or(|f| folders(x, i).contains(&f.as_str())) && (some.is_some() || top(i)) && f.fits(x, places, *n, i)) && may.sees(x, i)
    };
    let mut l: Vec<u32> = match &some {
        Some(l) => l.iter().copied().filter(fits).collect(),
        None if sorted.is_empty() => (0..x.shelf.items.len() as u32).filter(fits).collect(),
        // What depends on the person is put in order afterwards, as there would be too many orders to keep.
        None if sorted.iter().any(|b| matches!(b.0, By::Played | By::Done | By::Plays | By::Loved)) => (0..x.shelf.items.len() as u32).filter(fits).collect(),
        None => order(x, &sorted).iter().copied().filter(fits).collect(),
    };
    if !sorted.is_empty() && (some.is_some() || sorted.iter().any(|b| matches!(b.0, By::Played | By::Done | By::Plays | By::Loved))) {
        sort(x, places, &sorted, &mut l);
    }
    if !f.words.is_empty() && sorted.is_empty() {
        // Names that begin with it, then words that do, then the rest.
        l.sort_by_cached_key(|n| {
            let w = x.words(*n);
            if w.starts_with(&f.words) { 0 } else { 1 + !w.contains(&format!(" {}", f.words)) as u8 }
        });
    }
    Ok(l)
}

/// The folder of the library that is meant by the number of a view, or by its own.
pub fn folder_of(x: &Index, id: &str) -> Option<String> {
    x.shelf.folders.iter().find(|f| f.id == id || named("folder", &f.id) == id).map(|f| f.id.clone())
}

/// Folders of photos lie in each other, but not deeper than this.
const DEEP: u8 = 16;

/// What is in an item; `deep` also what is in that.
pub fn inside(x: &Index, i: &Item, deep: bool) -> Vec<u32> {
    inside_of(x, i, if deep { DEEP } else { 0 })
}
fn inside_of(x: &Index, i: &Item, deep: u8) -> Vec<u32> {
    if i.sort == Sort::Collection {
        return i.members.iter().filter_map(|m| x.place(m)).collect();
    }
    let mut l = vec![];
    if i.sort == Sort::Artist {
        // Their albums, and songs of theirs elsewhere.
        for n in i.members.iter().filter_map(|m| x.place(m)).filter(|n| matches!(x.at(*n).sort, Sort::Album | Sort::Song)) {
            l.push(n);
            if deep > 0 {
                l.extend(inside_of(x, x.at(n), deep - 1));
            }
        }
        return l;
    }
    for n in x.shelf.inside.get(&i.id).into_iter().flatten().map(|n| *n as u32).filter(|n| (*n as usize) < x.shelf.items.len()) {
        l.push(n);
        if deep > 0 && is_folder(x.at(n)) && x.at(n).id != i.id && (x.at(n).sort != i.sort || i.sort == Sort::PhotoAlbum) {
            l.extend(inside_of(x, x.at(n), deep - 1));
        }
    }
    l
}

// ---- orders

#[derive(Clone, Copy, PartialEq)]
enum By {
    Name,
    Added,
    Date,
    Year,
    Rating,
    Long,
    Age,
    Show,
    Season,
    Number,
    Folder,
    Album,
    Artist,
    Random,
    Played,
    Done,
    Plays,
    Loved,
}

/// What it is sorted by, and which of them backwards. Empty is the order of the shelf, or the one of the seasons and episodes in something.
fn by(q: &Q) -> Vec<(By, bool)> {
    let down: Vec<bool> = q.small("sortorder").iter().map(|o| o.starts_with("desc")).collect();
    let l = q.small("sortby");
    let mut out: Vec<(By, bool)> = vec![];
    for (n, k) in l.iter().enumerate() {
        let down = down.get(n).or(down.last()).copied().unwrap_or(false);
        let k: &[By] = match k.as_str() {
            "sortname" | "name" => &[By::Name],
            "datecreated" | "datelastcontentadded" => &[By::Added],
            "premieredate" | "startdate" | "airtime" => &[By::Date],
            "productionyear" => &[By::Year],
            "communityrating" | "criticrating" => &[By::Rating],
            "runtime" => &[By::Long],
            "officialrating" => &[By::Age],
            "seriessortname" => &[By::Show],
            "airedepisodeorder" => &[By::Season, By::Number],
            "parentindexnumber" => &[By::Season],
            "indexnumber" => &[By::Number],
            "album" => &[By::Album],
            "albumartist" | "artist" => &[By::Artist],
            "isfolder" => &[By::Folder],
            "random" => &[By::Random],
            "dateplayed" | "seriesdateplayed" => &[By::Played],
            "playcount" => &[By::Plays],
            "isplayed" => &[By::Done],
            "isunplayed" => &[By::Done],
            "isfavoriteorliked" => &[By::Loved],
            _ => &[],
        };
        for k in k.iter().filter(|k| !out.iter().any(|o| o.0 == **k)).copied().collect::<Vec<_>>() {
            out.push((k, down));
        }
    }
    // Everything else to sort by cannot change what the name says.
    if let Some(n) = out.iter().position(|o| o.0 == By::Name) {
        out.truncate(n + 1);
    }
    if out == [(By::Name, false)] { vec![] } else { out }
}

fn value(x: &Index, p: &Places, by: By, n: u32) -> f64 {
    let i = x.at(n);
    let f = &i.facts;
    match by {
        By::Name => n as f64,
        By::Added => i.added as f64,
        By::Date if i.sort == Sort::Photo => {
            let taken = i.more.as_ref().and_then(|m| m.photo.as_ref()).and_then(|p| when(&p.taken));
            taken.or_else(|| f.date.as_deref().and_then(when)).unwrap_or(0) as f64
        }
        By::Date => f.date.as_deref().and_then(when).or_else(|| when(&format!("{:04}-01-01", f.year?))).unwrap_or(0) as f64,
        By::Year => f.year.unwrap_or(0) as f64,
        By::Rating => f.rating.filter(|r| r.is_finite()).unwrap_or(-1.) as f64,
        By::Long => ticks(i) as f64,
        By::Age => x.age(i).map_or(-1., f64::from),
        By::Show => x.show(i).and_then(|s| x.place(&s.id)).unwrap_or(n) as f64,
        // Specials come last.
        By::Season => f.season.map_or(0., |s| if s == 0 { 1e6 } else { s as f64 }),
        By::Number => f.number.or(f.season.filter(|_| i.sort == Sort::Season)).unwrap_or(0) as f64,
        By::Album => x.place(&i.parent).filter(|_| i.sort == Sort::Song).unwrap_or(n) as f64,
        By::Artist => {
            let (all, album) = artists(i);
            album.first().or(all.first()).and_then(|a| x.place(&a.id)).unwrap_or(n) as f64
        }
        By::Folder => !is_folder(i) as u8 as f64,
        By::Played => p.last(x, i) as f64,
        By::Done => p.done(x, i) as u8 as f64,
        By::Plays => p.plays(x, i) as f64,
        By::Loved => p.loved.contains_key(&i.id) as u8 as f64,
        By::Random => {
            // The same for an hour, or the second page would have what was on the first.
            let mut h = std::hash::DefaultHasher::new();
            (&i.id, crate::keep::now() / 3_600_000).hash(&mut h);
            (h.finish() >> 12) as f64
        }
    }
}
fn sort(x: &Index, p: &Places, by: &[(By, bool)], l: &mut Vec<u32>) {
    let mut keyed: Vec<(Vec<f64>, u32)> = l.iter().map(|n| (by.iter().map(|(b, down)| if *down { -value(x, p, *b, *n) } else { value(x, p, *b, *n) }).collect(), *n)).collect();
    keyed.sort_by(|a, b| a.0.iter().zip(&b.0).map(|(a, b)| a.total_cmp(b)).find(|o| *o != Ordering::Equal).unwrap_or(a.1.cmp(&b.1)));
    *l = keyed.into_iter().map(|k| k.1).collect();
}
fn order(x: &Index, by: &[(By, bool)]) -> Arc<Vec<u32>> {
    let hour = if by.iter().any(|b| b.0 == By::Random) { crate::keep::now() / 3_600_000 } else { 0 };
    let name = by.iter().map(|(b, down)| format!("{}{} ", *b as u8, *down as u8)).collect::<String>() + &hour.to_string();
    x.order(&name, || {
        let mut l = (0..x.shelf.items.len() as u32).collect();
        sort(x, &Places::default(), by, &mut l);
        l
    })
}
