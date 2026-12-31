//! What EPUB, PDF and CBZ files say about themselves, and their covers. OPF files, which Calibre puts beside books, are the same as in an EPUB.

use crate::convert::Inside;
use crate::pictures::look_at;
use crate::tags::{Tags, careful};
use crate::xml::{self, Node, unescape};
use crate::zip::{Zip, part};
use crate::{names, nfo};
use lectusplay_core::folder::{PICTURES, split_name};
use std::fs::File;
use std::path::Path;

/// The kinds of books, the best to read first.
pub const BOOKS: [&str; 3] = ["epub", "pdf", "cbz"];
pub(crate) const TEXT: u64 = 4 << 20;
pub(crate) const PICTURE: u64 = 40 << 20;

/// None when it is no book.
pub fn read(path: &Path) -> Option<(Inside, Tags)> {
    careful(path, |path| {
        let kind = split_name(&path.to_string_lossy()).1;
        let mut t = match kind.as_str() {
            "epub" => epub(&mut Zip::open(path).ok_or("no zip")?).ok_or("no book")?.0,
            "cbz" => comic(&mut Zip::open(path).ok_or("no zip")?).ok_or("no pictures")?,
            _ => pdf(path).ok_or("no PDF")?,
        };
        t.cover = picture(path, &kind).is_some();
        Ok((Inside { container: kind, ..Inside::default() }, t))
    })
}
/// The cover in a book.
pub fn cover(path: &Path) -> Option<Vec<u8>> {
    careful(path, |path| Ok(picture(path, &split_name(&path.to_string_lossy()).1).ok_or("no cover")?))
}

fn picture(path: &Path, kind: &str) -> Option<Vec<u8>> {
    match kind {
        "epub" => {
            let mut z = Zip::open(path)?;
            let at = epub(&mut z)?.1?;
            z.read(&at, PICTURE)
        }
        "cbz" => {
            let mut z = Zip::open(path)?;
            let first = pages(&z).into_iter().next()?;
            z.read(&first, PICTURE)
        }
        _ => pdf_cover(path),
    }
    .filter(|b| look_at(b).is_some())
}

/// The name without what stands before a colon, which each program chooses.
pub(crate) fn plain(n: &str) -> &str {
    n.rsplit(':').next().unwrap_or(n)
}
pub(crate) fn all<'a>(n: &'a [Node], name: &str, to: &mut Vec<&'a Node>) {
    for k in n {
        if plain(&k.name) == name {
            to.push(k);
        }
        all(&k.kids, name, to);
    }
}
pub(crate) fn list<'a>(n: &'a [Node], name: &str) -> Vec<&'a Node> {
    let mut l = vec![];
    all(n, name, &mut l);
    l
}

// ---- EPUB and OPF

/// Where the list of all that is in it stands.
pub(crate) fn opf_at(z: &mut Zip) -> Option<String> {
    let c = z.read("META-INF/container.xml", TEXT).map(|b| xml::read(&nfo::text_of(&b))).unwrap_or_default();
    let at = list(&c, "rootfile").first().map(|n| n.mark("full-path").to_string()).filter(|p| !p.is_empty());
    at.or_else(|| z.names().find(|n| n.ends_with(".opf")).map(String::from))
}

/// What it says, and where the cover is in it.
fn epub(z: &mut Zip) -> Option<(Tags, Option<String>)> {
    let at = opf_at(z)?;
    let text = nfo::text_of(&z.read(&at, TEXT)?);
    let n = xml::read(&text);
    let dir = at.rsplit_once('/').map_or("", |x| x.0);
    let cover = opf_cover(&n).map(|c| below(dir, &c));
    // Some do not say which one it is.
    let cover = cover.filter(|c| z.names().any(|n| n.eq_ignore_ascii_case(c))).or_else(|| z.names().find(|n| is_picture(n) && n.to_lowercase().contains("cover")).map(String::from));
    Some((opf_says(&n), cover))
}

pub fn opf(text: &str) -> Tags {
    opf_says(&xml::read(text))
}

