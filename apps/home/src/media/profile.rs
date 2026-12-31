//! What a device plays: from the `DeviceProfile` that apps for Jellyfin send to what the converter knows.

use super::ask::{field, word};
use lectusplay_library::convert::{Can, File, Hls, Kind, Range, Sound, Video, Words};
use serde_json::Value;

/// More lines than this no device has.
const MOST: usize = 200;

fn list<'a>(v: &'a Value, k: &str) -> impl Iterator<Item = &'a Value> {
    field(v, k).as_array().map_or(&[][..], |l| l.as_slice()).iter().take(MOST)
}
/// "h264,hevc" with the names of ffmpeg.
fn names_in(v: &Value, k: &str, name: fn(&str) -> &str) -> Vec<String> {
    names(word(v, k), ',', name)
}
pub fn names(l: &str, by: char, name: fn(&str) -> &str) -> Vec<String> {
    l.split(by).map(|x| x.trim().to_lowercase()).filter(|x| !x.is_empty()).take(MOST).map(|x| name(&x).to_string()).collect()
}
pub fn container(c: &str) -> &str {
    match c {
        "mkv" => "matroska",
        "m4v" | "mov" | "m4a" | "m4b" | "3gp" => "mp4",
        "ts" | "m2ts" | "mts" => "mpegts",
        "wmv" | "wma" => "asf",
        "mpg" | "vob" => "mpeg",
        "oga" | "ogv" | "opus" => "ogg",
        "webma" => "webm",
        c => c,
    }
}
pub fn codec(c: &str) -> &str {
    match c {
        "h265" => "hevc",
        "avc" => "h264",
        "dca" => "dts",
        c => c,
    }
}
fn words(c: &str) -> &str {
    match c {
        "srt" => "subrip",
        "vtt" => "webvtt",
        "ssa" => "ass",
        "pgs" | "pgssub" | "sup" => "hdmv_pgs_subtitle",
        "dvdsub" | "vobsub" | "sub" | "idx" => "dvd_subtitle",
        "dvbsub" => "dvb_subtitle",
        "tx3g" => "mov_text",
        c => c,
    }
}

/// Codecs that a line without a name counts for.
const PICTURES: [&str; 8] = ["h264", "hevc", "av1", "vp9", "vp8", "mpeg2video", "vc1", "mpeg4"];
const SOUNDS: [&str; 10] = ["aac", "ac3", "eac3", "dts", "truehd", "mp3", "opus", "flac", "vorbis", "alac"];
/// As Jellyfin calls them, with ours and the profile of Dolby Vision.
const RANGES: [(&str, Range, u8); 7] = [
    ("SDR", Range::Sdr, 0),
    ("HDR10", Range::Hdr10, 0),
    ("HDR10Plus", Range::Plus, 0),
    ("HLG", Range::Hlg, 0),
    ("DOVI", Range::Dolby, 5),
    ("DOVIWithEL", Range::Dolby, 7),
    ("DOVIWithHDR10", Range::Dolby, 8),
];

/// Whether a player of music wants a whole file and no pieces.
pub fn no_pieces(p: &Value) -> bool {
    let mut l = list(p, "TranscodingProfiles").filter(|t| word(t, "Type").eq_ignore_ascii_case("Audio")).peekable();
    l.peek().is_some() && !l.any(|t| word(t, "Protocol").eq_ignore_ascii_case("hls"))
}

/// `song`: something without a picture, for which other lines count.
pub fn can(p: &Value, song: bool) -> Can {
    // Without a profile nobody knows what it plays: everything as it is, as before.
    if !p.is_object() {
        return Can::all();
    }
    let of = |v: &Value, kind: &str| word(v, "Type").eq_ignore_ascii_case(kind);
    let mut can = Can { most: number(field(p, "MaxStreamingBitrate")), picks: true, ..Can::default() };
    for d in list(p, "DirectPlayProfiles").filter(|d| of(d, if song { "Audio" } else { "Video" })) {
        can.files.push(File { container: names_in(d, "Container", container), video: names_in(d, "VideoCodec", codec), sound: names_in(d, "AudioCodec", codec) });
    }
    for t in list(p, "TranscodingProfiles").filter(|t| of(t, if song { "Audio" } else { "Video" })) {
        let kind = if word(t, "Container").eq_ignore_ascii_case("ts") { Kind::Ts } else { Kind::Fmp4 };
        can.hls.push(Hls { kind, video: names_in(t, "VideoCodec", codec), sound: names_in(t, "AudioCodec", codec) });
    }
    // A line that only counts for some files (`ApplyConditions`) is no limit for the others.
    for c in list(p, "CodecProfiles").filter(|c| list(c, "ApplyConditions").next().is_none()) {
        let mut named = names_in(c, "Codec", codec);
        let video = of(c, "Video");
        if video && song || !video && !of(c, if song { "Audio" } else { "VideoAudio" }) {
            continue;
        }
        if named.is_empty() {
            named = if video { &PICTURES[..] } else { &SOUNDS[..] }.iter().map(|s| s.to_string()).collect();
        }
        // Several lines for one codec all count.
        for name in named {
            if video {
                let n = can.video.iter().position(|v| v.codec == name).unwrap_or_else(|| {
                    can.video.push(Video { codec: name, interlaced: true, ..Video::default() });
                    can.video.len() - 1
                });
                list(c, "Conditions").for_each(|x| picture(&mut can.video[n], x));
            } else {
                let n = can.sound.iter().position(|s| s.codec == name).unwrap_or_else(|| {
                    can.sound.push(Sound { codec: name, ..Sound::default() });
                    can.sound.len() - 1
                });
                for x in list(c, "Conditions") {
                    can.picks &= !(word(x, "Property").eq_ignore_ascii_case("IsSecondaryAudio") && says(x, "false") && !says(x, "true"));
                    heard(&mut can.sound[n], x);
                }
            }
        }
    }
    for s in list(p, "SubtitleProfiles") {
        let how = word(s, "Method").to_lowercase();
        match how.as_str() {
            "embed" | "external" => can.words.extend(names_in(s, "Format", words).into_iter().map(|codec| Words { codec, inside: how == "embed", beside: how == "external" })),
            "hls" => can.words_in_hls = true,
            _ => {}
        }
    }
    can
}

