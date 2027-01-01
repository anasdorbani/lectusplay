//! `/v1/library` and `/v1/converter`: what the admin does with the library (docs/library.md). A device asks it over HTTP, a browser over its line; both end here, and here it is decided whether they may.

mod item;
mod moving;
mod podcasts;

use super::{Home, No};
use lectusplay_library::know::Look;
use lectusplay_library::{FolderKind, Library};
pub(super) use moving::Moves;
use serde_json::{Value, json};
use std::sync::Arc;

/// Working away from home (docs/home.md). It is there without a library, too.
fn away(home: &Home, method: &str, query: &str, body: &Value) -> Result<Value, No> {
    match method {
        "GET" => {}
        "PUT" => {
            let own = crate::records::Json::read(&body["own"].to_string()).ok_or((400, "bad"))?;
            home.away.set(&home.keep, &own).map_err(|w| No::Why(if w == "disk" { 500 } else { 400 }, w))?;
        }
        _ => return Err((404, "path").into()),
    }
    let said = home.away.stands(&home.keep, super::media::Q::of(query).get("tailscale").unwrap_or(""));
    serde_json::from_str(&said.text()).map_err(|_| (500, "bad").into())
}

/// `path` may have a "?" with more behind it.
pub(super) fn answer(home: &Home, admin: bool, by: &str, method: &str, path: &str, body: &Value) -> Result<Value, No> {
    if !admin {
        return Err((403, "own").into());
    }
    let (path, query) = path.split_once('?').unwrap_or((path, ""));
    if path == "/v1/away" {
        return away(home, method, query, body);
    }
    if let Some(rest) = path.strip_prefix("/v1/care").filter(|r| r.is_empty() || r.starts_with('/')) {
        return super::care::answer(home, admin, by, method, rest, query, body);
    }
    if let Some(rest) = path.strip_prefix("/v1/plugins").filter(|r| r.is_empty() || r.starts_with('/')) {
        return home.care.plugins.answer(home, method, &rest.split('/').filter(|x| !x.is_empty()).collect::<Vec<_>>(), body);
    }
    let stock = home.library.get().ok_or((404, "path"))?;
    if let Some(rest) = path.strip_prefix("/v1/converter") {
        let v = stock.convert()?;
        match (method, rest) {
            ("GET", "") => {}
            ("PUT", "") => v.set(body)?,
            ("POST", "/test") => v.test(),
            ("POST", "/get") => v.get(),
            _ => return Err((404, "path").into()),
        }
        return Ok(v.state());
    }
    if let Some(rest) = path.strip_prefix("/v1/moving").filter(|r| r.is_empty() || r.starts_with('/')) {
        return home.moves.get().ok_or((404, "path"))?.answer(method, rest, body);
    }
    let l = stock.library().ok_or((404, "path"))?;
    let q = super::media::Q::of(query);
    let p: Vec<&str> = path.strip_prefix("/v1/library").ok_or((404, "path"))?.split('/').filter(|x| !x.is_empty()).collect();
    let word = |k: &str| body[k].as_str().unwrap_or("");
    let some = |k: &str| body[k].as_str();
    let done = |r: Result<(), String>| r.map(|()| json!({})).map_err(said);
    match (method, p.as_slice()) {
        ("GET", []) => Ok(all(&l)),
        ("GET", ["places"]) => Ok(json!(l.places(q.get("path").unwrap_or("")).map_err(said)?)),
        ("POST", ["folders"]) => Ok(json!(l.add_folder(word("name"), word("path"), kind(&body["kind"])?.unwrap_or_default()).map_err(said)?)),
        ("PUT", ["folders", id]) => done(l.change_folder(id, some("name"), some("path"), kind(&body["kind"])?)),
        ("DELETE", ["folders", id]) => done(l.remove_folder(id)),
        ("POST", ["scan"]) => {
            l.scan(some("folder").filter(|f| !f.is_empty()), body["all"] == true);
            Ok(json!({}))
        }
        ("PUT", ["settings"]) if body.is_object() => done(l.set_settings(body.clone())),
        (m, ["podcasts", rest @ ..]) => podcasts::answer(&l, m, rest, body),
        ("GET", ["unsure"]) => Ok(json!({"items": l.unsure().iter().map(|i| item::small(home, i)).collect::<Vec<_>>()})),
        ("GET", ["match", id]) => {
            let found = l.look_for(id, q.get("q").unwrap_or(""), q.int("year").and_then(|y| y.try_into().ok()).unwrap_or(0)).map_err(said)?;
            Ok(json!({"found": found}))
        }
        ("POST", ["match", id]) => done(l.matched(id, some("from").ok_or((400, "bad"))?, word("key"))),
        ("GET", ["item", id]) => {
            let i = find(&l, id)?;
            let mut o = item::whole(home, &i)?;
            o["joined"] = l.is_joined(&i).into();
            Ok(o)
        }
        ("PUT", ["item", id]) if body.is_object() => done(l.hand(&find(&l, id)?.id, body.clone())),
        ("GET", ["pictures", id]) => {
            let (i, look) = (find(&l, id)?, look(q.get("kind").unwrap_or("poster"))?);
            let all = l.pictures(&i.id, look).map_err(said)?;
            Ok(json!({"pictures": all.iter().map(|p| item::choice(home, &i, p)).collect::<Vec<_>>()}))
        }
        ("PUT", ["pictures", id]) => {
            let (i, look) = (find(&l, id)?, look(word("kind"))?);
            match (some("data"), some("url")) {
                (Some(d), _) => done(l.bring_picture(&i.id, look, &from_base64(d).ok_or((400, "bad"))?)),
                (_, Some(at)) => done(l.choose_picture(&i.id, look, at)),
                _ => Err((400, "bad").into()),
            }
        }
        ("POST", ["join"]) => done(l.join(&words(&body["ids"]).filter(|l| l.len() > 1).ok_or((400, "bad"))?)),
        ("POST", ["part"]) => done(l.part(&find(&l, word("id"))?.id, &words(&body["files"]).unwrap_or_default())),
        ("GET", ["collections"]) => {
            let x = l.shelf();
            let sets = x.items.iter().filter(|i| i.sort == lectusplay_library::know::Sort::Collection);
            Ok(json!({"collections": sets.map(|i| item::collection(home, i)).collect::<Vec<_>>()}))
        }
        ("POST", ["collections"]) => Ok(json!({"id": l.set_collection(None, some("name"), words(&body["items"]), some("about")).map_err(said)?})),
        ("PUT", ["collections", id]) => Ok(json!({"id": l.set_collection(Some(id), some("name"), words(&body["items"]), some("about")).map_err(said)?})),
        ("DELETE", ["collections", id]) => done(l.remove_collection(id)),
        _ => Err((404, "path").into()),
    }
}

