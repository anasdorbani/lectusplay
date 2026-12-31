//! NFO files as Kodi, Jellyfin, Emby and the programs around them write them.

use crate::xml::{self, Node};
use lectusplay_know::{Facts, Job, Look, Picture, Role, Sort};
use regex::Regex;
use std::sync::LazyLock;

pub const LARGEST: u64 = 4 << 20;
static IMDB: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b(tt\d{7,9})\b").expect("imdb"));
static TMDB: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:themoviedb|tmdb)\.org/(?:movie|tv)/(\d{1,9})").expect("tmdb"));
static TVDB: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"thetvdb\.com/\S*?(?:[?&](?:series)?id=|/series/)(\d{1,9})").expect("tvdb"));
/// Addresses of pictures are only believed when Home may ask there.
const PICTURE_PLACES: [&str; 3] = ["https://image.tmdb.org/", "https://static.tvmaze.com/", "https://upload.wikimedia.org/"];

pub fn text_of(b: &[u8]) -> String {
    let wide = |le: bool| char::decode_utf16(b[2..].as_chunks::<2>().0.iter().map(|x| if le { u16::from_le_bytes(*x) } else { u16::from_be_bytes(*x) })).map(|c| c.unwrap_or('\u{fffd}')).collect();
    match b {
        [0xff, 0xfe, ..] => wide(true),
        [0xfe, 0xff, ..] => wide(false),
        // Old programs wrote one byte for each letter.
        _ => std::str::from_utf8(b).map_or_else(|_| b.iter().map(|&x| x as char).collect(), |s| s.trim_start_matches('\u{feff}').into()),
    }
}

/// What the file says of a title of this sort; several episodes in one file come one after the other.
pub fn read(b: &[u8], sort: Sort) -> Vec<Facts> {
    let s = text_of(b);
    if matches!(sort, Sort::Book | Sort::AudioBook) {
        return Some(crate::books::facts(&crate::pages::opf(&s))).filter(|f| *f != Facts::default()).into_iter().collect();
    }
    let names: &[&str] = match sort {
        Sort::Show => &["tvshow"],
        Sort::Season => &["season"],
        Sort::Episode => &["episodedetails"],
        Sort::Album => &["album"],
        Sort::Artist => &["artist"],
        _ => &["movie", "video", "musicvideo"],
    };
    let mut l: Vec<Facts> = xml::read(&s)
        .iter()
        .flat_map(|n| if n.name == "xbmcmultiepisode" || n.name == "kodimultiepisode" { n.kids.iter().collect() } else { vec![n] })
        .filter(|n| names.contains(&n.name.as_str()))
        .map(|n| facts(n, sort))
        .collect();
    if l.is_empty() {
        l.push(Facts::default());
    }
    // Only an address in it, or one behind the rest: that is the number of the title.
    if !matches!(sort, Sort::Episode | Sort::Season | Sort::Album | Sort::Artist) {
        let f = &mut l[0];
        let end = s.rfind("</").unwrap_or(0);
        let outside = if f.name.is_some() { &s[end..] } else { &s };
        for (from, rx) in [("imdb", &IMDB), ("tmdb", &TMDB), ("tvdb", &TVDB)] {
            if let Some(m) = rx.captures(outside) {
                f.ids.entry(from.into()).or_insert_with(|| m[1].to_string());
            }
        }
    }
    l.retain(|f| *f != Facts::default());
    l
}

/// What one of LectusPlay's own says a person typed.
pub fn said(b: &[u8]) -> Vec<String> {
    let l = xml::read(&text_of(b));
    l.iter().flat_map(|n| n.all("lectusplay")).flat_map(|n| n.all("hand")).flat_map(|h| h.text.split_whitespace()).map(String::from).collect()
}

pub fn day(s: &str) -> Option<String> {
    let d = s.get(..10)?;
    let b = d.as_bytes();
    (b.iter().enumerate().all(|(i, c)| if i == 4 || i == 7 { *c == b'-' } else { c.is_ascii_digit() }) && !d.starts_with("0000") && !d.starts_with("0001")).then(|| d.into())
}
fn number(s: &str) -> Option<f32> {
    s.trim().replace(',', ".").parse::<f32>().ok().filter(|x| x.is_finite() && *x > 0.0)
}
fn list(n: &Node, names: &[&str]) -> Vec<String> {
    let mut l: Vec<String> = vec![];
    for t in names.iter().flat_map(|x| n.all(x)).flat_map(|k| k.text.split(" / ")).map(str::trim).filter(|t| !t.is_empty()) {
        if !l.iter().any(|x| x == t) {
            l.push(t.into());
        }
    }
    l
}
/// Kodi's way to say which trailer.
fn trailer(s: &str) -> Option<String> {
    let id = s.split_once("videoid=").or_else(|| s.split_once("video_id=")).map(|x| x.1.split('&').next().unwrap_or(""));
    match id {
        Some(id) if !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') => Some(format!("https://www.youtube.com/watch?v={id}")),
        _ => s.starts_with("http").then(|| s.into()),
    }
}

