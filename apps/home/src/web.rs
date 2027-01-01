//! The little of HTTP that is needed: one thread and one answer for each connection.

use crate::away::{Away, door};
use crate::films::{self, Films};
use crate::keep::{Asked, BYTES, Came, Keep, MOST, Said, Why, now};
use crate::records::{Json, map, number, text};
use crate::{Fault, page};
use std::fs::File;
use std::io::{self, ErrorKind, Read, Seek, SeekFrom, Write};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

pub struct Home {
    pub keep: Keep,
    pub films: Option<Films>,
    /// Where it can be reached, also from outside.
    pub away: Away,
    /// The files of a release, for devices without a way out.
    pub apps: PathBuf,
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    pub watch: Arc<watch::Watch>,
    /// Films and shows with all that is known of them; empty until it is opened.
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    pub library: std::sync::OnceLock<media::Stock>,
    /// Bringing a household from another server.
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    pub moves: std::sync::OnceLock<Arc<admin::Moves>>,
    /// Records from the TV services.
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    pub taped: std::sync::OnceLock<lectusplay_record::Recorder>,
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    pub taped_news: media::taped::News,
    /// Those who watch together.
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    pub rooms: std::sync::OnceLock<rooms::Rooms>,
    /// Chromecasts and TVs that somebody plays on.
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    pub screens: screens::Screens,
    /// Copies of everything, and what else an admin looks after.
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    pub care: care::Care,
    /// What screens at home may fetch by themselves.
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    pub tickets: media::tickets::Tickets,
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    pub shared: media::shared::Shared,
    /// The daily minutes of the TVs that do not count themselves.
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    pub time: media::time::Time,
}
impl Home {
    pub fn new(keep: Keep, films: Option<Films>, data: &std::path::Path) -> Home {
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        let care = care::Care::new(data, &keep.name);
        Home {
            keep,
            films,
            away: Away::open(data),
            apps: data.join("apps"),
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            watch: watch::Watch::new(data),
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            library: std::sync::OnceLock::new(),
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            moves: std::sync::OnceLock::new(),
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            taped: std::sync::OnceLock::new(),
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            taped_news: Default::default(),
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            rooms: std::sync::OnceLock::new(),
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            screens: Default::default(),
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            care,
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            tickets: Default::default(),
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            shared: Default::default(),
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            time: Default::default(),
        }
    }
    /// Whether it has to start anew, with a copy that was put back.
    pub fn again(&self) -> bool {
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        return self.care.again();
        #[cfg(any(target_os = "android", target_os = "ios"))]
        false
    }
    /// Ends the library, which has threads of its own.
    pub fn end(&self) {
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        self.care.end();
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        self.screens.end();
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        if let Some(m) = self.moves.get() {
            m.end();
        }
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        if let Some(r) = self.taped.get() {
            r.close();
        }
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        if let Some(l) = self.library.get() {
            l.stop();
        }
    }
}

/// Without it (a disk that cannot be written) Home still does everything else.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub fn open_library(home: &Arc<Home>, data: &std::path::Path, films: Vec<PathBuf>, port: u16) {
    use lectusplay_library::{Event, Library, Open};
    let (h, often) = (Arc::downgrade(home), Arc::default());
    let told = Box::new(move |e: Event| {
        let Some(h) = h.upgrade() else { return };
        if let Event::Added(ids) = e {
            return h.care.came(ids);
        }
        if let Event::Changed(rev) = e {
            h.keep.library_is(rev);
            own_films(&h);
            media::later::want(&h);
            if let Some(m) = h.moves.get() {
                m.again();
            }
            media::taped::marks(&h, &often);
        }
    });
    match Library::open(Open { dir: data.join("library"), films, outside: std::env::var("HOME_OUTSIDE").unwrap_or_default(), told }) {
        Ok(l) => {
            home.keep.library_is(l.shelf().rev);
            let _ = home.library.set(media::Stock::new(l.clone()).converts(&data.join("library")));
            if let Some(v) = home.library.get().and_then(|s| s.convert().ok()) {
                let _ = home.watch.more.set(v.all.clone());
            }
            own_films(home);
            let _ = home.moves.set(admin::Moves::new(home, data));
            media::later::open(home, &data.join("library"));
            l.begin();
            media::found(home, port);
        }
        Err(e) => eprintln!("The library cannot be opened: {e}"),
    }
    media::taped::open(home, data);
}

/// Its films are a service of the household as soon as there is a folder.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn own_films(home: &Home) {
    if home.library.get().and_then(|s| s.library()).is_some_and(|l| !l.folders().is_empty())
        && let Err(e) = home.keep.own_films()
    {
        eprintln!("The record of Home's own films could not be written: {e:?}");
    }
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[path = "admin/mod.rs"]
mod admin;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[path = "care/mod.rs"]
pub(crate) mod care;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[path = "media/mod.rs"]
mod media;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[path = "plugins/mod.rs"]
pub(crate) mod plugins;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[path = "rooms.rs"]
pub(crate) mod rooms;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[path = "screens/mod.rs"]
pub(crate) mod screens;
/// Not inside the app of a phone or a TV: there it would only make the app larger.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[path = "tv.rs"]
mod tv;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[path = "watch/mod.rs"]
mod watch;

const AT_ONCE: usize = 256;
const HEAD: usize = 16 << 10;
const WAIT: Duration = Duration::from_secs(25);

pub fn listen(port: u16) -> Result<TcpListener, Fault> {
    // Asked first: some systems let two programs have the same port, one on every address and one on some.
    if port > 0 && TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, port).into(), Duration::from_millis(500)).is_ok() {
        return Err(Fault::Taken(port));
    }
    let four = || TcpListener::bind((Ipv4Addr::UNSPECIFIED, port));
    // Takes IPv4 as well, except where IPv6 is switched off. On Windows it would not, and devices look with IPv4.
    let l = if cfg!(windows) { four() } else { TcpListener::bind((Ipv6Addr::UNSPECIFIED, port)).or_else(|e| if e.kind() == ErrorKind::AddrInUse { Err(e) } else { four() }) };
    l.map_err(|e| if e.kind() == ErrorKind::AddrInUse { Fault::Taken(port) } else { Fault::Port(port, e.to_string()) })
}

/// Wakes the one that listens, so that it sees that it is over.
pub fn knock(port: u16) {
    let _ = TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, port).into(), Duration::from_secs(1));
}

/// Only for the home network and Tailscale.
pub fn near(a: IpAddr) -> bool {
    match a.to_canonical() {
        IpAddr::V4(a) => a.is_private() || a.is_loopback() || a.is_link_local() || a.octets()[0] == 100 && a.octets()[1] & 0xc0 == 64,
        IpAddr::V6(a) => a.is_loopback() || a.segments()[0] & 0xffc0 == 0xfe80 || a.segments()[0] & 0xfe00 == 0xfc00,
    }
}

/// For the check of the container.
pub fn answers(port: u16) -> bool {
    let ask = || -> io::Result<String> {
        let mut s = TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, port).into(), Duration::from_secs(3))?;
        s.set_read_timeout(Some(Duration::from_secs(3)))?;
        s.write_all(b"GET /v1/hello HTTP/1.1\r\nHost: localhost\r\n\r\n")?;
        let mut b = String::new();
        s.take(4096).read_to_string(&mut b)?;
        Ok(b)
    };
    ask().is_ok_and(|b| b.contains("lectusplay-home"))
}

