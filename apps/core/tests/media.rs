//! Jellyfin and Emby against tests/fake_jellyfin.py (ignored unless asked for: see media.sh), and films in a folder.

use lectusplay_core::jellyfin::*;
use lectusplay_core::*;
use std::collections::HashSet;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

fn quiet(_: Progress) {}
fn device() -> Device {
    Device { id: "test-1".into(), name: "Ada's \"laptop\", é".into(), version: "1.0".into(), all: true, ..Device::default() }
}
/// "127.0.0.1:8098" of the pretend server.
fn server(emby: bool) -> String {
    std::env::var(if emby { "FAKE_EMBY" } else { "FAKE_JELLYFIN" }).expect("run apps/core/media.sh")
}
fn get(at: &str, path: &str) -> String {
    let mut s = TcpStream::connect(at).unwrap();
    write!(s, "GET {path} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n").unwrap();
    let mut b = String::new();
    s.read_to_string(&mut b).unwrap();
    b.split_once("\r\n\r\n").unwrap().1.into()
}
fn signed_in(emby: bool, name: &str, password: &str) -> (String, Pass, MediaServer) {
    let at = server(emby);
    let c = Cancel::new();
    let p = look(&at, "1.0", &c).unwrap();
    let pass = sign_in(&p, name, password, &device(), &c).unwrap();
    let s = MediaServer::new(3, &p.id, p.emby, vec![p.address.clone()], &pass.user_id, &pass.token, device());
    (at, pass, s)
}
fn catalog(l: List) -> Catalog {
    Catalog::new(vec![Arc::new(l)], &CatalogOptions::default())
}
fn titles(c: &Catalog) -> Vec<Title> {
    (0..100).filter_map(|i| c.get(i)).collect()
}

