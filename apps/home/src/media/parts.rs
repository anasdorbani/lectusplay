//! Films in several files, "cd1" and "cd2": one title that plays through. In pieces the lists of all files stand behind each other in one, so the player sees one film; whoever plays files as they are gets each by its own number.

use super::ask::TICKS;
use super::convert::{self, Convert, LIST, held};
use super::play::which;
use super::shelf::Index;
use super::source::beside_from;
use super::{Call, No, Reply, Stock, named};
use lectusplay_library::convert::{Can, Inside, Plan, Session, Settings, Want, What, decide};
use lectusplay_library::{File, Item};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::Arc;

pub fn several(f: &File) -> bool {
    !f.rest.is_empty()
}
/// Each file by itself. The number of the first one means the whole film, so for itself it has another.
pub fn each(f: &File) -> Vec<File> {
    if !several(f) {
        return vec![f.clone()];
    }
    let first = File { id: named("part", &f.id), parts: vec![], rest: vec![], ..f.clone() };
    let rest = f.rest.iter().map(|r| File {
        id: r.id.clone(),
        way: r.way.clone(),
        size: r.size,
        changed: r.changed,
        inside: r.inside.clone(),
        beside: r.beside.clone(),
        broken: if r.broken { "It cannot be read.".into() } else { String::new() },
        parts: vec![],
        rest: vec![],
        marks: vec![],
        ..f.clone()
    });
    std::iter::once(first).chain(rest).collect()
}
/// One of the files of a film by its number, at least 16 hex of it.
pub fn one(i: &Item, id: &str) -> Option<File> {
    i.files.iter().filter(|f| several(f)).flat_map(each).find(|p| id.len() >= 16 && p.id.starts_with(id))
}
/// Which version a part belongs to, what comes before it, and how long all of it is, in milliseconds.
pub fn place<'a>(i: &'a Item, id: &str) -> Option<(&'a File, u64, u64)> {
    i.files.iter().filter(|f| several(f)).find_map(|f| {
        let l = each(f);
        let n = l.iter().position(|p| p.id == id)?;
        Some((f, l[..n].iter().map(|p| p.inside.ms).sum(), f.ms()))
    })
}

/// "LectusParts" of a source.
pub fn tell(f: &File) -> Option<Value> {
    let name = |way: &str| {
        let n = way.rsplit('/').next().unwrap_or("");
        n.rsplit_once('.').map_or(n, |x| x.0).to_string()
    };
    several(f).then(|| each(f).iter().map(|p| json!({"Id": p.id, "Name": name(&p.way), "RunTimeTicks": p.inside.ms.min(1 << 40) as i64 * (TICKS / 1000)})).collect())
}

/// `/Videos/<id>/AdditionalParts`: the second and all later files, each as a title of its own, for apps that play them one behind the other.
pub fn additional(c: &Call, id: &str) -> Result<Reply, No> {
    let i = c.find(id)?;
    let f = which(&i, id, c.q.get("mediasourceid"))?;
    let t = c.teller(true);
    let (mut l, mut before) = (vec![], f.inside.ms);
    let pos = |j: &Value| j["UserData"]["PlaybackPositionTicks"].as_i64().unwrap_or(0);
    for (n, p) in each(&f).into_iter().enumerate().skip(1) {
        let ms = p.inside.ms;
        let own = Item { files: vec![p.clone()], ..(*i).clone() };
        let mut j = t.tell(&own);
        j["Id"] = p.id.as_str().into();
        j["Name"] = format!("{}, part {}", i.name(), n + 1).into();
        let at = pos(&j) - before as i64 * (TICKS / 1000);
        if j["UserData"].is_object() {
            j["UserData"]["ItemId"] = p.id.as_str().into();
            j["UserData"]["PlaybackPositionTicks"] = if (0..ms as i64 * (TICKS / 1000)).contains(&at) { at } else { 0 }.into();
        }
        before += ms;
        l.push(j);
    }
    Ok(Reply::Json(json!({"TotalRecordCount": l.len(), "Items": l, "StartIndex": 0})))
}

/// The same choice in another part: what stands at the same place of its kind.
fn like(first: &File, n: u32, p: &File) -> Option<u32> {
    if let Some(k) = n.checked_sub(beside_from(first)) {
        return (first.beside.get(k as usize)?.sound == p.beside.get(k as usize)?.sound).then(|| beside_from(p) + k);
    }
    let what = first.inside.streams.iter().find(|s| s.index == n)?.what;
    let k = first.inside.of(what).position(|s| s.index == n)?;
    p.inside.of(what).nth(k).map(|s| s.index)
}

