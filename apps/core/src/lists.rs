//! What a service has, as it was sent: categories and titles with their names taken apart. The same as the writer in Sync.java, but in memory.

use crate::java::{clip, decimal, lower, number, trim, upper};
use crate::json;
use crate::names::{self, Name, mark};
use crate::{Kind, Problem, read_name};
use std::collections::{HashMap, HashSet};
use std::io::{self, BufRead};

/// A category of a service.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Category {
    pub service: u16,
    pub kind: Kind,
    pub id: String,
    pub name: String,
    /// An index into [`names::LANGUAGES`].
    pub language: u8,
    /// One bit for each of [`names::GENRES`].
    pub genres: u32,
    pub adult: bool,
    /// How many titles it has.
    pub count: u32,
    /// What its name says about all of its titles, as in "4K | CRIME" and "FR | VOSTFR".
    pub quality: u8,
    pub subtitles: bool,
}

/// An episode that a playlist lists by itself.
#[derive(Clone, Debug, PartialEq)]
pub struct PlaylistEpisode {
    /// The `id` of its show.
    pub show: String,
    pub season: i32,
    pub number: i32,
    pub id: String,
    pub title: String,
    pub url: String,
}

/// A part of the one long text that holds all words of a list. A string of its own for each would take three times the memory.
#[derive(Clone, Copy, Default, PartialEq)]
pub(crate) struct Span {
    pub at: u32,
    pub len: u32,
}

#[derive(Clone, Default)]
pub(crate) struct Entry {
    pub xid: Span,
    pub name: Span,
    pub icon: Span,
    pub url: Span,
    pub about: Span,
    pub added: i32,
    pub genres: u32,
    pub num: i32,
    pub rating: f32,
    /// Places in `words`; 0 for none.
    pub epg: u32,
    pub tag: u32,
    pub ext: u32,
    pub cat: u32,
    pub year: i16,
    pub extra: u16,
    pub kind: Kind,
    pub language: u8,
    pub quality: u8,
    /// How many days a channel can go back. For films and shows it is TMDB's number, where the service says it: channels have none.
    pub archive: u32,
    pub season: u8,
    pub adult: bool,
}

/// The titles of one service: of one kind, or everything in a playlist. Never changes once read, so a catalog can share it.
#[derive(Default)]
pub struct List {
    pub(crate) service: u16,
    pub(crate) cats: Vec<Category>,
    pub(crate) rows: Vec<Entry>,
    pub(crate) text: String,
    pub(crate) words: Vec<String>,
    pub(crate) episodes: Vec<PlaylistEpisode>,
    pub(crate) guide: String,
    pub(crate) wanted: Vec<(String, Headers)>,
    pub(crate) complete: bool,
}

/// What a playlist says its servers want to be told; either may be empty.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Headers {
    pub user_agent: String,
    pub referer: String,
}

/// Only how much there is: addresses in playlists have logins in them.
impl std::fmt::Debug for List {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "List of {} titles", self.rows.len())
    }
}

