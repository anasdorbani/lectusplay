//! What a household sees while Wikimedia answers ten questions a minute. For the time it takes: cargo test --test slow -- --ignored --nocapture

mod home;
mod world;
use home::*;
use world::{MINUTE, World, title, world};

fn put(d: &Dir, films: usize, shows: usize) {
    for i in 0..films {
        let (n, y) = title(i);
        d.put(&format!("{n} ({y}).mkv"), format!("film {i}"));
    }
    for i in 0..shows {
        d.put(&format!("Lamp Road {i} (1960)/Season 1/Lamp Road {i} S01E01.mkv"), format!("show {i}"));
    }
}
fn has(i: &Item, look: Look) -> bool {
    i.facts.pictures.iter().any(|p| p.look == look)
}
/// Films with something to read, with a story, and with all there is; and shows.
fn seen(l: &Lib) -> [usize; 4] {
    let s = l.shelf();
    let films: Vec<_> = s.items.iter().filter(|i| i.sort == Sort::Movie).collect();
    let about = |i: &Item, n: usize| i.facts.about.as_deref().is_some_and(|a| a.len() > n);
    [
        films.iter().filter(|i| about(i, 3)).count(),
        films.iter().filter(|i| about(i, 20)).count(),
        films.iter().filter(|i| about(i, 20) && i.facts.people.iter().any(|p| !p.picture.is_empty())).count(),
        s.items.iter().filter(|i| i.sort == Sort::Show && about(i, 3) && has(i, Look::Poster)).count(),
    ]
}

#[test]
fn the_first_minute() {
    let (d, w) = (Dir::new(), world(4));
    put(&d, 4, 2);
    let t = Instant::now();
    let l = begun(&d, &w.s.at);
    // One of them has no poster, only a still.
    until("four films and two shows", || seen(&l)[1] == 4 && seen(&l)[3] == 2 && w.pictures.load(SeqCst) >= 3);
    let took = t.elapsed().as_secs_f64() / MINUTE;
    assert!(took < 1.0, "{took} minutes");
    until("the faces", || seen(&l)[2] == 4);
    assert_eq!(w.refused.load(SeqCst), 0, "never more than it wants");
}

#[test]
fn others_do_not_wait() {
    let (d, w) = (Dir::new(), world(100));
    put(&d, 100, 5);
    w.shut.store(1, SeqCst);
    let l = begun(&d, &w.s.at);
    // "17 of 105 looked up, slow without a key"
    let plain = |s: &State| s.on && s.done > 0 && s.words == format!("{} of 105 looked up, slow without a key", s.done);
    until("the shows", || seen(&l)[3] == 5);
    until("their pictures", || w.s.count("/pictures/show") >= 5);
    assert_eq!((seen(&l)[0], l.counts().unsure), (0, 0), "a place that is busy does not say that nobody knows it");
    let n = w.refused.load(SeqCst);
    assert!(n < 12, "it is left alone: {n}");
    w.shut.store(0, SeqCst);
    until("the first fifty", || seen(&l)[1] >= 50);
    until("plain words", || l.told.lock().unwrap().iter().any(|e| matches!(e, Event::Scan(s) if plain(s))));

    // A new start goes on there, and asks nothing twice.
    drop(l);
    let l = open(&d, &w.s.at);
    assert!(seen(&l)[1] >= 50);
    l.begin();
    until("all of them", || seen(&l)[1] == 100 && !l.state().on);
    let names: Vec<String> = w.s.log.lock().unwrap().iter().filter(|q| q.0.contains("rdfs:label")).map(|q| q.0.clone()).collect();
    let mine = format!("\"{}\"@en", title(3).0);
    let asked = names.iter().filter(|q| q.contains(&mine)).count();
    // Once more than answered, for each time that it was shut.
    assert!(asked <= 1 + n, "{asked} times");
    let answered = names.len();
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(w.s.count("rdfs:label"), answered);
}

/// A poster that never comes gives way to the next one, and what is told of is what comes. As an app does it: every eight seconds, which are 0.08 here.
#[test]
fn a_poster_that_cannot_be_had() {
    for odd in [404, 1, 500, 429, 403] {
        let (d, w) = (Dir::new(), world(2));
        put(&d, 2, 0);
        w.odd.store(odd, SeqCst);
        let l = begun(&d, &w.s.at);
        let film = || named(&l, Sort::Movie, &title(1).0);
        until("two posters", || film().facts.pictures.iter().filter(|p| p.look == Look::Poster).count() == 2 || l.picture(&film().id, Look::Poster, 0, 300, 0).is_some());
        let t = Instant::now();
        while l.picture(&film().id, Look::Poster, 0, 300, 0).is_none() {
            assert!(t.elapsed().as_secs_f64() < 5.0 * MINUTE, "{odd}: no poster after five minutes");
            std::thread::sleep(Duration::from_millis(80));
        }
        println!("{odd}: {:.1} minutes, {:?}", t.elapsed().as_secs_f64() / MINUTE, l.asked());
        until("the one that is here is told of", || l.has_picture(&film().facts.pictures.iter().find(|p| p.look == Look::Poster).unwrap().at));
    }
}

