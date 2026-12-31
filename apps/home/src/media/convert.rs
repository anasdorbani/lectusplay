//! What a device cannot play as it is: what becomes of it is decided when it asks (`PlaybackInfo`), and then it fetches a list of pieces, which are made while they are watched.

use super::ask::safe;
use super::often::Often;
use super::parts::Run;
use super::play::which;
use super::shelf::Index;
use super::source::beside_from;
use super::{Call, No, Reply, Stock};
use crate::keep::now;
use lectusplay_library::convert::{Converter, Kind, Later, Loads, Plan, Session, Settings, Sub, SubDo, Tools, Want, fetch_tools, subtitle};
use lectusplay_library::{File, Item};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock};

/// So many films that somebody asked for are remembered; a day long.
const MOST: usize = 500;
const DAY: i64 = 86_400_000;
pub const LIST: &str = "application/vnd.apple.mpegurl";

pub fn held<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

struct Asked {
    key: String,
    device: String,
    file: String,
    /// One for each file of the film.
    plans: Vec<(Plan, Want)>,
    when: i64,
}
impl Asked {
    /// Each file of an item has a key of its own, which begins with that of the item.
    fn is(&self, device: &str, key: &str) -> bool {
        self.device == device && (self.key == key || key.len() >= 32 && self.key.starts_with(key))
    }
    /// The converter sees by the first part which films are of one device.
    fn name(&self) -> String {
        format!("{}/{}", self.device, self.key)
    }
}

pub struct Convert {
    pub all: Arc<Converter>,
    /// The settings of the admin.
    file: PathBuf,
    /// Subtitles that were read out of films. It is emptied with the pieces.
    pub words: PathBuf,
    /// Songs that were made into a file, those that are being made, and who waits for them.
    pub sounds: PathBuf,
    pub making: Mutex<Vec<String>>,
    pub bell: Condvar,
    /// Those that are made while a device fetches them: which device, and a number.
    pub flows: Mutex<Vec<(String, u64)>>,
    asked: Mutex<Vec<Asked>>,
    pub one: Mutex<()>,
    testing: AtomicBool,
    getting: AtomicBool,
    /// Of a thousand.
    part: AtomicU32,
    failed: Mutex<String>,
    /// What is made while nobody watches.
    pub later: OnceLock<Arc<Later>>,
    /// What devices take along.
    pub loads: OnceLock<Arc<Loads>>,
    pub often: Arc<Often>,
}

impl Convert {
    /// `dir` is `library/` in the data folder.
    pub fn open(dir: &Path) -> Convert {
        let file = dir.join("converter.json");
        let set = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let work = dir.join("work");
        // <data>/tools, where the library looks too.
        let all = Converter::open(work.clone(), dir.with_file_name("tools"), set);
        Convert {
            all,
            file,
            words: work.join("words"),
            sounds: work.join("sounds"),
            making: Mutex::default(),
            bell: Condvar::new(),
            flows: Mutex::default(),
            asked: Mutex::default(),
            one: Mutex::default(),
            testing: AtomicBool::new(false),
            getting: AtomicBool::new(false),
            part: AtomicU32::new(0),
            failed: Mutex::default(),
            later: OnceLock::new(),
            loads: OnceLock::new(),
            often: Arc::default(),
        }
    }

    /// Remembers what was decided; gives the address of the list, without who asks.
    pub fn remember(&self, device: &str, item: &str, file: &str, key: &str, plans: Vec<(Plan, Want)>) -> String {
        let mut l = held(&self.asked);
        l.retain(|a| a.when > now() - DAY && (a.key != key || a.device != device));
        if l.len() >= MOST {
            l.remove(0);
        }
        l.push(Asked { key: key.into(), device: device.into(), file: file.into(), plans, when: now() });
        format!("/Videos/{item}/hls/{key}/master.m3u8?MediaSourceId={file}&PlaySessionId={key}")
    }
    /// Over: nobody watches it any more. Only the device that asked for it may say so.
    pub fn stop(&self, device: &str, key: &str) {
        let over: Vec<_> = held(&self.asked).extract_if(.., |a| a.is(device, key)).map(|a| a.name()).collect();
        over.iter().for_each(|k| self.all.stop(k));
    }
    /// All that is made for a device that is no longer in the household.
    pub fn gone(&self, device: &str) {
        let over: Vec<_> = held(&self.asked).extract_if(.., |a| a.device == device).map(|a| a.name()).collect();
        over.iter().for_each(|k| self.all.stop(k));
        held(&self.flows).retain(|f| f.0 != device);
    }
    /// It is watched, also while the player lives on what it fetched before.
    pub fn touch(&self, device: &str, key: &str) {
        let l: Vec<_> = held(&self.asked).iter().filter(|a| a.is(device, key)).map(|a| a.name()).collect();
        l.iter().filter_map(|k| self.all.get(k)).for_each(|s| s.touch());
    }
    /// The film that was decided on, for the device that asked.
    pub(super) fn run<T>(&self, c: &Call, i: &Item, key: &str, what: impl FnOnce(&Run) -> Result<T, No>) -> Result<T, No> {
        let (name, file, plans) = {
            let l = held(&self.asked);
            let a = l.iter().find(|a| a.key == key && a.device == c.me.device).ok_or((404, "session"))?;
            (a.name(), a.file.clone(), a.plans.clone())
        };
        let f = which(i, &file, Some(&file))?;
        if f.id != file {
            return Err((404, "file").into());
        }
        what(&Run::of(self, (&c.x, i, &f), &plans, name)?)
    }

