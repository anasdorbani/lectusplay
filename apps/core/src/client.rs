//! Talks to a service: signs in, fetches its lists and its guide, and knows where things play. Goes over to another address of the same login when one stops.

use crate::address::{Login, base, enc, shown, web};
use crate::java::{clip, number};
use crate::json::Json;
use crate::lists::{Headers, List, Writer, playlist};
use crate::net::{Ask, Cancel, Fail, open, text};
use crate::portal::{Line, Portal};
use crate::problem::{Problem, ProblemKind};
use crate::xmltv::{Programme, fill_ends, guide, guide_names, guide_time};
use crate::{Kind, Title, names};
use std::collections::HashSet;
use std::io::{self, BufRead};
use std::sync::{Arc, Mutex, MutexGuard, mpsc};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// What is going on, for a screen that shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Progress {
    /// So many titles or programmes came so far.
    Count(u32),
    /// The connection was cut; this is the second or third try.
    Retry(u8),
    /// Another address took over; only its host.
    Moved(String),
}
type On<'a> = &'a (dyn Fn(Progress) + Send + Sync);

/// What the service says about a login.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Account {
    pub status: String,
    /// In milliseconds since 1970, or 0 when it does not end.
    pub expires: i64,
    /// How many can watch at the same time, and how many do.
    pub screens: i32,
    pub used: i32,
    /// The service's clock, such as "Europe/London".
    pub zone: String,
    /// Channels only come as HLS.
    pub hls_only: bool,
}

/// How one address did.
#[derive(Clone, Debug, PartialEq)]
pub struct AddressState {
    pub address: String,
    pub works: bool,
    /// How long it took to answer; 0 when it did not.
    pub milliseconds: u32,
    /// "120 ms", "Login refused", "No answer".
    pub words: String,
}

/// An episode of a show.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Episode {
    pub id: String,
    pub season: i32,
    pub number: i32,
    /// Without the name of the show; may be "".
    pub title: String,
    pub extension: String,
    pub seconds: i32,
    pub picture: String,
    pub plot: String,
    /// When it was first shown, as "2026-12-14", or "".
    pub day: String,
    /// When the service got it, in milliseconds since 1970.
    pub added: i64,
    pub rating: f32,
    /// Where the intro and the credits are, when the service says so: see [`times`].
    pub times: String,
    /// Those that Home knows.
    pub marks: Vec<crate::Mark>,
}

/// More about a movie.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MovieDetails {
    pub plot: String,
    pub cast: String,
    pub director: String,
    pub genre: String,
    pub released: String,
    /// Upright, as a poster.
    pub picture: String,
    /// Made to fill a screen.
    pub wide: String,
    pub seconds: i32,
    pub rating: f32,
    pub times: String,
    /// What only media servers and Home know.
    pub more: crate::jellyfin::More,
}

struct State {
    /// The address in use.
    now: String,
    zone: String,
    hls: bool,
    /// When all were last looked at, and whether another one was not needed or did not work.
    looked: Option<(Instant, bool)>,
}

/// A service with an Xtream login. Can be used from several threads at once.
pub struct Client {
    service: u16,
    login: Login,
    agent: String,
    state: Mutex<State>,
    /// Held while looking for another address: many can ask at once, only one looks.
    finding: Mutex<()>,
    portal: Option<Portal>,
}

/// So many addresses are asked at the same time: a long list all at once is a lot for a small VPN.
const AT_ONCE: usize = 6;
/// So long is it known that none works, and that the one in use does. The second is short: it may stop right after it was asked.
const AGAIN: Duration = Duration::from_secs(15);
const SURE: Duration = Duration::from_secs(3);
/// The address in use begins this much earlier than the others.
const HEAD_START: Duration = Duration::from_millis(1200);

fn seconds(n: u64) -> Duration {
    Duration::from_secs(n)
}

fn stopped() -> io::Error {
    io::Error::other(crate::net::Stopped)
}

impl Client {
    /// `user_agent` is what servers see; something plain, such as "LectusPlay/1.0".
    pub fn new(service: u16, login: Login, user_agent: &str) -> Client {
        let now = login.addresses.first().cloned().unwrap_or_default();
        let portal = login.is_portal().then(Portal::default);
        Client { service, login, portal, agent: user_agent.into(), state: Mutex::new(State { now, zone: String::new(), hls: false, looked: None }), finding: Mutex::new(()) }
    }

