//! Services that are not a login of a TV service or a link: Jellyfin and Emby, a folder, LectusPlay Home's films, a playlist file and single links.
//! library.rs asks here first for each of them; the sign-in of a media server is a [`Door`].
use super::library::{Core, EpisodeOut, PlayOut, ServiceIn, StepOut, TitleOut, plain};
use crate::frb_generated::StreamSink;
use flutter_rust_bridge::frb;
use lectusplay_core as core;
use lectusplay_core::jellyfin::{self, MediaServer, Playable, Tell};
use lectusplay_core::{Cancel, Kind, List, Problem, Progress};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

const AGENT: &str = "LectusPlay/1.0";

/// What a service is when it is no TV service. Only what its kind needs is filled in.
#[derive(Clone, Default, PartialEq)]
pub struct OtherIn {
    /// "plex", "jellyfin", "emby", "folder", "home", "file" or "link".
    pub kind: String,
    /// The number of the media server.
    pub server: String,
    pub user_id: String,
    pub token: String,
    pub device: DeviceIn,
    /// The folder, or the playlist file.
    pub path: String,
    pub links: Vec<LinkIn>,
}

#[derive(Clone, Default, PartialEq)]
pub struct DeviceIn {
    pub id: String,
    pub name: String,
    pub version: String,
    /// Its player takes everything (libmpv).
    pub all: bool,
}

#[derive(Clone, Default, PartialEq)]
pub struct LinkIn {
    pub name: String,
    pub url: String,
    pub live: bool,
}

/// What a player needs beside the address. The headers have a key in them.
#[derive(Default)]
pub struct MoreOut {
    pub headers: Vec<(String, String)>,
    pub subtitles: Vec<BesideOut>,
    /// "introstartms=5000", a line for each.
    pub times: String,
    pub chapters: Vec<ChapterOut>,
    pub timeline: Option<TimelineOut>,
    /// Bits a second and height of the file itself, 0 when nobody knows.
    pub bits: i64,
    pub high: i32,
    /// Its server can make it smaller: see [`Core::play`].
    pub makes: bool,
    /// Why it is converted, in one sentence; may be "".
    pub why: String,
    /// To tell the server with, see [`tell`]; None when nobody has to be told.
    pub session: Option<SessionOut>,
}
pub struct BesideOut {
    pub url: String,
    /// "fr", or "".
    pub language: String,
    pub name: String,
}
pub struct ChapterOut {
    pub name: String,
    pub ms: i64,
    pub picture: String,
}
/// Small pictures along a film, `across` by `down` of them on each sheet, one every so many milliseconds.
pub struct TimelineOut {
    pub sheets: Vec<String>,
    pub width: i32,
    pub height: i32,
    pub across: i32,
    pub down: i32,
    pub every: i64,
    pub count: i32,
}
#[derive(Clone)]
pub struct SessionOut {
    pub service: u16,
    pub item: String,
    pub source: String,
    pub play: String,
    pub live: String,
    pub converted: bool,
}

/// How far somebody is, as the server keeps it.
pub struct SeenOut {
    /// The entry that stands for it, which can be another service's.
    pub title: TitleOut,
    /// The key of the server's own.
    pub version: String,
    pub episode: Option<EpisodeOut>,
    /// Seconds.
    pub at: i64,
    pub length: i64,
    pub done: bool,
    /// Milliseconds since 1970, or 0.
    pub when: i64,
    /// Not begun: what the server says comes next.
    pub next: bool,
}

#[frb(ignore)]
pub(crate) enum Other {
    Media(Arc<MediaServer>),
    Folder(PathBuf),
    /// With who this device is.
    Home(jellyfin::Device),
    File(PathBuf),
    Links(Vec<LinkIn>),
}

