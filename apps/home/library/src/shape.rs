//! From files to titles: which files are one film, which are an episode, and which belong to another. Only names are looked at here, so the same folders always give the same.

use crate::FolderKind;
use crate::names::{self, Film};
use crate::tree::{Tree, below, is_sound, is_video, join, split};
use lectusplay_core::folder::{is_weak, same, spaced, split_name};
use std::collections::{BTreeMap, HashMap};

/// One film, episode or extra: a file, or several that follow each other.
#[derive(Clone, Debug, PartialEq)]
pub struct One {
    pub way: String,
    /// The rest of it, in order.
    pub parts: Vec<String>,
    pub edition: String,
    /// "4K HDR", as far as the name says.
    pub label: String,
    pub what: Says,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Says {
    Film {
        title: String,
        year: i32,
        ids: Vec<(String, String)>,
        /// The folder that is only for this film, if there is one.
        own: Option<String>,
    },
    Episode(names::Episode),
    Video {
        title: String,
        date: Option<String>,
    },
    Photo {
        title: String,
        day: Option<String>,
    },
    Book,
    AudioBook {
        /// The folder of a book in several files.
        base: String,
    },
    /// What the name says, for files without tags.
    Song {
        title: String,
        disc: i32,
        number: i32,
    },
    Extra {
        kind: &'static str,
        title: String,
        /// The folder of what it belongs to, and how that begins ("" for the whole folder).
        owner: String,
        begins: String,
    },
}

/// The first folder of a way; "" for files at the top.
pub fn unit_of(dir: &str) -> &str {
    dir.split('/').next().unwrap_or("")
}

/// The titles of one folder at the top and all below it ("" for only the files at the top itself).
pub fn shape(tree: &Tree, kind: FolderKind, unit: &str) -> Vec<One> {
    match kind {
        FolderKind::Music => return crate::music::shape(tree, unit),
        FolderKind::Photos => return crate::photos::shape(tree, unit),
        FolderKind::Books | FolderKind::AudioBooks => return crate::books::shape(tree, unit),
        FolderKind::Podcasts => return vec![],
        _ => {}
    }
    let mut l = vec![];
    let dirs: Vec<&str> = if unit.is_empty() { vec![""] } else { below(tree, unit).map(|x| x.0.as_str()).collect() };
    for dir in dirs {
        one_folder(tree, kind, dir, &mut l);
    }
    parts_in_folders(l)
}

fn one_folder(tree: &Tree, kind: FolderKind, dir: &str, to: &mut Vec<One>) {
    let Some(d) = tree.get(dir) else { return };
    let above: Vec<String> = if dir.is_empty() { vec![] } else { dir.split('/').map(Into::into).collect() };
    let one = |name: &str, what: Says| One { way: join(dir, name), parts: vec![], edition: String::new(), label: String::new(), what };
    if kind == FolderKind::Home {
        for e in d.files.iter().filter(|e| is_video(&e.name)) {
            let stem = split_name(&e.name).0;
            let title = stem.replace('_', " ").split_whitespace().collect::<Vec<_>>().join(" ");
            to.push(one(&e.name, Says::Video { title, date: names::camera_day(stem) }));
        }
        return;
    }
    if disc(tree, dir, &above, to) {
        return;
    }
    // A folder of extras, or one inside it.
    let extras = above.iter().enumerate().find_map(|(i, a)| names::extras_folder(a).map(|k| (i, k)));
    if let Some((i, k)) = extras {
        // At the top it can be the name of a show.
        let title = i == 0 && (kind == FolderKind::Shows || below(tree, &above[0]).any(|(w, _)| names::season(split(w).1).is_some()));
        if !title {
            if !k.is_empty() && i > 0 {
                let owner = above[..i].join("/");
                for e in d.files.iter().filter(|e| is_video(&e.name) || k == "theme" && is_sound(&e.name)) {
                    to.push(one(&e.name, Says::Extra { kind: k, title: extra_title(split_name(&e.name).0), owner: owner.clone(), begins: String::new() }));
                }
            }
            return;
        }
    }
    if let Some(e) = d.files.iter().find(|e| is_sound(&e.name) && split_name(&e.name).0.eq_ignore_ascii_case("theme"))
        && !dir.is_empty()
    {
        to.push(one(&e.name, Says::Extra { kind: "theme", title: "Theme".into(), owner: dir.into(), begins: String::new() }));
    }

    let mut left: Vec<(&str, &str)> = vec![];
    for e in d.files.iter().filter(|e| is_video(&e.name)) {
        let stem = split_name(&e.name).0;
        match names::extra(stem, e.size) {
            Some((_, "")) => {}
            Some((begins, k)) => {
                let title = if begins.is_empty() { extra_title(stem) } else { extra_title(&stem[begins.len().min(stem.len())..]) };
                to.push(one(&e.name, Says::Extra { kind: k, title, owner: dir.into(), begins }));
            }
            None => left.push((stem, &e.name)),
        }
    }
    let own = above.last().map(String::as_str).filter(|a| names::part_folder(a).is_none());
    // Parts of one film stand together: "cd1", "cd2".
    let own_title = own.map(|a| same(&names::film(a).title)).unwrap_or_default();
    let mut stacks: BTreeMap<String, Vec<(u32, &str)>> = BTreeMap::new();
    for (stem, name) in &left {
        if let Some((base, n, weak)) = names::part(stem)
            && !base.is_empty()
        {
            let f = names::film(&base);
            // "part" is also a word of names; then it only counts when the rest is a whole name.
            if !weak || f.year > 0 || same(&f.title) == own_title || names::episode(&above, &base, kind == FolderKind::Shows).is_some_and(|e| !e.absolute) {
                stacks.entry(base.to_lowercase()).or_default().push((n, name));
            }
        }
    }
    let mut first: HashMap<&str, (String, Vec<String>)> = HashMap::new();
    let mut rest: Vec<&str> = vec![];
    for (_, mut l) in stacks {
        l.sort();
        l.dedup_by_key(|x| x.0);
        if l.len() > 1 && l[0].0 == 1 {
            let base = names::part(split_name(l[0].1).0).map(|p| p.0).unwrap_or_default();
            rest.extend(l[1..].iter().map(|x| x.1));
            first.insert(l[0].1, (base, l[1..].iter().map(|x| join(dir, x.1)).collect()));
        }
    }
    let mut films: Vec<(One, Film, String)> = vec![];
    for (stem, name) in left.iter().filter(|x| !rest.contains(&x.1)) {
        let (stem, parts) = first.get(name).cloned().unwrap_or_else(|| (stem.to_string(), vec![]));
        if matches!(kind, FolderKind::Shows | FolderKind::Mixed)
            && let Some(e) = names::episode(&above, &stem, kind == FolderKind::Shows)
        {
            let f = Film { quality: e.quality, marks: e.marks, language: e.language, ..Film::default() };
            to.push(One { parts, label: f.label(), edition: names::clean(&stem).edition, ..one(name, Says::Episode(e)) });
            continue;
        }
        films.push((One { parts, ..one(name, Says::Video { title: String::new(), date: None }) }, names::film(&stem), stem));
    }
    let own_film = own.map(names::film);
    let alone = films.len() == 1;
    for (mut o, mut f, stem) in films {
        let mut mine = None;
        if let (Some(a), Some(folder)) = (&own_film, own) {
            let weak = is_weak(&stem);
            let alike = same(&a.title) == same(&f.title) && (a.year == 0 || f.year == 0 || a.year == f.year);
            let version = names::version(folder, &stem);
            let known = a.year > 0 && (f.year == 0 || f.year == a.year) || !a.ids.is_empty();
            if !same(&a.title).is_empty() && (weak || alike || version.is_some() || alone && known) {
                f.title = a.title.clone();
                f.year = if a.year > 0 { a.year } else { f.year };
                for id in &a.ids {
                    if !f.ids.iter().any(|x| x.0 == id.0) {
                        f.ids.push(id.clone());
                    }
                }
                if f.edition.is_empty() {
                    f.edition = version.or(alone.then(|| a.edition.clone())).unwrap_or_default();
                }
                if alone {
                    f.quality = if f.quality > 0 { f.quality } else { a.quality };
                    f.marks |= a.marks;
                    f.language = if f.language > 0 { f.language } else { a.language };
                }
                mine = Some(dir.to_string());
            } else if alone && a.title.is_empty() {
                mine = None;
            }
        }
        // Alone in its folder it has the pictures there, whatever that is called.
        if alone && !dir.is_empty() && mine.is_none() && d.subs.iter().all(|s| names::extras_folder(s).is_some() || ["subs", "subtitles", "extrafanart"].contains(&s.to_lowercase().as_str())) {
            mine = Some(dir.to_string());
        }
        o.label = f.label();
        o.edition = f.edition;
        o.what = Says::Film { title: f.title, year: f.year, ids: f.ids, own: mine };
        to.push(o);
    }
}

fn extra_title(stem: &str) -> String {
    let s = spaced(&stem.replace('-', " "));
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// A DVD or a Blu-ray as it was on its disc is one film: its longest one.
fn disc(tree: &Tree, dir: &str, above: &[String], to: &mut Vec<One>) -> bool {
    let is = |i: usize, name: &str| above.len() > i && above[above.len() - 1 - i].eq_ignore_ascii_case(name);
    let Some(d) = tree.get(dir) else { return false };
    let vts = |n: &str| n.to_uppercase().strip_prefix("VTS_").and_then(|r| r.strip_suffix(".VOB").map(String::from)).and_then(|r| Some((r.get(..2)?.to_string(), r.get(3..)?.parse::<u32>().ok()?)));
    let blu = above.iter().position(|a| a.eq_ignore_ascii_case("BDMV"));
    let (deep, first, parts) = if is(0, "VIDEO_TS") || d.files.iter().any(|e| vts(&e.name).is_some_and(|v| v.1 > 0)) {
        type Set<'a> = (u64, Vec<(u32, &'a str)>);
        let mut sets: BTreeMap<String, Set> = BTreeMap::new();
        for e in &d.files {
            // Number 0 is the menu.
            if let Some((set, n)) = vts(&e.name).filter(|v| v.1 > 0) {
                let s = sets.entry(set).or_default();
                s.0 += e.size;
                s.1.push((n, &e.name));
            }
        }
        let Some((_, mut l)) = sets.into_values().rev().max_by_key(|s| s.0) else { return is(0, "VIDEO_TS") };
        l.sort();
        (usize::from(is(0, "VIDEO_TS")), l[0].1, l[1..].iter().map(|x| join(dir, x.1)).collect())
    } else if let Some(at) = blu {
        if !(is(0, "STREAM") && at + 2 == above.len()) {
            return true;
        }
        let Some(e) = d.files.iter().filter(|e| is_video(&e.name)).max_by_key(|e| e.size) else { return true };
        (2, &*e.name, vec![])
    } else {
        return false;
    };
    let own = &above[..above.len() - deep];
    let f = names::film(own.last().map_or("", String::as_str));
    if !f.title.is_empty() {
        to.push(One { way: join(dir, first), parts, label: f.label(), edition: f.edition, what: Says::Film { title: f.title, year: f.year, ids: f.ids, own: Some(own.join("/")) } });
    }
    true
}