/// How each file plays, with the sound and the subtitle that were chosen in the first one.
pub fn plans(x: &Index, i: &Item, f: &File, can: &Can, want: &Want, subtitle: Option<u32>, set: &Settings) -> Vec<(Plan, Want)> {
    let l = each(f);
    let mut can = can.clone();
    if l.len() > 1 {
        // Only in pieces they are one film.
        can.files.clear();
        // Of other subtitles only the first part would be there.
        can.words.retain(|w| w.beside && matches!(w.codec.as_str(), "subrip" | "webvtt"));
    }
    let (mut before, mut o): (u64, Vec<(Plan, Want)>) = (0, vec![]);
    for (n, p) in l.iter().enumerate() {
        let mut w = Want { from: 0, ..want.clone() };
        if want.from >= before && (want.from < before + p.inside.ms || n + 1 == l.len()) {
            w.from = want.from - before;
        }
        if n > 0 {
            w.sound = want.sound.and_then(|s| like(&l[0], s, p));
            w.subtitle = subtitle.and_then(|s| like(&l[0], s, p)).and_then(|s| convert::sub(x, i, p, s));
        }
        let plan = decide(&p.inside, &can, &w, set);
        if n == 0 {
            // All of them in the same kind of pieces.
            can.hls.retain(|h| h.kind == plan.kind);
        }
        before += p.inside.ms;
        o.push((plan, w));
    }
    o
}

/// A film as it plays for somebody: its files, how each of them plays, and the name of that in the converter.
pub struct Run<'a> {
    pub v: &'a Convert,
    pub parts: Vec<(PathBuf, Inside)>,
    pub plans: &'a [(Plan, Want)],
    pub name: String,
}
impl<'a> Run<'a> {
    pub fn of(v: &'a Convert, (x, i, f): (&Index, &Item, &File), plans: &'a [(Plan, Want)], name: String) -> Result<Run<'a>, No> {
        let one = |p: File| Ok((x.shelf.path(i, &p).filter(|p| p.is_file()).ok_or((404, "file"))?, p.inside));
        Ok(Run { v, parts: each(f).into_iter().map(one).collect::<Result<_, No>>()?, plans, name })
    }
    /// Part `n`, which begins now, or only when somebody asks for a piece of it.
    pub fn session(&self, n: usize, now: bool) -> Result<Arc<Session>, No> {
        let ((path, inside), (plan, want)) = self.parts.get(n).zip(self.plans.get(n)).ok_or((404, "path"))?;
        let name = if n == 0 { self.name.clone() } else { format!("{}/p{n}", self.name) };
        let all = &self.v.all;
        if now { all.session(&name, path, inside, plan, want) } else { all.ready(&name, path, inside, plan, want) }.map_err(|w| No::Said(503, w))
    }
    /// The part this place is in, and where in it, in milliseconds.
    pub fn at(&self, ms: u64) -> (usize, u64) {
        let mut left = ms;
        for (n, (_, i)) in self.parts.iter().enumerate() {
            if left < i.ms || n + 1 == self.parts.len() {
                return (n, left);
            }
            left -= i.ms;
        }
        (0, 0)
    }

    /// The lists and pieces by their names; `after` is put behind every address in a list.
    pub fn answer(&self, rest: &[&str], after: &str) -> Result<Reply, No> {
        if self.parts.len() < 2 {
            let s = self.session(0, true)?;
            s.touch();
            return convert::part(&s, rest, after);
        }
        let begins = self.plans.iter().position(|p| p.1.from > 0).unwrap_or(0);
        match rest {
            ["master.m3u8"] => {
                self.session(begins, true)?.touch();
                convert::part(&self.session(0, false)?, rest, after)
            }
            ["words.m3u8"] | ["main.m3u8"] | [_, "main.m3u8"] => {
                let lists = (0..self.parts.len()).map(|n| match convert::part(&self.session(n, n == begins)?, rest, after)? {
                    Reply::Text { text, .. } => Ok(text),
                    _ => Err(No::Why(404, "path")),
                });
                Ok(Reply::Text { sort: LIST, text: joined(&lists.collect::<Result<Vec<_>, No>>()?) })
            }
            [size, p, name] if number(p).is_some() => self.piece(number(p).unwrap_or(0), &[*size, *name], after),
            [p, name] if number(p).is_some() => self.piece(number(p).unwrap_or(0), &[*name], after),
            _ => self.piece(0, rest, after),
        }
    }
    fn piece(&self, n: usize, rest: &[&str], after: &str) -> Result<Reply, No> {
        let s = self.session(n, false)?;
        s.touch();
        convert::part(&s, rest, after)
    }
}
/// 1 of "p1".
fn number(p: &str) -> Option<usize> {
    p.strip_prefix('p')?.parse().ok().filter(|n| (1..100).contains(n))
}

/// Several lists as one, in which part `n` lies in the folder "p<n>".
fn joined(l: &[String]) -> String {
    let long = l.iter().flat_map(|t| t.lines()).filter_map(|x| x.strip_prefix("#EXT-X-TARGETDURATION:")?.parse::<u32>().ok()).max().unwrap_or(1);
    let mut o = String::new();
    for (n, text) in l.iter().enumerate() {
        if n > 0 {
            o += "#EXT-X-DISCONTINUITY\n";
        }
        for x in text.lines() {
            if x == "#EXT-X-ENDLIST" {
            } else if x.starts_with("#EXT-X-TARGETDURATION:") {
                if n == 0 {
                    o += &format!("#EXT-X-TARGETDURATION:{long}\n");
                }
            } else if n == 0 {
                o += &format!("{x}\n");
            } else if let Some(way) = x.strip_prefix("#EXT-X-MAP:URI=\"") {
                o += &format!("#EXT-X-MAP:URI=\"p{n}/{way}\n");
            } else if x.starts_with("#EXTINF:") {
                o += &format!("{x}\n");
            } else if !x.starts_with('#') && !x.is_empty() {
                o += &format!("p{n}/{x}\n");
            }
        }
    }
    o + "#EXT-X-ENDLIST\n"
}

