//! A show and an episode that lie in two folders, for somebody who may only see one of them.

use super::tests::{At, ask, film, id, item, items, picture, stock};
use super::*;
use lectusplay_library::File;
use lectusplay_library::know::{Look, Sort};

/// 1x1 and one file of 1x2 lie in "films", which Ada may not see; the rest in "0a1b2c3d".
fn spread() -> At {
    At::with("rights", |d| {
        let mut l = items();
        let file = |way: &str, folder: &str, words: &str| {
            let at = d.join(if folder == "films" { "films" } else { "shows" });
            std::fs::create_dir_all(&at).unwrap();
            std::fs::write(at.join(way), words).unwrap();
            File { folder: folder.into(), size: words.len() as u64, ..film(way) }
        };
        for i in l.iter_mut() {
            match i.name() {
                "Lanterns" => {
                    i.folder = "films".into();
                    let (hidden, open) = (format!("file:{}", d.join("films/poster.jpg").display()), format!("file:{}", d.join("shows/poster.jpg").display()));
                    i.facts.pictures = vec![picture(Look::Poster, &hidden), picture(Look::Poster, &open)];
                }
                "Season 0" | "Season 1" | "Season 2" => i.folder = "films".into(),
                "Part 1.1" => {
                    i.folder = "films".into();
                    i.files = vec![file("1x1.mkv", "films", "hidden one")];
                    i.id = i.files[0].id.clone();
                }
                "Part 1.2" => {
                    i.folder = "films".into();
                    // The same name in both folders: one must never be taken for the other.
                    i.files = vec![file("1x2.mkv", "films", "hidden two"), File { id: id("other 1x2"), ..file("1x2.mkv", "0a1b2c3d", "open two") }];
                    i.id = i.files[0].id.clone();
                }
                "Part 0.1" => {
                    i.folder = "films".into();
                    i.files = vec![file("0x1.mkv", "films", "hidden three")];
                }
                "Part 2.1" => i.files = vec![file("2x1.mkv", "0a1b2c3d", "open three")],
                _ => {}
            }
        }
        stock(d, l, false)
    })
}

