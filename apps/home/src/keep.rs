//! Everything Home remembers: who joined, and their records. In memory, and in one file that is on the disk before anybody gets an answer.

use crate::login;
use crate::logins::{Login, Try};
use crate::records::{Json, Log, Record, is_over, map, number, text};
use crate::rights;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const MOST: usize = 2000;
pub const BYTES: usize = 2 << 20;
const RECORDS: usize = 200_000;
const MINUTE: i64 = 60_000;
const DAY: i64 = 24 * 60 * MINUTE;
/// How long a removal is remembered, for devices that were away.
const REMOVED: i64 = 400 * DAY;
pub(crate) const LEFT: &str = "new-password";
const CODE: Duration = Duration::from_secs(300);
const WRONG: u8 = 5;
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
    wrong: u8,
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
    code: Option<Code>,
    asks: Vec<Asker>,
    /// Who asked, and when.
    asked: Vec<(IpAddr, Instant)>,
    came: Vec<Came>,
    /// The `at` of the last one that joined, or when Home started.
    last: i64,
    /// When old things were last thrown away.
    day: i64,
}

pub struct Keep {
    /// A login that `lectusplay-home password` left there.
    pub(crate) left: PathBuf,
    pub id: String,
    pub name: String,
    pub(crate) all: Mutex<All>,
    pub(crate) news: Condvar,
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
fn device_line(id: &str, d: &Device) -> String {
    map([("device", text(id)), ("name", text(&d.name)), ("kind", text(&d.kind)), ("hash", text(&d.hash)), ("who", text(&d.who)), ("seen", number(d.seen))]).text() + "\n"
}

/// A name as people may see it.
pub(crate) fn tidy_name(name: &str) -> String {
    let n: String = name.trim().chars().filter(|c| !c.is_control()).take(60).collect();
    if n.is_empty() { "Device".into() } else { n }
}
pub(crate) fn good(id: &str, kind: &str) -> bool {
    id.len() == 16 && id.bytes().all(|b| b.is_ascii_hexdigit()) && matches!(kind, "tv" | "computer" | "phone" | "tablet" | "browser")
}

impl All {
    pub fn let_in(&mut self, id: &str, name: &str, kind: &str, who: &str) -> Result<String, Why> {
        let token = hex(&random::<32>());
        let d = Device { name: tidy_name(name), kind: kind.into(), who: who.into(), seen: now(), hash: hash(&token), told: now() };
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
        let (r, rev) = (Record::new(now().max(self.records.get(k).map_or(0, |x| x.r.t + 1)), v), self.rev + 1);
        self.log.add(&(r.line(k, &format!(",\"r\":{rev}")) + "\n"))?;
        self.set(k.into(), r, rev);
        Ok(())
    }

    fn value(&self, k: &str) -> Option<&str> {
        self.records.get(k)?.r.v.as_deref()
    }
    /// The person a device belongs to, when that is somebody who may not do everything.
    fn limited(&self, device: &str) -> Option<String> {
        self.devices.get(device).map(|d| d.who.clone()).filter(|w| !w.is_empty() && *w != self.admin())
    }
    /// False when it was not here.
    fn let_go(&mut self, id: &str) -> io::Result<bool> {
        if !self.devices.contains_key(id) {
            return Ok(false);
        }
        self.log.add(&(map([("device", text(id))]).text() + "\n"))?;
        self.devices.remove(id);
        Ok(true)
    }
    /// The devices of people who were removed.
    fn left(&self) -> Vec<String> {
        let admin = self.admin();
        self.devices.iter().filter(|(_, d)| d.who != admin && self.records.get(&format!("person|{}", d.who)).is_some_and(|x| x.r.v.is_none())).map(|x| x.0.clone()).collect()
    }

