//! The guide of a service with all that tells one episode from another. The reader of the core keeps only names and times, and what recording needs goes over all channels; so the guide lies on the disk, packed, and only what somebody wants is read from it.

use crate::same::{same, tidy};
use crate::types::Airing;
use lectusplay_core::{Programme, age_of, guide_time};
use std::collections::{HashMap, HashSet};
use std::io::{self, BufRead};

/// Longer than this no programme is written.
const LONGEST: usize = 256 << 10;

/// What to look for.
#[derive(Clone, Debug, Default)]
pub struct Want {
    /// Names as [`same`] makes them, and numbers of series.
    pub names: HashSet<String>,
    pub series: HashSet<String>,
}
impl Want {
    pub fn add(&mut self, a: &Airing) {
        self.names.insert(same(&a.title));
        if !a.series.is_empty() {
            self.series.insert(a.series.clone());
        }
    }
    pub fn covers(&self, o: &Want) -> bool {
        o.names.is_subset(&self.names) && o.series.is_subset(&self.series)
    }
    pub fn fits(&self, a: &Airing) -> bool {
        self.names.contains(&same(&a.title)) || !a.series.is_empty() && self.series.contains(&a.series)
    }
}

/// "2026-12-31" in milliseconds since 1970.
pub fn day(d: &str) -> Option<i64> {
    let digits: String = d.get(..10).filter(|d| d.is_ascii())?.split('-').collect();
    Some(guide_time(&format!("{digits}000000 +0000"))).filter(|t| digits.len() == 8 && *t != 0)
}

fn attribute(tag: &str, name: &str) -> String {
    let mut r = tag;
    while let Some(i) = r.find(name) {
        let before = r[..i].chars().next_back().is_some_and(char::is_whitespace);
        r = &r[i + name.len()..];
        if let (true, Some(v)) = (before, r.trim_start().strip_prefix('=')) {
            let v = v.trim_start();
            return match v.chars().next() {
                Some(q @ ('"' | '\'')) => plain(v[1..].split(q).next().unwrap_or("")),
                _ => plain(v.split(|c: char| c.is_whitespace() || c == '>').next().unwrap_or("")),
            };
        }
    }
    String::new()
}

/// Without the signs of XML.
fn plain(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    let mut r = s;
    while let Some(i) = r.find(['&', '<']) {
        o.push_str(&r[..i]);
        r = &r[i..];
        if let Some(x) = r.strip_prefix("<![CDATA[") {
            let (t, next) = x.split_once("]]>").unwrap_or((x, ""));
            o.push_str(t);
            r = next;
            continue;
        }
        if r.starts_with('<') {
            r = r.split_once('>').map_or("", |x| x.1);
            continue;
        }
        let known = r[1..].bytes().take(10).position(|b| b == b';').and_then(|e| {
            let c = match &r[1..=e] {
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "quot" => '"',
                "apos" => '\'',
                "nbsp" => ' ',
                n => {
                    let n = n.strip_prefix('#')?;
                    char::from_u32(n.strip_prefix(['x', 'X']).map_or_else(|| n.parse().ok(), |h| u32::from_str_radix(h, 16).ok())?)?
                }
            };
            Some((c, e + 2))
        });
        let (c, n) = known.unwrap_or(('&', 1));
        o.push(c);
        r = &r[n..];
    }
    o.push_str(r);
    o.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// All elements of this name: what stands in the tag, and what is in it.
fn all<'a>(block: &'a str, name: &'a str) -> impl Iterator<Item = (&'a str, &'a str)> {
    let mut r = block;
    std::iter::from_fn(move || {
        loop {
            let i = r.find('<')?;
            r = &r[i + 1..];
            if let Some(x) = r.strip_prefix("![CDATA[") {
                r = x.split_once("]]>").map_or("", |x| x.1);
                continue;
            }
            let Some(x) = r.strip_prefix(name).filter(|x| x.starts_with(|c: char| c.is_whitespace() || c == '>' || c == '/')) else { continue };
            let (tag, rest) = x.split_once('>')?;
            r = rest;
            if tag.ends_with('/') {
                return Some((tag, ""));
            }
            let end = format!("</{name}");
            let Some(e) = rest.find(&end) else { return Some((tag, "")) };
            r = &rest[e + end.len()..];
            return Some((tag, &rest[..e]));
        }
    })
}

fn short(s: String, most: usize) -> String {
    if s.len() <= most { s } else { s.chars().take(most).collect() }
}

