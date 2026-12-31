//! Tries what this computer can really do: a chip may be there and Home may not use it, or it lacks what this film needs. Everything that fails becomes one sentence that says what to do.

use crate::tools::{Has, ffmpeg, input, run};
use crate::way::{Burn, Chain, Chip, Tone, Way, encode, soft_tone};
use crate::*;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;
use std::time::Duration;

/// What works on this computer, in plain words.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Report {
    pub version: String,
    /// What will be used: "qsv", "vaapi", "nvenc", "videotoolbox", "amf" or "software".
    pub hardware: String,
    pub ways: Vec<Tried>,
    /// What does not work and what to do about it. Empty: all is well.
    pub words: Vec<String>,
    /// The settings it was made with.
    pub asked: Hardware,
    pub device: String,
}

/// `what`: "decode hevc10", "encode h264", "tone map"; `with`: "vaapi", "vaapi opencl", "qsv", "software".
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tried {
    pub what: String,
    pub with: String,
    pub works: bool,
    /// How many times faster than it plays, for tone mapping and encoding.
    pub speed: f32,
    /// What ffmpeg said, for whoever wants to look closer.
    pub words: String,
}

const DEVICE: &str = "/dev/dri/renderD128";

/// Whether there is any sense in trying.
pub(crate) fn there(c: Chip, device: &str) -> bool {
    match c {
        Chip::Vaapi | Chip::Qsv if cfg!(target_os = "linux") => Path::new(if device.is_empty() { DEVICE } else { device }).exists(),
        Chip::Nvenc if cfg!(target_os = "linux") => ["/dev/nvidiactl", "/dev/dxg", "/dev/nvhost-ctrl"].iter().any(|p| Path::new(p).exists()),
        _ => true,
    }
}

/// The fastest first. OpenCL and Vulkan make their programs anew the first time, which can take half a minute.
pub(crate) fn tones(c: Chip, has: &Has) -> Vec<Tone> {
    let l: &[(Tone, &str)] = match c {
        Chip::Vaapi => &[(Tone::Chip, "tonemap_vaapi"), (Tone::OpenCl, "tonemap_opencl"), (Tone::Placebo, "libplacebo")],
        Chip::Qsv if cfg!(windows) => &[(Tone::Chip, "vpp_qsv"), (Tone::OpenCl, "tonemap_opencl")],
        Chip::Qsv => &[(Tone::Chip, "tonemap_vaapi"), (Tone::OpenCl, "tonemap_opencl")],
        Chip::Nvenc => &[(Tone::Chip, "tonemap_cuda")],
        Chip::VideoToolbox => &[(Tone::Chip, "tonemap_videotoolbox")],
        Chip::Software | Chip::Amf => &[],
    };
    l.iter().filter(|x| has.filter(x.1)).map(|x| x.0).collect()
}
pub(crate) fn tone_name(c: Chip, t: Tone) -> String {
    match t {
        Tone::Chip => c.name().into(),
        Tone::OpenCl => format!("{} opencl", c.name()),
        Tone::Placebo => format!("{} vulkan", c.name()),
        Tone::Software => "software".into(),
    }
}

const LIMIT: Duration = Duration::from_secs(25);

