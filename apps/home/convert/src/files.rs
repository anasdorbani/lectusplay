//! Files out of a film: a smaller one to take along, a still, pictures for the timeline, subtitles.

use crate::job::Job;
use crate::marks::STOPPED;
use crate::tools::{Has, ffmpeg, input, pour, run};
use crate::way::{NOTHING, Way, soft_tone};
use crate::*;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

const DAY: Duration = Duration::from_secs(24 * 3600);

/// Written beside its place first, so that nobody ever finds half of it.
pub(crate) struct Half(pub PathBuf);
impl Half {
    pub fn of(to: &Path) -> Half {
        let mut n = to.as_os_str().to_owned();
        n.push(".part");
        Half(n.into())
    }
    pub fn done(self, to: &Path) -> Result<(), String> {
        fs::rename(&self.0, to).map_err(|e| e.to_string())
    }
}
impl Drop for Half {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// A film as one mp4 that begins to play at once, with all its sounds and its subtitles as far as they are text. `on` gets 0 to 1.
#[allow(clippy::too_many_arguments)]
pub fn whole(t: &Tools, source: &Path, i: &Inside, plan: &Plan, to: &Path, on: &dyn Fn(f32), cancel: &dyn Fn() -> bool) -> Result<(), String> {
    whole_by(t, &Has::of(t), &[NOTHING], &Settings::default(), 0, source, i, plan, to, on, cancel)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn whole_by(
    t: &Tools,
    has: &Has,
    ways: &[Way],
    set: &Settings,
    threads: u32,
    source: &Path,
    i: &Inside,
    plan: &Plan,
    to: &Path,
    on: &dyn Fn(f32),
    cancel: &dyn Fn() -> bool,
) -> Result<(), String> {
    let folder = to.parent().ok_or("There is no such folder.")?;
    if i.picture().is_none() {
        return song::file(t, source, i, plan, to, on, cancel);
    }
    // The sound that was chosen comes first, so that it plays by itself.
    let chosen = match &plan.sound {
        SoundDo::Copy { index } | SoundDo::To { index, .. } => Some(*index),
        SoundDo::None => None,
    };
    let small = matches!(plan.video, VideoDo::To(_));
    let mut sounds: Vec<&Stream> = i.of(What::Audio).collect();
    sounds.sort_by_key(|s| Some(s.index) != chosen);
    let sounds: Vec<SoundDo> = sounds
        .iter()
        .map(|s| match s.codec.as_str() {
            _ if Some(s.index) == chosen => plan.sound.clone(),
            // In a smaller file the other sounds are small, too.
            _ if small && s.bitrate > 200_000 => SoundDo::To { index: s.index, codec: "aac".into(), channels: s.channels.clamp(1, 2), bits: 128_000 },
            "aac" | "mp3" => SoundDo::Copy { index: s.index },
            "ac3" | "eac3" if s.bitrate <= 700_000 => SoundDo::Copy { index: s.index },
            _ => SoundDo::To { index: s.index, codec: "aac".into(), channels: s.channels.clamp(1, 2), bits: 160_000 },
        })
        .collect();
    let text: Vec<u32> = i.of(What::Subtitle).filter(|s| !plan::picture_words(&s.codec)).map(|s| s.index).collect();
    let half = Half::of(to);
    let mut last = String::new();
    let mut made = false;
    let own = folder.join(format!(".words-{}", std::process::id()));
    let words = match &plan.subtitles {
        SubDo::Burn(s) => {
            fs::create_dir_all(&own).map_err(|e| e.to_string())?;
            job::words_out(t, source, i, s, &own)?
        }
        _ => None,
    };
    let job_folder = if own.is_dir() { &own } else { folder };
    for way in ways {
        let job = Job { tools: t, has, set, source, inside: i, plan, way: *way, threads, hurry: 0, words, folder: job_folder };
        let mut c = job.whole(&sounds, &text);
        let mut f = fs::File::create(&half.0).map_err(|e| no_room(&e))?;
        let long = i.ms.max(1) as f32;
        let at = std::cell::Cell::new(0u64);
        // How far it is stands in the times of what comes.
        let mut seen = Seen::default();
        let r = pour(&mut c, DAY, cancel, &mut |b| {
            f.write_all(b).map_err(|e| no_room(&e))?;
            if let Some(ms) = seen.feed(b)
                && ms > at.get()
            {
                at.set(ms);
                on((ms as f32 / long).min(1.) * 0.97);
            }
            Ok(())
        });
        match r {
            Ok(_) => made = true,
            Err(e) if cancel() || e == STOPPED => {
                let _ = fs::remove_dir_all(&own);
                return Err(STOPPED.into());
            }
            // The next way, but not when this one was well on: then it is the film or the disk.
            Err(e) => {
                last = e;
                if at.get() > 60_000 {
                    break;
                }
            }
        }
        if made {
            break;
        }
    }
    let _ = fs::remove_dir_all(&own);
    if !made {
        return Err(format!("The film could not be made smaller: {last}"));
    }
    // Its list of places goes to the front, so that it begins at once and jumps anywhere.
    let end = Half::of(&to.with_extension("end"));
    let mut c = ffmpeg(t, true);
    c.args(["-y"]).args(input(&half.0)).args(["-map", "0", "-c", "copy", "-strict", "-2", "-movflags", "+faststart", "-f", "mp4"]).arg(&end.0);
    run(&mut c, DAY, 1 << 20, cancel)?;
    end.done(to)?;
    on(1.);
    Ok(())
}

pub(crate) fn no_room(e: &std::io::Error) -> String {
    match e.kind() {
        std::io::ErrorKind::StorageFull => "There is no room left on the disk.".into(),
        std::io::ErrorKind::PermissionDenied => "Home may not write there.".into(),
        _ => format!("The disk does not take it: {e}."),
    }
}

/// Finds the times of the first track in a stream of fragments, however it is cut up.
#[derive(Default)]
struct Seen {
    kept: Vec<u8>,
    scale: u64,
}
impl Seen {
    /// Milliseconds.
    fn feed(&mut self, b: &[u8]) -> Option<u64> {
        self.kept.extend_from_slice(b);
        let n = |b: &[u8], at: usize| b.get(at..at + 8).map(|x| u64::from_be_bytes(x.try_into().unwrap_or_default()));
        if self.scale == 0 {
            // The scale of the picture is always the same here, that of a sound its rate.
            let at = self.kept.windows(4).position(|w| w == b"mdhd")?;
            self.scale = n(&self.kept, at + 12)? & 0xffff_ffff;
        }
        // Sounds count more slowly than the picture, so the largest is that of the picture. A chance of the same letters in the picture itself is far too large.
        let all = self.kept.windows(4).enumerate().filter(|w| w.1 == b"tfdt").filter_map(|(at, _)| n(&self.kept, at + 8));
        let r = all.map(|t| t.saturating_mul(1000) / self.scale.max(1)).filter(|ms| *ms < 1 << 32).max();
        let keep = self.kept.len().saturating_sub(24);
        self.kept.drain(..keep);
        r
    }
}

/// One picture of the film as a JPEG.
pub fn still(t: &Tools, path: &Path, ms: u64, wide: u32, to: &Path) -> Result<(), String> {
    let hdr = probe(t, path).ok().and_then(|i| i.picture().map(|p| p.range != Range::Sdr)).unwrap_or(false);
    let one = |at: u64| shot(t, &Has::of(t), hdr, path, at, wide, &|| false);
    // Beyond the end, or in a broken part, the begin will do.
    let b = one(ms).or_else(|e| if ms > 0 { one(0) } else { Err(e) })?;
    write(to, &b)
}

fn shot(t: &Tools, has: &Has, hdr: bool, path: &Path, ms: u64, wide: u32, cancel: &dyn Fn() -> bool) -> Result<Vec<u8>, String> {
    let tone = if hdr { format!(",{}", soft_tone(has)) } else { String::new() };
    let mut c = ffmpeg(t, true);
    c.args(["-threads", "2", "-ss", &format!("{:.3}", ms as f64 / 1000.)]).args(input(path));
    let how = format!("scale=w='trunc(min({wide},iw*sar)/2)*2':h=-2,setsar=1{tone},format=yuvj420p");
    c.args(["-map", "0:V:0", "-frames:v", "1", "-an", "-sn", "-vf", &how, "-c:v", "mjpeg", "-q:v", "3", "-f", "image2pipe", "pipe:1"]);
    let b = run(&mut c, Duration::from_secs(40), 64 << 20, cancel)?.out;
    if b.len() > 100 { Ok(b) } else { Err("There is no picture at this place.".into()) }
}

/// A black picture of this size is smaller.
const BLACK: usize = 4000;

/// A picture for each chapter, `c0.jpg`, `c1.jpg`, ..., a little behind its beginning, which is often still black. Says which there are.
pub(crate) fn chapters(t: &Tools, path: &Path, i: &Inside, wide: u32, dir: &Path, cancel: &dyn Fn() -> bool) -> Result<Vec<u32>, String> {
    let p = i.picture().ok_or("There is no picture in it.")?;
    let (has, hdr) = (Has::of(t), p.range != Range::Sdr);
    fs::create_dir_all(dir).map_err(|e| no_room(&e))?;
    let mut o = Vec::new();
    for (n, c) in i.chapters.iter().enumerate().take(200) {
        let long = i.chapters.get(n + 1).map_or(i.ms, |c| c.ms).saturating_sub(c.ms);
        let one = |after: u64| shot(t, &has, hdr, path, c.ms + after, wide, cancel);
        let mut b = one((long / 4).min(1500));
        if b.as_ref().is_ok_and(|b| b.len() < BLACK) && long > 4000 {
            b = one((long / 2).min(8000)).ok().filter(|x| b.as_ref().is_ok_and(|b| x.len() > b.len())).map_or(b, Ok);
        }
        if cancel() {
            return Err(STOPPED.into());
        }
        if let Ok(b) = b {
            write(&dir.join(format!("c{n}.jpg")), &b)?;
            o.push(n as u32);
        }
    }
    Ok(o)
}

pub(crate) fn write(to: &Path, b: &[u8]) -> Result<(), String> {
    let half = Half::of(to);
    fs::write(&half.0, b).map_err(|e| no_room(&e))?;
    half.done(to)
}

/// Sheets of small pictures: `0.jpg`, `1.jpg`, ... with `columns` times `rows` pictures each, one for every `every_ms`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tiles {
    pub every_ms: u64,
    /// The size of one picture.
    pub wide: u32,
    pub high: u32,
    pub columns: u32,
    pub rows: u32,
    /// How many pictures there are in all sheets.
    pub count: u32,
    pub sheets: u32,
}

/// Only looks at key frames, on the chip when it can, and only with what others leave over.
#[allow(clippy::too_many_arguments)]
pub fn timeline(t: &Tools, path: &Path, i: &Inside, every_ms: u64, wide: u32, columns: u32, rows: u32, dir: &Path, cancel: &dyn Fn() -> bool) -> Result<Tiles, String> {
    let p = i.picture().ok_or("There is no picture in it.")?;
    let (every_ms, columns, rows) = (every_ms.max(500), columns.clamp(1, 20), rows.clamp(1, 20));
    let (w, h) = plan::shown(p);
    let wide = (wide.clamp(32, 1280) / 2) * 2;
    let high = ((wide as f64 * h as f64 / w.max(1) as f64 / 2.).round() as u32 * 2).clamp(2, 2560);
    fs::create_dir_all(dir).map_err(|e| no_room(&e))?;
    let has = Has::of(t);
    let (sw, sh) = if p.turn == 90 || p.turn == 270 { (high, wide) } else { (wide, high) };
    let turn = match p.turn {
        90 => ",transpose=clock",
        180 => ",hflip,vflip",
        270 => ",transpose=cclock",
        _ => "",
    };
    let tone = if p.range != Range::Sdr { format!(",{}", soft_tone(&has)) } else { String::new() };
    let count = i.ms.div_ceil(every_ms).clamp(1, 1 << 20) as u32;
    let rest = format!("setsar=1{tone},format=yuvj420p{turn},fps=1000/{every_ms}:start_time=0:round=near,tpad=stop=9:stop_mode=clone,trim=end_frame={count},tile={columns}x{rows}");
    let memory = if p.bits > 8 { "p010le" } else { "nv12" };
    let device = Path::new("/dev/dri/renderD128");
    let mut ways = vec![(vec!["-threads", "2"], format!("scale={sw}:{sh}:flags=area,{rest}"))];
    if cfg!(target_os = "linux") && fs::OpenOptions::new().read(true).write(true).open(device).is_ok() && has.filter("scale_vaapi") && p.wide >= 1280 {
        ways.insert(
            0,
            (
                vec!["-hwaccel", "vaapi", "-hwaccel_output_format", "vaapi", "-hwaccel_device", "/dev/dri/renderD128"],
                format!("scale_vaapi=w={sw}:h={sh}:format={},hwdownload,format={memory},{rest}", &memory[..4]),
            ),
        );
    } else if cfg!(target_os = "macos") {
        ways.insert(0, (vec!["-hwaccel", "videotoolbox"], format!("scale={sw}:{sh}:flags=area,{rest}")));
    }
    let mut last = String::new();
    for (before, filter) in ways {
        let mut c = ffmpeg(t, true);
        c.args(["-skip_frame", "nokey", "-noautorotate"]).args(before).args(["-discard:v", "nokey"]).args(input(path));
        c.args(["-map", &format!("0:{}", p.index), "-an", "-sn", "-dn", "-vf", &filter, "-fps_mode", "passthrough", "-c:v", "mjpeg", "-q:v", "5", "-f", "image2pipe", "pipe:1"]);
        let (mut b, mut sheets) = (Vec::new(), 0);
        let r = pour(&mut c, Duration::from_secs(3 * 3600), cancel, &mut |x| {
            b.extend_from_slice(x);
            // A JPEG ends with these two, which stand nowhere else in it.
            while let Some(n) = b.windows(2).position(|w| w == [0xff, 0xd9]) {
                let one: Vec<u8> = b.drain(..n + 2).collect();
                write(&dir.join(format!("{sheets}.jpg")), &one)?;
                sheets += 1;
            }
            if b.len() > 64 << 20 { Err("ffmpeg gave a strange picture.".into()) } else { Ok(()) }
        });
        match r {
            Ok(_) if sheets > 0 => return Ok(Tiles { every_ms, wide, high, columns, rows, count: count.min(sheets * columns * rows), sheets }),
            Ok(_) => last = "There is no picture in it.".into(),
            Err(e) if cancel() => return Err(e),
            Err(e) => last = e,
        }
    }
    Err(last)
}

/// A subtitle of a film, or of a file with one (`index` 0), as "srt", "vtt" or "ass"; "sup" for the pictures of a Blu-ray as they are.
pub fn subtitle(t: &Tools, path: &Path, index: u32, to_format: &str, to: &Path) -> Result<(), String> {
    let (codec, kind) = match to_format {
        "srt" | "subrip" => ("srt", "srt"),
        "vtt" | "webvtt" => ("webvtt", "webvtt"),
        "ass" | "ssa" => ("ass", "ass"),
        "sup" => ("copy", "sup"),
        _ => return Err("Subtitles can be had as srt, vtt or ass.".into()),
    };
    let read = |charset: Option<&str>| {
        let mut c = ffmpeg(t, false);
        // Only this one is read out of the film, but the whole file goes by.
        if let Some(x) = charset {
            c.args(["-sub_charenc", x]);
        }
        c.args(input(path)).args(["-map", &format!("0:{index}"), "-c:s", codec, "-f", kind, "-flush_packets", "1", "pipe:1"]);
        run(&mut c, Duration::from_secs(1200), 256 << 20, &|| false).map(|o| o.out)
    };
    // Old files beside a film are often not in UTF-8.
    let old = fs::metadata(path).is_ok_and(|m| m.len() < 8 << 20)
        && fs::read(path).is_ok_and(|b| std::str::from_utf8(&b).is_err() && !b.starts_with(&[0xff, 0xfe]) && !b.starts_with(&[0xfe, 0xff]) && !b.contains(&0));
    let b = read(old.then_some("WINDOWS-1252"))?;
    write(to, &b)
}
