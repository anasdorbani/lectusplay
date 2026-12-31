//! `/v1/recordings`: TV recorded by Home. The work and the calls are in apps/home/record; here is what it has to know of people, of the library and of who watches, and what the library learns of it.

use super::ask::Q;
use super::often::Often;
use super::query::inside;
use super::shelf::{Index, fold};
use super::who::Me;
use super::{Ask, Home, No};
use crate::records::{Json, map, text};
use crate::web::watch::{limit, services, stream};
use lectusplay_library::know::Sort;
use lectusplay_library::{File, FolderKind, Item, Library, Mark};
use lectusplay_record::{Airing, By, Event, Recorder, Recording, Service, Setup, State, find_tools};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::time::{Duration, Instant};

/// Films with their year and episodes with their numbers, by the name in small letters.
type Had = HashSet<(String, i32, i32)>;

struct Here {
    home: Weak<Home>,
    /// What the library had when its shelf had this number.
    had: Mutex<Option<(u64, Arc<Had>)>>,
}

/// What waiting apps hear of recordings.
pub struct News {
    /// Goes up with every change. It begins with the time, so that no app takes the number of an earlier Home for this one.
    mark: AtomicU64,
    /// Recordings that need a screen in a minute, and until when that is news.
    needs: Mutex<Vec<(Instant, String, Airing)>>,
}
impl Default for News {
    fn default() -> News {
        News { mark: AtomicU64::new(crate::keep::now().max(0) as u64), needs: Mutex::default() }
    }
}
impl News {
    pub fn mark(&self) -> u64 {
        self.mark.load(Ordering::SeqCst)
    }
    fn is(&self, home: &Home) {
        self.mark.fetch_add(1, Ordering::SeqCst);
        home.keep.tell();
    }
    /// `[{"id","sid","title","words"}]` for whoever watches there. A programme that is not for them has no name, but it needs the screen all the same.
    pub fn needs(&self, home: &Home, who: &str) -> Json {
        let who = if who.is_empty() { home.keep.admin() } else { who.into() };
        let l: Vec<_> = {
            let mut l = held(&self.needs);
            l.retain(|n| n.0 > Instant::now());
            l.clone()
        };
        let one = |(_, id, a): (Instant, String, Airing)| {
            let title = if home.taped.get().is_some_and(|r| r.may_see(&who, &a)) { a.title } else { String::new() };
            let what = if title.is_empty() { "Something".into() } else { format!("“{title}”") };
            map([("id", text(&id)), ("sid", text(&a.sid)), ("title", text(&title)), ("words", text(&format!("{what} is recorded in a minute, and needs this screen.")))])
        };
        Json::List(l.into_iter().map(one).collect())
    }
}

fn held<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// `data` is the data folder.
pub fn open(home: &Arc<Home>, data: &Path) {
    let me = Here { home: Arc::downgrade(home), had: Mutex::default() };
    match Recorder::open(Setup::new(data, find_tools(&data.join("tools"))), Box::new(me)) {
        Ok(r) => drop(home.taped.set(r)),
        Err(e) => eprintln!("Nothing can be recorded: {e}"),
    }
    // Also what changed before this thread runs.
    let mut since = home.keep.newer(u64::MAX, &mut |_, _, _| {});
    let h = Arc::downgrade(home);
    let hear = move || {
        if let Some(home) = h.upgrade() {
            super::again(&home);
        }
        while let Some(home) = h.upgrade() {
            if !home.keep.waits_for(since, Duration::from_secs(5)) {
                return;
            }
            let mut other = false;
            since = home.keep.newer(since, &mut |k, _, _| other |= ["service|", "chan|", "limit|", "person|", "rule|"].iter().any(|s| k.starts_with(s)));
            if other {
                super::again(&home);
            }
            if let Some(r) = home.taped.get().filter(|_| other) {
                r.services_changed();
            }
        }
    };
    let _ = std::thread::Builder::new().name("taped".into()).stack_size(256 << 10).spawn(hear);
    // A Home that ended in the middle of it.
    look(home);
}

