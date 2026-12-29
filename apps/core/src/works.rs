//! Which titles are the same work under another name. A service lists a show once for each language, each time as it is called there:
//! "Harbour Lights" and "Luces del puerto". They are one when TMDB has one number for them, when they show the same poster,
//! or when the same people play in them in the same year and only the language differs. The same rules as in Works.java of the TV app.

use crate::java::len16;
use crate::names::{MANY, group_key, mark, same};
use crate::{Catalog, Kind};
use std::collections::HashMap;

/// More titles than this with one picture: it stands for "no picture".
const COMMON: usize = 12;

#[derive(PartialEq, Eq, Hash)]
enum Clue<'a> {
    Tmdb(u32),
    Picture(&'a str),
    People(i16, String),
}

/// What tells a picture from all others. Files from TMDB have a long name of their own, which is the same at every size and in every copy;
/// a short one such as "12.jpg" only counts with its whole address.
fn picture(url: &str) -> Option<&str> {
    if !url.starts_with("http") {
        return None;
    }
    let path = url.split('?').next().unwrap_or(url);
    let file = path.rsplit('/').next().unwrap_or("");
    let stem = file.rsplit_once('.').map_or(file, |x| if x.0.is_empty() { file } else { x.0 });
    let mixed = || {
        let rest: String = stem.chars().skip(1).collect();
        rest != rest.to_lowercase() && rest != rest.to_uppercase()
    };
    if stem.len() >= 20 && stem.chars().all(char::is_alphanumeric) && stem.chars().any(char::is_alphabetic) && (stem.bytes().any(|b| b.is_ascii_digit()) || mixed()) {
        return Some(stem);
    }
    Some(if file.contains('.') { path } else { url })
}

/// The first three who play in it, or nothing when fewer are named: one comedian can have two shows in a year.
fn people(s: &str) -> Option<String> {
    let s: String = s.chars().take(90).collect();
    let l: Vec<String> = s.splitn(4, ',').take(3).map(same).collect();
    (l.len() == 3 && l.iter().all(|x| len16(x) > 2)).then(|| l.join("/"))
}

fn digits(s: &str) -> impl Iterator<Item = char> + '_ {
    s.chars().filter(|c| c.is_numeric())
}

fn root(up: &mut [usize], mut g: usize) -> usize {
    while up[g] != g {
        up[g] = up[up[g]];
        g = up[g];
    }
    g
}

impl Catalog {
    /// The groups, with those of one work put together: each keeps the place of its first.
    pub(crate) fn works(&self, groups: Vec<Vec<u32>>) -> Vec<Vec<u32>> {
        let mut by: [HashMap<(Kind, Clue), Vec<usize>>; 3] = Default::default();
        for (g, l) in groups.iter().enumerate() {
            for &t in l {
                let (e, n) = (self.entry(t), &self.nodes[t as usize]);
                let clues = [
                    (e.archive > 0).then_some(Clue::Tmdb(e.archive)),
                    picture(self.icon(t)).map(Clue::Picture),
                    if n.year > 0 { people(self.people(t)).map(|p| Clue::People(n.year, p)) } else { None },
                ];
                for (m, c) in by.iter_mut().zip(clues) {
                    let Some(c) = c else { continue };
                    let l = m.entry((n.kind, c)).or_default();
                    if l.last() != Some(&g) && l.len() <= COMMON {
                        l.push(g);
                    }
                }
            }
        }
        let mut up: Vec<usize> = (0..groups.len()).collect();
        let mut any = false;
        for (which, m) in by.into_iter().enumerate() {
            let mut runs: Vec<Vec<usize>> = m.into_values().filter(|l| l.len() > 1).collect();
            runs.sort_unstable();
            for mut l in runs {
                l.iter_mut().for_each(|g| *g = root(&mut up, *g));
                l.sort_unstable();
                l.dedup();
                if l.len() > COMMON {
                    continue;
                }
                for (x, &a) in l.iter().enumerate() {
                    for &b in &l[x + 1..] {
                        let (p, q) = (root(&mut up, a), root(&mut up, b));
                        if p != q && self.fit(&groups[a], &groups[b], which == 2) {
                            up[p.max(q)] = p.min(q);
                            any = true;
                        }
                    }
                }
            }
        }
        if !any {
            return groups;
        }
        let mut out: Vec<Vec<u32>> = Vec::with_capacity(groups.len());
        let mut to = vec![0; groups.len()];
        for (g, l) in groups.into_iter().enumerate() {
            let r = root(&mut up, g);
            if r == g {
                to[g] = out.len();
                out.push(l);
            } else {
                out[to[r]].extend(l);
            }
        }
        out
    }

    /// Nothing speaks against it. "Part 1" and "Part 2" may share a poster, and so may an old film and the new one of that name.
    fn fit(&self, a: &[u32], b: &[u32], translated: bool) -> bool {
        const LANDS: u16 = mark::US | mark::UK | mark::AU;
        // The year that is sure: the date beside a show may be that of its latest season.
        let sure = |l: &[u32]| {
            l.iter().find(|&&t| self.nodes[t as usize].year > 0 && (self.entry(t).kind == Kind::Movie || self.entry(t).extra & mark::GUESS == 0)).map_or(0, |&t| self.nodes[t as usize].year)
        };
        let (i, j) = (sure(a), sure(b));
        let (x, y) = (self.entry(a[0]).extra & LANDS, self.entry(b[0]).extra & LANDS);
        let language = |t: &u32| self.entry(*t).language;
        digits(self.name(a[0])).eq(digits(self.name(b[0])))
            && !(i > 0 && j > 0 && (i - j).abs() > 1)
            && (x == 0 || y == 0 || x == y)
            && (!translated || a.iter().chain(b).all(|t| language(t) > 0) && !b.iter().any(|t| a.iter().any(|u| language(u) == language(t))))
    }

    /// The first of a title: in the language this person wants most, and of those one with a picture.
    pub(crate) fn first_of(&self, l: &mut [u32], languages: &[u8]) {
        let turn = |t: &u32| {
            let e = self.entry(*t);
            let r = match e.language {
                MANY => languages.len(),
                0 => languages.len() + 1,
                x => languages.iter().position(|&y| y == x).unwrap_or(languages.len() + 2),
            };
            (r, self.icon(*t).is_empty())
        };
        if let Some(best) = (0..l.len()).min_by_key(|&i| turn(&l[i])) {
            l[..=best].rotate_right(1);
        }
    }

    pub(crate) fn same_name(&self, a: u32, b: u32) -> bool {
        group_key(self.name(a)) == group_key(self.name(b))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures() {
        let long = "aB3dE5fG7hJ9kL1mN3pQ5rS7tU9";
        assert_eq!(picture(&format!("http://a.example/t/p/w342/{long}.jpg")), Some(long));
        assert_eq!(picture(&format!("https://b.example/x/{long}.png?v=2")), Some(long));
        assert_eq!(picture("http://a.example/12.jpg?x=1"), Some("http://a.example/12.jpg"));
        assert_ne!(picture("http://a.example/12.jpg"), picture("http://b.example/12.jpg"));
        assert_eq!(picture("http://a.example/Items/7/Primary?tag=1"), Some("http://a.example/Items/7/Primary?tag=1"));
        assert_eq!(picture(""), None);
    }
}
