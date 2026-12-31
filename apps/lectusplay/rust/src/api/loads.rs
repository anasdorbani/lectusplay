//! Films to take along (apps/core/src/loads.rs) for the app: what only the app knows goes in, what its pages show comes out.
//! A file only for the app: a browser keeps nothing.
use super::library::{Core, DetailsOut, EpisodeOut, PlayOut, episode_out, words};
use super::limits::LimitsIn;
use super::live::free_bytes;
use super::sources::{BesideOut, ChapterOut, TimelineOut, low};
use super::wants::Wants;
use crate::frb_generated::{RustAutoOpaque, StreamSink};
use flutter_rust_bridge::frb;
use lectusplay_core as core;
use lectusplay_core::jellyfin::MediaServer;
use lectusplay_core::{
    Cancel, Episode, Kind, LoadAsk, LoadEpisode, LoadFollow, LoadFrom, LoadNet, LoadOf, LoadPage,
    LoadPlace, LoadRules, LoadSize, LoadSong, LoadUse, LoadWorld, Loads, MovieDetails, Problem,
};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

const SIZES: [LoadSize; 3] = [LoadSize::Best, LoadSize::Good, LoadSize::Small];

/// A film, or with `episode` one of a show.
#[derive(Clone)]
pub struct LoadTitle {
    /// "3:1:abc", as in the lists.
    pub key: String,
    pub name: String,
    pub year: i32,
    /// Its number in the service, "" for a film.
    pub episode: String,
    pub season: i32,
    pub number: i32,
    pub episode_name: String,
}

pub struct LoadOut {
    pub id: String,
    pub of: LoadTitle,
    /// 0 best, 1 good, 2 small.
    pub size: u8,
    /// 0 waits, 1 Home makes it smaller, 2 on its way, 3 here, 4 failed.
    pub state: u8,
    /// 0 to 1, of what is done now.
    pub far: f64,
    pub bytes: i64,
    /// Seconds, -1 when nobody can say.
    pub left: i32,
    /// See `Load::waits` in the core.
    pub waits: String,
    pub words: String,
    /// It came by itself, as the next of a show.
    pub by_itself: bool,
    pub picture: String,
}

/// A song of Home to take along. `more` is the app's own, and comes back as it was.
pub struct LoadSongIn {
    pub key: String,
    pub name: String,
    pub more: String,
    /// As records have it, without where Home is.
    pub picture: String,
}
pub struct LoadSongOut {
    pub id: String,
    pub key: String,
    pub more: String,
    /// As in [`LoadOut`].
    pub state: u8,
    pub far: f64,
    pub bytes: i64,
    pub waits: String,
    pub words: String,
    pub picture: String,
}

pub struct LoadOfferOut {
    pub size: u8,
    /// 0 when nobody knows.
    pub bytes: i64,
    pub same: bool,
}

pub struct LoadRulesOut {
    pub wifi_only: bool,
    /// GB, 0 for as many as there is room.
    pub most: u32,
    pub size: u8,
    pub seen_go: bool,
    /// 0 for never.
    pub days: u32,
}

pub struct LoadFollowOut {
    pub of: LoadTitle,
    pub next: u8,
    pub seen_go: bool,
}

pub struct LoadRoomOut {
    pub used: i64,
    /// -1 when nobody knows.
    pub free: i64,
    pub place: String,
    /// False when the card is not there.
    pub there: bool,
    pub moving: bool,
}

/// A file for the system of an iPhone to fetch while the app sleeps.
pub struct LoadHandOut {
    pub id: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    /// It asks for what comes after, if the file is still the one with this tag.
    pub have: i64,
    pub tag: String,
}

/// How far somebody is.
pub struct LoadPlaceIn {
    pub key: String,
    /// "" for a film; else by season and number, as another service may have other ids.
    pub season: i32,
    pub number: i32,
    pub who: String,
    pub at: i64,
    pub length: i64,
    pub done: bool,
    pub when: i64,
}

/// Somebody of the household, with their limits; none for the admin.
pub struct LoadPersonIn {
    pub who: String,
    pub limits: Option<LimitsIn>,
}

