//! What the names of files and folders say. It begins with what the core reads, which every app shares, and adds what the folders of Jellyfin, Emby and Kodi use.

use lectusplay_core::folder::{self, same, spaced, tidy, trimmed};
use lectusplay_core::{LANGUAGES, mark, quality_name};
use regex::Regex;
use std::sync::LazyLock;

macro_rules! rx {
    ($($name:ident = $p:expr;)*) => {
        $(static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($p).expect($p));)*
    };
}

rx! {
    ID = r"(?i)[\[{(]\s*(tmdb|imdb|tvdb|tvmaze|wikidata)(?:id)?\s*[-=:_ ]\s*([a-z0-9]{1,16})\s*[\]})]";
    TT = r"(?i)[\[{(]?\b(tt\d{7,9})\b[\]})]?";
    EDITION = r"(?i)[\[{]edition[-= ]([^\]}]{1,60})[\]}]";
    DEEP = r"(?i)[\[( ._-](3d[ ._-]?(?:h(?:alf)?|f(?:ull)?)?[ ._-]?(?:sbs|tab|ou)|h?(?:sbs|tab)|half[ ._-]?(?:sbs|ou|tab)|full[ ._-]?(?:sbs|ou|tab)|hou|mvc|3d)(?:[\]) ._-]|$)";
    PART = r"(?i)^(.*?)[\s._-]*[(\[]?\b(cd|dvd|part|pt|disc|disk)[\s._-]*(\d{1,2}|[a-d])[)\]]?$";
    PART_FOLDER = r"(?i)^(?:cd|dvd|disc|disk|part|pt)[\s._-]*(\d{1,2})$";
    SEASON = r"(?i)^(?:(.*?)[\s._-]+)?(?:season|saison|staffel|temporada|stagione|series|serie|seizoen|sezon|säsong|sæson|sesong|kausi|сезон|s)[\s._-]*(\d{1,4})(?:\D.*)?$";
    SPECIALS = r"(?i)^(?:specials?|sp[ée]ciaux|ovas?|extras? season)$";
    PLACE = r"(?i)(?:\bs\s?\d{1,4}[\s._-]*e|(?:^|\D)\d{1,2}x)(\d{1,4})((?:[\s._]?-?[\s._]?(?:e|\d{1,2}x)\d{1,4}|-\d{1,4}\b)+)";
    LONG_YEAR = r"(?i)^(.*?)[\s._-]*\bs(\d{4})[\s._-]*e(\d{1,4})\b[\s._:-]*(.*)$";
    DATE = r"^(.*?)[\s._(\[-]*\b((?:19|20)\d\d)[\s._-](0[1-9]|1[0-2])[\s._-](0[1-9]|[12]\d|3[01])\b[\s._)\]-]*(.*)$";
    DATE_BACK = r"^(.*?)[\s._(\[-]*\b(0[1-9]|[12]\d|3[01])[._-](0[1-9]|1[0-2])[._-]((?:19|20)\d\d)\b[\s._)\]-]*(.*)$";
    BRACKETS = r"\[[^\]]*\]|\([^)]*\)|\{[^}]*\}";
    ABSOLUTE = r"(?i)^(.*?)(?:\s+-)?(?:^|\s+)(?:episode|folge|ep\.?|e|#)?\s*(\d{1,4})(?:v\d)?(?:\s?-\s?(\d{1,4}))?(?:\s*(?:-|:)?\s+(.*))?$";
    ENDING = r"(?i)(?:[-._]|\s-\s)(trailer|sample|scene|clip|interview|behind[ ._-]?the[ ._-]?scenes|deleted(?:[ ._-]?scenes?)?|featurette|short|extra|other|teaser)s?[ ._-]?\d*$";
    SPACE_ENDING = r"(?i)\s(trailer|sample|teaser)$";
    CAMERA = r"(?i)^(?:(?:vid|img|mvi|dsc[nf]?|gopr|gh|gx|pxl|mov|wa|dji)[\s_-]*)?((?:19|20)\d\d)[-_.]?(0[1-9]|1[0-2])[-_.]?(0[1-9]|[12]\d|3[01])(?:\D.*|$)";
}

