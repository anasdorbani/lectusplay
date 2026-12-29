//! A service lists a show once for each language, under the name it has there: one work is one title.
use lectusplay_core::*;
use std::sync::Arc;

const CAST: &str = "Ada Marsh, Tom Reed, Lena Holt, Omar Said";

fn catalog(languages: Vec<u8>) -> Catalog {
    let cats = br#"[{"category_id":"1","category_name":"EN | DRAMA"},{"category_id":"2","category_name":"ES | SERIES"},{"category_id":"3","category_name":"TR | DIZI"}]"#;
    let pic = |size: &str, c: &str| format!("http://pics.example/{size}/{}Kq7vN2xLw9TbRz4Hc.jpg", c.repeat(3));
    let one = |name: &str, cat: u8, cover: String, cast: &str, tmdb: u32| (name.to_string(), cat, cover, cast.to_string(), tmdb);
    let mut l = vec![
        one("EN - Harbour Lights (2023)", 1, pic("w342", "a"), "", 0),
        one("ES - Luces: gente del puerto (2023)", 2, pic("w600", "a") + "?v=2", "", 0),
        one("EN - Harbour Valley (2021)", 1, String::new(), "", 4242),
        one("TR - Liman Vadisi (2021)", 3, pic("w342", "c"), "", 4242),
        one("TR - Gece Vapuru (2020)", 3, pic("w342", "d"), CAST, 0),
        one("EN - Night Ferry (2020)", 1, pic("w342", "e"), CAST, 0),
        one("EN - Fog 1 (2018)", 1, pic("w342", "g"), "", 0),
        one("EN - Fog 2 (2018)", 1, pic("w342", "g"), "", 0),
        one("EN - Dune Sea (1984)", 1, pic("w342", "h"), "", 0),
        one("EN - Dune Sea (2021)", 1, pic("w342", "h"), "", 0),
    ];
    for w in "Amber Birch Cedar Dawn Ember Fern Grove Hazel Iris Juniper Kelp Larch Maple Nettle Olive".split(' ') {
        l.push(one(&format!("EN - {w} Story (2017)"), 1, pic("w342", "z"), "", 0)); // a picture that stands for none
    }
    let rows: Vec<String> = l
        .iter()
        .enumerate()
        .map(|(i, (n, c, p, a, t))| {
            format!(
                r#"{{"num":{i},"name":"{n}","series_id":{i},"cover":"{p}","cast":"{a}","plot":"About {n}","category_id":"{c}","rating":"8"{}}}"#,
                if *t > 0 { format!(r#","tmdb":"{t}""#) } else { String::new() }
            )
        })
        .collect();
    let list = read_lists(1, Kind::Series, &cats[..], format!("[{}]", rows.join(",")).as_bytes());
    // Also as it is after a start, when it is read from the disk.
    let mut file = Vec::new();
    list.save(&mut file).unwrap();
    let list = List::load(1, &file[..]).unwrap();
    Catalog::new(vec![Arc::new(list)], &CatalogOptions { languages, ..Default::default() })
}

fn names(c: &Catalog) -> Vec<String> {
    let mut l: Vec<String> = c.list_titles(&Filter { kind: Kind::Series, ..Default::default() }, 0, 99).0.into_iter().map(|t| t.name).filter(|n| !n.ends_with(" Story")).collect();
    l.sort();
    l
}

#[test]
fn one_title_for_a_work() {
    let c = catalog(vec![1]);
    assert_eq!(names(&c), ["Dune Sea", "Dune Sea", "Fog 1", "Fog 2", "Harbour Lights", "Harbour Valley", "Night Ferry"]);
    assert_eq!(c.len(), 22, "a picture that stands for none joins nothing");
    let find = |q: &str| c.search(q, Kinds::ALL, 5).hits.first().map(|h| (h.title.name.clone(), h.level));
    assert_eq!(find("liman vadisi"), Some(("Harbour Valley".into(), 0)), "found by its other name");
    assert_eq!(find("harbour valley"), Some(("Harbour Valley".into(), 0)));
    let t = c.search("harbour valley", Kinds::ALL, 5).hits.remove(0).title;
    assert!(t.icon.unwrap().contains("Kq7v"), "the picture of the other copy");
    assert_eq!((t.versions, t.archive_days), (2, 0));
}

#[test]
fn in_the_own_language() {
    let c = catalog(vec![4, 1]);
    assert_eq!(names(&c), ["Dune Sea", "Dune Sea", "Fog 1", "Fog 2", "Harbour Valley", "Luces: gente del puerto", "Night Ferry"]);
}
