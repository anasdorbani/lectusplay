//! Pictures, subtitles, fonts and streams on their way through Home to a browser. The addresses come from the lists and from the playlists of a service, never from the browser, and lead nowhere into the home network but to the services themselves.

use super::super::{Home, media, word};
use super::allowed::Rights;
use super::convert::{self, From};
use super::cut::{Cut, Source};
pub use super::inside::Inside;
use super::inside::{self, Look};
use super::lists::{self, is_list};
use super::{Ask, JSON, Watch, held, say, why};
use crate::keep::{Keep, hash, hex, random};
use crate::records::{map, number, text};
use lectusplay_library::convert::{Can, Hls, Kind};
use lectusplay_lists::api::library::PlayOut;
use lectusplay_lists::core::jellyfin::HOME_PICTURE;
use lectusplay_lists::core::{Cancel, Guard, Passed, joined, pass, place_of};
use std::io::{self, Read, Write};
use std::net::{IpAddr, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU16, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Nothing from outside runs as a page of Home, whatever it says it is.
const SAFE: &str = "Content-Security-Policy: default-src 'none'; sandbox\r\nX-Content-Type-Options: nosniff\r\nCross-Origin-Resource-Policy: same-origin\r\n";
const AGENT: &str = "LectusPlay";
const FONTS: &str = "https://fonts.gstatic.com/s/";
/// Something that may be played by one browser. It ends when it was not used for this long.
const OLD: Duration = Duration::from_secs(12 * 3600);
const EACH: usize = 60;

pub struct Ticket {
    device: String,
    pub url: String,
    pub agent: String,
    pub headers: Vec<(String, String)>,
    live: bool,
    /// The number of its service, and how many connections go through it now.
    service: u16,
    pub open: AtomicU32,
    pub used: Mutex<Instant>,
    /// What plays with it now: most services let somebody have one stream at a time, so the last one ends before the next begins.
    plays: Mutex<Cancel>,
    /// What the service answered last, 0 before it did or when nobody was there.
    pub said: AtomicU16,
    /// What is in it, once somebody looked.
    inside: Mutex<Option<Inside>>,
    /// For another screen, in place of a browser.
    screen: Option<Screen>,
    /// A channel that is cut into pieces for it.
    cut: Mutex<Option<Arc<Cut>>>,
    /// How a channel in lists begins that this screen does not play as it is.
    begins: Mutex<Option<Vec<u8>>>,
}
impl Ticket {
    pub fn for_browser(&self) -> bool {
        self.screen.is_none()
    }
    /// What stands in every answer.
    fn safe(&self) -> &str {
        self.screen.as_ref().map_or(SAFE, |s| &s.head)
    }
}

/// What a screen needs that is no browser (media/tickets.rs).
#[derive(Default)]
pub struct Screen {
    pub head: String,
    /// What its file is called, in the words of the screen.
    pub mime: String,
    /// "/s/<ticket>", for the addresses in a list.
    pub base: String,
    /// Where the services are at home: a screen goes on when the lists are put away.
    pub places: Vec<(String, u16)>,
    /// It takes one long answer and no lists.
    pub stream: bool,
    /// What a channel may be made of, as the only kind of pieces in it.
    pub can: Can,
}
impl Screen {
    /// Whether it plays this picture, and this sound.
    fn takes(&self, i: &Inside) -> (bool, bool) {
        let name = media::profile::codec;
        let has = |l: Option<&Vec<String>>, x: &str| l.is_none_or(|l| l.is_empty() || l.iter().any(|y| y == name(x)));
        let (l, sound) = (self.can.hls.first(), i.sounds.first().map_or("", |s| &s.codec));
        let known = l.is_some_and(|l| !l.sound.is_empty());
        (i.picture.is_empty() || has(l.map(|l| &l.video), &i.picture), if known { sound.is_empty() || has(l.map(|l| &l.sound), sound) } else { convert::plays(sound) })
    }
}
/// A browser that says which pictures it plays: `?video=h264,hevc`. One that says nothing gets every picture as it is.
fn browser(query: &str) -> Option<Screen> {
    let l = query.split('&').find_map(|q| q.strip_prefix("video="))?;
    let video = l.split(',').filter(|v| (1..12).contains(&v.len()) && v.bytes().all(|b| b.is_ascii_alphanumeric())).take(10).map(String::from).collect::<Vec<_>>();
    let can = Can { hls: vec![Hls { kind: Kind::Ts, video, sound: vec!["aac".into(), "mp3".into()] }], ..Can::default() };
    (!can.hls[0].video.is_empty()).then(|| Screen { mime: "video/mp2t".into(), stream: true, can, ..Screen::default() })
}
/// What a picture that is made anew becomes. Every browser plays H.264.
fn wanted(t: &Ticket, c: &Screen) -> Can {
    let mut can = c.can.clone();
    if t.screen.is_none() {
        can.hls.iter_mut().for_each(|h| h.video = vec!["h264".into()]);
    }
    can
}
/// What was made for a screen.
pub struct Of {
    pub id: String,
    /// A list of pieces.
    pub list: bool,
    /// "mkv"
    pub end: String,
    pub mime: String,
    pub inside: Option<Inside>,
}

/// "mkv", or "any" when the address does not say.
pub fn end_of(url: &str) -> String {
    let end = url.split(['?', '#']).next().unwrap_or("").rsplit('/').next().and_then(|n| n.rsplit_once('.')).map_or("", |x| x.1);
    if !end.is_empty() && end.len() < 6 && end.bytes().all(|b| b.is_ascii_alphanumeric()) { end.to_ascii_lowercase() } else { "any".into() }
}

/// The browser gets a ticket for the stream in place of its address, and no headers, as they may be a login too.
pub fn ticket(w: &Watch, device: &str, p: PlayOut, live: bool, service: u16) -> PlayOut {
    let (id, end, mut p) = new(w, device, p, live, service, None);
    p.url = format!("/web/s/{id}/play.{end}");
    p
}
/// Its number, and the end of its address.
fn new(w: &Watch, device: &str, mut p: PlayOut, live: bool, service: u16, screen: Option<Screen>) -> (String, String, PlayOut) {
    let mut headers = vec![];
    if !p.referer.is_empty() {
        headers.push(("Referer".to_string(), std::mem::take(&mut p.referer)));
    }
    if let Some(m) = &mut p.more {
        headers.append(&mut m.headers);
        for s in &mut m.subtitles {
            s.url = format!("/web/t/{}", w.seal.close("t", &s.url));
        }
    }
    let end = end_of(&p.url);
    let id = hex(&random::<16>());
    let agent = std::mem::take(&mut p.agent);
    let t = Ticket {
        device: device.into(),
        url: std::mem::take(&mut p.url),
        agent: if agent.is_empty() { AGENT.into() } else { agent },
        headers,
        live,
        service,
        open: AtomicU32::new(0),
        used: Mutex::new(Instant::now()),
        said: AtomicU16::new(0),
        inside: Mutex::default(),
        plays: Mutex::default(),
        screen,
        cut: Mutex::default(),
        begins: Mutex::default(),
    };
    let mut all = held(&w.tickets);
    all.retain(|_, t| held(&t.used).elapsed() < OLD);
    if all.values().filter(|t| t.device == device).count() >= EACH {
        let old = all.iter().filter(|(_, t)| t.device == device).min_by_key(|(_, t)| *held(&t.used)).map(|x| x.0.clone());
        old.and_then(|o| all.remove(&o));
    }
    all.insert(id.clone(), Arc::new(t));
    (id, end, p)
}

/// The same for a screen, once it is known what it is: `named` says how this screen calls a kind of file.
pub fn for_screen(w: &Watch, device: &str, p: PlayOut, live: bool, service: u16, mut screen: Screen, named: &dyn Fn(&str) -> String) -> Result<Of, &'static str> {
    screen.places = held(&w.now).lists.as_ref().map(|l| l.places()).unwrap_or_default();
    let (id, mut end, _) = new(w, device, p, live, service, Some(screen));
    let list = is_list(&format!(".{end}"));
    let mut inside = None;
    if !live && !list {
        let t = held(&w.tickets).get(&id).cloned().ok_or("stream")?;
        inside = find(w, &t).map_err(|_| "stream")?;
        held(&t.inside).clone_from(&inside);
        end = inside.as_ref().map(|i| i.kind.to_string()).filter(|k| !k.is_empty()).unwrap_or(end);
    }
    if list && convert::there(w).is_some() {
        let t = held(&w.tickets).get(&id).cloned().ok_or("stream")?;
        if let Some(c) = t.screen.as_ref().filter(|c| !c.stream)
            && let Some((i, b)) = lists::look(w, &t)
            && c.takes(&i) != (true, true)
        {
            *held(&t.begins) = Some(b);
        }
    }
    let mime = named(if live || list { "video/mp2t" } else { crate::films::sort_of(&end) });
    if let Some(t) = held(&w.tickets).get_mut(&id).and_then(Arc::get_mut)
        && let Some(s) = &mut t.screen
    {
        s.mime.clone_from(&mime);
    }
    Ok(Of { id, list, end, mime, inside })
}
/// A device that is no longer in the household.
pub fn gone(w: &Watch, device: &str) {
    let l: Vec<String> = held(&w.tickets).iter().filter(|(_, t)| t.device == device).map(|x| x.0.clone()).collect();
    l.iter().for_each(|id| over(w, id));
}
/// A screen that may not have it any more.
pub fn over(w: &Watch, id: &str) {
    if let Some(t) = held(&w.tickets).remove(id) {
        held(&t.plays).cancel();
        held(&t.cut).take();
    }
    held(&w.works).over(id);
}
/// Whether channels can be cut into pieces here.
pub fn cuts(w: &Watch) -> bool {
    convert::there(w).is_some()
}
/// The list or a piece of a channel that Home cuts itself; nothing when the service has a list of its own that the screen plays.
pub fn cut(w: &Watch, id: &str, name: &str, port: u16) -> Option<Result<PathBuf, u16>> {
    let t = held(&w.tickets).get(id).cloned()?;
    let begins = held(&t.begins).clone();
    let list = is_list(&t.url);
    if if list { begins.is_none() } else { !t.live } {
        return None;
    }
    *held(&t.used) = Instant::now();
    let c = {
        let mut now = held(&t.cut);
        if now.as_ref().is_none_or(|c| c.over()) {
            // Only its list begins it: an old piece of a channel is of no use to anybody.
            if name != "list.m3u8" {
                return Some(Err(404));
            }
            *now = None;
            let cancel = Cancel::new();
            std::mem::replace(&mut *held(&t.plays), cancel.clone()).cancel();
            let dir = w.dir.join("cut").join(hex(&random::<8>()));
            let screen = t.screen.as_ref()?;
            let Some(program) = convert::there(w) else { return Some(Err(502)) };
            if let Some(b) = begins {
                let Ok(picture) = lists::anew(w, &b, &screen.can) else { return Some(Err(503)) };
                let from = Source::List(lists::way(w, id, port, true).to_string_lossy().into());
                *now = Cut::begin(dir, &program, from, picture, cancel).ok();
                return Some(now.clone().and_then(|c| c.file(name)).ok_or(502));
            }
            let p = match pass(&t.url, &t.agent, &t.headers, "", &guard(w, &t), &cancel) {
                Ok(p) if p.code == 200 => p,
                Ok(p) => {
                    t.said.store(p.code, Ordering::Relaxed);
                    return Some(Err(502));
                }
                Err(_) => return Some(Err(502)),
            };
            let (mut p, mut first) = (p, vec![]);
            let is = begin(&mut p, &mut first, 256 << 10);
            let mut picture = None;
            if is.is_some_and(|i| !screen.takes(&i).0) {
                lists::more(&mut p, &mut first, lists::BEGIN);
                match lists::anew(w, &first, &screen.can) {
                    Ok(p) => picture = p,
                    Err(_) => return Some(Err(503)),
                }
            }
            *now = Cut::begin(dir, &program, Source::Here(first, Box::new(p)), picture, cancel).ok();
        }
        now.clone()
    };
    Some(c.and_then(|c| c.file(name)).ok_or(if name == "list.m3u8" { 502 } else { 404 }))
}

