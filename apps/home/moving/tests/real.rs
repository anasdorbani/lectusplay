//! Against a real Jellyfin with an invented household, and the real library of Home. Does nothing without MOVING_REAL, the address of one that was made for this:
//! an admin "ada" with the password "lamp", people "bo" and "cy", and in MOVING_MEDIA the folders `films` and `shows` it was given (tests/real.py makes all that).
//! Everything there is made for the test: never let it at a server that somebody uses.

mod stand {
    #[path = "../stand/mine.rs"]
    #[allow(dead_code)]
    pub mod mine;
}

use lectusplay_moving::core::{Cancel, Json, fetch};
use lectusplay_moving::library::know::Sort;
use lectusplay_moving::library::{FolderKind, Item, Library, Open, Shelf};
use lectusplay_moving::*;
use serde_json::{Value, json};
use stand::mine::{Mine, SID};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::Ordering::SeqCst;
use std::time::{Duration, Instant};

struct Real {
    mine: Mine,
    library: Arc<Library>,
}
impl Home for Real {
    fn sid(&self) -> String {
        SID.into()
    }
    fn shelf(&self) -> Arc<Shelf> {
        self.library.shelf()
    }
    fn people(&self) -> Vec<(String, String)> {
        self.mine.people()
    }
    fn have(&self, key: &str) -> Option<(i64, Json)> {
        self.mine.have(key)
    }
    fn put(&self, l: &[Record]) -> Result<(), String> {
        self.mine.put(l)
    }
    fn collect(&self, c: &Collection) -> Result<String, String> {
        self.mine.made.fetch_add(1, SeqCst);
        self.library.set_collection(c.id.as_deref(), Some(&c.name), Some(c.members.clone()), Some(&c.about))
    }
    fn hand(&self, h: &Hand) -> Result<(), String> {
        self.library.hand(&h.id, Value::Object(h.change.clone()))
    }
}

/// Something the admin does there.
fn there(at: &str, token: &str, method: &str, path: &str, body: &str) -> Value {
    let h = format!("MediaBrowser Client=\"t\", Device=\"t\", DeviceId=\"real-test\", Version=\"1\"{}", if token.is_empty() { String::new() } else { format!(", Token=\"{token}\"") });
    let (code, b) = fetch(&format!("{at}{path}"), "t", method, &[("Authorization", &h), ("Content-Type", "application/json")], body, 30, 1 << 24, &Cancel::new()).unwrap();
    assert!(code < 300, "{method} {path}: {code} {}", String::from_utf8_lossy(&b));
    serde_json::from_slice(&b).unwrap_or(Value::Null)
}

