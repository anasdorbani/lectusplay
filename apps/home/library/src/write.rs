//! NFO files beside the films, for other programs and for a new start, when the owner wants them.
//! Only those are ever written over that LectusPlay wrote and nobody changed since: the first lines have the sum of the rest.

use crate::known::{Known, sum};
use crate::nfo;
use crate::settings::write_whole;
use crate::tree::{join, split};
use crate::{FolderKind, Item, Library, lock, names, now};
use lectusplay_core::folder::split_name;
use lectusplay_know::{Facts, Job, Look, Sort};
use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::SeqCst;

const HEAD: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<!-- Written by LectusPlay (";
const TAIL: &str = "). It changes with the library. Once you change it, it is yours and stays as it is. -->\n";
const MANY: usize = 200;

struct Plan {
    folder: String,
    root: PathBuf,
    way: String,
    sort: Sort,
    facts: Facts,
    /// What a person said.
    hand: Vec<String>,
    /// Nothing is known that the name does not say.
    bare: bool,
}

/// Whether LectusPlay wrote this, and nobody else since.
pub fn is_ours(b: &[u8]) -> bool {
    let Some(r) = b.strip_prefix(HEAD.as_bytes()) else { return false };
    let Some((mark, body)) = r.split_at_checked(16) else { return false };
    body.strip_prefix(TAIL.as_bytes()).is_some_and(|b| sum(b).as_bytes()[..16] == *mark)
}
/// Of one of ours only the numbers elsewhere and what a person said: the rest is asked for again.
pub fn ours(b: &[u8], sort: Sort) -> Facts {
    let f = nfo::read(b, sort).into_iter().next().unwrap_or_default();
    let said = nfo::said(b);
    let Ok(serde_json::Value::Object(mut o)) = serde_json::to_value(&f) else { return Facts::default() };
    o.retain(|k, _| k == "ids" || said.contains(k));
    serde_json::from_value(o.into()).unwrap_or_default()
}
/// The names of the fields that say something.
pub fn fields(f: &Facts) -> Vec<String> {
    serde_json::to_value(f).ok().and_then(|v| Some(v.as_object()?.keys().filter(|k| *k != "ids" && *k != "pictures").cloned().collect())).unwrap_or_default()
}

fn whole(body: &str) -> Vec<u8> {
    format!("{HEAD}{}{TAIL}{body}", &sum(body.as_bytes())[..16]).into_bytes()
}

fn safe(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.trim().chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            // XML knows no others of these.
            c if c < ' ' && !['\n', '\t'].contains(&c) || matches!(c, '\u{fffe}' | '\u{ffff}') => {}
            c => o.push(c),
        }
    }
    o
}

