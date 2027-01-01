//! Records from an invented service, from the wish to the file, with a clock that runs faster and waits for a busy computer.

mod stand;

use lectusplay_record::*;
use serde_json::{Value, json};
use stand::*;
use std::fs;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::time::Duration;

fn name(r: &Recording, c: &Case) -> String {
    Path::new(&r.file).strip_prefix(c.r().folder()).unwrap().to_string_lossy().into_owned()
}
fn near(a: f64, b: f64, most: f64, what: &str) {
    assert!((a - b).abs() <= most, "{what}: {a}, not {b}");
}

#[test]
fn a_programme_from_the_wish_to_the_file() {
    let s = Show { sub: "Fog & sea".into(), about: "The lamp goes out one night.".into(), episode: Some((1, 2)), ..show(1, 2, 3, "Rivers of Ice") };
    let c = Case::new("once", 20., 1, vec![s.clone()]);
    let a = c.want("once", &s, json!({"before": 1, "after": 1}));
    assert_eq!((a["planned"][0]["will"].as_str(), a["planned"][0]["from"].as_i64()), (Some("record"), Some(s.start - MIN)));
    wait("the begin", 20, || c.all().iter().any(|r| r.state == State::Now));
    let l = c.ask("GET", "", Value::Null).1;
    assert_eq!((l["recordings"][0]["state"].as_str(), l["recordings"][0]["number"].as_i64(), l["planned"].as_array().unwrap().len()), (Some("now"), Some(2), 0));
    // The file is there while it grows.
    let id = l["recordings"][0]["id"].as_str().unwrap();
    wait("bytes", 10, || fs::metadata(c.r().file(id).unwrap()).is_ok_and(|m| m.len() > 188_000));
    assert_eq!(c.r().busy("aa"), 1);
    let r = &c.done(1, 60)[0];
    assert_eq!(name(r, &c), "Shows/Rivers of Ice/Season 01/Rivers of Ice - S01E02 - Fog & sea.mkv");
    let (long, kinds, step) = look(Path::new(&r.file));
    near(long, 300., 4., "seconds");
    assert!(kinds == "h264 aac" && step < 0.3 && r.missing == 0 && r.late <= 2, "{kinds} {step} {r:?}");
    let beside = Path::new(&r.file).with_extension("");
    let nfo = fs::read_to_string(beside.with_extension("nfo")).unwrap();
    assert!(nfo.contains("<title>Fog &amp; sea</title>") && nfo.contains("<studio>Atlas 1</studio>") && nfo.contains("<plot>The lamp goes out one night.</plot>"), "{nfo}");
    assert!(Path::new(&format!("{}-thumb.png", beside.display())).is_file());
    assert_eq!((c.tv.asked("live 1"), c.tv.most.load(SeqCst)), (1, 1));
    // Nothing else is left, and the login is nowhere.
    let files = c.dir.files();
    assert!(!files.iter().any(|f| f.to_string_lossy().contains("/.recording/")), "{files:?}");
    for f in &files {
        let b = fs::read(f).unwrap();
        assert!(![USER, PASS].iter().any(|w| b.windows(w.len()).any(|x| x == w.as_bytes())), "{f:?}");
    }
    let said = format!("{:?} {} {:?}", c.all(), c.ask("GET", "", Value::Null).1, c.house.events.lock().unwrap());
    assert!(!said.contains(USER) && !said.contains(PASS));
    let e = c.house.events.lock().unwrap();
    assert!(e.contains(&Event::Began(id.into())) && e.contains(&Event::Done { id: id.into(), file: r.file.clone().into() }));
}

#[test]
fn what_touches_shares_a_connection() {
    // One screen: two on the first channel one after the other, then one on the second.
    let l = [show(1, 2, 2, "One"), show(1, 4, 2, "Two"), show(2, 6, 2, "Three")];
    let c = Case::new("share", 20., 1, l.to_vec());
    for s in &l {
        c.want("once", s, json!({"before": 1, "after": 1}));
    }
    let r = c.done(3, 60);
    // The service may notice a moment later that the first one is gone. Then the next one is asked for again, half a second later, which is ten of this clock.
    let refused = c.tv.refused.load(SeqCst);
    for (r, minutes) in r.iter().zip([4., 3., 3.]) {
        let most = if r.airing.channel == "2" { 10. + 10. * refused as f64 } else { 10. };
        near(r.length as f64, minutes * 60., most, &r.airing.title);
        near(look(Path::new(&r.file)).0, minutes * 60., most, &r.airing.title);
    }
    assert_eq!((c.tv.asked("live 1"), c.tv.asked("live 2"), c.tv.most.load(SeqCst)), (1, 1 + refused as usize, 1));
    assert!(refused <= 4, "{refused}");
}

