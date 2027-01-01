//! Films and songs to take along (docs/library.md, "On the device"): a queue on this device that fetches them, keeps them in one place, and lets go of what is seen.
//! What only the app knows comes in through [`LoadWorld`]: the clock, the network, the room, who may see what. One film after the other; whatever is cut off goes on where it was.

mod fetch;
mod handed;
mod item;
mod moved;
mod page;
mod places;
mod rules;
mod work;

pub use handed::LoadHanded;
pub use item::{LoadAsk, LoadEpisode, LoadOf, LoadSize, LoadSong};
pub use page::LoadPage;
pub(crate) use page::bare;
pub use rules::{LoadPlace, LoadRules};

use crate::jellyfin::MediaServer;
use crate::records::{Json, Log, map, number, text};
use crate::{Cancel, Episode, Problem};
use item::One;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, Weak};
use std::time::{Duration, Instant};

/// What this device is connected with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LoadNet {
    #[default]
    None,
    /// Wi-Fi or a cable.
    Free,
    /// Somebody pays for every megabyte.
    Paid,
}

/// Where a film of a TV service is. The address holds the login: never log or show it.
#[derive(Clone, Default)]
pub struct LoadFrom {
    pub url: String,
    pub agent: String,
    pub headers: Vec<(String, String)>,
}

/// Everything from outside. All of it may be asked often, from the thread that works, and must not call the queue.
pub trait LoadWorld: Send + Sync {
    /// Milliseconds since 1970.
    fn now(&self) -> i64;
    fn net(&self) -> LoadNet;
    /// How many bytes this app may still write there.
    fn free(&self, at: &Path) -> Option<u64>;
    /// Home or a media server; None for a TV service.
    fn server(&self, service: u16, who: &str) -> Option<Result<Arc<MediaServer>, Problem>>;
    /// Where a film of a TV service is, and what stands on its page. Of the page only what cannot be known without asking may take long.
    fn film(&self, of: &LoadOf) -> Result<LoadFrom, Problem>;
    fn page(&self, of: &LoadOf, cancel: &Cancel) -> Result<LoadPage, Problem>;
    /// The episodes of a show of a TV service.
    fn episodes(&self, service: u16, show: &str, cancel: &Cancel) -> Result<Vec<Episode>, Problem>;
    /// Whether they may see it, by what this device knows of their limits. Has to work without a connection.
    fn may(&self, who: &str, of: &LoadOf) -> bool;
    /// How far they are, by what this device knows.
    fn place(&self, who: &str, of: &LoadOf) -> Option<LoadPlace>;
    /// This service lets no more people watch at the moment, so nothing is fetched from it.
    fn busy(&self, _service: u16) -> bool {
        false
    }
    /// Something to draw changed.
    fn changed(&self) {}
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LoadState {
    #[default]
    Waits,
    /// Home makes it smaller.
    Making,
    /// On its way.
    Coming,
    /// Whole, on this device.
    Here,
    Failed,
}

/// One film or episode, as a list shows it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Load {
    pub id: String,
    pub of: LoadOf,
    pub size: LoadSize,
    pub state: LoadState,
    /// 0 to 1, of what is done now: made or fetched.
    pub part: f32,
    /// All of it, about so many until it begins.
    pub bytes: u64,
    /// Seconds until it is here, when that can be said.
    pub left: Option<u32>,
    /// Why it does not go on: "wifi", "net", "server" (does not answer), "login", "limit" (the owner's), "full", "place" (the card is not there), "busy" (somebody watches), "row" (others come first); of Home "home busy" (it converts for somebody who watches), "home full", "away" (the film is not there), "ffmpeg"; "".
    pub waits: &'static str,
    /// Why it failed.
    pub words: String,
    /// It came by itself, as the next of a show.
    pub auto: bool,
    /// A file, or "".
    pub picture: String,
}

/// A film that plays from this device. As long as this is kept the file stays where it is.
pub struct LoadUse {
    pub file: PathBuf,
    pub page: LoadPage,
    _use: Arc<()>,
}

/// Somebody always has the next few of a show.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LoadFollow {
    pub who: String,
    /// Its episode is the one it begins with when nothing is seen yet; may be none.
    pub of: LoadOf,
    /// So many.
    pub next: u8,
    /// Seen ones go.
    pub seen_go: bool,
}

