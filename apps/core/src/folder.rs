//! Films and shows that are files: in a folder of this computer, or on LectusPlay Home. Their names are tidied and they become a [`List`] like that of any service.
//! In the list an address is only the way inside the folder, so that the folder can move; [`folder_place`] and [`home_place`] make a real one of it.

use crate::home::sid;
use crate::java::{lower, rx, upper};
use crate::json::Json;
use crate::lists::{Facts, List, PlaylistEpisode, Writer};
use crate::names::{self, Name, mark, read_episode};
use crate::net::{Ask, Cancel, Post, send};
use crate::{Kind, Problem};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

pub const VIDEO: [&str; 18] = ["mkv", "mp4", "m4v", "mov", "webm", "avi", "ts", "m2ts", "mts", "mpg", "mpeg", "wmv", "flv", "ogv", "divx", "vob", "3gp", "asf"];
pub const SUBS: [&str; 6] = ["srt", "vtt", "ass", "ssa", "sub", "smi"];
pub const PICTURES: [&str; 4] = ["jpg", "jpeg", "png", "webp"];
const MOST: usize = 50_000;

/// Subtitles beside a film: where, the language or "", and what else the name says.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Beside {
    pub url: String,
    pub language: String,
    pub name: String,
}

/// One film or episode, wherever it is.
#[derive(Clone, Debug, Default)]
struct File {
    id: String,
    /// The folders above it, the highest first.
    above: Vec<String>,
    /// Without its end.
    name: String,
    ext: String,
    url: String,
    size: u64,
    /// Seconds since 1970.
    added: i64,
    picture: String,
    /// That of its folder.
    cover: String,
}

rx! {
    YEAR = new(r"(?<!\d)((?:19|20)\d\d)(?![\dp])", true);
    // Where the name ends and what the file is made of begins.
    MADE = new(r"(?<![\p{L}\d])(2160p|1440p|1080[pi]|720p|576p|540p|480p|4k|uhd|fhd|blu-?ray|bd-?rip|br-?rip|bd-?remux|remux|web-?dl|web-?rip|web|hdtv|pdtv|hd-?rip|dvd-?rip|dvd-?scr|dvd-?[59r]|dvd|hdcam|telesync|x\.?26[45]|h\.?26[45]|hevc|avc|av1|xvid|divx|hdr10\+?|hdr|dolby|dovi|10-?bit|8-?bit|aac|ac-?3|e-?ac-?3|dts|truehd|atmos|ddp?5?|proper|repack|internal|limited|multi|vostfr|truefrench|vff|vfq|vfi|vf2|subbed|dubbed|amzn|nf|dsnp|hmax)(?![\p{L}\d])", true);
    CUT = new(r"(?<![\p{L}\d])(director'?s cut|extended(?: cut| edition)?|theatrical(?: cut)?|unrated|uncut|final cut|special edition|remastered|criterion|imax|restored)(?![\p{L}\d])", true);
    GROUP = new(r"^\s*\[[^\]]{1,30}\]\s*(?=\S)", false);
    // "S01E03E04", "S01E03-04"
    SEVERAL = new(r"((?:S\s?\d{1,2}[\s._-]*E|(?<!\d)\d{1,2}x)\d{1,3})(?:[\s._]?-?[\s._]?(?:E|\d{1,2}x)\d{1,3}|-\d{1,3}(?![\dp]))+", true);
    SEASON = whole(r"(?:(.*?)[\s._-]+)?(?:season|saison|staffel|temporada|stagione|series|s)[\s._-]*(\d{1,2})(?:\D.*)?", true);
    SPECIALS = whole(r"(?:specials?|sp[ée]ciaux|season 0+)", true);
    LONG = whole(r"(.*?)[\s._-]*(?:season|saison|staffel|temporada|stagione)[\s._-]*(\d{1,2})[\s,._-]*(?:episode|[ée]pisode|folge|episodio|ep)[\s._-]*(\d{1,4})\b[\s._:-]*(.*)", true);
    NUMBER = whole(r"(?:.*?[\s._-])??(?:episode|[ée]pisode|folge|ep|e)?[\s._-]*(\d{1,3})(?:[\s._:-]+(.*))?", true);
    WEAK = whole(r"(?:movie|film|video|title|vts|index|main|play|feature|disc|cd|dvd|track|t)?[\s._-]*\d*(?:[\s._-]\d+)*", true);
    EXTRA = whole(r"(?:.*[\s._-])?(?:sample|trailer|teaser|featurette|deleted scenes?|behind the scenes|interview)(?:[\s._-]*\d*)", true);
    EXTRAS = whole(r"(?:samples?|extras?|trailers?|featurettes?|behind the scenes|deleted scenes|interviews?|bonus|shorts|subs?|subtitles)", true);
}

