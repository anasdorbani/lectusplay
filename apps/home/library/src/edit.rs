//! What a person changes: names and stories, which title it is, pictures, what belongs together.

use crate::build::{marks, show_key};
use crate::hand::{Of, Said, Set};
use crate::{Done, Item, Layer, Library, Mark, lock, now, work};
use lectusplay_know::{Facts, Found, Look, Picture, Sort};
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::Arc;

pub const NOT_THERE: &str = "This is not in the library any more.";
/// What can be changed by hand; pictures have calls of their own.
const FIELDS: [&str; 21] = [
    "name",
    "original",
    "sort",
    "tagline",
    "about",
    "year",
    "date",
    "ended",
    "minutes",
    "rating",
    "votes",
    "age",
    "genres",
    "studios",
    "countries",
    "tags",
    "people",
    "ids",
    "collection",
    "trailers",
    "season",
];
const LARGEST: usize = 256 << 10;

impl Library {
    pub(crate) fn item(&self, id: &str) -> Result<Arc<Item>, String> {
        // By any of its numbers, and as it is now and not as it was at the last shelf.
        let s = self.shelf();
        let i = s.find(id).ok_or(NOT_THERE)?;
        lock(&self.known).items.get(&i.id).map(|k| k.item.clone()).ok_or(NOT_THERE.into())
    }
    fn of(&self, i: &Item) -> Of {
        let files = match i.sort {
            Sort::Show | Sort::Season | Sort::Album | Sort::PhotoAlbum => {
                let k = lock(&self.known);
                let mut l: Vec<String> =
                    k.items.values().filter(|x| x.item.show == i.id && x.item.sort == Sort::Episode || x.item.parent == i.id).flat_map(|x| &x.item.files).map(|f| f.id.clone()).collect();
                l.sort();
                l.truncate(20);
                l
            }
            _ => i.files.iter().map(|f| f.id.clone()).collect(),
        };
        Of { id: i.id.clone(), sort: i.sort, files }
    }
    /// Puts the layer of a person in place, on the disk first.
    fn say_facts(&self, i: &Item, f: Facts) -> Done {
        let of = self.of(i);
        let mut k = lock(&self.known);
        k.hand.say(Said::Facts(of, Box::new(f.clone())))?;
        let place = (f.season, f.number) != (i.layers.hand.season, i.layers.hand.number);
        let ids = f.ids != i.layers.hand.ids;
        k.change(&i.id, |k, i| {
            i.layers.hand = f.into();
            if ids {
                k.asked = 0;
            }
        });
        if place {
            k.build(now());
        }
        Ok(())
    }
    /// Shown and written at once: somebody waits for it.
    pub(crate) fn done(&self) -> Done {
        self.publish();
        self.save();
        self.news();
        Ok(())
    }

    // ---- names, stories and the like

