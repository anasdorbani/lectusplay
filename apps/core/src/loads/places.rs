//! How far somebody was in a film without a connection, for a media server that keeps places itself. Those of Home are records (home.rs) and need none of this.

use super::{LoadOf, LoadPlace, Loads, line};
use crate::Cancel;
use crate::records::{Json, map, number, text};

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Kept {
    pub who: String,
    pub of: LoadOf,
    pub pos: i64,
    pub done: bool,
    pub at: i64,
}
impl Kept {
    pub fn json(&self) -> Json {
        map([("who", text(&self.who)), ("of", self.of.json()), ("pos", number(self.pos)), ("done", Json::Bool(self.done)), ("at", number(self.at))])
    }
    pub fn read(j: &Json) -> Option<Kept> {
        Some(Kept { who: j.str("who").into(), of: LoadOf::read(j.get("of")?)?, pos: j.int("pos")?, done: j.yes("done"), at: j.int("at")? })
    }
}

impl Loads {
    /// Somebody stopped here, and the server could not be told. It is when it answers again, unless they have been further on another device since.
    pub fn watched(&self, who: &str, of: &LoadOf, p: LoadPlace) {
        let k = format!("at|{who}|{}", of.id());
        let mut s = self.state();
        if s.places.get(&k).is_none_or(|had| had.at < p.at) {
            let kept = Kept { who: who.into(), of: of.clone(), pos: p.pos, done: p.done, at: p.at };
            s.write(&line(&k, kept.json()));
            s.places.insert(k, kept);
        }
    }

    /// False when some could not be told.
    pub(super) fn tell_places(&self, cancel: &Cancel) -> bool {
        let all: Vec<_> = self.state().places.iter().map(|(k, p)| (k.clone(), p.clone())).collect();
        let mut good = true;
        for (k, p) in all {
            let over = match self.world.server(p.of.service, &p.who) {
                None => true,
                Some(Err(_)) => false,
                Some(Ok(m)) if m.is_home() => true,
                Some(Ok(m)) => {
                    let id = p.of.item();
                    let r = m.place_time(id, cancel).and_then(|t| if t < p.at { m.put_place(id, p.pos, p.done, p.at, cancel) } else { Ok(()) });
                    // One that is gone there needs no place.
                    r.map_or_else(|e| e.brief == "Error 404", |_| true)
                }
            };
            let mut s = self.state();
            if over && s.places.get(&k) == Some(&p) {
                s.places.remove(&k);
                s.write(&line(&k, Json::Null));
            }
            good &= over;
        }
        good
    }
}