    /// The same questions at a Stalker portal, when this is one.
    fn line<T>(&self, cancel: &Cancel, on: On, f: impl FnOnce(Line) -> T) -> Option<T> {
        let portal = self.portal.as_ref()?;
        Some(f(Line { login: &self.login, portal, address: &|| self.address(), find: &|tried| self.find(tried, cancel, on), cancel }))
    }
    /// A Stalker portal: where something plays has to be asked for each time.
    pub fn is_portal(&self) -> bool {
        self.portal.is_some()
    }
    /// What the servers of its streams want to hear, or "".
    pub fn stream_agent(&self) -> &str {
        if self.portal.is_some() { crate::portal::AGENT } else { "" }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
    /// The address in use now; keep it for the next start.
    pub fn address(&self) -> String {
        self.state().now.clone()
    }
    /// Uses this one from now on, if it is one of the login's.
    pub fn use_address(&self, address: &str) -> bool {
        let found = self.login.addresses.iter().find(|a| base(a) == base(address));
        if let Some(a) = found {
            let mut s = self.state();
            s.now = a.clone();
            s.looked = None;
        }
        found.is_some()
    }
    /// What an earlier sign-in said, so that addresses of streams are right without another one.
    pub fn restore(&self, account: &Account) {
        let mut s = self.state();
        s.zone = account.zone.clone();
        s.hls = account.hls_only;
    }

    fn api(&self, address: &str, action: &str) -> String {
        let q = format!("{address}/player_api.php?username={}&password={}", enc(&self.login.user), enc(&self.login.password));
        if action.is_empty() { q } else { format!("{q}&action={action}") }
    }

    fn ask<'a>(&'a self, wait: u64, cancel: &'a Cancel) -> Ask<'a> {
        Ask { agent: &self.agent, headers: None, connect: seconds(if self.login.addresses.len() > 1 { 6 } else { 12 }), wait: seconds(wait), cancel }
    }

    // ---- signing in

    /// Checks the login and reads what the service says about it. With several addresses the first that takes it is used from now on.
    pub fn sign_in(&self, cancel: &Cancel) -> Result<Account, Problem> {
        let now = self.address();
        if now.is_empty() {
            return Err(Problem::server("Type the address of your service.", "No address"));
        }
        let (address, a) = if self.login.addresses.len() > 1 { self.race(&now, cancel)? } else { (now.clone(), sign(&self.login, &now, &self.agent, 20, cancel)?) };
        let mut s = self.state();
        if s.now == now {
            s.now = address;
        }
        s.zone = a.zone.clone();
        s.hls = a.hls_only;
        Ok(a)
    }

    /// Asks all of them, the one in use a little earlier; the first that takes the login wins.
    fn race(&self, first: &str, cancel: &Cancel) -> Result<(String, Account), Problem> {
        let mut l: Vec<String> = self.login.addresses.clone();
        l.sort_by_key(|a| a != first);
        let all = cancel.child();
        let (to, from) = mpsc::channel();
        let (mut out, mut back) = (0, 0);
        let began = Instant::now();
        let mut why: Option<Problem> = None;
        let result = loop {
            if back == l.len() {
                let p = why.unwrap_or_else(Problem::cancelled);
                break Err(if p.kind == ProblemKind::Server && l.len() > 1 {
                    Problem::server(format!("None of your {} addresses answered. Check your internet or VPN, or ask your provider.", l.len()), "No answer")
                } else {
                    p
                });
            }
            if out < l.len() && out - back < AT_ONCE && (out == 0 || back > 0 || began.elapsed() >= HEAD_START) {
                let (to, login, a, agent, c) = (to.clone(), self.login.clone(), l[out].clone(), self.agent.clone(), all.clone());
                out += 1;
                std::thread::spawn(move || {
                    let r = sign(&login, &a, &agent, 8, &c);
                    let _ = to.send((a, r));
                });
                continue;
            }
            if cancel.is_cancelled() {
                break Err(Problem::cancelled());
            }
            match from.recv_timeout(Duration::from_millis(50)) {
                Ok((a, Ok(account))) => break Ok((a, account)),
                Ok((_, Err(p))) => {
                    back += 1;
                    if why.as_ref().is_none_or(|w| p.kind == ProblemKind::Expired || w.kind == ProblemKind::Server) {
                        why = Some(p);
                    }
                }
                Err(_) => {}
            }
        };
        all.cancel(); // a service counts a connection until it is closed
        result
    }

    /// After something failed at one address: looks for one that takes this login and uses it from now on. True when there is another one.
    fn find(&self, tried: &str, cancel: &Cancel, on: On) -> bool {
        if self.login.addresses.len() < 2 {
            return false;
        }
        let _one = self.finding.lock().unwrap_or_else(|e| e.into_inner());
        {
            let s = self.state();
            if s.now != tried {
                return true;
            }
            if s.looked.is_some_and(|(t, works)| t.elapsed() < if works { SURE } else { AGAIN }) {
                return false;
            }
        }
        let got = self.race(tried, cancel);
        if cancel.is_cancelled() {
            return false;
        }
        let mut s = self.state();
        s.looked = Some((Instant::now(), got.is_ok()));
        match got {
            Ok((a, _)) if a != tried => {
                on(Progress::Moved(shown(&a)));
                s.now = a;
                true
            }
            _ => false,
        }
    }

    /// Asks every address by itself, for a list of them with how they do.
    pub fn check_addresses(&self, cancel: &Cancel) -> Vec<AddressState> {
        let l = &self.login.addresses;
        let next = std::sync::atomic::AtomicUsize::new(0);
        let out = Mutex::new(vec![None; l.len()]);
        std::thread::scope(|s| {
            for _ in 0..AT_ONCE.min(l.len()) {
                s.spawn(|| {
                    while let Some(a) = l.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                        let began = Instant::now();
                        let r = sign(&self.login, a, &self.agent, 8, cancel);
                        let ms = began.elapsed().as_millis().max(1) as u32;
                        let x = AddressState { address: a.clone(), works: r.is_ok(), milliseconds: if r.is_ok() { ms } else { 0 }, words: r.map_or_else(|p| p.brief, |_| format!("{ms} ms")) };
                        if let Some(i) = l.iter().position(|y| y == a) {
                            out.lock().unwrap_or_else(|e| e.into_inner())[i] = Some(x);
                        }
                    }
                });
            }
        });
        out.into_inner().unwrap_or_else(|e| e.into_inner()).into_iter().flatten().collect()
    }