    /// The layer of a person. Null takes a field back; `edition: {<file>: ""}` names editions.
    pub fn hand(&self, id: &str, change: Value) -> Done {
        let i = self.item(id)?;
        let Value::Object(change) = change else { return Err("There is nothing to change.".into()) };
        let mut v = serde_json::to_value(&i.layers.hand).map_err(|e| e.to_string())?;
        let Some(o) = v.as_object_mut() else { return Err(NOT_THERE.into()) };
        let mut editions: Vec<(String, Option<String>)> = vec![];
        for (k, x) in change {
            match k.as_str() {
                "edition" => {
                    let Value::Object(l) = x else { return Err("Say for each file which edition it is.".into()) };
                    for (file, name) in l {
                        let short = file.replace('-', "").to_lowercase();
                        let f = i.files.iter().find(|f| short.len() >= 16 && f.id.starts_with(&short)).ok_or("This file does not belong to it.")?;
                        let name = match name {
                            Value::Null => None,
                            Value::String(s) if s.len() < 200 => Some(s.trim().to_string()),
                            _ => return Err("An edition is a short text.".into()),
                        };
                        editions.push((f.id.clone(), name));
                    }
                }
                "number" | "last" if i.sort == Sort::Episode => put(o, &k, x),
                "season" if i.sort != Sort::Episode => return Err("Only an episode can go to another season.".into()),
                k if FIELDS.contains(&k) => put(o, k, x),
                k => return Err(format!("\"{k}\" cannot be changed.")),
            }
        }
        let mut f: Facts = serde_json::from_value(v).map_err(|_| "Something has a value it cannot have.".to_string())?;
        if f.name.as_ref().is_some_and(|n| n.trim().is_empty()) {
            f.name = None;
        }
        let day = |d: &Option<String>| d.as_ref().is_none_or(|d| d.len() == 10 && d.bytes().enumerate().all(|(i, b)| if i == 4 || i == 7 { b == b'-' } else { b.is_ascii_digit() }));
        if !day(&f.date) || !day(&f.ended) {
            return Err("A day is written like 1927-01-10.".into());
        }
        if f.year.is_some_and(|y| !(1..3000).contains(&y)) || f.rating.is_some_and(|r| !(0.0..=10.0).contains(&r)) || f.season.is_some_and(|s| s < 0) || f.number.is_some_and(|n| n < 0) {
            return Err("Something has a value it cannot have.".into());
        }
        // A picture of a person only from outside or as it was: a way to a file of this computer is not taken from anybody.
        for p in &mut f.people {
            if !p.picture.is_empty() && !p.picture.starts_with("https://") && !i.facts.people.iter().any(|x| x.picture == p.picture) {
                p.picture.clear();
            }
        }
        if serde_json::to_vec(&f).map_or(0, |b| b.len()) > LARGEST {
            return Err("This is too long.".into());
        }
        if f != *i.layers.hand {
            self.say_facts(&i, f)?;
        }
        if !editions.is_empty() {
            let mut k = lock(&self.known);
            for (file, name) in editions {
                k.hand.say(Said::Edition(file, name))?;
            }
            k.build(now());
        }
        self.done()
    }

    // ---- which title it is

    pub fn look_for(&self, id: &str, q: &str, year: i32) -> Result<Vec<Found>, String> {
        let i = self.item(id)?;
        if !matches!(i.sort, Sort::Movie | Sort::Show) {
            return Err("Only films and shows can be looked up.".into());
        }
        if !self.settings().outside {
            return Err("Asking outside is switched off.".into());
        }
        let q = if q.trim().is_empty() { i.name() } else { q.trim() };
        self.know.search(i.sort, q, year)
    }

    /// `from` "none": none of them, and never asked again; "": look anew.
    pub fn matched(&self, id: &str, from: &str, key: &str) -> Done {
        let i = self.item(id)?;
        if !matches!(i.sort, Sort::Movie | Sort::Show) {
            return Err("Only films and shows can be looked up.".into());
        }
        // Asked first: a number nobody knows is not kept.
        let facts = match from {
            "" | "none" => None,
            _ if !self.settings().outside => return Err("Asking outside is switched off.".into()),
            _ => Some(work::small(self.know.first(i.sort, from, key)?)),
        };
        let of = self.of(&i);
        let mut k = lock(&self.known);
        k.hand.say(Said::Match(of, from.into(), key.into()))?;
        let (from, key) = (from.to_string(), key.to_string());
        k.change(&i.id, |k, i| {
            i.sure = match from.as_str() {
                "none" => -1.0,
                "" => 0.0,
                _ => 1.0,
            };
            k.asked = if from.is_empty() { 0 } else { now() };
            // The rest of it follows in the background.
            k.level = if facts.is_some() { self.know.level(i.sort, &from, &key) } else { 0 };
            k.source = if facts.is_some() { (from.clone(), key.clone()) } else { Default::default() };
            // An NFO of another title does not count any more; with a new look it is read again.
            if from.is_empty() {
                k.nfo = k.nfo.min(1);
                i.layers.nfo = Facts { pictures: std::mem::take(&mut i.layers.nfo.pictures), ..Facts::default() }.into();
            } else if facts.is_some() && i.layers.nfo.ids.get(&from).is_some_and(|x| *x != key) {
                i.layers.nfo = Layer::from(Facts { pictures: std::mem::take(&mut i.layers.nfo.pictures), ..Facts::default() });
            }
            i.layers.outside = facts.unwrap_or_default().into();
        });
        if i.sort == Sort::Show {
            // Seasons and episodes follow in the background.
            let l: Vec<String> = k.items.values().filter(|x| x.item.show == i.id).map(|x| x.item.id.clone()).collect();
            for e in l {
                k.change(&e, |k, i| {
                    (k.asked, i.sure) = (0, 0.0);
                    i.layers.outside = Layer::default();
                });
            }
        }
        if from.is_empty() {
            k.build(now());
        }
        drop(k);
        self.done()
    }

