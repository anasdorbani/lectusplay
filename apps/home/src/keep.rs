//! Everything Home remembers: who joined, and their records. In memory, and in one file that is on the disk before anybody gets an answer.

use crate::login;
use crate::logins::{Login, Try};
use crate::records::{Json, Log, Record, is_over, map, number, text};
use crate::rights::{self, Rights, Sees};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const MOST: usize = 2000;
pub const BYTES: usize = 2 << 20;
const RECORDS: usize = 500_000;
const MINUTE: i64 = 60_000;
const DAY: i64 = 24 * 60 * MINUTE;
/// How long a removal is remembered, for devices that were away.
const REMOVED: i64 = 400 * DAY;
pub(crate) const LEFT: &str = "new-password";
const OWN: &str = "own-films";
const CODE: Duration = Duration::from_secs(300);
const WRONG: usize = 5;
/// So many from outside, whoever sent them: then only the key opens from there.
const WRONG_AWAY: usize = 50;
const HOUR: Duration = Duration::from_secs(3600);
/// Questions that wait at a time, and from one address in an hour.
const ASKS: usize = 3;
const ASKS_HOUR: usize = 10;
/// So long somebody who just joined is news, in ms.
const CAME: i64 = 120_000;

#[derive(Clone, Debug)]
pub struct Device {
    pub name: String,
    pub kind: String,
    pub seen: i64,
    /// The person who signed in on it with a name and a password; nobody when it joined in another way.
    pub who: String,
    /// The app and its version, when it is one made for Jellyfin: its token opens `/media` and nothing else.
    pub app: String,
    /// Of its token, which itself is never kept.
    hash: String,
    /// The `seen` that is in the file.
    told: i64,
}

pub(crate) struct Kept {
    pub r: Record,
    rev: u64,
}

struct Code {
    digits: String,
    key: String,
    made: Instant,
    /// Wrong ones from the home, and where others came from.
    wrong: usize,
    away: Vec<IpAddr>,
}

/// A new device that wants to be let in.
struct Asker {
    id: String,
    secret: String,
    device: (String, String, String),
    digits: String,
    made: Instant,
    /// What somebody answered.
    said: Option<bool>,
}

/// What a question is about, for those who may answer it.
pub struct Asked {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub digits: String,
}

/// A device that joined a moment ago, for the others.
#[derive(Clone)]
pub struct Came {
    pub id: String,
    pub name: String,
    pub kind: String,
    /// Larger than those before it, also after a new start.
    at: i64,
}

/// What somebody who waits hears.
pub struct News {
    pub rev: u64,
    pub asks: Vec<Asked>,
    /// Who joined since the `last` that the device brought.
    pub came: Vec<Came>,
    pub last: i64,
    /// The number of the shelf of the library, 0 without one.
    pub library: u64,
}

#[derive(Debug, PartialEq)]
pub enum Said {
    Wait,
    Yes(String),
    No,
    Old,
}

pub(crate) struct All {
    pub log: Log,
    rev: u64,
    pub logins: BTreeMap<String, Login>,
    /// For the salts of names that nobody has.
    pub made_up: String,
    pub tries: Vec<Try>,
    /// Wrong passwords: when, for which name, from where.
    pub wrong: Vec<(Instant, String, IpAddr)>,
    /// The program ends, so nothing is written any more.
    pub over: bool,
    pub records: HashMap<String, Kept>,
    order: BTreeMap<u64, String>,
    pub devices: BTreeMap<String, Device>,
    /// Those that were let go, until somebody ends what still runs for them.
    left: Vec<String>,
    code: Option<Code>,
    asks: Vec<Asker>,
    /// Who asked, and when.
    asked: Vec<(IpAddr, Instant)>,
    came: Vec<Came>,
    /// The `at` of the last one that joined, or when Home started.
    last: i64,
    /// When old things were last thrown away.
    day: i64,
    /// The hashes of tokens that ended, and when: such a device still hears from this Home, and nobody else, that it was let go.
    gone: BTreeMap<String, i64>,
}

pub struct Keep {
    /// A login that `lectusplay-home password` left there.
    pub(crate) left: PathBuf,
    /// Is there when the record of its own films was written once.
    own: PathBuf,
    pub id: String,
    pub name: String,
    pub(crate) all: Mutex<All>,
    pub(crate) news: Condvar,
    /// What the shelf of the library is at.
    library: AtomicU64,
}

#[derive(Debug, PartialEq)]
pub enum Why {
    Code,
    /// Nobody has joined yet, so there is nobody to ask, and no need to.
    New,
    Many,
    /// The name, the password or the time was wrong.
    Login,
    /// Too many wrong ones: so many seconds.
    Wait(u64),
    /// Only the admin may.
    Own,
    /// The only admin stays one.
    Last,
    /// Somebody else has this name.
    Name,
    Bad,
    Full,
    Disk,
}
impl From<io::Error> for Why {
    fn from(e: io::Error) -> Why {
        eprintln!("The data cannot be written: {e}");
        Why::Disk
    }
}

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}
pub fn hash(s: &str) -> String {
    hex(&Sha256::digest(s.as_bytes()))
}
pub(crate) use login::hex;
pub(crate) fn random<const N: usize>() -> [u8; N] {
    let mut b = [0; N];
    getrandom::getrandom(&mut b).expect("no random numbers");
    b
}
/// What the rules make of a time that lies ahead.
pub fn lowered(t: i64, now: i64) -> i64 {
    if t > now + MINUTE { now } else { t.max(0) }
}
/// An app made for Jellyfin is an "app_device": 0.3.0 does not know it and leaves it out, where a "device" would be let in to everything.
fn device_line(id: &str, d: &Device) -> String {
    let what = if d.app.is_empty() { "device" } else { "app_device" };
    let mut j = map([(what, text(id)), ("name", text(&d.name)), ("kind", text(&d.kind)), ("hash", text(&d.hash)), ("who", text(&d.who)), ("seen", number(d.seen))]);
    if let (Json::Map(m), false) = (&mut j, d.app.is_empty()) {
        m.insert("app".into(), text(&d.app));
    }
    j.text() + "\n"
}

fn gone_line(hash: &str, at: i64) -> String {
    map([("gone", text(hash)), ("at", number(at))]).text() + "\n"
}

/// One household has a whole network of IPv6 addresses, and counts as one.
pub(crate) fn net_of(ip: IpAddr) -> IpAddr {
    match ip.to_canonical() {
        IpAddr::V6(a) => std::net::Ipv6Addr::from(u128::from(a) >> 64 << 64).into(),
        a => a,
    }
}

/// A name as people may see it.
pub(crate) fn tidy_name(name: &str) -> String {
    let n: String = name.trim().chars().filter(|c| !c.is_control()).take(60).collect();
    if n.is_empty() { "Device".into() } else { n }
}
pub(crate) fn good(id: &str, kind: &str) -> bool {
    id.len() == 16 && id.bytes().all(|b| b.is_ascii_hexdigit()) && matches!(kind, "tv" | "computer" | "phone" | "tablet" | "browser")
}

fn set(records: &mut HashMap<String, Kept>, order: &mut BTreeMap<u64, String>, k: String, r: Record, rev: u64) {
    if let Some(old) = records.insert(k.clone(), Kept { r, rev }) {
        order.remove(&old.rev);
    }
    order.insert(rev, k);
}

impl All {
    pub fn let_in(&mut self, id: &str, name: &str, kind: &str, who: &str) -> Result<String, Why> {
        self.let_app_in(id, name, kind, who, "")
    }
    pub fn let_app_in(&mut self, id: &str, name: &str, kind: &str, who: &str, app: &str) -> Result<String, Why> {
        let token = hex(&random::<32>());
        let d = Device { name: tidy_name(name), kind: kind.into(), who: who.into(), app: if app.is_empty() { String::new() } else { tidy_name(app) }, seen: now(), hash: hash(&token), told: now() };
        self.log.add(&device_line(id, &d))?;
        // One that only signs in again is no news.
        if !self.devices.contains_key(id) {
            self.last = now().max(self.last + 1);
            let (at, name) = (self.last, d.name.clone());
            self.came.retain(|c| c.at > at - CAME);
            self.came.push(Came { id: id.into(), name, kind: kind.into(), at });
        }
        self.devices.insert(id.into(), d);
        Ok(token)
    }

    /// Whether nobody is here yet: whoever comes first is the admin.
    pub fn is_new(&self) -> bool {
        self.devices.is_empty() && self.logins.is_empty()
    }

    /// One record of Home's own.
    pub fn put(&mut self, k: &str, v: &Json) -> io::Result<()> {
        self.put_all(&[(k.into(), v.clone())])
    }
    /// Several at once; Null is a removal.
    pub fn put_all(&mut self, l: &[(String, Json)]) -> io::Result<()> {
        let had = self.reach(l.iter().map(|x| x.0.as_str()));
        let rev = self.rev;
        let l: Vec<_> = l.iter().zip(rev + 1..).map(|((k, v), rev)| (k, Record::new(now().max(self.records.get(k).map_or(0, |x| x.r.t + 1)), v), rev)).collect();
        self.log.add(&l.iter().map(|(k, r, rev)| r.line(k, &format!(",\"r\":{rev}")) + "\n").collect::<String>())?;
        for (k, r, rev) in l {
            self.set(k.clone(), r, rev);
        }
        self.wider(had)
    }

