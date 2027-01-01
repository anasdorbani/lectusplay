//! Films to take along, against a server in this file that is a TV service, a Jellyfin and a Home at once. Everything from outside (clock, network, room) is moved by hand.

#[path = "loads/stand.rs"]
mod stand;

use lectusplay_core::*;
use stand::*;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::Ordering::SeqCst;
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn films(at: &Path) -> Vec<PathBuf> {
    let mut l = vec![];
    for d in fs::read_dir(at).into_iter().flatten().flatten().filter(|d| d.path().is_dir()) {
        l.extend(films(&d.path()));
    }
    l.extend(fs::read_dir(at).into_iter().flatten().flatten().map(|f| f.path()).filter(|f| f.file_name().unwrap().to_string_lossy().starts_with("film.")));
    l
}
fn state(q: &Loads, who: &str, of: &LoadOf) -> (LoadState, &'static str) {
    q.get(who, of).map_or((LoadState::Failed, "gone"), |l| (l.state, l.waits))
}
fn words(q: &Loads, who: &str, of: &LoadOf) -> String {
    q.get(who, of).unwrap().words
}
/// The small disk of this computer: one test after the other.
fn small_disk() -> std::sync::MutexGuard<'static, ()> {
    static ONE: Mutex<()> = Mutex::new(());
    ONE.lock().unwrap_or_else(|e| e.into_inner())
}
const WAITS: LoadState = LoadState::Waits;
const HERE: LoadState = LoadState::Here;

#[test]
fn a_film_of_a_tv_service() {
    let s = Stand::new();
    let w = World::new(&s);
    let d = Dir::new("tv");
    let q = d.open(&w);
    s.film("/movie/7.mkv", mp4(3 << 20, 7), "\"a\"");
    let of = film(TV, "7", "Lantern Road");
    // Wi-Fi only, unless somebody allows more.
    *w.net.lock().unwrap() = LoadNet::Paid;
    let id = q.ask(ask("mia", &of)).unwrap();
    assert_eq!((q.work(&Cancel::new()), state(&q, "mia", &of)), (None, (WAITS, "wifi")));
    *w.net.lock().unwrap() = LoadNet::None;
    q.work(&Cancel::new());
    assert_eq!((state(&q, "mia", &of), s.asked("/movie/7.mkv")), ((WAITS, "net"), 0));
    // Its service lets only one person watch, and somebody does.
    *w.net.lock().unwrap() = LoadNet::Free;
    w.busy.store(true, SeqCst);
    q.work(&Cancel::new());
    assert_eq!((state(&q, "mia", &of), s.asked("/movie/7.mkv")), ((WAITS, "busy"), 0));
    w.busy.store(false, SeqCst);
    // The line breaks after a megabyte, and again: it goes on where it was.
    s.cut(1 << 20);
    assert_eq!(q.work(&Cancel::new()).map(|t| t.as_secs()), Some(4), "it is tried again in five seconds");
    let l = q.get("mia", &of).unwrap();
    assert!(l.waits == "server" && l.part > 0.3 && l.part < 0.4 && l.bytes == s.long("/movie/7.mkv"), "{l:?}");
    q.again();
    q.work(&Cancel::new());
    s.cut(0);
    q.again();
    assert_eq!(q.work(&Cancel::new()), None);
    let ranges = s.ranges("/movie/7.mkv");
    assert_eq!(ranges, ["bytes=0-".to_string(), format!("bytes={}-", 1 << 20), format!("bytes={}-", 2 << 20), format!("bytes={}-", s.long("/movie/7.mkv") - 1)]);
    let p = q.play(&id, "mia").unwrap();
    assert!(p.file.ends_with("film.mp4"), "by what is in it, not by its name: {:?}", p.file);
    assert_eq!(fs::read(&p.file).unwrap(), s.bytes("/movie/7.mkv"));
    // What stands on its page, without any connection.
    *w.net.lock().unwrap() = LoadNet::None;
    s.stop();
    let page = q.page(&id, "mia").unwrap();
    assert_eq!((page.details.plot.as_str(), fs::read(&page.details.picture).unwrap()), ("A road at night.", b"poster".to_vec()));
    assert_eq!(state(&q, "mia", &of), (HERE, ""));
    assert_eq!(q.list("mia")[0].picture, page.details.picture);
    // Nobody else has it. A second person who wants it gets the same file.
    assert!(q.list("leo").is_empty() && q.play(&id, "leo").is_none() && q.page(&id, "leo").is_none() && q.get("leo", &of).is_none());
    q.ask(ask("leo", &of)).unwrap();
    assert_eq!((state(&q, "leo", &of), films(&d.at).len()), ((HERE, ""), 1));
    assert!(q.take_away(&id, "mia") && q.play(&id, "mia").is_none() && q.play(&id, "leo").is_some());
    drop(p);
    // While somebody watches it stays.
    let p = q.play(&id, "leo").unwrap();
    assert!(!q.take_away(&id, "leo") && p.file.is_file());
    drop(p);
    assert!(q.take_away(&id, "leo") && films(&d.at).is_empty() && q.list("leo").is_empty());
    // The login is nowhere on the disk.
    assert!(!d.all().contains(SECRET));
}

