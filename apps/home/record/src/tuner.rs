//! HDHomeRun: small boxes in the home network that have the channels of an aerial or a cable. They are found by their own documented way: a question to everybody on UDP port 65001, and then `discover.json` and `lineup.json` of the box. Only when an admin looks for them.

use lectusplay_core::{Cancel, Guard, is_near, pass};
use serde::Serialize;
use serde_json::Value;
use std::io::Read;
use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const PORT: u16 = 65001;

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Tuner {
    pub id: String,
    pub name: String,
    pub model: String,
    /// The playlist of the box, for a service of the type `m3u`.
    pub url: String,
    /// How many channels at once.
    pub screens: u32,
    pub channels: Vec<Station>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Station {
    pub number: String,
    pub name: String,
    pub hd: bool,
    /// It cannot be recorded.
    pub protected: bool,
}

/// The sum at the end of a packet: CRC-32 as in Ethernet, the smallest byte first.
fn sum(b: &[u8]) -> [u8; 4] {
    let mut c = !0u32;
    for x in b {
        c ^= *x as u32;
        for _ in 0..8 {
            c = if c & 1 == 1 { c >> 1 ^ 0xedb8_8320 } else { c >> 1 };
        }
    }
    (!c).to_le_bytes()
}

fn packet(kind: u16, body: &[u8]) -> Vec<u8> {
    let mut p = kind.to_be_bytes().to_vec();
    p.extend((body.len() as u16).to_be_bytes());
    p.extend(body);
    let s = sum(&p);
    p.extend(s);
    p
}
/// "Every tuner, whatever its number."
pub fn question() -> Vec<u8> {
    packet(2, &[1, 4, 0, 0, 0, 1, 2, 4, 0xff, 0xff, 0xff, 0xff])
}
/// The answer of a tuner: its number.
pub fn answer(b: &[u8]) -> Option<u32> {
    let n = u16::from_be_bytes([*b.get(2)?, *b.get(3)?]) as usize;
    if b.len() != n + 8 || b[..2] != [0, 3] || b[n + 4..] != sum(&b[..n + 4]) {
        return None;
    }
    let (mut r, mut tuner, mut id) = (&b[4..n + 4], false, None);
    while let [tag, a, rest @ ..] = r {
        // Long ones have their length in two bytes.
        let (len, rest) = if a & 0x80 == 0 { (*a as usize, rest) } else { ((*a & 0x7f) as usize | (*rest.first()? as usize) << 7, &rest[1..]) };
        let v = rest.get(..len)?;
        match (tag, v) {
            (1, [0, 0, 0, 1]) => tuner = true,
            (2, [a, b, c, d]) => id = Some(u32::from_be_bytes([*a, *b, *c, *d])),
            _ => {}
        }
        r = &rest[len..];
    }
    id.filter(|_| tuner)
}

/// An address in the home network. For tests also this computer.
pub fn at_home(host: &str) -> bool {
    is_near(host) || host.parse::<Ipv4Addr>().is_ok_and(|a| a.is_loopback())
}

/// Asks everybody in the network, for two seconds. `to` is another place in tests, with the port of its pages.
pub fn find(to: Option<(SocketAddr, u16)>, cancel: &Cancel) -> Vec<Tuner> {
    let ask = || -> std::io::Result<Vec<std::net::IpAddr>> {
        let u = UdpSocket::bind("0.0.0.0:0")?;
        u.set_broadcast(true)?;
        u.set_read_timeout(Some(Duration::from_millis(100)))?;
        let q = question();
        let (began, mut last, mut l) = (Instant::now(), None::<Instant>, vec![]);
        while began.elapsed() < Duration::from_secs(2) && !cancel.is_cancelled() {
            if last.is_none_or(|t| t.elapsed() > Duration::from_millis(700)) {
                last = Some(Instant::now());
                u.send_to(&q, to.map_or(SocketAddr::from(([255, 255, 255, 255], PORT)), |t| t.0))?;
            }
            let mut b = [0; 2048];
            if let Ok((n, from)) = u.recv_from(&mut b)
                && answer(&b[..n]).is_some()
                && at_home(&from.ip().to_string())
                && !l.contains(&from.ip())
                && l.len() < 20
            {
                l.push(from.ip());
            }
        }
        Ok(l)
    };
    ask().unwrap_or_default().iter().filter_map(|ip| look(&to.map_or(ip.to_string(), |t| format!("{ip}:{}", t.1)), cancel)).collect()
}

/// Asks a box what it has. `at` is its address, as it answered or as somebody typed it; what it says itself of its address is not believed.
pub fn look(at: &str, cancel: &Cancel) -> Option<Tuner> {
    let host = at.split(':').next().filter(|h| at_home(h))?.to_string();
    let get = |what: &str| -> Option<Value> {
        let only = host.clone();
        let may: Guard = Arc::new(move |h, _| h == only);
        let mut p = pass(&format!("http://{at}/{what}"), "LectusPlay", &[], "", &may, cancel).ok().filter(|p| p.code == 200)?;
        let mut b = vec![];
        (&mut p).take(4 << 20).read_to_end(&mut b).ok()?;
        serde_json::from_slice(&b).ok()
    };
    let d = get("discover.json")?;
    let text = |v: &Value, k: &str| match &v[k] {
        Value::String(s) => s.chars().filter(|c| !c.is_control()).take(100).collect(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    };
    let id = text(&d, "DeviceID");
    let screens = text(&d, "TunerCount").parse().unwrap_or(0).min(64);
    if id.is_empty() || screens == 0 {
        return None;
    }
    let yes = |v: &Value, k: &str| text(v, k) == "1" || v[k] == true;
    let channels = get("lineup.json")
        .and_then(|l| Some(l.as_array()?.iter().map(|c| Station { number: text(c, "GuideNumber"), name: text(c, "GuideName"), hd: yes(c, "HD"), protected: yes(c, "DRM") }).collect()));
    let name = Some(text(&d, "FriendlyName")).filter(|n: &String| !n.is_empty()).unwrap_or_else(|| "HDHomeRun".into());
    Some(Tuner { id, name, model: text(&d, "ModelNumber"), url: format!("http://{at}/lineup.m3u"), screens, channels: channels.unwrap_or_default() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packets() {
        assert_eq!(sum(b"123456789"), 0xcbf4_3926u32.to_le_bytes());
        let q = question();
        assert_eq!((&q[..4], q.len()), (&[0, 2, 0, 12][..], 20));
        assert!(answer(&q).is_none());
        let mut body = vec![1, 4, 0, 0, 0, 1, 2, 4, 0x10, 0x20, 0x30, 0x40, 0x10, 1, 3, 0x2a, 0x81, 1];
        body.extend([b'x'; 129]);
        let a = packet(3, &body);
        assert_eq!(answer(&a), Some(0x1020_3040));
        for n in 0..a.len() {
            assert!(answer(&a[..n]).is_none());
        }
        assert!(answer(&packet(3, &[1, 4, 0, 0, 0, 1, 2, 200])).is_none() && answer(&packet(3, &[1, 0x80])).is_none());
        assert!(look("93.184.216.34", &Cancel::new()).is_none() && look("tv.example", &Cancel::new()).is_none());
    }
}
