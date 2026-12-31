//! The client against small servers of its own, and (ignored unless asked for) against tests/fake_tv.py: see check.sh.

use lectusplay_core::*;
use std::collections::HashSet;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const AGENT: &str = "LectusPlay/test";
const USER: &str = "ann.secret";
const PASSWORD: &str = "pa ss&word/1";

/// Answers each request with the bytes `f` gives for its path, then closes. Gives its address.
fn serve(f: impl Fn(&str, &mut TcpStream) + Send + Sync + 'static) -> String {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let a = format!("http://{}", l.local_addr().unwrap());
    let f = Arc::new(f);
    std::thread::spawn(move || {
        for s in l.incoming() {
            let (mut s, f) = (s.unwrap(), f.clone());
            std::thread::spawn(move || {
                let mut b = Vec::new();
                let mut x = [0; 1];
                while !b.ends_with(b"\r\n\r\n") {
                    if s.read(&mut x).unwrap_or(0) == 0 {
                        return;
                    }
                    b.push(x[0]);
                }
                let head = String::from_utf8(b).unwrap();
                assert!(head.contains("User-Agent: LectusPlay/test\r\n") || head.contains("User-Agent: VLC\r\n"));
                f(head.split(' ').nth(1).unwrap(), &mut s);
            });
        }
    });
    a
}

fn ok(s: &mut TcpStream, body: &str) {
    let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}", body.len());
}
const SIGNED: &str = r#"{"user_info":{"auth":1,"status":"Active","exp_date":null,"max_connections":"2","active_cons":0,"allowed_output_formats":["m3u8"]},"server_info":{"timezone":"Europe/Paris"}}"#;

fn client(addresses: &str) -> Client {
    Client::new(1, Login::from_typed(addresses, USER, PASSWORD), AGENT)
}

/// Nothing of the login may be in what a viewer or a log sees.
fn clean(p: &Problem) -> &Problem {
    let all = format!("{p} {p:?}");
    for x in [USER, PASSWORD, "pa%20ss", "password=", "username=", "player_api"] {
        assert!(!all.contains(x), "{all}");
    }
    p
}
fn quiet(_: Progress) {}

#[test]
fn signs_in() {
    let a = serve(|p, s| {
        assert_eq!(p, "/player_api.php?username=ann.secret&password=pa%20ss%26word%2F1");
        ok(s, SIGNED)
    });
    let c = client(&a);
    let x = c.sign_in(&Cancel::new()).unwrap();
    assert_eq!((x.status.as_str(), x.expires, x.screens, x.used, x.zone.as_str(), x.hls_only), ("Active", 0, 2, 0, "Europe/Paris", true));
    for (answer, kind, brief) in [
        ("HTTP/1.1 403 No\r\n\r\n", ProblemKind::Login, "Login refused"),
        ("HTTP/1.1 503 No\r\n\r\n", ProblemKind::Server, "Error 503"),
        ("HTTP/1.1 200 OK\r\n\r\n<html>ann.secret</html>", ProblemKind::Server, "Not a TV service"),
        ("HTTP/1.1 200 OK\r\n\r\n", ProblemKind::Server, "Not a TV service"),
        ("HTTP/1.1 200 OK\r\n\r\n[]", ProblemKind::Server, "Not a TV service"),
        ("HTTP/1.1 200 OK\r\n\r\n{\"user_info\":{\"auth\":0}}", ProblemKind::Login, "Login refused"),
        ("HTTP/1.1 200 OK\r\n\r\n{\"user_info\":{\"auth\":1,\"exp_date\":\"1500000000\"}}", ProblemKind::Expired, "Ended"),
        ("HTTP/1.1 200 OK\r\n\r\n{\"user_info\":{\"auth\":\"1\",\"status\":\"Banned\"}}", ProblemKind::Login, "Login refused"),
        ("HTTP/1.1 302 Go\r\nLocation: /player_api.php?again\r\n\r\n", ProblemKind::Server, "Not a TV service"),
        ("SSH-2.0-x\r\n\r\n", ProblemKind::Server, "Not a TV service"),
        ("", ProblemKind::Server, "Turned away"),
    ] {
        let a = serve(move |_, s| s.write_all(answer.as_bytes()).unwrap());
        let e = client(&a).sign_in(&Cancel::new()).unwrap_err();
        assert_eq!((e.kind, e.brief.as_str()), (kind, brief), "{answer}");
        clean(&e);
    }
    clean(&client("http://127.0.0.1:9").sign_in(&Cancel::new()).unwrap_err());
    clean(&client("http://nobody.invalid").sign_in(&Cancel::new()).unwrap_err());
    clean(&client("").sign_in(&Cancel::new()).unwrap_err());
    assert!(!format!("{:?}", Login::from_typed(&a, USER, PASSWORD)).contains("secret"));
}

