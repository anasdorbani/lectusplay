//! Web addresses, as far as TV services need them; and what people paste for one.

use crate::java::{is_space, lower, trim};

/// An address taken apart.
#[derive(Clone, PartialEq)]
pub(crate) struct Url {
    pub https: bool,
    /// In small letters, without the brackets of an IPv6 address.
    pub host: String,
    pub port: u16,
    /// From the first "/" on, with everything a request cannot have written another way.
    pub path: String,
}

fn after_scheme(a: &str) -> Option<(bool, &str)> {
    for (s, https) in [("http://", false), ("https://", true)] {
        if a.get(..s.len()).is_some_and(|x| x.eq_ignore_ascii_case(s)) {
            return Some((https, &a[s.len()..]));
        }
    }
    None
}

impl Url {
    pub fn parse(a: &str) -> Option<Url> {
        let (https, rest) = after_scheme(trim(a))?;
        let end = rest.find(['/', '?', '#', '\\']).unwrap_or(rest.len());
        let (at, rest) = rest.split_at(end);
        let at = at.rsplit_once('@').map_or(at, |x| x.1);
        let (host, port) = match at.strip_prefix('[') {
            Some(x) => {
                let (h, p) = x.split_once(']')?;
                h.parse::<std::net::Ipv6Addr>().ok()?;
                (h, p.strip_prefix(':').unwrap_or(""))
            }
            None => at.split_once(':').unwrap_or((at, "")),
        };
        let port = if port.is_empty() { if https { 443 } else { 80 } } else { port.parse().ok().filter(|p| *p > 0)? };
        let ok = |c: char| c.is_ascii_alphanumeric() || "-._:%".contains(c);
        if host.is_empty() || !host.chars().all(ok) {
            return None;
        }
        let rest = rest.split('#').next().unwrap_or("");
        let mut path = String::with_capacity(rest.len() + 1);
        if !rest.starts_with('/') {
            path.push('/');
        }
        for b in rest.bytes() {
            if b <= b' ' || b >= 0x7f || b"\"<>\\^`{|}".contains(&b) { path += &format!("%{b:02X}") } else { path.push(b as char) }
        }
        Some(Url { https, host: lower(host), port, path })
    }

    /// Host and port as a request says them.
    pub fn place(&self) -> String {
        let host = if self.host.contains(':') { format!("[{}]", self.host) } else { self.host.clone() };
        if self.port == if self.https { 443 } else { 80 } { host } else { format!("{host}:{}", self.port) }
    }

    pub fn whole(&self) -> String {
        format!("http{}://{}{}", if self.https { "s" } else { "" }, self.place(), self.path)
    }

    /// Where a "Location" leads from here.
    pub fn join(&self, to: &str) -> Option<Url> {
        let to = trim(to);
        if to.contains("://") {
            return Url::parse(to);
        }
        let mut u = self.clone();
        u.path = String::new();
        let here = format!("http{}://{}", if self.https { "s" } else { "" }, self.place());
        let path = self.path.split('?').next().unwrap_or("/");
        Url::parse(&match to {
            t if t.starts_with("//") => format!("http{}:{t}", if self.https { "s" } else { "" }),
            t if t.starts_with('/') => here + t,
            t if t.starts_with('?') => format!("{here}{path}{t}"),
            t => format!("{here}{}/{t}", path.rsplit_once('/').map_or("", |x| x.0)),
        })
    }
}

pub(crate) fn host(url: &str) -> Option<String> {
    Url::parse(url).map(|u| u.host)
}

/// The host to show in a message: nothing of a login is in it.
pub(crate) fn shown(url: &str) -> String {
    let h = host(url).unwrap_or_else(|| "that address".into());
    h.strip_prefix("www.").map_or(h.clone(), Into::into)
}

/// The same address always in the same letters, so that it can be compared.
pub(crate) fn base(a: &str) -> String {
    Url::parse(a).map_or_else(|| a.to_string(), |u| u.whole().trim_end_matches('/').to_string())
}

/// For a query or a path: everything but letters, digits and "-._*".
pub(crate) fn enc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-._*".contains(&b) { o.push(b as char) } else { o += &format!("%{b:02X}") }
    }
    o
}

const MOST: usize = 30;

/// A login for an Xtream service, with every address it has. Printing it does not show the login.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Login {
    /// Without anything after them; the first is the usual one.
    pub addresses: Vec<String>,
    pub user: String,
    pub password: String,
}

impl std::fmt::Debug for Login {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "Login at {:?}", self.addresses.iter().map(|a| shown(a)).collect::<Vec<_>>())
    }
}

impl Login {
    /// Accepts what people paste: with or without http, several addresses, with a player page on the end, or a whole playlist link with the login in it.
    pub fn from_typed(addresses: &str, user: &str, password: &str) -> Login {
        let mut l = Login { addresses: Vec::new(), user: trim(user).into(), password: trim(password).into() };
        let mut had: Vec<String> = Vec::new();
        let mut first = true;
        for x in pieces(addresses) {
            let parts: Vec<&str> = if x.contains('?') { vec![&x] } else { x.split([',', ';', '|']).collect() };
            for y in parts {
                if y.is_empty() || had.len() >= MOST {
                    continue;
                }
                let a = l.bare(y, first);
                if !first {
                    let h = host(&a);
                    if !h.is_some_and(|h| h == "localhost" || h.contains(':') || h.as_bytes().windows(3).any(|w| w[1] == b'.' && w[0] != b'.' && w[2] != b'.')) {
                        continue; // words between the addresses
                    }
                }
                first = false;
                if !had.contains(&base(&a)) {
                    had.push(base(&a));
                    l.addresses.push(a);
                }
            }
        }
        // Always in the same letters: it is the name of the login on every device.
        if l.is_portal()
            && let Some(mac) = crate::portal::mac_address(&l.user)
        {
            l.user = mac;
        }
        l
    }

