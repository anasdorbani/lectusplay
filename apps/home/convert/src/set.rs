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

/// When [`Later`](crate::Later) may work.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum When {
    /// Whenever nothing is converted for somebody.
    Quiet,
    /// The same for what came in the last two days; all that is older only from one to six in the morning, so that a large library does not make a computer loud for days.
    #[default]
    Night,
    Never,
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
    /// What is made ahead of time, and when: small pictures for the timeline, one for each chapter, and where intro and credits are.
    pub later: When,
    pub timelines: bool,
    pub chapters: bool,
    pub marks: bool,
    /// How loud the songs are that do not say so themselves.
    pub loudness: bool,
    /// How much of the disk these pictures may take, in GB. A film of two hours needs some MB.
    pub later_gb: u32,
    /// How much of the disk smaller files for downloads may take, in GB.
    pub loads_gb: u32,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            hardware: Hardware::Auto,
            device: String::new(),
            most_at_once: 0,
            most_away: 0,
            software_threads: 0,
            tone_map: true,
            hevc: false,
            draw_styled: true,
            quality: Quality::Good,
            later: When::Night,
            timelines: true,
            chapters: true,
            marks: true,
            loudness: true,
            later_gb: 10,
            loads_gb: 50,
        }
    }
}
