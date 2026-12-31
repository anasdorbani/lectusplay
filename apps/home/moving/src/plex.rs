//! Plex, with the token of the owner's server. Written after the description at developer.plex.tv/pms (read on 31 December 2026, version 1.2.5):
//!
//! - The owner's own things stand on every title: `viewCount`, `viewOffset` (ms), `lastViewedAt` (s), `userRating`.
//! - `/status/sessions/history/all` lists what everybody finished, for the owner; with the number of the account, not its name. So for others there is what was seen and when, and nothing else.
//! - Playlists are those of whoever asks. A library list says nothing about hearts: Plex has a watchlist, which is kept at plex.tv and is no part of that description.
//! - `/myplex/account` answers 403 to everybody but the owner.
//! - Long lists: `X-Plex-Container-Start` and `X-Plex-Container-Size`; numbers may come as texts.
//!
//! Not in the description, and only used when it is there: `includeGuids`, which adds the numbers at IMDb, TMDB and TVDB to a list; `Field` with `locked`; the account 1 being the owner (its examples have it so).

use crate::ask::*;
use crate::server::{Server, Step, chained};
use crate::theirs::*;
use lectusplay_core::Cancel;
use lectusplay_library::FolderKind;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Mutex, OnceLock};

const OWNER: &str = "1";
/// Entries of the history are small.
const HISTORY: u64 = 500;
/// Titles in one question, by their numbers.
const SOME: usize = 50;

pub(crate) struct Plex {
    pub line: Line,
    /// The name of the owner, when the server says it.
    pub owner: String,
    name: String,
    sections: OnceLock<Vec<Section>>,
    /// For each person what the history already had: it comes newest first, and a title is in it once for every time it was seen.
    had: Mutex<HashMap<String, HashSet<String>>>,
}
struct Section {
    key: String,
    kind: String,
    name: String,
    paths: Vec<String>,
}

fn root(mut v: Value) -> Value {
    v.get_mut("MediaContainer").map(Value::take).unwrap_or(Value::Null)
}

impl Plex {
    pub fn new(line: Line, owner: String, name: String) -> Plex {
        Plex { line, owner, name, sections: OnceLock::new(), had: Mutex::default() }
    }
    fn sections(&self) -> Result<&[Section], No> {
        if self.sections.get().is_none() {
            let v = match self.line.get("/library/sections/all", &[]) {
                Err(No::Gone | No::Refused(_)) => self.line.get("/library/sections", &[])?,
                r => r?,
            };
            let one = |d: &Value| Section {
                key: word(d, "key"),
                kind: text(d, "type").into(),
                name: text(d, "title").into(),
                paths: list(d, "Location").iter().map(|l| text(l, "path").replace('\\', "/")).collect(),
            };
            let _ = self.sections.set(list(&root(v), "Directory").iter().map(one).filter(|s| !s.key.is_empty()).collect());
        }
        Ok(self.sections.get().map_or(&[], Vec::as_slice))
    }
    fn roots(&self) -> Result<Vec<String>, No> {
        Ok(self.sections()?.iter().flat_map(|s| s.paths.clone()).collect())
    }
    /// Films and shows.
    fn watched(&self) -> Result<Vec<&Section>, No> {
        Ok(self.sections()?.iter().filter(|s| matches!(s.kind.as_str(), "movie" | "show")).collect())
    }
    fn list(&self, path: &str, at: u64, largest: u64) -> Result<Page<Value>, No> {
        Line::page(at, |at, most| {
            let (from, size) = (at.to_string(), most.max(if most == PAGE { largest } else { 1 }).to_string());
            let mut v = root(self.line.get(path, &[("X-Plex-Container-Start", &from), ("X-Plex-Container-Size", &size)])?);
            let l = take(&mut v, "Metadata");
            // Who does not know pages sends all at once, and says no total.
            let of = int(&v, "totalSize").map_or(at + l.len() as u64, |x| x.max(0) as u64);
            Ok((l, of))
        })
    }
    /// Everything about these titles; those that are gone are left out.
    fn metadata(&self, ids: &[String]) -> Result<HashMap<String, Value>, No> {
        let mut o = HashMap::new();
        for some in ids.chunks(SOME) {
            match self.line.get(&format!("/library/metadata/{}?includeGuids=1", some.join(",")), &[]) {
                Ok(v) => o.extend(take(&mut root(v), "Metadata").into_iter().map(|m| (word(&m, "ratingKey"), m))),
                Err(No::Gone | No::Refused(_)) => {}
                Err(e) => return Err(e),
            }
        }
        Ok(o)
    }
    fn history(&self, who: &str, at: u64) -> Result<Page<Theirs>, No> {
        let l = self.list(&format!("/status/sessions/history/all?accountID={}&sort=viewedAt:desc", enc(who)), at, HISTORY)?;
        let new: Vec<Value> = {
            let mut had = held(&self.had);
            if at == 0 {
                had.remove(who);
            }
            let had = had.entry(who.into()).or_default();
            // Some versions do not listen to the question for one account.
            let mine = l.items.into_iter().filter(|h| word(h, "accountID") == who && matches!(text(h, "type"), "movie" | "episode"));
            mine.filter(|h| had.insert(Some(word(h, "ratingKey")).filter(|k| !k.is_empty()).unwrap_or_else(|| word(h, "historyKey")))).collect()
        };
        let ids: Vec<String> = new.iter().map(|h| word(h, "ratingKey")).filter(|k| !k.is_empty()).collect();
        let (all, roots) = (self.metadata(&ids)?, self.roots()?);
        let one = |h: &Value| {
            let key = word(h, "ratingKey");
            // The marks on the title itself are the owner's.
            let mut t = title(all.get(&key).unwrap_or(h), &roots);
            t.id = if key.is_empty() { word(h, "historyKey") } else { key };
            Theirs { when: int(h, "viewedAt").unwrap_or(0).max(0) * 1000, done: true, pos: 0, stars: None, loved: false, ..t }
        };
        Ok(Page { items: new.iter().map(one).collect(), next: l.next, share: l.share, bad: l.bad })
    }
}