#[derive(Default)]
struct State {
    /// A number of this queue, so that its folder is never taken for that of another device on the same card.
    me: String,
    /// The folder the app gives when nobody chose one. A phone moves it with every update, so it is not written down by name.
    own: PathBuf,
    /// Where everything lies; and where it lay before, until all of it is moved.
    place: PathBuf,
    was: Option<PathBuf>,
    rules: LoadRules,
    all: BTreeMap<String, One>,
    follows: BTreeMap<String, LoadFollow>,
    /// What Home does not have to keep for this device any more: its number, service and who asked.
    owed: BTreeMap<String, (u16, String)>,
    /// How far somebody was without a connection, for a media server that keeps places itself.
    places: BTreeMap<String, places::Kept>,
    log: Option<Log>,
    // ---- not kept
    used: HashMap<String, Weak<()>>,
    episodes: HashMap<String, (Instant, Vec<Episode>)>,
    /// The one that comes now, how fast, and what it had then.
    now: Option<work::Now>,
    /// What the system fetches in place of this queue, and how far it is.
    handed: BTreeMap<String, u64>,
}

pub struct Loads {
    world: Arc<dyn LoadWorld>,
    state: Mutex<State>,
    /// Held while something is fetched or moved.
    one: Mutex<()>,
    bell: (Mutex<bool>, Condvar),
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}
fn line(k: &str, v: Json) -> String {
    map([("k", text(k)), ("v", v)]).text() + "\n"
}
/// Stands for [`State::own`].
const OWN: &str = ".";
/// Without a file for the gallery of a phone it would show the pictures.
const MARK: &str = ".nomedia";
fn there(root: &Path) -> bool {
    root.join(MARK).is_file()
}
fn prepare(root: &Path) -> io::Result<()> {
    fs::create_dir_all(root.join("more"))?;
    fs::write(root.join(MARK), "")
}

