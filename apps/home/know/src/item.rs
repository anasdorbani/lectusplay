//! One film or show at Wikidata, with only what is needed of it.

use crate::Sort;
use crate::tidy::unmarked;
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};

/// What Wikidata calls a film, and a show. The search takes these words, so the list is not longer than it helps.
const FILMS: [&str; 20] = [
    "Q11424",
    "Q24869",
    "Q24862",
    "Q506240",
    "Q226730",
    "Q848512",
    "Q202866",
    "Q29168811",
    "Q17517379",
    "Q20650540",
    "Q93204",
    "Q98807719",
    "Q336144",
    "Q104840802",
    "Q229390",
    "Q645928",
    "Q430525",
    "Q157443",
    "Q130232",
    "Q20442589",
];
const SHOWS: [&str; 13] = ["Q5398426", "Q581714", "Q117467246", "Q63952888", "Q1259759", "Q526877", "Q1366112", "Q15416", "Q23739", "Q21188110", "Q431102", "Q7724161", "Q1358344"];
const TRAILER: &str = "Q622550";
/// Marks of age by country; the United States for all others.
const AGES: [(&str, &str); 14] = [
    ("US", "P1657"),
    ("DE", "P1981"),
    ("FR", "P2758"),
    ("GB", "P2629"),
    ("ES", "P3306"),
    ("JP", "P2756"),
    ("BR", "P3216"),
    ("RO", "P3402"),
    ("AU", "P3156"),
    ("HU", "P2363"),
    ("AT", "P3650"),
    ("MX", "P3834"),
    ("DK", "P5970"),
    ("IE", "P7573"),
];
const KEPT: [&str; 34] = [
    "P31", "P1476", "P577", "P580", "P582", "P161", "P725", "P57", "P58", "P86", "P162", "P1431", "P170", "P136", "P495", "P272", "P449", "P750", "P179", "P2047", "P345", "P4947", "P4983", "P4835",
    "P12196", "P8600", "P3383", "P18", "P154", "P373", "P1651", "P166", "P1411", "P444",
];

pub fn kinds(sort: Sort) -> &'static [&'static str] {
    if sort == Sort::Show { &SHOWS } else { &FILMS }
}
pub fn age_property(country: &str) -> &'static str {
    AGES.iter().find(|a| a.0 == country).map_or(AGES[0].1, |a| a.1)
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Claim {
    /// "Q19504", a text, "1927-01-10" as far as it is known, or minutes.
    pub value: String,
    /// Whom somebody plays: a name, or "Q...". For a video "trailer". For a mark who gives it, "Q...".
    pub part: String,
    /// When an award or a mark was given, as far as it is known.
    pub when: String,
    best: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Item {
    pub key: String,
    pub labels: BTreeMap<String, String>,
    pub words: BTreeMap<String, String>,
    pub names: Vec<String>,
    /// Its article in each language.
    pub pages: BTreeMap<String, String>,
    pub known: f32,
    claims: BTreeMap<String, Vec<Claim>>,
}

fn text<'a>(j: &'a Value, k: &str) -> &'a str {
    j[k].as_str().unwrap_or("")
}

/// "+1927-01-10T00:00:00Z" with how exact it is.
fn day(v: &Value) -> Option<String> {
    let t = text(v, "time").strip_prefix('+')?;
    let long = match v["precision"].as_i64()? {
        11.. => 10,
        10 => 7,
        9 => 4,
        _ => return None,
    };
    t.get(..long).map(String::from)
}
fn minutes(v: &Value) -> Option<String> {
    let n: f64 = text(v, "amount").parse().ok()?;
    let m = match text(v, "unit").rsplit('/').next()? {
        "Q7727" => n,
        "Q25235" => n * 60.0,
        "Q11574" => n / 60.0,
        _ => return None,
    };
    (0.5..6000.0).contains(&m).then(|| (m.round() as u32).to_string())
}
fn value(snak: &Value) -> Option<String> {
    let v = &snak["datavalue"]["value"];
    let s = match v {
        Value::String(s) => s.clone(),
        _ if v["id"].is_string() => text(v, "id").into(),
        _ if v["time"].is_string() => day(v)?,
        _ if v["amount"].is_string() => minutes(v)?,
        _ => text(v, "text").into(),
    };
    Some(s).filter(|s| !s.is_empty())
}

fn claim(p: &str, c: &Value) -> Option<Claim> {
    if text(c, "rank") == "deprecated" {
        return None;
    }
    let of = |q: &str| c["qualifiers"][q].as_array().and_then(|l| value(l.first()?));
    let part = match p {
        "P161" | "P725" => of("P4633").or_else(|| of("P453")).unwrap_or_default(),
        "P444" => of("P447").unwrap_or_default(),
        "P1651" if ["P3831", "P518", "P31"].iter().any(|q| of(q).as_deref() == Some(TRAILER)) => "trailer".into(),
        _ => String::new(),
    };
    let when = if matches!(p, "P166" | "P1411" | "P444") { of("P585").unwrap_or_default() } else { String::new() };
    Some(Claim { value: value(&c["mainsnak"])?, part, when, best: text(c, "rank") == "preferred" })
}

