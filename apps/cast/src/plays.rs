//! What a screen can play, in the words of the `DeviceProfile` that Home takes in `PlaybackInfo` (docs/library.md). Rather too little than too much: what is not said here Home makes fitting, but a film that a screen refuses shows nothing.

use serde_json::{Value, json};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plays {
    /// A `DeviceProfile`.
    pub profile: Value,
    /// The kinds of files a DLNA screen names itself, such as "video/x-mkv". Home answers with the one of them that means the same, because some screens refuse every other word for it. Empty for the others.
    pub mimes: Vec<String>,
    /// Subtitles it draws itself: "vtt", "srt", or "" when Home has to draw them into the picture.
    pub words: &'static str,
    /// It knows no lists of pieces: what Home converts comes as one long answer, [`crate::Form::Stream`].
    pub stream: bool,
}

fn rule(how: &str, what: &str, value: &str) -> Value {
    json!({"Condition": how, "Property": what, "Value": value, "IsRequired": false})
}
/// Level, points across and down, pictures a second, bits.
fn limit(codec: &str, level: u32, wide: u32, high: u32, fps: u32, bits: u32, ranges: &str) -> Value {
    let most = |k: &str, v: u32| rule("LessThanEqual", k, &v.to_string());
    let mut l = vec![
        most("Width", wide),
        most("Height", high),
        most("VideoFramerate", fps),
        most("VideoBitDepth", bits),
        rule("EqualsAny", "VideoRangeType", ranges),
        rule("NotEquals", "IsInterlaced", "true"),
    ];
    if level > 0 {
        l.push(most("VideoLevel", level));
    }
    json!({"Type": "Video", "Codec": codec, "Conditions": l})
}
/// Two channels, and only the first sound of a file.
fn heard() -> Value {
    json!({"Type": "VideoAudio", "Conditions": [rule("LessThanEqual", "AudioChannels", "2"), rule("Equals", "IsSecondaryAudio", "false")]})
}
fn film(container: &str, video: &str, sound: &str) -> Value {
    json!({"Type": "Video", "Container": container, "VideoCodec": video, "AudioCodec": sound})
}
fn made(container: &str, protocol: &str, video: &str) -> Value {
    json!({"Type": "Video", "Container": container, "Protocol": protocol, "VideoCodec": video, "AudioCodec": "aac"})
}
/// Home counts these lines for films, too, where a line without a picture codec lets every one through; so they name one that no film has.
fn songs(l: &[(&str, &str)]) -> Vec<Value> {
    l.iter().map(|(c, s)| json!({"Type": "Audio", "Container": c, "VideoCodec": "none", "AudioCodec": s})).collect()
}

