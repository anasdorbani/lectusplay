//! Stalker portals (Ministra): a service that knows a viewer by the MAC address of their box. The questions are those its own boxes ask.
//! [`crate::Client`] comes here when the username of a login is a MAC address, so everything above it is the same as for an Xtream login.

use crate::address::{Login, enc};
use crate::client::{Account, Episode, MovieDetails, Progress, now_ms};
use crate::java::{clip, decimal, number, trim};
use crate::json::Json;
use crate::lists::{Facts, List, Writer, about};
use crate::net::{Ask, Cancel, Fail, Post, send_on};
use crate::problem::{Problem, ProblemKind};
use crate::xmltv::Programme;
use crate::{Kind, Title};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

/// A portal answers no one else.
pub(crate) const AGENT: &str = "Mozilla/5.0 (QtEmbedded; U; Linux; C) AppleWebKit/533.3 (KHTML, like Gecko) MAG200 stbapp ver: 2 rev: 250 Safari/533.3";
/// Lists come in pages of about 14: so many are asked for at the same time, and never more than this.
const AT_ONCE: usize = 6;
const MOST_PAGES: u32 = 10_000;
const HOUR: i64 = 3_600_000;

/// "00:1a:79:12:34:56" and "001A79123456", as people write them; None when it is something else.
pub fn mac_address(s: &str) -> Option<String> {
    let t = trim(s);
    let hex: Vec<char> = t.chars().filter(|c| !":- .".contains(*c)).collect();
    let signs = t.chars().count() - hex.len();
    if hex.len() != 12 || !(signs == 0 || signs == 5) || !hex.iter().all(char::is_ascii_hexdigit) {
        return None;
    }
    // Twelve digits in a row are more likely a username.
    if signs == 0 && hex.iter().all(char::is_ascii_digit) {
        return None;
    }
    Some(hex.chunks(2).map(|c| c.iter().collect::<String>().to_ascii_uppercase()).collect::<Vec<_>>().join(":"))
}

impl Login {
    /// A portal and not an Xtream service. Its password is empty, or "name:password" where a portal asks for those, too.
    pub fn is_portal(&self) -> bool {
        (self.password.is_empty() || self.password.contains(':')) && mac_address(&self.user).is_some()
    }
}

struct Session {
    address: String,
    /// Where it takes questions: this differs from portal to portal.
    at: String,
    token: String,
}

/// What is known of a channel besides its name.
#[derive(Clone)]
struct Known {
    epg: String,
}

#[derive(Default)]
pub(crate) struct Portal {
    session: Mutex<Option<Arc<Session>>>,
    channels: Mutex<Option<Arc<HashMap<String, Known>>>>,
}

fn held<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn zone() -> String {
    jiff::tz::TimeZone::system().iana_name().unwrap_or("Europe/London").to_string()
}

fn unknown() -> Problem {
    Problem::new(ProblemKind::Login, "The portal answered, but it does not know this MAC address. Check it, or ask your provider.", "Login refused")
}

/// One question and the "js" of its answer.
fn question(at: &str, query: &str, login: &Login, token: &str, wait: u64, cancel: &Cancel) -> Result<Json, Fail> {
    let mac = mac_address(&login.user).ok_or(Fail::Bad)?;
    let cookie = format!("mac={}; stb_lang=en; timezone={}", enc(&mac), enc(&zone()));
    let bearer = format!("Bearer {token}");
    let mut headers = vec![("Cookie", cookie.as_str()), ("X-User-Agent", "Model: MAG250; Link: WiFi")];
    if !token.is_empty() {
        headers.push(("Authorization", &bearer));
    }
    let ask = Ask { agent: AGENT, headers: None, connect: Duration::from_secs(if login.addresses.len() > 1 { 6 } else { 12 }), wait: Duration::from_secs(wait), cancel };
    let (code, b) = send_on(&format!("{at}?{query}&JsHttpRequest=1-xml"), &ask, &Post { method: "GET", headers: &headers, body: "" }, 64 << 20)?;
    if code >= 400 {
        return Err(Fail::Refused(code));
    }
    // "Authorization failed." comes as plain words, with a good code.
    if b.len() < 200 && String::from_utf8_lossy(&b).to_ascii_lowercase().contains("authorization failed") {
        return Err(Fail::Refused(401));
    }
    Json::read(&b[..]).ok().and_then(|j| j.get("js").cloned()).ok_or(Fail::Bad)
}