/// Home, once api/home.rs opened it.
static HOME: Mutex<Option<Arc<core::Home>>> = Mutex::new(None);
#[allow(dead_code)] // Home itself has no other
pub(crate) fn home_is(h: &Arc<core::Home>) {
    *HOME.lock().unwrap() = Some(h.clone());
}
/// The address and key of Home for Home itself, where its web app runs: nobody has joined there.
static ITSELF: Mutex<Option<(String, String)>> = Mutex::new(None);
#[frb(ignore)]
#[allow(dead_code)]
pub fn home_itself(way: Option<(String, String)>) {
    *ITSELF.lock().unwrap() = way;
}
fn way() -> Result<(String, String), Problem> {
    if let Some(w) = ITSELF.lock().unwrap().clone() {
        return Ok(w);
    }
    let h = HOME.lock().unwrap().clone();
    h.and_then(|h| h.way().ok()).ok_or_else(|| {
        Problem::server(
            "LectusPlay Home does not answer. Is its computer on, and are you at home?",
            "No answer",
        )
    })
}

/// Where the pictures of Home are now, without asking anybody.
fn gallery() -> String {
    if let Some((a, t)) = ITSELF.lock().unwrap().as_ref() {
        // The page never sees this: Home fetches it, and only with its own key it may ask itself.
        return format!("{a}\n&ApiKey={t}");
    }
    HOME.lock()
        .unwrap()
        .as_ref()
        .map(|h| h.at())
        .unwrap_or_default()
}
/// The address of a picture as it stands in a list.
pub(crate) fn picture(of: &str) -> String {
    if let Some(p) = jellyfin::plex_picture(of) {
        return p;
    }
    let Some(p) = of.strip_prefix(jellyfin::HOME_PICTURE) else {
        return of.into();
    };
    let g = gallery();
    let (at, key) = g.split_once('\n').unwrap_or((&g, ""));
    if at.is_empty() {
        String::new()
    } else {
        format!("{at}/media{p}{key}")
    }
}

fn device(d: &DeviceIn) -> jellyfin::Device {
    jellyfin::Device {
        id: d.id.clone(),
        name: d.name.clone(),
        version: d.version.clone(),
        all: d.all,
        ..Default::default()
    }
}

impl Other {
    pub(crate) fn of(s: &ServiceIn) -> Option<Other> {
        let o = s.besides.as_ref()?;
        Some(match o.kind.as_str() {
            "jellyfin" | "emby" => {
                let m = MediaServer::new(
                    s.id,
                    &o.server,
                    o.kind == "emby",
                    s.addresses.clone(),
                    &o.user_id,
                    &o.token,
                    device(&o.device),
                );
                m.use_address(&s.address);
                Other::Media(Arc::new(m))
            }
            "plex" => {
                let m = MediaServer::plex(
                    s.id,
                    &o.server,
                    s.addresses.clone(),
                    &o.user_id,
                    &o.token,
                    device(&o.device),
                );
                m.use_address(&s.address);
                Other::Media(Arc::new(m))
            }
            "folder" => Other::Folder(PathBuf::from(&o.path)),
            "home" => Other::Home(device(&o.device)),
            "file" => Other::File(PathBuf::from(&o.path)),
            _ => Other::Links(o.links.clone()),
        })
    }

    /// Links are not fetched from anywhere.
    pub(crate) fn at_once(&self, service: u16) -> Option<List> {
        if let Other::Links(l) = self {
            Some(core::link_list(
                service,
                &l.iter()
                    .map(|l| (l.name.clone(), l.url.clone(), l.live))
                    .collect::<Vec<_>>(),
            ))
        } else {
            None
        }
    }

    /// Jellyfin or Emby, which keep places and marks of their own.
    pub(crate) fn media(&self) -> Option<&MediaServer> {
        if let Other::Media(m) = self {
            Some(m)
        } else {
            None
        }
    }
    /// Whatever can be asked about a title: those, and Home, which looks itself at what this person may see. None for the rest.
    pub(crate) fn server(
        &self,
        service: u16,
        who: &str,
    ) -> Option<Result<Arc<MediaServer>, Problem>> {
        match self {
            Other::Media(m) => Some(Ok(m.clone())),
            Other::Home(d) => Some(way().map(|(a, t)| {
                let mut d = d.clone();
                if ITSELF.lock().unwrap().is_some() {
                    // It asks for a browser, and this is what all of them play.
                    d.plays = jellyfin::Plays::read("video=h264,vp8,vp9;audio=aac,mp3,opus,vorbis,flac;boxes=mp4,m4v,mov,webm;channels=6");
                }
                Arc::new(MediaServer::home(service, &a, &t, who, d))
            })),
            _ => None,
        }
    }