impl List {
    /// How many titles there are; versions count one by one.
    pub fn len(&self) -> usize {
        self.rows.len()
    }
    pub fn has(&self, kind: Kind) -> bool {
        self.rows.iter().any(|r| r.kind == kind)
    }
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }
    /// False when the connection was cut each time and only a part came.
    pub fn complete(&self) -> bool {
        self.complete
    }
    pub fn categories(&self) -> Vec<Category> {
        self.cats.iter().filter(|c| c.count > 0).cloned().collect()
    }
    /// The episodes of a show in a playlist.
    pub fn episodes(&self, show: &str) -> Vec<PlaylistEpisode> {
        let mut l: Vec<_> = self.episodes.iter().filter(|e| e.show == show).cloned().collect();
        l.sort_by_key(|e| (e.season, e.number));
        l
    }
    pub fn all_episodes(&self) -> &[PlaylistEpisode] {
        &self.episodes
    }
    /// The address of the guide a playlist names, or "".
    pub fn guide_url(&self) -> &str {
        &self.guide
    }
    /// Which of these titles, by their "service:kind:id", are for adults.
    pub fn adult_among(&self, of: &HashSet<String>) -> Vec<String> {
        self.rows.iter().filter(|r| r.adult).map(|r| format!("{}:{}:{}", self.service, r.kind as u8, self.str(r.xid))).filter(|k| of.contains(k)).collect()
    }
    /// What the server of this address wants to be told, as the playlist says.
    pub fn headers_for(&self, url: &str) -> Option<Headers> {
        let host = crate::address::host(url)?;
        self.wanted.iter().rev().find(|x| x.0 == host).map(|x| x.1.clone())
    }
    /// Memory in bytes.
    pub fn memory(&self) -> usize {
        self.text.capacity() + self.rows.capacity() * size_of::<Entry>() + self.words.iter().map(|w| w.capacity() + size_of::<String>()).sum::<usize>()
    }

    #[cfg(test)]
    pub(crate) fn first_title(self) -> crate::Title {
        let c = crate::Catalog::new(vec![std::sync::Arc::new(self)], &crate::CatalogOptions::default());
        c.get(0).unwrap()
    }
    pub(crate) fn str(&self, s: Span) -> &str {
        &self.text[s.at as usize..(s.at + s.len) as usize]
    }
    pub(crate) fn word(&self, w: u32) -> Option<&str> {
        (w > 0).then(|| self.words[w as usize].as_str())
    }
}

/// Fills a [`List`].
pub(crate) struct Writer {
    pub list: List,
    cats: HashMap<(Kind, String), usize>,
    words: HashMap<String, u32>,
    genres: HashMap<String, u32>,
}

/// Everything known about one title.
#[derive(Default)]
pub(crate) struct Facts<'a> {
    pub cat: Option<&'a str>,
    pub icon: Option<&'a str>,
    pub rating: f32,
    pub added: i64,
    pub adult: bool,
    pub num: i32,
    pub archive: i32,
    pub epg: Option<&'a str>,
    pub genre: Option<&'a str>,
    pub ext: Option<&'a str>,
    pub url: Option<&'a str>,
    pub about: &'a str,
}

const WANT_CAT: &[&str] = &["category_id", "category_name"];
const WANT: &[&str] = &[
    "num",
    "name",
    "title",
    "stream_id",
    "series_id",
    "stream_icon",
    "cover",
    "rating",
    "added",
    "last_modified",
    "category_id",
    "container_extension",
    "tv_archive",
    "tv_archive_duration",
    "epg_channel_id",
    "direct_source",
    "is_adult",
    "plot",
    "cast",
    "genre",
    "director",
    "releaseDate",
    "release_date",
    "year",
    "tmdb",
    "tmdb_id",
];

impl Writer {
    pub fn new(service: u16) -> Writer {
        Writer { list: List { service, words: vec![String::new()], ..List::default() }, cats: HashMap::new(), words: HashMap::new(), genres: HashMap::new() }
    }

    pub fn categories(&mut self, kind: Kind, b: impl BufRead) -> io::Result<()> {
        json::rows(b, WANT_CAT, |r| {
            if let (Some(id), Some(name)) = (r.get("category_id"), r.get("category_name")) {
                self.category(kind, id, name);
            }
            Ok(())
        })
    }

    pub fn streams(&mut self, kind: Kind, b: impl BufRead, mut on: impl FnMut(usize) -> io::Result<()>) -> io::Result<()> {
        json::rows(b, WANT, |r| {
            self.stream(kind, r);
            on(self.list.rows.len())
        })
    }

    /// Empty, but with these categories.
    pub fn with_categories(l: &List) -> Writer {
        let mut w = Writer::new(l.service);
        w.list.cats = l.cats.clone();
        w.cats = l.cats.iter().enumerate().map(|(i, c)| ((c.kind, c.id.clone()), i)).collect();
        w
    }

