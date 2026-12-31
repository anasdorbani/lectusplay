//! What is outside: a server that is a TV service, a Jellyfin and a Home at once, and a device whose clock, network and room are moved by hand. All names are invented.

use lectusplay_core::jellyfin::{Device, MediaServer};
use lectusplay_core::*;
use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::SeqCst;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, AtomicU64, AtomicUsize};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const TV: u16 = 1;
pub const HOME: u16 = 2;
pub const JELLYFIN: u16 = 3;
/// The login of all of them.
pub const SECRET: &str = "s3cret-key";

/// An MP4 that is one by its parts, with other bytes for each seed.
pub fn mp4(long: usize, seed: i32) -> Vec<u8> {
    let mut b = vec![];
    for (name, n) in [("ftyp", 24), ("moov", 100), ("mdat", long + 8)] {
        b.extend((n as u32).to_be_bytes());
        b.extend(name.bytes());
        let mut x = seed as u64 + 99;
        b.extend((0..n - 8).map(|_| {
            x = x.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            (x >> 33) as u8
        }));
    }
    b
}
pub fn film(service: u16, title: &str, name: &str) -> LoadOf {
    LoadOf { service, kind: Kind::Movie, title: title.into(), name: name.into(), year: 1994, episode: None, song: None }
}
pub fn ask(who: &str, of: &LoadOf) -> LoadAsk {
    LoadAsk { who: who.into(), of: of.clone(), ..LoadAsk::default() }
}

// ---- the server

#[derive(Clone, Default)]
struct One {
    bytes: Arc<Vec<u8>>,
    tag: String,
    says: Option<u64>,
    change: Option<(usize, String)>,
}
#[derive(Default)]
struct Inside {
    files: Mutex<HashMap<String, One>>,
    /// Method, path, range or body.
    log: Mutex<Vec<(String, String, String)>>,
    cut: AtomicUsize,
    down: AtomicBool,
    slow: Arc<AtomicBool>,
    /// What Home says of the one it makes: state, part, waits.
    home: Mutex<(String, f32, String)>,
    seen: Mutex<HashMap<String, String>>,
}
pub struct Stand {
    pub at: String,
    pub slow: Arc<AtomicBool>,
    i: Arc<Inside>,
}

impl Stand {
    pub fn new() -> Stand {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = format!("http://{}", l.local_addr().unwrap());
        let i = Arc::new(Inside::default());
        let slow = i.slow.clone();
        let inside = i.clone();
        std::thread::spawn(move || {
            for s in l.incoming().flatten() {
                let i = inside.clone();
                std::thread::spawn(move || _ = i.answer(s));
            }
        });
        Stand { at, slow, i }
    }
    pub fn film(&self, path: &str, bytes: Vec<u8>, tag: &str) {
        self.i.files.lock().unwrap().insert(path.into(), One { bytes: Arc::new(bytes), tag: tag.into(), ..One::default() });
    }
    /// The one that Home made.
    pub fn made(&self, bytes: Vec<u8>) {
        self.film("/v1/downloads/00aa/file", bytes, "\"00aa\"");
    }
    /// It says that it is so long.
    pub fn pretend(&self, path: &str, bytes: u64) {
        self.i.files.lock().unwrap().get_mut(path).unwrap().says = Some(bytes);
    }
    /// It becomes another file while it is sent.
    pub fn change_at(&self, path: &str, at: usize, tag: &str) {
        self.i.files.lock().unwrap().get_mut(path).unwrap().change = Some((at, tag.into()));
    }
    pub fn bytes(&self, path: &str) -> Vec<u8> {
        self.i.files.lock().unwrap()[path].bytes.to_vec()
    }
    pub fn long(&self, path: &str) -> u64 {
        self.bytes(path).len() as u64
    }
    /// Every film breaks off after so many bytes; 0 for never.
    pub fn cut(&self, n: usize) {
        self.i.cut.store(n, SeqCst);
    }
    /// Nobody gets an answer any more.
    pub fn stop(&self) {
        self.i.down.store(true, SeqCst);
    }
    pub fn home(&self, state: &str, part: f32, waits: &str) {
        *self.i.home.lock().unwrap() = (state.into(), part, waits.into());
    }
    pub fn seen(&self, id: &str, when: &str) {
        self.i.seen.lock().unwrap().insert(id.into(), when.into());
    }
    fn count(&self, f: impl Fn(&(String, String, String)) -> bool) -> usize {
        self.i.log.lock().unwrap().iter().filter(|x| f(x)).count()
    }
    pub fn asked(&self, path: &str) -> usize {
        self.count(|x| x.1.split('?').next() == Some(path))
    }
    pub fn orders(&self) -> usize {
        self.count(|x| x.0 == "POST" && x.1.starts_with("/v1/downloads?"))
    }
    pub fn deleted(&self) -> usize {
        self.count(|x| x.0 == "DELETE" && x.1.starts_with("/v1/downloads/00aa"))
    }
    pub fn questions(&self) -> usize {
        self.count(|_| true)
    }
    pub fn ranges(&self, path: &str) -> Vec<String> {
        self.i.log.lock().unwrap().iter().filter(|x| x.1.split('?').next() == Some(path)).map(|x| x.2.clone()).collect()
    }
    /// The places it was told.
    pub fn told(&self) -> Vec<String> {
        self.i.log.lock().unwrap().iter().filter(|x| x.0 == "POST" && x.1.contains("UserData")).map(|x| format!("{} {}", x.1, x.2)).collect()
    }
}

