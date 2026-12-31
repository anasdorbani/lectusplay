//! Browsers against a whole Home over the network, with a TV service that is a few lines here.

use super::super::tests::ask;
use super::super::{answers, listen, serve};
use super::*;
use std::io::Read;
use std::net::TcpListener;
use std::sync::mpsc;

/// Answers everything with `said`, and tells what it was asked.
fn service(said: &'static str) -> (u16, mpsc::Receiver<String>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let (port, (tx, rx)) = (l.local_addr().unwrap().port(), mpsc::channel());
    std::thread::spawn(move || {
        for mut s in l.incoming().flatten() {
            let mut b = vec![0; 4096];
            let n = s.read(&mut b).unwrap_or(0);
            let _ = tx.send(String::from_utf8_lossy(&b[..n]).lines().next().unwrap_or("").to_string());
            let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: video/mp4\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{said}", said.len()).as_bytes());
        }
    });
    (port, rx)
}

/// The page's side of the line.
struct Browser(TcpStream, u32);
impl Browser {
    fn open(port: u16, cookie: &str) -> Browser {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
        let q = format!(
            "GET /web/line HTTP/1.1\r\nHost: nas.local:18333\r\nOrigin: http://nas.local:18333\r\nCookie: {cookie}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n"
        );
        s.write_all(q.as_bytes()).unwrap();
        let (mut head, mut b) = (vec![], [0]);
        while !head.ends_with(b"\r\n\r\n") {
            s.read_exact(&mut b).unwrap();
            head.push(b[0]);
        }
        assert!(head.starts_with(b"HTTP/1.1 101") && String::from_utf8_lossy(&head).contains("s3pPLMBiTxaQ9kYGzzhZRbK+xOo="));
        Browser(s, 0)
    }
    /// The next text; nothing when Home hung up.
    fn next(&mut self) -> Option<String> {
        loop {
            let mut h = [0; 2];
            self.0.read_exact(&mut h).ok()?;
            let mut n = h[1] as usize;
            if n == 126 {
                let mut b = [0; 2];
                self.0.read_exact(&mut b).ok()?;
                n = u16::from_be_bytes(b) as usize;
            } else if n == 127 {
                let mut b = [0; 8];
                self.0.read_exact(&mut b).ok()?;
                n = u64::from_be_bytes(b) as usize;
            }
            let mut b = vec![0; n];
            self.0.read_exact(&mut b).ok()?;
            if h[0] & 15 == 1 {
                return Some(String::from_utf8(b).unwrap());
            }
        }
    }
    /// Its answer as it came, `0,…` when it went well and `1,…` when not.
    fn ask(&mut self, q: &str) -> String {
        self.1 += 1;
        let q = format!("[{},{q}]", self.1);
        let mut f = vec![0x81, 0xfe];
        f.extend((q.len() as u16).to_be_bytes());
        f.extend([0; 4]);
        f.extend(q.as_bytes());
        self.0.write_all(&f).unwrap();
        let start = format!("[{},", self.1);
        loop {
            let a = self.next().expect("an answer");
            if let Some(a) = a.strip_prefix(&start).filter(|a| !a.starts_with('2')) {
                return a.trim_end_matches(']').to_string();
            }
        }
    }
}