    /// Who is an admin and which services the others may use, when one of these records says something about it.
    fn reach<'a>(&self, keys: impl Iterator<Item = &'a str>) -> Option<HashMap<String, Option<Vec<String>>>> {
        let mut keys = keys;
        keys.any(|k| ["rule|", "person|", "limit|"].iter().any(|s| k.starts_with(s))).then(|| {
            let who: HashSet<&String> = self.devices.values().filter(|d| d.app.is_empty() && !d.who.is_empty()).map(|d| &d.who).collect();
            who.into_iter().map(|w| (w.clone(), if self.is_admin(w) { None } else { Some(rights::services(self.value(&format!("limit|{w}"))).unwrap_or_else(|| vec!["*".into()])) })).collect()
        })
    }
    /// Somebody may have more than before. Their devices were never told of it, so those records count as new once more; whoever has them already changes nothing.
    fn wider(&mut self, had: Option<HashMap<String, Option<Vec<String>>>>) -> io::Result<()> {
        let Some(had) = had else { return Ok(()) };
        let now = self.reach(["rule|"].into_iter()).unwrap_or_default();
        let differs = |yes: &dyn Fn(&Option<Vec<String>>) -> bool| now.iter().any(|(w, n)| yes(n) && had.get(w).is_some_and(|h| h != n));
        let (all, some) = (differs(&|n| n.is_none()), differs(&|n| n.is_some()));
        if !all && !some {
            return Ok(());
        }
        let l: Vec<(String, Record)> = self.records.iter().filter(|(k, _)| all || k.starts_with("service|") || k.starts_with("chan|")).map(|(k, x)| (k.clone(), x.r.clone())).collect();
        let rev = self.rev;
        self.log.add(&l.iter().zip(rev + 1..).map(|((k, r), rev)| r.line(k, &format!(",\"r\":{rev}")) + "\n").collect::<String>())?;
        for ((k, r), rev) in l.into_iter().zip(rev + 1..) {
            self.set(k, r, rev);
        }
        Ok(())
    }

    pub fn value(&self, k: &str) -> Option<&str> {
        self.records.get(k)?.r.v.as_deref()
    }
    /// What an app on this device may.
    fn rights(&self, device: &str) -> Rights {
        let d = self.devices.get(device);
        let who = d.map_or(String::new(), |d| d.who.clone());
        Rights { id: device.into(), admin: d.is_some_and(|d| d.app.is_empty() && (who.is_empty() || self.is_admin(&who))), who, app: true }
    }
    /// False when it was not here.
    pub fn let_go(&mut self, id: &str) -> io::Result<bool> {
        let Some(hash) = self.devices.get(id).map(|d| d.hash.clone()) else { return Ok(false) };
        let at = now();
        self.log.add(&(map([("device", text(id))]).text() + "\n" + &gone_line(&hash, at)))?;
        self.devices.remove(id);
        self.gone.insert(hash, at);
        self.left.push(id.into());
        Ok(true)
    }

    /// The questions that nobody answered yet.
    pub(crate) fn open(&self) -> Vec<Asked> {
        self.asks
            .iter()
            .filter(|a| a.said.is_none() && a.made.elapsed() < CODE)
            .map(|a| Asked { id: a.id.clone(), name: a.device.1.clone(), kind: a.device.2.clone(), digits: a.digits.clone() })
            .collect()
    }

    fn set(&mut self, k: String, r: Record, rev: u64) {
        set(&mut self.records, &mut self.order, k, r, rev);
        self.rev = self.rev.max(rev);
    }

    fn whole(&self, id: &str) -> String {
        let mut s = map([("home", text(id)), ("rev", number(self.rev)), ("made_up", text(&self.made_up))]).text() + "\n";
        for (who, l) in &self.logins {
            s.push_str(&l.line(who));
        }
        for (id, d) in &self.devices {
            s.push_str(&device_line(id, d));
        }
        for (hash, at) in &self.gone {
            s.push_str(&gone_line(hash, *at));
        }
        for (rev, k) in &self.order {
            s.push_str(&self.records[k].r.line(k, &format!(",\"r\":{rev}")));
            s.push('\n');
        }
        s
    }

    /// Old removals, and the minutes of days long ago. The file loses them when it is written anew.
    fn forget(&mut self, now: i64) {
        self.day = now / DAY;
        let old = now - REMOVED;
        self.gone.retain(|_, at| *at > old);
        let gone: Vec<_> = self.records.iter().filter(|(k, x)| x.r.v.is_none() && x.r.t < old || is_over(k, now)).map(|(k, x)| (k.clone(), x.rev)).collect();
        for (k, rev) in gone {
            self.records.remove(&k);
            self.order.remove(&rev);
        }
    }

    fn tidy(&mut self, id: &str) -> io::Result<()> {
        self.forget(now());
        let s = self.whole(id);
        self.log.anew(&s)
    }
}

/// Whose record it is, of the kinds that nobody needs without the person.
fn own_of(k: &str) -> Option<&str> {
    let mut p = k.split('|');
    matches!(p.next()?, "hide" | "group" | "order" | "episodes" | "tracks").then(|| p.next()).flatten()
}
fn gone_from(won: &HashMap<String, Record>, a: &All, who: &str) -> bool {
    let k = format!("person|{who}");
    won.get(&k).or(a.records.get(&k).map(|x| &x.r)).is_some_and(|r| r.v.is_none())
}

/// What the file is once a copy was put back; `then` is what is in the copy. Whatever differs is newer than what devices have, so that they take it, and only what somebody changes later wins over it.
/// In the same home nobody gets a way in back that was taken away since: devices, admins, PINs and passwords are those of now.
#[allow(dead_code)]
pub(crate) fn merged(now: &Keep, then: &Keep) -> String {
    let (n, mut t) = (now.all(), then.all());
    let same = now.id == then.id;
    let admins = n.admins();
    let keys: std::collections::BTreeSet<String> = n.records.keys().chain(t.records.keys()).cloned().collect();
    let (mut rev, mut records, mut order) = (n.rev.max(t.rev), HashMap::new(), BTreeMap::new());
    for k in keys {
        let (a, b) = (n.records.get(&k), t.records.get(&k));
        let person = k.strip_prefix("person|");
        let stays = same && (k.starts_with("rule|") || k.starts_with("pin|") && a.is_some() || person.is_some_and(|w| admins.iter().any(|a| a == w)));
        let mut v = if stays { a.and_then(|x| x.r.v.clone()) } else { b.and_then(|x| x.r.v.clone()) };
        if let (true, false, Some(Json::Map(mut m))) = (same && person.is_some(), stays, v.as_deref().and_then(Json::read)) {
            m.insert("admin".into(), Json::Bool(false));
            v = Some(Json::Map(m).text());
        }
        // The one that is as it has to be stays as it is, with its number, so that nobody fetches it again.
        let (first, second) = if same { (a, b) } else { (b, a) };
        let (r, at) = match first {
            Some(x) if x.r.v == v && second.is_none_or(|y| y.r <= x.r) => (x.r.clone(), x.rev),
            _ => {
                rev += 1;
                let past = [a, b].into_iter().flatten().map(|x| (x.r.t, x.r.v == v)).max();
                (Record { t: past.map_or(0, |(t, is)| t + !is as i64), v }, rev)
            }
        };
        set(&mut records, &mut order, k, r, at);
    }
    let mut logins = t.logins.clone();
    let mut devices = n.devices.clone();
    if same {
        logins.retain(|w, l| !n.logins.iter().any(|(x, m)| x == w || login::same_name(&m.name) == login::same_name(&l.name)));
        logins.extend(n.logins.clone());
    } else {
        // The people have other numbers there. Whoever might do everything still may, all others sign in once more.
        devices.retain(|_, d| d.who.is_empty() || admins.contains(&d.who));
        devices.values_mut().for_each(|d| d.who = String::new());
        devices.extend(t.devices.clone().into_iter().filter(|(id, _)| !n.devices.contains_key(id)).collect::<Vec<_>>());
    }
    (t.records, t.order, t.rev, t.devices) = (records, order, rev, devices);
    logins.retain(|w, _| t.records.get(&format!("person|{w}")).is_some_and(|x| x.r.v.is_some()) || t.is_admin(w));
    t.logins = logins;
    if same {
        t.made_up.clone_from(&n.made_up);
        t.gone.clone_from(&n.gone);
    }
    t.whole(&then.id)
}