impl Inside {
    fn answer(&self, mut s: TcpStream) -> std::io::Result<()> {
        if self.down.load(SeqCst) {
            return Ok(());
        }
        s.set_read_timeout(Some(Duration::from_secs(5)))?;
        let (mut b, mut x) = (vec![], [0; 1]);
        while !b.ends_with(b"\r\n\r\n") {
            if s.read(&mut x)? == 0 {
                return Ok(());
            }
            b.push(x[0]);
        }
        let head = String::from_utf8(b).unwrap();
        let get = |k: &str| head.lines().find_map(|l| l.strip_prefix(k)).unwrap_or("").trim().to_string();
        let mut body = vec![0; get("Content-Length:").parse().unwrap_or(0)];
        s.read_exact(&mut body)?;
        let body = String::from_utf8(body).unwrap();
        let mut w = head.split(' ');
        let (method, whole) = (w.next().unwrap().to_string(), w.next().unwrap().to_string());
        // A TV service has its login in the address, the others in a header; pictures have neither.
        let path = whole.strip_prefix(&format!("/{SECRET}")).unwrap_or(&whole).to_string();
        let known = path != whole || whole.contains(SECRET) || get("Authorization:").contains(SECRET);
        let range = get("Range:");
        self.log.lock().unwrap().push((method.clone(), path.clone(), if body.is_empty() { range.clone() } else { body }));
        let bare = path.split('?').next().unwrap().to_string();
        let file = self.files.lock().unwrap().get(&bare).cloned();
        let gone = bare.starts_with("/v1/") && self.home.lock().unwrap().0 != "ready";
        if let Some(f) = file.filter(|_| !gone) {
            assert!(known);
            return self.film(&mut s, &bare, f, &range);
        }
        if let Some(p) = picture(&bare) {
            return write!(s, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{p}", p.len());
        }
        let j = if known { self.json(&method, &bare) } else { None };
        match j {
            Some(j) => write!(s, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{j}", j.len()),
            None => write!(s, "HTTP/1.1 404 No\r\nContent-Length: 2\r\n\r\n{{}}"),
        }
    }
    fn film(&self, s: &mut TcpStream, path: &str, f: One, range: &str) -> std::io::Result<()> {
        let long = f.bytes.len();
        let from: usize = range.strip_prefix("bytes=").and_then(|r| r.split('-').next()?.parse().ok()).unwrap_or(0);
        if from >= long {
            return write!(s, "HTTP/1.1 416 No\r\nContent-Length: 0\r\n\r\n");
        }
        let says = f.says.unwrap_or(long as u64);
        let tag = if f.tag.is_empty() { String::new() } else { format!("ETag: {}\r\n", f.tag) };
        write!(s, "HTTP/1.1 206 Part\r\nContent-Range: bytes {from}-{}/{says}\r\nContent-Length: {}\r\n{tag}\r\n", says - 1, says - from as u64)?;
        let cut = match self.cut.load(SeqCst) {
            0 => long,
            n => long.min(from + n),
        };
        let (mut at, mut bytes) = (from, f.bytes);
        while at < cut {
            if let Some((when, tag)) = f.change.as_ref().filter(|c| c.0 <= at) {
                let mut all = self.files.lock().unwrap();
                let one = all.get_mut(path).unwrap();
                if one.change.take().is_some_and(|c| c.0 == *when) {
                    (one.bytes, one.tag) = (Arc::new(bytes.iter().map(|b| b ^ 1).collect::<Vec<_>>()), tag.clone());
                    // The parts of the file stay what they are.
                    let mut b = one.bytes.to_vec();
                    b[..132].copy_from_slice(&bytes[..132]);
                    one.bytes = Arc::new(b);
                    bytes = one.bytes.clone();
                }
            }
            let to = cut.min(at + (1 << 16));
            s.write_all(&bytes[at..to])?;
            at = to;
            if self.slow.load(SeqCst) {
                std::thread::sleep(Duration::from_millis(1));
            }
        }
        Ok(())
    }

    fn json(&self, method: &str, path: &str) -> Option<String> {
        let (home, p) = path.strip_prefix("/media").map_or((false, path), |p| (true, p));
        let l: Vec<&str> = p.split('/').filter(|x| !x.is_empty()).collect();
        let made = || {
            let (state, part, waits) = self.home.lock().unwrap().clone();
            let (id, state) = match state.as_str() {
                "same" => ("", "ready"),
                "" | "gone" => ("00aa", "waits"),
                s => ("00aa", s),
            };
            format!(r#"{{"id":"{id}","key":"x","size":"small","state":"{state}","part":{part},"before":0,"waits":"{waits}","bytes":1000000,"words":""}}"#)
        };
        Some(match (method, &l[..]) {
            ("POST", ["v1", "downloads", "sizes"]) => {
                r#"{"sizes":[{"size":"best","bytes":9000,"same":true},{"size":"good","bytes":4000,"same":false},{"size":"small","bytes":1000,"same":false}]}"#.into()
            }
            ("POST", ["v1", "downloads"]) => made(),
            ("GET", ["v1", "downloads"]) if self.home.lock().unwrap().0 == "gone" => r#"{"list":[]}"#.into(),
            ("GET", ["v1", "downloads"]) => format!(r#"{{"list":[{}]}}"#, made()),
            ("POST", ["v1", "downloads", "00aa", "had"]) | ("DELETE", ["v1", "downloads", "00aa"]) => "{}".into(),
            ("GET", ["Items", "nobody"]) => return None,
            ("GET", ["Items", id]) => {
                let when = self.seen.lock().unwrap().get(*id).cloned().unwrap_or_default();
                let marks = if home { r#","LectusMarks":[{"From":"IMDb","Mark":8.3,"Of":10,"Votes":5}]"# } else { "" };
                format!(
                    r#"{{"Id":"{id}","Name":"The Copper Gate","Type":"Movie","Overview":"A gate of copper.","Taglines":["Do not open"],"CanDownload":{},"RunTimeTicks":54000000000,
                    "ImageTags":{{"Primary":"t1"}},"BackdropImageTags":["t2"],"People":[{{"Id":"p1","Name":"Ada Bell","Role":"The keeper","Type":"Actor","PrimaryImageTag":"t3"}}],
                    "Chapters":[{{"Name":"The road","StartPositionTicks":0,"ImageTag":"t4"}}],"UserData":{{"LastPlayedDate":"{when}"}},
                    "Trickplay":{{"{id}":{{"320":{{"Width":320,"Height":180,"TileWidth":10,"TileHeight":10,"ThumbnailCount":150,"Interval":10000}}}}}}{marks}}}"#,
                    *id != "kept"
                )
            }
            ("GET", ["Items", _, "LocalTrailers" | "SpecialFeatures"]) => "[]".into(),
            ("GET", ["MediaSegments", _]) => r#"{"Items":[{"Type":"Intro","StartTicks":50000000,"EndTicks":300000000}]}"#.into(),
            ("POST", ["Items", id, "PlaybackInfo"]) => format!(
                r#"{{"PlaySessionId":"x","MediaSources":[{{"Id":"{id}","SupportsDirectPlay":true,"SupportsDirectStream":true,"RunTimeTicks":54000000000,
                "MediaStreams":[{{"Type":"Video","Index":0}},{{"Type":"Subtitle","Index":2,"IsExternal":true,"IsTextSubtitleStream":true,"Language":"eng","DisplayTitle":"English"}}]}}]}}"#
            ),
            ("POST", ["UserItems", _, "UserData"]) => "{}".into(),
            _ => return None,
        })
    }
}
/// What a picture shows, as the file itself.
fn picture(path: &str) -> Option<&'static str> {
    let any = |l: &[&str]| l.iter().any(|x| path.contains(x));
    Some(match () {
        _ if any(&["/art/"]) => "poster",
        _ if any(&["/Items/p1/Images"]) => "Ada Bell",
        _ if any(&["/Images/Backdrop"]) => "wide",
        _ if any(&["/Images/"]) => "poster",
        _ if any(&["/Trickplay/"]) => "sheet",
        _ if any(&["/Subtitles/"]) => "words",
        _ => return None,
    })
}

