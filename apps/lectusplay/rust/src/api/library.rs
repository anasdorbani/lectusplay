//! What the screens can ask for. All services together are one catalog; it is put together again when one is switched on or off, or updated.
use crate::api::depth::{AwardOut, ExtraOut, RoleOut};
use crate::api::discover::{MarkOut, mark};
use crate::api::limits::LimitsIn;
use crate::api::sources::{self, MoreOut, Other, OtherIn};
use crate::api::wants::Wants;
use crate::frb_generated::StreamSink;
use flutter_rust_bridge::frb;
use lectusplay_core as core;
use lectusplay_core::{
    Cancel, Catalog, CatalogOptions, Client, Filter, Kind, Kinds, List, Login, Order, Problem,
    Progress, ServiceName,
};
use std::collections::{HashMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::{BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};

const AGENT: &str = "LectusPlay/1.0";
const HOUR: i64 = 3_600_000;
/// How far ahead programmes can be searched.
const LATER: i64 = 5 * 24 * HOUR;

/// A service as the app remembers it. Either a login with addresses, or the link of a playlist.
#[derive(Clone)]
pub struct ServiceIn {
    pub id: u16,
    pub name: String,
    pub on: bool,
    pub addresses: Vec<String>,
    pub user: String,
    pub password: String,
    pub playlist: String,
    /// The address that worked last.
    pub address: String,
    pub zone: String,
    pub hls_only: bool,
    /// Set when it is no TV service: a media server, a folder and so on (api/sources.rs).
    pub besides: Option<OtherIn>,
}

/// What to remember about a service after signing in.
pub struct Facts {
    pub address: String,
    pub zone: String,
    pub hls_only: bool,
    /// In milliseconds since 1970, 0 when it does not end.
    pub ends: i64,
    pub screens: i32,
}

pub struct Counts {
    pub channels: u32,
    pub movies: u32,
    pub shows: u32,
}

/// 0 signing in, 1 channels, 2 movies, 3 shows, 4 the guide.
pub struct StepOut {
    pub step: u8,
    pub count: u32,
    pub done: bool,
    pub failed: bool,
    pub words: String,
    pub facts: Option<Facts>,
}

pub struct TitleOut {
    pub key: String,
    /// 0 a channel, 1 a movie, 2 a show.
    pub kind: u8,
    pub name: String,
    pub year: i32,
    /// "comedy, crime"; for a channel the name of its group, such as "Sports".
    pub genre: String,
    pub rating: f32,
    pub picture: String,
    pub plot: String,
    pub people: String,
    pub versions: u32,
    pub label: String,
    pub number: i32,
    pub archive_days: u8,
    pub added: i64,
    /// Of a channel: its language, as the chips name it, or "". Of a version: the name of its edition, as its label says it, or "".
    pub region: String,
}

/// A group to choose: a kind of title or a streaming service.
pub struct GroupOut {
    pub name: String,
    /// "g3" for a genre, "a2" for a streaming service, "c17" for a category of the service.
    pub code: String,
    pub count: u32,
}

pub struct EpisodeOut {
    pub id: String,
    pub season: i32,
    pub number: i32,
    pub name: String,
    pub picture: String,
    pub plot: String,
    pub day: String,
    pub seconds: i32,
    pub rating: f32,
    pub times: String,
    /// Those that Home knows.
    pub marks: Vec<MarkOut>,
}

/// How many screens a service counts now, and how many it allows; 0 when it does not say.
pub struct ScreensOut {
    pub used: i32,
    pub of: i32,
}

pub struct DetailsOut {
    pub plot: String,
    pub people: String,
    pub genre: String,
    /// Made to fill a screen; often there is none.
    pub wide: String,
    pub released: String,
    pub seconds: i32,
    pub rating: f32,
    pub times: String,
    pub director: String,
    pub tagline: String,
    /// Its name where it was made, when that is another one.
    pub original: String,
    pub studios: Vec<String>,
    /// "PG-13", as it is written there.
    pub age: String,
    pub countries: Vec<String>,
    pub roles: Vec<RoleOut>,
    pub logo: String,
    pub wides: Vec<String>,
    pub marks: Vec<MarkOut>,
    pub awards: Vec<AwardOut>,
    /// Where the facts are from: a name and a page.
    pub from: Vec<(String, String)>,
    /// Trailers and what else comes with it, see api/depth.rs.
    pub extras: Vec<ExtraOut>,
}

pub struct ProgrammeOut {
    pub name: String,
    pub plot: String,
    pub start: i64,
    pub stop: i64,
}

/// A programme that was found, and where it is on.
pub struct AiringOut {
    pub channel: TitleOut,
    pub programme: ProgrammeOut,
}

pub struct AddressOut {
    pub address: String,
    pub works: bool,
    pub ms: u32,
    pub words: String,
}

pub struct FoundOut {
    pub titles: Vec<TitleOut>,
    pub others: Vec<TitleOut>,
    pub instead: Option<String>,
}

/// Where something plays. It has the login in it: never show or log it.
pub struct PlayOut {
    pub url: String,
    pub agent: String,
    pub referer: String,
    pub more: Option<MoreOut>,
}

pub(crate) struct Service {
    info: ServiceIn,
    client: Option<Arc<Client>>,
    other: Option<Arc<Other>>,
    pub(crate) kept: Arc<Kept>,
}

/// What came with one login. It stays the same one when the service is only renamed or switched, so that an update that runs meanwhile still arrives.
#[frb(ignore)]
#[derive(Default)]
pub(crate) struct Kept {
    /// With the number of its file: 0 channels or a whole playlist, 1 movies, 2 shows.
    lists: Mutex<Vec<(u8, Arc<List>)>>,
    guide: RwLock<HashMap<String, Vec<core::Programme>>>,
    /// Channels the guide does not have, and when the service was asked for them.
    asked: Mutex<HashMap<String, (i64, Vec<core::Programme>)>>,
    /// All channels that its guide has, and when it was read for them.
    guides: Mutex<Option<(i64, Arc<Vec<core::GuideName>>)>>,
    episodes: Mutex<HashMap<String, Arc<Vec<core::Episode>>>>,
    /// What belongs together as each person sees it, and when the server was asked.
    #[allow(clippy::type_complexity)]
    pub(crate) sets: Mutex<HashMap<String, (i64, Arc<Vec<core::jellyfin::Collection>>)>>,
    cancel: Mutex<Cancel>,
}

#[frb(opaque)]
pub struct Core {
    dir: PathBuf,
    services: RwLock<Vec<Arc<Service>>>,
    catalog: RwLock<Arc<Catalog>>,
    /// Held while the catalog is put together, so that the last one is made of what is there last.
    joining: Mutex<()>,
    /// Held while files are written or deleted.
    files: Mutex<()>,
    /// The number of the last search for programmes.
    looking: AtomicU64,
    /// What the viewer wants to see of the lists, see api/wants.rs.
    pub(crate) wants: Mutex<crate::api::wants::Wants>,
    /// What the household and the person made of the channels, see api/channels.rs.
    pub(crate) wanted: Mutex<crate::api::channels::Wanted>,
    line: RwLock<Option<Arc<crate::api::channels::Line>>>,
    /// What the admin lets them see, see api/limits.rs.
    pub(crate) limits: crate::api::limits::Allowed,
}

fn kind(k: u8) -> Kind {
    [Kind::Live, Kind::Movie, Kind::Series][k.min(2) as usize]
}
fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}
fn genre_words(bits: u32) -> String {
    // "Movies" and "General" say nothing about a movie.
    core::GENRES
        .iter()
        .enumerate()
        .filter(|(i, g)| bits >> i & 1 == 1 && **g != "Movies" && **g != "General")
        .take(2)
        .map(|(_, g)| g.to_lowercase())
        .collect::<Vec<_>>()
        .join(", ")
}
pub(crate) fn out(t: core::Title, label: String) -> TitleOut {
    let group = || {
        core::GENRES
            .iter()
            .enumerate()
            .find(|(i, _)| t.genres >> i & 1 == 1)
            .map(|(_, g)| g.to_string())
            .unwrap_or_default()
    };
    TitleOut {
        genre: if t.kind == Kind::Live {
            group()
        } else {
            genre_words(t.genres)
        },
        region: if t.kind == Kind::Live {
            core::region_name(t.language).into()
        } else {
            String::new()
        },
        key: t.key,
        kind: t.kind as u8,
        name: t.name,
        year: t.year,
        rating: t.rating,
        picture: sources::picture(&t.icon.unwrap_or_default()),
        plot: t.plot.unwrap_or_default(),
        people: t.people.unwrap_or_default(),
        versions: t.versions,
        label,
        number: t.channel_number,
        archive_days: t.archive_days,
        added: t.added,
    }
}
pub(crate) fn plain(t: core::Title) -> TitleOut {
    out(t, String::new())
}
pub(crate) fn episode_out(e: &core::Episode) -> EpisodeOut {
    EpisodeOut {
        id: e.id.clone(),
        season: e.season,
        number: e.number,
        name: e.title.clone(),
        picture: sources::picture(&e.picture),
        plot: e.plot.clone(),
        day: e.day.clone(),
        seconds: e.seconds,
        rating: e.rating,
        times: e.times.clone(),
        marks: e.marks.iter().cloned().map(mark).collect(),
    }
}
fn programme(p: core::Programme) -> ProgrammeOut {
    ProgrammeOut {
        name: p.title,
        plot: p.text.unwrap_or_default(),
        start: p.start,
        stop: p.stop,
    }
}
pub(crate) fn words(p: Problem) -> String {
    p.words
}