fn everything(emby: bool) {
    let c = Cancel::new();
    let at = server(emby);
    get(&at, "/test/reset");
    // Typed in many ways.
    for typed in [at.clone(), format!("http://{at}"), format!(" http://{at}/web/index.html#/home "), format!("{at}/web/")] {
        let p = look(&typed, "1.0", &c).unwrap();
        assert_eq!((p.emby, p.address.as_str()), (emby, format!("http://{at}").as_str()), "{typed}");
    }
    let p = look(&at, "1.0", &c).unwrap();
    let who = people_of(&p, &device(), &c);
    assert!(who.iter().any(|u| u.name == "ada") && !who.iter().any(|u| u.name == "cy"), "{who:?}");
    let e = sign_in(&p, "ada", "wrong pass", &device(), &c).unwrap_err();
    assert!(e.words.contains("password") && !format!("{e:?}").contains("wrong pass"), "{e:?}");
    // Somebody with a name to type, and somebody without a password.
    assert_eq!(sign_in(&p, "cy", "kite", &device(), &c).unwrap().user, "cy");
    let (_, _, bo) = signed_in(emby, "bo", "");
    assert_eq!(bo.load(Kind::Live, &c, &quiet).unwrap().len(), 0);

    let (_, pass, s) = signed_in(emby, "ada", "lamp");
    assert!(!format!("{pass:?}").contains(&pass.token));
    assert_eq!(s.check(&c).unwrap(), "ada");

    // Films: the two files of Metropolis are its versions.
    let films = catalog(s.load(Kind::Movie, &c, &quiet).unwrap());
    let l = titles(&films);
    assert_eq!(l.len(), 10);
    let m: Vec<&Title> = l.iter().filter(|t| t.name == "Metropolis").collect();
    assert_eq!(m.len(), 2);
    assert!(m.iter().any(|t| t.quality == 4 && t.extra & mark::HDR > 0) && m.iter().any(|t| t.quality == 3));
    assert!(m.iter().all(|t| t.year == 1927 && t.language == 5 && t.genres > 0 && t.icon.as_deref().unwrap_or("").starts_with(&format!("http://{at}/Items/"))));
    assert_eq!(films.versions(m[0].number, 0).len(), 2);
    assert!(l.iter().all(|t| !t.icon.as_deref().unwrap_or("").contains(&pass.token)));

    let shows = catalog(s.load(Kind::Series, &c, &quiet).unwrap());
    let l = titles(&shows);
    assert_eq!(l.len(), 2);
    let log = l.iter().find(|t| t.name == "The Keeper's Log").unwrap();
    let e = s.episodes(&log.id, &c).unwrap();
    assert_eq!((e.len(), e[0].season, e[0].number, e[8].season), (9, 1, 1, 0));
    assert!(e[0].seconds > 0 && !e[0].picture.is_empty() && !e[0].title.is_empty());

    let of = |name: &str| titles(&films).into_iter().find(|t| t.name == name).unwrap().id;
    let d = s.details(&of("The General"), &c).unwrap();
    assert!(d.cast.contains("Buster Keaton") && d.plot.contains("locomotive") && d.seconds == 79 * 60 && !d.picture.is_empty(), "{d:?}");

    // Channels and their guide.
    let live = titles(&catalog(s.load(Kind::Live, &c, &quiet).unwrap()));
    assert_eq!(live.len(), 3);
    assert!(live.iter().all(|t| t.epg.is_some()));
    let now = jiff::Timestamp::now().as_millisecond();
    let g = s.guide(&live.iter().map(|t| t.id.clone()).collect::<HashSet<_>>(), now, now + 24 * 3_600_000, &c, &quiet).unwrap();
    assert!(live.iter().all(|t| g.iter().any(|p| Some(&p.channel) == t.epg.as_ref() && p.start <= now && p.stop > now)));

    // Plays as it is, with the token in a header only.
    let x = s.play(&of("The General"), false, &c).unwrap();
    assert!(x.url.contains("static=true") && !x.session.converted && !x.url.contains(&pass.token), "not as it is");
    assert!(x.headers.iter().any(|h| h.0 == "Authorization" && h.1.contains(&pass.token)));
    assert!(x.times.contains("introstartms=") && x.times.contains("creditsstartms=") && x.times.contains("introendms="), "{}", x.times);
    assert!(x.chapters.len() > 2 && x.chapters[0].ms == 0);
    // The other version, a converted one, and one that only comes converted.
    let other = m.iter().find(|t| t.id.contains('.')).unwrap();
    assert_eq!(s.play(&other.id, false, &c).unwrap().session.source, other.id.split_once('.').unwrap().1);
    let x = s.play(&format!("{}~4000000", of("The General")), false, &c).unwrap();
    assert!(x.session.converted && x.url.contains(".m3u8"));
    // libmpv takes this one as it is; a phone gets it converted.
    let phone = MediaServer::new(3, &p.id, p.emby, vec![p.address.clone()], &pass.user_id, &pass.token, Device { all: false, ..device() });
    assert!(phone.play(&of("Detour"), false, &c).unwrap().session.converted);
    let x = s.play(&of("Charade"), false, &c).unwrap();
    assert_eq!((x.subtitles.len(), x.subtitles[0].language.as_str()), (1, "fre"));
    let path = x.subtitles[0].url.split_once(&at).unwrap().1.to_string();
    assert!(get(&at, &path).contains("-->"));
    let x = s.play(&live.iter().find(|t| t.name == "Pitch One").unwrap().id, true, &c).unwrap();
    assert!(x.session.converted && x.url.starts_with("http"));

    // Places, both ways.
    let seen = s.seen(true, &c).unwrap();
    let nosferatu = seen.iter().find(|x| x.title == of("Nosferatu")).unwrap();
    assert!(nosferatu.at == 1800 && !nosferatu.done && nosferatu.when > 0 && nosferatu.length == 94 * 60, "{nosferatu:?}");
    assert!(seen.iter().any(|x| x.title == of("Safety Last!") && x.done));
    assert!(seen.iter().any(|x| x.title == log.id && x.at == 720 && x.episode.as_ref().is_some_and(|e| (e.season, e.number) == (1, 2))));
    let x = s.play(&of("Sherlock Jr."), false, &c).unwrap();
    s.tell(Tell::Start, &x.session, 0, false, &c).unwrap();
    s.tell(Tell::Progress, &x.session, 300_000, true, &c).unwrap();
    s.tell(Tell::Stop, &x.session, 600_000, false, &c).unwrap();
    let there = |name: &str| s.seen(true, &c).unwrap().into_iter().find(|x| x.title == of(name) && !x.next);
    assert_eq!(there("Sherlock Jr.").map(|x| x.at), Some(600));
    s.mark(&of("Sherlock Jr."), true, &c).unwrap();
    assert!(there("Sherlock Jr.").unwrap().done);
    s.mark(&of("Sherlock Jr."), false, &c).unwrap();
    assert!(there("Sherlock Jr.").is_none());
    s.forget(&of("Nosferatu"), &c).unwrap();
    assert!(there("Nosferatu").is_none_or(|x| x.at == 0));

    // Troubles, in plain words and without the token.
    get(&at, "/test/break?code=503");
    let e = s.load(Kind::Movie, &c, &quiet).unwrap_err();
    assert!(e.words.contains("503"));
    get(&at, "/test/break?code=0");
    phone.leave(&c).unwrap();
    assert_eq!(s.check(&c).unwrap_err().brief, "Signed out");
    let e = s.play(&of("The General"), false, &c).err().unwrap();
    assert!(e.kind == ProblemKind::Login && e.brief == "Signed out" && !format!("{e:?}").contains(&pass.token));
    let gone = MediaServer::new(3, "x", emby, vec!["http://127.0.0.1:9".into()], "u", "t0ken", device());
    let e = gone.check(&c).unwrap_err();
    assert!(e.brief == "No answer" && !format!("{e:?}").contains("t0ken"));
    get(&at, "/test/reset");
}

