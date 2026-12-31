//! What the first lines of an mp4, an mkv or a webm say of it, read here itself: for a computer without any ffmpeg, where films that a device plays as they are still play. It is less than ffmpeg knows: no chapters, no Dolby Vision, and HDR only where the file says so and not just the picture. That lets a device try more, which is right where nothing can be made for it.

use crate::keys::{Ebml, all, find, moov, n32, n64, parts, whole};
use crate::{Inside, Range, Stream, What, net};
use std::io::{BufReader, Seek, SeekFrom};
use std::path::Path;

/// The tag of what was read this way: once there is an ffmpeg, it reads the file again.
const MARK: &str = "lectusplay-header";
const MOST: usize = 200;

pub fn only_glanced(i: &Inside) -> bool {
    i.tags.iter().any(|t| t.0 == MARK)
}

/// None: it is another kind of file, or a broken one.
pub fn glance(path: &Path) -> Option<Inside> {
    let end = path.extension()?.to_str()?.to_ascii_lowercase();
    let mut i = match end.as_str() {
        "mkv" | "webm" | "mka" => ebml(path),
        "mp4" | "m4v" | "mov" => boxes(path),
        _ => None,
    }?;
    if !i.streams.iter().any(|s| matches!(s.what, What::Video | What::Audio)) {
        return None;
    }
    if i.ms > 0 {
        i.bitrate = path.metadata().map_or(0, |m| (m.len() as u128 * 8000 / i.ms as u128) as u64);
    }
    i.tags.push((MARK.into(), String::new()));
    Some(i)
}

fn plain(index: usize, what: What) -> Stream {
    Stream { index: index as u32, what, shape: 1., ..Stream::default() }
}
/// 16 and 18 are what HDR10 and HLG are called everywhere.
fn range(transfer: u64) -> Range {
    match transfer {
        16 => Range::Hdr10,
        18 => Range::Hlg,
        _ => Range::Sdr,
    }
}

/// Names and numbers as ffmpeg has them, out of what stands before the first picture.
fn form(s: &mut Stream, b: &[u8]) {
    let at = |n: usize| b.get(n).copied().unwrap_or(0);
    (s.bits, s.points) = (8, "yuv420p".into());
    let profile = match s.codec.as_str() {
        "h264" if b.len() > 3 => {
            s.level = at(3) as i32;
            match at(1) {
                66 if at(2) & 0x40 != 0 => "Constrained Baseline",
                66 => "Baseline",
                77 => "Main",
                100 => "High",
                110 => "High 10",
                122 => "High 4:2:2",
                244 => "High 4:4:4 Predictive",
                _ => "",
            }
        }
        "hevc" if b.len() > 12 => {
            s.level = at(12) as i32;
            match at(1) & 0x1f {
                1 => "Main",
                2 => "Main 10",
                4 => "Rext",
                _ => "",
            }
        }
        "av1" if b.len() > 3 => {
            s.level = (at(1) & 0x1f) as i32;
            if at(2) & 0x40 != 0 {
                s.bits = 10;
            }
            ["Main", "High", "Professional"].get((at(1) >> 5) as usize).copied().unwrap_or("")
        }
        "vp9" => "Profile 0",
        _ => "",
    };
    if profile.ends_with("10") {
        s.bits = 10;
    }
    if s.bits == 10 {
        s.points = "yuv420p10le".into();
    }
    if profile.contains("4:2:2") || profile.contains("4:4:4") {
        s.points = "yuv422p".into();
    }
    s.profile = profile.into();
}

// ---- Matroska

