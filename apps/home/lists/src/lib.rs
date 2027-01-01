//! What the web app of LectusPlay Home asks about titles, answered by the same files the apps have (api).
//! The lists of the home's services are here once, for everybody; each browser has a [`View`] of them with the limits and wishes of its person.
//! The browser never says who it is, what it may see or where something is fetched from: Home does.

mod answer;
pub mod api;
mod places;
pub mod tv;
mod types;

pub use answer::Json;
pub use lectusplay_core as core;

use answer::{Given, Put, Way};
use api::discover::Outside;
use api::library::{Core, Facts, PlayOut, ServiceIn, StepOut};
use api::limits::{GroupLimitIn, LimitsIn};
use api::sources::{DeviceIn, Door, LinkIn, OtherIn, SessionOut};
use api::wants::{GuideIn, Wants};
use api::channels::{self, RuleIn, SidIn};
use api::{browse, live, sources};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::sync::{Arc, Mutex, MutexGuard, RwLock, Weak};
use std::time::{Duration, Instant, SystemTime};

/// What the bridge calls the way back of a question with many answers.
pub mod frb_generated {
    pub struct StreamSink<T>(pub Box<dyn Fn(T) + Send + Sync>);
    impl<T> StreamSink<T> {
        pub fn add(&self, x: T) -> Result<(), String> {
            (self.0)(x);
            Ok(())
        }
    }
}
use frb_generated::StreamSink;

const DAY: Duration = Duration::from_secs(24 * 3600);
/// Somebody who presses "Update" gets lists that are not older than this.
const NEW: Duration = Duration::from_secs(600);

/// While Home looks through its folders its library has a new number all the time.
const SOON: Duration = Duration::from_secs(5);

/// What only Home can do for an answer.
pub trait Host: Sync {
    /// Another address for a picture, that says nothing of the real one.
    fn picture(&self, url: &str) -> String;
    /// The same for something to play. `live` for a channel, `service` its number.
    fn play(&self, p: PlayOut, live: bool, service: u16) -> PlayOut;
    /// Where a channel plays that Home gives to everybody over one connection.
    fn shared(&self, _service: u16, _channel: &str) -> Option<PlayOut> {
        None
    }
}

/// The number of the service in "service:kind:xid".
fn number_of(key: &str) -> u16 {
    key.split(':').next().and_then(|n| n.parse().ok()).unwrap_or(0)
}

/// A service as its record says it (docs/home.md), with its number here.
#[derive(Clone, PartialEq)]
pub struct Known {
    pub id: u16,
    pub sid: String,
    pub record: String,
    /// The browser that tries it out before it is kept; "" for a service of the home.
    pub by: String,
}

/// All lists of this home. They are in memory as long as this is.
pub struct Lists {
    dir: PathBuf,
    /// Uses no service itself, so it has no catalog of its own.
    base: Core,
    outside: Outside,
    given: Mutex<Vec<Known>>,
    /// The services of the home alone. One that is changed is among those above as somebody tries it.
    kept: Mutex<Vec<Known>>,
    /// How often the services changed.
    turn: AtomicU64,
    views: Mutex<Vec<Weak<View>>>,
    /// Held while a service is asked for its lists.
    busy: Mutex<HashMap<u16, Arc<Mutex<()>>>>,
    tending: Mutex<()>,
    /// The number of Home's own library when its films were read last, and when that was.
    shelf: Mutex<(u64, Option<Instant>)>,
    /// The channels of each person, for screens that get them ready made.
    lined: Mutex<tv::Lined>,
}

/// One browser's look at the lists.
pub struct View {
    lists: Arc<Lists>,
    /// The browser, by its device.
    by: String,
    admin: bool,
    door: Door,
    core: RwLock<(u64, Arc<Core>)>,
    says: Mutex<Says>,
}
#[derive(Clone)]
struct Says {
    /// Who watches.
    who: String,
    /// The record of the person's limits, "" for none.
    limit: String,
    kids: bool,
    /// Services the person switched off in this browser.
    off: Vec<u16>,
    wants: Wants,
    /// What this person and the household made of the channels.
    by_name: bool,
    sids: Vec<SidIn>,
    rules: Vec<RuleIn>,
}

