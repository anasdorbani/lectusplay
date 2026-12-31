//! Whole libraries in a temporary folder, from the files to the shelf.

mod home;
use home::*;
use lectusplay_core::{Cancel, Kind, read_folder};
use lectusplay_library::know::Job;

const HOME: [&str; 16] = [
    "Metropolis (1927)/Metropolis (1927) - 2160p.mkv",
    "Metropolis (1927)/Metropolis (1927) - 1080p.mkv",
    "Metropolis (1927)/Metropolis (1927) - [Restored].mkv",
    "Metropolis (1927)/Metropolis (1927) - 1080p.en.srt",
    "Metropolis (1927)/Metropolis (1927)-trailer.mp4",
    "Nosferatu.1922.720p.mkv",
    "The Keeper's Log/Season 1/The.Keepers.Log.S01E01.Fog.Signal.mkv",
    "The Keeper's Log/Season 1/The.Keepers.Log.S01E02E03.mkv",
    "The Keeper's Log/Season 2/01 - Relief Boat.mkv",
    "The Keeper's Log/Specials/S00E01 Making of.mkv",
    "First Light (2019)/First Light S01E01.mkv",
    "First Light (1978)/Season 1/First Light S01E01.mkv",
    "First Light (1978)/Extras/The Pier.mkv",
    "Old/Detour (1945).avi",
    "Old/broken (1950).avi",
    "Old/notes.txt",
];

#[test]
fn a_home() {
    let d = Dir::new();
    d.all(&HOME);
    let l = begun(&d, "");
    let c = l.counts();
    assert_eq!((c.movies, c.shows, c.episodes, c.extras), (4, 3, 6, 2));
    let m = named(&l, Sort::Movie, "Metropolis");
    assert_eq!((m.facts.year, m.files.iter().map(|f| (f.label.as_str(), f.edition.as_str())).collect::<Vec<_>>()), (Some(1927), vec![("4K", ""), ("Full HD", ""), ("Full HD", "Restored")]));
    assert_eq!(m.files[1].beside.iter().map(|b| b.language.as_str()).collect::<Vec<_>>(), ["en"]);
    assert_eq!(m.files[0].marks.iter().map(|m| (m.what.as_str(), m.from, m.to, m.by.as_str())).collect::<Vec<_>>(), [("intro", 0, 60_000, "file"), ("credits", 500_000, 600_000, "file")]);
    let s = l.shelf();
    assert_eq!(s.within(&m.id).map(|e| (e.sort, e.extra.as_str())).collect::<Vec<_>>(), [(Sort::Extra, "trailer")]);
    let log = named(&l, Sort::Show, "The Keeper's Log");
    let seasons: Vec<_> = s.within(&log.id).collect();
    assert_eq!(seasons.iter().map(|i| i.name()).collect::<Vec<_>>(), ["Season 1", "Season 2", "Specials"]);
    let e: Vec<_> = s.within(&seasons[0].id).map(|e| (e.name(), e.facts.season, e.facts.number, e.facts.last, e.show == log.id)).collect();
    assert_eq!(e, [("Fog Signal", Some(1), Some(1), None, true), ("Episode 2", Some(1), Some(2), Some(3), true)]);
    assert_eq!(named(&l, Sort::Movie, "broken").files[0].broken, "It is cut off.");
    // Every way to call something leads to it.
    for id in [
        m.id.clone(),
        m.id[..16].into(),
        m.files[2].id.clone(),
        m.files[2].id[..16].into(),
        format!("{}-{}-{}-{}-{}", &m.id[..8], &m.id[8..12], &m.id[12..16], &m.id[16..20], &m.id[20..]).to_uppercase(),
    ] {
        assert_eq!(s.find(&id).map(|i| &i.id), Some(&m.id), "{id}");
    }
    assert_eq!(s.find(&log.old).map(|i| &i.id), Some(&log.id));
    assert_eq!(s.path(&m, &m.files[0]).unwrap(), d.films().join(HOME[0]));
    // The article does not count in the order of names.
    let names: Vec<&str> = s.items.iter().filter(|i| matches!(i.sort, Sort::Movie | Sort::Show)).map(|i| i.name()).collect();
    assert_eq!(names, ["broken", "Detour", "First Light", "First Light", "The Keeper's Log", "Metropolis", "Nosferatu"]);
}