impl Keep {
    pub fn open(dir: &Path, name: &str) -> io::Result<Keep> {
        let mut b = std::fs::DirBuilder::new();
        b.recursive(true);
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut b, 0o700);
        b.create(dir)?;
        #[cfg(unix)]
        let _ = std::fs::set_permissions(dir, std::os::unix::fs::PermissionsExt::from_mode(0o700));
        let (mut logins, mut devices, mut id, mut made_up) = (BTreeMap::new(), BTreeMap::new(), String::new(), String::new());
        let (mut records, mut order, mut last, mut gone) = (HashMap::new(), BTreeMap::new(), 0, BTreeMap::new());
        // One line after the other: all of them as trees would take many times what stays.
        let log = Log::each(&dir.join("home.jsonl"), &mut |l| {
            if let Some((k, r)) = Record::of(&l) {
                if let Some(rev) = l.int("r") {
                    set(&mut records, &mut order, k, r, rev as u64);
                    last = last.max(rev as u64);
                }
            } else if let Some(d) = ["device", "app_device"].iter().map(|k| l.str(k)).find(|d| !d.is_empty()) {
                let d = d.to_string();
                if l.str("hash").is_empty() {
                    devices.remove(&d);
                } else {
                    let seen = l.int("seen").unwrap_or(0);
                    devices
                        .insert(d, Device { name: l.str("name").into(), kind: l.str("kind").into(), who: l.str("who").into(), app: l.str("app").into(), seen, hash: l.str("hash").into(), told: seen });
                }
            } else if !l.str("login").is_empty() {
                match Login::of(&l) {
                    Some(x) => logins.insert(l.str("login").into(), x),
                    None => logins.remove(l.str("login")),
                };
            } else if !l.str("gone").is_empty() {
                gone.insert(l.str("gone").to_string(), l.int("at").unwrap_or(0));
            } else if !l.str("home").is_empty() {
                made_up = l.str("made_up").into();
                id = l.str("home").into();
                last = last.max(l.int("rev").unwrap_or(0) as u64);
            }
        })?;
        let mut a = All {
            log,
            rev: last,
            records,
            order,
            logins,
            made_up,
            tries: vec![],
            wrong: vec![],
            over: false,
            devices,
            left: vec![],
            code: None,
            asks: vec![],
            asked: vec![],
            came: vec![],
            last: now(),
            day: 0,
            gone,
        };
        if id.is_empty() {
            id = hex(&random::<8>());
        }
        if a.made_up.is_empty() {
            a.made_up = hex(&random::<16>());
        }
        // Whoever is no longer among the people has no device either.
        let left: Vec<String> = a.devices.iter().filter(|(_, d)| a.records.get(&format!("person|{}", d.who)).is_some_and(|x| x.r.v.is_none()) && !a.is_admin(&d.who)).map(|x| x.0.clone()).collect();
        for id in left {
            if let Some(d) = a.devices.remove(&id) {
                a.gone.insert(d.hash, now());
            }
        }
        a.tidy(&id)?;
        Ok(Keep { left: dir.join(LEFT), own: dir.join(OWN), id, name: name.into(), all: Mutex::new(a), news: Condvar::new(), library: AtomicU64::new(0) })
    }

    pub(crate) fn all(&self) -> MutexGuard<'_, All> {
        // What is in it was changed only after it was written, so it is whole even when a thread fell over.
        self.all.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn devices(&self) -> Vec<(String, Device)> {
        self.all().devices.iter().map(|(k, d)| (k.clone(), d.clone())).collect()
    }

    /// The first one needs neither code nor key.
    #[cfg(test)]
    pub fn join(&self, code: &str, key: &str, id: &str, name: &str, kind: &str) -> Result<String, Why> {
        self.join_from(None, code, key, id, name, kind)
    }
    /// `away` is where it comes from, when that is not the home. Wrong codes from there never end the code for those at home.
    pub fn join_from(&self, away: Option<IpAddr>, code: &str, key: &str, id: &str, name: &str, kind: &str) -> Result<String, Why> {
        if !good(id, kind) {
            return Err(Why::Bad);
        }
        let mut a = self.all();
        if !a.is_new() {
            let c = a.code.as_mut().filter(|c| c.made.elapsed() < CODE).ok_or(Why::Code)?;
            if !key.is_empty() {
                // Nobody guesses it, so a wrong one is an old one, and ends nothing.
                if hash(&c.key) != hash(key) {
                    return Err(Why::Code);
                }
            } else if away.is_some_and(|ip| c.away.len() >= WRONG_AWAY || c.away.iter().filter(|x| **x == net_of(ip)).count() >= WRONG) {
                return Err(Why::Code);
            } else if c.digits != code.chars().filter(|c| !c.is_whitespace()).collect::<String>() {
                if let Some(ip) = away {
                    c.away.push(net_of(ip));
                    return Err(Why::Code);
                }
                c.wrong += 1;
                if c.wrong >= WRONG {
                    a.code = None;
                }
                return Err(Why::Code);
            }
        }
        let token = a.let_in(id, name, kind, "")?;
        a.code = None;
        self.news.notify_all(); // the token it had before is over
        Ok(token)
    }

    /// A new device asks to be let in: the name of the question, the secret for the answer, and two digits to compare.
    pub fn ask(&self, from: IpAddr, id: &str, name: &str, kind: &str) -> Result<(String, String, String), Why> {
        if !good(id, kind) {
            return Err(Why::Bad);
        }
        let mut a = self.all();
        if a.is_new() {
            return Err(Why::New);
        }
        a.asked.retain(|x| x.1.elapsed() < HOUR);
        // Answered ones stay until their time is over, for the device to hear it. The same device asks only once.
        a.asks.retain(|x| x.made.elapsed() < CODE && x.device.0 != id);
        if a.asks.iter().filter(|x| x.said.is_none()).count() >= ASKS || a.asked.iter().filter(|x| x.0 == from).count() >= ASKS_HOUR {
            return Err(Why::Many);
        }
        let digits = loop {
            let d = format!("{}", 10 + random::<1>()[0] % 90);
            if !a.asks.iter().any(|x| x.digits == d) {
                break d;
            }
        };
        let (ask, secret) = (hex(&random::<8>()), hex(&random::<16>()));
        a.asked.push((from, Instant::now()));
        a.asks.push(Asker { id: ask.clone(), secret: secret.clone(), device: (id.into(), tidy_name(name), kind.into()), digits: digits.clone(), made: Instant::now(), said: None });
        self.news.notify_all();
        Ok((ask, secret, digits))
    }

    pub fn asked(&self, ask: &str) -> Option<Asked> {
        self.all().open().into_iter().find(|a| a.id == ask)
    }

    /// False when the question is no longer open.
    pub fn answer(&self, ask: &str, ok: bool) -> bool {
        let mut a = self.all();
        let open = a.asks.iter_mut().find(|a| a.id == ask && a.said.is_none() && a.made.elapsed() < CODE);
        let is = open.is_some();
        if let Some(x) = open {
            x.said = Some(ok);
            self.news.notify_all();
        }
        is
    }

    /// What was answered, for the device that asked. It joins at that moment, and gets its token once.
    pub fn heard(&self, ask: &str, secret: &str, most: Duration) -> Result<Said, Why> {
        let end = Instant::now() + most;
        let mut a = self.all();
        loop {
            let Some(at) = a.asks.iter().position(|x| x.id == ask && hash(&x.secret) == hash(secret)) else { return Ok(Said::Old) };
            let left = end.saturating_duration_since(Instant::now());
            match a.asks[at].said {
                Some(false) => return Ok(Said::No),
                _ if a.asks[at].made.elapsed() >= CODE => return Ok(Said::Old),
                Some(true) => {
                    let (id, name, kind) = a.asks[at].device.clone();
                    let token = a.let_in(&id, &name, &kind, "")?;
                    a.asks.remove(at);
                    self.news.notify_all();
                    return Ok(Said::Yes(token));
                }
                None if left.is_zero() || a.over => return Ok(Said::Wait),
                None => a = self.news.wait_timeout(a, left).unwrap_or_else(|e| e.into_inner()).0,
            }
        }
    }

    /// Who has this token. It counts as a sign of life.
    pub fn who(&self, token: &str) -> Option<String> {
        self.device_of(token).filter(|(_, d)| d.app.is_empty()).map(|x| x.0)
    }
    /// The same with all that is known of it, also for an app made for Jellyfin.
    pub fn device_of(&self, token: &str) -> Option<(String, Device)> {
        if token.len() != 64 {
            return None;
        }
        let h = hash(token);
        let mut a = self.all();
        let (id, d) = a.devices.iter_mut().find(|x| x.1.hash == h)?;
        let id = id.clone();
        d.seen = now();
        if d.seen - d.told > 60 * MINUTE {
            d.told = d.seen;
            let l = device_line(&id, d);
            let d = d.clone();
            let _ = a.log.add(&l);
            return Some((id, d));
        }
        Some((id, d.clone()))
    }

    /// Six digits to type, and a key for a QR code. The first of the two that is used ends both.
    pub fn code(&self) -> (String, String) {
        // Whole multiples only, so that every code is as likely.
        let n = loop {
            let n = u32::from_be_bytes(random());
            if n < 4_294_000_000 {
                break n % 1_000_000;
            }
        };
        let digits = format!("{n:06}");
        let key = hex(&random::<16>());
        self.all().code = Some(Code { digits: digits.clone(), key: key.clone(), made: Instant::now(), wrong: 0, away: vec![] });
        (digits, key)
    }

    pub fn let_go(&self, id: &str) -> Result<bool, Why> {
        let was = self.all().let_go(id)?;
        self.news.notify_all();
        Ok(was)
    }

    /// Of every token there is, and of those that ended, for the proof that this is Home (away/).
    pub(crate) fn hashes(&self) -> Vec<String> {
        let a = self.all();
        a.devices.values().map(|d| &d.hash).chain(a.gone.keys()).cloned().collect()
    }
    /// Those who wait look again whether there is something for them.
    pub(crate) fn tell(&self) {
        let _a = self.all();
        self.news.notify_all();
    }

    // ---- for the web app (watch/)

    /// A browser that signed in has a cookie in place of its token, which ends here. The cookie is made of this new hash, so letting the browser go ends it too.
    #[allow(dead_code)]
    pub(crate) fn swap(&self, id: &str) -> Result<String, Why> {
        let mut a = self.all();
        let mut d = a.devices.get(id).ok_or(Why::Bad)?.clone();
        d.hash = hash(&hex(&random::<32>()));
        a.log.add(&device_line(id, &d))?;
        let h = d.hash.clone();
        a.devices.insert(id.into(), d);
        Ok(h)
    }
    /// The hash of a device, and who signed in on it. It counts as a sign of life.
    #[allow(dead_code)]
    pub(crate) fn browser(&self, id: &str) -> Option<(String, String)> {
        let mut a = self.all();
        let d = a.devices.get_mut(id)?;
        d.seen = now();
        Some((d.hash.clone(), d.who.clone()))
    }
    /// Records that Home writes itself, for apps that do not know them.
    #[allow(dead_code)]
    pub(crate) fn write(&self, l: &[(String, Json)]) -> Result<(), Why> {
        let mut a = self.all();
        if a.over || a.records.len() + l.len() > RECORDS {
            return Err(Why::Full);
        }
        a.put_all(l)?;
        if a.log.long() {
            let _ = a.tidy(&self.id);
        }
        self.news.notify_all();
        Ok(())
    }
    /// The devices that were let go since this was asked.
    #[allow(dead_code)]
    pub(crate) fn left(&self) -> Vec<String> {
        std::mem::take(&mut self.all().left)
    }
    /// Who signed in on a device; nobody when it is of the whole home.
    pub(crate) fn owner(&self, device: &str) -> String {
        self.all().devices.get(device).map_or(String::new(), |d| d.who.clone())
    }
    /// Whether this device is the admin's, or of the whole home as it joined with a code.
    pub(crate) fn rules(&self, device: &str) -> bool {
        self.all().rights(device).admin
    }
    /// Home's own films as a service, so that every device gets them by itself. Written once and never again: whoever removed them or switched them off meant it, also when the removal is forgotten.
    #[allow(dead_code)]
    pub(crate) fn own_films(&self) -> Result<(), Why> {
        let mut a = self.all();
        if a.over || self.own.exists() {
            return Ok(());
        }
        let k = format!("service|{}", &hash(&format!("folder\n{}", self.id))[..16]);
        if !a.records.contains_key(&k) {
            // As the app writes it, so that no device has to write it anew.
            let empty = |k| (k, text(""));
            let v =
                map([("addresses", Json::List(vec![])), ("name", text(&self.name)), ("on", Json::Bool(true)), ("type", text("folder")), empty("guide"), empty("pass"), empty("url"), empty("user")]);
            a.put(&k, &v)?;
            self.news.notify_all();
        }
        Ok(std::fs::write(&self.own, "")?)
    }
    /// The library has a new shelf.
    #[allow(dead_code)]
    pub(crate) fn library_is(&self, rev: u64) {
        let _a = self.all();
        self.library.store(rev, Ordering::SeqCst);
        self.news.notify_all();
    }
    #[allow(dead_code)]
    pub(crate) fn admin(&self) -> String {
        self.all().admin()
    }
    #[allow(dead_code)]
    pub(crate) fn is_admin(&self, who: &str) -> bool {
        self.all().is_admin(who)
    }
    /// Whether there is such a person; of a home where nobody was named yet the first one.
    #[allow(dead_code)]
    pub(crate) fn is_here(&self, who: &str) -> bool {
        let a = self.all();
        a.is_here(who) || who == a.admin()
    }
    pub(crate) fn admins(&self) -> Vec<String> {
        self.all().admins()
    }
    #[allow(dead_code)]
    pub(crate) fn value(&self, k: &str) -> Option<String> {
        self.all().records.get(k)?.r.v.clone()
    }
    /// What is newer than `since`, with its time; gives how far that is.
    #[allow(dead_code)]
    pub(crate) fn newer(&self, since: u64, give: &mut dyn FnMut(&str, i64, Option<&str>)) -> u64 {
        let a = self.all();
        if since < a.rev {
            for k in a.order.range(since + 1..).map(|x| x.1) {
                let r = &a.records[k].r;
                give(k, r.t, r.v.as_deref());
            }
        }
        a.rev
    }
    /// As `wait`, for a browser, which has no token. It ends at once when `over`; whoever changes that calls `tell`.
    #[allow(dead_code)]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn wait_for(&self, id: &str, since: u64, known: &[String], came: i64, library: Option<u64>, most: Duration, over: &dyn Fn() -> bool) -> Option<News> {
        let known: Vec<&str> = known.iter().map(|s| s.as_str()).collect();
        self.waits(since, &known, Some(came), library, most, &|a| a.devices.contains_key(id).then(|| id.into()), over)
    }

    /// Comes back when something is newer, or after so long; false when Home ends.
    #[allow(dead_code)]
    pub(crate) fn waits_for(&self, since: u64, most: Duration) -> bool {
        let a = self.all();
        let a = self.news.wait_timeout_while(a, most, |a| a.rev == since && !a.over).unwrap_or_else(|e| e.into_inner()).0;
        !a.over
    }
    /// Comes back when `new` says so, or after so long. Quick, as everybody is held meanwhile; whoever changes it calls `tell`.
    #[allow(dead_code)]
    pub(crate) fn wait_until(&self, most: Duration, new: &dyn Fn() -> bool) {
        let a = self.all();
        let _ = self.news.wait_timeout_while(a, most, |a| !a.over && !new());
    }
    /// Records with a time of their own, from another server; the newer one wins, as with those of a device.
    #[allow(dead_code)]
    pub(crate) fn bring(&self, l: Vec<(String, Record)>) -> Result<(), Why> {
        let mut a = self.all();
        if a.over {
            return Err(Why::Disk);
        }
        self.take(&mut a, l, now()).map(drop)
    }
    /// What there is of a record, a removal without a value.
    #[allow(dead_code)]
    pub(crate) fn kept(&self, k: &str) -> Option<(i64, Option<String>)> {
        self.all().records.get(k).map(|x| (x.r.t, x.r.v.clone()))
    }
    /// The number everything was at before, what was taken as it came, and what the device has to take back: it was lowered, or something else is better.
    #[allow(clippy::type_complexity)]
    fn take(&self, a: &mut All, new: Vec<(String, Record)>, now: i64) -> Result<(u64, HashSet<String>, HashSet<String>), Why> {
        if a.day != now / DAY {
            a.forget(now);
        }
        if new.len() > MOST {
            return Err(Why::Bad);
        }
        let had = a.reach(new.iter().map(|x| x.0.as_str()));
        let mut lines = String::new();
        let mut won: HashMap<String, Record> = HashMap::new();
        let mut back: HashSet<String> = HashSet::new();
        // Who is an admin only Home writes (`set_admin`), and there is always one.
        let mut new = new;
        let no: Vec<String> = new.iter().filter(|(k, r)| k.starts_with("rule|") || a.is_last(k, r, &new)).map(|x| x.0.clone()).collect();
        if !no.is_empty() {
            new.retain(|x| !no.contains(&x.0));
            back.extend(no.into_iter().filter(|k| a.records.contains_key(k)));
        }
        for (k, r) in new {
            let low = Record { t: lowered(r.t, now), v: r.v.clone() };
            match won.get(&k).or(a.records.get(&k).map(|x| &x.r)) {
                Some(have) if *have >= low => {
                    if *have != r {
                        back.insert(k);
                    }
                }
                _ => {
                    if low.t != r.t {
                        back.insert(k.clone());
                    } else {
                        back.remove(&k);
                    }
                    won.insert(k, low);
                }
            }
        }
        if a.records.len() + won.len() > RECORDS {
            return Err(Why::Full);
        }
        // What a person made of the channels goes away with them, also what a device brings later.
        let left: HashSet<String> = won.keys().chain(a.records.keys()).filter_map(|k| k.strip_prefix("person|")).filter(|w| gone_from(&won, a, w)).map(String::from).collect();
        if !left.is_empty() {
            let new = won.iter();
            let l: Vec<(String, i64)> = new
                .chain(a.records.iter().filter(|x| !won.contains_key(x.0)).map(|(k, x)| (k, &x.r)))
                .filter(|(k, r)| r.v.is_some() && own_of(k).is_some_and(|w| left.contains(w)))
                .map(|(k, r)| (k.clone(), r.t))
                .collect();
            for (k, t) in l {
                back.insert(k.clone());
                won.insert(k, Record { t: now.max(t + 1), v: None });
            }
        }
        let rev = a.rev;
        let won: Vec<_> = won.into_iter().zip(rev + 1..).collect();
        for ((k, r), rev) in &won {
            lines.push_str(&r.line(k, &format!(",\"r\":{rev}")));
            lines.push('\n');
        }
        a.log.add(&lines)?;
        let mut mine = HashSet::new();
        let mut gone = vec![];
        for ((k, r), rev) in won {
            if let (Some(who), None) = (k.strip_prefix("person|"), &r.v) {
                gone.push(who.to_string());
            }
            if !back.contains(&k) {
                mine.insert(k.clone());
            }
            a.set(k, r, rev);
        }
        // Whoever is no longer among the people cannot sign in any more.
        for who in gone {
            a.gone(&who)?;
        }
        a.wider(had)?;
        if a.rev > rev {
            self.news.notify_all();
        }
        if a.log.long() {
            // It is all in the old file too, so this may fail.
            let _ = a.tidy(&self.id);
        }
        Ok((rev, mine, back))
    }
    /// Takes what a device brings and gives what is newer than `since`, as the text of the answer.
    pub fn sync(&self, since: u64, set: &[Json]) -> Result<String, Why> {
        self.sync_of(None, since, set)
    }
    /// The same for a device, which gets and changes what is its business (rights.rs). What it may not change is no error: it hears how it really is.
    pub fn sync_of(&self, device: Option<&str>, since: u64, set: &[Json]) -> Result<String, Why> {
        let now = now();
        let mut new = vec![];
        for x in set {
            let (k, r) = Record::of(x).ok_or(Why::Bad)?;
            if k.is_empty() || k.len() > 1024 || r.v.as_ref().is_some_and(|v| v.len() > 64 << 10 || !v.starts_with('{')) {
                return Err(Why::Bad);
            }
            if !is_over(&k, now) {
                new.push((k, r));
            }
        }
        let mut a = self.all();
        // It ends, maybe for a copy that is put back: the device brings it again.
        if a.over && !new.is_empty() {
            return Err(Why::Disk);
        }
        let r = device.map_or(Rights { id: String::new(), who: String::new(), admin: true, app: true }, |d| a.rights(d));
        let (mut may, mut other, mut no) = (vec![], vec![], vec![]);
        for (k, x) in new {
            match rights::brought(&r, &k, x.v.as_deref(), a.value(&k)) {
                Some(v) => {
                    if v != x.v {
                        other.push(k.clone());
                    }
                    may.push((k, Record { t: x.t, v }));
                }
                None => no.push((k, x.t)),
            }
        }
        let (rev, mine, mut back) = self.take(&mut a, may, now)?;
        back.extend(other);
        // Without a record of it Home says that there is none.
        let none: Vec<(String, i64)> = no.iter().filter(|(k, _)| !a.records.contains_key(k) && rights::denies(k)).cloned().collect();
        back.extend(no.into_iter().map(|x| x.0).filter(|k| a.records.contains_key(k)));
        let limit = a.value(&format!("limit|{}", r.who)).map(String::from);
        let since = if since > rev { 0 } else { since };
        let (mut out, mut n, mut upto, mut more) = (String::new(), 0, a.rev, false);
        let mut give = |k: &str, r: &Record| {
            if n > 0 {
                out.push(',');
            }
            n += 1;
            out.push_str(&r.line(k, ""));
            n < MOST && out.len() < BYTES
        };
        let seen = |k: &str| {
            let x = &a.records.get(k)?.r;
            match rights::sees(&r, k, limit.as_deref()) {
                Sees::Nothing => None,
                Sees::Mark if x.v.is_some() => Some(Record { t: (x.t - 1).max(0), v: Some(rights::mark()) }), // the real one is newer, should this device ever get it
                _ => Some(x.clone()),
            }
        };
        let mut before = since;
        for (&at, k) in a.order.range(since + 1..) {
            let x = if mine.contains(k) && !back.contains(k) { None } else { seen(k) };
            let Some(x) = x else {
                before = at;
                continue;
            };
            if more {
                upto = before;
                break;
            }
            back.remove(k);
            more = !give(k, &x);
            before = at;
        }
        more = upto != a.rev;
        for k in &back {
            if let Some(x) = seen(k) {
                give(k, &x);
            }
        }
        for (k, t) in none {
            give(&k, &Record { t, v: None });
        }
        Ok(format!("{{\"rev\":{upto},\"now\":{now}{},\"set\":[{out}]}}", if more { ",\"more\":true" } else { "" }))
    }

    /// Comes back when something is newer, when the open questions are not those that are `known`, or when the time is over; with nothing when the device is let go meanwhile.
    #[cfg(test)]
    pub fn wait(&self, since: u64, known: &[&str], came: Option<i64>, library: Option<u64>, token: &str, most: Duration) -> Option<News> {
        self.wait_or(since, known, came, library, token, most, &|| false)
    }
    /// The same, and it comes back when there is something `more`; whoever changes that calls `tell`.
    #[allow(clippy::too_many_arguments)]
    pub fn wait_or(&self, since: u64, known: &[&str], came: Option<i64>, library: Option<u64>, token: &str, most: Duration, more: &dyn Fn() -> bool) -> Option<News> {
        let h = hash(token);
        self.waits(since, known, came, library, most, &|a| a.devices.iter().find(|(_, d)| d.hash == h).map(|(id, _)| id.clone()), more)
    }
    /// `me` gives the id of the device that waits, as long as it has joined.
    #[allow(clippy::too_many_arguments)]
    fn waits(&self, since: u64, known: &[&str], came: Option<i64>, library: Option<u64>, most: Duration, me: &dyn Fn(&All) -> Option<String>, over: &dyn Fn() -> bool) -> Option<News> {
        let end = Instant::now() + most;
        let mut a = self.all();
        // Without a number of its own a device hears of those that join from now on. A clock may also have been put back.
        let from = came.filter(|n| (1..=a.last).contains(n)).unwrap_or(a.last);
        loop {
            let me = me(&a)?;
            let left = end.saturating_duration_since(Instant::now());
            // Only who may let somebody in hears of it.
            let asks = if a.rights(&me).admin { a.open() } else { vec![] };
            let same = asks.len() == known.len() && asks.iter().all(|x| known.contains(&x.id.as_str()));
            let new = from.max(now() - CAME);
            let others: Vec<Came> = if came.is_some() { a.came.iter().filter(|c| c.at > new && c.id != me && a.devices.contains_key(&c.id)).cloned().collect() } else { vec![] };
            let shelf = self.library.load(Ordering::SeqCst);
            if a.rev != since || !same || !others.is_empty() || library.is_some_and(|l| l != shelf) || left.is_zero() || a.over || over() {
                return Some(News { rev: a.rev, asks, came: others, last: a.last, library: shelf });
            }
            a = self.news.wait_timeout(a, left).unwrap_or_else(|e| e.into_inner()).0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn dir(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("lp-home-{n}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }
    fn set(k: &str, t: i64, v: &str) -> Json {
        Json::read(&format!("{{\"k\":\"{k}\",\"t\":{t},\"v\":{v}}}")).unwrap()
    }
    fn sync(h: &Keep, since: u64, l: &[Json]) -> Json {
        Json::read(&h.sync(since, l).unwrap()).unwrap()
    }
    fn got(j: &Json) -> Vec<String> {
        j.list("set").iter().map(|x| x.text()).collect()
    }
    const ID: &str = "00112233aabbccdd";
    const ID2: &str = "00112233aabbccde";

    #[test]
    fn codes() {
        let d = dir("codes");
        let h = Keep::open(&d, "x").unwrap();
        assert_eq!(h.join("", "", "short", "TV", "tv"), Err(Why::Bad));
        assert_eq!(h.join("", "", ID, "TV", "fridge"), Err(Why::Bad));
        let one = h.join("", "", ID, "TV", "tv").unwrap();
        assert_eq!(h.who(&one).as_deref(), Some(ID));
        assert_eq!(h.who(&"0".repeat(64)), None);
        assert_eq!(h.join("", "", ID2, "Mac", "computer"), Err(Why::Code));
        let c = h.code().0;
        assert_eq!(c.len(), 6);
        let two = h.join(&format!("{} {}", &c[..3], &c[3..]), "", ID2, " Mac\n", "computer").unwrap();
        assert_eq!(h.devices()[1].1.name, "Mac");
        assert_eq!(h.join(&c, "", "ffffffffffffffff", "x", "phone"), Err(Why::Code), "one use");
        let c = h.code().0;
        let wrong = if c == "000000" { "000001" } else { "000000" };
        for _ in 0..5 {
            assert_eq!(h.join(wrong, "", "ffffffffffffffff", "x", "phone"), Err(Why::Code));
        }
        assert_eq!(h.join(&c, "", "ffffffffffffffff", "x", "phone"), Err(Why::Code), "five wrong ones end it");
        let file = std::fs::read_to_string(d.join("home.jsonl")).unwrap();
        assert!(!file.contains(&one) && !file.contains(&two));
        // Its token still counts after a new start, and no longer once it is let go.
        let h = Keep::open(&d, "x").unwrap();
        assert_eq!(h.who(&two).as_deref(), Some(ID2));
        assert!(h.let_go(ID2).unwrap() && !h.let_go(ID2).unwrap());
        assert_eq!(h.who(&two), None);
        assert_eq!(Keep::open(&d, "x").unwrap().devices().len(), 1);
        #[cfg(unix)]
        assert_eq!(std::os::unix::fs::MetadataExt::mode(&std::fs::metadata(&d).unwrap()) & 0o777, 0o700);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn the_later_one_wins_and_all_get_it() {
        let d = dir("sync");
        let h = Keep::open(&d, "x").unwrap();
        let a = sync(&h, 0, &[set("a", 5, "{\"p\":1}"), set("b", 5, "{}")]);
        assert_eq!((a.int("rev"), got(&a).len()), (Some(2), 0), "nothing it brought itself");
        let b = sync(&h, 0, &[set("a", 4, "{\"p\":9}"), set("c", 5, "{}")]);
        assert!(got(&b).contains(&"{\"k\":\"a\",\"t\":5,\"v\":{\"p\":1}}".to_string()) && got(&b).len() == 2);
        let a = sync(&h, 2, &[]);
        assert_eq!(got(&a), ["{\"k\":\"c\",\"t\":5,\"v\":{}}"]);
        // The same again is no news.
        assert_eq!(sync(&h, 3, &[set("a", 5, "{\"p\":1}")]).int("rev"), Some(3));
        // A removal, and something old that comes late.
        sync(&h, 3, &[set("a", 9, "null")]);
        let l = sync(&h, 3, &[set("a", 8, "{\"p\":3}")]);
        assert_eq!(got(&l), ["{\"k\":\"a\",\"t\":9,\"v\":null}"]);
        // It lost to something the device should have had: it gets it once more.
        assert_eq!(got(&sync(&h, 4, &[set("a", 8, "{\"p\":3}")])).len(), 1);
        // Home never was that far.
        assert_eq!(got(&sync(&h, 99, &[])).len(), 3);
        for bad in ["{\"k\":\"\",\"t\":1,\"v\":{}}", "{\"k\":\"a\",\"v\":{}}", "{\"k\":\"a\",\"t\":1,\"v\":3}", "{\"k\":\"a\",\"t\":1}"] {
            assert_eq!(h.sync(0, &[Json::read(bad).unwrap()]), Err(Why::Bad), "{bad}");
        }
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn minutes_of_long_ago_go() {
        let d = dir("minutes");
        // 2020-01-01 is long ago, and 9999-01-01 is not.
        let (old, new) = ("used|7|2020-01-01|0123456789abcdef", "used|7|9999-01-01|0123456789abcdef");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(
            d.join("home.jsonl"),
            format!("{{\"home\":\"0123456789abcdef\",\"rev\":2}}\n{{\"k\":\"{old}\",\"r\":1,\"t\":5,\"v\":{{\"min\":1}}}}\n{{\"k\":\"{new}\",\"r\":2,\"t\":5,\"v\":{{\"min\":2}}}}\n"),
        )
        .unwrap();
        let h = Keep::open(&d, "x").unwrap();
        assert_eq!(got(&sync(&h, 0, &[])).len(), 1);
        // Brought by a device that was away for long, it is taken without a word and not kept.
        let j = sync(&h, 0, &[set("more|7|2020-01-02", 5, "{\"min\":3}"), set("limit|7", 5, "{\"age\":12}")]);
        assert_eq!(j.int("rev"), Some(3));
        assert_eq!(h.all().records.len(), 2);
        // On another day what has become old goes while it runs.
        h.all().set(old.into(), Record::new(5, &Json::read("{\"min\":1}").unwrap()), 9);
        h.all().day = 0;
        sync(&h, 0, &[]);
        assert_eq!(h.all().records.len(), 2);
    }

    #[test]
    fn a_clock_that_is_ahead() {
        let d = dir("ahead");
        let h = Keep::open(&d, "x").unwrap();
        let far = now() + 3_600_000;
        let a = sync(&h, 0, &[set("a", far, "{}")]);
        let t = a.list("set")[0].int("t").unwrap();
        assert!(t <= now() && t > now() - 5000, "given back with the time of Home");
        let e = Json::read(include_str!("../tests/vectors.json")).unwrap();
        for x in e.list("lowered") {
            assert_eq!(Some(lowered(x.int("t").unwrap(), x.int("now").unwrap())), x.int("kept"));
        }
        for x in e.list("sid") {
            assert_eq!(hash(x.str("of"))[..16], *x.str("sid"));
        }
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn five_thousand_come_in_parts_and_stay() {
        let d = dir("many");
        let h = Keep::open(&d, "x").unwrap();
        let l: Vec<_> = (0..5000).map(|i| set(&format!("seen|0|s:1:{i}"), 1000 + i, &format!("{{\"pos\":{i}}}"))).collect();
        assert_eq!(h.sync(0, &l), Err(Why::Bad), "too many at once");
        for p in l.chunks(MOST) {
            sync(&h, 0, p);
        }
        let all = |h: &Keep, bring: &[Json]| {
            let (mut since, mut n, mut calls) = (0, HashSet::new(), 0);
            loop {
                let a = sync(h, since, if calls == 0 { bring } else { &[] });
                n.extend(a.list("set").iter().map(|x| x.str("k").to_string()));
                since = a.int("rev").unwrap() as u64;
                calls += 1;
                if !a.yes("more") {
                    return (n.len(), calls, since);
                }
            }
        };
        assert_eq!(all(&h, &[]), (5000, 3, 5000));
        let (n, calls, rev) = all(&h, &[set("mine", 7, "{}")]);
        assert!(n >= 5000 && calls == 3 && rev == 5001);
        // Progress again and again does not make the file grow for ever.
        for i in 0..30_000 {
            let mut a = h.all();
            let r = Record { t: 9000 + i, v: Some("{\"pos\":1}".into()) };
            let rev = a.rev + 1;
            let line = r.line("seen|0|s:1:1", &format!(",\"r\":{rev}")) + "\n";
            // Without the wait for the disk.
            a.set("seen|0|s:1:1".into(), r, rev);
            if i % 1000 == 0 {
                a.log.add(&line.repeat(1000)).unwrap();
                if a.log.long() {
                    a.tidy(&h.id).unwrap();
                }
            }
        }
        let size = std::fs::metadata(d.join("home.jsonl")).unwrap().len();
        assert!(size < 3 << 20, "{size}");
        drop(h);
        let h = Keep::open(&d, "x").unwrap();
        assert_eq!(all(&h, &[]).0, 5001);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn after_a_power_failure() {
        let d = dir("power");
        let h = Keep::open(&d, "x").unwrap();
        let t = h.join("", "", ID, "TV", "tv").unwrap();
        sync(&h, 0, &[set("a", 1, "{}")]);
        sync(&h, 0, &[set("b", 1, "{}")]);
        let id = h.id.clone();
        drop(h);
        let f = d.join("home.jsonl");
        let mut b = std::fs::read(&f).unwrap();
        b.truncate(b.len() - 9);
        std::fs::write(&f, &b).unwrap();
        std::fs::write(d.join("home.part"), "half").unwrap();
        let h = Keep::open(&d, "x").unwrap();
        assert_eq!((h.id.clone(), h.who(&t).as_deref()), (id, Some(ID)));
        assert_eq!(got(&sync(&h, 0, &[])).len(), 1);
        assert_eq!(sync(&h, 0, &[set("b", 1, "{}")]).int("rev"), Some(2));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn waiting() {
        let d = dir("wait");
        let h = Keep::open(&d, "x").unwrap();
        let t = h.join("", "", ID, "TV", "tv").unwrap();
        assert_eq!(h.wait(0, &[], None, None, &t, Duration::from_millis(30)).map(|w| w.rev), Some(0));
        std::thread::scope(|s| {
            let w = s.spawn(|| h.wait(0, &[], None, None, &t, Duration::from_secs(20)).map(|w| w.rev));
            std::thread::sleep(Duration::from_millis(50));
            sync(&h, 0, &[set("a", 1, "{}")]);
            assert_eq!(w.join().unwrap(), Some(1));
            let w = s.spawn(|| h.wait(1, &[], None, None, &t, Duration::from_secs(20)).map(|w| w.rev));
            std::thread::sleep(Duration::from_millis(50));
            h.let_go(ID).unwrap();
            assert_eq!(w.join().unwrap(), None);
        });
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_key_instead_of_digits() {
        let d = dir("key");
        let h = Keep::open(&d, "x").unwrap();
        h.join("", "", ID, "TV", "tv").unwrap();
        let (digits, key) = h.code();
        assert_eq!(key.len(), 32);
        for _ in 0..9 {
            assert_eq!(h.join("", &"0".repeat(32), ID2, "Phone", "phone"), Err(Why::Code));
        }
        h.join("", &key, ID2, "Phone", "phone").unwrap();
        assert_eq!(h.join("", &key, ID2, "Phone", "phone"), Err(Why::Code), "one use");
        assert_eq!(h.join(&digits, "", ID2, "Phone", "phone"), Err(Why::Code), "and the digits go with it");
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn asking_to_be_let_in() {
        let d = dir("ask");
        let h = Keep::open(&d, "x").unwrap();
        let ip: IpAddr = "192.168.1.7".parse().unwrap();
        let none = Duration::ZERO;
        assert_eq!(h.ask(ip, ID2, "Mac", "computer"), Err(Why::New));
        let t = h.join("", "", ID, "TV", "tv").unwrap();
        assert_eq!(h.ask(ip, "x", "Mac", "computer"), Err(Why::Bad));
        std::thread::scope(|s| {
            // It appears where somebody waits, and the one who asked hears the answer.
            let w = s.spawn(|| h.wait(0, &[], None, None, &t, Duration::from_secs(20)).unwrap().asks);
            std::thread::sleep(Duration::from_millis(50));
            let (ask, secret, digits) = h.ask(ip, ID2, "Mac\u{7}", "computer").unwrap();
            let seen = w.join().unwrap();
            assert_eq!((seen.len(), seen[0].id.as_str(), seen[0].name.as_str(), seen[0].kind.as_str(), seen[0].digits.as_str()), (1, ask.as_str(), "Mac", "computer", digits.as_str()));
            assert!(digits.len() == 2);
            assert_eq!(h.wait(0, &[&ask], None, None, &t, Duration::from_millis(20)).unwrap().asks.len(), 1, "what is known is no news");
            assert_eq!(h.heard(&ask, &secret, none), Ok(Said::Wait));
            assert_eq!(h.heard(&ask, "wrong", none), Ok(Said::Old));
            assert_eq!(h.devices().len(), 1);
            let (h, t, a2, a3, s2) = (&h, &t, ask.clone(), ask.clone(), secret.clone());
            let gone = s.spawn(move || h.wait(0, &[&a2], None, None, t, Duration::from_secs(20)).unwrap().asks.len());
            let hears = s.spawn(move || h.heard(&a3, &s2, Duration::from_secs(20)).unwrap());
            std::thread::sleep(Duration::from_millis(50));
            assert!(h.answer(&ask, true) && !h.answer(&ask, false), "the first answer counts");
            assert_eq!(gone.join().unwrap(), 0, "others stop asking");
            let Said::Yes(token) = hears.join().unwrap() else { panic!() };
            assert_eq!(h.who(&token).as_deref(), Some(ID2));
            assert_eq!(h.heard(&ask, &secret, none), Ok(Said::Old), "only once");
        });
        let (ask, secret, _) = h.ask(ip, "ffffffffffffffff", "Laptop", "computer").unwrap();
        assert!(h.asked(&ask).is_some() && h.answer(&ask, false) && h.asked(&ask).is_none());
        assert_eq!(h.heard(&ask, &secret, none), Ok(Said::No));
        // Three at a time, and ten in an hour from one address; the same device again takes the place of its own.
        for i in 0..3 {
            h.ask(ip, &format!("000000000000000{i}"), "x", "tv").unwrap();
        }
        h.ask(ip, "0000000000000002", "x", "tv").unwrap();
        assert_eq!(h.ask("192.168.1.8".parse().unwrap(), "0000000000000009", "x", "tv"), Err(Why::Many));
        for _ in 0..4 {
            h.ask(ip, "0000000000000002", "x", "tv").unwrap();
        }
        assert_eq!(h.ask(ip, "0000000000000002", "x", "tv"), Err(Why::Many));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn who_came() {
        let d = dir("came");
        let h = Keep::open(&d, "x").unwrap();
        let (none, long) = (Duration::ZERO, Duration::from_secs(20));
        let tv = h.join("", "", ID, "TV", "tv").unwrap();
        let first = h.wait(0, &[], Some(0), None, &tv, none).unwrap();
        assert!(first.came.is_empty() && first.last > 0, "its own arrival is no news, and neither is what was before");
        std::thread::scope(|s| {
            let (new, old) = (s.spawn(|| h.wait(0, &[], Some(first.last), None, &tv, long).unwrap()), s.spawn(|| h.wait(0, &[], None, None, &tv, Duration::from_millis(300)).unwrap()));
            std::thread::sleep(Duration::from_millis(50));
            let phone = h.join(&h.code().0, "", ID2, "Phone", "phone").unwrap();
            let n = new.join().unwrap();
            assert_eq!(n.came.iter().map(|c| (c.id.as_str(), c.name.as_str(), c.kind.as_str())).collect::<Vec<_>>(), [(ID2, "Phone", "phone")]);
            assert!(old.join().unwrap().came.is_empty(), "an app from before hears nothing it does not know");
            assert!(n.last > first.last && h.wait(0, &[], Some(n.last), None, &tv, none).unwrap().came.is_empty(), "once");
            assert_eq!(h.wait(0, &[], Some(first.last), None, &tv, none).unwrap().came.len(), 1, "it is there for whoever was not waiting just then");
            assert!(h.wait(0, &[], Some(first.last), None, &phone, none).unwrap().came.is_empty());
            // The same device again is no news, and one that is gone neither.
            h.join(&h.code().0, "", ID2, "Phone", "phone").unwrap();
            assert!(h.wait(0, &[], Some(n.last), None, &tv, none).unwrap().came.is_empty());
            h.let_go(ID2).unwrap();
            assert!(h.wait(0, &[], Some(first.last), None, &tv, none).unwrap().came.is_empty());
        });
        drop(h);
        let h = Keep::open(&d, "x").unwrap();
        assert!(h.wait(0, &[], Some(first.last), None, &tv, none).unwrap().came.is_empty(), "nor is anybody after a new start");
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn an_app_is_no_device_for_an_older_home() {
        let d = dir("app");
        let of = |h: &Keep| h.devices().into_iter().map(|(id, d)| (id, d.app)).collect::<Vec<_>>();
        let (tv, app) = {
            let h = Keep::open(&d, "x").unwrap();
            let mut a = h.all();
            (a.let_in("00112233aabbccdd", "TV", "tv", "").unwrap(), a.let_app_in("ffeeddccbbaa0099", "Box", "tv", "0", "Kodi 21").unwrap())
        };
        // Written once when it came, and once when the file was made anew.
        for _ in 0..2 {
            let s = std::fs::read_to_string(d.join("home.jsonl")).unwrap();
            let l: Vec<Json> = s.lines().filter_map(Json::read).filter(|l| l.str("hash") == hash(&app)).collect();
            assert!(!l.is_empty() && l.iter().all(|l| l.str("device").is_empty() && l.str("app_device") == "ffeeddccbbaa0099"));
            let h = Keep::open(&d, "x").unwrap();
            assert_eq!(of(&h), [("00112233aabbccdd".to_string(), String::new()), ("ffeeddccbbaa0099".to_string(), "Kodi 21".to_string())]);
            assert!(h.device_of(&tv).is_some() && h.device_of(&app).is_some_and(|x| x.1.app == "Kodi 21"));
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Live TV of somebody who is no longer there.
    #[test]
    fn channels_go_with_the_person() {
        let d = dir("channels");
        let h = Keep::open(&d, "Attic").unwrap();
        let (t, own) = (now() - 9000, ["hide|7|ab|A", "group|7|cd", "order|7", "episodes|7|ab:2:x"]);
        let mut l: Vec<_> = own.iter().map(|k| set(k, t, "{}")).collect();
        l.extend([set("person|0", t, "{\"admin\":true}"), set("person|7", t, "{}"), set("order|0", t, "{}"), set("seen|7|ab:1:x", t, "{}")]);
        sync(&h, 0, &l);
        let rev = h.newer(u64::MAX, &mut |_, _, _| {});
        // Whoever removes the person hears of it, too.
        let a = h.sync(rev, &[set("person|7", t + 10, "null")]).unwrap();
        assert!(own.iter().all(|k| h.kept(k).unwrap().1.is_none() && a.contains(&format!("\"{k}\""))), "{a}");
        assert!(["order|0", "seen|7|ab:1:x"].iter().all(|k| h.kept(k).unwrap().1.is_some()));
        // A device that was away brings one, and gets the removal.
        let a = h.sync(h.newer(u64::MAX, &mut |_, _, _| {}), &[set("order|7", now(), "{\"of\":[]}")]).unwrap();
        assert!(h.kept("order|7").unwrap().1.is_none() && a.contains("\"v\":null"), "{a}");
        drop(h);
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// A home with a TV of everybody, an admin (0), a child (5) that signed in on a tablet, and somebody else (6).
    fn household(n: &str) -> (PathBuf, Keep, i64) {
        let d = dir(n);
        let h = Keep::open(&d, "x").unwrap();
        h.join("", "", ID, "TV", "tv").unwrap();
        h.all().let_in(ID2, "Tablet", "tablet", "5").unwrap();
        let t = now() - 100_000;
        let pin = format!("{{\"hash\":\"{}\",\"salt\":\"{}\"}}", "ab".repeat(32), "cd".repeat(16));
        let l = [
            ("person|0", r#"{"admin":true,"name":"Mia"}"#),
            ("person|5", r#"{"kids":true,"name":"Leo"}"#),
            ("person|6", r#"{"name":"Ann"}"#),
            ("pin|0", &pin),
            ("limit|5", r#"{"age":12,"services":["aa"]}"#),
            ("limit|6", r#"{"age":16}"#),
            ("service|aa", r#"{"name":"A","pass":"invented"}"#),
            ("service|bb", r#"{"name":"B","pass":"invented"}"#),
            ("chan|bb|1", "{}"),
            ("seen|0|a", "{}"),
            ("seen|5|a", "{}"),
            ("used|6|9999-01-01|x", r#"{"min":3}"#),
        ];
        h.sync(0, &l.map(|(k, v)| set(k, t, v))).unwrap();
        (d, h, t)
    }
    fn of(h: &Keep, device: &str, since: u64, l: &[Json]) -> BTreeMap<String, String> {
        Json::read(&h.sync_of(Some(device), since, l).unwrap())
            .unwrap()
            .list("set")
            .iter()
            .map(|x| (x.str("k").to_string(), format!("{} {}", x.int("t").unwrap(), x.get("v").unwrap().text())))
            .collect()
    }

    #[test]
    fn a_device_has_what_is_its_persons() {
        let (d, h, t) = household("of");
        assert_eq!(of(&h, ID, 0, &[]).len(), 12, "the TV of everybody has all of it");
        let l = of(&h, ID2, 0, &[]);
        assert_eq!(l.keys().map(|k| k.as_str()).collect::<Vec<_>>(), ["limit|5", "limit|6", "person|0", "person|5", "person|6", "pin|0", "seen|5|a", "service|aa"]);
        // That somebody has a PIN is known, and nothing of it. The real one would win over it on every device.
        assert_eq!(l["pin|0"], format!("{} {}", t - 1, rights::mark()));
        assert!(!l.contains_key("pin|6"));
        // What it may not change stays, without an error, and it hears how it is.
        let v = |k: &str, v: &str| set(k, now() - 50, v);
        let rev = h.newer(u64::MAX, &mut |_, _, _| {});
        let zero = rights::mark();
        let bad = [
            v("limit|5", "null"),
            v("limit|6", "{}"),
            v("pin|0", "null"),
            v("pin|6", "{}"),
            v("more|5|9999-01-01", r#"{"min":99}"#),
            v("service|aa", "null"),
            v("service|bb", "null"),
            v("rule|5", "{}"),
            v("seen|0|a", "null"),
            v("seen|6|b", "{}"),
            v("used|6|9999-01-01|x", r#"{"min":0}"#),
            v("person|0", "null"),
            v("person|9", r#"{"admin":true}"#),
        ];
        let l = of(&h, ID2, rev, &bad);
        assert_eq!(h.newer(u64::MAX, &mut |_, _, _| {}), rev, "nothing was taken");
        assert_eq!(l["limit|5"], format!("{t} {}", r#"{"age":12,"services":["aa"]}"#));
        assert!(l["pin|0"].ends_with(&zero) && l["service|aa"].contains("invented") && l["person|0"].contains("Mia"));
        assert!(["more|5|9999-01-01", "person|9", "pin|6"].iter().all(|k| l[*k].ends_with(" null")), "{l:?}");
        assert!(["service|bb", "seen|0|a", "seen|6|b", "used|6|9999-01-01|x", "rule|5"].iter().all(|k| !l.contains_key(*k)), "{l:?}");
        // The own things go on as they did, but for what the admin says.
        let l = of(&h, ID2, rev, &[v("seen|5|b", "{}"), v("pin|5", r#"{"hash":"12","salt":"34"}"#), v("person|5", r#"{"admin":true,"kids":false,"name":"Leon"}"#)]);
        assert_eq!(l.keys().collect::<Vec<_>>(), ["person|5"]);
        assert!(l["person|5"].ends_with(r#" {"kids":true,"name":"Leon"}"#) && h.value("seen|5|b").is_some() && h.value("pin|5").is_some());
        assert_eq!(h.admins(), ["0"]);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn the_pin_of_others_is_never_written_over() {
        let (d, h, _) = household("mark");
        let real = h.value("pin|0");
        // A device that was the child's joins once more, for the whole home, and brings all it has.
        for k in ["pin|0", "pin|6"] {
            let l = of(&h, ID, 0, &[set(k, now(), &rights::mark())]);
            assert!(l["pin|0"].contains("abab") && l.get("pin|6").is_none_or(|v| v.ends_with(" null")), "{l:?}");
        }
        assert!(h.value("pin|0") == real && h.value("pin|6").is_none());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn who_may_more_hears_the_rest() {
        let (d, h, _) = household("wider");
        let rev = || h.newer(u64::MAX, &mut |_, _, _| {});
        let had = rev();
        // One service more, which the device passed by before.
        of(&h, ID, 0, &[set("limit|5", now() - 40, r#"{"age":12,"services":["aa","bb"]}"#)]);
        let l = of(&h, ID2, had, &[]);
        assert!(["limit|5", "service|bb", "chan|bb|1"].iter().all(|k| l.contains_key(*k)) && !l.contains_key("seen|0|a"), "{l:?}");
        let had = rev();
        of(&h, ID, 0, &[set("limit|5", now() - 30, r#"{"age":13,"services":["aa","bb"]}"#)]);
        assert_eq!(rev(), had + 1, "another age changes nothing about services");
        let had = rev();
        h.set_admin(ID, "5", true).unwrap();
        let l = of(&h, ID2, had, &[]);
        assert!(l["pin|0"].contains("abab") && l.contains_key("seen|0|a") && !l.contains_key("limit|5") | l["limit|5"].ends_with(" null"), "{l:?}");
        drop(h);
        // It is so after a new start as well.
        assert_eq!(of(&Keep::open(&d, "x").unwrap(), ID2, 0, &[]).get("pin|0"), l.get("pin|0"));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn only_who_may_let_in_hears_who_asks() {
        let (d, h, _) = household("asks");
        let tv = h.all().let_in(ID, "TV", "tv", "").unwrap();
        let tablet = h.all().let_in(ID2, "Tablet", "tablet", "5").unwrap();
        h.ask([192, 168, 1, 9].into(), "ffffffffffffffff", "New", "tv").unwrap();
        let rev = h.newer(u64::MAX, &mut |_, _, _| {});
        let asks = |t: &str| h.wait(rev, &[], None, None, t, Duration::from_millis(50)).unwrap().asks.len();
        assert_eq!((asks(&tv), asks(&tablet)), (1, 0));
        let begun = Instant::now();
        asks(&tablet);
        assert!(begun.elapsed() >= Duration::from_millis(50), "it waits, and does not ask again at once");
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_person_who_goes_takes_the_devices_along() {
        let (d, h, _) = household("left");
        let app = h.all().let_app_in("aaaaaaaaaaaaaaaa", "Kodi", "tv", "5", "Kodi 21").unwrap();
        let tablet = h.all().let_in(ID2, "Tablet", "tablet", "5").unwrap();
        h.left();
        of(&h, ID, 0, &[set("person|5", now(), "null")]);
        assert!(h.who(&tablet).is_none() && h.device_of(&app).is_none() && h.devices().len() == 1);
        assert_eq!(h.left().len(), 2);
        drop(h);
        // One that is still in a file of before.
        let (d2, h, _) = household("left2");
        h.all().records.get_mut("person|5").unwrap().r.v = None;
        h.all().tidy(&h.id).unwrap();
        drop(h);
        let h = Keep::open(&d2, "x").unwrap();
        assert_eq!(h.devices().len(), 1);
        drop(h);
        [d, d2].iter().for_each(|d| std::fs::remove_dir_all(d).unwrap());
    }

    #[test]
    fn wrong_codes_from_outside_end_nothing_at_home() {
        let (d, h, _) = household("away");
        let code = h.code().0;
        let wrong = if code == "000000" { "000001" } else { "000000" };
        let out = |n: u8, code: &str| h.join_from(Some([203, 0, 113, n].into()), code, "", "ffffffffffffffff", "x", "phone").map(drop);
        for n in 0..9 {
            (0..5).for_each(|_| assert_eq!(out(n, wrong), Err(Why::Code)));
        }
        assert_eq!(out(1, &code), Err(Why::Code), "five wrong ones from there");
        assert_eq!(out(20, &code), Ok(()));
        // From many places, until only the key opens from outside. At home the digits still do.
        let code = h.code().0;
        let wrong = if code == "000000" { "000001" } else { "000000" };
        (0..50).for_each(|n| assert_eq!(out(n, wrong), Err(Why::Code)));
        assert_eq!(out(99, &code), Err(Why::Code));
        assert!(h.join(&code, "", "eeeeeeeeeeeeeeee", "x", "phone").is_ok());
        let (code, key) = h.code();
        (0..50).for_each(|n| assert_eq!(out(n, if code == wrong { "999999" } else { wrong }), Err(Why::Code)));
        assert!(h.join_from(Some([203, 0, 113, 1].into()), "", &key, "dddddddddddddddd", "x", "phone").is_ok());
        assert_eq!(net_of("2001:db8:1:2:3::4".parse().unwrap()), net_of("2001:db8:1:2:ffff::".parse().unwrap()));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn films_of_home_are_a_service_once() {
        let d = dir("own");
        let k = format!("service|{}", {
            let h = Keep::open(&d, "Attic").unwrap();
            h.own_films().unwrap();
            // A device that asks from the beginning.
            let l = sync(&h, 0, &[]);
            let r = &l.list("set")[0];
            assert_eq!(r.get("v").unwrap().text(), r#"{"addresses":[],"guide":"","name":"Attic","on":true,"pass":"","type":"folder","url":"","user":""}"#);
            assert_eq!(r.str("k"), format!("service|{}", &hash(&format!("folder\n{}", h.id))[..16]));
            r.str("k")[8..].to_string()
        });
        let value = |h: &Keep| h.kept(&k).map(|x| x.1);
        {
            // Removed on a device, and nobody remembers after a long time.
            let h = Keep::open(&d, "Attic").unwrap();
            sync(&h, 0, &[set(&k, now() + 1, "null")]);
            h.own_films().unwrap();
            assert_eq!(value(&h), Some(None));
            h.all().forget(now() + REMOVED + DAY);
            h.own_films().unwrap();
            assert_eq!(value(&h), None);
        }
        let _ = std::fs::remove_dir_all(&d);
        // A device was first, and has them off; or took them out before Home knew this.
        for v in ["{\"on\":false,\"type\":\"folder\"}", "null"] {
            let h = Keep::open(&d, "Attic").unwrap();
            let k = format!("service|{}", &hash(&format!("folder\n{}", h.id))[..16]);
            sync(&h, 0, &[set(&k, now(), v)]);
            h.own_films().unwrap();
            assert_eq!(h.kept(&k).unwrap().1.as_deref().unwrap_or("null"), v);
            drop(h);
            let _ = std::fs::remove_dir_all(&d);
        }
    }

    /// cargo test --release large_household -- --ignored --nocapture
    #[test]
    #[ignore]
    fn large_household() {
        let memory = || std::fs::read_to_string("/proc/self/statm").ok().and_then(|s| s.split(' ').nth(1)?.parse::<usize>().ok()).unwrap_or(0) / 256;
        for people in [6, 20] {
            let d = dir("large");
            let (h, before) = (Keep::open(&d, "x").unwrap(), memory());
            let from = Instant::now();
            let v = |n: usize| {
                let sid = "00c0ffee00c0ffee";
                let show = format!("{sid}:2:thelanternstreetnumber{:04}", n / 100);
                format!(
                    "{{\"done\":true,\"ep\":\"{n:016x}\",\"icon\":\"http://192.168.1.20:18333/media/Items/{n:032x}/Images/Primary?tag={n:032x}&maxHeight=720&quality=90\",\"len\":2640,\"name\":\"The Lantern Street {}\",\"pos\":2640,\"show\":\"{show}\",\"sub\":\"The one with the number {n}\",\"ver\":\"{show}\",\"year\":2011}}",
                    n / 100
                )
            };
            let mut slowest = Duration::ZERO;
            for who in 0..people {
                for some in (0..20_000).collect::<Vec<usize>>().chunks(500) {
                    let t = Instant::now();
                    h.bring(
                        some.iter()
                            .map(|n| {
                                (format!("seen|{who}|00c0ffee00c0ffee:2:thelanternstreetnumber{:04}|{}x{}", n / 100, n % 100 / 10, n % 10), Record { t: 1_700_000_000_000 + *n as i64, v: Some(v(*n)) })
                            })
                            .collect(),
                    )
                    .unwrap();
                    slowest = slowest.max(t.elapsed());
                }
            }
            let (brought, after) = (from.elapsed(), memory());
            let from = Instant::now();
            let rev = h.all().rev;
            let one = h.sync(rev, &[set("seen|0|x", now(), "{}")]).unwrap().len();
            println!(
                "{} records: {brought:?}, the slowest 500 {slowest:?}, one more {:?} ({one} bytes), {} MB more, file {} MB",
                h.all().records.len(),
                from.elapsed(),
                after - before,
                std::fs::metadata(d.join("home.jsonl")).unwrap().len() >> 20
            );
            drop(h);
            let from = Instant::now();
            let h = Keep::open(&d, "x").unwrap();
            println!("  opened in {:?}", from.elapsed());
            let (from, mut since, mut n) = (Instant::now(), 0, 0);
            loop {
                let a = Json::read(&h.sync(since, &[]).unwrap()).unwrap();
                (since, n) = (a.int("rev").unwrap() as u64, n + 1);
                if !a.yes("more") {
                    break;
                }
            }
            println!("  a new device has it all after {n} questions, {:?}", from.elapsed());
            let _ = std::fs::remove_dir_all(&d);
        }
    }
}
