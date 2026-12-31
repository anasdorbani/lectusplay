//! Finding out what somebody typed, and signing in. Names, passwords and tokens only go into requests, never into a file, a log or the words of a problem.
//!
//! The PIN of Plex is their "Traditional Token Authentication", as described at developer.plex.tv/pms on 31 December 2026: `POST https://plex.tv/api/v2/pins` with `X-Plex-Product` and
//! `X-Plex-Client-Identifier` (no key is needed, any app may), the short code is typed at plex.tv/link, `GET .../pins/<id>` then has the `authToken`, and `/api/v2/resources` the token of the server.
//! They recommend signed tokens that end after 7 days (JWT, Ed25519) for new apps. This one is needed once, for minutes, and is kept nowhere, so the plain way is enough; should they end it, the owner's token still works.

use crate::ask::*;
use crate::jellyfin::{Jellyfin, login};
use crate::plex::Plex;
use crate::server::Server;
use crate::theirs::Kind;
use lectusplay_core::{Cancel, Problem, ProblemKind, fetch, fetch_all, joined, place_of};
use serde::Serialize;
use serde_json::{Value, json};
use std::sync::{Mutex, mpsc};
use std::time::Duration;

/// This program, as the other server lists it among its devices.
#[derive(Clone, Debug)]
pub struct App {
    /// Made once, the same for ever.
    pub id: String,
    /// What people read there: "LectusPlay Home".
    pub name: String,
    pub version: String,
    /// Tests: what stands in for plex.tv. "" for the real one.
    pub plex: String,
}

/// A server that answered.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Found {
    pub kind: Kind,
    pub address: String,
    pub id: String,
    /// Plex only says it after signing in: then it is the host.
    pub name: String,
    pub version: String,
    /// Whether a code can be used instead of a password (Quick Connect of Jellyfin, the PIN of Plex).
    pub code: bool,
}

/// How the admin shows who they are. Has no `Debug` on purpose.
pub enum SignIn {
    Password {
        name: String,
        password: String,
    },
    /// A key of Jellyfin or Emby, or the X-Plex-Token of the owner.
    Key(String),
}

/// A code to type elsewhere.
#[derive(Clone, Serialize)]
pub struct Code {
    pub code: String,
    /// Where to type it; for Jellyfin it is in the profile of any app that is signed in, so there is no address.
    pub page: String,
    #[serde(skip)]
    pub(crate) secret: String,
}

fn server(words: impl Into<String>, brief: &str) -> Problem {
    problem(ProblemKind::Server, words, brief)
}

// ---------------------------------------------------------------- what is there

enum Not {
    Stopped,
    /// Nobody, or not in time.
    Silent(Problem),
    Other,
    Lectus,
    /// Its database is not ready yet.
    Starting,
}

const ENDS: [&str; 5] = ["/index.html", "/web", "/emby", "/identity", "/media"];

/// "nas:8096", "https://films.example/jellyfin/web/#/home": the addresses this can mean, the likely ones first.
fn meant(typed: &str) -> Vec<String> {
    let t = typed.trim().split(['?', '#']).next().unwrap_or("");
    let (scheme, rest) = match t.split_once("://") {
        Some((s, r)) => (Some(s.to_lowercase()).filter(|s| s == "http" || s == "https"), r),
        None => (None, t),
    };
    let rest = rest.trim_start_matches('/');
    let (host, path) = rest.find('/').map_or((rest, ""), |i| rest.split_at(i));
    // A login in the address is not for us.
    let host = host.rsplit('@').next().unwrap_or("");
    if host.is_empty() || host.contains(char::is_whitespace) {
        return vec![];
    }
    let mut path = path.trim_end_matches('/');
    for e in ENDS {
        path = path.strip_suffix(e).unwrap_or(path).trim_end_matches('/');
    }
    // An IPv6 address has colons of its own.
    let bare = host.parse::<std::net::Ipv6Addr>().is_ok();
    let host = if bare { format!("[{host}]") } else { host.to_string() };
    let port = host.rsplit(']').next().unwrap_or("").contains(':');
    let mut l = vec![];
    if let Some(s) = &scheme {
        l.push(format!("{s}://{host}{path}"));
    }
    if port {
        l.extend([format!("http://{host}{path}"), format!("https://{host}{path}")]);
    } else {
        l.extend([format!("http://{host}:8096{path}"), format!("http://{host}:32400{path}"), format!("https://{host}{path}"), format!("http://{host}{path}")]);
    }
    if scheme.as_deref() == Some("https") {
        // Whoever typed it wants it safe.
        l.retain(|a| a.starts_with("https"));
    }
    let mut o: Vec<String> = vec![];
    l.into_iter().filter(|a| place_of(a).is_some()).for_each(|a| {
        if !o.contains(&a) {
            o.push(a)
        }
    });
    o
}