#[test]
fn what_cannot_be_taken_along() {
    let s = Stand::new();
    let w = World::new(&s);
    let d = Dir::new("not");
    let q = d.open(&w);
    s.film("/movie/1.mkv", b"#EXTM3U\n#EXTINF:5,\na.ts\n".to_vec(), "");
    s.film("/movie/2.mkv", b"<html>Your subscription</html>".to_vec(), "");
    let l = ["1", "2", "3"].map(|n| film(TV, n, "A Film"));
    l.iter().for_each(|of| _ = q.ask(ask("mia", of)));
    q.work(&Cancel::new());
    assert!(words(&q, "mia", &l[0]).contains("only plays as a stream") && words(&q, "mia", &l[1]).contains("cannot be taken along"));
    assert_eq!(words(&q, "mia", &l[2]), "Your service does not have this any more.");
    assert!(films(&d.at).iter().all(|f| fs::metadata(f).unwrap().len() == 0));
    // A server that does not let this person take it.
    let of = film(JELLYFIN, "kept", "The Kept One");
    q.ask(ask("mia", &of)).unwrap();
    q.work(&Cancel::new());
    assert_eq!(words(&q, "mia", &of), "Your server does not let you take this along.");
    assert_eq!(s.asked("/Items/kept/Download"), 0);
}

#[test]
fn it_changed_there_meanwhile() {
    let s = Stand::new();
    let w = World::new(&s);
    let d = Dir::new("changed");
    let q = d.open(&w);
    let of = film(TV, "7", "Lantern Road");
    // Another file of the same length: only its tag says so.
    s.film("/movie/7.mkv", mp4(2 << 20, 1), "\"a\"");
    s.cut(1 << 20);
    let id = q.ask(ask("mia", &of)).unwrap();
    q.work(&Cancel::new());
    s.film("/movie/7.mkv", mp4(2 << 20, 2), "\"b\"");
    s.cut(0);
    for _ in 0..3 {
        q.again();
        q.work(&Cancel::new());
    }
    assert_eq!(fs::read(q.play(&id, "mia").unwrap().file).unwrap(), s.bytes("/movie/7.mkv"));
    // It changes while it is on its way: the end would be of another film.
    let of = film(TV, "8", "Lantern Road 2");
    s.film("/movie/8.mkv", mp4(2 << 20, 1), "\"a\"");
    s.change_at("/movie/8.mkv", 1 << 20, "\"b\"");
    let id = q.ask(ask("mia", &of)).unwrap();
    q.work(&Cancel::new());
    assert!(q.play(&id, "mia").is_none());
    q.again();
    q.work(&Cancel::new());
    assert_eq!(fs::read(q.play(&id, "mia").unwrap().file).unwrap(), s.bytes("/movie/8.mkv"));
    // One that is cut short where it lies is never taken for a whole one, and not fetched for ever.
    let of = film(TV, "9", "Half a Film");
    let whole = mp4(1 << 20, 3);
    s.film("/movie/9.mkv", whole[..whole.len() / 2].to_vec(), "\"a\"");
    q.ask(ask("mia", &of)).unwrap();
    for _ in 0..9 {
        q.again();
        q.work(&Cancel::new());
    }
    assert!(words(&q, "mia", &of).contains("broken") && s.asked("/movie/9.mkv") <= 10, "{}", s.asked("/movie/9.mkv"));
}

#[test]
fn room_and_rules() {
    let s = Stand::new();
    let w = World::new(&s);
    let d = Dir::new("room");
    let q = d.open(&w);
    let l = ["1", "2"].map(|n| film(TV, n, "A Film"));
    for n in ["1", "2"] {
        s.film(&format!("/movie/{n}.mkv"), mp4(1 << 20, 5), "\"a\"");
    }
    // The device needs some room for itself.
    w.free.store(1_000_500_000, SeqCst);
    let id = q.ask(ask("mia", &l[0])).unwrap();
    q.work(&Cancel::new());
    assert_eq!((state(&q, "mia", &l[0]), films(&d.at).len()), ((WAITS, "full"), 1));
    w.free.store(u64::MAX, SeqCst);
    q.again();
    q.work(&Cancel::new());
    assert_eq!(state(&q, "mia", &l[0]), (HERE, ""));
    // The owner's limit. The film says how long it is only when it begins.
    q.set_rules(LoadRules { most_gb: 1, ..q.rules() });
    s.pretend("/movie/2.mkv", 999_500_000);
    q.ask(ask("mia", &l[1])).unwrap();
    q.work(&Cancel::new());
    assert_eq!(state(&q, "mia", &l[1]), (WAITS, "limit"));
    q.take_away(&q.get("mia", &l[1]).unwrap().id, "mia");
    // Seen: it goes after a while, but not while somebody is in it, and not for somebody else.
    q.ask(ask("leo", &l[0])).unwrap();
    let t = w.now.load(SeqCst);
    w.place("mia", &l[0], LoadPlace { pos: 5400, len: 5400, done: true, at: t + 1000 });
    w.place("leo", &l[0], LoadPlace { pos: 300, len: 5400, done: false, at: t + 1000 });
    w.now.store(t + 5 * 60_000, SeqCst);
    q.work(&Cancel::new());
    assert!(q.get("mia", &l[0]).is_some());
    w.now.store(t + 20 * 60_000, SeqCst);
    q.work(&Cancel::new());
    assert!(q.get("mia", &l[0]).is_none() && q.get("leo", &l[0]).is_some());
    let p = q.play(&id, "leo").unwrap();
    w.place("leo", &l[0], LoadPlace { pos: 5400, len: 5400, done: true, at: t + 60_000 });
    q.work(&Cancel::new());
    assert!(p.file.is_file());
    drop(p);
    q.work(&Cancel::new());
    assert!(films(&d.at).is_empty());
    // It ends after some days when the owner wants that.
    q.set_rules(LoadRules { days: 3, ..q.rules() });
    q.ask(ask("kim", &l[0])).unwrap();
    q.work(&Cancel::new());
    w.now.fetch_add(2 * 86_400_000, SeqCst);
    q.work(&Cancel::new());
    assert_eq!(state(&q, "kim", &l[0]), (HERE, ""));
    w.now.fetch_add(2 * 86_400_000, SeqCst);
    q.work(&Cancel::new());
    assert!(q.get("kim", &l[0]).is_none());
}

