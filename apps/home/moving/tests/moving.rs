//! Moves an invented household from stand-ins for each kind of server.

mod stand {
    #[path = "../stand/mine.rs"]
    pub mod mine;
    #[path = "../stand/mod.rs"]
    pub mod server;
}

use lectusplay_moving::core::Json;
use lectusplay_moving::library::know::Sort;
use lectusplay_moving::*;
use serde_json::{Value, json};
use stand::mine::{Mine, SID, episode, hex, title};
use stand::server::*;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

const ALL: [Like; 4] = [Like::Jellyfin12, Like::Jellyfin109, Like::Emby, Like::Plex];
/// 2024-05-03, in seconds.
const MAY: i64 = 1_714_763_553;

struct Room(PathBuf);
impl Room {
    fn new() -> Room {
        static N: AtomicUsize = AtomicUsize::new(0);
        let p = std::env::temp_dir().join(format!("lectusplay-moving-{}-{}", std::process::id(), N.fetch_add(1, SeqCst)));
        std::fs::create_dir_all(&p).unwrap();
        Room(p)
    }
}
impl Drop for Room {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn film(n: usize, name: &str, year: i32, imdb: &str, path: &str) -> Title {
    Title { n, kind: "Movie", name: name.into(), year, imdb: imdb.into(), path: path.into(), size: 1000 + n as u64, ..Title::default() }
}
fn part(n: usize, season: i32, number: i32, last: i32) -> Title {
    let path = format!("/there/shows/The Keeper's Log (2019)/Season {season}/log.S{season}E{number}.mkv");
    Title { n, kind: "Episode", name: format!("Night {number}"), path, size: 1, show: 10, season, number, last, ..Title::default() }
}
fn seen(when: i64) -> Mark {
    Mark { played: true, when, ..Mark::default() }
}

/// Ada is the admin, Bo has most, Cy is a child.
fn world(like: Like) -> World {
    let mut titles = vec![
        film(1, "Metropolis", 1927, "tt0017136", "/there/films/Metropolis (1927)/Metropolis.mkv"),
        film(2, "Nosferatu", 1922, "tt0013442", "/there/films/n/nosferatu.old.mkv"),
        film(3, "The General", 1926, "", "/there/films/g/general.mkv"),
        film(4, "Safety Last!", 1923, "tt0014429", "/there/films/Safety Last! (1923)/Safety Last!.mkv"),
        film(5, "Detour", 1945, "", "/there/old disk/x/detour.avi"),
        Title { n: 10, kind: "Series", name: "The Keeper's Log".into(), year: 2019, path: "/there/shows/The Keeper's Log (2019)".into(), ..Title::default() },
        part(11, 1, 1, 0),
        part(12, 1, 2, 0),
        part(13, 1, 3, 0),
    ];
    // Plex lists each episode of a file by itself.
    if like == Like::Plex {
        titles.extend([part(14, 2, 1, 0), part(15, 2, 2, 0)])
    } else {
        titles.push(part(14, 2, 1, 2))
    }
    let ada = BTreeMap::from([(1, Mark { stars: Some(9), ..seen(MAY) }), (2, Mark { pos: 300, when: MAY + 100, ..Mark::default() }), (5, seen(MAY + 200)), (12, seen(MAY)), (13, seen(MAY + 300))]);
    let mut bo = BTreeMap::from([
        (4, Mark { loved: true, ..seen(MAY + 10) }),
        (11, seen(MAY + 20)),
        (12, seen(MAY + 30)),
        (14, seen(MAY + 40)),
        (10, Mark { loved: true, ..Mark::default() }),
        (1, Mark { loved: true, ..Mark::default() }),
    ]);
    if like == Like::Plex {
        bo.insert(15, seen(MAY + 40));
    }
    let may = if like == Like::Emby { json!("00000000-0000-0000-0000-000000000002") } else { json!(id(like, 'f', 2)) };
    let policy = json!({"MaxParentalRating": if like == Like::Jellyfin12 { 13 } else { 7 }, "EnableAllFolders": false, "EnabledFolders": [may], "BlockUnratedItems": ["Movie"]});
    World {
        titles,
        people: BTreeMap::from([
            (1, Someone { name: "Ada".into(), admin: true, marks: ada, ..Someone::default() }),
            (2, Someone { name: "Bo".into(), marks: bo, ..Someone::default() }),
            (3, Someone { name: "Cy".into(), policy, marks: BTreeMap::from([(3, seen(0))]), ..Someone::default() }),
        ]),
        lists: vec![
            Bunch { n: 1, name: "For Halloween".into(), owner: 2, items: vec![2, 4, 11], when: MAY, ..Bunch::default() },
            Bunch { n: 2, name: "Everybody".into(), owner: 2, open: true, items: vec![1], when: MAY, ..Bunch::default() },
            Bunch { n: 3, name: "Sunday".into(), owner: 1, items: vec![1, 3, 12, 13], when: MAY, ..Bunch::default() },
        ],
        boxes: vec![Bunch { n: 5, name: "Silent ones".into(), items: vec![1, 2, 4], when: MAY, ..Bunch::default() }],
        ..World::default()
    }
}

/// Without Safety Last!, with two episodes in one file where they have two, and the other way round.
fn mine() -> Mine {
    let log = "The Keeper's Log (2019)";
    Mine::new(vec![
        title(101, Sort::Movie, "Metropolis", 1927, "", "Metropolis (1927)/Metropolis.mkv", 1001),
        title(102, Sort::Movie, "Nosferatu, eine Symphonie des Grauens", 1922, "tt0013442", "Nosferatu.mkv", 7),
        title(103, Sort::Movie, "The General", 1926, "", "The General (1926).mkv", 7),
        title(105, Sort::Movie, "Detour", 0, "", "Detour.avi", 1005),
        title(110, Sort::Show, "The Keeper's Log", 2019, "", "", 0),
        episode(111, 110, 1, 1, 0, &format!("{log}/Season 1/log.S1E1.mkv")),
        episode(112, 110, 1, 2, 3, &format!("{log}/Season 1/two in one.mkv")),
        episode(114, 110, 2, 1, 0, &format!("{log}/Season 2/a.mkv")),
        episode(115, 110, 2, 2, 0, &format!("{log}/Season 2/b.mkv")),
    ])
}

fn app(s: &Stand) -> App {
    App { id: "test-0001".into(), name: "LectusPlay Home".into(), version: "0.4.0".into(), plex: s.at.clone() }
}
fn way_in(like: Like) -> SignIn {
    if like == Like::Plex { SignIn::Key(TOKEN.into()) } else { SignIn::Password { name: "Ada".into(), password: PASSWORD.into() } }
}
fn ready(s: &Stand, dir: &Room) -> Moving {
    let m = Moving::new(dir.0.clone(), app(s));
    m.look(&s.at).unwrap();
    m.sign_in(&way_in(s.like)).unwrap();
    m
}
/// As proposed.
fn plan(m: &Moving, home: &Mine) -> Plan {
    let o = m.overview(home).unwrap();
    Plan { people: o.people.into_iter().map(|p| (p.person.id, p.choice)).collect(), ..Plan::default() }
}
fn who(home: &Mine, name: &str) -> String {
    home.people().into_iter().find(|p| p.1 == name).map(|p| p.0).unwrap_or_default()
}
fn film_key(n: usize) -> String {
    format!("{SID}:1:{}", &hex(n)[..16])
}
fn show_key() -> String {
    format!("{SID}:2:{}", &hex(110)[..16])
}

#[test]
fn a_household_comes_from_each_kind() {
    for like in ALL {
        let (s, dir, home) = (Stand::new(like, world(like), ""), Room::new(), mine());
        let m = ready(&s, &dir);
        let o = m.overview(&home).unwrap();
        let names: Vec<(&str, u64, u64)> = o.people.iter().map(|p| (p.person.name.as_str(), p.person.films, p.person.episodes)).collect();
        let mut p = plan(&m, &home);
        if like == Like::Plex {
            // Others are only numbers there; the last title helps.
            assert_eq!(names, [("ada", 2, 2), ("", 1, 4), ("", 1, 0)], "{:?}", o.people);
            assert_eq!(o.people[2].person.last, "The General");
            for (id, name) in [("12346", "Bo"), ("12347", "Cy")] {
                p.people.insert(id.into(), Choice::New { name: name.into(), face: "tomcat".into(), color: "Pink".into(), kids: false });
            }
        } else {
            assert_eq!(names, [("Ada", 2, 2), ("Bo", 1, 3), ("Cy", 1, 0)]);
        }
        assert_eq!(o.name, ["Shelf", "Shelf", "Attic", "Den"][like as usize]);
        assert_eq!(o.people[0].choice, Choice::Is { who: "0".into() });
        assert!(matches!(&o.people[1].choice, Choice::New { .. }));
        assert_eq!(o.folders.iter().find(|f| f.library.name == "Shows").unwrap().have.as_deref(), Some("ab12"));
        assert!(!o.cannot.is_empty());

        let state = m.go(&p, &home).unwrap();
        assert!(state.done && !state.on && state.why.is_empty(), "{state:?}");
        let (bo, cy) = (who(&home, "Bo"), who(&home, "Cy"));
        assert!(!bo.is_empty() && !cy.is_empty() && bo != cy);

        // Ada: one by its file, one by its number, one by name and size, and two episodes that are one file here.
        let v = |k: &str| {
            let (t, v) = home.get(k).unwrap_or_else(|| panic!("{like:?}: {k} of {:?}", home.keys("")));
            (t, serde_json::from_str::<Value>(&v).unwrap())
        };
        let (t, x) = v(&format!("seen|0|{}", film_key(101)));
        assert_eq!(
            (t, x["done"].clone(), x["pos"].clone(), x["len"].clone(), x["name"].clone(), x["year"].clone()),
            (MAY * 1000, json!(true), json!(6000), json!(6000), json!("Metropolis"), json!(1927))
        );
        assert_eq!((x["ver"].as_str().unwrap(), x["icon"].as_str().unwrap()), (film_key(101).as_str(), "http://home/0000000000000065"));
        let (t, x) = v(&format!("seen|0|{}", film_key(102)));
        assert_eq!((t, x["done"].clone(), x["pos"].clone()), ((MAY + 100) * 1000, json!(false), json!(300)));
        v(&format!("seen|0|{}", film_key(105)));
        let (t, x) = v(&format!("seen|0|{}|1x2", show_key()));
        assert_eq!(
            (t, x["show"].clone(), x["ep"].clone(), x["sub"].clone(), x["name"].clone()),
            ((MAY + 300) * 1000, json!(show_key()), json!("0000000000000070"), json!("Night 2"), json!("The Keeper's Log"))
        );
        assert_eq!(home.keys("seen|0|").len(), 4, "{like:?}");

        // Bo: the second half of a file was not seen, and two episodes of one file there are two here.
        let of_bo = home.keys(&format!("seen|{bo}|"));
        assert_eq!(of_bo, ["1x1", "2x1", "2x2"].map(|e| format!("seen|{bo}|{}|{e}", show_key())), "{like:?}");
        let (t, _) = v(&format!("seen|{cy}|{}", film_key(103)));
        // Without a time it is when the film came there.
        assert_eq!(t, 1_600_000_003_000);

        if like == Like::Plex {
            assert_eq!(home.keys("list|"), [""; 0]);
            assert_eq!(home.keys("play|").len(), 1);
            assert!(home.keys("limit|").is_empty());
        } else {
            assert_eq!(home.keys("list|"), [format!("list|{bo}|{}", film_key(101)), format!("list|{bo}|{}", show_key()), format!("list|{bo}|aaaabbbbccccdddd:0:7")]);
            let l = v(&format!("limit|{cy}")).1;
            let only = json!({"ids": ["ab12"], "mode": "only"});
            assert_eq!(l, json!({"age": 12, "unrated": false, "groups": {format!("{SID}:1"): only, format!("{SID}:2"): only}}), "{like:?}");
            // One that everybody may see belongs to Bo alone.
            assert_eq!((home.keys(&format!("play|{bo}|")).len(), home.keys("play|0|").len(), home.keys("play|").len()), (2, 1, 3));
            assert_eq!(v(&home.keys(&format!("play|{bo}|"))[..].iter().find(|k| v(k).1["name"] == "For Halloween").unwrap().clone()).1["items"], json!([film_key(102), format!("{}|1x1", show_key())]));
        }
        let (t, x) = v(&home.keys("play|0|")[0]);
        assert_eq!((t, x), (MAY * 1000, json!({"name": "Sunday", "items": [film_key(101), film_key(103), format!("{}|1x2", show_key())]})));

        // The collection with its picture, without the film that is not here.
        let c = home.items.lock().unwrap().iter().find(|i| i.sort == Sort::Collection).cloned().unwrap();
        assert_eq!((c.name(), c.members.clone(), home.pictures.load(SeqCst)), ("Silent ones", vec![hex(101), hex(102)], 1));

        // What is not here, with whose it is.
        let left = m.left();
        let safety = left.iter().find(|x| x.name == "Safety Last!").unwrap();
        assert_eq!((safety.year, safety.why), (1923, Why::Missing));
        assert_eq!(safety.whose.iter().filter(|w| w.name == "Bo" || like == Like::Plex).count(), if like == Like::Plex { 2 } else { 3 });
        assert!(left.iter().any(|x| x.name == "The Keeper's Log" && x.why == Why::Half));
        assert_eq!(left.len(), 2, "{left:?}");
        let b = &state.people[1];
        assert_eq!((b.seen, b.left, b.share, state.collections), (if like == Like::Plex { 3 } else { 2 }, if like == Like::Plex { 2 } else { 3 }, 1., 1), "{like:?} {b:?}");

        assert_eq!(s.most.load(SeqCst), 1, "one question at a time");

        // Again: nothing changes, nothing is written, nobody is there twice.
        let (before, puts, made) = (home.all(), home.puts.load(SeqCst), home.made.load(SeqCst));
        let next = plan(&m, &home);
        assert!(like == Like::Plex || next.people.values().all(|c| matches!(c, Choice::Is { .. })));
        for p in [&p, &next] {
            let again = m.go(p, &home).unwrap();
            assert_eq!((home.all() == before, home.puts.load(SeqCst), home.made.load(SeqCst)), (true, puts, made), "{like:?}");
            assert_eq!(again.people, state.people, "the same counts");
            assert_eq!(m.left().len(), 2);
        }
        m.leave();
        assert_eq!(s.asked("Sessions/Logout"), (like != Like::Plex) as usize);
        assert!(m.go(&p, &home).is_err());
    }
}

#[test]
fn nothing_secret_is_kept() {
    for like in ALL {
        let (s, dir, home) = (Stand::new(like, world(like), ""), Room::new(), mine());
        let m = ready(&s, &dir);
        m.go(&plan(&m, &home), &home).unwrap();
        let mut n = 0;
        for f in std::fs::read_dir(&dir.0).unwrap() {
            let p = f.unwrap().path();
            let t = std::fs::read_to_string(&p).unwrap();
            for secret in [TOKEN, PASSWORD, "/there", "127.0.0.1", "example.org"] {
                assert!(!t.contains(secret), "{secret} in {p:?}");
            }
            #[cfg(unix)]
            assert_eq!(std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(&p).unwrap().permissions()) & 0o777, 0o600);
            n += 1;
        }
        assert_eq!(n, 2);
        s.world().revoked = true;
        let e = m.go(&plan_of(&s), &home).unwrap_err();
        assert!(!format!("{e:?}").contains(TOKEN) && e.words.contains("Sign in again"), "{e:?}");
    }
}
/// Everybody is somebody who is there.
fn plan_of(s: &Stand) -> Plan {
    let first = if s.like == Like::Plex { "1".into() } else { id(s.like, 'u', 1) };
    Plan { people: BTreeMap::from([(first, Choice::Is { who: "0".into() })]), ..Plan::default() }
}

