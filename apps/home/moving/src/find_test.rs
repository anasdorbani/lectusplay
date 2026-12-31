use super::*;
use crate::theirs::What;
use lectusplay_library::know::Facts;
use lectusplay_library::{File, Layers};

fn item(n: usize, sort: Sort, name: &str, year: i32, ids: &[(&str, &str)], way: &str, size: u64) -> Item {
    let f = Facts { name: Some(name.into()), year: Some(year).filter(|y| *y > 0), ids: ids.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(), ..Facts::default() };
    let files = if way.is_empty() { vec![] } else { vec![File { way: way.into(), size, ..File::default() }] };
    Item { id: format!("{n:032x}"), sort, layers: Layers { name: f.clone().into(), ..Layers::default() }, facts: f, files, ..Item::default() }
}
fn episode(n: usize, show: usize, season: Option<i32>, number: Option<i32>, last: Option<i32>, date: &str, way: &str) -> Item {
    let mut i = item(n, Sort::Episode, "", 0, &[], way, 0);
    (i.facts.season, i.facts.number, i.facts.last, i.facts.date) = (season, number, last, Some(date.to_string()).filter(|d| !d.is_empty()));
    i.show = format!("{show:032x}");
    i
}
fn index(items: Vec<Item>) -> Index {
    let by_id = items.iter().enumerate().map(|(n, i)| (i.id.clone(), n)).collect();
    Index::new(Arc::new(Shelf { items: items.into_iter().map(Arc::new).collect(), by_id: Arc::new(by_id), ..Shelf::default() }))
}
fn film(name: &str, year: i32, ids: &[(&str, &str)], way: &str, size: u64) -> Wanted {
    Wanted { name: name.into(), year, ids: ids.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(), way: way.into(), size, ..Wanted::default() }
}
fn of(show: &str, year: i32, season: i32, number: i32, last: Option<i32>, date: &str) -> Wanted {
    let s = Wanted { what: What::Show, name: show.into(), year, ..Wanted::default() };
    Wanted { what: What::Episode, show: Some(Box::new(s)), season: Some(season).filter(|s| *s >= 0), number: Some(number).filter(|n| *n >= 0), last, date: date.into(), ..Wanted::default() }
}
/// The places of what is found.
fn at(x: &mut Index, w: &Wanted) -> Result<Vec<usize>, Why> {
    x.find(w, "").map(|l| l.iter().map(|h| h.item).collect())
}

#[test]
fn films() {
    let x = &mut index(vec![
        item(0, Sort::Movie, "The Lamp", 1931, &[], "The Lamp (1931)/film.mkv", 10),
        item(1, Sort::Movie, "The Lamp", 1955, &[("imdb", "tt5")], "The Lamp (1955)/film.mkv", 11),
        item(2, Sort::Movie, "Quiet Pond", 0, &[], "Quiet Pond.mkv", 12),
        item(3, Sort::Movie, "Le Moulin & Co", 1960, &[("tmdb", "77")], "m.mkv", 13),
        item(4, Sort::Movie, "Twice", 1940, &[("imdb", "tt9")], "a/twice.mkv", 14),
        item(5, Sort::Movie, "Twice", 1940, &[("imdb", "tt9")], "b/twice.mkv", 15),
        item(6, Sort::Movie, "Other Twice", 1940, &[], "c/x.mkv", 16),
        item(7, Sort::Movie, "Other Twice", 1940, &[], "d/x.mkv", 17),
        item(8, Sort::Video, "Birthday", 0, &[], "2020/birthday.mp4", 18),
    ]);
    // By the way of the file, whatever it is called there.
    assert_eq!(at(x, &film("Wrong", 1900, &[], "The Lamp (1955)/film.mkv", 0)), Ok(vec![1]));
    assert_eq!(at(x, &film("Wrong", 1900, &[], "the lamp (1955)/FILM.mkv", 99)), Ok(vec![1]), "another size at the same place is a better copy");
    // The name of a file alone says nothing; with its size it does.
    assert_eq!(at(x, &film("Wrong", 1900, &[], "z/film.mkv", 0)), Err(Why::Missing));
    assert!(x.wants_size(&film("Wrong", 1900, &[], "z/film.mkv", 0)));
    assert!(!x.wants_size(&film("Wrong", 1900, &[], "z/nothing.mkv", 0)));
    assert_eq!(at(x, &film("Wrong", 1900, &[], "z/film.mkv", 10)), Ok(vec![0]));
    let home = Wanted { what: What::Video, ..film("Birthday", 0, &[], "videos/2020/birthday.mp4", 0) };
    assert_eq!(at(x, &home), Ok(vec![8]));
    // By numbers, also against the year.
    assert_eq!(at(x, &film("Nothing like it", 0, &[("imdb", "TT5")], "", 0)), Ok(vec![1]));
    assert_eq!(at(x, &film("Le Moulin", 1960, &[("imdb", "tt5"), ("tmdb", "77")], "", 0)), Err(Why::Numbers));
    assert_eq!(at(x, &film("", 1940, &[("imdb", "tt9")], "", 0)), Ok(vec![4]), "the same film twice");
    // By name and year.
    assert_eq!(at(x, &film("le moulin and co.", 1960, &[], "", 0)), Ok(vec![3]));
    assert_eq!(at(x, &film("Other name", 1960, &[], "", 0)), Err(Why::Missing));
    assert_eq!(at(x, &Wanted { original: "Le Moulin & Co".into(), ..film("The Mill", 1961, &[], "", 0) }), Ok(vec![3]), "a year apart, by its own name");
    assert_eq!(at(x, &film("The Lamp", 1931, &[], "", 0)), Ok(vec![0]));
    assert_eq!(at(x, &film("The Lamp", 1940, &[], "", 0)), Err(Why::Year));
    assert_eq!(at(x, &film("The Lamp", 0, &[], "", 0)), Err(Why::Several));
    assert_eq!(at(x, &film("The Lamp", 1955, &[("imdb", "tt6")], "", 0)), Err(Why::Year), "the one of that year has another number");
    assert_eq!(at(x, &film("Quiet Pond", 1970, &[], "", 0)), Err(Why::NoYear));
    assert_eq!(at(x, &film("Twice", 1940, &[], "", 0)), Ok(vec![4]));
    assert_eq!(at(x, &film("Other Twice", 1940, &[], "", 0)), Err(Why::Several));
    assert_eq!(at(x, &film("", 0, &[], "", 0)), Err(Why::Nameless));
    // Titles in other letters are not all the same.
    assert_eq!(at(x, &film("!!!", 1931, &[], "", 0)), Err(Why::Missing));
}

