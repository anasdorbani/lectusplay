//! What is popular, new, alike and well reviewed, matched to what the viewer has. Wikipedia, Wikidata and TVmaze always answer; TMDB, Trakt and OMDb add to that with a key of the viewer's own.
//! The same places and rules as Discover.java and Open.java. Every answer is kept in a file, so a page that opens only reads.

use crate::address::enc;
use crate::catalog::hash;
use crate::java::plain;
use crate::json::Json;
use crate::names::{GENRES, genres, same};
use crate::net::{self, Ask, Fail, Post};
use crate::{Cancel, Catalog, Episode, Filter, Kind, News, Order, Title, latest};
use fancy_regex::Regex as Fancy;
use jiff::{Timestamp, ToSpan, civil::Date, tz::TimeZone};
use regex::Regex;
use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex, RwLock};
use std::time::{Duration, Instant, SystemTime};

/// Nothing about the viewer or the device.
const AGENT: &str = "LectusPlay/1.0 (TV app)";
const HOUR: u64 = 3600;
const HALF_DAY: u64 = 12 * HOUR;
const WEEK: u64 = 7 * 24 * HOUR;
/// So long a place that did not answer is not asked again.
const SILENT: Duration = Duration::from_secs(30);
const EVER: u64 = u64::MAX;
/// As many as fit in a row.
const ROW: usize = 40;

/// Keys of the viewer's own, or "".
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Keys {
    pub tmdb: String,
    pub omdb: String,
    /// Trakt's "client ID".
    pub trakt: String,
}

/// A title as some place outside knows it.
#[derive(Clone, Debug, Default, PartialEq)]
struct Card {
    kind: Kind,
    /// TMDB's number, or 0.
    id: i32,
    genres: u32,
    year: i32,
    rating: f32,
    name: String,
    /// In its own language.
    other: String,
    about: String,
    article: String,
    note: String,
    /// The same title in the viewer's own services: its number in the catalog.
    mine: Option<u32>,
}

/// A row for a page, of titles the viewer has.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shelf {
    /// 0 the first page, 1 movies, 2 shows.
    pub page: u8,
    pub name: String,
    pub note: String,
    /// The genre it is a part of.
    pub genre: Option<u8>,
    /// Keys, each with a few words or "".
    pub titles: Vec<(String, String)>,
}

/// What a viewer wrote.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Review {
    pub who: String,
    pub from: String,
    pub day: String,
    pub text: String,
    /// Out of ten, or 0.
    pub mark: i32,
}

/// Everything outside places know of one title.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Told {
    /// Where from, and the mark as that place writes it, in a fixed order.
    pub marks: Vec<(String, String)>,
    pub reviews: Vec<Review>,
    pub critics: Vec<String>,
    pub plot: String,
    pub wide: String,
    /// A page at YouTube.
    pub trailer: String,
    pub cast: Vec<String>,
    pub director: String,
    /// Who is to be named for it.
    pub from: Vec<String>,
}

/// What to type at Trakt, and what to ask with meanwhile.
#[derive(Clone, Debug, Default)]
pub struct TraktCode {
    pub device: String,
    pub code: String,
    pub address: String,
    /// Seconds between two tries, and until the code ends.
    pub every: i32,
    pub lasts: i32,
}

/// Lets the app tell Trakt what is watched. Never show or log it.
#[derive(Clone, Default)]
pub struct TraktPass {
    pub token: String,
    pub refresh: String,
    /// Seconds from now.
    pub lasts: i32,
}

pub struct Discover {
    dir: PathBuf,
    /// Where the viewer is, for the day a film comes to cinemas: "CA".
    region: RwLock<String>,
    /// Only for tests: a server that stands in for all places.
    base: String,
    keys: RwLock<Keys>,
    stop: Cancel,
    files: Mutex<()>,
    /// Places that said it is too much, and until when nobody asks them.
    resting: Mutex<HashMap<String, Instant>>,
}

mod ages;
mod episodes;
mod first;
mod mark;
mod more;
mod person;
pub use episodes::{EpisodeTold, Played, SeasonTold};
pub use first::{First, Hero, Soon, arrived, films_on, in_lists};
pub use mark::{Mark, sorted as sorted_marks};
pub use more::{Award, Money, MoreTold, NextEpisode};
pub use person::{PersonTold, Work};

type Got<T> = Result<T, Fail>;

// ---- small things

fn words(p: &str) -> Regex {
    Regex::new(p).unwrap()
}
static FILM: LazyLock<Regex> = LazyLock::new(|| words(r"(?i)\bfilm\b"));
static SHOW: LazyLock<Regex> = LazyLock::new(|| {
    words(r"(?i)\b(television|tv|web|anime|streaming) (mini)?series\b|\bsitcom\b|\bminiseries\b|\b(drama|comedy|crime|thriller|fantasy|animated) series\b|\btelevision (show|sitcom|programme)\b")
});
static NOT: LazyLock<Regex> = LazyLock::new(|| {
    words(
        r"(?i)\b(actor|actress|director|producer|writer|filmmaker|composer|singer|critic|comedian|born|upcoming|film series|franchise|festival|awards?|soundtrack|character|video game|novel|studio|company|list of)\b",
    )
});
static YEAR: LazyLock<Regex> = LazyLock::new(|| words(r"\b(19[0-9][0-9]|20[0-9][0-9])\b"));
static IMDB: LazyLock<Regex> = LazyLock::new(|| words(r"^tt[0-9]{5,10}$"));

/// Our kinds from words such as "supernatural horror film"; nothing about news, animals or faith by accident.
fn kinds(w: &str) -> u32 {
    genres(w) & !(1 | 2 | 64 | 1 << 21 | 1 << 18)
}
fn first(s: &str, most: usize) -> &str {
    s.char_indices().nth(most).map_or(s, |(i, _)| &s[..i])
}
fn year(day: &str) -> i32 {
    day.get(..4).and_then(|y| y.parse().ok()).unwrap_or(0)
}
fn year_in(s: &str) -> Option<i32> {
    YEAR.find(s).and_then(|m| m.as_str().parse().ok())
}
fn whole(url: &str) -> String {
    if url.starts_with("http") { url.into() } else { String::new() }
}
fn list(j: Option<&Json>) -> &[Json] {
    if let Some(Json::List(l)) = j { l } else { &[] }
}
fn number(j: &Json, k: &str) -> f64 {
    j.text(k).trim().parse().unwrap_or(0.0)
}
fn text(s: impl Into<String>) -> Json {
    Json::Text(s.into())
}
fn object<const N: usize>(l: [(&str, Json); N]) -> Json {
    Json::Object(l.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}
fn read(s: &str) -> Got<Json> {
    Json::read(s.as_bytes()).map_err(|_| Fail::Bad)
}

fn quote(s: &str, o: &mut String) {
    o.push('"');
    for c in s.chars() {
        match c {
            '"' | '\\' => o.extend(['\\', c]),
            c if c < ' ' => *o += &format!("\\u{:04x}", c as u32),
            c => o.push(c),
        }
    }
    o.push('"');
}
fn written(j: &Json, o: &mut String) {
    match j {
        Json::Null => *o += "null",
        Json::Bool(b) => *o += if *b { "true" } else { "false" },
        Json::Number(n) => *o += n,
        Json::Text(s) => quote(s, o),
        Json::List(l) => {
            o.push('[');
            for (i, x) in l.iter().enumerate() {
                if i > 0 {
                    o.push(',');
                }
                written(x, o);
            }
            o.push(']');
        }
        Json::Object(l) => {
            o.push('{');
            for (i, (k, x)) in l.iter().enumerate() {
                if i > 0 {
                    o.push(',');
                }
                quote(k, o);
                o.push(':');
                written(x, o);
            }
            o.push('}');
        }
    }
}
fn write(j: &Json) -> String {
    let mut o = String::new();
    written(j, &mut o);
    o
}

/// Text without the marks of a web page.
fn unmarked(html: &str) -> String {
    static TAG: LazyLock<Regex> = LazyLock::new(|| words("<[^>]{1,300}>"));
    TAG.replace_all(html, "").replace("&quot;", "\"").replace("&#39;", "'").replace("&nbsp;", " ").replace("&amp;", "&").trim().into()
}
/// What a viewer wrote, without the signs for bold and the like.
fn tidy(s: &str) -> String {
    static MARKS: LazyLock<Fancy> = LazyLock::new(|| Fancy::new(r"<[^>]{1,200}>|\[/?spoiler\]|[*_]{1,3}(?=\S)|(?<=\S)[*_]{1,3}").unwrap());
    static LINES: LazyLock<Regex> = LazyLock::new(|| words("\n{3,}"));
    LINES.replace_all(&MARKS.replace_all(&s.replace('\r', ""), ""), "\n\n").trim().into()
}

/// Today in the world's time, or some days before.
fn day(back: i64) -> Date {
    let d = Timestamp::now().to_zoned(TimeZone::UTC).date();
    d.checked_sub(back.days()).unwrap_or(d)
}

// ---- TMDB's own numbers for what we call Action, Comedy and so on: for movies, then for shows
const KINDS: [(u8, i32, i32); 21] = [
    (3, 10751, 10751),
    (2, 16, 10762),
    (4, 10402, 0),
    (5, 99, 99),
    (7, 28, 10759),
    (8, 35, 35),
    (9, 18, 18),
    (10, 27, 0),
    (11, 53, 9648),
    (12, 80, 80),
    (13, 878, 10765),
    (14, 10749, 0),
    (15, 37, 37),
    (16, 10752, 10768),
    (17, 16, 16),
    (19, 0, 10764),
    (0, 0, 10763),
    (7, 12, 0),
    (13, 14, 0),
    (16, 36, 0),
    (11, 9648, 0),
];
fn theirs(k: &(u8, i32, i32), kind: Kind) -> i32 {
    if kind == Kind::Movie { k.1 } else { k.2 }
}
fn word(kind: Kind) -> &'static str {
    if kind == Kind::Movie { "movie" } else { "tv" }
}

