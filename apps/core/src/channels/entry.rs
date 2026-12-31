//! A channel in sixteen letters: enough to find it again by its number, or by its name and guide when the service gave it another number.

use super::Channel;
use crate::records::Json;
use std::collections::{HashMap, HashSet};

const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// Five letters of the number, two of the name, two of the guide, seven of name and guide together; these are dots when only the number counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(super) struct Entry(pub [u8; 16]);

impl Entry {
    pub fn read(s: &str) -> Option<Entry> {
        let b: [u8; 16] = s.as_bytes().try_into().ok()?;
        let good = |b: &[u8]| b.iter().all(|x| LETTERS.contains(x));
        (good(&b[..9]) && (good(&b[9..]) || b[9..] == *b".......")).then_some(Entry(b))
    }
    pub fn text(&self) -> String {
        self.0.iter().map(|b| *b as char).collect()
    }
    /// In which of the 64 records of hidden channels it stands.
    pub fn part(&self) -> char {
        self.0[0] as char
    }
    /// Found by nothing but its number.
    pub fn only_number(mut self) -> Entry {
        self.0[9..].copy_from_slice(b".......");
        self
    }
    fn number(&self) -> [u8; 5] {
        [self.0[0], self.0[1], self.0[2], self.0[3], self.0[4]]
    }
    pub fn name(&self) -> [u8; 7] {
        [self.0[9], self.0[10], self.0[11], self.0[12], self.0[13], self.0[14], self.0[15]]
    }
}

/// FNV-1a with 64 bits, stirred once more at the end so that all of its bits are good.
fn hash<'a>(parts: impl IntoIterator<Item = &'a [u8]>) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for b in parts.into_iter().flatten() {
        h = (h ^ *b as u64).wrapping_mul(0x100_0000_01b3);
    }
    h = (h ^ h >> 33).wrapping_mul(0xff51_afd7_ed55_8ccd);
    h = (h ^ h >> 33).wrapping_mul(0xc4ce_b9fe_1a85_ec53);
    h ^ h >> 33
}
/// The lowest bits, six for each letter, the highest first.
fn letters(h: u64, to: &mut [u8]) {
    let n = to.len();
    for (i, x) in to.iter_mut().enumerate() {
        *x = LETTERS[(h >> (6 * (n - 1 - i)) & 63) as usize];
    }
}

/// Without spaces and signs below them, and with small letters from A to Z.
pub(super) fn tidy(s: &str) -> String {
    s.chars().filter(|c| *c > ' ').map(|c| c.to_ascii_lowercase()).collect()
}

pub(super) fn places(c: &Channel) -> Entry {
    let mut e = [0; 16];
    let name = tidy(c.name) + "\n" + &c.quality.to_string();
    letters(hash([c.id.as_bytes()]), &mut e[..5]);
    letters(hash([name.as_bytes()]), &mut e[5..7]);
    letters(hash([c.guide.as_bytes()]), &mut e[7..9]);
    letters(hash([name.as_bytes(), b"\n", c.guide.as_bytes()]), &mut e[9..]);
    Entry(e)
}
/// These sixteen letters.
pub fn channel_entry(c: &Channel) -> String {
    places(c).text()
}

/// One behind the other; what is none is left out, and what comes twice comes once.
pub(super) fn entries(s: &str) -> Vec<Entry> {
    let mut had = HashSet::new();
    s.as_bytes().as_chunks::<16>().0.iter().filter_map(|b| Entry::read(std::str::from_utf8(b).ok()?)).filter(|e| had.insert(*e)).collect()
}

/// Seventeen letters each: which service of `of`, and the channel. None for seventeen dots and what is no channel.
pub(super) fn pairs(v: &Json, s: &str) -> Vec<Option<(String, Entry)>> {
    let of = v.list("of");
    let one = |b: &[u8; 17]| {
        let Json::Text(sid) = of.get(LETTERS.iter().position(|x| *x == b[0])?)? else { return None };
        Some((sid.clone(), Entry::read(std::str::from_utf8(&b[1..]).ok()?)?))
    };
    s.as_bytes().as_chunks::<17>().0.iter().map(one).collect()
}
/// The other way round. None when they are from more than 64 services.
pub(super) fn write(of: &mut Vec<String>, l: &[Option<&(String, Entry)>]) -> Option<String> {
    let mut o = String::with_capacity(l.len() * 17);
    for x in l {
        let Some((sid, e)) = x else {
            o.push_str(".................");
            continue;
        };
        let i = of.iter().position(|s| s == sid).unwrap_or_else(|| {
            of.push(sid.clone());
            of.len() - 1
        });
        o.push(*LETTERS.get(i)? as char);
        o.push_str(&e.text());
    }
    Some(o)
}

/// Where an entry leads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Found {
    At(u32),
    /// This channel, by its number, but another entry had it already.
    Late(u32),
    No,
}
impl Found {
    pub fn at(&self) -> Option<u32> {
        if let Found::At(i) = self { Some(*i) } else { None }
    }
}

/// By number, and by name and guide.
type Ways = (HashMap<[u8; 5], Vec<u32>>, HashMap<[u8; 7], Vec<u32>>);

/// The channels by their numbers and by their names, for each service.
pub(super) struct Index<'a> {
    pub all: Vec<Option<Entry>>,
    sids: HashMap<&'a str, Ways>,
}
impl<'a> Index<'a> {
    pub fn new(channels: &[Channel<'a>], only: HashSet<&str>) -> Index<'a> {
        let mut ix = Index { all: vec![None; channels.len()], sids: HashMap::new() };
        for (i, c) in channels.iter().enumerate().filter(|c| only.contains(c.1.sid)) {
            let e = places(c);
            let s = ix.sids.entry(c.sid).or_default();
            s.0.entry(e.number()).or_default().push(i as u32);
            s.1.entry(e.name()).or_default().push(i as u32);
            ix.all[i] = Some(e);
        }
        ix
    }

    /// Finds the channel of each entry: first all with the same number, name and guide, then the others by name and guide, then by number and one of the two.
    /// A channel is given once, and the same entry leads to the same one.
    pub fn find<'b>(&self, l: impl Iterator<Item = (&'b str, Entry)>) -> Vec<Found> {
        let l: Vec<(&str, Entry)> = l.collect();
        let mut first: HashMap<(&str, Entry), usize> = HashMap::with_capacity(l.len());
        let which: Vec<usize> = l.iter().enumerate().map(|(i, x)| *first.entry(*x).or_insert(i)).collect();
        let mut out = vec![Found::No; l.len()];
        let mut had = HashSet::with_capacity(l.len());
        for step in 1..=3 {
            for (i, (sid, e)) in l.iter().enumerate() {
                let Some(s) = self.sids.get(sid).filter(|_| which[i] == i && out[i] == Found::No) else { continue };
                let like = |c: &&u32, f: &dyn Fn(&Entry) -> bool| self.all[**c as usize].as_ref().is_some_and(f);
                let numbered = || s.0.get(&e.number()).into_iter().flatten();
                let c = match step {
                    1 => numbered().find(|c| like(c, &|o| o.name() == e.name())),
                    2 => s.1.get(&e.name()).and_then(|l| l.iter().find(|c| !had.contains(*c))),
                    _ => numbered().find(|c| like(c, &|o| o.0[5..7] == e.0[5..7] || o.0[7..9] == e.0[7..9])),
                };
                if let Some(&c) = c {
                    out[i] = if had.insert(c) { Found::At(c) } else { Found::Late(c) };
                }
            }
        }
        for (i, w) in which.iter().enumerate() {
            out[i] = out[*w];
        }
        out
    }
}
