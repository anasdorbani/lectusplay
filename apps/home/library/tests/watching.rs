//! Folders that change while the library runs, and what is not looked at.

mod home;
use home::*;

fn films(l: &Lib) -> Vec<String> {
    let mut v: Vec<String> = l.shelf().items.iter().filter(|i| i.sort == Sort::Movie).map(|i| i.name().to_string()).collect();
    v.sort();
    v
}
fn how_many(l: &Lib) -> Vec<usize> {
    l.told.lock().unwrap().iter().filter_map(|e| if let Event::Added(l) = e { Some(l.len()) } else { None }).collect()
}

#[test]
fn new_files_by_themselves() {
    let d = Dir::new();
    d.all(&["Lamps (2010).mkv", "Log/Season 1/Log S01E01.mkv"]);
    let l = open_after(&d, "", 1);
    l.begin();
    settled(&l);
    std::thread::sleep(Duration::from_millis(1500));
    // A season that is copied, one file after the other, in folders that are new themselves.
    for n in 1..6 {
        d.put(&format!("New Log (2020)/Season 1/New Log S01E0{n}.mkv"), format!("{n}"));
        std::thread::sleep(Duration::from_millis(200));
    }
    until("the season", || l.counts().episodes == 6);
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(how_many(&l), [5]);
    fs::rename(d.films().join("Lamps (2010).mkv"), d.films().join("Lamps (2011).mkv")).unwrap();
    until("the new name", || named(&l, Sort::Movie, "Lamps").facts.year == Some(2011));
    fs::remove_dir_all(d.films().join("Log")).unwrap();
    until("the end of a show", || l.counts().shows == 1);
    // What is being written waits, and does not hold up the rest.
    d.put("Tide (1950).mkv", "a");
    until("the film that was written", || films(&l) == ["Lamps", "Tide"]);
    let mut f = fs::OpenOptions::new().append(true).create(true).open(d.films().join("Pier (1960).mkv")).unwrap();
    for _ in 0..12 {
        std::io::Write::write_all(&mut f, b"x").unwrap();
        std::thread::sleep(Duration::from_millis(250));
        assert_eq!(films(&l).len(), 2);
    }
    drop(f);
    until("the film when it is whole", || films(&l).len() == 3);
    assert_eq!(named(&l, Sort::Movie, "Pier").files[0].size, 12);
}

#[test]
fn what_is_left_out() {
    let d = Dir::new();
    d.all(&[
        "Lamps (2010).mkv",
        "Private/Hidden (2000).mkv",
        "Private/.nomedia",
        "Raw/One (2001).mkv",
        "Raw/Two (2002).mkv",
        "Raw/deep/Three (2003).ts",
        "All/Four (2004).mkv",
        ".trash/Five (2005).mkv",
        "@eaDir/Six (2006).mkv",
        "Lamps.part",
    ]);
    d.put("Raw/.ignore", "# not yet\nOne*\n*.ts\n");
    d.put("All/.ignore", "");
    #[cfg(unix)]
    for (to, at) in [("..", "Raw/round"), (".", "circle"), ("../nothing", "nowhere.mkv")] {
        std::os::unix::fs::symlink(to, d.films().join(at)).unwrap();
    }
    let l = begun(&d, "");
    assert_eq!(films(&l), ["Lamps", "Two"]);
    fs::remove_file(d.films().join("Private/.nomedia")).unwrap();
    fs::remove_file(d.films().join("Raw/.ignore")).unwrap();
    d.put("Lamps (2010).mkv", "other");
    looked(&l);
    assert_eq!(films(&l), ["Hidden", "Lamps", "One", "Three", "Two"]);
}

#[test]
fn folders_and_places() {
    let d = Dir::new();
    d.all(&["Lamps (2010).mkv"]);
    for (p, w) in [("more/Trips/Boat trip.mp4", "1"), ("more/Tide (1950).mkv", "2"), ("other/Pier (1960).mkv", "3")] {
        fs::create_dir_all(d.0.join(p).parent().unwrap()).unwrap();
        fs::write(d.0.join(p), w).unwrap();
    }
    let at = |n: &str| d.0.join(n).to_str().unwrap().to_string();
    let l = begun(&d, "");
    let f = l.add_folder("More", &at("more"), FolderKind::Films).unwrap();
    until("the folder", || l.counts().movies == 3);
    // Not twice, nor one in another, nor what is not there.
    for bad in ["more", "more/Trips", "films", "nothing", ""] {
        assert!(l.add_folder("x", &if bad.is_empty() { String::new() } else { at(bad) }, FolderKind::Films).is_err(), "{bad}");
    }
    let tide = named(&l, Sort::Movie, "Tide");
    l.change_folder(&f.id, Some("Ours"), None, Some(FolderKind::Home)).unwrap();
    until("videos", || l.counts().videos == 2 && l.counts().movies == 1);
    assert_eq!(named(&l, Sort::Video, "Tide (1950)").id, tide.id);
    l.change_folder(&f.id, None, Some(&at("other")), Some(FolderKind::Films)).unwrap();
    until("another place", || films(&l) == ["Lamps", "Pier"] && !l.state().on);
    assert!(l.folders().iter().any(|x| x.id == f.id && x.name == "Ours"));
    // The folder of the start is not theirs to take away.
    let fixed = l.folders().iter().find(|x| x.fixed).unwrap().id.clone();
    assert!(l.remove_folder(&fixed).is_err() && l.change_folder(&fixed, None, Some(&at("other")), None).is_err() && l.remove_folder("nothing").is_err());
    l.remove_folder(&f.id).unwrap();
    assert_eq!(films(&l), ["Lamps"]);
    assert!(d.0.join("other/Pier (1960).mkv").is_file());
    drop(l);
    let l = begun(&d, "");
    assert_eq!((films(&l), l.folders().len()), (vec!["Lamps".to_string()], 1));

    let p = l.places(&at("more")).unwrap();
    assert!(format!("{p:?}").contains("Trips") && !format!("{p:?}").contains("Tide"), "{p:?}");
    assert!(l.places("").is_ok() && l.places(&at("nothing")).is_err());
}
