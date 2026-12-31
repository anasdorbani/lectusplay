//! Finding screens and playing on them, against stand-ins on this computer. Nothing here asks the real network.

mod stand;

use lectusplay_cast::*;
use serde_json::json;
use stand::*;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::time::Duration;

/// Addresses as Home gives them, with a ticket. The stand-ins read the length out of them.
fn film(id: &str, ms: u64) -> Item {
    let u = |end: &str| format!("http://192.168.1.20:18333/s/0a1b?x=1&y=2/{id}-{ms}.{end}");
    Item {
        id: id.into(),
        url: u("mp4"),
        mime: "video/mp4".into(),
        title: format!("Film & \"{id}\""),
        line: "1927".into(),
        picture: "http://192.168.1.20:18333/s/0a1b/p.jpg".into(),
        ms,
        words: vec![
            Words { url: u("en.vtt"), form: "vtt".into(), name: "English".into(), language: "en".into() },
            Words { url: u("de.vtt"), form: "vtt".into(), name: "Deutsch".into(), language: "de".into() },
        ],
        ..Item::default()
    }
}
fn one(i: Item) -> Play {
    Play { items: vec![i], ..Play::default() }
}
fn near(a: u64, b: u64) -> bool {
    a.abs_diff(b) < 1300
}

#[test]
fn finds_them() {
    let (tv, stick) = (Tv::new(Manners::default()), Stick::new());
    let around = Around { ssdp: (HERE, tv.udp).into(), mdns: (HERE, stick.mdns).into(), from: vec![HERE] };
    let mut said = 0;
    let mut l = find(&around, Duration::from_secs(2), &AtomicBool::new(false), |_| said += 1).unwrap();
    l.sort_by_key(|s| s.way != Way::Chromecast);
    assert_eq!((l.len(), said), (3, 3), "{l:?}");
    let of = |w: Way| l.iter().find(|s| s.way == w).unwrap();
    let c = of(Way::Chromecast);
    assert_eq!((c.id.as_str(), c.name.as_str(), c.model.as_str(), c.at.port(), c.sound_only, c.apple), ("k1", "Küche", "Chromecast Ultra", stick.port, false, false));
    let d = of(Way::Dlna);
    assert_eq!((d.id.as_str(), d.name.as_str(), d.maker.as_str(), d.at, d.page.as_str()), ("1-2", "Kids' room", "Samsung Electronics", tv.at(), "/desc/tv.xml"));
    let a = of(Way::Airplay);
    assert_eq!((a.name.as_str(), a.model.as_str(), a.apple, a.at.port()), ("Study v1.0", "AppleTV6,2", true, 7000));
    assert_eq!(Player::open(a).err(), Some(Problem::Apple));
    // Somebody closes the list.
    let t = std::time::Instant::now();
    assert!(find(&around, Duration::from_secs(9), &AtomicBool::new(true), |_| {}).unwrap().is_empty() && t.elapsed() < Duration::from_secs(1));
}