/// What an app that was at Home with 0.3.0 has kept is found again.
#[test]
fn the_numbers_of_before() {
    let d = Dir::new();
    d.all(&HOME);
    let l = begun(&d, "");
    let s = l.shelf();
    let before = read_folder(1, &d.films(), &Cancel::new(), &|_| ()).unwrap();
    let (mut films, mut episodes) = (0, 0);
    let c = lectusplay_core::Catalog::new(vec![Arc::new(before)], &Default::default());
    let before = read_folder(1, &d.films(), &Cancel::new(), &|_| ()).unwrap();
    for t in (0..100).filter_map(|i| c.get(i)) {
        let i = s.find(&t.id).unwrap_or_else(|| panic!("{} {}", t.name, t.id));
        if t.kind == Kind::Movie {
            films += 1;
            assert_eq!(i.sort, Sort::Movie);
            assert!(i.files.iter().any(|f| f.id.starts_with(&t.id)), "{}", t.name);
        } else {
            // The name may be better now, "The Keeper's Log" for "The Keepers Log".
            assert_eq!((i.sort, i.old.as_str(), i.facts.year.unwrap_or(0)), (Sort::Show, t.id.as_str(), t.year));
            for e in before.episodes(&t.id) {
                episodes += 1;
                let i = s.find(&e.id).unwrap();
                assert!(i.id.starts_with(&e.id));
                assert_eq!((i.facts.season, i.facts.number), (Some(e.season), Some(e.number)));
                assert_eq!(s.find(&i.show).unwrap().old, t.id);
            }
        }
    }
    assert_eq!((films, episodes), (6, 6));
    let mut old: Vec<&str> = s.items.iter().filter(|i| i.sort == Sort::Show).map(|i| i.old.as_str()).collect();
    old.sort();
    assert_eq!(old, ["firstlight", "firstlight-2019", "thekeeperslog"]);
}

#[test]
fn nfo_and_pictures_beside() {
    let d = Dir::new();
    d.all(&["Lamps (2010)/Lamps (2010).mkv", "Log/Season 1/Log S01E01.mkv", "Log/Season 1/Log S01E07.mkv"]);
    d.put("Lamps (2010)/movie.nfo", "<movie><title>The Lamps</title><plot>Of lamps.</plot><set><name>Light</name></set></movie>");
    d.put("Lamps (2010)/poster.jpg", jpeg(600, 900));
    d.put("Lamps (2010)/fanart.jpg", b"no picture at all");
    d.put("Log/tvshow.nfo", "<tvshow><title>The Log</title><mpaa>TV-PG</mpaa>");
    d.put("Log/season01-poster.jpg", jpeg(100, 150));
    d.put("Log/Season 1/Log S01E01.nfo", "<episodedetails><title>Fog</title><plot>It is foggy.</plot></episodedetails>");
    // This one is really the third.
    d.put("Log/Season 1/Log S01E07.nfo", "<episodedetails><title>Storm</title><season>1</season><episode>3</episode></episodedetails>");
    d.put("Log/Season 1/Log S01E01-thumb.jpg", jpeg(320, 180));
    let l = begun(&d, "");
    until("the NFO files", || l.shelf().items.iter().any(|i| i.name() == "The Log") && l.shelf().items.iter().any(|i| i.facts.number == Some(3)));
    let m = named(&l, Sort::Movie, "The Lamps");
    assert_eq!((m.facts.about.as_deref(), m.facts.year, m.facts.collection.as_ref().map(|c| c.0.as_str())), (Some("Of lamps."), Some(2010), Some("Light")));
    let p = l.picture(&m.id, Look::Poster, 0, 300, 0).unwrap();
    assert_eq!((size(&p), p.kind), ((300, 450), "image/jpeg"));
    assert_eq!(l.picture(&m.id, Look::Poster, 0, 300, 0).unwrap(), p);
    // Never larger than it is, and the file itself when it fits.
    assert_eq!(size(&l.picture(&m.id, Look::Poster, 0, 5000, 5000).unwrap()), (600, 900));
    assert_eq!(l.picture(&m.id, Look::Poster, 0, 0, 0).unwrap().path, d.films().join("Lamps (2010)/poster.jpg"));
    assert!(l.picture(&m.id, Look::Backdrop, 0, 300, 0).is_none() && l.picture(&m.id, Look::Logo, 0, 0, 0).is_none() && l.picture(&m.id, Look::Poster, 1, 0, 0).is_none());
    assert_eq!(named(&l, Sort::Show, "The Log").facts.age.as_deref(), Some("TV-PG"));
    let s = l.shelf();
    let season = s.items.iter().find(|i| i.sort == Sort::Season).unwrap();
    assert_eq!(size(&l.picture(&season.id, Look::Poster, 0, 0, 0).unwrap()), (100, 150));
    assert_eq!(s.within(&season.id).map(|e| (e.name(), e.facts.number)).collect::<Vec<_>>(), [("Fog", Some(1)), ("Storm", Some(3))]);
    assert_eq!(size(&l.picture(&named(&l, Sort::Episode, "Fog").id, Look::Poster, 0, 160, 0).unwrap()), (160, 90));
    // Another text, another picture.
    std::thread::sleep(Duration::from_millis(1100));
    d.put("Lamps (2010)/movie.nfo", "<movie><title>New Lamps</title></movie>");
    d.put("Lamps (2010)/poster.jpg", jpeg(400, 600));
    looked(&l);
    until("the new NFO", || l.shelf().items.iter().any(|i| i.name() == "New Lamps"));
    let q = l.picture(&m.id, Look::Poster, 0, 300, 0).unwrap();
    assert!(q.tag != p.tag && named(&l, Sort::Movie, "New Lamps").facts.about.is_none());
    fs::remove_file(d.films().join("Lamps (2010)/movie.nfo")).unwrap();
    looked(&l);
    assert_eq!(named(&l, Sort::Movie, "Lamps").id, m.id);
}

