//! The web app: LectusPlay itself in a browser (apps/lectusplay, built for the web), and what it needs of Home, as a browser can neither keep the lists nor reach a TV service.
//! It gets pages, one line for questions and answers (line.rs), pictures and streams (stream.rs).
//! Home decides everything that matters: who asks is known by a cookie that no page can read, what they may see by their records (allowed.rs), and where something is fetched from by the lists. A browser can never name an address.
//! While nobody has it open, nothing of this is in memory.

mod allowed;
mod convert;
mod cut;
mod files;
mod inside;
pub(in crate::web) mod line;
mod lists;
pub use lists::way;
mod seal;
pub(super) mod stream;

use super::{Ask, Home, joined, near, one, page, rooms, say, screens, why};
use crate::keep::{self, Keep, Why, hex, random};
use crate::login::Mac;
use crate::records::{self, map, number, text};
use crate::rights;
use allowed::Rights;
use lectusplay_lists::api::library::PlayOut;
use lectusplay_lists::api::sources::MoreOut;
use lectusplay_lists::core::Cancel;
use lectusplay_lists::{Host, Json, Known, Lists, View, home_itself, squares};
use seal::Seal;
use std::collections::HashMap;
use std::io::{self, BufReader, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, Weak};
use std::time::{Duration, Instant};

const JSON: &str = "application/json; charset=utf-8";
const COOKIE: &str = "lectusplay";
/// Over HTTPS it has another name: a page without a lock may not write over one that has it.
const LOCKED: &str = "lectusplay-s";
/// The lists stay this long after the last one has gone: a page is opened again, a laptop wakes up.
const STAY: Duration = Duration::from_secs(300);
const LINES: usize = 40;
/// Questions of one browser at the same time.
const AT_ONCE: usize = 12;
/// How often lists are looked after while somebody is there.
const TEND: Duration = Duration::from_secs(1800);

pub struct Watch {
    dir: PathBuf,
    /// Only for tests: a server that stands in for all places outside.
    outside: String,
    seal: Seal,
    cookie: Mac,
    /// Where Home asks itself.
    port: AtomicU16,
    /// With this Home fetches its own films from itself.
    own: String,
    now: Mutex<Now>,
    tickets: Mutex<HashMap<String, Arc<stream::Ticket>>>,
    /// The ways ffmpeg has to a film, by the key of each: the ticket, and what ends the stream it reads.
    own_ways: Mutex<HashMap<String, (String, Cancel)>>,
    /// The sounds that are being changed now.
    works: Mutex<convert::Works>,
    /// What converts films. An ffmpeg that Home got itself is only known there.
    pub more: OnceLock<Arc<lectusplay_library::convert::Converter>>,
}
#[derive(Default)]
struct Now {
    lists: Option<Arc<Lists>>,
    lines: usize,
    left: Option<Instant>,
}

fn held<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Kept, so that a browser stays signed in when Home starts again.
fn secret(data: &Path) -> [u8; 32] {
    let at = data.join("web-key");
    if let Some(k) = std::fs::read_to_string(&at).ok().and_then(|s| crate::login::unhex(s.trim())).and_then(|b| b.try_into().ok()) {
        return k;
    }
    let k = random::<32>();
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    if let Err(e) = o.open(&at).and_then(|mut f| f.write_all(hex(&k).as_bytes())) {
        eprintln!("The key of the web app cannot be written: {e}");
    }
    k
}

impl Watch {
    pub fn new(data: &Path) -> Arc<Watch> {
        let k = secret(data);
        let outside = std::env::var("HOME_OUTSIDE").unwrap_or_default();
        // What a Home that ended in the middle of a channel left behind.
        let _ = std::fs::remove_dir_all(data.join("web/cut"));
        Arc::new(Watch {
            dir: data.join("web"),
            outside,
            seal: Seal::new(&k),
            cookie: Mac::new(&k),
            port: AtomicU16::new(0),
            own: hex(&random::<32>()),
            now: Mutex::default(),
            tickets: Mutex::default(),
            own_ways: Mutex::default(),
            works: Mutex::default(),
            more: OnceLock::new(),
        })
    }

    /// Whether Home asks itself, for a film of its own.
    pub(super) fn itself(&self, a: &Ask) -> bool {
        self.is_own(a, &a.token) && (a.path == "/v1/films" || a.path.starts_with("/v1/film/") || a.path.starts_with("/media/"))
    }

