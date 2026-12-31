//! How something plays on a device: as it is when it can be, packed anew when only the file or the sound is in the way, and converted when nothing else helps.

use crate::{Can, Inside, Kind, Range, Settings, Stream, Sub, Video, Want, What};
use crate::{Hls, Quality};
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum How {
    AsItIs,
    /// The picture stays as it is, only the file around it is new, and the sound when it must be.
    Packed,
    Converted,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum VideoDo {
    None,
    Copy,
    To(Picture),
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Picture {
    /// "h264" or "hevc"
    pub codec: String,
    pub wide: u32,
    pub high: u32,
    /// 0: as many as the source has.
    pub fps: f32,
    pub bits: u64,
    /// Ten bits for every colour: HDR stays HDR.
    pub ten: bool,
    pub tone_map: bool,
    pub deinterlace: bool,
}

/// `index` is the number in the file.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SoundDo {
    None,
    Copy { index: u32 },
    To { index: u32, codec: String, channels: u8, bits: u64 },
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SubDo {
    None,
    /// The device takes them out of the file itself.
    Inside(u32),
    /// Given as a file of their own, as "webvtt", "subrip", "ass" or as they are.
    Beside(Sub, String),
    /// Drawn into the picture.
    Burn(Sub),
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Plan {
    pub how: How,
    /// The pieces, when it is not as it is.
    pub kind: Kind,
    pub video: VideoDo,
    pub sound: SoundDo,
    pub subtitles: SubDo,
    /// Why it is not as it is, with the names that apps for Jellyfin know. [`plainly`] says them in words.
    pub why: Vec<&'static str>,
    pub bits: u64,
}

pub fn plainly(why: &str) -> &'static str {
    match why {
        "ContainerNotSupported" => "The device does not open this kind of file.",
        "VideoCodecNotSupported" => "The device does not know this kind of picture.",
        "VideoProfileNotSupported" | "VideoLevelNotSupported" | "VideoBitDepthNotSupported" | "VideoCodecTagNotSupported" => "The device does not play this form of the picture.",
        "VideoResolutionNotSupported" => "The picture is larger than what was asked for.",
        "VideoFramerateNotSupported" => "The device does not play so many pictures a second.",
        "VideoRangeTypeNotSupported" => "The device does not show HDR, so the colours are made normal.",
        "InterlacedVideoNotSupported" => "The picture comes in half lines, which are put together.",
        "VideoRotationNotSupported" => "The picture has to be turned.",
        "AudioCodecNotSupported" => "The device does not know this kind of sound.",
        "AudioChannelsNotSupported" => "The device does not play so many channels of sound.",
        "SecondaryAudioNotSupported" => "The device cannot choose this sound by itself.",
        "SubtitleCodecNotSupported" => "The device cannot draw these subtitles, so they are drawn into the picture.",
        "ContainerBitrateExceedsLimit" | "VideoBitrateNotSupported" | "AudioBitrateNotSupported" => "It is more than the line or the limit allows.",
        _ => "The device does not play it as it is.",
    }
}

fn has(l: &[String], x: &str) -> bool {
    l.is_empty() || l.iter().any(|y| y.eq_ignore_ascii_case(x))
}

pub(crate) fn picture_words(codec: &str) -> bool {
    matches!(codec, "hdmv_pgs_subtitle" | "dvd_subtitle" | "dvb_subtitle" | "dvb_teletext" | "xsub")
}
fn styled(codec: &str) -> bool {
    matches!(codec, "ass" | "ssa")
}
/// What a file beside a film is, by its name.
fn codec_of(p: &std::path::Path) -> &'static str {
    match p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase().as_str() {
        "ass" | "ssa" => "ass",
        "vtt" => "webvtt",
        "sup" => "hdmv_pgs_subtitle",
        "sub" | "idx" => "dvd_subtitle",
        _ => "subrip",
    }
}

/// What speaks against this picture on this device.
fn against(s: &Stream, limits: &[&Video]) -> Vec<&'static str> {
    let one = |v: &Video| {
        let mut l = vec![];
        let mut no = |bad: bool, why| {
            if bad {
                l.push(why);
            }
        };
        let odd = ["422", "444", "440"].iter().any(|x| s.points.contains(x));
        no(!has(&v.profiles, &s.profile) || (v.profiles.is_empty() && odd), "VideoProfileNotSupported");
        no(v.level > 0 && s.level > v.level, "VideoLevelNotSupported");
        no(v.bits > 0 && s.bits > v.bits, "VideoBitDepthNotSupported");
        no((v.wide > 0 && s.wide > v.wide) || (v.high > 0 && s.high > v.high), "VideoResolutionNotSupported");
        no(v.fps > 0. && s.fps > v.fps + 0.5, "VideoFramerateNotSupported");
        no(!shows(v, s), "VideoRangeTypeNotSupported");
        no(s.interlaced && !v.interlaced, "InterlacedVideoNotSupported");
        no(v.most > 0 && s.bitrate > v.most, "VideoBitrateNotSupported");
        l
    };
    limits.iter().map(|v| one(v)).min_by_key(|l| l.len()).unwrap_or_default()
}