/// "film.mkv" as "film" and "mkv".
pub fn split_name(n: &str) -> (&str, String) {
    match n.rfind('.') {
        Some(i) if i > 0 && n.len() - i <= 6 => (&n[..i], lower(&n[i + 1..])),
        _ => (n, String::new()),
    }
}

/// "The.General.1926.1080p" with spaces.
pub fn spaced(s: &str) -> String {
    let s = s.replace('_', " ");
    let s = if s.contains(' ') { s } else { s.replace('.', " ") };
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}
/// Without the signs around it.
pub fn trimmed(s: &str) -> String {
    let s = s.trim_matches(|c: char| c.is_whitespace() || "-–._,:[({|".contains(c)).trim_start_matches([')', ']', '}']);
    // "Metropolis (Restored)" keeps its bracket only when both are there.
    if s.ends_with([')', ']']) && !s.contains(['(', '[']) { s.trim_end_matches([')', ']']).trim_end().into() } else { s.into() }
}

/// What a file's or a folder's name says about a film or a show.
pub fn tidy(raw: &str) -> Name {
    let s = spaced(raw);
    let s = GROUP.replace(&s, |_| String::new()).into_owned();
    let mut n = Name::default();
    let made = MADE.find_at(&s, 0).map(|m| m.start()).filter(|&i| i > 0);
    // The last year before that; "2001 A Space Odyssey 1968" and "1917 2019" begin with a number that is their name.
    let (mut at, mut from) = (None, 0);
    while let Some(m) = YEAR.find_at(&s, from) {
        if made.is_none_or(|e| m.start() < e) && m.start() > 0 && !trimmed(&s[..m.start()]).is_empty() {
            at = Some(m.start());
            n.year = m.str(1).parse().unwrap_or(0);
        }
        from = m.end();
    }
    let cut = CUT.find(&s).filter(|m| m.start() > 0 && at.is_some_and(|a| m.start() > a) || at.is_none() && m.start() > 0 && made.is_some());
    let end = [at, made, cut.as_ref().map(|m| m.start())].into_iter().flatten().min().unwrap_or(s.len());
    n.title = trimmed(&s[..end]);
    if n.title.is_empty() {
        n.title = trimmed(&s);
    }
    let rest = &s[end..];
    n.tag = cut.map(|m| {
        let t = lower(m.str(1));
        t[..1].to_uppercase() + &t[1..]
    });
    let up = upper(rest);
    let word = |w: &str| up.split(|c: char| !c.is_alphanumeric() && c != '+' && c != '-').any(|x| x == w);
    let any = |l: &[&str]| l.iter().any(|w| word(w));
    n.quality = if any(&["2160P", "4K", "UHD"]) {
        4
    } else if any(&["1080P", "1080I", "1440P", "FHD"]) {
        3
    } else if any(&["720P", "HD", "HDRIP", "HDTV"]) {
        2
    } else if any(&["576P", "540P", "480P", "DVDRIP", "DVD-RIP", "DVD", "SD"]) {
        1
    } else {
        0
    };
    for (l, m) in [
        (&["HDR", "HDR10", "HDR10+"][..], mark::HDR),
        (&["DV", "DOVI", "DOLBY"], mark::DOLBY),
        (&["HEVC", "X265", "H265"], mark::HEVC),
        (&["3D"], mark::THREE_D),
        (&["CAM", "HDCAM", "TELESYNC"], mark::CAM),
        (&["VOSTFR", "SUBBED"], mark::SUBS),
        (&["DUBBED"], mark::DUB),
        (&["MULTI", "DUAL"], mark::ALSO),
    ] {
        if any(l) {
            n.extra |= m;
        }
    }
    if n.extra & mark::DOLBY > 0 && !any(&["DV", "DOVI"]) && !up.contains("DOLBY VISION") {
        n.extra &= !mark::DOLBY;
    }
    if up.contains("H 265") || up.contains("H.265") || up.contains("X 265") {
        n.extra |= mark::HEVC;
    }
    // Only whole words, and not the one that is the group's name at the end.
    let french = ["FRENCH", "TRUEFRENCH", "VFF", "VFQ", "VFI", "VF2", "VF", "VOSTFR"];
    n.language = if any(&french) {
        names::language_of_code("FR")
    } else {
        up.split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() > 4).find_map(|w| names::LANGUAGES.iter().take(36).skip(1).position(|l| upper(l) == w)).map_or(0, |i| i as u8 + 1)
    };
    n
}

