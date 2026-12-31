//! One call of ffmpeg for a film: from a piece on to the end.

use crate::cut::{Bounds, CLOCK};
use crate::plan::picture_words;
use crate::tools::{Has, ffmpeg, input};
use crate::way::{Burn, Chain, Way, encode};
use crate::*;
use std::path::{Path, PathBuf};
use std::process::Command;

pub(crate) struct Job<'a> {
    pub tools: &'a Tools,
    pub has: &'a Has,
    pub set: &'a Settings,
    pub source: &'a Path,
    pub inside: &'a Inside,
    pub plan: &'a Plan,
    pub way: Way,
    pub threads: u32,
    pub hurry: u8,
    /// Words to draw that were taken out of the film, in the folder ffmpeg works in: "words.ass". Its fonts are in "fonts".
    pub words: Option<&'a str>,
    pub folder: &'a Path,
}

/// One sample of sound in `codec` is so long.
fn block(codec: &str) -> i64 {
    if codec == "aac" { 1024 } else { 1536 }
}

impl Job<'_> {
    fn stream(&self, n: u32) -> Option<&Stream> {
        self.inside.streams.iter().find(|s| s.index == n)
    }

    /// Pieces from `first` on, to its output.
    pub fn pieces(&self, bounds: &Bounds, first: u32, step: i64) -> Command {
        let start = bounds.start(first);
        let mut c = self.open(start, matches!(self.plan.video, VideoDo::Copy), false);
        self.picture(&mut c, start, Some(step));
        self.sound(&mut c, start);
        c.args(["-sn", "-dn", "-map_metadata", "-1", "-map_chapters", "-1", "-strict", "-2", "-avoid_negative_ts", "disabled", "-video_track_timescale", "90000"]);
        c.args(["-f", "mp4", "-movflags", "+frag_keyframe+empty_moov+default_base_moof+delay_moov+frag_discont+negative_cts_offsets", "-frag_duration", "200000", "-flush_packets", "1", "pipe:1"]);
        c.current_dir(self.folder);
        c
    }

    /// The film, and a file with words when there is one to draw. `gently`: nobody waits for it.
    fn open(&self, start: i64, copied: bool, gently: bool) -> Command {
        let mut c = ffmpeg(self.tools, gently);
        if matches!(self.plan.video, VideoDo::To(_)) {
            c.args(self.way.before(&self.set.device, self.threads)).arg("-noautorotate");
            if self.threads > 0 {
                c.args(["-filter_threads", &self.threads.to_string(), "-filter_complex_threads", &self.threads.to_string()]);
            }
        }
        // Times without any are made up, and what is broken is left out where it is.
        c.args(["-fflags", "+genpts+discardcorrupt"]);
        // A little earlier than needed, so that the sound is already there when the piece begins.
        let from = (start - CLOCK / 2).max(0);
        if from > 0 {
            if copied {
                c.arg("-noaccurate_seek");
            }
            c.args(["-ss", &seconds(from)]);
        }
        // The times stay those of the film, counted from its begin.
        c.args(["-copyts", "-start_at_zero"]).args(input(self.source));
        if let SubDo::Burn(Sub::Beside(p)) = &self.plan.subtitles
            && self.words.is_none()
        {
            // Its first words may come late: what is taken off as its begin is put on again.
            let late = crate::keys::begins(self.tools, p).unwrap_or(0);
            c.args(["-itsoffset", &seconds(late)]).args(input(p));
        }
        c
    }

    fn picture(&self, c: &mut Command, start: i64, step: Option<i64>) {
        let Some(p) = self.inside.picture() else { return };
        match &self.plan.video {
            VideoDo::None => {}
            VideoDo::Copy => {
                c.args(["-map", &format!("0:{}", p.index), "-c:v", "copy"]);
                if p.codec == "hevc" {
                    c.args(["-tag:v", "hvc1"]);
                }
            }
            VideoDo::To(to) => {
                let burn = match (&self.plan.subtitles, self.words) {
                    (SubDo::Burn(_), Some(w)) => Some(Burn::Text(format!("subtitles=filename={w}:fontsdir=fonts"))),
                    (SubDo::Burn(Sub::Inside(n)), None) => self.stream(*n).filter(|s| picture_words(&s.codec)).map(|s| Burn::Picture(format!("0:{}", s.index))),
                    (SubDo::Burn(Sub::Beside(_)), None) => Some(Burn::Picture("1:s:0".into())),
                    _ => None,
                };
                let chain = Chain { way: self.way, has: self.has, from: p, to, start: start as f64 / CLOCK as f64, burn };
                c.args(["-filter_complex", &chain.words(&format!("0:{}", p.index)), "-map", "[v]"]);
                // The time of every picture stays as it is: rounding them would move the cuts.
                c.args(["-fps_mode", "passthrough", "-enc_time_base:v", "1:90000"]);
                c.args(encode(self.way, to, self.set.quality, self.threads, self.hurry, step.is_some()));
                if let Some(s) = step {
                    let s = s as f64 / CLOCK as f64;
                    c.args(["-force_key_frames", &format!("expr:if(isnan(prev_forced_t),1,gte(t,(floor(prev_forced_t/{s})+1)*{s}))")]);
                }
            }
        }
    }

    fn sound(&self, c: &mut Command, start: i64) {
        match &self.plan.sound {
            SoundDo::None => {}
            SoundDo::Copy { index } => {
                c.args(["-map", &format!("0:{index}"), "-c:a", "copy"]);
            }
            SoundDo::To { index, codec, channels, bits } => {
                let s = self.stream(*index);
                let rate = if s.is_some_and(|s| s.rate == 44_100 || s.rate == 88_200) && codec == "aac" { 44_100 } else { 48_000 };
                // Whichever run makes it, the blocks of sound begin at the same places.
                let block = block(codec);
                let first = ((start - CLOCK / 4).max(0) as i128 * rate as i128 / CLOCK as i128) as i64 / block * block;
                c.args(["-map", &format!("0:{index}"), "-c:a", codec, "-b:a", &bits.to_string(), "-af", &heard(s, rate, *channels, Some(first))]);
            }
        }
    }

    /// The whole film for a file, with all its sounds and its words as text. `subtitles`: their numbers.
    pub fn whole(&self, sounds: &[SoundDo], subtitles: &[u32]) -> Command {
        let mut c = self.open(0, matches!(self.plan.video, VideoDo::Copy), true);
        self.picture(&mut c, 0, None);
        for (n, s) in sounds.iter().enumerate() {
            match s {
                SoundDo::None => {}
                SoundDo::Copy { index } => {
                    c.args(["-map", &format!("0:{index}"), &format!("-c:a:{n}"), "copy"]);
                }
                SoundDo::To { index, codec, channels, bits } => {
                    c.args([
                        "-map",
                        &format!("0:{index}"),
                        &format!("-c:a:{n}"),
                        codec,
                        &format!("-b:a:{n}"),
                        &bits.to_string(),
                        &format!("-filter:a:{n}"),
                        &heard(self.stream(*index), 48_000, *channels, None),
                    ]);
                }
            }
        }
        for s in subtitles {
            c.args(["-map", &format!("0:{s}")]);
        }
        c.args(["-c:s", "mov_text", "-dn", "-strict", "-2", "-max_muxing_queue_size", "4096", "-video_track_timescale", "90000", "-progress", "pipe:2", "-stats_period", "0.5"]);
        c.args(["-f", "mp4", "-movflags", "+frag_keyframe+empty_moov+default_base_moof+delay_moov", "-frag_duration", "500000", "-flush_packets", "1", "pipe:1"]).current_dir(self.folder);
        c
    }
}

