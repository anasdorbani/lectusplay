//! Addresses that only Home can read. A browser gets a picture or a piece of a stream under such a name, and can neither read where it is from nor make one up.

use crate::login::Mac;

const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

pub struct Seal(Mac, Mac);

impl Seal {
    pub fn new(secret: &[u8; 32]) -> Seal {
        let m = Mac::new(secret);
        Seal(Mac::new(&m.of(&[b"mark"])), Mac::new(&m.of(&[b"hide"])))
    }

    /// The same address has the same name, so that a browser keeps its pictures. `what` keeps names for one thing from being used for another.
    pub fn close(&self, what: &str, url: &str) -> String {
        let mark = &self.0.of(&[what.as_bytes(), b"|", url.as_bytes()])[..16];
        let mut b = mark.to_vec();
        b.extend(self.turned(mark, url.as_bytes()));
        base64(&b)
    }

    pub fn open(&self, what: &str, name: &str) -> Option<String> {
        let b = unbase64(name)?;
        let (mark, rest) = b.split_at_checked(16)?;
        let url = self.turned(mark, rest);
        let own = self.0.of(&[what.as_bytes(), b"|", &url]);
        let same = std::hint::black_box(own.iter().zip(mark).fold(0, |n, (a, b)| n | (a ^ b))) == 0;
        String::from_utf8(url).ok().filter(|_| same)
    }

    fn turned(&self, mark: &[u8], b: &[u8]) -> Vec<u8> {
        let mut o = Vec::with_capacity(b.len());
        for (n, part) in b.chunks(32).enumerate() {
            let k = self.1.of(&[mark, &(n as u32).to_be_bytes()]);
            o.extend(part.iter().zip(k).map(|(a, b)| a ^ b));
        }
        o
    }
}

/// For addresses, without the signs at the end.
fn base64(b: &[u8]) -> String {
    let mut o = String::with_capacity(b.len() * 4 / 3 + 3);
    for c in b.chunks(3) {
        let n = c.iter().fold(0u32, |n, b| n << 8 | *b as u32) << (8 * (3 - c.len()));
        (0..=c.len()).for_each(|i| o.push(ABC[(n >> (18 - 6 * i)) as usize & 63] as char));
    }
    o
}
fn unbase64(s: &str) -> Option<Vec<u8>> {
    let mut o = Vec::with_capacity(s.len() * 3 / 4);
    for c in s.as_bytes().chunks(4) {
        let mut n = 0u32;
        for b in c {
            n = n << 6 | ABC.iter().position(|a| a == b)? as u32;
        }
        n <<= 6 * (4 - c.len());
        o.extend(&n.to_be_bytes()[1..c.len().max(1)]);
    }
    Some(o)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closed_and_open() {
        let (a, b) = (Seal::new(&[1; 32]), Seal::new(&[2; 32]));
        for url in ["", "h", "http://a.example/p.jpg", &"http://a.example/ü/".repeat(9)] {
            let n = a.close("p", url);
            assert_eq!(a.open("p", &n).as_deref(), Some(url));
            assert_eq!(n, a.close("p", url));
            // Another home, another use, a changed letter, a piece of it.
            assert!(b.open("p", &n).is_none() && a.open("s", &n).is_none() && a.open("p", &n[1..]).is_none());
            for i in 0..n.len() - 1 {
                let mut c = n.clone().into_bytes();
                c[i] = if c[i] == b'A' { b'B' } else { b'A' };
                assert!(a.open("p", std::str::from_utf8(&c).unwrap()).is_none(), "{url} {i}");
            }
        }
        assert!(a.open("p", "").is_none() && a.open("p", "http://a").is_none());
    }
}