    /// One list with everything in it, for all but a media server.
    fn read(&self, service: u16, cancel: &Cancel, on: &dyn Fn(u32)) -> Result<List, Problem> {
        match self {
            Other::Folder(p) => core::read_folder(service, p, cancel, on),
            Other::Home(d) => {
                let (a, t) = way()?;
                // The list is for everybody, and the limits of who watches are laid over it (limits.rs); so it stays right when somebody else does.
                match jellyfin::home_library(&a, cancel)? {
                    Some(_) => {
                        MediaServer::home(service, &a, &t, "", d.clone()).everything(cancel, on)
                    }
                    None => core::read_home(service, &a, &t, cancel),
                }
            }
            Other::File(p) => std::fs::File::open(p)
                .map_err(|_| {
                    Problem::server(
                        "The playlist file is not there any more. Choose it again.",
                        "Not there",
                    )
                })
                .and_then(|f| core::read_playlist(service, std::io::BufReader::new(f))),
            _ => Ok(self.at_once(service).unwrap_or_default()),
        }
    }

    /// The part of `Core::refresh` that signs in and fetches the lists. None when it has already said why it ends.
    pub(crate) fn refresh(
        &self,
        service: u16,
        kept: &[(u8, Arc<List>)],
        cancel: &Cancel,
        tell: &dyn Fn(StepOut),
    ) -> Option<Vec<(u8, Arc<List>)>> {
        let say = |step, count, done, failed, words: String| {
            tell(StepOut {
                step,
                count,
                done,
                failed,
                words,
                facts: None,
            })
        };
        let Other::Media(m) = self else {
            return match self.read(service, cancel, &|n| say(0, n, false, false, String::new())) {
                Err(p) => {
                    say(0, 0, false, true, p.words);
                    None
                }
                Ok(l) => {
                    say(0, 0, true, false, String::new());
                    for (i, k) in [Kind::Live, Kind::Movie, Kind::Series]
                        .into_iter()
                        .enumerate()
                    {
                        if l.count(k) > 0 {
                            say(i as u8 + 1, l.count(k) as u32, true, false, String::new());
                        }
                    }
                    Some(vec![(0, Arc::new(l))])
                }
            };
        };
        if let Err(p) = m.check(cancel) {
            say(0, 0, false, true, p.words);
            return None;
        }
        tell(StepOut {
            step: 0,
            count: 0,
            done: true,
            failed: false,
            words: String::new(),
            facts: Some(super::library::Facts {
                address: m.address(),
                zone: String::new(),
                hls_only: false,
                ends: 0,
                screens: 0,
            }),
        });
        let (mut lists, mut came) = (vec![], false);
        let shared = Mutex::new(vec![]);
        for (i, k) in [Kind::Live, Kind::Movie, Kind::Series]
            .into_iter()
            .enumerate()
        {
            let step = i as u8 + 1;
            say(step, 0, false, false, String::new());
            // What the server says while it answers is told once it is back here: this closure may be called on another thread.
            let r = m.load(k, cancel, &|p| {
                if let Progress::Count(n) = p {
                    shared.lock().unwrap().push(n)
                }
            });
            shared
                .lock()
                .unwrap()
                .drain(..)
                .for_each(|n| say(step, n, false, false, String::new()));
            match r {
                Err(p) => {
                    let stop = p.kind == core::ProblemKind::Cancelled;
                    say(step, 0, false, true, p.words);
                    if stop {
                        return None;
                    }
                    lists.extend(kept.iter().find(|l| l.0 == i as u8).cloned());
                }
                Ok(l) => {
                    came = true;
                    say(step, l.len() as u32, true, false, String::new());
                    lists.push((i as u8, Arc::new(l)));
                }
            }
        }
        came.then_some(lists)
    }