#[test]
fn from_outside_without_a_key() {
    let d = Dir::new();
    d.all(&["Metropolis (1927).mkv", "Nosferatu (1922).mkv", "Nobody Made This (1950).mkv", "Night Harbour (1955).mkv", "Fog Signal (1931)/Season 1/Fog Signal S01E01.mkv"]);
    let s = stand::stand(Box::new(|p| p.contains("/pictures/").then(|| (200, "", jpeg(500, 750)))));
    let l = begun(&d, &s.at);
    until("all titles", || l.shelf().items.iter().filter(|i| matches!(i.sort, Sort::Movie | Sort::Show)).filter(|i| i.sure >= 0.75).count() == 3 && l.counts().unsure == 2);
    until("the episodes", || l.shelf().items.iter().any(|i| i.sort == Sort::Episode && i.sure > 0.0));
    // First what is known at once, and then the rest.
    until("the whole story and the faces", || {
        let m = named(&l, Sort::Movie, "Metropolis");
        m.facts.about.as_deref().is_some_and(|a| a.contains("A city has two halves")) && m.facts.people.iter().any(|p| p.name == "Brigitte Helm" && !p.picture.is_empty())
    });
    let m = named(&l, Sort::Movie, "Metropolis");
    assert!(!m.facts.marks.is_empty() || !m.facts.awards.is_empty(), "both stay in the library");
    assert!(m.facts.about.as_deref().unwrap().contains("A city has two halves"), "{:?}", m.facts.about);
    assert!(m.facts.genres.iter().any(|g| g.to_lowercase().contains("drama")) && m.facts.people.iter().any(|p| p.name == "Fritz Lang" && p.job == Job::Director));
    // Whom to thank comes with it, for the apps to show.
    assert!(m.facts.from.iter().any(|f| f.contains("Wikipedia")), "{:?}", m.facts.from);
    let poster = m.facts.pictures.iter().find(|p| p.look == Look::Poster).unwrap();
    assert!(!poster.credit.is_empty(), "{poster:?}");
    let face = m.facts.people.iter().find(|p| p.name == "Brigitte Helm").unwrap();
    assert!(!face.picture.is_empty() && !face.credit.is_empty(), "{face:?}");
    // The picture is fetched once and then a file.
    let p = l.picture(&m.id, Look::Poster, 0, 200, 0).unwrap();
    assert_eq!(size(&p), (200, 300));
    l.picture(&m.id, Look::Poster, 0, 100, 0).unwrap();
    assert_eq!(s.count(poster.at.strip_prefix(&s.at).unwrap()), 1);
    assert_eq!(size(&l.person_picture("Brigitte Helm", 100).unwrap()), (100, 150));
    assert!(l.person_picture("Nobody", 100).is_none());

    let e = l.shelf().items.iter().find(|i| i.sort == Sort::Episode).unwrap().clone();
    assert!(e.name() != "Episode 1" && (e.facts.season, e.facts.number) == (Some(1), Some(1)), "{:?}", e.facts);
    let unsure: Vec<String> = l.unsure().iter().map(|i| i.name().to_string()).collect();
    assert_eq!(unsure, ["Night Harbour", "Nobody Made This"]);
    assert!(named(&l, Sort::Movie, "Night Harbour").facts.about.is_none());
    // Never a file name.
    assert!(s.log.lock().unwrap().iter().all(|q| !q.0.contains(".mkv") && !q.0.contains("S01E01")));

    // The next start knows it all, and asks nobody.
    let first = |l: &Lib| -> Vec<String> {
        l.shelf()
            .items
            .iter()
            .filter(|i| i.sort != Sort::Episode)
            .flat_map(|i| [Look::Poster, Look::Backdrop].map(|k| i.facts.pictures.iter().find(|p| p.look == k).map(|p| p.at.clone())))
            .flatten()
            .collect()
    };
    until("all of it", || !l.state().on && l.shelf().items.iter().all(|i| i.name() != "Nosferatu" || i.facts.about.as_deref().is_some_and(|a| a.contains("count"))));
    until("all pictures ahead", || first(&l).iter().all(|at| s.count(at.strip_prefix(&s.at).unwrap()) > 0));
    std::thread::sleep(Duration::from_millis(100));
    drop(l);
    let n = s.len();
    let l = open(&d, &s.at);
    let again = l.shelf().find(&m.id).unwrap().clone();
    assert_eq!(again, m);
    l.begin();
    looked(&l);
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!((s.len(), l.read.load(SeqCst)), (n, 0));
}

