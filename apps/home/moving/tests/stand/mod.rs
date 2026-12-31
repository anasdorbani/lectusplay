//! Servers that answer like Jellyfin 12.4 and 10.9, Emby 4.9 and Plex, with one household in them. The shapes are those of their own descriptions
//! (api.jellyfin.org, swagger.emby.media, developer.plex.tv/pms) and, for Jellyfin 12.4, of a real one. The titles are old or made up.

use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex, MutexGuard};

pub const TOKEN: &str = "stand-token-5e1f";
pub const PASSWORD: &str = "lamp-and-oil";
const TICKS: i64 = 10_000_000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Like {
    Jellyfin12,
    Jellyfin109,
    Emby,
    Plex,
}

#[derive(Clone, Default)]
pub struct Title {
    /// Counted from 1; each kind of server writes it in its own way.
    pub n: usize,
    /// "Movie", "Series", "Episode"
    pub kind: &'static str,
    pub name: String,
    pub year: i32,
    pub imdb: String,
    pub path: String,
    pub size: u64,
    pub show: usize,
    pub season: i32,
    pub number: i32,
    pub last: i32,
    pub date: String,
    pub locked: bool,
}
#[derive(Clone, Default)]
pub struct Mark {
    pub pos: i64,
    pub played: bool,
    /// Seconds since 1970, 0 for not known.
    pub when: i64,
    pub loved: bool,
    pub stars: Option<i64>,
}
#[derive(Clone, Default)]
pub struct Someone {
    pub name: String,
    pub admin: bool,
    pub policy: Value,
    pub marks: BTreeMap<usize, Mark>,
}
#[derive(Clone, Default)]
pub struct Bunch {
    pub n: usize,
    pub name: String,
    /// The number of a person; 0 for a collection.
    pub owner: usize,
    pub open: bool,
    pub items: Vec<usize>,
    pub when: i64,
    /// The number of the set at TMDB.
    pub set: &'static str,
}
#[derive(Clone, Default)]
pub struct World {
    pub titles: Vec<Title>,
    /// Their numbers are 1, 2, ... in this order.
    pub people: BTreeMap<usize, Someone>,
    pub lists: Vec<Bunch>,
    pub boxes: Vec<Bunch>,
    /// This title breaks every page it is in.
    pub broken: usize,
    pub revoked: bool,
    /// The code was typed.
    pub approved: bool,
}

pub struct Stand {
    pub at: String,
    pub like: Like,
    world: Arc<Mutex<World>>,
    /// Every question with its method.
    pub log: Arc<Mutex<Vec<String>>>,
    pub most: Arc<AtomicUsize>,
    /// Called with every question, before it is answered.
    pub hook: Arc<Mutex<Option<Hook>>>,
    over: Arc<AtomicBool>,
}
impl Drop for Stand {
    fn drop(&mut self) {
        self.over.store(true, SeqCst);
        let _ = std::net::TcpStream::connect(self.at.trim_start_matches("http://"));
    }
}

fn plain(s: &str) -> String {
    let (b, mut o, mut i) = (s.as_bytes(), vec![], 0);
    while i < b.len() {
        match (b[i], b.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok())) {
            (b'%', Some(x)) => {
                o.push(x);
                i += 3;
            }
            (x, _) => {
                o.push(x);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&o).into_owned()
}
fn iso(t: i64) -> String {
    let (days, s) = (t.div_euclid(86400) + 719_468, t.rem_euclid(86400));
    let (era, doe) = (days.div_euclid(146_097), days.rem_euclid(146_097));
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    format!("{:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.0000000Z", yoe + era * 400 + (m <= 2) as i64, s / 3600, s / 60 % 60, s % 60)
}

type Hook = Box<dyn Fn(&str) + Send>;
type Asked<'a> = (&'a str, &'a str, HashMap<String, String>, HashMap<String, String>, &'a [u8]);