    /// `id` and `url` are those of the list; `low` is "~4000000" when a smaller stream is asked for.
    pub(crate) fn play(
        &self,
        service: u16,
        id: &str,
        url: &str,
        low: &str,
        live: bool,
        who: &str,
    ) -> Result<PlayOut, Problem> {
        let c = Cancel::new();
        let out = |url: String, subs: Vec<core::Beside>, headers| PlayOut {
            url,
            agent: AGENT.into(),
            referer: String::new(),
            more: Some(MoreOut {
                headers,
                subtitles: subs
                    .into_iter()
                    .map(|b| BesideOut {
                        url: b.url,
                        language: b.language,
                        name: b.name,
                    })
                    .collect(),
                times: String::new(),
                chapters: vec![],
                timeline: None,
                bits: 0,
                high: 0,
                makes: false,
                why: String::new(),
                session: None,
            }),
        };
        match self {
            // A list from before Home had a library says where its files are.
            Other::Home(_) if !url.is_empty() => {
                let (a, t) = way()?;
                core::home_place(&a, &t, url, &c)
                    .map(|(u, s)| out(u, s, vec![("Authorization".into(), format!("Bearer {t}"))]))
            }
            Other::Media(_) | Other::Home(_) => {
                let m = self.server(service, who).unwrap()?;
                let Playable {
                    mut url,
                    headers,
                    subtitles,
                    times,
                    chapters,
                    timeline,
                    bits,
                    high,
                    makes,
                    session: s,
                } = m.play(&format!("{id}{low}"), live, &c)?;
                if let (Other::Home(_), Some((_, t))) = (self, ITSELF.lock().unwrap().as_ref())
                    && !url.contains(t)
                {
                    // Home fetches from itself only what has its own key.
                    url += &format!("{}ApiKey={t}", if url.contains('?') { "&" } else { "?" });
                }
                let subtitles = subtitles
                    .into_iter()
                    .map(|b| BesideOut {
                        url: b.url,
                        language: core::LANGUAGE_CODES
                            [core::language_of_code(&b.language) as usize]
                            .to_lowercase(),
                        name: b.name,
                    })
                    .collect();
                let session = Some(SessionOut {
                    service,
                    item: s.item,
                    source: s.source,
                    play: s.play,
                    live: s.live,
                    converted: s.converted,
                });
                let chapters = chapters
                    .into_iter()
                    .map(|c| ChapterOut {
                        name: c.name,
                        ms: c.ms,
                        picture: picture(&c.picture),
                    })
                    .collect();
                let timeline = timeline.map(|t| TimelineOut {
                    sheets: t.sheets,
                    width: t.width,
                    height: t.height,
                    across: t.across,
                    down: t.down,
                    every: t.every,
                    count: t.count,
                });
                Ok(PlayOut {
                    url,
                    agent: AGENT.into(),
                    referer: String::new(),
                    more: Some(MoreOut {
                        headers,
                        subtitles,
                        times,
                        chapters,
                        timeline,
                        bits,
                        high,
                        makes,
                        why: s.why,
                        session,
                    }),
                })
            }
            Other::Folder(p) => core::folder_place(p, url).map(|(u, s)| out(u, s, vec![])),
            _ => Ok(out(url.into(), vec![], vec![])),
        }
    }
}

/// "3:1:abc~4000000" in two parts.
pub(crate) fn low(key: &str) -> (&str, &str) {
    match key.rfind('~') {
        Some(i) if i + 1 < key.len() && key[i + 1..].bytes().all(|b| b.is_ascii_digit()) => {
            key.split_at(i)
        }
        _ => (key, ""),
    }
}

// ---------------------------------------------------------------- what the app asks for by itself

fn media(core: &Core, service: u16) -> Result<Arc<Other>, String> {
    core.other(service)
        .filter(|o| o.media().is_some())
        .ok_or_else(|| "This service is gone.".into())
}

