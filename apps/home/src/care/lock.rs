//! A copy that leaves the house has a password: Argon2id makes the key, ChaCha20-Poly1305 locks one piece after the other, so that a file of any size needs little memory.
//! `mark, salt, memory, rounds, lanes`, then the pieces. The number of a piece and whether it is the last are in its nonce: none can be left out, moved or cut off.

use crate::keep::random;
use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use std::io::{self, Read, Write};
use unicode_normalization::UnicodeNormalization;

pub const MARK: &[u8] = b"LectusPlay locked copy 1\n";
pub const SHORT: usize = 8;
const PIECE: usize = 64 << 10;
const TAG: usize = 16;
const HEAD: usize = MARK.len() + 16 + 12;
/// 64 MB, three times: well under a second on most computers, and much work for whoever tries many passwords.
const COST: [u32; 3] = [64 << 10, 3, 1];

/// The key for one file; the password itself is not kept.
pub struct Lock {
    head: [u8; HEAD],
    key: [u8; 32],
}

fn key(password: &str, salt: &[u8], [memory, rounds, lanes]: [u32; 3]) -> Option<[u8; 32]> {
    let mut k = [0; 32];
    let p = Params::new(memory, rounds, lanes, Some(32)).ok()?;
    Argon2::new(Algorithm::Argon2id, Version::V0x13, p).hash_password_into(password.nfc().collect::<String>().as_bytes(), salt, &mut k).ok()?;
    Some(k)
}
fn nonce(n: u32, last: bool) -> Nonce {
    let mut b = [0; 12];
    b[7..11].copy_from_slice(&n.to_be_bytes());
    b[11] = last as u8;
    b.into()
}
/// As many bytes as there are, up to the size of `b`.
fn fill(r: &mut dyn Read, b: &mut [u8]) -> io::Result<usize> {
    let mut n = 0;
    while n < b.len() {
        match r.read(&mut b[n..]) {
            Ok(0) => break,
            Ok(x) => n += x,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(n)
}

impl Lock {
    pub fn new(password: &str) -> Option<Lock> {
        let salt = random::<16>();
        let mut head = [0; HEAD];
        let words: Vec<u8> = [MARK, &salt[..], &COST.map(u32::to_le_bytes).concat()].concat();
        head.copy_from_slice(&words);
        Some(Lock { head, key: key(password, &salt, COST)? })
    }
    /// How long so many bytes are when they are locked.
    pub fn size(plain: u64) -> u64 {
        HEAD as u64 + plain + plain.div_ceil(PIECE as u64).max(1) * TAG as u64
    }
    pub fn lock(&self, from: &mut dyn Read, to: &mut dyn Write) -> io::Result<()> {
        let c = ChaCha20Poly1305::new(Key::from_slice(&self.key));
        to.write_all(&self.head)?;
        let (mut now, mut next) = (vec![0; PIECE], vec![0; PIECE]);
        let mut n = fill(from, &mut now)?;
        for i in 0u32.. {
            // Whether it is the last is only known when nothing comes behind it.
            let after = if n == PIECE { fill(from, &mut next)? } else { 0 };
            let b = c.encrypt(&nonce(i, after == 0), Payload { msg: &now[..n], aad: &self.head }).map_err(|_| io::Error::other("cannot be locked"))?;
            to.write_all(&b)?;
            if after == 0 {
                return Ok(());
            }
            std::mem::swap(&mut now, &mut next);
            n = after;
        }
        Err(io::Error::other("too large"))
    }
}

#[derive(Debug, PartialEq)]
pub enum No {
    Password,
    Broken,
    Disk(String),
}

pub fn open(password: &str, from: &mut dyn Read, to: &mut dyn Write) -> Result<(), No> {
    let disk = |e: io::Error| No::Disk(e.to_string());
    let mut head = [0; HEAD];
    if fill(from, &mut head).map_err(disk)? < HEAD || !head.starts_with(MARK) {
        return Err(No::Broken);
    }
    let salt = &head[MARK.len()..MARK.len() + 16];
    let word = |i: usize| u32::from_le_bytes(head[MARK.len() + 16 + 4 * i..][..4].try_into().unwrap_or_default());
    let cost = [word(0), word(1), word(2)];
    // Nobody makes this computer work for hours.
    if cost[0] > 256 << 10 || cost[1] > 10 || cost[2] > 4 {
        return Err(No::Broken);
    }
    let c = ChaCha20Poly1305::new(Key::from_slice(&key(password, salt, cost).ok_or(No::Broken)?));
    let (mut now, mut next) = (vec![0; PIECE + TAG], vec![0; PIECE + TAG]);
    let mut n = fill(from, &mut now).map_err(disk)?;
    for i in 0u32.. {
        let after = if n == now.len() { fill(from, &mut next).map_err(disk)? } else { 0 };
        let b = c.decrypt(&nonce(i, after == 0), Payload { msg: &now[..n], aad: &head });
        // Of one that was cut off early the first piece is wrong, too, but then it is short.
        let b = b.map_err(|_| if i == 0 && c.decrypt(&nonce(0, after != 0), Payload { msg: &now[..n], aad: &head }).is_err() { No::Password } else { No::Broken })?;
        to.write_all(&b).map_err(disk)?;
        if after == 0 {
            return Ok(());
        }
        std::mem::swap(&mut now, &mut next);
        n = after;
    }
    Err(No::Broken)
}

/// A small thing that is in memory: the backup of an app. None when the password is too short.
pub fn locked(password: &str, plain: &[u8]) -> Option<Vec<u8>> {
    if password.chars().count() < SHORT {
        return None;
    }
    let mut to = vec![];
    Lock::new(password)?.lock(&mut &plain[..], &mut to).ok()?;
    Some(to)
}
/// The other way. None for a wrong password, and for a file that is damaged.
pub fn opened(password: &str, file: &[u8]) -> Option<Vec<u8>> {
    let mut to = vec![];
    open(password, &mut &file[..], &mut to).ok()?;
    Some(to)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn in_memory() {
        assert!(locked("short", b"x").is_none());
        let l = locked("eight letters", b"all of it").unwrap();
        assert!(l.starts_with(MARK) && !l.windows(3).any(|w| w == b"all"));
        assert_eq!(opened("eight letters", &l).unwrap(), b"all of it");
        assert!(opened("other letters", &l).is_none() && opened("eight letters", &l[..l.len() - 1]).is_none());
    }
    #[test]
    fn there_and_back() {
        for size in [0, 1, PIECE - 1, PIECE, PIECE + 1, 3 * PIECE] {
            let plain: Vec<u8> = (0..size).map(|i| (i * 7 % 251) as u8).collect();
            let l = Lock::new("Cafe\u{301} at night").unwrap();
            let mut b = vec![];
            l.lock(&mut &plain[..], &mut b).unwrap();
            assert_eq!(b.len() as u64, Lock::size(size as u64));
            let open = |p: &str, b: &[u8]| {
                let mut o = vec![];
                open(p, &mut &b[..], &mut o).map(|()| o)
            };
            assert!(open("Caf\u{e9} at night", &b).is_ok_and(|o| o == plain), "{size}");
            if size == 1 || size == 3 * PIECE {
                assert_eq!(open("Cafe at night", &b), Err(No::Password));
                // Changed, cut off between two pieces, or with one of them twice.
                let mut x = b.clone();
                *x.last_mut().unwrap() ^= 1;
                assert!(open("Caf\u{e9} at night", &x).is_err() && open("Caf\u{e9} at night", &b[..b.len() / 2]).is_err() && open("", b"").is_err());
            }
            if size == 3 * PIECE {
                let p = PIECE + TAG;
                assert_eq!(open("Caf\u{e9} at night", &b[..HEAD + 2 * p]), Err(No::Broken));
                assert_eq!(open("Caf\u{e9} at night", &[&b[..HEAD + p], &b[HEAD..]].concat()), Err(No::Broken));
            }
        }
    }
}
