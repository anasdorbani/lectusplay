//! What a device plays, and what somebody wants from it.

use crate::Range;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// What a device plays. Names of codecs and files are those of ffmpeg, as in [`crate::Inside`]. An empty list means any.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Can {
    /// Files it opens as they are.
    pub files: Vec<File>,
    /// Limits of a picture codec. A codec without a line here has none; the first that fits counts.
    pub video: Vec<Video>,
    pub sound: Vec<Sound>,
    /// Subtitles it draws itself. Others are changed into one of them, or drawn into the picture.
    pub words: Vec<Words>,
    /// Most bits a second, 0 for any.
    pub most: u64,
    /// The pieces of a stream it takes, the best first.
    pub hls: Vec<Hls>,
    /// It can choose one of several sounds in a file. Browsers cannot.
    pub picks: bool,
    /// Subtitles go into the stream as a list of their own (players of Apple need that).
    pub words_in_hls: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct File {
    pub container: Vec<String>,
    pub video: Vec<String>,
    pub sound: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Video {
    pub codec: String,
    /// As ffmpeg writes them ("High", "Main 10"); big and small letters are the same.
    pub profiles: Vec<String>,
    /// As in the file: 41 for H.264 4.1, 153 for HEVC 5.1. 0 for any, as with all numbers here.
    pub level: i32,
    pub bits: u8,
    pub wide: u32,
    pub high: u32,
    pub fps: f32,
    pub ranges: Vec<Range>,
    /// The profiles of Dolby Vision, when `ranges` has it.
    pub dolby: Vec<u8>,
    pub interlaced: bool,
    /// "hvc1": only with this mark. It counts for mp4 files as they are, pieces get the right one anyway.
    pub tags: Vec<String>,
    pub most: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sound {
    pub codec: String,
    pub channels: u8,
    pub rate: u32,
    pub most: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Words {
    pub codec: String,
    /// When they are in the file it plays as it is.
    pub inside: bool,
    /// As a file of their own.
    pub beside: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Fmp4,
    Ts,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Hls {
    pub kind: Kind,
    pub video: Vec<String>,
    pub sound: Vec<String>,
}

/// What somebody chose.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Want {
    /// The number of the sound in the file.
    pub sound: Option<u32>,
    pub subtitle: Option<Sub>,
    /// Most bits a second.
    pub most: Option<u64>,
    /// No higher than this many points.
    pub high: Option<u32>,
    /// Where it begins, in milliseconds. Only a hint, every piece can be asked for at any time.
    pub from: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Sub {
    /// The number in the file.
    Inside(u32),
    Beside(PathBuf),
}

fn l(all: &[&str]) -> Vec<String> {
    all.iter().map(|s| s.to_string()).collect()
}

impl Can {
    /// A player that opens everything and draws all subtitles, such as mpv. It takes pieces too, for when the line is slow.
    pub fn all() -> Can {
        let any = |codec: &str| Words { codec: codec.into(), inside: true, beside: true };
        Can {
            files: vec![File::default()],
            words: vec![any("")],
            hls: vec![Hls { kind: Kind::Fmp4, video: l(&["h264", "hevc", "av1", "vp9"]), sound: l(&["aac", "eac3", "ac3", "opus", "flac", "mp3"]) }],
            picks: true,
            ..Can::default()
        }
    }
    /// A browser of today; `hevc` when it said that it plays that.
    pub fn browser(hevc: bool) -> Can {
        let limit = |codec: &str, bits: u8| Video { codec: codec.into(), bits, ranges: vec![Range::Sdr], ..Video::default() };
        let (mut mp4, mut hls) = (l(&["h264", "av1", "vp9"]), l(&["h264", "av1"]));
        if hevc {
            mp4.push("hevc".into());
            hls.push("hevc".into());
        }
        let sound = l(&["aac", "mp3", "opus", "flac"]);
        Can {
            files: vec![
                File { container: l(&["mp4", "mov"]), video: mp4, sound: sound.clone() },
                File { container: l(&["webm"]), video: l(&["vp8", "vp9", "av1"]), sound: l(&["opus", "vorbis"]) },
                File { container: l(&["mp3", "flac", "ogg", "wav"]), video: vec![], sound: l(&["mp3", "flac", "opus", "vorbis", "pcm_s16le"]) },
            ],
            video: vec![limit("h264", 8), Video { tags: l(&["hvc1"]), ..limit("hevc", 10) }, limit("av1", 10), limit("vp9", 8), limit("vp8", 8)],
            words: vec![Words { codec: "webvtt".into(), inside: false, beside: true }],
            hls: vec![Hls { kind: Kind::Fmp4, video: hls, sound: l(&["aac", "mp3", "flac"]) }],
            ..Can::default()
        }
    }
}