#[test]
fn nobody_answers_and_home_videos() {
    let d = Dir::new();
    d.all(&["Metropolis (1927).mkv"]);
    let s = stand::stand(Box::new(|_| Some((503, "", vec![]))));
    let l = begun(&d, &s.at);
    until("a question", || s.len() > 0);
    // It is a fault of the line: the film is not one that nobody knows.
    assert_eq!((named(&l, Sort::Movie, "Metropolis").sure, l.counts().unsure), (0.0, 0));
    drop(l);
    let own = d.0.join("own");
    fs::create_dir_all(&own).unwrap();
    fs::write(own.join("Metropolis (1927).mp4"), "x").unwrap();
    let d2 = Dir::new();
    let s = stand::stand(Box::new(|_| None));
    let l = begun(&d2, &s.at);
    let f = l.add_folder("Our films", own.to_str().unwrap(), FolderKind::Home).unwrap();
    until("the video", || l.counts().videos == 1);
    std::thread::sleep(Duration::from_millis(150));
    assert_eq!((s.len(), named(&l, Sort::Video, "Metropolis (1927)").folder.as_str()), (0, f.id.as_str()));
}

#[test]
fn files_that_moved() {
    let d = Dir::new();
    d.all(&["Lamps (2010).mkv", "Tide (1950)/Tide (1950) 720p.mkv", "Log/Season 1/Log S01E01.mkv", "Pier (1960).mkv"]);
    let own = d.0.join("more");
    fs::create_dir_all(&own).unwrap();
    let l = begun(&d, "");
    let other = l.add_folder("", own.to_str().unwrap(), FolderKind::Films).unwrap();
    until("the other folder", || !l.state().on);
    let ids = |l: &Lib| ["Lamps", "Tide", "Fog", "Pier"].map(|n| l.shelf().items.iter().find(|i| i.name() == n || n == "Fog" && i.sort == Sort::Episode).map(|i| i.id.clone()));
    let before = ids(&l);
    let read = l.read.load(SeqCst);
    let f = d.films();
    // Another name in another folder, a better copy in its place, a folder with another name, another folder of the library.
    fs::create_dir_all(f.join("Old films")).unwrap();
    fs::rename(f.join("Lamps (2010).mkv"), f.join("Old films/Lamps.2010.1080p.mkv")).unwrap();
    fs::remove_file(f.join("Tide (1950)/Tide (1950) 720p.mkv")).unwrap();
    d.put("Tide (1950)/Tide (1950) 2160p.mkv", "a better one");
    fs::rename(f.join("Log"), f.join("The Log (2001)")).unwrap();
    fs::rename(f.join("Pier (1960).mkv"), own.join("Pier (1960).mkv")).unwrap();
    looked(&l);
    until("all looks", || !l.state().on && ids(&l).iter().all(Option::is_some));
    assert_eq!(ids(&l), before);
    assert_eq!(named(&l, Sort::Movie, "Pier").folder, other.id);
    assert_eq!(named(&l, Sort::Movie, "Tide").files.len(), 1);
    // Only the better copy is another file.
    until("the better copy", || l.read.load(SeqCst) > read);
    settled(&l);
    assert_eq!(l.read.load(SeqCst), read + 1);
    // Nothing of that is new to anybody.
    assert!(!l.told.lock().unwrap().iter().any(|e| matches!(e, Event::Added(_))));
    d.put("New (2020).mkv", "n");
    looked(&l);
    until("the news", || l.told.lock().unwrap().iter().any(|e| matches!(e, Event::Added(l) if l.len() == 1)));
    drop(l);
    // Even when the index has to be made again.
    fs::remove_file(d.0.join("data/library/index")).unwrap();
    let l = begun(&d, "");
    until("the other folder", || ids(&l).iter().all(Option::is_some) && !l.state().on);
    assert_eq!(ids(&l)[0], before[0]);
    assert_eq!(ids(&l)[3], before[3]);
}