/// A name without its marks in brackets, and what they said.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Clean {
    pub text: String,
    pub ids: Vec<(String, String)>,
    pub edition: String,
    pub deep: bool,
}

pub fn clean(raw: &str) -> Clean {
    let mut c = Clean { text: raw.into(), ..Clean::default() };
    // Most names have none of it.
    if raw.contains(['[', '{', '(']) {
        for m in ID.captures_iter(raw) {
            let (from, key) = (m[1].to_lowercase(), &m[2]);
            let good = match from.as_str() {
                "imdb" => key.to_lowercase().starts_with("tt") || key.bytes().all(|b| b.is_ascii_digit()),
                "wikidata" => key.starts_with(['Q', 'q']),
                _ => key.bytes().all(|b| b.is_ascii_digit()),
            };
            let key = if from == "imdb" && !key.to_lowercase().starts_with("tt") { format!("tt{key:0>7}") } else { key.to_string() };
            if good && key != "0" {
                c.ids.push((from, key));
            }
        }
        c.text = ID.replace_all(&c.text, " ").into_owned();
        if let Some(m) = EDITION.captures(&c.text) {
            c.edition = spaced(m[1].trim());
        }
        c.text = EDITION.replace_all(&c.text, " ").into_owned();
    }
    if raw.contains("tt")
        && let Some(m) = TT.captures(&c.text)
    {
        c.ids.push(("imdb".into(), m[1].to_lowercase()));
        c.text = TT.replace(&c.text, " ").into_owned();
    }
    if raw.contains(['3', 's', 'S', 'o', 'O', 't', 'T', 'm', 'M'])
        && let Some(m) = DEEP.captures(&c.text)
        && let Some(x) = m.get(1)
    {
        // "Lamps 3D (2010)" is called so; behind the year or with "SBS" it says how it is made.
        let after = folder::made_at(&c.text).is_some_and(|i| i < x.start()) || tidy(&c.text[..x.start()]).year > 0;
        if after || x.as_str().len() > 2 && x.as_str().starts_with(['3', 'h', 'H', 'f', 'F']) {
            c.deep = true;
            c.text.replace_range(x.range(), "");
        }
    }
    if c.text != raw {
        c.text = c.text.replace("()", "").replace("[]", "").trim().to_string();
    }
    c
}

/// What a name says of a film.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Film {
    pub title: String,
    pub year: i32,
    pub ids: Vec<(String, String)>,
    pub edition: String,
    /// 4 = 4K, 3 = full HD, ...
    pub quality: u8,
    /// See `mark` of the core.
    pub marks: u16,
    pub language: u8,
}

/// `raw` without its end.
pub fn film(raw: &str) -> Film {
    let c = clean(raw);
    let mut n = tidy(&c.text);
    // "Concert 2021-05-06": the year ends the name, but another day is another film.
    if let Some(m) = DATE.captures(&spaced(&c.text)).filter(|m| n.year.to_string() == m[2]) {
        n.title = format!("{} {}-{}-{}", n.title, &m[2], &m[3], &m[4]);
    }
    let marks = n.extra | if c.deep { mark::THREE_D } else { 0 };
    let edition = if c.edition.is_empty() { n.tag.unwrap_or_default() } else { c.edition };
    Film { title: n.title, year: n.year, ids: c.ids, edition, quality: n.quality, marks, language: n.language }
}

impl Film {
    /// "4K HDR", "French": what sets it apart, as far as the name says.
    pub fn label(&self) -> String {
        let mut l = vec![];
        if self.quality > 0 {
            l.push(quality_name(self.quality));
        }
        match self.marks {
            m if m & mark::DOLBY > 0 => l.push("Dolby Vision"),
            m if m & mark::HDR > 0 => l.push("HDR"),
            _ => {}
        }
        if self.marks & mark::THREE_D > 0 {
            l.push("3D");
        }
        if self.language > 0 {
            l.push(LANGUAGES.get(self.language as usize).copied().unwrap_or(""));
        }
        l.join(" ")
    }
}

