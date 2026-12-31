//! Songs: made into a file that begins and ends where the song does, made while it plays from any place on, and how loud they are.

use crate::files::{Half, no_room};
use crate::job::heard;
use crate::tools::{Held, begin, complaints, ffmpeg, input, pour};
use crate::*;
use std::fs;
use std::io::{self, Read};
use std::path::Path;
use std::process::{ChildStdout, Command};
use std::time::Duration;

const DAY: Duration = Duration::from_secs(24 * 3600);
/// As loud as players make all of music.
const LOUD: f32 = -18.;

/// Its sound from `ms` on, without a cover.
fn open(t: &Tools, source: &Path, i: &Inside, plan: &Plan, ms: u64, gently: bool) -> Result<Command, String> {
    let mut c = ffmpeg(t, gently);
    if ms > 0 {
        c.args(["-ss", &format!("{:.3}", ms as f64 / 1000.)]);
    }
    c.args(input(source));
    match &plan.sound {
        SoundDo::None => return Err("There is no sound in it.".into()),
        SoundDo::Copy { index } => c.args(["-map", &format!("0:{index}"), "-c:a", "copy"]),
        SoundDo::To { index, codec, channels, bits } => {
            let s = i.streams.iter().find(|s| s.index == *index);
            // Another rate would be another length.
            let rate = if s.is_some_and(|s| matches!(s.rate, 44_100 | 88_200 | 176_400)) { 44_100 } else { 48_000 };
            c.args(["-map", &format!("0:{index}"), "-c:a", codec, "-b:a", &bits.to_string(), "-af", &heard(s, rate, *channels, None)])
        }
    };
    c.args(["-vn", "-sn", "-dn", "-strict", "-2"]);
    Ok(c)
}

/// The whole of it as one mp4. Written in one go, as only then the file says where the sound really begins and ends, and nothing is heard between two songs.
#[allow(clippy::too_many_arguments)]
pub(crate) fn file(t: &Tools, source: &Path, i: &Inside, plan: &Plan, to: &Path, on: &dyn Fn(f32), cancel: &dyn Fn() -> bool) -> Result<(), String> {
    let half = Half::of(to);
    fs::File::create(&half.0).map_err(|e| no_room(&e))?;
    let mut c = open(t, source, i, plan, 0, true)?;
    c.args(["-y", "-movflags", "+faststart", "-f", "mp4", "-progress", "pipe:1", "-stats_period", "0.5"]).arg(&half.0);
    let (mut kept, long) = (String::new(), i.ms.max(1) as f32);
    pour(&mut c, DAY, cancel, &mut |b| {
        kept.push_str(&String::from_utf8_lossy(b));
        // In millionths of a second, whatever it is called.
        if let Some(at) = kept.rsplit("out_time_ms=").next().and_then(|l| l.split_once('\n')?.0.trim().parse::<f32>().ok()).filter(|_| kept.contains("out_time_ms=")) {
            on((at / 1000. / long).clamp(0., 0.97));
        }
        let old = kept.len().saturating_sub(1000);
        kept.drain(..(old..=kept.len()).find(|n| kept.is_char_boundary(*n)).unwrap_or(0));
        Ok(())
    })?;
    half.done(to)?;
    on(1.);
    Ok(())
}

/// A song or a book that is made while it is read. It waits when nobody reads, and ends with whoever holds it.
pub struct Flow {
    out: ChildStdout,
    _child: Held,
}
impl Read for Flow {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        self.out.read(b)
    }
}
pub(crate) fn flow(t: &Tools, source: &Path, i: &Inside, plan: &Plan, ms: u64) -> Result<Flow, String> {
    let mut c = open(t, source, i, plan, ms, false)?;
    c.args(["-f", "mp4", "-movflags", "+frag_keyframe+empty_moov+default_base_moof+delay_moov", "-frag_duration", "1000000", "-flush_packets", "1", "pipe:1"]);
    let mut child = begin(&mut c)?;
    let (Some(out), Some(err)) = (child.0.stdout.take(), child.0.stderr.take()) else { return Err("ffmpeg does not start.".into()) };
    // Read, so that it never waits for that.
    drop(complaints(err));
    Ok(Flow { out, _child: child })
}

/// By how many dB a song has to be louder for -18 LUFS, as EBU R 128 measures it. None for silence.
pub fn loudness(t: &Tools, source: &Path, i: &Inside, cancel: &dyn Fn() -> bool) -> Result<Option<f32>, String> {
    let s = i.of(What::Audio).next().ok_or("There is no sound in it.")?;
    let mut c = ffmpeg(t, true);
    c.args(["-threads", "1"]).args(input(source)).args(["-map", &format!("0:{}", s.index), "-vn", "-sn", "-dn"]);
    c.args(["-af", "ebur128=metadata=1,ametadata=mode=print:key=lavfi.r128.I:file=pipe\\\\:1", "-f", "null", "-"]);
    let mut kept = String::new();
    pour(&mut c, DAY, cancel, &mut |b| {
        kept.push_str(&String::from_utf8_lossy(b));
        let old = kept.len().saturating_sub(300);
        kept.drain(..(old..=kept.len()).find(|n| kept.is_char_boundary(*n)).unwrap_or(0));
        Ok(())
    })?;
    // The last one counts for all of it; -70 is what it says of silence.
    let last = kept.rsplit("lavfi.r128.I=").next().and_then(|l| l.lines().next()?.trim().parse::<f32>().ok()).ok_or("ffmpeg does not say how loud it is.")?;
    Ok(Some(LOUD - last).filter(|_| last.is_finite() && last > -69.))
}
/// The same for an album, from its songs: how long each one is and what it needs.
pub fn together(l: &[(u64, f32)]) -> Option<f32> {
    let (mut long, mut power) = (0., 0.);
    for (ms, gain) in l.iter().filter(|x| x.0 > 0 && x.1.is_finite()) {
        long += *ms as f64;
        power += *ms as f64 * 10f64.powf((LOUD - gain) as f64 / 10.);
    }
    (long > 0. && power > 0.).then(|| LOUD - 10. * (power / long).log10() as f32)
}
