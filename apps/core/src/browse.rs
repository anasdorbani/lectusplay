//! What the pages for movies and shows open with, and what their filters leave. The same as Catalog.front, Catalog.forYou and BrowseScreen.fits of the TV app.

use crate::{Catalog, Filter, GENRES, Kind, LANGUAGES, Order, Title};
use std::cmp::Reverse;
use std::collections::HashSet;

/// Genres that say nothing about a title.
fn vague(g: usize) -> bool {
    matches!(GENRES[g], "Movies" | "General")
}
fn clear(genres: u32) -> u32 {
    (0..GENRES.len()).filter(|&g| genres >> g & 1 == 1 && !vague(g)).fold(0, |a, g| a | 1 << g)
}

/// What to leave out besides [`Filter`]; 0 is for anything.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Fits {
    /// 1 only what is there in 4K, 2 in HD or better.
    pub quality: u8,
    /// 1 the 2020s, 2 the 2010s, 3 the 2000s, 4 older.
    pub year: u8,
    /// 1 six and up, 2 seven, 3 eight.
    pub rating: u8,
}

/// A page as it opens.
#[derive(Clone, Debug, Default)]
pub struct Front {
    pub rated: Vec<Title>,
    pub newest: Vec<Title>,
    /// The kinds there are, the largest first: a place in [`GENRES`], how many, and the newest of it.
    pub genres: Vec<(u8, u32, Vec<Title>)>,
    /// A place in [`LANGUAGES`] and how many, the largest first.
    pub languages: Vec<(u8, u32)>,
}

impl Catalog {
    fn fits(&self, i: u32, f: &Fits) -> bool {
        let n = &self.nodes[i as usize];
        let year = match f.year {
            0 => true,
            1 => n.year >= 2020,
            2 => n.year / 10 == 201,
            3 => n.year / 10 == 200,
            _ => n.year > 0 && n.year < 2000,
        };
        year && (f.rating == 0 || n.rating >= 5.0 + f.rating as f32)
    }

    /// Titles that fit, a page at a time, and how many there are in all. Quality and language have to be found in one version.
    pub fn browse(&self, f: &Filter, fits: &Fits, from: usize, most: usize) -> (Vec<Title>, usize) {
        let mut l = self.filtered(f);
        l.retain(|&i| {
            !self.entry(i).adult
                && self.fits(i, fits)
                && (fits.quality == 0
                    || self.chain(i).any(|v| (if fits.quality == 1 { self.entry(v).quality == 4 } else { self.entry(v).quality >= 2 }) && f.language.is_none_or(|x| self.entry(v).language == x)))
        });
        (l.iter().skip(from).take(most).map(|&i| self.title(i)).collect(), l.len())
    }

    /// How many titles each category has; a title with several versions counts once.
    pub fn category_sizes(&self, kind: Kind) -> Vec<u32> {
        let mut n = vec![0u32; self.categories().len()];
        for i in self.filtered(&Filter { kind, ..Default::default() }) {
            if self.entry(i).adult {
                continue;
            }
            let mut cats: Vec<i32> = self.chain(i).map(|v| self.nodes[v as usize].cat).filter(|&c| c >= 0).collect();
            cats.sort_unstable();
            cats.dedup();
            for c in cats {
                n[c as usize] += 1;
            }
        }
        n
    }

    /// The rows of a page, with so many titles in each.
    pub fn front(&self, kind: Kind, row: usize) -> Front {
        let mut l = self.filtered(&Filter { kind, order: Order::Rating, ..Default::default() });
        l.retain(|&i| !self.entry(i).adult);
        let titles = |l: &[u32]| l.iter().take(row).map(|&i| self.title(i)).collect::<Vec<_>>();
        let rated = titles(&l);
        l.sort_by_key(|&i| Reverse(self.nodes[i as usize].added));
        let mut genres: Vec<(u8, u32, Vec<Title>)> = (0..GENRES.len())
            .filter(|&g| !vague(g))
            .filter_map(|g| {
                let of: Vec<u32> = l.iter().copied().filter(|&i| self.nodes[i as usize].genres >> g & 1 == 1).collect();
                (!of.is_empty()).then(|| (g as u8, of.len() as u32, titles(&of)))
            })
            .collect();
        genres.sort_by_key(|g| Reverse(g.1));
        let mut n = vec![0u32; LANGUAGES.len()];
        for &i in &l {
            let mut had = 0u128;
            for v in self.chain(i) {
                let x = self.entry(v).language as usize;
                if x > 0 && x < n.len() && had >> x & 1 == 0 {
                    had |= 1 << x;
                    n[x] += 1;
                }
            }
        }
        let mut languages: Vec<_> = n.into_iter().enumerate().filter(|x| x.1 > 0).map(|(i, n)| (i as u8, n)).collect();
        languages.sort_by_key(|x| Reverse(x.1));
        Front { rated, newest: titles(&l), genres, languages }
    }

    /// Close to what was watched or saved: the same kinds, the time it is from, its language, and how well it is rated. Nothing without `seen`.
    pub fn for_you(&self, seen: &[u32], kind: Kind, most: usize) -> Vec<Title> {
        let seen: Vec<u32> = seen.iter().copied().filter(|&i| (i as usize) < self.nodes.len()).take(30).collect();
        let Some(&first) = seen.first() else { return vec![] };
        let all = seen.len() as f32;
        let mut weight = [0f32; GENRES.len()];
        let (mut years, mut dated, mut same) = (0i32, 0i32, 0usize);
        let language = self.entry(first).language;
        for &i in &seen {
            let n = &self.nodes[i as usize];
            let g = clear(n.genres);
            for (k, w) in weight.iter_mut().enumerate() {
                if g >> k & 1 == 1 {
                    *w += 1.0 / g.count_ones() as f32 / all;
                }
            }
            if n.year > 0 {
                years += n.year as i32;
                dated += 1;
            }
            same += (self.entry(i).language == language) as usize;
        }
        let not: HashSet<u32> = seen.iter().filter_map(|&i| self.head(i)).map(|t| t.number).collect();
        let mut l: Vec<(i64, u32)> = self
            .filtered(&Filter { kind, ..Default::default() })
            .into_iter()
            .filter(|i| !not.contains(i) && !self.entry(*i).adult)
            .map(|i| {
                let n = &self.nodes[i as usize];
                let g = clear(n.genres);
                let mut s = n.rating * 0.04;
                for (k, w) in weight.iter().enumerate() {
                    if g >> k & 1 == 1 {
                        s += w / (g.count_ones() as f32).sqrt();
                    }
                }
                if dated > 0 && n.year > 0 {
                    s += 0.3 - 0.01 * (n.year as i32 - years / dated).abs().min(30) as f32;
                }
                if same * 2 > seen.len() && self.chain(i).any(|v| self.entry(v).language == language) {
                    s += 0.15;
                }
                (-(s * 10000.0).round() as i64, i)
            })
            .collect();
        l.sort_unstable();
        l.into_iter().take(most).map(|(_, i)| self.title(i)).collect()
    }
}
