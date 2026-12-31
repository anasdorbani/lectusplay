//! A TV service of the home: its channels, its guide, how many screens it has, and where a channel plays. The login is only in memory, and only in here.

use crate::guide::{self, Found, Want};
use crate::same;
use crate::types::{Airing, Service};
use flate2::Compression;
use flate2::bufread::MultiGzDecoder;
use flate2::write::GzEncoder;
use lectusplay_core::{
    Account, Cancel, Catalog, CatalogOptions, ChannelRules, Client, Filter, Guard, Json, Kind, List, Login, Passed, Problem, Title, channels_of, is_near, load_playlist, pass, place_of,
    playlist_catch_up_url,
};
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{self, BufReader, Read, Write};
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime};

const AGENT: &str = "LectusPlay";
const HOUR: Duration = Duration::from_secs(3600);
/// More than any guide.
const LARGEST: u64 = 600 << 20;

pub fn held<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

#[derive(Clone)]
pub struct Channel {
    pub title: Title,
    /// The number of its category, as limits name it; of a playlist the name.
    pub group: String,
}

/// What a service said the last time.
#[derive(Default)]
struct Lists {
    channels: HashMap<String, Channel>,
    /// The name in the guide, in small letters, to the channels that have it.
    epgs: HashMap<String, Vec<(String, String)>>,
    list: Option<Arc<List>>,
    at: Option<Instant>,
    screens: u32,
    /// The records of the home about its channels, and what comes of them: how many milliseconds each guide is moved, and which were chosen by hand.
    said: Vec<(String, String)>,
    moved: HashMap<String, i64>,
    chosen: HashSet<String>,
    /// What it told of single channels a moment ago, for services without a guide and for programmes that move at the last moment.
    near: HashMap<String, Vec<Airing>>,
}

impl Lists {
    /// Channels by their numbers and guides, from the list of the service and from what the home says.
    fn arrange(&mut self, sid: &str) {
        let Some(list) = &self.list else { return };
        let c = Catalog::new(vec![list.clone()], &CatalogOptions { merge: false, adult: true, ..CatalogOptions::default() });
        let (titles, _) = c.list_titles(&Filter::default(), 0, usize::MAX);
        let (all, groups) = channels_of(sid, list);
        let s = ChannelRules::new("", self.said.iter().map(|r| (r.0.as_str(), r.1.as_str()))).see(&all, &groups);
        let of = |i: &u32| all[*i as usize].id;
        let names: HashMap<&str, &String> = s.names.iter().map(|(i, n)| (of(i), n)).collect();
        let guides: HashMap<&str, &String> = s.guides.iter().map(|(i, g)| (of(i), g)).collect();
        self.moved = s.shifts.iter().map(|(i, n)| (of(i).to_string(), *n as i64 * 60_000)).collect();
        (self.channels, self.epgs, self.chosen) = Default::default();
        for mut t in titles {
            if let Some(n) = names.get(t.id.as_str()) {
                t.name = n.to_string();
            }
            if let Some(g) = guides.get(t.id.as_str())
                && t.epg.as_ref().map_or("", |e| e) != g.as_str()
            {
                self.chosen.insert(t.id.clone());
                t.epg = Some(g.to_string()).filter(|g| !g.is_empty());
            }
            if let Some(e) = &t.epg {
                self.epgs.entry(e.clone()).or_default().push((t.id.clone(), t.name.clone()));
            }
            let group = t.category.and_then(|n| c.categories().get(n as usize)).map(|c| c.id.clone()).unwrap_or_default();
            self.channels.insert(t.id.clone(), Channel { title: t, group });
        }
    }
}

enum Way {
    Login(Client, Vec<String>),
    Playlist(String),
}

pub struct Source {
    pub sid: String,
    record: String,
    way: Way,
    /// A guide from elsewhere, or "".
    guide: String,
    /// Where the service itself is: only this may be at home.
    places: Vec<(String, u16)>,
    file: PathBuf,
    lists: Mutex<Lists>,
    busy: Mutex<()>,
}

/// Where a channel plays. Never shown or written down: the login is in it.
pub struct Address {
    pub url: String,
    pub agent: String,
    pub headers: Vec<(String, String)>,
}

fn enc(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._*".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

fn outside(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(a) => !(is_near(&a.to_string()) || a.is_loopback() || a.is_unspecified() || a.is_multicast() || a.is_broadcast() || a.octets()[0] == 0 || a.octets()[0] >= 240),
        IpAddr::V6(a) => !(a.is_loopback() || a.is_unspecified() || a.is_multicast() || matches!(a.segments()[0] & 0xffc0, 0xfe80 | 0xfec0) || a.segments()[0] & 0xfe00 == 0xfc00),
    }
}

