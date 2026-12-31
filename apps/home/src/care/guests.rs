//! Links for guests: one title in any browser, for some days, without an account. Whoever has the link is a person of its own kind,
//! "g" and 16 hex: it sees what the one who made the link may see, and of that only this title and what is in it (media/who.rs).
//! It plays with tickets, as every other screen does (media/tickets.rs). Only the hash of a link is kept.

use super::copies::write_whole;
use super::watched::Play;
use super::{Care, diary, held, no, sorry};
use crate::keep::{hash, hex, now, random};
use crate::records::Json;
use crate::web::media::tickets;
use crate::web::media::{Me, guest as sees, name_of};
use crate::web::watch::limit;
use crate::web::{Home, No, rooms};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// What the number of such a person begins with; those of the home are digits.
pub const MARK: char = 'g';
/// So is a token of a guest known.
const TOKEN: &str = "guest-";
const DAY: i64 = 86_400_000;
const MOST: usize = 100;
/// Browsers that opened one link.
const DOORS: usize = 50;
/// Whoever says nothing for so long gives its place to somebody else. A browser in the background speaks once a minute.
const GONE: Duration = Duration::from_secs(150);
const WAIT: Duration = Duration::from_secs(25);

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Guest {
    /// The person.
    id: String,
    item: String,
    name: String,
    /// Who made it.
    by: String,
    hash: String,
    made: i64,
    until: i64,
    /// So many watch at the same time.
    most: usize,
    /// When it was opened first, and how often somebody watched.
    opened: i64,
    seen: u32,
}
/// A browser that opened a link.
struct Door {
    who: String,
    device: String,
    name: String,
    used: Instant,
}
struct Seat {
    who: String,
    /// "" while it is made.
    ticket: String,
    item: String,
    said: Instant,
    from: i64,
    counted: bool,
}
#[derive(Default)]
struct All {
    list: Vec<Guest>,
    /// By the hash of the token.
    doors: HashMap<String, Door>,
    /// By device.
    seats: HashMap<String, Seat>,
}
impl All {
    fn alive(&self, who: &str) -> Option<&Guest> {
        self.list.iter().find(|g| g.id == who && g.until > now())
    }
}
pub struct Guests {
    file: PathBuf,
    all: Mutex<All>,
}

/// A guest who just asks something.
#[derive(Clone)]
pub struct Held {
    pub device: String,
    pub who: String,
}

/// What a guest may ask: about its title, and to watch it together with those who asked. It begins no room and asks nobody.
pub fn may(method: &str, path: &str) -> bool {
    let get = matches!(method, "GET" | "HEAD");
    match path.split('/').filter(|x| !x.is_empty()).collect::<Vec<_>>().as_slice() {
        ["v1", "guest", ..] => true,
        ["v1", "hello" | "openapi" | "together"] | ["v1", "together", "now"] => get,
        ["v1", "together", _, what] => method == "POST" && matches!(*what, "in" | "no" | "out" | "am" | "pause" | "go" | "to" | "title"),
        _ => false,
    }
}

impl Guests {
    pub fn open(data: &Path) -> Guests {
        let file = data.join("care/guests.json");
        let list = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Guests { file, all: Mutex::new(All { list, ..All::default() }) }
    }
    fn save(&self, l: &[Guest]) -> Result<(), No> {
        let write = || write_whole(&self.file, &serde_json::to_vec_pretty(l)?);
        write().map_err(|e: std::io::Error| sorry("disk", format!("It could not be written: {e}")))
    }
    /// Who made the link of this person, and the title, as long as it lasts.
    pub fn of(&self, who: &str) -> Option<(String, String)> {
        held(&self.all).alive(who).map(|g| (g.by.clone(), g.item.clone()))
    }
    pub fn with(&self, token: &str) -> Option<Held> {
        let h = token.starts_with(TOKEN).then(|| hash(token))?;
        let mut a = held(&self.all);
        let who = a.doors.get(&h)?.who.clone();
        a.alive(&who)?;
        let d = a.doors.get_mut(&h)?;
        d.used = Instant::now();
        Some(Held { device: d.device.clone(), who })
    }
    /// Their browsers, as devices and persons.
    pub fn devices(&self) -> Vec<(String, String)> {
        let a = held(&self.all);
        a.doors.values().filter(|d| a.alive(&d.who).is_some()).map(|d| (d.device.clone(), d.who.clone())).collect()
    }
    /// What a guest called itself in this browser.
    pub fn name(&self, device: &str) -> Option<String> {
        let a = held(&self.all);
        a.doors.values().find(|d| d.device == device && a.alive(&d.who).is_some()).map(|d| d.name.clone())
    }
    pub fn people(&self) -> Vec<String> {
        held(&self.all).list.iter().map(|g| g.id.clone()).collect()
    }
}