    // ---- pictures

    /// What there is to choose from: the one in use first, then those beside the files, then those from outside.
    pub fn pictures(&self, id: &str, look: Look) -> Result<Vec<Picture>, String> {
        let i = self.item(id)?;
        let mut l: Vec<Picture> = i.facts.pictures.iter().filter(|p| p.look == look).cloned().collect();
        if self.settings().outside {
            l.extend(self.more_pictures(&i).into_iter().filter(|p| p.look == look));
        }
        if i.sort == Sort::Collection {
            let k = lock(&self.known);
            l.extend(i.members.iter().filter_map(|m| k.items.get(m)).filter_map(|x| x.item.facts.pictures.iter().find(|p| p.look == look).cloned()));
        }
        let mut had: Vec<String> = vec![];
        l.retain(|p| {
            let new = !had.contains(&p.at);
            if new {
                had.push(p.at.clone());
            }
            new
        });
        l.truncate(200);
        Ok(l)
    }
    /// All that is known outside; the library itself keeps only a few of them.
    fn more_pictures(&self, i: &Item) -> Vec<Picture> {
        let source = |id: &str| lock(&self.known).items.get(id).map(|k| k.source.clone()).filter(|s| !s.0.is_empty());
        let n = i.layers.name.season.unwrap_or(0);
        let f = match i.sort {
            Sort::Movie | Sort::Show => source(&i.id).and_then(|(from, key)| self.know.facts(i.sort, &from, &key).or_else(|_| self.know.first(i.sort, &from, &key)).ok()),
            Sort::Season => source(&i.parent).and_then(|(from, key)| self.know.season(&from, &key, n).ok()).map(|s| s.0),
            Sort::Episode => source(&i.show).and_then(|(from, key)| self.know.season(&from, &key, n).ok()).and_then(|s| s.1.into_iter().find(|e| e.number == i.layers.name.number)),
            Sort::Collection => source(&i.id).and_then(|(_, key)| self.know.collection(&key).ok()),
            _ => None,
        };
        f.map(|f| f.pictures).unwrap_or_default()
    }
    /// One of those `pictures` gave; "" goes back to what is chosen by itself.
    pub fn choose_picture(&self, id: &str, look: Look, at: &str) -> Done {
        let i = self.item(id)?;
        let p = if at.is_empty() { None } else { Some(self.pictures(id, look)?.into_iter().find(|p| p.at == at).ok_or("This is none of the pictures there are.")?) };
        self.say_picture(&i, look, p)
    }
    pub fn bring_picture(&self, id: &str, look: Look, bytes: &[u8]) -> Done {
        let i = self.item(id)?;
        let at = self.images.bring(bytes)?;
        let (wide, high, _) = crate::pictures::look_at(bytes).unwrap_or_default();
        self.say_picture(&i, look, Some(Picture { look, at, wide, high, ..Picture::default() }))
    }
    fn say_picture(&self, i: &Item, look: Look, p: Option<Picture>) -> Done {
        let mut f = (*i.layers.hand).clone();
        f.pictures.retain(|x| x.look != look);
        f.pictures.extend(p);
        self.say_facts(i, f)?;
        self.done()
    }

    // ---- what belongs together

