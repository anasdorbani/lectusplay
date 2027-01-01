//! Channels as a home and a person want them, against tests/channels.json, which was made without this code (tests/channels.py).

use lectusplay_core::*;
use std::collections::{HashMap, HashSet};
use std::time::Instant;

fn vectors() -> Json {
    Json::read(include_str!("channels.json")).unwrap()
}
fn channels(j: &[Json]) -> Vec<Channel<'_>> {
    j.iter()
        .map(|c| Channel { sid: c.str("sid"), id: c.str("id"), name: c.str("name"), quality: c.int("quality").unwrap() as u8, guide: c.str("guide"), group: c.str("group"), limited: c.yes("limited") })
        .collect()
}
fn numbers(j: &[Json]) -> Vec<u32> {
    j.iter().map(|n| n.text().parse().unwrap()).collect()
}
fn by_number<T>(j: Option<&Json>, f: impl Fn(&Json) -> T) -> HashMap<u32, T> {
    let m = match j {
        Some(Json::Map(m)) => m,
        None => return HashMap::new(),
        _ => panic!(),
    };
    m.iter().map(|(k, v)| (k.parse().unwrap(), f(v))).collect()
}
fn text(j: &Json) -> String {
    if let Json::Text(t) = j { t.clone() } else { panic!("{}", j.text()) }
}

#[test]
fn the_same_as_everywhere() {
    let v = vectors();
    for e in v.list("entries") {
        let c = channels(std::slice::from_ref(e.get("channel").unwrap()));
        assert_eq!(channel_entry(&c[0]), e.str("entry"));
    }
    for x in v.list("cases") {
        let (c, g) = (channels(x.list("channels")), x.list("groups").iter().map(|g| Group { sid: g.str("sid"), id: g.str("id"), name: g.str("name") }).collect::<Vec<_>>());
        let records: Vec<(String, String)> = x.list("records").iter().map(|r| (r.str("k").into(), r.get("v").unwrap().text())).collect();
        let s = ChannelRules::new(x.str("who"), records.iter().map(|r| (r.0.as_str(), r.1.as_str()))).see(&c, &g);
        let w = x.get("gives").unwrap();
        let want = Seen {
            order: numbers(w.list("order")),
            hidden: numbers(w.list("hidden")),
            groups: numbers(w.list("groups")),
            own: w.list("own").iter().map(|g| OwnGroup { id: g.str("id").into(), name: g.str("name").into(), channels: numbers(g.list("channels")) }).collect(),
            names: by_number(w.get("names"), text),
            guides: by_number(w.get("guides"), text),
            shifts: by_number(w.get("shifts"), |n| n.text().parse().unwrap()),
            gains: by_number(w.get("gains"), |n| n.text().parse().unwrap()),
            pasts: by_number(w.get("pasts"), |n| n.text().parse().unwrap()),
        };
        assert_eq!(s, want, "{}", x.str("name"));
    }
    for x in v.list("suggest") {
        let g: Vec<GuideName> = x
            .list("guide")
            .iter()
            .map(|g| {
                let Json::List(g) = g else { panic!() };
                let Json::List(n) = &g[1] else { panic!() };
                GuideName { id: text(&g[0]), names: n.iter().map(text).collect() }
            })
            .collect();
        let l = suggest_guides(x.str("name"), &g);
        assert_eq!(l.iter().map(|x| x.0).collect::<Vec<_>>(), numbers(x.list("gives")), "{}: {l:?}", x.str("name"));
    }
}

/// Records as a device has them.
#[derive(Default, Clone)]
struct Kept(HashMap<String, String>);
impl Kept {
    fn put(&mut self, l: impl IntoIterator<Item = ChannelEdit>) {
        for e in l {
            match e.value {
                Some(v) => {
                    assert!(e.key.len() < 1000 && v.len() <= 60_000 && Json::read(&v).unwrap().text() == v, "{} {v}", e.key);
                    self.0.insert(e.key, v);
                }
                None => assert!(self.0.remove(&e.key).is_some(), "{} was not there", e.key),
            }
        }
    }
    fn rules(&self) -> ChannelRules {
        ChannelRules::new("5", self.0.iter().map(|r| (r.0.as_str(), r.1.as_str())))
    }
}

