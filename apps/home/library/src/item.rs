//! What the library has. Readers get a [`Shelf`]: everything as it was at one moment, which never changes under them.

use lectusplay_convert::Inside;
use lectusplay_know::{Facts, Sort};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::ops::{Deref, DerefMut};
use std::sync::{Arc, LazyLock};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FolderKind {
    Films,
    Shows,
    #[default]
    Mixed,
    /// The home's own videos: nothing about them is asked outside.
    Home,
    Music,
    Photos,
    Books,
    AudioBooks,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Folder {
    pub id: String,
    pub name: String,
    pub path: String,
    pub kind: FolderKind,
    /// Given at the start of the program: it cannot be taken away in the app.
    pub fixed: bool,
}

/// The layers of what is known, the first that knows something wins.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layers {
    pub hand: Layer,
    pub nfo: Layer,
    pub outside: Layer,
    pub name: Layer,
}

/// Facts that take no room as long as there are none, which is so for most layers of most items.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(from = "Facts")]
pub struct Layer(Option<Arc<Facts>>);
static NOTHING: LazyLock<Facts> = LazyLock::new(Facts::default);
impl Deref for Layer {
    type Target = Facts;
    fn deref(&self) -> &Facts {
        self.0.as_deref().unwrap_or(&NOTHING)
    }
}
impl DerefMut for Layer {
    fn deref_mut(&mut self) -> &mut Facts {
        Arc::make_mut(self.0.get_or_insert_default())
    }
}
impl Layer {
    /// Gives back the room of one that became empty.
    pub(crate) fn tidy(&mut self) {
        if self.0.as_deref().is_some_and(|f| *f == *NOTHING) {
            self.0 = None;
        }
    }
}
impl From<Facts> for Layer {
    fn from(f: Facts) -> Layer {
        Layer((f != Facts::default()).then(|| Arc::new(f)))
    }
}
impl Serialize for Layer {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        (**self).serialize(s)
    }
}
impl PartialEq for Layer {
    fn eq(&self, o: &Layer) -> bool {
        **self == **o
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Item {
    /// 32 hex.
    pub id: String,
    pub sort: Sort,
    pub folder: String,
    /// What 0.3.0 called it, when that is not the beginning of `id`.
    pub old: String,
    /// The show of a season, the season (or show) of an episode, the title of an extra, the album of a song; "" for none.
    pub parent: String,
    /// The show of an episode.
    pub show: String,
    pub layers: Layers,
    /// All layers together. Not kept: it is made of them.
    #[serde(skip)]
    pub facts: Facts,
    /// The best first. A film with several has versions or editions.
    pub files: Vec<File>,
    /// Seconds since 1970: when the first file came, for "Newest".
    pub added: i64,
    /// How sure what is known outside is about this one: 0 for not looked yet, below 0 when somebody said "none of these".
    pub sure: f32,
    /// What kind of extra: "trailer", "deleted", "making", "interview", "scene", "short", "other", "theme".
    pub extra: String,
    /// The items of a collection; the albums of an artist, and the songs of theirs on other albums or on none.
    pub members: Vec<String>,
    /// What only music has.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub more: Option<Box<More>>,
}

/// What songs and albums have beside the facts of all.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct More {
    pub artists: Vec<Named>,
    pub album_artists: Vec<Named>,
    /// The name of the album of a song; its number is `parent`.
    pub album: String,
    /// By how many dB to make it louder or softer for -18 LUFS: the song or the album itself, and the album of a song.
    pub gain: Option<f32>,
    pub album_gain: Option<f32>,
    /// Whether there are words to a song.
    pub words: bool,
}
/// An artist and their number.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Named {
    pub name: String,
    pub id: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct File {
    /// 32 hex.
    pub id: String,
    /// The folder it lies in: the versions of an episode may come from several. "" for that of its item.
    pub folder: String,
    /// Inside its folder, with "/".
    pub way: String,
    pub size: u64,
    /// Seconds since 1970.
    pub changed: i64,
    pub added: i64,
    /// Its place on the disk, 0 when the system does not say.
    pub node: u64,
    /// "Director's cut".
    pub edition: String,
    /// What else sets it apart, such as "4K HDR", "French".
    pub label: String,
    /// The rest of a film in several files, in their order.
    pub parts: Vec<String>,
    pub inside: Inside,
    /// Nobody could read what is in it: why.
    pub broken: String,
    pub beside: Vec<Beside>,
    /// Where the intro, the recap, the credits and the preview are.
    pub marks: Vec<Mark>,
}

/// Subtitles or another sound in a file of its own.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Beside {
    /// Inside the folder; or in the data of Home, beginning with "data:".
    pub way: String,
    pub sound: bool,
    /// "srt", "ass"
    pub codec: String,
    pub language: String,
    pub title: String,
    pub forced: bool,
    pub default: bool,
    pub sounds: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Mark {
    /// "intro", "recap", "credits", "preview", "advert".
    pub what: String,
    pub from: u64,
    pub to: u64,
    /// "file", "found", "hand".
    pub by: String,
}

/// Everything at one moment. The two maps are shared between shelves as long as no item came or went.
#[derive(Default)]
pub struct Shelf {
    /// Goes up with every change.
    pub rev: u64,
    pub folders: Vec<Folder>,
    /// In the order of their names.
    pub items: Vec<Arc<Item>>,
    /// By every number something is called by: 32 hex, the first 16, those of its files, and the old name.
    pub by_id: Arc<HashMap<String, usize>>,
    /// Seasons of a show, episodes of a season, extras of a title, songs of an album: in their order.
    pub inside: Arc<HashMap<String, Vec<usize>>>,
}

impl Shelf {
    /// By any of its numbers, also with hyphens.
    pub fn find(&self, id: &str) -> Option<&Arc<Item>> {
        let i = self.by_id.get(id).or_else(|| self.by_id.get(&id.replace('-', "").to_lowercase()))?;
        self.items.get(*i)
    }
    pub fn within(&self, id: &str) -> impl Iterator<Item = &Arc<Item>> {
        self.inside.get(id).into_iter().flatten().filter_map(|i| self.items.get(*i))
    }
    pub fn folder(&self, id: &str) -> Option<&Folder> {
        self.folders.iter().find(|f| f.id == id)
    }
    /// Where a file is on this computer.
    pub fn path(&self, i: &Item, f: &File) -> Option<std::path::PathBuf> {
        let at = self.folder(i.folder_of(f))?;
        Some(f.way.split('/').filter(|x| !x.is_empty() && *x != "..").fold(std::path::PathBuf::from(&at.path), |p, x| p.join(x)))
    }
}

impl Item {
    /// The folder one of its files lies in.
    pub fn folder_of<'a>(&'a self, f: &'a File) -> &'a str {
        if f.folder.is_empty() { &self.folder } else { &f.folder }
    }
    /// The one of this number, or the best.
    pub fn file(&self, id: &str) -> Option<&File> {
        let id = id.replace('-', "");
        self.files.iter().find(|f| !id.is_empty() && f.id.starts_with(&id)).or(self.files.first())
    }
    pub fn name(&self) -> &str {
        self.facts.name.as_deref().unwrap_or("")
    }
}