pub struct Less<'a>(pub &'a AtomicU32);
impl Drop for Less<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}
/// How many browsers play something of a service now. Between two pieces of a stream nothing is open for a moment.
pub fn watching(w: &Watch, k: &Keep, sid: &str) -> u32 {
    let all = super::services(k);
    let Some(n) = all.iter().find(|s| s.sid == sid).map(|s| s.id) else { return 0 };
    let l = held(&w.tickets);
    let now = |t: &Ticket| t.open.load(Ordering::SeqCst) > 0 || held(&t.used).elapsed() < Duration::from_secs(15);
    l.values().filter(|t| t.service == n && now(t)).map(|t| t.device.as_str()).collect::<std::collections::HashSet<_>>().len() as u32
}

/// An address that everybody in the world could ask as well.
fn outside(ip: IpAddr) -> bool {
    let other = match ip.to_canonical() {
        IpAddr::V4(a) => a.is_unspecified() || a.is_multicast() || a.is_broadcast() || a.octets()[0] == 0 || a.octets()[0] >= 240 || a.octets()[..3] == [192, 0, 0],
        IpAddr::V6(a) => a.is_unspecified() || a.is_multicast(),
    };
    !other && !super::near(ip)
}

/// Where Home may ask for a browser: outside, and at home only the services themselves. A box at home may have its streams on another port than its list, but on this computer every port is another program.
/// Where it begins counts, too: a film of Home's own comes from this computer.
pub fn guard(w: &Watch, t: &Ticket) -> Guard {
    guarded(w, &t.url, &t.headers, t.screen.as_ref().map_or(&[], |s| &s.places))
}
fn guarded(w: &Watch, url: &str, headers: &[(String, String)], more: &[(String, u16)]) -> Guard {
    let mut places = held(&w.now).lists.as_ref().map(|l| l.places()).unwrap_or_default();
    places.extend_from_slice(more);
    places.extend(place_of(&w.outside));
    if url.contains(&w.own) || headers.iter().any(|h| h.1.contains(&w.own)) {
        places.extend(place_of(url));
    }
    Arc::new(move |host, at| {
        let ip = at.ip().to_canonical();
        outside(ip) || places.iter().any(|(h, port)| h == host && (*port == at.port() || !ip.is_loopback() && !ip.is_unspecified()))
    })
}

