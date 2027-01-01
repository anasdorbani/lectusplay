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
                // "!429 1": and come back in a second.
                let more = said.and_then(|r| r.1.strip_prefix("!429 ")).map_or(String::new(), |n| format!("Retry-After: {n}\r\n"));
                let _ = write!(s, "HTTP/1.1 {code} X\r\n{more}Content-Length: {}\r\n\r\n{t}", t.len());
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
        ("/tmdb/3/list/55", r#"{"name":"Cities","items":[{"media_type":"movie","title":"Metropolis","release_date":"1927-02-06"},{"media_type":"tv","name":"The Tidemark","first_air_date":""}]}"#.into()),
        ("/tmdb/", r#"{"results":[]}"#.into()),
        ("/omdb/", r#"{"Ratings":[{"Source":"Internet Movie Database","Value":"8.3/10"},{"Source":"Metacritic","Value":"98/100"}]}"#.into()),
        ("/trakt/oauth/device/code", r#"{"device_code":"D","user_code":"AB12","verification_url":"https://trakt.tv/activate","interval":1,"expires_in":600}"#.into()),
        (r#""code":"wait""#, "!400".into()),
        ("/trakt/oauth/", r#"{"access_token":"T","refresh_token":"R","expires_in":100}"#.into()),
        ("/trakt/scrobble/", "{}".into()),
        ("/comments/", r#"[{"comment":"Better than I remembered, and shorter.","created_at":"2024-05-05T00:00:00Z","user":{"username":"dee"},"user_stats":{"rating":8}},{"comment":"The butler did it, the butler did it.","spoiler":true}]"#.into()),
        ("/trakt/users/me/lists?", r#"[{"name":"Rainy days","ids":{"slug":"rainy-days"},"item_count":4}]"#.into()),
        ("/trakt/users/likes/lists", r#"[{"type":"list","list":{"name":"Silent","item_count":9,"ids":{"slug":"silent"},"user":{"ids":{"slug":"dee"}}}}]"#.into()),
        ("/trakt/users/dee/lists/silent/items", r#"[{"type":"movie","movie":{"title":"The General","year":1926}},{"type":"person","person":{"name":"Nobody"}},{"type":"episode","episode":{"number":1},"show":{"title":"Fog Signal","year":2020}},{"type":"movie","movie":{"title":"Nosferatu","year":1922,"ids":{"tmdb":5}}},{"type":"movie","movie":{"title":"Nobody Has This","year":1950}}]"#.into()),
        ("/trakt/users/dee/lists/silent", r#"{"name":"Silent"}"#.into()),
        ("/trakt/users/dee/lists/", "!404".into()),
        ("/trakt/sync/watchlist?page=1", format!("[{}]", vec![r#"{"movie":{"title":"Metropolis","year":1927}}"#; 250].join(","))),
        ("/trakt/sync/watchlist?page=2", "[]".into()),
        ("/trakt/sync/watched/movies", r#"[{"plays":2,"last_watched_at":"2026-05-01T20:00:00.000Z","movie":{"title":"Nosferatu","year":1922}},{"movie":{"title":"Nobody Has This","year":1950}}]"#.into()),
        ("/trakt/sync/watched/shows", r#"[{"last_watched_at":"2026-06-01T20:00:00.000Z","show":{"title":"The Tidemark"},"seasons":[{"number":0,"episodes":[{"number":1}]},{"number":1,"episodes":[{"number":1},{"number":2}]}]}]"#.into()),
        ("/trakt/sync/ratings", "{}".into()),
        ("/mdblist/user?apikey=bad", "!403".into()),
        ("/mdblist/user?", "{}".into()),
        ("/mdblist/lists/user?", r#"[{"id":31,"name":"Old and good","slug":"old","items":3}]"#.into()),
        ("/mdblist/lists/liked", r#"{"lists":[{"id":31,"name":"Old and good"},{"id":32,"name":"Liked","items":1}]}"#.into()),
        ("/mdblist/lists/31/items", r#"{"movies":[{"title":"Nosferatu","release_year":1922,"rank":3,"mediatype":"movie"},{"title":"Metropolis","release_year":1927,"rank":1,"mediatype":"movie"}],"shows":[{"title":"Harbour Lights","rank":2,"mediatype":"show"}]}"#.into()),
        ("/mdbpage/lists/dee/top-films/json", r#"[{"title":"Metropolis","release_year":1927,"rank":1,"mediatype":"movie"}]"#.into()),
        ("/mdblist/scrobble/start", "{}".into()),
        ("/mdblist/sync/ratings", "{}".into()),
        ("/simkl/oauth2/device", r#"{"device_code":"SD","user_code":"QRST","verification_uri":"https://simkl.com/pin","expires_in":900,"interval":1}"#.into()),
        ("device_code=later", r#"{"error":"authorization_pending"}"#.into()),
        ("/simkl/oauth2/token", r#"{"access_token":"ST","refresh_token":"SR","expires_in":604800}"#.into()),
        ("/simkl/sync/activities", "{}".into()),
        ("/simkl/sync/all-items/movies/plantowatch", r#"{"movies":[{"status":"plantowatch","movie":{"title":"The General","year":1926}}]}"#.into()),
        ("/simkl/sync/all-items/movies/completed", r#"{"movies":[{"last_watched_at":"2026-01-02T00:00:00Z","movie":{"title":"Metropolis","year":1927}}]}"#.into()),
        ("/simkl/sync/all-items/shows/plantowatch", r#"{"shows":[{"show":{"title":"Fog Signal"}}]}"#.into()),
        ("/simkl/sync/all-items/shows?extended=full", r#"{"shows":[{"show":{"title":"Fog Signal"},"seasons":[{"number":1,"episodes":[{"number":1}]}]}]}"#.into()),
        ("/simkl/sync/all-items/anime", "null".into()),
        ("/simkl/scrobble/stop", "!409".into()),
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

fn login(from: &str) -> OtherLogin {
    OtherLogin { from: from.into(), id: "C".into(), token: "T".into() }
}

#[test]
fn lists_of_ones_own() {
    let (at, log) = serve(rules());
    let (dir, c) = (folder("own"), catalog());
    let d = Discover::open(&dir, &at);
    d.set_keys(Keys { tmdb: "K".into(), ..Default::default() });
    let all: Vec<OtherLogin> = ["trakt", "mdblist", "simkl"].map(login).into();
    let names = |l: &[OwnList]| l.iter().map(|l| format!("{} {}", l.id, l.name)).collect::<Vec<_>>();
    assert_eq!(names(&d.lists_at(&all[0]).unwrap()), ["watchlist Watchlist", "recommended Recommended", "me/rainy-days Rainy days", "dee/silent Silent"]);
    assert_eq!(names(&d.lists_at(&all[1]).unwrap()), ["watchlist Watchlist", "31 Old and good", "32 Liked"]);
    assert_eq!(names(&d.lists_at(&all[2]).unwrap())[0], "plantowatch Plan to watch");

    let of = |from: &str, id: &str| OwnList { from: from.into(), id: id.into(), name: "Mine".into(), count: 0 };
    let row = |l: &OwnList, fetch: bool| d.own_row(&c, &all, "7", l, fetch).map(|s| (s.note, s.titles.iter().map(|t| c.find_key(&t.0).unwrap().name).collect::<Vec<_>>()));
    let silent = of("trakt", "dee/silent");
    assert_eq!(row(&silent, false).unwrap().1.len(), 0, "nothing before it was asked for");
    assert_eq!(row(&silent, true).unwrap(), ("Trakt".to_string(), vec!["The General".to_string(), "Fog Signal".into(), "Nosferatu".into()]), "in its order, only what is there");
    let n = log.lock().unwrap().len();
    assert_eq!(row(&silent, false).unwrap().1.len(), 3);
    row(&silent, true).unwrap();
    assert_eq!(log.lock().unwrap().len(), n, "kept for some hours");
    assert_eq!(row(&of("trakt", "watchlist"), true).unwrap().1, ["Metropolis"], "each once, over all pages");
    assert_eq!(row(&of("mdblist", "31"), true).unwrap().1, ["Metropolis", "Harbour Lights", "Nosferatu"], "by its rank");
    assert_eq!(row(&of("simkl", "plantowatch"), true).unwrap().1, ["The General", "Fog Signal"]);
    assert_eq!(row(&of("tmdb", "55"), true).unwrap().1, ["Metropolis", "The Tidemark"]);
    assert_eq!(row(&of("trakt", "dee/private"), true).unwrap_err(), "Trakt does not have this list, or it is private.");

    // By an address, also without an account.
    let by = |with: &[OtherLogin], s: &str| d.list_of_link(with, s).map(|l| format!("{} {} {} {}", l.from, l.id, l.name, l.count));
    assert_eq!(by(&all, "https://trakt.tv/users/dee/lists/silent?sort=rank").unwrap(), "trakt dee/silent Silent 4");
    assert_eq!(by(&[], "mdblist.com/lists/dee/top-films").unwrap(), "mdblist dee/top-films Top films 1");
    assert_eq!(by(&[], "https://www.themoviedb.org/list/55-cities").unwrap(), "tmdb 55 Cities 2");
    assert!(by(&[], "https://trakt.tv/users/dee/lists/silent").unwrap_err().contains("client ID"));
    assert!(by(&all, "https://example.com/list/1").unwrap_err().contains("not the address"));

    // What was seen there.
    let seen = |i: usize| d.seen_there(&c, &all[i]).unwrap().into_iter().map(|s| (c.find_key(&s.key).unwrap().name, s.when.get(..10).unwrap_or("").to_string(), s.episodes)).collect::<Vec<_>>();
    assert_eq!(seen(0), [("Nosferatu".to_string(), "2026-05-01".to_string(), vec![]), ("The Tidemark".into(), "2026-06-01".into(), vec![(1, 1), (1, 2)])]);
    assert_eq!(seen(2), [("Metropolis".to_string(), "2026-01-02".to_string(), vec![]), ("Fog Signal".into(), "".into(), vec![(1, 1)])]);

    // What one thinks of it, and what plays.
    let last = || log.lock().unwrap().last().unwrap().clone();
    assert!(d.rate(&all[0], Kind::Movie, "Metropolis", 1927, 8));
    assert!(last().ends_with(r#"{"movies":[{"title":"Metropolis","year":1927,"ids":{"imdb":"tt0017136"},"rating":8}]}"#), "{}", last());
    assert!(d.rate(&all[1], Kind::Movie, "Metropolis", 1927, 0));
    assert!(last().starts_with("POST /mdblist/sync/ratings/remove?apikey=T ") && !last().contains("rating\":") && !last().contains("Authorization"));
    assert!(d.watch(&all[1], "start", "Metropolis", 1927, None, 3.0));
    assert!(last().ends_with(r#"{"movie":{"title":"Metropolis","year":1927,"ids":{"imdb":"tt0017136"}},"progress":3.0}"#), "{}", last());
    assert!(d.watch(&all[2], "stop", "Fog Signal", 0, Some((1, 1)), 95.0), "known already is fine");
    assert!(last().starts_with("POST /simkl/scrobble/stop?client_id=C&app-name=lectusplay&app-version=1.0 ") && last().contains("Authorization: Bearer T\r\n"));

    let p = d.simkl_code("C").unwrap();
    assert_eq!((p.code.as_str(), p.address.as_str()), ("QRST", "https://simkl.com/pin"));
    assert!(d.simkl_try("C", "later").unwrap().is_none());
    assert_eq!(d.simkl_try("C", &p.device).unwrap().unwrap().token, "ST");
    assert_eq!(d.simkl_renew("C", "SR").unwrap().refresh, "SR");
    assert_eq!(d.check_mdblist("good"), None);
    assert!(d.check_mdblist("bad").unwrap().contains("does not know"));
    for f in std::fs::read_dir(&dir).unwrap() {
        let s = std::fs::read_to_string(f.unwrap().path()).unwrap();
        assert!(!s.contains("apikey") && !s.contains("client_id"));
    }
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
    assert!(d.watch(&login("trakt"), "stop", "The Tidemark", 0, Some((1, 2)), 93.44));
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

/// Fog Signal of 1931: two seasons, the second still going on. TMDB counts episodes 2 and 3 the other way round.
fn deep_rules() -> Vec<(&'static str, String)> {
    let e = "http://www.wikidata.org/entity/";
    let rows = |l: &[&[(&str, &str)]]| {
        let row = |r: &&[(&str, &str)]| format!("{{{}}}", r.iter().map(|(k, v)| format!(r#""{k}":{{"value":"{}"}}"#, v.replace("Q:", e))).collect::<Vec<_>>().join(","));
        format!(r#"{{"results":{{"bindings":[{}]}}}}"#, l.iter().map(row).collect::<Vec<_>>().join(","))
    };
    let episodes = r#"[{"id":1,"season":1,"number":1,"name":"First Light","airdate":"1931-04-02","runtime":30,"rating":{"average":8.1},"image":{"original":"https://p.test/e1.jpg"},"summary":"<p>The lamp is lit.</p>",
        "_embedded":{"guestcast":[{"person":{"name":"Eve Guest","image":{"original":"https://p.test/eve.jpg"}},"character":{"name":"A Sailor"}},{"person":null}],"guestcrew":[{"guestCrewType":"Director","person":{"name":"Finn Lens"}},{"guestCrewType":"Writer","person":{"name":"Cora Ink"}}]}},
        {"id":2,"season":1,"number":2,"name":"Rocks","airdate":"1931-04-09","rating":{"average":7.0}},
        {"id":3,"season":1,"number":3,"name":"Another Order","airdate":"1931-04-16","rating":{"average":null},"image":null,"summary":null},
        {"id":4,"season":1,"number":null,"name":"How it was made","rating":{"average":9.9}}]"#;
    let work = |q: &'static str, name: &'static str, j: &'static str, n: &'static str, d: &'static str, is: &'static str, part: &'static str| {
        [("w", q), ("wLabel", name), ("j", j), ("n", n), ("d", d), ("isLabel", is), ("part", part)]
    };
    vec![
        ("/tvmaze/search/shows", r#"[{"show":{"id":6,"name":"Fog Signal","premiered":"1985-01-01"}},{"show":{"id":5,"name":"Fog Signal","premiered":"1931-04-02"}}]"#.into()),
        ("/tvmaze/shows/5/episodes", episodes.into()),
        ("/tvmaze/shows/5?", r#"{"id":5,"name":"Fog Signal","status":"Running","network":{"name":"Harbour TV"},"webChannel":null,"externals":{"imdb":"tt0000005"},"_embedded":{"seasons":[{"id":51,"number":1,"name":"","premiereDate":"1931-04-02","endDate":"1931-06-01","image":{"original":"https://p.test/s1.jpg"},"summary":"<p>A keeper waits.</p>"},{"id":52,"number":2,"name":"Storm","premiereDate":"1932-04-02","endDate":null}],
            "nextepisode":{"season":2,"number":3,"name":"High Water","airdate":"2099-01-02"},"cast":[{"person":{"name":"Ann Pilot","birthday":"1901-02-03"}}]}}"#.into()),
        ("/tvmaze/seasons/51/episodes", episodes.into()),
        ("/tvmaze/seasons/52/episodes", r#"[{"season":2,"number":1,"name":"Gale","airdate":"1932-04-02","rating":{"average":6.5}}]"#.into()),
        ("/tmdb/3/find/tt0000005", r#"{"tv_results":[{"id":77}]}"#.into()),
        ("/tmdb/3/tv/77/season/1/episode/1/images", r#"{"stills":[{"file_path":"/a.jpg"},{"file_path":"/b.jpg"},{"file_path":null}]}"#.into()),
        ("/tmdb/3/tv/77/season/1?", r#"{"name":"Season 1","overview":"Other words.","poster_path":"/p.jpg","vote_average":7.5,"episodes":[
            {"episode_number":1,"name":"First light","air_date":"1931-04-02","vote_average":8.4,"vote_count":20,"still_path":"/a.jpg","guest_stars":[{"name":"Eve Guest","character":"Sailor"},{"name":"Max Extra","character":"Cook","profile_path":"/m.jpg"}],"crew":[{"job":"Director","name":"Finn Lens"}]},
            {"episode_number":2,"name":"Another Order","air_date":"1931-04-16","vote_average":6.0,"vote_count":4},
            {"episode_number":3,"name":"Rocks","air_date":"1931-04-09","vote_average":5.0,"vote_count":0,"episode_type":"finale"}]}"#.into()),
        ("/tmdb/3/tv/77?", r#"{"seasons":[{"season_number":0,"name":"Specials","vote_average":9.0},{"season_number":1,"name":"Season 1","vote_average":7.5}]}"#.into()),
        ("&Season=1&", r#"{"Episodes":[{"Title":"First Light","Released":"1931-04-02","Episode":"1","imdbRating":"8.8"},{"Title":"Rocks","Released":"1931-04-09","Episode":"2","imdbRating":"N/A"}]}"#.into()),
        ("/trakt/shows/tt0000005/seasons/1/episodes/1/comments", r#"[{"comment":"A quiet start that I liked a lot.","user":{"username":"dee"},"user_stats":{"rating":8}},{"comment":"The keeper did it, the keeper did it.","spoiler":true},{"comment":"Well played by everybody. [spoiler]The keeper did it.[/spoiler]"}]"#.into()),
        ("/trakt/shows/tt0000005/seasons/1?", r#"[{"number":1,"title":"First Light","first_aired":"1931-04-03T01:00:00.000Z","rating":7.93,"votes":50},{"number":3,"title":"Another Order","rating":7.0,"votes":9,"episode_type":"season_finale"}]"#.into()),
        ("/trakt/shows/tt0000005/seasons?", r#"[{"number":1,"rating":8.12,"votes":70},{"number":2,"rating":0,"votes":0}]"#.into()),
        // Wikidata, by a word that only this question has.
        ("P1545", rows(&[&[("n", "1"), ("v", "91%"), ("b", "Q:Q105584"), ("d", "2024")], &[("n", "1"), ("v", "100"), ("b", "Q:Q150248")], &[("n", "x"), ("v", "5%"), ("b", "Q:Q105584")]])),
        ("P915", rows(&[
            &[("k", "language"), ("vLabel", "English")], &[("k", "country"), ("vLabel", "Canada")], &[("k", "place"), ("vLabel", "Halifax")], &[("k", "place"), ("vLabel", "Halifax")], &[("k", "after"), ("vLabel", "Q123")],
            &[("k", "music"), ("vLabel", "Thea Note")], &[("k", "company"), ("vLabel", "Radio Tower")], &[("k", "budget"), ("a", "8000"), ("c", "USD"), ("uLabel", "United States dollar")],
            &[("k", "income"), ("a", "21000.5"), ("uLabel", "old crown"), ("pl", "Q:Q13780930"), ("plLabel", "worldwide")], &[("k", "income"), ("a", "many")],
        ])),
        ("P2453", rows(&[
            &[("k", "named"), ("vLabel", "Golden Lamp"), ("t", "1932-01-01T00:00:00Z")], &[("k", "won"), ("vLabel", "Golden Lamp"), ("t", "1932-01-01T00:00:00Z")],
            &[("k", "won"), ("vLabel", "Best Keeper"), ("t", "1933-01-01T00:00:00Z"), ("wLabel", "Ann Pilot")], &[("k", "named"), ("vLabel", "Silver Lamp")], &[("k", "won"), ("vLabel", "Q77")],
        ])),
        ("Q10800557", rows(&[&[("p", "Q:Q31"), ("b", "1950-01-01T00:00:00Z")], &[("p", "Q:Q30"), ("b", "1901-02-03T00:00:00Z")]])),
        ("P569", rows(&[
            &[("k", "born"), ("v", "1901-02-03T00:00:00Z"), ("x", "11")], &[("k", "died"), ("v", "1980-01-01T00:00:00Z"), ("x", "9")], &[("k", "bornin"), ("vLabel", "Halifax")], &[("k", "job"), ("vLabel", "actor")],
            &[("k", "picture"), ("v", "http://commons.wikimedia.org/wiki/Special:FilePath/Ann%20Pilot.jpg")], &[("k", "page"), ("v", "Ann Pilot")], &[("k", "name"), ("v", "Ann Pilot")],
            &[("k", "won"), ("vLabel", "Best Keeper"), ("t", "1933-01-01T00:00:00Z"), ("wLabel", "Fog Signal")],
        ])),
        ("P4633", rows(&[
            &work("Q:Q1", "Metropolis", "x/P161", "68", "1930-11-18T00:00:00Z", "film", "Maria"), &work("Q:Q1", "Metropolis", "x/P161", "68", "1927-01-10T00:00:00Z", "silent film", ""), &work("Q:Q1", "Metropolis", "x/P57", "68", "", "film", ""),
            &work("Q:Q5", "Fog Signal", "x/P161", "6", "1931-04-02T00:00:00Z", "television series", ""), &work("Q:Q6", "A Play", "x/P161", "99", "", "play", ""), &work("Q:Q7", "First Light", "x/P161", "2", "", "television series episode", ""),
        ])),
        ("altLabel", rows(&[&[("p", "Q:Q19504"), ("l", "Fritz Lang")], &[("p", "Q:Q30"), ("l", "Brigitte Helm")], &[("p", "Q:Q30"), ("l", "B. Helm")]])),
        ("titles=File:Ann%20Pilot.jpg", r#"{"query":{"pages":[{"imageinfo":[{"thumburl":"https://p.test/ann.jpg?utm_source=x","extmetadata":{"Artist":{"value":"<a href='x'>A. Maker</a>"},"LicenseShortName":{"value":"CC BY-SA 4.0"}}}]}]}}"#.into()),
        ("exintro=1", r#"{"query":{"pages":[{"extract":"Ann Pilot was an actor.\nShe kept lamps."}]}}"#.into()),
    ]
}
fn said(l: &[Mark]) -> String {
    l.iter().map(|m| format!("{} {}{}", m.from, m.mark, if m.votes > 0 { format!(" ({})", m.votes) } else { String::new() })).collect::<Vec<_>>().join(", ")
}
fn with(first: Vec<(&'static str, String)>) -> Vec<(&'static str, String)> {
    first.into_iter().chain(deep_rules()).chain(rules()).collect()
}

#[test]
fn seasons_and_episodes_without_a_key() {
    let (at, log) = serve(with(vec![]));
    let dir = folder("season");
    let d = Discover::open(&dir, &at);
    let s = d.season("Fog Signal", 1931, 1);
    assert_eq!((s.number, s.about.as_str(), s.picture.as_str(), s.date.as_str(), s.ended.as_str()), (1, "A keeper waits.", "https://p.test/s1.jpg", "1931-04-02", "1931-06-01"));
    assert_eq!(said(&s.marks), "Rotten Tomatoes 91%, Mean of 2 episodes at TVmaze 7.6", "the 100 without a scale is not taken");
    assert_eq!(s.episodes.iter().map(|e| (e.number, said(&e.marks))).collect::<Vec<_>>(), [(1, "TVmaze 8.1".into()), (2, "TVmaze 7.0".into()), (3, String::new())], "no special, and nothing made up");
    assert_eq!((s.episodes[0].marks[0].value, s.episodes[0].marks[0].of), (8.1, 10.0));
    assert_eq!(s.episodes.iter().map(|e| e.finale.as_str()).collect::<Vec<_>>(), ["", "", "season"]);
    assert_eq!(s.from, ["TVmaze (CC BY-SA)", "Wikidata"]);
    let e = d.episode("Fog Signal", 1931, 1, 1).unwrap();
    assert_eq!((e.name.as_str(), e.about.as_str(), e.minutes, e.still.as_str(), e.stills.len()), ("First Light", "The lamp is lit.", 30, "https://p.test/e1.jpg", 1));
    assert_eq!((e.director.join(","), e.writer.join(","), e.reviews.len()), ("Finn Lens".into(), "Cora Ink".into(), 0));
    assert_eq!(e.guests, [Played { name: "Eve Guest".into(), part: "A Sailor".into(), picture: "https://p.test/eve.jpg".into() }]);
    assert!(d.episode("Fog Signal", 1931, 1, 9).is_none() && d.episode("Fog Signal", 1950, 1, 1).is_none(), "another number, another show");
    // Nobody told this one: nothing of the show stands in its place, neither its story nor its picture nor its people.
    let e = d.episode("Fog Signal", 1931, 1, 3).unwrap();
    assert_eq!((e.name.as_str(), e.about.as_str(), e.still.as_str(), e.stills.len(), e.guests.len()), ("Another Order", "", "", 0, 0));
    assert_eq!(d.season("Fog Signal", 1931, 2).episodes[0].finale, "", "it goes on");
    let l = d.seasons("Fog Signal", 1931);
    assert_eq!(
        l.iter().map(|s| (s.number, s.name.as_str(), said(&s.marks))).collect::<Vec<_>>(),
        [(1, "", "Rotten Tomatoes 91%, Mean of 2 episodes at TVmaze 7.6".into()), (2, "Storm", String::new())]
    );
    let count = |w: &str| log.lock().unwrap().iter().filter(|q| q.contains(w)).count();
    assert_eq!((count("/tvmaze/seasons/51/"), count("/tvmaze/seasons/52/"), count("/trakt/"), count("/tmdb/"), count("/omdb/")), (1, 1, 0, 0, 0), "one question for a season");

    // Two days later: only what goes on is asked again. After forty all of it.
    let later = |days: u64| {
        for f in std::fs::read_dir(&dir).unwrap().flatten() {
            std::fs::File::options().write(true).open(f.path()).unwrap().set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(days * 86400)).unwrap();
        }
        (d.season("Fog Signal", 1931, 1), d.season("Fog Signal", 1931, 2))
    };
    assert_eq!(later(2).0, s);
    assert_eq!((count("/tvmaze/seasons/51/"), count("/tvmaze/seasons/52/")), (1, 2));
    later(40);
    assert_eq!((count("/tvmaze/seasons/51/"), count("/tvmaze/seasons/52/")), (2, 3));
    for q in log.lock().unwrap().iter() {
        assert!(q.contains("User-Agent: LectusPlay/1.0 (TV app)\r\n") && !q.contains("Referer") && !q.contains("Cookie"), "{q}");
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn seasons_and_episodes_with_keys() {
    let (at, log) = serve(with(vec![]));
    let dir = folder("season-keys");
    let d = Discover::open(&dir, &at);
    d.set_keys(Keys { tmdb: "K".into(), omdb: "O".into(), trakt: "C".into() });
    let s = d.season("Fog Signal", 1931, 1);
    assert_eq!(said(&s.marks), "Rotten Tomatoes 91%, TMDB 75%, Trakt 81% (70), Mean of 2 episodes at TVmaze 7.6");
    assert_eq!(
        s.episodes.iter().map(|e| (e.name.as_str(), said(&e.marks))).collect::<Vec<_>>(),
        [("First Light", "IMDb 8.8, TMDB 84% (20), TVmaze 8.1, Trakt 79% (50)".into()), ("Rocks", "TVmaze 7.0".into()), ("Another Order", "TMDB 60% (4), Trakt 70% (9)".into())],
        "each mark at its own episode, however it is counted there, and none that nobody voted for"
    );
    let e = d.episode("Fog Signal", 1931, 1, 1).unwrap();
    assert_eq!(e.guests.iter().map(|g| (g.name.as_str(), g.part.as_str())).collect::<Vec<_>>(), [("Eve Guest", "A Sailor"), ("Max Extra", "Cook")]);
    assert_eq!(e.reviews.iter().map(|r| r.text.as_str()).collect::<Vec<_>>(), ["A quiet start that I liked a lot.", "Well played by everybody."]);
    assert!(e.stills.len() == 3 && e.stills[1].ends_with("/t/p/original/a.jpg"), "{:?}", e.stills);
    assert_eq!(e.from, ["TVmaze (CC BY-SA)", "TMDB", "Trakt", "OMDb (CC BY-NC)"]);
    let count = |w: &str| log.lock().unwrap().iter().filter(|q| q.contains(w)).count();
    assert_eq!((count("/omdb/"), count("/tmdb/3/tv/77/season/1?"), count("/trakt/shows/tt0000005/seasons/1?")), (1, 1, 1));
    for f in std::fs::read_dir(&dir).unwrap() {
        let s = std::fs::read_to_string(f.unwrap().path()).unwrap();
        assert!(!s.contains("api_key") && !s.contains("apikey"));
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn people_and_more() {
    let (at, _) = serve(with(vec![]));
    let dir = folder("people");
    let d = Discover::open(&dir, &at);
    // Named in the film itself.
    let p = d.person("Brigitte Helm", Kind::Movie, "Metropolis", 1927).unwrap();
    assert!(p.sure);
    // Two of this name: the one with the day of birth that TVmaze has for this show.
    let p = d.person("Ann Pilot", Kind::Series, "Fog Signal", 1931).unwrap();
    assert!(p.sure);
    assert_eq!((p.born.as_str(), p.born_in.as_str(), p.died.as_str(), p.about.as_str()), ("1901-02-03", "Halifax", "1980", "Ann Pilot was an actor.\n\nShe kept lamps."));
    assert_eq!((p.picture.as_str(), p.credit.as_str()), ("https://p.test/ann.jpg", "A. Maker, CC BY-SA 4.0, Wikimedia Commons"));
    assert_eq!(p.awards, [Award { name: "Best Keeper".into(), year: 1933, won: true, of: "Fog Signal".into() }]);
    let works = |p: &PersonTold| p.works.iter().map(|w| format!("{} {} {} {}: {}", w.name, w.year, w.part, w.jobs.join("+"), said(&w.marks))).collect::<Vec<_>>();
    assert_eq!(works(&p), ["Metropolis 1927 Maria Actor+Director: ", "Fog Signal 1931  Actor: "]);
    assert_eq!(p.from, ["Wikidata", "Wikipedia (CC BY-SA)", "Wikimedia Commons"]);
    // Marks that are there already are shown, and none is asked for.
    d.told(Kind::Movie, "Metropolis", 1927);
    assert_eq!(works(&d.person("Ann Pilot", Kind::Series, "Fog Signal", 1931).unwrap())[0], "Metropolis 1927 Maria Actor+Director: Rotten Tomatoes 97%");
    // Two of this name, and nothing that says which.
    assert!(d.person("Ann Pilot", Kind::Movie, "Metropolis", 1927).is_none());

    let m = d.more(Kind::Series, "Fog Signal", 1931);
    assert_eq!(
        (m.languages.join(","), m.countries.join(","), m.places.join(","), m.after.len(), m.music.join(","), m.companies.join(",")),
        ("English".into(), "Canada".into(), "Halifax".into(), 0, "Thea Note".into(), "Radio Tower".into())
    );
    assert_eq!(m.budget, [Money { amount: 8000, currency: "USD".into(), place: "".into() }]);
    assert_eq!(m.income, [Money { amount: 21000, currency: "old crown".into(), place: "worldwide".into() }]);
    assert_eq!(
        m.awards.iter().map(|a| (a.name.as_str(), a.year, a.won, a.of.as_str())).collect::<Vec<_>>(),
        [("Best Keeper", 1933, true, "Ann Pilot"), ("Golden Lamp", 1932, true, ""), ("Silver Lamp", 0, false, "")]
    );
    assert_eq!(m.on, "Harbour TV");
    assert_eq!((m.state.as_str(), m.next), ("Running", Some(NextEpisode { season: 2, number: 3, name: "High Water".into(), date: "2099-01-02".into() })));
    assert_eq!(m.from, ["TVmaze (CC BY-SA)", "Wikidata"]);
    let m = d.more(Kind::Movie, "Metropolis", 1927);
    assert!(m.state.is_empty() && m.next.is_none() && m.awards.len() == 3);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn strange_and_silent_places() {
    // Whatever comes, nothing breaks.
    for t in [
        "[]",
        "{}",
        "null",
        "5",
        "\"x\"",
        "{",
        "[null,[],{\"number\":\"x\"}]",
        r#"{"id":5,"_embedded":[1],"seasons":{},"episodes":[{"episode_number":-1},{"episode_number":2147483647}],"results":{"bindings":[{},5]},"query":{"pages":[{}]}}"#,
    ] {
        let (at, _) = serve(vec![("GET", t.to_string())]);
        let dir = folder("strange");
        let d = Discover::open(&dir, &at);
        d.set_keys(Keys { tmdb: "K".into(), omdb: "O".into(), trakt: "C".into() });
        d.season("Fog Signal", 1931, i32::MAX);
        d.seasons("\"\\ é", i32::MIN / 2);
        d.episode("Fog Signal", 0, 1, 1);
        assert!(d.person("Ann \"Pilot\\", Kind::Movie, "Metropolis", 1927).is_none());
        d.more(Kind::Series, "", 0);
        let _ = std::fs::remove_dir_all(dir);
    }
    // Too much: left alone as long as it says, and asked again when that is short.
    for (said, asked) in [("!429", 1), ("!429 600", 1), ("!429 1", 2)] {
        let (at, log) = serve(with(vec![("generator=search", said.into())]));
        let dir = folder("too-much");
        let d = Discover::open(&dir, &at);
        for _ in 0..3 {
            assert!(d.person("Brigitte Helm", Kind::Movie, "Metropolis", 1927).is_none());
            if said == "!429 1" {
                break;
            }
        }
        assert_eq!(log.lock().unwrap().iter().filter(|q| q.contains("/wiki/")).count(), asked, "{said}");
        assert_eq!(d.season("Fog Signal", 1931, 1).episodes.len(), 3, "the others are still asked");
        let _ = std::fs::remove_dir_all(dir);
    }
    // Without internet: who cannot be reached or says nothing is left alone for a while, and nobody waits for it again and again.
    let gone = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
    let dir = folder("away");
    let d = Discover::open(&dir, &format!("http://{gone}"));
    let one = std::time::Instant::now();
    for _ in 0..20 {
        assert!(d.person("Brigitte Helm", Kind::Movie, "Metropolis", 1927).is_none());
        assert!(d.told(Kind::Movie, "Metropolis", 1927).marks.is_empty());
    }
    assert!(one.elapsed().as_secs() < 5, "{:?}", one.elapsed());
    let _ = std::fs::remove_dir_all(dir);
    // Too busy is not "nobody knows it": it is not kept, and asked again.
    let dir = folder("busy");
    let (at, _) = serve(with(vec![("generator=search", r#"{"error":{"code":"cirrussearch-too-busy-error"}}"#.into())]));
    assert!(Discover::open(&dir, &at).person("Brigitte Helm", Kind::Movie, "Metropolis", 1927).is_none());
    let (at, _) = serve(with(vec![]));
    assert!(Discover::open(&dir, &at).person("Brigitte Helm", Kind::Movie, "Metropolis", 1927).is_some());
    let _ = std::fs::remove_dir_all(dir);
}

/// How much there is without any key, asked slowly: cargo test --test discover -- --ignored --nocapture how_much
#[test]
#[ignore]
fn how_much_there_is() {
    let dir = folder("how-much");
    let d = Discover::open(&dir, "");
    let rest = |s| std::thread::sleep(std::time::Duration::from_secs(s));
    let shows = [
        ("Breaking Bad", 2008),
        ("The Sopranos", 1999),
        ("The Wire", 2002),
        ("Friends", 1994),
        ("Doctor Who", 2005),
        ("Stranger Things", 2016),
        ("The Crown", 2016),
        ("Dark", 2017),
        ("Seinfeld", 1989),
        ("The Twilight Zone", 1959),
    ];
    for (n, y) in shows {
        let l = d.seasons(n, y);
        rest(2);
        let s = d.season(n, y, 1);
        rest(2);
        let marked = s.episodes.iter().filter(|e| e.marks.iter().any(|m| m.from == "TVmaze")).count();
        println!(
            "{n}: {} seasons; season 1: {marked} of {} episodes marked, {} with a still, {} with guests, last is {:?}",
            l.len(),
            s.episodes.len(),
            s.episodes.iter().filter(|e| !e.still.is_empty()).count(),
            s.episodes.iter().filter(|e| !e.guests.is_empty()).count(),
            s.episodes.last().map(|e| &e.finale)
        );
        println!("    {}", l.iter().map(|s| format!("{}: {}", s.number, said(&s.marks))).collect::<Vec<_>>().join(" | "));
    }
    for (who, kind, n, y) in [
        ("Brigitte Helm", Kind::Movie, "Metropolis", 1927),
        ("John Ford", Kind::Movie, "Stagecoach", 1939),
        ("Bryan Cranston", Kind::Series, "Breaking Bad", 2008),
        ("Max Schreck", Kind::Movie, "Nosferatu", 1922),
    ] {
        let p = d.person(who, kind, n, y);
        rest(3);
        println!(
            "{who}: {:?}",
            p.map(|p| (
                p.sure,
                p.born,
                p.born_in,
                p.died,
                p.died_in,
                p.jobs,
                p.awards.len(),
                p.works.len(),
                p.works.into_iter().take(4).collect::<Vec<_>>(),
                p.picture,
                p.credit,
                p.about.chars().take(90).collect::<String>()
            ))
        );
    }
    for (kind, n, y) in [(Kind::Movie, "Metropolis", 1927), (Kind::Movie, "Casablanca", 1942), (Kind::Series, "Breaking Bad", 2008)] {
        let mut m = d.more(kind, n, y);
        rest(3);
        println!("{n}: {} awards ({} won)", m.awards.len(), m.awards.iter().filter(|a| a.won).count());
        m.awards.truncate(3);
        println!("    {m:?}");
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// People alone, with what each place answered.
#[test]
#[ignore]
fn real_people() {
    let dir = folder("real-people");
    let d = Discover::open(&dir, "");
    for (who, kind, n, y) in [("Max Schreck", Kind::Movie, "Nosferatu", 1922), ("Brigitte Helm", Kind::Movie, "Metropolis", 1927), ("Bryan Cranston", Kind::Series, "Breaking Bad", 2008)] {
        let p = d.person(who, kind, n, y).unwrap();
        println!(
            "{who}: {} letters, picture {:?}, credit {:?}, from {:?}, {} of {} works with a part: {:?}",
            p.about.len(),
            p.picture,
            p.credit,
            p.from,
            p.works.iter().filter(|w| !w.part.is_empty()).count(),
            p.works.len(),
            p.works.iter().filter(|w| !w.part.is_empty()).take(4).map(|w| (&w.name, &w.part)).collect::<Vec<_>>()
        );
        std::thread::sleep(std::time::Duration::from_secs(4));
    }
    for f in std::fs::read_dir(&dir).unwrap().flatten() {
        let s = std::fs::read_to_string(f.path()).unwrap();
        println!("{} {} bytes", s.lines().next().unwrap(), s.len());
    }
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