#[test]
fn the_next_episodes() {
    let s = Stand::new();
    let w = World::new(&s);
    let d = Dir::new("next");
    let q = d.open(&w);
    for n in 1..=6 {
        s.film(&format!("/series/{n}.mkv"), mp4(100_000, n), "\"a\"");
    }
    let show = LoadOf { service: TV, kind: Kind::Series, title: "s1".into(), name: "The Keeper’s Log".into(), ..LoadOf::default() };
    let have = |who: &str| {
        let mut l: Vec<(i32, bool)> = q.list(who).iter().map(|l| (l.of.episode.as_ref().unwrap().number, l.state == HERE)).collect();
        l.sort();
        l
    };
    q.follow(LoadFollow { who: "mia".into(), of: show.clone(), next: 3, seen_go: true });
    q.work(&Cancel::new());
    assert_eq!(have("mia"), [(1, true), (2, true), (3, true)]);
    assert!(q.list("mia").iter().all(|l| l.auto) && have("leo").is_empty());
    // The first is seen and the second begun: the first goes, one more comes. Nothing is asked again for that.
    let of = |n: i32| LoadOf { episode: Some(LoadEpisode { season: 1, number: n, id: n.to_string(), name: String::new() }), ..show.clone() };
    let t = w.now.load(SeqCst);
    w.place("mia", &of(1), LoadPlace { pos: 1200, len: 1200, done: true, at: t + 1000 });
    w.place("mia", &of(2), LoadPlace { pos: 60, len: 1200, done: false, at: t + 2000 });
    w.now.store(t + 20 * 60_000, SeqCst);
    let _in = q.play(&q.get("mia", &of(2)).unwrap().id, "mia").unwrap();
    q.work(&Cancel::new());
    assert_eq!((have("mia"), w.lists.load(SeqCst)), (vec![(2, true), (3, true), (4, true)], 1));
    // They jump ahead: those in between were never begun and go, the one they are in stays.
    w.place("mia", &of(5), LoadPlace { pos: 60, len: 1200, done: false, at: t + 9000 });
    q.work(&Cancel::new());
    assert_eq!(have("mia"), [(2, true), (5, true), (6, true)]);
    // It is remembered, and no more come when somebody says so.
    drop(_in);
    drop(q);
    let q = d.open(&w);
    assert_eq!(q.follows("mia").len(), 1);
    q.follow(LoadFollow { next: 0, ..q.follows("mia")[0].clone() });
    assert!(q.follows("mia").is_empty() && q.list("mia").len() == 3);
}

#[test]
fn whose_it_is() {
    let s = Stand::new();
    let w = World::new(&s);
    let d = Dir::new("whose");
    let q = d.open(&w);
    s.film("/movie/1.mkv", mp4(100_000, 1), "");
    s.film("/movie/2.mkv", mp4(100_000, 2), "");
    let (a, b) = (film(TV, "1", "Night Boat"), film(TV, "2", "Small Boat"));
    w.never.lock().unwrap().push(("kid".into(), "1".into()));
    assert!(q.ask(ask("kid", &a)).is_none(), "they may not see it");
    let id = q.ask(ask("mia", &a)).unwrap();
    q.ask(ask("kid", &b)).unwrap();
    q.work(&Cancel::new());
    assert_eq!((q.list("mia").len(), q.list("kid").len()), (1, 1));
    // A limit that comes later counts at once, also without a connection.
    *w.net.lock().unwrap() = LoadNet::None;
    let of = q.list("kid")[0].id.clone();
    w.never.lock().unwrap().push(("kid".into(), "2".into()));
    assert!(q.list("kid").is_empty() && q.play(&of, "kid").is_none());
    w.never.lock().unwrap().pop();
    assert!(q.play(&of, "kid").is_some());
    // Home says that somebody is gone. What plays ends with the film.
    let p = q.play(&id, "mia").unwrap();
    q.people(&["kid"]);
    assert!(q.list("mia").is_empty() && q.play(&id, "mia").is_none() && p.file.is_file());
    drop(p);
    q.work(&Cancel::new());
    assert_eq!(films(&d.at).len(), 1);
    // This device is gone: everything of that service.
    q.without(TV);
    assert!(films(&d.at).is_empty() && q.list("kid").is_empty());
    drop(q);
    assert!(d.open(&w).list("kid").is_empty());
}

