//! The search over a catalog: names first and exactly, then people and kinds, and spelling mistakes only when nothing has the words as they are. The same as in Catalog.java.

use crate::catalog::{Catalog, hash, in_pieces};
use crate::java::{is_letter_or_digit, plain};
use crate::names::{asked, same};
use crate::words::{is_quote, spelt, split};
use crate::{Kind, Title};
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

/// A title that was found.
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub title: Title,
    /// 0 the very title, 1 it but for "The", 2 begins with the words, 3 has them all, 4 and 5 the same while the last word is being typed, 6 a person, 7 a kind.
    pub level: u8,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    /// By name.
    pub hits: Vec<Hit>,
    /// Apart from those, the titles with an actor, a director or a kind of that name.
    pub others: Vec<Hit>,
    /// What the words were taken to mean, when they were misspelt.
    pub instead: Option<String>,
}

/// Which kinds to look through.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kinds {
    pub live: bool,
    pub movies: bool,
    pub series: bool,
}

impl Kinds {
    pub const ALL: Kinds = Kinds { live: true, movies: true, series: true };
    fn has(self, k: Kind) -> bool {
        match k {
            Kind::Live => self.live,
            Kind::Movie => self.movies,
            Kind::Series => self.series,
        }
    }
}

type Set = LazyLock<HashSet<&'static str>>;
static SMALL: Set = LazyLock::new(|| "a an the of in on at to for with and or from le la les l un une de du des d et el los las y il lo gli i der die das und".split(' ').collect());
static ARTICLE: Set = LazyLock::new(|| "a an the le la les l el los las il lo gli i der die das".split(' ').collect());

/// Words in order, so that all with the same beginning are next to each other. One text and one row of numbers for all of them.
#[derive(Default)]
struct Words {
    text: String,
    /// Where each word begins, and one more.
    at: Vec<u32>,
    titles: Vec<u32>,
    from: Vec<u32>,
}

impl Words {
    fn new(pieces: Vec<HashMap<String, Vec<u32>>>) -> Words {
        let mut l: Vec<(String, Vec<u32>)> = pieces.into_iter().flatten().collect();
        // The pieces are in order, and sorting keeps that among equal words.
        l.sort_by(|a, b| a.0.cmp(&b.0));
        let mut w = Words { text: String::with_capacity(l.iter().map(|x| x.0.len()).sum()), titles: Vec::with_capacity(l.iter().map(|x| x.1.len()).sum()), ..Words::default() };
        let mut last: Option<&str> = None;
        for (x, titles) in &l {
            if last != Some(x) {
                w.at.push(w.text.len() as u32);
                w.from.push(w.titles.len() as u32);
                w.text.push_str(x);
                last = Some(x);
            }
            w.titles.extend(titles);
        }
        w.at.push(w.text.len() as u32);
        w.from.push(w.titles.len() as u32);
        w.at.shrink_to_fit();
        w.from.shrink_to_fit();
        w.text.shrink_to_fit();
        w
    }
    fn len(&self) -> usize {
        self.at.len().saturating_sub(1)
    }
    fn word(&self, i: usize) -> &str {
        &self.text[self.at[i] as usize..self.at[i + 1] as usize]
    }
    fn used(&self, i: usize) -> &[u32] {
        &self.titles[self.from[i] as usize..self.from[i + 1] as usize]
    }
    /// The first word that is not before this one.
    fn place(&self, w: &str) -> usize {
        let (mut a, mut b) = (0, self.len());
        while a < b {
            let m = (a + b) / 2;
            if self.word(m) < w { a = m + 1 } else { b = m }
        }
        a
    }
    fn has(&self, w: &str) -> bool {
        let i = self.place(w);
        i < self.len() && self.word(i) == w
    }
    fn begins(&self, w: &str) -> bool {
        let i = self.place(w);
        i < self.len() && self.word(i).starts_with(w)
    }
    /// Notes in which titles a word is, or a word that begins like it.
    fn mark(&self, w: &str, bit: u32, whole: &mut [u32], begun: Option<&mut [u32]>) {
        let mut i = self.place(w);
        if i < self.len() && self.word(i) == w {
            self.used(i).iter().for_each(|&n| whole[n as usize] |= bit);
            i += 1;
        }
        if let Some(begun) = begun {
            let from = i;
            while i < self.len() && self.word(i).starts_with(w) {
                i += 1;
            }
            self.titles[self.from[from] as usize..self.from[i] as usize].iter().for_each(|&n| begun[n as usize] |= bit);
        }
    }
    fn memory(&self) -> usize {
        self.text.capacity() + (self.at.capacity() + self.titles.capacity() + self.from.capacity()) * 4
    }
}