pub fn sorry(s: &mut TcpStream, code: u16, w: &str) -> io::Result<()> {
    say(s, code, JSON, "", &why(w), true)
}

/// Something small and whole: its kind and what is in it.
fn small(w: &Watch, url: &str, most: u64, places: &[(String, u16)]) -> Result<(String, Vec<u8>), u16> {
    let mut p = pass(url, AGENT, &[], "", &guarded(w, url, &[], places), &Cancel::new()).map_err(|_| 502u16)?;
    if p.code != 200 {
        return Err(404);
    }
    let sort = p.head("content-type").to_ascii_lowercase();
    let mut b = vec![];
    (&mut p).take(most + 1).read_to_end(&mut b).map_err(|_| 502u16)?;
    if b.len() as u64 > most { Err(502) } else { Ok((sort, b)) }
}

fn whole(s: &mut TcpStream, sort: &str, more: &str, b: &[u8], with: bool) -> io::Result<()> {
    given(s, sort, &format!("{SAFE}{more}"), b, with)
}
fn given(s: &mut TcpStream, sort: &str, more: &str, b: &[u8], with: bool) -> io::Result<()> {
    let head = format!("HTTP/1.1 200 OK\r\nContent-Type: {sort}\r\nContent-Length: {}\r\n{more}Connection: close\r\n\r\n", b.len());
    s.write_all(head.as_bytes())?;
    if with { s.write_all(b) } else { Ok(()) }
}
const LONG: &str = "Cache-Control: private, max-age=604800, immutable\r\n";

