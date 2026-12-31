//! The open places themselves, to see that they still answer as they did: cargo test --test real -- --ignored --nocapture

use lectusplay_know::*;
use std::time::Instant;

#[test]
#[ignore]
fn real_places() {
    let dir = std::env::temp_dir().join(format!("lectusplay-know-real-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let k = Know::open(dir.clone(), "");
    let films = [("Metropolis", 1927), ("Nosferatu", 1922), ("The Lodger", 1927), ("Night of the Living Dead", 1968), ("His Girl Friday", 1940)];
    let shows = [("The Twilight Zone", 1959), ("Popeye", 1933)];
    for language in ["en", "fr"] {
        k.set_language(language, if language == "fr" { "FR" } else { "US" });
        let all = films.iter().map(|f| (Sort::Movie, f)).chain(shows.iter().map(|s| (Sort::Show, s)));
        for (sort, (name, year)) in all {
            let began = Instant::now();
            let f = k.best(sort, name, *year, &Default::default()).unwrap().unwrap_or_else(|| panic!("nobody knows {name}"));
            assert!(f.sure >= 0.75, "{f:?}");
            let x = k.facts(sort, &f.from, &f.key).unwrap();
            println!("\n== {name} {year} ({language}): {} {} {} sure {}, in {:?}", f.from, f.key, f.name, f.sure, began.elapsed());
            println!("{:?} / {:?}, {:?}, {:?} min, age {:?}, {:?} {:?} {:?}, set {:?}, {:?}", x.name, x.original, x.date, x.minutes, x.age, x.genres, x.studios, x.countries, x.collection, x.ids);
            println!("{}", x.about.as_deref().unwrap_or("NO STORY"));
            println!(
                "{} people, {} with a picture: {}",
                x.people.len(),
                x.people.iter().filter(|p| !p.picture.is_empty()).count(),
                x.people.iter().take(6).map(|p| format!("{} ({:?} {})", p.name, p.job, p.part)).collect::<Vec<_>>().join(", ")
            );
            for p in x.pictures.iter().take(5) {
                println!("  {:?} {}x{} {} [{}]", p.look, p.wide, p.high, p.at, p.credit);
            }
            if language == "en" {
                if let Some(p) = x.pictures.first() {
                    println!("  picture: {:?} bytes", k.picture(&p.at, 20 << 20).map(|b| b.len()));
                }
                if sort == Sort::Show {
                    let n = if *year == 1933 { 1933 } else { 1 };
                    let (s, l) = k.season(&f.from, &f.key, n).unwrap();
                    println!("season {:?} {:?}: {} episodes, first {:?} {:?} {:?} with {} people", s.date, s.pictures.len(), l.len(), l[0].name, l[0].date, l[0].about, l[0].people.len());
                }
            }
        }
    }
    let l = k.search(Sort::Movie, "Dracula", 0).unwrap();
    println!("\nDracula, no year: {:?}", l.iter().take(6).map(|f| (f.name.as_str(), f.year, f.sure, f.about.as_str(), !f.picture.is_empty())).collect::<Vec<_>>());
    // How long a library takes: thirty old films at once.
    let more = [
        ("The General", 1926),
        ("Safety Last!", 1923),
        ("The Cabinet of Dr. Caligari", 1920),
        ("Carnival of Souls", 1962),
        ("The Phantom of the Opera", 1925),
        ("Dracula", 1931),
        ("Frankenstein", 1931),
        ("M", 1931),
        ("City Lights", 1931),
        ("Modern Times", 1936),
        ("The Kid", 1921),
        ("The Gold Rush", 1925),
        ("Sherlock Jr.", 1924),
        ("Battleship Potemkin", 1925),
        ("Faust", 1926),
        ("The 39 Steps", 1935),
        ("The Lady Vanishes", 1938),
        ("Charade", 1963),
        ("D.O.A.", 1950),
        ("Detour", 1945),
        ("The Stranger", 1946),
        ("Vampyr", 1932),
        ("A Trip to the Moon", 1902),
        ("The Great Train Robbery", 1903),
        ("Plan 9 from Outer Space", 1959),
    ];
    let l: Vec<(Sort, String, i32)> = films.iter().chain(&more).map(|f| (Sort::Movie, f.0.to_string(), f.1)).collect();
    let k = Know::open(dir.join("many"), "");
    let began = Instant::now();
    k.ahead(&l);
    println!("\n{} at once: {:?}", l.len(), began.elapsed());
    for (sort, name, year) in &l {
        match k.best(*sort, name, *year, &Default::default()) {
            Ok(Some(f)) => {
                let x = k.facts(*sort, &f.from, &f.key).unwrap_or_default();
                let of = |l: Look| x.pictures.iter().filter(|p| p.look == l).count();
                println!(
                    "{name} {year}: {} {} {:.2}, story {}, {} people, {} posters, {} wide, age {:?}",
                    f.key,
                    f.year,
                    f.sure,
                    x.about.map_or(0, |a| a.len()),
                    x.people.len(),
                    of(Look::Poster),
                    of(Look::Backdrop),
                    x.age
                );
            }
            f => println!("{name} {year}: {f:?}"),
        }
    }
    println!("all of it: {:?}", began.elapsed());
    let _ = std::fs::remove_dir_all(dir);
}
