//! Books to read in the apps: an EPUB as plain pieces of text and pictures. Nothing of its pages runs or is fetched anywhere; what is not understood is left out.

use crate::pages::{TEXT, all, below, is_picture, list, plain};
use crate::reading_page::{Page, sheet};
use crate::xml::{self, Node};
use crate::zip::Zip;
use crate::{nfo, tags::careful};
use serde::Serialize;
use std::collections::HashMap;
use std::path::Path;

/// One file with text, and how many there may be.
const LARGEST: u64 = 12 << 20;
const PARTS: usize = 3000;
/// Names of anchors are only of use when they are short.
pub(crate) const ANCHOR: usize = 200;

pub const BOLD: u8 = 1;
pub const ITALIC: u8 = 2;
pub const UP: u8 = 4;
pub const DOWN: u8 = 8;
pub const CODE: u8 = 16;
pub const SMALL: u8 = 32;

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Outline {
    /// How many letters each part has.
    pub parts: Vec<u32>,
    pub chapters: Vec<Chapter>,
    /// Read from right to left.
    pub back: bool,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Chapter {
    pub name: String,
    pub part: u32,
    /// The anchor where it begins, or "" for the beginning of the part.
    pub at: String,
    pub deep: u8,
}

/// A paragraph, a heading, a picture and the like.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Piece {
    /// "p", "h1" to "h6", "li", "pre", "img" or "hr".
    pub kind: &'static str,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub text: Vec<Run>,
    /// How far it stands in: quotes and lists.
    #[serde(skip_serializing_if = "none")]
    pub deep: u8,
    /// "center" or "right".
    #[serde(skip_serializing_if = "str::is_empty")]
    pub side: &'static str,
    /// What stands before a line of a list.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub mark: String,
    /// A picture: where it is in the book.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub src: String,
    /// How large it is, when it can be shown.
    #[serde(skip_serializing_if = "zero")]
    pub wide: u32,
    #[serde(skip_serializing_if = "zero")]
    pub high: u32,
    /// The anchors that lead here.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ids: Vec<String>,
}
fn zero(n: &u32) -> bool {
    *n == 0
}
fn none(n: &u8) -> bool {
    *n == 0
}
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Run {
    pub t: String,
    /// BOLD, ITALIC ... together.
    #[serde(skip_serializing_if = "none")]
    pub s: u8,
    /// Leads to a part and an anchor in it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<(u32, String)>,
}

/// Why a book cannot be read.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shut {
    /// The shop it is from locked it.
    Locked,
    Broken,
}

struct Book {
    zip: Zip,
    /// Its texts in their order.
    parts: Vec<String>,
    /// The table of contents, and whether it is one of EPUB 3.
    list: Option<(String, bool)>,
    back: bool,
    /// Style sheets that were read.
    sheets: HashMap<String, String>,
}
fn open(path: &Path) -> Option<Book> {
    let mut zip = Zip::open(path)?;
    let at = crate::pages::opf_at(&mut zip)?;
    let n = xml::read(&nfo::text_of(&zip.read(&at, TEXT)?));
    let dir = at.rsplit_once('/').map_or("", |x| x.0);
    let items: HashMap<&str, &Node> = list(&n, "item").into_iter().map(|i| (i.mark("id"), i)).collect();
    let spine = list(&n, "spine").into_iter().next()?;
    let mut refs = vec![];
    all(&spine.kids, "itemref", &mut refs);
    let parts = refs.iter().filter_map(|r| items.get(r.mark("idref"))).map(|i| below(dir, i.mark("href"))).take(PARTS).collect();
    let nav = items.values().find(|i| i.mark("properties").split(' ').any(|p| p == "nav")).map(|i| (below(dir, i.mark("href")), true));
    let ncx = || items.get(spine.mark("toc")).or_else(|| items.values().find(|i| i.mark("media-type").contains("dtbncx"))).map(|i| (below(dir, i.mark("href")), false));
    let list = nav.or_else(ncx);
    Some(Book { zip, parts, list, back: spine.mark("page-progression-direction") == "rtl", sheets: HashMap::new() })
}