#[test]
fn home_makes_it_smaller() {
    let s = Stand::new();
    let w = World::new(&s);
    let d = Dir::new("home");
    let mut q = d.open(&w);
    let of = film(HOME, "aaaa000011112222", "The Copper Gate");
    s.made(mp4(2 << 20, 9));
    let sizes = w.server(HOME, "mia").unwrap().unwrap().load_sizes(&of.title, &Cancel::new()).unwrap();
    assert_eq!(sizes.iter().map(|s| (s.size, s.same)).collect::<Vec<_>>(), [(LoadSize::Best, true), (LoadSize::Good, false), (LoadSize::Small, false)]);
    let id = q.ask(LoadAsk { size: Some(LoadSize::Small), ..ask("mia", &of) }).unwrap();
    // Home is asked over any connection, so that it can begin; the film comes over Wi-Fi.
    *w.net.lock().unwrap() = LoadNet::Paid;
    assert_eq!(q.work(&Cancel::new()).map(|t| t.as_secs()), Some(10));
    assert_eq!(s.orders(), 1);
    *w.net.lock().unwrap() = LoadNet::Free;
    s.home("waits", 0., "busy");
    q.work(&Cancel::new());
    assert_eq!(state(&q, "mia", &of), (WAITS, "home busy"));
    s.home("making", 0.4, "");
    q.work(&Cancel::new());
    let l = q.get("mia", &of).unwrap();
    assert!(l.state == LoadState::Making && l.part == 0.4 && s.asked("/v1/downloads/00aa/file") == 0, "{l:?}");
    // The device starts again, and Home is not asked for a second one.
    drop(q);
    q = d.open(&w);
    s.home("ready", 1., "");
    s.cut(1 << 20);
    q.work(&Cancel::new());
    assert_eq!((state(&q, "mia", &of), s.orders()), ((WAITS, "server"), 1));
    // Home threw it away meanwhile, and makes it again.
    s.cut(0);
    s.home("gone", 0., "");
    q.again();
    q.work(&Cancel::new());
    s.home("ready", 1., "");
    for _ in 0..3 {
        q.again();
        q.work(&Cancel::new());
    }
    assert_eq!((state(&q, "mia", &of), s.orders()), ((HERE, ""), 2));
    assert_eq!(s.asked("/v1/downloads/00aa/had"), 1);
    // All that is on its page, with files for its pictures and none for what is not there.
    s.stop();
    let p = q.play(&id, "mia").unwrap();
    assert_eq!(fs::read(&p.file).unwrap(), mp4(2 << 20, 9));
    let more = &p.page.details.more;
    assert_eq!((p.page.details.plot.as_str(), more.tagline.as_str(), more.roles[0].name.as_str(), more.marks[0].mark.as_str()), ("A gate of copper.", "Do not open", "Ada Bell", "8.3"));
    assert_eq!(fs::read(&more.roles[0].picture).unwrap(), b"Ada Bell");
    assert_eq!(fs::read(&p.page.details.wide).unwrap(), b"wide");
    assert!(p.page.times.contains("introstartms=5000") && p.page.timeline.as_ref().unwrap().sheets.iter().all(|s| Path::new(s).is_file()));
    assert_eq!((p.page.subtitles.len(), p.page.subtitles[0].beside), (1, true));
    assert!(!d.all().contains(SECRET));
    // One that is taken away before it was here: Home need not make it, and hears so when it answers again.
    let s = Stand::new();
    w.home_is(&s);
    let of = film(HOME, "bbbb000011112222", "A Quiet River");
    let id = q.ask(LoadAsk { size: Some(LoadSize::Small), ..ask("mia", &of) }).unwrap();
    s.home("waits", 0., "");
    q.work(&Cancel::new());
    *w.net.lock().unwrap() = LoadNet::None;
    q.take_away(&id, "mia");
    q.work(&Cancel::new());
    drop(q);
    q = d.open(&w);
    assert_eq!(s.deleted(), 0);
    *w.net.lock().unwrap() = LoadNet::Free;
    q.work(&Cancel::new());
    q.work(&Cancel::new());
    assert_eq!(s.deleted(), 1);
}

#[test]
fn the_file_itself_with_its_subtitles() {
    let s = Stand::new();
    let w = World::new(&s);
    let d = Dir::new("itself");
    let q = d.open(&w);
    for (service, xid) in [(HOME, "aaaa000011112222"), (JELLYFIN, "f1")] {
        s.film(&format!("{}/Items/{xid}/Download", if service == HOME { "/media" } else { "" }), mp4(300_000, 4), "\"a\"");
        let of = film(service, xid, "The Copper Gate");
        s.home("same", 1., "");
        let id = q.ask(ask("mia", &of)).unwrap();
        q.work(&Cancel::new());
        let p = q.play(&id, "mia").unwrap();
        assert_eq!((fs::metadata(&p.file).unwrap().len(), p.page.subtitles.len()), (s.bytes(&format!("{}/Items/{xid}/Download", if service == HOME { "/media" } else { "" })).len() as u64, 1));
        assert!(p.page.subtitles[0].url.ends_with(".srt") && fs::read(&p.page.subtitles[0].url).unwrap() == b"words" && p.page.subtitles[0].language == "eng");
    }
    assert_eq!(s.asked("/v1/downloads/00aa/file"), 0);
}

