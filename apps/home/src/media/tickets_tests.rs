//! A screen that has nothing but a ticket, over the network.

use super::tests::{At, film, id, item, items, picture, stock};
use super::*;
use crate::web::tests::ask as raw;
use lectusplay_library::convert::{find_tools, probe};
use lectusplay_library::know::{Look, Sort};

const HOST: &str = "192.168.1.10:8787";

/// The code and the head in small letters, and how much came after it.
fn get(h: &At, method: &str, path: &str, more: &str) -> (u16, String, String) {
    let (code, all) = raw(h.port, &format!("{method} {path} HTTP/1.1\r\nHost: {HOST}\r\nOrigin: https://www.gstatic.com\r\n{more}\r\n"));
    let (head, body) = all.split_once("\r\n\r\n").unwrap();
    (code, head.to_lowercase(), body.into())
}
fn send(h: &At, method: &str, path: &str, b: Value, t: &str) -> (u16, Value) {
    let b = if b.is_null() { String::new() } else { b.to_string() };
    let (code, all) = raw(h.port, &format!("{method} /v1/tickets{path} HTTP/1.1\r\nHost: {HOST}\r\nAuthorization: Bearer {t}\r\nContent-Length: {}\r\n\r\n{b}", b.len()));
    (code, serde_json::from_str(all.split_once("\r\n\r\n").unwrap().1).unwrap_or_default())
}
/// The path of an address, which is one of the home network.
fn path(v: &Value) -> String {
    v.as_str().unwrap().strip_prefix(&format!("http://{HOST}")).unwrap_or_else(|| panic!("{v}")).into()
}
fn plays(container: &str, video: &str, sound: &str) -> Value {
    json!({"DirectPlayProfiles": [{"Type": "Video", "Container": container, "VideoCodec": video, "AudioCodec": sound}],
        "TranscodingProfiles": [{"Type": "Video", "Container": "ts", "Protocol": "hls", "VideoCodec": "h264", "AudioCodec": "aac"}],
        "SubtitleProfiles": [{"Format": "vtt", "Method": "External"}, {"Format": "srt", "Method": "External"}]})
}