/// What a picture is, by how it begins: servers say anything.
fn image(b: &[u8]) -> Option<&'static str> {
    Some(match b {
        [0xff, 0xd8, 0xff, ..] => "image/jpeg",
        [0x89, b'P', b'N', b'G', ..] => "image/png",
        [b'G', b'I', b'F', b'8', ..] => "image/gif",
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => "image/webp",
        [b'B', b'M', ..] => "image/bmp",
        [_, _, _, _, b'f', b't', b'y', b'p', b'a', b'v', b'i', ..] => "image/avif",
        [0, 0, 1, 0, ..] => "image/x-icon",
        _ => return None,
    })
}
/// The part of an address after `/media`, when it looks like a picture of Home itself. A Home has several addresses, so it is the tag that says whether it is one.
fn own_place(url: &str) -> Option<&str> {
    url.strip_prefix(HOME_PICTURE).or_else(|| {
        let (_, path) = url.strip_prefix("http://")?.split_once('/')?;
        path.strip_prefix("media").filter(|p| p.starts_with("/Items/"))
    })
}
/// An address for the browser and for records: a picture of Home without where Home is, and without its key.
pub fn plain_picture(w: &Watch, url: &str) -> String {
    match own_place(url).filter(|_| url.contains(&w.own)) {
        Some(p) => format!("{HOME_PICTURE}{}", p.split("&ApiKey=").next().unwrap_or(p)),
        None => url.into(),
    }
}
pub fn picture(s: &mut TcpStream, home: &Home, name: &str, with: bool) -> io::Result<()> {
    picture_as(s, home, name, (SAFE, &[]), with)
}
/// The same for a screen, with the ticket it has.
pub fn picture_for(s: &mut TcpStream, home: &Home, name: &str, ticket: &str, with: bool) -> io::Result<()> {
    let t = held(&home.watch.tickets).get(ticket).cloned();
    let Some(c) = t.as_ref().and_then(|t| t.screen.as_ref()) else { return sorry(s, 404, "ticket") };
    picture_as(s, home, name, (&c.head, &c.places), with)
}
fn picture_as(s: &mut TcpStream, home: &Home, name: &str, (safe, places): (&str, &[(String, u16)]), with: bool) -> io::Result<()> {
    let w = &home.watch;
    let long = format!("{safe}{LONG}");
    let Some(url) = w.seal.open("p", name) else { return sorry(s, 404, "path") };
    // Home does not ask itself over the network for what lies on its own disk.
    if let Some(at) = own_place(&url) {
        let b = media::picture_at(home, at).and_then(|p| std::fs::read(p.path).ok()).unwrap_or_default();
        if let Some(sort) = image(&b) {
            return given(s, sort, &long, &b, with);
        }
        if url.starts_with(HOME_PICTURE) {
            return sorry(s, 404, "picture");
        }
    }
    match small(w, &url, 12 << 20, places) {
        Ok((_, b)) => match image(&b) {
            Some(sort) => given(s, sort, &long, &b, with),
            None => sorry(s, 404, "picture"),
        },
        Err(code) => sorry(s, code, "picture"),
    }
}

pub fn words(s: &mut TcpStream, w: &Watch, name: &str, with: bool) -> io::Result<()> {
    let Some(url) = w.seal.open("t", name) else { return sorry(s, 404, "path") };
    match small(w, &url, 8 << 20, &[]) {
        Ok((_, b)) => whole(s, "application/octet-stream", "Cache-Control: private, max-age=3600\r\n", &b, with),
        Err(code) => sorry(s, code, "subtitles"),
    }
}

/// Letters the app has no font for, such as Arabic names of channels. Home keeps what was asked for, so nothing else learns who reads what.
pub fn font(s: &mut TcpStream, w: &Watch, name: &str, with: bool) -> io::Result<()> {
    let good = name.len() < 200 && !name.contains("..") && name.bytes().all(|b| b.is_ascii_alphanumeric() || b"/._-".contains(&b)) && [".woff2", ".ttf", ".otf"].iter().any(|e| name.ends_with(e));
    if !good {
        return sorry(s, 404, "path");
    }
    let sort = if name.ends_with("woff2") { "font/woff2" } else { "font/ttf" };
    let at = w.dir.join("fonts").join(hash(name));
    if let Ok(b) = std::fs::read(&at) {
        return whole(s, sort, LONG, &b, with);
    }
    let from = if w.outside.is_empty() { FONTS.to_string() } else { format!("{}/fonts/", w.outside) };
    match small(w, &format!("{from}{name}"), 8 << 20, &[]) {
        Ok((_, b)) => {
            let part = at.with_extension(hex(&random::<4>()));
            let _ = std::fs::create_dir_all(w.dir.join("fonts")).and_then(|()| std::fs::write(&part, &b)).and_then(|()| std::fs::rename(&part, &at));
            whole(s, sort, LONG, &b, with)
        }
        Err(code) => sorry(s, code, "font"),
    }
}

