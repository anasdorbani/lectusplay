//! Which channel of a guide a channel may be, by their names.

use crate::java::{is_digit, is_letter_or_digit, plain};

/// A channel of a guide: its id in small letters, and what it is called there.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GuideName {
    pub id: String,
    pub names: Vec<String>,
}

/// Words about the picture, which say nothing of the channel.
const PICTURE: [&str; 13] = ["hd", "fhd", "uhd", "qhd", "sd", "hq", "lq", "4k", "8k", "hevc", "h264", "h265", "50fps"];

/// Letters and digits without what is said of the picture, and its numbers alone: "Harbour TV 2 HD" is "harbourtv2" and "2".
fn read(name: &str) -> (Vec<char>, String) {
    let p = plain(name).replace('+', " plus ");
    let all: Vec<&str> = p.split(|c: char| !is_letter_or_digit(c)).filter(|w| !w.is_empty()).collect();
    let kept: Vec<&str> = all.iter().copied().filter(|w| !PICTURE.contains(w)).collect();
    let l: Vec<char> = if kept.is_empty() { all } else { kept }.concat().chars().collect();
    let numbers = l.split(|c| !is_digit(*c)).filter(|x| !x.is_empty()).map(|x| x.iter().collect::<String>()).collect::<Vec<_>>().join(" ");
    (l, numbers)
}

/// 0 to 100: how many pairs of letters they share, less when their numbers are others.
fn alike(a: &(Vec<char>, String), b: &(Vec<char>, String)) -> u32 {
    if a.0.is_empty() || b.0.is_empty() {
        return 0;
    }
    if a.0 == b.0 {
        return 100;
    }
    let two = |l: &[char]| {
        let mut p: Vec<(char, char)> = l.windows(2).map(|w| (w[0], w[1])).collect();
        p.sort_unstable();
        p
    };
    let (x, y) = (two(&a.0), two(&b.0));
    let (mut i, mut j, mut n) = (0, 0, 0);
    while i < x.len() && j < y.len() {
        match x[i].cmp(&y[j]) {
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
            std::cmp::Ordering::Equal => (i, j, n) = (i + 1, j + 1, n + 1),
        }
    }
    let score = 198 * n / (x.len() + y.len()).max(1) as u32;
    if a.1 == b.1 { score } else { score.saturating_sub(30) }
}

/// The likeliest first, as places in `guide`, each with 0 to 100; what is under 30 is left out. `name` is what the service says.
pub fn suggest_guides(name: &str, guide: &[GuideName]) -> Vec<(u32, u32)> {
    let me = read(name);
    let mut l: Vec<(u32, u32)> = Vec::new();
    for (i, g) in guide.iter().enumerate() {
        // "regatta.uk": the country is not its name.
        let id = g.id.rsplit_once('.').filter(|x| !x.0.is_empty() && x.1.chars().count() <= 3).map_or(g.id.as_str(), |x| x.0);
        let best = g.names.iter().map(String::as_str).chain([id]).map(|n| alike(&me, &read(n))).max().unwrap_or(0);
        if best >= 30 {
            l.push((i as u32, best));
        }
    }
    l.sort_by_key(|x| (std::cmp::Reverse(x.1), x.0));
    l
}