/// What the library says when it cannot: one word that apps know, such as "key", or a sentence.
fn said(w: String) -> No {
    No::Said(400, w)
}
fn find(l: &Arc<Library>, id: &str) -> Result<Arc<lectusplay_library::Item>, No> {
    l.shelf().find(id).cloned().ok_or(No::Why(404, "item"))
}
fn kind(v: &Value) -> Result<Option<FolderKind>, No> {
    if v.is_null() { Ok(None) } else { serde_json::from_value(v.clone()).map(Some).map_err(|_| No::Why(400, "kind")) }
}
fn look(k: &str) -> Result<Look, No> {
    serde_json::from_value(k.into()).map_err(|_| No::Why(400, "kind"))
}
fn words(v: &Value) -> Option<Vec<String>> {
    v.as_array()?.iter().map(|x| x.as_str().map(String::from)).collect()
}

fn all(l: &Library) -> Value {
    json!({"folders": l.folder_states(), "scan": l.state(), "counts": l.counts(), "settings": l.settings()})
}

/// Spaces and lines are left out, and what a page puts in front ("data:image/png;base64,").
pub(super) fn from_base64(s: &str) -> Option<Vec<u8>> {
    let s = s.rsplit(',').next()?.trim_end();
    let (mut out, mut held, mut n) = (Vec::with_capacity(s.len() / 4 * 3), 0u32, 0);
    for b in s.bytes().filter(|b| !b.is_ascii_whitespace() && *b != b'=') {
        let v = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return None,
        };
        held = held << 6 | v as u32;
        n += 6;
        if n >= 8 {
            n -= 8;
            out.push((held >> n) as u8);
        }
    }
    Some(out)
}

fn to_base64(b: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let n = c.iter().fold(0, |n, b| n << 8 | *b as u32) << (8 * (3 - c.len()));
        (0..4).for_each(|i| s.push(if i > c.len() { '=' } else { ABC[(n >> (18 - 6 * i) & 63) as usize] as char }));
    }
    s
}

