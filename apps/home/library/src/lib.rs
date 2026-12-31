//! The library of LectusPlay Home (docs/library.md): folders of this computer, what lies in them, and what is known about it.
#![forbid(unsafe_code)]
#![allow(dead_code)] // until all of it is in use

mod item;
#[allow(dead_code)]
mod names;
#[cfg(test)]
mod names_test;
mod types;
pub use item::*;
pub use lectusplay_convert as convert;
pub use lectusplay_know as know;
pub use types::*;

use know::{Found, Look, Picture};
use serde_json::Value;
use std::io;
use std::sync::{Arc, Mutex, RwLock};

pub struct Library {
    told: Box<dyn Fn(Event) + Send + Sync>,
    shelf: RwLock<Arc<Shelf>>,
    settings: Mutex<Settings>,
}

type Done = Result<(), String>;

impl Library {
    /// Reads what was known, so the shelf is full at once. Nothing is looked at before [`Library::begin`].
    pub fn open(o: Open) -> io::Result<Arc<Library>> {
        std::fs::create_dir_all(&o.dir)?;
        let folders = o.films.iter().map(|p| Folder { id: "films".into(), name: "Films".into(), path: p.to_string_lossy().into_owned(), kind: FolderKind::Mixed, fixed: true }).collect();
        Ok(Arc::new(Library { told: o.told, shelf: RwLock::new(Arc::new(Shelf { folders, ..Shelf::default() })), settings: Mutex::default() }))
    }
    pub fn begin(self: &Arc<Self>) {
        (self.told)(Event::Scan(self.state()));
    }
    pub fn stop(&self) {}
    pub fn shelf(&self) -> Arc<Shelf> {
        self.shelf.read().unwrap_or_else(|e| e.into_inner()).clone()
    }
    pub fn folders(&self) -> Vec<Folder> {
        self.shelf().folders.clone()
    }
    /// The folders as the admin sees them: whether they are there, and how much is in them.
    pub fn folder_states(&self) -> Vec<FolderState> {
        self.folders().iter().map(|f| FolderState::of(f, std::path::Path::new(&f.path).is_dir(), 0)).collect()
    }
    pub fn add_folder(&self, _name: &str, _path: &str, _kind: FolderKind) -> Result<Folder, String> {
        Err("Not ready yet.".into())
    }
    pub fn change_folder(&self, _id: &str, _name: Option<&str>, _path: Option<&str>, _kind: Option<FolderKind>) -> Done {
        Err("Not ready yet.".into())
    }
    pub fn remove_folder(&self, _id: &str) -> Done {
        Err("Not ready yet.".into())
    }
    pub fn places(&self, path: &str) -> Result<Places, String> {
        Ok(Places { path: path.into(), ..Places::default() })
    }
    pub fn settings(&self) -> Settings {
        self.settings.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
    /// Any of the settings; `tmdb` is the key, "" takes it away. The error is "key" when TMDB does not know it.
    pub fn set_settings(&self, _change: Value) -> Done {
        Ok(())
    }
    pub fn scan(self: &Arc<Self>, _folder: Option<&str>, _all: bool) {}
    pub fn state(&self) -> State {
        State::default()
    }
    pub fn counts(&self) -> Counts {
        Counts::default()
    }
    pub fn unsure(&self) -> Vec<Arc<Item>> {
        vec![]
    }
    pub fn look_for(&self, _id: &str, _q: &str, _year: i32) -> Result<Vec<Found>, String> {
        Ok(vec![])
    }
    /// `from` "none": none of them, and never asked again; "": look anew.
    pub fn matched(&self, _id: &str, _from: &str, _key: &str) -> Done {
        Ok(())
    }
    /// The layer of a person. Null takes a field back; `edition: {<file>: ""}` names editions.
    pub fn hand(&self, _id: &str, _change: Value) -> Done {
        Ok(())
    }
    pub fn pictures(&self, _id: &str, _look: Look) -> Result<Vec<Picture>, String> {
        Ok(vec![])
    }
    /// One of those `pictures` gave; "" goes back to what is chosen by itself.
    pub fn choose_picture(&self, _id: &str, _look: Look, _at: &str) -> Done {
        Ok(())
    }
    pub fn bring_picture(&self, _id: &str, _look: Look, _bytes: &[u8]) -> Done {
        Ok(())
    }
    pub fn join(&self, _ids: &[String]) -> Done {
        Ok(())
    }
    pub fn part(&self, _id: &str) -> Done {
        Ok(())
    }
    /// Makes one without an id, otherwise changes what is given. The id comes back.
    pub fn set_collection(&self, id: Option<&str>, _name: Option<&str>, _members: Option<Vec<String>>, _about: Option<&str>) -> Result<String, String> {
        Ok(id.unwrap_or("").into())
    }
    pub fn remove_collection(&self, _id: &str) -> Done {
        Ok(())
    }
    /// The picture of an item, at most so wide and high (0 for any), as a file on this computer.
    pub fn picture(&self, _id: &str, _look: Look, _index: usize, _wide: u32, _high: u32) -> Option<Shown> {
        None
    }
    pub fn person_picture(&self, _name: &str, _wide: u32) -> Option<Shown> {
        None
    }
    /// Where the intro and the rest are in a file. What somebody set by hand stays when others are found.
    pub fn set_marks(&self, _file: &str, _marks: Vec<Mark>) -> Done {
        Ok(())
    }
}