/// Asks one place, and goes where it sends us.
fn ask(base: &str, path: &str, agent: &str, cancel: &Cancel) -> Result<(String, u16, Vec<u8>), Not> {
    let mut base = base.to_string();
    for _ in 0..4 {
        let url = format!("{base}{path}");
        let r = fetch_all(&url, agent, "GET", &[("Accept", "application/json")], "", 8, 1 << 20, cancel);
        let (code, heads, body) = r.map_err(|p| if p.kind == ProblemKind::Cancelled { Not::Stopped } else { Not::Silent(p) })?;
        let to = heads.iter().find(|h| h.0 == "location").map(|h| h.1.as_str()).filter(|_| (300..400).contains(&code));
        match to.and_then(|t| joined(&url, t)) {
            // To the safe address, or to where it really is; but not to a page for signing in.
            Some(t) => match t.split(['?', '#']).next().unwrap_or("").strip_suffix(path) {
                Some(b) => base = b.trim_end_matches('/').into(),
                None => return Err(Not::Other),
            },
            None => return Ok((base, code, body)),
        }
    }
    Err(Not::Other)
}

fn one(base: &str, agent: &str, cancel: &Cancel) -> Result<Found, Not> {
    let (at, code, b) = ask(base, "/System/Info/Public", agent, cancel)?;
    if let Ok(v) = serde_json::from_slice::<Value>(&b)
        && code < 300
    {
        // While Jellyfin starts it writes the names small.
        let get = |k: &str| [text(&v, k), text(&v, &format!("{}{}", k[..1].to_lowercase(), &k[1..]))].into_iter().find(|x| !x.is_empty()).unwrap_or("").to_string();
        if !get("LectusPlay").is_empty() {
            return Err(Not::Lectus);
        }
        if !get("Id").is_empty() && !get("Version").is_empty() {
            let kind = if get("ProductName").contains("Jellyfin") { Kind::Jellyfin } else { Kind::Emby };
            let name = Some(get("ServerName")).filter(|n| !n.is_empty()).unwrap_or_else(|| host(&at));
            return Ok(Found { kind, id: get("Id"), name, version: get("Version"), code: kind == Kind::Jellyfin, address: at });
        }
    }
    if code == 503 {
        return Err(Not::Starting);
    }
    let (at, _, b) = ask(base, "/identity", agent, cancel)?;
    let v: Value = serde_json::from_slice(&b).map_err(|_| Not::Other)?;
    let m = v.get("MediaContainer").unwrap_or(&Value::Null);
    let id = text(m, "machineIdentifier");
    if id.is_empty() {
        return Err(Not::Other);
    }
    Ok(Found { kind: Kind::Plex, id: id.into(), name: host(&at), version: text(m, "version").into(), code: true, address: at })
}

fn host(a: &str) -> String {
    place_of(a).map_or_else(String::new, |p| p.0)
}

pub(crate) fn agent(app: &App) -> String {
    format!("LectusPlay/{}", app.version)
}

