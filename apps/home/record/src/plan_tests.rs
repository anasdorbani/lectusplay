use crate::plan::{Ask, Planned, Will, Wish, plan};
use crate::types::*;
use crate::words;
use std::collections::HashMap;

const MIN: i64 = 60_000;
const HOUR: i64 = 60 * MIN;
const DAY: i64 = 24 * HOUR;

/// Thursday, 31 December 2026, 12:00 in Paris.
fn noon() -> i64 {
    crate::guide::day("2026-12-31").unwrap() + 11 * HOUR
}

fn show(title: &str, channel: &str, at: i64, long: i64) -> Airing {
    Airing { sid: "aa".into(), channel: channel.into(), name: channel.to_uppercase(), title: title.into(), start: noon() + at * MIN, stop: noon() + (at + long) * MIN, ..Airing::default() }
}
fn part(n: i32, a: Airing) -> Airing {
    Airing { season: Some(1), number: Some(n), sub: format!("Part {n}"), ..a }
}
fn rule(id: &str, kind: Kind, a: &Airing, order: i64) -> Rule {
    Rule { id: id.into(), who: "1".into(), kind, airing: a.clone(), order, made: noon() - DAY, before: Some(0), after: Some(0), ..Rule::default() }
}

struct Case {
    now: i64,
    rules: Vec<Rule>,
    airings: Vec<Airing>,
    recordings: Vec<Recording>,
    wishes: HashMap<String, Wish>,
    screens: u32,
    archive: u32,
    have: Vec<Airing>,
    zone: &'static str,
}
impl Case {
    fn new(rules: Vec<Rule>, airings: Vec<Airing>, screens: u32) -> Case {
        Case { now: noon(), rules, airings, recordings: vec![], wishes: HashMap::new(), screens, archive: 0, have: vec![], zone: "Europe/Paris" }
    }
    fn plan(&self) -> Vec<Planned> {
        plan(&Ask {
            now: self.now,
            rules: &self.rules,
            airings: &self.airings,
            recordings: &self.recordings,
            wishes: &self.wishes,
            screens: &|_| self.screens,
            archive: &|_, _| self.archive,
            covers: &|_, _, _| true,
            have: &|a| self.have.iter().any(|b| crate::same::series(a, b) && crate::same::episode(a, b)),
            may: &|who, a| who != "9" || a.channel != "x",
            zone: &words::zone(self.zone),
            set: &Settings::default(),
        })
    }
    /// Name, minutes from noon, and what happens.
    fn short(&self) -> Vec<(String, i64, Will)> {
        self.plan().iter().map(|p| (format!("{}{}", p.airing.title, p.airing.number.map_or(String::new(), |n| format!(" {n}"))), (p.airing.start - noon()) / MIN, p.will)).collect()
    }
}
fn is(t: &str, at: i64, w: Will) -> (String, i64, Will) {
    (t.into(), at, w)
}

#[test]
fn a_series_without_repeats() {
    let l = vec![
        part(1, show("Tales", "a", 60, 50)),
        part(1, show("Tales", "a", 600, 50)),
        part(2, show("Tales", "a", 1500, 50)),
        part(3, show("Tales", "b", 1600, 50)),
        Airing { new: Some(false), ..part(4, show("Tales", "a", 1700, 50)) },
        show("Tales of Harbours", "a", 1800, 50),
    ];
    let mut c = Case::new(vec![rule("r", Kind::Series, &l[0], 0)], l.clone(), 1);
    assert_eq!(c.short(), [is("Tales 1", 60, Will::Record), is("Tales 2", 1500, Will::Record)]);
    c.rules[0].any_channel = true;
    c.rules[0].only_new = false;
    assert_eq!(c.short().len(), 4);
    // What is recorded, was deleted, or is in the library, does not come again; what went badly does.
    let had = |a: &Airing, state, missing| Recording { id: "1".into(), rule: "r".into(), airing: a.clone(), state, missing, ..Recording::default() };
    for state in [State::Now, State::Packing, State::Done, State::Gone] {
        c.recordings = vec![had(&l[0], state, 0)];
        assert_eq!(c.short()[0], is("Tales 2", 1500, Will::Record), "{state:?}");
    }
    for r in [had(&l[0], State::Done, 900), had(&l[0], State::Failed, 0)] {
        c.recordings = vec![r];
        assert_eq!(c.short()[0], is("Tales 1", 600, Will::Record));
    }
    c.recordings.clear();
    c.have = vec![part(2, show("tales", "z", 0, 1))];
    assert!(!c.short().iter().any(|x| x.0 == "Tales 2"));
}

