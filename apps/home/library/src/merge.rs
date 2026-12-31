//! The layers of an item put together.

use crate::{Item, Layers};
use lectusplay_know::Facts;

/// The first layer that knows something wins, field by field. Numbers elsewhere and pictures are collected from all, the first layer first.
pub fn merge(l: &Layers) -> Facts {
    let mut f = (*l.hand).clone();
    for o in [&l.nfo, &l.outside, &l.name] {
        macro_rules! first {
            ($($x:ident)*) => { $(if f.$x.is_none() { f.$x.clone_from(&o.$x); })* };
        }
        macro_rules! full {
            ($($x:ident)*) => { $(if f.$x.is_empty() { f.$x.clone_from(&o.$x); })* };
        }
        first!(name original sort tagline about year date ended minutes age collection season number last);
        full!(genres studios countries tags trailers);
        // How many voted belongs to the rating.
        if f.rating.is_none() {
            (f.rating, f.votes) = (o.rating, o.votes);
        }
        if f.people.is_empty() {
            f.people.clone_from(&o.people);
        } else {
            // An NFO has names without faces.
            for p in f.people.iter_mut().filter(|p| p.picture.is_empty()) {
                if let Some(x) = o.people.iter().find(|x| x.name == p.name && !x.picture.is_empty()) {
                    (p.picture, p.credit) = (x.picture.clone(), x.credit.clone());
                }
            }
        }
        for (k, v) in &o.ids {
            f.ids.entry(k.clone()).or_insert_with(|| v.clone());
        }
        for p in &o.pictures {
            if !f.pictures.iter().any(|x| x.look == p.look && x.at == p.at) {
                f.pictures.push(p.clone());
            }
        }
        for x in &o.from {
            if !f.from.contains(x) {
                f.from.push(x.clone());
            }
        }
    }
    f
}

/// Makes `facts` anew, and gives what the item is put in order by.
pub fn finish(i: &mut Item) -> String {
    let l = &mut i.layers;
    [&mut l.hand, &mut l.nfo, &mut l.outside, &mut l.name].into_iter().for_each(crate::Layer::tidy);
    i.facts = merge(l);
    crate::names::order(i.facts.sort.as_deref().unwrap_or(i.name()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use lectusplay_know::{Look, Picture, Role};

    #[test]
    fn the_first_that_knows() {
        let s = |x: &str| Some(x.to_string());
        let pic = |a: &str| Picture { look: Look::Poster, at: a.into(), ..Picture::default() };
        let who = |p: &str| Role { name: "Ada Example".into(), picture: p.into(), ..Role::default() };
        let l = Layers {
            name: Facts { name: s("lamps"), year: Some(2010), ..Facts::default() }.into(),
            outside: Facts {
                name: s("Lamps"),
                about: s("Of lamps."),
                rating: Some(7.0),
                votes: Some(5),
                people: vec![who("x")],
                pictures: vec![pic("b")],
                ids: [("tmdb".into(), "1".into())].into(),
                ..Facts::default()
            }
            .into(),
            nfo: Facts {
                about: s("From the NFO."),
                rating: Some(3.0),
                people: vec![who("")],
                pictures: vec![pic("a")],
                ids: [("tmdb".into(), "2".into()), ("imdb".into(), "tt1".into())].into(),
                ..Facts::default()
            }
            .into(),
            hand: Facts { name: s("My lamps"), ..Facts::default() }.into(),
        };
        let f = merge(&l);
        assert_eq!((f.name.as_deref(), f.about.as_deref(), f.year, f.rating, f.votes), (Some("My lamps"), Some("From the NFO."), Some(2010), Some(3.0), None));
        assert_eq!((f.people[0].picture.as_str(), f.ids["tmdb"].as_str(), f.ids.len()), ("x", "2", 2));
        assert_eq!(f.pictures.iter().map(|p| p.at.as_str()).collect::<Vec<_>>(), ["a", "b"]);
    }
}