#[test]
fn only_their_folders() {
    let h = spread();
    let k = &h.home.keep;
    let all = k.join("", "", "00112233aabbccdd", "TV", "tv").unwrap();
    h.put("person|0", r#"{"name":"Mia","admin":true}"#);
    h.put("person|8", r#"{"name":"Ada"}"#);
    let sid = crate::web::watch::sid(&k.id);
    h.put("limit|8", &format!(r#"{{"groups":{{"{sid}:1":{{"mode":"not","ids":["films"]}}}}}}"#));
    let ada = k.all().let_in("ffffffffffffffff", "Tablet", "tablet", "8").unwrap();
    let (one, two, open, three) = (id("1x1.mkv"), id("1x2.mkv"), id("other 1x2"), id("2x1.mkv"));

    // Everybody else has all of it, and each file from its own folder.
    assert_eq!(h.names("/Shows/lanterns/Episodes", &all), "Part 1.1,Part 1.2,Part 2.1,Part 0.1");
    let play = |i: &str, source: &str, t: &str| h.raw(&format!("/Videos/{i}/stream?static=true&mediaSourceId={source}"), t);
    assert_eq!((play(&two, &two, &all), play(&two, &open, &all)), ((200, "hidden two".into()), (200, "open two".into())));

    // Lists, both ways to ask, and by name.
    for (q, want) in [
        ("/Shows/lanterns/Episodes".to_string(), "Part 1.2,Part 2.1"),
        ("/Shows/lanterns/Seasons".into(), "Season 1,Season 2"),
        ("/Items?recursive=true&includeItemTypes=Episode&sortBy=IndexNumber".into(), "Part 2.1,Part 1.2"),
        ("/Items?recursive=true&includeItemTypes=Movie,Series".into(), "Lanterns"),
        ("/Items?recursive=true&searchTerm=part".into(), "Part 1.2,Part 2.1"),
        (format!("/Items?ids={one},{two}"), "Part 1.2"),
        ("/Items?recursive=true&includeItemTypes=Series&parentId=0a1b2c3d".into(), "Lanterns"),
        ("/UserViews".into(), "The 0a1b2c3d"),
    ] {
        assert_eq!(h.names(&q, &ada), want, "{q}");
        assert_eq!(h.names(&format!("{q}{}userId=8", if q.contains('?') { '&' } else { '?' }), &all), want, "{q} as Ada");
    }
    assert_eq!(h.raw("/Items?recursive=true&parentId=films", &ada).0, 404);
    // Counts.
    let show = h.get("/Items/lanterns", &ada);
    assert_eq!(
        (show["RecursiveItemCount"].as_i64(), show["ChildCount"].as_i64(), show["UserData"]["UnplayedItemCount"].as_i64(), show["LectusFolder"].as_str()),
        (Some(2), Some(2), Some(2), Some("0a1b2c3d"))
    );
    // A device of the whole home gets all folders of a title and of each version, and leaves out by itself what is not for who watches.
    let l = |q: &str, t: &str| h.get(q, t)["Items"].as_array().unwrap().clone();
    let shows = "/Items?recursive=true&includeItemTypes=Series";
    assert_eq!((l(shows, &all)[0]["LectusFolders"].clone(), l(shows, &ada)[0]["LectusFolders"].clone()), (json!(["films", "0a1b2c3d"]), json!(["0a1b2c3d"])));
    let of = |t: &str| {
        l("/Shows/lanterns/Episodes?fields=MediaSources", t).iter().find(|e| e["Name"] == "Part 1.2").unwrap()["MediaSources"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["LectusFolder"].clone())
            .collect::<Value>()
    };
    assert_eq!((of(&all), of(&ada)), (json!(["films", "0a1b2c3d"]), json!(["0a1b2c3d"])));
    let counts = h.get("/Items/Counts", &ada);
    assert_eq!((counts["EpisodeCount"].as_i64(), counts["MovieCount"].as_i64()), (Some(2), Some(0)));
    assert_eq!(h.get("/Items/lanterns", &all)["RecursiveItemCount"], 4);

    // One episode with a file in each folder: only the one, in every place that names files.
    let e = h.get(&format!("/Items/{two}"), &ada);
    let ids = |j: &Value| j["MediaSources"].as_array().unwrap().iter().map(|s| s["Id"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!((ids(&e), e["MediaSourceCount"].as_i64(), e["LectusFolder"].as_str()), (vec![open.clone()], Some(1), Some("0a1b2c3d")));
    assert_eq!(ids(&h.get(&format!("/Items/{two}/PlaybackInfo"), &ada)), std::slice::from_ref(&open));
    assert_eq!(ids(&h.get(&format!("/Items/{two}"), &all)).len(), 2);

    // Playing: never the hidden file, by whatever number.
    assert_eq!((play(&two, &open, &ada), play(&two, "", &ada)), ((200, "open two".into()), (200, "open two".into())));
    assert_eq!((play(&two, &two, &ada).1, play(&open, &two[..16], &ada).1.contains("hidden")), ("open two".into(), false));
    for q in [
        format!("/Videos/{one}/stream"),
        format!("/Items/{one}"),
        format!("/Items/{one}/Download"),
        format!("/Items/{one}/PlaybackInfo"),
        format!("/MediaSegments/{one}"),
        format!("/Items/{one}/Ancestors"),
    ] {
        assert_eq!(h.raw(&q, &ada).0, 404, "{q}");
    }
    assert_eq!(play(&three, "", &ada).1, "open three");

    // Pictures: the show has one in each folder.
    let tag = |t: &str| h.get("/Items/lanterns", t)["ImageTags"]["Primary"].as_str().unwrap().to_string();
    let (hidden, seen) = (tag(&all), tag(&ada));
    assert_ne!(hidden, seen);
    assert!(!h.raw("/Shows/lanterns/Episodes", &ada).1.contains(&hidden));
    let shown = |tag: &str| super::pictures::shown(&h.home, None, "lanterns", &["images", "primary"], &Q::of(&format!("tag={tag}"))).map(|s| s.tag).ok();
    assert!(shown(&hidden).unwrap().contains("Poster0") && shown(&seen).unwrap().contains("Poster1"));

    // Through a browser: Home asks itself with its own key, as the one who watches. The number of the hidden file is that of the episode too.
    let own = |i: &str, s: &str| {
        let url = asked_as("8", &format!("http://127.0.0.1/media/Videos/{i}/stream?static=true&userId=0&mediaSourceId={s}"));
        let at = url.strip_prefix("http://127.0.0.1").unwrap();
        ask(h.port, &format!("GET {at} HTTP/1.1\r\nAuthorization: Bearer {}\r\n\r\n", h.home.watch.key()))
    };
    assert_eq!((own(&two, &two), own(&two, &open), own(&three, "")), ((200, "open two".into()), (200, "open two".into()), (200, "open three".into())));
    assert_eq!(own(&one, &one).0, 404);

    // Marking all of the show writes only about what they see.
    assert_eq!(h.send("POST", "/UserPlayedItems/lanterns", Value::Null, &ada).1["UnplayedItemCount"], 0);
    assert_eq!((h.record(&format!("seen|8|{sid}:2:lanterns|1x1")), h.record(&format!("seen|8|{sid}:2:lanterns|1x2"))["done"].as_bool()), (Value::Null, Some(true)));
}

/// An artist has no folder: whoever may hear one of their songs sees them, and nobody else.
#[test]
fn artists_are_where_their_songs_are() {
    let h = At::with("artists", |d| {
        let mut l = vec![];
        for (artist, name, folder) in [("Ida Marsh", "Low Tide", "films"), ("Ida Marsh", "High Tide", "0a1b2c3d"), ("Tom Reed", "Night Bus", "films")] {
            let (mut album, mut song) = (item(Sort::Album, name, folder), item(Sort::Song, &format!("{name} Song"), folder));
            (album.parent, song.parent) = (id(artist), album.id.clone());
            song.files = vec![File { folder: folder.into(), ..film(&format!("{name}.flac")) }];
            let at = d.join(if folder == "films" { "films" } else { "shows" });
            let cover = picture(Look::Poster, &format!("in:{}", at.join(format!("{name}.flac")).display()));
            if !l.iter().any(|i: &lectusplay_library::Item| i.id == id(artist)) {
                l.push(item(Sort::Artist, artist, ""));
            }
            let who = l.iter_mut().find(|i| i.id == id(artist)).unwrap();
            who.members.push(album.id.clone());
            who.facts.pictures.push(cover);
            l.extend([album, song]);
        }
        stock(d, l, false)
    });
    let k = &h.home.keep;
    let all = k.join("", "", "00112233aabbccdd", "TV", "tv").unwrap();
    h.put("person|0", r#"{"name":"Mia","admin":true}"#);
    h.put("person|8", r#"{"name":"Ada"}"#);
    let limit = |mode: &str, folder: &str| h.put("limit|8", &format!(r#"{{"groups":{{"{}:1":{{"mode":"{mode}","ids":["{folder}"]}}}}}}"#, crate::web::watch::sid(&k.id)));
    let ada = k.all().let_in("ffffffffffffffff", "Tablet", "tablet", "8").unwrap();
    let artists = "/Items?recursive=true&includeItemTypes=MusicArtist&sortBy=SortName";
    let count = |t: &str| {
        let c = h.get("/Items/Counts", t);
        (c["ArtistCount"].as_i64(), c["AlbumCount"].as_i64(), c["SongCount"].as_i64())
    };
    assert_eq!((h.names(artists, &all), count(&all)), ("Ida Marsh,Tom Reed".into(), (Some(2), Some(3), Some(3))));
    // Both ways to say it.
    for (mode, folder) in [("not", "films"), ("only", "0a1b2c3d")] {
        limit(mode, folder);
        assert_eq!((h.names(artists, &ada), count(&ada)), ("Ida Marsh".into(), (Some(1), Some(1), Some(1))), "{mode}");
        assert_eq!(h.names("/Items?recursive=true&searchTerm=tom", &ada), "");
        for q in [format!("/Items/{}", id("Tom Reed")), format!("/Items/{}/Images/Primary", id("Tom Reed")), format!("/Items/{}/Similar", id("Tom Reed"))] {
            assert_eq!(h.raw(&q, &ada).0, 404, "{q}");
        }
        let one = h.get(&format!("/Items/{}", id("Ida Marsh")), &ada);
        assert_eq!((one["ChildCount"].as_i64(), &one["LectusFolders"]), (Some(1), &json!(["0a1b2c3d"])));
        // The picture out of the hidden song is not theirs either.
        let whole = h.get(&format!("/Items/{}", id("Ida Marsh")), &all);
        assert_ne!(one["ImageTags"]["Primary"], whole["ImageTags"]["Primary"], "{mode}");
        assert_eq!(whole["LectusFolders"], json!(["films", "0a1b2c3d"]));
    }
    limit("only", "nothing");
    assert_eq!((h.names(artists, &ada), count(&ada)), (String::new(), (Some(0), Some(0), Some(0))));
}
