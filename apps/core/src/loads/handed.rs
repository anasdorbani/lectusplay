//! An app that sleeps fetches nothing, but an iPhone goes on for it when it is asked for one whole file at a time (URLSession).
//! So files that lie ready are handed to the system, and what it brought is added to what is here. The queue leaves them alone until then.

use super::fetch::{PART, kind_of, sync};
use super::work::first_of;
use super::{Loads, line, there};
use crate::Cancel;
use crate::records::number;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// One file for the system to fetch.
#[derive(Clone, Debug, PartialEq)]
pub struct LoadHanded {
    pub id: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    /// So much is here: it asks for the rest ("Range"), if it is still the same file ("If-Range").
    pub have: u64,
    pub tag: String,
}

impl Loads {
    /// Everything that needs nobody's work any more: a server has it ready, and it fits. What comes at the moment stops first.
    pub fn hand_over(&self, cancel: &Cancel) -> Vec<LoadHanded> {
        if !self.may_come() {
            return vec![];
        }
        let ids: Vec<String> = {
            let mut s = self.state();
            if !there(&s.root(&s.place)) {
                return vec![];
            }
            let l: Vec<_> = s.all.iter().filter(|(id, o)| o.here == 0 && o.failed.is_empty() && o.making.is_none() && !s.handed.contains_key(*id)).map(|(id, o)| (id.clone(), o.have)).collect();
            s.handed.extend(l.iter().cloned());
            l.into_iter().map(|x| x.0).collect()
        };
        let _one = super::lock(&self.one);
        let mut all = vec![];
        for id in ids {
            let one = self.state().all.get(&id).cloned();
            // A TV service counts screens, so nothing of it is fetched behind anybody's back.
            let from = one.filter(|o| o.here == 0 && !cancel.is_cancelled()).and_then(|o| {
                let m = self.world.server(o.of.service, &first_of(&o))?.ok()?;
                let ready = (!m.is_home() || o.asked) && self.fits_beside(&id, &o);
                ready.then(|| m.load_from(o.of.item(), &o.remote, cancel).ok()).flatten().map(|f| (f, o))
            });
            let mut s = self.state();
            let Some((f, o)) = from else {
                s.handed.remove(&id);
                continue;
            };
            s.handed.insert(id.clone(), o.have);
            let headers = f.headers.into_iter().chain((!f.agent.is_empty()).then(|| ("User-Agent".to_string(), f.agent))).collect();
            all.push(LoadHanded { id, url: f.url, headers, have: o.have, tag: o.tag });
        }
        self.world.changed();
        all
    }

    /// The system still has these, and is so far with them; those it does not name any more are the queue's again.
    pub fn handed(&self, all: &[(String, u64)]) {
        self.state().handed = all.iter().cloned().collect();
        self.ring();
    }

    /// The system brought a file: the rest of one, or all of it. `range` is its "Content-Range". False when it is of no use; then it is fetched as usual.
    /// What is left of the file itself is the caller's to throw away.
    pub fn taken(&self, id: &str, file: &Path, code: u16, range: &str, tag: &str) -> bool {
        let _one = super::lock(&self.one);
        let good = self.add_to(id, file, code, range, tag).is_some();
        self.state().handed.remove(id);
        self.ring();
        good
    }

    fn add_to(&self, id: &str, file: &Path, code: u16, range: &str, tag: &str) -> Option<()> {
        let (o, dir) = {
            let s = self.state();
            (s.all.get(id).filter(|o| o.here == 0).cloned()?, s.root(&s.place).join(id))
        };
        let tag = tag.trim_start_matches("W/");
        let mut new = File::open(file).ok()?;
        let long = new.metadata().ok()?.len();
        let (from, bytes) = match code {
            200 => (0, long),
            206 => {
                let (a, all) = range.strip_prefix("bytes ")?.split_once('/')?;
                (a.split('-').next()?.parse().ok()?, all.parse().ok()?)
            }
            _ => return None,
        };
        if from != 0 && (from > o.have || o.tag.is_empty() || tag != o.tag || bytes != o.bytes) || from + long != bytes {
            return None;
        }
        let end = if from == 0 {
            let mut b = [0; 400];
            let n = new.read(&mut b).ok()?;
            new.seek(SeekFrom::Start(0)).ok()?;
            kind_of(&b[..n])?.to_string()
        } else {
            o.end.clone()
        };
        fs::create_dir_all(&dir).ok()?;
        // All of it is only moved, so that it needs no room twice.
        let copied = if from == 0 && fs::rename(file, dir.join(PART)).is_ok() {
            new.sync_all()
        } else {
            let mut f = OpenOptions::new().write(true).create(true).truncate(false).open(dir.join(PART)).ok()?;
            if f.metadata().ok()?.len() < from {
                return None;
            }
            f.set_len(from).and_then(|_| f.seek(SeekFrom::Start(from))).ok()?;
            std::io::copy(&mut new, &mut f).and_then(|_| f.sync_all())
        };
        sync(&dir);
        let mut s = self.state();
        let had = s.all.get_mut(id).filter(|x| x.born == o.born)?;
        // A full disk: what was there before is still good.
        (had.have, had.bytes, had.tag, had.end) = if copied.is_ok() { (bytes, bytes, tag.into(), end) } else { (from, bytes, tag.into(), end) };
        (had.again, had.tries, had.waits) = (None, 0, "");
        let have = had.have;
        s.keep(id);
        s.write(&line(&format!("have|{id}"), number(have)));
        copied.ok().map(drop)
    }
}