fn facts(n: &Node, sort: Sort) -> Facts {
    let text = |names: &[&str]| n.text_of(names).map(String::from);
    let int = |names: &[&str]| n.text_of(names).and_then(|t| t.parse::<i32>().ok()).filter(|x| *x >= 0);
    let mut f = Facts {
        name: text(&["title", "name"]),
        original: text(&["originaltitle"]),
        sort: text(&["sorttitle"]),
        tagline: text(&["tagline"]),
        about: text(&["plot", "biography", "review", "outline"]),
        date: n.text_of(&["premiered", "releasedate", "aired", "firstaired"]).and_then(day),
        ended: n.text_of(&["enddate"]).and_then(day),
        minutes: n.text_of(&["runtime"]).and_then(|t| t.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()).filter(|x| *x > 0),
        age: text(&["mpaa", "certification"]).map(|a| a.trim_start_matches("Rated ").to_string()),
        genres: list(n, &["genre"]),
        studios: list(n, &["studio"]),
        countries: list(n, &["country"]),
        tags: list(n, &["tag", "style"]),
        ..Facts::default()
    };
    f.year = int(&["year"]).filter(|y| (1850..2200).contains(y)).or_else(|| f.date.as_ref()?.get(..4)?.parse().ok());
    let best = n.all("ratings").flat_map(|r| r.all("rating")).max_by_key(|r| r.mark("default") == "true");
    if let Some(r) = best {
        let most = number(r.mark("max")).unwrap_or(10.0);
        f.rating = r.text_of(&["value"]).and_then(number).map(|v| (v * 10.0 / most).min(10.0));
        f.votes = r.text_of(&["votes"]).and_then(|v| v.replace([',', '.'], "").parse().ok());
    }
    if f.rating.is_none() {
        f.rating = n.text_of(&["rating"]).and_then(number).filter(|r| *r <= 10.0);
        f.votes = n.text_of(&["votes"]).and_then(|v| v.replace([',', '.'], "").parse().ok());
    }
    for a in n.all("actor") {
        let Some(name) = a.text_of(&["name"]) else { continue };
        let job = if a.text_of(&["type"]) == Some("GuestStar") { Job::Guest } else { Job::Actor };
        let picture = a.text_of(&["thumb"]).filter(|t| known(t)).unwrap_or("").to_string();
        f.people.push(Role { name: name.into(), part: a.text_of(&["role"]).unwrap_or("").into(), job, picture, id: a.text_of(&["tmdbid"]).unwrap_or("").into(), ..Role::default() });
    }
    for (names, job) in [(&["director"][..], Job::Director), (&["credits", "writer"], Job::Writer), (&["producer"], Job::Producer), (&["composer"], Job::Composer), (&["creator"], Job::Creator)] {
        f.people.extend(list(n, names).into_iter().map(|name| Role { name, job, ..Role::default() }));
    }
    let mut id = |from: &str, key: &str| {
        let key = key.trim();
        if !key.is_empty() && key != "0" && key.len() < 40 {
            f.ids.entry(from.into()).or_insert_with(|| key.into());
        }
    };
    for u in n.all("uniqueid") {
        let from = u.mark("type").to_lowercase();
        if ["tmdb", "imdb", "tvdb", "tvmaze", "wikidata"].contains(&from.as_str()) {
            id(&from, &u.text);
        }
    }
    for (tag, from) in [("tmdbid", "tmdb"), ("imdbid", "imdb"), ("imdb_id", "imdb"), ("tvdbid", "tvdb"), ("tvmazeid", "tvmaze")] {
        id(from, n.text_of(&[tag]).unwrap_or(""));
    }
    // "id" is that of IMDb for a film, and that of TVDB for a show.
    match n.text_of(&["id"]) {
        Some(x) if x.starts_with("tt") => id("imdb", x),
        Some(x) if sort == Sort::Show && x.bytes().all(|b| b.is_ascii_digit()) => id("tvdb", x),
        _ => {}
    }
    if let Some(s) = n.all("set").next() {
        let name = s.text_of(&["name"]).unwrap_or(&s.text);
        if !name.is_empty() {
            f.collection = Some((name.into(), s.text_of(&["tmdbcolid"]).or(Some(s.mark("tmdbcolid"))).unwrap_or("").into()));
        }
    }
    f.trailers = n.all("trailer").filter_map(|t| trailer(&t.text)).collect();
    if matches!(sort, Sort::Season | Sort::Episode) {
        f.season = int(&["season", "seasonnumber"]);
    }
    if sort == Sort::Episode {
        f.number = int(&["episode"]);
        f.last = int(&["episodenumberend"]).filter(|l| f.number.is_some_and(|n| *l > n));
    }
    for t in n.all("thumb").chain(n.all("fanart").flat_map(|x| x.all("thumb"))).filter(|t| known(&t.text)) {
        let look = match t.mark("aspect") {
            "poster" => Look::Poster,
            "landscape" => Look::Thumb,
            "clearlogo" | "logo" => Look::Logo,
            "banner" => Look::Banner,
            "discart" => Look::Disc,
            "" if sort == Sort::Episode => Look::Poster,
            "" | "fanart" | "backdrop" => Look::Backdrop,
            _ => continue,
        };
        // Only for the whole title, not one of its seasons.
        if t.mark("type") != "season" && f.pictures.iter().filter(|p| p.look == look).count() < 3 {
            f.pictures.push(Picture { look, at: t.text.clone(), ..Picture::default() });
        }
    }
    f
}
fn known(at: &str) -> bool {
    PICTURE_PLACES.iter().any(|p| at.starts_with(p))
}

