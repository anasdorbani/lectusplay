//! The addresses this computer has: in each network of the home, and in Tailscale. Only looked at; nothing is ever switched on or changed here.

use crate::records::Json;
use std::net::{IpAddr, Ipv4Addr};
#[cfg(not(any(target_os = "android", target_os = "ios")))]
use std::time::Duration;

/// Where Tailscale stands on this computer.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Stands {
    /// Not there, or it cannot be asked.
    #[default]
    Nothing,
    Off,
    /// It waits for somebody to sign in.
    Login,
    On,
}
impl Stands {
    pub fn word(self) -> &'static str {
        match self {
            Stands::Nothing => "none",
            Stands::Off => "off",
            Stands::Login => "login",
            Stands::On => "on",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tail {
    pub stands: Stands,
    pub address: Option<Ipv4Addr>,
    /// Its name there, without the dot at the end.
    pub name: String,
}

/// Every device of a Tailscale network has one of these. Some providers give them to homes as well.
pub fn is_tail(a: IpAddr) -> bool {
    matches!(a.to_canonical(), IpAddr::V4(a) if a.octets()[0] == 100 && a.octets()[1] & 0xc0 == 64)
}

/// The networks of the home: not those that containers and virtual machines have among themselves, nor a line with only one other end, as a VPN has.
fn is_home(name: &str, a: Ipv4Addr, mask: Ipv4Addr) -> bool {
    const INSIDE: [&str; 14] = ["docker", "br-", "veth", "virbr", "vmnet", "vboxnet", "podman", "cni", "flannel", "cali", "lxc", "lxd", "bridge1", "vEthernet (WSL"];
    a.is_private() && mask.to_bits().count_ones() < 31 && !INSIDE.iter().any(|i| name.starts_with(i))
}

/// In each network of the home, and in what may be Tailscale.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub fn nets() -> (Vec<Ipv4Addr>, Option<Ipv4Addr>) {
    let (mut home, mut tail) = (vec![], None);
    for i in if_addrs::get_if_addrs().unwrap_or_default() {
        let if_addrs::IfAddr::V4(v) = &i.addr else { continue };
        if is_home(&i.name, v.ip, v.netmask) {
            home.push(v.ip);
        } else if is_tail(v.ip.into()) && (v.netmask == Ipv4Addr::BROADCAST || i.name.to_ascii_lowercase().contains("tailscale")) {
            tail = tail.or(Some(v.ip));
        }
    }
    in_order(home, tail)
}
/// A phone or a TV has one network, and says so without being asked for more.
#[cfg(any(target_os = "android", target_os = "ios"))]
pub fn nets() -> (Vec<Ipv4Addr>, Option<Ipv4Addr>) {
    in_order(vec![], None)
}
/// The one that leads out comes first: that is where the others are.
fn in_order(mut home: Vec<Ipv4Addr>, tail: Option<Ipv4Addr>) -> (Vec<Ipv4Addr>, Option<Ipv4Addr>) {
    home.sort();
    home.dedup();
    if let Some(IpAddr::V4(a)) = crate::web::own_address(None, 0).map(|a| a.ip())
        && (home.contains(&a) || home.is_empty() && a.is_private())
    {
        home.retain(|x| *x != a);
        home.insert(0, a);
    }
    (home, tail)
}

/// What `tailscale status --json` says.
pub fn tail_of(status: &str) -> Option<Tail> {
    let j = Json::read(status.trim())?;
    let stands = match j.str("BackendState") {
        "" => return None,
        "Running" => Stands::On,
        "NeedsLogin" | "NeedsMachineAuth" => Stands::Login,
        _ => Stands::Off,
    };
    let me = j.get("Self").cloned().unwrap_or(Json::Null);
    let all = if me.list("TailscaleIPs").is_empty() { j.list("TailscaleIPs") } else { me.list("TailscaleIPs") };
    let address = all.iter().find_map(|a| if let Json::Text(a) = a { a.parse().ok().filter(|a| is_tail(IpAddr::V4(*a))) } else { None });
    let name = me.str("DNSName").trim_end_matches('.').to_ascii_lowercase();
    let good = name.contains('.') && name.bytes().all(|b| b.is_ascii_alphanumeric() || b"-.".contains(&b));
    Some(Tail { stands, address: address.filter(|_| stands == Stands::On), name: if good { name } else { String::new() } })
}

const MOST: u64 = 4 << 20;

/// Asks Tailscale itself: at its socket, or with its program. `HOME_TAILSCALE` says where either is, for tests and unusual places.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub fn tail() -> Option<Tail> {
    let given = std::env::var("HOME_TAILSCALE").unwrap_or_default();
    let at = if given.is_empty() { "/var/run/tailscale/tailscaled.sock" } else { &given };
    socket(at).as_deref().and_then(tail_of).or_else(|| {
        let l = ["tailscale", "/Applications/Tailscale.app/Contents/MacOS/Tailscale", "C:\\Program Files\\Tailscale\\tailscale.exe"];
        let l = if given.is_empty() { &l[..] } else { &[given.as_str()] };
        l.iter().find_map(|p| program(p)).as_deref().and_then(tail_of)
    })
}
#[cfg(any(target_os = "android", target_os = "ios"))]
pub fn tail() -> Option<Tail> {
    None
}

