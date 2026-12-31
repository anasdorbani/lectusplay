//! One item as the admin sees it: what is known, who said it, and its files.

use super::super::media::{LOOKS, tag_of};
use super::super::{Home, No};
use lectusplay_library::Item;
use lectusplay_library::know::{Look, Picture};
use serde_json::{Map, Value, json};

/// Where its picture is, or "".
fn picture(home: &Home, i: &Item, look: Look, n: usize) -> String {
    let name = LOOKS.iter().find(|l| l.0 == look).map_or("Primary", |l| l.1);
    tag_of(home, i, look, n).map_or(String::new(), |t| format!("/media/Items/{}/Images/{name}/{n}?tag={t}", i.id))
}

/// For a list of those that nobody is sure about.
pub fn small(home: &Home, i: &Item) -> Value {
    json!({"id": i.id, "kind": i.sort, "name": i.name(), "year": i.facts.year.unwrap_or(0), "picture": picture(home, i, Look::Poster, 0), "file": i.files.first().map_or("", |f| &f.way), "folder": i.folder, "sure": i.sure})
}

pub fn whole(home: &Home, i: &Item) -> Result<Value, No> {
    let bad = |_| No::Why(500, "disk");
    let (mut o, mut from) = (Map::new(), Map::new());
    for (name, layer) in [("hand", &i.layers.hand), ("nfo", &i.layers.nfo), ("outside", &i.layers.outside), ("name", &i.layers.name)] {
        // A layer only says what it knows.
        if let Value::Object(m) = serde_json::to_value(layer).map_err(bad)? {
            for (k, v) in m {
                if !o.contains_key(&k) {
                    from.insert(k.clone(), name.into());
                    o.insert(k, v);
                }
            }
        }
    }
    if let Some(r) = i.facts.rating {
        o.insert("rating".into(), super::super::media::round(r).into());
    }
    // Whom to thank is no field to change.
    let thanks = o.remove("from").unwrap_or_else(|| json!([]));
    from.remove("from");
    let files = i.files.iter().map(|f| json!({"id": f.id, "way": f.way, "size": f.size, "added": f.added, "edition": f.edition, "label": f.label, "parts": f.parts, "broken": f.broken, "inside": f.inside, "beside": f.beside, "marks": f.marks}));
    let Value::Object(more) = small(home, i) else { return Err((500, "disk").into()) };
    o.extend(more);
    o.insert("name".into(), i.name().into());
    o.insert("from".into(), from.into());
    o.insert("thanks".into(), thanks);
    o.insert("files".into(), files.collect());
    o.insert("parent".into(), i.parent.as_str().into());
    o.insert("show".into(), i.show.as_str().into());
    Ok(o.into())
}

/// One to choose. `url` chooses it, `show` is where to see it; "" for a file that is not the chosen one.
pub fn choice(home: &Home, i: &Item, p: &Picture) -> Value {
    let at = i.facts.pictures.iter().filter(|x| x.look == p.look).position(|x| x.at == p.at);
    let show = at.map(|n| picture(home, i, p.look, n)).filter(|s| !s.is_empty()).unwrap_or_else(|| if p.at.starts_with("http") { p.at.clone() } else { String::new() });
    json!({"url": p.at, "show": show, "chosen": at == Some(0), "language": p.language, "wide": p.wide, "high": p.high, "credit": p.credit})
}

pub fn collection(home: &Home, i: &Item) -> Value {
    json!({"id": i.id, "name": i.name(), "about": i.facts.about, "picture": picture(home, i, Look::Poster, 0), "items": i.members})
}