pub(crate) fn test(t: &Tools, has: &Has, set: &Settings, dir: &Path) -> Report {
    let mut r = Report { version: t.version.clone(), hardware: "software".into(), asked: set.hardware, device: set.device.clone(), ..Report::default() };
    let _ = fs::remove_dir_all(dir);
    if let Err(e) = fs::create_dir_all(dir) {
        r.words.push(files::no_room(&e));
        return r;
    }
    let said = |o: Result<tools::Out, String>| o.map(|_| ()).err().unwrap_or_default();
    // A second of a made picture in every kind that films have.
    let kinds: [(&str, &str, &str, &[&str]); 5] = [
        ("h264", "libx264", "yuv420p", &["-preset", "ultrafast"]),
        ("hevc", "libx265", "yuv420p", &["-preset", "ultrafast", "-x265-params", "log-level=error"]),
        (
            "hevc10",
            "libx265",
            "yuv420p10le",
            &[
                "-preset",
                "ultrafast",
                "-x265-params",
                "log-level=error:hdr10=1:colorprim=bt2020:transfer=smpte2084:colormatrix=bt2020nc:master-display=G(13250,34500)B(7500,3000)R(34000,16000)WP(15635,16450)L(10000000,50):max-cll=1000,400",
            ],
        ),
        ("av1", "libsvtav1", "yuv420p", &["-preset", "12"]),
        ("vp9", "libvpx-vp9", "yuv420p", &["-deadline", "realtime", "-cpu-used", "8"]),
    ];
    let mut films = vec![];
    for (name, encoder, points, more) in kinds {
        let to = dir.join(format!("{name}.mkv"));
        let mut c = ffmpeg(t, false);
        c.args(["-y", "-f", "lavfi", "-i", "testsrc2=s=1280x720:r=24:d=1", "-pix_fmt", points, "-c:v", encoder]).args(more);
        if name == "hevc10" {
            c.args(["-color_primaries", "bt2020", "-color_trc", "smpte2084", "-colorspace", "bt2020nc"]);
        }
        c.arg(&to).env("SVT_LOG", "1");
        if has.encoder(encoder) && run(&mut c, LIMIT, 1 << 20, &|| false).is_ok() {
            films.push((name, to));
        }
    }
    let film = |n: &str| films.iter().find(|f| f.0 == n).map(|f| f.1.clone());
    let picture = |codec: &str| Picture { codec: codec.into(), wide: 1280, high: 720, bits: 4_000_000, ..Picture::default() };
    let soft = has.encoder("libx264");
    r.ways.push(Tried { what: "encode h264".into(), with: "software".into(), works: soft, ..Tried::default() });
    if !soft {
        r.words.push("This ffmpeg cannot make H.264, so films are not converted without a graphics chip. Let Home get its own ffmpeg.".into());
    }
    if soft_tone(has) == "null" {
        r.ways.push(Tried { what: "tone map".into(), with: "software".into(), works: false, ..Tried::default() });
        if set.tone_map {
            r.words.push("This ffmpeg cannot turn HDR into normal colours, so such films look pale where they are converted. Let Home get its own ffmpeg.".into());
        }
    }

    let chips = Chip::all(set.hardware, has);
    let mut trouble = vec![];
    for chip in chips.iter().copied() {
        if !there(chip, &set.device) {
            trouble.push(missing(chip));
            continue;
        }
        let mut works = false;
        for codec in ["h264", "hevc"] {
            if !has.encoder(&chip.encoder(codec)) {
                continue;
            }
            let way = Way { chip, decode: false, tone: Tone::Software };
            let v = picture(codec);
            let from = Stream { wide: 1280, high: 720, bits: 8, shape: 1., ..Stream::default() };
            let mut c = ffmpeg(t, false);
            c.args(way.before(&set.device, 0)).args(["-f", "lavfi", "-i", "testsrc2=s=1280x720:r=24:d=2"]);
            c.args(["-filter_complex", &Chain { way, has, from: &from, to: &v, start: 0., burn: None::<Burn> }.words("0:0"), "-map", "[v]"]);
            c.args(encode(way, &v, set.quality, 0, 0, true)).args(["-f", "null", "-"]);
            let began = std::time::Instant::now();
            let words = said(run(&mut c, LIMIT, 1 << 20, &|| false));
            let ok = words.is_empty();
            if codec == "h264" {
                works = ok;
                if !ok {
                    trouble.push(reason(chip, &words, &set.device));
                }
            }
            r.ways.push(Tried { what: format!("encode {codec}"), with: chip.name().into(), works: ok, speed: if ok { 2. / began.elapsed().as_secs_f32().max(0.001) } else { 0. }, words });
            if !works {
                break;
            }
        }
        if !works {
            continue;
        }
        if r.hardware == "software" {
            r.hardware = chip.name().into();
        }
        for (name, f) in &films {
            let ten = *name == "hevc10";
            let way = Way { chip, decode: true, tone: Tone::Software };
            let from = Stream { wide: 1280, high: 720, bits: if ten { 10 } else { 8 }, shape: 1., ..Stream::default() };
            let v = picture("h264");
            let mut c = ffmpeg(t, false);
            c.args(way.before(&set.device, 0)).args(input(f));
            c.args(["-filter_complex", &Chain { way, has, from: &from, to: &v, start: 0., burn: None::<Burn> }.words("0:0"), "-map", "[v]"]);
            c.args(encode(way, &v, set.quality, 0, 0, true)).args(["-f", "null", "-"]);
            let words = said(run(&mut c, LIMIT, 1 << 20, &|| false));
            r.ways.push(Tried { what: format!("decode {name}"), with: chip.name().into(), works: words.is_empty(), speed: 0., words });
        }
        if let Some(f) = film("hevc10") {
            let from = Stream { wide: 1280, high: 720, bits: 10, shape: 1., range: Range::Hdr10, ..Stream::default() };
            let v = Picture { tone_map: true, ..picture("h264") };
            for tone in tones(chip, has) {
                let decode = r.ways.iter().any(|w| w.what == "decode hevc10" && w.with == chip.name() && w.works);
                let way = Way { chip, decode, tone };
                let mut c = ffmpeg(t, false);
                c.args(way.before(&set.device, 0)).args(input(&f));
                c.args(["-filter_complex", &Chain { way, has, from: &from, to: &v, start: 0., burn: None::<Burn> }.words("0:0"), "-map", "[v]"]);
                c.args(encode(way, &v, set.quality, 0, 0, true)).args(["-f", "null", "-"]);
                let words = said(run(&mut c, LIMIT * 3, 1 << 20, &|| false));
                r.ways.push(Tried { what: "tone map".into(), with: tone_name(chip, tone), works: words.is_empty(), speed: 0., words });
            }
        }
    }
    let _ = fs::remove_dir_all(dir);
    // One that works is enough: the others are only told of when nothing does, or when they were asked for by name.
    if r.hardware == "software" && set.hardware != Hardware::Off {
        trouble.dedup();
        if chips.is_empty() {
            trouble.push("This ffmpeg cannot use a graphics chip. Let Home get its own ffmpeg.".into());
        }
        // Without a card of that maker nobody has to hear about it.
        if set.hardware == Hardware::Auto && trouble.len() > 1 {
            trouble.retain(|w| w != &missing(Chip::Nvenc));
            trouble.dedup();
        }
        trouble.truncate(1);
        r.words.extend(trouble);
    }
    r
}