fn held<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Lists {
    /// `dir` is a folder only for this. `stand_in` is "" but for tests: a server that answers for all places outside.
    pub fn open(dir: PathBuf, stand_in: &str) -> Arc<Lists> {
        let of = |d: &str| dir.join(d).to_string_lossy().into_owned();
        let (base, outside) = (Core::open(of("lists")), Outside::open(of("outside"), stand_in.into()));
        outside.ages(&base, false);
        Arc::new(Lists { base, outside, dir, given: Mutex::default(), kept: Mutex::default(), turn: AtomicU64::new(1), views: Mutex::default(), busy: Mutex::default(), tending: Mutex::default(), shelf: Mutex::default(), lined: Mutex::default() })
    }

    /// The services as they are now.
    pub fn set(&self, all: Vec<Known>) {
        let mut had = held(&self.given);
        let before = std::mem::replace(&mut *held(&self.kept), all.clone());
        // What somebody tries out meanwhile stays, unless it was just kept.
        let of = |l: &[Known], sid: &str| l.iter().find(|g| g.sid == sid).cloned();
        let tried = had.iter().filter(|h| !h.by.is_empty() && of(&all, &h.sid) == of(&before, &h.sid)).cloned().collect();
        self.with(&mut had, tried);
    }

    /// A service as this browser wants it, to find out whether it works: a new one, which nobody else sees, or one of the home with another login. Gives its number.
    pub fn try_out(&self, by: &str, sid: &str, record: &str) -> u16 {
        let mut had = held(&self.given);
        let mut tried: Vec<Known> = had.iter().filter(|g| !g.by.is_empty() && g.by != by && g.sid != sid).cloned().collect();
        let known = held(&self.kept).iter().find(|g| g.sid == sid).cloned();
        if known.as_ref().is_some_and(|g| g.record == record) {
            self.with(&mut had, tried);
            return known.map_or(0, |g| g.id);
        }
        let id = known.map(|g| g.id).unwrap_or_else(|| {
            let mut id = sid.get(..4).and_then(|h| u16::from_str_radix(h, 16).ok()).unwrap_or(1).max(1);
            while tried.iter().chain(held(&self.kept).iter()).any(|g| g.id == id) {
                id = id.wrapping_add(1).max(1);
            }
            id
        });
        tried.push(Known { id, sid: sid.into(), record: record.into(), by: by.into() });
        self.with(&mut had, tried);
        id
    }
    /// What the household says of channels, as (key, value): a guide that was chosen by hand is read with the others.
    pub fn chosen(&self, records: Vec<(String, String)>) {
        let sids = held(&self.given).iter().map(|g| SidIn { service: g.id, sid: g.sid.clone() }).collect();
        channels::live_rules(&self.base, String::new(), false, sids, records.into_iter().map(|(key, value)| RuleIn { key, value }).collect());
    }

    pub fn leave(&self, by: &str) {
        let mut had = held(&self.given);
        let tried = had.iter().filter(|g| !g.by.is_empty() && g.by != by).cloned().collect();
        self.with(&mut had, tried);
    }

    /// Those of the home, and in place of some of them, or beside them, what is tried out.
    fn with(&self, had: &mut Vec<Known>, tried: Vec<Known>) {
        let mut all: Vec<Known> = held(&self.kept).iter().filter(|g| !tried.iter().any(|t| t.sid == g.sid)).cloned().collect();
        all.extend(tried);
        self.now(had, all);
    }

    fn now(&self, had: &mut Vec<Known>, all: Vec<Known>) {
        if *had == all {
            return;
        }
        let facts = self.facts();
        let guides = all.iter().filter_map(|g| Json::read(&g.record).map(|r| GuideIn { service: g.id, link: r.str("guide").into() })).filter(|g| g.link.starts_with("http")).collect();
        self.base.set_wants(Wants { guides, guide_days: 3, ..Wants::default() });
        self.base.set_services(all.iter().filter_map(|g| service(g, facts.get(&g.id))).collect());
        *had = all;
        self.turn.fetch_add(1, SeqCst);
    }

    /// Where these services are: only they may be at home, too.
    pub fn places(&self) -> Vec<(String, u16)> {
        let mut l = vec![];
        for r in held(&self.given).iter().filter_map(|g| Json::read(&g.record)) {
            let links = r.list("links").iter().map(|x| x.str("url")).chain([r.str("url"), r.str("guide")]);
            let texts = r.list("addresses").iter().filter_map(|a| if let Json::Text(t) = a { Some(t.as_str()) } else { None });
            l.extend(links.chain(texts).filter_map(core::place_of));
        }
        l
    }

    /// Which address worked last, and the clock of the service, by its number.
    fn facts(&self) -> HashMap<u16, (String, String, bool)> {
        let text = std::fs::read_to_string(self.dir.join("facts")).unwrap_or_default();
        text.lines().filter_map(|l| { let mut p = l.split('\t'); Some((p.next()?.parse().ok()?, (p.next()?.into(), p.next()?.into(), p.next()? == "1"))) }).collect()
    }
    fn learn(&self, service: u16, f: &Facts) {
        let mut all = self.facts();
        all.insert(service, (f.address.clone(), f.zone.clone(), f.hls_only));
        let text: String = all.iter().map(|(k, (a, z, h))| format!("{k}\t{a}\t{z}\t{}\n", *h as u8)).collect();
        let _ = api::library::write_private(self.dir.join("facts").to_string_lossy().into(), text);
    }

    fn views(&self) -> Vec<Arc<View>> {
        let mut l = held(&self.views);
        l.retain(|v| v.strong_count() > 0);
        l.iter().filter_map(Weak::upgrade).collect()
    }

    /// How old the lists of a service are; none when there are none.
    fn age(&self, service: u16) -> Option<Duration> {
        let of = |k: &str| std::fs::metadata(self.dir.join("lists").join(format!("{service}-{k}"))).and_then(|m| m.modified()).ok();
        let newest = ["0", "1", "2"].into_iter().filter_map(of).max()?;
        Some(SystemTime::now().duration_since(newest).unwrap_or_default())
    }

    /// Fetches the lists of a service, unless they are younger than `than`. Two that want it at once get the same ones.
    fn refresh(self: &Arc<Self>, service: u16, than: Duration, say: Arc<dyn Fn(StepOut) + Send + Sync>) {
        let one = held(&self.busy).entry(service).or_default().clone();
        let _one = held(&one);
        if self.age(service).is_some_and(|a| a < than) {
            let c = self.base.counts(service);
            for (step, count) in [0, c.channels, c.movies, c.shows, 0].into_iter().enumerate() {
                say(StepOut { step: step as u8, count, done: true, failed: false, words: String::new(), facts: None });
            }
            return;
        }
        self.base.ready(service);
        let (me, there) = (Arc::downgrade(self), Mutex::new(false));
        self.base.refresh(
            service,
            StreamSink(Box::new(move |mut x: StepOut| {
                if let Some(l) = me.upgrade() {
                    if let Some(f) = x.facts.take() {
                        l.learn(service, &f);
                        // The address stays here.
                        x.facts = Some(Facts { address: String::new(), ..f });
                    }
                    // The lists are there: everybody who looks gets them before anybody is told.
                    if x.step == 4 && !std::mem::replace(&mut *held(&there), true) {
                        l.views().iter().for_each(|v| v.core().again());
                    }
                }
                say(x);
            })),
        );
    }

    /// Home's own library has this number now: its films are read again, once for all browsers. Says whether there is anything new; none when it is too soon after the last time or did not work, and then it is to be asked again.
    pub fn library(&self, number: u64) -> Option<bool> {
        let mut had = held(&self.shelf);
        if had.0 == number {
            return Some(false);
        }
        if had.1.is_some_and(|t| t.elapsed() < SOON) {
            return None;
        }
        let own = |g: &&Known| Json::read(&g.record).is_some_and(|r| r.str("type") == "folder");
        let ids: Vec<u16> = held(&self.given).iter().filter(own).map(|g| g.id).collect();
        let (mut all, mut any) = (true, false);
        for id in ids.into_iter().filter(|&id| self.age(id).is_some()) {
            had.1 = Some(Instant::now());
            match sources::look_again(&self.base, id) {
                Ok(other) => any |= other,
                Err(_) => all = false,
            }
        }
        if any {
            self.views().iter().for_each(|v| v.core().again());
        }
        if all {
            had.0 = number;
        }
        all.then_some(any)
    }

    /// Once in a while, as long as somebody has the web app open: lists that are older than a day, and what is known outside about titles.
    pub fn tend(self: &Arc<Self>) {
        let Ok(_one) = self.tending.try_lock() else { return };
        let ids: Vec<u16> = held(&self.given).iter().filter(|g| g.by.is_empty()).map(|g| g.id).collect();
        for &id in &ids {
            self.refresh(id, DAY, Arc::new(|_| {}));
        }
        if self.outside.made(24) && self.outside.first_made(24) || !ids.iter().any(|&id| self.age(id).is_some()) {
            return;
        }
        // Everything there is, for the rows that are the same for all; a person's limits are looked at when a row is given.
        let all = self.base.beside(&ids, None, Wants::default(), "");
        self.outside.make(&all, true);
        self.outside.ages(&self.base, true);
        self.outside.fetch(&all);
        self.outside.make(&all, true);
        self.outside.make_first(&all, true);
        for v in self.views() {
            *v.core.write().unwrap() = (0, v.made());
        }
    }

    /// `admin` may also look for services and try them out. That is about the browser; the limits are those of who watches in it.
    pub fn view(self: &Arc<Self>, by: &str, admin: bool, who: &str, limit: &str, kids: bool) -> Arc<View> {
        let says = Says { who: who.into(), limit: limit.into(), kids, off: vec![], wants: Wants::default(), by_name: false, sids: vec![], rules: vec![] };
        // What it sees is put together with the first question.
        let v = Arc::new(View { lists: self.clone(), by: by.into(), admin, door: Door::open(device(by)), core: RwLock::new((0, Arc::new(self.base.beside(&[], None, Wants::default(), "")))), says: Mutex::new(says) });
        held(&self.views).push(Arc::downgrade(&v));
        v
    }
}

