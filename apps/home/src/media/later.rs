//! Pictures for the timeline and for chapters, and intros and credits, which are made while nobody watches. The work is in `convert::Later`; here it gets the films, and apps get what it made.

use super::play::which;
use super::{Call, Home, No, Reply};
use lectusplay_library::convert::{Film, Later, Loads, Told};
use lectusplay_library::know::Sort;
use lectusplay_library::{File, Item, Mark, Shelf, Shown};
use serde_json::{Map, Value, json};
use std::path::Path;
use std::sync::Arc;

/// `dir` is `library/` in the data folder.
pub fn open(home: &Arc<Home>, dir: &Path) {
    let Some(v) = home.library.get().and_then(|s| s.convert().ok()) else { return };
    let (a, b) = (Arc::downgrade(home), Arc::downgrade(home));
    let busy = move || {
        let Some(h) = a.upgrade() else { return true };
        h.library.get().is_some_and(|s| s.playing.goes_on() || s.library().is_some_and(|l| l.state().on))
    };
    let told = move |t: Told| {
        let (Told::Marks(file, l), Some(library)) = (t, b.upgrade().and_then(|h| h.library.get()?.library())) else { return };
        let mut l: Vec<Mark> = l.into_iter().map(|m| Mark { what: m.kind, from: m.from, to: m.to, by: "found".into() }).collect();
        // The adverts of a recording were found by the recorder.
        let shelf = library.shelf();
        l.extend(shelf.find(&file).iter().flat_map(|i| &i.files).filter(|f| f.id == file).flat_map(|f| &f.marks).filter(|m| m.by == "found" && m.what == "advert").cloned());
        // The film may be gone in the meantime.
        let _ = library.set_marks(&file, l);
    };
    let _ = v.later.set(Later::open(v.all.clone(), dir.join("later"), Box::new(busy), Box::new(told)));
    // Nobody has to be told: a device asks for its list while it waits for one.
    let _ = v.loads.set(Loads::open(v.all.clone(), dir.join("loads"), Box::new(|_, _| {})));
    want(home);
}

/// There is a new shelf.
pub fn want(home: &Arc<Home>) {
    let (Some(l), Some(v)) = (home.library.get().and_then(|s| s.library()), home.library.get().and_then(|s| s.convert().ok())) else { return };
    let Some(later) = v.later.get().cloned() else { return };
    let h = Arc::downgrade(home);
    v.often.soon("wanted", move || h.strong_count() > 0, move || later.want(films(&l.shelf())));
}

/// A file as the converter wants it, when it is known what is in it.
pub fn film(s: &Shelf, i: &Item, f: &File) -> Option<Film> {
    let path = s.path(i, f).filter(|_| f.inside.ms > 0)?;
    Some(Film {
        key: f.id.clone(),
        path,
        inside: f.inside.clone(),
        size: f.size,
        changed: f.changed,
        added: f.added,
        marked: f.marks.iter().any(|m| m.by == "found" && m.what != "advert"),
        song: false,
    })
}

/// The seasons with their episodes in order, and everything else alone; the newest first.
pub fn films(s: &Shelf) -> Vec<Vec<Film>> {
    let one = |i: &Item, f: &File| film(s, i, f).filter(|_| f.inside.picture().is_some());
    let mut all: Vec<Vec<Film>> = vec![];
    for i in &s.items {
        match i.sort {
            Sort::Movie | Sort::Video => all.extend(i.files.iter().filter_map(|f| one(i, f)).map(|f| vec![f])),
            Sort::Season => {
                let mut l: Vec<&Item> = s.within(&i.id).filter(|e| e.sort == Sort::Episode).map(|e| &**e).collect();
                l.sort_by_key(|e| e.facts.number);
                all.push(l.iter().filter_map(|e| one(e, e.files.first()?)).collect());
                // Another version of an episode is no other episode.
                all.extend(l.iter().flat_map(|e| e.files.iter().skip(1).filter_map(|f| one(e, f))).map(|f| vec![f]));
            }
            // Those that do not say themselves how loud they are.
            Sort::Song if i.more.as_ref().is_none_or(|m| m.gain.is_none()) => all.extend(i.files.first().and_then(|f| film(s, i, f)).map(|f| vec![Film { song: true, ..f }])),
            _ => {}
        }
    }
    all.retain(|l| !l.is_empty());
    all.sort_by_cached_key(|l| std::cmp::Reverse(l.iter().map(|f| f.added).max()));
    all
}

/// How loud a song is, from what it says or as it was measured.
pub fn gain(home: &Home, i: &Item) -> Option<f32> {
    i.more.as_ref().and_then(|m| m.gain).or_else(|| of(home)?.loud(&i.files.first()?.id))
}

fn of(home: &Home) -> Option<&Arc<Later>> {
    home.library.get()?.convert().ok()?.later.get()
}