fn few() -> (Vec<Channel<'static>>, Vec<Group<'static>>) {
    let c = |id, name, group| Channel { sid: "aa", id, name, group, ..Channel::default() };
    let l = vec![
        c("1", "Pitch One", "1"),
        c("2", "Court Two", "1"),
        c("3", "Regatta", "1"),
        c("4", "Velo", "1"),
        c("5", "Harbour News", "2"),
        c("6", "Tides", "2"),
        Channel { sid: "bb", id: "1", name: "Pitch One", ..Channel::default() },
    ];
    (l, vec![Group { sid: "aa", id: "1", name: "Sports" }, Group { sid: "aa", id: "2", name: "News" }])
}

#[test]
fn names_guides_and_hours() {
    let ((c, g), mut k) = (few(), Kept::default());
    let said = Said { name: Some(" Rowing with Grandpa ".into()), guide: Some("river.uk".into()), shift: Some(-90), ..Said::default() };
    k.put(k.rules().say(&c, 2, &said));
    assert_eq!(k.0.len(), 1);
    let s = k.rules().see(&c, &g);
    assert_eq!((s.names[&2].as_str(), s.guides[&2].as_str(), s.shifts[&2]), ("Rowing with Grandpa", "river.uk", -90));
    // Another number and a name of its own by the service: the same record is changed.
    let mut moved = c.clone();
    (moved[2].id, moved[2].guide) = ("33", "");
    let now = k.rules().said(&moved, 2);
    assert_eq!(now.shift, Some(-90));
    k.put(k.rules().say(&moved, 2, &Said { shift: None, ..now }));
    assert!(k.0.len() == 1 && k.rules().see(&moved, &g).shifts.is_empty());
    k.put(k.rules().say(&c, 1, &Said { gain: Some(6), past: Some(-2), ..Said::default() }));
    let s = k.rules().see(&c, &g);
    assert_eq!((s.gains.get(&1), s.pasts.get(&1), s.names.get(&1)), (Some(&6), Some(&-2), None));
    k.put(k.rules().say(&c, 1, &Said { gain: Some(0), ..Said::default() }));
    assert_eq!(k.0.len(), 1);
    k.put(k.rules().say_shift("aa", 60));
    assert_eq!(k.rules().see(&c, &g).shifts.len(), 6);
    k.put(k.rules().say(&c, 2, &Said::default()));
    k.put(k.rules().say_shift("aa", 0));
    assert!(k.0.is_empty() && k.rules().say(&c, 2, &Said::default()).is_empty());
}

#[test]
fn hiding_and_bringing_back() {
    let ((c, g), mut k) = (few(), Kept::default());
    k.put(k.rules().hide(&c, &g, &[1, 4], true));
    let s = k.rules().see(&c, &g);
    assert_eq!((s.order, s.hidden), (vec![0, 2, 3, 5, 6], vec![1, 4]));
    assert!(k.0.keys().all(|k| k.starts_with("hide|5|aa|")));
    k.put(k.rules().hide(&c, &g, &[1], false));
    assert_eq!(k.rules().see(&c, &g).hidden, [4]);
    // A whole category, and one of it back; then all of it again.
    k.put(k.rules().hide_groups(&c, &g, &[0], true));
    k.put(k.rules().hide(&c, &g, &[2], false));
    let s = k.rules().see(&c, &g);
    assert_eq!((s.order, s.hidden, s.groups), (vec![2, 5, 6], vec![0, 1, 3, 4], vec![0]));
    let mut one = k.clone();
    one.put(one.rules().hide(&c, &g, &[2], true));
    assert_eq!(one.rules().see(&c, &g).order, [5, 6]);
    k.put(k.rules().hide_groups(&c, &g, &[1], true));
    k.put(k.rules().hide_groups(&c, &g, &[0], true));
    assert_eq!(k.rules().see(&c, &g).order, [6]);
    k.put(k.rules().hide_groups(&c, &g, &[0, 1], false));
    assert_eq!(k.rules().see(&c, &g).hidden, [4], "it was hidden by itself");
    k.put(k.rules().hide(&c, &g, &[4], false));
    assert!(k.0.is_empty(), "{:?}", k.0);
    // The service has a channel twice: when the hidden one is gone, the other one stays.
    let twice = [c[0], Channel { id: "9", group: "2", ..c[0] }];
    k.put(k.rules().hide(&twice, &g, &[1], true));
    assert_eq!((k.rules().see(&twice, &g).order, k.rules().see(&twice[..1], &g).order), (vec![0], vec![0]));
}