/// What a media server hears about who asks. It converts what browsers cannot play.
fn device(of: &str) -> DeviceIn {
    DeviceIn { id: format!("lectusplay{of}"), name: "LectusPlay Home".into(), version: env!("CARGO_PKG_VERSION").into(), all: false }
}

/// The other way round of `_service` in the app's lib/home_sync.dart.
fn service(g: &Known, facts: Option<&(String, String, bool)>) -> Option<ServiceIn> {
    let r = Json::read(&g.record)?;
    let (kind, of) = (r.str("type"), |k: &str| r.str(k).to_string());
    let media = matches!(kind, "jellyfin" | "emby" | "plex");
    let links = || r.list("links").iter().map(|l| LinkIn { name: l.str("name").into(), url: l.str("url").into(), live: l.yes("live") }).filter(|l| l.url.starts_with("http")).collect();
    let other = |kind: &str| OtherIn { kind: kind.into(), server: of("server"), user_id: of("userId"), token: if media { of("pass") } else { String::new() }, device: device(&g.sid), path: String::new(), links: links() };
    let addresses: Vec<String> = r.list("addresses").iter().filter_map(|a| if let Json::Text(t) = a { Some(t.clone()) } else { None }).collect();
    let (address, zone, hls_only) = facts.cloned().unwrap_or_default();
    Some(ServiceIn {
        id: g.id,
        name: of("name"),
        on: false,
        user: of("user"),
        password: if media { String::new() } else { of("pass") },
        playlist: if kind == "m3u" { of("url") } else { String::new() },
        address: if addresses.contains(&address) { address } else { String::new() },
        addresses,
        zone,
        hls_only,
        besides: match kind {
            "xtream" | "m3u" => None,
            "folder" => Some(other("home")),
            "jellyfin" | "emby" | "plex" | "link" => Some(other(kind)),
            _ => return None,
        },
    })
}