/// Everything on its page, with a file for each picture.
pub struct LoadPageOut {
    /// Of the film, or of the episode.
    pub details: DetailsOut,
    pub picture: String,
    pub episode: Option<EpisodeOut>,
    pub show: Option<DetailsOut>,
    pub show_picture: String,
    pub subtitles: Vec<BesideOut>,
    pub times: String,
    pub chapters: Vec<ChapterOut>,
    pub timeline: Option<TimelineOut>,
}

#[frb(ignore)]
#[derive(Default)]
struct Told {
    net: LoadNet,
    busy: Vec<u16>,
    places: HashMap<String, LoadPlace>,
    /// Of everybody with limits: which titles they may see.
    may: HashMap<String, HashSet<String>>,
    sink: Option<StreamSink<bool>>,
}

/// What the queue asks for. The app tells most of it before anybody asks.
#[frb(ignore)]
struct World {
    core: RustAutoOpaque<Core>,
    told: Mutex<Told>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}
fn key_of(service: u16, kind: Kind, title: &str) -> String {
    format!("{service}:{}:{title}", kind as u8)
}
fn key(of: &LoadOf) -> String {
    key_of(of.service, of.kind, &of.title)
}
fn place_key(who: &str, key: &str, season: i32, number: i32) -> String {
    format!("{who}|{key}|{season}x{number}")
}
fn problem(words: String) -> Problem {
    Problem::server(words, "No answer")
}

impl World {
    /// The core with this title in its lists, also when who watches now may not see it, or its service is off.
    fn with<T>(
        &self,
        of: &LoadOf,
        f: impl FnOnce(&Core, String) -> Result<T, String>,
    ) -> Result<T, Problem> {
        let c = self.core.blocking_read();
        let k = key(of);
        if c.all().find_key(&k).is_some() {
            return f(&c, k).map_err(problem);
        }
        let own = c.beside(&[of.service], None, Wants::default(), "");
        if own.all().find_key(&k).is_none() {
            return Err(Problem::server(
                "Your service does not have it any more.",
                "Error 404",
            ));
        }
        f(&own, k).map_err(problem)
    }
}

impl LoadWorld for World {
    fn now(&self) -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as i64)
    }
    fn net(&self) -> LoadNet {
        lock(&self.told).net
    }
    fn free(&self, at: &Path) -> Option<u64> {
        // The folder may not be there yet.
        let at = at.ancestors().find(|p| p.is_dir())?;
        u64::try_from(free_bytes(at.to_string_lossy().into_owned())).ok()
    }
    fn server(&self, service: u16, who: &str) -> Option<Result<Arc<MediaServer>, Problem>> {
        self.core
            .blocking_read()
            .other(service)?
            .server(service, who)
    }
    fn film(&self, of: &LoadOf) -> Result<LoadFrom, Problem> {
        let p: PlayOut = self.with(of, |c, k| match &of.episode {
            Some(e) => c.play_episode(k, e.id.clone()),
            None => c.play(k),
        })?;
        let mut headers = p.more.map(|m| m.headers).unwrap_or_default();
        if !p.referer.is_empty() {
            headers.push(("Referer".into(), p.referer));
        }
        Ok(LoadFrom {
            url: p.url,
            agent: p.agent,
            headers,
        })
    }
    fn page(&self, of: &LoadOf, _: &Cancel) -> Result<LoadPage, Problem> {
        self.with(of, |c, k| {
            let t = c
                .all()
                .find_key(&k)
                .ok_or("This title is no longer there.")?;
            // What the lists say already; its service may know no more.
            let mut d = c.said(&k).unwrap_or_default();
            let own = |a: &mut String, b: Option<String>| {
                if a.is_empty() {
                    *a = b.unwrap_or_default()
                }
            };
            own(&mut d.picture, t.icon);
            own(&mut d.plot, t.plot);
            own(&mut d.cast, t.people);
            if d.rating <= 0. {
                d.rating = t.rating;
            }
            let Some(e) = &of.episode else {
                return Ok(LoadPage {
                    times: d.times.clone(),
                    details: d,
                    ..LoadPage::default()
                });
            };
            let one = c
                .episode_list(&k)?
                .iter()
                .find(|x| x.id == e.id)
                .cloned()
                .unwrap_or_else(|| Episode {
                    id: e.id.clone(),
                    season: e.season,
                    number: e.number,
                    title: e.name.clone(),
                    ..Episode::default()
                });
            let details = MovieDetails {
                plot: one.plot.clone(),
                seconds: one.seconds,
                rating: one.rating,
                ..MovieDetails::default()
            };
            Ok(LoadPage {
                details,
                times: one.times.clone(),
                episode: Some(one),
                show: Some(d),
                ..LoadPage::default()
            })
        })
    }
    fn episodes(&self, service: u16, show: &str, _: &Cancel) -> Result<Vec<Episode>, Problem> {
        let of = LoadOf {
            service,
            kind: Kind::Series,
            title: show.into(),
            ..LoadOf::default()
        };
        self.with(&of, |c, k| c.episode_list(&k).map(|l| l.to_vec()))
    }
    fn may(&self, who: &str, of: &LoadOf) -> bool {
        // Home gives a song only to those who may hear it, and the app takes away what Home does not show them any more.
        of.song.is_some()
            || lock(&self.told)
                .may
                .get(who)
                .is_none_or(|l| l.contains(&key(of)))
    }
    fn place(&self, who: &str, of: &LoadOf) -> Option<LoadPlace> {
        let (season, number) = of.episode.as_ref().map_or((0, 0), |e| (e.season, e.number));
        lock(&self.told)
            .places
            .get(&place_key(who, &key(of), season, number))
            .copied()
    }
    fn busy(&self, service: u16) -> bool {
        lock(&self.told).busy.contains(&service)
    }
    fn changed(&self) {
        if let Some(s) = &lock(&self.told).sink {
            let _ = s.add(true);
        }
    }
}

