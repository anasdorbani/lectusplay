//! A made-up world of films and shows behind places that answer ten questions a minute at Wikimedia and say so when it is more. A minute is 0.6 seconds here.

use crate::home::stand::{Answer, Stand, ok, stand};
use crate::home::*;
use serde_json::{Value, json};
use std::collections::VecDeque;

pub const MINUTE: f64 = 0.6;

pub struct World {
    pub s: Stand,
    pub refused: Arc<AtomicUsize>,
    /// Questions to Wikimedia without pictures, and pictures from there.
    pub wiki: Arc<AtomicUsize>,
    pub pictures: Arc<AtomicUsize>,
    /// While this is on Wikimedia says 429 to everything.
    pub shut: Arc<AtomicUsize>,
    /// What it answers for the first poster of the second film: a code, or 1 for a file that is no picture. 0 for the poster.
    pub odd: Arc<AtomicUsize>,
}

pub fn title(i: usize) -> (String, i32) {
    (format!("Harbour Story Number {i}"), 1920 + (i % 60) as i32)
}
fn param<'a>(path: &'a str, k: &str) -> &'a str {
    path.split(['?', '&']).find_map(|p| p.strip_prefix(k)?.strip_prefix('=')).unwrap_or("")
}
fn person(q: usize) -> Option<String> {
    (q % 5 < 3).then(|| format!("Face {q}.jpg"))
}
fn name_of(q: usize) -> String {
    if (100_000..200_000).contains(&q) { title(q - 100_000).0 } else { format!("Thing {q}") }
}
fn snak(v: Value) -> Value {
    json!({"mainsnak": {"snaktype": "value", "datavalue": {"value": v}}, "rank": "normal"})
}
fn film(i: usize) -> Value {
    let (name, year) = title(i);
    let item = |q: usize| snak(json!({"entity-type": "item", "id": format!("Q{q}")}));
    let mut c = json!({
        "P31": [item(11_424)],
        "P577": [snak(json!({"time": format!("+{year}-03-04T00:00:00Z"), "precision": 11}))],
        "P57": [item(200_000 + i % 80)],
        "P161": (0..12).map(|k| item(300_000 + (i * 7 + k) % 2000)).collect::<Vec<_>>(),
        "P136": [item(500 + i % 10)],
        "P495": [item(520 + i % 20)],
        "P345": [snak(json!(format!("tt{:07}", 5000 + i)))],
        "P1657": [item(600 + i % 4)],
        "P373": [snak(json!(name))],
    });
    // Some have a poster, some only a still, some nothing.
    match i % 5 {
        1 if i == 1 => c["P3383"] = json!([snak(json!("Poster 1.jpg")), snak(json!("Second poster 1.jpg"))]),
        0 | 1 => c["P3383"] = json!([snak(json!(format!("Poster {i}.jpg")))]),
        2 | 3 => c["P18"] = json!([snak(json!(format!("Still {i}.jpg")))]),
        _ => {}
    }
    json!({"type": "item", "id": format!("Q{}", 100_000 + i), "labels": {"en": {"language": "en", "value": name}}, "descriptions": {"en": {"language": "en", "value": format!("{year} film")}}, "aliases": {}, "claims": c,
        "sitelinks": {"enwiki": {"title": name}, "commonswiki": {"title": "x"}}})
}
/// Every tenth begins with one line only.
fn intro(i: usize) -> String {
    if i % 10 == 9 { "It is a film.".into() } else { format!("{} is a film about a harbour. {}", title(i).0, "Somebody waits for a boat that does not come. ".repeat(6)) }
}