    // ---- for the admin

    pub fn state(&self) -> Value {
        let tools: Option<Tools> = self.all.tools();
        json!({
            "tools": tools.map(|t| json!({"version": t.version, "probe": t.ffprobe.is_some()})),
            "settings": self.all.settings(),
            "report": self.all.report(),
            "testing": self.testing.load(Ordering::SeqCst),
            "getting": {"on": self.getting.load(Ordering::SeqCst), "part": self.part.load(Ordering::SeqCst) as f64 / 1000., "words": *held(&self.failed)},
            // By the session of the app, without the number of its device.
            "going": self.all.all().into_iter().map(|g| lectusplay_library::convert::Going { key: g.key.split_once('/').map_or(g.key.clone(), |k| k.1.into()), ..g }).collect::<Vec<_>>(),
            "later": self.later.get().map(|l| l.doing()),
            "loads": self.loads.get().map(|l| l.everything()),
        })
    }
    /// What is not named stays as it is.
    pub(in crate::web) fn set(&self, new: &Value) -> Result<(), No> {
        let _one = held(&self.one);
        let mut v = serde_json::to_value(self.all.settings()).map_err(|_| (500, "disk"))?;
        for (k, x) in new.as_object().ok_or((400, "bad"))? {
            *v.get_mut(k).ok_or((400, "bad"))? = x.clone();
        }
        let s: Settings = serde_json::from_value(v).map_err(|_| (400, "bad"))?;
        // It becomes an argument of a program.
        if !s.device.is_empty() && !s.device.strip_prefix("/dev/dri/").is_some_and(|d| d.bytes().all(|b| b.is_ascii_alphanumeric())) {
            return Err((400, "bad").into());
        }
        std::fs::write(&self.file, serde_json::to_vec_pretty(&s).unwrap_or_default()).map_err(|_| (500, "disk"))?;
        self.all.set_settings(s);
        Ok(())
    }
    /// It takes some seconds; `state` says when it is over.
    pub fn test(self: &Arc<Self>) {
        self.alone(|c| &c.testing, |c| drop(c.all.test()));
    }
    /// Fetches ffmpeg.
    pub fn get(self: &Arc<Self>) {
        self.alone(
            |c| &c.getting,
            |c| {
                c.part.store(0, Ordering::SeqCst);
                held(&c.failed).clear();
                let on = |p: f32| c.part.store((p.clamp(0., 1.) * 1000.) as u32, Ordering::SeqCst);
                match fetch_tools(&c.all.tools_dir(), &on, &|| false) {
                    Ok(_) => drop(c.all.look_again()),
                    Err(w) => *held(&c.failed) = w,
                }
            },
        );
    }
    /// In its own thread, and only once at a time.
    fn alone(self: &Arc<Self>, on: fn(&Convert) -> &AtomicBool, what: impl FnOnce(&Convert) + Send + 'static) {
        if on(self).swap(true, Ordering::SeqCst) {
            return;
        }
        let c = self.clone();
        let made = std::thread::Builder::new().spawn(move || {
            what(&c);
            on(&c).store(false, Ordering::SeqCst);
        });
        if made.is_err() {
            on(self).store(false, Ordering::SeqCst);
        }
    }
}

/// Whether anything can be made for anybody.
pub fn can(home: &super::Home) -> bool {
    home.library.get().and_then(|s| s.convert().ok()).is_some_and(|v| v.all.tools().is_some())
}

