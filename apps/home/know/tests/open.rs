//! Without a key, against a small server that stands in for every place outside.

mod stand;
use lectusplay_know::*;
use stand::{Stand, ok, stand};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

fn folder(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("lectusplay-know-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}
fn know(name: &str) -> (Stand, PathBuf, Know) {
    let (s, d) = (stand(Box::new(|_| None)), folder(name));
    let k = Know::open(d.clone(), &s.at);
    (s, d, k)
}
fn best(k: &Know, sort: Sort, name: &str, year: i32) -> Option<(String, bool)> {
    k.best(sort, name, year, &BTreeMap::new()).unwrap().map(|f| (f.key.clone(), f.sure >= 0.75))
}
fn yes(k: &str) -> Option<(String, bool)> {
    Some((k.into(), true))
}

#[test]
fn finds_the_right_one() {
    let (_s, dir, k) = know("best");
    let film = |n: &str, y: i32| best(&k, Sort::Movie, n, y);
    assert_eq!(film("Metropolis", 1927), yes("Q151599"));
    assert_eq!(film("metropolis", 2001), yes("Q2"));
    assert!(!film("Metropolis", 0).unwrap().1, "two films, both well known");
    assert!(!film("Metropolis", 1950).unwrap().1, "neither of them");
    assert_eq!(film("Nosferatu", 1922), yes("Q151895"));
    assert_eq!(film("Nosferatu Phantom der Nacht", 1979), yes("Q160259"), "its German name");
    assert_eq!(film("Nosferatu", 1979), yes("Q160259"), "without the subtitle, but of that year");
    assert_eq!(film("Dracula", 1931), yes("Q4"));
    assert_eq!(film("Drácula", 1931), yes("Q5"));
    assert_eq!(film("Dracula", 1979), yes("Q6"));
    assert_eq!(film("The Lodger", 1927), yes("Q7"));
    assert_eq!(film("The Lodger - A Story of the London Fog", 1927), yes("Q7"));
    assert_eq!(film("Lodger, The", 1944), yes("Q8"));
    assert_eq!(film("Harbour Lights 2", 1950), yes("Q9"));
    assert_eq!(film("Tide & Lamp", 1949), yes("Q23"));
    assert_eq!(film("九番線", 1961), yes("Q22"));
    assert!(!film("Night Harbour", 1955).unwrap().1, "two that are equally good");
    assert_eq!(film("Nobody Made This", 1950), None);
    assert_eq!(film("!!!", 0), None);
    assert_eq!(film("", 0), None);

    // A film and a show with one name, and of one year.
    assert_eq!(film("Fog Signal", 1931), yes("Q11"));
    let show = |n: &str, y: i32| k.best(Sort::Show, n, y, &BTreeMap::new()).unwrap().map(|f| (f.from, f.key, f.sure >= 0.75));
    let maze = |id: &str| Some(("tvmaze".to_string(), id.to_string(), true));
    assert_eq!(show("Fog Signal", 1931), maze("900"));
    assert_eq!(show("Fog Signal", 1985), maze("901"));
    assert!(!show("Fog Signal", 0).unwrap().2);
    assert_eq!(show("Der Lampenturm", 1960), None, "TVmaze does not search other names");
    assert_eq!(show("Lampenturm Lamps", 1960).map(|s| s.2), Some(false));
    assert_eq!(show("Le Signal de brume", 1931), maze("900"), "Wikidata knows its French name, and its number there");
    assert_eq!(show("Metropolis", 2010), Some(("wikidata".into(), "Q3".into(), true)));
    assert!(k.best(Sort::Video, "Metropolis", 1927, &BTreeMap::new()).unwrap().is_none(), "films of the home are nobody's business");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn finds_by_number() {
    let (_s, dir, k) = know("ids");
    let by = |sort, from: &str, id: &str, name: &str| k.best(sort, name, 0, &[(from.to_string(), id.to_string())].into()).unwrap().map(|f| (f.from, f.key, f.sure));
    let is = |from: &str, key: &str| Some((from.to_string(), key.to_string(), 1.0));
    assert_eq!(by(Sort::Movie, "imdb", "tt0017136", "x"), is("wikidata", "Q151599"));
    assert_eq!(by(Sort::Movie, "tmdb", "19", "x"), is("wikidata", "Q151599"));
    assert_eq!(by(Sort::Movie, "wikidata", "Q4", "x"), is("wikidata", "Q4"));
    assert_eq!(by(Sort::Show, "tvmaze", "901", "x"), is("tvmaze", "901"));
    assert_eq!(by(Sort::Show, "imdb", "tt0000902", "x"), is("tvmaze", "902"));
    assert_eq!(by(Sort::Show, "tmdb", "77", "x"), is("tvmaze", "900"));
    // A number that leads nowhere, or is none: by the name then.
    for id in ["tt0", "../../x?y=z", "Q404404", "", "🙂"] {
        for from in ["imdb", "wikidata", "tvmaze", "tmdb", "tvdb", "other"] {
            let f = k.best(Sort::Movie, "Metropolis", 1927, &[(from.to_string(), id.to_string())].into()).unwrap().unwrap();
            assert_eq!(f.key, "Q151599", "{from} {id}");
        }
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_film() {
    let (s, dir, k) = know("film");
    k.set_language("en", "DE");
    let f = k.facts(Sort::Movie, "wikidata", "Q151599").unwrap();
    assert_eq!((f.name.as_deref(), f.year, f.date.as_deref(), f.minutes, f.age.as_deref()), (Some("Metropolis"), Some(1927), Some("1927-01-10"), Some(153), Some("FSK 6")));
    assert_eq!(f.about.as_deref(), Some("Metropolis is a 1927 silent film directed by Fritz Lang.\n\nA city has two halves. Those below keep the machines going."));
    assert_eq!((f.genres.join(","), f.countries.join(","), f.studios.join(",")), ("Drama,Science fiction".into(), "Germany".into(), "UFA".into()));
    let people: Vec<_> = f.people.iter().map(|p| (p.name.as_str(), p.job, p.part.as_str(), !p.picture.is_empty(), p.credit.as_str())).collect();
    assert_eq!(
        people,
        [
            ("Fritz Lang", Job::Director, "", true, "A. Maker, CC BY 3.0, Wikimedia Commons"),
            ("Thea von Harbou", Job::Writer, "", false, ""),
            ("Brigitte Helm", Job::Actor, "Maria", true, "A. Maker, CC BY 3.0, Wikimedia Commons"),
            ("Alfred Abel", Job::Actor, "Joh Fredersen", false, ""),
        ],
        "a picture that is not free is left out"
    );
    let pictures: Vec<_> = f.pictures.iter().map(|p| (p.look, p.wide, p.high, p.credit.as_str())).collect();
    assert_eq!(
        pictures,
        [
            (Look::Poster, 960, 1440, "A. Maker, Public domain, Wikimedia Commons"),
            (Look::Backdrop, 1600, 1200, "A. Maker, CC BY-SA 4.0, Wikimedia Commons"),
            (Look::Logo, 960, 320, "A. Maker, Public domain, Wikimedia Commons")
        ]
    );
    assert_eq!(f.collection, Some(("Cities of Tomorrow".into(), "Q90".into())));
    assert_eq!(k.collection("Q90").unwrap().name.as_deref(), Some("Cities of Tomorrow"));
    assert_eq!(f.trailers, ["https://www.youtube.com/watch?v=abc_1"]);
    assert_eq!((f.ids["imdb"].as_str(), f.ids["tmdb"].as_str(), f.ids["wikidata"].as_str()), ("tt0017136", "19", "Q151599"));
    assert_eq!(f.from, ["Wikidata", "Wikipedia (CC BY-SA)", "Wikimedia Commons"]);

    let marks: Vec<_> = f.marks.iter().map(|m| (m.from.as_str(), m.mark, m.of)).collect();
    assert_eq!(marks, [("Rotten Tomatoes", 97.0, 100.0), ("IMDb", 8.3, 10.0)], "the newest one, and none without its scale");
    let awards: Vec<_> = f.awards.iter().map(|a| (a.name.as_str(), a.year, a.won)).collect();
    assert_eq!(awards, [("Golden Lamp", 2002, true), ("Silver Lamp", 2003, false), ("Golden Lamp", 2001, false)]);

    // The picture itself, and nothing from elsewhere.
    assert!(f.pictures[0].at.ends_with("/pictures/thumb/960px-Metropolis_poster.jpg"), "{}", f.pictures[0].at);
    assert!(k.picture(&f.pictures[0].at, 1000).unwrap().starts_with(b"\xff\xd8"));
    assert!(k.picture(&f.pictures[0].at, 5) == Err(lectusplay_know::Miss::Gone));
    for at in ["http://127.0.0.1:1/x", "file:///etc/passwd", "https://upload.wikimedia.org.example/x.jpg", "", &format!("{}.example/x", s.at)] {
        assert!(k.picture(at, 1000).is_err(), "{at}");
    }

    // The same again asks nobody, also after a new start; in French it is another answer.
    let n = s.len();
    assert_eq!(k.facts(Sort::Movie, "wikidata", "Q151599").unwrap(), f);
    let k = Know::open(dir.clone(), &s.at);
    k.set_language("en", "DE");
    assert_eq!(k.facts(Sort::Movie, "wikidata", "Q151599").unwrap(), f);
    assert_eq!(s.len(), n);
    k.set_language("fr", "FR");
    let f = k.facts(Sort::Movie, "wikidata", "Q151599").unwrap();
    assert_eq!((f.about.as_deref(), f.age.as_deref()), (Some("Metropolis est un film muet de Fritz Lang.\n\nUne ville a deux moitiés."), Some("TP")));
    assert_eq!((f.genres.join(","), f.countries.join(",")), ("Drame,Science-fiction".into(), "Allemagne".into()));

    // No French article, no French mark of age: English and the United States. Its poster lies in the category.
    let f = k.facts(Sort::Movie, "wikidata", "Q151895").unwrap();
    assert_eq!((f.about.as_deref(), f.age.as_deref()), (Some("Nosferatu is a 1922 silent film by F. W. Murnau.\n\nA clerk travels to a count."), Some("PG")));
    assert_eq!(f.pictures.iter().map(|p| p.at.rsplit('/').next().unwrap()).collect::<Vec<_>>(), ["960px-Nosferatu_poster_1922.jpg"]);

    let f = k.facts(Sort::Movie, "wikidata", "Q25").unwrap();
    assert_eq!((f.year, f.minutes, f.people.len()), (None, None, 0), "values that nobody knows");
    assert!(k.facts(Sort::Movie, "wikidata", "Q404404").is_err());
    assert!(k.facts(Sort::Movie, "wikidata", "nonsense").is_err());
    assert!(k.facts(Sort::Movie, "elsewhere", "1").is_err());

    for (_, heads) in s.log.lock().unwrap().iter() {
        assert!(heads.contains("User-Agent: LectusPlay/") && heads.contains(" (home server)\r\n"), "{heads}");
        assert!(!heads.contains("Cookie") && !heads.contains("Referer"));
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_show() {
    let (s, dir, k) = know("show");
    let f = k.facts(Sort::Show, "tvmaze", "900").unwrap();
    assert_eq!((f.name.as_deref(), f.about.as_deref(), f.date.as_deref(), f.minutes, f.rating), (Some("Fog Signal"), Some("A keeper waits."), Some("1931-04-02"), Some(31), Some(7.5)));
    let people: Vec<_> = f.people.iter().map(|p| (p.name.as_str(), p.job, p.part.as_str(), !p.picture.is_empty())).collect();
    assert_eq!(people, [("Cora Ink", Job::Creator, "", false), ("Ann Pilot", Job::Actor, "The Keeper", true), ("Ben Host", Job::Actor, "", false), ("Thea von Harbou", Job::Composer, "", false)]);
    assert_eq!(f.pictures.iter().map(|p| (p.look, p.at.rsplit('/').next().unwrap())).collect::<Vec<_>>(), [(Look::Poster, "show.jpg"), (Look::Poster, "p2.jpg"), (Look::Backdrop, "b.jpg")]);
    assert_eq!(f.ids.iter().map(|(k, v)| format!("{k} {v}")).collect::<Vec<_>>(), ["imdb tt0000900", "tmdb 77", "tvdb 5900", "tvmaze 900", "wikidata Q10"]);
    assert_eq!((f.studios.join(","), f.countries.join(","), f.ended.is_none()), ("Radio Tower".into(), "Canada".into(), true));
    assert_eq!(f.from, ["TVmaze (CC BY-SA)", "Wikidata"]);

    k.set_language("fr", "CA");
    let f = k.facts(Sort::Show, "tvmaze", "900").unwrap();
    assert_eq!((f.name.as_deref(), f.genres.join(",")), (Some("Le Signal de brume"), "Drame".into()));
    assert_eq!(f.about.as_deref(), Some("Le Signal de brume est une série télévisée.\n\nUne gardienne attend un bateau."));
    // Wikidata gives this number to a film by mistake.
    assert_eq!(k.facts(Sort::Show, "tvmaze", "901").unwrap().from, ["TVmaze (CC BY-SA)"]);

    let (f, l) = k.season("tvmaze", "900", 1).unwrap();
    assert_eq!((f.season, f.name, f.date.as_deref(), f.pictures.len()), (Some(1), None, Some("1931-04-02"), 1));
    assert_eq!(
        (l.len(), l[0].name.as_deref(), l[0].about.as_deref(), l[0].minutes, l[0].rating, l[0].season, l[0].number),
        (2, Some("First Light"), Some("The lamp is lit."), Some(30), Some(8.1), Some(1), Some(1))
    );
    assert_eq!(l[0].people.iter().map(|p| (p.name.as_str(), p.job, p.part.as_str())).collect::<Vec<_>>(), [("Finn Lens", Job::Director, ""), ("Eve Guest", Job::Guest, "A Sailor")]);
    assert_eq!((l[0].marks[0].from.as_str(), l[0].marks[0].mark, l[1].marks.len(), f.marks.len()), ("TVmaze", 8.1, 0, 0), "one mark is no mean");
    assert!(l[0].pictures[0].at.ends_with("e1.jpg") && l[1].pictures.is_empty() && l[1].about.is_none());
    assert_eq!(k.season("tvmaze", "900", 2).unwrap().0.name.as_deref(), Some("Storm"));
    assert_eq!(k.season("tvmaze", "900", 9).unwrap().1.len(), 0);
    let (_, l) = k.season("tvmaze", "900", 0).unwrap();
    assert_eq!((l.len(), l[0].name.as_deref(), l[0].season, l[0].number), (1, Some("How it was made"), Some(0), None));
    assert_eq!(k.season("wikidata", "Q10", 1).unwrap().1.len(), 2, "by way of its number at TVmaze");
    assert!(k.season("tvmaze", "x", 1).is_err());

    // The newest season of a show that goes on is asked for again after a day, an older one after a month.
    let old = |days: u64| {
        for f in std::fs::read_dir(&dir).unwrap().flatten() {
            let f = std::fs::File::options().write(true).open(f.path()).unwrap();
            f.set_modified(std::time::SystemTime::now() - Duration::from_secs(days * 86400 + 60)).unwrap();
        }
    };
    old(2);
    let n = s.count("seasons/71");
    k.season("tvmaze", "900", 1).unwrap();
    assert_eq!(s.count("seasons/71"), n);
    let n = s.count("seasons/72");
    k.season("tvmaze", "900", 2).unwrap();
    assert_eq!(s.count("seasons/72"), n + 1);
    old(31);
    let n = s.count("seasons/71");
    k.season("tvmaze", "900", 1).unwrap();
    assert_eq!(s.count("seasons/71"), n + 1);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn many_at_once() {
    let (s, dir, k) = know("many");
    let l: Vec<Title> = [("Metropolis", 1927), ("Nosferatu", 1922), ("Dracula", 1931), ("The Lodger", 1944), ("Tide and Lamp", 1949), ("Night Harbour", 1955), ("Nobody Made This", 0)]
        .map(|(n, y)| (Sort::Movie, n.to_string(), y, BTreeMap::new()))
        .into();
    // The names, the items, how the articles begin and the files: four questions, and there is something to show.
    assert_eq!(k.ahead(&l).unwrap(), [true, true, true, true, true, false, false]);
    assert_eq!((s.len(), s.count("/query/"), s.count("wbgetentities"), s.count("titles=File:")), (4, 1, 1, 1));
    assert_eq!(best(&k, Sort::Movie, "Metropolis", 1927), yes("Q151599"));
    let f = k.first(Sort::Movie, "wikidata", "Q151599").unwrap();
    assert_eq!((f.about.as_deref(), f.year, f.minutes, f.people.len()), (Some("Metropolis is a 1927 silent film directed by Fritz Lang."), Some(1927), Some(153), 0));
    assert!(f.pictures[0].look == Look::Poster && !f.pictures[0].credit.is_empty());
    assert_eq!((k.level(Sort::Movie, "wikidata", "Q151599"), s.len()), (1, 4), "all of it was there");
    assert_eq!(k.first(Sort::Movie, "wikidata", "Q8").unwrap().about.as_deref(), Some("1944 film"), "without an article");

    // Names and posters from the categories: one question each. A new start in between changes nothing but that the items are asked for again.
    let all: Vec<(Sort, String, String)> = ["Q151599", "Q151895", "Q4", "Q8", "Q23"].map(|q| (Sort::Movie, "wikidata".into(), q.into())).into();
    let k = Know::open(dir.clone(), &s.at);
    assert_eq!(k.ahead(&l[..5]).unwrap(), [true; 5]);
    k.raise(&all, 2).unwrap();
    let asked = |from: usize| s.log.lock().unwrap()[from..].iter().map(|q| q.0.split(['?', '&']).next().unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!(asked(4), ["/wikidata/w/api.php", "/query/sparql", "/commons/w/api.php", "/commons/w/api.php"]);
    let f = k.first(Sort::Movie, "wikidata", "Q151599").unwrap();
    assert_eq!((f.about.as_deref(), f.people.len(), f.people[2].picture.as_str()), (Some("Metropolis is a 1927 silent film directed by Fritz Lang."), 4, ""));
    assert_eq!(k.first(Sort::Movie, "wikidata", "Q151895").unwrap().pictures.len(), 1);
    // And the rest.
    k.raise(&all, 3).unwrap();
    let f = k.first(Sort::Movie, "wikidata", "Q151599").unwrap();
    assert!(f.about.as_ref().unwrap().contains("A city has two halves") && !f.people[2].picture.is_empty());
    assert_eq!((k.level(Sort::Movie, "wikidata", "Q151599"), k.facts(Sort::Movie, "wikidata", "Q151599").unwrap()), (3, f));
    let n = s.len();
    k.raise(&all, 3).unwrap();
    k.ahead(&l[..5]).unwrap();
    assert_eq!(s.len(), n, "nothing is asked twice");
    // By the numbers of an NFO, whatever the name.
    let id = |k: &str, v: &str| (Sort::Movie, "Something Else".to_string(), 0, BTreeMap::from([(k.to_string(), v.to_string())]));
    assert_eq!(k.ahead(&[id("imdb", "tt0017136"), id("tmdb", "19"), id("tmdb", "4711")]).unwrap(), [true, true, false]);
    assert_eq!(k.best(Sort::Movie, "Something Else", 0, &BTreeMap::from([("imdb".into(), "tt0017136".into())])).unwrap().unwrap().key, "Q151599");
    assert!(!best(&k, Sort::Movie, "Night Harbour", 1955).unwrap().1);

    // Shows are there from TVmaze alone, and later with the rest.
    let n = s.count("/wikidata/") + s.count("/query/");
    let f = k.first(Sort::Show, "tvmaze", "900").unwrap();
    assert_eq!((f.from.len(), k.level(Sort::Show, "tvmaze", "900"), s.count("/wikidata/") + s.count("/query/")), (1, 1, n));
    k.raise(&[(Sort::Show, "tvmaze".into(), "900".into()), (Sort::Show, "tvmaze".into(), "901".into())], 3).unwrap();
    assert_eq!(k.first(Sort::Show, "tvmaze", "900").unwrap(), k.facts(Sort::Show, "tvmaze", "900").unwrap());
    assert_eq!((k.level(Sort::Show, "tvmaze", "900"), k.level(Sort::Show, "tvmaze", "901")), (3, 3));

    // From several sides at once: still one question at a time for one place.
    s.most.store(0, Ordering::SeqCst);
    std::thread::scope(|t| {
        for q in ["Q2", "Q5", "Q6", "Q7", "Q9"] {
            let k = &k;
            t.spawn(move || k.facts(Sort::Movie, "wikidata", q).unwrap());
        }
    });
    assert_eq!(s.most.load(Ordering::SeqCst), 1);

    let l = k.search(Sort::Movie, "Metropolis", 1927).unwrap();
    assert_eq!(l.iter().map(|f| f.key.as_str()).collect::<Vec<_>>(), ["Q151599", "Q2", "Q24"]);
    assert!(l[0].picture.ends_with("960px-Metropolis_poster.jpg") && l[0].about.contains("1927") && l[0].sure == 1.0);
    assert_eq!(k.search(Sort::Show, "Fog Signal", 0).unwrap().len(), 2);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_place_that_is_busy_or_down() {
    // Busy twice, then it answers. Against a stand-in a second is a hundredth.
    let n = Arc::new(AtomicU32::new(0));
    let c = n.clone();
    let s = stand(Box::new(move |p| if p.contains("srsearch") && c.fetch_add(1, Ordering::SeqCst) < 2 { Some((429, "Retry-After: 20\r\n", vec![])) } else { None }));
    let dir = folder("busy");
    let k = Know::open(dir.clone(), &s.at);
    let began = Instant::now();
    assert_eq!(best(&k, Sort::Movie, "Metropolis", 1927), yes("Q151599"));
    assert!(began.elapsed() >= Duration::from_millis(400), "it waited as long as it was told: {:?}", began.elapsed());
    let _ = std::fs::remove_dir_all(dir);

    // Too busy, as Wikidata's search says it: with a good code. It is asked again, and one that never gets an answer does not stop the others.
    let n = Arc::new(AtomicU32::new(0));
    let c = n.clone();
    let s = stand(Box::new(move |p| {
        let busy = p.contains("list=search") && (p.contains("nosferatu") || c.fetch_add(1, Ordering::SeqCst) == 0);
        if busy { ok(serde_json::json!({"error": {"code": "cirrussearch-too-busy-error"}})) } else { None }
    }));
    let dir = folder("toobusy");
    let k = Know::open(dir.clone(), &s.at);
    assert_eq!((best(&k, Sort::Movie, "Metropolis", 1927), best(&k, Sort::Movie, "Dracula", 1931)), (yes("Q151599"), yes("Q4")));
    assert!(k.best(Sort::Movie, "Nosferatu", 1922, &BTreeMap::new()).is_err(), "not the same as nobody knows it");
    let _ = std::fs::remove_dir_all(dir);

    // The query service is down alone: everything goes the other way.
    let s = stand(Box::new(|p| if p.starts_with("/query") { Some((500, "", vec![])) } else { None }));
    let dir = folder("noquery");
    let k = Know::open(dir.clone(), &s.at);
    assert_eq!(k.ahead(&[(Sort::Movie, "Metropolis".into(), 1927, BTreeMap::new())]).unwrap(), [false]);
    assert_eq!(best(&k, Sort::Movie, "Metropolis", 1927), yes("Q151599"));
    assert_eq!(k.facts(Sort::Movie, "wikidata", "Q151599").unwrap().people.len(), 4);
    let _ = std::fs::remove_dir_all(dir);

    // Ten questions a minute, one of them left for people; a hundredth of the time here. Who works behind waits as long as it is told, who is quick does not wait at all.
    let began = Instant::now();
    let c = Arc::new(AtomicU32::new(0));
    let n = c.clone();
    let s = stand(Box::new(move |p| if p.contains("srsearch") && n.fetch_add(1, Ordering::SeqCst) == 3 { Some((429, "Retry-After: 50\r\n", vec![])) } else { None }));
    let dir = folder("pace");
    let k = Know::open(dir.clone(), &s.at);
    set_lane(Lane::Quick);
    assert!(k.best(Sort::Movie, "Metropolis", 1927, &BTreeMap::new()).unwrap_err().contains("Wikipedia") && s.len() == 0);
    assert!(k.search(Sort::Show, "Fog Signal", 1931).unwrap()[0].sure > 0.9);
    set_lane(Lane::Behind);
    let at = Mutex::new(vec![]);
    for i in 0..20 {
        k.best(Sort::Movie, &format!("Nobody Made This {i}"), 1950, &BTreeMap::new()).unwrap();
        at.lock().unwrap().push(began.elapsed());
    }
    set_lane(Lane::Waiting);
    let at = at.into_inner().unwrap();
    // Nine, then a minute (0.61 s here), and so on; the half minute it was told to wait falls into the first.
    let gap = at.windows(2).map(|w| w[1] - w[0]).take(5).max().unwrap();
    assert!(at[19] >= Duration::from_millis(1200) && gap >= Duration::from_millis(480), "{at:?}");
    let _ = std::fs::remove_dir_all(dir);

    // A long wait is not waited for, and nobody is asked meanwhile.
    let s = stand(Box::new(|p| if p.starts_with("/wikidata") { Some((503, "Retry-After: 3000\r\n", vec![])) } else { None }));
    let dir = folder("down");
    let k = Know::open(dir.clone(), &s.at);
    for _ in 0..5 {
        let e = k.best(Sort::Movie, "Metropolis", 1927, &BTreeMap::new()).unwrap_err();
        assert!(e.contains("Wikipedia does not answer"), "{e}");
    }
    assert_eq!(s.len(), 1);
    assert!(k.search(Sort::Show, "Fog Signal", 1931).unwrap()[0].sure > 0.9, "TVmaze is another place");
    let _ = std::fs::remove_dir_all(dir);

    // It answered once and does not now: the old answer. Nonsense and errors are no answer.
    let bad = Arc::new(AtomicU32::new(0));
    let c = bad.clone();
    let s = stand(Box::new(move |_| match c.load(Ordering::SeqCst) {
        0 => None,
        1 => Some((200, "", b"<html>Log in to the network".to_vec())),
        2 => ok(serde_json::json!({"error": {"code": "internal_api_error"}})),
        _ => ok(serde_json::json!({"query": 5, "entities": [1, null], "id": "x"})),
    }));
    let dir = folder("old");
    let k = Know::open(dir.clone(), &s.at);
    let f = k.season("tvmaze", "900", 2).unwrap();
    for x in std::fs::read_dir(&dir).unwrap().flatten() {
        std::fs::File::options().write(true).open(x.path()).unwrap().set_modified(std::time::SystemTime::now() - Duration::from_secs(40 * 86400)).unwrap();
    }
    bad.store(1, Ordering::SeqCst);
    assert_eq!(k.season("tvmaze", "900", 2).unwrap(), f);
    assert!(k.facts(Sort::Movie, "wikidata", "Q4").is_err());
    bad.store(2, Ordering::SeqCst);
    let k = Know::open(folder("old2"), &s.at);
    assert!(k.best(Sort::Movie, "Dracula", 1931, &BTreeMap::new()).is_err());
    bad.store(3, Ordering::SeqCst);
    let k = Know::open(folder("old3"), &s.at);
    assert_eq!(best(&k, Sort::Movie, "Dracula", 1931), None);
    assert!(k.facts(Sort::Show, "tvmaze", "900").is_err());
    for d in ["busy", "down", "old", "old2", "old3"] {
        let _ = std::fs::remove_dir_all(std::env::temp_dir().join(format!("lectusplay-know-{d}-{}", std::process::id())));
    }
}

#[test]
fn stops() {
    let s = stand(Box::new(|_| {
        std::thread::sleep(Duration::from_secs(5));
        None
    }));
    let dir = folder("stop");
    let k = Know::open(dir.clone(), &s.at);
    let began = Instant::now();
    std::thread::scope(|t| {
        let one = t.spawn(|| k.best(Sort::Movie, "Metropolis", 1927, &BTreeMap::new()));
        std::thread::sleep(Duration::from_millis(100));
        k.stop();
        assert_eq!(one.join().unwrap().unwrap_err(), "Stopped.");
    });
    assert!(began.elapsed() < Duration::from_secs(2));
    assert!(k.facts(Sort::Show, "tvmaze", "900").is_err());
    let _ = std::fs::remove_dir_all(dir);
}