fn missing(c: Chip) -> String {
    let docker = Path::new("/.dockerenv").exists();
    match c {
        Chip::Nvenc if docker => "No NVIDIA card is seen. Start the container with \"--gpus all\", which needs the NVIDIA Container Toolkit.".into(),
        Chip::Nvenc => "No NVIDIA card is seen. It needs its driver.".into(),
        _ if docker => "No graphics chip is seen. If this computer has one, give the container the device /dev/dri.".into(),
        _ => "No graphics chip is seen, so the processor does the work.".into(),
    }
}

/// Why a chip that is there does not work.
fn reason(c: Chip, words: &str, device: &str) -> String {
    let device = if device.is_empty() { DEVICE } else { device };
    match c {
        Chip::Vaapi | Chip::Qsv if cfg!(target_os = "linux") => {
            let open = fs::OpenOptions::new().read(true).write(true).open(device);
            if open.is_err_and(|e| e.kind() == std::io::ErrorKind::PermissionDenied) {
                return refused(device);
            }
            "The graphics chip is there, but its driver does not begin. It may be too new or too old for this ffmpeg; the processor does the work.".into()
        }
        Chip::Nvenc if words.contains("Cannot load") || words.contains("libcuda") => {
            "The NVIDIA card is there, but parts of its driver are missing. In a container it needs \"NVIDIA_DRIVER_CAPABILITIES=all\".".into()
        }
        Chip::Nvenc if words.contains("driver") => "The driver of the NVIDIA card is too old for this ffmpeg. A newer one helps.".into(),
        _ => format!(
            "{} does not work here, so the processor does the work.",
            match c {
                Chip::Nvenc => "The NVIDIA card",
                Chip::VideoToolbox => "The chip of this Mac",
                Chip::Amf => "The AMD card",
                _ => "The graphics chip",
            }
        ),
    }
}

#[cfg(unix)]
fn refused(device: &str) -> String {
    use std::os::unix::fs::MetadataExt;
    let Ok(m) = fs::metadata(device) else { return missing(Chip::Vaapi) };
    let gid = m.gid();
    let groups = fs::read_to_string("/etc/group").unwrap_or_default();
    let name = groups.lines().map(|l| l.split(':').collect::<Vec<_>>()).find(|l| l.get(2) == Some(&gid.to_string().as_str())).map(|l| format!("'{}' ", l[0])).unwrap_or_else(|| "'render' ".into());
    let how = if Path::new("/.dockerenv").exists() {
        format!("Add its group {name}({gid}) to the container (group_add: [\"{gid}\"]).")
    } else {
        format!("Add the user that Home runs as to the group {name}({gid}).")
    };
    format!("The graphics chip is there, but Home may not use it. {how}")
}
#[cfg(not(unix))]
fn refused(_: &str) -> String {
    missing(Chip::Vaapi)
}