pub fn is_it(path: &str) -> bool {
    path.strip_prefix("/v1/recordings").is_some_and(|r| r.is_empty() || r.starts_with('/'))
}
/// For a device. One of the whole home may say who asks, as in `/media`.
pub fn answer(home: &Home, a: &Ask, body: &Value) -> Result<Value, No> {
    let q = Q::of(&a.query);
    let me = Me::of(home, a, &q).filter(|m| !m.device.is_empty() && m.app.is_empty()).ok_or((401, "token"))?;
    let who = me.named(home, &q)?;
    ask(home, &who, me.key || home.keep.rules(&me.device), &a.method, &a.path, body)
}
/// `who` is "" when nobody was named, `rules` whether this device may do everything.
pub fn ask(home: &Home, who: &str, rules: bool, method: &str, path: &str, body: &Value) -> Result<Value, No> {
    let r = home.taped.get().ok_or((404, "path"))?;
    let who = if who.is_empty() { home.keep.admin() } else { who.into() };
    let by = By { admin: rules && home.keep.is_admin(&who), who };
    let (code, mut v) = r.answer(&by, if method == "HEAD" { "GET" } else { method }, path, body);
    if code == 200 {
        items(home, r, &mut v);
        if path == "/v1/recordings" && v["recordings"].is_array() {
            v["needs"] = serde_json::from_str(&home.taped_news.needs(home, &by.who).text()).unwrap_or_default();
        }
        return Ok(v);
    }
    let why = ["record", "own", "path", "channel", "over", "room", "folder"].into_iter().find(|w| v["why"] == *w).unwrap_or("bad");
    Err((code, why).into())
}

/// Under which number the library plays a recording, for those it has.
fn items(home: &Home, r: &Recorder, v: &mut Value) {
    let (Some(l), Some(s)) = (v.get_mut("recordings").and_then(Value::as_array_mut), home.library.get()) else { return };
    let x = s.now();
    let at: HashMap<_, _> = r.recordings().iter().filter(|t| !t.file.is_empty()).filter_map(|t| Some((place(&x, &t.file)?, t.id.clone()))).collect();
    let mut of = HashMap::new();
    for i in x.shelf.items.iter().filter(|_| !at.is_empty()) {
        for f in &i.files {
            if let Some(id) = at.get(&(i.folder_of(f), f.way.clone())) {
                of.insert(id.as_str(), &i.id);
            }
        }
    }
    for one in l {
        if let Some(i) = one["id"].as_str().and_then(|id| of.get(id)) {
            one["item"] = Value::from(i.as_str());
        }
    }
}

// ---- what somebody may see

/// Whether somebody may have a channel with this programme: by services, categories and age, as the apps have it (docs/home.md, "Admin").
fn may(home: &Home, who: &str, a: &Airing, group: &str, adult: bool) -> bool {
    let (l, _) = limit(&home.keep, who);
    if l.is_empty() {
        return true;
    }
    let Some(l) = Json::read(&l) else { return false };
    let has = |j: &Json, k: &str, x: &str| j.list(k).iter().any(|t| matches!(t, Json::Text(t) if t == x));
    if matches!(l.get("services"), Some(Json::List(_))) && !has(&l, "services", &a.sid) {
        return false;
    }
    if let Some(g) = l.get("groups").and_then(|g| g.get(&format!("{}:0", a.sid)))
        && has(g, "ids", group) != (g.str("mode") == "only")
    {
        return false;
    }
    // Without an age it counts like a film without one.
    let known_only = l.get("unrated") == Some(&Json::Bool(false));
    l.int("age").is_none_or(|most| !(adult && most < 18) && a.age.map_or(!known_only, |x| x as i64 <= most))
}

