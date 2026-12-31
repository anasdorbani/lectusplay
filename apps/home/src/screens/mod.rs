//! `/v1/screens`: Chromecasts and TVs of the home, with Home as the one that holds the remote (docs/home.md, "Other screens"). `apps/cast` speaks with them, `media/tickets.rs` gives them what they play; here is who may do what, and what becomes of it.

pub(super) mod left;
mod one;

use super::media::Me;
use super::media::tickets;
use super::media::title::{Card, Thing, person};
use super::watch::For;
use super::{Ask, Home, No, home_address};
use crate::keep::hash;
use jiff::Zoned;
use lectusplay_cast::{Around, Item, Order, Play, Player, Problem, Screen, Sort, find, one_each};
use one::{Given, One, run};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, Weak};
use std::time::{Duration, Instant};

const LONG: Duration = Duration::from_secs(4);
/// After a search nobody looks again for so long.
const AGAIN: Duration = Duration::from_secs(20);
/// A screen that did not answer for so long is not there any more.
const GONE: Duration = Duration::from_secs(600);

fn held<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

#[derive(Default)]
struct Found {
    all: Vec<(Screen, Instant)>,
    looking: bool,
    last: Option<Instant>,
}
#[derive(Default)]
pub struct Screens {
    home: OnceLock<Weak<Home>>,
    found: Mutex<Found>,
    used: Mutex<HashMap<String, Arc<One>>>,
    over: AtomicBool,
}

/// Nobody is asked before a device wants to know which screens there are.
pub fn open(home: &Arc<Home>) {
    let _ = home.screens.home.set(Arc::downgrade(home));
}

pub(super) fn is_it(path: &str) -> bool {
    path.strip_prefix("/v1/screens").is_some_and(|r| r.is_empty() || r.starts_with('/'))
}

/// Who asks, and how Home was reached.
pub(super) struct By {
    pub device: String,
    pub who: String,
    pub at: Option<SocketAddr>,
    pub port: u16,
    /// From outside nobody plays on a screen of the home.
    pub here: bool,
}

pub(super) fn answer(home: &Home, a: &Ask, body: &Value) -> Result<Value, No> {
    let (device, who) = person(home, a)?;
    let by = By { device, who, at: home_address(&a.host, a.to), port: a.to.port(), here: a.at_home() };
    ask(home, &by, &a.method, &format!("{}?{}", a.path, a.query), body)
}
pub(super) fn ask(home: &Home, by: &By, method: &str, path: &str, b: &Value) -> Result<Value, No> {
    if !by.here {
        return Err((403, "away").into());
    }
    let (path, query) = path.split_once('?').unwrap_or((path, ""));
    let p: Vec<&str> = path.strip_prefix("/v1/screens").unwrap_or("").split('/').filter(|x| !x.is_empty()).collect();
    match (method, p.as_slice()) {
        ("GET" | "HEAD", []) => Ok(list(home, by)),
        ("GET" | "HEAD", [id, "now"]) => {
            let since = super::part_of(query, "since").and_then(|n| n.parse().ok()).unwrap_or(0);
            now(home, by, id, since)
        }
        ("POST", [id, "play"]) => play(home, by, id, b),
        ("POST", [id, "tell"]) => tell(home, by, id, b),
        _ => Err((404, "path").into()),
    }
}

fn no(p: Problem) -> No {
    No::from(match p {
        Problem::Away => (502, "screen"),
        Problem::Unplayable => (409, "form"),
        Problem::Cannot => (409, "cannot"),
        Problem::Other => (409, "other"),
        Problem::Apple => (409, "apple"),
        Problem::Strange(_) => (502, "strange"),
    })
}

// ---- which there are

/// What a device calls a screen: its own name may have anything in it.
fn id_of(s: &Screen) -> String {
    hash(&format!("{:?}\n{}", s.way, s.id))[..16].into()
}
/// Where to ask: in every network of the home. `HOME_SCREENS` is for tests, "<SSDP>,<mDNS>" on this computer, or "off".
fn around() -> Option<Around> {
    if let Some(v) = std::env::var("HOME_SCREENS").ok().filter(|v| !v.is_empty()) {
        let (ssdp, mdns) = v.split_once(',')?;
        return Some(Around { ssdp: ssdp.parse().ok()?, mdns: mdns.parse().ok()?, from: vec![Ipv4Addr::LOCALHOST] });
    }
    let own = if_addrs::get_if_addrs().unwrap_or_default().into_iter().filter_map(|i| if let std::net::IpAddr::V4(a) = i.ip() { Some(a) } else { None });
    let from: Vec<Ipv4Addr> = own.filter(|a| a.is_private()).take(8).collect();
    Some(if from.is_empty() { Around::default() } else { Around { from, ..Around::default() } })
}