impl Service {
    fn file(&self, dir: &Path, what: &str) -> PathBuf {
        dir.join(format!("{}-{what}", self.info.id))
    }
    pub(crate) fn number(&self) -> u16 {
        self.info.id
    }
    /// Whom to ask about this title: a media server, or Home when it has a library. A list from before that names its files itself.
    pub(crate) fn server(
        &self,
        t: &core::Title,
        who: &str,
    ) -> Option<Result<Arc<core::jellyfin::MediaServer>, Problem>> {
        let old = || t.url.is_some() || self.lists().iter().any(|l| !l.episodes(&t.id).is_empty());
        self.other
            .as_ref()
            .filter(|o| !matches!(***o, Other::Home(_)) || !old())?
            .server(self.info.id, who)
    }
    fn lists(&self) -> Vec<Arc<List>> {
        self.kept
            .lists
            .lock()
            .unwrap()
            .iter()
            .map(|l| l.1.clone())
            .collect()
    }
}

/// Written beside and then renamed, so that a stop in the middle leaves the old one. There are logins in it, so nobody else may read it, not even for a moment.
fn write(
    to: &Path,
    f: impl FnOnce(&mut BufWriter<File>) -> std::io::Result<()>,
) -> std::io::Result<()> {
    let mut part = to.as_os_str().to_owned();
    part.push(".part");
    let _ = fs::remove_file(&part);
    let mut o = OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    let mut w = BufWriter::new(o.open(&part)?);
    f(&mut w)?;
    w.flush()?;
    w.get_ref().sync_all()?;
    fs::rename(part, to)
}

/// Keeps a text with logins in it: whole or not at all, and only for the owner of the device.
pub fn write_private(path: String, text: String) -> Result<(), String> {
    write(Path::new(&path), |w| w.write_all(text.as_bytes())).map_err(|e| e.kind().to_string())
}

impl Core {
    /// `dir` is a folder only for the lists.
    pub fn open(dir: String) -> Core {
        let dir = PathBuf::from(dir);
        let _ = fs::create_dir_all(&dir);
        Core::empty(dir)
    }