    pub fn category(&mut self, kind: Kind, id: &str, name: &str) {
        let key = (kind, id.to_string());
        if self.cats.contains_key(&key) {
            return;
        }
        self.cats.insert(key, self.list.cats.len());
        let shown = names::category_name(name);
        self.list.cats.push(Category {
            service: self.list.service,
            kind,
            id: id.into(),
            language: crate::regions::of_channel(kind, names::category_language(name), name),
            genres: names::genres(&shown),
            name: shown,
            adult: names::is_adult(name),
            count: 0,
            quality: if kind == Kind::Live { 0 } else { read_name(name, Kind::Live).quality },
            subtitles: upper(name).contains("VOST"),
        });
    }

    fn stream(&mut self, kind: Kind, r: &json::Row) {
        let Some(id) = r.get(if kind == Kind::Series { "series_id" } else { "stream_id" }) else { return };
        let blank = |s: &&str| !trim(s).is_empty();
        let Some(raw) = r.get("name").filter(blank).or(r.get("title")).filter(blank) else { return };
        if is_heading(raw) {
            return;
        }
        let mut n = read_name(raw, kind);
        if n.year == 0 && kind != Kind::Live {
            let long = |k| r.get(k).filter(|y| crate::java::len16(y) >= 4);
            if let Some(y) = long("year").or(long("releaseDate")).or(long("release_date")) {
                n.year = number(Some(clip(y, 4))) as i32;
                n.extra |= mark::GUESS;
            }
        }
        let about = about(r.get("plot"), r.get("cast"), r.get("director"));
        self.put(
            kind,
            id,
            n,
            Facts {
                cat: r.get("category_id"),
                icon: r.get(if kind == Kind::Series { "cover" } else { "stream_icon" }),
                rating: decimal(r.get("rating")),
                added: number(r.get("added").or(r.get("last_modified"))),
                adult: r.get("is_adult") == Some("1"),
                num: number(r.get("num")) as i32,
                archive: if kind != Kind::Live {
                    i32::try_from(number(r.get("tmdb").or(r.get("tmdb_id")))).unwrap_or(0)
                } else if number(r.get("tv_archive")) > 0 {
                    (number(r.get("tv_archive_duration")) as i32).max(1)
                } else {
                    0
                },
                epg: r.get("epg_channel_id"),
                genre: r.get("genre"),
                ext: r.get("container_extension"),
                url: r.get("direct_source"),
                about: &about,
            },
        );
    }

    /// A title whose parts were read elsewhere. `year` is what the service says beside the name.
    pub fn titled(&mut self, kind: Kind, id: &str, raw: &str, year: &str, f: Facts) {
        if id.is_empty() || trim(raw).is_empty() || is_heading(raw) {
            return;
        }
        let mut n = read_name(raw, kind);
        if n.year == 0 && kind != Kind::Live && year.len() == 4 {
            n.year = number(Some(year)) as i32;
            n.extra |= mark::GUESS;
        }
        self.put(kind, id, n, f);
    }

    fn text(&mut self, s: &str) -> Span {
        if s.is_empty() || self.list.text.len() + s.len() > u32::MAX as usize {
            return Span::default();
        }
        let at = self.list.text.len() as u32;
        self.list.text.push_str(s);
        Span { at, len: s.len() as u32 }
    }

    fn word(&mut self, s: Option<&str>) -> u32 {
        let Some(s) = s.filter(|s| !s.is_empty()) else { return 0 };
        if let Some(&i) = self.words.get(s) {
            return i;
        }
        let i = self.list.words.len() as u32;
        self.list.words.push(s.into());
        self.words.insert(s.into(), i);
        i
    }

