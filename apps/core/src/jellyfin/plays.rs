//! What this device can play, told to a server so that it converts only what it must.

use super::{MediaServer, quote};

/// An honest description. Empty lists: nobody knows, and then what every phone can is said.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plays {
    /// As ffmpeg calls them: "h264", "hevc", "av1", "vp9", "vp8", "mpeg2video", "mpeg4", "vc1".
    pub video: Vec<String>,
    pub audio: Vec<String>,
    /// "mp4", "webm", "mkv", "ts" ...
    pub boxes: Vec<String>,
    /// More than SDR: "HDR10", "HLG", "DOVI".
    pub hdr: Vec<String>,
    /// The widest picture it decodes; 0 when that is not known.
    pub width: u32,
    /// How many channels of sound; 0 when that is not known.
    pub channels: u32,
    /// HEVC and AV1 may also come in the pieces of a stream (fragmented MP4).
    pub pieces: bool,
}

impl Plays {
    /// "video=h264,hevc;audio=aac;boxes=mp4;hdr=HDR10;width=3840;channels=6;pieces=1": how the app hands it over, and a browser to Home.
    pub fn read(s: &str) -> Plays {
        let mut p = Plays::default();
        for (k, v) in s.split(';').filter_map(|x| x.split_once('=')) {
            let words = || v.split(',').filter(|w| !w.is_empty() && w.len() < 20 && w.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')).take(30).map(String::from).collect();
            match k.trim() {
                "video" => p.video = words(),
                "audio" => p.audio = words(),
                "boxes" => p.boxes = words(),
                "hdr" => p.hdr = words(),
                "width" => p.width = v.parse().unwrap_or(0),
                "channels" => p.channels = v.parse().unwrap_or(0),
                "pieces" => p.pieces = v == "1",
                _ => {}
            }
        }
        p
    }
    fn known(&self) -> bool {
        !self.video.is_empty() && !self.audio.is_empty() && !self.boxes.is_empty()
    }
}

/// What every phone has, when nobody knows more.
pub(super) const VIDEO: &str = "h264,hevc,vp8,vp9,av1,mpeg4,h263";
pub(super) const AUDIO: &str = "aac,mp3,opus,vorbis,flac,pcm_s16le";
pub(super) const BOXES: &str = "mkv,webm,mp4,m4v,mov,ts,mpegts,avi,flv,3gp";

impl MediaServer {
    /// Whether what is said is more exact than what every phone can, so that asking again with less makes sense.
    pub(super) fn exact(&self) -> bool {
        !self.device.all && self.device.plays.known()
    }

    /// The profile. `easy` leaves out what the device said about itself; `high` is the height nothing may be above, or 0.
    pub(super) fn profile(&self, easy: bool, high: u32) -> String {
        let p = &self.device.plays;
        let exact = self.exact() && !easy;
        let direct = if self.device.all {
            "{\"Type\":\"Video\"},{\"Type\":\"Audio\"}".to_string()
        } else {
            let (boxes, video, audio) = if exact { (p.boxes.join(","), p.video.join(","), p.audio.join(",")) } else { (BOXES.into(), VIDEO.into(), AUDIO.into()) };
            format!("{{\"Type\":\"Video\",\"Container\":{},\"VideoCodec\":{},\"AudioCodec\":{}}}", quote(&boxes), quote(&video), quote(&audio))
        };
        let form = |f: &&str, how: &str| format!("{{\"Format\":\"{f}\",\"Method\":\"{how}\"}}");
        let subs: Vec<String> = ["srt", "subrip", "vtt", "ass", "ssa"].iter().map(|f| form(f, "External")).collect();
        // A browser shows no subtitles that are inside of a film, so they have to come beside it.
        let inside: Vec<String> = if exact && p.pieces { vec![] } else { ["srt", "subrip", "ass", "ssa", "mov_text", "pgssub", "dvdsub", "dvbsub"].iter().map(|f| form(f, "Embed")).collect() };
        let sound: Vec<&str> = if self.device.all {
            vec!["aac", "mp3", "ac3", "eac3"]
        } else {
            ["aac", "mp3", "ac3", "eac3"].into_iter().filter(|a| matches!(*a, "aac" | "mp3") || exact && p.audio.iter().any(|x| x == a)).collect()
        };
        let most = if exact && p.channels > 0 { p.channels.clamp(2, 8) } else { 6 };
        let low = if high > 0 { format!("[{{\"Condition\":\"LessThanEqual\",\"Property\":\"Height\",\"Value\":\"{high}\",\"IsRequired\":false}}]") } else { "[]".into() };
        let stream = |container: &str, video: &str| {
            format!(
                "{{\"Type\":\"Video\",\"Context\":\"Streaming\",\"Protocol\":\"hls\",\"Container\":\"{container}\",\"VideoCodec\":\"{video}\",\"AudioCodec\":\"{}\",\"MaxAudioChannels\":\"{most}\",\"MinSegments\":1,\"Conditions\":{low}}}",
                sound.join(",")
            )
        };
        let better: Vec<&str> = ["hevc", "av1"].into_iter().filter(|c| exact && p.pieces && p.video.iter().any(|x| x == c)).collect();
        // The first is what the server takes when it can: the picture stays as it is and only its box changes.
        let mut streams = vec![];
        if !better.is_empty() {
            streams.push(stream("mp4", &format!("{},h264", better.join(","))));
        }
        streams.push(stream("ts", "h264"));
        let mut limits = vec![];
        if exact {
            limits.push(self.conditions());
        }
        if high > 0 {
            limits.push(format!("{{\"Type\":\"Video\",\"Conditions\":{low}}}"));
        }
        format!(
            "{{\"Name\":\"LectusPlay\",\"DirectPlayProfiles\":[{direct}],\"TranscodingProfiles\":[{}],\"CodecProfiles\":[{}],\"ContainerProfiles\":[],\"SubtitleProfiles\":[{}]}}",
            streams.join(","),
            limits.join(","),
            subs.into_iter().chain(inside).collect::<Vec<_>>().join(",")
        )
    }

