//! Writes what was found as the records of docs/home.md. The time is that of the other server, so the later one wins, whichever side it is on.

use crate::find::{Index, Why};
use crate::home::{Home, Part, Place, Record};
use crate::keep::{Act, Entry, Listed};
use crate::theirs::{Wanted, What};
use lectusplay_core::say::{map, number, text};
use lectusplay_core::{Json, sid};
use lectusplay_library::know::Sort;
use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

pub(crate) fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}
/// Titles of one list that are remembered.
const MOST: usize = 20_000;
/// Home takes a record of up to 64 KB: about 1,400 titles.
const LONG: usize = 60_000;

pub(crate) struct Pen<'a> {
    pub home: &'a dyn Home,
    pub index: Index,
    sid: String,
}

/// A place, and how it lies to what they have: the same piece, and with its end.
pub(crate) struct Spot {
    pub place: Place,
    /// The item of the library, "" for another service.
    pub item: String,
    same: bool,
    end: bool,
}

fn short(id: &str) -> &str {
    id.get(..16).unwrap_or(id)
}
/// "<sid>:2:<xid>|1x5" for an episode, as the end of a `seen|` has it.
pub(crate) fn whole(p: &Place) -> String {
    p.part.as_ref().map_or(p.title.clone(), |x| format!("{}|{}x{}", p.title, x.season, x.number))
}

