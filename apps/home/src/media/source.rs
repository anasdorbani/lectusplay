//! The files of an item and what is in them.

use super::ask::Made;
use lectusplay_library::convert::{Range, Stream, What};
use lectusplay_library::{Beside, File, Item};
use serde_json::{Value, json};

const MOST: u64 = i32::MAX as u64;

/// "mkv" of "a/b.mkv".
pub fn end_of(way: &str) -> String {
    let name = way.rsplit('/').next().unwrap_or("");
    name.rsplit_once('.').map_or(String::new(), |x| x.1.to_lowercase())
}

/// The numbers of what lies beside a file go on after those in it.
pub fn beside_from(f: &File) -> u32 {
    f.inside.streams.iter().map(|s| s.index + 1).max().unwrap_or(0)
}

pub fn source(i: &Item, f: &File) -> Value {
    let name = f.way.rsplit('/').next().unwrap_or("");
    let sounds: Vec<&Stream> = f.inside.of(What::Audio).collect();
    let mut o = Made::default();
    o.put("Protocol", "File")
        .put("Id", f.id.as_str())
        .put("Type", "Default")
        .put("Path", name)
        .put("Container", end_of(&f.way))
        .some("Size", Some(f.size + f.rest.iter().map(|r| r.size).sum::<u64>()).filter(|s| *s > 0));
    // What sets a version apart is what somebody chooses by; the name of its file only when there is nothing.
    let called = [&f.edition, &f.label].into_iter().filter(|w| !w.is_empty()).cloned().collect::<Vec<_>>().join(" ");
    o.put("Name", if called.is_empty() { name.rsplit_once('.').map_or(name, |x| x.0).to_string() } else { called })
        .word("LectusEdition", &f.edition)
        .word("LectusFolder", i.folder_of(f))
        .put("ETag", format!("{:x}{:x}", f.changed, f.size));
    let long = if f.inside.ms == 0 { super::item::ticks(i) } else { f.ms().min(1 << 40) as i64 * 10_000 };
    o.some("RunTimeTicks", Some(long).filter(|t| *t > 0));
    o.some("LectusParts", super::parts::tell(f));
    o.some("Bitrate", Some(f.inside.bitrate.min(MOST)).filter(|b| *b > 0));
    for k in [
        "IsRemote",
        "ReadAtNativeFramerate",
        "IgnoreDts",
        "IgnoreIndex",
        "GenPtsInput",
        "IsInfiniteStream",
        "UseMostCompatibleTranscodingProfile",
        "RequiresOpening",
        "RequiresClosing",
        "RequiresLooping",
    ] {
        o.put(k, false);
    }
    o.put("SupportsDirectPlay", true).put("SupportsDirectStream", true).put("SupportsTranscoding", false).put("SupportsProbing", true).put("TranscodingSubProtocol", "http");
    if super::item::media(i) == "Video" {
        o.put("VideoType", "VideoFile");
    }
    o.put("HasSegments", !f.marks.is_empty()).put("Formats", json!([])).put("RequiredHttpHeaders", json!({}));
    o.put("MediaStreams", streams(i, f));
    let fonts = f.inside.of(What::Attachment).map(|s| json!({"Codec": s.codec, "Index": s.index, "FileName": s.title}));
    o.put("MediaAttachments", fonts.collect::<Vec<_>>());
    o.some("DefaultAudioStreamIndex", sounds.iter().find(|s| s.default).or(sounds.first()).map(|s| s.index));
    o.done()
}

/// Everything that can be chosen: picture, sounds and subtitles in the file, and those beside it.
pub fn streams(i: &Item, f: &File) -> Vec<Value> {
    let mut l: Vec<Value> = f.inside.streams.iter().filter_map(stream).collect();
    for (b, n) in f.beside.iter().zip(beside_from(f)..) {
        l.push(beside(i, f, b, n));
    }
    l
}

/// The names that apps know.
fn codec(c: &str) -> &str {
    match c {
        "hdmv_pgs_subtitle" => "PGSSUB",
        "dvd_subtitle" => "DVDSUB",
        "dvb_subtitle" => "DVBSUB",
        "srt" => "subrip",
        "vtt" => "webvtt",
        c => c,
    }
}
fn is_text(c: &str) -> bool {
    !matches!(codec(c), "PGSSUB" | "DVDSUB" | "DVBSUB" | "xsub")
}
/// "English, AC3 5.1": what a person reads.
fn title(parts: &[&str]) -> String {
    let t = parts.iter().filter(|p| !p.is_empty()).copied().collect::<Vec<_>>().join(" ");
    if t.is_empty() { "Unknown".into() } else { t }
}

