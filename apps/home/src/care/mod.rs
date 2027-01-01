//! Looking after Home (docs/home.md, "Looking after it"): copies of everything, and what an admin wants to know. Not in the small Home of a phone or a TV.

mod back;
mod copies;
mod diary;
mod disks;
pub mod guests;
#[cfg(test)]
mod guests_tests;
mod help;
pub(in crate::web) mod hooks;
pub mod keys;
mod pack;
mod page;
mod tend;
#[cfg(test)]
mod tests;
pub mod watched;

use super::plugins::{self, Plugins};
use super::{Ask, Home, No, map, say, text, why, word};
use crate::keep::{hash, hex, now, random};
use crate::lock;
use copies::Set;
pub use copies::write_whole;
use diary::Diary;
use hooks::Hooks;
use pack::Bad;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::fs::{self, OpenOptions};
use std::io::{self, Seek, SeekFrom, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, Weak};
use std::time::{Duration, Instant};
use watched::{Play, Watched};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// An address for one file is good for so long.
const TICKET: Duration = Duration::from_secs(1800);
/// The largest copy that somebody brings, and how many come at a time.
const LARGEST: u64 = 4 << 30;
const AT_ONCE: usize = 4;
/// For the page of the admin.
const UNLOCKED: &str = "The copies in this folder are not locked, and the logins of your TV services are in them. Choose a folder only you can open. A copy you download gets a password.";
const HOUR: Duration = Duration::from_secs(3600);

enum Ticket {
    /// A copy that is fetched, once.
    Give(PathBuf, lock::Lock, String),
    /// One that is brought, piece by piece: where it lies until it is whole, how much there is, and how much it will be.
    Take(PathBuf, u64, u64),
}

pub struct Care {
    data: PathBuf,
    name: String,
    set: Mutex<Set>,
    /// Only one copy is made or put back at a time.
    one: Mutex<()>,
    /// By their hash.
    tickets: Mutex<HashMap<String, (Instant, Ticket)>>,
    /// Home has to start anew, with what was put back.
    again: AtomicBool,
    /// Why the last copy by itself was not made.
    failed: Mutex<Option<String>>,
    over: Mutex<bool>,
    bell: Condvar,
    pub watched: Watched,
    diary: Diary,
    hooks: Hooks,
    pub plugins: Plugins,
    disks: Mutex<disks::Said>,
    pub keys: keys::Keys,
    pub guests: guests::Guests,
    /// New titles that nobody was told of yet, and when the first and the last of them came.
    fresh: Mutex<(Vec<String>, Instant, Instant)>,
    /// Who is who, for messages.
    names: Mutex<BTreeMap<String, String>>,
    began: Instant,
    /// For tests: nothing waits for more to come.
    hurry: bool,
}

fn held<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}
fn no(code: u16, w: &'static str) -> No {
    No::Why(code, w)
}
fn sorry(w: &str, words: impl Into<String>) -> No {
    No::Problem(w.into(), words.into())
}
fn in_words(b: Bad) -> No {
    match b {
        Bad::Broken => sorry("broken", "This copy is damaged or not whole. Nothing was changed."),
        Bad::Newer(v) => {
            let of = if v.is_empty() { "a newer LectusPlay Home".into() } else { format!("LectusPlay Home {v}, which is newer than this one") };
            sorry("newer", format!("This copy is from {of}. Update this one first. Nothing was changed."))
        }
        Bad::Disk(e) => sorry("disk", format!("It could not be written: {}", e.trim_end_matches('.'))),
    }
}

