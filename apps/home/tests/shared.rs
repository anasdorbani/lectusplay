//! A channel that several watch through Home is one screen for the service: the real program and a service that lets in one at a time. Everything is on 127.0.0.1.
#![cfg(not(any(target_os = "android", target_os = "ios")))]

use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering::SeqCst};
use std::time::{Duration, Instant};

const SID: &str = "ab00000000000000";

/// A service with two channels and one screen.
#[derive(Default)]
struct Tv {
    now: AtomicU32,
    asked: AtomicU32,
    refused: AtomicU32,
}
impl Tv {
    fn start(ts: Vec<u8>) -> (Arc<Tv>, u16) {
        let (l, t) = (TcpListener::bind("127.0.0.1:0").unwrap(), Arc::new(Tv::default()));
        let (port, me, ts) = (l.local_addr().unwrap().port(), t.clone(), Arc::new(ts));
        std::thread::spawn(move || {
            for s in l.incoming().flatten() {
                let (me, ts) = (me.clone(), ts.clone());
                std::thread::spawn(move || me.answer(s, port, &ts));
            }
        });
        (t, port)
    }
    fn answer(&self, mut s: TcpStream, port: u16, ts: &[u8]) -> Option<()> {
        let mut r = BufReader::new(s.try_clone().ok()?);
        let (mut first, mut l) = (String::new(), String::new());
        r.read_line(&mut first).ok()?;
        while r.read_line(&mut l).ok()? > 2 {
            l.clear();
        }
        let path = first.split(' ').nth(1)?;
        if path == "/list.m3u" {
            let one = |n: u32, group: &str| format!("#EXTINF:-1 tvg-id=\"c{n}\" group-title=\"{group}\",Channel {n}\nhttp://127.0.0.1:{port}/live/{n}.ts\n");
            let b = format!("#EXTM3U\n{}{}", one(1, "News"), one(2, "Late"));
            return write!(s, "HTTP/1.1 200 OK\r\nContent-Type: audio/x-mpegurl\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{b}", b.len()).ok();
        }
        if !path.starts_with("/live/") {
            return write!(s, "HTTP/1.1 404 X\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").ok();
        }
        self.asked.fetch_add(1, SeqCst);
        let first = self.now.fetch_add(1, SeqCst) == 0;
        if first {
            let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Type: video/mp2t\r\nConnection: close\r\n\r\n");
            for p in ts.chunks(188 * 40).cycle() {
                if s.write_all(p).is_err() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(40));
            }
        } else {
            self.refused.fetch_add(1, SeqCst);
            let _ = write!(s, "HTTP/1.1 403 X\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        }
        self.now.fetch_sub(1, SeqCst);
        Some(())
    }
}

struct Home {
    run: Child,
    port: u16,
    dir: PathBuf,
}
impl Drop for Home {
    fn drop(&mut self) {
        let _ = self.run.kill();
        let _ = self.run.wait();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}
fn wait(what: &str, mut f: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(60);
    while !f() {
        assert!(Instant::now() < end, "{what}");
        std::thread::sleep(Duration::from_millis(100));
    }
}
impl Home {
    /// An answer that is still on its way: the status, and what reads the rest.
    fn open(&self, method: &str, path: &str, token: &str, body: &str) -> (u16, String, BufReader<TcpStream>) {
        let mut s = TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(40))).unwrap();
        let sign = if token.is_empty() { String::new() } else { format!("Authorization: Bearer {token}\r\n") };
        write!(s, "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n{sign}Content-Length: {}\r\n\r\n{body}", self.port, body.len()).unwrap();
        let (mut r, mut head) = (BufReader::new(s), String::new());
        while !head.ends_with("\r\n\r\n") {
            assert!(r.read_line(&mut head).unwrap() > 0, "{head}");
        }
        (head[9..12].parse().unwrap(), head, r)
    }
    fn ask(&self, method: &str, path: &str, token: &str, body: Value) -> (u16, Value) {
        let (code, _, mut r) = self.open(method, path, token, &if body.is_null() { String::new() } else { body.to_string() });
        let mut b = vec![];
        let _ = r.read_to_end(&mut b);
        (code, serde_json::from_slice(&b).unwrap_or_default())
    }
    fn set(&self, token: &str, l: &[(&str, Value)]) {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64;
        let l: Vec<Value> = l.iter().map(|(k, v)| json!({"k": k, "t": t, "v": v})).collect();
        assert_eq!(self.ask("POST", "/v1/sync", token, json!({"since": 0, "set": l})).0, 200);
    }
}
fn take(r: &mut impl Read, n: usize) -> Vec<u8> {
    let mut b = vec![0; n];
    r.read_exact(&mut b).unwrap();
    b
}