/// Which show, season and episode a file is, and the episode's own name.
fn part_of(f: &File) -> Option<(Name, i32, i32, String)> {
    let raw = spaced(&f.name);
    let s = GROUP.replace(&raw, |_| String::new()).into_owned();
    let last = f.above.last().map(|a| spaced(a)).unwrap_or_default();
    // "The Keeper's Log/Season 1", or "The Keeper's Log S01".
    let season = SEASON.find(&last).map(|m| (m.str(1).to_string(), m.str(2).parse().unwrap_or(1))).or_else(|| SPECIALS.is_match(&last).then(|| (String::new(), 0)));
    let above = || match &season {
        Some((name, _)) if !trimmed(name).is_empty() => name.clone(),
        Some(_) => f.above.iter().rev().nth(1).cloned().unwrap_or_default(),
        None => last.clone(),
    };
    let (show, season, number, title) = if let Some(m) = LONG.find(&s) {
        (m.str(1).to_string(), m.str(2).parse().unwrap_or(1), m.str(3).parse().unwrap_or(0), m.str(4).to_string())
    } else if let Some((show, a, b, title)) = read_episode(&SEVERAL.replace(&s, |m| m.str(1).into())) {
        (show, a, b, title)
    } else {
        // Only a number: it is an episode when its folder is a season.
        let (_, season) = season.clone()?;
        let m = NUMBER.find(&s)?;
        (String::new(), season, m.str(1).parse().ok()?, m.get(2).unwrap_or("").to_string())
    };
    let mut n = tidy(&show);
    if trimmed(&show).is_empty() {
        n = tidy(&above());
    } else if n.year == 0 {
        // "First Light (2019)/First Light S01E01": the folder knows the year.
        let a = tidy(&above());
        if names::same(&a.title) == names::same(&n.title) {
            n.year = a.year;
        }
    }
    if n.title.is_empty() {
        return None;
    }
    // How sharp it is stands behind the numbers.
    let more = tidy(&format!("x {title}"));
    let (q, l, e) = (more.quality, more.language, more.extra);
    n.quality = n.quality.max(q);
    n.language = if n.language > 0 { n.language } else { l };
    n.extra |= e;
    n.tag = None;
    let end = MADE.find(&title).map_or(title.len(), |m| m.start());
    let title = trimmed(&title[..end]);
    Some((n, season, number, title))
}

// ---- for the library of LectusPlay Home, which goes on from here

pub use crate::java::plain;
pub use crate::names::same;

/// Which show, season and episode a file is, from its folders (the highest first) and its name without the end; and the key [`show_ids`] wants.
pub fn episode_of(above: &[String], name: &str) -> Option<(Name, i32, i32, String, String)> {
    let (n, s, e, title) = part_of(&File { above: above.to_vec(), name: name.into(), ..File::default() })?;
    let key = show_key(&n);
    Some((n, s, e, title, key))
}
/// Where what the file is made of begins: "1080p", "BluRay".
pub fn made_at(s: &str) -> Option<usize> {
    MADE.find_at(s, 0).map(|m| m.start())
}
/// "movie", "title 1", "VTS_01_1": a name that says nothing.
pub fn is_weak(s: &str) -> bool {
    WEAK.is_match(&spaced(s))
}
/// "Trailer", "Making of - featurette".
pub fn is_extra_name(s: &str, size: u64) -> bool {
    is_extra(s, size)
}