/// "Name (Year) - [Extended]" in the folder "Name (Year)": what the file's name adds to that of its folder, when that is no quality.
pub fn version(folder: &str, stem: &str) -> Option<String> {
    let (f, s) = (spaced(&clean(folder).text).to_lowercase(), spaced(&clean(stem).text));
    let rest = s.get(..f.len()).filter(|x| !f.is_empty() && x.to_lowercase() == f).map(|_| &s[f.len()..])?;
    let r = rest.trim_start();
    if !r.starts_with(['-', '–', '[', '{', '(']) {
        return None;
    }
    let r = trimmed(r);
    let r = trimmed(&r[..folder::made_at(&r).unwrap_or(r.len())]).replace(['[', ']'], "");
    let quality = r.is_empty() || r.chars().all(|c| c.is_ascii_digit()) || PART.is_match(&r) || LANGUAGES.iter().any(|l| l.eq_ignore_ascii_case(&r));
    (!quality && r.len() < 60).then_some(r)
}

/// "film cd2" as "film" and 2, and whether it says "part", which can also belong to the name.
pub fn part(stem: &str) -> Option<(String, u32, bool)> {
    let m = PART.captures(stem)?;
    let n = m[3].parse().unwrap_or_else(|_| m[3].to_ascii_lowercase().bytes().next().map_or(0, |b| u32::from(b - b'a') + 1));
    let weak = m[2].to_ascii_lowercase().starts_with('p');
    (n > 0).then(|| (trimmed(&m[1]), n, weak))
}
/// The folder "CD1" of a film.
pub fn part_folder(name: &str) -> Option<u32> {
    PART_FOLDER.captures(name)?[1].parse().ok()
}

/// What a folder of extras has in it: the kind, or "" for samples, which nobody wants.
pub fn extras_folder(name: &str) -> Option<&'static str> {
    Some(match spaced(&name.replace('-', " ")).to_lowercase().as_str() {
        "trailers" | "trailer" => "trailer",
        "behind the scenes" | "featurettes" | "featurette" | "making of" => "making",
        "deleted scenes" | "deleted" => "deleted",
        "interviews" | "interview" => "interview",
        "scenes" | "clips" => "scene",
        "shorts" => "short",
        "extras" | "extra" | "other" | "bonus" => "other",
        "theme music" | "backdrops" => "theme",
        "sample" | "samples" => "",
        _ => return None,
    })
}

/// "film-trailer" is an extra of "film"; the kind is "" for a sample. The size keeps a film called "The Last Interview" out of it.
pub fn extra(stem: &str, size: u64) -> Option<(String, &'static str)> {
    let kind = |w: &str| match w.to_lowercase().as_str() {
        "sample" => "",
        "trailer" | "teaser" => "trailer",
        "scene" | "clip" => "scene",
        "interview" => "interview",
        "featurette" => "making",
        "short" => "short",
        "extra" | "other" => "other",
        w if w.starts_with("deleted") => "deleted",
        _ => "making",
    };
    if let Some(m) = ENDING.captures(stem).or_else(|| SPACE_ENDING.captures(stem).filter(|_| size < 400 << 20))
        && let (Some(all), Some(w)) = (m.get(0), m.get(1))
        && all.start() > 0
    {
        return Some((stem[..all.start()].trim_end().to_string(), kind(w.as_str())));
    }
    let s = spaced(stem).to_lowercase();
    match s.trim_end_matches(|c: char| c.is_ascii_digit() || c == ' ') {
        "sample" => return Some((String::new(), "")),
        "trailer" | "teaser" => return Some((String::new(), "trailer")),
        _ => {}
    }
    folder::is_extra_name(stem, size).then(|| {
        (
            String::new(),
            if s.contains("trailer") || s.contains("teaser") {
                "trailer"
            } else if s.contains("sample") {
                ""
            } else if s.contains("deleted") {
                "deleted"
            } else if s.contains("interview") {
                "interview"
            } else {
                "making"
            },
        )
    })
}

