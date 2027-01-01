//! Jellyfin, Emby and the library of LectusPlay Home (jellyfin/home.rs): finding a server at home, signing in, its films, shows and channels as a [`List`], what plays and how, and the places kept with it.
//! Written for Jellyfin 12.4 and Emby 4.9. Both have the same roots; where they differ, `emby` decides. A token goes into a header and is never part of a [`Problem`].

use crate::address::{base, enc, shown, web};
use crate::json::Json;
use crate::lists::{Facts, List, Writer, about};
use crate::names::{self, Name, mark};
use crate::net::{Ask, Cancel, Fail, Post, send};
use crate::problem::{Problem, ProblemKind};
use crate::{Episode, Kind, Programme, Progress, read_name};
use std::collections::HashSet;
use std::net::{Ipv4Addr, UdpSocket};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, mpsc};
use std::time::{Duration, Instant};

mod home;
mod loads;
mod plays;
mod plex;
mod title;
pub use home::{HOME_PICTURE, home_library};
pub use loads::LoadOffer;
pub(crate) use loads::Made;
pub use plays::Plays;
pub use plex::{PlexPerson, PlexServer, plex_people, plex_picture, plex_servers, plex_start, plex_switch, plex_wait};
pub use title::{Chapter, Collection, Extra, More, Role, Someone, Timeline};

/// Parts such as the intro by name, begin and end, in ms.
type Parts = Vec<(&'static str, i64, i64)>;
type On<'a> = &'a (dyn Fn(Progress) + Send + Sync);

/// This app, as a server lists it among its devices.
#[derive(Clone, Debug, Default)]
pub struct Device {
    /// Made once, the same for ever.
    pub id: String,
    pub name: String,
    pub version: String,
    /// It decodes everything (libmpv). Without it only what every phone can is taken as it is; the server converts the rest.
    pub all: bool,
    /// What it can do, when that is known; does not matter with `all`.
    pub plays: Plays,
}

/// A server that answered.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Place {
    pub address: String,
    pub id: String,
    pub name: String,
    pub version: String,
    pub emby: bool,
    /// It is LectusPlay Home.
    pub lectus: bool,
    /// A Plex Media Server: jellyfin/plex.rs.
    pub plex: bool,
}

/// Somebody the server shows before signing in.
#[derive(Clone, Debug, PartialEq)]
pub struct Person {
    pub name: String,
    pub picture: String,
    pub password: bool,
}

/// What signing in gives. Printing it does not show the token.
#[derive(Clone, Default, PartialEq)]
pub struct Pass {
    pub user: String,
    pub user_id: String,
    pub token: String,
}
impl std::fmt::Debug for Pass {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "Pass of {:?}", self.user)
    }
}

/// Six digits to type on a device that is signed in, and what to ask with whether that was done.
#[derive(Clone)]
pub struct Quick {
    pub code: String,
    pub secret: String,
}

/// What plays, so that the server can be told about it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Session {
    pub item: String,
    pub source: String,
    pub play: String,
    pub live: String,
    pub converted: bool,
    /// Why, in words; may be "".
    pub why: String,
}

/// Subtitles beside a film.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Outside {
    pub url: String,
    pub language: String,
    pub name: String,
    /// A file that lies there beside the film, and not one taken out of it.
    pub beside: bool,
}

/// Where something plays, with all that belongs to it. The address or the headers hold the token: never log or show them.
#[derive(Clone, Default)]
pub struct Playable {
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub subtitles: Vec<Outside>,
    /// Where the intro, the recap and the credits are, a line for each as a TV service would send them: "introstartms=5000".
    pub times: String,
    pub chapters: Vec<Chapter>,
    pub timeline: Option<Timeline>,
    /// Bits a second of the file itself, 0 when nobody knows.
    pub bits: i64,
    /// Its height, for a wide film that of a usual one as wide; 0 when nobody knows.
    pub high: i32,
    /// The server can make it smaller.
    pub makes: bool,
    pub session: Session,
}

/// How far somebody is, as the server keeps it. In seconds, `when` in milliseconds since 1970.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    /// The film or the show.
    pub title: String,
    pub kind: Kind,
    pub episode: Option<Episode>,
    pub at: i64,
    pub length: i64,
    pub done: bool,
    pub when: i64,
    /// Not begun: only the server's word for what comes next in a show.
    pub next: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tell {
    Start,
    Progress,
    Stop,
}

const TICKS: i64 = 10_000;
const PAGE: usize = 200;
/// How high a picture may be for so many bits a second; 0 for any.
fn high_for(bits: u32) -> u32 {
    match bits {
        ..=2_000_000 => 480,
        2_000_001..=5_000_000 => 720,
        5_000_001..=10_000_000 => 1080,
        _ => 0,
    }
}
/// "id~4000000" taken apart.
pub fn wanted(id: &str) -> (&str, Option<u32>) {
    id.split_once('~').map_or((id, None), |(a, b)| (a, b.parse().ok()))
}

fn seconds(n: u64) -> Duration {
    Duration::from_secs(n)
}
fn quote(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o += "\\\"",
            '\\' => o += "\\\\",
            c if c < ' ' => o += &format!("\\u{:04x}", c as u32),
            c => o.push(c),
        }
    }
    o + "\""
}
fn long(j: &Json, k: &str) -> i64 {
    j.text(k).parse::<f64>().map_or(0, |x| x as i64)
}
fn yes(j: &Json, k: &str) -> bool {
    j.get(k) == Some(&Json::Bool(true))
}
fn list<'a>(j: &'a Json, k: &str) -> &'a [Json] {
    if let Some(Json::List(l)) = j.get(k) { l } else { &[] }
}
fn time(s: &str) -> i64 {
    // Emby leaves the "Z" out at times.
    s.parse::<jiff::Timestamp>().or_else(|_| format!("{s}Z").parse()).map_or(0, |t| t.as_millisecond())
}
/// Several words of one field.
fn words(j: &Json, k: &str) -> String {
    list(j, k).iter().filter_map(|x| if let Json::Text(s) = x { Some(s.as_str()) } else { None }).collect::<Vec<_>>().join(", ")
}
fn people(j: &Json, kinds: &[&str]) -> String {
    list(j, "People").iter().filter(|p| kinds.contains(&p.text("Type").as_str())).take(8).map(|p| p.text("Name")).collect::<Vec<_>>().join(", ")
}

fn count(n: &mut u32, on: On) {
    *n += 1;
    if n.is_multiple_of(100) || *n == 1 {
        on(Progress::Count(*n));
    }
}