/// Looks through a folder or Home's films again, without a word. True when something is new; then the catalog has it already. An error when it cannot be read now.
pub fn look_again(core: &Core, service: u16) -> Result<bool, String> {
    let Some(o) = core
        .other(service)
        .filter(|o| matches!(**o, Other::Folder(_) | Other::Home(_)))
    else {
        return Ok(false);
    };
    let l = o
        .read(service, &Cancel::new(), &|_| ())
        .map_err(|p| p.words)?;
    Ok(core.swap(service, &o, l))
}

/// `what` is 0 when it starts, 1 now and then and at a pause, 2 when it ends. `at` in milliseconds.
pub fn tell(
    core: &Core,
    session: SessionOut,
    what: u8,
    at: i64,
    paused: bool,
) -> Result<(), String> {
    let o = core.other(session.service).ok_or("This service is gone.")?;
    let m = o
        .server(session.service, &core.who())
        .ok_or("This service is gone.")?
        .map_err(|p| p.words)?;
    let s = jellyfin::Session {
        item: session.item,
        source: session.source,
        play: session.play,
        live: session.live,
        converted: session.converted,
        why: String::new(),
    };
    m.tell(
        [Tell::Start, Tell::Progress, Tell::Stop][what.min(2) as usize],
        &s,
        at,
        paused,
        &Cancel::new(),
    )
    .map_err(|p| p.words)
}

fn item_of(key: &str) -> Option<(u16, &str)> {
    let mut p = low(key).0.splitn(3, ':');
    let service = p.next()?.parse().ok()?;
    p.next()?;
    Some((service, p.next()?))
}

/// Seen or not, on the server too. `episode` is "" for a film or a whole show.
pub fn mark(core: &Core, key: String, episode: String, done: bool) -> Result<(), String> {
    let Some((service, id)) = item_of(&key) else {
        return Ok(());
    };
    media(core, service)?
        .media()
        .unwrap()
        .mark(
            if episode.is_empty() { id } else { &episode },
            done,
            &Cancel::new(),
        )
        .map_err(|p| p.words)
}

/// Out of "Continue", on the server too.
pub fn forget(core: &Core, key: String, episode: String) -> Result<(), String> {
    let Some((service, id)) = item_of(&key) else {
        return Ok(());
    };
    media(core, service)?
        .media()
        .unwrap()
        .forget(
            if episode.is_empty() { id } else { &episode },
            &Cancel::new(),
        )
        .map_err(|p| p.words)
}

/// The places and marks of the person at this server; `all` asks for everything ever seen.
pub fn seen(core: &Core, service: u16, all: bool) -> Result<Vec<SeenOut>, String> {
    let o = media(core, service)?;
    let l = o
        .media()
        .unwrap()
        .seen(all, &Cancel::new())
        .map_err(|p| p.words)?;
    let c = core.all();
    Ok(l.into_iter()
        .filter_map(|s| {
            let t = c.find_key(&format!("{service}:{}:{}", s.kind as u8, s.title))?;
            let version = t.key.clone();
            Some(SeenOut {
                title: plain(c.head(t.number).unwrap_or(t)),
                version,
                episode: s.episode.as_ref().map(super::library::episode_out),
                at: s.at,
                length: s.length,
                done: s.done,
                when: s.when,
                next: s.next,
            })
        })
        .collect())
}

/// The name of a service on every device, see docs/home.md.
#[frb(sync)]
pub fn sid(of: String) -> String {
    core::sid(&of)
}
/// Whether an address looks like a channel and not like a film.
#[frb(sync)]
pub fn is_channel(url: String) -> bool {
    core::is_channel(&url)
}
/// The number of a link in its list.
#[frb(sync)]
pub fn link_id(url: String) -> String {
    core::link_id(&url)
}
/// How many titles a playlist file has, so that a wrong file is told at once.
pub fn look_into_playlist(path: String) -> Result<u32, String> {
    Other::File(PathBuf::from(path))
        .read(0, &Cancel::new(), &|_| ())
        .map(|l| l.len() as u32)
        .map_err(|p| p.words)
}
/// Whether there is such a folder, for one that was typed.
pub fn is_folder(path: String) -> bool {
    Path::new(&path).is_dir()
}

// ---------------------------------------------------------------- the way in