/// Before anything else is open: ends a copy that is being put back, and makes one before the first start of another version. Only a folder that is left half way stops the start.
pub fn before(data: &Path, name: &str) -> io::Result<()> {
    match back::finish(data, name) {
        Ok(false) => {}
        Ok(true) => said(data, true),
        Err(e) if data.join("care/back").exists() => return Err(e),
        Err(e) => {
            eprintln!("The copy could not be put back: {e}");
            said(data, false);
        }
    }
    let at = data.join("care/version");
    let had = fs::read_to_string(&at).unwrap_or_default();
    if had.trim() == VERSION {
        return Ok(());
    }
    if fs::metadata(data.join("home.jsonl")).is_ok_and(|m| m.len() > 0)
        && let Err(e) = copies::make(data, &Set::load(data), "update", name, had.trim(), None, "")
    {
        // It is tried again at the next start.
        eprintln!("No copy could be made before the first start of this version: {e:?}");
        return Ok(());
    }
    if let Err(e) = copies::write_whole(&at, VERSION.as_bytes()) {
        eprintln!("The data cannot be written: {e}");
    }
    Ok(())
}
/// For those who look after the new start.
fn said(data: &Path, ok: bool) {
    let _ = copies::write_whole(&data.join("care/put-back.json"), json!({"at": now(), "ok": ok}).to_string().as_bytes());
}

impl Care {
    pub fn new(data: &Path, name: &str) -> Care {
        Care {
            data: data.into(),
            name: name.into(),
            set: Mutex::new(Set::load(data)),
            one: Mutex::default(),
            tickets: Mutex::default(),
            again: AtomicBool::new(false),
            failed: Mutex::default(),
            over: Mutex::new(false),
            bell: Condvar::new(),
            watched: Watched::open(data),
            diary: Diary::open(data),
            hooks: Hooks::open(data),
            plugins: Plugins::open(data),
            disks: Mutex::default(),
            keys: keys::Keys::open(data),
            guests: guests::Guests::open(data),
            fresh: Mutex::new((vec![], Instant::now(), Instant::now())),
            names: Mutex::default(),
            began: Instant::now(),
            hurry: std::env::var("HOME_HURRY").is_ok(),
        }
    }
    /// Whether Home should stop and start anew.
    pub fn again(&self) -> bool {
        self.again.load(Ordering::SeqCst)
    }
    pub fn end(&self) {
        *held(&self.over) = true;
        self.bell.notify_all();
        self.hooks.end();
        self.plugins.end();
        self.watched.end();
        // What was on its way comes to nothing.
        for (_, t) in held(&self.tickets).drain() {
            if let (_, Ticket::Take(p, ..)) = t {
                let _ = fs::remove_file(p);
            }
        }
    }

    /// For the list of what happened, and for those who want a message about it.
    pub fn happened(&self, what: &str, with: Value) {
        let Value::Object(mut with) = with else { return };
        for (k, v) in &mut with {
            if let (true, Value::String(s)) = (!matches!(k.as_str(), "name" | "title" | "person"), &v) {
                *v = diary::clean(s).into();
            }
        }
        self.diary.add(what, &with);
        self.plugins.tell(what, &with);
        if let Some(event) = hooks::event_of(what) {
            let words = diary::say(what, &with);
            self.hooks.tell(hooks::Message { id: hex(&random::<8>()), event: event.into(), at: now(), home: self.name.clone(), words, with });
        }
    }
    /// A player says what it does, or with nothing that it ended.
    pub fn plays(&self, home: &Home, device: &str, p: Option<Play>) {
        let name = || home.name_of(device);
        match p {
            Some(mut p) => {
                if p.who.is_empty() {
                    p.who = home.keep.admin();
                }
                if self.watched.plays(device, &p, now()) {
                    self.plays_or_stops("plays", &p, &name());
                }
            }
            None => {
                if let Some(p) = self.watched.stops(device, now()) {
                    self.plays_or_stops("stops", &p, &name());
                }
            }
        }
    }

    fn copy(&self, home: &Home, why: &str, spare: &str) -> Result<String, Bad> {
        let set = held(&self.set).clone();
        copies::make(&self.data, &set, why, &self.name, VERSION, Some(&home.keep), spare)
    }
    fn folder(&self) -> PathBuf {
        held(&self.set).at(&self.data)
    }

    fn state(&self) -> Value {
        let set = held(&self.set).clone();
        let folder = set.at(&self.data);
        let back: Value = fs::read(self.data.join("care/put-back.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        json!({"copies": copies::list(&folder), "weekly": set.weekly, "folder": set.folder, "at": folder.to_string_lossy(), "there": set.folder.is_empty() || folder.is_dir(),
            "locked": false, "words": UNLOCKED, "last": copies::last(&folder), "problem": *held(&self.failed), "put_back": back})
    }

