//! What is known without any key: Wikidata for the facts, Wikipedia for the story, Commons for the pictures.

use crate::ask::{Fail, Got};
use crate::data::Thing;
use crate::item::{Item, age_property};
use crate::keep::MONTH;
use crate::tidy::large;
use crate::{Award, Facts, Job, Know, Mark, Picture, Role, Sort};
use lectusplay_core::age_of;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// Said of films as if they were genres: made after a book, silent, with sound, in black and white.
const NO_GENRE: [&str; 8] = ["Q1257444", "Q52162262", "Q52207399", "Q226730", "Q848512", "Q838368", "Q24862", "Q24869"];
const AWARDS: usize = 20;
/// Few read further, and each needs a picture.
const CAST: usize = 24;

/// "drama film" is "Drama", "film d'horreur" is "Horreur".
fn genre(name: &str) -> String {
    let mut n = name.trim();
    for end in [" film", " television series", " tv series", " television program"] {
        n = n.strip_suffix(end).unwrap_or(n);
    }
    for start in [
        "film ou téléfilm d'",
        "film ou téléfilm ",
        "film d'",
        "film d’",
        "film de ",
        "film ",
        "cinéma d'",
        "cinéma de ",
        "série télévisée d'",
        "série télévisée de ",
        "cine de ",
        "película de ",
        "filme de ",
    ] {
        n = n.strip_prefix(start).unwrap_or(n);
    }
    large(n)
}

/// How a mark is written on a screen: "FSK 12", "PG-13", "15"; "" for what says nothing.
fn age(name: &str) -> String {
    let n = name.trim_end_matches(" certificate");
    let s = match n {
        "no age restriction" => "TP",
        _ if n.contains("under twelve") => "12",
        _ if n.contains("under sixteen") => "16",
        _ if n.contains("under eighteen") => "18",
        _ => n,
    };
    if s.len() < 12 && age_of(s).is_some() { s.into() } else { String::new() }
}

/// What it won and was named for: the number, the year, and whether it won.
fn awards(i: &Item) -> Vec<(&str, i32, bool)> {
    let mut l: Vec<(&str, i32, bool)> = vec![];
    for (p, won) in [("P166", true), ("P1411", false)] {
        for c in i.every(p) {
            let a = (c.value.as_str(), c.when.get(..4).and_then(|y| y.parse().ok()).unwrap_or(0));
            if !l.iter().any(|x| (x.0, x.1) == a) {
                l.push((a.0, a.1, won));
            }
        }
    }
    l.sort_by_key(|a| (!a.2, std::cmp::Reverse(a.1)));
    l.truncate(AWARDS);
    l
}
/// The newest mark of each place, only when it says out of how many.
fn given(i: &Item) -> Vec<Mark> {
    let mut l: Vec<(&str, Mark)> = vec![];
    for c in i.every("P444") {
        let v = c.value.replace(' ', "").replace(',', ".");
        let (from, end, of) = match c.part.as_str() {
            "Q105584" => ("Rotten Tomatoes", "%", 100.0),
            "Q150248" => ("Metacritic", "/100", 100.0),
            "Q37312" => ("IMDb", "/10", 10.0),
            _ => continue,
        };
        let Some(mark) = v.strip_suffix(end).and_then(|n| n.parse::<f32>().ok()).filter(|n| (0.0..=of).contains(n)) else { continue };
        let new = Mark { from: from.into(), mark, of, votes: 0 };
        match l.iter_mut().find(|x| x.1.from == from) {
            Some(x) if x.0 < c.when.as_str() => *x = (&c.when, new),
            Some(_) => {}
            None => l.push((&c.when, new)),
        }
    }
    l.into_iter().map(|x| x.1).collect()
}