fn show_key(n: &Name) -> String {
    format!("{}/{}", names::same(&n.title), n.year)
}
/// Two shows of one name where only some files say the year are one show: what each of these keys really is.
fn one_show(keys: impl Iterator<Item = String>) -> BTreeMap<String, String> {
    let all: BTreeSet<String> = keys.collect();
    let real = |k: &String| {
        let start = k.strip_suffix('0').filter(|s| s.ends_with('/'))?;
        let mut known = all.range(start.to_string()..).take_while(|x| x.starts_with(start)).filter(|x| *x != k);
        known.next().filter(|_| known.next().is_none()).cloned()
    };
    all.iter().map(|k| (k.clone(), real(k).unwrap_or_else(|| k.clone()))).collect()
}
/// What the shows with these keys are called in every list: the name alone, so that the TV app and the others know the same one; with the year for the second of a name.
pub fn show_ids(keys: impl Iterator<Item = String>) -> BTreeMap<String, String> {
    let real = one_show(keys);
    let mut ids = HashSet::new();
    let mut names = HashMap::new();
    for key in real.values().collect::<BTreeSet<_>>() {
        let (plain, year) = key.split_once('/').unwrap_or((key, ""));
        names.insert(key.clone(), if ids.insert(plain.to_string()) { plain.to_string() } else { format!("{plain}-{year}") });
    }
    real.into_iter().map(|(k, r)| (k, names.get(&r).cloned().unwrap_or_default())).collect()
}

fn list_of(service: u16, mut files: Vec<File>) -> List {
    let mut w = Writer::new(service);
    files.sort_by(|a, b| (&a.above, &a.name).cmp(&(&b.above, &b.name)));
    let mut in_folder: HashMap<&[String], u32> = HashMap::new();
    for f in &files {
        *in_folder.entry(&f.above).or_default() += 1;
    }
    let mut shows: BTreeMap<String, (Name, String, i64)> = BTreeMap::new();
    let mut films: Vec<(Name, &File)> = vec![];
    let mut parts = vec![];
    let mut had = HashSet::new();
    for f in &files {
        if let Some((name, season, number, title)) = part_of(f) {
            let key = show_key(&name);
            // Two files of one episode: the first counts.
            if had.insert((key.clone(), season, number)) {
                let s = shows.entry(key.clone()).or_insert_with(|| (name, String::new(), 0));
                s.2 = s.2.max(f.added);
                if s.1.is_empty() {
                    s.1 = f.cover.clone();
                }
                parts.push((key, PlaylistEpisode { show: String::new(), season, number, id: f.id.clone(), title, url: f.url.clone() }));
            }
            continue;
        }
        let mut n = tidy(&f.name);
        let alone = in_folder[f.above.as_slice()] == 1;
        if let Some(a) = f.above.last().filter(|_| alone || WEAK.is_match(&spaced(&f.name))).map(|a| tidy(a)) {
            let weak = WEAK.is_match(&spaced(&f.name));
            if (weak || n.year == 0 && a.year > 0) && !a.title.is_empty() {
                (n.title, n.year) = (a.title, a.year);
                n.quality = if n.quality > 0 { n.quality } else { a.quality };
                n.language = if n.language > 0 { n.language } else { a.language };
                n.extra |= a.extra;
                n.tag = n.tag.or(a.tag);
            }
        }
        films.push((n, f));
    }
    let real = one_show(shows.keys().cloned());
    let ids = show_ids(shows.keys().cloned());
    shows.retain(|k, _| real[k] == *k);
    parts.iter_mut().for_each(|p| p.0 = real[&p.0].clone());
    let mut num = 0;
    for (n, f) in films {
        num += 1;
        let icon = if !f.picture.is_empty() {
            &f.picture
        } else if in_folder[f.above.as_slice()] == 1 {
            &f.cover
        } else {
            ""
        };
        w.put(Kind::Movie, &f.id, n, Facts { icon: Some(icon), added: f.added, num, ext: Some(&f.ext), url: Some(&f.url), ..Facts::default() });
    }
    for (key, (n, cover, added)) in shows {
        num += 1;
        let id = &ids[&key];
        w.put(Kind::Series, id, n, Facts { icon: Some(&cover), added, num, ..Facts::default() });
        for (_, mut e) in parts.iter().filter(|p| p.0 == key).cloned() {
            e.show = id.clone();
            w.list.episodes.push(e);
        }
    }
    let mut seen = HashSet::new();
    w.list.episodes.retain(|e| seen.insert((e.show.clone(), e.season, e.number)));
    w.finish(true)
}

