//! The films in a folder, with the subtitle files beside them.

use crate::keep::hash;
use crate::records::{Json, map, number, text};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, UNIX_EPOCH};

const KINDS: [(&str, &str); 11] = [
    ("mkv", "video/x-matroska"),
    ("mp4", "video/mp4"),
    ("m4v", "video/mp4"),
    ("mov", "video/quicktime"),
    ("webm", "video/webm"),
    ("avi", "video/x-msvideo"),
    ("ts", "video/mp2t"),
    ("m2ts", "video/mp2t"),
    ("mpg", "video/mpeg"),
    ("mpeg", "video/mpeg"),
    ("wmv", "video/x-ms-wmv"),
];
const SUBS: [(&str, &str); 4] = [("srt", "application/x-subrip"), ("vtt", "text/vtt"), ("ass", "text/x-ssa"), ("ssa", "text/x-ssa")];
const MOST: usize = 50_000;

pub struct Film {
    pub id: String,
    name: String,
    folder: String,
    ext: String,
    size: u64,
    added: i64,
    pub path: PathBuf,
    /// The rest of the name ("en"), the kind, and where it is.
    pub subs: Vec<(String, String, PathBuf)>,
}

pub struct Films {
    dir: PathBuf,
    last: Mutex<Option<(Instant, Arc<Vec<Film>>)>>,
}

fn ending(p: &Path) -> String {
    p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}
pub fn sort_of(ext: &str) -> &'static str {
    KINDS.iter().chain(&SUBS).find(|k| k.0 == ext).map_or("application/octet-stream", |k| k.1)
}

impl Films {
    pub fn new(dir: PathBuf) -> Films {
        Films { dir, last: Mutex::new(None) }
    }

    /// Looked through again when that was more than a minute ago.
    pub fn all(&self) -> Arc<Vec<Film>> {
        let mut last = self.last.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((when, l)) = &*last
            && when.elapsed() < Duration::from_secs(60)
        {
            return l.clone();
        }
        let mut l = vec![];
        self.look(&self.dir, 0, &mut HashSet::new(), &mut l);
        l.sort_by(|a, b| (&a.folder, &a.name).cmp(&(&b.folder, &b.name)));
        let l = Arc::new(l);
        *last = Some((Instant::now(), l.clone()));
        l
    }

    fn look(&self, dir: &Path, deep: u8, been: &mut HashSet<PathBuf>, to: &mut Vec<Film>) {
        // A link can lead back to where it came from.
        if deep > 8 || !fs::canonicalize(dir).is_ok_and(|d| been.insert(d)) {
            return;
        }
        let Ok(l) = fs::read_dir(dir) else { return };
        let mut files = vec![];
        for p in l.flatten().map(|e| e.path()) {
            if p.file_name().is_none_or(|n| n.to_string_lossy().starts_with('.')) {
                continue;
            }
            match fs::metadata(&p) {
                Ok(m) if m.is_dir() => self.look(&p, deep + 1, been, to),
                Ok(m) if m.is_file() => files.push((p, m)),
                _ => {}
            }
        }
        files.sort_by(|a, b| a.0.cmp(&b.0));
        for (p, m) in &files {
            let ext = ending(p);
            if to.len() >= MOST || !KINDS.iter().any(|k| k.0 == ext) {
                continue;
            }
            let name = p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            let from = p.strip_prefix(&self.dir).unwrap_or(p);
            let subs = files.iter().filter_map(|(s, _)| {
                let e = ending(s);
                let stem = s.file_stem()?.to_string_lossy().into_owned();
                let rest = stem.strip_prefix(&name)?;
                // "Film 2.srt" is not one of "Film.mkv".
                (SUBS.iter().any(|k| k.0 == e) && (rest.is_empty() || rest.starts_with(['.', '_', '-']))).then(|| (rest.trim_matches(['.', '_', '-']).to_string(), e, s.clone()))
            });
            to.push(Film {
                id: hash(&from.to_string_lossy())[..16].into(),
                folder: from.parent().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default(),
                size: m.len(),
                added: m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as i64),
                path: p.clone(),
                subs: subs.collect(),
                name,
                ext,
            });
        }
    }
}

pub fn json<'a>(l: impl Iterator<Item = &'a Film>) -> String {
    let films = l.map(|f| {
        let subs = f.subs.iter().enumerate().map(|(n, s)| map([("n", number(n)), ("name", text(&s.0)), ("ext", text(&s.1))])).collect();
        map([("id", text(&f.id)), ("name", text(&f.name)), ("folder", text(&f.folder)), ("ext", text(&f.ext)), ("size", number(f.size)), ("added", number(f.added)), ("subs", Json::List(subs))])
    });
    map([("films", Json::List(films.collect()))]).text()
}