/// The recordings that are not for somebody, as the folder and the way of their files: a channel that is hidden from a child stays so in the library.
pub fn hidden(home: &Home, who: &str) -> HashMap<String, HashSet<String>> {
    let mut o: HashMap<String, HashSet<String>> = HashMap::new();
    let (Some(r), Some(s)) = (home.taped.get(), home.library.get()) else { return o };
    let x = s.now();
    for t in r.recordings().iter().filter(|t| !t.file.is_empty() && !r.may_see(who, &t.airing)) {
        if let Some((folder, way)) = place(&x, &t.file) {
            o.entry(folder.into()).or_default().insert(way);
        }
    }
    o
}
/// The folder of the library that a file lies in, and where in it.
fn place<'a>(x: &'a Index, file: &str) -> Option<(&'a str, String)> {
    let of = x.shelf.folders.iter().filter_map(|f| Some((f, Path::new(file).strip_prefix(&f.path).ok()?))).max_by_key(|f| f.0.path.len())?;
    Some((&of.0.id, of.1.to_str()?.replace('\\', "/")))
}
fn found<'a>(x: &'a Index, file: &str) -> Option<(&'a Arc<Item>, &'a File)> {
    let (folder, way) = place(x, file)?;
    x.shelf.items.iter().find_map(|i| Some((i, i.files.iter().find(|f| f.way == way && i.folder_of(f) == folder)?)))
}

// ---- the library

fn library(home: &Home) -> Option<Arc<Library>> {
    home.library.get()?.library()
}
/// The folder of recordings belongs to the library as soon as there is one. Whoever takes it out there means it.
fn look(home: &Home) {
    let (Some(l), Some(r)) = (library(home), home.taped.get()) else { return };
    let (at, own) = (r.folder(), home.apps.with_file_name("record").join("shown"));
    let Some(path) = at.to_str().filter(|_| at.is_dir()) else { return };
    let of = |l: &Library| l.folders().into_iter().filter(|f| at.starts_with(&f.path)).max_by_key(|f| f.path.len());
    if let Some(f) = of(&l) {
        l.scan(Some(&f.id), false);
    } else if r.recordings().iter().any(|t| t.state == State::Done) && std::fs::read_to_string(&own).unwrap_or_default() != path {
        match l.add_folder("Recordings", path, FolderKind::Mixed) {
            Ok(_) => drop(std::fs::write(own, path)),
            Err(e) => eprintln!("The recordings are not in the library: {e}"),
        }
    }
}
/// There is a new shelf: the adverts of a recording that is on it now become marks of its file.
pub fn marks(home: &Arc<Home>, often: &Arc<Often>) {
    let there = Arc::downgrade(home);
    let h = there.clone();
    let run = move || {
        let Some(home) = h.upgrade() else { return };
        let (Some(l), Some(r), Some(s)) = (library(&home), home.taped.get(), home.library.get()) else { return };
        let x = s.now();
        for t in r.recordings().iter().filter(|t| t.state == State::Done && !t.marks.is_empty()) {
            let Some((_, f)) = found(&x, &t.file).filter(|(_, f)| f.inside.ms > 0 && !f.marks.iter().any(|m| m.what == "advert")) else { continue };
            let adverts = t.marks.iter().filter(|m| m.kind == "advert" && m.from < m.to && m.from < f.inside.ms);
            let mut all: Vec<Mark> = adverts.map(|m| Mark { what: "advert".into(), from: m.from, to: m.to, by: "found".into() }).collect();
            if !all.is_empty() {
                all.extend(f.marks.iter().filter(|m| m.by == "found").cloned());
                let _ = l.set_marks(&f.id, all);
            }
        }
    };
    often.soon("marks", move || there.strong_count() > 0, run);
}