/// The numbers of a title elsewhere: "imdb://tt0017136", or in the way of older agents "com.plexapp.agents.imdb://tt0017136?lang=en".
fn ids(v: &Value) -> BTreeMap<String, String> {
    let mut o = BTreeMap::new();
    let all = list(v, "Guid").iter().map(|g| text(g, "id")).chain([text(v, "guid")]);
    for (from, id) in all.filter_map(|g| g.split_once("://")) {
        let id = id.split('?').next().unwrap_or("");
        let from = match from.rsplit('.').next().unwrap_or("") {
            "imdb" => "imdb",
            "tmdb" | "themoviedb" => "tmdb",
            "tvdb" | "thetvdb" => "tvdb",
            _ => continue,
        };
        // "73244/1/2" is an episode by the number of its show.
        if !id.is_empty() && !id.contains('/') {
            o.entry(from.into()).or_insert_with(|| id.into());
        }
    }
    o
}

fn title(v: &Value, roots: &[String]) -> Theirs {
    let what = match text(v, "type") {
        "movie" => What::Film,
        "show" => What::Show,
        "episode" => What::Episode,
        "clip" => What::Video,
        "track" => What::Song,
        _ => What::Other,
    };
    let mut year = int(v, "year").unwrap_or(0) as i32;
    let name = tidy(text(v, "title"), &mut year);
    let part = list(v, "Media").first().and_then(|m| list(m, "Part").first()).unwrap_or(&Value::Null);
    let num = |k| int(v, k).map(|x| x as i32).filter(|_| what == What::Episode);
    let mut show_year = 0;
    let show = (what == What::Episode).then(|| Box::new(Wanted { what: What::Show, name: tidy(text(v, "grandparentTitle"), &mut show_year), year: show_year, ..Wanted::default() }));
    let ms = |k| int(v, k).unwrap_or(0).max(0);
    let show_id = [word(v, "grandparentRatingKey"), text(v, "grandparentKey").rsplit('/').next().unwrap_or("").into()].into_iter().find(|x| !x.is_empty()).unwrap_or_default();
    let path = text(part, "file");
    Theirs {
        id: word(v, "ratingKey"),
        show_id,
        added: ms("addedAt") * 1000,
        when: ms("lastViewedAt") * 1000,
        pos: ms("viewOffset") / 1000,
        len: ms("duration") / 1000,
        done: ms("viewCount") > 0,
        loved: false,
        stars: v.get("userRating").and_then(Value::as_f64).map(|x| x as f32),
        wanted: Wanted {
            what,
            name,
            original: text(v, "originalTitle").into(),
            year,
            ids: ids(v),
            way: if path.is_empty() { String::new() } else { way_of(path, roots) },
            size: int(part, "size").unwrap_or(0).max(0) as u64,
            show,
            season: num("parentIndex"),
            number: num("index"),
            // Several episodes of one file are entries of their own in Plex.
            last: None,
            date: text(v, "originallyAvailableAt").get(..10).unwrap_or("").into(),
        },
    }
}