/// Finds out by itself what somebody typed. All that it can mean are asked at the same time.
pub(crate) fn look(typed: &str, app: &App, cancel: &Cancel) -> Result<Found, Problem> {
    let l = meant(typed);
    let shown = l.first().map(|a| host(a)).unwrap_or_default();
    if l.is_empty() {
        return Err(server("Type the address of the server, such as nas:8096 or 192.168.1.5.", "No address"));
    }
    let (to, from) = mpsc::channel();
    for (i, a) in l.iter().cloned().enumerate() {
        let (to, agent, cancel) = (to.clone(), agent(app), cancel.clone());
        std::thread::spawn(move || drop(to.send((i, one(&a, &agent, &cancel)))));
    }
    drop(to);
    let (mut best, mut why): (Option<(usize, Found)>, Option<Not>) = (None, None);
    loop {
        // Once somebody answered, the others have a moment more: two servers on one computer are not a matter of luck.
        let r = if best.is_some() { from.recv_timeout(Duration::from_millis(700)).ok() } else { from.recv().ok() };
        match r {
            Some((i, Ok(f))) => {
                if best.as_ref().is_none_or(|b| i < b.0) {
                    best = Some((i, f));
                }
            }
            Some((_, Err(n))) => {
                // Somebody who answers says more than nobody.
                let much = |n: &Not| match n {
                    Not::Stopped => 4,
                    Not::Lectus => 3,
                    Not::Starting => 2,
                    Not::Other => 1,
                    Not::Silent(p) => -((p.brief == "No answer") as i8),
                };
                if why.as_ref().is_none_or(|w| much(&n) > much(w)) {
                    why = Some(n);
                }
            }
            None => break,
        }
    }
    if let Some((_, f)) = best {
        return Ok(f);
    }
    Err(match why {
        Some(Not::Stopped) => stopped(),
        Some(Not::Lectus) => server("That is LectusPlay Home itself. Type the address of the old server.", "LectusPlay"),
        Some(Not::Starting) => server(format!("{shown} is still starting. Try again in a minute."), "Starting"),
        Some(Not::Other) => server(format!("{shown} answered, but it is not Jellyfin, Emby or Plex."), "Something else"),
        Some(Not::Silent(p)) if p.brief == "Not safe" => server(format!("{shown} could not prove that it is who it says. At home, try its address with http:// in front."), "Not safe"),
        _ => server(format!("No answer from {shown}. Is the server on, and is the address right?"), "No answer"),
    })
}

// ---------------------------------------------------------------- signing in

/// Who asks. Jellyfin 12 only knows this header, with its values written as in an address.
fn line(f: &Found, app: &App, token: &str, cancel: &Cancel) -> Line {
    let mut headers = vec![];
    // A line break in a pasted token would begin another header.
    let token: String = token.chars().filter(|c| c.is_ascii_graphic()).collect();
    if f.kind == Kind::Plex {
        headers.extend(plex_heads(app, &token));
    } else {
        let mut h = format!(
            "{} Client=\"LectusPlay\", Device=\"{}\", DeviceId=\"{}\", Version=\"{}\"",
            if f.kind == Kind::Emby { "Emby" } else { "MediaBrowser" },
            enc(&app.name),
            enc(&app.id),
            enc(&app.version)
        );
        if !token.is_empty() {
            h += &format!(", Token=\"{}\"", enc(&token));
            if f.kind == Kind::Emby {
                headers.push(("X-Emby-Token".into(), token));
            }
        }
        headers.push(("Authorization".into(), h));
    }
    Line { base: f.address.clone(), agent: agent(app), headers, cancel: Mutex::new(cancel.clone()) }
}
fn plex_heads(app: &App, token: &str) -> Vec<(String, String)> {
    let mut l = vec![
        ("X-Plex-Client-Identifier".into(), enc(&app.id)),
        ("X-Plex-Product".into(), app.name.chars().filter(|c| (' '..='~').contains(c)).collect()),
        ("X-Plex-Version".into(), enc(&app.version)),
    ];
    if !token.is_empty() {
        l.push(("X-Plex-Token".into(), token.into()));
    }
    l
}

fn refused(w: &str) -> Problem {
    problem(ProblemKind::Login, w, "Login refused")
}

pub(crate) fn sign_in(f: &Found, app: &App, how: &SignIn, cancel: &Cancel) -> Result<Box<dyn Server>, Problem> {
    match (how, f.kind) {
        (SignIn::Password { .. }, Kind::Plex) => Err(refused("Plex takes a code or the token of its owner, no password.")),
        (SignIn::Key(k), _) if k.trim().is_empty() => Err(refused("The key is empty.")),
        (SignIn::Key(k), Kind::Plex) => plex(f, app, k, cancel),
        (SignIn::Key(k), _) => with_key(f, app, k, cancel),
        (SignIn::Password { name, password }, _) => {
            let l = line(f, app, "", cancel);
            let (code, b) = l.say("POST", "/Users/AuthenticateByName", &[], &login(name, password)).map_err(|n| n.words(f.kind.name()))?;
            match code {
                200 => passed(f, app, &b, cancel),
                400 | 401 => Err(refused(&format!("{} does not know this name with this password. Check capital letters.", f.kind.name()))),
                403 => Err(refused(&format!("{} does not let this person in from here, or not at this hour.", f.kind.name()))),
                c => Err(No::Refused(c).words(f.kind.name())),
            }
        }
    }
}