#[test]
fn a_real_jellyfin() {
    let (Ok(at), Ok(media)) = (std::env::var("MOVING_REAL"), std::env::var("MOVING_MEDIA")) else { return };
    let dir = std::env::temp_dir().join(format!("lectusplay-moving-real-{}", std::process::id()));
    // Nothing is asked outside.
    let library = Library::open(Open { dir: dir.join("library"), films: vec![format!("{media}/films").into()], outside: "http://127.0.0.1:1".into(), told: Box::new(|_| {}) }).unwrap();
    library.set_settings(json!({"outside": false})).unwrap();
    library.add_folder("Shows", &format!("{media}/shows"), FolderKind::Shows).unwrap();
    library.begin();
    let from = Instant::now();
    while library.counts().movies < 3 || library.counts().episodes < 2 || library.shelf().items.iter().any(|i| i.files.iter().any(|f| f.inside.ms == 0)) {
        assert!(from.elapsed() < Duration::from_secs(60), "{:?}", library.counts());
        std::thread::sleep(Duration::from_millis(100));
    }
    let home = Real { mine: Mine::new(vec![]), library };
    let item = |name: &str| -> Arc<Item> { home.shelf().items.iter().find(|i| i.name() == name && i.sort != Sort::Season).unwrap_or_else(|| panic!("no {name}")).clone() };

    let app = App { id: "moving-real".into(), name: "LectusPlay Home".into(), version: "0.4.0".into(), plex: String::new() };
    let m = Moving::new(dir.join("moving"), app);
    let f = m.look(at.trim_start_matches("http://")).unwrap();
    println!("{f:?}");
    assert_eq!((f.kind, &f.address), (Kind::Jellyfin, &at));
    let login = |name: &str, password: &str| m.sign_in(&SignIn::Password { name: name.into(), password: password.into() });
    assert!(login("ada", "wrong").unwrap_err().words.contains("does not know this name"));
    assert!(login("bo", "kite").unwrap_err().words.contains("not an admin"));
    login("ada", "lamp").unwrap();

    let o = m.overview(&home).unwrap();
    println!("{}", serde_json::to_string_pretty(&o).unwrap());
    let seen: Vec<_> = o.people.iter().map(|p| (p.person.name.as_str(), p.person.films, p.person.episodes)).collect();
    assert_eq!(seen, [("ada", 1, 0), ("bo", 0, 2), ("cy", 0, 0)]);
    assert_eq!(m.amounts().unwrap(), Amounts { hearts: 2, lists: 2, collections: 1 });
    // The films lie in other places there and here.
    assert!(o.folders.iter().all(|f| f.have.is_some() && !f.there), "{:?}", o.folders);
    let plan = Plan { people: o.people.iter().map(|p| (p.person.id.clone(), p.choice.clone())).collect(), hand: true, ..Plan::default() };
    let state = m.go(&plan, &home).unwrap();
    println!("{state:?}");
    assert!(state.done && state.problems.is_empty() && m.left().is_empty(), "{:?} {:?}", state.problems, m.left());

    let who = |name: &str| home.people().into_iter().find(|p| p.1 == name).unwrap().0;
    let film = |name: &str| format!("{SID}:1:{}", &item(name).id[..16]);
    let v = |k: &str| home.mine.get(k).map(|(t, v)| (t, serde_json::from_str::<Value>(&v).unwrap())).unwrap_or_else(|| panic!("no {k}"));
    let (t, x) = v(&format!("seen|0|{}", film("Metropolis")));
    assert_eq!((t, &x["done"], &x["pos"]), (1_714_763_553_000, &json!(true), &json!(700)));
    let (t, x) = v(&format!("seen|0|{}", film("Nosferatu")));
    assert_eq!((t, &x["done"], &x["pos"], &x["len"]), (1_717_272_000_000, &json!(false), &json!(300), &json!(600)));
    let (bo, cy) = (who("bo"), who("cy"));
    let of_bo = home.mine.keys(&format!("seen|{bo}|"));
    assert!(of_bo.len() == 2 && of_bo[0].ends_with("|1x1") && of_bo[1].ends_with("|1x2"), "{of_bo:?}");
    assert_eq!(home.mine.keys(&format!("list|{bo}|")).len(), 2);
    assert_eq!((home.mine.keys(&format!("play|{bo}|")).len(), home.mine.keys("play|").len()), (2, 2), "both lists are Bo's, also the open one");
    let l = v(&format!("limit|{cy}")).1;
    assert_eq!((&l["age"], &l["unrated"], &l["groups"][format!("{SID}:1")]["mode"]), (&json!(7), &json!(false), &json!("only")));
    let c = item("Silent ones");
    assert_eq!((c.sort, c.members.len()), (Sort::Collection, 2));

    // Again: nothing new.
    let (all, puts) = (home.mine.all(), home.mine.puts.load(SeqCst));
    m.go(&plan, &home).unwrap();
    assert!(home.mine.all() == all && home.mine.puts.load(SeqCst) == puts && home.mine.made.load(SeqCst) == 1);

    // Seen there once more, later.
    let a = there(&at, "", "POST", "/Users/AuthenticateByName", r#"{"Username":"ada","Pw":"lamp"}"#);
    let (token, ada) = (a["AccessToken"].as_str().unwrap().to_string(), a["User"]["Id"].as_str().unwrap().to_string());
    let l = there(&at, &token, "GET", &format!("/Items?userId={ada}&recursive=true&includeItemTypes=Movie&filters=IsPlayed"), "");
    let film_there = l["Items"][0]["Id"].as_str().unwrap().to_string();
    let played = |date: &str| there(&at, &token, "POST", &format!("/UserPlayedItems/{film_there}?userId={ada}&datePlayed={date}"), "");
    played("2025-01-02T03:04:05.000Z");
    m.go(&plan, &home).unwrap();
    assert_eq!(v(&format!("seen|0|{}", film("Metropolis"))).0, 1_735_787_045_000);
    // And here after that.
    home.mine.set(&format!("seen|0|{}", film("Metropolis")), 1_735_787_045_001, r#"{"pos":5}"#);
    m.go(&plan, &home).unwrap();
    assert_eq!(v(&format!("seen|0|{}", film("Metropolis"))).1, json!({"pos": 5}));
    played("2024-05-03T19:12:33.000Z");

    // A key of the owner, and somebody who is gone before the run.
    there(&at, &token, "POST", "/Auth/Keys?app=moving-real", "");
    let keys = there(&at, &token, "GET", "/Auth/Keys", "");
    let key = keys["Items"].as_array().unwrap().iter().find(|k| k["AppName"] == "moving-real").unwrap()["AccessToken"].as_str().unwrap().to_string();
    m.sign_in(&SignIn::Key(key.clone())).unwrap();
    let dot = there(&at, &token, "POST", "/Users/New", r#"{"Name":"dot","Password":"wick"}"#)["Id"].as_str().unwrap().to_string();
    assert_eq!(m.overview(&home).unwrap().people.len(), 4);
    there(&at, &token, "DELETE", &format!("/Users/{dot}"), "");
    let state = m
        .go(
            &Plan {
                people: BTreeMap::from([(dot, Choice::New { name: "Dot".into(), face: "".into(), color: "".into(), kids: false }), (ada.clone(), Choice::Is { who: "0".into() })]),
                ..Plan::default()
            },
            &home,
        )
        .unwrap();
    assert!(state.done && state.problems.len() == 1 && state.problems[0].contains("no longer on Jellyfin"), "{state:?}");
    there(&at, &token, "DELETE", &format!("/Auth/Keys/{key}"), "");
    assert!(m.go(&plan, &home).unwrap_err().words.contains("Sign in again"));

    // Quick Connect, where it is on.
    match m.code() {
        Ok(c) => {
            assert!(!m.coded().unwrap());
            there(&at, &token, "POST", &format!("/QuickConnect/Authorize?code={}&userId={ada}", c.code), "");
            assert!(m.coded().unwrap());
            assert_eq!(m.overview(&home).unwrap().people.len(), 3);
            println!("Quick Connect works");
        }
        Err(e) => println!("Quick Connect: {e}"),
    }
    // The token that was made for this is given back.
    let devices = || there(&at, &token, "GET", "/Devices", "")["Items"].as_array().unwrap().iter().filter(|d| d["AppName"] == "LectusPlay").count();
    println!("devices before {} ", devices());
    m.leave();
    println!("devices after {}", devices());
    home.library.stop();
    let _ = std::fs::remove_dir_all(dir);
}