#[test]
fn one_title_and_nothing_else() {
    let h = At::with("tickets", |d| {
        let mut l = items();
        l.push(item(Sort::Photo, "Pier", "films"));
        l.last_mut().unwrap().files = vec![film("p.jpg")];
        stock(d, l, false)
    });
    let k = &h.home.keep;
    k.join("", "", "00112233aabbccdd", "TV", "tv").unwrap();
    h.put("person|0", r#"{"name":"Mia","admin":true}"#);
    h.put("person|7", r#"{"name":"Leo"}"#);
    let leo = k.all().let_in("ffffffffffffffff", "Phone", "phone", "7").unwrap();
    let eve = k.all().let_in("eeeeeeeeeeeeeeee", "Tablet", "tablet", "7").unwrap();
    let gate = id("gate.mkv");
    let ask = |more: Value| {
        let mut b = json!({"items": [{"item": gate}], "profile": plays("mkv", "", ""), "mimes": ["video/x-mkv", "video/mp4"], "words": "srt", "stream": true});
        b.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        send(&h, "POST", "", b, &leo)
    };

    let (code, all) = ask(json!({}));
    let one = &all["items"][0];
    assert_eq!(
        (code, one["mime"].as_str(), one["form"].as_str(), one["sort"].as_str(), one["ms"].as_u64(), one["id"].as_str()),
        (200, Some("video/x-mkv"), Some("file"), Some("film"), Some(90_000), Some(&*gate)),
        "{all}"
    );
    assert!(all["until"].as_i64().unwrap() > crate::keep::now() && !all.to_string().contains(&leo));
    let url = path(&one["url"]);
    let ticket = url.split('/').nth(2).unwrap().to_string();
    assert!(ticket.len() == 32 && url.ends_with("/play.mkv"), "{url}");

    // As it is, in parts, and with all that screens look at.
    let (code, head, body) = get(&h, "GET", &url, "Range: bytes=2-4\r\ngetCaptionInfo.sec: 1\r\n");
    assert_eq!((code, body.as_str()), (206, "234"), "{head}");
    let words = path(&one["words"][0]["url"]);
    for l in [
        "content-type: video/x-mkv",
        "accept-ranges: bytes",
        "access-control-allow-origin: *",
        "access-control-expose-headers: content-length, content-range, accept-ranges",
        "transfermode.dlna.org: streaming",
        "contentfeatures.dlna.org: dlna.org_op=01;dlna.org_ci=0;dlna.org_flags=01700000000000000000000000000000",
        &format!("captioninfo.sec: http://{HOST}{words}"),
    ] {
        assert!(head.lines().any(|x| x == l), "{l}\n{head}");
    }
    let (code, head, body) = get(&h, "HEAD", &url, "");
    assert!(code == 200 && body.is_empty() && head.contains("content-length: 10") && !head.contains("captioninfo"), "{head}");
    let (code, head, _) = get(&h, "OPTIONS", &url, "");
    assert!(code == 204 && head.contains("access-control-allow-headers: content-type, accept-encoding, range"), "{head}");
    assert_eq!(get(&h, "POST", &url, "Content-Length: 0\r\n").0, 405);
    let (code, head, _) = get(&h, "GET", &path(&one["picture"]), "");
    assert!(code == 200 && head.contains("image/jpeg") && head.contains("interactive"), "{head}");

    // Nothing else, and no other way with it.
    for bad in ["", "x", "../x", "play", "list.m3u8", "main.m3u8", "0.ts", "9.srt", "from/0/play.ts", "u/abc.ts", "picture.png"] {
        assert_eq!(get(&h, "GET", &format!("/s/{ticket}/{bad}"), "").0, 404, "{bad}");
    }
    assert_eq!((get(&h, "GET", "/s/00000000000000000000000000000000/play.mkv", "").0, get(&h, "GET", &format!("/s/{ticket}"), "").0), (404, 404));
    assert_eq!(raw(h.port, &format!("GET /media/Items/{gate}?ApiKey={ticket} HTTP/1.1\r\nHost: {HOST}\r\n\r\n")).0, 401);
    // By a name from outside there is none of it.
    assert_ne!(raw(h.port, &format!("GET {url} HTTP/1.1\r\nHost: tv.example.org\r\n\r\n")).0, 200);

    // What nobody can ask for.
    assert_eq!((send(&h, "POST", "", json!({}), "x").0, send(&h, "GET", "", Value::Null, &leo).0), (401, 404));
    for (b, code) in [
        (json!({"items": []}), 400),
        (json!({"items": vec![json!({"item": gate}); 51]}), 400),
        (json!({"items": [{"item": "x"}]}), 404),
        (json!({"items": [{"sid": "ab", "kind": 7, "id": "1"}]}), 400),
        (json!({"items": [{"sid": "ab", "kind": 0, "id": "1"}]}), 404),
        (json!({"words": "ass"}), 400),
        (json!({"who": "0"}), 403),
    ] {
        assert_eq!(ask(b.clone()).0, code, "{b}");
    }
    // What a device plays itself is one channel and nothing else, and what screens get is not for outside.
    for b in [
        json!({"own": true}),
        json!({"own": true, "items": [{"sid": "ab", "kind": 1, "id": "1"}]}),
        json!({"own": true, "items": [{"sid": "ab", "kind": 0, "id": "1"}, {"sid": "ab", "kind": 0, "id": "2"}]}),
    ] {
        assert_eq!(ask(b.clone()), (400, json!({"why": "own"})), "{b}");
    }
    assert_eq!(ask(json!({"own": true, "items": [{"sid": "ab", "kind": 0, "id": "1"}]})).0, 404);
    for own in ["true", "false"] {
        let b = format!(r#"{{"own":{own},"items":[{{"sid":"ab","kind":0,"id":"1"}}]}}"#);
        let (code, all) = raw(h.port, &format!("POST /v1/tickets HTTP/1.1\r\nHost: tv.example.org\r\nAuthorization: Bearer {leo}\r\nContent-Length: {}\r\n\r\n{b}", b.len()));
        assert!(code == 403 && all.contains("away"), "{all}");
    }

    // A photo, by itself and with a word for it that DLNA knows.
    let (_, all) = ask(json!({"items": [{"item": id("Pier")}]}));
    assert_eq!((all["items"][0]["sort"].as_str(), all["items"][0]["mime"].as_str(), all["items"][0]["ms"].as_u64()), (Some("photo"), Some("image/jpeg"), Some(0)), "{all}");

    // Only who made it takes it back.
    assert_eq!((send(&h, "DELETE", &format!("/{ticket}"), Value::Null, &eve).0, get(&h, "HEAD", &url, "").0), (404, 200));
    assert_eq!((send(&h, "DELETE", &format!("/{ticket}"), Value::Null, &leo).0, get(&h, "HEAD", &url, "").0), (200, 404));

    // A new limit, and a device that goes.
    let again = |n: u16| {
        let (code, all) = ask(json!({}));
        assert_eq!(code, n, "{all}");
        if code == 200 { path(&all["items"][0]["url"]) } else { all["why"].as_str().unwrap().into() }
    };
    let url = again(200);
    let sid = home_service(&h.home);
    h.put("limit|7", &format!(r#"{{"groups":{{"{sid}:1":{{"mode":"not","ids":["films"]}}}}}}"#));
    assert_eq!((get(&h, "GET", &url, "").0, again(403).as_str()), (404, "limit"));
    h.put("limit|7", "{}");
    let url = again(200);
    assert_eq!(get(&h, "HEAD", &url, "").0, 200);
    k.let_go("ffffffffffffffff").unwrap();
    assert_eq!(get(&h, "HEAD", &url, "").0, 404);
}

#[test]
fn made_for_the_screen() {
    let Some(tools) = find_tools(std::path::Path::new("")) else {
        eprintln!("no ffmpeg here");
        return;
    };
    let h = At::with("screens", |d| {
        std::fs::create_dir_all(d.join("films")).unwrap();
        let film = d.join("films/gate.mkv");
        let made = std::process::Command::new(&tools.ffmpeg)
            .args(["-v", "error", "-y", "-f", "lavfi", "-i", "testsrc2=s=320x180:r=12:d=14", "-f", "lavfi", "-i", "sine=d=14", "-c:v", "mpeg4", "-c:a", "ac3"])
            .arg(&film)
            .status();
        assert!(made.unwrap().success());
        let mut l = items();
        let f = &mut l.iter_mut().find(|i| i.id == id("gate.mkv")).unwrap().files[0];
        (f.inside, f.size) = (probe(&tools, &film).unwrap(), film.metadata().unwrap().len());
        stock(d, l, false).converts(&d.join("data/library"))
    });
    let tv = h.home.keep.join("", "", "00112233aabbccdd", "TV", "tv").unwrap();
    let ask = |stream: bool, words: &str| {
        let b = json!({"items": [{"item": id("gate.mkv")}], "profile": plays("mp4", "h264", "aac"), "mimes": ["video/mpeg"], "words": words, "stream": stream});
        let (code, mut all) = send(&h, "POST", "", b, &tv);
        assert_eq!(code, 200, "{all}");
        all["items"][0].take()
    };

    // One long answer, also from the middle.
    let one = ask(true, "");
    let url = path(&one["url"]);
    assert!(url.ends_with("/from/0/play.ts") && one["form"] == "stream" && one["mime"] == "video/mpeg" && path(&one["again"]).ends_with("/from/{ms}/play.ts"), "{one}");
    let (code, head, body) = get(&h, "HEAD", &url, "");
    assert!(
        code == 200 && body.is_empty() && !head.contains("\ncontent-length") && !head.contains("chunked") && head.contains("dlna.org_op=00;dlna.org_ci=1") && head.contains("connection: close"),
        "{head}"
    );
    let long = |url: &str| {
        let mut s = std::net::TcpStream::connect(("127.0.0.1", h.port)).unwrap();
        io::Write::write_all(&mut s, format!("GET {url} HTTP/1.1\r\nHost: {HOST}\r\n\r\n").as_bytes()).unwrap();
        let mut b = vec![];
        io::Read::read_to_end(&mut s, &mut b).unwrap();
        let at = b.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
        assert!(b.starts_with(b"HTTP/1.1 200"), "{}", String::from_utf8_lossy(&b[..at]));
        let file = h.dir.join("long.ts");
        std::fs::write(&file, &b[at..]).unwrap();
        assert!(b[at..].chunks(188).all(|p| p[0] == 0x47));
        let i = probe(&tools, &file).unwrap();
        (i.ms, i.streams.iter().map(|s| s.codec.clone()).collect::<Vec<_>>())
    };
    let (ms, codecs) = long(&url);
    assert!((13_000..15_500).contains(&ms) && codecs == ["h264", "aac"], "{ms} {codecs:?}");
    let (ms, _) = long(&path(&one["again"]).replace("{ms}", "8000"));
    assert!((5_000..9_500).contains(&ms), "{ms}");

    // A list of pieces, whose names lead to them without anything behind.
    let one = ask(false, "vtt");
    let url = path(&one["url"]);
    assert!(url.ends_with("/list.m3u8") && one["form"] == "ts" && one["mime"] == "application/x-mpegurl", "{one}");
    let (code, head, list) = get(&h, "GET", &url, "");
    let next = |l: &str| l.lines().find(|l| !l.starts_with('#')).unwrap().to_string();
    assert!(code == 200 && head.contains("content-type: application/x-mpegurl") && head.contains("access-control-allow-origin: *") && next(&list) == "main.m3u8", "{head}\n{list}");
    let base = url.strip_suffix("list.m3u8").unwrap();
    let (_, _, list) = get(&h, "GET", &format!("{base}main.m3u8"), "");
    assert_eq!(next(&list), "0.ts");
    let (code, head, said) = get(&h, "GET", &format!("{base}0.ts"), "Range: bytes=0-10\r\n");
    assert!(code == 206 && head.contains("video/mp2t") && head.contains("access-control-allow-origin: *"), "{head}\n{said}");
    // Subtitles in the form this screen wants, in UTF-8.
    let words = path(&one["words"][0]["url"]);
    assert!(words.ends_with(".vtt"), "{one}");
}

/// Songs and photos up to the bytes a screen gets.
#[test]
fn songs_and_photos() {
    let Some(tools) = find_tools(std::path::Path::new("")) else {
        eprintln!("no ffmpeg here");
        return;
    };
    let h = At::with("songs", |d| {
        std::fs::create_dir_all(d.join("films")).unwrap();
        let make = |name: &str, of: &[&str]| {
            let to = d.join("films").join(name);
            let made = std::process::Command::new(&tools.ffmpeg).args(["-v", "error", "-y", "-f", "lavfi", "-i"]).args(of).arg(&to).status();
            assert!(made.unwrap().success(), "{name}");
            let mut f = film(name);
            f.size = to.metadata().unwrap().len();
            f.inside = if name.ends_with("jpg") { Default::default() } else { probe(&tools, &to).unwrap() };
            f
        };
        let mut l = items();
        for (sort, name, f) in [(Sort::Song, "Tide", make("tide.flac", &["sine=d=6", "-ac", "2"])), (Sort::Photo, "Pier", make("p.jpg", &["testsrc2=s=260x130:d=1", "-frames:v", "1"]))] {
            let mut i = item(sort, name, "films");
            i.files = vec![f];
            i.facts.pictures = vec![picture(Look::Poster, "own:p")];
            l.push(i);
        }
        stock(d, l, false).converts(&d.join("data/library"))
    });
    let tv = h.home.keep.join("", "", "00112233aabbccdd", "TV", "tv").unwrap();
    let ask = |name: &str, container: &str, codec: &str| {
        let profile = json!({"DirectPlayProfiles": [{"Type": "Audio", "Container": container, "AudioCodec": codec}]});
        let (code, mut all) = send(&h, "POST", "", json!({"items": [{"item": id(name)}], "profile": profile}), &tv);
        assert_eq!(code, 200, "{all}");
        all["items"][0].take()
    };
    // What comes after the head, and what was said of it.
    let bytes = |url: &str, more: &str| {
        let all = crate::web::tests::ask_bytes(h.port, &format!("GET {url} HTTP/1.1\r\nHost: {HOST}\r\n{more}\r\n"));
        let at = all.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
        (String::from_utf8_lossy(&all[..at]).to_lowercase(), all[at..].to_vec())
    };

    // A screen that plays FLAC gets the file, byte for byte, and any part of it.
    let one = ask("Tide", "flac", "flac");
    let (url, flac) = (path(&one["url"]), std::fs::read(h.dir.join("films/tide.flac")).unwrap());
    assert!(url.ends_with("/play.flac") && one["form"] == "file" && one["sort"] == "song" && one["mime"] == "audio/flac", "{one}");
    let (head, b) = bytes(&url, "");
    assert!(head.starts_with("http/1.1 200") && head.contains(&format!("content-length: {}\r\n", flac.len())) && b == flac, "{head}");
    let (head, b) = bytes(&url, "Range: bytes=100-299\r\n");
    assert!(head.starts_with("http/1.1 206") && b == flac[100..300], "{head}");

    // One that does not gets AAC, as a whole file with parts of its own.
    let one = ask("Tide", "mp3", "mp3");
    let url = path(&one["url"]);
    assert!(url.ends_with("/play.m4a") && one["form"] == "file" && one["mime"] == "audio/mp4", "{one}");
    let (head, all) = bytes(&url, "");
    let to = h.dir.join("made.m4a");
    std::fs::write(&to, &all).unwrap();
    let i = probe(&tools, &to).unwrap();
    assert!(head.contains("accept-ranges: bytes") && i.streams[0].codec == "aac" && (5_900..6_200).contains(&i.ms), "{head}\n{i:?}");
    assert_eq!(bytes(&url, "Range: bytes=50-149\r\n").1, all[50..150]);

    // How a photo is made smaller is tested with the whole program (tests/library_music_test.py).
    let one = ask("Pier", "", "");
    let (head, b) = bytes(&path(&one["url"]), "");
    assert!(head.starts_with("http/1.1 200") && head.contains("image/jpeg") && one["sort"] == "photo", "{head}\n{one}");
    assert_eq!(b, std::fs::read(h.dir.join("films/p.jpg")).unwrap());

    // The device plays them itself: a path only, also when Home has no address in the house, and nothing for screens in the head.
    let own = |l: Vec<Value>, t: &str| {
        let b = json!({"own": true, "items": l, "profile": {"DirectPlayProfiles": [{"Type": "Audio", "Container": "mp3", "AudioCodec": "mp3"}]}}).to_string();
        let (code, all) = raw(h.port, &format!("POST /v1/tickets HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nAuthorization: Bearer {t}\r\nContent-Length: {}\r\n\r\n{b}", h.port, b.len()));
        (code, serde_json::from_str::<Value>(all.split_once("\r\n\r\n").unwrap().1).unwrap())
    };
    let url = |v: &Value, n: usize| v["items"][n]["url"].as_str().unwrap().to_string();
    let (song, photo) = (json!({"item": id("Tide")}), json!({"item": id("Pier")}));
    let (code, two) = own(vec![song.clone(), photo.clone()], &tv);
    assert!(code == 200 && url(&two, 0).starts_with("/s/") && url(&two, 0).ends_with("/play.m4a"), "{two}");
    assert!(two["until"].as_i64().unwrap() > crate::keep::now() + 11 * 3_600_000, "a song that waits asks for nothing: {two}");
    for at in [url(&two, 0), url(&two, 1), two["items"][0]["picture"].as_str().unwrap().into()] {
        let (head, b) = bytes(&at, "Origin: https://www.gstatic.com\r\ngetCaptionInfo.sec: 1\r\n");
        assert!(head.starts_with("http/1.1 200") && !b.is_empty() && head.contains("no-store") && head.contains("referrer-policy: no-referrer"), "{head}");
        assert!(!head.contains("access-control") && !head.contains("dlna") && !head.contains("captioninfo"), "{head}");
    }
    assert_eq!(bytes(&url(&two, 0), "Range: bytes=50-149\r\n").1, all[50..150]);
    assert_eq!(own(vec![song.clone(), json!({"item": id("gate.mkv")})], &tv), (400, json!({"why": "own"})), "a film among them");
    assert_eq!(own(vec![song.clone(), json!({"sid": "ab", "kind": 0, "id": "1"})], &tv).0, 400, "a channel among them");
    // A hundred of a device; the oldest go, and those of others stay.
    let leo = h.home.keep.all().let_in("ffffffffffffffff", "Phone", "phone", "").unwrap();
    let (_, his) = own(vec![song.clone()], &leo);
    let first = own(vec![photo.clone(); 50], &tv).1;
    assert_eq!((bytes(&url(&two, 1), "").0.starts_with("http/1.1 200"), own(vec![photo.clone(); 50], &tv).0), (true, 200));
    let good = |at: &str| bytes(at, "").0.starts_with("http/1.1 200");
    assert!(!good(&url(&two, 0)) && good(&url(&first, 49)) && good(&url(&his, 0)));
    // Whoever is let go loses them in the middle.
    h.home.keep.all().let_go("ffffffffffffffff").unwrap();
    assert!(!good(&url(&his, 0)) && good(&url(&first, 49)));
}