impl Screens {
    fn look(&self) {
        let mut f = held(&self.found);
        if f.looking || f.last.is_some_and(|l| l.elapsed() < AGAIN) {
            return;
        }
        let (Some(home), Some(around)) = (self.home.get().cloned(), around()) else { return };
        let search = move || {
            let add = |s: &Screen| {
                let Some(h) = home.upgrade() else { return };
                let mut f = held(&h.screens.found);
                f.all.retain(|x| x.0.way != s.way || x.0.id != s.id);
                f.all.push((s.clone(), Instant::now()));
            };
            // Without a network, or without the right to ask, there are none.
            let _ = find(&around, LONG, &AtomicBool::new(false), add);
            if let Some(h) = home.upgrade() {
                let mut f = held(&h.screens.found);
                f.all.retain(|x| x.1.elapsed() < GONE);
                (f.looking, f.last) = (false, Some(Instant::now()));
            }
        };
        f.looking = std::thread::Builder::new().name("screens".into()).spawn(search).is_ok();
    }
    fn used(&self, id: &str) -> Option<Arc<One>> {
        held(&self.used).get(id).cloned()
    }
    fn let_go(&self, one: &Arc<One>) {
        let mut l = held(&self.used);
        // Another one may stand there already, at a new address.
        if l.get(&one.id).is_some_and(|o| Arc::ptr_eq(o, one)) {
            l.remove(&one.id);
        }
    }
    /// Home ends: nobody gets anything any more. The screens stop by themselves when they get nothing.
    pub fn end(&self) {
        self.over.store(true, Ordering::SeqCst);
        held(&self.used).clear();
    }
}

fn list(home: &Home, by: &By) -> Value {
    let s = &home.screens;
    s.look();
    let (all, looking) = {
        let f = held(&s.found);
        (f.all.iter().map(|x| x.0.clone()).collect::<Vec<_>>(), f.looking)
    };
    let l = one_each(&all).into_iter().map(|x| {
        let id = id_of(&x);
        let now = s.used(&id).map(|o| o.json(home, &by.who));
        let (mut v, plays) = (x.json(), now.filter(|n| matches!(n["state"].as_str(), Some("loading" | "playing" | "paused"))));
        // Where it is in the network concerns nobody.
        v.as_object_mut().into_iter().for_each(|m| ["at", "page"].iter().for_each(|k| drop(m.remove(*k))));
        (v["id"], v["now"]) = (id.into(), plays.unwrap_or(Value::Null));
        v
    });
    json!({"screens": l.collect::<Vec<_>>(), "looking": looking})
}

// ---- the remote

fn now(home: &Home, by: &By, id: &str, since: u64) -> Result<Value, No> {
    let one = home.screens.used(id).ok_or((404, "idle"))?;
    // In small steps: Home may end, and a browser may leave.
    let (mut n, end) = (since, Instant::now() + Duration::from_secs(10));
    while n == since && Instant::now() < end && !home.screens.over.load(Ordering::SeqCst) {
        n = one.player.wait(since, Duration::from_millis(500)).0;
    }
    let mut v = one.json(home, &by.who);
    v["n"] = n.into();
    Ok(v)
}

fn tell(home: &Home, by: &By, id: &str, b: &Value) -> Result<Value, No> {
    let one = home.screens.used(id).ok_or((404, "idle"))?;
    if held(&one.given).as_ref().is_some_and(|g| !g.is_for(home, &by.who)) {
        return Err((403, "limit").into());
    }
    let (number, place) = (b["to"].as_f64().filter(|n| *n >= 0.), b["to"].as_u64().map(|n| n as usize));
    let o = match b["do"].as_str().unwrap_or("") {
        "pause" => Order::Pause,
        "go" => Order::Go,
        "to" => Order::To(number.ok_or((400, "bad"))? as u64),
        "volume" => Order::Volume(number.ok_or((400, "bad"))?.min(1.) as f32),
        "mute" => Order::Mute(b["to"] == true),
        "words" => Order::Words(place),
        "item" => Order::Item(place.ok_or((400, "bad"))?),
        "stop" => Order::Stop,
        _ => return Err((400, "bad").into()),
    };
    one.player.tell(o).map_err(no)?;
    Ok(one.json(home, &by.who))
}

