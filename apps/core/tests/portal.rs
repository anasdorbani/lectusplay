//! A Stalker portal: the client against tests/fake_portal.py.

use lectusplay_core::*;
use std::io::{BufRead, BufReader};
use std::net::TcpListener;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;

struct Tv(Child, String);
impl Tv {
    fn new() -> Tv {
        let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let f = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fake_tv.py");
        let mut c = Command::new("python3").args([f, "lists"]).env("PORT", port.to_string()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap();
        let mut l = String::new();
        BufReader::new(c.stdout.as_mut().unwrap()).read_line(&mut l).unwrap();
        assert_eq!(l, "ready\n");
        Tv(c, format!("http://127.0.0.1:{port}"))
    }
    fn client(&self, mac: &str, password: &str) -> Client {
        Client::new(1, Login::from_typed(&format!("{}/c/", self.1), mac, password), "LectusPlay/test")
    }
    fn say(&self, what: &str) {
        fetch(&format!("{}/test/portal?{what}", self.1), "x", "GET", &[], "", 5, 1 << 20, &Cancel::new()).unwrap();
    }
}
impl Drop for Tv {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
const KNOWN: &str = "00:1a:79:00:00:01";
fn quiet(_: Progress) {}
fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64
}

#[test]
fn signs_in_with_a_mac_address() {
    let tv = Tv::new();
    let c = tv.client(KNOWN, "");
    assert!(c.is_portal());
    let a = c.sign_in(&Cancel::new()).unwrap();
    assert!(a.expires > now(), "{a:?}");
    let no = |mac: &str, password: &str| {
        let p = tv.client(mac, password).sign_in(&Cancel::new()).unwrap_err();
        assert!(!format!("{p} {p:?}").to_lowercase().contains("1a:79"), "{p:?}");
        (p.kind, p.brief)
    };
    assert_eq!(no("00:1a:79:00:00:09", ""), (ProblemKind::Login, "Login refused".into()));
    assert_eq!(no("00:1a:79:00:00:03", ""), (ProblemKind::Expired, "Ended".into()));
    assert_eq!(no("00:1a:79:00:00:02", ""), (ProblemKind::Login, "Login refused".into()));
    assert_eq!(no("00:1a:79:00:00:02", "ann:wrong"), (ProblemKind::Login, "Login refused".into()));
    assert!(tv.client("00:1a:79:00:00:02", "ann:lamp").sign_in(&Cancel::new()).is_ok());
    // An address where nothing of a portal is, and one where nobody is.
    let gone = Client::new(1, Login::from_typed(&format!("{}/hls", tv.1), KNOWN, ""), "x").sign_in(&Cancel::new()).unwrap_err();
    assert_eq!(gone.brief, "Not a portal");
    assert!(Client::new(1, Login::from_typed("http://127.0.0.1:9", KNOWN, ""), "x").sign_in(&Cancel::new()).is_err());
}

#[test]
fn everything_it_has_plays() {
    let tv = Tv::new();
    let c = tv.client(KNOWN, "");
    let stop = Cancel::new();
    let lists: Vec<_> = [Kind::Live, Kind::Movie, Kind::Series].into_iter().map(|k| Arc::new(c.load(k, &stop, &quiet).unwrap())).collect();
    assert!(lists.iter().all(|l| l.complete() && !l.is_empty()));
    let wanted = guide_channels(&lists);
    let all = Catalog::new(lists.clone(), &CatalogOptions::default());
    let find = |words: &str, kind: Kind| all.search(words, Kinds::ALL, 20).hits.into_iter().map(|h| h.title).find(|t| t.kind == kind).unwrap_or_else(|| panic!("{words}"));

    // A film with what is known about it, and more than one page of them.
    assert!(lists[1].len() > 14);
    let f = find("metropolis", Kind::Movie);
    assert_eq!((f.year, f.name.as_str()), (1927, "Metropolis"));
    assert!(c.movie(&f, &stop).unwrap().plot.contains("city") && f.rating > 8.0 && f.added > 0);
    assert!(c.play(&f, false, &stop).unwrap().contains("/movie/portal/x/1"));

    // A show with seasons, in order.
    let s = find("keeper's log", Kind::Series);
    let e = c.episodes(&s, &stop).unwrap();
    assert!(e.len() > 6 && e.windows(2).all(|w| (w[0].season, w[0].number) < (w[1].season, w[1].number)), "{e:?}");
    let second = e.iter().find(|e| e.season == 2).unwrap();
    assert_eq!(c.play_episode(second, &stop).unwrap(), format!("{}/series/portal/x/{}.mp4", tv.1, 500 * 1000 + 201));
    // A show among the films.
    let s = find("tidemark", Kind::Series);
    let e = c.episodes(&s, &stop).unwrap();
    assert_eq!(e.iter().map(|e| (e.season, e.number)).collect::<Vec<_>>(), [(1, 1), (1, 2), (1, 3)]);
    assert!(c.play_episode(&e[1], &stop).unwrap().ends_with("/7002.mp4"));

    // Channels: one with an address of its own, one that needs a link.
    let live = all.list_titles(&Filter { kind: Kind::Live, category: None, genre: None, language: None, app: None, order: Order::Service }, 0, 500).0;
    for odd in [0, 1] {
        let t = live.iter().find(|t| t.id.parse::<u32>().unwrap() % 2 == odd).unwrap();
        assert_eq!(c.play(t, false, &stop).unwrap(), format!("{}/live/portal/x/{}.ts", tv.1, t.id));
    }
    // The guide, and what a channel keeps.
    let g = c.guide(None, &wanted, now() - 3_600_000, now() + 48 * 3_600_000, &stop, &quiet).unwrap();
    let t = live.iter().find(|t| t.archive_days > 0).unwrap();
    assert_eq!(t.archive_days, 7);
    assert!(g.iter().any(|p| Some(&p.channel) == t.epg.as_ref() && p.start <= now() && p.stop > now()));
    let old = c.channel_guide(t, &stop).unwrap();
    let p = old.iter().find(|p| p.stop < now() - 20 * 3_600_000).expect("a programme of yesterday");
    assert!(old.iter().any(|p| p.start > now()));
    assert!(c.play_past(t, p.start, p.stop, false, &stop).unwrap().contains("/timeshift/portal/x/30/"));
    assert!(c.play_past(t, p.start, p.stop, true, &stop).unwrap().contains("?utc="));
}

#[test]
fn old_keys_and_lost_answers() {
    let tv = Tv::new();
    let c = tv.client(KNOWN, "");
    let stop = Cancel::new();
    let n = c.load(Kind::Movie, &stop, &quiet).unwrap().len();
    tv.say("forget=1");
    assert_eq!(c.load(Kind::Movie, &stop, &quiet).unwrap().len(), n);
    tv.say("lose=3");
    let l = c.load(Kind::Movie, &stop, &quiet).unwrap();
    assert_eq!((l.len(), l.complete()), (n, true));
    // Another address of the same portal takes over.
    let two = Client::new(1, Login { addresses: vec!["http://127.0.0.1:9".into(), tv.1.clone()], user: KNOWN.into(), password: String::new() }, "x");
    tv.say("lose=0");
    assert_eq!(two.load(Kind::Movie, &stop, &quiet).unwrap().len(), n);
    assert_eq!(two.address(), tv.1);
    stop.cancel();
    assert_eq!(c.load(Kind::Live, &stop, &quiet).unwrap_err().kind, ProblemKind::Cancelled);
}
