//! How sure it is that something found is what was asked for. Better unsure than wrong: whoever is unsure asks a person.

use crate::Found;
use crate::tidy::Key;

#[derive(Clone, Debug, Default)]
pub struct Candidate {
    pub found: Found,
    /// All its names: translated, original and others.
    pub names: Vec<String>,
    /// How well known, about 1 for what everybody knows. Only compared with others from the same place.
    pub known: f32,
}

/// From here on nobody has to be asked.
pub const SURE: f32 = 0.75;
/// Two that differ by less are equally good.
const NEAR: f32 = 0.015;
const UNSURE: f32 = 0.6;

fn mark(name: &Key, year: i32, c: &Candidate) -> f32 {
    let best = |l: &mut dyn Iterator<Item = &String>| l.map(|n| name.like(&Key::of(n))).fold(0.0, f32::max);
    // What it is called in some other language counts a little less: "Dracula" is one name of "Drácula", but the name of another film.
    let mut like = best(&mut [&c.found.name, &c.found.original].into_iter()).max(0.98 * best(&mut c.names.iter()));
    if like < 0.9 && c.known < 0.06 {
        // A subtitle nobody asked for, of something hardly anybody knows.
        like *= 0.9;
    }
    // Films come out a year later elsewhere; two years apart is another film.
    like * match (year, c.found.year) {
        (0, _) => 0.85,
        (_, 0) => 0.7,
        (a, b) => match (a - b).abs() {
            0 => 1.0,
            1 => 0.88,
            2 => 0.6,
            _ => 0.35,
        },
    }
}

/// The best first, each with how sure it is.
pub fn judge(name: &str, year: i32, l: Vec<Candidate>) -> Vec<Found> {
    let key = Key::of(name);
    let mut l: Vec<(f32, Candidate)> = l.into_iter().map(|c| (mark(&key, year, &c), c)).collect();
    l.sort_by(|a, b| b.0.total_cmp(&a.0).then(b.1.known.total_cmp(&a.1.known)));
    let best = l.first().map_or(0.0, |x| x.0);
    let tied = l.iter().take_while(|x| best - x.0 < NEAR).count();
    l[..tied].sort_by(|a, b| b.1.known.total_cmp(&a.1.known));
    if tied > 1 {
        // The same name twice: only sure when nearly everybody means the first. Without a year that must be very clear.
        let much = if year == 0 { 8.0 } else { 3.0 };
        let clear = l[0].1.known + 0.02 >= much * (l[1].1.known + 0.02);
        for x in &mut l[clear as usize..tied] {
            x.0 = x.0.min(UNSURE);
        }
    }
    l.into_iter().map(|(sure, c)| Found { sure, ..c.found }).collect()
}

/// Several that fit equally well: another place that knows only one of them does not settle it.
pub fn is_tied(l: &[Found]) -> bool {
    l.len() > 1 && l[..2].iter().all(|f| f.sure == UNSURE)
}
pub fn is_sure(l: &[Found]) -> bool {
    l.first().is_some_and(|f| f.sure >= SURE)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn film(name: &str, year: i32, known: f32) -> Candidate {
        Candidate { found: Found { name: name.into(), year, ..Default::default() }, known, ..Default::default() }
    }
    fn first(name: &str, year: i32, l: &[Candidate]) -> (i32, bool) {
        let l = judge(name, year, l.to_vec());
        (l[0].year, is_sure(&l))
    }

    #[test]
    fn remakes() {
        let l = [film("Nosferatu", 1922, 1.2), film("Nosferatu the Vampyre", 1979, 0.8), film("Nosferatu", 2024, 0.8)];
        assert_eq!(first("Nosferatu", 1922, &l), (1922, true));
        assert_eq!(first("Nosferatu", 2024, &l), (2024, true));
        assert_eq!(first("Nosferatu", 1923, &l), (1922, true), "a year apart is the same film");
        assert!(!first("Nosferatu", 1979, &l).1, "it is there, but under another name");
        assert!(!first("Nosferatu", 0, &l).1, "without a year it can be two");
        assert!(!first("Nosferatu", 1950, &l).1, "a remake is not it");
        let mut l = l;
        l[1].names.push("Nosferatu".into());
        assert_eq!(first("Nosferatu", 1979, &l), (1979, true), "one of its names");
    }

    #[test]
    fn twins() {
        // Two films of one year: the English and the Spanish one.
        let l = [film("Drácula", 1931, 0.4), film("Dracula", 1931, 1.6)];
        assert_eq!(first("Dracula", 1931, &l), (1931, true));
        assert_eq!(judge("Dracula", 1931, l.to_vec())[0].name, "Dracula");
        assert_eq!(judge("Drácula", 1931, l.to_vec())[0].name, "Drácula");
        let mut l = l;
        l[0].names.push("Dracula".into());
        assert_eq!(judge("Dracula", 1931, l.to_vec())[0].name, "Dracula");
        assert_eq!(first("Dracula", 1931, &l), (1931, true), "one of its other names");
        let l = [film("Fog Signal", 1950, 0.2), film("Fog Signal", 1950, 0.2)];
        let f = judge("Fog Signal", 1950, l.to_vec());
        assert!(!is_sure(&f) && is_tied(&f));
        // One that everybody knows, and one that nobody does.
        assert_eq!(first("Fog Signal", 0, &[film("Fog Signal", 2003, 0.0), film("Fog Signal", 1950, 1.0)]), (1950, true));
    }

    #[test]
    fn subtitles_and_years() {
        let lodger = film("The Lodger: A Story of the London Fog", 1927, 0.7);
        let l = [film("The Lodger", 1944, 0.16), film("The Lodger", 2009, 0.18), lodger.clone()];
        assert_eq!(first("The Lodger", 1927, &l), (1927, true));
        assert_eq!(first("Lodger, The", 1944, &l), (1944, true));
        assert!(!first("The Lodger", 0, &l).1);
        assert!(!first("The Lodger", 0, &[lodger]).1, "only a part of its name, and no year");
        assert!(!first("Metropolis", 2010, &[film("Metropolis: Behind the Lamps", 2010, 0.0)]).1, "about it, not it");
        assert!(first("Metropolis", 0, &[film("Metropolis", 1927, 1.3)]).1);
        assert!(!first("Metropolis", 1927, &[film("Metropolis", 0, 0.0)]).1);
        assert!(judge("x", 0, vec![]).is_empty());
    }
}
