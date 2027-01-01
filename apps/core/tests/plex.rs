//! Plex: signing in and a server, against tests/fake_plex.py.

use lectusplay_core::jellyfin::{Seen, *};
use lectusplay_core::*;
use std::collections::HashSet;
use std::io::{BufRead, BufReader};
use std::net::TcpListener;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;

struct Fake(Child, String);
impl Fake {
    fn new() -> Fake {
        let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let f = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fake_plex.py");
        let mut c = Command::new("python3").args([f, "lists"]).env("PORT", port.to_string()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap();
        let mut l = String::new();
        BufReader::new(c.stdout.as_mut().unwrap()).read_line(&mut l).unwrap();
        assert_eq!(l, "ready\n");
        Fake(c, format!("http://127.0.0.1:{port}"))
    }
    fn test(&self, what: &str) -> String {
        String::from_utf8(fetch(&format!("{}/test/{what}", self.1), "x", "GET", &[], "", 5, 1 << 20, &Cancel::new()).unwrap().1).unwrap()
    }
}
impl Drop for Fake {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
fn quiet(_: Progress) {}
fn device(plays: &str) -> Device {
    Device { id: "test-1".into(), name: "Ada's phone, é".into(), version: "1.0".into(), all: plays.is_empty(), plays: Plays::read(plays) }
}
fn titles(l: List) -> (Catalog, Vec<Title>) {
    let c = Catalog::new(vec![Arc::new(l)], &CatalogOptions::default());
    let l = (0..100).filter_map(|i| c.get(i)).collect();
    (c, l)
}

/// One after the other, as the address of plex.tv is the same for the whole program.
#[test]
fn everything() {
    let f = Fake::new();
    // SAFETY: no other thread of this program runs yet.
    unsafe { std::env::set_var("LECTUSPLAY_PLEX", &f.1) };
    let (c, d) = (Cancel::new(), device(""));

    // ---- signing in with a code
    let q = plex_start(&d, &c).unwrap();
    assert_eq!(q.code, "ABCD");
    let ada = std::thread::scope(|s| {
        let wait = s.spawn(|| plex_wait(&q, &d, &c));
        std::thread::sleep(std::time::Duration::from_millis(300));
        f.test("approve?code=ABCD");
        wait.join().unwrap().unwrap()
    });
    assert_eq!((ada.user.as_str(), ada.user_id.as_str()), ("Ada", "7"));
    assert!(!format!("{ada:?}").contains(&ada.token));
    let stopped = Cancel::new();
    stopped.cancel();
    assert_eq!(plex_wait(&plex_start(&d, &c).unwrap(), &d, &stopped).unwrap_err().kind, ProblemKind::Cancelled);

    // ---- who it is, in a Plex Home
    let people = plex_people(&ada, &d, &c);
    assert_eq!(people.iter().map(|p| (p.name.as_str(), p.pin)).collect::<Vec<_>>(), [("Ada", false), ("Bo", true)]);
    assert_eq!(plex_switch(&ada, &people[1], "9999", &d, &c).unwrap_err().brief, "Wrong PIN");
    let bo = plex_switch(&ada, &people[1], "1234", &d, &c).unwrap();
    assert_eq!((bo.user.as_str(), bo.user_id.as_str()), ("Bo", "8"));

    // ---- the servers, with the address at home first and the one that is off last
    let l = plex_servers(&ada, &d, &c).unwrap();
    assert_eq!(l.iter().map(|s| s.place.name.as_str()).collect::<Vec<_>>(), ["Shelf", "Cabin"]);
    assert_eq!((l[0].place.address.as_str(), l[0].place.plex, l[0].addresses.len()), (f.1.as_str(), true, 3));
    assert!(l[1].place.address.is_empty() && l[0].pass.token != ada.token);
    let of = |s: &PlexServer, d: Device| MediaServer::plex(3, &s.place.id, s.addresses.clone(), &s.pass.user_id, &s.pass.token, d);
    let s = of(&l[0], d.clone());
    assert_eq!(s.check(&c).unwrap(), "ada");

    // ---- its films and shows
    assert_eq!(s.load(Kind::Live, &c, &quiet).unwrap().len(), 0);
    let (films, all) = titles(s.load(Kind::Movie, &c, &quiet).unwrap());
    let m: Vec<&Title> = all.iter().filter(|t| t.name == "Metropolis").collect();
    assert_eq!(m.len(), 2);
    assert!(m.iter().any(|t| t.quality == 4 && t.extra & mark::HEVC > 0) && m.iter().any(|t| t.quality == 3));
    assert_eq!(films.versions(m[0].number, 0).len(), 2);
    assert!(all.iter().all(|t| t.year > 1900 && t.genres > 0 && t.icon.as_deref().unwrap_or("").starts_with("plex:") && !t.icon.as_deref().unwrap_or("").contains(&l[0].pass.token)));
    assert!(plex_picture(all[0].icon.as_deref().unwrap()).unwrap().contains(&l[0].pass.token));
    let (_, shows) = titles(s.load(Kind::Series, &c, &quiet).unwrap());
    let log = shows.iter().find(|t| t.name == "The Keeper's Log").unwrap();
    let e = s.episodes(&log.id, &c).unwrap();
    assert_eq!((e.len(), e[0].season, e[0].number, e[8].season, e[0].seconds), (9, 1, 1, 0, 2700));

    // ---- what is known of one
    let id = |name: &str| all.iter().find(|t| t.name == name).unwrap().id.clone();
    let x = s.details(&id("The General"), &c).unwrap();
    assert_eq!((x.seconds, x.director.as_str(), x.released.as_str()), (79 * 60, "A. Director", "1926-01-10"));
    assert!(x.more.marks.iter().any(|m| m.from == "Rotten Tomatoes" && m.mark == "97%") && x.more.from.iter().any(|f| f.0 == "IMDb"));
    assert_eq!(x.more.chapters.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["Chapter 1", "The chase"]);
    assert_eq!((x.more.extras.len(), x.more.extras[0].kind.as_str()), (1, "trailer"));
    let keaton = x.more.roles.iter().find(|r| r.name == "Buster Keaton").unwrap();
    let who = s.person(&keaton.id, &c).unwrap();
    assert_eq!((who.name.as_str(), who.items.len()), ("Buster Keaton", 2));
    assert_eq!(s.similar(&id("The General"), 5, &c).unwrap().len(), 2);
    let sets = s.collections(&c).unwrap();
    assert_eq!((sets.len(), sets[0].items.len(), sets[0].items[0].0.starts_with("1:")), (1, 2, true));

    // ---- playing: as it is, as one of two files, made smaller, and for a device that cannot take it
    let p = s.play(&id("Metropolis"), false, &c).unwrap();
    assert!(p.url.starts_with(&format!("{}/library/parts/", f.1)) && !p.session.converted && p.high == 2160, "{}", p.url);
    assert!(p.headers.iter().any(|h| h.0 == "X-Plex-Token") && p.timeline.is_some_and(|t| t.count as usize == t.sheets.len() && t.sheets.len() < 1000));
    let other = m.iter().find(|t| t.id.contains('.')).unwrap();
    assert!(s.play(&other.id, false, &c).unwrap().url.ends_with("file.mp4"));
    let p = s.play(&format!("{}~4000000", id("Charade")), false, &c).unwrap();
    assert!(p.session.converted && p.url.contains("maxVideoBitrate=4000&") && p.url.contains("videoResolution=1280x720") && !p.url.contains(&l[0].pass.token), "{}", p.url);
    assert_eq!(p.subtitles.iter().map(|s| (s.language.as_str(), s.url.ends_with("end=.srt"))).collect::<Vec<_>>(), [("fr", true)]);
    assert_eq!(p.session.why, "It is made smaller for this connection.");
    assert!(s.play(&id("Safety Last!"), false, &c).unwrap().url.contains("partIndex=-1"));
    let web = of(&l[0], device("video=h264;audio=aac;boxes=mp4;width=1920;channels=2"));
    assert!(web.play(&id("Detour"), false, &c).unwrap().session.why.contains("picture"));
    assert!(!web.play(&e[0].id, false, &c).unwrap().session.converted);
    let p = s.play(&e[0].id, false, &c).unwrap();
    assert_eq!(p.times.lines().collect::<Vec<_>>(), ["introstartms=5000", "introendms=15000", "creditsstartms=2610000", "creditsendms=2700000"]);

    // ---- places
    let seen = s.seen(false, &c).unwrap();
    let at = |l: &[Seen], id: &str| l.iter().find(|s| s.title == id && s.episode.is_none()).cloned();
    assert_eq!(at(&seen, &id("Nosferatu")).map(|s| (s.at, s.done)), Some((1800, false)));
    assert_eq!(at(&seen, &id("Safety Last!")).map(|s| s.done), Some(true));
    assert!(seen.iter().any(|s| s.title == log.id && s.at == 720 && !s.next) && seen.iter().any(|s| s.next && s.episode.as_ref().is_some_and(|e| e.number == 2)));
    let film = id("The General");
    let p = s.play(&format!("{film}~2000000"), false, &c).unwrap();
    s.tell(Tell::Start, &p.session, 0, false, &c).unwrap();
    s.tell(Tell::Progress, &p.session, 600_000, true, &c).unwrap();
    s.tell(Tell::Stop, &p.session, 660_000, false, &c).unwrap();
    assert_eq!(at(&s.seen(false, &c).unwrap(), &film).map(|s| s.at), Some(660));
    let told = f.test("state");
    assert!(told.contains("\"playing\"") && told.contains("\"paused\"") && told.contains("\"stopped\": [\""), "{told}");
    s.forget(&film, &c).unwrap();
    assert!(at(&s.seen(false, &c).unwrap(), &film).is_none());
    s.mark(&film, true, &c).unwrap();
    assert!(at(&s.seen(true, &c).unwrap(), &film).unwrap().done);
    s.mark(&film, false, &c).unwrap();
    assert!(at(&s.seen(true, &c).unwrap(), &film).is_none());
    s.mark(&log.id, true, &c).unwrap();
    assert_eq!(s.seen(true, &c).unwrap().iter().filter(|s| s.title == log.id && s.done).count(), 9);

    // ---- to take along
    assert_eq!(s.load_sizes(&film, &c).unwrap()[0].bytes, 4_000_000_000);
    f.test("sync?on=0");
    assert_eq!(s.load_sizes(&film, &c).unwrap_err().brief, "Not allowed");

    // ---- it has another address now, and plex.tv knows it
    assert_eq!(s.guide(&HashSet::new(), 0, 1, &c, &quiet).unwrap().len(), 0);
    f.test("moved?on=1");
    assert_eq!(s.check(&c).unwrap(), "ada");
    // ---- and it does not know this device any more
    f.test("revoke");
    let e = s.check(&c).unwrap_err();
    assert_eq!((e.kind, e.brief.as_str()), (ProblemKind::Login, "Signed out"));
    assert!(!f.test("log").contains(&l[0].pass.token));
}
