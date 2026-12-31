//! Music, photos and books as apps ask for them.

use super::tests::{At, id, item, items, picture, stock};
use super::*;
use lectusplay_library::convert::{Inside, Stream, What, find_tools, probe};
use lectusplay_library::know::{Job, Look, Role, Sort};
use lectusplay_library::{File, Item, More, Named, Part, Shot};

pub fn sound(way: &str, container: &str, codec: &str, ms: u64) -> File {
    let s = Stream { what: What::Audio, codec: codec.into(), channels: 2, rate: 44_100, default: true, ..Stream::default() };
    File {
        id: id(way),
        way: way.into(),
        size: 9,
        changed: 1_700_000_000,
        inside: Inside { container: container.into(), ms, bitrate: 900_000, streams: vec![s], ..Inside::default() },
        ..File::default()
    }
}
fn who(l: &[&str]) -> Vec<Named> {
    l.iter().map(|n| Named { name: n.to_string(), id: id(n) }).collect()
}

/// Two albums and a song alone. "Low Tide" is by Ida Marsh, and Tom Reed plays along in its second song.
fn music() -> Vec<Item> {
    let mut l = vec![];
    for (name, by, folder, genre) in [("Low Tide", "Ida Marsh", "films", "Folk"), ("Night Bus", "Tom Reed", "0a1b2c3d", "Jazz")] {
        let mut a = item(Sort::Album, name, folder);
        a.parent = id(by);
        a.facts.year = Some(if by == "Ida Marsh" { 1999 } else { 2005 });
        a.facts.genres = vec![genre.into()];
        a.facts.pictures = vec![picture(Look::Poster, &format!("own:{name}"))];
        a.more = Some(Box::new(More { artists: who(&[by]), album_artists: who(&[by]), gain: Some(-3.456), ..More::default() }));
        for n in 1..=2 {
            let mut s = item(Sort::Song, &format!("{name} {n}"), folder);
            s.parent = a.id.clone();
            (s.facts.season, s.facts.number, s.facts.genres) = (Some(1), Some(3 - n), vec![genre.into()]);
            s.files = vec![sound(&format!("{name} {n}.flac"), "flac", "flac", 200_000)];
            let all: &[&str] = if by == "Ida Marsh" && n == 2 { &["Ida Marsh", "Tom Reed"] } else { &[by] };
            s.more = Some(Box::new(More { artists: who(all), album_artists: who(&[by]), album: name.into(), gain: Some(1.5), album_gain: Some(-3.456), words: n == 1, ..More::default() }));
            l.push(s);
        }
        l.push(a);
    }
    let mut alone = item(Sort::Song, "Alone", "films");
    alone.files = vec![sound("alone.mp3", "mp3", "mp3", 100_000)];
    alone.more = Some(Box::new(More { artists: who(&["Eve Lund"]), ..More::default() }));
    for (name, members) in [("Ida Marsh", vec!["Low Tide"]), ("Tom Reed", vec!["Night Bus", "Low Tide 2"]), ("Eve Lund", vec!["Alone"])] {
        let mut a = item(Sort::Artist, name, "");
        a.members = members.into_iter().map(id).collect();
        l.push(a);
    }
    l.push(alone);
    l
}