fn is_extra(name: &str, size: u64) -> bool {
    let n = spaced(name);
    // A film may well be called "The Interview".
    n.contains(' ') && EXTRA.is_match(&n) && size < 400 << 20 || lower(&n) == "sample" || lower(&n) == "trailer"
}

// ---------------------------------------------------------------- a folder here

fn away(e: ErrorKind) -> Problem {
    if e == ErrorKind::PermissionDenied {
        Problem::server("LectusPlay may not look into this folder. Choose it again.", "Not allowed")
    } else {
        Problem::server("This folder is not there now. Is its disk connected?", "Not there")
    }
}

/// Looks through a folder. `on` is told how many films there are so far.
pub fn read_folder(service: u16, root: &Path, cancel: &Cancel, on: &dyn Fn(u32)) -> Result<List, Problem> {
    let first = fs::read_dir(root).map_err(|e| away(e.kind()))?;
    let mut files = vec![];
    look(first, root, &mut vec![], &mut HashSet::new(), &mut files, cancel, on);
    if cancel.is_cancelled() {
        return Err(Problem::cancelled());
    }
    // Nothing at all where a disk was is a place without its disk.
    if files.is_empty() {
        return Err(Problem::server("There are no films in this folder.", "No films"));
    }
    Ok(list_of(service, files))
}

fn look(l: fs::ReadDir, root: &Path, above: &mut Vec<String>, been: &mut HashSet<PathBuf>, to: &mut Vec<File>, cancel: &Cancel, on: &dyn Fn(u32)) {
    let (mut folders, mut files, mut pictures) = (vec![], vec![], HashMap::new());
    for e in l.flatten() {
        let p = e.path();
        let Some(n) = p.file_name().map(|n| n.to_string_lossy().into_owned()).filter(|n| !n.starts_with(['.', '$', '@'])) else { continue };
        match fs::metadata(&p) {
            Ok(m) if m.is_dir() => folders.push((n, p)),
            Ok(m) if m.is_file() => {
                let (stem, ext) = split_name(&n);
                if VIDEO.contains(&ext.as_str()) && !is_extra(stem, m.len()) {
                    files.push((stem.to_string(), ext, n.clone(), m));
                } else if PICTURES.contains(&ext.as_str()) {
                    pictures.insert(lower(stem), format!("file:{}", p.to_string_lossy()));
                }
            }
            _ => {}
        }
    }
    files.sort_by(|a, b| a.2.cmp(&b.2));
    folders.sort();
    let cover = |p: &HashMap<String, String>| ["poster", "folder", "cover", "movie", "show"].iter().find_map(|k| p.get(*k)).cloned().unwrap_or_default();
    let mut own = cover(&pictures);
    if own.is_empty() && !above.is_empty() && !files.is_empty() {
        // The poster of a show lies above its seasons.
        let last = spaced(&above[above.len() - 1]);
        if SEASON.is_match(&last) || SPECIALS.is_match(&last) {
            let up = above[..above.len() - 1].iter().fold(root.to_path_buf(), |p, a| p.join(a));
            own = ["poster", "folder", "cover", "show"]
                .iter()
                .flat_map(|k| PICTURES.iter().map(move |e| format!("{k}.{e}")))
                .map(|n| up.join(n))
                .find(|p| p.is_file())
                .map(|p| format!("file:{}", p.to_string_lossy()))
                .unwrap_or_default();
        }
    }
    for (stem, ext, name, m) in files {
        if to.len() >= MOST || cancel.is_cancelled() {
            return;
        }
        let url = above.iter().map(String::as_str).chain([name.as_str()]).collect::<Vec<_>>().join("/");
        let small = lower(&stem);
        to.push(File {
            id: sid(&url),
            above: above.clone(),
            picture: pictures.get(&small).or_else(|| pictures.get(&format!("{small}-poster"))).cloned().unwrap_or_default(),
            cover: own.clone(),
            name: stem,
            ext,
            url,
            size: m.len(),
            added: m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as i64),
        });
        if to.len().is_multiple_of(50) || to.len() == 1 {
            on(to.len() as u32);
        }
    }
    if above.len() >= 8 {
        return;
    }
    for (n, p) in folders {
        // A link can lead back to where it came from.
        if EXTRAS.is_match(&spaced(&n)) || !fs::canonicalize(&p).is_ok_and(|d| been.insert(d)) {
            continue;
        }
        if let Ok(l) = fs::read_dir(&p) {
            above.push(n);
            look(l, root, above, been, to, cancel, on);
            above.pop();
        }
    }
}

