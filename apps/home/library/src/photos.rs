//! Photos: what the camera wrote, and albums out of folders. Where one was taken is only said to exist: the place itself stays in the file.

use crate::build::{At, Builder};
use crate::convert::Inside;
use crate::shape::{One, Says};
use crate::tags::careful;
use crate::tree::{Tree, below, is_video, join, split};
use crate::zip::part;
use crate::{Item, More, Shot, beside, names};
use exif::{Exif, In, Reader, Tag, Value};
use lectusplay_core::folder::split_name;
use lectusplay_know::{Facts, Look, Picture, Sort};
use std::collections::{BTreeMap, HashSet};
use std::fs::File;
use std::io::BufReader;
use std::path::Path;

pub const PHOTOS: [&str; 12] = ["jpg", "jpeg", "png", "webp", "gif", "heic", "heif", "hif", "avif", "tif", "tiff", "bmp"];
/// The film of a second or two that phones put beside a photo.
const MOVING: u64 = 15 << 20;

pub fn is_photo(name: &str) -> bool {
    PHOTOS.contains(&split_name(name).1.as_str())
}

pub fn shape(tree: &Tree, unit: &str) -> Vec<One> {
    let mut to = vec![];
    let dirs: Vec<&str> = if unit.is_empty() { vec![""] } else { below(tree, unit).map(|x| x.0.as_str()).collect() };
    for dir in dirs {
        let Some(d) = tree.get(dir) else { continue };
        let still: HashSet<&str> = d.files.iter().filter(|e| is_photo(&e.name)).map(|e| split_name(&e.name).0).collect();
        for e in &d.files {
            let (stem, end) = split_name(&e.name);
            let title = stem.replace('_', " ").split_whitespace().collect::<Vec<_>>().join(" ");
            let day = names::camera_day(stem);
            let what = if is_photo(&e.name) {
                Says::Photo { title, day }
            } else if is_video(&e.name) && !(end == "mov" && e.size < MOVING && still.contains(stem)) {
                Says::Video { title, date: day }
            } else {
                continue;
            };
            to.push(One { way: join(dir, &e.name), parts: vec![], edition: String::new(), label: String::new(), what });
        }
    }
    to
}

fn exif_of(path: &Path) -> Option<Exif> {
    // One bad field does not spoil the others.
    let good = |r: Result<Exif, exif::Error>| r.or_else(|e| e.distill_partial_result(|_| ()));
    let read = || {
        let mut r = Reader::new();
        r.continue_on_error(true);
        r
    };
    let all = careful(path, |p| Ok(good(read().read_from_container(&mut BufReader::new(File::open(p)?)))?));
    let heic = || matches!(split_name(&path.to_string_lossy()).1.as_str(), "heic" | "heif" | "hif");
    // Some phones put so much into it that the reader refuses, so it is looked for.
    all.or_else(|| {
        let b = heic().then(|| part(&mut File::open(path).ok()?, 0, 8 << 20)).flatten()?;
        let at = b.windows(10).position(|w| w.starts_with(b"Exif\0\0") && [b"II*\0", b"MM\0*"].contains(&&w[6..].try_into().unwrap_or_default()))? + 6;
        careful(path, |_| Ok(good(read().read_raw(b[at..b.len().min(at + (1 << 20))].to_vec()))?))
    })
}
/// How it has to be turned: 1 for not at all, up to 8, as EXIF counts.
fn turned(e: &Exif) -> u8 {
    e.get_field(Tag::Orientation, In::PRIMARY).and_then(|f| f.value.get_uint(0)).filter(|n| (1..9).contains(n)).unwrap_or(1) as u8
}