/// Every word used in names, and in the names of actors and directors, with the titles that have it.
pub(crate) struct Index {
    words: Words,
    people: Words,
}

impl Index {
    fn new(c: &Catalog) -> Index {
        fn add(m: &mut HashMap<String, Vec<u32>>, w: String, n: u32) {
            let l = m.entry(w).or_default();
            if l.last() != Some(&n) {
                l.push(n);
            }
        }
        let words = in_pieces(c.all.len(), |r| {
            let mut m = HashMap::new();
            for n in r {
                let t = c.all[n];
                spelt(c.name(t)).into_iter().for_each(|w| add(&mut m, w, n as u32));
                if c.nodes[t as usize].kind != Kind::Live {
                    c.chain(t).skip(1).filter(|&v| c.name(v) != c.name(t)).for_each(|v| spelt(c.name(v)).into_iter().for_each(|w| add(&mut m, w, n as u32)));
                }
            }
            m
        });
        let mut done = vec![false; c.all.len()];
        let mut m = HashMap::new();
        for i in c.as_sent() {
            let n = c.nodes[i as usize].head;
            let who = c.people(i);
            if !who.is_empty() && !std::mem::replace(&mut done[n as usize], true) {
                split(who).into_iter().for_each(|w| add(&mut m, w, n));
            }
        }
        Index { words: Words::new(words), people: Words::new(vec![m]) }
    }
    pub fn memory(&self) -> usize {
        self.words.memory() + self.people.memory()
    }
}

impl Catalog {
    fn index(&self) -> &Index {
        self.index.get_or_init(|| Index::new(self))
    }

    /// Makes the words to search by, which takes about as long as the catalog itself. Whoever searches before that waits for it.
    pub fn prepare_search(&self) {
        self.index();
    }

    /// The titles called that, the closest name first.
    pub fn search(&self, query: &str, kinds: Kinds, most: usize) -> Found {
        let mut q = split(query);
        if q.is_empty() || self.all.is_empty() {
            return Found::default();
        }
        q.truncate(30);
        if let Some(f) = self.find(&q, kinds, most) {
            return f;
        }
        let strong: Vec<String> = q.iter().filter(|w| !SMALL.contains(w.as_str())).cloned().collect();
        if !strong.is_empty()
            && strong.len() < q.len()
            && let Some(f) = self.find(&strong, kinds, most)
        {
            return f;
        }
        let x = self.index();
        let mut tries: Vec<Vec<String>> = vec![Vec::new()];
        let mut changed = false;
        for (i, w) in q.iter().enumerate() {
            let last = i == q.len() - 1;
            if w.chars().count() < 4 || x.words.has(w) || x.people.has(w) || last && (x.words.begins(w) || x.people.begins(w)) {
                tries.iter_mut().for_each(|t| t.push(w.clone()));
                continue;
            }
            let near = self.near(w, last);
            if near.is_empty() {
                return Found::default();
            }
            changed = true;
            tries = tries.iter().flat_map(|t| near.iter().map(move |x| [t.as_slice(), std::slice::from_ref(x)].concat())).take(12).collect();
        }
        if changed {
            for t in &tries {
                if let Some(mut f) = self.find(t, kinds, most) {
                    f.instead = Some(t.join(" "));
                    return f;
                }
            }
        }
        Found::default()
    }

    /// Known words one or two letters away, the closest and most used first.
    fn near(&self, w: &str, typing: bool) -> Vec<String> {
        let w: Vec<char> = w.chars().collect();
        let a = w.len();
        let allowed = if a >= 8 { 2 } else { 1 };
        let mut l: Vec<(i32, &str)> = Vec::new();
        let mut o: Vec<char> = Vec::new();
        let index = self.index();
        for x in [&index.words, &index.people] {
            for i in 0..x.len() {
                let word = x.word(i);
                let mut c = word.chars();
                let (Some(c0), Some(c1)) = (c.next(), c.next()) else { continue };
                if c0 != w[0] && c1 != w[1] && c0 != w[1] && c1 != w[0] {
                    continue;
                }
                o.clear();
                o.extend(word.chars());
                let b = o.len();
                if b < 3 || b < a - allowed {
                    continue;
                }
                let mut d = if b <= a + allowed { steps(&w, &o, allowed) } else { allowed + 1 };
                if d > allowed && typing && a >= 5 && b > a && steps(&w, &o[..a], 1) <= 1 {
                    d = allowed; // half a word, with a mistake in it
                }
                if d <= allowed {
                    l.push((d as i32 * 1000 + if c0 == w[0] { 0 } else { 500 } - x.used(i).len().min(400) as i32, word));
                }
            }
        }
        l.sort_by_key(|x| x.0);
        let mut out: Vec<String> = Vec::new();
        for (_, o) in l {
            if out.len() < 5 && !out.iter().any(|x| x == o) {
                out.push(o.into());
            }
        }
        out
    }

