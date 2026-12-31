//! Reads a TV guide (XMLTV) from a stream, however large, keeping only what is asked for. As forgiving as the reader on the TV: "Tom & Jerry" is common.

use crate::java::{clip, is_space, lower, trim};
use crate::{Kind, List, Problem};
use std::collections::{HashMap, HashSet};
use std::io::{self, BufRead};

/// One programme of a channel. Times are in milliseconds since 1970.
#[derive(Clone, Debug, PartialEq)]
pub struct Programme {
    /// The guide's name for the channel, in small letters: `Title::epg`.
    pub channel: String,
    pub start: i64,
    pub stop: i64,
    pub title: String,
    pub text: Option<String>,
}

/// "20261225204500 +0100" in milliseconds since 1970, or 0.
pub fn guide_time(s: &str) -> i64 {
    let s: String = trim(s).chars().filter(|&c| c != ':').collect();
    if !s.is_ascii() || s.len() < 12 {
        return 0;
    }
    let read = || -> Option<i64> {
        let n = |a: usize, b: usize| s.get(a..b)?.parse::<i64>().ok();
        let sec = if s.len() >= 14 && s.as_bytes()[12].is_ascii_digit() { n(12, 14)? } else { 0 };
        let mut t = (days(n(0, 4)?, n(4, 6)?, n(6, 8)?) * 86400 + n(8, 10)? * 3600 + n(10, 12)? * 60 + sec) * 1000;
        if let Some(z) = s.rfind(['+', '-']).filter(|&z| z >= 8 && s.len() >= z + 5) {
            let m = n(z + 1, z + 3)? * 60 + n(z + 3, z + 5)?;
            t -= if s.as_bytes()[z] == b'-' { -m } else { m } * 60000;
        }
        Some(t)
    };
    read().unwrap_or(0)
}

/// Days since 1970; a month 13 is the next January, as Java's calendar has it.
fn days(y: i64, m: i64, d: i64) -> i64 {
    let y = y + (m - 1).div_euclid(12);
    let m = (m - 1).rem_euclid(12) + 1;
    let y = if m <= 2 { y - 1 } else { y };
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let yoe = y.rem_euclid(400);
    y.div_euclid(400) * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468
}

/// The channels of these lists that a guide may know.
pub fn guide_channels(lists: &[std::sync::Arc<List>]) -> HashSet<String> {
    let mut s = HashSet::new();
    for l in lists {
        for r in l.rows.iter().filter(|r| r.kind == Kind::Live) {
            if let Some(e) = l.word(r.epg)
                && !s.contains(e)
            {
                s.insert(e.to_string());
            }
        }
    }
    s
}

enum Piece {
    /// Its name and what stands behind that; whether it ends itself.
    Start(String, String, bool),
    End(String),
    Text(String),
}

struct Xml<R> {
    r: R,
    latin: bool,
    buf: Vec<u8>,
}

/// Windows' letters between 0x80 and 0x9f; the rest of ISO-8859-1 is as in Unicode.
const WINDOWS: [char; 32] =
    ['€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ'];

impl<R: BufRead> Xml<R> {
    fn until(&mut self, end: &[u8]) -> io::Result<bool> {
        let last = end[end.len() - 1];
        loop {
            if self.r.read_until(last, &mut self.buf)? == 0 {
                return Ok(false);
            }
            if self.buf.ends_with(end) {
                return Ok(true);
            }
            if self.buf.len() > 4 << 20 {
                return Err(io::Error::new(io::ErrorKind::InvalidData, "not a guide"));
            }
        }
    }

    fn decode(&self, b: &[u8]) -> String {
        if self.latin { b.iter().map(|&x| if (0x80..0xa0).contains(&x) { WINDOWS[x as usize - 0x80] } else { x as char }).collect() } else { String::from_utf8_lossy(b).into_owned() }
    }

    /// The next piece; None at the end. Cut off inside of a tag is an error.
    fn next(&mut self) -> io::Result<Option<Piece>> {
        self.buf.clear();
        if self.r.fill_buf()?.first() != Some(&b'<') {
            let tag = self.until(b"<")?;
            if self.buf.is_empty() {
                return Ok(None);
            }
            if tag {
                // Its "<" is given back in the only way there is: the tag is read as if it were there.
                self.buf.pop();
            }
            let t = unescape(&self.decode(&self.buf));
            self.buf.clear();
            if tag {
                self.buf.push(b'<');
            }
            return Ok(Some(Piece::Text(t)));
        }
        self.r.consume(1);
        self.buf.push(b'<');
        self.tag()
    }