#[test]
fn own_groups() {
    let ((c, g), mut k) = (few(), Kept::default());
    let (a, b) = ("a".repeat(16), "b".repeat(16));
    k.put(k.rules().put_group(&c, &g, &a, "Sport with dad", &[3, 0, 3, 6]));
    k.put(k.rules().put_group(&c, &g, &b, "Mornings", &[4]));
    let own = |k: &Kept, c: &[Channel]| k.rules().see(c, &g).own.into_iter().map(|x| (x.name, x.channels)).collect::<Vec<_>>();
    assert_eq!(own(&k, &c), [("Sport with dad".into(), vec![3, 0, 6]), ("Mornings".into(), vec![4])]);
    k.put(k.rules().order_groups(&[&b, &a]));
    assert_eq!(own(&k, &c)[0].0, "Mornings");
    // One is hidden and one service is off, while the group is changed: both come back where they were.
    k.put(k.rules().hide(&c, &g, &[0], true));
    assert_eq!(own(&k, &c[..6])[1].1, [3]);
    k.put(k.rules().put_group(&c[..6], &g, &a, "Sport", &[2, 3, 1]));
    k.put(k.rules().hide(&c, &g, &[0], false));
    assert_eq!(own(&k, &c)[1], ("Sport".into(), vec![2, 3, 0, 6, 1]));
    k.put([k.rules().remove_group(&b)]);
    assert_eq!(own(&k, &c).len(), 1);
}

#[test]
fn the_order() {
    let ((c, g), mut k) = (few(), Kept::default());
    let go = |k: &mut Kept, c: &[Channel], i, to| {
        let e = k.rules().place(c, i, to).unwrap();
        if e.value.is_some() || k.0.contains_key(&e.key) {
            k.put([e]);
        }
        k.rules().see(c, &g).order
    };
    assert_eq!(go(&mut k, &c, 4, Spot::Before(1)), [0, 4, 1, 2, 3, 5, 6]);
    assert_eq!(k.0["order|5"].len(), 76, "one channel, and what it stands between: {}", k.0["order|5"]);
    assert_eq!(go(&mut k, &c, 6, Spot::Before(0)), [6, 0, 4, 1, 2, 3, 5]);
    assert_eq!(go(&mut k, &c, 0, Spot::After(5)), [6, 4, 1, 2, 3, 5, 0]);
    assert_eq!(go(&mut k, &c, 2, Spot::After(2)), [6, 4, 1, 2, 3, 5, 0]);
    // A service is off while something moves, and stands where it was afterwards.
    assert_eq!(go(&mut k, &c[..6], 3, Spot::Before(4)), [3, 4, 1, 2, 5, 0]);
    assert_eq!(k.rules().see(&c, &g).order[..], [6, 3, 4, 1, 2, 5, 0]);
    // All back: nothing is left to say.
    for (i, by) in [(3, 2), (4, 3), (5, 4), (6, 5)] {
        go(&mut k, &c, i, Spot::After(by));
    }
    assert_eq!(go(&mut k, &c, 0, Spot::Before(1)), [0, 1, 2, 3, 4, 5, 6]);
    assert!(k.0.is_empty(), "{:?}", k.0);
}

#[test]
fn any_moves() {
    let ids: Vec<String> = (0..40).map(|i| i.to_string()).collect();
    let c: Vec<Channel> = ids.iter().map(|i| Channel { sid: "aa", id: i, name: i, ..Channel::default() }).collect();
    let (mut k, mut line, mut n) = (Kept::default(), (0..40).collect::<Vec<u32>>(), 1u32);
    let mut dice = || {
        n = n.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        (n >> 16) % 40
    };
    for turn in 0..400 {
        let (i, by) = (dice(), dice());
        if i == by {
            continue;
        }
        let e = k.rules().place(&c, i, if turn % 2 == 0 { Spot::Before(by) } else { Spot::After(by) }).unwrap();
        k.0.insert(e.key, e.value.unwrap_or("{}".into()));
        line.retain(|x| *x != i);
        let at = line.iter().position(|x| *x == by).unwrap() + turn % 2;
        line.insert(at, i);
        assert_eq!(k.rules().see(&c, &[]).order, line, "turn {turn}");
    }
}