    fn find(&self, q: &[String], kinds: Kinds, most: usize) -> Option<Found> {
        let index = self.index();
        let n = self.all.len();
        let full = ((1u64 << q.len()) - 1) as u32;
        let last = q.last()?;
        let whole = q.concat();
        let line: Vec<char> = q.join(" ").chars().collect();
        let (mut has, mut begun) = (vec![0u32; n], vec![0u32; n]);
        for (i, w) in q.iter().enumerate() {
            index.words.mark(w, 1 << i, &mut has, (i == q.len() - 1).then_some(&mut begun[..]));
            // "loki 2021": the year is not in the name.
            if q.len() > 1 && (2..=4).contains(&w.len()) && (w.starts_with("19") || w.starts_with("20")) && w.bytes().all(|b| b.is_ascii_digit()) {
                let by = [100, 10, 1][w.len() - 2];
                let y: i32 = w.parse().unwrap_or(0);
                for (k, &t) in self.all.iter().enumerate() {
                    if self.nodes[t as usize].year as i32 / by == y {
                        has[k] |= 1 << i;
                    }
                }
            }
        }
        let wanted_hash = hash(&whole);
        let from = self.called.partition_point(|x| x.0 < wanted_hash);
        let also: HashSet<u32> = self.called[from..].iter().take_while(|x| x.0 == wanted_hash).map(|x| x.1).collect();
        let rank = |r: std::ops::Range<usize>| {
            let mut rank: Vec<(u64, u32)> = Vec::new();
            for k in r {
                let words = has[k] == full;
                let typing = !words && has[k] | begun[k] == full;
                let other = also.contains(&(k as u32)) && self.is_called(self.all[k], &whole);
                let equal = other || self.hashes[k] == wanted_hash;
                if !words && !typing && !equal {
                    continue;
                }
                let t = self.all[k];
                if !kinds.has(self.nodes[t as usize].kind) {
                    continue;
                }
                let name = self.name(t);
                let mut level = if other || equal && same(name) == whole {
                    0
                } else if words {
                    3
                } else if typing {
                    5
                } else {
                    continue;
                };
                if level > 0 {
                    level = match begins(name, &line) {
                        1 if words => 1,
                        3 => 4,
                        1 | 2 if words => 2,
                        _ => level,
                    };
                }
                rank.push((self.order(t, level), k as u32));
            }
            top(&mut rank, most);
            rank
        };
        let mut hits = in_pieces(n, rank).concat();
        top(&mut hits, most);

        // Actors, directors and kinds, only when the words are not just a few letters.
        let (mut genres, mut only, mut kind) = (0, 0u8, true);
        for w in q {
            match w.as_str() {
                "movie" | "movies" | "film" | "films" => only |= 2,
                "show" | "shows" | "series" => only |= 4,
                "channel" | "channels" => only |= 1,
                w => {
                    let g = asked(w);
                    kind &= g != 0;
                    genres |= g;
                }
            }
        }
        kind &= genres != 0;
        let long = last.chars().count() > 2;
        let mut others: Vec<(u64, u32)> = Vec::new();
        if kind || long || q.len() > 1 {
            begun.fill(0);
            let mut who = vec![0u32; n];
            if long || q.len() > 1 {
                for (i, w) in q.iter().enumerate() {
                    index.people.mark(w, 1 << i, &mut who, (long && i == q.len() - 1).then_some(&mut begun[..]));
                }
            }
            for (k, &t) in self.all.iter().enumerate() {
                let by = who[k] | begun[k] == full;
                let node = &self.nodes[t as usize];
                if !by && !(kind && node.genres & genres != 0) || !kinds.has(node.kind) || has[k] | if by { 0 } else { begun[k] } == full || only != 0 && only >> node.kind as u8 & 1 == 0 {
                    continue;
                }
                others.push((self.order(t, if by { 6 } else { 7 }), k as u32));
            }
            top(&mut others, 40 + hits.len());
        }
        let had: HashSet<u32> = hits.iter().map(|h| h.1).collect();
        others.retain(|x| !had.contains(&x.1));
        others.truncate(most.min(40));
        if hits.is_empty() && others.is_empty() {
            return None;
        }
        let show = |l: Vec<(u64, u32)>| l.into_iter().map(|(r, k)| Hit { title: self.title(self.all[k as usize]), level: (r >> 58) as u8 }).collect();
        Some(Found { hits: show(hits), others: show(others), instead: None })
    }