/// By its model, after Google's table (developers.google.com/cast/docs/media). One that is not known is taken for the weakest.
pub fn chromecast(model: &str, sound_only: bool) -> Plays {
    let m = model.to_lowercase();
    let is = |l: &[&str]| l.iter().any(|x| m.contains(x));
    let mut plays = songs(&[("mp3", "mp3"), ("flac", "flac"), ("ogg", "opus,vorbis"), ("wav", "pcm_s16le"), ("mp4", "aac")]);
    let mut made_of = vec![json!({"Type": "Audio", "Container": "mp4", "Protocol": "http", "AudioCodec": "aac"})];
    let mut rules = vec![heard()];
    if !sound_only {
        // Google writes nothing of HDR for the newer ones in that table; both are sold with HDR10.
        let hdr = "SDR|HDR10|HLG";
        let (mut mp4, mut webm) = ("h264", "vp8");
        if is(&["google tv", "ultra", "chromecast hd", "streamer"]) {
            let big = !is(&["chromecast hd"]);
            let (w, h) = if big { (3840, 2160) } else { (1920, 1080) };
            (mp4, webm) = if is(&["streamer"]) { ("h264,hevc,av1", "vp8,vp9,av1") } else { ("h264,hevc", "vp8,vp9") };
            rules.extend([limit(
                "h264",
                if is(&["streamer"]) {
                    52
                } else if is(&["ultra", "chromecast hd"]) {
                    42
                } else {
                    51
                },
                if is(&["ultra", "chromecast hd"]) { 1920 } else { w },
                if is(&["ultra", "chromecast hd"]) { 1080 } else { h },
                if is(&["google tv"]) && big && !is(&["streamer"]) { 30 } else { 60 },
                8,
                "SDR",
            )]);
            rules.extend([limit("hevc", 153, w, h, 60, 10, hdr), limit("vp9", 0, w, h, 60, 10, hdr), limit("av1", 0, w, h, 60, 10, hdr), limit("vp8", 0, 1920, 1080, 30, 8, "SDR")]);
            // It takes HEVC only in parts of an mp4.
            made_of.push(made("mp4", "hls", "hevc,h264"));
        } else {
            let hub = is(&["hub"]);
            if hub {
                webm = "vp8,vp9";
            }
            rules.extend([
                limit("h264", 41, if hub { 1280 } else { 1920 }, if hub { 720 } else { 1080 }, 30, 8, "SDR"),
                limit("vp9", 0, 1280, 720, 30, 8, "SDR"),
                limit("vp8", 0, 1280, 720, 30, 8, "SDR"),
            ]);
            made_of.push(made("ts", "hls", "h264"));
        }
        plays.extend([film("mp4,m4v,mov", mp4, "aac,mp3,flac,opus"), film("webm", webm, "opus,vorbis")]);
    }
    let words = if sound_only { json!([]) } else { json!([{"Format": "vtt", "Method": "External"}]) };
    Plays {
        profile: json!({"Name": model, "DirectPlayProfiles": plays, "TranscodingProfiles": made_of, "CodecProfiles": rules, "SubtitleProfiles": words}),
        mimes: vec![],
        words: if sound_only { "" } else { "vtt" },
        stream: false,
    }
}

/// From what a DLNA screen says itself (`GetProtocolInfo`): "http-get:*:video/mp4:DLNA.ORG_PN=...". It names files, but hardly ever what may be in them.
pub fn dlna(sink: &str, maker: &str) -> Plays {
    let low = sink.to_lowercase();
    let mut mimes: Vec<String> = low.split(',').filter_map(|p| p.trim().split(':').nth(2)).filter(|m| m.contains('/')).take(300).map(String::from).collect();
    mimes.sort();
    mimes.dedup();
    let has =
        |l: &[&str]| l.iter().any(|m| mimes.iter().any(|x| x == m)) || mimes.iter().any(|x| x == "*" || x == "video/*" && l[0].starts_with("video") || x == "audio/*" && l[0].starts_with("audio"));
    let hevc = ["hevc", "h265", "x265"].iter().any(|w| low.contains(w));
    let video = if hevc { "h264,hevc" } else { "h264" };
    let mut plays = vec![];
    for (of, container, sound) in [
        (&["video/mp4", "video/x-m4v", "video/mpeg4"][..], "mp4,m4v", "aac,ac3,mp3"),
        (&["video/x-matroska", "video/x-mkv", "video/mkv"], "mkv", "aac,ac3,mp3"),
        (&["video/mp2t", "video/vnd.dlna.mpeg-tts", "video/mpeg"], "ts", "aac,ac3,mp3"),
    ] {
        if has(of) {
            plays.push(film(container, video, sound));
        }
    }
    let films = !plays.is_empty();
    for (of, container, codec) in [
        (&["audio/mpeg", "audio/mp3", "audio/x-mp3"][..], "mp3", "mp3"),
        (&["audio/flac", "audio/x-flac"], "flac", "flac"),
        (&["audio/mp4", "audio/m4a", "audio/x-m4a"], "mp4", "aac"),
        (&["audio/wav", "audio/x-wav", "audio/wave"], "wav", "pcm_s16le"),
        (&["audio/ogg", "audio/x-ogg", "application/ogg"], "ogg", "vorbis"),
    ] {
        if has(of) {
            plays.extend(songs(&[(container, codec)]));
        }
    }
    let pieces = has(&["application/x-mpegurl", "application/vnd.apple.mpegurl", "audio/x-mpegurl"]) && films;
    let mut made_of = vec![made("ts", if pieces { "hls" } else { "http" }, "h264")];
    // Of what can be made whole, every speaker knows mp3 or AAC.
    made_of.push(json!({"Type": "Audio", "Container": "mp4", "Protocol": "http", "AudioCodec": "aac"}));
    let big = hevc;
    let rules = vec![
        limit("h264", if big { 51 } else { 41 }, if big { 3840 } else { 1920 }, if big { 2160 } else { 1080 }, if big { 60 } else { 30 }, 8, "SDR"),
        limit("hevc", 153, 3840, 2160, 60, 10, "SDR|HDR10|HLG"),
        json!({"Type": "VideoAudio", "Conditions": [rule("LessThanEqual", "AudioChannels", "6"), rule("Equals", "IsSecondaryAudio", "false")]}),
    ];
    // Samsung wrote down how it takes them; of others nobody can know whether they show.
    let words = if maker.to_lowercase().contains("samsung") && films { "srt" } else { "" };
    let beside = if words.is_empty() { json!([]) } else { json!([{"Format": "srt", "Method": "External"}]) };
    Plays { profile: json!({"Name": maker, "DirectPlayProfiles": plays, "TranscodingProfiles": made_of, "CodecProfiles": rules, "SubtitleProfiles": beside}), mimes, words, stream: !pieces }
}

