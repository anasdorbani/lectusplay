//! Playlists of a person: records `play|<who>|<id>` = `{name, items: [titles], t}` (docs/home.md). An episode is its show, a "|" and "1x5", as in the places.

use super::ask::{self, word, words};
use super::places::{part, title};
use super::{Call, No, Reply, server};
use crate::records::{Json, number, text};
use lectusplay_library::Item;
use lectusplay_library::know::Sort;
use serde_json::{Value, json};

const MOST: usize = 1000;
const LISTS: usize = 200;

struct Playlist {
    /// 16 hex, and with as many zeros behind it for apps, which want 32.
    id: String,
    name: String,
    items: Vec<String>,
    made: i64,
}
impl Playlist {
    fn of(k: &str, v: &str) -> Option<Playlist> {
        let j = Json::read(v)?;
        let items = j.list("items").iter().filter_map(|x| if let Json::Text(t) = x { Some(t.clone()) } else { None }).collect();
        Some(Playlist { id: k.rsplit('|').next()?.into(), name: j.str("name").into(), items, made: j.int("t").unwrap_or(0) })
    }
    fn keep(&self, c: &Call) -> Result<(), No> {
        let v = Json::Map([("name".to_string(), text(&self.name)), ("items".into(), Json::List(self.items.iter().map(|t| text(t)).collect())), ("t".into(), number(self.made))].into_iter().collect());
        Ok(c.home.keep.write(&[(format!("play|{}|{}", c.who, self.id), v)])?)
    }
    fn tell(&self, c: &Call) -> Value {
        json!({"Name": self.name, "ServerId": server(c.home), "Id": long(&self.id), "Type": "Playlist", "MediaType": "Video", "IsFolder": true, "LocationType": "FileSystem", "ChildCount": self.items.len(), "DateCreated": ask::iso(self.made), "CanDelete": true, "ImageTags": {}, "BackdropImageTags": [], "ImageBlurHashes": {}})
    }
}

/// All of this person, by name.
fn all(c: &Call) -> Vec<Playlist> {
    let (own, mut l) = (format!("play|{}|", c.who), vec![]);
    if !c.who.is_empty() {
        c.home.keep.newer(0, &mut |k, _, v| l.extend(v.filter(|_| k.starts_with(&own)).and_then(|v| Playlist::of(k, v))));
    }
    l.sort_by_key(|p| p.name.to_lowercase());
    l
}
fn long(id: &str) -> String {
    format!("{id:0<32}")
}
fn one(c: &Call, id: &str) -> Result<Playlist, No> {
    let id = ask::id(id);
    let id = id.strip_suffix("0000000000000000").filter(|i| i.len() == 16).unwrap_or(&id);
    all(c).into_iter().find(|p| p.id == id).ok_or(No::Why(404, "item"))
}
pub fn list(c: &Call) -> Reply {
    let l: Vec<Value> = all(c).iter().map(|p| p.tell(c)).collect();
    Reply::Json(json!({"TotalRecordCount": l.len(), "Items": l, "StartIndex": 0}))
}
pub fn about(c: &Call, id: &str) -> Result<Reply, No> {
    one(c, id).map(|p| Reply::Json(p.tell(c)))
}

/// What an item is called in one, and the item behind such a name.
fn name(c: &Call, i: &Item) -> Option<String> {
    match i.sort {
        Sort::Episode => Some(format!("{}|{}", title(c.home, c.x.show(i)?), part(i))),
        Sort::Season | Sort::Collection => None,
        _ => Some(title(c.home, i)),
    }
}
fn place(c: &Call, t: &str) -> Option<u32> {
    let (t, episode) = t.split_once('|').map_or((t, None), |x| (x.0, Some(x.1)));
    let i = c.x.shelf.find(t.rsplit(':').next()?)?;
    match episode {
        None => c.x.place(&i.id),
        Some(e) => super::query::inside(&c.x, i, true).into_iter().find(|n| c.x.at(*n).sort == Sort::Episode && part(c.x.at(*n)) == e),
    }
}

