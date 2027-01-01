//! Plex: signing in at plex.tv with a code, the servers somebody may use, and the same questions as for Jellyfin in the words of a Plex Media Server.
//! By the description at developer.plex.tv. What is on the server is asked from the server itself; plex.tv only says who somebody is and where the servers are.

use super::*;
use crate::{MovieDetails, mark};
use std::collections::HashMap;

/// What stands before a picture of Plex in a list: its pictures need the key, and a key does not belong into a list. [`plex_picture`] puts it there.
const PICTURE: &str = "plex:";
const LIBRARY: &str = "com.plexapp.plugins.library";
/// Address and token by "server.person".
static GALLERIES: Mutex<Option<HashMap<String, (String, String)>>> = Mutex::new(None);

/// Somebody of a Plex Home.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlexPerson {
    pub id: String,
    pub name: String,
    pub picture: String,
    /// Has a PIN.
    pub pin: bool,
}

/// A server this person may use. Printing it does not show the token.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlexServer {
    pub place: Place,
    /// The best first; none of them answered when `place.address` is "".
    pub addresses: Vec<String>,
    pub pass: Pass,
}

/// Where plex.tv is. A test may say another one, but only on this very computer.
fn tv_at() -> String {
    std::env::var("LECTUSPLAY_PLEX").ok().filter(|a| a.starts_with("http://127.0.0.1:")).unwrap_or_else(|| "https://plex.tv".into())
}

pub(super) fn heads(d: &Device, token: &str) -> Vec<(&'static str, String)> {
    let version = if d.version.is_empty() { "1.0" } else { &d.version };
    let ascii = |s: &str| s.chars().filter(|c| (' '..='~').contains(c)).collect::<String>();
    let mut l = vec![
        ("Accept", "application/json".to_string()),
        ("X-Plex-Product", "LectusPlay".into()),
        ("X-Plex-Version", ascii(version)),
        ("X-Plex-Client-Identifier", ascii(&d.id)),
        ("X-Plex-Device-Name", ascii(&d.name)),
        ("X-Plex-Platform", "LectusPlay".into()),
    ];
    if !token.is_empty() {
        l.push(("X-Plex-Token", token.to_string()));
    }
    l
}

/// The number of the server at an address, without saying who asks.
pub(super) fn who_is(address: &str, d: &Device, waits: (u64, u64), cancel: &Cancel) -> Result<String, Fail> {
    let (code, b) = call(&format!("{address}/identity"), "GET", &[("Accept", "application/json".into())], "", &agent(d), waits, cancel)?;
    if code >= 400 {
        return Err(if code >= 500 { Fail::Refused(code) } else { Fail::Bad });
    }
    let id = Json::read(&b[..]).ok().map(|j| inner(&j).text("machineIdentifier")).unwrap_or_default();
    if id.is_empty() { Err(Fail::Bad) } else { Ok(id) }
}

// ---------------------------------------------------------------- plex.tv

fn tv(method: &str, path: &str, token: &str, d: &Device, cancel: &Cancel) -> Result<Json, Problem> {
    let none = || Problem::server("No answer from plex.tv. Are you connected to the internet?", "No answer");
    match call(&format!("{}/api/v2{path}", tv_at()), method, &heads(d, token), "", &agent(d), (8, 20), cancel) {
        Ok((200..300, b)) if b.is_empty() => Ok(Json::Null),
        Ok((200..300, b)) => Json::read(&b[..]).map_err(|_| none()),
        Ok((401, _)) => Err(Problem::new(ProblemKind::Login, "Plex has signed this device out. Sign in again.", "Signed out")),
        Ok((403, _)) => Err(Problem::new(ProblemKind::Login, "That PIN is not right.", "Wrong PIN")),
        Ok((404, _)) => Err(Problem::server("The code is too old. Ask for a new one.", "Too old")),
        Ok((429, _)) => Err(Problem::server("Plex asks for a break. Try again in a few minutes.", "Error 429")),
        Ok((c, _)) => Err(Problem::server(format!("plex.tv answered with error {c}. Try again later."), format!("Error {c}"))),
        Err(Fail::Cancelled) => Err(Problem::cancelled()),
        Err(_) => Err(none()),
    }
}

/// A code of four letters to type at plex.tv/link.
pub fn plex_start(d: &Device, cancel: &Cancel) -> Result<Quick, Problem> {
    let j = tv("POST", "/pins", "", d, cancel)?;
    let q = Quick { code: j.text("code"), secret: j.text("id") };
    if q.code.is_empty() || q.secret.is_empty() { Err(Problem::server("plex.tv gave no code. Try again later.", "No code")) } else { Ok(q) }
}

/// Waits until the code was typed. What it gives is for plex.tv; every server has a key of its own.
pub fn plex_wait(q: &Quick, d: &Device, cancel: &Cancel) -> Result<Pass, Problem> {
    let end = Instant::now() + seconds(900);
    let mut quiet = 0;
    while Instant::now() < end {
        match tv("GET", &format!("/pins/{}?code={}", enc(&q.secret), enc(&q.code)), "", d, cancel) {
            Ok(j) => {
                quiet = 0;
                // Until then it is null.
                if let Some(Json::Text(token)) = j.get("authToken").filter(|t| matches!(t, Json::Text(s) if !s.is_empty())) {
                    return plex_self(token, d, cancel);
                }
            }
            Err(p) if p.brief != "No answer" && !p.brief.starts_with("Error 5") || quiet >= 5 => return Err(p),
            Err(_) => quiet += 1,
        }
        if !cancel.sleep(Duration::from_millis(2000)) {
            return Err(Problem::cancelled());
        }
    }
    Err(Problem::server("The code is too old. Ask for a new one.", "Too old"))
}

fn plex_self(token: &str, d: &Device, cancel: &Cancel) -> Result<Pass, Problem> {
    let u = tv("GET", "/user", token, d, cancel)?;
    let user = [u.text("friendlyName"), u.text("title"), u.text("username")].into_iter().find(|n| !n.is_empty()).unwrap_or_default();
    Ok(Pass { user, user_id: u.text("id"), token: token.into() })
}

