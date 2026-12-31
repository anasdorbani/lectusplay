//! When a recording is done: packed, named and put into its folder, looked through for adverts; and room for the next ones.

use crate::feed::World;
use crate::recorder::{All, DAY, GB, LEAST};
use crate::source::held;
use crate::tape::{Stand, Tape};
use crate::types::*;
use crate::{files, same, words};
use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering::SeqCst;
use std::time::Duration;

impl All {
    /// The thread that finishes recordings, and looks for adverts when it has nothing else to do.
    pub(crate) fn finish(self: &Arc<Self>) {
        while !self.over.load(SeqCst) {
            let next = held(&self.after).pop_front();
            if let Some(id) = next {
                self.pack(&id);
                self.dirty.store(true, SeqCst);
                self.poke();
                continue;
            }
            if !self.look_for_adverts() {
                std::thread::sleep(Duration::from_millis(100));
            }
        }
    }

    pub(crate) fn pack(&self, id: &str) {
        let (r, rule, set) = {
            let s = held(&self.state);
            let Some(r) = s.recordings.get(id).cloned() else { return };
            let rule = s.rules.iter().find(|x| x.id == r.rule).cloned();
            (r, rule, s.set.clone())
        };
        let kind = rule.as_ref().map_or(Kind::Once, |r| r.kind);
        let zone = words::zone(&set.zone);
        let from = PathBuf::from(&r.file);
        let stop = || self.over.load(SeqCst);
        // Home stopped when it was there, but before it was written down.
        let there = !r.going.is_empty() && Path::new(&r.going).is_file();
        let to = if there {
            PathBuf::from(&r.going)
        } else {
            let from = self.named(&from);
            let size = fs::metadata(&from).map_or(0, |m| m.len());
            let room = (self.free)(&from).is_none_or(|f| f > size + size / 10 + LEAST);
            let packed = self.tools.as_ref().filter(|_| set.pack && room).and_then(|t| files::pack(t, &from, &r.airing.title, &stop).ok());
            if stop() {
                return;
            }
            let from = packed.unwrap_or(from);
            let to = files::target(&from, &self.folder(&set), &files::place(&r.airing, kind, &zone));
            held(&self.state).keep(Recording { going: to.to_string_lossy().into_owned(), ..r.clone() });
            if files::settle(&from, &to).is_err() {
                // It stays where it is, and is there to be watched.
                from
            } else {
                to
            }
        };
        if there || to.starts_with(self.folder(&set)) {
            let own = PathBuf::from(&r.file);
            [own.with_extension("ts"), own.with_extension("mp4"), own.with_extension("aac"), own.with_extension("mkv")].iter().filter(|p| **p != to).for_each(|p| drop(fs::remove_file(p)));
        }
        let _ = files::write_whole(&to.with_extension("nfo"), files::nfo(&r, kind, &zone).as_bytes());
        self.picture(&r, &to);
        let c = |r: &Recording| r.missing + r.late.saturating_sub(((r.airing.start - r.from) / 1000).max(0) as u32);
        let mend = !r.past && !r.stopped && c(&r) > 30 && self.archive(&r.airing.sid, &r.airing.channel) as i64 * DAY > self.now() - r.airing.start;
        let mut s = held(&self.state);
        // Somebody may have changed something meanwhile, or deleted it.
        let Some(now) = s.recordings.get(id).filter(|x| x.state == State::Packing).cloned() else {
            drop(s);
            files::delete(&to, &self.folder(&set));
            return;
        };
        let bytes = fs::metadata(&to).map_or(r.bytes, |m| m.len());
        s.keep(Recording { state: State::Done, file: to.to_string_lossy().into_owned(), going: String::new(), bytes, mend, ..now });
        drop(s);
        self.home.told(Event::Done { id: id.into(), file: to });
        self.older(&r, rule.as_ref());
    }

