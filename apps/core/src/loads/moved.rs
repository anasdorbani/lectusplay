//! All of it into another folder or onto a card. Each file is whole in one of the two places at any moment, and is found in either; a stop in the middle goes on at the next start.

use super::fetch::{Cut, PART, ready, sync};
use super::rules::SPARE;
use super::{Loads, MARK, prepare, there};
use crate::Cancel;
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{ErrorKind, Read, Write};
use std::path::Path;

impl Loads {
    /// Everything goes to this folder, and what comes from now on. Says in words why not.
    pub fn choose(&self, place: &Path) -> Result<(), String> {
        let mut s = self.state();
        let (to, from) = (s.root(place), s.root(&s.place));
        if place != s.place && s.was.as_ref().is_some_and(|w| w != place) {
            return Err("Your films are still on their way to the last folder you chose. Try again when they are there.".into());
        }
        let new = !to.exists();
        prepare(&to).map_err(|_| "Nothing can be written there. Choose another folder.".to_string())?;
        if place != s.place {
            let probe = "probe.new";
            let same = fs::write(from.join(probe), "").and_then(|_| fs::rename(from.join(probe), to.join(probe))).is_ok();
            let _ = (fs::remove_file(from.join(probe)), fs::remove_file(to.join(probe)));
            let need: u64 = s.all.values().map(|o| o.have).sum();
            if !same && s.was.is_none() && self.world.free(&to).is_some_and(|f| f < need.saturating_add(SPARE)) {
                if new {
                    let _ = fs::remove_dir_all(&to);
                }
                return Err("There is not enough room for your films there.".into());
            }
            // Back again before all of it was moved: a half film that was left there is older than the one here.
            for id in s.all.keys().filter(|id| from.join(id).join(PART).is_file()) {
                let _ = fs::remove_file(to.join(id).join(PART));
            }
            let had = std::mem::replace(&mut s.place, place.into());
            s.was = Some(had);
            let l = s.places_line();
            s.write(&l);
        }
        drop(s);
        self.ring();
        Ok(())
    }
    /// Whether something still lies where it was before.
    pub fn is_moving(&self) -> bool {
        self.state().was.is_some()
    }

    /// Goes on moving. What somebody watches at the moment stays for the next time.
    pub(super) fn move_on(&self, cancel: &Cancel) -> Result<(), Cut> {
        let (from, to, ids) = {
            let s = self.state();
            let Some(was) = &s.was else { return Ok(()) };
            (s.root(was), s.root(&s.place), s.all.keys().cloned().collect::<Vec<_>>())
        };
        // Without anything in it a card that never comes back holds nobody up.
        let empty = self.state().all.values().all(|o| o.have == 0 && !o.page);
        if !there(&to) || !there(&from) && !empty {
            return Ok(());
        }
        for f in fs::read_dir(from.join("more")).into_iter().flatten().flatten() {
            carry(&f.path(), &to.join("more").join(f.file_name()), cancel)?;
            let _ = fs::remove_file(f.path());
        }
        let mut left = false;
        for id in ids {
            let (a, b) = (from.join(&id), to.join(&id));
            if !a.is_dir() {
                continue;
            }
            fs::create_dir_all(&b).map_err(|_| Cut::Disk)?;
            for f in fs::read_dir(&a).into_iter().flatten().flatten() {
                // The film became whole there meanwhile: its half from before is of no use.
                if f.file_name() == PART && ready(&b).is_some() {
                    continue;
                }
                carry(&f.path(), &b.join(f.file_name()), cancel)?;
            }
            // Under the lock nobody begins to watch it from there.
            let s = self.state();
            if s.in_use(&id) {
                left = true;
            } else {
                let _ = fs::remove_dir_all(&a);
            }
        }
        if !left {
            let mut s = self.state();
            // What nobody knows goes first: once the list forgets this folder, nobody looks into it again.
            for f in fs::read_dir(&from).into_iter().flatten().flatten().filter(|f| f.file_name() != MARK) {
                let _ = fs::remove_dir_all(f.path());
            }
            s.was = None;
            let l = s.places_line();
            s.write(&l);
            drop(s);
            let _ = fs::remove_dir_all(&from);
            self.world.changed();
        }
        Ok(())
    }
}

/// Copies one file and looks whether it arrived. `a` stays; within one disk it is only given another name.
fn carry(a: &Path, b: &Path, cancel: &Cancel) -> Result<(), Cut> {
    // A name here means that it was whole.
    if b.exists() || a.extension().is_some_and(|e| e == "new") {
        return Ok(());
    }
    // A second name for the same file; whoever watches it notices nothing.
    if fs::hard_link(a, b).is_ok() {
        return Ok(());
    }
    let new = b.with_file_name(format!("{}.new", b.file_name().unwrap_or_default().to_string_lossy()));
    let r = copy(a, &new, cancel).and_then(|_| fs::rename(&new, b).map_err(|_| Cut::Disk));
    if r.is_err() {
        let _ = fs::remove_file(&new);
    } else if let Some(d) = b.parent() {
        sync(d);
    }
    r
}
fn copy(a: &Path, b: &Path, cancel: &Cancel) -> Result<(), Cut> {
    let full = |e: std::io::Error| if e.kind() == ErrorKind::StorageFull { Cut::Full } else { Cut::Disk };
    let sum = |f: &Path, to: Option<&mut File>| -> Result<Vec<u8>, Cut> {
        let (mut f, mut to, mut h, mut p) = (File::open(f).map_err(|_| Cut::Disk)?, to, Sha256::new(), vec![0; 1 << 18]);
        loop {
            if cancel.is_cancelled() {
                return Err(Cut::Stopped);
            }
            let n = f.read(&mut p).map_err(|_| Cut::Disk)?;
            if n == 0 {
                return Ok(h.finalize().to_vec());
            }
            h.update(&p[..n]);
            if let Some(to) = &mut to {
                to.write_all(&p[..n]).map_err(full)?;
            }
        }
    };
    let mut to = File::create(b).map_err(full)?;
    let had = sum(a, Some(&mut to))?;
    to.sync_all().map_err(full)?;
    drop(to);
    if sum(b, None)? == had { Ok(()) } else { Err(Cut::Disk) }
}
