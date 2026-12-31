//! Photos: albums out of folders, days and cameras out of EXIF, and what nobody else is told.

mod home;
use exif::experimental::Writer;
use exif::{Field, In, Rational, Tag as T, Value};
use home::*;

/// A photo as a camera writes it. `turn` as EXIF counts.
fn photo(wide: u32, high: u32, taken: &str, turn: u16, place: bool) -> Vec<u8> {
    let r = |a, b| Rational { num: a, denom: b };
    let text = |s: &str| Value::Ascii(vec![s.as_bytes().to_vec()]);
    let mut l = vec![
        (T::DateTimeOriginal, text(taken)),
        (T::Orientation, Value::Short(vec![turn])),
        (T::Make, text("Example")),
        (T::Model, text("Lamp 1")),
        (T::FNumber, Value::Rational(vec![r(28, 10)])),
        (T::ExposureTime, Value::Rational(vec![r(1, 250)])),
        (T::PhotographicSensitivity, Value::Short(vec![200])),
    ];
    if place {
        l.push((T::GPSLatitudeRef, text("S")));
        l.push((T::GPSLatitude, Value::Rational(vec![r(12, 1), r(34, 1), r(5678, 100)])));
        l.push((T::GPSLongitudeRef, text("E")));
        l.push((T::GPSLongitude, Value::Rational(vec![r(98, 1), r(45, 1), r(0, 1)])));
    }
    let l: Vec<Field> = l.into_iter().map(|(tag, value)| Field { tag, ifd_num: In::PRIMARY, value }).collect();
    let mut w = Writer::new();
    l.iter().for_each(|f| w.push_field(f));
    let mut b = std::io::Cursor::new(vec![]);
    w.write(&mut b, false).unwrap();
    let mut data = b"Exif\0\0".to_vec();
    data.extend(b.into_inner());
    let j = jpeg(wide, high);
    let mut out = vec![0xff, 0xd8, 0xff, 0xe1];
    out.extend(((data.len() + 2) as u16).to_be_bytes());
    out.extend(data);
    out.extend(&j[2..]);
    out
}

