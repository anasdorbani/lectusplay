//! What people say stays, whatever happens to the rest.

mod home;
use home::*;
use serde_json::json;

fn kept(l: &Lib, sort: Sort) -> Vec<String> {
    let mut v: Vec<String> = l.shelf().items.iter().filter(|i| i.sort == sort).map(|i| i.name().to_string()).collect();
    v.sort();
    v
}

#[test]
fn by_hand() {
    let d = Dir::new();
    d.all(&["Lamps (2010)/Lamps (2010) - 1080p.mkv", "Lamps (2010)/Lamps (2010) - 2160p.mkv", "Log/Season 1/Log S01E01.mkv", "Log/Season 1/Log S01E02.mkv"]);
    d.put("Lamps (2010)/movie.nfo", "<movie><title>The Lamps</title><plot>Of lamps.</plot></movie>");
    d.put("Lamps (2010)/poster.jpg", jpeg(60, 90));
    let l = begun(&d, "");
    until("the NFO", || l.shelf().items.iter().any(|i| i.name() == "The Lamps"));
    let m = named(&l, Sort::Movie, "The Lamps");
    let second = l.shelf().items.iter().find(|i| i.facts.number == Some(2)).unwrap().clone();
    l.hand(&m.id, json!({"name": "My lamps", "genres": ["Light"], "rating": 7.5, "edition": {m.files[1].id.as_str(): "Long"}})).unwrap();
    l.hand(&second.id, json!({"season": 2, "number": 5})).unwrap();
    l.set_marks(&m.files[0].id, vec![Mark { what: "intro".into(), from: 5000, to: 9000, by: String::new() }]).unwrap();
    // Found by the program: it does not change what a person or the file said.
    l.set_marks(&m.files[0].id, ["intro", "recap"].map(|w| Mark { what: w.into(), from: 1000, to: 2000, by: "found".into() }).to_vec()).unwrap();
    l.bring_picture(&m.id, Look::Poster, &jpeg(300, 300)).unwrap();
    assert!(l.bring_picture(&m.id, Look::Poster, b"no picture").is_err());
    let check = |l: &Lib, when: &str| {
        let s = l.shelf();
        let i = s.find(&m.id).unwrap();
        assert_eq!((i.name(), i.facts.about.as_deref(), i.facts.rating, i.facts.genres.as_slice()), ("My lamps", Some("Of lamps."), Some(7.5), &["Light".to_string()][..]), "{when}");
        assert_eq!(i.files.iter().find(|f| f.id == m.files[1].id).unwrap().edition, "Long", "{when}");
        let f = i.files.iter().find(|f| f.id == m.files[0].id).unwrap();
        let intro: Vec<_> = f.marks.iter().filter(|m| m.what == "intro").map(|m| (m.from, m.by.as_str())).collect();
        assert_eq!(intro, [(5000, "hand")], "{when}");
        assert_eq!(size(&l.picture(&m.id, Look::Poster, 0, 0, 0).unwrap()), (300, 300), "{when}");
        let e = s.find(&second.id).unwrap();
        assert_eq!((e.facts.season, e.facts.number, s.find(&e.parent).unwrap().name()), (Some(2), Some(5), "Season 2"), "{when}");
    };
    check(&l, "at once");
    assert!(l.shelf().find(&m.id).unwrap().files.iter().any(|f| f.marks.iter().any(|m| m.what == "recap")));
    l.scan(None, true);
    looked(&l);
    until("the NFO", || l.shelf().find(&m.id).unwrap().facts.about.is_some());
    check(&l, "everything read again");
    drop(l);
    let l = begun(&d, "");
    check(&l, "another start");
    drop(l);
    fs::remove_file(d.0.join("data/library/index")).unwrap();
    let l = begun(&d, "");
    until("the NFO", || l.shelf().find(&m.id).is_some_and(|i| i.facts.about.is_some()));
    check(&l, "without the index");

    // Not everything can be said.
    for bad in [json!({"pictures": []}), json!({"year": "soon"}), json!({"date": "yesterday"}), json!([]), json!({"season": 1}), json!({"edition": {"abc": "x"}}), json!({"rating": 90})] {
        assert!(l.hand(&m.id, bad.clone()).is_err(), "{bad}");
    }
    assert!(l.hand("0000000000000000", json!({})).is_err());
    // A person's picture is never a file of this computer.
    l.hand(&m.id, json!({"people": [{"name": "A", "job": "actor", "picture": "file:/etc/passwd"}]})).unwrap();
    assert_eq!(l.shelf().find(&m.id).unwrap().facts.people[0].picture, "");
    assert!(l.choose_picture(&m.id, Look::Poster, "file:/etc/passwd").is_err());
    let beside = l.pictures(&m.id, Look::Poster).unwrap();
    assert!(beside.len() >= 2 && beside[0].at.starts_with("data:") && beside[1].at.starts_with("file:"), "{beside:?}");
    l.choose_picture(&m.id, Look::Poster, &beside[1].at).unwrap();
    assert_eq!(size(&l.picture(&m.id, Look::Poster, 0, 0, 0).unwrap()), (60, 90));
    // Null takes it back.
    l.hand(&m.id, json!({"name": null, "genres": null, "edition": {m.files[1].id.as_str(): null}})).unwrap();
    l.set_marks(&m.files[0].id, vec![]).unwrap();
    let i = l.shelf().find(&m.id).unwrap().clone();
    assert_eq!((i.name(), i.facts.genres.len(), i.facts.rating), ("The Lamps", 0, Some(7.5)));
    assert!(i.files.iter().all(|f| f.edition.is_empty() && f.marks.iter().all(|m| m.by != "hand")));
}