/// What is in a photo. None for a file that is none.
pub fn read(path: &Path) -> Option<(Inside, Shot)> {
    let kind = match split_name(&path.to_string_lossy()).1.as_str() {
        "jpg" => "jpeg".into(),
        "tif" => "tiff".into(),
        "heif" | "hif" => "heic".into(),
        x => x.to_string(),
    };
    let size = careful(path, |p| Ok(imagesize::size(p)?))?;
    let mut s = Shot { wide: size.width as u32, high: size.height as u32, turn: 1, ..Shot::default() };
    if let Some(e) = exif_of(path) {
        let text = |t: Tag| match e.get_field(t, In::PRIMARY).map(|f| &f.value) {
            Some(Value::Ascii(l)) => l.first().map(|b| String::from_utf8_lossy(b).trim_matches(['\0', ' ']).chars().take(100).collect::<String>()).unwrap_or_default(),
            _ => String::new(),
        };
        let number = |t: Tag| match e.get_field(t, In::PRIMARY).map(|f| &f.value) {
            Some(Value::Rational(l)) => l.first().map(|r| r.to_f32()).filter(|n| n.is_finite() && *n > 0.0),
            _ => None,
        };
        // Those say it in a way of their own, and the size is already the right one.
        s.turn = if ["heic", "avif"].contains(&kind.as_str()) { 1 } else { turned(&e) };
        if s.turn > 4 {
            (s.wide, s.high) = (s.high, s.wide);
        }
        s.taken = moment(&text(Tag::DateTimeOriginal)).or_else(|| moment(&text(Tag::DateTimeDigitized))).or_else(|| moment(&text(Tag::DateTime))).unwrap_or_default();
        (s.maker, s.model, s.lens) = (text(Tag::Make), text(Tag::Model), text(Tag::LensModel));
        (s.exposure, s.aperture, s.focal) = (number(Tag::ExposureTime), number(Tag::FNumber), number(Tag::FocalLength));
        s.iso = e.get_field(Tag::PhotographicSensitivity, In::PRIMARY).and_then(|f| f.value.get_uint(0)).filter(|n| *n > 0);
        s.place = place_of(&e).is_some();
    }
    Some((Inside { container: kind, ..Inside::default() }, s))
}

/// "2021:05:01 14:03:00" as "2021-05-01T14:03:00": the clock of the camera, which has no zone.
fn moment(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let good = b.len() >= 19 && s.is_ascii() && (0..19).all(|i| if [4, 7, 10, 13, 16].contains(&i) { !b[i].is_ascii_digit() } else { b[i].is_ascii_digit() });
    let n = |r: std::ops::Range<usize>| s.get(r)?.parse::<u32>().ok();
    (good && n(0..4)? > 1800 && (1..13).contains(&n(5..7)?) && (1..32).contains(&n(8..10)?) && n(11..13)? < 24 && n(14..16)? < 60)
        .then(|| format!("{}-{}-{}T{}:{}:{}", &s[..4], &s[5..7], &s[8..10], &s[11..13], &s[14..16], &s[17..19]))
}

/// North and east in degrees.
fn place_of(e: &Exif) -> Option<(f64, f64)> {
    let one = |t: Tag, r: Tag, minus: u8, most: f64| {
        let Value::Rational(l) = &e.get_field(t, In::PRIMARY)?.value else { return None };
        let [d, m, s] = l.get(..3)? else { return None };
        let v = d.to_f64() + m.to_f64() / 60.0 + s.to_f64() / 3600.0;
        let back = matches!(e.get_field(r, In::PRIMARY).map(|f| &f.value), Some(Value::Ascii(l)) if l.first().and_then(|b| b.first()) == Some(&minus));
        Some(if back { -v } else { v }).filter(|v| v.is_finite() && v.abs() <= most)
    };
    let p = (one(Tag::GPSLatitude, Tag::GPSLatitudeRef, b'S', 90.0)?, one(Tag::GPSLongitude, Tag::GPSLongitudeRef, b'W', 180.0)?);
    // Zero and zero is what a camera writes that does not know.
    (p != (0.0, 0.0)).then_some(p)
}
pub fn place(path: &Path) -> Option<(f64, f64)> {
    place_of(&exif_of(path)?)
}

