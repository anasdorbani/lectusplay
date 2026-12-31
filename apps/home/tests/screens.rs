//! Screens of the home with Home as the remote: the real program, and the Chromecast and the DLNA TV of apps/cast/tests that are none. Everything is on 127.0.0.1, nobody asks the real network.
#![cfg(not(any(target_os = "android", target_os = "ios")))]

#[path = "../../cast/tests/stand/mod.rs"]
mod stand;

use serde_json::{Value, json};
use stand::*;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::Ordering::SeqCst;
use std::time::Duration;

/// Three minutes, so that a place in them is worth writing.
const MS: u64 = 180_000;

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
fn film(at: &Path, name: &str, age: &str) {
    let d = at.join(name);
    std::fs::create_dir_all(&d).unwrap();
    let f = d.join(format!("{name}.mp4"));
    let ok = Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-nostdin",
            "-f",
            "lavfi",
            "-i",
            "testsrc=s=160x90:r=5",
            "-f",
            "lavfi",
            "-i",
            "anullsrc=r=48000:cl=stereo",
            "-t",
            "180",
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-metadata",
        ])
        .arg(format!("comment={name}"))
        .arg(&f)
        .status();
    assert!(ok.unwrap().success());
    let (title, year) = name.trim_end_matches(')').split_once(" (").unwrap();
    std::fs::write(d.join("movie.nfo"), format!("<movie><title>{title}</title><year>{year}</year><mpaa>{age}</mpaa></movie>")).unwrap();
}

