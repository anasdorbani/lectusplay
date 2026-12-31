//! Channels that come as a list of short pieces: reads the lists, and unlocks pieces whose key the service gives to everybody who may watch. What is protected in any other way is not recorded.

use aes::cipher::{BlockDecrypt, KeyInit, generic_array::GenericArray};
use lectusplay_core::joined;

#[derive(Clone, Debug, PartialEq)]
pub struct Key {
    pub url: String,
    pub iv: Option<[u8; 16]>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub seq: u64,
    pub url: String,
    pub seconds: f64,
    pub key: Option<Key>,
    /// "bytes=0-99", or "" for the whole file.
    pub range: String,
    /// Another clock begins here.
    pub fresh: bool,
    /// What a piece of an MP4 needs in front, once.
    pub map: Option<(String, String)>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Playlist {
    /// Leads to another one: the best there is.
    Master(String),
    Pieces {
        target: f64,
        list: Vec<Piece>,
        /// Nothing more comes.
        over: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum No {
    Protected,
    /// The sound is in lists of its own.
    Apart,
    Strange,
}

/// `BANDWIDTH=1,CODECS="a,b"` one by one.
fn marks(s: &str) -> Vec<(&str, &str)> {
    let (mut l, mut r) = (vec![], s);
    while let Some((k, v)) = r.split_once('=') {
        let (v, next) = match v.strip_prefix('"') {
            Some(q) => q.split_once('"').map_or((q, ""), |(v, n)| (v, n.strip_prefix(',').unwrap_or(n))),
            None => v.split_once(',').unwrap_or((v, "")),
        };
        l.push((k.trim(), v.trim()));
        r = next;
    }
    l
}
fn mark<'a>(l: &[(&str, &'a str)], k: &str) -> Option<&'a str> {
    l.iter().find(|x| x.0 == k).map(|x| x.1)
}

fn hex(s: &str) -> Option<[u8; 16]> {
    let s = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X"))?;
    Some(u128::from_str_radix(s, 16).ok()?.to_be_bytes())
}

pub fn read(url: &str, text: &str) -> Result<Playlist, No> {
    let text = text.trim_start_matches('\u{feff}').trim_start();
    if !text.starts_with("#EXTM3U") {
        return Err(No::Strange);
    }
    if text.contains("#EXT-X-STREAM-INF") {
        return master(url, text);
    }
    let (mut target, mut seq, mut over) = (6., 0, false);
    let (mut seconds, mut fresh, mut range) = (0., false, String::new());
    let (mut key, mut map): (Option<Key>, _) = (None, None);
    let mut behind = 0;
    let mut l = vec![];
    // "100@200", or "100" behind the last one.
    let mut bytes = |v: &str| {
        let (n, at) = v.split_once('@').map_or((v, None), |(n, a)| (n, a.trim().parse::<u64>().ok()));
        let (n, at) = (n.trim().parse::<u64>().ok().filter(|n| *n > 0)?, at.unwrap_or(behind));
        behind = at.saturating_add(n);
        Some(format!("bytes={at}-{}", behind - 1))
    };
    for line in text.lines().map(str::trim).filter(|x| !x.is_empty()) {
        if let Some(v) = line.strip_prefix("#EXT-X-TARGETDURATION:") {
            target = v.trim().parse::<f64>().ok().filter(|x| x.is_finite()).unwrap_or(6.).clamp(0.5, 60.);
        } else if let Some(v) = line.strip_prefix("#EXT-X-MEDIA-SEQUENCE:") {
            seq = v.trim().parse().unwrap_or(0);
        } else if let Some(v) = line.strip_prefix("#EXTINF:") {
            seconds = v.split(',').next().and_then(|x| x.trim().parse::<f64>().ok()).filter(|x| x.is_finite() && *x >= 0.).unwrap_or(0.);
        } else if line == "#EXT-X-DISCONTINUITY" {
            fresh = true;
        } else if line == "#EXT-X-ENDLIST" {
            over = true;
        } else if let Some(v) = line.strip_prefix("#EXT-X-BYTERANGE:") {
            range = bytes(v).ok_or(No::Strange)?;
        } else if let Some(v) = line.strip_prefix("#EXT-X-MAP:") {
            let m = marks(v);
            let r = mark(&m, "BYTERANGE").map(|v| bytes(v).ok_or(No::Strange)).transpose()?.unwrap_or_default();
            map = Some((mark(&m, "URI").and_then(|u| joined(url, u)).ok_or(No::Strange)?, r));
        } else if let Some(v) = line.strip_prefix("#EXT-X-KEY:") {
            let m = marks(v);
            key = match mark(&m, "METHOD") {
                None | Some("NONE") => None,
                Some("AES-128") if mark(&m, "KEYFORMAT").is_none_or(|f| f == "identity") => {
                    let at = mark(&m, "URI").and_then(|u| joined(url, u)).filter(|u| u.starts_with("http")).ok_or(No::Protected)?;
                    Some(Key { url: at, iv: mark(&m, "IV").map(|v| hex(v).ok_or(No::Strange)).transpose()? })
                }
                _ => return Err(No::Protected),
            };
        } else if !line.starts_with('#') {
            l.push(Piece {
                seq,
                url: joined(url, line).ok_or(No::Strange)?,
                seconds: if seconds > 0. { seconds } else { target },
                key: key.clone(),
                range: std::mem::take(&mut range),
                fresh: std::mem::take(&mut fresh),
                map: map.clone(),
            });
            seq = seq.saturating_add(1);
            seconds = 0.;
        }
    }
    Ok(Playlist::Pieces { target, list: l, over })
}