/// Dolby Vision 7 and 8 also hold a picture in HDR10, and HDR10+ is HDR10 with more in it.
fn shows(v: &Video, s: &Stream) -> bool {
    let r = |r: Range| v.ranges.contains(&r);
    match s.range {
        _ if v.ranges.is_empty() => true,
        Range::Dolby => (r(Range::Dolby) && (v.dolby.is_empty() || v.dolby.contains(&s.dolby))) || (matches!(s.dolby, 7 | 8) && r(Range::Hdr10)),
        Range::Plus => r(Range::Plus) || r(Range::Hdr10),
        x => r(x),
    }
}

pub fn decide(i: &Inside, can: &Can, want: &Want, set: &Settings) -> Plan {
    let picture = i.picture();
    let sounds: Vec<&Stream> = i.of(What::Audio).collect();
    let sound = want.sound.and_then(|n| sounds.iter().find(|s| s.index == n)).or_else(|| sounds.iter().find(|s| s.default)).or(sounds.first()).copied();
    let most = [want.most.unwrap_or(0), can.most].into_iter().filter(|m| *m > 0).min().unwrap_or(u64::MAX);
    let limits: Vec<&Video> = picture.map(|p| can.video.iter().filter(|v| v.codec.eq_ignore_ascii_case(&p.codec)).collect()).unwrap_or_default();
    let mut why: Vec<&'static str> = vec![];

    // The picture: what stops it in any file.
    if let Some(p) = picture {
        why.extend(against(p, &limits));
        if want.high.is_some_and(|h| fit(p, h) != (p.wide, p.high)) && !why.contains(&"VideoResolutionNotSupported") {
            why.push("VideoResolutionNotSupported");
        }
    }
    let subtitles = match words(i, can, want, set) {
        SubDo::Burn(_) if picture.is_none() => SubDo::None,
        s => s,
    };
    if matches!(subtitles, SubDo::Burn(_)) {
        why.push("SubtitleCodecNotSupported");
    }
    let mut must = !why.is_empty();
    if i.bitrate > most {
        why.push("ContainerBitrateExceedsLimit");
        must = true;
    }

    // The sound: what stops it in any file.
    let mut heard = vec![];
    if let Some(s) = sound {
        let l: Vec<_> = can.sound.iter().filter(|x| x.codec.eq_ignore_ascii_case(&s.codec)).collect();
        if !l.is_empty() {
            if !l.iter().any(|x| x.channels == 0 || s.channels <= x.channels) {
                heard.push("AudioChannelsNotSupported");
            }
            if !l.iter().any(|x| (x.most == 0 || s.bitrate <= x.most) && (x.rate == 0 || s.rate <= x.rate)) {
                heard.push("AudioBitrateNotSupported");
            }
        }
    }
    why.extend(&heard);

    // As it is: one of its files has to take all of it.
    let whole = |f: &&crate::File| has(&f.container, &i.container);
    let sees = |f: &crate::File| picture.is_none_or(|p| has(&f.video, &p.codec));
    let hears = |f: &crate::File| sound.is_none_or(|s| has(&f.sound, &s.codec));
    let marked = picture.is_none_or(|p| i.container != "mp4" || limits.is_empty() || limits.iter().any(|v| has(&v.tags, &p.tag)));
    let mut direct = vec![];
    if !can.files.iter().any(|f| whole(&f) && sees(f) && hears(f)) {
        let l: Vec<_> = can.files.iter().filter(whole).collect();
        if l.is_empty() {
            direct.push("ContainerNotSupported");
        }
        if !can.files.iter().any(sees) || (!l.is_empty() && !l.iter().any(|f| sees(f))) {
            direct.push("VideoCodecNotSupported");
        }
        if !can.files.iter().any(hears) || (!l.is_empty() && !l.iter().any(|f| hears(f))) {
            direct.push("AudioCodecNotSupported");
        }
        if direct.is_empty() {
            direct.push("ContainerNotSupported");
        }
    }
    if !marked {
        direct.push("VideoCodecTagNotSupported");
    }
    if !can.picks && sound.is_some_and(|s| sounds.first().is_some_and(|f| f.index != s.index)) {
        direct.push("SecondaryAudioNotSupported");
    }
    if why.is_empty() && direct.is_empty() {
        return Plan {
            how: How::AsItIs,
            kind: Kind::Fmp4,
            video: if picture.is_some() { VideoDo::Copy } else { VideoDo::None },
            sound: sound.map_or(SoundDo::None, |s| SoundDo::Copy { index: s.index }),
            subtitles,
            why,
            bits: i.bitrate,
        };
    }
    why.extend(direct);
    // Out of the file they came from, subtitles have to be given beside it.
    let subtitles = match subtitles {
        SubDo::Inside(n) => beside(i, can, &Sub::Inside(n), set),
        s => s,
    };
    let must = must || matches!(subtitles, SubDo::Burn(_));

    // The pieces: the first kind that takes the picture as it is, otherwise the first.
    let plain = Hls { kind: Kind::Fmp4, video: vec!["h264".into()], sound: vec!["aac".into()] };
    let fits = |h: &&Hls| picture.is_none_or(|p| has(&h.video, &p.codec) && goes_in(&p.codec, h.kind));
    let copy = picture.is_none_or(|p| !must && p.turn == 0) && can.hls.iter().any(|h| fits(&h));
    let hls = if copy { can.hls.iter().find(fits) } else { can.hls.iter().find(|h| h.video.is_empty() || ["h264", "hevc"].iter().any(|c| has(&h.video, c))) }.unwrap_or(&plain);
    if picture.is_some_and(|p| p.turn != 0) && !copy {
        why.push("VideoRotationNotSupported");
    }
    if !copy && !must && picture.is_some_and(|p| p.turn == 0) && !why.contains(&"VideoCodecNotSupported") {
        why.push("VideoCodecNotSupported");
    }

    let slow = most < 1_500_000;
    let sound = sound.map_or(SoundDo::None, |s| listen(s, can, hls, !heard.is_empty(), slow));
    let loud = match &sound {
        SoundDo::None => 0,
        SoundDo::Copy { index } => i.streams.iter().find(|s| s.index == *index).map_or(0, |s| if s.bitrate > 0 { s.bitrate } else { 256_000 }),
        SoundDo::To { bits, .. } => *bits,
    };
    let (how, video, seen) = match picture {
        None => (How::Packed, VideoDo::None, 0),
        Some(p) if copy => (How::Packed, VideoDo::Copy, if p.bitrate > 0 { p.bitrate } else { i.bitrate.saturating_sub(loud) }),
        Some(p) => {
            let v = paint(i, p, can, want, set, hls, most.saturating_sub(loud));
            let b = v.bits;
            (How::Converted, VideoDo::To(v), b)
        }
    };
    why.dedup();
    Plan { how, kind: hls.kind, video, sound, subtitles, why, bits: seen + loud }
}