    /// The services that everybody with a device may use, and nothing for the admin, when one of these records says something about it.
    fn reach<'a>(&self, mut keys: impl Iterator<Item = &'a String>) -> Option<HashMap<String, Option<Vec<String>>>> {
        keys.any(|k| k.starts_with("person|") || k.starts_with("limit|")).then(|| {
            let (admin, all) = (self.admin(), || vec!["*".to_string()]);
            let may = |who: &String| (*who != admin).then(|| rights::services(self.value(&format!("limit|{who}"))).unwrap_or_else(all));
            self.devices.values().filter(|d| !d.who.is_empty()).map(|d| (d.who.clone(), may(&d.who))).collect()
        })
    }
    /// Somebody may have more than before. Their devices were never told of it, so those records count as new once more; whoever has them already changes nothing.
    fn wider(&mut self, had: &HashMap<String, Option<Vec<String>>>) -> io::Result<()> {
        let now = self.reach(["person|".to_string()].iter()).unwrap_or_default();
        let new: Vec<_> = now.iter().filter(|(w, n)| had.get(*w).is_some_and(|h| h != *n)).map(|x| x.1).collect();
        if new.is_empty() {
            return Ok(());
        }
        let all = new.iter().any(|n| n.is_none());
        let l: Vec<_> = self.records.iter().filter(|(k, _)| all || k.starts_with("service|")).map(|(k, x)| (k.clone(), x.r.clone())).zip(self.rev + 1..).collect();
        self.log.add(&l.iter().map(|((k, r), rev)| r.line(k, &format!(",\"r\":{rev}")) + "\n").collect::<String>())?;
        for ((k, r), rev) in l {
            self.set(k, r, rev);
        }
        Ok(())
    }

    /// The questions that nobody answered yet.
    fn open(&self) -> Vec<Asked> {
        self.asks
            .iter()
            .filter(|a| a.said.is_none() && a.made.elapsed() < CODE)
            .map(|a| Asked { id: a.id.clone(), name: a.device.1.clone(), kind: a.device.2.clone(), digits: a.digits.clone() })
            .collect()
    }

    fn set(&mut self, k: String, r: Record, rev: u64) {
        if let Some(old) = self.records.insert(k.clone(), Kept { r, rev }) {
            self.order.remove(&old.rev);
        }
        self.order.insert(rev, k);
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

impl Keep {
    pub fn open(dir: &Path, name: &str) -> io::Result<Keep> {
        let mut b = std::fs::DirBuilder::new();
        b.recursive(true);
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut b, 0o700);
        b.create(dir)?;
        #[cfg(unix)]
        let _ = std::fs::set_permissions(dir, std::os::unix::fs::PermissionsExt::from_mode(0o700));
        let (log, lines) = Log::open(&dir.join("home.jsonl"))?;
        let mut a = All {
            log,
            rev: 0,
            logins: BTreeMap::new(),
            made_up: String::new(),
            tries: vec![],
            wrong: vec![],
            over: false,
            records: HashMap::new(),
            order: BTreeMap::new(),
            devices: BTreeMap::new(),
            code: None,
            asks: vec![],
            asked: vec![],
            came: vec![],
            last: now(),
            day: 0,
        };
        let mut id = String::new();
        for l in &lines {
            if let Some((k, r)) = Record::of(l) {
                if let Some(rev) = l.int("r") {
                    a.set(k, r, rev as u64);
                }
            } else if !l.str("device").is_empty() {
                let d = l.str("device").to_string();
                if l.str("hash").is_empty() {
                    a.devices.remove(&d);
                } else {
                    let seen = l.int("seen").unwrap_or(0);
                    a.devices.insert(d, Device { name: l.str("name").into(), kind: l.str("kind").into(), who: l.str("who").into(), seen, hash: l.str("hash").into(), told: seen });
                }
            } else if !l.str("login").is_empty() {
                match Login::of(l) {
                    Some(x) => a.logins.insert(l.str("login").into(), x),
                    None => a.logins.remove(l.str("login")),
                };
            } else if !l.str("home").is_empty() {
                a.made_up = l.str("made_up").into();
                id = l.str("home").into();
                a.rev = a.rev.max(l.int("rev").unwrap_or(0) as u64);
            }
        }
        if id.is_empty() {
            id = hex(&random::<8>());
        }
        if a.made_up.is_empty() {
            a.made_up = hex(&random::<16>());
        }
        for id in a.left() {
            a.devices.remove(&id);
        }
        a.tidy(&id)?;
        Ok(Keep { left: dir.join(LEFT), id, name: name.into(), all: Mutex::new(a), news: Condvar::new() })
    }

    pub(crate) fn all(&self) -> MutexGuard<'_, All> {
        // What is in it was changed only after it was written, so it is whole even when a thread fell over.
        self.all.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn devices(&self) -> Vec<(String, Device)> {
        self.all().devices.iter().map(|(k, d)| (k.clone(), d.clone())).collect()
    }

    /// The first one needs neither code nor key.
    pub fn join(&self, code: &str, key: &str, id: &str, name: &str, kind: &str) -> Result<String, Why> {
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
            } else if c.digits != code.chars().filter(|c| !c.is_whitespace()).collect::<String>() {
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
            let _ = a.log.add(&l);
        }
        Some(id)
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
        self.all().code = Some(Code { digits: digits.clone(), key: key.clone(), made: Instant::now(), wrong: 0 });
        (digits, key)
    }

