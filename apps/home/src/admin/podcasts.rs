//! `/v1/library/podcasts`: which podcasts Home follows. The addresses of feeds may hold a key, so all of this is for admins only, and nothing of it is logged.

use super::said;
use crate::web::No;
use lectusplay_library::{FolderKind, Library};
use serde_json::{Value, json};

pub fn answer(l: &Library, method: &str, rest: &[&str], body: &Value) -> Result<Value, No> {
    let word = |k: &str| body[k].as_str().unwrap_or("").trim();
    match (method, rest) {
        ("GET", []) => Ok(json!({"podcasts": l.podcasts()})),
        ("POST", []) => {
            // Mostly there is only one folder for them.
            let first = || l.folders().into_iter().find(|f| f.kind == FolderKind::Podcasts).map(|f| f.id).unwrap_or_default();
            let folder = Some(word("folder")).filter(|f| !f.is_empty()).map_or_else(first, String::from);
            match (word("url"), word("opml")) {
                ("", "") => Err((400, "bad").into()),
                // What stands in a list was not typed by anybody, so it never leads into the own network.
                ("", opml) => Ok(json!({"new": l.add_podcasts(&folder, opml.as_bytes()).map_err(said)?})),
                (url, _) => Ok(json!({"id": l.add_podcast(&folder, url, true).map_err(said)?})),
            }
        }
        ("PUT", [id]) if !word("url").is_empty() => l.change_podcast(id, word("url"), true).map(|()| json!({})).map_err(said),
        ("DELETE", [id]) => l.remove_podcast(id).map(|()| json!({})).map_err(said),
        _ => Err((404, "path").into()),
    }
}