/// Where a film of the folder is now, with the subtitles beside it or in a folder "Subs".
pub fn folder_place(root: &Path, url: &str) -> Result<(String, Vec<Beside>), Problem> {
    let p = url.split('/').filter(|x| !x.is_empty() && *x != "..").fold(root.to_path_buf(), |p, x| p.join(x));
    if let Err(e) = fs::metadata(&p) {
        return Err(if fs::metadata(root).is_ok() && e.kind() == ErrorKind::NotFound { Problem::server("This file is not in the folder any more.", "Not there") } else { away(e.kind()) });
    }
    let stem = p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let mut subs = vec![];
    if let Some(dir) = p.parent() {
        subs = subtitles_in(dir, &stem);
        for x in ["Subs", "subs", "Subtitles", "subtitles", "Sub"] {
            for d in [dir.join(x), dir.join(x).join(&stem)] {
                let alone = d.ends_with(&stem);
                let l = if alone { subtitles_in(&d, "") } else { subtitles_in(&d, &stem) };
                subs.extend(l);
            }
        }
    }
    let mut had = HashSet::new();
    subs.retain(|s| fs::canonicalize(&s.url).is_ok_and(|p| had.insert(p)));
    Ok((p.to_string_lossy().into_owned(), subs))
}

/// The subtitle files whose names begin like the film's; all of them for "".
fn subtitles_in(dir: &Path, stem: &str) -> Vec<Beside> {
    let Ok(l) = fs::read_dir(dir) else { return vec![] };
    let mut l: Vec<PathBuf> = l.flatten().map(|e| e.path()).collect();
    l.sort();
    l.iter()
        .filter_map(|p| {
            let n = p.file_name()?.to_string_lossy().into_owned();
            let (s, ext) = split_name(&n);
            let rest = s.strip_prefix(stem)?;
            // "Film 2.srt" is not one of "Film.mkv".
            let fits = SUBS.contains(&ext.as_str())
                && (stem.is_empty() || rest.is_empty() || rest.starts_with(['.', '_', '-', ' ', '(', '[']) && !rest.trim_start_matches(['.', '_', '-', ' ']).starts_with(|c: char| c.is_ascii_digit()));
            fits.then(|| beside(p.to_string_lossy().into_owned(), rest))
        })
        .collect()
}

/// "en.forced", "French", "pt-BR", "2_English".
fn beside(url: String, rest: &str) -> Beside {
    let words: Vec<String> = rest.split(['.', '_', ' ', '(', ')', '[', ']']).filter(|w| !w.is_empty()).map(lower).collect();
    let mut b = Beside { url, ..Beside::default() };
    for w in &words {
        let n = names::language_of_code(w.split('-').next().unwrap_or(w)) as usize;
        let n = if n > 0 { n } else { names::LANGUAGES.iter().take(36).skip(1).position(|l| lower(l) == *w).map_or(0, |i| i + 1) };
        if n > 0 && b.language.is_empty() {
            b.language = names::LANGUAGE_CODES[n].to_lowercase();
        }
    }
    let said = |l: &[&str]| words.iter().any(|w| l.contains(&w.as_str()));
    b.name = if said(&["forced", "foreign"]) {
        "Only foreign parts".into()
    } else if said(&["sdh", "cc", "hi"]) && (b.language != "hi" || words.len() > 1) {
        "With sounds".into()
    } else {
        String::new()
    };
    b
}