#[test]
fn a_chromecast_from_begin_to_end() {
    let k = Stick::new();
    let p = Player::open(&k.screen()).unwrap();
    assert_eq!((p.now().state, p.now().volume, k.launches()), (State::Idle, Some(0.5), 0), "looking changes nothing");
    assert_eq!((p.plays().words, p.plays().stream), ("vtt", false));
    p.play(Play { from: 60_000, words: Some(1), ..one(film("a", 9_000_000)) }).unwrap();
    let n = p.now();
    assert_eq!((n.state, n.item.as_str(), n.length, n.words), (State::Playing, "a", 9_000_000, Some(1)));
    assert!(near(n.ms, 60_000), "{n:?}");
    let v = k.last("LOAD");
    let m = &v["media"];
    assert_eq!((m["contentId"].as_str().unwrap(), m["contentType"].as_str(), m["streamType"].as_str()), (film("a", 9_000_000).url.as_str(), Some("video/mp4"), Some("BUFFERED")));
    assert_eq!((&m["tracks"][1]["trackId"], &m["tracks"][1]["trackContentType"], &m["tracks"][1]["language"], &v["activeTrackIds"]), (&json!(2), &json!("text/vtt"), &json!("de"), &json!([2])));
    assert_eq!((&m["metadata"]["title"], &m["metadata"]["subtitle"], &m["hlsSegmentFormat"]), (&json!("Film & \"a\""), &json!("1927"), &json!(null)));

    p.tell(Order::Pause).unwrap();
    let at = p.now();
    std::thread::sleep(Duration::from_millis(600));
    assert_eq!((p.now().state, p.now().ms), (State::Paused, at.ms));
    p.tell(Order::To(3_600_000)).unwrap();
    assert_eq!((p.now().state, p.now().ms), (State::Paused, 3_600_000));
    p.tell(Order::Go).unwrap();
    std::thread::sleep(Duration::from_millis(1200));
    assert!((3_601_000..3_602_500).contains(&p.now().ms), "it goes on without a word from the screen: {:?}", p.now());
    p.tell(Order::Volume(0.25)).unwrap();
    p.tell(Order::Words(None)).unwrap();
    assert_eq!((p.now().volume, p.now().words, p.tell(Order::Words(Some(7)))), (Some(0.25), None, Err(Problem::Cannot)));
    assert!(k.pongs.load(SeqCst) > 0);
    p.tell(Order::Stop).unwrap();
    assert_eq!((p.now().state, p.now().item.as_str(), p.tell(Order::Pause)), (State::Idle, "", Err(Problem::Cannot)));
}

#[test]
fn a_chromecast_goes_on_alone() {
    let k = Stick::new();
    let play = Play { items: vec![film("one", 100_000), film("two", 2_000), film("three", 3_000)], ..Play::default() };
    let p = Player::open(&k.screen()).unwrap();
    p.play(play.clone()).unwrap();
    assert_eq!((p.now().item.as_str(), k.count("QUEUE_LOAD")), ("one", 1));
    p.tell(Order::Item(1)).unwrap();
    assert_eq!(p.now().item, "two");
    // The phone sleeps: nobody holds the line.
    drop(p);
    std::thread::sleep(Duration::from_millis(2_600));
    let p = Player::open(&k.screen()).unwrap();
    assert_eq!((p.now().state, p.now().title.as_str()), (State::Other, "Film & \"three\""), "nobody told it yet what is its own");
    p.take_up(play).unwrap();
    assert_eq!((p.now().state, p.now().item.as_str()), (State::Playing, "three"));
    let mut since = 0;
    while p.now().state != State::Ended {
        let (n, _) = p.wait(since, Duration::from_secs(10));
        assert_ne!(n, since, "nothing for ten seconds");
        since = n;
    }
    assert_eq!((k.count("QUEUE_LOAD"), k.launches()), (1, 1));
}

#[test]
fn a_chromecast_with_troubles() {
    let k = Stick::new();
    let p = Player::open(&k.screen()).unwrap();
    assert_eq!(p.play(one(film("bad", 5000))), Err(Problem::Unplayable));
    assert_eq!(p.now().state, State::Failed);
    // Pieces, with the words that say of what kind.
    p.play(one(Item { mime: "application/x-mpegurl".into(), form: Form::PiecesMp4, ..film("a", 500_000) })).unwrap();
    assert_eq!((k.last("LOAD")["media"]["hlsVideoSegmentFormat"].as_str(), k.last("LOAD")["media"]["hlsSegmentFormat"].as_str()), (Some("fmp4"), Some("fmp4")));
    // The line breaks. It plays on, and is found again.
    k.deaf.store(true, SeqCst);
    k.cut.fetch_add(1, SeqCst);
    wait("break", || p.now().away);
    assert_eq!((p.now().state, p.tell(Order::Pause)), (State::Playing, Err(Problem::Away)));
    k.deaf.store(false, SeqCst);
    wait("line", || !p.now().away);
    assert_eq!((p.now().state, p.now().item.as_str(), k.count("LOAD")), (State::Playing, "a", 2));
    p.tell(Order::Pause).unwrap();
    // Somebody else takes it.
    k.taken();
    p.tell(Order::Volume(0.1)).unwrap();
    assert_eq!((p.now().state, p.now().title.as_str()), (State::Other, "Songs of the sea"));
    assert_eq!((p.tell(Order::Pause), p.tell(Order::Stop)), (Err(Problem::Other), Err(Problem::Other)));
    // And we take it back.
    p.play(one(film("a", 500_000))).unwrap();
    assert_eq!(p.now().state, State::Playing);
}

