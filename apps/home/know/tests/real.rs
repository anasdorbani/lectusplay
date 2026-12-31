//! The places themselves, to see that they still answer as they did: cargo test --test real -- --ignored --nocapture
//! It asks as Home does, few questions a minute, and stops as soon as Wikimedia says that it is too much.

use lectusplay_know::*;
use std::collections::BTreeMap;
use std::time::Instant;

#[test]
#[ignore]
fn real_places() {
    let dir = std::env::temp_dir().join(format!("lectusplay-know-real-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let k = Know::open(dir.clone(), "");
    set_lane(Lane::Behind);
    let films = [
        ("Metropolis", 1927),
        ("The General", 1926),
        ("His Girl Friday", 1940),
        ("Night of the Living Dead", 1968),
        ("Nosferatu", 1922),
        ("The Cabinet of Dr. Caligari", 1920),
        ("Detour", 1945),
        ("Safety Last!", 1923),
    ];
    let l: Vec<Title> = films.iter().map(|(n, y)| (Sort::Movie, n.to_string(), *y, BTreeMap::new())).collect();
    let began = Instant::now();
    let say = |what: &str| {
        let (asked, refused) = k.asked();
        println!("{:5.1} s, {asked} questions, {refused} refused: {what}", began.elapsed().as_secs_f32());
        refused == 0
    };
    for (n, y) in [("Breaking Bad", 2008), ("The Twilight Zone", 1959)] {
        let f = k.best(Sort::Show, n, y, &BTreeMap::new()).unwrap().unwrap();
        let x = k.first(Sort::Show, &f.from, &f.key).unwrap();
        say(&format!("{n}: {} {} sure {}, {} pictures, {} people, story {}", f.from, f.key, f.sure, x.pictures.len(), x.people.len(), x.about.is_some()));
    }
    let mut all: Vec<(Sort, String, String)> = vec![];
    let show = |level: u8, all: &[(Sort, String, String)]| {
        for (s, from, key) in all {
            let f = k.first(*s, from, key).unwrap();
            let posters = f.pictures.iter().filter(|p| p.look == Look::Poster).count();
            let faces = f.people.iter().filter(|p| !p.picture.is_empty()).count();
            let about = f.about.unwrap_or_default();
            println!(
                "    level {level}: {} {:?}, {posters} posters of {}, {} people, {faces} faces, {} marks, {} awards, {} letters: {}",
                f.name.unwrap_or_default(),
                f.year,
                f.pictures.len(),
                f.people.len(),
                f.marks.len(),
                f.awards.len(),
                about.chars().count(),
                about.chars().take(70).collect::<String>()
            );
        }
    };
    let ready = k.ahead(&l);
    let mut go = say(&format!("names, sentences and posters: {ready:?}"));
    if let Ok(r) = &ready {
        for (t, _) in l.iter().zip(r).filter(|x| *x.1) {
            let f = k.best(t.0, &t.1, t.2, &t.3).unwrap().unwrap();
            all.push((Sort::Movie, f.from, f.key));
        }
        show(1, &all);
    }
    for level in [2, 3] {
        if go && !all.is_empty() {
            let r = k.raise(&all, level);
            go = say(&format!("level {level}: {r:?}"));
            show(level, &all);
        }
    }
    if go {
        let p = all.iter().filter_map(|a| k.first(a.0, &a.1, &a.2).ok()?.pictures.into_iter().find(|p| p.look == Look::Poster)).next().unwrap();
        let b = k.picture(&p.at, 20 << 20).map(|b| b.len());
        say(&format!("a poster: {b:?} bytes, {}", p.credit));
    }
    let _ = std::fs::remove_dir_all(dir);
}