impl Item {
    pub fn read(j: &Value) -> Option<Item> {
        let key = text(j, "id").to_string();
        if !key.starts_with('Q') || !j["missing"].is_null() {
            return None;
        }
        let texts = |k: &str| -> BTreeMap<String, String> { j[k].as_object().into_iter().flatten().map(|(l, v)| (l.clone(), text(v, "value").to_string())).collect() };
        let (labels, words) = (texts("labels"), texts("descriptions"));
        let mut claims: BTreeMap<String, Vec<Claim>> = BTreeMap::new();
        for p in KEPT.iter().copied().chain(AGES.iter().map(|a| a.1)) {
            let l: Vec<Claim> = j["claims"][p].as_array().into_iter().flatten().filter_map(|c| claim(p, c)).take(60).collect();
            if !l.is_empty() {
                claims.insert(p.into(), l);
            }
        }
        let mut seen = HashSet::new();
        let also = j["aliases"].as_object().into_iter().flatten().flat_map(|(_, l)| l.as_array().into_iter().flatten()).map(|a| text(a, "value").to_string());
        let titles = claims.get("P1476").into_iter().flatten().map(|c| c.value.clone());
        let names = labels.values().cloned().chain(titles).chain(also).filter(|n| !n.is_empty() && seen.insert(n.to_lowercase())).collect();
        // "frwiki", "zh_yuewiki", but not "commonswiki" and the like.
        let page = |(k, v): (&String, &Value)| {
            let l = k.strip_suffix("wiki").filter(|l| !matches!(*l, "commons" | "species" | "wikidata" | "meta" | "mediawiki" | "simple" | "wikimania" | "sources"))?;
            Some((l.replace('_', "-"), text(v, "title").to_string()))
        };
        let pages: BTreeMap<String, String> = j["sitelinks"].as_object().into_iter().flatten().filter_map(page).collect();
        Some(Item { known: pages.len() as f32 / 50.0, key, labels, words, names, pages, claims })
    }

    /// Everything said about it, the marked ones only when some are marked.
    pub fn all(&self, p: &str) -> Vec<&Claim> {
        let l = self.claims.get(p).map_or(&[][..], |l| l);
        let best = l.iter().any(|c| c.best);
        l.iter().filter(|c| c.best || !best).collect()
    }
    /// The same with nothing left out.
    pub fn every(&self, p: &str) -> &[Claim] {
        self.claims.get(p).map_or(&[], |l| l)
    }
    pub fn one(&self, p: &str) -> Option<&str> {
        self.all(p).first().map(|c| c.value.as_str())
    }
    pub fn is(&self, sort: Sort) -> bool {
        self.every("P31").iter().any(|c| kinds(sort).contains(&c.value.as_str()))
    }

    /// The first day it was shown, as far as it is known: "1927-01-10" or "1927".
    fn first(&self, sort: Sort) -> Option<&str> {
        let l = if sort == Sort::Show { [self.all("P580"), self.all("P577")] } else { [self.all("P577"), vec![]] };
        l.iter().find(|l| !l.is_empty())?.iter().map(|c| c.value.as_str()).min_by_key(|d| &d[..4])
    }
    pub fn year(&self, sort: Sort) -> i32 {
        self.first(sort).and_then(|d| d[..4].parse().ok()).unwrap_or(0)
    }
    /// The day, when one is known in its first year.
    pub fn date(&self, sort: Sort) -> Option<String> {
        let year = &self.first(sort)?[..4];
        let from = if sort == Sort::Show { &["P580", "P577"][..] } else { &["P577"] };
        from.iter().flat_map(|p| self.all(p)).map(|c| &c.value).filter(|d| d.len() == 10 && d.starts_with(year)).min().cloned()
    }

    pub fn original(&self) -> Option<&str> {
        self.one("P1476")
    }
    /// Its name for somebody who speaks this language.
    pub fn name(&self, language: &str) -> &str {
        let l = |k: &str| self.labels.get(k).map(|s| s.as_str()).filter(|s| !s.is_empty());
        l(language).or_else(|| l("mul")).or_else(|| l("en")).or(self.original()).or(self.labels.values().next().map(|s| s.as_str())).unwrap_or("")
    }
    pub fn described(&self, language: &str) -> String {
        self.words.get(language).or_else(|| self.words.get("en")).map(|s| unmarked(s)).unwrap_or_default()
    }
}
