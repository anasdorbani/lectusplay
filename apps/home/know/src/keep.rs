//! What was answered, one file for each answer with its question in the first line, so that the same is not asked twice.

use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::SystemTime;

pub const DAY: u64 = 24 * 3600;
pub const WEEK: u64 = 7 * DAY;
pub const MONTH: u64 = 30 * DAY;
/// TMDB lets nobody keep anything for longer.
const LONGEST: u64 = 180 * DAY;

pub struct Keep {
    dir: PathBuf,
    count: AtomicU32,
}

impl Keep {
    pub fn open(dir: PathBuf) -> Keep {
        let _ = fs::create_dir_all(&dir);
        #[cfg(unix)]
        let _ = fs::set_permissions(&dir, std::os::unix::fs::PermissionsExt::from_mode(0o700));
        for f in fs::read_dir(&dir).into_iter().flatten().flatten() {
            let old = f.metadata().ok().and_then(|m| m.modified().ok()?.elapsed().ok()).is_some_and(|d| d.as_secs() > LONGEST);
            if old || f.file_name().to_string_lossy().starts_with("part-") {
                let _ = fs::remove_file(f.path());
            }
        }
        Keep { dir, count: AtomicU32::new(0) }
    }

    /// "tmdb-0123456789abcdef": the word before the first "/" of the question is in the name, so that all from one place can go.
    fn file(&self, key: &str) -> PathBuf {
        let sum = key.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
        self.dir.join(format!("{}-{sum:016x}", key.split('/').next().unwrap_or("")))
    }

    /// An empty answer says that nobody knows it, and is believed for a week at most.
    pub fn get(&self, key: &str, age: u64) -> Option<String> {
        let f = self.file(key);
        let old = fs::metadata(&f).ok()?.modified().ok()?;
        // A clock that was set back does not make it old.
        let old = SystemTime::now().duration_since(old).map_or(0, |d| d.as_secs());
        let s = fs::read_to_string(f).ok()?;
        let said = s.split_once('\n').filter(|x| x.0 == key)?.1;
        (old <= if said.is_empty() { age.min(WEEK) } else { age }).then(|| said.to_string())
    }
    /// Whatever there is, for when the place does not answer.
    pub fn old(&self, key: &str) -> Option<String> {
        self.get(key, LONGEST).filter(|s| !s.is_empty())
    }

    pub fn put(&self, key: &str, said: &str) {
        let part = self.dir.join(format!("part-{}", self.count.fetch_add(1, Ordering::Relaxed)));
        let all = || {
            fs::File::create(&part)?.write_all(format!("{key}\n{said}").as_bytes())?;
            fs::rename(&part, self.file(key))
        };
        if all().is_err() {
            let _ = fs::remove_file(&part);
        }
    }

    pub fn forget(&self, place: &str) {
        for f in fs::read_dir(&self.dir).into_iter().flatten().flatten() {
            if f.file_name().to_string_lossy().split('-').next() == Some(place) {
                let _ = fs::remove_file(f.path());
            }
        }
    }
}
