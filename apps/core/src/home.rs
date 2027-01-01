//! LectusPlay Home from the side of a device (docs/home.md): finds it, joins, and keeps this device's copy of the records. The copy is a file, so what changed while Home was away waits there.

use crate::away::{self, Addresses, HomeWay, Question};
use crate::login::{self, ROUNDS, hex, stretched, unhex};
use crate::net::{self, Cancel, Fail};
use crate::proof::Place;
use crate::records::{Json, Log, Record, is_over, map, number, text};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::{self, ErrorKind, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream, ToSocketAddrs};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const HOME_PORT: u16 = 18333;
const MOST: usize = 2000;
const BYTES: usize = 1_500_000;
const TICK: Duration = Duration::from_millis(150);
/// Longer than Home lets anybody wait.
const WAIT: Duration = Duration::from_secs(35);
/// For a question that only finds out who is there.
const WHO: Duration = Duration::from_secs(3);
/// For so long the address is taken to be the same computer without asking, as long as this device is in the same network.
const SURE: Duration = Duration::from_secs(60);

/// What is kept of a PIN, for everybody's `pin|<who>`: PBKDF2-HMAC-SHA256, 100,000 rounds, 32 bytes, as hex. None when the salt is not hex.
pub fn pin_hash(pin: &str, salt: &str) -> Option<String> {
    Some(hex(&stretched(pin.as_bytes(), &unhex(salt)?, ROUNDS)))
}

/// The name of a service on every device: `xtream\n<user>\n<password>` and so on.
pub fn sid(of: &str) -> String {
    hex(&Sha256::digest(of.as_bytes())[..8])
}
fn clock() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

#[derive(Clone, Debug, PartialEq)]
pub enum HomeProblem {
    /// Nobody answers there.
    Away,
    /// Something answers, but not LectusPlay Home, or another one.
    Other,
    /// This device is no longer joined.
    Gone,
    Code,
    /// Nobody has joined yet: it needs no code and nobody to ask.
    New,
    /// Nobody answered in time, or somebody said no.
    Refused,
    /// The name or the password is wrong.
    Login,
    /// Too many wrong ones: how many seconds to wait.
    Many(u32),
    /// Somebody else signs in with this name, or it is empty.
    Name,
    /// Fewer than six characters.
    Short,
    /// Only the admin may change this login.
    Own,
    Failed(String),
}