    pub fn put(&mut self, kind: Kind, id: &str, n: Name, f: Facts) {
        // Without a string of its own for each question.
        let cat = f.cat.and_then(|c| self.cats.get(&(kind, c.to_string())).copied());
        let mut g = match f.genre {
            None | Some("") => 0,
            Some(x) => match self.genres.get(x) {
                Some(&g) => g,
                None => {
                    let g = names::genres(x);
                    self.genres.insert(x.into(), g);
                    g
                }
            },
        };
        let (mut language, mut quality, mut extra, mut adult) = (n.language, n.quality, n.extra, f.adult);
        if let Some(c) = cat {
            let c = &mut self.list.cats[c];
            c.count += 1;
            g |= c.genres;
            if language == 0 {
                language = c.language;
            }
            if quality == 0 {
                quality = c.quality;
            }
            if c.subtitles {
                extra |= mark::SUBS;
            }
            adult |= c.adult;
        }
        language = crate::regions::of_channel(kind, language, &n.title);
        let rating = f.rating.min(10.0);
        let e = Entry {
            xid: self.text(id),
            name: self.text(&n.title),
            icon: self.text(f.icon.unwrap_or("")),
            url: self.text(f.url.unwrap_or("")),
            about: self.text(f.about),
            added: f.added.min(i32::MAX as i64) as i32,
            genres: g,
            num: f.num,
            rating: if rating.is_nan() { 0.0 } else { rating },
            epg: self.word(f.epg.map(|e| lower(trim(e))).as_deref()),
            tag: self.word(n.tag.as_deref()),
            ext: self.word(f.ext),
            cat: self.word(f.cat),
            year: n.year as i16,
            extra,
            kind,
            language,
            quality,
            archive: if kind == Kind::Live { f.archive.clamp(0, 9999) } else { f.archive.max(0) } as u32,
            season: n.season,
            adult,
        };
        self.list.rows.push(e);
    }

    pub fn finish(mut self, complete: bool) -> List {
        self.list.complete = complete;
        self.list.rows.shrink_to_fit();
        self.list.text.shrink_to_fit();
        self.list
    }
}

/// "##### SPORT #####" is a heading, not a channel.
fn is_heading(raw: &str) -> bool {
    use crate::java::is_space;
    if raw.contains(['\n', '\r', '\u{85}', '\u{2028}', '\u{2029}']) || !raw.starts_with(|c: char| "#=-*".contains(c) || is_space(c)) {
        return false;
    }
    let t = raw.trim_end_matches(is_space);
    let signs = t.len() - t.trim_end_matches(['#', '=', '*']).len();
    signs >= 2 && t.len() >= 3
}

/// The story on the first line, the people on the second: a search looks for names only.
pub(crate) fn about(plot: Option<&str>, cast: Option<&str>, director: Option<&str>) -> String {
    let mut a = trim(&clip(plot.unwrap_or(""), 260).replace('\n', " ")).to_string();
    let people: Vec<&str> = [cast, director].into_iter().flatten().map(trim).filter(|s| !s.is_empty()).collect();
    if !people.is_empty() {
        a.push('\n');
        a.push_str(&people.join(". ").replace('\n', " "));
    }
    a
}

// ---------------------------------------------------------------- playlists

mod rx {
    crate::java::rx! {
        ATTR = new("([a-zA-Z0-9_-]+)=(?:\"([^\"]*)\"|'([^']*)')", false);
        BARE = new("([a-zA-Z0-9_-]+)=([^\\s\"']+)", false);
    }
    pub(super) fn attributes(l: &str, bare: bool, mut on: impl FnMut(String, &str)) -> usize {
        let mut from = 0;
        let rx = if bare { &*BARE } else { &*ATTR };
        while let Some(m) = rx.find_at(l, from) {
            on(crate::java::lower(m.str(1)), m.get(2).or(m.get(3)).unwrap_or(""));
            from = m.end();
        }
        from
    }
}

/// Java's `Uri.decode`.
fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut o = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = |k: usize| b.get(k).and_then(|x| (*x as char).to_digit(16));
        if b[i] == b'%'
            && let (Some(h), Some(l)) = (hex(i + 1), hex(i + 2))
        {
            o.push((h * 16 + l) as u8);
            i += 3;
        } else {
            o.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&o).into_owned()
}

fn after<'a>(l: &'a str, start: &str) -> Option<&'a str> {
    l.get(..start.len()).filter(|x| x.eq_ignore_ascii_case(start)).map(|_| &l[start.len()..])
}

