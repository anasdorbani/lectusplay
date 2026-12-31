//! Podcasts, themes, short films and brought subtitles through `/media` and `/v1/library`, with a real library and feeds that are made up.

use super::tests::{At, ask};
use super::*;
use lectusplay_library::convert::{Inside, Stream, What};
use lectusplay_library::{Event, Library, Open, Probe};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::time::{Duration, Instant};

const TV: &str = "00112233aabbccdd";

/// Two podcasts: one with an episode for adults in it, and one that is only for adults.
fn feeds() -> String {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let at = format!("http://{}", l.local_addr().unwrap());
    let base = at.clone();
    let item = move |name: &str, more: &str| {
        format!(
            "<item><title>{name}</title><guid>{name}</guid><pubDate>01 Mar 2025 06:00:00 GMT</pubDate><itunes:duration>10:00</itunes:duration>{more}<enclosure url=\"{base}/{}.mp3\" type=\"audio/mpeg\"/></item>",
            name.replace(' ', "-")
        )
    };
    std::thread::spawn(move || {
        for mut s in l.incoming().flatten() {
            let (mut b, mut x) = (vec![], [0; 1]);
            while !b.ends_with(b"\r\n\r\n") && s.read(&mut x).unwrap_or(0) > 0 {
                b.push(x[0]);
            }
            let q = String::from_utf8(b).unwrap();
            let body = match q.split(' ').nth(1).unwrap_or("") {
                "/calm?key=secret" => format!("<rss><channel><title>Harbour Talk</title>{}{}</channel></rss>", item("Calm Sea", ""), item("Rude Gale", "<itunes:explicit>yes</itunes:explicit>")),
                "/rude" => format!("<rss><channel><title>Rude Hour</title><itunes:explicit>true</itunes:explicit>{}</channel></rss>", item("Bad Day", "")),
                p if p.ends_with(".mp3") => format!("sound of {p}"),
                _ => String::new(),
            };
            let _ = write!(s, "HTTP/1.1 200 X\r\nContent-Length: {}\r\n\r\n{body}", body.len());
        }
    });
    at
}
fn probe(p: &Path) -> Result<Inside, String> {
    let one = |what, codec: &str| Stream { what, codec: codec.into(), ..Stream::default() };
    let sound = p.extension().is_some_and(|e| e == "mp3");
    Ok(Inside { container: "x".into(), ms: 600_000, streams: if sound { vec![one(What::Audio, "mp3")] } else { vec![one(What::Video, "h264")] }, ..Inside::default() })
}
/// A Home with a real library: "films", and what else `make` puts into the folder.
fn real(name: &str, outside: &str, make: impl FnOnce(&Path)) -> (At, Arc<Library>) {
    let mut lib = None;
    let h = At::with(name, |d| {
        std::fs::create_dir_all(d.join("films")).unwrap();
        make(d);
        let probe = Probe { ready: Box::new(|| true), read: Box::new(probe), still: Arc::new(|_| None) };
        let l = Library::open_with(Open { dir: d.join("data/library"), films: vec![d.join("films")], outside: outside.into(), told: Box::new(|_: Event| {}) }, probe, 0).unwrap();
        l.begin();
        lib = Some(l.clone());
        Stock::new(l)
    });
    (h, lib.unwrap())
}
fn until(what: &str, f: impl Fn() -> bool) {
    let t = Instant::now();
    while !f() {
        assert!(t.elapsed() < Duration::from_secs(20), "waited in vain: {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}
/// A device of the whole home, a grown-up, and a child of 12.
fn people(h: &At) -> [String; 3] {
    let k = &h.home.keep;
    let all = k.join("", "", TV, "TV", "tv").unwrap();
    h.put("person|0", r#"{"name":"Mia","admin":true}"#);
    h.put("person|7", r#"{"name":"Tom"}"#);
    h.put("person|8", r#"{"name":"Ada"}"#);
    h.put("limit|8", r#"{"age":12}"#);
    let mut a = k.all();
    let (tom, ada) = (a.let_in("eeeeeeeeeeeeeeee", "Phone", "phone", "7").unwrap(), a.let_in("ffffffffffffffff", "Tablet", "tablet", "8").unwrap());
    [all, tom, ada]
}
/// `/v1/...` as the admin's page asks it.
fn own(h: &At, method: &str, path: &str, body: Value, token: &str) -> (u16, Value) {
    let b = if body.is_null() { String::new() } else { body.to_string() };
    let (code, all) = ask(h.port, &format!("{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nAuthorization: Bearer {token}\r\nContent-Length: {}\r\n\r\n{b}", b.len()));
    (code, serde_json::from_str(&all).unwrap_or(Value::Null))
}

#[test]
fn a_child_never_hears_of_what_is_for_adults() {
    let at = feeds();
    let (h, l) = real("podcasts", &at, |d| std::fs::create_dir_all(d.join("casts")).unwrap());
    let [all, tom, ada] = people(&h);
    let list = "/v1/library/podcasts";
    // Without a folder for them there is a sentence; only admins may ask at all.
    let calm = json!({"url": format!("{at}/calm?key=secret")});
    assert!(own(&h, "POST", list, calm.clone(), &all).1["why"].as_str().unwrap().contains("folder for podcasts"));
    let folder = own(&h, "POST", "/v1/library/folders", json!({"name": "Podcasts", "path": h.dir.join("casts"), "kind": "podcasts"}), &all).1["id"].as_str().unwrap().to_string();
    let harbour = own(&h, "POST", list, calm.clone(), &all).1["id"].as_str().unwrap().to_string();
    let rude = own(&h, "POST", list, json!({"url": format!("{at}/rude"), "folder": folder}), &all).1["id"].as_str().unwrap().to_string();
    for t in [&tom, &ada] {
        for (m, p, b) in
            [("GET", list.to_string(), Value::Null), ("POST", list.into(), calm.clone()), ("PUT", format!("{list}/{rude}"), calm.clone()), ("DELETE", format!("{list}/{rude}"), Value::Null)]
        {
            assert_eq!(own(&h, m, &p, b, t), (403, json!({"why": "own"})), "{m} {p}");
        }
    }
    let known = own(&h, "GET", list, Value::Null, &all).1;
    assert_eq!((known["podcasts"].as_array().unwrap().len(), known["podcasts"][0]["url"].as_str().unwrap().contains("secret")), (2, true));
    // Nobody finds the address of the feed anywhere else.
    assert!(!h.raw(&format!("/Items/{harbour}"), &all).1.contains("secret"));
    assert_eq!((own(&h, "POST", list, calm, &all).0, own(&h, "POST", list, json!({}), &all).0, own(&h, "DELETE", &format!("{list}/no"), Value::Null, &all).0), (400, 400, 400));

    let inside = |p: &str| format!("/Items?parentId={p}&sortBy=SortName");
    assert_eq!((h.names(&inside(&folder), &tom), h.names(&inside(&harbour), &tom)), ("Harbour Talk,Rude Hour".into(), "Calm Sea,Rude Gale".into()));
    let number = |name: &str| l.shelf().items.iter().find(|i| i.name() == name).unwrap().id.clone();
    let (sea, gale, bad) = (number("Calm Sea"), number("Rude Gale"), number("Bad Day"));
    let one = h.get(&format!("/Items/{sea}"), &tom);
    assert_eq!(
        (one["Type"].as_str(), one["MediaType"].as_str(), one["LectusKind"].as_str(), one["SeriesId"].as_str(), one["SeriesName"].as_str(), one["LectusHere"].as_bool(), one["RunTimeTicks"].as_i64()),
        (Some("AudioBook"), Some("Audio"), Some("PodcastEpisode"), Some(harbour.as_str()), Some("Harbour Talk"), Some(false), Some(6_000_000_000))
    );
    let view = h.get("/UserViews", &tom);
    assert!(view["Items"].as_array().unwrap().iter().any(|v| v["LectusKind"] == "podcasts" && v["CollectionType"] == "books"));

    let hidden = |t: &str| {
        let mut told = 0;
        for q in [
            "/Items?recursive=true".to_string(),
            "/Items?recursive=true&includeItemTypes=AudioBook,Folder".into(),
            "/Items?recursive=true&includeItemTypes=Podcast,PodcastEpisode".into(),
            "/Items?recursive=true&searchTerm=rude".into(),
            "/Items?recursive=true&searchTerm=bad".into(),
            format!("/Items?ids={sea},{gale},{bad},{rude}"),
            inside(&folder),
            inside(&harbour),
            format!("/Items/Latest?parentId={folder}"),
            "/Items/Latest?includeItemTypes=PodcastEpisode".into(),
            "/Items/Suggestions".into(),
            "/Search/Hints?searchTerm=rude".into(),
            "/Search/Hints?searchTerm=bad".into(),
            "/UserItems/Resume".into(),
            "/Shows/NextUp".into(),
            "/Podcasts/Kept".into(),
            "/Studios".into(),
            "/Playlists".into(),
            format!("/Items/{sea}/Similar"),
            format!("/Items/{harbour}"),
            format!("/Items/{sea}/PlaybackInfo"),
        ] {
            let (_, body) = h.raw(&q, t);
            let has = |b: &str| ["Rude", "Bad Day", gale.as_str(), bad.as_str(), rude.as_str()].iter().any(|w| b.contains(w));
            told += has(&h.raw(&q, &tom).1) as u32;
            assert!(!has(&body), "{q}: {body}");
        }
        // The same questions do tell a grown-up of them.
        assert!(told >= 11, "{told}");
        for i in [&gale, &bad, &rude] {
            for q in ["", "/PlaybackInfo", "/Download", "/File", "/Similar", "/Ancestors", "/Images/Primary", "/ThemeMedia", "/Intros", "/InstantMix"] {
                assert_eq!(h.raw(&format!("/Items/{i}{q}"), t).0, 404, "{q}");
            }
            for q in ["fetch", "stream", "stream.mp3", "universal", "lyrics", "master.m3u8"] {
                assert_eq!(h.raw(&format!("/Audio/{i}/{q}"), t).0, 404, "{q}");
            }
            assert_eq!((h.raw(&format!("/Videos/{i}/stream?static=true"), t).0, h.raw(&format!("/Items?parentId={i}"), t).0), (404, 404));
            for (m, q) in [
                ("POST", format!("/Audio/{i}/Fetch")),
                ("POST", format!("/Audio/{i}/Keep")),
                ("DELETE", format!("/Audio/{i}/Keep")),
                ("POST", format!("/UserPlayedItems/{i}")),
                ("POST", format!("/UserFavoriteItems/{i}")),
            ] {
                assert_eq!(h.send(m, &q, Value::Null, t), (404, json!({"why": "item"})), "{m} {q}");
            }
        }
    };
    hidden(&ada);
    assert_eq!((h.names(&inside(&folder), &ada), h.names(&inside(&harbour), &ada)), ("Harbour Talk".into(), "Calm Sea".into()));
    assert_eq!((h.get(&format!("/Items/{harbour}"), &ada)["ChildCount"].as_i64(), h.get(&format!("/Items/{harbour}"), &tom)["ChildCount"].as_i64()), (Some(1), Some(2)));
    // The child asked for them in vain: nothing came because of that.
    assert_eq!((l.episode(&gale), l.episode(&bad)), (lectusplay_library::Fetch::No, lectusplay_library::Fetch::No));

    // Others play and keep them. Then they are files, and still nothing for the child.
    let fetch = |i: &str| format!("/Audio/{i}/Fetch");
    assert_eq!(h.get(&fetch(&bad), &tom), json!({"State": "no"}));
    assert_eq!(h.send("POST", &fetch(&bad), Value::Null, &tom).0, 200);
    until("an episode", || h.get(&fetch(&bad), &tom)["State"] == "here");
    // An app that only knows Jellyfin just plays it.
    let info = h.get(&format!("/Items/{gale}/PlaybackInfo"), &tom);
    assert_eq!(info["MediaSources"].as_array().unwrap().len(), 1, "{info}");
    assert_eq!(h.raw(&format!("/Audio/{gale}/stream?static=true"), &tom), (200, "sound of /Rude-Gale.mp3".into()));
    for (i, t) in [(&gale, &tom), (&sea, &tom), (&sea, &ada)] {
        assert_eq!(h.send("POST", &format!("/Audio/{i}/Keep"), Value::Null, t), (200, json!({"Kept": true})));
    }
    until("the kept one", || h.get(&fetch(&sea), &ada)["State"] == "here");
    h.send("POST", "/Sessions/Playing/Progress", json!({"ItemId": bad, "PositionTicks": 2_000_000_000i64}), &tom);
    hidden(&ada);
    // Each has their own list, also when a device of the whole home asks for them.
    assert_eq!(
        (h.names("/Podcasts/Kept?sortBy=SortName", &ada), h.get("/Podcasts/Kept", &tom)["TotalRecordCount"].as_i64(), h.names("/Podcasts/Kept?userId=8", &all)),
        ("Calm Sea".into(), Some(2), "Calm Sea".into())
    );
    assert_eq!(h.raw("/Podcasts/Kept?userId=7", &ada).0, 403);
    assert_eq!(h.send("DELETE", &format!("/Audio/{sea}/Keep"), Value::Null, &ada), (200, json!({"Kept": false})));
    assert_eq!((h.names("/Podcasts/Kept", &ada), l.keepers(&sea).into_iter().collect::<Vec<_>>()), (String::new(), vec!["7".to_string()]));
    // The device of the whole home, when the child watches there.
    assert_eq!(h.names(&format!("{}&userId=8", inside(&harbour)), &all), "Calm Sea");
    assert_eq!(h.raw(&format!("/Audio/{gale}/stream?static=true&userId=8"), &all).0, 404);
    assert_eq!(own(&h, "DELETE", &format!("{list}/{rude}"), Value::Null, &all).0, 200);
    assert_eq!(h.raw(&format!("/Items/{bad}"), &tom).0, 404);
    l.stop();
}

#[test]
fn what_goes_with_a_film() {
    let (h, l) = real("around", "http://127.0.0.1:9", |d| {
        for f in ["films/Fog (1950)/Fog (1950) - Director's Cut.mkv", "films/Fog (1950)/theme.mp3", "films/Lamps (1960)/Lamps (1960).mkv", "shorts/Tiny.mkv"] {
            std::fs::create_dir_all(d.join(f).parent().unwrap()).unwrap();
            std::fs::write(d.join(f), f).unwrap();
        }
    });
    let [all, tom, ada] = people(&h);
    let shorts = l.add_folder("Shorts", &h.dir.join("shorts").to_string_lossy(), FolderKind::Home).unwrap().id;
    until("the films", || {
        let s = l.shelf();
        s.items.iter().filter(|i| matches!(i.name(), "Fog" | "Lamps" | "Tiny")).count() == 3 && s.items.iter().flat_map(|i| &i.files).all(|f| f.inside.ms > 0)
    });
    let number = |name: &str| l.shelf().items.iter().find(|i| i.name() == name).unwrap().id.clone();
    let (fog, lamps) = (number("Fog"), number("Lamps"));
    // What sets a version apart is its name; one without anything is called as its file.
    let source = |i: &str| h.get(&format!("/Items/{i}"), &all)["MediaSources"][0]["Name"].as_str().unwrap().to_string();
    assert!(source(&fog).starts_with("Director's cut") && source(&lamps).starts_with("Lamps"), "{} {}", source(&fog), source(&lamps));

    // Off at first.
    let theme = format!("/Items/{fog}/ThemeMedia");
    assert_eq!((h.get(&theme, &all)["ThemeSongsResult"]["TotalRecordCount"].as_i64(), h.names(&format!("/Items/{fog}/Intros"), &all)), (Some(0), String::new()));
    l.set_settings(json!({"themes": true, "before": shorts})).unwrap();
    let j = h.get(&theme, &all);
    assert_eq!(
        (j["ThemeSongsResult"]["Items"][0]["Type"].as_str(), j["ThemeSongsResult"]["OwnerId"].as_str(), j["ThemeVideosResult"]["TotalRecordCount"].as_i64()),
        (Some("Audio"), Some(fog.as_str()), Some(0)),
        "{j}"
    );
    let song = j["ThemeSongsResult"]["Items"][0]["Id"].as_str().unwrap();
    assert_eq!(h.raw(&format!("/Audio/{song}/stream?static=true"), &all).0, 200);
    assert_eq!((h.names(&format!("/Items/{fog}/ThemeSongs"), &all).is_empty(), h.names(&format!("/Items/{lamps}/ThemeSongs"), &all).is_empty()), (false, true));
    assert_eq!(h.get(&format!("/Items/{fog}/SpecialFeatures"), &all), json!([]));
    assert_eq!(h.names(&format!("/Items/{fog}/Intros"), &all), "Tiny");
    // Somebody who may not see that folder gets none.
    h.put("limit|8", &format!(r#"{{"groups":{{"{}:1":{{"mode":"not","ids":["{shorts}"]}}}}}}"#, crate::web::watch::sid(&h.home.keep.id)));
    assert_eq!(h.names(&format!("/Items/{fog}/Intros"), &ada), "");

    // Subtitles: base64 of a small SRT file.
    let srt = "1\n00:00:01,000 --> 00:00:02,000\nFog.\n";
    let data = "MQowMDowMDowMSwwMDAgLS0+IDAwOjAwOjAyLDAwMApGb2cuCg==";
    let to = format!("/Videos/{fog}/Subtitles");
    let b = json!({"Language": "fr", "Name": "From Tom", "Data": data});
    assert_eq!(
        (h.send("POST", &to, b.clone(), &ada), h.send("POST", &to, json!({"Data": "aGVsbG8="}), &tom).0, h.send("POST", &to, json!({"Data": "**"}), &tom).0),
        ((403, json!({"why": "own"})), 400, 400)
    );
    assert_eq!(h.send("POST", &to, b, &tom).0, 204);
    let words = || h.get(&format!("/Items/{fog}/PlaybackInfo"), &all)["MediaSources"][0].clone();
    let l1 = words()["MediaStreams"].as_array().unwrap().iter().find(|s| s["Type"] == "Subtitle").cloned().unwrap();
    assert_eq!((l1["Title"].as_str(), l1["IsExternal"].as_bool()), (Some("From Tom"), Some(true)), "{l1}");
    let n = l1["Index"].as_i64().unwrap();
    assert_eq!(h.raw(&format!("/Videos/{fog}/{}/Subtitles/{n}/0/Stream.srt", words()["Id"].as_str().unwrap()), &all), (200, srt.into()));
    assert_eq!((h.send("DELETE", &format!("{to}/{n}"), Value::Null, &ada).0, h.send("DELETE", &format!("{to}/0"), Value::Null, &tom).0), (403, 404));
    assert_eq!(h.send("DELETE", &format!("{to}/{n}"), Value::Null, &tom).0, 204);
    assert!(!words()["MediaStreams"].as_array().unwrap().iter().any(|s| s["Type"] == "Subtitle"));
    l.stop();
}