/// The file an item was named after is gone, and the index too: what was said is found by the other file.
#[test]
fn another_number() {
    let d = Dir::new();
    d.all(&["Lamps (2010)/Lamps (2010) - 1080p.mkv", "Lamps (2010)/Lamps (2010) - 2160p.mkv"]);
    let l = begun(&d, "");
    let m = named(&l, Sort::Movie, "Lamps");
    l.hand(&m.id, json!({"tagline": "Bright"})).unwrap();
    drop(l);
    let after = m.files.iter().find(|f| f.id == m.id).unwrap();
    fs::remove_file(d.films().join(&after.way)).unwrap();
    fs::remove_file(d.0.join("data/library/index")).unwrap();
    for _ in 0..2 {
        let l = begun(&d, "");
        let n = named(&l, Sort::Movie, "Lamps");
        assert!(n.id != m.id);
        assert_eq!(n.facts.tagline.as_deref(), Some("Bright"));
    }
}

#[test]
fn joined_and_parted() {
    let d = Dir::new();
    d.all(&["Lamps (2010).mkv", "Lampen (2010).mkv", "Tide (1950) 1080p.mkv", "Tide (1950) 720p.mkv", "Log/Season 1/Log S01E01.mkv", "Logbook/Season 1/Logbook S01E02.mkv"]);
    let l = begun(&d, "");
    let (a, b, t) = (named(&l, Sort::Movie, "Lamps"), named(&l, Sort::Movie, "Lampen"), named(&l, Sort::Movie, "Tide"));
    let (x, y) = (named(&l, Sort::Show, "Log"), named(&l, Sort::Show, "Logbook"));
    assert_eq!(t.files.len(), 2);
    assert!(!l.is_joined(&x));
    assert!(l.join(std::slice::from_ref(&a.id)).is_err() && l.join(&[a.id.clone(), x.id.clone()]).is_err() && l.join(&[a.id.clone(), a.id.clone()]).is_err());
    l.join(&[a.id.clone(), b.id.clone()]).unwrap();
    l.join(&[y.id.clone(), x.id.clone()]).unwrap();
    l.part(&t.id, &[]).unwrap();
    let check = |l: &Lib, when: &str| {
        let s = l.shelf();
        assert_eq!(kept(l, Sort::Movie), ["Lamps", "Tide", "Tide"], "{when}");
        assert_eq!((s.find(&b.id).unwrap().id.as_str(), s.find(&a.id).unwrap().files.len()), (a.id.as_str(), 2), "{when}");
        assert_eq!(kept(l, Sort::Show), ["Logbook"], "{when}");
        assert!(l.is_joined(&named(l, Sort::Show, "Logbook")), "{when}");
        let e: Vec<_> = s.items.iter().filter(|i| i.sort == Sort::Episode).map(|e| e.show.as_str()).collect();
        assert_eq!(e, [y.id.as_str(); 2], "{when}");
    };
    check(&l, "at once");
    looked(&l);
    check(&l, "after a look");
    drop(l);
    fs::remove_file(d.0.join("data/library/index")).unwrap();
    let l = begun(&d, "");
    check(&l, "without the index");
    // And the other way round.
    l.part(&a.id, &[]).unwrap();
    l.part(&y.id, &[]).unwrap();
    let two: Vec<String> = l.shelf().items.iter().filter(|i| i.name() == "Tide").map(|i| i.id.clone()).collect();
    l.join(&two).unwrap();
    assert_eq!((kept(&l, Sort::Movie), kept(&l, Sort::Show)), (vec!["Lampen".into(), "Lamps".into(), "Tide".into()], vec!["Log".into(), "Logbook".into()]));
    assert!(l.part(&a.id, &[]).is_err() && l.part(&y.id, &[]).is_err());
}

#[test]
fn one_file_leaves() {
    let d = Dir::new();
    d.all(&["Tide (1950) 1080p.mkv", "Tide (1950) 720p.mkv", "Tide (1950) 480p.mkv"]);
    let l = begun(&d, "");
    let t = named(&l, Sort::Movie, "Tide");
    let small = t.files.iter().find(|f| f.way.contains("480p")).unwrap().id.clone();
    assert!(l.part(&t.id, &["no such file".into()]).is_err());
    l.part(&t.id, std::slice::from_ref(&small)).unwrap();
    let mut n: Vec<usize> = l.shelf().items.iter().filter(|i| i.name() == "Tide").map(|i| i.files.len()).collect();
    n.sort();
    assert_eq!(n, [1, 2]);
    assert!(l.shelf().items.iter().any(|i| i.files.len() == 1 && i.files[0].id == small));
}