impl Source {
    pub fn new(s: &Service, dir: &Path) -> Option<Source> {
        let r = Json::read(&s.record)?;
        let of = |k: &str| r.str(k).to_string();
        let addresses: Vec<String> = r.list("addresses").iter().filter_map(|a| if let Json::Text(t) = a { Some(t.clone()) } else { None }).collect();
        let mut places: Vec<(String, u16)> = addresses.iter().chain([&of("url"), &of("guide")]).filter_map(|a| place_of(a)).collect();
        places.dedup();
        let way = match r.str("type") {
            "xtream" if !addresses.is_empty() => Way::Login(Client::new(1, Login { addresses: addresses.clone(), user: of("user"), password: of("pass") }, AGENT), addresses),
            "m3u" if of("url").starts_with("http") => Way::Playlist(of("url")),
            _ => return None,
        };
        let safe: String = s.sid.chars().filter(char::is_ascii_alphanumeric).take(32).collect();
        Some(Source {
            sid: s.sid.clone(),
            record: s.record.clone(),
            way,
            guide: Some(of("guide")).filter(|g| g.starts_with("http")).unwrap_or_default(),
            places,
            file: dir.join(format!("guide-{safe}.gz")),
            lists: Mutex::default(),
            busy: Mutex::default(),
        })
    }
    pub fn is(&self, s: &Service) -> bool {
        self.sid == s.sid && self.record == s.record
    }

    /// Outside, and at home only the service itself. On this computer every port is another program.
    pub fn guard(&self) -> Guard {
        let places = self.places.clone();
        Arc::new(move |host, at| {
            let ip = at.ip().to_canonical();
            outside(ip) || places.iter().any(|(h, port)| h == host && (*port == at.port() || !ip.is_loopback() && !ip.is_unspecified()))
        })
    }
    pub fn open(&self, a: &Address, range: &str, cancel: &Cancel) -> Result<Passed, Problem> {
        pass(&a.url, &a.agent, &a.headers, range, &self.guard(), cancel)
    }

    /// Fetches its channels when they are older than `than`. Two that want them at once get the same.
    pub fn load(&self, than: Duration, cancel: &Cancel) -> Result<(), Problem> {
        let _one = held(&self.busy);
        if held(&self.lists).at.is_some_and(|t| t.elapsed() < than) {
            return Ok(());
        }
        let (list, screens) = match &self.way {
            Way::Login(c, _) => {
                let a: Account = c.sign_in(cancel)?;
                (c.load(Kind::Live, cancel, &|_| {})?, a.screens.max(0) as u32)
            }
            Way::Playlist(url) => (load_playlist(1, url, AGENT, cancel, &|_| {})?, self.screens_of(url, cancel)),
        };
        let mut l = held(&self.lists);
        (l.screens, l.at, l.list) = (screens, Some(Instant::now()), Some(Arc::new(list)));
        l.arrange(&self.sid);
        Ok(())
    }

    /// What the home says of channels. True when that is something else than before.
    pub fn say(&self, records: &[(String, String)]) -> bool {
        let mine = |k: &str| k.strip_prefix("chan|").and_then(|k| k.strip_prefix(self.sid.as_str())).is_some_and(|k| k.is_empty() || k.starts_with('|'));
        let mut new: Vec<(String, String)> = records.iter().filter(|r| mine(&r.0)).cloned().collect();
        new.sort_unstable();
        let mut l = held(&self.lists);
        if l.said == new {
            return false;
        }
        l.said = new;
        l.arrange(&self.sid);
        true
    }

    /// A link with a login in it can be asked like a login, and a box with tuners says how many it has.
    fn screens_of(&self, url: &str, cancel: &Cancel) -> u32 {
        let l = Login::from_typed(url, "", "");
        if url.contains("get.php?") && !l.user.is_empty() && !l.password.is_empty() {
            return Client::new(1, l, AGENT).sign_in(cancel).map_or(0, |a| a.screens.max(0) as u32);
        }
        if url.contains("/lineup.m3u")
            && let Some((host, port)) = place_of(url).filter(|p| crate::tuner::at_home(&p.0))
        {
            return crate::tuner::look(&format!("{host}:{port}"), cancel).map_or(0, |t| t.screens);
        }
        0
    }

