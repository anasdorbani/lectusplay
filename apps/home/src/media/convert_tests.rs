//! What a browser cannot play, made while it plays: over the network, with the ffmpeg of this computer.

use super::tests::{At, ask, id, items, stock};
use super::*;
use lectusplay_library::convert::{find_tools, probe};
use serde_json::json;
use std::process::Command;

/// A TV that takes H.264 and AAC in pieces, and nothing in one file.
fn tv() -> Value {
    json!({
        "DirectPlayProfiles": [{"Type": "Video", "Container": "mp4", "VideoCodec": "h264", "AudioCodec": "aac"}],
        "TranscodingProfiles": [{"Type": "Video", "Container": "mp4", "Protocol": "hls", "VideoCodec": "h264", "AudioCodec": "aac"}],
        "SubtitleProfiles": [{"Format": "vtt", "Method": "External"}]
    })
}

#[test]
fn from_the_middle() {
    let Some(tools) = find_tools(std::path::Path::new("")) else {
        eprintln!("no ffmpeg here");
        return;
    };
    let h = At::with("convert", |d| {
        std::fs::create_dir_all(d.join("films")).unwrap();
        let film = d.join("films/gate.mkv");
        let made = Command::new(&tools.ffmpeg)
            .args(["-v", "error", "-y", "-f", "lavfi", "-i", "testsrc2=s=320x180:r=12:d=20", "-f", "lavfi", "-i", "sine=d=20", "-i"])
            .arg({
                std::fs::write(d.join("w.srt"), "1\n00:00:01,000 --> 00:00:03,000\nThe gate opens.\n").unwrap();
                d.join("w.srt")
            })
            .args(["-map", "0", "-map", "1", "-map", "2", "-c:v", "mpeg4", "-c:a", "ac3", "-c:s", "srt"])
            .arg(&film)
            .status()
            .unwrap();
        assert!(made.success());
        let mut l = items();
        let gate = l.iter_mut().find(|i| i.id == id("gate.mkv")).unwrap();
        gate.files[0].inside = probe(&tools, &film).unwrap();
        gate.files[0].beside.clear();
        stock(d, l, false).converts(&d.join("data/library"))
    });
    let tv_token = h.home.keep.join("", "", "00112233aabbccdd", "TV", "tv").unwrap();
    let other = h.home.keep.all().let_in("ffffffffffffffff", "PC", "pc", "").unwrap();
    let gate = id("gate.mkv");
    let info = |b: Value| {
        let (code, j) = h.send("POST", &format!("/Items/{gate}/PlaybackInfo"), b, &tv_token);
        assert_eq!(code, 200, "{j}");
        j
    };
    // Nobody said what the device plays: as it is.
    let j = info(json!({"MediaSourceId": gate}));
    assert_eq!((j["MediaSources"][0]["SupportsDirectPlay"].as_bool(), j["MediaSources"][0].get("TranscodingUrl")), (Some(true), None));

    // The most that the admin allows away from home: at home nothing changes, and a device may ask for less itself.
    let plays = json!({"DirectPlayProfiles": [{"Type": "Video", "Container": "mkv", "VideoCodec": "mpeg4", "AudioCodec": "ac3"}], "TranscodingProfiles": tv()["TranscodingProfiles"].clone()});
    let far = |host: &str| {
        let b = json!({"MediaSourceId": gate, "DeviceProfile": plays}).to_string();
        let (code, all) =
            super::tests::ask(h.port, &format!("POST /media/Items/{gate}/PlaybackInfo HTTP/1.1\r\nHost: {host}\r\nAuthorization: Bearer {tv_token}\r\nContent-Length: {}\r\n\r\n{b}", b.len()));
        assert_eq!(code, 200, "{all}");
        serde_json::from_str::<Value>(&all).unwrap()["MediaSources"][0]["SupportsDirectPlay"].as_bool().unwrap()
    };
    let Ok(v) = h.home.library.get().unwrap().convert() else { panic!("no converter") };
    let all = &v.all;
    let set = |n| all.set_settings(lectusplay_library::convert::Settings { most_away: n, ..all.settings() });
    let hosts = ["192.168.1.9:18333", "home.tail1234.ts.net", "100.90.1.2:18333"];
    assert_eq!(hosts.map(far), [true; 3]);
    set(50_000);
    assert_eq!(hosts.map(far), [true, false, false]);
    set(900_000_000);
    assert_eq!(hosts.map(far), [true; 3]);
    set(0);

    let j = info(json!({"MediaSourceId": gate, "DeviceProfile": tv(), "StartTimeTicks": 100_000_000, "SubtitleStreamIndex": 2}));
    let s = &j["MediaSources"][0];
    assert_eq!((s["SupportsDirectPlay"].as_bool(), s["SupportsTranscoding"].as_bool(), s["TranscodingSubProtocol"].as_str()), (Some(false), Some(true), Some("hls")));
    let url = s["TranscodingUrl"].as_str().unwrap();
    assert!(url.contains("VideoCodecNotSupported"), "{url}");
    let get = |q: &str, token: &str| {
        let head = if token.is_empty() { String::new() } else { format!("Authorization: Bearer {token}\r\n") };
        ask(h.port, &format!("GET /media{q} HTTP/1.1\r\n{head}\r\n"))
    };
    let base = url.split("master.m3u8").next().unwrap().to_string();
    // The key is in the address, as players send no head.
    let (code, master) = get(url, "");
    assert_eq!(code, 200, "{master}");
    let main = master.lines().find(|l| l.starts_with("main.m3u8")).unwrap();
    let (code, list) = get(&format!("{base}{main}"), "");
    assert_eq!(code, 200, "{list}");
    let l: Vec<&str> = list.lines().filter(|l| !l.starts_with('#') && !l.is_empty()).collect();
    assert!(l.len() >= 6 && list.contains("init.mp4") && list.ends_with("#EXT-X-ENDLIST\n"), "{list}");
    // Without the head of the answer.
    let bytes = |q: String| {
        let b = crate::web::tests::ask_bytes(h.port, &q);
        let at = b.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
        b[at + 4..].to_vec()
    };
    let first = bytes(format!("GET /media{base}init.mp4?ApiKey={tv_token} HTTP/1.1\r\n\r\n"));
    let piece = bytes(format!("GET /media{base}{} HTTP/1.1\r\n\r\n", l[4]));
    assert!(first.windows(4).any(|w| w == b"moov") && piece.windows(4).any(|w| w == b"moof"));
    // The first piece and the fifth together are a film.
    let at = h.dir.join("piece.mp4");
    std::fs::write(&at, [first, piece].concat()).unwrap();
    let i = probe(&tools, &at).unwrap();
    assert_eq!(i.streams.iter().map(|s| s.codec.as_str()).collect::<Vec<_>>(), ["h264", "aac"]);

    // Its subtitles as a file of their own.
    let words = s["MediaStreams"].as_array().unwrap().iter().find(|m| m["Index"] == 2).unwrap();
    assert_eq!(words["DeliveryMethod"], "External");
    let (code, vtt) = get(words["DeliveryUrl"].as_str().unwrap(), "");
    assert!(code == 200 && vtt.starts_with("WEBVTT") && vtt.contains("The gate opens."), "{code} {vtt}");
    assert_eq!(get(&format!("/Videos/{gate}/{gate}/Subtitles/0/0/Stream.vtt"), &tv_token).0, 404, "that is the picture");

    // Nobody else gets at it, and nothing outside it.
    for q in ["0.m4s", "../x.m4s", "99999.m4s", "5/main.m3u8", "0.exe", "x.m4s", ""] {
        assert!(get(&format!("{base}{q}"), &tv_token).0 != 200 || q == "0.m4s", "{q}");
    }
    assert_eq!(get(&format!("{base}main.m3u8"), "").0, 401);
    assert_eq!(get(&format!("{base}main.m3u8"), &other).0, 404);
    // The end.
    let key = base.trim_end_matches('/').rsplit('/').next().unwrap();
    assert_eq!(h.send("DELETE", &format!("/Videos/ActiveEncodings?deviceId=x&playSessionId={key}"), Value::Null, &tv_token).0, 204);
    assert_eq!((get(&format!("{base}main.m3u8"), &tv_token).0, h.home.library.get().unwrap().convert().map_or(9, |c| c.all.all().len())), (404, 0));
}