impl LoadTitle {
    fn read(self) -> Option<LoadOf> {
        let mut p = low(&self.key).0.splitn(3, ':');
        let (service, kind, title) = (p.next()?.parse().ok()?, p.next()?, p.next()?.to_string());
        let kind = [Kind::Movie, Kind::Series]
            .into_iter()
            .find(|k| (*k as u8).to_string() == kind)?;
        let episode = (!self.episode.is_empty()).then_some(LoadEpisode {
            season: self.season,
            number: self.number,
            id: self.episode,
            name: self.episode_name,
        });
        Some(LoadOf {
            service,
            kind,
            title,
            episode,
            name: self.name,
            year: self.year,
            song: None,
        })
    }
    fn of(o: LoadOf) -> LoadTitle {
        let key = key(&o);
        let e = o.episode.unwrap_or_default();
        LoadTitle {
            key,
            name: o.name,
            year: o.year,
            episode: e.id,
            season: e.season,
            number: e.number,
            episode_name: e.name,
        }
    }
}
fn out(l: core::Load) -> LoadOut {
    LoadOut {
        id: l.id,
        of: LoadTitle::of(l.of),
        size: l.size as u8,
        state: l.state as u8,
        far: l.part as f64,
        bytes: l.bytes as i64,
        left: l.left.map_or(-1, |n| n.min(i32::MAX as u32) as i32),
        waits: l.waits.into(),
        words: l.words,
        by_itself: l.auto,
        picture: file(l.picture),
    }
}
/// As the app writes the address of a picture that is a file.
fn file(p: String) -> String {
    if p.is_empty() { p } else { format!("file:{p}") }
}
fn page(mut p: LoadPage) -> LoadPageOut {
    let subtitles = std::mem::take(&mut p.subtitles);
    p.each(&mut |a| *a = file(std::mem::take(a)));
    let chapters = std::mem::take(&mut p.details.more.chapters);
    let show_picture = p
        .show
        .as_ref()
        .map(|s| s.picture.clone())
        .unwrap_or_default();
    LoadPageOut {
        picture: p.details.picture.clone(),
        details: super::depth::details(p.details),
        episode: p.episode.as_ref().map(episode_out),
        show: p.show.map(super::depth::details),
        show_picture,
        subtitles: subtitles
            .into_iter()
            .map(|b| BesideOut {
                url: b.url,
                language: core::LANGUAGE_CODES[core::language_of_code(&b.language) as usize]
                    .to_lowercase(),
                name: b.name,
            })
            .collect(),
        times: p.times,
        chapters: chapters
            .into_iter()
            .map(|c| ChapterOut {
                name: c.name,
                ms: c.ms,
                picture: c.picture,
            })
            .collect(),
        timeline: p.timeline.map(|t| TimelineOut {
            sheets: t.sheets,
            width: t.width,
            height: t.height,
            across: t.across,
            down: t.down,
            every: t.every,
            count: t.count,
        }),
    }
}

