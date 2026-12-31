//! The words of songs: LRC files, and what stands in the tags.

use serde::{Deserialize, Serialize};

/// Longer ones are no words of a song.
pub const LARGEST: u64 = 1 << 20;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Words {
    /// Whether the lines have times.
    pub timed: bool,
    pub lines: Vec<Said>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Said {
    pub ms: u64,
    pub text: String,
}

/// "01:02.50" in milliseconds.
fn time(s: &str) -> Option<i64> {
    let (m, s) = s.trim().split_once(':')?;
    // "01:02:50" is written, too.
    let s = s.replace(':', ".");
    let (m, s) = (m.parse::<u32>().ok()?, s.parse::<f64>().ok().filter(|s| (0.0..60.0).contains(s))?);
    Some(m as i64 * 60_000 + (s * 1000.0).round() as i64)
}

/// One line can be sung several times: "[00:12.00][01:15.30]Fog".
pub fn read(s: &str) -> Words {
    let mut timed: Vec<(i64, String)> = vec![];
    let mut plain: Vec<String> = vec![];
    let mut later = 0;
    for line in s.lines().take(5000) {
        let mut rest = line.trim();
        let (mut at, mut about) = (vec![], false);
        while let Some((mark, r)) = rest.strip_prefix('[').and_then(|r| r.split_once(']')) {
            if let Some(t) = time(mark) {
                at.push(t);
            } else if let Some((k, v)) = mark.split_once(':').filter(|(k, _)| ["ar", "ti", "al", "by", "au", "re", "ve", "length", "offset", "la", "id"].contains(&k.trim().to_lowercase().as_str())) {
                if k.trim().eq_ignore_ascii_case("offset") {
                    later = v.trim().parse::<i64>().unwrap_or(0).clamp(-600_000, 600_000);
                }
                about = true;
            } else {
                // "[Chorus]" is one of the words.
                break;
            }
            rest = r.trim_start();
        }
        let text = without_times(rest);
        if !at.is_empty() {
            timed.extend(at.into_iter().map(|t| (t, text.clone())));
        } else if !about {
            plain.push(text);
        }
    }
    if timed.is_empty() {
        while plain.last().is_some_and(String::is_empty) {
            plain.pop();
        }
        let begin = plain.iter().position(|l| !l.is_empty()).unwrap_or(0);
        return Words { timed: false, lines: plain.drain(begin..).map(|text| Said { ms: 0, text }).collect() };
    }
    timed.sort_by_key(|x| x.0);
    // A positive offset means earlier.
    Words { timed: true, lines: timed.into_iter().map(|(t, text)| Said { ms: (t - later).max(0) as u64, text }).collect() }
}

/// Some files have a time before each word: "<00:12.10>Fog <00:12.80>on".
fn without_times(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some((before, r)) = rest.split_once('<') {
        out.push_str(before);
        match r.split_once('>').filter(|(t, _)| time(t).is_some()) {
            Some((_, after)) => rest = after,
            None => {
                out.push('<');
                rest = r;
            }
        }
    }
    out.push_str(rest);
    out.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_and_times() {
        let w = read("[ar:Ada Example]\n[offset:+500]\n[01:15.30][00:12.00]Fog on the pier\r\n[00:20:50]<00:20.50>One <00:21.00>lamp\n[00:30]\n\n");
        assert!(w.timed);
        assert_eq!(w.lines.iter().map(|l| (l.ms, l.text.as_str())).collect::<Vec<_>>(), [(11_500, "Fog on the pier"), (20_000, "One lamp"), (29_500, ""), (74_800, "Fog on the pier")]);
        let w = read("\n[Chorus]\nFog < lamps\n\nOne\n\n");
        assert_eq!((w.timed, w.lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>()), (false, vec!["[Chorus]", "Fog < lamps", "", "One"]));
        for odd in ["", "[", "[]", "[::]", "[99999999999:00]x", "[00:99]x", "<", "<<>>", "[offset:x]", "[é:ü]é", "[-1:00]x"] {
            read(odd);
        }
    }
}