/// The people of their Plex Home; nobody when they are alone.
pub fn plex_people(p: &Pass, d: &Device, cancel: &Cancel) -> Vec<PlexPerson> {
    let Ok(j) = tv("GET", "/home/users", &p.token, d, cancel) else { return vec![] };
    let l: Vec<PlexPerson> = list(&j, "users")
        .iter()
        .map(|u| PlexPerson {
            id: u.text("uuid"),
            name: [u.text("friendlyName"), u.text("title"), u.text("username")].into_iter().find(|n| !n.is_empty()).unwrap_or_default(),
            picture: Some(u.text("thumb")).filter(|t| t.starts_with("http")).unwrap_or_default(),
            pin: yes(u, "protected"),
        })
        .filter(|u| !u.id.is_empty() && !u.name.is_empty())
        .collect();
    if l.len() > 1 { l } else { vec![] }
}

pub fn plex_switch(p: &Pass, to: &PlexPerson, pin: &str, d: &Device, cancel: &Cancel) -> Result<Pass, Problem> {
    let pin = if to.pin { format!("?pin={}", enc(pin.trim())) } else { String::new() };
    let j = tv("POST", &format!("/home/users/{}/switch{pin}", enc(&to.id)), &p.token, d, cancel).map_err(|e| {
        // For a wrong PIN it says that nobody is signed in.
        if to.pin && e.kind == ProblemKind::Login { Problem::new(ProblemKind::Login, "That PIN is not right.", "Wrong PIN") } else { e }
    })?;
    let token = j.text("authToken");
    if token.is_empty() {
        return Err(Problem::server("Plex did not let this person in. Try again later.", "No key"));
    }
    Ok(Pass { user: to.name.clone(), user_id: j.text("id"), token })
}

struct Way {
    uri: String,
    /// The same without a certificate: some routers do not let the name of a plex.direct address through.
    plain: Option<String>,
    /// 0 at home, 1 from outside, 2 over the servers of Plex.
    far: u8,
}
fn ways(j: &Json) -> Vec<Way> {
    let mut l: Vec<Way> = list(j, "connections")
        .iter()
        .filter(|c| c.text("uri").starts_with("http"))
        .map(|c| Way {
            uri: base(&c.text("uri")),
            plain: (yes(c, "local") && !c.text("address").contains(':')).then(|| format!("http://{}:{}", c.text("address"), c.text("port"))),
            far: if yes(c, "relay") { 2 } else { !yes(c, "local") as u8 },
        })
        .collect();
    l.sort_by_key(|w| w.far);
    l
}

fn servers(token: &str, d: &Device, cancel: &Cancel) -> Result<Vec<Json>, Problem> {
    let j = tv("GET", "/resources?includeHttps=1&includeRelay=1", token, d, cancel)?;
    let Json::List(l) = j else { return Ok(vec![]) };
    Ok(l.into_iter().filter(|s| s.text("provides").split(',').any(|p| p == "server") && !s.text("clientIdentifier").is_empty() && !s.text("accessToken").is_empty()).collect())
}

/// The addresses of a server, those that answer now before the others. The second is how many do.
fn reached(id: &str, l: &[Way], d: &Device, cancel: &Cancel) -> (Vec<String>, usize) {
    let is_it = |a: &str| who_is(a, d, (4, 6), cancel).is_ok_and(|x| x == id);
    let there: Vec<Option<String>> = std::thread::scope(|s| {
        let all: Vec<_> = l.iter().map(|w| s.spawn(|| if is_it(&w.uri) { Some(w.uri.clone()) } else { w.plain.clone().filter(|a| is_it(a)) })).collect();
        all.into_iter().map(|h| h.join().ok().flatten()).collect()
    });
    let mut out: Vec<String> = there.iter().flatten().cloned().collect();
    let n = out.len();
    for w in l {
        if !out.contains(&w.uri) {
            out.push(w.uri.clone());
        }
    }
    (out, n)
}

/// Every server this person may use, with where it answers from here.
pub fn plex_servers(p: &Pass, d: &Device, cancel: &Cancel) -> Result<Vec<PlexServer>, Problem> {
    let l = servers(&p.token, d, cancel)?;
    let mut out: Vec<PlexServer> = std::thread::scope(|s| {
        let all: Vec<_> = l
            .iter()
            .map(|j| {
                s.spawn(|| {
                    let id = j.text("clientIdentifier");
                    let (addresses, n) = reached(&id, &ways(j), d, cancel);
                    let place =
                        Place { address: if n > 0 { addresses[0].clone() } else { String::new() }, name: j.text("name"), version: j.text("productVersion"), id, plex: true, ..Place::default() };
                    PlexServer { place, addresses, pass: Pass { token: j.text("accessToken"), ..p.clone() } }
                })
            })
            .collect();
        all.into_iter().filter_map(|h| h.join().ok()).collect()
    });
    if cancel.is_cancelled() {
        return Err(Problem::cancelled());
    }
    out.sort_by_key(|s| s.place.address.is_empty());
    Ok(out)
}

// ---------------------------------------------------------------- what its answers look like