/// `ticket/play.ts`, or `ticket/u/address` for a piece of its playlist. `ticket/what` tells what is in it, `ticket/as/<sound>/<ms>` is a film with a sound that every browser plays from there on, and `ticket/live/<sound>` a channel. `ticket/one` is a channel in lists as one long answer. `?video=` says which pictures a browser plays.
pub fn play(s: &mut TcpStream, w: &Watch, a: &Ask, r: &Rights, name: &str, with: bool) -> io::Result<()> {
    let (id, rest) = name.split_once('/').unwrap_or((name, ""));
    let t = held(&w.tickets).get(id).filter(|t| t.device == r.id && t.screen.is_none()).cloned();
    let Some(t) = t else { return sorry(s, 404, "ticket") };
    *held(&t.used) = Instant::now();
    // A <video> does not tell a page why it stopped.
    if rest == "why" {
        return say(s, 200, JSON, "", &map([("code", number(t.said.load(Ordering::Relaxed)))]).text(), with);
    }
    if rest == "what" {
        return what(s, w, &t, with);
    }
    t.open.fetch_add(1, Ordering::SeqCst);
    let _less = Less(&t.open);
    // A channel in lists whose picture this browser does not play: one long answer, with one that it does.
    if rest == "one" {
        let Some(c) = browser(&a.query).filter(|_| t.live && convert::there(w).is_some()) else { return sorry(s, 404, "path") };
        return as_one(s, w, a, (id, &t, &c), with);
    }
    let (rest, sound) = match rest.strip_prefix("as/").map(|r| r.split_once('/').unwrap_or((r, ""))) {
        Some((n, ms)) => {
            let (ms, turn) = ms.split_once('/').unwrap_or((ms, ""));
            let Some(work) = held(&w.works).one(&t.device, id, turn.parse().unwrap_or(0)) else { return sorry(s, 409, "later") };
            return film(s, w, a, (id, &t), n.parse().unwrap_or(0), ms.parse::<u64>().unwrap_or(0) as f64 / 1000., &work);
        }
        None => rest.strip_prefix("live/").map_or((rest, None), |n| ("play", n.parse().ok())),
    };
    passes(s, w, a, (id, &t), rest, sound, with)
}
/// `ticket/play` and `ticket/u/address` for a screen.
pub fn play_for(s: &mut TcpStream, w: &Watch, a: &Ask, name: &str, with: bool) -> io::Result<()> {
    let (id, rest) = name.split_once('/').unwrap_or((name, ""));
    let Some(t) = held(&w.tickets).get(id).filter(|t| t.screen.is_some()).cloned() else { return sorry(s, 404, "ticket") };
    *held(&t.used) = Instant::now();
    t.open.fetch_add(1, Ordering::SeqCst);
    let _less = Less(&t.open);
    if let Some(c) = t.screen.as_ref().filter(|c| c.stream && is_list(&t.url)) {
        return as_one(s, w, a, (id, &t, c), with);
    }
    passes(s, w, a, (id, &t), rest, None, with)
}
/// A list as one long answer, for a screen that knows none.
fn as_one(s: &mut TcpStream, w: &Watch, a: &Ask, (id, t, c): (&str, &Ticket, &Screen), with: bool) -> io::Result<()> {
    let head = format!("HTTP/1.1 200 OK\r\nContent-Type: {}\r\nCache-Control: no-store\r\n{}Connection: close\r\n\r\n", c.mime, t.safe());
    if !with {
        return s.write_all(head.as_bytes());
    }
    let Some(work) = held(&w.works).one(&t.device, id, 0) else { return sorry(s, 409, "later") };
    let picture = match lists::look(w, t).filter(|(i, _)| !c.takes(i).0).map(|(_, b)| lists::anew(w, &b, &wanted(t, c))) {
        Some(Err(why)) => return say(s, 503, JSON, "", &map([("why", text("busy")), ("words", text(&why))]).text(), true),
        Some(Ok(p)) => p,
        None => None,
    };
    let url = lists::way(w, id, a.to.port(), true).to_string_lossy().into_owned();
    match convert::run(s, w, From::List(url), convert::Made { picture, ..Default::default() }, &work, &head) {
        Ok(false) => sorry(s, 502, "stream"),
        r => r.map(drop),
    }
}
fn passes(s: &mut TcpStream, w: &Watch, a: &Ask, (id, t): (&str, &Ticket), rest: &str, sound: Option<usize>, with: bool) -> io::Result<()> {
    let safe = t.safe();
    let part = rest.strip_prefix("u/");
    let url = match part {
        // Only what this very stream led to.
        Some(p) => match w.seal.open(id, p) {
            Some(u) => u,
            None => return sorry(s, 404, "path"),
        },
        None => t.url.clone(),
    };
    // Asking what a channel is must not take away the only connection it may have.
    if t.live && part.is_none() && !with && t.screen.is_some() {
        let mime = t.screen.as_ref().map_or("", |c| &c.mime);
        return s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\nCache-Control: no-store\r\n{safe}Connection: close\r\n\r\n").as_bytes());
    }
    let cancel = Cancel::new();
    if part.is_none() {
        std::mem::replace(&mut *held(&t.plays), cancel.clone()).cancel();
    }
    let mut p = match pass(&url, &t.agent, &t.headers, &a.range, &guard(w, t), &cancel) {
        Ok(p) => p,
        Err(_) if cancel.is_cancelled() => return Ok(()),
        Err(p) => {
            t.said.store(0, Ordering::Relaxed);
            return say(s, 502, JSON, "", &map([("why", text("stream")), ("words", text(&p.words))]).text(), with);
        }
    };
    t.said.store(p.code, Ordering::Relaxed);
    if !matches!(p.code, 200 | 206) {
        let code = if (400..600).contains(&p.code) { p.code } else { 502 };
        return say(s, code, JSON, "", &why("stream"), with);
    }
    let sort = p.head("content-type").split(';').next().unwrap_or("").trim().to_ascii_lowercase();
    let path = p.url.split(['?', '#']).next().unwrap_or("").to_ascii_lowercase();
    if sort.contains("mpegurl") || path.ends_with(".m3u8") || path.ends_with(".m3u") {
        return playlist(s, w, (id, t), p, with);
    }
    let sort = if ["video/", "audio/", "image/"].iter().any(|k| sort.starts_with(k)) && sort.bytes().all(|b| b.is_ascii_graphic()) { sort } else { "application/octet-stream".into() };
    let sort = t.screen.as_ref().map(|c| c.mime.clone()).filter(|m| part.is_none() && !m.is_empty()).unwrap_or(sort);
    // A channel says itself what is in it, so nobody has to ask twice.
    if t.live && part.is_none() && with {
        let mut first = vec![];
        let is = begin(&mut p, &mut first, 256 << 10);
        if first.is_empty() {
            return sorry(s, 502, "stream");
        }
        let n = sound.unwrap_or(0);
        let (ffmpeg, asks) = (convert::there(w).is_some(), if t.screen.is_none() { browser(&a.query) } else { None });
        let quiet = t.screen.is_none() && is.as_ref().is_some_and(|i| i.kind == "ts" && !i.picture.is_empty() && i.sounds.first().is_some_and(|s| !convert::plays(&s.codec))) && !ffmpeg;
        let (sees, hears) = match (&t.screen, is.as_ref().filter(|i| i.kind == "ts")) {
            (_, None) => (true, true),
            (Some(c), Some(i)) => c.takes(i),
            (None, Some(i)) => (asks.as_ref().is_none_or(|c| c.takes(i).0), i.sounds.get(n).is_none_or(|s| n == 0 && convert::plays(&s.codec))),
        };
        let change = ffmpeg && !(sees && hears);
        *held(&t.inside) = is;
        let head = format!("HTTP/1.1 200 OK\r\nContent-Type: {}\r\nCache-Control: no-store\r\n{safe}Connection: close\r\n\r\n", if change && t.screen.is_none() { "video/mp2t" } else { &sort });
        if change {
            let Some(work) = held(&w.works).one(&t.device, id, 0) else { return sorry(s, 409, "later") };
            let mut picture = None;
            if let Some(c) = t.screen.as_ref().or(asks.as_ref()).filter(|_| !sees) {
                lists::more(&mut p, &mut first, lists::BEGIN);
                match lists::anew(w, &first, &wanted(t, c)) {
                    Ok(p) => picture = p,
                    Err(why) => return say(s, 503, JSON, "", &map([("why", text("busy")), ("words", text(&why))]).text(), true),
                }
            }
            convert::run(s, w, From::Here(first, Box::new(p)), convert::Made { sound: n, picture, ..Default::default() }, &work, &head)?;
            return Ok(());
        }
        s.set_write_timeout(Some(Duration::from_secs(60)))?;
        s.write_all(head.as_bytes())?;
        if quiet {
            return on(s, inside::Mute::new(first, p), true);
        }
        s.write_all(&first)?;
        return on(s, p, true);
    }
    s.write_all(format!("HTTP/1.1 {} {}\r\nContent-Type: {sort}\r\nCache-Control: no-store\r\n{safe}{}Connection: close\r\n\r\n", p.code, word(p.code), lengths(&p)).as_bytes())?;
    if with { on(s, p, t.live) } else { Ok(()) }
}

