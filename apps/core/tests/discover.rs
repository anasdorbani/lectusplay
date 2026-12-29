//! Suggestions and marks against a small server that stands in for every place outside.

use lectusplay_core::*;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

type Log = Arc<Mutex<Vec<String>>>;

/// Answers by the first rule whose words are in the request, else 404. Keeps what was asked.
fn serve(rules: Vec<(&'static str, String)>) -> (String, Log) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let (at, log) = (format!("http://{}", l.local_addr().unwrap()), Log::default());
    let (rules, seen) = (Arc::new(rules), log.clone());
    std::thread::spawn(move || {
        for s in l.incoming() {
            let (mut s, rules, seen) = (s.unwrap(), rules.clone(), seen.clone());
            std::thread::spawn(move || {
                let (mut b, mut x) = (vec![], [0; 1]);
                while !b.ends_with(b"\r\n\r\n") {
                    if s.read(&mut x).unwrap_or(0) == 0 {
                        return;
                    }
                    b.push(x[0]);
                }
                let mut q = String::from_utf8(b).unwrap();
                let n = q.lines().find_map(|l| l.strip_prefix("Content-Length: ")).map_or(0, |n| n.parse().unwrap());
                let mut body = vec![0; n];
                s.read_exact(&mut body).unwrap();
                q += &String::from_utf8(body).unwrap();
                let said = rules.iter().find(|r| q.contains(r.0));
                let (code, t) = match said {
                    Some((_, t)) if t.starts_with('!') => (t[1..4].to_string(), String::new()),
                    Some((_, t)) => ("200".into(), t.clone()),
                    None => ("404".into(), String::new()),
                };
                seen.lock().unwrap().push(q);
                let _ = write!(s, "HTTP/1.1 {code} X\r\nContent-Length: {}\r\n\r\n{t}", t.len());
            });
        }
    });
    (at, log)
}

fn catalog() -> Catalog {
    let mut m = String::from("#EXTM3U\n");
    let films = [
        ("Metropolis (1927)", "SCI-FI"),
        ("The General (1926)", "COMEDY"),
        ("Nosferatu (1922)", "HORROR"),
        ("Night Harbour (2026)", "HORROR"),
        ("Safety Last! (1923)", "COMEDY"),
        ("Carnival of Souls (1962)", "HORROR"),
        ("Hidden Thing (2025)", "XXX ADULT"),
    ];
    for (i, (n, g)) in films.iter().enumerate() {
        m += &format!("#EXTINF:-1 group-title=\"EN | {g}\",EN - {n}\nhttp://x.test/movie/u/p/{}.mkv\n", i + 1);
    }
    for (i, n) in ["The Tidemark", "Harbour Lights", "Fog Signal"].iter().enumerate() {
        m += &format!("#EXTINF:-1 group-title=\"EN | DRAMA\",{n} S01E01\nhttp://x.test/series/u/p/{}.mp4\n", 50 + i);
    }
    let l = read_playlist(1, m.as_bytes()).unwrap();
    Catalog::new(vec![Arc::new(l)], &CatalogOptions { adult: true, ..Default::default() })
}

fn article(t: &str, d: &str, v: i32) -> String {
    format!(r#"{{"normalizedtitle":"{t}","description":"{d}","views":{v},"extract":"x"}}"#)
}
fn rules() -> Vec<(&'static str, String)> {
    let read = [
        article("Nosferatu", "1922 film by F. W. Murnau", 50),
        article("Metropolis (1927 film)", "1927 film", 90),
        article("The General (1926 film)", "1926 comedy film", 70),
        article("A Film Nobody Has", "2026 film", 99),
        article("Hidden Thing", "2025 film", 98),
    ]
    .join(",");
    let show = |n: &str, id: i32, w: i32| {
        format!(
            r#"{{"season":2,"number":9,"_embedded":{{"show":{{"id":{id},"name":"{n}","type":"Scripted","weight":{w},"premiered":null,"genres":["Drama"],"rating":{{"average":7.5}},"summary":"<p>Rain.</p>"}}}}}}"#
        )
    };
    let shows = [show("Fog Signal", 1, 10), show("The Tidemark", 2, 90), show("Harbour Lights", 3, 50)].join(",");
    let e = "http://www.wikidata.org/entity/";
    vec![
        ("/wiki/api/rest_v1/feed/featured/", format!(r#"{{"mostread":{{"articles":[{read}]}}}}"#)),
        ("generator=search", r#"{"query":{"pages":[{"title":"Metropolis","description":"City","pageprops":{"wikibase_item":"Q1"}},{"title":"Metropolis (1927 film)","description":"1927 film by Fritz Lang","pageprops":{"wikibase_item":"Q151599"}},{"title":"Metropolis (2001 film)","description":"2001 film","pageprops":{"wikibase_item":"Q2"}}]}}"#.into()),
        ("prop=extracts&explaintext=1&titles=Metropolis", r#"{"query":{"pages":[{"extract":"A silent film.\n== Critical response ==\nOn Rotten Tomatoes, 12% of critics liked it, says this line which is made long enough to be kept as a paragraph.\n"}]}}"#.into()),
        ("/tvmaze/schedule/web", format!("[{shows}]")),
        ("/tvmaze/schedule", "[]".into()),
        ("P444", format!(r#"{{"results":{{"bindings":[{{"v":{{"value":"97%"}},"b":{{"value":"{e}Q105584"}},"d":{{"value":"2024"}},"i":{{"value":"tt0017136"}}}}]}}}}"#)),
        ("/wikidata/sparql", "!500".into()),
        ("/tmdb/3/configuration?api_key=bad", "!401".into()),
        ("/tmdb/3/configuration", "{}".into()),
        ("/tmdb/3/search/movie", r#"{"results":[{"id":7}]}"#.into()),
        ("/tmdb/3/movie/7/recommendations", r#"{"results":[{"id":8,"title":"Safety Last!","release_date":"1923-04-01"},{"id":9,"title":"Nobody Has This","release_date":"1950-01-01"}]}"#.into()),
        ("/tmdb/3/movie/7", r#"{"overview":"A city in two halves.","vote_average":8.2,"vote_count":3,"backdrop_path":"/wide.jpg","external_ids":{"imdb_id":"tt0017136"},"credits":{"cast":[{"name":"Brigitte Helm"}],"crew":[{"job":"Director","name":"Fritz Lang"}]},"videos":{"results":[{"site":"YouTube","type":"Clip","key":"c"},{"site":"YouTube","type":"Trailer","key":"t1"}]},"reviews":{"results":[{"author":"ann","content":"**Great**","author_details":{"rating":9},"created_at":"2024-01-02T00:00:00Z"}]}}"#.into()),
        ("/tmdb/", r#"{"results":[]}"#.into()),
        ("/omdb/", r#"{"Ratings":[{"Source":"Internet Movie Database","Value":"8.3/10"},{"Source":"Metacritic","Value":"98/100"}]}"#.into()),
        ("/trakt/oauth/device/code", r#"{"device_code":"D","user_code":"AB12","verification_url":"https://trakt.tv/activate","interval":1,"expires_in":600}"#.into()),
        (r#""code":"wait""#, "!400".into()),
        ("/trakt/oauth/", r#"{"access_token":"T","refresh_token":"R","expires_in":100}"#.into()),
        ("/trakt/scrobble/", "{}".into()),
        ("/comments/", r#"[{"comment":"Better than I remembered, and shorter.","created_at":"2024-05-05T00:00:00Z","user":{"username":"dee"},"user_stats":{"rating":8}},{"comment":"The butler did it, the butler did it.","spoiler":true}]"#.into()),
        ("/trending", "[]".into()),
        ("/trakt/movies/", r#"{"rating":8.4}"#.into()),
    ]
}
fn folder(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("lectusplay-discover-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}
fn row<'a>(l: &'a [Shelf], page: u8, name: &str) -> &'a Shelf {
    l.iter().find(|s| s.page == page && s.name == name).unwrap_or_else(|| panic!("no {name} in {l:?}"))
}

#[test]
fn rows_without_a_key() {
    let (at, log) = serve(rules());
    let (dir, c) = (folder("rows"), catalog());
    let d = Discover::open(&dir, &at);
    assert!(d.shelves("rows").is_none());
    assert!(d.fetch(&c));
    let l = d.make(&c, true);
    let names = |s: &Shelf| s.titles.iter().map(|t| c.find_key(&t.0).unwrap().name).collect::<Vec<_>>();
    assert_eq!(names(row(&l, 0, "Popular movies")), ["Metropolis", "The General", "Nosferatu"], "most read first, only what is there, nothing for adults");
    assert_eq!(names(row(&l, 1, "Popular now")), ["Metropolis", "The General", "Nosferatu"]);
    let new = row(&l, 2, "New episodes");
    assert_eq!((names(new), new.titles[0].1.as_str()), (vec!["The Tidemark".to_string(), "Harbour Lights".into(), "Fog Signal".into()], "season 2, episode 9"));
    assert!(names(row(&l, 1, "Horror")).contains(&"Nosferatu".into()));

    // Kept: the same after a new start, and nobody is asked again.
    let asked = log.lock().unwrap().len();
    let d = Discover::open(&dir, &at);
    assert_eq!(d.shelves("rows").unwrap(), l);
    assert!(d.made(60));
    d.fetch(&c);
    let again: Vec<String> = log.lock().unwrap()[asked..].iter().map(|q| q.lines().next().unwrap().to_string()).collect();
    assert!(again.iter().all(|q| q.contains("wikidata")), "only what failed before: {again:?}");
    for q in log.lock().unwrap().iter() {
        assert!(q.contains("User-Agent: LectusPlay/1.0 (TV app)\r\n"), "{q}");
        assert!(!q.contains("Referer") && !q.contains("Cookie"));
    }

    // Switched off: nothing from outside, but there is still a row for the viewer.
    assert!(d.make(&c, false).is_empty());
    let key = |n: &str| c.list_titles(&Filter { kind: Kind::Movie, ..Default::default() }, 0, 99).0.into_iter().find(|t| t.name == n).unwrap().key;
    let y = d.for_you(&c, "0", &[key("Nosferatu")], Kind::Movie, false, false);
    assert_eq!((y.name.as_str(), y.note.as_str()), ("For you", "Because you watched Nosferatu"));
    assert_eq!(names(&y)[..2], ["Night Harbour".to_string(), "Carnival of Souls".into()], "the same kind first");
    assert!(!names(&y).contains(&"Nosferatu".into()) && !names(&y).contains(&"Hidden Thing".into()));
    assert_eq!(d.for_you(&c, "0", &[], Kind::Movie, false, false).name, "Best rated");
    d.forget("0");
    assert!(d.shelves("you/0/1").is_none());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn marks_and_reviews() {
    let (at, log) = serve(rules());
    let dir = folder("marks");
    let d = Discover::open(&dir, &at);
    let mark = |t: &Told| t.marks.iter().map(|m| format!("{} {}", m.0, m.1)).collect::<Vec<_>>().join(", ");
    assert!(d.marks(Kind::Movie, "Metropolis", 1927).is_empty());
    let t = d.told(Kind::Movie, "Metropolis", 1927);
    assert_eq!(mark(&t), "Rotten Tomatoes 97%", "Wikidata knows better than the text");
    assert_eq!((t.critics.len(), t.plot.as_str()), (1, "A silent film."));
    assert_eq!(t.from, ["Wikidata", "Wikipedia (CC BY-SA)"]);
    assert_eq!(d.marks(Kind::Movie, "Metropolis", 1927), t.marks);
    let n = log.lock().unwrap().len();
    d.told(Kind::Movie, "Metropolis", 1927);
    assert_eq!(log.lock().unwrap().len(), n, "from the file");

    d.set_keys(Keys { tmdb: "K".into(), omdb: "O".into(), trakt: "C".into() });
    let t = d.told(Kind::Movie, "Metropolis", 1927);
    assert_eq!(mark(&t), "Rotten Tomatoes 97%, IMDb 8.3, Metacritic 98, TMDB 82%, Trakt 84%");
    assert_eq!((t.wide.ends_with("/t/p/w1280/wide.jpg"), t.trailer.as_str(), t.director.as_str(), t.cast.len()), (true, "https://www.youtube.com/watch?v=t1", "Fritz Lang", 1));
    assert_eq!(
        t.reviews.iter().map(|r| (r.who.as_str(), r.from.as_str(), r.mark, r.text.as_str(), r.day.as_str())).collect::<Vec<_>>(),
        [("ann", "TMDB", 9, "Great", "2024-01-02"), ("dee", "Trakt", 8, "Better than I remembered, and shorter.", "2024-05-05")]
    );
    // No key in any name of a file or in what they say.
    for f in std::fs::read_dir(&dir).unwrap() {
        assert!(!std::fs::read_to_string(f.unwrap().path()).unwrap().contains("api_key"));
    }
    let c = catalog();
    let key = c.list_titles(&Filter { kind: Kind::Movie, ..Default::default() }, 0, 99).0.into_iter().find(|t| t.name == "Metropolis").unwrap().key;
    let y = d.for_you(&c, "0", &[key], Kind::Movie, true, true);
    assert_eq!(c.find_key(&y.titles[0].0).unwrap().name, "Safety Last!", "what TMDB recommends comes first");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn keys_and_trakt() {
    let (at, log) = serve(rules());
    let dir = folder("trakt");
    let d = Discover::open(&dir, &at);
    assert_eq!(d.check_tmdb("good"), None);
    assert!(d.check_tmdb("bad").unwrap().contains("does not know"));
    assert!(d.check_tmdb(&"long".repeat(20)).is_none());
    assert!(log.lock().unwrap().last().unwrap().contains("Authorization: Bearer long"));
    let c = d.trakt_code("C").unwrap();
    assert_eq!((c.code.as_str(), c.every), ("AB12", 1));
    assert!(d.trakt_try("C", "S", "wait").unwrap().is_none());
    assert_eq!(d.trakt_try("C", "S", "D").unwrap().unwrap().token, "T");
    assert_eq!(d.trakt_renew("C", "S", "R").unwrap().refresh, "R");
    assert!(d.trakt_watch(("C", "T"), "stop", "The Tidemark", 0, Some((1, 2)), 93.44));
    let q = log.lock().unwrap().last().unwrap().clone();
    assert!(q.starts_with("POST /trakt/scrobble/stop") && q.contains("Authorization: Bearer T\r\n"));
    assert!(q.ends_with(r#"{"show":{"title":"The Tidemark"},"episode":{"season":1,"number":2},"progress":93.4}"#), "{q}");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn what_home_shows() {
    let film =
        |id: i32, n: &str, day: &str, wide: &str| format!(r#"{{"id":{id},"title":"{n}","release_date":"{day}","genre_ids":[18],"overview":"Fog.","backdrop_path":{wide},"poster_path":"/p.jpg"}}"#);
    let mut l = vec![
        ("with_runtime", r#"{"results":[{"id":31,"title":"Safety Last!","release_date":"1923-04-01","vote_average":8.1},{"id":32,"title":"Carnival of Souls","release_date":"1962-09-26","vote_average":6.4}]}"#.to_string()),
        ("/tmdb/3/discover/movie?api_key=K&region=CA", format!(r#"{{"results":[{},{},{},{}]}}"#, film(21, "The Long Tide", "2099-03-01", "\"/a.jpg\""), film(22, "Metropolis", "1927-01-10", "\"/b.jpg\""), film(23, "Lamp and Storm", "2099-01-16", "\"/c.jpg\""), film(24, "No Picture", "2099-01-16", "null"))),
        ("/tmdb/3/movie/21", r#"{"release_dates":{"results":[{"iso_3166_1":"US","release_dates":[{"type":3,"release_date":"2099-01-01T00:00:00.000Z"}]},{"iso_3166_1":"CA","release_dates":[{"type":1,"release_date":"2099-01-02T00:00:00.000Z"},{"type":3,"release_date":"2099-02-05T00:00:00.000Z"}]}]},"videos":{"results":[{"site":"YouTube","type":"Trailer","key":"tide"}]}}"#.into()),
    ];
    l.extend(rules());
    let (at, log) = serve(l);
    let (dir, c) = (folder("first"), catalog());
    let d = Discover::open(&dir, &at);
    d.set_keys(Keys { tmdb: "K".into(), ..Default::default() });
    d.set_region("ca");
    d.fetch(&c);
    let name = |k: &String| c.find_key(k).unwrap().name;
    let f = d.make_first(&c, true, &|k| Some((format!("wide {k}"), String::new())));
    assert_eq!(f.top.iter().map(name).collect::<Vec<_>>(), ["Metropolis", "The General", "Nosferatu"]);
    assert_eq!(f.short.iter().map(name).collect::<Vec<_>>(), ["Safety Last!"], "rated 7 or more");
    let soon: Vec<_> = f.soon.iter().map(|s| (s.id, s.name.as_str(), s.date.as_str(), s.genre.as_str(), s.trailer.as_str())).collect();
    assert_eq!(
        soon,
        [(23, "Lamp and Storm", "2099-01-16", "Drama", ""), (21, "The Long Tide", "2099-02-05", "Drama", "https://www.youtube.com/watch?v=tide")],
        "the day in Canada, and nothing that is there already"
    );
    assert!(f.latest.is_empty(), "no pictures in this list: {:?}", f.latest);
    let n = log.lock().unwrap().len();
    assert_eq!(Discover::open(&dir, &at).first().unwrap(), f);
    assert!(d.first_made(60) && log.lock().unwrap().len() == n);

    // Without a key nothing is said, and nothing of it stands there.
    let e = Discover::open(folder("first-none"), &at);
    assert!(e.make_first(&c, true, &|_| None).soon.is_empty());
    assert_eq!(e.make_first(&c, false, &|_| None), First::default());

    let there = arrived(&c, &[("Night Harbour".into(), 2026), ("Night Harbour".into(), 1999), ("Hidden Thing".into(), 2025)]);
    assert_eq!(there.iter().map(|k| k.as_ref().map(name)).collect::<Vec<_>>(), [Some("Night Harbour".into()), None, None]);

    let p = |t: &str, start: i64, minutes: i64| (0, Programme { channel: "x".into(), start: start * 60_000, stop: (start + minutes) * 60_000, title: t.into(), text: None });
    let on = [p("Metropolis", 50, 150), p("Nosferatu (1922)", 20, 95), p("Nosferatu", 0, 30), p("Metropolis", 10, 150), p("Evening News", 5, 90)];
    assert_eq!(films_on(&c, &on).into_iter().map(|(i, k)| (i, name(&k))).collect::<Vec<_>>(), [(3, "Metropolis".into()), (1, "Nosferatu".into())]);
    let _ = std::fs::remove_dir_all(dir);
}

/// The places themselves, to see that they still answer as they did: cargo test --test discover -- --ignored --nocapture
#[test]
#[ignore]
fn real_places() {
    let dir = folder("real");
    let (d, c) = (Discover::open(&dir, ""), catalog());
    let began = std::time::Instant::now();
    println!("fetched: {} in {:?}", d.fetch(&c), began.elapsed());
    println!("{:?}", d.make(&c, true));
    println!("{:?}", d.told(Kind::Movie, "Metropolis", 1927));
    println!("{:?}", d.make_first(&c, true, &|_| None));
    for f in std::fs::read_dir(&dir).unwrap().flatten() {
        let s = std::fs::read_to_string(f.path()).unwrap();
        println!("{} {} bytes: {}", s.lines().next().unwrap(), s.len(), s.lines().nth(1).unwrap_or("").chars().take(160).collect::<String>());
    }
}
