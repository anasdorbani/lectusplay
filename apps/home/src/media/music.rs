//! Music: what a song, an album and an artist say beside what every item says, and the questions only players of music ask.

use super::ask::{self, Made, TICKS, plain};
use super::item::{tag_of, ticks};
use super::names;
use super::query::{found, inside, page};
use super::shelf::{Index, fold, named};
use super::who::May;
use super::{Call, Home, No, Reply, later};
use lectusplay_library::convert::together;
use lectusplay_library::know::{Look, Sort};
use lectusplay_library::{Item, Named};
use serde_json::{Value, json};
use std::cmp::Reverse;
use std::collections::HashSet;
use std::hash::{Hash, Hasher};

pub const KINDS: &str = "MusicArtist,MusicAlbum,Audio";
/// A mix has so many songs when nobody says how many.
const MIX: usize = 200;
/// More songs have only boxes that hold everything, and nobody hears those as one.
const BOX: usize = 300;

/// Whose song or album it is: all who play in it, and those the album is by.
pub fn artists(i: &Item) -> (&[Named], &[Named]) {
    i.more.as_ref().map_or((&[], &[]), |m| (&m.artists, &m.album_artists))
}
fn pairs(l: &[Named]) -> Vec<Value> {
    l.iter().map(|a| json!({"Name": a.name, "Id": a.id})).collect()
}

pub fn tell(home: &Home, x: &Index, may: &May, o: &mut Made, i: &Item) {
    if !matches!(i.sort, Sort::Song | Sort::Album) {
        return;
    }
    let (all, album) = artists(i);
    let first = album.first().or(all.first());
    o.put("Artists", all.iter().map(|a| a.name.as_str()).collect::<Vec<_>>()).put("ArtistItems", pairs(all)).put("AlbumArtists", pairs(album));
    o.some("AlbumArtist", first.map(|a| a.name.as_str()));
    let gain = |g: Option<f32>| g.filter(|g| g.is_finite()).map(|g| (g as f64 * 100.).round() / 100.);
    o.some("NormalizationGain", if i.sort == Sort::Album { gain(album_gain(home, x, i)) } else { gain(later::gain(home, i)) });
    if i.sort == Sort::Album {
        let long: i64 = x.shelf.within(&i.id).filter(|s| s.sort == Sort::Song && may.sees(x, s)).map(|s| ticks(s)).sum();
        o.some("RunTimeTicks", Some(long).filter(|t| *t > 0)).some("CumulativeRunTimeTicks", Some(long).filter(|t| *t > 0));
        return;
    }
    let more = i.more.as_deref();
    o.some("AlbumNormalizationGain", gain(more.and_then(|m| m.album_gain).or_else(|| album_gain(home, x, above(x, i)?)))).put("HasLyrics", more.is_some_and(|m| m.words));
    o.some("IndexNumber", i.facts.number).some("ParentIndexNumber", i.facts.season).word("Album", more.map_or("", |m| &m.album));
    if let Some(a) = above(x, i) {
        let a = may.cut(x, a);
        o.put("Album", a.name()).put("AlbumId", a.id.as_str()).some("AlbumPrimaryImageTag", tag_of(home, &a, Look::Poster, 0));
    }
}
/// What the album says, or what its songs say together when all of them are known.
fn album_gain(home: &Home, x: &Index, album: &Item) -> Option<f32> {
    if let Some(g) = album.more.as_ref().and_then(|m| m.gain) {
        return Some(g);
    }
    let l: Vec<&Item> = x.shelf.within(&album.id).filter(|s| s.sort == Sort::Song).map(|s| &**s).take(BOX + 1).collect();
    if l.len() > BOX {
        return None;
    }
    together(&l.iter().map(|s| Some((s.files.first()?.inside.ms, later::gain(home, s)?))).collect::<Option<Vec<_>>>()?)
}
/// The album of a song.
pub fn above<'a>(x: &'a Index, i: &Item) -> Option<&'a Item> {
    if i.parent.is_empty() || i.sort != Sort::Song { None } else { x.shelf.find(&i.parent).map(|a| &**a).filter(|a| a.sort == Sort::Album) }
}

