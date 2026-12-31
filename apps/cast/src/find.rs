//! Asks everybody in the home network which screens there are: SSDP for DLNA, mDNS for Chromecast and AirPlay.
//!
//! An iPhone lets an app do this only with a permission from Apple (`com.apple.developer.networking.multicast`). Without it the app lets Home look, or finds the two of mDNS with Apple's own `NWBrowser` and makes a [`Screen`] with [`Screen::read`].

use crate::dns::{self, Said};
use crate::screen::{Screen, Way, at_home};
use crate::{airplay, chromecast, dlna};
use std::collections::{HashMap, HashSet};
use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// Where to ask.
#[derive(Clone, Debug)]
pub struct Around {
    pub ssdp: SocketAddr,
    pub mdns: SocketAddr,
    /// The own addresses to ask from. The first one that is there when it is 0.0.0.0; a computer with several networks gives all of them.
    pub from: Vec<Ipv4Addr>,
}
impl Default for Around {
    fn default() -> Around {
        Around { ssdp: ([239, 255, 255, 250], 1900).into(), mdns: ([224, 0, 0, 251], 5353).into(), from: vec![Ipv4Addr::UNSPECIFIED] }
    }
}

pub(crate) const RENDERER: &str = "urn:schemas-upnp-org:device:MediaRenderer:1";
/// More screens than a home has.
const MOST: usize = 64;

#[derive(Default)]
struct Heard {
    /// By the name of what is offered: port, computer, words.
    srv: HashMap<String, (u16, String)>,
    txt: HashMap<String, Vec<(String, String)>>,
    a: HashMap<String, Ipv4Addr>,
    from: HashMap<String, IpAddr>,
}

/// Asks for so long, and says each screen as soon as it is found. `stop` ends it.
pub fn find(around: &Around, long: Duration, stop: &AtomicBool, mut each: impl FnMut(&Screen)) -> io::Result<Vec<Screen>> {
    let mut all: Vec<Screen> = vec![];
    let mut out: Vec<UdpSocket> = vec![];
    let mut why = None;
    for ip in &around.from {
        match UdpSocket::bind((*ip, 0)).and_then(|u| u.set_read_timeout(Some(Duration::from_millis(40))).map(|_| u)) {
            Ok(u) => out.push(u),
            Err(e) => why = Some(e),
        }
    }
    if out.is_empty() {
        return Err(why.unwrap_or_else(|| io::ErrorKind::AddrNotAvailable.into()));
    }
    let (began, mut asked) = (Instant::now(), 0);
    let mut heard = Heard::default();
    let (mut pages, mut reading) = (HashSet::new(), 0);
    let (tx, rx) = mpsc::channel::<Option<Screen>>();
    let mut add = |all: &mut Vec<Screen>, s: Screen| {
        if all.len() < MOST && !all.iter().any(|x| x.id == s.id && x.way == s.way) {
            each(&s);
            all.push(s);
        }
    };
    while !stop.load(SeqCst) && (began.elapsed() < long || reading > 0 && began.elapsed() < long + Duration::from_secs(3)) {
        // Packets get lost, so three times.
        if asked < 3 && began.elapsed() >= Duration::from_millis([0, 500, 1500][asked]) {
            asked += 1;
            let q = format!("M-SEARCH * HTTP/1.1\r\nHOST: {}\r\nMAN: \"ssdp:discover\"\r\nMX: 1\r\nST: {RENDERER}\r\nUSER-AGENT: LectusPlay/1.0 UPnP/1.1\r\n\r\n", around.ssdp);
            let mut l = vec![(chromecast::SERVICE, dns::PTR), (airplay::SERVICE, dns::PTR)];
            // Whoever told only its name is asked for the rest.
            for n in heard.from.keys().filter(|n| !heard.srv.contains_key(*n) || !heard.txt.contains_key(*n)).take(10) {
                l.extend([(n.as_str(), dns::SRV), (n.as_str(), dns::TXT)]);
            }
            let m = dns::question(&l);
            for u in &out {
                if let Err(e) = u.send_to(q.as_bytes(), around.ssdp).and(u.send_to(&m, around.mdns)) {
                    why = Some(e);
                }
            }
        }
        for u in &out {
            let mut b = [0; 9000];
            let Ok((n, from)) = u.recv_from(&mut b) else { continue };
            if !at_home(from.ip()) {
                continue;
            }
            if b[..n].starts_with(b"HTTP/1.1 200") {
                let t = String::from_utf8_lossy(&b[..n]);
                let page = t.lines().filter_map(|l| l.split_once(':')).find(|l| l.0.trim().eq_ignore_ascii_case("location")).map(|l| l.1.trim().to_string());
                // Only the one that answers may be asked for its description.
                if let Some((at, path)) = page.and_then(|p| place(&p)).filter(|p| p.0.ip() == from.ip())
                    && pages.len() < MOST
                    && pages.insert((at, path.clone()))
                {
                    let tx = tx.clone();
                    reading += 1;
                    std::thread::spawn(move || drop(tx.send(dlna::look(at, &path))));
                }
            } else if let Some(l) = dns::answers(&b[..n]) {
                heard.put(l, from.ip());
                heard.screens().into_iter().for_each(|s| add(&mut all, s));
            }
        }
        while let Ok(s) = rx.try_recv() {
            reading -= 1;
            s.into_iter().for_each(|s| add(&mut all, s));
        }
    }
    match why {
        Some(e) if all.is_empty() => Err(e),
        _ => Ok(all),
    }
}