/// Reads until it is known what this is, but not more than `most`.
pub fn begin(p: &mut impl Read, b: &mut Vec<u8>, most: usize) -> Option<Inside> {
    let mut part = vec![0; 32 << 10];
    loop {
        match p.read(&mut part) {
            Ok(n) if n > 0 => b.extend(&part[..n]),
            _ => return None,
        }
        match inside::look(b) {
            Look::Done(i) => return Some(i),
            Look::More if b.len() < most => {}
            _ if b.len() < 200 => {}
            _ => return None,
        }
    }
}

/// What is in a film, from its beginning and where that leads. One short connection after the other, all of them over before it plays.
fn find(w: &Watch, t: &Ticket) -> Result<Option<Inside>, u16> {
    let get = |from: u64, long: u64| {
        let p = pass(&t.url, &t.agent, &t.headers, &format!("bytes={from}-{}", from + long - 1), &guard(w, t), &Cancel::new()).map_err(|_| 0u16)?;
        // Some servers send all of it whatever was asked.
        if p.code == 206 || p.code == 200 && from == 0 { Ok(p.take(long)) } else { Err(p.code) }
    };
    let mut b = vec![];
    let first = get(0, 1 << 20)?;
    let all = first.get_ref().head("content-range").rsplit('/').next().and_then(|n| n.parse::<u64>().ok()).unwrap_or(0);
    first.take(64 << 10).read_to_end(&mut b).map_err(|_| 0u16)?;
    let (mut at, mut long) = match inside::look(&b) {
        // Only its last packets say how long it is.
        Look::Done(mut i) if i.kind == "ts" && all > 1 << 20 => {
            let mut last = vec![];
            if get(all - (512 << 10), 512 << 10).is_ok_and(|p| p.take(512 << 10).read_to_end(&mut last).is_ok()) {
                i.length = inside::between(&b, &last);
            }
            return Ok(Some(i));
        }
        Look::Done(i) => return Ok(Some(i)),
        Look::No => return Ok(None),
        Look::At(at, long) => (at, long),
        Look::More => {
            b.clear();
            return Ok(begin(&mut get(0, 4 << 20)?, &mut b, 4 << 20));
        }
    };
    for _ in 0..6 {
        if long > 24 << 20 {
            break;
        }
        b.clear();
        // What is said there is wanted, not a film that plays badly: no facts are no reason to stop.
        let Ok(p) = get(at, long.max(16)) else { break };
        if p.take(long.max(16)).read_to_end(&mut b).is_err() {
            break;
        }
        match inside::moov_at(&b) {
            Look::Done(i) => return Ok(Some(i)),
            Look::At(0, l) if l > long => long = l,
            Look::At(further, _) if further > 0 => (at, long) = (at + further, 0),
            _ => break,
        }
    }
    Ok(None)
}