/// What is kept of a name and a password, on a device without a Home or at Home: nobody can sign in from it, and the password is not in it.
#[derive(Clone, Debug, PartialEq)]
pub struct HomeLogin {
    pub name: String,
    pub salt: String,
    pub rounds: u32,
    pub stored: String,
}
impl HomeLogin {
    /// Takes a moment: 100,000 rounds.
    pub fn new(name: &str, password: &str) -> Result<HomeLogin, HomeProblem> {
        if name.trim().is_empty() {
            return Err(HomeProblem::Name);
        }
        if password.chars().count() < 6 {
            return Err(HomeProblem::Short);
        }
        let mut salt = [0; 16];
        getrandom::getrandom(&mut salt).map_err(|e| HomeProblem::Failed(e.to_string()))?;
        let stored = login::stored(&login::key(password, &salt, ROUNDS));
        Ok(HomeLogin { name: name.trim().into(), salt: hex(&salt), rounds: ROUNDS, stored: hex(&stored) })
    }
    fn parts(&self) -> [(&'static str, Json); 4] {
        [("name", text(&self.name)), ("salt", text(&self.salt)), ("rounds", number(self.rounds)), ("stored", text(&self.stored))]
    }
}

/// A Home that was found.
#[derive(Clone, Debug, PartialEq)]
pub struct HomeFound {
    /// Host, and the port when it is not the usual one.
    pub address: String,
    pub id: String,
    pub name: String,
    pub new: bool,
    /// Somebody can sign in with a name and a password.
    pub logins: bool,
    /// Its address shows the whole app in a browser.
    pub web: bool,
    now: i64,
    /// It can prove that it is the one a device joined.
    proof: bool,
}

/// Another device that wants in.
#[derive(Clone, Debug, PartialEq)]
pub struct HomeAsk {
    pub ask: String,
    pub name: String,
    pub kind: String,
    /// Two digits that the other device shows too.
    pub digits: String,
}

/// For the next device: digits to type, or a key and the address for a QR code.
#[derive(Clone, Debug, PartialEq)]
pub struct HomeCode {
    pub digits: String,
    pub key: String,
    pub at: String,
}

/// A device that has just joined.
#[derive(Clone, Debug, PartialEq)]
pub struct HomeCame {
    pub name: String,
    pub kind: String,
}

/// What `wait` heard.
pub struct HomeNews {
    /// Something is newer than what is here.
    pub news: bool,
    /// Those that ask to be let in now.
    pub asks: Vec<HomeAsk>,
    /// Never this device itself.
    pub came: Vec<HomeCame>,
    /// For the next `wait`; none from a Home that does not know who came.
    pub last: Option<i64>,
    /// The number of its library now. Another one than before: its lists are read again. 0 without a library.
    pub library: i64,
    /// The number of its recordings, another one whenever something about them changed. 0 where Home records nothing.
    pub taped: i64,
}

/// What this device asked, to be let in.
#[derive(Clone, Debug, PartialEq)]
pub struct HomeAsked {
    pub address: String,
    pub ask: String,
    pub secret: String,
    pub digits: String,
    pub at: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HomeDevice {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub seen: i64,
    pub this: bool,
}

/// A record as this device has it.
#[derive(Clone, Debug, PartialEq)]
pub struct HomeRecord {
    pub key: String,
    /// In the time of this device.
    pub time: i64,
    /// JSON; none when it was removed.
    pub value: Option<String>,
    /// Where it is on this device, and what it looks like there; only the app knows what these mean.
    pub place: String,
    pub sign: String,
}

/// Something that changed on this device.
#[derive(Clone, Debug, Default)]
pub struct HomeChange {
    pub key: String,
    /// In the time of this device; 0 for now.
    pub time: i64,
    pub value: Option<String>,
    pub place: String,
    pub sign: String,
    /// It was there before this device joined: it competes with its own time and may lose.
    pub before: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct HomeStatus {
    pub joined: bool,
    /// Another device let this one go.
    pub removed: bool,
    pub name: String,
    pub address: String,
    pub device: String,
    /// When everything was last the same here and there, in the time of this device; 0 for never.
    pub same: i64,
    /// Changes that Home does not have yet.
    pub waiting: u32,
    pub off: Vec<String>,
}

#[derive(Default)]
struct Own {
    r: Option<Record>,
    /// Home does not have it yet.
    new: bool,
    place: String,
    sign: String,
}

#[derive(Default)]
struct Me {
    device: String,
    token: String,
    home: String,
    name: String,
    /// Those it came in by, the last good one first.
    addresses: Vec<String>,
    /// Those Home told of.
    ways: Addresses,
    /// This Home has proven once that it is the one. From then on nobody gets the token without that.
    proves: bool,
    since: u64,
    /// The clock of Home less that of this device.
    ahead: i64,
    same: i64,
    off: BTreeSet<String>,
    removed: bool,
}

struct State {
    log: Log,
    me: Me,
    own: BTreeMap<String, Own>,
    /// The address that proved to be Home, when, and in which network this device was then.
    proven: Option<(String, Instant, String)>,
    /// The network in which Home was last found.
    net: String,
}

pub struct Home {
    state: Mutex<State>,
    /// Held while a sync runs.
    one: Mutex<()>,
}

/// What may be switched off. A person and what the admin says about them (limit, pin, used, more) always take part.
fn kind(key: &str) -> &str {
    match key.split('|').next().unwrap_or("") {
        "last" => "seen",
        "bell" | "hide" | "group" | "order" | "episodes" => "list",
        "chan" | "share" => "service",
        k => k,
    }
}

impl Me {
    fn line(&self) -> String {
        let l = |i: &mut dyn Iterator<Item = &String>| Json::List(i.map(|s| text(s)).collect());
        map([
            ("me", text(&self.device)),
            ("token", text(&self.token)),
            ("home", text(&self.home)),
            ("name", text(&self.name)),
            ("addresses", l(&mut self.addresses.iter())),
            ("ways", self.ways.line()),
            ("proves", Json::Bool(self.proves)),
            ("since", number(self.since)),
            ("ahead", number(self.ahead)),
            ("same", number(self.same)),
            ("off", l(&mut self.off.iter())),
            ("removed", Json::Bool(self.removed)),
        ])
        .text()
            + "\n"
    }
    fn read(j: &Json) -> Me {
        let l = |k| j.list(k).iter().filter_map(|x| if let Json::Text(s) = x { Some(s.clone()) } else { None });
        Me {
            device: j.str("me").into(),
            token: j.str("token").into(),
            home: j.str("home").into(),
            name: j.str("name").into(),
            addresses: l("addresses").collect(),
            ways: Addresses::read(j.get("ways").unwrap_or(&Json::Null)),
            proves: j.yes("proves"),
            since: j.int("since").unwrap_or(0) as u64,
            ahead: j.int("ahead").unwrap_or(0),
            same: j.int("same").unwrap_or(0),
            off: l("off").collect(),
            removed: j.yes("removed"),
        }
    }
}

impl Own {
    fn line(&self, k: &str) -> String {
        let Some(r) = &self.r else { return String::new() };
        let more = format!(",\"n\":{},\"p\":{},\"s\":{}", self.new, text(&self.place).text(), text(&self.sign).text());
        r.line(k, &more) + "\n"
    }
    fn out(&self, k: &str, ahead: i64) -> Option<HomeRecord> {
        self.r.as_ref().map(|r| HomeRecord { key: k.into(), time: r.t - ahead, value: r.v.clone(), place: self.place.clone(), sign: self.sign.clone() })
    }
}

impl State {
    fn whole(&self) -> String {
        self.me.line() + &self.own.iter().map(|(k, o)| o.line(k)).collect::<String>()
    }
    fn write(&mut self, lines: &str) {
        // When the disk is full it is still in memory, and Home gets it.
        let _ = self.log.add(lines);
        if self.log.long() {
            let s = self.whole();
            let _ = self.log.anew(&s);
        }
    }
    /// This address is Home, here and now.
    fn met(&mut self, a: String, m: Met, net: String) {
        self.me.proves |= m.proved;
        self.me.ahead = m.now - clock();
        self.me.name = m.name;
        self.me.addresses.retain(|x| *x != a);
        self.me.addresses.insert(0, a.clone());
        self.me.addresses.truncate(4);
        self.net = net.clone();
        self.proven = Some((a, Instant::now(), net));
    }
    fn gone(&mut self) {
        self.me = Me { device: std::mem::take(&mut self.me.device), off: std::mem::take(&mut self.me.off), removed: true, ..Me::default() };
        self.proven = None;
        self.own.clear();
        let l = self.me.line();
        let _ = self.log.anew(&l);
    }
}

impl Home {
    /// `file` is only for this; it has the token and logins in it.
    pub fn open(file: &Path) -> io::Result<Home> {
        let (log, lines) = Log::open(file)?;
        let mut s = State { log, me: Me::default(), own: BTreeMap::new(), proven: None, net: String::new() };
        for l in &lines {
            if let Some((k, r)) = Record::of(l) {
                s.own.insert(k, Own { r: Some(r), new: l.yes("n"), place: l.str("p").into(), sign: l.str("s").into() });
            } else if !l.str("me").is_empty() {
                s.me = Me::read(l);
            }
        }
        if s.me.device.is_empty() {
            let mut b = [0; 8];
            getrandom::getrandom(&mut b).map_err(|e| io::Error::other(e.to_string()))?;
            s.me.device = hex(&b);
            s.me.off.insert("set".into());
            let l = s.me.line();
            s.write(&l);
        }
        if s.me.token.is_empty() {
            s.own.clear();
        }
        Ok(Home { state: Mutex::new(s), one: Mutex::new(()) })
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn status(&self) -> HomeStatus {
        let s = self.state();
        let m = &s.me;
        HomeStatus {
            joined: !m.token.is_empty(),
            removed: m.removed,
            name: m.name.clone(),
            address: m.addresses.first().cloned().unwrap_or_default(),
            device: m.device.clone(),
            same: m.same,
            waiting: s.own.values().filter(|o| o.new).count() as u32,
            off: m.off.iter().cloned().collect(),
        }
    }

    pub fn records(&self) -> Vec<HomeRecord> {
        let s = self.state();
        s.own.iter().filter_map(|(k, o)| o.out(k, s.me.ahead)).collect()
    }

    /// Switches one kind of record on or off: "seen", "list", "service" or "set". What is off is forgotten here and comes again when it is on.
    pub fn takes_part(&self, what: &str, on: bool) {
        let mut s = self.state();
        if on == !s.me.off.contains(what) {
            return;
        }
        if on {
            s.me.off.remove(what);
            s.me.since = 0;
        } else {
            s.me.off.insert(what.into());
            s.own.retain(|k, _| kind(k) != what);
        }
        let l = s.whole();
        let _ = s.log.anew(&l);
    }

    /// Takes changes of this device, and gives those records as they are now. They are on the disk when this returns.
    pub fn put(&self, all: Vec<HomeChange>) -> Vec<HomeRecord> {
        let mut guard = self.state();
        let s = &mut *guard;
        if s.me.token.is_empty() {
            return vec![];
        }
        let now = clock();
        let (mut lines, mut out) = (String::new(), vec![]);
        for c in all {
            let v = match c.value.as_deref().map(Json::read) {
                None => Json::Null,
                Some(Some(v @ Json::Map(_))) => v,
                _ => continue,
            };
            let mut r = Record::new(if c.time > 0 { c.time } else { now } + s.me.ahead, &v);
            if c.key.len() > 1024 || r.v.as_ref().is_some_and(|v| v.len() > 64 << 10) || s.me.off.contains(kind(&c.key)) || is_over(&c.key, now + s.me.ahead) {
                continue;
            }
            let o = s.own.entry(c.key.clone()).or_default();
            (o.place, o.sign) = (c.place, c.sign);
            match &o.r {
                // Older than what is known already, or the same.
                Some(old) if c.before && *old >= r => {}
                Some(old) if old.v == r.v && !o.new && !c.before && r.t <= old.t => {}
                old => {
                    if let (Some(old), false) = (old, c.before) {
                        r.t = r.t.max(old.t + 1);
                    }
                    (o.r, o.new) = (Some(r), true);
                }
            }
            lines.push_str(&o.line(&c.key));
            out.extend(o.out(&c.key, s.me.ahead));
        }
        s.write(&lines);
        out
    }

    /// Remembers where records are on this device: key, place, sign.
    pub fn placed(&self, all: Vec<(String, String, String)>) {
        let mut guard = self.state();
        let s = &mut *guard;
        let mut lines = String::new();
        for (k, place, sign) in all {
            if let Some(o) = s.own.get_mut(&k)
                && (o.place != place || o.sign != sign)
            {
                (o.place, o.sign) = (place, sign);
                lines.push_str(&o.line(&k));
            }
        }
        s.write(&lines);
    }

    fn as_device(&self, name: &str, kind: &str) -> Json {
        map([("id", text(&self.state().me.device)), ("name", text(name)), ("kind", text(kind))])
    }

    /// Joins with the digits or the key, and forgets any Home it was joined to before. `kind` is tv, computer, phone or tablet.
    pub fn join(&self, address: &str, code: &str, key: &str, name: &str, kind: &str) -> Result<(), HomeProblem> {
        let f = hello(address, Duration::from_secs(4))?;
        let b = map([("code", text(code)), ("key", text(key)), ("device", self.as_device(name, kind))]).text();
        let j = ask(&f.address, "POST", "/v1/join", "", &b, Duration::from_secs(15), &Cancel::new())?;
        self.joined(f, j.str("token"))
    }

    fn joined(&self, f: HomeFound, token: &str) -> Result<(), HomeProblem> {
        if token.is_empty() {
            return Err(HomeProblem::Other);
        }
        let _one = self.one.lock().unwrap_or_else(|e| e.into_inner());
        let mut s = self.state();
        let (device, off) = (s.me.device.clone(), std::mem::take(&mut s.me.off));
        s.me = Me { device, token: token.into(), home: f.id, name: f.name, addresses: vec![f.address.clone()], proves: f.proof, ahead: f.now - clock(), off, ..Me::default() };
        s.net = away::network();
        s.proven = Some((f.address, Instant::now(), s.net.clone()));
        s.own.clear();
        let l = s.me.line();
        let _ = s.log.anew(&l);
        Ok(())
    }

    /// Joins with a name and a password, and gives the person they belong to. The password stays here.
    pub fn login(&self, address: &str, name: &str, password: &str, device: &str, kind: &str) -> Result<String, HomeProblem> {
        let f = hello(address, Duration::from_secs(4))?;
        if f.new {
            return Err(HomeProblem::New);
        }
        let q = ask(&f.address, "POST", "/v1/login", "", &map([("name", text(name.trim()))]).text(), Duration::from_secs(15), &Cancel::new())?;
        let (nonce, salt, rounds) = (q.str("nonce"), unhex(q.str("salt")), q.int("rounds").unwrap_or(0));
        // Fewer rounds would only help somebody who wants to guess the password, and far more would never end.
        let Some(salt) = salt.filter(|s| s.len() >= 16 && (ROUNDS as i64..=10_000_000).contains(&rounds) && nonce.len() == 32 && unhex(nonce).is_some()) else { return Err(HomeProblem::Other) };
        let key = login::key(password, &salt, rounds as u32);
        let proof = login::turned(&key, &login::stored(&key), nonce, &self.state().me.device);
        let b = map([("proof", text(&hex(&proof))), ("device", self.as_device(device, kind))]).text();
        let j = ask(&f.address, "POST", &format!("/v1/login/{nonce}"), "", &b, Duration::from_secs(15), &Cancel::new())?;
        self.joined(f, j.str("token"))?;
        Ok(j.str("who").into())
    }

    /// Who can sign in: the person, and the name of the login.
    pub fn logins(&self) -> Result<Vec<(String, String)>, HomeProblem> {
        let j = self.call("GET", "/v1/logins", "", Duration::from_secs(10), &Cancel::new())?;
        Ok(if let Json::List(l) = &j { l.iter().map(|x| (x.str("who").into(), x.str("name").into())).collect() } else { vec![] })
    }

    pub fn set_login(&self, who: &str, name: &str, password: &str) -> Result<(), HomeProblem> {
        self.put_login(who, &HomeLogin::new(name, password)?)
    }

    /// One that was made before, on this device.
    pub fn put_login(&self, who: &str, l: &HomeLogin) -> Result<(), HomeProblem> {
        self.call("PUT", &format!("/v1/logins/{who}"), &map(l.parts()).text(), Duration::from_secs(10), &Cancel::new()).map(drop)
    }

    /// Makes the first account of a new Home, and joins it: the admin, with the number, the picture and the colour they have on this device. Gives the person.
    #[allow(clippy::too_many_arguments)]
    pub fn set_up(&self, address: &str, l: &HomeLogin, who: &str, face: &str, color: &str, device: &str, kind: &str) -> Result<String, HomeProblem> {
        let f = hello(address, Duration::from_secs(4))?;
        if !f.new {
            return Err(HomeProblem::Own);
        }
        let more = [("who", text(who)), ("face", text(face)), ("color", text(color)), ("device", self.as_device(device, kind))];
        let [a, b, c, d] = l.parts();
        let [e, g, h, i] = more;
        match ask(&f.address, "POST", "/v1/setup", "", &map([a, b, c, d, e, g, h, i]).text(), Duration::from_secs(15), &Cancel::new()) {
            Ok(j) => {
                self.joined(f, j.str("token"))?;
                Ok(j.str("who").into())
            }
            // A Home from before there was a setup (0.1.0): it is joined first.
            Err(HomeProblem::Gone) => {
                self.join(address, "", "", device, kind)?;
                self.put_login(who, l)?;
                Ok(who.into())
            }
            Err(e) => Err(e),
        }
    }

    pub fn remove_login(&self, who: &str) -> Result<(), HomeProblem> {
        self.call("DELETE", &format!("/v1/logins/{who}"), "", Duration::from_secs(10), &Cancel::new()).map(drop)
    }

    /// Asks to be let in by a device that has joined.
    pub fn ask_in(&self, address: &str, name: &str, kind: &str) -> Result<HomeAsked, HomeProblem> {
        let f = hello(address, Duration::from_secs(4))?;
        let j = ask(&f.address, "POST", "/v1/ask", "", &map([("device", self.as_device(name, kind))]).text(), Duration::from_secs(10), &Cancel::new())?;
        Ok(HomeAsked { address: f.address, ask: j.str("ask").into(), secret: j.str("secret").into(), digits: j.str("match").into(), at: j.str("at").into() })
    }

    /// Waits until somebody answers, and joins when it is a yes.
    pub fn let_in(&self, q: &HomeAsked, cancel: &Cancel) -> Result<(), HomeProblem> {
        let end = Instant::now() + Duration::from_secs(310);
        while Instant::now() < end && !cancel.is_cancelled() {
            match ask(&q.address, "GET", &format!("/v1/ask/{}?secret={}", q.ask, q.secret), "", "", WAIT, cancel) {
                Ok(j) => match j.str("state") {
                    "yes" => return self.joined(hello(&q.address, Duration::from_secs(4))?, j.str("token")),
                    "wait" => {}
                    _ => return Err(HomeProblem::Refused),
                },
                // The Wi-Fi may be away for a moment.
                Err(HomeProblem::Away) => _ = cancel.sleep(Duration::from_secs(1)),
                Err(e) => return Err(e),
            }
        }
        Err(HomeProblem::Refused)
    }

    /// Another device wants in; none when it is over.
    pub fn asked(&self, ask: &str) -> Result<HomeAsk, HomeProblem> {
        self.call("GET", &format!("/v1/ask/{ask}"), "", Duration::from_secs(10), &Cancel::new()).map(|j| one(&j))
    }
    pub fn answer(&self, ask: &str, ok: bool) -> Result<(), HomeProblem> {
        self.call("POST", &format!("/v1/ask/{ask}"), &format!("{{\"ok\":{ok}}}"), Duration::from_secs(10), &Cancel::new()).map(drop)
    }

    /// One more way to the same Home, such as its Tailscale address. It is asked first from now on.
    pub fn also(&self, address: &str) -> Result<(), HomeProblem> {
        let at = home_address(address).ok_or(HomeProblem::Away)?;
        let (token, home, proves) = {
            let s = self.state();
            (s.me.token.clone(), s.me.home.clone(), s.me.proves)
        };
        if token.is_empty() {
            return Err(HomeProblem::Other);
        }
        let m = meet(&whole(&at), &token, &home, proves, true)?;
        let mut s = self.state();
        if s.me.token != token {
            return Err(HomeProblem::Other);
        }
        s.met(at, m, away::network());
        let l = s.me.line();
        s.write(&l);
        Ok(())
    }

    /// Leaves for good. What is on the device stays there. Home hears of it when it can be reached.
    pub fn leave(&self) {
        let id = self.state().me.device.clone();
        let _ = self.call("DELETE", &format!("/v1/devices/{id}"), "", Duration::from_secs(5), &Cancel::new());
        let _one = self.one.lock().unwrap_or_else(|e| e.into_inner());
        let mut s = self.state();
        s.gone();
        s.me.removed = false;
        let l = s.me.line();
        s.write(&l);
    }

    /// The number of the Home this device has joined, for the name of its films as a service.
    pub fn number(&self) -> String {
        self.state().me.home.clone()
    }

    /// Where it was last, as "http://192.168.1.20:18333", without asking anybody; "" when this device has joined none.
    pub fn at(&self) -> String {
        self.state().me.addresses.first().map(|a| base(a)).unwrap_or_default()
    }

    /// Every address this device knows of its Home, in the order in which they are good, for a page that shows them.
    pub fn ways(&self) -> Vec<HomeWay> {
        let s = self.state();
        let now = s.proven.as_ref().map(|p| whole(&p.0)).unwrap_or_default();
        let mut l: Vec<HomeWay> = s.me.ways.known.iter().map(|(kind, at)| HomeWay { at: at.clone(), kind: kind.clone(), now: *at == now }).collect();
        for a in s.me.addresses.iter().map(|a| whole(a)) {
            if !l.iter().any(|w| w.at == a) {
                l.push(HomeWay { now: a == now, at: a, kind: String::new() });
            }
        }
        l
    }

    /// The system says that this device came into another network: the next call makes sure anew where Home is. It is noticed without this as well.
    pub fn network_changed(&self) {
        self.state().proven = None;
    }

    /// Its address now and this device's token, for the films on it (folder.rs). Never show or log the second.
    pub fn way(&self) -> Result<(String, String), HomeProblem> {
        self.reach().map(|(a, t, _)| (base(&a), t))
    }

    /// The address where Home is now, made sure of before it gets the token: elsewhere the same address is somebody else. All that are known are tried, a dead one holds nobody up. Whether it was proven just now comes last.
    fn reach(&self) -> Result<(String, String, bool), HomeProblem> {
        let net = away::network();
        let (token, home, proves, used, ways, fresh) = {
            let s = self.state();
            if s.me.token.is_empty() {
                return Err(HomeProblem::Gone);
            }
            if let Some((a, _, _)) = s.proven.as_ref().filter(|p| p.1.elapsed() < SURE && p.2 == net) {
                return Ok((a.clone(), s.me.token.clone(), false));
            }
            (s.me.token.clone(), s.me.home.clone(), s.me.proves, s.me.addresses.clone(), s.me.ways.clone(), s.net != net)
        };
        let (t, had) = (token.clone(), used.iter().map(|a| whole(a)).collect::<Vec<_>>());
        let (at, m) = away::first(ways.order(&used, fresh), fresh, move |at| meet(at, &t, &home, proves, had.iter().any(|a| a == at)))?;
        let a = home_address(&at).unwrap_or(at);
        let mut s = self.state();
        // It may have left or joined another one meanwhile.
        if s.me.token != token {
            return Err(HomeProblem::Away);
        }
        s.met(a.clone(), m, net);
        Ok((a, token, true))
    }

    fn call(&self, method: &str, path: &str, body: &str, wait: Duration, cancel: &Cancel) -> Result<Json, HomeProblem> {
        self.through(method, path, body, wait, cancel, &|code, b| read(path, code, b))
    }

    /// Any call of docs/home.md, for the pages that look after Home, and of `/media`, for music, photos and books: the code and the answer as they came. Only a removed device and a Home that is away are errors.
    pub fn plain(&self, method: &str, path: &str, body: &str) -> Result<(u16, String), HomeProblem> {
        if !["/v1/", "/media/"].iter().any(|p| path.starts_with(p)) || path.bytes().any(|b| b <= b' ' || b == 127) || !matches!(method, "GET" | "POST" | "PUT" | "DELETE") {
            return Err(HomeProblem::Other);
        }
        // A copy of everything, or a test message to a server that is slow, takes a while.
        let wait = Duration::from_secs(if method == "GET" { 20 } else { 120 });
        self.through(method, path, body, wait, &Cancel::new(), &|code, b| match (code, std::str::from_utf8(b)) {
            (401, _) => Err(HomeProblem::Gone),
            (_, Ok(t)) => Ok((code, t.into())),
            _ => Err(HomeProblem::Other),
        })
    }

    #[allow(clippy::type_complexity)]
    fn through<T>(&self, method: &str, path: &str, body: &str, wait: Duration, cancel: &Cancel, read: &dyn Fn(u16, &[u8]) -> Result<T, HomeProblem>) -> Result<T, HomeProblem> {
        let (mut a, mut token, mut sure) = self.reach()?;
        loop {
            // Only what waits long is watched: anything else is over soon.
            let moved = (wait >= WAIT).then(|| unless_moved(cancel));
            let r = say(&a, method, path, &token, body, Duration::from_secs(4), wait, moved.as_ref().map_or(cancel, |m| &m.0)).and_then(|(code, b)| read(code, &b));
            drop(moved);
            match &r {
                Ok(_) => {
                    if let Some(p) = self.state().proven.as_mut().filter(|p| p.0 == a) {
                        p.1 = Instant::now();
                    }
                }
                Err(HomeProblem::Gone) => {
                    let mut s = self.state();
                    // Unless it joined again meanwhile.
                    if s.me.token == token {
                        s.gone();
                    }
                }
                Err(HomeProblem::Away) => {
                    self.state().proven = None;
                    // This device may have come into another network just now. What can be asked twice is asked again, by another way.
                    if !sure && (method == "GET" || path == "/v1/sync") && !cancel.is_cancelled() {
                        (a, token, _) = self.reach()?;
                        sure = true;
                        continue;
                    }
                }
                _ => {}
            }
            return r;
        }
    }

    /// Takes the addresses that are in an answer of Home.
    fn learn(&self, j: &Json) {
        let mut s = self.state();
        let had = s.me.ways.clone();
        if s.me.ways.learn(j) {
            // What Home does not have any more is no longer asked, except the one that is good right now.
            let me = &mut s.me;
            let gone = |a: &String| had.known.iter().any(|k| k.1 == whole(a)) && !me.ways.known.iter().any(|k| k.1 == whole(a));
            let mut n = 0;
            me.addresses.retain(|a| {
                n += 1;
                n == 1 || !gone(a)
            });
            let l = s.me.line();
            s.write(&l);
        }
    }

    /// Lets the next device join.
    pub fn code(&self) -> Result<HomeCode, HomeProblem> {
        let j = self.call("POST", "/v1/code", "", Duration::from_secs(10), &Cancel::new())?;
        Ok(HomeCode { digits: j.str("code").into(), key: j.str("key").into(), at: j.str("at").into() })
    }

    /// `seen` is in the time of this device.
    pub fn devices(&self) -> Result<Vec<HomeDevice>, HomeProblem> {
        let j = self.call("GET", "/v1/devices", "", Duration::from_secs(10), &Cancel::new())?;
        let s = self.state();
        let Json::List(l) = j else { return Err(HomeProblem::Other) };
        Ok(l.iter()
            .map(|d| HomeDevice { id: d.str("id").into(), name: d.str("name").into(), kind: d.str("kind").into(), seen: d.int("seen").unwrap_or(0) - s.me.ahead, this: d.str("id") == s.me.device })
            .collect())
    }

    pub fn let_go(&self, id: &str) -> Result<(), HomeProblem> {
        self.call("DELETE", &format!("/v1/devices/{id}"), "", Duration::from_secs(10), &Cancel::new()).map(drop)
    }

    /// The minutes of days long ago go, as they do at home.
    fn forget(&self) {
        let mut s = self.state();
        let (n, now) = (s.own.len(), clock() + s.me.ahead);
        s.own.retain(|k, _| !is_over(k, now));
        if s.own.len() < n {
            let l = s.whole();
            let _ = s.log.anew(&l);
        }
    }

    /// Brings what changed here and gets what changed elsewhere, which it gives back.
    pub fn sync(&self) -> Result<Vec<HomeRecord>, HomeProblem> {
        let _one = self.one.lock().unwrap_or_else(|e| e.into_inner());
        self.forget();
        let ask = {
            let s = self.state();
            s.me.proves && s.me.ways.mark.is_empty()
        };
        if ask && let Ok(j) = self.call("GET", "/v1/hello", "", Duration::from_secs(10), &Cancel::new()) {
            self.learn(&j);
        }
        let mut changed = BTreeSet::new();
        for _ in 0..1000 {
            self.reach()?; // the right time, before anything is sent
            let (mut sent, mut body, since) = (HashMap::new(), String::new(), self.state().me.since);
            for (k, o) in self.state().own.iter().filter(|x| x.1.new) {
                let Some(r) = &o.r else { continue };
                if sent.len() >= MOST || body.len() > BYTES {
                    break;
                }
                if !sent.is_empty() {
                    body.push(',');
                }
                body.push_str(&r.line(k, ""));
                sent.insert(k.clone(), r.clone());
            }
            let began = clock();
            let j = self.call("POST", "/v1/sync", &format!("{{\"since\":{since},\"set\":[{body}]}}"), Duration::from_secs(20), &Cancel::new())?;
            let (Some(rev), Some(now)) = (j.int("rev"), j.int("now")) else { return Err(HomeProblem::Other) };
            let mut guard = self.state();
            let s = &mut *guard;
            s.me.ahead = now - (began + clock()) / 2;
            let mut lines = BTreeSet::new();
            for (k, r) in &sent {
                if let Some(o) = s.own.get_mut(k)
                    && o.r.as_ref() == Some(r)
                {
                    o.new = false;
                    lines.insert(k.clone());
                }
            }
            for x in j.list("set") {
                let Some((k, r)) = Record::of(x) else { continue };
                if s.me.off.contains(kind(&k)) || is_over(&k, now) {
                    continue;
                }
                let o = s.own.entry(k.clone()).or_default();
                // Something it brought itself comes back as it now is. Anything else has to be better.
                let mine = sent.get(&k).is_some_and(|x| o.r.as_ref() == Some(x));
                if mine || o.r.as_ref().is_none_or(|have| *have < r) {
                    if o.r.as_ref().is_none_or(|have| have.v != r.v || !mine) {
                        changed.insert(k.clone());
                    }
                    (o.r, o.new) = (Some(r), false);
                    lines.insert(k);
                }
            }
            let mut again = j.yes("more");
            if (rev as u64) < since && !again {
                // Home has older data than before: it gets everything once more.
                for (k, o) in &mut s.own {
                    o.new = true;
                    lines.insert(k.clone());
                }
            }
            s.me.since = rev.max(0) as u64;
            again |= s.own.values().any(|o| o.new);
            if !again {
                s.me.same = clock();
            }
            let mut l = s.me.line();
            for k in &lines {
                l.push_str(&s.own[k].line(k));
            }
            s.write(&l);
            if !again {
                break;
            }
        }
        let s = self.state();
        Ok(changed.iter().filter_map(|k| s.own.get(k)?.out(k, s.me.ahead)).collect())
    }

    /// Comes back when Home has something newer, when others than the `known` devices ask to be let in, when somebody has joined since `last` (none: from now on), when its library has another number than `library` (0: whatever it is), or after a while.
    pub fn wait(&self, known: &[String], last: Option<i64>, library: i64, taped: i64, cancel: &Cancel) -> Result<HomeNews, HomeProblem> {
        let (since, mark) = {
            let s = self.state();
            (s.me.since, s.me.ways.mark.clone())
        };
        let tail = if away::has_tailscale() { "on" } else { "none" };
        let last = last.map_or(String::new(), |n| n.to_string());
        let j = self.call("GET", &format!("/v1/wait?since={since}&known={}&came={last}&library={library}&recordings={taped}&at={mark}&tailscale={tail}", known.join(",")), "", WAIT, cancel)?;
        self.learn(&j);
        Ok(HomeNews {
            news: j.int("rev").ok_or(HomeProblem::Other)? as u64 != self.state().me.since,
            asks: j.list("asks").iter().map(one).collect(),
            came: j.list("came").iter().map(|c| HomeCame { name: c.str("name").into(), kind: c.str("kind").into() }).collect(),
            last: j.int("last"),
            library: j.int("library").unwrap_or(0).max(0),
            taped: j.int("recordings").unwrap_or(0).max(0),
        })
    }
}

/// What an address said of itself.
struct Met {
    name: String,
    now: i64,
    proved: bool,
}
/// Makes sure that the Home of this token is at an address, which gets a question that only that one can answer, and never the token. A Home from before 0.4.0 has no answer: there its number counts, but only where this device has been (`used`), and never again after it has proven itself once.
fn meet(at: &str, token: &str, home: &str, proves: bool, used: bool) -> Result<Met, HomeProblem> {
    if !proves {
        let f = hello(at, WHO)?;
        if f.id != home || !f.proof && !used {
            return Err(HomeProblem::Other);
        }
        if !f.proof {
            return Ok(Met { name: f.name, now: f.now, proved: false });
        }
    }
    let q = Question::new(token, at).ok_or(HomeProblem::Away)?;
    let j = ask_within(at, "POST", "/v1/prove", "", &q.body, WHO, WHO, &Cancel::new()).map_err(|e| if e == HomeProblem::Away { e } else { HomeProblem::Other })?;
    if !q.is_answer(&j, home) {
        return Err(HomeProblem::Other);
    }
    Ok(Met { name: j.str("name").into(), now: j.int("now").unwrap_or_else(clock), proved: true })
}

fn one(j: &Json) -> HomeAsk {
    HomeAsk { ask: j.str("ask").into(), name: j.str("name").into(), kind: j.str("kind").into(), digits: j.str("match").into() }
}

/// Whether a link may send the app there: a private, link-local or Tailscale address, written as numbers.
pub fn is_near(at: &str) -> bool {
    let (host, port) = at.split_once(':').unwrap_or((at, "1"));
    let near = |a: Ipv4Addr| a.is_private() || a.is_link_local() || a.octets()[0] == 100 && a.octets()[1] & 0xc0 == 64;
    host.parse().is_ok_and(near) && port.parse::<u16>().is_ok_and(|p| p > 0)
}

/// `http://192.168.1.20:18333/` as `192.168.1.20`; none when it cannot be an address. One with "https://" stays whole, as it may have a path.
pub fn home_address(typed: &str) -> Option<String> {
    let t = typed.trim();
    if t.get(..8).is_some_and(|s| s.eq_ignore_ascii_case("https://")) {
        return Place::read(t).map(|p| p.text());
    }
    let t = t.strip_prefix("http://").unwrap_or(t).split(['/', '?']).next()?.trim();
    let t = t.strip_suffix(&format!(":{HOME_PORT}")).filter(|h| !h.contains(':') || h.ends_with(']')).unwrap_or(t);
    let good = !t.is_empty() && t.len() < 256 && t.bytes().all(|b| b.is_ascii_alphanumeric() || b".-:[]_%".contains(&b));
    good.then(|| t.to_lowercase())
}

/// As it is proven and told.
fn whole(a: &str) -> String {
    Place::read(a).map_or_else(|| a.into(), |p| p.text())
}
/// What the path of a call comes behind.
fn base(a: &str) -> String {
    if a.starts_with("https://") { a.into() } else { format!("http://{}", with_port(a)) }
}

fn with_port(a: &str) -> String {
    let has = a.rsplit_once(':').is_some_and(|(h, p)| p.parse::<u16>().is_ok() && (!h.contains(':') || h.ends_with(']')));
    if has {
        a.into()
    } else if a.matches(':').count() > 1 && !a.starts_with('[') {
        format!("[{a}]:{HOME_PORT}")
    } else {
        format!("{a}:{HOME_PORT}")
    }
}

/// Asks whether LectusPlay Home is there.
pub fn hello(address: &str, wait: Duration) -> Result<HomeFound, HomeProblem> {
    let a = home_address(address).ok_or(HomeProblem::Away)?;
    let j = ask_within(&a, "GET", "/v1/hello", "", "", wait, wait, &Cancel::new()).map_err(|e| if e == HomeProblem::Away { e } else { HomeProblem::Other })?;
    if j.str("app") != "lectusplay-home" || j.str("id").is_empty() {
        return Err(HomeProblem::Other);
    }
    Ok(HomeFound {
        address: a,
        id: j.str("id").into(),
        name: j.str("name").into(),
        new: j.yes("new"),
        logins: j.yes("logins"),
        web: j.yes("web"),
        now: j.int("now").unwrap_or_else(clock),
        proof: j.int("proof").is_some(),
    })
}

/// Looks through the /24 of each of these addresses of this device, 64 at a time, half a second each. Tells how many of how many were asked, and each Home as it is found.
pub fn find_home(own: &[String], port: u16, cancel: &Cancel, tell: &(dyn Fn(u32, u32, Option<HomeFound>) + Sync)) {
    let mut all: Vec<Ipv4Addr> = vec![];
    let mut nets = BTreeSet::new();
    for a in own.iter().filter_map(|a| a.parse::<Ipv4Addr>().ok()) {
        let [x, y, z, me] = a.octets();
        // Tailscale gives every device a place of its own, with nobody beside it.
        if !(a.is_private() || a.is_loopback() || a.is_link_local()) || nets.len() >= 4 || !nets.insert([x, y, z]) {
            continue;
        }
        // Itself first, then those that are near.
        let mut l: Vec<u8> = (1..=254).collect();
        l.sort_by_key(|&n| n.abs_diff(me));
        all.extend(l.into_iter().map(|n| Ipv4Addr::new(x, y, z, n)));
    }
    let (next, done) = (AtomicUsize::new(0), AtomicUsize::new(0));
    let been = Mutex::new(BTreeSet::new());
    std::thread::scope(|s| {
        for _ in 0..all.len().min(64) {
            let one = || {
                while let Some(a) = all.get(next.fetch_add(1, Ordering::Relaxed)) {
                    if cancel.is_cancelled() {
                        return;
                    }
                    let at = if port == HOME_PORT { a.to_string() } else { format!("{a}:{port}") };
                    // Once somebody is there, it may take its time to answer.
                    let is = TcpStream::connect_timeout(&SocketAddr::from((*a, port)), Duration::from_millis(500)).is_ok();
                    let found = is.then(|| hello(&at, Duration::from_secs(2)).ok()).flatten().filter(|f| been.lock().unwrap().insert(f.id.clone()));
                    tell(done.fetch_add(1, Ordering::Relaxed) as u32 + 1, all.len() as u32, found);
                }
            };
            // Without room for one more thread, fewer do it.
            let _ = std::thread::Builder::new().stack_size(256 << 10).spawn_scoped(s, one);
        }
    });
}

fn ask(address: &str, method: &str, path: &str, token: &str, body: &str, wait: Duration, cancel: &Cancel) -> Result<Json, HomeProblem> {
    ask_within(address, method, path, token, body, Duration::from_secs(4), wait, cancel)
}

#[allow(clippy::too_many_arguments)]
fn ask_within(address: &str, method: &str, path: &str, token: &str, body: &str, connect: Duration, wait: Duration, cancel: &Cancel) -> Result<Json, HomeProblem> {
    let (code, b) = say(address, method, path, token, body, connect, wait, cancel)?;
    read(path, code, &b)
}

#[allow(clippy::too_many_arguments)]
fn say(address: &str, method: &str, path: &str, token: &str, body: &str, connect: Duration, wait: Duration, cancel: &Cancel) -> Result<(u16, Vec<u8>), HomeProblem> {
    let exchange = if address.starts_with("https://") { locked } else { exchange };
    exchange(address, method, path, token, body, connect, wait, cancel).map_err(|e| if e.kind() == ErrorKind::InvalidData { HomeProblem::Other } else { HomeProblem::Away })
}

/// What an answer means.
fn read(path: &str, code: u16, b: &[u8]) -> Result<Json, HomeProblem> {
    let j = std::str::from_utf8(b).ok().and_then(Json::read);
    match (code, j) {
        (200, Some(j)) => Ok(j),
        (401, _) => Err(HomeProblem::Gone),
        // Home 0.1.0 does not know this call: it wants a token for it (401), as for all it does not know.
        (404, _) if path == "/v1/setup" => Err(HomeProblem::Gone),
        (403, Some(j)) if j.str("why") == "code" => Err(HomeProblem::Code),
        (403, Some(j)) if j.str("why") == "login" => Err(HomeProblem::Login),
        (403, Some(j)) if j.str("why") == "own" => Err(HomeProblem::Own),
        (403, Some(j)) if j.str("why") == "away" => Err(HomeProblem::Failed("Away from home a new device signs in with a name and a password, or with a code.".into())),
        (409, Some(j)) if j.str("why") == "name" => Err(HomeProblem::Name),
        (429, Some(j)) if j.int("wait").is_some() => Err(HomeProblem::Many(j.int("wait").unwrap_or(0).clamp(1, 3600) as u32)),
        (404, Some(j)) if j.str("why") == "old" => Err(HomeProblem::Refused),
        (409, _) => Err(HomeProblem::New),
        (429, _) => Err(HomeProblem::Failed("Too many devices ask at the moment. Try again later, or type a code.".into())),
        (500.., Some(j)) if j.str("why") == "disk" => Err(HomeProblem::Failed("The disk of LectusPlay Home is full or cannot be written.".into())),
        (413, Some(j)) if j.str("why") == "full" => Err(HomeProblem::Failed("LectusPlay Home cannot take more records.".into())),
        (_, None) => Err(HomeProblem::Other),
        (c, _) => Err(HomeProblem::Failed(format!("LectusPlay Home answered with error {c}."))),
    }
}

/// Ends what is `cancel`led when this device comes into another network, where an answer to a long question never arrives.
fn unless_moved(cancel: &Cancel) -> (Cancel, Arc<()>) {
    let (c, there) = (cancel.child(), Arc::new(()));
    let (mine, gone, net) = (c.clone(), Arc::downgrade(&there), away::network());
    let _ = std::thread::Builder::new().name("moved".into()).stack_size(128 << 10).spawn(move || {
        while gone.strong_count() > 0 {
            std::thread::sleep(Duration::from_millis(500));
            if away::network() != net {
                return mine.cancel();
            }
        }
    });
    (c, there)
}

/// The same over HTTPS, for an address of one's own.
#[allow(clippy::too_many_arguments)]
fn locked(address: &str, method: &str, path: &str, token: &str, body: &str, connect: Duration, wait: Duration, cancel: &Cancel) -> io::Result<(u16, Vec<u8>)> {
    let auth = format!("Bearer {token}");
    let mut headers = vec![("Content-Type", "application/json")];
    if !token.is_empty() {
        headers.push(("Authorization", &auth));
    }
    let ask = net::Ask { agent: "LectusPlay", headers: None, connect, wait, cancel };
    net::send(&format!("{address}{path}"), &ask, &net::Post { method, headers: &headers, body }, 64 << 20).map_err(|f| match f {
        Fail::Unsafe | Fail::Bad => ErrorKind::InvalidData.into(),
        _ => ErrorKind::TimedOut.into(),
    })
}

#[allow(clippy::too_many_arguments)]
fn exchange(address: &str, method: &str, path: &str, token: &str, body: &str, connect: Duration, wait: Duration, cancel: &Cancel) -> io::Result<(u16, Vec<u8>)> {
    let host = with_port(address);
    let mut last = io::Error::from(ErrorKind::NotFound);
    let mut line = None;
    for a in host.to_socket_addrs()?.take(4) {
        match TcpStream::connect_timeout(&a, connect) {
            Ok(s) => {
                line = Some(s);
                break;
            }
            Err(e) => last = e,
        }
    }
    let Some(mut s) = line else { return Err(last) };
    s.set_nodelay(true)?;
    s.set_write_timeout(Some(Duration::from_secs(15)))?;
    s.set_read_timeout(Some(TICK))?;
    let auth = if token.is_empty() { String::new() } else { format!("Authorization: Bearer {token}\r\n") };
    s.write_all(format!("{method} {path} HTTP/1.1\r\nHost: {host}\r\n{auth}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes())?;
    let (mut b, mut part, mut end) = (Vec::new(), vec![0; 64 << 10], Instant::now() + wait);
    let mut whole = None;
    loop {
        if let Some((code, from, n)) = whole {
            if b.len() >= from + n {
                b.truncate(from + n);
                return Ok((code, b.split_off(from)));
            }
        } else {
            let mut h = [httparse::EMPTY_HEADER; 64];
            let mut r = httparse::Response::new(&mut h);
            if let httparse::Status::Complete(from) = r.parse(&b).map_err(|_| ErrorKind::InvalidData)? {
                let n = r.headers.iter().find(|h| h.name.eq_ignore_ascii_case("content-length")).and_then(|h| std::str::from_utf8(h.value).ok()?.trim().parse::<usize>().ok());
                whole = Some((r.code.unwrap_or(0), from, n.filter(|&n| n < 64 << 20).ok_or(ErrorKind::InvalidData)?));
                continue;
            }
            if b.len() > 64 << 10 {
                return Err(ErrorKind::InvalidData.into());
            }
        }
        match s.read(&mut part) {
            Ok(0) => return Err(ErrorKind::UnexpectedEof.into()),
            Ok(n) => {
                b.extend(&part[..n]);
                end = Instant::now() + wait;
            }
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted) => {
                if cancel.is_cancelled() || Instant::now() > end {
                    return Err(ErrorKind::TimedOut.into());
                }
            }
            Err(e) => return Err(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_kind_belongs_to() {
        for (k, is) in [
            ("hide|5|aa|x", "list"),
            ("group|5|x", "list"),
            ("order|5", "list"),
            ("episodes|5|aa:2:7", "list"),
            ("bell|5|x", "list"),
            ("chan|aa|x", "service"),
            ("chan|aa", "service"),
            ("last|5|x", "seen"),
            ("limit|5", "limit"),
            ("", ""),
        ] {
            assert_eq!(kind(k), is, "{k}");
        }
    }

    #[test]
    fn addresses() {
        for (typed, is) in [
            ("192.168.1.20", Some("192.168.1.20")),
            (" http://192.168.1.20:18333/ ", Some("192.168.1.20")),
            ("http://Server.local:9000/x", Some("server.local:9000")),
            ("[fd7a::1]:18333", Some("[fd7a::1]")),
            ("fd7a::1", Some("fd7a::1")),
            ("https://Films.example.org/lectusplay/", Some("https://films.example.org/lectusplay")),
            ("https://", None),
            ("", None),
            ("a b", None),
            ("http://", None),
            ("x\r\ny", None),
        ] {
            assert_eq!(home_address(typed).as_deref(), is, "{typed}");
        }
        assert_eq!(with_port("192.168.1.20"), "192.168.1.20:18333");
        assert_eq!(with_port("h:90"), "h:90");
        assert_eq!(with_port("[fd7a::1]"), "[fd7a::1]:18333");
        assert_eq!(with_port("fd7a::1"), "[fd7a::1]:18333");
    }

    #[test]
    fn what_is_kept_of_a_pin() {
        let e = Json::read(include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../home/tests/vectors.json"))).unwrap();
        assert!(!e.list("pins").is_empty());
        for x in e.list("pins") {
            assert_eq!(pin_hash(x.str("pin"), x.str("salt")).as_deref(), Some(x.str("hash")));
        }
        assert_eq!([pin_hash("1", "abc"), pin_hash("1", "zz"), pin_hash("1", "é1")], [None, None, None]);
    }

    #[test]
    fn names_of_services() {
        let e = Json::read(include_str!("../../home/tests/vectors.json")).unwrap();
        assert!(e.list("sid").len() > 5);
        for x in e.list("sid") {
            assert_eq!(sid(x.str("of")), x.str("sid"));
        }
    }

    #[test]
    fn where_a_link_may_lead() {
        let e = Json::read(include_str!("../../home/tests/vectors.json")).unwrap();
        let of = |k| e.get("links").unwrap().list(k).iter().map(|x| if let Json::Text(s) = x { s.clone() } else { panic!() }).collect::<Vec<_>>();
        assert!(of("good").iter().all(|a| is_near(a)) && of("bad").iter().all(|a| !is_near(a)) && of("bad").len() > 5);
    }
}