fn master(url: &str, text: &str) -> Result<Playlist, No> {
    // Groups of sound that have lists of their own.
    let apart: Vec<&str> = text
        .lines()
        .filter_map(|l| l.trim().strip_prefix("#EXT-X-MEDIA:"))
        .map(marks)
        .filter(|m| mark(m, "TYPE") == Some("AUDIO") && mark(m, "URI").is_some())
        .filter_map(|m| mark(&m, "GROUP-ID"))
        .collect();
    let mut l = text.lines().map(str::trim).filter(|x| !x.is_empty());
    let (mut best, mut silent) = (None, false);
    while let Some(x) = l.next() {
        let Some(v) = x.strip_prefix("#EXT-X-STREAM-INF:") else { continue };
        let Some(to) = l.by_ref().find(|x| !x.starts_with('#')) else { break };
        let m = marks(v);
        if mark(&m, "AUDIO").is_some_and(|g| apart.contains(&g)) {
            silent = true;
            continue;
        }
        let rate = mark(&m, "BANDWIDTH").and_then(|b| b.parse::<u64>().ok()).unwrap_or(0);
        if best.as_ref().is_none_or(|b: &(u64, &str)| rate > b.0) {
            best = Some((rate, to));
        }
    }
    let (_, to) = best.ok_or(if silent { No::Apart } else { No::Strange })?;
    joined(url, to).map(Playlist::Master).ok_or(No::Strange)
}

/// AES-128 in CBC with the usual filling at the end.
pub fn open(key: &[u8; 16], iv: &[u8; 16], b: &mut Vec<u8>) -> bool {
    if b.is_empty() || !b.len().is_multiple_of(16) {
        return false;
    }
    let c = aes::Aes128::new(GenericArray::from_slice(key));
    let mut before = *iv;
    for x in b.as_chunks_mut::<16>().0 {
        let was = *x;
        c.decrypt_block(GenericArray::from_mut_slice(x));
        x.iter_mut().zip(before).for_each(|(a, b)| *a ^= b);
        before = was;
    }
    let n = b.last().copied().unwrap_or(0) as usize;
    if n == 0 || n > 16 || b[b.len() - n..].iter().any(|x| *x as usize != n) {
        return false;
    }
    b.truncate(b.len() - n);
    true
}

