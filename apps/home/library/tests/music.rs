//! Music: albums and artists out of tags, folders and pictures.

mod home;
use home::*;
use lofty::tag::ItemKey;

use ItemKey::{AlbumArtist, AlbumTitle, DiscNumber, Genre, RecordingDate, TrackArtist, TrackNumber, TrackTitle, UnsyncLyrics};

fn music(d: &Dir) -> Lib {
    begun_as(d, FolderKind::Music, "")
}
#[test]
fn albums_and_artists() {
    let d = Dir::new();
    let base =
        |t: &'static str, n: &'static str| vec![(TrackTitle, t), (TrackNumber, n), (AlbumTitle, "Songs of the Pier"), (AlbumArtist, "Ada Example"), (RecordingDate, "1999-05-03"), (Genre, "Folk")];
    let with = |mut l: Vec<(ItemKey, &'static str)>, k, v| {
        l.push((k, v));
        l
    };
    song(&d, "Ada Example/Songs (1999)/CD1/b.mp3", &with(with(base("Fog", "2"), TrackArtist, "Ada Example feat. Bo Example"), DiscNumber, "1"), None);
    song(&d, "Ada Example/Songs (1999)/CD1/a.mp3", &with(with(base("Lamps", "1"), TrackArtist, "Ada Example"), DiscNumber, "1"), None);
    // Both discs say that they are the first.
    song(&d, "Ada Example/Songs (1999)/CD2/c.mp3", &with(with(base("Rain", "1"), TrackArtist, "Ada Example"), DiscNumber, "1"), None);
    d.put("Ada Example/Songs (1999)/cover.jpg", jpeg(90, 90));
    d.put("Ada Example/artist.jpg", jpeg(80, 80));
    d.put("Ada Example/artist.nfo", "<artist><name>Ada Example</name><biography>Sings of fog.</biography></artist>");
    d.put("Ada Example/Songs (1999)/album.nfo", "<album><title>Songs of the Pier</title><review>Twelve lamps.</review></album>");
    d.put("Ada Example/Songs (1999)/CD1/a.lrc", "[00:01.00]One lamp\n[00:02.50]Two lamps");
    // Without any tags the folders say it.
    d.put("Cy Example/1987 - Ice [MP3]/01 - Cold.mp3", mp3());
    d.put("Cy Example/1987 - Ice [MP3]/02 - Cy Example - Colder.mp3", mp3());
    // By several people, and nobody says so.
    song(&d, "Mixed/x.mp3", &[(TrackTitle, "X"), (TrackNumber, "1"), (AlbumTitle, "Harbour"), (TrackArtist, "Bo Example")], Some(jpeg(70, 70)));
    song(&d, "Mixed/y.mp3", &[(TrackTitle, "Y"), (TrackNumber, "2"), (AlbumTitle, "Harbour"), (TrackArtist, "Di Example"), (UnsyncLyrics, "Why\nnot")], None);
    // Alone.
    song(&d, "z.mp3", &[(TrackTitle, "Z"), (TrackArtist, "Bo Example")], Some(jpeg(60, 60)));
    // No sound, only the name of one.
    d.put("Cy Example/broken/07 broken.mp3", "nothing");

    let l = music(&d);
    until("the stories", || named(&l, Sort::Artist, "Ada Example").facts.about.is_some() && named(&l, Sort::Album, "Songs of the Pier").facts.about.is_some());
    assert_eq!(names(&l, Sort::Album), ["broken", "Harbour", "Ice", "Songs of the Pier"]);
    assert_eq!(names(&l, Sort::Artist), ["Ada Example", "Bo Example", "Cy Example", "Di Example", "Various Artists"]);

    let a = named(&l, Sort::Album, "Songs of the Pier");
    let place = |n: &str| (named(&l, Sort::Song, n).facts.season, named(&l, Sort::Song, n).facts.number);
    assert_eq!((place("Lamps"), place("Fog"), place("Rain")), ((Some(1), Some(1)), (Some(1), Some(2)), (Some(2), Some(1))));
    assert_eq!(within(&l, &a), ["Lamps", "Fog", "Rain"]);
    assert_eq!((a.facts.year, a.facts.date.as_deref(), a.facts.genres.as_slice(), a.facts.about.as_deref()), (Some(1999), Some("1999-05-03"), &["Folk".to_string()][..], Some("Twelve lamps.")));
    assert_eq!(size(&l.picture(&a.id, Look::Poster, 0, 0, 0).unwrap()), (90, 90));
    let ada = named(&l, Sort::Artist, "Ada Example");
    assert_eq!((a.parent.as_str(), within(&l, &ada), ada.members.as_slice()), (ada.id.as_str(), vec!["Songs of the Pier".to_string()], &[a.id.clone()][..]));
    assert_eq!((ada.facts.about.as_deref(), size(&l.picture(&ada.id, Look::Poster, 0, 0, 0).unwrap())), (Some("Sings of fog."), (80, 80)));

    let fog = named(&l, Sort::Song, "Fog");
    let more = fog.more.clone().unwrap();
    assert_eq!((fog.parent.as_str(), fog.facts.season, fog.facts.number, more.album.as_str()), (a.id.as_str(), Some(1), Some(2), "Songs of the Pier"));
    assert_eq!(more.artists.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), ["Ada Example", "Bo Example"]);
    assert_eq!((more.album_artists[0].id.as_str(), fog.files[0].inside.container.as_str(), fog.files[0].inside.streams[0].codec.as_str()), (ada.id.as_str(), "mp3", "mp3"));
    assert!((900..1200).contains(&fog.files[0].inside.ms), "{}", fog.files[0].inside.ms);
    assert_eq!(named(&l, Sort::Song, "Rain").facts.season, Some(2));

    // Words, beside the song and in it.
    let lamps = named(&l, Sort::Song, "Lamps");
    let w = l.words(&lamps.id).unwrap();
    assert_eq!((lamps.more.as_ref().unwrap().words, w.timed, w.lines[1].ms, w.lines[1].text.as_str()), (true, true, 2500, "Two lamps"));
    let w = l.words(&named(&l, Sort::Song, "Y").id).unwrap();
    assert_eq!((w.timed, w.lines.len()), (false, 2));
    assert!(l.words(&fog.id).is_none() && !more.words);

    let ice = named(&l, Sort::Album, "Ice");
    assert_eq!((within(&l, &ice), ice.facts.year), (vec!["Cold".to_string(), "Colder".to_string()], Some(1987)));
    let h = named(&l, Sort::Album, "Harbour");
    assert_eq!(h.more.as_ref().unwrap().album_artists[0].name, "Various Artists");
    assert_eq!(size(&l.picture(&h.id, Look::Poster, 0, 0, 0).unwrap()), (70, 70));
    assert_eq!(size(&l.picture(&h.id, Look::Poster, 0, 35, 0).unwrap()), (35, 35));
    let (z, bo) = (named(&l, Sort::Song, "Z"), named(&l, Sort::Artist, "Bo Example"));
    assert_eq!((z.parent.as_str(), size(&l.picture(&z.id, Look::Poster, 0, 0, 0).unwrap())), ("", (60, 60)));
    // Bo is on three songs, and has no album.
    assert_eq!((bo.members.len(), within(&l, &bo).len()), (3, 0));
    let c = l.counts();
    assert_eq!((c.albums, c.artists, c.songs, c.movies, c.videos), (4, 5, 9, 0, 0));
    assert_eq!(l.folder_states()[0].count, 9);
}