/// Until it is `over`; then nobody is answered any more, and those who are being answered get a moment.
pub fn serve(l: TcpListener, home: Arc<Home>, over: &AtomicBool) {
    let busy = Arc::new(AtomicUsize::new(0));
    for s in l.incoming() {
        if over.load(Ordering::SeqCst) || home.again() {
            break;
        }
        let Ok(s) = s else {
            std::thread::sleep(Duration::from_millis(50)); // too many files open
            continue;
        };
        if !s.peer_addr().is_ok_and(|a| near(a.ip())) || busy.load(Ordering::Relaxed) >= AT_ONCE {
            continue;
        }
        busy.fetch_add(1, Ordering::Relaxed);
        let (home, one) = (home.clone(), One(busy.clone()));
        let _ = std::thread::Builder::new().stack_size(512 << 10).spawn(move || {
            let _one = one;
            let _ = talk(s, &home);
        });
    }
    drop(l);
    let end = Instant::now() + Duration::from_secs(2);
    while busy.load(Ordering::Relaxed) > 0 && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(5));
    }
}

struct One(Arc<AtomicUsize>);
impl Drop for One {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

#[cfg_attr(any(target_os = "android", target_os = "ios"), allow(dead_code))]
struct Ask {
    method: String,
    path: String,
    query: String,
    token: String,
    /// `Authorization` as it came, and the token by itself: apps made for Jellyfin say it in several ways.
    auth: String,
    other_token: String,
    range: String,
    host: String,
    agent: String,
    from: IpAddr,
    /// Where this connection arrived.
    to: SocketAddr,
    /// What a proxy says, and what is made of it: `from`, `host` and these are only right after the door.
    told: door::Told,
    way: door::Way,
    https: bool,
    /// The page that asks, when it is one.
    origin: Option<String>,
    cookie: String,
    /// A Samsung TV asks where the subtitles are.
    captions: bool,
    /// Of a WebSocket.
    key: String,
    /// The mark of what the browser has already.
    had: String,
    body: Vec<u8>,
}

fn read(s: &mut TcpStream) -> io::Result<Result<Ask, u16>> {
    let (from, to) = (s.peer_addr()?.ip().to_canonical(), s.local_addr()?);
    let end = Instant::now() + Duration::from_secs(30);
    let mut b = Vec::new();
    let mut part = [0; 8 << 10];
    let mut more = |b: &mut Vec<u8>| -> io::Result<()> {
        if Instant::now() > end {
            return Err(ErrorKind::TimedOut.into());
        }
        let n = s.read(&mut part)?;
        b.extend(&part[..n]);
        if n == 0 { Err(ErrorKind::UnexpectedEof.into()) } else { Ok(()) }
    };
    loop {
        let mut h = [httparse::EMPTY_HEADER; 64];
        let mut r = httparse::Request::new(&mut h);
        let at = match r.parse(&b) {
            Ok(httparse::Status::Complete(n)) => n,
            Ok(_) if b.len() < HEAD => {
                more(&mut b)?;
                continue;
            }
            _ => return Ok(Err(400)),
        };
        let head = |k: &str| r.headers.iter().find(|h| h.name.eq_ignore_ascii_case(k)).map(|h| String::from_utf8_lossy(h.value).trim().to_string());
        let (path, query) = r.path.unwrap_or("/").split_once('?').unwrap_or((r.path.unwrap_or("/"), ""));
        let token = head("authorization").and_then(|a| a.strip_prefix("Bearer ").map(|t| t.trim().to_string())).or_else(|| part_of(query, "token").map(String::from));
        let mut a = Ask {
            method: r.method.unwrap_or("").into(),
            path: path.into(),
            query: query.into(),
            token: token.unwrap_or_default(),
            auth: head("authorization").or_else(|| head("x-emby-authorization")).unwrap_or_default(),
            other_token: head("x-emby-token").or_else(|| head("x-mediabrowser-token")).unwrap_or_default(),
            range: head("range").unwrap_or_default(),
            host: head("host").unwrap_or_default(),
            agent: head("user-agent").unwrap_or_default(),
            from,
            to,
            told: door::Told::default(),
            way: door::Way::Strange,
            https: false,
            origin: head("origin"),
            cookie: head("cookie").unwrap_or_default(),
            captions: head("getcaptioninfo.sec").is_some_and(|v| v == "1"),
            key: head("sec-websocket-key").unwrap_or_default(),
            had: head("if-none-match").unwrap_or_default(),
            body: vec![],
        };
        r.headers.iter().for_each(|h| a.told.hears(h.name, h.value));
        if head("transfer-encoding").is_some() {
            return Ok(Err(411));
        }
        let n: usize = match head("content-length").map(|n| n.parse()) {
            None => 0,
            Some(Ok(n)) if n <= BYTES + (64 << 10) => n,
            Some(Ok(_)) => return Ok(Err(413)),
            Some(Err(_)) => return Ok(Err(400)),
        };
        let mut body = b.split_off(at);
        while body.len() < n {
            more(&mut body)?;
        }
        body.truncate(n);
        a.body = body;
        return Ok(Ok(a));
    }
}

impl Ask {
    /// A question that came over the line of a browser, where it is known who asks.
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    fn by_line(method: &str, path: &str, query: &str, body: &serde_json::Value, at: SocketAddr) -> Ask {
        let none = String::new;
        Ask {
            method: method.into(),
            path: path.into(),
            query: query.into(),
            token: none(),
            auth: none(),
            other_token: none(),
            range: none(),
            host: at.to_string(),
            agent: none(),
            from: at.ip(),
            to: at,
            told: door::Told::default(),
            way: door::Way::Strange,
            https: false,
            origin: None,
            cookie: none(),
            captions: false,
            key: none(),
            had: none(),
            body: if body.is_null() { vec![] } else { body.to_string().into_bytes() },
        }
    }
    /// Finds out where this call comes from, and takes away what the address has in front of the paths of Home.
    fn enter(&mut self, home: &Home) -> Result<(), &'static str> {
        let s = home.away.door(self.from, &self.host, &self.told)?;
        (self.from, self.host, self.way, self.https) = (s.from, s.host, s.way, s.https);
        if let Some(rest) = self.path.strip_prefix(self.under()).filter(|r| r.is_empty() || r.starts_with('/')) {
            self.path = if rest.is_empty() { "/".into() } else { rest.into() };
        }
        Ok(())
    }
    /// The path of the address, such as "/lectusplay"; mostly "".
    fn under(&self) -> &str {
        if let door::Way::Named(p) = &self.way { &p.path } else { "" }
    }
    /// It comes from the home. Whoever does not may sign in, and has to know somebody here.
    fn at_home(&self) -> bool {
        self.way == door::Way::Home
    }
    /// Over the internet: by the address the admin allowed, or through Tailscale. A container only sees by the name or the number that was asked for that it was the latter.
    fn is_far(&self) -> bool {
        let host = self.host.to_ascii_lowercase();
        let ip = host.parse::<SocketAddr>().map(|a| a.ip()).or_else(|_| host.parse::<IpAddr>());
        !self.at_home() || crate::away::own::is_tail(self.from) || ip.map_or_else(|_| host.split(':').next().is_some_and(|n| n.ends_with(".ts.net")), crate::away::own::is_tail)
    }
    /// Whether the page that asks is the one of Home.
    fn by_ours(&self) -> bool {
        self.origin.as_deref().is_none_or(|o| if let door::Way::Named(p) = &self.way { o.eq_ignore_ascii_case(&p.origin()) } else { ours(o, &self.host) })
    }
    /// How this Home is called by the one who asks.
    #[cfg_attr(any(target_os = "android", target_os = "ios"), allow(dead_code))]
    fn base(&self) -> String {
        if let door::Way::Named(p) = &self.way { p.base() } else { format!("http://{}", reachable(self)) }
    }
}

fn part_of<'a>(query: &'a str, name: &str) -> Option<&'a str> {
    query.split('&').find_map(|p| p.strip_prefix(name)?.strip_prefix('='))
}

