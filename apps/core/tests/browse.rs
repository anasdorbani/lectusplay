use lectusplay_core::*;
use std::sync::Arc;

fn catalog() -> Catalog {
    let cats = br#"[{"category_id":"1","category_name":"EN | NETFLIX COMEDY"},{"category_id":"2","category_name":"FR | HORREUR"},{"category_id":"3","category_name":"XXX ADULT"}]"#;
    let mut t = String::from("[");
    for i in 0..30 {
        let (cat, name) = match i {
            0..=11 => (
                1,
                format!(
                    "EN - Lantern Night {} ({}) {}",
                    ["One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine", "Ten", "Eleven", "Twelve"][i],
                    2010 + i,
                    if i % 2 == 0 { "4K" } else { "HD" }
                ),
            ),
            12..=27 => (
                2,
                format!(
                    "FR - Marsh House {} (199{}) FHD",
                    ["Copper", "Garden", "Island", "Paper", "Glass", "Violet", "Hollow", "Amber", "Falcon", "Quarry", "Velvet", "Thunder", "Canyon", "Ribbon", "Cellar", "Compass"][i - 12],
                    i % 10
                ),
            ),
            _ => (3, format!("Nothing to see {i}")),
        };
        t += &format!(r#"{}{{"num":{i},"name":"{name}","stream_id":{i},"rating":"{}","added":"{}","category_id":"{cat}"}}"#, if i == 0 { "" } else { "," }, 4 + i % 5, 1700000000 + i);
    }
    t += "]";
    Catalog::new(vec![Arc::new(read_lists(1, Kind::Movie, &cats[..], t.as_bytes()))], &CatalogOptions::default())
}

#[test]
fn filters() {
    let c = catalog();
    let f = Filter { kind: Kind::Movie, order: Order::Newest, ..Default::default() };
    let count = |f: &Filter, x: Fits| c.browse(f, &x, 0, 100).1;
    assert_eq!(count(&f, Fits::default()), 28, "and nothing for adults");
    assert_eq!(count(&f, Fits { quality: 1, ..Default::default() }), 6);
    assert_eq!(count(&f, Fits { quality: 2, ..Default::default() }), 28);
    assert_eq!(count(&f, Fits { year: 1, ..Default::default() }), 2);
    assert_eq!(count(&f, Fits { year: 2, ..Default::default() }), 10);
    assert_eq!(count(&f, Fits { year: 4, ..Default::default() }), 16);
    let french = LANGUAGES.iter().position(|l| *l == "French").map(|l| l as u8);
    assert_eq!(count(&Filter { language: french, ..f.clone() }, Fits::default()), 16);
    assert_eq!(count(&Filter { language: french, ..f.clone() }, Fits { quality: 1, ..Default::default() }), 0, "in one version");
    let (l, n) = c.browse(&f, &Fits { rating: 3, ..Default::default() }, 1, 2);
    assert!(n == 5 && l.len() == 2 && l.iter().all(|t| t.rating >= 8.0) && l[0].added > l[1].added);
}

#[test]
fn rows() {
    let c = catalog();
    let f = c.front(Kind::Movie, 10);
    assert!(f.rated.len() == 10 && f.rated.windows(2).all(|w| w[0].rating >= w[1].rating));
    assert!(f.newest.windows(2).all(|w| w[0].added >= w[1].added));
    let names: Vec<_> = f.genres.iter().map(|g| (GENRES[g.0 as usize], g.1)).collect();
    assert!(names.contains(&("Comedy", 12)) && names.contains(&("Horror", 16)), "{names:?}");
    assert!(f.genres[0].1 >= f.genres[1].1);
    assert_eq!(f.languages.iter().map(|l| (LANGUAGES[l.0 as usize], l.1)).collect::<Vec<_>>(), [("French", 16), ("English", 12)]);
}

#[test]
fn for_you() {
    let c = catalog();
    let one = c.find_key("1:1:3").unwrap().number;
    let l = c.for_you(&[one], Kind::Movie, 11);
    assert!(l.iter().all(|t| t.number != one));
    assert!(l.iter().take(11).all(|t| t.name.starts_with("Lantern")), "the same kind and language first");
    assert!(c.for_you(&[], Kind::Movie, 10).is_empty() && c.for_you(&[u32::MAX], Kind::Movie, 10).is_empty());
}