fn is_address(l: &str) -> bool {
    l.split_once("://").is_some_and(|(p, x)| ["http", "https", "rtmp", "rtmps", "rtsp", "udp", "rtp", "mms"].iter().any(|k| p.eq_ignore_ascii_case(k)) && x.starts_with(|c| !crate::java::is_space(c)))
}

/// Reads a playlist (M3U) line by line. `on` is told how many entries there were and may stop it.
pub(crate) fn playlist(w: &mut Writer, mut b: impl BufRead, mut on: impl FnMut(usize) -> io::Result<()>) -> io::Result<()> {
    let mut shows: HashMap<String, String> = HashMap::new();
    let mut taken = std::collections::HashSet::new();
    let mut a: HashMap<String, String> = HashMap::new();
    let (mut name, mut group, mut agent, mut from): (Option<String>, Option<String>, Option<String>, Option<String>) = Default::default();
    let (mut n, mut line) = (0, Vec::new());
    loop {
        line.clear();
        let end = io::Read::take(&mut b, 1 << 20).read_until(b'\n', &mut line);
        if line.is_empty() {
            return end.map(|_| ());
        }
        let cut = end.err();
        let text = String::from_utf8_lossy(&line);
        for l in text.split('\r') {
            let l = trim(l);
            let l = l.strip_prefix('\u{feff}').unwrap_or(l);
            if l.starts_with("#EXTM3U") {
                rx::attributes(l, false, |k, v| {
                    let first = trim(v.split(',').next().unwrap_or(""));
                    if matches!(k.as_str(), "url-tvg" | "x-tvg-url" | "tvg-url") && !first.is_empty() {
                        w.list.guide = first.into();
                    }
                });
            } else if l.starts_with("#EXT-X-TARGETDURATION") && w.list.rows.is_empty() {
                return Ok(()); // the pieces of one stream, not a list of channels
            } else if l.starts_with("#EXTINF") {
                a.clear();
                let end = rx::attributes(l, false, |k, v| {
                    a.insert(k, v.into());
                });
                let c = l[end..].find(',').map(|i| i + end);
                if let Some(c) = c.filter(|&c| end == 0 && c > 0) {
                    rx::attributes(&l[..c], true, |k, v| {
                        a.insert(k, v.into());
                    });
                }
                let said = c.map_or("", |c| trim(&l[c + 1..]));
                name = if said.is_empty() { a.get("tvg-name").cloned() } else { Some(said.into()) };
                if let Some(g) = a.get("group-title") {
                    group = Some(g.clone());
                }
            } else if let Some(x) = after(l, "#EXTVLCOPT:http-user-agent=") {
                agent = Some(x.into());
            } else if let Some(x) = after(l, "#EXTVLCOPT:http-referrer=") {
                from = Some(x.into());
            } else if let Some(x) = l.strip_prefix("#EXTGRP:") {
                group = Some(trim(x).into());
            } else if !l.is_empty() && !l.starts_with('#') && (name.is_some() || is_address(l)) {
                let key = format!("{:x}", crate::java::hash_code(l)); // the same as on the TV
                let mut l = l;
                if let Some(bar) = l.find('|').filter(|&i| i > 0) {
                    // "address|User-Agent=...": the rest is not part of the address
                    for (k, v) in l[bar + 1..].split('&').filter_map(|o| o.split_once('=')) {
                        match trim(k) {
                            k if k.eq_ignore_ascii_case("User-Agent") => agent = Some(decode(v)),
                            k if k.eq_ignore_ascii_case("Referer") => from = Some(decode(v)),
                            _ => {}
                        }
                    }
                    l = trim(&l[..bar]);
                }
                if agent.is_some() || from.is_some() {
                    let clean = |s: Option<String>| s.unwrap_or_default().chars().filter(|c| (' '..='~').contains(c)).collect::<String>().trim().to_string();
                    let h = Headers { user_agent: clean(agent.take()), referer: clean(from.take()) };
                    if let Some(host) = crate::address::host(l).filter(|_| h != Headers::default() && w.list.wanted.len() < 500) {
                        match w.list.wanted.iter_mut().find(|x| x.0 == host) {
                            Some(x) => x.1 = h,
                            None => w.list.wanted.push((host, h)),
                        }
                    }
                }
                let bare = l.split(['?', '#']).next().unwrap_or("");
                let name = match name.take().filter(|x| !x.is_empty()) {
                    Some(x) => x,
                    None => {
                        a.clear();
                        let u = decode(bare.trim_end_matches('/'));
                        let x = u.rsplit('/').next().unwrap_or("");
                        match x.rfind('.') {
                            Some(i) if i > 0 && (2..=4).contains(&(x.len() - i - 1)) && x[i + 1..].bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') => x[..i].to_string(),
                            _ => x.to_string(),
                        }
                    }
                };
                let path = lower(bare);
                let file = path.rsplit_once('.').is_some_and(|x| ["mkv", "mp4", "avi", "mov", "m4v", "webm", "wmv", "flv"].contains(&x.1)) || path.contains("/movie/") || path.contains("/series/");
                let part = if file { names::read_episode(&name).filter(|e| !trim(&e.0).is_empty()) } else { None };
                let cat = group.take().filter(|g| !g.is_empty()).unwrap_or_else(|| "Other".into());
                let kind = if !file {
                    Kind::Live
                } else if part.is_some() {
                    Kind::Series
                } else {
                    Kind::Movie
                };
                w.category(kind, &cat, &cat);
                n += 1;
                on(n)?;
                let get = |k: &str| a.get(k).map(String::as_str);
                let icon = get("tvg-logo");
                if let Some((show, season, number, title)) = part {
                    let t = read_name(&show, Kind::Series);
                    let plain = names::same(&t.title);
                    let which = format!("{plain}/{}/{}/{}", if t.language > 0 { t.language } else { names::category_language(&cat) }, t.quality, t.extra);
                    let id = match shows.get(&which) {
                        Some(id) => id.clone(),
                        None => {
                            // each language is a show of its own; the first one keeps the plain name
                            let id = if taken.contains(&plain) { which.clone() } else { plain };
                            taken.insert(id.clone());
                            shows.insert(which, id.clone());
                            w.put(kind, &id, t, Facts { cat: Some(&cat), icon, num: n as i32, ..Facts::default() });
                            id
                        }
                    };
                    w.list.episodes.push(PlaylistEpisode { show: id, season, number, id: key, title, url: l.into() });
                } else {
                    let days = number(get("catchup-days").or(get("tvg-rec"))) as i32;
                    let source = get("catchup-source");
                    let f = Facts {
                        cat: Some(&cat),
                        icon,
                        num: get("tvg-chno").map_or(n as i32, |x| number(Some(x)) as i32),
                        archive: if source.is_some() || days > 0 { days.max(1) } else { 0 },
                        epg: get("tvg-id"),
                        ext: source,
                        url: Some(l),
                        ..Facts::default()
                    };
                    w.put(kind, &key, read_name(&name, kind), f);
                }
            }
        }
        if let Some(e) = cut {
            return Err(e);
        }
    }
}

/// Reads a playlist from anywhere.
pub fn read_playlist(service: u16, b: impl BufRead) -> Result<List, Problem> {
    let mut w = Writer::new(service);
    let r = playlist(&mut w, b, |_| Ok(()));
    if w.list.rows.is_empty() {
        return Err(Problem::no_channels());
    }
    Ok(w.finish(r.is_ok()))
}

/// Reads a service's own answers from anywhere: its categories of one kind, and the titles in them.
pub fn read_lists(service: u16, kind: Kind, categories: impl BufRead, titles: impl BufRead) -> List {
    let mut w = Writer::new(service);
    let _ = w.categories(kind, categories);
    let r = w.streams(kind, titles, |_| Ok(()));
    w.finish(r.is_ok())
}