/// What this device takes along, and the thread that fetches it as long as the app is there.
#[frb(opaque)]
pub struct Downloads {
    loads: Arc<Loads>,
    world: Arc<World>,
    cancel: Cancel,
    /// The film that plays from here, so that its file stays.
    plays: Mutex<Option<LoadUse>>,
}
impl Drop for Downloads {
    fn drop(&mut self) {
        self.close();
    }
}

impl Downloads {
    /// `list` is a file in the app's own folder, `place` where films go until somebody chooses another.
    pub fn open(
        core: RustAutoOpaque<Core>,
        list: String,
        place: String,
    ) -> Result<Downloads, String> {
        let world = Arc::new(World {
            core,
            told: Mutex::default(),
        });
        let loads = Loads::open(Path::new(&list), Path::new(&place), world.clone())
            .map_err(|e| e.kind().to_string())?;
        Ok(Downloads {
            loads: Arc::new(loads),
            world,
            cancel: Cancel::new(),
            plays: Mutex::default(),
        })
    }
    /// Begins to work, once the app has said all it knows.
    pub fn begin(&self) {
        let (l, c) = (self.loads.clone(), self.cancel.clone());
        let _ = std::thread::Builder::new()
            .name("loads".into())
            .spawn(move || l.run(&c));
    }
    #[frb(sync)]
    pub fn close(&self) {
        self.cancel.cancel();
        lock(&self.world.told).sink = None;
    }
    /// A word whenever something to draw changed.
    pub fn hear(&self, sink: StreamSink<bool>) {
        lock(&self.world.told).sink = Some(sink);
    }

    // ---- what the app knows

    /// 0 no connection, 1 Wi-Fi or a cable, 2 one that costs.
    pub fn net(&self, kind: u8) {
        let n = [LoadNet::None, LoadNet::Free, LoadNet::Paid][kind.min(2) as usize];
        if std::mem::replace(&mut lock(&self.world.told).net, n) != n {
            self.loads.again();
        }
    }
    /// These services have somebody watching and let nobody else in.
    pub fn busy(&self, services: Vec<u16>) {
        let had = std::mem::replace(&mut lock(&self.world.told).busy, services.clone());
        if had != services {
            self.loads.ring();
        }
    }
    /// The network, Home or a card is back.
    pub fn again(&self) {
        self.loads.again();
    }
    /// How far everybody is in the titles of [`Downloads::titles`].
    pub fn places(&self, all: Vec<LoadPlaceIn>) {
        let all = all
            .into_iter()
            .map(|p| {
                (
                    place_key(&p.who, &p.key, p.season, p.number),
                    LoadPlace {
                        pos: p.at,
                        len: p.length,
                        done: p.done,
                        at: p.when,
                    },
                )
            })
            .collect();
        lock(&self.world.told).places = all;
        self.loads.ring();
    }
    /// Who is in this household, and what they may see. Films of others go.
    pub fn people(&self, all: Vec<LoadPersonIn>) {
        let titles: HashSet<String> = self.loads.titles().iter().map(key).collect();
        let who: Vec<String> = all.iter().map(|p| p.who.clone()).collect();
        let mut may = HashMap::new();
        for p in all {
            let Some(l) = p.limits else { continue };
            let core = self.world.core.blocking_read();
            let seen = if titles.is_empty() {
                HashSet::new()
            } else {
                let c = core.made(core.limits.beside(Some(l), &p.who).now());
                titles
                    .iter()
                    .filter(|k| c.find_key(k).is_some())
                    .cloned()
                    .collect()
            };
            may.insert(p.who, seen);
        }
        lock(&self.world.told).may = may;
        self.loads
            .people(&who.iter().map(String::as_str).collect::<Vec<_>>());
        self.loads.ring();
    }
    /// The service was removed.
    pub fn without(&self, service: u16) {
        self.loads.without(service);
    }
    /// The keys of everything that is wanted, whoever asked.
    pub fn titles(&self) -> Vec<String> {
        let l: HashSet<String> = self.loads.titles().iter().map(key).collect();
        l.into_iter().collect()
    }

