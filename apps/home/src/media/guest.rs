//! What a guest with a link sees (care/guests.rs): one title and what is in it, in few words and without a place on this computer.

use super::item::{LOOKS, is_folder, media, round, tag_of, ticks};
use super::places::{part, title};
use super::query::inside;
use super::shelf::Index;
use super::who::{May, Me};
use super::{Home, No, Q, ask, find, pictures};
use lectusplay_library::know::{Look, Sort};
use lectusplay_library::{Item, Shown};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::sync::Arc;

/// So many parts are told: a show with all its episodes.
const PARTS: usize = 3000;

/// The title of a link with all that is in it.
pub fn parts(x: &Index, id: &str) -> HashSet<String> {
    let Some(i) = x.shelf.find(id) else { return HashSet::new() };
    inside(x, i, true).into_iter().map(|n| x.at(n).id.clone()).chain([i.id.clone()]).collect()
}
/// Something of a title that plays, or can be looked at.
fn plays(i: &Item) -> bool {
    matches!(media(i), "Video" | "Audio" | "Photo") && !i.files.is_empty()
}

/// What this person gives a link to; books are for apps that read them.
pub fn shared(home: &Home, who: &str, id: &str) -> Result<Arc<Item>, No> {
    let (x, may) = (home.library.get().ok_or((404, "path"))?.now(), May::of(home, who));
    let i = find(&x, &may, id)?;
    let some = plays(&i) || is_folder(&i) && inside(&x, &i, true).into_iter().map(|n| x.at(n)).any(|p| plays(p) && may.sees(&x, p));
    if some { Ok(i) } else { Err((400, "kind").into()) }
}

/// For the list of links.
pub fn small(home: &Home, id: &str) -> Option<Value> {
    let x = home.library.get()?.now();
    let i = x.shelf.find(id)?;
    let picture = tag_of(home, i, Look::Poster, 0).map_or(String::new(), |t| format!("/media/Items/{}/Images/Primary/0?tag={t}", i.id));
    Some(json!({"name": i.name(), "sort": i.sort, "year": i.facts.year, "picture": picture}))
}

fn one(home: &Home, x: &Index, i: &Item) -> Value {
    let f = &i.facts;
    let looks: Vec<String> = LOOKS.iter().filter(|l| f.pictures.iter().any(|p| p.look == l.0)).map(|l| l.1.to_lowercase()).collect();
    let show = x.shelf.find(&i.show).filter(|s| s.id != i.id);
    // As rooms call it (docs/home.md, "Watching together").
    let key = match show {
        Some(s) if i.sort == Sort::Episode => format!("{}|{}", title(home, s), part(i)),
        _ => title(home, i),
    };
    json!({"id": i.id, "sort": i.sort, "name": i.name(), "year": f.year, "ms": ticks(i) / 10_000, "rating": f.rating.map(round), "age": f.age, "story": f.about,
        "show": show.map(|s| s.name()), "season": f.season, "episode": f.number, "looks": looks, "key": key, "plays": plays(i)})
}
/// The title, and in `parts` what plays in it, in its order.
pub fn view(home: &Home, who: &str, id: &str) -> Result<Value, No> {
    let (x, may) = (home.library.get().ok_or((404, "item"))?.now(), May::of(home, who));
    let i = find(&x, &may, id)?;
    let mut j = one(home, &x, &i);
    let l = if is_folder(&i) { inside(&x, &i, true) } else { vec![] };
    let l = l.into_iter().map(|n| x.at(n)).filter(|p| plays(p) && p.sort != Sort::Extra && may.sees(&x, p)).take(PARTS);
    j["parts"] = l.map(|p| one(home, &x, p)).collect();
    Ok(j)
}
pub fn picture(home: &Home, who: &str, id: &str, look: &str) -> Result<Shown, No> {
    let q = if look == "backdrop" { "maxWidth=1920" } else { "maxHeight=720" };
    pictures::shown(home, Some(&Me::holds("", who)), id, &["images", look], &Q::of(q))
}
/// How it stands among what was watched: the name, what is below it, and the number of an episode.
pub fn called(home: &Home, who: &str, id: &str) -> Option<(String, String, String)> {
    let x = home.library.get()?.now();
    let i = find(&x, &May::of(home, who), &ask::id(id)).ok()?;
    let Some(s) = x.shelf.find(&i.show).filter(|_| i.sort == Sort::Episode) else { return Some((i.name().into(), String::new(), String::new())) };
    let (a, b) = (i.facts.season.unwrap_or(0), i.facts.number.unwrap_or(0));
    Some((s.name().into(), format!("S{a} E{b} {}", i.name()).trim_end().into(), part(&i)))
}