#[test]
fn numbers_stay() {
    let d = Dir::new();
    let t = |title: &'static str, n: &'static str, album: &'static str| vec![(TrackTitle, title), (TrackNumber, n), (AlbumTitle, album), (AlbumArtist, "Ada Example"), (TrackArtist, "Ada Example")];
    song(&d, "A/Fog/1.mp3", &t("One", "1", "Fog"), None);
    song(&d, "A/Fog/2.mp3", &t("Two", "2", "Fog"), None);
    // The same album once more.
    song(&d, "A/Fog again/1.mp3", &t("One again", "1", "Fog"), None);
    song(&d, "A/Fog again/2.mp3", &t("Two again", "2", "Fog"), None);
    let l = music(&d);
    let read = l.read.load(SeqCst);
    assert_eq!((names(&l, Sort::Album).len(), read), (2, 0));
    let (one, two) = (named(&l, Sort::Song, "One"), named(&l, Sort::Song, "Two"));
    l.hand(&one.parent, serde_json::json!({"about": "Mine."})).unwrap();
    until("the edit", || l.shelf().find(&one.parent).is_some_and(|a| a.facts.about.as_deref() == Some("Mine.")));
    // Other tags, another name, another album: still the same songs.
    tag(&d, "A/Fog/1.mp3", &t("One, sung again", "1", "Lamps"), None);
    tag(&d, "A/Fog/2.mp3", &t("Two", "2", "Lamps"), None);
    looked(&l);
    until("the other name", || names(&l, Sort::Album).contains(&"Lamps".to_string()));
    let s = l.shelf();
    assert_eq!((s.find(&one.id).unwrap().name(), s.find(&two.id).unwrap().name()), ("One, sung again", "Two"));
    let album = s.find(&s.find(&one.id).unwrap().parent).unwrap().clone();
    // What somebody typed goes along.
    assert_eq!((album.name(), album.facts.about.as_deref()), ("Lamps", Some("Mine.")));
    fs::rename(d.films().join("A/Fog"), d.films().join("A/Lamps")).unwrap();
    looked(&l);
    assert_eq!(l.shelf().find(&two.id).unwrap().files[0].way, "A/Lamps/2.mp3");
    l.stop();

    // All of it is there at the next start, and nothing is read again.
    let l = open(&d, "");
    let s = l.shelf();
    assert_eq!((s.find(&one.id).unwrap().parent.as_str(), s.find(&one.id).unwrap().more.as_ref().unwrap().album.as_str()), (album.id.as_str(), "Lamps"));
    l.begin();
    looked(&l);
    assert_eq!(names(&l, Sort::Album), ["Fog", "Lamps"]);
    // They go when the songs do.
    fs::remove_dir_all(d.films().join("A/Lamps")).unwrap();
    looked(&l);
    assert_eq!((names(&l, Sort::Album), l.counts().songs), (vec!["Fog".to_string()], 2));
}