    /// Whether this token is the key of Home itself, from this very computer.
    pub(super) fn is_own(&self, a: &Ask, token: &str) -> bool {
        a.from.is_loopback() && token == self.own
    }
    #[cfg(test)]
    pub(super) fn key(&self) -> &str {
        &self.own
    }
    /// The address of a picture that has a name of [`allowed::PICTURE`].
    pub(super) fn picture_behind(&self, name: &str) -> String {
        self.seal.open("p", name).unwrap_or_default()
    }
    /// 32 hex that only Home can make of these words.
    pub(super) fn mark(&self, words: &[&str]) -> String {
        let l: Vec<u8> = words.iter().flat_map(|w| [w.as_bytes(), b"\n"].concat()).collect();
        hex(&self.cookie.of(&[b"mark\n", &l])[..16])
    }

    fn cookie_of(&self, id: &str, hash: &str) -> String {
        format!("{id}.{}", hex(&self.cookie.of(&[b"cookie", id.as_bytes(), hash.as_bytes()])))
    }

    /// Who asks, by the cookie.
    fn rights(&self, k: &Keep, a: &Ask) -> Option<Rights> {
        let named = if a.https { LOCKED } else { COOKIE };
        let c = a.cookie.split(';').find_map(|c| c.trim().strip_prefix(named)?.strip_prefix('='))?;
        let id = c.split_once('.')?.0;
        let (h, who) = k.browser(id)?;
        let own = self.cookie_of(id, &h);
        let same = own.len() == c.len() && std::hint::black_box(own.bytes().zip(c.bytes()).fold(0, |n, (a, b)| n | (a ^ b))) == 0;
        same.then(|| Rights { id: id.into(), admin: who.is_empty() || k.is_admin(&who), who, app: false })
    }

    /// The lists, for one more line.
    pub(super) fn begin(self: &Arc<Self>, home: &Home, port: u16) -> Option<(Arc<Lists>, Line)> {
        let mut n = held(&self.now);
        if n.lines >= LINES {
            return None;
        }
        if n.lists.is_none() {
            self.port.store(port, Ordering::SeqCst);
            home_itself(Some((format!("http://127.0.0.1:{port}"), self.own.clone())));
            n.lists = Some(Lists::open(self.dir.clone(), &self.outside));
            let me = Arc::downgrade(self);
            let _ = std::thread::Builder::new().name("lists".into()).spawn(move || stay(me));
        }
        n.lines += 1;
        let l = n.lists.clone()?;
        l.set(services(&home.keep));
        Some((l, Line(self.clone())))
    }
}

/// One browser that is there.
pub(super) struct Line(Arc<Watch>);
impl Drop for Line {
    fn drop(&mut self) {
        let mut n = held(&self.0.now);
        n.lines -= 1;
        n.left = Some(Instant::now());
    }
}

/// Lets go of the lists when nobody has been there for a while.
fn stay(me: Weak<Watch>) {
    loop {
        std::thread::sleep(Duration::from_secs(20));
        let Some(w) = me.upgrade() else { return };
        let mut n = held(&w.now);
        if n.lines == 0 && n.left.is_none_or(|l| l.elapsed() > STAY) {
            n.lists = None;
            held(&w.tickets).retain(|_, t| !t.for_browser());
            return;
        }
    }
}

/// What Home's own films are called as a service.
pub(super) fn sid(home: &str) -> String {
    keep::hash(&format!("folder\n{home}"))[..16].into()
}

pub(super) fn services(k: &Keep) -> Vec<Known> {
    let mut l = vec![];
    k.newer(0, &mut |k, _, v| {
        if let (Some(sid), Some(v)) = (k.strip_prefix("service|"), v) {
            l.push((sid.to_string(), v.to_string()));
        }
    });
    let n = allowed::numbers(l.iter().map(|x| x.0.as_str()));
    l.into_iter().map(|(sid, record)| Known { id: n[&sid], sid, record, by: String::new() }).collect()
}

/// What the household says of channels.
fn channels(k: &Keep) -> Vec<(String, String)> {
    let mut l = vec![];
    k.newer(0, &mut |k, _, v| {
        if let (true, Some(v)) = (k.starts_with("chan|"), v) {
            l.push((k.to_string(), v.to_string()));
        }
    });
    l
}

/// What somebody may see: nothing for the admin, and a child has limits even before anybody set some.
pub(super) fn limit(k: &Keep, who: &str) -> (String, bool) {
    // A guest has no services at all; what it sees of the library is in media/who.rs.
    if who.starts_with(super::care::guests::MARK) {
        return ("{\"services\":[]}".into(), false);
    }
    if k.is_admin(who) {
        return (String::new(), false);
    }
    // Somebody who is not among the people, or not any more.
    if !k.is_here(who) {
        return ("{\"services\":[]}".into(), false);
    }
    let kids = k.value(&format!("person|{who}")).and_then(|v| records::Json::read(&v)).is_some_and(|p| p.yes("kids"));
    let l = k.value(&format!("limit|{who}")).unwrap_or_else(|| if kids { "{\"age\":12}".into() } else { String::new() });
    (l, kids)
}

