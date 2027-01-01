//! Home with small plug-ins made here: good ones, slow ones and broken ones.

use super::ask::{LARGEST, ask, signature};
use super::*;
use crate::web::media::tests::{At, ask as raw, id, item};
use crate::{Options, Running, start};
use lectusplay_library::know::Sort;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
struct Heard {
    method: String,
    path: String,
    sign: String,
    all: String,
    body: String,
}
/// What it heard, and its address.
struct Fake {
    url: String,
    heard: Arc<Mutex<Vec<Heard>>>,
}
impl Fake {
    fn new(say: impl Fn(&Heard, &mut TcpStream) + Send + Sync + 'static) -> Fake {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let (url, heard) = (format!("http://{}", l.local_addr().unwrap()), Arc::new(Mutex::new(vec![])));
        let (h, say) = (heard.clone(), Arc::new(say));
        std::thread::spawn(move || {
            for s in l.incoming() {
                let (mut s, h, say) = (s.unwrap(), h.clone(), say.clone());
                std::thread::spawn(move || {
                    let (mut b, mut x) = (vec![], [0; 4096]);
                    let (head, n) = loop {
                        let text = String::from_utf8_lossy(&b).into_owned();
                        if let Some((head, _)) = text.split_once("\r\n\r\n") {
                            let n: usize = head.lines().find_map(|l| l.strip_prefix("Content-Length: ")).map_or(0, |n| n.parse().unwrap());
                            if b.len() >= head.len() + 4 + n {
                                break (head.to_string(), n);
                            }
                        }
                        match s.read(&mut x) {
                            Ok(n) if n > 0 => b.extend(&x[..n]),
                            _ => return,
                        }
                    };
                    let body = String::from_utf8(b[b.len() - n..].to_vec()).unwrap();
                    let mut first = head.lines().next().unwrap().split(' ');
                    let sign = head.lines().find_map(|l| l.strip_prefix("X-LectusPlay-Signature: ")).unwrap_or("").to_string();
                    let q = Heard { method: first.next().unwrap().into(), path: first.next().unwrap().into(), sign, all: format!("{head}\n{body}"), body };
                    held(&h).push(q.clone());
                    say(&q, &mut s);
                });
            }
        });
        Fake { url, heard }
    }
    /// A good one with these rights, which answers with what `more` gives for a path.
    fn good(can: Value, more: impl Fn(&Heard) -> Value + Send + Sync + 'static) -> Fake {
        Fake::new(move |q, s| {
            let j = if q.path == "/plugin.json" { json!({"name": "Evening films", "version": "1.0", "about": "One row.", "can": can}) } else { more(q) };
            send(s, 200, &j.to_string());
        })
    }
    fn to(&self, path: &str) -> Vec<Heard> {
        held(&self.heard).iter().filter(|h| h.path.split('?').next() == Some(path)).cloned().collect()
    }
}
fn send(s: &mut TcpStream, code: u16, body: &str) {
    let _ = s.write_all(format!("HTTP/1.1 {code} x\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes());
}
fn until(what: &str, f: impl Fn() -> bool) {
    let t = Instant::now();
    while !f() {
        assert!(t.elapsed() < Duration::from_secs(20), "{what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}
fn say(port: u16, method: &str, path: &str, token: &str, body: Value) -> (u16, Value) {
    let b = body.to_string();
    let (code, j) = raw(port, &format!("{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nAuthorization: Bearer {token}\r\nContent-Length: {}\r\n\r\n{b}", b.len()));
    (code, serde_json::from_str(&j).unwrap_or_default())
}
fn run(name: &str) -> (Running, PathBuf, String) {
    let d = std::env::temp_dir().join(format!("lp-plug-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("films")).unwrap();
    let r = start(Options { data: d.join("data"), port: 0, name: "x".into(), films: vec![d.join("films")] }).unwrap();
    let t = r.home.keep.join("", "", "00112233aabbccdd", "TV", "tv").unwrap();
    (r, d, t)
}
/// Added and switched on with all it asks for: its number and its secret.
fn add(port: u16, t: &str, f: &Fake) -> (String, String) {
    let (code, j) = say(port, "POST", "/v1/plugins", t, json!({"url": format!("{}/", f.url)}));
    assert_eq!(code, 200, "{j}");
    let id = j["id"].as_str().unwrap().to_string();
    assert_eq!(say(port, "PUT", &format!("/v1/plugins/{id}"), t, json!({"may": j["can"], "on": true})).0, 200);
    (id, j["secret"].as_str().unwrap().into())
}

#[test]
fn added_agreed_and_told() {
    let (r, d, t) = run("events");
    let (p, k) = (r.port(), &r.home.keep);
    let child = k.all().let_in("ffffffffffffffff", "Tablet", "tablet", "7").unwrap();
    let f = Fake::good(json!(["events", "people", "fly"]), |_| Value::Null);
    // Nobody but an admin.
    for (m, path) in [("GET", "/v1/plugins"), ("POST", "/v1/plugins"), ("PUT", "/v1/plugins/x"), ("DELETE", "/v1/plugins/x"), ("POST", "/v1/plugins/x/again"), ("POST", "/v1/plugins/x/secret")] {
        assert_eq!(say(p, m, path, &child, json!({"url": f.url})), (403, json!({"why": "own"})), "{m} {path}");
        assert_eq!(say(p, m, path, "", json!({"url": f.url})).0, 401, "{m} {path}");
    }
    assert!(held(&f.heard).is_empty());
    // Not every address, and not everything that answers.
    for bad in ["", "ftp://a.example", "http://169.254.169.254/latest", "http://ann:x@a.example", "http://a.example/?key=1"] {
        assert_eq!(say(p, "POST", "/v1/plugins", &t, json!({"url": bad})).1["why"], "address", "{bad}");
    }
    let (none, odd) = (Fake::new(|_, s| send(s, 200, r#"{"hello":1}"#)), Fake::good(json!(["fly"]), |_| Value::Null));
    for f in [&none, &odd] {
        assert_eq!(say(p, "POST", "/v1/plugins", &t, json!({"url": f.url})).1["why"], "plugin");
    }

    // It is there, and does nothing before somebody agreed.
    let (code, a) = say(p, "POST", "/v1/plugins", &t, json!({"url": f.url}));
    assert_eq!((code, &a["can"], &a["may"], &a["on"], a["to"].as_str()), (200, &json!(["events", "people"]), &json!([]), &json!(false), Some("127.0.0.1")), "{a}");
    let (one, secret) = (format!("/v1/plugins/{}", a["id"].as_str().unwrap()), a["secret"].as_str().unwrap().to_string());
    assert_eq!(say(p, "POST", "/v1/plugins", &t, json!({"url": f.url})).1["why"], "address", "twice");
    assert!(secret.len() == 64 && !say(p, "GET", "/v1/plugins", &t, Value::Null).1.to_string().contains(&secret));
    let plays =
        json!({"person": "Ada", "name": "Lamps, S1 E2", "title": "Lamps", "episode": "S1 E2", "live": false, "device": "Phone of Ada", "url": "http://tv.example/ada/secret/1.ts", "token": "ticket-of-ada"});
    r.home.care.happened("plays", plays.clone());
    assert_eq!(say(p, "PUT", &one, &t, json!({"may": ["rows"]})).0, 400, "it did not ask for that");
    assert_eq!(say(p, "PUT", &one, &t, json!({"may": ["events"], "on": true})).1["may"], json!(["events"]));
    r.home.care.happened("plays", plays.clone());
    r.home.care.happened("disk", json!({"place": "data", "free": "3 GB"}));
    r.home.care.happened("recorded", json!({"name": "Night news"}));
    until("two events", || f.to("/event").len() == 2);
    let (a, b) = (&f.to("/event")[0], &f.to("/event")[1]);
    let j: Value = serde_json::from_str(&a.body).unwrap();
    assert_eq!((a.method.as_str(), &j["event"], &j["title"], &j["episode"], j.as_object().unwrap().len()), ("POST", &json!("started"), &json!("Lamps"), &json!("S1 E2"), 7), "{j}");
    assert_eq!(serde_json::from_str::<Value>(&b.body).unwrap()["event"], "recorded");
    // Who asks: only Home knows the secret.
    for h in [a, b] {
        let at: i64 = h.sign.strip_prefix("t=").unwrap().split(',').next().unwrap().parse().unwrap();
        assert!((now() / 1000 - at).abs() < 20 && h.sign == signature(&secret, at, "POST", "/event", &h.body), "{}", h.sign);
        assert!(h.sign != signature("another", at, "POST", "/event", &h.body) && h.sign != signature(&secret, at, "POST", "/about", &h.body));
    }
    // With the name only when that is allowed.
    say(p, "PUT", &one, &t, json!({"may": ["events", "people"]}));
    r.home.care.happened("plays", plays);
    until("the third", || f.to("/event").len() == 3);
    assert!(f.to("/event")[2].body.contains("Phone of Ada"));
    // Nothing secret ever left, whatever was in what happened, and nothing came before it was allowed.
    for h in held(&f.heard).iter() {
        assert!(![t.as_str(), &child, &secret, "tv.example", "ticket-of-ada", "Bearer"].iter().any(|w| h.all.contains(w)), "{}", h.all);
        assert!(h.path == "/plugin.json" || !h.sign.is_empty());
    }
    assert!(f.to("/event")[..2].iter().all(|h| !h.all.contains("Ada")));
    // Gone is gone.
    assert_eq!((say(p, "DELETE", &one, &t, Value::Null).0, say(p, "DELETE", &one, &t, Value::Null).0), (200, 404));
    drop(r);
    std::fs::remove_dir_all(d).unwrap();
}

/// The time of the day is used up: once, and not once a minute.
#[test]
fn a_limit_is_used_up() {
    let (r, d, t) = run("limit");
    let f = Fake::good(json!(["events"]), |_| Value::Null);
    add(r.port(), &t, &f);
    let put = |k: &str, v: Value| assert_eq!(say(r.port(), "POST", "/v1/sync", &t, json!({"since": 0, "set": [{"k": k, "t": now(), "v": v}]})).0, 200);
    put("person|7", json!({"name": "Leo"}));
    put("limit|7", json!({"minutes": 30}));
    for min in [10, 30, 31] {
        put(&format!("used|7|{}|00112233aabbccdd", jiff::Zoned::now().date()), json!({"min": min}));
        std::thread::sleep(Duration::from_millis(700));
    }
    until("the limit", || f.to("/event").iter().any(|h| h.body.contains("\"limit\"")));
    assert_eq!(f.to("/event").iter().filter(|h| h.body.contains("\"limit\"")).count(), 1);
    drop(r);
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn slow_and_broken() {
    let other = Fake::good(json!(["events"]), |_| Value::Null);
    let to = other.url.clone();
    let f = Fake::new(move |q, s| match q.path.as_str() {
        "/never" => std::thread::sleep(Duration::from_secs(9)),
        // A little now and then, so that no single wait is long.
        "/drips" => {
            let _ = s.write_all(b"HTTP/1.1 200 OK\r\n\r\n");
            while s.write_all(b" ").is_ok() {
                std::thread::sleep(Duration::from_millis(100));
            }
        }
        "/long" => send(s, 200, &format!("\"{}\"", "x".repeat(LARGEST as usize))),
        "/whole" => send(s, 200, &format!("\"{}\"", "x".repeat(LARGEST as usize - 2))),
        "/leads" => drop(s.write_all(format!("HTTP/1.1 302 Found\r\nLocation: {to}/event\r\nContent-Length: 0\r\n\r\n").as_bytes())),
        "/odd" => send(s, 200, "<html>"),
        "/empty" => send(s, 204, ""),
        _ => send(s, 500, "no"),
    });
    let p = Plugin { url: f.url.clone(), secret: "s".into(), ..Plugin::default() };
    let (c, t) = (Cancel::new(), Instant::now());
    let of = |path: &str| ask(&p, "GET", path, "", &c);
    for path in ["/never", "/drips"] {
        let t = Instant::now();
        assert_eq!(of(path), Err("It took longer than 5 seconds.".into()), "{path}");
        assert!(t.elapsed() < Duration::from_secs(7), "{path}: {:?}", t.elapsed());
    }
    assert!(t.elapsed() > Duration::from_secs(8));
    assert_eq!(of("/long"), Err("Its answer is too long.".into()));
    assert!(of("/whole").is_ok() && of("/empty") == Ok(Value::Null));
    assert!(of("/leads").unwrap_err().contains("another address") && held(&other.heard).is_empty());
    assert_eq!((of("/odd"), of("/x")), (Err("Its answer cannot be read.".into()), Err("It answered with error 500.".into())));
    let gone = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
    let w = ask(&Plugin { url: format!("http://{gone}"), ..Plugin::default() }, "GET", "/", "", &c).unwrap_err();
    assert!(!w.contains("127.0.0.1"), "{w}");
}

#[test]
fn too_often_wrong() {
    let (r, d, t) = run("pause");
    let good = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let g = good.clone();
    let f = Fake::new(move |q, s| match q.path.as_str() {
        "/plugin.json" => send(s, 200, r#"{"name":"Lamp","can":["events"]}"#),
        _ => send(s, if g.load(std::sync::atomic::Ordering::SeqCst) { 200 } else { 500 }, ""),
    });
    let (id, _) = add(r.port(), &t, &f);
    let state = || say(r.port(), "GET", "/v1/plugins", &t, Value::Null).1["plugins"][0].clone();
    let began = Instant::now();
    (0..15).for_each(|_| r.home.care.happened("plays", json!({"title": "Lamps"})));
    assert!(began.elapsed() < Duration::from_secs(1), "nobody waits for a plug-in");
    until("the pause", || state()["paused"] == true);
    std::thread::sleep(Duration::from_millis(200));
    let s = state();
    assert_eq!((f.to("/event").len(), &s["on"], s["last"]["words"].as_str()), (10, &json!(true), Some("It answered with error 500.")), "{s}");
    let log = say(r.port(), "GET", "/v1/care/log?kind=bad", &t, Value::Null).1;
    assert!(log["entries"][0]["words"].as_str().unwrap().starts_with("The plug-in Lamp was paused"), "{log}");
    // It stays so after a new start, and goes on when somebody says so.
    drop(r);
    let r = start(Options { data: d.join("data"), port: 0, name: "x".into(), films: vec![] }).unwrap();
    good.store(true, std::sync::atomic::Ordering::SeqCst);
    r.home.care.happened("plays", json!({"title": "Lamps"}));
    let (code, s) = say(r.port(), "POST", &format!("/v1/plugins/{id}/again"), &t, Value::Null);
    assert_eq!((code, &s["paused"], &s["last"]["ok"]), (200, &json!(false), &json!(true)), "{s}");
    assert_eq!(f.to("/event").len(), 10);
    r.home.care.happened("plays", json!({"title": "Lamps"}));
    until("the next one", || f.to("/event").len() == 11);
    drop(r);
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn rows_of_what_is_there() {
    let film = |name: &str, year: i32, folder: &str| {
        let mut i = item(Sort::Movie, name, folder);
        i.facts.year = Some(year);
        i
    };
    let mut lamp = film("The Lamp", 1999, "films");
    lamp.facts.ids.insert("tmdb".into(), "77".into());
    let h = At::open("plug-rows", vec![lamp, film("Café Noir", 1950, "films"), film("Twice", 1960, "films"), film("Twice", 1990, "0a1b2c3d"), item(Sort::Show, "Boats", "0a1b2c3d")], false);
    let k = &h.home.keep;
    let t = k.join("", "", "00112233aabbccdd", "TV", "tv").unwrap();
    h.put("person|0", r#"{"name":"Mia","admin":true}"#);
    h.put("person|7", r#"{"name":"Leo & Co"}"#);
    let own = k.all().let_in("ffffffffffffffff", "Tablet", "tablet", "7").unwrap();
    let f = Fake::good(json!(["rows", "people"]), |_| {
        json!({"rows": [
            {"name": "Short films tonight", "titles": [
                {"tmdb": 77, "kind": "movie"}, {"title": "cafe noir", "year": 1951}, {"title": "Café Noir", "year": 1950}, {"title": "Twice", "year": 1990}, {"title": "Twice"}, {"title": "Boats"},
                {"title": "Not here", "year": 2000, "url": "http://elsewhere.example/a.mp4"}, {"tmdb": "77", "kind": "show"}, {"title": "The Lamp", "year": 1980}, 5]},
            {"name": "Nothing", "titles": [{"title": "Not here"}]}, {"titles": [{"title": "Boats"}]}]})
    });
    let (one, _) = add(h.port, &t, &f);
    let rows = |t: &str, q: &str| say(h.port, "GET", &format!("/v1/rows{q}"), t, Value::Null);
    let (code, j) = rows(&t, "?who=0");
    let l = j["rows"].as_array().unwrap();
    assert_eq!((code, l.len(), l[0]["name"].as_str(), l[0]["from"].as_str()), (200, 1, Some("Short films tonight"), Some("Evening films")), "{j}");
    let ids = |j: &Value| j["rows"][0]["items"].as_array().unwrap().iter().map(|i| i["id"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    // `item` numbers by the name, so both called Twice share one.
    assert_eq!(ids(&j), ["The Lamp", "Café Noir", "Twice", "Boats"].map(id));
    assert!(!j.to_string().contains("elsewhere") && l[0]["items"][3]["kind"] == 2);
    // Kept for a while, for each person apart.
    rows(&t, "?who=0");
    assert_eq!(f.to("/rows").len(), 1);
    // Limits count for what a plug-in names, too.
    h.put("limit|7", &format!(r#"{{"groups":{{"{0}:1":{{"mode":"only","ids":["films"]}},"{0}:2":{{"mode":"only","ids":["films"]}}}}}}"#, crate::web::watch::sid(&k.id)));
    let (code, j) = rows(&own, "");
    assert!(code == 200 && !ids(&j).contains(&id("Boats")) && ids(&j).contains(&id("The Lamp")), "{j}");
    assert_eq!((rows(&own, "?who=0").0, rows("x", "").0, say(h.port, "POST", "/v1/rows", &t, Value::Null).0), (403, 401, 405));
    // Who it is stands there as a sign; the name only because it may know it.
    let asked = f.to("/rows");
    assert!(asked.len() == 2 && asked[1].path.ends_with("&name=Leo%20%26%20Co") && !asked[1].path.contains("who=7"), "{}", asked[1].path);
    say(h.port, "PUT", &format!("/v1/plugins/{one}"), &t, json!({"may": ["rows"]}));
    rows(&own, "");
    let last = f.to("/rows").pop().unwrap().path;
    assert!(!last.contains("name=") && last == asked[1].path.split('&').next().unwrap(), "{last}");
    // Off: nothing of it.
    say(h.port, "PUT", &format!("/v1/plugins/{one}"), &t, json!({"on": false}));
    assert_eq!(rows(&t, "?who=0").1, json!({"rows": []}));
    let _ = std::fs::remove_dir_all(&h.dir);
}

#[test]
fn what_nobody_knows() {
    let (r, d, t) = run("about");
    let l = r.home.library.get().unwrap().library().unwrap();
    // Nobody outside is asked in a test.
    l.set_settings(json!({"outside": false})).unwrap();
    let png = crate::web::admin::from_base64("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==").unwrap();
    let near = Fake::new(|_, s| send(s, 200, "private"));
    let (elsewhere, here) = (format!("{}/a.png", near.url), Arc::new(Mutex::new(String::new())));
    let at = here.clone();
    let f = Fake::new(move |q, s| match q.path.as_str() {
        "/plugin.json" => send(s, 200, r#"{"name":"Words","can":["about"]}"#),
        "/a.png" => {
            let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", png.len()).as_bytes());
            let _ = s.write_all(&png);
        }
        _ if q.body.contains("Lamps") => send(s, 200, &json!({"about": "Of lamps.", "rating": 7.5, "poster": format!("{}/a.png", held(&at))}).to_string()),
        _ => send(s, 200, &json!({"about": "Of boats.", "rating": 70, "poster": elsewhere}).to_string()),
    });
    held(&here).clone_from(&f.url);
    for n in ["Lamps (2010).mkv", "Boats (1950).mkv"] {
        std::fs::write(d.join("films").join(n), n).unwrap();
        std::fs::File::options().write(true).open(d.join("films").join(n)).unwrap().set_modified(std::time::SystemTime::now() - Duration::from_secs(86_400)).unwrap();
    }
    l.scan(None, false);
    until("two films", || l.shelf().items.len() == 2);
    let (one, _) = add(r.port(), &t, &f);
    let of = |n: &str| l.shelf().items.iter().find(|i| i.name() == n).unwrap().clone();
    until("the words", || of("Lamps").facts.about.is_some() && of("Boats").facts.about.is_some());
    let (a, b) = (of("Lamps"), of("Boats"));
    assert_eq!((a.facts.about.as_deref(), a.facts.rating, a.facts.pictures.len()), (Some("Of lamps."), Some(7.5), 1));
    // A poster is fetched once, by Home, and not from just anywhere at home.
    assert!(a.facts.pictures[0].at.starts_with("data:") && b.facts.pictures.is_empty() && b.facts.rating.is_none() && held(&near.heard).is_empty());
    let q: Value = serde_json::from_str(&f.to("/about").iter().find(|h| h.body.contains("Lamps")).unwrap().body).unwrap();
    assert_eq!(q, json!({"title": "Lamps", "year": 2010, "kind": "movie"}));
    // What somebody says by hand counts more, and with the plug-in all goes that it said.
    l.hand(&a.id, json!({"about": "Mine."})).unwrap();
    assert_eq!(of("Lamps").facts.about.as_deref(), Some("Mine."));
    let n = f.to("/about").len();
    r.home.care.plugins.look();
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(f.to("/about").len(), n, "not asked again the same week");
    assert_eq!(say(r.port(), "DELETE", &format!("/v1/plugins/{one}"), &t, Value::Null).0, 200);
    assert!(of("Lamps").facts.about.as_deref() == Some("Mine.") && of("Lamps").facts.pictures.is_empty() && of("Boats").facts.about.is_none());
    drop((l, r));
    std::fs::remove_dir_all(d).unwrap();
}