fn inner(j: &Json) -> &Json {
    j.get("MediaContainer").unwrap_or(j)
}
fn things(j: &Json) -> &[Json] {
    let l = list(inner(j), "Metadata");
    if l.is_empty() { list(inner(j), "Directory") } else { l }
}
fn tags(j: &Json, k: &str, most: usize) -> String {
    list(j, k).iter().map(|x| x.text("tag")).filter(|t| !t.is_empty()).take(most).collect::<Vec<_>>().join(", ")
}
fn number(j: &Json, k: &str) -> f32 {
    j.text(k).parse().unwrap_or(0.0)
}
/// What viewers give, else what critics do.
fn rating(j: &Json) -> f32 {
    Some(number(j, "audienceRating")).filter(|r| *r > 0.0).unwrap_or_else(|| number(j, "rating"))
}
fn kind_of(j: &Json) -> Option<Kind> {
    match j.text("type").as_str() {
        "movie" => Some(Kind::Movie),
        "show" => Some(Kind::Series),
        _ => None,
    }
}
fn streams(part: &Json, kind: i32) -> impl Iterator<Item = &Json> {
    list(part, "Stream").iter().filter(move |s| s.int("streamType", 0) == kind)
}
fn media_facts(n: &mut Name, m: &Json) {
    let (w, h) = (m.int("width", 0), m.int("height", 0));
    n.quality = match m.text("videoResolution").to_lowercase().as_str() {
        "4k" | "8k" => 4,
        "1080" => 3,
        "720" => 2,
        "" if w == 0 => 0,
        "" if w >= 3000 || h >= 1500 => 4,
        "" if w >= 1800 || h >= 1000 => 3,
        "" if w >= 1200 || h >= 700 => 2,
        _ => 1,
    };
    if m.text("videoCodec") == "hevc" {
        n.extra |= mark::HEVC;
    }
    let part = list(m, "Part").first();
    if let Some(v) = part.and_then(|p| streams(p, 1).next()) {
        if yes(v, "DOVIPresent") {
            n.extra |= mark::DOLBY;
        } else if matches!(v.text("colorTrc").as_str(), "smpte2084" | "arib-std-b67") {
            n.extra |= mark::HDR;
        }
    }
    if let Some(p) = part {
        let l: Vec<String> = streams(p, 2).map(|s| s.text("languageTag")).collect();
        n.language = streams(p, 2).find(|s| yes(s, "selected") || yes(s, "default")).or(streams(p, 2).next()).map_or(0, |s| names::language_of_code(&s.text("languageTag")));
        if l.iter().filter(|x| !x.is_empty()).collect::<HashSet<_>>().len() > 1 {
            n.extra |= mark::ALSO;
        }
    }
}

/// "plex:<server>.<person>/library/metadata/5/thumb/1?720x720" with the address and the key it has today; None for what is no such picture.
pub fn plex_picture(of: &str) -> Option<String> {
    let (who, rest) = of.strip_prefix(PICTURE)?.split_once('/')?;
    let g = GALLERIES.lock().unwrap_or_else(|e| e.into_inner());
    let Some((at, token)) = g.as_ref().and_then(|g| g.get(who)) else { return Some(String::new()) };
    let (path, size) = rest.rsplit_once('?')?;
    let (w, h) = size.split_once('x')?;
    Some(format!("{at}/photo/:/transcode?width={w}&height={h}&minSize=1&upscale=0&url={}&X-Plex-Token={}", enc(&format!("/{path}")), enc(token)))
}

// ---------------------------------------------------------------- one server

impl MediaServer {
    /// A Plex Media Server with somebody signed in.
    pub fn plex(service: u16, server: &str, addresses: Vec<String>, user_id: &str, token: &str, device: Device) -> MediaServer {
        let m = MediaServer { plex: true, ..MediaServer::new(service, server, false, addresses, user_id, token, device) };
        m.hang();
        m
    }
    /// Tells where its pictures are now.
    pub(super) fn hang(&self) {
        if self.plex {
            GALLERIES.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default().insert(format!("{}.{}", self.id, self.user), (self.address(), self.token.clone()));
        }
    }
    /// The address at home is another one since yesterday, as most have it from outside: plex.tv knows the new one.
    pub(super) fn plex_moved(&self, cancel: &Cancel) -> Option<String> {
        let l = servers(&self.token, &self.device, cancel).ok()?;
        let (a, n) = reached(&self.id, &ways(l.iter().find(|s| s.text("clientIdentifier") == self.id)?), &self.device, cancel);
        a.into_iter().next().filter(|_| n > 0)
    }

    fn art(&self, path: &str, wide: u32, high: u32) -> String {
        if path.is_empty() || path.starts_with("http") { path.into() } else { format!("{PICTURE}{}.{}{path}?{wide}x{high}", self.id, self.user) }
    }
    fn poster(&self, j: &Json) -> String {
        self.art(&j.text("thumb"), 480, 720)
    }

    /// What is only said and has no answer worth reading.
    fn say(&self, method: &str, path: &str, cancel: &Cancel) -> Result<(), Problem> {
        match self.ask(method, path, "", cancel) {
            Err(p) if p.brief != "Not a media server" => Err(p),
            _ => Ok(()),
        }
    }

    pub(super) fn plex_check(&self, cancel: &Cancel) -> Result<String, Problem> {
        let j = self.get("/", cancel)?;
        Ok(inner(&j).text("myPlexUsername"))
    }

    fn sections(&self, kind: Kind, cancel: &Cancel) -> Result<Vec<(String, String)>, Problem> {
        let what = if kind == Kind::Series { "show" } else { "movie" };
        let j = self.get("/library/sections", cancel)?;
        Ok(list(inner(&j), "Directory").iter().filter(|s| s.text("type") == what && !s.text("key").is_empty()).map(|s| (s.text("key"), s.text("title"))).collect())
    }

    /// Everything a question finds, until `on` has enough.
    fn leaf_pages(&self, path: &str, cancel: &Cancel, mut on: impl FnMut(&Json) -> bool) -> Result<(), Problem> {
        let (mut from, sign) = (0, if path.contains('?') { '&' } else { '?' });
        loop {
            let j = self.get(&format!("{path}{sign}X-Plex-Container-Start={from}&X-Plex-Container-Size={PAGE}"), cancel)?;
            let l = things(&j);
            for x in l {
                if !on(x) {
                    return Ok(());
                }
            }
            from += l.len();
            let all = long(inner(&j), "totalSize");
            if l.is_empty() || l.len() < PAGE && all == 0 || all > 0 && from as i64 >= all {
                return Ok(());
            }
        }
    }

    pub(super) fn plex_load(&self, kind: Kind, cancel: &Cancel, on: On) -> Result<List, Problem> {
        let mut w = Writer::new(self.service);
        if kind == Kind::Live {
            return Ok(w.finish(true));
        }
        let (l, mut n) = (self.sections(kind, cancel)?, 0u32);
        for (key, name) in &l {
            // "Films" and "Films for children" are kept apart, but one alone is no choice.
            let folder = if l.len() > 1 { key.as_str() } else { "" };
            if !folder.is_empty() {
                w.category(kind, key, name);
            }
            self.leaf_pages(&format!("/library/sections/{key}/all?type={}&sort=titleSort", if kind == Kind::Series { 2 } else { 1 }), cancel, |j| {
                count(&mut n, on);
                self.plex_title(&mut w, kind, folder, j, n);
                true
            })?;
        }
        Ok(w.finish(true))
    }

