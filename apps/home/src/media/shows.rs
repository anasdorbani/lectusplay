//! Seasons and episodes.

use super::ask;
use super::query::{inside, page};
use super::who::folders;
use super::{Call, No, Reply};
use lectusplay_library::Item;
use lectusplay_library::know::Sort;

/// Specials come last, as nobody begins with them.
fn place(i: &Item) -> (bool, i32, i32) {
    let s = i.facts.season.unwrap_or(1);
    (s == 0, s, i.facts.number.unwrap_or(0))
}

fn show(c: &Call, id: &str) -> Result<std::sync::Arc<Item>, No> {
    // Its old name is a word, which may have capital letters or signs in it.
    let named = c.x.shelf.find(&ask::plain(id)).filter(|i| c.may.sees(&c.x, i)).cloned();
    named.map_or_else(|| c.find(id), Ok).ok().filter(|i| i.sort == Sort::Show).ok_or(No::Why(404, "item"))
}
fn within(c: &Call, i: &Item, sort: Sort) -> Vec<u32> {
    let mut l: Vec<u32> = inside(&c.x, i, true).into_iter().filter(|n| c.x.at(*n).sort == sort && c.may.sees(&c.x, c.x.at(*n))).collect();
    l.sort_by_key(|n| place(c.x.at(*n)));
    l.dedup();
    l
}

pub fn seasons(c: &Call, id: &str) -> Result<Reply, No> {
    let s = show(c, id)?;
    let mut l = within(c, &s, Sort::Season);
    if let Some(special) = c.q.yes("isspecialseason") {
        l.retain(|n| (c.x.at(*n).facts.season == Some(0)) == special);
    }
    Ok(page(&c.teller(false), c.q, &l))
}

pub fn episodes(c: &Call, id: &str) -> Result<Reply, No> {
    let q = c.q;
    let s = show(c, id)?;
    let mut l = match q.get("seasonid") {
        Some(id) => {
            let i = c.find(id)?;
            // Of an episode without a season it is the show.
            within(c, &i, Sort::Episode)
        }
        None => within(c, &s, Sort::Episode),
    };
    if let Some(n) = q.int("season") {
        l.retain(|e| c.x.at(*e).facts.season.unwrap_or(1) as i64 == n);
    }
    let at = |id: &str| c.x.place(&ask::id(id)).and_then(|n| l.iter().position(|e| *e == n));
    if let Some(id) = q.get("startitemid") {
        l = at(id).map_or(vec![], |n| l[n..].to_vec());
    } else if let Some(id) = q.get("adjacentto") {
        l = at(id).map_or(vec![], |n| l[n.saturating_sub(1)..(n + 2).min(l.len())].to_vec());
    }
    if q.yes("ismissing") == Some(true) {
        l.clear();
    }
    Ok(page(&c.teller(false), q, &l))
}

/// Nothing that was finished longer ago comes back in "Next up".
const YEAR: i64 = 366 * 86_400_000;

/// What was begun, the last one first.
pub fn resume(c: &Call) -> Result<Reply, No> {
    let kinds = c.q.small("includeitemtypes");
    let media = c.q.small("mediatypes");
    let within = match c.q.get("parentid").map(ask::id) {
        Some(p) => Some(c.folder(&p)?),
        None => None,
    };
    let mut l: Vec<(i64, u32)> = c.places.seen.iter().filter_map(|(id, p)| Some((p.when, c.x.place(id)?))).collect();
    l.sort_by_key(|x| std::cmp::Reverse(*x));
    let fits = |n: &u32| {
        let i = c.x.at(*n);
        let of = |l: &[String], k: &str| l.is_empty() || l.iter().any(|x| x.eq_ignore_ascii_case(k));
        c.places.begun(i) && of(&kinds, super::item::kind(i)) && of(&media, super::item::media(i)) && within.as_ref().is_none_or(|f| folders(&c.x, i).contains(&f.as_str())) && c.may.sees(&c.x, i)
    };
    let l: Vec<u32> = l.into_iter().map(|x| x.1).filter(fits).collect();
    Ok(page(&c.teller(false), c.q, &l))
}