/// Lets go of links that are over, or whose maker is not here any more.
pub fn tidy(home: &Home) {
    let g = &home.care.guests;
    let makers: Vec<String> = held(&g.all).list.iter().map(|x| x.by.clone()).collect();
    let gone: Vec<String> = makers.into_iter().filter(|w| !home.keep.is_here(w)).collect();
    let mut a = held(&g.all);
    let had = a.list.len();
    a.list.retain(|x| x.until > now() && !gone.contains(&x.by));
    if a.list.len() == had {
        return;
    }
    let _ = g.save(&a.list);
    drop(a);
    sweep(home);
}
/// Everything of a link that is no more ends in the middle.
fn sweep(home: &Home) {
    let mut a = held(&home.care.guests.all);
    let here: Vec<String> = a.list.iter().map(|g| g.id.clone()).collect();
    a.doors.retain(|_, d| here.contains(&d.who));
    let left: Vec<String> = a.seats.extract_if(|_, s| !here.contains(&s.who)).map(|x| x.0).collect();
    drop(a);
    tickets::look(home);
    left.iter().for_each(|d| home.care.plays(home, d, None));
}

/// Where a browser finds Home: by the address of one's own when there is one, since most guests are somewhere else.
fn address(home: &Home, base: &str) -> (String, bool) {
    let l = home.away.told().0;
    let own = if let Json::List(l) = &l { l.iter().find(|a| a.str("kind") == "own").map(|a| a.str("at").to_string()) } else { None };
    let outside = own.is_some();
    (own.unwrap_or_else(|| base.into()), outside)
}

pub fn is_it(path: &str) -> bool {
    path.strip_prefix("/v1/guests").is_some_and(|r| r.is_empty() || r.starts_with('/'))
}
/// `/v1/guests`, for people of the home: everybody without limits makes links, sees their own and takes them back; an admin those of all. `base` is how Home was reached.
pub(in crate::web) fn answer(home: &Home, who: &str, base: &str, method: &str, path: &str, b: &Value) -> Result<Value, No> {
    let g = &home.care.guests;
    if !limit(&home.keep, who).0.is_empty() {
        return Err(no(403, "limit"));
    }
    let admin = home.keep.is_admin(who);
    let path = path.split('?').next().unwrap_or("");
    match (method, path.split('/').filter(|x| !x.is_empty()).skip(2).collect::<Vec<_>>().as_slice()) {
        ("GET" | "HEAD", []) => {
            let (mine, busy): (Vec<Guest>, HashMap<String, usize>) = {
                let a = held(&g.all);
                let mut busy = HashMap::new();
                a.seats.values().filter(|s| s.said.elapsed() < GONE).for_each(|s| *busy.entry(s.who.clone()).or_default() += 1);
                (a.list.iter().filter(|x| x.until > now() && (admin || x.by == who)).cloned().collect(), busy)
            };
            let l = mine.iter().rev().map(|x| {
                let mut j = sees::small(home, &x.item).unwrap_or_else(|| json!({"name": x.name, "sort": "", "year": null, "picture": ""}));
                let more =
                    json!({"id": x.id, "item": x.item, "by": x.by, "made": x.made, "until": x.until, "most": x.most, "opened": x.opened, "seen": x.seen, "now": busy.get(&x.id).copied().unwrap_or(0)});
                if let (Value::Object(j), Value::Object(more)) = (&mut j, more) {
                    j.extend(more);
                }
                j
            });
            Ok(json!({"guests": l.collect::<Vec<_>>(), "outside": address(home, base).1}))
        }
        ("POST", []) => {
            let number = |k: &str, or: i64, most: i64| match &b[k] {
                Value::Null => Ok(or),
                v => v.as_i64().filter(|n| (1..=most).contains(n)).ok_or(no(400, "bad")),
            };
            let (days, most) = (number("days", 3, 30)?, number("most", 3, 20)?);
            let i = sees::shared(home, who, b["item"].as_str().unwrap_or(""))?;
            let key = hex(&random::<20>());
            let x = Guest {
                id: format!("{MARK}{}", hex(&random::<8>())),
                item: i.id.clone(),
                name: i.name().into(),
                by: who.into(),
                hash: hash(&key),
                made: now(),
                until: now() + days * DAY,
                most: most as usize,
                ..Guest::default()
            };
            let mut a = held(&g.all);
            if a.list.len() >= MOST {
                return Err(no(429, "many"));
            }
            let mut new = a.list.clone();
            new.push(x.clone());
            g.save(&new)?;
            a.list = new;
            drop(a);
            home.care.happened("guest_made", json!({"name": x.name, "who": who}));
            let (at, outside) = address(home, base);
            Ok(json!({"id": x.id, "link": format!("{at}/g#{key}"), "outside": outside, "until": x.until, "most": x.most}))
        }
        ("DELETE", [id]) => {
            let mut a = held(&g.all);
            let i = a.list.iter().position(|x| x.id == *id && (admin || x.by == who)).ok_or(no(404, "guest"))?;
            let mut new = a.list.clone();
            let x = new.remove(i);
            g.save(&new)?;
            a.list = new;
            drop(a);
            sweep(home);
            home.care.happened("guest_gone", json!({"name": x.name, "who": who}));
            Ok(json!({}))
        }
        _ => Err(no(404, "path")),
    }
}