fn tv(t: &Tv) -> Player {
    let s = Screen { id: "1-2".into(), way: Way::Dlna, name: "Kids".into(), maker: t.m.maker.into(), model: "".into(), at: t.at(), page: "/desc/tv.xml".into(), sound_only: false, apple: false };
    Player::open(&s).unwrap()
}
fn srt(id: &str, ms: u64) -> Item {
    let mut i = film(id, ms);
    i.words.iter_mut().for_each(|w| w.form = "srt".into());
    i
}

#[test]
fn a_dlna_tv_from_begin_to_end() {
    let t = Tv::new(Manners::default());
    let p = tv(&t);
    assert_eq!((p.now().state, p.now().volume, p.plays().words, p.plays().stream, t.count("")), (State::Idle, Some(0.2), "srt", true, 0));
    p.play(Play { from: 60_000, words: Some(0), ..one(srt("a", 9_000_000)) }).unwrap();
    let n = p.now();
    assert_eq!((n.state, n.item.as_str(), n.length, t.url()), (State::Playing, "a", 9_000_000, film("a", 9_000_000).url));
    assert!(near(n.ms, 60_000), "{n:?}");
    assert_eq!(t.tape.lock().unwrap().as_ref().unwrap().words.replace("&amp;", "&"), srt("a", 9_000_000).words[0].url);
    p.tell(Order::Pause).unwrap();
    assert_eq!(p.now().state, State::Paused);
    p.tell(Order::To(3_600_000)).unwrap();
    assert!(near(p.now().ms, 3_600_000));
    p.tell(Order::Go).unwrap();
    p.tell(Order::Volume(0.5)).unwrap();
    p.tell(Order::Mute(true)).unwrap_err();
    assert_eq!((p.now().state, p.now().volume, t.volume.load(SeqCst)), (State::Playing, Some(0.5), 25), "its scale ends at 50");
    // Other subtitles only come with the film, at the same place.
    p.tell(Order::Words(Some(1))).unwrap();
    assert!(near(p.now().ms, 3_600_000) && t.count("SetAVTransportURI") == 2 && p.now().words == Some(1), "{:?}", p.now());
    // Its own remote stops it.
    t.tape.lock().unwrap().as_mut().unwrap().off = true;
    wait("stop", || p.now().state == State::Idle);
    // Another app plays something.
    p.play(one(srt("a", 9_000_000))).unwrap();
    *t.tape.lock().unwrap() = Some(Tape { url: "http://x/other-50000.mp4".into(), length: 50_000, since: Some(std::time::Instant::now()), ..Tape::default() });
    wait("the other one", || p.now().state == State::Other);
    assert_eq!((p.now().item.as_str(), p.tell(Order::Pause), t.count("Pause")), ("", Err(Problem::Other), 1));
}