/// Who asks. Jellyfin 12 only knows this header, with its values written as in an address.
fn header(d: &Device, emby: bool, token: &str) -> Vec<(&'static str, String)> {
    let safe = |s: &str| if emby { s.chars().filter(|c| c.is_ascii() && *c != '"').collect() } else { enc(s) };
    let mut h = format!("{} Client=\"LectusPlay\", Device=\"{}\", DeviceId=\"{}\", Version=\"{}\"", if emby { "Emby" } else { "MediaBrowser" }, safe(&d.name), safe(&d.id), safe(&d.version));
    if !token.is_empty() {
        h += &format!(", Token=\"{}\"", safe(token));
    }
    let mut l = vec![("Authorization", h)];
    if emby && !token.is_empty() {
        l.push(("X-Emby-Token", token.to_string()));
    }
    l
}

fn agent(d: &Device) -> String {
    format!("LectusPlay/{}", if d.version.is_empty() { "1.0" } else { &d.version })
}

fn call(url: &str, method: &str, headers: &[(&'static str, String)], body: &str, agent: &str, (connect, wait): (u64, u64), cancel: &Cancel) -> Result<(u16, Vec<u8>), Fail> {
    let ask = Ask { agent, headers: None, connect: seconds(connect), wait: seconds(wait), cancel };
    let mut h: Vec<(&str, &str)> = headers.iter().map(|x| (x.0, x.1.as_str())).collect();
    if !body.is_empty() {
        h.push(("Content-Type", "application/json"));
    }
    send(url, &ask, &Post { method, headers: &h, body }, 64 << 20)
}

fn why(f: Fail, address: &str) -> Problem {
    let host = shown(address);
    match f {
        Fail::Cancelled => Problem::cancelled(),
        Fail::Unsafe => Problem::server(format!("{host} could not prove that it is who it says, so nothing was sent to it. At home, try its address with http:// in front."), "Not safe"),
        Fail::Refused(c) if c >= 500 => Problem::server(format!("Your server has a problem (error {c}). It may still be starting: try again in a minute."), format!("Error {c}")),
        Fail::Refused(c) => Problem::server(format!("Your server answered with error {c}."), format!("Error {c}")),
        Fail::Bad => Problem::server(format!("{host} answered, but it is not a Jellyfin or Emby server."), "Not a media server"),
        _ => Problem::server(format!("No answer from {host}. Is the server on, and are you on the same network?"), "No answer"),
    }
}

// ---------------------------------------------------------------- before signing in

fn info(address: &str, agent: &str, waits: (u64, u64), cancel: &Cancel) -> Result<Place, Fail> {
    let (code, b) = call(&format!("{address}/System/Info/Public"), "GET", &[], "", agent, waits, cancel)?;
    if code >= 400 {
        return Err(if code >= 500 { Fail::Refused(code) } else { Fail::Bad });
    }
    let j = Json::read(&b[..]).map_err(|_| Fail::Bad)?;
    let (id, version) = (j.text("Id"), j.text("Version"));
    if id.is_empty() || version.is_empty() {
        return Err(Fail::Bad);
    }
    let lectus = !j.text("LectusPlay").is_empty();
    Ok(Place {
        plex: false,
        address: address.into(),
        lectus,
        emby: !lectus && !j.text("ProductName").contains("Jellyfin"),
        name: Some(j.text("ServerName")).filter(|n| !n.is_empty()).unwrap_or_else(|| shown(address)),
        id,
        version,
    })
}

/// Looks at what somebody typed: "192.168.1.5", "nas:8096", "https://films.example.com/web/index.html".
pub fn look(typed: &str, version: &str, cancel: &Cancel) -> Result<Place, Problem> {
    let typed = typed.trim();
    let whole = web(typed);
    let a = base(whole.split(['?', '#']).next().unwrap_or(""));
    let mut a = a.as_str();
    for end in ["/index.html", "/web", "/emby"] {
        a = a.strip_suffix(end).unwrap_or(a).trim_end_matches('/');
    }
    let Some(u) = crate::address::Url::parse(a) else { return Err(Problem::server("Type the address of your server, such as 192.168.1.5.", "No address")) };
    let host = if u.host.contains(':') { format!("[{}]", u.host) } else { u.host.clone() };
    let path = u.path.trim_end_matches('/');
    let port = a.split("://").nth(1).unwrap_or("").split('/').next().unwrap_or("").trim_start_matches(&host).starts_with(':');
    let mut l = vec![];
    if typed.contains("://") {
        l.push(a.to_string());
        if !port {
            l.push(format!("http://{host}:8096{path}"));
        }
        // Many send plain requests on to the safe address.
        l.push(format!("https://{}{path}", u.place()));
    } else if port {
        l.extend([a.to_string(), format!("https://{}{path}", u.place())]);
    } else {
        l.extend([format!("http://{host}:8096{path}"), format!("https://{host}{path}"), a.to_string()]);
    }
    let mut had = HashSet::new();
    l.retain(|a| had.insert(a.clone()));
    let agent = agent(&Device { version: version.into(), ..Device::default() });
    let all = cancel.child();
    let (to, from) = mpsc::channel();
    for (i, a) in l.iter().cloned().enumerate() {
        let (to, agent, all) = (to.clone(), agent.clone(), all.clone());
        std::thread::spawn(move || drop(to.send((i, info(&a, &agent, (6, 10), &all)))));
    }
    drop(to);
    let mut fail: Option<(usize, Fail)> = None;
    for (i, r) in from {
        match r {
            Ok(p) => {
                all.cancel();
                return Ok(p);
            }
            Err(f) if f == Fail::Cancelled && cancel.is_cancelled() => return Err(Problem::cancelled()),
            // Somebody who answers says more than nobody.
            Err(f) => {
                let much = |f: Fail| match f {
                    Fail::Refused(_) => 3,
                    Fail::Unsafe => 2,
                    Fail::Bad => 1,
                    _ => 0,
                };
                if fail.is_none_or(|(k, g)| (much(f), k) > (much(g), i)) {
                    fail = Some((i, f));
                }
            }
        }
    }
    let (i, f) = fail.unwrap_or((0, Fail::Unreachable));
    Err(why(f, &l[i]))
}

/// Servers in the home network, told as they are found. `own` are this device's addresses there; `shout` asks everybody at once, which an iPhone does not allow.
pub fn find_servers(own: &[String], shout: Option<u16>, port: u16, version: &str, cancel: &Cancel, on: &(dyn Fn(Place) + Sync)) {
    let agent = agent(&Device { version: version.into(), ..Device::default() });
    let had: Mutex<HashSet<String>> = Mutex::default();
    let look = |address: &str, waits| {
        if let Ok(p) = info(address, &agent, waits, cancel)
            && had.lock().unwrap_or_else(|e| e.into_inner()).insert(p.id.clone())
        {
            on(p);
        }
    };
    let own: Vec<Ipv4Addr> = own.iter().filter_map(|a| a.parse().ok()).filter(|a: &Ipv4Addr| a.is_private()).collect();
    let mut all: Vec<String> = vec![];
    for a in &own {
        let [x, y, z, _] = a.octets();
        all.extend((1..255).map(|n| format!("{x}.{y}.{z}.{n}")));
    }
    let mut once = HashSet::new();
    all.retain(|a| once.insert(a.clone()));
    let next = AtomicUsize::new(0);
    std::thread::scope(|s| {
        if shout.is_some() {
            s.spawn(|| {
                let mut said = HashSet::new();
                for a in shouted(&own, shout.unwrap_or(0), cancel) {
                    if said.insert(a.clone()) {
                        look(&a, (3, 5));
                    }
                }
            });
        }
        for _ in 0..64.min(all.len()) {
            s.spawn(|| {
                while let Some(a) = all.get(next.fetch_add(1, Ordering::Relaxed)).filter(|_| !cancel.is_cancelled()) {
                    let open = a.parse::<Ipv4Addr>().is_ok_and(|ip| std::net::TcpStream::connect_timeout(&(ip, port).into(), Duration::from_millis(500)).is_ok());
                    if open {
                        look(&format!("http://{a}:{port}"), (3, 5));
                    }
                }
            });
        }
    });
}

/// The addresses of those who answer.
fn shouted(own: &[Ipv4Addr], port: u16, cancel: &Cancel) -> Vec<String> {
    let mut out = vec![];
    let lines: Vec<UdpSocket> = own.iter().copied().chain([Ipv4Addr::UNSPECIFIED]).filter_map(|a| UdpSocket::bind((a, 0)).ok()).collect();
    for s in &lines {
        let _ = s.set_broadcast(true);
        let _ = s.set_read_timeout(Some(Duration::from_millis(50)));
        let home = s.local_addr().ok().and_then(|a| if let std::net::IpAddr::V4(a) = a.ip() { Some(a.octets()) } else { None }).filter(|a| a[0] > 0);
        let to = [Some(Ipv4Addr::BROADCAST), home.map(|[x, y, z, _]| Ipv4Addr::new(x, y, z, 255)), home.is_none().then_some(Ipv4Addr::LOCALHOST)];
        for a in to.into_iter().flatten() {
            for w in ["Who is JellyfinServer?", "who is EmbyServer?"] {
                let _ = s.send_to(w.as_bytes(), (a, port));
            }
        }
    }
    let end = Instant::now() + Duration::from_millis(1500);
    let mut b = [0; 4096];
    while !lines.is_empty() && Instant::now() < end && !cancel.is_cancelled() {
        for s in &lines {
            if let Ok((n, _)) = s.recv_from(&mut b)
                && let Ok(j) = Json::read(&b[..n])
                && let a = j.text("Address")
                && a.starts_with("http")
            {
                out.push(base(&a));
            }
        }
    }
    out
}

/// Who may be shown to choose from; often nobody.
pub fn people_of(p: &Place, d: &Device, cancel: &Cancel) -> Vec<Person> {
    let Ok((200, b)) = call(&format!("{}/Users/Public", p.address), "GET", &header(d, p.emby, ""), "", &agent(d), (6, 10), cancel) else { return vec![] };
    let Ok(Json::List(l)) = Json::read(&b[..]) else { return vec![] };
    l.iter()
        .map(|u| Person {
            name: u.text("Name"),
            password: !p.emby || yes(u, "HasPassword"),
            picture: match u.text("PrimaryImageTag") {
                t if t.is_empty() => String::new(),
                t if p.emby => format!("{}/Users/{}/Images/Primary?tag={}&maxHeight=200", p.address, u.text("Id"), enc(&t)),
                t => format!("{}/UserImage?userId={}&tag={}", p.address, u.text("Id"), enc(&t)),
            },
        })
        .filter(|u| !u.name.is_empty())
        .collect()
}

fn pass(b: &[u8], address: &str) -> Result<Pass, Problem> {
    let j = Json::read(b).map_err(|_| why(Fail::Bad, address))?;
    let u = j.get("User").cloned().unwrap_or(Json::Null);
    let p = Pass { user: u.text("Name"), user_id: u.text("Id"), token: j.text("AccessToken") };
    if p.token.is_empty() || p.user_id.is_empty() { Err(why(Fail::Bad, address)) } else { Ok(p) }
}

pub fn sign_in(p: &Place, name: &str, password: &str, d: &Device, cancel: &Cancel) -> Result<Pass, Problem> {
    let body = format!("{{\"Username\":{},\"Pw\":{}}}", quote(name.trim()), quote(password));
    match call(&format!("{}/Users/AuthenticateByName", p.address), "POST", &header(d, p.emby, ""), &body, &agent(d), (8, 20), cancel) {
        Ok((200, b)) => pass(&b, &p.address),
        Ok((400 | 401, _)) => Err(Problem::new(ProblemKind::Login, "The server does not know this name with this password. Check capital letters.", "Login refused")),
        Ok((403, _)) => Err(Problem::new(ProblemKind::Login, "The server does not let this person in from here, or not at this hour.", "Login refused")),
        Ok((c, _)) => Err(why(Fail::Refused(c), &p.address)),
        Err(f) => Err(why(f, &p.address)),
    }
}

/// Whether a code can be used instead of a password. Emby has none.
pub fn quick_there(p: &Place, d: &Device, cancel: &Cancel) -> bool {
    !p.emby && call(&format!("{}/QuickConnect/Enabled", p.address), "GET", &header(d, false, ""), "", &agent(d), (6, 10), cancel).is_ok_and(|(c, b)| c == 200 && b.starts_with(b"true"))
}

pub fn quick_start(p: &Place, d: &Device, cancel: &Cancel) -> Result<Quick, Problem> {
    match call(&format!("{}/QuickConnect/Initiate", p.address), "POST", &header(d, false, ""), "", &agent(d), (6, 10), cancel) {
        Ok((200, b)) => {
            let j = Json::read(&b[..]).map_err(|_| why(Fail::Bad, &p.address))?;
            let q = Quick { code: j.text("Code"), secret: j.text("Secret") };
            if q.code.is_empty() || q.secret.is_empty() { Err(why(Fail::Bad, &p.address)) } else { Ok(q) }
        }
        Ok((401 | 403 | 404, _)) => Err(Problem::server("Quick Connect is switched off on this server. Use your password.", "Switched off")),
        Ok((c, _)) => Err(why(Fail::Refused(c), &p.address)),
        Err(f) => Err(why(f, &p.address)),
    }
}

/// Waits until somebody types the code, then signs in.
pub fn quick_wait(p: &Place, q: &Quick, d: &Device, cancel: &Cancel) -> Result<Pass, Problem> {
    let over = || Problem::server("The code is too old. Ask for a new one.", "Too old");
    let end = Instant::now() + seconds(600);
    let mut quiet = 0;
    while Instant::now() < end {
        match call(&format!("{}/QuickConnect/Connect?secret={}", p.address, enc(&q.secret)), "GET", &header(d, false, ""), "", &agent(d), (6, 10), cancel) {
            Ok((200, b)) if Json::read(&b[..]).is_ok_and(|j| yes(&j, "Authenticated")) => {
                return match call(
                    &format!("{}/Users/AuthenticateWithQuickConnect", p.address),
                    "POST",
                    &header(d, false, ""),
                    &format!("{{\"Secret\":{}}}", quote(&q.secret)),
                    &agent(d),
                    (8, 20),
                    cancel,
                ) {
                    Ok((200, b)) => pass(&b, &p.address),
                    Ok(_) => Err(over()),
                    Err(f) => Err(why(f, &p.address)),
                };
            }
            Ok((200, _)) => quiet = 0,
            Ok((400..500, _)) => return Err(over()),
            Err(Fail::Cancelled) => return Err(Problem::cancelled()),
            Ok((c, _)) if quiet >= 5 => return Err(why(Fail::Refused(c), &p.address)),
            Err(f) if quiet >= 5 => return Err(why(f, &p.address)),
            _ => quiet += 1,
        }
        if !cancel.sleep(Duration::from_millis(1500)) {
            return Err(Problem::cancelled());
        }
    }
    Err(over())
}

// ---------------------------------------------------------------- signed in

/// A server with somebody signed in. Can be used from several threads at once.
pub struct MediaServer {
    service: u16,
    id: String,
    emby: bool,
    /// LectusPlay Home: jellyfin/home.rs.
    home: bool,
    /// Plex: jellyfin/plex.rs.
    plex: bool,
    addresses: Vec<String>,
    now: Mutex<String>,
    user: String,
    token: String,
    device: Device,
}

impl MediaServer {
    /// `addresses` all lead to the same server, such as one at home and one from outside; the first is used until another has to be.
    pub fn new(service: u16, server: &str, emby: bool, addresses: Vec<String>, user_id: &str, token: &str, device: Device) -> MediaServer {
        MediaServer {
            service,
            id: server.into(),
            emby,
            home: false,
            plex: false,
            now: Mutex::new(addresses.first().cloned().unwrap_or_default()),
            addresses,
            user: user_id.into(),
            token: token.into(),
            device,
        }
    }

    pub fn address(&self) -> String {
        self.now.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
    pub fn use_address(&self, a: &str) {
        if self.addresses.iter().any(|x| base(x) == base(a)) {
            *self.now.lock().unwrap_or_else(|e| e.into_inner()) = a.into();
            self.hang();
        }
    }
    pub fn addresses(&self) -> &[String] {
        &self.addresses
    }
    /// How each address does: whether the server is there, and in how many milliseconds.
    pub fn check_addresses(&self, cancel: &Cancel) -> Vec<(String, Option<u32>, String)> {
        std::thread::scope(|s| {
            let l: Vec<_> = self
                .addresses
                .iter()
                .map(|a| {
                    s.spawn(|| {
                        let began = Instant::now();
                        match self.who_is(a, (6, 8), cancel) {
                            Ok(id) if id == self.id => (a.clone(), Some(began.elapsed().as_millis().max(1) as u32), String::new()),
                            Ok(_) => (a.clone(), None, "Another server".into()),
                            Err(f) => (a.clone(), None, why(f, a).brief),
                        }
                    })
                })
                .collect();
            l.into_iter().filter_map(|h| h.join().ok()).collect()
        })
    }

    /// Another address where this server answers, if there is one.
    fn move_on(&self, tried: &str, cancel: &Cancel) -> bool {
        if self.address() != tried {
            return true;
        }
        let known = self.addresses.iter().filter(|a| *a != tried).find(|a| self.who_is(a, (4, 6), cancel).is_ok_and(|id| id == self.id)).cloned();
        let found = known.or_else(|| if self.plex { self.plex_moved(cancel) } else { None });
        if let Some(a) = &found {
            *self.now.lock().unwrap_or_else(|e| e.into_inner()) = a.clone();
            self.hang();
        }
        found.is_some()
    }
    /// The number of the server at an address.
    fn who_is(&self, a: &str, waits: (u64, u64), cancel: &Cancel) -> Result<String, Fail> {
        if self.plex { plex::who_is(a, &self.device, waits, cancel) } else { info(a, &agent(&self.device), waits, cancel).map(|p| p.id) }
    }

    fn ask(&self, method: &str, path: &str, body: &str, cancel: &Cancel) -> Result<Json, Problem> {
        let (h, named) = (self.headers(), format!("userId={}", self.user));
        for last in [false, true] {
            let now = self.address();
            // What is Home's own does not lie under /media.
            let at = if path.starts_with("/v1/") { now.strip_suffix("/media").unwrap_or(&now) } else { &now };
            let f = match call(&format!("{at}{path}"), method, &h, body, &agent(&self.device), (8, 60), cancel) {
                Ok((200..300, b)) if b.is_empty() => return Ok(Json::Null),
                Ok((200..300, b)) => return Json::read(&b[..]).map_err(|_| why(Fail::Bad, &now)),
                // This device is somebody's own, and it is another one who watches: then Home goes by whose it is, as without a name.
                Ok((403, b)) if self.home && path.contains(&named) && Json::read(&b[..]).is_ok_and(|j| j.text("why") == "own") => {
                    return self.ask(method, &path.replacen(&named, "", 1), body, cancel);
                }
                // Whole sentences are for people.
                Ok((400, b)) if self.home && Json::read(&b[..]).is_ok_and(|j| j.text("why").contains(' ')) => {
                    return Err(Problem::server(Json::read(&b[..]).map(|j| j.text("why")).unwrap_or_default(), "Error 400"));
                }
                Ok((401, _)) if self.home => return Err(Problem::new(ProblemKind::Login, "This device has left LectusPlay Home. Join it again under Your devices.", "Not joined")),
                Ok((401, _)) => return Err(Problem::new(ProblemKind::Login, "Your server has signed this device out. Sign in again.", "Signed out")),
                Ok((c, _)) if c < 500 => {
                    return Err(Problem::new(
                        if c == 403 { ProblemKind::Login } else { ProblemKind::Server },
                        if c == 404 { "Your server does not have this any more.".to_string() } else { format!("Your server answered with error {c}.") },
                        format!("Error {c}"),
                    ));
                }
                Ok((c, _)) => Fail::Refused(c),
                Err(f) => f,
            };
            if last || cancel.is_cancelled() || !self.move_on(&now, cancel) {
                return Err(why(if cancel.is_cancelled() { Fail::Cancelled } else { f }, &now));
            }
        }
        unreachable!()
    }
    fn get(&self, path: &str, cancel: &Cancel) -> Result<Json, Problem> {
        self.ask("GET", path, "", cancel)
    }
    fn headers(&self) -> Vec<(&'static str, String)> {
        if self.plex {
            return plex::heads(&self.device, &self.token);
        }
        if self.home { vec![("Authorization", format!("Bearer {}", self.token))] } else { header(&self.device, self.emby, &self.token) }
    }
    /// "/Items" for Jellyfin is "/Users/<id>/Items" for Emby.
    fn mine(&self, path: &str, query: &str) -> String {
        if self.emby { format!("/Users/{}{path}?{query}", self.user) } else { self.asked(path, query) }
    }
    /// With who asks. Home may not be told, and then it is whoever the device belongs to.
    fn asked(&self, path: &str, query: &str) -> String {
        if self.user.is_empty() { format!("{path}?{query}") } else { format!("{path}?userId={}{}{query}", self.user, if query.is_empty() { "" } else { "&" }) }
    }

    /// Whether the server still knows this device; the name of the person.
    pub fn check(&self, cancel: &Cancel) -> Result<String, Problem> {
        if self.plex {
            return self.plex_check(cancel);
        }
        let j = self.get(&if self.emby { format!("/Users/{}", self.user) } else { "/Users/Me".into() }, cancel)?;
        Ok(j.text("Name"))
    }

    /// Where pictures are. Those of Home stand without its address, as that is another one away from home.
    fn gallery(&self) -> String {
        if self.home { HOME_PICTURE.into() } else { self.address() }
    }
    fn picture(&self, item: &str, j: &Json, tall: u32) -> String {
        let tag = j.get("ImageTags").map(|t| t.text("Primary")).unwrap_or_default();
        if tag.is_empty() { String::new() } else { format!("{}/Items/{item}/Images/Primary?tag={}&maxHeight={tall}&quality=90", self.gallery(), enc(&tag)) }
    }

    /// Everything a question finds, a page at a time.
    fn pages(&self, path: &str, cancel: &Cancel, mut on: impl FnMut(&Json)) -> Result<(), Problem> {
        let mut from = 0;
        loop {
            let j = self.get(&format!("{path}&startIndex={from}&limit={PAGE}"), cancel)?;
            let l = list(&j, "Items");
            l.iter().for_each(&mut on);
            from += l.len();
            if l.len() < PAGE || long(&j, "TotalRecordCount") > 0 && from as i64 >= long(&j, "TotalRecordCount") {
                return Ok(());
            }
        }
    }

    /// All channels, films or shows.
    pub fn load(&self, kind: Kind, cancel: &Cancel, on: On) -> Result<List, Problem> {
        if self.plex {
            return self.plex_load(kind, cancel, on);
        }
        let mut w = Writer::new(self.service);
        if kind == Kind::Live {
            let mut n = 0u32;
            let r = self.pages(&format!("/LiveTv/Channels?userId={}&enableImageTypes=Primary&enableUserData=false&sortBy=SortName", self.user), cancel, |j| {
                count(&mut n, on);
                self.channel(&mut w, j, n);
            });
            return match r {
                // Without Live TV, or when this person may not see it.
                Err(p) if p.brief == "Error 403" || p.brief == "Error 404" => Ok(Writer::new(self.service).finish(true)),
                Err(p) => Err(p),
                Ok(()) => Ok(w.finish(true)),
            };
        }
        self.load_into(&mut w, kind, cancel, on)?;
        Ok(w.finish(true))
    }

    /// Films or shows, into a list that may have others in it.
    fn load_into(&self, w: &mut Writer, kind: Kind, cancel: &Cancel, on: On) -> Result<(), Problem> {
        let mut n = 0u32;
        let what = match kind {
            // Home also has films that are only somebody's own.
            Kind::Movie if self.home => "Movie,Video&fields=Overview,Genres,People,DateCreated,OfficialRating,MediaSources,ProviderIds",
            Kind::Movie => "Movie&fields=Overview,Genres,People,DateCreated,OfficialRating,MediaSources",
            _ => "Series&fields=Overview,Genres,People,DateCreated,OfficialRating",
        };
        let q = format!("recursive=true&includeItemTypes={what}&sortBy=SortName&sortOrder=Ascending&imageTypeLimit=1&enableImageTypes=Primary&isMissing=false");
        self.pages(&self.mine("/Items", &q), cancel, |j| {
            count(&mut n, on);
            self.title(w, kind, j, n);
        })
    }

    fn channel(&self, w: &mut Writer, j: &Json, n: u32) {
        let (id, name) = (j.text("Id"), j.text("Name"));
        if id.is_empty() || name.trim().is_empty() {
            return;
        }
        let number = Some(j.text("ChannelNumber")).filter(|x| !x.is_empty()).unwrap_or_else(|| j.text("Number"));
        let icon = self.picture(&id, j, 200);
        w.put(
            Kind::Live,
            &id,
            read_name(&name, Kind::Live),
            Facts { icon: Some(&icon), epg: Some(&id), num: number.split('.').next().and_then(|x| x.parse().ok()).unwrap_or(n as i32), ..Facts::default() },
        );
    }

    /// One row for each file of a film: they are its versions. The first has the item's own number, the others "item.source".
    fn title(&self, w: &mut Writer, kind: Kind, j: &Json, n: u32) {
        let (id, name) = (j.text("Id"), j.text("Name"));
        if id.is_empty() || name.trim().is_empty() {
            return;
        }
        let icon = self.picture(&id, j, 720);
        let folder = if self.home { j.text("LectusFolder") } else { String::new() };
        let genres = words(j, "Genres");
        let about = about(Some(&j.text("Overview")), Some(&people(j, &["Actor"])), Some(&people(j, &["Director"])));
        let year = j.int("ProductionYear", 0);
        let age = crate::age_of(&j.text("OfficialRating")).map_or(0, crate::limits::age_mark);
        let sources = list(j, "MediaSources");
        for (i, s) in sources.iter().map(Some).chain(sources.is_empty().then_some(None)).enumerate() {
            // Without metadata the server keeps the year of the folder in the name.
            let bare = name.trim().strip_suffix(&format!("({year})")).map(str::trim).filter(|n| !n.is_empty()).unwrap_or(name.trim());
            let mut name = Name { title: bare.into(), year, extra: age, ..Name::default() };
            let mut ext = String::new();
            if let Some(s) = s {
                file_facts(&mut name, s);
                ext = s.text("Container").split(',').next().unwrap_or("").to_string();
                let edition = [s.text("LectusEdition"), j.text("LectusEdition")].into_iter().find(|e| !e.is_empty());
                if edition.is_some() {
                    name.tag = edition.map(|e| format!("{}{e}", crate::catalog::EDITION));
                } else if sources.len() > 1 {
                    name.tag = read_name(&s.text("Name"), kind).tag;
                }
            }
            // A version may lie in another folder than the first one, and that one may be hidden from somebody.
            let of = s.map(|s| s.text("LectusFolder")).unwrap_or_default();
            let folder = if self.home && !of.is_empty() { of.as_str() } else { folder.as_str() };
            let xid = self.version_xid(kind, j, i, &s.map(|s| s.text("Id")).unwrap_or_default());
            w.put(
                kind,
                &xid,
                name,
                Facts {
                    cat: Some(folder).filter(|f| !f.is_empty()),
                    icon: Some(&icon),
                    rating: j.text("CommunityRating").parse().unwrap_or(0.0),
                    added: time(&j.text("DateCreated")) / 1000,
                    num: n as i32,
                    genre: Some(&genres),
                    ext: Some(&ext),
                    about: &about,
                    ..Facts::default()
                },
            );
        }
    }

    // ---- one thing

    fn episode(&self, j: &Json) -> Episode {
        let id = j.text("Id");
        Episode {
            season: j.int("ParentIndexNumber", 1),
            number: j.int("IndexNumber", 0),
            title: j.text("Name").trim().into(),
            extension: j.text("Container").split(',').next().unwrap_or("").into(),
            seconds: (long(j, "RunTimeTicks") / TICKS / 1000) as i32,
            picture: self.picture(&id, j, 400),
            plot: j.text("Overview").trim().into(),
            day: j.text("PremiereDate").chars().take(10).collect(),
            added: time(&j.text("DateCreated")),
            rating: j.text("CommunityRating").parse().unwrap_or(0.0),
            marks: title::marks(j),
            id: if self.home { home::short(&id) } else { id },
            ..Episode::default()
        }
    }

    /// In order; specials (season 0) come last.
    pub fn episodes(&self, show: &str, cancel: &Cancel) -> Result<Vec<Episode>, Problem> {
        if self.plex {
            return self.plex_episodes(show, cancel);
        }
        let mut l = vec![];
        self.pages(
            &self.asked(
                &format!("/Shows/{}/Episodes", enc(show)),
                &format!("fields=Overview,DateCreated{}&isMissing=false&imageTypeLimit=1&enableImageTypes=Primary", if self.home { ",LectusMarks" } else { "" }),
            ),
            cancel,
            |j| {
                if j.text("LocationType") != "Virtual" && !j.text("Id").is_empty() {
                    l.push(self.episode(j));
                }
            },
        )?;
        l.sort_by_key(|e| (e.season == 0, e.season, e.number));
        Ok(l)
    }

    /// What these channels show between two times, in milliseconds since 1970.
    pub fn guide(&self, channels: &HashSet<String>, from: i64, to: i64, cancel: &Cancel, on: On) -> Result<Vec<Programme>, Problem> {
        if self.plex {
            return Ok(vec![]);
        }
        let iso = |t: i64| jiff::Timestamp::from_millisecond(t).map(|t| t.strftime("%Y-%m-%dT%H:%M:%SZ").to_string()).unwrap_or_default();
        let mut l = vec![];
        let all: Vec<&str> = channels.iter().map(String::as_str).collect();
        for some in all.chunks(40) {
            let path = format!(
                "/LiveTv/Programs?userId={}&channelIds={}&minEndDate={}&maxStartDate={}&fields=Overview&enableImages=false&enableUserData=false&sortBy=StartDate",
                self.user,
                some.join(","),
                iso(from),
                iso(to)
            );
            self.pages(&path, cancel, |j| {
                let (start, stop) = (time(&j.text("StartDate")), time(&j.text("EndDate")));
                if start > 0 && stop > start {
                    let part = j.text("EpisodeTitle");
                    let text = [part.trim(), j.text("Overview").trim()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(". ");
                    l.push(Programme { channel: j.text("ChannelId").to_lowercase(), start, stop, title: j.text("Name"), text: Some(text).filter(|t| !t.is_empty()) });
                }
            })?;
            on(Progress::Count(l.len() as u32));
        }
        l.sort_by_key(|p| p.start);
        Ok(l)
    }

    // ---- playing

    /// Where a film, an episode or a channel plays. As it is when this device can; converted by the server when not, or when the id ends in "~<bits a second>".
    pub fn play(&self, id: &str, live: bool, cancel: &Cancel) -> Result<Playable, Problem> {
        if self.plex {
            return self.plex_play(id, cancel);
        }
        let (id, most) = wanted(id);
        let (id, source) = id.split_once('.').unwrap_or((id, ""));
        // Every file of Home is a version with a number of its own.
        let source = if self.home { id } else { source };
        let body = |easy: bool| {
            format!(
                "{{\"UserId\":{},\"DeviceProfile\":{},\"AutoOpenLiveStream\":{live},\"MaxStreamingBitrate\":{},\"EnableDirectPlay\":{},\"EnableDirectStream\":{},\"EnableTranscoding\":true{}}}",
                quote(&self.user),
                self.profile(easy, most.map_or(0, high_for)),
                most.unwrap_or(400_000_000),
                most.is_none(),
                most.is_none() || live,
                if source.is_empty() { String::new() } else { format!(",\"MediaSourceId\":{}", quote(source)) }
            )
        };
        let once = |easy| self.ask("POST", &self.asked(&format!("/Items/{id}/PlaybackInfo"), ""), &body(easy), cancel);
        let is_it = |s: &&Json| source.is_empty() || s.text("Id") == source || self.home && home::short(&s.text("Id")) == home::short(source);
        // A server that may not convert for this person still gives the file, when less is asked of it.
        let ask = || match once(false) {
            Ok(j) if self.exact() && list(&j, "MediaSources").iter().find(is_it).is_none_or(|s| s.text("TranscodingUrl").is_empty() && !yes(s, "SupportsDirectPlay")) => once(true),
            r => r,
        };
        // What only makes it nicer must not keep the film waiting: everything is asked at once.
        let (r, (more, parts)) = if live {
            (ask(), (Json::Null, vec![]))
        } else {
            std::thread::scope(|s| {
                let more = s.spawn(|| self.inside(id, cancel));
                (ask(), more.join().unwrap_or((Json::Null, vec![])))
            })
        };
        let j = r?;
        let Some(s) = list(&j, "MediaSources").iter().find(is_it) else {
            return Err(Problem::server("Your server can't play this here.", "Can't play"));
        };
        let now = self.address();
        let (play, line, to) = (j.text("PlaySessionId"), s.text("LiveStreamId"), s.text("TranscodingUrl"));
        let direct = yes(s, "SupportsDirectPlay") && most.is_none() || to.is_empty();
        if direct && !yes(s, "SupportsDirectPlay") && !yes(s, "SupportsDirectStream") {
            return Err(Problem::server("Your server can't convert this for this device, or you may not ask it to.", "Can't play"));
        }
        // As with Jellyfin these are said from the base on; with the base in them they are right as well.
        let absolute = |p: &str| {
            if let Some(p) = p.strip_prefix("/media/").filter(|_| self.home) {
                format!("{now}/{p}")
            } else if p.starts_with("http") {
                p.to_string()
            } else {
                format!("{now}{}{p}", if p.starts_with('/') { "" } else { "/" })
            }
        };
        let url = if direct {
            let mut u = format!("{now}/Videos/{id}/stream?static=true&mediaSourceId={}&deviceId={}&playSessionId={}", enc(&s.text("Id")), enc(&self.device.id), enc(&play));
            for (k, v) in [("tag", s.text("ETag")), ("liveStreamId", line.clone())] {
                if !v.is_empty() {
                    u += &format!("&{k}={}", enc(&v));
                }
            }
            u
        } else {
            absolute(&to)
        };
        let subtitles = list(s, "MediaStreams")
            .iter()
            .filter(|t| t.text("Type") == "Subtitle" && if direct { yes(t, "IsExternal") } else { t.text("DeliveryMethod") == "External" })
            .filter(|t| t.get("IsTextSubtitleStream") != Some(&Json::Bool(false)))
            .map(|t| Outside {
                url: match t.text("DeliveryUrl") {
                    u if !u.is_empty() => absolute(&u),
                    _ => format!("{now}/Videos/{id}/{}/Subtitles/{}/0/Stream.srt", enc(&s.text("Id")), t.text("Index")),
                },
                language: t.text("Language"),
                name: Some(t.text("Title")).filter(|x| !x.is_empty()).unwrap_or_else(|| t.text("DisplayTitle")),
                beside: yes(t, "IsExternal"),
            })
            .collect();
        let end = long(s, "RunTimeTicks") / TICKS;
        let picture = list(s, "MediaStreams").iter().find(|t| t.text("Type") == "Video");
        let times: Vec<String> =
            parts.iter().map(|&(kind, from, to)| (kind, from, if to == 0 { end } else { to })).filter(|p| p.2 > p.1).map(|(k, from, to)| format!("{k}startms={from}\n{k}endms={to}")).collect();
        Ok(Playable {
            url,
            headers: self.headers().into_iter().map(|(k, v)| (k.to_string(), v)).collect(),
            subtitles,
            times: times.join("\n"),
            chapters: self.chapters(id, &more),
            timeline: self.timeline(id, &s.text("Id"), &more),
            bits: long(s, "Bitrate"),
            high: picture.map_or(0, |p| p.int("Height", 0).max(p.int("Width", 0) / 16 * 9)),
            makes: !live && s.get("SupportsTranscoding") != Some(&Json::Bool(false)),
            session: Session { item: id.into(), source: s.text("Id"), play, live: line, converted: !direct, why: if direct { String::new() } else { MediaServer::why_converted(&to, s) } },
        })
    }

    /// The item with its chapters, and where the intro and the credits are. Nothing when the server has none, or none yet.
    fn inside(&self, id: &str, cancel: &Cancel) -> (Json, Parts) {
        let mut parts = vec![];
        std::thread::scope(|s| {
            let marked = (!self.emby).then(|| s.spawn(|| self.get(&format!("/MediaSegments/{id}"), cancel)));
            let j = self.get(&self.mine(&format!("/Items/{id}"), "fields=Chapters,Trickplay"), cancel).unwrap_or(Json::Null);
            let mut intro = None;
            for c in list(&j, "Chapters") {
                let at = long(c, "StartPositionTicks") / TICKS;
                match c.text("MarkerType").as_str() {
                    "IntroStart" => intro = Some(at),
                    "IntroEnd" => parts.extend(intro.take().map(|from| ("intro", from, at))),
                    "CreditsStart" => parts.push(("credits", at, 0)),
                    _ => {}
                }
            }
            if let Some(Ok(Ok(j))) = marked.map(|h| h.join()) {
                for x in list(&j, "Items") {
                    let kind = match x.text("Type").as_str() {
                        "Intro" => "intro",
                        "Recap" => "recap",
                        "Outro" => "credits",
                        _ => continue,
                    };
                    parts.push((kind, long(x, "StartTicks") / TICKS, long(x, "EndTicks") / TICKS));
                }
            }
            (j, parts)
        })
    }

    /// Tells the server what is going on. `at` in milliseconds. A server that does not answer is no reason to stop the film.
    pub fn tell(&self, what: Tell, s: &Session, at: i64, paused: bool, cancel: &Cancel) -> Result<(), Problem> {
        if self.plex {
            return self.plex_tell(what, s, at, paused, cancel);
        }
        let path = match what {
            Tell::Start => "/Sessions/Playing",
            Tell::Progress => "/Sessions/Playing/Progress",
            Tell::Stop => "/Sessions/Playing/Stopped",
        };
        let mut b = format!("{{\"ItemId\":{},\"MediaSourceId\":{},\"PlaySessionId\":{},\"PositionTicks\":{}", quote(&s.item), quote(&s.source), quote(&s.play), at.max(0) * TICKS);
        if !s.live.is_empty() {
            b += &format!(",\"LiveStreamId\":{}", quote(&s.live));
        }
        if what != Tell::Stop {
            b += &format!(",\"IsPaused\":{paused},\"IsMuted\":false,\"CanSeek\":{},\"PlayMethod\":\"{}\"", s.live.is_empty(), if s.converted { "Transcode" } else { "DirectPlay" });
            if self.emby && what == Tell::Progress {
                b += ",\"EventName\":\"TimeUpdate\"";
            }
        }
        self.ask("POST", path, &(b + "}"), cancel).map(|_| ())
    }

    // ---- places and marks

    /// Everything begun, everything seen (or only the latest of it), and what comes next in each show.
    pub fn seen(&self, all: bool, cancel: &Cancel) -> Result<Vec<Seen>, Problem> {
        if self.plex {
            return self.plex_seen(all, cancel);
        }
        let mut l = vec![];
        let mut add = |j: &Json, next: bool| {
            let d = j.get("UserData").cloned().unwrap_or(Json::Null);
            let show = j.text("Type") == "Episode";
            l.push(Seen {
                title: j.text(if show { "SeriesId" } else { "Id" }),
                kind: if show { Kind::Series } else { Kind::Movie },
                episode: show.then(|| self.episode(j)),
                at: if next { 0 } else { long(&d, "PlaybackPositionTicks") / TICKS / 1000 },
                length: long(j, "RunTimeTicks") / TICKS / 1000,
                done: !next && yes(&d, "Played") && long(&d, "PlaybackPositionTicks") == 0,
                when: time(&d.text("LastPlayedDate")),
                next,
            });
        };
        let what = "recursive=true&includeItemTypes=Movie,Episode&imageTypeLimit=1&enableImageTypes=Primary&sortBy=DatePlayed&sortOrder=Descending";
        self.pages(&self.mine("/Items", &format!("{what}&filters=IsResumable")), cancel, |j| add(j, false))?;
        let played = self.mine("/Items", &format!("{what}&filters=IsPlayed"));
        if all {
            self.pages(&played, cancel, |j| add(j, false))?;
        } else {
            list(&self.get(&format!("{played}&startIndex=0&limit=100"), cancel)?, "Items").iter().for_each(|j| add(j, false));
        }
        if let Ok(j) = self.get(&format!("/Shows/NextUp?userId={}&limit=100&imageTypeLimit=1&enableImageTypes=Primary", self.user), cancel) {
            list(&j, "Items").iter().for_each(|j| add(j, true));
        }
        l.retain(|s| !s.title.is_empty());
        let mut had = HashSet::new();
        l.retain(|s| s.next || had.insert((s.title.clone(), s.episode.as_ref().map(|e| e.id.clone()))));
        Ok(l)
    }

    /// Seen, or not seen: a film, an episode, a season or a show.
    pub fn mark(&self, id: &str, done: bool, cancel: &Cancel) -> Result<(), Problem> {
        if self.plex {
            return self.plex_mark(id, done, cancel);
        }
        let id = item(id);
        let path = if self.emby { format!("/Users/{}/PlayedItems/{id}", self.user) } else { format!("/UserPlayedItems/{id}?userId={}", self.user) };
        self.ask(if done { "POST" } else { "DELETE" }, &path, "", cancel).map(|_| ())
    }

    /// Signs this device out; the token is no good afterwards.
    pub fn leave(&self, cancel: &Cancel) -> Result<(), Problem> {
        if self.plex {
            // The key may be that of other servers of the same person, too. They take the device away at plex.tv.
            return Ok(());
        }
        self.ask("POST", "/Sessions/Logout", "", cancel).map(|_| ())
    }

    /// Forgets the place in it, but not that it was seen before.
    pub fn forget(&self, id: &str, cancel: &Cancel) -> Result<(), Problem> {
        if self.plex {
            return self.plex_forget(id, cancel);
        }
        let id = item(id);
        if self.emby {
            return self.ask("POST", &format!("/Users/{}/Items/{id}/HideFromResume?Hide=true", self.user), "", cancel).map(|_| ());
        }
        self.ask("POST", &format!("/UserItems/{id}/UserData?userId={}", self.user), "{\"PlaybackPositionTicks\":0}", cancel).map(|_| ())
    }
}

/// The item of a key, without its version.
fn item(id: &str) -> &str {
    wanted(id).0.split('.').next().unwrap_or(id)
}

/// What the file itself says: how sharp, which colours, which languages.
fn file_facts(n: &mut Name, s: &Json) {
    let streams = list(s, "MediaStreams");
    if let Some(v) = streams.iter().find(|x| x.text("Type") == "Video") {
        let (w, h) = (v.int("Width", 0), v.int("Height", 0));
        // A wide film has fewer lines: 1920 by 800 is Full HD.
        n.quality = match (w, h) {
            (0, 0) => 0,
            (w, h) if w >= 3000 || h >= 1500 => 4,
            (w, h) if w >= 1800 || h >= 1000 => 3,
            (w, h) if w >= 1200 || h >= 700 => 2,
            _ => 1,
        };
        let range = v.text("VideoRangeType").to_uppercase();
        if range.starts_with("DOVI") {
            n.extra |= mark::DOLBY;
        } else if v.text("VideoRange") == "HDR" || range.starts_with("HDR") || range == "HLG" {
            n.extra |= mark::HDR;
        }
        if matches!(v.text("Codec").as_str(), "hevc" | "h265") {
            n.extra |= mark::HEVC;
        }
    }
    if !s.text("Video3DFormat").is_empty() {
        n.extra |= mark::THREE_D;
    }
    let sounds: Vec<&Json> = streams.iter().filter(|x| x.text("Type") == "Audio").collect();
    let first = sounds.iter().find(|x| s.get("DefaultAudioStreamIndex").is_some() && x.text("Index") == s.text("DefaultAudioStreamIndex")).or(sounds.first());
    n.language = first.map_or(0, |x| names::language_of_code(&x.text("Language")));
    if sounds.iter().map(|x| x.text("Language")).filter(|x| !x.is_empty()).collect::<HashSet<_>>().len() > 1 {
        n.extra |= mark::ALSO;
    }
}