// ---------------------------------------------------------------- films of LectusPlay Home

fn home_ask(address: &str, token: &str, cancel: &Cancel) -> Result<Json, Problem> {
    let a = Ask { agent: "LectusPlay", headers: None, connect: Duration::from_secs(5), wait: Duration::from_secs(60), cancel };
    let key = format!("Bearer {token}");
    match send(&format!("{address}/v1/films"), &a, &Post { method: "GET", headers: &[("Authorization", &key)], body: "" }, 64 << 20) {
        Ok((200, b)) => Json::read(&b[..]).map_err(|_| Problem::server("This is not LectusPlay Home.", "Not Home")),
        Ok((401, _)) => Err(Problem::new(crate::ProblemKind::Login, "This device has left LectusPlay Home. Join it again under Your devices.", "Not joined")),
        Ok((c, _)) => Err(Problem::server(format!("LectusPlay Home answered with error {c}."), format!("Error {c}"))),
        Err(_) if cancel.is_cancelled() => Err(Problem::cancelled()),
        Err(_) => Err(Problem::server("LectusPlay Home does not answer. Is its computer on, and are you at home?", "No answer")),
    }
}
fn films(j: &Json) -> &[Json] {
    if let Some(Json::List(l)) = j.get("films") { l } else { &[] }
}

/// The films in the folder of Home.
pub fn read_home(service: u16, address: &str, token: &str, cancel: &Cancel) -> Result<List, Problem> {
    let j = home_ask(address, token, cancel)?;
    let files: Vec<File> = films(&j)
        .iter()
        .map(|f| File {
            id: f.text("id"),
            above: f.text("folder").split(['/', '\\']).filter(|x| !x.is_empty()).map(Into::into).collect(),
            name: f.text("name"),
            ext: f.text("ext"),
            url: format!("/v1/film/{}", f.text("id")),
            size: f.text("size").parse().unwrap_or(0),
            added: f.text("added").parse::<i64>().unwrap_or(0) / 1000,
            ..File::default()
        })
        .filter(|f| !f.id.is_empty() && !is_extra(&f.name, f.size) && !f.above.iter().any(|a| EXTRAS.is_match(&spaced(a))))
        .collect();
    if files.is_empty() {
        return Err(Problem::server("LectusPlay Home has no films. Give it a folder with HOME_FILMS.", "No films"));
    }
    Ok(list_of(service, files))
}

/// Where a film of Home plays; it needs the token as a "Bearer" there, and so do its subtitles.
pub fn home_place(address: &str, token: &str, url: &str, cancel: &Cancel) -> Result<(String, Vec<Beside>), Problem> {
    let j = home_ask(address, token, cancel)?;
    let id = url.rsplit('/').next().unwrap_or("");
    let Some(f) = films(&j).iter().find(|f| f.text("id") == id) else { return Err(Problem::server("LectusPlay Home does not have this film any more.", "Not there")) };
    let subs = if let Some(Json::List(l)) = f.get("subs") { &l[..] } else { &[] };
    Ok((format!("{address}{url}"), subs.iter().map(|s| beside(format!("{address}/v1/film/{id}/subs/{}", s.text("n")), &s.text("name"))).collect()))
}

// ---------------------------------------------------------------- single links

/// The number of a link: the same as in a playlist, on every device.
pub fn link_id(url: &str) -> String {
    format!("{:x}", crate::java::hash_code(url))
}

/// Whether an address looks like a channel and not like a film with an end.
pub fn is_channel(url: &str) -> bool {
    let u = lower(url);
    let path = u.split(['?', '#']).next().unwrap_or("");
    let end = path.rsplit('/').next().and_then(|n| n.rsplit_once('.')).map_or("", |x| x.1);
    !u.starts_with("http") || end == "ts" || end != "mpd" && !VIDEO.contains(&end)
}

/// Films and channels that somebody added one by one: name, address, and whether it is a channel.
pub fn link_list(service: u16, links: &[(String, String, bool)]) -> List {
    let mut w = Writer::new(service);
    for (i, (name, url, live)) in links.iter().enumerate() {
        let n = if *live { Name { title: name.trim().into(), ..Name::default() } } else { tidy(name) };
        w.put(if *live { Kind::Live } else { Kind::Movie }, &link_id(url), n, Facts { num: i as i32 + 1, url: Some(url), ..Facts::default() });
    }
    w.finish(true)
}