impl State {
    /// The folder of this queue in one that somebody chose.
    fn root(&self, place: &Path) -> PathBuf {
        place.join(format!("LectusPlay-{}", &self.me[..6.min(self.me.len())]))
    }
    /// Its folders, the one of today first.
    fn roots(&self) -> Vec<PathBuf> {
        [Some(&self.place), self.was.as_ref()].into_iter().flatten().map(|p| self.root(p)).collect()
    }
    fn places_line(&self) -> String {
        let t = |p: &Path| if p == self.own { text(OWN) } else { text(&p.to_string_lossy()) };
        line("place", map([("me", text(&self.me)), ("at", t(&self.place)), ("was", self.was.as_deref().map_or(Json::Null, t))]))
    }
    fn whole(&self) -> String {
        let mut s = self.places_line() + &line("rules", self.rules.json());
        self.all.iter().for_each(|(id, o)| s += &line(&format!("load|{id}"), o.json()));
        self.follows.iter().for_each(|(k, f)| s += &line(k, item::follow_json(f)));
        self.owed.iter().for_each(|(id, o)| s += &owed_line(id, o));
        self.places.iter().for_each(|(k, p)| s += &line(k, p.json()));
        s
    }
    fn read(&mut self, j: &Json) {
        let (k, v) = (j.str("k"), j.get("v").unwrap_or(&Json::Null));
        let (what, rest) = k.split_once('|').unwrap_or((k, ""));
        match what {
            "place" => {
                let own = self.own.clone();
                let at = |s: &str| if s == OWN { own.clone() } else { PathBuf::from(s) };
                self.me = v.str("me").into();
                self.place = at(v.str("at"));
                self.was = Some(v.str("was")).filter(|w| !w.is_empty()).map(at);
            }
            "rules" => self.rules = LoadRules::read(v),
            "load" => match One::read(v) {
                Some(o) if item::is_id(rest) => _ = self.all.insert(rest.into(), o),
                _ => _ = self.all.remove(rest),
            },
            "have" => {
                if let (Some(o), Json::Number(n)) = (self.all.get_mut(rest), v) {
                    o.have = n.parse().unwrap_or(0);
                }
            }
            "follow" => match item::read_follow(v) {
                Some(f) => _ = self.follows.insert(k.into(), f),
                None => _ = self.follows.remove(k),
            },
            "owed" => match u16::try_from(v.int("service").unwrap_or(-1)) {
                Ok(s) => _ = self.owed.insert(rest.into(), (s, v.str("who").into())),
                Err(_) => _ = self.owed.remove(rest),
            },
            "at" => match places::Kept::read(v) {
                Some(p) => _ = self.places.insert(k.into(), p),
                None => _ = self.places.remove(k),
            },
            _ => {}
        }
    }
    fn write(&mut self, lines: &str) {
        let long = self.log.as_ref().is_some_and(Log::long);
        let all = if long { self.whole() } else { String::new() };
        // A full disk: what is in memory still counts, and the next line that fits says it again.
        if let Some(l) = &mut self.log {
            let _ = if long { l.anew(&all) } else { l.add(lines) };
        }
    }
    fn keep(&mut self, id: &str) {
        let l = line(&format!("load|{id}"), self.all.get(id).map_or(Json::Null, One::json));
        self.write(&l);
    }
    fn in_use(&self, id: &str) -> bool {
        self.used.get(id).is_some_and(|w| w.strong_count() > 0)
    }
    /// Where its film is, whole.
    fn film(&self, id: &str) -> Option<PathBuf> {
        let o = self.all.get(id).filter(|o| o.here > 0)?;
        self.roots().iter().map(|r| r.join(id).join(format!("film.{}", o.end))).find(|f| f.is_file())
    }
    /// Lets go of a film for one person, or for all. Its files go with the last one. False while somebody watches it.
    fn drop_for(&mut self, id: &str, who: Option<&str>) -> bool {
        let used = self.in_use(id);
        let Some(o) = self.all.get_mut(id) else { return true };
        let left = o.who.keys().filter(|w| who.is_some_and(|x| x != *w)).count();
        if left == 0 && used {
            return false;
        }
        if left > 0 {
            who.and_then(|w| o.who.remove(w));
            self.keep(id);
            return true;
        }
        if !o.remote.is_empty() && !o.told {
            let owed = (o.of.service, o.who.keys().next().cloned().unwrap_or_default());
            let l = owed_line(&o.remote, &owed);
            self.owed.insert(o.remote.clone(), owed);
            self.write(&l);
        }
        // First from the list: what is stopped in between is found and thrown away by `sweep`.
        self.all.remove(id);
        self.keep(id);
        for r in self.roots() {
            let _ = fs::remove_dir_all(r.join(id));
        }
        true
    }
}
fn owed_line(id: &str, o: &(u16, String)) -> String {
    line(&format!("owed|{id}"), map([("service", number(o.0)), ("who", text(&o.1))]))
}