    fn put_back(&self, home: &Home, id: &str) -> Result<Value, No> {
        let _one = held(&self.one);
        if self.again() {
            return Err(no(409, "busy"));
        }
        let at = copies::find(&self.folder(), id).ok_or(no(404, "copy"))?;
        back::stage(&self.data, &at).map_err(in_words)?;
        self.copy(home, "back", id).map_err(|e| match e {
            Bad::Disk(e) => sorry("disk", format!("No copy of today could be made, so nothing was changed: {e}")),
            _ => sorry("disk", "No copy of today could be made, so nothing was changed."),
        })?;
        back::decide(&self.data).map_err(|e| in_words(Bad::Disk(e.to_string())))?;
        self.again.store(true, Ordering::SeqCst);
        self.bell.notify_all();
        Ok(json!({"again": true}))
    }

    fn ticket(&self, t: Ticket) -> Result<String, No> {
        let mut l = held(&self.tickets);
        l.retain(|_, (made, t)| {
            let good = made.elapsed() < TICKET;
            if let (false, Ticket::Take(p, ..)) = (good, t) {
                let _ = fs::remove_file(p);
            }
            good
        });
        if l.len() >= AT_ONCE {
            return Err(no(429, "many"));
        }
        let key = hex(&random::<32>());
        l.insert(hash(&key), (Instant::now(), t));
        Ok(key)
    }

    fn begin_to_take(&self, bytes: i64) -> Result<Value, No> {
        let bytes = u64::try_from(bytes).ok().filter(|b| (1..=LARGEST).contains(b)).ok_or(no(400, "bad"))?;
        let at = self.data.join("care").join(format!("brought-{}.part", hex(&random::<8>())));
        fs::create_dir_all(self.data.join("care")).and_then(|()| pack::new_file(&at)).map_err(|e| in_words(Bad::Disk(e.to_string())))?;
        let key = self.ticket(Ticket::Take(at.clone(), 0, bytes)).inspect_err(|_| drop(fs::remove_file(&at)))?;
        Ok(json!({"at": format!("/v1/care/bring/{key}"), "ticket": key}))
    }
    fn taken(&self, key: &str, password: &str) -> Result<Value, No> {
        let (made, t) = held(&self.tickets).remove(&hash(key)).ok_or(no(404, "ticket"))?;
        let Ticket::Take(at, got, all) = t else { return Err(no(404, "ticket")) };
        if got < all {
            held(&self.tickets).insert(hash(key), (made, Ticket::Take(at, got, all)));
            return Err(no(409, "more"));
        }
        let open = at.with_extension("open");
        let r = self.unlocked(&at, &open, password).and_then(|p| {
            let _one = held(&self.one);
            copies::bring(&self.data, &held(&self.set).clone(), if p { &open } else { &at }).map_err(in_words)
        });
        let _ = fs::remove_file(&open);
        // A wrong password can be put right without bringing it all again.
        if matches!(&r, Err(No::Problem(w, _)) if w == "password") {
            held(&self.tickets).insert(hash(key), (made, Ticket::Take(at, got, all)));
        } else {
            let _ = fs::remove_file(&at);
        }
        let id = r?;
        self.happened("copy_brought", json!({}));
        copies::list(&self.folder()).into_iter().find(|c| c["id"] == *id).ok_or(no(404, "copy"))
    }
    /// True when it was locked and is open now.
    fn unlocked(&self, at: &Path, open: &Path, password: &str) -> Result<bool, No> {
        let disk = |e: io::Error| in_words(Bad::Disk(e.to_string()));
        let mut f = fs::File::open(at).map_err(disk)?;
        let mut mark = vec![0; lock::MARK.len()];
        let locked = io::Read::read_exact(&mut f, &mut mark).is_ok() && mark == lock::MARK;
        if !locked {
            return Ok(false);
        }
        if password.is_empty() {
            return Err(sorry("password", "This copy has a password."));
        }
        f.seek(SeekFrom::Start(0)).map_err(disk)?;
        let mut to = io::BufWriter::new(pack::new_file(open).map_err(disk)?);
        lock::open(password, &mut f, &mut to).map_err(|e| match e {
            lock::No::Password => sorry("password", "That is not the password of this copy."),
            lock::No::Broken => in_words(Bad::Broken),
            lock::No::Disk(e) => in_words(Bad::Disk(e)),
        })?;
        to.flush().map_err(disk)?;
        Ok(true)
    }
}