/// The limits of somebody, from their record, as in lib/limits.dart. `all` are the services with their numbers here.
fn limits(record: &str, all: &[Known]) -> Option<LimitsIn> {
    let r = Json::read(record).filter(|r| matches!(r, Json::Map(_)))?;
    let id = |sid: &str| all.iter().find(|g| g.sid == sid).map(|g| g.id);
    let texts = |j: Option<&Json>| -> Vec<String> { if let Some(Json::List(l)) = j { l.iter().map(|x| if let Json::Text(t) = x { t.clone() } else { x.text() }).collect() } else { vec![] } };
    let services = matches!(r.get("services"), Some(Json::List(_))).then(|| texts(r.get("services")).iter().filter_map(|s| id(s)).collect());
    let mut groups = vec![];
    if let Some(Json::Map(m)) = r.get("groups") {
        for (k, g) in m {
            if let Some((sid, kind)) = k.rsplit_once(':')
                && let (Some(service), Ok(kind)) = (id(sid), kind.parse())
            {
                groups.push(GroupLimitIn { service, kind, only: g.str("mode") == "only", ids: texts(g.get("ids")) });
            }
        }
    }
    let age = r.int("age").map(|a| a.clamp(0, 99) as u8);
    let hides = services.is_some() || age.is_some() || matches!(r.get("groups"), Some(Json::Map(m)) if !m.is_empty());
    hides.then(|| LimitsIn { services, groups, age, known_only: matches!(r.get("unrated"), Some(Json::Bool(false))) })
}

impl Drop for View {
    fn drop(&mut self) {
        self.door.stop();
    }
}

impl View {
    /// Somebody else watches, or their limits are others than before.
    pub fn limit(&self, who: &str, limit: &str, kids: bool) {
        let mut s = held(&self.says);
        if (s.who.as_str(), s.limit.as_str(), s.kids) != (who, limit, kids) {
            (s.who, s.limit, s.kids) = (who.into(), limit.into(), kids);
            drop(s);
            self.core.write().unwrap().0 = 0;
        }
    }

    fn who(&self) -> String {
        held(&self.says).who.clone()
    }

    fn made(&self) -> Arc<Core> {
        let (given, s) = (self.given(), held(&self.says).clone());
        let limits = limits(&s.limit, &given);
        let grown = !s.kids && limits.as_ref().and_then(|l| l.age).is_none_or(|a| a >= 18);
        let wants = Wants { adult: s.wants.adult && grown, guides: vec![], ..s.wants };
        let on: Vec<u16> = given.iter().map(|g| g.id).filter(|id| !s.off.contains(id)).collect();
        let c = self.lists.base.beside(&on, limits, wants, &s.who);
        channels::live_rules(&c, s.who, s.by_name, s.sids, s.rules);
        Arc::new(c)
    }

    /// The lists as this one sees them, put together anew when something about them changed.
    fn core(&self) -> Arc<Core> {
        let turn = self.lists.turn.load(SeqCst);
        if let Some(c) = Some(self.core.read().unwrap()).filter(|c| c.0 == turn) {
            return c.1.clone();
        }
        let mut c = self.core.write().unwrap();
        if c.0 != turn {
            *c = (turn, self.made());
        }
        c.1.clone()
    }

    /// The services of the home, and what this browser tries out.
    fn given(&self) -> Vec<Known> {
        let (given, kept) = (held(&self.lists.given), held(&self.lists.kept));
        given.iter().filter(|g| g.by.is_empty() || g.by == self.by || kept.iter().any(|k| k.sid == g.sid)).cloned().collect()
    }