#[test]
fn repeats_by_name_and_by_story() {
    let of = |at, sub: &str, about: &str| Airing { sub: sub.into(), about: about.into(), ..show("Tales", "a", at, 30) };
    let story = "The lamp goes out one night, and nobody knows why.";
    let l = vec![of(60, "Fog", ""), of(200, "FOG", ""), of(300, "", story), of(400, "", story), of(500, "", "News."), of(600, "", "News.")];
    let c = Case::new(vec![rule("r", Kind::Series, &l[0], 0)], l, 1);
    assert_eq!(c.short().iter().map(|x| x.1).collect::<Vec<_>>(), [60, 300, 500, 600]);
}

#[test]
fn too_many_moves_a_series_first() {
    // Friday, 21:00: three at once, and two screens. The series comes again on Saturday.
    let fri = 33 * 60;
    let film = Airing { film: true, ..show("The 39 Steps", "a", fri, 90) };
    let game = show("Harbour City v Northgate", "b", fri - 30, 120);
    let tales = [part(1, show("The quiet hour", "c", fri, 50)), part(1, show("The quiet hour", "c", fri + 17 * 60 + 10, 50))];
    let mut c = Case::new(
        vec![rule("s", Kind::Series, &tales[0], 0), rule("f", Kind::Once, &film, 5), rule("g", Kind::Once, &game, 6)],
        vec![film.clone(), game.clone(), tales[0].clone(), tales[1].clone()],
        2,
    );
    // The series was the most important, but it can move, and a film that comes once cannot.
    let l = c.plan();
    assert!(l.iter().all(|p| p.will == Will::Record), "{l:?}");
    let t = l.iter().find(|p| p.rule == "s").unwrap();
    assert!(t.moved && t.airing.start == tales[1].start);
    assert_eq!(t.words, "Moved from Friday, 21:00, as there were too many at once.");
    // One programme that somebody chose stays, and it is said.
    c.rules[0].kind = Kind::Once;
    c.rules[0].order = 9;
    let l = c.plan();
    let t = l.iter().find(|p| p.rule == "s").unwrap();
    assert_eq!((t.will, t.title.as_str()), (Will::Lost, "Three at once on Friday, 21:00"));
    assert_eq!(t.words, "Your TV service allows two at once. “The quiet hour” comes again on Saturday, 14:10.");
    let k = t.clash.as_ref().unwrap();
    assert_eq!((k.wanted, k.most, k.others.len(), k.again.len(), k.again[0].start), (3, 2, 2, 1, tales[1].start));
    // The other order: the last one loses, and does not come again.
    c.rules[0].order = 0;
    let l = c.plan();
    let g = l.iter().find(|p| p.will == Will::Lost).unwrap();
    assert_eq!((g.rule.as_str(), g.words.as_str()), ("g", "Your TV service allows two at once. “Harbour City v Northgate” is not recorded, and the guide does not show it again."));
    // Leaving out one makes room.
    let f = l.iter().find(|p| p.rule == "f").unwrap().id.clone();
    c.wishes.insert(f, Wish::Skip);
    assert_eq!(c.plan().iter().map(|p| p.will).filter(|w| *w == Will::Record).count(), 2);
}

#[test]
fn one_channel_is_one_screen() {
    let l = vec![show("One", "a", 60, 60), show("Two", "a", 120, 60), show("Three", "b", 180, 60), show("Four", "a", 90, 10)];
    let mut c = Case::new(l.iter().enumerate().map(|(i, a)| Rule { before: Some(5), after: Some(10), ..rule(&i.to_string(), Kind::Once, a, i as i64) }).collect(), l, 1);
    let p = c.plan();
    assert!(p.iter().all(|p| p.will == Will::Record));
    let of = |r: &str| p.iter().find(|p| p.rule == r).map(|p| ((p.from - p.airing.start) / MIN, (p.to - p.airing.stop) / MIN)).unwrap();
    // On one channel they may overlap; between two channels the minutes give way.
    assert_eq!((of("0"), of("1"), of("2")), ((-5, 10), (-5, 0), (0, 10)));
    c.screens = 2;
    let p = c.plan();
    assert!(p.iter().all(|p| p.from == p.airing.start - 5 * MIN && p.to == p.airing.stop + 10 * MIN));
}

