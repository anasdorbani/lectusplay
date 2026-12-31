//! Pictures: fetched once, made smaller once, and then only files.

use crate::Shown;
use crate::known::number;
use crate::settings::write_whole;
use crate::tree::hex;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits};
use lectusplay_know::{Know, Miss};
use std::collections::{HashMap, VecDeque};
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant, UNIX_EPOCH};

/// Larger ones are not opened: a few kilobytes can claim to be a picture that fills all memory.
const LARGEST: u64 = 40 << 20;
const SIDE: u32 = 16_000;
const MEMORY: u64 = 300 << 20;
const WIDEST: u32 = 3840;
const KEPT: u64 = 3 << 30;
const AGAIN: Duration = Duration::from_secs(600);
/// More than one screen of them: what was asked for before that is not looked at any more.
const WAITING: usize = 200;

/// What became of a picture that was to be fetched.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fetched {
    /// It came, with so many bytes: 0 when it was here.
    Here(u64),
    /// It cannot be had: another one has to do.
    Lost,
    /// The place did not give it, which may be the fault of either: others go first now.
    Refused,
    /// Not now, which is not its fault.
    Later,
}

pub struct Pictures {
    dir: PathBuf,
    /// Few at a time: a wall of posters asks for all at once, and the computer may be small.
    busy: Mutex<usize>,
    free: Condvar,
    /// What is being fetched or made now, so that nobody does it twice.
    making: Mutex<HashMap<String, usize>>,
    made: Condvar,
    /// What could not be had, and when.
    failed: Mutex<HashMap<String, Instant>>,
    /// Those a place did not give, and how many good answers it had given until then.
    refused: Mutex<HashMap<String, (u64, Instant)>>,
    /// A minute; less in tests.
    minute: Duration,
    /// Those somebody waits for; `come` tells of new ones and of those that are here.
    wanted: Mutex<VecDeque<String>>,
    come: Condvar,
    still: Still,
}
/// Makes a JPEG of a photo this program cannot open.
pub type Still = Arc<dyn Fn(&Path) -> Option<Vec<u8>> + Send + Sync>;
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Leaves when it goes, also after a mistake.
struct Turn<'a>(&'a Pictures);
impl Drop for Turn<'_> {
    fn drop(&mut self) {
        *lock(&self.0.busy) -= 1;
        self.0.free.notify_one();
    }
}
struct Mine<'a>(&'a Pictures, String);
impl Drop for Mine<'_> {
    fn drop(&mut self) {
        lock(&self.0.making).remove(&self.1);
        self.0.made.notify_all();
    }
}

fn sort_of(b: &[u8]) -> Option<(&'static str, ImageFormat)> {
    Some(match b {
        [0xff, 0xd8, ..] => ("image/jpeg", ImageFormat::Jpeg),
        [0x89, b'P', b'N', b'G', ..] => ("image/png", ImageFormat::Png),
        [b'G', b'I', b'F', b'8', ..] => ("image/gif", ImageFormat::Gif),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => ("image/webp", ImageFormat::WebP),
        _ => return None,
    })
}
fn is_drawing(b: &[u8]) -> bool {
    let head = String::from_utf8_lossy(&b[..b.len().min(2048)]).to_lowercase();
    head.trim_start().starts_with('<') && head.contains("<svg")
}

fn open(b: &[u8]) -> Option<image::ImageReader<Cursor<&[u8]>>> {
    let mut r = ImageReader::with_format(Cursor::new(b), sort_of(b)?.1);
    let mut l = Limits::default();
    (l.max_image_width, l.max_image_height, l.max_alloc) = (Some(SIDE), Some(SIDE), Some(MEMORY));
    r.limits(l);
    Some(r)
}

/// Wide and high, and what a program must call it.
pub fn look_at(b: &[u8]) -> Option<(u32, u32, &'static str)> {
    let kind = sort_of(b)?.0;
    let mut d = open(b)?.into_decoder().ok()?;
    let (w, h) = d.dimensions();
    // A camera that was held on its side.
    let turned = d.orientation().is_ok_and(|o| o.to_exif() > 4);
    Some(if turned { (h, w, kind) } else { (w, h, kind) })
}

/// Whether a camera wrote something into it, such as the place. An address of a picture opens without a login, so nobody gets such a file as it is.
fn tells(b: &[u8]) -> bool {
    let Some(mut d) = open(b).and_then(|r| r.into_decoder().ok()) else { return true };
    !matches!(d.exif_metadata(), Ok(None)) || !matches!(d.xmp_metadata(), Ok(None))
}

