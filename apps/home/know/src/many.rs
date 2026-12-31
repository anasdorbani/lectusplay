//! Many titles with few questions, for a place that answers ten a minute: Wikidata's query service takes names and numbers by the dozen, which the search does not.

use crate::ask::{Got, Place};
use crate::data::Thing;
use crate::item::kinds;
use crate::tidy::enc;
use crate::{Know, Sort};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};

/// Longer addresses are not taken everywhere.
const LONGEST: usize = 5500;
/// So many of one name are looked at closer.
const SAME: usize = 6;

fn quoted(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).flat_map(|c| if matches!(c, '"' | '\\') { vec!['\\', c] } else { vec![c] }).collect()
}
/// How it may be written there: a file has no colon, and sometimes no capitals.
fn written(name: &str) -> Vec<String> {
    let n = name.trim();
    let mut l = vec![n.to_string()];
    if n.contains(" - ") {
        l.push(n.replacen(" - ", ": ", 1));
    }
    if let Some((a, b)) = n.rsplit_once(", ").filter(|x| x.1.len() < 4) {
        l.push(format!("{b} {a}"));
    }
    if !n.chars().any(char::is_uppercase) {
        l.push(n.split(' ').map(crate::tidy::large).collect::<Vec<_>>().join(" "));
    }
    l
}
/// Parts that each fit into one address.
fn packed(l: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut o: Vec<(usize, String)> = vec![];
    for x in l {
        let long = enc(&x).len() + 3;
        match o.last_mut() {
            Some((n, s)) if *n + long < LONGEST => {
                *n += long;
                s.push(' ');
                s.push_str(&x);
            }
            _ => o.push((long, x)),
        }
    }
    o.into_iter().map(|x| x.1).collect()
}
fn value<'a>(row: &'a Value, k: &str) -> &'a str {
    row[k]["value"].as_str().unwrap_or("")
}
fn number(row: &Value, k: &str) -> String {
    value(row, k).rsplit('/').next().unwrap_or("").into()
}
fn year(s: &str) -> Option<i32> {
    s.get(..4)?.parse().ok()
}

impl Know {
    fn rows(&self, question: &str) -> Got<Vec<Value>> {
        let j = self.json(Place::Query, &format!("{}/sparql?format=json&query={}", self.at("query", "https://query.wikidata.org"), enc(question)), &[])?;
        Ok(j["results"]["bindings"].as_array().cloned().unwrap_or_default())
    }

    /// The items that are called exactly like this, for each name those of its year or, when no year fits or is known, the best known.
    pub(crate) fn named(&self, sort: Sort, l: &[(String, i32)]) -> Got<Vec<Vec<String>>> {
        let mut languages = vec![self.place().0, "en".into(), "mul".into()];
        languages.dedup();
        let texts = l.iter().flat_map(|(n, _)| written(n)).flat_map(|n| languages.iter().map(move |g| format!("\"{}\"@{g}", quoted(&n))).collect::<Vec<_>>());
        let kinds = kinds(sort).iter().map(|k| format!("wd:{k}")).collect::<Vec<_>>().join(",");
        // Name, item, how well known, years.
        let mut by: HashMap<String, BTreeMap<String, (u32, Vec<i32>)>> = HashMap::new();
        for texts in packed(texts) {
            // In this order: left to itself it looks through all films there are.
            let q = format!(
                "SELECT ?l ?i ?n ?d WHERE{{hint:Query hint:optimizer \"None\". VALUES ?l{{{texts}}} {{?i rdfs:label ?l}}UNION{{?i skos:altLabel ?l}} ?i wdt:P31 ?k . FILTER(?k IN({kinds})) ?i wikibase:sitelinks ?n . OPTIONAL{{?i wdt:P577|wdt:P580 ?d}}}}"
            );
            for r in self.rows(&q)? {
                let e = by.entry(value(&r, "l").into()).or_default().entry(number(&r, "i")).or_default();
                e.0 = value(&r, "n").parse().unwrap_or(0);
                e.1.extend(year(value(&r, "d")));
            }
        }
        let best = |(name, wanted): &(String, i32)| {
            let mut all: BTreeMap<&String, &(u32, Vec<i32>)> = BTreeMap::new();
            all.extend(written(name).iter().filter_map(|n| by.get(n)).flatten());
            let mut l: Vec<(bool, u32, &String)> = all.into_iter().map(|(q, (n, y))| (*wanted == 0 || y.iter().any(|y| (y - wanted).abs() < 2), *n, q)).collect();
            if l.iter().any(|x| x.0) {
                l.retain(|x| x.0);
            }
            l.sort_by(|a, b| b.cmp(a));
            l.into_iter().take(SAME).map(|x| x.2.clone()).collect()
        };
        Ok(l.iter().map(best).collect())
    }