impl Here {
    /// Names and numbers of what is in the library. What was recorded does not count: a bad recording is made again.
    fn had(&self, home: &Home) -> Option<Arc<Had>> {
        let (r, x) = (home.taped.get()?, home.library.get()?.now());
        let mut had = held(&self.had);
        if let Some((_, l)) = had.as_ref().filter(|h| h.0 == x.shelf.rev) {
            return Some(l.clone());
        }
        let own = r.folder();
        let mut l = Had::new();
        for i in x.shelf.items.iter().filter(|i| i.files.iter().any(|f| x.shelf.path(i, f).is_some_and(|p| !p.starts_with(&own)))) {
            let of = match (i.sort, i.facts.year, i.facts.season, i.facts.number) {
                (Sort::Movie, Some(y), ..) => (i, y, -1),
                (Sort::Episode, _, Some(s), Some(n)) => match x.show(i) {
                    Some(show) => (show, s, n),
                    None => continue,
                },
                _ => continue,
            };
            for name in [Some(of.0.name()), of.0.facts.original.as_deref()].into_iter().flatten() {
                l.insert((fold(name.trim()), of.1, of.2));
            }
        }
        let l = Arc::new(l);
        *had = Some((x.shelf.rev, l.clone()));
        Some(l)
    }
}
impl lectusplay_record::Home for Here {
    fn services(&self) -> Vec<Service> {
        let Some(h) = self.home.upgrade() else { return vec![] };
        let tv = |v: &str| Json::read(v).is_some_and(|j| matches!(j.str("type"), "xtream" | "m3u") && j.get("on") != Some(&Json::Bool(false)));
        services(&h.keep).into_iter().filter(|s| tv(&s.record)).map(|s| Service { sid: s.sid, record: s.record }).collect()
    }
    fn channels(&self) -> Vec<(String, String)> {
        let mut l = vec![];
        if let Some(h) = self.home.upgrade() {
            h.keep.newer(0, &mut |k, _, v| l.extend(v.filter(|_| k.starts_with("chan|")).map(|v| (k.to_string(), v.to_string()))));
        }
        l
    }
    fn may_record(&self, who: &str) -> bool {
        let Some(h) = self.home.upgrade() else { return false };
        let (l, kids) = limit(&h.keep, who);
        // A child without limits of its own has those a child begins with.
        if h.keep.value(&format!("limit|{who}")).is_none() {
            return !kids;
        }
        l.is_empty() || Json::read(&l).is_some_and(|l| l.get("record") != Some(&Json::Bool(false)))
    }
    fn may_see(&self, who: &str, a: &Airing, group: &str, adult: bool) -> bool {
        self.home.upgrade().is_some_and(|h| may(&h, who, a, group, adult))
    }
    fn seen(&self, r: &Recording) -> bool {
        let Some(h) = self.home.upgrade() else { return false };
        let Some(s) = h.library.get() else { return false };
        let x = s.now();
        found(&x, &r.file).is_some_and(|(i, _)| s.places.of(&h, &x, &r.who).seen.get(&i.id).is_some_and(|p| p.done))
    }
    fn have(&self, a: &Airing) -> bool {
        let of = match (a.film, a.season, a.number) {
            (true, ..) => a.date.get(..4).and_then(|y| y.parse().ok()).map(|y: i32| (y, -1)),
            (_, Some(s), Some(n)) => Some((s, n)),
            _ => None,
        };
        let Some((x, y)) = of else { return false };
        self.home.upgrade().and_then(|h| self.had(&h)).is_some_and(|l| l.contains(&(fold(a.title.trim()), x, y)))
    }
    fn watching(&self, sid: &str) -> u32 {
        self.home.upgrade().map_or(0, |h| stream::watching(&h.watch, &h.keep, sid))
    }
    fn told(&self, e: Event) {
        let Some(h) = self.home.upgrade() else { return };
        let name = |id: &str| h.taped.get().and_then(|r| r.recordings().into_iter().find(|t| t.id == id)).map(|t| t.airing.title).unwrap_or_default();
        match e {
            Event::Changed => h.taped_news.is(&h),
            Event::Needs { id, airing, .. } => {
                let mut l = held(&h.taped_news.needs);
                l.retain(|n| n.1 != id);
                l.push((Instant::now() + Duration::from_secs(60), id, *airing));
                drop(l);
                h.taped_news.is(&h);
            }
            Event::Done { id, .. } => {
                h.care.happened("recorded", serde_json::json!({"name": name(&id)}));
                look(&h);
            }
            Event::Deleted(_) => look(&h),
            Event::Failed { id, words } => h.care.happened("record_failed", serde_json::json!({"name": name(&id), "error": words})),
            _ => {}
        }
    }
}