fn xml(f: &Facts, sort: Sort, hand: &[String]) -> String {
    let root = match sort {
        Sort::Show => "tvshow",
        Sort::Season => "season",
        Sort::Episode => "episodedetails",
        _ => "movie",
    };
    let mut o = format!("<{root}>\n");
    let mut put = |tag: &str, text: &str| {
        if !text.trim().is_empty() {
            let _ = writeln!(o, "  <{tag}>{}</{}>", safe(text), tag.split(' ').next().unwrap_or(tag));
        }
    };
    let number = |n: Option<i32>| n.map(|n| n.to_string()).unwrap_or_default();
    put("title", f.name.as_deref().unwrap_or(""));
    put("originaltitle", f.original.as_deref().unwrap_or(""));
    put("sorttitle", f.sort.as_deref().unwrap_or(""));
    put(if sort == Sort::Season { "seasonnumber" } else { "season" }, &number(f.season));
    put("episode", &number(f.number));
    put("episodenumberend", &number(f.last));
    put("tagline", f.tagline.as_deref().unwrap_or(""));
    put("plot", f.about.as_deref().unwrap_or(""));
    put("year", &number(f.year));
    put(if sort == Sort::Episode { "aired" } else { "premiered" }, f.date.as_deref().unwrap_or(""));
    put("enddate", f.ended.as_deref().unwrap_or(""));
    put("runtime", &f.minutes.map(|m| m.to_string()).unwrap_or_default());
    put("mpaa", f.age.as_deref().unwrap_or(""));
    for (tag, l) in [("genre", &f.genres), ("studio", &f.studios), ("country", &f.countries), ("tag", &f.tags), ("trailer", &f.trailers)] {
        l.iter().for_each(|x| put(tag, x));
    }
    for (n, (from, key)) in f.ids.iter().enumerate() {
        put(&format!("uniqueid type=\"{}\" default=\"{}\"", safe(from), n == 0), key);
    }
    for (job, tag) in [(Job::Director, "director"), (Job::Writer, "credits"), (Job::Producer, "producer"), (Job::Composer, "composer"), (Job::Creator, "creator")] {
        f.people.iter().filter(|p| p.job == job).for_each(|p| put(tag, &p.name));
    }
    for p in f.pictures.iter().filter(|p| p.at.starts_with("https://")) {
        let aspect = match p.look {
            Look::Poster if sort == Sort::Episode => "thumb",
            Look::Poster => "thumb aspect=\"poster\"",
            Look::Thumb => "thumb aspect=\"landscape\"",
            Look::Logo => "thumb aspect=\"clearlogo\"",
            Look::Banner => "thumb aspect=\"banner\"",
            Look::Disc => "thumb aspect=\"discart\"",
            _ => continue,
        };
        put(aspect, &p.at);
    }
    if let Some(r) = f.rating {
        let votes = f.votes.map(|v| format!("<votes>{v}</votes>")).unwrap_or_default();
        let _ = writeln!(o, "  <ratings><rating name=\"default\" max=\"10\" default=\"true\"><value>{r:.1}</value>{votes}</rating></ratings>");
    }
    if let Some((name, key)) = &f.collection {
        let key = if key.bytes().all(|b| b.is_ascii_digit()) && !key.is_empty() { format!(" tmdbcolid=\"{key}\"") } else { String::new() };
        let _ = writeln!(o, "  <set{key}><name>{}</name></set>", safe(name));
    }
    let wide: Vec<_> = f.pictures.iter().filter(|p| p.look == Look::Backdrop && p.at.starts_with("https://")).map(|p| format!("<thumb>{}</thumb>", safe(&p.at))).collect();
    if !wide.is_empty() {
        let _ = writeln!(o, "  <fanart>{}</fanart>", wide.concat());
    }
    for (n, p) in f.people.iter().filter(|p| matches!(p.job, Job::Actor | Job::Guest)).enumerate() {
        let _ = write!(o, "  <actor><name>{}</name><role>{}</role><order>{n}</order>", safe(&p.name), safe(&p.part));
        if p.job == Job::Guest {
            o.push_str("<type>GuestStar</type>");
        }
        if p.picture.starts_with("https://") {
            let _ = write!(o, "<thumb>{}</thumb>", safe(&p.picture));
        }
        if !p.id.is_empty() {
            let _ = write!(o, "<tmdbid>{}</tmdbid>", safe(&p.id));
        }
        o.push_str("</actor>\n");
    }
    // Whom to thank, and what a person said, for LectusPlay itself.
    let _ = writeln!(o, "  <lectusplay><hand>{}</hand>{}</lectusplay>", hand.join(" "), f.from.iter().map(|x| format!("<from>{}</from>", safe(x))).collect::<String>());
    let _ = writeln!(o, "</{root}>");
    o
}

/// The folder of a show, from one of its episodes. None when it has none of its own.
pub fn show_dir(kind: FolderKind, way: &str) -> Option<String> {
    let (dir, name) = split(way);
    let above: Vec<String> = dir.split('/').filter(|a| !a.is_empty()).map(Into::into).collect();
    let e = names::episode(&above, split_name(name).0, kind == FolderKind::Shows).filter(|e| e.deep > 0)?;
    Some(above[..(above.len() + 1).saturating_sub(e.deep).clamp(1, above.len())].join("/"))
}

