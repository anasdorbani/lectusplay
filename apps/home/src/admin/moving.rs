//! `/v1/moving`: a whole household comes over from Jellyfin, Emby or Plex. The work is in the crate apps/home/moving, this gives it our records and our library.
//! Names, passwords and tokens go straight to it and stay in memory.

use super::super::media::{home_service, icon};
use super::super::{Home, No, own_address};
use super::to_base64;
use crate::records;
use lectusplay_library::know::Look;
use lectusplay_library::{Item, Library, Shelf};
use lectusplay_moving::core::{Json, Problem};
use lectusplay_moving::{App, Collection, Hand, Moving, Plan, Record, SignIn};
use serde_json::{Value, json};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

/// So long between two looks for what was not here yet.
const PAUSE: Duration = Duration::from_secs(60);

pub struct Moves {
    all: Moving,
    home: Weak<Home>,
    /// Where others find this Home, for the pictures in records.
    at: Mutex<String>,
    port: u16,
    /// Somebody waits already to look again, and when that was done last.
    waits: AtomicBool,
    last: Mutex<Option<Instant>>,
}

fn held<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}
fn said(p: Problem) -> No {
    No::Problem(p.brief, p.words)
}

impl Moves {
    pub fn new(home: &Arc<Home>, data: &Path, port: u16) -> Arc<Moves> {
        let outside = std::env::var("HOME_OUTSIDE").unwrap_or_default();
        let app = App {
            id: crate::keep::hash(&format!("moving\n{}", home.keep.id))[..32].into(),
            name: "LectusPlay Home".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            // Tests: whoever stands in for everything outside is plex.tv, too.
            plex: if outside.is_empty() { outside } else { format!("{outside}/plex") },
        };
        Arc::new(Moves { all: Moving::new(data.join("moving"), app), home: Arc::downgrade(home), at: Mutex::default(), port, waits: AtomicBool::new(false), last: Mutex::default() })
    }