/// Somebody looks at a poster while Wikimedia rests: it is among the first that come afterwards, though many others wait.
#[test]
fn looked_at_goes_first() {
    let (d, w) = (Dir::new(), world(100));
    put(&d, 100, 0);
    let l = begun(&d, &w.s.at);
    let poster = |i: &Item| i.facts.pictures.iter().find(|p| p.look == Look::Poster).map(|p| p.at.clone());
    // The last of them, which is the last in every line, too.
    let bare = || l.shelf().items.iter().rev().find_map(|i| Some((i.id.clone(), poster(i).filter(|at| !l.has_picture(at))?)));
    until("many posters that are not here", || l.shelf().items.iter().filter_map(|i| poster(i)).filter(|at| !l.has_picture(at)).count() > 20);
    w.shut.store(1, SeqCst);
    let n = w.refused.load(SeqCst);
    until("it says that it is too much", || w.refused.load(SeqCst) > n);
    // One look, and then the app is closed.
    let (id, at) = bare().unwrap();
    assert!(l.picture(&id, Look::Poster, 0, 300, 0).is_none());
    let from = w.s.len();
    w.shut.store(0, SeqCst);
    until("the poster", || l.has_picture(&at));
    let log = w.s.log.lock().unwrap();
    let others = log[from..].iter().take_while(|q| !at.ends_with(&q.0)).filter(|q| q.0.contains("/pictures/")).count();
    assert!(others <= 2, "{others} others went first");
}

fn measure(what: &str, films: usize, shows: usize, most: f64) {
    let (d, w): (Dir, World) = (Dir::new(), world(films));
    put(&d, films, shows);
    let t = Instant::now();
    let l = open(&d, &w.s.at);
    l.begin();
    let now = || t.elapsed().as_secs_f64() / MINUTE;
    println!("{what}: {films} films and {shows} shows");
    let mut parts: Vec<(String, usize, usize)> = vec![];
    for (k, name) in ["a sentence", "a story", "faces too"].iter().enumerate() {
        for n in [films.min(1), films.min(12), films.min(50), films / 2, films] {
            parts.push((format!("{n} films with {name}"), k, n));
        }
    }
    parts.push((format!("{shows} shows"), 3, shows));
    let posters = |l: &Lib| l.shelf().items.iter().filter(|i| i.sort == Sort::Movie).flat_map(|i| [Look::Poster, Look::Backdrop].map(|k| has(i, k) as usize)).sum::<usize>();
    for n in [1, films / 4, films / 2] {
        parts.push((format!("{n} pictures from Wikimedia"), 4, n.max(1)));
    }
    parts.dedup();
    while !parts.is_empty() && now() < most {
        let s = seen(&l);
        parts.retain(|(name, k, n)| {
            let there = if *k == 4 { w.pictures.load(SeqCst) } else { s[*k] };
            if there >= *n {
                println!("  {:7.1} min  {name} ({} questions, {} pictures, {} refused)", now(), w.wiki.load(SeqCst), w.pictures.load(SeqCst), w.refused.load(SeqCst));
            }
            there < *n
        });
        std::thread::sleep(Duration::from_millis(5));
    }
    for p in &parts {
        println!("  not in {most} min: {}", p.0);
    }
    println!(
        "  at the end: {:?} of sentence, story, faces, shows; {} pictures known, {} fetched, {} questions, {} refused; {:?}",
        seen(&l),
        posters(&l),
        w.pictures.load(SeqCst),
        w.wiki.load(SeqCst),
        w.refused.load(SeqCst),
        l.state().words
    );
}
#[test]
#[ignore]
fn how_long() {
    measure("the small one", 4, 2, 60.0);
    measure("the large one", 500, 40, 500.0);
}

/// The places themselves: four films with only a file name and two shows, an empty library. It stops as soon as Wikimedia says that it is too much.
/// cargo test --test slow -- --ignored --nocapture six_real_titles
#[test]
#[ignore]
fn six_real_titles() {
    let d = Dir::new();
    d.all(&["Metropolis (1927).mkv", "The General (1926).mkv", "His Girl Friday (1940).mkv", "Night of the Living Dead (1968).mkv"]);
    d.all(&["Breaking Bad (2008)/Season 1/Breaking Bad S01E01.mkv", "The Twilight Zone (1959)/Season 1/The Twilight Zone S01E01.mkv"]);
    let probe = Probe { ready: Box::new(|| true), read: Box::new(inside), still: Arc::new(|_| None) };
    let l = Library::open_with(Open { dir: d.0.join("data/library"), films: vec![d.films()], outside: String::new(), told: Box::new(|_| ()) }, probe, 0).unwrap();
    let t = Instant::now();
    l.begin();
    let mut had = std::collections::BTreeSet::new();
    while t.elapsed() < Duration::from_secs(200) && l.asked().1 == 0 {
        for i in l.shelf().items.iter().filter(|i| matches!(i.sort, Sort::Movie | Sort::Show | Sort::Episode)) {
            let f = &i.facts;
            let about = f.about.as_deref().unwrap_or("");
            let poster = f.pictures.iter().find(|p| p.look == Look::Poster).or(f.pictures.first());
            let faces = f.people.iter().filter(|p| !p.picture.is_empty()).count();
            let mut now = vec![format!("{} letters: {}", about.chars().count(), about.chars().take(60).collect::<String>()), format!("{} people", f.people.len()), format!("{faces} faces")];
            if let Some(p) = poster {
                let here = l.has_picture(&p.at);
                now.push(format!("a {:?} is {}", p.look, if here { "here" } else { "known" }));
            }
            for x in now.into_iter().filter(|x| !x.starts_with("0 ")) {
                if had.insert(format!("{}: {x}", i.name())) {
                    println!("{:6.1} s  {}: {x}  {:?}", t.elapsed().as_secs_f64(), i.name(), l.asked());
                }
            }
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    println!("{:6.1} s  the end, (questions, refused) {:?}, {:?}", t.elapsed().as_secs_f64(), l.asked(), l.state());
    l.stop();
}