    /// Several entries are one film, or one show. The first one stays.
    pub fn join(&self, ids: &[String]) -> Done {
        let mut l: Vec<Arc<Item>> = vec![];
        for id in ids {
            let i = self.item(id)?;
            if !l.iter().any(|x| x.id == i.id) {
                l.push(i);
            }
        }
        let Some(first) = l.first().filter(|_| l.len() > 1) else { return Err("Choose at least two.".into()) };
        if l.iter().any(|i| i.sort != first.sort) || !matches!(first.sort, Sort::Movie | Sort::Show) {
            return Err("Only films can be joined with films, and shows with shows.".into());
        }
        let mut k = lock(&self.known);
        if first.sort == Sort::Show {
            let keys: Vec<String> = l.iter().map(|i| show_key(i.layers.name.name.as_deref().unwrap_or(""), i.layers.name.year.unwrap_or(0))).collect();
            let all = one_group(&k.hand.shows, keys);
            k.hand.say(Said::Shows(all))?;
        } else {
            let mut files: Vec<String> = l.iter().flat_map(|i| &i.files).map(|f| f.id.clone()).collect();
            // The one the first is named after leads.
            files.sort_by_key(|f| *f != first.id);
            let all = one_group(&k.hand.joined, files);
            k.hand.say(Said::Joined(all))?;
        }
        k.build(now());
        drop(k);
        self.done()
    }
    /// One entry is several: each of its files stands alone, or each show that was joined.
    /// Whether several shows were put together as this one.
    pub fn is_joined(&self, i: &Item) -> bool {
        let key = show_key(i.layers.name.name.as_deref().unwrap_or(""), i.layers.name.year.unwrap_or(0));
        i.sort == Sort::Show && lock(&self.known).hand.shows.iter().any(|g| g.contains(&key))
    }
    /// With `files` only these leave it, and each stands alone.
    pub fn part(&self, id: &str, files: &[String]) -> Done {
        let i = self.item(id)?;
        let mut k = lock(&self.known);
        if i.sort == Sort::Show {
            let key = show_key(i.layers.name.name.as_deref().unwrap_or(""), i.layers.name.year.unwrap_or(0));
            let left: Vec<Vec<String>> = k.hand.shows.iter().filter(|g| !g.contains(&key)).cloned().collect();
            if left.len() == k.hand.shows.len() {
                return Err("This show was not joined.".into());
            }
            k.hand.say(Said::Shows(left))?;
        } else {
            if i.sort != Sort::Movie || i.files.len() < 2 {
                return Err("There is only one.".into());
            }
            let out: Vec<&String> = i.files.iter().map(|f| &f.id).filter(|f| files.is_empty() || files.contains(f)).collect();
            if out.is_empty() {
                return Err("This file does not belong to it.".into());
            }
            let of = |f: &String| out.contains(&f);
            let joined: Vec<Vec<String>> = k.hand.joined.iter().map(|g| g.iter().filter(|f| !of(f)).cloned().collect::<Vec<_>>()).filter(|g| g.len() > 1).collect();
            let mut parted = k.hand.parted.clone();
            parted.extend(out.into_iter().cloned());
            k.hand.say(Said::Joined(joined))?;
            k.hand.say(Said::Parted(parted))?;
        }
        k.build(now());
        drop(k);
        self.done()
    }