#[test]
fn browsers() {
    let d = std::env::temp_dir().join(format!("lp-watch-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let (tv, asked) = service("a film");
    let (other, not) = service("not for browsers");
    let keep = Keep::open(&d, "x").unwrap();
    // The admin's own browser, and that of a child, who may see one of the two services.
    let admin = keep.join("", "", "00112233aabbccdd", "Browser", "browser").unwrap();
    let record = |port: u16, name: &str| {
        records::Json::read(&format!(
            "{{\"addresses\":[\"http://127.0.0.1:{port}\"],\"guide\":\"\",\"name\":\"{name}\",\"on\":true,\"pass\":\"s3cret-{name}\",\"type\":\"xtream\",\"url\":\"\",\"user\":\"user-{name}\"}}"
        ))
        .unwrap()
    };
    let put = |k: &str, v: records::Json| keep.all().put(k, &v).unwrap();
    put("person|0", map([("name", text("Mia")), ("admin", records::Json::Bool(true))]));
    put("person|7", map([("name", text("Leo")), ("kids", records::Json::Bool(true))]));
    put("service|aaaa000000000000", record(tv, "One"));
    put("service|bbbb000000000000", record(tv, "Two"));
    put("limit|7", records::Json::read("{\"age\":12,\"services\":[\"aaaa000000000000\"]}").unwrap());
    let child = keep.all().let_in("ffffffffffffffff", "Browser", "browser", "7").unwrap();

    let l = listen(0).unwrap();
    let port = l.local_addr().unwrap().port();
    let home = Arc::new(Home::new(keep, None, &d));
    let h = home.clone();
    std::thread::spawn(move || serve(l, h, &AtomicBool::new(false)));
    assert!(answers(port));
    let say = |method: &str, path: &str, more: &str| ask(port, &format!("{method} {path} HTTP/1.1\r\nHost: nas.local:18333\r\n{more}\r\n"));

    // Whoever is not signed in gets nothing, and hears so.
    let r = say("GET", "/web/me", "");
    assert!(r.0 == 200 && r.1.ends_with("\r\n\r\n{}"));
    for p in ["/web/line", "/web/p/x", "/web/t/x", "/web/font/a.ttf", "/web/s/x/play.ts", "/web/nothing"] {
        assert_eq!(say("GET", p, "").0, 401, "{p}");
        assert_eq!(say("GET", p, "Cookie: lectusplay=00112233aabbccdd.00\r\n").0, 401, "{p}");
        // The token of a device is for the devices' own way.
        assert_eq!(say("GET", p, &format!("Authorization: Bearer {admin}\r\n")).0, 401, "{p}");
    }
    assert_eq!(say("POST", "/web/in", "").0, 401);
    // Only text of a sensible length becomes a picture.
    let qr = |n: usize| ask(port, &format!("POST /web/qr HTTP/1.1\r\nContent-Length: {n}\r\n\r\n{}", "a".repeat(n))).0;
    assert_eq!((qr(80), qr(400)), (200, 401));

    // A cookie instead of the token, which ends with it. Another page cannot ask for that.
    let sign_in = |token: &str| {
        assert_eq!(say("POST", "/web/in", &format!("Origin: http://bad.example\r\nAuthorization: Bearer {token}\r\n")).0, 403);
        let r = say("POST", "/web/in", &format!("Origin: http://nas.local:18333\r\nAuthorization: Bearer {token}\r\n"));
        assert!(r.0 == 200 && r.1.contains("; HttpOnly; SameSite=Strict\r\n"), "{}", r.1);
        assert_eq!(say("GET", "/v1/devices", &format!("Authorization: Bearer {token}\r\n")).0, 401);
        assert_eq!(say("POST", "/web/in", &format!("Authorization: Bearer {token}\r\n")).0, 401);
        r.1.split("Set-Cookie: ").nth(1).unwrap().split(';').next().unwrap().to_string()
    };
    let (mia, leo) = (sign_in(&admin), sign_in(&child));
    let me = say("GET", "/web/me", &format!("Cookie: other=1; {leo}\r\n")).1;
    assert!(me.contains("\"admin\":false") && me.contains("\"who\":\"7\""), "{me}");
    // The number of one with the seal of the other is nobody.
    let mixed = format!("lectusplay=00112233aabbccdd.{}", leo.split_once('.').unwrap().1);
    assert!(say("GET", "/web/me", &format!("Cookie: {mixed}\r\n")).1.ends_with("\r\n\r\n{}"));
    // The line is for pages of this Home only.
    assert_eq!(say("GET", "/web/line", &format!("Cookie: {mia}\r\nOrigin: http://bad.example\r\nSec-WebSocket-Key: x\r\n")).0, 403);
    assert_eq!(say("GET", "/web/line", &format!("Cookie: {mia}\r\nSec-WebSocket-Key: x\r\n")).0, 404);

    let (mut m, mut l) = (Browser::open(port, &mia), Browser::open(port, &leo));
    // The admin has it all but the passwords; the child has the own things.
    let all = m.ask("\"home_sync\",0,[]");
    assert!(all.contains("person|7") && all.contains("service|bbbb") && all.contains("user-One") && !all.contains("s3cret"), "{all}");
    let own = l.ask("\"home_sync\",0,[]");
    assert!(own.contains("person|7") && own.contains("service|aaaa") && !own.contains("service|bbbb") && !own.contains("person|0"), "{own}");
    assert!(!own.contains("s3cret") && !own.contains("user-") && !own.contains(&tv.to_string()), "{own}");
    let soon = crate::keep::now();
    l.ask(&format!("\"home_sync\",0,[[\"limit|7\",{soon},null],[\"service|bbbb000000000000\",{soon},null],[\"person|7\",{soon},\"{{\\\"name\\\":\\\"Leo\\\",\\\"admin\\\":true}}\"]]"));
    let k = &home.keep;
    assert!(k.value("limit|7").unwrap().contains("aaaa") && k.value("service|bbbb000000000000").is_some() && k.admin() == "0");
    for q in [
        "\"home_devices\"",
        "\"home_code\"",
        "\"home_be\",\"0\"",
        "\"home_let_go\",\"00112233aabbccdd\"",
        "\"home_asked\",\"x\"",
        "\"home_answer\",\"x\",true",
        "\"home_try\",\"aaaa000000000000\",\"{}\"",
    ] {
        assert_eq!(l.ask(q), "1,\"own\"", "{q}");
    }
    assert!(m.ask("\"home_devices\"").starts_with("0,[["));
    // Whoever joins now is news everywhere: to a line that listens already, which a new one does not show.
    std::thread::sleep(Duration::from_millis(500));
    k.all().let_in("eeeeeeeeeeeeeeee", "iPhone", "phone", "").unwrap();
    k.news.notify_all();
    for b in [&mut m, &mut l] {
        let said = std::iter::from_fn(|| b.next()).find(|x| x.starts_with("[\"came\"")).unwrap();
        assert_eq!(said, "[\"came\",[{\"id\":\"eeeeeeeeeeeeeeee\",\"kind\":\"phone\",\"name\":\"iPhone\"}]]");
    }

    // A ticket plays on the browser that got it, and only what belongs to a service.
    let ticket = |port: u16| {
        stream::ticket(
            &home.watch,
            "ffffffffffffffff",
            PlayOut { url: format!("http://127.0.0.1:{port}/movie/user-One/s3cret-One/1.mp4"), agent: String::new(), referer: String::new(), more: None },
            false,
            0,
        )
        .url
    };
    while asked.try_recv().is_ok() {}
    let t = ticket(tv);
    assert!(!t.contains("s3cret") && !t.contains("127.0.0.1"));
    let film = say("GET", &t, &format!("Cookie: {leo}\r\n"));
    assert!(film.0 == 200 && film.1.ends_with("\r\n\r\na film"), "{}", film.1);
    assert_eq!(say("GET", &t, &format!("Cookie: {mia}\r\n")).0, 404);
    assert_eq!(say("GET", &t, "").0, 401);
    // The same computer has other programs too: a port is not a service, and neither is any address a browser thinks of.
    let far = say("GET", &ticket(other).replace("play.mp4", "u/aHR0cDovLzEyNy4wLjAuMQ"), &format!("Cookie: {leo}\r\n"));
    assert_eq!(far.0, 404, "{}", far.1);
    assert_eq!(say("GET", &ticket(other), &format!("Cookie: {leo}\r\n")).0, 502, "another port of the same computer");
    assert!(not.try_recv().is_err(), "somebody asked a program that is no service");

    // A film of Home itself, with its key in the headers: the browser gets the film and not the key. Another path of Home is as closed as any other port.
    use super::super::media;
    use lectusplay_lists::api::sources::MoreOut;
    assert!(home.library.set(media::tests::stock(&d.join("own"), media::tests::items(), false)).is_ok());
    let gate = media::tests::id("gate.mkv");
    let own = |path: &str| {
        let headers = vec![("Authorization".into(), format!("Bearer {}", home.watch.own))];
        let more = MoreOut { headers, subtitles: vec![], times: String::new(), chapters: vec![], timeline: None, bits: 0, high: 0, makes: false, why: String::new(), session: None };
        stream::ticket(&home.watch, "ffffffffffffffff", PlayOut { url: format!("http://127.0.0.1:{port}{path}"), agent: String::new(), referer: String::new(), more: Some(more) }, false, 0).url
    };
    let part = say("GET", &own(&format!("/media/Videos/{gate}/stream?static=true")), &format!("Cookie: {leo}\r\nRange: bytes=2-4\r\n"));
    assert!(part.0 == 206 && part.1.ends_with("\r\n\r\n234") && !part.1.contains(&home.watch.own), "{}", part.1);
    assert_eq!(say("GET", &own("/v1/devices"), &format!("Cookie: {leo}\r\n")).0, 401);
    // Its picture, whatever address of Home it was named with; without the right tag there is none.
    let tag = media::tests::poster(&home, &gate);
    let show = |url: &str| say("GET", &For { watch: &home.watch, device: "", who: String::new() }.picture(url), &format!("Cookie: {leo}\r\n"));
    for at in [format!("http://127.0.0.1:{port}/media"), "http://nas.lan:18333/media".into(), "home:".into()] {
        let p = show(&format!("{at}/Items/{gate}/Images/Primary?tag={tag}&ApiKey={}", home.watch.own));
        assert!(p.0 == 200 && p.1.contains("image/jpeg"), "{at} {}", p.1);
    }
    assert_eq!(show(&format!("home:/Items/{gate}/Images/Primary?tag=x")).0, 404);
    assert_eq!(stream::plain_picture(&home.watch, &format!("http://127.0.0.1:1/media/Items/a/Images/Primary?tag=b&ApiKey={}", home.watch.own)), "home:/Items/a/Images/Primary?tag=b");
    let theirs = "http://nas.lan/media/Items/a/Images/Primary?tag=b";
    assert_eq!(stream::plain_picture(&home.watch, theirs), theirs, "a Jellyfin may have its pictures at the same path");
    // Lists of Home over the line, as whoever watches here; nothing that is not a list, and never as somebody else.
    let films = m.ask(r#""home_ask","GET","/media/Items?includeItemTypes=Movie&recursive=true""#);
    assert!(films.starts_with("0,") && films.contains(&gate), "{films}");
    assert!(m.ask(r#""home_ask","GET","/media/UserViews""#).contains("LectusKind"));
    for p in ["/media/Users", "/media/System/Info", "/media/Library/VirtualFolders", "/media/QuickConnect/Authorize", "/media/Sessions/Logout", "/media/", "/media/Nothing"] {
        assert_eq!(m.ask(&format!("\"home_ask\",\"GET\",\"{p}\"")), "1,\"path\"", "{p}");
        assert_eq!(m.ask(&format!("\"home_ask\",\"POST\",\"{p}\",{{}}")), "1,\"path\"", "{p}");
    }
    for p in ["PlaybackInfo", "Images/Primary", "File", "Download"] {
        assert!(m.ask(&format!("\"home_ask\",\"GET\",\"/media/Items/{gate}/{p}\"")).starts_with("1,"), "{p}");
    }
    let heart = format!("\"home_ask\",\"POST\",\"/media/UserFavoriteItems/{gate}");
    assert_eq!(l.ask(&format!("{heart}?userId=0\"")), "1,\"own\"");
    assert!(home.keep.value(&format!("love|0|{gate}")).is_none());

    // A new shelf is news.
    m.ask("\"home_devices\"");
    std::thread::sleep(Duration::from_millis(200));
    k.library_is(7);
    assert!(std::iter::from_fn(|| m.next()).any(|x| x == "[\"library\",7]"));

    // Tickets for screens, as over the network.
    assert_eq!(m.ask(r#""home_ask","POST","/v1/tickets",{"items":[]}"#), r#"1,"bad""#);
    assert_eq!(m.ask(r#""home_ask","POST","/v1/tickets",{"items":[{"sid":"ab","kind":0,"id":"1"}]}"#), r#"1,"service""#);
    assert_eq!(m.ask(r#""home_ask","DELETE","/v1/tickets/x""#), r#"1,"ticket""#);

    // Let go of, it is over at once: on the line, for streams and for a new visit.
    assert_eq!(m.ask("\"home_let_go\",\"ffffffffffffffff\""), "0,null");
    let mut last = String::new();
    while let Some(x) = l.next() {
        last = x;
    }
    assert_eq!(last, "[\"gone\"]");
    assert_eq!(say("GET", &t, &format!("Cookie: {leo}\r\n")).0, 401);
    let out = say("POST", "/web/out", &format!("Cookie: {mia}\r\n"));
    assert!(out.0 == 200 && out.1.contains("Max-Age=0"));
    assert!(say("GET", "/web/me", &format!("Cookie: {mia}\r\n")).1.ends_with("\r\n\r\n{}"));
    let _ = std::fs::remove_dir_all(&d);
}