#[test]
fn songs_and_their_covers() {
    let s = Stand::new();
    let w = World::new(&s);
    let d = Dir::new("songs");
    let q = d.open(&w);
    q.set_rules(LoadRules { days: 1, size: LoadSize::Small, ..LoadRules::default() });
    let song = |xid: &str, more: &str| LoadOf {
        song: Some(LoadSong { more: more.into(), picture: format!("{}/Items/a1/Images/Primary?tag=t1", lectusplay_core::jellyfin::HOME_PICTURE) }),
        ..film(HOME, xid, "First Water")
    };
    let songs = [song("s1", "{\"n\":1}"), song("s2", "")];
    // An MP3 with its name in front, and one without.
    let bytes = |x: &str| [x.as_bytes(), &[3, 0, 0, 0], &[7; 90_000]].concat();
    for (x, b) in [("s1", bytes("ID3")), ("s2", [&[0xff, 0xfb, 0x90][..], &[7; 50_000]].concat())] {
        s.film(&format!("/media/Items/{x}/Download"), b, "\"a\"");
    }
    let ids: Vec<String> = songs.iter().map(|of| q.ask(ask("mia", of)).unwrap()).collect();
    q.work(&Cancel::new());
    let l = q.songs("mia");
    assert!(l.iter().all(|x| x.state == HERE && x.size == LoadSize::Best && fs::read(&x.picture).unwrap() == b"poster"), "{l:?}");
    assert_eq!(l[0].picture, l[1].picture, "one file for the album");
    // Home had nothing to make, and films know nothing of it.
    assert_eq!((s.orders(), q.list("mia").len(), q.titles().len(), q.songs("ben").len(), q.song_services().len()), (0, 0, 0, 0, 1));
    let files = q.song_files(&[ids[1].clone(), "x".into(), ids[0].clone()], "mia");
    assert_eq!((fs::read(&files[0]).unwrap().len(), files[1].as_str(), fs::read(&files[2]).unwrap().len()), (50_003, "", 90_007));
    assert_eq!(q.song_files(&ids, "ben"), ["", ""]);
    // Heard or old: it stays. After a start it is as it was.
    w.place("mia", &songs[0], LoadPlace { done: true, at: w.now.load(SeqCst) + 1, ..LoadPlace::default() });
    w.now.fetch_add(9 * 86_400_000, SeqCst);
    q.work(&Cancel::new());
    drop(q);
    let q = d.open(&w);
    assert!(q.songs("mia").iter().any(|x| x.of == songs[0] && x.state == HERE));
    assert!(ids.iter().all(|id| q.take_away(id, "mia")) && q.songs("mia").is_empty() && !Path::new(&files[0]).exists());
    // One that is not there any more says so, and can be tried again.
    let gone = song("nobody", "");
    let id = q.ask(ask("mia", &gone)).unwrap();
    q.work(&Cancel::new());
    assert_eq!(state(&q, "mia", &gone).0, LoadState::Failed);
    s.film("/media/Items/nobody/Download", bytes("ID3"), "");
    q.first(&id);
    q.work(&Cancel::new());
    assert_eq!((state(&q, "mia", &gone).0, s.orders()), (HERE, 0));
}

#[test]
fn places_go_home_later() {
    let s = Stand::new();
    let w = World::new(&s);
    let d = Dir::new("places");
    let q = d.open(&w);
    *w.net.lock().unwrap() = LoadNet::None;
    let (a, b, c) = (film(JELLYFIN, "f1", "One"), film(JELLYFIN, "f2", "Two"), film(JELLYFIN, "nobody", "Three"));
    let at = 1_700_000_000_000;
    q.watched("mia", &a, LoadPlace { pos: 100, len: 900, done: false, at });
    q.watched("mia", &a, LoadPlace { pos: 300, len: 900, done: false, at: at + 5000 });
    q.watched("mia", &a, LoadPlace { pos: 200, len: 900, done: false, at: at + 1000 });
    q.watched("mia", &b, LoadPlace { pos: 100, len: 900, done: false, at });
    q.watched("mia", &c, LoadPlace { pos: 100, len: 900, done: true, at });
    // On the other device they were in the second one after that.
    s.seen("f1", "2023-11-14T22:13:00Z");
    s.seen("f2", "2023-11-14T23:00:00Z");
    drop(q);
    let q = d.open(&w);
    q.work(&Cancel::new());
    assert!(s.told().is_empty());
    *w.net.lock().unwrap() = LoadNet::Paid;
    q.work(&Cancel::new());
    q.work(&Cancel::new());
    let l = s.told();
    assert!(l.len() == 1 && l[0].contains("/UserItems/f1/UserData") && l[0].contains("\"PlaybackPositionTicks\":3000000000") && l[0].contains("2023-11-14T22:13:25Z"), "{l:?}");
}

