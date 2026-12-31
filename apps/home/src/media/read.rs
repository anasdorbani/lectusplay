//! Books to read and files to take along (docs/library.md, "Reading"). An app gets text as JSON with its token; pictures, pages and files have an address of their own, as whoever fetches them sends no headers.

use super::who::{May, known};
use super::{Call, Home, No, Q, Reply, Stock, ask, find, places};
use crate::keep::now;
use crate::records::{Json, map, number, text};
use lectusplay_library::know::Sort;
use lectusplay_library::reading::{self, Shut};
use lectusplay_library::{File, Item, fit, leaf, leaves};
use serde_json::{Value, json};
use std::path::PathBuf;

/// An address is good until the end of the next day: the same all day, so that a page is fetched once.
const DAY: i64 = 86_400_000;
const WIDTHS: [u32; 7] = [400, 800, 1200, 1600, 2000, 2600, 3200];
/// Read to here, and it is read.
const DONE: i64 = 995;

/// What opens the pages and the file of one item for one person on one device. Whether they still may is looked at each time.
fn pass(home: &Home, device: &str, who: &str, id: &str, until: i64) -> String {
    let who = if who.is_empty() { "-" } else { who };
    format!("{until}.{device}.{who}.{}", home.watch.mark(&["read", device, who, id, &until.to_string()]))
}
fn ours(c: &Call, i: &Item) -> String {
    pass(c.home, &c.me.device, &c.who, &i.id, now() / DAY + 2)
}
/// The item, as far as they may see it.
fn opened(home: &Home, stock: &Stock, id: &str, given: &str) -> Result<(std::sync::Arc<Item>, PathBuf), No> {
    let no = || No::Why(401, "pass");
    let mut p = given.splitn(4, '.');
    let (until, device, who) = (p.next().unwrap_or("").parse::<i64>().map_err(|_| no())?, p.next().unwrap_or(""), p.next().unwrap_or(""));
    let nobody = who == "-";
    let who = if nobody { "" } else { who };
    if given != pass(home, device, who, id, until) || until <= now() / DAY || !home.is_in(device) || !nobody && !known(home, who) {
        return Err(no());
    }
    let x = stock.now();
    let i = find(&x, &May::of(home, who), id)?;
    let path = i.files.first().and_then(|f| x.shelf.path(&i, f)).filter(|p| p.is_file()).ok_or(No::Why(404, "file"))?;
    Ok((i, path))
}

fn end_of(f: &File) -> String {
    f.way.rsplit_once('.').map_or(String::new(), |x| x.1.to_lowercase())
}
/// The file to read; an EPUB comes before a PDF.
fn book(i: &Item) -> Result<&File, No> {
    i.files.first().filter(|_| i.sort == Sort::Book).ok_or(No::Why(404, "item"))
}
fn shut(s: Shut) -> No {
    match s {
        Shut::Locked => No::Said(409, "This book is locked by the shop it is from.".into()),
        Shut::Broken => No::Said(409, "This book cannot be opened.".into()),
    }
}

/// What needs no token: an address with a pass in it.
pub fn open(home: &Home, stock: &Stock, p: &[&str], own: &[&str], q: &Q) -> Option<Result<Reply, No>> {
    let (id, what) = match p {
        ["items", id, "read", rest @ ..] if q.get("pass").is_some() => (*id, rest),
        ["items", id, "save", _, _] => return Some(save(home, stock, id, own[3])),
        _ => return None,
    };
    Some(opened(home, stock, id, q.get("pass").unwrap_or("")).and_then(|(i, path)| {
        let none = || No::Why(404, "picture");
        book(&i)?;
        let wide = q.int("width").filter(|w| *w > 0).map_or(0, |w| WIDTHS.into_iter().find(|s| *s as i64 >= w).unwrap_or(3200));
        let (bytes, sort) = match what {
            ["page", n] => leaf(&path, n.parse().map_err(|_| none())?, wide),
            ["picture"] => q.get("name").and_then(|n| reading::picture(&path, n)).and_then(|b| fit(b, wide)),
            _ => None,
        }
        .ok_or_else(none)?;
        Ok(Reply::Bytes { sort, bytes, more: "Cache-Control: private, max-age=86400\r\n".into() })
    }))
}
/// The file itself, under its own name.
fn save(home: &Home, stock: &Stock, id: &str, given: &str) -> Result<Reply, No> {
    let (i, path) = opened(home, stock, id, given)?;
    let name = ask::safe(&name_of(&i));
    let sort = super::play::sort_of(&path.extension().map_or(String::new(), |e| e.to_string_lossy().to_lowercase()));
    Ok(Reply::File { path, sort: sort.into(), more: format!("Cache-Control: no-store\r\nContent-Disposition: attachment; filename*=UTF-8''{name}\r\n"), tag: None })
}
fn name_of(i: &Item) -> String {
    i.files.first().and_then(|f| f.way.rsplit('/').next()).unwrap_or("file").into()
}
/// `GET /Items/<id>/Save`: where the file is for the next day.
pub fn to_save(c: &Call, id: &str) -> Result<Reply, No> {
    let i = c.find(id)?;
    let f = i.files.first().filter(|_| matches!(i.sort, Sort::Photo | Sort::Video | Sort::Book)).ok_or(No::Why(404, "file"))?;
    let name = name_of(&i);
    Ok(Reply::Json(json!({"Url": format!("/media/Items/{}/Save/{}/{}", i.id, ours(c, &i), ask::safe(&name)), "Name": name, "Size": f.size})))
}