impl<'a> Pen<'a> {
    pub fn new(home: &'a dyn Home) -> Pen<'a> {
        Pen { home, index: Index::new(home.shelf()), sid: home.sid() }
    }

    /// Where a title is here: on the shelf, or in another service of the home.
    pub fn spots(&mut self, w: &Wanted, show_id: &str) -> Result<Vec<Spot>, Why> {
        let e = if w.what == What::Channel {
            Why::Channel
        } else {
            match self.index.find(w, show_id) {
                Ok(l) => return Ok(l.iter().map(|h| Spot { place: self.place(h.item, h.file), item: self.index.at(h.item).id.clone(), same: h.same, end: h.end }).collect()),
                Err(e) => e,
            }
        };
        if matches!(e, Why::Several | Why::Numbers) {
            return Err(e);
        }
        self.home.find(w).map(|place| vec![Spot { place, item: String::new(), same: true, end: true }]).ok_or(e)
    }

    /// What the server itself calls it (apps/home/src/media/places.rs).
    fn place(&self, i: usize, file: Option<usize>) -> Place {
        let it = self.index.at(i);
        let title = |s: &lectusplay_library::Item| match s.sort {
            Sort::Show => format!("{}:2:{}", self.sid, if s.old.is_empty() { short(&s.id) } else { &s.old }),
            _ => format!("{}:1:{}", self.sid, short(&s.id)),
        };
        let show = if it.sort == Sort::Episode { self.index.show_of(it).map(|s| self.index.at(s as usize).clone()) } else { None };
        let of = show.as_ref().unwrap_or(it);
        let ver = file.and_then(|f| it.files.get(f)).filter(|_| show.is_none()).map_or(String::new(), |f| format!("{}:1:{}", self.sid, short(&f.id)));
        Place {
            title: title(of),
            ver,
            name: of.name().into(),
            year: of.facts.year.unwrap_or(0).max(0),
            icon: self.home.icon(of),
            part: show.is_some().then(|| Part { season: it.facts.season.unwrap_or(1), number: it.facts.number.unwrap_or(0), ep: short(&it.id).into(), sub: it.name().into() }),
        }
    }

    /// The records for what somebody did with a title.
    pub fn records(&mut self, who: &str, act: Act, w: &Wanted, show_id: &str) -> Result<Vec<Record>, Why> {
        let (mut o, mut why) = (vec![], Why::Missing);
        for s in self.spots(w, show_id)? {
            let p = &s.place;
            let mut v = BTreeMap::from([("icon", text(&p.icon)), ("name", text(&p.name)), ("year", number(p.year.max(0)))]);
            let (k, t) = match act {
                Act::Loved { when } => {
                    // My list has films, shows and channels.
                    if p.part.is_some() {
                        continue;
                    }
                    (format!("list|{who}|{}", p.title), when)
                }
                Act::Seen { pos, len, done, when } => {
                    let (pos, done) = match pos {
                        1.. if s.same => (pos, false),
                        _ if done && s.end => (len, true),
                        1.. => {
                            why = Why::Double;
                            continue;
                        }
                        _ => {
                            why = Why::Half;
                            continue;
                        }
                    };
                    v.extend([("done", Json::Bool(done)), ("len", number(len)), ("pos", number(pos)), ("ver", text(if p.ver.is_empty() { &p.title } else { &p.ver }))]);
                    if let Some(x) = &p.part {
                        v.extend([("show", text(&p.title)), ("ep", text(&x.ep)), ("sub", text(&x.sub))]);
                    }
                    (format!("seen|{who}|{}", whole(p)), when)
                }
            };
            o.push(Record { k, t, v: Json::Map(v.into_iter().map(|(k, v)| (k.to_string(), v)).collect()) });
        }
        if o.is_empty() { Err(why) } else { Ok(o) }
    }

    /// Hands over what is newer than what is there. A heart has no time over there, so it only comes where there never was one.
    pub fn put(&self, l: Vec<Record>) -> Result<usize, String> {
        let now = now();
        let mut best: BTreeMap<String, Record> = BTreeMap::new();
        for mut r in l {
            r.t = r.t.clamp(1, now);
            // Two entries over there can be one title here.
            if best.get(&r.k).is_none_or(|b| b.t < r.t) {
                best.insert(r.k.clone(), r);
            }
        }
        let l: Vec<Record> = best.into_values().filter(|r| self.home.have(&r.k).is_none_or(|(t, _)| t < r.t && !r.k.starts_with("list|"))).collect();
        if !l.is_empty() {
            self.home.put(&l)?;
        }
        Ok(l.len())
    }

    pub fn entries(&mut self, w: Wanted, show_id: String, to: &mut Vec<Entry>) {
        if w.what == What::Other || to.len() >= MOST {
            return;
        }
        match self.spots(&w, &show_id) {
            Ok(l) => {
                for s in l {
                    let e = Entry::Here(whole(&s.place), s.item);
                    // Two episodes there may be one file here.
                    if to.last() != Some(&e) {
                        to.push(e);
                    }
                }
            }
            Err(why) => to.push(Entry::Not(Box::new(w), show_id, why)),
        }
    }

    /// A playlist: `play|<who>|<id>`. Whoever changed it last wins; what nobody touched here follows the other server.
    /// Gives how many titles at its end were too many.
    pub fn play(&self, who: &str, id: &str, old: Option<&Listed>, l: &mut Listed) -> Result<usize, String> {
        let mut items: Vec<Json> = l.entries.iter().filter_map(|e| if let Entry::Here(t, _) = e { Some(text(t)) } else { None }).collect();
        let (mut long, all) = (0, items.len());
        let fits = items.iter().take_while(|t| {
            long += t.text().len() + 1;
            long < LONG
        });
        let fits = fits.count();
        items.truncate(fits);
        l.brought = old.map_or(String::new(), |o| o.brought.clone());
        if items.is_empty() {
            return Ok(0);
        }
        let v = map([("items", Json::List(items)), ("name", text(&l.name))]);
        let print = sid(&v.text());
        let k = format!("play|{who}|{id}");
        let changed = old.is_none_or(|o| o.theirs != l.theirs);
        let t = match self.home.have(&k) {
            None => Some(if l.when > 0 { l.when.min(now()) } else { now() }),
            Some((_, had)) if sid(&had.text()) == print => {
                l.brought = print.clone();
                None
            }
            Some((t, had)) if had != Json::Null && sid(&had.text()) == l.brought => Some(if changed { l.when.min(now()).max(t + 1) } else { t + 1 }),
            Some((t, _)) => Some(l.when.min(now())).filter(|w| changed && *w > t),
        };
        if let Some(t) = t {
            self.home.put(&[Record { k, t, v }])?;
            l.brought = print;
        }
        Ok(all - fits)
    }
}
