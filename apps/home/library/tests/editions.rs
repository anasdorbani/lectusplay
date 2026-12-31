//! One film in several files, and what lies beside it.

mod home;
use home::*;
use lectusplay_library::convert::Range;

/// A library whose files have in them what their names say in brackets: "[in fr de]", "[hdr]", "[high 2160]".
fn begun_with(d: &Dir, kind: FolderKind) -> Lib {
    let read = |p: &Path| {
        let name = p.to_string_lossy().into_owned();
        let of = |w: &str| name.split(['[', ']']).find_map(|x| x.strip_prefix(w)).map(String::from);
        let mut i = inside(p)?;
        if let Some(h) = of("high ").and_then(|h| h.parse().ok()) {
            (i.streams[0].wide, i.streams[0].high) = (h * 16 / 9, h);
        }
        if of("hdr").is_some() {
            i.streams[0].range = Range::Hdr10;
        }
        i.streams.extend(of("in ").unwrap_or_default().split(' ').filter(|l| !l.is_empty()).map(|l| Stream { what: What::Audio, codec: "aac".into(), language: l.into(), ..Stream::default() }));
        Ok(i)
    };
    let told: Arc<Mutex<Vec<Event>>> = Arc::default();
    let t = told.clone();
    let probe = Probe { ready: Box::new(|| true), read: Box::new(read), still: Arc::new(|_| None) };
    let o = Open { dir: d.0.join("data/library"), films: vec![d.films()], outside: "http://127.0.0.1:9".into(), told: Box::new(move |e| t.lock().unwrap().push(e)) };
    let l = Lib { l: Library::open_with(o, probe, 0).unwrap(), told, read: Arc::default() };
    l.change_folder("films", None, None, Some(kind)).unwrap();
    l.begin();
    settled(&l);
    l
}
fn labels(i: &Item) -> Vec<String> {
    i.files.iter().map(|f| [f.edition.as_str(), f.label.as_str()].iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join(" | ")).collect()
}

#[test]
fn versions_by_what_is_in_them() {
    let d = Dir::new();
    // The names say one thing, the files another: the files are right.
    d.all(&["Lamps (2010)/Lamps (2010) - 1080p [high 2160] [hdr].mkv", "Lamps (2010)/Lamps (2010) - 2160p [high 720].mkv", "Lamps (2010)/Lamps (2010) - Director's Cut [high 1080].mkv"]);
    let l = begun_with(&d, FolderKind::Films);
    let m = named(&l, Sort::Movie, "Lamps");
    assert_eq!(l.counts().movies, 1);
    assert_eq!(labels(&m), ["4K HDR", "HD", "Director's cut | Full HD"], "the usual one that is sharpest plays first, an edition is chosen");
}

/// Two files that are the same but for their voices: that is what tells them apart.
#[test]
fn versions_by_their_language() {
    let d = Dir::new();
    d.all(&["One/Lamps (2010) [in eng].mkv", "Two/Lamps (2010) [in fre].mkv", "Tide (1950)/Tide (1950) - 720p [high 720] [in ger].mkv", "Tide (1950)/Tide (1950) - 1080p [in ger eng].mkv"]);
    let l = begun_with(&d, FolderKind::Films);
    let mut two = labels(&named(&l, Sort::Movie, "Lamps"));
    two.sort();
    assert_eq!(two, ["Full HD English", "Full HD French"]);
    // Here the picture tells them apart already.
    assert_eq!(labels(&named(&l, Sort::Movie, "Tide")), ["Full HD", "HD"]);
}