/// "http://192.168.1.7:8080/d.xml" as its place and its path. Names are not looked up: a screen knows its own address.
pub(crate) fn place(url: &str) -> Option<(SocketAddr, String)> {
    let r = url.get(..7).filter(|h| h.eq_ignore_ascii_case("http://")).map(|_| &url[7..])?;
    let i = r.find('/').unwrap_or(r.len());
    let (host, path) = r.split_at(i);
    let at = host.parse().or_else(|_| host.trim_matches(['[', ']']).parse().map(|ip: IpAddr| SocketAddr::new(ip, 80))).ok()?;
    Some((at, if path.is_empty() { "/".into() } else { path.into() }))
}

impl Heard {
    fn put(&mut self, l: Vec<(String, Said)>, from: IpAddr) {
        if self.srv.len() + self.txt.len() + self.a.len() + self.from.len() > 1000 {
            return;
        }
        for (name, s) in l {
            let ours = |n: &str| [chromecast::SERVICE, airplay::SERVICE].iter().any(|s| n.to_ascii_lowercase().ends_with(&format!(".{s}")));
            match s {
                Said::Ptr(n) if ours(&n) => drop(self.from.insert(n, from)),
                Said::Srv(port, host) if ours(&name) => {
                    self.from.insert(name.clone(), from);
                    self.srv.insert(name, (port, host.to_ascii_lowercase()));
                }
                Said::Txt(t) if ours(&name) => drop(self.txt.insert(name, t)),
                Said::A(a) if at_home(a.into()) => drop(self.a.insert(name.to_ascii_lowercase(), a)),
                _ => {}
            }
        }
    }
    fn screens(&self) -> Vec<Screen> {
        let mut l = vec![];
        for (name, (port, host)) in &self.srv {
            let (Some(t), Some(from)) = (self.txt.get(name), self.from.get(name)) else { continue };
            // A computer in the home is never this one, unless this one said so.
            let ip = self.a.get(host).map(|a| IpAddr::V4(*a)).filter(|a| !a.is_loopback() || from.is_loopback()).unwrap_or(*from);
            let of = |k: &str| t.iter().find(|x| x.0 == k).map_or(String::new(), |x| x.1.clone());
            let cast = name.to_ascii_lowercase().ends_with(chromecast::SERVICE);
            let called = name[..name.len() - if cast { chromecast::SERVICE } else { airplay::SERVICE }.len() - 1].replace('\\', "");
            let at = SocketAddr::new(ip, *port);
            l.push(if cast { chromecast::screen(at, &called, &of) } else { airplay::screen(at, &called, &of) });
        }
        l
    }
}

/// One line for each screen, though many can be reached in several ways: the best way stays. Those that only Apple's player can use go when there is another way.
pub fn one_each(l: &[Screen]) -> Vec<Screen> {
    let rank = |s: &Screen| match s.way {
        _ if s.apple => 3,
        Way::Chromecast => 0,
        Way::Airplay => 1,
        Way::Dlna => 2,
    };
    let better = |a: &Screen, b: &Screen| a.at.ip() == b.at.ip() && a.way != b.way && (rank(a), !a.sound_only) < (rank(b), !b.sound_only) && (!a.sound_only || b.sound_only);
    let mut o: Vec<Screen> = l.iter().filter(|b| !l.iter().any(|a| better(a, b))).cloned().collect();
    o.sort_by(|a, b| (a.sound_only, a.name.to_lowercase(), &a.id).cmp(&(b.sound_only, b.name.to_lowercase(), &b.id)));
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places() {
        let p = |u: &str| place(u).map(|p| format!("{} {}", p.0, p.1));
        assert_eq!(p("http://192.168.1.7:8080/d.xml?x=1").as_deref(), Some("192.168.1.7:8080 /d.xml?x=1"));
        assert_eq!((p("HTTP://192.168.1.7").as_deref(), p("http://[fe80::1]/x").as_deref()), (Some("192.168.1.7:80 /"), Some("[fe80::1]:80 /x")));
        assert!(["", "http://", "https://192.168.1.7/", "http://tv.example/x", "http://é"].iter().all(|u| p(u).is_none()));
    }

    #[test]
    fn one_line_for_each() {
        let s = |id: &str, way, ip: u8, apple, sound_only| Screen {
            id: id.into(),
            way,
            name: id.into(),
            maker: "".into(),
            model: "".into(),
            at: ([192, 168, 1, ip], 80).into(),
            page: "".into(),
            sound_only,
            apple,
        };
        let l = [
            s("tv dlna", Way::Dlna, 1, false, false),
            s("tv apple", Way::Airplay, 1, true, false),
            s("stick", Way::Chromecast, 2, false, false),
            s("stick dlna", Way::Dlna, 2, false, false),
            s("apple tv", Way::Airplay, 3, true, false),
            s("bath", Way::Chromecast, 4, false, true),
            s("a group", Way::Chromecast, 4, false, true),
        ];
        assert_eq!(one_each(&l).iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), ["apple tv", "stick", "tv dlna", "a group", "bath"]);
    }
}