/// `/Playlists/<id>/Items`: what this person may see of it. Each has a number of its own there.
pub fn inside(c: &Call, id: &str) -> Result<Reply, No> {
    let p = one(c, id)?;
    let t = c.teller(false);
    let l: Vec<(&String, u32)> = p.items.iter().filter_map(|t| Some((t, place(c, t)?))).filter(|(_, n)| c.may.sees(&c.x, c.x.at(*n))).collect();
    let (all, from) = (l.len(), c.q.size("startindex").unwrap_or(0));
    let l = l.into_iter().skip(from).take(c.q.size("limit").unwrap_or(MOST)).map(|(name, n)| {
        let mut j = t.tell(c.x.at(n));
        j["PlaylistItemId"] = entry(name).into();
        j
    });
    Ok(Reply::Json(json!({"Items": l.collect::<Vec<_>>(), "TotalRecordCount": all, "StartIndex": from})))
}
/// What is in one, by its places on the shelf.
pub fn places(c: &Call, id: &str) -> Result<Vec<u32>, No> {
    Ok(one(c, id)?.items.iter().filter_map(|t| place(c, t)).collect())
}
/// `/Playlists/<id>`: only the numbers.
pub fn whole(c: &Call, id: &str) -> Result<Reply, No> {
    let l: Vec<&str> = places(c, id)?.into_iter().map(|n| &**c.x.at(n)).filter(|i| c.may.sees(&c.x, i)).map(|i| i.id.as_str()).collect();
    Ok(Reply::Json(json!({"OpenAccess": false, "Shares": [], "ItemIds": l})))
}
fn entry(name: &str) -> String {
    super::named("entry", name)
}

fn names(c: &Call, ids: &[String]) -> Result<Vec<String>, No> {
    ids.iter().take(MOST).map(|i| c.find(i).and_then(|i| name(c, &i).ok_or(No::Why(400, "item")))).collect()
}
pub fn make(c: &Call) -> Result<Reply, No> {
    let b = c.body()?;
    let called = Some(word(&b, "Name")).filter(|n| !n.is_empty()).or(c.q.get("name")).unwrap_or("Playlist");
    let mut ids = words(&b, "Ids");
    ids.extend(c.q.list("ids"));
    if c.who.is_empty() || all(c).len() >= LISTS {
        return Err((413, "full").into());
    }
    let p = Playlist { id: crate::keep::hex(&crate::keep::random::<8>()), name: tidy(called), items: names(c, &ids)?, made: crate::keep::now() };
    p.keep(c)?;
    Ok(Reply::Json(json!({"Id": long(&p.id)})))
}
fn tidy(name: &str) -> String {
    name.chars().filter(|c| !c.is_control()).take(100).collect::<String>().trim().into()
}
/// Another name, or other items.
pub fn change(c: &Call, id: &str) -> Result<Reply, No> {
    let (mut p, b) = (one(c, id)?, c.body()?);
    if !word(&b, "Name").trim().is_empty() {
        p.name = tidy(word(&b, "Name"));
    }
    if ask::field(&b, "Ids").is_array() {
        p.items = names(c, &words(&b, "Ids"))?;
    }
    p.keep(c)?;
    Ok(Reply::Done)
}
pub fn add(c: &Call, id: &str) -> Result<Reply, No> {
    let mut p = one(c, id)?;
    for n in names(c, &c.q.list("ids"))? {
        // Each is in it once.
        if !p.items.contains(&n) {
            p.items.push(n);
        }
    }
    if p.items.len() > MOST {
        return Err((413, "full").into());
    }
    p.keep(c)?;
    Ok(Reply::Done)
}
pub fn take(c: &Call, id: &str) -> Result<Reply, No> {
    let (mut p, l) = (one(c, id)?, c.q.small("entryids"));
    p.items.retain(|n| !l.contains(&entry(n)));
    p.keep(c)?;
    Ok(Reply::Done)
}
pub fn put(c: &Call, id: &str, which: &str, to: &str) -> Result<Reply, No> {
    let mut p = one(c, id)?;
    let from = p.items.iter().position(|n| entry(n) == which).ok_or((404, "item"))?;
    let to: usize = to.parse().map_err(|_| (400, "bad"))?;
    let x = p.items.remove(from);
    p.items.insert(to.min(p.items.len()), x);
    p.keep(c)?;
    Ok(Reply::Done)
}
/// Only a playlist can be taken away here: no app ever takes a film from the disk.
pub fn remove(c: &Call, id: &str) -> Result<Reply, No> {
    let p = one(c, id).map_err(|_| (403, "own"))?;
    c.home.keep.write(&[(format!("play|{}|{}", c.who, p.id), Json::Null)])?;
    Ok(Reply::Done)
}