impl Stand {
    /// `under` is a path it lies behind, such as "/films".
    pub fn new(like: Like, world: World, under: &'static str) -> Stand {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let me = Stand {
            at: format!("http://{}", l.local_addr().unwrap()),
            like,
            world: Arc::new(Mutex::new(world)),
            log: Arc::default(),
            most: Arc::default(),
            hook: Arc::default(),
            over: Arc::default(),
        };
        let (world, log, most, hook, over, now) = (me.world.clone(), me.log.clone(), me.most.clone(), me.hook.clone(), me.over.clone(), Arc::new(AtomicUsize::new(0)));
        std::thread::spawn(move || {
            for s in l.incoming() {
                if over.load(SeqCst) {
                    return;
                }
                let Ok(mut s) = s else { return };
                let (world, log, most, hook, now) = (world.clone(), log.clone(), most.clone(), hook.clone(), now.clone());
                std::thread::spawn(move || {
                    let (mut b, mut x) = (vec![], [0; 4096]);
                    let head = loop {
                        if let Some(i) = b.windows(4).position(|w| w == b"\r\n\r\n") {
                            break i + 4;
                        }
                        match s.read(&mut x) {
                            // Somebody who wants to speak TLS.
                            Ok(n) if n > 0 && (x[0] != 0x16 || !b.is_empty()) => b.extend(&x[..n]),
                            _ => return,
                        }
                    };
                    let q = String::from_utf8_lossy(&b[..head]).into_owned();
                    let heads: HashMap<String, String> = q.lines().skip(1).filter_map(|l| l.split_once(':')).map(|(k, v)| (k.to_lowercase(), v.trim().to_string())).collect();
                    let long: usize = heads.get("content-length").and_then(|x| x.parse().ok()).unwrap_or(0);
                    while b.len() < head + long {
                        match s.read(&mut x) {
                            Ok(n) if n > 0 => b.extend(&x[..n]),
                            _ => return,
                        }
                    }
                    let mut line = q.split(' ');
                    let (method, url) = (line.next().unwrap(), line.next().unwrap());
                    most.fetch_max(now.fetch_add(1, SeqCst) + 1, SeqCst);
                    log.lock().unwrap().push(format!("{method} {}", plain(url)));
                    if let Some(h) = &*hook.lock().unwrap() {
                        h(&plain(url));
                    }
                    let (path, query) = url.split_once('?').unwrap_or((url, ""));
                    let mut p = HashMap::new();
                    for (k, v) in query.split('&').filter(|x| !x.is_empty()).map(|x| x.split_once('=').unwrap_or((x, ""))) {
                        // The real ones refuse a question that says one thing twice.
                        assert!(p.insert(plain(k).to_lowercase(), plain(v)).is_none(), "twice {k} in {url}");
                    }
                    let path = plain(path);
                    let (code, body) = match path.strip_prefix(under) {
                        Some(path) if path.starts_with('/') => {
                            let w = &mut *world.lock().unwrap();
                            let a: Asked = (method, path, p, heads, &b[head..]);
                            if like == Like::Plex { plex(w, &a) } else { jellyfin(like, w, &a) }
                        }
                        _ => (302, vec![]),
                    };
                    now.fetch_sub(1, SeqCst);
                    let more = if code == 302 { format!("Location: {under}/web/\r\n") } else { String::new() };
                    let _ = write!(s, "HTTP/1.1 {code} X\r\n{more}Content-Length: {}\r\nConnection: close\r\n\r\n", body.len()).and_then(|_| s.write_all(&body));
                });
            }
        });
        me
    }
    pub fn world(&self) -> MutexGuard<'_, World> {
        self.world.lock().unwrap()
    }
    pub fn asked(&self, word: &str) -> usize {
        self.log.lock().unwrap().iter().filter(|q| q.contains(word)).count()
    }
}

// ---------------------------------------------------------------- Jellyfin and Emby

/// What this kind of server calls a title, a person or a list.
pub fn id(like: Like, kind: char, n: usize) -> String {
    match like {
        Like::Plex => n.to_string(),
        // Emby has plain numbers for titles and long ones for people.
        Like::Emby if kind != 'u' => n.to_string(),
        _ => format!("{:x}{n:031x}", kind as u32 % 16),
    }
}
fn back(like: Like, s: &str) -> usize {
    if like == Like::Emby && s.len() < 20 { s.parse().unwrap_or(0) } else { usize::from_str_radix(s.get(1..).unwrap_or(""), 16).unwrap_or(0) }
}
const LIST: usize = 1_000_000;

