//! From where a call comes: the home, or outside. Decided once for each, before anything else looks at it (docs/home.md, "Behind a reverse proxy").
//! It goes by the name that was asked for and not by the address it came from: a router or a container may give a stranger an address of the home.

use super::proof::Place;
use crate::web::{at_home, near};
use std::net::{IpAddr, Ipv6Addr, SocketAddr};

/// What a proxy says about the one it asks for. Anybody can write this, so it counts only from proxies that are known.
#[derive(Clone, Debug, Default)]
pub struct Told {
    /// All of "X-Forwarded-For", in order.
    pub from: String,
    pub host: String,
    pub proto: String,
    /// There was any sign of a proxy.
    pub any: bool,
}
impl Told {
    pub fn hears(&mut self, name: &str, value: &[u8]) {
        let v = String::from_utf8_lossy(value);
        let v = v.trim();
        match name.to_ascii_lowercase().as_str() {
            "x-forwarded-for" if self.from.is_empty() => self.from = v.into(),
            "x-forwarded-for" => self.from = format!("{},{v}", self.from),
            "x-forwarded-host" => self.host = v.into(),
            "x-forwarded-proto" => self.proto = v.into(),
            "forwarded" | "x-real-ip" | "via" => {}
            _ => return,
        }
        self.any = true;
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Way {
    Home,
    /// By the address the admin allowed.
    Named(Place),
    /// By a name or in a way that no home network has: it may do no more than somebody outside.
    Strange,
}

#[derive(Debug, PartialEq)]
pub struct Seen {
    pub from: IpAddr,
    pub host: String,
    pub way: Way,
    pub https: bool,
}

/// Some addresses, such as 172.18.0.0/16.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Net(IpAddr, u8);
impl Net {
    /// Only parts of a home network, as no others are answered at all, and none that is far too large.
    pub fn read(s: &str) -> Option<Net> {
        let (a, n) = s.trim().split_once('/').map_or((s.trim(), None), |(a, n)| (a, Some(n)));
        let a = a.parse::<IpAddr>().ok()?.to_canonical();
        let (least, most) = if a.is_ipv4() { (8, 32) } else { (32, 128) };
        let n = n.map_or(Some(most), |n| n.parse().ok())?;
        (near(a) && (least..=most).contains(&n)).then_some(Net(a, n))
    }
    fn has(&self, a: IpAddr) -> bool {
        match (self.0, a.to_canonical()) {
            (IpAddr::V4(x), IpAddr::V4(y)) => (x.to_bits() ^ y.to_bits()).checked_shr(32 - self.1 as u32).unwrap_or(0) == 0,
            (IpAddr::V6(x), IpAddr::V6(y)) => (x.to_bits() ^ y.to_bits()).checked_shr(128 - self.1 as u32).unwrap_or(0) == 0,
            _ => false,
        }
    }
    pub fn text(&self) -> String {
        if self.1 == if self.0.is_ipv4() { 32 } else { 128 } { self.0.to_string() } else { format!("{}/{}", self.0, self.1) }
    }
}

/// One in the list of a proxy: some write the port behind it.
fn address(s: &str) -> Option<IpAddr> {
    let s = s.trim();
    s.parse::<IpAddr>().or_else(|_| s.parse::<SocketAddr>().map(|a| a.ip())).or_else(|_| s.trim_matches(['[', ']']).parse()).ok().map(|a| a.to_canonical())
}
/// Who has one IPv6 address has a whole /64 of them, so wrong passwords are counted for that.
fn counted(a: IpAddr) -> IpAddr {
    match a {
        IpAddr::V6(x) if !near(a) => Ipv6Addr::from_bits(x.to_bits() >> 64 << 64).into(),
        a => a,
    }
}

/// Or why nobody is answered: "proxy" is one that the admin did not name, "address" a name that Home does not answer at, "https" a line that others can read.
pub fn look(peer: IpAddr, host: &str, told: &Told, named: Option<&Place>, proxies: &[Net]) -> Result<Seen, &'static str> {
    let known = |a: IpAddr| a.is_loopback() || proxies.iter().any(|p| p.has(a));
    let trusted = told.any && known(peer);
    let mut host = host.to_ascii_lowercase();
    // Only where the proxy asks Home by its own name for it: otherwise a stranger could write this one, and the proxy hands it on.
    if trusted && !told.host.is_empty() && at_home(&host) {
        host = told.host.to_ascii_lowercase();
    }
    // Many proxies leave the port out.
    let own = named.filter(|n| host == n.host || host == format!("{}:{}", n.host, n.port));
    // The last one that is no proxy: what stands before it may be made up.
    let real = if trusted { told.from.split(',').rev().map(address).find(|a| a.is_none_or(|a| !known(a))).flatten() } else { None };
    let https = trusted && told.proto.eq_ignore_ascii_case("https");
    let from = counted(real.unwrap_or(peer));
    if let Some(n) = own {
        if told.any && !trusted {
            return Err("proxy");
        }
        if trusted && told.proto.eq_ignore_ascii_case("http") {
            return Err("https");
        }
        return Ok(Seen { from, host, way: Way::Named(n.clone()), https: true });
    }
    let way = match (at_home(&host), told.any) {
        (true, false) => Way::Home,
        // Such as `tailscale serve`, which asks from this computer; its `funnel` lets the whole world in.
        (true, true) if trusted && real.is_some_and(near) => Way::Home,
        (true, true) if real.is_some() => return Err("address"),
        (true, true) => Way::Strange,
        (false, true) => return Err("address"),
        (false, false) => Way::Strange,
    };
    Ok(Seen { from, host, way, https })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn told(from: &str, host: &str, proto: &str) -> Told {
        Told { from: from.into(), host: host.into(), proto: proto.into(), any: true }
    }
    fn ip(s: &str) -> IpAddr {
        s.parse().unwrap()
    }

    #[test]
    fn nets() {
        for (s, is) in [("172.18.0.0/16", "172.18.0.0/16"), (" 192.168.1.5 ", "192.168.1.5"), ("::1", "::1"), ("fd00:1::/64", "fd00:1::/64"), ("192.168.1.5/32", "192.168.1.5")] {
            assert_eq!(Net::read(s).map(|n| n.text()).as_deref(), Some(is));
        }
        for s in ["", "0.0.0.0/0", "10.0.0.0/7", "8.8.8.8", "192.168.1.5/33", "192.168.1.5/x", "x", "::/0", "fd00::/8"] {
            assert_eq!(Net::read(s), None, "{s}");
        }
        let n = Net::read("172.18.0.0/16").unwrap();
        assert!(n.has(ip("172.18.255.1")) && n.has(ip("::ffff:172.18.0.9")) && !n.has(ip("172.19.0.1")) && !n.has(ip("::1")));
        assert!(Net::read("fd00:1::/64").unwrap().has(ip("fd00:1::9")) && !Net::read("fd00:1::/64").unwrap().has(ip("fd00:2::9")));
    }

    #[test]
    fn who_comes_from_where() {
        let named = Place::read("https://films.example.org/lectusplay").unwrap();
        let proxies = [Net::read("172.18.0.0/16").unwrap()];
        let on = |peer: &str, host: &str, t: &Told| look(ip(peer), host, t, Some(&named), &proxies);
        let off = |peer: &str, host: &str, t: &Told| look(ip(peer), host, t, None, &[]);
        let none = Told::default();
        let (lan, web) = ("192.168.1.9", "203.0.113.9");
        // At home, and by a name that no home has.
        for host in ["192.168.1.20:18333", "nas", "nas.local:18333", "", "nas.tail0000.ts.net:18333", "[fd7a::1]:18333", "127.0.0.1:18333"] {
            assert_eq!(off(lan, host, &none).unwrap().way, Way::Home, "{host}");
        }
        for host in ["films.example.org", "8.8.8.8:18333", "nas.local.example.org", "nas.local@films.example.org"] {
            assert_eq!(off(lan, host, &none).unwrap().way, Way::Strange, "{host}");
        }
        // Off at first: whatever a proxy asks for is refused.
        assert_eq!(off("127.0.0.1", "films.example.org", &told(web, "", "https")), Err("address"));
        assert_eq!(off("127.0.0.1", "127.0.0.1:18333", &told(web, "films.example.org", "https")), Err("address"));
        // Allowed: by its name, or by the one Home has for the proxy.
        for (host, given) in [("films.example.org", ""), ("Films.example.org:443", ""), ("home:18333", "films.example.org")] {
            for peer in ["127.0.0.1", "::1", "172.18.0.3", "::ffff:172.18.0.3"] {
                let s = on(peer, host, &told(web, given, "https")).unwrap();
                assert_eq!((s.from, s.way, s.https), (ip(web), Way::Named(named.clone()), true), "{host} {peer}");
            }
        }
        let port = Place::read("https://films.example.org:8443").unwrap();
        for (host, good) in [("films.example.org:8443", true), ("films.example.org", true), ("films.example.org:8444", false)] {
            assert_eq!(look(ip("127.0.0.1"), host, &told(web, "", "https"), Some(&port), &[]).is_ok(), good, "{host}");
        }
        // Somebody at home who goes round by the name gets no more than the others.
        assert!(matches!(on("172.18.0.3", "films.example.org", &told(lan, "", "https")).unwrap().way, Way::Named(_)));
        // Another name, a proxy nobody named, a line without a lock.
        assert_eq!(on("172.18.0.3", "other.example.org", &told(web, "", "https")), Err("address"));
        assert_eq!(on("172.19.0.3", "films.example.org", &told(web, "", "https")), Err("proxy"));
        assert_eq!(on("172.18.0.3", "films.example.org", &told(web, "", "http")), Err("https"));
        // What a stranger wrote himself stands before what the proxy adds, and never makes him one of the home.
        assert_eq!(on("172.18.0.3", "films.example.org", &told(&format!("192.168.1.5, 127.0.0.1, {web}"), "", "https")).unwrap().from, ip(web));
        assert_eq!(on("172.18.0.3", "films.example.org", &told(&format!("{web}, 172.18.0.9"), "", "https")).unwrap().from, ip(web));
        assert_eq!(on("172.18.0.3", "films.example.org", &told("nonsense", "", "https")).unwrap().from, ip("172.18.0.3"));
        assert_eq!(on("172.18.0.3", "films.example.org", &told(web, "192.168.1.20:18333", "https")).unwrap().host, "films.example.org");
        assert_eq!(on("172.18.0.3", "home:18333", &told(web, "192.168.1.20:18333", "https")), Err("address"));
        // A proxy that is not named and has a home name for it: only what somebody outside may.
        assert_eq!(on("172.19.0.3", "home:18333", &told(lan, "", "")).unwrap(), Seen { from: ip("172.19.0.3"), host: "home:18333".into(), way: Way::Strange, https: false });
        assert_eq!(on("127.0.0.1", "home:18333", &told("", "", "https")).unwrap().way, Way::Strange);
        // `tailscale serve`, and `tailscale funnel`.
        let ts = "nas.tail0000.ts.net";
        let s = off("127.0.0.1", ts, &told("100.101.102.103", ts, "https")).unwrap();
        assert_eq!((s.from, s.way, s.https), (ip("100.101.102.103"), Way::Home, true));
        assert_eq!(off("127.0.0.1", ts, &told(web, ts, "https")), Err("address"));
        // One of IPv6 counts with its neighbours, and a port is no part of it.
        assert_eq!(on("::1", "films.example.org", &told("[2001:db8:1:2:3::4]:4711", "", "https")).unwrap().from, ip("2001:db8:1:2::"));
        assert_eq!(on("::1", "films.example.org", &told("203.0.113.9:4711", "", "https")).unwrap().from, ip(web));
    }

    #[test]
    fn what_a_proxy_says() {
        let mut t = Told::default();
        t.hears("Accept", b"x");
        assert!(!t.any);
        t.hears("X-Forwarded-For", b" 1.2.3.4 ");
        t.hears("x-forwarded-for", b"5.6.7.8");
        assert_eq!((t.from.as_str(), t.any), ("1.2.3.4,5.6.7.8", true));
        let mut t = Told::default();
        t.hears("Forwarded", b"for=1.2.3.4");
        assert!(t.any);
    }
}