const PAGE: &str = "Content-Security-Policy: default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; font-src 'self' data:; img-src 'self' data: blob:; media-src 'self' blob:; connect-src 'self' https:; worker-src 'self' blob:; manifest-src 'self'; base-uri 'self'; form-action 'none'; frame-ancestors 'none'\r\nReferrer-Policy: no-referrer\r\n";

/// Whether this program was built with the pages of the web app.
pub(super) fn there() -> bool {
    files::find("index.html").is_some()
}

/// A browser that is no longer in the household plays nothing any more.
pub(super) fn gone(home: &Home, device: &str) {
    stream::gone(&home.watch, device);
}

/// Nothing when this is not about the web app.
pub(super) fn talk(s: &mut TcpStream, home: &Home, a: &Ask) -> Option<io::Result<()>> {
    let (get, with) = (matches!(a.method.as_str(), "GET" | "HEAD"), a.method != "HEAD");
    let Some(rest) = a.path.strip_prefix("/web/") else {
        // A TV gets the app for TVs instead.
        let app = get && (a.path != "/" || page::looks(&a.agent) != page::Looks::Tv);
        let f = files::find(if a.path == "/" { "index.html" } else { &a.path[1..] }).filter(|_| app)?;
        return Some(files::give(s, f, &a.had, if a.path == "/" { PAGE } else { "" }, a.under(), with));
    };
    let no = |s: &mut TcpStream, code, w: &str| Some(say(s, code, JSON, "", &why(w), with));
    if !a.by_ours() {
        return no(s, 403, "page");
    }
    let (w, k) = (&home.watch, &home.keep);
    if (rest, a.method.as_str()) == ("in", "POST") {
        // Whoever just signed in gives the token back for the cookie: from then on no script has anything to give away.
        let Some(id) = k.who(&a.token) else { return no(s, 401, "token") };
        return match k.swap(&id) {
            Ok(h) => Some(say(s, 200, JSON, &cookie(a, &w.cookie_of(&id, &h), 34_560_000), "{}", with)),
            Err(_) => no(s, 500, "disk"),
        };
    }
    // Drawn for the page that asks to be let in; it says only what was given.
    if (rest, a.method.as_str()) == ("qr", "POST") && a.body.len() < 300 {
        return Some(say(s, 200, JSON, "", &text(&squares(&String::from_utf8_lossy(&a.body))).text(), with));
    }
    if let (Some(key), true, true) = (rest.strip_prefix("f/"), get, a.from.is_loopback()) {
        return Some(stream::for_ffmpeg(s, w, a, key, with));
    }
    let Some(r) = w.rights(k, a) else {
        // Not being signed in is an answer too, and no error in the console.
        return if (rest, get) == ("me", true) { Some(say(s, 200, JSON, "", "{}", with)) } else { no(s, 401, "token") };
    };
    Some(match (rest.split_once('/').unwrap_or((rest, "")), get) {
        (("me", ""), true) => say(s, 200, JSON, "", &map([("id", text(&r.id)), ("who", text(&r.who)), ("admin", records::Json::Bool(r.admin)), ("home", text(&k.name))]).text(), with),
        (("out", ""), false) if a.method == "POST" => {
            let _ = k.let_go(&r.id);
            super::media::gone(home, &r.id);
            say(s, 200, JSON, &cookie(a, "", 0), "{}", with)
        }
        (("line", ""), true) if a.origin.is_some() && !a.key.is_empty() => speak(s, home, a, r),
        (("p", name), true) => stream::picture(s, home, name, with),
        (("t", name), true) => stream::words(s, w, name, with),
        (("font", name), true) => stream::font(s, w, name, with),
        (("s", name), true) => stream::play(s, w, a, &r, name, with),
        _ => return no(s, 404, "path"),
    })
}

/// Not for scripts, and not sent when another page leads here.
fn cookie(a: &Ask, v: &str, seconds: u32) -> String {
    let (name, locked) = if a.https { (LOCKED, "; Secure") } else { (COOKIE, "") };
    format!("Set-Cookie: {name}={v}; Path={}/; Max-Age={seconds}; HttpOnly{locked}; SameSite=Strict\r\n", a.under())
}