    /// Makes one without an id, otherwise changes what is given. The id comes back.
    pub fn set_collection(&self, id: Option<&str>, name: Option<&str>, members: Option<Vec<String>>, about: Option<&str>) -> Result<String, String> {
        let text = |t: Option<&str>| t.map(str::trim).filter(|t| t.len() < 20_000).map(String::from);
        let members = match members {
            None => None,
            Some(l) => {
                let mut m: Vec<String> = vec![];
                for x in &l {
                    let i = self.item(x)?;
                    if !matches!(i.sort, Sort::Movie | Sort::Show | Sort::Video) {
                        return Err("Only films and shows can be in a collection.".into());
                    }
                    if !m.contains(&i.id) {
                        m.push(i.id.clone());
                    }
                }
                Some(m)
            }
        };
        let old = match id {
            Some(id) => Some(self.item(id).ok().filter(|i| i.sort == Sort::Collection).ok_or("This collection is not there any more.")?),
            None => None,
        };
        let id = match &old {
            Some(i) => i.id.clone(),
            None => {
                text(name).filter(|n| !n.is_empty()).ok_or("A collection needs a name.")?;
                let mut b = [0; 16];
                getrandom::getrandom(&mut b).map_err(|_| "No random numbers.".to_string())?;
                crate::tree::hex(&b)
            }
        };
        let mut f = old.as_ref().map(|i| (*i.layers.hand).clone()).unwrap_or_default();
        f.name = text(name).filter(|n| !n.is_empty()).or(f.name);
        // An empty text takes it back.
        f.about = about.map_or(f.about, |a| text(Some(a)).filter(|a| !a.is_empty()));
        let mut k = lock(&self.known);
        if f != old.as_ref().map(|i| (*i.layers.hand).clone()).unwrap_or_default() {
            k.hand.say(Said::Facts(Of { id: id.clone(), sort: Sort::Collection, files: vec![] }, Box::new(f)))?;
        }
        if members.is_some() || old.is_none() {
            k.hand.say(Said::Set(id.clone(), Set { members: Some(members.unwrap_or_default()), gone: false }))?;
        }
        k.dirty_sets = true;
        drop(k);
        self.done()?;
        Ok(id)
    }
    pub fn remove_collection(&self, id: &str) -> Done {
        let i = self.item(id).ok().filter(|i| i.sort == Sort::Collection).ok_or("This collection is not there any more.")?;
        let mut k = lock(&self.known);
        k.hand.say(Said::Set(i.id.clone(), Set { members: None, gone: true }))?;
        k.hand.say(Said::Facts(Of { id: i.id.clone(), sort: Sort::Collection, files: vec![] }, Box::default()))?;
        k.dirty_sets = true;
        drop(k);
        self.done()
    }

    // ---- intros and credits

    /// Where the intro and the rest are in a file. Those `by` "found" take the place of what was found before; all others are a person's, and an empty list takes these back.
    /// What a person set stays when others are found.
    pub fn set_marks(&self, file: &str, l: Vec<Mark>) -> Done {
        let i = self.item(file)?;
        let short = file.replace('-', "").to_lowercase();
        let f = i.files.iter().find(|f| f.id.starts_with(&short)).or(i.files.first()).ok_or(NOT_THERE)?;
        let known = ["intro", "recap", "credits", "preview", "advert"];
        if l.len() > 100 || l.iter().any(|m| !known.contains(&m.what.as_str()) || m.to <= m.from || f.inside.ms > 0 && m.from >= f.inside.ms) {
            return Err("These places are not in this film.".into());
        }
        let found = !l.is_empty() && l.iter().all(|m| m.by == "found");
        let (id, last) = (f.id.clone(), if f.inside.ms > 0 { f.inside.ms } else { u64::MAX });
        let l: Vec<Mark> = l.into_iter().map(|m| Mark { to: m.to.min(last), by: if found { "found" } else { "hand" }.into(), ..m }).collect();
        let mut k = lock(&self.known);
        if !found {
            k.hand.say(Said::Marks(id.clone(), l.clone()))?;
        }
        let hand = k.hand.marks.get(&id).cloned();
        k.change(&i.id, |_, i| {
            let Some(f) = i.files.iter_mut().find(|f| f.id == id) else { return };
            let mut all = work::marks_of(&f.inside);
            all.extend(if found { l } else { f.marks.iter().filter(|m| m.by == "found").cloned().collect() });
            f.marks = marks(all, hand.as_ref());
        });
        drop(k);
        self.publish();
        Ok(())
    }
}

fn put(o: &mut serde_json::Map<String, Value>, k: &str, x: Value) {
    if x.is_null() {
        o.remove(k);
    } else {
        o.insert(k.into(), x);
    }
}

/// These with all groups they touch, in front of the others.
fn one_group(groups: &[Vec<String>], new: Vec<String>) -> Vec<Vec<String>> {
    let (touched, mut rest): (Vec<_>, Vec<_>) = groups.iter().cloned().partition(|g| g.iter().any(|x| new.contains(x)));
    let mut all: BTreeMap<String, ()> = BTreeMap::new();
    let one: Vec<String> = new.into_iter().chain(touched.into_iter().flatten()).filter(|x| all.insert(x.clone(), ()).is_none()).collect();
    rest.insert(0, one);
    rest
}