/// `GET /Items/<id>/Read`: what is in the book, and where this person is in it.
pub fn book_of(c: &Call, id: &str) -> Result<Reply, No> {
    let i = c.find(id)?;
    let f = book(&i)?;
    let path = c.x.shelf.path(&i, f).filter(|p| p.is_file()).ok_or(No::Why(404, "file"))?;
    let kind = end_of(f);
    let mut o = if kind == "epub" {
        let o = reading::outline(&path).map_err(shut)?;
        let chapters: Vec<Value> = o.chapters.iter().map(|h| json!({"Name": h.name, "Part": h.part, "At": h.at, "Deep": h.deep})).collect();
        json!({"Parts": o.parts, "Chapters": chapters, "Back": o.back})
    } else {
        let l = leaves(&path).map_err(shut)?;
        json!({"Pages": l.count, "Back": l.back})
    };
    o["Kind"] = json!(kind);
    o["Pass"] = json!(ours(c, &i));
    if let Some(p) = c.places.read.get(&i.id) {
        o["Place"] = json!({"Part": p.part, "At": p.at, "Share": p.share, "Done": p.done});
    }
    Ok(Reply::Json(o))
}
/// `GET /Items/<id>/Read/<n>`: one part of it as pieces of text and pictures.
pub fn part(c: &Call, id: &str, n: &str) -> Result<Reply, No> {
    let i = c.find(id)?;
    let path = c.x.shelf.path(&i, book(&i)?).filter(|p| p.is_file()).ok_or(No::Why(404, "file"))?;
    let l = n.parse().ok().and_then(|n| reading::part(&path, n)).ok_or(No::Why(404, "part"))?;
    Ok(Reply::Json(json!(l)))
}
/// `POST /Items/<id>/Read`: `{Part, At, Share}`, with the share in thousandths. `DELETE` forgets it.
pub fn place(c: &Call, id: &str, on: bool) -> Result<Reply, No> {
    let i = c.find(id)?;
    book(&i)?;
    if c.who.is_empty() {
        return Err((403, "own").into());
    }
    let key = format!("read|{}|{}", c.who, places::title(c.home, &i));
    if !on {
        if c.places.read.contains_key(&i.id) {
            c.home.keep.write(&[(key, Json::Null)]).map_err(No::from)?;
        }
        return Ok(Reply::Done);
    }
    let b = c.body()?;
    let int = |k: &str| ask::int(&b, k).filter(|n| (0..=100_000_000).contains(n));
    let (Some(part), Some(at), Some(share)) = (int("Part"), int("At"), int("Share").filter(|s| *s <= 1000)) else { return Err((400, "bad").into()) };
    // Once read to its end it stays read, also while somebody looks something up in it.
    let done = share >= DONE || ask::yes(&b, "Done").unwrap_or(c.places.read.get(&i.id).is_some_and(|p| p.done));
    let icon = places::icon(c.home, &c.may.cut(&c.x, &i));
    let v = map([("at", number(at)), ("done", Json::Bool(done)), ("icon", text(&icon)), ("name", text(i.name())), ("part", number(part)), ("share", number(share))]);
    c.home.keep.write(&[(key, v)]).map_err(No::from)?;
    Ok(Reply::Done)
}