/// What the lists need of Home.
pub(super) struct For<'a> {
    pub(super) home: &'a Home,
    pub(super) device: &'a str,
    /// Who watches.
    pub(super) who: String,
}
impl Host for For<'_> {
    fn picture(&self, url: &str) -> String {
        format!("{}{}", allowed::PICTURE, self.home.watch.seal.close("p", &stream::plain_picture(&self.home.watch, url)))
    }
    fn play(&self, p: PlayOut, live: bool, service: u16) -> PlayOut {
        stream::ticket(&self.home.watch, self.device, self.asked(p), live, service)
    }
    fn shared(&self, service: u16, channel: &str) -> Option<PlayOut> {
        let sid = services(&self.home.keep).into_iter().find(|s| s.id == service)?.sid;
        self.of_all(&sid, channel)
    }
}
impl For<'_> {
    /// A channel that everybody gets over one connection: Home asks itself for it.
    fn of_all(&self, sid: &str, channel: &str) -> Option<PlayOut> {
        let w = &self.home.watch;
        let at = super::media::shared::asked(self.home, self.device, &self.who, sid, channel)?;
        let more = MoreOut { headers: vec![("X-LectusPlay".into(), w.own.clone())], ..MoreOut::default() };
        Some(PlayOut { url: format!("http://127.0.0.1:{}{at}", w.port.load(Ordering::SeqCst)), agent: String::new(), referer: String::new(), more: Some(more) })
    }
    fn asked(&self, mut p: PlayOut) -> PlayOut {
        // Home gives a film of its own only to whom may see it: it asks itself as who watches.
        let key = &self.home.watch.own;
        let itself = p.more.as_ref().is_some_and(|m| m.headers.iter().any(|h| h.1.contains(key)));
        let own = |u: &str, itself: bool| if itself || u.contains(key) { super::media::asked_as(&self.who, u) } else { u.into() };
        if !self.who.is_empty() {
            p.url = own(&p.url, itself);
            p.more.iter_mut().flat_map(|m| &mut m.subtitles).for_each(|s| s.url = own(&s.url, false));
        }
        p
    }
}

/// A channel or a film of a service, for a screen that Home itself feeds.
pub(super) struct Theirs {
    pub name: String,
    pub group: String,
    pub year: i32,
    /// Sealed, or "".
    pub picture: String,
    pub play: PlayOut,
    /// Its number.
    pub service: u16,
}
impl Watch {
    /// `key` is "0:<number>" for a channel and "1:<number>" for a film. The lists are opened for it when nobody has the web app open.
    pub(super) fn title(self: &Arc<Self>, home: &Home, port: u16, sid: &str, key: &str, to: &For) -> Result<Theirs, super::No> {
        let service = services(&home.keep).into_iter().find(|s| s.sid == sid).ok_or((404, "service"))?.id;
        let (lists, _line) = self.begin(home, port).ok_or((429, "many"))?;
        let (l, kids) = limit(&home.keep, &to.who);
        let (t, play) = lists.view(to.device, false, &to.who, &l, kids).title(&format!("{service}:{key}")).map_err(|w| match w.as_str() {
            "limit" => super::No::Why(403, "limit"),
            "title" => super::No::Why(404, "item"),
            _ => super::No::Said(502, w),
        })?;
        let picture = if t.picture.is_empty() { String::new() } else { to.picture(&t.picture).trim_start_matches(allowed::PICTURE).into() };
        // It is then no screen of its own.
        let (play, service) = key.strip_prefix("0:").and_then(|c| to.of_all(sid, c)).map_or((to.asked(play), service), |p| (p, 0));
        Ok(Theirs { name: t.name, group: t.genre, year: t.year, picture, play, service })
    }
}