/// A number is all an app keeps of a film: another film must never get it.
#[test]
fn two_films_never_have_one_number() {
    let d = Dir::new();
    // What goes, what comes in its place, and whether it is the same film.
    let l = [
        ("Old/Tide (1950).avi", "Old/Tide (1950) 1080p.mkv", true),
        ("Old/Pier (1960).avi", "Old/Pier (1980).mkv", false),
        ("Old/Lamps (2010).avi", "Old/More Lamps (2010).mkv", false),
        ("Old/Fog (1970) [tmdbid-1].avi", "Old/Fog (1970) [tmdbid-2].mkv", false),
        ("Box/title 1.mkv", "Box/title 2.mkv", false),
        ("One (2001)/movie.avi", "Two (2002)/movie.mkv", false),
        ("Three (2003)/movie.avi", "Three (2003)/movie.mkv", true),
        ("Harbour.avi", "Harbour.mkv", false),
        ("Log/Season 1/Log S01E01.avi", "Log/Season 1/Log S01E01.mkv", true),
        ("Log/Season 1/Log S01E03.avi", "Log/Season 1/Log S01E04.mkv", false),
        ("Log/Season 1/Log S02E05.avi", "Log/Season 1/Log S03E05.mkv", false),
    ];
    d.all(&l.map(|x| x.0));
    let lib = begun(&d, "");
    let file = |way: &str| lib.shelf().items.iter().flat_map(|i| &i.files).find(|f| f.way == way).map(|f| f.id.clone()).unwrap_or_else(|| panic!("{way}"));
    let before = l.map(|x| file(x.0));
    for x in l {
        fs::remove_file(d.films().join(x.0)).unwrap();
        d.put(x.1, format!("other {}", x.1));
    }
    looked(&lib);
    for (x, id) in l.iter().zip(before) {
        assert_eq!(file(x.1) == id, x.2, "{} and {}", x.0, x.1);
    }
    // Not even one of the same size and time, when the name is one that many have.
    d.put("Four (2004)/movie.mkv", "same");
    looked(&lib);
    let (four, time) = (file("Four (2004)/movie.mkv"), fs::metadata(d.films().join("Four (2004)/movie.mkv")).unwrap().modified().unwrap());
    // Kept somewhere else, so that the new one cannot get its place on the disk.
    fs::rename(d.films().join("Four (2004)/movie.mkv"), d.0.join("away")).unwrap();
    d.put("Five (2005)/movie.mkv", "same");
    fs::File::options().write(true).open(d.films().join("Five (2005)/movie.mkv")).unwrap().set_modified(time).unwrap();
    looked(&lib);
    assert_ne!(file("Five (2005)/movie.mkv"), four);
}

