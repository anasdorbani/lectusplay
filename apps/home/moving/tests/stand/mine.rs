//! LectusPlay's side: records with the rule of docs/home.md, and a shelf made by hand.

use lectusplay_moving::core::Json;
use lectusplay_moving::library::know::{Facts, Sort};
use lectusplay_moving::library::{File, Folder, FolderKind, Item, Layers, Shelf};
use lectusplay_moving::*;
use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex};

pub const SID: &str = "00c0ffee00c0ffee";

/// 32 hex, also different in the first 16.
pub fn hex(n: usize) -> String {
    format!("{n:016x}{n:016x}")
}

#[derive(Default)]
pub struct Mine {
    pub records: Mutex<BTreeMap<String, (i64, Json)>>,
    pub items: Mutex<Vec<Item>>,
    /// Records that were handed over.
    pub puts: AtomicUsize,
    pub made: AtomicUsize,
    pub hands: Mutex<Vec<Hand>>,
    pub stars: Mutex<Vec<Stars>>,
    pub pictures: AtomicUsize,
}

pub fn shelf(items: Vec<Item>) -> Shelf {
    let (mut by_id, mut inside) = (HashMap::new(), HashMap::<String, Vec<usize>>::new());
    for (n, i) in items.iter().enumerate() {
        by_id.insert(i.id.clone(), n);
        by_id.insert(i.id[..16].into(), n);
        if !i.parent.is_empty() {
            inside.entry(i.parent.clone()).or_default().push(n);
        }
    }
    let folder = |id: &str, name: &str, path: &str, kind| Folder { id: id.into(), name: name.into(), path: path.into(), kind, fixed: false };
    let folders = vec![folder("films", "Films", "/here/media/Films", FolderKind::Films), folder("ab12", "Shows", "/there/shows", FolderKind::Shows)];
    Shelf { rev: 1, folders, items: items.into_iter().map(Arc::new).collect(), by_id: Arc::new(by_id), inside: Arc::new(inside), ..Shelf::default() }
}

pub fn title(n: usize, sort: Sort, name: &str, year: i32, imdb: &str, way: &str, size: u64) -> Item {
    let mut f = Facts { name: Some(name.into()), year: Some(year).filter(|y| *y > 0), ..Facts::default() };
    if !imdb.is_empty() {
        f.ids.insert("imdb".into(), imdb.into());
    }
    let files = if way.is_empty() { vec![] } else { vec![File { id: hex(n), way: way.into(), size, ..File::default() }] };
    Item { id: hex(n), sort, folder: "films".into(), layers: Layers { name: f.clone().into(), ..Layers::default() }, facts: f, files, ..Item::default() }
}
pub fn episode(n: usize, show: usize, season: i32, number: i32, last: i32, way: &str) -> Item {
    let mut i = title(n, Sort::Episode, &format!("Night {number}"), 0, "", way, 5000 + n as u64);
    (i.facts.season, i.facts.number, i.facts.last) = (Some(season), Some(number), Some(last).filter(|x| *x > 0));
    (i.show, i.parent) = (hex(show), hex(show));
    i
}

impl Mine {
    pub fn new(items: Vec<Item>) -> Mine {
        let m = Mine { items: Mutex::new(items), ..Mine::default() };
        m.records.lock().unwrap().insert("person|0".into(), (5, Json::read(r#"{"admin":true,"name":"Ada"}"#).unwrap()));
        m
    }
    pub fn get(&self, k: &str) -> Option<(i64, String)> {
        self.records.lock().unwrap().get(k).map(|x| (x.0, x.1.text()))
    }
    pub fn set(&self, k: &str, t: i64, v: &str) {
        self.records.lock().unwrap().insert(k.into(), (t, Json::read(v).unwrap()));
    }
    pub fn keys(&self, begin: &str) -> Vec<String> {
        self.records.lock().unwrap().keys().filter(|k| k.starts_with(begin)).cloned().collect()
    }
    pub fn all(&self) -> BTreeMap<String, (i64, Json)> {
        self.records.lock().unwrap().clone()
    }
}

impl Home for Mine {
    fn sid(&self) -> String {
        SID.into()
    }
    fn shelf(&self) -> Arc<Shelf> {
        Arc::new(shelf(self.items.lock().unwrap().clone()))
    }
    fn people(&self) -> Vec<(String, String)> {
        self.records.lock().unwrap().iter().filter(|x| x.1.1 != Json::Null).filter_map(|(k, v)| Some((k.strip_prefix("person|")?.into(), v.1.str("name").into()))).collect()
    }
    fn have(&self, key: &str) -> Option<(i64, Json)> {
        self.records.lock().unwrap().get(key).cloned()
    }
    fn put(&self, l: &[Record]) -> Result<(), String> {
        let mut all = self.records.lock().unwrap();
        for r in l {
            assert!(r.v != Json::Null && Json::read(&r.v.text()).is_some(), "{r:?}");
            self.puts.fetch_add(1, SeqCst);
            if all.get(&r.k).is_none_or(|(t, v)| (*t, v.text()) < (r.t, r.v.text())) {
                all.insert(r.k.clone(), (r.t, r.v.clone()));
            }
        }
        Ok(())
    }
    fn icon(&self, i: &Item) -> String {
        format!("http://home/{}", &i.id[..16])
    }
    /// A TV service with one channel and one film.
    fn find(&self, w: &Wanted) -> Option<Place> {
        let (title, name, year) = match (w.what, w.name.as_str(), w.year) {
            (What::Channel, "Pitch One", _) => ("aaaabbbbccccdddd:0:7", "Pitch One", 0),
            (What::Film, "Carnival of Souls", 1962) => ("aaaabbbbccccdddd:1:55", "Carnival of Souls", 1962),
            _ => return None,
        };
        Some(Place { title: title.into(), name: name.into(), year, ..Place::default() })
    }
    fn collect(&self, c: &Collection) -> Result<String, String> {
        let id = c.id.clone().unwrap_or_else(|| hex(900 + self.made.fetch_add(1, SeqCst)));
        self.pictures.fetch_add(c.picture.is_some() as usize, SeqCst);
        let mut l = self.items.lock().unwrap();
        l.retain(|i| i.id != id);
        let mut i = title(0, Sort::Collection, &c.name, 0, "", "", 0);
        (i.id, i.members) = (id.clone(), c.members.clone());
        l.push(i);
        Ok(id)
    }
    fn hand(&self, h: &Hand) -> Result<(), String> {
        self.hands.lock().unwrap().push(h.clone());
        Ok(())
    }
    fn stars(&self, l: &[Stars]) -> Result<(), String> {
        self.stars.lock().unwrap().extend(l.iter().cloned());
        Ok(())
    }
}
