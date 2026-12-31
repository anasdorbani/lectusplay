//! Two devices and the real server of apps/home. Build it first: apps/r.sh home cargo build --release
use lectusplay_core::*;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

struct Server(Child, String, PathBuf);
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
fn dir(n: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("lp-two-{n}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}
fn serve(d: PathBuf, port: u16) -> Option<Server> {
    let p = concat!(env!("CARGO_MANIFEST_DIR"), "/../home/target/release/lectusplay-home");
    let Ok(mut c) = Command::new(p).env("HOME_DATA", &d).env("HOME_PORT", port.to_string()).stdout(Stdio::piped()).spawn() else {
        eprintln!("SKIPPED: there is no {p}");
        return None;
    };
    let mut l = String::new();
    BufReader::new(c.stdout.take().unwrap()).read_line(&mut l).unwrap();
    let port = l.split("port ").nth(1).unwrap().split(',').next().unwrap().to_string();
    Some(Server(c, format!("127.0.0.1:{port}"), d))
}
fn change(k: &str, v: &str) -> HomeChange {
    HomeChange { key: k.into(), value: (!v.is_empty()).then(|| v.into()), ..Default::default() }
}
fn keys(l: &[HomeRecord]) -> Vec<&str> {
    l.iter().map(|r| r.key.as_str()).collect()
}

#[test]
fn two_devices() {
    let d = dir("a");
    let Some(s) = serve(d.join("home"), 0) else { return };
    let at = &s.1;
    let (a, b) = (Home::open(&d.join("a")).unwrap(), Home::open(&d.join("b")).unwrap());
    assert!(!a.status().joined && a.sync() == Err(HomeProblem::Gone));
    assert_eq!(a.ask_in(at, "Mac", "computer"), Err(HomeProblem::New));
    a.join(at, "", "", "Mac", "computer").unwrap();
    assert_eq!(b.join(at, "123", "", "Phone", "phone"), Err(HomeProblem::Code));
    let c = a.code().unwrap();
    b.join(at, "", &c.key, "Phone", "phone").unwrap();
    let l = a.devices().unwrap();
    assert_eq!((l.len(), l.iter().find(|x| x.this).unwrap().name.as_str()), (2, "Mac"));
    // The answer as it came, also when it is a no.
    assert_eq!(a.plain("GET", "/v1/admins", "").unwrap().0, 200);
    let (code, words) = a.plain("PUT", "/v1/care/copies", r#"{"folder":"not a folder"}"#).unwrap();
    assert!(code == 400 && words.contains("\"words\""), "{code} {words}");
    assert_eq!(a.plain("GET", "/media/System/Info", "").unwrap().0, 200);
    for bad in ["/v1/x y", "/web/me", "/media", "http://127.0.0.1/v1/hello", ""] {
        assert_eq!(a.plain("GET", bad, ""), Err(HomeProblem::Other), "{bad}");
    }

    a.put(vec![change("seen|0|s:1:1", r#"{"pos":100,"len":5000}"#), change("list|0|s:1:2", "{}")]);
    assert_eq!(a.status().waiting, 2);
    assert_eq!(a.sync().unwrap(), []);
    assert!(a.status().waiting == 0 && a.status().same > 0);
    // Whoever waits hears of it.
    let cancel = Cancel::new();
    let n = b.wait(&[], None, 0, 0, &cancel).unwrap();
    assert!(n.news && n.came.is_empty());
    let got = b.sync().unwrap();
    assert_eq!(keys(&got), ["list|0|s:1:2", "seen|0|s:1:1"]);
    assert_eq!(got[1].value.as_deref(), Some(r#"{"len":5000,"pos":100}"#));
    assert_eq!(b.sync().unwrap(), []);

    // Both change the same thing while Home is away: the later one wins on both. A new start loses nothing.
    let port: u16 = at.rsplit_once(':').unwrap().1.parse().unwrap();
    let (at, home) = (at.clone(), s.2.clone());
    drop(s);
    a.put(vec![change("seen|0|s:1:1", r#"{"pos":200}"#), change("list|0|s:1:2", "")]);
    std::thread::sleep(Duration::from_millis(5));
    b.put(vec![change("seen|0|s:1:1", r#"{"pos":300}"#), change("list|0|s:1:9", "{}")]);
    assert_eq!((a.sync(), a.status().waiting), (Err(HomeProblem::Away), 2));
    drop(a);
    let a = Home::open(&d.join("a")).unwrap();
    assert_eq!(a.status().waiting, 2);
    let s = serve(home, port).unwrap();
    b.sync().unwrap();
    assert_eq!(keys(&a.sync().unwrap()), ["list|0|s:1:9", "seen|0|s:1:1"]);
    assert_eq!(keys(&b.sync().unwrap()), ["list|0|s:1:2"]);
    let same = |x: &Home| x.records().into_iter().map(|r| (r.key, r.value)).collect::<Vec<_>>();
    assert_eq!(same(&a), same(&b));
    assert!(same(&a).contains(&("seen|0|s:1:1".into(), Some(r#"{"pos":300}"#.into()))) && same(&a).contains(&("list|0|s:1:2".into(), None)));

    // What was there before it joined does not beat what is newer; a change always does, whatever the clock says.
    a.put(vec![HomeChange { time: 5, before: true, ..change("seen|0|s:1:1", r#"{"pos":1}"#) }]);
    assert_eq!(a.status().waiting, 0);
    a.put(vec![HomeChange { time: 5, ..change("seen|0|s:1:1", r#"{"pos":2}"#) }]);
    a.sync().unwrap();
    assert_eq!(b.sync().unwrap()[0].value.as_deref(), Some(r#"{"pos":2}"#));

    // A kind that is off neither goes nor comes, and comes whole when it is on again.
    b.takes_part("seen", false);
    a.put(vec![change("seen|0|s:1:5", r#"{"pos":5}"#), change("last|0", r#"{"title":"s:0:1"}"#), change("list|0|s:1:7", "{}")]);
    a.sync().unwrap();
    b.put(vec![change("seen|0|s:1:6", r#"{"pos":6}"#)]);
    assert_eq!(keys(&b.sync().unwrap()), ["list|0|s:1:7"]);
    assert_eq!(a.sync().unwrap(), []);
    b.takes_part("seen", true);
    assert_eq!(keys(&b.sync().unwrap()), ["last|0", "seen|0|s:1:1", "seen|0|s:1:5"]);

    // A third one asks; the first to answer decides.
    let c = Home::open(&d.join("c")).unwrap();
    let q = c.ask_in(&at, "Fire TV", "tv").unwrap();
    let HomeNews { asks, last, .. } = a.wait(&[], None, 0, 0, &cancel).unwrap();
    assert_eq!((asks[0].name.as_str(), asks[0].kind.as_str(), &asks[0].digits), ("Fire TV", "tv", &q.digits));
    assert_eq!(a.asked(&q.ask).unwrap(), asks[0]);
    std::thread::scope(|t| {
        let w = t.spawn(|| c.let_in(&q, &cancel));
        std::thread::sleep(Duration::from_millis(100));
        a.answer(&q.ask, true).unwrap();
        assert_eq!(b.answer(&q.ask, false), Err(HomeProblem::Refused));
        w.join().unwrap().unwrap();
    });
    // The others hear who came, once.
    let n = a.wait(&[], last, 0, 0, &cancel).unwrap();
    assert_eq!(n.came, [HomeCame { name: "Fire TV".into(), kind: "tv".into() }]);
    assert!(n.last > last && c.wait(&[], last, 0, 0, &cancel).unwrap().came.is_empty());
    assert!(!c.sync().unwrap().is_empty());
    let q = c.ask_in(&at, "Again", "tv").unwrap();
    b.answer(&q.ask, false).unwrap();
    assert_eq!(c.let_in(&q, &cancel), Err(HomeProblem::Refused));

    // Let go: it hears of it, and keeps only its own name.
    let id = b.status().device;
    a.let_go(&id).unwrap();
    assert_eq!(b.sync(), Err(HomeProblem::Gone));
    assert!(b.status().removed && !b.status().joined && b.records().is_empty() && b.status().device == id);
    a.leave();
    assert!(!a.status().joined && !a.status().removed);
    assert_eq!(c.devices().unwrap().len(), 1);

    // Another computer took the address: it never gets the token.
    drop(s);
    let other = serve(dir("other"), port).unwrap();
    drop(c);
    assert_eq!(Home::open(&d.join("c")).unwrap().sync(), Err(HomeProblem::Other));
    drop(other);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn five_thousand() {
    let d = dir("many");
    let Some(s) = serve(d.join("home"), 0) else { return };
    let (a, b) = (Home::open(&d.join("a")).unwrap(), Home::open(&d.join("b")).unwrap());
    a.join(&s.1, "", "", "Mac", "computer").unwrap();
    let c = a.code().unwrap();
    b.join(&s.1, &c.digits, "", "Phone", "phone").unwrap();
    let v = |w: &str, i: usize| change(&format!("seen|0|{w}:1:{i}"), &format!(r#"{{"name":"A film with a name","icon":"http://pics.example/{i}.jpg","pos":{i},"len":5400}}"#));
    a.put((0..5000).map(|i| v("a", i)).collect());
    b.put((0..5000).map(|i| v("b", i)).collect());
    let t = std::time::Instant::now();
    a.sync().unwrap();
    assert_eq!(b.sync().unwrap().len(), 5000);
    assert_eq!(a.sync().unwrap().len(), 5000);
    println!("10,000 records both ways in {:?}", t.elapsed());
    assert_eq!((a.records().len(), b.records().len()), (10_000, 10_000));
    drop(a);
    assert_eq!(Home::open(&d.join("a")).unwrap().records().len(), 10_000);
    // Home was put back from an old copy: everything goes there once more.
    let port: u16 = s.1.rsplit_once(':').unwrap().1.parse().unwrap();
    let home = s.2.join("home.jsonl");
    drop(s);
    let old = std::fs::read_to_string(&home).unwrap();
    let old: String = old
        .lines()
        .filter(|l| !l.contains("\"rev\"") && (l.contains("device") || l.contains("a:1:7\"")))
        .chain([format!("{{\"home\":\"{}\"}}", id_of(&old)).as_str()])
        .map(|l| format!("{l}\n"))
        .collect();
    std::fs::write(&home, old).unwrap();
    let _s = serve(d.join("home"), port).unwrap();
    b.sync().unwrap();
    let a = Home::open(&d.join("a")).unwrap();
    a.sync().unwrap();
    assert_eq!((a.records().len(), a.status().waiting), (10_000, 0));
    let _ = std::fs::remove_dir_all(d);
}
fn id_of(file: &str) -> String {
    file.split("\"home\":\"").nth(1).unwrap()[..16].into()
}

#[test]
fn finding_it() {
    let d = dir("find");
    let Some(s) = serve(d.join("home"), 0) else { return };
    let port = s.1.rsplit_once(':').unwrap().1.parse().unwrap();
    let (found, last) = (std::sync::Mutex::new(vec![]), std::sync::Mutex::new((0, 0)));
    let t = std::time::Instant::now();
    find_home(&["127.0.0.1".into(), "8.8.8.8".into(), "nonsense".into(), "100.70.1.1".into()], port, &Cancel::new(), &|n, all, f| {
        let mut l = last.lock().unwrap();
        *l = (l.0.max(n), all);
        found.lock().unwrap().extend(f);
    });
    assert_eq!((found.lock().unwrap().len(), *last.lock().unwrap()), (1, (254, 254)), "every loopback address leads to the same one");
    assert!(t.elapsed() < Duration::from_secs(4));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn an_account_from_before() {
    let d = dir("account");
    let Some(s) = serve(d.join("home"), 0) else { return };
    let at = &s.1;
    let (a, b) = (Home::open(&d.join("a")).unwrap(), Home::open(&d.join("b")).unwrap());
    assert_eq!([HomeLogin::new(" ", "correct horse"), HomeLogin::new("Noor", "short")], [Err(HomeProblem::Name), Err(HomeProblem::Short)]);
    let (noor, ben) = (HomeLogin::new(" Noor ", "correct horse").unwrap(), HomeLogin::new("Ben", "123456").unwrap());
    assert_eq!(a.set_up(at, &noor, "4711", "tomcat", "Pink", "Mac", "computer").as_deref(), Ok("4711"));
    let all = a.sync().unwrap();
    assert!(all.iter().any(|r| r.key == "person|4711" && r.value.as_deref().is_some_and(|v| v.contains("tomcat") && v.contains("Pink"))), "{all:?}");
    a.put_login("7", &ben).unwrap();
    assert_eq!(b.set_up(at, &ben, "7", "", "", "Phone", "phone"), Err(HomeProblem::Own));
    assert_eq!([b.login(at, "noor", "correct horse", "Phone", "phone").as_deref(), b.login(at, "ben", "123456", "Phone", "phone").as_deref()], [Ok("4711"), Ok("7")]);
}

/// A Home without /v1/setup, as 0.1.0 was: that one says 401 there, another may say 404.
#[test]
fn a_home_from_before_the_setup() {
    use std::io::{Read, Write};
    for (code, said) in [(401, "{\"why\":\"token\"}"), (404, "{\"why\":\"path\"}"), (404, "nothing here")] {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let at = l.local_addr().unwrap().to_string();
        let old = std::thread::spawn(move || {
            let mut all: Vec<(String, String)> = vec![];
            for s in l.incoming() {
                let (mut s, mut b, mut part) = (s.unwrap(), String::new(), [0; 4096]);
                let body = loop {
                    let n = s.read(&mut part).unwrap();
                    b += std::str::from_utf8(&part[..n]).unwrap();
                    let Some((head, body)) = b.split_once("\r\n\r\n") else { continue };
                    let long: usize = head.lines().find_map(|l| l.strip_prefix("Content-Length: ")).unwrap().parse().unwrap();
                    if body.len() >= long {
                        break body.to_string();
                    }
                };
                let line = b.split(" HTTP").next().unwrap().to_string();
                let (code, say) = match line.as_str() {
                    "GET /v1/hello" => (200, "{\"app\":\"lectusplay-home\",\"v\":1,\"id\":\"0011223344556677\",\"name\":\"Old\",\"new\":true,\"now\":1}"),
                    "POST /v1/setup" => (code, said),
                    "POST /v1/join" => (200, "{\"token\":\"abc\"}"),
                    _ => (200, "{}"),
                };
                write!(s, "HTTP/1.1 {code} x\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{say}", say.len()).unwrap();
                let last = line.starts_with("PUT");
                all.push((line + if b.contains("Authorization: Bearer abc") { " with the token" } else { "" }, body));
                if last {
                    return all;
                }
            }
            all
        });
        let a = Home::open(&dir("before").join("a")).unwrap();
        let noor = HomeLogin::new("Noor", "correct horse").unwrap();
        assert_eq!(a.set_up(&at, &noor, "4711", "tomcat", "Pink", "Mac", "computer").as_deref(), Ok("4711"), "{code} {said}");
        let all = old.join().unwrap();
        assert!(a.status().joined);
        let asked: Vec<_> = all.iter().map(|x| x.0.as_str()).filter(|x| *x != "GET /v1/hello").collect();
        assert_eq!(asked, ["POST /v1/setup", "POST /v1/join", "PUT /v1/logins/4711 with the token"]);
        assert!(all.last().unwrap().1.contains(&noor.stored) && all.iter().all(|x| !x.1.contains("correct horse")));
    }
}

#[test]
fn a_name_and_a_password() {
    let d = dir("login");
    let Some(s) = serve(d.join("home"), 0) else { return };
    let at = &s.1;
    let (a, b) = (Home::open(&d.join("a")).unwrap(), Home::open(&d.join("b")).unwrap());
    let wait = Duration::from_secs(4);
    assert_eq!(b.login(at, "Sam", "correct horse", "Phone", "phone"), Err(HomeProblem::New));
    a.join(at, "", "", "Mac", "computer").unwrap();
    assert!(!hello(at, wait).unwrap().logins && a.logins() == Ok(vec![]));
    assert_eq!([a.set_login("0", " ", "correct horse"), a.set_login("0", "Sam", "short")], [Err(HomeProblem::Name), Err(HomeProblem::Short)]);
    a.set_login("0", "Sam", "correct horse").unwrap();
    a.set_login("7", "Ben", "123456").unwrap();
    assert_eq!(a.set_login("7", "SAM ", "123456"), Err(HomeProblem::Name));
    assert!(hello(at, wait).unwrap().logins);
    assert_eq!(a.logins().unwrap(), [("0".to_string(), "Sam".to_string()), ("7".into(), "Ben".into())]);
    assert_eq!(b.login(at, "Sam", "wrong horse", "Phone", "phone"), Err(HomeProblem::Login));
    assert_eq!(b.login(at, "Kim", "wrong horse", "Phone", "phone"), Err(HomeProblem::Login));
    assert!(!b.status().joined);
    assert_eq!(b.login(at, "ben", "123456", "Phone", "phone").as_deref(), Ok("7"));
    assert!(b.status().joined && b.sync().is_ok());
    assert_eq!([b.set_login("0", "Sam", "mine now"), b.remove_login("0")], [Err(HomeProblem::Own), Err(HomeProblem::Own)]);
    assert!(b.set_login("7", "Benny", "654321").is_ok() && a.remove_login("7").is_ok());
    for _ in 0..4 {
        assert_eq!(b.login(at, "Sam", "wrong horse", "Phone", "phone"), Err(HomeProblem::Login));
    }
    assert!(matches!(b.login(at, "Sam", "correct horse", "Phone", "phone"), Err(HomeProblem::Many(280..=300))));
    // Nothing of it ended what b had.
    assert!(b.status().joined && b.sync().is_ok());
}