    /// A service this one may use.
    fn may(&self, service: u16) -> Result<u16, String> {
        let given = self.given();
        let l = limits(&held(&self.says).limit, &given);
        let ok = given.iter().any(|g| g.id == service) && l.and_then(|l| l.services).is_none_or(|l| l.contains(&service));
        ok.then_some(service).ok_or_else(|| "This service is gone.".into())
    }
    /// A media server at which this person signed in: what it knows of somebody's places is theirs.
    fn mine(&self, service: u16) -> Result<u16, String> {
        // Home's own films belong to everybody who may use them, and it only hears what plays.
        if self.given().iter().any(|g| g.id == service && Json::read(&g.record).is_some_and(|r| r.str("type") == "folder")) {
            return self.may(service);
        }
        let owner = self.given().iter().find(|g| g.id == service).and_then(|g| Json::read(&g.record)).map(|r| r.str("who").to_string());
        let owner = owner.map(|o| if o.is_empty() { "0".into() } else { o });
        if owner.as_deref() == Some(&self.who()) { self.may(service) } else { Err("This service is gone.".into()) }
    }

    /// A channel or a film with where it plays, for a screen that Home itself feeds: "limit" when it is not for this person, "title" when nobody knows it. Lists that were never fetched are fetched first.
    pub fn title(&self, key: &str) -> Result<(api::library::TitleOut, PlayOut), String> {
        let service = self.may(number_of(key)).map_err(|_| "limit")?;
        if self.lists.age(service).is_none() {
            self.lists.refresh(service, DAY, Arc::new(|_| {}));
        }
        // Whether somebody wants to see channels for adults is asked where they choose; their age counts here, too.
        held(&self.says).wants.adult = true;
        self.core.write().unwrap().0 = 0;
        let c = self.core();
        match c.title(key.into()) {
            Some(t) => Ok((t, c.play(key.into())?)),
            None => {
                let all = self.lists.base.beside(&[service], None, Wants { adult: true, ..Wants::default() }, "");
                Err(if all.title(key.into()).is_some() { "limit" } else { "title" }.into())
            }
        }
    }