/// Everything the browser asks, until it leaves.
fn speak(s: &mut TcpStream, home: &Home, a: &Ask, r: Rights) -> io::Result<()> {
    let (w, k) = (&home.watch, &home.keep);
    let Some((lists, _line)) = w.begin(home, a.to.port()) else { return say(s, 429, JSON, "", &why("many"), true) };
    let hello = format!("HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {}\r\n\r\n", line::accept(&a.key));
    s.write_all(hello.as_bytes())?;
    // Home says something every 25 seconds, and hears that the other one is still there.
    s.set_read_timeout(Some(Duration::from_secs(70)))?;
    s.set_write_timeout(Some(Duration::from_secs(20)))?;
    let who = if r.who.is_empty() { k.admin() } else { r.who.clone() };
    let (l, kids) = limit(k, &who);
    let one = Speaker {
        view: lists.view(&r.id, r.admin, &who, &l, kids),
        lists,
        home,
        r,
        who: Mutex::new(who),
        out: Mutex::new(s.try_clone()?),
        over: AtomicBool::new(false),
        busy: AtomicUsize::new(0),
        turn: AtomicUsize::new(0),
        port: a.to.port(),
        to: a.to,
        host: a.host.clone(),
        here: a.at_home(),
        front: (a.at_home() || matches!(a.way, crate::away::door::Way::Named(_))).then(|| a.under().into()),
    };
    let one = &one;
    std::thread::scope(|t| {
        std::thread::Builder::new().stack_size(512 << 10).spawn_scoped(t, move || one.news(t))?;
        let mut from = BufReader::new(s);
        while let Ok(f) = line::read(&mut from) {
            match f {
                line::Frame::Text(q) => {
                    if one.busy.fetch_add(1, Ordering::SeqCst) < AT_ONCE {
                        t.spawn(move || one.answer(&q));
                    } else {
                        one.answer(&q); // the next one waits
                    }
                }
                line::Frame::Ping(b) => drop(line::write(&mut held(&one.out), 10, &b)),
                line::Frame::Other => {}
                line::Frame::End => break,
            }
        }
        one.over.store(true, Ordering::SeqCst);
        let _ = held(&one.out).shutdown(std::net::Shutdown::Both);
        let _ = one.view.answer("door_stop", &Json::List(vec![]), &For { home: one.home, device: &one.r.id, who: String::new() }, Arc::new(|_| {}));
        one.lists.leave(&one.r.id);
        k.news.notify_all();
        Ok(())
    })
}

/// Why not, for the browser.
fn plainly(n: super::No) -> String {
    match n {
        super::No::Why(_, w) => w.into(),
        super::No::Said(_, w) | super::No::Problem(_, w) => w,
        super::No::Wait(_) => "many".into(),
    }
}

struct Speaker<'a> {
    home: &'a Home,
    lists: Arc<Lists>,
    view: Arc<View>,
    r: Rights,
    /// Who watches in this browser now.
    who: Mutex<String>,
    out: Mutex<TcpStream>,
    over: AtomicBool,
    busy: AtomicUsize,
    /// 0 until this browser asks about watching together, then another number for each person who watches here.
    turn: AtomicUsize,
    port: u16,
    /// Where this line arrived.
    to: std::net::SocketAddr,
    host: String,
    /// The browser is at home.
    here: bool,
    /// What stands before a path for it; nothing when it came by a way that the admin did not allow.
    front: Option<String>,
}

