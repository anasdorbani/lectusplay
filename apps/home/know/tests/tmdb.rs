//! With a key, against a stand-in made from TMDB's documentation.

mod stand;
use lectusplay_know::*;
use serde_json::{Value, json};
use stand::{Answer, ok, stand};
use std::collections::BTreeMap;

fn film(id: i32, title: &str, original: &str, day: &str, votes: i32) -> Value {
    json!({"id": id, "title": title, "original_title": original, "original_language": "de", "release_date": day, "vote_count": votes, "popularity": 3.2, "overview": "A city.", "poster_path": "/p.jpg", "adult": false})
}
fn picture(path: &str, language: Value, votes: f32) -> Value {
    json!({"file_path": path, "iso_639_1": language, "width": 2000, "height": 3000, "vote_average": votes})
}

fn tmdb(p: &str) -> Option<Answer> {
    let p = p.strip_prefix("/tmdb/3/")?;
    if p.contains("api_key=bad") {
        return Some((401, "", b"{\"status_code\":7}".to_vec()));
    }
    let french = p.contains("language=fr");
    if p.starts_with("configuration") {
        return ok(json!({}));
    }
    if p.starts_with("search/movie") {
        let l = if p.contains("query=Metropolis") {
            if p.contains("&year=1927") {
                vec![film(19, "Metropolis", "Metropolis", "1927-02-06", 2900)]
            } else {
                vec![film(9606, "Metropolis", "メトロポリス", "2001-05-26", 1100), film(19, "Metropolis", "Metropolis", "1927-02-06", 2900)]
            }
        } else if p.contains("query=Tide and Lamp") {
            // In French it has another name; the English one is only among the others.
            vec![film(50, "Marée et lampe", "Flut und Licht", "1949-01-01", 5)]
        } else {
            vec![]
        };
        return ok(json!({"page": 1, "results": l, "total_pages": 1}));
    }
    if p.starts_with("movie/50/alternative_titles") {
        return ok(json!({"id": 50, "titles": [{"iso_3166_1": "GB", "title": "Tide and Lamp", "type": ""}]}));
    }
    if p.contains("/alternative_titles") {
        return ok(json!({"titles": []}));
    }
    if p.starts_with("search/tv") {
        return ok(
            json!({"results": if p.contains("Fog Signal") { json!([{"id": 77, "name": "Fog Signal", "original_name": "Fog Signal", "first_air_date": "1931-04-02", "vote_count": 10}]) } else { json!([]) }}),
        );
    }
    if p.starts_with("find/tt0017136") {
        return ok(json!({"movie_results": [film(19, "Metropolis", "Metropolis", "1927-02-06", 2900)], "tv_results": []}));
    }
    if p.starts_with("find/") {
        return ok(json!({"movie_results": [], "tv_results": []}));
    }
    if p.starts_with("movie/19") {
        for part in ["credits", "release_dates", "videos", "images", "external_ids", "keywords", "translations"] {
            assert!(p.contains(part), "{part}");
        }
        let mut f = film(19, "Metropolis", "Metropolis", "1927-02-06", 2900);
        f.as_object_mut().unwrap().extend(
            json!({
                "overview": "", "tagline": "", "runtime": 153, "vote_average": 8.1, "genres": [{"id": 18, "name": "Drame"}], "imdb_id": "tt0017136",
                "production_companies": [{"name": "UFA"}], "production_countries": [{"iso_3166_1": "DE", "name": "Allemagne"}], "belongs_to_collection": {"id": 500, "name": "Villes de demain", "poster_path": null},
                "credits": {
                    "cast": [{"id": 1, "name": "Brigitte Helm", "character": "Maria", "order": 0, "profile_path": "/h.jpg"}],
                    "crew": [{"id": 2, "name": "Fritz Lang", "job": "Director"}, {"id": 2, "name": "Fritz Lang", "job": "Screenplay"}, {"id": 3, "name": "Nobody", "job": "Driver"}, {"id": 4, "name": "Gottfried Huppertz", "job": "Original Music Composer"}]
                },
                "release_dates": {"results": [
                    {"iso_3166_1": "US", "release_dates": [{"certification": "", "type": 3}, {"certification": "NR", "type": 3}]},
                    {"iso_3166_1": "DE", "release_dates": [{"certification": "0", "type": 5}, {"certification": "6", "type": 3}]}
                ]},
                "videos": {"results": [{"site": "YouTube", "type": "Clip", "key": "c", "iso_639_1": "fr"}, {"site": "YouTube", "type": "Trailer", "key": "en1", "iso_639_1": "en", "official": true}, {"site": "YouTube", "type": "Trailer", "key": "fr1", "iso_639_1": "fr"}]},
                "images": {
                    "posters": [picture("/en.jpg", json!("en"), 9.0), picture("/none.jpg", Value::Null, 5.0), picture("/fr1.jpg", json!("fr"), 1.0), picture("/fr2.jpg", json!("fr"), 3.0)],
                    "backdrops": [picture("/words.jpg", json!("fr"), 9.0), picture("/wide.jpg", Value::Null, 5.0)],
                    "logos": [picture("/logo.png", json!("en"), 5.0)]
                },
                "external_ids": {"imdb_id": "tt0017136", "wikidata_id": "Q151599"},
                "keywords": {"keywords": [{"id": 1, "name": "robot"}]},
                "translations": {"translations": [
                    {"iso_639_1": "en", "iso_3166_1": "US", "data": {"title": "Metropolis", "overview": "A city in two halves.", "tagline": "Beyond."}},
                    {"iso_639_1": "fr", "iso_3166_1": "FR", "data": {"title": "Métropolis", "overview": "", "tagline": "Au-delà."}}
                ]}
            })
            .as_object()
            .unwrap()
            .clone(),
        );
        return ok(f);
    }
    if p.starts_with("tv/77/season/1") {
        let e = |n: i32, name: &str, about: &str| {
            json!({"id": 100 + n, "episode_number": n, "season_number": 1, "name": name, "overview": about, "air_date": "1931-04-02", "runtime": 30, "vote_average": 7.0, "vote_count": 3, "still_path": "/s.jpg",
            "crew": [{"id": 5, "name": "Finn Lens", "job": "Director"}, {"id": 6, "name": "X", "job": "Editor"}], "guest_stars": [{"id": 7, "name": "Eve Guest", "character": "A Sailor"}]})
        };
        let l = if french { json!([e(1, "Première lueur", "La lampe."), e(2, "Épisode 2", "")]) } else { json!([e(1, "First Light", "The lamp."), e(2, "Rocks", "The rocks.")]) };
        return ok(json!({"id": 70, "season_number": 1, "name": if french { "Saison 1" } else { "Season 1" }, "overview": "", "air_date": "1931-04-02", "poster_path": "/s1.jpg", "episodes": l}));
    }
    if p.starts_with("tv/77/season/") {
        return None;
    }
    if p.starts_with("tv/77") {
        return ok(
            json!({"id": 77, "name": "Fog Signal", "original_name": "Fog Signal", "original_language": "en", "first_air_date": "1931-04-02", "last_air_date": "1932-04-02", "status": "Ended", "number_of_seasons": 1, "overview": "A keeper waits.",
            "episode_run_time": [], "last_episode_to_air": {"runtime": 31}, "networks": [{"name": "Radio Tower"}], "created_by": [{"id": 9, "name": "Cora Ink"}], "vote_average": 0.0, "vote_count": 0,
            "aggregate_credits": {"cast": [{"id": 1, "name": "Ann Pilot", "roles": [{"character": "The Keeper", "episode_count": 9}]}], "crew": [{"id": 5, "name": "Finn Lens", "jobs": [{"job": "Director"}, {"job": "Producer"}]}]},
            "content_ratings": {"results": [{"iso_3166_1": "US", "rating": "TV-G"}]}, "external_ids": {"tvdb_id": 5900, "imdb_id": null}, "keywords": {"results": [{"name": "sea"}]}}),
        );
    }
    if p.starts_with("collection/500") {
        return ok(json!({"id": 500, "name": if french { "Villes de demain" } else { "Cities" }, "overview": if french { "" } else { "Two films." }, "poster_path": "/c.jpg", "backdrop_path": null}));
    }
    None
}