impl Home {
    fn new(ssdp: u16, mdns: u16) -> Home {
        let dir = std::env::temp_dir().join(format!("lp-screens-{}-{ssdp}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        film(&dir.join("films"), "The Copper Gate (1994)", "PG-13");
        film(&dir.join("films"), "A Quiet River (2003)", "G");
        let port = TcpListener::bind((HERE, 0)).unwrap().local_addr().unwrap().port();
        let mut c = Command::new(env!("CARGO_BIN_EXE_lectusplay-home"));
        c.arg("--data").arg(dir.join("data")).arg("--port").arg(port.to_string()).arg("--films").arg(dir.join("films"));
        // Nobody outside is asked: nothing listens there.
        c.env("HOME_OUTSIDE", "http://127.0.0.1:9").env("HOME_FOUND_PORT", "0").env("HOME_SCREENS", format!("127.0.0.1:{ssdp},127.0.0.1:{mdns}"));
        let run = c.stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
        let h = Home { run, port, dir };
        wait("Home answers", || TcpStream::connect((HERE, port)).is_ok());
        h
    }
    /// The status, the headers and the body. Home is asked under an address of a home network, as a phone would.
    fn raw(&self, method: &str, path: &str, token: &str, body: &str) -> (u16, String, Vec<u8>) {
        let mut s = TcpStream::connect((HERE, self.port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(30))).unwrap();
        write!(s, "{method} {path} HTTP/1.1\r\nHost: 192.168.77.20:{}\r\nAuthorization: Bearer {token}\r\nRange: bytes=0-99\r\nContent-Length: {}\r\n\r\n{body}", self.port, body.len()).unwrap();
        let mut b = vec![];
        let _ = s.read_to_end(&mut b);
        let at = b.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
        let head = String::from_utf8_lossy(&b[..at]).into_owned();
        (head[9..12].parse().unwrap(), head, b.split_off(at + 4))
    }
    fn ask(&self, method: &str, path: &str, token: &str, body: Value) -> (u16, Value) {
        let (code, _, b) = self.raw(method, path, token, &if body.is_null() { String::new() } else { body.to_string() });
        (code, serde_json::from_slice(&b).unwrap_or_default())
    }
    fn records(&self, token: &str) -> Vec<(String, Value)> {
        let l = self.ask("POST", "/v1/sync", token, json!({"since": 0, "set": []})).1;
        l["set"].as_array().unwrap().iter().map(|x| (x["k"].as_str().unwrap().to_string(), x["v"].clone())).collect()
    }
    fn set(&self, token: &str, l: &[(&str, Value)]) {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64;
        let l: Vec<Value> = l.iter().map(|(k, v)| json!({"k": k, "t": t, "v": v})).collect();
        assert_eq!(self.ask("POST", "/v1/sync", token, json!({"since": 0, "set": l})).0, 200);
    }
    fn seen(&self, token: &str, who: &str, name: &str) -> Value {
        self.records(token).into_iter().find(|(k, v)| k.starts_with(&format!("seen|{who}|")) && v["name"] == name).map_or(Value::Null, |x| x.1)
    }
    /// What a screen gets under the address it was given.
    fn fetched(&self, url: &str) -> (u16, String, usize) {
        let path = url.strip_prefix(&format!("http://192.168.77.20:{}", self.port)).unwrap_or_else(|| panic!("{url}"));
        let (code, head, b) = self.raw("GET", path, "", "");
        (code, head, b.len())
    }
}

/// A home with three people, a TV that joined, and the numbers of its two films.
fn made(h: &Home) -> (String, String, String) {
    let t = h.ask("POST", "/v1/join", "", json!({"device": {"id": "00112233aabbccdd", "name": "Phone", "kind": "phone"}})).1["token"].as_str().unwrap().to_string();
    h.set(&t, &[("person|0", json!({"name": "Mia", "admin": true})), ("person|7", json!({"name": "Leo", "kids": true})), ("person|8", json!({"name": "Kim"}))]);
    let mut l = Value::Null;
    wait("the films are there", || {
        std::thread::sleep(Duration::from_millis(200));
        l = h.ask("GET", "/media/Items?recursive=true&includeItemTypes=Movie,Video&fields=OfficialRating&sortBy=SortName", &t, Value::Null).1;
        l["Items"].as_array().is_some_and(|l| l.len() == 2 && l.iter().all(|i| i["OfficialRating"].is_string() && i["RunTimeTicks"].as_u64() > Some(1)))
    });
    let id = |n: usize| l["Items"][n]["Id"].as_str().unwrap().to_string();
    (t, id(0), id(1))
}
fn screens(h: &Home, t: &str) -> Vec<Value> {
    let mut l = Value::Null;
    wait("the search ends", || {
        std::thread::sleep(Duration::from_millis(200));
        l = h.ask("GET", "/v1/screens?who=8", t, Value::Null).1;
        l["looking"] == false
    });
    l["screens"].as_array().unwrap().clone()
}

#[test]
fn home_holds_the_remote() {
    LONG.store(MS, SeqCst);
    let (tv, stick) = (Tv::new(Manners::default()), Stick::new());
    let h = Home::new(tv.udp, stick.mdns);
    let (t, gate, river) = made(&h);
    assert_eq!((h.ask("GET", "/v1/screens", "", Value::Null).0, h.ask("GET", "/v1/hello", "", Value::Null).1["screens"].clone()), (401, json!(true)));
    let l = screens(&h, &t);
    let of = |w: &str| l.iter().find(|s| s["way"] == w).unwrap_or_else(|| panic!("{l:?}"));
    // Both stand on this one computer, so only the better way of the two is shown; the other one works all the same.
    let cast = of("chromecast")["id"].as_str().unwrap().to_string();
    assert_eq!((of("chromecast")["name"].as_str(), of("chromecast")["at"].is_null(), of("chromecast")["now"].is_null()), (Some("Küche"), true, true));
    let ask = |id: &str, what: &str, who: &str, b: Value| h.ask("POST", &format!("/v1/screens/{id}/{what}?who={who}"), &t, b);
    let now = |id: &str, who: &str, since: u64| h.ask("GET", &format!("/v1/screens/{id}/now?who={who}&since={since}"), &t, Value::Null);
    assert_eq!((ask("nothing", "play", "8", json!({"items": [{"item": gate}]})).0, now(&cast, "8", 0).0), (404, 404));

    // A film from its middle, then the next one by itself.
    let (code, v) = ask(&cast, "play", "8", json!({"items": [{"item": gate}, {"item": river}], "from": 90_000}));
    assert_eq!((code, v["state"].as_str(), v["who"].as_str(), v["item"].as_u64(), v["length"].as_u64()), (200, Some("playing"), Some("8"), Some(0), Some(MS)), "{v}");
    assert!((90_000..93_000).contains(&v["ms"].as_u64().unwrap()) && v["items"][0]["title"] == "The Copper Gate" && v["items"][1]["id"] == river.as_str(), "{v}");
    let m = stick.last("QUEUE_LOAD")["items"][0]["media"].clone();
    let url = m["contentId"].as_str().unwrap().to_string();
    let (code, head, n) = h.fetched(&url);
    assert_eq!((code, n, head.contains("Access-Control-Allow-Origin: *"), head.contains("Content-Type: video/mp4")), (206, 100, true, true), "{head}");
    // Everybody at home sees it, and can hold the remote.
    let first = now(&cast, "0", 0).1;
    assert_eq!((first["state"].as_str(), h.ask("GET", "/v1/screens", &t, Value::Null).1["screens"][0]["now"]["items"][0]["title"].as_str()), (Some("playing"), Some("The Copper Gate")));
    let v = ask(&cast, "tell", "0", json!({"do": "pause"})).1;
    assert_eq!(v["state"], "paused");
    let later = now(&cast, "0", first["n"].as_u64().unwrap()).1;
    assert!(later["n"].as_u64() > first["n"].as_u64() && later["state"] == "paused");
    wait("the pause is written", || h.seen(&t, "8", "The Copper Gate")["pos"].as_u64().is_some_and(|p| (90..95).contains(&p)));
    let s = h.seen(&t, "8", "The Copper Gate");
    assert_eq!((s["done"].clone(), s["len"].as_u64(), s["year"].as_u64()), (json!(false), Some(180), Some(1994)));
    assert_eq!(
        (ask(&cast, "tell", "8", json!({"do": "volume", "to": 0.25})).1["volume"].clone(), ask(&cast, "tell", "8", json!({"do": "to"})).0, ask(&cast, "tell", "8", json!({"do": "dance"})).0),
        (json!(0.25), 400, 400)
    );

    // A child may not see this one: not what it is, no remote, and it does not take the screen away.
    let v = now(&cast, "7", 0).1;
    assert!(v["hidden"] == true && v["items"] == json!([]) && v["who"].is_null() && !v.to_string().contains("Copper"), "{v}");
    assert_eq!((ask(&cast, "tell", "7", json!({"do": "stop"})).1, ask(&cast, "play", "7", json!({"items": [{"item": river}]})).1), (json!({"why": "limit"}), json!({"why": "busy"})));

    // To its end: it is seen, and the next one begins.
    ask(&cast, "tell", "8", json!({"do": "to", "to": MS - 1500}));
    ask(&cast, "tell", "8", json!({"do": "go"}));
    wait("the next one plays", || now(&cast, "8", 0).1["item"] == 1);
    wait("the first is seen", || h.seen(&t, "8", "The Copper Gate")["done"] == true);
    assert_eq!(ask(&cast, "tell", "8", json!({"do": "to", "to": 60_000})).0, 200);
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(ask(&cast, "tell", "8", json!({"do": "stop"})).1["state"], "idle");
    wait("where it was stopped is written", || h.seen(&t, "8", "A Quiet River")["pos"].as_u64().is_some_and(|p| (60..65).contains(&p)));
    wait("the ticket is over", || h.fetched(&url).0 == 404);

    // Leo may see the river, until the admin says otherwise.
    assert_eq!(ask(&cast, "play", "7", json!({"items": [{"item": gate}]})).1, json!({"why": "limit"}));
    assert_eq!(ask(&cast, "play", "7", json!({"items": [{"item": river}]})).1["state"], "playing");
    h.set(&t, &[("limit|7", json!({"age": 12, "until": "06:00", "minutes": 0}))]);
    wait("it ends when the time is over", || now(&cast, "7", 0).1["state"] == "idle");
    assert_eq!((now(&cast, "7", 0).1["why"].as_str(), ask(&cast, "play", "7", json!({"items": [{"item": river}]})).1), (Some("time"), json!({"why": "time"})));
    h.set(&t, &[("limit|7", json!({"age": 12}))]);
    assert_eq!(ask(&cast, "play", "7", json!({"items": [{"item": river}]})).1["state"], "playing");
    h.set(&t, &[("limit|7", json!({"services": []}))]);
    wait("it ends when the film is not for them any more", || now(&cast, "8", 0).1["state"] == "idle");
    assert_eq!(now(&cast, "7", 0).1["why"], "limit");
}

#[test]
fn a_dlna_tv() {
    LONG.store(MS, SeqCst);
    // Only the TV is there: nobody answers for the others.
    let nobody = std::net::UdpSocket::bind((HERE, 0)).unwrap();
    let tv = Tv::new(Manners::default());
    let h = Home::new(tv.udp, nobody.local_addr().unwrap().port());
    let (t, _, river) = made(&h);
    let l = screens(&h, &t);
    assert_eq!((l.len(), l[0]["way"].as_str(), l[0]["name"].as_str()), (1, Some("dlna"), Some("Kids' room")), "{l:?}");
    let id = l[0]["id"].as_str().unwrap();
    let ask = |what: &str, b: Value| h.ask("POST", &format!("/v1/screens/{id}/{what}?who=8"), &t, b);
    let (code, v) = ask("play", json!({"items": [{"item": river}], "from": 30_000}));
    assert_eq!((code, v["state"].as_str(), v["items"][0]["title"].as_str()), (200, Some("playing"), Some("A Quiet River")), "{v}");
    let (code, head, _) = h.fetched(&tv.url());
    assert!(code == 206 && head.contains("contentFeatures.dlna.org: DLNA.ORG_OP=01"), "{head}");
    // It says nothing any more, and comes back.
    tv.silent.store(true, SeqCst);
    wait("it is away", || h.ask("GET", &format!("/v1/screens/{id}/now?who=8"), &t, Value::Null).1["away"] == true);
    tv.silent.store(false, SeqCst);
    wait("it is back", || {
        let v = h.ask("GET", &format!("/v1/screens/{id}/now?who=8"), &t, Value::Null).1;
        v["away"] == false && v["state"] == "playing"
    });
    // The device that began it is let go: nothing plays on.
    let other = h.ask("POST", "/v1/code", &t, json!({})).1["code"].as_str().unwrap().to_string();
    let t2 = h.ask("POST", "/v1/join", "", json!({"code": other, "device": {"id": "00112233aabbccde", "name": "TV", "kind": "tv"}})).1["token"].as_str().unwrap().to_string();
    assert_eq!(h.ask("DELETE", "/v1/devices/00112233aabbccdd", &t2, Value::Null).0, 200);
    wait("it stops", || h.ask("GET", &format!("/v1/screens/{id}/now?who=8"), &t2, Value::Null).1["state"] == "idle");
    assert_eq!(tv.count("Stop"), 1, "{:?}", tv.asked.lock().unwrap());
    wait("the place is kept", || h.seen(&t2, "8", "A Quiet River")["pos"].as_u64() >= Some(30));
}