    /// `at` is how the admin's device reaches this Home.
    pub(in crate::web) fn answer(self: &Arc<Self>, at: &str, method: &str, rest: &str, body: &Value) -> Result<Value, No> {
        let word = |k: &str| body[k].as_str().unwrap_or("");
        let gone = || No::Why(503, "over");
        let home = || self.home.upgrade().map(|h| Here { home: h, at: at.into() }).ok_or_else(gone);
        let p: Vec<&str> = rest.split('/').filter(|x| !x.is_empty()).collect();
        let tell = |v: serde_json::Result<Value>| v.map_err(|_| No::Why(500, "bad"));
        match (method, p.as_slice()) {
            ("GET", []) => tell(serde_json::to_value(self.all.state())),
            ("DELETE", []) => {
                self.all.leave();
                Ok(json!({}))
            }
            ("POST", ["look"]) => tell(serde_json::to_value(self.all.look(word("address")).map_err(said)?)),
            ("POST", ["login"]) => {
                let how = match (body["key"].as_str(), body["name"].as_str()) {
                    (Some(k), _) if !k.trim().is_empty() => SignIn::Key(k.trim().into()),
                    (_, Some(n)) => SignIn::Password { name: n.into(), password: word("password").into() },
                    _ => return Err((400, "bad").into()),
                };
                self.all.sign_in(&how).map(|()| json!({})).map_err(said)
            }
            ("POST", ["code"]) => tell(serde_json::to_value(self.all.code().map_err(said)?)),
            ("GET", ["code"]) => Ok(json!({"done": self.all.coded().map_err(said)?})),
            ("GET", ["people"]) => tell(serde_json::to_value(self.all.overview(&home()?).map_err(said)?)),
            ("GET", ["amounts"]) => tell(serde_json::to_value(self.all.amounts().map_err(said)?)),
            ("GET", ["picture", id]) => {
                let b = self.all.picture(id).map_err(said)?;
                let sort = match b.as_slice() {
                    [0xff, 0xd8, ..] => "image/jpeg",
                    [0x89, b'P', b'N', b'G', ..] => "image/png",
                    [b'G', b'I', b'F', b'8', ..] => "image/gif",
                    [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => "image/webp",
                    _ => return Err((404, "picture").into()),
                };
                Ok(json!({"sort": sort, "data": to_base64(&b)}))
            }
            ("POST", ["start"]) => {
                let plan: Plan = serde_json::from_value(body.clone()).map_err(|_| (400, "bad"))?;
                *held(&self.at) = at.into();
                self.start(plan, home()?)
            }
            ("POST", ["stop"]) => {
                self.all.stop();
                Ok(json!({}))
            }
            ("GET", ["left"]) => Ok(json!({"left": self.all.left()})),
            _ => Err((404, "path").into()),
        }
    }

    /// Comes back when it is on its way, or with why it is not.
    fn start(self: &Arc<Self>, plan: Plan, home: Here) -> Result<Value, No> {
        let me = self.clone();
        let t = std::thread::Builder::new().name("moving".into()).spawn(move || me.all.go(&plan, &home).map(drop)).map_err(|_| (500, "disk"))?;
        for _ in 0..200 {
            if t.is_finished() {
                t.join().unwrap_or(Ok(())).map_err(said)?;
                break;
            }
            if self.all.state().on {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        serde_json::to_value(self.all.state()).map_err(|_| No::Why(500, "bad"))
    }

    /// There is a new shelf: what was missing may be here now. At most once a minute, however often the shelf changes.
    pub fn again(self: &Arc<Self>) {
        if self.waits.swap(true, Ordering::SeqCst) {
            return;
        }
        let me = self.clone();
        let run = move || {
            let rest = held(&me.last).map_or(Duration::ZERO, |l| PAUSE.saturating_sub(l.elapsed()));
            let end = Instant::now() + rest;
            // A Home that is over is not held up by it.
            while Instant::now() < end && me.home.strong_count() > 0 {
                std::thread::sleep(Duration::from_millis(500));
            }
            *held(&me.last) = Some(Instant::now());
            // From here on a change is another one.
            me.waits.store(false, Ordering::SeqCst);
            let Some(home) = me.home.upgrade() else { return };
            let at = match held(&me.at).clone() {
                a if a.is_empty() => own_address(None, me.port).map_or_else(|| format!("127.0.0.1:{}", me.port), |a| a.to_string()),
                a => a,
            };
            if let Err(p) = me.all.again(&Here { home, at }) {
                eprintln!("Moving over: {}", p.words);
            }
        };
        if std::thread::Builder::new().name("moving again".into()).spawn(run).is_err() {
            self.waits.store(false, Ordering::SeqCst);
        }
    }
    /// The program ends.
    pub fn end(&self) {
        self.all.stop();
    }
}

/// Home as the crate sees it.
struct Here {
    home: Arc<Home>,
    at: String,
}
impl Here {
    fn library(&self) -> Option<Arc<Library>> {
        self.home.library.get()?.library()
    }
    fn change<T>(&self, f: impl FnOnce(&Library) -> Result<T, String>) -> Result<T, String> {
        f(&*self.library().ok_or("The library is not open.")?)
    }
}
impl lectusplay_moving::Home for Here {
    fn sid(&self) -> String {
        home_service(&self.home)
    }
    fn shelf(&self) -> Arc<Shelf> {
        self.library().map(|l| l.shelf()).unwrap_or_default()
    }
    fn people(&self) -> Vec<(String, String)> {
        let mut l = vec![];
        self.home.keep.newer(0, &mut |k, _, v| {
            if let (Some(who), Some(v)) = (k.strip_prefix("person|"), v.and_then(records::Json::read)) {
                l.push((who.to_string(), v.str("name").to_string()));
            }
        });
        l
    }
    fn have(&self, key: &str) -> Option<(i64, Json)> {
        let (t, v) = self.home.keep.kept(key)?;
        Some((t, v.and_then(|v| Json::read(&v)).unwrap_or(Json::Null)))
    }
    fn put(&self, l: &[Record]) -> Result<(), String> {
        let l = l.iter().map(|r| (r.k.clone(), records::Record { t: r.t, v: (r.v != Json::Null).then(|| r.v.text()) })).collect();
        self.home.keep.bring(l).map_err(|w| {
            match w {
                crate::keep::Why::Full => "Home has no room for more.",
                _ => "It could not be written. Is the disk full?",
            }
            .to_string()
        })
    }
    fn icon(&self, i: &Item) -> String {
        icon(&self.home, &self.at, i)
    }
    fn collect(&self, c: &Collection) -> Result<String, String> {
        self.change(|l| {
            let id = l.set_collection(c.id.as_deref(), Some(&c.name), Some(c.members.clone()), Some(&c.about))?;
            // One without its picture is better than none.
            if let Some(p) = &c.picture {
                let _ = l.bring_picture(&id, Look::Poster, p);
            }
            Ok(id)
        })
    }
    fn hand(&self, h: &Hand) -> Result<(), String> {
        self.change(|l| {
            if !h.change.is_empty() {
                l.hand(&h.id, Value::Object(h.change.clone()))?;
            }
            h.picture.as_ref().map_or(Ok(()), |p| l.bring_picture(&h.id, Look::Poster, p))
        })
    }
}
