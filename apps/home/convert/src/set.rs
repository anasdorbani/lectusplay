//! What the admin chooses.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Hardware {
    /// Whatever is there and works.
    #[default]
    Auto,
    Off,
    Vaapi,
    Qsv,
    Nvenc,
    VideoToolbox,
    Amf,
}

/// How much is spent on a picture that is made anew.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Quality {
    Small,
    #[default]
    Good,
    Best,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub hardware: Hardware,
    /// "/dev/dri/renderD129" when there are several chips; "" for the first.
    pub device: String,
    /// Films whose picture is converted at the same time. 0: as many as fit this computer.
    pub most_at_once: u32,
    /// Most bits a second for devices away from home, 0 for any. Whoever asks puts it into `Want::most`.
    pub most_away: u64,
    /// For the processor. 0: about half of what it has.
    pub software_threads: u32,
    /// HDR becomes normal colours for screens without it.
    pub tone_map: bool,
    /// HEVC may be made for devices that play it: the same picture in fewer bits, and HDR stays HDR.
    pub hevc: bool,
    /// Styled subtitles (ASS) are drawn into the picture for devices that only know plain text. Otherwise those get the plain text.
    pub draw_styled: bool,
    pub quality: Quality,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings { hardware: Hardware::Auto, device: String::new(), most_at_once: 0, most_away: 0, software_threads: 0, tone_map: true, hevc: false, draw_styled: true, quality: Quality::Good }
    }
}