/// What can be put into a kind of piece at all.
fn goes_in(codec: &str, k: Kind) -> bool {
    match k {
        Kind::Fmp4 => matches!(codec, "h264" | "hevc" | "av1" | "vp9" | "aac" | "ac3" | "eac3" | "mp3" | "opus" | "flac" | "alac"),
        Kind::Ts => matches!(codec, "h264" | "hevc" | "aac" | "ac3" | "eac3" | "mp3"),
    }
}

/// Subtitles for the file as it is.
fn words(i: &Inside, can: &Can, want: &Want, set: &Settings) -> SubDo {
    match &want.subtitle {
        None => SubDo::None,
        Some(Sub::Inside(n)) => match i.streams.iter().find(|s| s.index == *n && s.what == What::Subtitle) {
            None => SubDo::None,
            Some(s) if can.words.iter().any(|w| w.inside && (w.codec.is_empty() || w.codec == s.codec)) => SubDo::Inside(*n),
            Some(_) => beside(i, can, &Sub::Inside(*n), set),
        },
        Some(s) => beside(i, can, s, set),
    }
}

fn beside(i: &Inside, can: &Can, s: &Sub, set: &Settings) -> SubDo {
    let codec = match s {
        Sub::Inside(n) => i.streams.iter().find(|s| s.index == *n).map_or("", |s| s.codec.as_str()),
        Sub::Beside(p) => codec_of(p),
    };
    let takes = |c: &str| can.words.iter().any(|w| w.beside && (w.codec.is_empty() || w.codec == c));
    if picture_words(codec) {
        // PGS can be taken out as a file; the others only live in the file they are in.
        return if takes(codec) && (codec == "hdmv_pgs_subtitle" || matches!(s, Sub::Beside(_))) { SubDo::Beside(s.clone(), codec.into()) } else { SubDo::Burn(s.clone()) };
    }
    if styled(codec) {
        if takes("ass") || takes("ssa") {
            return SubDo::Beside(s.clone(), "ass".into());
        }
        if set.draw_styled && i.picture().is_some() {
            return SubDo::Burn(s.clone());
        }
    }
    let first = if codec == "webvtt" { ["webvtt", "subrip"] } else { ["subrip", "webvtt"] };
    match first.into_iter().chain(["ass"]).find(|c| takes(c)) {
        Some(c) => SubDo::Beside(s.clone(), c.into()),
        None if can.words_in_hls => SubDo::Beside(s.clone(), "webvtt".into()),
        None => SubDo::Burn(s.clone()),
    }
}