/// "../Images/a%20b.jpg" seen from a folder.
pub(crate) fn below(dir: &str, to: &str) -> String {
    let mut l: Vec<&str> = dir.split('/').filter(|x| !x.is_empty()).collect();
    let to = percent(to.split('#').next().unwrap_or(""));
    for x in to.split('/') {
        match x {
            "" | "." => {}
            ".." => drop(l.pop()),
            x => l.push(x),
        }
    }
    l.join("/")
}
pub(crate) fn percent(s: &str) -> String {
    let (b, mut out, mut i) = (s.as_bytes(), vec![], 0);
    while i < b.len() {
        let hex = if b[i] == b'%' { s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok()) } else { None };
        out.push(hex.unwrap_or(b[i]));
        i += if hex.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn opf_cover(n: &[Node]) -> Option<String> {
    let items = list(n, "item");
    let by_id = |id: &str| items.iter().find(|i| i.mark("id") == id && !id.is_empty()).copied();
    let named = || list(n, "meta").into_iter().find(|m| m.mark("name").eq_ignore_ascii_case("cover")).and_then(|m| by_id(m.mark("content")));
    let i = items.iter().find(|i| i.mark("properties").split(' ').any(|p| p == "cover-image")).copied().or_else(named);
    i.filter(|i| i.mark("media-type").starts_with("image/") || is_picture(i.mark("href"))).map(|i| i.mark("href").to_string())
}

fn opf_says(n: &[Node]) -> Tags {
    let metas = list(n, "meta");
    // EPUB 3 says more about a thing in lines that name its id.
    let refined = |id: &str, what: &str| metas.iter().find(|m| !id.is_empty() && m.mark("refines").strip_prefix('#') == Some(id) && m.mark("property") == what).map_or("", |m| m.text.as_str());
    let old = |name: &str| metas.iter().find(|m| m.mark("name") == name).map_or("", |m| m.mark("content")).trim().to_string();
    let text = |name: &str| list(n, name).into_iter().map(|t| t.text.trim()).find(|t| !t.is_empty()).unwrap_or("").to_string();
    let people = |jobs: &[&str]| -> Vec<String> {
        list(n, "creator")
            .into_iter()
            .chain(list(n, "contributor").into_iter().filter(|_| !jobs.contains(&"")))
            .filter(|c| {
                let role = c.marks.iter().find(|m| plain(&m.0) == "role").map_or_else(|| refined(c.mark("id"), "role"), |m| &m.1);
                jobs.contains(&role.trim().to_lowercase().as_str())
            })
            .flat_map(|c| c.text.split(['&', ';']))
            .map(|n| n.trim().to_string())
            .filter(|n| !n.is_empty())
            .take(20)
            .collect()
    };
    let title = list(n, "title").into_iter().find(|t| !t.text.is_empty());
    let sort = title.map(|t| refined(t.mark("id"), "file-as").to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| old("calibre:title_sort"));
    let series = metas.iter().find(|m| m.mark("property") == "belongs-to-collection" && !m.text.is_empty());
    let (album, track) = match series {
        Some(m) if old("calibre:series").is_empty() => (m.text.clone(), refined(m.mark("id"), "group-position").to_string()),
        _ => (old("calibre:series"), old("calibre:series_index")),
    };
    let mut ids = std::collections::BTreeMap::new();
    for i in list(n, "identifier") {
        let digits: String = i.text.chars().filter(|c| c.is_ascii_digit() || *c == 'X').collect();
        let says = i.marks.iter().any(|m| m.1.eq_ignore_ascii_case("isbn")) || i.text.to_lowercase().contains("isbn");
        if says && [10, 13].contains(&digits.len()) {
            ids.entry("isbn".to_string()).or_insert(digits);
        }
    }
    let day = list(n, "date").into_iter().find(|d| !d.marks.iter().any(|m| plain(&m.0) == "event" && m.1 != "publication")).map_or("", |d| d.text.as_str());
    let mut genres: Vec<String> = vec![];
    for s in list(n, "subject").into_iter().flat_map(|s| s.text.split([',', ';'])).map(str::trim) {
        if !s.is_empty() && genres.len() < 20 && !genres.iter().any(|g| g == s) {
            genres.push(s.into());
        }
    }
    Tags {
        title: title.map(|t| t.text.split_whitespace().collect::<Vec<_>>().join(" ")).unwrap_or_default(),
        sort,
        artists: people(&["", "aut"]),
        composers: people(&["nrt"]),
        album,
        track: track.trim().parse::<f32>().ok().filter(|t| (0.0..10_000.0).contains(t)).map_or(0, |t| t as i32),
        date: day_of(day),
        genres,
        about: words(&text("description")),
        publisher: text("publisher"),
        ids,
        ..Tags::default()
    }
}
fn day_of(d: &str) -> String {
    let year = d.get(..4).and_then(|y| y.parse::<i32>().ok()).filter(|y| (1000..2200).contains(y));
    match year {
        // What Calibre writes when it knows none is the year 101.
        None => String::new(),
        Some(y) => nfo::day(d).unwrap_or(y.to_string()),
    }
}

/// A story without the marks of a web page.
fn words(s: &str) -> String {
    if !s.contains('<') {
        return unescape(s).trim().to_string();
    }
    let mut out = String::new();
    let mut rest = s;
    while let Some((before, r)) = rest.split_once('<') {
        out.push_str(before);
        let Some((tag, after)) = r.split_once('>') else {
            rest = "";
            break;
        };
        let tag = tag.trim_start_matches('/').to_lowercase();
        if ["p", "br", "div", "li", "h1", "h2", "h3"].iter().any(|t| tag.split([' ', '/']).next() == Some(t)) && !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        rest = after;
    }
    out.push_str(rest);
    unescape(&out).lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n")
}

// ---- CBZ

pub(crate) fn is_picture(n: &str) -> bool {
    PICTURES.contains(&split_name(n).1.as_str()) || split_name(n).1 == "gif"
}
pub(crate) fn pages(z: &Zip) -> Vec<String> {
    let mut l: Vec<(String, String)> = z
        .names()
        .filter(|n| is_picture(n) && !n.starts_with("__MACOSX") && !n.rsplit('/').next().unwrap_or("").starts_with('.'))
        .map(|n| (n.split('/').map(names::order).collect::<Vec<_>>().join("/"), n.to_string()))
        .collect();
    l.sort();
    l.into_iter().map(|x| x.1).collect()
}
fn comic(z: &mut Zip) -> Option<Tags> {
    if pages(z).is_empty() {
        return None;
    }
    let info = z.names().find(|n| n.to_lowercase().ends_with("comicinfo.xml")).map(String::from);
    let n = info.and_then(|i| z.read(&i, TEXT)).map(|b| xml::read(&nfo::text_of(&b))).unwrap_or_default();
    let text = |name: &str| list(&n, name).first().map_or(String::new(), |t| t.text.clone());
    let many = |name: &str| text(name).split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).take(20).collect::<Vec<_>>();
    let number = |name: &str| text(name).trim().parse::<f32>().ok().filter(|t| (0.0..10_000.0).contains(t)).map_or(0, |t| t as i32);
    let (y, m, d) = (number("year"), number("month"), number("day"));
    Some(Tags {
        title: text("title"),
        album: text("series"),
        track: number("number"),
        artists: many("writer"),
        genres: many("genre"),
        about: words(&text("summary")),
        publisher: text("publisher"),
        date: day_of(&if m > 0 && d > 0 { format!("{y:04}-{m:02}-{d:02}") } else { format!("{y:04}") }),
        ..Tags::default()
    })
}