    /// All services the app knows. Reads what was kept of them, so everything is there without asking the services.
    pub fn set_services(&self, all: Vec<ServiceIn>) {
        let old = self.services.read().unwrap().clone();
        let new: Vec<_> = all
            .into_iter()
            .map(|s| {
                let same = old.iter().find(|o| {
                    o.info.id == s.id
                        && o.info.addresses == s.addresses
                        && o.info.user == s.user
                        && o.info.password == s.password
                        && o.info.playlist == s.playlist
                        && o.info.besides == s.besides
                });
                if let Some(o) = same {
                    return Arc::new(Service {
                        info: s,
                        client: o.client.clone(),
                        other: o.other.clone(),
                        kept: o.kept.clone(),
                    });
                }
                let other = Other::of(&s).map(Arc::new);
                let client = (s.playlist.is_empty() && other.is_none()).then(|| {
                    let c = Client::new(
                        s.id,
                        Login {
                            addresses: s.addresses.clone(),
                            user: s.user.clone(),
                            password: s.password.clone(),
                        },
                        AGENT,
                    );
                    c.use_address(&s.address);
                    c.restore(&core::Account {
                        zone: s.zone.clone(),
                        hls_only: s.hls_only,
                        ..Default::default()
                    });
                    Arc::new(c)
                });
                let n = Service {
                    info: s,
                    client,
                    other,
                    kept: Arc::default(),
                };
                if let Some(l) = n.other.as_ref().and_then(|o| o.at_once(n.info.id)) {
                    n.kept.lists.lock().unwrap().push((0, Arc::new(l)));
                    return Arc::new(n);
                }
                for k in 0..3u8 {
                    if let Ok(x) = File::open(n.file(&self.dir, &k.to_string()))
                        .and_then(|f| List::load(n.info.id, BufReader::new(f)))
                    {
                        n.kept.lists.lock().unwrap().push((k, Arc::new(x)));
                    }
                }
                if let Ok(g) = File::open(n.file(&self.dir, "guide"))
                    .and_then(|f| core::load_guide_file(BufReader::new(f)))
                {
                    *n.kept.guide.write().unwrap() = by_channel(g);
                }
                Arc::new(n)
            })
            .collect();
        *self.services.write().unwrap() = new.clone();
        {
            let _one = self.files.lock().unwrap();
            for o in &old {
                if !new.iter().any(|n| Arc::ptr_eq(&n.kept, &o.kept)) {
                    o.kept.cancel.lock().unwrap().cancel();
                }
                if !new.iter().any(|n| n.info.id == o.info.id) {
                    for w in ["0", "1", "2", "guide"] {
                        let _ = fs::remove_file(o.file(&self.dir, w));
                    }
                }
            }
        }
        self.join();
    }

    /// The same services for somebody else, with limits and wishes of their own, for the web app of Home: the lists are there only once.
    /// `on` are the services this one uses.
    #[frb(ignore)]
    pub fn beside(&self, on: &[u16], limits: Option<LimitsIn>, wants: Wants, who: &str) -> Core {
        let one = |s: &Arc<Service>| {
            let info = ServiceIn {
                on: on.contains(&s.info.id),
                ..s.info.clone()
            };
            Arc::new(Service {
                info,
                client: s.client.clone(),
                other: s.other.clone(),
                kept: s.kept.clone(),
            })
        };
        let services = self
            .services
            .read()
            .unwrap()
            .iter()
            .filter(|s| {
                limits
                    .as_ref()
                    .and_then(|l| l.services.as_ref())
                    .is_none_or(|l| l.contains(&s.info.id))
            })
            .map(one)
            .collect();
        let c = Core {
            services: RwLock::new(services),
            wants: Mutex::new(wants),
            limits: self.limits.beside(limits, who),
            ..Core::empty(self.dir.clone())
        };
        c.join();
        c
    }
    #[frb(ignore)]
    fn empty(dir: PathBuf) -> Core {
        Core {
            dir,
            services: RwLock::default(),
            catalog: RwLock::new(Arc::new(Catalog::new(vec![], &CatalogOptions::default()))),
            joining: Mutex::default(),
            wanted: Mutex::default(),
            line: RwLock::default(),
            files: Mutex::default(),
            looking: AtomicU64::new(0),
            wants: Mutex::default(),
            limits: Default::default(),
        }
    }
    #[frb(ignore)]
    pub fn again(&self) {
        self.join();
    }

    pub(crate) fn join(&self) {
        let _one = self.joining.lock().unwrap();
        let c = Arc::new(self.made(self.limits.now()));
        *self.catalog.write().unwrap() = c.clone();
        *self.line.write().unwrap() = self.line_for(&c);
        std::thread::spawn(move || c.prepare_search());
    }
    /// Only the rules about channels are others.
    pub(crate) fn line_again(&self) {
        let _one = self.joining.lock().unwrap();
        *self.line.write().unwrap() = self.line_for(&self.all());
    }
    pub(crate) fn line(&self) -> Option<Arc<crate::api::channels::Line>> {
        self.line.read().unwrap().clone()
    }
    /// The lists with channels of all services that are on.
    pub(crate) fn live_lists(&self) -> Vec<Arc<List>> {
        self.services
            .read()
            .unwrap()
            .iter()
            .filter(|s| s.info.on)
            .flat_map(|s| s.lists())
            .filter(|l| l.has(Kind::Live))
            .collect()
    }
    /// All channels, as they are shown.
    fn channels(&self) -> Vec<core::Title> {
        let c = self.all();
        self.shown_channels(&c, c.list_titles(&base(Kind::Live), 0, usize::MAX).0)
    }
    #[frb(ignore)]
    pub(crate) fn made(&self, limited: Option<core::Limited>) -> Catalog {
        let s = self.services.read().unwrap().clone();
        let on: Vec<_> = s.iter().filter(|s| s.info.on).collect();
        let lists = on.iter().flat_map(|s| s.lists()).collect();
        let names = on
            .iter()
            .map(|s| ServiceName {
                service: s.info.id,
                name: s.info.name.clone(),
            })
            .collect();
        let options = CatalogOptions {
            service_names: names,
            limited,
            ..self.wants.lock().unwrap().catalog()
        };
        Catalog::new(lists, &options)
    }

    /// All lists of a service, or None when there is no such service.
    pub(crate) fn lists_of(&self, service: u16) -> Option<Vec<Arc<List>>> {
        self.service(service).map(|s| s.lists())
    }

    /// Writes files of this service, unless it was stopped, removed or given another login meanwhile.
    fn keep(&self, s: &Service, cancel: &Cancel, f: impl FnOnce()) -> bool {
        let _one = self.files.lock().unwrap();
        let there = !cancel.is_cancelled()
            && self
                .service(s.info.id)
                .is_some_and(|n| Arc::ptr_eq(&n.kept, &s.kept));
        if there {
            f();
        }
        there
    }

