//! A device that knows its Home by several addresses, the real server of apps/home, and somebody else who sits at one of them. Build it first: apps/r.sh home cargo build --release
use lectusplay_core::*;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

struct Server(Child, u16);
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
fn dir(n: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("lp-ways-{n}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}
fn serve(d: &Path) -> Option<Server> {
    let p = concat!(env!("CARGO_MANIFEST_DIR"), "/../home/target/release/lectusplay-home");
    let c = Command::new(p).env("HOME_DATA", d).env("HOME_PORT", "0").env("HOME_FOUND_PORT", "0").env("HOME_TAILSCALE", "/nowhere").stdout(Stdio::piped()).spawn();
    let Ok(mut c) = c else {
        eprintln!("SKIPPED: there is no {p}");
        return None;
    };
    let mut l = String::new();
    BufReader::new(c.stdout.take().unwrap()).read_line(&mut l).unwrap();
    let port = l.split("port ").nth(1).unwrap().split(',').next().unwrap().parse().unwrap();
    Some(Server(c, port))
}

/// Somebody else at an address: says whatever `says` makes of a call, and keeps all it hears.
struct Else(Arc<Mutex<String>>, Arc<AtomicBool>, u16);
impl Else {
    fn at(port: u16, says: impl Fn(&str) -> (u16, String) + Send + 'static) -> Else {
        let end = Instant::now() + Duration::from_secs(5);
        let l = loop {
            match TcpListener::bind(("127.0.0.1", port)) {
                Ok(l) => break l,
                Err(e) => assert!(Instant::now() < end, "{e}"),
            }
            std::thread::sleep(Duration::from_millis(50));
        };
        let port = l.local_addr().unwrap().port();
        let (heard, over) = (Arc::new(Mutex::new(String::new())), Arc::new(AtomicBool::new(false)));
        let (h, o) = (heard.clone(), over.clone());
        std::thread::spawn(move || {
            for s in l.incoming() {
                if o.load(Ordering::SeqCst) {
                    return;
                }
                let mut s = s.unwrap();
                s.set_read_timeout(Some(Duration::from_millis(200))).unwrap();
                let (mut b, mut part) = (String::new(), [0; 4096]);
                while let Ok(n @ 1..) = s.read(&mut part) {
                    b += &String::from_utf8_lossy(&part[..n]);
                    let long: usize = b.lines().find_map(|l| l.strip_prefix("Content-Length: ")).and_then(|n| n.parse().ok()).unwrap_or(0);
                    if b.split_once("\r\n\r\n").is_some_and(|x| x.1.len() >= long) {
                        break;
                    }
                }
                let (code, a) = says(&b);
                h.lock().unwrap().push_str(&b);
                let _ = write!(s, "HTTP/1.1 {code} x\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{a}", a.len());
            }
        });
        Else(heard, over, port)
    }
    fn heard(&self) -> String {
        self.0.lock().unwrap().clone()
    }
}
impl Drop for Else {
    fn drop(&mut self) {
        self.1.store(true, Ordering::SeqCst);
        let _ = TcpStream::connect(("127.0.0.1", self.2));
    }
}

#[test]
fn somebody_else_never_gets_the_token() {
    let d = dir("else");
    let Some(s) = serve(&d.join("home")) else { return };
    let (one, a) = (format!("127.0.0.1:{}", s.1), Home::open(&d.join("a")).unwrap());
    a.join(&one, "", "", "Phone", "phone").unwrap();
    a.sync().unwrap();
    let kept = std::fs::read_to_string(d.join("a")).unwrap();
    let token = kept.split("\"token\":\"").nth(1).unwrap()[..64].to_string();
    let (id, device, port) = (a.number(), a.status().device, s.1);
    drop(s);
    a.network_changed();
    // It says it is Home, with the right number, and knows nothing of proofs; then it makes one up.
    for proof in ["", ",\"proof\":1"] {
        let hello = format!("{{\"app\":\"lectusplay-home\",\"v\":1,\"id\":\"{id}\",\"name\":\"x\",\"new\":false,\"now\":1{proof}}}");
        let e = Else::at(port, move |q| match q.split(' ').nth(1).unwrap_or("") {
            "/v1/hello" => (200, hello.clone()),
            "/v1/prove" if !hello.contains("proof") => (401, "{\"why\":\"token\"}".into()),
            "/v1/prove" => (200, format!("{{\"proof\":\"{}\",\"name\":\"x\",\"now\":1}}", "0".repeat(64))),
            _ => (200, "{\"rev\":1,\"now\":1,\"set\":[]}".into()),
        });
        assert_eq!(a.sync(), Err(HomeProblem::Other));
        assert_eq!(a.way(), Err(HomeProblem::Other));
        assert_eq!(a.also(&format!("127.0.0.1:{port}")), Err(HomeProblem::Other));
        // Also after a new start of the app.
        assert_eq!(Home::open(&d.join("a")).unwrap().devices().err(), Some(HomeProblem::Other));
        let h = e.heard();
        assert!(h.contains("/v1/prove") && !h.contains(&token) && !h.contains("Bearer") && !h.contains(&device), "{h}");
        assert!(a.status().joined);
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn it_goes_on_at_another_address() {
    let d = dir("ways");
    let Some(s) = serve(&d.join("home")) else { return };
    let (one, a) = (format!("127.0.0.1:{}", s.1), Home::open(&d.join("a")).unwrap());
    a.join(&one, "", "", "Phone", "phone").unwrap();
    assert!(a.also("127.0.0.1:1").is_err());
    a.sync().unwrap();
    let l = a.ways();
    assert!(
        l.iter().any(|w| w.now && w.at == one) && l.iter().filter(|w| !w.kind.is_empty()).all(|w| ["home", "tailscale"].contains(&w.kind.as_str()) && w.at.ends_with(&format!(":{}", s.1))),
        "{l:?}"
    );
    // The same Home is now somewhere else, and at the old address sits somebody who says nothing at all.
    let port = s.1;
    drop(s);
    let s = serve(&d.join("home")).unwrap();
    let two = format!("127.0.0.2:{}", s.1);
    a.also(&two).unwrap();
    a.sync().unwrap();
    assert_eq!(a.status().address, two);
    let dead = TcpListener::bind(("127.0.0.1", port));
    a.put(vec![HomeChange { key: "seen|0|s:1:1".into(), value: Some("{\"pos\":1}".into()), ..Default::default() }]);
    a.network_changed();
    let t = Instant::now();
    a.sync().unwrap();
    assert!(a.status().waiting == 0 && t.elapsed() < Duration::from_secs(2), "{:?}", t.elapsed());
    // The app begins anew.
    let other = Home::open(&d.join("a")).unwrap();
    drop(dead);
    assert!(other.sync().is_ok());
    // It hears of a new address while it waits.
    let (cancel, a) = (Cancel::new(), &a);
    let cancel = &cancel;
    std::thread::scope(|t| {
        // Once for what is new since the start, and then for the address.
        let own = || a.ways().iter().any(|w| w.kind == "own" && w.at == "https://films.example.org/lectusplay");
        let w = t.spawn(move || {
            let (mut library, mut taped) = (0, 0);
            (0..5).any(|_| {
                let n = a.wait(&[], None, library, taped, cancel).unwrap();
                (library, taped) = (n.library, n.taped);
                a.sync().is_ok() && own()
            })
        });
        std::thread::sleep(Duration::from_millis(500));
        let (at, token) = other.way().unwrap();
        let body = r#"{"own":{"address":"https://films.example.org/lectusplay","on":true}}"#;
        let r = fetch(&format!("{at}/v1/away"), "x", "PUT", &[("Authorization", &format!("Bearer {token}"))], body, 5, 1 << 20, cancel).unwrap();
        assert_eq!(r.0, 200, "{}", String::from_utf8_lossy(&r.1));
        assert!(w.join().unwrap(), "{:?}", a.ways());
    });
    // Let go: it hears that from Home itself.
    let id = a.status().device;
    other.let_go(&id).unwrap();
    a.network_changed();
    assert_eq!(a.sync(), Err(HomeProblem::Gone));
    assert!(a.status().removed);
    drop(s);
    let _ = std::fs::remove_dir_all(d);
}

/// A Home from before there were proofs works on where it is, and only there.
#[test]
fn a_home_from_before() {
    let d = dir("before");
    let says = |q: &str| match q.split(' ').nth(1).unwrap_or("") {
        "/v1/hello" => (200, "{\"app\":\"lectusplay-home\",\"v\":1,\"id\":\"0011223344556677\",\"name\":\"Old\",\"new\":true,\"now\":1}".to_string()),
        "/v1/join" => (200, format!("{{\"token\":\"{}\"}}", "ab".repeat(32))),
        "/v1/prove" => (401, "{\"why\":\"token\"}".into()),
        _ => (200, "{\"rev\":0,\"now\":1,\"set\":[]}".into()),
    };
    let e = Else::at(0, says);
    let a = Home::open(&d.join("a")).unwrap();
    a.join(&format!("127.0.0.1:{}", e.2), "", "", "Phone", "phone").unwrap();
    a.network_changed();
    a.sync().unwrap();
    assert!(e.heard().contains("Bearer") && !e.heard().contains("/v1/prove"));
    let _ = std::fs::remove_dir_all(d);
}
