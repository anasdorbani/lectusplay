//! Wikidata: which films and shows there are, and what they are made of. It is asked with the same questions as its own pages, many at once.

use crate::ask::{Fail, Got, Place};
use crate::item::{Item, kinds};
use crate::keep::MONTH;
use crate::sure::{Candidate, is_sure, judge};
use crate::tidy::{enc, head, words};
use crate::{Found, Know, Look, Sort};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;

/// As many as Wikimedia answers at once.
pub const MANY: usize = 50;

/// The name of a person, a genre or a place, and the file of its picture at Commons.
#[derive(Clone, Debug, Default)]
pub struct Thing {
    pub name: String,
    pub file: String,
}

/// A word for the search, without the signs that mean something to it.
fn asked(name: &str) -> String {
    let l: String = name.to_lowercase().chars().map(|c| if c.is_alphanumeric() || c == '\'' { c } else { ' ' }).collect();
    l.split_whitespace().take(20).collect::<Vec<_>>().join(" ")
}
/// Other ways to write it, for when nothing sure was found: without the subtitle, and II for 2 or 2 for II.
fn others(name: &str) -> Vec<String> {
    const SAME: [(&str, &str); 7] = [("2", "ii"), ("3", "iii"), ("4", "iv"), ("5", "v"), ("6", "vi"), ("7", "vii"), ("8", "viii")];
    let mut l: Vec<String> = head(name).map(String::from).into_iter().collect();
    let w = words(name);
    let turned: Vec<&str> = w
        .iter()
        .enumerate()
        .map(|(i, w)| {
            SAME.iter()
                .filter(|_| i > 0)
                .find_map(|s| {
                    if s.0 == w {
                        Some(s.1)
                    } else if s.1 == w {
                        Some(s.0)
                    } else {
                        None
                    }
                })
                .unwrap_or(w)
        })
        .collect();
    if turned != w {
        l.push(turned.join(" "));
    }
    l
}

impl Know {
    pub(crate) fn wikidata(&self, question: &str) -> Got<Value> {
        self.wiki_json(&format!("{}/w/api.php?format=json&formatversion=2&{question}", self.at("wikidata", "https://www.wikidata.org")))
    }
    /// An answer of any wiki; what it calls an error there is one here. Its search is too busy for about one question in ten, and answers the next time.
    pub(crate) fn wiki_json(&self, url: &str) -> Got<Value> {
        for again in 0..3 {
            let j = self.json(Place::Wiki, url, &[])?;
            match j["error"]["code"].as_str() {
                None => return Ok(j),
                Some("no-such-entity" | "missingtitle" | "invalidtitle" | "invalidcategory") => return Err(Fail::Gone),
                // Anything else says nothing about what was asked.
                Some(_) if again < 2 => self.asker.pause(5 << again)?,
                Some(_) => {}
            }
        }
        Err(Fail::Down(Place::Wiki))
    }

    fn look(&self, question: &str, most: usize) -> Got<Vec<String>> {
        let j = self.wikidata(&format!("action=query&list=search&srprop=&srlimit={most}&srsearch={}", enc(question)))?;
        let l = &j["query"]["search"];
        // A search that ran out of time finds nothing and only warns.
        if l.as_array().is_none_or(|l| l.is_empty()) && !j["warnings"].is_null() {
            return Err(Fail::Down(Place::Wiki));
        }
        Ok(l.as_array().into_iter().flatten().filter_map(|x| x["title"].as_str()).map(String::from).collect())
    }
    fn look_name(&self, sort: Sort, name: &str, most: usize) -> Got<Vec<String>> {
        let name = asked(name);
        if name.is_empty() {
            return Ok(vec![]);
        }
        let kinds = kinds(sort).iter().map(|k| format!("P31={k}")).collect::<Vec<_>>().join("|");
        let s = self.kept(&format!("open/look/{sort:?}/{most}/{name}"), crate::keep::WEEK, || Ok(self.look(&format!("{name} haswbstatement:{kinds}"), most)?.join(" ")))?;
        Ok(s.split(' ').filter(|s| !s.is_empty()).map(String::from).collect())
    }
    /// The one with this number elsewhere, or "".
    pub(crate) fn with_id(&self, property: &str, id: &str) -> Got<String> {
        if id.is_empty() || id.len() > 20 || !id.bytes().all(|b| b.is_ascii_alphanumeric()) {
            return Ok(String::new());
        }
        self.kept(&format!("open/id/{property}/{id}"), MONTH, || Ok(self.look(&format!("haswbstatement:{property}={id}"), 1)?.pop().unwrap_or_default()))
    }