/// A media server that answered.
#[derive(Clone)]
pub struct MediaPlace {
    pub address: String,
    pub id: String,
    pub name: String,
    pub version: String,
    pub emby: bool,
    pub plex: bool,
}
pub struct MediaPerson {
    pub name: String,
    pub picture: String,
    pub password: bool,
}
/// Never show or log the token.
pub struct MediaPass {
    pub user: String,
    pub user_id: String,
    pub token: String,
}

fn place(p: jellyfin::Place) -> MediaPlace {
    MediaPlace {
        address: p.address,
        id: p.id,
        name: p.name,
        version: p.version,
        emby: p.emby,
        plex: p.plex,
    }
}
fn unplace(p: &MediaPlace) -> jellyfin::Place {
    jellyfin::Place {
        address: p.address.clone(),
        id: p.id.clone(),
        name: p.name.clone(),
        version: p.version.clone(),
        emby: p.emby,
        lectus: false,
        plex: p.plex,
    }
}
fn pass(p: jellyfin::Pass) -> MediaPass {
    MediaPass {
        user: p.user,
        user_id: p.user_id,
        token: p.token,
    }
}

/// A Plex server somebody may use. `place.address` is "" when it does not answer now.
pub struct PlexServerOut {
    pub place: MediaPlace,
    pub addresses: Vec<String>,
    pub pass: MediaPass,
}

/// Who signs in to Plex, and the people of their Plex Home.
#[frb(ignore)]
#[derive(Default)]
struct PlexWay {
    pass: jellyfin::Pass,
    people: Vec<jellyfin::PlexPerson>,
}

/// Finding a media server and signing in to it.
#[frb(opaque)]
pub struct Door {
    device: jellyfin::Device,
    /// Of the search, and of all the rest.
    finding: Mutex<Cancel>,
    cancel: Mutex<Cancel>,
    quick: Mutex<Option<jellyfin::Quick>>,
    plex: Mutex<PlexWay>,
}

impl Door {
    #[frb(sync)]
    pub fn open(d: DeviceIn) -> Door {
        Door {
            device: device(&d),
            finding: Mutex::default(),
            cancel: Mutex::default(),
            quick: Mutex::default(),
            plex: Mutex::default(),
        }
    }
    fn now(&self) -> Cancel {
        self.cancel.lock().unwrap().clone()
    }

    /// `own` are the addresses of this device; `shout` is the port to ask everybody on, 0 where the system does not allow that; `port` is tried on every address of the network.
    pub fn find(&self, own: Vec<String>, shout: u16, port: u16, sink: StreamSink<MediaPlace>) {
        let c = {
            let mut c = self.finding.lock().unwrap();
            c.cancel();
            *c = Cancel::new();
            c.clone()
        };
        jellyfin::find_servers(
            &own,
            (shout > 0).then_some(shout),
            port,
            &self.device.version,
            &c,
            &|p| drop(sink.add(place(p))),
        );
    }

