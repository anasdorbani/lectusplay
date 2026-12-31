//! Looks into a file.

use crate::tools::{command, input, run};
use crate::{Chapter, Inside, Range, Stream, Tools, What};
use serde_json::Value;
use std::path::Path;
use std::time::Duration;

const LIMIT: Duration = Duration::from_secs(40);

/// Never hangs: a file that takes too long is one that cannot be read.
pub fn probe(t: &Tools, path: &Path) -> Result<Inside, String> {
    if !crate::net::there(path) {
        return Err("The file is not there.".into());
    }
    let mut i = match &t.ffprobe {
        Some(p) => {
            let mut c = command(p, false);
            c.args(["-hide_banner", "-v", "error", "-print_format", "json", "-show_format", "-show_streams", "-show_chapters"]).args(input(path));
            let o = run(&mut c, LIMIT, 32 << 20, &|| false)?;
            read(&serde_json::from_slice(&o.out).map_err(|_| "ffprobe gave a strange answer.")?)
        }
        None => {
            let mut c = command(&t.ffmpeg, false);
            c.args(["-hide_banner", "-nostdin"]).args(input(path));
            // Without anything to make it ends with an error, after it said what is in the file.
            let mut held = crate::tools::begin(&mut c)?;
            let err = held.0.stderr.take().map(crate::tools::complaints).ok_or("ffmpeg does not start.")?;
            words(&err.recv_timeout(LIMIT).map_err(|_| "It takes too long.")?)
        }
    };
    if i.streams.is_empty() {
        return Err("There is nothing in it to play.".into());
    }
    if i.container == "matroska" && webm(path) {
        i.container = "webm".into();
    }
    if i.bitrate == 0 && i.ms > 0 {
        i.bitrate = path.metadata().map_or(0, |m| (m.len() as u128 * 8000 / i.ms as u128) as u64);
    }
    Ok(i)
}

/// ffmpeg has one word for both.
fn webm(path: &Path) -> bool {
    use std::io::Read;
    let mut b = vec![];
    crate::net::open(path).and_then(|f| f.take(128).read_to_end(&mut b)).is_ok() && b.windows(4).any(|w| w == b"webm")
}

fn first(s: &str) -> String {
    match s.split(',').next().unwrap_or("") {
        "mov" => "mp4".into(),
        x => x.into(),
    }
}