fn say(s: &mut TcpStream, code: u16, sort: &str, more: &str, body: &str, with: bool) -> io::Result<()> {
    let head = format!(
        "HTTP/1.1 {code} {}\r\nContent-Type: {sort}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n{more}\r\n",
        word(code),
        body.len()
    );
    s.write_all(if with { head + body } else { head }.as_bytes())
}
fn word(code: u16) -> &'static str {
    match code {
        200 => "OK",
        204 => "No Content",
        302 => "Found",
        206 => "Partial Content",
        304 => "Not Modified",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        409 => "Conflict",
        429 => "Too Many Requests",
        405 => "Method Not Allowed",
        411 => "Length Required",
        413 => "Content Too Large",
        416 => "Range Not Satisfiable",
        502 => "Bad Gateway",
        503 => "Service Unavailable",
        _ => "Internal Server Error",
    }
}
fn why(w: &str) -> String {
    map([("why", text(w))]).text()
}

fn talk(mut s: TcpStream, home: &Home) -> io::Result<()> {
    s.set_read_timeout(Some(Duration::from_secs(15)))?;
    s.set_write_timeout(Some(Duration::from_secs(60)))?;
    s.set_nodelay(true)?;
    let json = "application/json; charset=utf-8";
    let mut a = match read(&mut s)? {
        Ok(a) => a,
        Err(code) => {
            say(&mut s, code, json, "", &why("bad"), true)?;
            // What is still on its way is read, or the answer would be lost with the connection.
            let _ = s.shutdown(std::net::Shutdown::Write);
            let _ = io::copy(&mut (&s).take(8 << 20), &mut io::sink());
            return Ok(());
        }
    };
    let with = a.method != "HEAD";
    if let Err(w) = a.enter(home) {
        return say(&mut s, 403, json, "", &why(w), with);
    }
    let get = matches!(a.method.as_str(), "GET" | "HEAD");
    // Screens come from pages of their own, and have nothing but their ticket.
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    if let Some(r) = media::tickets::give(&mut s, home, &a) {
        return r;
    }
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    if let Some(r) = media::shared::give(&mut s, home, &a) {
        return r;
    }
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    if let Some(r) = tv::talk(&mut s, &a) {
        return r;
    }
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    if let Some(r) = media::live::picture(&mut s, home, &a) {
        return r;
    }
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    if let Some(r) = watch::talk(&mut s, home, &a) {
        return r;
    }
    // Where people, services and devices were managed before the app itself opened here.
    if a.path == "/manage" && get {
        return say(&mut s, 302, json, &format!("Location: {}/\r\n", a.under()), "{}", with);
    }
    if (a.path == "/" || a.path == "/get") && get {
        let policy = "Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; font-src data:; img-src data:\r\nReferrer-Policy: no-referrer\r\n";
        return say(&mut s, 200, "text/html; charset=utf-8", policy, &page::get(&a.agent, &shown(&a), &home.apps, web()), with);
    }
    if let (Some(name), true) = (a.path.strip_prefix("/get/"), get) {
        let Some(name) = page::FILES.iter().find(|f| **f == name) else { return say(&mut s, 404, json, "", &why("file"), with) };
        let at = home.apps.join(name);
        if !at.is_file() {
            return say(&mut s, 302, json, &format!("Location: {}{name}\r\n", page::NEWEST), "{}", with);
        }
        let sort = if name.ends_with(".apk") { "application/vnd.android.package-archive" } else { "application/octet-stream" };
        return file(&mut s, home, &at, sort, &format!("Content-Disposition: attachment; filename=\"{name}\"\r\n"), &a.range, with);
    }
    if let ("/j" | "/a", true) = (a.path.as_str(), get) {
        let nonce = crate::keep::hash(&format!("{}{}", home.keep.id, now()));
        let policy = format!("Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; script-src 'nonce-{nonce}'\r\nReferrer-Policy: no-referrer\r\n");
        return say(&mut s, 200, "text/html; charset=utf-8", &policy, &link(a.path == "/j", &nonce), with);
    }
    // A page of the web that is open in a browser at home has no business here; only the page of Home itself has.
    if !a.by_ours() {
        return say(&mut s, 403, json, "", &why("page"), with);
    }
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    if let Some(r) = care::talk(&mut s, home, &a) {
        return r;
    }
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    if let Some(r) = media::talk(&mut s, home, &a, with) {
        return r;
    }
    let (code, body) = match answer(home, &a, get) {
        Ok(Some(b)) => (200, b),
        Ok(None) => return film(&mut s, home, &a, with),
        Err(No::Why(code, w)) => (code, why(w)),
        Err(No::Said(code, w)) => (code, why(&w)),
        Err(No::Problem(w, words)) => (400, map([("why", text(&w)), ("words", text(&words))]).text()),
        Err(No::Wait(n)) => (429, map([("wait", number(n)), ("why", text("many"))]).text()),
    };
    // It ends: no answer is better than a wrong one.
    if home.keep.all().over {
        return Ok(());
    }
    say(&mut s, code, json, "", &body, with)
}