    pub fn let_go(&self, id: &str) -> Result<bool, Why> {
        let was = self.all().let_go(id)?;
        self.news.notify_all();
        Ok(was)
    }

    /// The person a device belongs to, when that is somebody who may not do everything.
    pub fn limited(&self, device: &str) -> Option<String> {
        self.all().limited(device)
    }
    /// Whether this person may use the films of Home itself, which are a service like any other.
    pub fn films_for(&self, who: &str) -> bool {
        let own = &hash(&format!("folder\n{}", self.id))[..16];
        rights::services(self.all().value(&format!("limit|{who}"))).is_none_or(|l| l.iter().any(|s| s == own))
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
    #[allow(dead_code)]
    pub(crate) fn admin(&self) -> String {
        self.all().admin()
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
    /// As `wait`, for a browser, which has no token. It ends at once when `over`.
    #[allow(dead_code)]
    pub(crate) fn wait_for(&self, id: &str, since: u64, known: &[String], came: i64, most: Duration, over: &AtomicBool) -> Option<News> {
        let known: Vec<&str> = known.iter().map(|s| s.as_str()).collect();
        self.waits(since, &known, Some(came), most, &|a| a.devices.contains_key(id).then(|| id.into()), &|| over.load(Ordering::SeqCst))
    }

    #[allow(dead_code)]
    pub fn sync(&self, since: u64, set: &[Json]) -> Result<String, Why> {
        self.sync_of("", since, set)
    }
    /// Takes what a device brings and gives what is newer than `since`, as the text of the answer: all of it, or what the person may have whom the device belongs to.
    pub fn sync_of(&self, device: &str, since: u64, set: &[Json]) -> Result<String, Why> {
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
        if !device.is_empty() && !a.devices.contains_key(device) {
            return Err(Why::Own); // let go just now
        }
        if a.day != now / DAY {
            a.forget(now);
        }
        if new.len() > MOST {
            return Err(Why::Bad);
        }
        let mut lines = String::new();
        let mut won: HashMap<String, Record> = HashMap::new();
        // What the device brought and has to take back: it was lowered, or something else is better.
        let mut back = HashSet::new();
        // What it may not change is passed over, and it hears how it is.
        let (who, mut none, mut changed) = (a.limited(device), vec![], HashSet::new());
        let had = a.reach(new.iter().map(|x| &x.0));
        for (k, mut r) in new {
            let may = match &who {
                _ if rights::is_mark(&k, r.v.as_deref()) => None,
                Some(w) => rights::brought(device, w, &k, r.v.as_deref(), a.value(&k)),
                None => Some(r.v.clone()),
            };
            match may {
                Some(v) if v == r.v => {}
                Some(v) => {
                    r.v = v;
                    changed.insert(k.clone());
                }
                None => {
                    if a.records.contains_key(&k) {
                        changed.insert(k);
                    } else if rights::denies(&k) {
                        none.push((k, r.t));
                    }
                    continue;
                }
            }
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
        let rev = a.rev;
        let won: Vec<_> = won.into_iter().zip(rev + 1..).collect();
        for ((k, r), rev) in &won {
            lines.push_str(&r.line(k, &format!(",\"r\":{rev}")));
            lines.push('\n');
        }
        a.log.add(&lines)?;
        back.extend(changed);
        let mut mine = HashSet::new();
        for ((k, r), rev) in won {
            // Whoever is no longer among the people cannot sign in any more.
            if let (Some(who), None) = (k.strip_prefix("person|"), &r.v) {
                a.forget_login(who)?;
            }
            if !back.contains(&k) {
                mine.insert(k.clone());
            }
            a.set(k, r, rev);
        }
        // Nor do they have a device any more.
        if had.is_some() {
            for id in a.left() {
                a.let_go(&id)?;
            }
        }
        if let Some(had) = had {
            a.wider(&had)?;
        }
        if a.rev > rev {
            self.news.notify_all();
        }
        if a.log.long() {
            // It is all in the old file too, so this may fail.
            let _ = a.tidy(&self.id);
        }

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
        let limit = who.as_ref().and_then(|w| a.value(&format!("limit|{w}")));
        let seen = |k: &str| {
            let r = &a.records.get(k)?.r;
            match &who {
                // The real one is newer, should this device ever get it.
                Some(w) if rights::sees(w, k, limit)? && r.v.is_some() => Some(Record { t: (r.t - 1).max(0), v: Some(rights::MARK.into()) }),
                _ => Some(r.clone()),
            }
        };
        let mut before = since;
        for (&at, k) in a.order.range(since + 1..) {
            let Some(r) = seen(k).filter(|_| !mine.contains(k)) else {
                before = at;
                continue;
            };
            if more {
                upto = before;
                break;
            }
            back.remove(k);
            more = !give(k, &r);
            before = at;
        }
        more = upto != a.rev;
        for k in &back {
            if let Some(r) = seen(k) {
                give(k, &r);
            }
        }
        for (k, t) in none {
            give(&k, &Record { t, v: None });
        }
        Ok(format!("{{\"rev\":{upto},\"now\":{now}{},\"set\":[{out}]}}", if more { ",\"more\":true" } else { "" }))
    }

    /// Comes back when something is newer, when the open questions are not those that are `known`, or when the time is over; with nothing when the device is let go meanwhile.
    pub fn wait(&self, since: u64, known: &[&str], came: Option<i64>, token: &str, most: Duration) -> Option<News> {
        let h = hash(token);
        self.waits(since, known, came, most, &|a| a.devices.iter().find(|(_, d)| d.hash == h).map(|(id, _)| id.clone()), &|| false)
    }
    /// `me` gives the id of the device that waits, as long as it has joined.
    fn waits(&self, since: u64, known: &[&str], came: Option<i64>, most: Duration, me: &dyn Fn(&All) -> Option<String>, over: &dyn Fn() -> bool) -> Option<News> {
        let end = Instant::now() + most;
        let mut a = self.all();
        // Without a number of its own a device hears of those that join from now on. A clock may also have been put back.
        let from = came.filter(|n| (1..=a.last).contains(n)).unwrap_or(a.last);
        loop {
            let me = me(&a)?;
            let left = end.saturating_duration_since(Instant::now());
            // Only who may let somebody in hears of it.
            let asks = if a.limited(&me).is_none() { a.open() } else { vec![] };
            let same = asks.len() == known.len() && asks.iter().all(|x| known.contains(&x.id.as_str()));
            let new = from.max(now() - CAME);
            let others: Vec<Came> = if came.is_some() { a.came.iter().filter(|c| c.at > new && c.id != me && a.devices.contains_key(&c.id)).cloned().collect() } else { vec![] };
            if a.rev != since || !same || !others.is_empty() || left.is_zero() || a.over || over() {
                return Some(News { rev: a.rev, asks, came: others, last: a.last });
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
        assert_eq!(h.wait(0, &[], None, &t, Duration::from_millis(30)).map(|w| w.rev), Some(0));
        std::thread::scope(|s| {
            let w = s.spawn(|| h.wait(0, &[], None, &t, Duration::from_secs(20)).map(|w| w.rev));
            std::thread::sleep(Duration::from_millis(50));
            sync(&h, 0, &[set("a", 1, "{}")]);
            assert_eq!(w.join().unwrap(), Some(1));
            let w = s.spawn(|| h.wait(1, &[], None, &t, Duration::from_secs(20)).map(|w| w.rev));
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
            let w = s.spawn(|| h.wait(0, &[], None, &t, Duration::from_secs(20)).unwrap().asks);
            std::thread::sleep(Duration::from_millis(50));
            let (ask, secret, digits) = h.ask(ip, ID2, "Mac\u{7}", "computer").unwrap();
            let seen = w.join().unwrap();
            assert_eq!((seen.len(), seen[0].id.as_str(), seen[0].name.as_str(), seen[0].kind.as_str(), seen[0].digits.as_str()), (1, ask.as_str(), "Mac", "computer", digits.as_str()));
            assert!(digits.len() == 2);
            assert_eq!(h.wait(0, &[&ask], None, &t, Duration::from_millis(20)).unwrap().asks.len(), 1, "what is known is no news");
            assert_eq!(h.heard(&ask, &secret, none), Ok(Said::Wait));
            assert_eq!(h.heard(&ask, "wrong", none), Ok(Said::Old));
            assert_eq!(h.devices().len(), 1);
            let (h, t, a2, a3, s2) = (&h, &t, ask.clone(), ask.clone(), secret.clone());
            let gone = s.spawn(move || h.wait(0, &[&a2], None, t, Duration::from_secs(20)).unwrap().asks.len());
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
        let first = h.wait(0, &[], Some(0), &tv, none).unwrap();
        assert!(first.came.is_empty() && first.last > 0, "its own arrival is no news, and neither is what was before");
        std::thread::scope(|s| {
            let (new, old) = (s.spawn(|| h.wait(0, &[], Some(first.last), &tv, long).unwrap()), s.spawn(|| h.wait(0, &[], None, &tv, Duration::from_millis(300)).unwrap()));
            std::thread::sleep(Duration::from_millis(50));
            let phone = h.join(&h.code().0, "", ID2, "Phone", "phone").unwrap();
            let n = new.join().unwrap();
            assert_eq!(n.came.iter().map(|c| (c.id.as_str(), c.name.as_str(), c.kind.as_str())).collect::<Vec<_>>(), [(ID2, "Phone", "phone")]);
            assert!(old.join().unwrap().came.is_empty(), "an app from before hears nothing it does not know");
            assert!(n.last > first.last && h.wait(0, &[], Some(n.last), &tv, none).unwrap().came.is_empty(), "once");
            assert_eq!(h.wait(0, &[], Some(first.last), &tv, none).unwrap().came.len(), 1, "it is there for whoever was not waiting just then");
            assert!(h.wait(0, &[], Some(first.last), &phone, none).unwrap().came.is_empty());
            // The same device again is no news, and one that is gone neither.
            h.join(&h.code().0, "", ID2, "Phone", "phone").unwrap();
            assert!(h.wait(0, &[], Some(n.last), &tv, none).unwrap().came.is_empty());
            h.let_go(ID2).unwrap();
            assert!(h.wait(0, &[], Some(first.last), &tv, none).unwrap().came.is_empty());
        });
        drop(h);
        let h = Keep::open(&d, "x").unwrap();
        assert!(h.wait(0, &[], Some(first.last), &tv, none).unwrap().came.is_empty(), "nor is anybody after a new start");
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// Mia, the admin, with a PIN; Leo, who may use one service of two; Sam. The TV is of everybody, the tablet Leo's.
    fn household(n: &str) -> (PathBuf, Keep, i64) {
        let (d, t) = (dir(n), now() - 1000);
        let h = Keep::open(&d, "x").unwrap();
        h.join("", "", ID, "TV", "tv").unwrap();
        h.all().let_in(ID2, "Tablet", "tablet", "5").unwrap();
        let l = [
            ("person|0", r#"{"admin":true,"name":"Mia"}"#),
            ("person|5", r#"{"kids":true,"name":"Leo"}"#),
            ("person|6", r#"{"name":"Sam"}"#),
            ("pin|0", r#"{"hash":"abab","salt":"cdcd"}"#),
            ("limit|5", r#"{"age":12,"services":["aa"]}"#),
            ("limit|6", r#"{"age":16}"#),
            ("service|aa", r#"{"name":"A","pass":"invented"}"#),
            ("service|bb", r#"{"name":"B","pass":"invented"}"#),
            ("seen|0|a", "{}"),
            ("seen|5|a", "{}"),
            ("used|6|9999-01-01|x", r#"{"min":3}"#),
        ];
        h.sync(0, &l.map(|(k, v)| set(k, t, v))).unwrap();
        (d, h, t)
    }
    fn of(h: &Keep, device: &str, since: u64, l: &[Json]) -> BTreeMap<String, String> {
        let a = Json::read(&h.sync_of(device, since, l).unwrap()).unwrap();
        a.list("set").iter().map(|x| (x.str("k").to_string(), format!("{} {}", x.int("t").unwrap(), x.get("v").unwrap().text()))).collect()
    }
    fn rev(h: &Keep) -> u64 {
        h.newer(u64::MAX, &mut |_, _, _| {})
    }

    #[test]
    fn a_device_has_what_is_its_persons() {
        let (d, h, t) = household("of");
        assert_eq!(of(&h, ID, 0, &[]).len(), 11, "the TV of everybody has all of it");
        let l = of(&h, ID2, 0, &[]);
        assert_eq!(l.keys().map(|k| k.as_str()).collect::<Vec<_>>(), ["limit|5", "limit|6", "person|0", "person|5", "person|6", "pin|0", "seen|5|a", "service|aa"]);
        // That somebody has a PIN is known, and nothing of it. The real one would win over it on every device.
        assert_eq!(l["pin|0"], format!("{} {}", t - 1, rights::MARK));
        // What it may not change stays, without an error, and it hears how it is.
        let v = |k: &str, v: &str| set(k, now() - 50, v);
        let bad = [
            v("limit|5", "null"),
            v("limit|6", "{}"),
            v("pin|0", "null"),
            v("pin|6", "{}"),
            v("more|5|9999-01-01", r#"{"min":99}"#),
            v("service|aa", "null"),
            v("service|bb", "null"),
            v("seen|0|a", "null"),
            v("seen|6|b", "{}"),
            v("used|6|9999-01-01|x", r#"{"min":0}"#),
            v("person|0", "null"),
            v("person|9", r#"{"admin":true}"#),
        ];
        let had = rev(&h);
        let l = of(&h, ID2, had, &bad);
        assert_eq!(rev(&h), had, "nothing was taken");
        assert_eq!(l["limit|5"], format!("{t} {}", r#"{"age":12,"services":["aa"]}"#));
        assert!(l["pin|0"].ends_with(rights::MARK) && l["service|aa"].contains("invented") && l["person|0"].contains("Mia"));
        assert!(["more|5|9999-01-01", "person|9", "pin|6"].iter().all(|k| l[*k].ends_with(" null")), "{l:?}");
        assert!(["service|bb", "seen|0|a", "seen|6|b", "used|6|9999-01-01|x"].iter().all(|k| !l.contains_key(*k)), "{l:?}");
        // The own things go on as they did, the own PIN too, but for what the admin says.
        let l = of(&h, ID2, had, &[v("seen|5|b", "{}"), v("pin|5", r#"{"hash":"12","salt":"34"}"#), v("person|5", r#"{"admin":true,"kids":false,"name":"Leon"}"#)]);
        assert_eq!(l.keys().collect::<Vec<_>>(), ["person|5"]);
        assert!(l["person|5"].ends_with(r#" {"kids":true,"name":"Leon"}"#) && h.value("seen|5|b").is_some() && h.admin() == "0");
        assert!(of(&h, ID2, 0, &[])["pin|5"].contains("\"hash\":\"12\""));
        // It becomes a device of the whole home, and what it brings of before takes nobody's PIN away.
        h.all().let_in(ID2, "Tablet", "tablet", "").unwrap();
        assert!(of(&h, ID2, 0, &[set("pin|0", now(), rights::MARK)])["pin|0"].contains("abab"));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn who_may_more_hears_the_rest() {
        let (d, h, _) = household("wider");
        let had = rev(&h);
        of(&h, ID, 0, &[set("limit|5", now() - 40, r#"{"age":12,"services":["aa","bb"]}"#)]);
        let l = of(&h, ID2, had, &[]);
        assert!(l.contains_key("limit|5") && l.contains_key("service|bb") && !l.contains_key("seen|0|a"), "{l:?}");
        let had = rev(&h);
        of(&h, ID, 0, &[set("limit|5", now() - 30, r#"{"age":13,"services":["aa","bb"]}"#)]);
        assert_eq!(rev(&h), had + 1, "another age changes nothing about services");
        // Handed over.
        let had = rev(&h);
        of(&h, ID, 0, &[set("person|0", now() - 20, r#"{"admin":false,"name":"Mia"}"#), set("person|5", now() - 20, r#"{"admin":true,"name":"Leo"}"#)]);
        let l = of(&h, ID2, had, &[]);
        assert!(l["pin|0"].contains("abab") && l.contains_key("seen|0|a") && h.limited(ID2).is_none(), "{l:?}");
        drop(h);
        assert_eq!(of(&Keep::open(&d, "x").unwrap(), ID2, 0, &[]).get("pin|0"), l.get("pin|0"));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_person_who_goes_takes_the_devices_along() {
        let (d, h, _) = household("left");
        let tablet = h.all().let_in(ID2, "Tablet", "tablet", "5").unwrap();
        of(&h, ID, 0, &[set("person|5", now(), "null")]);
        assert!(h.who(&tablet).is_none() && h.devices().len() == 1 && h.sync_of(ID2, 0, &[]).is_err());
        drop(h);
        assert_eq!(Keep::open(&d, "x").unwrap().devices().len(), 1);
        std::fs::remove_dir_all(&d).unwrap();
        // One that is still in a file of before.
        let (d, h, _) = household("left2");
        h.all().records.get_mut("person|5").unwrap().r.v = None;
        h.all().tidy(&h.id).unwrap();
        drop(h);
        assert_eq!(Keep::open(&d, "x").unwrap().devices().len(), 1);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn whoever_set_it_up_keeps_all_rights() {
        let d = dir("owner");
        let h = Keep::open(&d, "x").unwrap();
        let (token, who) = h.set_up(&crate::logins::tests::made("Mia", "secret-1"), ID, "Phone", "phone").unwrap();
        let may = |h: &Keep| h.limited(ID).is_none() && h.who(&token).is_some();
        assert!(who == "0" && may(&h));
        // Alone, with others, and when the app brings the person as it has it.
        for (k, v) in [("person|0", r#"{"kids":false,"name":"Mia"}"#), ("person|5", r#"{"admin":false,"name":"Leo"}"#), ("limit|5", "{}"), ("pin|0", "{}"), ("service|aa", "{}")] {
            of(&h, ID, 0, &[set(k, now(), v)]);
            assert!(may(&h) && h.value(k).is_some(), "{k}");
        }
        // Even a removal of the only admin does not lock them out.
        of(&h, ID, 0, &[set("person|5", now() + 5, "null"), set("person|0", now() + 5, "null")]);
        assert!(may(&h));
        drop(h);
        assert!(may(&Keep::open(&d, "x").unwrap()));
        std::fs::remove_dir_all(&d).unwrap();
    }
}