    fn tag(&mut self) -> io::Result<Option<Piece>> {
        let cut = || io::Error::from(io::ErrorKind::UnexpectedEof);
        // self.buf is "<"
        for _ in 0..3 {
            match self.r.fill_buf()?.first() {
                None => return Err(cut()),
                Some(&b) if (self.buf.len() == 1 && b == b'!') || (self.buf.len() > 1 && (b == b'-' || b == b'[')) => {
                    self.r.consume(1);
                    self.buf.push(b);
                    if b == b'[' {
                        break;
                    }
                }
                _ => break,
            }
        }
        if self.buf == b"<!--" {
            return if self.until(b"-->")? { Ok(Some(Piece::Text(String::new()))) } else { Err(cut()) };
        }
        if self.buf == b"<![" {
            if !self.until(b"]]>")? {
                return Err(cut());
            }
            let t = self.decode(&self.buf);
            return Ok(Some(Piece::Text(t.strip_prefix("<![CDATA[").and_then(|x| x.strip_suffix("]]>")).unwrap_or("").to_string())));
        }
        // To the ">" that is not inside of quotes.
        loop {
            if !self.until(b">")? {
                return Err(cut());
            }
            let mut quote = 0;
            for &b in &self.buf {
                if quote == 0 && (b == b'"' || b == b'\'') {
                    quote = b
                } else if quote == b {
                    quote = 0
                }
            }
            if quote == 0 || self.buf.len() > 1 << 16 {
                break;
            }
        }
        let t = self.decode(&self.buf);
        let t = &t[1..t.len() - 1];
        if let Some(x) = t.strip_prefix('?') {
            let x = lower(x);
            self.latin = x.starts_with("xml") && ["iso-8859-1", "latin1", "windows-1252", "iso-8859-15"].iter().any(|e| x.contains(e));
            return Ok(Some(Piece::Text(String::new())));
        }
        if t.starts_with('!') {
            return Ok(Some(Piece::Text(String::new())));
        }
        if let Some(x) = t.strip_prefix('/') {
            return Ok(Some(Piece::End(trim(x).to_string())));
        }
        let (t, own) = t.strip_suffix('/').map_or((t, false), |x| (x, true));
        let (name, rest) = t.split_once(is_space).unwrap_or((t, ""));
        Ok(Some(Piece::Start(name.to_string(), rest.to_string(), own)))
    }
}

fn attribute(rest: &str, name: &str) -> Option<String> {
    let mut r = rest;
    loop {
        let (k, v) = r.split_once('=')?;
        let v = v.trim_start_matches(is_space);
        let q = v.chars().next()?;
        let (v, next) = if q == '"' || q == '\'' { v[1..].split_once(q)? } else { v.split_once(is_space).unwrap_or((v, "")) };
        if trim(k) == name {
            return Some(unescape(v));
        }
        r = next;
    }
}

fn unescape(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut o = String::with_capacity(s.len());
    let mut r = s;
    while let Some(i) = r.find('&') {
        o.push_str(&r[..i]);
        r = &r[i..];
        let known = r[1..].bytes().take(12).position(|b| b == b';').and_then(|e| {
            let n = &r[1..=e];
            let c = match n {
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "quot" => '"',
                "apos" => '\'',
                "nbsp" => '\u{a0}',
                _ => {
                    let x = n.strip_prefix('#')?;
                    char::from_u32(x.strip_prefix(['x', 'X']).map_or_else(|| x.parse().ok(), |h| u32::from_str_radix(h, 16).ok())?)?
                }
            };
            Some((c, e + 2))
        });
        match known {
            Some((c, n)) => {
                o.push(c);
                r = &r[n..];
            }
            None => {
                o.push('&');
                r = &r[1..];
            }
        }
    }
    o + r
}

/// Reads the whole guide, keeping only these channels and what is on between two times. The last says whether it was complete; what came before a cut is still worth having.
pub fn read_guide(b: impl BufRead, channels: &HashSet<String>, from: i64, to: i64) -> Result<(Vec<Programme>, bool), Problem> {
    let mut l = Vec::new();
    let r = guide(b, channels, from, to, |p| {
        l.push(p);
        Ok(())
    });
    if l.is_empty() && r.is_err() {
        return Err(Problem::not_a_guide());
    }
    fill_ends(&mut l);
    Ok((l, r.is_ok()))
}