/// The episode after the furthest one that was seen, of every show somebody follows.
pub fn next_up(c: &Call) -> Result<Reply, No> {
    let from = c.q.get("nextupdatecutoff").and_then(ask::when).unwrap_or(0).max(crate::keep::now() - YEAR);
    let one = match c.q.get("seriesid") {
        Some(id) => Some(show(c, id)?),
        None => None,
    };
    let within = match c.q.get("parentid") {
        Some(p) => Some(c.folder(p)?),
        None => None,
    };
    let begun_too = c.q.yes("enableresumable").unwrap_or(true);
    let mut shows: Vec<std::sync::Arc<Item>> = vec![];
    match &one {
        Some(s) => shows.push(s.clone()),
        None => {
            let mut had = std::collections::HashSet::new();
            for i in c.places.seen.iter().filter(|x| x.1.done).filter_map(|x| c.x.shelf.find(x.0)) {
                if let Some(s) = c.x.show(i).filter(|s| had.insert(s.id.clone())) {
                    shows.push(s.clone());
                }
            }
        }
    }
    let mut l: Vec<(i64, u32)> = vec![];
    for s in shows.iter().filter(|s| c.may.sees(&c.x, s) && within.as_ref().is_none_or(|f| folders(&c.x, s).contains(&f.as_str()))) {
        // Without the specials: they belong nowhere in the order.
        let all: Vec<u32> = self::within(c, s, Sort::Episode).into_iter().filter(|n| c.x.at(*n).facts.season != Some(0)).collect();
        let place = |n: &u32| c.places.seen.get(&c.x.at(*n).id);
        let last = all.iter().rposition(|n| place(n).is_some_and(|p| p.done));
        let when = last.and_then(|n| place(&all[n])).map_or(0, |p| p.when);
        let next = match last {
            Some(n) if when >= from => all[n + 1..].first(),
            None if one.is_some() && c.q.yes("disablefirstepisode") != Some(true) => all.first(),
            _ => None,
        };
        if let Some(n) = next.filter(|n| begun_too || !c.places.begun(c.x.at(**n))) {
            l.push((when, *n));
        }
    }
    l.sort_by_key(|x| (std::cmp::Reverse(x.0), x.1));
    Ok(page(&c.teller(false), c.q, &l.into_iter().map(|x| x.1).collect::<Vec<_>>()))
}

/// What came last. Several new episodes of one show are that show.
pub fn latest(c: &Call) -> Result<Reply, No> {
    let q = c.q;
    let folder = match q.get("parentid") {
        Some(p) => Some(c.folder(p)?),
        None => None,
    };
    let (kinds, most, together) = (q.small("includeitemtypes"), q.size("limit").unwrap_or(20).min(500), q.yes("groupitems").unwrap_or(true));
    let mut all: Vec<(i64, u32)> = vec![];
    for (n, i) in c.x.shelf.items.iter().enumerate() {
        let plays = matches!(i.sort, Sort::Movie | Sort::Episode | Sort::Video | Sort::Album | Sort::Photo | Sort::Book | Sort::AudioBook);
        let kind = super::item::kind(i);
        // Every podcast has a new one each week: only where somebody looks for them.
        let plays = plays || i.sort == Sort::PodcastEpisode && (folder.is_some() || kinds.iter().any(|k| k == "podcastepisode"));
        let kind = super::podcasts::kind(i).filter(|_| !kinds.iter().any(|k| k == "audiobook")).unwrap_or(kind);
        let asked = kinds.is_empty() || kinds.iter().any(|k| k.eq_ignore_ascii_case(kind) || k == "series" && i.sort == Sort::Episode);
        if plays && asked && folder.as_ref().is_none_or(|f| folders(&c.x, i).contains(&f.as_str())) {
            all.push((i.added, n as u32));
        }
    }
    all.sort_by_key(|x| (std::cmp::Reverse(x.0), x.1));
    let mut had: Vec<(u32, u32, u32)> = vec![]; // what is told, the first episode of it, how many
    for (_, n) in all {
        let i = c.x.at(n);
        if !c.may.sees(&c.x, i) || q.yes("isplayed").is_some_and(|p| p != c.places.done(&c.x, i)) {
            continue;
        }
        let show = c.x.show(i).filter(|_| together).and_then(|s| c.x.place(&s.id)).unwrap_or(n);
        match had.iter().position(|h| h.0 == show) {
            Some(at) => had[at].2 += 1,
            None if had.len() >= most => break,
            None => had.push((show, n, 1)),
        }
    }
    let t = c.teller(false);
    Ok(Reply::Json(had.into_iter().map(|(s, first, n)| t.tell(c.x.at(if n == 1 { first } else { s }))).collect()))
}
