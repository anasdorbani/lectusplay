//! What goes with a title: the music of its page, a short film before it, and subtitles somebody brings (docs/library.md).

use super::ask::{word, yes};
use super::source::beside_from;
use super::{Call, No, Reply, play};
use crate::web::admin::from_base64;
use crate::web::care::guests::MARK as GUEST;
use crate::web::watch::limit;
use lectusplay_library::Item;
use lectusplay_library::convert::What;
use serde_json::{Value, json};

/// A theme that is only music.
pub fn is_music(i: &Item) -> bool {
    let has = |w: What| i.files.iter().any(|f| f.inside.of(w).next().is_some());
    i.extra == "theme" && has(What::Audio) && !has(What::Video)
}

/// `/Items/<id>/ThemeMedia`, `ThemeSongs` and `ThemeVideos`: nothing while that is switched off.
pub fn themes(c: &Call, id: &str, which: &str) -> Result<Reply, No> {
    let i = c.find(id)?;
    let (l, t) = (c.stock.library().map(|l| l.themes(&i.id)).unwrap_or_default(), c.teller(false));
    let of = |music: bool| {
        let l: Vec<Value> = l.iter().filter(|e| is_music(e) == music && c.may.sees(&c.x, e)).map(|e| t.tell(e)).collect();
        json!({"TotalRecordCount": l.len(), "Items": l, "StartIndex": 0, "OwnerId": i.id})
    };
    let none = json!({"Items": [], "TotalRecordCount": 0, "StartIndex": 0, "OwnerId": i.id});
    Ok(Reply::Json(match which {
        "themesongs" => of(true),
        "themevideos" => of(false),
        _ => json!({"ThemeVideosResult": of(false), "ThemeSongsResult": of(true), "SoundtrackSongsResult": none}),
    }))
}

/// `/Items/<id>/Intros`: the short film before a film, another one each time.
pub fn intros(c: &Call, id: &str) -> Result<Reply, No> {
    let i = c.find(id)?;
    let l: Vec<Value> = c.stock.library().and_then(|l| l.before(&i.id, |i| c.may.sees(&c.x, i))).map(|i| c.teller(false).tell(&i)).into_iter().collect();
    Ok(Reply::Json(json!({"TotalRecordCount": l.len(), "Items": l, "StartIndex": 0})))
}

/// Everybody of the household but those with limits: it is there for all then.
fn may_bring(c: &Call) -> Result<(), No> {
    if c.who.is_empty() || c.who.starts_with(GUEST) || !limit(&c.home.keep, &c.who).0.is_empty() { Err((403, "own").into()) } else { Ok(()) }
}
/// `POST /Videos/<id>/Subtitles`, with the text as base64 in `Data`. `mediaSourceId` names the version.
pub fn bring(c: &Call, id: &str) -> Result<Reply, No> {
    may_bring(c)?;
    let (i, b) = (c.find(id)?, c.body()?);
    let f = play::which(&i, id, c.q.get("mediasourceid"))?;
    let data = from_base64(word(&b, "Data")).filter(|d| !d.is_empty()).ok_or((400, "bad"))?;
    let title = match (word(&b, "Name"), yes(&b, "IsForced")) {
        ("", Some(true)) => "Forced",
        (n, _) => n,
    };
    let l = c.stock.library().ok_or((404, "path"))?;
    l.bring_words(&i.id, &f.id, word(&b, "Language"), title, &data).map_err(|w| No::Said(400, w))?;
    Ok(Reply::Done)
}
/// `DELETE /Videos/<id>/Subtitles/<number>`: only those that somebody brought.
pub fn drop(c: &Call, id: &str, n: &str) -> Result<Reply, No> {
    may_bring(c)?;
    let i = c.find(id)?;
    let f = play::which(&i, id, c.q.get("mediasourceid"))?;
    let n = n.parse::<u32>().ok().and_then(|n| n.checked_sub(beside_from(&f)));
    let b = n.and_then(|n| f.beside.get(n as usize)).filter(|b| b.way.starts_with("data:")).ok_or((404, "subtitles"))?;
    let l = c.stock.library().ok_or((404, "path"))?;
    l.drop_words(&i.id, &f.id, &b.way).map_err(|w| No::Said(400, w))?;
    Ok(Reply::Done)
}
