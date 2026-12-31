//! What is in a file.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Inside {
    /// "matroska", "mp4", "mpegts", "avi", "mp3", ... as ffmpeg calls it, the first word only; "webm" for a webm.
    pub container: String,
    pub ms: u64,
    pub bitrate: u64,
    pub streams: Vec<Stream>,
    pub chapters: Vec<Chapter>,
    /// Tags of the whole file with small names: "title", "artist", "album".
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<(String, String)>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum What {
    #[default]
    Video,
    Audio,
    Subtitle,
    /// A cover in the file.
    Picture,
    /// Such as a font.
    Attachment,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Range {
    #[default]
    Sdr,
    Hdr10,
    /// HDR10+
    Plus,
    Hlg,
    /// Dolby Vision, with its profile in `dolby`.
    Dolby,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Stream {
    /// The number in the file.
    pub index: u32,
    pub what: What,
    /// As ffmpeg calls it: "h264", "hevc", "av1", "eac3", "subrip", "hdmv_pgs_subtitle".
    pub codec: String,
    pub profile: String,
    pub level: i32,
    /// Three letters or "".
    pub language: String,
    pub title: String,
    pub bitrate: u64,
    pub default: bool,
    pub forced: bool,
    /// For people who hear badly.
    pub sounds: bool,
    /// A voice that says what is seen, or comments of the makers.
    pub comment: bool,
    // ---- a picture
    pub wide: u32,
    pub high: u32,
    pub fps: f32,
    pub bits: u8,
    pub interlaced: bool,
    pub range: Range,
    /// 5, 7, 8 of Dolby Vision; 0 for none. An 8 or 7 can also be played as HDR10.
    pub dolby: u8,
    /// The shape of one point, 1 for square ones.
    pub shape: f32,
    /// Phones film sideways and note by how much to turn it, clockwise: 90, 180, 270.
    pub turn: u16,
    /// "avc1" or "hvc1", "hev1": some devices only play one of the two.
    pub tag: String,
    /// "yuv420p10le"
    pub points: String,
    // ---- a sound
    pub channels: u8,
    pub rate: u32,
    pub layout: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Chapter {
    pub ms: u64,
    pub name: String,
}

impl Inside {
    pub fn of(&self, w: What) -> impl Iterator<Item = &Stream> {
        self.streams.iter().filter(move |s| s.what == w)
    }
    pub fn picture(&self) -> Option<&Stream> {
        self.of(What::Video).next()
    }
}