fn listen(s: &Stream, can: &Can, hls: &Hls, too_much: bool, slow: bool) -> SoundDo {
    if !too_much && !slow && has(&hls.sound, &s.codec) && goes_in(&s.codec, hls.kind) {
        return SoundDo::Copy { index: s.index };
    }
    let most = |codec: &str| can.sound.iter().filter(|x| x.codec == codec).map(|x| if x.channels == 0 { 8 } else { x.channels }).max();
    let to = |codec: &str, channels: u8, bits| SoundDo::To { index: s.index, codec: codec.into(), channels, bits };
    // Around stays around only where the device says so: otherwise two channels are the safe way.
    if s.channels > 2 && !slow {
        for c in ["eac3", "ac3"] {
            if has(&hls.sound, c) && !hls.sound.is_empty() && goes_in(c, hls.kind) && most(c).is_none_or(|n| n >= 6) {
                return to(c, 6, if c == "ac3" { 640_000 } else { 448_000 });
            }
        }
        if most("aac").is_some_and(|n| n >= 6) {
            return to("aac", 6, 384_000);
        }
    }
    to("aac", s.channels.clamp(1, 2), if slow { 96_000 } else { 192_000 })
}

/// How large a picture is on the screen, in square points and turned the right way.
pub(crate) fn shown(p: &Stream) -> (u32, u32) {
    let shape = if p.shape > 0.1 && p.shape < 10. { p.shape } else { 1. };
    // Points that are nearly square are left alone.
    let (w, h) = if (shape - 1.).abs() < 0.01 {
        (p.wide, p.high)
    } else if shape > 1. {
        ((p.wide as f32 * shape).round() as u32, p.high)
    } else {
        (p.wide, (p.high as f32 / shape).round() as u32)
    };
    if p.turn == 90 || p.turn == 270 { (h, w) } else { (w, h) }
}

/// Inside of a screen of 16:9 with so many lines, or standing for a film that stands. Never larger than it was.
fn within((w, h): (u32, u32), wide: u32, high: u32) -> (u32, u32) {
    let (w, h, wide, high) = (w.max(2) as f64, h.max(2) as f64, wide as f64, high as f64);
    let by = (wide / w).min(high / h).min(1.);
    let even = |x: f64| (((x * by) / 2.).round() as u32 * 2).max(2);
    (even(w), even(h))
}
fn fit(p: &Stream, high: u32) -> (u32, u32) {
    let (w, h) = (p.wide, p.high);
    let long = high * 16 / 9;
    let r = if h > w { within((w, h), high, long) } else { within((w, h), long, high) };
    // An odd number of lines alone is no reason.
    if r.0 + 1 >= w && r.1 + 1 >= h { (w, h) } else { r }
}

const HEIGHTS: [u32; 7] = [2160, 1440, 1080, 720, 480, 360, 240];

/// What a picture of this size should have.
pub(crate) fn rate(codec: &str, w: u32, h: u32, fps: f32, q: Quality) -> u64 {
    let size = (w as f64 * h as f64 / (1920. * 1080.)).powf(0.75);
    let by = match q {
        Quality::Small => 0.6,
        Quality::Good => 1.,
        Quality::Best => 1.7,
    };
    (8e6 * size * by * if fps > 31. { 1.4 } else { 1. } * if codec == "hevc" { 0.6 } else { 1. }) as u64
}

