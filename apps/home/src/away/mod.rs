//! Away from home (docs/home.md, "Away from home"): every address this Home has, which joined devices keep, the proof that it is this Home, and an address of one's own behind a reverse proxy.
//! Home makes no account, opens no port and asks no router for one.

pub mod door;
pub mod own;
#[path = "../../../core/src/proof.rs"]
pub mod proof;
mod stands;
#[cfg(test)]
mod tests;

use crate::keep::{Keep, hash, now};
use crate::records::{Json, map, number, text};
use door::{Net, Way};
use own::Tail;
use proof::{Place, Shared};
use std::collections::BTreeMap;
use std::io::Write;
use std::net::{IpAddr, Ipv4Addr};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, Weak};
use std::time::{Duration, Instant};

/// How often it looks at its networks, and how often it asks Tailscale.
const LOOKS: Duration = Duration::from_secs(10);
const ASKS: Duration = Duration::from_secs(60);
const HOUR: i64 = 3_600_000;

/// What an admin decided.
#[derive(Clone, Debug, Default, PartialEq)]
struct Own {
    address: Option<Place>,
    on: bool,
    proxies: Vec<Net>,
}
/// What is known of a device: when it last came from outside, and whether it has Tailscale, as it says itself.
#[derive(Clone, Debug, Default, PartialEq)]
struct Told {
    used: i64,
    tail: String,
    /// It keeps the addresses it is told.
    keeps: bool,
}
#[derive(Default)]
struct All {
    own: Own,
    devices: BTreeMap<String, Told>,
    port: u16,
    nets: Vec<Ipv4Addr>,
    tail: Tail,
    asked: Option<Instant>,
    /// The last one that was sent away: which proxy, why, and when.
    refused: Option<(IpAddr, &'static str, i64)>,
}
pub struct Away {
    file: PathBuf,
    all: Mutex<All>,
}

impl All {
    /// In the order in which they are worth trying: the home, Tailscale, the name of one's own.
    fn list(&self) -> Vec<(&'static str, String)> {
        if self.port == 0 {
            return vec![];
        }
        let mut l: Vec<_> = self.nets.iter().map(|a| ("home", format!("{a}:{}", self.port))).collect();
        if self.tail.stands == own::Stands::On {
            l.extend(self.tail.address.map(|a| ("tailscale", format!("{a}:{}", self.port))));
            l.extend(Some(&self.tail.name).filter(|n| !n.is_empty()).map(|n| ("tailscale", format!("{n}:{}", self.port))));
        }
        l.extend(self.named().map(|p| ("own", p.text())));
        l
    }
    fn named(&self) -> Option<&Place> {
        self.own.address.as_ref().filter(|_| self.own.on)
    }
}

fn json(l: &[(&'static str, String)]) -> Json {
    Json::List(l.iter().map(|(kind, at)| map([("kind", text(kind)), ("at", text(at))])).collect())
}
fn mark(list: &Json) -> String {
    hash(&list.text())[..8].into()
}

impl Own {
    /// None when something in it cannot be meant.
    fn read(j: &Json) -> Result<Own, &'static str> {
        let typed = j.str("address").trim();
        let address = if typed.is_empty() {
            None
        } else {
            let t = if typed.contains("://") { typed.to_string() } else { format!("https://{typed}") };
            // Without a name there is no certificate, and without one everybody on the way could read the token.
            Some(Place::read(&t).filter(|p| p.https && p.host.contains('.') && p.host.parse::<IpAddr>().is_err()).ok_or("address")?)
        };
        let mut proxies = vec![];
        for p in j.list("proxies") {
            let Json::Text(p) = p else { return Err("proxy") };
            let n = Net::read(p).ok_or("proxy")?;
            if !proxies.contains(&n) {
                proxies.push(n);
            }
        }
        if proxies.len() > 16 {
            return Err("proxy");
        }
        Ok(Own { on: j.yes("on") && address.is_some(), address, proxies })
    }
    fn json(&self) -> Json {
        let l = self.proxies.iter().map(|p| text(&p.text())).collect();
        map([("address", text(&self.address.as_ref().map(|a| a.text()).unwrap_or_default())), ("on", Json::Bool(self.on)), ("proxies", Json::List(l))])
    }
}

impl Away {
    pub fn open(data: &Path) -> Away {
        let file = data.join("away.json");
        let j = std::fs::read_to_string(&file).ok().and_then(|s| Json::read(s.trim())).unwrap_or(Json::Null);
        let devices = if let Some(Json::Map(m)) = j.get("devices") {
            m.iter().map(|(k, d)| (k.clone(), Told { used: d.int("used").unwrap_or(0), tail: d.str("tailscale").into(), keeps: d.yes("keeps") })).collect()
        } else {
            BTreeMap::new()
        };
        let own = j.get("own").and_then(|o| Own::read(o).ok()).unwrap_or_default();
        Away { file, all: Mutex::new(All { own, devices, ..All::default() }) }
    }

    fn all(&self) -> MutexGuard<'_, All> {
        self.all.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn write(&self, a: &All) -> std::io::Result<()> {
        let devices = a.devices.iter().map(|(k, d)| (k.clone(), map([("used", number(d.used)), ("tailscale", text(&d.tail)), ("keeps", Json::Bool(d.keeps))]))).collect();
        let part = self.file.with_extension("part");
        let mut o = std::fs::OpenOptions::new();
        o.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
        let mut f = o.open(&part)?;
        f.write_all(map([("own", a.own.json()), ("devices", Json::Map(devices))]).text().as_bytes())?;
        f.sync_all()?;
        std::fs::rename(part, &self.file)
    }

    /// Looks at the networks now. True when the list is another one than before.
    fn look(&self, anew: bool) -> bool {
        let (nets, tail) = own::nets();
        let ask = {
            let a = self.all();
            // An address that came or went is news at once, and otherwise it is asked now and then: it may be switched off.
            anew || a.asked.is_none_or(|t| t.elapsed() >= ASKS) || a.tail.address.is_some() != tail.is_some()
        };
        let said = if ask { Some(own::tail()) } else { None };
        let mut a = self.all();
        let before = a.list();
        a.nets = nets;
        if let Some(said) = said {
            a.asked = Some(Instant::now());
            // In a container nobody can be asked, but its address is there to see.
            a.tail = said.unwrap_or(Tail { stands: if tail.is_some() { own::Stands::On } else { own::Stands::Nothing }, address: tail, name: String::new() });
        }
        a.list() != before
    }

    /// The addresses for those who joined, and the mark of this list: another one means that something changed.
    pub fn told(&self) -> (Json, String) {
        let l = json(&self.all().list());
        let m = mark(&l);
        (l, m)
    }

    /// From where a call comes, or why nobody answers it.
    pub fn door(&self, peer: IpAddr, host: &str, told: &door::Told) -> Result<door::Seen, &'static str> {
        let mut a = self.all();
        let r = door::look(peer, host, told, a.named(), &a.own.proxies);
        if let Err(why) = r {
            a.refused = Some((peer, why, now()));
        }
        r
    }

    /// What a device says of itself while it waits for news, and that it came from outside.
    pub fn came(&self, device: &str, from: IpAddr, way: &Way, tail: Option<&str>, keeps: bool) {
        let mut a = self.all();
        let out = own::is_tail(from) || matches!(way, Way::Named(_));
        let had = a.devices.get(device).cloned().unwrap_or_default();
        let mut d = had.clone();
        if out && now() - d.used > HOUR {
            d.used = now();
        }
        if let Some(t) = tail.filter(|t| ["on", "off", "none"].contains(t)) {
            d.tail = t.into();
        }
        d.keeps |= keeps;
        if d != had {
            a.devices.insert(device.into(), d);
            if let Err(e) = self.write(&a) {
                eprintln!("What is known of devices away from home cannot be written: {e}");
            }
        }
    }

    /// The answer for a device that wants to know whether this is its Home. None when it is nobody's, or when it was asked by another way than the address in it: then somebody only passes it on.
    pub fn proof(&self, keep: &Keep, way: &Way, host: &str, nonce: &str, at: &str, who: &str) -> Option<String> {
        let p = Place::read(at).filter(|p| p.text() == at)?;
        let same = match way {
            Way::Home => !p.https && p.text() == Place::read(host)?.text(),
            Way::Named(n) => p == *n,
            Way::Strange => false,
        };
        let who: [u8; 32] = crate::login::unhex(who)?.try_into().ok()?;
        if !same || nonce.len() != 32 || !nonce.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let of = |h: String| Some(Shared::of_hash(&crate::login::unhex(&h)?)).filter(|s| crate::login::equal(&s.who(nonce, at), &who));
        keep.hashes().into_iter().find_map(of).map(|s| crate::keep::hex(&s.proof(nonce, at, &keep.id)))
    }

    /// Everything for the page "Away from home". `tail` is what the device that asks says of its own Tailscale.
    pub fn stands(&self, keep: &Keep, tail: &str) -> Json {
        if self.all().asked.is_none_or(|t| t.elapsed() > Duration::from_secs(3)) && self.look(true) {
            keep.tell();
        }
        let devices = keep.devices();
        let mut a = self.all();
        a.devices.retain(|id, _| devices.iter().any(|d| d.0 == *id));
        stands::all(&a, &devices, tail)
    }

    /// Changes the address of one's own, whole.
    pub fn set(&self, keep: &Keep, j: &Json) -> Result<(), &'static str> {
        let own = Own::read(j)?;
        {
            let mut a = self.all();
            let had = std::mem::replace(&mut a.own, own);
            if let Err(e) = self.write(&a) {
                eprintln!("The address of one's own cannot be written: {e}");
                a.own = had;
                return Err("disk");
            }
            a.refused = None;
        }
        keep.tell();
        Ok(())
    }
}

/// Looks after the addresses for as long as Home is there.
pub fn begin(home: &std::sync::Arc<crate::web::Home>, port: u16) {
    home.away.all().port = port;
    home.away.look(true);
    let h: Weak<crate::web::Home> = std::sync::Arc::downgrade(home);
    let _ = std::thread::Builder::new().name("away".into()).stack_size(256 << 10).spawn(move || {
        let mut last = Instant::now();
        loop {
            std::thread::sleep(Duration::from_millis(500));
            let Some(home) = h.upgrade().filter(|h| !h.keep.all().over) else { return };
            if last.elapsed() < LOOKS {
                continue;
            }
            last = Instant::now();
            if home.away.look(false) {
                home.keep.tell();
            }
        }
    });
}