    /// One row for each file, as with Jellyfin.
    fn plex_title(&self, w: &mut Writer, kind: Kind, folder: &str, j: &Json, n: u32) {
        let (id, title) = (j.text("ratingKey"), j.text("title"));
        if id.is_empty() || title.trim().is_empty() {
            return;
        }
        let icon = self.poster(j);
        let genres = tags(j, "Genre", 8);
        let about = about(Some(&j.text("summary")), Some(&tags(j, "Role", 8)), Some(&tags(j, "Director", 4)));
        let age = crate::age_of(&j.text("contentRating")).map_or(0, crate::limits::age_mark);
        let files = list(j, "Media");
        for (i, m) in files.iter().map(Some).chain(files.is_empty().then_some(None)).enumerate() {
            let mut name = Name { title: title.trim().into(), year: j.int("year", 0), extra: age, ..Name::default() };
            let mut ext = String::new();
            if let Some(m) = m {
                media_facts(&mut name, m);
                ext = m.text("container");
            }
            if !j.text("editionTitle").is_empty() {
                name.tag = Some(format!("{}{}", crate::catalog::EDITION, j.text("editionTitle")));
            }
            let xid = if i == 0 { id.clone() } else { format!("{id}.{}", m.map(|m| m.text("id")).unwrap_or_default()) };
            w.put(
                kind,
                &xid,
                name,
                Facts {
                    cat: Some(folder).filter(|f| !f.is_empty()),
                    icon: Some(&icon),
                    rating: rating(j),
                    added: long(j, "addedAt"),
                    num: n as i32,
                    genre: Some(&genres),
                    ext: Some(&ext),
                    about: &about,
                    ..Facts::default()
                },
            );
        }
    }

    fn plex_episode(&self, j: &Json) -> Episode {
        Episode {
            season: j.int("parentIndex", 1),
            number: j.int("index", 0),
            title: j.text("title").trim().into(),
            extension: list(j, "Media").first().map(|m| m.text("container")).unwrap_or_default(),
            seconds: (long(j, "duration") / 1000) as i32,
            picture: self.art(&j.text("thumb"), 640, 360),
            plot: j.text("summary").trim().into(),
            day: j.text("originallyAvailableAt").chars().take(10).collect(),
            added: long(j, "addedAt") * 1000,
            rating: rating(j),
            id: j.text("ratingKey"),
            ..Episode::default()
        }
    }

    pub(super) fn plex_episodes(&self, show: &str, cancel: &Cancel) -> Result<Vec<Episode>, Problem> {
        let mut l = vec![];
        self.leaf_pages(&format!("/library/metadata/{}/allLeaves", enc(item(show))), cancel, |j| {
            if !j.text("ratingKey").is_empty() {
                l.push(self.plex_episode(j));
            }
            true
        })?;
        l.sort_by_key(|e| (e.season == 0, e.season, e.number));
        Ok(l)
    }

    fn one(&self, id: &str, more: &str, cancel: &Cancel) -> Result<Json, Problem> {
        let j = self.get(&format!("/library/metadata/{}{more}", enc(item(id))), cancel)?;
        things(&j).first().cloned().ok_or_else(|| Problem::server("Your server does not have this any more.", "Error 404"))
    }

    // ---- playing

