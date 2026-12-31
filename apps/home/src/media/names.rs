//! What is only a name: genres, studios, people, years; and what goes with what.

use super::ask::Q;
use super::item::{kind, media, ticks};
use super::query::{found, page};
use super::shelf::{fold, named};
use super::{Call, No, Reply, music, server};
use lectusplay_library::Item;
use lectusplay_library::know::{Look, Sort};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

/// What this person may see of what was asked about.
fn seen(c: &Call, what: &str) -> Result<Vec<Arc<Item>>, No> {
    // Genres of music are not those of films, unless somebody asks for that.
    let q = match what {
        "musicgenres" => c.q.with("includeitemtypes", music::KINDS),
        "genres" if ["includeitemtypes", "parentid"].iter().all(|k| c.q.get(k).is_none()) => c.q.with("excludeitemtypes", music::KINDS),
        _ => c.q.clone(),
    };
    // Its own words are about the names, not about the items.
    let l = found(&q.without(&["searchterm", "sortby", "sortorder", "namestartswith", "ids", "isfavorite", "filters", "persontypes"]).with("recursive", "true"), &c.x, &c.may, &c.places)?;
    Ok(l.into_iter().map(|n| c.x.at(n).clone()).collect())
}

/// `/Genres`, `/Studios`, `/Persons`, `/Years`.
pub fn list(c: &Call, what: &str) -> Result<Reply, No> {
    let (sort, search) = (what_of(what), c.q.get("searchterm").map(fold));
    // The same name in big and small letters is one.
    let mut l: BTreeMap<String, String> = BTreeMap::new();
    for i in seen(c, what)? {
        let f = &i.facts;
        let mut add = |n: &str| {
            let k = fold(n.trim());
            if !k.is_empty() && search.as_ref().is_none_or(|s| k.contains(s.as_str())) {
                l.entry(k).or_insert_with(|| n.trim().to_string());
            }
        };
        match what {
            "genres" | "musicgenres" => f.genres.iter().for_each(|g| add(g)),
            "studios" => f.studios.iter().for_each(|g| add(g)),
            "persons" => f.people.iter().for_each(|p| add(&p.name)),
            _ => f.year.iter().for_each(|y| add(&y.to_string())),
        }
    }
    let mut l: Vec<String> = l.into_values().collect();
    if c.q.get("sortorder").is_some_and(|s| s.eq_ignore_ascii_case("descending")) {
        l.reverse();
    }
    let all = l.len();
    let l = l.into_iter().skip(c.q.size("startindex").unwrap_or(0)).take(c.q.size("limit").unwrap_or(usize::MAX));
    let t = c.teller(false);
    let l: Vec<Value> = l.filter_map(|n| if what == "persons" { t.person(&named("person", &n)) } else { Some(one(c, sort, &n)) }).collect();
    Ok(Reply::Json(json!({"Items": l, "TotalRecordCount": all, "StartIndex": c.q.size("startindex").unwrap_or(0)})))
}
fn what_of(what: &str) -> &'static str {
    match what {
        "genres" => "Genre",
        "musicgenres" => "MusicGenre",
        "studios" => "Studio",
        "persons" => "Person",
        _ => "Year",
    }
}
fn one(c: &Call, sort: &str, name: &str) -> Value {
    json!({"Name": name, "ServerId": server(c.home), "Id": named(if sort == "MusicGenre" { "genre".into() } else { sort.to_lowercase() }.as_str(), name), "Type": sort, "MediaType": "Unknown", "IsFolder": true, "LocationType": "FileSystem", "ImageTags": {}, "BackdropImageTags": [], "ImageBlurHashes": {}})
}
/// `/Genres/<name>` and the like.
pub fn by_name(c: &Call, what: &str, name: &str) -> Result<Reply, No> {
    let name = super::ask::plain(name);
    if what == "persons" {
        return c.one(&named("person", &name));
    }
    Ok(Reply::Json(one(c, what_of(what), &name)))
}

