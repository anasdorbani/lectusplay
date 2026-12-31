//! Seasons and episodes.

use super::ask;
use super::query::{inside, page};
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
