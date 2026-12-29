//! What the admin lets somebody see: docs/home.md, "Admin". A catalog is made with the limits of who watches, so what is hidden is in no list, search or row of it at all.

use crate::catalog::hash;
use crate::lists::{Entry, List};
use crate::names::{mark, same};
use crate::{Catalog, Category, Kind};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// Categories of one service and kind.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GroupLimit {
    pub service: u16,
    pub kind: Kind,
    /// Only these are shown, and new ones are hidden. Otherwise these are hidden, and new ones shown.
    pub only: bool,
    pub ids: Vec<String>,
}

/// Without any of it everything is shown.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Limits {
    /// The services that are shown; None for all, also later ones.
    pub services: Option<Vec<u16>>,
    pub groups: Vec<GroupLimit>,
    /// The highest age of a film or a show.
    pub age: Option<u8>,
    /// Hides films and shows whose age nobody knows, when there is an `age`.
    pub known_only: bool,
}

impl Limits {
    pub(crate) fn service(&self, id: u16) -> bool {
        self.services.as_ref().is_none_or(|l| l.contains(&id))
    }
    /// Whether titles for adults are out in any case.
    pub(crate) fn young(&self) -> bool {
        self.age.is_some_and(|a| a < 18)
    }
    /// The rules for one list.
    pub(crate) fn of(&self, service: u16) -> Rules<'_> {
        Rules {
            young: self.young(),
            kinds: [Kind::Live, Kind::Movie, Kind::Series].map(|k| self.groups.iter().find(|g| g.service == service && g.kind == k).map(|g| (g.only, g.ids.iter().map(String::as_str).collect()))),
        }
    }
    /// Which rows of a list are too old for them; empty when there is no age.
    pub(crate) fn too_old(&self, l: &List, ages: &Ages) -> Vec<bool> {
        let Some(most) = self.age else { return vec![] };
        crate::catalog::in_pieces(l.rows.len(), |r| r.map(|i| &l.rows[i]).map(|e| e.kind != Kind::Live && ages.of_row(l, e).map_or(self.known_only, |a| a > most)).collect::<Vec<_>>()).concat()
    }
}

pub(crate) struct Rules<'a> {
    young: bool,
    kinds: [Option<(bool, HashSet<&'a str>)>; 3],
}
impl Rules<'_> {
    /// `id` is "" for what has no category: it counts as a new one.
    pub(crate) fn hides(&self, kind: Kind, id: &str) -> bool {
        self.kinds[kind as usize].as_ref().is_some_and(|(only, ids)| ids.contains(id) != *only)
    }
    pub(crate) fn hides_all(&self, c: &Category) -> bool {
        self.young && c.adult || self.hides(c.kind, &c.id)
    }
}

/// From which age films and shows are, by name and year.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ages {
    by: HashMap<u64, Vec<(i16, u8)>>,
}

impl Ages {
    pub fn is_empty(&self) -> bool {
        self.by.is_empty()
    }
    pub fn add(&mut self, name: &str, year: i32, age: u8) {
        let k = same(name);
        if !k.is_empty() {
            self.by.entry(hash(&k)).or_default().push((year as i16, age));
        }
    }
    /// The highest that is known for this name around this year, or of all years when the title does not say its own.
    pub fn of(&self, name: &str, year: i32) -> Option<u8> {
        let l = self.by.get(&hash(&same(name)))?;
        l.iter().filter(|x| year == 0 || (x.0 as i32 - year).abs() <= 1).map(|x| x.1).max()
    }
    /// What the service itself says counts first.
    fn of_row(&self, l: &List, e: &Entry) -> Option<u8> {
        said_age(e.extra).or_else(|| if self.by.is_empty() { None } else { self.of(l.str(e.name), e.year as i32) })
    }
}

const STEPS: [u8; 5] = [0, 7, 12, 16, 18];

/// An age as it stands in the marks of a title, see [`mark::AGE`].
pub(crate) fn age_mark(age: u8) -> u16 {
    (STEPS.iter().position(|s| age <= *s).unwrap_or(4) as u16 + 1) << mark::AGE.trailing_zeros()
}
fn said_age(extra: u16) -> Option<u8> {
    STEPS.get(((extra & mark::AGE) >> mark::AGE.trailing_zeros()).checked_sub(1)? as usize).copied()
}

/// The age in a mark such as "PG-13", "FSK-16", "TV-MA", "12A" or "DE-6"; None for "NR" and what nobody knows.
pub fn age_of(mark: &str) -> Option<u8> {
    let up = mark.trim().to_uppercase();
    let digits: String = up.chars().skip_while(|c| !c.is_ascii_digit()).take_while(char::is_ascii_digit).collect();
    if let Ok(n) = digits.parse::<u32>() {
        return Some(n.min(18) as u8);
    }
    // "US-PG", "CA-R": the country is not the mark.
    let (tv, m) = match up.strip_prefix("TV-") {
        Some(m) => (true, m),
        None => (false, up.split_once(['-', ':', '/']).filter(|(c, m)| c.len() == 2 && c != &"NC" && !m.is_empty()).map_or(up.as_str(), |x| x.1)),
    };
    match m.trim_start_matches("TV-") {
        "G" | "Y" | "U" | "AL" | "L" | "TP" | "T" | "ALL" | "A" | "E" | "TOUS PUBLICS" | "0+" => Some(0),
        "PG" | "GP" => Some(7),
        "M" if !tv => Some(16),
        "R" => Some(16),
        "MA" | "X" | "XXX" => Some(18),
        _ => None,
    }
}

impl Catalog {
    /// How many films and shows nobody knows an age of, and how many there are.
    pub fn unknown_ages(&self, ages: &Ages) -> (u32, u32) {
        let mut n = (0, 0);
        for &i in &self.all {
            let e = self.entry(i);
            if e.kind == Kind::Live {
                continue;
            }
            n.1 += 1;
            if said_age(e.extra).or_else(|| ages.of(self.name(i), e.year as i32)).is_none() {
                n.0 += 1;
            }
        }
        n
    }
}

/// The limits of who watches, together with the ages that are known.
#[derive(Clone, Debug, Default)]
pub struct Limited {
    pub limits: Limits,
    pub ages: Arc<Ages>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks() {
        for (m, a) in [
            ("PG-13", 13),
            ("FSK-16", 16),
            ("DE-6", 6),
            ("12A", 12),
            ("TV-14", 14),
            ("TV-Y7", 7),
            ("NC-17", 17),
            ("G", 0),
            ("U", 0),
            ("US-PG", 7),
            ("CA-R", 16),
            ("TV-MA", 18),
            ("TV-PG", 7),
            ("21", 18),
        ] {
            assert_eq!(age_of(m), Some(a), "{m}");
        }
        assert_eq!((age_of("NR"), age_of(""), age_of("Unrated")), (None, None, None));
        for (a, s) in [(0, 0), (6, 7), (12, 12), (13, 16), (17, 18), (18, 18)] {
            assert_eq!(said_age(age_mark(a) | mark::HEVC), Some(s));
        }
        assert_eq!(said_age(mark::GUESS), None);
    }

    #[test]
    fn by_name_and_year() {
        let mut a = Ages::default();
        a.add("The Copper Gate", 1994, 16);
        a.add("The Copper Gate", 2019, 6);
        assert_eq!((a.of("the copper gate", 1995), a.of("The Copper Gate", 2018), a.of("The Copper Gate", 0)), (Some(16), Some(6), Some(16)));
        assert_eq!((a.of("The Copper Gate", 2005), a.of("Copper", 1994)), (None, None));
    }
}