    // ---- what somebody wants

    /// How large it would be; one size only where nobody makes smaller ones.
    pub fn sizes(&self, of: LoadTitle) -> Result<Vec<LoadOfferOut>, String> {
        let o = of.read().ok_or("This cannot be taken along.")?;
        let who = self.world.core.blocking_read().who();
        let item = o.episode.as_ref().map_or(&o.title, |e| &e.id);
        match self.world.server(o.service, &who) {
            None => Ok(vec![LoadOfferOut {
                size: 0,
                bytes: 0,
                same: true,
            }]),
            Some(m) => m
                .and_then(|m| m.load_sizes(item, &Cancel::new()))
                .map(|l| {
                    l.into_iter()
                        .map(|s| LoadOfferOut {
                            size: s.size as u8,
                            bytes: s.bytes as i64,
                            same: s.same,
                        })
                        .collect()
                })
                .map_err(words),
        }
    }
    /// `size` 0 to 2, anything else for the one of the rules.
    pub fn ask(&self, who: String, of: LoadTitle, size: i32) -> Option<String> {
        let of = of.read()?;
        self.seen_by(&who, &of);
        self.loads.ask(LoadAsk {
            who,
            of,
            size: usize::try_from(size)
                .ok()
                .and_then(|n| SIZES.get(n))
                .copied(),
            sound: None,
            subtitle: None,
        })
    }
    /// Songs in this order. Gives how many are wanted now.
    pub fn ask_songs(&self, who: String, songs: Vec<LoadSongIn>) -> u32 {
        let of = |s: LoadSongIn| {
            let of = LoadTitle {
                key: s.key,
                name: s.name,
                year: 0,
                episode: String::new(),
                season: 0,
                number: 0,
                episode_name: String::new(),
            }
            .read()?;
            Some(LoadOf {
                song: Some(LoadSong {
                    more: s.more,
                    picture: s.picture,
                }),
                ..of
            })
        };
        songs
            .into_iter()
            .filter_map(of)
            .filter_map(|of| {
                self.loads.ask(LoadAsk {
                    who: who.clone(),
                    of,
                    ..LoadAsk::default()
                })
            })
            .count() as u32
    }
    pub fn songs(&self, who: String) -> Vec<LoadSongOut> {
        let one = |l: core::Load| {
            let key = key(&l.of);
            let more = l.of.song.map(|s| s.more).unwrap_or_default();
            LoadSongOut {
                id: l.id,
                key,
                more,
                state: l.state as u8,
                far: l.part as f64,
                bytes: l.bytes as i64,
                waits: l.waits.into(),
                words: l.words,
                picture: file(l.picture),
            }
        };
        self.loads.songs(&who).into_iter().map(one).collect()
    }
    /// Where they lie, "" for one that is not here.
    pub fn song_files(&self, ids: Vec<String>, who: String) -> Vec<String> {
        self.loads.song_files(&ids, &who)
    }
    /// The services that songs are from, whoever wants them.
    pub fn song_services(&self) -> Vec<u16> {
        self.loads.song_services().into_iter().collect()
    }
    /// Somebody with limits asks for what stands on their screen.
    fn seen_by(&self, who: &str, of: &LoadOf) {
        let k = key(of);
        let core = self.world.core.blocking_read();
        if core.who() == who && core.all().find_key(&k).is_some() {
            lock(&self.world.told)
                .may
                .entry(who.into())
                .and_modify(|l| _ = l.insert(k));
        }
    }
    pub fn first(&self, id: String) {
        self.loads.first(&id);
    }
    /// False while it plays.
    pub fn take_away(&self, id: String, who: String) -> bool {
        self.loads.take_away(&id, &who)
    }
    /// The next few of a show come by themselves, beginning with this episode when nothing of it is seen; 0 for no more.
    pub fn follow(&self, who: String, of: LoadTitle, next: u8, seen_go: bool) {
        if let Some(of) = of.read() {
            self.seen_by(&who, &of);
            self.loads.follow(LoadFollow {
                who,
                of,
                next,
                seen_go,
            });
        }
    }
    pub fn follows(&self, who: String) -> Vec<LoadFollowOut> {
        self.loads
            .follows(&who)
            .into_iter()
            .map(|f| LoadFollowOut {
                of: LoadTitle::of(f.of),
                next: f.next,
                seen_go: f.seen_go,
            })
            .collect()
    }

