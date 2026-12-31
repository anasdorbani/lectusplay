//! A browser with nothing but a link, over the network.

use super::*;
use crate::keep::hash;
use crate::web::media::tests::{At, ask, film, id, items};

const NAMED: &str = "Host: films.example.org\r\nX-Forwarded-For: 203.0.113.7\r\nX-Forwarded-Proto: https\r\n";

fn call(h: &At, line: &str, t: &str, b: Value) -> (u16, Value) {
    via(h, line, t, b, "Host: 127.0.0.1\r\n")
}
fn via(h: &At, line: &str, t: &str, b: Value, more: &str) -> (u16, Value) {
    let b = if b.is_null() { String::new() } else { b.to_string() };
    let (c, all) = ask(h.port, &format!("{line} HTTP/1.1\r\n{more}Authorization: Bearer {t}\r\nContent-Length: {}\r\n\r\n{b}", b.len()));
    (c, serde_json::from_str(&all).unwrap_or(Value::Null))
}
/// The number of the link and its key.
fn link(h: &At, t: &str, b: Value) -> (String, String) {
    let (c, j) = call(h, "POST /v1/guests", t, b);
    assert_eq!(c, 200, "{j}");
    (j["id"].as_str().unwrap().into(), j["link"].as_str().unwrap().split_once("/g#").unwrap().1.into())
}
fn enter(h: &At, key: &str, name: &str) -> (String, Value) {
    let (c, j) = call(h, "POST /v1/guest", "", json!({"key": key, "name": name}));
    assert_eq!(c, 200, "{j}");
    (j["token"].as_str().unwrap().into(), j)
}
fn plays(item: &str) -> Value {
    json!({"item": item, "profile": {"DirectPlayProfiles": [{"Type": "Video", "Container": "mkv", "VideoCodec": "", "AudioCodec": ""}]}})
}
fn home(name: &str) -> (At, String, String) {
    let mut l = items();
    l.iter_mut().find(|i| i.name() == "Part 1.1").unwrap().files = vec![film("a.mkv")];
    let h = At::open(name, l, false);
    fs::write(h.dir.join("shows/a.mkv"), b"0123456789").unwrap();
    crate::web::rooms::open(&h.home);
    let k = &h.home.keep;
    let admin = k.join("", "", "00112233aabbccdd", "TV", "tv").unwrap();
    h.put("person|0", r#"{"name":"Mia","admin":true}"#);
    h.put("person|7", r#"{"name":"Leo"}"#);
    let leo = k.all().let_in("ffffffffffffffff", "Phone", "phone", "7").unwrap();
    (h, admin, leo)
}

#[test]
fn one_title() {
    let (h, admin, leo) = home("guest-one");
    let (gate, river, show) = (id("gate.mkv"), id("Élan of a River"), id("Lanterns"));
    for b in [json!({"item": gate, "days": 0}), json!({"item": gate, "days": 31}), json!({"item": gate, "most": "3"})] {
        assert_eq!(call(&h, "POST /v1/guests", &leo, b).0, 400);
    }
    assert_eq!(call(&h, "POST /v1/guests", &leo, json!({"item": "0".repeat(32)})).0, 404);
    assert_eq!(call(&h, "POST /v1/guests", "", json!({"item": gate})).0, 401);
    let (who, key) = link(&h, &leo, json!({"item": gate, "days": 1}));
    assert!(who.len() == 17 && !fs::read_to_string(h.dir.join("data/care/guests.json")).unwrap().contains(&key));
    assert_eq!(call(&h, "POST /v1/guest", "", json!({"key": "0".repeat(40)})), (404, json!({"why": "link"})));
    let (t, j) = enter(&h, &key, " Sam\n");
    assert_eq!((j["who"].as_str(), j["from"].as_str(), j["title"]["name"].as_str()), (Some(&*who), Some("Leo"), Some("The Copper Gate")));
    assert!(!j.to_string().contains(".mkv"), "nothing of this computer: {j}");

    // Nothing else, whatever it asks.
    for l in [
        "GET /v1/library",
        "GET /v1/devices",
        "POST /v1/sync",
        "GET /v1/guests",
        "POST /v1/code",
        "GET /v1/care/keys",
        "GET /v1/wait?since=0",
        "POST /v1/tickets",
        "POST /v1/together",
        "GET /media/Items",
        "GET /v1/recordings",
    ] {
        let c = call(&h, l, &t, json!({"since": 0, "set": [], "item": gate})).0;
        assert!(c == 403 || c == 401, "{l}: {c}");
    }
    for q in [format!("/media/Items/{gate}"), format!("/media/Videos/{gate}/stream"), "/media/Users".into()] {
        assert!(matches!(ask(h.port, &format!("GET {q}?api_key={t} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n")).0, 401 | 403), "{q}");
    }
    for other in [&river, &show, &id("1x1.mkv")] {
        assert!(matches!(call(&h, "POST /v1/guest/play", &t, plays(other)).0, 403 | 404));
        assert_eq!(call(&h, &format!("GET /v1/guest/picture/{other}/primary"), &t, Value::Null).0, 404);
    }
    assert_eq!(call(&h, &format!("GET /v1/guest/picture/{gate}/primary"), &t, Value::Null).0, 200);
    assert_eq!(call(&h, "GET /v1/guest", "guest-0", Value::Null).0, 401);

    // It plays, and is among what plays now.
    let (c, p) = call(&h, "POST /v1/guest/play", &t, plays(&gate));
    assert_eq!(c, 200, "{p}");
    let url = p["url"].as_str().unwrap().to_string();
    let file = |more: &str| ask(h.port, &format!("GET /{url} HTTP/1.1\r\n{more}\r\n")).0;
    assert!(url.starts_with("s/") && file("Host: 127.0.0.1\r\n") == 200, "{p}");
    assert_eq!(call(&h, "POST /v1/guest/am", &t, json!({"at": 70, "length": 90, "paused": false})).0, 200);
    let now = call(&h, "GET /v1/care/watched", &admin, Value::Null).1["now"][0].clone();
    assert_eq!((now["person"].as_str(), now["name"].as_str(), now["device"].as_str()), (Some("A guest"), Some("The Copper Gate"), Some("Sam")), "{now}");
    let mine = call(&h, "GET /v1/guests", &leo, Value::Null).1["guests"][0].clone();
    assert_eq!((mine["seen"].as_i64(), mine["now"].as_i64(), mine["opened"].as_i64() > Some(0)), (Some(1), Some(1), true), "{mine}");

    // Taken back: at once, in the middle, everywhere. Somebody else cannot do that.
    let eve = h.home.keep.all().let_in("eeeeeeeeeeeeeeee", "Tablet", "tablet", "8");
    h.put("person|8", r#"{"name":"Eve"}"#);
    let gone = format!("DELETE /v1/guests/{who}");
    assert_eq!(call(&h, &gone, &eve.unwrap(), Value::Null).0, 404);
    assert_eq!(call(&h, &gone, &leo, Value::Null).0, 200);
    assert_ne!(file("Host: 127.0.0.1\r\n"), 200);
    assert_eq!((call(&h, "GET /v1/guest", &t, Value::Null).0, call(&h, "POST /v1/guest", "", json!({"key": key})).0), (401, 404));
    assert_eq!(call(&h, "GET /v1/care/watched", &admin, Value::Null).1["now"], json!([]));
}

#[test]
fn a_show_and_its_limits() {
    let (h, admin, leo) = home("guest-show");
    let (_, key) = link(&h, &leo, json!({"item": id("Lanterns"), "most": 1}));
    let ((a, j), (b, _)) = (enter(&h, &key, "Sam"), enter(&h, &key, ""));
    let parts = j["title"]["parts"].as_array().unwrap();
    assert!(parts.iter().any(|p| p["name"] == "Part 1.1" && p["season"] == 1 && p["plays"] == true), "{j}");
    let one = id("Part 1.1");
    // One at a time; the place is free when the first one ends, and the same browser takes its own again.
    assert_eq!(call(&h, "POST /v1/guest/play", &a, plays(&one)).0, 200);
    assert_eq!(call(&h, "POST /v1/guest/play", &b, plays(&one)), (429, json!({"why": "full"})));
    assert_eq!(call(&h, "POST /v1/guest/play", &a, plays(&one)).0, 200);
    assert_eq!(call(&h, "POST /v1/guest/am", &b, json!({"at": 3})), (409, json!({"why": "seat"})));
    assert_eq!(call(&h, "POST /v1/guest/am", &a, json!({})).0, 200);
    assert_eq!(call(&h, "POST /v1/guest/play", &b, plays(&one)).0, 200);
    // What the one who made it may not see any more, the guest does not either, and with limits there are no links.
    h.put("limit|7", r#"{"services":["aaaa"]}"#);
    assert_eq!(call(&h, "GET /v1/guest", &a, Value::Null).0, 404);
    assert_eq!(call(&h, "POST /v1/guests", &leo, json!({"item": one})), (403, json!({"why": "limit"})));
    // The admin sees all of them; those of somebody who left are over.
    assert_eq!(call(&h, "GET /v1/guests", &admin, Value::Null).1["guests"].as_array().unwrap().len(), 1);
    h.home.keep.write(&[("person|7".into(), crate::records::Json::Null)]).unwrap();
    assert!(call(&h, "GET /v1/guest", &a, Value::Null).0 >= 401);
    guests::tidy(&h.home);
    assert_eq!(call(&h, "GET /v1/guests", &admin, Value::Null).1["guests"], json!([]));
}

/// Over after its days, also after a new start.
#[test]
fn over_by_itself() {
    let d = super::tests::dir("guests");
    fs::create_dir_all(d.join("care")).unwrap();
    let one = |id: &str, until: i64| json!({"id": id, "item": "x", "by": "0", "hash": hash(id), "made": 1, "until": until, "most": 1});
    fs::write(d.join("care/guests.json"), json!([one("g1", now() - 1), one("g2", now() + 60_000)]).to_string()).unwrap();
    let g = guests::Guests::open(&d);
    assert!(g.of("g1").is_none() && g.of("g2").is_some() && g.of("0").is_none());
    fs::remove_dir_all(&d).unwrap();
}

/// Somebody of the home asks a guest, who then is in the room like all others, and only with this title.
#[test]
fn watching_together() {
    let (h, _, leo) = home("guest-room");
    let gate = id("gate.mkv");
    let (who, key) = link(&h, &leo, json!({"item": gate}));
    let (t, j) = enter(&h, &key, "Sam");
    let title = |k: &Value| json!({"key": k, "name": "x", "ms": 90_000});
    let (c, v) = call(&h, "POST /v1/together", &leo, json!({"title": title(&j["title"]["key"]), "at": 0, "ask": [who]}));
    assert_eq!((c, v["room"]["asked"].clone()), (200, json!([who])), "{v}");
    let (c, w) = call(&h, "GET /v1/guest/wait?together=0", &t, Value::Null);
    assert_eq!((c, w["together"]["asks"][0]["from"].as_str(), w["names"]["7"].as_str()), (200, Some("7"), Some("Leo")), "{w}");
    let room = v["room"]["id"].as_str().unwrap();
    let (c, v) = call(&h, &format!("POST /v1/together/{room}/in"), &t, json!({}));
    let sam = v["room"]["people"].as_array().into_iter().flatten().find(|p| p["who"] == who.as_str());
    assert_eq!((c, sam.and_then(|s| s["name"].as_str())), (200, Some("Sam")), "{v}");
    assert_eq!(call(&h, &format!("POST /v1/together/{room}/ask"), &t, json!({"ask": ["0"]})).0, 403);
    // Another title is not for the guest, so not for the room either; and without the link the guest is out.
    let other = crate::web::media::guest::view(&h.home, "7", &id("Élan of a River")).ok().unwrap()["key"].clone();
    let step = v["room"]["step"].clone();
    assert_eq!(call(&h, &format!("POST /v1/together/{room}/title"), &leo, json!({"title": title(&other), "at": 0, "step": step})), (403, json!({"why": "limit"})));
    assert_eq!(call(&h, &format!("DELETE /v1/guests/{who}"), &leo, Value::Null).0, 200);
    let since = Instant::now();
    while call(&h, "GET /v1/together", &leo, Value::Null).1["room"]["people"].as_array().unwrap().len() > 1 {
        assert!(since.elapsed() < Duration::from_secs(5));
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// By the address the admin named: the page, the token, the file. Without one nobody comes in from outside.
#[test]
fn from_outside() {
    let (h, admin, _) = home("guest-out");
    crate::away::begin(&h.home, h.port);
    let gate = id("gate.mkv");
    assert_eq!(via(&h, "GET /v1/guest", "", Value::Null, NAMED).0, 403);
    let (c, j) = call(&h, "PUT /v1/away", &admin, json!({"own": {"on": true, "address": "https://films.example.org", "proxies": ["127.0.0.1"]}}));
    assert_eq!(c, 200, "{j}");
    let (_, j) = call(&h, "POST /v1/guests", &admin, json!({"item": gate}));
    assert!(j["link"].as_str().unwrap().starts_with("https://films.example.org/g#") && j["outside"] == true, "{j}");
    let key = j["link"].as_str().unwrap().split_once('#').unwrap().1;
    let page = ask(h.port, &format!("GET /g HTTP/1.1\r\n{NAMED}\r\n"));
    assert!(page.0 == 200 && page.1.contains("<script nonce="));
    let (c, j) = via(&h, "POST /v1/guest", "", json!({"key": key}), NAMED);
    assert_eq!(c, 200, "{j}");
    let t = j["token"].as_str().unwrap();
    let (c, p) = via(&h, "POST /v1/guest/play", t, plays(&gate), NAMED);
    assert_eq!(c, 200, "{p}");
    assert_eq!(ask(h.port, &format!("GET /{} HTTP/1.1\r\n{NAMED}\r\n", p["url"].as_str().unwrap())).0, 200);
}