#[test]
fn a_dlna_tv_goes_on_alone() {
    let t = Tv::new(Manners::default());
    let play = Play { items: vec![film("one", 2_000), film("two", 5_000), film("three", 2_000)], ..Play::default() };
    let p = tv(&t);
    p.play(play.clone()).unwrap();
    drop(p);
    // It has the next one already, and whoever comes back gives it the one after.
    std::thread::sleep(Duration::from_millis(2_600));
    let p = tv(&t);
    p.take_up(play).unwrap();
    assert_eq!((p.now().state, p.now().item.as_str(), t.count("SetNext")), (State::Playing, "two", 2));
    wait("three", || p.now().item == "three");
    wait("the end", || p.now().state == State::Ended);
    assert_eq!(t.count("SetAVTransportURI"), 1);
}

#[test]
fn a_dlna_tv_that_can_little() {
    let t = Tv::new(Manners { follows: false, seeks: false, proud: true, refuses: "bad", maker: "X", ..Manners::default() });
    let p = tv(&t);
    assert_eq!((p.play(one(film("bad", 5000))), p.now().state), (Err(Problem::Unplayable), State::Failed));
    p.play(Play { items: vec![film("one", 1_500), film("two", 100_000)], ..Play::default() }).unwrap();
    wait("two", || p.now().item == "two" && p.now().state == State::Playing);
    assert_eq!((p.tell(Order::To(5000)), p.tell(Order::Words(Some(0)))), (Err(Problem::Cannot), Err(Problem::Cannot)));
    // What Home makes while it plays begins anew from the other place.
    let s = Item {
        form: Form::Stream,
        again: "http://192.168.1.20:18333/s/0a1b/from/{ms}/x-900000.ts".into(),
        url: "http://192.168.1.20:18333/s/0a1b/from/0/x-900000.ts".into(),
        mime: "video/mp2t".into(),
        ..film("s", 900_000)
    };
    let play = one(s);
    p.play(play.clone()).unwrap();
    p.tell(Order::To(300_000)).unwrap();
    assert!(near(p.now().ms, 300_000) && t.url().contains("/from/300000/") && p.now().length == 900_000 && p.now().item == "s", "{:?}", p.now());
    drop(p);
    let p = tv(&t);
    p.take_up(play).unwrap();
    assert!(p.now().state == State::Playing && near(p.now().ms, 300_000), "{:?}", p.now());
    t.silent.store(true, SeqCst);
    wait("break", || p.now().away);
    t.silent.store(false, SeqCst);
    wait("line", || !p.now().away && p.now().state == State::Playing);
}

#[test]
fn the_first_airplay() {
    let a = Apple::new();
    assert_eq!(Player::open(&a.screen(true)).err(), Some(Problem::Apple));
    let p = Player::open(&a.screen(false)).unwrap();
    p.play(Play { items: vec![film("one", 100_000), film("two", 2_000)], from: 50_000, ..Play::default() }).unwrap();
    wait("begin", || p.now().state == State::Playing);
    assert!(near(p.now().ms, 50_000), "{:?}", p.now());
    p.tell(Order::Pause).unwrap();
    p.tell(Order::To(70_000)).unwrap();
    wait("pause", || p.now().state == State::Paused && p.now().ms == 70_000);
    p.tell(Order::Go).unwrap();
    assert_eq!(p.tell(Order::Volume(0.5)), Err(Problem::Cannot));
    p.tell(Order::To(99_500)).unwrap();
    wait("two", || p.now().item == "two" && p.now().state == State::Playing);
    wait("the end", || p.now().state == State::Ended);
    p.play(one(film("one", 100_000))).unwrap();
    p.tell(Order::Stop).unwrap();
    assert_eq!((p.now().state, a.lines.load(SeqCst)), (State::Idle, 1), "all over one line");
}

#[test]
fn nobody_is_there() {
    let s = Stick::new().screen();
    // Its port is closed now.
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(Player::open(&s).err(), Some(Problem::Away));
    assert_eq!(Player::open(&Screen { at: "93.184.216.34:8009".parse().unwrap(), ..s }).err(), Some(Problem::Away), "never outside of the home");
}