/// Whether more than its letters is locked: those of fonts are often mixed up without any harm.
fn locked(z: &mut Zip) -> bool {
    let Some(b) = z.read("META-INF/encryption.xml", TEXT) else { return false };
    let n = xml::read(&nfo::text_of(&b));
    list(&n, "encrypteddata").into_iter().any(|e| {
        let mut l = vec![];
        all(&e.kids, "encryptionmethod", &mut l);
        // The key of a key says nothing about the text.
        l.first().is_some_and(|m| !["http://www.idpf.org/2008/embedding", "http://ns.adobe.com/pdf/enc#RC"].contains(&m.mark("algorithm")))
    })
}

pub fn outline(path: &Path) -> Result<Outline, Shut> {
    let all = careful(path, |p| {
        let mut b = open(p).ok_or("no book")?;
        if locked(&mut b.zip) {
            return Ok(Err(Shut::Locked));
        }
        let place: HashMap<String, u32> = b.parts.iter().enumerate().rev().map(|(n, p)| (p.to_lowercase(), n as u32)).collect();
        let mut o = Outline { back: b.back, ..Outline::default() };
        let mut heads = vec![];
        for n in 0..b.parts.len() {
            let l = pieces(&mut b, n, &place);
            o.parts.push(l.iter().map(letters).sum());
            let head = l.iter().find(|p| p.kind.starts_with('h') && p.kind != "hr").map(text).filter(|t| !t.trim().is_empty());
            heads.push(head);
        }
        o.chapters = b.list.clone().map(|l| contents(&mut b, &l, &place)).unwrap_or_default();
        if o.chapters.is_empty() {
            o.chapters = heads.into_iter().enumerate().filter_map(|(n, h)| Some(Chapter { name: h?.trim().chars().take(120).collect(), part: n as u32, ..Chapter::default() })).collect();
        }
        Ok(Ok(o))
    });
    let o = all.unwrap_or(Err(Shut::Broken))?;
    // One with pictures only counts, too.
    if o.parts.is_empty() { Err(Shut::Broken) } else { Ok(o) }
}
pub fn part(path: &Path, n: usize) -> Option<Vec<Piece>> {
    careful(path, |p| {
        let mut b = open(p).ok_or("no book")?;
        if n >= b.parts.len() || locked(&mut b.zip) {
            return Err("no such part".into());
        }
        let place = b.parts.iter().enumerate().rev().map(|(n, p)| (p.to_lowercase(), n as u32)).collect();
        let mut l = pieces(&mut b, n, &place);
        for p in l.iter_mut().filter(|p| !p.src.is_empty()).take(PICTURES) {
            if let Some((wide, high, _)) = b.zip.read(&p.src, crate::pages::PICTURE).and_then(|b| crate::pictures::look_at(&b)) {
                (p.wide, p.high) = (wide, high);
            }
        }
        Ok(l)
    })
}
/// Of so many in one part it is said how large they are.
const PICTURES: usize = 200;
/// A picture in it, by the place that a piece named.
pub fn picture(path: &Path, name: &str) -> Option<Vec<u8>> {
    careful(path, |p| Ok(Some(name).filter(|n| is_picture(n)).and_then(|n| Zip::open(p)?.read(n, crate::pages::PICTURE)).ok_or("no picture")?))
}

/// How many letters a piece has, as places in a book count them.
pub fn letters(p: &Piece) -> u32 {
    p.text.iter().map(|r| r.t.chars().count() as u32).sum()
}
fn text(p: &Piece) -> String {
    p.text.iter().map(|r| r.t.as_str()).collect()
}