fn ok(v: Value) -> (u16, Vec<u8>) {
    (200, v.to_string().into_bytes())
}
fn no(code: u16) -> (u16, Vec<u8>) {
    (code, vec![])
}

fn someone(like: Like, n: usize, p: &Someone) -> Value {
    let mut policy = json!({"IsAdministrator": p.admin, "IsDisabled": false, "EnableAllFolders": true, "EnabledFolders": [], "BlockedTags": [], "BlockUnratedItems": [], "AccessSchedules": []});
    for (k, v) in p.policy.as_object().into_iter().flatten() {
        policy[k] = v.clone();
    }
    json!({"Name": p.name, "ServerId": "s", "Id": id(like, 'u', n), "HasPassword": true, "Policy": policy})
}

fn item(like: Like, w: &World, t: &Title, m: Option<&Mark>, fields: &str) -> Value {
    let has = |f: &str| fields.split(',').any(|x| x.eq_ignore_ascii_case(f));
    let mut o = json!({"Name": t.name, "ServerId": "s", "Id": id(like, 'i', t.n), "RunTimeTicks": 6000 * TICKS, "Type": t.kind, "IsFolder": t.kind == "Series"});
    if t.year > 0 {
        o["ProductionYear"] = json!(t.year);
    }
    if !t.date.is_empty() {
        o["PremiereDate"] = json!(format!("{}T00:00:00.0000000Z", t.date));
    }
    if has("ProviderIds") {
        o["ProviderIds"] = if t.imdb.is_empty() { json!({}) } else { json!({"Imdb": t.imdb}) };
    }
    if has("Path") {
        o["Path"] = json!(t.path);
    }
    if has("DateCreated") {
        o["DateCreated"] = json!(iso(1_600_000_000 + t.n as i64));
    }
    if has("MediaSources") {
        o["MediaSources"] = json!([{"Id": id(like, 'i', t.n), "Path": t.path, "Size": t.size}]);
    }
    if has("Settings") {
        o["LockedFields"] = if t.locked { json!(["Overview"]) } else { json!([]) };
        o["LockData"] = json!(false);
        o["Overview"] = json!("Written by hand.");
    }
    if t.kind == "Episode" {
        let show = w.titles.iter().find(|s| s.n == t.show);
        o["SeriesName"] = json!(show.map_or("", |s| &s.name));
        o["SeriesId"] = json!(id(like, 'i', t.show));
        if t.number > 0 {
            o["ParentIndexNumber"] = json!(t.season);
            o["IndexNumber"] = json!(t.number);
        }
        if t.last > 0 {
            o["IndexNumberEnd"] = json!(t.last);
        }
    }
    if let Some(m) = m {
        o["UserData"] = json!({"PlaybackPositionTicks": m.pos * TICKS, "PlayCount": m.played as u8, "IsFavorite": m.loved, "Played": m.played});
        // Emby says when only if it is asked.
        if m.when > 0 && (like != Like::Emby || has("UserDataLastPlayedDate")) {
            o["UserData"]["LastPlayedDate"] = json!(iso(m.when));
        }
        if let Some(s) = m.stars {
            o["UserData"]["Rating"] = json!(s);
            o["UserData"]["Likes"] = json!(s >= 7);
        }
    }
    o
}

/// One page, with the names of Jellyfin.
fn paged(w: &World, p: &HashMap<String, String>, l: Vec<(usize, Value)>) -> (u16, Vec<u8>) {
    let n = |k: &str, d: usize| p.get(k).and_then(|x| x.parse().ok()).unwrap_or(d);
    let (from, most, of) = (n("startindex", 0), n("limit", usize::MAX), l.len());
    let l: Vec<(usize, Value)> = l.into_iter().skip(from).take(most).collect();
    if w.broken > 0 && l.iter().any(|x| x.0 == w.broken) {
        return no(500);
    }
    ok(json!({"Items": l.into_iter().map(|x| x.1).collect::<Vec<_>>(), "TotalRecordCount": of, "StartIndex": from}))
}