/// Smaller, in its own shape. None when it cannot be read.
pub(crate) fn smaller(b: &[u8], wide: u32, high: u32) -> Option<(Vec<u8>, &'static str)> {
    let mut d = open(b)?.into_decoder().ok()?;
    let turn = d.orientation().ok();
    let mut i = DynamicImage::from_decoder(d).ok()?;
    if let Some(t) = turn {
        i.apply_orientation(t);
    }
    let i = i.resize(wide, high, image::imageops::FilterType::Triangle);
    let mut out = Cursor::new(vec![]);
    // Only a logo or a disc needs to be seen through.
    if i.color().has_alpha() && i.to_rgba8().pixels().any(|p| p[3] < 250) {
        i.write_to(&mut out, ImageFormat::Png).ok()?;
        return Some((out.into_inner(), "image/png"));
    }
    DynamicImage::ImageRgb8(i.to_rgb8()).write_with_encoder(image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 86)).ok()?;
    Some((out.into_inner(), "image/jpeg"))
}

impl Pictures {
    pub fn open(dir: PathBuf, still: Still, minute: Duration) -> std::io::Result<Pictures> {
        for d in ["own", "from", "in", "small"] {
            fs::create_dir_all(dir.join(d))?;
        }
        Ok(Pictures {
            dir,
            busy: Mutex::new(0),
            free: Condvar::new(),
            making: Mutex::default(),
            made: Condvar::new(),
            failed: Mutex::default(),
            refused: Mutex::default(),
            minute,
            wanted: Mutex::default(),
            come: Condvar::new(),
            still,
        })
    }

