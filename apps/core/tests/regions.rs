//! The languages of channels, from a list to the chips.
use lectusplay_core::*;
use std::sync::Arc;

fn catalog() -> Catalog {
    let cats = r#"[{"category_id":"1","category_name":"FR | SPORTS"},{"category_id":"2","category_name":"🇮🇹 Cinema"},{"category_id":"3","category_name":"News"},{"category_id":"4","category_name":"Canada"},{"category_id":"5","category_name":"XXX Adults"}]"#;
    let names = [("FR: Stade Un", 1), ("Stade Deux", 1), ("EN: Pitch One", 1), ("Kino", 2), ("Harbour News", 3), ("قناة الميناء", 3), ("Nordlicht Deutschland", 3), ("Maple", 4), ("DE: Late", 5)];
    let rows: Vec<String> = names.iter().enumerate().map(|(i, (n, c))| format!(r#"{{"num":{i},"name":"{n}","stream_id":{},"category_id":"{c}"}}"#, i + 1)).collect();
    let l = read_lists(1, Kind::Live, cats.as_bytes(), format!("[{}]", rows.join(",")).as_bytes());
    Catalog::new(vec![Arc::new(l)], &CatalogOptions::default())
}

#[test]
fn chips() {
    let c = catalog();
    let of = |own: &[&str]| c.regions(&own_languages(&own.iter().map(|s| s.to_string()).collect::<Vec<_>>())).into_iter().map(|(l, n)| format!("{} {n}", region_name(l))).collect::<Vec<_>>();
    assert_eq!(of(&[]), ["English 2", "French 2", "Arabic 1", "German 1", "Italian 1"]);
    assert_eq!(of(&["it-IT", "ko", "ar"])[..3], ["Italian 1", "Arabic 1", "English 2"]);
    let french = own_languages(&["fr".into()])[0];
    let l = c.list_titles(&Filter { language: Some(french), ..Filter::default() }, 0, 9).0;
    assert_eq!(l.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["Stade Un", "Stade Deux"]);
    assert!(Catalog::new(vec![], &CatalogOptions::default()).regions(&[]).is_empty());
}
