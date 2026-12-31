//! Places in films, what was seen and what is on somebody's list. They are the records of docs/home.md, whoever wrote them: a film stopped in another app goes on in LectusPlay, and the other way round.

use super::ask::{Made, TICKS, iso};
use super::item::{is_folder, tag_of, ticks};
use super::shelf::Index;
use super::who::May;
use super::{Home, No};
use crate::records::{Json, number, text};
use crate::web::care::guests::MARK as GUEST;
use crate::web::watch::sid;
use lectusplay_library::Item;
use lectusplay_library::know::{Look, Sort};
use lectusplay_lists::core::jellyfin::HOME_PICTURE;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// From here on it counts as seen, as in the app.
pub const SEEN: f64 = 0.92;
/// Nobody wants to go on from the first seconds.
pub const FIRST: i64 = 20;
/// People whose places are kept at hand.
const KEPT: usize = 50;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Place {
    /// The key of its record.
    key: String,
    /// Milliseconds since 1970.
    pub when: i64,
    /// Both in seconds.
    pub pos: i64,
    len: i64,
    pub done: bool,
}

/// Where somebody is in a book.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Read {
    pub when: i64,
    /// The part of the book or its page, and the letter in it.
    pub part: i64,
    pub at: i64,
    /// Of the whole book, in thousandths.
    pub share: i64,
    pub done: bool,
}

/// All of one person, by the numbers of the items.
#[derive(Default)]
pub struct Places {
    /// What they may see: only that is counted.
    pub may: May,
    pub seen: HashMap<String, Place>,
    pub loved: HashMap<String, String>,
    pub read: HashMap<String, Read>,
    /// How often a song was heard, and when last.
    pub heard: HashMap<String, (i64, i64)>,
}

/// The last ones that were worked out: apps ask many times for the same.
#[derive(Default)]
pub struct Known(Mutex<HashMap<String, Kept>>);
/// Of which records and which shelf they are.
type Kept = (u64, Arc<Index>, Arc<Places>);
impl Known {
    pub fn of(&self, home: &Home, x: &Arc<Index>, who: &str) -> Arc<Places> {
        if who.is_empty() {
            return Arc::default();
        }
        let rev = home.keep.newer(u64::MAX, &mut |_, _, _| {});
        let held = || self.0.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, _, p)) = held().get(who).filter(|k| k.0 == rev && Arc::ptr_eq(&k.1, x)) {
            return p.clone();
        }
        let p = Arc::new(Places::read(home, x, who));
        let mut all = held();
        if all.len() >= KEPT {
            all.clear();
        }
        all.insert(who.into(), (rev, x.clone(), p.clone()));
        p
    }
}

/// "1x5" of an episode.
pub fn part(e: &Item) -> String {
    format!("{}x{}", e.facts.season.unwrap_or(1), e.facts.number.unwrap_or(0))
}
/// Its poster as records have it, without where Home is (docs/home.md).
pub fn icon(home: &Home, i: &Item) -> String {
    tag_of(home, i, Look::Poster, 0).map_or(String::new(), |t| format!("{HOME_PICTURE}/Items/{}/Images/Primary?tag={t}&maxHeight=720&quality=90", i.id))
}
/// Home's own films as a service.
pub fn sid_of(home: &Home) -> String {
    sid(&home.keep.id)
}
/// What the records call a film or a show.
pub fn title(home: &Home, i: &Item) -> String {
    let sid = sid(&home.keep.id);
    match i.sort {
        Sort::Show if !i.old.is_empty() => format!("{sid}:2:{}", i.old),
        Sort::Show => format!("{sid}:2:{}", short(&i.id)),
        _ => format!("{sid}:1:{}", short(&i.id)),
    }
}
/// What rooms call what plays (docs/home.md, "Watching together"): an episode by its show.
pub fn key(home: &Home, x: &Index, i: &Item) -> String {
    match x.shelf.find(&i.show).filter(|s| s.id != i.id && i.sort == Sort::Episode) {
        Some(s) => format!("{}|{}", title(home, s), part(i)),
        None => title(home, i),
    }
}
fn short(id: &str) -> &str {
    id.get(..16).unwrap_or(id)
}

