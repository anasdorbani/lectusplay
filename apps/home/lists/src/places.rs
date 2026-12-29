//! Where the titles of other devices are in these lists: the end of the app's rust/src/api/home.rs, which cannot come along as the rest of it is about joining a Home.
use crate::api::library::{Core, TitleOut, plain};
use lectusplay_core as core;
use lectusplay_core::{Filter, Kind, Order};
use std::collections::HashMap;

/// A title of a record: its key and that of the version that played, with the numbers of this device ("" when it does not have the service), and its name.
pub struct PlaceIn {
    pub key: String,
    pub version: String,
    pub kind: u8,
    pub name: String,
    pub year: i32,
}

pub struct PlaceOut {
    /// The entry that stands for the title here.
    pub title: TitleOut,
    /// The version, when this device has it.
    pub version: String,
}

/// Where titles of other devices are here: the same, or by the version that played, or by name and year. None when this device does not have them.
pub fn home_places(core: &Core, all: Vec<PlaceIn>) -> Vec<Option<PlaceOut>> {
    let c = core.all();
    let mut names: HashMap<u8, HashMap<String, Vec<core::Title>>> = HashMap::new();
    all.into_iter()
        .map(|p| {
            let head = |k: &str| c.find_key(k).and_then(|t| c.head(t.number));
            let version = if c.find_key(&p.version).is_some() { p.version.clone() } else { String::new() };
            let t = head(&p.key).or_else(|| head(&p.version)).or_else(|| {
                let of = |kind| Filter { kind, order: Order::Service, ..Default::default() };
                let kind = [Kind::Live, Kind::Movie, Kind::Series][p.kind.min(2) as usize];
                let l = names.entry(p.kind).or_insert_with(|| {
                    let mut m: HashMap<String, Vec<core::Title>> = HashMap::new();
                    for t in c.list_titles(&of(kind), 0, usize::MAX).0 {
                        m.entry(core::group_key(&t.name)).or_default().push(t);
                    }
                    m
                });
                let l = l.get(&core::group_key(&p.name)).filter(|_| !p.name.is_empty())?;
                l.iter().find(|t| t.year == p.year).or_else(|| l.iter().find(|t| t.year == 0 || p.year == 0)).cloned()
            })?;
            Some(PlaceOut { title: plain(t), version })
        })
        .collect()
}