fn play(home: &Home, by: &By, id: &str, b: &Value) -> Result<Value, No> {
    let s = &home.screens;
    let screen = held(&s.found).all.iter().map(|x| &x.0).find(|x| id_of(x) == id).cloned().or_else(|| s.used(id).map(|o| o.screen.clone())).ok_or((404, "screen"))?;
    let one = match s.used(id) {
        // It has the same address, and nobody lets it go just now.
        Some(o) if o.screen.at == screen.at && o.keep() => o,
        _ => {
            let player = Player::open(&screen).map_err(no)?;
            let new = Arc::new(One { id: id.into(), screen, player, busy: Mutex::default(), used: Mutex::new(Some(Instant::now())), given: Mutex::default() });
            if s.over.load(Ordering::SeqCst) {
                return Err((503, "over").into());
            }
            held(&s.used).insert(id.into(), new.clone());
            let (h, o) = (s.home.get().cloned().unwrap_or_default(), new.clone());
            std::thread::Builder::new().name("screen used".into()).stack_size(512 << 10).spawn(move || run(&h, &o)).map_err(|_| (503, "busy"))?;
            new
        }
    };
    let _busy = held(&one.busy);
    // A child does not take away what it may not even see.
    if held(&one.given).as_ref().is_some_and(|g| !g.is_for(home, &by.who)) {
        return Err((409, "busy").into());
    }
    let plays = one.player.plays();
    let q = json!({"who": by.who, "items": b["items"], "sound": b["sound"], "subtitle": b["subtitle"], "profile": plays.profile, "mimes": plays.mimes, "words": plays.words, "stream": plays.stream});
    let me = Me::holds(&by.device, &by.who);
    let made = tickets::ask(home, &me, "", "POST", "/v1/tickets", &q, by.at, by.port)?;
    let (mut items, mut names) = (vec![], vec![]);
    for (n, (v, of)) in made["items"].as_array().into_iter().flatten().zip(b["items"].as_array().into_iter().flatten()).enumerate() {
        let mut i = Item::read(v).ok_or((502, "strange"))?;
        names.push(std::mem::replace(&mut i.id, n.to_string()));
        let t = Thing::read(of);
        let c = if t.item.is_empty() && i.sort != Sort::Live { card(home, by, &t) } else { Card::default() };
        items.push((i, t, c));
    }
    let does = if matches!(items.first(), Some((Item { sort: Sort::Song, .. }, ..))) { left::Does::Listens } else { left::Does::Watches };
    if left::left(home, &by.who, &Zoned::now(), does).is_some_and(|l| l <= 0) {
        made["items"].as_array().into_iter().flatten().filter_map(|v| v["url"].as_str()?.split("/s/").nth(1)?.split('/').next()).for_each(|t| tickets::over(home, t));
        return Err((403, "time").into());
    }
    // The subtitle that was asked for, when the screen draws it itself.
    let words = b["subtitle"].as_u64().and_then(|n| items.first()?.0.words.iter().position(|w| w.url.contains(&format!("/{n}."))));
    let p = Play { items: items.iter().map(|x| x.0.clone()).collect(), first: 0, from: b["from"].as_f64().map_or(0, |n| n.max(0.) as u64), words };
    let had = held(&one.given).take();
    if let Some(g) = had {
        g.leave(home);
    }
    let r = one.player.play(p).map_err(no);
    let g = Given::new(&by.who, &by.device, items, names);
    if let Err(e) = r {
        g.leave(home);
        return Err(e);
    }
    *held(&one.given) = Some(g);
    Ok(one.json(home, &by.who))
}

/// What a record says of a film of a service: the name, the year and the picture as its list has them.
fn card(home: &Home, by: &By, t: &Thing) -> Card {
    let host = For { watch: &home.watch, device: &by.device, who: by.who.clone() };
    home.watch.title(home, by.port, &t.sid, &t.key, &host).map_or_else(|_| Card::default(), |x| Card { icon: home.watch.picture_behind(&x.picture), name: x.name, year: x.year })
}