    /// What a service is when it is no TV service.
    pub(crate) fn other(&self, service: u16) -> Option<Arc<Other>> {
        self.service(service).and_then(|s| s.other.clone())
    }
    /// Puts a list that was read again in the place of the old one; false when nothing is new in it.
    pub(crate) fn swap(&self, service: u16, of: &Arc<Other>, l: List) -> bool {
        let Some(s) = self
            .service(service)
            .filter(|s| s.other.as_ref().is_some_and(|o| Arc::ptr_eq(o, of)))
        else {
            return false;
        };
        if s.lists().first().is_some_and(|o| o.like(&l)) {
            return false;
        }
        let l = Arc::new(l);
        let there = self.keep(&s, &Cancel::new(), || {
            let _ = write(&s.file(&self.dir, "0"), |w| l.save(w));
            *s.kept.lists.lock().unwrap() = vec![(0, l.clone())];
            s.kept.sets.lock().unwrap().clear();
        });
        if there {
            s.kept.episodes.lock().unwrap().clear();
            self.join();
        }
        there
    }

    /// What the guide that was fetched has under this name, without asking anybody.
    #[frb(ignore)]
    pub fn known_guide(&self, service: u16, name: &str) -> Vec<ProgrammeOut> {
        let l = self
            .service(service)
            .and_then(|s| {
                s.kept
                    .guide
                    .read()
                    .unwrap()
                    .get(&name.to_lowercase())
                    .cloned()
            })
            .unwrap_or_default();
        l.into_iter().map(programme).collect()
    }

    pub(crate) fn all(&self) -> Arc<Catalog> {
        self.catalog.read().unwrap().clone()
    }
    fn service(&self, id: u16) -> Option<Arc<Service>> {
        self.services
            .read()
            .unwrap()
            .iter()
            .find(|s| s.info.id == id)
            .cloned()
    }

    /// Comes before each refresh, and ends one that still runs. At once, so that a stop that follows is meant for the new one, however late that begins.
    #[frb(sync)]
    pub fn ready(&self, service: u16) {
        if let Some(s) = self.service(service) {
            let mut c = s.kept.cancel.lock().unwrap();
            c.cancel();
            *c = Cancel::new();
        }
    }

    /// Signs in and fetches everything, telling how far it is. What is already there stays until the new list came whole.
    /// The first word about step 4 means that the lists are there; it does not come when there is none.
    pub fn refresh(&self, service: u16, sink: StreamSink<StepOut>) {
        let Some(s) = self.service(service) else {
            return;
        };
        let cancel = s.kept.cancel.lock().unwrap().clone();
        let tell = |step, count, done, failed, words: String, facts| {
            drop(sink.add(StepOut {
                step,
                count,
                done,
                failed,
                words,
                facts,
            }))
        };
        let count = |step: u8| {
            let sink = &sink;
            move |p: Progress| {
                let (count, words) = match p {
                    Progress::Count(n) => (n, String::new()),
                    Progress::Retry(n) => (0, format!("Cut off, try {n}")),
                    Progress::Moved(h) => (0, format!("Now at {h}")),
                };
                let _ = sink.add(StepOut {
                    step,
                    count,
                    done: false,
                    failed: false,
                    words,
                    facts: None,
                });
            }
        };
        tell(0, 0, false, false, String::new(), None);
        let mut lists: Vec<(u8, Arc<List>)> = vec![];
        let mut came = false;
        if let Some(o) = &s.other {
            let had = s.kept.lists.lock().unwrap().clone();
            let Some(l) = o.refresh(service, &had, &cancel, &|x| drop(sink.add(x))) else {
                return;
            };
            (lists, came) = (l, true);
        } else if let Some(c) = &s.client {
            match c.sign_in(&cancel) {
                Err(p) => return tell(0, 0, false, true, words(p), None),
                Ok(a) => tell(
                    0,
                    0,
                    true,
                    false,
                    String::new(),
                    Some(Facts {
                        address: c.address(),
                        zone: a.zone,
                        hls_only: a.hls_only,
                        ends: a.expires,
                        screens: a.screens,
                    }),
                ),
            }
            for k in 0..3u8 {
                tell(k + 1, 0, false, false, String::new(), None);
                match c.load(kind(k), &cancel, &count(k + 1)) {
                    Err(p) => {
                        let stop = p.kind == core::ProblemKind::Cancelled;
                        tell(k + 1, 0, false, true, words(p), None);
                        if stop {
                            return;
                        }
                        // A service without shows is still a service: keep what there was.
                        lists.extend(
                            s.kept
                                .lists
                                .lock()
                                .unwrap()
                                .iter()
                                .find(|l| l.0 == k)
                                .cloned(),
                        );
                    }
                    Ok(l) => {
                        came = true;
                        tell(k + 1, l.len() as u32, true, false, String::new(), None);
                        lists.push((k, Arc::new(l)));
                    }
                }
            }
        } else {
            match core::load_playlist(service, &s.info.playlist, AGENT, &cancel, &count(1)) {
                Err(p) => return tell(0, 0, false, true, words(p), None),
                Ok(l) => {
                    came = true;
                    tell(0, 0, true, false, String::new(), None);
                    tell(1, l.len() as u32, true, false, String::new(), None);
                    lists.push((0, Arc::new(l)));
                }
            }
        }
        let kept = came
            && self.keep(&s, &cancel, || {
                for k in 0..3u8 {
                    let to = s.file(&self.dir, &k.to_string());
                    match lists.iter().find(|l| l.0 == k) {
                        Some((_, l)) => drop(write(&to, |w| l.save(w))),
                        None => drop(fs::remove_file(to)),
                    }
                }
                *s.kept.lists.lock().unwrap() = lists;
            });
        if !kept {
            return;
        }
        s.kept.episodes.lock().unwrap().clear();
        s.kept.asked.lock().unwrap().clear();
        self.join();
        tell(4, 0, false, false, String::new(), None);
        match self.fetch_guide(&s, &cancel, &count(4)) {
            Ok(n) => tell(4, n, true, false, String::new(), None),
            Err(p) => tell(4, 0, false, true, words(p), None),
        }
    }