/// What stands behind the address of every piece: it is asked for by the same person.
pub(super) fn after(c: &Call) -> String {
    let who = if c.q.get("userid").is_some() { format!("&userId={}", safe(&c.who)) } else { String::new() };
    format!("?ApiKey={}{who}", safe(&super::who::token(c.a, c.q)))
}

/// `/Videos/<id>/hls/<session>/...`: the lists and their pieces.
pub fn pieces(c: &Call, id: &str, key: &str, rest: &[&str]) -> Result<Reply, No> {
    let i = c.find(id)?;
    c.stock.convert()?.run(c, &i, key, |r| r.answer(rest, &after(c)))
}
/// The lists and pieces by their names; `after` is put behind every address in a list.
pub(super) fn part(s: &Arc<Session>, rest: &[&str], after: &str) -> Result<Reply, No> {
    let no = || No::Why(404, "path");
    let list = |text: String| Ok(Reply::Text { sort: LIST, text });
    let (s, name) = match rest {
        ["master.m3u8"] => return list(s.master_with(after)),
        ["words.m3u8"] => return list(s.words_list(after)),
        [name] => (s.clone(), *name),
        [n, name] => (s.size(n.parse().map_err(|_| no())?).ok_or_else(no)?, *name),
        _ => return Err(no()),
    };
    if name == "main.m3u8" {
        return list(s.playlist_with(after));
    }
    let said = |w: String| No::Said(503, w);
    let (n, end) = name.split_once('.').ok_or_else(no)?;
    if (n, end) == ("init", "mp4") {
        return Ok(piece(s.first().ok_or_else(no)?, "video/mp4"));
    }
    let n: u32 = n.parse().map_err(|_| no())?;
    match (end, s.plan().kind) {
        ("vtt", _) => Ok(Reply::Text { sort: "text/vtt; charset=utf-8", text: s.words(n).map_err(said)? }),
        ("m4s", Kind::Fmp4) => Ok(piece(s.piece(n).map_err(said)?, "video/mp4")),
        ("ts", Kind::Ts) => Ok(piece(s.piece(n).map_err(said)?, "video/mp2t")),
        _ => Err(no()),
    }
}
fn piece(path: PathBuf, sort: &str) -> Reply {
    Reply::File { path, sort: sort.into(), more: "Cache-Control: no-store\r\n".into(), tag: None }
}

/// The number of a subtitle, as the converter wants it: in the file, or a file beside it.
pub fn sub(x: &Index, i: &Item, f: &File, n: u32) -> Option<Sub> {
    match n.checked_sub(beside_from(f)) {
        None => Some(Sub::Inside(n)),
        Some(n) => {
            let b = f.beside.get(n as usize).filter(|b| !b.sound)?;
            x.shelf.beside(i, f, b).map(Sub::Beside)
        }
    }
}
/// The number a plan means, and how the device gets it.
pub fn how(s: &SubDo, asked: Option<u32>) -> Option<(u32, &'static str, &str)> {
    let n = asked?;
    match s {
        SubDo::None => None,
        SubDo::Inside(_) => Some((n, "Embed", "")),
        SubDo::Burn(_) => Some((n, "Encode", "")),
        SubDo::Beside(_, format) => Some((n, "External", format)),
    }
}

/// A subtitle in the form that was asked for, made once.
pub fn words(stock: &Stock, x: &Index, i: &Item, f: &File, n: u32, end: &str) -> Result<PathBuf, No> {
    let to = match end {
        "srt" | "subrip" => "srt",
        "vtt" | "webvtt" => "vtt",
        "ass" | "ssa" => "ass",
        "sup" | "pgssub" => "sup",
        _ => return Err((404, "subtitles").into()),
    };
    let v = stock.convert()?;
    let (path, index) = match sub(x, i, f, n).ok_or((404, "subtitles"))? {
        Sub::Inside(n) if f.inside.streams.iter().any(|s| s.index == n && s.what == lectusplay_library::convert::What::Subtitle) => (x.shelf.path(i, f).ok_or((404, "file"))?, n),
        Sub::Inside(_) => return Err((404, "subtitles").into()),
        Sub::Beside(p) => (p, 0),
    };
    let made = v.words.join(format!("{}-{}-{n}.{to}", f.id, f.changed));
    // One after the other: players ask for the same one several times.
    let _one = held(&v.one);
    if !made.is_file() {
        let tools = v.all.tools().ok_or((503, "ffmpeg"))?;
        std::fs::create_dir_all(&v.words).map_err(|_| (500, "disk"))?;
        subtitle(&tools, &path, index, to, &made).map_err(|w| No::Said(503, w))?;
    }
    Ok(made)
}
