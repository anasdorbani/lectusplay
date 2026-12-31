//! Adverts in a recording. Between a programme and its adverts, and between one advert and the next, there is a moment of black and silence; and adverts are 10, 15, 20, 30 seconds long and so on, which nothing else is several times in a row. Where both come together there is a mark. A break that is not sure is not marked: to jump over a piece of the film is worse than to see an advert.

use crate::ffmpeg::{self, INPUT};
use crate::types::Mark;
use lectusplay_convert::Tools;
use std::path::Path;
use std::time::Duration;

/// Seconds.
const USUAL: [f64; 9] = [10., 15., 20., 25., 30., 40., 45., 60., 90.];
/// How well a length has to fit.
const NEAR: f64 = 0.6;
/// The whole of a break.
const SHORTEST: f64 = 55.;
const LONGEST: f64 = 600.;
/// Below this nothing is said.
const SURE: f32 = 0.7;

/// Looks through the whole file, slowly and only with one core.
pub fn find(t: &Tools, file: &Path, seconds: f64, cancel: &dyn Fn() -> bool) -> Result<Vec<Mark>, String> {
    if seconds < 300. {
        return Ok(vec![]);
    }
    let mut c = ffmpeg::gentle(&t.ffmpeg);
    c.args(["-hide_banner", "-nostdin", "-nostats", "-threads", "1", "-filter_threads", "1"]).args(INPUT).arg("-i").arg(ffmpeg::file(file));
    // Small pictures are enough to see black.
    c.args(["-map", "0:v:0", "-map", "0:a:0", "-vf", "scale=160:-2:flags=fast_bilinear,blackdetect=d=0.08:pic_th=0.97:pix_th=0.10", "-af", "silencedetect=n=-50dB:d=0.08", "-f", "null", "-"]);
    let said = ffmpeg::run(&mut c, Duration::from_secs(6 * 3600), 8 << 20, cancel)?;
    let (black, silence) = read(&said);
    Ok(breaks(&black, &silence, seconds))
}

type Span = (f64, f64);

/// "black_start:12.3 black_end:12.6" and "silence_start: 12.2", "silence_end: 12.7 | ...".
fn read(said: &str) -> (Vec<Span>, Vec<Span>) {
    let after = |l: &str, k: &str| l.split_once(k)?.1.split_whitespace().next()?.parse::<f64>().ok().filter(|x| x.is_finite());
    let (mut black, mut silence, mut open) = (vec![], vec![], None);
    for l in said.lines() {
        if let (Some(a), Some(b)) = (after(l, "black_start:"), after(l, "black_end:")) {
            black.push((a, b));
        } else if let Some(a) = after(l, "silence_start:") {
            open = Some(a);
        } else if let (Some(b), Some(a)) = (after(l, "silence_end:"), open) {
            silence.push((a, b));
            open = None;
        }
    }
    (black, silence)
}

/// The middle of each moment that is black and silent.
fn cuts(black: &[Span], silence: &[Span]) -> Vec<f64> {
    let mut l: Vec<f64> = vec![];
    for b in black.iter().filter(|b| b.1 - b.0 < 5.) {
        // Sound and picture are seldom cut at exactly the same moment.
        let Some(s) = silence.iter().find(|s| s.0 < b.1 + 0.15 && s.1 > b.0 - 0.15) else { continue };
        let (from, to) = (b.0.max(s.0), b.1.min(s.1));
        let at = if to > from { (from + to) / 2. } else { (b.0 + b.1) / 2. };
        if l.last().is_none_or(|x| at - x > 1.) {
            l.push(at);
        }
    }
    l
}

fn usual(d: f64) -> bool {
    USUAL.iter().any(|u| (d - u).abs() <= NEAR)
}