/// The answer to a login. Only an admin can read the things of others.
fn passed(f: &Found, app: &App, b: &[u8], cancel: &Cancel) -> Result<Box<dyn Server>, Problem> {
    let v: Value = serde_json::from_slice(b).map_err(|_| No::Strange.words(f.kind.name()))?;
    let u = v.get("User").unwrap_or(&Value::Null);
    let (id, token) = (word(u, "Id"), text(&v, "AccessToken"));
    if id.is_empty() || token.is_empty() {
        return Err(No::Strange.words(f.kind.name()));
    }
    let s = Jellyfin::new(line(f, app, token, cancel), f.kind == Kind::Emby, id, true);
    if !u.get("Policy").is_some_and(|p| yes(p, "IsAdministrator")) {
        s.leave();
        return Err(refused(&format!("{} is not an admin of {}. Only an admin can bring the things of everybody.", text(u, "Name"), f.name)));
    }
    Ok(Box::new(s))
}

fn with_key(f: &Found, app: &App, key: &str, cancel: &Cancel) -> Result<Box<dyn Server>, Problem> {
    let mut s = Jellyfin::new(line(f, app, key, cancel), f.kind == Kind::Emby, String::new(), false);
    let l = s.people(false).map_err(|n| if n == No::Login { refused(&format!("{} does not take this key.", f.kind.name())) } else { n.words(f.kind.name()) })?;
    let Some(a) = l.iter().find(|p| p.admin && !p.off).or(l.iter().find(|p| p.admin)) else { return Err(refused("This key does not show who the admin is, so it is not one of an admin.")) };
    s.admin = a.id.clone();
    Ok(Box::new(s))
}

fn plex(f: &Found, app: &App, token: &str, cancel: &Cancel) -> Result<Box<dyn Server>, Problem> {
    let l = line(f, app, token.trim(), cancel);
    let v = l.get("/", &[]).map_err(|n| if n == No::Login { refused("Plex does not take this token.") } else { n.words("Plex") })?;
    let m = v.get("MediaContainer").unwrap_or(&Value::Null);
    // Older versions do not have it, or not for this question.
    if matches!(l.get("/myplex/account", &[]), Err(No::Login)) {
        return Err(refused("This token is not the one of the server's owner. Only the owner can bring the things of others."));
    }
    let name = [text(m, "myPlexUsername"), "Owner"].into_iter().find(|x| !x.is_empty()).unwrap_or("");
    // The name may be an address for mail, which nobody else needs to see.
    Ok(Box::new(Plex::new(l, name.split('@').next().unwrap_or("").into(), text(m, "friendlyName").into())))
}

// ---------------------------------------------------------------- with a code

fn small(app: &App, method: &str, url: &str, heads: &[(String, String)], cancel: &Cancel) -> Result<(u16, Value), Problem> {
    let mut h: Vec<(&str, &str)> = heads.iter().map(|x| (x.0.as_str(), x.1.as_str())).collect();
    h.push(("Accept", "application/json"));
    let (code, b) = fetch(url, &agent(app), method, &h, "", 20, 8 << 20, cancel)
        .map_err(|p| if p.kind == ProblemKind::Cancelled { p } else { server("plex.tv does not answer. Is this computer on the internet?", "No answer") })?;
    Ok((code, serde_json::from_slice(&b).unwrap_or(Value::Null)))
}

