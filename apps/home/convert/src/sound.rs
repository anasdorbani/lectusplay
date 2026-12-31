//! Finding the same sound in two films: 32 bits for each eighth of a second, which say where in the tones the loudness goes up or down. Another encoding, another volume or a shift changes few of them.

use crate::tools::{ffmpeg, input, pour};
use crate::*;
use std::f32::consts::PI;
use std::path::Path;
use std::time::Duration;

/// In a second. Only what is below 2 kHz counts, where every encoder keeps the sound as it is.
const RATE: usize = 4096;
/// Half a second is looked at, an eighth further each time.
const WINDOW: usize = 2048;
const STEP: usize = RATE / 8;
pub(crate) const STEP_MS: u64 = 125;
/// Each is compared with the one so many steps before.
const BACK: usize = 3;
const BANDS: usize = 33;

/// None where it is silent.
pub(crate) type Print = Vec<Option<u32>>;

/// Of `long` ms of one sound, from `from` on.
pub(crate) fn listen(t: &Tools, path: &Path, index: u32, from: u64, long: u64, cancel: &dyn Fn() -> bool) -> Result<Print, String> {
    let mut c = ffmpeg(t, true);
    c.args(["-threads", "1", "-ss", &secs(from), "-t", &secs(long), "-vn", "-sn", "-dn"]).args(input(path));
    c.args(["-map", &format!("0:{index}"), "-af", &format!("aresample={RATE}:async=1:first_pts=0"), "-ac", "1", "-f", "s16le", "pipe:1"]);
    let (mut e, mut odd, mut o) = (Ear::new(), None, Vec::new());
    pour(&mut c, Duration::from_secs(1800), cancel, &mut |b| {
        for x in b {
            match odd.take() {
                None => odd = Some(*x),
                Some(first) => o.extend(e.hear(i16::from_le_bytes([first, *x]))),
            }
        }
        Ok(())
    })?;
    Ok(o)
}

pub(crate) fn secs(ms: u64) -> String {
    format!("{}.{:03}", ms / 1000, ms % 1000)
}

struct Ear {
    held: Vec<f32>,
    /// The last few, each band of them.
    before: Vec<[f32; BANDS]>,
    turns: Vec<(f32, f32)>,
    shape: Vec<f32>,
    edges: Vec<usize>,
}

impl Ear {
    fn new() -> Ear {
        let part = |n: usize, of: usize| 2. * PI * n as f32 / of as f32;
        Ear {
            held: Vec::with_capacity(WINDOW),
            before: Vec::new(),
            turns: (0..WINDOW / 2).map(|n| (part(n, WINDOW).cos(), -part(n, WINDOW).sin())).collect(),
            shape: (0..WINDOW).map(|n| 0.5 - 0.5 * part(n, WINDOW).cos()).collect(),
            // 200 to 1900 Hz, each band wider than the one below by the same part.
            edges: (0..=BANDS).map(|n| (200. * 9.5f32.powf(n as f32 / BANDS as f32) * WINDOW as f32 / RATE as f32).round() as usize).collect(),
        }
    }
    fn hear(&mut self, x: i16) -> Option<Option<u32>> {
        self.held.push(x as f32 / 32768.);
        if self.held.len() < WINDOW {
            return None;
        }
        let loud = self.held.iter().map(|x| x * x).sum::<f32>() / WINDOW as f32;
        let mut l: Vec<(f32, f32)> = self.held.iter().zip(&self.shape).map(|(x, s)| (x * s, 0.)).collect();
        self.held.drain(..STEP);
        tones(&mut l, &self.turns);
        let mut now = [0f32; BANDS];
        for (b, e) in now.iter_mut().zip(self.edges.windows(2)) {
            *b = (l[e[0]..e[1]].iter().map(|c| c.0 * c.0 + c.1 * c.1).sum::<f32>() + 1e-6).ln();
        }
        self.before.push(now);
        if self.before.len() <= BACK {
            return Some(None);
        }
        let old = self.before.remove(0);
        // Under -60 dB there is nothing to compare.
        Some((loud > 1e-6).then(|| (0..32).fold(0, |bits, n| bits << 1 | u32::from(now[n] - now[n + 1] > old[n] - old[n + 1]))))
    }
}

/// Fourier, in place; the length is a power of two.
fn tones(l: &mut [(f32, f32)], turns: &[(f32, f32)]) {
    let n = l.len();
    let shift = usize::BITS - n.trailing_zeros();
    for i in 0..n {
        let j = i.reverse_bits() >> shift;
        if i < j {
            l.swap(i, j);
        }
    }
    let mut half = 1;
    while half < n {
        for part in l.chunks_exact_mut(half * 2) {
            let (a, b) = part.split_at_mut(half);
            for (k, (x, y)) in a.iter_mut().zip(b).enumerate() {
                let (c, s) = turns[k * (n / 2 / half)];
                let z = (y.0 * c - y.1 * s, y.0 * s + y.1 * c);
                *y = (x.0 - z.0, x.1 - z.1);
                *x = (x.0 + z.0, x.1 + z.1);
            }
        }
        half *= 2;
    }
}

/// The same sound in both: where it begins in each, and how long it is, in steps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Same {
    pub a: usize,
    pub b: usize,
    pub long: usize,
}

/// Two sounds that have nothing to do with each other differ in 16 of the 32 bits. Below this they begin to be the same.
const HALF: i32 = 11;
/// So much may speak against it in the middle, some two seconds.
const DROP: i32 = 90;

/// Every shift of one against the other is tried.
pub(crate) fn same(a: &Print, b: &Print, least: usize) -> Vec<Same> {
    let mut o = Vec::new();
    let (la, lb) = (a.len() as isize, b.len() as isize);
    for shift in -(lb - 1)..la {
        let (i, j) = (shift.max(0) as usize, (-shift).max(0) as usize);
        let n = (a.len() - i).min(b.len() - j);
        if n < least {
            continue;
        }
        let (mut sum, mut best, mut from, mut to, mut heard) = (0, 0, 0, 0, 0);
        let mut end = |from: usize, to: usize, best: i32, heard: usize| {
            let long = to - from;
            // On average clearly the same, and not mostly silence.
            if long >= least && heard * 5 >= long * 4 && best >= long as i32 * 2 {
                o.push(Same { a: i + from, b: j + from, long });
            }
        };
        let mut count = 0;
        for (k, (x, y)) in a[i..i + n].iter().zip(&b[j..j + n]).enumerate() {
            let (Some(x), Some(y)) = (x, y) else {
                sum -= i32::from(x.is_some() != y.is_some()) * 5;
                if sum <= 0 {
                    sum = 0;
                }
                continue;
            };
            if sum == 0 {
                (from, best, count, heard, to) = (k, 0, 0, 0, k);
            }
            count += 1;
            sum += HALF - (x ^ y).count_ones() as i32;
            if sum > best {
                (best, to, heard) = (sum, k + 1, count);
            } else if sum <= 0 || sum < best - DROP {
                end(from, to, best, heard);
                (sum, best, from, to) = (0, 0, k, k);
            }
        }
        end(from, to, best, heard);
    }
    o
}