/// Where the NFO of an item belongs.
fn target(k: &Known, i: &Item, kind: FolderKind) -> Option<String> {
    let tree = k.trees.get(&i.folder)?;
    let mut ways: Vec<&str> = match i.sort {
        Sort::Movie | Sort::Episode => i.files.iter().filter(|f| f.folder.is_empty() || f.folder == i.folder).map(|f| f.way.as_str()).collect(),
        Sort::Show => k
            .items
            .values()
            .filter(|e| e.item.show == i.id && e.item.sort == Sort::Episode)
            .flat_map(|e| &e.item.files)
            .filter(|f| f.folder.is_empty() || f.folder == i.folder)
            .map(|f| f.way.as_str())
            .collect(),
        Sort::Season => k
            .items
            .values()
            .filter(|e| e.item.parent == i.id && e.item.sort == Sort::Episode)
            .flat_map(|e| &e.item.files)
            .filter(|f| f.folder.is_empty() || f.folder == i.folder)
            .map(|f| f.way.as_str())
            .collect(),
        _ => return None,
    };
    ways.sort();
    match i.sort {
        Sort::Show => ways.iter().find_map(|w| show_dir(kind, w)).map(|d| join(&d, "tvshow.nfo")),
        Sort::Season => ways.iter().find(|w| names::season(split(split(w).0).1).is_some() && show_dir(kind, w).is_none_or(|d| d != split(w).0)).map(|w| join(split(w).0, "season.nfo")),
        _ => {
            let named = |w: &&str| {
                let (dir, name) = split(w);
                let (up, last) = split(dir);
                let own = if last.eq_ignore_ascii_case("VIDEO_TS") {
                    up
                } else if last.eq_ignore_ascii_case("STREAM") && split(up).1.eq_ignore_ascii_case("BDMV") {
                    split(up).0
                } else {
                    return Some(join(dir, &format!("{}.nfo", split_name(name).0)));
                };
                (!own.is_empty()).then(|| join(own, "movie.nfo"))
            };
            let all: Vec<String> = ways.iter().filter_map(named).collect();
            all.iter().find(|w| crate::tree::entry(tree, w).is_some()).or(all.first()).cloned()
        }
    }
}

impl Library {
    /// Writes what changed, a few at a time. How many were looked at.
    pub(crate) fn write_nfos(&self) -> usize {
        let l: Vec<String> = {
            let mut k = lock(&self.known);
            let l: Vec<String> = k.to_write.iter().take(MANY).cloned().collect();
            l.iter().for_each(|i| {
                k.to_write.remove(i);
            });
            l
        };
        for id in &l {
            if self.over.load(SeqCst) {
                break;
            }
            let Some(p) = self.plan(id) else { continue };
            match write(&p) {
                Ok(Some((size, changed))) => lock(&self.known).wrote(id, &p.folder, &p.way, size, changed, now()),
                Ok(None) => {}
                // Mostly a disk that may only be read. One word is enough.
                Err(e) => {
                    if lock(&self.no_nfo).insert(p.folder.clone()) {
                        eprintln!("No NFO files can be written to \"{}\": {e}", p.root.display());
                    }
                }
            }
        }
        l.len()
    }

    fn plan(&self, id: &str) -> Option<Plan> {
        let k = lock(&self.known);
        let x = k.items.get(id)?;
        let i = &x.item;
        let f = k.folders.iter().find(|f| f.id == i.folder && !k.away.contains(&f.id))?;
        if f.kind == FolderKind::Home || x.todo.is_some() || lock(&self.no_nfo).contains(&f.id) {
            return None;
        }
        let way = target(&k, i, f.kind)?;
        // Another NFO already speaks for it.
        if x.nfo > 1 && x.nfo != crate::tree::entry(k.trees.get(&f.id)?, &way).map_or(0, |e| crate::build::stamp(&f.path, &way, e.size, e.changed)) {
            return None;
        }
        let l = &i.layers;
        let mut hand = fields(&l.hand);
        hand.extend(fields(&l.nfo).into_iter().filter(|x| !hand.contains(x)).collect::<Vec<_>>());
        hand.sort();
        Some(Plan { folder: f.id.clone(), root: PathBuf::from(&f.path), way, sort: i.sort, facts: i.facts.clone(), bare: *l.outside == Facts::default() && hand.is_empty(), hand })
    }
}