#[test]
fn extras_beside_a_film() {
    let d = Dir::new();
    d.all(&[
        "Lamps (2010)/Lamps (2010).mkv",
        "Lamps (2010)/Lamps (2010)-trailer.mp4",
        "Lamps (2010)/Trailers/Second.mp4",
        "Lamps (2010)/Behind the Scenes/On the pier.mkv",
        "Lamps (2010)/Deleted Scenes/The end.mkv",
        "Tide (1950).mkv",
        "Tide (1950)-trailer.mkv",
    ]);
    let l = begun_with(&d, FolderKind::Films);
    assert_eq!((l.counts().movies, l.counts().extras), (2, 5));
    let of = |name: &str| {
        let mut o: Vec<_> = l.shelf().within(&named(&l, Sort::Movie, name).id).map(|e| (e.extra.clone(), e.name().to_string(), e.files[0].inside.ms > 0)).collect();
        o.sort();
        o
    };
    let is = |k: &str, n: &str| (k.to_string(), n.to_string(), true);
    assert_eq!(of("Lamps"), [is("deleted", "The end"), is("making", "On the pier"), is("trailer", "Second"), is("trailer", "Trailer")]);
    assert_eq!(of("Tide"), [is("trailer", "Trailer")]);
}

#[test]
fn home_videos_stay_at_home() {
    let (d, s) = (Dir::new(), stand::stand(Box::new(|_| None)));
    d.all(&["2024/VID_20240824_1015.mp4", "2024/Metropolis (1927).mkv", "Birthday.mp4"]);
    let l = begun_as(&d, FolderKind::Home, &s.at);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!((s.len(), l.left(), l.counts().videos, l.counts().movies), (0, 0, 3, 0));
    // One that a camera named knows its day.
    assert!(l.shelf().items.iter().any(|i| i.sort == Sort::Video && i.facts.date.as_deref() == Some("2024-08-24")));
    // Changed to films it is asked about, and back again never.
    l.change_folder("films", None, None, Some(FolderKind::Films)).unwrap();
    until("the film", || l.left() == 0 && l.counts().movies > 0 && s.len() > 0);
}

/// What plays softly on the page of a title: a song beside it, or a short film in "backdrops".
#[test]
fn theme_beside_a_title() {
    let d = Dir::new();
    d.all(&["Lamps (2010)/Lamps (2010).mkv", "Lamps (2010)/theme.mp3", "Log/theme-music/one.mp3", "Log/Season 1/Log S01E01.mkv", "Tide (1950)/Tide (1950).mkv", "Tide (1950)/backdrops/sea.mp4"]);
    let l = begun_with(&d, FolderKind::Mixed);
    let of = |sort, name: &str| l.shelf().within(&named(&l, sort, name).id).filter(|e| e.extra == "theme").map(|e| e.files[0].way.clone()).collect::<Vec<_>>();
    assert_eq!(of(Sort::Movie, "Lamps"), ["Lamps (2010)/theme.mp3"]);
    assert_eq!(of(Sort::Show, "Log"), ["Log/theme-music/one.mp3"]);
    assert_eq!(of(Sort::Movie, "Tide"), ["Tide (1950)/backdrops/sea.mp4"]);
}

