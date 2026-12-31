//! What people said. It is the only thing here that cannot be found out again, so it has a file of its own, `hand.jsonl`: each change is a line at the end, and the last one counts.

use crate::{Beside, Mark};
use lectusplay_know::{Facts, Sort};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

/// Of which item: its number, its sort, and its files, by which it is found when it has another number one day.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Of {
    pub id: String,
    pub sort: Sort,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<String>,
}

/// A collection somebody made or changed.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Set {
    /// None: those that belong to it by themselves.
    pub members: Option<Vec<String>>,
    pub gone: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Said {
    Facts(Of, Box<Facts>),
    /// Which one it is outside: the place ("none" for none of them, "" for nothing said) and the number there.
    Match(Of, String, String),
    /// Of a file.
    Edition(String, Option<String>),
    Marks(String, Vec<Mark>),
    /// Subtitles somebody brought for a file, all of them.
    Words(String, Vec<Beside>),
    /// Who keeps an episode of a podcast: it is not cleared away.
    Keep(String, BTreeSet<String>),
    /// Files that are one film, all of these groups.
    Joined(Vec<Vec<String>>),
    /// Files that stand alone, all of them.
    Parted(HashSet<String>),
    /// Shows that are one: their names and years. All of these groups.
    Shows(Vec<Vec<String>>),
    Set(String, Set),
}

#[derive(Default)]
pub struct Hand {
    pub facts: HashMap<String, (Of, Facts)>,
    pub matches: HashMap<String, (Of, String, String)>,
    pub editions: HashMap<String, String>,
    pub marks: HashMap<String, Vec<Mark>>,
    pub words: HashMap<String, Vec<Beside>>,
    pub keep: HashMap<String, BTreeSet<String>>,
    pub joined: Vec<Vec<String>>,
    pub parted: HashSet<String>,
    pub shows: Vec<Vec<String>>,
    pub sets: BTreeMap<String, Set>,
    path: PathBuf,
    file: Option<File>,
}

impl Hand {
    pub fn open(dir: &Path) -> io::Result<Hand> {
        let path = dir.join("hand.jsonl");
        let mut h = Hand { path, ..Hand::default() };
        let (mut lines, mut bad) = (0, 0);
        if let Ok(f) = File::open(&h.path) {
            for l in BufReader::new(f).split(b'\n') {
                let l = l?;
                if l.trim_ascii().is_empty() {
                    continue;
                }
                lines += 1;
                match serde_json::from_slice::<Said>(&l) {
                    Ok(s) => h.take(s),
                    // Cut off by a kill, or of a newer Home: the others still count.
                    Err(_) => bad += 1,
                }
            }
        }
        // Mostly old: written anew. Never when a line could not be read, that would lose it.
        if bad == 0 && lines > 200 && lines > h.all().len() * 2 {
            let b: Vec<u8> = h.all().iter().filter_map(|s| serde_json::to_vec(s).ok()).flat_map(|l| [l, b"\n".to_vec()].concat()).collect();
            crate::settings::write_whole(&h.path, &b, false)?;
        }
        let mut f = OpenOptions::new().create(true).append(true).open(&h.path)?;
        // A line that was cut off does not swallow the next one.
        if bad > 0 && fs::read(&h.path)?.last() != Some(&b'\n') {
            f.write_all(b"\n")?;
        }
        h.file = Some(f);
        Ok(h)
    }

    /// Writes it down first: what is not on the disk is not said.
    pub fn say(&mut self, s: Said) -> Result<(), String> {
        let mut l = serde_json::to_vec(&s).map_err(|e| e.to_string())?;
        l.push(b'\n');
        let f = self.file.as_mut().ok_or("The library is closed.")?;
        f.write_all(&l).and_then(|()| f.sync_data()).map_err(|_| "This could not be written down. Is the disk full?".to_string())?;
        self.take(s);
        Ok(())
    }

    /// An item has another number now. What was already said of the new one stays.
    pub fn is_now(&mut self, old: &str, new: &str) {
        let mut l = vec![];
        if let Some((of, f)) = self.facts.get(old) {
            if !self.facts.contains_key(new) {
                l.push(Said::Facts(Of { id: new.into(), ..of.clone() }, Box::new(f.clone())));
            }
            l.push(Said::Facts(of.clone(), Box::default()));
        }
        if let Some((of, from, key)) = self.matches.get(old) {
            if !self.matches.contains_key(new) {
                l.push(Said::Match(Of { id: new.into(), ..of.clone() }, from.clone(), key.clone()));
            }
            l.push(Said::Match(of.clone(), String::new(), String::new()));
        }
        for s in l {
            // On a full disk it counts at least as long as this runs.
            if self.say(s.clone()).is_err() {
                self.take(s);
            }
        }
    }