fn bunch(v: &Value) -> Bunch {
    let when = int(v, "updatedAt").or_else(|| int(v, "addedAt")).unwrap_or(0).max(0) * 1000;
    Bunch { id: word(v, "ratingKey"), name: text(v, "title").trim().into(), about: text(v, "summary").into(), when, own: true, set: String::new(), picture: !text(v, "thumb").is_empty() }
}

/// The fields somebody locked by changing them.
fn by_hand(v: &Value) -> (Map<String, Value>, bool) {
    let locked: Vec<&str> = list(v, "Field").iter().filter(|f| yes(f, "locked")).map(|f| text(f, "name")).collect();
    let mut o = Map::new();
    for (field, key, ours) in [
        ("title", "title", "name"),
        ("titleSort", "titleSort", "sort"),
        ("originalTitle", "originalTitle", "original"),
        ("summary", "summary", "about"),
        ("tagline", "tagline", "tagline"),
        ("contentRating", "contentRating", "age"),
        ("year", "year", "year"),
    ] {
        if let Some(x) = v.get(key).filter(|x| locked.contains(&field) && x.as_str() != Some("")) {
            o.insert(ours.into(), x.clone());
        }
    }
    let genres: Vec<Value> = list(v, "Genre").iter().map(|g| text(g, "tag").into()).collect();
    if locked.contains(&"genre") && !genres.is_empty() {
        o.insert("genres".into(), Value::Array(genres));
    }
    (o, locked.contains(&"thumb") && !text(v, "thumb").is_empty())
}

