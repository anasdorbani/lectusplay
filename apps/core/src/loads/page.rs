//! Everything on the page of a title, kept beside the film: the story, who is in it, the marks, the chapters, and a file for every picture and subtitle.

use super::fetch::{Cut, get};
use super::{LoadEpisode, LoadFrom};
use crate::jellyfin::{Chapter, More, Outside, Role, Timeline};
use crate::records::{Json, map, number, text};
use crate::{Award, Cancel, Episode, Mark, MovieDetails};
use std::collections::BTreeSet;
use std::fs;
use std::io::Read;
use std::path::Path;

/// What stands on the page of a film or an episode, and what the player needs beside it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LoadPage {
    /// Of the film, or of the episode.
    pub details: MovieDetails,
    pub episode: Option<Episode>,
    /// Of the show.
    pub show: Option<MovieDetails>,
    pub subtitles: Vec<Outside>,
    /// As in [`crate::Episode::times`].
    pub times: String,
    pub timeline: Option<Timeline>,
}

const NAME: &str = "page.json";
/// More faces than anybody looks at.
const FACES: usize = 24;
const LARGEST: u64 = 24 << 20;

impl LoadPage {
    /// All addresses in it, one after the other.
    pub fn each(&mut self, f: &mut dyn FnMut(&mut String)) {
        for d in [Some(&mut self.details), self.show.as_mut()].into_iter().flatten() {
            let m = &mut d.more;
            // What plays from outside does not play here, and one wide picture fills one screen.
            m.extras.clear();
            m.wides.clear();
            m.roles.truncate(FACES);
            [&mut d.picture, &mut d.wide, &mut m.logo].into_iter().chain(m.roles.iter_mut().map(|r| &mut r.picture)).chain(m.chapters.iter_mut().map(|c| &mut c.picture)).for_each(&mut *f);
        }
        self.episode.iter_mut().for_each(|e| f(&mut e.picture));
        self.timeline.iter_mut().for_each(|t| t.sheets.iter_mut().for_each(&mut *f));
        self.subtitles.iter_mut().for_each(|s| f(&mut s.url));
        self.subtitles.retain(|s| !s.url.is_empty());
        // A line with holes in it is worse than none.
        self.timeline.take_if(|t| t.sheets.iter().any(String::is_empty));
    }

    /// Fetches all of it into `root` and writes the page of this film. True when nothing is missing; what is there already is not fetched again.
    pub(super) fn keep(mut self, root: &Path, id: &str, headers: &LoadFrom, cancel: &Cancel) -> Result<bool, Cut> {
        let more = root.join("more");
        let (mut all, mut full, mut stopped) = (true, false, false);
        self.each(&mut |a| {
            let name = name_of(a);
            if a.is_empty() || name.is_empty() {
                return a.clear();
            }
            let at = more.join(&name);
            let had = at.is_file();
            if !had && !full && !stopped {
                // Only the server itself gets the key.
                let own = crate::place_of(a).is_some_and(|p| Some(p) == crate::place_of(&headers.url));
                let from = LoadFrom { url: a.clone(), agent: headers.agent.clone(), headers: if own { headers.headers.clone() } else { vec![] } };
                match one(&from, &at, cancel) {
                    Ok(()) => {}
                    Err(Cut::Full) => full = true,
                    Err(Cut::Stopped) => stopped = true,
                    Err(_) => {}
                }
            }
            if had || at.is_file() {
                *a = name;
            } else {
                all = false;
                a.clear();
            }
        });
        if stopped {
            return Err(Cut::Stopped);
        }
        let dir = root.join(id);
        let new = dir.join("page.new");
        fs::create_dir_all(&dir).and_then(|_| fs::write(&new, self.json().text())).and_then(|_| fs::rename(&new, dir.join(NAME))).map_err(|_| Cut::Disk)?;
        if full { Err(Cut::Full) } else { Ok(all) }
    }

    /// With the whole way to every file.
    pub(super) fn open(root: &Path, id: &str) -> Option<LoadPage> {
        let mut p = LoadPage::read(&Json::read(&fs::read_to_string(root.join(id).join(NAME)).ok()?)?);
        let more = root.join("more");
        p.each(&mut |a| {
            let f = more.join(&*a);
            *a = if is_name(a) && f.is_file() { f.to_string_lossy().into_owned() } else { String::new() };
        });
        Some(p)
    }