    /// Keeps which items have these numbers elsewhere, for `with_id`: property and number.
    pub(crate) fn numbered(&self, l: &[(&str, String)]) -> Got<()> {
        let good = |v: &str| !v.is_empty() && v.len() <= 20 && v.bytes().all(|b| b.is_ascii_alphanumeric());
        let mut new: Vec<&(&str, String)> = l.iter().filter(|(p, v)| good(v) && self.keep.get(&format!("open/id/{p}/{v}"), crate::keep::MONTH).is_none()).collect();
        new.sort();
        new.dedup();
        for l in new.chunks(100) {
            let mut by: BTreeMap<&str, String> = BTreeMap::new();
            for (p, v) in l {
                *by.entry(p).or_default() += &format!("\"{v}\" ");
            }
            let parts: Vec<String> = by.iter().map(|(p, v)| format!("{{VALUES ?v{{{v}}} ?i wdt:{p} ?v BIND(\"{p}\" AS ?p)}}")).collect();
            let rows = self.rows(&format!("SELECT ?p ?v ?i WHERE{{{}}}", parts.join("UNION")))?;
            for (p, v) in l {
                let q = rows.iter().find(|r| value(r, "p") == *p && value(r, "v") == v).map(|r| number(r, "i")).unwrap_or_default();
                self.keep.put(&format!("open/id/{p}/{v}"), &q);
            }
        }
        Ok(())
    }

    /// Names and picture files of people, genres and so on.
    pub(crate) fn described_things(&self, language: &str, keys: &[String]) -> Got<HashMap<String, Thing>> {
        let mut o: HashMap<String, Thing> = HashMap::new();
        for l in packed(keys.iter().map(|k| format!("wd:{k}"))) {
            let q = format!("SELECT ?i ?iLabel ?p WHERE{{VALUES ?i{{{l}}} OPTIONAL{{?i wdt:P18 ?p}} SERVICE wikibase:label{{bd:serviceParam wikibase:language \"{language},en,mul\"}}}}");
            for r in self.rows(&q)? {
                let (key, name) = (number(&r, "i"), value(&r, "iLabel"));
                let file = plain(value(&r, "p").split_once("Special:FilePath/").map_or("", |x| x.1));
                // One without a name is called by its number.
                let t = Thing { name: if name == key { String::new() } else { name.into() }, file };
                o.entry(key).or_insert(t);
            }
        }
        // The others have nothing, and are not asked for again.
        for k in keys {
            o.entry(k.clone()).or_default();
        }
        Ok(o)
    }
}

/// "Fritz%20Lang.jpg" as it is.
fn plain(s: &str) -> String {
    let (b, mut o, mut i) = (s.as_bytes(), vec![], 0);
    while i < b.len() {
        let two = if b[i] == b'%' { b.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok()) } else { None };
        o.push(two.unwrap_or(b[i]));
        i += if two.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&o).replace('_', " ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_for_a_question() {
        assert_eq!(written("The Lodger - A Story"), ["The Lodger - A Story", "The Lodger: A Story"]);
        assert_eq!(written("Lodger, The"), ["Lodger, The", "The Lodger"]);
        assert_eq!(written("safety last"), ["safety last", "Safety Last"]);
        assert_eq!(quoted("A \"B\\\n"), "A \\\"B\\\\");
        assert_eq!(plain("Fritz%20Lang%20%281969%29_x%2"), "Fritz Lang (1969) x%2");
        let l = packed((0..500).map(|i| format!("wd:Q{i}")));
        assert!(l.len() == 2 && l.iter().all(|p| enc(p).len() <= LONGEST), "{:?}", l.iter().map(|p| enc(p).len()).collect::<Vec<_>>());
    }
}