#[test]
fn one_screen_for_everybody() {
    let dir = std::env::temp_dir().join(format!("lp-shared-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let clip = dir.join("clip.ts");
    let made = Command::new("ffmpeg")
        .args("-v error -nostdin -f lavfi -i testsrc2=s=320x180:r=25 -f lavfi -i sine -t 20 -c:v libx264 -preset ultrafast -g 25 -pix_fmt yuv420p -c:a aac".split(' '))
        .arg(&clip)
        .status();
    if made.is_err() {
        return eprintln!("no ffmpeg here");
    }
    let (tv, at) = Tv::start(std::fs::read(&clip).unwrap());
    let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let mut c = Command::new(env!("CARGO_BIN_EXE_lectusplay-home"));
    c.arg("--data").arg(dir.join("data")).arg("--port").arg(port.to_string());
    c.env("HOME_OUTSIDE", "http://127.0.0.1:9").env("HOME_FOUND_PORT", "0").env("HOME_SCREENS", "off");
    let h = Home { run: c.stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap(), port, dir };
    wait("Home answers", || TcpStream::connect(("127.0.0.1", port)).is_ok());
    let t = h.ask("POST", "/v1/join", "", json!({"device": {"id": "00112233aabbccdd", "name": "Phone", "kind": "phone"}})).1["token"].as_str().unwrap().to_string();
    let list = format!("http://127.0.0.1:{at}/list.m3u");
    let service = json!({"type": "m3u", "name": "Lantern TV", "addresses": [], "user": "", "pass": "", "url": list, "guide": "", "on": true});
    h.set(&t, &[("person|0", json!({"name": "Mia", "admin": true})), ("person|7", json!({"name": "Leo", "kids": true})), (&format!("service|{SID}"), service)]);
    assert_eq!(h.ask("PUT", "/v1/recordings/settings", &t, json!({"screens": {SID: 1}})).0, 200);

    // The numbers of the channels, as every device knows them.
    let mut l = Value::Null;
    wait("the channels", || {
        l = h.ask("GET", "/v1/live/channels", &t, Value::Null).1;
        l["count"] == 2
    });
    let of = |name: &str| {
        let c = l["channels"].as_array().unwrap().iter().find(|c| c["name"] == name).unwrap().clone();
        c["id"].as_str().unwrap().splitn(3, ':').nth(2).unwrap().to_string()
    };
    let (one, two) = (of("Channel 1"), of("Channel 2"));
    let want = |who: &str, channel: &str, token: &str| h.ask("POST", &format!("/v1/shared?userId={who}"), token, json!({"sid": SID, "channel": channel}));

    // Nothing of it until the admin wants it.
    assert_eq!((want("0", &one, &t).0, want("0", &one, "").0), (404, 401));
    h.set(&t, &[(&format!("share|{SID}"), json!({"on": true})), ("limit|7", json!({"groups": {format!("{SID}:0"): {"mode": "not", "ids": ["Late"]}}}))]);
    let at = |who: &str, c: &str| {
        let (code, v) = want(who, c, &t);
        assert_eq!(code, 200, "{v}");
        v["at"].as_str().unwrap().to_string()
    };
    let (mine, his) = (at("0", &one), at("7", &one));
    assert!(mine != his && !mine.contains(SID));
    // A child may have what it sees in its list, and nothing else.
    assert_eq!(want("7", &two, &t).0, 404);

    // Two devices and one connection. The address is enough, as a player asks with nothing else.
    let (code, head, mut a) = h.open("GET", &mine, "", "");
    assert!(code == 200 && head.contains("Content-Type: video/mp2t"), "{head}");
    let x = take(&mut a, 188 * 2000);
    let (code, _, mut b) = h.open("GET", &his, "", "");
    let y = take(&mut b, 188 * 400);
    assert!(code == 200 && x.chunks(188).chain(y.chunks(188)).all(|p| p[0] == 0x47));
    assert_eq!((tv.asked.load(SeqCst), tv.now.load(SeqCst)), (1, 1));
    // Another channel has no screen now.
    let third = at("0", &two);
    assert_eq!((h.open("GET", &third, "", "").0, h.open("GET", "/shared/00/play.ts", "", "").0, h.open("POST", &mine, "", "").0), (429, 404, 405));

    // A screen that Home feeds goes with them, and is none of its own.
    let (code, v) = h.ask("POST", "/v1/tickets?userId=0", &t, json!({"items": [{"sid": SID, "kind": 0, "id": one}], "mimes": ["video/mp2t"], "stream": true}));
    let url = v["items"][0]["url"].as_str().unwrap_or_else(|| panic!("{code} {v}")).to_string();
    let path = &url[url.find("/s/").unwrap()..];
    let (code, head, mut c) = h.open("GET", path, "", "");
    assert!(code == 200 && take(&mut c, 188 * 200)[0] == 0x47, "{head}");
    assert_eq!((tv.asked.load(SeqCst), tv.refused.load(SeqCst)), (1, 0));

    // Who may not any more loses it in a moment; the others go on.
    h.set(&t, &[("limit|7", json!({"services": []}))]);
    let began = Instant::now();
    let mut rest = vec![];
    let _ = b.read_to_end(&mut rest);
    assert!(began.elapsed() < Duration::from_secs(20) && h.open("GET", &his, "", "").0 == 403);
    take(&mut a, 188 * 400);
    drop((a, b, c));
    wait("the screen is free", || tv.now.load(SeqCst) == 0);
    let (code, _, mut a) = h.open("GET", &third, "", "");
    assert!(code == 200 && take(&mut a, 188)[0] == 0x47);
}