fn jellyfin(like: Like, w: &mut World, (method, path, p, heads, body): &Asked) -> (u16, Vec<u8>) {
    let emby = like == Like::Emby;
    let empty = Mark::default();
    let auth = heads.get("authorization").map_or("", String::as_str);
    let token = if emby { heads.get("x-emby-token").cloned() } else { auth.strip_prefix("MediaBrowser ").and_then(|a| a.split_once("Token=\"")).map(|x| x.1.trim_end_matches('"').to_string()) };
    let login = |n: usize, w: &World| ok(json!({"User": someone(like, n, &w.people[&n]), "AccessToken": if w.people[&n].admin { TOKEN } else { "somebody-else" }, "ServerId": "s"}));
    match (*method, *path) {
        ("GET", "/System/Info/Public") => {
            let (name, version) = [("Shelf", "12.4.0"), ("Shelf", "10.9.11"), ("Attic", "4.9.1.90")][like as usize];
            let mut o = json!({"ServerName": name, "Version": version, "Id": format!("server-{like:?}")});
            if !emby {
                o["ProductName"] = json!("Jellyfin Server");
            }
            return ok(o);
        }
        ("POST", "/Users/AuthenticateByName") => {
            let b: Value = serde_json::from_slice(body).unwrap_or_default();
            assert!(auth.contains("DeviceId="));
            let n = w.people.iter().find(|x| x.1.name == b["Username"]).map(|x| *x.0);
            return match n {
                Some(n) if b["Pw"] == PASSWORD => login(n, w),
                _ => no(401),
            };
        }
        ("POST", "/QuickConnect/Initiate") if !emby => return ok(json!({"Authenticated": false, "Secret": "quiet-secret", "Code": "123456"})),
        ("GET", "/QuickConnect/Connect") if !emby => return ok(json!({"Authenticated": w.approved, "Secret": "quiet-secret", "Code": "123456"})),
        ("POST", "/Users/AuthenticateWithQuickConnect") if !emby => return if w.approved { login(1, w) } else { no(400) },
        ("GET", x) if x.ends_with("/Images/Primary") || x == "/UserImage" && like == Like::Jellyfin12 => return (200, b"\xff\xd8picture".to_vec()),
        _ => {}
    }
    if token.as_deref() != Some(TOKEN) || w.revoked {
        return no(401);
    }
    let fields = p.get("fields").cloned().unwrap_or_default();
    let parts: Vec<&str> = path.trim_start_matches('/').split('/').collect();
    let who = |s: &str| w.people.contains_key(&back(like, s)).then(|| back(like, s));
    let asker = p.get("userid").and_then(|x| who(x));
    match (*method, &parts[..]) {
        ("POST", ["Sessions", "Logout"]) => no(204),
        ("GET", ["Users"]) => ok(w.people.iter().map(|(n, x)| someone(like, *n, x)).collect()),
        ("GET", ["Users", x]) => who(x).map_or(no(404), |n| ok(someone(like, n, &w.people[&n]))),
        ("GET", ["Localization", "ParentalRatings"]) => ok(match like {
            Like::Jellyfin12 => json!([{"Name": "Unrated"}, {"Name": "G", "Value": 0}, {"Name": "PG", "Value": 10}, {"Name": "PG-13", "Value": 13}, {"Name": "R", "Value": 17}]),
            _ => json!([{"Name": "G", "Value": 1}, {"Name": "PG", "Value": 5}, {"Name": "PG-13", "Value": 7}, {"Name": "R", "Value": 9}]),
        }),
        ("GET", ["Library", "VirtualFolders"]) if emby => no(404),
        ("GET", ["Library", "VirtualFolders"]) | ("GET", ["Library", "VirtualFolders", "Query"]) => {
            let l: Vec<Value> = [("Films", "movies", 1), ("Shows", "tvshows", 2), ("Old disk", "movies", 3), ("Collections", "boxsets", 4)]
                .iter()
                .map(|(n, k, i)| json!({"Name": n, "CollectionType": k, "Locations": [format!("/there/{}", n.to_lowercase())], "ItemId": id(like, 'f', *i), "Guid": format!("00000000-0000-0000-0000-00000000000{i}")}))
                .collect();
            ok(if emby { json!({"Items": l, "TotalRecordCount": 4}) } else { json!(l) })
        }
        ("GET", ["LiveTv", "Channels"]) => {
            let l = if asker == Some(2) { vec![(0, json!({"Name": "Pitch One", "Id": id(like, 'c', 77), "Type": "TvChannel", "UserData": {"IsFavorite": true}}))] } else { vec![] };
            paged(w, p, l)
        }
        ("GET", ["Playlists", x, "Items"]) => {
            let (Some(l), Some(me)) = (w.lists.iter().find(|l| l.n + LIST == back(like, x)), asker) else { return no(404) };
            if !l.open && l.owner != me {
                return no(403);
            }
            paged(w, p, l.items.iter().filter_map(|n| w.titles.iter().find(|t| t.n == *n)).map(|t| (t.n, item(like, w, t, None, &fields))).collect())
        }
        ("GET", ["Items"]) | ("GET", ["Users", _, "Items"]) => {
            if parts.len() == 1 && emby || parts.len() == 3 && like == Like::Jellyfin12 {
                return no(404);
            }
            let Some(me) = asker else { return no(404) };
            let marks = &w.people[&me].marks;
            let kinds = p.get("includeitemtypes").cloned().unwrap_or_default();
            if kinds == "Playlist" || kinds == "BoxSet" {
                let all = if kinds == "BoxSet" { &w.boxes } else { &w.lists };
                let l = all.iter().filter(|l| l.owner == 0 || l.open || l.owner == me);
                return paged(w, p, l.map(|l| (0, json!({"Name": l.name, "Id": id(like, 'l', l.n + LIST), "Type": kinds, "CanDelete": l.owner == me || w.people[&me].admin, "DateLastMediaAdded": iso(l.when), "ImageTags": {"Primary": "t"}, "ProviderIds": {"Tmdb": l.set}}))).collect());
            }
            if let Some(x) = p.get("parentid") {
                let Some(l) = w.boxes.iter().find(|l| l.n + LIST == back(like, x)) else { return no(404) };
                return paged(w, p, l.items.iter().filter_map(|n| w.titles.iter().find(|t| t.n == *n)).map(|t| (t.n, item(like, w, t, None, &fields))).collect());
            }
            let ids: Option<Vec<usize>> = p.get("ids").map(|x| x.split(',').map(|x| back(like, x)).collect());
            let filter = p.get("filters").map_or("", String::as_str);
            let l = w.titles.iter().filter(|t| kinds.is_empty() || kinds.split(',').any(|k| k == t.kind)).filter(|t| ids.as_ref().is_none_or(|l| l.contains(&t.n))).filter_map(|t| {
                let m = marks.get(&t.n).unwrap_or(&empty);
                let fits = match filter {
                    "" => true,
                    "IsPlayed" => m.played,
                    "IsResumable" => m.pos > 0,
                    "IsFavorite" => m.loved,
                    "Likes" => m.stars.is_some_and(|s| s >= 7),
                    "Dislikes" => m.stars.is_some_and(|s| s < 7),
                    x => panic!("filter {x}"),
                };
                fits.then_some((t.n, t, m))
            });
            let l: Vec<_> = l.collect();
            // Made only for the page, as there may be 20,000.
            let n = |k: &str, d: usize| p.get(k).and_then(|x| x.parse().ok()).unwrap_or(d);
            let (from, most, of) = (n("startindex", 0), n("limit", usize::MAX), l.len());
            let l: Vec<_> = l.into_iter().skip(from).take(most).collect();
            if w.broken > 0 && l.iter().any(|x| x.0 == w.broken) {
                return no(500);
            }
            ok(json!({"Items": l.iter().map(|x| item(like, w, x.1, Some(x.2), &fields)).collect::<Vec<_>>(), "TotalRecordCount": of, "StartIndex": from}))
        }
        _ => no(404),
    }
}