#[test]
fn collections() {
    let d = Dir::new();
    let nfo = |n: &str, set: &str| format!("<movie><title>{n}</title><set><name>{set}</name></set></movie>");
    for (n, y, set) in [("Lamps", 2010, "Light"), ("More Lamps", 2012, "Light"), ("Tide", 1950, "Water"), ("Pier", 1960, "")] {
        d.put(&format!("{n} ({y})/{n} ({y}).mkv"), n);
        d.put(&format!("{n} ({y})/movie.nfo"), nfo(n, set));
    }
    d.put("More Lamps (2012)/poster.jpg", jpeg(100, 150));
    let l = begun(&d, "");
    until("the collection", || l.counts().collections == 1);
    let id = |n: &str| named(&l, Sort::Movie, n).id.clone();
    let c = named(&l, Sort::Collection, "Light");
    assert_eq!(c.members, [id("Lamps"), id("More Lamps")]);
    // It looks like one of its films as long as it has no picture of its own.
    assert_eq!(size(&l.picture(&c.id, Look::Poster, 0, 0, 0).unwrap()), (100, 150));
    let own = l.set_collection(None, Some("Rainy days"), Some(vec![id("Pier"), id("Tide"), id("Pier")]), Some("For rain.")).unwrap();
    assert!(
        l.set_collection(None, Some(" "), None, None).is_err()
            && l.set_collection(Some(&c.members[0]), Some("x"), None, None).is_err()
            && l.set_collection(None, Some("x"), Some(vec!["nothing".into()]), None).is_err()
    );
    l.set_collection(Some(&own), Some("Rain"), None, None).unwrap();
    l.hand(&c.id, json!({"about": "Of light."})).unwrap();
    let members = [id("Pier"), id("Tide")];
    let check = |l: &Lib, when: &str| {
        let s = l.shelf();
        let r = s.find(&own).unwrap_or_else(|| panic!("{when}"));
        assert_eq!((r.name(), r.facts.about.as_deref(), r.members.as_slice()), ("Rain", Some("For rain."), &members[..]), "{when}");
        assert_eq!(s.find(&c.id).unwrap().facts.about.as_deref(), Some("Of light."), "{when}");
    };
    check(&l, "at once");
    looked(&l);
    check(&l, "after a look");
    l.set_settings(json!({"sets": false})).unwrap();
    assert_eq!(kept(&l, Sort::Collection), ["Rain"]);
    l.set_settings(json!({"sets": true})).unwrap();
    check(&l, "switched off and on");
    drop(l);
    fs::remove_file(d.0.join("data/library/index")).unwrap();
    let l = begun(&d, "");
    until("both", || l.counts().collections == 2);
    check(&l, "without the index");
    l.remove_collection(&c.id).unwrap();
    looked(&l);
    assert_eq!(kept(&l, Sort::Collection), ["Rain"]);
    drop(l);
    let l = begun(&d, "");
    assert_eq!(kept(&l, Sort::Collection), ["Rain"]);
}

#[test]
fn which_one_it_is() {
    let d = Dir::new();
    d.all(&["Metropolis (1927).mkv", "Nobody Made This (1950).mkv", "Fog Signal (1931)/Season 1/Fog Signal S01E01.mkv"]);
    let s = stand::stand(Box::new(|p| p.contains("/pictures/").then(|| (200, "", jpeg(500, 750)))));
    let l = begun(&d, &s.at);
    until("all titles", || l.shelf().items.iter().filter(|i| i.sure >= 0.75 && i.sort != Sort::Season && i.sort != Sort::Episode).count() == 2 && l.counts().unsure == 1);
    let (m, n) = (named(&l, Sort::Movie, "Metropolis"), named(&l, Sort::Movie, "Nobody Made This"));
    let found = l.look_for(&n.id, "Nosferatu", 0).unwrap();
    let f = found.first().unwrap();
    assert_eq!((f.name.as_str(), f.year), ("Nosferatu", 1922));
    // Somebody knows better.
    l.matched(&n.id, &f.from, &f.key).unwrap();
    let is = |l: &Lib, id: &str| l.shelf().find(id).unwrap().clone();
    // Its name and a sentence at once, the story a little later.
    assert!(is(&l, &n.id).facts.about.is_some() && l.counts().unsure == 0);
    until("the story", || is(&l, &n.id).facts.about.as_deref().unwrap().contains("A clerk travels"));
    l.matched(&m.id, "none", "").unwrap();
    assert!(is(&l, &m.id).facts.about.is_none() && l.counts().unsure == 0);
    assert!(l.pictures(&n.id, Look::Poster).is_ok());
    looked(&l);
    drop(l);
    // Also without the index.
    fs::remove_file(d.0.join("data/library/index")).unwrap();
    let l = begun(&d, &s.at);
    until("the answer", || is(&l, &n.id).facts.about.is_some());
    std::thread::sleep(Duration::from_millis(200));
    assert!(is(&l, &m.id).sure < 0.0 && is(&l, &m.id).facts.about.is_none());
    l.matched(&m.id, "", "").unwrap();
    until("the first answer", || is(&l, &m.id).facts.about.is_some());
}