/// Takes turns between lists, so that no single place decides. The same title from two places becomes one, with the best of both.
fn mix(all: Vec<Vec<Card>>) -> Vec<Card> {
    let mut l: Vec<Card> = vec![];
    let mut by: HashMap<(Kind, String, i32), usize> = HashMap::new();
    for i in 0..all.iter().map(Vec::len).max().unwrap_or(0) {
        for c in all.iter().filter_map(|a| a.get(i)) {
            let n = same(&c.name);
            let had = (-1..=1).find_map(|y| by.get(&(c.kind, n.clone(), c.year + y)).copied());
            let Some(at) = had else {
                by.insert((c.kind, n, c.year), l.len());
                l.push(c.clone());
                continue;
            };
            let o = &mut l[at];
            if o.id == 0 {
                o.id = c.id;
            }
            if o.rating == 0.0 {
                o.rating = c.rating;
            }
            for (a, b) in [(&mut o.about, &c.about), (&mut o.article, &c.article), (&mut o.note, &c.note), (&mut o.other, &c.other)] {
                if a.is_empty() {
                    a.clone_from(b);
                }
            }
            o.genres |= c.genres;
        }
    }
    l
}

impl Catalog {
    /// Finds in one pass which of these the viewer has: the same name, and at most a year apart, since a remake is another film.
    fn find_cards(&self, cards: &mut [Card]) {
        let mut want: HashMap<u64, Vec<usize>> = HashMap::new();
        let mut names = Vec::with_capacity(cards.len());
        for (i, c) in cards.iter_mut().enumerate() {
            c.mine = None;
            let n = [same(&c.name), same(&c.other)];
            for s in n.iter().filter(|s| !s.is_empty()) {
                let l = want.entry(hash(s)).or_default();
                if l.last() != Some(&i) {
                    l.push(i);
                }
            }
            names.push(n);
        }
        let off = |y: i32, c: &Card| if y == 0 || c.year == 0 { 2 } else { (y - c.year).abs() };
        let names_of = self.hashes.iter().zip(&self.all).map(|(h, &t)| (h, t)).chain(self.called.iter().map(|(h, at)| (h, self.all[*at as usize])));
        for (h, t) in names_of {
            let Some(l) = want.get(h) else { continue };
            let n = &self.nodes[t as usize];
            for &i in l {
                let y = n.year as i32;
                if n.kind != cards[i].kind || y > 0 && cards[i].year > 0 && (y - cards[i].year).abs() > 1 || !names[i].iter().any(|s| !s.is_empty() && self.is_called(t, s)) {
                    continue;
                }
                let better = cards[i].mine.is_none_or(|o| off(y, &cards[i]) < off(self.nodes[o as usize].year as i32, &cards[i]));
                if better {
                    cards[i].mine = Some(t);
                }
            }
        }
    }

    /// Titles with the kinds, the people and the time of what somebody watched, the closest first; without any, the best rated.
    fn like(&self, of: &[Title], kind: Kind, most: usize) -> Vec<u32> {
        let fit = |i: &u32| !self.entry(*i).adult;
        if of.is_empty() {
            return self.filtered(&Filter { kind, order: Order::Rating, ..Default::default() }).into_iter().filter(fit).take(most).collect();
        }
        const VAGUE: u32 = 64 | 1 << 20 | 1 << 21;
        let share = 1.0 / of.len() as f32;
        let (mut genre, mut years, mut dated) = ([0f32; GENRES.len()], 0, 0);
        let mut people: HashMap<String, f32> = HashMap::new();
        let named = |s: &str| s.split([',', '.']).map(|w| plain(w.trim())).filter(|w| (2..=5).contains(&w.split(' ').count())).collect::<Vec<_>>();
        for t in of {
            let g = t.genres & !VAGUE;
            (0..genre.len()).filter(|i| g >> i & 1 == 1).for_each(|i| genre[i] += share / g.count_ones() as f32);
            if t.year > 0 {
                years += t.year;
                dated += 1;
            }
            for w in named(t.people.as_deref().unwrap_or("")).into_iter().take(8) {
                *people.entry(w).or_default() += 0.6 * share;
            }
        }
        let language = of[0].language;
        let spoken = of.iter().filter(|t| t.language == language).count() * 2 > of.len();
        let not: HashSet<u32> = of.iter().filter_map(|t| self.head(t.number)).map(|t| t.number).collect();
        let mut l: Vec<(i32, u32)> = self
            .filtered(&Filter { kind, ..Default::default() })
            .into_iter()
            .filter(|i| fit(i) && !not.contains(i))
            .map(|i| {
                let n = &self.nodes[i as usize];
                let shared: f32 = if people.is_empty() { 0.0 } else { named(self.people(i)).iter().filter_map(|w| people.get(w)).sum() };
                let mut s = shared.min(1.5) + n.rating * 0.04;
                let g = n.genres & !VAGUE;
                (0..genre.len()).filter(|k| g >> k & 1 == 1).for_each(|k| s += genre[k] / (g.count_ones() as f32).sqrt());
                if dated > 0 && n.year > 0 {
                    s += 0.3 - 0.01 * (n.year as i32 - years / dated).abs().min(30) as f32;
                }
                if spoken && self.chain(i).any(|v| self.entry(v).language == language) {
                    s += 0.15;
                }
                (-(s * 10000.0).round() as i32, i)
            })
            .collect();
        l.sort_unstable();
        l.into_iter().take(most).map(|x| x.1).collect()
    }

    /// The titles of these cards that are fit for a row, each once.
    fn mine(&self, l: &[Card]) -> Vec<(u32, String)> {
        let mut seen = HashSet::new();
        l.iter().filter_map(|c| c.mine.map(|t| (t, c.note.clone()))).filter(|(t, _)| !self.entry(*t).adult && seen.insert(*t)).collect()
    }
}

impl Discover {
    /// `dir` is a folder only for this. `base` is "", but for tests.
    pub fn open(dir: impl Into<PathBuf>, base: &str) -> Discover {
        let dir = dir.into();
        let _ = fs::create_dir_all(&dir);
        #[cfg(unix)]
        let _ = fs::set_permissions(&dir, std::os::unix::fs::PermissionsExt::from_mode(0o700));
        let old = |m: fs::Metadata| m.modified().ok().and_then(|t| t.elapsed().ok()).is_some_and(|d| d.as_secs() > 90 * 24 * HOUR);
        for f in fs::read_dir(&dir).into_iter().flatten().flatten() {
            if f.metadata().is_ok_and(old) {
                let _ = fs::remove_file(f.path());
            }
        }
        Discover { dir, region: RwLock::new("US".into()), base: base.into(), keys: RwLock::default(), stop: Cancel::new(), files: Mutex::default(), resting: Mutex::default() }
    }

    pub fn set_keys(&self, k: Keys) {
        *self.keys.write().unwrap() = k;
    }
    fn keys(&self) -> Keys {
        self.keys.read().unwrap().clone()
    }

    // ---- what is kept: one file for each answer, with its name in the first line

    fn file(&self, key: &str) -> PathBuf {
        self.dir.join(format!("{:016x}", hash(key)))
    }
    fn had(&self, key: &str, age: u64) -> Option<String> {
        let f = self.file(key);
        let old = fs::metadata(&f).ok()?.modified().ok()?;
        if age != EVER && SystemTime::now().duration_since(old).is_ok_and(|d| d.as_secs() > age) {
            return None;
        }
        let s = fs::read_to_string(f).ok()?;
        s.split_once('\n').filter(|x| x.0 == key).map(|x| x.1.to_string())
    }
    fn put(&self, key: &str, said: &str) {
        let _one = self.files.lock().unwrap();
        let (to, part) = (self.file(key), self.dir.join("part"));
        let all = || {
            let mut f = fs::File::create(&part)?;
            f.write_all(format!("{key}\n{said}").as_bytes())?;
            fs::rename(&part, &to)
        };
        let _: std::io::Result<()> = all();
    }

    /// The kept answer while it is fresh; otherwise a new one, and the old one when that fails. None when it is not there and may not be fetched.
    fn kept(&self, key: &str, age: u64, fetch: bool, make: impl FnOnce() -> Got<String>) -> Got<Option<String>> {
        if let Some(s) = self.had(key, if fetch { age } else { EVER }) {
            return Ok(Some(s));
        }
        if !fetch {
            return Ok(None);
        }
        match make() {
            Ok(s) => {
                self.put(key, &s);
                Ok(Some(s))
            }
            Err(e) => self.had(key, EVER).map(Some).ok_or(e),
        }
    }

    // ---- asking