/// Goes to the portal as its box does: takes a key, shows the MAC address, and reads what the portal says about it.
fn enter(login: &Login, address: &str, wait: u64, cancel: &Cancel) -> Result<(Session, Json), Fail> {
    let mut last = Fail::Bad;
    for end in ["/portal.php", "/server/load.php", "/stalker_portal/server/load.php"] {
        let at = format!("{address}{end}");
        let token = match question(&at, "type=stb&action=handshake&token=", login, "", wait, cancel) {
            Ok(j) if !j.text("token").is_empty() => j.text("token"),
            Ok(_) => continue,
            // Nobody is there at all: the other ways lead to the same place.
            Err(f @ (Fail::Cancelled | Fail::Unknown | Fail::Unreachable | Fail::Silent | Fail::Unsafe)) => return Err(f),
            Err(f) => {
                if f != Fail::Refused(404) || last == Fail::Bad {
                    last = f;
                }
                continue;
            }
        };
        let profile = || question(&at, "type=stb&action=get_profile&hd=1&num_banks=2&stb_type=MAG250&auth_second_step=0", login, &token, wait, cancel);
        let mut j = profile()?;
        if j.text("status") == "2"
            && let Some((name, word)) = login.password.split_once(':')
        {
            question(&at, &format!("type=stb&action=do_auth&login={}&password={}", enc(name), enc(word)), login, &token, wait, cancel)?;
            j = profile()?;
        }
        return Ok((Session { address: address.into(), at, token }, j));
    }
    Err(last)
}

/// The end of a subscription, in the ways portals write it.
fn ends(words: &str) -> i64 {
    let w = trim(words);
    let at = |t: jiff::civil::DateTime| t.to_zoned(jiff::tz::TimeZone::system()).map_or(0, |z| z.timestamp().as_millisecond());
    if let Some(day) = w.get(..10).and_then(|d| d.parse::<jiff::civil::Date>().ok()) {
        return if day.year() < 2000 { 0 } else { at(day.at(23, 59, 59, 0)) };
    }
    // "March 4, 2027, 12:00 am"
    let day = w.splitn(3, ',').take(2).collect::<Vec<_>>().join(",");
    jiff::civil::Date::strptime("%B %d, %Y", trim(&day)).map_or(0, |d| at(d.at(23, 59, 59, 0)))
}

pub(crate) fn sign(login: &Login, address: &str, wait: u64, cancel: &Cancel) -> Result<Account, Problem> {
    let (s, j) = enter(login, address, wait, cancel).map_err(|f| why(f, address))?;
    if j.text("status") == "2" {
        return Err(Problem::new(ProblemKind::Login, "This portal also wants a username and a password. Type those you got from your provider.", "Login refused"));
    }
    if matches!(j.text("id").as_str(), "" | "0") {
        return Err(unknown());
    }
    if j.text("blocked") == "1" {
        return Err(Problem::new(ProblemKind::Login, "Your provider has switched this MAC address off.", "Login refused"));
    }
    let more = question(&s.at, "type=account_info&action=get_main_info", login, &s.token, wait, cancel).unwrap_or(Json::Null);
    let expires = [j.text("expire_billing_date"), more.text("end_date"), more.text("phone")].iter().map(|w| ends(w)).find(|t| *t > 0).unwrap_or(0);
    if expires > 0 && expires < now_ms() {
        return Err(Problem::new(ProblemKind::Expired, "This subscription has ended. Renew it with your provider, then try again.", "Ended"));
    }
    Ok(Account { status: "Active".into(), expires, screens: 0, used: 0, zone: zone(), hls_only: false })
}

fn why(f: Fail, address: &str) -> Problem {
    match f {
        Fail::Refused(401 | 403) => unknown(),
        Fail::Bad | Fail::Refused(404) => Problem::server("That address answered, but it is not a Stalker portal. It often ends in /c/.", "Not a portal"),
        f => crate::client::why(f, address),
    }
}

/// What a portal calls "ffmpeg http://…", without what its box does with it.
fn bare(cmd: &str) -> &str {
    let c = trim(cmd);
    let Some(i) = c.find("://") else { return c };
    let from = c[..i].rfind(|x: char| x.is_ascii_whitespace()).map_or(0, |n| n + 1);
    c[from..].split_ascii_whitespace().next().unwrap_or("")
}
/// Whether it plays as it is, without asking for a link.
fn ready(cmd: &str) -> bool {
    crate::address::Url::parse(bare(cmd)).is_some_and(|u| u.host != "localhost" && !u.path.starts_with("/ch/"))
}