fn stream(s: &Stream) -> Option<Value> {
    let kind = match s.what {
        What::Video => "Video",
        What::Audio => "Audio",
        What::Subtitle => "Subtitle",
        What::Picture | What::Attachment => return None,
    };
    let mut o = Made::default();
    base(&mut o, kind, s.index, &s.codec, false);
    o.word("CodecTag", &s.tag).word("Language", &s.language).word("Title", &s.title).word("Profile", &s.profile);
    o.put("IsDefault", s.default).put("IsForced", s.forced).put("IsHearingImpaired", s.sounds).put("IsInterlaced", s.interlaced);
    o.some("BitRate", Some(s.bitrate.min(MOST)).filter(|b| *b > 0));
    let up = codec(&s.codec).to_uppercase();
    match s.what {
        What::Video => {
            let (range, sort) = match (s.range, s.dolby) {
                (Range::Sdr, _) => ("SDR", "SDR"),
                (Range::Hdr10, _) => ("HDR", "HDR10"),
                (Range::Plus, _) => ("HDR", "HDR10Plus"),
                (Range::Hlg, _) => ("HDR", "HLG"),
                (Range::Dolby, 7) => ("HDR", "DOVIWithEL"),
                (Range::Dolby, 8) => ("HDR", "DOVIWithHDR10"),
                (Range::Dolby, _) => ("HDR", "DOVI"),
            };
            o.put("VideoRange", range).put("VideoRangeType", sort).put("Width", s.wide).put("Height", s.high).put("Level", s.level).put("IsAVC", s.codec == "h264");
            o.some("BitDepth", Some(s.bits).filter(|b| *b > 0)).word("PixelFormat", &s.points).put("IsAnamorphic", s.shape > 0. && (s.shape - 1.).abs() > 0.01);
            for k in ["AverageFrameRate", "RealFrameRate", "ReferenceFrameRate"] {
                o.some(k, Some(s.fps).filter(|f| *f > 0. && f.is_finite()));
            }
            if s.wide > 0 && s.high > 0 {
                o.put("AspectRatio", format!("{:.2}:1", s.wide as f32 * if s.shape > 0. { s.shape } else { 1. } / s.high as f32));
            }
            if s.turn > 0 {
                o.put("Rotation", s.turn);
            }
            o.put("DisplayTitle", title(&[&s.title, &format!("{}p", s.high), &up, if range == "HDR" { "HDR" } else { "" }]));
        }
        What::Audio => {
            o.put("Channels", s.channels).some("SampleRate", Some(s.rate).filter(|r| *r > 0)).word("ChannelLayout", &s.layout);
            o.put(
                "AudioSpatialFormat",
                if s.profile.contains("Atmos") {
                    "DolbyAtmos"
                } else if s.profile.contains("DTS:X") {
                    "DTSX"
                } else {
                    "None"
                },
            );
            o.put("DisplayTitle", title(&[&s.title, &s.language.to_uppercase(), &up, &s.layout]));
        }
        _ => drop(o.put("DisplayTitle", title(&[&s.title, &s.language.to_uppercase(), &up])).put("DeliveryMethod", "Embed")),
    }
    Some(o.done())
}
fn base(o: &mut Made, kind: &str, n: u32, c: &str, outside: bool) {
    let words = kind == "Subtitle" && is_text(c);
    o.put("Codec", codec(c)).put("Type", kind).put("Index", n).put("IsExternal", outside).put("IsTextSubtitleStream", words).put("SupportsExternalStream", words);
    o.put("VideoRange", "Unknown").put("VideoRangeType", "Unknown").put("AudioSpatialFormat", "None").put("IsOriginal", false).put("IsInterlaced", false);
}
fn beside(i: &Item, f: &File, b: &Beside, n: u32) -> Value {
    let mut o = Made::default();
    base(&mut o, if b.sound { "Audio" } else { "Subtitle" }, n, &b.codec, true);
    o.word("Language", &b.language).word("Title", &b.title).put("IsDefault", b.default).put("IsForced", b.forced).put("IsHearingImpaired", b.sounds);
    o.put("DisplayTitle", title(&[&b.title, &b.language.to_uppercase(), &codec(&b.codec).to_uppercase()])).put("Path", b.way.rsplit('/').next().unwrap_or(""));
    if !b.sound {
        o.put("DeliveryMethod", "External").put("IsExternalUrl", false);
        o.put("DeliveryUrl", format!("/Videos/{}/{}/Subtitles/{n}/0/Stream.{}", i.id, f.id, end_of(&b.way)));
    }
    o.done()
}
