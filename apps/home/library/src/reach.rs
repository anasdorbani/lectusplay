//! Asking addresses that strangers wrote, such as those in a podcast: only over the web, and never into the own network, unless an admin typed that address.

use lectusplay_core::{Cancel, Guard, Passed, pass, place_of};
use std::io::Read;
use std::net::{IpAddr, Ipv4Addr};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::time::{Duration, Instant};

const AGENT: &str = concat!("LectusPlay/", env!("CARGO_PKG_VERSION"), " (home server)");
const PATIENCE: Duration = Duration::from_secs(90);
pub const NEAR: &str = "This address leads into your own network. Only one that an admin types may do that.";

fn is_far4(a: Ipv4Addr) -> bool {
    let o = a.octets();
    !(a.is_private()
        || a.is_loopback()
        || a.is_link_local()
        || a.is_documentation()
        || o[0] == 0
        || o[0] >= 224
        || o[0] == 100 && o[1] & 0xc0 == 64
        || o[0] == 198 && o[1] & 0xfe == 18
        || (o[0], o[1], o[2]) == (192, 0, 0))
}
/// Whether this is somewhere in the internet.
pub fn is_far(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(a) => is_far4(a),
        IpAddr::V6(a) => {
            let s = a.segments();
            let four = |hi: u16, lo: u16| is_far4(Ipv4Addr::from((hi as u32) << 16 | lo as u32));
            match s[0] {
                // An address of the old kind inside a new one.
                0x64 if s[1] == 0xff9b => s[2..6] == [0; 4] && four(s[6], s[7]),
                0x2002 => four(s[1], s[2]),
                0x2001 if s[1] == 0 || s[1] == 0xdb8 => false,
                // All of the internet so far.
                n => n & 0xe000 == 0x2000,
            }
        }
    }
}

/// `typed`: addresses an admin typed. Their own hosts and ports may be anywhere.
/// `range`: "bytes=5-", or "" for all of it.
pub fn ask(url: &str, headers: &[(String, String)], range: &str, typed: &[&str], cancel: &Cancel) -> Result<Passed, String> {
    let home: Vec<(String, u16)> = typed.iter().filter_map(|t| place_of(t)).collect();
    let near = Arc::new(AtomicBool::new(false));
    let n = near.clone();
    let may: Guard = Arc::new(move |host, at| {
        let good = is_far(at.ip()) || home.iter().any(|(h, p)| h == host && *p == at.port());
        if !good {
            n.store(true, SeqCst);
        }
        good
    });
    if !crate::feed::is_web(url) {
        return Err("An address begins with http:// or https://.".into());
    }
    pass(url, AGENT, headers, range, &may, cancel).map_err(|p| if near.load(SeqCst) { NEAR.into() } else { p.words })
}
/// All of a short answer, also when it was packed though nobody asked for that.
pub fn whole(mut p: impl Read, most: u64) -> Result<Vec<u8>, String> {
    let began = Instant::now();
    let read = |r: &mut dyn Read| {
        let (mut b, mut x) = (vec![], vec![0; 64 << 10]);
        loop {
            match r.read(&mut x) {
                Ok(0) => return Ok(b),
                Ok(n) => b.extend_from_slice(&x[..n]),
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(_) => return Err("The answer broke off.".to_string()),
            }
            if b.len() as u64 > most {
                return Err("The answer is too large.".into());
            }
            // Somebody who sends a letter now and then would hold up all others.
            if began.elapsed() > PATIENCE {
                return Err("The answer takes too long.".into());
            }
        }
    };
    let b = read(&mut p)?;
    if b.starts_with(&[0x1f, 0x8b]) { read(&mut flate2::read::MultiGzDecoder::new(&b[..])) } else { Ok(b) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn near_and_far() {
        for a in ["1.1.1.1", "100.128.0.1", "172.32.0.1", "2606:4700::1", "::ffff:8.8.8.8", "64:ff9b::808:808", "2002:808:808::"] {
            assert!(is_far(a.parse().unwrap()), "{a}");
        }
        for a in [
            "127.0.0.1",
            "10.0.0.1",
            "192.168.1.1",
            "172.16.0.1",
            "169.254.169.254",
            "100.64.0.1",
            "0.0.0.0",
            "255.255.255.255",
            "224.0.0.1",
            "192.0.0.1",
            "::1",
            "::",
            "fe80::1",
            "fd00::1",
            "ff02::1",
            "::ffff:127.0.0.1",
            "::127.0.0.1",
            "64:ff9b::7f00:1",
            "2002:7f00:1::",
            "2001:db8::1",
        ] {
            assert!(!is_far(a.parse().unwrap()), "{a}");
        }
    }
    #[test]
    fn not_too_much() {
        let mut z = flate2::write::GzEncoder::new(vec![], flate2::Compression::best());
        std::io::Write::write_all(&mut z, &vec![0; 1 << 20]).unwrap();
        let z = z.finish().unwrap();
        assert_eq!((whole(&z[..], 2 << 20).unwrap().len(), whole(&z[..], 1 << 19).is_err(), whole(&b"abc"[..], 2).is_err()), (1 << 20, true, true));
    }
}