    /// Answers one question. `say` gets what is told on the way, for those with many answers; the last answer is what comes back.
    pub fn answer(&self, what: &str, args: &Json, host: &dyn Host, say: Arc<dyn Fn(String) + Send + Sync>) -> Result<String, String> {
        let picture = |u: &str| host.picture(u);
        let way = Way(&picture);
        let mut out = String::new();
        let Json::List(l) = args else { return Err("bad".into()) };
        let mut a = Given::new(l);
        macro_rules! give {
            ($x:expr) => {
                $x.put(&mut out, &way)
            };
        }
        let c = || self.core();
        let o = &self.lists.outside;
        let key_of = |key: &str| key.split(':').next().and_then(|s| s.parse::<u16>().ok()).unwrap_or(0);
        // Only the admin adds services, and only they may make Home ask an address that is not one of its services yet.
        if !self.admin && (what.starts_with("door_") || matches!(what, "check_addresses" | "refresh_guide")) {
            return Err("own".into());
        }
        let told = move |x: &dyn Put| {
            let mut t = String::new();
            x.put(&mut t, &Way(&|_| String::new()));
            say(t);
        };
        match what {
            "adult_among" => give!(c().adult_among(a.next()?)),
            "airings" => give!(c().airings(a.next()?, a.next::<u32>()?.min(200))),
            "arrived" => give!(c().arrived(a.next()?)),
            // Their names say what is hidden from somebody.
            "categories" => give!(if held(&self.says).limit.is_empty() { c().categories(self.may(a.next()?)?) } else { vec![] }),
            // None of one that was just taken away: the page goes on, and learns of the rest.
            "counts" => give!(c().counts(self.may(a.next()?).unwrap_or(0))),
            "details" => give!(c().details(a.next()?)?),
            "episodes" => give!(c().episodes(a.next()?)?),
            "events" => give!(c().events(a.next()?, a.next()?)),
            "films_on" => give!(c().films_on(a.next()?, a.next()?, a.next()?)),
            "find" => give!(c().find(a.next()?, a.next()?, a.next()?, a.next()?, a.next::<u32>()?.min(500))),
            "groups" => give!(c().groups(a.next()?)),
            "guide" => give!(c().guide(a.next()?)),
            "head" => give!(c().head(a.next()?)),
            "hidden_among" => give!(c().hidden_among(a.next()?)),
            "play" => {
                let key: String = a.next()?;
                let live = key.split(':').nth(1) == Some("0");
                let service = number_of(&key);
                let p = c().play(key.clone())?;
                // It is then no screen of its own.
                match key.splitn(3, ':').nth(2).filter(|_| live).and_then(|id| host.shared(service, id)) {
                    Some(p) => give!(host.play(p, true, 0)),
                    None => give!(host.play(p, live, service)),
                }
            }
            "play_episode" => {
                let key: String = a.next()?;
                let service = number_of(&key);
                give!(host.play(c().play_episode(key, a.next()?)?, false, service))
            }
            "play_past" => {
                let key: String = a.next()?;
                let service = number_of(&key);
                give!(host.play(c().play_past(key, a.next()?, a.next()?, a.next()?)?, false, service))
            }
            "refresh" => {
                let service = self.may(a.next()?)?;
                let tried = self.given().iter().any(|g| g.id == service && g.by == self.by);
                self.lists.refresh(
                    service,
                    if tried { Duration::ZERO } else { NEW },
                    Arc::new(move |x| told(&x)),
                );
                give!(())
            }
            "screens" => give!(c().screens(a.next()?)?),
            "set_wants" => {
                let w: Wants = a.next()?;
                let mut s = held(&self.says);
                // The links of guides are Home's to know: whoever chose one here could make it ask anything.
                let w = Wants { guides: vec![], hidden: w.hidden.into_iter().take(5000).collect(), ..w };
                if s.wants != w {
                    s.wants = w;
                    drop(s);
                    self.core.write().unwrap().0 = 0;
                }
                give!(())
            }
            "set_off" => {
                let off: Vec<u16> = a.next()?;
                let mut s = held(&self.says);
                if s.off != off {
                    s.off = off;
                    drop(s);
                    self.core.write().unwrap().0 = 0;
                }
                give!(())
            }
            "similar" => give!(c().similar(a.next()?, a.next::<u32>()?.min(200))),
            "title" => give!(c().title(a.next()?)),
            "titles" => give!(c().titles(a.next()?, a.next()?, a.next()?, a.next()?, a.next()?)),
            "unknown_ages" => give!(api::limits::AgesOut { unknown: 0, all: 0 }),
            "versions" => give!(c().versions(a.next()?, a.next()?)),
            "first" => give!(o.first(&c())),
            "make_for" => {
                a.next::<String>()?;
                give!(o.make_for(&c(), self.who(), a.next::<Vec<String>>()?.into_iter().take(60).collect(), true))
            }
            "marks" => give!(o.marks(a.next()?, a.next()?, a.next()?)),
            "news" => {
                let keys: Vec<String> = a.next()?;
                give!(o.news(&c(), keys.into_iter().take(100).collect(), a.next()?))
            }
            "shelves" => give!(o.shelves(&c(), self.who())),
            "told" => give!(o.told(a.next()?, a.next()?, a.next()?)),
            "inside" => give!(c().inside(a.next()?, a.next()?)?),
            "someone" => give!(c().someone(a.next()?, a.next()?)?),
            "sets" => give!(c().sets(a.next()?)),
            "play_extra" => {
                let key: String = a.next()?;
                let service = number_of(&key);
                give!(host.play(c().play_extra(key, a.next()?)?, false, service))
            }
            "with_person" => give!(c().with_person(a.next()?, a.next::<u32>()?.min(200))),
            "seasons" => give!(o.seasons(a.next()?, a.next()?)),
            "season" => give!(o.season(a.next()?, a.next()?, a.next()?)),
            "episode" => give!(o.episode(a.next()?, a.next()?, a.next()?, a.next()?)),
            "deep" => give!(o.deep(a.next()?, a.next()?, a.next()?)),
            "person" => give!(o.person(&c(), a.next()?, a.next()?, a.next()?, a.next()?)),
            "page" => give!(browse::browse(&c(), a.next()?, a.next()?, a.next()?, a.next::<u32>()?.min(500))),
            "choices" => give!(browse::choices(&c(), a.next()?)),
            "front" => give!(browse::front(&c(), a.next()?, a.next()?)),
            "live_categories" => give!(live::live_categories(&c())),
            "live_inside" => give!(live::live_inside(&c(), a.next()?, a.next()?, a.next()?)),
            "live_regions" => give!(live::live_regions(&c(), a.next()?)),
            "live_smaller" => give!(live::live_smaller(&c(), a.next()?)),
            // Whose they are Home knows itself.
            "channels_live_rules" => {
                a.next::<String>()?;
                let (by_name, sids, rules) = (a.next::<bool>()?, a.next::<Vec<SidIn>>()?, a.next::<Vec<RuleIn>>()?);
                let who = {
                    let mut s = held(&self.says);
                    (s.by_name, s.sids, s.rules) = (by_name, sids.clone(), rules.clone());
                    s.who.clone()
                };
                give!(channels::live_rules(&c(), who, by_name, sids, rules))
            }
            "channels_live_shown" => give!(channels::live_shown(&c(), a.next()?)),
            "channels_live_own" => give!(channels::live_own(&c())),
            "channels_live_own_channels" => give!(channels::live_own_channels(&c(), a.next()?)),
            "channels_live_hidden" => give!(channels::live_hidden(&c())),
            "channels_live_hide" => give!(channels::live_hide(&c(), a.next()?, a.next()?)),
            "channels_live_hide_category" => give!(channels::live_hide_category(&c(), a.next()?, a.next()?)),
            "channels_live_put_group" => give!(channels::live_put_group(&c(), a.next()?, a.next()?, a.next()?)?),
            "channels_live_remove_group" => give!(channels::live_remove_group(&c(), a.next()?)),
            "channels_live_order_groups" => give!(channels::live_order_groups(&c(), a.next()?)),
            "channels_live_place" => give!(channels::live_place(&c(), a.next()?, a.next()?, a.next()?)?),
            "channels_live_said" => give!(channels::live_said(&c(), a.next()?)),
            "channels_live_say" => give!(channels::live_say(&c(), a.next()?, a.next()?, a.next()?, a.next()?, a.next()?, a.next()?)),
            "channels_live_gain" => give!(channels::live_gain(&c(), a.next()?)),
            "channels_live_all_said" => give!(channels::live_all_said(&c())),
            // Home asks the service for these.
            "channels_live_guides" => give!(channels::live_guides(&c(), a.next()?, a.next()?, a.next::<bool>()? && self.admin)?),
            "channels_live_guides_more" if !self.admin => return Err("own".into()),
            "channels_live_guides_more" => give!(channels::live_guides_more(&c(), a.next()?, a.next::<Vec<String>>()?.into_iter().take(60).collect())?),
            "channels_live_guide_says" => give!(channels::live_guide_says(&c(), a.next()?, a.next()?)),
            "channels_say_newest_first" => give!(channels::say_newest_first(&c(), a.next()?, a.next()?, a.next()?, a.next()?)),
            "media_forget" => {
                let key: String = a.next()?;
                self.mine(key_of(&key))?;
                give!(sources::forget(&c(), key, a.next()?)?)
            }
            "media_mark" => {
                let key: String = a.next()?;
                self.mine(key_of(&key))?;
                give!(sources::mark(&c(), key, a.next()?, a.next()?)?)
            }
            "media_seen" => give!(sources::seen(&c(), self.mine(a.next()?)?, a.next()?)?),
            "media_tell" => {
                let s: SessionOut = a.next()?;
                self.mine(s.service)?;
                give!(sources::tell(&c(), s, a.next()?, a.next()?, a.next()?)?)
            }
            "places" => give!(places::home_places(&c(), a.next()?)),
            "check_addresses" => give!(self.lists.base.check_addresses(self.may(a.next()?)?)),
            "refresh_guide" => {
                let n = self.lists.base.refresh_guide(self.may(a.next()?)?)?;
                self.lists.views().iter().for_each(|v| v.core().again());
                give!(n)
            }
            "trakt_code" => give!(o.trakt_code(a.next()?)?),
            "trakt_try" => give!(o.trakt_try(a.next()?, a.next()?, a.next()?)?),
            "trakt_renew" => give!(o.trakt_renew(a.next()?, a.next()?, a.next()?)?),
            "own_lists" => give!(o.own_lists(a.next()?)?),
            "own_link" => give!(o.own_link(a.next()?, a.next()?)?),
            "own_row" => {
                a.next::<String>()?;
                give!(o.own_row(&c(), self.who(), a.next()?, a.next()?, a.next()?)?)
            }
            "own_seen" => give!(o.own_seen(&c(), a.next()?)?),
            "own_rate" => give!(o.own_rate(a.next()?, a.next()?, a.next()?, a.next()?, a.next()?)),
            "own_watch" => give!(o.own_watch(a.next()?, a.next()?, a.next()?, a.next()?, a.next()?, a.next()?, a.next()?)),
            "check_mdblist" => give!(o.check_mdblist(a.next()?)),
            "simkl_code" => give!(o.simkl_code(a.next()?)?),
            "simkl_try" => give!(o.simkl_try(a.next()?, a.next()?)?),
            "simkl_renew" => give!(o.simkl_renew(a.next()?, a.next()?)?),
            // The first thing given with it are the browser's own addresses, which say nothing here.
            "door_find" => {
                a.next::<Vec<String>>()?;
                let own = own_addresses();
                self.door.find(own, a.next()?, a.next()?, StreamSink(Box::new(move |p| told(&p))));
                give!(())
            }
            "door_stop" => {
                self.door.stop();
                give!(())
            }
            "door_look" => give!(self.door.look(a.next()?)?),
            "door_people" => give!(self.door.people(a.next()?)),
            "door_sign_in" => give!(self.door.sign_in(a.next()?, a.next()?, a.next()?)?),
            "door_quick_there" => give!(self.door.quick_there(a.next()?)),
            "door_quick_start" => give!(self.door.quick_start(a.next()?)?),
            "door_plex_start" => give!(self.door.plex_start()?),
            "door_plex_wait" => give!(self.door.plex_wait()?),
            "door_plex_servers" => give!(self.door.plex_servers(a.next()?, a.next()?)?),
            "door_quick_wait" => give!(self.door.quick_wait(a.next()?)?),
            _ => return Err("path".into()),
        }
        Ok(out)
    }
}