    pub fn known(&self) -> bool {
        self.list_age().is_some()
    }
    pub fn list_age(&self) -> Option<Duration> {
        held(&self.lists).at.map(|t| t.elapsed())
    }
    /// 0 when it does not say it.
    pub fn screens(&self) -> u32 {
        held(&self.lists).screens
    }
    pub fn channel(&self, xid: &str) -> Option<Channel> {
        held(&self.lists).channels.get(xid).cloned()
    }

    // ---- the guide

    fn guide_url(&self) -> Option<String> {
        if !self.guide.is_empty() {
            return Some(self.guide.clone());
        }
        match &self.way {
            Way::Login(c, _) => Json::read(&self.record).map(|r| format!("{}/xmltv.php?username={}&password={}", c.address(), enc(r.str("user")), enc(r.str("pass")))),
            Way::Playlist(_) => held(&self.lists).list.as_ref().map(|l| l.guide_url().to_string()).filter(|g| g.starts_with("http")),
        }
    }
    /// How old the guide on the disk is.
    pub fn guide_age(&self) -> Option<Duration> {
        let t = fs::metadata(&self.file).and_then(|m| m.modified()).ok()?;
        Some(SystemTime::now().duration_since(t).unwrap_or_default())
    }
    /// Fetches the guide to the disk, packed. A part of one takes the place of none, but not of a whole one that is not old.
    pub fn fetch_guide(&self, cancel: &Cancel) -> Result<(), Problem> {
        let bad = || Problem::server("The guide of the service did not come.", "No guide");
        let url = self.guide_url().ok_or_else(bad)?;
        // A guide of its own may be anywhere, also at home: the admin typed it.
        let mut p = pass(&url, AGENT, &[], "", &self.guard(), cancel)?;
        if p.code != 200 {
            return Err(bad());
        }
        let new = self.file.with_extension("new");
        let mut first = [0; 2];
        let mut write = || -> io::Result<bool> {
            let mut o = fs::OpenOptions::new();
            o.write(true).create(true).truncate(true);
            #[cfg(unix)]
            std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
            let f = o.open(&new)?;
            p.read_exact(&mut first)?;
            let packed = first == [0x1f, 0x8b];
            let mut to: Box<dyn Write> = if packed { Box::new(io::BufWriter::new(f)) } else { Box::new(GzEncoder::new(f, Compression::fast())) };
            to.write_all(&first)?;
            let r = io::copy(&mut (&mut p).take(LARGEST), &mut to);
            to.flush()?;
            Ok(r.is_ok())
        };
        let r = write();
        if matches!(r, Ok(true)) || matches!(r, Ok(false)) && self.guide_age().is_none_or(|a| a > HOUR * 48) {
            fs::rename(&new, &self.file).map_err(|_| bad())?;
            return Ok(());
        }
        let _ = fs::remove_file(&new);
        Err(bad())
    }

    /// What the guide has of what is wanted, not over at `from`.
    pub fn read(&self, want: &Want, from: i64) -> Found {
        let (epgs, moved, near) = {
            let l = held(&self.lists);
            // Only of its own guide: what the service tells of a channel is not in the one that was chosen.
            let near: Vec<(String, Vec<Airing>)> = l.near.iter().filter(|(c, _)| !l.chosen.contains(*c)).map(|(c, a)| (c.clone(), a.clone())).collect();
            (l.epgs.clone(), l.moved.clone(), near)
        };
        let by = |channel: &str| moved.get(channel).copied().unwrap_or(0);
        // One that is moved later may be over in the guide, but not here.
        let first = from - moved.values().copied().max().unwrap_or(0).max(0);
        let mut f = File::open(&self.file).ok().and_then(|f| guide::read(BufReader::with_capacity(1 << 16, MultiGzDecoder::new(BufReader::new(f))), &epgs, want, first).ok()).unwrap_or_default();
        for a in &mut f.airings {
            a.sid = self.sid.clone();
            (a.start, a.stop) = (a.start + by(&a.channel), a.stop + by(&a.channel));
        }
        f.airings.retain(|a| a.stop >= from);
        f.spans.iter_mut().for_each(|(c, s)| *s = (s.0 + by(c), s.1 + by(c)));
        for (channel, mut l) in near {
            for a in &mut l {
                (a.start, a.stop) = (a.start + by(&channel), a.stop + by(&channel));
                a.name = self.channel(&channel).map(|c| c.title.name).unwrap_or_else(|| std::mem::take(&mut a.name));
            }
            if let (Some(a), Some(b)) = (l.first(), l.last()) {
                let s = f.spans.entry(channel).or_insert((a.start, b.stop));
                *s = (s.0.min(a.start), s.1.max(b.stop));
            }
            for a in l.into_iter().filter(|a| want.fits(a) && a.stop >= from) {
                // It knows less of an episode, but more of the time.
                match f.airings.iter_mut().filter(|b| b.channel == a.channel && same::series(&a, b) && same::told(&a, b) != Some(false)).min_by_key(|b| (b.start - a.start).abs()) {
                    Some(b) if (b.start - a.start).abs() < 3 * 3_600_000 => (b.start, b.stop) = (a.start, a.stop),
                    _ => f.airings.push(a),
                }
            }
        }
        f
    }