fn ebml(path: &Path) -> Option<Inside> {
    let mut e = Ebml { r: BufReader::new(net::open(path).ok()?) };
    let (id, at, long) = e.head()?;
    if id != 0x1A45_DFA3 || long > 4096 {
        return None;
    }
    let webm = parts(&e.inside(long)?).iter().any(|p| p.0 == 0x4282 && p.1.starts_with(b"webm"));
    e.r.seek(SeekFrom::Start(at + long)).ok()?;
    if e.head()?.0 != 0x1853_8067 {
        return None;
    }
    let mut i = Inside { container: if webm { "webm" } else { "matroska" }.into(), ..Inside::default() };
    for _ in 0..64 {
        let Some((id, at, long)) = e.head() else { break };
        match id {
            0x1549_A966 => {
                let b = e.inside(long)?;
                let p = parts(&b);
                let get = |id| p.iter().find(|x| x.0 == id).map(|x| x.1);
                let long = get(0x4489).map_or(0., float) * get(0x2A_D7B1).map_or(1_000_000, whole) as f64 / 1e6;
                i.ms = if long.is_finite() && long > 0. { long.round() as u64 } else { 0 };
            }
            0x1654_AE6B => i.streams = parts(&e.inside(long)?).iter().filter(|p| p.0 == 0xAE).take(MOST).enumerate().filter_map(|(n, p)| track(n, p.1)).collect(),
            // The film itself begins.
            0x1F43_B675 => break,
            _ => {}
        }
        if long == u64::MAX || e.r.seek(SeekFrom::Start(at.checked_add(long)?)).is_err() {
            break;
        }
    }
    Some(i)
}
fn float(b: &[u8]) -> f64 {
    match b.len() {
        4 => b.try_into().map_or(0., |x| f32::from_be_bytes(x) as f64),
        8 => b.try_into().map_or(0., f64::from_be_bytes),
        _ => 0.,
    }
}
fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).trim_end_matches('\0').trim().chars().take(200).collect()
}

fn track(n: usize, b: &[u8]) -> Option<Stream> {
    let p = parts(b);
    let get = |id| p.iter().find(|x| x.0 == id).map(|x| x.1);
    let yes = |id, or| get(id).map_or(or, |b| whole(b) == 1);
    let mut s = plain(
        n,
        match whole(get(0x83)?) {
            1 => What::Video,
            2 => What::Audio,
            17 => What::Subtitle,
            _ => return None,
        },
    );
    let name = text(get(0x86)?);
    s.codec = match name.as_str() {
        "V_MPEG4/ISO/AVC" => "h264",
        "V_MPEGH/ISO/HEVC" => "hevc",
        "V_MPEG2" => "mpeg2video",
        "V_MPEG4/ISO/ASP" => "mpeg4",
        "A_MPEG/L3" => "mp3",
        "A_MPEG/L2" => "mp2",
        "S_TEXT/UTF8" => "subrip",
        "S_TEXT/ASS" | "S_TEXT/SSA" => "ass",
        "S_TEXT/WEBVTT" | "D_WEBVTT/SUBTITLES" => "webvtt",
        "S_HDMV/PGS" => "hdmv_pgs_subtitle",
        "S_VOBSUB" => "dvd_subtitle",
        "S_DVBSUB" => "dvb_subtitle",
        a if a.starts_with("A_AAC") => "aac",
        a if a.starts_with("A_DTS") => "dts",
        a if a.starts_with("A_PCM") => "pcm_s16le",
        // V_VP9, V_AV1, A_OPUS, A_AC3, ...
        a => a.split_once('_').map_or("", |x| x.1),
    }
    .to_lowercase();
    s.title = get(0x536E).map(text).unwrap_or_default();
    s.language = get(0x22_B59C).map_or("eng".into(), text);
    if s.language.len() != 3 || s.language == "und" {
        s.language.clear();
    }
    (s.default, s.forced, s.sounds, s.comment) = (yes(0x88, true), yes(0x55AA, false), yes(0x55AB, false), yes(0x55AF, false));
    if let Some(v) = get(0xE0) {
        let v = parts(v);
        let of = |id| v.iter().find(|x| x.0 == id).map(|x| x.1);
        form(&mut s, get(0x63A2).unwrap_or(&[]));
        (s.wide, s.high, s.interlaced) = (of(0xB0).map_or(0, whole) as u32, of(0xBA).map_or(0, whole) as u32, of(0x9A).map(whole) == Some(1));
        if let Some(c) = of(0x55B0) {
            s.range = parts(c).iter().find(|x| x.0 == 0x55BA).map_or(Range::Sdr, |x| range(whole(x.1)));
        }
        // How long each picture stays, in billionths of a second.
        s.fps = get(0x23_E383).map(whole).filter(|x| *x > 0).map_or(0., |x| 1e9 / x as f32);
    }
    if let Some(a) = get(0xE1) {
        let a = parts(a);
        let of = |id| a.iter().find(|x| x.0 == id).map(|x| x.1);
        (s.channels, s.rate) = (of(0x9F).map_or(1, whole).min(64) as u8, of(0xB5).map_or(8000., float) as u32);
    }
    Some(s)
}