#[test]
fn with_a_key() {
    let s = stand(Box::new(tmdb));
    let dir = std::env::temp_dir().join(format!("lectusplay-know-tmdb-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let k = Know::open(dir.clone(), &s.at);
    k.set_language("fr", "DE");
    assert!(k.set_tmdb("bad").unwrap_err().contains("does not know this key"));
    k.set_tmdb(&"long".repeat(20)).unwrap();
    assert!(s.log.lock().unwrap().last().unwrap().1.contains("Authorization: Bearer long"));
    k.set_tmdb(" secret1 ").unwrap();

    let best = |sort, n: &str, y: i32| k.best(sort, n, y, &BTreeMap::new()).unwrap().map(|f| (f.from, f.key, f.sure >= 0.75));
    let is = |id: &str| Some(("tmdb".to_string(), id.to_string(), true));
    assert_eq!(best(Sort::Movie, "Metropolis", 1927), is("19"));
    assert_eq!(best(Sort::Movie, "Metropolis", 2001), is("9606"));
    assert!(!best(Sort::Movie, "Metropolis", 0).unwrap().2);
    assert_eq!(best(Sort::Movie, "Tide and Lamp", 1949), is("50"), "one of its other names");
    assert_eq!(best(Sort::Show, "Fog Signal", 1931), is("77"));
    // TMDB does not find it, Wikidata does.
    assert_eq!(best(Sort::Movie, "The Lodger", 1927), Some(("wikidata".into(), "Q7".into(), true)));
    assert_eq!(k.best(Sort::Movie, "x", 0, &[("imdb".to_string(), "tt0017136".to_string())].into()).unwrap().unwrap().key, "19");
    assert_eq!(k.search(Sort::Movie, "Metropolis", 1927).unwrap()[0].picture, format!("{}/tmdbimg/t/p/w185/p.jpg", s.at));

    let f = k.facts(Sort::Movie, "tmdb", "19").unwrap();
    assert_eq!((f.name.as_deref(), f.original.as_deref(), f.year, f.minutes, f.rating, f.votes), (Some("Métropolis"), Some("Metropolis"), Some(1927), Some(153), Some(8.1), Some(2900)));
    assert_eq!((f.about.as_deref(), f.tagline.as_deref(), f.age.as_deref()), (Some("A city in two halves."), Some("Au-delà."), Some("FSK 6")), "no French story: the English one");
    let people: Vec<_> = f.people.iter().map(|p| (p.name.as_str(), p.job, p.part.as_str(), p.id.as_str())).collect();
    assert_eq!(people, [("Fritz Lang", Job::Director, "", "2"), ("Fritz Lang", Job::Writer, "", "2"), ("Brigitte Helm", Job::Actor, "Maria", "1"), ("Gottfried Huppertz", Job::Composer, "", "4")]);
    let pictures: Vec<_> = f.pictures.iter().map(|p| (p.look, p.at.rsplit('/').next().unwrap(), p.language.as_str())).collect();
    assert_eq!(
        pictures,
        [
            (Look::Poster, "fr2.jpg", "fr"),
            (Look::Poster, "fr1.jpg", "fr"),
            (Look::Poster, "none.jpg", ""),
            (Look::Poster, "en.jpg", "en"),
            (Look::Backdrop, "wide.jpg", ""),
            (Look::Thumb, "words.jpg", "fr"),
            (Look::Logo, "logo.png", "en")
        ]
    );
    assert_eq!(f.trailers, ["https://www.youtube.com/watch?v=fr1", "https://www.youtube.com/watch?v=en1"]);
    assert_eq!((f.collection, f.tags, f.from), (Some(("Villes de demain".into(), "500".into())), vec!["robot".to_string()], vec!["TMDB".to_string()]));
    assert_eq!(f.ids.iter().map(|(k, v)| format!("{k} {v}")).collect::<Vec<_>>(), ["imdb tt0017136", "tmdb 19", "tmdbset 500", "wikidata Q151599"]);
    let c = k.collection("500").unwrap();
    assert_eq!((c.name.as_deref(), c.about.as_deref(), c.pictures.len()), (Some("Villes de demain"), Some("Two films."), 1));

    let f = k.facts(Sort::Show, "tmdb", "77").unwrap();
    assert_eq!((f.minutes, f.rating, f.age.as_deref(), f.ended.as_deref(), f.studios.join(",")), (Some(31), None, Some("TV-G"), Some("1932-04-02"), "Radio Tower".into()));
    let people: Vec<_> = f.people.iter().map(|p| (p.name.as_str(), p.job, p.part.as_str())).collect();
    assert_eq!(people, [("Cora Ink", Job::Creator, ""), ("Finn Lens", Job::Director, ""), ("Ann Pilot", Job::Actor, "The Keeper"), ("Finn Lens", Job::Producer, "")]);
    let (f, l) = k.season("tmdb", "77", 1).unwrap();
    assert_eq!((f.name.as_deref(), f.pictures.len(), l.len()), (Some("Saison 1"), 1, 2));
    assert_eq!((l[0].marks[0].from.as_str(), l[0].marks[0].mark, l[0].marks[0].votes), ("TMDB", 7.0, 3));
    assert_eq!((l[0].name.as_deref(), l[0].about.as_deref()), (Some("Première lueur"), Some("La lampe.")));
    assert_eq!((l[1].name.as_deref(), l[1].about.as_deref(), l[1].number), (Some("Rocks"), Some("The rocks."), Some(2)), "not translated: the English ones");
    assert_eq!(l[0].people.iter().map(|p| (p.name.as_str(), p.job)).collect::<Vec<_>>(), [("Finn Lens", Job::Director), ("Eve Guest", Job::Guest)]);
    assert!(k.season("tmdb", "77", 5).unwrap().1.is_empty());
    assert!(k.facts(Sort::Movie, "tmdb", "123").is_err() && k.facts(Sort::Movie, "tmdb", "../19").is_err());

    // Everything is kept, the key nowhere.
    let n = s.len();
    k.facts(Sort::Movie, "tmdb", "19").unwrap();
    best(Sort::Movie, "Metropolis", 1927);
    assert_eq!(s.len(), n);
    let files = || std::fs::read_dir(&dir).unwrap().flatten().map(|f| (f.file_name().into_string().unwrap(), std::fs::read_to_string(f.path()).unwrap())).collect::<Vec<_>>();
    assert!(files().iter().all(|f| !f.1.contains("secret1")) && files().iter().any(|f| f.0.starts_with("tmdb-")));

    // Without the key all of TMDB's goes; its numbers still lead somewhere.
    k.set_tmdb("").unwrap();
    assert!(files().iter().all(|f| !f.0.starts_with("tmdb-")));
    let n = s.count("/tmdb/");
    assert_eq!(k.facts(Sort::Movie, "tmdb", "19").unwrap().from[0], "Wikidata");
    assert_eq!(k.season("tmdb", "77", 1).unwrap().0.from, ["TVmaze (CC BY-SA)"]);
    assert!(k.collection("500").is_err());
    assert_eq!(best(Sort::Movie, "Metropolis", 1927), Some(("wikidata".into(), "Q151599".into(), true)));
    assert_eq!(s.count("/tmdb/"), n, "it is not asked any more");

    // A key that ended: on with the open places.
    k.use_tmdb("bad");
    assert_eq!(best(Sort::Movie, "Metropolis", 2001), Some(("wikidata".into(), "Q2".into(), true)));
    let _ = std::fs::remove_dir_all(dir);
}