#[test]
fn a_disk_that_is_off() {
    let d = Dir::new();
    d.all(&["Lamps (2010).mkv", "Tide (1950).mkv"]);
    let l = begun(&d, "");
    let (here, away) = (d.films(), d.0.join("away"));
    fs::rename(&here, &away).unwrap();
    looked(&l);
    assert!(l.counts().movies == 2 && !l.folder_states()[0].there);
    // An empty place where the disk was.
    fs::create_dir_all(&here).unwrap();
    looked(&l);
    assert_eq!(l.counts().movies, 2);
    fs::remove_dir(&here).unwrap();
    fs::rename(&away, &here).unwrap();
    looked(&l);
    assert!(l.counts().movies == 2 && l.folder_states()[0].there);
    // It is there and one film is not: that one is gone.
    fs::remove_file(here.join("Tide (1950).mkv")).unwrap();
    looked(&l);
    assert_eq!(l.counts().movies, 1);
}

#[test]
fn killed_while_it_wrote() {
    let d = Dir::new();
    d.all(&["Lamps (2010).mkv", "Tide (1950).mkv"]);
    let l = begun(&d, "");
    let rev = l.shelf().rev;
    d.all(&["Pier (1960).mkv"]);
    looked(&l);
    drop(l);
    let index = d.0.join("data/library/index");
    let whole = fs::read(&index).unwrap();
    for cut in (0..whole.len()).step_by(97).chain([whole.len() - 1, whole.len()]) {
        fs::write(&index, &whole[..cut]).unwrap();
        let l = open(&d, "");
        let c = l.counts();
        assert!(c.movies == 0 || c.movies >= 2, "{cut}: {c:?}");
        if cut == whole.len() {
            assert!(c.movies == 3 && l.shelf().rev > rev);
        }
    }
    for bad in ["", "{", "{\"version\":99}\n", "\u{0}\u{0}\u{0}"] {
        fs::write(&index, bad).unwrap();
        let l = begun(&d, "");
        assert_eq!(l.counts().movies, 3, "{bad:?}");
    }
}

/// A page never waits long for a picture, and what somebody waits for comes before all others.
#[test]
fn slow_pictures() {
    let d = Dir::new();
    d.all(&["Metropolis (1927).mkv", "Nosferatu (1922).mkv"]);
    let slow = Arc::new(AtomicUsize::new(1));
    let on = slow.clone();
    let s = stand::stand(Box::new(move |p| {
        p.contains("/pictures/").then(|| {
            if on.load(SeqCst) == 1 {
                std::thread::sleep(Duration::from_millis(1500));
            }
            (200, "", jpeg(500, 750))
        })
    }));
    let l = begun(&d, &s.at);
    until("the titles", || l.shelf().items.iter().filter(|i| i.sure >= 0.75).count() == 2);
    let m = named(&l, Sort::Movie, "Metropolis");
    let at = m.facts.pictures.iter().find(|p| p.look == Look::Poster).unwrap().at.strip_prefix(&s.at).unwrap().to_string();
    // With tests one second is the longest.
    let t = Instant::now();
    let none = l.picture(&m.id, Look::Poster, 0, 200, 0);
    assert!(none.is_none() && t.elapsed() < Duration::from_millis(1400), "{none:?} {:?}", t.elapsed());
    // It went on, and is fetched only once.
    until("the picture", || l.picture(&m.id, Look::Poster, 0, 200, 0).is_some());
    slow.store(0, SeqCst);
    assert_eq!(s.count(&at), 1);
    // Nobody asked for this one.
    let n = named(&l, Sort::Movie, "Nosferatu");
    let ahead: Vec<_> = [Look::Poster, Look::Backdrop].iter().filter_map(|k| n.facts.pictures.iter().find(|p| p.look == *k)).map(|p| p.at.strip_prefix(&s.at).unwrap().to_string()).collect();
    assert!(!ahead.is_empty());
    until("those ahead", || ahead.iter().all(|at| s.count(at) == 1));
}
