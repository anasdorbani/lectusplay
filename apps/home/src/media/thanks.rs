//! Whom to thank for an item asked for alone: who knows the facts, and who made the pictures that a licence wants named (docs/library.md).

use super::ask::Made;
use super::item::{BACKDROPS, LOOKS};
use super::music::above;
use super::shelf::{Index, named};
use super::who::May;
use lectusplay_library::Item;
use lectusplay_library::know::Look;

pub fn tell(x: &Index, may: &May, o: &mut Made, i: &Item) {
    if !i.facts.from.is_empty() {
        o.put("LectusFrom", i.facts.from.clone());
    }
    let mut l = vec![];
    pictures(&mut l, i, "");
    // An app shows those of the show and of the album, too.
    for up in [x.show(i).map(|s| &**s), above(x, i), x.shelf.find(&i.parent).map(|p| &**p).filter(|_| !i.parent.is_empty())].into_iter().flatten().filter(|p| p.id != i.id) {
        pictures(&mut l, &may.cut(x, up), up.name());
    }
    for r in &i.facts.people {
        // The face that is shown is the same in every film.
        if let Some(p) = x.people().get(&named("person", &r.name)).filter(|p| may.picture(x, false, &p.picture)) {
            add(&mut l, &p.name, &p.credit);
        }
    }
    if !l.is_empty() {
        o.put("LectusCredits", l);
    }
}

/// Only those that are given out: one of each, and the backdrops. `of` is whose they are when not the item's own.
fn pictures(l: &mut Vec<String>, i: &Item, of: &str) {
    for (look, name) in LOOKS {
        let most = if look == Look::Backdrop { BACKDROPS } else { 1 };
        let name = if look == Look::Poster { "Poster" } else { name };
        for p in i.facts.pictures.iter().filter(|p| p.look == look).take(most) {
            add(l, &if of.is_empty() { name.to_string() } else { format!("{name} of {of}") }, &p.credit);
        }
    }
}
fn add(l: &mut Vec<String>, what: &str, credit: &str) {
    let line = format!("{what}: {}", credit.trim());
    if !credit.trim().is_empty() && !l.contains(&line) {
        l.push(line);
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{At, id, items, picture};
    use lectusplay_library::know::Picture;
    use serde_json::{Value, json};

    #[test]
    fn makers_are_named() {
        let of = |look, at: &str, credit: &str| Picture { credit: credit.into(), ..picture(look, at) };
        let mut l = items();
        let gate = l.iter_mut().find(|i| i.id == id("gate.mkv")).unwrap();
        // The second poster is shown nowhere.
        gate.facts.pictures =
            vec![of(super::Look::Poster, "a", "Eve Hill, CC BY 4.0"), of(super::Look::Poster, "b", "Nobody"), of(super::Look::Backdrop, "c", ""), of(super::Look::Backdrop, "d", "Public domain")];
        gate.facts.people[0].credit = "Tom Reed, CC BY-SA 3.0".into();
        l.iter_mut().find(|i| i.id == id("Lanterns")).unwrap().facts.pictures = vec![of(super::Look::Poster, "e", "Kay, CC0")];
        let h = At::open("thanks", l, false);
        let t = h.home.keep.join("", "", "00112233aabbccdd", "TV", "tv").unwrap();
        let of = |what: &str| h.get(&format!("/Items/{what}"), &t);
        let film = of(&id("gate.mkv"));
        assert_eq!((&film["LectusFrom"], &film["LectusCredits"]), (&json!(["TMDB"]), &json!(["Poster: Eve Hill, CC BY 4.0", "Backdrop: Public domain", "Ann Ode: Tom Reed, CC BY-SA 3.0"])));
        assert_eq!(of(&id("Part 1.1"))["LectusCredits"], json!(["Poster of Lanterns: Kay, CC0"]));
        let face = film["People"][0]["Id"].as_str().unwrap();
        assert_eq!(of(face)["LectusCredits"], json!(["Ann Ode: Tom Reed, CC BY-SA 3.0"]));
        let river = of(&id("river.mkv"));
        assert!(river["LectusFrom"] == Value::Null && !h.get("/Items?recursive=true", &t).to_string().contains("LectusCredits"));
    }
}
