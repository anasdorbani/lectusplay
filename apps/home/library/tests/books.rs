//! Books and audiobooks.

mod home;
use home::*;
use lofty::tag::ItemKey::{AlbumArtist, AlbumTitle, Composer, TrackArtist, TrackNumber, TrackTitle};
use std::io::Write;

/// A ZIP with these files, every second one packed.
fn zip(files: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let (mut out, mut list) = (vec![], vec![]);
    for (n, (name, data)) in files.iter().enumerate() {
        let packed = if n % 2 == 1 {
            let mut e = flate2::write::DeflateEncoder::new(vec![], flate2::Compression::default());
            e.write_all(data).unwrap();
            e.finish().unwrap()
        } else {
            data.clone()
        };
        let mut head = vec![20, 0, 0, 0, if n % 2 == 1 { 8 } else { 0 }, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        head.extend((packed.len() as u32).to_le_bytes());
        head.extend((data.len() as u32).to_le_bytes());
        head.extend((name.len() as u16).to_le_bytes());
        head.extend([0, 0]);
        list.extend(b"PK\x01\x02\x14\0");
        list.extend(&head);
        list.extend([0; 10]);
        list.extend((out.len() as u32).to_le_bytes());
        list.extend(name.as_bytes());
        out.extend(b"PK\x03\x04");
        out.extend(head);
        out.extend(name.as_bytes());
        out.extend(packed);
    }
    let at = out.len() as u32;
    out.extend(&list);
    out.extend(b"PK\x05\x06\0\0\0\0");
    out.extend([files.len() as u8, 0, files.len() as u8, 0]);
    out.extend((list.len() as u32).to_le_bytes());
    out.extend(at.to_le_bytes());
    out.extend([0, 0]);
    out
}
fn opf(title: &str, about: &str) -> String {
    format!(
        r#"<package><metadata><dc:title>{title}</dc:title><dc:creator opf:role="aut">Ada Example</dc:creator><dc:date>1898-04-01</dc:date><dc:description>{about}</dc:description>
        <meta name="cover" content="c"/><meta name="calibre:series" content="Harbour"/><meta name="calibre:series_index" content="2"/></metadata>
        <manifest><item id="c" href="../img/a%20b.jpg" media-type="image/jpeg"/></manifest></package>"#
    )
}
fn epub(title: &str) -> Vec<u8> {
    let c = r#"<container><rootfiles><rootfile full-path="OEBPS/text/book.opf"/></rootfiles></container>"#;
    zip(&[("mimetype", b"application/epub+zip".to_vec()), ("META-INF/container.xml", c.into()), ("OEBPS/text/book.opf", opf(title, "Of fog.").into()), ("OEBPS/img/a b.jpg", jpeg(60, 90))])
}
fn pdf(title: &str, cover: &[u8]) -> Vec<u8> {
    let mut b = format!("%PDF-1.4\n1 0 obj <</Title(A chapter)/Parent 2 0 R>> endobj\n3 0 obj <</Subtype/Image/Filter/DCTDecode/Length {}>> stream\n", cover.len()).into_bytes();
    b.extend(cover);
    b.extend(format!("\nendstream endobj\n9 0 obj <</Producer(Example)/Title({title})/Author(Bo Example)>> endobj\ntrailer<</Info 9 0 R>>\n%%EOF").into_bytes());
    b
}
fn people(i: &Item) -> Vec<(String, String)> {
    i.facts.people.iter().map(|p| (p.name.clone(), p.part.clone())).collect()
}
fn who(n: &str, p: &str) -> (String, String) {
    (n.into(), p.into())
}

#[test]
fn books() {
    let d = Dir::new();
    d.put("Ada Example/The Pier/pier.epub", epub("The Pier"));
    d.put("Ada Example/The Pier/pier.pdf", pdf("The Pier as PDF", &jpeg(500, 700)));
    d.put("scan.pdf", pdf("Microsoft Word - scan.doc", &jpeg(500, 700)));
    d.put("Bo Example - Lamps (1901).pdf", b"%PDF-1.4 nothing more");
    let info = "<ComicInfo><Title>Rain</Title><Series>Harbour Comics</Series><Number>3</Number><Writer>Cy Example, Di Example</Writer><Year>1932</Year></ComicInfo>";
    d.put("rain.cbz", zip(&[("p/10.jpg", jpeg(30, 31)), ("p/2.jpg", jpeg(20, 21)), ("ComicInfo.xml", info.into()), (".x/1.jpg", jpeg(1, 1))]));
    d.put("broken.epub", "nothing");
    let l = begun_as(&d, FolderKind::Books, "");
    assert_eq!(names(&l, Sort::Book), ["broken", "Lamps", "The Pier", "Rain", "scan"]);
    let p = named(&l, Sort::Book, "The Pier");
    // One book in two files, the EPUB first.
    assert_eq!(p.files.iter().map(|f| f.inside.container.as_str()).collect::<Vec<_>>(), ["epub", "pdf"]);
    assert_eq!((p.facts.collection.as_ref().unwrap().0.as_str(), p.facts.number, p.facts.date.as_deref(), p.facts.about.as_deref()), ("Harbour", Some(2), Some("1898-04-01"), Some("Of fog.")));
    assert_eq!(people(&p), [who("Ada Example", "Author")]);
    assert_eq!(size(&l.picture(&p.id, Look::Poster, 0, 0, 0).unwrap()), (60, 90));
    let r = named(&l, Sort::Book, "Rain");
    assert_eq!((r.facts.year, r.facts.number, people(&r).len(), size(&l.picture(&r.id, Look::Poster, 0, 0, 0).unwrap())), (Some(1932), Some(3), 2, (20, 21)));
    let s = named(&l, Sort::Book, "scan");
    assert_eq!((people(&s), size(&l.picture(&s.id, Look::Poster, 0, 0, 0).unwrap())), (vec![who("Bo Example", "Author")], (500, 700)));
    let b = named(&l, Sort::Book, "Lamps");
    assert_eq!((b.facts.year, people(&b), b.facts.pictures.len()), (Some(1901), vec![who("Bo Example", "Author")], 0));
    assert!(!named(&l, Sort::Book, "broken").files[0].broken.is_empty());
    assert_eq!((l.counts().books, l.counts().movies), (5, 0));

    // What Calibre writes beside it counts more, also when that changes.
    d.put("Ada Example/The Pier/metadata.opf", opf("The Pier again", "Of lamps."));
    d.put("Ada Example/The Pier/cover.jpg", jpeg(70, 100));
    looked(&l);
    until("the OPF", || l.shelf().find(&p.id).is_some_and(|i| i.name() == "The Pier again" && i.facts.about.as_deref() == Some("Of lamps.")));
    assert_eq!(size(&l.picture(&p.id, Look::Poster, 0, 0, 0).unwrap()), (70, 100));
    d.put("Ada Example/The Pier/metadata.opf", opf("The Pier once more", "Of lamps and fog."));
    looked(&l);
    until("the other OPF", || l.shelf().find(&p.id).is_some_and(|i| i.name() == "The Pier once more"));
    fs::remove_file(d.films().join("Ada Example/The Pier/metadata.opf")).unwrap();
    looked(&l);
    until("the book itself", || l.shelf().find(&p.id).is_some_and(|i| i.name() == "The Pier"));
    // A new one is told when it was read.
    assert!(added(&l).is_empty());
    d.put("fog.epub", epub("Fog"));
    looked(&l);
    until("the news", || !added(&l).is_empty());
    assert_eq!(added(&l), [[named(&l, Sort::Book, "Fog").id.clone()]]);
}

#[test]
fn audiobooks() {
    let d = Dir::new();
    let t = |title: &'static str, n: &'static str| {
        vec![(TrackTitle, title), (TrackNumber, n), (AlbumTitle, "The Pier"), (AlbumArtist, "Ada Example"), (TrackArtist, "Cy Example"), (Composer, "Bo Example")]
    };
    song(&d, "Ada Example/The Pier/CD1/02.mp3", &t("Lamps", "2"), None);
    song(&d, "Ada Example/The Pier/CD1/10.mp3", &t("Rain", "10"), None);
    song(&d, "Ada Example/The Pier/CD2/01.mp3", &t("Ice", "1"), None);
    d.put("Ada Example/The Pier/cover.jpg", jpeg(50, 50));
    // Without tags.
    d.put("Bo Example/Fog/1.mp3", mp3());
    d.put("Bo Example/Fog/2.mp3", mp3());
    // One file with chapters.
    d.put("Whole.m4b", "for the program that pretends");
    let l = begun_as(&d, FolderKind::AudioBooks, "");
    assert_eq!(names(&l, Sort::AudioBook), ["Fog", "The Pier", "Whole"]);
    let p = named(&l, Sort::AudioBook, "The Pier");
    assert_eq!(people(&p), [who("Ada Example", "Author"), who("Bo Example", "Reader")]);
    let c = p.chapters();
    assert_eq!(c.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["Lamps", "Rain", "Ice"]);
    let parts = &p.more.as_ref().unwrap().parts;
    assert!(c[0].ms == 0 && c[1].ms == parts[0].ms && p.ms() == parts.iter().map(|p| p.ms).sum::<u64>() && p.ms() > 2900);
    // Each part is found by its number, and is a part of this book.
    assert!(parts.iter().all(|x| l.shelf().find(&x.id).is_some_and(|i| i.id == p.id)));
    assert_eq!(size(&l.picture(&p.id, Look::Poster, 0, 0, 0).unwrap()), (50, 50));
    let f = named(&l, Sort::AudioBook, "Fog");
    assert_eq!((people(&f), f.chapters().len(), f.chapters()[1].name.as_str()), (vec![who("Bo Example", "Author")], 2, "2"));
    let w = named(&l, Sort::AudioBook, "Whole");
    assert_eq!((w.chapters().len(), w.chapters()[0].name.as_str(), w.ms(), w.facts.minutes), (3, "Intro", 600_000, Some(10)));
    assert!(w.files[0].marks.is_empty());
    assert_eq!(l.counts().audiobooks, 3);

    // A new first file, and it is still that book, with all its chapters.
    song(&d, "Ada Example/The Pier/CD1/01.mp3", &t("Fog", "1"), None);
    looked(&l);
    until("four chapters", || l.shelf().find(&p.id).is_some_and(|i| i.chapters().len() == 4 && i.chapters()[0].name == "Fog"));
    assert_eq!(l.counts().audiobooks, 3);
}
