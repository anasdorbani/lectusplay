//! How Home proves that it is the one a device joined, before it gets the token (docs/home.md, "Away from home"), and how an address of Home is written.
//! apps/home, the server, uses this same file, so that both sides always agree.

use crate::login::Mac;
use sha2::{Digest, Sha256};

/// Where devices look for Home.
const PORT: u16 = 18333;

/// What both know since joining, and nobody else: the device has the token, Home its hash.
pub struct Shared(Mac);
impl Shared {
    #[allow(dead_code)]
    pub fn of_token(token: &str) -> Shared {
        Shared::of_hash(&Sha256::digest(token.as_bytes()))
    }
    pub fn of_hash(hash: &[u8]) -> Shared {
        Shared(Mac::new(&Mac::new(hash).of(&[b"lectusplay proof"])))
    }
    /// Who asks, without saying it to somebody else: only Home finds the device that made it.
    pub fn who(&self, nonce: &str, at: &str) -> [u8; 32] {
        self.0.of(&[b"device\n", nonce.as_bytes(), b"\n", at.as_bytes()])
    }
    /// What only Home can answer. The address is in it, so that nobody can fetch the answer from the real one for an address of their own.
    pub fn proof(&self, nonce: &str, at: &str, home: &str) -> [u8; 32] {
        self.0.of(&[b"home\n", nonce.as_bytes(), b"\n", at.as_bytes(), b"\n", home.as_bytes()])
    }
}

/// An address of Home taken apart.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub https: bool,
    /// Small, an IPv6 address in brackets.
    pub host: String,
    pub port: u16,
    /// "/lectusplay", or "" when it has the whole name for itself. Only with https.
    pub path: String,
}
impl Place {
    /// None when it cannot be one. Without "https://" it is the plain HTTP of the home network, where a path means nothing.
    pub fn read(typed: &str) -> Option<Place> {
        let t = typed.trim();
        let starts = |s: &str| t.get(..s.len()).is_some_and(|x| x.eq_ignore_ascii_case(s));
        let (https, rest) = if starts("https://") { (true, &t[8..]) } else { (false, if starts("http://") { &t[7..] } else { t }) };
        let (at, path) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
        let (host, port) = match at.rsplit_once(':') {
            // An IPv6 address without a port has other colons, and no brackets around them.
            Some((h, p)) if !h.contains(':') || h.ends_with(']') => (h, p.parse().ok().filter(|p| *p > 0)?),
            _ => (at, if https { 443 } else { PORT }),
        };
        let six = host.trim_start_matches('[').trim_end_matches(']');
        let host = if six.contains(':') { format!("[{}]", six.parse::<std::net::Ipv6Addr>().ok()?) } else { host.to_ascii_lowercase() };
        if host.is_empty() || host.len() > 253 || !host.bytes().all(|b| b.is_ascii_alphanumeric() || b".-_[]:".contains(&b)) {
            return None;
        }
        let path = path.split(['?', '#']).next().unwrap_or("").trim_end_matches('/');
        let good = path.len() <= 100 && path.bytes().all(|b| b.is_ascii_alphanumeric() || b"/.-_~".contains(&b)) && !path.contains("//") && !path.split('/').any(|p| p == "..");
        if https && !good {
            return None;
        }
        Some(Place { https, host, port, path: if https { path.into() } else { String::new() } })
    }
    /// As it stands in a "Host": without the port that is meant anyway.
    pub fn host(&self) -> String {
        if self.port == if self.https { 443 } else { 80 } { self.host.clone() } else { format!("{}:{}", self.host, self.port) }
    }
    /// What an address of a page there begins with; `path` comes behind it.
    pub fn origin(&self) -> String {
        format!("http{}://{}", if self.https { "s" } else { "" }, self.host())
    }
    /// Always the same letters for the same place, as they are proven: "192.168.1.20:18333", "https://films.example.org/lectusplay".
    pub fn text(&self) -> String {
        if self.https { self.origin() + &self.path } else { format!("{}:{}", self.host, self.port) }
    }
    /// What a call begins with, such as "http://192.168.1.20:18333".
    #[allow(dead_code)]
    pub fn base(&self) -> String {
        self.origin() + &self.path
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::login::hex;
    use crate::records::Json;

    #[test]
    fn the_examples_hold() {
        let e = Json::read(include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../home/tests/vectors.json"))).unwrap();
        assert!(e.list("proofs").len() > 2 && e.list("places").len() > 10);
        for x in e.list("proofs") {
            let (s, nonce, at) = (Shared::of_token(x.str("token")), x.str("nonce"), x.str("at"));
            assert_eq!((hex(&s.who(nonce, at)).as_str(), hex(&s.proof(nonce, at, x.str("home"))).as_str()), (x.str("who"), x.str("proof")), "{}", x.str("about"));
        }
        for x in e.list("places") {
            assert_eq!(Place::read(x.str("typed")).map(|p| p.text()).unwrap_or_default(), x.str("at"), "{}", x.str("typed"));
        }
    }

    #[test]
    fn written() {
        let p = Place::read("HTTPS://Films.Example.org:443/lectusplay/").unwrap();
        assert_eq!((p.host().as_str(), p.origin().as_str(), p.base().as_str()), ("films.example.org", "https://films.example.org", "https://films.example.org/lectusplay"));
        let p = Place::read("fd7a::1").unwrap();
        assert_eq!((p.base().as_str(), p.text().as_str()), ("http://[fd7a::1]:18333", "[fd7a::1]:18333"));
    }
}