// ---- what a guest asks

/// `POST /v1/guest {"key","name"}`: what stands behind the # of the link becomes a token for this browser.
pub(in crate::web) fn enter(home: &Home, b: &Value) -> Result<Value, No> {
    let g = &home.care.guests;
    let h = hash(b["key"].as_str().unwrap_or(""));
    let name = typed(&b["name"]);
    let token = format!("{TOKEN}{}", hex(&random::<32>()));
    let mut a = held(&g.all);
    let i = a.list.iter().position(|x| x.hash == h && x.until > now()).ok_or(no(404, "link"))?;
    let who = a.list[i].id.clone();
    let device = format!("{who}-{}", hex(&random::<8>()));
    // Those that are open for longest without a word go first, and never one that plays.
    let mut old: Vec<(Instant, String)> = a.doors.iter().filter(|(_, d)| d.who == who && !a.seats.contains_key(&d.device)).map(|(k, d)| (d.used, k.clone())).collect();
    if old.len() >= DOORS {
        old.sort();
        a.doors.remove(&old[0].1);
    }
    a.doors.insert(hash(&token), Door { who: who.clone(), device: device.clone(), name, used: Instant::now() });
    if a.list[i].opened == 0 {
        a.list[i].opened = now();
        let _ = g.save(&a.list);
    }
    drop(a);
    let mut j = view(home, &Held { device, who })?;
    j["token"] = token.into();
    Ok(j)
}
/// The name a guest typed.
fn typed(v: &Value) -> String {
    let name: String = diary::clean(v.as_str().unwrap_or("")).trim().chars().filter(|c| !c.is_control()).take(30).collect();
    if name.is_empty() { "Guest".into() } else { name }
}
fn view(home: &Home, h: &Held) -> Result<Value, No> {
    let x = held(&home.care.guests.all).alive(&h.who).cloned().ok_or(no(404, "link"))?;
    Ok(json!({"who": h.who, "device": h.device, "from": name_of(home, &x.by), "until": x.until, "title": sees::view(home, &h.who, &x.item)?}))
}

/// `/v1/guest/…` but for pictures, which are files.
pub(in crate::web) fn ask(home: &Home, h: &Held, at: SocketAddr, method: &str, rest: &str, query: &str, b: &Value) -> Result<Value, No> {
    match (method, rest) {
        ("GET" | "HEAD", "") => view(home, h),
        ("POST", "play") => play(home, h, at, b),
        ("POST", "name") => {
            held(&home.care.guests.all).doors.values_mut().filter(|d| d.device == h.device).for_each(|d| d.name = typed(&b["name"]));
            Ok(json!({}))
        }
        ("POST", "am") => am(home, h, b),
        ("GET", "wait") => wait(home, h, super::super::part_of(query, "together").and_then(|n| n.parse().ok()).unwrap_or(0)),
        _ => Err(no(404, "path")),
    }
}