    /// With the end that fits to what is in it.
    pub(crate) fn named(&self, p: &Path) -> PathBuf {
        let mut b = vec![];
        let _ = fs::File::open(p).and_then(|f| io::Read::read_to_end(&mut io::Read::take(f, 16), &mut b));
        let to = p.with_extension(files::end_of(&b));
        if to != p && fs::rename(p, &to).is_ok() { to } else { p.into() }
    }

    pub(crate) fn picture(&self, r: &Recording, beside: &Path) {
        if r.airing.picture.is_empty() {
            return;
        }
        let Some(s) = self.source(&r.airing.sid) else { return };
        let a = crate::source::Address { url: r.airing.picture.clone(), agent: "LectusPlay".into(), headers: vec![] };
        let Ok(p) = s.open(&a, "", &self.cancel) else { return };
        let mut b = vec![];
        if p.code == 200
            && io::Read::read_to_end(&mut io::Read::take(p, 12 << 20), &mut b).is_ok()
            && let Some(end) = files::picture_end(&b)
        {
            let stem = beside.with_extension("");
            let _ = files::write_whole(&PathBuf::from(format!("{}-thumb.{end}", stem.display())), &b);
        }
    }

    /// Only so many of a series, and no worse one of the same episode.
    pub(crate) fn older(&self, r: &Recording, rule: Option<&Rule>) {
        let Some(rule) = rule.filter(|x| x.kind == Kind::Series) else { return };
        let gone: Vec<String> = {
            let s = held(&self.state);
            let mut l: Vec<&Recording> = s.recordings.values().filter(|x| x.rule == r.rule && x.state == State::Done && !x.keep).collect();
            l.sort_by_key(|x| std::cmp::Reverse(x.airing.start));
            let worse = l.iter().filter(|x| x.id != r.id && x.poor() && !r.poor() && same::episode(&x.airing, &r.airing));
            let many = l.iter().skip(if rule.keep == 0 { usize::MAX } else { rule.keep as usize });
            worse.chain(many).map(|x| x.id.clone()).collect()
        };
        for id in &gone {
            self.delete(id);
        }
    }

    /// What was missing came from the past: the better one stays.
    pub(crate) fn mended(&self, id: &str, t: &Arc<Tape>, is: &Stand) {
        let given_up = held(&self.again).remove(&t.id);
        let mut s = held(&self.state);
        let Some(mut r) = s.recordings.get(id).cloned() else { return drop(fs::remove_file(&t.path)) };
        if given_up || r.state != State::Done {
            return drop(fs::remove_file(&t.path));
        }
        r.mend = false;
        if is.seconds < r.length as f64 + 10. {
            let _ = fs::remove_file(&t.path);
            return s.keep(r);
        }
        let old = PathBuf::from(&r.file);
        let path = t.path.with_file_name(format!("{id}.ts"));
        if fs::rename(&t.path, &path).is_err() {
            return s.keep(r);
        }
        r.past = true;
        self.learn(&mut r, is);
        (r.late, r.holes, r.words, r.marks, r.looked) = (0, vec![], String::new(), vec![], false);
        (r.state, r.file) = (State::Packing, path.to_string_lossy().into_owned());
        let set = s.set.clone();
        s.keep(r);
        drop(s);
        files::delete(&old, &self.folder(&set));
        self.home.told(Event::Deleted(old));
        held(&self.after).push_back(id.into());
    }

    pub(crate) fn look_for_adverts(&self) -> bool {
        let Some(t) = &self.tools else { return false };
        let r = {
            let s = held(&self.state);
            let l = s.recordings.values().filter(|r| s.set.adverts && r.state == State::Done && !r.looked && !r.mend);
            l.max_by_key(|r| r.ended).cloned()
        };
        let Some(r) = r else { return false };
        let stop = || self.over.load(SeqCst) || !held(&self.after).is_empty();
        let found = crate::adverts::find(t, Path::new(&r.file), r.length as f64, &stop);
        if stop() {
            return true;
        }
        let mut s = held(&self.state);
        if let Some(x) = s.recordings.get(&r.id).filter(|x| x.file == r.file).cloned() {
            s.keep(Recording { looked: true, marks: found.unwrap_or_default(), ..x });
        }
        drop(s);
        self.home.told(Event::Changed);
        true
    }

