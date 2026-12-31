//! Films to take along, over the network and with the ffmpeg of this computer.

use super::tests::{At, id, items, stock};
use super::*;
use crate::web::tests::ask as raw;
use lectusplay_library::convert::{find_tools, probe};
use std::time::{Duration, Instant};

#[test]
fn a_smaller_one() {
    let Some(tools) = find_tools(std::path::Path::new("")) else {
        eprintln!("no ffmpeg here");
        return;
    };
    let h = At::with("loads", |d| {
        std::fs::create_dir_all(d.join("films")).unwrap();
        let film = d.join("films/gate.mkv");
        let made = std::process::Command::new(&tools.ffmpeg)
            .args(["-v", "error", "-y", "-f", "lavfi", "-i", "testsrc2=s=320x180:r=12:d=6", "-f", "lavfi", "-i", "sine=d=6", "-c:v", "mpeg4", "-c:a", "ac3"])
            .arg(&film)
            .status();
        assert!(made.unwrap().success());
        let mut l = items();
        let f = &mut l.iter_mut().find(|i| i.id == id("gate.mkv")).unwrap().files[0];
        (f.inside, f.size) = (probe(&tools, &film).unwrap(), film.metadata().unwrap().len());
        stock(d, l, false).converts(&d.join("data/library"))
    });
    later::open(&h.home, &h.dir.join("data/library"));
    let k = &h.home.keep;
    let tv = k.join("", "", "00112233aabbccdd", "TV", "tv").unwrap();
    h.put("person|0", r#"{"name":"Mia","admin":true}"#);
    h.put("person|7", r#"{"name":"Leo"}"#);
    let leo = k.all().let_in("ffffffffffffffff", "Tablet", "tablet", "7").unwrap();
    let send = |method: &str, path: &str, body: Value, t: &str| {
        let b = if body.is_null() { String::new() } else { body.to_string() };
        let (code, all) = raw(h.port, &format!("{method} /v1/downloads{path} HTTP/1.1\r\nHost: 127.0.0.1\r\nAuthorization: Bearer {t}\r\nContent-Length: {}\r\n\r\n{b}", b.len()));
        let b = all.split_once("\r\n\r\n").unwrap().1;
        (code, serde_json::from_str::<Value>(b).unwrap_or_else(|_| b.len().into()))
    };
    let gate = id("gate.mkv");
    let phone = json!({"DirectPlayProfiles": [{"Type": "Video", "Container": "mp4", "VideoCodec": "h264", "AudioCodec": "aac"}]});
    let want = json!({"item": gate, "file": gate, "size": "small", "profile": phone});

    // Without a word about the device it takes everything.
    let same = |b: Value| send("POST", "/sizes", b, &leo).1["sizes"].as_array().unwrap().iter().map(|s| s["same"].as_bool().unwrap()).collect::<Vec<_>>();
    assert_eq!((same(json!({"item": gate})), same(want.clone())), (vec![true; 3], vec![false; 3]));
    assert_eq!(send("POST", "", json!({"item": gate, "size": "best"}), &leo).1["id"], "");
    for (body, code) in [(json!({"item": "x"}), 404), (json!({"item": gate, "file": id("river.mkv")}), 404), (json!({"item": gate, "size": "huge"}), 400), (Value::Null, 400)] {
        assert_eq!(send("POST", "", body.clone(), &leo).0, code, "{body}");
    }
    assert_eq!((send("GET", "", Value::Null, "x").0, send("GET", "/x/file", Value::Null, &leo).0, send("GET", "/socket", Value::Null, &leo).0), (401, 404, 404));

    let one = send("POST", "", want.clone(), &leo).1;
    let number = one["id"].as_str().unwrap().to_string();
    assert_eq!((one["key"].as_str(), one["size"].as_str(), number.len()), (Some(gate.as_str()), Some("small"), 16));
    let end = Instant::now() + Duration::from_secs(60);
    while send("GET", "", Value::Null, &leo).1["list"][0]["state"] != "ready" {
        assert!(Instant::now() < end, "{}", send("GET", "", Value::Null, &leo).1);
        std::thread::sleep(Duration::from_millis(100));
    }
    let file = format!("/{number}/file");
    let (code, whole) = raw(h.port, &format!("GET /v1/downloads{file} HTTP/1.1\r\nHost: 127.0.0.1\r\nAuthorization: Bearer {leo}\r\nRange: bytes=4-7\r\n\r\n"));
    assert!(code == 206 && whole.ends_with("ftyp") && whole.contains("ETag:") && whole.contains("video/mp4"), "{whole}");
    // Another device has asked for nothing, and the admin sees what there is.
    assert_eq!((send("GET", "", Value::Null, &tv).1, send("GET", &file, Value::Null, &tv).0), (json!({"list": []}), 404));
    let state = raw(h.port, &format!("GET /v1/converter HTTP/1.1\r\nHost: 127.0.0.1\r\nAuthorization: Bearer {tv}\r\n\r\n")).1;
    assert!(state.contains(&number), "{state}");
    // Limits count from the moment they are set.
    h.put("limit|7", r#"{"age":7}"#);
    assert_eq!((send("GET", "", Value::Null, &leo).1, send("GET", &file, Value::Null, &leo).0, send("POST", "/sizes", want, &leo).0), (json!({"list": []}), 404, 404));
    h.put("limit|7", r#"{"age":18}"#);
    assert_eq!((send("POST", &format!("/{number}/had"), Value::Null, &leo).0, send("GET", &file, Value::Null, &leo).0), (200, 200));
    // The device leaves, and with it goes the file.
    assert_eq!(raw(h.port, &format!("DELETE /v1/devices/ffffffffffffffff HTTP/1.1\r\nHost: 127.0.0.1\r\nAuthorization: Bearer {tv}\r\n\r\n")).0, 200);
    assert!(!h.dir.join(format!("data/library/loads/{number}.mp4")).exists());
    h.home.library.get().unwrap().stop();
}