    fn turn(&self) -> Turn<'_> {
        let most = std::thread::available_parallelism().map_or(2, |n| n.get() / 2).clamp(1, 4);
        let mut n = lock(&self.busy);
        while *n >= most {
            n = self.free.wait(n).unwrap_or_else(|e| e.into_inner());
        }
        *n += 1;
        drop(n);
        Turn(self)
    }
    /// Waits while somebody else makes the same.
    fn mine(&self, key: &str) -> Mine<'_> {
        let mut l = lock(&self.making);
        while l.contains_key(key) {
            l = self.made.wait(l).unwrap_or_else(|e| e.into_inner());
        }
        l.insert(key.into(), 1);
        drop(l);
        Mine(self, key.into())
    }

    /// Where a picture is on this computer, or None when it has to be fetched or is not there.
    fn here(&self, at: &str) -> Option<PathBuf> {
        if let Some(p) = at.strip_prefix("file:") {
            let p = PathBuf::from(p);
            if ["heic", "heif", "hif", "avif", "tif", "tiff", "bmp"].contains(&lectusplay_core::folder::split_name(at).1.as_str()) || crate::tree::is_video(at) {
                return self.inner(at, &p, &*self.still);
            }
            return Some(p).filter(|p| p.is_file());
        }
        if let Some(n) = at.strip_prefix("data:") {
            // Only names this program gave.
            return Some(self.dir.join("own").join(n)).filter(|p| n.bytes().all(|b| b.is_ascii_alphanumeric()) && p.is_file());
        }
        if let Some(p) = at.strip_prefix("in:") {
            let book = crate::tree::is_book(p);
            return self.inner(at, Path::new(p), &|p| if book { crate::pages::cover(p) } else { crate::tags::cover(p) });
        }
        Some(self.from(at)).filter(|p| p.is_file())
    }
    /// A picture that is made out of another file, such as a cover in a song, kept until that one changes.
    fn inner(&self, at: &str, of: &Path, make: &dyn Fn(&Path) -> Option<Vec<u8>>) -> Option<PathBuf> {
        let m = fs::metadata(of).ok()?;
        let when = m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis());
        let key = format!("{at}\n{}\n{when}", m.len());
        let to = self.dir.join("in").join(hex(&number(&key)));
        if to.is_file() {
            return Some(to);
        }
        if self.failed(&key) {
            return None;
        }
        // A wall of photos asks for many at once.
        let _mine = self.mine(&key);
        if to.is_file() {
            return Some(to);
        }
        let turn = self.turn();
        let b = make(of);
        drop(turn);
        let made = b.filter(|b| b.len() as u64 <= LARGEST && look_at(b).is_some()).is_some_and(|b| write_whole(&to, &b, false).is_ok());
        if !made {
            lock(&self.failed).insert(key, Instant::now());
        }
        made.then_some(to)
    }
    fn from(&self, at: &str) -> PathBuf {
        self.dir.join("from").join(hex(&number(at)))
    }
    fn failed(&self, at: &str) -> bool {
        lock(&self.failed).get(at).is_some_and(|t| t.elapsed() < AGAIN)
    }

    /// Fetches one that is not here yet.
    pub fn fetch(&self, at: &str, know: &Know) -> Fetched {
        let _mine = self.mine(at);
        if self.here(at).is_some() {
            return Fetched::Here(0);
        }
        if self.failed(at) {
            return Fetched::Lost;
        }
        if self.waits(at, know) {
            return Fetched::Refused;
        }
        match know.picture(at, LARGEST) {
            Ok(b) if look_at(&b).is_some() || is_drawing(&b) => {
                lock(&self.refused).remove(at);
                // Otherwise the disk is full, and it is asked for again when somebody wants it.
                return if write_whole(&self.from(at), &b, false).is_ok() { Fetched::Here(b.len() as u64) } else { self.lose(at) };
            }
            Err(Miss::Rests) => return Fetched::Later,
            Err(Miss::Refused) => {
                let (mut l, good) = (lock(&self.refused), know.answered(at));
                // When it gave others in between and not this one for the second time, it is this one.
                if l.get(at).is_none_or(|had| had.0 == good) {
                    l.insert(at.into(), (good, Instant::now()));
                    return Fetched::Refused;
                }
                l.remove(at);
            }
            Ok(_) | Err(Miss::Gone) => {}
        }
        self.lose(at)
    }
    fn lose(&self, at: &str) -> Fetched {
        let mut f = lock(&self.failed);
        f.retain(|_, t| t.elapsed() < AGAIN);
        f.insert(at.into(), Instant::now());
        Fetched::Lost
    }
    /// The place did not give it, and nothing else since: it is not asked again and again for the same, as others may still come.
    fn waits(&self, at: &str, know: &Know) -> bool {
        lock(&self.refused).get(at).is_some_and(|(good, when)| when.elapsed() < self.minute && know.answered(at) == *good)
    }
    pub fn is_refused(&self, at: &str) -> bool {
        lock(&self.refused).contains_key(at)
    }
    /// Another try for one that could not be had.
    pub fn forgive(&self, at: &str) {
        lock(&self.failed).remove(at);
    }

    /// As `here`, but somebody waits for it: it is fetched before all others. After `until` they get nothing, and the picture still comes for the next who asks.
    fn soon(&self, at: &str, know: &Know, until: Instant) -> Option<PathBuf> {
        if let Some(p) = self.here(at) {
            return Some(p);
        }
        if !at.starts_with("http") || self.failed(at) {
            return None;
        }
        let waits = self.waits(at, know);
        let mut l = lock(&self.wanted);
        if !l.contains(&at.to_string()) {
            l.push_back(at.into());
            self.come.notify_all();
        }
        if waits {
            return None;
        }
        loop {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return None;
            }
            l = self.come.wait_timeout(l, left).unwrap_or_else(|e| e.into_inner()).0;
            if self.failed(at) || self.waits(at, know) {
                return None;
            }
            if let Some(p) = self.here(at) {
                return Some(p);
            }
        }
    }
    /// The next one somebody waits for is fetched, of those from Wikimedia or of the others, and what became of it. None when there was none for a while.
    pub fn next(&self, know: &Know, shared: bool) -> Option<(String, Fetched)> {
        let at = {
            let mut l = lock(&self.wanted);
            let last = |l: &VecDeque<String>| l.iter().rposition(|at| know.is_shared(at) == shared && !self.waits(at, know));
            if last(&l).is_none() {
                l = self.come.wait_timeout(l, self.minute / 120).unwrap_or_else(|e| e.into_inner()).0;
            }
            // The last that was asked for is what is on the screen now.
            last(&l).and_then(|i| l.remove(i))?
        };
        let got = self.fetch(&at, know);
        // With the lock, so that nobody misses it between looking and waiting.
        let mut l = lock(&self.wanted);
        if !l.contains(&at) {
            match got {
                // It stays the next, also when nobody asks a second time.
                Fetched::Later => l.push_back(at.clone()),
                Fetched::Refused => l.push_front(at.clone()),
                _ => {}
            }
        }
        while l.len() > WAITING {
            l.pop_front();
        }
        drop(l);
        self.come.notify_all();
        Some((at, got))
    }
    pub fn is_here(&self, at: &str) -> bool {
        self.here(at).is_some()
    }
    pub fn is_wanted(&self, know: &Know, shared: bool) -> bool {
        lock(&self.wanted).iter().any(|at| know.is_shared(at) == shared && !self.waits(at, know))
    }
    /// Pictures made out of other files can be made again: only so many are kept, the newest.
    pub fn tidy(&self) {
        let mut l: Vec<_> = fs::read_dir(self.dir.join("in")).into_iter().flatten().flatten().filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.metadata().ok()?.len(), e.path()))).collect();
        l.sort();
        let mut all: u64 = l.iter().map(|x| x.1).sum();
        for (_, n, p) in l {
            if all <= KEPT {
                break;
            }
            all -= n;
            let _ = fs::remove_file(p);
        }
    }
    /// How much was fetched so far, in bytes.
    pub fn held(&self) -> u64 {
        fs::read_dir(self.dir.join("from")).map_or(0, |l| l.flatten().filter_map(|e| e.metadata().ok()).map(|m| m.len()).sum())
    }

    /// At most so wide and high, 0 for any. Never larger than it is, and in its own shape. `until`: how long to wait for one from outside, None when nobody may be asked.
    pub fn shown(&self, at: &str, know: &Know, wide: u32, high: u32, until: Option<Instant>) -> Option<Shown> {
        let path = match until {
            Some(t) => self.soon(at, know, t)?,
            None => self.here(at)?,
        };
        let m = fs::metadata(&path).ok().filter(|m| m.len() <= LARGEST)?;
        let when = m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis());
        let whole = hex(&number(&format!("{at}\n{}\n{when}", m.len())))[..20].to_string();
        let key = format!("{whole}-{wide}x{high}");
        let tag = |s: &str| s.replace('-', "");
        for (end, kind) in [("jpg", "image/jpeg"), ("png", "image/png")] {
            let p = self.small(&key, end);
            if p.is_file() {
                return Some(Shown { path: p, kind, tag: tag(&key) });
            }
        }
        let _mine = self.mine(&key);
        let _turn = self.turn();
        let b = fs::read(&path).ok()?;
        if is_drawing(&b) {
            return Some(Shown { path, kind: "image/svg+xml", tag: whole });
        }
        let (w, h, kind) = look_at(&b)?;
        let (wide, high) = (if wide == 0 { w } else { wide.max(16) }, if high == 0 { h } else { high.max(16) });
        let told = tells(&b);
        if w <= wide && h <= high && !told {
            return Some(Shown { path, kind, tag: whole });
        }
        for (end, kind) in [("jpg", "image/jpeg"), ("png", "image/png")] {
            // Somebody else made it while this one waited.
            let p = self.small(&key, end);
            if p.is_file() {
                return Some(Shown { path: p, kind, tag: tag(&key) });
            }
        }
        let (wide, high) = if told { (wide.min(w).min(WIDEST), high.min(h).min(WIDEST)) } else { (wide, high) };
        let (b, kind) = smaller(&b, wide, high)?;
        let p = self.small(&key, if kind == "image/png" { "png" } else { "jpg" });
        fs::create_dir_all(p.parent()?).ok()?;
        write_whole(&p, &b, false).ok()?;
        Some(Shown { path: p, kind, tag: tag(&key) })
    }
    fn small(&self, key: &str, end: &str) -> PathBuf {
        self.dir.join("small").join(&key[..2]).join(format!("{key}.{end}"))
    }

    /// Keeps one that somebody brought. Gives its address.
    pub fn bring(&self, b: &[u8]) -> Result<String, String> {
        if b.len() as u64 > LARGEST {
            return Err("This picture is too large.".into());
        }
        if open(b).and_then(|r| r.decode().ok()).is_none() {
            return Err("This is no picture LectusPlay can read. JPEG, PNG, WebP and GIF work.".into());
        }
        let n = hex(&number(&format!("{}\n{}", b.len(), crate::known::sum(b))));
        write_whole(&self.dir.join("own").join(&n), b, false).map_err(|_| "The picture could not be written. Is the disk full?".to_string())?;
        Ok(format!("data:{n}"))
    }
    #[allow(dead_code)]
    pub fn dir(&self) -> &Path {
        &self.dir
    }
}
