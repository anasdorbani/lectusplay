//! NFO files that LectusPlay writes, and episodes that are counted from the first of all.

mod home;
use home::*;
use serde_json::json;

fn read(d: &Dir, way: &str) -> String {
    fs::read_to_string(d.films().join(way)).unwrap_or_default()
}
fn is(l: &Lib, sort: Sort, start: &str) -> Arc<Item> {
    let s = l.shelf();
    let ways: Vec<_> = s.items.iter().filter(|i| i.sort == sort).collect();
    ways.iter().find(|i| i.files.iter().any(|f| f.way.starts_with(start))).unwrap_or_else(|| panic!("no {start}")).to_owned().clone()
}

#[test]
fn nfo_files() {
    let d = Dir::new();
    d.all(&["Metropolis (1927).mkv", "Nosferatu (1922)/Nosferatu (1922).mkv", "Nobody Made This (1950).mkv", "Fog Signal (1931)/Season 1/Fog Signal S01E01.mkv", "Own/Pier (1960).mkv"]);
    let theirs = "<movie><title>Nosferatu</title><plot>My own words.</plot></movie>";
    d.put("Nosferatu (1922)/movie.nfo", theirs);
    d.put("Own/Pier (1960).nfo", "these are my notes");
    let s = stand::stand(Box::new(|p| p.contains("/pictures/").then(|| (200, "", jpeg(50, 75)))));
    let l = begun(&d, &s.at);
    until("all titles", || l.shelf().items.iter().filter(|i| i.sure >= 0.75 && matches!(i.sort, Sort::Movie | Sort::Show)).count() == 3);
    until("the episode", || l.shelf().items.iter().any(|i| i.sort == Sort::Episode && i.sure > 0.0));
    std::thread::sleep(Duration::from_millis(200));
    // Not before the owner wants it.
    assert_eq!(read(&d, "Metropolis (1927).nfo"), "");
    l.set_settings(json!({"nfo": true})).unwrap();
    let ours = ["Metropolis (1927).nfo", "Fog Signal (1931)/tvshow.nfo", "Fog Signal (1931)/Season 1/season.nfo", "Fog Signal (1931)/Season 1/Fog Signal S01E01.nfo"];
    until("the files", || ours.iter().all(|w| !read(&d, w).is_empty()));
    // They are written again when more is known.
    until("the story", || read(&d, ours[0]).contains("A city has two halves") && read(&d, ours[3]).contains("<episode>1</episode>"));
    let pier = is(&l, Sort::Movie, "Own/");
    l.hand(&pier.id, json!({"about": "A pier."})).unwrap();
    let m = is(&l, Sort::Movie, "Metropolis");
    l.hand(&m.id, json!({"name": "The city", "tagline": "Up & down"})).unwrap();
    until("the change", || read(&d, ours[0]).contains("<title>The city</title>") && read(&d, ours[0]).contains("Up &amp; down"));
    // What others wrote stays, and nothing is written about what nobody knows.
    std::thread::sleep(Duration::from_millis(300));
    looked(&l);
    assert_eq!(
        (read(&d, "Nosferatu (1922)/movie.nfo").as_str(), read(&d, "Nosferatu (1922)/Nosferatu (1922).nfo").as_str(), read(&d, "Own/Pier (1960).nfo").as_str()),
        (theirs, "", "these are my notes")
    );
    assert_eq!(read(&d, "Nobody Made This (1950).nfo"), "");
    // Its own files say nothing new to it: what is taken back is gone.
    l.hand(&m.id, json!({"tagline": null})).unwrap();
    until("the old line gone", || !read(&d, ours[0]).contains("Up &amp; down"));
    looked(&l);
    let now = is(&l, Sort::Movie, "Metropolis");
    assert_eq!((now.facts.name.as_deref(), now.facts.tagline.as_deref(), now.layers.nfo.name.as_deref()), (Some("The city"), None, None));

    // Everything LectusPlay had is lost: what a person typed stands in the files, the rest is asked for again.
    drop(l);
    fs::remove_dir_all(d.0.join("data")).unwrap();
    let l = begun(&d, &s.at);
    until("the answer", || is(&l, Sort::Movie, "Metropolis").facts.about.is_some());
    let now = is(&l, Sort::Movie, "Metropolis");
    assert_eq!((now.name(), now.layers.nfo.about.as_deref()), ("The city", None));
    assert!(now.layers.outside.about.is_some());

    // Somebody changes one: from now on it is theirs.
    l.set_settings(json!({"nfo": true})).unwrap();
    let own = read(&d, ours[0]).replace("The city", "The great city");
    d.put(ours[0], &own);
    looked(&l);
    until("their name", || is(&l, Sort::Movie, "Metropolis").name() == "The great city");
    l.hand(&now.id, json!({"tagline": "x"})).unwrap();
    std::thread::sleep(Duration::from_millis(400));
    assert_eq!(read(&d, ours[0]), own);
}

#[test]
fn counted_from_the_first() {
    let d = Dir::new();
    let own = d.0.join("shows");
    for n in ["01", "02", "04", "09"] {
        let p = own.join(format!("Fog Signal (1931)/Fog Signal - {n}.mkv"));
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, n).unwrap();
    }
    let s = stand::stand(Box::new(|p| {
        let two = json!([{"id": 11, "name": "Gale", "season": 2, "number": 1, "type": "regular"}, {"id": 12, "name": "Calm", "season": 2, "number": 2, "type": "regular"}]);
        p.contains("seasons/72/").then(|| stand::ok(two).unwrap())
    }));
    let l = open(&d, &s.at);
    l.add_folder("Shows", own.to_str().unwrap(), FolderKind::Shows).unwrap();
    l.begin();
    let place = |l: &Lib, n: &str| {
        let i = is(l, Sort::Episode, &format!("Fog Signal (1931)/Fog Signal - {n}"));
        (i.facts.season, i.facts.number, i.name().to_string())
    };
    until("the show", || l.counts().episodes == 4);
    let before = is(&l, Sort::Episode, "Fog Signal (1931)/Fog Signal - 04").id.clone();
    let good = |l: &Lib| place(l, "04") == (Some(2), Some(2), "Calm".into()) && place(l, "01").2 == "First Light";
    until("the season", || good(&l));
    // Nobody knows a ninth: it stays where its name puts it.
    assert_eq!((place(&l, "02").0, place(&l, "09").0, place(&l, "09").1), (Some(1), Some(1), Some(9)));
    assert_eq!(is(&l, Sort::Episode, "Fog Signal (1931)/Fog Signal - 04").id, before);
    looked(&l);
    assert!(good(&l));
    // What is not finished goes on after the next start, and that asks something.
    until("all of it", || l.left() == 0);
    drop(l);
    let n = s.len() - s.count("/pictures/");
    let from = s.len();
    let l = begun(&d, &s.at);
    assert!(good(&l));
    std::thread::sleep(Duration::from_millis(150));
    let new: Vec<String> = s.log.lock().unwrap()[from..].iter().map(|q| q.0.clone()).filter(|q| !q.contains("/pictures/")).collect();
    assert!(new.is_empty(), "{new:#?}");
    assert_eq!((s.count("/tvmaze/seasons/72/"), s.len() - s.count("/pictures/")), (1, n));
}