impl Places {
    fn read(home: &Home, x: &Index, who: &str) -> Places {
        let (mut p, own) = (Places { may: May::of(home, who), ..Places::default() }, format!("{}:", sid(&home.keep.id)));
        let (seen, list, love, read) = (format!("seen|{who}|{own}"), format!("list|{who}|{own}"), format!("love|{who}|{own}"), format!("read|{who}|{own}"));
        let (heard, hear) = (format!("heard|{who}|{own}"), format!("hear|{who}|{own}"));
        let mut l = vec![];
        home.keep.newer(0, &mut |k, t, v| {
            if let Some(v) = v.filter(|_| [&seen, &list, &love, &read, &heard, &hear].iter().any(|p| k.starts_with(*p))) {
                l.push((k.to_string(), t, v.to_string()));
            }
        });
        // Episodes of the shows that come up, by their season and number.
        let mut shows: HashMap<String, HashMap<String, String>> = HashMap::new();
        for (key, t, v) in l {
            if let Some(rest) = key.strip_prefix(&heard) {
                let n = Json::read(&v).and_then(|v| v.int("n")).filter(|n| *n > 0);
                if let (Some(i), Some(n)) = (rest.split_once(':').and_then(|(_, id)| x.shelf.find(id)), n) {
                    p.heard.insert(i.id.clone(), (n, t));
                }
                continue;
            }
            let loved = !key.starts_with(&seen) && !key.starts_with(&hear);
            // "list", "love", "read" and "hear" are as long as "seen".
            let rest = &key[seen.len()..];
            let Some((kind, xid)) = rest.split_once(':') else { continue };
            let (xid, episode) = if kind == "2" && !loved { xid.rsplit_once('|').unwrap_or((xid, "")) } else { (xid, "") };
            let Some(i) = x.shelf.find(xid) else { continue };
            if key.starts_with(&read) {
                if let Some(v) = Json::read(&v) {
                    let n = |k| v.int(k).unwrap_or(0).max(0);
                    p.read.insert(i.id.clone(), Read { when: t, part: n("part"), at: n("at"), share: n("share").min(1000), done: v.yes("done") });
                }
                continue;
            }
            if loved {
                p.loved.insert(i.id.clone(), key);
                continue;
            }
            let id = if kind == "2" {
                let parts = shows.entry(i.id.clone()).or_insert_with(|| episodes(x, i).iter().map(|e| (part(e), e.id.clone())).collect());
                let Some(id) = parts.get(episode) else { continue };
                id.clone()
            } else {
                i.id.clone()
            };
            let Some(v) = Json::read(&v) else { continue };
            let new = Place { key, when: t, pos: v.int("pos").unwrap_or(0).max(0), len: v.int("len").unwrap_or(0).max(0), done: v.yes("done") };
            // Several versions may have one each: the latest counts.
            if p.seen.get(&id).is_none_or(|o| o.when < new.when) {
                p.seen.insert(id, new);
            }
        }
        p
    }

    /// Of a show or a season, as far as they may see them.
    fn episodes<'a>(&self, x: &'a Index, i: &Item) -> Vec<&'a Arc<Item>> {
        episodes(x, i).into_iter().filter(|e| self.may.sees(x, e)).collect()
    }
    pub fn done(&self, x: &Index, i: &Item) -> bool {
        match i.sort {
            Sort::Show | Sort::Season => {
                let l = self.episodes(x, i);
                !l.is_empty() && l.iter().all(|e| self.seen.get(&e.id).is_some_and(|p| p.done))
            }
            Sort::Book => self.read.get(&i.id).is_some_and(|p| p.done),
            Sort::Song => self.heard.contains_key(&i.id),
            _ => self.seen.get(&i.id).is_some_and(|p| p.done),
        }
    }
    /// Begun, and not at its end.
    pub fn begun(&self, i: &Item) -> bool {
        !is_folder(i) && self.seen.get(&i.id).is_some_and(|p| !p.done && p.pos > 0) || self.read.get(&i.id).is_some_and(|p| !p.done)
    }
    /// The last time something of it was played.
    pub fn last(&self, x: &Index, i: &Item) -> i64 {
        let of = |id: &str| self.seen.get(id).map(|p| p.when).or(self.read.get(id).map(|p| p.when)).or(self.heard.get(id).map(|h| h.1)).unwrap_or(0);
        if matches!(i.sort, Sort::Show | Sort::Season) { self.episodes(x, i).iter().map(|e| of(&e.id)).max().unwrap_or(0) } else { of(&i.id) }
    }

    /// How often it was played. Only songs are counted; of anything else it is known whether.
    pub fn plays(&self, x: &Index, i: &Item) -> i64 {
        match i.sort {
            Sort::Song => self.heard.get(&i.id).map_or(0, |h| h.0),
            _ => (self.done(x, i) || self.seen.get(&i.id).is_some_and(|p| p.pos > 0)) as i64,
        }
    }

    pub fn tell(&self, x: &Index, i: &Item) -> Value {
        let mut o = Made::default();
        let (p, done) = (self.seen.get(&i.id), self.done(x, i));
        let pos = p.filter(|p| !p.done).map_or(0, |p| p.pos);
        o.put("PlaybackPositionTicks", pos.min(1 << 32) * TICKS).put("PlayCount", self.plays(x, i)).put("IsFavorite", self.loved.contains_key(&i.id)).put("Played", done);
        o.put("Key", i.id.as_str()).put("ItemId", i.id.as_str());
        o.some("LastPlayedDate", Some(self.last(x, i)).filter(|t| *t > 0).map(iso));
        if matches!(i.sort, Sort::Show | Sort::Season) {
            let l = self.episodes(x, i);
            let left = l.iter().filter(|e| !self.seen.get(&e.id).is_some_and(|p| p.done)).count();
            o.put("UnplayedItemCount", left);
            if !l.is_empty() {
                o.put("PlayedPercentage", (l.len() - left) as f64 * 100. / l.len() as f64);
            }
        } else if let Some(r) = self.read.get(&i.id).filter(|r| !r.done) {
            o.put("PlayedPercentage", r.share as f64 / 10.);
        } else if let Some(p) = p.filter(|_| pos > 0) {
            let len = if p.len > 0 { p.len } else { ticks(i) / TICKS };
            if len > 0 {
                o.put("PlayedPercentage", (pos as f64 * 100. / len as f64).min(100.));
            }
        }
        o.done()
    }
}

