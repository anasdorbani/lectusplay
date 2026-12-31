//! Where a recording goes and what lies beside it: names that the library reads, an NFO, the picture of the guide, and the file itself packed anew. What a guide says is never believed to be a path.

use crate::ffmpeg::{self, INPUT};
use crate::types::{Airing, Kind, Recording};
use crate::words;
use jiff::tz::TimeZone;
use lectusplay_convert::{Inside, Tools, What, probe};
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Recordings that are not done lie here, where the library does not look.
pub const HIDDEN: &str = ".recording";

/// A name that every file system takes, and that leads nowhere.
pub fn safe(s: &str, most: usize) -> String {
    let odd =
        |c: char| c.is_control() || matches!(c, '<' | '>' | '"' | '/' | '\\' | '|' | '?' | '*' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{fffd}');
    let s: String = s.replace(": ", " - ").chars().map(|c| if odd(c) || c == ':' { ' ' } else { c }).collect();
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    // The library leaves out what begins with these, and Windows cuts what ends with a dot.
    let s = s.trim_start_matches(['.', '$', '@', '#', ' ', '-', '~']);
    let mut o = String::new();
    for c in s.chars() {
        if o.len() + c.len_utf8() > most {
            break;
        }
        o.push(c);
    }
    let o = o.trim_end_matches(['.', ' ', '-']).to_string();
    let stem = o.split('.').next().unwrap_or("").trim().to_uppercase();
    let taken = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL") || ["COM", "LPT"].iter().any(|p| stem.strip_prefix(p).is_some_and(|n| n.len() == 1 && n.bytes().all(|b| b.is_ascii_digit())));
    if o.is_empty() {
        "Recording".into()
    } else if taken {
        format!("{o}_")
    } else {
        o
    }
}

/// `Movies/Name (Year)/Name (Year)` or `Shows/Name/Season 01/Name - S01E02 - Title`, without an end. By its date when the episode has no number.
pub fn place(a: &Airing, kind: Kind, zone: &TimeZone) -> PathBuf {
    let name = safe(&a.title, 100);
    if a.film && kind != Kind::Series {
        let year = a.date.get(..4).filter(|y| !name.contains(*y)).map(|y| format!(" ({y})")).unwrap_or_default();
        let name = name + &year;
        return Path::new("Movies").join(&name).join(&name);
    }
    let sub = if a.sub.is_empty() { String::new() } else { format!(" - {}", safe(&a.sub, 80)) };
    let day = words::date(a.start, zone);
    let (season, file) = match (a.season, a.number) {
        (Some(s), Some(n)) => (format!("Season {s:02}"), format!("{name} - S{s:02}E{n:02}{sub}")),
        _ if sub.is_empty() => (format!("Season {}", &day[..4]), format!("{name} - {day} - {}", words::hour(a.start, zone))),
        _ => (format!("Season {}", &day[..4]), format!("{name} - {day}{sub}")),
    };
    Path::new("Shows").join(name).join(season).join(file)
}

/// A place that nothing has yet. The end is without its dot.
fn free(at: &Path, end: &str) -> PathBuf {
    let name = at.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let taken = |n: &str| ["ts", "mkv", "mp4", "aac"].iter().any(|e| at.with_file_name(format!("{n}.{e}")).exists());
    let n = (1..).map(|i| if i == 1 { name.clone() } else { format!("{name} ({i})") }).find(|n| !taken(n)).unwrap_or(name.clone());
    at.with_file_name(format!("{n}.{end}"))
}

/// Where in the folder it will be: a name that nothing has yet.
pub fn target(from: &Path, folder: &Path, at: &Path) -> PathBuf {
    free(&folder.join(at), from.extension().and_then(|e| e.to_str()).unwrap_or("ts"))
}
/// There. The same file system only gives it another name; another one gets a copy.
pub fn settle(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to.parent().unwrap_or(Path::new("/")))?;
    if fs::rename(from, to).is_err() {
        let part = to.with_extension("part");
        let r = fs::copy(from, &part).and_then(|_| File::open(&part)?.sync_all()).and_then(|()| fs::rename(&part, to));
        if r.is_err() {
            let _ = fs::remove_file(&part);
        }
        r?;
        fs::remove_file(from)?;
    }
    Ok(())
}

/// What it is by its first bytes.
pub fn end_of(b: &[u8]) -> &'static str {
    match b {
        [0x47, ..] => "ts",
        [_, _, _, _, b'f', b't', b'y', b'p', ..] => "mp4",
        [b'I', b'D', b'3', ..] | [0xff, 0xf0..=0xff, ..] => "aac",
        _ => "ts",
    }
}

fn xml(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o += "&amp;",
            '<' => o += "&lt;",
            '>' => o += "&gt;",
            '"' => o += "&quot;",
            '\n' | '\t' => o.push(c),
            c if c.is_control() || matches!(c, '\u{fffe}' | '\u{ffff}') => {}
            c => o.push(c),
        }
    }
    o
}