fn breaks(black: &[Span], silence: &[Span], whole: f64) -> Vec<Mark> {
    let l = cuts(black, silence);
    let (mut out, mut i) = (vec![], 0);
    while i + 1 < l.len() {
        // From here on, as long as one usual length follows the other. One odd piece between them is what a channel says about itself.
        let (mut j, mut good, mut odd) = (i, 0, 0);
        while j + 1 < l.len() && l[j + 1] - l[i] <= LONGEST {
            if usual(l[j + 1] - l[j]) {
                good += 1;
                j += 1;
            } else if good > 0 && odd == 0 && l[j + 1] - l[j] < 12. && l.get(j + 2).is_some_and(|n| usual(n - l[j + 1])) {
                odd += 1;
                j += 1;
            } else {
                break;
            }
        }
        let long = l[j] - l[i];
        let sure = match good {
            0..=2 => 0.,
            3 => 0.75,
            4 => 0.85,
            _ => 0.95,
        } - odd as f32 * 0.1;
        if sure >= SURE && long >= SHORTEST {
            out.push(Mark { kind: "advert".into(), from: (l[i] * 1000.) as u64, to: (l[j] * 1000.) as u64, sure });
            i = j;
        }
        i += 1;
    }
    // No channel sends that many: then it is something else, such as a film with black between its scenes.
    let sum: u64 = out.iter().map(|m| m.to - m.from).sum();
    if sum as f64 / 1000. > whole * 0.4 { vec![] } else { out }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(l: &[f64]) -> Vec<Span> {
        l.iter().map(|x| (x - 0.2, x + 0.2)).collect()
    }

    #[test]
    fn only_what_is_sure() {
        let of = |l: &[f64]| breaks(&at(l), &at(l), 3600.);
        let m = of(&[100., 700., 730., 750., 765., 795., 1500.]);
        assert_eq!((m.len(), m[0].from, m[0].to, m[0].kind.as_str()), (1, 700_000, 795_000, "advert"));
        assert!(m[0].sure > 0.8);
        // Scenes of a film: black and silent, but of any length.
        assert!(of(&[100., 163., 188., 201., 294., 311.]).is_empty());
        assert!(of(&[700., 730.]).is_empty() && of(&[700., 730., 760.]).is_empty() && of(&[]).is_empty());
        // Black without silence, and the other way round.
        assert!(breaks(&at(&[700., 730., 750., 765., 795.]), &at(&[710.]), 3600.).is_empty());
        // Too much of it.
        assert!(breaks(&at(&[10., 40., 70., 100., 130., 160.]), &at(&[10., 40., 70., 100., 130., 160.]), 310.).is_empty());
        // A short word of the channel in between.
        assert_eq!(of(&[700., 730., 735., 765., 795., 825.]).len(), 1);
    }

    #[test]
    fn words_of_ffmpeg() {
        let s = "[blackdetect @ 0x5] black_start:12.32 black_end:12.6 black_duration:0.28\n[silencedetect @ 0x5] silence_start: 12.2\n[silencedetect @ 0x5] silence_end: 12.7 | silence_duration: 0.5\nblack_start:x black_end:nan";
        assert_eq!(read(s), (vec![(12.32, 12.6)], vec![(12.2, 12.7)]));
    }

    /// Four adverts of usual lengths, and a dark and silent moment in the film itself.
    #[test]
    fn in_a_film() {
        let t = lectusplay_convert::find_tools(Path::new("/nowhere")).expect("ffmpeg is needed for this test");
        let at = std::env::temp_dir().join(format!("lectusplay-adverts-{}.ts", std::process::id()));
        let dark = [120.0, 150.0, 170.0, 200.0, 230.0, 300.0].map(|x| format!("between(t,{x},{})", x + 0.4)).join("+");
        let ok = std::process::Command::new(&t.ffmpeg)
            .args([
                "-loglevel",
                "error",
                "-y",
                "-f",
                "lavfi",
                "-i",
                &format!("testsrc2=s=160x90:r=25,drawbox=t=fill:c=black:enable='{dark}'"),
                "-f",
                "lavfi",
                "-i",
                &format!("sine=f=300:r=48000,volume=0:enable='{dark}'"),
            ])
            .args(["-t", "400", "-c:v", "libx264", "-preset", "ultrafast", "-c:a", "aac", "-f", "mpegts"])
            .arg(&at)
            .status()
            .unwrap()
            .success();
        let l = find(&t, &at, 400., &|| false);
        let _ = std::fs::remove_file(&at);
        let l = l.unwrap();
        assert!(ok && l.len() == 1 && l[0].from.abs_diff(120_200) < 500 && l[0].to.abs_diff(230_200) < 500 && l[0].sure < 0.9, "{l:?}");
    }
}