impl Speaker<'_> {
    fn say(&self, t: &str) {
        if line::write(&mut held(&self.out), 1, t.as_bytes()).is_err() {
            let _ = held(&self.out).shutdown(std::net::Shutdown::Both);
        }
    }

    /// Tells the browser that something changed, and follows itself what changed about services and limits.
    fn news<'s>(&'s self, t: &'s std::thread::Scope<'s, '_>) {
        let k = &self.home.keep;
        let (mut since, mut known, mut last, mut library, mut tended) = (k.newer(u64::MAX, &mut |_, _, _| {}), vec![], 0, None::<u64>, None::<Instant>);
        // Whether the page is still to hear of the library, once its films are read again.
        let mut owed = None::<bool>;
        let (mut turn, mut mark) = (0, 0);
        let mut taped = self.home.taped_news.mark();
        loop {
            if tended.is_none_or(|x| x.elapsed() > TEND) {
                tended = Some(Instant::now());
                let l = &self.lists;
                t.spawn(move || l.tend());
            }
            // Who watches is asked for before: nobody may wait for that lock while the records are held.
            let next = self.turn.load(Ordering::SeqCst);
            let room = (next > 0).then(|| rooms::News::with(self.home, &self.r.id, &held(&self.who).clone(), mark));
            let other = || self.over.load(Ordering::SeqCst) || self.turn.load(Ordering::SeqCst) != turn || room.as_ref().is_some_and(|r| r.is_new(self.home)) || self.home.taped_news.mark() != taped;
            let n = k.wait_for(&self.r.id, since, &known, last, library, Duration::from_secs(if owed.is_some() { 5 } else { 25 }), &other);
            if self.over.load(Ordering::SeqCst) || k.all().over {
                return drop(held(&self.out).shutdown(std::net::Shutdown::Both));
            }
            let Some(keep::News { rev, asks, came, last: to, library: shelf }) = n else {
                self.say("[\"gone\"]");
                return drop(held(&self.out).shutdown(std::net::Shutdown::Both));
            };
            // Somebody became an admin, or is none any more: the browser comes back with what counts now.
            if !self.r.who.is_empty() && k.is_admin(&self.r.who) != self.r.admin {
                return drop(held(&self.out).shutdown(std::net::Shutdown::Both));
            }
            last = to;
            let together = room.filter(|r| next != turn || r.is_new(self.home)).map(|r| r.view(self.home));
            turn = next;
            if let Some((m, v)) = &together {
                mark = *m;
                self.say(&records::Json::List(vec![text("together"), v.clone()]).text());
            }
            let had = std::mem::replace(&mut taped, self.home.taped_news.mark());
            if had != taped {
                let who = held(&self.who).clone();
                self.say(&records::Json::List(vec![text("recordings"), number(taped), self.home.taped_news.needs(self.home, &who)]).text());
            }
            if !came.is_empty() {
                self.say(&records::Json::List(vec![text("came"), records::Json::List(came.iter().map(joined).collect())]).text());
            }
            // The first one is what it begins with, and no news unless films came while nobody was here.
            match library.replace(shelf) {
                None => owed = Some(false),
                Some(l) if l != shelf => owed = Some(true),
                _ => {}
            }
            let read = owed.and_then(|_| self.lists.library(shelf));
            let changed = read.is_some_and(|any| any || owed == Some(true));
            if read.is_some() {
                owed = None;
            }
            if changed {
                self.say(&records::Json::List(vec![text("library"), number(shelf)]).text());
            }
            let ids: Vec<String> = asks.iter().map(|x| x.id.clone()).collect();
            if rev == since && ids == known {
                if changed || together.is_some() || had != taped {
                    continue;
                }
                if line::write(&mut held(&self.out), 9, b"").is_err() {
                    return;
                }
                continue;
            }
            if rev != since {
                self.lists.set(services(k));
                self.lists.chosen(channels(k));
                self.look();
            }
            let asks = asks.iter().map(one).collect();
            self.say(&records::Json::List(vec![text("news"), number(rev), records::Json::List(asks)]).text());
            (since, known) = (rev, ids);
        }
    }

    /// The limits of who watches, as they are now.
    fn look(&self) {
        let who = held(&self.who).clone();
        let (l, kids) = limit(&self.home.keep, &who);
        self.view.limit(&who, &l, kids);
    }

    /// `[number, "what", …]` gives `[number, 0, answer]` or `[number, 1, "why not"]`, and before that any number of `[number, 2, answer]`.
    fn answer(&self, q: &str) {
        struct Less<'a>(&'a AtomicUsize);
        impl Drop for Less<'_> {
            fn drop(&mut self) {
                self.0.fetch_sub(1, Ordering::SeqCst);
            }
        }
        let _less = Less(&self.busy);
        let Some(Json::List(mut l)) = Json::read(q) else { return };
        if l.len() < 2 {
            return;
        }
        let args = Json::List(l.split_off(2));
        let (Some(Json::Text(what)), Some(Json::Number(n))) = (l.pop(), l.pop()) else { return };
        let n2 = n.clone();
        // Answers on the way go through the same lock as all others, or two of them would mix.
        let (tx, rx) = std::sync::mpsc::channel::<String>();
        std::thread::scope(|t| {
            if matches!(what.as_str(), "refresh" | "door_find") {
                t.spawn(move || rx.iter().for_each(|x| self.say(&format!("[{n2},2,{x}]"))));
            }
            let tx = Mutex::new(tx);
            let r = match what.strip_prefix("home_") {
                Some(w) => self.home(w, &args),
                None => self.view.answer(&what, &args, &For { home: self.home, device: &self.r.id, who: held(&self.who).clone() }, Arc::new(move |x| drop(held(&tx).send(x)))),
            };
            Ends(self, n, r)
        })
        .tell();
    }

    /// What an app on a device asks Home itself for. Here Home looks once more whether this one may.
    fn home(&self, what: &str, args: &Json) -> Result<String, String> {
        let (k, l) = (&self.home.keep, if let Json::List(l) = args { l.as_slice() } else { &[] });
        let word = |i: usize| if let Some(Json::Text(t)) = l.get(i) { t.as_str() } else { "" };
        // The same as an app would ask by its address, so the same rule counts.
        let same = match what {
            "ask" => (word(0), word(1).to_string()),
            "code" => ("POST", "/v1/code".into()),
            "devices" => ("GET", "/v1/devices".into()),
            "let_go" => ("DELETE", format!("/v1/devices/{}", word(0))),
            "asked" => ("GET", format!("/v1/ask/{}", word(0))),
            "answer" => ("POST", format!("/v1/ask/{}", word(0))),
            // A service, before it is kept.
            "try" => ("POST", "/v1/library/services".into()),
            _ => ("", String::new()),
        };
        if !self.r.admin && rights::whole(same.0, &same.1, &self.r.id) {
            return Err("own".into());
        }
        let no = |w: Why| -> String {
            match w {
                Why::Own => "own",
                Why::Name => "name",
                Why::Last => "last",
                Why::Disk => "disk",
                _ => "bad",
            }
            .into()
        };
        match what {
            "sync" => return self.sync(l),
            "ask" => {
                let b = l.get(2).and_then(|b| serde_json::from_str(&b.text()).ok()).unwrap_or(serde_json::Value::Null);
                if (word(0), word(1)) == ("POST", "/v1/quick") {
                    return super::media::quick(self.home, &self.r.who, &b).map(|()| "{}".to_string()).map_err(plainly);
                }
                if rooms::is_it(word(1).split('?').next().unwrap_or("")) {
                    if self.turn.compare_exchange(0, 1, Ordering::SeqCst, Ordering::SeqCst).is_ok() {
                        k.tell();
                    }
                    let who = held(&self.who).clone();
                    return rooms::ask(self.home, &self.r.id, &who, word(0), word(1), &b).map(|j| j.to_string()).map_err(plainly);
                }
                if screens::is_it(word(1).split('?').next().unwrap_or("")) {
                    let by = screens::By { device: self.r.id.clone(), who: held(&self.who).clone(), at: super::home_address(&self.host, self.to), port: self.port, here: self.here };
                    return screens::ask(self.home, &by, word(0), word(1), &b).map(|j| j.to_string()).map_err(plainly);
                }
                if (word(0), word(1)) == ("POST", "/v1/playing") {
                    let who = held(&self.who).clone();
                    return super::care::told(self.home, &self.r.id, &who, &b).map(|()| "{}".to_string()).map_err(plainly);
                }
                if super::care::guests::is_it(word(1).split('?').next().unwrap_or("")) {
                    let who = held(&self.who).clone();
                    let at = super::home_address(&self.host, self.to).map_or_else(|| self.host.clone(), |a| a.to_string());
                    let mut j = super::care::guests::answer(self.home, &who, &format!("http://{at}"), word(0), word(1), &b).map_err(plainly)?;
                    super::admin::hide(&mut j, &|u| For { home: self.home, device: &self.r.id, who: String::new() }.picture(u));
                    return Ok(j.to_string());
                }
                // Music, photos and books, as whoever watches here.
                if word(1).starts_with("/media/") {
                    let who = held(&self.who).clone();
                    let me = super::media::Me::browser(&self.r.id, &self.r.who, self.r.admin);
                    return super::media::ask(self.home, me, &who, word(0), word(1), &b, self.to).map(|j| j.to_string()).map_err(plainly);
                }
                // Rows of plug-ins, as whoever watches here.
                if super::plugins::is_it(word(1).split('?').next().unwrap_or("")) {
                    let who = held(&self.who).clone();
                    return if word(0) == "GET" { Ok(self.home.care.plugins.rows_for(self.home, &who).to_string()) } else { Err("method".into()) };
                }
                // Recordings are for everybody, as whoever watches here.
                let path = word(1).split('?').next().unwrap_or("");
                if super::media::tickets::is_it(path) {
                    let who = held(&self.who).clone();
                    let me = super::media::Me::browser(&self.r.id, &self.r.who, self.r.admin);
                    let at = super::home_address(&self.host, self.to);
                    return super::media::tickets::browser(self.home, &me, &who, word(0), path, &b, (at, self.port), self.here, self.front.as_deref()).map(|j| j.to_string()).map_err(plainly);
                }
                let mut j = if super::media::taped::is_it(word(1).split('?').next().unwrap_or("")) {
                    let who = held(&self.who).clone();
                    super::media::taped::ask(self.home, &who, self.r.admin, word(0), word(1), &b)
                } else {
                    super::admin::answer(self.home, self.r.admin, &self.r.who, word(0), word(1), &b)
                }
                .map_err(plainly)?;
                super::admin::hide(&mut j, &|u| For { home: self.home, device: &self.r.id, who: String::new() }.picture(u));
                return Ok(j.to_string());
            }
            // Somebody else watches in this browser. Whoever has a password of their own stays who they are.
            "be" => {
                if !self.r.admin && word(0) != self.r.who {
                    return Err("own".into());
                }
                *held(&self.who) = word(0).into();
                self.look();
                if self.turn.load(Ordering::SeqCst) > 0 {
                    self.turn.fetch_add(1, Ordering::SeqCst);
                    k.tell();
                }
            }
            "try" => {
                if word(0).is_empty() {
                    self.lists.leave(&self.r.id);
                } else {
                    // What this browser does not know of a login stays as it is kept.
                    let key = format!("service|{}", word(0));
                    let record = allowed::brought(&self.r, &key, Some(word(1)), k.value(&key).as_deref(), &self.home.watch.seal).flatten().ok_or("bad")?;
                    return Ok(self.lists.try_out(&self.r.id, word(0), &record).to_string());
                }
            }
            "code" => {
                let (digits, key) = k.code();
                let link = format!("http://{}/j#{key}", self.at());
                return Ok(records::Json::List(vec![text(&digits), text(&link), text(&squares(&link))]).text());
            }
            "devices" => {
                let l = k.devices().into_iter().map(|(id, d)| records::Json::List(vec![text(&id), text(&d.name), text(&d.kind), number(d.seen), records::Json::Bool(id == self.r.id)]));
                return Ok(records::Json::List(l.collect()).text());
            }
            "let_go" => {
                k.let_go(word(0)).map_err(no)?;
                super::media::gone(self.home, word(0));
            }
            "asked" => {
                return k.asked(word(0)).map(|x| one(&x).text()).ok_or_else(|| "old".into());
            }
            "answer" => {
                if !k.answer(word(0), matches!(l.get(1), Some(Json::Bool(true)))) {
                    return Err("old".into());
                }
            }
            "logins" => {
                let l = k.logins_for(&self.r.who, self.r.admin).into_iter();
                return Ok(records::Json::List(l.map(|(who, name)| records::Json::List(vec![text(&who), text(&name)])).collect()).text());
            }
            "admins" => return Ok(records::Json::List(k.admins().iter().map(|w| text(w)).collect()).text()),
            "set_admin" => k.set_admin(&self.r.id, word(0), matches!(l.get(1), Some(Json::Bool(true)))).map_err(no)?,
            "set_login" => k.set_login(&self.r.id, word(0), &records::Json::read(word(1)).ok_or("bad")?).map_err(no)?,
            "remove_login" => drop(k.remove_login(&self.r.id, word(0)).map_err(no)?),
            _ => return Err("path".into()),
        }
        Ok("null".into())
    }

    /// Where a phone at home finds this computer.
    fn at(&self) -> String {
        let good = self.host.parse::<std::net::SocketAddr>().is_ok_and(|a| near(a.ip()) && !a.ip().to_canonical().is_loopback());
        if good { self.host.clone() } else { super::own_address(None, self.port).map_or_else(|| self.host.clone(), |a| a.to_string()) }
    }

    /// `[since, [[key, time, value], …]]` gives `[rev, now, [[key, time, value], …]]`, each value as a text or null.
    fn sync(&self, l: &[Json]) -> Result<String, String> {
        let (k, w) = (&self.home.keep, &self.home.watch);
        let since = if let Some(Json::Number(n)) = l.first() { n.parse().unwrap_or(0) } else { 0 };
        let mut set = vec![];
        if let Some(Json::List(l)) = l.get(1) {
            for x in l.iter().take(crate::keep::MOST) {
                let Json::List(x) = x else { continue };
                let [Json::Text(key), Json::Number(t), v] = x.as_slice() else { continue };
                let (v, had) = (if let Json::Text(v) = v { Some(v.as_str()) } else { None }, k.value(key));
                let Some(v) = allowed::brought(&self.r, key, v, had.as_deref(), &w.seal) else { continue };
                let v = match &v {
                    Some(v) => records::Json::read(v).ok_or("bad")?,
                    None => records::Json::Null,
                };
                set.push(map([("k", text(key)), ("t", records::Json::Number(t.clone())), ("v", v)]));
            }
        }
        if !set.is_empty() {
            // Somebody who is no longer among the people has no login either: Home sees to that.
            k.sync(u64::MAX, &set).map_err(|_| "bad")?;
        }
        let limit = if self.r.admin { None } else { Some(limit(k, &self.r.who).0) };
        let n = allowed::numbers(services(k).iter().map(|s| s.sid.as_str()));
        let mut all = vec![];
        let rev = k.newer(since, &mut |key, t, v| {
            if let Some(v) = allowed::out(&self.r, key, v, limit.as_deref(), &n, &w.seal) {
                all.push(records::Json::List(vec![text(key), number(t), v.map_or(records::Json::Null, |v| text(&v))]));
            }
        });
        Ok(records::Json::List(vec![number(rev), number(crate::keep::now()), records::Json::List(all)]).text())
    }
}

/// The last word on a question, after all that came on the way.
struct Ends<'a, 'b>(&'a Speaker<'b>, String, Result<String, String>);
impl Ends<'_, '_> {
    fn tell(self) {
        self.0.say(&match self.2 {
            Ok(x) => format!("[{},0,{x}]", self.1),
            Err(e) => format!("[{},1,{}]", self.1, text(&e).text()),
        });
    }
}

#[cfg(test)]
mod tests;