#[test]
fn theme_and_a_short_film_before() {
    let d = Dir::new();
    d.all(&["Lamps (2010)/Lamps (2010).mkv", "Lamps (2010)/theme.mp3", "Log/theme.mp3", "Log/Season 1/Log S01E01.mkv"]);
    let shorts = d.0.join("shorts");
    fs::create_dir_all(&shorts).unwrap();
    for n in ["One.mp4", "Two.mp4", "broken.mp4"] {
        fs::write(shorts.join(n), n).unwrap();
    }
    let l = begun_with(&d, FolderKind::Mixed);
    let film = named(&l, Sort::Movie, "Lamps").id.clone();
    let episode = l.shelf().items.iter().find(|i| i.sort == Sort::Episode).unwrap().id.clone();
    // Both are off until somebody wants them.
    let before = |id: &str| l.before(id, |_| true).map(|i| i.name().to_string());
    assert!(l.themes(&film).is_empty() && before(&film).is_none());
    l.set_settings(serde_json::json!({"themes": true})).unwrap();
    let song = |id: &str| l.themes(id).iter().map(|e| e.files[0].way.clone()).collect::<Vec<_>>();
    assert_eq!((song(&film), song(&episode), song("nothing")), (vec!["Lamps (2010)/theme.mp3".to_string()], vec!["Log/theme.mp3".to_string()], vec![]));

    assert!(l.set_settings(serde_json::json!({"before": "nothing"})).is_err());
    let f = l.add_folder("Shorts", &shorts.to_string_lossy(), FolderKind::Home).unwrap();
    l.set_settings(serde_json::json!({"before": f.id})).unwrap();
    until("the shorts", || l.counts().videos == 3);
    settled(&l);
    let mut had = std::collections::BTreeSet::new();
    for _ in 0..60 {
        had.insert(before(&film).unwrap());
    }
    assert_eq!(had.into_iter().collect::<Vec<_>>(), ["One", "Two"], "each of them sometimes, and never one that cannot be read");
    assert_eq!((before(&episode), before(&named(&l, Sort::Video, "One").id), l.before(&film, |_| false)), (None, None, None));
    // Without the folder there is none.
    l.remove_folder(&f.id).unwrap();
    assert_eq!((l.settings().before, before(&film)), (String::new(), None));
}

#[test]
fn subtitles_somebody_brought() {
    let d = Dir::new();
    d.all(&["Lamps (2010)/Lamps (2010).mkv", "Lamps (2010)/Lamps (2010).en.srt", "Tide (1950).mkv"]);
    let l = begun_with(&d, FolderKind::Films);
    let film = |name: &str| named(&l, Sort::Movie, name);
    let of = |i: &Item| i.files[0].beside.iter().map(|b| format!("{} {} {}", b.codec, b.language, b.title)).collect::<Vec<_>>();
    let (m, srt) = (film("Lamps"), b"1\n00:00:01,000 --> 00:00:02,000\nDu brouillard.\n");
    let b = l.bring_words(&m.id, &m.files[0].id, "fre", "From a friend", srt).unwrap();
    l.bring_words(&m.id, &m.files[0].id, "fr", "From a friend", srt).unwrap();
    assert_eq!(of(&film("Lamps")), ["srt en ", "srt fr From a friend"], "the same twice is there once");
    assert_eq!(fs::read(l.words_at(&b.way).unwrap()).unwrap(), srt);
    assert_eq!(fs::read_dir(d.films().join("Lamps (2010)")).unwrap().count(), 2, "nothing is written beside the film");
    for (file, language, what) in [("", "fr", &srt[..]), ("0123", "fr", srt), (&m.files[0].id, "xx", srt), (&m.files[0].id, "fr", b"no subtitles")] {
        assert!(l.bring_words(&m.id, file, language, "", what).is_err());
    }
    for bad in ["data:../settings.json", "data:", "file:/etc/passwd", "data:0123.srt", "Lamps (2010)/Lamps (2010).en.srt"] {
        assert!(l.words_at(bad).is_none(), "{bad}");
    }
    // They stay after a new start, and when the file goes elsewhere.
    drop(l);
    fs::rename(d.films().join("Lamps (2010)/Lamps (2010).mkv"), d.films().join("Lamps (2010).mkv")).unwrap();
    let l = begun_with(&d, FolderKind::Films);
    until("the film in its new place", || l.shelf().items.iter().any(|i| i.name() == "Lamps" && i.files[0].way == "Lamps (2010).mkv"));
    let m = named(&l, Sort::Movie, "Lamps");
    assert_eq!(of(&m), ["srt fr From a friend"]);
    let file = m.files[0].id.clone();
    let at = l.words_at(&b.way).unwrap();
    l.drop_words(&m.id, &file, &b.way).unwrap();
    assert!(!at.exists() && of(&named(&l, Sort::Movie, "Lamps")).is_empty() && l.drop_words(&m.id, &file, &b.way).is_err());
}