    fn conditions(&self) -> String {
        let p = &self.device.plays;
        let one = |how: &str, what: &str, value: &str| format!("{{\"Condition\":\"{how}\",\"Property\":\"{what}\",\"Value\":\"{value}\",\"IsRequired\":false}}");
        let mut ranges = vec!["SDR"];
        for h in &p.hdr {
            match h.as_str() {
                "HDR10" => ranges.extend(["HDR10", "HDR10Plus", "DOVIWithHDR10", "DOVIWithHDR10Plus"]),
                "HLG" => ranges.extend(["HLG", "DOVIWithHLG"]),
                "DOVI" => ranges.push("DOVI"),
                _ => {}
            }
        }
        ranges.push("DOVIWithSDR");
        let mut video = vec![one("EqualsAny", "VideoRangeType", &ranges.join("|"))];
        if p.width > 0 {
            video.push(one("LessThanEqual", "Width", &p.width.to_string()));
        }
        // Ten bits of H.264 are something nearly no device decodes.
        let mut l = vec![
            format!("{{\"Type\":\"Video\",\"Conditions\":[{}]}}", video.join(",")),
            format!("{{\"Type\":\"Video\",\"Codec\":\"h264\",\"Conditions\":[{}]}}", one("LessThanEqual", "VideoBitDepth", "8")),
        ];
        if p.channels > 0 {
            l.push(format!("{{\"Type\":\"VideoAudio\",\"Conditions\":[{}]}}", one("LessThanEqual", "AudioChannels", &p.channels.to_string())));
        }
        l.join(",")
    }
}

#[cfg(test)]
mod tests {
    use super::super::Device;
    use super::*;
    use crate::Json;

    fn of(plays: &str, all: bool) -> MediaServer {
        MediaServer::new(1, "s", false, vec!["http://x".into()], "u", "t", Device { all, plays: Plays::read(plays), ..Device::default() })
    }

    #[test]
    fn a_profile_is_json_and_says_what_was_given() {
        let web = "video=h264,hevc;audio=aac,opus;boxes=mp4,webm;hdr=HLG;width=3840;channels=2;pieces=1";
        for (m, easy) in [(of(web, false), false), (of(web, false), true), (of("", false), false), (of(web, true), false), (of("video=\"};;=;width=x", false), false)] {
            assert!(Json::read(&m.profile(easy, 720)).is_some(), "{}", m.profile(easy, 720));
        }
        let p = of(web, false).profile(false, 0);
        assert!(
            p.contains("\"Container\":\"mp4,webm\"")
                && p.contains("SDR|HLG|DOVIWithHLG|DOVIWithSDR")
                && p.contains("\"VideoCodec\":\"hevc,h264\"")
                && p.contains("\"Value\":\"3840\"")
                && !p.contains("Embed")
        );
        let p = of("", false).profile(false, 0);
        assert!(p.contains("\"CodecProfiles\":[]") && !p.contains("fmp4") && p.contains("Embed") && !p.contains("ac3") && !p.contains("Height"));
        assert_eq!(of("", false).profile(false, 720).matches("\"Property\":\"Height\",\"Value\":\"720\"").count(), 2);
    }
}