/// Whether a condition lets this word through.
fn says(x: &Value, v: &str) -> bool {
    let one = word(x, "Value").split('|').any(|w| w.trim().eq_ignore_ascii_case(v));
    match word(x, "Condition").to_lowercase().as_str() {
        "equals" | "equalsany" => one,
        "notequals" => !one,
        _ => true,
    }
}
/// The most that a condition lets through, 0 for no limit.
fn most(x: &Value) -> u64 {
    match word(x, "Condition").to_lowercase().as_str() {
        "lessthanequal" => number(field(x, "Value")),
        "equals" | "equalsany" => word(x, "Value").split('|').filter_map(|v| v.trim().parse().ok()).max().unwrap_or(0),
        _ => 0,
    }
}
/// Apps write numbers as numbers and as words.
fn number(v: &Value) -> u64 {
    let n = v.as_f64().or_else(|| v.as_str()?.trim().parse().ok()).unwrap_or(0.);
    if n.is_finite() && n > 0. { n as u64 } else { 0 }
}
/// The smaller of two limits, where 0 is none.
fn less<T: Copy + Ord + Default + TryFrom<u64>>(had: &mut T, new: u64) {
    if let Ok(n) = T::try_from(new)
        && n != T::default()
        && (*had == T::default() || n < *had)
    {
        *had = n;
    }
}