/// A programme with everything but its channel.
fn airing(block: &str) -> Airing {
    let text = |n: &str| all(block, n).map(|x| plain(x.1)).find(|t| !t.is_empty()).unwrap_or_default();
    let mut a = Airing { title: short(text("title"), 300), sub: short(text("sub-title"), 300), about: short(text("desc"), 2000), ..Airing::default() };
    a.kinds = all(block, "category").map(|x| short(plain(x.1), 60)).filter(|x| !x.is_empty()).take(8).collect();
    a.picture = all(block, "icon").map(|x| attribute(x.0, "src")).find(|u| u.starts_with("http") && u.len() < 2000).unwrap_or_default();
    a.age = all(block, "rating").find_map(|x| age_of(&plain(all(x.1, "value").next()?.1)));
    let d: String = text("date").chars().filter(char::is_ascii_digit).take(8).collect();
    a.date = match d.len() {
        8 => format!("{}-{}-{}", &d[..4], &d[4..6], &d[6..]),
        4.. => d[..4].into(),
        _ => String::new(),
    };
    if all(block, "new").next().is_some() || all(block, "premiere").next().is_some() {
        a.new = Some(true);
    } else if all(block, "previously-shown").next().is_some() {
        a.new = Some(false);
    }
    for (tag, v) in all(block, "episode-num") {
        let v = plain(v);
        match attribute(tag, "system").to_ascii_lowercase().as_str() {
            "xmltv_ns" => {
                let n = |i| v.split('.').nth(i).and_then(|x: &str| x.split('/').next()?.trim().parse::<i32>().ok()).filter(|n| (0..10_000).contains(n)).map(|n| n + 1);
                if n(1).is_some() {
                    (a.season, a.number) = (n(0), n(1));
                }
            }
            "dd_progid" => {
                let (series, part) = v.split_once('.').unwrap_or((&v, ""));
                match series.get(..2) {
                    Some("MV") => a.film = true,
                    Some("EP" | "SH") => {
                        // Both begin the number of the same series.
                        a.series = series[2..].into();
                        if part.bytes().any(|b| b != b'0') {
                            a.part = part.into();
                        }
                    }
                    _ => {}
                }
            }
            _ if a.number.is_none() => {
                if let Some((s, n, _)) = crate::same::numbers(&v) {
                    (a.season, a.number) = (Some(s), Some(n));
                }
            }
            _ => {}
        }
    }
    if let Some((_, v)) = all(block, "series-id").next() {
        a.series = short(plain(v), 100);
    }
    settle(&mut a);
    a
}

/// What follows from the rest.
fn settle(a: &mut Airing) {
    tidy(a);
    let film = |k: &String| ["movie", "movies", "film", "films", "feature film", "cinema", "cinéma", "spielfilm", "película", "cine"].contains(&k.to_lowercase().as_str());
    a.film = a.number.is_none() && a.part.is_empty() && (a.film || a.kinds.iter().any(film));
}

/// What was in a guide.
#[derive(Debug, Default)]
pub struct Found {
    pub airings: Vec<Airing>,
    /// From when to when it goes, for each channel by its `xid`.
    pub spans: HashMap<String, (i64, i64)>,
}

/// Reads through a guide, unpacked. `channels`: the name in the guide, in small letters, to the channels that have it. Gives what is wanted and is not over at `from`.
pub fn read(mut b: impl BufRead, channels: &HashMap<String, Vec<(String, String)>>, want: &Want, from: i64) -> io::Result<Found> {
    let (mut l, mut buf, mut latin, mut first) = (vec![], vec![], false, true);
    // Without an end it lasts until the next one of its channel.
    let (mut open, mut any): (HashMap<String, usize>, bool) = (HashMap::new(), false);
    let mut spans: HashMap<String, (i64, i64)> = HashMap::new();
    loop {
        buf.clear();
        if b.by_ref_until(b'>', &mut buf)? == 0 {
            break;
        }
        if std::mem::take(&mut first) {
            let head = String::from_utf8_lossy(&buf).to_ascii_lowercase();
            latin = ["iso-8859-1", "latin1", "windows-1252"].iter().any(|e| head.contains(e));
        }
        let Some(at) = buf.windows(10).rposition(|w| w == b"<programme") else { continue };
        any = true;
        let text = |b: &[u8]| if latin { b.iter().map(|&x| x as char).collect() } else { String::from_utf8_lossy(b).into_owned() };
        let tag = text(buf[at + 10..].strip_suffix(b">").unwrap_or_default());
        let channel = attribute(&tag, "channel").to_lowercase();
        let (start, stop) = (guide_time(&attribute(&tag, "start")), guide_time(&attribute(&tag, "stop")));
        let known = channels.get(&channel).filter(|_| start > 0);
        if known.is_some() {
            let s = spans.entry(channel.clone()).or_insert((start, start));
            *s = (s.0.min(start), s.1.max(stop).max(start));
            if let Some(i) = open.remove(&channel) {
                let (_, a): &mut (String, Airing) = &mut l[i];
                a.stop = start.max(a.start);
            }
        }
        if tag.ends_with('/') {
            continue;
        }
        buf.clear();
        while !buf.ends_with(b"</programme>") {
            if b.by_ref_until(b'>', &mut buf)? == 0 {
                break;
            }
            // Only the end is looked for.
            if known.is_none() && buf.len() > 4096 || buf.len() > LONGEST {
                buf.drain(..buf.len() - 12);
            }
        }
        if known.is_none() || stop != 0 && (stop < from || stop <= start) {
            continue;
        }
        let mut a = airing(&text(&buf));
        if !want.fits(&a) {
            continue;
        }
        (a.start, a.stop) = (start, if stop == 0 { start + 3_600_000 } else { stop });
        if stop == 0 {
            open.insert(channel.clone(), l.len());
        }
        l.push((channel, a));
    }
    if !any {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "not a guide"));
    }
    let each = l.into_iter().filter(|(_, a)| a.stop > a.start && a.stop >= from);
    let airings = each.flat_map(|(c, a)| channels.get(&c).into_iter().flatten().map(move |(id, name)| Airing { channel: id.clone(), name: name.clone(), ..a.clone() })).collect();
    let spans = spans.iter().flat_map(|(c, s)| channels.get(c).into_iter().flatten().map(|(id, _)| (id.clone(), *s))).collect();
    Ok(Found { airings, spans })
}

