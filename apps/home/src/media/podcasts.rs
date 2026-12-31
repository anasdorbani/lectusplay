//! Podcasts for apps: how far an episode is on its way here, and who keeps it (docs/library.md). The admin's part is in admin/podcasts.rs.

use super::ask::Made;
use super::query::page;
use super::{Call, No, Reply, ask};
use crate::web::care::guests::MARK as GUEST;
use lectusplay_library::know::Sort;
use lectusplay_library::{Fetch, Item, Library};
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// So long an app that knows nothing of fetching waits for an episode to play.
const PATIENCE: Duration = Duration::from_secs(20);

/// What LectusPlay calls it; other apps know them as folders and audiobooks.
pub fn kind(i: &Item) -> Option<&'static str> {
    match i.sort {
        Sort::Podcast => Some("Podcast"),
        Sort::PodcastEpisode => Some("PodcastEpisode"),
        _ => None,
    }
}
pub fn tell(o: &mut Made, i: &Item) {
    o.some("LectusKind", kind(i));
    if i.sort == Sort::PodcastEpisode {
        let name = i.more.as_ref().map_or("", |m| &m.album);
        o.word("SeriesName", name).word("Album", name).put("SeriesId", i.parent.as_str()).put("LectusHere", !i.files.is_empty());
        o.some("IndexNumber", i.facts.number).some("ParentIndexNumber", i.facts.season);
    }
}

fn library(c: &Call) -> Result<Arc<Library>, No> {
    c.stock.library().ok_or(No::Why(404, "path"))
}
/// An episode that they may see, also one that was not fetched yet.
fn episode(c: &Call, id: &str) -> Result<Arc<Item>, No> {
    c.find(id).ok().filter(|i| i.sort == Sort::PodcastEpisode).ok_or(No::Why(404, "item"))
}
fn how(f: Fetch) -> Value {
    match f {
        Fetch::No => json!({"State": "no"}),
        Fetch::Waits => json!({"State": "waits"}),
        Fetch::Comes { done, of } => json!({"State": "comes", "Done": done, "Of": of}),
        Fetch::Here => json!({"State": "here"}),
        Fetch::Failed(why) => json!({"State": "failed", "Why": why}),
    }
}

/// `/Audio/<id>/Fetch`: GET says how far it is, POST wants it now. An app does that each time an episode begins.
pub fn fetch(c: &Call, id: &str, now: bool) -> Result<Reply, No> {
    let (l, i) = (library(c)?, episode(c, id)?);
    Ok(Reply::Json(how(if now { l.fetch_episode(&i.id).map_err(|w| No::Said(409, w))? } else { l.episode(&i.id) })))
}
/// `/Audio/<id>/Keep`: for the person that is named, and nobody else.
pub fn keep(c: &Call, id: &str, on: bool) -> Result<Reply, No> {
    let (l, i) = (library(c)?, episode(c, id)?);
    if c.who.is_empty() || c.who.starts_with(GUEST) {
        return Err((403, "own").into());
    }
    l.keep_episode(&i.id, &c.who, on).map_err(|w| No::Said(409, w))?;
    Ok(Reply::Json(json!({"Kept": on})))
}
/// `/Podcasts/Kept`: what this person keeps, the newest first.
pub fn kept(c: &Call) -> Result<Reply, No> {
    let mut l: Vec<u32> = if c.who.is_empty() { vec![] } else { library(c)?.kept(&c.who).iter().filter_map(|id| c.x.place(id)).filter(|n| c.may.sees(&c.x, c.x.at(*n))).collect() };
    l.sort_by_key(|n| std::cmp::Reverse(c.x.at(*n).added));
    Ok(page(&c.teller(false), c.q, &l))
}

/// The item when somebody wants to play it. An episode that is not here yet is fetched, and waited for a little: apps made for Jellyfin know nothing of that.
pub fn ready(c: &Call, i: Arc<Item>) -> Arc<Item> {
    let Some(l) = c.stock.library().filter(|_| i.sort == Sort::PodcastEpisode) else { return i };
    let end = Instant::now() + PATIENCE;
    let mut f = l.fetch_episode(&i.id);
    while matches!(f, Ok(Fetch::Waits | Fetch::Comes { .. })) && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(100));
        f = Ok(l.episode(&i.id));
    }
    super::find(&c.stock.now(), &c.may, &ask::id(&i.id)).unwrap_or(i)
}