    /// Asks for the programmes of one channel. False when the service has no such question.
    pub fn look_near(&self, xid: &str, cancel: &Cancel) -> bool {
        let (Way::Login(c, _), Some(ch)) = (&self.way, self.channel(xid)) else { return false };
        // The home chose another guide, so the one of the service is wrong.
        if held(&self.lists).chosen.contains(xid) {
            return false;
        }
        let Ok(l) = c.channel_guide(&ch.title, cancel) else { return false };
        let mut l: Vec<Airing> = l.into_iter().map(|p| guide::of_core(p, &self.sid, xid, &ch.title.name)).collect();
        l.sort_by_key(|a| a.start);
        let any = !l.is_empty();
        held(&self.lists).near.insert(xid.into(), l);
        any
    }

    // ---- where it plays

    fn address(&self, url: String) -> Address {
        let h = held(&self.lists).list.as_ref().and_then(|l| l.headers_for(&url)).unwrap_or_default();
        let headers = if h.referer.is_empty() { vec![] } else { vec![("Referer".to_string(), h.referer)] };
        Address { url, agent: if h.user_agent.is_empty() { AGENT.into() } else { h.user_agent }, headers }
    }
    /// `hls`: as pieces, for when a service sends nothing the other way.
    pub fn live(&self, xid: &str, hls: bool) -> Option<Address> {
        let t = self.channel(xid)?.title;
        let url = match &self.way {
            Way::Login(c, _) => c.play_url(&t, hls),
            Way::Playlist(_) => t.url.clone()?,
        };
        Some(self.address(url))
    }
    /// A programme that was sent already. Services have two ways for it.
    pub fn past(&self, xid: &str, start: i64, stop: i64, other: bool) -> Option<Address> {
        let t = self.channel(xid)?.title;
        let url = match &self.way {
            Way::Login(c, _) => c.catch_up_url(&t, start, stop, other),
            Way::Playlist(_) => playlist_catch_up_url(&t, start, stop)?,
        };
        Some(self.address(url))
    }
    /// One address of the login did not work: takes the first that does, or just the next one when the service answers but sends nothing.
    pub fn other_address(&self, next: bool, cancel: &Cancel) {
        let Way::Login(c, all) = &self.way else { return };
        if all.len() < 2 {
            return;
        }
        if next {
            let now = c.address();
            let i = all.iter().position(|a| *a == now).map_or(0, |i| (i + 1) % all.len());
            c.use_address(&all[i]);
        } else {
            let _ = c.sign_in(cancel);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn where_home_may_ask() {
        for (a, ok) in [
            ("93.184.216.34", true),
            ("192.168.1.1", false),
            ("10.0.0.2", false),
            ("127.0.0.1", false),
            ("169.254.1.1", false),
            ("100.100.1.1", false),
            ("0.0.0.0", false),
            ("::1", false),
            ("fd00::1", false),
            ("fe80::1", false),
            ("::ffff:192.168.1.1", false),
            ("2606:4700::1", true),
        ] {
            assert_eq!(outside(a.parse().unwrap()), ok, "{a}");
        }
        let s = Service { sid: "aa".into(), record: r#"{"type":"m3u","url":"http://192.168.1.9/lineup.m3u"}"#.into() };
        let g = Source::new(&s, Path::new("/tmp")).unwrap().guard();
        assert!(g("192.168.1.9", "192.168.1.9:5004".parse().unwrap()) && !g("192.168.1.8", "192.168.1.8:80".parse().unwrap()));
        assert!(Source::new(&Service { sid: "a".into(), record: r#"{"type":"folder"}"#.into() }, Path::new("/tmp")).is_none());
        assert_eq!(enc("b&c é"), "b%26c%20%C3%A9");
    }
}