#[test]
fn the_system_of_a_phone_goes_on() {
    let s = Stand::new();
    let w = World::new(&s);
    let d = Dir::new("handed");
    let mut q = d.open(&w);
    let (of, tv) = (film(HOME, "aaaa000011112222", "The Copper Gate"), film(TV, "7", "Lantern Road"));
    let whole = mp4(3 << 20, 9);
    s.made(whole.clone());
    s.film("/movie/7.mkv", mp4(100_000, 7), "\"a\"");
    let id = q.ask(ask("mia", &of)).unwrap();
    s.home("ready", 1., "");
    s.cut(1 << 20);
    q.work(&Cancel::new());
    s.cut(0);
    q.ask(ask("mia", &tv)).unwrap();
    // The app goes to sleep: only what Home has ready goes to the system, from where it is.
    let l = q.hand_over(&Cancel::new());
    assert!(l.len() == 1 && l[0].id == id && l[0].have == 1 << 20 && l[0].url.contains("/v1/downloads/00aa/file") && !l[0].tag.is_empty(), "{l:?}");
    assert!(l[0].headers.iter().any(|h| h.1.contains(SECRET)), "{:?}", l[0].headers);
    let n = s.asked("/v1/downloads/00aa/file");
    q.again();
    q.work(&Cancel::new());
    assert!(q.get("mia", &of).unwrap().state == LoadState::Coming && s.asked("/v1/downloads/00aa/file") == n, "nobody fetches it twice");
    assert_eq!(state(&q, "mia", &tv), (HERE, ""));
    // The app was closed meanwhile; the system still says what it does.
    drop(q);
    q = d.open(&w);
    q.handed(&[(id.clone(), 2 << 20)]);
    assert!(q.get("mia", &of).unwrap().part > 0.6);
    let file = d.at.join("brought");
    let rest = |from: usize| {
        fs::write(&file, &whole[from..]).unwrap();
        format!("bytes {from}-{}/{}", whole.len() - 1, whole.len())
    };
    for (code, from, tag) in [(404, 1 << 20, l[0].tag.as_str()), (206, 1 << 20, "\"other\""), (206, 2 << 20, &l[0].tag), (206, (1 << 20) - 5, "")] {
        assert!(!q.taken(&id, &file, code, &rest(from), tag), "{code} {from}");
    }
    assert!(!q.taken(&id, &file, 206, "bytes 7", &l[0].tag) && !q.taken("nothing", &file, 200, "", ""));
    assert!(q.taken(&id, &file, 206, &rest(1 << 20), &l[0].tag));
    q.work(&Cancel::new());
    assert_eq!(state(&q, "mia", &of), (HERE, ""));
    assert_eq!(fs::read(&q.play(&id, "mia").unwrap().file).unwrap(), whole);
    // Only its last byte was asked for, to see that it is still the same there.
    assert_eq!(s.ranges("/v1/downloads/00aa/file").last().unwrap(), &format!("bytes={}-", whole.len() - 1));
    // Somebody else brings a whole one, as a server does that cannot go on in the middle.
    let other = q.ask(ask("mia", &film(TV, "8", "Paper Boats"))).unwrap();
    fs::write(&file, &whole).unwrap();
    assert!(q.taken(&other, &file, 200, "", "") && !file.exists());
    fs::write(&file, "<html>").unwrap();
    assert!(!q.taken(&other, &file, 200, "", ""), "a page is no film");
    assert_eq!(state(&q, "mia", &film(TV, "8", "Paper Boats")).0, WAITS);
    // Nothing over a connection that costs, and none that Home still makes.
    *w.net.lock().unwrap() = LoadNet::Paid;
    q.ask(ask("mia", &film(HOME, "bbbb000011112222", "A Quiet River"))).unwrap();
    assert!(q.hand_over(&Cancel::new()).is_empty());
    *w.net.lock().unwrap() = LoadNet::Free;
    assert!(q.hand_over(&Cancel::new()).is_empty(), "Home was not asked for it yet");
}

#[test]
fn a_phone_that_moves_its_folder() {
    let s = Stand::new();
    let w = World::new(&s);
    let d = Dir::new("own");
    let of = film(TV, "7", "Lantern Road");
    s.film("/movie/7.mkv", mp4(100_000, 7), "\"a\"");
    let (old, new) = (d.at.join("old"), d.at.join("new"));
    let q = Loads::open(&d.at.join("list"), &old, w.clone()).unwrap();
    let id = q.ask(ask("mia", &of)).unwrap();
    q.work(&Cancel::new());
    assert_eq!(q.titles(), std::slice::from_ref(&of));
    drop(q);
    // An update of the app: the same folder has another name.
    fs::rename(&old, &new).unwrap();
    let q = Loads::open(&d.at.join("list"), &new, w).unwrap();
    assert!(state(&q, "mia", &of) == (HERE, "") && q.place() == (new.clone(), true));
    assert!(q.play(&id, "mia").unwrap().file.starts_with(&new));
}