    fn take(&mut self, s: Said) {
        match s {
            Said::Facts(o, f) if *f == Facts::default() => drop(self.facts.remove(&o.id)),
            Said::Facts(o, f) => drop(self.facts.insert(o.id.clone(), (o, *f))),
            Said::Match(o, from, _) if from.is_empty() => drop(self.matches.remove(&o.id)),
            Said::Match(o, from, key) => drop(self.matches.insert(o.id.clone(), (o, from, key))),
            Said::Edition(f, None) => drop(self.editions.remove(&f)),
            Said::Edition(f, Some(e)) => drop(self.editions.insert(f, e)),
            Said::Marks(f, l) if l.is_empty() => drop(self.marks.remove(&f)),
            Said::Marks(f, l) => drop(self.marks.insert(f, l)),
            Said::Words(f, l) if l.is_empty() => drop(self.words.remove(&f)),
            Said::Words(f, l) => drop(self.words.insert(f, l)),
            Said::Keep(e, l) if l.is_empty() => drop(self.keep.remove(&e)),
            Said::Keep(e, l) => drop(self.keep.insert(e, l)),
            Said::Joined(l) => self.joined = l,
            Said::Parted(l) => self.parted = l,
            Said::Shows(l) => self.shows = l,
            Said::Set(id, s) => drop(self.sets.insert(id, s)),
        }
    }
    fn all(&self) -> Vec<Said> {
        let mut l = vec![Said::Joined(self.joined.clone()), Said::Parted(self.parted.clone()), Said::Shows(self.shows.clone())];
        l.extend(self.facts.values().map(|(o, f)| Said::Facts(o.clone(), Box::new(f.clone()))));
        l.extend(self.matches.values().map(|(o, a, b)| Said::Match(o.clone(), a.clone(), b.clone())));
        l.extend(self.editions.iter().map(|(f, e)| Said::Edition(f.clone(), Some(e.clone()))));
        l.extend(self.marks.iter().map(|(f, m)| Said::Marks(f.clone(), m.clone())));
        l.extend(self.words.iter().map(|(f, w)| Said::Words(f.clone(), w.clone())));
        l.extend(self.keep.iter().map(|(e, w)| Said::Keep(e.clone(), w.clone())));
        l.extend(self.sets.iter().map(|(i, s)| Said::Set(i.clone(), s.clone())));
        l
    }

    /// Whether an NFO speaks of another title than the one somebody chose.
    pub fn is_other(&self, id: &str, f: &Facts) -> bool {
        self.matches.get(id).is_some_and(|(_, from, key)| f.ids.get(from).is_some_and(|k| k != key))
    }
    /// The places that count: none for "none of these".
    pub fn chosen(&self, id: &str) -> Option<(String, String)> {
        self.matches.get(id).filter(|m| m.1 != "none").map(|m| (m.1.clone(), m.2.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stays_and_heals() {
        let d = std::env::temp_dir().join(format!("lp-hand-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        let of = |n: usize| Of { id: format!("{n}"), ..Of::default() };
        let facts = |s: &str| Box::new(Facts { name: Some(s.into()), ..Facts::default() });
        let mut h = Hand::open(&d).unwrap();
        for n in 0..300 {
            h.say(Said::Facts(of(1), facts(&format!("name {n}")))).unwrap();
        }
        h.say(Said::Facts(of(2), facts("x"))).unwrap();
        h.say(Said::Facts(of(2), Box::default())).unwrap();
        h.say(Said::Match(of(3), "none".into(), String::new())).unwrap();
        h.say(Said::Edition("f".into(), Some("Long".into()))).unwrap();
        let size = fs::metadata(d.join("hand.jsonl")).unwrap().len();
        let h = Hand::open(&d).unwrap();
        assert!(fs::metadata(d.join("hand.jsonl")).unwrap().len() < size / 20);
        assert_eq!((h.facts.len(), h.facts["1"].1.name.as_deref(), h.chosen("3"), h.editions["f"].as_str()), (1, Some("name 299"), None, "Long"));
        drop(h);
        // Cut off in the middle, and a line nobody knows.
        let mut b = fs::read(d.join("hand.jsonl")).unwrap();
        b.extend(b"{\"new\":1}\n{\"facts\":[{\"id\":\"9");
        fs::write(d.join("hand.jsonl"), b).unwrap();
        let mut h = Hand::open(&d).unwrap();
        h.say(Said::Facts(of(4), facts("after"))).unwrap();
        let h = Hand::open(&d).unwrap();
        assert_eq!((h.facts.len(), h.facts["4"].1.name.as_deref()), (2, Some("after")));
        let _ = fs::remove_dir_all(&d);
    }
}