/// `{code, with, kind, picture, length, sounds}`: what the service said, whether Home can change the sound, and what is in it.
fn what(s: &mut TcpStream, w: &Watch, t: &Ticket, with: bool) -> io::Result<()> {
    let mut is = held(&t.inside).clone();
    if is.is_none() && !t.live {
        match find(w, t) {
            Ok(i) => {
                t.said.store(200, Ordering::Relaxed);
                held(&t.inside).clone_from(&i);
                is = i;
            }
            Err(code) => t.said.store(code, Ordering::Relaxed),
        }
    }
    let mut o = is.unwrap_or_default().json();
    if let crate::records::Json::Map(m) = &mut o {
        m.insert("code".into(), number(t.said.load(Ordering::Relaxed)));
        m.insert("with".into(), crate::records::Json::Bool(convert::there(w).is_some()));
    }
    say(s, 200, JSON, "", &o.text(), with)
}

/// A film with another sound.
fn film(s: &mut TcpStream, w: &Watch, a: &Ask, (id, t): (&str, &Ticket), sound: usize, from: f64, work: &convert::Work) -> io::Result<()> {
    if convert::there(w).is_none() {
        return sorry(s, 404, "ffmpeg");
    }
    let hevc = held(&t.inside).as_ref().is_some_and(|i| i.picture == "hevc");
    // For this one time, and only from this computer.
    let key = hex(&random::<16>());
    {
        // An ffmpeg that was stopped a moment ago may still ask for more, and must not end what the new one reads.
        let mut ways = held(&w.own_ways);
        ways.retain(|_, (of, c)| {
            if of == id {
                c.cancel();
            }
            of != id
        });
        ways.insert(key.clone(), (id.to_string(), Cancel::new()));
    }
    std::mem::take(&mut *held(&t.plays)).cancel();
    let head = format!("HTTP/1.1 200 OK\r\nContent-Type: video/mp4\r\nCache-Control: no-store\r\n{SAFE}Connection: close\r\n\r\n");
    let r = convert::run(s, w, From::Home(format!("http://127.0.0.1:{}/web/f/{key}", a.to.port()), from), convert::Made { sound, hevc, picture: None }, work, &head);
    if let Some((_, c)) = held(&w.own_ways).remove(&key) {
        c.cancel();
    }
    match r {
        Ok(false) => sorry(s, 502, "stream"),
        r => r.map(drop),
    }
}