#[test]
#[ignore]
fn jellyfin() {
    everything(false);
    // Quick Connect.
    let (at, c, d) = (server(false), Cancel::new(), device());
    let p = look(&at, "1.0", &c).unwrap();
    assert!(quick_there(&p, &d, &c));
    let q = quick_start(&p, &d, &c).unwrap();
    assert_eq!(q.code.len(), 6);
    let (a, code) = (at.clone(), q.code.clone());
    let t = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(400));
        get(&a, &format!("/test/approve?code={code}"))
    });
    assert_eq!(quick_wait(&p, &q, &d, &c).unwrap().user, "ada");
    t.join().unwrap();
    get(&at, "/test/quick?on=0");
    assert!(!quick_there(&p, &d, &c) && quick_start(&p, &d, &c).err().unwrap().brief == "Switched off");
    get(&at, "/test/reset");
}

#[test]
#[ignore]
fn emby() {
    everything(true);
    let (c, d) = (Cancel::new(), device());
    assert!(!quick_there(&look(&server(true), "1.0", &c).unwrap(), &d, &c));
}

#[test]
#[ignore]
fn found_on_the_network() {
    let udp = std::env::var("FAKE_UDP").ok().and_then(|p| p.parse().ok()).unwrap();
    let l = Mutex::new(vec![]);
    find_servers(&[], Some(udp), 8096, "1.0", &Cancel::new(), &|p| l.lock().unwrap().push(p));
    let l = l.into_inner().unwrap();
    assert!(l.iter().any(|p| p.name == "Living room shelf" && !p.emby), "{l:?}");
}

#[test]
fn a_wrong_address() {
    let c = Cancel::new();
    assert_eq!(look("", "1.0", &c).unwrap_err().brief, "No address");
    assert_eq!(look("http://127.0.0.1:9", "1.0", &c).unwrap_err().brief, "No answer");
}

// ---------------------------------------------------------------- folder

struct Dir(PathBuf);
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn dir(name: &str, files: &[&str]) -> Dir {
    let d = std::env::temp_dir().join(format!("lp-folder-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    for f in files {
        let p = d.join(f);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, "x").unwrap();
    }
    Dir(d)
}

