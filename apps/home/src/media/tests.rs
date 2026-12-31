//! A whole Home over the network with a shelf made by hand.

use super::item::tag_of;
use super::*;
use crate::keep::Keep;
use crate::records::Json;
use crate::web::{listen, serve};
use lectusplay_library::convert::{Chapter, Inside, Range, Stream, What};
use lectusplay_library::know::{Facts, Job, Look, Picture, Role, Sort};
use lectusplay_library::{Beside, File, Folder, Item, Mark, Shelf};
use std::collections::HashMap;
use std::sync::atomic::AtomicBool;

pub fn id(n: &str) -> String {
    named("test", n)
}
pub fn item(sort: Sort, name: &str, folder: &str) -> Item {
    Item { id: id(name), sort, folder: folder.into(), facts: Facts { name: Some(name.into()), ..Facts::default() }, added: 1_700_000_000, ..Item::default() }
}
pub fn film(way: &str) -> File {
    let video = Stream { index: 0, what: What::Video, codec: "hevc".into(), wide: 3840, high: 1600, fps: 24., bits: 10, range: Range::Hdr10, shape: 1., default: true, ..Stream::default() };
    let sound = |index, language: &str, default| Stream {
        index,
        what: What::Audio,
        codec: "ac3".into(),
        language: language.into(),
        channels: 6,
        rate: 48000,
        layout: "5.1".into(),
        default,
        ..Stream::default()
    };
    let words = Stream { index: 3, what: What::Subtitle, codec: "hdmv_pgs_subtitle".into(), language: "fre".into(), ..Stream::default() };
    let font = Stream { index: 4, what: What::Attachment, codec: "ttf".into(), title: "a.ttf".into(), ..Stream::default() };
    let inside = Inside {
        container: "matroska".into(),
        ms: 90_000,
        bitrate: 5_000_000,
        streams: vec![video, sound(1, "eng", false), sound(2, "fre", true), words, font],
        chapters: vec![Chapter { ms: 30_000, name: "Two".into() }],
        tags: vec![],
    };
    File { id: id(way), way: way.into(), size: 9, changed: 1_700_000_000, inside, ..File::default() }
}
pub fn picture(look: Look, at: &str) -> Picture {
    Picture { look, at: at.into(), wide: 200, high: 300, ..Picture::default() }
}

/// In the order of names, with the maps the library makes.
fn shelf(mut items: Vec<Item>, folders: Vec<Folder>) -> Shelf {
    items.sort_by_key(|i| i.name().to_string());
    let (mut by_id, mut inside) = (HashMap::new(), HashMap::<String, Vec<usize>>::new());
    for (n, i) in items.iter().enumerate() {
        for k in [&i.id, &i.old].into_iter().chain(i.files.iter().flat_map(|f| [&f.id].into_iter().chain(f.rest.iter().map(|r| &r.id)))).filter(|k| !k.is_empty()) {
            by_id.entry(k.clone()).or_insert(n);
            if k.len() == 32 {
                by_id.entry(k[..16].into()).or_insert(n);
            }
        }
        if !i.parent.is_empty() {
            inside.entry(i.parent.clone()).or_default().push(n);
        }
    }
    Shelf { rev: 1, folders, items: items.into_iter().map(Arc::new).collect(), by_id: Arc::new(by_id), inside: Arc::new(inside), ..Shelf::default() }
}

/// The code and the body, without the head.
pub fn ask(port: u16, q: &str) -> (u16, String) {
    let (code, all) = crate::web::tests::ask(port, q);
    (code, all.split_once("\r\n\r\n").map(|x| x.1.to_string()).unwrap_or_default())
}

/// Two folders with a few files in them.
pub fn stock(d: &std::path::Path, items: Vec<Item>, others: bool) -> Stock {
    std::fs::create_dir_all(d.join("films/sub")).unwrap();
    let all: [(&str, &[u8]); 4] = [("gate.mkv", b"0123456789"), ("sub/gate cut.mkv", b"the other"), ("gate.en.srt", b"1\n"), ("p.jpg", b"\xff\xd8\xffpicture")];
    for (f, b) in all.into_iter().filter(|x| !d.join("films").join(x.0).exists()) {
        std::fs::write(d.join("films").join(f), b).unwrap();
    }
    let folder = |id: &str, kind| Folder { id: id.into(), name: format!("The {id}"), path: d.join(if id == "films" { "films" } else { "shows" }).to_string_lossy().into(), kind, fixed: false };
    std::fs::create_dir_all(d.join("shows")).unwrap();
    Stock::by_hand(shelf(items, vec![folder("films", FolderKind::Mixed), folder("0a1b2c3d", FolderKind::Shows)]), Some(d.join("films/p.jpg")), others)
}