/// The devices of keys and links whose makers are not here, or no admins, any more: those end.
pub(super) fn ended(home: &Home) -> Vec<String> {
    guests::tidy(home);
    keys::tidy(home)
}

/// `/v1/care/…` for an admin; `rest` is what stands behind it.
pub(super) fn answer(home: &Home, admin: bool, by: &str, method: &str, rest: &str, query: &str, body: &Value) -> Result<Value, No> {
    if !admin {
        return Err(no(403, "own"));
    }
    let c = &home.care;
    let word = |k: &str| body[k].as_str().unwrap_or("");
    match (method, rest.split('/').filter(|p| !p.is_empty()).collect::<Vec<_>>().as_slice()) {
        ("GET", []) => Ok(json!({"name": c.name, "version": VERSION, "since": crate::keep::now() - c.began.elapsed().as_millis() as i64})),
        (_, ["watched"]) => tend::answer(home, method, query, body),
        ("GET", ["log"]) => {
            let part = |k: &str| super::part_of(query, k).unwrap_or("");
            Ok(c.diary.list(part("kind"), part("before").parse().unwrap_or(i64::MAX), part("count").parse().unwrap_or(100usize).clamp(1, 500)))
        }
        ("GET", ["help"]) => Ok(c.help(home)),
        ("GET", ["disks"]) => Ok(disks::answer(home)),
        (_, ["keys", rest @ ..]) => {
            let (told, gone) = keys::answer(c, by, method, rest, body)?;
            if let Some(device) = gone {
                super::media::gone(home, &device);
            }
            Ok(told)
        }
        (_, ["hooks", rest @ ..]) => c.hooks.answer(method, rest, body, &c.name),
        ("GET", ["copies"]) => Ok(c.state()),
        ("POST", ["copies"]) => {
            let _one = held(&c.one);
            c.copy(home, "hand", "").map_err(in_words)?;
            c.happened("copied", json!({"why": "hand"}));
            *held(&c.failed) = None;
            Ok(c.state())
        }
        ("PUT", ["copies"]) => {
            let mut set = held(&c.set).clone();
            if let Some(w) = body["weekly"].as_bool() {
                set.weekly = w;
            }
            if let Some(f) = body["folder"].as_str() {
                copies::fits(&c.data, f.trim()).map_err(|w| sorry("folder", w))?;
                set.folder = f.trim().into();
            }
            set.save(&c.data).map_err(|e| in_words(Bad::Disk(e.to_string())))?;
            *held(&c.set) = set;
            *held(&c.failed) = None;
            c.bell.notify_all();
            Ok(c.state())
        }
        ("POST", ["copies", id, "back"]) => c.put_back(home, id),
        ("DELETE", ["copies", id]) => {
            let _one = held(&c.one);
            fs::remove_file(copies::find(&c.folder(), id).ok_or(no(404, "copy"))?).map_err(|e| in_words(Bad::Disk(e.to_string())))?;
            Ok(c.state())
        }
        ("POST", ["copies", id, "file"]) => {
            let at = copies::find(&c.folder(), id).ok_or(no(404, "copy"))?;
            let made = pack::about(&at).map_err(in_words)?.made;
            if word("password").chars().count() < lock::SHORT {
                return Err(sorry("short", format!("The password needs at least {} characters.", lock::SHORT)));
            }
            let l = lock::Lock::new(word("password")).ok_or(no(500, "disk"))?;
            let day = jiff::Timestamp::from_millisecond(made).unwrap_or_default().to_zoned(jiff::tz::TimeZone::system()).date();
            let name = format!("LectusPlay {day}.lectusplay");
            let bytes = lock::Lock::size(fs::metadata(&at).map_or(0, |m| m.len()));
            let key = c.ticket(Ticket::Give(at, l, name.clone()))?;
            c.happened("copy_taken", json!({}));
            Ok(json!({"at": format!("/v1/care/file/{key}"), "name": name, "bytes": bytes}))
        }
        ("POST", ["bring"]) => c.begin_to_take(body["bytes"].as_i64().unwrap_or(0)),
        ("POST", ["bring", key]) => c.taken(key, word("password")),
        _ => Err(no(404, "path")),
    }
}