pub(crate) fn seconds(t: i64) -> String {
    format!("{:.6}", t as f64 / CLOCK as f64)
}

/// Fewer channels with voices that stay clear: the middle one, where people speak, is as loud as the sides, and what is behind is softer. Holes in the sound are filled, so it never runs away from the picture.
pub(crate) fn heard(s: Option<&Stream>, rate: u32, channels: u8, first: Option<i64>) -> String {
    let had = s.map_or(2, |s| s.channels);
    let first = first.map_or(String::new(), |f| format!(":first_pts={f}"));
    let base = format!("aresample={rate}:async=1{first}");
    match channels {
        1 | 2 if had > 2 => {
            format!("{base}:center_mix_level=1:surround_mix_level=0.5:lfe_mix_level=0.1,aformat=sample_fmts=fltp:channel_layouts=stereo,volume=1.5,alimiter=limit=0.95:level=false:latency=true")
        }
        1 => format!("{base},aformat=sample_fmts=fltp:channel_layouts=mono"),
        2 => format!("{base},aformat=sample_fmts=fltp:channel_layouts=stereo"),
        _ => format!("{base},aformat=sample_fmts=fltp:channel_layouts=5.1"),
    }
}

/// Takes the words to draw out of the film, with the fonts it brings. The name of the file in `folder`, or none when they are pictures.
pub(crate) fn words_out(t: &Tools, source: &Path, i: &Inside, sub: &Sub, folder: &Path) -> Result<Option<&'static str>, String> {
    let to = folder.join("words.ass");
    let fonts = folder.join("fonts");
    std::fs::create_dir_all(&fonts).map_err(|e| e.to_string())?;
    match sub {
        Sub::Inside(n) => {
            let Some(s) = i.streams.iter().find(|s| s.index == *n) else { return Ok(None) };
            if picture_words(&s.codec) {
                return Ok(None);
            }
            if !to.is_file() {
                fonts_out(t, source, i, &fonts);
                subtitle(t, source, *n, "ass", &to)?;
            }
        }
        Sub::Beside(p) => {
            let kind = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
            if matches!(kind.as_str(), "sup" | "sub" | "idx") {
                return Ok(None);
            }
            if !to.is_file() {
                subtitle(t, p, 0, "ass", &to)?;
            }
        }
    }
    Ok(Some("words.ass"))
}

/// The names in the film are not used: they could lead anywhere.
fn fonts_out(t: &Tools, source: &Path, i: &Inside, to: &Path) {
    let l: Vec<&Stream> =
        i.of(What::Attachment).filter(|s| matches!(s.codec.as_str(), "ttf" | "otf" | "") || s.title.to_lowercase().ends_with("tf") || s.title.to_lowercase().ends_with(".ttc")).take(200).collect();
    if l.is_empty() {
        return;
    }
    let mut c = ffmpeg(t, false);
    for (n, s) in l.iter().enumerate() {
        c.arg(format!("-dump_attachment:{}", s.index)).arg(to.join(format!("{n}.ttf")));
    }
    // It ends with an error as there is nothing to make, after it wrote them.
    c.args(input(source));
    let _ = tools::run(&mut c, std::time::Duration::from_secs(30), 1 << 20, &|| false);
}

/// The words of a film as a file, for a list of them.
pub(crate) fn vtt(t: &Tools, source: &Path, sub: &Sub, folder: &Path) -> Result<PathBuf, String> {
    let to = folder.join("words.vtt");
    if !to.is_file() {
        match sub {
            Sub::Inside(n) => subtitle(t, source, *n, "vtt", &to)?,
            Sub::Beside(p) => subtitle(t, p, 0, "vtt", &to)?,
        }
    }
    Ok(to)
}