/// "Season 1", "Staffel 2", "The Keeper's Log S01", "Specials": the show's name when it is there, and the number.
pub fn season(name: &str) -> Option<(String, i32)> {
    let s = spaced(name);
    if SPECIALS.is_match(&s) {
        return Some((String::new(), 0));
    }
    let m = SEASON.captures(&s)?;
    let n: i32 = m[2].parse().ok()?;
    // "Series 1984" is a name, "Season 2021" is not.
    (n < 200 || (1950..2100).contains(&n) && s.to_lowercase().starts_with("season")).then(|| (trimmed(m.get(1).map_or("", |x| x.as_str())), n))
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Episode {
    /// What the file or its folder calls the show.
    pub show: String,
    pub year: i32,
    pub ids: Vec<(String, String)>,
    pub season: i32,
    pub number: i32,
    /// The last one of several in the file, or 0.
    pub last: i32,
    /// "2021-05-06" when the show counts by days.
    pub date: String,
    pub title: String,
    /// Counted from the first of all seasons.
    pub absolute: bool,
    /// What 0.3.0 kept it under, or "".
    pub key: String,
    /// How many of the folders above are inside the show's own: 1 for a season, 0 when the show has none of its own.
    pub deep: usize,
    pub quality: u8,
    pub marks: u16,
    pub language: u8,
}

/// `above`: the folders over it, the highest first. `shows`: its folder has only shows in it, so more is taken for an episode.
pub fn episode(above: &[String], stem: &str, shows: bool) -> Option<Episode> {
    let c = clean(stem);
    let s = spaced(&c.text);
    let own = above.last();
    let fold = own.and_then(|a| season(&clean(a).text));
    let numbered = own.is_some_and(|a| shows && above.len() > 1 && a.len() < 3 && a.bytes().all(|b| b.is_ascii_digit()));
    let fold = fold.or_else(|| own.filter(|_| numbered).and_then(|a| Some((String::new(), a.parse().ok()?))));

    let core = folder::episode_of(above, stem);
    // The same without the marks in brackets, which the core does not know.
    let read = if c.text == stem { core.as_ref().map(|x| (x.0.clone(), x.1, x.2, x.3.clone())) } else { folder::episode_of(above, &c.text).map(|x| (x.0, x.1, x.2, x.3)) };
    let place = PLACE.captures(&s);
    // Whether the file alone says season and number, and what it calls the show.
    const NOBODY: &str = "Nobody";
    let alone = folder::episode_of(&[NOBODY.into()], &c.text).map(|x| if x.0.title == NOBODY { String::new() } else { x.0.title });
    let sure = alone.is_some();

    let mut e = Episode { ids: vec![], ..Episode::default() };
    let own_title = |t: &str| trimmed(&t[..folder::made_at(t).filter(|i| *i == 0 || !t[..*i].trim().is_empty()).unwrap_or(t.len())]);
    if let Some(m) = LONG_YEAR.captures(&s) {
        (e.show, e.season, e.number, e.title) = (tidy(&m[1]).title, m[2].parse().ok()?, m[3].parse().ok()?, own_title(&m[4]));
    } else if let Some(m) = DATE.captures(&s).map(|m| [1, 2, 3, 4, 5].map(|i| m[i].to_string())).or_else(|| DATE_BACK.captures(&s).map(|m| [1, 4, 3, 2, 5].map(|i| m[i].to_string()))).filter(|_| !sure)
        && (shows || fold.is_some())
    {
        let (y, mo, d): (i32, i32, i32) = (m[1].parse().ok()?, m[2].parse().ok()?, m[3].parse().ok()?);
        (e.season, e.number) = (y, mo * 100 + d);
        e.date = format!("{y}-{mo:02}-{d:02}");
        e.title = own_title(&m[4]);
        let n = tidy(&m[0]);
        (e.show, e.year) = (n.title, n.year);
    } else if let Some((n, season, number, title)) = read.filter(|_| sure || !shows || fold.is_some()) {
        (e.year, e.season, e.number, e.title) = (n.year, season, number, title);
        // Only what stands in the file itself; the folder comes below.
        e.show = alone.unwrap_or_default();
        (e.quality, e.marks, e.language) = (n.quality, n.extra, n.language);
        if let Some(l) = place.as_ref().filter(|_| sure).and_then(|m| m[2].rsplit(|c: char| !c.is_ascii_digit()).find(|x| !x.is_empty())?.parse().ok())
            && l > number
            && l - number < 50
        {
            e.last = l;
        }
        if let (false, Some((_, n))) = (sure, &fold) {
            e.season = *n;
        }
    } else if shows || stem.trim_start().starts_with('[') {
        // "[Group] Night Boat - 012 [1080p]"
        let bare = spaced(BRACKETS.replace_all(&s, " ").trim());
        let bare = &bare[..folder::made_at(&bare).filter(|i| *i > 0).unwrap_or(bare.len())];
        let m = ABSOLUTE.captures(bare.trim())?;
        let n: i32 = m[2].parse().ok()?;
        if (1900..2100).contains(&n) || m[1].is_empty() && above.is_empty() {
            return None;
        }
        e.show = tidy(&m[1]).title;
        if m[1].trim().is_empty() {
            e.show = String::new();
        }
        (e.season, e.number, e.absolute) = (fold.as_ref().map_or(1, |f| f.1), n, fold.is_none());
        e.last = m.get(3).and_then(|x| x.as_str().parse().ok()).filter(|l| *l > n && *l - n < 50).unwrap_or(0);
        e.title = m.get(4).map(|x| trimmed(x.as_str())).unwrap_or_default();
    } else {
        return None;
    }
    if e.quality == 0 {
        let n = tidy(&format!("x {}", BRACKETS.replace_all(&s, |m: &regex::Captures| m[0][1..m[0].len() - 1].to_string())));
        (e.quality, e.marks, e.language) = (n.quality, e.marks | n.extra, n.language);
    }

    // Who the show is: its folder says it best, when it has one.
    let (at, in_season) = match &fold {
        Some((name, _)) if !name.is_empty() => (Some(name.clone()), 1),
        Some(_) => (above.len().checked_sub(2).map(|i| above[i].clone()), 2),
        None => (own.cloned(), 1),
    };
    if let Some(at) = at {
        let c = clean(&at);
        let n = tidy(&c.text);
        let alike = same(&n.title) == same(&e.show);
        if !n.title.is_empty() && (e.show.is_empty() || fold.is_some() || shows || alike) {
            let year = if n.year > 0 || !alike { n.year } else { e.year };
            // "Night Boat S01/Night Boat S01E01": the season's folder is the show's.
            (e.show, e.year, e.deep) = (n.title, year, in_season);
            if matches!(&fold, Some((name, _)) if !name.is_empty()) && above.len() > 1 {
                let up = tidy(&clean(&above[above.len() - 2]).text);
                if same(&up.title) == same(&e.show) {
                    (e.year, e.deep) = (e.year.max(up.year), 2);
                }
            }
            e.ids = above[above.len() - e.deep.min(above.len())..].iter().flat_map(|a| clean(a).ids).collect();
        }
    }
    e.show = e.show.trim().to_string();
    if same(&e.show).is_empty() {
        return None;
    }
    e.key = core.map_or_else(String::new, |x| x.4);
    Some(e)
}

/// "2019-08-24", when a camera wrote the day into the name.
pub fn camera_day(stem: &str) -> Option<String> {
    let m = CAMERA.captures(stem)?;
    Some(format!("{}-{}-{}", &m[1], &m[2], &m[3]))
}

/// What a name is put in order by: small, without accents and the article in front, and numbers by their size.
pub fn order(name: &str) -> String {
    let s = folder::plain(name);
    let s = s.trim_start_matches(|c: char| !c.is_alphanumeric());
    const FIRST: [&str; 22] = ["the ", "a ", "an ", "le ", "la ", "les ", "l'", "l’", "un ", "une ", "der ", "die ", "das ", "ein ", "eine ", "el ", "los ", "las ", "il ", "lo ", "gli ", "de "];
    let s = FIRST.iter().find_map(|a| s.strip_prefix(a)).filter(|r| r.trim().len() > 1).unwrap_or(s);
    let mut o = String::with_capacity(s.len() + 8);
    let mut digits = String::new();
    for c in s.chars().chain(['\0']) {
        if c.is_ascii_digit() {
            digits.push(c);
            continue;
        }
        if !digits.is_empty() {
            o.push_str(&format!("{:0>8}", digits.trim_start_matches('0')));
            digits.clear();
        }
        if c.is_alphanumeric() || c == ' ' && !o.ends_with(' ') {
            o.push(c);
        }
    }
    o.trim_end().to_string()
}