#[test]
fn better_copies_and_a_lost_index() {
    let d = Dir::new();
    let t = |title: &'static str, n: &'static str| vec![(TrackTitle, title), (TrackNumber, n), (AlbumTitle, "Fog"), (AlbumArtist, "Ada Example"), (TrackArtist, "Ada Example")];
    song(&d, "A/Fog/1 One.mp3", &t("One", "1"), None);
    song(&d, "A/Fog/2 Two.mp3", &t("Two", "2"), None);
    let l = music(&d);
    let (one, two, album) = (named(&l, Sort::Song, "One"), named(&l, Sort::Song, "Two"), named(&l, Sort::Album, "Fog"));
    l.hand(&album.id, serde_json::json!({"about": "Mine."})).unwrap();
    // A FLAC in the place of the MP3: the same song.
    fs::remove_file(d.films().join("A/Fog/1 One.mp3")).unwrap();
    d.put("A/Fog/1 One.flac", flac());
    looked(&l);
    read_all(&l);
    let i = l.shelf().find(&one.id).unwrap().clone();
    assert_eq!((i.sort, i.files[0].way.as_str(), i.files[0].inside.container.as_str(), i.parent.as_str()), (Sort::Song, "A/Fog/1 One.flac", "flac", album.id.as_str()));
    // Another song in that folder is another one.
    song(&d, "A/Fog/3 Three.mp3", &t("Three", "3"), None);
    looked(&l);
    read_all(&l);
    assert!(![&one.id, &two.id].contains(&&named(&l, Sort::Song, "Three").id));
    l.stop();
    drop(l);

    // Without the index everything is read again, and has the numbers it had.
    fs::remove_file(d.0.join("data/library/index")).unwrap();
    let l = music(&d);
    let s = l.shelf();
    assert_eq!((s.find(&one.id).unwrap().files[0].way.as_str(), s.find(&two.id).unwrap().name()), ("A/Fog/1 One.flac", "Two"));
    let again = named(&l, Sort::Album, "Fog");
    assert_eq!((again.id.as_str(), again.facts.about.as_deref()), (album.id.as_str(), Some("Mine.")));
    assert_eq!(within(&l, &again).len(), 3);
}

#[test]
fn new_albums_are_told() {
    let d = Dir::new();
    let t = |title: &'static str, n: &'static str, album: &'static str| vec![(TrackTitle, title), (TrackNumber, n), (AlbumTitle, album), (AlbumArtist, "Ada Example")];
    song(&d, "Fog/1.mp3", &t("One", "1", "Fog"), None);
    let l = music(&d);
    assert_eq!(added(&l), Vec::<Vec<String>>::new());
    song(&d, "Lamps/1.mp3", &t("Lamp", "1", "Lamps"), None);
    song(&d, "Lamps/2.mp3", &t("Lamp again", "2", "Lamps"), None);
    // One more song does not make an album new.
    song(&d, "Fog/2.mp3", &t("Two", "2", "Fog"), None);
    looked(&l);
    until("the news", || !added(&l).is_empty());
    assert_eq!(added(&l), [[named(&l, Sort::Album, "Lamps").id.clone()]]);
    // Another name for a folder is no news.
    fs::rename(d.films().join("Lamps"), d.films().join("Lamps again")).unwrap();
    looked(&l);
    read_all(&l);
    assert_eq!(added(&l).len(), 1);
}