fn paint(i: &Inside, p: &Stream, can: &Can, want: &Want, set: &Settings, hls: &Hls, room: u64) -> Picture {
    let limit = |c: &str| can.video.iter().find(|v| v.codec == c);
    let hdr = p.range != Range::Sdr;
    // Profile 5 has colours of its own and is always mapped.
    let keeps = hdr
        && p.dolby != 5
        && p.bits >= 10
        && limit("hevc")
            .is_none_or(|v| (v.bits == 0 || v.bits >= 10) && (v.ranges.is_empty() || shows(v, &Stream { range: if p.range == Range::Hlg { Range::Hlg } else { Range::Hdr10 }, ..Default::default() })));
    let hevc = has(&hls.video, "hevc") && !hls.video.is_empty() && (set.hevc || !has(&hls.video, "h264"));
    let codec = if hevc { "hevc" } else { "h264" };
    let ten = hevc && keeps;
    let mut v = Picture { codec: codec.into(), ten, tone_map: hdr && !ten && set.tone_map, deinterlace: p.interlaced, ..Picture::default() };
    let limit = limit(codec);
    let fps = limit.map_or(0., |l| l.fps);
    // What an H.264 of level 4.2 and lower holds; hardly any device plays more in this codec.
    let small = codec == "h264" && limit.is_none_or(|l| l.level == 0 || l.level < 50);
    let mut now = p.fps;
    if fps > 0. && p.fps > fps + 0.5 {
        now = if p.fps / 2. <= fps + 0.5 { p.fps / 2. } else { fps };
        v.fps = now;
    }
    let mut size = shown(p);
    let stands = size.1 > size.0;
    let boxed = |s: (u32, u32), w: u32, h: u32| if stands { within(s, h, w) } else { within(s, w, h) };
    size = boxed(size, 8192, 8192);
    if small {
        size = boxed(size, 1920, 1088);
    }
    if let Some(l) = limit {
        size = boxed(size, if l.wide > 0 { l.wide } else { 8192 }, if l.high > 0 { l.high } else { 8192 });
    }
    if let Some(h) = want.high {
        size = boxed(size, h * 16 / 9, h);
    }
    let room = room.min(limit.map_or(u64::MAX, |l| if l.most > 0 { l.most } else { u64::MAX })).max(150_000);
    // With little room a smaller picture looks better than a large one full of blocks.
    for h in HEIGHTS {
        if rate(codec, size.0, size.1, now, Quality::Good) / 2 <= room {
            break;
        }
        size = boxed(size, h * 16 / 9, h);
    }
    (v.wide, v.high) = size;
    // Never much more than the source had: that adds nothing.
    let had = if p.bitrate > 0 { p.bitrate } else { i.bitrate };
    let worth = match p.codec.as_str() {
        "hevc" | "vp9" | "av1" => 2.,
        "h264" => 1.2,
        _ => 0.9,
    } * if hevc { 0.6 } else { 1. };
    let part = ((v.wide as f64 * v.high as f64) / (p.wide.max(2) as f64 * p.high.max(2) as f64)).min(1.).powf(0.75);
    let had = if had == 0 { u64::MAX } else { ((had as f64 * worth * part) as u64).max(500_000) };
    v.bits = rate(codec, v.wide, v.high, now, set.quality).min(had).min(room);
    v
}

/// The same film converted, when its own picture cannot be cut into pieces.
pub(crate) fn instead(i: &Inside, p: &Plan, want: &Want, set: &Settings) -> Plan {
    let Some(v) = i.picture() else { return p.clone() };
    let loud = p.bits.saturating_sub(v.bitrate).min(1_000_000);
    let hls = Hls { kind: p.kind, video: vec!["h264".into()], sound: vec![] };
    let v = paint(i, v, &Can::default(), want, set, &hls, want.most.unwrap_or(u64::MAX).saturating_sub(loud));
    let mut why = p.why.clone();
    why.push("DirectPlayError");
    Plan { how: How::Converted, bits: v.bits + loud, video: VideoDo::To(v), why, ..p.clone() }
}

/// The same with a smaller picture, for lines that get slower: the next sizes below.
pub(crate) fn smaller(p: &Plan) -> Vec<Plan> {
    let VideoDo::To(v) = &p.video else { return vec![] };
    let short = v.wide.min(v.high);
    let mut l = vec![];
    for h in [720, 480, 360] {
        if h * 5 / 4 > short || l.len() == 2 {
            continue;
        }
        let (w, hh) = if v.high > v.wide { within((v.wide, v.high), h, h * 16 / 9) } else { within((v.wide, v.high), h * 16 / 9, h) };
        let part = ((w as f64 * hh as f64) / (v.wide as f64 * v.high as f64)).powf(0.75);
        let bits = (v.bits as f64 * part) as u64;
        l.push(Plan { bits: p.bits - v.bits + bits, video: VideoDo::To(Picture { wide: w, high: hh, bits, ..v.clone() }), ..p.clone() });
    }
    l
}