    /// Only the guide, such as after its link was changed; the lists stay as they are.
    pub fn refresh_guide(&self, service: u16) -> Result<u32, String> {
        let s = self.service(service).ok_or("This service is gone.")?;
        let cancel = s.kept.cancel.lock().unwrap().clone();
        self.fetch_guide(&s, &cancel, &|_| {}).map_err(words)
    }

    fn fetch_guide(
        &self,
        s: &Service,
        cancel: &Cancel,
        on: &(dyn Fn(Progress) + Send + Sync),
    ) -> Result<u32, Problem> {
        let lists = s.lists();
        let mut channels = core::guide_channels(&lists);
        channels.extend(self.chosen_guides(s.info.id));
        let mut g = self.read_guide(s, &lists, &channels, cancel, on)?;
        let n = g.len() as u32;
        self.keep(s, cancel, || {
            // Beyond two days only the titles are looked at.
            let far = now() + 48 * HOUR;
            g.iter_mut()
                .filter(|p| p.start > far)
                .for_each(|p| p.text = None);
            let _ = write(&s.file(&self.dir, "guide"), |w| core::save_guide(&g, w));
            *s.kept.guide.write().unwrap() = by_channel(g);
        });
        Ok(n)
    }
    /// A link of the viewer's own.
    fn own_guide(&self, s: &Service) -> Option<String> {
        self.wants
            .lock()
            .unwrap()
            .guides
            .iter()
            .find(|g| g.service == s.info.id)
            .map(|g| g.link.clone())
            .filter(|l| !l.is_empty())
    }
    fn read_guide(
        &self,
        s: &Service,
        lists: &[Arc<List>],
        channels: &HashSet<String>,
        cancel: &Cancel,
        on: &(dyn Fn(Progress) + Send + Sync),
    ) -> Result<Vec<core::Programme>, Problem> {
        // One after the other: both hold what is wanted.
        let back = self.wants.lock().unwrap().guide_days.max(1) as i64;
        let own = self.own_guide(s);
        let (from, to) = (now() - back * 24 * HOUR, now() + LATER);
        Ok(match &s.client {
            Some(c) => c.guide(own, channels, from, to, cancel, on)?,
            None if s.other.as_ref().is_some_and(|o| o.media().is_some()) => s
                .other
                .as_ref()
                .and_then(|o| o.media())
                .unwrap()
                .guide(channels, now() - 2 * HOUR, now() + 48 * HOUR, cancel, on)?,
            None => {
                let url = own
                    .or_else(|| lists.first().map(|l| l.guide_url().to_string()))
                    .unwrap_or_default();
                if url.is_empty() {
                    vec![]
                } else {
                    core::load_guide(
                        &url,
                        lists[0].headers_for(&url),
                        AGENT,
                        channels,
                        from,
                        to,
                        cancel,
                        on,
                    )?
                }
            }
        })
    }

    /// The channels of the guide of a service, to choose one by hand. Not `far`: only those that are here already, by the names of the channels that have them.
    pub(crate) fn guide_names(
        &self,
        s: &Service,
        far: bool,
    ) -> Result<Arc<Vec<core::GuideName>>, Problem> {
        let lists = s.lists();
        if let Some((_, l)) = s
            .kept
            .guides
            .lock()
            .unwrap()
            .as_ref()
            .filter(|x| now() - x.0 < 24 * HOUR)
        {
            return Ok(l.clone());
        }
        let known = || {
            let guide = s.kept.guide.read().unwrap();
            let mut m: HashMap<&str, Vec<String>> = HashMap::new();
            for c in lists
                .iter()
                .flat_map(|l| core::channels_of("", l).0)
                .filter(|c| guide.contains_key(c.guide))
            {
                m.entry(c.guide).or_default().push(c.name.into());
            }
            let mut l: Vec<_> = m
                .into_iter()
                .map(|(id, names)| core::GuideName {
                    id: id.into(),
                    names,
                })
                .collect();
            l.sort_by(|a, b| a.id.cmp(&b.id));
            Arc::new(l)
        };
        if !far || s.other.as_ref().is_some_and(|o| o.media().is_some()) {
            return Ok(known());
        }
        let (cancel, own, on) = (
            s.kept.cancel.lock().unwrap().clone(),
            self.own_guide(s),
            |_: Progress| {},
        );
        let l = match (&s.client, own) {
            (Some(c), None) => c.guide_names(&cancel, &on)?,
            (_, own) => {
                let url = own
                    .or_else(|| lists.first().map(|l| l.guide_url().to_string()))
                    .unwrap_or_default();
                if url.is_empty() {
                    return Ok(known());
                }
                core::load_guide_names(
                    &url,
                    lists.first().and_then(|l| l.headers_for(&url)),
                    AGENT,
                    &cancel,
                    &on,
                )?
            }
        };
        let l = Arc::new(l);
        *s.kept.guides.lock().unwrap() = Some((now(), l.clone()));
        Ok(l)
    }
    /// Reads what these channels of the guide say, beside what is there. Until the next update, unless one of them is chosen.
    pub(crate) fn more_guides(
        &self,
        s: &Service,
        ids: HashSet<String>,
        cancel: &Cancel,
    ) -> Result<(), Problem> {
        let new: HashSet<String> = {
            let g = s.kept.guide.read().unwrap();
            ids.into_iter().filter(|i| !g.contains_key(i)).collect()
        };
        if new.is_empty() {
            return Ok(());
        }
        let g = by_channel(self.read_guide(s, &s.lists(), &new, cancel, &|_| {})?);
        s.kept.guide.write().unwrap().extend(g);
        Ok(())
    }

    #[frb(sync)]
    pub fn stop(&self, service: u16) {
        if let Some(s) = self.service(service) {
            s.kept.cancel.lock().unwrap().cancel();
        }
    }

