//! What goes in and out of the library beside its items.

use crate::{Folder, FolderKind};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub struct Open {
    /// Where the library keeps its things: `<data>/library`.
    pub dir: PathBuf,
    /// The folders of `--films`: always there while they are given, the first with the id "films".
    pub films: Vec<PathBuf>,
    /// Tests: a server that stands in for all outside. "" for the real ones.
    pub outside: String,
    /// Called from threads of the library, never while it holds a lock.
    pub told: Box<dyn Fn(Event) + Send + Sync>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// There is a new shelf, with this number.
    Changed(u64),
    /// These films, episodes, albums, books and audiobooks came into a folder that was known already, or these episodes to a podcast. Albums and books are told when they were read.
    Added(Vec<String>),
    Scan(State),
}

/// What the look through the folders does now.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub on: bool,
    /// The id of the folder it is in, or "".
    pub folder: String,
    pub done: u64,
    /// 0 when nobody can say.
    pub of: u64,
    /// When it began, and when the last one ended. Seconds since 1970, 0 for never.
    pub since: i64,
    pub last: i64,
    /// What it does, for people: "Looking for files", "Reading what is in the files", "Looking up titles", "312 of 900 looked up, slow without a key".
    pub words: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Counts {
    pub movies: usize,
    pub shows: usize,
    pub episodes: usize,
    pub videos: usize,
    pub extras: usize,
    pub collections: usize,
    pub artists: usize,
    pub albums: usize,
    pub songs: usize,
    pub photos: usize,
    pub books: usize,
    pub audiobooks: usize,
    pub podcasts: usize,
    pub unsure: usize,
}

/// Folders of the computer to choose from.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Places {
    pub path: String,
    /// The one above, "" at the top.
    pub up: String,
    pub folders: Vec<Place>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Place {
    pub name: String,
    pub path: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// "en", "fr"
    pub language: String,
    /// "US", "CA": whose ages and dates.
    pub country: String,
    /// Whether anything is asked outside.
    pub outside: bool,
    /// Whether NFO files are written beside the films.
    pub nfo: bool,
    /// Whether there is a key of TMDB. The key itself never comes out.
    pub tmdb: bool,
    /// Apps made for Jellyfin may sign in.
    pub others: bool,
    /// Films of one set become a collection by themselves.
    pub sets: bool,
    /// Whether the music of a title plays on its page.
    pub themes: bool,
    /// The folder a short film before a film comes from, by its id; "" for none.
    pub before: String,
    /// So many of the newest episodes of each podcast are fetched by themselves.
    pub podcast_newest: u32,
    /// How many fetched episodes there may be in all, and how many GB of them.
    pub podcast_most: u32,
    pub podcast_gb: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            language: "en".into(),
            country: "US".into(),
            outside: true,
            nfo: false,
            tmdb: false,
            others: false,
            sets: true,
            themes: false,
            before: String::new(),
            podcast_newest: 0,
            podcast_most: 200,
            podcast_gb: 20,
        }
    }
}

/// A folder and how it is now.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FolderState {
    pub id: String,
    pub name: String,
    pub path: String,
    pub kind: FolderKind,
    pub fixed: bool,
    /// Whether its disk is there.
    pub there: bool,
    /// How many films, shows, videos, songs, photos, books and podcasts are in it.
    pub count: usize,
}

impl FolderState {
    pub(crate) fn of(f: &Folder, there: bool, count: usize) -> FolderState {
        FolderState { id: f.id.clone(), name: f.name.clone(), path: f.path.clone(), kind: f.kind, fixed: f.fixed, there, count }
    }
}

/// A picture as a file, ready to be sent.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub path: PathBuf,
    /// "image/jpeg"
    pub kind: &'static str,
    /// Changes when the picture does.
    pub tag: String,
}