/// `/Artists`: all of them, or only those that have an album.
pub fn list(c: &Call, album: bool) -> Result<Reply, No> {
    let q = c.q.with("includeitemtypes", "MusicArtist").with("recursive", "true");
    let mut l = found(&q, &c.x, &c.may, &c.places)?;
    if album {
        let by = c.x.albums();
        l.retain(|n| by.get(&c.x.at(*n).id).is_some_and(|l| l.iter().any(|a| c.may.sees(&c.x, c.x.at(*a)))));
    }
    Ok(page(&c.teller(false), c.q, &l))
}
/// `/Artists/<name>`
pub fn by_name(c: &Call, name: &str) -> Result<Reply, No> {
    let name = fold(plain(name).trim());
    let i = c.x.shelf.items.iter().find(|i| i.sort == Sort::Artist && fold(i.name()) == name && c.may.sees(&c.x, i)).ok_or((404, "item"))?;
    c.one(&i.id)
}

/// The words of a song; those with times can be followed.
pub fn words(c: &Call, id: &str) -> Result<Reply, No> {
    let i = c.find(id)?;
    let w = c.stock.library().and_then(|l| l.words(&i.id)).ok_or((404, "words"))?;
    let lines = w.lines.iter().map(|l| if w.timed { json!({"Text": l.text, "Start": l.ms.min(1 << 40) as i64 * (TICKS / 1000)}) } else { json!({"Text": l.text}) });
    let mut about = Made::default();
    about.put("Title", i.name()).put("IsSynced", w.timed).some("Artist", artists(&i).0.first().map(|a| a.name.as_str())).word("Album", i.more.as_ref().map_or("", |m| &m.album));
    Ok(Reply::Json(json!({"Metadata": about.done(), "Lyrics": lines.collect::<Vec<_>>()})))
}

/// `/Items/<id>/InstantMix`: songs that go with a song, an album, an artist or a playlist. The song itself comes first, the others another way each hour.
pub fn mix(c: &Call, id: &str) -> Result<Reply, No> {
    let from: Vec<u32> = match c.find(id) {
        Ok(i) if i.sort == Sort::Song => c.x.place(&i.id).into_iter().collect(),
        Ok(i) => inside(&c.x, &i, true),
        Err(e) => match super::playlists::places(c, id) {
            Ok(l) => l,
            // A genre has a number, too.
            Err(_) => return genre(c, id).map_err(|_| e),
        },
    };
    let from: Vec<u32> = from.into_iter().filter(|n| c.x.at(*n).sort == Sort::Song && c.may.sees(&c.x, c.x.at(*n))).collect();
    let (mut who, mut genres) = (HashSet::new(), HashSet::new());
    for s in from.iter().map(|n| c.x.at(*n)) {
        let (a, b) = artists(s);
        who.extend(a.iter().chain(b).map(|a| a.id.clone()));
        genres.extend(s.facts.genres.iter().map(|g| fold(g)));
    }
    Ok(mixed(c, from.first().copied().filter(|_| from.len() == 1), &who, &genres))
}
/// `/MusicGenres/<name>/InstantMix`, or a genre by its number.
pub fn genre(c: &Call, name: &str) -> Result<Reply, No> {
    let (name, id) = (fold(plain(name).trim()), ask::id(name));
    let known = |g: &&String| fold(g) == name || named("genre", g) == id;
    let g = c.x.shelf.items.iter().filter(|i| i.sort == Sort::Song && c.may.sees(&c.x, i)).find_map(|i| i.facts.genres.iter().find(known)).ok_or((404, "item"))?;
    Ok(mixed(c, None, &HashSet::new(), &[fold(g)].into()))
}
fn mixed(c: &Call, first: Option<u32>, who: &HashSet<String>, genres: &HashSet<String>) -> Reply {
    let hour = crate::keep::now() / 3_600_000;
    let mut l: Vec<(Reverse<u64>, u32)> = vec![];
    for (n, i) in c.x.shelf.items.iter().enumerate().filter(|(n, i)| i.sort == Sort::Song && Some(*n as u32) != first && c.may.sees(&c.x, i)) {
        let (a, b) = artists(i);
        let near = a.iter().chain(b).any(|a| who.contains(&a.id)) as u64 * 2 + i.facts.genres.iter().filter(|g| genres.contains(&fold(g))).count().min(3) as u64 * 2;
        if near > 0 {
            let mut h = std::hash::DefaultHasher::new();
            (&i.id, hour).hash(&mut h);
            // Chance counts as much as what they have in common.
            l.push((Reverse(near * 1000 + h.finish() % 4000), n as u32));
        }
    }
    l.sort_unstable();
    let l: Vec<u32> = first.into_iter().chain(l.into_iter().map(|x| x.1)).take(c.q.size("limit").unwrap_or(MIX).min(1000)).collect();
    page(&c.teller(false), &c.q.without(&["limit", "startindex"]), &l)
}

/// `/MusicGenres`: only what is in music.
pub fn genres(c: &Call) -> Result<Reply, No> {
    names::list(c, "musicgenres")
}