    pub fn counts(&self, service: u16) -> Counts {
        let mut c = Counts {
            channels: 0,
            movies: 0,
            shows: 0,
        };
        let Some(s) = self.service(service) else {
            return c;
        };
        for (k, l) in s.kept.lists.lock().unwrap().iter() {
            if s.client.is_some() {
                // One kind in each list, and some services put titles in no category at all.
                *[&mut c.channels, &mut c.movies, &mut c.shows][*k as usize] = l.len() as u32;
                continue;
            }
            if s.other.is_some() {
                // A folder has no categories.
                for (n, k) in [
                    (&mut c.channels, Kind::Live),
                    (&mut c.movies, Kind::Movie),
                    (&mut c.shows, Kind::Series),
                ] {
                    *n += l.count(k) as u32;
                }
                continue;
            }
            for x in l.categories() {
                *match x.kind {
                    Kind::Live => &mut c.channels,
                    Kind::Movie => &mut c.movies,
                    Kind::Series => &mut c.shows,
                } += x.count;
            }
        }
        c
    }

    pub fn check_addresses(&self, service: u16) -> Vec<AddressOut> {
        let Some(s) = self.service(service) else {
            return vec![];
        };
        if let Some(m) = s.other.as_ref().and_then(|o| o.media()) {
            return m
                .check_addresses(&Cancel::new())
                .into_iter()
                .map(|(address, ms, words)| AddressOut {
                    address,
                    works: ms.is_some(),
                    ms: ms.unwrap_or(0),
                    words,
                })
                .collect();
        }
        let Some(c) = &s.client else { return vec![] };
        c.check_addresses(&Cancel::new())
            .into_iter()
            .map(|a| AddressOut {
                address: a.address,
                works: a.works,
                ms: a.milliseconds,
                words: a.words,
            })
            .collect()
    }

    /// The kinds of title there are, then the streaming services; nothing with less than three.
    pub fn groups(&self, of: u8) -> Vec<GroupOut> {
        let c = self.all();
        let k = kind(of);
        // Without the hidden ones, when there are any.
        let live = (k == Kind::Live && self.line().is_some()).then(|| self.channels());
        let mut l = vec![];
        for (i, g) in core::GENRES.iter().enumerate() {
            if k != Kind::Live && matches!(*g, "Movies" | "General") {
                continue;
            }
            let n = match &live {
                Some(l) => l.iter().filter(|t| t.genres >> i & 1 == 1).count(),
                None => {
                    c.list_titles(
                        &Filter {
                            genre: Some(i as u8),
                            ..base(k)
                        },
                        0,
                        0,
                    )
                    .1
                }
            };
            if n >= 3 {
                l.push(GroupOut {
                    name: g.to_string(),
                    code: format!("g{i}"),
                    count: n as u32,
                });
            }
        }
        if k != Kind::Live {
            l.extend(c.app_shelves(k).into_iter().map(|a| GroupOut {
                name: a.name,
                code: format!("a{}", a.app),
                count: a.count,
            }));
        }
        l
    }

    pub fn titles(&self, of: u8, group: String, order: u8, from: u32, most: u32) -> Vec<TitleOut> {
        let mut f = base(kind(of));
        f.order = match order {
            1 => Order::Newest,
            2 => Order::Name,
            3 => Order::Rating,
            4 => Order::Known,
            _ => Order::Service,
        };
        let n = group.get(1..).and_then(|n| n.parse::<u32>().ok());
        match group.as_bytes().first() {
            Some(b'g') => f.genre = n.map(|n| n as u8),
            Some(b'a') => f.app = n.map(|n| n as u8),
            Some(b'c') => f.category = n,
            _ => {}
        }
        let c = self.all();
        if f.kind == Kind::Live && self.line().is_some() {
            // What is hidden goes before the pages are counted.
            let l = self.shown_channels(&c, c.list_titles(&f, 0, usize::MAX).0);
            return l
                .into_iter()
                .skip(from as usize)
                .take(most as usize)
                .map(plain)
                .collect();
        }
        c.list_titles(&f, from as usize, most as usize)
            .0
            .into_iter()
            .map(plain)
            .collect()
    }

    pub fn title(&self, key: String) -> Option<TitleOut> {
        self.all().find_key(&key).map(|t| plain(self.dressed(t)))
    }
    /// The entry that stands for this title and its other versions.
    pub fn head(&self, key: String) -> Option<TitleOut> {
        let c = self.all();
        c.find_key(&key)
            .and_then(|t| c.head(t.number))
            .map(|t| plain(self.dressed(t)))
    }
    /// `language` is the one to put first, by its English name; anything else for none.
    pub fn versions(&self, key: String, language: String) -> Vec<TitleOut> {
        let c = self.all();
        let l = core::LANGUAGES
            .iter()
            .position(|x| x.eq_ignore_ascii_case(&language))
            .unwrap_or(0) as u8;
        let Some(t) = c.find_key(sources::low(&key).0) else {
            return vec![];
        };
        c.versions(t.number, l)
            .into_iter()
            .map(|v| TitleOut {
                region: v.edition,
                ..out(v.title, v.label)
            })
            .collect()
    }

    /// Of the same kind, and of about the same time when there are enough.
    pub fn similar(&self, key: String, most: u32) -> Vec<TitleOut> {
        let c = self.all();
        let Some(t) = c.find_key(&key).and_then(|t| c.head(t.number)) else {
            return vec![];
        };
        let g = (0..core::GENRES.len() as u8).rev().find(|g| {
            t.genres >> g & 1 == 1 && !matches!(core::GENRES[*g as usize], "Movies" | "General")
        });
        let mut l = c
            .list_titles(
                &Filter {
                    genre: g,
                    order: Order::Known,
                    ..base(t.kind)
                },
                0,
                400,
            )
            .0;
        l.retain(|x| x.number != t.number && x.icon.is_some());
        l.sort_by_key(|x| (x.year - t.year).abs() / 8);
        l.truncate(most as usize);
        l.into_iter().map(plain).collect()
    }