/// Whether one of these files is for them; of a show and a season whether one of the episodes is.
pub fn any(x: &Index, i: &Item, hidden: &HashMap<String, HashSet<String>>) -> bool {
    let ok = |i: &Item| i.files.is_empty() || i.files.iter().any(|f| shown(i.folder_of(f), f, hidden));
    if !matches!(i.sort, Sort::Show | Sort::Season) {
        return ok(i);
    }
    let l = inside(x, i, true);
    let mut l = l.into_iter().map(|n| x.at(n)).filter(|e| e.sort == Sort::Episode).peekable();
    l.peek().is_none() || l.any(|e| ok(e))
}
/// `folder` is the one that the file lies in.
pub fn shown(folder: &str, f: &File, hidden: &HashMap<String, HashSet<String>>) -> bool {
    !hidden.get(folder).is_some_and(|l| l.contains(&f.way))
}

#[cfg(test)]
mod tests {
    use super::super::tests::{At, items};
    use super::*;
    use lectusplay_record::Home as _;

    #[test]
    fn who_may_have_a_channel() {
        let h = At::open("taped", items(), false);
        h.put("person|0", r#"{"name":"Mia","admin":true}"#);
        h.put("person|7", r#"{"name":"Leo","kids":true}"#);
        let of = |age| Airing { sid: "ab".into(), channel: "1".into(), age, ..Airing::default() };
        let ok = |who: &str, group: &str, age, adult| may(&h.home, who, &of(age), group, adult);
        // A child has an age before anybody set one, and does not record.
        assert_eq!((ok("0", "2", Some(18), true), ok("7", "2", None, false), ok("7", "2", Some(16), false), ok("7", "2", None, true)), (true, true, false, false));
        let here = Here { home: Arc::downgrade(&h.home), had: Mutex::default() };
        assert_eq!((here.may_record("0"), here.may_record("7")), (true, false));
        h.put("limit|7", r#"{"groups":{"ab:0":{"mode":"only","ids":["1"]}}}"#);
        assert_eq!((ok("7", "1", Some(18), true), ok("7", "2", None, false), ok("7", "", None, false), here.may_record("7")), (true, false, false, true));
        h.put("limit|7", r#"{"groups":{"ab:0":{"mode":"not","ids":["1"]}},"record":false}"#);
        assert_eq!((ok("7", "1", None, false), ok("7", "2", None, false), here.may_record("7")), (false, true, false));
        // A child who sees only what has an age, sees no programme without one either.
        h.put("limit|7", r#"{"age":12,"unrated":false}"#);
        assert_eq!((ok("7", "1", None, false), ok("7", "1", Some(12), false), ok("7", "1", Some(16), false)), (false, true, false));
        h.put("limit|7", r#"{"services":["cd"]}"#);
        assert!(!ok("7", "1", None, false));
        // Only services of TV, with what the home says of their channels.
        h.put("service|ab", r#"{"type":"m3u","url":"http://tv.example/a","on":true}"#);
        h.put("service|cd", r#"{"type":"xtream","on":false}"#);
        h.put("service|ef", r#"{"type":"jellyfin","on":true}"#);
        h.put("chan|ab|x", r#"{"name":"One"}"#);
        assert_eq!(here.services().iter().map(|s| s.sid.as_str()).collect::<Vec<_>>(), ["ab"]);
        assert_eq!(here.channels(), [("chan|ab|x".to_string(), r#"{"name":"One"}"#.to_string())]);
        assert_eq!(here.watching("ab"), 0);

        // What waiting apps hear, at once and with names only for who may see it.
        let mark = h.home.taped_news.mark();
        here.told(Event::Changed);
        here.told(Event::Needs { sid: "ab".into(), id: "x".into(), words: String::new(), airing: Box::new(Airing { title: "Lamp Street".into(), ..of(None) }) });
        assert_eq!(h.home.taped_news.mark(), mark + 2);
        let l = h.home.taped_news.needs(&h.home, "7");
        assert!(l.text().contains("Something is recorded") && l.text().contains(r#""sid":"ab""#) && !l.text().contains("Lamp"), "{}", l.text());
    }
}