    // ---- questions about one thing

    fn json(&self, action: &str, cancel: &Cancel) -> Result<Json, Problem> {
        for _ in 0..2 {
            let now = self.address();
            let r = text(&self.api(&now, action), &self.ask(20, cancel), 8 << 20).and_then(|b| {
                // An address that was given up often shows a page instead.
                Json::read(&b[..]).ok().filter(|j| matches!(j, Json::Object(_) | Json::List(_))).ok_or(Fail::Bad)
            });
            match r {
                Ok(j) => return Ok(j),
                Err(Fail::Cancelled) => return Err(Problem::cancelled()),
                Err(f) => {
                    if !self.find(&now, cancel, &|_| {}) {
                        return Err(if cancel.is_cancelled() { Problem::cancelled() } else { why(f, &now) });
                    }
                }
            }
        }
        Err(Problem::server("Your service did not answer. Try again in a while.", "No answer"))
    }

    /// The episodes of a show, in order.
    pub fn episodes(&self, show: &Title, cancel: &Cancel) -> Result<Vec<Episode>, Problem> {
        if let Some(r) = self.line(cancel, &|_| {}, |l| l.episodes(show)) {
            return r;
        }
        let j = self.json(&format!("get_series_info&series_id={}", enc(&show.id)), cancel)?;
        if j.get("user_info").is_some() && j.get("episodes").is_none() {
            return Err(Problem::server("Your service did not send the episodes.", "No episodes"));
        }
        Ok(episodes(&j, &show.name))
    }

    /// More about a movie; empty where the service says nothing.
    pub fn movie(&self, movie: &Title, cancel: &Cancel) -> Result<MovieDetails, Problem> {
        if self.is_portal() {
            return Ok(crate::portal::movie(movie));
        }
        let j = self.json(&format!("get_vod_info&vod_id={}", enc(&movie.id)), cancel)?;
        let Some(i) = j.get("info") else { return Ok(MovieDetails::default()) };
        let t = |k: &str| i.text(k).trim().to_string();
        let either = |a: String, b: String| if a.is_empty() { b } else { a };
        Ok(MovieDetails {
            plot: either(t("plot"), t("description")),
            cast: either(t("cast"), t("actors")),
            director: t("director"),
            genre: t("genre"),
            released: either(t("releasedate"), t("release_date")),
            picture: either(t("movie_image"), t("cover_big")),
            wide: Some(match i.get("backdrop_path") {
                Some(Json::List(l)) => l.iter().find_map(|x| if let Json::Text(x) = x { Some(x.clone()) } else { None }).unwrap_or_default(),
                _ => t("backdrop_path"),
            })
            .filter(|x| x.starts_with("http"))
            .unwrap_or_default(),
            seconds: i.int("duration_secs", 0),
            rating: crate::java::decimal(Some(&t("rating"))),
            times: times(&j),
            more: Default::default(),
        })
    }

    /// One channel's programmes, for services without a full guide.
    pub fn channel_guide(&self, channel: &Title, cancel: &Cancel) -> Result<Vec<Programme>, Problem> {
        if let Some(r) = self.line(cancel, &|_| {}, |l| l.channel_guide(channel)) {
            return r;
        }
        let id = enc(&channel.id);
        let listed = |j: &Json| if let Some(Json::List(l)) = j.get("epg_listings") { l.clone() } else { Vec::new() };
        let mut l = match self.json(&format!("get_simple_data_table&stream_id={id}"), cancel) {
            Ok(j) => listed(&j),
            Err(p) if p.kind == ProblemKind::Cancelled => return Err(p),
            Err(_) => Vec::new(),
        };
        if l.is_empty() {
            l = listed(&self.json(&format!("get_short_epg&limit=12&stream_id={id}"), cancel)?);
        }
        let zone = self.state().zone.clone();
        let time = |o: &Json, secs: &str, words: &str| {
            let t = number(Some(&o.text(secs))) * 1000;
            if t > 0 {
                return t;
            }
            // "2026-12-25 20:45:00" on the server's clock
            let t = guide_time(&o.text(words).chars().filter(char::is_ascii_digit).collect::<String>());
            if t == 0 { 0 } else { t - offset(&zone, t) }
        };
        Ok(l.iter()
            .filter_map(|o| {
                let (start, stop) = (time(o, "start_timestamp", "start"), time(o, "stop_timestamp", "end"));
                (start != 0 && stop > start).then(|| Programme {
                    channel: format!("#{}", channel.id),
                    start,
                    stop,
                    title: base64(&o.text("title")),
                    text: Some(clip(&base64(&o.text("description")), 400).to_string()),
                })
            })
            .collect())
    }