    // ---- room

    /// Bytes: what recordings take, and what is free.
    pub fn space(&self) -> (u64, Option<u64>) {
        let set = self.set();
        let there = held(&self.state).recordings.values().filter(|r| matches!(r.state, State::Done | State::Packing)).map(|r| r.bytes).sum::<u64>();
        let now = held(&self.tapes).values().map(|t| t.bytes()).sum::<u64>();
        (there + now, (self.free)(&self.folder(&set)))
    }

    /// Deletes the oldest that everybody has seen until there is room, `more` bytes besides what the settings want. False when that does not help.
    pub(crate) fn make_room(&self, more: u64) -> bool {
        let set = self.set();
        let mut unseen: HashSet<String> = HashSet::new();
        loop {
            let (used, free) = self.space();
            let fits = (set.limit == 0 || used + more < set.limit as u64 * GB) && free.is_none_or(|f| f > (set.free as u64 * GB).max(LEAST) + more);
            if fits {
                return true;
            }
            let mut l: Vec<Recording> = held(&self.state).recordings.values().filter(|r| r.state == State::Done && !r.keep && !unseen.contains(&r.id)).cloned().collect();
            l.sort_by_key(|r| r.ended);
            let Some(r) = l.into_iter().find(|r| self.home.seen(r) || !unseen.insert(r.id.clone())) else { return false };
            if !self.delete(&r.id) {
                unseen.insert(r.id);
            }
        }
    }

    /// The files go; that it was there is remembered.
    pub fn delete(&self, id: &str) -> bool {
        let (r, set) = {
            let s = held(&self.state);
            let Some(r) = s.recordings.get(id).cloned() else { return false };
            (r, s.set.clone())
        };
        let file = PathBuf::from(&r.file);
        if !r.file.is_empty() && !files::delete(&file, &self.folder(&set)) {
            return false;
        }
        let failed = r.state == State::Failed;
        {
            let mut s = held(&self.state);
            if failed {
                s.forget(id);
            } else {
                s.keep(Recording { state: State::Gone, file: String::new(), going: String::new(), bytes: 0, mend: false, marks: vec![], ended: self.now(), ..r });
            }
        }
        if !failed {
            self.home.told(Event::Deleted(file));
        }
        self.dirty.store(true, SeqCst);
        true
    }

    pub(crate) fn tidy(&self, now: i64) {
        let (old, long): (Vec<String>, Vec<String>) = {
            let s = held(&self.state);
            let of = |f: &dyn Fn(&&Recording) -> bool| s.recordings.values().filter(f).map(|r| r.id.clone()).collect();
            (
                of(&|r| r.state == State::Done && !r.keep && r.until > 0 && r.until < now),
                of(&|r| matches!(r.state, State::Gone | State::Failed) && r.to.max(r.ended) < now - if r.state == State::Gone { 400 } else { 30 } * DAY),
            )
        };
        for id in &old {
            self.delete(id);
        }
        long.iter().for_each(|id| held(&self.state).forget(id));
        // Somebody took a file away without telling. When all are gone at once it is rather the disk that is away, and nothing is lost.
        let set = self.set();
        if self.hidden(&set).is_dir() {
            let folder = self.folder(&set);
            let there: Vec<(String, bool)> = {
                let s = held(&self.state);
                let l = s.recordings.values().filter(|r| r.state == State::Done && Path::new(&r.file).starts_with(&folder));
                l.map(|r| (r.id.clone(), Path::new(&r.file).exists())).collect()
            };
            let lost: Vec<&String> = there.iter().filter(|x| !x.1).map(|x| &x.0).collect();
            if there.len() > 1 && lost.len() == there.len() {
                return;
            }
            for id in lost {
                self.delete(id);
            }
        }
    }
}