#[test]
fn into_another_folder() {
    let _one = small_disk();
    let s = Stand::new();
    let w = World::new(&s);
    let d = Dir::new("move");
    // Another disk, where there is one.
    let card = Dir::on(Path::new("/dev/shm"), "move");
    let q = d.open(&w);
    let l = ["1", "2"].map(|n| film(TV, n, "A Film"));
    for (n, long) in [(1, 3 << 20), (2, 2 << 20)] {
        s.film(&format!("/movie/{n}.mkv"), mp4(long, n), "\"a\"");
    }
    let id = q.ask(ask("mia", &l[0])).unwrap();
    q.work(&Cancel::new());
    s.cut(1 << 20);
    q.ask(ask("mia", &l[1])).unwrap();
    q.work(&Cancel::new());
    let place = card.at.join("card");
    assert!(q.choose(Path::new("/proc/nothing")).unwrap_err().contains("Nothing can be written"));
    if fs::hard_link(d.at.join("list"), card.at.join("x")).is_err() {
        w.free.store(1_002_000_000, SeqCst);
        assert!(q.choose(&place).unwrap_err().contains("not enough room") && !films(&d.at).is_empty());
        w.free.store(u64::MAX, SeqCst);
    } else {
        eprintln!("only one disk here: it is not copied, only renamed");
    }
    q.choose(&place).unwrap();
    // Somebody watches: it plays on, and is moved when they are done.
    let p = q.play(&id, "mia").unwrap();
    s.cut(0);
    q.again();
    q.work(&Cancel::new());
    assert!(p.file.is_file() && p.file.starts_with(&d.at) && q.is_moving());
    assert_eq!(state(&q, "mia", &l[1]), (HERE, ""), "the new ones are fetched to the new place already");
    assert_eq!(s.ranges("/movie/2.mkv")[1], format!("bytes={}-", 1 << 20), "half of it came along");
    drop(p);
    q.work(&Cancel::new());
    assert!(!q.is_moving() && films(&d.at).is_empty() && films(&place).len() == 2);
    for (n, of) in l.iter().enumerate() {
        let p = q.play(&q.get("mia", of).unwrap().id, "mia").unwrap();
        assert!(fs::read(&p.file).unwrap() == s.bytes(&format!("/movie/{}.mkv", n + 1)) && Path::new(&p.page.details.picture).starts_with(&place));
    }
    // The card is taken out: nothing is lost and nothing is fetched to where it was.
    let out = card.at.join("out");
    fs::rename(&place, &out).unwrap();
    assert_eq!((state(&q, "mia", &l[0]), q.play(&id, "mia").is_none(), q.place().1), ((HERE, "place"), true, false));
    let third = film(TV, "1b", "A Film");
    s.film("/movie/1b.mkv", mp4(100_000, 3), "");
    q.ask(ask("mia", &third)).unwrap();
    q.work(&Cancel::new());
    assert!(state(&q, "mia", &third) == (WAITS, "place") && !place.exists());
    fs::rename(&out, &place).unwrap();
    q.again();
    q.work(&Cancel::new());
    assert!(q.play(&id, "mia").is_some() && state(&q, "mia", &third) == (HERE, ""));
}

#[test]
fn a_card_that_is_really_full() {
    let _one = small_disk();
    let s = Stand::new();
    let w = World::new(&s);
    let d = Dir::new("full");
    let shm = Path::new("/dev/shm");
    if !Command::new("df")
        .args(["--output=size", "-B1", "/dev/shm"])
        .output()
        .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).lines().last().and_then(|n| n.trim().parse::<u64>().ok()).is_some_and(|n| n <= 64 << 20))
    {
        return eprintln!("no small disk here");
    }
    let card = Dir::on(shm, "full");
    let q = Loads::open(&d.at.join("list"), &card.at, w.clone()).unwrap();
    s.film("/movie/1.mkv", mp4(70 << 20, 1), "\"a\"");
    let of = film(TV, "1", "A Long Film");
    let id = q.ask(ask("mia", &of)).unwrap();
    // Nobody says how much room there is, as on some systems.
    w.free.store(0, SeqCst);
    w.knows_room.store(false, SeqCst);
    q.work(&Cancel::new());
    let l = q.get("mia", &of).unwrap();
    assert!(l.waits == "full" && l.part > 0.3 && l.part < 0.95, "{l:?}");
    // On a larger one it goes on from there.
    q.choose(&d.at.join("large")).unwrap();
    q.again();
    q.work(&Cancel::new());
    assert!(fs::read(q.play(&id, "mia").unwrap().file).unwrap() == s.bytes("/movie/1.mkv") && films(&card.at).is_empty());
    let r = s.ranges("/movie/1.mkv");
    assert!(r[1] != "bytes=0-", "{r:?}");
}

/// The other half of `killed_at_any_moment`: works until it is killed.
#[test]
#[ignore]
fn child() {
    let Some(x) = std::env::var("LOADS_CHILD").ok() else { return };
    let l: Vec<&str> = x.split('|').collect();
    let w = World::at(l[0]);
    let q = Loads::open(&Path::new(l[1]).join("list"), Path::new(l[1]), w.clone()).unwrap();
    let _ = q.choose(Path::new(l[2]));
    for n in 1..=4 {
        q.ask(ask("mia", &film(TV, &n.to_string(), "A Film"))).unwrap();
    }
    // One goes and is wanted again, for ever.
    let mut n: usize = l[3].parse().unwrap();
    loop {
        n += 1;
        q.again();
        q.work(&Cancel::new());
        let of = film(TV, &(n % 4 + 1).to_string(), "A Film");
        q.take_away(&q.get("mia", &of).unwrap().id, "mia");
        q.ask(ask("mia", &of)).unwrap();
    }
}