    // ---- lists

    /// Fetches all channels, movies or shows with their categories. What came before a cut is given too; see [`List::complete`].
    pub fn load(&self, kind: Kind, cancel: &Cancel, on: On) -> Result<List, Problem> {
        if let Some(r) = self.line(cancel, on, |l| l.load(self.service, kind, on)) {
            return r;
        }
        let (cats, titles, what) = match kind {
            Kind::Live => ("get_live_categories", "get_live_streams", "channels"),
            Kind::Movie => ("get_vod_categories", "get_vod_streams", "movies"),
            Kind::Series => ("get_series_categories", "get_series", "shows"),
        };
        let mut known = Writer::new(self.service);
        // Without them the titles still load.
        let _ = self.whole(&|a| self.api(a, cats), 90, cancel, on, |b| {
            known = Writer::new(self.service);
            (known.categories(kind, b), 0)
        });
        let known = known.finish(true);
        let mut best: Option<Writer> = None;
        let r = self.whole(&|a| self.api(a, titles), 90, cancel, on, |b| {
            let mut w = Writer::with_categories(&known);
            let r = w.streams(kind, b, |n| counted(n, cancel, on));
            let n = w.list.len();
            if r.is_ok() || best.as_ref().is_none_or(|b| b.list.len() < n) {
                best = Some(w);
            }
            (r, n)
        });
        finish(r, best, &self.address(), what)
    }

    /// Fetches the guide, keeping only these channels (see [`crate::guide_channels`]) and what is on between two times, in milliseconds since 1970. `url` is for a guide from elsewhere.
    pub fn guide(&self, url: Option<String>, channels: &HashSet<String>, from: i64, to: i64, cancel: &Cancel, on: On) -> Result<Vec<Programme>, Problem> {
        let own = |a: &str| format!("{a}/xmltv.php?username={}&password={}", enc(&self.login.user), enc(&self.login.password));
        let elsewhere = url.is_some();
        if let Some(r) = self.line(cancel, on, |l| l.guide(channels, from, to)).filter(|_| !elsewhere) {
            return r;
        }
        let address = |a: &str| url.clone().unwrap_or_else(|| own(a));
        let mut best = Vec::new();
        let once = |b: &mut dyn BufRead| read_programmes(b, channels, from, to, cancel, on, &mut best);
        let r = if elsewhere { whole(&|| address(""), &self.ask(120, cancel), on, once) } else { self.whole(&address, 120, cancel, on, once) };
        guide_result(r, best, &url.unwrap_or_else(|| self.address()))
    }

    /// The channels of the guide of this login, to choose one by hand: see [`crate::suggest_guides`]. It reads the whole guide.
    pub fn guide_names(&self, cancel: &Cancel, on: On) -> Result<Vec<crate::GuideName>, Problem> {
        let own = |a: &str| format!("{a}/xmltv.php?username={}&password={}", enc(&self.login.user), enc(&self.login.password));
        if self.is_portal() {
            return Ok(vec![]);
        }
        let mut best = Vec::new();
        let r = self.whole(&own, 120, cancel, on, |b| read_names(b, cancel, on, &mut best));
        names_result(r, best, &self.address())
    }

    /// A long answer, at whatever address works.
    fn whole(&self, url: &dyn Fn(&str) -> String, wait: u64, cancel: &Cancel, on: On, mut read: impl FnMut(&mut dyn BufRead) -> (io::Result<()>, usize)) -> Result<(), Fail> {
        let mut moves = 0;
        loop {
            let now = self.address();
            let mut any = 0;
            let r = whole(&|| url(&now), &self.ask(wait, cancel), on, |b| {
                let r = read(b);
                any = any.max(r.1);
                r
            });
            match r {
                Err(f) if f != Fail::Cancelled && moves < 3 && self.find(&now, cancel, on) => moves += 1,
                r => return if cancel.is_cancelled() { Err(Fail::Cancelled) } else { r },
            }
        }
    }

    // ---- where things play

    /// Where a channel or a film plays; a portal is asked for it, and its answer is good once.
    pub fn play(&self, t: &Title, hls: bool, cancel: &Cancel) -> Result<String, Problem> {
        self.line(cancel, &|_| {}, |l| l.play(t)).unwrap_or_else(|| Ok(self.play_url(t, hls)))
    }
    pub fn play_episode(&self, e: &Episode, cancel: &Cancel) -> Result<String, Problem> {
        self.line(cancel, &|_| {}, |l| l.play_episode(e)).unwrap_or_else(|| Ok(self.episode_url(e)))
    }
    /// See [`Client::catch_up_url`].
    pub fn play_past(&self, t: &Title, start: i64, stop: i64, other: bool, cancel: &Cancel) -> Result<String, Problem> {
        self.line(cancel, &|_| {}, |l| l.play_past(t, start, stop, other)).unwrap_or_else(|| Ok(self.catch_up_url(t, start, stop, other)))
    }