impl Server for Plex {
    fn kind(&self) -> Kind {
        Kind::Plex
    }
    fn name(&self) -> Option<String> {
        Some(self.name.clone()).filter(|n| !n.is_empty())
    }
    /// The owner, and everybody who is in the history.
    fn people(&self, count: bool) -> Result<Vec<Person>, No> {
        let mut o = vec![Person { id: OWNER.into(), name: self.owner.clone(), admin: true, ..Person::default() }];
        let mut had = HashSet::new();
        let mut at = Some(0);
        while let Some(x) = at {
            let l = self.list("/status/sessions/history/all?sort=viewedAt:desc", x, HISTORY)?;
            for h in &l.items {
                let id = word(h, "accountID");
                if id.is_empty() || id == "0" || !had.insert((id.clone(), word(h, "ratingKey"))) {
                    continue;
                }
                let i = o.iter().position(|p| p.id == id).unwrap_or_else(|| {
                    let show = text(h, "grandparentTitle");
                    let last = if show.is_empty() { text(h, "title") } else { show };
                    o.push(Person { id, last: last.into(), seen_only: true, ..Person::default() });
                    o.len() - 1
                });
                match text(h, "type") {
                    "movie" => o[i].films += 1,
                    "episode" => o[i].episodes += 1,
                    _ => {}
                }
            }
            at = l.next.filter(|_| count);
        }
        Ok(o)
    }
    /// Nobody can be asked for by number.
    fn there(&self, _: &str) -> Result<bool, No> {
        Ok(true)
    }
    fn folders(&self) -> Result<Vec<Shelves>, No> {
        Ok(self.sections()?.iter().map(|s| Shelves { id: s.key.clone(), other: String::new(), name: s.name.clone(), kind: kind(&s.kind), paths: s.paths.clone() }).collect())
    }
    fn steps(&self, p: &Person) -> &'static [Step] {
        if p.id == OWNER { &[Step::All, Step::Lists] } else { &[Step::History] }
    }
    fn shows(&self, at: u64) -> Result<Page<Theirs>, No> {
        let roots = self.roots()?;
        let l: Vec<&Section> = self.watched()?.into_iter().filter(|s| s.kind == "show").collect();
        chained(at, l.len(), |n, at| Ok(self.list(&format!("/library/sections/{}/all?type=2&includeGuids=1", enc(&l[n].key)), at, PAGE)?.map(|v| Some(title(&v, &roots)))))
    }
    fn page(&self, step: Step, who: &str, at: u64) -> Result<Page<Theirs>, No> {
        match step {
            Step::History => self.history(who, at),
            Step::All => {
                let (l, roots) = (self.watched()?, self.roots()?);
                chained(at, l.len(), |n, at| {
                    let kind = if l[n].kind == "show" { 4 } else { 1 };
                    let p = self.list(&format!("/library/sections/{}/all?type={kind}&includeGuids=1", enc(&l[n].key)), at, PAGE)?;
                    Ok(p.map(|v| Some(title(&v, &roots)).filter(|t| t.done || t.pos > 0 || t.stars.is_some())))
                })
            }
            _ => Ok(Page::default()),
        }
    }
    fn playlists(&self, who: &str, at: u64) -> Result<Page<Bunch>, No> {
        if who != OWNER {
            return Ok(Page::default());
        }
        Ok(self.list("/playlists?type=15", at, PAGE)?.map(|v| (text(&v, "playlistType") != "photo").then(|| bunch(&v))))
    }
    fn in_playlist(&self, _: &str, id: &str, at: u64) -> Result<Page<Theirs>, No> {
        let roots = self.roots()?;
        Ok(self.list(&format!("/playlists/{}/items?includeGuids=1", enc(id)), at, PAGE)?.map(|v| Some(title(&v, &roots))))
    }
    fn collections(&self, at: u64) -> Result<Page<Bunch>, No> {
        let l = self.watched()?;
        chained(at, l.len(), |n, at| Ok(self.list(&format!("/library/sections/{}/collections", enc(&l[n].key)), at, PAGE)?.map(|v| Some(bunch(&v)))))
    }
    fn in_collection(&self, id: &str, at: u64) -> Result<Page<Theirs>, No> {
        let roots = self.roots()?;
        Ok(self.list(&format!("/library/collections/{}/items?includeGuids=1", enc(id)), at, PAGE)?.map(|v| Some(title(&v, &roots))))
    }
    fn changed(&self, at: u64) -> Result<Page<Changed>, No> {
        let (l, roots) = (self.watched()?, self.roots()?);
        chained(at, l.len(), |n, at| {
            let kind = if l[n].kind == "show" { 2 } else { 1 };
            let p = self.list(&format!("/library/sections/{}/all?type={kind}&includeGuids=1", enc(&l[n].key)), at, PAGE)?;
            Ok(p.map(|v| {
                let (change, picture) = by_hand(&v);
                Some(Changed { title: title(&v, &roots), change, picture }).filter(|c| c.picture || !c.change.is_empty())
            }))
        })
    }
    fn picture(&self, id: &str, person: bool) -> Result<Vec<u8>, No> {
        if person {
            return Err(No::Gone);
        }
        let v = root(self.line.get(&format!("/library/metadata/{}", enc(id)), &[])?);
        let at = list(&v, "Metadata").first().map_or("", |m| text(m, "thumb"));
        // Only from the server itself: the token goes along.
        if at.starts_with('/') && !at.starts_with("//") { self.line.bytes(at, &[]) } else { Err(No::Gone) }
    }
    fn cannot(&self) -> &'static [&'static str] {
        &[
            "Names of others in your Plex Home: the server only gives the owner their numbers. The last title each of them saw helps to tell who it is.",
            "Of others only what they saw to the end, and when. Their places, ratings and playlists are only given to themselves.",
            "The watchlist: it is kept at plex.tv and not on your server, and there are no favourites on the server.",
            "Limits of children: they are kept at plex.tv. Set them again under Limits.",
            "Smart playlists and collections come with the titles that are in them now.",
        ]
    }
    fn stop_with(&self, c: Cancel) {
        *held(&self.line.cancel) = c;
    }
    /// The entry "LectusPlay" under Authorized Devices at plex.tv stays until its owner removes it: how an app does that is not described.
    fn leave(&self) {}
}

fn kind(k: &str) -> Option<FolderKind> {
    match k {
        "movie" => Some(FolderKind::Films),
        "show" => Some(FolderKind::Shows),
        "artist" => Some(FolderKind::Music),
        "photo" => Some(FolderKind::Photos),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn numbers_elsewhere() {
        let l = |v: Value| ids(&v).into_iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(" ");
        assert_eq!(l(json!({"guid": "plex://movie/5d", "Guid": [{"id": "imdb://tt0017136"}, {"id": "tmdb://19"}]})), "imdb=tt0017136 tmdb=19");
        assert_eq!(l(json!({"guid": "com.plexapp.agents.imdb://tt0017136?lang=en"})), "imdb=tt0017136");
        assert_eq!(l(json!({"guid": "com.plexapp.agents.thetvdb://73244/1/2?lang=en"})), "");
        assert_eq!(l(json!({"guid": 5, "Guid": "x"})), "");
    }

    #[test]
    fn strange_things_do_not_break() {
        for v in [json!(null), json!({}), json!({"type": 5, "Media": [{"Part": 1}], "year": "x", "viewOffset": -1}), json!([1])] {
            assert_eq!(title(&v, &[]).pos, 0);
            by_hand(&v);
        }
    }
}