/// Which items its names have to be fetched of.
fn parts(i: &Item) -> Vec<String> {
    let mut l: Vec<&str> = vec![];
    for (p, most) in [("P57", 5), ("P170", 5), ("P58", 5), ("P162", 3), ("P1431", 3), ("P86", 3), ("P136", 10), ("P495", 5), ("P272", 4), ("P449", 2), ("P750", 2), ("P179", 2)] {
        l.extend(i.all(p).into_iter().take(most).map(|c| c.value.as_str()));
    }
    l.extend(awards(i).into_iter().map(|a| a.0));
    l.extend(cast(i).into_iter().flat_map(|c| [c.value.as_str(), c.part.as_str()]));
    l.into_iter().filter(|v| v.starts_with('Q') && v[1..].bytes().all(|b| b.is_ascii_digit()) && v.len() > 1).map(String::from).collect()
}
/// Its marks of age, as they are now: the owner's country first, then the United States.
fn marks<'a>(i: &'a Item, ages: &'a str) -> impl Iterator<Item = &'a str> {
    [ages, age_property("US")].into_iter().filter_map(|p| i.all(p).last().map(|c| c.value.as_str()))
}
fn cast(i: &Item) -> Vec<&crate::item::Claim> {
    let l = i.every("P161");
    let mut had = HashSet::new();
    l.iter().chain(i.every("P725")).filter(|c| had.insert(&c.value)).take(CAST).collect()
}

struct Around<'a> {
    things: &'a HashMap<String, Thing>,
    faces: &'a HashMap<String, Picture>,
    /// Their names in English, for the marks of age.
    marks: &'a HashMap<String, Thing>,
    language: &'a str,
    ages: &'a str,
}

fn facts(sort: Sort, i: &Item, a: &Around, pictures: Vec<Picture>, story: String) -> Facts {
    let name = |q: &str| a.things.get(q).map(|t| t.name.clone()).filter(|n| !n.is_empty());
    let names = |p: &str, most: usize| -> Vec<String> { i.all(p).into_iter().filter_map(|c| name(&c.value)).take(most).collect() };
    let role = |q: &str, part: &str, job: Job| {
        let face = a.faces.get(&a.things.get(q)?.file);
        let part = if part.starts_with('Q') && part[1..].bytes().all(|b| b.is_ascii_digit()) { name(part).unwrap_or_default() } else { part.to_string() };
        Some(Role { name: name(q)?, part, job, picture: face.map(|p| p.at.clone()).unwrap_or_default(), credit: face.map(|p| p.credit.clone()).unwrap_or_default(), id: String::new() })
    };
    let show = sort == Sort::Show;
    let mut people = vec![];
    for (p, job, most) in [("P170", Job::Creator, 5), ("P57", Job::Director, 5), ("P58", Job::Writer, 5)] {
        // Of a film that is who had the idea for the book.
        if show || job != Job::Creator {
            people.extend(i.all(p).into_iter().take(most).filter_map(|c| role(&c.value, "", job)));
        }
    }
    people.extend(cast(i).into_iter().filter_map(|c| role(&c.value, &c.part, Job::Actor)));
    for (p, job) in [("P162", Job::Producer), ("P1431", Job::Producer), ("P86", Job::Composer)] {
        people.extend(i.all(p).into_iter().take(3).filter_map(|c| role(&c.value, "", job)));
    }
    let mut genres: Vec<String> = vec![];
    for c in i.all("P136").into_iter().filter(|c| !NO_GENRE.contains(&c.value.as_str())) {
        let g = name(&c.value).map(|n| genre(&n)).unwrap_or_default();
        if !g.is_empty() && !genres.contains(&g) && genres.len() < 5 {
            genres.push(g);
        }
    }
    let mut studios = names("P272", 4);
    if show || studios.is_empty() {
        studios = [names(if show { "P449" } else { "P750" }, 2), studios].concat();
    }
    let ids = [
        ("wikidata", Some(i.key.as_str())),
        ("imdb", i.one("P345")),
        ("tmdb", i.one(if show { "P4983" } else { "P4947" })),
        ("tvdb", i.one(if show { "P4835" } else { "P12196" })),
        ("tvmaze", i.one("P8600")),
    ];
    let mut from = vec!["Wikidata".to_string()];
    if !story.is_empty() {
        from.push("Wikipedia (CC BY-SA)".into());
    }
    if !pictures.is_empty() || people.iter().any(|p| !p.picture.is_empty()) {
        from.push("Wikimedia Commons".into());
    }
    let some = |s: &str| Some(s.to_string()).filter(|s| !s.is_empty());
    Facts {
        name: some(i.name(a.language)),
        original: i.original().and_then(some),
        about: some(&story),
        year: Some(i.year(sort)).filter(|y| *y > 0),
        date: i.date(sort),
        ended: if show { i.all("P582").iter().map(|c| c.value.clone()).max() } else { None },
        minutes: i.one("P2047").and_then(|m| m.parse().ok()),
        age: marks(i, a.ages).filter_map(|q| a.marks.get(q)).map(|t| age(&t.name)).find(|n| !n.is_empty()),
        marks: given(i),
        awards: awards(i).into_iter().filter_map(|(q, year, won)| Some(Award { name: name(q)?, year, won })).collect(),
        genres,
        studios,
        countries: names("P495", 5),
        people,
        ids: ids.into_iter().filter_map(|(k, v)| Some((k.to_string(), v?.to_string()))).collect(),
        pictures,
        collection: if show { None } else { i.all("P179").into_iter().find_map(|c| Some((name(&c.value)?, c.value.clone()))) },
        trailers: i.every("P1651").iter().filter(|c| c.part == "trailer").take(2).map(|c| format!("https://www.youtube.com/watch?v={}", crate::tidy::enc(&c.value))).collect(),
        from,
        ..Default::default()
    }
}