    /// These items, from what was asked a moment ago or all at once.
    pub(crate) fn items(&self, keys: &[String]) -> Got<HashMap<String, Arc<Item>>> {
        let mut o = HashMap::new();
        let mut ask = vec![];
        {
            let had = self.items.lock().unwrap_or_else(|e| e.into_inner());
            for k in keys {
                match had.get(k) {
                    Some(i) => drop(o.insert(k.clone(), i.clone())),
                    None if !ask.contains(k) && k.len() < 20 && k.strip_prefix('Q').is_some_and(|n| n.bytes().all(|b| b.is_ascii_digit())) => ask.push(k.clone()),
                    None => {}
                }
            }
        }
        for l in ask.chunks(MANY) {
            let j = match self.wikidata(&format!("action=wbgetentities&props=labels%7Cdescriptions%7Caliases%7Cclaims%7Csitelinks&ids={}", l.join("%7C"))) {
                // One that does not exist spoils the answer for all.
                Err(Fail::Gone) if l.len() > 1 => {
                    for k in l {
                        o.extend(self.items(std::slice::from_ref(k))?);
                    }
                    continue;
                }
                Err(Fail::Gone) => continue,
                j => j?,
            };
            let mut had = self.items.lock().unwrap_or_else(|e| e.into_inner());
            if had.len() > 1000 {
                had.clear();
            }
            for (k, v) in j["entities"].as_object().into_iter().flatten() {
                if let Some(i) = Item::read(v).map(Arc::new) {
                    had.insert(k.clone(), i.clone());
                    o.insert(k.clone(), i);
                }
            }
        }
        Ok(o)
    }
    pub(crate) fn item(&self, key: &str) -> Got<Arc<Item>> {
        self.items(&[key.to_string()])?.remove(key).ok_or(Fail::Gone)
    }

    fn candidate(&self, sort: Sort, i: &Item) -> Candidate {
        let (l, _) = self.place();
        let found = Found {
            from: "wikidata".into(),
            key: i.key.clone(),
            name: i.name(&l).into(),
            original: i.original().unwrap_or("").into(),
            year: i.year(sort),
            about: i.described(&l),
            ..Default::default()
        };
        Candidate { found, names: i.names.clone(), known: i.known }
    }
    fn judged(&self, sort: Sort, name: &str, year: i32, keys: &[String]) -> Got<Vec<Found>> {
        let items = self.items(keys)?;
        Ok(judge(name, year, keys.iter().filter_map(|k| items.get(k)).filter(|i| i.is(sort)).map(|i| self.candidate(sort, i)).collect()))
    }

    /// What Wikidata has under this name, the best first.
    pub(crate) fn data_search(&self, sort: Sort, name: &str, year: i32, most: usize) -> Got<Vec<Found>> {
        let mut keys = self.look_name(sort, name, most)?;
        let mut l = self.judged(sort, name, year, &keys)?;
        for n in others(name) {
            if is_sure(&l) {
                break;
            }
            for k in self.look_name(sort, &n, most)? {
                if !keys.contains(&k) {
                    keys.push(k);
                }
            }
            l = self.judged(sort, name, year, &keys)?;
        }
        Ok(l)
    }