/// A place to watch at, and the ticket for it. The addresses are without a computer in front: a guest comes by another way than Home knows.
fn play(home: &Home, h: &Held, at: SocketAddr, b: &Value) -> Result<Value, No> {
    let g = &home.care.guests;
    let (over, full) = {
        let mut a = held(&g.all);
        let most = a.alive(&h.who).ok_or(no(404, "link"))?.most;
        let over: Vec<Seat> = a.seats.extract_if(|d, s| *d == h.device || s.who == h.who && s.said.elapsed() > GONE).map(|x| x.1).collect();
        let full = a.seats.values().filter(|s| s.who == h.who).count() >= most;
        if !full {
            let from = b["from"].as_i64().unwrap_or(0).max(0);
            a.seats.insert(h.device.clone(), Seat { who: h.who.clone(), ticket: String::new(), item: b["item"].as_str().unwrap_or("").into(), said: Instant::now(), from, counted: false });
        }
        (over, full)
    };
    over.iter().for_each(|s| tickets::over(home, &s.ticket));
    if full {
        return Err(no(429, "full"));
    }
    let q = json!({"items": [{"item": b["item"], "file": b["file"]}], "profile": b["profile"], "words": "vtt", "sound": b["sound"], "subtitle": b["subtitle"]});
    let made = tickets::ask(home, &Me::holds(&h.device, &h.who), "", "POST", "/v1/tickets", &q, Some(at), at.port());
    let mut a = held(&g.all);
    let mut j = match made {
        Ok(j) => j,
        Err(e) => {
            a.seats.remove(&h.device);
            return Err(e);
        }
    };
    let front = format!("http://{at}/");
    let mut t = j["items"][0].take();
    let short = |v: &mut Value| {
        if let Some(u) = v.as_str().and_then(|u| u.strip_prefix(&front)) {
            *v = u.into();
        }
    };
    ["url", "picture", "again"].iter().for_each(|k| short(&mut t[*k]));
    t["words"].as_array_mut().into_iter().flatten().for_each(|w| short(&mut w["url"]));
    let ticket = t["url"].as_str().and_then(|u| u.split('/').nth(1)).unwrap_or("").to_string();
    // The link was taken back meanwhile, or the same browser asked again.
    match a.seats.get_mut(&h.device).filter(|s| s.ticket.is_empty()) {
        Some(s) => s.ticket = ticket,
        None => {
            drop(a);
            tickets::over(home, &ticket);
            return Err(no(409, "seat"));
        }
    }
    Ok(t)
}

/// `{"at","length","paused"}` in seconds, twice a minute and at a pause; `{}` when it ended.
fn am(home: &Home, h: &Held, b: &Value) -> Result<Value, No> {
    let g = &home.care.guests;
    let secs = |k: &str| b[k].as_f64().map(|n| n.clamp(0., 1e7) as i64);
    let mut a = held(&g.all);
    let Some(at) = secs("at") else {
        let s = a.seats.remove(&h.device);
        drop(a);
        if let Some(s) = s {
            tickets::over(home, &s.ticket);
            home.care.plays(home, &h.device, None);
        }
        return Ok(json!({}));
    };
    let s = a.seats.get_mut(&h.device).ok_or(no(409, "seat"))?;
    s.said = Instant::now();
    let (item, length, went) = (s.item.clone(), secs("length").unwrap_or(0), at - s.from);
    // Once for each time somebody really watched.
    if !s.counted && (went >= 60 || length > 0 && went * 2 >= length) {
        s.counted = true;
        if let Some(x) = a.list.iter_mut().find(|x| x.id == h.who) {
            x.seen += 1;
        }
        let _ = g.save(&a.list);
    }
    drop(a);
    if let Some((name, sub, number)) = sees::called(home, &h.who, &item) {
        let p = Play { who: h.who.clone(), name, sub, number, at, length, paused: b["paused"] == true, ..Play::default() };
        home.care.plays(home, &h.device, Some(p));
    }
    Ok(json!({}))
}

/// The rooms as soon as something is new there, with the names of those in them; a guest knows nobody.
fn wait(home: &Home, h: &Held, mark: u64) -> Result<Value, No> {
    let n = rooms::News::with(home, &h.device, &h.who, mark);
    let end = Instant::now() + WAIT;
    while !n.is_new(home) && Instant::now() < end && !home.keep.all().over {
        if home.care.guests.of(&h.who).is_none() {
            return Err(no(401, "token"));
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    let v: Value = serde_json::from_str(&n.view(home).1.text()).unwrap_or_default();
    let mut names = Map::new();
    let of = |l: &Value| l.as_array().into_iter().flatten().filter_map(|w| w.as_str().or(w["who"].as_str()).map(String::from)).collect::<Vec<_>>();
    let mut l = of(&v["room"]["people"]);
    v["asks"].as_array().into_iter().flatten().for_each(|a| l.extend(of(&a["people"]).into_iter().chain(a["from"].as_str().map(String::from))));
    for w in l.into_iter().filter(|w| !w.starts_with(MARK)) {
        let name = name_of(home, &w);
        names.insert(w, name.into());
    }
    Ok(json!({"together": v, "names": names}))
}

impl Care {
    /// What somebody is called who is no person of the home.
    pub fn stranger(&self, who: &str) -> Option<&'static str> {
        who.starts_with(MARK).then_some("A guest")
    }
}