pub fn iv_of(p: &Piece) -> [u8; 16] {
    p.key.as_ref().and_then(|k| k.iv).unwrap_or((p.seq as u128).to_be_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists() {
        let m = "#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=600000,CODECS=\"avc1,mp4a\"\nlow.m3u8\n#EXT-X-STREAM-INF:BANDWIDTH=1800000\n\nhigh/x.m3u8?a=1\n";
        assert_eq!(read("http://tv.example/a/b.m3u8", m), Ok(Playlist::Master("http://tv.example/a/high/x.m3u8?a=1".into())));
        let p = "#EXTM3U\n#EXT-X-TARGETDURATION:4\n#EXT-X-MEDIA-SEQUENCE:7\n#EXT-X-KEY:METHOD=AES-128,URI=\"k?x=1,2\",IV=0x01\n#EXTINF:3.5,\n7.ts\n#EXT-X-DISCONTINUITY\n#EXT-X-KEY:METHOD=NONE\n#EXTINF:4\n#EXT-X-BYTERANGE:100@50\n/8.ts\n#EXT-X-BYTERANGE:10\n/8.ts\n#EXT-X-ENDLIST";
        let Ok(Playlist::Pieces { target, list, over }) = read("http://tv.example/a/b.m3u8", p) else { panic!() };
        assert_eq!((target, list.len(), over), (4., 3, true));
        assert_eq!((list[0].seq, list[0].url.as_str(), list[0].seconds), (7, "http://tv.example/a/7.ts", 3.5));
        let k = list[0].key.as_ref().unwrap();
        assert_eq!((k.url.as_str(), k.iv.unwrap()[15], iv_of(&list[1])[15]), ("http://tv.example/a/k?x=1,2", 1, 8));
        assert!(list[1].fresh && list[1].key.is_none());
        assert_eq!((list[1].range.as_str(), list[2].range.as_str()), ("bytes=50-149", "bytes=150-159"));
    }

    #[test]
    fn what_is_not_recorded() {
        let of = |x: &str| read("http://tv.example/", &format!("#EXTM3U\n{x}\n#EXTINF:4,\na.ts"));
        for k in ["#EXT-X-KEY:METHOD=SAMPLE-AES,URI=\"skd://x\"", "#EXT-X-KEY:METHOD=AES-128,URI=\"k\",KEYFORMAT=\"com.example.drm\"", "#EXT-X-KEY:METHOD=AES-128", "#EXT-X-KEY:METHOD=SAMPLE-AES-CTR"]
        {
            assert_eq!(of(k), Err(No::Protected), "{k}");
        }
        assert_eq!(read("http://tv.example/", "<html>"), Err(No::Strange));
        let m = "#EXTM3U\n#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"a\",URI=\"a.m3u8\"\n#EXT-X-STREAM-INF:BANDWIDTH=9,AUDIO=\"a\"\nv.m3u8\n";
        assert_eq!(read("http://tv.example/", m), Err(No::Apart));
        assert!(matches!(read("http://tv.example/", &format!("{m}#EXT-X-STREAM-INF:BANDWIDTH=2\nw.m3u8")), Ok(Playlist::Master(u)) if u.ends_with("w.m3u8")));
        for odd in ["#EXT-X-BYTERANGE:x", "#EXT-X-MAP:URI=", "#EXT-X-KEY:METHOD=AES-128,URI=\"k\",IV=9", "#EXTINF:nan,", "#EXT-X-TARGETDURATION:inf", "#EXT-X-MEDIA-SEQUENCE:18446744073709551615"] {
            let _ = of(odd);
        }
    }

    #[test]
    fn unlocking() {
        // From NIST SP 800-38A, F.2.2, with a last block of filling.
        let bytes = |s: &str| u128::from_str_radix(s, 16).unwrap().to_be_bytes();
        let (key, iv) = (bytes("2b7e151628aed2a6abf7158809cf4f3c"), bytes("000102030405060708090a0b0c0d0e0f"));
        let mut b = [bytes("7649abac8119b246cee98e9b12e9197d"), bytes("5086cb9b507219ee95db113a917678b2")].concat();
        assert!(!open(&key, &iv, &mut b.clone()), "no filling");
        let c = aes::Aes128::new(GenericArray::from_slice(&key));
        let mut last: [u8; 16] = b[16..].try_into().unwrap();
        last.iter_mut().for_each(|x| *x ^= 16);
        let mut last = *GenericArray::from_slice(&last);
        aes::cipher::BlockEncrypt::encrypt_block(&c, &mut last);
        b.extend(last);
        assert!(open(&key, &iv, &mut b));
        assert_eq!(b, [bytes("6bc1bee22e409f96e93d7e117393172a"), bytes("ae2d8a571e03ac9c9eb76fac45af8e51")].concat());
        assert!(!open(&key, &iv, &mut vec![1; 15]) && !open(&key, &iv, &mut vec![]));
    }
}
