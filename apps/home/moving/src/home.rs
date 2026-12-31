//! What moving needs from LectusPlay Home. The server gives it; nothing here knows how things are kept.

use crate::theirs::Wanted;
use lectusplay_core::Json;
use lectusplay_library::{Item, Shelf};
use serde_json::{Map, Value};
use std::sync::Arc;

/// A record of docs/home.md. `Json::Null` is a removal; moving never makes one.
#[derive(Clone, Debug, PartialEq)]
pub struct Record {
    pub k: String,
    /// Milliseconds since 1970.
    pub t: i64,
    pub v: Json,
}

/// A title in another service of the home, such as a TV service with films.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Place {
    /// `<sid>:<kind>:<xid>`; of an episode that of its show.
    pub title: String,
    /// The version, when it is not the title itself.
    pub ver: String,
    /// Of the film or the show.
    pub name: String,
    pub year: i32,
    pub icon: String,
    pub part: Option<Part>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Part {
    pub season: i32,
    pub number: i32,
    /// The service's own number of the episode.
    pub ep: String,
    /// Its name.
    pub sub: String,
}

/// A collection for the library.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Collection {
    /// The one to change; None makes a new one.
    pub id: Option<String>,
    pub name: String,
    /// The 32 hex of the items, in their order.
    pub members: Vec<String>,
    pub about: String,
    pub picture: Option<Vec<u8>>,
}

/// What somebody wrote over there by hand, for the layer `hand` of an item.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hand {
    pub id: String,
    pub change: Map<String, Value>,
    pub picture: Option<Vec<u8>>,
}

/// What somebody thinks of a title. There is no record for it in docs/home.md yet.
#[derive(Clone, Debug, PartialEq)]
pub struct Stars {
    pub who: String,
    /// As the end of a `seen|`.
    pub title: String,
    /// 0 to 10; a thumb of Jellyfin or Emby is 10 or 1.
    pub stars: f32,
    pub t: i64,
}

pub trait Home: Sync {
    /// The service of Home's own films: `sid` of `folder\n<home id>`.
    fn sid(&self) -> String;
    fn shelf(&self) -> Arc<Shelf>;
    /// Everybody in LectusPlay: `who` and the name.
    fn people(&self) -> Vec<(String, String)>;
    /// The record that is there, a removal as `Json::Null`; None when there never was one.
    fn have(&self, key: &str) -> Option<(i64, Json)>;
    /// Takes records with the time they have, by the rule of docs/home.md. Up to a few hundred at once.
    fn put(&self, l: &[Record]) -> Result<(), String>;
    /// The picture of an item as records have it.
    fn icon(&self, _: &Item) -> String {
        String::new()
    }
    /// Asked after the shelf: whether another service of the home has it. Must be sure, too.
    fn find(&self, _: &Wanted) -> Option<Place> {
        None
    }
    /// Makes or changes a collection; its id comes back.
    fn collect(&self, _: &Collection) -> Result<String, String> {
        Err("Collections are not ready yet.".into())
    }
    /// Only asked with `Plan::stars`.
    fn stars(&self, _: &[Stars]) -> Result<(), String> {
        Ok(())
    }
    fn hand(&self, _: &Hand) -> Result<(), String> {
        Err("Changes by hand are not ready yet.".into())
    }
}