/// Subtitles of all files in one, each later by what comes before it. Only for SRT and WebVTT.
pub fn words((stock, x): (&Stock, &Index), i: &Item, f: &File, n: u32, end: &str) -> Result<PathBuf, No> {
    if !several(f) {
        return convert::words(stock, x, i, f, n, end);
    }
    let v = stock.convert()?;
    let (l, mut before, mut o) = (each(f), 0, String::new());
    for (k, p) in l.iter().enumerate() {
        let own = if k == 0 { Some(n) } else { like(&l[0], n, p) };
        if let Some(own) = own {
            let made = convert::words(stock, x, i, p, own, end)?;
            o += &later(&String::from_utf8_lossy(&std::fs::read(made).map_err(|_| (404, "subtitles"))?), before, k == 0);
        }
        before += p.inside.ms;
    }
    let made = v.words.join(format!("{}-all-{}-{n}.{end}", f.id, l.iter().map(|p| p.changed).sum::<i64>()));
    let _one = held(&v.one);
    let half = made.with_extension("half");
    std::fs::write(&half, o).and_then(|()| std::fs::rename(&half, &made)).map_err(|_| (500, "disk"))?;
    Ok(made)
}
/// All times of a list of subtitles later by `ms`; without its head when it is not the first.
fn later(text: &str, ms: u64, first: bool) -> String {
    let mut o = String::new();
    for x in text.trim_start_matches('\u{feff}').lines() {
        let moved = x.split_once(" --> ").and_then(|(a, b)| {
            let (b, more) = b.split_once(' ').map_or((b, String::new()), |(b, m)| (b, format!(" {m}")));
            Some(format!("{} --> {}{more}", clock(a, ms)?, clock(b, ms)?))
        });
        match moved {
            Some(m) => o += &m,
            None if !first && x.starts_with("WEBVTT") => continue,
            None => o += x,
        }
        o.push('\n');
    }
    o.push('\n');
    o
}
/// "01:02.500" or "00:01:02,500", later by `ms`, in the same way of writing.
fn clock(t: &str, ms: u64) -> Option<String> {
    let dot = if t.contains(',') { ',' } else { '.' };
    let (all, part) = t.trim().split_once(dot)?;
    let at = all.split(':').try_fold(0u64, |a, n| Some(a * 60 + n.parse::<u64>().ok().filter(|n| *n < 1000)?))? * 1000 + part.parse::<u64>().ok().filter(|n| *n < 1000)? + ms;
    Some(format!("{:02}:{:02}:{:02}{dot}{:03}", at / 3_600_000, at / 60_000 % 60, at / 1000 % 60, at % 1000))
}

/// Whether `n` is a subtitle of the first file.
pub fn drawn(f: &File, n: u32) -> bool {
    f.inside.of(What::Subtitle).any(|s| s.index == n) || n.checked_sub(beside_from(f)).is_some_and(|k| f.beside.get(k as usize).is_some_and(|b| !b.sound))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_list_of_many() {
        let a = "#EXTM3U\n#EXT-X-VERSION:7\n#EXT-X-TARGETDURATION:6\n#EXT-X-MAP:URI=\"init.mp4?k=1\"\n#EXTINF:6.0,\n0.m4s?k=1\n#EXT-X-ENDLIST\n";
        let b = a.replace(":6\n", ":9\n");
        let l = joined(&[a.into(), b]);
        assert_eq!(
            l,
            "#EXTM3U\n#EXT-X-VERSION:7\n#EXT-X-TARGETDURATION:9\n#EXT-X-MAP:URI=\"init.mp4?k=1\"\n#EXTINF:6.0,\n0.m4s?k=1\n#EXT-X-DISCONTINUITY\n#EXT-X-MAP:URI=\"p1/init.mp4?k=1\"\n#EXTINF:6.0,\np1/0.m4s?k=1\n#EXT-X-ENDLIST\n"
        );
    }
    #[test]
    fn words_come_later() {
        let t = "\u{feff}1\n00:00:01,000 --> 00:59:59,500\nOne --> two\n";
        assert_eq!(later(t, 3_600_500, true), "1\n01:00:01,500 --> 02:00:00,000\nOne --> two\n\n");
        assert_eq!(later("WEBVTT\n\n00:01.000 --> 00:02.000 align:start\nA\n", 60_000, false), "\n00:01:01.000 --> 00:01:02.000 align:start\nA\n\n");
        assert_eq!((clock("x", 1), clock("99999999999999999999:00.000", 1)), (None, None));
    }
}