pub fn nfo(r: &Recording, kind: Kind, zone: &TimeZone) -> String {
    let a = &r.airing;
    let film = a.film && kind != Kind::Series;
    let mut o = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n");
    let root = if film { "movie" } else { "episodedetails" };
    o += &format!("<{root}>\n");
    let mut put = |k: &str, v: &str| {
        if !v.is_empty() {
            o += &format!("  <{k}>{}</{k}>\n", xml(v));
        }
    };
    let at = words::at(a.start, i64::MIN / 2, zone);
    if film {
        put("title", &a.title);
        put("year", a.date.get(..4).unwrap_or(""));
    } else {
        // An episode without a name is called by its day.
        put("title", if a.sub.is_empty() { &at } else { &a.sub });
        put("showtitle", &a.title);
        if let (Some(s), Some(n)) = (a.season, a.number) {
            put("season", &s.to_string());
            put("episode", &n.to_string());
        }
        put("aired", if a.date.len() == 10 { &a.date } else { "" });
        if a.date.len() != 10 {
            put("aired", &words::date(a.start, zone));
        }
    }
    put("plot", &a.about);
    a.kinds.iter().for_each(|k| put("genre", k));
    if let Some(n) = a.age {
        put("mpaa", &n.to_string());
    }
    put("studio", &a.name);
    put("dateadded", &words::local(a.start, zone).strftime("%Y-%m-%d %H:%M:%S").to_string());
    put("source", &format!("Recorded from {} on {at}", a.name));
    o + &format!("</{root}>\n")
}

/// Written beside and given its name, so there is always a whole one or none.
pub fn write_whole(p: &Path, b: &[u8]) -> io::Result<()> {
    let new = p.with_extension("part");
    let mut f = File::create(&new)?;
    f.write_all(b)?;
    f.sync_all()?;
    fs::rename(&new, p)
}

pub fn picture_end(b: &[u8]) -> Option<&'static str> {
    match b {
        [0xff, 0xd8, 0xff, ..] => Some("jpg"),
        [0x89, b'P', b'N', b'G', ..] => Some("png"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("webp"),
        _ => None,
    }
}

/// The files that belong to a recording, itself first.
pub fn all(file: &Path) -> Vec<PathBuf> {
    let stem = file.with_extension("");
    let beside = |e: &str| PathBuf::from(format!("{}{e}", stem.display()));
    std::iter::once(file.to_path_buf()).chain([".nfo", "-thumb.jpg", "-thumb.png", "-thumb.webp"].map(beside)).collect()
}
/// Deletes them, and the folders that are empty then, up to `folder`. False when the recording itself stays.
pub fn delete(file: &Path, folder: &Path) -> bool {
    for p in all(file) {
        if let Err(e) = fs::remove_file(&p)
            && p == file
            && e.kind() != io::ErrorKind::NotFound
        {
            return false;
        }
    }
    let mut d = file.parent();
    while let Some(p) = d.filter(|p| p.starts_with(folder) && *p != folder && p.file_name().is_some_and(|n| n != HIDDEN)) {
        if fs::remove_dir(p).is_err() {
            break;
        }
        d = p.parent();
    }
    true
}

fn streams(i: &Inside) -> Vec<(What, String)> {
    let mut l = vec![];
    for w in [What::Video, What::Audio, What::Subtitle] {
        l.extend(i.of(w).map(|s| (w, s.codec.clone())));
    }
    l
}

