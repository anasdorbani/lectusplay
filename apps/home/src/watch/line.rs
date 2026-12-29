//! The line between the web app and Home: the little of WebSocket (RFC 6455) that is needed.

use std::io::{self, ErrorKind, Read, Write};
use std::net::TcpStream;

const MOST: usize = 4 << 20;

pub enum Frame {
    Text(String),
    Ping(Vec<u8>),
    Other,
    End,
}

/// What a browser wants to hear before it believes that this is one.
pub fn accept(key: &str) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let h = sha1(format!("{key}258EAFA5-E914-47DA-95CA-C5AB0DC85B11").as_bytes());
    let mut o = String::new();
    for c in h.chunks(3) {
        let n = c.iter().fold(0u32, |n, b| n << 8 | *b as u32) << (8 * (3 - c.len()));
        (0..4).for_each(|i| o.push(if i <= c.len() { ABC[(n >> (18 - 6 * i)) as usize & 63] as char } else { '=' }));
    }
    o
}

/// Only for that: the protocol asks for it, and nothing is kept safe by it.
fn sha1(m: &[u8]) -> [u8; 20] {
    let mut h = [0x67452301u32, 0xefcdab89, 0x98badcfe, 0x10325476, 0xc3d2e1f0];
    let mut b = m.to_vec();
    b.push(0x80);
    while b.len() % 64 != 56 {
        b.push(0);
    }
    b.extend((m.len() as u64 * 8).to_be_bytes());
    for c in b.chunks(64) {
        let mut w = [0u32; 80];
        c.chunks(4).enumerate().for_each(|(i, x)| w[i] = u32::from_be_bytes([x[0], x[1], x[2], x[3]]));
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let mut v = h;
        for (i, w) in w.iter().enumerate() {
            let (f, k) = match i / 20 {
                0 => (v[1] & v[2] | !v[1] & v[3], 0x5a827999),
                1 => (v[1] ^ v[2] ^ v[3], 0x6ed9eba1),
                2 => (v[1] & v[2] | v[1] & v[3] | v[2] & v[3], 0x8f1bbcdc),
                _ => (v[1] ^ v[2] ^ v[3], 0xca62c1d6u32),
            };
            let t = v[0].rotate_left(5).wrapping_add(f).wrapping_add(v[4]).wrapping_add(k).wrapping_add(*w);
            v = [t, v[0], v[1].rotate_left(30), v[2], v[3]];
        }
        h.iter_mut().zip(v).for_each(|(h, v)| *h = h.wrapping_add(v));
    }
    let mut o = [0; 20];
    h.iter().enumerate().for_each(|(i, x)| o[i * 4..i * 4 + 4].copy_from_slice(&x.to_be_bytes()));
    o
}

/// One whole message; what a browser sends is always masked.
pub fn read(s: &mut impl Read) -> io::Result<Frame> {
    let mut all: Vec<u8> = vec![];
    loop {
        let mut h = [0; 2];
        s.read_exact(&mut h)?;
        let (last, sort, mut n) = (h[0] & 0x80 != 0, h[0] & 15, (h[1] & 127) as u64);
        if h[1] & 0x80 == 0 {
            return Err(ErrorKind::InvalidData.into());
        }
        if n == 126 {
            let mut b = [0; 2];
            s.read_exact(&mut b)?;
            n = u16::from_be_bytes(b) as u64;
        } else if n == 127 {
            let mut b = [0; 8];
            s.read_exact(&mut b)?;
            n = u64::from_be_bytes(b);
        }
        if n > (MOST - all.len()) as u64 || sort >= 8 && n > 125 {
            return Err(ErrorKind::InvalidData.into());
        }
        let mut mask = [0; 4];
        s.read_exact(&mut mask)?;
        let mut b = vec![0; n as usize];
        s.read_exact(&mut b)?;
        b.iter_mut().enumerate().for_each(|(i, x)| *x ^= mask[i % 4]);
        match sort {
            // These may come between the parts of another one; the browser of today does not send any.
            9 => return Ok(Frame::Ping(b)),
            10 => return Ok(Frame::Other),
            8 => return Ok(Frame::End),
            0 | 1 => all.extend(b),
            _ => return Err(ErrorKind::InvalidData.into()),
        }
        if last {
            return String::from_utf8(all).map(Frame::Text).map_err(|_| ErrorKind::InvalidData.into());
        }
    }
}

/// `sort`: 1 a text, 8 the end, 9 "are you there", 10 "yes".
pub fn write(s: &mut TcpStream, sort: u8, b: &[u8]) -> io::Result<()> {
    let mut o = Vec::with_capacity(b.len() + 10);
    o.push(0x80 | sort);
    match b.len() {
        n if n < 126 => o.push(n as u8),
        n if n < 65536 => {
            o.push(126);
            o.extend((n as u16).to_be_bytes());
        }
        n => {
            o.push(127);
            o.extend((n as u64).to_be_bytes());
        }
    }
    o.extend(b);
    s.write_all(&o)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_the_rules_say() {
        let hex = |b: [u8; 20]| crate::keep::hex(&b);
        assert_eq!(hex(sha1(b"")), "da39a3ee5e6b4b0d3255bfef95601890afd80709");
        assert_eq!(hex(sha1(b"abc")), "a9993e364706816aba3e25717850c26c9cd0d89d");
        assert_eq!(hex(sha1(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq")), "84983e441c3bd26ebaae4aa1f95129e5e54670f1");
        for n in [54, 55, 56, 57, 62, 63, 64, 65, 119, 120, 128] {
            sha1(&vec![b'a'; n]);
        }
        assert_eq!(accept("dGhlIHNhbXBsZSBub25jZQ=="), "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=");
        // "Hello", masked, in one and in two parts.
        let one: &[u8] = &[0x81, 0x85, 0x37, 0xfa, 0x21, 0x3d, 0x7f, 0x9f, 0x4d, 0x51, 0x58];
        assert!(matches!(read(&mut &one[..]).unwrap(), Frame::Text(t) if t == "Hello"));
        let two: &[u8] = &[0x01, 0x81, 0, 0, 0, 0, b'H', 0x80, 0x81, 0, 0, 0, 0, b'i'];
        assert!(matches!(read(&mut &two[..]).unwrap(), Frame::Text(t) if t == "Hi"));
        // Not masked, or too long.
        assert!(read(&mut &[0x81, 1, b'a'][..]).is_err());
        assert!(read(&mut &[0x81, 0xff, 0, 0, 0, 0, 0xff, 0, 0, 0, 0, 0, 0, 0][..]).is_err());
    }
}