/// `POST /v1/playing`: what a LectusPlay app plays, about every half a minute and when it is paused; without a name it ended. `signed` is who signed in there.
pub(super) fn told(home: &Home, device: &str, signed: &str, b: &Value) -> Result<(), No> {
    let word = |k: &str| b[k].as_str().unwrap_or("").chars().filter(|c| !c.is_control()).take(200).collect::<String>().trim().to_string();
    let secs = |k: &str| b[k].as_f64().unwrap_or(0.0).clamp(0.0, 1e7) as i64;
    let who = match word("who") {
        _ if !signed.is_empty() && !home.keep.is_admin(signed) => signed.into(),
        w if !w.is_empty() => w,
        _ if !signed.is_empty() => signed.into(),
        _ => home.keep.admin(),
    };
    if !home.keep.is_here(&who) {
        return Err(no(400, "bad"));
    }
    let (season, episode) = (b["season"].as_i64(), b["episode"].as_i64());
    let number = season.zip(episode).map_or(String::new(), |(s, e)| format!("{s}x{e}"));
    let sub = season.zip(episode).map_or(word("sub"), |(s, e)| format!("S{s} E{e} {}", word("sub")).trim_end().into());
    let way = Some(word("way")).filter(|w| matches!(w.as_str(), "direct" | "sound" | "converted")).unwrap_or_default();
    let p = Play { who, name: word("name"), sub, number, live: b["live"] == true, way, at: secs("at"), length: secs("length"), paused: b["paused"] == true };
    home.care.plays(home, device, Some(p).filter(|p| !p.name.is_empty()));
    Ok(())
}

/// Whoever comes with a key or as a guest is asked here once, before anything else, whether it may do that. Nothing when it may, or is somebody else.
fn refused(home: &Home, a: &Ask) -> Option<No> {
    let t = super::media::token(a);
    let may = match home.care.keys.of(&t) {
        Some(k) => k.may(&a.method, &a.path),
        None => home.care.guests.with(&t).is_none() || guests::may(&a.method, &a.path),
    };
    (!may).then_some(no(403, "right"))
}
/// The page behind a link, and what it asks.
fn guest(s: &mut TcpStream, home: &Home, a: &Ask) -> Option<io::Result<()>> {
    let (get, with) = (matches!(a.method.as_str(), "GET" | "HEAD"), a.method != "HEAD");
    if a.path == "/g" && get {
        let nonce = hex(&random::<16>());
        return Some(say(s, 200, "text/html; charset=utf-8", &page::policy(&nonce), &page::guest(&nonce), with));
    }
    let rest = a.path.strip_prefix("/v1/guest").filter(|r| r.is_empty() || r.starts_with('/'))?.trim_start_matches('/');
    let told = (|| {
        let body = || if a.body.is_empty() { Ok(Value::Null) } else { serde_json::from_slice(&a.body).map_err(|_| no(400, "bad")) };
        if (a.method.as_str(), rest) == ("POST", "") {
            return guests::enter(home, &body()?).map(Ok);
        }
        let g = home.care.guests.with(&super::media::token(a)).ok_or(no(401, "token"))?;
        if let (Some((item, look)), true) = (rest.strip_prefix("picture/").and_then(|r| r.split_once('/')), get) {
            return super::media::guest::picture(home, &g.who, item, look).map(Err);
        }
        guests::ask(home, &g, a.to, if get { "GET" } else { &a.method }, rest, &a.query, &body()?).map(Ok)
    })();
    let json = "application/json; charset=utf-8";
    Some(match told {
        Ok(Ok(j)) => say(s, 200, json, "", &j.to_string(), with),
        Ok(Err(p)) => super::file(s, home, &p.path, p.kind, "Cache-Control: private, max-age=86400\r\n", &a.range, with),
        Err(No::Why(code, w)) => say(s, code, json, "", &why(w), with),
        Err(No::Said(code, w)) => say(s, code, json, "", &why(&w), with),
        Err(_) => say(s, 400, json, "", &why("bad"), with),
    })
}
/// The description of all calls (docs/api.yaml).
const API: &str = include_str!("../../../../docs/api.yaml");