impl List {
    /// How many of one kind.
    pub fn count(&self, kind: Kind) -> usize {
        self.rows.iter().filter(|r| r.kind == kind).count()
    }
    /// Whether there is something new, for a folder that was looked at again.
    pub fn like(&self, o: &List) -> bool {
        self.text == o.text && self.episodes == o.episodes && self.rows.iter().map(|r| r.added).eq(o.rows.iter().map(|r| r.added))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_of_files() {
        for (raw, title, year, quality) in [
            ("The.General.1926.1080p.BluRay.x264-GRP", "The General", 1926, 3),
            ("Metropolis (1927) [2160p] [HDR]", "Metropolis", 1927, 4),
            ("Nosferatu", "Nosferatu", 0, 0),
            ("1917.2019.720p.WEB-DL", "1917", 2019, 2),
            ("2001 Shadows (1968)", "2001 Shadows", 1968, 0),
            ("[GRP] Night_Train_DVDRip", "Night Train", 0, 1),
            ("Charade 1963", "Charade", 1963, 0),
            ("Web of Lamps", "Web of Lamps", 0, 0),
            ("Mr. Lamp and the Sea (1931)", "Mr. Lamp and the Sea", 1931, 0),
        ] {
            let n = tidy(raw);
            assert_eq!((n.title.as_str(), n.year, n.quality), (title, year, quality), "{raw}");
        }
        let n = tidy("Detour.1945.FRENCH.Remastered.1080p.HEVC");
        assert_eq!((n.title.as_str(), n.language, n.extra & mark::HEVC > 0, n.tag.as_deref()), ("Detour", 2, true, Some("Remastered")));
    }

    #[test]
    fn names_of_episodes() {
        for (path, show, year, season, number, title) in [
            ("The.Keepers.Log.S01E02.The.Lamp.720p.WEB.mkv", "The Keepers Log", 0, 1, 2, "The Lamp"),
            ("The Keeper's Log/Season 2/03 - Storm.mkv", "The Keeper's Log", 0, 2, 3, "Storm"),
            ("First Light (2019)/First Light - 1x04 - Dawn.mp4", "First Light", 2019, 1, 4, "Dawn"),
            ("First Light (2019)/Saison 1/Episode 5.mp4", "First Light", 2019, 1, 5, ""),
            ("First Light/Specials/S00E01 Making of.mp4", "First Light", 0, 0, 1, "Making of"),
            ("Log/S01E03E04.mkv", "Log", 0, 1, 3, ""),
            ("Log/Log S01E03-E04 Both.mkv", "Log", 0, 1, 3, "Both"),
            ("Log Season 1 Episode 7 Fog.mkv", "Log", 0, 1, 7, "Fog"),
            ("Log.S02.1080p/log.s02e09.1080p.mkv", "log", 0, 2, 9, ""),
        ] {
            let mut above: Vec<String> = path.split('/').map(Into::into).collect();
            let name = split_name(&above.pop().unwrap()).0.to_string();
            let (n, s, e, t) = part_of(&File { above, name, ..File::default() }).unwrap_or_else(|| panic!("{path}"));
            assert_eq!((n.title.as_str(), n.year, s, e, t.as_str()), (show, year, season, number, title), "{path}");
        }
        let l = link_list(1, &[("Harbour".into(), "https://x.example/live/a.m3u8".into(), true), ("Detour 1945".into(), "https://x.example/d.mp4".into(), false)]);
        assert_eq!((l.count(Kind::Live), l.count(Kind::Movie)), (1, 1));
        assert!(is_channel("rtsp://x/y") && is_channel("http://x/live.m3u8?t=1") && !is_channel("http://x/a.mkv?b=1") && !is_channel("http://x/a.mpd") && is_channel("http://x/live/7.ts"));
        for name in ["Metropolis (1927)", "Apollo 13", "1917"] {
            assert!(part_of(&File { name: name.into(), ..File::default() }).is_none(), "{name}");
        }
    }
}