/// What there is to filter by.
pub fn filters(c: &Call, new: bool) -> Result<Reply, No> {
    let (mut genres, mut tags, mut ages, mut years, mut heard, mut read) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new(), BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
    for i in seen(c, "")? {
        let f = &i.facts;
        genres.extend(f.genres.iter().cloned());
        tags.extend(f.tags.iter().cloned());
        ages.extend(f.age.clone());
        years.extend(f.year);
        for s in c.may.cut(&c.x, &i).files.iter().flat_map(|f| &f.inside.streams).filter(|s| !s.language.is_empty()) {
            match s.what {
                lectusplay_library::convert::What::Audio => drop(heard.insert(s.language.clone())),
                lectusplay_library::convert::What::Subtitle => drop(read.insert(s.language.clone())),
                _ => {}
            }
        }
    }
    let pairs = |l: BTreeSet<String>| l.into_iter().map(|n| json!({"Name": n.to_uppercase(), "Value": n})).collect::<Vec<_>>();
    Ok(Reply::Json(if new {
        json!({"Genres": genres.iter().map(|g| json!({"Name": g, "Id": named("genre", g)})).collect::<Vec<_>>(), "Tags": tags, "AudioLanguages": pairs(heard), "SubtitleLanguages": pairs(read)})
    } else {
        json!({"Genres": genres, "Tags": tags, "OfficialRatings": ages, "Years": years})
    }))
}

pub fn counts(c: &Call) -> Reply {
    let mut n: HashMap<&str, u64> = HashMap::new();
    for i in c.x.shelf.items.iter().filter(|i| c.may.sees(&c.x, i)) {
        *n.entry(kind(i)).or_default() += 1;
    }
    let of = |k: &str| n.get(k).copied().unwrap_or(0);
    Reply::Json(
        json!({"MovieCount": of("Movie"), "SeriesCount": of("Series"), "EpisodeCount": of("Episode"), "ArtistCount": of("MusicArtist"), "ProgramCount": 0, "TrailerCount": 0, "SongCount": of("Audio"), "AlbumCount": of("MusicAlbum"), "MusicVideoCount": 0, "BoxSetCount": of("BoxSet"), "BookCount": of("Book"), "ItemCount": n.values().sum::<u64>()}),
    )
}

/// Of the same kind, by how much they share.
pub fn similar(c: &Call, id: &str) -> Result<Reply, No> {
    let i = c.find(id)?;
    let one = |i: &Item| if i.sort == Sort::Video { Sort::Movie } else { i.sort };
    let own: BTreeSet<String> = i.facts.genres.iter().map(|g| fold(g)).collect();
    let people: BTreeSet<&str> = i.facts.people.iter().take(12).map(|p| p.name.as_str()).collect();
    let ours = music::artists(&i).0.first().map(|a| a.id.clone());
    let mut l: Vec<(i64, u32)> = vec![];
    for (n, o) in c.x.shelf.items.iter().enumerate() {
        if o.id == i.id || one(o) != one(&i) {
            continue;
        }
        let genres = o.facts.genres.iter().filter(|g| own.contains(&fold(g))).count() as i64;
        let known = o.facts.people.iter().take(12).filter(|p| people.contains(p.name.as_str())).count() as i64;
        let whose = ours.as_ref().is_some_and(|a| music::artists(o).0.iter().any(|o| o.id == *a)) as i64;
        let known = known + whose;
        if genres + known > 0 && c.may.sees(&c.x, o) {
            let near = i.facts.year.zip(o.facts.year).is_some_and(|(a, b)| a.abs_diff(b) <= 8) as i64;
            l.push((genres * 100 + known * 60 + near * 30 + (o.facts.rating.unwrap_or(0.) * 5.) as i64, n as u32));
        }
    }
    l.sort_by_key(|x| (std::cmp::Reverse(x.0), x.1));
    l.truncate(c.q.size("limit").unwrap_or(20).min(100));
    let l: Vec<u32> = l.into_iter().map(|x| x.1).collect();
    Ok(page(&c.teller(false), &c.q.without(&["limit", "startindex"]), &l))
}

