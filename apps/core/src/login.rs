//! Names and passwords (docs/home.md): what a device works out from a password, and how Home checks it without ever seeing one.
//! apps/home, the server, uses this same file, so that both sides always agree.

use sha2::{Digest, Sha256};
use unicode_normalization::UnicodeNormalization;

pub const ROUNDS: u32 = 100_000;

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}
pub fn unhex(s: &str) -> Option<Vec<u8>> {
    // Two bytes at a time: a text that is not ASCII has no such halves.
    (0..s.len()).step_by(2).map(|i| s.get(i..i + 2).filter(|h| h.bytes().all(|b| b.is_ascii_hexdigit())).and_then(|h| u8::from_str_radix(h, 16).ok())).collect()
}

/// HMAC-SHA256 with one key, for many messages: what both halves begin with is worked out once.
pub struct Mac(Sha256, Sha256);
impl Mac {
    pub fn new(key: &[u8]) -> Mac {
        let mut k = [0; 64];
        match key {
            l if l.len() > 64 => k[..32].copy_from_slice(&Sha256::digest(l)),
            l => k[..l.len()].copy_from_slice(l),
        }
        Mac(Sha256::new_with_prefix(k.map(|b| b ^ 0x36)), Sha256::new_with_prefix(k.map(|b| b ^ 0x5c)))
    }
    pub fn of(&self, m: &[&[u8]]) -> [u8; 32] {
        let mut h = self.0.clone();
        m.iter().for_each(|m| h.update(m));
        self.1.clone().chain_update(h.finalize()).finalize().into()
    }
}

/// PBKDF2-HMAC-SHA256, 32 bytes.
pub fn stretched(secret: &[u8], salt: &[u8], rounds: u32) -> [u8; 32] {
    let mac = Mac::new(secret);
    let mut u = mac.of(&[salt, &1u32.to_be_bytes()]);
    let mut out = u;
    for _ in 1..rounds {
        u = mac.of(&[&u]);
        out.iter_mut().zip(u).for_each(|(o, u)| *o ^= u);
    }
    out
}

/// The key of a password, which stays on the device; Home keeps `stored(key)`.
#[allow(dead_code)]
pub fn key(password: &str, salt: &[u8], rounds: u32) -> [u8; 32] {
    Mac::new(&stretched(password.nfc().collect::<String>().as_bytes(), salt, rounds)).of(&[b"Client Key"])
}
pub fn stored(key: &[u8; 32]) -> [u8; 32] {
    Sha256::digest(key).into()
}

/// Makes a proof of a key, and the key of a proof.
pub fn turned(it: &[u8; 32], stored: &[u8; 32], nonce: &str, device: &str) -> [u8; 32] {
    let m = Mac::new(stored).of(&[nonce.as_bytes(), device.as_bytes()]);
    std::array::from_fn(|i| it[i] ^ m[i])
}

/// Names that count as the same have the same text here.
pub fn same_name(name: &str) -> String {
    name.trim().nfc().collect::<String>().to_lowercase().nfc().collect()
}

/// Takes as long whatever is different.
#[allow(dead_code)]
pub fn equal(a: &[u8; 32], b: &[u8; 32]) -> bool {
    std::hint::black_box(a.iter().zip(b).fold(0, |n, (a, b)| n | (a ^ b))) == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::records::Json;

    #[test]
    fn the_examples_hold() {
        let e = Json::read(include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../home/tests/vectors.json"))).unwrap();
        assert!(e.list("logins").len() > 4 && e.list("names").len() > 4);
        for x in e.list("logins") {
            let k = key(x.str("password"), &unhex(x.str("salt")).unwrap(), x.int("rounds").unwrap() as u32);
            let s = stored(&k);
            assert_eq!((hex(&k).as_str(), hex(&s).as_str()), (x.str("key"), x.str("stored")), "{}", x.str("about"));
            let p = turned(&k, &s, x.str("nonce"), x.str("device"));
            assert_eq!(hex(&p), x.str("proof"));
            assert!(equal(&turned(&p, &s, x.str("nonce"), x.str("device")), &k) && !equal(&p, &k));
        }
        for x in e.list("names") {
            assert_eq!(same_name(x.str("a")) == same_name(x.str("b")), x.yes("same"), "{}", x.str("a"));
        }
        assert_eq!([unhex("0g"), unhex("abc"), unhex("+1"), unhex("é1")], [None, None, None, None]);
    }
}