    fn json(&self) -> Json {
        let some = |j: Option<Json>| j.unwrap_or(Json::Null);
        let subtitles = self.subtitles.iter().map(|s| map([("file", text(&s.url)), ("language", text(&s.language)), ("name", text(&s.name))])).collect();
        let timeline = self.timeline.as_ref().map(|t| {
            let numbers = [t.width as i64, t.height as i64, t.across as i64, t.down as i64, t.every, t.count as i64];
            map([("sheets", texts(&t.sheets)), ("numbers", Json::List(numbers.map(number).into()))])
        });
        map([
            ("details", details(&self.details)),
            ("episode", some(self.episode.as_ref().map(episode))),
            ("show", some(self.show.as_ref().map(details))),
            ("subtitles", Json::List(subtitles)),
            ("times", text(&self.times)),
            ("timeline", some(timeline)),
        ])
    }
    fn read(j: &Json) -> LoadPage {
        let is = |k: &str| j.get(k).filter(|j| matches!(j, Json::Map(_)));
        LoadPage {
            details: is("details").map(read_details).unwrap_or_default(),
            episode: is("episode").map(read_episode),
            show: is("show").map(read_details),
            subtitles: j.list("subtitles").iter().map(|s| Outside { url: s.str("file").into(), language: s.str("language").into(), name: s.str("name").into(), beside: true }).collect(),
            times: j.str("times").into(),
            timeline: is("timeline").and_then(|t| {
                let n: Vec<i64> = t.list("numbers").iter().filter_map(|n| if let Json::Number(n) = n { n.parse().ok() } else { None }).collect();
                let [width, height, across, down, every, count] = n[..] else { return None };
                let i = |n: i64| i32::try_from(n).unwrap_or(0);
                Some(Timeline { sheets: read_texts(t, "sheets"), width: i(width), height: i(height), across: i(across), down: i(down), every, count: i(count) })
            }),
        }
    }
}

/// The name a file from outside gets here: the same address is the same file, wherever its server stands today and whoever asks. "" when it is no address.
fn name_of(url: &str) -> String {
    let Some((_, rest)) = url.split_once("://") else { return String::new() };
    let rest = rest.split_once('/').map_or("", |r| r.1);
    let (path, query) = rest.split_once('?').unwrap_or((rest, ""));
    let query: Vec<&str> = query.split('&').filter(|q| !q.is_empty() && !q.to_ascii_lowercase().replace('_', "").starts_with("apikey=")).collect();
    let end = path.rsplit_once('.').map(|x| x.1.to_ascii_lowercase()).filter(|e| (2..=4).contains(&e.len()) && e.bytes().all(|b| b.is_ascii_alphanumeric()));
    // A server's own numbers are nobody else's; two other places may well have the same path.
    let own = path.contains("Items/") || path.contains("Videos/");
    let host = if own { String::new() } else { crate::place_of(url).unwrap_or_default().0 };
    format!("{}.{}", crate::home::sid(&format!("{host}\n{path}\n{}", query.join("&"))), end.as_deref().unwrap_or("jpg"))
}
/// Never a way out of the folder.
fn is_name(s: &str) -> bool {
    s.split_once('.').is_some_and(|(a, b)| super::item::is_id(a) && !b.is_empty() && b.bytes().all(|b| b.is_ascii_alphanumeric()))
}

fn one(from: &LoadFrom, at: &Path, cancel: &Cancel) -> Result<(), Cut> {
    let a = get(from, "", cancel)?;
    if a.code != 200 {
        return Err(Cut::No(a.code));
    }
    let mut b = vec![];
    let long: Option<u64> = a.head("content-length").parse().ok();
    a.take(LARGEST).read_to_end(&mut b).map_err(|_| if cancel.is_cancelled() { Cut::Stopped } else { Cut::Line })?;
    if b.is_empty() || b.len() as u64 == LARGEST || long.is_some_and(|l| l != b.len() as u64) {
        return Err(Cut::Never(""));
    }
    let new = at.with_extension("new");
    fs::write(&new, &b).and_then(|_| fs::rename(&new, at)).map_err(|e| {
        let _ = fs::remove_file(&new);
        if e.kind() == std::io::ErrorKind::StorageFull { Cut::Full } else { Cut::Disk }
    })
}