/// "Film/CD1/a.avi" and "Film/CD2/a.avi" are one film.
fn parts_in_folders(l: Vec<One>) -> Vec<One> {
    let mut groups: BTreeMap<String, Vec<(u32, usize)>> = BTreeMap::new();
    for (i, o) in l.iter().enumerate() {
        let (up, last) = split(split(&o.way).0);
        if let (Says::Film { .. }, Some(n)) = (&o.what, names::part_folder(last)) {
            groups.entry(up.into()).or_default().push((n, i));
        }
    }
    if groups.is_empty() {
        return l;
    }
    let mut l: Vec<Option<One>> = l.into_iter().map(Some).collect();
    for (up, mut g) in groups.into_iter().filter(|g| !g.0.is_empty()) {
        g.sort();
        let f = names::film(split(&up).1);
        let rest: Vec<One> = g[1..].iter().filter_map(|x| l[x.1].take()).collect();
        if let Some(o) = &mut l[g[0].1] {
            o.parts.extend(rest.into_iter().flat_map(|r| [vec![r.way], r.parts].concat()));
            (o.edition, o.label) = (f.edition.clone(), f.label());
            o.what = Says::Film { title: f.title, year: f.year, ids: f.ids, own: Some(up) };
        }
    }
    l.into_iter().flatten().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::{Dir, Entry};
    use std::sync::Arc;

    pub fn tree(ways: &[(&str, u64)]) -> Tree {
        let mut t = Tree::new();
        t.insert(String::new(), Arc::default());
        for (w, size) in ways {
            let (d, n) = split(w);
            let mut up = String::new();
            for p in d.split('/').filter(|p| !p.is_empty()) {
                let next = join(&up, p);
                let u: &mut Dir = Arc::make_mut(t.entry(up.clone()).or_default());
                if !u.subs.iter().any(|s| s == p) {
                    u.subs.push(p.into());
                }
                t.entry(next.clone()).or_default();
                up = next;
            }
            let x = Arc::make_mut(t.entry(d.into()).or_default());
            x.files.push(Entry { name: n.into(), size: *size, ..Entry::default() });
            x.files.sort_by(|a, b| a.name.cmp(&b.name));
        }
        t
    }
    fn said(kind: FolderKind, ways: &[&str]) -> Vec<String> {
        let t = tree(&ways.iter().map(|w| (*w, 1000 + w.len() as u64)).collect::<Vec<_>>());
        let units: std::collections::BTreeSet<&str> = t.keys().map(|k| unit_of(k)).collect();
        units
            .into_iter()
            .flat_map(|u| shape(&t, kind, u))
            .map(|o| {
                let more = [o.edition.as_str(), o.label.as_str()].iter().filter(|x| !x.is_empty()).map(|x| format!(" <{x}>")).collect::<String>()
                    + &if o.parts.is_empty() { String::new() } else { format!(" +{}", o.parts.len()) };
                match o.what {
                    Says::Film { title, year, own, ids } => {
                        format!("film {title}|{year}{}{}{more}", if own.is_some() { " own" } else { "" }, ids.iter().map(|i| format!(" {}", i.1)).collect::<String>())
                    }
                    Says::Episode(e) => format!("{} {}x{}{} {}{more}", e.show, e.season, e.number, if e.last > 0 { format!("-{}", e.last) } else { String::new() }, e.title).trim_end().into(),
                    Says::Video { title, date } => format!("video {title} {}", date.unwrap_or_default()).trim_end().into(),
                    Says::Song { title, disc, number } => format!("song {title} {disc}-{number}"),
                    Says::Extra { kind, title, owner, begins } => format!("{kind} {title} of {owner}:{begins}"),
                    x => format!("{x:?}"),
                }
            })
            .collect()
    }

    #[test]
    fn films() {
        use FolderKind::*;
        assert_eq!(
            said(Films, &["Lamps (2010)/Lamps (2010) - 2160p.mkv", "Lamps (2010)/Lamps (2010) - [Extended] 1080p.mkv"]),
            ["film Lamps|2010 own <4K>", "film Lamps|2010 own <Extended> <Full HD>"]
        );
        assert_eq!(said(Films, &["Lamps (2010) [tmdbid-7]/movie.mkv"]), ["film Lamps|2010 own 7"]);
        assert_eq!(said(Films, &["Lamps (2010)/lmp-1080.x264.mkv"]), ["film Lamps|2010 own"]);
        assert_eq!(said(Films, &["Old/Lamps (2010).mkv", "Old/Tide.mkv", "Old/Lamps (2010) 720p.mkv"]), ["film Lamps|2010 <HD>", "film Lamps|2010", "film Tide|0"]);
        assert_eq!(said(Films, &["Lamps (2010)/Lamps (2010) cd1.avi", "Lamps (2010)/Lamps (2010) cd2.avi"]), ["film Lamps|2010 own +1"]);
        assert_eq!(said(Films, &["Lamps (2010)/CD1/a.avi", "Lamps (2010)/CD2/a.avi"]), ["film Lamps|2010 own +1"]);
        assert_eq!(said(Films, &["Tide Part 1.mkv", "Tide Part 2.mkv"]), ["film Tide Part 1|0", "film Tide Part 2|0"]);
        assert_eq!(said(Films, &["Tide (1950) Part 1.mkv", "Tide (1950) Part 2.mkv"]), ["film Tide|1950 +1"]);
        assert_eq!(said(Films, &["Lamps S01E01.mkv"]), ["film Lamps S01E01|0"]);
        assert_eq!(
            said(
                Films,
                &[
                    "Lamps (2010)/VIDEO_TS/VIDEO_TS.VOB",
                    "Lamps (2010)/VIDEO_TS/VTS_01_0.VOB",
                    "Lamps (2010)/VIDEO_TS/VTS_01_1.VOB",
                    "Lamps (2010)/VIDEO_TS/VTS_01_2.VOB",
                    "Lamps (2010)/VIDEO_TS/VTS_02_1.VOB"
                ]
            ),
            ["film Lamps|2010 own +1"]
        );
        assert_eq!(said(Films, &["Lamps (2010)/BDMV/STREAM/00001.m2ts", "Lamps (2010)/BDMV/STREAM/00002long.m2ts", "Lamps (2010)/BDMV/BACKUP/x.m2ts"]), ["film Lamps|2010 own"]);
    }

    #[test]
    fn extras() {
        assert_eq!(
            said(
                FolderKind::Films,
                &[
                    "Lamps (2010)/Lamps (2010).mkv",
                    "Lamps (2010)/Lamps (2010)-trailer.mp4",
                    "Lamps (2010)/Lamps (2010)-sample.mkv",
                    "Lamps (2010)/Deleted Scenes/The Pier.mkv",
                    "Lamps (2010)/theme.mp3",
                    "Lamps (2010)/backdrops/a.mp4",
                    "Trailers/x.mkv"
                ]
            ),
            ["theme Theme of Lamps (2010):", "trailer Trailer of Lamps (2010):Lamps (2010)", "film Lamps|2010 own", "deleted The Pier of Lamps (2010):", "theme A of Lamps (2010):"]
        );
    }

    #[test]
    fn shows() {
        use FolderKind::*;
        for kind in [Shows, Mixed] {
            assert_eq!(
                said(
                    kind,
                    &[
                        "Log (2019)/Season 1/Log S01E01-E02 1080p.mkv",
                        "Log (2019)/Season 1/Log S01E03 part1.mkv",
                        "Log (2019)/Season 1/Log S01E03 part2.mkv",
                        "Log (2019)/Extras/Making.mkv",
                        "Log (2019)/Specials/S00E01.mkv"
                    ]
                ),
                ["making Making of Log (2019):".replace("making", "other"), "Log 1x1-2  <Full HD>".into(), "Log 1x3 +1".replace("3 +", "3  +"), "Log 0x1".into()]
            );
        }
        assert_eq!(said(Shows, &["Extras/Season 1/Extras S01E01.mkv"]), ["Extras 1x1"]);
        assert_eq!(said(Mixed, &["Log/Log S01E01.mkv", "Tide (1950)/Tide (1950).mkv"]), ["Log 1x1", "film Tide|1950 own"]);
        assert_eq!(said(Home, &["Beach/VID_20190824_1015.mp4", "Beach/S01E01.mp4"]), ["video S01E01", "video VID 20190824 1015 2019-08-24"]);
    }

    #[test]
    fn songs() {
        let l = said(
            FolderKind::Music,
            &["A/Fog/01 - The_Pier.mp3", "A/Fog/02. Lamps.flac", "A/Fog/1-03 One.ogg", "A/Fog/cover.jpg", "A/99 Lamps.mp3", "A/7 - Rain.mp3", "B/3 Fog.mp3", "B/4 Rain.mp3", "B/5 Ice.mp3", "B/x.mkv"],
        );
        assert_eq!(l, ["song Rain 0-7", "song 99 Lamps 0-0", "song The Pier 0-1", "song Lamps 0-2", "song One 1-3", "song Fog 0-3", "song Rain 0-4", "song Ice 0-5"]);
    }
}