pub(crate) fn code(f: &Found, app: &App, cancel: &Cancel) -> Result<Code, Problem> {
    match f.kind {
        Kind::Emby => Err(server("Emby has no codes. Use the password.", "No codes")),
        Kind::Jellyfin => {
            let off = || server("Quick Connect is switched off on this server. Use the password.", "Switched off");
            let (code, b) = line(f, app, "", cancel).say("POST", "/QuickConnect/Initiate", &[], "").map_err(|n| n.words("Jellyfin"))?;
            match code {
                200 => {
                    let v: Value = serde_json::from_slice(&b).unwrap_or(Value::Null);
                    Some(Code { code: text(&v, "Code").into(), page: String::new(), secret: text(&v, "Secret").into() })
                        .filter(|c| !c.code.is_empty() && !c.secret.is_empty())
                        .ok_or_else(|| No::Strange.words("Jellyfin"))
                }
                401 | 403 | 404 => Err(off()),
                c => Err(No::Refused(c).words("Jellyfin")),
            }
        }
        Kind::Plex => {
            let base = if app.plex.is_empty() { "https://plex.tv" } else { &app.plex };
            let (code, v) = small(app, "POST", &format!("{base}/api/v2/pins"), &plex_heads(app, ""), cancel)?;
            let (id, pin) = (word(&v, "id"), text(&v, "code"));
            if code >= 300 || id.is_empty() || pin.is_empty() {
                return Err(server("plex.tv gave no code. Use the token of the owner.", "No code"));
            }
            Ok(Code { code: pin.into(), page: format!("https://plex.tv/link/?pin={}", enc(pin)), secret: id })
        }
    }
}

/// None as long as nobody typed the code.
pub(crate) fn coded(f: &Found, app: &App, c: &Code, cancel: &Cancel) -> Result<Option<Box<dyn Server>>, Problem> {
    let old = || server("The code is too old. Ask for a new one.", "Too old");
    if f.kind != Kind::Plex {
        let l = line(f, app, "", cancel);
        let (code, b) = l.say("GET", &format!("/QuickConnect/Connect?secret={}", enc(&c.secret)), &[], "").map_err(|n| n.words("Jellyfin"))?;
        if code >= 400 {
            return Err(old());
        }
        if !serde_json::from_slice::<Value>(&b).is_ok_and(|v| yes(&v, "Authenticated")) {
            return Ok(None);
        }
        let (code, b) = l.say("POST", "/Users/AuthenticateWithQuickConnect", &[], &json!({"Secret": c.secret}).to_string()).map_err(|n| n.words("Jellyfin"))?;
        return if code == 200 { passed(f, app, &b, cancel).map(Some) } else { Err(old()) };
    }
    let (at, clients) = if app.plex.is_empty() { ("https://plex.tv", "https://clients.plex.tv") } else { (app.plex.as_str(), app.plex.as_str()) };
    let (code, v) = small(app, "GET", &format!("{at}/api/v2/pins/{}", enc(&c.secret)), &plex_heads(app, ""), cancel)?;
    if code >= 400 {
        return Err(old());
    }
    let token = text(&v, "authToken");
    if token.is_empty() {
        return Ok(None);
    }
    // The token of the account is not the one of the server.
    let (_, v) = small(app, "GET", &format!("{clients}/api/v2/resources?includeHttps=1"), &plex_heads(app, token), cancel)?;
    let own = v.as_array().into_iter().flatten().find(|r| text(r, "clientIdentifier") == f.id);
    match own {
        Some(r) if yes(r, "owned") => plex(f, app, text(r, "accessToken"), cancel).map(Some),
        _ => Err(refused("This account does not own that Plex server. Sign in as its owner.")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_people_type() {
        assert_eq!(meant("nas:8096"), ["http://nas:8096", "https://nas:8096"]);
        assert_eq!(meant(" nas "), ["http://nas:8096", "http://nas:32400", "https://nas", "http://nas"]);
        assert_eq!(meant("https://films.example/jellyfin/web/#/home.html"), ["https://films.example/jellyfin"]);
        assert_eq!(meant("https://films.example/jellyfin/web/index.html?x=1"), ["https://films.example/jellyfin"]);
        assert_eq!(meant("http://nas:32400/web/index.html#!/"), ["http://nas:32400", "https://nas:32400"]);
        assert_eq!(meant("192.168.1.5/emby/"), ["http://192.168.1.5:8096", "http://192.168.1.5:32400", "https://192.168.1.5", "http://192.168.1.5"]);
        assert_eq!(meant("fd00::5")[0], "http://[fd00::5]:8096");
        assert_eq!(meant("http://sam:secret@nas:8096"), ["http://nas:8096", "https://nas:8096"]);
        for x in ["", "  ", "http://", "my server", "::::", "nas:99999"] {
            assert!(meant(x).is_empty(), "{x}: {:?}", meant(x));
        }
    }
}