#[test]
fn what_moves_is_followed() {
    let a = show("Harbour Cup", "a", 300, 60);
    let mut c = Case::new(vec![rule("r", Kind::Once, &a, 0)], vec![show("Harbour Cup", "a", 345, 80), show("Harbour Cup", "a", 345 + 700, 60), show("Harbour Cup", "b", 301, 60)], 1);
    let p = c.plan();
    assert_eq!((p.len(), (p[0].airing.start - noon()) / MIN, (p[0].to - p[0].from) / MIN, p[0].gone), (1, 345, 80, false));
    c.airings.clear();
    let p = c.plan();
    assert!(p[0].gone && p[0].airing.start == a.start && p[0].will == Will::Record);
    // The same id, wherever it is.
    assert_eq!(p[0].id, Case::new(c.rules.clone(), vec![show("Harbour Cup", "a", 200, 60)], 1).plan()[0].id);
    // While it should be on, the next one of its name is not it.
    c.now = noon() + 310 * MIN;
    c.airings = vec![show("Harbour Cup", "a", 600, 60)];
    assert_eq!(c.plan()[0].airing.start, a.start);
}

#[test]
fn summer_time_and_the_usual_time() {
    // In Paris the clocks go from 2 to 3 on 28 March 2027; the programme stays at 21:40 on the wall.
    let first = crate::guide::day("2027-03-25").unwrap() + 20 * HOUR + 40 * MIN;
    let at = |n: i32, t: i64| Airing { start: t, stop: t + 50 * MIN, ..part(n, show("Tales", "a", 0, 0)) };
    let l = vec![at(1, first), at(2, first + 4 * DAY - HOUR), at(3, first + 5 * DAY + 11 * HOUR)];
    let mut r = rule("r", Kind::Series, &l[0], 0);
    r.same_time = true;
    let mut c = Case::new(vec![r], l.clone(), 1);
    c.now = first - HOUR;
    assert_eq!(c.plan().iter().map(|p| p.airing.number).collect::<Vec<_>>(), [Some(1), Some(2)]);
    // A time on a channel, each Sunday and Monday.
    c.rules = vec![Rule { week: 64 | 1, ..rule("t", Kind::Time, &l[0], 0) }];
    let p = c.plan();
    let z = words::zone("Europe/Paris");
    assert_eq!(p.iter().map(|p| words::at(p.from, c.now, &z)).collect::<Vec<_>>()[..2], ["Sunday, 21:40", "Monday, 21:40"]);
    assert!(p.iter().all(|p| p.to - p.from == 50 * MIN) && p.len() == 4);
}

#[test]
fn rights_wishes_and_the_past() {
    let l = vec![part(1, show("Tales", "x", 60, 50)), part(1, show("Tales", "a", 600, 50)), part(1, show("Tales", "a", 900, 50)), part(0, show("Tales", "a", -120, 50))];
    let mut r = Rule { any_channel: true, who: "9".into(), ..rule("r", Kind::Series, &l[1], 0) };
    r.made = noon() - 2 * HOUR - MIN;
    let mut c = Case::new(vec![r], l.clone(), 1);
    assert_eq!(c.short(), [is("Tales 1", 600, Will::Record)], "not a channel this person may not see");
    let id = c.plan()[0].id.clone();
    c.wishes.insert(id.clone(), Wish::Take("aa".into(), "a".into(), l[2].start));
    assert_eq!(c.short(), [is("Tales 1", 900, Will::Record)]);
    c.wishes.insert(id, Wish::Skip);
    assert_eq!(c.short(), [is("Tales 1", 600, Will::Skip)]);
    // Home was off, and the service still has it.
    c.wishes.clear();
    c.archive = 3;
    let p = c.plan();
    assert!(p.len() == 2 && p[1].past && p[1].airing.number == Some(0) && !p[0].past);
}

#[test]
fn many_rules_in_a_moment() {
    let l: Vec<Airing> = (0..20_000).map(|i| part(i / 200, show(&format!("Show {}", i % 200), &format!("c{}", i % 40), (i / 40) as i64 * 30 + 5, 30))).collect();
    let rules = (0..200).map(|i| rule(&format!("r{i}"), Kind::Series, &l[i], i as i64)).collect();
    let t = std::time::Instant::now();
    let n = Case::new(rules, l, 2).plan().len();
    println!("200 series among 20,000 programmes: {n} in {:?}", t.elapsed());
    assert!(n > 1000 && t.elapsed().as_secs() < 20);
}