/// The same pictures and sound in an .mkv. Only when all of it is there afterwards; otherwise the recording stays as it came, and why is said.
pub fn pack(t: &Tools, from: &Path, name: &str, cancel: &dyn Fn() -> bool) -> Result<PathBuf, String> {
    let is = probe(t, from)?;
    // A stream that began and never sent anything has no size.
    let empty = |s: &lectusplay_convert::Stream| s.what == What::Video && s.wide == 0 || s.what == What::Audio && s.rate == 0;
    let wanted: Vec<_> = is.streams.iter().filter(|s| matches!(s.what, What::Video | What::Audio | What::Subtitle) && !empty(s)).collect();
    if !wanted.iter().any(|s| s.what != What::Subtitle) {
        return Err("There is no picture and no sound in it.".into());
    }
    // An .mkv has no place for teletext, and nothing is to be lost.
    if let Some(s) = wanted.iter().find(|s| s.what == What::Subtitle && s.codec != "dvb_subtitle") {
        return Err(format!("It has {} in it, which stays only in a .ts.", if s.codec.is_empty() { "teletext" } else { &s.codec }));
    }
    let to = from.with_extension("mkv");
    let mut c = ffmpeg::gentle(&t.ffmpeg);
    c.args(["-hide_banner", "-nostdin", "-loglevel", "error", "-y", "-fflags", "+genpts+discardcorrupt"]).args(INPUT).arg("-i").arg(ffmpeg::file(from));
    for s in &wanted {
        c.args(["-map", &format!("0:{}", s.index)]);
    }
    c.args(["-c", "copy", "-map_metadata", "-1", "-map_chapters", "-1", "-max_muxing_queue_size", "9999", "-metadata", &format!("title={}", name.replace('\0', "")), "-f", "matroska"])
        .arg(ffmpeg::file(&to));
    let r = ffmpeg::run(&mut c, Duration::from_secs(3 * 3600), 1 << 20, cancel).and_then(|_| {
        let new = probe(t, &to)?;
        let (a, b) = (is.ms as i64, new.ms as i64);
        if (a - b).abs() > 2000.max(a / 100) {
            return Err(format!("It was {} s long, and {} s when it was packed.", a / 1000, b / 1000));
        }
        let left: Vec<_> = streams(&Inside { streams: wanted.iter().map(|s| (*s).clone()).collect(), ..Inside::default() });
        if streams(&new) != left {
            return Err("Something was missing when it was packed.".into());
        }
        File::open(&to).and_then(|f| f.sync_all()).map_err(|_| "The file could not be written.".to_string())
    });
    match r {
        Ok(()) => Ok(to),
        Err(e) => {
            let _ = fs::remove_file(&to);
            Err(e)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(title: &str, sub: &str, at: Option<(i32, i32)>) -> Airing {
        Airing {
            title: title.into(),
            sub: sub.into(),
            season: at.map(|x| x.0),
            number: at.map(|x| x.1),
            start: crate::guide::day("2026-12-31").unwrap() + 20 * 3_600_000 + 2_400_000,
            ..Airing::default()
        }
    }

    #[test]
    fn names() {
        let z = words::zone("Europe/Paris");
        let p = |a: &Airing, k| place(a, k, &z).to_string_lossy().into_owned();
        assert_eq!(p(&of("Rivers of Ice", "Fog", Some((1, 2))), Kind::Series), "Shows/Rivers of Ice/Season 01/Rivers of Ice - S01E02 - Fog");
        assert_eq!(p(&of("Harbour News", "", None), Kind::Series), "Shows/Harbour News/Season 2026/Harbour News - 2026-12-31 - 21.40");
        assert_eq!(p(&of("Harbour News", "The year", None), Kind::Once), "Shows/Harbour News/Season 2026/Harbour News - 2026-12-31 - The year");
        let film = Airing { film: true, date: "1935".into(), ..of("The 39 Steps", "", None) };
        assert_eq!(p(&film, Kind::Once), "Movies/The 39 Steps (1935)/The 39 Steps (1935)");
        // Whatever a guide says stays inside.
        for bad in ["../../etc/passwd", "/etc/passwd", "..", ".", "", "C:\\x\\y", "a/../../b", "\0", "...", "~/x", "a\u{202e}b", "@x", "x\n<y>?*|\":"] {
            let a = of(bad, bad, None);
            let p = place(&a, Kind::Series, &z);
            assert_eq!(p.components().count(), 4, "{bad:?} {p:?}");
            assert!(
                p.components().all(|c| matches!(c, std::path::Component::Normal(n) if !n.to_string_lossy().starts_with(['.', '@']) && !n.to_string_lossy().contains(['\\', ':', '\u{202e}', '\n']))),
                "{bad:?} {p:?}"
            );
        }
        assert_eq!((safe("CON", 99), safe("com1.txt", 99), safe("Console", 99)), ("CON_".into(), "com1.txt_".into(), "Console".into()));
        assert_eq!(safe("Alien: The Tide?", 99), "Alien - The Tide");
        assert!(safe(&"é".repeat(300), 100).len() <= 100);
    }

    #[test]
    fn what_stands_beside() {
        let z = words::zone("Europe/Paris");
        let r = Recording {
            airing: Airing { about: "A <lamp> & \u{1}\"more\"".into(), name: "Atlas Docs".into(), kinds: vec!["News".into()], ..of("Rivers", "Fog", Some((1, 2))) },
            ..Recording::default()
        };
        let n = nfo(&r, Kind::Series, &z);
        for x in [
            "<episodedetails>",
            "<title>Fog</title>",
            "<showtitle>Rivers</showtitle>",
            "<season>1</season>",
            "<aired>2026-12-31</aired>",
            "<plot>A &lt;lamp&gt; &amp; &quot;more&quot;</plot>",
            "<studio>Atlas Docs</studio>",
            "on Thursday 31 December, 21:40",
        ] {
            assert!(n.contains(x), "{x} in {n}");
        }
        assert_eq!(n.matches("<aired>").count(), 1);
    }
}