/// For a browser: addresses of pictures become some that only Home can read.
pub(super) fn hide(j: &mut Value, to: &dyn Fn(&str) -> String) {
    match j {
        Value::Object(m) => {
            for (k, v) in m {
                match v {
                    Value::String(u) if matches!(k.as_str(), "picture" | "show") && !u.is_empty() => {
                        let at = u.strip_prefix("/media").map_or_else(|| u.clone(), |p| format!("home:{p}"));
                        *v = to(&at).into();
                    }
                    v => hide(v, to),
                }
            }
        }
        Value::Array(l) => l.iter_mut().for_each(|v| hide(v, to)),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64() {
        let b = |s| from_base64(s).map(|b| String::from_utf8_lossy(&b).into_owned());
        assert_eq!((b("aGVsbG8="), b("data:image/png;base64,aGVs\nbG8h"), b(""), b("a*b")), (Some("hello".into()), Some("hello!".into()), Some("".into()), None));
        assert_eq!([&b"hello"[..], b"hello!", b"", &[0xff]].map(to_base64), ["aGVsbG8=", "aGVsbG8h", "", "/w=="]);
    }

    /// Over the network with the real library: who may, and what is no question at all.
    #[test]
    fn who_may() {
        use crate::web::tests::ask;
        let d = std::env::temp_dir().join(format!("lp-admin-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("films")).unwrap();
        let r = crate::start(crate::Options { data: d.join("data"), port: 0, name: "x".into(), films: vec![d.join("films")] }).unwrap();
        let k = &r.home.keep;
        let admin = k.join("", "", "00112233aabbccdd", "TV", "tv").unwrap();
        let mut a = k.all();
        let (child, app) = (a.let_in("ffffffffffffffff", "Tablet", "tablet", "7").unwrap(), a.let_app_in("eeeeeeeeeeeeeeee", "Kodi", "tv", "", "Kodi 21").unwrap());
        drop(a);
        let say = |token: &str, method: &str, path: &str, body: &str| {
            let (code, all) = ask(r.port(), &format!("{method} {path} HTTP/1.1\r\nAuthorization: Bearer {token}\r\nContent-Length: {}\r\n\r\n{body}", body.len()));
            (code, all.split_once("\r\n\r\n").unwrap().1.to_string())
        };
        let (code, all) = say(&admin, "GET", "/v1/library", "");
        let j: Value = serde_json::from_str(&all).unwrap();
        assert_eq!((code, j["folders"][0]["id"].as_str(), j["folders"][0]["there"].as_bool(), j["settings"]["others"].as_bool()), (200, Some("films"), Some(true), Some(false)), "{all}");
        for (m, p) in [("GET", "/v1/library"), ("GET", "/v1/library/places?path=/"), ("POST", "/v1/library/scan"), ("DELETE", "/v1/library/folders/films"), ("GET", "/v1/library/nothing")] {
            assert_eq!(say(&child, m, p, ""), (403, r#"{"why":"own"}"#.into()), "{m} {p}");
            assert_eq!((say(&app, m, p, "").0, say("", m, p, "").0), (401, 401), "{m} {p}");
        }
        assert_eq!((say(&admin, "GET", "/v1/library/nothing", "").0, say(&admin, "PUT", "/v1/library/settings", "{").0, say(&admin, "PUT", "/v1/library/settings", "[]").0), (404, 400, 404));
        assert_eq!(
            (say(&admin, "GET", "/v1/library/item/no", "").0, say(&admin, "POST", "/v1/library/folders", r#"{"kind":"strange"}"#), say(&admin, "GET", "/v1/libraryx", "").0),
            (404, (400, r#"{"why":"kind"}"#.into()), 404)
        );
        drop(r);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn hidden_pictures() {
        let mut j = json!({"found": [{"picture": "https://img.example/a.jpg", "name": "/media"}, {"picture": "/media/Items/a/Images/Primary?tag=b"}, {"picture": ""}]});
        hide(&mut j, &|u| format!("<{u}>"));
        assert_eq!(j, json!({"found": [{"picture": "<https://img.example/a.jpg>", "name": "/media"}, {"picture": "<home:/Items/a/Images/Primary?tag=b>"}, {"picture": ""}]}));
    }
}