pub struct At {
    pub port: u16,
    pub home: Arc<Home>,
    pub dir: PathBuf,
}
impl At {
    pub fn open(name: &str, items: Vec<Item>, others: bool) -> At {
        At::with(name, |d| stock(d, items, others))
    }
    pub fn with(name: &str, stock: impl FnOnce(&std::path::Path) -> Stock) -> At {
        let d = std::env::temp_dir().join(format!("lp-media-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let keep = Keep::open(&d.join("data"), "x").unwrap();
        let home = Arc::new(Home::new(keep, None, &d.join("data")));
        assert!(home.library.set(stock(&d)).is_ok());
        let l = listen(0).unwrap();
        let port = l.local_addr().unwrap().port();
        let h = home.clone();
        std::thread::spawn(move || serve(l, h, &AtomicBool::new(false)));
        At { port, home, dir: d }
    }
    pub fn raw(&self, q: &str, token: &str) -> (u16, String) {
        ask(self.port, &format!("GET /media{q} HTTP/1.1\r\nHost: 127.0.0.1\r\nAuthorization: Bearer {token}\r\n\r\n"))
    }
    pub fn get(&self, q: &str, token: &str) -> Value {
        let (code, body) = self.raw(q, token);
        assert_eq!(code, 200, "{q}: {body}");
        serde_json::from_str(&body).unwrap()
    }
    pub fn names(&self, q: &str, token: &str) -> String {
        let j = self.get(q, token);
        j["Items"].as_array().unwrap().iter().map(|i| i["Name"].as_str().unwrap()).collect::<Vec<_>>().join(",")
    }
    pub fn send(&self, method: &str, q: &str, body: Value, token: &str) -> (u16, Value) {
        let b = if body.is_null() { String::new() } else { body.to_string() };
        let (code, all) = ask(self.port, &format!("{method} /media{q} HTTP/1.1\r\nHost: 127.0.0.1\r\nAuthorization: Bearer {token}\r\nContent-Length: {}\r\n\r\n{b}", b.len()));
        (code, serde_json::from_str(&all).unwrap_or(Value::Null))
    }
    pub fn record(&self, k: &str) -> Value {
        self.home.keep.value(k).map_or(Value::Null, |v| serde_json::from_str(&v).unwrap())
    }
    pub fn put(&self, k: &str, v: &str) {
        self.home.keep.write(&[(k.into(), Json::read(v).unwrap())]).unwrap();
    }
}
impl Drop for At {
    fn drop(&mut self) {
        self.home.keep.end();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

pub fn items() -> Vec<Item> {
    let mut gate = item(Sort::Movie, "The Copper Gate", "films");
    gate.files = vec![film("gate.mkv"), File { edition: "Long cut".into(), ..film("sub/gate cut.mkv") }];
    gate.id = gate.files[0].id.clone();
    gate.files[0].beside = vec![Beside { way: "gate.en.srt".into(), codec: "srt".into(), language: "eng".into(), ..Beside::default() }];
    gate.files[0].marks = vec![Mark { what: "intro".into(), from: 1000, to: 5000, by: "hand".into() }, Mark { what: "strange".into(), from: 1, to: 2, ..Mark::default() }];
    let who = |name: &str, job, picture: &str| Role { name: name.into(), job, picture: picture.into(), part: "Somebody".into(), ..Role::default() };
    gate.facts = Facts {
        about: Some("A gate.".into()),
        year: Some(1994),
        date: Some("1994-05-01".into()),
        rating: Some(7.4),
        age: Some("PG-13".into()),
        genres: vec!["Drama".into()],
        people: vec![who("Ann Ode", Job::Actor, "file:x"), who("Bo Lind", Job::Director, "")],
        pictures: vec![picture(Look::Poster, "file:a"), picture(Look::Backdrop, "file:b"), picture(Look::Backdrop, "file:c")],
        ids: [("tmdb".to_string(), "12".to_string())].into(),
        from: vec!["TMDB".into()],
        marks: vec![
            lectusplay_library::know::Mark { from: "TMDB".into(), mark: 8.2, of: 10., votes: 2900 },
            lectusplay_library::know::Mark { from: "Rotten Tomatoes".into(), mark: 97., of: 100., votes: 0 },
        ],
        awards: vec![lectusplay_library::know::Award { name: "Golden Lantern".into(), year: 1995, won: true }],
        ..gate.facts
    };
    let mut river = item(Sort::Movie, "Élan of a River", "films");
    river.files = vec![film("river.mkv")];
    river.facts.age = Some("R".into());
    river.facts.year = Some(2001);
    river.facts.people = vec![who("ann ode", Job::Director, "")];
    let mut plain = item(Sort::Video, "Birthday", "films");
    plain.added = 1_800_000_000;
    let mut extra = item(Sort::Extra, "A trailer", "films");
    (extra.parent, extra.extra) = (gate.id.clone(), "trailer".into());
    let mut show = item(Sort::Show, "Lanterns", "0a1b2c3d");
    show.old = "lanterns".into();
    show.facts.age = Some("TV-Y7".into());
    show.facts.pictures = vec![picture(Look::Poster, "file:d")];
    let season = |n: i32| {
        let mut s = item(Sort::Season, &format!("Season {n}"), "0a1b2c3d");
        (s.parent, s.show) = (show.id.clone(), show.id.clone());
        s.facts.season = Some(n);
        s
    };
    let episode = |s: i32, n: i32| {
        let mut e = item(Sort::Episode, &format!("Part {s}.{n}"), "0a1b2c3d");
        (e.parent, e.show) = (id(&format!("Season {s}")), show.id.clone());
        (e.facts.season, e.facts.number) = (Some(s), Some(n));
        e.files = vec![film(&format!("{s}x{n}.mkv"))];
        e
    };
    let mut set = item(Sort::Collection, "Gates", "");
    set.members = vec![gate.id.clone()];
    vec![season(0), season(1), season(2), episode(1, 1), episode(1, 2), episode(2, 1), episode(0, 1), gate, river, plain, extra, set, show]
}

/// The tag of its poster.
pub fn poster(home: &Home, id: &str) -> String {
    let x = home.library.get().unwrap().now();
    tag_of(home, x.shelf.find(id).unwrap(), Look::Poster, 0).unwrap()
}

#[test]
fn who_may_ask() {
    let h = At::open("who", items(), false);
    let k = &h.home.keep;
    let admin = k.join("", "", "00112233aabbccdd", "TV", "tv").unwrap();
    h.put("person|0", r#"{"name":"Mia","admin":true}"#);
    h.put("person|7", r#"{"name":"Leo","kids":true}"#);
    h.put("person|8", r#"{"name":"Ada"}"#);
    let child = k.all().let_in("ffffffffffffffff", "Tablet", "tablet", "7").unwrap();
    let hello = ask(h.port, "GET /v1/hello HTTP/1.1\r\n\r\n").1;
    assert!(hello.contains("\"library\":true"), "{hello}");
    let public = h.get("/System/Info/Public", "");
    assert_eq!((public["LectusPlay"].as_str(), public["ProductName"].as_str()), (Some(env!("CARGO_PKG_VERSION")), Some("LectusPlay Home")));
    for q in ["/UserViews", "/Items?recursive=true", "/Shows/lanterns/Episodes", &format!("/Items/{}", id("gate.mkv")), &format!("/Videos/{}/stream", id("gate.mkv")), "/nothing"] {
        assert_eq!((h.raw(q, "").0, h.raw(q, &"0".repeat(32)).0), (401, 401), "{q}");
    }
    // In all the ways that apps say it.
    for (head, q) in [
        (format!("Authorization: MediaBrowser Client=\"x\", Device=\"a%2C b\", Token=\"{admin}\""), String::new()),
        (format!("Authorization: MediaBrowser Token={admin}"), String::new()),
        (format!("X-Emby-Token: {admin}"), String::new()),
        (format!("X-Emby-Authorization: Emby Client=x, Token=\"{admin}\""), String::new()),
        ("X: y".into(), format!("?ApiKey={admin}")),
        ("X: y".into(), format!("?api_key={admin}")),
        ("X: y".into(), format!("?token={admin}")),
    ] {
        assert_eq!(ask(h.port, &format!("GET /media/userviews{q} HTTP/1.1\r\n{head}\r\n\r\n")).0, 200, "{head}{q}");
    }
    // A child: nothing above 12, and only as themselves.
    let all = "recursive=true&includeItemTypes=Movie,Series,Video,BoxSet";
    assert_eq!(h.names(&format!("/Items?{all}"), &admin), "Birthday,Gates,Lanterns,The Copper Gate,Élan of a River");
    assert_eq!(h.names(&format!("/Items?{all}"), &child), "Birthday,Lanterns");
    assert_eq!(h.names(&format!("/Items?{all}&userId=7"), &admin), "Birthday,Lanterns");
    assert_eq!((h.raw("/Items?userId=0", &child).0, h.raw("/Items?userId=8", &child).0, h.raw("/Items?userId=9", &admin).0, h.raw("/Items?userId=../x", &admin).0), (403, 403, 404, 400));
    let gate = id("gate.mkv");
    for q in [
        format!("/Items/{gate}"),
        format!("/Videos/{gate}/stream"),
        format!("/Items/{gate}/PlaybackInfo"),
        format!("/Items/{gate}/LocalTrailers"),
        format!("/Items/{}", id("A trailer")),
        format!("/Items?parentId={}", id("Gates")),
        format!("/Items/{gate}/Images/Primary"),
        format!("/Items/{}", named("person", "Ann Ode")),
    ] {
        assert_eq!(h.raw(&q, &child).0, 404, "{q}");
    }
    assert_eq!(h.get(&format!("/Items?ids={gate}"), &child)["TotalRecordCount"], 0);
    // Folders and services that the admin took away; what cannot be read shows nothing.
    let sid = crate::web::watch::sid(&k.id);
    h.put("limit|8", &format!(r#"{{"groups":{{"{sid}:1":{{"mode":"not","ids":["films"]}}}}}}"#));
    assert_eq!((h.names("/UserViews?userId=8", &admin), h.names(&format!("/Items?{all}&userId=8"), &admin)), ("The 0a1b2c3d".into(), "Lanterns".into()));
    h.put("limit|8", &format!(r#"{{"groups":{{"{sid}:1":{{"mode":"only","ids":["films"]}}}},"age":12,"unrated":false}}"#));
    assert_eq!((h.names("/UserViews?userId=8", &admin), h.names(&format!("/Items?{all}&userId=8"), &admin)), ("The films".into(), "".into()));
    h.put("limit|8", r#"{"services":["aaaa"]}"#);
    assert_eq!((h.names("/UserViews?userId=8", &admin), h.names(&format!("/Items?{all}&userId=8"), &admin)), ("".into(), "".into()));
    // An app made for Jellyfin gets no further than /media, and only while such apps are wanted.
    let app = k.all().let_app_in("eeeeeeeeeeeeeeee", "Kodi", "tv", "0", "Kodi 21").unwrap();
    assert_eq!((h.raw("/UserViews", &app).0, ask(h.port, &format!("GET /v1/devices HTTP/1.1\r\nAuthorization: Bearer {app}\r\n\r\n")).0), (401, 401));
    // Another page in a browser at home.
    assert_eq!(ask(h.port, &format!("GET /media/UserViews HTTP/1.1\r\nHost: 127.0.0.1\r\nOrigin: http://evil.example\r\nAuthorization: Bearer {admin}\r\n\r\n")).0, 403);
}

#[test]
fn other_apps() {
    let h = At::open("others", items(), true);
    let app = h.home.keep.all().let_app_in("eeeeeeeeeeeeeeee", "Kodi", "tv", "", "Kodi 21").unwrap();
    assert_eq!(h.get("/System/Info/Public", "")["ProductName"], "Jellyfin Server");
    assert_eq!((h.raw("/UserViews", &app).0, ask(h.port, &format!("GET /v1/devices HTTP/1.1\r\nAuthorization: Bearer {app}\r\n\r\n")).0), (200, 401));
}

#[test]
fn lists() {
    let h = At::open("lists", items(), false);
    let t = h.home.keep.join("", "", "00112233aabbccdd", "TV", "tv").unwrap();
    let n = |q: &str| h.names(&format!("/Items?recursive=true&{q}"), &t);
    let v = h.get("/UserViews", &t);
    assert_eq!((v["Items"][0]["LectusFolder"].as_str(), v["Items"][0].get("CollectionType"), v["Items"][1]["CollectionType"].as_str()), (Some("films"), None, Some("tvshows")));
    assert_eq!(h.names("/Items", &t), "The films,The 0a1b2c3d");
    assert_eq!(n("includeItemTypes=Movie"), "The Copper Gate,Élan of a River");
    assert_eq!(n("IncludeItemTypes=movie&SortBy=ProductionYear&SortOrder=Descending"), "Élan of a River,The Copper Gate");
    assert_eq!(n("includeItemTypes=Movie,Video&sortBy=DateCreated,SortName&sortOrder=Descending"), "Birthday,Élan of a River,The Copper Gate");
    assert_eq!(n("includeItemTypes=Episode&sortBy=SeriesSortName,ParentIndexNumber,IndexNumber"), "Part 1.1,Part 1.2,Part 2.1,Part 0.1");
    assert_eq!(
        (n("searchTerm=elan"), n("searchTerm=GATE&includeItemTypes=Movie,BoxSet"), n("nameStartsWith=C&includeItemTypes=Movie")),
        ("Élan of a River".into(), "Gates,The Copper Gate".into(), "The Copper Gate".into())
    );
    assert_eq!(
        (n("genres=drama"), n(&format!("genreIds={}", named("genre", "Drama"))), n("genres=Nothing"), n("years=2001,1950")),
        ("The Copper Gate".into(), "The Copper Gate".into(), "".into(), "Élan of a River".into())
    );
    let ann = named("person", "Ann Ode");
    assert_eq!(n(&format!("personIds={ann}&includeItemTypes=Movie,Series&sortBy=ProductionYear&sortOrder=Descending&limit=200")), "Élan of a River,The Copper Gate");
    // Nobody is named, so nothing was seen; and what is missing is not in the library.
    assert_eq!((n("filters=IsPlayed"), n("isMissing=true")), (String::new(), String::new()));
    // Folders by both of their numbers, and what is in something.
    assert_eq!(
        (n("parentId=films&includeItemTypes=Series,Movie"), n(&format!("parentId={}&includeItemTypes=Series,Movie", named("folder", "0a1b2c3d")))),
        ("The Copper Gate,Élan of a River".into(), "Lanterns".into())
    );
    assert_eq!(h.names("/Items?parentId=0a1b2c3d", &t), "Lanterns");
    assert_eq!(h.names(&format!("/Items?parentId={}", id("Gates")), &t), "The Copper Gate");
    assert_eq!((h.names("/Items?parentId=lanterns&sortBy=IndexNumber", &t), h.raw(&format!("/Items?parentId={}", id("no")), &t).0), ("Season 0,Season 1,Season 2".into(), 404));
    // Pages.
    let p = h.get("/Items?recursive=true&includeItemTypes=Episode&startIndex=1&limit=2", &t);
    assert_eq!((p["TotalRecordCount"].as_u64(), p["StartIndex"].as_u64(), p["Items"].as_array().unwrap().len()), (Some(4), Some(1), 2));
    assert_eq!(h.get("/Items?recursive=true&startIndex=99999999999&limit=0", &t)["Items"].as_array().unwrap().len(), 0);
    assert_eq!(n("ids=../../etc/passwd,,%00&sortBy=Random,x&sortOrder=y"), "");
    // Any of its numbers.
    let gate = id("gate.mkv");
    for i in [gate.clone(), gate[..16].into(), gate.to_uppercase(), format!("{}-{}-{}-{}-{}", &gate[..8], &gate[8..12], &gate[12..16], &gate[16..20], &gate[20..]), id("sub/gate cut.mkv")] {
        assert_eq!(h.get(&format!("/Items/{i}"), &t)["Id"], gate.as_str(), "{i}");
    }
}

#[test]
fn one_item() {
    let h = At::open("one", items(), false);
    let t = h.home.keep.join("", "", "00112233aabbccdd", "TV", "tv").unwrap();
    let g = h.get(&format!("/Items/{}", id("gate.mkv")), &t);
    let small = &h.get("/Items?recursive=true&includeItemTypes=Movie&limit=1", &t)["Items"][0];
    assert!(small.get("Overview").is_none() && small.get("MediaSources").is_none(), "only when asked for");
    assert_eq!(
        (g["Overview"].as_str(), g["CommunityRating"].as_f64(), g["PremiereDate"].as_str(), g["RunTimeTicks"].as_i64()),
        (Some("A gate."), Some(7.4), Some("1994-05-01T00:00:00.0000000Z"), Some(900_000_000))
    );
    assert_eq!(
        (g["LectusFolder"].as_str(), g["LocalTrailerCount"].as_i64(), g["Chapters"][0]["StartPositionTicks"].as_i64(), g["ProviderIds"]["Tmdb"].as_str()),
        (Some("films"), Some(1), Some(300_000_000), Some("12"))
    );
    assert_eq!((g["People"][0]["Type"].as_str(), g["People"][1]["Type"].as_str(), g["People"][1].get("PrimaryImageTag")), (Some("Actor"), Some("Director"), None));
    assert_eq!((g["ExternalUrls"][0]["Url"].as_str(), g["BackdropImageTags"].as_array().unwrap().len()), (Some("https://www.themoviedb.org/movie/12"), 2));
    let s = g["MediaSources"].as_array().unwrap();
    assert_eq!(
        (s.len(), s[0]["Id"].as_str(), s[1]["LectusEdition"].as_str(), s[0]["Container"].as_str(), s[0]["DefaultAudioStreamIndex"].as_i64()),
        (2, Some(id("gate.mkv").as_str()), Some("Long cut"), Some("mkv"), Some(2))
    );
    let m = s[0]["MediaStreams"].as_array().unwrap();
    assert_eq!(m.iter().map(|m| (m["Type"].as_str().unwrap(), m["Index"].as_i64().unwrap())).collect::<Vec<_>>(), [("Video", 0), ("Audio", 1), ("Audio", 2), ("Subtitle", 3), ("Subtitle", 5)]);
    assert_eq!(
        (m[0]["VideoRangeType"].as_str(), m[3]["IsTextSubtitleStream"].as_bool(), m[4]["Codec"].as_str(), m[4]["IsExternal"].as_bool()),
        (Some("HDR10"), Some(false), Some("subrip"), Some(true))
    );
    // What apps fail on when it is not there.
    let must = [
        ("item", &g, "Id Type MediaType Name ServerId ImageTags BackdropImageTags"),
        (
            "source",
            &s[0],
            "Protocol Type IsRemote ReadAtNativeFramerate IgnoreDts IgnoreIndex GenPtsInput SupportsTranscoding SupportsDirectStream SupportsDirectPlay IsInfiniteStream UseMostCompatibleTranscodingProfile RequiresOpening RequiresClosing RequiresLooping SupportsProbing TranscodingSubProtocol HasSegments",
        ),
        (
            "stream",
            &m[2],
            "VideoRange VideoRangeType AudioSpatialFormat IsInterlaced IsDefault IsForced IsHearingImpaired IsOriginal Type Index IsExternal IsTextSubtitleStream SupportsExternalStream",
        ),
        (
            "beside",
            &m[4],
            "VideoRange VideoRangeType AudioSpatialFormat IsInterlaced IsDefault IsForced IsHearingImpaired IsOriginal Type Index IsExternal IsTextSubtitleStream SupportsExternalStream",
        ),
        ("person", &g["People"][0], "Id Type Name"),
        ("chapter", &g["Chapters"][0], "StartPositionTicks ImageDateModified"),
    ];
    for (what, j, l) in must {
        for k in l.split(' ') {
            assert!(j.get(k).is_some_and(|v| !v.is_null()), "{what} without {k}");
        }
    }
    // Marks and awards only come to who asks for them by name: other apps don't know them.
    assert!(g.get("LectusMarks").is_none() && g.get("LectusAwards").is_none());
    let deep = h.get(&format!("/Items/{}?fields=LectusMarks,LectusAwards", id("gate.mkv")), &t);
    assert_eq!(deep["LectusMarks"], json!([{"From": "TMDB", "Mark": 8.2, "Of": 10.0, "Votes": 2900}, {"From": "Rotten Tomatoes", "Mark": 97.0, "Of": 100.0, "Votes": 0}]));
    assert_eq!(deep["LectusAwards"], json!([{"Name": "Golden Lantern", "Year": 1995, "Won": true}]));
    let p = h.get(&format!("/Items/{}", named("person", "Ann Ode")), &t);
    assert_eq!((p["Type"].as_str(), p["Name"].as_str(), p["ImageTags"]["Primary"].is_string()), (Some("Person"), Some("Ann Ode"), true));
    let l = h.get(&format!("/Items/{}/LocalTrailers", id("gate.mkv")), &t);
    assert_eq!((l[0]["Type"].as_str(), l[0]["ExtraType"].as_str(), h.get(&format!("/Items/{}/SpecialFeatures", id("gate.mkv")), &t)), (Some("Trailer"), Some("Trailer"), json!([])));
}

#[test]
fn seasons_and_episodes() {
    let h = At::open("shows", items(), false);
    let t = h.home.keep.join("", "", "00112233aabbccdd", "TV", "tv").unwrap();
    let show = id("Lanterns");
    assert_eq!(h.names("/Shows/lanterns/Seasons", &t), "Season 1,Season 2,Season 0");
    assert_eq!(h.names(&format!("/shows/{show}/episodes?isMissing=false"), &t), "Part 1.1,Part 1.2,Part 2.1,Part 0.1");
    assert_eq!(
        (h.names(&format!("/Shows/{show}/Episodes?season=1"), &t), h.names(&format!("/Shows/{show}/Episodes?seasonId={}", id("Season 2")), &t)),
        ("Part 1.1,Part 1.2".into(), "Part 2.1".into())
    );
    assert_eq!(
        (h.names(&format!("/Shows/{show}/Episodes?startItemId={}&limit=1", id("Part 1.2")), &t), h.names(&format!("/Shows/{show}/Episodes?adjacentTo={}", id("Part 1.2")), &t)),
        ("Part 1.2".into(), "Part 1.1,Part 1.2,Part 2.1".into())
    );
    let e = &h.get("/Shows/lanterns/Episodes?fields=Overview", &t)["Items"][1];
    assert_eq!(
        (e["IndexNumber"].as_i64(), e["ParentIndexNumber"].as_i64(), e["SeriesName"].as_str(), e["SeriesId"].as_str(), e["SeasonId"].as_str(), e["SeasonName"].as_str()),
        (Some(2), Some(1), Some("Lanterns"), Some(show.as_str()), Some(id("Season 1").as_str()), Some("Season 1"))
    );
    assert!(e["SeriesPrimaryImageTag"].is_string());
    let s = h.get(&format!("/Items/{show}"), &t);
    assert_eq!((s["LectusId"].as_str(), s["ChildCount"].as_i64(), s["RecursiveItemCount"].as_i64(), s["Type"].as_str()), (Some("lanterns"), Some(3), Some(4), Some("Series")));
    assert_eq!((h.raw(&format!("/Shows/{}/Episodes", id("gate.mkv")), &t).0, h.raw("/Shows/no/Seasons", &t).0), (404, 404));
}

#[test]
fn pictures_and_files() {
    let h = At::open("files", items(), false);
    let t = h.home.keep.join("", "", "00112233aabbccdd", "TV", "tv").unwrap();
    let gate = id("gate.mkv");
    let g = h.get(&format!("/Items/{gate}"), &t);
    let tag = g["ImageTags"]["Primary"].as_str().unwrap();
    // A tag is enough, but only for its own picture.
    let at = format!("/Items/{gate}/Images/Primary?tag={tag}&maxHeight=720&quality=90");
    assert_eq!(h.raw(&at, "").0, 200);
    assert_eq!(h.raw(&format!("/Items/{gate}/Images/Backdrop/1?tag={}", g["BackdropImageTags"][1].as_str().unwrap()), "").0, 200);
    for q in [
        format!("/Items/{gate}/Images/Primary"),
        format!("/Items/{gate}/Images/Primary?tag=x"),
        format!("/Items/{gate}/Images/Backdrop/0?tag={tag}"),
        format!("/Items/{}/Images/Primary?tag={tag}", id("Lanterns")),
    ] {
        assert_eq!(h.raw(&q, "").0, 401, "{q}");
    }
    assert_eq!(
        (h.raw(&format!("/Items/{gate}/Images/Logo"), &t).0, h.raw(&format!("/Items/{gate}/Images/Backdrop/2"), &t).0, h.raw(&format!("/Items/{gate}/Images/Primary/-1"), &t).0),
        (404, 404, 404)
    );
    let ann = &g["People"][0];
    assert_eq!(h.raw(&format!("/Items/{}/Images/Primary?tag={}", ann["Id"].as_str().unwrap(), ann["PrimaryImageTag"].as_str().unwrap()), "").0, 200);
    assert!(picture_at(&h.home, &at).is_some() && picture_at(&h.home, &format!("/Items/{gate}")).is_none() && picture_at(&h.home, "/../data/home.jsonl").is_none());
    // Files as they are, whole and in parts.
    let ranged = |q: &str, r: &str| ask(h.port, &format!("GET /media{q} HTTP/1.1\r\nAuthorization: Bearer {t}\r\nRange: bytes={r}\r\n\r\n"));
    let s = format!("/Videos/{gate}/stream");
    assert_eq!((h.raw(&s, &t), ranged(&s, "2-4"), ranged(&format!("{s}.mkv?static=true"), "8-")), ((200, "0123456789".into()), (206, "234".into()), (206, "89".into())));
    assert_eq!(ranged(&s, "99-").0, 416);
    let other = id("sub/gate cut.mkv");
    assert_eq!(
        (h.raw(&format!("{s}?mediaSourceId={other}"), &t).1, h.raw(&format!("/Videos/{}/stream", &other[..16]), &t).1, h.raw(&format!("{s}?mediaSourceId={}", id("river.mkv")), &t).0),
        ("the other".into(), "the other".into(), 404)
    );
    // How it plays: every file, or the one that was named.
    let p = h.get(&format!("/Items/{gate}/PlaybackInfo"), &t);
    assert_eq!((p["MediaSources"].as_array().unwrap().len(), p["PlaySessionId"].as_str().map(str::len)), (2, Some(32)));
    let body = format!("{{\"mediaSourceId\":\"{}\"}}", &other[..16]);
    let (_, p2) = ask(h.port, &format!("POST /media/Items/{}/PlaybackInfo HTTP/1.1\r\nAuthorization: Bearer {t}\r\nContent-Length: {}\r\n\r\n{body}", &other[..16], body.len()));
    let p2: Value = serde_json::from_str(&p2).unwrap();
    assert_eq!((p2["MediaSources"].as_array().unwrap().len(), p2["MediaSources"][0]["Id"].as_str()), (1, Some(other.as_str())));
    let words = p["MediaSources"][0]["MediaStreams"][4]["DeliveryUrl"].as_str().unwrap();
    assert_eq!((h.raw(words, ""), h.raw(&format!("/Videos/{gate}/{gate}/Subtitles/0/0/Stream.srt"), &t).0), ((200, "1\n".into()), 404));
    let m = h.get(&format!("/MediaSegments/{gate}"), &t);
    assert_eq!((m["TotalRecordCount"].as_i64(), m["Items"][0]["Type"].as_str(), m["Items"][0]["EndTicks"].as_i64()), (Some(1), Some("Intro"), Some(50_000_000)));
}

/// How long a large library takes: `cargo test --release -- --ignored large --nocapture`.
#[test]
#[ignore]
fn large() {
    let l = (0..50_000).map(|n| {
        let mut i = item(Sort::Movie, &format!("Film {:05}", n * 7919 % 50_000), "films");
        i.files = vec![film(&format!("{n}.mkv"))];
        (i.added, i.facts.year) = (n, Some(1900 + (n % 120) as i32));
        i.facts.people = (0..10).map(|p| Role { name: format!("Person {}", (n * 13 + p) % 30_000), ..Role::default() }).collect();
        i
    });
    let h = At::open("large", l.collect(), false);
    let t = h.home.keep.join("", "", "00112233aabbccdd", "TV", "tv").unwrap();
    for q in [
        "limit=200",
        "limit=200&startIndex=49000",
        "limit=200&startIndex=20000&fields=Overview,Genres,People,DateCreated,OfficialRating,MediaSources",
        "limit=50&sortBy=DateCreated&sortOrder=Descending",
        "limit=50&sortBy=DateCreated&sortOrder=Descending",
        "limit=50&searchTerm=0042",
        "limit=50&searchTerm=0042",
        "limit=50&years=1950",
    ] {
        let at = std::time::Instant::now();
        let n = h.get(&format!("/Items?recursive=true&includeItemTypes=Movie&{q}"), &t)["TotalRecordCount"].as_u64();
        println!("{:>8.1?}  {} of {q}", at.elapsed(), n.unwrap());
    }
}