/// A QR code as text: 1 for each dark square, row after row.
pub fn squares(text: &str) -> String {
    let Ok(q) = qrcodegen::QrCode::encode_text(text, qrcodegen::QrCodeEcc::Medium) else { return String::new() };
    let n = q.size();
    (0..n * n).map(|i| if q.get_module(i % n, i / n) { '1' } else { '0' }).collect()
}

/// This computer in its networks. Nothing is sent for it.
fn own_addresses() -> Vec<String> {
    let of = |to: &str| std::net::UdpSocket::bind("0.0.0.0:0").and_then(|u| u.connect(to).and_then(|()| u.local_addr())).ok().map(|a| a.ip().to_string());
    let mut l: Vec<String> = ["192.0.2.1:9", "192.168.1.1:9"].into_iter().filter_map(of).filter(|a| !a.starts_with("127.") && a != "0.0.0.0").collect();
    l.dedup();
    l
}

/// Home's films are fetched from Home itself, with this address and key.
pub fn home_itself(way: Option<(String, String)>) {
    sources::home_itself(way);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_of_a_record() {
        let all = [Known { id: 4, sid: "aa".into(), record: String::new(), by: String::new() }, Known { id: 9, sid: "bb".into(), record: String::new(), by: String::new() }];
        assert!(limits("", &all).is_none() && limits("{}", &all).is_none() && limits(r#"{"minutes":30,"record":false,"settings":false}"#, &all).is_none());
        let l = limits(r#"{"services":["bb","gone"],"age":12,"unrated":false,"groups":{"aa:1":{"mode":"only","ids":["7"]},"zz:1":{"mode":"not","ids":[]}}}"#, &all).unwrap();
        assert_eq!((l.services, l.age, l.known_only), (Some(vec![9]), Some(12), true));
        assert!(l.groups.len() == 1 && l.groups[0].service == 4 && l.groups[0].kind == 1 && l.groups[0].only && l.groups[0].ids == ["7"]);
        // Nothing allowed is not the same as everything.
        assert_eq!(limits(r#"{"services":[]}"#, &all).unwrap().services, Some(vec![]));
    }

    #[test]
    fn trying_a_service() {
        let dir = std::env::temp_dir().join(format!("lists-try-{}", std::process::id()));
        let l = Lists::open(dir.clone(), "");
        let k = |sid: &str, record: &str| Known { id: 7, sid: sid.into(), record: record.into(), by: String::new() };
        let of = |v: &View| v.given().into_iter().map(|g| (g.id, g.record)).collect::<Vec<_>>();
        l.set(vec![k("aa", "{}")]);
        let (a, b) = (l.view("a", true, "0", "", false), l.view("b", true, "0", "", false));
        // A new one: only who tries it sees it, until it is left or kept.
        assert_eq!(l.try_out("a", "0007ff", "{\"n\":1}"), 8);
        assert_eq!((of(&a).len(), of(&b).len()), (2, 1));
        l.set(vec![k("aa", "{\"x\":1}")]);
        assert_eq!(of(&a).len(), 2, "something else changed");
        l.leave("a");
        assert_eq!(of(&a), [(7, "{\"x\":1}".into())]);
        // One of the home with another login keeps its number, and is what it was when that did not work.
        assert_eq!(l.try_out("a", "aa", "{\"x\":2}"), 7);
        assert_eq!((of(&a), of(&b)), (vec![(7, "{\"x\":2}".into())], vec![(7, "{\"x\":2}".into())]));
        l.leave("a");
        assert_eq!(of(&b), [(7, "{\"x\":1}".into())]);
        l.try_out("a", "aa", "{\"x\":2}");
        l.set(vec![k("aa", "{\"x\": 2}")]);
        assert!(held(&l.given).iter().all(|g| g.by.is_empty()), "it was kept");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_service_of_a_record() {
        let of = |r: &str| service(&Known { id: 3, sid: "aa".into(), record: r.into(), by: String::new() }, Some(&("http://b".into(), "Europe/Paris".into(), true)));
        let s = of(r#"{"type":"xtream","name":"TV","addresses":["http://a","http://b"],"user":"u","pass":"p"}"#).unwrap();
        assert_eq!((s.address.as_str(), s.zone.as_str(), s.user.as_str(), s.password.as_str(), s.on, s.besides.is_none()), ("http://b", "Europe/Paris", "u", "p", false, true));
        let s = of(r#"{"type":"jellyfin","addresses":["http://j"],"server":"s","userId":"i","pass":"key"}"#).unwrap();
        assert!(s.password.is_empty() && s.address.is_empty() && s.besides.is_some_and(|o| o.token == "key" && o.kind == "jellyfin" && !o.device.all));
        assert!(of(r#"{"type":"file","url":"file:///etc/passwd"}"#).is_none() && of("[]").is_none());
        let s = of(r#"{"type":"link","links":[{"name":"a","url":"file:///etc/passwd"},{"name":"b","url":"http://x/y","live":true}]}"#).unwrap();
        assert_eq!(s.besides.unwrap().links.len(), 1);
    }
}