#[test]
fn a_folder_of_films() {
    let d = dir(
        "films",
        &[
            "Metropolis.1927.2160p.HDR.mkv",
            "Metropolis (1927) 1080p.mp4",
            "Nosferatu (1922)/movie.mkv",
            "Nosferatu (1922)/poster.jpg",
            "Nosferatu (1922)/movie.en.srt",
            "Nosferatu (1922)/movie.fr.forced.srt",
            "Nosferatu (1922)/movie 2.srt",
            "Nosferatu (1922)/Extras/Making of.mkv",
            "Nosferatu (1922)/Subs/movie.de.srt",
            "The Keeper's Log/poster.jpg",
            "The Keeper's Log/Season 1/The.Keepers.Log.S01E01.Fog.Signal.720p.mkv",
            "The Keeper's Log/Season 1/S01E02 - Low Water.mkv",
            "The Keeper's Log/Season 2/01 - Relief Boat.mkv",
            ".hidden/x.mkv",
            "notes.txt",
        ],
    );
    let c = Cancel::new();
    let l = read_folder(4, &d.0, &c, &|_| ()).unwrap();
    let cat = Catalog::new(vec![Arc::new(l)], &CatalogOptions::default());
    let l = titles(&cat);
    let mut names: Vec<_> = l.iter().map(|t| (t.name.as_str(), t.year, t.quality)).collect();
    names.sort();
    assert_eq!(
        names,
        [("Metropolis", 1927, 3), ("Metropolis", 1927, 4), ("Nosferatu", 1922, 0), ("The Keeper's Log", 0, 0)].map(|x| if x.0 == "The Keeper's Log" {
            (l.iter().find(|t| t.kind == Kind::Series).unwrap().name.as_str(), 0, l.iter().find(|t| t.kind == Kind::Series).unwrap().quality)
        } else {
            x
        })
    );
    let n = l.iter().find(|t| t.name == "Nosferatu").unwrap();
    assert!(n.icon.as_deref().unwrap().starts_with("file:") && n.icon.as_deref().unwrap().ends_with("poster.jpg"));
    let list = read_folder(4, &d.0, &c, &|_| ()).unwrap();
    let show = l.iter().find(|t| t.kind == Kind::Series).unwrap();
    assert!(show.icon.as_deref().unwrap().ends_with("poster.jpg"));
    let e = list.episodes(&show.id);
    assert_eq!(e.iter().map(|e| (e.season, e.number, e.title.as_str())).collect::<Vec<_>>(), [(1, 1, "Fog Signal"), (1, 2, "Low Water"), (2, 1, "Relief Boat")]);

    let (path, subs) = folder_place(&d.0, n.url.as_deref().unwrap()).unwrap();
    assert!(path.ends_with("movie.mkv") && std::path::Path::new(&path).is_file());
    assert_eq!(subs.iter().map(|s| (s.language.as_str(), s.name.as_str())).collect::<Vec<_>>(), [("en", ""), ("fr", "Only foreign parts"), ("de", "")]);
    assert!(folder_place(&d.0, "../../etc/passwd").is_err());
    assert_eq!(folder_place(&d.0, "gone.mkv").unwrap_err().brief, "Not there");
    assert_eq!(read_folder(4, &d.0.join("nowhere"), &c, &|_| ()).unwrap_err().brief, "Not there");
    assert_eq!(read_folder(4, &d.0.join("Nosferatu (1922)/Subs"), &c, &|_| ()).unwrap_err().brief, "No films");
}