/// The files that the page in this folder needs.
pub(super) fn files(dir: &Path, to: &mut BTreeSet<String>) {
    let page = fs::read_to_string(dir.join(NAME)).ok().and_then(|s| Json::read(&s));
    if let Some(j) = page {
        LoadPage::read(&j).each(&mut |a| _ = to.insert(a.clone()));
    }
}
/// What a list shows of it: the poster, of the show for an episode.
pub(super) fn poster(dir: &Path) -> Option<String> {
    let p = LoadPage::read(&Json::read(&fs::read_to_string(dir.join(NAME)).ok()?)?);
    let name = p.show.map(|s| s.picture).filter(|p| !p.is_empty()).unwrap_or(p.details.picture);
    let f = dir.parent()?.join("more").join(&name);
    (is_name(&name) && f.is_file()).then(|| f.to_string_lossy().into_owned())
}
/// The file of a cover of Home, when it is here.
pub(super) fn cover(root: &Path, picture: &str) -> Option<String> {
    let f = root.join("more").join(name_of(&format!("http://home/media{}", picture.strip_prefix(crate::jellyfin::HOME_PICTURE)?)));
    f.is_file().then(|| f.to_string_lossy().into_owned())
}
/// The least that can be said without asking.
pub(crate) fn bare(e: Option<&LoadEpisode>) -> LoadPage {
    LoadPage { episode: e.map(|e| Episode { id: e.id.clone(), season: e.season, number: e.number, title: e.name.clone(), ..Episode::default() }), ..LoadPage::default() }
}

// ---- as text

fn texts(l: &[String]) -> Json {
    Json::List(l.iter().map(|s| text(s)).collect())
}
fn read_texts(j: &Json, k: &str) -> Vec<String> {
    j.list(k).iter().filter_map(|x| if let Json::Text(s) = x { Some(s.clone()) } else { None }).collect()
}
fn int(j: &Json, k: &str) -> i32 {
    j.int(k).and_then(|n| i32::try_from(n).ok()).unwrap_or(0)
}
fn real(j: &Json, k: &str) -> f32 {
    if let Some(Json::Number(n)) = j.get(k) { n.parse().unwrap_or(0.) } else { 0. }
}
fn decimal(n: f32) -> Json {
    if n.is_finite() { number(n) } else { number(0) }
}
fn marks(l: &[Mark]) -> Json {
    Json::List(l.iter().map(|m| map([("from", text(&m.from)), ("mark", text(&m.mark)), ("value", decimal(m.value)), ("of", decimal(m.of)), ("votes", number(m.votes))])).collect())
}
fn read_marks(j: &Json) -> Vec<Mark> {
    j.list("marks").iter().map(|m| Mark { from: m.str("from").into(), mark: m.str("mark").into(), value: real(m, "value"), of: real(m, "of"), votes: int(m, "votes") }).collect()
}

fn episode(e: &Episode) -> Json {
    let l = [
        ("id", text(&e.id)),
        ("season", number(e.season)),
        ("number", number(e.number)),
        ("title", text(&e.title)),
        ("extension", text(&e.extension)),
        ("seconds", number(e.seconds)),
        ("picture", text(&e.picture)),
        ("plot", text(&e.plot)),
        ("day", text(&e.day)),
        ("added", number(e.added)),
        ("rating", decimal(e.rating)),
        ("times", text(&e.times)),
        ("marks", marks(&e.marks)),
    ];
    map(l)
}
fn read_episode(j: &Json) -> Episode {
    let t = |k: &str| j.str(k).to_string();
    Episode {
        id: t("id"),
        season: int(j, "season"),
        number: int(j, "number"),
        title: t("title"),
        extension: t("extension"),
        seconds: int(j, "seconds"),
        picture: t("picture"),
        plot: t("plot"),
        day: t("day"),
        added: j.int("added").unwrap_or(0),
        rating: real(j, "rating"),
        times: t("times"),
        marks: read_marks(j),
    }
}