fn picture(v: &mut Video, x: &Value) {
    match word(x, "Property").to_lowercase().as_str() {
        "videoprofile" if word(x, "Condition").to_lowercase().starts_with("equals") => v.profiles = word(x, "Value").split('|').take(MOST).map(|p| p.trim().to_string()).collect(),
        "videolevel" => less(&mut v.level, most(x)),
        "videobitdepth" => less(&mut v.bits, most(x)),
        "width" => less(&mut v.wide, most(x)),
        "height" => less(&mut v.high, most(x)),
        "videobitrate" => less(&mut v.most, most(x)),
        "videoframerate" => {
            let n = most(x) as f32;
            if n > 0. && (v.fps == 0. || n < v.fps) {
                v.fps = n;
            }
        }
        "isinterlaced" => v.interlaced &= says(x, "true"),
        "videocodectag" if word(x, "Condition").to_lowercase().starts_with("equals") => v.tags = word(x, "Value").split('|').take(MOST).map(|p| p.trim().to_lowercase()).collect(),
        "videorangetype" => {
            let had = |r: Range, d: u8| v.ranges.is_empty() || v.ranges.contains(&r) && (r != Range::Dolby || v.dolby.contains(&d));
            let l: Vec<_> = RANGES.iter().filter(|r| says(x, r.0) && had(r.1, r.2)).collect();
            v.dolby = l.iter().filter(|r| r.1 == Range::Dolby).map(|r| r.2).collect();
            v.ranges = l.iter().map(|r| r.1).collect();
            v.ranges.dedup();
            // An empty list would mean any.
            if v.ranges.is_empty() {
                v.ranges.push(Range::Sdr);
            }
        }
        _ => {}
    }
}
fn heard(s: &mut Sound, x: &Value) {
    match word(x, "Property").to_lowercase().as_str() {
        "audiochannels" => less(&mut s.channels, most(x)),
        "audiosamplerate" => less(&mut s.rate, most(x)),
        "audiobitrate" => less(&mut s.most, most(x)),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lectusplay_library::convert::{How, Inside, Settings, Stream, Want, What, decide};
    use serde_json::json;

    fn tv() -> Value {
        let c = |c: &str, p: &str, v: &str| json!({"Condition": c, "Property": p, "Value": v, "IsRequired": false});
        json!({
            "MaxStreamingBitrate": 40_000_000,
            "DirectPlayProfiles": [{"Type": "Video", "Container": "mkv,mp4", "VideoCodec": "h264,h265", "AudioCodec": "aac,ac3"}, {"Type": "Photo", "Container": "jpg"}],
            "TranscodingProfiles": [{"Type": "Video", "Container": "ts", "Protocol": "hls", "VideoCodec": "h264", "AudioCodec": "aac"}],
            "CodecProfiles": [
                {"Type": "Video", "Codec": "hevc", "Conditions": [c("LessThanEqual", "VideoLevel", "153"), c("EqualsAny", "VideoRangeType", "SDR|HDR10|DOVIWithHDR10"), c("NotEquals", "IsInterlaced", "true")]},
                {"Type": "Video", "Codec": "h265", "Conditions": [c("LessThanEqual", "VideoLevel", "120"), c("NotEquals", "VideoRangeType", "HDR10"), c("LessThanEqual", "Width", "x")]},
                {"Type": "Video", "Codec": "h264", "ApplyConditions": [c("Equals", "Width", "1")], "Conditions": [c("LessThanEqual", "Height", "1")]},
                {"Type": "VideoAudio", "Conditions": [c("LessThanEqual", "AudioChannels", "2"), c("Equals", "IsSecondaryAudio", "false")]},
            ],
            "SubtitleProfiles": [{"Format": "srt", "Method": "External"}, {"Format": "pgssub", "Method": "Embed"}, {"Format": "ass", "Method": "Encode"}, {"Format": "vtt", "Method": "Hls"}]
        })
    }

    #[test]
    fn of_a_tv() {
        let c = can(&tv(), false);
        assert_eq!((c.most, c.picks, c.words_in_hls, c.files.len()), (40_000_000, false, true, 1));
        assert_eq!((c.files[0].container.join(","), c.files[0].video.join(",")), ("matroska,mp4".into(), "h264,hevc".into()));
        assert_eq!((c.hls[0].kind, c.video.len()), (Kind::Ts, 1), "what counts only for some files is no limit");
        let v = &c.video[0];
        assert_eq!((v.level, v.wide, v.interlaced, &v.ranges[..], &v.dolby[..]), (120, 0, false, &[Range::Sdr, Range::Dolby][..], &[8][..]));
        assert_eq!((c.sound.len(), c.sound[0].channels), (SOUNDS.len(), 2));
        assert_eq!(c.words, [Words { codec: "subrip".into(), inside: false, beside: true }, Words { codec: "hdmv_pgs_subtitle".into(), inside: true, beside: false }]);
    }

    #[test]
    fn what_becomes_of_it() {
        let film = |video: &str, sound: &str, channels: u8| Inside {
            container: "matroska".into(),
            ms: 60_000,
            bitrate: 5_000_000,
            streams: vec![
                Stream { what: What::Video, codec: video.into(), wide: 1920, high: 1080, bits: 8, fps: 24., shape: 1., ..Stream::default() },
                Stream { index: 1, what: What::Audio, codec: sound.into(), channels, default: true, ..Stream::default() },
            ],
            ..Inside::default()
        };
        let how = |i: &Inside, p: &Value| decide(i, &can(p, false), &Want::default(), &Settings::default()).how;
        assert_eq!(how(&film("h264", "aac", 2), &tv()), How::AsItIs);
        assert_eq!(how(&film("h264", "ac3", 6), &tv()), How::Packed);
        assert_eq!(how(&film("av1", "aac", 2), &tv()), How::Converted);
        assert_eq!(how(&film("av1", "dts", 8), &Value::Null), How::AsItIs, "nobody said what it plays");
        // A line for songs names no codec of a picture, and lets no film through.
        let mp4 = |video: &str| Inside { container: "mp4".into(), ..film(video, "aac", 2) };
        let songs = json!({"Type": "Audio", "Container": "mp4", "AudioCodec": "aac"});
        let pieces = json!([{"Type": "Video", "Container": "mp4", "Protocol": "hls", "VideoCodec": "h264", "AudioCodec": "aac"}]);
        let only = json!({"DirectPlayProfiles": [songs], "TranscodingProfiles": pieces});
        let both = json!({"DirectPlayProfiles": [songs, {"Type": "Video", "Container": "mp4", "VideoCodec": "h264", "AudioCodec": "aac"}], "TranscodingProfiles": pieces});
        assert_eq!((how(&mp4("hevc"), &only), how(&mp4("hevc"), &both), how(&mp4("av1"), &both), how(&mp4("h264"), &both)), (How::Converted, How::Converted, How::Converted, How::AsItIs));
        assert_eq!((can(&both, true).files.len(), can(&both, false).files.len()), (1, 1));
        // Whatever else is sent, nothing breaks.
        for p in [
            json!({}),
            json!({"CodecProfiles": 3, "DirectPlayProfiles": [1, null, {"Type": 5}]}),
            json!({"MaxStreamingBitrate": "-5", "CodecProfiles": [{"Type": "Video", "Conditions": [{"Condition": "LessThanEqual", "Property": "VideoLevel", "Value": "1e99"}]}]}),
        ] {
            how(&film("h264", "aac", 2), &p);
        }
    }
}