    /// Where a channel or a movie plays. Has the login in it: never log or show it.
    pub fn play_url(&self, t: &Title, hls: bool) -> String {
        if let Some(u) = t.url.as_ref().filter(|u| u.starts_with("http")) {
            return u.clone();
        }
        let s = self.state();
        let who = format!("{}/{}/{}", enc(&self.login.user), enc(&self.login.password), t.id);
        match t.kind {
            Kind::Live => format!("{}/live/{who}.{}", s.now, if hls || s.hls { "m3u8" } else { "ts" }),
            _ => format!("{}/movie/{who}.{}", s.now, extension(t.extension.as_deref())),
        }
    }

    pub fn episode_url(&self, e: &Episode) -> String {
        format!("{}/series/{}/{}/{}.{}", self.state().now, enc(&self.login.user), enc(&self.login.password), e.id, extension(Some(&e.extension)))
    }

    /// A programme that already started or ended, from the service's own archive. `other` is the second way services have for it, for when the first does not open.
    pub fn catch_up_url(&self, t: &Title, start: i64, stop: i64, other: bool) -> String {
        let s = self.state();
        let minutes = ((stop - start + 59999) / 60000).max(1);
        let at = clock(&s.zone, start);
        let (user, pass) = (enc(&self.login.user), enc(&self.login.password));
        if other {
            return format!("{}/streaming/timeshift.php?username={user}&password={pass}&stream={}&start={at}&duration={minutes}", s.now, t.id);
        }
        format!("{}/timeshift/{user}/{pass}/{minutes}/{at}/{}.ts", s.now, t.id)
    }
}

/// A programme from the past of a playlist's channel.
pub fn playlist_catch_up_url(t: &Title, start: i64, stop: i64) -> Option<String> {
    let url = t.url.as_ref()?;
    let (from, to, now) = (start / 1000, stop / 1000, now_ms() / 1000);
    let Some(source) = t.extension.as_ref().filter(|s| !s.is_empty()) else {
        return Some(format!("{url}{}utc={from}&lutc={now}", if url.contains('?') { "&" } else { "?" }));
    };
    let secs = ((stop - start + 59999) / 60000).max(1) * 60;
    let mut v = source.clone();
    for (k, x) in [("${start}", from), ("{utc}", from), ("${end}", to), ("{utcend}", to), ("${timestamp}", now), ("{lutc}", now), ("${duration}", secs), ("{duration}", secs)] {
        v = v.replace(k, &x.to_string());
    }
    Some(if v.starts_with("http") { v } else { format!("{url}{v}") })
}

/// Fetches a playlist (M3U). Its guide is in [`List::guide_url`].
pub fn load_playlist(service: u16, url: &str, user_agent: &str, cancel: &Cancel, on: On) -> Result<List, Problem> {
    let url = web(url);
    let ask = Ask { agent: user_agent, headers: None, connect: seconds(12), wait: seconds(90), cancel };
    let mut best: Option<Writer> = None;
    let r = whole(&|| url.clone(), &ask, on, |b| {
        let mut w = Writer::new(service);
        let r = playlist(&mut w, b, |n| counted(n, cancel, on));
        let n = w.list.len();
        if r.is_ok() || best.as_ref().is_none_or(|b| b.list.len() < n) {
            best = Some(w);
        }
        (r, n)
    });
    let l = finish(r, best, &url, "channels")?;
    if l.is_empty() { Err(Problem::no_channels()) } else { Ok(l) }
}

/// Fetches a guide that belongs to no login, such as a playlist's. See [`Client::guide`].
#[allow(clippy::too_many_arguments)]
pub fn load_guide(url: &str, headers: Option<Headers>, user_agent: &str, channels: &HashSet<String>, from: i64, to: i64, cancel: &Cancel, on: On) -> Result<Vec<Programme>, Problem> {
    let ask = Ask { agent: user_agent, headers, connect: seconds(12), wait: seconds(120), cancel };
    let mut best = Vec::new();
    let r = whole(&|| url.to_string(), &ask, on, |b| read_programmes(b, channels, from, to, cancel, on, &mut best));
    guide_result(r, best, url)
}

/// The channels of a guide that belongs to no login: see [`Client::guide_names`].
pub fn load_guide_names(url: &str, headers: Option<Headers>, user_agent: &str, cancel: &Cancel, on: On) -> Result<Vec<crate::GuideName>, Problem> {
    let ask = Ask { agent: user_agent, headers, connect: seconds(12), wait: seconds(120), cancel };
    let mut best = Vec::new();
    let r = whole(&|| url.to_string(), &ask, on, |b| read_names(b, cancel, on, &mut best));
    names_result(r, best, url)
}

fn read_names(b: &mut dyn BufRead, cancel: &Cancel, on: On, best: &mut Vec<crate::GuideName>) -> (io::Result<()>, usize) {
    let (l, r) = guide_names(b, |n| counted(n, cancel, on));
    let n = l.len();
    if r.is_ok() || n > best.len() {
        *best = l;
    }
    (r, n)
}

fn names_result(r: Result<(), Fail>, l: Vec<crate::GuideName>, url: &str) -> Result<Vec<crate::GuideName>, Problem> {
    match r {
        Err(Fail::Cancelled) => Err(Problem::cancelled()),
        Err(Fail::Bad) if l.is_empty() => Err(Problem::not_a_guide()),
        Err(f) if l.is_empty() => Err(why(f, url)),
        _ => Ok(l),
    }
}