// ---------------------------------------------------------------- Plex

fn metadata(w: &World, t: &Title, m: Option<&Mark>) -> Value {
    let mut o = json!({"ratingKey": t.n.to_string(), "key": format!("/library/metadata/{}", t.n), "guid": format!("plex://x/{}", t.n), "title": t.name, "addedAt": 1_600_000_000 + t.n, "duration": 6_000_000,
        "type": match t.kind { "Movie" => "movie", "Series" => "show", _ => "episode" }});
    if !t.imdb.is_empty() {
        o["Guid"] = json!([{"id": format!("imdb://{}", t.imdb)}]);
    }
    if t.year > 0 {
        o["year"] = json!(t.year);
    }
    if !t.date.is_empty() {
        o["originallyAvailableAt"] = json!(t.date);
    }
    if t.kind != "Series" {
        // Numbers come as texts at times.
        o["Media"] = json!([{"id": 1, "Part": [{"id": 1, "file": t.path, "size": t.size.to_string()}]}]);
    }
    if t.kind == "Episode" {
        o["grandparentTitle"] = json!(w.titles.iter().find(|s| s.n == t.show).map_or("", |s| &s.name));
        o["grandparentRatingKey"] = json!(t.show.to_string());
        o["parentIndex"] = json!(t.season);
        o["index"] = json!(t.number);
    }
    if t.locked {
        o["Field"] = json!([{"locked": true, "name": "summary"}]);
        o["summary"] = json!("Written by hand.");
    }
    if let Some(m) = m {
        if m.played {
            o["viewCount"] = json!(1);
        }
        if m.pos > 0 {
            o["viewOffset"] = json!(m.pos * 1000);
        }
        if m.when > 0 {
            o["lastViewedAt"] = json!(m.when);
        }
        if let Some(s) = m.stars {
            o["userRating"] = json!(s);
        }
    }
    o
}