impl Loads {
    /// `file` is the list of this queue, in the app's own folder; `place` is where films go until somebody chooses another.
    pub fn open(file: &Path, place: &Path, world: Arc<dyn LoadWorld>) -> io::Result<Loads> {
        let mut s = State { own: place.into(), ..State::default() };
        let log = Log::each(file, &mut |j| s.read(&j))?;
        s.log = Some(log);
        if s.me.is_empty() {
            let mut b = [0; 8];
            getrandom::getrandom(&mut b).map_err(|_| io::ErrorKind::Other)?;
            (s.me, s.place) = (crate::login::hex(&b), place.into());
            let _ = prepare(&s.root(place));
        }
        // Whole and renamed, but the list was not told any more.
        let roots = s.roots();
        for (id, o) in s.all.iter_mut().filter(|x| x.1.here == 0) {
            if let Some(end) = roots.iter().find_map(|r| fetch::ready(&r.join(id))) {
                (o.end, o.here, o.have) = (end, world.now().max(1), o.bytes);
            }
        }
        let all = s.whole();
        if let Some(l) = &mut s.log {
            let _ = l.anew(&all);
        }
        Ok(Loads { world, state: Mutex::new(s), one: Mutex::default(), bell: Default::default() })
    }
    fn state(&self) -> MutexGuard<'_, State> {
        lock(&self.state)
    }

    pub fn rules(&self) -> LoadRules {
        self.state().rules.clone()
    }
    pub fn set_rules(&self, r: LoadRules) {
        let mut s = self.state();
        let l = line("rules", r.json());
        s.rules = r;
        s.write(&l);
        drop(s);
        self.ring();
    }

    // ---- what somebody wants

    /// Wants this film or episode for somebody. The same one for a second person is the same file. Gives its number, or none when they may not see it.
    pub fn ask(&self, a: LoadAsk) -> Option<String> {
        self.add(&a, false)
    }
    fn add(&self, a: &LoadAsk, auto: bool) -> Option<String> {
        if !self.world.may(&a.who, &a.of) {
            return None;
        }
        let id = a.of.id();
        let now = self.world.now();
        let mut s = self.state();
        let turn = s.all.values().map(|o| o.turn).max().unwrap_or(0) + 1;
        let size = if a.of.song.is_some() { LoadSize::Best } else { a.size.unwrap_or(s.rules.size) };
        let new = !s.all.contains_key(&id);
        let o = s.all.entry(id.clone()).or_insert_with(|| One { of: a.of.clone(), size, sound: a.sound, subtitle: a.subtitle, auto, turn, born: Some(Instant::now()), ..One::default() });
        if a.of.song.is_some() {
            // Its album may have another name now.
            o.of = a.of.clone();
        }
        if new || !auto {
            o.auto &= auto;
            o.failed.clear();
        }
        o.who.entry(a.who.clone()).and_modify(|t| *t = if auto { *t } else { now }).or_insert(now);
        s.keep(&id);
        drop(s);
        self.ring();
        Some(id)
    }
    /// Before all others that wait; and one that failed is tried again.
    pub fn first(&self, id: &str) {
        let mut s = self.state();
        let turn = s.all.values().map(|o| o.turn).min().unwrap_or(0) - 1;
        if let Some(o) = s.all.get_mut(id) {
            (o.turn, o.auto, o.tries, o.again) = (turn, false, 0, None);
            o.failed.clear();
        }
        s.keep(id);
        drop(s);
        self.ring();
    }
    /// This person does not want it any more: stops it, or takes it away. False while somebody watches it.
    pub fn take_away(&self, id: &str, who: &str) -> bool {
        let r = self.state().drop_for(id, Some(who));
        self.ring();
        r
    }
    /// The next few episodes of a show come by themselves; with `next` 0 no more do. What is here stays.
    pub fn follow(&self, f: LoadFollow) {
        let k = item::follow_key(&f);
        let mut s = self.state();
        let l = line(&k, if f.next == 0 { Json::Null } else { item::follow_json(&f) });
        if f.next == 0 {
            s.follows.remove(&k)
        } else {
            s.follows.insert(k, f)
        };
        s.write(&l);
        drop(s);
        self.ring();
    }
    pub fn follows(&self, who: &str) -> Vec<LoadFollow> {
        self.state().follows.values().filter(|f| f.who == who).cloned().collect()
    }

    // ---- who may have what

    /// Those of the household, as Home knows them now: what others had here goes.
    pub fn people(&self, there: &[&str]) {
        let mut s = self.state();
        let gone = |w: &str| !w.is_empty() && !there.contains(&w);
        let l: Vec<(String, String)> = s.all.iter().flat_map(|(id, o)| o.who.keys().filter(|w| gone(w)).map(|w| (id.clone(), w.clone()))).collect();
        for (id, who) in l {
            if !s.drop_for(&id, Some(&who)) {
                // It ends with the film that plays; until then it is nobody's.
                s.all.get_mut(&id).into_iter().for_each(|o| o.who.clear());
                s.keep(&id);
            }
        }
        let f: Vec<String> = s.follows.iter().filter(|x| gone(&x.1.who)).map(|x| x.0.clone()).collect();
        let p: Vec<String> = s.places.iter().filter(|x| gone(&x.1.who)).map(|x| x.0.clone()).collect();
        s.forget(f, p);
    }
    /// This service is not there any more, or this device has left Home: everything of it goes.
    pub fn without(&self, service: u16) {
        let mut s = self.state();
        let l: Vec<String> = s.all.iter().filter(|x| x.1.of.service == service).map(|x| x.0.clone()).collect();
        for id in l {
            if !s.drop_for(&id, None) {
                s.all.get_mut(&id).into_iter().for_each(|o| o.who.clear());
                s.keep(&id);
            }
        }
        let f: Vec<String> = s.follows.iter().filter(|x| x.1.of.service == service).map(|x| x.0.clone()).collect();
        let p: Vec<String> = s.places.iter().filter(|x| x.1.of.service == service).map(|x| x.0.clone()).collect();
        s.forget(f, p);
        let owed: Vec<String> = s.owed.iter().filter(|x| x.1.0 == service).map(|x| x.0.clone()).collect();
        for id in owed {
            s.owed.remove(&id);
            s.write(&line(&format!("owed|{id}"), Json::Null));
        }
    }

    /// Every film and show that is wanted here, whoever asked: for the app, which knows who may see it.
    pub fn titles(&self) -> Vec<LoadOf> {
        let s = self.state();
        s.all.values().map(|o| &o.of).filter(|o| o.song.is_none()).chain(s.follows.values().map(|f| &f.of)).cloned().collect()
    }

    // ---- what is here

    /// All films and episodes that this person may see, in their order: what is on its way first as it comes, then what is here, the newest first.
    pub fn list(&self, who: &str) -> Vec<Load> {
        self.some(who, false)
    }
    /// The songs in the same way.
    pub fn songs(&self, who: &str) -> Vec<Load> {
        self.some(who, true)
    }
    /// The services of all songs, whoever wants them.
    pub fn song_services(&self) -> BTreeSet<u16> {
        self.state().all.values().filter(|o| o.of.song.is_some()).map(|o| o.of.service).collect()
    }
    fn some(&self, who: &str, songs: bool) -> Vec<Load> {
        let net = self.world.net();
        let s = self.state();
        let mut l: Vec<(&String, &One)> = s.all.iter().filter(|(_, o)| o.who.contains_key(who) && o.of.song.is_some() == songs).collect();
        l.retain(|(_, o)| self.world.may(who, &o.of));
        l.sort_by_key(|(_, o)| (o.here > 0, -o.here, o.auto, o.turn));
        l.into_iter().map(|(id, o)| self.shown(&s, id, o, net)).collect()
    }
    /// The same for one title; none when it is not wanted by them, or not theirs to see.
    pub fn get(&self, who: &str, of: &LoadOf) -> Option<Load> {
        let (id, net) = (of.id(), self.world.net());
        let s = self.state();
        let o = s.all.get(&id).filter(|o| o.who.contains_key(who) && self.world.may(who, &o.of))?;
        Some(self.shown(&s, &id, o, net))
    }
    fn shown(&self, s: &State, id: &str, o: &One, net: LoadNet) -> Load {
        let mut l = Load { id: id.into(), of: o.of.clone(), size: o.size, bytes: o.bytes, words: o.failed.clone(), auto: o.auto, ..Load::default() };
        // Of songs there are many, and their covers are found without looking into each page.
        let cover = o.of.song.as_ref().and_then(|x| s.roots().iter().find_map(|r| page::cover(r, &x.picture)));
        l.picture = cover.or_else(|| s.roots().iter().find_map(|r| page::poster(&r.join(id)))).unwrap_or_default();
        if o.here > 0 {
            (l.state, l.part) = (LoadState::Here, 1.);
            l.waits = if s.film(id).is_some() { "" } else { "place" };
            return l;
        }
        let of = |have: u64| if o.bytes > 0 { (have as f64 / o.bytes as f64).min(1.) as f32 } else { 0. };
        l.part = of(o.have);
        if !o.failed.is_empty() {
            l.state = LoadState::Failed;
        } else if let Some(n) = s.now.as_ref().filter(|n| n.id == id) {
            (l.state, l.part, l.left) = (LoadState::Coming, of(n.have), n.left(o.bytes));
        } else if let Some(have) = s.handed.get(id) {
            (l.state, l.part) = (LoadState::Coming, of(*have));
        } else {
            l.waits = match net {
                LoadNet::None => "net",
                LoadNet::Paid if s.rules.wifi_only => "wifi",
                _ if !there(&s.root(&s.place)) => "place",
                _ if o.making.is_some() => o.waits,
                _ if self.world.busy(o.of.service) => "busy",
                _ if !o.waits.is_empty() => o.waits,
                _ => "row",
            };
            if let Some(part) = o.making {
                (l.state, l.part) = (if part > 0. { LoadState::Making } else { LoadState::Waits }, part);
            }
        }
        l
    }
    /// Its page as it was when it was fetched, with files for all pictures.
    pub fn page(&self, id: &str, who: &str) -> Option<LoadPage> {
        let s = self.state();
        s.all.get(id).filter(|o| o.who.contains_key(who) && self.world.may(who, &o.of))?;
        s.roots().iter().find_map(|r| LoadPage::open(r, id))
    }
    /// To play it. None when it is not here, or not theirs.
    pub fn play(&self, id: &str, who: &str) -> Option<LoadUse> {
        let mut s = self.state();
        s.all.get(id).filter(|o| o.who.contains_key(who) && self.world.may(who, &o.of))?;
        let file = s.film(id)?;
        let mark = s.used.get(id).and_then(Weak::upgrade).unwrap_or_default();
        s.used.insert(id.into(), Arc::downgrade(&mark));
        let page = s.roots().iter().find_map(|r| LoadPage::open(r, id)).unwrap_or_default();
        Some(LoadUse { file, page, _use: mark })
    }
    /// The files of these songs, "" for one that is not here or not theirs.
    pub fn song_files(&self, ids: &[String], who: &str) -> Vec<String> {
        let s = self.state();
        let one = |id: &String| {
            s.all.get(id).filter(|o| o.of.song.is_some() && o.who.contains_key(who) && self.world.may(who, &o.of))?;
            Some(s.film(id)?.to_string_lossy().into_owned())
        };
        ids.iter().map(|id| one(id).unwrap_or_default()).collect()
    }
    /// So many bytes are taken, and so many are free there.
    pub fn room(&self) -> (u64, Option<u64>) {
        let s = self.state();
        (s.all.values().map(|o| o.have).sum(), self.world.free(&s.root(&s.place)))
    }
    /// The folder that was chosen, and whether it is there.
    pub fn place(&self) -> (PathBuf, bool) {
        let s = self.state();
        (s.place.clone(), there(&s.root(&s.place)))
    }

    // ---- working

    /// Something outside changed: the network, a card, a place in a film, who may see what.
    pub fn ring(&self) {
        *lock(&self.bell.0) = true;
        self.bell.1.notify_all();
        self.world.changed();
    }
    /// The network or the card is back: what waited longer and longer is tried at once.
    pub fn again(&self) {
        self.state().all.values_mut().for_each(|o| (o.again, o.tries) = (None, 0));
        self.ring();
    }
    /// Works until it is stopped, for an app that stays open. In the background of a phone [`Loads::work`] is better.
    pub fn run(&self, cancel: &Cancel) {
        while !cancel.is_cancelled() {
            *lock(&self.bell.0) = false;
            let end = Instant::now() + self.work(cancel).unwrap_or(Duration::from_secs(1800));
            let mut rung = lock(&self.bell.0);
            while !*rung && !cancel.is_cancelled() && Instant::now() < end {
                rung = self.bell.1.wait_timeout(rung, Duration::from_millis(200)).unwrap_or_else(|e| e.into_inner()).0;
            }
        }
    }
}