/// Several episodes in one file as one: "Fog / Storm".
pub fn together(l: Vec<Facts>) -> Option<Facts> {
    let mut l = l.into_iter();
    let mut f = l.next()?;
    for o in l {
        if let (Some(a), Some(b)) = (&mut f.name, &o.name) {
            *a = format!("{a} / {b}");
        }
        if let (Some(a), Some(b)) = (&mut f.about, &o.about) {
            *a = format!("{a}\n\n{b}");
        }
        f.last = o.last.or(o.number).max(f.last);
    }
    Some(f)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn films() {
        let f = &read(
            br#"<movie><title>The Lamp Keeper</title><originaltitle>Le gardien</originaltitle><plot>He keeps a lamp.</plot><year>1931</year><runtime>88 min</runtime>
            <ratings><rating name="a" max="100"><value>60</value></rating><rating name="b" default="true" max="10"><value>7,4</value><votes>1,234</votes></rating></ratings>
            <genre>Drama / Mystery</genre><genre>Drama</genre><mpaa>Rated PG</mpaa><uniqueid type="tmdb" default="true">19</uniqueid><id>tt0017136</id>
            <actor><name>Ada Example</name><role>The keeper</role><thumb>http://192.168.1.1/x.jpg</thumb></actor><director>Bo Example</director>
            <set><name>The Lamp Collection</name></set><trailer>plugin://plugin.video.youtube/?action=play_video&amp;videoid=abc_DEF-1</trailer>
            <thumb aspect="poster">https://image.tmdb.org/t/p/original/a.jpg</thumb><fanart><thumb>https://image.tmdb.org/t/p/original/b.jpg</thumb></fanart></movie>"#,
            Sort::Movie,
        )[0];
        assert_eq!((f.name.as_deref(), f.year, f.minutes, f.rating, f.votes), (Some("The Lamp Keeper"), Some(1931), Some(88), Some(7.4), Some(1234)));
        assert_eq!((f.genres.len(), f.age.as_deref(), f.ids["tmdb"].as_str(), f.ids["imdb"].as_str()), (2, Some("PG"), "19", "tt0017136"));
        assert_eq!(f.people.iter().map(|p| (p.name.as_str(), p.job, p.picture.as_str())).collect::<Vec<_>>(), [("Ada Example", Job::Actor, ""), ("Bo Example", Job::Director, "")]);
        assert_eq!((f.collection.as_ref().unwrap().0.as_str(), f.trailers[0].as_str()), ("The Lamp Collection", "https://www.youtube.com/watch?v=abc_DEF-1"));
        assert_eq!(f.pictures.iter().map(|p| p.look).collect::<Vec<_>>(), [Look::Poster, Look::Backdrop]);
    }

    #[test]
    fn only_an_address_and_broken_ones() {
        assert_eq!(read(b"https://www.themoviedb.org/movie/19-metropolis", Sort::Movie)[0].ids["tmdb"], "19");
        assert_eq!(read(b"https://www.imdb.com/title/tt0017136/", Sort::Movie)[0].ids["imdb"], "tt0017136");
        let f = &read(b"<movie><title>Lamps</title></movie>\nhttps://www.themoviedb.org/movie/19", Sort::Movie)[0];
        assert_eq!((f.name.as_deref(), f.ids["tmdb"].as_str()), (Some("Lamps"), "19"));
        assert_eq!(read(b"<movie><title>Caf\xe9</title><plot>open", Sort::Movie)[0].name.as_deref(), Some("Café"));
        for bad in [&b""[..], b"\xff\xfe", b"\xff\xfeA", b"<movie>", b"\0\0\0", b"<tvshow><title>x</title></tvshow>"] {
            assert!(read(bad, Sort::Movie).is_empty(), "{bad:?}");
        }
    }

    #[test]
    fn episodes() {
        let two = b"<episodedetails><title>Fog</title><season>1</season><episode>1</episode><aired>1950-03-01</aired></episodedetails><episodedetails><title>Storm</title><season>1</season><episode>2</episode></episodedetails>";
        let f = together(read(two, Sort::Episode)).unwrap();
        assert_eq!((f.name.as_deref(), f.season, f.number, f.last, f.date.as_deref()), (Some("Fog / Storm"), Some(1), Some(1), Some(2), Some("1950-03-01")));
        let f = &read(b"<tvshow><title>Log</title><id>5</id><season>-1</season></tvshow>", Sort::Show)[0];
        assert_eq!((f.ids["tvdb"].as_str(), f.season), ("5", None));
    }
}
