//! Channels that come only as lists of pieces, for screens that know no lists or not what is in them: ffmpeg goes from piece to piece. All addresses it gets are Home's, so it asks nobody else.

use super::inside::{self, Inside, Look};
use super::stream::{Less, Ticket, end_of, guard, on, sorry};
use super::{Ask, Watch, held, say};
use crate::keep::{hex, random};
use lectusplay_library::convert::{Can, Live};
use lectusplay_lists::core::{Cancel, joined, pass};
use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

/// So much of a channel says what it is and lets the computer try what it can do with it.
pub const BEGIN: usize = 3 << 19;
const WAIT: Duration = Duration::from_secs(3);

/// Whether this address names a list.
pub fn is_list(url: &str) -> bool {
    matches!(end_of(url).as_str(), "m3u8" | "m3u")
}

/// A new way for ffmpeg to what is behind this ticket.
pub fn way(w: &Watch, id: &str, port: u16, list: bool) -> PathBuf {
    let key = hex(&random::<16>());
    {
        let tickets = held(&w.tickets);
        let mut ways = held(&w.own_ways);
        ways.retain(|_, (of, _)| tickets.contains_key(of));
        ways.insert(key.clone(), (id.to_string(), Cancel::new()));
    }
    format!("http://127.0.0.1:{port}/web/f/{key}{}", if list { "/list.m3u8" } else { "" }).into()
}

/// What ffmpeg asks on its way through a list: `list.m3u8`, or `u/<sealed>.ts`.
pub fn give(s: &mut TcpStream, w: &Watch, a: &Ask, t: &Ticket, key: &str, rest: &str, with: bool) -> io::Result<()> {
    let first = rest == "list.m3u8";
    let url = match rest.strip_prefix("u/") {
        Some(p) => w.seal.open(key, p.split('.').next().unwrap_or("")),
        None => first.then_some(t.url.clone()),
    };
    let Some(url) = url else { return sorry(s, 404, "path") };
    *held(&t.used) = Instant::now();
    t.open.fetch_add(1, Ordering::SeqCst);
    let _less = Less(&t.open);
    let Ok(mut p) = pass(&url, &t.agent, &t.headers, &a.range, &guard(w, t), &Cancel::new()) else { return sorry(s, 502, "stream") };
    t.said.store(p.code, Ordering::Relaxed);
    if !matches!(p.code, 200 | 206) {
        return sorry(s, if (400..600).contains(&p.code) { p.code } else { 502 }, "stream");
    }
    // Whatever it says it is: a list goes to ffmpeg only with addresses of Home.
    let mut b = vec![];
    (&mut p).take(16).read_to_end(&mut b)?;
    let from = p.url.clone();
    let list = text_of(&b).trim_start().starts_with("#EXTM3U");
    if first && !list {
        return sorry(s, 502, "stream");
    }
    if list {
        (&mut p).take(8 << 20).read_to_end(&mut b)?;
        let l = best(&text_of(&b));
        let to = |u: &str, end: &str| joined(&from, u).filter(|u| u.starts_with("http")).map(|u| format!("/web/f/{key}/u/{}.{end}", w.seal.close(key, &u)));
        return say(s, 200, "application/vnd.apple.mpegurl", "Cache-Control: no-store\r\n", &rewritten(&l, &to), with);
    }
    let long = p.head("content-length").parse::<u64>().map_or(String::new(), |n| format!("Content-Length: {n}\r\n"));
    let part = Some(p.head("content-range")).filter(|r| p.code == 206 && r.bytes().all(|b| b.is_ascii_graphic() || b == b' ')).map_or(String::new(), |r| format!("Content-Range: {r}\r\n"));
    s.write_all(format!("HTTP/1.1 {}\r\nContent-Type: application/octet-stream\r\n{long}{part}Connection: close\r\n\r\n", if p.code == 206 { "206 Partial Content" } else { "200 OK" }).as_bytes())?;
    if !with {
        return Ok(());
    }
    s.write_all(&b)?;
    on(s, p, true)
}
fn text_of(b: &[u8]) -> String {
    String::from_utf8_lossy(b.strip_prefix(b"\xef\xbb\xbf").unwrap_or(b)).into_owned()
}