impl State {
    fn forget(&mut self, follows: Vec<String>, places: Vec<String>) {
        for k in follows {
            self.follows.remove(&k);
            self.write(&line(&k, Json::Null));
        }
        for k in places {
            self.places.remove(&k);
            self.write(&line(&k, Json::Null));
        }
    }
    /// Throws away what lies here and nobody knows: a stop in the middle of taking something away.
    fn sweep(&self) {
        for r in self.roots().iter().filter(|r| there(r)) {
            let mut used = BTreeSet::new();
            for f in fs::read_dir(r).into_iter().flatten().flatten() {
                let name = f.file_name().to_string_lossy().into_owned();
                if !item::is_id(&name) {
                    continue;
                }
                match self.all.get(&name) {
                    None => _ = fs::remove_dir_all(f.path()),
                    Some(o) => {
                        page::files(&f.path(), &mut used);
                        // A half beside the whole film, from a stop in the middle of moving.
                        if o.here > 0 && fetch::ready(&f.path()).is_some() {
                            let _ = fs::remove_file(f.path().join(fetch::PART));
                        }
                    }
                }
            }
            for f in fs::read_dir(r.join("more")).into_iter().flatten().flatten() {
                if !used.contains(&*f.file_name().to_string_lossy()) {
                    let _ = fs::remove_file(f.path());
                }
            }
        }
    }
}