fn text(v: &Value, k: &str) -> String {
    match &v[k] {
        Value::String(s) => s.trim().chars().take(2000).collect(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}
fn number(v: &Value, k: &str) -> f64 {
    text(v, k).parse::<f64>().ok().filter(|x| x.is_finite()).unwrap_or(0.)
}
fn part(s: &str) -> f32 {
    let (a, b) = s.split_once([':', '/']).unwrap_or((s, "1"));
    let (a, b) = (a.parse::<f32>().unwrap_or(0.), b.parse::<f32>().unwrap_or(0.));
    if a > 0. && b > 0. { a / b } else { 0. }
}
/// Tags have names in all kinds of letters.
fn tag(v: &Value, names: &[&str]) -> String {
    let Some(m) = v["tags"].as_object() else { return String::new() };
    names.iter().find_map(|n| m.iter().find(|(k, _)| k.eq_ignore_ascii_case(n)).map(|(_, x)| x.as_str().unwrap_or("").trim().to_string())).unwrap_or_default()
}
/// "00:01:02.5" in seconds.
fn clock(s: &str) -> f64 {
    s.split(':').try_fold(0., |a, x| x.trim().parse::<f64>().ok().map(|x| a * 60. + x)).unwrap_or(0.)
}

fn read(v: &Value) -> Inside {
    let f = &v["format"];
    let mut i = Inside { container: first(&text(f, "format_name")), ms: (number(f, "duration") * 1000.).round().max(0.) as u64, bitrate: number(f, "bit_rate") as u64, ..Inside::default() };
    i.streams = v["streams"].as_array().map(|l| l.iter().filter_map(stream).collect()).unwrap_or_default();
    i.chapters = v["chapters"].as_array().map(|l| l.iter().map(|c| Chapter { ms: (number(c, "start_time") * 1000.).max(0.) as u64, name: tag(c, &["title"]) }).collect()).unwrap_or_default();
    i.tags = f["tags"].as_object().map(|m| m.iter().filter_map(|(k, x)| Some((k.to_lowercase(), x.as_str()?.trim().to_string()))).collect()).unwrap_or_default();
    if i.ms == 0 {
        i.ms = v["streams"].as_array().into_iter().flatten().map(|s| (clock(&tag(s, &["DURATION"])).max(number(s, "duration")) * 1000.) as u64).max().unwrap_or(0);
    }
    i
}

fn stream(v: &Value) -> Option<Stream> {
    let d = &v["disposition"];
    let is = |k: &str| d[k].as_i64() == Some(1);
    let what = match v["codec_type"].as_str()? {
        "video" if is("attached_pic") || is("still_image") => What::Picture,
        "video" => What::Video,
        "audio" => What::Audio,
        "subtitle" => What::Subtitle,
        "attachment" => What::Attachment,
        _ => return None,
    };
    let title = tag(v, &["title", "handler_name"]);
    let title = if ["VideoHandler", "SoundHandler", "SubtitleHandler", "Core Media Audio", "Core Media Video", "GPAC ISO Video Handler", "GPAC ISO Audio Handler"].contains(&title.as_str()) {
        String::new()
    } else {
        title
    };
    let low = title.to_lowercase();
    let language = tag(v, &["language"]).to_lowercase();
    let mut s = Stream {
        index: v["index"].as_u64()? as u32,
        what,
        codec: text(v, "codec_name"),
        profile: text(v, "profile"),
        level: number(v, "level") as i32,
        language: if language.len() == 3 && language != "und" { language } else { String::new() },
        bitrate: [number(v, "bit_rate"), tag(v, &["BPS", "BPS-eng"]).parse().unwrap_or(0.)].into_iter().find(|x| *x > 0.).unwrap_or(0.) as u64,
        default: is("default"),
        forced: is("forced") || (what == What::Subtitle && low.contains("forced")),
        sounds: is("hearing_impaired") || (what == What::Subtitle && (low.contains("sdh") || low.contains("hearing imp"))),
        comment: is("comment") || is("visual_impaired") || low.contains("commentary"),
        title,
        ..Stream::default()
    };
    if s.profile == "unknown" {
        s.profile.clear();
    }
    match what {
        What::Video | What::Picture => seen(&mut s, v),
        What::Audio => {
            s.channels = number(v, "channels") as u8;
            s.rate = number(v, "sample_rate") as u32;
            s.layout = text(v, "channel_layout");
        }
        // The size of the screen that pictures of words were made for.
        What::Subtitle => (s.wide, s.high) = (number(v, "width") as u32, number(v, "height") as u32),
        What::Attachment => s.title = tag(v, &["filename"]),
    }
    Some(s)
}

fn seen(s: &mut Stream, v: &Value) {
    s.wide = number(v, "width") as u32;
    s.high = number(v, "height") as u32;
    let (mean, most) = (part(&text(v, "avg_frame_rate")), part(&text(v, "r_frame_rate")));
    s.fps = if mean > 0. && mean < 1000. { mean } else { most.min(1000.) };
    s.points = text(v, "pix_fmt");
    s.bits = depth(&s.points, number(v, "bits_per_raw_sample") as u8);
    s.interlaced = matches!(text(v, "field_order").as_str(), "tt" | "bb" | "tb" | "bt");
    s.shape = match part(&text(v, "sample_aspect_ratio")) {
        x if x > 0. => x,
        _ => 1.,
    };
    s.tag = Some(text(v, "codec_tag_string")).filter(|t| !t.starts_with('[')).unwrap_or_default();
    s.range = range(&text(v, "color_transfer"));
    for d in v["side_data_list"].as_array().into_iter().flatten() {
        match d["side_data_type"].as_str().unwrap_or("") {
            "DOVI configuration record" => {
                s.dolby = number(d, "dv_profile") as u8;
                // 9 and 10 with a plain picture below are left as what is below.
                if matches!(s.dolby, 4..=8) || (s.dolby == 10 && number(d, "dv_bl_signal_compatibility_id") as u8 != 2) {
                    s.range = Range::Dolby;
                } else {
                    s.dolby = 0;
                }
            }
            "HDR Dynamic Metadata SMPTE2094-40 (HDR10+)" if s.range == Range::Hdr10 => s.range = Range::Plus,
            // It is counted the other way round there.
            "Display Matrix" => s.turn = ((360 - (number(d, "rotation") as i32).rem_euclid(360)) % 360) as u16,
            _ => {}
        }
    }
    s.turn = s.turn / 90 * 90;
}

fn range(transfer: &str) -> Range {
    match transfer {
        "smpte2084" => Range::Hdr10,
        "arib-std-b67" => Range::Hlg,
        _ => Range::Sdr,
    }
}
fn depth(points: &str, said: u8) -> u8 {
    for (x, n) in [("p10", 10), ("p12", 12), ("p010", 10), ("p14", 14), ("p16", 16)] {
        if points.contains(x) {
            return n;
        }
    }
    if points.is_empty() && said > 0 { said } else { 8 }
}

/// The same from what ffmpeg says to people, for when there is no ffprobe. It says less: no marks for bad hearing, no level.
fn words(s: &str) -> Inside {
    let mut i = Inside::default();
    let mut last_is_chapter = false;
    for l in s.lines() {
        let l = l.trim();
        if let Some(r) = l.strip_prefix("Input #0, ") {
            i.container = first(r);
        } else if let Some(r) = l.strip_prefix("Duration: ") {
            i.ms = (clock(r.split(',').next().unwrap_or("")) * 1000.).round() as u64;
            i.bitrate = r.split("bitrate: ").nth(1).and_then(|b| b.split(' ').next()?.parse::<u64>().ok()).unwrap_or(0) * 1000;
        } else if let Some(r) = l.strip_prefix("Chapter #").and_then(|r| r.split("start ").nth(1)) {
            i.chapters.push(Chapter { ms: (r.split(',').next().and_then(|x| x.parse::<f64>().ok()).unwrap_or(0.) * 1000.).max(0.) as u64, name: String::new() });
            last_is_chapter = true;
        } else if let Some(r) = l.strip_prefix("Stream #0:") {
            last_is_chapter = false;
            i.streams.extend(line(r));
        } else if let Some((k, x)) = l.split_once(':') {
            let (k, x) = (k.trim(), x.trim());
            match i.streams.last_mut() {
                _ if last_is_chapter && k == "title" => i.chapters.last_mut().map(|c| c.name = x.into()).unwrap_or(()),
                Some(s) if k == "title" => s.title = x.into(),
                Some(s) if k == "filename" && s.what == What::Attachment => s.title = x.into(),
                Some(s) if k == "displaymatrix" => {
                    s.turn = x.split("rotation of ").nth(1).and_then(|r| r.split(' ').next()?.parse::<f32>().ok()).map_or(0, |r| ((360 - (r as i32).rem_euclid(360)) % 360 / 90 * 90) as u16)
                }
                None if !k.is_empty() && !k.contains(' ') && i.container.is_empty().eq(&false) && k != "Metadata" => i.tags.push((k.to_lowercase(), x.into())),
                _ => {}
            }
        }
    }
    i
}

/// `1[0x2](eng): Audio: ac3 (AC-3 / 0x332D4341), 48000 Hz, 5.1(side), fltp, 640 kb/s (default)`
fn line(r: &str) -> Option<Stream> {
    let index = r.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()?;
    let (head, rest) = r.split_once(": ")?;
    let language = head.rsplit_once('(').map(|x| x.1.trim_end_matches(')').to_lowercase()).filter(|l| l.len() == 3 && l != "und").unwrap_or_default();
    let (kind, rest) = rest.split_once(": ")?;
    let is = |x: &str| rest.contains(x);
    let what = match kind {
        "Video" if is("(attached pic)") => What::Picture,
        "Video" => What::Video,
        "Audio" => What::Audio,
        "Subtitle" => What::Subtitle,
        "Attachment" => What::Attachment,
        _ => return None,
    };
    // A comma inside of brackets does not part anything.
    let (mut parts, mut deep) = (vec![String::new()], 0);
    for c in rest.chars() {
        match c {
            '(' | '[' => deep += 1,
            ')' | ']' => deep -= 1,
            _ => {}
        }
        if c == ',' && deep == 0 { parts.push(String::new()) } else { parts.last_mut()?.push(c) }
    }
    let first = parts[0].trim();
    let codec = first.split(' ').next()?.to_string();
    let profile = first.split_once('(').map(|x| x.1.split(')').next().unwrap_or("").to_string()).filter(|p| !p.contains('/')).unwrap_or_default();
    let mut s = Stream {
        index,
        what,
        codec,
        profile,
        language,
        default: is("(default)"),
        forced: is("(forced)"),
        sounds: is("(hearing impaired)"),
        comment: is("(comment)") || is("(visual impaired)"),
        shape: 1.,
        ..Stream::default()
    };
    if first.contains(" / 0x") {
        s.tag = first.rsplit_once('(').map(|x| x.1.split(' ').next().unwrap_or("").to_string()).filter(|t| !t.starts_with('[')).unwrap_or_default();
    }
    for p in parts.iter().skip(1).map(|p| p.trim()) {
        let head = p.split(' ').next().unwrap_or("");
        if let Some(n) = p.find(" kb/s").and_then(|e| p[..e].parse::<u64>().ok()) {
            s.bitrate = n * 1000;
        } else if let Some(n) = p.strip_suffix(" Hz").and_then(|x| x.parse().ok()) {
            s.rate = n;
        } else if let Some(n) = p.strip_suffix(" fps").and_then(|x| x.parse().ok()) {
            s.fps = n;
        } else if let Some((w, h)) = head.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))) {
            (s.wide, s.high) = (w, h);
            s.shape = p.split("SAR ").nth(1).map(|x| part(x.split(' ').next().unwrap_or(""))).filter(|x| *x > 0.).unwrap_or(1.);
        } else if what == What::Video && s.points.is_empty() && (head.starts_with("yuv") || head.starts_with("p0") || head.starts_with("nv") || head.starts_with("gb")) {
            s.points = head.split('(').next().unwrap_or("").into();
            s.bits = depth(&s.points, 0);
            s.range = if p.contains("smpte2084") {
                Range::Hdr10
            } else if p.contains("arib-std-b67") {
                Range::Hlg
            } else {
                Range::Sdr
            };
            s.interlaced = p.contains("top first") || p.contains("bottom first") || p.contains("top coded") || p.contains("bottom coded");
        } else if what == What::Audio && s.channels == 0 && s.rate > 0 {
            s.layout = head.into();
            s.channels = match head.split('(').next().unwrap_or("") {
                "mono" => 1,
                "stereo" | "downmix" => 2,
                x if x.contains('.') => x.split('.').filter_map(|n| n.parse::<u8>().ok()).sum(),
                x => x.parse().unwrap_or(2),
            };
        }
    }
    Some(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_ffmpeg_says() {
        let i = words(
            "Input #0, matroska,webm, from 'file:x.mkv':\n  Metadata:\n    title           : A film\n  Duration: 01:02:03.50, start: 0.000000, bitrate: 6589 kb/s\n  Chapters:\n    Chapter #0:0: start 0.000000, end 5.000000\n      Metadata:\n        title           : One\n  Stream #0:0(eng): Video: hevc (Main 10), yuv420p10le(tv, bt2020nc/bt2020/smpte2084), 3840x1600 [SAR 1:1 DAR 12:5], 23.98 fps, 23.98 tbr, 1k tbn (default)\n    Side data:\n      Mastering Display Metadata, has_primaries:1\n  Stream #0:1(fre): Audio: dts (dca) (DTS-HD MA), 48000 Hz, 5.1(side), s32p (24 bit), 1509 kb/s (default)\n    Metadata:\n      title           : Around: loud\n  Stream #0:2: Subtitle: subrip (srt) (forced)\n",
        );
        assert_eq!((i.container.as_str(), i.ms, i.bitrate, i.streams.len()), ("matroska", 3_723_500, 6_589_000, 3));
        assert_eq!(i.chapters, [Chapter { ms: 0, name: "One".into() }]);
        let (v, a, s) = (&i.streams[0], &i.streams[1], &i.streams[2]);
        assert_eq!((v.codec.as_str(), v.wide, v.high, v.bits, v.range, v.default), ("hevc", 3840, 1600, 10, Range::Hdr10, true));
        assert_eq!((a.channels, a.rate, a.language.as_str(), a.title.as_str(), a.bitrate), (6, 48000, "fre", "Around: loud", 1_509_000));
        assert!(s.forced && s.what == What::Subtitle);
        assert!(words("").streams.is_empty() && words("Stream #0:\nStream #0:x: Video: \nDuration: x\n").streams.is_empty());
    }
}