fn read_programmes(b: &mut dyn BufRead, channels: &HashSet<String>, from: i64, to: i64, cancel: &Cancel, on: On, best: &mut Vec<Programme>) -> (io::Result<()>, usize) {
    let mut l = Vec::new();
    let r = guide(b, channels, from, to, |p| {
        l.push(p);
        counted(l.len(), cancel, on)
    });
    let n = l.len();
    if r.is_ok() || n > best.len() {
        *best = l;
    }
    (r, n)
}

fn guide_result(r: Result<(), Fail>, mut l: Vec<Programme>, url: &str) -> Result<Vec<Programme>, Problem> {
    match r {
        Err(Fail::Cancelled) => return Err(Problem::cancelled()),
        Err(Fail::Bad) if l.is_empty() => return Err(Problem::not_a_guide()),
        Err(f) if l.is_empty() => return Err(why(f, url)),
        _ => {}
    }
    fill_ends(&mut l);
    Ok(l)
}

fn finish(r: Result<(), Fail>, best: Option<Writer>, url: &str, what: &str) -> Result<List, Problem> {
    match r {
        Err(Fail::Cancelled) => Err(Problem::cancelled()),
        Ok(()) => Ok(best.unwrap_or_else(|| Writer::new(0)).finish(true)),
        Err(f) => match best.filter(|w| !w.list.is_empty()) {
            Some(w) => Ok(w.finish(false)),
            None => Err(match f {
                Fail::Refused(c) => Problem::server(format!("Your service answered with error {c} when asked for its {what}."), format!("Error {c}")),
                Fail::Silent => Problem::server(format!("Your service stopped answering while sending its {what}."), "No answer"),
                Fail::Bad => Problem::server(format!("Your service did not send a list of {what}."), "Not a list"),
                Fail::HungUp => Problem::server(format!("Your service cut the connection while sending its {what}."), "Cut off"),
                f => why(f, url),
            }),
        },
    }
}

fn counted(n: usize, cancel: &Cancel, on: On) -> io::Result<()> {
    if n.is_multiple_of(500) || n == 1 {
        on(Progress::Count(n as u32));
        if cancel.is_cancelled() {
            return Err(stopped());
        }
    }
    Ok(())
}

/// Reads a long answer while it comes. One that is cut off is asked for again, twice.
fn whole(url: &dyn Fn() -> String, ask: &Ask, on: On, mut read: impl FnMut(&mut dyn BufRead) -> (io::Result<()>, usize)) -> Result<(), Fail> {
    let mut last = Fail::Bad;
    for turn in 1..=3u8 {
        if turn > 1 {
            on(Progress::Retry(turn));
            if !ask.cancel.sleep(Duration::from_millis(turn as u64 * 700)) {
                return Err(Fail::Cancelled);
            }
        }
        let mut n = 0;
        let r = open(&url(), ask).and_then(|mut b| {
            let r = read(&mut b);
            n = r.1;
            r.0.map_err(|e| Fail::of(&e))
        });
        if ask.cancel.is_cancelled() {
            return Err(Fail::Cancelled);
        }
        last = match r {
            Ok(()) => return Ok(()),
            Err(f) => f,
        };
        // Asking again only helps when it was cut, or when the server is in trouble.
        let again = match last {
            Fail::Refused(c) => c >= 500,
            Fail::Bad => false,
            _ => n > 0,
        };
        if !again {
            break;
        }
    }
    Err(last)
}

pub(crate) fn why(f: Fail, url: &str) -> Problem {
    let host = shown(url);
    match f {
        Fail::Cancelled => Problem::cancelled(),
        Fail::Refused(401 | 403) => Problem::new(ProblemKind::Login, "The server answered, but not to this username and password. Check capital letters.", "Login refused"),
        Fail::Refused(c) => Problem::server(format!("The server answered with error {c}. Check the address, or try again later."), format!("Error {c}")),
        Fail::HungUp => Problem::server(format!("{host} hung up without an answer. Some services turn VPN servers away: try another one in your VPN app."), "Turned away"),
        Fail::Unknown => Problem::server(format!("No answer from {host}. Check the address and your Wi-Fi."), "Not found"),
        Fail::Unsafe => Problem::server(format!("{host} could not prove that it is who it says, so nothing was sent to it. Check the address, or ask your provider."), "Not safe"),
        Fail::Bad => Problem::server("That address answered, but it is not an Xtream service.", "Not a TV service"),
        _ => Problem::server(format!("No answer from {host}. Check the address and your Wi-Fi."), "No answer"),
    }
}

