//! `/media`: what apps ask about the library, in the words of Jellyfin 12 (docs/library.md). This finds out who asks and what about; the files beside it answer, each one subject.

mod around;
mod ask;
mod convert;
pub(super) mod guest;
mod item;
pub(super) mod later;
pub(super) mod live;
pub(super) mod loads;
mod music;
mod names;
mod near;
pub(super) mod often;
mod parts;
mod pictures;
mod places;
mod play;
mod playlists;
mod podcasts;
pub mod profile;
mod query;
mod read;
mod sessions;
pub(super) mod shared;
mod shelf;
mod shots;
mod shows;
mod small;
mod sound;
mod source;
pub(super) mod taped;
mod thanks;
pub(super) mod tickets;
pub(super) mod time;
pub(super) mod title;
mod users;
mod who;

use super::{Ask, Home, No, say, send, why};
use crate::records::{map, number, text};
pub(super) use ask::Q;
use item::Teller;
pub(super) use item::{LOOKS, round, tag_of};
use lectusplay_library::{FolderKind, Shown};
pub(super) use near::found;
use places::{Pen, Places};
pub(super) use places::{icon, sid_of as home_service};
use serde_json::{Value, json};
pub use shelf::Stock;
use shelf::named;
pub(super) use shelf::{Index, fold};
pub(super) use small::from_old;
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::io::{self, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::sync::Arc;
pub(super) use users::quick;
pub(super) use who::{May, Me, name_of};

const JSON: &str = "application/json; charset=utf-8";
/// The one whose questions these are. Apps look at it to know what they may ask.
const VERSION: &str = "12.4.0";

pub enum Reply {
    Json(Value),
    Text {
        sort: &'static str,
        text: String,
    },
    /// 204: it is done, and there is nothing to say.
    Done,
    File {
        path: PathBuf,
        sort: String,
        more: String,
        /// The mark of what a browser may have already.
        tag: Option<String>,
    },
    /// Made in memory, such as a page of a book.
    Bytes {
        sort: &'static str,
        bytes: Vec<u8>,
        more: String,
    },
    /// Made while it is fetched, so nobody knows how long it is. None when only the head was asked for.
    Flow(Option<sound::Flowing>),
}

/// The number of this Home as a server.
fn server(home: &Home) -> String {
    named("server", &home.keep.id)
}

/// The token of a question, in any of the ways that programs send it.
pub(super) fn token(a: &Ask) -> String {
    who::token(a, &Q::of(&a.query))
}

/// Nothing when it is about something else.
pub(super) fn talk(s: &mut TcpStream, home: &Home, a: &Ask, with: bool) -> Option<io::Result<()>> {
    let ticket = tickets::is_it(&a.path);
    let load = a.path.strip_prefix("/v1/downloads").filter(|r| r.is_empty() || r.starts_with('/'));
    let path = load.or(ticket.then_some(&*a.path)).or_else(|| a.path.get(..7).filter(|p| p.eq_ignore_ascii_case("/media/")).map(|_| &a.path[7..]))?;
    if load.is_none() && !ticket && path.trim_matches('/').eq_ignore_ascii_case("socket") && !a.key.is_empty() {
        let q = Q::of(&a.query);
        if Me::of(home, a, &q).is_none() {
            return Some(say(s, 401, JSON, "", &why("token"), with));
        }
        return Some(near::socket(s, home, a, &|| Me::of(home, a, &q).map(|m| m.device)));
    }
    let asked = path;
    let r = match if ticket {
        tickets::answer(home, a)
    } else if load.is_some() {
        loads::answer(home, a, path)
    } else {
        answer(home, a, path)
    } {
        Ok(Reply::Done) => say(s, 204, JSON, "", "", with),
        Ok(Reply::Text { sort, text }) => say(s, 200, sort, "Cache-Control: no-store\r\n", &text, with),
        Ok(Reply::Json(j)) => say(s, 200, JSON, "", &j.to_string(), with),
        Ok(Reply::Flow(f)) => {
            let mut time = gate(home, a, asked);
            sound::pour(s, home, f, &mut || time.as_mut().is_none_or(|t| t.goes(home)))
        }
        Ok(Reply::Bytes { sort, bytes, more }) => {
            let head = format!("HTTP/1.1 200 OK\r\nContent-Type: {sort}\r\nContent-Length: {}\r\nX-Content-Type-Options: nosniff\r\n{more}Connection: close\r\n\r\n", bytes.len());
            s.write_all(head.as_bytes()).and_then(|()| if with { s.write_all(&bytes) } else { Ok(()) })
        }
        Ok(Reply::File { path, sort, more, tag }) => {
            let tag = tag.map(|t| format!("\"{}\"", crate::keep::hash(&t)));
            if tag.as_ref().is_some_and(|t| a.had.contains(t.as_str())) {
                return Some(say(s, 304, JSON, &more, "", false));
            }
            let more = tag.map(|t| format!("{more}ETag: {t}\r\n")).unwrap_or(more);
            // A device that is let go meanwhile gets no more of it.
            let device = Me::of(home, a, &Q::of(&a.query)).map(|m| m.device).filter(|d| !d.is_empty());
            let mut time = gate(home, a, asked);
            send(s, &path, &sort, &more, &a.range, with, &mut || !home.keep.all().over && device.as_ref().is_none_or(|d| home.is_in(d)) && time.as_mut().is_none_or(|t| t.goes(home)))
        }
        Err(No::Why(code, w)) => say(s, code, JSON, "", &why(w), with),
        Err(No::Said(code, w)) => say(s, code, JSON, "", &why(&w), with),
        Err(No::Problem(w, _)) => say(s, 400, JSON, "", &why(&w), with),
        Err(No::Wait(n)) => say(s, 429, JSON, "", &map([("wait", number(n)), ("why", text("many"))]).text(), with),
    };
    Some(r)
}

/// For what runs long: it ends with the time of who plays it.
fn gate(home: &Home, a: &Ask, path: &str) -> Option<time::Gate> {
    let (q, small) = (Q::of(&a.query), path.to_ascii_lowercase());
    let me = Me::of(home, a, &q)?;
    let who = Some(me.named(home, &q).ok()?).filter(|w| !w.is_empty()).unwrap_or_else(|| home.keep.admin());
    time::Gate::of(home, &me, &who, &small.split('/').filter(|x| !x.is_empty()).collect::<Vec<_>>())
}

fn answer(home: &Home, a: &Ask, path: &str) -> Result<Reply, No> {
    let stock = home.library.get().ok_or((404, "path"))?;
    let mut q = Q::of(&a.query);
    let small = path.to_ascii_lowercase();
    let (mut p, own): (Vec<&str>, Vec<&str>) = (small.split('/').filter(|x| !x.is_empty()).collect(), path.split('/').filter(|x| !x.is_empty()).collect());
    let get = matches!(a.method.as_str(), "GET" | "HEAD");
    if (p.as_slice(), get) == (&["system", "info", "public"], true) {
        return Ok(Reply::Json(public(home, stock, a)));
    }
    if let (["system", "ping"], true) = (p.as_slice(), get || a.method == "POST") {
        return Ok(Reply::Json("LectusPlay".into()));
    }
    if let Some(r) = users::open(home, stock, a, &p, &q) {
        return r;
    }
    if let Some((new, who)) = small::from_old(&p) {
        q = q.with("userid", who);
        p = new;
    }
    // Some name the person only in the body.
    if a.method == "POST" && q.get("userid").is_none() && !a.body.is_empty() {
        let b: Value = serde_json::from_slice(&a.body).unwrap_or(Value::Null);
        if let Some(who) = Some(ask::word(&b, "UserId")).filter(|w| !w.is_empty()) {
            q = q.with("userid", who);
        }
    }
    let me = Me::of(home, a, &q);
    if let (["items", id, rest @ ..], true) = (p.as_slice(), get)
        && rest.len() > 1
        && rest[0] == "images"
    {
        return pictures::picture(home, me.as_ref(), id, rest, &q);
    }
    if let Some(r) = read::open(home, stock, &p, &own, &q).filter(|_| get) {
        return r;
    }
    act(home, stock, a, &p, &own, q, me.ok_or((401, "token"))?)
}

/// What a browser may ask over its line: lists and what is kept for somebody. Pictures, pages and files have addresses of their own.
const LINE: [&str; 17] = [
    "userviews",
    "items",
    "artists",
    "albums",
    "songs",
    "genres",
    "musicgenres",
    "persons",
    "years",
    "shows",
    "audio",
    "podcasts",
    "playlists",
    "useritems",
    "userplayeditems",
    "userfavoriteitems",
    "sessions",
];

/// The same questions over the line of a browser, for the one who watches there. Only what is told as JSON.
pub(super) fn ask(home: &Home, me: Me, who: &str, method: &str, path: &str, body: &Value, at: std::net::SocketAddr) -> Result<Value, No> {
    let stock = home.library.get().ok_or((404, "path"))?;
    let (path, query) = path.split_once('?').unwrap_or((path, ""));
    let rest = path.strip_prefix("/media/").ok_or((404, "path"))?;
    let small = rest.to_ascii_lowercase();
    let (p, own): (Vec<&str>, Vec<&str>) = (small.split('/').filter(|x| !x.is_empty()).collect(), rest.split('/').filter(|x| !x.is_empty()).collect());
    if !p.first().is_some_and(|w| LINE.contains(w)) || p.last().is_some_and(|w| ["playbackinfo", "logout", "download", "file"].contains(w)) {
        return Err(if me.all { (404, "path") } else { (403, "own") }.into());
    }
    let mut q = Q::of(query);
    if q.get("userid").is_none() && !who.is_empty() {
        q = q.with("userid", who);
    }
    let a = Ask::by_line(method, path, query, body, at);
    match act(home, stock, &a, &p, &own, q, me)? {
        Reply::Json(j) => Ok(j),
        Reply::Done => Ok(json!({})),
        _ => Err((404, "path").into()),
    }
}

fn act(home: &Home, stock: &Stock, a: &Ask, p: &[&str], own: &[&str], q: Q, me: Me) -> Result<Reply, No> {
    let get = matches!(a.method.as_str(), "GET" | "HEAD");
    let mut who = me.named(home, &q)?;
    // Whoever writes from a device of the whole home, and any app that is not LectusPlay, is the admin.
    if who.is_empty() && !me.device.is_empty() && (!get || !me.app.is_empty()) {
        who = home.keep.admin();
    }
    if time::Gate::of(home, &me, &who, p).is_some_and(|g| g.is_over()) {
        // An app made for Jellyfin knows this one word for it, and what Home says on its line.
        if !me.app.is_empty() && p.last() == Some(&"playbackinfo") {
            stock.lines.time_up(&me.device, false);
            return Ok(Reply::Json(json!({"MediaSources": [], "PlaySessionId": "", "ErrorCode": "NotAllowed"})));
        }
        return Err((403, "time").into());
    }
    let x = stock.now();
    let places = stock.places.of(home, &x, &who);
    let c = Call { home, stock, a, q: &q, x, may: May::of(home, &who), me, who, places };
    match (p, a.method.as_str()) {
        (["users"], "GET" | "HEAD") => users::people(&c, None),
        (["users", id], "GET" | "HEAD") => users::people(&c, Some(id)),
        (["quickconnect", "authorize"], "POST") => users::quick(home, &c.me.who, &json!({"code": c.q.get("code").unwrap_or(""), "who": c.q.get("userid")})).map(|()| Reply::Json(true.into())),
        (["userviews"], "GET" | "HEAD") => Ok(c.views()),
        (["artists"], "GET" | "HEAD") => music::list(&c, false),
        (["artists", "albumartists"], "GET" | "HEAD") => music::list(&c, true),
        (["musicgenres"], "GET" | "HEAD") => music::genres(&c),
        (["musicgenres" | "artists", "instantmix"], "GET" | "HEAD") => music::mix(&c, c.q.get("id").unwrap_or("")),
        (["musicgenres", _, "instantmix"], "GET" | "HEAD") => music::genre(&c, own.get(1).copied().unwrap_or("")),
        (["items" | "songs" | "albums" | "artists" | "playlists", id, "instantmix"], "GET" | "HEAD") => music::mix(&c, id),
        (["artists", _], "GET" | "HEAD") => music::by_name(&c, own.get(1).copied().unwrap_or("")),
        (["audio", id, "lyrics"], "GET" | "HEAD") => music::words(&c, id),
        (["audio", id, "fetch"], m @ ("GET" | "HEAD" | "POST")) => podcasts::fetch(&c, id, m == "POST"),
        (["audio", id, "keep"], m @ ("POST" | "DELETE")) => podcasts::keep(&c, id, m == "POST"),
        (["podcasts", "kept"], "GET" | "HEAD") => podcasts::kept(&c),
        (["audio", id, "universal"], "GET" | "HEAD") => sound::universal(&c, id),
        (["audio", id, "master.m3u8" | "main.m3u8"], "GET" | "HEAD") => sound::list(&c, id),
        (["audio", id, x], "GET" | "HEAD") if *x == "stream" || x.starts_with("stream.") => sound::stream(&c, id, x.strip_prefix("stream.").unwrap_or("")),
        ([w @ ("genres" | "studios" | "persons" | "years")], "GET" | "HEAD") => names::list(&c, w),
        ([w @ ("genres" | "musicgenres" | "studios" | "persons" | "years"), _], "GET" | "HEAD") => names::by_name(&c, w, own.get(1).copied().unwrap_or("")),
        (["items", "filters"], "GET" | "HEAD") => names::filters(&c, false),
        (["items", "filters2"], "GET" | "HEAD") => names::filters(&c, true),
        (["items", "counts"], "GET" | "HEAD") => Ok(names::counts(&c)),
        (["items", "suggestions"], "GET" | "HEAD") => names::suggestions(&c),
        (["items", id, "similar"] | ["movies" | "shows" | "albums" | "artists" | "trailers", id, "similar"], "GET" | "HEAD") => names::similar(&c, id),
        (["items", id, "ancestors"], "GET" | "HEAD") => names::above(&c, id),
        (["search", "hints"], "GET" | "HEAD") => names::hints(&c),
        (["collections"], "POST") => names::collection(&c, None),
        (["collections", id, "items"], "POST" | "DELETE") => names::collection(&c, Some(id)),
        (["playlists"], "POST") => playlists::make(&c),
        (["playlists", id], "POST") => playlists::change(&c, id),
        (["playlists", id], "GET" | "HEAD") => playlists::whole(&c, id),
        (["playlists", id, "items"], "GET" | "HEAD") => playlists::inside(&c, id),
        (["playlists", id, "items"], "POST") => playlists::add(&c, id),
        (["playlists", id, "items"], "DELETE") => playlists::take(&c, id),
        (["playlists", id, "items", which, "move", to], "POST") => playlists::put(&c, id, which, to),
        (["items", id], "DELETE") => playlists::remove(&c, id),
        (["items"], "GET" | "HEAD") => c.items(),
        (["items", "latest"], "GET" | "HEAD") => shows::latest(&c),
        (["items", id], "GET" | "HEAD") if *id != "root" => c.one(id),
        (["items", id, "localtrailers"], "GET" | "HEAD") => c.extras(id, true),
        (["items", id, "specialfeatures"], "GET" | "HEAD") => c.extras(id, false),
        (["items", id, w @ ("thememedia" | "themesongs" | "themevideos")], "GET" | "HEAD") => around::themes(&c, id, w),
        (["items", id, "intros"], "GET" | "HEAD") => around::intros(&c, id),
        (["videos", id, "subtitles"], "POST") => around::bring(&c, id),
        (["videos", id, "subtitles", n], "DELETE") => around::drop(&c, id, n),
        (["items", id, "playbackinfo"], "GET" | "HEAD" | "POST") => play::info(&c, id, &who::token(a, &q)),
        (["videos", id, "trickplay", wide, "tiles.m3u8"], "GET" | "HEAD") => later::list(&c, id, wide),
        (["videos", id, "trickplay", wide, x], "GET" | "HEAD") => later::sheet(&c, id, wide, x),
        (["library", "mediafolders"], "GET" | "HEAD") => Ok(c.views()),
        (["items", id, "download" | "file"], "GET" | "HEAD") => play::stream(&c, id),
        (["items", id, "save"], "GET" | "HEAD") => read::to_save(&c, id),
        (["items", id, "read"], "GET" | "HEAD") => read::book_of(&c, id),
        (["items", id, "read"], m @ ("POST" | "DELETE")) => read::place(&c, id, m == "POST"),
        (["items", id, "read", n], "GET" | "HEAD") => read::part(&c, id, n),
        (["shows", id, "seasons"], "GET" | "HEAD") => shows::seasons(&c, id),
        (["shows", id, "episodes"], "GET" | "HEAD") => shows::episodes(&c, own.get(1).copied().unwrap_or(id)),
        (["videos", id, x], "GET" | "HEAD") if *x == "stream" || x.starts_with("stream.") => play::stream(&c, id),
        // With where it begins, or without.
        (["videos", id, source, "subtitles", n, x] | ["videos", id, source, "subtitles", n, _, x], "GET" | "HEAD") if x.starts_with("stream.") => play::words(&c, id, source, n, &x[7..]),
        (["videos", id, "hls", key, rest @ ..], "GET" | "HEAD") => convert::pieces(&c, id, key, rest),
        (["videos", "activeencodings"], "DELETE") => c.over(),
        (["videos", id, "additionalparts"], "GET" | "HEAD") => parts::additional(&c, id),
        (["mediasegments", id], "GET" | "HEAD") => play::parts(&c, id),
        (["useritems", "resume"], "GET" | "HEAD") => shows::resume(&c),
        (["shows", "nextup"], "GET" | "HEAD") => shows::next_up(&c),
        (["useritems", id, "userdata"], "GET" | "HEAD") => c.told(id),
        (["useritems", id, "userdata"], "POST") => c.change(id),
        (["userplayeditems", id], m @ ("POST" | "DELETE")) => c.act(id, |p, i| p.mark(i, m == "POST")),
        (["userfavoriteitems", id], m @ ("POST" | "DELETE")) => c.act(id, |p, i| p.love(i, m == "POST")),
        (["sessions"], "GET" | "HEAD") => sessions::list(&c),
        (["sessions", "playing", rest @ ..], "POST") => sessions::told(&c, rest),
        (["sessions", "capabilities", ..] | ["sessions", "viewing"], "POST") => Ok(Reply::Done),
        (["sessions", "logout"], "POST") => sessions::leave(&c),
        _ => small::answer(&c, p).unwrap_or(Err((404, "path").into())),
    }
}

/// The address of a film that Home gave to itself, asked as this person: then it is looked at as if they had asked.
pub(super) fn asked_as(who: &str, url: &str) -> String {
    match url.split_once('?') {
        // The first one counts, whatever stands behind it.
        Some((path, query)) if path.contains("/media/") => format!("{path}?userId={}&{query}", ask::safe(who)),
        None if url.contains("/media/") => format!("{url}?userId={}", ask::safe(who)),
        _ => url.into(),
    }
}

/// The picture behind an address that Home itself gave out: "/Items/<id>/Images/Primary?tag=...". For the web app, which gets pictures by addresses of its own.
pub(super) fn picture_at(home: &Home, at: &str) -> Option<Shown> {
    let (path, query) = at.split_once('?').unwrap_or((at, ""));
    let small = path.to_ascii_lowercase();
    let p: Vec<&str> = small.split('/').filter(|x| !x.is_empty()).collect();
    match p.as_slice() {
        ["items", id, rest @ ..] if rest.len() > 1 && rest[0] == "images" => pictures::shown(home, None, id, rest, &Q::of(query)).ok(),
        _ => None,
    }
}

fn public(home: &Home, stock: &Stock, a: &Ask) -> Value {
    // Apps made for Jellyfin only speak to a server of this name.
    let name = if stock.others() { "Jellyfin Server" } else { "LectusPlay Home" };
    json!({"LocalAddress": format!("{}/media", a.base()), "ServerName": home.keep.name, "Version": VERSION, "ProductName": name, "OperatingSystem": "", "Id": server(home), "StartupWizardCompleted": true, "LectusPlay": env!("CARGO_PKG_VERSION")})
}

/// A device that is no longer in the household.
pub(super) fn gone(home: &Home, device: &str) {
    loads::gone(home, device);
    tickets::gone(home, device);
    shared::gone(home, device);
    super::watch::gone(home, device);
    if let Some(v) = home.library.get().and_then(|s| s.convert().ok()) {
        v.gone(device);
    }
    home.care.plays(home, device, None);
}
/// After a change of people, limits or services: whatever runs for somebody who may not any more ends.
fn again(home: &Home) {
    home.keep.left().iter().for_each(|d| gone(home, d));
    super::care::ended(home).iter().for_each(|d| gone(home, d));
    tickets::look(home);
}

/// The files that somebody may have, or nothing when that is all of them.
pub(super) fn files_for(home: &Home, who: &str) -> Option<HashSet<PathBuf>> {
    let (may, x) = (May::of(home, who), home.library.get().map(|s| s.now()));
    if may.all() {
        return None;
    }
    let Some(x) = x else { return Some(HashSet::new()) };
    let there = x.shelf.items.iter().filter(|i| may.sees(&x, i)).flat_map(|i| {
        let i = may.cut(&x, i);
        i.files.iter().flat_map(parts::each).filter_map(|f| x.shelf.path(&i, &f)).collect::<Vec<_>>()
    });
    Some(there.collect())
}

/// An item that they may see, with only those files that they may see.
fn find(x: &Index, may: &May, id: &str) -> Result<Arc<lectusplay_library::Item>, No> {
    let i = x.shelf.find(&ask::id(id)).filter(|i| may.sees(x, i)).ok_or((404, "item"))?;
    let seen = match may.cut(x, i) {
        Cow::Borrowed(_) => i.clone(),
        Cow::Owned(i) => Arc::new(i),
    };
    Ok(shots::spread(&seen).map_or(seen, Arc::new))
}

/// One question of somebody who may ask.
struct Call<'a> {
    home: &'a Home,
    stock: &'a Stock,
    a: &'a Ask,
    q: &'a Q,
    x: Arc<Index>,
    may: May,
    me: Me,
    /// Who is named, or "" for nobody.
    who: String,
    places: Arc<Places>,
}
impl Call<'_> {
    fn teller(&self, full: bool) -> Teller<'_> {
        let told = !self.who.is_empty() && self.q.yes("enableuserdata") != Some(false);
        Teller::new(self.home, &self.x, self.q.small("fields"), full, told.then_some(&*self.places), &self.may)
    }
    /// A folder that they may see.
    fn folder(&self, id: &str) -> Result<String, No> {
        query::folder_of(&self.x, &ask::id(id)).filter(|f| self.may.folder(f)).ok_or(No::Why(404, "item"))
    }
    /// An item that they may see, with only those files that they may see.
    fn find(&self, id: &str) -> Result<Arc<lectusplay_library::Item>, No> {
        find(&self.x, &self.may, id)
    }

    fn views(&self) -> Reply {
        // How much this person can see in each: an app leaves out what is empty for them.
        let mut full: HashMap<&str, usize> = HashMap::new();
        for i in self.x.shelf.items.iter().filter(|i| self.may.sees(&self.x, i)) {
            who::folders(&self.x, i).into_iter().for_each(|f| *full.entry(f).or_default() += 1);
        }
        let l = self.x.shelf.folders.iter().filter(|f| self.may.folder(&f.id)).map(|f| {
            let kind = match f.kind {
                FolderKind::Films => Some("movies"),
                FolderKind::Shows => Some("tvshows"),
                // Jellyfin says nothing for these.
                FolderKind::Mixed => None,
                FolderKind::Home | FolderKind::Photos => Some("homevideos"),
                FolderKind::Music => Some("music"),
                FolderKind::Books | FolderKind::AudioBooks | FolderKind::Podcasts => Some("books"),
            };
            let id = named("folder", &f.id);
            let mut o = json!({"Name": f.name, "ServerId": server(self.home), "Id": id, "LectusFolder": f.id, "Type": "CollectionFolder", "MediaType": "Unknown", "IsFolder": true, "LocationType": "FileSystem", "SortName": f.name.to_lowercase(), "DisplayPreferencesId": id, "PlayAccess": "Full", "CanDelete": false, "ImageTags": {}, "BackdropImageTags": [], "ImageBlurHashes": {}});
            if let Some(k) = kind {
                o["CollectionType"] = k.into();
            }
            o["LectusKind"] = json!(f.kind);
            o["LectusCount"] = full.get(f.id.as_str()).copied().unwrap_or(0).into();
            o
        });
        let l: Vec<Value> = l.collect();
        Reply::Json(json!({"TotalRecordCount": l.len(), "Items": l, "StartIndex": 0}))
    }

    fn items(&self) -> Result<Reply, No> {
        let q = self.q;
        // Playlists belong to a person and lie on no shelf.
        if q.small("includeitemtypes") == ["playlist"] {
            return Ok(playlists::list(self));
        }
        if let Some(p) = q.get("parentid").and_then(|p| playlists::inside(self, p).ok()) {
            return Ok(p);
        }
        // The top of everything is the folders.
        let bare = [
            "parentid",
            "ids",
            "includeitemtypes",
            "searchterm",
            "personids",
            "person",
            "genres",
            "genreids",
            "studios",
            "studioids",
            "filters",
            "mediatypes",
            "years",
            "artistids",
            "albumartistids",
            "contributingartistids",
            "albumids",
            "artists",
            "albums",
        ]
        .iter()
        .all(|k| q.get(k).is_none());
        if bare && !q.yes("recursive").unwrap_or(false) {
            return Ok(self.views());
        }
        Ok(query::page(&self.teller(false), q, &query::found(q, &self.x, &self.may, &self.places)?))
    }

    fn one(&self, id: &str) -> Result<Reply, No> {
        let t = self.teller(true);
        if let Ok(i) = self.find(id) {
            let mut j = t.tell(&i);
            shots::place(self, &i, &mut j);
            return Ok(Reply::Json(j));
        }
        let id = ask::id(id);
        if let Some(f) = query::folder_of(&self.x, &id) {
            let Reply::Json(mut l) = self.views() else { return Err((404, "item").into()) };
            let l = l["Items"].as_array_mut().map(std::mem::take).unwrap_or_default();
            return l.into_iter().find(|v| v["LectusFolder"] == f.as_str()).map(Reply::Json).ok_or(No::Why(404, "item"));
        }
        if let Ok(p) = playlists::about(self, &id) {
            return Ok(p);
        }
        // Somebody is only there for who may see something with them.
        let seen = self.x.people().get(&id).is_some_and(|p| p.items.iter().any(|n| self.may.sees(&self.x, self.x.at(*n))));
        t.person(&id).filter(|_| seen).map(Reply::Json).ok_or(No::Why(404, "item"))
    }

    /// Writes something for the person that is named; for a device of the whole home it is the admin.
    fn pen(&self) -> Pen<'_> {
        Pen { home: self.home, x: &self.x, places: &self.places, who: &self.who }
    }
    fn told(&self, id: &str) -> Result<Reply, No> {
        let i = self.find(id)?;
        // What was just written is in it.
        Ok(Reply::Json(self.stock.places.of(self.home, &self.x, &self.who).tell(&self.x, &i)))
    }
    fn act(&self, id: &str, what: impl FnOnce(&Pen, &lectusplay_library::Item) -> Result<(), No>) -> Result<Reply, No> {
        what(&self.pen(), &*self.find(id)?)?;
        self.told(id)
    }
    /// A part of what is said about an item by one person; what is not named stays.
    fn change(&self, id: &str) -> Result<Reply, No> {
        let b = self.body()?;
        self.act(id, |p, i| {
            if let Some(on) = ask::yes(&b, "IsFavorite") {
                p.love(i, on)?;
            }
            match (ask::yes(&b, "Played"), ask::int(&b, "PlaybackPositionTicks")) {
                (Some(true), _) => p.mark(i, true),
                (_, Some(at)) if at > 0 => p.at(i, "", at),
                // Forgotten, but not that it was seen.
                (None, Some(_)) if self.places.done(&self.x, i) => Ok(()),
                (Some(false), _) | (None, Some(_)) => p.mark(i, false),
                _ => Ok(()),
            }
        })
    }
    fn body(&self) -> Result<Value, No> {
        if self.a.body.is_empty() { Ok(Value::Null) } else { serde_json::from_slice(&self.a.body).map_err(|_| No::Why(400, "bad")) }
    }

    /// A player says that it needs no more pieces.
    fn over(&self) -> Result<Reply, No> {
        if let Ok(v) = self.stock.convert() {
            v.stop(&self.me.device, self.q.get("playsessionid").unwrap_or(""));
        }
        Ok(Reply::Done)
    }

    fn extras(&self, id: &str, trailers: bool) -> Result<Reply, No> {
        let (i, t) = (self.find(id)?, self.teller(false));
        let l = self.x.shelf.within(&i.id).filter(|e| self.may.sees(&self.x, e) && e.sort == lectusplay_library::know::Sort::Extra && e.extra != "theme" && (e.extra == "trailer") == trailers);
        Ok(Reply::Json(l.map(|e| t.tell(e)).collect()))
    }
}

#[cfg(test)]
pub(super) mod tests;

#[cfg(test)]
mod convert_tests;
#[cfg(test)]
mod later_tests;
#[cfg(test)]
mod loads_tests;
#[cfg(test)]
mod music_tests;
#[cfg(test)]
mod places_tests;
#[cfg(test)]
mod podcasts_tests;
#[cfg(test)]
mod read_tests;
#[cfg(test)]
mod rights_tests;
#[cfg(test)]
mod tickets_tests;