/// The first AirPlay: what an Apple TV of that time played.
pub fn airplay() -> Plays {
    Plays {
        profile: json!({
            "Name": "AirPlay",
            "DirectPlayProfiles": [film("mp4,m4v,mov", "h264", "aac")],
            "TranscodingProfiles": [made("ts", "hls", "h264")],
            "CodecProfiles": [heard(), limit("h264", 41, 1920, 1080, 30, 8, "SDR")],
            "SubtitleProfiles": [{"Format": "vtt", "Method": "Hls"}],
        }),
        ..Plays::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_dlna_screen_says() {
        let p = dlna("http-get:*:video/mp4:DLNA.ORG_PN=AVC_MP4_MP_SD,http-get:*:video/x-mkv:*,http-get:*:audio/mpeg:*,rtsp-rtp-udp:*:x", "Samsung Electronics");
        let l = p.profile["DirectPlayProfiles"].as_array().unwrap();
        assert_eq!(l.iter().map(|x| x["Container"].as_str().unwrap()).collect::<Vec<_>>(), ["mp4,m4v", "mkv", "mp3"]);
        assert_eq!((p.words, p.stream, p.mimes.len(), l[0]["VideoCodec"].as_str()), ("srt", true, 3, Some("h264")));
        let p = dlna("http-get:*:video/mp4:DLNA.ORG_PN=HEVC_MP4,http-get:*:application/x-mpegURL:*", "X");
        assert_eq!((p.words, p.stream, p.profile["DirectPlayProfiles"][0]["VideoCodec"].as_str()), ("", false, Some("h264,hevc")));
        let p = dlna("http-get:*:audio/flac:*", "X");
        assert_eq!(p.profile["DirectPlayProfiles"].as_array().unwrap().len(), 1);
        assert_eq!(dlna(",,::,é:é:/:", "").mimes, ["/"]);
    }

    #[test]
    fn chromecasts() {
        let v = |m: &str| chromecast(m, false).profile["DirectPlayProfiles"][5]["VideoCodec"].as_str().unwrap().to_string();
        assert_eq!([v("Chromecast"), v("Chromecast Ultra"), v("Google TV Streamer"), v("Whatever")], ["h264", "h264,hevc", "h264,hevc,av1", "h264"]);
        assert_eq!(chromecast("Google Home Mini", true).profile["DirectPlayProfiles"].as_array().unwrap().len(), 5);
    }
}