/// `Trickplay` of an item: `{<file>: {"320": {...}}}`, or nothing when there is none yet.
pub fn told(home: &Home, i: &Item) -> Option<Value> {
    let later = of(home)?;
    // Of a film in several files only the first one has them.
    let one = |f: &File| {
        let t = later.tiles(&f.id)?;
        // What the first sheet needs in a second, as apps want to know it.
        let first = later.sheet(&f.id, 0).and_then(|p| std::fs::metadata(p).ok()).map_or(0, |m| m.len());
        let long = (t.every_ms * t.count.min(t.columns * t.rows) as u64).max(1);
        let about = json!({"Width": t.wide, "Height": t.high, "TileWidth": t.columns, "TileHeight": t.rows, "ThumbnailCount": t.count, "Interval": t.every_ms, "Bandwidth": first * 8000 / long});
        Some((f.id.clone(), json!({t.wide.to_string(): about})))
    };
    let m: Map<String, Value> = i.files.iter().filter(|f| !super::parts::several(f)).filter_map(one).collect();
    (!m.is_empty()).then_some(Value::Object(m))
}

/// `/Videos/<id>/Trickplay/320/tiles.m3u8`: the sheets as a list, each with how long it is.
pub(super) fn list(c: &Call, id: &str, wide: &str) -> Result<Reply, No> {
    let i = c.find(id)?;
    let f = &which(&i, id, c.q.get("mediasourceid"))?;
    let none = || No::from((404, "picture"));
    let later = of(c.home).ok_or_else(none)?;
    let Some(t) = later.tiles(&f.id) else {
        later.soon(&f.id);
        return Err(none());
    };
    if t.wide.to_string() != wide {
        return Err(none());
    }
    let (each, on) = (t.every_ms as f64 / 1000., t.columns * t.rows);
    let long = each * on as f64;
    let mut o = format!("#EXTM3U\n#EXT-X-TARGETDURATION:{}\n#EXT-X-VERSION:7\n#EXT-X-MEDIA-SEQUENCE:1\n#EXT-X-PLAYLIST-TYPE:VOD\n#EXT-X-IMAGES-ONLY\n\n", long.ceil());
    let after = format!("{}&MediaSourceId={}", super::convert::after(c), f.id);
    for n in 0..t.sheets {
        let long = each * on.min(t.count.saturating_sub(n * on)) as f64;
        o += &format!("#EXTINF:{long},\n#EXT-X-TILES:RESOLUTION={}x{},LAYOUT={}x{},DURATION={each}\n{n}.jpg{after}\n", t.wide, t.high, t.columns, t.rows);
    }
    Ok(Reply::Text { sort: super::convert::LIST, text: o + "#EXT-X-ENDLIST\n" })
}

/// `/Videos/<id>/Trickplay/320/<n>.jpg`
pub(super) fn sheet(c: &Call, id: &str, wide: &str, name: &str) -> Result<Reply, No> {
    let i = c.find(id)?;
    let f = &which(&i, id, c.q.get("mediasourceid"))?;
    let none = || No::from((404, "picture"));
    let (later, n) = (of(c.home).ok_or_else(none)?, name.strip_suffix(".jpg").and_then(|n| n.parse::<u32>().ok()).ok_or_else(none)?);
    let Some(t) = later.tiles(&f.id) else {
        later.soon(&f.id);
        return Err(none());
    };
    let path = later.sheet(&f.id, n).filter(|_| t.wide.to_string() == wide).ok_or_else(none)?;
    Ok(Reply::File { path, sort: "image/jpeg".into(), more: "Cache-Control: private, max-age=86400\r\n".into(), tag: None })
}

/// The tag of the picture of a chapter, when there is one.
pub fn tag(home: &Home, f: &File, n: usize) -> Option<String> {
    of(home)?.chapter(&f.id, n as u32)?;
    Some(home.watch.mark(&["chapter", &f.id, &n.to_string(), &f.changed.to_string()]))
}

/// `/Items/<id>/Images/Chapter/<n>`. `whole` is the item with all its files; `mine` is asked for it as the person sees it, when the tag is not one of ours.
pub fn chapter(home: &Home, whole: &Item, n: usize, given: &str, mine: impl FnOnce() -> Result<Item, No>) -> Result<Shown, No> {
    let none = || No::from((404, "picture"));
    let known = |f: &&File| !given.is_empty() && tag(home, f, n).is_some_and(|t| t == given);
    let f = match whole.files.iter().find(known) {
        Some(f) => f.clone(),
        None => mine()?.files.first().ok_or_else(none)?.clone(),
    };
    let path = of(home).and_then(|l| l.chapter(&f.id, n as u32)).ok_or_else(none)?;
    Ok(Shown { path, kind: "image/jpeg", tag: tag(home, &f, n).unwrap_or_default() })
}