    /// One number to sort by: how close the name is, then the best rated, then the newest.
    fn order(&self, t: u32, level: u64) -> u64 {
        let n = &self.nodes[t as usize];
        let rating = (1000 - ((n.rating * 100.0 + 0.5).floor() as i64).clamp(0, 1000)) as u64;
        let year = (4095 - (n.year as i64).clamp(0, 4095)) as u64;
        let added = (65535 - (n.added as i64 / 86400).clamp(0, 65535)) as u64;
        level << 58 | rating << 48 | year << 36 | added << 20
    }
}

/// The first few in order; the rest is not needed.
fn top(l: &mut Vec<(u64, u32)>, most: usize) {
    if l.len() > most {
        if most > 0 {
            l.select_nth_unstable(most - 1);
        }
        l.truncate(most);
    }
    l.sort_unstable();
}

/// 1 when a name is these words but for "The", 2 when it begins with them, 3 when the last one goes on, 0 for no.
fn begins(name: &str, line: &[char]) -> u8 {
    let f = name.chars().next().map_or(' ', |c| c.to_lowercase().next().unwrap_or(c));
    if f.is_ascii_alphanumeric() && f != line[0] && !"atledig".contains(f) {
        return 0; // most are done here
    }
    if name.is_ascii() {
        let b = name.as_bytes();
        begins_in(b.len(), |i| b[i].to_ascii_lowercase() as char, line)
    } else {
        let s: Vec<char> = plain(name).chars().collect();
        begins_in(s.len(), |i| s[i], line)
    }
}

fn begins_in(n: usize, at: impl Fn(usize) -> char, line: &[char]) -> u8 {
    let mut from = 0;
    for k in 0..2 {
        while from < n && !is_letter_or_digit(at(from)) {
            from += 1;
        }
        let (mut i, mut j, mut gap) = (from, 0, false);
        while i < n && j < line.len() {
            let c = at(i);
            if is_quote(c) {
                i += 1;
                continue;
            }
            if !is_letter_or_digit(c) {
                gap = true;
                i += 1;
                continue;
            }
            if gap {
                if line[j] != ' ' {
                    break;
                }
                j += 1;
            }
            gap = false;
            if line.get(j) != Some(&c) {
                break;
            }
            j += 1;
            i += 1;
        }
        if j == line.len() {
            while i < n && is_quote(at(i)) {
                i += 1;
            }
            if i < n && is_letter_or_digit(at(i)) {
                return 3;
            }
            while i < n && !is_letter_or_digit(at(i)) {
                i += 1;
            }
            return if i == n && k == 1 { 1 } else { 2 };
        }
        let mut e = from;
        let mut word = String::new();
        while e < n && e - from < 4 && is_letter_or_digit(at(e)) {
            word.push(at(e));
            e += 1;
        }
        if e == n || e - from > 3 || !ARTICLE.contains(word.as_str()) {
            return 0;
        }
        from = e;
    }
    0
}

/// Letters to add, drop, change or swap to get from one word to the other.
fn steps(a: &[char], b: &[char], limit: usize) -> usize {
    let n = b.len();
    let (mut before, mut last, mut now) = (vec![0; n + 1], (0..=n).collect::<Vec<usize>>(), vec![0; n + 1]);
    for i in 1..=a.len() {
        now[0] = i;
        let mut low = i;
        for j in 1..=n {
            let c = (a[i - 1] != b[j - 1]) as usize;
            let mut v = (last[j] + 1).min(now[j - 1] + 1).min(last[j - 1] + c);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                v = v.min(before[j - 2] + 1);
            }
            now[j] = v;
            low = low.min(v);
        }
        if low > limit {
            return limit + 1;
        }
        std::mem::swap(&mut before, &mut last);
        std::mem::swap(&mut last, &mut now);
    }
    last[n]
}

/// How well a line of text answers a search, for short lists such as history: all words must be there, the last one may be half typed.
pub fn search_score(query: &str, text: &str) -> f32 {
    let (q, w) = (split(query), spelt(text));
    if q.is_empty() {
        return 0.0;
    }
    let mut whole = true;
    for (i, x) in q.iter().enumerate() {
        if w.contains(x) {
            continue;
        }
        whole = false;
        let some = q.len() > 1 && SMALL.contains(x.as_str()) || i == q.len() - 1 && w.iter().any(|y| y.starts_with(x.as_str()));
        if !some {
            return 0.0;
        }
    }
    match (same(text).starts_with(&q.concat()), whole) {
        (true, true) => 1.0,
        (true, false) => 0.95,
        (false, true) => 0.9,
        (false, false) => 0.8,
    }
}