/// Size and time of what was written; None when there was nothing to do.
fn write(p: &Plan) -> std::io::Result<Option<(u64, i64)>> {
    let path: PathBuf = p.way.split('/').fold(p.root.clone(), |p, x| p.join(x));
    let new = whole(&xml(&p.facts, p.sort, &p.hand));
    let may = |path: &Path| match std::fs::read(path) {
        Ok(b) => Ok(is_ours(&b) && b != new),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(!p.bare),
        Err(e) => Err(e),
    };
    // The folder went meanwhile: that is no fault of the disk.
    if !path.parent().is_some_and(Path::is_dir) || !may(&path)? {
        return Ok(None);
    }
    write_whole(&path, &new, false)?;
    let m = std::fs::metadata(&path)?;
    let changed = m.modified()?.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    Ok(Some((m.len(), changed)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use lectusplay_know::{Picture, Role};

    #[test]
    fn written_and_read() {
        let s = |x: &str| Some(x.to_string());
        let who = |n: &str, job, part: &str| Role { name: n.into(), job, part: part.into(), ..Role::default() };
        let f = Facts {
            name: s("Lamps & <Fog>"),
            original: s("Lampes"),
            tagline: s("\"Bright\""),
            about: s("One.\n\nTwo\u{1}."),
            year: Some(1931),
            date: s("1931-02-03"),
            minutes: Some(88),
            rating: Some(7.4),
            votes: Some(12),
            age: s("PG"),
            genres: vec!["Drama".into(), "Mystery".into()],
            people: vec![who("Ada Example", Job::Actor, "The keeper"), who("Bo Example", Job::Guest, ""), who("Cy Example", Job::Director, "")],
            ids: [("imdb".to_string(), "tt0017136".to_string()), ("tmdb".into(), "19".into())].into(),
            pictures: vec![
                Picture { look: Look::Poster, at: "https://image.tmdb.org/a.jpg".into(), ..Picture::default() },
                Picture { look: Look::Backdrop, at: "https://image.tmdb.org/b.jpg".into(), ..Picture::default() },
            ],
            collection: Some(("Light".into(), "5".into())),
            trailers: vec!["https://www.youtube.com/watch?v=abc".into()],
            ..Facts::default()
        };
        let b = whole(&xml(&f, Sort::Movie, &["name".into(), "about".into()]));
        assert!(is_ours(&b));
        let r = nfo::read(&b, Sort::Movie).remove(0);
        assert_eq!(r.people.iter().map(|p| (p.name.as_str(), p.job, p.part.as_str())).collect::<Vec<_>>().len(), 3);
        let r = Facts { people: f.people.clone(), ..r };
        assert_eq!(r, Facts { about: s("One.\n\nTwo."), ..f });
        // Only what a person said, and the numbers.
        let o = ours(&b, Sort::Movie);
        assert_eq!((o.name, o.about, o.ids.len(), o.year, o.genres.len()), (r.name, r.about, 2, None, 0));
        // One letter more, and it is somebody else's.
        let mut c = b.clone();
        c.push(b' ');
        assert!(!is_ours(&c) && !is_ours(b"") && !is_ours(&b[..90]) && !is_ours(b"<movie><title>x</title></movie>"));
        assert!(!is_ours(&String::from_utf8(b).unwrap().replace("88", "89").into_bytes()));
        let e = xml(&Facts { name: s("Fog"), season: Some(1), number: Some(2), last: Some(3), ..Facts::default() }, Sort::Episode, &[]);
        let r = &nfo::read(e.as_bytes(), Sort::Episode)[0];
        assert_eq!((r.season, r.number, r.last), (Some(1), Some(2), Some(3)));
        assert_eq!(nfo::read(xml(&Facts { season: Some(4), ..Facts::default() }, Sort::Season, &[]).as_bytes(), Sort::Season)[0].season, Some(4));
        assert_eq!((show_dir(FolderKind::Films, "A/Log/Season 1/Log S01E01.mkv").as_deref(), show_dir(FolderKind::Films, "Log S01E01.mkv")), (Some("A/Log"), None));
    }
}