/// The channels that a guide has, with what they are called there, to choose one by hand. What came before a cut is still worth having.
/// `each` hears how many there are so far, and may stop it.
pub fn guide_names(b: impl BufRead, mut each: impl FnMut(usize) -> io::Result<()>) -> (Vec<crate::GuideName>, io::Result<()>) {
    let mut l = Vec::new();
    let r = names_into(b, &mut l, &mut each);
    (l, r)
}
fn names_into(b: impl BufRead, l: &mut Vec<crate::GuideName>, each: &mut dyn FnMut(usize) -> io::Result<()>) -> io::Result<()> {
    let mut x = Xml { r: b, latin: false, buf: Vec::new() };
    let mut any = false;
    let mut place: HashMap<String, usize> = HashMap::new();
    let (mut at, mut words, mut waiting) = (None, None::<String>, false);
    while let Some(p) = if std::mem::take(&mut waiting) { x.tag()? } else { x.next()? } {
        waiting = x.buf == b"<";
        if !matches!(p, Piece::Text(_))
            && let (Some(w), Some(i)) = (words.take(), at)
        {
            let (w, g): (&str, &mut crate::GuideName) = (clip(trim(&w), 200), &mut l[i]);
            if !w.is_empty() && g.names.len() < 8 && !g.names.iter().any(|n| n == w) {
                g.names.push(w.into());
            }
        }
        match p {
            Piece::Text(t) => {
                if let Some(w) = words.as_mut().filter(|w| w.len() < 1 << 10) {
                    w.push_str(&t);
                }
            }
            Piece::Start(name, rest, own) => {
                any = true;
                // Programmes are of channels, too, and some guides name no channels at all.
                let id = match name.as_str() {
                    "channel" => attribute(&rest, "id"),
                    "programme" => attribute(&rest, "channel"),
                    _ => None,
                };
                if let Some(id) = id.map(|i| lower(trim(&i))).filter(|i| !i.is_empty() && i.len() < 1000) {
                    let i = *place.entry(id.clone()).or_insert(l.len());
                    if i == l.len() {
                        l.push(crate::GuideName { id, names: vec![] });
                        each(l.len())?;
                    }
                    at = (name == "channel" && !own).then_some(i);
                } else if name == "display-name" && at.is_some() && !own {
                    words = Some(String::new());
                }
            }
            Piece::End(name) if name == "channel" => at = None,
            Piece::End(_) => {}
        }
    }
    if any { Ok(()) } else { Err(io::Error::new(io::ErrorKind::InvalidData, "not a guide")) }
}

/// The end may be left out: then it lasts until the next one.
pub(crate) fn fill_ends(l: &mut [Programme]) {
    if l.iter().all(|p| p.stop != 0) {
        return;
    }
    let mut starts: HashMap<&str, Vec<i64>> = HashMap::new();
    for p in l.iter() {
        starts.entry(&p.channel).or_default().push(p.start);
    }
    starts.values_mut().for_each(|v| v.sort_unstable());
    let ends: Vec<i64> = l
        .iter()
        .map(|p| {
            if p.stop != 0 {
                return p.stop;
            }
            let v = &starts[p.channel.as_str()];
            v.get(v.partition_point(|&x| x <= p.start)).copied().unwrap_or(p.start + 3600000)
        })
        .collect();
    l.iter_mut().zip(ends).for_each(|(p, e)| p.stop = e);
}

