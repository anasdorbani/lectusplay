//! Books as they are read: made here, good ones and broken ones.

use lectusplay_library::reading::{BOLD, ITALIC, Piece, Shut, UP, outline, part, picture};
use lectusplay_library::{leaf, leaves};
use std::path::PathBuf;

/// Files one behind the other, not packed.
fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let (mut out, mut list) = (vec![], vec![]);
    for (name, b) in files {
        let at = out.len() as u32;
        let size = (b.len() as u32).to_le_bytes();
        let head = |o: &mut Vec<u8>| {
            o.extend([20, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
            o.extend(size);
            o.extend(size);
            o.extend((name.len() as u16).to_le_bytes());
            o.extend([0, 0]);
        };
        out.extend(b"PK\x03\x04");
        head(&mut out);
        out.extend(name.as_bytes());
        out.extend(*b);
        list.extend(b"PK\x01\x02\x14\x00");
        head(&mut list);
        list.extend([0; 10]);
        list.extend(at.to_le_bytes());
        list.extend(name.as_bytes());
    }
    let (at, len, n) = (out.len() as u32, list.len() as u32, files.len() as u16);
    out.extend(list);
    out.extend(b"PK\x05\x06\0\0\0\0");
    out.extend(n.to_le_bytes());
    out.extend(n.to_le_bytes());
    out.extend(len.to_le_bytes());
    out.extend(at.to_le_bytes());
    out.extend([0, 0]);
    out
}
fn put(name: &str, b: &[u8]) -> PathBuf {
    let d = std::env::temp_dir().join(format!("lp-reading-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join(name), b).unwrap();
    d.join(name)
}
fn png(w: u32, h: u32) -> Vec<u8> {
    let mut o = std::io::Cursor::new(vec![]);
    image::DynamicImage::new_rgb8(w, h).write_to(&mut o, image::ImageFormat::Png).unwrap();
    o.into_inner()
}
fn text(p: &Piece) -> String {
    p.text.iter().map(|r| r.t.as_str()).collect()
}

const BOX: &[u8] = br#"<container><rootfiles><rootfile full-path="OEBPS/book.opf"/></rootfiles></container>"#;
const OPF: &str = r#"<package xmlns:dc="x"><metadata><dc:title>Moby-Dick</dc:title></metadata><manifest>
  <item id="nav" href="nav.xhtml" properties="nav"/><item id="a" href="Text/one%201.xhtml"/><item id="b" href="Text/two.xhtml"/><item id="ncx" href="toc.ncx" media-type="application/x-dtbncx+xml"/><item id="p" href="Images/whale.png"/>
  </manifest><spine toc="ncx" page-progression-direction="ltr"><itemref idref="a"/><itemref idref="b"/><itemref idref="gone"/></spine></package>"#;
const ONE: &str = r##"<?xml version="1.0"?><!DOCTYPE html><html><head><title>never shown</title><link rel="stylesheet" href="../s.css"/><style>.mid { text-align: center }</style></head><body>
  <h1 id="loom">1. <span>Loomings</span></h1>
  <p>Call me   <i>Ishmael</i>. Some years ago&mdash;never mind how <b class="calm">long</b>
     precisely,<sup><a href="two.xhtml#n1">1</a></sup> having <span class="slant big">little</span> or no money.</p>
  <script>if (a < b) document.write("<p>bad</p>")</script><p class="gone">hidden</p><p>&nbsp;</p>
  <p class="mid">* * *</p><hr/>
  <div><img src="../Images/whale.png" alt="A whale"/><img src="http://far.example/x.png"/></div>
  <blockquote><p>So be cheery.</p></blockquote>
  <ol start="3"><li>tar</li><li><p>rope</p><p>and more rope</p></li></ol><ul><li>oil</li></ul>
  <pre>a
  b</pre><p>one<p>two<br/>lines</p>
  <table><tr><td>Ahab</td><td>captain</td></tr></table><p>5 < 6 &amp; 7</p><a id="end"/>
</body></html>"##;
const CSS: &str =
    "@media print { p { display: none } } /* .slant { } */ .slant, p.other { font-style: italic } b.calm { font-weight: normal } .gone { display: none !important } p > .big { font-weight: bold }";

fn book(more: &[(&str, &[u8])], nav: bool) -> Vec<u8> {
    let nav_text = br#"<html><nav xmlns:epub="x" epub:type="landmarks"><ol><li><a href="Text/two.xhtml">Start</a></li></ol></nav><nav epub:type="toc"><ol><li><a href="Text/one%201.xhtml#loom"><span>1.</span> Loomings</a><ol><li><a href="Text/two.xhtml">The Carpet-Bag</a></li></ol></li><li><a href="nowhere.xhtml">Gone</a></li></ol></nav></html>"#;
    let ncx = br#"<ncx><navMap><navPoint><navLabel><text>First</text></navLabel><content src="Text/one%201.xhtml"/><navPoint><navLabel><text>Second</text></navLabel><content src="Text/two.xhtml#n1"/></navPoint></navPoint></navMap></ncx>"#;
    let opf = if nav { OPF.to_string() } else { OPF.replace(r#" properties="nav""#, "") };
    let png = png(8, 6);
    let mut l: Vec<(&str, &[u8])> = vec![
        ("META-INF/container.xml", BOX),
        ("OEBPS/book.opf", opf.as_bytes()),
        ("OEBPS/nav.xhtml", nav_text),
        ("OEBPS/toc.ncx", ncx),
        ("OEBPS/s.css", CSS.as_bytes()),
        ("OEBPS/Images/whale.png", &png),
        ("OEBPS/Text/one 1.xhtml", ONE.as_bytes()),
        ("OEBPS/Text/two.xhtml", br#"<html><body><h2>The Carpet-Bag</h2><p id="n1">A note.</p></body></html>"#),
    ];
    l.extend(more);
    zip(&l)
}

#[test]
fn an_epub() {
    let p = put("a.epub", &book(&[], true));
    let o = outline(&p).unwrap();
    let names: Vec<_> = o.chapters.iter().map(|c| (c.name.as_str(), c.part, c.at.as_str(), c.deep)).collect();
    assert_eq!((names, o.parts.len(), o.back), (vec![("1. Loomings", 0, "loom", 0), ("The Carpet-Bag", 1, "", 1)], 2, false));
    assert_eq!(o.parts[1], 21);

    let l = part(&p, 0).unwrap();
    let said: Vec<_> = l.iter().map(|p| (p.kind, text(p))).collect();
    let want = [
        ("h1", "1. Loomings"),
        ("p", "Call me Ishmael. Some years ago—never mind how long precisely,1 having little or no money."),
        ("p", "* * *"),
        ("hr", ""),
        ("img", ""),
        ("p", "So be cheery."),
        ("li", "tar"),
        ("li", "rope"),
        ("li", "and more rope"),
        ("li", "oil"),
        ("pre", "a\n  b"),
        ("p", "one"),
        ("p", "two\nlines"),
        ("p", "Ahab\u{2003}captain"),
        ("p", "5 < 6 & 7"),
    ];
    assert_eq!(said, want.map(|(k, t)| (k, t.to_string())));
    let run = |t: &str| l[1].text.iter().find(|r| r.t == t).unwrap_or_else(|| panic!("{t}: {:?}", l[1]));
    assert_eq!((run("Ishmael").s, run("little").s, run("1").s, run("1").to.clone()), (ITALIC, ITALIC, UP, Some((1, "n1".into()))));
    assert!(l[1].text.iter().all(|r| r.s & BOLD == 0), "the sheet takes it back: {:?}", l[1]);
    assert_eq!((l[2].side, l[5].deep, &l[0].ids, &l[14].ids), ("center", 1, &vec!["loom".to_string()], &vec!["end".to_string()]));
    assert_eq!(l.iter().map(|p| p.mark.as_str()).filter(|m| !m.is_empty()).collect::<Vec<_>>(), ["3.", "4.", "•"]);
    assert_eq!((l[4].src.as_str(), picture(&p, &l[4].src).map(|b| b == png(8, 6))), ("OEBPS/Images/whale.png", Some(true)));
    assert_eq!((l[4].wide, l[4].high), (8, 6));
    assert_eq!((picture(&p, "OEBPS/book.opf"), picture(&p, "../a.png"), part(&p, 2)), (None, None, None));

    // The older list, and none at all: then the headings are the chapters.
    let o = outline(&put("b.epub", &book(&[], false))).unwrap();
    assert_eq!(o.chapters.iter().map(|c| (c.name.as_str(), c.part, c.deep)).collect::<Vec<_>>(), [("First", 0, 0), ("Second", 1, 1)]);
    let bare = zip(&[("x.opf", br#"<package><manifest><item id="a" href="a.html"/></manifest><spine><itemref idref="a"/></spine></package>"#), ("a.html", b"<h3>Alone</h3>x")]);
    assert_eq!(outline(&put("c.epub", &bare)).unwrap().chapters[0].name, "Alone");
}

#[test]
fn locked_and_broken() {
    let lock = |how: &str| format!(r#"<encryption><EncryptedData><EncryptionMethod Algorithm="{how}"/></EncryptedData></encryption>"#);
    let fonts = book(&[("META-INF/encryption.xml", lock("http://www.idpf.org/2008/embedding").as_bytes())], true);
    let text = book(&[("META-INF/encryption.xml", lock("http://www.w3.org/2001/04/xmlenc#aes128-cbc").as_bytes())], true);
    assert!(outline(&put("d.epub", &fonts)).is_ok());
    let p = put("e.epub", &text);
    assert_eq!((outline(&p), part(&p, 0)), (Err(Shut::Locked), None));
    for (n, b) in [&b""[..], b"PK\x05\x06", b"%PDF-1.4 and nothing", &book(&[], true)[..2000]].iter().enumerate() {
        for end in ["epub", "cbz", "pdf"] {
            let p = put(&format!("bad{n}.{end}"), b);
            assert!(outline(&p).is_err() && leaves(&p).is_err() && leaf(&p, 0, 800).is_none() && part(&p, 0).is_none(), "{n} {end}");
        }
    }
    // Opened thousands of times and never closed.
    let deep = format!("<body>{}deep", "<div><p><b>".repeat(20_000));
    let b = zip(&[("x.opf", br#"<package><manifest><item id="a" href="a.html"/></manifest><spine><itemref idref="a"/></spine></package>"#), ("a.html", deep.as_bytes())]);
    assert_eq!(text_of(&part(&put("f.epub", &b), 0).unwrap()), "deep");
}
fn text_of(l: &[Piece]) -> String {
    l.iter().map(text).collect()
}

#[test]
fn comics() {
    let (a, b) = (png(40, 60), png(2000, 1000));
    let p = put("a.cbz", &zip(&[("p10.png", &b), ("p2.png", &a), ("__MACOSX/p1.png", b"x"), ("ComicInfo.xml", b"<ComicInfo><Manga>YesAndRightToLeft</Manga></ComicInfo>")]));
    let l = leaves(&p).unwrap();
    assert_eq!((l.count, l.back), (2, true));
    // The second is before the tenth; only the one that is much too large is made smaller.
    let size = |n, wide| leaf(&p, n, wide).map(|(b, k)| (image::load_from_memory(&b).map(|i| (i.width(), i.height())).unwrap(), k));
    assert_eq!((size(0, 800), size(1, 800), size(1, 0), size(2, 0)), (Some(((40, 60), "image/png")), Some(((800, 400), "image/jpeg")), Some(((2000, 1000), "image/png")), None));
}

/// Two pages, the second on its side, with a black field and a word.
fn pdf() -> Vec<u8> {
    let draw = "0 0 0 rg 20 20 60 60 re f BT /F1 24 Tf 20 150 Td (Whale) Tj ET";
    let page = |more: &str| format!("<</Type/Page/Parent 2 0 R/MediaBox[0 0 200 300]{more}/Contents 5 0 R/Resources<</Font<</F1 6 0 R>>>>>>");
    let l = [
        "<</Type/Catalog/Pages 2 0 R>>".to_string(),
        "<</Type/Pages/Kids[3 0 R 4 0 R]/Count 2>>".into(),
        page(""),
        page("/Rotate 90"),
        format!("<</Length {}>>stream\n{draw}\nendstream", draw.len()),
        "<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>".into(),
    ];
    let mut o = "%PDF-1.4\n".to_string();
    let at: Vec<usize> = l
        .iter()
        .enumerate()
        .map(|(n, x)| {
            let at = o.len();
            o += &format!("{} 0 obj{x}endobj\n", n + 1);
            at
        })
        .collect();
    let list = o.len();
    o += "xref\n0 7\n0000000000 65535 f \n";
    at.iter().for_each(|a| o += &format!("{a:010} 00000 n \n"));
    (o + &format!("trailer<</Size 7/Root 1 0 R>>\nstartxref\n{list}\n%%EOF")).into_bytes()
}

#[test]
fn a_pdf() {
    let p = put("a.PDF", &pdf());
    assert_eq!(leaves(&p).map(|l| (l.count, l.back)), Ok((2, false)));
    let see = |n, wide| image::load_from_memory(&leaf(&p, n, wide).unwrap().0).unwrap().to_luma8();
    let i = see(0, 400);
    let dark = |x: u32, y: u32| i.get_pixel(x, y)[0] < 40;
    assert_eq!((i.dimensions(), dark(100, 500), dark(300, 500)), ((400, 600), true, false));
    assert!((40..180).any(|x| (250..300).any(|y| dark(x, y))), "the word is drawn");
    assert_eq!((see(1, 600).dimensions(), leaf(&p, 2, 400)), ((600, 400), None));
}
