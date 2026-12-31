//! What photos, books and audiobooks say beside what every item says.

use super::ask::{Made, TICKS};
use super::item::tag_of;
use super::shelf::Index;
use super::{Call, Home};
use lectusplay_library::convert::Inside;
use lectusplay_library::know::{Look, Sort};
use lectusplay_library::{File, Item};
use serde_json::{Value, json};

/// As EXIF counts them.
const TURNS: [&str; 8] = ["TopLeft", "TopRight", "BottomRight", "BottomLeft", "LeftTop", "RightTop", "RightBottom", "LeftBottom"];

pub fn tell(home: &Home, x: &Index, o: &mut Made, i: &Item) {
    match i.sort {
        Sort::Photo => photo(home, x, o, i),
        Sort::Book | Sort::AudioBook => {
            o.some("SeriesName", i.facts.collection.as_ref().map(|c| c.0.as_str())).some("IndexNumber", i.facts.number);
            let parts = i.more.as_ref().map_or(&[][..], |m| &m.parts);
            if parts.len() > 1 {
                o.put("LectusParts", parts.iter().map(|p| json!({"Id": p.id, "Name": p.name, "RunTimeTicks": p.ms.min(1 << 40) as i64 * (TICKS / 1000)})).collect::<Vec<_>>());
            }
        }
        _ => {}
    }
}
fn photo(home: &Home, x: &Index, o: &mut Made, i: &Item) {
    if let Some(a) = x.shelf.find(&i.parent).filter(|a| a.sort == Sort::PhotoAlbum) {
        o.put("Album", a.name()).put("AlbumId", a.id.as_str()).some("AlbumPrimaryImageTag", tag_of(home, a, Look::Poster, 0));
    }
    let Some(p) = i.more.as_ref().and_then(|m| m.photo.as_ref()) else { return };
    let number = |n: Option<f32>| n.filter(|n| n.is_finite() && *n > 0.).map(|n| (n as f64 * 1e6).round() / 1e6);
    if p.wide > 0 && p.high > 0 {
        o.put("Width", p.wide).put("Height", p.high);
    }
    // The clock of the camera, which knows no zone.
    o.word("LectusTaken", &p.taken);
    o.word("CameraMake", &p.maker).word("CameraModel", &p.model).some("ExposureTime", number(p.exposure)).some("Aperture", number(p.aperture));
    o.some("FocalLength", number(p.focal)).some("IsoSpeedRating", p.iso.filter(|i| *i <= i32::MAX as u32));
    o.some("ImageOrientation", (p.turn as usize).checked_sub(1).and_then(|n| TURNS.get(n)).copied());
}

/// Where it was taken, for somebody who may see it: only when one photo is asked for by itself.
pub fn place(c: &Call, i: &Item, j: &mut Value) {
    let there = i.sort == Sort::Photo && i.more.as_ref().and_then(|m| m.photo.as_ref()).is_some_and(|p| p.place);
    if there && let Some((north, east)) = c.stock.library().and_then(|l| l.photo_place(&i.id)) {
        j["Latitude"] = north.into();
        j["Longitude"] = east.into();
    }
}

/// An audiobook in several files with each of them as a file of its own, in their order. Nothing for all others.
pub fn spread(i: &Item) -> Option<Item> {
    let parts = &i.more.as_ref().filter(|m| i.sort == Sort::AudioBook && m.parts.len() > 1)?.parts;
    let f = i.files.first().filter(|f| f.parts.len() + 1 == parts.len())?;
    let ways = std::iter::once(&f.way).chain(&f.parts);
    let one = |(n, (p, way)): (usize, (&lectusplay_library::Part, &String))| File {
        id: p.id.clone(),
        way: way.clone(),
        size: if n == 0 { f.size } else { 0 },
        inside: Inside { ms: p.ms, chapters: vec![], ..f.inside.clone() },
        parts: vec![],
        ..f.clone()
    };
    let files = parts.iter().zip(ways).enumerate().map(one).collect();
    Some(Item { files, ..i.clone() })
}