#[test]
fn episodes() {
    let mut k = Kept::default();
    k.put(k.rules().say_newest_first("aa:2:7:x|1", "Harbour Tales", 1999, true));
    let of = |k: &Kept, t: &str, n: &str, y| k.rules().newest_first(t, n, y);
    assert!(of(&k, "aa:2:7:x|1", "", 0) && of(&k, "bb:2:9", "harbour tales", 1999) && !of(&k, "bb:2:9", "Harbour Tales", 2005) && !of(&k, "aa:2:7", "", 0));
    k.put(k.rules().say_newest_first("bb:2:9", "Harbour Tales", 1999, false));
    assert!(k.0.is_empty());
}

#[test]
fn thirty_thousand() {
    let l: Vec<[String; 4]> = (0..30_000).map(|i| [format!("{}", 100_000 + i * 7), format!("Harbour {} Channel {i}", i % 300), format!("harbour{i}.uk"), format!("{}", i % 150)]).collect();
    let of = |l: &'static [[String; 4]]| l.iter().map(|x| Channel { sid: "00aabbccddeeff00", id: &x[0], name: &x[1], quality: 2, guide: &x[2], group: &x[3], limited: false }).collect::<Vec<_>>();
    let l: &'static [[String; 4]] = Vec::leak(l);
    let c = of(l);
    let names: Vec<String> = (0..150).map(|i| format!("Group {i}")).collect();
    let ids: Vec<String> = (0..150).map(|i| i.to_string()).collect();
    let g: Vec<Group> = ids.iter().zip(&names).map(|(id, name)| Group { sid: "00aabbccddeeff00", id, name }).collect();
    let mut k = Kept::default();
    let t = Instant::now();
    k.put(k.rules().hide(&c, &g, &(0..25_000).collect::<Vec<_>>(), true));
    let bytes: usize = k.0.iter().map(|x| x.0.len() + x.1.len()).sum();
    println!("25,000 hidden one by one: {} records, {} KB, written in {:?}", k.0.len(), bytes >> 10, t.elapsed());
    assert!(k.0.len() == 64 && bytes < 410_000);
    k.put(k.rules().put_group(&c, &g, &"a".repeat(16), "Many", &(24_000..27_000).collect::<Vec<_>>()));
    k.put([k.rules().place(&c, 29_999, Spot::Before(26_000)).unwrap()]);
    for i in 0..200 {
        k.put(k.rules().say(&c, 25_000 + i, &Said { name: Some(format!("Name {i}")), ..Said::default() }));
    }
    let t = Instant::now();
    let r = k.rules();
    let read = t.elapsed();
    let s = r.see(&c, &g);
    println!("read in {read:?}, put on 30,000 channels in {:?}", t.elapsed() - read);
    assert_eq!((s.order.len(), s.hidden.len(), s.names.len(), s.own[0].channels.len()), (5000, 25_000, 200, 2000));
    // All of them have new numbers, in another order: nothing is lost.
    let mut new = l.to_vec();
    new.reverse();
    new.iter_mut().enumerate().for_each(|(i, x)| x[0] = format!("{}", 100_000 + i * 7));
    let new = of(Vec::leak(new));
    let t = Instant::now();
    let s2 = r.see(&new, &g);
    println!("with new numbers in {:?}", t.elapsed());
    let hidden: HashSet<&str> = s.hidden.iter().map(|i| c[*i as usize].name).collect();
    assert!(s2.hidden.iter().all(|i| hidden.contains(new[*i as usize].name)) && s2.hidden.len() == 25_000 && s2.names.len() == 200 && s2.own[0].channels.len() == 2000);
    assert_eq!(k.rules().put_group(&c, &g, "b", "Too many", &(0..4000).collect::<Vec<_>>()), Err(TooMany));
    // With whole categories it is one small record.
    let mut k = Kept::default();
    k.put(k.rules().hide_groups(&c, &g, &(0..125).collect::<Vec<_>>(), true));
    assert_eq!((k.0.len(), k.rules().see(&c, &g).hidden.len()), (1, 25_000));
    println!("the same as 125 categories: {} bytes", k.0.values().next().unwrap().len());
}