/// The file itself, there and back: the address is the key, as a browser that saves a file sends nothing else.
pub(super) fn talk(s: &mut TcpStream, home: &Home, a: &Ask) -> Option<io::Result<()>> {
    let json = "application/json; charset=utf-8";
    let c = &home.care;
    if let Some(No::Why(code, w)) = refused(home, a) {
        return Some(say(s, code, json, "", &why(w), a.method != "HEAD"));
    }
    if a.path == "/v1/openapi" && matches!(a.method.as_str(), "GET" | "HEAD") {
        return Some(say(s, 200, "application/yaml; charset=utf-8", "", API, a.method != "HEAD"));
    }
    if let Some(r) = guest(s, home, a) {
        return Some(r);
    }
    if let (Some(key), "GET") = (a.path.strip_prefix("/v1/care/file/"), a.method.as_str()) {
        let mut l = held(&c.tickets);
        let good = matches!(l.get(&hash(key)), Some((t, Ticket::Give(..))) if t.elapsed() < TICKET);
        let Some((_, Ticket::Give(at, lock, name))) = good.then(|| l.remove(&hash(key))).flatten() else { return Some(say(s, 404, json, "", &why("ticket"), true)) };
        drop(l);
        let Ok(mut f) = fs::File::open(at) else { return Some(say(s, 404, json, "", &why("copy"), true)) };
        let size = lock::Lock::size(f.metadata().map_or(0, |m| m.len()));
        let head = format!(
            "HTTP/1.1 200 {}\r\nContent-Type: application/octet-stream\r\nContent-Length: {size}\r\nContent-Disposition: attachment; filename=\"{name}\"\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n",
            word(200)
        );
        return Some(s.write_all(head.as_bytes()).and_then(|()| lock.lock(&mut f, &mut io::BufWriter::with_capacity(256 << 10, s))));
    }
    let (Some(key), "PUT") = (a.path.strip_prefix("/v1/care/bring/"), a.method.as_str()) else { return None };
    let mut l = held(&c.tickets);
    let Some((t, Ticket::Take(at, got, all))) = l.get_mut(&hash(key)).filter(|x| x.0.elapsed() < TICKET) else { return Some(say(s, 404, json, "", &why("ticket"), true)) };
    let told = |s: &mut TcpStream, code, got: u64| Some(say(s, code, json, "", &map([("got", crate::records::number(got))]).text(), true));
    let from = super::part_of(&a.query, "from").and_then(|n| n.parse().ok()).unwrap_or(0u64);
    // Whoever lost an answer hears where it goes on.
    if from != *got || got.saturating_add(a.body.len() as u64) > *all {
        return told(s, 409, *got);
    }
    let r = OpenOptions::new().write(true).open(at).and_then(|mut f| {
        f.seek(SeekFrom::Start(from))?;
        f.write_all(&a.body)
    });
    if let Err(e) = r {
        return Some(say(s, 400, json, "", &map([("why", text("disk")), ("words", text(&format!("It could not be written: {e}")))]).text(), true));
    }
    *got += a.body.len() as u64;
    *t = Instant::now();
    let got = *got;
    drop(l);
    told(s, 200, got)
}

