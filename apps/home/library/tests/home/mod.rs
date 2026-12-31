//! What the tests share: a folder with films, a library with a program that pretends to read them, and waiting.
#![allow(dead_code)]

#[path = "../../../know/tests/stand/mod.rs"]
pub mod stand;

pub use lectusplay_library::convert::{Chapter, Inside, Stream, What};
#[allow(unused_imports)]
pub use lectusplay_library::know::{Look, Sort};
pub use lectusplay_library::*;
use lofty::config::WriteOptions;
use lofty::picture::{MimeType, Picture as Cover, PictureType};
use lofty::tag::{ItemKey, Tag, TagExt, TagType};
pub use std::fs;
use std::io::Cursor;
pub use std::path::{Path, PathBuf};
pub use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering::SeqCst};
pub use std::sync::{Arc, Mutex};
pub use std::time::{Duration, Instant};

static COUNT: AtomicU32 = AtomicU32::new(0);
/// Its own folder for each test, gone afterwards: "films" and "data".
pub struct Dir(pub PathBuf);
impl Dir {
    pub fn new() -> Dir {
        let d = std::env::temp_dir().join(format!("lp-library-{}-{}", std::process::id(), COUNT.fetch_add(1, SeqCst)));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("films")).unwrap();
        Dir(d)
    }
    pub fn films(&self) -> PathBuf {
        self.0.join("films")
    }
    pub fn put(&self, way: &str, what: impl AsRef<[u8]>) {
        let p = self.films().join(way);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, what).unwrap();
    }
    /// Files with their own way in them, so that no two are of one size and time by chance.
    pub fn all(&self, ways: &[&str]) {
        ways.iter().for_each(|w| self.put(w, w));
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A library with a program that pretends to read files, and what it told.
pub struct Lib {
    pub l: Arc<Library>,
    pub told: Arc<Mutex<Vec<Event>>>,
    pub read: Arc<AtomicUsize>,
}
impl std::ops::Deref for Lib {
    type Target = Arc<Library>;
    fn deref(&self) -> &Arc<Library> {
        &self.l
    }
}
impl Drop for Lib {
    fn drop(&mut self) {
        self.l.stop();
    }
}
pub fn inside(p: &Path) -> Result<Inside, String> {
    if p.to_string_lossy().contains("broken") {
        return Err("It is cut off.".into());
    }
    let (wide, high) = if p.to_string_lossy().contains("2160p") { (3840, 1600) } else { (1920, 1080) };
    let chapters = vec![Chapter { ms: 0, name: "Intro".into() }, Chapter { ms: 60_000, name: "Chapter 2".into() }, Chapter { ms: 500_000, name: "End Credits".into() }];
    Ok(Inside { container: "matroska".into(), ms: 600_000, streams: vec![Stream { what: What::Video, codec: "h264".into(), wide, high, ..Stream::default() }], chapters, ..Inside::default() })
}
/// `outside`: "" for nobody, which is a port where nothing answers.
pub fn open(d: &Dir, outside: &str) -> Lib {
    open_after(d, outside, 0)
}
/// `settle`: seconds a file has to lie still. With 0 the folders are not watched either.
pub fn open_after(d: &Dir, outside: &str, settle: i64) -> Lib {
    let (told, read) = (Arc::new(Mutex::new(vec![])), Arc::new(AtomicUsize::new(0)));
    let (t, r) = (told.clone(), read.clone());
    let probe = Probe {
        ready: Box::new(|| true),
        read: Box::new(move |p| {
            r.fetch_add(1, SeqCst);
            inside(p)
        }),
        still: Arc::new(|_| None),
    };
    let outside = if outside.is_empty() { "http://127.0.0.1:9" } else { outside };
    let o = Open { dir: d.0.join("data/library"), films: vec![d.films()], outside: outside.into(), told: Box::new(move |e| t.lock().unwrap().push(e)) };
    Lib { l: Library::open_with(o, probe, settle).unwrap(), told, read }
}
pub fn until(what: &str, f: impl Fn() -> bool) {
    let t = Instant::now();
    while !f() {
        assert!(t.elapsed() < Duration::from_secs(20), "waited in vain: {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}
/// The first look is over, and all files were read.
pub fn begun(d: &Dir, outside: &str) -> Lib {
    let l = open(d, outside);
    l.begin();
    settled(&l);
    l
}
pub fn looked(l: &Lib) {
    let n = l.told.lock().unwrap().len();
    l.scan(None, false);
    until("a look", || l.told.lock().unwrap()[n..].iter().any(|e| matches!(e, Event::Scan(s) if s.words == "Looking for files")) && !l.state().on);
    settled(l);
}
pub fn settled(l: &Lib) {
    until("the look", || l.state().last > 0);
    until("the files", || l.shelf().items.iter().flat_map(|i| &i.files).all(|f| f.inside != Inside::default() || !f.broken.is_empty()));
}
pub fn named(l: &Lib, sort: Sort, name: &str) -> Arc<Item> {
    let s = l.shelf();
    s.items.iter().find(|i| i.sort == sort && i.name() == name).unwrap_or_else(|| panic!("no {name} in {:?}", s.items.iter().map(|i| (i.sort, i.name())).collect::<Vec<_>>())).clone()
}
pub fn jpeg(wide: u32, high: u32) -> Vec<u8> {
    let mut b = Cursor::new(vec![]);
    image::RgbImage::from_fn(wide, high, |x, y| image::Rgb([x as u8, y as u8, 90])).write_to(&mut b, image::ImageFormat::Jpeg).unwrap();
    b.into_inner()
}
pub fn size(s: &Shown) -> (u32, u32) {
    image::ImageReader::open(&s.path).unwrap().with_guessed_format().unwrap().into_dimensions().unwrap()
}

// ---- sounds

/// A second of silence.
pub fn mp3() -> Vec<u8> {
    let mut frame = vec![0u8; 417];
    frame[..4].copy_from_slice(&[0xff, 0xfb, 0x90, 0x64]);
    frame.repeat(40)
}
pub fn song(d: &Dir, way: &str, tags: &[(ItemKey, &str)], cover: Option<Vec<u8>>) {
    d.put(way, mp3());
    tag(d, way, tags, cover);
}
pub fn tag(d: &Dir, way: &str, tags: &[(ItemKey, &str)], cover: Option<Vec<u8>>) {
    let mut t = Tag::new(TagType::Id3v2);
    for (k, v) in tags {
        t.insert_text(*k, v.to_string());
    }
    if let Some(c) = cover {
        t.push_picture(Cover::unchecked(c).pic_type(PictureType::CoverFront).mime_type(MimeType::Jpeg).build());
    }
    t.save_to_path(d.films().join(way), WriteOptions::default()).unwrap();
}
/// Only the head of one: long enough for its tags.
pub fn flac() -> Vec<u8> {
    let mut b = b"fLaC\x80\0\0\x22\x10\0\x10\0\0\0\0\0\0\0".to_vec();
    // 44,100 a second, two channels, 16 bits, 44,100 in all.
    b.extend((44_100u64 << 44 | 1 << 41 | 15 << 36 | 44_100).to_be_bytes());
    b.resize(42, 0);
    b
}

// ---- other kinds of folders

/// A library where the folder is of this kind, and everything in it was read.
pub fn begun_as(d: &Dir, kind: FolderKind, outside: &str) -> Lib {
    let l = open(d, outside);
    l.change_folder("films", None, None, Some(kind)).unwrap();
    l.begin();
    until("the look", || l.state().last > 0);
    read_all(&l);
    l
}
/// Nothing is left to read, and what was read is on the shelf.
pub fn read_all(l: &Lib) {
    let done = || {
        let s = l.shelf();
        let read = s.items.iter().flat_map(|i| &i.files).all(|f| f.inside != Inside::default() || !f.broken.is_empty());
        read && !l.state().on && s.items.iter().all(|i| !matches!(i.sort, Sort::Song | Sort::Photo) || i.more.is_some() || !i.files[0].broken.is_empty())
    };
    until("the reading", || {
        done() && {
            // The last look at what was read may still be on its way.
            std::thread::sleep(Duration::from_millis(120));
            done()
        }
    });
}
pub fn within(l: &Lib, i: &Item) -> Vec<String> {
    l.shelf().within(&i.id).map(|x| x.name().to_string()).collect()
}
pub fn names(l: &Lib, s: Sort) -> Vec<String> {
    l.shelf().items.iter().filter(|i| i.sort == s).map(|i| i.name().to_string()).collect()
}

pub fn added(l: &Lib) -> Vec<Vec<String>> {
    l.told.lock().unwrap().iter().filter_map(|e| if let Event::Added(l) = e { Some(l.clone()) } else { None }).collect()
}