    /// Why this device cannot take a file as it is, in one sentence.
    fn cannot(&self, m: &Json) -> Option<&'static str> {
        if self.device.all {
            return None;
        }
        let (exact, p) = (self.exact(), &self.device.plays);
        let part = list(m, "Part").first();
        let has = |own: &[String], usual: &str, x: &str| x.is_empty() || if exact { own.iter().any(|o| o == x) } else { usual.split(',').any(|u| u == x) };
        let plain = |x: String| match x.as_str() {
            "dca" => "dts".to_string(),
            "pcm" => "pcm_s16le".into(),
            _ => x,
        };
        if !has(&p.video, plays::VIDEO, &m.text("videoCodec")) {
            return Some("This device can’t play its picture as it is.");
        }
        if exact && p.width > 0 && m.int("width", 0) > p.width as i32 {
            return Some("Its picture is too large for this device.");
        }
        if exact && let Some(v) = part.and_then(|x| streams(x, 1).next()) {
            let can = |h: &str| p.hdr.iter().any(|x| x == h);
            let wants = match v.text("colorTrc").as_str() {
                // Dolby Vision that has no other picture in it.
                _ if yes(v, "DOVIPresent") && v.int("DOVIBLCompatID", 1) == 0 => "DOVI",
                "smpte2084" => "HDR10",
                "arib-std-b67" => "HLG",
                _ => "",
            };
            if !wants.is_empty() && !can(wants) {
                return Some("This device can’t show its HDR colours.");
            }
            if m.text("videoCodec") == "h264" && v.int("bitDepth", 8) > 8 {
                return Some("This device can’t play its picture as it is.");
            }
        }
        if !has(&p.audio, plays::AUDIO, &plain(m.text("audioCodec"))) || exact && p.channels > 0 && m.int("audioChannels", 0) > p.channels as i32 {
            return Some("This device can’t play its sound as it is.");
        }
        let container = m.text("container");
        // ffmpeg knows mp4, mov and m4v as one.
        let same: &[&str] = match container.as_str() {
            "mp4" | "mov" | "m4v" => &["mp4", "mov", "m4v"],
            "mpegts" | "ts" => &["mpegts", "ts"],
            c => &[c],
        };
        (!same.iter().any(|c| has(&p.boxes, plays::BOXES, c))).then_some("This device can’t open its kind of file.")
    }

    pub(super) fn plex_play(&self, id: &str, cancel: &Cancel) -> Result<Playable, Problem> {
        let (id, most) = wanted(id);
        let (id, file) = id.split_once('.').unwrap_or((id, ""));
        let j = self.one(id, "?includeChapters=1&includeMarkers=1", cancel)?;
        let files = list(&j, "Media");
        let Some((n, m)) = files.iter().enumerate().find(|(_, m)| file.is_empty() || m.text("id") == file) else {
            return Err(Problem::server("Your server can't play this here.", "Can't play"));
        };
        let parts = list(m, "Part");
        let Some(part) = parts.first() else { return Err(Problem::server("Your server can't play this here.", "Can't play")) };
        let now = self.address();
        let length = Some(long(&j, "duration")).filter(|d| *d > 0).unwrap_or_else(|| long(m, "duration"));
        // A film on two discs only comes in one piece from the server.
        let why = if parts.len() > 1 { Some("It is made of several files.") } else { self.cannot(m) };
        let play = format!("{:x}{:x}", std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_nanos()), std::process::id());
        let mut converted = None;
        if most.is_some() || why.is_some() {
            let q = self.conversion(id, n, parts.len() > 1, most, &play);
            let said = self.get(&format!("/video/:/transcode/universal/decision?{q}"), cancel);
            let good = said.as_ref().is_ok_and(|j| {
                let of = |k: &str| inner(j).int(k, 1000);
                of("generalDecisionCode") < 2000 && of("transcodeDecisionCode") < 2000
            });
            if good {
                converted = Some(format!("{now}/video/:/transcode/universal/start.m3u8?{q}"));
            } else if most.is_some() || self.exact() || parts.len() > 1 {
                return Err(match said {
                    Err(p) if p.brief != "Error 400" && p.brief != "Error 403" => p,
                    _ => Problem::server("Your server can't convert this for this device, or you may not ask it to.", "Can't play"),
                });
            }
        }
        let key = part.text("key");
        if converted.is_none() && key.is_empty() {
            return Err(Problem::server("Your server can't play this here.", "Can't play"));
        }
        let why = match (&converted, most) {
            (None, _) => "",
            (_, Some(_)) => "It is made smaller for this connection.",
            _ => why.unwrap_or(""),
        };
        let subtitles = streams(part, 3)
            .filter(|s| !s.text("key").is_empty() && !matches!(s.text("codec").as_str(), "pgs" | "vobsub" | "dvb_subtitle"))
            .map(|s| Outside {
                // The end says to a player what it is.
                url: format!("{now}{}?X-Plex-Token={}&end=.{}", s.text("key"), enc(&self.token), Some(s.text("codec")).filter(|c| !c.is_empty()).unwrap_or_else(|| "srt".into())),
                language: s.text("languageTag"),
                name: [s.text("title"), s.text("displayTitle")].into_iter().find(|t| !t.is_empty()).unwrap_or_default(),
                beside: true,
            })
            .collect();
        let times: Vec<String> = list(&j, "Marker")
            .iter()
            .filter_map(|x| {
                let k = match x.text("type").as_str() {
                    "intro" => "intro",
                    "credits" => "credits",
                    _ => return None,
                };
                let (from, to) = (long(x, "startTimeOffset"), long(x, "endTimeOffset"));
                (to > from).then(|| format!("{k}startms={from}\n{k}endms={to}"))
            })
            .collect();
        Ok(Playable {
            url: converted.clone().unwrap_or_else(|| format!("{now}{key}")),
            headers: self.headers().into_iter().map(|(k, v)| (k.to_string(), v)).collect(),
            subtitles,
            times: times.join("\n"),
            chapters: self.plex_chapters(&j),
            timeline: self.stills(part, m, length),
            bits: long(m, "bitrate") * 1000,
            high: m.int("height", 0).max(m.int("width", 0) / 16 * 9),
            makes: true,
            session: Session { item: id.into(), source: format!("{}/{length}", m.text("id")), play, live: String::new(), converted: converted.is_some(), why: why.into() },
        })
    }

    /// What to ask for when the server has to make a stream of it.
    fn conversion(&self, id: &str, file: usize, whole: bool, most: Option<u32>, play: &str) -> String {
        let p = &self.device.plays;
        let sound: Vec<&str> = ["aac", "mp3", "ac3", "eac3"].into_iter().filter(|a| matches!(*a, "aac" | "mp3") || self.device.all || self.exact() && p.audio.iter().any(|x| x == a)).collect();
        let channels = if self.exact() && p.channels > 0 { p.channels.clamp(2, 8) } else { 6 };
        let extra = format!(
            "add-transcode-target(type=videoProfile&context=streaming&protocol=hls&container=mpegts&videoCodec=h264&audioCodec={}&replace=true)+add-limitation(scope=videoCodec&scopeName=h264&type=upperBound&name=video.bitDepth&value=8&replace=true)",
            sound.join(",")
        );
        let (w, h) = match most.map_or(0, high_for) {
            480 => (854, 480),
            720 => (1280, 720),
            _ => (1920, 1080),
        };
        let kbits = most.map_or(20_000, |b| b / 1000);
        let mut q = format!(
            "path={}&mediaIndex={file}&partIndex={}&protocol=hls&directPlay=0&directStream=1&directStreamAudio=1&fastSeek=1&hasMDE=1&subtitles=none&videoQuality=100&videoResolution={w}x{h}&maxVideoBitrate={kbits}&videoBitrate={kbits}&audioChannelCount={channels}&transcodeSessionId={play}&session={play}",
            enc(&format!("/library/metadata/{id}")),
            if whole { -1 } else { 0 }
        );
        // A player asks for the pieces by itself, and the server has to know that it is the same one.
        for (k, v) in heads(&self.device, "").iter().filter(|h| h.0.starts_with("X-")) {
            q += &format!("&{k}={}", enc(v));
        }
        q + &format!("&X-Plex-Session-Identifier={play}&X-Plex-Client-Profile-Name=Generic&X-Plex-Client-Profile-Extra={}", enc(&extra))
    }

    fn plex_chapters(&self, j: &Json) -> Vec<Chapter> {
        let of = |(n, c): (usize, &Json)| Chapter {
            name: Some(c.text("tag").trim().to_string()).filter(|t| !t.is_empty()).unwrap_or_else(|| format!("Chapter {}", n + 1)),
            ms: long(c, "startTimeOffset"),
            picture: self.art(&c.text("thumb"), 400, 225),
        };
        let mut l: Vec<Chapter> = list(j, "Chapter").iter().enumerate().map(of).collect();
        l.sort_by_key(|c| c.ms);
        l
    }

    /// Plex gives one small picture at a time.
    fn stills(&self, part: &Json, m: &Json, length: i64) -> Option<Timeline> {
        if !part.text("indexes").split(',').any(|i| i == "sd") || length <= 0 {
            return None;
        }
        let every = (length / 900 / 10_000 + 1) * 10_000;
        let (w, h) = (m.int("width", 16).max(1), m.int("height", 9).max(1));
        let sheet = |i: i64| format!("{}/library/parts/{}/indexes/sd/{}?X-Plex-Token={}", self.address(), part.text("id"), i * every, enc(&self.token));
        let count = length / every + 1;
        Some(Timeline { sheets: (0..count).map(sheet).collect(), width: 320, height: (320 * h / w).clamp(100, 320), across: 1, down: 1, every, count: count as i32 })
    }

    pub(super) fn plex_tell(&self, what: Tell, s: &Session, at: i64, paused: bool, cancel: &Cancel) -> Result<(), Problem> {
        let state = match what {
            Tell::Stop => "stopped",
            _ if paused => "paused",
            _ => "playing",
        };
        let id = item(&s.item);
        let length = s.source.split_once('/').map_or("0", |x| x.1);
        let r = self.say(
            "GET",
            &format!(
                "/:/timeline?ratingKey={id}&key={}&identifier={LIBRARY}&state={state}&time={}&duration={length}&X-Plex-Session-Identifier={}",
                enc(&format!("/library/metadata/{id}")),
                at.max(0),
                enc(&s.play)
            ),
            cancel,
        );
        if what == Tell::Stop && s.converted {
            let _ = self.say("GET", &format!("/video/:/transcode/universal/stop?session={}", enc(&s.play)), cancel);
        }
        r
    }

    // ---- places and marks

    pub(super) fn plex_seen(&self, all: bool, cancel: &Cancel) -> Result<Vec<Seen>, Problem> {
        let seen = |j: &Json, next: bool| {
            let show = j.text("type") == "episode";
            let at = long(j, "viewOffset") / 1000;
            Seen {
                title: j.text(if show { "grandparentRatingKey" } else { "ratingKey" }),
                kind: if show { Kind::Series } else { Kind::Movie },
                episode: show.then(|| self.plex_episode(j)),
                at: if next { 0 } else { at },
                length: long(j, "duration") / 1000,
                done: !next && at == 0 && long(j, "viewCount") > 0,
                when: if next { 0 } else { long(j, "lastViewedAt") * 1000 },
                next,
            }
        };
        let mut l = vec![];
        for (kind, what) in [(Kind::Movie, 1), (Kind::Series, 4)] {
            for (key, _) in self.sections(kind, cancel)? {
                let from = l.len();
                // The last ones first, and then come those that nobody ever opened.
                self.leaf_pages(&format!("/library/sections/{key}/all?type={what}&sort=lastViewedAt:desc"), cancel, |j| {
                    let s = seen(j, false);
                    let there = s.when > 0 || s.at > 0 || s.done;
                    if s.at > 0 || s.done {
                        l.push(s);
                    }
                    there && (all || l.len() - from < 100)
                })?;
            }
        }
        if let Ok(j) = self.get("/library/onDeck", cancel) {
            l.extend(things(&j).iter().filter(|j| j.text("type") == "episode" && long(j, "viewOffset") == 0).map(|j| seen(j, true)));
        }
        l.retain(|s| !s.title.is_empty());
        let mut had = HashSet::new();
        l.retain(|s| s.next || had.insert((s.title.clone(), s.episode.as_ref().map(|e| e.id.clone()))));
        Ok(l)
    }

    pub(super) fn plex_mark(&self, id: &str, done: bool, cancel: &Cancel) -> Result<(), Problem> {
        self.say("GET", &format!("/:/{}?key={}&identifier={LIBRARY}", if done { "scrobble" } else { "unscrobble" }, item(id)), cancel)
    }

    pub(super) fn plex_forget(&self, id: &str, cancel: &Cancel) -> Result<(), Problem> {
        let id = item(id);
        // Older servers only know the second.
        let first = self.say("PUT", &format!("/actions/removeFromContinueWatching?ratingKey={id}&key={id}"), cancel);
        self.say("GET", &format!("/:/progress?key={id}&identifier={LIBRARY}&time=0&state=stopped"), cancel).or(first)
    }

    pub(super) fn plex_place_time(&self, id: &str, cancel: &Cancel) -> Result<i64, Problem> {
        Ok(long(&self.one(id, "", cancel)?, "lastViewedAt") * 1000)
    }
    pub(super) fn plex_put_place(&self, id: &str, pos: i64, done: bool, at: i64, cancel: &Cancel) -> Result<(), Problem> {
        if done {
            return self.plex_mark(id, true, cancel);
        }
        let (id, j) = (item(id), self.one(id, "", cancel)?);
        let key = enc(&format!("/library/metadata/{id}"));
        self.say(
            "GET",
            &format!("/:/timeline?ratingKey={id}&key={key}&identifier={LIBRARY}&state=stopped&time={}&duration={}&offline=1&updated={}", pos.max(0) * 1000, long(&j, "duration"), at / 1000),
            cancel,
        )
    }

    // ---- to take along

    /// The file, and the item it is from. A server says when somebody may not take anything along.
    pub(super) fn plex_file(&self, id: &str, cancel: &Cancel) -> Result<(String, u64), Problem> {
        let (id, file) = wanted(id).0.split_once('.').unwrap_or((wanted(id).0, ""));
        let j = self.get(&format!("/library/metadata/{}", enc(id)), cancel)?;
        if inner(&j).get("allowSync").is_some_and(|a| matches!(a, Json::Bool(false)) || matches!(inner(&j).text("allowSync").as_str(), "0" | "false")) {
            return Err(Problem::new(ProblemKind::Login, "Your server does not let you take this along.", "Not allowed"));
        }
        let m = things(&j).first().and_then(|j| list(j, "Media").iter().find(|m| file.is_empty() || m.text("id") == file)).cloned().unwrap_or(Json::Null);
        match list(&m, "Part") {
            [p] if !p.text("key").is_empty() => Ok((format!("{}?download=1", p.text("key")), long(p, "size").max(0) as u64)),
            [_, _, ..] => Err(Problem::server("It is made of several files and can’t be taken along.", "Several files")),
            _ => Err(Problem::server("Your server does not have this any more.", "Error 404")),
        }
    }

    // ---- more about a title

    pub(super) fn plex_details(&self, id: &str, cancel: &Cancel) -> Result<MovieDetails, Problem> {
        let j = self.one(id, "?includeChapters=1&includeExtras=1&includeGuids=1", cancel)?;
        let image = |k: &str| list(&j, "Image").iter().find(|i| i.text("type") == k).map(|i| i.text("url")).unwrap_or_default();
        let mut roles: Vec<Role> = vec![];
        for (k, kind) in [("Role", "actor"), ("Director", "director"), ("Writer", "writer"), ("Producer", "producer")] {
            for p in list(&j, k) {
                let name = p.text("tag").trim().to_string();
                if !name.is_empty() && roles.len() < 60 && !roles.iter().any(|x| x.name == name && (x.kind == "actor") == (kind == "actor")) {
                    roles.push(Role { id: format!("{}/{k}", p.text("id")), name, part: p.text("role").trim().into(), kind: kind.into(), picture: self.art(&p.text("thumb"), 300, 300) });
                }
            }
        }
        let wide = self.art(&j.text("art"), 1920, 1080);
        let more = More {
            tagline: j.text("tagline"),
            original: Some(j.text("originalTitle")).filter(|t| *t != j.text("title")).unwrap_or_default(),
            studios: Some(j.text("studio")).filter(|s| !s.is_empty()).into_iter().collect(),
            age: j.text("contentRating"),
            countries: list(&j, "Country").iter().map(|c| c.text("tag")).filter(|c| !c.is_empty()).collect(),
            roles,
            logo: self.art(&image("clearLogo"), 800, 310),
            wides: Some(wide.clone()).filter(|w| !w.is_empty()).into_iter().collect(),
            extras: self.plex_extras(&j),
            chapters: self.plex_chapters(&j),
            from: list(&j, "Guid").iter().filter_map(|g| known(&g.text("id"), &j.text("type"))).collect(),
            marks: plex_marks(&j),
            ..More::default()
        };
        Ok(MovieDetails {
            plot: j.text("summary").trim().into(),
            cast: tags(&j, "Role", 8),
            director: tags(&j, "Director", 4),
            genre: tags(&j, "Genre", 8),
            released: j.text("originallyAvailableAt").chars().take(10).collect(),
            picture: self.poster(&j),
            wide,
            seconds: (long(&j, "duration") / 1000) as i32,
            rating: rating(&j),
            more,
            ..MovieDetails::default()
        })
    }

    fn plex_extras(&self, j: &Json) -> Vec<Extra> {
        let Some(l) = j.get("Extras") else { return vec![] };
        list(l, "Metadata")
            .iter()
            .filter(|x| !x.text("ratingKey").is_empty())
            .take(40)
            .map(|x| Extra {
                id: x.text("ratingKey"),
                name: x.text("title").trim().into(),
                kind: match x.text("subtype").as_str() {
                    "trailer" => "trailer",
                    "behindTheScenes" | "featurette" => "behind",
                    "deletedScene" | "deleted" => "deleted",
                    "interview" => "interview",
                    "scene" | "sceneOrSample" => "scene",
                    "short" => "short",
                    _ => "extra",
                }
                .into(),
                seconds: (long(x, "duration") / 1000) as i32,
                picture: self.art(&x.text("thumb"), 400, 225),
                url: String::new(),
            })
            .collect()
    }
    pub(super) fn plex_extras_of(&self, id: &str, cancel: &Cancel) -> Vec<Extra> {
        self.one(id, "?includeExtras=1", cancel).map(|j| self.plex_extras(&j)).unwrap_or_default()
    }

    pub(super) fn plex_similar(&self, id: &str, most: u32, cancel: &Cancel) -> Result<Vec<(Kind, String)>, Problem> {
        let j = self.get(&format!("/library/metadata/{}/similar?count={most}", enc(item(id))), cancel)?;
        Ok(things(&j).iter().filter_map(|x| Some((kind_of(x)?, x.text("ratingKey")))).take(most as usize).collect())
    }

    /// `id` is "<number>/Role": Plex knows somebody by what they did.
    pub(super) fn plex_person(&self, id: &str, cancel: &Cancel) -> Result<Someone, Problem> {
        let (id, what) = id.split_once('/').unwrap_or((id, "Role"));
        let (told, items) = std::thread::scope(|s| {
            let told = s.spawn(|| self.get(&format!("/library/people/{}", enc(id)), cancel).ok().and_then(|j| things(&j).first().cloned()));
            (told.join().ok().flatten().unwrap_or(Json::Null), self.in_what(id, if what == "Role" { "actor".into() } else { what.to_lowercase() }, cancel))
        });
        let items = items?;
        Ok(Someone {
            name: [told.text("title"), told.text("tag")].into_iter().find(|n| !n.is_empty()).unwrap_or_default(),
            about: told.text("summary").trim().into(),
            picture: self.art(&told.text("thumb"), 480, 720),
            items,
            ..Someone::default()
        })
    }
    fn in_what(&self, id: &str, did: String, cancel: &Cancel) -> Result<Vec<(Kind, String)>, Problem> {
        let mut l = vec![];
        for kind in [Kind::Movie, Kind::Series] {
            for (key, _) in self.sections(kind, cancel)? {
                self.leaf_pages(&format!("/library/sections/{key}/all?type={}&{did}={}&sort=year:desc", if kind == Kind::Series { 2 } else { 1 }, enc(id)), cancel, |j| {
                    l.push((j.int("year", 0), kind, j.text("ratingKey")));
                    l.len() < 200
                })?;
            }
        }
        l.sort_by_key(|x| std::cmp::Reverse(x.0));
        Ok(l.into_iter().map(|x| (x.1, x.2)).collect())
    }

    pub(super) fn plex_collections(&self, cancel: &Cancel) -> Result<Vec<Collection>, Problem> {
        let mut l = vec![];
        for kind in [Kind::Movie, Kind::Series] {
            for (key, _) in self.sections(kind, cancel)? {
                self.leaf_pages(&format!("/library/sections/{key}/collections"), cancel, |j| {
                    let id = j.text("ratingKey");
                    if !id.is_empty() {
                        l.push(Collection { name: j.text("title"), about: j.text("summary").trim().into(), picture: self.poster(j), wide: self.art(&j.text("art"), 1920, 1080), items: vec![], id });
                    }
                    l.len() < 500
                })?;
            }
        }
        // A few at a time, as a small server has little to spare.
        let (next, out) = (AtomicUsize::new(0), Mutex::new(HashMap::new()));
        std::thread::scope(|s| {
            for _ in 0..4.min(l.len()) {
                s.spawn(|| {
                    while let Some(c) = l.get(next.fetch_add(1, Ordering::Relaxed)).filter(|_| !cancel.is_cancelled()) {
                        let mut items = vec![];
                        let _ = self.leaf_pages(&format!("/library/collections/{}/children", enc(&c.id)), cancel, |x| {
                            items.extend(kind_of(x).map(|k| (format!("{}:{}", k as u8, x.text("ratingKey")), (long(x, "duration") / 1000) as i32)));
                            true
                        });
                        out.lock().unwrap_or_else(|e| e.into_inner()).insert(c.id.clone(), items);
                    }
                });
            }
        });
        let mut out = out.into_inner().unwrap_or_else(|e| e.into_inner());
        for c in &mut l {
            c.items = out.remove(&c.id).unwrap_or_default();
        }
        l.retain(|c| !c.items.is_empty());
        Ok(l)
    }
}