/// A film in two files plays as one: one list, whose pieces go from one file to the next.
#[test]
fn two_files_are_one_film() {
    let Some(tools) = find_tools(std::path::Path::new("")) else {
        eprintln!("no ffmpeg here");
        return;
    };
    let h = At::with("parts", |d| {
        std::fs::create_dir_all(d.join("films")).unwrap();
        let make = |way: &str, seconds: &str, words: &str| {
            let at = d.join("films").join(way);
            std::fs::write(at.with_extension("srt"), format!("1\n00:00:01,000 --> 00:00:03,000\n{words}\n")).unwrap();
            let made = Command::new(&tools.ffmpeg)
                .args(["-v", "error", "-y", "-f", "lavfi", "-i", &format!("testsrc2=s=320x180:r=12:d={seconds}"), "-f", "lavfi", "-i", &format!("sine=d={seconds}")])
                .args(["-c:v", "mpeg4", "-c:a", "ac3"])
                .arg(&at)
                .status()
                .unwrap();
            assert!(made.success());
            (std::fs::metadata(&at).unwrap().len(), probe(&tools, &at).unwrap())
        };
        let beside = |way: &str| vec![lectusplay_library::Beside { way: way.into(), codec: "subrip".into(), ..Default::default() }];
        let (a, b) = (make("cd1.mkv", "20", "One."), make("cd2.mkv", "12", "Two."));
        let mut l = items();
        let f = &mut l.iter_mut().find(|i| i.id == id("gate.mkv")).unwrap().files[0];
        (f.way, f.size, f.inside, f.beside) = ("cd1.mkv".into(), a.0, a.1, beside("cd1.srt"));
        f.parts = vec!["cd2.mkv".into()];
        f.rest = vec![lectusplay_library::Rest { id: id("cd2.mkv"), way: "cd2.mkv".into(), size: b.0, inside: b.1, beside: beside("cd2.srt"), ..Default::default() }];
        stock(d, l, true).converts(&d.join("data/library"))
    });
    let t = h.home.keep.join("", "", "00112233aabbccdd", "TV", "tv").unwrap();
    let (gate, second) = (id("gate.mkv"), id("cd2.mkv"));
    let info = |b: Value| h.send("POST", &format!("/Items/{gate}/PlaybackInfo"), b, &t).1["MediaSources"][0].clone();
    let seconds = |v: &Value| v.as_i64().unwrap() / 10_000_000;
    // Even a device that takes the file itself gets pieces, or the film would end in the middle.
    let mut plays = tv();
    plays["DirectPlayProfiles"] = json!([{"Type": "Video", "Container": "mkv", "VideoCodec": "mpeg4", "AudioCodec": "ac3"}]);
    let s = info(json!({"MediaSourceId": gate, "DeviceProfile": plays, "StartTimeTicks": 250_000_000, "SubtitleStreamIndex": 2}));
    assert_eq!((seconds(&s["RunTimeTicks"]), s["SupportsDirectPlay"].as_bool(), s["SupportsTranscoding"].as_bool()), (32, Some(false), Some(true)), "{s}");
    let parts = s["LectusParts"].as_array().unwrap();
    assert_eq!(parts.iter().map(|p| (p["Name"].as_str().unwrap(), seconds(&p["RunTimeTicks"]))).collect::<Vec<_>>(), [("cd1", 20), ("cd2", 12)]);
    assert_eq!(parts[1]["Id"], *second);
    assert_ne!(parts[0]["Id"], *gate);

    let base = s["TranscodingUrl"].as_str().unwrap().split("master.m3u8").next().unwrap().to_string();
    let bytes = |name: &str| {
        let b = crate::web::tests::ask_bytes(h.port, &format!("GET /media{base}{name} HTTP/1.1\r\nHost: 127.0.0.1\r\nAuthorization: Bearer {t}\r\n\r\n"));
        let at = b.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
        assert!(b.starts_with(b"HTTP/1.1 200"), "{name}: {}", String::from_utf8_lossy(&b[..at]));
        b[at + 4..].to_vec()
    };
    let text = |name: &str| String::from_utf8(bytes(name)).unwrap();
    let main = text("master.m3u8").lines().find(|l| l.starts_with("main.m3u8")).unwrap().to_string();
    let list = text(&main);
    let long: f64 = list.lines().filter_map(|l| l.strip_prefix("#EXTINF:")?.trim_end_matches(',').parse::<f64>().ok()).sum();
    assert!((31.5..32.5).contains(&long), "{long}\n{list}");
    assert_eq!((list.matches("#EXT-X-DISCONTINUITY\n").count(), list.matches("#EXT-X-MAP").count(), list.matches("#EXT-X-ENDLIST").count()), (1, 2, 1), "{list}");
    // A piece of each file, with the begin that belongs to it.
    let l: Vec<&str> = list.lines().filter(|l| !l.starts_with('#') && !l.is_empty()).collect();
    let maps: Vec<&str> = list.lines().filter_map(|l| l.strip_prefix("#EXT-X-MAP:URI=\"")?.strip_suffix('"')).collect();
    assert!(l.last().unwrap().starts_with("p1/") && maps[1].starts_with("p1/") && !l[0].contains('/'), "{list}");
    for (map, piece) in [(maps[0], l[0]), (maps[1], l[l.len() - 1])] {
        let at = h.dir.join("piece.mp4");
        std::fs::write(&at, [bytes(map), bytes(piece)].concat()).unwrap();
        assert_eq!(probe(&tools, &at).unwrap().streams.iter().map(|s| s.codec.as_str()).collect::<Vec<_>>(), ["h264", "aac"]);
    }
    // Its subtitles are those of both.
    let words = s["MediaStreams"].as_array().unwrap().iter().find(|m| m["Type"] == "Subtitle").unwrap();
    let vtt = h.raw(words["DeliveryUrl"].as_str().unwrap(), &t).1;
    let two = vtt.split("Two.").next().unwrap().lines().rev().find(|l| l.contains("-->")).unwrap();
    assert!(vtt.contains("One.") && two.starts_with("00:00:21."), "{vtt}");

    // For apps that go from file to file.
    let more = h.get(&format!("/Videos/{gate}/AdditionalParts"), &t);
    let p = &more["Items"][0];
    assert_eq!((more["TotalRecordCount"].as_i64(), p["Id"].as_str(), seconds(&p["RunTimeTicks"])), (Some(1), Some(&*second), 12), "{more}");
    // Where somebody is in the second file counts for the whole film.
    h.put("person|0", r#"{"name":"Mia","admin":true}"#);
    let app = h.home.keep.all().let_app_in("eeeeeeeeeeeeeeee", "Kodi", "tv", "0", "Kodi 21").unwrap();
    let (code, _) = h.send("POST", "/Sessions/Playing/Stopped", json!({"ItemId": second, "MediaSourceId": second, "PositionTicks": 50_000_000}), &app);
    let at = h.get(&format!("/Items/{gate}?userId=0"), &t)["UserData"]["PlaybackPositionTicks"].clone();
    assert_eq!((code, seconds(&at)), (204, 25));
    // Records know whole seconds, and the first file is a little longer than 20.
    let at = h.get(&format!("/Videos/{gate}/AdditionalParts?userId=0"), &t)["Items"][0]["UserData"]["PlaybackPositionTicks"].as_i64().unwrap();
    assert!((40_000_000..=50_000_000).contains(&at), "{at}");
}
