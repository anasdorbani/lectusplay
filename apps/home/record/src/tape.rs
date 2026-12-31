//! One recording while it is written: a file that grows, with one clock, and what is missing in it.

use crate::source::held;
use crate::ts::Joint;
use crate::types::Hole;
use std::fs::{File, OpenOptions};
use std::io::{self, BufWriter, ErrorKind, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering::SeqCst};
use std::time::{Duration, Instant};

/// What a file has to say to be gone on with.
const ENDS: u64 = 188 * 4000;

pub struct Tape {
    /// Of its recording.
    pub id: String,
    pub path: PathBuf,
    /// When it ends. A programme may take longer.
    pub to: AtomicI64,
    stopped: AtomicBool,
    bytes: AtomicU64,
    inner: Mutex<Inner>,
}

struct Inner {
    /// None once it is over.
    file: Option<BufWriter<File>>,
    joint: Joint,
    /// When something came first and last; 0 for never.
    began: i64,
    last: i64,
    /// The connection broke, and nothing came since.
    broke: bool,
    missing: i64,
    holes: Vec<Hole>,
    wrote: Instant,
    words: String,
}

/// How it stands.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stand {
    pub bytes: u64,
    pub began: i64,
    pub last: i64,
    pub seconds: f64,
    /// Milliseconds.
    pub missing: i64,
    pub holes: Vec<Hole>,
    pub words: String,
    pub over: bool,
    pub broke: bool,
    pub is_ts: bool,
}

impl Tape {
    /// Goes on with the file when there is one: `last` is when something came into it.
    pub fn open(id: &str, path: &Path, to: i64, before: Stand) -> io::Result<Tape> {
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d)?;
        }
        let mut f = OpenOptions::new().read(true).write(true).create(true).truncate(false).open(path)?;
        let mut len = f.metadata()?.len();
        let mut joint = Joint::default();
        if len > 0 {
            let mut head = vec![];
            (&mut f).take(ENDS).read_to_end(&mut head)?;
            // Half a packet at the end goes.
            if crate::ts::is_ts(&head) {
                len = len / 188 * 188;
                f.set_len(len)?;
            }
            let mut tail = vec![];
            f.seek(SeekFrom::Start(len.saturating_sub(ENDS) / 188 * 188))?;
            (&mut f).take(ENDS).read_to_end(&mut tail)?;
            joint = Joint::after(&head, &tail);
        }
        f.seek(SeekFrom::Start(len))?;
        let inner = Inner {
            file: Some(BufWriter::with_capacity(1 << 18, f)),
            joint,
            began: if len > 0 { before.began } else { 0 },
            last: if len > 0 { before.last } else { 0 },
            broke: len > 0,
            missing: before.missing,
            holes: before.holes,
            wrote: Instant::now(),
            words: String::new(),
        };
        Ok(Tape { id: id.into(), path: path.into(), to: AtomicI64::new(to), stopped: AtomicBool::new(false), bytes: AtomicU64::new(len), inner: Mutex::new(inner) })
    }

    pub fn stop(&self) {
        self.stopped.store(true, SeqCst);
    }
    /// Whether it wants no more.
    pub fn full(&self, now: i64) -> bool {
        self.stopped.load(SeqCst) || now >= self.to.load(SeqCst) || held(&self.inner).file.is_none()
    }

    pub fn stand(&self) -> Stand {
        let i = held(&self.inner);
        Stand {
            bytes: self.bytes(),
            began: i.began,
            last: i.last,
            seconds: i.joint.seconds(),
            missing: i.missing,
            holes: i.holes.clone(),
            words: i.words.clone(),
            over: i.file.is_none(),
            broke: i.broke,
            is_ts: i.joint.is_ts(),
        }
    }

    pub fn bytes(&self) -> u64 {
        self.bytes.load(SeqCst)
    }

    /// The connection is another one now.
    pub fn broke(&self) {
        let mut i = held(&self.inner);
        if i.began > 0 && !i.broke {
            i.broke = true;
        }
        i.joint.join();
    }
    /// The same connection goes on with another clock.
    pub fn restart(&self) {
        let mut i = held(&self.inner);
        if !i.broke {
            i.joint.restart();
        }
    }

    pub fn write(&self, d: &[u8], now: i64, room: bool) {
        let mut i = held(&self.inner);
        let i = &mut *i;
        let Some(f) = &mut i.file else { return };
        let at = i.joint.seconds();
        let r = i.joint.feed(d, (now - i.last).max(0), f);
        let flushed = if r.is_ok() && i.wrote.elapsed() > Duration::from_secs(2) {
            i.wrote = Instant::now();
            f.flush()
        } else {
            Ok(())
        };
        let r = r.and_then(|n| flushed.map(|()| n));
        match r {
            Ok(n) => drop(self.bytes.fetch_add(n, SeqCst)),
            Err(e) => {
                i.words = if matches!(e.kind(), ErrorKind::StorageFull | ErrorKind::QuotaExceeded) { "The disk was full." } else { "The file could not be written." }.into();
                self.end(i);
                return;
            }
        }
        if i.began == 0 {
            i.began = now;
        }
        if !i.broke {
            i.last = now;
        } else if i.joint.goes() {
            let gone = i.joint.between.take().unwrap_or(now - i.last);
            i.hole(at, gone);
            i.broke = false;
            i.last = now;
        }
        if !room {
            i.words = "There was no room left for recordings.".into();
            self.end(i);
        }
    }

    /// Why nothing comes, for when it stays that way.
    pub fn trouble(&self, words: &str) {
        held(&self.inner).words = words.into();
    }

    /// No more. What did not come up to now is missing.
    pub fn close(&self, now: i64) {
        let mut i = held(&self.inner);
        let i = &mut *i;
        if i.file.is_none() {
            return;
        }
        if i.broke {
            let (at, gone) = (i.joint.seconds(), now.min(self.to.load(SeqCst)) - i.last);
            i.hole(at, gone);
        } else if self.bytes() > 0 {
            i.words.clear();
        }
        self.end(i);
    }

    fn end(&self, i: &mut Inner) {
        let Some(mut f) = i.file.take() else { return };
        let _ = i.joint.finish(&mut f);
        let _ = f.flush();
        let _ = f.get_ref().sync_all();
        if let Ok(m) = f.get_ref().metadata() {
            self.bytes.store(m.len(), SeqCst);
        }
    }
}

impl Inner {
    fn hole(&mut self, at: f64, ms: i64) {
        // Less than half a second nobody misses.
        if ms >= 500 {
            self.missing += ms;
            self.holes.push(Hole { at: at as u32, seconds: ((ms + 500) / 1000) as u32 });
        }
    }
}