fn words(n: &Node, to: &mut String) {
    if !n.text.is_empty() {
        to.push_str(&n.text);
        to.push(' ');
    }
    n.kids.iter().for_each(|k| words(k, to));
}
fn contents(b: &mut Book, (at, new): &(String, bool), place: &HashMap<String, u32>) -> Vec<Chapter> {
    let Some(t) = b.zip.read(at, TEXT).map(|t| nfo::text_of(&t)) else { return vec![] };
    let dir = at.rsplit_once('/').map_or("", |x| x.0);
    let to = |href: &str| Some((*place.get(&below(dir, href).to_lowercase())?, anchor(href)));
    let one = |name: &str, (part, at): (u32, String), deep: u8| Chapter { name: name.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(120).collect(), part, at, deep };
    let mut l = vec![];
    if *new {
        // One page can have several lists; the one of the chapters says so. It is read as a page, whose links are the chapters.
        let toc = t.split("<nav").skip(1).find(|n| n.split('>').next().is_some_and(|h| h.contains("\"toc\"") || h.contains("'toc'")));
        let toc = toc.and_then(|n| n.split_once('>')).map_or(t.as_str(), |x| x.1.split("</nav").next().unwrap_or(""));
        for p in Page::new(&HashMap::new(), &to, &|_| String::new()).read(toc) {
            let Some(lead) = p.text.iter().find_map(|r| r.to.clone()) else { continue };
            l.push(one(&text(&p), lead, p.deep.saturating_sub(1)));
        }
    } else {
        for m in list(&xml::read(&t), "navmap") {
            old_points(&m.kids, 0, &mut |name, href, deep| l.extend(to(&href).map(|x| one(&name, x, deep))));
        }
    }
    l.retain(|c| !c.name.is_empty());
    l.truncate(PARTS);
    l
}
fn old_points(n: &[Node], deep: u8, to: &mut impl FnMut(String, String, u8)) {
    for k in n.iter().filter(|k| plain(&k.name) == "navpoint") {
        let mut name = String::new();
        k.kids.iter().filter(|x| plain(&x.name) == "navlabel").for_each(|x| words(x, &mut name));
        if let Some(c) = k.kids.iter().find(|x| plain(&x.name) == "content") {
            to(name, c.mark("src").into(), deep);
        }
        old_points(&k.kids, deep.saturating_add(1), to);
    }
}

fn pieces(b: &mut Book, n: usize, place: &HashMap<String, u32>) -> Vec<Piece> {
    let at = b.parts[n].clone();
    let Some(t) = b.zip.read(&at, LARGEST).map(|t| nfo::text_of(&t)) else { return vec![] };
    let dir = at.rsplit_once('/').map_or("", |x| x.0).to_string();
    // Its own rules and those of the sheets it names.
    let head = t.find("<body").map_or("", |e| &t[..e]);
    let mut looks = HashMap::new();
    let top = xml::read(head);
    for l in list(&top, "link").iter().filter(|l| l.mark("rel").contains("stylesheet")).take(10) {
        let css = below(&dir, l.mark("href"));
        if !b.sheets.contains_key(&css) {
            let read = b.zip.read(&css, TEXT).map(|c| nfo::text_of(&c)).unwrap_or_default();
            b.sheets.insert(css.clone(), read);
        }
        sheet(b.sheets.get(&css).map_or("", |c| c), &mut looks);
    }
    list(&top, "style").iter().for_each(|s| sheet(&s.text, &mut looks));
    let to = |href: &str| -> Option<(u32, String)> {
        let file = if href.starts_with('#') { at.to_lowercase() } else { below(&dir, href).to_lowercase() };
        Some((*place.get(&file)?, anchor(href)))
    };
    Page::new(&looks, &to, &|src| below(&dir, src)).read(&t)
}
pub(crate) fn anchor(href: &str) -> String {
    let a = href.split_once('#').map_or("", |x| x.1);
    crate::pages::percent(a).chars().take(ANCHOR).collect()
}