#[test]
fn albums_and_songs() {
    let h = At::open("music", music().into_iter().chain(items()).collect(), false);
    let k = &h.home.keep;
    let t = k.join("", "", "00112233aabbccdd", "TV", "tv").unwrap();
    h.put("person|0", r#"{"name":"Mia","admin":true}"#);
    h.put("person|8", r#"{"name":"Ada"}"#);
    let ada = k.all().let_in("ffffffffffffffff", "Tablet", "tablet", "8").unwrap();
    h.put("limit|8", &format!(r#"{{"groups":{{"{}:1":{{"mode":"not","ids":["0a1b2c3d"]}}}}}}"#, crate::web::watch::sid(&k.id)));
    let n = |q: &str| h.names(&format!("/Items?recursive=true&{q}"), &t);

    let s = h.get(&format!("/Items/{}", id("Low Tide 2")), &t);
    assert_eq!((s["Type"].as_str(), s["MediaType"].as_str(), s["Album"].as_str(), s["AlbumId"].as_str()), (Some("Audio"), Some("Audio"), Some("Low Tide"), Some(id("Low Tide").as_str())));
    assert_eq!((&s["Artists"], s["AlbumArtist"].as_str(), &s["AlbumArtists"]), (&json!(["Ida Marsh", "Tom Reed"]), Some("Ida Marsh"), &json!([{"Name": "Ida Marsh", "Id": id("Ida Marsh")}])));
    assert_eq!(s["ArtistItems"][1], json!({"Name": "Tom Reed", "Id": id("Tom Reed")}));
    assert_eq!((s["IndexNumber"].as_i64(), s["ParentIndexNumber"].as_i64(), s["HasLyrics"].as_bool(), s["RunTimeTicks"].as_i64()), (Some(1), Some(1), Some(false), Some(2_000_000_000)));
    assert_eq!((s["NormalizationGain"].as_f64(), s["AlbumNormalizationGain"].as_f64(), s.get("VideoType"), s["MediaSources"][0].get("VideoType")), (Some(1.5), Some(-3.46), None, None));
    let a = h.get(&format!("/Items/{}", id("Low Tide")), &t);
    assert_eq!((a["NormalizationGain"].as_f64(), a["RunTimeTicks"].as_i64(), a["ChildCount"].as_i64(), a["PrimaryImageAspectRatio"].as_f64()), (Some(-3.46), Some(4_000_000_000), Some(2), Some(1.)));
    // The picture of the album is that of the song, with its tag and without.
    let tag = s["AlbumPrimaryImageTag"].as_str().unwrap();
    assert_eq!(a["ImageTags"]["Primary"], tag);
    let cover = |of: &str, rest: &str, t: &str| h.raw(&format!("/Items/{}/Images/Primary{rest}", id(of)), t).0;
    assert_eq!((cover("Low Tide 2", &format!("?tag={tag}"), "x"), cover("Low Tide 2", "", &t), cover("Low Tide 2", "", "x"), cover("Alone", "", &t)), (200, 200, 401, 404));
    assert_eq!((cover("Night Bus 1", "", &t), cover("Night Bus 1", "", &ada)), (200, 404));

    // Lists: by disc and track, by artists in all the ways, by albums.
    assert_eq!(n(&format!("parentId={}&sortBy=ParentIndexNumber,IndexNumber", id("Low Tide"))), "Low Tide 2,Low Tide 1");
    let (ida, tom) = (id("Ida Marsh"), id("Tom Reed"));
    let albums = "includeItemTypes=MusicAlbum";
    let songs = "includeItemTypes=Audio";
    assert_eq!((n(&format!("{albums}&albumArtistIds={tom}")), n(&format!("{songs}&artistIds={tom}"))), ("Night Bus".into(), "Low Tide 2,Night Bus 1,Night Bus 2".into()));
    assert_eq!((n(&format!("{songs}&contributingArtistIds={tom}")), n(&format!("{songs}&excludeArtistIds={tom}"))), ("Low Tide 2".into(), "Alone,Low Tide 1".into()));
    assert_eq!((n(&format!("{songs}&albumIds={}", id("Night Bus"))), n(&format!("{songs}&artists=eve%20lund|Nobody"))), ("Night Bus 1,Night Bus 2".into(), "Alone".into()));
    assert_eq!((n(&format!("{albums}&years=2005")), n(&format!("{albums}&genreIds={}", named("genre", "folk")))), ("Night Bus".into(), "Low Tide".into()));
    assert_eq!((n(&format!("{albums}&sortBy=AlbumArtist&sortOrder=Descending")), n(&format!("parentId={tom}"))), ("Night Bus,Low Tide".into(), "Night Bus,Night Bus 1,Night Bus 2,Low Tide 2".into()));
    assert_eq!(h.names(&format!("/Items?albumArtistIds={ida}&{albums}"), &t), "Low Tide");

    // Artists; those that only play along have no album of their own.
    assert_eq!(
        (h.names("/Artists", &t), h.names("/Artists/AlbumArtists", &t), h.names("/Artists?searchTerm=eve", &t)),
        ("Eve Lund,Ida Marsh,Tom Reed".into(), "Ida Marsh,Tom Reed".into(), "Eve Lund".into())
    );
    assert_eq!((h.names("/Artists", &ada), h.names("/Artists/AlbumArtists", &ada)), ("Eve Lund,Ida Marsh,Tom Reed".into(), "Ida Marsh".into()), "whose album is hidden is no artist of albums");
    let one = h.get("/Artists/tom%20REED", &t);
    assert_eq!((one["Id"].as_str(), one["AlbumCount"].as_i64(), one["SongCount"].as_i64()), (Some(tom.as_str()), Some(1), Some(3)));
    assert_eq!((h.get("/Artists/Tom%20Reed", &ada)["SongCount"].as_i64(), h.raw("/Artists/nobody", &t).0), (Some(1), 404));
    // Genres of music apart from those of films.
    assert_eq!(
        (h.names("/MusicGenres", &t), h.names("/Genres", &t), h.names("/MusicGenres", &ada), h.names("/Genres?includeItemTypes=MusicAlbum", &t)),
        ("Folk,Jazz".into(), "Drama".into(), "Folk".into(), "Folk,Jazz".into())
    );
    assert_eq!(h.get("/MusicGenres/Folk", &t)["Type"], "MusicGenre");

    // Mixes: the song first, then what goes with it, and nothing from a hidden folder.
    let mix = |q: &str, t: &str| h.names(q, t).split(',').map(String::from).collect::<Vec<_>>();
    let mut l = mix(&format!("/Items/{}/InstantMix", id("Low Tide 2")), &t);
    assert_eq!(l.remove(0), "Low Tide 2");
    l.sort();
    assert_eq!(l, ["Low Tide 1", "Night Bus 1", "Night Bus 2"]);
    assert_eq!(mix(&format!("/Songs/{}/InstantMix", id("Low Tide 2")), &ada), ["Low Tide 2", "Low Tide 1"]);
    for q in [
        format!("/Albums/{}/InstantMix", id("Night Bus")),
        format!("/Artists/{tom}/InstantMix?limit=2"),
        "/MusicGenres/jazz/InstantMix".into(),
        format!("/MusicGenres/InstantMix?id={}", named("genre", "Jazz")),
    ] {
        assert!(mix(&q, &t).len() >= 2, "{q}");
    }
    assert_eq!((h.raw(&format!("/Items/{}/InstantMix", id("Night Bus 1")), &ada).0, h.raw("/MusicGenres/jazz/InstantMix", &ada).0, h.raw("/Items/x/InstantMix", &t).0), (404, 404, 404));
    assert_eq!(h.raw(&format!("/Audio/{}/Lyrics", id("Low Tide 1")), &t).0, 404, "a shelf made by hand has no words");
    let hint = &h.get("/Search/Hints?searchTerm=low%20tide%202", &t)["SearchHints"][0];
    assert_eq!((hint["Album"].as_str(), hint["AlbumArtist"].as_str()), (Some("Low Tide"), Some("Ida Marsh")));

    // A song is nothing to go on with.
    let app = |q: &str, b: Value| h.send("POST", q, b, &t).0;
    assert_eq!(app(&format!("/UserPlayedItems/{}", id("Alone")), Value::Null), 200);
    assert!(h.get("/UserItems/Resume", &t)["Items"].as_array().unwrap().is_empty());
    let sid = crate::web::watch::sid(&k.id);
    assert_eq!(h.record(&format!("seen|0|{sid}:1:{}", &id("Alone")[..16])), Value::Null);

    // What somebody likes: not on the list of films, and of each kind by itself.
    for n in [id("Low Tide 2"), id("Night Bus"), tom.clone()] {
        assert_eq!(app(&format!("/UserFavoriteItems/{n}"), Value::Null), 200);
        assert_eq!(h.record(&format!("list|0|{sid}:1:{}", &n[..16])), Value::Null);
    }
    let had = h.record(&format!("love|0|{sid}:1:{}", &id("Low Tide 2")[..16]));
    assert_eq!((had["kind"].as_str(), had["name"].as_str(), had["by"].as_str()), (Some("song"), Some("Low Tide 2"), Some("Ida Marsh")), "{had}");
    let loved = |kind: &str, t: &str| h.names(&format!("/Items?recursive=true&userId={}&isFavorite=true&includeItemTypes={kind}", if t == ada { 8 } else { 0 }), t);
    assert_eq!((loved("Audio", &t), loved("MusicAlbum", &t), h.names("/Artists?userId=0&isFavorite=true", &t)), ("Low Tide 2".into(), "Night Bus".into(), "Tom Reed".into()));
    assert_eq!((h.get(&format!("/Items/{}?userId=0", id("Night Bus")), &t)["UserData"]["IsFavorite"].as_bool(), loved("Audio", &ada)), (Some(true), "".into()));
    assert_eq!(h.send("DELETE", &format!("/UserFavoriteItems/{}", id("Night Bus")), Value::Null, &t).0, 200);
    assert_eq!(loved("MusicAlbum", &t), "");
}

#[test]
fn as_it_is_or_made() {
    let Some(tools) = find_tools(std::path::Path::new("")) else {
        eprintln!("no ffmpeg here");
        return;
    };
    let h = At::with("sound", |d| {
        std::fs::create_dir_all(d.join("films")).unwrap();
        let at = d.join("films/alone.mp3");
        let to = d.join("films/Low Tide 1.flac");
        for p in [&at, &to] {
            assert!(std::process::Command::new(&tools.ffmpeg).args(["-v", "error", "-y", "-f", "lavfi", "-i", "sine=d=15:r=44100"]).arg(p).status().unwrap().success());
        }
        let mut l = music();
        for (name, p) in [("Alone", &at), ("Low Tide 1", &to)] {
            l.iter_mut().find(|i| i.id == id(name)).unwrap().files[0].inside = probe(&tools, p).unwrap();
        }
        stock(d, l, false).converts(&d.join("data/library"))
    });
    let t = h.home.keep.join("", "", "00112233aabbccdd", "TV", "tv").unwrap();
    let head = |q: &str| crate::web::tests::ask(h.port, &format!("HEAD /media{q} HTTP/1.1\r\nHost: 127.0.0.1\r\nAuthorization: Bearer {t}\r\n\r\n")).1.to_lowercase();
    let (flac, mp3) = (id("Low Tide 1"), id("Alone"));
    let kind = |q: &str| head(q).lines().find_map(|l| l.strip_prefix("content-type: ").map(String::from)).unwrap_or_default();
    let web = "container=opus,webm|opus,ts|mp3,mp3,aac,m4a|aac,flac,wav&audioCodec=aac&maxStreamingBitrate=140000000";
    assert_eq!((kind(&format!("/Audio/{flac}/universal?{web}")), kind(&format!("/Audio/{mp3}/universal?{web}"))), ("audio/flac".into(), "audio/mpeg".into()));
    // What the player does not take, or what is too much for the line, is made once.
    for q in [
        format!("/Audio/{flac}/universal?container=mp3,aac&audioCodec=aac"),
        format!("/Audio/{flac}/stream.mp3?audioCodec=mp3"),
        format!("/Audio/{flac}/universal?{web}&maxStreamingBitrate=100000").replace("&maxStreamingBitrate=140000000", ""),
    ] {
        assert_eq!(kind(&q), "audio/mp4", "{q}");
    }
    // From the middle it is made while it is fetched.
    let part = crate::web::tests::ask_bytes(
        h.port,
        &format!("GET /media/Audio/{flac}/universal?container=mp3&audioCodec=aac&startTimeTicks=100000000 HTTP/1.1\r\nHost: 127.0.0.1\r\nAuthorization: Bearer {t}\r\n\r\n"),
    );
    let at = part.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    let (said, to) = (String::from_utf8_lossy(&part[..at]).into_owned(), h.dir.join("part.mp4"));
    std::fs::write(&to, &part[at + 4..]).unwrap();
    assert!(said.starts_with("HTTP/1.1 200") && !said.contains("Content-Length") && probe(&tools, &to).unwrap().ms.abs_diff(5000) < 200, "{said}");
    assert!(head(&format!("/Audio/{flac}/universal?container=mp3&startTimeTicks=100000000")).contains("accept-ranges: none"));
    assert_eq!((kind(&format!("/Audio/{flac}/stream?static=true&container=mp3")), kind(&format!("/Audio/{flac}/stream"))), ("audio/flac".into(), "audio/flac".into()));
    let made: Vec<_> = std::fs::read_dir(h.dir.join("data/library/work/sounds")).unwrap().flatten().map(|e| e.path()).collect();
    let i = probe(&tools, &made[0]).unwrap();
    assert!(made.len() <= 2 && i.ms.abs_diff(15_000) < 200 && i.streams[0].codec == "aac", "{made:?} {i:?}");

    // In pieces, whose addresses lead from the one of the song to them.
    let q = format!("/Audio/{flac}/universal?container=mp3&transcodingContainer=ts&transcodingProtocol=hls&audioCodec=aac&playSessionId=abc");
    let (code, list) = h.raw(&q, &t);
    let at = list.lines().find(|l| !l.starts_with('#')).unwrap().strip_prefix("../..").unwrap();
    assert!(code == 200 && at.starts_with(&format!("/Videos/{flac}/hls/")), "{list}");
    assert_eq!(h.raw(&q, &t).1, list, "the same player gets the same session");
    let (code, main) = h.raw(at, "");
    let piece = main.lines().find(|l| !l.starts_with('#')).unwrap();
    assert!(code == 200 && main.contains("#EXT-X-ENDLIST"), "{main}");
    let (code, b) = h.raw(&format!("{}/{piece}", at.split_once("/main.m3u8").unwrap().0), "");
    assert!(code == 200 && b.len() > 1000, "{code}");

    // How it plays, by what the device says for music.
    let info = |p: Value| h.send("POST", &format!("/Items/{flac}/PlaybackInfo"), json!({"DeviceProfile": p}), &t).1["MediaSources"][0].clone();
    let plays = |c: &str| json!([{"Type": "Video", "Container": "flac"}, {"Type": "Audio", "Container": c}]);
    let as_it_is = info(json!({"DirectPlayProfiles": plays("mp3,flac")}));
    assert_eq!((as_it_is["SupportsDirectPlay"].as_bool(), as_it_is.get("TranscodingUrl")), (Some(true), None));
    let hls = info(json!({"DirectPlayProfiles": plays("mp3"), "TranscodingProfiles": [{"Type": "Audio", "Container": "ts", "Protocol": "hls", "AudioCodec": "aac"}]}));
    assert_eq!((hls["SupportsDirectPlay"].as_bool(), hls["TranscodingSubProtocol"].as_str(), hls["TranscodingContainer"].as_str()), (Some(false), Some("hls"), Some("ts")));
    assert_eq!(h.raw(hls["TranscodingUrl"].as_str().unwrap(), "").0, 200);
    let whole = info(json!({"DirectPlayProfiles": plays("mp3"), "TranscodingProfiles": [{"Type": "Audio", "Container": "mp3", "Protocol": "http", "AudioCodec": "mp3"}]}));
    assert_eq!((whole["TranscodingSubProtocol"].as_str(), whole["TranscodingContainer"].as_str()), (Some("http"), Some("mp4")));
    assert_eq!(kind(whole["TranscodingUrl"].as_str().unwrap()), "audio/mp4");
    assert_eq!((h.raw(&format!("/Audio/{}/universal", id("Low Tide")), &t).0, h.raw(&format!("/Audio/{flac}/universal"), "x").0), (404, 401));
}

#[test]
fn photos_and_books() {
    let mut album = item(Sort::PhotoAlbum, "Summer", "films");
    album.facts.pictures = vec![picture(Look::Poster, "own:summer")];
    let mut inner = item(Sort::PhotoAlbum, "Lake", "films");
    inner.parent = album.id.clone();
    let mut photo = item(Sort::Photo, "Boat", "films");
    photo.parent = inner.id.clone();
    photo.files = vec![File { id: id("p.jpg"), way: "p.jpg".into(), ..File::default() }];
    let shot = Shot { wide: 4000, high: 3000, turn: 6, maker: "Maker".into(), iso: Some(100), exposure: Some(0.004), aperture: Some(f32::NAN), place: true, ..Shot::default() };
    photo.more = Some(Box::new(More { photo: Some(Box::new(shot)), ..More::default() }));
    let mut book = item(Sort::AudioBook, "The Long Road", "films");
    book.files = vec![File { parts: vec!["sub/gate cut.mkv".into()], ..sound("gate.mkv", "mp3", "mp3", 60_000) }];
    let part = |n: u64, way: &str| Part { id: id(way), name: format!("Chapter {n}"), ms: n * 60_000 };
    book.more = Some(Box::new(More { parts: vec![part(1, "gate.mkv"), part(2, "sub/gate cut.mkv")], ..More::default() }));
    book.facts.people = vec![Role { name: "Ann Ode".into(), job: Job::Writer, part: "Author".into(), ..Role::default() }];
    (book.facts.collection, book.facts.number) = (Some(("Roads".into(), String::new())), Some(2));
    let h = At::open("shots", vec![album, inner, photo, book], true);
    let k = &h.home.keep;
    let t = k.join("", "", "00112233aabbccdd", "TV", "tv").unwrap();
    h.put("person|0", r#"{"name":"Mia","admin":true}"#);

    let p = h.get(&format!("/Items/{}", id("Boat")), &t);
    assert_eq!((p["Width"].as_u64(), p["Height"].as_u64(), p["ImageOrientation"].as_str(), p["IsoSpeedRating"].as_u64()), (Some(4000), Some(3000), Some("RightTop"), Some(100)));
    assert_eq!((p["Album"].as_str(), p["AlbumId"].as_str(), p["CameraMake"].as_str(), p.get("Aperture"), p.get("MediaSources")), (Some("Lake"), Some(id("Lake").as_str()), Some("Maker"), None, None));
    assert_eq!(
        (h.names(&format!("/Items?parentId={}", id("Summer")), &t), h.names(&format!("/Items?parentId={}&recursive=true&includeItemTypes=Photo", id("Summer")), &t)),
        ("Lake".into(), "Boat".into())
    );
    assert!(h.raw(&format!("/Items/{}/Download", id("Boat")), &t).1.ends_with("picture") || h.raw(&format!("/Items/{}/Download", id("Boat")), &t).0 == 200);

    // A book in two files: each plays by its number, and the place is that in the whole book.
    let b = h.get(&format!("/Items/{}", id("The Long Road")), &t);
    assert_eq!((b["RunTimeTicks"].as_i64(), b["SeriesName"].as_str(), b["IndexNumber"].as_i64(), b["People"][0]["Type"].as_str()), (Some(1_800_000_000), Some("Roads"), Some(2), Some("Author")));
    assert_eq!(
        (b["Chapters"][1]["StartPositionTicks"].as_i64(), b["LectusParts"][1]["Id"].as_str(), b["MediaSources"].as_array().unwrap().len()),
        (Some(600_000_000), Some(id("sub/gate cut.mkv").as_str()), 2)
    );
    let file = |part: &str| h.raw(&format!("/Audio/{}/stream?static=true&mediaSourceId={}", id("The Long Road"), id(part)), &t).1;
    assert_eq!((file("gate.mkv"), file("sub/gate cut.mkv")), ("0123456789".into(), "the other".into()));
    let app = k.all().let_app_in("eeeeeeeeeeeeeeee", "Kodi", "tv", "0", "Kodi 21").unwrap();
    let at = json!({"ItemId": id("The Long Road"), "MediaSourceId": id("sub/gate cut.mkv"), "PositionTicks": 300_000_000});
    assert_eq!(h.send("POST", "/Sessions/Playing/Stopped", at, &app).0, 204);
    let seen = h.record(&format!("hear|0|{}:1:{}", crate::web::watch::sid(&k.id), &id("The Long Road")[..16]));
    assert_eq!((seen["pos"].as_i64(), seen["len"].as_i64()), (Some(90), Some(180)), "{seen}");
    assert_eq!((h.names("/UserItems/Resume?mediaTypes=Audio", &app), h.names("/UserItems/Resume?mediaTypes=Video", &app)), ("The Long Road".into(), "".into()));
}

#[test]
fn how_often_songs_were_heard() {
    let h = At::open("heard", music(), false);
    let k = &h.home.keep;
    h.put("person|0", r#"{"name":"Mia","admin":true}"#);
    h.put("person|8", r#"{"name":"Ada"}"#);
    let t = k.all().let_in("eeeeeeeeeeeeeeee", "Phone", "phone", "0").unwrap();
    let ada = k.all().let_in("ffffffffffffffff", "Tablet", "tablet", "8").unwrap();
    let most = |t: &str| h.names("/Items?recursive=true&includeItemTypes=Audio&filters=IsPlayed&sortBy=PlayCount,SortName&sortOrder=Descending,Ascending", t);
    let count = |name: &str, t: &str| h.get(&format!("/Items/{}", id(name)), t)["UserData"]["PlayCount"].as_i64().unwrap();
    let play = |name: &str, times: usize| (0..times).for_each(|_| assert_eq!(h.send("POST", &format!("/UserPlayedItems/{}", id(name)), json!({}), &ada).0, 200));
    assert_eq!(most(&ada), "");
    play("Low Tide 2", 1);
    play("Low Tide 1", 3);
    assert_eq!((most(&ada), count("Low Tide 1", &ada), count("Low Tide 2", &ada)), ("Low Tide 1,Low Tide 2".into(), 3, 1));
    // Everybody has their own, it is no place of a film, and nobody can bring one.
    let key = format!("heard|8|{}:1:{}", crate::web::watch::sid(&k.id), &id("Low Tide 1")[..16]);
    assert_eq!((h.record(&key), most(&t), count("Low Tide 1", &t)), (json!({"n": 3}), "".into(), 0));
    let mine = crate::rights::Rights { id: "ffffffffffffffff".into(), who: "8".into(), admin: false, app: true };
    assert_eq!((crate::rights::sees(&mine, &key, None), crate::rights::brought(&mine, &key, Some("{}"), None)), (crate::rights::Sees::Nothing, None));
    // Said by an app while it plays.
    let song = id("Low Tide 2");
    let say = |what: &str, secs: i64| assert_eq!(h.send("POST", &format!("/Sessions/Playing{what}"), json!({"ItemId": song, "PositionTicks": secs * 10_000_000}), &ada).0, 204);
    say("", 0);
    say("/Stopped", 200);
    assert_eq!(count("Low Tide 2", &ada), 1, "a jump to the end is not listening");
    assert_eq!(h.send("DELETE", &format!("/UserPlayedItems/{song}"), json!({}), &ada).0, 200);
    assert_eq!((most(&ada), h.names("/UserItems/Resume?mediaTypes=Audio", &ada)), ("Low Tide 1".into(), "".into()));
}