fn items(j: &Json) -> Vec<Json> {
    match j.get("data").unwrap_or(j) {
        Json::List(l) => l.clone(),
        Json::Object(l) => l.iter().map(|x| x.1.clone()).filter(|x| matches!(x, Json::Object(_))).collect(),
        _ => vec![],
    }
}
/// The numbers of its episodes, where a portal keeps a season in one title.
fn numbers(j: &Json) -> Vec<i32> {
    match j.get("series") {
        Some(Json::List(l)) => l.iter().filter_map(|x| if let Json::Text(t) | Json::Number(t) = x { trim(t).parse().ok() } else { None }).collect(),
        _ => vec![],
    }
}
fn first_number(s: &str) -> Option<i32> {
    let d: String = s.chars().skip_while(|c| !c.is_ascii_digit()).take_while(char::is_ascii_digit).collect();
    d.parse().ok()
}

/// A portal as the client uses it: where it is now, who asks, and a way to another address when one stops.
pub(crate) struct Line<'a> {
    pub login: &'a Login,
    pub portal: &'a Portal,
    pub address: &'a (dyn Fn() -> String + Sync),
    pub find: &'a (dyn Fn(&str) -> bool + Sync),
    pub cancel: &'a Cancel,
}

impl Line<'_> {
    fn session(&self, old: Option<&Arc<Session>>) -> Result<Arc<Session>, Fail> {
        let now = (self.address)();
        // Held while asking: many questions begin at once, and only one of them opens the door.
        let mut s = held(&self.portal.session);
        if let Some(s) = s.as_ref().filter(|s| s.address == now && !old.is_some_and(|o| Arc::ptr_eq(o, s))) {
            return Ok(s.clone());
        }
        let (n, j) = enter(self.login, &now, 20, self.cancel)?;
        if matches!(j.text("id").as_str(), "" | "0") {
            return Err(Fail::Refused(401));
        }
        let n = Arc::new(n);
        *s = Some(n.clone());
        Ok(n)
    }

    /// Asks, with a new key when the old one is no longer taken, and elsewhere when the address stopped.
    fn ask(&self, query: &str, wait: u64) -> Result<Json, Problem> {
        let mut old: Option<Arc<Session>> = None;
        let (mut keys, mut moves, mut tries) = (0, 0, 0);
        loop {
            let now = (self.address)();
            let r = self.session(old.as_ref()).and_then(|s| {
                let r = question(&s.at, query, self.login, &s.token, wait, self.cancel);
                old = Some(s);
                r
            });
            let f = match r {
                Ok(j) => return Ok(j),
                Err(_) if self.cancel.is_cancelled() => return Err(Problem::cancelled()),
                Err(f) => f,
            };
            match f {
                Fail::Cancelled => return Err(Problem::cancelled()),
                Fail::Refused(401 | 403) if keys == 0 && old.is_some() => keys += 1,
                // So many small questions: one that is lost is asked again.
                Fail::HungUp | Fail::Silent | Fail::Refused(429 | 500..) if tries < 2 => {
                    tries += 1;
                    self.cancel.sleep(Duration::from_millis(400 * tries));
                    old = None;
                }
                f if moves < 2 && (self.find)(&now) => {
                    let _ = f;
                    moves += 1;
                    old = None;
                }
                f => return Err(why(f, &now)),
            }
        }
    }

    /// Every page of a list, in order, and whether all of them came.
    fn pages(&self, query: &str, tell: &(dyn Fn(usize) + Sync)) -> Result<(Vec<Json>, bool), Problem> {
        let first = self.ask(&format!("{query}&p=1"), 60)?;
        let l = items(&first);
        let (all, each) = (first.int("total_items", 0).max(0) as u32, first.int("max_page_items", 0).max(l.len() as i32).max(1) as u32);
        tell(l.len());
        if l.is_empty() || all <= l.len() as u32 {
            return Ok((l, true));
        }
        let pages = all.div_ceil(each).min(MOST_PAGES);
        let (next, lost) = (AtomicU32::new(2), AtomicU32::new(0));
        let out = Mutex::new(vec![vec![]; pages as usize]);
        held(&out)[0] = l;
        std::thread::scope(|s| {
            for _ in 0..AT_ONCE.min(pages as usize) {
                s.spawn(|| {
                    loop {
                        let p = next.fetch_add(1, Ordering::Relaxed);
                        // When one after the other is lost there is nobody there any more.
                        if p > pages || self.cancel.is_cancelled() || lost.load(Ordering::Relaxed) > 5 {
                            return;
                        }
                        match self.ask(&format!("{query}&p={p}"), 60) {
                            Ok(j) => {
                                let l = items(&j);
                                tell(l.len());
                                held(&out)[p as usize - 1] = l;
                            }
                            Err(_) => drop(lost.fetch_add(1, Ordering::Relaxed)),
                        }
                    }
                });
            }
        });
        if self.cancel.is_cancelled() {
            return Err(Problem::cancelled());
        }
        let out = out.into_inner().unwrap_or_else(|e| e.into_inner());
        // A list that changes while it is read gives the same title twice.
        let mut had = HashSet::new();
        let l = out.into_iter().flatten().filter(|j| had.insert(j.text("id"))).collect();
        Ok((l, lost.into_inner() == 0))
    }

    pub fn load(&self, service: u16, kind: Kind, on: &(dyn Fn(Progress) + Send + Sync)) -> Result<List, Problem> {
        let n = AtomicUsize::new(0);
        let tell = |k: usize| on(Progress::Count((n.fetch_add(k, Ordering::Relaxed) + k) as u32));
        let mut w = Writer::new(service);
        let (of, cats) = match kind {
            Kind::Live => ("itv", "get_genres"),
            Kind::Movie => ("vod", "get_categories"),
            Kind::Series => ("series", "get_categories"),
        };
        let mut groups = vec![];
        match self.ask(&format!("type={of}&action={cats}"), 30) {
            Ok(j) => {
                for c in items(&j) {
                    let (id, name) = (c.text("id"), c.text("title"));
                    if !matches!(id.as_str(), "" | "*") && !name.is_empty() {
                        w.category(kind, &id, &name);
                        // Shows that a portal keeps among its films.
                        if kind == Kind::Movie {
                            w.category(Kind::Series, &id, &name);
                        }
                        groups.push(id);
                    }
                }
            }
            Err(p) if p.kind == ProblemKind::Cancelled => return Err(p),
            // Older portals know nothing of shows: they are among the films.
            Err(_) if kind == Kind::Series => return Ok(w.finish(true)),
            Err(_) => {}
        }
        if kind == Kind::Live {
            let (l, whole) = match self.ask("type=itv&action=get_all_channels", 120).map(|j| items(&j)) {
                Ok(l) if !l.is_empty() => {
                    tell(l.len());
                    (l, true)
                }
                Err(p) if p.kind == ProblemKind::Cancelled => return Err(p),
                _ => self.pages("type=itv&action=get_ordered_list&genre=*&force_ch_link_check=&fav=0&sortby=number&hd=0", &tell)?,
            };
            *held(&self.portal.channels) = Some(Arc::new(known(&l)));
            l.iter().for_each(|c| channel(&mut w, c));
            return Ok(w.finish(whole));
        }
        let all = |c: &str| format!("type={of}&action=get_ordered_list&movie_id=0&season_id=0&episode_id=0&category={}&fav=0&sortby=added&hd=0&not_ended=0", enc(c));
        let (mut l, mut whole) = match self.pages(&all("*"), &tell) {
            Ok(x) => x,
            Err(p) if p.kind == ProblemKind::Cancelled || kind == Kind::Movie && groups.is_empty() => return Err(p),
            Err(_) => (vec![], true),
        };
        if l.is_empty() {
            // Some give nothing for all at once.
            let mut had = HashSet::new();
            for g in &groups {
                match self.pages(&all(g), &tell) {
                    Ok((x, w)) => {
                        whole &= w;
                        l.extend(x.into_iter().filter(|j| had.insert(j.text("id"))));
                    }
                    Err(p) if p.kind == ProblemKind::Cancelled => return Err(p),
                    Err(_) => whole = false,
                }
            }
        }
        l.iter().for_each(|t| title(&mut w, kind, t));
        Ok(w.finish(whole))
    }

    fn known(&self) -> Arc<HashMap<String, Known>> {
        if let Some(k) = held(&self.portal.channels).clone() {
            return k;
        }
        let k = Arc::new(self.ask("type=itv&action=get_all_channels", 120).map(|j| known(&items(&j))).unwrap_or_default());
        if !k.is_empty() {
            *held(&self.portal.channels) = Some(k.clone());
        }
        k
    }

    /// What is on from now on, of all channels at once.
    pub fn guide(&self, channels: &HashSet<String>, from: i64, to: i64) -> Result<Vec<Programme>, Problem> {
        let hours = ((to - now_ms()) / HOUR).clamp(1, 168);
        let j = self.ask(&format!("type=itv&action=get_epg_info&period={hours}"), 120)?;
        let known = self.known();
        let Some(Json::Object(all)) = j.get("data") else { return Ok(vec![]) };
        let mut l = vec![];
        for (id, x) in all {
            let Some(name) = known.get(id).map(|k| k.epg.clone()).filter(|e| channels.contains(e)) else { continue };
            if let Json::List(x) = x {
                l.extend(x.iter().filter_map(|p| programme(p, &name)).filter(|p| p.stop > from && p.start < to));
            }
        }
        Ok(l)
    }

    fn day(&self, channel: &str, t: i64, page: u32) -> Result<Json, Problem> {
        let day = jiff::Timestamp::from_millisecond(t).map_or_else(|_| String::new(), |t| t.to_zoned(jiff::tz::TimeZone::system()).strftime("%Y-%m-%d").to_string());
        self.ask(&format!("type=epg&action=get_simple_data_table&ch_id={}&date={day}&p={page}", enc(channel)), 30)
    }
    /// A whole day of a channel; a programme has its own number there, which its archive asks for.
    fn whole_day(&self, channel: &str, t: i64) -> Result<Vec<Json>, Problem> {
        let j = self.day(channel, t, 1)?;
        let mut l = items(&j);
        let each = j.int("max_page_items", 10).max(1);
        for p in 2..=(j.int("total_items", 0).max(0) as u32).div_ceil(each as u32).min(20) {
            l.extend(items(&self.day(channel, t, p)?));
        }
        Ok(l)
    }

    /// What a channel showed on the days that it keeps, and what comes next.
    pub fn channel_guide(&self, t: &Title) -> Result<Vec<Programme>, Problem> {
        let name = format!("#{}", t.id);
        let back = t.archive_days.min(7) as i64;
        let now = now_ms();
        let mut l: Vec<Programme> = vec![];
        if back > 0 {
            let days: Vec<i64> = (-back..=1).map(|d| now + d * 24 * HOUR).collect();
            let (next, out) = (AtomicUsize::new(0), Mutex::new(vec![]));
            std::thread::scope(|s| {
                for _ in 0..AT_ONCE.min(days.len()) {
                    s.spawn(|| {
                        while let Some(d) = days.get(next.fetch_add(1, Ordering::Relaxed)) {
                            if let Ok(x) = self.whole_day(&t.id, *d) {
                                held(&out).extend(x.iter().filter_map(|p| programme(p, &name)));
                            }
                        }
                    });
                }
            });
            l = out.into_inner().unwrap_or_else(|e| e.into_inner());
        }
        if l.is_empty() {
            l = items(&self.ask(&format!("type=itv&action=get_short_epg&ch_id={}&size=12", enc(&t.id)), 20)?).iter().filter_map(|p| programme(p, &name)).collect();
        }
        l.sort_by_key(|p| p.start);
        l.dedup_by_key(|p| p.start);
        Ok(l)
    }

    pub fn episodes(&self, show: &Title) -> Result<Vec<Episode>, Problem> {
        let mut out = vec![];
        // A show among the films: its title plays every episode, by its number.
        if let Some((cmd, list)) = show.url.as_deref().and_then(|u| u.split_once('\n')) {
            out.extend(list.split(',').filter_map(|n| n.parse().ok()).map(|n| episode(show, 1, n, cmd, None)));
            return Ok(out);
        }
        let (l, _) = self.pages(&format!("type=series&action=get_ordered_list&movie_id={}&season_id=0&episode_id=0&category=*&fav=0&sortby=added&hd=0&not_ended=0", enc(&show.id)), &|_| {})?;
        let many = l.len() as i32;
        for (i, s) in l.iter().enumerate() {
            let (id, name) = (s.text("id"), s.text("name"));
            let n = first_number(&name).or(id.split_once(':').and_then(|x| first_number(x.1))).unwrap_or(many - i as i32);
            out.extend(numbers(s).into_iter().map(|e| episode(show, n, e, &s.text("cmd"), Some(s))));
        }
        out.sort_by_key(|e| (e.season, e.number));
        out.dedup_by(|a, b| a.id == b.id);
        Ok(out)
    }

    /// Asks the portal for a link: it is good for this one time.
    fn link(&self, of: &str, cmd: &str, series: &str) -> Result<String, Problem> {
        let j = self.ask(&format!("type={of}&action=create_link&cmd={}&series={series}&forced_storage=0&disable_ad=0&download=0", enc(cmd)), 20)?;
        let said = j.text("error");
        let u = bare(&j.text("cmd")).to_string();
        if u.contains("://") {
            return Ok(u);
        }
        Err(match said.as_str() {
            "limit" => Problem::server("Your provider says that too many devices play right now.", "Too many"),
            "access_denied" => Problem::server("Your subscription does not include this.", "Not included"),
            _ => Problem::server("The portal gave no link for it. Try again in a while.", "No link"),
        })
    }

    pub fn play(&self, t: &Title) -> Result<String, Problem> {
        let cmd = t.url.as_deref().unwrap_or("");
        match t.kind {
            _ if cmd.starts_with("http") => Ok(cmd.into()),
            Kind::Live => self.link("itv", cmd, ""),
            _ => self.link("vod", cmd.split('\n').next().unwrap_or(""), ""),
        }
    }
    pub fn play_episode(&self, e: &Episode) -> Result<String, Problem> {
        self.link("vod", &e.extension, &e.number.to_string())
    }
    /// From its archive; `other` is the way of servers that keep a channel without the portal knowing of it.
    pub fn play_past(&self, t: &Title, start: i64, stop: i64, other: bool) -> Result<String, Problem> {
        if other {
            let u = self.play(t)?;
            return Ok(format!("{u}{}utc={}&lutc={}", if u.contains('?') { "&" } else { "?" }, start / 1000, now_ms() / 1000));
        }
        let middle = (start + stop) / 2;
        let id = self.whole_day(&t.id, start)?.iter().find(|p| programme(p, "").is_some_and(|x| x.start <= middle && x.stop > middle)).map(|p| p.text("id"));
        let id = id.filter(|i| !i.is_empty()).ok_or_else(|| Problem::server("The portal does not keep this programme.", "Not kept"))?;
        self.link("tv_archive", &format!("auto /media/{id}.mpg"), "")
    }
}

