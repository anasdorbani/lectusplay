//! What a limited person finds: nothing of what is hidden, anywhere.

use lectusplay_core::*;
use std::sync::Arc;

fn list(service: u16, kind: Kind, cats: &[(&str, &str)], titles: &[(&str, &str, &str)]) -> Arc<List> {
    let c: Vec<String> = cats.iter().map(|(i, n)| format!(r#"{{"category_id":"{i}","category_name":"{n}"}}"#)).collect();
    let id = if kind == Kind::Series { "series_id" } else { "stream_id" };
    let t: Vec<String> =
        titles.iter().enumerate().map(|(n, (i, name, cat))| format!(r#"{{"num":{n},"name":"{name}","{id}":{i},"category_id":"{cat}","rating":"7","added":"17000000{n:02}"}}"#)).collect();
    Arc::new(read_lists(service, kind, format!("[{}]", c.join(",")).as_bytes(), format!("[{}]", t.join(",")).as_bytes()))
}

fn lists(more: bool) -> Vec<Arc<List>> {
    let mut cats = vec![("1", "EN | FAMILY"), ("2", "EN | HORROR"), ("3", "XXX ADULT")];
    let mut films = vec![
        ("1", "EN - Paper Kite (2001)", "1"),
        ("2", "EN - Cellar Door (1994)", "2"),
        ("3", "EN - Paper Kite (2001) 4K", "2"),
        ("4", "Nothing to see", "3"),
        ("5", "EN - Loose Leaf (2003)", "77"),
        ("6", "EN - Quiet Orchard (2005)", "1"),
    ];
    if more {
        cats.push(("9", "EN | NEW"));
        films.push(("9", "EN - Late Harbour (2020)", "9"));
    }
    vec![
        list(1, Kind::Live, &[("1", "UK | KIDS"), ("2", "UK | SPORTS")], &[("1", "UK: Meadow Kids", "1"), ("2", "UK: Harbour Sport 1", "2"), ("3", "UK: Harbour Sport 2", "2")]),
        list(1, Kind::Movie, &cats, &films),
        list(2, Kind::Series, &[("1", "EN | DRAMA")], &[("1", "EN - Cellar Stories (2010)", "1")]),
    ]
}

fn catalog(limits: Limits, ages: Ages, more: bool) -> Catalog {
    let c = Catalog::new(lists(more), &CatalogOptions { adult: true, limited: Some(Limited { limits, ages: Arc::new(ages) }), ..Default::default() });
    c.prepare_search();
    c
}
fn names(c: &Catalog, kind: Kind) -> Vec<String> {
    let mut l: Vec<_> = c.list_titles(&Filter { kind, ..Default::default() }, 0, 100).0.into_iter().map(|t| t.name).collect();
    l.sort();
    l
}
fn rule(service: u16, kind: Kind, only: bool, ids: &[&str]) -> GroupLimit {
    GroupLimit { service, kind, only, ids: ids.iter().map(|x| x.to_string()).collect() }
}

#[test]
fn nothing_set_changes_nothing() {
    let all = Catalog::new(lists(true), &CatalogOptions { adult: true, ..Default::default() });
    let c = catalog(Limits::default(), Ages::default(), true);
    assert_eq!(all.categories(), c.categories());
    for k in [Kind::Live, Kind::Movie, Kind::Series] {
        assert_eq!(names(&all, k), names(&c, k));
    }
}

#[test]
fn hidden_groups_are_nowhere() {
    let c = catalog(Limits { groups: vec![rule(1, Kind::Movie, false, &["2"]), rule(1, Kind::Live, false, &["2"])], ..Default::default() }, Ages::default(), false);
    assert!(!names(&c, Kind::Movie).iter().any(|n| n.contains("Cellar")));
    assert_eq!(names(&c, Kind::Live).len(), 1);
    let found = |q: &str| c.search(q, Kinds::ALL, 50).hits.into_iter().map(|h| format!("{h:?}")).collect::<String>();
    assert!(!found("cellar door").contains("Cellar Door") && found("paper kite").contains("Paper Kite"));
    assert!(!found("harbour sport").contains("Harbour"));
    assert!(c.find_key("1:1:2").is_none() && c.find_key("1:0:2").is_none(), "nor by its key, as the history and the player ask");
    assert!(!c.categories().iter().any(|x| x.name.contains("HORROR") || x.name.contains("SPORTS")), "the group is not named");
    let kite = c.find_key("1:1:1").unwrap();
    assert_eq!((kite.versions, c.versions(kite.number, 1).len()), (1, 1), "the version in the hidden group is gone too");
    assert!(c.find_key("1:1:3").is_none());
    let f = c.front(Kind::Movie, 10);
    assert!(!format!("{f:?}").contains("Cellar"));
}

#[test]
fn only_hides_what_is_new_and_not_shows_it() {
    let only = |more| names(&catalog(Limits { groups: vec![rule(1, Kind::Movie, true, &["1"])], ..Default::default() }, Ages::default(), more), Kind::Movie);
    assert_eq!(only(false), ["Paper Kite", "Quiet Orchard"], "and nothing that has no group");
    assert_eq!(only(true), only(false));
    let not = |more| names(&catalog(Limits { groups: vec![rule(1, Kind::Movie, false, &["1"])], ..Default::default() }, Ages::default(), more), Kind::Movie);
    assert!(!not(false).contains(&"Late Harbour".into()) && not(true).contains(&"Late Harbour".into()));
    assert!(not(true).contains(&"Loose Leaf".into()));
}

#[test]
fn services() {
    let c = catalog(Limits { services: Some(vec![1]), ..Default::default() }, Ages::default(), false);
    assert!(names(&c, Kind::Series).is_empty() && c.find_key("2:2:1").is_none() && c.categories().iter().all(|x| x.service == 1));
    assert!(!format!("{:?}", c.search("cellar stories", Kinds::ALL, 50).hits).contains("Stories"));
    let none = catalog(Limits { services: Some(vec![]), ..Default::default() }, Ages::default(), false);
    assert!(names(&none, Kind::Movie).is_empty() && names(&none, Kind::Live).is_empty());
}

#[test]
fn ages() {
    let mut a = Ages::default();
    a.add("Cellar Door", 1994, 16);
    a.add("Paper Kite", 2001, 6);
    let at = |age, known_only| names(&catalog(Limits { age: Some(age), known_only, ..Default::default() }, a.clone(), false), Kind::Movie);
    assert_eq!(at(12, false), ["Loose Leaf", "Paper Kite", "Quiet Orchard"], "one that nobody knows is shown, one for adults never");
    assert_eq!(at(12, true), ["Paper Kite"]);
    assert_eq!(at(16, true), ["Cellar Door", "Paper Kite"]);
    assert_eq!(at(0, false), ["Loose Leaf", "Quiet Orchard"]);
    assert!(at(18, false).iter().any(|n| n.contains("Nothing")), "at 18 the PIN alone decides");
    let c = catalog(Limits { age: Some(12), known_only: true, ..Default::default() }, a.clone(), false);
    assert_eq!(names(&c, Kind::Live).len(), 3, "channels have no age");
    assert!(!c.categories().iter().any(|x| x.adult));
    let all = Catalog::new(lists(false), &CatalogOptions::default());
    assert_eq!(all.unknown_ages(&a), (3, 5));
}