fn wikimedia(path: &str, at: &str, films: usize) -> Option<Answer> {
    let of = |name: &str| (0..films).find(|i| title(*i).0.eq_ignore_ascii_case(name));
    if let Some(q) = path.split_once("/sparql?").and_then(|x| Some(x.1.split_once("query=")?.1)) {
        let uri = |q: usize| json!({"value": format!("http://www.wikidata.org/entity/Q{q}")});
        let mut rows = vec![];
        if q.contains("rdfs:label ?l") {
            let l: Vec<&str> = q.split('"').collect();
            for i in l.iter().filter(|_| q.contains("wd:Q11424")).filter_map(|n| of(n)).collect::<std::collections::BTreeSet<_>>() {
                let (n, y) = title(i);
                rows.push(json!({"l": {"value": n}, "i": uri(100_000 + i), "n": {"value": "9"}, "d": {"value": format!("{y}-03-04T00:00:00Z")}}));
            }
        } else if q.contains("?iLabel") {
            for k in q.split_once("VALUES ?i{")?.1.split('}').next()?.split_whitespace().filter_map(|k| k.strip_prefix("wd:Q")?.parse().ok()) {
                let mut row = json!({"i": uri(k), "iLabel": {"value": name_of(k)}});
                if let Some(f) = person(k).filter(|_| k >= 200_000) {
                    row["p"] = json!({"value": format!("http://commons.wikimedia.org/wiki/Special:FilePath/{f}")});
                }
                rows.push(row);
            }
        }
        return ok(json!({"results": {"bindings": rows}}));
    }
    if path.starts_with("/wikidata/") && param(path, "action") == "wbgetentities" {
        let ids: Vec<usize> = param(path, "ids").split('|').filter_map(|q| q[1..].parse().ok()).collect();
        assert!(ids.len() <= 50);
        let small = param(path, "props") == "labels";
        let one = |q: &usize| {
            let e = if small {
                json!({"id": format!("Q{q}"), "labels": {"en": {"language": "en", "value": name_of(*q)}}})
            } else if (100_000..100_000 + films).contains(q) {
                film(q - 100_000)
            } else {
                json!({"id": format!("Q{q}"), "missing": true})
            };
            (format!("Q{q}"), e)
        };
        return ok(json!({"entities": ids.iter().map(one).collect::<serde_json::Map<_, _>>(), "success": 1}));
    }
    if path.starts_with("/wikidata/") && param(path, "prop") == "pageprops" {
        let page = |t: &str| t[1..].parse().ok().filter(|q| *q >= 200_000).and_then(person).map_or(json!({"title": t}), |f| json!({"title": t, "pageprops": {"page_image_free": f.replace(' ', "_")}}));
        return ok(json!({"query": {"pages": param(path, "titles").split('|').map(page).collect::<Vec<_>>()}}));
    }
    if path.starts_with("/wikidata/") {
        let words = path.split_once("srsearch=")?.1.split(" haswbstatement:").next()?;
        let l: Vec<Value> = of(words).filter(|_| path.contains("P31=Q11424")).map(|i| json!({"ns": 0, "title": format!("Q{}", 100_000 + i)})).into_iter().collect();
        return ok(json!({"query": {"search": l}}));
    }
    if path.starts_with("/wiki/") {
        let whole = !path.contains("exintro=1");
        let one = |t: &str| {
            of(t).map_or(
                json!({"title": t, "missing": true}),
                |i| json!({"title": t, "extract": if whole { format!("{}\n\n== Plot ==\nA boat comes. It goes again.\n\n== Cast ==\nx", intro(i)) } else { intro(i) }}),
            )
        };
        return ok(json!({"query": {"pages": param(path, "titles").split('|').map(one).collect::<Vec<_>>()}}));
    }
    let file = |t: String| {
        let wide: u32 = param(path, "iiurlwidth").parse().unwrap();
        let (w, h) = if t.contains("Still") { (3000, 2000) } else { (3000, 4500) };
        json!({"title": t, "imageinfo": [{"width": w, "height": h, "thumburl": format!("{at}/pictures/thumb/{wide}px-{}", t[5..].replace(' ', "_")), "thumbwidth": wide, "thumbheight": wide * h / w, "mime": "image/jpeg",
            "extmetadata": {"Artist": {"value": "A. Maker"}, "License": {"value": "pd"}, "LicenseShortName": {"value": "Public domain"}}}]})
    };
    if param(path, "generator") == "search" {
        // Every fourth without one has a poster in its category.
        let has = |i: usize| i.is_multiple_of(4);
        let l = (0..films).filter(|i| {
            has(*i) && [format!("\"{}\"", title(*i).0), format!("|{}|", title(*i).0), format!("\"{}|", title(*i).0), format!("|{}\"", title(*i).0)].iter().any(|n| path.contains(n.as_str()))
        });
        let l: Vec<Value> = l
            .map(|i| {
                let mut p = file(format!("File:{} poster.jpg", title(i).0));
                p["categories"] = json!([{"title": format!("Category:{}", title(i).0)}]);
                p
            })
            .collect();
        return ok(json!({"query": {"pages": l}}));
    }
    ok(json!({"query": {"pages": param(path, "titles").split('|').map(|t| file(t.into())).collect::<Vec<_>>()}}))
}

