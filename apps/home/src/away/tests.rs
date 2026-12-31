//! Home as devices, strangers and proxies see it, over the line.

use super::*;
use crate::login::unhex;
use crate::web::tests::ask;
use crate::{Options, Running, start};

const TV: &str = "00112233aabbccdd";

fn home(n: &str) -> (PathBuf, Running) {
    let d = std::env::temp_dir().join(format!("lp-away-{n}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let r = start(Options { data: d.clone(), port: 0, name: "x".into(), films: vec![] }).unwrap();
    (d, r)
}
fn join(id: &str, code: &str) -> String {
    format!("{{\"code\":\"{code}\",\"device\":{{\"id\":\"{id}\",\"name\":\"TV\",\"kind\":\"tv\"}}}}")
}
/// The code, the answer, and its headers.
fn say(port: u16, line: &str, heads: &str, body: &str) -> (u16, Json, String) {
    let (c, b) = ask(port, &format!("{line} HTTP/1.1\r\n{heads}Content-Length: {}\r\n\r\n{body}", body.len()));
    let (h, b) = b.split_once("\r\n\r\n").unwrap();
    (c, Json::read(b).unwrap_or(Json::Null), h.into())
}
const PROXY: &str = "Host: films.example.org\r\nX-Forwarded-For: 203.0.113.9\r\nX-Forwarded-Proto: https\r\n";
const OWN: &str = r#"{"own":{"address":"https://films.example.org/lectusplay","on":true,"proxies":["172.18.0.0/16"]}}"#;

#[test]
fn a_name_of_its_own() {
    let (d, r) = home("own");
    let p = r.port();
    // Nobody is answered there before an admin wants it, not even with the page.
    for path in ["/", "/v1/hello", "/lectusplay/v1/hello", "/media/System/Info/Public", "/web/me"] {
        let a = say(p, &format!("GET {path}"), PROXY, "");
        assert_eq!((a.0, a.1.str("why")), (403, "address"), "{path}");
    }
    assert!(say(p, "GET /v1/hello", "", "").1.yes("new"));
    let t = say(p, "POST /v1/join", "", &join(TV, "")).1.str("token").to_string();
    let me = format!("Authorization: Bearer {t}\r\n");
    let said = say(p, "GET /v1/away", &me, "").1;
    assert!(said.get("own").unwrap().get("refused").is_some_and(|x| x.str("why") == "address" && x.str("from") == "127.0.0.1"), "{}", said.text());
    for (own, why) in [
        (r#"{"address":"http://films.example.org","on":true}"#, "address"),
        (r#"{"address":"192.168.1.20","on":true}"#, "address"),
        (r#"{"address":"films.example.org","on":true,"proxies":["8.8.8.8"]}"#, "proxy"),
        (r#"{"address":"films.example.org","proxies":[7]}"#, "proxy"),
    ] {
        let a = say(p, "PUT /v1/away", &me, &format!("{{\"own\":{own}}}"));
        assert_eq!((a.0, a.1.str("why")), (400, why), "{own}");
    }
    assert_eq!(say(p, "PUT /v1/away", "", OWN).0, 401);
    let a = say(p, "PUT /v1/away", &me, OWN);
    assert_eq!((a.0, a.1.str("state"), a.1.get("own").unwrap().get("refused")), (200, "own", None), "{}", a.1.text());
    // Now it answers, with and without the path, and a new start does not forget it.
    r.stop();
    let r = start(Options { data: d.clone(), port: 0, name: "x".into(), films: vec![] }).unwrap();
    let p = r.port();
    for path in ["/lectusplay/v1/hello", "/v1/hello"] {
        let a = say(p, &format!("GET {path}"), PROXY, "");
        assert!(a.0 == 200 && a.1.str("app") == "lectusplay-home" && a.1.get("addresses").is_none(), "{}", a.1.text());
    }
    assert_eq!(say(p, "GET /lectusplayer/v1/hello", PROXY, "").0, 401);
    assert_eq!(say(p, "GET /v1/hello", &PROXY.replace("films.", "other."), "").0, 403);
    assert_eq!(say(p, "GET /v1/hello", &PROXY.replace("https", "http"), "").1.str("why"), "https");
    // Pages: only the one at this very address.
    for (origin, code) in [("https://films.example.org", 401), ("http://films.example.org", 403), ("https://bad.example", 403), ("null", 403)] {
        assert_eq!(say(p, "GET /v1/devices", &format!("{PROXY}Origin: {origin}\r\n"), "").0, code, "{origin}");
        assert_eq!(say(p, "POST /web/in", &format!("{PROXY}Origin: {origin}\r\n"), "").0, code, "{origin}");
    }
    let c = say(p, "POST /v1/code", &me, "").1.str("code").to_string();
    let b = say(p, "POST /v1/join", PROXY, &join("ffffffffffffffff", &c).replace("\"tv\"", "\"browser\"")).1.str("token").to_string();
    let a = say(p, "POST /web/in", &format!("{PROXY}Authorization: Bearer {b}\r\n"), "");
    assert!(a.0 == 200 && a.2.contains("Set-Cookie: lectusplay-s=") && a.2.contains("; Path=/lectusplay/;") && a.2.contains("; HttpOnly; Secure; SameSite=Strict"), "{}", a.2);
    let cookie = a.2.split("Set-Cookie: ").nth(1).unwrap().split(';').next().unwrap().to_string();
    assert_eq!(say(p, "GET /lectusplay/web/me", &format!("{PROXY}Cookie: {cookie}\r\n"), "").1.str("id"), "ffffffffffffffff");
    // The same without a lock is no sign-in.
    assert_eq!(say(p, "GET /web/me", &format!("Cookie: {cookie}\r\n"), "").1.str("id"), "");
    let l = say(p, "GET /media/System/Info/Public", PROXY, "").1;
    assert_eq!(l.str("LocalAddress"), "https://films.example.org/lectusplay/media");
    assert!(say(p, "GET /lectusplay/manage", PROXY, "").2.ends_with("Location: /lectusplay/"));
    drop(r);
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn what_nobody_outside_may() {
    let (d, r) = home("new");
    let p = r.port();
    r.home.away.set(&r.home.keep, Json::read(OWN).unwrap().get("own").unwrap()).unwrap();
    let device = format!("{{\"device\":{{\"id\":\"{TV}\",\"name\":\"TV\",\"kind\":\"tv\"}}}}");
    // By the name, and by one that a proxy without any sign of itself hands on.
    for heads in [PROXY, "Host: films.example.org\r\n", "Host: other.example.org\r\n", "Host: 203.0.113.1:18333\r\n"] {
        let h = say(p, "GET /v1/hello", heads, "").1;
        assert!(h.get("new").is_some() && !h.yes("new"), "{heads}");
        for (path, body, why) in [("/v1/join", join(TV, ""), "code"), ("/v1/setup", "{}".into(), "own"), ("/v1/ask", device.clone(), "away")] {
            let a = say(p, &format!("POST {path}"), heads, &body);
            assert_eq!((a.0, a.1.str("why")), (403, why), "{heads} {path}");
        }
    }
    assert_eq!(r.devices(), 0);
    // At home it is as before.
    let t = say(p, "POST /v1/join", "Host: 192.168.1.20:18333\r\n", &join(TV, "")).1.str("token").to_string();
    assert_eq!(t.len(), 64);
    // With a token everything works from outside, and that is remembered.
    let me = format!("{PROXY}Authorization: Bearer {t}\r\n");
    assert_eq!(say(p, "GET /v1/devices", &me, "").0, 200);
    let w = say(p, "GET /v1/wait?since=9&at=", &me, "").1;
    assert!(w.list("addresses").iter().any(|x| x.str("at") == "https://films.example.org/lectusplay" && x.str("kind") == "own") && w.str("at").len() == 8);
    assert_eq!(say(p, "GET /v1/away", &me, "").1.list("devices")[0].str("way"), "used");
    // Wrong passwords from one address outside end for it alone: another one, and the home, go on.
    let wrong = |from: &str, name: &str| {
        let heads = PROXY.replace("203.0.113.9", from);
        let n = say(p, "POST /v1/login", &heads, &format!("{{\"name\":\"{name}\"}}"));
        if n.0 != 200 {
            return n.0;
        }
        say(p, &format!("POST /v1/login/{}", n.1.str("nonce")), &heads, &format!("{{\"proof\":\"{}\",\"device\":{{\"id\":\"{TV}\",\"name\":\"TV\",\"kind\":\"tv\"}}}}", "00".repeat(32))).0
    };
    for i in 0..20 {
        assert_eq!(wrong("192.168.1.7, 203.0.113.9", &format!("name{i}")), 403);
    }
    // What stands before the real one is made up and changes nothing.
    assert_eq!([wrong("203.0.113.9", "x"), wrong("10.9.9.9, 203.0.113.9", "x"), wrong("203.0.113.10", "x")], [429, 429, 403]);
    for i in 0..5 {
        wrong(&format!("203.0.113.{}", 20 + i), "Noor");
    }
    assert_eq!(wrong("203.0.113.99", "noor"), 429);
    assert_eq!(say(p, "POST /v1/login", "", "{\"name\":\"Noor\"}").0, 200, "nobody outside locks out those at home");
    drop(r);
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn it_is_this_home() {
    let (d, r) = home("proof");
    let p = r.port();
    let t = say(p, "POST /v1/join", "", &join(TV, "")).1.str("token").to_string();
    let id = say(p, "GET /v1/hello", "", "").1.str("id").to_string();
    let nonce = "0f1e2d3c4b5a69788796a5b4c3d2e1f0";
    let prove = |token: &str, at: &str, heads: &str| {
        let s = Shared::of_token(token);
        let a = say(p, "POST /v1/prove", heads, &format!("{{\"nonce\":\"{nonce}\",\"at\":\"{at}\",\"who\":\"{}\"}}", crate::keep::hex(&s.who(nonce, at))));
        let right = unhex(a.1.str("proof")).is_some_and(|x| x == s.proof(nonce, at, &id));
        assert_eq!(a.0 == 200, right, "{}", a.1.text());
        assert!(!a.1.text().contains(token));
        right
    };
    let at = "192.168.1.20:18333";
    let here = format!("Host: {at}\r\n");
    assert!(prove(&t, at, &here));
    // Another token, another address than the one that was asked, and one that is written in another way.
    assert!(!prove(&"0".repeat(64), at, &here) && !prove(&t, "192.168.1.21:18333", &here) && !prove(&t, "192.168.1.20", &here));
    r.home.away.set(&r.home.keep, Json::read(OWN).unwrap().get("own").unwrap()).unwrap();
    let own = "https://films.example.org/lectusplay";
    assert!(prove(&t, own, PROXY));
    // Somebody in another network who has the address of the home there, and asks the real one from outside for the answer.
    assert!(!prove(&t, at, PROXY) && !prove(&t, at, "Host: 203.0.113.1:18333\r\n") && !prove(&t, own, &here));
    for bad in ["{}", "{\"nonce\":\"zz\",\"at\":\"x\",\"who\":\"é\"}"] {
        assert_eq!(say(p, "POST /v1/prove", &here, bad).0, 403);
    }
    // One that was let go still hears that this is Home, also after a new start, and then that its token is over.
    let me = format!("Authorization: Bearer {t}\r\n");
    assert_eq!(say(p, &format!("DELETE /v1/devices/{TV}"), &me, "").0, 200);
    assert!(prove(&t, at, &here));
    assert_eq!(say(p, "GET /v1/devices", &me, "").0, 401);
    drop(r);
    assert_eq!(Keep::open(&d, "x").unwrap().hashes(), [hash(&t)]);
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn who_hears_of_the_addresses() {
    let (d, r) = home("told");
    let (p, h) = (r.port(), r.home.clone());
    let t = say(p, "POST /v1/join", "", &join(TV, "")).1.str("token").to_string();
    let me = format!("Authorization: Bearer {t}\r\n");
    {
        let mut a = h.away.all();
        a.nets = vec![Ipv4Addr::new(192, 168, 1, 20), Ipv4Addr::new(10, 0, 0, 5)];
        a.tail = own::tail_of(r#"{"BackendState":"Running","Self":{"DNSName":"nas.tail0000.ts.net.","TailscaleIPs":["100.101.102.103"]}}"#).unwrap();
        a.asked = Some(Instant::now());
    }
    let ats = |j: &Json| j.list("addresses").iter().map(|x| format!("{} {}", x.str("kind"), x.str("at"))).collect::<Vec<_>>();
    let hello = say(p, "GET /v1/hello", &me, "").1;
    assert_eq!(ats(&hello), [format!("home 192.168.1.20:{p}"), format!("home 10.0.0.5:{p}"), format!("tailscale 100.101.102.103:{p}"), format!("tailscale nas.tail0000.ts.net:{p}")]);
    for heads in ["", "Authorization: Bearer 0000\r\n", &format!("Authorization: Bearer {}\r\n", "0".repeat(64))] {
        assert!(say(p, "GET /v1/hello", heads, "").1.get("addresses").is_none());
    }
    let mark = hello.str("at").to_string();
    // Whoever has this list waits, until there is another one. One that keeps none hears nothing of it.
    let since = say(p, "GET /v1/wait?since=9", &me, "").1;
    assert!(since.get("addresses").is_none());
    let begun = Instant::now();
    let w = std::thread::scope(|s| {
        let w = s.spawn(|| say(p, &format!("GET /v1/wait?since={}&at={mark}&tailscale=on", since.int("rev").unwrap()), &me, "").1);
        std::thread::sleep(Duration::from_millis(400));
        assert!(!w.is_finished());
        h.away.set(&h.keep, Json::read(OWN).unwrap().get("own").unwrap()).unwrap();
        w.join().unwrap()
    });
    assert!(begun.elapsed() < Duration::from_secs(5));
    assert_eq!((ats(&w).len(), ats(&w)[4].as_str()), (5, "own https://films.example.org/lectusplay"));
    assert_ne!(w.str("at"), mark);
    h.away.set(&h.keep, &Json::Null).unwrap();
    h.away.all().asked = Some(Instant::now());
    let s = say(p, "GET /v1/away?tailscale=on", &me, "").1;
    assert_eq!((s.str("state"), s.str("next"), s.list("devices")[0].str("way"), s.get("tailscale").unwrap().str("stands")), ("ready", "", "ready", "on"), "{}", s.text());
    drop(r);
    std::fs::remove_dir_all(d).unwrap();
}