    /// One address without anything after it. A login inside the link counts when it is the first, or when there is none yet.
    fn bare(&mut self, a: &str, first: bool) -> String {
        let a = web(a);
        let (mut b, q) = a.split_once('?').unwrap_or((&a, ""));
        let get = |k: &str| q.split('#').next()?.split('&').filter_map(|x| x.split_once('=')).find(|x| x.0 == k).map(|x| decode(x.1));
        if let (Some(u), Some(p)) = (get("username"), get("password"))
            && (first || self.user.is_empty())
        {
            self.user = u;
            self.password = p;
        }
        let t = b.strip_suffix('/').unwrap_or(b);
        if let Some((rest, page)) = t.rsplit_once('/') {
            let p = lower(page);
            let p = p.strip_suffix(".php").or(p.strip_suffix(".html")).unwrap_or(&p);
            if ["get", "player_api", "panel_api", "xmltv", "c", "index", "portal"].contains(&p) {
                b = rest;
            }
        }
        b.trim_end_matches('/').to_string()
    }
}

pub(crate) fn web(a: &str) -> String {
    let a = trim(a);
    if a.is_empty() || after_scheme(a).is_some() { a.into() } else { format!("http://{a}") }
}

/// Between spaces, and in front of every "http://" that is not a part of a link.
fn pieces(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    for w in s.split(is_space).filter(|w| !w.is_empty()) {
        let low = w.to_ascii_lowercase();
        let mut from = 0;
        for (i, _) in low.match_indices("http").filter(|x| after_scheme(&low[x.0..]).is_some()) {
            if i > from && !w[..i].ends_with('=') {
                out.push(w[from..i].trim_end_matches([',', ';', '|']).to_string());
                from = i;
            }
        }
        out.push(w[from..].trim_end_matches([',', ';', '|']).to_string());
    }
    out
}

/// A value out of a query.
fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let (mut o, mut i) = (Vec::new(), 0);
    while i < b.len() {
        let hex = |k: usize| b.get(k).and_then(|x| (*x as char).to_digit(16));
        if b[i] == b'%'
            && let (Some(h), Some(l)) = (hex(i + 1), hex(i + 2))
        {
            o.push((h * 16 + l) as u8);
            i += 3;
        } else {
            o.push(if b[i] == b'+' { b' ' } else { b[i] });
            i += 1;
        }
    }
    String::from_utf8_lossy(&o).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_addresses() {
        let l = Login::from_typed("tv.example.com:8080/get.php?username=ann&password=b%26c&type=m3u_plus", "", "");
        assert_eq!((l.addresses[0].as_str(), l.user.as_str(), l.password.as_str()), ("http://tv.example.com:8080", "ann", "b&c"));
        let l = Login::from_typed(
            " a.example.com:8080, HTTP://B.example.com/ ;c.example.com\na.example.com:8080/\nhttp://d.example.com/get.php?username=eve&password=x;y&type=m3u\nhttp://e.example.comhttps://f.example.com:443/player_api.php\n\n!!",
            "ann",
            "b",
        );
        assert_eq!(l.addresses.join(" "), "http://a.example.com:8080 HTTP://B.example.com http://c.example.com http://d.example.com http://e.example.com https://f.example.com:443");
        assert_eq!((l.user.as_str(), l.password.as_str()), ("ann", "b"));
        assert_eq!(Login::from_typed(&l.addresses.join("\n"), "ann", "b"), l);
        let l = Login::from_typed("http://a.example.com/get.php?username=eve&password=x;y,z&type=m3u", "", "");
        assert_eq!((l.addresses.join(" ").as_str(), l.user.as_str(), l.password.as_str()), ("http://a.example.com", "eve", "x;y,z"));
        assert!(!format!("{l:?}").contains("eve") && !format!("{l:?}").contains("x;y"));
    }

    #[test]
    fn urls() {
        let u = Url::parse("HTTP://User:pw@TV.example.com:80/a b?x=é#z").unwrap();
        assert_eq!(u.whole(), "http://tv.example.com/a%20b?x=%C3%A9");
        assert_eq!(u.join("/c?d").unwrap().whole(), "http://tv.example.com/c?d");
        assert_eq!(u.join("c").unwrap().whole(), "http://tv.example.com/c");
        assert_eq!(u.join("//o.example/c").unwrap().whole(), "http://o.example/c");
        assert_eq!(Url::parse("https://[::1]:8443").unwrap().whole(), "https://[::1]:8443/");
        for bad in ["http://127.0.0.1:99999/list", "ftp://x/", "http://", "no address", "http://a\r\nb/"] {
            assert!(Url::parse(bad).is_none(), "{bad}");
        }
    }
}
