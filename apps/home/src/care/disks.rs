//! Whether there is room: on the disk with the data, with the backups and with the recordings. Folders of films may be full, Home writes nothing there.

use crate::web::Home;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::Path;

const GB: u64 = 1 << 30;

#[derive(Clone, Debug, PartialEq)]
pub struct Disk {
    /// "data", "backups" or "recordings"; one disk has the name of the last of them.
    pub place: &'static str,
    pub free: u64,
    pub all: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum How {
    Good,
    Low,
    Full,
}
impl Disk {
    fn how(&self) -> How {
        match self.free {
            f if f < GB.min(self.all / 50) => How::Full,
            f if f < (10 * GB).min(self.all / 10) => How::Low,
            _ => How::Good,
        }
    }
    /// Good again only with some more, so that it does not go back and forth.
    fn roomy(&self) -> bool {
        Disk { free: self.free / 5 * 4, ..self.clone() }.how() == How::Good
    }
    fn words(&self) -> String {
        let n = self.free as f64 / GB as f64;
        if n < 1.0 { format!("{} MB", self.free >> 20) } else { format!("{n:.1} GB") }
    }
}

pub fn list(home: &Home) -> Vec<Disk> {
    let data = &home.care.data;
    let mut l: Vec<(&'static str, std::path::PathBuf)> = vec![("data", data.clone()), ("backups", home.care.folder())];
    l.extend(home.taped.get().map(|r| ("recordings", r.folder())));
    let mut o: Vec<Disk> = vec![];
    for (place, at) in l {
        let Some(d) = of(place, &at) else { continue };
        // The same disk, as far as anybody can tell.
        o.retain(|x| (x.all, x.free >> 24) != (d.all, d.free >> 24));
        o.push(d);
    }
    o
}
fn of(place: &'static str, at: &Path) -> Option<Disk> {
    let at = at.ancestors().find(|p| p.exists())?;
    let s = fs4::statvfs(at).ok()?;
    Some(Disk { place, free: s.available_space(), all: s.total_space() }).filter(|d| d.all > 0)
}

/// What was said about each last.
#[derive(Default)]
pub struct Said(BTreeMap<&'static str, How>);
impl Said {
    pub fn look(&mut self, l: &[Disk]) -> Vec<(&'static str, Value)> {
        let mut o = vec![];
        for d in l {
            let had = self.0.get(d.place).copied().unwrap_or(How::Good);
            let new = d.how();
            let what = match new {
                How::Good if had > How::Good && d.roomy() => "disk_good",
                How::Low if had < How::Low => "disk",
                How::Full if had < How::Full => "disk_full",
                _ => continue,
            };
            self.0.insert(d.place, new);
            o.push((what, json!({"place": d.place, "free": d.words(), "bytes": d.free})));
        }
        o
    }
}

/// `GET /v1/care/disks`
pub fn answer(home: &Home) -> Value {
    let of = |d: &Disk| {
        let how = d.how();
        json!({"place": d.place, "free": d.free, "all": d.all, "state": match how { How::Good => "good", How::Low => "low", How::Full => "full" }})
    };
    json!({"disks": list(home).iter().map(of).collect::<Vec<_>>()})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn said_once() {
        let mut s = Said::default();
        let mut look = |free: u64, all: u64| s.look(&[Disk { place: "recordings", free, all }]).into_iter().map(|x| (x.0, x.1["free"].as_str().unwrap().to_string())).collect::<Vec<_>>();
        let is = |w: &'static str, f: &str| vec![(w, f.to_string())];
        assert_eq!(look(500 * GB, 4000 * GB), []);
        assert_eq!(look(9 * GB, 4000 * GB), is("disk", "9.0 GB"));
        assert_eq!((look(8 * GB, 4000 * GB), look(11 * GB, 4000 * GB)), (vec![], vec![]));
        assert_eq!(look(GB / 2, 4000 * GB), is("disk_full", "512 MB"));
        assert_eq!(look(5 * GB, 4000 * GB), []);
        assert_eq!(look(100 * GB, 4000 * GB), is("disk_good", "100.0 GB"));
        // A small card is not low all the time.
        assert_eq!(look(4 * GB, 32 * GB), []);
        assert_eq!(look(3 * GB, 32 * GB), is("disk", "3.0 GB"));
    }
}