    fn at(&self, name: &str, real: &str) -> String {
        if self.base.is_empty() { real.into() } else { format!("{}/{name}", self.base) }
    }
    fn wiki(&self) -> String {
        self.at("wiki", "https://en.wikipedia.org")
    }
    fn maze(&self) -> String {
        self.at("tvmaze", "https://api.tvmaze.com")
    }
    fn trakt(&self) -> String {
        self.at("trakt", "https://api.trakt.tv")
    }
    fn ask(&self, seconds: u64) -> Ask<'_> {
        Ask { agent: AGENT, headers: None, connect: Duration::from_secs(8), wait: Duration::from_secs(seconds), cancel: &self.stop }
    }
    fn text(&self, url: &str, seconds: u64) -> Got<String> {
        match self.polite(url, seconds, &Post { method: "GET", headers: &[], body: "" })? {
            // It is somewhere else now.
            (300..400, _) => net::text(url, &self.ask(seconds), 8 << 20).map(|b| String::from_utf8_lossy(&b).into_owned()),
            (200..300, b) => Ok(b),
            (code, _) => Err(Fail::Refused(code)),
        }
    }
    fn with(&self, url: &str, method: &str, headers: &[(&str, &str)], body: &str) -> Got<String> {
        match self.polite(url, 20, &Post { method, headers, body })? {
            (200..300, b) => Ok(b),
            (code, _) => Err(Fail::Refused(code)),
        }
    }
    /// A place that says it is too much is left alone as long as it wants, or a minute. A few seconds are waited for.
    fn polite(&self, url: &str, seconds: u64, p: &Post) -> Got<(u16, String)> {
        let ask = || net::send_all(url, &self.ask(seconds), p, 8 << 20);
        let text = |b: Vec<u8>| String::from_utf8_lossy(&b).into_owned();
        if p.method != "GET" {
            return ask().map(|(code, _, b)| (code, text(b)));
        }
        let place = match url.strip_prefix(&self.base).filter(|_| !self.base.is_empty()) {
            Some(rest) => rest.split('/').nth(1),
            None => url.split('/').nth(2),
        };
        let place = place.unwrap_or("").to_string();
        let resting = |new: Option<Instant>| {
            let mut l = self.resting.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(t) = new {
                l.insert(place.clone(), t);
            }
            l.get(&place).is_some_and(|t| *t > Instant::now())
        };
        for last in [false, true] {
            if resting(None) {
                return Err(Fail::Refused(429));
            }
            let (code, wait, b) = match ask() {
                Ok(x) => x,
                // Without internet everybody would wait here again and again.
                Err(e) if matches!(e, Fail::Unreachable | Fail::Unknown) || matches!(e, Fail::Silent) && seconds <= 20 => {
                    resting(Some(Instant::now() + SILENT));
                    return Err(e);
                }
                Err(e) => return Err(e),
            };
            if code != 429 && !(code == 503 && wait.is_some()) {
                return Ok((code, text(b)));
            }
            let wait = wait.unwrap_or(60).min(24 * HOUR);
            if last || wait > 5 {
                resting(Some(Instant::now() + Duration::from_secs(wait)));
                break;
            }
            std::thread::sleep(Duration::from_secs(wait));
        }
        Err(Fail::Refused(429))
    }
    fn sparql(&self, q: &str) -> Got<Json> {
        read(&self.text(&format!("{}/sparql?format=json&query={}", self.at("wikidata", "https://query.wikidata.org"), enc(q)), 70)?)
    }

    /// TMDB's answer, or None without a key or when it is not there and may not be fetched. The key is never part of what is kept.
    fn tmdb(&self, path: &str, query: &str, age: u64, fetch: bool) -> Got<Option<Json>> {
        let key = self.keys().tmdb;
        if key.is_empty() {
            return Ok(None);
        }
        let got = self.kept(&format!("tmdb/{path}?{query}"), age, fetch, || {
            let s = self.tmdb_call(path, query, &key)?;
            read(&s).map(|_| s)
        })?;
        got.map(|s| read(&s)).transpose()
    }
    fn tmdb_call(&self, path: &str, query: &str, key: &str) -> Got<String> {
        let at = format!("{}/3/{path}?", self.at("tmdb", "https://api.themoviedb.org"));
        // Short keys go in the address, long ones in a header.
        if key.len() < 60 {
            self.with(&format!("{at}api_key={}&{query}", enc(key)), "GET", &[], "")
        } else {
            self.with(&format!("{at}{query}"), "GET", &[("Authorization", &format!("Bearer {key}"))], "")
        }
    }
    /// None when the key works, otherwise what to say.
    pub fn check_tmdb(&self, key: &str) -> Option<String> {
        match self.tmdb_call("configuration", "", key) {
            Ok(_) => None,
            Err(Fail::Refused(401)) => Some("TMDB does not know this key. Copy the API key again.".into()),
            Err(Fail::Refused(_)) => Some("TMDB answered with an error. Try again later.".into()),
            Err(_) => Some("TMDB could not be reached. Check the internet connection.".into()),
        }
    }

    fn tmdb_card(o: &Json, kind: Kind) -> Card {
        let kind = match o.text("media_type").as_str() {
            "movie" => Kind::Movie,
            "tv" => Kind::Series,
            _ => kind,
        };
        let (n, other, d) = if kind == Kind::Movie { ("title", "original_title", "release_date") } else { ("name", "original_name", "first_air_date") };
        let mut g = 0;
        for x in list(o.get("genre_ids")) {
            let Json::Number(x) = x else { continue };
            // Animation is not only for children.
            KINDS.iter().filter(|k| k.0 != 2 && theirs(k, kind).to_string() == *x && x != "0").for_each(|k| g |= 1 << k.0);
        }
        Card {
            kind,
            id: o.int("id", 0),
            name: o.text(n),
            other: o.text(other),
            year: year(&o.text(d)),
            rating: number(o, "vote_average") as f32,
            about: o.text("overview"),
            genres: g,
            ..Default::default()
        }
    }

    fn tmdb_list(&self, path: &str, query: &str, kind: Kind, pages: i32, age: u64, fetch: bool) -> Got<Vec<Card>> {
        let mut l: Vec<Card> = vec![];
        let mut had = HashSet::new();
        for p in 1..=pages {
            let q = format!("{query}{}language=en-US&page={p}", if query.is_empty() { "" } else { "&" });
            let Some(o) = self.tmdb(path, &q, age, fetch)? else { break };
            let a = list(o.get("results"));
            for x in a.iter().filter(|x| x.text("adult") != "true" && x.text("media_type") != "person") {
                let c = Self::tmdb_card(x, kind);
                if !c.name.is_empty() && had.insert((c.kind, c.id)) {
                    l.push(c);
                }
            }
            if a.is_empty() || p >= o.int("total_pages", 1) {
                break;
            }
        }
        Ok(l)
    }

    /// What people on Trakt are watching at this moment.
    fn trending(&self, kind: Kind, fetch: bool) -> Got<Vec<Card>> {
        let id = self.keys().trakt;
        if id.is_empty() {
            return Ok(vec![]);
        }
        let (many, one) = if kind == Kind::Movie { ("movies", "movie") } else { ("shows", "show") };
        let got =
            self.kept(&format!("trakt/trending/{}", kind as u8), HALF_DAY, fetch, || self.with(&format!("{}/{many}/trending?limit=60&extended=full", self.trakt()), "GET", &trakt_head(&id), ""))?;
        let j = read(got.as_deref().unwrap_or("[]"))?;
        let card = |o: &Json| Card {
            kind,
            name: o.text("title"),
            year: o.int("year", 0),
            about: o.text("overview"),
            rating: number(o, "rating") as f32,
            genres: genres(&list(o.get("genres")).iter().map(|g| if let Json::Text(s) = g { s.as_str() } else { "" }).collect::<Vec<_>>().join(", ")) & !(1 | 2 | 64),
            id: o.get("ids").map_or(0, |i| i.int("tmdb", 0)),
            ..Default::default()
        };
        Ok(list(Some(&j)).iter().filter_map(|x| x.get(one)).map(card).collect())
    }

    // ---- Wikipedia: films and shows among the articles read most over the last days

    fn popular(&self, fetch: bool) -> Got<Vec<Card>> {
        let mut all: Vec<(i64, Card)> = vec![];
        let mut place: HashMap<String, usize> = HashMap::new();
        for back in 0..3 {
            let d = day(back).strftime("%Y/%m/%d").to_string();
            let got = self.kept(&format!("wiki/read/{d}"), if back == 0 { HALF_DAY } else { EVER }, fetch, || films(&self.text(&format!("{}/api/rest_v1/feed/featured/{d}", self.wiki()), 25)?));
            let got = match got {
                Err(e) if back == 2 && all.is_empty() => return Err(e),
                Err(_) | Ok(None) => continue,
                Ok(Some(s)) => read(&s)?,
            };
            for o in list(Some(&got)) {
                let (t, v) = (o.text("t"), o.int("v", 0) as i64);
                match place.get(&t) {
                    Some(&i) => all[i].0 += v,
                    None => {
                        place.insert(t.clone(), all.len());
                        all.push((v, article_card(&t, &o.text("d"), &o.text("x"))));
                    }
                }
            }
        }
        all.sort_by_key(|x| Reverse(x.0));
        Ok(all.into_iter().map(|x| x.1).collect())
    }

    // ---- Wikidata: new titles

    /// Titles that came out in the last year or so, most talked about first.
    fn latest(&self, kind: Kind, fetch: bool) -> Got<Vec<Card>> {
        let got = self.kept(&format!("wikidata/new/{}", kind as u8), 3 * 2 * HALF_DAY, fetch, || {
            let (is, when, least) = if kind == Kind::Movie { ("Q11424", "P577", 5) } else { ("Q5398426", "P580", 3) };
            let (from, to) = (day(400), day(0));
            let q = format!("SELECT DISTINCT ?f ?n WHERE{{?f wdt:P31 wd:{is};wdt:{when} ?d;wikibase:sitelinks ?n. FILTER(?d>\"{from}T00:00:00Z\"^^xsd:dateTime&&?d<\"{to}T00:00:00Z\"^^xsd:dateTime) FILTER(?n>{least})}}");
            self.described(&self.sparql(&q)?, when, &from.to_string()[..4], 200)
        })?;
        described_cards(got, kind)
    }

    /// Films of one kind by its Wikidata number, such as Christmas films, most known first.
    fn about(&self, genre: &str, fetch: bool) -> Got<Vec<Card>> {
        let got = self.kept(&format!("wikidata/about/{genre}"), 2 * WEEK, fetch, || {
            let least = if genre == "Q200092" { 45 } else { 14 };
            self.described(&self.sparql(&format!("SELECT DISTINCT ?f ?n WHERE{{?f wdt:P31 wd:Q11424;wdt:P136 wd:{genre};wikibase:sitelinks ?n. FILTER(?n>{least})}}"))?, "P577", "1900", 60)
        })?;
        described_cards(got, Kind::Movie)
    }

    /// Name, year, kinds and article of titles that are only numbers so far.
    fn described(&self, found: &Json, when: &str, since: &str, most: usize) -> Got<String> {
        let mut l: Vec<(String, i32)> = bindings(found).iter().map(|o| (value(o, "f"), value(o, "n").parse().unwrap_or(0))).collect();
        l.sort_by_key(|x| Reverse(x.1));
        l.truncate(most);
        if l.is_empty() {
            return Ok("[]".into());
        }
        let ids: String = l.iter().map(|x| format!(" wd:{}", x.0.rsplit('/').next().unwrap_or(""))).collect();
        let q = format!(
            "SELECT ?f ?l ?a (MIN(?d) AS ?y) (GROUP_CONCAT(DISTINCT ?gl;separator=\", \") AS ?g) WHERE{{VALUES ?f{{{ids}}} ?f rdfs:label ?l FILTER(lang(?l)=\"en\") OPTIONAL{{?f wdt:{when} ?d}} OPTIONAL{{?f wdt:P136/rdfs:label ?gl FILTER(lang(?gl)=\"en\")}} OPTIONAL{{?a schema:about ?f;schema:isPartOf <https://en.wikipedia.org/>}}}} GROUP BY ?f ?l ?a"
        );
        let j = self.sparql(&q)?;
        let mut out: Vec<(usize, Json)> = bindings(&j)
            .iter()
            .filter_map(|o| {
                let (at, y) = (l.iter().position(|x| x.0 == value(o, "f"))?, value(o, "y"));
                // An old film shown again in cinemas is not new.
                if y.len() < 4 || y.as_str() < since {
                    return None;
                }
                let page = value(o, "a").split_once("/wiki/").map_or(String::new(), |x| unescape(x.1).replace('_', " "));
                Some((at, object([("l", text(value(o, "l"))), ("y", text(&y[..4])), ("g", text(value(o, "g"))), ("a", text(page))])))
            })
            .collect();
        out.sort_by_key(|x| x.0);
        out.dedup_by_key(|x| x.0);
        Ok(write(&Json::List(out.into_iter().map(|x| x.1).collect())))
    }

    /// Adds the story from Wikipedia to cards that have none, up to 20 at a time.
    fn fill(&self, cards: &mut [Card]) -> Got<()> {
        let l: Vec<usize> = (0..cards.len()).filter(|&i| !cards[i].article.is_empty() && cards[i].about.is_empty()).take(20).collect();
        if l.is_empty() {
            return Ok(());
        }
        let names = l.iter().map(|&i| cards[i].article.as_str()).collect::<Vec<_>>().join("|");
        let url = format!("{}/w/api.php?action=query&format=json&formatversion=2&redirects=1&prop=extracts&exintro=1&explaintext=1&exlimit=20&titles={}", self.wiki(), enc(&names));
        let j = read(&self.kept(&format!("wiki/fill/{names}"), WEEK, true, || self.text(&url, 25))?.unwrap_or_default())?;
        let Some(q) = j.get("query") else { return Ok(()) };
        let back: HashMap<String, String> = list(q.get("redirects")).iter().map(|o| (o.text("to"), o.text("from"))).collect();
        for o in list(q.get("pages")) {
            let t = o.text("title");
            if let Some(&i) = l.iter().find(|&&i| cards[i].article == t || back.get(&t) == Some(&cards[i].article)) {
                cards[i].about = o.text("extract").replace('\n', " ");
            }
        }
        Ok(())
    }

    // ---- TVmaze: shows with an episode today or yesterday, best known first

    fn episodes(&self, fetch: bool) -> Got<Vec<Card>> {
        let got = self.kept("tvmaze/today", HALF_DAY, fetch, || {
            let (b, now, before) = (self.maze(), day(0), day(1));
            let mut seen = HashSet::new();
            let mut l: Vec<(i32, Json)> = vec![];
            let mut bad = None;
            for u in [format!("/schedule/web?date={now}"), format!("/schedule/web?date={before}"), format!("/schedule?country=US&date={before}"), format!("/schedule?country=GB&date={now}")] {
                let j = match self.text(&format!("{b}{u}"), 25).and_then(|s| read(&s)) {
                    Ok(j) => j,
                    Err(e) => {
                        bad = Some(e);
                        continue;
                    }
                };
                for e in list(Some(&j)) {
                    let Some(s) = e.get("_embedded").and_then(|x| x.get("show")).or_else(|| e.get("show")) else { continue };
                    if !matches!(s.text("type").as_str(), "Scripted" | "Animation" | "Documentary" | "Reality") || !seen.insert(s.int("id", 0)) {
                        continue;
                    }
                    let g = list(s.get("genres")).iter().map(|g| if let Json::Text(s) = g { s.as_str() } else { "" }).collect::<Vec<_>>().join(", ");
                    let r = s.get("rating").map_or(String::new(), |r| r.text("average"));
                    let o = object([
                        ("n", text(s.text("name"))),
                        ("y", text(s.text("premiered"))),
                        ("g", text(format!("{g} {}", s.text("type")))),
                        ("r", text(r)),
                        ("x", text(unmarked(&s.text("summary")))),
                        ("e", text(format!("{}/{}", e.int("season", 0), e.int("number", 0)))),
                    ]);
                    l.push((s.int("weight", 0), o));
                }
            }
            if let (true, Some(e)) = (l.is_empty(), bad) {
                return Err(e);
            }
            l.sort_by_key(|x| Reverse(x.0));
            Ok(write(&Json::List(l.into_iter().take(80).map(|x| x.1).collect())))
        })?;
        let j = read(got.as_deref().unwrap_or("[]"))?;
        let card = |o: &Json| {
            let e = o.text("e");
            let note = e.split_once('/').filter(|(s, n)| *n != "0" && s.len() < 4).map_or(String::new(), |(s, n)| format!("season {s}, episode {n}"));
            Card { kind: Kind::Series, name: o.text("n"), about: o.text("x"), rating: number(o, "r") as f32, year: year(&o.text("y")), genres: kinds(&o.text("g")), note, ..Default::default() }
        };
        Ok(list(Some(&j)).iter().map(card).collect())
    }

    /// A show at TVmaze, or None when it is another one of a similar name.
    fn maze_show(&self, name: &str, y: i32, more: &str) -> Got<Option<Json>> {
        match self.text(&format!("{}/singlesearch/shows?{more}q={}", self.maze(), enc(name)), 15) {
            Ok(s) => {
                let j = read(&s)?;
                let first = year(&j.text("premiered"));
                Ok((same(&j.text("name")) == same(name) && (y == 0 || first == 0 || (first - y).abs() < 2)).then_some(j))
            }
            Err(Fail::Refused(404)) => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// A wide picture of a show from TVmaze, or "".
    fn maze_wide(&self, name: &str, y: i32) -> Got<String> {
        let got = self.kept(&format!("tvmaze/wide/{}/{y}", same(name)), 2 * WEEK, true, || {
            let j = self.maze_show(name, y, "embed=images&")?;
            let images = j.as_ref().and_then(|j| j.get("_embedded")).and_then(|e| e.get("images"));
            Ok(list(images).iter().find(|x| x.text("type") == "background").and_then(|x| x.get("resolutions")?.get("original")).map_or(String::new(), |b| whole(&b.text("url"))))
        })?;
        Ok(got.unwrap_or_default())
    }

    // ---- rows

    /// Every place that answers; one that is down does not matter.
    fn gather(from: Vec<Got<Vec<Card>>>) -> Vec<Card> {
        mix(from.into_iter().filter_map(Result::ok).collect())
    }
    fn hot(&self, kind: Kind, fetch: bool) -> Vec<Card> {
        let w = word(kind);
        Self::gather(vec![
            self.tmdb_list(&format!("trending/{w}/week"), "", kind, 5, HALF_DAY, fetch),
            self.popular(fetch).map(|l| l.into_iter().filter(|c| c.kind == kind).collect()),
            self.trending(kind, fetch),
            self.tmdb_list(&format!("{w}/popular"), "", kind, 3, HALF_DAY, fetch),
        ])
    }
    fn out(&self, kind: Kind, fetch: bool) -> Vec<Card> {
        Self::gather(vec![
            self.tmdb_list(if kind == Kind::Movie { "movie/now_playing" } else { "tv/on_the_air" }, "", kind, 5, HALF_DAY, fetch),
            if kind == Kind::Series { self.episodes(fetch) } else { Ok(vec![]) },
            self.latest(kind, fetch),
        ])
    }
    fn typed(&self, kind: Kind, genre: u8, fetch: bool) -> Vec<Card> {
        let ask = |k: &(u8, i32, i32)| {
            let q = format!("sort_by=popularity.desc&include_adult=false&vote_count.gte=50&with_genres={}", theirs(k, kind));
            self.tmdb_list(&format!("discover/{}", word(kind)), &q, kind, 2, 2 * HALF_DAY, fetch).unwrap_or_default()
        };
        KINDS.iter().filter(|k| k.0 == genre && theirs(k, kind) != 0).flat_map(ask).collect()
    }
    /// What fits the time of year: its name, Wikidata's number, and a word its story must begin with.
    fn time_of_year() -> Option<(&'static str, &'static str, &'static str)> {
        let d = day(0);
        match (d.month(), d.day()) {
            (12, _) => Some(("Christmas movies", "Q28026639", "Christmas")),
            (10, 15..) => Some(("Scary movies", "Q200092", "")),
            _ => None,
        }
    }

    /// Fetches what has become old, some at a time. True when anything is there to make rows of. Takes up to a minute or two: not on the way to a page.
    pub fn fetch(&self, c: &Catalog) -> bool {
        let mut work: Vec<Box<dyn FnOnce() -> bool + Send + '_>> = vec![];
        for kind in [Kind::Movie, Kind::Series] {
            work.push(Box::new(move || !self.hot(kind, true).is_empty()));
            work.push(Box::new(move || !self.out(kind, true).is_empty()));
            if !self.keys().tmdb.is_empty() {
                for g in most_kinds(c, kind).into_iter().take(14) {
                    work.push(Box::new(move || !self.typed(kind, g, true).is_empty()));
                }
            }
        }
        if let Some((_, q, _)) = Self::time_of_year() {
            work.push(Box::new(move || self.about(q, true).is_ok_and(|l| !l.is_empty())));
        }
        work.reverse();
        let work = Mutex::new(work);
        std::thread::scope(|s| {
            let l: Vec<_> = (0..4)
                .map(|_| {
                    s.spawn(|| {
                        let mut any = false;
                        loop {
                            let next = work.lock().unwrap().pop();
                            let Some(f) = next else { return any };
                            any |= f();
                        }
                    })
                })
                .collect();
            l.into_iter().fold(false, |a, t| a | t.join().unwrap_or(false))
        })
    }

    /// Works out all rows from what is kept, and keeps them too. With `outside` off only what the viewer's own lists say. Fetches nothing but the story of films for the season.
    pub fn make(&self, c: &Catalog, outside: bool) -> Vec<Shelf> {
        let mut l = vec![];
        let mut home: Vec<Vec<(u32, String)>> = vec![];
        for kind in [Kind::Movie, Kind::Series] {
            let page = kind as u8;
            let (mut hot, mut out, mut types, mut any) = (vec![], vec![], vec![], vec![]);
            if outside {
                (hot, out) = (self.hot(kind, false), self.out(kind, false));
                types = (0..GENRES.len() as u8).map(|g| self.typed(kind, g, false)).collect();
                any = Self::gather(vec![self.popular(false).map(|l| l.into_iter().filter(|c| c.kind == kind).collect()), self.latest(kind, false)]);
                any.extend(known(kind));
                // All at once, since looking through the whole list is most of the work.
                let sizes: Vec<usize> = [&hot, &out, &any].into_iter().chain(&types).map(Vec::len).collect();
                let mut every: Vec<Card> = [hot, out, any].into_iter().chain(types).flatten().collect();
                c.find_cards(&mut every);
                let mut rest = every.into_iter();
                let mut parts: Vec<Vec<Card>> = sizes.into_iter().map(|n| rest.by_ref().take(n).collect()).collect();
                types = parts.split_off(3);
                any = parts.pop().unwrap_or_default();
                out = parts.pop().unwrap_or_default();
                hot = parts.pop().unwrap_or_default();
            }
            let (hot, out) = (c.mine(&hot), c.mine(&out));
            let shelf = |name: &str, note: &str, l: &[(u32, String)]| Shelf { page, name: name.into(), note: note.into(), genre: None, titles: keyed(c, l) };
            if hot.len() > 2 {
                l.push(shelf("Popular now", "This week", &hot));
            }
            if out.len() > 2 {
                l.push(shelf(if kind == Kind::Movie { "Just released" } else { "New episodes" }, "", &out));
            }
            for g in most_kinds(c, kind) {
                let of: Vec<Card> = any.iter().filter(|c| c.genres >> g & 1 == 1).cloned().collect();
                let mut x = types.get(g as usize).map(|t| c.mine(t)).unwrap_or_default();
                x.extend(c.mine(&of));
                let mut seen = HashSet::new();
                x.retain(|t| seen.insert(t.0));
                x.iter_mut().for_each(|t| t.1.clear());
                if x.is_empty() {
                    continue;
                }
                l.push(Shelf { genre: Some(g), ..shelf(GENRES[g as usize], "", &x) });
            }
            home.push(hot);
            home.push(out);
        }
        let mut first = vec![];
        if let Some((name, q, word)) = Self::time_of_year().filter(|_| outside)
            && let Ok(mut s) = self.about(q, false)
        {
            c.find_cards(&mut s);
            s.retain(|x| x.mine.is_some());
            if !word.is_empty() {
                // Only films about Christmas, not every one that happens to be set then.
                for _ in 0..3 {
                    let _ = self.fill(&mut s);
                }
                s.retain(|c| self::first(&c.about, 200).contains(word));
            }
            first.push((name, c.mine(&s)));
        }
        for (name, i) in [("Popular movies", 0), ("New movies", 1), ("Popular shows", 2), ("New episodes", 3)] {
            first.push((name, std::mem::take(&mut home[i])));
        }
        l.extend(first.into_iter().filter(|x| x.1.len() > 2).map(|(n, x)| Shelf { name: n.into(), titles: keyed(c, &x), ..Default::default() }));
        self.keep_shelves("rows", &l);
        l
    }

    /// The row for one viewer: like what they watched or saved last, the newest first; or the best rated when that is nothing. `fetch` also asks TMDB, when there is a key.
    pub fn for_you(&self, c: &Catalog, who: &str, seen: &[String], kind: Kind, outside: bool, fetch: bool) -> Shelf {
        let mut had = HashSet::new();
        let seen: Vec<Title> = seen.iter().filter_map(|k| c.find_key(k)).filter_map(|t| c.head(t.number)).filter(|t| t.kind == kind && !t.adult && had.insert(t.number)).take(30).collect();
        let mut l: Vec<(u32, String)> = vec![];
        if outside {
            let like = |t: &Title| {
                let id = self.tmdb_id(kind, &t.name, t.year, fetch)?;
                if id == 0 { Ok(vec![]) } else { self.tmdb_list(&format!("{}/{id}/recommendations", word(kind)), "", kind, 2, WEEK, fetch) }
            };
            let mut l1 = Self::gather(seen.iter().take(4).map(like).collect());
            c.find_cards(&mut l1);
            l = c.mine(&l1).into_iter().filter(|t| !had.contains(&t.0)).collect();
        }
        let mut in_it: HashSet<u32> = l.iter().map(|t| t.0).collect();
        l.extend(c.like(&seen, kind, ROW).into_iter().filter(|t| in_it.insert(*t)).map(|t| (t, String::new())));
        l.truncate(ROW);
        let (name, note) = seen.first().map_or(("Best rated", String::new()), |t| ("For you", format!("Because you watched {}", t.name)));
        let s = Shelf { page: kind as u8, name: name.into(), note, genre: None, titles: keyed(c, &l) };
        self.keep_shelves(&format!("you/{who}/{}", kind as u8), std::slice::from_ref(&s));
        s
    }

    fn keep_shelves(&self, key: &str, l: &[Shelf]) {
        let one = |s: &Shelf| {
            object([
                ("p", Json::Number(s.page.to_string())),
                ("n", text(&s.name)),
                ("w", text(&s.note)),
                ("g", s.genre.map_or(Json::Null, |g| Json::Number(g.to_string()))),
                ("t", Json::List(s.titles.iter().map(|(k, n)| Json::List(vec![text(k), text(n)])).collect())),
            ])
        };
        self.put(key, &write(&Json::List(l.iter().map(one).collect())));
    }

    /// The rows as they were made last: `rows`, or `you/<who>/<kind>` for the row of one viewer.
    pub fn shelves(&self, key: &str) -> Option<Vec<Shelf>> {
        let j = read(&self.had(key, EVER)?).ok()?;
        let pair = |t: &Json| match t {
            Json::List(x) => match &x[..] {
                [Json::Text(k), Json::Text(n)] => Some((k.clone(), n.clone())),
                _ => None,
            },
            _ => None,
        };
        let one =
            |o: &Json| Shelf { page: o.int("p", 0) as u8, name: o.text("n"), note: o.text("w"), genre: u8::try_from(o.int("g", -1)).ok(), titles: list(o.get("t")).iter().filter_map(pair).collect() };
        Some(list(Some(&j)).iter().map(one).collect())
    }
    /// Which episodes of a show came last, asked once for each time it changes: `changed` is when, in milliseconds. A show that fails is asked again when the app starts anew.
    pub fn news(&self, key: &str, changed: i64, episodes: impl FnOnce() -> Option<Vec<Episode>>) -> Option<News> {
        let at = format!("new/{key}:{changed}");
        if let Some(j) = self.had(&at, EVER).and_then(|s| read(&s).ok()) {
            return Some(News { season: j.int("s", 0), to: j.int("t", 0), first: j.int("f", 0), last: j.int("l", 0), added: j.text("a").parse().unwrap_or(0) });
        }
        let n = latest(&episodes()?, changed)?;
        let num = |x: i64| Json::Number(x.to_string());
        self.put(&at, &write(&object([("s", num(n.season.into())), ("t", num(n.to.into())), ("f", num(n.first.into())), ("l", num(n.last.into())), ("a", num(n.added))])));
        Some(n)
    }
    /// The same without asking.
    pub fn news_kept(&self, key: &str, changed: i64) -> Option<News> {
        self.had(&format!("new/{key}:{changed}"), EVER)?;
        self.news(key, changed, || None)
    }

    /// Whether rows were made within so many seconds.
    pub fn made(&self, within: u64) -> bool {
        self.had("rows", within).is_some()
    }
    /// Takes away what was worked out for a viewer.
    pub fn forget(&self, who: &str) {
        for k in 1..3 {
            let _ = fs::remove_file(self.file(&format!("you/{who}/{k}")));
        }
    }

    // ---- one title

    fn tmdb_id(&self, kind: Kind, name: &str, y: i32, fetch: bool) -> Got<i32> {
        let when = if y == 0 { String::new() } else { format!("&{}={y}", if kind == Kind::Series { "first_air_date_year" } else { "year" }) };
        let o = self.tmdb(&format!("search/{}", word(kind)), &format!("query={}{when}", enc(name)), 30 * 24 * HOUR, fetch)?;
        Ok(o.as_ref().and_then(|o| list(o.get("results")).first()).map_or(0, |x| x.int("id", 0)))
    }

    fn marks_key(kind: Kind, name: &str, y: i32) -> String {
        format!("marks/{}/{}/{y}", kind as u8, same(name))
    }
    /// The marks of a title that was looked at lately. Never asks anybody.
    pub fn marks(&self, kind: Kind, name: &str, y: i32) -> Vec<(String, String)> {
        let got = self.had(&Self::marks_key(kind, name, y), 2 * WEEK).and_then(|s| read(&s).ok());
        if let Some(Json::Object(l)) = got { l.into_iter().filter_map(|(k, v)| if let Json::Text(v) = v { Some((k, v)) } else { None }).collect() } else { vec![] }
    }

    /// Marks from everywhere, what critics said, what viewers wrote, and what TMDB has. Whoever does not answer is left out.
    pub fn told(&self, kind: Kind, name: &str, y: i32) -> Told {
        let keys = self.keys();
        let mut t = Told::default();
        let mut m: HashMap<String, String> = HashMap::new();
        let id = self.tmdb_id(kind, name, y, true).unwrap_or(0);
        let more = if id == 0 { None } else { self.tmdb(&format!("{}/{id}", word(kind)), "language=en-US&append_to_response=credits,videos,external_ids,reviews", WEEK, true).ok().flatten() };
        let mut imdb = more.as_ref().and_then(|o| o.get("external_ids")).map_or(String::new(), |x| x.text("imdb_id"));
        let mut open_marks = false;
        if let Ok(w) = self.open_title(kind, name, y, &imdb) {
            if imdb.is_empty() {
                imdb = w.text("imdb");
            }
            if let Some(Json::Object(l)) = w.get("marks") {
                m.extend(l.iter().filter_map(|(k, v)| if let Json::Text(v) = v { Some((k.clone(), v.clone())) } else { None }));
            }
            open_marks = ["Rotten Tomatoes", "IMDb", "Metacritic"].iter().any(|k| m.contains_key(*k));
            t.critics = list(w.get("said")).iter().filter_map(|x| if let Json::Text(s) = x { Some(s.clone()) } else { None }).collect();
            t.plot = w.text("about");
        }
        if let Some(o) = &more {
            if number(o, "vote_average") > 0.0 && o.int("vote_count", 1) > 0 {
                m.insert("TMDB".into(), format!("{}%", (number(o, "vote_average") * 10.0).round()));
            }
            if !o.text("overview").is_empty() {
                t.plot = o.text("overview");
            }
            t.wide = tmdb_picture(&self.at("tmdbimg", "https://image.tmdb.org"), &o.text("backdrop_path"));
            let credits = o.get("credits");
            t.cast = list(credits.and_then(|c| c.get("cast"))).iter().take(8).map(|p| p.text("name")).collect();
            t.director = list(credits.and_then(|c| c.get("crew"))).iter().find(|p| p.text("job") == "Director").map_or(String::new(), |p| p.text("name"));
            let v: Vec<&Json> = list(o.get("videos").and_then(|v| v.get("results"))).iter().filter(|v| v.text("site") == "YouTube" && !v.text("key").is_empty()).collect();
            t.trailer = v.iter().find(|v| v.text("type") == "Trailer").or(v.first()).map_or(String::new(), |v| format!("https://www.youtube.com/watch?v={}", enc(&v.text("key"))));
            t.reviews = list(o.get("reviews").and_then(|r| r.get("results"))).iter().map(tmdb_review).filter(|r| !r.text.is_empty()).collect();
        }
        if t.wide.is_empty() && kind == Kind::Series {
            t.wide = self.maze_wide(name, y).unwrap_or_default();
        }
        let mut omdb = false;
        if IMDB.is_match(&imdb) && !keys.omdb.is_empty() {
            let got = self.kept(&format!("omdb/{imdb}"), WEEK, true, || {
                let s = self.with(&format!("{}/?i={imdb}&apikey={}", self.at("omdb", "https://www.omdbapi.com"), enc(&keys.omdb)), "GET", &[], "")?;
                read(&s).map(|_| s)
            });
            if let Some(j) = got.ok().flatten().and_then(|s| read(&s).ok()) {
                for r in list(j.get("Ratings")) {
                    omdb = true;
                    let (from, v) = (r.text("Source"), r.text("Value"));
                    let v = v.trim_end_matches('0').strip_suffix("/1").unwrap_or(&v);
                    m.insert(if from.starts_with("Internet") { "IMDb".into() } else { from }, v.into());
                }
            }
        }
        if IMDB.is_match(&imdb) && !keys.trakt.is_empty() {
            let _ = self.trakt_said(kind, &imdb, &keys.trakt, &mut m, &mut t.reviews);
        }
        for n in ["Rotten Tomatoes", "IMDb", "Metacritic", "TMDB", "TVmaze", "Trakt", "CinemaScore"] {
            t.marks.extend(m.get_key_value(n).map(|(k, v)| (k.clone(), v.clone())));
        }
        if !t.marks.is_empty() {
            self.put(&Self::marks_key(kind, name, y), &write(&Json::Object(t.marks.iter().map(|(k, v)| (k.clone(), text(v))).collect())));
        }
        t.from = [
            (open_marks, "Wikidata"),
            (omdb, "OMDb"),
            (!t.critics.is_empty() || more.is_none() && !t.plot.is_empty(), "Wikipedia (CC BY-SA)"),
            (more.is_some(), "TMDB"),
            (m.contains_key("TVmaze"), "TVmaze"),
            (m.contains_key("Trakt"), "Trakt"),
        ]
        .iter()
        .filter(|x| x.0)
        .map(|x| x.1.into())
        .collect();
        t
    }

    fn trakt_said(&self, kind: Kind, imdb: &str, id: &str, m: &mut HashMap<String, String>, out: &mut Vec<Review>) -> Got<()> {
        let at = format!("/{}/{imdb}", if kind == Kind::Movie { "movies" } else { "shows" });
        let got = self.kept(&format!("trakt{at}"), WEEK, true, || {
            let (about, said) = (
                self.with(&format!("{}{at}?extended=full", self.trakt()), "GET", &trakt_head(id), "")?,
                self.with(&format!("{}{at}/comments/likes?limit=10", self.trakt()), "GET", &trakt_head(id), "")?,
            );
            Ok(write(&object([("about", read(&about)?), ("said", read(&said)?)])))
        })?;
        let j = read(&got.unwrap_or_default())?;
        let v = j.get("about").map_or(0.0, |a| number(a, "rating"));
        if v > 0.0 {
            m.insert("Trakt".into(), format!("{}%", (v * 10.0).round()));
        }
        out.extend(trakt_reviews(j.get("said")));
        Ok(())
    }

    /// What Wikipedia, Wikidata and TVmaze know of a title: {imdb, marks, said, about}.
    fn open_title(&self, kind: Kind, name: &str, y: i32, imdb: &str) -> Got<Json> {
        let got = self.kept(&format!("open/{}/{}/{y}", kind as u8, same(name)), 2 * WEEK, true, || {
            let (mut id, mut about) = (imdb.to_string(), String::new());
            let mut marks: Vec<(String, String)> = vec![];
            let mut said = vec![];
            let (mut good, mut bad) = (0, None);
            let mut note = |r: Got<()>| match r {
                Ok(()) => good += 1,
                Err(e) => bad = Some(e),
            };
            if kind == Kind::Series {
                note(self.maze_show(name, y, "").map(|j| {
                    let Some(j) = j else { return };
                    let r = j.get("rating").map_or(String::new(), |r| r.text("average"));
                    if !r.is_empty() {
                        marks.push(("TVmaze".into(), r));
                    }
                    if id.is_empty() {
                        id = j.get("externals").map_or(String::new(), |x| x.text("imdb"));
                    }
                    about = unmarked(&j.text("summary"));
                }));
            }
            let mut q = String::new();
            note(self.page(kind, name, y).and_then(|p| {
                let Some((page, item)) = p else { return Ok(()) };
                q = item;
                let j = read(&self.text(&format!("{}/w/api.php?action=query&format=json&formatversion=2&redirects=1&prop=extracts&explaintext=1&titles={}", self.wiki(), enc(&page)), 25)?)?;
                let x = list(j.get("query").and_then(|q| q.get("pages"))).first().map_or(String::new(), |p| p.text("extract"));
                about = x.find("\n==").map_or_else(|| first(&x, 700), |i| &x[..i]).trim().into();
                let c = critics(&x);
                marks.extend(marks_in(&c));
                said = c.split('\n').filter(|s| s.chars().count() > 60).take(6).map(|s| text(s.trim())).collect();
                Ok(())
            }));
            if !q.is_empty() || IMDB.is_match(&id) {
                let who = if q.is_empty() { format!("?f wdt:P345 \"{id}\".") } else { format!("BIND(wd:{q} AS ?f)") };
                let ask = format!("SELECT ?v ?b ?d ?i WHERE{{{who}OPTIONAL{{?f wdt:P345 ?i}} OPTIONAL{{?f p:P444 ?r.?r ps:P444 ?v;pq:P447 ?b.FILTER(?b IN(wd:Q105584,wd:Q37312,wd:Q150248))OPTIONAL{{?r pq:P585 ?d}}}}}}");
                note(self.sparql(&ask).map(|d| {
                    marks.extend(wikidata_marks(&d));
                    if id.is_empty() {
                        id = bindings(&d).first().map_or(String::new(), |o| value(o, "i"));
                    }
                }));
            }
            if let (0, Some(e)) = (good, bad) {
                return Err(e); // nothing answered: again next time
            }
            Ok(write(&object([("about", text(about)), ("imdb", text(id)), ("marks", Json::Object(marks.into_iter().map(|(k, v)| (k, text(v))).collect())), ("said", Json::List(said))])))
        })?;
        read(&got.unwrap_or_default())
    }

    /// The article and the Wikidata number of a film or show, or None when none clearly fits.
    fn page(&self, kind: Kind, name: &str, y: i32) -> Got<Option<(String, String)>> {
        static SHOW_NAME: LazyLock<Regex> = LazyLock::new(|| words(r"\((?:.* )?(TV series|miniseries|series)\)"));
        static FILM_NAME: LazyLock<Regex> = LazyLock::new(|| words(r"\((?:.* )?film\)"));
        let look = format!("{name}{}{}", if y > 0 { format!(" {y}") } else { String::new() }, if kind == Kind::Movie { " film" } else { " television series" });
        let url = format!(
            "{}/w/api.php?action=query&format=json&formatversion=2&prop=description%7Cpageprops&ppprop=wikibase_item&redirects=1&generator=search&gsrlimit=8&gsrsearch={}",
            self.wiki(),
            enc(&look)
        );
        // About one time in ten the search is too busy. It says so with a 200, and that is not "nobody knows it".
        let mut j = read(&self.text(&url, 20)?)?;
        for wait in if self.base.is_empty() { [3000, 5000] } else { [1, 1] } {
            if j.get("error").is_none() || self.stop.is_cancelled() {
                break;
            }
            std::thread::sleep(Duration::from_millis(wait));
            j = read(&self.text(&url, 20)?)?;
        }
        if j.get("error").is_some() {
            return Err(Fail::Bad);
        }
        let mut best: (i32, Option<(String, String)>) = (0, None);
        for o in list(j.get("query").and_then(|q| q.get("pages"))) {
            let (t, d) = (o.text("title"), o.text("description"));
            let item = o.get("pageprops").map_or(String::new(), |p| p.text("wikibase_item"));
            if !item.strip_prefix('Q').is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())) {
                continue;
            }
            if same(&article_card(&t, &d, "").name) != same(name) || NOT.is_match(&d) && !d.contains("ilm by") {
                continue;
            }
            let (show, film) = (SHOW.is_match(&d) || SHOW_NAME.is_match(&t), FILM.is_match(&d) || FILM_NAME.is_match(&t));
            if if kind == Kind::Movie { !film || show } else { !show } {
                continue;
            }
            let score = match year_in(&format!("{d} {t}")).filter(|_| y > 0).map(|x| (x - y).abs()) {
                Some(off) if off > 1 && kind == Kind::Movie => continue,
                Some(0) => 4,
                Some(_) => 3,
                None => 2,
            };
            if score > best.0 {
                best = (score, Some((t, item)));
            }
        }
        Ok(best.1)
    }

    // ---- Trakt: signing in with a code, and telling what is watched

    pub fn trakt_code(&self, id: &str) -> Result<TraktCode, String> {
        let said = self.with(&format!("{}/oauth/device/code", self.trakt()), "POST", &[("Content-Type", "application/json")], &write(&object([("client_id", text(id))])));
        let j = said.and_then(|s| read(&s)).map_err(|_| "Trakt did not answer. Check the client ID.")?;
        let c = TraktCode { device: j.text("device_code"), code: j.text("user_code"), address: j.text("verification_url"), every: j.int("interval", 5).max(1), lasts: j.int("expires_in", 600) };
        if c.device.is_empty() || c.code.is_empty() { Err("Trakt did not answer. Check the client ID.".into()) } else { Ok(c) }
    }
    /// None while nobody has typed the code yet.
    pub fn trakt_try(&self, id: &str, secret: &str, device: &str) -> Result<Option<TraktPass>, String> {
        match self.trakt_pass("device/token", object([("code", text(device)), ("client_id", text(id)), ("client_secret", text(secret))])) {
            Ok(p) => Ok(Some(p)),
            Err(Fail::Refused(400 | 429)) => Ok(None),
            Err(Fail::Refused(_)) => Err("Trakt did not accept this. Try again.".into()),
            Err(_) => Ok(None),
        }
    }
    /// Each renewal uses up the pass for the next one, so one at a time.
    pub fn trakt_renew(&self, id: &str, secret: &str, refresh: &str) -> Result<TraktPass, String> {
        let l =
            [("refresh_token", text(refresh)), ("client_id", text(id)), ("client_secret", text(secret)), ("redirect_uri", text("urn:ietf:wg:oauth:2.0:oob")), ("grant_type", text("refresh_token"))];
        self.trakt_pass("token", object(l)).map_err(|_| "Trakt did not accept this. Sign in again.".into())
    }
    fn trakt_pass(&self, to: &str, body: Json) -> Got<TraktPass> {
        let j = read(&self.with(&format!("{}/oauth/{to}", self.trakt()), "POST", &[("Content-Type", "application/json")], &write(&body))?)?;
        let p = TraktPass { token: j.text("access_token"), refresh: j.text("refresh_token"), lasts: j.int("expires_in", 86400) };
        if p.token.is_empty() { Err(Fail::Bad) } else { Ok(p) }
    }
    /// `what` is start, pause or stop; `episode` its season and number. Percent of the whole.
    pub fn trakt_watch(&self, (id, token): (&str, &str), what: &str, name: &str, y: i32, episode: Option<(i32, i32)>, percent: f32) -> bool {
        let n = |x: i32| Json::Number(x.to_string());
        let mut t = vec![("title".to_string(), text(name))];
        if y > 0 {
            t.push(("year".into(), n(y)));
        }
        let mut l = match episode {
            None => vec![("movie".to_string(), Json::Object(t))],
            Some((s, e)) => vec![("show".into(), Json::Object(t)), ("episode".into(), object([("season", n(s)), ("number", n(e))]))],
        };
        l.push(("progress".into(), Json::Number(format!("{:.1}", percent.clamp(0.0, 100.0)))));
        let bearer = format!("Bearer {token}");
        let head: Vec<_> = trakt_head(id).into_iter().chain([("Authorization", bearer.as_str())]).collect();
        self.with(&format!("{}/scrobble/{what}", self.trakt()), "POST", &head, &write(&Json::Object(l))).is_ok()
    }
}

