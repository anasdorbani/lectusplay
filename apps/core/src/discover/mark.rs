//! One mark of one place, on the scale of that place. None is ever worked out from another.
use super::*;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mark {
    /// "TMDB", "IMDb". For the mean of what a place says about single episodes it says so: "Mean of 24 episodes at TVmaze".
    pub from: String,
    /// As the place writes it: "8.3", "82%", "A-".
    pub mark: String,
    /// The same as a number, and the highest there is: 8.3 of 10. Both 0 for letters.
    pub value: f32,
    pub of: f32,
    /// How many people gave it, or 0 when that is not said.
    pub votes: i32,
}

impl Mark {
    /// What Home or a service says as a number. TMDB and Trakt write theirs in percent.
    pub fn told(from: &str, value: f32, of: f32, votes: i32) -> Option<Mark> {
        if from.trim().is_empty() || !value.is_finite() || value <= 0.0 || value > of || !(of == 10.0 || of == 100.0) {
            return None;
        }
        let whole = value * 100.0 / of;
        let mark = match from {
            "Metacritic" => format!("{whole:.0}"),
            _ if of == 100.0 || matches!(from, "TMDB" | "Trakt") => format!("{whole:.0}%"),
            _ => format!("{value:.1}"),
        };
        Some(Mark::new(from, mark, votes.max(0)))
    }
    /// From 0 to 10, to compare; 0 when it is written in letters.
    pub fn ten(&self) -> f32 {
        if self.of > 0.0 { self.value * 10.0 / self.of } else { 0.0 }
    }
    pub fn new(from: &str, mark: impl Into<String>, votes: i32) -> Mark {
        let mark = mark.into();
        let of = if mark.ends_with('%') || from == "Metacritic" { 100.0 } else { 10.0 };
        let value = mark.trim_end_matches('%').parse::<f32>().ok().filter(|v| (0.0..=of).contains(v));
        Mark { from: from.into(), mark, value: value.unwrap_or(0.0), of: if value.is_some() { of } else { 0.0 }, votes }
    }
    /// One of ten, as TVmaze and IMDb write it, or None for nothing.
    pub(super) fn of_ten(from: &str, j: Option<&Json>, k: &str, votes: i32) -> Option<Mark> {
        let v = j.map_or(0.0, |j| number(j, k));
        (v > 0.0 && v <= 10.0).then(|| Mark::new(from, format!("{v:.1}"), votes))
    }
    /// The same as TMDB and Trakt write it on their pages: in percent.
    pub(super) fn percent(from: &str, j: &Json, k: &str, votes: &str) -> Option<Mark> {
        let (v, n) = (number(j, k), j.int(votes, 0));
        (v > 0.0 && v <= 10.0 && (n > 0 || j.get(votes).is_none())).then(|| Mark::new(from, format!("{}%", (v * 10.0).round()), n))
    }
}

/// Always in the same order, each place once: the first that says something counts.
pub fn sorted(l: impl IntoIterator<Item = Mark>) -> Vec<Mark> {
    const ORDER: [&str; 7] = ["Rotten Tomatoes", "IMDb", "Metacritic", "TMDB", "TVmaze", "Trakt", "CinemaScore"];
    let mut o: Vec<Mark> = vec![];
    for m in l {
        if !o.iter().any(|x| x.from == m.from) {
            o.push(m);
        }
    }
    o.sort_by_key(|m| ORDER.iter().position(|n| *n == m.from).unwrap_or(ORDER.len()));
    o
}

/// Adds whom to thank, each once.
pub(super) fn thank(from: &mut Vec<String>, who: &str) {
    if !from.iter().any(|f| f == who) {
        from.push(who.into());
    }
}