pub(crate) fn movie(t: &Title) -> MovieDetails {
    MovieDetails { plot: t.plot.clone().unwrap_or_default(), cast: t.people.clone().unwrap_or_default(), ..Default::default() }
}

fn known(l: &[Json]) -> HashMap<String, Known> {
    l.iter().map(|c| (c.text("id"), Known { epg: epg(c) })).collect()
}
/// The name of a channel in guides from elsewhere, or a name of its own.
fn epg(c: &Json) -> String {
    let x = crate::java::lower(trim(&c.text("xmltv_id")));
    if x.is_empty() { format!("#{}", c.text("id")) } else { x }
}

fn channel(w: &mut Writer, c: &Json) {
    let (id, name, cmd) = (c.text("id"), c.text("name"), c.text("cmd"));
    // Without the two signs the address in the list is the one that plays.
    let asks = ["use_http_tmp_link", "use_load_balancing"].iter().any(|k| c.text(k) == "1");
    let url = if !asks && ready(&cmd) { bare(&cmd).to_string() } else { cmd };
    let days = number(Some(&c.text("tv_archive_duration"))) as i32;
    let keeps = [c.text("enable_tv_archive"), c.text("tv_archive"), c.text("archive")].iter().any(|x| x == "1");
    w.titled(
        Kind::Live,
        &id,
        &name,
        "",
        Facts {
            cat: Some(&c.text("tv_genre_id")),
            icon: Some(&c.text("logo")).filter(|l| l.starts_with("http")).map(|l| l.as_str()),
            // Portals count in hours.
            archive: if keeps { (days + 23).div_euclid(24).max(1) } else { 0 },
            adult: c.text("censored") == "1",
            num: number(Some(&c.text("number"))) as i32,
            epg: Some(&epg(c)),
            url: Some(&url),
            ..Facts::default()
        },
    );
}

