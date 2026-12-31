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