enum No {
    Why(u16, &'static str),
    /// In the words of another part.
    #[cfg_attr(any(target_os = "android", target_os = "ios"), allow(dead_code))]
    Said(u16, String),
    /// In a word or two, and in a sentence for people.
    #[cfg_attr(any(target_os = "android", target_os = "ios"), allow(dead_code))]
    Problem(String, String),
    /// So many seconds.
    Wait(u64),
}
impl From<(u16, &'static str)> for No {
    fn from((code, why): (u16, &'static str)) -> No {
        No::Why(code, why)
    }
}
impl From<Why> for No {
    fn from(w: Why) -> No {
        No::from(match w {
            Why::Wait(n) => return No::Wait(n),
            Why::Code => (403, "code"),
            Why::Login => (403, "login"),
            Why::Own => (403, "own"),
            Why::Last => (409, "last"),
            Why::New => (409, "new"),
            Why::Name => (409, "name"),
            Why::Many => (429, "many"),
            Why::Bad => (400, "bad"),
            Why::Full => (413, "full"),
            Why::Disk => (500, "disk"),
        })
    }
}

/// Whether LectusPlay itself opens here in a browser: not in the small Home of a TV or a phone.
fn web() -> bool {
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    return watch::there();
    #[cfg(any(target_os = "android", target_os = "ios"))]
    false
}

/// Nothing when it is about a file.
fn answer(home: &Home, a: &Ask, get: bool) -> Result<Option<String>, No> {
    let k = &home.keep;
    let body = || std::str::from_utf8(&a.body).ok().and_then(Json::read).ok_or(No::Why(400, "bad"));
    let (post, put, delete) = (a.method == "POST", a.method == "PUT", a.method == "DELETE");
    if a.path == "/v1/hello" && get {
        let mut l = vec![
            ("app", text("lectusplay-home")),
            ("v", number(1)),
            ("id", text(&k.id)),
            ("name", text(&k.name)),
            ("new", Json::Bool(a.at_home() && k.is_new())),
            ("now", number(now())),
            ("proof", number(1)),
        ];
        if k.has_logins() {
            l.push(("logins", Json::Bool(true)));
        }
        if web() {
            l.push(("web", Json::Bool(true)));
        }
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        if home.library.get().is_some() {
            l.extend([("library", Json::Bool(true)), ("guests", Json::Bool(true))]);
        }
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        if home.rooms.get().is_some() {
            l.extend([("together", Json::Bool(true)), ("screens", Json::Bool(true))]);
        }
        if !a.token.is_empty() && k.who(&a.token).is_some() {
            let (list, mark) = home.away.told();
            l.extend([("addresses", list), ("at", text(&mark))]);
        }
        return Ok(Some(Json::Map(l.into_iter().map(|(k, v)| (k.to_string(), v)).collect()).text()));
    }
    if a.path == "/v1/prove" && post {
        let b = body()?;
        let p = home.away.proof(k, &a.way, &a.host, b.str("nonce"), b.str("at"), b.str("who")).ok_or((403, "who"))?;
        return Ok(Some(map([("proof", text(&p)), ("name", text(&k.name)), ("now", number(now()))]).text()));
    }
    // From outside nobody gets to know that Home is new, and nobody joins without a code or a password.
    if post && !a.at_home() {
        match a.path.as_str() {
            "/v1/setup" => return Err((403, "own").into()),
            "/v1/ask" => return Err((403, "away").into()),
            "/v1/join" if k.is_new() => return Err((403, "code").into()),
            _ => {}
        }
    }
    if a.path == "/v1/join" && post {
        let b = body()?;
        let d = b.get("device").ok_or((400, "bad"))?;
        let t = k.join_from((!a.at_home()).then_some(a.from), b.str("code"), b.str("key"), d.str("id"), d.str("name"), d.str("kind"))?;
        return Ok(Some(map([("token", text(&t))]).text()));
    }
    if a.path == "/v1/setup" && post {
        let b = body()?;
        let d = b.get("device").ok_or((400, "bad"))?;
        let (token, who) = k.set_up(&b, d.str("id"), d.str("name"), d.str("kind"))?;
        return Ok(Some(map([("token", text(&token)), ("who", text(&who))]).text()));
    }
    if a.path == "/v1/login" && post {
        let (nonce, salt, rounds) = k.login(a.from, body()?.str("name"))?;
        return Ok(Some(map([("nonce", text(&nonce)), ("salt", text(&salt)), ("rounds", number(rounds))]).text()));
    }
    if let (Some(nonce), true) = (a.path.strip_prefix("/v1/login/"), post) {
        let b = body()?;
        let d = b.get("device").ok_or((400, "bad"))?;
        let (token, who) = k.signed_in(a.from, nonce, b.str("proof"), d.str("id"), d.str("name"), d.str("kind"))?;
        return Ok(Some(map([("token", text(&token)), ("who", text(&who))]).text()));
    }
    if a.path == "/v1/ask" && post {
        let b = body()?;
        let d = b.get("device").ok_or((400, "bad"))?;
        let (ask, secret, digits) = k.ask(a.from, d.str("id"), d.str("name"), d.str("kind"))?;
        return Ok(Some(map([("ask", text(&ask)), ("secret", text(&secret)), ("match", text(&digits)), ("at", text(&reachable(a)))]).text()));
    }
    let question = a.path.strip_prefix("/v1/ask/");
    if let (Some(ask), Some(secret), true) = (question, part_of(&a.query, "secret"), get) {
        let (state, token) = match k.heard(ask, secret, WAIT)? {
            Said::Wait => ("wait", None),
            Said::Yes(t) => ("yes", Some(t)),
            Said::No => ("no", None),
            Said::Old => ("old", None),
        };
        return Ok(Some(match token {
            Some(t) => map([("state", text(state)), ("token", text(&t))]).text(),
            None => map([("state", text(state))]).text(),
        }));
    }
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    let itself = home.watch.itself(a);
    #[cfg(any(target_os = "android", target_os = "ios"))]
    let itself = false;
    // A program with a key stands in the place of a device; what it may was looked at in `care::talk`.
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    let key = home.care.keys.of(&media::token(a)).map(|k| k.device).filter(|_| !itself);
    #[cfg(any(target_os = "android", target_os = "ios"))]
    let key = None;
    let keyed = key.is_some();
    // So does a guest, who gets here only to watch together.
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    let key = key.or_else(|| home.care.guests.with(&media::token(a)).map(|g| g.device).filter(|_| !itself));
    let device = if itself { String::new() } else { key.or_else(|| k.who(&a.token)).ok_or((401, "token"))? };
    let (rules, by) = (keyed || !itself && k.rules(&device), k.owner(&device));
    if !rules && crate::rights::whole(&a.method, &a.path, &device) {
        return Err((403, "own").into());
    }
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    if ["/v1/away", "/v1/care", "/v1/plugins", "/v1/library", "/v1/converter", "/v1/moving"].iter().any(|p| a.path.strip_prefix(p).is_some_and(|r| r.is_empty() || r.starts_with('/'))) {
        let b = if a.body.is_empty() { serde_json::Value::Null } else { serde_json::from_slice(&a.body).map_err(|_| (400, "bad"))? };
        return admin::answer(home, rules, &by, if get { "GET" } else { &a.method }, &format!("{}?{}", a.path, a.query), &b).map(|j| Some(j.to_string()));
    }
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    if media::taped::is_it(&a.path) {
        let b = if a.body.is_empty() { serde_json::Value::Null } else { serde_json::from_slice(&a.body).map_err(|_| (400, "bad"))? };
        return media::taped::answer(home, a, &b).map(|j| Some(j.to_string()));
    }
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    if media::shared::is_it(&a.path) {
        let b = if a.body.is_empty() { serde_json::Value::Null } else { serde_json::from_slice(&a.body).map_err(|_| (400, "bad"))? };
        return media::shared::answer(home, a, &b).map(|j| Some(j.to_string()));
    }
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    if media::live::is_it(&a.path) {
        return media::live::answer(home, a).map(|j| Some(j.to_string()));
    }
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    if plugins::is_it(&a.path) {
        return plugins::rows(home, a).map(|j| Some(j.to_string()));
    }
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    if media::time::is_it(&a.path) {
        return media::time::answer(home, a, &serde_json::from_slice(&a.body).map_err(|_| (400, "bad"))?).map(|j| Some(j.to_string()));
    }
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    if rooms::is_it(&a.path) {
        let b = if a.body.is_empty() { serde_json::Value::Null } else { serde_json::from_slice(&a.body).map_err(|_| (400, "bad"))? };
        return rooms::answer(home, a, &b).map(|j| Some(j.to_string()));
    }
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    if screens::is_it(&a.path) {
        let b = if a.body.is_empty() { serde_json::Value::Null } else { serde_json::from_slice(&a.body).map_err(|_| (400, "bad"))? };
        return screens::answer(home, a, &b).map(|j| Some(j.to_string()));
    }
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    if care::guests::is_it(&a.path) {
        let b = if a.body.is_empty() { serde_json::Value::Null } else { serde_json::from_slice(&a.body).map_err(|_| (400, "bad"))? };
        let (_, who) = media::title::person(home, a)?;
        return care::guests::answer(home, &who, &a.base(), if get { "GET" } else { &a.method }, &a.path, &b).map(|j| Some(j.to_string()));
    }
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    if a.path == "/v1/playing" && a.method == "POST" && !itself {
        care::told(home, &device, &by, &serde_json::from_slice(&a.body).map_err(|_| (400, "bad"))?)?;
        return Ok(Some("{}".into()));
    }
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    if a.path == "/v1/quick" && a.method == "POST" && !itself {
        media::quick(home, &by, &serde_json::from_slice(&a.body).map_err(|_| (400, "bad"))?)?;
        return Ok(Some("{}".into()));
    }
    if let Some(who) = a.path.strip_prefix("/v1/logins/") {
        if put {
            k.set_login(&device, who, &body()?)?;
        } else if !delete {
            return Err((404, "path").into());
        } else if !k.remove_login(&device, who)? {
            return Err((404, "login").into());
        }
        return Ok(Some("{}".into()));
    }
    if let (Some(who), true) = (a.path.strip_prefix("/v1/admins/"), put) {
        let Some(Json::Bool(yes)) = body()?.get("admin").cloned() else { return Err((400, "bad").into()) };
        k.set_admin(&device, who, yes)?;
        return Ok(Some("{}".into()));
    }
    if let Some(ask) = question {
        return match (get, post) {
            (true, _) => k.asked(ask).map(|x| Some(one(&x).text())).ok_or(No::Why(404, "old")),
            (_, true) => match body()?.get("ok") {
                Some(Json::Bool(ok)) if k.answer(ask, *ok) => Ok(Some("{}".into())),
                Some(Json::Bool(_)) => Err(No::Why(404, "old")),
                _ => Err(No::Why(400, "bad")),
            },
            _ => Err(No::Why(404, "path")),
        };
    }
    Ok(Some(match a.path.as_str() {
        "/v1/code" if post => {
            let (code, key) = k.code();
            map([("code", text(&code)), ("key", text(&key)), ("at", text(&reachable(a)))]).text()
        }
        "/v1/logins" if get => Json::List(k.logins_for(&by, rules).iter().map(|(who, name)| map([("who", text(who)), ("name", text(name))])).collect()).text(),
        "/v1/admins" if get => Json::List(k.admins().iter().map(|w| text(w)).collect()).text(),
        "/v1/devices" if get => {
            Json::List(k.devices().into_iter().map(|(id, d)| map([("id", text(&id)), ("name", text(&d.name)), ("kind", text(&d.kind)), ("seen", number(d.seen))])).collect()).text()
        }
        "/v1/sync" if post => {
            let b = body()?;
            if b.list("set").len() > MOST {
                return Err(No::Why(413, "many"));
            }
            k.sync_of((!keyed).then_some(&*device), b.int("since").unwrap_or(0).max(0) as u64, b.list("set"))?
        }
        "/v1/wait" if get => {
            let since = part_of(&a.query, "since").and_then(|s| s.parse().ok()).unwrap_or(0);
            let known: Vec<&str> = part_of(&a.query, "known").unwrap_or("").split(',').filter(|s| !s.is_empty()).collect();
            let came = part_of(&a.query, "came").map(|n| n.parse().unwrap_or(0));
            let library = part_of(&a.query, "library").map(|n| n.parse().unwrap_or(0));
            // The list of addresses a device has, by its mark; without it the device is one that keeps none.
            let at = part_of(&a.query, "at");
            home.away.came(&device, a.from, &a.way, part_of(&a.query, "tailscale"), at.is_some());
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            let room = rooms::News::of(home, a)?;
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            let taped = part_of(&a.query, "recordings").map(|n| n.parse().unwrap_or(0));
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            let who = if taped.is_some() { media::title::person(home, a)?.1 } else { String::new() };
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            let other = || room.as_ref().is_some_and(|r| r.is_new(home)) || taped.is_some_and(|m: u64| m != home.taped_news.mark());
            #[cfg(any(target_os = "android", target_os = "ios"))]
            let other = || false;
            let n = k.wait_or(since, &known, came, library, &a.token, WAIT, &|| at.is_some_and(|m| m != home.away.told().1) || other()).ok_or((401, "token"))?;
            let mut l = vec![("rev", number(n.rev)), ("asks", Json::List(n.asks.iter().map(one).collect()))];
            if came.is_some() {
                l.extend([("came", Json::List(n.came.iter().map(joined).collect())), ("last", number(n.last))]);
            }
            if library.is_some() {
                l.push(("library", number(n.library)));
            }
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            if let Some(r) = room.as_ref().filter(|r| r.is_new(home)) {
                l.push(("together", r.view(home).1));
            }
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            if taped.is_some() {
                let mark = home.taped_news.mark();
                l.extend([("recordings", number(mark)), ("needs", home.taped_news.needs(home, &who))]);
            }
            if let (Some(at), (list, mark)) = (at, home.away.told())
                && at != mark
            {
                l.extend([("addresses", list), ("at", text(&mark))]);
            }
            Json::Map(l.into_iter().map(|(k, v)| (k.to_string(), v)).collect()).text()
        }
        "/v1/films" if get => {
            let l = home.films.as_ref().map(|f| f.all()).unwrap_or_default();
            films::json(l.iter().filter(in_reach(home, &by, rules || itself)))
        }
        p if p.starts_with("/v1/film/") && get => {
            let (id, l) = (p["/v1/film/".len()..].split('/').next().unwrap_or(""), home.films.as_ref().map(|f| f.all()).unwrap_or_default());
            return if l.iter().filter(in_reach(home, &by, rules || itself)).any(|f| f.id == id) { Ok(None) } else { Err(No::Why(404, "film")) };
        }
        p => match p.strip_prefix("/v1/devices/") {
            Some(id) if delete => {
                if !k.let_go(id)? {
                    return Err(No::Why(404, "device"));
                }
                #[cfg(not(any(target_os = "android", target_os = "ios")))]
                media::gone(home, id);
                "{}".into()
            }
            _ => return Err(No::Why(404, "path")),
        },
    }))
}

/// Which films of the folder somebody may have: those that the library shows them.
fn in_reach(home: &Home, who: &str, all: bool) -> impl Fn(&&films::Film) -> bool {
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    let l = if all { None } else { media::files_for(home, who) };
    // The small Home of a TV or a phone has no library to ask.
    #[cfg(any(target_os = "android", target_os = "ios"))]
    let l = (!all && !home.keep.is_admin(who)).then(std::collections::HashSet::<PathBuf>::new);
    move |f| l.as_ref().is_none_or(|l| l.contains(&f.path))
}

/// The page of Home, by an address or a name that only a home network has. Any other name could be somebody's trick to make a page of theirs count as ours.
fn ours(origin: &str, host: &str) -> bool {
    let Some(o) = origin.strip_prefix("http://").or_else(|| origin.strip_prefix("https://")) else { return false };
    !host.is_empty() && at_home(host) && o.eq_ignore_ascii_case(host)
}
/// Whether only a home network has such a name or address. Nothing at all is what programs say that do not care.
pub fn at_home(host: &str) -> bool {
    let host = host.to_ascii_lowercase();
    let ip = host.parse::<SocketAddr>().map(|a| a.ip()).or_else(|_| host.trim_matches(['[', ']']).parse::<IpAddr>());
    let name = host.split(':').next().unwrap_or("");
    ip.map_or_else(|_| !name.contains('.') || [".local", ".lan", ".home", ".internal", ".home.arpa", ".ts.net"].iter().any(|e| name.ends_with(e)), near)
}

fn one(x: &Asked) -> Json {
    map([("ask", text(&x.id)), ("name", text(&x.name)), ("kind", text(&x.kind)), ("match", text(&x.digits))])
}

fn joined(x: &Came) -> Json {
    map([("id", text(&x.id)), ("name", text(&x.name)), ("kind", text(&x.kind))])
}

/// Where a phone at home finds this computer, for a QR code: the address the device that asks uses itself, unless that only works on this computer.
fn reachable(a: &Ask) -> String {
    if let Some(h) = a.host.parse::<SocketAddr>().ok().or_else(|| a.host.parse::<IpAddr>().ok().map(|ip| (ip, 80).into())).filter(|h| near(h.ip()) && !h.ip().to_canonical().is_loopback()) {
        return h.to_string();
    }
    own_address(Some(a.to.ip()), a.to.port()).map_or_else(|| a.host.clone(), |x| x.to_string())
}
/// This computer as others at home see it. `first` is tried before its other addresses.
pub fn own_address(first: Option<IpAddr>, port: u16) -> Option<SocketAddr> {
    // Nothing is sent: the system only says which of its addresses it would use.
    let own = |to: &str| UdpSocket::bind("0.0.0.0:0").and_then(|u| u.connect(to).and_then(|_| u.local_addr())).ok().map(|x| x.ip());
    let all = [first.map(|a| a.to_canonical()), own("192.0.2.1:9"), own("192.168.1.1:9"), own("192.168.1.1:9")];
    all.into_iter().flatten().find(|&ip| near(ip) && !ip.is_loopback()).map(|ip| (ip, port).into())
}
/// The same as a number that every machine at home understands: IPv4, and not the one of Tailscale, which TVs do not have. What the one who asks used is right also where Home cannot know it, as in a container.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn home_address(host: &str, to: SocketAddr) -> Option<SocketAddr> {
    let home = |ip: IpAddr| matches!(ip.to_canonical(), IpAddr::V4(a) if a.is_private() || a.is_link_local());
    let used = host.parse::<SocketAddr>().ok().or_else(|| host.parse::<IpAddr>().ok().map(|ip| (ip, 80).into()));
    let own = |first| own_address(first, to.port()).filter(|a| home(a.ip()));
    used.filter(|a| home(a.ip())).or_else(|| own(Some(to.ip()).filter(|ip| home(*ip)))).map(|a| (a.ip().to_canonical(), a.port()).into())
}
/// The same for a page: what the browser has in its line of address, when that is something to show.
fn shown(a: &Ask) -> String {
    let good = !a.host.is_empty() && a.host.len() < 80 && a.host.bytes().all(|b| b.is_ascii_alphanumeric() || b".:-[]".contains(&b)) && !a.host.starts_with("localhost");
    let host = if good && !a.host.starts_with("127.") { a.host.clone() } else { reachable(a) };
    if host.bytes().all(|b| b.is_ascii_alphanumeric() || b".:-[]".contains(&b)) { host } else { a.to.to_string() }
}

/// The page behind a QR code: it opens the app. What is after the # stays on the phone.
fn link(join: bool, nonce: &str) -> String {
    let (what, name, title) = if join { ("join", "key", "Join in LectusPlay") } else { ("allow", "ask", "Let it in") };
    format!(
        "<!doctype html><html lang=en><meta charset=utf-8><meta name=viewport content='width=device-width'><title>LectusPlay</title>\
<style>body{{background:radial-gradient(120% 60% at 80% 0,#4c1d95,#000 75%) #000 no-repeat;color:#c9c3d6;font:17px/1.45 system-ui,sans-serif;margin:0;min-height:100svh;display:flex;flex-direction:column;justify-content:center;padding:0 28px;box-sizing:border-box}}h1{{font-size:34px;line-height:1.15;color:#fff;margin:0 0 28px}}a{{display:block;background:#7c3aed;color:#fff;font-weight:600;text-align:center;text-decoration:none;border-radius:28px;padding:16px}}p{{font-size:15px;margin:22px 0 0}}</style>\
<h1>{title}</h1><a id=a hidden>Open LectusPlay</a><p id=p>This code is too old. Scan the one that shows now.</p>\
<script nonce={nonce}>var k=location.hash.slice(1);if(/^[0-9a-f]{{16,32}}$/.test(k)){{a.href='lectusplay://{what}?at='+encodeURIComponent(location.host)+'&{name}='+k;a.hidden=false;p.textContent='Nothing happens? Install LectusPlay on this phone, then scan the code again.';location.href=a.href}}</script></html>"
    )
}

/// `bytes=5-9`, `5-` or `-5`, as the first byte and the one after the last; Err when it lies outside.
fn range(r: &str, size: u64) -> Result<Option<(u64, u64)>, ()> {
    let Some((a, b)) = r.strip_prefix("bytes=").and_then(|r| r.split_once('-')) else { return Ok(None) };
    let (from, to) = match (a.trim().parse::<u64>(), b.trim().parse::<u64>()) {
        (Ok(a), Ok(b)) if a <= b => (a, b.saturating_add(1).min(size)),
        (Ok(a), Err(_)) if b.trim().is_empty() => (a, size),
        (Err(_), Ok(b)) if a.trim().is_empty() => (size.saturating_sub(b), size),
        _ => return Ok(None), // several at once, or nonsense: all of it is a good answer too
    };
    if from < to { Ok(Some((from, to))) } else { Err(()) }
}

fn film(s: &mut TcpStream, home: &Home, a: &Ask, with: bool) -> io::Result<()> {
    let all = home.films.as_ref().map(|f| f.all()).unwrap_or_default();
    let mut p = a.path["/v1/film/".len()..].split('/');
    let id = p.next().unwrap_or("");
    let film = all.iter().find(|f| f.id == id);
    let path = match (film, p.next(), p.next(), p.next()) {
        (Some(f), None, None, None) => Some(&f.path),
        (Some(f), Some("subs"), Some(n), None) => n.parse().ok().and_then(|n: usize| f.subs.get(n)).map(|s| &s.2),
        _ => None,
    };
    let Some(path) = path else { return say(s, 404, "application/json", "", &why("film"), with) };
    file(s, home, path, films::sort_of(&path.extension().unwrap_or_default().to_string_lossy().to_lowercase()), "", &a.range, with)
}

const STILL: &str = "Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; img-src data:; sandbox\r\n";
/// A file, or the part of it that was asked for.
fn file(s: &mut TcpStream, home: &Home, path: &std::path::Path, sort: &str, more: &str, asked: &str, with: bool) -> io::Result<()> {
    send(s, path, sort, more, asked, with, &mut || !home.keep.all().over)
}
/// As long as it `goes`.
fn send(s: &mut TcpStream, path: &std::path::Path, sort: &str, more: &str, asked: &str, with: bool, goes: &mut dyn FnMut() -> bool) -> io::Result<()> {
    let json = "application/json";
    let Ok(mut file) = File::open(path) else { return say(s, 404, json, "", &why("file"), with) };
    let about = file.metadata()?;
    let size = about.len();
    // Whoever goes on with a film after a break sees by it whether it is still the same file.
    let tag = match about.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()) {
        Some(t) if !more.contains("ETag:") => format!("ETag: \"{:x}-{size:x}\"\r\n", t.as_micros()),
        _ => String::new(),
    };
    let (code, from, to) = match range(asked, size) {
        Ok(None) => (200, 0, size),
        Ok(Some((a, b))) => (206, a, b),
        Err(()) => return say(s, 416, json, &format!("Content-Range: bytes */{size}\r\n"), "", with),
    };
    // Whatever is no film or sound is only shown and never runs, also a drawing with a script in it that is opened by itself.
    let safe = if sort.starts_with("video/") || sort.starts_with("audio/") || more.contains("Content-Security-Policy") { "" } else { STILL };
    let part = if code == 206 { format!("Content-Range: bytes {from}-{}/{size}\r\n", to - 1) } else { String::new() };
    let head = format!(
        "HTTP/1.1 {code} {}\r\nContent-Type: {sort}\r\nContent-Length: {}\r\nAccept-Ranges: bytes\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n{more}{safe}{tag}{part}\r\n",
        word(code),
        to - from
    );
    s.write_all(head.as_bytes())?;
    if with {
        // A player that is paused reads nothing for a long time.
        s.set_write_timeout(Some(Duration::from_secs(4 * 3600)))?;
        file.seek(SeekFrom::Start(from))?;
        let mut left = to - from;
        while left > 0 && goes() {
            let n = io::copy(&mut (&mut file).take(left.min(1 << 20)), s)?;
            if n == 0 {
                break;
            }
            left -= n;
        }
    }
    Ok(())
}

