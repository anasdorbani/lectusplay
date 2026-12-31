//! What is still being written: the shapes stay, the insides come.
#![allow(unused_variables)]
use crate::*;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Tools { pub ffmpeg: PathBuf, pub ffprobe: Option<PathBuf>, pub version: String }
pub fn find_tools(dir: &Path) -> Option<Tools> { None }
/// Gets ffmpeg for this system into `dir`, when the admin asks for it. `on` gets 0 to 1.
pub fn fetch_tools(dir: &Path, on: &dyn Fn(f32), cancel: &dyn Fn() -> bool) -> Result<Tools, String> { Err("Not yet.".into()) }
pub fn probe(t: &Tools, path: &Path) -> Result<Inside, String> { Err("Not yet.".into()) }

/// What works on this computer, in plain words.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Report { pub version: String, pub hardware: String, pub ways: Vec<Tried>, pub words: Vec<String> }
/// `what`: "decode hevc10", "encode h264", "tone map"; `with`: "vaapi", "qsv", "software".
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Tried { pub what: String, pub with: String, pub works: bool, pub words: String }
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Going { pub key: String, pub speed: f32, pub fps: f32, pub percent: f32, pub hardware: String, pub plan: Plan, pub words: Option<String> }

pub struct Converter { set: std::sync::Mutex<Settings> }
impl Converter {
    pub fn open(dir: PathBuf, s: Settings) -> Arc<Converter> { Arc::new(Converter { set: s.into() }) }
    pub fn settings(&self) -> Settings { self.set.lock().unwrap_or_else(|e| e.into_inner()).clone() }
    pub fn set_settings(&self, s: Settings) { *self.set.lock().unwrap_or_else(|e| e.into_inner()) = s; }
    pub fn tools(&self) -> Option<Tools> { None }
    /// Looks for ffmpeg again, after it was fetched.
    pub fn look_again(&self) -> Option<Tools> { None }
    pub fn test(&self) -> Report { Report::default() }
    /// What the last test found, if there was one.
    pub fn report(&self) -> Option<Report> { None }
    /// The same key with the same plan is the same session; with another plan the old one ends.
    pub fn session(self: &Arc<Self>, key: &str, source: &Path, i: &Inside, plan: &Plan, want: &Want) -> Result<Arc<Session>, String> { Err("Not yet.".into()) }
    pub fn get(&self, key: &str) -> Option<Arc<Session>> { None }
    pub fn stop(&self, key: &str) {}
    pub fn stop_all(&self) {}
    pub fn all(&self) -> Vec<Going> { vec![] }
}

pub struct Session {}
impl Session {
    /// The list of sizes. Its lines lead to `main.m3u8`, `1/main.m3u8`, `2/main.m3u8`, and with subtitles to `words.m3u8`, beside itself.
    /// `after` is put behind every address, such as "?token=...".
    pub fn master(&self) -> String { self.master_with("") }
    pub fn master_with(&self, after: &str) -> String { String::new() }
    /// All pieces: `init.mp4`, then `0.m4s`, `1.m4s`, ... or `0.ts`, ...
    pub fn playlist(&self) -> String { self.playlist_with("") }
    pub fn playlist_with(&self, after: &str) -> String { String::new() }
    /// Number 0 is this one, 1 and 2 are smaller, and begin when they are asked for.
    pub fn size(self: &Arc<Self>, n: usize) -> Option<Arc<Session>> { None }
    /// Waits until it is made.
    pub fn piece(&self, n: u32) -> Result<PathBuf, String> { Err("Not yet.".into()) }
    /// `init.mp4`; none for ts.
    pub fn first(&self) -> Option<PathBuf> { None }
    /// The subtitles of a piece as WebVTT (`0.vtt`, ...), and their list.
    pub fn words(&self, n: u32) -> Result<String, String> { Err("Not yet.".into()) }
    pub fn words_list(&self, after: &str) -> String { String::new() }
    pub fn plan(&self) -> Plan { unimplemented!() }
    pub fn touch(&self) {}
}

pub fn whole(t: &Tools, source: &Path, i: &Inside, plan: &Plan, to: &Path, on: &dyn Fn(f32), cancel: &dyn Fn() -> bool) -> Result<(), String> { Err("Not yet.".into()) }
pub fn still(t: &Tools, path: &Path, ms: u64, wide: u32, to: &Path) -> Result<(), String> { Err("Not yet.".into()) }
/// Sheets of small pictures: `0.jpg`, `1.jpg`, ... with `columns` times `rows` pictures each.
#[derive(Clone, Debug, Default, PartialEq, Serialize, serde::Deserialize)]
pub struct Tiles { pub every_ms: u64, pub wide: u32, pub high: u32, pub columns: u32, pub rows: u32, pub count: u32, pub sheets: u32 }
#[allow(clippy::too_many_arguments)]
pub fn timeline(t: &Tools, path: &Path, i: &Inside, every_ms: u64, wide: u32, columns: u32, rows: u32, dir: &Path, cancel: &dyn Fn() -> bool) -> Result<Tiles, String> { Err("Not yet.".into()) }
/// `to_format`: "srt", "vtt" or "ass"; "sup" for PGS.
pub fn subtitle(t: &Tools, path: &Path, index: u32, to_format: &str, to: &Path) -> Result<(), String> { Err("Not yet.".into()) }
