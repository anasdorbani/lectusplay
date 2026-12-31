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
