//! The layers of an item put together.

use crate::{Item, Layers};
use lectusplay_know::Facts;

/// The first layer that knows something wins, field by field. Numbers elsewhere and pictures are collected from all, the first layer first.
pub fn merge(l: &Layers) -> Facts {
    let mut f = (*l.hand).clone();
    for o in [&l.nfo, &l.outside, &l.plug, &l.name] {
        macro_rules! first {
            ($($x:ident)*) => { $(if f.$x.is_none() { f.$x.clone_from(&o.$x); })* };
        }
        macro_rules! full {
            ($($x:ident)*) => { $(if f.$x.is_empty() { f.$x.clone_from(&o.$x); })* };
        }
        first!(name original sort tagline about year date ended minutes age collection season number last);
        full!(genres studios countries tags trailers marks awards);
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
            if !p.lost && !f.pictures.iter().any(|x| x.look == p.look && x.at == p.at) {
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

/// What the same place says about the same title another time. What it leaves out now stays as it was. `levels`: how much of it was there and is now, see `Know::level`.
pub fn later(old: &Facts, new: Facts, levels: (u8, u8)) -> Facts {
    let (was, is) = levels;
    let mut pictures = new.pictures.clone();
    let (a, b) = if is < was { (old.clone(), new) } else { (new, old.clone()) };
    let mut f = merge(&Layers { hand: a.into(), nfo: b.into(), ..Layers::default() });
    // Those that are gone there go here too, but only when all were looked for.
    if is >= 3 && !pictures.is_empty() {
        f.pictures = std::mem::take(&mut pictures);
    }
    // One that could not be had is that also when they name it again.
    f.pictures.iter_mut().filter(|p| old.pictures.iter().any(|o| o.lost && o.at == p.at)).for_each(|p| p.lost = true);
    f
}

/// Makes `facts` anew, and gives what the item is put in order by.
pub fn finish(i: &mut Item) -> String {
    let l = &mut i.layers;
    [&mut l.hand, &mut l.nfo, &mut l.outside, &mut l.plug, &mut l.name].into_iter().for_each(crate::Layer::tidy);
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
            plug: Facts { about: s("From a plug-in."), tagline: s("Light."), ..Facts::default() }.into(),
            hand: Facts { name: s("My lamps"), ..Facts::default() }.into(),
        };
        let f = merge(&l);
        assert_eq!((f.name.as_deref(), f.about.as_deref(), f.year, f.rating, f.votes), (Some("My lamps"), Some("From the NFO."), Some(2010), Some(3.0), None));
        assert_eq!(f.tagline.as_deref(), Some("Light."), "a plug-in only fills what is missing");
        assert_eq!((f.people[0].picture.as_str(), f.ids["tmdb"].as_str(), f.ids.len()), ("x", "2", 2));
        assert_eq!(f.pictures.iter().map(|p| p.at.as_str()).collect::<Vec<_>>(), ["a", "b"]);
    }

    #[test]
    fn marks_and_awards() {
        let marks = vec![lectusplay_know::Mark { from: "A place".into(), mark: 8.0, of: 10.0, votes: 3 }];
        let awards = vec![lectusplay_know::Award { name: "A prize".into(), ..Default::default() }];
        let of = |f: Facts| Layers { outside: f.into(), nfo: Facts { about: Some("x".into()), ..Facts::default() }.into(), ..Layers::default() };
        let f = merge(&of(Facts { marks: marks.clone(), awards: awards.clone(), ..Facts::default() }));
        assert_eq!((&f.marks, &f.awards), (&marks, &awards));
        assert!(merge(&of(Facts::default())).marks.is_empty());
        // A later run that knows less takes nothing away, and one that knows more adds.
        let s = |x: &str| Some(x.to_string());
        let old = Facts { about: s("The whole story."), marks: marks.clone(), awards: awards.clone(), ..Facts::default() };
        let new = || Facts { about: s("A film."), minutes: Some(90), ..Facts::default() };
        let f = later(&old, new(), (3, 1));
        assert_eq!((&f.marks, &f.awards, f.about.as_deref(), f.minutes), (&marks, &awards, Some("The whole story."), Some(90)));
        let f = later(&old, new(), (3, 3));
        assert_eq!((&f.marks, &f.awards, f.about.as_deref()), (&marks, &awards, Some("A film.")));
    }
}