/// All episodes of a show or a season.
fn episodes<'a>(x: &'a Index, i: &Item) -> Vec<&'a Arc<Item>> {
    super::query::inside(x, i, true).into_iter().map(|n| x.at(n)).filter(|e| e.sort == Sort::Episode).collect()
}

/// Writes for one person.
pub struct Pen<'a> {
    pub home: &'a Home,
    pub x: &'a Index,
    pub places: &'a Places,
    pub who: &'a str,
}
impl Pen<'_> {
    fn card(&self, i: &Item) -> Vec<(&'static str, Json)> {
        let icon = icon(self.home, &self.places.may.cut(self.x, i));
        vec![("icon", text(&icon)), ("name", text(i.name())), ("year", number(i.facts.year.unwrap_or(0).max(0)))]
    }
    fn seen(&self, i: &Item, file: &str, pos: i64, len: i64, done: bool) -> Option<(String, Json)> {
        let had = self.places.seen.get(&i.id).map(|p| p.key.clone());
        let mut v = vec![("done", Json::Bool(done)), ("len", number(len)), ("pos", number(pos))];
        if hears(i) {
            v.extend(self.card(i));
            return Some((had.unwrap_or_else(|| format!("hear|{}|{}", self.who, title(self.home, i))), map2(v)));
        }
        if i.sort != Sort::Episode {
            let t = title(self.home, i);
            let (start, _) = t.rsplit_once(':')?;
            let ver = if file.is_empty() { t.clone() } else { format!("{start}:{}", short(file)) };
            v.extend(self.card(i));
            v.push(("ver", text(&ver)));
            return Some((had.unwrap_or_else(|| format!("seen|{}|{t}", self.who)), map2(v)));
        }
        let show = self.x.show(i)?;
        let t = title(self.home, show);
        v.extend(self.card(show));
        v.extend([("ver", text(&t)), ("show", text(&t)), ("ep", text(short(&i.id))), ("sub", text(i.name()))]);
        Some((had.unwrap_or_else(|| format!("seen|{}|{t}|{}", self.who, part(i))), map2(v)))
    }
    fn write(&self, l: Vec<(String, Json)>) -> Result<(), No> {
        if l.is_empty() { Ok(()) } else { self.home.keep.write(&l).map_err(No::from) }
    }

    /// How far somebody is in it, in ticks. The first seconds count only when they were further before.
    pub fn at(&self, i: &Item, file: &str, at: i64) -> Result<(), No> {
        let long = i.files.iter().find(|f| f.id == file).map_or(0, |f| f.ms() as i64 / 1000);
        let (pos, len) = (at.max(0) / TICKS, if long > 0 { long } else { ticks(i) / TICKS });
        // Of a book in several files it is the place in the whole.
        let parts = i.more.as_ref().map_or(&[][..], |m| &m.parts);
        let before: u64 = parts.iter().take_while(|p| p.id != file).map(|p| p.ms).sum();
        let (file, pos, len) = if parts.len() > 1 && parts.iter().any(|p| p.id == file) { ("", pos + before as i64 / 1000, ticks(i) / TICKS) } else { (file, pos, len) };
        // The same with a part of a film, whose version is that of the whole.
        let (file, pos, len) = super::parts::place(i, file).map_or((file, pos, len), |(f, before, all)| (f.id.as_str(), pos + before as i64 / 1000, all as i64 / 1000));
        if is_folder(i) || !keeps(i) || pos < FIRST && !self.places.seen.contains_key(&i.id) {
            return Ok(());
        }
        // The last hour of a long book is not its end.
        let done = len > 0 && pos as f64 / len as f64 > SEEN && (!hears(i) || len - pos < 60);
        self.write(self.seen(i, file, pos, len, done).into_iter().collect())
    }
    /// A song was heard once more.
    pub fn heard(&self, i: &Item) -> Result<(), No> {
        // A guest leaves nothing behind.
        if i.sort != Sort::Song || self.who.is_empty() || self.who.starts_with(GUEST) {
            return Ok(());
        }
        // What is kept now: the places may be from before the last song.
        let key = format!("heard|{}|{}", self.who, title(self.home, i));
        let n = self.home.keep.value(&key).and_then(|v| Json::read(&v)?.int("n")).unwrap_or(0).max(0);
        self.write(vec![(key, map2(vec![("n", number(n.saturating_add(1)))]))])
    }
    /// Seen, or not: a film, an episode, or all of a season or a show. A song was heard once more, or never.
    pub fn mark(&self, i: &Item, done: bool) -> Result<(), No> {
        if i.sort == Sort::Song {
            let key = format!("heard|{}|{}", self.who, title(self.home, i));
            return if done {
                self.heard(i)
            } else if self.places.heard.contains_key(&i.id) {
                self.write(vec![(key, Json::Null)])
            } else {
                Ok(())
            };
        }
        let all: Vec<&Item> = if is_folder(i) { self.places.episodes(self.x, i).into_iter().map(|e| &**e).collect() } else { vec![i] };
        let all: Vec<&Item> = all.into_iter().filter(|i| keeps(i)).collect();
        let l = all.into_iter().filter(|e| self.places.seen.get(&e.id).is_some_and(|p| p.done) != done || !done && self.places.seen.contains_key(&e.id));
        self.write(
            l.filter_map(|e| match done {
                true => self.seen(e, "", ticks(e) / TICKS, ticks(e) / TICKS, true),
                false => Some((self.places.seen.get(&e.id)?.key.clone(), Json::Null)),
            })
            .collect(),
        )
    }
    /// Films and shows are on the list; songs, photos, books and the like have records of their own, as nobody looks for them among films. With anything else nothing happens.
    pub fn love(&self, i: &Item, on: bool) -> Result<(), No> {
        let had = self.places.loved.get(&i.id);
        match (on, had) {
            (false, Some(k)) => self.write(vec![(k.clone(), Json::Null)]),
            (true, None) if matches!(i.sort, Sort::Movie | Sort::Video | Sort::Show) => self.write(vec![(format!("list|{}|{}", self.who, title(self.home, i)), map2(self.card(i)))]),
            (true, None) => {
                let kind = match i.sort {
                    Sort::Song => "song",
                    Sort::Album => "album",
                    Sort::Artist => "artist",
                    Sort::Photo => "photo",
                    Sort::Book => "book",
                    Sort::AudioBook => "audiobook",
                    _ => return Ok(()),
                };
                let (all, album) = super::music::artists(i);
                let by = album.first().or(all.first()).map_or("", |a| &a.name);
                let icon = icon(self.home, &self.places.may.cut(self.x, super::music::above(self.x, i).unwrap_or(i)));
                self.write(vec![(format!("love|{}|{}", self.who, title(self.home, i)), map2(vec![("kind", text(kind)), ("name", text(i.name())), ("by", text(by)), ("icon", text(&icon))]))])
            }
            _ => Ok(()),
        }
    }
}
/// It is heard for hours. Its places have records of their own, as nobody looks for them among films.
pub fn hears(i: &Item) -> bool {
    matches!(i.sort, Sort::AudioBook | Sort::PodcastEpisode)
}
/// Nobody goes on with a song or a photo, and they would push the films out of what somebody watches.
fn keeps(i: &Item) -> bool {
    !matches!(i.sort, Sort::Song | Sort::Photo | Sort::Book)
}
fn map2(l: Vec<(&'static str, Json)>) -> Json {
    Json::Map(l.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}