impl Home {
    /// Whether this device is in the household, or a key that stands in the place of one.
    pub(super) fn is_in(&self, device: &str) -> bool {
        let there = self.keep.all().devices.contains_key(device);
        there || self.care.keys.name(device).or_else(|| self.care.guests.name(device)).is_some()
    }
    pub(super) fn name_of(&self, device: &str) -> String {
        let l = self.keep.devices();
        l.into_iter().find(|d| d.0 == device).map(|d| d.1.name).or_else(|| self.care.keys.name(device)).or_else(|| self.care.guests.name(device)).unwrap_or_default()
    }
}

impl Care {
    /// What was done before anybody could hear of it.
    fn started(&self) {
        let told = self.data.join("care/told");
        let was = fs::read_to_string(&told).unwrap_or_default();
        self.happened(if was.is_empty() || was == VERSION { "started" } else { "updated" }, json!({"version": VERSION}));
        if was != VERSION {
            let _ = copies::write_whole(&told, VERSION.as_bytes());
        }
        let at = self.data.join("care/put-back.json");
        let mut j: Value = fs::read(&at).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        if j["ok"].is_boolean() && j["said"] != true {
            self.happened(if j["ok"] == true { "put_back" } else { "put_back_failed" }, json!({}));
            j["said"] = true.into();
            let _ = copies::write_whole(&at, j.to_string().as_bytes());
        }
    }
}

/// Threads for what has to be done by itself.
pub fn begin(home: &Arc<Home>, port: u16) {
    // What a kill left there.
    for e in fs::read_dir(home.care.data.join("care")).into_iter().flatten().flatten() {
        if e.file_name().to_str().is_some_and(|n| n.starts_with("brought-") || n.ends_with(".part")) {
            let _ = fs::remove_file(e.path()).or_else(|_| fs::remove_dir_all(e.path()));
        }
    }
    home.care.started();
    let (h, eyes) = (Arc::downgrade(home), tend::Eyes::open(home));
    let _ = std::thread::Builder::new().name("tends".into()).spawn(move || tend::run(&h, eyes));
    let h = home.clone();
    let _ = std::thread::Builder::new().name("hooks".into()).spawn(move || h.care.hooks.run(&|name, error| h.care.happened("hook_failed", json!({"name": name, "error": error}))));
    plugins::begin(home);
    let h = Arc::downgrade(home);
    let r = std::thread::Builder::new().name("care".into()).spawn(move || run(&h, port));
    if let Err(e) = r {
        eprintln!("Nothing is looked after by itself: {e}");
    }
}
fn run(home: &Weak<Home>, port: u16) {
    let mut tried: Option<Instant> = None;
    loop {
        let Some(h) = home.upgrade() else { return };
        let c = &h.care;
        if c.again() {
            // The answer goes out first.
            std::thread::sleep(Duration::from_millis(300));
            super::knock(port);
            return;
        }
        if *held(&c.over) {
            return;
        }
        if tried.is_none_or(|t| t.elapsed() > HOUR) && weekly(&h) {
            tried = Some(Instant::now());
        }
        let over = held(&c.over);
        if !*over && !c.again() {
            // Home itself is let go meanwhile only by `end`, which rings.
            drop(c.bell.wait_timeout(over, Duration::from_secs(60)));
        }
    }
}
/// Makes the copy of the week when it is time. True when it could not be made.
fn weekly(h: &Home) -> bool {
    let c = &h.care;
    let set = held(&c.set).clone();
    if !set.weekly || h.keep.is_new() || !copies::is_due(&jiff::Zoned::now(), copies::last(&set.at(&c.data))) {
        return false;
    }
    let _one = held(&c.one);
    let r = c.copy(h, "week", "");
    let error = r.err().map(|e| match e {
        Bad::Disk(e) => e,
        _ => "What was written could not be read again.".into(),
    });
    match &error {
        None => c.happened("copied", json!({"why": "week"})),
        // Not once more each hour.
        Some(e) if held(&c.failed).as_ref() != Some(e) => c.happened("copy_failed", json!({"error": e})),
        _ => {}
    }
    let bad = error.is_some();
    *held(&c.failed) = error;
    bad
}