// ---- the device

pub struct World {
    pub now: AtomicI64,
    pub net: Mutex<LoadNet>,
    pub free: AtomicU64,
    pub knows_room: AtomicBool,
    pub busy: AtomicBool,
    /// Who never sees which title.
    pub never: Mutex<Vec<(String, String)>>,
    places: Mutex<HashMap<String, LoadPlace>>,
    /// How often a list of episodes was asked for.
    pub lists: AtomicU32,
    at: Mutex<String>,
}
impl World {
    pub fn new(s: &Stand) -> Arc<World> {
        World::at(&s.at)
    }
    pub fn at(at: &str) -> Arc<World> {
        Arc::new(World {
            now: AtomicI64::new(1_700_000_000_000),
            net: Mutex::new(LoadNet::Free),
            free: AtomicU64::new(u64::MAX),
            knows_room: AtomicBool::new(true),
            busy: AtomicBool::new(false),
            never: Mutex::default(),
            places: Mutex::default(),
            lists: AtomicU32::new(0),
            at: Mutex::new(at.into()),
        })
    }
    pub fn home_is(&self, s: &Stand) {
        *self.at.lock().unwrap() = s.at.clone();
    }
    fn key(who: &str, of: &LoadOf) -> String {
        format!("{who} {} {}", of.title, of.episode.as_ref().map_or("", |e| &e.id))
    }
    pub fn place(&self, who: &str, of: &LoadOf, p: LoadPlace) {
        self.places.lock().unwrap().insert(World::key(who, of), p);
    }
}
impl LoadWorld for World {
    fn now(&self) -> i64 {
        self.now.load(SeqCst)
    }
    fn net(&self) -> LoadNet {
        *self.net.lock().unwrap()
    }
    fn free(&self, _: &Path) -> Option<u64> {
        self.knows_room.load(SeqCst).then(|| self.free.load(SeqCst))
    }
    fn server(&self, service: u16, who: &str) -> Option<Result<Arc<MediaServer>, Problem>> {
        let at = self.at.lock().unwrap().clone();
        let d = Device { id: "d1".into(), name: "Phone".into(), version: "1.0".into(), all: true, ..Device::default() };
        match service {
            HOME => Some(Ok(Arc::new(MediaServer::home(service, &at, SECRET, who, d)))),
            JELLYFIN => Some(Ok(Arc::new(MediaServer::new(service, "srv", false, vec![at], who, SECRET, d)))),
            _ => None,
        }
    }
    fn film(&self, of: &LoadOf) -> Result<LoadFrom, Problem> {
        let at = self.at.lock().unwrap();
        let path = of.episode.as_ref().map_or(format!("movie/{}", of.title), |e| format!("series/{}", e.id));
        Ok(LoadFrom { url: format!("{at}/{SECRET}/{path}.mkv"), agent: "LectusPlay/test".into(), headers: vec![] })
    }
    fn page(&self, of: &LoadOf, _: &Cancel) -> Result<LoadPage, Problem> {
        let picture = format!("{}/{SECRET}/art/{}.jpg", self.at.lock().unwrap(), of.title);
        Ok(LoadPage { details: MovieDetails { plot: "A road at night.".into(), picture, ..MovieDetails::default() }, ..LoadPage::default() })
    }
    fn episodes(&self, _: u16, _: &str, _: &Cancel) -> Result<Vec<Episode>, Problem> {
        self.lists.fetch_add(1, SeqCst);
        Ok((1..=6).map(|n| Episode { id: n.to_string(), season: 1, number: n, title: format!("Part {n}"), ..Episode::default() }).collect())
    }
    fn may(&self, who: &str, of: &LoadOf) -> bool {
        !self.never.lock().unwrap().iter().any(|n| n.0 == who && n.1 == of.title)
    }
    fn place(&self, who: &str, of: &LoadOf) -> Option<LoadPlace> {
        self.places.lock().unwrap().get(&World::key(who, of)).copied()
    }
    fn busy(&self, _: u16) -> bool {
        self.busy.load(SeqCst)
    }
}

/// A folder that goes with the test.
pub struct Dir {
    pub at: PathBuf,
}
impl Dir {
    pub fn new(name: &str) -> Dir {
        Dir::on(&std::env::temp_dir(), name)
    }
    pub fn on(disk: &Path, name: &str) -> Dir {
        let at = if disk.is_dir() { disk.into() } else { std::env::temp_dir().join("other") }.join(format!("lp-loads-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&at);
        fs::create_dir_all(&at).unwrap();
        Dir { at }
    }
    pub fn open(&self, w: &Arc<World>) -> Loads {
        Loads::open(&self.at.join("list"), &self.at, w.clone()).unwrap()
    }
    /// Every word in it.
    pub fn all(&self) -> String {
        fn of(at: &Path, to: &mut String) {
            for f in fs::read_dir(at).unwrap().flatten() {
                if f.path().is_dir() { of(&f.path(), to) } else { *to += &format!("{} {}\n", f.path().display(), String::from_utf8_lossy(&fs::read(f.path()).unwrap())) }
            }
        }
        let mut s = String::new();
        of(&self.at, &mut s);
        s
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.at);
    }
}
