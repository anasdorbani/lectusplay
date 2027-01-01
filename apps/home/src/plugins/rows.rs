//! Rows on Home that a plug-in thinks of. It only names titles: Home looks for each in its own library, as the one who asks may see it, and what is not there is left out. So nothing of a plug-in can ever play.

use super::{Plugin, Plugins, held, short};
use crate::keep::hex;
use crate::login::Mac;
use crate::web::media::{Index, May, fold, name_of, title};
use crate::web::{Ask, Home, No};
use lectusplay_library::Item;
use lectusplay_library::know::Sort;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// So long an answer is good, and so long nobody asks one again that failed.
const GOOD: Duration = Duration::from_secs(600);
const BAD: Duration = Duration::from_secs(60);
const ROWS: usize = 5;
const TITLES: usize = 40;

/// A plug-in and a person.
type Key = (String, String);
/// What each said for each person, None when it failed.
#[derive(Default)]
pub struct Kept(Mutex<HashMap<Key, (Instant, Option<Value>)>>);
impl Kept {
    pub fn clear(&self) {
        held(&self.0).clear();
    }
    fn get(&self, k: &Key) -> Option<Option<Value>> {
        let mut l = held(&self.0);
        l.retain(|_, (t, v)| t.elapsed() < if v.is_some() { GOOD } else { BAD });
        l.get(k).map(|x| x.1.clone())
    }
}

/// Stands for a person: always the same for one plug-in, and another one for each.
fn sign_of(p: &Plugin, who: &str) -> String {
    hex(&Mac::new(p.secret.as_bytes()).of(&[b"who.", who.as_bytes()])[..8])
}
fn encoded(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

pub fn is_it(path: &str) -> bool {
    path == "/v1/rows"
}
/// `GET /v1/rows?who=`, from a device.
pub fn answer(home: &Home, a: &Ask) -> Result<Value, No> {
    if !matches!(a.method.as_str(), "GET" | "HEAD") {
        return Err((405, "method").into());
    }
    let (_, who) = title::person(home, a)?;
    Ok(home.care.plugins.rows_for(home, &who))
}

impl Plugins {
    pub fn rows_for(&self, home: &Home, who: &str) -> Value {
        let Some(x) = home.library.get().map(|s| s.now()) else { return json!({"rows": []}) };
        let all = self.that("rows");
        // All at once: the slowest one says how long it takes.
        let said: Vec<Option<Value>> = std::thread::scope(|s| {
            let l: Vec<_> = all.iter().map(|p| s.spawn(move || self.said(home, p, who))).collect();
            l.into_iter().map(|t| t.join().ok().flatten()).collect()
        });
        let may = May::of(home, who);
        let mut out = vec![];
        for (p, j) in all.iter().zip(&said) {
            let Some(l) = j.as_ref().and_then(|j| j["rows"].as_array()) else { continue };
            for (n, r) in l.iter().take(ROWS).enumerate() {
                let (name, mut had) = (short(&r["name"], 60), HashSet::new());
                let there = r["titles"].as_array().into_iter().flatten().take(TITLES).filter_map(|t| find(&x, t)).filter(|i| may.sees(&x, i));
                let items: Vec<Value> = there.filter(|i| had.insert(i.id.clone())).map(|i| json!({"id": i.id, "kind": if i.sort == Sort::Show { 2 } else { 1 }})).collect();
                if !name.is_empty() && !items.is_empty() {
                    out.push(json!({"id": format!("{}-{n}", p.id), "name": name, "from": p.name, "items": items}));
                }
            }
        }
        json!({"rows": out})
    }
    fn said(&self, home: &Home, p: &Plugin, who: &str) -> Option<Value> {
        let k = (p.id.clone(), who.to_string());
        if let Some(v) = self.rows.get(&k) {
            return v;
        }
        let name = if p.does("people") { format!("&name={}", encoded(&name_of(home, who))) } else { String::new() };
        let v = self.call(home, p, "GET", &format!("/rows?who={}{name}", sign_of(p, who)), "");
        held(&self.rows.0).insert(k, (Instant::now(), v.clone()));
        v
    }
}

/// By its number at TMDB, or by its name and its year. Without a year only when there is one of that name.
fn find<'a>(x: &'a Index, t: &Value) -> Option<&'a Item> {
    let kinds: &[Sort] = match t["kind"].as_str() {
        Some("movie") => &[Sort::Movie],
        Some("show") => &[Sort::Show],
        _ => &[Sort::Movie, Sort::Show],
    };
    let all = || x.shelf.items.iter().map(|i| &**i).filter(|i| kinds.contains(&i.sort));
    let tmdb = match &t["tmdb"] {
        Value::Number(n) => n.to_string(),
        Value::String(s) => s.clone(),
        _ => String::new(),
    };
    // Films and shows are counted apart there.
    if !tmdb.is_empty()
        && kinds.len() == 1
        && let Some(i) = all().find(|i| i.facts.ids.get("tmdb") == Some(&tmdb))
    {
        return Some(i);
    }
    let name = fold(&short(&t["title"], 200));
    if name.is_empty() {
        return None;
    }
    let mut l = all().filter(|i| fold(i.name()) == name || i.facts.original.as_deref().is_some_and(|o| fold(o) == name));
    match t["year"].as_i64() {
        Some(y) => {
            let l: Vec<_> = l.filter_map(|i| Some((i64::from(i.facts.year?).abs_diff(y), i))).filter(|x| x.0 < 2).collect();
            l.into_iter().min_by_key(|x| x.0).map(|x| x.1)
        }
        None => l.next().filter(|_| l.next().is_none()),
    }
}