#[cfg(test)]
pub mod tests {
    use super::*;

    #[test]
    fn only_from_near() {
        for a in ["192.168.1.20", "10.1.2.3", "172.31.0.1", "127.0.0.1", "169.254.3.4", "100.64.0.1", "100.127.255.1", "::1", "fe80::1", "fd7a:115c:a1e0::1", "::ffff:192.168.1.3"] {
            assert!(near(a.parse().unwrap()), "{a}");
        }
        for a in ["8.8.8.8", "172.32.0.1", "100.63.0.1", "100.128.0.1", "2001:db8::1", "::ffff:8.8.8.8", "0.0.0.0"] {
            assert!(!near(a.parse().unwrap()), "{a}");
        }
    }

    #[test]
    fn ranges() {
        assert_eq!(range("", 10), Ok(None));
        assert_eq!(range("bytes=0-0", 10), Ok(Some((0, 1))));
        assert_eq!(range("bytes=4-", 10), Ok(Some((4, 10))));
        assert_eq!(range("bytes=-3", 10), Ok(Some((7, 10))));
        assert_eq!(range("bytes=-30", 10), Ok(Some((0, 10))));
        assert_eq!(range("bytes=4-99", 10), Ok(Some((4, 10))));
        assert_eq!(range("bytes=10-", 10), Err(()));
        assert_eq!(range("bytes=1-2,4-5", 10), Ok(None));
        assert_eq!(range("bytes=5-2", 10), Ok(None));
    }

