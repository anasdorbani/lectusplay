//! Pages that are pictures: comics out of a CBZ, and a PDF drawn by this program itself (hayro), so that no app needs a reader of its own.

use crate::pages::{PICTURE, TEXT, list, pages};
use crate::pictures::{look_at, smaller};
use crate::reading::Shut;
use crate::zip::Zip;
use crate::{nfo, tags::careful, xml};
use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::{LoadPdfError, Pdf};
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{PixmapSettings, RenderCache, RenderSettings, render};
use image::codecs::jpeg::JpegEncoder;
use std::path::Path;
use std::sync::{Condvar, Mutex};

/// A PDF is read as a whole.
const LARGEST: u64 = 512 << 20;
/// A page with more dots than this would fill the memory of a small computer.
const DOTS: f32 = 14_000_000.;
/// So many pages are drawn at the same time.
const AT_ONCE: usize = 2;

/// How many pages there are, and whether they are read from right to left.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Leaves {
    pub count: usize,
    pub back: bool,
}

fn is_pdf(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
}
fn open(path: &Path) -> Result<Pdf, Shut> {
    if std::fs::metadata(path).map_or(0, |m| m.len()) > LARGEST {
        return Err(Shut::Broken);
    }
    let b = std::fs::read(path).map_err(|_| Shut::Broken)?;
    Pdf::new(b).map_err(|e| if matches!(e, LoadPdfError::Decryption(_)) { Shut::Locked } else { Shut::Broken })
}

/// A strange PDF goes deeper than the small threads of Home have room for.
fn deep<T: Send>(f: impl FnOnce() -> Option<T> + Send) -> Option<T> {
    std::thread::scope(|s| std::thread::Builder::new().name("page".into()).stack_size(32 << 20).spawn_scoped(s, f).ok()?.join().ok().flatten())
}

pub fn leaves(path: &Path) -> Result<Leaves, Shut> {
    let l = careful(path, |p| {
        if is_pdf(p) {
            return Ok(deep(|| Some(open(p).map(|f| Leaves { count: f.pages().len(), back: false }))).unwrap_or(Err(Shut::Broken)));
        }
        let mut z = Zip::open(p).ok_or("no zip")?;
        let info = z.names().find(|n| n.to_lowercase().ends_with("comicinfo.xml")).map(String::from);
        let n = info.and_then(|i| z.read(&i, TEXT)).map(|b| xml::read(&nfo::text_of(&b))).unwrap_or_default();
        Ok(Ok(Leaves { count: pages(&z).len(), back: list(&n, "manga").first().is_some_and(|m| m.text.eq_ignore_ascii_case("YesAndRightToLeft")) }))
    });
    l.unwrap_or(Err(Shut::Broken)).and_then(|l| if l.count == 0 { Err(Shut::Broken) } else { Ok(l) })
}

/// One page as a picture, about as wide as was asked for; 0 is as large as it is. The first page is 0.
pub fn leaf(path: &Path, n: usize, wide: u32) -> Option<(Vec<u8>, &'static str)> {
    careful(path, |p| {
        if is_pdf(p) {
            let _one = Turn::take();
            return Ok((deep(|| draw(p, n, wide)).ok_or("not drawn")?, "image/jpeg"));
        }
        let mut z = Zip::open(p).ok_or("no zip")?;
        let name = pages(&z).into_iter().nth(n).ok_or("no such page")?;
        fit(z.read(&name, PICTURE).ok_or("no picture")?, wide).ok_or_else(|| "no picture".into())
    })
}
/// Smaller, when it is much larger than was asked for.
pub fn fit(b: Vec<u8>, wide: u32) -> Option<(Vec<u8>, &'static str)> {
    let (w, h, kind) = look_at(&b)?;
    if wide > 0 && w > wide / 4 * 5 && kind != "image/gif" { smaller(&b, wide, h) } else { Some((b, kind)) }
}

fn draw(path: &Path, n: usize, wide: u32) -> Option<Vec<u8>> {
    let f = open(path).ok()?;
    let page = f.pages().get(n)?;
    let (w, h) = page.render_dimensions();
    if !(w >= 1. && h >= 1. && w.is_finite() && h.is_finite()) {
        return None;
    }
    let most = (DOTS / (w * h)).sqrt().min(16_000. / w.max(h));
    let scale = (if wide > 0 { wide as f32 } else { 1600. } / w).min(most);
    let set = PixmapSettings { x_scale: scale, y_scale: scale, bg_color: WHITE };
    let p = render(page, &RenderCache::new(), &InterpreterSettings::default(), &RenderSettings::default(), &set);
    let (w, h) = (p.width() as u32, p.height() as u32);
    let dots: Vec<u8> = p.data_as_u8_slice().as_chunks::<4>().0.iter().flat_map(|d| [d[0], d[1], d[2]]).collect();
    let mut out = vec![];
    JpegEncoder::new_with_quality(&mut out, 88).encode(&dots, w, h, image::ExtendedColorType::Rgb8).ok()?;
    Some(out)
}

/// Drawing takes all of a core: the others wait.
static BUSY: (Mutex<usize>, Condvar) = (Mutex::new(0), Condvar::new());
struct Turn;
impl Turn {
    fn take() -> Turn {
        let mut n = BUSY.0.lock().unwrap_or_else(|e| e.into_inner());
        while *n >= AT_ONCE {
            n = BUSY.1.wait(n).unwrap_or_else(|e| e.into_inner());
        }
        *n += 1;
        Turn
    }
}
impl Drop for Turn {
    fn drop(&mut self) {
        *BUSY.0.lock().unwrap_or_else(|e| e.into_inner()) -= 1;
        BUSY.1.notify_one();
    }
}