impl Know {
    fn open_key(&self, sort: Sort, key: &str) -> String {
        let (l, c) = self.place();
        format!("open/facts3/{sort:?}/{key}/{l}/{c}")
    }
    /// What is kept of an item, and at which level.
    pub(crate) fn open_had(&self, sort: Sort, key: &str) -> Option<(u8, Facts)> {
        let s = self.keep.get(&self.open_key(sort, key), MONTH)?;
        let level = s.bytes().next()?.checked_sub(b'0')?;
        Some((level, serde_json::from_str(s.get(1..)?).ok()?))
    }

    /// These items with few questions, at this level at least: 1 what the items say by themselves, how the article begins, and their own pictures, about six questions for fifty;
    /// 2 also names of people and genres, and posters from the categories; 3 also faces, and longer searches for what is still missing.
    /// Each level is kept at once, so nothing is asked again when the next one fails.
    pub(crate) fn open_many(&self, sort: Sort, keys: &[String], level: u8) -> Got<HashMap<String, Facts>> {
        let (language, country) = self.place();
        let mut o = HashMap::new();
        let (mut ask, mut least) = (vec![], level);
        for k in keys {
            let had = self.open_had(sort, k);
            match had {
                Some((l, f)) if l >= level => drop(o.insert(k.clone(), f)),
                _ => {
                    least = least.min(had.map_or(1, |h| h.0 + 1));
                    ask.push(k.clone());
                }
            }
        }
        if ask.is_empty() {
            return Ok(o);
        }
        let had = self.items(&ask)?;
        let items: Vec<(&String, &Arc<Item>)> = ask.iter().filter_map(|k| Some((k, had.get(k)?))).collect();
        for level in least..=level {
            for (k, f) in self.open_level(sort, &items, level, &language, &country)? {
                self.keep.put(&self.open_key(sort, &k), &format!("{level}{}", serde_json::to_string(&f).unwrap_or_default()));
                o.insert(k, f);
            }
        }
        Ok(o)
    }
    fn open_level(&self, sort: Sort, items: &[(&String, &Arc<Item>)], level: u8, language: &str, country: &str) -> Got<Vec<(String, Facts)>> {
        let ages = age_property(country);
        let (mut things, mut rated, mut faces) = (HashMap::new(), HashMap::new(), HashMap::new());
        if level >= 2 {
            let mut keys: Vec<String> = items.iter().flat_map(|(_, i)| parts(i)).collect();
            let ages: Vec<String> = items.iter().flat_map(|(_, i)| marks(i, ages)).map(String::from).collect();
            if language == "en" {
                keys.extend(ages.iter().cloned());
            }
            things = self.things(language, &keys)?;
            rated = self.things("en", &ages)?;
        }
        if level >= 3 {
            let people = items.iter().flat_map(|(_, i)| {
                let l = ["P57", "P170", "P58", "P162", "P1431", "P86"].into_iter().flat_map(|p| i.all(p).into_iter().take(5));
                l.chain(cast(i)).filter_map(|c| things.get(&c.value)).map(|t| t.file.clone()).filter(|f| !f.is_empty()).collect::<Vec<_>>()
            });
            faces = self.portraits(&people.collect::<Vec<_>>())?;
        }
        let stories = self.stories(items, language, level)?;
        let posters = self.posters(&items.iter().map(|(_, i)| (&***i, i.year(sort))).collect::<Vec<_>>(), level)?;
        let around = Around { things: &things, faces: &faces, marks: &rated, language, ages };
        let mut o = vec![];
        for (((k, i), pictures), story) in items.iter().zip(posters).zip(stories) {
            let mut f = facts(sort, i, &around, pictures, story);
            // Better a sentence than nothing.
            if f.about.is_none() {
                f.about = Some(large(&i.described(language))).filter(|s| !s.is_empty());
            }
            o.push((k.to_string(), f));
        }
        Ok(o)
    }
    /// The stories in the owner's language, otherwise in English: how the article begins, and at level 3 the whole one where that is short.
    fn stories(&self, items: &[(&String, &Arc<Item>)], language: &str, level: u8) -> Got<Vec<String>> {
        let own = if language == "nb" { "no" } else { language };
        let page = |i: &Item| [own, "en"].into_iter().find_map(|l| Some((l.to_string(), i.pages.get(l)?.clone())));
        let pages: Vec<Option<(String, String)>> = items.iter().map(|(_, i)| page(i)).collect();
        let mut begin = HashMap::new();
        for l in if own == "en" { vec!["en"] } else { vec![own, "en"] } {
            let of: Vec<String> = pages.iter().flatten().filter(|p| p.0 == l).map(|p| p.1.clone()).collect();
            let got = match self.beginnings(l, &of) {
                // The sentence of Wikidata is there, and the next level asks again.
                Err(Fail::Down(_) | Fail::Rests(_)) if level < 2 => HashMap::new(),
                r => r?,
            };
            begin.insert(l.to_string(), got);
        }
        pages
            .iter()
            .map(|p| {
                let Some((l, p)) = p else { return Ok(String::new()) };
                let s = begin[l].get(p).cloned().unwrap_or_default();
                let whole = if level >= 3 && s.chars().count() < crate::wiki::SHORT { self.story(l, p)? } else { String::new() };
                Ok(if whole.is_empty() { s } else { whole })
            })
            .collect()
    }
    pub(crate) fn open_facts(&self, sort: Sort, key: &str, level: u8) -> Got<Facts> {
        self.open_many(sort, &[key.to_string()], level)?.remove(key).ok_or(Fail::Gone)
    }

    /// A series of films, by its number at Wikidata.
    pub(crate) fn open_set(&self, key: &str, level: u8) -> Got<Facts> {
        let mut f = self.open_facts(Sort::Collection, key, level)?;
        f.people.clear();
        Ok(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words() {
        assert_eq!(
            ["drama film", "film d'horreur", "science fiction film", "Heimatfilm", "drame", "film ou téléfilm d'horreur"].map(genre),
            ["Drama", "Horreur", "Science fiction", "Heimatfilm", "Drame", "Horreur"]
        );
        assert_eq!(["FSK 12", "PG-13", "15 certificate", "no age restriction", "no minors under twelve", "Rejected", "warning"].map(age), ["FSK 12", "PG-13", "15", "TP", "12", "", ""]);
    }
}
