//! The packets of a Chromecast (CASTV2): a length, and a small protobuf with a text in it.

use std::io;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Message {
    pub from: String,
    pub to: String,
    pub space: String,
    pub text: String,
}

/// Far more than its packets have, which are at most 64 KB.
const MOST: usize = 1 << 20;

fn number(b: &mut Vec<u8>, mut n: u64) {
    while n > 127 {
        b.push(n as u8 | 128);
        n >>= 7;
    }
    b.push(n as u8);
}

impl Message {
    pub fn pack(&self) -> Vec<u8> {
        // Field 1: the version, 0. Field 5: a text, 0.
        let mut b = vec![8, 0];
        for (n, s) in [(2, &self.from), (3, &self.to), (4, &self.space), (6, &self.text)] {
            if n == 6 {
                b.extend([5 << 3, 0]);
            }
            b.push(n << 3 | 2);
            number(&mut b, s.len() as u64);
            b.extend(s.as_bytes());
        }
        [&(b.len() as u32).to_be_bytes()[..], &b].concat()
    }

    /// Takes the next one out of what came, once all of it is there.
    pub fn take(b: &mut Vec<u8>) -> io::Result<Option<Message>> {
        let bad = || io::Error::new(io::ErrorKind::InvalidData, "a strange packet");
        let Some(n) = b.first_chunk::<4>().map(|n| u32::from_be_bytes(*n) as usize) else { return Ok(None) };
        if n > MOST {
            return Err(bad());
        }
        if b.len() < n + 4 {
            return Ok(None);
        }
        let p: Vec<u8> = b.drain(..n + 4).skip(4).collect();
        Message::read(&p).map(Some).ok_or_else(bad)
    }

    fn read(mut b: &[u8]) -> Option<Message> {
        fn number(b: &mut &[u8]) -> Option<u64> {
            let mut n = 0u64;
            for i in 0..10 {
                let (x, r) = b.split_first()?;
                *b = r;
                n |= ((x & 127) as u64).checked_shl(i * 7)?;
                if x & 128 == 0 {
                    return Some(n);
                }
            }
            None
        }
        let mut m = Message::default();
        while !b.is_empty() {
            let k = number(&mut b)?;
            let d: &[u8] = match k & 7 {
                0 => {
                    number(&mut b)?;
                    continue;
                }
                1 | 5 => {
                    b = b.get(if k & 7 == 1 { 8 } else { 4 }..)?;
                    continue;
                }
                2 => {
                    let n = usize::try_from(number(&mut b)?).ok()?;
                    let d = b.get(..n)?;
                    b = &b[n..];
                    d
                }
                _ => return None,
            };
            let to = match k >> 3 {
                2 => &mut m.from,
                3 => &mut m.to,
                4 => &mut m.space,
                6 => &mut m.text,
                _ => continue,
            };
            *to = String::from_utf8_lossy(d).into_owned();
        }
        Some(m)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_and_back() {
        let m = Message { from: "sender-0".into(), to: "receiver-0".into(), space: "urn:x".into(), text: "é".repeat(300) };
        let p = m.pack();
        let mut b = [p.clone(), p.clone()].concat();
        assert_eq!((Message::take(&mut b).unwrap(), b.len()), (Some(m.clone()), p.len()));
        for n in 0..p.len() {
            assert_eq!(Message::take(&mut p[..n].to_vec()).unwrap(), None);
            let mut x = p.clone();
            x[n] ^= 0xff;
            let _ = Message::take(&mut x);
        }
        // As the documentation of the format has it.
        assert_eq!(Message { from: "a".into(), to: "b".into(), space: "c".into(), text: "d".into() }.pack(), b"\0\0\0\x10\x08\0\x12\x01a\x1a\x01b\x22\x01c\x28\0\x32\x01d");
        assert!(Message::take(&mut vec![255; 9]).is_err());
    }
}