fn sign(login: &Login, address: &str, agent: &str, wait: u64, cancel: &Cancel) -> Result<Account, Problem> {
    if login.is_portal() {
        return crate::portal::sign(login, address, wait, cancel);
    }
    let url = format!("{address}/player_api.php?username={}&password={}", enc(&login.user), enc(&login.password));
    if crate::address::Url::parse(&url).is_none() {
        return Err(Problem::server("Not a usable address.", "No answer"));
    }
    let ask = Ask { agent, headers: None, connect: seconds(if login.addresses.len() > 1 { 6 } else { 12 }), wait: seconds(wait), cancel };
    let b = text(&url, &ask, 1 << 20).map_err(|f| why(f, address))?;
    let j = Json::read(&b[..]).ok().filter(|j| matches!(j, Json::Object(_))).ok_or_else(|| why(Fail::Bad, address))?;
    let refused = || Problem::new(ProblemKind::Login, "The server answered, but not to this username and password. Check capital letters.", "Login refused");
    let u = j.get("user_info").filter(|u| matches!(u, Json::Object(_))).ok_or_else(refused)?;
    if u.text("auth") == "0" {
        return Err(refused());
    }
    let status = Some(u.text("status")).filter(|s| !s.is_empty()).unwrap_or_else(|| "Active".into());
    let hls_only = matches!(u.get("allowed_output_formats"), Some(Json::List(l)) if !l.is_empty() && !l.contains(&Json::Text("ts".into())));
    let a = Account {
        expires: number(Some(&u.text("exp_date"))).saturating_mul(1000),
        screens: number(Some(&u.text("max_connections"))) as i32,
        used: number(Some(&u.text("active_cons"))) as i32,
        zone: j.get("server_info").map(|v| v.text("timezone")).unwrap_or_default(),
        hls_only,
        status,
    };
    if a.expires > 0 && a.expires < now_ms() || a.status.eq_ignore_ascii_case("Expired") {
        return Err(Problem::new(ProblemKind::Expired, "This subscription has ended. Renew it with your provider, then try again.", "Ended"));
    }
    if a.status.eq_ignore_ascii_case("Banned") || a.status.eq_ignore_ascii_case("Disabled") {
        return Err(Problem::new(ProblemKind::Login, "Your provider has switched this login off.", "Login refused"));
    }
    Ok(a)
}

pub(crate) fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

fn extension(e: Option<&str>) -> &str {
    e.filter(|e| !e.is_empty()).unwrap_or("mp4")
}

fn zoned(zone: &str) -> jiff::tz::TimeZone {
    if zone.is_empty() { jiff::tz::TimeZone::system() } else { jiff::tz::TimeZone::get(zone).unwrap_or(jiff::tz::TimeZone::UTC) }
}

/// How far that clock is from UTC, in milliseconds.
fn offset(zone: &str, t: i64) -> i64 {
    jiff::Timestamp::from_millisecond(t).map_or(0, |t| zoned(zone).to_offset(t).seconds() as i64 * 1000)
}

fn clock(zone: &str, t: i64) -> String {
    jiff::Timestamp::from_millisecond(t).map_or_else(|_| String::new(), |t| t.to_zoned(zoned(zone)).strftime("%Y-%m-%d:%H-%M").to_string())
}

/// Plain words that only look packed stay as they are.
fn base64(s: &str) -> String {
    let (mut o, mut n, mut bits, mut padded) = (Vec::new(), 0u32, 0, false);
    for b in s.bytes().filter(|b| !b.is_ascii_whitespace()) {
        let v = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => {
                padded = true;
                continue;
            }
            _ => return s.to_string(),
        };
        if padded {
            return s.to_string();
        }
        n = n << 6 | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            o.push((n >> bits) as u8);
        }
    }
    if bits == 6 {
        return s.to_string();
    }
    String::from_utf8(o).unwrap_or_else(|_| s.to_string())
}

/// Reads what a service sends about a show: either {"1": [...], "2": [...]} or a list of lists.
/// Lines such as "introstart=62": everything in an answer whose name speaks of the intro, the recap or the credits, whatever the service calls it.
/// The app makes times of them (lib/skip.dart), since it knows how long the film is.
fn times(o: &Json) -> String {
    fn about(k: &str) -> bool {
        ["intro", "opening", "recap", "previously", "outro", "credit", "ending"].iter().any(|w| k.contains(w))
    }
    fn read(o: &Json, above: &str, deep: u8, to: &mut Vec<String>) {
        let Json::Object(l) = o else { return };
        for (key, v) in l {
            let k = above.chars().chain(key.chars().map(|c| c.to_ascii_lowercase()).filter(char::is_ascii_lowercase)).collect::<String>();
            match v {
                Json::Object(_) if deep < 2 => read(v, if about(&k) { &k } else { "" }, deep + 1, to),
                Json::Text(s) | Json::Number(s) if about(&k) && s.len() < 20 && s.bytes().any(|b| b.is_ascii_digit()) && !s.contains('\n') => to.push(format!("{k}={s}")),
                _ => {}
            }
        }
    }
    let mut l = vec![];
    read(o, "", 0, &mut l);
    l.join("\n")
}

