use super::*;
use crate::keep::Keep;
use crate::records::Json;
use crate::{Options, Running, start};
use std::collections::BTreeMap;

const TV: &str = "00112233aabbccdd";
const BROWSER: &str = "ffeeddccbbaa9988";

pub fn dir(n: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("lp-care-{n}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}
fn run(d: &Path) -> Running {
    start(Options { data: d.into(), port: 0, name: "x".into(), films: vec![] }).unwrap()
}
fn say(port: u16, line: &str, token: &str, body: &[u8]) -> (u16, Vec<u8>) {
    let mut c = TcpStream::connect(("127.0.0.1", port)).unwrap();
    c.write_all(format!("{line} HTTP/1.1\r\nAuthorization: Bearer {token}\r\nContent-Length: {}\r\n\r\n", body.len()).as_bytes()).unwrap();
    c.write_all(body).unwrap();
    let mut b = vec![];
    io::Read::read_to_end(&mut c, &mut b).unwrap();
    let head = b.windows(4).position(|w| w == b"\r\n\r\n").unwrap_or(0);
    (std::str::from_utf8(&b[9..12]).unwrap().parse().unwrap(), b[head + 4..].to_vec())
}
fn j(port: u16, line: &str, token: &str, body: Value) -> (u16, Value) {
    let (c, b) = say(port, line, token, body.to_string().as_bytes());
    (c, serde_json::from_slice(&b).unwrap_or_default())
}
fn join(port: u16, id: &str) -> String {
    let (c, a) = j(port, "POST /v1/join", "", json!({"code": "", "device": {"id": id, "name": "TV", "kind": "tv"}}));
    assert_eq!(c, 200, "{a}");
    a["token"].as_str().unwrap().into()
}
fn put(port: u16, t: &str, k: &str, v: Value) -> Value {
    let (c, a) = j(port, "POST /v1/sync", t, json!({"since": 1u64 << 50, "set": [{"k": k, "t": now(), "v": v}]}));
    assert_eq!(c, 200, "{a}");
    a
}
fn all(port: u16, t: &str) -> BTreeMap<String, Value> {
    let a = j(port, "POST /v1/sync", t, json!({"since": 0, "set": []})).1;
    a["set"].as_array().unwrap().iter().filter(|r| !r["v"].is_null()).map(|r| (r["k"].as_str().unwrap().into(), r["v"].clone())).collect()
}
/// Home stops and starts with what was put back; the port stays, and whoever asks waits.
fn anew(d: &Path) {
    let since = Instant::now();
    while !d.join("care/put-back.json").exists() || d.join("care/back").exists() {
        assert!(since.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(20));
    }
}
fn tree(d: &Path) -> BTreeMap<String, Vec<u8>> {
    pack::all(d).into_iter().map(|n| (n.clone(), fs::read(d.join(n)).unwrap())).collect()
}
fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for e in fs::read_dir(from).unwrap().flatten() {
        if e.path().is_dir() {
            copy_tree(&e.path(), &to.join(e.file_name()))
        } else {
            let _ = fs::copy(e.path(), to.join(e.file_name())).unwrap();
        }
    }
}
fn person(name: &str, admin: bool) -> Value {
    json!({"name": name, "admin": admin, "kids": false})
}

#[test]
fn there_and_back() {
    let d = dir("back");
    let r = run(&d);
    let p = r.port();
    let t = join(p, TV);
    put(p, &t, "person|0", person("Ada", true));
    put(p, &t, "list|0|x:1:lamp|", json!({"on": true}));
    fs::create_dir_all(d.join("library/pictures/own")).unwrap();
    fs::write(d.join("library/pictures/own/a.jpg"), "a picture").unwrap();
    fs::write(d.join("library/hand.jsonl"), "{}\n").unwrap();
    // Subtitles somebody brought, and what is fetched again.
    let words = format!("library/words/{}.srt", "0a".repeat(16));
    for f in [words.as_str(), "library/podcasts/feed.json"] {
        fs::create_dir_all(d.join(f).parent().unwrap()).unwrap();
        fs::write(d.join(f), "1").unwrap();
    }
    // Not from just anybody.
    assert_eq!((j(p, "GET /v1/care/copies", "", Value::Null).0, j(p, "POST /v1/care/copies", "0", json!({})).0), (401, 401));
    let (c, a) = j(p, "POST /v1/care/copies", &t, json!({}));
    assert_eq!((c, a["copies"].as_array().unwrap().len(), a["weekly"].as_bool()), (200, 1, Some(true)), "{a}");
    let id = a["copies"][0]["id"].as_str().unwrap().to_string();
    // Afterwards much is changed, and one more device joins.
    put(p, &t, "person|1", person("Bo", false));
    put(p, &t, "person|0", person("Eve", true));
    put(p, &t, "list|0|x:1:lamp|", Value::Null);
    fs::remove_dir_all(d.join("library/podcasts")).unwrap();
    fs::remove_file(d.join(&words)).unwrap();
    fs::remove_file(d.join("library/pictures/own/a.jpg")).unwrap();
    fs::write(d.join("library/pictures/own/b.jpg"), "another").unwrap();
    let before = j(p, "POST /v1/sync", &t, json!({"since": 0, "set": []})).1["rev"].as_i64().unwrap();
    assert_eq!(j(p, "POST /v1/care/copies/lectusplay-x.copy/back", &t, json!({})).0, 404);
    assert_eq!(j(p, &format!("POST /v1/care/copies/{id}/back"), &t, json!({})), (200, json!({"again": true})));
    anew(&d);
    let now = all(p, &t);
    assert!(now.contains_key("list|0|x:1:lamp|") && !now.contains_key("person|1"), "{now:?}");
    // The admin stays the one of now. What came since is told to devices that know everything up to then.
    assert_eq!(now["person|0"]["name"], "Eve");
    let news = j(p, "POST /v1/sync", &t, json!({"since": before, "set": []})).1;
    assert!(news["rev"].as_i64().unwrap() > before && news["set"].as_array().unwrap().iter().any(|r| r["k"] == "person|1" && r["v"].is_null()), "{news}");
    assert_eq!((fs::read(d.join("library/pictures/own/a.jpg")).unwrap(), d.join("library/pictures/own/b.jpg").exists()), (b"a picture".to_vec(), true));
    assert!(fs::read(d.join(&words)).unwrap() == b"1" && !d.join("library/podcasts").exists());
    // The state before it is a copy, too, and leads back again.
    let a = j(p, "GET /v1/care/copies", &t, Value::Null).1;
    assert_eq!((a["copies"][0]["why"].as_str(), a["put_back"]["ok"].as_bool()), (Some("back"), Some(true)), "{a}");
    let id = a["copies"][0]["id"].as_str().unwrap();
    fs::remove_file(d.join("care/put-back.json")).unwrap();
    assert_eq!(j(p, &format!("POST /v1/care/copies/{id}/back"), &t, json!({})).0, 200);
    anew(&d);
    let now = all(p, &t);
    assert!(!now.contains_key("list|0|x:1:lamp|") && now["person|1"]["name"] == "Bo", "{now:?}");
    r.stop();
    fs::remove_dir_all(d).unwrap();
}

const AWAY: &str = r#"{"own":{"address":"https://films.example.org","on":true,"proxies":["172.18.0.0/16"]},"devices":{}}"#;

#[test]
fn to_another_computer() {
    let (d, e) = (dir("from"), dir("to"));
    let r = run(&d);
    let p = r.port();
    let t = join(p, TV);
    put(p, &t, "person|0", person("Ada", true));
    put(p, &t, "service|0123", json!({"user": "someone", "password": "invented"}));
    fs::write(d.join("library/settings.json"), "{}").unwrap();
    fs::write(d.join("away.json"), AWAY).unwrap();
    let a = j(p, "POST /v1/care/copies", &t, json!({})).1;
    let id = a["copies"][0]["id"].as_str().unwrap();
    let give = format!("POST /v1/care/copies/{id}/file");
    assert_eq!(j(p, &give, &t, json!({"password": "short"})).1["why"], "short");
    let (c, a) = j(p, &give, &t, json!({"password": "a long night"}));
    assert_eq!(c, 200, "{a}");
    // The address is good without a token, and once.
    let get = format!("GET {}", a["at"].as_str().unwrap());
    let (c, file) = say(p, &get, "", b"");
    assert_eq!((c, file.len() as u64, say(p, &get, "", b"").0), (200, a["bytes"].as_u64().unwrap(), 404));
    assert!(file.starts_with(lock::MARK) && !file.windows(8).any(|w| w == b"invented"));
    r.stop();

    let r = run(&e);
    let p = r.port();
    let t2 = join(p, BROWSER);
    put(p, &t2, "person|3", person("Nobody", false));
    let (c, a) = j(p, "POST /v1/care/bring", &t2, json!({"bytes": file.len()}));
    assert_eq!(c, 200, "{a}");
    let at = a["at"].as_str().unwrap().to_string();
    assert_eq!(j(p, &format!("POST {at}"), &t2, json!({"password": "a long night"})).1["why"], "more");
    let mut from = 0;
    for piece in file.chunks(200) {
        let (c, a) = say(p, &format!("PUT {at}?from={from}"), "", piece);
        from += piece.len();
        assert_eq!((c, a), (200, format!("{{\"got\":{from}}}").into_bytes()));
    }
    // One that was sent twice changes nothing.
    assert_eq!(say(p, &format!("PUT {at}?from=0"), "", &file[..200]).0, 409);
    assert_eq!(j(p, &format!("POST {at}"), &t2, json!({"password": "a long day"})).1["why"], "password");
    let (c, a) = j(p, &format!("POST {at}"), &t2, json!({"password": "a long night"}));
    assert_eq!((c, a["why"].as_str()), (200, Some("brought")), "{a}");
    assert_eq!(j(p, &format!("POST /v1/care/copies/{}/back", a["id"].as_str().unwrap()), &t2, json!({})).0, 200);
    anew(&e);
    // It is that home now: its devices are known here, and the one that brought it still is.
    let now = all(p, &t);
    assert!(now["person|0"]["name"] == "Ada" && now["service|0123"]["password"] == "invented" && !now.contains_key("person|3"), "{now:?}");
    assert_eq!(all(p, &t2).len(), now.len());
    // The address from outside is known, but switched off: here are other proxies.
    let own = j(p, "GET /v1/away", &t2, Value::Null).1["own"].clone();
    assert_eq!((own["address"].as_str(), own["on"].as_bool()), (Some("https://films.example.org"), Some(false)), "{own}");
    assert_eq!(copies::home_of(&d.join("home.jsonl")), copies::home_of(&e.join("home.jsonl")));
    assert!(!fs::read_dir(e.join("care")).unwrap().flatten().any(|f| f.file_name().to_str().unwrap().ends_with("part")));
    r.stop();
    fs::remove_dir_all(d).unwrap();
    fs::remove_dir_all(e).unwrap();
}

/// As 0.3.0 wrote it.
const OLD: &str = concat!(
    r#"{"home":"0f0e0d0c0b0a0908","made_up":"00112233445566778899aabbccddeeff","rev":4}"#,
    "\n",
    r#"{"device":"00112233aabbccdd","hash":"60e05bd1b195af2f94112fa7197a5c88289058840ce7c6df9693756bc6250f55","kind":"tv","name":"TV","seen":1}"#,
    "\n",
    r#"{"k":"person|0","t":10,"v":{"admin":true,"kids":false,"name":"Ada"},"r":2}"#,
    "\n",
    r#"{"k":"list|0|x:1:lamp|","t":10,"v":{"on":true},"r":4}"#,
    "\n"
);

#[test]
fn an_older_version() {
    let d = dir("old");
    fs::write(d.join("home.jsonl"), OLD).unwrap();
    let r = run(&d);
    let (p, t) = (r.port(), &*"0".repeat(64));
    // Before the first start of this version there is a copy of what was there, to the letter.
    let a = j(p, "GET /v1/care/copies", t, Value::Null).1;
    let c = &a["copies"][0];
    assert_eq!((a["copies"].as_array().unwrap().len(), c["why"].as_str(), c["version"].as_str()), (1, Some("update"), Some("")), "{a}");
    let mut text = String::new();
    pack::read(&copies::find(&d.join("backup"), c["id"].as_str().unwrap()).unwrap(), &mut |n, f| {
        assert_eq!(n, "home.jsonl");
        f.read_to_string(&mut text).map(drop)
    })
    .unwrap();
    assert_eq!(text, OLD);
    put(p, t, "list|0|x:1:lamp|", Value::Null);
    let id = c["id"].as_str().unwrap();
    assert_eq!(j(p, &format!("POST /v1/care/copies/{id}/back"), t, json!({})).0, 200);
    anew(&d);
    assert_eq!(all(p, t)["list|0|x:1:lamp|"]["on"], true);
    r.stop();
    // Not another one at the next start, but at the first of yet another version.
    drop(run(&d));
    let n = |d: &Path| copies::list(&d.join("backup")).iter().filter(|c| c["why"] == "update").count();
    assert_eq!(n(&d), 1);
    fs::write(d.join("care/version"), "0.2.9").unwrap();
    drop(run(&d));
    assert_eq!((n(&d), fs::read_to_string(d.join("care/version")).unwrap()), (2, VERSION.into()));
    // The bare file of an older Home can be brought as it is.
    fs::write(d.join("x"), OLD).unwrap();
    let id = copies::bring(&d, &Set::default(), &d.join("x")).unwrap();
    assert_eq!(pack::about(&d.join("backup").join(id)).unwrap().home, "0f0e0d0c0b0a0908");
    fs::write(d.join("x"), &OLD[..300]).unwrap();
    assert!(copies::home_of(&d.join("x")).is_some(), "only the last line is cut off");
    fs::write(d.join("x"), OLD.replace(r#""kind""#, "kind")).unwrap();
    assert_eq!(copies::bring(&d, &Set::default(), &d.join("x")), Err(Bad::Broken));
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn only_whole_ones() {
    let d = dir("whole");
    fs::write(d.join("home.jsonl"), OLD).unwrap();
    let set = Set::default();
    let id = copies::make(&d, &set, "hand", "x", VERSION, None, "").unwrap();
    let good = fs::read(d.join("backup").join(&id)).unwrap();
    let was = tree(&d);
    let at = d.join("backup/lectusplay-20270101-000000-000-hand.copy");
    let mut bad = vec![b"".to_vec(), b"something else".to_vec(), good[..good.len() - 1].to_vec(), good[..good.len() / 2].to_vec(), good[..30].to_vec(), [&good[..], b"x"].concat()];
    for i in (18..good.len()).step_by(11) {
        let mut b = good.clone();
        b[i] ^= 4;
        bad.push(b);
    }
    for b in &bad {
        fs::write(&at, b).unwrap();
        // A few bits of the packing mean nothing: then it is still the same, to the letter.
        match back::stage(&d, &at) {
            // The bit may be in the number of the version, which is read first.
            Err(e) => assert!(matches!(e, Bad::Broken | Bad::Newer(_)), "{e:?}"),
            Ok(_) => assert_eq!(fs::read(d.join("care/back.part/files/home.jsonl")).unwrap(), OLD.as_bytes()),
        }
    }
    assert!(copies::list(&d.join("backup"))[0]["id"].is_string());
    // Newer ones, by the program and by the form.
    let about = |v: &str| pack::About { home: "0f0e0d0c0b0a0908".into(), version: v.into(), made: 5, ..Default::default() };
    pack::write(&at, &about("99.0.1"), &[("home.jsonl".into(), d.join("home.jsonl"))]).unwrap();
    assert_eq!(back::stage(&d, &at), Err(Bad::Newer("99.0.1".into())));
    fs::write(&at, b"LectusPlay copy 2\nwho knows").unwrap();
    assert_eq!(back::stage(&d, &at), Err(Bad::Newer(String::new())));
    // Without records it is none. What does not belong into one is never written.
    pack::write(&at, &about(""), &[("web-key".into(), d.join("home.jsonl"))]).unwrap();
    assert_eq!(back::stage(&d, &at), Err(Bad::Broken));
    let l = ["home.jsonl", "../out", "/etc/x", "moving/../../out.json", "library/pictures/own/.x", "apps/x.apk"].map(|n| (n.to_string(), d.join("home.jsonl")));
    pack::write(&at, &about(""), &l).unwrap();
    back::stage(&d, &at).unwrap();
    assert_eq!(tree(&d.join("care/back.part/files")).len(), 1);
    assert!(!d.join("care/out").exists() && !d.join("care/back.part/out").exists() && !d.join("care/back.part/files/apps").exists());
    assert_eq!(tree(&d), was);
    fs::remove_dir_all(d).unwrap();
}

/// Whatever was done when the power went: afterwards it is all of the old or all of the new.
#[test]
fn killed_at_any_moment() {
    let d = dir("kill");
    fs::write(d.join("home.jsonl"), OLD).unwrap();
    fs::create_dir_all(d.join("library/pictures/own")).unwrap();
    fs::write(d.join("library/pictures/own/a.jpg"), "a").unwrap();
    fs::write(d.join("library/hand.jsonl"), "then").unwrap();
    let id = copies::make(&d, &Set::default(), "hand", "x", VERSION, None, "").unwrap();
    fs::write(d.join("home.jsonl"), OLD.replace("Ada", "Eve") + "{\"k\":\"person|1\",\"t\":10,\"v\":{\"admin\":false,\"kids\":false,\"name\":\"Bo\"},\"r\":5}\n").unwrap();
    fs::write(d.join("library/hand.jsonl"), "now").unwrap();
    let was = tree(&d);
    // While it is unpacked: nothing happened.
    back::stage(&d, &d.join("backup").join(id)).unwrap();
    assert!(!back::finish(&d, "x").unwrap() && tree(&d) == was);
    back::decide(&d).unwrap();
    let at = |n: &str| {
        let to = d.with_extension(n);
        let _ = fs::remove_dir_all(&to);
        copy_tree(&d, &to);
        to
    };
    let end = |d: &Path| {
        assert!(back::finish(d, "x").unwrap() && !back::finish(d, "x").unwrap());
        assert!(!d.join("care/back").exists() && !d.join("care/back.gone").exists());
        let k = Keep::open(d, "x").unwrap();
        let r = (k.value("person|0"), k.value("person|1"), k.value("list|0|x:1:lamp|"), fs::read(d.join("library/hand.jsonl")).unwrap(), fs::read(d.join("library/pictures/own/a.jpg")).unwrap());
        fs::remove_dir_all(d).unwrap();
        r
    };
    let (one, two) = (at("one"), at("two"));
    let good = end(&one);
    assert!(good.0.as_ref().unwrap().contains("Eve") && good.1.is_none() && good.2.is_some() && good.3 == b"then", "{good:?}");
    // The records were brought together, but not all was ready.
    back::ready(&two, "x", &two.join("care/back/files")).unwrap();
    let three = d.with_extension("three");
    let _ = fs::remove_dir_all(&three);
    copy_tree(&two, &three);
    assert_eq!(end(&two), good);
    // After each file that found its place.
    fs::write(three.join("care/back/ready"), "").unwrap();
    let files = pack::all(&three.join("care/back/files"));
    assert_eq!(files.len(), 3);
    for n in 0..=files.len() {
        let x = d.with_extension(format!("n{n}"));
        let _ = fs::remove_dir_all(&x);
        copy_tree(&three, &x);
        files[..n].iter().for_each(|f| back::move_to(&x.join("care/back/files").join(f), &x.join(f)).unwrap());
        assert_eq!(end(&x), good, "{n}");
    }
    // Records that cannot be read any more: nothing is touched, and it is given up.
    fs::remove_file(d.join("care/back/files/home.jsonl")).unwrap();
    fs::create_dir(d.join("care/back/files/home.jsonl")).unwrap();
    assert!(back::finish(&d, "x").is_err() && !d.join("care/back").exists());
    assert_eq!(fs::read(d.join("library/hand.jsonl")).unwrap(), b"now");
    fs::remove_dir_all(d).unwrap();
    fs::remove_dir_all(three).unwrap();
}

#[test]
fn ways_from_outside() {
    let d = dir("away");
    let set = Set::default();
    fs::write(d.join("home.jsonl"), OLD).unwrap();
    fs::write(d.join("away.json"), AWAY).unwrap();
    let id = copies::make(&d, &set, "hand", "x", VERSION, None, "").unwrap();
    let copy = d.join("backup").join(id);
    let back = |to: &Path, now: Option<&str>| {
        fs::write(to.join("home.jsonl"), if to == d { OLD.into() } else { OLD.replace("0f0e0d0c0b0a0908", "ffffffffffffffff") }).unwrap();
        if let Some(n) = now {
            fs::write(to.join("away.json"), n).unwrap();
        }
        back::stage(to, &copy).unwrap();
        back::decide(to).unwrap();
        back::finish(to, "x").unwrap();
        let j: Value = serde_json::from_slice(&fs::read(to.join("away.json")).unwrap()).unwrap();
        (j["own"]["address"].as_str().unwrap_or("").to_string(), j["own"]["on"].as_bool())
    };
    let other = AWAY.replace("films", "other");
    // The same home: as it is now. Another one: off, unless it has one of its own.
    assert_eq!(back(&d, Some(&other)), ("https://other.example.org".into(), Some(true)));
    let e = dir("away-e");
    assert_eq!(back(&e, None), ("https://films.example.org".into(), Some(false)));
    assert_eq!(back(&e, Some("not to be read")), ("https://films.example.org".into(), Some(false)));
    assert_eq!(back(&e, Some(&other)), ("https://other.example.org".into(), Some(true)));
    fs::remove_dir_all(d).unwrap();
    fs::remove_dir_all(e).unwrap();
}

/// They are not locked, so nobody else on this computer may read them.
#[cfg(unix)]
#[test]
fn only_for_its_own_user() {
    use std::os::unix::fs::PermissionsExt;
    let d = dir("mode");
    let mode = |p: &Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
    fs::write(d.join("home.jsonl"), OLD).unwrap();
    fs::set_permissions(d.join("home.jsonl"), PermissionsExt::from_mode(0o644)).unwrap();
    // One of its own that was open to all is closed, too.
    fs::create_dir(d.join("backup")).unwrap();
    fs::set_permissions(d.join("backup"), PermissionsExt::from_mode(0o755)).unwrap();
    let e = dir("mode-e");
    let far = e.join("copies").to_str().unwrap().to_string();
    copies::fits(&d, &far).unwrap();
    for set in [Set::default(), Set { folder: far, ..Set::default() }] {
        let at = set.at(&d);
        copies::make(&d, &set, "hand", "x", VERSION, None, "").unwrap();
        copies::bring(&d, &set, &d.join("home.jsonl")).unwrap();
        let one = fs::read_dir(&at).unwrap().flatten().next().unwrap().path();
        fs::copy(one, d.join("open")).unwrap();
        fs::set_permissions(d.join("open"), PermissionsExt::from_mode(0o644)).unwrap();
        copies::bring(&d, &set, &d.join("open")).unwrap();
        assert_eq!((mode(&at), fs::read_dir(&at).unwrap().count()), (0o700, 3));
        assert!(fs::read_dir(&at).unwrap().flatten().all(|f| mode(&f.path()) == 0o600));
    }
    fs::remove_dir_all(d).unwrap();
    fs::remove_dir_all(e).unwrap();
}

#[test]
fn five_and_a_folder() {
    let (d, e) = (dir("five"), dir("disk"));
    let r = run(&d);
    let p = r.port();
    let t = join(p, TV);
    fs::write(e.join("mine.txt"), "x").unwrap();
    for (f, why) in [("somewhere", "folder"), ("/nowhere/at/all", "folder"), (d.join("library").to_str().unwrap(), "folder")] {
        assert_eq!(j(p, "PUT /v1/care/copies", &t, json!({"folder": f})).1["why"], why, "{f}");
    }
    let (c, a) = j(p, "PUT /v1/care/copies", &t, json!({"folder": e.join("copies"), "weekly": false}));
    assert!(a["locked"] == false && a["words"].as_str().unwrap().contains("not locked"));
    assert_eq!((c, a["weekly"].as_bool(), a["there"].as_bool()), (200, Some(false), Some(true)), "{a}");
    fs::write(e.join("copies/lectusplay-notes-hand.copy"), "not one of these").unwrap();
    let first = j(p, "POST /v1/care/copies", &t, json!({})).1["copies"][0]["id"].as_str().unwrap().to_string();
    for _ in 0..6 {
        assert_eq!(j(p, "POST /v1/care/copies", &t, json!({})).0, 200);
    }
    let l = j(p, "GET /v1/care/copies", &t, Value::Null).1["copies"].as_array().unwrap().clone();
    assert!(l.len() == 5 && l.iter().all(|c| c["id"] != *first), "{l:?}");
    // The oldest is put back: it stays although one of today is made.
    let old = l[4]["id"].as_str().unwrap();
    assert_eq!(j(p, &format!("POST /v1/care/copies/{old}/back"), &t, json!({})).0, 200);
    anew(&d);
    assert!(e.join("copies").join(old).exists());
    assert_eq!(j(p, &format!("DELETE /v1/care/copies/{old}"), &t, Value::Null).0, 200);
    assert!(!e.join("copies").join(old).exists() && e.join("mine.txt").exists() && e.join("copies/lectusplay-notes-hand.copy").exists());
    // The disk is not there: it says so, and makes no folder in its place.
    fs::rename(e.join("copies"), e.join("off")).unwrap();
    let (c, a) = j(p, "POST /v1/care/copies", &t, json!({}));
    assert_eq!((c, a["why"].as_str(), e.join("copies").exists()), (400, Some("disk"), false), "{a}");
    r.stop();
    fs::remove_dir_all(d).unwrap();
    fs::remove_dir_all(e).unwrap();
}

#[test]
fn nobody_comes_back_in() {
    let d = dir("rights");
    let k = Keep::open(&d, "x").unwrap();
    k.join("", "", TV, "TV", "tv").unwrap();
    // With times of their own: of two changes in the same millisecond the greater text wins, not the later one.
    let began = now() - 1000;
    let set = |k: &Keep, key: &str, after: i64, v: Value| drop(k.sync(0, &[Json::read(&json!({"k": key, "t": began + after, "v": v}).to_string()).unwrap()]).unwrap());
    set(&k, "person|0", 0, person("Ada", true));
    set(&k, "person|1", 0, person("Bo", false));
    set(&k, "pin|1", 0, json!({"p": "old"}));
    k.set_admin(TV, "1", true).unwrap();
    let id = copies::make(&d, &Set::default(), "hand", "x", VERSION, Some(&k), "").unwrap();
    k.set_admin(TV, "1", false).unwrap();
    set(&k, "pin|1", 1, json!({"p": "new"}));
    drop(k);
    back::stage(&d, &d.join("backup").join(id)).unwrap();
    back::decide(&d).unwrap();
    back::finish(&d, "x").unwrap();
    let k = Keep::open(&d, "x").unwrap();
    assert_eq!((k.admins(), k.value("pin|1").unwrap().contains("new")), (vec!["0".to_string()], true));
    fs::remove_dir_all(d).unwrap();
}

/// Each call needs what it needs, whatever way a program sends its key; and from the moment it is taken back it is nothing.
#[test]
fn keys() {
    let d = dir("keys");
    let r = run(&d);
    let p = r.port();
    let t = join(p, TV);
    put(p, &t, "person|0", person("Ada", true));
    let make = |rights: Value| {
        let (c, k) = j(p, "POST /v1/care/keys", &t, json!({"name": "Garden screen", "rights": rights}));
        assert_eq!(c, 200, "{k}");
        (k["id"].as_str().unwrap().to_string(), k["key"].as_str().unwrap().to_string())
    };
    let ((id, now), (_, read), (_, play), (_, every)) = (make(json!(["now"])), make(json!(["read"])), make(json!(["play"])), make(json!(["all"])));
    let list = j(p, "GET /v1/care/keys", &t, Value::Null).1;
    assert!(list["keys"].as_array().unwrap().len() == 4 && [&now, &read, &every].iter().all(|k| !list.to_string().contains(k.as_str())), "{list}");
    assert!(!fs::read_to_string(d.join("care/keys.json")).unwrap().contains(&now));
    let code = |line: &str, k: &str| j(p, line, k, json!({"since": 0, "set": [], "name": "x", "rights": ["all"], "device": {}})).0;
    for (line, want) in [
        ("GET /v1/care/watched", [200, 403, 403, 200]),
        ("GET /media/Items", [403, 200, 200, 200]),
        ("GET /media/Items/no/Download", [403, 403, 404, 404]),
        ("GET /v1/library", [403, 403, 403, 200]),
        ("GET /v1/care/log", [403, 403, 403, 200]),
        ("POST /v1/sync", [403, 403, 403, 200]),
        // What gives others a way in is for no key.
        ("POST /v1/care/keys", [403; 4]),
        ("GET /v1/care//keys", [403; 4]),
        ("POST /v1/code", [403; 4]),
        ("PUT /v1/logins/0", [403; 4]),
        ("PUT /v1/admins/5", [403; 4]),
        ("GET /v1/wait?since=0", [403; 4]),
        ("GET /v1/openapi", [200; 4]),
    ] {
        assert_eq!([&now, &read, &play, &every].map(|k| code(line, k)), want, "{line}");
    }
    let ask = |head: &str| crate::web::tests::ask(p, &format!("GET {head}\r\n\r\n")).0;
    assert_eq!(ask(&format!("/media/Items HTTP/1.1\r\nX-Emby-Token: {read}")), 200);
    assert_eq!(ask(&format!("/media/Items?api_key={read} HTTP/1.1")), 200);
    assert_eq!(ask(&format!("/media/Sessions HTTP/1.1\r\nAuthorization: MediaBrowser Client=\"x\", Token=\"{now}\"")), 200);
    assert_eq!(ask(&format!("/v1/library?token={every} HTTP/1.1")), 200);
    // Other rights count at once, and so does taking it back; also after a new start.
    assert_eq!(j(p, &format!("PUT /v1/care/keys/{id}"), &t, json!({"rights": ["read"]})).1["rights"], json!(["read"]));
    assert_eq!((code("GET /v1/care/watched", &now), code("GET /media/Items", &now)), (403, 200));
    assert_eq!(j(p, &format!("DELETE /v1/care/keys/{id}"), &t, json!({})).0, 200);
    assert_eq!((code("GET /media/Items", &now), code("GET /v1/library", &now), code("GET /v1/library", "lectus-0")), (401, 401, 401));
    drop(r);
    let r = run(&d);
    let used = j(r.port(), "GET /v1/care/keys", &t, Value::Null).1;
    assert!(used["keys"].as_array().unwrap().iter().all(|k| k["used"].as_i64() > Some(0)), "{used}");
    assert_eq!((j(r.port(), "GET /media/Items", &read, Value::Null).0, j(r.port(), "GET /media/Items", &now, Value::Null).0), (200, 401));
    drop(r);
    fs::remove_dir_all(&d).unwrap();
}