fn details(d: &MovieDetails) -> Json {
    let m = &d.more;
    let roles = m.roles.iter().map(|r| texts(&[&r.id, &r.name, &r.part, &r.kind, &r.picture].map(String::clone))).collect();
    let chapters = m.chapters.iter().map(|c| map([("name", text(&c.name)), ("ms", number(c.ms)), ("picture", text(&c.picture))])).collect();
    let awards = m.awards.iter().map(|a| map([("name", text(&a.name)), ("year", number(a.year)), ("won", Json::Bool(a.won)), ("of", text(&a.of))])).collect();
    let l = [
        ("plot", text(&d.plot)),
        ("cast", text(&d.cast)),
        ("director", text(&d.director)),
        ("genre", text(&d.genre)),
        ("released", text(&d.released)),
        ("picture", text(&d.picture)),
        ("wide", text(&d.wide)),
        ("seconds", number(d.seconds)),
        ("rating", decimal(d.rating)),
        ("times", text(&d.times)),
        ("tagline", text(&m.tagline)),
        ("original", text(&m.original)),
        ("studios", texts(&m.studios)),
        ("age", text(&m.age)),
        ("countries", texts(&m.countries)),
        ("roles", Json::List(roles)),
        ("logo", text(&m.logo)),
        ("chapters", Json::List(chapters)),
        ("from", Json::List(m.from.iter().map(|(a, b)| texts(&[a.clone(), b.clone()])).collect())),
        ("marks", marks(&m.marks)),
        ("awards", Json::List(awards)),
    ];
    map(l)
}
fn read_details(j: &Json) -> MovieDetails {
    let t = |k: &str| j.str(k).to_string();
    let rows = |k: &str| {
        j.list(k).iter().map(|r| if let Json::List(l) = r { l.iter().map(|x| if let Json::Text(s) = x { s.clone() } else { String::new() }).collect() } else { vec![] }).collect::<Vec<Vec<String>>>()
    };
    let role = |r: Vec<String>| <[String; 5]>::try_from(r).ok().map(|[id, name, part, kind, picture]| Role { id, name, part, kind, picture });
    MovieDetails {
        plot: t("plot"),
        cast: t("cast"),
        director: t("director"),
        genre: t("genre"),
        released: t("released"),
        picture: t("picture"),
        wide: t("wide"),
        seconds: int(j, "seconds"),
        rating: real(j, "rating"),
        times: t("times"),
        more: More {
            tagline: t("tagline"),
            original: t("original"),
            studios: read_texts(j, "studios"),
            age: t("age"),
            countries: read_texts(j, "countries"),
            roles: rows("roles").into_iter().filter_map(role).collect(),
            logo: t("logo"),
            chapters: j.list("chapters").iter().map(|c| Chapter { name: c.str("name").into(), ms: c.int("ms").unwrap_or(0), picture: c.str("picture").into() }).collect(),
            from: rows("from").into_iter().filter_map(|r| <[String; 2]>::try_from(r).ok().map(|[a, b]| (a, b))).collect(),
            marks: read_marks(j),
            awards: j.list("awards").iter().map(|a| Award { name: a.str("name").into(), year: int(a, "year"), won: a.yes("won"), of: a.str("of").into() }).collect(),
            ..More::default()
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_as_text() {
        let role = Role { id: "7".into(), name: "Ada \"Bell\"".into(), part: "The keeper".into(), kind: "actor".into(), picture: "a.jpg".into() };
        let mark = Mark::new("Somewhere", "8.3", 512);
        let more = More {
            tagline: "Lights out".into(),
            studios: vec!["Harbour".into()],
            roles: vec![role],
            chapters: vec![Chapter { name: "One".into(), ms: 5000, picture: "b.jpg".into() }],
            from: vec![("Page".into(), "https://example.org".into())],
            marks: vec![mark.clone()],
            awards: vec![Award { name: "Best lamp".into(), year: 1999, won: true, ..Award::default() }],
            ..More::default()
        };
        let details = MovieDetails { plot: "A story\nof two lines".into(), rating: 7.5, seconds: 5400, more, ..MovieDetails::default() };
        let p = LoadPage {
            show: Some(details.clone()),
            details,
            episode: Some(Episode { id: "e1".into(), season: 1, number: 2, marks: vec![mark], ..Episode::default() }),
            subtitles: vec![Outside { url: "c.srt".into(), language: "eng".into(), name: "English".into(), beside: true }],
            times: "introstartms=1\nintroendms=2".into(),
            timeline: Some(Timeline { sheets: vec!["d.jpg".into()], width: 320, height: 180, across: 10, down: 10, every: 10_000, count: 9 }),
        };
        assert_eq!(LoadPage::read(&Json::read(&p.json().text()).unwrap()), p);
        for s in ["{}", "[]", "{\"timeline\":{\"numbers\":[1]},\"details\":7,\"subtitles\":[3]}"] {
            LoadPage::read(&Json::read(s).unwrap());
        }
    }

    #[test]
    fn names_of_files() {
        let a = name_of("http://192.168.1.20:18333/media/Items/5/Images/Primary?tag=x&maxHeight=720&ApiKey=secret");
        assert_eq!(a, name_of("https://films.example.org/media/Items/5/Images/Primary?tag=x&maxHeight=720&ApiKey=other"));
        assert!(is_name(&a) && a.ends_with(".jpg") && a != name_of("http://192.168.1.20:18333/media/Items/5/Images/Primary?tag=y&maxHeight=720"));
        assert_ne!(name_of("https://one.example/p/1.png"), name_of("https://two.example/p/1.png"));
        assert!(name_of("http://h/a/b.srt?x=1").ends_with(".srt") && name_of("/etc/passwd").is_empty() && name_of("").is_empty());
        assert!(!is_name("../../x.jpg") && !is_name("0123456789abcdef.a/b") && !is_name(""));
    }
}