// ---- PDF. Only what stands in it openly: to read all of it would take a program as large as this one.

fn pdf(path: &Path) -> Option<Tags> {
    let mut f = File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    let mut b = part(&mut f, 0, 2 << 20)?;
    b[..b.len().min(1024)].windows(5).position(|w| w == b"%PDF-")?;
    if len > b.len() as u64 {
        let from = len.saturating_sub(2 << 20).max(b.len() as u64);
        b.extend(part(&mut f, from, 2 << 20)?);
    }
    let mut t = Tags::default();
    // XMP is written so that every program can find it.
    if let Some(i) = find(&b, b"<rdf:RDF", 0) {
        let end = find(&b, b"</rdf:RDF>", i).unwrap_or(b.len()).min(i + (1 << 20));
        let n = xml::read(&String::from_utf8_lossy(&b[i..end]));
        let first = |name: &str| list(&n, name).first().map(|x| list(&x.kids, "li").iter().map(|l| l.text.clone()).filter(|l| !l.is_empty()).collect::<Vec<_>>()).unwrap_or_default();
        t.title = first("title").into_iter().next().unwrap_or_default();
        t.artists = first("creator");
        t.about = first("description").into_iter().next().unwrap_or_default();
    }
    // In a file with a password the names are scrambled, too.
    if find(&b, b"/Encrypt", 0).is_none() {
        let mut from = 0;
        while let Some(i) = find(&b, b"/Producer", from).or_else(|| find(&b, b"/CreationDate", from)) {
            from = i + 1;
            let begin = b[..i].windows(2).rposition(|w| w == b"<<").unwrap_or(0);
            let end = find(&b, b">>", i).unwrap_or(b.len()).min(begin + 20_000).max(i);
            let info = &b[begin..end];
            if t.title.is_empty() {
                t.title = said(info, b"/Title");
            }
            if t.artists.is_empty() {
                t.artists = said(info, b"/Author").split([';', '&']).map(|a| a.trim().to_string()).filter(|a| !a.is_empty()).collect();
            }
        }
    }
    let small = t.title.to_lowercase();
    let made = [".doc", ".docx", ".indd", ".qxd", ".tex", ".dvi", ".pdf", ".ps", ".rtf", ".odt"].iter().any(|e| small.ends_with(e));
    if made || small.starts_with("microsoft ") || small.starts_with("untitled") || !small.chars().any(char::is_alphanumeric) || small.contains('\u{fffd}') {
        t.title.clear();
    }
    t.artists.retain(|a| a.chars().any(char::is_alphabetic) && !a.contains('\u{fffd}'));
    t.title = t.title.chars().take(300).collect();
    Some(t)
}
fn find(b: &[u8], what: &[u8], from: usize) -> Option<usize> {
    b.get(from..)?.windows(what.len()).position(|w| w == what).map(|i| i + from)
}
/// The text behind a name: "(One \(two\))" or "<FEFF004F>".
fn said(b: &[u8], name: &[u8]) -> String {
    let Some(i) = find(b, name, 0) else { return String::new() };
    let rest = b[i + name.len()..].trim_ascii_start();
    let mut out: Vec<u8> = vec![];
    if let Some(r) = rest.strip_prefix(b"(") {
        let (mut deep, mut i) = (1, 0);
        while let Some(&c) = r.get(i) {
            i += 1;
            match c {
                b'\\' => {
                    let octal: Vec<u8> = r[i..].iter().take(3).take_while(|c| (b'0'..b'8').contains(c)).copied().collect();
                    if octal.is_empty() {
                        match r.get(i) {
                            Some(b'n' | b'r' | b't') => out.push(b' '),
                            Some(b'\r' | b'\n') | None => {}
                            Some(c) => out.push(*c),
                        }
                        i += 1;
                    } else {
                        out.push(octal.iter().fold(0u32, |a, c| a * 8 + (c - b'0') as u32) as u8);
                        i += octal.len();
                    }
                    continue;
                }
                b'(' => deep += 1,
                b')' => deep -= 1,
                _ => {}
            }
            if deep == 0 {
                break;
            }
            out.push(c);
        }
    } else if let Some(r) = rest.strip_prefix(b"<") {
        let hex: Vec<u8> = r.iter().take_while(|c| **c != b'>').filter_map(|c| (*c as char).to_digit(16)).map(|d| d as u8).collect();
        out = hex.chunks(2).map(|p| p[0] << 4 | p.get(1).copied().unwrap_or(0)).collect();
    }
    nfo::text_of(&out).trim().to_string()
}
/// Drawing a page needs a program of its own. But scanned books, and those with a cover, begin with a photo of the page.
fn pdf_cover(path: &Path) -> Option<Vec<u8>> {
    let b = part(&mut File::open(path).ok()?, 0, 24 << 20)?;
    let mut from = 0;
    for _ in 0..8 {
        let i = find(&b, b"DCTDecode", from)?;
        from = i + 1;
        let Some(s) = find(&b[..b.len().min(i + 4000)], b"stream", i) else { continue };
        let jpeg = &b[s + 6..];
        let jpeg = &jpeg[jpeg.iter().take(4).position(|c| *c == 0xff).unwrap_or(0)..];
        let Some(end) = find(jpeg, b"endstream", 0) else { continue };
        let Some((w, h, _)) = look_at(&jpeg[..end]) else { continue };
        if h >= 400 && (0.5..0.9).contains(&(w as f32 / h as f32)) {
            return Some(jpeg[..end].to_vec());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_an_opf_says() {
        let t = opf(r##"<?xml version="1.0"?><package xmlns:opf="x"><metadata xmlns:dc="y">
            <dc:title id="t">The  Pier</dc:title><meta refines="#t" property="file-as">Pier, The</meta>
            <dc:creator id="a">Ada Example &amp; Bo Example</dc:creator><meta refines="#a" property="role">aut</meta>
            <dc:creator opf:role="ill">Cy Example</dc:creator><dc:contributor opf:role="nrt">Di Example</dc:contributor>
            <dc:description>&lt;p&gt;Fog &amp;amp; lamps.&lt;/p&gt;&lt;p&gt;Rain.&lt;/p&gt;</dc:description>
            <dc:date>1898-04-01T00:00:00+00:00</dc:date><dc:subject>Sea, Fog</dc:subject><dc:subject>Sea</dc:subject>
            <dc:identifier opf:scheme="ISBN">978-0-00-000000-2</dc:identifier><dc:publisher>Example House</dc:publisher>
            <meta name="calibre:series" content="Harbour"/><meta name="calibre:series_index" content="2.0"/></metadata></package>"##);
        assert_eq!((t.title.as_str(), t.sort.as_str(), t.date.as_str(), t.album.as_str(), t.track), ("The Pier", "Pier, The", "1898-04-01", "Harbour", 2));
        assert_eq!((t.artists, t.composers, t.genres), (vec!["Ada Example".to_string(), "Bo Example".into()], vec!["Di Example".to_string()], vec!["Sea".to_string(), "Fog".into()]));
        assert_eq!((t.about.as_str(), t.publisher.as_str(), t.ids["isbn"].as_str()), ("Fog & lamps.\nRain.", "Example House", "9780000000002"));
        let t = opf(
            r##"<package><metadata><dc:title>X</dc:title><meta property="belongs-to-collection" id="c">Harbour</meta><meta refines="#c" property="group-position">3</meta><dc:date>0101-01-01</dc:date></metadata></package>"##,
        );
        assert_eq!((t.album.as_str(), t.track, t.date.as_str()), ("Harbour", 3, ""));
        assert_eq!(below("OEBPS/text", "../Images/a%20b.jpg#x"), "OEBPS/Images/a b.jpg");
        assert_eq!((percent("%"), percent("%é%4"), below("", "../../x")), ("%".into(), "%é%4".into(), "x".into()));
    }

    #[test]
    fn what_a_pdf_says() {
        assert_eq!(said(br"/Title (One \(two\) (three) \351\n)", b"/Title"), "One (two) (three) \u{e9}");
        assert_eq!(said(b"/Title<FEFF004F006B>", b"/Title"), "Ok");
        for odd in [&b"/Title"[..], b"/Title(", b"/Title(\\", b"/Title(\\7", b"/Title<", b"/Title<F", b"/Title<FEFF0>"] {
            said(odd, b"/Title");
        }
    }

    #[test]
    fn strange_files() {
        let p = std::env::temp_dir().join(format!("lp-pages-{}", std::process::id()));
        for end in ["epub", "cbz", "pdf"] {
            let p = p.with_extension(end);
            for head in
                [&b"PK\x05\x06\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff"[..], b"PK\x01\x02", b"PK\x05\x06", b"%PDF-1.4 /Producer <</DCTDecode stream\xff\xd8", b""]
            {
                for fill in [0u8, 0xff, b'<'] {
                    let mut b = head.to_vec();
                    b.resize(head.len() + 200, fill);
                    std::fs::write(&p, &b).unwrap();
                    let _ = (read(&p), cover(&p));
                }
            }
            let _ = std::fs::remove_file(&p);
        }
    }
}