#[test]
fn names_guides_and_hours_of_the_home() {
    // Atlas 3 has the wrong guide: that of Atlas 5 is right, and an hour early.
    let (s, own) = (show(5, 60, 30, "Fog"), show(3, 100, 30, "Fog"));
    let c = Case::new("said", 1., 2, vec![s.clone(), own, show(1, 200, 30, "Tides")]);
    let key = |n: u32| {
        let (id, name, guide) = (n.to_string(), format!("Atlas {n}"), format!("atlas{n}.example"));
        format!("chan|aa|{}", lectusplay_core::channel_entry(&lectusplay_core::Channel { sid: "aa", id: &id, name: &name, guide: &guide, ..Default::default() }))
    };
    let say = |l: &[(String, &str)]| {
        *c.house.channels.lock().unwrap() = l.iter().map(|(k, v)| (k.clone(), v.to_string())).collect();
        c.r().services_changed();
    };
    let planned = |title: &str, channel: &str, minutes: i64| {
        let is =
            || c.r().planned().iter().map(|p| (p.airing.title.clone(), p.airing.channel.clone(), (p.airing.start - NOON) / MIN, p.airing.name.clone())).filter(|p| p.0 == title).collect::<Vec<_>>();
        wait(&format!("{title} at {minutes}"), 20, || is().iter().any(|p| p.1 == channel && p.2 == minutes) && is().len() == 1);
        is()[0].3.clone()
    };
    say(&[(key(3), r#"{"guide":"atlas5.example","name":"Rowing","shift":60}"#), (key(4), r#"{"guide":""}"#)]);
    c.want("series", &Show { channel: 3, start: s.start + HOUR, stop: s.stop + HOUR, ..s.clone() }, json!({"only_new": false}));
    c.want("once", &show(1, 200, 30, "Tides"), json!({}));
    c.want("once", &show(4, 300, 30, "Velo"), json!({}));
    assert_eq!(planned("Fog", "3", 120), "Rowing");
    assert_eq!(planned("Tides", "1", 200), "Atlas 1");
    // Another time for the whole service, and none of its own for that channel: from the guide that is there.
    let guides = c.tv.asked("guide");
    say(&[(key(3), r#"{"guide":"atlas5.example"}"#), ("chan|aa".into(), r#"{"shift":-30}"#), ("chan|bb".into(), r#"{"shift":90}"#)]);
    assert_eq!(planned("Fog", "3", 30), "Atlas 3");
    planned("Tides", "1", 170);
    // As the service says again.
    say(&[]);
    planned("Fog", "3", 100);
    planned("Tides", "1", 200);
    assert_eq!((c.tv.asked("guide"), c.tv.asked("near 3")), (guides, 0));
}

#[test]
fn no_guide_is_no_guide() {
    let c = Case::new("none", 1., 1, vec![]);
    let key = lectusplay_core::channel_entry(&lectusplay_core::Channel { sid: "aa", id: "4", name: "Atlas 4", guide: "atlas4.example", ..Default::default() });
    *c.house.channels.lock().unwrap() = vec![(format!("chan|aa|{key}"), r#"{"guide":""}"#.into())];
    c.r().services_changed();
    c.want("once", &show(4, 60, 30, "Velo"), json!({}));
    c.r().look();
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!((c.tv.asked("near 4"), c.r().planned().len()), (0, 1), "it is recorded by its time");
}

#[test]
fn it_goes_on_after_a_break() {
    let s = show(3, 1, 4, "The Long Tide");
    let c = Case::new("break", 10., 1, vec![s.clone()]);
    c.want("once", &s, json!({}));
    c.time.to(s.start + 60_000);
    c.tv.cut(20);
    c.time.to(s.start + 130_000);
    // Now the first address is gone for good.
    c.tv.off.lock().unwrap().insert(c.tv.port);
    c.tv.cut(0);
    c.time.go();
    let r = &c.done(1, 60)[0];
    println!("{} s missing in {:?}", r.missing, r.holes);
    assert!((15..60).contains(&r.missing) && !r.holes.is_empty() && r.parts == 1, "{r:?}");
    near(r.holes[0].at as f64, 60., 5., "where it broke");
    let (long, _, step) = look(Path::new(&r.file));
    near(long, 240. - r.missing as f64, 5., "seconds");
    assert!(step < 1.5, "one clock: {step}");
    assert_eq!(c.tv.most.load(SeqCst), 1);
}

/// The other process of the next test: records until it is killed.
#[test]
#[ignore]
fn child() {
    let Ok(dir) = std::env::var("RECORD_CHILD") else { return };
    let (time, service) = (Time::from_words(&std::env::var("RECORD_TIME").unwrap()), std::env::var("RECORD_SERVICE").unwrap());
    let house = Arc::new(House::default());
    house.services.lock().unwrap().push(Service { sid: "aa".into(), record: service });
    let _r = Recorder::open(Setup { clock: Some(time.clock()), tick: Duration::from_millis(30), ..Setup::new(Path::new(&dir), Some(tools())) }, Box::new(Me(house))).unwrap();
    std::thread::sleep(Duration::from_secs(120));
}

#[test]
fn killed_in_the_middle() {
    let s = show(3, 1, 4, "The Long Tide");
    let mut c = Case::new("kill", 10., 1, vec![s.clone()]);
    c.want("once", &s, json!({}));
    c.r = None;
    let start = || {
        std::process::Command::new(std::env::current_exe().unwrap())
            .args(["child", "--exact", "--ignored"])
            .env("RECORD_CHILD", &c.dir.0)
            .env("RECORD_TIME", c.time.words())
            .env("RECORD_SERVICE", c.tv.record())
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap()
    };
    // The time of a file knows nothing of a clock that runs faster.
    let aged = |when: i64| {
        let f = c.dir.files().into_iter().find(|f| f.extension().is_some_and(|e| e == "ts")).unwrap();
        let ago = Duration::from_millis((c.time.now() - when) as u64);
        fs::File::options().write(true).open(f).unwrap().set_modified(std::time::SystemTime::now() - ago).unwrap();
    };
    let mut p = start();
    wait("the first part", 30, || c.time.now() > s.start + 60_000);
    p.kill().unwrap();
    p.wait().unwrap();
    let when = c.time.now();
    let left = c.dir.files().into_iter().find(|f| f.extension().is_some_and(|e| e == "ts")).expect("a file");
    println!("{} bytes when it was killed", fs::metadata(left).unwrap().len());
    wait("a while", 30, || c.time.now() > s.start + 90_000);
    aged(when);
    let mut p = start();
    wait("the second part", 30, || c.time.now() > s.start + 140_000);
    p.kill().unwrap();
    p.wait().unwrap();
    let when = c.time.now();
    aged(when);
    c.open();
    let r = &c.done(1, 60)[0];
    println!("{} parts, {} s missing in {:?}", r.parts, r.missing, r.holes);
    assert!(r.parts == 3 && !r.holes.is_empty() && r.missing >= 28 && r.missing < 90, "{r:?}");
    let (long, kinds, step) = look(Path::new(&r.file));
    near(long, 240. - r.missing as f64, 6., "seconds");
    assert!(kinds == "h264 aac" && step < 2.5, "{kinds} {step}");
}

#[test]
fn a_programme_moves() {
    let s = show(1, 5, 2, "Harbour Cup");
    let c = Case::new("moves", 20., 1, vec![s.clone()]);
    c.time.not_past(NOON + 4 * MIN);
    c.want("once", &s, json!({}));
    let to = |a: i64, b: i64| move |g: &mut Vec<Show>| (g[0].start, g[0].stop) = (NOON + a * MIN, NOON + b * MIN);
    c.guide(to(7, 9));
    wait("the new time", 10, || c.r().planned()[0].airing.start == NOON + 7 * MIN);
    assert!(c.house.events.lock().unwrap().contains(&Event::Changed));
    c.time.go();
    // It runs no further than into the first minute before it is known that it takes longer.
    c.time.not_past(NOON + 8 * MIN);
    wait("the begin", 40, || c.all().iter().any(|r| r.state == State::Now && r.began > 0));
    c.guide(to(7, 11));
    wait("the new end", 10, || c.all()[0].to == NOON + 11 * MIN);
    c.time.go();
    let r = &c.done(1, 60)[0];
    // It is asked for when it begins, not at the old time. How long the service takes then counts for the length.
    let asked = c.tv.said.lock().unwrap().asked.iter().find(|x| x.0 == "live 1").unwrap().1;
    assert!(asked >= NOON + 7 * MIN - 1000 && r.began >= NOON + 7 * MIN - 1000 && r.began < NOON + 8 * MIN, "{asked} {r:?}");
    near(r.length as f64, (NOON + 11 * MIN - r.began) as f64 / 1000., 6., "seconds");
}

#[test]
fn a_time_each_week_and_strange_names() {
    let s = Show { sub: "../..\\..: <x>?*|\"".into(), ..show(1, 1, 1, "../../../etc/passwd") };
    let c = Case::new("names", 20., 2, vec![s.clone()]);
    c.want("series", &s, json!({}));
    let t = show(2, 1, 1, "");
    let a = c.want("time", &t, json!({"week": 8 | 16, "title": "/root/..\u{0}CON"}));
    assert_eq!(a["planned"].as_array().unwrap().len(), 4 + 1, "{a}");
    let l = c.done(2, 40);
    let root = c.dir.0.join("recordings");
    for r in &l {
        let p = Path::new(&r.file);
        assert!(p.starts_with(&root) && p.is_file() && p.components().all(|c| !matches!(c, std::path::Component::ParentDir)), "{p:?}");
        println!("{}", name(r, &c));
    }
    assert!(c.dir.files().iter().all(|f| f.starts_with(&c.dir.0)));
}

#[test]
fn too_many_and_the_other_time() {
    // Boards: three at once, two screens, and the quiet hour comes again.
    let fri = 33 * 60;
    let l = [show(1, fri, 90, "The 39 Steps"), show(2, fri, 90, "Harbour City v Northgate"), show(3, fri, 50, "The quiet hour"), show(3, fri + 17 * 60 + 10, 50, "The quiet hour")];
    let l = l.map(|s| Show { about: format!("{}: the same long story each time.", s.title), ..s });
    let quiet = l[2].clone();
    let c = Case::new("clash", 1., 2, l.to_vec());
    c.want("once", &l[0], json!({}));
    c.want("once", &l[1], json!({}));
    let a = c.want("once", &l[2], json!({}));
    let p = &a["planned"][0];
    assert_eq!(
        (p["will"].as_str(), p["head"].as_str(), p["words"].as_str()),
        (Some("lost"), Some("Three at once on Friday, 22:00"), Some("Your TV service allows two at once. “The quiet hour” comes again on Saturday, 15:10.")),
        "{p}"
    );
    assert_eq!((p["clash"]["wanted"].as_i64(), p["clash"]["most"].as_i64(), p["clash"]["others"].as_array().unwrap().len(), c.r().lost()), (Some(3), Some(2), 2, 1));
    let id = p["id"].as_str().unwrap();
    let again = &p["clash"]["again"][0];
    // "Take Saturday, 15:10"
    assert_eq!(c.ask("POST", &format!("/take/{id}"), again.clone()).0, 200);
    let l = c.ask("GET", "", Value::Null).1;
    let of = |l: &Value, t: &str| l["planned"].as_array().unwrap().iter().find(|p| p["title"] == t).cloned().unwrap();
    assert_eq!((of(&l, "The quiet hour")["will"].as_str(), of(&l, "The quiet hour")["start"].as_i64()), (Some("record"), again["start"].as_i64()));
    // "Leave out another one"
    let a = c.want("once", &quiet, json!({}));
    assert_eq!((a["planned"].as_array().unwrap().len(), a["planned"][0]["start"].as_i64()), (1, again["start"].as_i64()), "it is planned already");
    assert_eq!(c.ask("DELETE", &format!("/rule/{}", a["id"].as_str().unwrap()), Value::Null).0, 200);
    assert_eq!(c.ask("POST", &format!("/take/{id}"), json!({"sid": "aa", "channel": "3", "start": quiet.start})).0, 200);
    assert_eq!(c.r().lost(), 1);
    let other = of(&l, "The 39 Steps");
    assert_eq!(c.ask("POST", &format!("/skip/{}", other["id"].as_str().unwrap()), json!({})).0, 200);
    let l = c.ask("GET", "", Value::Null).1;
    assert_eq!((of(&l, "The 39 Steps")["will"].as_str(), l["planned"].as_array().unwrap().iter().filter(|p| p["will"] == "lost").count()), (Some("skip"), 0));
    // The order says who loses.
    c.ask("POST", &format!("/skip/{}", other["id"].as_str().unwrap()), json!({"skip": false}));
    assert_eq!(c.r().lost(), 1);
    let rules: Vec<Value> =
        ["The quiet hour", "The 39 Steps", "Harbour City v Northgate"].iter().map(|t| c.r().planned().iter().filter(|p| p.airing.title == *t).map(|p| json!(p.rule)).next_back().unwrap()).collect();
    assert_eq!(c.ask("POST", "/order", json!({"ids": rules})).0, 200);
    let lost: Vec<String> = c.r().planned().into_iter().filter(|p| p.will == Will::Lost).map(|p| p.airing.title).collect();
    assert_eq!(lost, ["Harbour City v Northgate"]);
}

#[test]
fn a_series_and_what_the_library_has() {
    let e = |n, at| Show { episode: Some((1, n)), ..show(1, at, 1, "Tales") };
    let c = Case::new("series", 20., 1, vec![e(1, 1), e(2, 3), e(1, 5), e(3, 7), e(4, 9)]);
    c.house.have.lock().unwrap().push("Tales Some(3)".into());
    c.time.not_past(NOON + MIN / 2);
    c.want("series", &e(1, 1), json!({"keep": 2}));
    assert_eq!(c.r().planned().iter().map(|p| p.airing.number.unwrap()).collect::<Vec<_>>(), [1, 2, 4]);
    c.time.go();
    wait("three", 60, || c.r().recordings().iter().any(|r| r.airing.number == Some(4) && r.state == State::Done) && c.all().len() == 2);
    assert_eq!(c.all().iter().map(|r| r.airing.number.unwrap()).collect::<Vec<_>>(), [2, 4], "the last two are kept");
    assert_eq!(c.tv.asked("live 1"), 3);
    // Not recorded any more; what is there stays.
    let l = c.ask("GET", "", Value::Null).1;
    assert_eq!((l["series"][0]["keep"].as_i64(), l["series"][0]["title"].as_str()), (Some(2), Some("Tales")));
    assert_eq!(c.ask("DELETE", &format!("/rule/{}", l["series"][0]["id"].as_str().unwrap()), Value::Null).0, 200);
    let l = c.ask("GET", "", Value::Null).1;
    assert_eq!((l["series"].as_array().unwrap().len(), l["recordings"].as_array().unwrap().len()), (0, 2));
}

#[test]
fn a_full_disk() {
    const LEAST: u64 = 300 << 20;
    let size = |d: &Path| -> u64 {
        let (mut n, mut todo) = (0, vec![d.to_path_buf()]);
        while let Some(d) = todo.pop() {
            for f in fs::read_dir(d).into_iter().flatten().flatten() {
                if f.path().is_dir() { todo.push(f.path()) } else { n += f.metadata().map_or(0, |m| m.len()) }
            }
        }
        n
    };
    let l = [show(1, 1, 1, "Old and seen"), show(1, 3, 1, "Old and kept"), show(1, 5, 1, "Not seen"), show(1, 7, 4, "New"), show(1, 12, 2, "Too much")];
    let mut c = Case::new("full", 20., 1, l.to_vec());
    let disk = Arc::new(AtomicU64::new(1 << 40));
    let (d, dir) = (disk.clone(), c.dir.0.join("recordings"));
    c.free = Arc::new(Box::new(move |_: &Path| Some(d.load(SeqCst).saturating_sub(size(&dir)))));
    c.open();
    c.ask("PUT", "/settings", json!({"free": 0, "adverts": false}));
    for s in &l {
        c.want("once", s, json!({}));
    }
    // The next one waits until there is little room, and the last one until there is none.
    c.time.not_past(NOON + 7 * MIN - 5000);
    let r = c.done(3, 60);
    assert_eq!(c.ask("PUT", &format!("/{}", r[1].id), json!({"keep": true})).0, 200);
    c.house.seen.lock().unwrap().extend(["Old and seen".to_string(), "Old and kept".to_string()]);
    // Room for one more minute; then the first one has to go, and that is not enough either.
    disk.store(LEAST + size(&c.dir.0.join("recordings")) + (3 << 20), SeqCst);
    c.time.not_past(NOON + 12 * MIN - 5000);
    wait("the fourth", 60, || c.all().iter().any(|r| r.airing.title == "New" && r.state == State::Done));
    let r = c.all();
    println!("{:?}", r.iter().map(|r| (&r.airing.title, r.state, r.bytes, r.length)).collect::<Vec<_>>());
    let new = r.iter().find(|r| r.airing.title == "New").unwrap();
    assert!(new.words == "There was no room left for recordings." && new.length > 60 && new.length < 235 && Path::new(&new.file).is_file(), "{new:?}");
    let names: Vec<&str> = r.iter().map(|r| r.airing.title.as_str()).collect();
    assert!(!names.contains(&"Old and seen") && names.contains(&"Old and kept") && names.contains(&"Not seen"));
    // The next one does not even begin, and says why.
    disk.store(LEAST, SeqCst);
    c.time.go();
    wait("the last", 60, || c.all().iter().any(|r| r.airing.title == "Too much" && r.state == State::Failed));
    let last = c.all().into_iter().find(|r| r.airing.title == "Too much").unwrap();
    assert!(last.words.contains("no room left"), "{last:?}");
    let s = &c.ask("GET", "", Value::Null).1["space"];
    assert!(s["used"].as_u64().unwrap() > 0 && s["spare"] == 0, "{s}");
}

#[test]
fn channels_in_pieces() {
    let l = [show(5, 0, 2, "Another clock"), show(6, 0, 2, "Locked for all"), show(7, 0, 2, "Protected"), show(4, 0, 2, "Only pieces")];
    // The clip of channel 5 changes its clock after a minute.
    let l = l.map(|s| Show { start: s.start + 10_000, ..s });
    let c = Case::new("pieces", 6., 4, l.to_vec());
    for s in &l {
        c.want("once", s, json!({}));
    }
    wait("the refusal", 40, || c.all().iter().any(|r| r.state == State::Failed));
    let r = c.done(3, 60);
    for r in &r {
        println!("{}: {:?} {} s, {} missing, {}", r.airing.title, r.state, r.length, r.missing, r.words);
    }
    let of = |t: &str| r.iter().find(|r| r.airing.title == t).unwrap();
    assert_eq!((of("Protected").state, of("Protected").words.as_str()), (State::Failed, "This channel is protected, so it can't be recorded."));
    assert_eq!(c.tv.asked("pieces 7"), 1, "not again and again");
    for t in ["Another clock", "Locked for all"] {
        let (long, kinds, step) = look(Path::new(&of(t).file));
        near(long, 110., 8., t);
        assert!(kinds == "h264 aac" && step < 1.5 && of(t).missing <= 4, "{t}: {kinds} {step} {:?}", of(t));
    }
}

#[test]
fn from_what_was_sent_already() {
    let l = [show(1, 60, 5, "Missed"), show(3, 60, 5, "Missed for good")];
    let mut c = Case::new("past", 1., 1, l.to_vec());
    l.iter().for_each(|s| drop(c.want("once", s, json!({"after": 1}))));
    c.r = None;
    c.time.set(NOON + 3 * HOUR);
    // It breaks once in the middle.
    c.tv.cut_past.store(6 << 20, SeqCst);
    c.open();
    let r = c.done(1, 60);
    let a = r.iter().find(|r| r.airing.title == "Missed").unwrap();
    assert!(a.past && a.missing == 0 && c.tv.asked("past 1") == 2, "{a:?}");
    let (long, _, step) = look(Path::new(&a.file));
    near(long, 360., 6., "seconds");
    assert!(step < 1.5);
    let b = r.iter().find(|r| r.airing.title == "Missed for good").unwrap();
    assert_eq!((b.state, b.words.as_str()), (State::Failed, "Home was not running then."));
}

#[test]
fn the_past_waits_for_the_present() {
    // One screen: what was sent already is fetched slowly, and in the middle of it something begins.
    let l = [show(1, 60, 5, "Earlier"), show(3, 183, 2, "Now")];
    let mut c = Case::new("waits", 20., 1, l.to_vec());
    l.iter().for_each(|s| drop(c.want("once", s, json!({}))));
    c.r = None;
    c.tv.slow_past.store(true, SeqCst);
    c.time.set(NOON + 180 * MIN);
    c.open();
    wait("the past", 20, || c.tv.asked("past 1") == 1);
    wait("the present", 30, || c.all().iter().any(|r| r.airing.title == "Now" && r.began > 0));
    assert_eq!((c.tv.asked("past 1"), c.all().iter().filter(|r| r.airing.title == "Earlier").count()), (1, 0));
    let r = c.done(1, 40);
    let of = |r: &[Recording], t: &str| r.iter().find(|r| r.airing.title == t).cloned();
    let now = of(&r, "Now").unwrap();
    assert!(now.state == State::Done && now.late < 15, "{now:?}");
    c.tv.slow_past.store(false, SeqCst);
    let r = c.done(2, 60);
    let was = of(&r, "Earlier").unwrap();
    assert!(was.past && was.length > 290 && c.tv.most.load(SeqCst) == 1, "{was:?}");
    // One time more for each that came before the service knew that the screen is free.
    let (asked, refused) = (c.tv.asked("past 1"), c.tv.refused.load(SeqCst) as usize);
    assert!((2..=2 + refused).contains(&asked), "{asked}, {refused} refused");
}

#[test]
fn what_was_missing_is_fetched_later() {
    let s = show(1, 1, 4, "Mended");
    let c = Case::new("mend", 20., 1, vec![s.clone()]);
    c.want("once", &s, json!({}));
    c.time.to(s.start + 60_000);
    c.tv.cut(80);
    c.time.go();
    let r = &c.done(1, 60)[0];
    assert!(r.missing > 60 && r.mend, "{r:?}");
    let old = r.file.clone();
    wait("the better one", 60, || c.all().first().is_some_and(|r| r.past && r.state == State::Done));
    let r = &c.all()[0];
    assert!(r.missing == 0 && r.holes.is_empty() && Path::new(&r.file).is_file() && r.file == old, "{r:?}");
    near(look(Path::new(&r.file)).0, 240., 6., "seconds");
}

#[test]
fn somebody_watches() {
    let s = show(1, 3, 1, "Needed");
    let c = Case::new("needs", 20., 1, vec![s.clone()]);
    c.house.watching.store(1, SeqCst);
    c.time.not_past(s.start - 5000);
    c.want("once", &s, json!({}));
    wait("the question", 30, || {
        c.house.events.lock().unwrap().iter().any(|e| matches!(e, Event::Needs { sid, words, .. } if sid == "aa" && words == "“Needed” is recorded in a minute, and needs this screen."))
    });
    assert!(c.time.now() < s.start);
    // The screen is taken in the first moment.
    c.tv.screens.store(0, SeqCst);
    c.time.go();
    wait("the begin", 30, || c.tv.refused.load(SeqCst) > 0);
    c.tv.screens.store(1, SeqCst);
    let r = &c.done(1, 40)[0];
    assert!(r.length > 20 && r.words.is_empty(), "{r:?}");
}

#[test]
fn stopped_and_deleted() {
    let l = [show(1, 1, 30, "Stopped"), show(2, 1, 30, "Deleted")];
    let c = Case::new("stop", 20., 2, l.to_vec());
    l.iter().for_each(|s| drop(c.want("once", s, json!({}))));
    wait("both", 30, || c.all().iter().filter(|r| r.state == State::Now && r.began > 0).count() == 2);
    std::thread::sleep(Duration::from_secs(1));
    let l = c.all();
    let id = |t: &str| l.iter().find(|r| r.airing.title == t).unwrap().id.clone();
    assert_eq!(c.ask("POST", &format!("/stop/{}", id("Stopped")), Value::Null).0, 200);
    assert_eq!(c.ask("DELETE", &format!("/{}", id("Deleted")), Value::Null).0, 200);
    let r = c.done(1, 30);
    assert!(r.len() == 1 && r[0].airing.title == "Stopped" && r[0].missing == 0 && !r[0].poor() && !r[0].mend, "{r:?}");
    std::thread::sleep(Duration::from_millis(500));
    // Neither begins anew, and nothing of the other one is left.
    assert!(c.r().planned().is_empty() && c.r().busy("aa") == 0 && c.tv.now.load(SeqCst) == 0);
    assert!(!c.dir.files().iter().any(|f| f.to_string_lossy().contains("Deleted") || f.to_string_lossy().contains(".recording")), "{:?}", c.dir.files());
    // A file that somebody took away is not in the list any more.
    fs::remove_file(&r[0].file).unwrap();
    wait("nobody misses it", 20, || c.all().is_empty());
}

#[test]
fn rights_and_strange_questions() {
    let l = [show(1, 60, 5, "For all"), show(8, 60, 5, "Late one")];
    let c = Case::new("rights", 1., 2, l.to_vec());
    let body = |s: &Show| json!({"sid": "aa", "channel": s.channel.to_string(), "start": s.start, "stop": s.stop, "title": s.title});
    assert_eq!(c.by("child", "POST", "", body(&l[0])), (403, json!({"why": "record"})));
    assert_eq!(c.by("teen", "POST", "", body(&l[1])).0, 404);
    let mine = c.by("teen", "POST", "", body(&l[0])).1;
    let other = c.by("1", "POST", "", body(&l[1])).1;
    std::thread::sleep(Duration::from_millis(300));
    let see = c.by("teen", "GET", "", Value::Null).1;
    assert_eq!((see["planned"].as_array().unwrap().len(), see["planned"][0]["mine"].as_bool()), (1, Some(true)), "{see}");
    let path = |a: &Value| format!("/rule/{}", a["id"].as_str().unwrap());
    assert_eq!(c.by("teen", "DELETE", &path(&other), Value::Null), (403, json!({"why": "own"})));
    assert_eq!(c.by("child", "DELETE", &path(&mine), Value::Null).0, 403);
    for (m, p) in [("GET", "/settings"), ("PUT", "/settings"), ("POST", "/tuners"), ("POST", "/look")] {
        assert_eq!(c.by("teen", m, p, json!({})).0, 403);
    }
    // What is no good is refused, and nothing falls over.
    for v in [
        json!({"folder": "x/y"}),
        json!({"folder": "/tmp/../etc"}),
        json!({"folder": "/proc/nowhere"}),
        json!({"zone": "Nowhere/None"}),
        json!({"before": 9999}),
        json!({"limit": -1}),
        json!([]),
        json!({"screens": {"aa": 1000}}),
    ] {
        assert_eq!(c.ask("PUT", "/settings", v.clone()).0, 400, "{v}");
    }
    let odd = [
        Value::Null,
        json!(1),
        json!([]),
        json!({}),
        json!({"ids": [1, "x"]}),
        json!({"start": "x"}),
        json!({"sid": "aa", "channel": "1", "start": i64::MAX - 1, "stop": i64::MAX, "title": "x"}),
        json!({"sid": "aa", "channel": "99", "start": NOON, "stop": NOON + 1, "title": "x"}),
        json!({"keep": -1, "days": 1e99, "week": 300}),
    ];
    for m in ["GET", "POST", "PUT", "DELETE", ""] {
        for p in ["", "/", "/x", "/rule/x", "/rule", "/order", "/skip/x", "/take/x", "/stop/x", "/a/b/c", "ings", "/..", "/%00"] {
            for v in &odd {
                let r = c.ask(m, p, v.clone());
                assert!(r.0 == 200 && (m == "GET" || p == "/order") || (400..500).contains(&r.0), "{m} {p} {v}: {r:?}");
            }
        }
    }
    let folder = c.dir.0.join("elsewhere");
    assert_eq!(c.ask("PUT", "/settings", json!({"folder": folder, "nonsense": 1})).0, 200);
    assert_eq!(c.r().folder(), folder);
}

#[test]
fn a_box_with_tuners() {
    let time = Time::new(NOON, 20.);
    let (port, heard) = tuner(&time);
    let l = find_tuners(Some((SocketAddr::from(([127, 0, 0, 1], heard)), port)), &Cancel::new());
    assert_eq!(l.len(), 1, "one, though it is asked more than once");
    let t = &l[0];
    assert_eq!((t.name.as_str(), t.screens, t.url.as_str(), t.channels.len(), t.channels[1].protected), ("HDHomeRun TEST", 2, format!("http://127.0.0.1:{port}/lineup.m3u").as_str(), 2, true));
    // As a service it says itself how many it has.
    let dir = Folder::new("tuner");
    let house = Arc::new(House::default());
    house.services.lock().unwrap().push(Service { sid: "bb".into(), record: json!({"type": "m3u", "name": t.name, "url": t.url}).to_string() });
    let r = Recorder::open(Setup { clock: Some(time.clock()), free: Some(Box::new(|_| None)), tick: Duration::from_millis(30), ..Setup::new(&dir.0, None) }, Box::new(Me(house))).unwrap();
    let me = By { who: "1".into(), admin: true };
    let found = r.answer(&me, "POST", "/v1/recordings/tuners", &json!({"address": format!("127.0.0.1:{port}")}));
    assert_eq!(found.1["found"][0]["id"], "1020304A");
    r.answer(&me, "PUT", "/v1/recordings/settings", &json!({"before": 0, "after": 0}));
    // The id of a channel of a playlist is made from its address.
    let xid = lectusplay_core::load_playlist(1, &t.url, "x", &Cancel::new(), &|_| {}).map(|l| {
        let c = lectusplay_core::Catalog::new(vec![Arc::new(l)], &lectusplay_core::CatalogOptions::default());
        c.list_titles(&lectusplay_core::Filter::default(), 0, 9).0[0].id.clone()
    });
    let now = time.now();
    let a = r.answer(&me, "POST", "/v1/recordings", &json!({"kind": "time", "sid": "bb", "channel": xid.unwrap(), "start": now + 10_000, "stop": now + 70_000}));
    assert_eq!((a.0, a.1["planned"][0]["title"].as_str()), (200, Some("Harbour")), "{}", a.1);
    wait("the box", 30, || r.recordings().iter().any(|r| r.state == State::Done));
    let x = &r.recordings()[0];
    assert!(x.file.ends_with(".ts") && x.length > 50, "without ffmpeg it stays as it came: {x:?}");
}

/// So many bytes of a channel, or why not.
fn hear(l: &Listening, least: usize) -> Result<Vec<u8>, u16> {
    let (mut b, end) = (vec![], std::time::Instant::now() + Duration::from_secs(20));
    while b.len() < least && std::time::Instant::now() < end {
        match l.next(Duration::from_secs(1)) {
            Heard::Part(p) => b.extend_from_slice(&p),
            Heard::Nothing => {}
            Heard::Over(n) => return Err(n),
        }
    }
    Ok(b)
}

#[test]
fn several_watch_on_one_screen() {
    let s = show(1, 5, 3, "With them");
    let c = Case::new("ears", 20., 1, vec![s.clone()]);
    wait("the services", 20, || !matches!(c.r().listen("aa", "1"), Err(Deaf::None)));
    assert!(matches!(c.r().listen("zz", "1"), Err(Deaf::None)));
    let one = c.r().listen("aa", "1").unwrap();
    let first = hear(&one, 40_000).unwrap();
    let two = c.r().listen("aa", "1").unwrap();
    // Who comes later has a picture at once, and can play it.
    let second = hear(&two, 40_000).unwrap();
    for b in [&first, &second] {
        assert!(b.len() % 188 == 0 && b.chunks(188).all(|p| p[0] == 0x47));
        let p = c.dir.0.join("heard.ts");
        fs::write(&p, b).unwrap();
        let (seconds, kinds, _) = look(&p);
        assert!(seconds > 0.5 && kinds.contains("h264"), "{seconds} {kinds}");
    }
    assert_eq!((c.tv.asked("live 1"), c.tv.most.load(SeqCst), c.r().busy("aa")), (1, 1, 1));
    // The only screen has another channel, until those who watch it go.
    assert!(matches!(c.r().listen("aa", "2"), Err(Deaf::Busy)));
    // A recording of the same channel goes with them, and stays when they leave.
    c.want("once", &s, json!({"before": 0, "after": 0}));
    wait("the recording", 20, || c.all().iter().any(|r| r.state == State::Now && r.began > 0));
    drop((one, two));
    let r = &c.done(1, 40)[0];
    near(r.length as f64, 180., 12., "the recording");
    assert_eq!(c.tv.asked("live 1"), 1);
    // From one channel to the next with the one screen.
    wait("the end", 10, || c.r().busy("aa") == 0);
    let (begin, one) = (c.tv.refused.load(SeqCst), c.r().listen("aa", "1").unwrap());
    hear(&one, 1000).unwrap();
    drop(one);
    let two = c.r().listen("aa", "2").unwrap();
    hear(&two, 1000).unwrap();
    assert!(c.tv.refused.load(SeqCst) - begin <= 4 && c.tv.most.load(SeqCst) == 1);
    drop(two);
    // A service that says no.
    c.tv.screens.store(0, SeqCst);
    wait("the end", 10, || c.r().busy("aa") == 0);
    assert!(hear(&c.r().listen("aa", "1").unwrap(), 1000).is_err_and(|n| n >= 400));
    wait("the end", 10, || c.r().busy("aa") == 0);
}

#[test]
fn a_recording_takes_the_screen_of_who_watches() {
    let s = show(1, 3, 1, "Needed");
    let c = Case::new("takes", 20., 1, vec![s.clone()]);
    wait("the services", 20, || !matches!(c.r().listen("aa", "2"), Err(Deaf::None)));
    c.want("once", &s, json!({"before": 0, "after": 0}));
    let other = c.r().listen("aa", "2").unwrap();
    hear(&other, 1000).unwrap();
    c.time.to(s.start - 40_000);
    wait("the question", 30, || c.house.events.lock().unwrap().iter().any(|e| matches!(e, Event::Needs { .. })));
    c.time.go();
    assert_eq!(hear(&other, usize::MAX), Err(0));
    drop(other);
    let r = &c.done(1, 40)[0];
    assert!(r.length > 30, "{r:?}");
}