/// Of a list of sizes only the best that a TV shows, with its sounds. Others stay as they are.
pub fn best(text: &str) -> String {
    let l: Vec<&str> = text.split(['\n', '\r', '\0']).map(str::trim).filter(|l| !l.is_empty()).collect();
    let sizes = l.iter().enumerate().filter_map(|(n, x)| Some((n, x.strip_prefix("#EXT-X-STREAM-INF:")?)));
    let high = |x: &str| value(x, "RESOLUTION").and_then(|r| r.split_once('x')?.1.parse::<u32>().ok()).unwrap_or(0);
    let bits = |x: &str| value(x, "BANDWIDTH").and_then(|b| b.parse::<u64>().ok()).unwrap_or(0);
    let Some((at, x)) = sizes.max_by_key(|(_, x)| (high(x) <= 1088, bits(x))) else { return l.join("\n") };
    let url = l[at + 1..].iter().find(|x| !x.starts_with('#')).copied().unwrap_or("");
    let group = value(x, "AUDIO");
    let mut o = vec!["#EXTM3U"];
    o.extend(l.iter().filter(|x| x.strip_prefix("#EXT-X-MEDIA:").is_some_and(|m| value(m, "TYPE") == Some("AUDIO") && group.is_some() && value(m, "GROUP-ID") == group)));
    o.extend([l[at], url]);
    o.join("\n")
}
/// One of the facts of a line: `BANDWIDTH=1,CODECS="a,b"`.
fn value<'a>(mut x: &'a str, name: &str) -> Option<&'a str> {
    while let Some((k, rest)) = x.split_once('=') {
        let (v, more) = match rest.strip_prefix('"') {
            Some(r) => r.split_once('"')?,
            None => rest.split_once(',').unwrap_or((rest, "")),
        };
        if k.trim_matches([',', ' ']) == name {
            return Some(v);
        }
        x = more;
    }
    None
}

/// All addresses as `to` says, with an ending that fits what is there: ffmpeg looks at it. What has none it may ask is left out.
fn rewritten(text: &str, to: &dyn Fn(&str, &str) -> Option<String>) -> String {
    let (sizes, boxed) = (text.contains("#EXT-X-STREAM-INF"), text.contains("#EXT-X-MAP"));
    let end = |u: &str| match end_of(u).as_str() {
        _ if sizes => "m3u8".to_string(),
        _ if boxed => "mp4".into(),
        x @ ("aac" | "mp3" | "ac3" | "eac3" | "vtt") => x.into(),
        _ => "ts".into(),
    };
    let mut o = String::with_capacity(text.len() * 2);
    for l in text.lines() {
        if !l.starts_with('#') {
            o += &to(l, &end(l)).unwrap_or_default();
        } else if l.contains("URI=") {
            // Only in the way it has to be written, and once: whatever reads it otherwise would find another address.
            let mut parts = l.split("URI=\"");
            let (Some(a), Some(b), None) = (parts.next(), parts.next(), parts.next()) else { continue };
            let Some((u, rest)) = b.split_once('"') else { continue };
            let fits = if l.starts_with("#EXT-X-KEY") { "key".into() } else { end(u) };
            let Some(u) = to(u, &fits) else { continue };
            if a.contains("URI=") || rest.contains("URI=") {
                continue;
            }
            o += &format!("{a}URI=\"{u}\"{rest}");
        } else {
            o += l;
        }
        o.push('\n');
    }
    o
}

