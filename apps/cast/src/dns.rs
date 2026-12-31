//! Questions and answers of mDNS (RFC 6762), as far as finding a screen needs them.

use std::net::Ipv4Addr;

pub const PTR: u16 = 12;
pub const TXT: u16 = 16;
pub const SRV: u16 = 33;
pub const A: u16 = 1;

#[derive(Clone, Debug, PartialEq)]
pub enum Said {
    Ptr(String),
    Srv(u16, String),
    Txt(Vec<(String, String)>),
    A(Ipv4Addr),
}

/// "Who is ...?", answered to whoever asks and not to all.
pub fn question(l: &[(&str, u16)]) -> Vec<u8> {
    let mut b = vec![0, 0, 0, 0, 0, l.len() as u8, 0, 0, 0, 0, 0, 0];
    for (name, what) in l {
        put_name(&mut b, name);
        b.extend(what.to_be_bytes());
        b.extend([0x80, 1]);
    }
    b
}
/// A dot that belongs to a name is written `\.`.
pub fn put_name(b: &mut Vec<u8>, name: &str) {
    let mut part = vec![];
    let end = |b: &mut Vec<u8>, part: &mut Vec<u8>| {
        part.truncate(63);
        if !part.is_empty() {
            b.push(part.len() as u8);
            b.append(part);
        }
    };
    let mut c = name.bytes();
    while let Some(x) = c.next() {
        match x {
            b'\\' => part.extend(c.next()),
            b'.' => end(b, &mut part),
            x => part.push(x),
        }
    }
    end(b, &mut part);
    b.push(0);
}

/// All that an answer says: names, and what they are.
pub fn answers(b: &[u8]) -> Option<Vec<(String, Said)>> {
    let two = |i: usize| Some(u16::from_be_bytes([*b.get(i)?, *b.get(i + 1)?]));
    if two(2)? & 0x8000 == 0 {
        return None;
    }
    let mut at = 12;
    for _ in 0..two(4)? {
        at = name(b, at)?.1 + 4;
    }
    let mut l = vec![];
    for _ in 0..two(6)? as u32 + two(8)? as u32 + two(10)? as u32 {
        // What came until here still counts.
        let Some((n, i)) = name(b, at) else { break };
        let (Some(what), Some(len)) = (two(i), two(i + 8)) else { break };
        let from = i + 10;
        let Some(d) = b.get(from..from + len as usize) else { break };
        at = from + d.len();
        let said = match what {
            PTR => name(b, from).map(|x| Said::Ptr(x.0)),
            SRV if d.len() > 6 => name(b, from + 6).map(|x| Said::Srv(u16::from_be_bytes([d[4], d[5]]), x.0)),
            TXT => Some(Said::Txt(words(d))),
            A if d.len() == 4 => Some(Said::A(Ipv4Addr::new(d[0], d[1], d[2], d[3]))),
            _ => None,
        };
        l.extend(said.map(|s| (n, s)));
    }
    Some(l)
}

fn words(mut d: &[u8]) -> Vec<(String, String)> {
    let mut l = vec![];
    while let [n, r @ ..] = d {
        let n = (*n as usize).min(r.len());
        let t = String::from_utf8_lossy(&r[..n]).into_owned();
        if let Some((k, v)) = t.split_once('=') {
            l.push((k.to_ascii_lowercase(), v.to_string()));
        }
        d = &r[n..];
    }
    l
}

/// A name, and where it ends. Names point back into the packet to be short.
fn name(b: &[u8], mut at: usize) -> Option<(String, usize)> {
    let (mut o, mut end) = (String::new(), None);
    // More steps than this are a circle.
    for _ in 0..128 {
        let n = *b.get(at)? as usize;
        match n {
            0 => return Some((o, end.unwrap_or(at + 1))),
            1..=63 => {
                if !o.is_empty() {
                    o.push('.');
                }
                o += &String::from_utf8_lossy(b.get(at + 1..at + 1 + n)?).replace('\\', "\\\\").replace('.', "\\.");
                at += 1 + n;
            }
            192.. => {
                end.get_or_insert(at + 2);
                at = (n & 63) << 8 | *b.get(at + 1)? as usize;
            }
            _ => return None,
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_circles() {
        let q = question(&[("_googlecast._tcp.local", PTR), ("Kitchen v1\\.0._x._tcp.local", SRV)]);
        assert_eq!(name(&q, 12), Some(("_googlecast._tcp.local".into(), 36)));
        assert_eq!(name(&q, 40).unwrap().0, "Kitchen v1\\.0._x._tcp.local");
        assert_eq!(answers(&q), None, "a question is no answer");
        assert_eq!(name(&[0xc0, 0], 0), None);
        let mut a = vec![0, 0, 0x84, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, b'x', 0, 0, 16, 0, 1, 0, 0, 0, 9, 0, 12];
        a.extend(b"\x03A=b\x05c=d=e\x20");
        a.push(b'z');
        assert_eq!(answers(&a).unwrap(), [("x".into(), Said::Txt(vec![("a".into(), "b".into()), ("c".into(), "d=e".into())]))]);
        for n in 0..a.len() {
            answers(&a[..n]);
            let mut b = a.clone();
            for x in [0, 0x3f, 0x80, 0xc0, 0xff] {
                b[n] = x;
                answers(&b);
            }
        }
    }
}