    /// The code and all of the answer; 0 when there was none.
    pub fn ask_bytes(port: u16, s: &str) -> Vec<u8> {
        let mut c = TcpStream::connect(("127.0.0.1", port)).unwrap();
        c.write_all(s.as_bytes()).unwrap();
        let mut b = vec![];
        c.read_to_end(&mut b).unwrap();
        b
    }
    pub fn ask(port: u16, s: &str) -> (u16, String) {
        let b = String::from_utf8_lossy(&ask_bytes(port, s)).into_owned(); // the web app comes packed
        (b.get(9..12).map_or(0, |c| c.parse().unwrap()), b)
    }

    #[test]
    fn over_the_line() {
        let d = std::env::temp_dir().join(format!("lp-web-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let f = d.join("films/Old ones");
        std::fs::create_dir_all(&f).unwrap();
        std::fs::create_dir_all(d.join("films/.hidden")).unwrap();
        std::fs::write(f.join("Faust.mkv"), "another").unwrap();
        std::fs::write(f.join("Nosferatu.mkv"), "0123456789").unwrap();
        std::fs::write(f.join("Nosferatu.en.srt"), "1").unwrap();
        std::fs::write(f.join("Nosferatu 2.srt"), "no").unwrap();
        std::fs::write(f.join("notes.txt"), "no").unwrap();
        std::fs::write(d.join("films/.hidden/x.mkv"), "no").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(d.join("films"), f.join("round")).unwrap();
        let keep = Keep::open(&d.join("data"), "Anna's <Home>").unwrap();
        let l = listen(0).unwrap();
        let port = l.local_addr().unwrap().port();
        let d2 = d.clone();
        std::thread::spawn(move || serve(l, Arc::new(Home::new(keep, Some(Films::new(d.join("films"))), &d.join("data"))), &AtomicBool::new(false)));
        assert!(answers(port));
        let at = |path: &str, host: &str, agent: &str| ask(port, &format!("GET {path} HTTP/1.1\r\nHost: {host}\r\nUser-Agent: {agent}\r\n\r\n")).1;
        let page = |host: &str, agent: &str| at(if agent.contains("AFT") { "/" } else { "/get" }, host, agent);
        // The page before this one was called /manage.
        assert!(ask(port, "GET /manage HTTP/1.1\r\n\r\n").1.contains("\r\nLocation: /\r\n"));
        assert!(page("192.168.1.20:18333", "Mozilla (Linux; Android 9; AFTMM)").contains("Install</a>"));
        let l = format!(
            "{{\"name\":\"Anna\",\"salt\":\"{}\",\"rounds\":100000,\"stored\":\"{}\",\"device\":{{\"id\":\"00112233aabbccee\",\"name\":\"Safari\",\"kind\":\"browser\"}}}}",
            "0a".repeat(16),
            "0b".repeat(32)
        );
        let setup = |host: &str, origin: &str| ask(port, &format!("POST /v1/setup HTTP/1.1\r\nHost: {host}\r\nOrigin: {origin}\r\nContent-Length: {}\r\n\r\n{l}", l.len()));
        // Another page, also one whose own name leads here, cannot take the home over.
        for (host, origin) in
            [("192.168.1.20:18333", "http://bad.example"), ("bad.example:18333", "http://bad.example:18333"), ("192.168.1.20:18333", "null"), ("192.168.1.20:18333", "http://192.168.1.20")]
        {
            assert_eq!(setup(host, origin).0, 403, "{host} {origin}");
        }
        let hello = || ask(port, "GET /v1/hello HTTP/1.1\r\n\r\n").1;
        assert!(hello().contains("\"new\":true"));
        let made = setup("nas.local:18333", "http://nas.local:18333");
        assert!(made.0 == 200 && made.1.contains("\"who\":\"0\""), "{}", made.1);
        assert_eq!(setup("nas.local:18333", "http://nas.local:18333").0, 403);
        assert!(hello().contains("\"new\":false") && hello().contains("\"logins\":true"));
        let p = page("192.168.1.20:18333", "Mozilla (Macintosh)");
        assert!(p.contains("Type <b>192.168.1.20:18333</b>") && p.contains("Download for Mac") && p.contains("font-src data:") && !p.contains("Install</a>"));
        assert!(page("192.168.1.20:18333", "Mozilla (Linux; Android 9; AFTMM)").contains("Install</a>"));
        assert!(!page("<script>", "").contains("<script>"));
        assert!(!page("localhost:18333", "").contains("localhost"));
        // The apps: from here when they are here, and nothing but them.
        let g = ask(port, "GET /get/LectusPlay-TV.apk HTTP/1.1\r\n\r\n");
        assert!(g.0 == 302 && g.1.contains("Location: https://github.com/anasdorbani/lectusplay/releases/latest/download/LectusPlay-TV.apk\r\n"), "{}", g.1);
        std::fs::create_dir_all(d2.join("data/apps")).unwrap();
        std::fs::write(d2.join("data/apps/LectusPlay-TV.apk"), "an app").unwrap();
        std::fs::write(d2.join("data/apps/secret"), "no").unwrap();
        let g = ask(port, "GET /get/LectusPlay-TV.apk HTTP/1.1\r\n\r\n").1;
        assert!(g.ends_with("\r\n\r\nan app") && g.contains("vnd.android.package-archive") && g.contains("attachment; filename=\"LectusPlay-TV.apk\""));
        for f in ["secret", "../home.jsonl", "..%2fhome.jsonl", ""] {
            assert_eq!(ask(port, &format!("GET /get/{f} HTTP/1.1\r\n\r\n")).0, 404);
        }
        let join = |more: &str| {
            ask(port, &format!("POST /v1/join HTTP/1.1\r\n{more}Content-Length: 88\r\n\r\n{:<88}", "{\"code\":\"\",\"device\":{\"id\":\"00112233aabbccdd\",\"name\":\"TV\",\"kind\":\"tv\"}}"))
        };
        assert_eq!(join("Origin: http://bad.example\r\n").0, 403);
        assert_eq!(join("").0, 403, "with an account, nobody joins without a code");
        let owner = Json::read(made.1.split("\r\n\r\n").nth(1).unwrap()).unwrap().str("token").to_string();
        let c = ask(port, &format!("POST /v1/code HTTP/1.1\r\nAuthorization: Bearer {owner}\r\n\r\n")).1;
        let c = Json::read(c.split("\r\n\r\n").nth(1).unwrap()).unwrap().str("code").to_string();
        let b = format!("{{\"code\":\"{c}\",\"device\":{{\"id\":\"00112233aabbccdd\",\"name\":\"TV\",\"kind\":\"tv\"}}}}");
        let j = ask(port, &format!("POST /v1/join HTTP/1.1\r\nContent-Length: {}\r\n\r\n{b}", b.len()));
        assert_eq!(j.0, 200, "{}", j.1);
        assert_eq!(join("").0, 403);
        let t = Json::read(j.1.split("\r\n\r\n").nth(1).unwrap()).unwrap().str("token").to_string();
        let get = |path: &str, more: &str| ask(port, &format!("GET {path} HTTP/1.1\r\nAuthorization: Bearer {t}\r\n{more}\r\n"));
        assert_eq!(ask(port, "GET /v1/films HTTP/1.1\r\n\r\n").0, 401);
        let films = get("/v1/films", "").1;
        let films = Json::read(films.split("\r\n\r\n").nth(1).unwrap()).unwrap();
        assert_eq!(films.list("films").len(), 2);
        // The second one, too: 0.3.0 only found the first.
        assert!(get(&format!("/v1/film/{}", films.list("films")[0].str("id")), "").1.ends_with("\r\n\r\nanother"));
        let one = &films.list("films")[1];
        assert_eq!((one.str("name"), one.str("folder"), one.int("size"), one.list("subs").len()), ("Nosferatu", "Old ones", Some(10), 1));
        let path = format!("/v1/film/{}", one.str("id"));
        let r = get(&path, "Range: bytes=2-4\r\n");
        assert!(r.0 == 206 && r.1.ends_with("\r\n\r\n234") && r.1.contains("Content-Range: bytes 2-4/10") && r.1.contains("video/x-matroska"));
        assert!(ask(port, &format!("GET {path}?token={t} HTTP/1.1\r\n\r\n")).1.ends_with("0123456789"));
        assert_eq!(ask(port, &format!("GET {path} HTTP/1.1\r\n\r\n")).0, 401);
        assert_eq!(get(&path, "Range: bytes=10-\r\n").0, 416);
        assert!(get(&format!("{path}/subs/0"), "").1.ends_with("\r\n\r\n1"));
        for p in ["/v1/film/../x", "/v1/film/zz", "/v1/nothing"] {
            assert_eq!(get(p, "").0, 404);
        }
        assert_eq!(get(&format!("{path}/subs/7"), "").0, 404);
        assert_eq!(ask(port, "nonsense\r\n\r\n").0, 400);
        assert_eq!(ask(port, "POST /v1/sync HTTP/1.1\r\nContent-Length: 9999999\r\n\r\n").0, 413);
        let head = ask(port, &format!("HEAD {path}?token={t} HTTP/1.1\r\n\r\n")).1;
        assert!(head.contains("Content-Length: 10") && head.ends_with("\r\n\r\n"));
    }

    #[test]
    fn let_in_with_a_phone() {
        let d = std::env::temp_dir().join(format!("lp-ask-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let keep = Keep::open(&d, "x").unwrap();
        let t = keep.join("", "", "00112233aabbccdd", "Phone", "phone").unwrap();
        let l = listen(0).unwrap();
        let port = l.local_addr().unwrap().port();
        let home = Arc::new(Home::new(keep, None, &d));
        std::thread::spawn(move || serve(l, home, &AtomicBool::new(false)));
        let say = |method: &str, path: &str, host: &str, token: &str, body: &str| {
            let (c, b) = ask(port, &format!("{method} {path} HTTP/1.1\r\nHost: {host}\r\nAuthorization: Bearer {token}\r\nContent-Length: {}\r\n\r\n{body}", body.len()));
            (c, Json::read(b.split("\r\n\r\n").nth(1).unwrap()).unwrap_or(Json::Null))
        };
        let c = say("POST", "/v1/code", "192.168.1.20:18333", &t, "").1;
        assert_eq!((c.str("code").len(), c.str("key").len(), c.str("at")), (6, 32, "192.168.1.20:18333"));
        for host in ["localhost:18333", "127.0.0.1:18333", "8.8.8.8:18333"] {
            let at = say("POST", "/v1/code", host, &t, "").1.str("at").to_string();
            assert!(at == host || at.ends_with(&format!(":{port}")) && !at.starts_with("127."), "{at}");
        }
        let q = say("POST", "/v1/ask", "192.168.1.20:18333", "", "{\"device\":{\"id\":\"ffffffffffffffff\",\"name\":\"Fire TV\",\"kind\":\"tv\"}}").1;
        let path = format!("/v1/ask/{}", q.str("ask"));
        assert_eq!(q.str("at"), "192.168.1.20:18333");
        assert_eq!(say("GET", &path, "x", "", "").0, 401);
        assert_eq!(say("POST", &path, "x", "", "{\"ok\":true}").0, 401);
        let w = say("GET", "/v1/wait?since=0", "x", &t, "").1;
        assert_eq!(w.list("asks").len(), 1);
        assert_eq!(say("GET", &path, "x", &t, "").1.str("match"), q.str("match"));
        assert_eq!(say("POST", &path, "x", &t, "{}").0, 400);
        assert_eq!(say("POST", &path, "x", &t, "{\"ok\":true}").0, 200);
        assert_eq!(say("POST", &path, "x", &t, "{\"ok\":false}").0, 404);
        let a = say("GET", &format!("{path}?secret={}", q.str("secret")), "x", "", "").1;
        assert_eq!(a.str("state"), "yes");
        assert_eq!(say("GET", "/v1/devices", "x", a.str("token"), "").0, 200);
        assert!(w.get("came").is_none() && w.get("last").is_none());
        let last = say("GET", "/v1/wait?since=9&came=", "x", &t, "").1.int("last").unwrap();
        let n = say("GET", &format!("/v1/wait?since=9&came={}", last - 1), "x", &t, "").1;
        assert_eq!((n.list("came").len(), n.list("came")[0].text().as_str(), n.int("last")), (1, "{\"id\":\"ffffffffffffffff\",\"kind\":\"tv\",\"name\":\"Fire TV\"}", Some(last)));
        // Signing in, as docs/home.md says it.
        use crate::login::{hex, key, stored, turned, unhex};
        let salt = "00112233445566778899aabbccddeeff";
        let k = key("correct horse", &unhex(salt).unwrap(), 100_000);
        assert_eq!(say("GET", "/v1/hello", "x", "", "").1.get("logins"), None);
        let l = format!("{{\"name\":\"Sam\",\"salt\":\"{salt}\",\"rounds\":100000,\"stored\":\"{}\"}}", hex(&stored(&k)));
        assert_eq!(
            [say("PUT", "/v1/logins/0", "x", "", &l).0, say("PUT", "/v1/logins/0", "x", &t, &l).0, say("PUT", "/v1/logins/7", "x", &t, &l).0, say("GET", "/v1/logins/0", "x", &t, "").0],
            [401, 200, 409, 404]
        );
        assert!(say("GET", "/v1/hello", "x", "", "").1.yes("logins"));
        assert_eq!(say("GET", "/v1/logins", "x", &t, "").1.text(), "[{\"name\":\"Sam\",\"who\":\"0\"}]");
        let begun = say("POST", "/v1/login", "x", "", "{\"name\":\"sam\"}").1;
        assert_eq!((begun.str("salt"), begun.int("rounds"), begun.str("nonce").len()), (salt, Some(100_000), 32));
        let id = "eeeeeeeeeeeeeeee";
        let proof = hex(&turned(&k, &stored(&k), begun.str("nonce"), id));
        let end = |p: &str| say("POST", &format!("/v1/login/{}", begun.str("nonce")), "x", "", &format!("{{\"proof\":\"{p}\",\"device\":{{\"id\":\"{id}\",\"name\":\"Mac\",\"kind\":\"computer\"}}}}"));
        let got = end(&proof).1;
        assert_eq!((got.str("who"), say("GET", "/v1/logins", "x", got.str("token"), "").0), ("0", 200));
        assert_eq!((end(&proof).0, end(&proof).1.str("why")), (403, "login"));
        for _ in 0..5 {
            let n = say("POST", "/v1/login", "x", "", "{\"name\":\"Sam\"}").1;
            say("POST", &format!("/v1/login/{}", n.str("nonce")), "x", "", &format!("{{\"proof\":\"{proof}\",\"device\":{{\"id\":\"{id}\",\"name\":\"Mac\",\"kind\":\"computer\"}}}}"));
        }
        let wait = say("POST", "/v1/login", "x", "", "{\"name\":\"Sam\"}");
        assert!(wait.0 == 429 && wait.1.int("wait").is_some_and(|n| n > 290), "{:?}", wait.1);
        assert_eq!([say("DELETE", "/v1/logins/0", "x", &t, "").0, say("DELETE", "/v1/logins/0", "x", &t, "").0], [200, 404]);
        for (p, has) in [("/j", "lectusplay://join?at="), ("/a", "lectusplay://allow?at=")] {
            let b = ask(port, &format!("GET {p} HTTP/1.1\r\nHost: x\r\n\r\n")).1;
            assert!(b.contains(has) && b.contains("script-src 'nonce-"), "{b}");
        }
        std::fs::remove_dir_all(&d).unwrap();
    }
}