/// What people wrote there, without what gives the story away.
fn trakt_reviews(said: Option<&Json>) -> Vec<Review> {
    static HIDDEN: LazyLock<Regex> = LazyLock::new(|| words(r"(?is)\[spoiler\].*?(\[/spoiler\]|$)"));
    let one = |x: &Json| {
        let text = tidy(&HIDDEN.replace_all(&x.text("comment"), ""));
        let who = x.get("user").map(|u| u.text("username")).filter(|w| !w.is_empty()).unwrap_or_else(|| "Someone".into());
        (text.chars().count() > 20).then(|| Review { who, from: "Trakt".into(), day: first(&x.text("created_at"), 10).into(), text, mark: x.get("user_stats").map_or(0, |u| u.int("rating", 0)) })
    };
    list(said).iter().filter(|x| x.text("spoiler") != "true").filter_map(one).collect()
}
fn trakt_head(id: &str) -> [(&'static str, &str); 3] {
    [("trakt-api-version", "2"), ("trakt-api-key", id), ("Content-Type", "application/json")]
}
fn tmdb_picture(at: &str, path: &str) -> String {
    if path.starts_with('/') { format!("{at}/t/p/w1280{path}") } else { String::new() }
}
fn tmdb_review(x: &Json) -> Review {
    let mark = x.get("author_details").map_or(0.0, |d| number(d, "rating")).round() as i32;
    Review { who: x.text("author"), from: "TMDB".into(), text: tidy(&x.text("content")), mark, day: first(&x.text("created_at"), 10).into() }
}

fn keyed(c: &Catalog, l: &[(u32, String)]) -> Vec<(String, String)> {
    l.iter().take(ROW).filter_map(|(t, n)| c.get(*t).map(|t| (t.key, n.clone()))).collect()
}
/// The kinds the viewer has most of.
fn most_kinds(c: &Catalog, kind: Kind) -> Vec<u8> {
    let mut n = [0usize; GENRES.len()];
    for t in c.filtered(&Filter { kind, ..Default::default() }).into_iter().filter(|&i| !c.entry(i).adult) {
        (0..n.len()).filter(|g| c.nodes[t as usize].genres >> g & 1 == 1).for_each(|g| n[g] += 1);
    }
    let mut l: Vec<u8> = (0..n.len() as u8).filter(|&g| n[g as usize] > 2 && g != 6 && g != 21).collect();
    l.sort_by_key(|&g| Reverse(n[g as usize]));
    l
}

/// Well-known titles of all times: a list that comes with the app.
fn known(kind: Kind) -> Vec<Card> {
    static KNOWN: &str = include_str!("../../../app/src/main/assets/known.txt");
    let want = if kind == Kind::Movie { "m" } else { "s" };
    let one = |l: &str| {
        let p: Vec<&str> = l.split('\t').collect();
        (p.len() > 3 && (p[0] == "m") == (want == "m")).then(|| Card { kind, name: p[1].into(), year: p[2].parse().unwrap_or(0), genres: kinds(p[3]), ..Default::default() })
    };
    KNOWN.lines().filter_map(one).collect()
}

/// Keeps only films and shows, in few words, from a day's most read articles.
fn films(feed: &str) -> Got<String> {
    let j = read(feed)?;
    let l = list(j.get("mostread").and_then(|m| m.get("articles")));
    let out = l.iter().filter_map(|o| {
        let (d, t) = (o.text("description"), o.text("normalizedtitle"));
        let fits = !NOT.is_match(&d) && !t.starts_with("List of") && (FILM.is_match(&d) || SHOW.is_match(&d));
        fits.then(|| object([("t", text(t)), ("d", text(d)), ("v", Json::Number(o.int("views", 0).to_string())), ("x", text(o.text("extract")))]))
    });
    Ok(write(&Json::List(out.collect())))
}

fn article_card(article: &str, about: &str, extract: &str) -> Card {
    static END: LazyLock<Regex> = LazyLock::new(|| words(r"\s*\((?:[^()]*\b)?(film|series|miniseries|sitcom|show|TV)[^()]*\)$"));
    let begin = extract.split(". ").next().unwrap_or("");
    Card {
        kind: if SHOW.is_match(about) { Kind::Series } else { Kind::Movie },
        name: END.replace(article, "").into(),
        article: article.into(),
        year: year_in(about).or_else(|| year_in(first(extract, 220))).unwrap_or(0),
        genres: kinds(&format!("{about} {begin}")),
        about: extract.into(),
        ..Default::default()
    }
}

fn described_cards(got: Option<String>, kind: Kind) -> Got<Vec<Card>> {
    let j = read(got.as_deref().unwrap_or("[]"))?;
    Ok(list(Some(&j)).iter().map(|o| Card { kind, name: o.text("l"), year: o.int("y", 0), genres: kinds(&o.text("g")), article: o.text("a"), ..Default::default() }).collect())
}

fn bindings(j: &Json) -> &[Json] {
    list(j.get("results").and_then(|r| r.get("bindings")))
}
fn value(o: &Json, k: &str) -> String {
    o.get(k).map_or(String::new(), |v| v.text("value"))
}
fn unescape(s: &str) -> String {
    let (b, mut o, mut i) = (s.as_bytes(), vec![], 0);
    while i < b.len() {
        match (b[i], s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())) {
            (b'%', Some(x)) => {
                o.push(x);
                i += 3;
            }
            (x, _) => {
                o.push(x);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&o).into()
}

/// The part of an article about what critics thought.
fn critics(article: &str) -> String {
    static HEAD: LazyLock<Regex> = LazyLock::new(|| words(r"(?m)^(=+)\s*(.+?)\s*=+\s*$"));
    static BEST: LazyLock<Regex> = LazyLock::new(|| words(r"^(critical (response|reception|reviews?|reaction|analysis)|critics.*)$"));
    static GOOD: LazyLock<Regex> = LazyLock::new(|| words(r"^(reviews?|contemporary.*reviews?|response)$"));
    static SOME: LazyLock<Regex> = LazyLock::new(|| words(r"\breception\b"));
    let at: Vec<(usize, usize, usize, String)> = HEAD.captures_iter(article).map(|c| (c[1].len(), c.get(0).unwrap().start(), c.get(0).unwrap().end(), c[2].to_lowercase())).collect();
    let mut best = (0, String::new());
    for (i, (deep, _, from, n)) in at.iter().enumerate() {
        let r = if BEST.is_match(n) {
            3
        } else if GOOD.is_match(n) {
            2
        } else {
            SOME.is_match(n) as i32
        };
        if r <= best.0 {
            continue;
        }
        let end = at[i + 1..].iter().find(|x| x.0 <= *deep).map_or(article.len(), |x| x.1);
        let s = HEAD.replace_all(&article[*from..end], "").trim().to_string();
        if s.chars().count() >= 80 {
            best = (r, s);
        }
    }
    best.1
}

/// Marks written out in such a text: "On Rotten Tomatoes, 93% of 509 reviews are positive".
fn marks_in(s: &str) -> Vec<(String, String)> {
    static SPLIT: LazyLock<Fancy> = LazyLock::new(|| Fancy::new("(?<=[a-z0-9%\"\u{201d})]\\.)\\s+|\\n+").unwrap());
    static TOMATO: LazyLock<Regex> = LazyLock::new(|| words(r"([0-9]{1,3})\s?%"));
    static META: LazyLock<Regex> = LazyLock::new(|| words(r"([0-9]{1,3})\s*(?:out of|/)\s*100"));
    static GRADE: LazyLock<Fancy> = LazyLock::new(|| Fancy::new("[\"\u{201c}]?\\b([A-F][+\\-\u{2212}\u{2013}]?)(?=[\"\u{201d}\\s,.])").unwrap());
    let mut l: Vec<(String, String)> = vec![];
    let mut from = 0;
    let mut parts = vec![];
    for m in SPLIT.find_iter(s).flatten() {
        parts.push(&s[from..m.start()]);
        from = m.end();
    }
    parts.push(&s[from..]);
    for s in parts {
        let had = |l: &[(String, String)], n: &str| l.iter().any(|x| x.0 == n);
        if let (Some(at), false) = (s.find("Rotten Tomatoes"), had(&l, "Rotten Tomatoes")) {
            let all: Vec<(usize, &str)> = TOMATO.captures_iter(s).filter(|c| c[1].parse::<i32>().is_ok_and(|n| n <= 100)).map(|c| (c.get(0).unwrap().start(), c.get(1).unwrap().as_str())).collect();
            if let Some(x) = all.iter().find(|x| x.0 > at).or(all.iter().rfind(|x| x.0 < at)) {
                l.push(("Rotten Tomatoes".into(), format!("{}%", x.1)));
            }
        }
        if s.contains("Metacritic")
            && !had(&l, "Metacritic")
            && let Some(c) = META.captures(s).filter(|c| c[1].parse::<i32>().is_ok_and(|n| n <= 100))
        {
            l.push(("Metacritic".into(), c[1].into()));
        }
        if let (Some(at), false, true) = (s.find("CinemaScore"), had(&l, "CinemaScore"), s.contains("grade"))
            && let Ok(Some(c)) = GRADE.captures_from_pos(s, at)
        {
            l.push(("CinemaScore".into(), c[1].replace(['\u{2212}', '\u{2013}'], "-")));
        }
    }
    l
}

/// The latest mark of each place at Wikidata.
fn wikidata_marks(j: &Json) -> Vec<(String, String)> {
    static SHARE: LazyLock<Regex> = LazyLock::new(|| words(r"^[0-9]{1,3}\s?%$"));
    static TEN: LazyLock<Regex> = LazyLock::new(|| words(r"^[0-9]{1,2}([.,][0-9])?/10$"));
    static HUNDRED: LazyLock<Regex> = LazyLock::new(|| words(r"^[0-9]{1,3}/100$"));
    let mut l: HashMap<&str, (String, String)> = HashMap::new();
    for x in bindings(j) {
        let (v, b, d) = (value(x, "v").trim().to_string(), value(x, "b"), value(x, "d"));
        // Rotten Tomatoes has two: the share of good reviews, which everyone means, and an average out of ten.
        let (name, mark) = match b.rsplit('/').next() {
            Some("Q105584") if SHARE.is_match(&v) => ("Rotten Tomatoes", v.replace(' ', "")),
            Some("Q37312") if TEN.is_match(&v) => ("IMDb", v.replace(',', ".").replace("/10", "")),
            Some("Q150248") if HUNDRED.is_match(&v) => ("Metacritic", v.replace("/100", "")),
            _ => continue,
        };
        if l.get(name).is_none_or(|had| had.0 < d) {
            l.insert(name, (d, mark));
        }
    }
    l.into_iter().map(|(k, v)| (k.into(), v.1)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_from_an_article() {
        let article = "A film.\n== Plot ==\nThings happen, 100% of them.\n== Reception ==\n=== Box office ===\nIt made money and was given 7 weeks in most cinemas, which is a long time for a small film.\n\
            === Critical response ===\nOn the review aggregator website Rotten Tomatoes, 93% of 509 critics' reviews are positive. Metacritic assigned the film a weighted average score of 77 out of 100, based on 50 critics. \
            Audiences polled by CinemaScore gave the film an average grade of \"A\u{2212}\" on an A+ to F scale.\n== Sequel ==\nNone.";
        let c = critics(article);
        assert!(c.starts_with("On the review") && !c.contains("None."));
        let m: HashMap<_, _> = marks_in(&c).into_iter().collect();
        assert_eq!((m["Rotten Tomatoes"].as_str(), m["Metacritic"].as_str(), m["CinemaScore"].as_str()), ("93%", "77", "A-"));
        assert!(marks_in("Rotten Tomatoes has it at 250%. Metacritic said little.").is_empty());
        assert_eq!(critics("No such part here."), "");
        assert_eq!(marks_in("The film holds an 88% approval rating on Rotten Tomatoes."), [("Rotten Tomatoes".to_string(), "88%".to_string())]);
    }

    #[test]
    fn marks_from_wikidata() {
        let row = |v: &str, b: &str, d: &str| format!(r#"{{"v":{{"value":"{v}"}},"b":{{"value":"http://www.wikidata.org/entity/{b}"}},"d":{{"value":"{d}"}}}}"#);
        let all = [
            row("7.9/10", "Q37312", "2020"),
            row("8,1/10", "Q37312", "2024"),
            row("8.3/10", "Q105584", "2024"),
            row("97 %", "Q105584", "2023"),
            row("82/100", "Q150248", ""),
            row("junk", "Q150248", "2025"),
        ]
        .join(",");
        let m: HashMap<_, _> = wikidata_marks(&read(&format!(r#"{{"results":{{"bindings":[{all}]}}}}"#)).unwrap()).into_iter().collect();
        assert_eq!((m["IMDb"].as_str(), m["Rotten Tomatoes"].as_str(), m["Metacritic"].as_str()), ("8.1", "97%", "82"));
    }

    #[test]
    fn only_films_and_shows_from_what_people_read() {
        let a = |t: &str, d: &str| format!(r#"{{"normalizedtitle":"{t}","description":"{d}","views":10,"extract":"x"}}"#);
        let l =
            [a("A Film", "2025 film by Somebody"), a("Some Actor", "American actor in film"), a("A Show", "American television series"), a("A Town", "Town in Somewhere"), a("Later", "Upcoming film")]
                .join(",");
        let l = films(&format!(r#"{{"mostread":{{"articles":[{l}]}}}}"#)).unwrap();
        assert!(l.contains("A Film") && l.contains("A Show") && !l.contains("Some Actor") && !l.contains("A Town") && !l.contains("Later"));
        assert_eq!(films("{}").unwrap(), "[]");
        let c = article_card("Night Harbour (2024 film)", "2024 horror film by Somebody", "Night Harbour is a 2024 supernatural horror film. It is long.");
        assert_eq!((c.name.as_str(), c.year, c.kind, c.genres), ("Night Harbour", 2024, Kind::Movie, 1 << 10));
    }

    #[test]
    fn places_take_turns_and_fill_each_other() {
        let card = |name: &str, year, about: &str, rating| Card { kind: Kind::Movie, name: name.into(), year, about: about.into(), rating, ..Default::default() };
        let l = mix(vec![
            vec![card("Nosferatu", 1922, "", 0.0), card("Metropolis", 1927, "a", 0.0)],
            vec![card("The General", 1926, "b", 0.0), card("nosferatu", 1922, "c", 7.9), card("Nosferatu", 2024, "d", 7.0)],
            vec![],
        ]);
        assert_eq!(l.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["Nosferatu", "The General", "Metropolis", "Nosferatu"]);
        assert_eq!((l[0].about.as_str(), l[0].rating), ("c", 7.9));
    }

    #[test]
    fn text_goes_through_json_and_back() {
        let j = object([("a", text("x \"y\" \\ \n é")), ("b", Json::List(vec![Json::Null, Json::Bool(true), Json::Number("1.5".into())]))]);
        assert_eq!(read(&write(&j)).unwrap(), j);
        assert_eq!(tidy("**Good** <b>film</b>\n\n\n\n[spoiler]the end[/spoiler]"), "Good film\n\nthe end");
        assert_eq!(unescape("Caf%C3%A9_%28film%29"), "Café_(film)");
        assert_eq!(known(Kind::Movie)[0].name, "The Godfather");
        assert!(known(Kind::Series).len() > 100);
    }
}