#[test]
fn odd_ways_of_sending() {
    // A redirect to another path, chunks of odd sizes, and packed bytes nobody announced.
    let a = serve(|p, s| {
        if p.starts_with("/player_api.php") {
            s.write_all(b"HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 301 Moved\r\nlocation: other/list?x=1\r\n\r\n").unwrap();
        } else {
            assert_eq!(p, "/other/list?x=1");
            let mut z = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
            z.write_all(br#"{"1":{"name":"EN: Oar TV 4K","stream_id":"5"},"2":{"name":null},"3":{"name":"FR - Rive","stream_id":6.0}}"#).unwrap();
            s.write_all(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n").unwrap();
            for c in z.finish().unwrap().chunks(7) {
                write!(s, "{:x};odd=1\r\n", c.len()).unwrap();
                s.write_all(c).unwrap();
                s.write_all(b"\r\n").unwrap();
            }
            s.write_all(b"0\r\n\r\n").unwrap();
        }
    });
    let l = client(&a).load(Kind::Live, &Cancel::new(), &quiet).unwrap();
    assert!(l.complete());
    let c = Catalog::new(vec![Arc::new(l)], &CatalogOptions::default());
    assert_eq!(c.count(Kind::Live), 2);
    assert_eq!(c.search("oar", Kinds::ALL, 5).hits[0].title.id, "5");
}

#[test]
fn cut_off_lists() {
    // Each try gets further, none to the end; the longest is kept.
    let tries = Arc::new(AtomicUsize::new(0));
    let t = tries.clone();
    let a = serve(move |p, s| {
        if p.contains("categories") {
            return ok(s, "[]");
        }
        let n = [3, 9, 6][t.fetch_add(1, Ordering::SeqCst).min(2)];
        s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 100000\r\n\r\n[").unwrap();
        for i in 0..n {
            write!(s, "{{\"name\":\"Film {i}\",\"stream_id\":{i}}},").unwrap();
        }
    });
    let seen = Mutex::new(Vec::new());
    let l = client(&a).load(Kind::Movie, &Cancel::new(), &|p| seen.lock().unwrap().push(p)).unwrap();
    assert_eq!((l.len(), l.complete(), tries.load(Ordering::SeqCst)), (9, false, 3));
    let seen = seen.into_inner().unwrap();
    assert!(seen.contains(&Progress::Retry(2)) && seen.contains(&Progress::Retry(3)));

    let a = serve(|p, s| ok(s, if p.contains("categories") { "[]" } else { "<html>pa%20ss</html>" }));
    let e = client(&a).load(Kind::Movie, &Cancel::new(), &quiet).unwrap_err();
    assert_eq!(clean(&e).words, "Your service did not send a list of movies.");
    let a = serve(|_, s| ok(s, "[]"));
    assert!(client(&a).load(Kind::Series, &Cancel::new(), &quiet).unwrap().is_empty());
    let e = load_playlist(1, &a, AGENT, &Cancel::new(), &quiet).unwrap_err();
    assert_eq!(e.brief, "No channels");
    let e = load_guide(&a, None, AGENT, &HashSet::new(), 0, i64::MAX, &Cancel::new(), &quiet);
    assert_eq!(e.unwrap_err().brief, "No guide");
    assert_eq!(load_guide_names(&a, None, AGENT, &Cancel::new(), &quiet).unwrap_err().brief, "No guide");
    let a = serve(|p, s| ok(s, if p.starts_with("/xmltv.php?") { "<tv><channel id=\"Two.UK\"><display-name>Two</display-name></channel></tv>" } else { "" }));
    let two = vec![GuideName { id: "two.uk".into(), names: vec!["Two".into()] }];
    assert_eq!((client(&a).guide_names(&Cancel::new(), &quiet).unwrap(), load_guide_names(&format!("{a}/xmltv.php?x"), None, AGENT, &Cancel::new(), &quiet).unwrap()), (two.clone(), two));
}

#[test]
fn stops_when_told() {
    let a = serve(|_, s| {
        let _ = s.write_all(b"HTTP/1.1 200 OK\r\n\r\n[");
        std::thread::sleep(Duration::from_secs(20));
    });
    let c = client(&a);
    type Job<'a> = &'a (dyn Fn(&Cancel) -> Problem + Sync);
    let jobs: [Job; 4] = [&|x| c.sign_in(x).unwrap_err(), &|x| c.load(Kind::Live, x, &quiet).unwrap_err(), &|x| c.guide(None, &HashSet::new(), 0, 1, x, &quiet).unwrap_err(), &|x| {
        load_playlist(1, &a, AGENT, x, &quiet).unwrap_err()
    }];
    for job in jobs {
        let cancel = Cancel::new();
        let took = std::thread::scope(|s| {
            let h = s.spawn(|| job(&cancel));
            std::thread::sleep(Duration::from_millis(300));
            let t = Instant::now();
            cancel.cancel();
            assert_eq!(h.join().unwrap().kind, ProblemKind::Cancelled);
            t.elapsed()
        });
        assert!(took < Duration::from_millis(400), "{took:?}");
    }
}

#[test]
fn goes_to_another_address() {
    let up = Arc::new(AtomicUsize::new(1));
    let one = |me: usize, up: Arc<AtomicUsize>| {
        serve(move |p, s| {
            if up.load(Ordering::SeqCst) != me {
                return; // hangs up
            }
            ok(s, if p.contains("action=") { "[{\"name\":\"Oar TV\",\"stream_id\":1}]" } else { SIGNED })
        })
    };
    let (a, b) = (one(1, up.clone()), one(2, up.clone()));
    let c = client(&format!("{a}\n{b}"));
    assert_eq!(c.address(), a);
    c.sign_in(&Cancel::new()).unwrap();
    assert_eq!(c.address(), a);
    up.store(2, Ordering::SeqCst);
    let moved = Mutex::new(0);
    let l = c
        .load(Kind::Live, &Cancel::new(), &|p| {
            if matches!(p, Progress::Moved(_)) {
                *moved.lock().unwrap() += 1
            }
        })
        .unwrap();
    assert_eq!((l.len(), c.address(), *moved.lock().unwrap()), (1, b.clone(), 1));
    let s = c.check_addresses(&Cancel::new());
    assert_eq!((s.len(), s[0].works, s[1].works, s[0].words.as_str()), (2, false, true, "Turned away"));
    // None left.
    up.store(0, Ordering::SeqCst);
    let e = c.sign_in(&Cancel::new()).unwrap_err();
    assert_eq!(clean(&e).words, "None of your 2 addresses answered. Check your internet or VPN, or ask your provider.");
    assert!(c.use_address(&(a.clone() + "/")) && c.address() == a && !c.use_address("http://other.example"));
}

// ---------------------------------------------------------------- tests/fake_tv.py

const FAKE: &str = match option_env!("FAKE_TV") {
    Some(x) => x,
    None => "127.0.0.1:8099",
};

fn fake(user: &str) -> Client {
    Client::new(1, Login::from_typed(FAKE, user, "x"), AGENT)
}
/// Turns one of its switches.
fn switch(what: &str) {
    let mut s = TcpStream::connect(FAKE).expect("start tests/fake_tv.py first; check.sh does");
    write!(s, "GET /test/{what} HTTP/1.0\r\n\r\n").unwrap();
    s.read_to_end(&mut Vec::new()).unwrap();
}
fn everything(c: &Client) -> Vec<Arc<List>> {
    [Kind::Live, Kind::Movie, Kind::Series].map(|k| Arc::new(c.load(k, &Cancel::new(), &quiet).unwrap())).to_vec()
}

#[test]
#[ignore = "needs tests/fake_tv.py, see check.sh"]
fn fake_service() {
    let no = Cancel::new();
    let c = fake("test");
    let a = c.sign_in(&no).unwrap();
    assert_eq!((a.zone.as_str(), a.screens, a.hls_only), ("Europe/London", 4, false));
    assert!(a.expires > 1_700_000_000_000);
    let l = everything(&c);
    let cat = Catalog::new(l.clone(), &CatalogOptions::default());
    let first = |q: &str| cat.search(q, Kinds::ALL, 5).hits.into_iter().next().expect(q).title;
    assert!(cat.count(Kind::Live) > 5 && cat.count(Kind::Movie) > 5 && cat.count(Kind::Series) > 1);
    let film = first("nosferatu");
    assert_eq!((film.name.as_str(), film.year), ("Nosferatu", 1922));
    assert_eq!(c.play_url(&film, false), format!("http://{FAKE}/movie/test/x/{}.{}", film.id, film.extension.clone().unwrap_or("mp4".into())));
    let d = c.movie(&film, &no).unwrap();
    assert!(!d.plot.is_empty() && d.picture.starts_with("http") && d.wide.is_empty(), "{d:?}");
    let show = first("the keeper's log");
    let e = c.episodes(&show, &no).unwrap();
    assert!(e.len() > 3 && e.windows(2).all(|w| (w[0].season, w[0].number) <= (w[1].season, w[1].number)), "{e:?}");
    assert!(c.episode_url(&e[0]).starts_with(&format!("http://{FAKE}/series/test/x/{}.", e[0].id)));

    // The guide, only for channels that are there.
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64;
    let ids = guide_channels(&l);
    let g = c.guide(None, &ids, now - 3_600_000, now + 3_600_000, &no, &quiet).unwrap();
    assert!(g.len() > 5 && g.iter().all(|p| ids.contains(&p.channel) && p.stop > p.start && p.stop >= now - 3_600_000 && p.start <= now + 3_600_000), "{} programmes", g.len());
    assert!(fake("empty").guide(None, &ids, 0, i64::MAX, &no, &quiet).map_or_else(|p| p.brief == "No guide", |g| g.is_empty()));
    assert!(c.channel_guide(&first("nosferatu"), &no).unwrap().is_empty());

    let e = Client::new(1, Login::from_typed(FAKE, "test", "wrong"), AGENT).sign_in(&no).unwrap_err();
    assert_eq!(e.kind, ProblemKind::Login);
    assert!(fake("hollow").load(Kind::Live, &no, &quiet).unwrap().is_empty());

    // Many versions of one, and the shelves of streaming apps.
    let m = Catalog::new(everything(&fake("many")), &CatalogOptions::default());
    let most = m.list_titles(&Filter { kind: Kind::Movie, ..Filter::default() }, 0, usize::MAX).0.into_iter().max_by_key(|t| t.versions).unwrap();
    assert!(most.versions > 5 && m.versions(most.number, 1).len() == most.versions as usize);
    assert!(!Catalog::new(everything(&fake("apps")), &CatalogOptions::default()).app_shelves(Kind::Series).is_empty());

    // The large one, and stopping it halfway.
    let counted = Mutex::new(0);
    let t = Instant::now();
    let big = fake("big")
        .load(Kind::Movie, &no, &|p| {
            if let Progress::Count(n) = p {
                *counted.lock().unwrap() = n
            }
        })
        .unwrap();
    println!("big: {} movies in {:?}, with the server's own work", big.len(), t.elapsed());
    assert!(big.len() > 55_000 && *counted.lock().unwrap() >= 55_000);
    let cancel = Cancel::new();
    let r = fake("big").load(Kind::Movie, &cancel, &|p| {
        if p == Progress::Count(5000) {
            cancel.cancel()
        }
    });
    assert_eq!(r.unwrap_err().kind, ProblemKind::Cancelled);

    // A playlist, with its guide behind it.
    let p = load_playlist(2, &format!("{FAKE}/list.m3u"), AGENT, &no, &quiet).unwrap();
    assert!(p.len() > 5 && p.all_episodes().len() == 3 && p.guide_url().contains("/xmltv.php?"));
    let p = Arc::new(p);
    let g = load_guide(p.guide_url(), None, AGENT, &guide_channels(std::slice::from_ref(&p)), 0, i64::MAX, &no, &quiet).unwrap();
    assert!(g.len() > 20);

    // Its API breaks: said plainly, and another address takes over.
    let other = serve(|p, s| ok(s, if p.contains("action=") { "[]" } else { SIGNED }));
    switch("break?w=api");
    let e = c.sign_in(&no).unwrap_err();
    let two = Client::new(1, Login::from_typed(&format!("{FAKE} {other}"), "test", "x"), AGENT);
    let moved = two.load(Kind::Live, &no, &quiet).map(|_| two.address());
    switch("break");
    assert_eq!((e.brief.as_str(), moved), ("Error 502", Ok(other)));
    c.sign_in(&no).unwrap();
}

#[test]
#[ignore = "asks two public test pages over HTTPS"]
fn https() {
    // Reached and understood, but no TV service; and a certificate that ended is not accepted.
    let ask = |a: &str| Client::new(1, Login::from_typed(a, "x", "x"), AGENT).sign_in(&Cancel::new()).unwrap_err();
    let good = ask("https://example.com");
    // That page hangs up or stays silent now and then, which says nothing about the certificate.
    let bad = (0..8).map(|_| ask("https://expired.badssl.com")).find(|p| !["Turned away", "No answer"].contains(&p.brief.as_str())).expect("the test page hung up every time");
    println!("{good:?}\n{bad:?}");
    assert!(good.brief == "Not a TV service" || good.brief.starts_with("Error 4"), "{good:?}");
    assert!(bad.brief == "Not safe" && bad.kind == ProblemKind::Server, "{bad:?}");
}