    // ---- what is here

    pub fn list(&self, who: String) -> Vec<LoadOut> {
        self.loads.list(&who).into_iter().map(out).collect()
    }
    pub fn page(&self, id: String, who: String) -> Option<LoadPageOut> {
        self.loads.page(&id, &who).map(page)
    }
    /// The file, to play it. It stays until [`Downloads::let_go`], or until the next one plays.
    pub fn play(&self, id: String, who: String) -> Option<String> {
        let u = self.loads.play(&id, &who)?;
        let f = u.file.to_string_lossy().into_owned();
        *lock(&self.plays) = Some(u);
        Some(f)
    }
    pub fn let_go(&self) {
        if lock(&self.plays).take().is_some() {
            self.loads.ring();
        }
    }
    /// How far somebody came in a film from here, for a media server that keeps places itself.
    pub fn watched(&self, who: String, of: LoadTitle, at: i64, length: i64, done: bool, when: i64) {
        if let Some(of) = of.read() {
            self.loads.watched(
                &who,
                &of,
                LoadPlace {
                    pos: at,
                    len: length,
                    done,
                    at: when,
                },
            );
        }
    }

    // ---- while the app sleeps (ios/Runner/Loads.swift)

    /// What the system can fetch without anybody's work. The queue leaves these alone from now on.
    pub fn hand_over(&self) -> Vec<LoadHandOut> {
        self.loads
            .hand_over(&self.cancel)
            .into_iter()
            .map(|h| LoadHandOut {
                id: h.id,
                url: h.url,
                headers: h.headers,
                have: h.have as i64,
                tag: h.tag,
            })
            .collect()
    }
    /// What it still has, and how much of each is here.
    pub fn handed(&self, all: Vec<(String, i64)>) {
        self.loads.handed(
            &all.into_iter()
                .map(|(id, n)| (id, n.max(0) as u64))
                .collect::<Vec<_>>(),
        );
    }
    /// It brought a file. False when it is of no use.
    pub fn taken(&self, id: String, file: String, code: u16, range: String, tag: String) -> bool {
        self.loads.taken(&id, Path::new(&file), code, &range, &tag)
    }

    // ---- rules and room

    pub fn rules(&self) -> LoadRulesOut {
        let r = self.loads.rules();
        LoadRulesOut {
            wifi_only: r.wifi_only,
            most: r.most_gb,
            size: r.size as u8,
            seen_go: r.seen_go,
            days: r.days,
        }
    }
    pub fn set_rules(&self, r: LoadRulesOut) {
        self.loads.set_rules(LoadRules {
            wifi_only: r.wifi_only,
            most_gb: r.most,
            size: SIZES[r.size.min(2) as usize],
            seen_go: r.seen_go,
            days: r.days,
        });
    }
    pub fn room(&self) -> LoadRoomOut {
        let ((used, free), (place, there)) = (self.loads.room(), self.loads.place());
        LoadRoomOut {
            used: used as i64,
            free: free.map_or(-1, |f| f as i64),
            place: place.to_string_lossy().into_owned(),
            there,
            moving: self.loads.is_moving(),
        }
    }
    /// Another folder, or a card. Everything goes there.
    pub fn choose(&self, place: String) -> Result<(), String> {
        self.loads.choose(Path::new(&place))
    }
}