/// A pretend LectusPlay Home that answers `n` questions about its films, only to those who have joined.
fn pretend_home(n: usize) -> String {
    const FILMS: &str = r#"{"films":[{"id":"a1","name":"Nosferatu (1922) 1080p","folder":"Old films","ext":"mkv","size":900000000,"added":1760000000000,"subs":[{"n":0,"name":"en","ext":"srt"},{"n":1,"name":"fr.forced","ext":"vtt"}]},{"id":"b2","name":"S01E02 Low Water","folder":"The Keeper's Log/Season 1","ext":"mp4","size":300000000,"added":1760000000000,"subs":[]}]}"#;
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let at = format!("http://{}", l.local_addr().unwrap());
    std::thread::spawn(move || {
        for s in l.incoming().take(n) {
            let mut s = s.unwrap();
            let (mut ask, mut b) = (vec![], [0; 1024]);
            while !ask.windows(4).any(|w| w == b"\r\n\r\n") {
                let k = s.read(&mut b).unwrap();
                if k == 0 {
                    break;
                }
                ask.extend_from_slice(&b[..k]);
            }
            let ask = String::from_utf8_lossy(&ask).to_lowercase();
            let (code, body) = if ask.starts_with("get /v1/films ") && ask.contains("authorization: bearer key-1\r\n") { ("200 OK", FILMS) } else { ("401 Unauthorized", "{}") };
            write!(s, "HTTP/1.1 {code}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
        }
    });
    at
}

#[test]
fn films_of_home() {
    let (at, c) = (pretend_home(4), Cancel::default());
    let l = read_home(7, &at, "key-1", &c).unwrap();
    assert_eq!((l.count(Kind::Movie), l.count(Kind::Series)), (1, 1));
    let (url, subs) = home_place(&at, "key-1", "/v1/film/a1", &c).unwrap();
    assert_eq!(url, format!("{at}/v1/film/a1"));
    assert_eq!(subs.iter().map(|s| (s.url.as_str().rsplit('/').next().unwrap(), s.language.as_str())).collect::<Vec<_>>(), [("0", "en"), ("1", "fr")]);
    assert!(home_place(&at, "key-1", "/v1/film/zz", &c).unwrap_err().to_string().contains("does not have this film"));
    let e = read_home(7, &at, "key-wrong", &c).err().unwrap().to_string();
    assert!(e.contains("Join it again") && !e.contains("key-wrong"), "{e}");
}

/// Home with a library: the same numbers as in the list 0.3.0 made of its files, and now with posters and stories.
#[test]
#[ignore]
fn library_of_home() {
    let at = std::env::var("FAKE_HOME").expect("run apps/core/media.sh");
    get(&at, "/test/reset");
    let (address, c) = (format!("http://{at}"), Cancel::new());
    assert_eq!(home_library(&address, &c).unwrap().map(|p| p.name).as_deref(), Some("Hall cupboard"));
    // Home from before that, and no Home at all.
    let old = pretend_home(1);
    assert!(home_library(&old, &c).unwrap().is_none());
    assert_eq!(home_library("http://127.0.0.1:9", &c).unwrap_err().brief, "No answer");

    let s = MediaServer::home(7, &address, "home-key", "", Device { all: false, ..device() });
    let was = titles(&catalog(read_home(7, &address, "home-key", &c).unwrap()));
    let list = s.everything(&c, &|_| ()).unwrap();
    let folders: Vec<_> = list.categories().into_iter().map(|c| (c.kind, c.id, c.name, c.count)).collect();
    assert_eq!(folders, [(Kind::Movie, "films".into(), "Films".into(), 10), (Kind::Series, "a1b2c3d4".into(), "Our shows".into(), 2)]);
    let cat = catalog(list);
    let now = titles(&cat);
    let keys = |l: &[Title]| l.iter().map(|t| t.key.clone()).collect::<std::collections::BTreeSet<_>>();
    assert!(now.len() == 12 && keys(&was) == keys(&now), "{:?}\n{:?}", keys(&was), keys(&now));
    for t in &now {
        assert!(t.icon.as_deref().is_some_and(|i| i.starts_with("home:/Items/") && !i.contains("home-key")) && t.plot.is_some() && t.genres > 0 && t.url.is_none(), "{t:?}");
        let i = t.icon.as_deref().unwrap().strip_prefix(HOME_PICTURE).unwrap();
        // A picture with its tag needs no token.
        let mut line = TcpStream::connect(&at).unwrap();
        write!(line, "GET /media{i} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n").unwrap();
        let mut b = vec![];
        line.read_to_end(&mut b).unwrap();
        assert!(b.starts_with(b"HTTP/1.1 200"), "{i}");
    }
    let m: Vec<&Title> = now.iter().filter(|t| t.name == "Metropolis").collect();
    let best = m.iter().find(|t| t.quality == 4).unwrap();
    assert!(m.len() == 2 && cat.versions(best.number, 0).iter().any(|v| v.label.contains("Restored") && v.edition == "Restored"));

    // An episode of 0.3.0 is the same one, too.
    let show = now.iter().find(|t| t.name == "The Keeper's Log").unwrap();
    let old = read_home(7, &address, "home-key", &c).unwrap().episodes(&show.id);
    let e = s.episodes(&show.id, &c).unwrap();
    let ids = |l: Vec<(i32, i32, String)>| l.into_iter().collect::<std::collections::BTreeSet<_>>();
    assert_eq!(ids(e.iter().map(|e| (e.season, e.number, e.id.clone())).collect()), ids(old.into_iter().map(|e| (e.season, e.number, e.id)).collect()));
    assert!(e.iter().all(|e| e.picture.starts_with("home:/") && !e.plot.is_empty()));

    let d = s.details(&best.id, &c).unwrap();
    assert!(d.wide.starts_with("home:/Items/") && d.plot.contains("planners") && d.more.tagline == "The one about Metropolis." && d.more.roles.len() == 5, "{d:?}");
    // Marks as their places write them, always in the same order, and what it won.
    let marks: Vec<_> = d.more.marks.iter().map(|m| (m.from.as_str(), m.mark.as_str(), m.ten(), m.votes)).collect();
    assert_eq!(marks, [("Rotten Tomatoes", "97%", 9.7, 0), ("TMDB", "82%", 8.2, 2900)]);
    assert_eq!(d.more.awards.iter().map(|a| (a.name.as_str(), a.year, a.won)).collect::<Vec<_>>(), [("Golden Lantern", 1928, true), ("Silver Reel", 0, false)]);
    assert!(s.details(&show.id, &c).unwrap().wide.contains("Backdrop"));

    // Each file plays by its own number, with the token in a header only.
    for t in &m {
        let x = s.play(&t.id, false, &c).unwrap();
        assert!(x.session.source.starts_with(&t.id) && x.url.starts_with(&format!("{address}/media/Videos/")) && !x.url.contains("home-key"), "{}", x.url);
        assert_eq!(x.headers, [("Authorization".to_string(), "Bearer home-key".to_string())]);
        s.tell(Tell::Start, &x.session, 0, false, &c).unwrap();
    }
    assert!(!s.play(&e[0].id, false, &c).unwrap().session.converted);
    let x = s.play(&format!("{}~4000000", best.id), false, &c).unwrap();
    assert!(x.session.converted && x.url.starts_with(&format!("{address}/media/")), "{}", x.url);
    assert!(x.makes && x.bits > 0 && x.high > 0 && x.session.why.contains("can’t play its picture"), "{} {} {}", x.bits, x.high, x.session.why);

    // Small pictures along a film and its chapters; what comes with a film, and what it belongs to.
    let general = now.iter().find(|t| t.name == "The General").unwrap();
    let x = s.play(&general.id, false, &c).unwrap();
    let l = x.timeline.unwrap();
    assert_eq!((l.sheets.len(), l.width, l.height, l.across, l.down, l.every, l.count), (4, 320, 180, 5, 5, 2000, 90));
    assert!(l.sheets[3].contains("/Trickplay/320/3.jpg?mediaSourceId="));
    assert!(x.chapters.len() > 2 && x.chapters.iter().any(|c| c.name == "End Credits"), "{:?}", x.chapters);
    let l = s.extras(&best.id, &c);
    assert_eq!(
        l.iter().map(|e| (e.name.as_str(), e.kind.as_str(), e.seconds)).collect::<Vec<_>>(),
        [("Trailer", "trailer", 95), ("How the city was built", "behind", 840), ("A scene that was cut", "deleted", 240)]
    );
    assert!(s.play(&l[1].id, false, &c).unwrap().url.contains(&l[1].id));
    let sets = s.collections(&c).unwrap();
    assert_eq!((sets.len(), sets[0].name.as_str(), sets[0].items.len()), (1, "Silent cities", 2));
    assert_eq!(sets[0].items[0], (format!("1:{}", general.id), 79 * 60));
    let gone = MediaServer::home(7, &address, "other-key", "", device());
    let e = gone.everything(&c, &|_| ()).err().unwrap();
    assert!(e.words.contains("Join it again") && !format!("{e:?}").contains("other-key"));
}

/// A real server with "The General" and the show "The Keeper": REAL_JELLYFIN=host:port REAL_USER= REAL_PASS=. Without them it does nothing.
#[test]
#[ignore]
fn a_real_server() {
    let Ok(at) = std::env::var("REAL_JELLYFIN") else { return };
    let (name, pass) = (std::env::var("REAL_USER").unwrap(), std::env::var("REAL_PASS").unwrap());
    let (c, d) = (Cancel::new(), device());
    let p = look(&at, "1.0", &c).unwrap();
    assert!(!p.emby);
    assert_eq!(sign_in(&p, &name, "wrong pass", &d, &c).unwrap_err().kind, ProblemKind::Login);
    let w = sign_in(&p, &name, &pass, &d, &c).unwrap();
    let s = MediaServer::new(3, &p.id, p.emby, vec![p.address.clone()], &w.user_id, &w.token, d);
    assert_eq!(s.check(&c).unwrap(), name);
    let films = titles(&catalog(s.load(Kind::Movie, &c, &quiet).unwrap()));
    let g = films.iter().find(|t| t.name == "The General").unwrap();
    assert_eq!(g.year, 1926);
    let shows = titles(&catalog(s.load(Kind::Series, &c, &quiet).unwrap()));
    let k = shows.iter().find(|t| t.name == "The Keeper").unwrap();
    let e = s.episodes(&k.id, &c).unwrap();
    assert_eq!(e.iter().map(|e| (e.season, e.number)).collect::<Vec<_>>(), [(1, 1), (1, 2)]);
    assert_eq!(e[0].seconds, 120);
    s.load(Kind::Live, &c, &quiet).unwrap();
    s.details(&g.id, &c).unwrap();
    let x = s.play(&g.id, false, &c).unwrap();
    assert!(!x.session.converted && !x.url.contains(&w.token));
    // The film itself comes, from the middle as well.
    let path = x.url.split_once(&at).unwrap().1;
    let headers: String = x.headers.iter().map(|h| format!("{}: {}\r\n", h.0, h.1)).collect();
    let mut t = TcpStream::connect(&at).unwrap();
    write!(t, "GET {path} HTTP/1.1\r\nHost: {at}\r\n{headers}Range: bytes=1000-1999\r\nConnection: close\r\n\r\n").unwrap();
    let mut b = vec![];
    t.read_to_end(&mut b).unwrap();
    assert!(b.starts_with(b"HTTP/1.1 206") && b.len() > 1000, "{}", String::from_utf8_lossy(&b[..b.len().min(200)]));
    let y = s.play(&format!("{}~1000000", g.id), false, &c).unwrap();
    assert!(y.session.converted && y.url.contains(".m3u8"));
    // The place goes there and comes back.
    s.mark(&g.id, false, &c).unwrap();
    s.tell(Tell::Start, &x.session, 0, false, &c).unwrap();
    s.tell(Tell::Progress, &x.session, 100_000, false, &c).unwrap();
    s.tell(Tell::Stop, &x.session, 120_000, false, &c).unwrap();
    let there = || s.seen(true, &c).unwrap().into_iter().find(|x| x.title == g.id && !x.next);
    assert_eq!(there().map(|x| (x.at, x.done, x.length)), Some((120, false, 300)));
    s.forget(&g.id, &c).unwrap();
    assert!(there().is_none_or(|x| x.at == 0 && !x.done));
    s.mark(&g.id, true, &c).unwrap();
    assert!(there().unwrap().done);
    s.mark(&g.id, false, &c).unwrap();
    assert!(there().is_none());
    s.leave(&c).unwrap();
    assert_eq!(s.check(&c).unwrap_err().brief, "Signed out");
}
