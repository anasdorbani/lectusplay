//! Playing: which files there are, and the files themselves as they are.

use super::ask::{self, field, safe, word};
use super::source::{beside_from, end_of, source};
use super::{Call, No, Reply, item};
use crate::films::sort_of;
use lectusplay_library::{File, Item};
use serde_json::{Value, json};

/// The file that is meant: the source that was named, or the one whose number the item was asked with, or the best.
fn which<'a>(i: &'a Item, id: &str, wanted: Option<&str>) -> Result<&'a File, No> {
    let by = |w: &str| i.files.iter().find(|f| w.len() >= 16 && f.id.starts_with(w));
    let named = match wanted.map(ask::id) {
        // Many apps name the item itself.
        Some(w) if w != i.id && !i.id.starts_with(&w) => Some(by(&w).ok_or((404, "file"))?),
        _ => None,
    };
    named.or_else(|| by(&ask::id(id))).or(i.files.first()).ok_or(No::Why(404, "file"))
}

pub fn info(c: &Call, id: &str, token: &str) -> Result<Reply, No> {
    let i = c.find(id)?;
    let body: Value = serde_json::from_slice(&c.a.body).unwrap_or(Value::Null);
    let wanted = Some(word(&body, "MediaSourceId")).filter(|w| !w.is_empty()).or(c.q.get("mediasourceid"));
    // Without a word about it, all of them, the one that was asked with first.
    let first = which(&i, id, wanted)?;
    let mut l = vec![first];
    if wanted.is_none() {
        l.extend(i.files.iter().filter(|f| f.id != first.id));
    }
    let mut l: Vec<Value> = l.into_iter().map(|f| source(&i, f)).collect();
    // Subtitles are fetched by players that send no token.
    for s in l.iter_mut().filter_map(|s| s["MediaStreams"].as_array_mut()).flatten() {
        if let Some(u) = field(s, "DeliveryUrl").as_str().map(|u| format!("{u}?ApiKey={}", safe(token))) {
            s["DeliveryUrl"] = u.into();
        }
    }
    Ok(Reply::Json(json!({"MediaSources": l, "PlaySessionId": crate::keep::hex(&crate::keep::random::<16>())})))
}

pub fn stream(c: &Call, id: &str) -> Result<Reply, No> {
    let i = c.find(id)?;
    let f = which(&i, id, c.q.get("mediasourceid"))?;
    let path = c.x.shelf.path(&i, f).ok_or((404, "file"))?;
    Ok(Reply::File { path, sort: sort_of(&end_of(&f.way)).into(), more: "Cache-Control: no-store\r\n".into(), tag: None })
}

/// Subtitles that lie beside a file, as they are.
pub fn words(c: &Call, id: &str, source: &str, n: &str) -> Result<Reply, No> {
    let i = c.find(id)?;
    let f = which(&i, id, Some(source))?;
    let no = No::Why(404, "subtitles");
    let n = n.parse::<u32>().ok().and_then(|n| n.checked_sub(beside_from(f)));
    let Some(b) = n.and_then(|n| f.beside.get(n as usize)).filter(|b| !b.sound && !b.way.starts_with("data:")) else { return Err(no) };
    let at = File { way: b.way.clone(), ..File::default() };
    let path = c.x.shelf.path(&i, &at).ok_or(no)?;
    Ok(Reply::File { path, sort: sort_of(&end_of(&b.way)).into(), more: "Cache-Control: no-store\r\n".into(), tag: None })
}

/// Where the intro and the credits are.
pub fn parts(c: &Call, id: &str) -> Result<Reply, No> {
    let i = c.find(id)?;
    let f = which(&i, id, None)?;
    let l = f.marks.iter().filter(|m| m.to > m.from).filter_map(|m| {
        let kind = item::part(m)?;
        let id = super::named("part", &format!("{} {kind} {}", f.id, m.from));
        Some(json!({"Id": id, "ItemId": i.id, "Type": kind, "StartTicks": m.from.min(1 << 40) * 10_000, "EndTicks": m.to.min(1 << 40) * 10_000}))
    });
    let only = c.q.small("includesegmenttypes");
    let l: Vec<Value> = l.filter(|p| only.is_empty() || only.iter().any(|o| p["Type"].as_str().is_some_and(|t| t.eq_ignore_ascii_case(o)))).collect();
    Ok(Reply::Json(json!({"TotalRecordCount": l.len(), "Items": l, "StartIndex": 0})))
}