/// The same, one at a time; a `stop` of 0 means that it was not said.
pub(crate) fn guide(b: impl BufRead, channels: &HashSet<String>, from: i64, to: i64, mut on: impl FnMut(Programme) -> io::Result<()>) -> io::Result<()> {
    let mut x = Xml { r: b, latin: false, buf: Vec::new() };
    let mut at: Option<Programme> = None;
    let mut titled = false;
    let mut words: Option<(bool, String)> = None; // inside of a title, or else of a story
    let (mut any, mut waiting) = (false, false);
    loop {
        let p = if std::mem::take(&mut waiting) { x.tag()? } else { x.next()? };
        let Some(p) = p else { break };
        waiting = x.buf == b"<";
        // The words of a title end with the first tag inside of it.
        if !matches!(p, Piece::Text(_))
            && let (Some((title, w)), Some(q)) = (words.take(), &mut at)
        {
            let w = trim(&w);
            if title { q.title = w.into() } else { q.text = Some(clip(w, 400).into()) }
        }
        match p {
            Piece::Text(t) => {
                if let Some(w) = &mut words
                    && w.1.len() < 1 << 16
                {
                    w.1.push_str(&t);
                }
            }
            Piece::Start(name, rest, own) => {
                any = true;
                if name == "programme" {
                    titled = false;
                    let a = |k| attribute(&rest, k).unwrap_or_default();
                    let channel = lower(trim(&a("channel")));
                    let (start, stop) = (guide_time(&a("start")), guide_time(&a("stop")));
                    let out = !channels.contains(&channel) || start == 0 || start > to || if stop == 0 { start < from } else { stop < from || stop <= start };
                    at = (!out).then(|| Programme { channel, start, stop, title: String::new(), text: None });
                } else if let Some(q) = &mut at {
                    if !titled && name == "title" {
                        titled = true;
                        words = (!own).then(|| (true, String::new()));
                    } else if q.text.is_none() && name == "desc" {
                        if own { q.text = Some(String::new()) } else { words = Some((false, String::new())) }
                    }
                }
            }
            Piece::End(name) => {
                if name == "programme"
                    && let Some(q) = at.take()
                {
                    on(q)?;
                }
            }
        }
    }
    if any { Ok(()) } else { Err(io::Error::new(io::ErrorKind::InvalidData, "not a guide")) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times() {
        assert_eq!(guide_time("20251225204500 +0000"), 1766695500000);
        assert_eq!(guide_time("20251225204500 +0100"), 1766695500000 - 3600000);
        assert_eq!(guide_time("20251225204500 +01:00"), 1766695500000 - 3600000);
        assert_eq!(guide_time("soon"), 0);
        assert_eq!(guide_time("202512252045"), 1766695500000);
    }

    #[test]
    fn channels_with_their_names() {
        let g = "<?xml version=\"1.0\"?><tv><channel id=\"Regatta.UK\"><display-name lang=\"en\">Regatta &amp; more</display-name><display-name>Regatta HD</display-name><display-name/><icon src=\"x\"/></channel><channel id=\"two\"/>\
            <programme channel=\"two\" start=\"1\"><title>x</title></programme><programme channel=\"three\" start=\"1\"><title>display</title></programme><channel id=\"four\"><display-name>Fo";
        let (l, r) = guide_names(g.as_bytes(), |_| Ok(()));
        assert!(r.is_ok() && guide_names(&b"no"[..], |_| Ok(())).1.is_err() && guide_names(g.as_bytes(), |_| Err(io::ErrorKind::Other.into())).0.len() == 1);
        let l: Vec<(&str, Vec<&str>)> = l.iter().map(|g| (g.id.as_str(), g.names.iter().map(String::as_str).collect())).collect();
        assert_eq!(l[..3], [("regatta.uk", vec!["Regatta & more", "Regatta HD"]), ("two", vec![]), ("three", vec![])]);
        for n in 0..g.len() {
            if g.is_char_boundary(n) {
                let _ = guide_names(&g.as_bytes()[..n], |_| Ok(()));
            }
        }
    }

    #[test]
    fn odd_guides() {
        let c: HashSet<String> = ["one.uk".into(), "two".into()].into();
        let head = "<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?>\n<!DOCTYPE tv SYSTEM \"xmltv.dtd\">\n<tv><!-- a > b -->";
        let g = head.to_string()
            + "<programme start=\"20260101100000 +0000\" channel=\"one.uk\"><title>Tom & Jerry&nbsp;café</title></programme><programme start=\"20260101110000 +00:00\" channel=\"ONE.uk \"><title/></programme>\
            <programme start='20260101100000' stop='20260101110000' channel='two'><title><![CDATA[A <b>]]></title><desc>x</desc></programme></tv>";
        let latin: Vec<u8> = g.chars().map(|c| c as u8).collect();
        let (l, whole) = read_guide(&latin[..], &c, 0, i64::MAX).unwrap();
        assert!(whole);
        assert_eq!(l.iter().map(|p| p.title.as_str()).collect::<Vec<_>>(), ["Tom & Jerry\u{a0}café", "", "A <b>"]);
        assert_eq!((l[0].stop - l[0].start, l[1].stop - l[1].start), (3600000, 3600000));
        let (l, whole) = read_guide(&latin[..latin.len() - 40], &c, 0, i64::MAX).unwrap();
        assert_eq!((l.len(), whole), (2, false));
        assert!(read_guide(&b"<html"[..], &c, 0, i64::MAX).is_err());
        assert!(read_guide(&b""[..], &c, 0, i64::MAX).is_err());
    }
}