/// What a stop in the middle of moving can leave: the half of a film beside the whole one.
#[test]
fn a_half_beside_the_whole_film() {
    let s = Stand::new();
    let d = Dir::new("half");
    s.film("/movie/1.mkv", mp4(1 << 20, 1), "\"a\"");
    let q = Loads::open(&d.at.join("list"), &d.at, World::new(&s)).unwrap();
    q.ask(ask("mia", &film(TV, "1", "A Film"))).unwrap();
    q.work(&Cancel::new());
    let whole = films(&d.at);
    assert_eq!(whole.len(), 1, "{whole:?}");
    fs::write(whole[0].with_file_name("film.part"), "half").unwrap();
    q.work(&Cancel::new());
    assert_eq!(films(&d.at), whole);
}

#[test]
fn killed_at_any_moment() {
    let _one = small_disk();
    let s = Stand::new();
    s.slow.store(true, SeqCst);
    let d = Dir::new("killed");
    let card = Dir::on(Path::new("/dev/shm"), "killed");
    for n in 1..=4u8 {
        s.film(&format!("/movie/{n}.mkv"), mp4(4 << 20, n as i32), "\"a\"");
    }
    let mut seed = 7u64;
    let (mut moves, mut had, mut parts) = (0, 0, 0);
    for round in 0..60 {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        let place = if round / 6 % 2 == 0 { d.at.clone() } else { card.at.clone() };
        let mut c = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "child", "--ignored"])
            .env("LOADS_CHILD", format!("{}|{}|{}|{round}", s.at, d.at.display(), place.display()))
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        std::thread::sleep(Duration::from_millis(15 + (seed >> 40) % 300));
        c.kill().unwrap();
        c.wait().unwrap();
        // Whatever is said to be here is whole.
        let w = World::new(&s);
        *w.net.lock().unwrap() = LoadNet::None;
        let q = Loads::open(&d.at.join("list"), &d.at, w).unwrap();
        moves += q.is_moving() as u32;
        parts += [films(&d.at), films(&card.at)].concat().iter().any(|f| f.ends_with("film.part")) as u32;
        for l in q.list("mia").iter().filter(|l| l.state == HERE) {
            let p = q.play(&l.id, "mia").unwrap_or_else(|| panic!("round {round}: {l:?}"));
            assert!(fs::read(&p.file).unwrap() == s.bytes(&format!("/movie/{}.mkv", l.of.title)), "round {round}: {l:?}");
            had += 1;
        }
    }
    s.slow.store(false, SeqCst);
    let w = World::new(&s);
    let q = Loads::open(&d.at.join("list"), &d.at, w).unwrap();
    (0..6).for_each(|_| {
        q.again();
        q.work(&Cancel::new());
    });
    let l = q.list("mia");
    assert!(l.len() == 4 && l.iter().all(|l| l.state == HERE), "{l:?}");
    let all: Vec<PathBuf> = [films(&d.at), films(&card.at)].concat();
    assert_eq!(all.len(), 4, "nothing is left over: {all:?}");
    eprintln!("{moves} stops while moving, {parts} with half a film, {had} looks at whole films, {} questions", s.questions());
}

/// Two threads: one works, the others look, watch, take away and ask again.
#[test]
fn many_at_once() {
    let s = Stand::new();
    let w = World::new(&s);
    let d = Dir::new("many");
    let q = Arc::new(d.open(&w));
    for n in 1..=6 {
        s.film(&format!("/movie/{n}.mkv"), mp4(200_000, n), "\"a\"");
    }
    let c = Cancel::new();
    let worker = {
        let (q, c) = (q.clone(), c.clone());
        std::thread::spawn(move || q.run(&c))
    };
    let wrong = Arc::new(Mutex::new(vec![]));
    std::thread::scope(|t| {
        for who in ["mia", "leo", "kim"] {
            let (q, s, wrong) = (&q, &s, &wrong);
            t.spawn(move || {
                for round in 0..120 {
                    let n = round % 6 + 1;
                    let of = film(TV, &n.to_string(), "A Film");
                    let id = q.ask(ask(who, &of)).unwrap();
                    if let Some(p) = q.play(&id, who)
                        && fs::read(&p.file).unwrap() != s.bytes(&format!("/movie/{n}.mkv"))
                    {
                        wrong.lock().unwrap().push(id.clone());
                    }
                    if round % 5 == 0 {
                        q.take_away(&id, who);
                    }
                    if round % 17 == 0 {
                        q.again();
                    }
                    std::thread::sleep(Duration::from_millis(2));
                }
            });
        }
    });
    let end = std::time::Instant::now() + Duration::from_secs(20);
    while q.open_ones("mia") + q.open_ones("leo") + q.open_ones("kim") > 0 {
        assert!(std::time::Instant::now() < end, "{:?}", q.list("mia"));
        q.again();
        std::thread::sleep(Duration::from_millis(50));
    }
    c.cancel();
    worker.join().unwrap();
    assert!(wrong.lock().unwrap().is_empty());
}