fn episodes(j: &Json, show: &str) -> Vec<Episode> {
    let seasons: Vec<&Json> = match j.get("episodes") {
        Some(Json::Object(l)) => l.iter().map(|x| &x.1).collect(),
        Some(Json::List(l)) => l.iter().collect(),
        _ => Vec::new(),
    };
    let mut out = Vec::new();
    for s in seasons {
        let Json::List(s) = s else { continue };
        for (i, o) in s.iter().enumerate() {
            let id = o.text("id");
            if id.is_empty() {
                continue;
            }
            let f = o.get("info").filter(|f| matches!(f, Json::Object(_)));
            let day = f.into_iter().chain([o]).flat_map(|x| ["air_date", "releasedate", "releaseDate", "release_date"].map(|k| x.text(k).trim().to_string())).find(|d| is_day(d)).unwrap_or_default();
            let added = o.text("added").trim().parse::<i64>().unwrap_or(0);
            out.push(Episode {
                id,
                season: o.int("season", 1),
                number: o.int("episode_num", i as i32 + 1),
                title: episode_title(&o.text("title"), show),
                extension: extension(Some(&o.text("container_extension"))).into(),
                seconds: f.map_or(0, |f| f.int("duration_secs", 0)),
                picture: f.map(|f| f.text("movie_image")).unwrap_or_default(),
                plot: f.map(|f| f.text("plot").trim().to_string()).unwrap_or_default(),
                day,
                added: if added > 100_000_000_000 { added } else { added * 1000 },
                rating: f.map_or(0., |f| crate::java::decimal(Some(&f.text("rating")))),
                times: times(o),
                marks: vec![],
            });
        }
    }
    out.sort_by_key(|e| (e.season, e.number));
    out
}

/// Reads the episodes out of a service's own answer from anywhere.
pub fn read_episodes(b: impl BufRead, show: &str) -> Result<Vec<Episode>, Problem> {
    Json::read(b).map(|j| episodes(&j, show)).map_err(|_| Problem::server("Your service did not send the episodes.", "No episodes"))
}

/// "2024-02-01", maybe with a time behind it.
fn is_day(d: &str) -> bool {
    let end = |s: &str| s.bytes().take(2).take_while(u8::is_ascii_digit).count();
    let two = |s: &str| s[..end(s)].parse::<u32>().ok().map(|n| (n, end(s)));
    let read = || {
        let (y, rest) = d.split_once('-').filter(|x| x.0.len() == 4 && x.0.parse::<u32>().is_ok_and(|y| (1900..2100).contains(&y)))?;
        let (m, n) = two(rest)?;
        let (day, k) = two(rest[n..].strip_prefix('-')?)?;
        let after = rest[n + 1 + k..].chars().next();
        Some((1..=12).contains(&m) && (1..=31).contains(&day) && !after.is_some_and(|c| c.is_ascii_digit()) && !(y == "1970" && d.starts_with("1970-01-01")))
    };
    read().unwrap_or(false)
}

/// "EN - The Keeper's Log - S01E03 - A Light Offshore" to "A Light Offshore".
fn episode_title(raw: &str, show: &str) -> String {
    let t = names::read_episode(raw).map_or_else(|| raw.to_string(), |e| e.3);
    let t = t.trim();
    let low = t.to_ascii_lowercase();
    let only_number = low.strip_prefix("episode ").is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    if names::same(t) == names::same(show) || only_number { String::new() } else { t.into() }
}

/// So that a client can be shared and moved freely.
const _: fn() = || {
    fn shared<T: Send + Sync + 'static>() {}
    shared::<Client>();
    shared::<crate::Catalog>();
    shared::<Arc<List>>();
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_of_the_intro_and_ratings_of_episodes() {
        let l = read_episodes(&br#"{"episodes":{"1":[{"id":"7","episode_num":1,"title":"A","info":{"rating":"8.1","intro_start":"62","introEndMs":150000,"skip_recap":{"start":0,"end":"00:00:40"},"plot":"The opening night","credits":"Ada Marsh"}},{"id":"8","title":"B"}]}}"#[..], "x").unwrap();
        assert_eq!((l[0].rating, l[0].times.as_str()), (8.1, "introstart=62\nintroendms=150000\nskiprecapstart=0\nskiprecapend=00:00:40"));
        assert_eq!((l[1].rating, l[1].times.as_str()), (0., ""));
    }
    #[test]
    fn packed_words() {
        assert_eq!(base64("TmV3cw=="), "News");
        assert_eq!(base64("Late film"), "Late film");
        assert_eq!(base64(""), "");
    }

    #[test]
    fn past_programmes() {
        let l = Login::from_typed("tv.example.com:8080", "ann", "b&c");
        let c = Client::new(1, l, "LectusPlay");
        c.restore(&Account { zone: "Europe/London".into(), ..Account::default() });
        let t = Title { id: "7".into(), ..crate::read_lists(1, Kind::Live, &b"[]"[..], &b"[{\"name\":\"x\",\"stream_id\":7}]"[..]).first_title() };
        let u = c.catch_up_url(&t, guide_time("20260701200000 +0000"), guide_time("20260701213000 +0000"), false);
        assert_eq!(u, "http://tv.example.com:8080/timeshift/ann/b%26c/90/2026-07-01:21-00/7.ts");
        assert_eq!(c.play_url(&t, false), "http://tv.example.com:8080/live/ann/b%26c/7.ts");
        assert_eq!(offset("Europe/Paris", guide_time("20260701200000")), 7200000);
    }
}