#[test]
fn albums_and_days() {
    let d = Dir::new();
    d.put("2021/Summer/IMG_2.jpg", photo(200, 100, "2021:07:02 10:00:00", 6, true));
    d.put("2021/Summer/IMG_9.jpg", photo(200, 100, "2021:07:01 09:00:00", 1, false));
    // The moving picture of a phone, and a real video.
    d.put("2021/Summer/IMG_2.mov", "a second");
    d.put("2021/Summer/Pier.mp4", "a video");
    d.put("2021/Summer/IMG_20210703_120000.png", jpeg(50, 50));
    d.put("2021/Winter/Snow/Hill.jpg", photo(300, 200, "2021:12:24 18:00:00", 1, false));
    d.put("Pier.jpg", jpeg(40, 30));
    d.put("no photo.jpg", "nothing");
    d.put("notes.txt", "x");
    let out = stand::stand(Box::new(|_| None));
    let l = begun_as(&d, FolderKind::Photos, &out.at);
    assert_eq!(names(&l, Sort::PhotoAlbum), ["2021", "Snow", "Summer", "Winter"]);
    let (year, summer, winter) = (named(&l, Sort::PhotoAlbum, "2021"), named(&l, Sort::PhotoAlbum, "Summer"), named(&l, Sort::PhotoAlbum, "Winter"));
    assert_eq!((year.parent.as_str(), within(&l, &year), within(&l, &winter)), ("", vec!["Summer".to_string(), "Winter".into()], vec!["Snow".to_string()]));
    // By their time; what has none stands behind.
    assert_eq!(within(&l, &summer), ["IMG 9", "IMG 2", "IMG 20210703 120000", "Pier"]);
    assert_eq!((summer.facts.date.as_deref(), summer.folder.as_str()), (Some("2021-07-01"), "films"));

    let p = named(&l, Sort::Photo, "IMG 2");
    let s = p.more.as_ref().unwrap().photo.clone().unwrap();
    assert_eq!((s.taken.as_str(), s.wide, s.high, s.turn), ("2021-07-02T10:00:00", 100, 200, 6));
    assert_eq!((s.maker.as_str(), s.model.as_str(), s.aperture, s.exposure, s.iso), ("Example", "Lamp 1", Some(2.8), Some(0.004), Some(200)));
    assert_eq!((p.facts.date.as_deref(), p.facts.year, p.files[0].inside.container.as_str(), p.folder.as_str()), (Some("2021-07-02"), Some(2021), "jpeg", "films"));
    assert_eq!(named(&l, Sort::Photo, "IMG 20210703 120000").facts.date.as_deref(), Some("2021-07-03"));
    // Smaller ones are turned the right way, and albums have the first photo in or below them.
    assert_eq!(size(&l.picture(&p.id, Look::Poster, 0, 50, 0).unwrap()), (50, 100));
    assert_eq!(size(&l.picture(&winter.id, Look::Poster, 0, 150, 0).unwrap()), (150, 100));
    assert!(!named(&l, Sort::Photo, "no photo").files[0].broken.is_empty());
    let c = l.counts();
    assert_eq!((c.photos, c.videos, c.movies), (6, 1, 0));

    // Where it was taken is in the file and nowhere else, not in a smaller picture either.
    assert!(s.place && !named(&l, Sort::Photo, "IMG 9").more.as_ref().unwrap().photo.as_ref().unwrap().place);
    let (north, east) = l.photo_place(&p.id).unwrap();
    assert!((north + 12.582_438).abs() < 0.000_01 && (east - 98.75).abs() < 0.000_01, "{north} {east}");
    // An address of a picture opens without a login, so that is no picture either, in any size.
    for (id, wide) in [(&p.id, 0), (&p.id, 50), (&p.id, 3840), (&summer.id, 0), (&year.id, 0)] {
        let s = l.picture(id, Look::Poster, 0, wide, 0).unwrap();
        assert!(!fs::read(&s.path).unwrap().windows(4).any(|w| w == b"Exif"), "{id} {wide}");
        assert!(!s.path.starts_with(d.films()));
    }
    assert_eq!(size(&l.picture(&p.id, Look::Poster, 0, 0, 0).unwrap()), (100, 200));
    l.stop();
    for f in ["index", "hand.jsonl"] {
        let text = fs::read_to_string(d.0.join("data/library").join(f)).unwrap_or_default();
        assert!(!text.contains("12.58") && !text.contains("98.75") && !text.contains("GPS"));
    }
    // And nobody outside is asked anything about photos.
    assert_eq!(out.len(), 0);
}

#[test]
fn albums_keep_their_number() {
    let d = Dir::new();
    d.put("Summer/1.jpg", photo(60, 40, "2021:07:02 10:00:00", 1, false));
    d.put("Summer/2.jpg", photo(60, 41, "2021:07:02 11:00:00", 1, false));
    let l = begun_as(&d, FolderKind::Photos, "");
    let (album, one) = (named(&l, Sort::PhotoAlbum, "Summer"), named(&l, Sort::Photo, "1"));
    l.hand(&album.id, serde_json::json!({"about": "Mine."})).unwrap();
    fs::rename(d.films().join("Summer"), d.films().join("Summer 2021")).unwrap();
    looked(&l);
    // A photo that was changed is still the same.
    d.put("Summer 2021/1.jpg", photo(80, 40, "2021:07:03 10:00:00", 1, false));
    looked(&l);
    read_all(&l);
    until("the other day", || l.shelf().find(&one.id).is_some_and(|i| i.facts.date.as_deref() == Some("2021-07-03")));
    let now = named(&l, Sort::PhotoAlbum, "Summer 2021");
    assert_eq!((now.id.as_str(), now.facts.about.as_deref(), within(&l, &now)), (album.id.as_str(), Some("Mine."), vec!["2".to_string(), "1".into()]));
    l.stop();
    drop(l);
    // At the next start nothing is read again, and it looks the same.
    let l = open(&d, "");
    let s = l.shelf();
    assert_eq!((s.find(&album.id).unwrap().name(), s.find(&one.id).unwrap().more.as_ref().unwrap().photo.as_ref().unwrap().wide), ("Summer 2021", 80));
}