#[test]
fn episodes() {
    let x = &mut index(vec![
        item(0, Sort::Show, "Night Post", 1988, &[], "", 0),
        episode(1, 0, Some(1), Some(1), None, "1988-01-01", "Night Post/Season 1/S01E01.mkv"),
        episode(2, 0, Some(1), Some(2), Some(3), "1988-01-08", "Night Post/Season 1/S01E02-03.mkv"),
        episode(3, 0, Some(1), Some(4), None, "1988-01-22", ""),
        episode(4, 0, Some(1), Some(5), None, "1988-02-22", ""),
        item(5, Sort::Show, "Night Post", 2015, &[], "", 0),
        episode(6, 5, Some(1), Some(1), None, "", "Night Post (2015)/Season 1/S01E01.mkv"),
        item(7, Sort::Show, "The Daily Lamp", 0, &[], "", 0),
        episode(8, 7, Some(2024), Some(123), None, "2024-05-03", ""),
        episode(9, 7, None, None, None, "2024-05-04", "The Daily Lamp/lamp 2024-05-04.mkv"),
        item(10, Sort::Season, "Season 9", 0, &[], "", 0),
    ]);
    assert_eq!(at(x, &of("Night Post", 1988, 1, 1, None, "")), Ok(vec![1]));
    assert_eq!(at(x, &of("Night Post", 2015, 1, 1, None, "")), Ok(vec![6]));
    assert_eq!(at(x, &of("Night Post", 0, 1, 1, None, "")), Err(Why::Several));
    assert_eq!(at(x, &of("Night Post", 1988, 2, 1, None, "")), Err(Why::Episode));
    assert_eq!(at(x, &of("Day Post", 1988, 1, 1, None, "")), Err(Why::Missing));
    let hit = |x: &mut Index, w: &Wanted| x.find(w, "").unwrap().iter().map(|h| (h.item, h.same, h.end)).collect::<Vec<_>>();
    // One of two in a file, both, and one file there that is several here.
    assert_eq!(hit(x, &of("Night Post", 1988, 1, 2, None, "")), [(2, false, false)]);
    assert_eq!(hit(x, &of("Night Post", 1988, 1, 3, None, "")), [(2, false, true)]);
    assert_eq!(hit(x, &of("Night Post", 1988, 1, 2, Some(3), "")), [(2, true, true)]);
    assert_eq!(hit(x, &of("Night Post", 1988, 1, 3, Some(5), "")), [(2, false, true), (3, false, true), (4, false, true)]);
    // Counted in another way there: the day says it is another one.
    assert_eq!(at(x, &of("Night Post", 1988, 1, 4, None, "1988-02-22")), Err(Why::Several));
    assert_eq!(at(x, &of("Night Post", 1988, 1, 4, None, "1988-01-23")), Ok(vec![3]), "a day apart is the clock");
    // The file of one episode says which show it is, and then the others are known, too.
    assert_eq!(at(x, &of("The Daily Lamp", 1999, -1, -1, None, "2024-05-03")), Err(Why::NoYear));
    let file = Wanted { way: "tv/The Daily Lamp/lamp 2024-05-04.mkv".into(), ..of("The Daily Lamp", 1999, -1, -1, None, "") };
    assert_eq!(x.find(&file, "s7").unwrap()[0].item, 9);
    assert_eq!(x.find(&of("The Daily Lamp", 1999, -1, -1, None, "2024-05-03"), "s7").unwrap()[0].item, 8);
    // "Season 1/S01E01.mkv" is in many shows.
    let other = Wanted { way: "Season 1/S01E01.mkv".into(), ..of("Harbour Lights", 1990, 1, 1, None, "") };
    assert_eq!(at(x, &other), Err(Why::Missing));
}

/// Whatever comes, it does not break.
#[test]
fn strange_things() {
    let mut odd = episode(1, 99, Some(i32::MAX), Some(i32::MAX), Some(i32::MIN), "x", "///");
    odd.parent = "loop".into();
    let x = &mut index(vec![odd, item(0, Sort::Show, "A", i32::MIN, &[], "", 0)]);
    for w in [of("A", i32::MAX, i32::MIN, i32::MAX, Some(i32::MIN), "é"), of("", 0, 0, 0, None, ""), film("A", i32::MIN, &[("imdb", "")], "\\..//", u64::MAX)] {
        let _ = x.find(&w, "");
    }
}