fn title(w: &mut Writer, kind: Kind, t: &Json) {
    let l = numbers(t);
    let among = kind == Kind::Movie && !l.is_empty();
    let cmd = t.text("cmd");
    let url = if among {
        format!("{cmd}\n{}", l.iter().map(i32::to_string).collect::<Vec<_>>().join(","))
    } else if kind == Kind::Movie {
        cmd
    } else {
        String::new()
    };
    let about = about(Some(&t.text("description")), Some(&t.text("actors")), Some(&t.text("director")));
    let rating = [t.text("rating_imdb"), t.text("rating_kinopoisk")].iter().map(|r| decimal(Some(r))).find(|r| *r > 0.0).unwrap_or(0.0);
    let genre = ["genres_str", "category"].iter().map(|k| t.text(k)).find(|g| !g.is_empty()).unwrap_or_default();
    let added = t
        .text("added")
        .get(..19)
        .and_then(|d| d.replace(' ', "T").parse::<jiff::civil::DateTime>().ok())
        .and_then(|d| d.to_zoned(jiff::tz::TimeZone::UTC).ok())
        .map_or(0, |z| z.timestamp().as_second());
    let picture = t.text("screenshot_uri");
    let facts = Facts {
        cat: Some(&t.text("category_id")),
        icon: Some(&picture).filter(|l| l.starts_with("http")).map(|l| l.as_str()),
        rating,
        added: added.max(0),
        adult: t.text("censored") == "1",
        archive: i32::try_from(number(Some(&t.text("tmdb_id")))).unwrap_or(0),
        genre: Some(&genre),
        url: Some(&url),
        about: &about,
        ..Facts::default()
    };
    w.titled(if among { Kind::Series } else { kind }, &t.text("id"), &t.text("name"), clip(&t.text("year"), 4), facts);
}

