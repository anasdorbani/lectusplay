//! Which episodes of a show came last. The lists only say that something changed. The same as News.java.

use crate::Episode;

/// Several that came together, such as a whole season, are one piece of news.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct News {
    /// From one season to another; the same for most.
    pub season: i32,
    pub to: i32,
    /// Episodes of the last season.
    pub first: i32,
    pub last: i32,
    /// In milliseconds since 1970, or 0.
    pub added: i64,
}

impl News {
    /// "S2 E5", "S2 E1–8", "S1–3".
    pub fn brief(&self) -> String {
        if self.to > self.season {
            return format!("S{}–{}", self.season, self.to);
        }
        format!("S{} E{}{}", self.season, self.first, if self.last > self.first { format!("–{}", self.last) } else { String::new() })
    }
}

/// `changed` is when the list says that the show changed, in milliseconds.
pub fn latest(l: &[Episode], changed: i64) -> Option<News> {
    const TOGETHER: i64 = 6 * 3_600_000;
    let max = l.iter().map(|e| e.added).max()?;
    if max == 0 {
        let end = l.iter().rfind(|e| e.season > 0).or(l.last())?; // in order, and specials are not the latest
        return Some(News { season: end.season, to: end.season, first: end.number, last: end.number, added: changed });
    }
    let new: Vec<&Episode> = l.iter().filter(|e| e.added > max - TOGETHER).collect();
    let (mut season, to) = (new.iter().map(|e| e.season).min()?, new.iter().map(|e| e.season).max()?);
    let of = || new.iter().filter(|e| e.season == to).map(|e| e.number);
    if season == 0 && to > 0 {
        season = 1; // everything at once, with its specials
    }
    Some(News { season, to, first: of().min()?, last: of().max()?, added: max })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_came_last() {
        let e = |season, number, added| Episode { season, number, added, ..Default::default() };
        let day = 86_400_000;
        let brief = |l: &[Episode]| latest(l, 5).map(|n| n.brief()).unwrap_or_default();
        assert_eq!(brief(&[e(1, 1, day), e(1, 2, day), e(2, 1, 9 * day)]), "S2 E1");
        assert_eq!(brief(&[e(1, 1, day), e(2, 1, 9 * day), e(2, 2, 9 * day + 1000)]), "S2 E1–2");
        assert_eq!(brief(&[e(0, 1, day), e(1, 1, day), e(2, 1, day)]), "S1–2");
        assert_eq!(latest(&[e(0, 3, 0), e(1, 4, 0)], 5), Some(News { season: 1, to: 1, first: 4, last: 4, added: 5 }));
        assert_eq!(brief(&[]), "");
    }
}