/// "imdb://tt0017136" as a name and a page.
fn known(id: &str, kind: &str) -> Option<(String, String)> {
    let (of, n) = id.split_once("://")?;
    if n.is_empty() || !n.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return None;
    }
    Some(match of {
        "imdb" => ("IMDb".into(), format!("https://www.imdb.com/title/{n}")),
        "tmdb" => ("TMDB".into(), format!("https://www.themoviedb.org/{}/{n}", if kind == "show" { "tv" } else { "movie" })),
        "tvdb" => ("TheTVDB".into(), format!("https://www.thetvdb.com/dereferrer/{}/{n}", if kind == "show" { "series" } else { "movie" })),
        _ => return None,
    })
}

/// The marks the server has, each with the place it is from.
fn plex_marks(j: &Json) -> Vec<crate::Mark> {
    let mut l: Vec<(String, f32, bool)> = list(j, "Rating").iter().map(|r| (r.text("image"), number(r, "value"), r.text("type") == "audience")).collect();
    if l.is_empty() {
        l = vec![(j.text("ratingImage"), number(j, "rating"), false), (j.text("audienceRatingImage"), number(j, "audienceRating"), true)];
    }
    crate::sorted_marks(l.into_iter().filter_map(|(image, value, viewers)| match image.split("://").next().unwrap_or("") {
        "imdb" => crate::Mark::told("IMDb", value, 10.0, 0),
        "themoviedb" => crate::Mark::told("TMDB", value, 10.0, 0),
        "rottentomatoes" => crate::Mark::told(if viewers { "Popcornmeter" } else { "Rotten Tomatoes" }, value * 10.0, 100.0, 0),
        _ => None,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(plays: &str, all: bool) -> MediaServer {
        MediaServer::plex(1, "s", vec!["http://x".into()], "u", "k&y", Device { all, plays: Plays::read(plays), ..Device::default() })
    }
    fn json(s: &str) -> Json {
        Json::read(s.as_bytes()).unwrap()
    }

    #[test]
    fn what_a_device_takes_as_it_is() {
        let film = |v: &str, a: &str, c: &str, more: &str| {
            json(&format!(r#"{{"videoCodec":"{v}","audioCodec":"{a}","container":"{c}","width":1920,"audioChannels":6,"Part":[{{"Stream":[{{"streamType":1{more}}}]}}]}}"#))
        };
        let web = of("video=h264;audio=aac;boxes=mp4;width=1920;channels=6", false);
        assert_eq!(web.cannot(&film("h264", "aac", "mp4", "")), None);
        assert_eq!(web.cannot(&film("h264", "aac", "mov", "")), None);
        assert!(web.cannot(&film("h264", "aac", "mkv", "")).unwrap().contains("kind of file"));
        assert!(web.cannot(&film("hevc", "aac", "mp4", "")).unwrap().contains("picture"));
        assert!(web.cannot(&film("h264", "dca", "mp4", "")).unwrap().contains("sound"));
        assert!(web.cannot(&film("h264", "aac", "mp4", r#","colorTrc":"smpte2084""#)).unwrap().contains("HDR"));
        assert!(web.cannot(&film("h264", "aac", "mp4", r#","bitDepth":10"#)).is_some());
        assert_eq!(of("", true).cannot(&film("vc1", "truehd", "avi", "")), None);
        assert_eq!(of("", false).cannot(&film("hevc", "aac", "mkv", "")), None);
        assert!(of("", false).cannot(&film("hevc", "ac3", "mkv", "")).is_some());
    }

    #[test]
    fn pictures_have_their_key_only_when_they_are_shown() {
        let m = of("", true);
        let p = m.art("/library/metadata/5/thumb/17", 480, 720);
        assert!(!p.contains("k&y") && p.starts_with("plex:s.u/"), "{p}");
        assert_eq!(plex_picture(&p).unwrap(), "http://x/photo/:/transcode?width=480&height=720&minSize=1&upscale=0&url=%2Flibrary%2Fmetadata%2F5%2Fthumb%2F17&X-Plex-Token=k%26y");
        assert_eq!(plex_picture("plex:other.u/a?1x1").unwrap(), "");
        assert_eq!(plex_picture("http://x/a.jpg"), None);
        assert_eq!(m.art("https://people.example/a.jpg", 1, 1), "https://people.example/a.jpg");
        assert_eq!(m.art("", 1, 1), "");
    }

    #[test]
    fn marks_say_where_they_are_from() {
        let l = plex_marks(&json(r#"{"rating":9.7,"ratingImage":"rottentomatoes://image.rating.ripe","audienceRating":8.3,"audienceRatingImage":"imdb://image.rating"}"#));
        let l: Vec<(&str, &str)> = l.iter().map(|m| (m.from.as_str(), m.mark.as_str())).collect();
        assert!(l.contains(&("Rotten Tomatoes", "97%")) && l.contains(&("IMDb", "8.3")), "{l:?}");
        assert!(plex_marks(&json(r#"{"rating":9.7,"ratingImage":"other://x"}"#)).is_empty());
        assert_eq!(known("tmdb://19", "movie").unwrap().1, "https://www.themoviedb.org/movie/19");
        assert!(known("imdb://../x", "movie").is_none());
    }
}
