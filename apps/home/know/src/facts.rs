//! What can be known about a title. One layer of it: the library has several and the first that knows something wins (docs/library.md).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Sort {
    #[default]
    Movie,
    Show,
    Season,
    Episode,
    /// A film of the home's own: never looked up.
    Video,
    /// A trailer, deleted scene and the like, of the title it belongs to.
    Extra,
    Collection,
    Artist,
    Album,
    Song,
    PhotoAlbum,
    Photo,
    Book,
    AudioBook,
    Podcast,
    /// Its parent is the podcast. It has no file until it was fetched.
    PodcastEpisode,
}

/// Nothing (`None`, empty) means: this layer does not know.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Facts {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub original: Option<String>,
    /// What it is put in order by, when that is not the name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sort: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tagline: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub about: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub year: Option<i32>,
    /// "1927-01-10"
    #[serde(skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    /// Of a show that is over.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ended: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub minutes: Option<u32>,
    /// 0 to 10.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rating: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub votes: Option<u32>,
    /// Every mark there is, each on the scale of its place. `rating` is one of them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<Mark>,
    /// Won ones first, then the newest; not more than 20.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub awards: Vec<Award>,
    /// As it is written there: "PG-13", "TV-MA", "FSK 12".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub age: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub genres: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub studios: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub countries: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub people: Vec<Role>,
    /// The number elsewhere: "tmdb", "imdb", "tvdb", "tvmaze", "wikidata", "tmdbset".
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub ids: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pictures: Vec<Picture>,
    /// The set of films it belongs to: its name, and its number at TMDB, or "Q..." at Wikidata, or "".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub collection: Option<(String, String)>,
    /// Addresses of trailers.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub trailers: Vec<String>,
    /// Season and number of an episode, and its last number when a file has several.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub season: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub number: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last: Option<i32>,
    /// Whom to thank, as a page has to say: "TMDB", "TVmaze (CC BY-SA)", "Wikipedia (CC BY-SA)".
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub from: Vec<String>,
}

/// The mark of one place. None is worked out, but for the mean of a season, which says so in its name.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Mark {
    /// "TMDB", "TVmaze", "Rotten Tomatoes", "Mean of 24 episodes at TVmaze".
    pub from: String,
    pub mark: f32,
    /// The best there can be: 10 or 100.
    pub of: f32,
    /// How many gave it, or 0 when that is not said.
    pub votes: u32,
}
impl Mark {
    pub(crate) fn ten(from: &str, mark: Option<f32>, votes: u32) -> Vec<Mark> {
        mark.map(|mark| Mark { from: from.into(), mark, of: 10.0, votes }).into_iter().collect()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Award {
    pub name: String,
    /// Or 0.
    pub year: i32,
    /// Otherwise it was only named for it.
    pub won: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Job {
    #[default]
    Actor,
    Guest,
    Director,
    Writer,
    Producer,
    Composer,
    Creator,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Role {
    pub name: String,
    /// Whom they play.
    pub part: String,
    pub job: Job,
    /// An address outside, or "file:" and a path.
    pub picture: String,
    /// The licence and maker of the picture, when they must be named.
    pub credit: String,
    /// Their number at TMDB, or "".
    pub id: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Look {
    /// Upright; for an episode a still, for an album a square.
    #[default]
    Poster,
    /// Wide, without words.
    Backdrop,
    /// The name, drawn, without a ground.
    Logo,
    Banner,
    /// Wide, with the name.
    Thumb,
    Disc,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Picture {
    pub look: Look,
    /// An address outside, or "file:" and a path.
    pub at: String,
    /// "en", or "" when there are no words on it.
    pub language: String,
    pub wide: u32,
    pub high: u32,
    /// Better ones first; whatever scale the source has.
    pub votes: f32,
    /// Its licence and maker, when they must be named.
    pub credit: String,
    /// It could not be had. It is kept so that nobody asks for it all the time, and shown nowhere.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub lost: bool,
}

/// One of several a search gave.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Found {
    /// "tmdb", "tvmaze", "wikidata".
    pub from: String,
    pub key: String,
    pub name: String,
    pub original: String,
    pub year: i32,
    pub about: String,
    pub picture: String,
    /// 0 to 1: how sure it is to be the one that was asked for. From 0.75 on nobody has to be asked.
    pub sure: f32,
}
