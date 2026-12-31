//! `/v1/downloads`: films to take along, made smaller when somebody wants that (docs/library.md). The work is in `convert::Loads`; here is who may have what.

use super::ask::{self, Q, word};
use super::play::which;
use super::who::{May, Me};
use super::{Ask, Home, No, Reply, convert, item, later, parts, profile, shots};
use lectusplay_library::convert::{Load, Loads, Order, offers};
use serde_json::{Value, json};
use std::sync::Arc;

/// `path` is what stands behind "/v1/downloads". Only for devices that joined, each for itself.
pub fn answer(home: &Home, a: &Ask, path: &str) -> Result<Reply, No> {
    let q = Q::of(&a.query);
    let me = Me::of(home, a, &q).filter(|m| !m.device.is_empty() && m.app.is_empty()).ok_or((401, "token"))?;
    let may = May::of(home, &me.named(home, &q)?);
    let v = home.library.get().ok_or((404, "path"))?.convert()?;
    let all = v.loads.get().ok_or((404, "path"))?;
    let sizes = || -> Result<Order, No> {
        let b: Value = serde_json::from_slice(&a.body).map_err(|_| (400, "bad"))?;
        order(home, &may, &b)
    };
    let p: Vec<&str> = path.split('/').filter(|x| !x.is_empty()).collect();
    let get = matches!(a.method.as_str(), "GET" | "HEAD");
    Ok(match (p.as_slice(), a.method.as_str()) {
        ([], "GET" | "HEAD") => Reply::Json(json!({"list": all.of(&me.device).into_iter().filter(|l| still(home, &may, l)).collect::<Vec<_>>()})),
        (["sizes"], "POST") => Reply::Json(json!({"sizes": offers(&sizes()?, &v.all.settings())})),
        ([], "POST") => Reply::Json(json!(all.ask(&me.device, sizes()?).map_err(|w| No::Said(400, w))?)),
        ([id, "file"], _) if get => {
            let path = mine(home, all, &me, &may, id).and_then(|_| all.file(&me.device, id)).ok_or((404, "file"))?;
            Reply::File { path, sort: "video/mp4".into(), more: String::new(), tag: Some(id.to_string()) }
        }
        ([id, "had"], "POST") => {
            all.had(&me.device, id);
            Reply::Json(json!({}))
        }
        ([id], "DELETE") => {
            all.stop_one(&me.device, id);
            Reply::Json(json!({}))
        }
        _ => return Err((404, "path").into()),
    })
}

fn mine(home: &Home, all: &Loads, me: &Me, may: &May, id: &str) -> Option<Load> {
    all.of(&me.device).into_iter().find(|l| l.id == id && still(home, may, l))
}
/// Whether they may still see that film: limits change. One that is gone from the library stays for who asked for it.
fn still(home: &Home, may: &May, l: &Load) -> bool {
    let Some(x) = home.library.get().map(|s| s.now()) else { return false };
    x.shelf.find(&l.key).is_none_or(|i| may.sees(&x, i) && may.cut(&x, i).files.iter().any(|f| f.id == l.key || parts::each(f).iter().any(|p| p.id == l.key)))
}

fn order(home: &Home, may: &May, b: &Value) -> Result<Order, No> {
    let x = home.library.get().ok_or((404, "path"))?.now();
    let id = ask::id(word(b, "item"));
    let i = x.shelf.find(&id).filter(|i| may.sees(&x, i)).ok_or((404, "item"))?;
    let i = may.cut(&x, i);
    let i = shots::spread(&i).unwrap_or_else(|| i.into_owned());
    let f = &which(&i, &id, Some(word(b, "file")).filter(|f| !f.is_empty()))?;
    let index = |k: &str| ask::int(b, k).and_then(|n| u32::try_from(n).ok());
    // Half a film must not look like a whole one on the way.
    if parts::several(f) {
        return Err((409, "parts").into());
    }
    Ok(Order {
        film: later::film(&x.shelf, &i, f).ok_or((404, "file"))?,
        can: profile::can(ask::field(b, "profile"), item::media(&i) == "Audio"),
        size: if b["size"].is_null() { Default::default() } else { serde_json::from_value(b["size"].clone()).map_err(|_| (400, "size"))? },
        sound: index("sound"),
        subtitle: index("subtitle").and_then(|n| convert::sub(&x, &i, f, n)),
    })
}

/// A device that is no longer in the household wants nothing any more.
pub fn gone(home: &Home, device: &str) {
    let loads: Option<&Arc<Loads>> = home.library.get().and_then(|s| s.convert().ok()).and_then(|v| v.loads.get());
    if let Some(all) = loads {
        all.of(device).iter().for_each(|l| all.stop_one(device, &l.id));
    }
}