    pub fn look(&self, address: String) -> Result<MediaPlace, String> {
        jellyfin::look(&address, &self.device.version, &self.now())
            .map(place)
            .map_err(|p| p.words)
    }
    pub fn people(&self, place: MediaPlace) -> Vec<MediaPerson> {
        jellyfin::people_of(&unplace(&place), &self.device, &self.now())
            .into_iter()
            .map(|p| MediaPerson {
                name: p.name,
                picture: p.picture,
                password: p.password,
            })
            .collect()
    }
    pub fn sign_in(
        &self,
        place: MediaPlace,
        name: String,
        password: String,
    ) -> Result<MediaPass, String> {
        jellyfin::sign_in(
            &unplace(&place),
            &name,
            &password,
            &self.device,
            &self.now(),
        )
        .map(pass)
        .map_err(|p| p.words)
    }
    pub fn quick_there(&self, place: MediaPlace) -> bool {
        jellyfin::quick_there(&unplace(&place), &self.device, &self.now())
    }
    /// Gives the code to type on another device.
    pub fn quick_start(&self, place: MediaPlace) -> Result<String, String> {
        let q = jellyfin::quick_start(&unplace(&place), &self.device, &self.now())
            .map_err(|p| p.words)?;
        let code = q.code.clone();
        *self.quick.lock().unwrap() = Some(q);
        Ok(code)
    }
    /// Until the code was typed; None when it was stopped.
    pub fn quick_wait(&self, place: MediaPlace) -> Result<Option<MediaPass>, String> {
        let Some(q) = self.quick.lock().unwrap().clone() else {
            return Ok(None);
        };
        match jellyfin::quick_wait(&unplace(&place), &q, &self.device, &self.now()) {
            Ok(p) => Ok(Some(pass(p))),
            Err(p) if p.kind == core::ProblemKind::Cancelled => Ok(None),
            Err(p) => Err(p.words),
        }
    }
    /// Gives the code to type at plex.tv/link.
    pub fn plex_start(&self) -> Result<String, String> {
        let q = jellyfin::plex_start(&self.device, &self.now()).map_err(|p| p.words)?;
        let code = q.code.clone();
        *self.quick.lock().unwrap() = Some(q);
        Ok(code)
    }
    /// Until the code was typed; then the people of their Plex Home, nobody when they are alone. None when it was stopped.
    pub fn plex_wait(&self) -> Result<Option<Vec<MediaPerson>>, String> {
        let Some(q) = self.quick.lock().unwrap().clone() else {
            return Ok(None);
        };
        let pass = match jellyfin::plex_wait(&q, &self.device, &self.now()) {
            Ok(p) => p,
            Err(p) if p.kind == core::ProblemKind::Cancelled => return Ok(None),
            Err(p) => return Err(p.words),
        };
        let people = jellyfin::plex_people(&pass, &self.device, &self.now());
        let out = people
            .iter()
            .map(|p| MediaPerson {
                name: p.name.clone(),
                picture: p.picture.clone(),
                password: p.pin,
            })
            .collect();
        *self.plex.lock().unwrap() = PlexWay { pass, people };
        Ok(Some(out))
    }
    /// The servers of whom the code let in, or of the person with this number at their Plex Home.
    pub fn plex_servers(
        &self,
        person: Option<u32>,
        pin: String,
    ) -> Result<Vec<PlexServerOut>, String> {
        let (mut who, to) = {
            let w = self.plex.lock().unwrap();
            (
                w.pass.clone(),
                person.and_then(|n| w.people.get(n as usize).cloned()),
            )
        };
        if let Some(to) = to {
            who = jellyfin::plex_switch(&who, &to, &pin, &self.device, &self.now())
                .map_err(|p| p.words)?;
        }
        let l =
            jellyfin::plex_servers(&who, &self.device, &self.now()).map_err(|p| p.words)?;
        Ok(l.into_iter()
            .map(|s| PlexServerOut {
                place: place(s.place),
                addresses: s.addresses,
                pass: pass(s.pass),
            })
            .collect())
    }
    /// Ends everything that still runs here; the next question starts anew.
    #[frb(sync)]
    pub fn stop(&self) {
        self.finding.lock().unwrap().cancel();
        let mut c = self.cancel.lock().unwrap();
        c.cancel();
        *c = Cancel::new();
    }
}

/// The name of LectusPlay Home when this device has joined it, else "".
#[frb(sync)]
pub fn home_name() -> String {
    home_status()
        .filter(|s| s.joined)
        .map(|s| s.name)
        .unwrap_or_default()
}
fn home_status() -> Option<core::HomeStatus> {
    HOME.lock().unwrap().as_ref().map(|h| h.status())
}
/// Its number, for [`sid`].
#[frb(sync)]
pub fn home_id() -> String {
    HOME.lock()
        .unwrap()
        .as_ref()
        .map(|h| h.number())
        .unwrap_or_default()
}

/// Signs this device out at a media server that was removed here.
pub fn leave(service: OtherIn, address: String) {
    if service.kind == "plex" {
        return; // see MediaServer::leave
    }
    let m = MediaServer::new(
        0,
        &service.server,
        service.kind == "emby",
        vec![address],
        &service.user_id,
        &service.token,
        device(&service.device),
    );
    let _ = m.leave(&Cancel::new());
}