/// What ffmpeg reads: the film as it is.
pub fn for_ffmpeg(s: &mut TcpStream, w: &Watch, a: &Ask, key: &str, with: bool) -> io::Result<()> {
    let (key, rest) = key.split_once('/').unwrap_or((key, ""));
    let cancel = Cancel::new();
    let id = held(&w.own_ways).get_mut(key).map(|(id, c)| {
        if rest.is_empty() {
            std::mem::replace(c, cancel.clone()).cancel();
        }
        id.clone()
    });
    let Some(t) = id.and_then(|id| held(&w.tickets).get(&id).cloned()) else { return sorry(s, 404, "path") };
    if !rest.is_empty() {
        return lists::give(s, w, a, &t, key, rest, with);
    }
    *held(&t.used) = Instant::now();
    t.open.fetch_add(1, Ordering::SeqCst);
    let _less = Less(&t.open);
    let Ok(p) = pass(&t.url, &t.agent, &t.headers, &a.range, &guard(w, &t), &cancel) else { return sorry(s, 502, "stream") };
    // ffmpeg also asks behind the end, which says nothing about the service.
    if p.code != 416 {
        t.said.store(p.code, Ordering::Relaxed);
    }
    if !matches!(p.code, 200 | 206) {
        return sorry(s, if (400..600).contains(&p.code) { p.code } else { 502 }, "stream");
    }
    s.write_all(format!("HTTP/1.1 {} {}\r\nContent-Type: application/octet-stream\r\n{}Connection: close\r\n\r\n", p.code, word(p.code), lengths(&p)).as_bytes())?;
    if with { on(s, p, false) } else { Ok(()) }
}
fn lengths(p: &Passed) -> String {
    let mut o = String::new();
    for (k, name) in [("content-length", "Content-Length"), ("content-range", "Content-Range"), ("accept-ranges", "Accept-Ranges")] {
        let v = p.head(k);
        if !v.is_empty() && v.bytes().all(|b| b.is_ascii_graphic() || b == b' ') {
            o += &format!("{name}: {v}\r\n");
        }
    }
    o
}

/// Until one of the two leaves. A film that is paused is not read for a long time; a channel does not wait.
pub fn on(s: &mut TcpStream, mut p: impl Read, live: bool) -> io::Result<()> {
    s.set_write_timeout(Some(Duration::from_secs(if live { 60 } else { 4 * 3600 })))?;
    let mut b = vec![0; 64 << 10];
    loop {
        match p.read(&mut b)? {
            0 => return Ok(()),
            n => s.write_all(&b[..n])?,
        }
    }
}

/// Every address in it becomes one of Home's, for this ticket only.
fn playlist(s: &mut TcpStream, w: &Watch, (id, t): (&str, &Ticket), mut p: Passed, with: bool) -> io::Result<()> {
    let mut b = vec![];
    let from = p.url.clone();
    if (&mut p).take(8 << 20).read_to_end(&mut b).is_err() || !b.trim_ascii_start().starts_with(b"#EXTM3U") && !b.starts_with(b"\xef\xbb\xbf#EXTM3U") {
        return sorry(s, 502, "stream");
    }
    let to = |u: &str| {
        let u = joined(&from, u).filter(|u| u.starts_with("http")).unwrap_or_default();
        match &t.screen {
            _ if u.is_empty() => u,
            None => format!("/web/s/{id}/u/{}", w.seal.close(id, &u)),
            // A screen looks at how an address ends.
            Some(c) => format!("{}/u/{}.{}", c.base, w.seal.close(id, &u), end_of(&u)),
        }
    };
    let list = rewritten(&String::from_utf8_lossy(&b), &to);
    let sort = if t.screen.is_some() { "application/x-mpegurl" } else { "application/vnd.apple.mpegurl" };
    given(s, sort, &format!("{}Cache-Control: no-store\r\n", t.safe()), list.as_bytes(), with)
}
fn rewritten(text: &str, to: &dyn Fn(&str) -> String) -> String {
    let mut o = String::with_capacity(text.len() * 2);
    for l in text.lines() {
        let l = l.trim();
        if l.is_empty() || !l.starts_with('#') {
            o += &if l.is_empty() { String::new() } else { to(l) };
        } else if let Some((a, b)) = l.split_once("URI=\"")
            && let Some((u, rest)) = b.split_once('"')
        {
            // Keys, the beginning of pieces, other sounds and subtitles.
            o += &format!("{a}URI=\"{}\"{rest}", if u.starts_with("data:") { u.into() } else { to(u) });
        } else {
            o += l;
        }
        o.push('\n');
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn not_into_the_home() {
        for a in [
            "127.0.0.1",
            "192.168.1.1",
            "10.0.0.1",
            "169.254.169.254",
            "100.100.1.1",
            "0.0.0.0",
            "0.1.2.3",
            "224.0.0.1",
            "255.255.255.255",
            "::1",
            "::",
            "fe80::1",
            "fd00::1",
            "ff02::1",
            "::ffff:192.168.1.1",
            "::ffff:127.0.0.1",
        ] {
            assert!(!outside(a.parse().unwrap()), "{a}");
        }
        for a in ["8.8.8.8", "2001:4860:4860::8888", "::ffff:8.8.8.8"] {
            assert!(outside(a.parse().unwrap()), "{a}");
        }
    }

    #[test]
    fn playlists() {
        let to = |u: &str| format!("<{u}>");
        let t = "#EXTM3U\r\n#EXT-X-KEY:METHOD=AES-128,URI=\"k?a=b\",IV=0x1\n#EXTINF:4,\nseg1.ts\n\n http://a.example/2.ts \n#EXT-X-MAP:URI=\"data:x\"\n";
        assert_eq!(rewritten(t, &to), "#EXTM3U\n#EXT-X-KEY:METHOD=AES-128,URI=\"<k?a=b>\",IV=0x1\n#EXTINF:4,\n<seg1.ts>\n\n<http://a.example/2.ts>\n#EXT-X-MAP:URI=\"data:x\"\n");
    }
}