fn episode(show: &Title, season: i32, n: i32, cmd: &str, of: Option<&Json>) -> Episode {
    Episode {
        id: format!("{}-{season}-{n}", show.id),
        season,
        number: n,
        extension: cmd.into(),
        picture: of.map(|s| s.text("screenshot_uri")).filter(|p| p.starts_with("http")).unwrap_or_default(),
        ..Episode::default()
    }
}

fn programme(p: &Json, channel: &str) -> Option<Programme> {
    let (start, stop) = (number(Some(&p.text("start_timestamp"))) * 1000, number(Some(&p.text("stop_timestamp"))) * 1000);
    let title = p.text("name");
    (start > 0 && stop > start && !title.is_empty()).then(|| Programme { channel: channel.into(), start, stop, title, text: Some(clip(&p.text("descr"), 400).to_string()).filter(|t| !t.is_empty()) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mac_addresses() {
        for s in ["00:1a:79:12:34:ab", " 00-1A-79-12-34-AB ", "001a791234ab"] {
            assert_eq!(mac_address(s).as_deref(), Some("00:1A:79:12:34:AB"), "{s}");
        }
        for s in ["", "ann", "123456789012", "00:1a:79:12:34", "00:1a:79:12:34:zz", "0:01a:79:12:34:ab:", "deadbeef:cafe"] {
            assert_eq!(mac_address(s), None, "{s}");
        }
        // Some Xtream services give a MAC address as the username.
        let of = |password: &str| Login::from_typed("http://a.example/c/", "00-1a-79-12-34-ab", password);
        assert_eq!([of("").is_portal(), of("ann:lamp").is_portal(), of("lamp").is_portal()], [true, true, false]);
        assert_eq!((of("").user.as_str(), of("lamp").user.as_str(), of("").addresses[0].as_str()), ("00:1A:79:12:34:AB", "00-1a-79-12-34-ab", "http://a.example"));
    }
    #[test]
    fn links_and_ends() {
        assert_eq!(bare("ffmpeg http://a.example/live/7.ts?x=1"), "http://a.example/live/7.ts?x=1");
        assert_eq!(bare("ffrt3 http://a.example/7 position:5"), "http://a.example/7");
        assert!(ready("ffmpeg http://a.example/7") && !ready("ffmpeg http://localhost/ch/7_") && !ready("/media/7.mpg"));
        assert_eq!([ends(""), ends("0000-00-00 00:00:00"), ends("+44 20"), ends("Unlimited")], [0; 4]);
        assert!(ends("2031-03-04 00:00:00") > 0 && ends("2031-03-04") == ends("March 4, 2031, 12:00 am"));
    }
}