#[cfg(all(unix, not(any(target_os = "android", target_os = "ios"))))]
fn socket(at: &str) -> Option<String> {
    use std::io::{Read, Write};
    use std::os::unix::fs::FileTypeExt;
    if !std::fs::metadata(at).ok()?.file_type().is_socket() {
        return None;
    }
    let mut s = std::os::unix::net::UnixStream::connect(at).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(3))).ok()?;
    s.set_write_timeout(Some(Duration::from_secs(3))).ok()?;
    // HTTP/1.0, so that the answer comes in one piece and the line ends behind it.
    s.write_all(b"GET /localapi/v0/status?peers=false HTTP/1.0\r\nHost: local-tailscaled.sock\r\n\r\n").ok()?;
    let mut b = String::new();
    s.take(MOST).read_to_string(&mut b).ok()?;
    b.split_once("\r\n\r\n").map(|x| x.1.to_string())
}
#[cfg(not(unix))]
fn socket(_: &str) -> Option<String> {
    None
}

/// It has five seconds, and then it is ended.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn program(p: &str) -> Option<String> {
    use std::io::Read;
    use std::process::{Command, Stdio};
    let mut c = Command::new(p);
    c.args(["status", "--json", "--peers=false"]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000); // without a window
    let mut c = c.spawn().ok()?;
    let out = c.stdout.take()?;
    let read = std::thread::spawn(move || {
        let mut b = String::new();
        out.take(MOST).read_to_string(&mut b).map(|_| b).ok()
    });
    for _ in 0..100 {
        if matches!(c.try_wait(), Ok(Some(_)) | Err(_)) {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = c.kill();
    let _ = c.wait();
    read.join().ok().flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn networks() {
        let m = |n: u32| Ipv4Addr::from_bits(if n == 0 { 0 } else { u32::MAX << (32 - n) });
        let is = |name: &str, a: &str, n: u32| is_home(name, a.parse().unwrap(), m(n));
        assert!(is("eth0", "192.168.1.20", 24) && is("wlan0", "10.0.0.5", 8) && is("enp3s0", "172.20.1.1", 16) && is("br0", "192.168.1.2", 24) && is("Ethernet 2", "192.168.7.2", 24));
        for (name, a, n) in [
            ("docker0", "172.17.0.1", 16),
            ("br-0a1b2c", "172.18.0.1", 16),
            ("wg0", "10.2.0.2", 32),
            ("eth0", "203.0.113.4", 24),
            ("lo", "127.0.0.1", 8),
            ("tailscale0", "100.101.102.103", 32),
            ("eth0", "169.254.3.4", 16),
        ] {
            assert!(!is(name, a, n), "{name}");
        }
        assert!(is_tail("100.64.0.1".parse().unwrap()) && !is_tail("100.128.0.1".parse().unwrap()) && !is_tail("fd7a:115c:a1e0::1".parse().unwrap()));
        let (home, _) = nets();
        assert!(home.iter().all(|a| a.is_private()));
    }

    #[test]
    fn what_tailscale_says() {
        let s = |state: &str| {
            format!(r#"{{"BackendState":"{state}","TailscaleIPs":["100.101.102.103"],"Self":{{"DNSName":"Nas.tail0000.ts.net.","TailscaleIPs":["fd7a:115c:a1e0::1","100.101.102.103"]}},"Peer":null}}"#)
        };
        assert_eq!(tail_of(&s("Running")), Some(Tail { stands: Stands::On, address: Some(Ipv4Addr::new(100, 101, 102, 103)), name: "nas.tail0000.ts.net".into() }));
        for (state, is) in [("Stopped", Stands::Off), ("NeedsLogin", Stands::Login), ("NeedsMachineAuth", Stands::Login), ("Starting", Stands::Off), ("NoState", Stands::Off)] {
            let t = tail_of(&s(state)).unwrap();
            assert_eq!((t.stands, t.address), (is, None), "{state}");
        }
        assert_eq!(tail_of(r#"{"BackendState":"Running","Self":{"DNSName":"a b.x."}}"#), Some(Tail { stands: Stands::On, ..Tail::default() }));
        for s in ["", "[]", "{}", "failed to connect to local tailscaled"] {
            assert_eq!(tail_of(s), None);
        }
    }
}