fn plex(w: &mut World, (method, path, p, heads, _): &Asked) -> (u16, Vec<u8>) {
    let head = |k: &str| heads.get(k).map_or("", String::as_str);
    assert!(!head("x-plex-client-identifier").is_empty() || *path == "/identity" || path.starts_with("/System"));
    let token = head("x-plex-token");
    match (*method, *path) {
        ("GET", "/identity") => return ok(json!({"MediaContainer": {"size": 0, "claimed": true, "machineIdentifier": "server-plex", "version": "1.43.2.10687-563d026ea"}})),
        // plex.tv, on the same stand-in.
        ("POST", "/api/v2/pins") => {
            assert!(!head("x-plex-product").is_empty());
            return (201, json!({"id": 9001, "code": "AB2C", "authToken": null, "expiresIn": 900}).to_string().into_bytes());
        }
        ("GET", "/api/v2/pins/9001") => return ok(json!({"id": 9001, "code": "AB2C", "authToken": if w.approved { json!("account-token") } else { json!(null) }})),
        ("GET", "/api/v2/resources") => {
            assert_eq!(token, "account-token");
            return ok(
                json!([{"name": "Other", "clientIdentifier": "x", "owned": true, "accessToken": "no"}, {"name": "Den", "clientIdentifier": "server-plex", "provides": "server", "owned": true, "accessToken": TOKEN}]),
            );
        }
        _ => {}
    }
    if w.revoked || token != TOKEN && token != "guest-token" {
        return no(401);
    }
    let page = |l: Vec<Value>| {
        let n = |k: &str| head(k).parse::<usize>().ok();
        let (from, of) = (n("x-plex-container-start").unwrap_or(0), l.len());
        let l: Vec<Value> = l.into_iter().skip(from).take(n("x-plex-container-size").unwrap_or(usize::MAX)).collect();
        ok(json!({"MediaContainer": {"size": l.len(), "totalSize": of, "offset": from, "Metadata": l}}))
    };
    let owner = &w.people[&1].marks;
    let parts: Vec<&str> = path.trim_matches('/').split('/').collect();
    match (*method, &parts[..]) {
        ("GET", [""]) => ok(json!({"MediaContainer": {"friendlyName": "Den", "machineIdentifier": "server-plex", "myPlexUsername": "ada@example.org"}})),
        ("GET", ["myplex", "account"]) => {
            if token == TOKEN {
                ok(json!({"MyPlex": {}}))
            } else {
                no(403)
            }
        }
        ("GET", ["library", "sections", "all"]) => ok(json!({"MediaContainer": {"size": 3, "Directory": [
            {"key": "1", "type": "movie", "title": "Films", "Location": [{"id": 1, "path": "/there/films"}, {"id": 3, "path": "/there/old disk"}]},
            {"key": "2", "type": "show", "title": "Shows", "Location": [{"id": 2, "path": "/there/shows"}]},
            {"key": "5", "type": "artist", "title": "Music", "Location": [{"id": 5, "path": "/there/music"}]}]}})),
        ("GET", ["library", "sections", s, "all"]) => {
            let kind = match (*s, p.get("type").map_or("", String::as_str)) {
                ("1", "1") => "Movie",
                ("2", "2") => "Series",
                ("2", "4") => "Episode",
                x => panic!("{x:?}"),
            };
            page(w.titles.iter().filter(|t| t.kind == kind).map(|t| metadata(w, t, owner.get(&t.n))).collect())
        }
        ("GET", ["library", "sections", s, "collections"]) => page(if *s == "1" {
            w.boxes.iter().map(|b| json!({"ratingKey": (b.n + LIST).to_string(), "title": b.name, "type": "collection", "updatedAt": b.when, "thumb": "/thumb/1"})).collect()
        } else {
            vec![]
        }),
        ("GET", ["library", "collections", x, "items"]) | ("GET", ["playlists", x, "items"]) => {
            let all = if parts[0] == "library" { &w.boxes } else { &w.lists };
            let Some(l) = all.iter().find(|l| (l.n + LIST).to_string() == *x) else { return no(404) };
            page(l.items.iter().filter_map(|n| w.titles.iter().find(|t| t.n == *n)).map(|t| metadata(w, t, None)).collect())
        }
        ("GET", ["library", "metadata", x]) => {
            let l: Vec<Value> = x.split(',').filter_map(|n| w.titles.iter().find(|t| t.n.to_string() == n)).map(|t| metadata(w, t, owner.get(&t.n))).collect();
            if l.is_empty() {
                if x.len() > 6 { ok(json!({"MediaContainer": {"Metadata": [{"thumb": "/thumb/1"}]}})) } else { no(404) }
            } else {
                ok(json!({"MediaContainer": {"size": l.len(), "Metadata": l}}))
            }
        }
        ("GET", ["thumb", _]) => (200, b"\xff\xd8picture".to_vec()),
        // The owner's own playlists only.
        ("GET", ["playlists"]) => page(
            w.lists
                .iter()
                .filter(|l| l.owner == 1)
                .map(|b| json!({"ratingKey": (b.n + LIST).to_string(), "title": b.name, "type": "playlist", "playlistType": "video", "smart": false, "updatedAt": b.when}))
                .collect(),
        ),
        ("GET", ["status", "sessions", "history", "all"]) => {
            let mut l = vec![];
            for (n, x) in &w.people {
                for (t, m) in x.marks.iter().filter(|m| m.1.played) {
                    let t = w.titles.iter().find(|x| x.n == *t).unwrap();
                    // Seen twice, a day apart.
                    for ago in [0, 86400] {
                        l.push((m.when - ago, json!({"historyKey": format!("/status/sessions/history/{}", l.len()), "ratingKey": t.n.to_string(), "title": t.name, "type": if t.kind == "Movie" { "movie" } else { "episode" }, "viewedAt": m.when - ago, "accountID": if *n == 1 { 1 } else { 12344 + n }, "deviceID": 1})));
                    }
                }
            }
            l.sort_by_key(|x| -x.0);
            let one = p.get("accountid").cloned();
            page(l.into_iter().map(|x| x.1).filter(|h| one.as_ref().is_none_or(|a| h["accountID"].as_u64() == a.parse().ok())).collect())
        }
        ("GET", ["System", ..]) => no(404),
        _ => no(404),
    }
}