/// What is in such a channel, and a beginning of it. Nothing when nobody can say, for example because it is locked.
pub fn look(w: &Watch, t: &Ticket) -> Option<(Inside, Vec<u8>)> {
    let get = |url: &str| pass(url, &t.agent, &t.headers, "", &guard(w, t), &Cancel::new()).ok().filter(|p| p.code == 200);
    let mut url = t.url.clone();
    for _ in 0..3 {
        let mut p = get(&url)?;
        let mut b = vec![];
        (&mut p).take(8 << 20).read_to_end(&mut b).ok()?;
        let l = best(&text_of(&b));
        if !l.starts_with("#EXTM3U") || l.contains("#EXT-X-KEY") && !l.contains("METHOD=NONE") {
            return None;
        }
        let last = l.lines().rfind(|x| !x.starts_with('#')).and_then(|u| joined(&p.url, u))?;
        if l.contains("#EXT-X-STREAM-INF") {
            url = last;
            continue;
        }
        let mut b = vec![];
        if let Some(m) = l.lines().filter_map(|x| x.strip_prefix("#EXT-X-MAP:")).next_back() {
            get(&joined(&p.url, value(m, "URI")?)?)?.take(1 << 20).read_to_end(&mut b).ok()?;
        }
        let mut p = get(&last)?;
        more(&mut p, &mut b, BEGIN);
        return match inside::look(&b) {
            Look::Done(i) => Some((i, b)),
            _ => None,
        };
    }
    None
}
/// Reads on, but nobody waits long for it.
pub fn more(p: &mut impl Read, b: &mut Vec<u8>, most: usize) {
    let (mut part, since) = (vec![0; 64 << 10], Instant::now());
    while b.len() < most && since.elapsed() < WAIT {
        match p.read(&mut part) {
            Ok(n) if n > 0 => b.extend(&part[..n]),
            _ => return,
        }
    }
}

/// How ffmpeg makes a picture that begins like this into one that `can` takes; nothing when it stays.
pub fn anew(w: &Watch, begin: &[u8], can: &Can) -> Result<Option<Live>, String> {
    let Some(v) = w.more.get() else { return Ok(None) };
    let at = w.dir.join("cut").join(format!("{}.begin", hex(&random::<8>())));
    std::fs::create_dir_all(w.dir.join("cut")).and_then(|()| std::fs::write(&at, begin)).map_err(|e| e.to_string())?;
    let r = v.live(&at, can);
    let _ = std::fs::remove_file(at);
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_addresses_of_home() {
        let to = |u: &str, end: &str| Some(format!("<{u}>.{end}"));
        let t = "#EXTM3U\r\n#EXT-X-KEY:METHOD=AES-128,URI=\"k?a=b\",IV=0x1\n#EXTINF:4,\nseg1\r\n#EXT-X-KEY:METHOD=AES-128,URI=http://192.168.1.1/x\n#EXT-X-KEY:URI=\"a\",URI=\"http://192.168.1.1/\"\n#EXT-X-KEY:URI=\"a\",URI=http://192.168.1.1/\n#x\rhttp://a.example/2.aac";
        assert_eq!(rewritten(&best(t), &to), "#EXTM3U\n#EXT-X-KEY:METHOD=AES-128,URI=\"<k?a=b>.key\",IV=0x1\n#EXTINF:4,\n<seg1>.ts\n#x\n<http://a.example/2.aac>.aac\n");
        assert_eq!(rewritten("#EXTM3U\n#EXT-X-MAP:URI=\"i\"\na.m4s", &to), "#EXTM3U\n#EXT-X-MAP:URI=\"<i>.mp4\"\n<a.m4s>.mp4\n");
    }
    #[test]
    fn the_best_size() {
        let t = "#EXTM3U\n#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"a\",URI=\"a.m3u8\"\n#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"b\",URI=\"b.m3u8\"\n#EXT-X-STREAM-INF:BANDWIDTH=9,RESOLUTION=3840x2160,AUDIO=\"b\"\n4.m3u8\n#EXT-X-STREAM-INF:CODECS=\"x,y\",BANDWIDTH=5,RESOLUTION=1920x1080,AUDIO=\"a\"\n2.m3u8\n#EXT-X-STREAM-INF:BANDWIDTH=1\n1.m3u8\n";
        assert_eq!(best(t), "#EXTM3U\n#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"a\",URI=\"a.m3u8\"\n#EXT-X-STREAM-INF:CODECS=\"x,y\",BANDWIDTH=5,RESOLUTION=1920x1080,AUDIO=\"a\"\n2.m3u8");
        assert_eq!((value("A=1,B=\"2,3\",C=4", "C"), value("A=1", "B")), (Some("4"), None));
    }
}