    pub fn find(&self, text: String, live: bool, movies: bool, shows: bool, most: u32) -> FoundOut {
        let c = self.all();
        let mut f = c.search(
            &text,
            Kinds {
                live,
                movies,
                series: shows,
            },
            most as usize,
        );
        core::order_channels(&mut f.hits);
        // A channel is also found by the name that somebody here gave it.
        let mut had = HashSet::new();
        let renamed = if live { self.renamed(&text) } else { vec![] };
        let titles = renamed
            .into_iter()
            .chain(
                f.hits
                    .into_iter()
                    .filter_map(|h| self.shown_one(&c, h.title)),
            )
            .filter(|t| had.insert(t.key.clone()))
            .map(plain)
            .collect();
        FoundOut {
            titles,
            others: f
                .others
                .into_iter()
                .filter_map(|h| self.shown_one(&c, h.title))
                .map(plain)
                .collect(),
            instead: f.instead,
        }
    }

    /// What channels show with these words in the title, from now to five days ahead, the soonest first. A new search ends the one before; so does an empty one.
    pub fn airings(&self, text: String, most: u32) -> Vec<AiringOut> {
        let mine = self.looking.fetch_add(1, Relaxed) + 1;
        let over = || self.looking.load(Relaxed) != mine;
        let mut l: Vec<(usize, ProgrammeOut)> = vec![];
        if text.trim().is_empty() {
            return vec![];
        }
        let channels = self.channels();
        let services: Vec<_> = self
            .services
            .read()
            .unwrap()
            .iter()
            .filter(|s| s.info.on)
            .cloned()
            .collect();
        for s in services {
            let guide = s.kept.guide.read().unwrap();
            let mut seen = HashSet::new();
            let shown = channels
                .iter()
                .enumerate()
                .filter(|(_, t)| t.service == s.info.id)
                .filter_map(|(i, t)| {
                    let e = t.epg.as_deref()?.to_lowercase();
                    let (e, g) = guide.get_key_value(&e)?;
                    seen.insert(e).then_some((i, &g[..]))
                });
            let found =
                core::find_airings(shown, &text, now(), now() + LATER, most as usize, &over);
            l.extend(found.into_iter().map(|(i, p)| (i, programme(p.clone()))));
            if over() {
                return vec![];
            }
        }
        for (i, p) in &mut l {
            let by = self.moved(&channels[*i].key).0;
            (p.start, p.stop) = (p.start + by, p.stop + by);
        }
        l.sort_by_key(|x| x.1.start);
        l.truncate(most as usize);
        l.into_iter()
            .map(|(i, p)| AiringOut {
                channel: plain(channels[i].clone()),
                programme: p,
            })
            .collect()
    }

    /// All programmes that begin between these times, each with the place of its channel in the list. For api/discover.rs.
    pub(crate) fn shown(
        &self,
        from: i64,
        to: i64,
    ) -> (Vec<core::Title>, Vec<(usize, core::Programme)>) {
        let channels = self.channels();
        let services: Vec<_> = self
            .services
            .read()
            .unwrap()
            .iter()
            .filter(|s| s.info.on)
            .cloned()
            .collect();
        let mut l = vec![];
        for s in services {
            let guide = s.kept.guide.read().unwrap();
            let mut seen = HashSet::new();
            for (i, t) in channels
                .iter()
                .enumerate()
                .filter(|(_, t)| t.service == s.info.id)
            {
                let Some(g) = t
                    .epg
                    .as_deref()
                    .map(str::to_lowercase)
                    .filter(|e| seen.insert(e.clone()))
                    .and_then(|e| guide.get(&e))
                else {
                    continue;
                };
                let by = self.moved(&t.key).0;
                l.extend(
                    g.iter()
                        .map(|p| core::Programme {
                            start: p.start + by,
                            stop: p.stop + by,
                            ..p.clone()
                        })
                        .filter(|p| (from..to).contains(&p.start))
                        .map(|p| (i, p)),
                );
            }
        }
        (channels, l)
    }

    pub fn details(&self, key: String) -> Result<DetailsOut, String> {
        self.said(&key).map(super::depth::details)
    }
    pub(crate) fn said(&self, key: &str) -> Result<core::MovieDetails, String> {
        let (s, t) = self.place(key)?;
        match (&s.client, s.server(&t, &self.who())) {
            (Some(c), _) if t.kind == Kind::Movie => c.movie(&t, &Cancel::new()),
            (_, Some(m)) => m.map_err(words)?.details(&t.id, &Cancel::new()),
            _ => return Err("Nothing more is known about it.".into()),
        }
        .map_err(words)
    }

    pub fn episodes(&self, key: String) -> Result<Vec<EpisodeOut>, String> {
        Ok(self.episode_list(&key)?.iter().map(episode_out).collect())
    }

    /// Asks the service of this title. For the player's "Close other connections".
    pub fn screens(&self, key: String) -> Result<ScreensOut, String> {
        let (s, _) = self.place(&key)?;
        let Some(c) = &s.client else {
            return Err("This service does not count screens.".into());
        };
        c.sign_in(&Cancel::new())
            .map(|a| ScreensOut {
                used: a.used,
                of: a.screens,
            })
            .map_err(words)
    }

    pub(crate) fn episode_list(&self, key: &str) -> Result<Arc<Vec<core::Episode>>, String> {
        let (s, t) = self.place(key)?;
        // Home gives each person only what they may see, and that may change any time.
        let keep = !s
            .other
            .as_ref()
            .is_some_and(|o| matches!(**o, Other::Home(_)));
        if let Some(l) = s.kept.episodes.lock().unwrap().get(key).filter(|_| keep) {
            return Ok(l.clone());
        }
        let l = Arc::new(match &s.client {
            Some(c) => c.episodes(&t, &Cancel::new()).map_err(words)?,
            None if let Some(m) = s.server(&t, &self.who()) => m
                .map_err(words)?
                .episodes(&t.id, &Cancel::new())
                .map_err(words)?,
            None => s
                .lists()
                .iter()
                .flat_map(|l| l.episodes(&t.id))
                .map(|e| core::Episode {
                    id: e.id,
                    season: e.season,
                    number: e.number,
                    title: e.title,
                    ..Default::default()
                })
                .collect(),
        });
        if keep {
            s.kept
                .episodes
                .lock()
                .unwrap()
                .insert(key.into(), l.clone());
        }
        Ok(l)
    }