impl<'a> Builder<'a> {
    /// Photos, and the videos between them. Each folder that has some is an album.
    pub(crate) fn photos(&mut self, l: Vec<At<'a>>) {
        if l.is_empty() {
            return;
        }
        let ids = {
            let files: Vec<Vec<(&str, i64)>> = l.iter().map(|a| vec![(a.id.as_str(), a.entry.added)]).collect();
            self.names(&files)
        };
        let shots: Vec<Option<Box<Shot>>> = ids.iter().map(|i| self.was(i).and_then(|k| k.item.more.as_ref()?.photo.clone())).collect();
        // The files right in each folder, the first that was taken first.
        let taken = |n: usize| shots[n].as_ref().map_or("~", |s| if s.taken.is_empty() { "~" } else { &s.taken });
        let mut order: Vec<usize> = (0..l.len()).collect();
        order.sort_by(|a, b| (taken(*a), &l[*a].one.way).cmp(&(taken(*b), &l[*b].one.way)));
        let mut albums: BTreeMap<(usize, &str), Album> = BTreeMap::new();
        let picture = |a: &At| beside::at(Path::new(&self.folders[a.folder].path), &a.one.way);
        let day = |n: usize| shots[n].as_ref().and_then(|s| s.taken.get(..10)).map(String::from);
        for own in [true, false] {
            for &n in &order {
                let a = &l[n];
                let mut dir = if own { a.dir() } else { split(a.dir()).0 };
                while !dir.is_empty() {
                    let x = albums.entry((a.folder, dir)).or_insert_with(|| Album { added: a.entry.added, ..Album::default() });
                    x.added = x.added.min(a.entry.added);
                    if own {
                        x.files.push(&ids[n]);
                    }
                    // The first photo is its picture; one further down only when there is none.
                    if x.cover.is_none() && matches!(a.one.what, Says::Photo { .. }) {
                        (x.cover, x.day) = (Some(Picture { look: Look::Poster, at: picture(a), ..Picture::default() }), day(n));
                    }
                    dir = if own { "" } else { split(dir).0 };
                }
            }
        }
        let numbers = {
            let wants: Vec<(Vec<String>, Vec<&str>)> = albums.iter().map(|((f, d), x)| (vec![format!("photos\n{}\n{d}", self.folders[*f].id)], x.files.clone())).collect();
            self.numbers(&wants)
        };
        let albums: BTreeMap<(usize, &str), (String, Album)> = albums.into_iter().zip(numbers).map(|((k, x), id)| (k, (id, x))).collect();
        let number = |f: usize, dir: &str| albums.get(&(f, dir)).map(|x| x.0.clone()).unwrap_or_default();
        for ((f, dir), (id, x)) in &albums {
            let (above, name) = split(dir);
            let facts = Facts { name: Some(name.into()), year: year(&x.day), date: x.day.clone(), ..Facts::default() };
            let item = Item { id: id.clone(), sort: Sort::PhotoAlbum, folder: self.folders[*f].id.clone(), parent: number(*f, above), added: x.added, ..Item::default() };
            self.keep(item, facts, x.cover.iter().cloned().collect(), None);
        }
        for (n, a) in l.iter().enumerate() {
            let (id, parent) = (ids[n].clone(), number(a.folder, a.dir()));
            match &a.one.what {
                Says::Photo { title, day: named } => {
                    let day = day(n).or_else(|| named.clone());
                    let facts = Facts { name: Some(title.clone()), year: year(&day), date: day, ..Facts::default() };
                    let s = shots[n].as_ref();
                    let own = Picture { look: Look::Poster, at: picture(a), wide: s.map_or(0, |s| s.wide), high: s.map_or(0, |s| s.high), ..Picture::default() };
                    let mut file = self.file(a, a.folder);
                    file.beside.clear();
                    let more = s.map(|s| Box::new(More { photo: Some(s.clone()), ..More::default() }));
                    self.keep(
                        Item { id, sort: Sort::Photo, folder: self.folders[a.folder].id.clone(), parent, added: a.entry.added, files: vec![file], more, ..Item::default() },
                        facts,
                        vec![own],
                        None,
                    );
                }
                Says::Video { title, date } => {
                    // Phones write when it was made into the file, too.
                    let made = self.was(&id).and_then(|k| k.item.files.first()).and_then(|f| f.inside.tags.iter().find(|t| t.0 == "creation_time")).and_then(|t| crate::nfo::day(&t.1));
                    let day = made.or_else(|| date.clone());
                    let facts = Facts { name: Some(title.clone()), year: year(&day), date: day, ..Facts::default() };
                    self.put(Sort::Video, id, &parent, facts, std::slice::from_ref(a), None, String::new());
                }
                _ => {}
            }
        }
    }
}

#[derive(Default)]
struct Album<'x> {
    files: Vec<&'x str>,
    cover: Option<Picture>,
    day: Option<String>,
    added: i64,
}
fn year(day: &Option<String>) -> Option<i32> {
    day.as_ref()?.get(..4)?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moments() {
        assert_eq!(moment("2021:05:01 14:03:00").as_deref(), Some("2021-05-01T14:03:00"));
        for odd in ["", "0000:00:00 00:00:00", "2021:13:01 14:03:00", "    :  :     :  :  ", "2021:05:01", "é021:05:01 14:03:00"] {
            assert_eq!(moment(odd), None, "{odd}");
        }
    }
}