/// What it is in: the season, the show, the folder.
pub fn above(c: &Call, id: &str) -> Result<Reply, No> {
    let i = c.find(id)?;
    let t = c.teller(false);
    let mut l = vec![];
    let mut at = i.clone();
    // Never deeper than this, whatever the shelf says.
    for _ in 0..4 {
        let Some(p) = c.x.shelf.find(&at.parent).cloned().filter(|_| !at.parent.is_empty()) else { break };
        l.push(t.tell(&p));
        at = p;
    }
    if let Ok(Reply::Json(f)) = c.one(&i.folder) {
        l.push(f);
    }
    Ok(Reply::Json(l.into()))
}

/// Something to begin with, for whoever has seen nothing yet.
pub fn suggestions(c: &Call) -> Result<Reply, No> {
    let kinds = c.q.list("type");
    let kinds = if kinds.is_empty() { c.q.list("includeitemtypes") } else { kinds };
    let kinds = if kinds.is_empty() { "Movie,Series".into() } else { kinds.join(",") };
    let q = Q::default().with("includeitemtypes", &kinds).with("recursive", "true").with("sortby", "Random").with("isplayed", "false");
    let l = found(&q, &c.x, &c.may, &c.places)?;
    Ok(page(&c.teller(false), c.q, &l))
}

/// `/Search/Hints`: what is found, in few words.
pub fn hints(c: &Call) -> Result<Reply, No> {
    let q = c.q.with("recursive", "true");
    let l: Vec<u32> = if c.q.get("searchterm").is_some() { found(&q, &c.x, &c.may, &c.places)? } else { vec![] };
    let all = l.len();
    let some = l.into_iter().skip(c.q.size("startindex").unwrap_or(0)).take(c.q.size("limit").unwrap_or(100).min(1000));
    let hint = |n: u32| {
        let i = c.x.at(n);
        let mut o = super::ask::Made::default();
        o.put("ItemId", i.id.as_str())
            .put("Id", i.id.as_str())
            .put("Name", i.name())
            .put("Type", kind(i))
            .put("MediaType", media(i))
            .put("IsFolder", super::item::is_folder(i))
            .put("Artists", music::artists(i).0.iter().map(|a| a.name.as_str()).collect::<Vec<_>>());
        if let Some(a) = music::above(&c.x, i) {
            o.put("Album", a.name()).put("AlbumId", a.id.as_str());
        }
        o.some("AlbumArtist", music::artists(i).1.first().map(|a| a.name.as_str()));
        o.some("ProductionYear", i.facts.year).some("IndexNumber", i.facts.number).some("ParentIndexNumber", i.facts.season).some("RunTimeTicks", Some(ticks(i)).filter(|t| *t > 0));
        o.some("Series", c.x.show(i).map(|s| s.name().to_string())).some("PrimaryImageTag", super::tag_of(c.home, i, Look::Poster, 0));
        if let Some(t) = super::tag_of(c.home, i, Look::Backdrop, 0) {
            o.put("BackdropImageTag", t).put("BackdropImageItemId", i.id.as_str());
        }
        o.done()
    };
    Ok(Reply::Json(json!({"SearchHints": some.map(hint).collect::<Vec<_>>(), "TotalRecordCount": all})))
}

/// Films that belong together, as other apps change them: only for the admin.
pub fn collection(c: &Call, id: Option<&str>) -> Result<Reply, No> {
    let own = |w: String| No::Said(400, w);
    if !c.me.all {
        return Err((403, "own").into());
    }
    let l = c.stock.library().ok_or((404, "path"))?;
    let mut ids = vec![];
    for i in c.q.list("ids").iter().take(5000) {
        ids.push(c.find(i)?.id.clone());
    }
    let Some(id) = id else {
        let name = c.q.get("name").ok_or((400, "name"))?;
        return Ok(Reply::Json(json!({"Id": l.set_collection(None, Some(name), Some(ids), None).map_err(own)?})));
    };
    let i = c.find(id)?;
    let mut all = i.members.clone();
    all.retain(|m| !ids.contains(m));
    if c.a.method != "DELETE" {
        all.extend(ids);
    }
    l.set_collection(Some(&i.id), None, Some(all), None).map_err(own)?;
    Ok(Reply::Done)
}