#[test]
fn the_newer_one_wins_on_both_sides() {
    for like in ALL {
        let (s, dir, home) = (Stand::new(like, world(like), ""), Room::new(), mine());
        let (later, sooner) = (format!("seen|0|{}", film_key(101)), format!("seen|0|{}", film_key(102)));
        home.set(&later, (MAY + 5) * 1000, r#"{"pos":60,"done":false}"#);
        home.set(&sooner, MAY * 1000, r#"{"pos":60,"done":false}"#);
        // Taken away here later, and a heart that was taken away.
        let gone = format!("seen|0|{}", film_key(105));
        home.set(&gone, (MAY + 900) * 1000, "null");
        let m = ready(&s, &dir);
        m.go(&plan_of(&s), &home).unwrap();
        assert_eq!(home.get(&later).unwrap(), ((MAY + 5) * 1000, r#"{"done":false,"pos":60}"#.into()));
        assert!(home.get(&sooner).unwrap().1.contains("\"pos\":300"));
        assert_eq!(home.get(&gone).unwrap().1, "null");

        // Seen there after that.
        s.world().people.get_mut(&1).unwrap().marks.insert(1, seen(MAY + 50));
        m.go(&plan_of(&s), &home).unwrap();
        let (t, v) = home.get(&later).unwrap();
        assert!(t == (MAY + 50) * 1000 && v.contains("\"done\":true"), "{like:?} {v}");
        // A clock over there that is wrong does not win for ever.
        s.world().people.get_mut(&1).unwrap().marks.insert(1, seen(MAY * 2));
        m.go(&plan_of(&s), &home).unwrap();
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64;
        assert!(home.get(&later).unwrap().0 <= now);
    }
}

#[test]
fn a_heart_that_was_taken_away_here_stays_away() {
    let (s, dir, home) = (Stand::new(Like::Jellyfin12, world(Like::Jellyfin12), ""), Room::new(), mine());
    let m = ready(&s, &dir);
    let p = plan(&m, &home);
    m.go(&p, &home).unwrap();
    let k = format!("list|{}|{}", who(&home, "Bo"), film_key(101));
    home.set(&k, home.get(&k).unwrap().0 + 1, "null");
    m.go(&p, &home).unwrap();
    assert_eq!(home.get(&k).unwrap().1, "null");
}

#[test]
fn playlists_follow_whoever_changed_them_last() {
    for like in [Like::Jellyfin12, Like::Emby, Like::Plex] {
        let (s, dir, home) = (Stand::new(like, world(like), ""), Room::new(), mine());
        let m = ready(&s, &dir);
        let p = plan_of(&s);
        m.go(&p, &home).unwrap();
        let k = home.keys("play|0|")[0].clone();
        let items = |home: &Mine| serde_json::from_str::<Value>(&home.get(&k).unwrap().1).unwrap()["items"].as_array().unwrap().len();
        assert_eq!(items(&home), 3);
        let sunday = |f: &dyn Fn(&mut Bunch)| f(&mut s.world().lists[2]);
        // Changed there, not here.
        sunday(&|l| (l.items, l.when) = (vec![1], MAY + 10));
        m.go(&p, &home).unwrap();
        assert_eq!((items(&home), home.get(&k).unwrap().0), (1, (MAY + 10) * 1000));
        // Changed here, not there.
        home.set(&k, (MAY + 20) * 1000, r#"{"items":["a","b"],"name":"Monday"}"#);
        m.go(&p, &home).unwrap();
        assert_eq!(items(&home), 2);
        // Changed on both, here later; then there later.
        sunday(&|l| (l.items, l.when) = (vec![1, 2, 3], MAY + 15));
        m.go(&p, &home).unwrap();
        assert_eq!(items(&home), 2);
        sunday(&|l| (l.items, l.when) = (vec![1, 2, 3, 11], MAY + 30));
        m.go(&p, &home).unwrap();
        assert_eq!(items(&home), 4);
        // Removed here: it stays away.
        home.set(&k, (MAY + 40) * 1000, "null");
        m.go(&p, &home).unwrap();
        assert_eq!(home.get(&k).unwrap().1, "null");
        assert_eq!(home.keys("play|0|").len(), 1);
    }
}

#[test]
fn a_collection_that_was_changed_or_removed_here_is_left_alone() {
    let (s, dir, home) = (Stand::new(Like::Jellyfin12, world(Like::Jellyfin12), ""), Room::new(), mine());
    let m = ready(&s, &dir);
    let p = plan_of(&s);
    m.go(&p, &home).unwrap();
    let members = |home: &Mine| home.items.lock().unwrap().iter().find(|i| i.sort == Sort::Collection).map(|c| c.members.len());
    s.world().boxes[0].items = vec![1, 2, 3];
    m.go(&p, &home).unwrap();
    assert_eq!((members(&home), home.made.load(SeqCst)), (Some(3), 1), "it follows");
    home.items.lock().unwrap().iter_mut().find(|i| i.sort == Sort::Collection).unwrap().members.pop();
    s.world().boxes[0].items = vec![1];
    m.go(&p, &home).unwrap();
    assert_eq!(members(&home), Some(2), "changed here");
    home.items.lock().unwrap().retain(|i| i.sort != Sort::Collection);
    m.go(&p, &home).unwrap();
    assert_eq!(members(&home), None, "removed here");
}

#[test]
fn what_was_not_here_comes_with_its_file() {
    for like in ALL {
        let (s, dir, home) = (Stand::new(like, world(like), ""), Room::new(), mine());
        let m = ready(&s, &dir);
        let mut p = plan(&m, &home);
        if like == Like::Plex {
            p.people.insert("12346".into(), Choice::New { name: "Bo".into(), face: "".into(), color: "".into(), kids: false });
        }
        m.go(&p, &home).unwrap();
        // A new program, without a login.
        let m = Moving::new(dir.0.clone(), app(&s));
        let asked = s.log.lock().unwrap().len();
        assert_eq!(m.again(&home).unwrap(), 0);
        home.items.lock().unwrap().push(title(104, Sort::Movie, "Safety Last!", 1923, "", "s/safety.mkv", 3));
        assert_eq!(m.again(&home).unwrap(), if like == Like::Plex { 1 } else { 2 });
        let bo = who(&home, "Bo");
        assert_eq!(home.get(&format!("seen|{bo}|{}", film_key(104))).unwrap().0, (MAY + 10) * 1000);
        if like != Like::Plex {
            assert!(home.get(&format!("list|{bo}|{}", film_key(104))).is_some());
            // In its place in the playlist.
            assert!(home.keys(&format!("play|{bo}|")).iter().any(|k| home.get(k).unwrap().1.contains(&format!("[\"{}\",\"{}\",\"{}|1x1\"]", film_key(102), film_key(104), show_key()))));
        }
        let c = home.items.lock().unwrap().iter().find(|i| i.sort == Sort::Collection).cloned().unwrap();
        assert_eq!(c.members, [hex(101), hex(102), hex(104)]);
        assert_eq!(m.left().iter().filter(|x| x.name == "Safety Last!").count(), 0);
        let puts = home.puts.load(SeqCst);
        assert_eq!((m.again(&home).unwrap(), home.puts.load(SeqCst), s.log.lock().unwrap().len()), (0, puts, asked));
    }
}

#[test]
fn changes_by_hand_and_ratings_only_when_wanted() {
    for like in ALL {
        let mut w = world(like);
        w.titles[0].locked = true;
        let (s, dir, home) = (Stand::new(like, w, ""), Room::new(), mine());
        let m = ready(&s, &dir);
        m.go(&plan_of(&s), &home).unwrap();
        assert!(home.hands.lock().unwrap().is_empty() && home.stars.lock().unwrap().is_empty());
        m.go(&Plan { hand: true, stars: true, ..plan_of(&s) }, &home).unwrap();
        let h = home.hands.lock().unwrap().clone();
        assert_eq!((h.len(), &h[0].id, Value::Object(h[0].change.clone())), (1, &hex(101), json!({"about": "Written by hand."})), "{like:?}");
        let stars = home.stars.lock().unwrap().clone();
        assert!(!stars.is_empty() && stars.iter().all(|x| *x == Stars { who: "0".into(), title: film_key(101), stars: 9., t: MAY * 1000 }), "{stars:?}");
        // Whoever wrote something here keeps it.
        home.items.lock().unwrap()[0].layers.hand.about = Some("Mine.".into());
        m.go(&Plan { hand: true, ..plan_of(&s) }, &home).unwrap();
        assert_eq!(home.hands.lock().unwrap().len(), 1);
    }
}

#[test]
fn somebody_who_is_gone() {
    for like in [Like::Jellyfin12, Like::Emby] {
        // Between the look and the run, there.
        let (s, dir, home) = (Stand::new(like, world(like), ""), Room::new(), mine());
        let m = ready(&s, &dir);
        let p = plan(&m, &home);
        s.world().people.remove(&3);
        let state = m.go(&p, &home).unwrap();
        assert!(state.done && state.problems.iter().any(|x| x.contains("no longer on")), "{state:?}");
        assert!(who(&home, "Cy").is_empty() && !home.keys("seen|0|").is_empty());

        // In the middle of the run.
        let (home, dir) = (mine(), Room::new());
        *s.world() = world(like);
        let m = ready(&s, &dir);
        let world = std::sync::Mutex::new(Some(()));
        let bo = id(like, 'u', 2);
        let gone = Arc::new(AtomicUsize::new(0));
        let g = gone.clone();
        *s.hook.lock().unwrap() = Some(Box::new(move |q| {
            if q.contains("IsResumable") && q.contains(&bo) && world.lock().unwrap().take().is_some() {
                g.store(1, SeqCst);
            }
        }));
        // The stand-in is locked while it answers, so the person goes from here.
        std::thread::scope(|t| {
            t.spawn(|| {
                while gone.load(SeqCst) == 0 {
                    std::thread::sleep(std::time::Duration::from_micros(200));
                }
                s.world().people.remove(&2);
            });
            let state = m.go(&p, &home).unwrap();
            assert!(state.done && state.problems.iter().any(|x| x.contains("Bo was removed")), "{state:?}");
        });
        assert!(!home.keys(&format!("seen|{}|", who(&home, "Cy"))).is_empty(), "the others go on");

        // Removed in LectusPlay after the first run: nothing comes for the old number, and as somebody new they get a new one.
        *s.hook.lock().unwrap() = None;
        *s.world() = world_again(like);
        let bo = who(&home, "Bo");
        home.set(&format!("person|{bo}"), 9_000_000_000_000, "null");
        let state = m.go(&Plan { people: BTreeMap::from([(id(like, 'u', 2), Choice::Is { who: bo.clone() })]), ..Plan::default() }, &home).unwrap();
        assert!(state.problems[0].contains("no longer in LectusPlay"));
        m.go(&p, &home).unwrap();
        assert!(!who(&home, "Bo").is_empty() && who(&home, "Bo") != bo);
    }
}
fn world_again(like: Like) -> World {
    world(like)
}

#[test]
fn a_stopped_run_goes_on_where_it_was() {
    for like in [Like::Jellyfin12, Like::Emby, Like::Plex] {
        let w = many(like, 1500);
        let whole = {
            let (s, dir, home) = (Stand::new(like, w.clone(), ""), Room::new(), shelf_of(1500));
            let state = {
                let m = ready(&s, &dir);
                m.go(&plan_of(&s), &home).unwrap()
            };
            (home.all(), state.people)
        };
        for after in [1, 4, 7, 12] {
            let (s, dir, home) = (Stand::new(like, w.clone(), ""), Room::new(), shelf_of(1500));
            let m = Arc::new(ready(&s, &dir));
            let (n, x) = (AtomicUsize::new(0), Arc::downgrade(&m));
            *s.hook.lock().unwrap() = Some(Box::new(move |_| {
                if n.fetch_add(1, SeqCst) == after {
                    x.upgrade().unwrap().stop()
                }
            }));
            let from = std::time::Instant::now();
            let e = m.go(&plan_of(&s), &home).unwrap_err();
            assert_eq!((e.words.as_str(), m.state().why.as_str(), m.state().on), ("Stopped.", "Stopped.", false));
            assert!(from.elapsed().as_secs() < 5);
            *s.hook.lock().unwrap() = None;
            drop(m);
            // The program was started anew.
            let m = ready(&s, &dir);
            let before = s.log.lock().unwrap().len();
            let plan = m.overview(&home).unwrap().unfinished.expect("something to go on with");
            assert_eq!(plan, plan_of(&s));
            let state = m.go(&plan, &home).unwrap();
            assert!(home.all() == whole.0 && state.people == whole.1, "{like:?} {after}: {:?} {:?}", state.people, whole.1);
            if after == 12 {
                assert!(s.log.lock().unwrap()[before..].iter().filter(|q| q.contains("startIndex=0&") && q.contains("IsPlayed") && !q.contains("limit=1")).count() == 0 || like == Like::Plex);
            }
            assert!(m.overview(&home).unwrap().unfinished.is_none());
        }
    }
}

/// So many films, all seen by Ada.
fn many(_: Like, n: usize) -> World {
    let titles = (1..=n).map(|i| film(i, &format!("Reel {i}"), 1920, &format!("tt9{i:06}"), &format!("/there/films/Reel {i} (1920)/reel.mkv"))).collect();
    let marks = (1..=n).map(|i| (i, seen(MAY + i as i64))).collect();
    World { titles, people: BTreeMap::from([(1, Someone { name: "Ada".into(), admin: true, marks, ..Someone::default() })]), ..World::default() }
}
fn shelf_of(n: usize) -> Mine {
    Mine::new((1..=n).filter(|i| i % 10 != 0).map(|i| title(i, Sort::Movie, &format!("Reel {i}"), 1920, &format!("tt9{i:06}"), &format!("elsewhere/{i}.mkv"), 1)).collect())
}

#[test]
fn one_broken_title_does_not_stop_the_others() {
    let mut w = many(Like::Jellyfin12, 450);
    w.broken = 237;
    let (s, dir, home) = (Stand::new(Like::Jellyfin12, w, ""), Room::new(), shelf_of(450));
    let m = ready(&s, &dir);
    let state = m.go(&plan_of(&s), &home).unwrap();
    assert_eq!(home.keys("seen|0|").len(), 450 - 45 - 1);
    assert!(state.problems.iter().any(|p| p.contains("problem of its own with 1 of the titles")), "{:?}", state.problems);
}

#[test]
fn signing_in() {
    let s = Stand::new(Like::Jellyfin12, world(Like::Jellyfin12), "");
    let dir = Room::new();
    let m = Moving::new(dir.0.clone(), app(&s));
    assert_eq!(m.sign_in(&way_in(s.like)).unwrap_err().brief, "No address");
    m.look(&s.at).unwrap();
    assert_eq!(m.overview(&mine()).unwrap_err().brief, "Not signed in");
    let bad = |name: &str, password: &str| m.sign_in(&SignIn::Password { name: name.into(), password: password.into() }).unwrap_err();
    let e = bad("Ada", "wrong-secret");
    assert!(e.words.contains("does not know this name with this password") && !format!("{e:?}").contains("wrong-secret"));
    assert!(bad("Bo", PASSWORD).words.contains("not an admin"));
    assert_eq!(s.asked("Sessions/Logout"), 1, "that token is given back");
    assert!(m.sign_in(&SignIn::Key("nonsense\r\nX: y".into())).unwrap_err().words.contains("does not take this key"));
    m.sign_in(&SignIn::Key(TOKEN.into())).unwrap();
    assert_eq!(m.overview(&mine()).unwrap().people.len(), 3);
    // Quick Connect.
    let c = m.code().unwrap();
    assert_eq!((c.code.as_str(), m.coded().unwrap()), ("123456", false));
    s.world().approved = true;
    assert!(m.coded().unwrap());
    assert_eq!(m.picture(&id(s.like, 'u', 2)).unwrap(), b"\xff\xd8picture");

    let s = Stand::new(Like::Plex, world(Like::Plex), "");
    let m = Moving::new(dir.0.clone(), app(&s));
    m.look(&s.at).unwrap();
    assert!(m.sign_in(&SignIn::Key("bad".into())).unwrap_err().words.contains("does not take this token"));
    assert!(m.sign_in(&SignIn::Key("guest-token".into())).unwrap_err().words.contains("not the one of the server's owner"));
    let c = m.code().unwrap();
    assert_eq!((c.code.as_str(), c.page.as_str(), m.coded().unwrap()), ("AB2C", "https://plex.tv/link/?pin=AB2C", false));
    s.world().approved = true;
    assert!(m.coded().unwrap());
    assert_eq!(m.overview(&mine()).unwrap().people.len(), 3);

    let s = Stand::new(Like::Emby, world(Like::Emby), "");
    let m = Moving::new(dir.0.clone(), app(&s));
    assert!(!m.look(&s.at).unwrap().code);
    assert!(m.code().is_err());
    assert_eq!(m.amounts(), Err(m.overview(&mine()).unwrap_err()));
    m.sign_in(&way_in(Like::Emby)).unwrap();
    assert_eq!(m.amounts().unwrap(), Amounts { hearts: 3, lists: 3, collections: 1 });
}

#[test]
fn a_set_that_the_library_made_by_itself_is_not_made_again() {
    let mut w = world(Like::Jellyfin12);
    w.boxes[0].set = "4711";
    let (s, dir, home) = (Stand::new(Like::Jellyfin12, w, ""), Room::new(), mine());
    {
        let mut l = home.items.lock().unwrap();
        l[0].facts.collection = Some(("Old ones".into(), "4711".into()));
        let mut set = title(700, Sort::Collection, "Old ones", 0, "", "", 0);
        set.members = vec![hex(101), hex(103)];
        l.push(set);
    }
    let m = ready(&s, &dir);
    let state = m.go(&plan_of(&s), &home).unwrap();
    assert_eq!((state.collections, home.made.load(SeqCst)), (1, 0));
}

/// A child must not see a folder that only has the same name.
#[test]
fn a_folder_that_is_not_surely_the_same_is_not_opened_to_a_child() {
    let mut w = world(Like::Jellyfin12);
    w.people.get_mut(&3).unwrap().policy["EnabledFolders"] = json!([id(Like::Jellyfin12, 'f', 1), id(Like::Jellyfin12, 'f', 2)]);
    let (s, dir) = (Stand::new(Like::Jellyfin12, w, ""), Room::new());
    for chosen in [false, true] {
        let home = mine();
        let m = ready(&s, &dir);
        let mut p = plan(&m, &home);
        if chosen {
            p.folders.insert(id(Like::Jellyfin12, 'f', 1), "films".into());
        }
        let state = m.go(&p, &home).unwrap();
        let l = home.get(&format!("limit|{}", who(&home, "Cy"))).unwrap().1;
        assert_eq!((l.contains("\"films\""), state.problems.iter().any(|p| p.contains("may see “Films” there"))), (chosen, !chosen), "{l} {:?}", state.problems);
    }
}

#[test]
fn a_very_long_playlist_fits_into_a_record() {
    let mut w = many(Like::Jellyfin12, 3000);
    w.lists = vec![Bunch { n: 1, name: "All".into(), owner: 1, items: (1..=3000).collect(), when: MAY, ..Bunch::default() }];
    let (s, dir, home) = (Stand::new(Like::Jellyfin12, w, ""), Room::new(), shelf_of(3000));
    let m = ready(&s, &dir);
    let state = m.go(&plan_of(&s), &home).unwrap();
    let v = home.get(&home.keys("play|0|")[0]).unwrap().1;
    assert!(v.len() < 64 << 10 && v.len() > 50_000 && state.problems.iter().any(|p| p.contains("too long")), "{} {:?}", v.len(), state.problems);
    let puts = home.puts.load(SeqCst);
    m.go(&plan_of(&s), &home).unwrap();
    assert_eq!(home.puts.load(SeqCst), puts);
}

/// Answers everything with this.
fn says(what: &'static str) -> String {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let at = l.local_addr().unwrap().to_string();
    std::thread::spawn(move || {
        for mut s in l.incoming().flatten() {
            use std::io::{Read, Write};
            let _ = s.read(&mut [0; 4096]);
            let _ = write!(s, "HTTP/1.1 {what}");
        }
    });
    at
}

#[test]
fn what_an_address_is() {
    let dir = Room::new();
    for (like, kind) in [(Like::Jellyfin12, Kind::Jellyfin), (Like::Jellyfin109, Kind::Jellyfin), (Like::Emby, Kind::Emby), (Like::Plex, Kind::Plex)] {
        // Behind a reverse proxy, in all the ways people write it.
        let s = Stand::new(like, world(like), "/films");
        let m = Moving::new(dir.0.clone(), app(&s));
        let host = s.at.trim_start_matches("http://").to_string();
        for typed in [format!("{host}/films"), format!(" {}/films/ ", s.at), format!("{host}/films/web/index.html#!/home"), format!("{}/films/web/#/home.html", s.at)] {
            let f = m.look(&typed).unwrap_or_else(|e| panic!("{like:?} {typed}: {e}"));
            assert_eq!((f.kind, f.address.as_str()), (kind, format!("{}/films", s.at).as_str()));
        }
        m.sign_in(&way_in(like)).unwrap();
        // Where it is not, it sends to its page: that is no server.
        assert!(m.look(&s.at).unwrap_err().words.contains("not Jellyfin, Emby or Plex"));
    }
    let s = Stand::new(Like::Jellyfin12, world(Like::Jellyfin12), "");
    let m = Moving::new(dir.0.clone(), app(&s));
    let why = |at: &str| m.look(at).unwrap_err().words;
    assert!(why(&says("200 OK\r\nContent-Length: 15\r\n\r\n<html>hi</html>")).contains("not Jellyfin, Emby or Plex"));
    assert!(why(&says("200 OK\r\nContent-Length: 2\r\n\r\n{}")).contains("not Jellyfin, Emby or Plex"));
    assert!(why(&says("503 Busy\r\nContent-Length: 0\r\n\r\n")).contains("still starting"));
    assert!(why(&says("200 OK\r\nContent-Length: 58\r\n\r\n{\"LectusPlay\":\"0.4.0\",\"Id\":\"x\",\"Version\":\"12.4.0\",\"a\":123}")).contains("LectusPlay Home itself"));
    assert!(why("127.0.0.1:1").contains("No answer from 127.0.0.1"));
    assert!(why("").contains("Type the address"));
    // Sent on to where it really is.
    let to: &'static str = Box::leak(format!("301 Moved\r\nLocation: {}/System/Info/Public\r\nContent-Length: 0\r\n\r\n", s.at).into_boxed_str());
    assert_eq!(m.look(&says(to)).unwrap().address, s.at);
}

/// The most memory this program ever had, in MB.
fn memory() -> u64 {
    let s = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    s.lines().find_map(|l| l.strip_prefix("VmHWM:")).and_then(|l| l.trim().split(' ').next()?.parse::<u64>().ok()).unwrap_or(0) / 1024
}

/// Run alone for the memory: `cargo test --test moving -- --ignored --nocapture --test-threads 1`
#[test]
#[ignore]
fn twenty_thousand() {
    for like in ALL {
        let (s, dir, home) = (Stand::new(like, many(like, 20_000), ""), Room::new(), shelf_of(20_000));
        let m = ready(&s, &dir);
        let before = memory();
        let from = std::time::Instant::now();
        let state = m.go(&plan_of(&s), &home).unwrap();
        let first = from.elapsed();
        assert_eq!((home.keys("seen|0|").len(), state.people[0].seen, state.people[0].left), (18_000, 18_000, 2000));
        let (puts, from) = (home.puts.load(SeqCst), std::time::Instant::now());
        m.go(&plan_of(&s), &home).unwrap();
        assert_eq!(home.puts.load(SeqCst), puts);
        println!("{like:?}: first {first:?}, second {:?}, {} questions, memory {before} -> {} MB with the stand-in and both libraries in it", from.elapsed(), s.log.lock().unwrap().len(), memory());
    }
    assert_eq!(Json::read("null"), Some(Json::Null));
}