fn tvmaze(path: &str, at: &str) -> Option<Answer> {
    let show = |i: usize| {
        json!({"id": 1000 + i, "name": format!("Lamp Road {i}"), "premiered": "1960-01-01", "ended": "1961-01-01", "status": "Ended", "weight": 50, "genres": ["Drama"], "rating": {"average": 7.5}, "network": {"name": "Tower", "country": {"name": "Canada", "code": "CA"}},
        "webChannel": null, "externals": {"imdb": null, "thetvdb": null}, "image": {"medium": format!("{at}/pictures/show{i}-m.jpg"), "original": format!("{at}/pictures/show{i}.jpg")}, "summary": "<p>A keeper waits.</p>",
        "_embedded": {"cast": [], "crew": [], "seasons": [{"id": 1000 + i, "number": 1, "name": "", "premiereDate": "1960-01-01", "endDate": null, "image": null, "summary": null}], "images": [], "akas": []}})
    };
    if path.starts_with("search/shows") {
        let i: Option<usize> = param(path, "q").strip_prefix("Lamp Road ").and_then(|n| n.parse().ok());
        return ok(json!(i.map(|i| json!({"score": 1, "show": show(i)})).into_iter().collect::<Vec<_>>()));
    }
    if let Some(p) = path.strip_prefix("shows/") {
        let i = p.split(['/', '?']).next()?.parse::<usize>().ok()? - 1000;
        return ok(if p.contains("/akas") || p.contains("/episodes") { json!([]) } else { show(i) });
    }
    path.starts_with("seasons/").then(|| ok(json!([{"id": 1, "name": "First", "season": 1, "number": 1, "type": "regular", "airdate": "1960-01-01", "runtime": 30, "rating": {"average": 8.1}, "image": null, "summary": "<p>A lamp.</p>", "_embedded": {"guestcast": [], "guestcrew": []}}])))?
}

pub fn world(films: usize) -> World {
    let n = || Arc::new(AtomicUsize::new(0));
    let (refused, wiki, pictures, shut, odd) = (n(), n(), n(), n(), n());
    let (r, w, p, x, o) = (refused.clone(), wiki.clone(), pictures.clone(), shut.clone(), odd.clone());
    let at: Arc<Mutex<String>> = Arc::default();
    let here = at.clone();
    let asked: Mutex<VecDeque<Instant>> = Mutex::default();
    let small = jpeg(50, 75);
    let s = stand(Box::new(move |path| {
        let at = here.lock().unwrap().clone();
        if let Some(path) = path.strip_prefix("/tvmaze/") {
            return tvmaze(path, &at).or(Some((404, "", vec![])));
        }
        let picture = path.starts_with("/pictures/");
        if picture && !path.starts_with("/pictures/thumb/") {
            return Some((200, "", small.clone()));
        }
        {
            let (mut l, now) = (asked.lock().unwrap(), Instant::now());
            while l.front().is_some_and(|t| now - *t >= Duration::from_secs_f64(MINUTE)) {
                l.pop_front();
            }
            if l.len() >= 10 || x.load(SeqCst) > 0 {
                r.fetch_add(1, SeqCst);
                return Some((429, "Retry-After: 30\r\n", vec![]));
            }
            l.push_back(now);
        }
        if picture && path.ends_with("px-Poster_1.jpg") && o.load(SeqCst) > 0 {
            return Some(match o.load(SeqCst) {
                1 => (200, "", b"II*\0 a TIFF".to_vec()),
                429 => (429, "Retry-After: 40\r\n", vec![]),
                code => (code as u16, "", vec![]),
            });
        }
        if picture {
            p.fetch_add(1, SeqCst);
            return Some((200, "", small.clone()));
        }
        w.fetch_add(1, SeqCst);
        wikimedia(path, &at, films).or(Some((404, "", vec![])))
    }));
    *at.lock().unwrap() = s.at.clone();
    World { s, refused, wiki, pictures, shut, odd }
}