// ---- mp4

fn boxes(path: &Path) -> Option<Inside> {
    let b = moov(path)?;
    // How many ticks a second has, and how many it is long.
    let long = |h: &[u8]| if h.first()? == &1 { Some((n32(h, 20)?, n64(h, 24)?)) } else { Some((n32(h, 12)?, n32(h, 16)?)) };
    let ms = |(scale, ticks): (i64, i64)| if scale > 0 && ticks > 0 && ticks != 0xffff_ffff { (ticks as i128 * 1000 / scale as i128) as u64 } else { 0 };
    let streams = all(&b, b"trak").into_iter().take(MOST).enumerate().filter_map(|(n, t)| {
        let m = find(t, &[b"mdia"])?;
        let mut s = plain(
            n,
            match find(m, &[b"hdlr"])?.get(8..12)? {
                b"vide" => What::Video,
                b"soun" => What::Audio,
                b"sbtl" | b"subt" | b"text" => What::Subtitle,
                _ => return None,
            },
        );
        let head = find(m, &[b"mdhd"])?;
        let l = n32(head, if head.first()? == &1 { 32 } else { 20 })? as u32 >> 16;
        // Three letters of five bits each.
        s.language = [10, 5, 0].iter().map(|x| ((l >> x & 31) as u8 + 0x60) as char).collect();
        if s.language == "und" || !s.language.chars().all(|c| c.is_ascii_lowercase()) {
            s.language.clear();
        }
        s.default = find(t, &[b"tkhd"]).and_then(|h| h.get(3)).is_some_and(|f| f & 1 == 1);
        let d = find(m, &[b"minf", b"stbl", b"stsd"])?;
        let name = d.get(12..16)?;
        let one = d.get(16..)?;
        s.tag = text(name);
        s.codec = match name {
            b"avc1" | b"avc3" => "h264",
            b"hvc1" | b"hev1" | b"dvh1" | b"dvhe" => "hevc",
            b"av01" => "av1",
            b"vp08" => "vp8",
            b"vp09" => "vp9",
            b"mp4v" => "mpeg4",
            b"mp4a" => "aac",
            b"ac-3" => "ac3",
            b"ec-3" => "eac3",
            b".mp3" => "mp3",
            b"Opus" => "opus",
            b"fLaC" => "flac",
            b"alac" => "alac",
            b"tx3g" | b"text" => "mov_text",
            b"wvtt" => "webvtt",
            _ => return Some(s),
        }
        .into();
        let half = |at: usize| one.get(at..at + 2).map_or(0, whole) as u32;
        match s.what {
            What::Video => {
                (s.wide, s.high) = (half(24), half(26));
                let more = one.get(78..).unwrap_or(&[]);
                let set = [b"avcC", b"hvcC", b"av1C"].iter().find_map(|n| find(more, &[n])).unwrap_or(&[]);
                form(&mut s, set);
                s.range = find(more, &[b"colr"]).filter(|c| c.starts_with(b"nclx")).and_then(|c| c.get(6..8)).map_or(Range::Sdr, |t| range(whole(t)));
                let all = find(m, &[b"minf", b"stbl", b"stsz"]).and_then(|z| n32(z, 8)).unwrap_or(0);
                let ms = long(head).map_or(0, ms);
                s.fps = if ms > 0 { all as f32 * 1000. / ms as f32 } else { 0. };
            }
            What::Audio => {
                (s.channels, s.rate) = (half(16).min(64) as u8, half(24));
                // mp4a is AAC but for these words in it.
                let deep = one.windows(4).position(|w| w == b"esds").and_then(|p| one.get(p + 8..)).unwrap_or(&[]);
                if deep.windows(2).take(24).any(|w| matches!(w, [0x69 | 0x6b, 0x15])) {
                    s.codec = "mp3".into();
                }
            }
            _ => {}
        }
        Some(s)
    });
    let streams = streams.collect();
    Some(Inside { container: "mp4".into(), ms: find(&b, &[b"mvhd"]).and_then(long).map_or(0, ms), streams, ..Inside::default() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{find_tools, probe};
    use std::process::Command;

    /// What it says is what ffprobe says of the same file, and strange files are none.
    #[test]
    fn as_ffmpeg_reads_it() {
        let t = find_tools(Path::new("")).expect("ffmpeg is needed for this test");
        let d = std::env::temp_dir().join(format!("glance-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("a.srt"), "1\n00:00:01,000 --> 00:00:02,000\nOne.\n").unwrap();
        for (name, how) in [
            ("a.mp4", "-c:v libx264 -c:a aac -c:s mov_text -movflags +faststart"),
            ("b.mp4", "-c:v libx265 -x265-params log-level=error -tag:v hvc1 -pix_fmt yuv420p10le -color_trc smpte2084 -movflags +write_colr -c:a ac3 -c:s mov_text"),
            ("c.mkv", "-c:v libx264 -profile:v main -c:a libmp3lame -c:s srt"),
            ("d.webm", "-c:v libvpx-vp9 -deadline realtime -c:a libopus -c:s webvtt"),
            ("e.mkv", "-c:v libx265 -x265-params log-level=error -pix_fmt yuv420p10le -color_trc arib-std-b67 -c:a ac3 -c:s ass"),
        ] {
            let to = d.join(name);
            let made = Command::new(&t.ffmpeg)
                .args("-v error -y -f lavfi -i testsrc2=s=320x180:r=25:d=3 -f lavfi -i sine=r=48000:d=3 -i".split(' '))
                .arg(d.join("a.srt"))
                .args("-map 0 -map 1 -map 2 -pix_fmt yuv420p -ac 2 -metadata:s:a:0 language=fre".split(' '))
                .args(how.split(' '))
                .arg(&to)
                .status();
            assert!(made.unwrap().success(), "{name}");
            let (own, real) = (glance(&to).unwrap_or_else(|| panic!("{name}")), probe(&t, &to).unwrap());
            assert!(only_glanced(&own) && !only_glanced(&real) && own.container == real.container && own.ms.abs_diff(real.ms) < 60, "{name}: {own:?}\n{real:?}");
            let say = |i: &Inside| {
                i.streams.iter().map(|s| (s.index, s.what, s.codec.clone(), s.profile.clone(), s.wide, s.high, s.channels, s.rate, s.bits, s.range, s.language.clone())).collect::<Vec<_>>()
            };
            let clean = |i: &Inside| say(i).into_iter().map(|s| if s.1 == What::Video { s } else { (s.0, s.1, s.2, String::new(), 0, 0, s.6, s.7, 0, Range::Sdr, s.10) }).collect::<Vec<_>>();
            assert_eq!(clean(&own), clean(&real), "{name}");
        }
        // Cut off, and turned around.
        for name in ["a.mp4", "c.mkv"] {
            let b = std::fs::read(d.join(name)).unwrap();
            let mut x = 7usize;
            for n in 0..400 {
                let mut b = b[..b.len().min(9000)].to_vec();
                for _ in 0..n % 9 {
                    x = x.wrapping_mul(1_103_515_245).wrapping_add(12345);
                    let at = (x >> 16) % b.len();
                    b[at] = (x >> 8) as u8;
                }
                b.truncate(b.len() - (n * 20) % b.len());
                let to = d.join("x").with_extension(&name[2..]);
                std::fs::write(&to, &b).unwrap();
                let _ = glance(&to);
            }
        }
        assert!(glance(&d.join("a.srt")).is_none() && glance(&d.join("none.mkv")).is_none());
        std::fs::remove_dir_all(d).unwrap();
    }
}