    /// Small posters for a list to choose from.
    pub(crate) fn data_pictures(&self, l: &mut [Found]) -> Got<()> {
        let items = self.items(&l.iter().map(|f| f.key.clone()).collect::<Vec<_>>())?;
        let of: Vec<(&Item, i32)> = l.iter().filter_map(|f| Some((&**items.get(&f.key)?, f.year))).collect();
        for ((i, _), p) in of.iter().zip(self.posters(&of, 1)?) {
            if let (Some(f), Some(p)) = (l.iter_mut().find(|f| f.key == i.key), p.into_iter().find(|p| matches!(p.look, Look::Poster | Look::Thumb))) {
                f.picture = p.at;
            }
        }
        Ok(())
    }

    /// The same for many titles, by their exact names. Only those that are sure at once.
    pub(crate) fn data_many(&self, sort: Sort, titles: &[(String, i32)]) -> Got<Vec<Option<Found>>> {
        let looked = self.named(sort, titles)?;
        self.items(&looked.concat())?;
        titles.iter().zip(&looked).map(|((n, y), keys)| Ok(self.judged(sort, n, *y, keys)?.into_iter().next().filter(|f| f.sure >= crate::sure::SURE))).collect()
    }

    /// Names and pictures of people, genres and the like, in this language or the nearest.
    pub(crate) fn things(&self, language: &str, keys: &[String]) -> Got<HashMap<String, Thing>> {
        let mut o = HashMap::new();
        let mut ask: Vec<String> = vec![];
        {
            let had = self.things.lock().unwrap_or_else(|e| e.into_inner());
            for k in keys {
                match had.get(&(language.to_string(), k.clone())) {
                    Some(t) => drop(o.insert(k.clone(), t.clone())),
                    None if !ask.contains(k) => ask.push(k.clone()),
                    None => {}
                }
            }
        }
        ask.retain(|k| k.len() > 1 && k.len() < 20 && k[1..].bytes().all(|b| b.is_ascii_digit()));
        if ask.is_empty() {
            return Ok(o);
        }
        match self.described_things(language, &ask) {
            Ok(new) => {
                self.remember(language, &new);
                o.extend(new);
                return Ok(o);
            }
            Err(Fail::Stopped) => return Err(Fail::Stopped),
            // It may be down alone. The other way takes more questions.
            Err(_) => {}
        }
        for l in ask.chunks(MANY) {
            let ids = l.join("%7C");
            let names = match self.wikidata(&format!("action=wbgetentities&props=labels&languages={language}&languagefallback=1&ids={ids}")) {
                Err(Fail::Gone) => Value::Null,
                j => j?,
            };
            let files = match self.wikidata(&format!("action=query&prop=pageprops&ppprop=page_image_free&titles={ids}")) {
                Err(Fail::Gone) => Value::Null,
                j => j?,
            };
            let mut new: HashMap<String, Thing> = HashMap::new();
            for (k, v) in names["entities"].as_object().into_iter().flatten() {
                let name = v["labels"].as_object().and_then(|l| l.values().next()).and_then(|v| v["value"].as_str()).unwrap_or("");
                new.insert(k.clone(), Thing { name: name.into(), file: String::new() });
            }
            for p in files["query"]["pages"].as_array().into_iter().flatten() {
                if let (Some(t), Some(f)) = (new.get_mut(p["title"].as_str().unwrap_or("")), p["pageprops"]["page_image_free"].as_str()) {
                    t.file = f.replace('_', " ");
                }
            }
            self.remember(language, &new);
            o.extend(new);
        }
        Ok(o)
    }
    fn remember(&self, language: &str, new: &HashMap<String, Thing>) {
        let mut had = self.things.lock().unwrap_or_else(|e| e.into_inner());
        if had.len() > 50_000 {
            had.clear();
        }
        had.extend(new.iter().map(|(k, t)| ((language.to_string(), k.clone()), t.clone())));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_asked() {
        assert_eq!(asked("-Metropolis: \"OR\" (P31=x|y) What's?"), "metropolis or p31 x y what's");
        assert_eq!(asked("!!!"), "");
        assert_eq!(others("The Lodger: A Story"), ["The Lodger"]);
        assert_eq!(others("Harbour Lights 2"), ["harbour lights ii"]);
        assert_eq!(others("Harbour Lights III"), ["harbour lights 3"]);
        assert!(others("Metropolis").is_empty());
    }
}
