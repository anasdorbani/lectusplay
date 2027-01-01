//! What the library has. Readers get a [`Shelf`]: everything as it was at one moment, which never changes under them.

use lectusplay_convert::{Chapter, Inside};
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
    /// Home fetches these itself; what lies there otherwise is not looked at.
    Podcasts,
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
    /// What a plug-in of the admin knew when nobody else did (plugged.rs).
    pub plug: Layer,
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
    /// What only music, photos and audiobooks have.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub more: Option<Box<More>>,
}

/// What songs, albums, photos and audiobooks have beside the facts of all.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct More {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub artists: Vec<Named>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub album_artists: Vec<Named>,
    /// The name of the album of a song; its number is `parent`.
    pub album: String,
    /// By how many dB to make it louder or softer for -18 LUFS: the song or the album itself, and the album of a song.
    pub gain: Option<f32>,
    pub album_gain: Option<f32>,
    /// Whether there are words to a song.
    pub words: bool,
    /// The files of an audiobook in several, the first one, too. Each is a chapter.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<Part>,
    /// What the camera wrote.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub photo: Option<Box<Shot>>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Part {
    /// The number of the file.
    pub id: String,
    pub name: String,
    pub ms: u64,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shot {
    /// "2021-05-01T14:03:00" by the clock of the camera, or "".
    pub taken: String,
    /// The right way up.
    pub wide: u32,
    pub high: u32,
    /// How it lies in the file, as EXIF counts: 1 to 8.
    pub turn: u8,
    pub maker: String,
    pub model: String,
    pub lens: String,
    /// Seconds.
    pub exposure: Option<f32>,
    pub aperture: Option<f32>,
    /// Millimetres.
    pub focal: Option<f32>,
    pub iso: Option<u32>,
    /// The file says where it was taken: [`crate::Library::photo_place`].
    pub place: bool,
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
    /// The same with what is in them; not for sounds.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub rest: Vec<Rest>,
    pub inside: Inside,
    /// Nobody could read what is in it: why.
    pub broken: String,
    pub beside: Vec<Beside>,
    /// Where the intro, the recap, the credits and the preview are.
    pub marks: Vec<Mark>,
}

/// The second or a later file of a film.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rest {
    pub id: String,
    pub way: String,
    pub size: u64,
    pub changed: i64,
    pub inside: Inside,
    pub broken: bool,
    pub beside: Vec<Beside>,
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
    /// Where Home keeps subtitles that were brought.
    pub words: std::path::PathBuf,
    /// Seasons of a show, episodes of a season (those of a podcast the newest first), extras of a title, songs of an album: in their order.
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

impl File {
    /// With all its parts.
    pub fn ms(&self) -> u64 {
        self.inside.ms + self.rest.iter().map(|r| r.inside.ms).sum::<u64>()
    }
    /// With those of all its parts, which begin where the one before ends.
    pub fn chapters(&self) -> Vec<Chapter> {
        let mut l = self.inside.chapters.clone();
        let mut at = self.inside.ms;
        for r in &self.rest {
            l.extend(r.inside.chapters.iter().map(|c| Chapter { ms: at + c.ms, ..c.clone() }));
            at += r.inside.ms;
        }
        l
    }
}

impl Shelf {
    /// Where something beside a file is: in its folder, or in the data of Home when it was brought.
    pub fn beside(&self, i: &Item, f: &File, b: &Beside) -> Option<std::path::PathBuf> {
        if b.way.starts_with("data:") {
            return crate::around::words_in(&self.words, &b.way);
        }
        self.path(i, &File { folder: f.folder.clone(), way: b.way.clone(), ..File::default() })
    }
}

impl Item {
    /// Chapters: those in the file, or one for each file of an audiobook.
    pub fn chapters(&self) -> Vec<Chapter> {
        let parts = self.more.as_ref().map_or(&[][..], |m| &m.parts);
        if parts.is_empty() {
            return self.files.first().map(|f| f.chapters()).unwrap_or_default();
        }
        let mut at = 0;
        let mut one = |p: &Part| {
            let c = Chapter { ms: at, name: p.name.clone() };
            at += p.ms;
            c
        };
        parts.iter().map(&mut one).collect()
    }
    /// How long all of it is.
    pub fn ms(&self) -> u64 {
        let parts = self.more.as_ref().map_or(0, |m| m.parts.iter().map(|p| p.ms).sum());
        if parts > 0 { parts } else { self.files.first().map_or(0, |f| f.ms()) }
    }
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