trait Until: BufRead {
    fn by_ref_until(&mut self, end: u8, to: &mut Vec<u8>) -> io::Result<usize> {
        self.read_until(end, to)
    }
}
impl<T: BufRead> Until for T {}

/// The same from what the core gives for one channel.
pub fn of_core(p: Programme, sid: &str, channel: &str, name: &str) -> Airing {
    let mut a = Airing { sid: sid.into(), channel: channel.into(), name: name.into(), start: p.start, stop: p.stop, title: p.title, about: p.text.unwrap_or_default(), ..Airing::default() };
    settle(&mut a);
    a
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(xml: &str, names: &[&str]) -> Vec<Airing> {
        let channels = HashMap::from([("one".to_string(), vec![("7".to_string(), "Atlas".to_string()), ("8".into(), "Atlas HD".into())]), ("two".into(), vec![("9".into(), "Two".into())])]);
        let want = Want { names: names.iter().map(|n| same(n)).collect(), series: HashSet::new() };
        read(xml.as_bytes(), &channels, &want, 0).unwrap_or_default().airings
    }

    #[test]
    fn all_that_a_guide_says() {
        let l = of(
            r#"<?xml version="1.0"?><tv><channel id="one"><display-name>Atlas</display-name></channel>
            <programme start="20261231214000 +0000" stop="20261231223000 +0000" channel="One"><title lang="en">Rivers &amp; Ice</title><sub-title>Fog</sub-title><desc><![CDATA[A <b> lamp.]]></desc>
            <date>20261230</date><category>Documentary</category><icon src="http://p.example/a.jpg?x=1&amp;y=2"/><episode-num system="xmltv_ns">1.3.0/1</episode-num>
            <episode-num system="dd_progid">EP01234567.0012</episode-num><new/><rating system="x"><value>TV-14</value></rating></programme>
            <programme start="20261231223000 +0000" stop="20261231233000 +0000" channel="three"><title>Rivers and Ice</title></programme>
            <programme start="20261231223000 +0000" stop="20261231233000 +0000" channel="two"><title>Other</title></programme></tv>"#,
            &["Rivers & Ice"],
        );
        assert_eq!(l.len(), 2, "both copies of the channel");
        let a = &l[0];
        assert_eq!((a.title.as_str(), a.sub.as_str(), a.about.as_str(), a.season, a.number), ("Rivers & Ice", "Fog", "A <b> lamp.", Some(2), Some(4)));
        assert_eq!((a.series.as_str(), a.part.as_str(), a.date.as_str(), a.new, a.age, a.film), ("01234567", "0012", "2026-12-30", Some(true), Some(14), false));
        assert_eq!((a.picture.as_str(), a.kinds.len(), a.channel.as_str(), a.name.as_str()), ("http://p.example/a.jpg?x=1&y=2", 1, "7", "Atlas"));
        assert_eq!((a.stop - a.start) / 60_000, 50);
    }

    #[test]
    fn odd_ones() {
        let l = of("<tv><programme start='20261231100000' channel='two'><title>X</title></programme><programme start='20261231113000' channel='two'><title>Y</title></programme>", &["X"]);
        assert_eq!((l.len(), (l[0].stop - l[0].start) / 60_000), (1, 90));
        let film = "<tv><programme start='20261231100000' stop='20261231110000' channel='two'><title>X</title><category>Film</category><date>1931</date></programme></tv>";
        assert!(of(film, &["X"])[0].film && of(film, &["X"])[0].date == "1931");
        for bad in [
            "",
            "<html>",
            "<tv><programme",
            "<tv><programme start='2026' channel='two'>",
            "<programme channel=\"two\" start=\"20261231100000\"><title>X",
            "<tv><programme start='20261231100000' channel='two'><title>X</programme>",
        ] {
            let _ = of(bad, &["X"]);
        }
        assert_eq!(day("2026-12-31"), Some(1_798_675_200_000));
        assert!(day("1931").is_none() && day("2026-é2-31").is_none() && day("").is_none());
    }
}