    pub(crate) fn place(&self, key: &str) -> Result<(Arc<Service>, core::Title), String> {
        let t = self
            .all()
            .find_key(sources::low(key).0)
            .ok_or("This title is no longer there.")?;
        Ok((self.service(t.service).ok_or("This service is gone.")?, t))
    }

    /// What a channel shows, from two days ago to five days ahead. Asks the service when its guide has nothing.
    pub fn guide(&self, key: String) -> Vec<ProgrammeOut> {
        let Ok((s, t)) = self.place(&key) else {
            return vec![];
        };
        let ((by, chosen), t) = (self.moved(&key), self.dressed(t));
        let some = t
            .epg
            .as_deref()
            .and_then(|e| s.kept.guide.read().unwrap().get(&e.to_lowercase()).cloned());
        // The guide of a portal begins now: what a channel keeps is asked for by itself.
        let keeps = t.archive_days > 0 && s.client.as_ref().is_some_and(|c| c.is_portal());
        let some = some.filter(|_| chosen || !keeps);
        let l = match (some, &s.client) {
            (Some(l), _) => l,
            // One that was chosen by hand is never filled with what the service says of the channel.
            (None, Some(c)) if !chosen => {
                let before = s
                    .kept
                    .asked
                    .lock()
                    .unwrap()
                    .get(&key)
                    .filter(|x| now() - x.0 < HOUR)
                    .map(|x| x.1.clone());
                before.unwrap_or_else(|| match c.channel_guide(&t, &Cancel::new()) {
                    Ok(l) => {
                        s.kept.asked.lock().unwrap().insert(key, (now(), l.clone()));
                        l
                    }
                    Err(_) => vec![],
                })
            }
            _ => vec![],
        };
        let far = now() + LATER;
        l.into_iter()
            .map(|p| core::Programme {
                start: p.start + by,
                stop: p.stop + by,
                ..p
            })
            .filter(|p| p.start < far)
            .map(programme)
            .collect()
    }

    pub fn play(&self, key: String) -> Result<PlayOut, String> {
        let (s, t) = self.place(&key)?;
        if let Some(o) = s.other.as_ref().filter(|o| !matches!(***o, Other::File(_))) {
            return o
                .play(
                    s.info.id,
                    &t.id,
                    t.url.as_deref().unwrap_or(""),
                    sources::low(&key).1,
                    t.kind == Kind::Live,
                    &self.who(),
                )
                .map_err(words);
        }
        let url = match &s.client {
            Some(c) => c.play(&t, false, &Cancel::new()).map_err(words)?,
            None => t.url.clone().unwrap_or_default(),
        };
        self.with_headers(&s, url)
    }

    pub fn play_episode(&self, key: String, episode: String) -> Result<PlayOut, String> {
        let (s, t) = self.place(&key)?;
        if let Some(o) = s.other.as_ref().filter(|o| !matches!(***o, Other::File(_))) {
            let url = s
                .lists()
                .iter()
                .flat_map(|l| l.episodes(&t.id))
                .find(|e| e.id == episode)
                .map(|e| e.url)
                .unwrap_or_default();
            return o
                .play(
                    s.info.id,
                    &episode,
                    &url,
                    sources::low(&key).1,
                    false,
                    &self.who(),
                )
                .map_err(words);
        }
        let url = match &s.client {
            Some(c) => {
                let l = self.episode_list(&key)?;
                let e = l
                    .iter()
                    .find(|e| e.id == episode)
                    .ok_or("This episode is no longer there.")?;
                c.play_episode(e, &Cancel::new()).map_err(words)?
            }
            None => {
                s.lists()
                    .iter()
                    .flat_map(|l| l.episodes(&t.id))
                    .find(|e| e.id == episode)
                    .ok_or("This episode is no longer there.")?
                    .url
            }
        };
        self.with_headers(&s, url)
    }

    /// Something that was on before, from the service's own archive.
    pub fn play_past(
        &self,
        key: String,
        start: i64,
        stop: i64,
        other: bool,
    ) -> Result<PlayOut, String> {
        let (s, t) = self.place(&key)?;
        let late = self.heard(&key).1;
        let (start, stop) = (start + late as i64 * 60_000, stop + late as i64 * 60_000);
        let url = match &s.client {
            Some(c) => c
                .play_past(&t, start, stop, other, &Cancel::new())
                .map_err(words)?,
            None => core::playlist_catch_up_url(&t, start, stop)
                .ok_or("This channel keeps nothing from before.")?,
        };
        self.with_headers(&s, url)
    }

    fn with_headers(&self, s: &Service, url: String) -> Result<PlayOut, String> {
        if url.is_empty() {
            return Err("The service gives no address for it.".into());
        }
        let h = s.lists().iter().find_map(|l| l.headers_for(&url));
        let own = s.client.as_ref().map_or("", |c| c.stream_agent());
        let (agent, referer) = h.map_or((own.to_string(), String::new()), |h| {
            (h.user_agent, h.referer)
        });
        Ok(PlayOut {
            url,
            agent: if agent.is_empty() {
                AGENT.into()
            } else {
                agent
            },
            referer,
            more: None,
        })
    }
}

fn base(kind: Kind) -> Filter {
    Filter {
        kind,
        category: None,
        genre: None,
        language: None,
        app: None,
        order: Order::Service,
    }
}
fn by_channel(g: Vec<core::Programme>) -> HashMap<String, Vec<core::Programme>> {
    let mut m: HashMap<String, Vec<core::Programme>> = HashMap::new();
    for p in g {
        m.entry(p.channel.to_lowercase()).or_default().push(p);
    }
    for l in m.values_mut() {
        l.sort_by_key(|p| p.start);
    }
    m
}

/// Takes what people paste apart: several addresses, a link with the login in it.
pub struct TypedLogin {
    pub addresses: Vec<String>,
    pub user: String,
    pub password: String,
}
#[frb(sync)]
pub fn read_login(addresses: String, user: String, password: String) -> TypedLogin {
    let l = Login::from_typed(&addresses, &user, &password);
    TypedLogin {
        addresses: l.addresses,
        user: l.user,
        password: l.password,
    }
}

#[frb(init)]
pub fn init_app() {}
