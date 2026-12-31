//! A small server that stands in for every place outside: the shapes are theirs, the titles are old or made up.

use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub type Answer = (u16, &'static str, Vec<u8>);
pub type Ask = Box<dyn Fn(&str) -> Option<Answer> + Send + Sync>;

#[derive(Clone)]
pub struct Stand {
    pub at: String,
    /// Every question, readable, and its headers.
    pub log: Arc<Mutex<Vec<(String, String)>>>,
    /// The most that were asked at the same moment.
    pub most: Arc<AtomicU32>,
}

impl Stand {
    pub fn count(&self, word: &str) -> usize {
        self.log.lock().unwrap().iter().filter(|q| q.0.contains(word)).count()
    }
    pub fn len(&self) -> usize {
        self.log.lock().unwrap().len()
    }
}

fn plain(s: &str) -> String {
    let (b, mut o, mut i) = (s.as_bytes(), vec![], 0);
    while i < b.len() {
        match (b[i], b.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok())) {
            (b'%', Some(x)) => {
                o.push(x);
                i += 3;
            }
            (x, _) => {
                o.push(x);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&o).into_owned()
}

/// `first` may answer before the usual places do.
pub fn stand(first: Ask) -> Stand {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let me = Stand { at: format!("http://{}", l.local_addr().unwrap()), log: Arc::default(), most: Arc::default() };
    let (it, first, now) = (me.clone(), Arc::new(first), Arc::new(AtomicU32::new(0)));
    std::thread::spawn(move || {
        for s in l.incoming() {
            let (Ok(mut s), it, first, now) = (s, it.clone(), first.clone(), now.clone()) else { return };
            std::thread::spawn(move || {
                let (mut b, mut x) = (vec![], [0; 1]);
                while !b.ends_with(b"\r\n\r\n") {
                    if s.read(&mut x).unwrap_or(0) == 0 {
                        return;
                    }
                    b.push(x[0]);
                }
                let q = String::from_utf8(b).unwrap();
                let (line, heads) = q.split_once("\r\n").unwrap();
                let path = plain(line.split(' ').nth(1).unwrap());
                it.most.fetch_max(now.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
                it.log.lock().unwrap().push((path.clone(), heads.into()));
                std::thread::sleep(Duration::from_millis(2));
                let (code, more, body) = first(&path).or_else(|| usual(&path, &it.at)).unwrap_or((404, "", vec![]));
                now.fetch_sub(1, Ordering::SeqCst);
                let _ = write!(s, "HTTP/1.1 {code} X\r\n{more}Content-Length: {}\r\n\r\n", body.len()).and_then(|_| s.write_all(&body));
            });
        }
    });
    me
}

pub fn ok(j: Value) -> Option<Answer> {
    Some((200, "", j.to_string().into_bytes()))
}
fn param<'a>(path: &'a str, k: &str) -> &'a str {
    // Names here have no "&" in them.
    path.split(['?', '&']).find_map(|p| p.strip_prefix(k)?.strip_prefix('=')).unwrap_or("")
}

fn usual(path: &str, at: &str) -> Option<Answer> {
    if path.starts_with("/wikidata/") {
        return wikidata(path);
    }
    if path.starts_with("/query/") {
        return query(path);
    }
    if path.starts_with("/commons/w/api.php") {
        return commons(path, at);
    }
    if let Some(p) = path.strip_prefix("/wiki/") {
        let (language, title) = (&p[..2], param(path, "titles"));
        if path.contains("exintro=1") {
            let one = |t: &str| ARTICLES.iter().find(|a| a.0 == language && a.1 == t).map_or(json!({"title": t, "missing": true}), |a| json!({"title": t, "extract": a.2.split("\n\n==").next()}));
            assert!(title.split('|').count() <= 20, "too many at once");
            return ok(json!({"query": {"pages": title.split('|').map(one).collect::<Vec<_>>()}}));
        }
        let text = ARTICLES.iter().find(|a| a.0 == language && a.1 == title)?.2;
        return ok(json!({"query": {"pages": [{"title": title, "extract": text}]}}));
    }
    if path.starts_with("/pictures/") {
        return Some((200, "", b"\xff\xd8 a small picture".to_vec()));
    }
    tvmaze(path.strip_prefix("/tvmaze/")?, at)
}

const ARTICLES: [(&str, &str, &str); 5] = [
    (
        "en",
        "Metropolis (1927 film)",
        "Metropolis is a 1927 silent film directed by Fritz Lang.\n\n== Plot ==\nA city has two halves. Those below keep the machines going.\n\n== Cast ==\nBrigitte Helm",
    ),
    ("fr", "Metropolis (film, 1927)", "Metropolis est un film muet de Fritz Lang.\n\n== Synopsis ==\nUne ville a deux moitiés.\n\n== Fiche technique ==\nx"),
    ("en", "Nosferatu", "Nosferatu is a 1922 silent film by F. W. Murnau.\n\n== Plot ==\nA clerk travels to a count."),
    ("fr", "Le Signal de brume", "Le Signal de brume est une série télévisée.\n\n== Résumé ==\nUne gardienne attend un bateau."),
    ("en", "Metropolis (2001 film)", "Another film."),
];

struct Entry {
    q: &'static str,
    /// Its class; "" for people and the rest.
    is: &'static str,
    /// Languages and names.
    names: &'static [(&'static str, &'static str)],
    date: &'static str,
    /// How many Wikipedias have it.
    pages: usize,
    more: &'static [(&'static str, &'static str)],
}
const fn entry(q: &'static str, is: &'static str, names: &'static [(&'static str, &'static str)], date: &'static str, pages: usize, more: &'static [(&'static str, &'static str)]) -> Entry {
    Entry { q, is, names, date, pages, more }
}
const FILM: &str = "Q11424";
const SHOW: &str = "Q5398426";
const ENTRIES: [Entry; 36] = [
    entry(
        "Q151599",
        FILM,
        &[("en", "Metropolis"), ("fr", "Metropolis")],
        "1927-01-10",
        68,
        &[
            ("P57", "Q19504"),
            ("P58", "Q70"),
            ("P161", "Q76813/Maria"),
            ("P161", "Q63781/Q71"),
            ("P136", "Q130232"),
            ("P136", "Q471839"),
            ("P136", "Q226730"),
            ("P495", "Q183"),
            ("P272", "Q41468"),
            ("P2047", "153"),
            ("P345", "tt0017136"),
            ("P4947", "19"),
            ("P1981", "Q12"),
            ("P2758", "Q0"),
            ("P3383", "Metropolis poster.jpg"),
            ("P18", "Metropolis still.jpg"),
            ("P154", "Metropolis logo.svg"),
            ("P179", "Q90"),
            ("P1651", "abc_1"),
            ("P1411", "Q80/2001"),
            ("P1411", "Q80/2002"),
            ("P1411", "Q81/2003"),
            ("P166", "Q80/2002"),
            ("P444", "97%/Q105584/2024"),
            ("P444", "90%/Q105584/2010"),
            ("P444", "98/Q150248/2024"),
            ("P444", "8.3∕10/Q37312/2024"),
            ("wiki", "en/Metropolis (1927 film)"),
            ("wiki", "fr/Metropolis (film, 1927)"),
        ],
    ),
    entry("Q2", FILM, &[("en", "Metropolis")], "2001-05-26", 30, &[("wiki", "en/Metropolis (2001 film)")]),
    entry("Q3", SHOW, &[("en", "Metropolis")], "2010", 3, &[]),
    entry("Q151895", FILM, &[("en", "Nosferatu"), ("de", "Nosferatu, eine Symphonie des Grauens")], "1922-03-04", 60, &[("P373", "Nosferatu"), ("P1657", "Q13"), ("wiki", "en/Nosferatu")]),
    entry("Q160259", FILM, &[("en", "Nosferatu the Vampyre"), ("de", "Nosferatu: Phantom der Nacht")], "1979-01-17", 40, &[]),
    entry("Q4", FILM, &[("en", "Dracula")], "1931-02-12", 45, &[]),
    entry("Q5", FILM, &[("en", "Drácula"), ("es", "Drácula")], "1931", 15, &[]),
    entry("Q6", FILM, &[("en", "Dracula")], "1979-07-13", 25, &[]),
    entry("Q7", FILM, &[("en", "The Lodger: A Story of the London Fog"), ("fr", "Les Cheveux d'or")], "1927-02-14", 35, &[]),
    entry("Q8", FILM, &[("en", "The Lodger")], "1944", 8, &[]),
    entry("Q9", FILM, &[("en", "Harbour Lights II")], "1950", 4, &[]),
    entry(
        "Q10",
        SHOW,
        &[("en", "Fog Signal"), ("fr", "Le Signal de brume")],
        "1931-04-02",
        6,
        &[("P8600", "900"), ("P4983", "77"), ("P136", "Q130232"), ("P86", "Q70"), ("wiki", "fr/Le Signal de brume")],
    ),
    entry("Q11", FILM, &[("en", "Fog Signal")], "1931-06-01", 9, &[("P8600", "901")]),
    entry("Q90", "Q24856", &[("en", "Cities of Tomorrow"), ("fr", "Villes de demain")], "", 2, &[]),
    entry("Q19504", "", &[("en", "Fritz Lang")], "", 0, &[("P18", "Fritz Lang (1969).jpg")]),
    entry("Q70", "", &[("en", "Thea von Harbou")], "", 0, &[("P18", "Not free.jpg")]),
    entry("Q76813", "", &[("en", "Brigitte Helm")], "", 0, &[("P18", "Brigitte Helm.jpg")]),
    entry("Q63781", "", &[("en", "Alfred Abel")], "", 0, &[]),
    entry("Q71", "", &[("en", "Joh Fredersen")], "", 0, &[]),
    entry("Q130232", "", &[("en", "drama film"), ("fr", "drame")], "", 0, &[]),
    entry("Q471839", "", &[("en", "science fiction film"), ("fr", "film de science-fiction")], "", 0, &[]),
    entry("Q226730", "", &[("en", "silent film")], "", 0, &[]),
    entry("Q183", "", &[("en", "Germany"), ("fr", "Allemagne")], "", 0, &[]),
    entry("Q41468", "", &[("en", "UFA")], "", 0, &[]),
    entry("Q80", "", &[("en", "Golden Lamp")], "", 0, &[]),
    entry("Q81", "", &[("en", "Silver Lamp")], "", 0, &[]),
    entry("Q12", "", &[("en", "FSK 6")], "", 0, &[]),
    entry("Q13", "", &[("en", "PG")], "", 0, &[]),
    entry("Q0", "", &[("en", "no age restriction"), ("fr", "tous publics")], "", 0, &[]),
    entry("Q20", FILM, &[("en", "Night Harbour")], "1955", 2, &[]),
    entry("Q21", FILM, &[("en", "Night Harbour")], "1955", 2, &[]),
    entry("Q22", FILM, &[("en", "Gleis 9"), ("ja", "九番線")], "1961", 3, &[]),
    entry("Q23", FILM, &[("en", "Tide and Lamp")], "1949", 3, &[]),
    entry("Q24", FILM, &[("en", "Metropolis Refound")], "2010", 0, &[]),
    entry("Q25", FILM, &[("en", "A Broken One")], "", 1, &[("P577", "?"), ("P2047", "?"), ("P161", "Q99999")]),
    entry("Q26", SHOW, &[("en", "Lamp Street"), ("fr", "Rue de la lampe")], "1960-01-01", 8, &[]),
];

fn statement(p: &str, v: &str) -> Value {
    let (v, part) = v.split_once('/').unwrap_or((v, ""));
    let snak = |v: Value| json!({"mainsnak": {"snaktype": "value", "datavalue": {"value": v}}, "rank": "normal"});
    let item = |q: &str| json!({"entity-type": "item", "id": q});
    if v == "?" {
        return json!({"mainsnak": {"snaktype": "somevalue"}, "rank": "normal"});
    }
    match p {
        "P577" | "P580" => {
            let time = if v.len() == 4 { format!("+{v}-01-01T00:00:00Z") } else { format!("+{v}T00:00:00Z") };
            snak(json!({"time": time, "precision": if v.len() == 4 { 9 } else { 11 }}))
        }
        "P2047" => snak(json!({"amount": format!("+{v}"), "unit": "http://www.wikidata.org/entity/Q7727"})),
        "P1651" => {
            let mut s = snak(json!(v));
            s["qualifiers"] = json!({"P3831": [{"snaktype": "value", "datavalue": {"value": item("Q622550")}}]});
            s
        }
        // Given in a year, and a mark by somebody.
        "P166" | "P1411" | "P444" => {
            let mut s = snak(if p == "P444" { json!(v.replace('∕', "/")) } else { item(v) });
            let (by, year) = part.split_once('/').unwrap_or(("", part));
            s["qualifiers"] = json!({"P585": [{"snaktype": "value", "datavalue": {"value": {"time": format!("+{year}-00-00T00:00:00Z"), "precision": 9}}}], "P447": [{"snaktype": "value", "datavalue": {"value": item(by)}}]});
            s
        }
        _ if v.starts_with('Q') => {
            let mut s = snak(item(v));
            if part.starts_with('Q') {
                s["qualifiers"] = json!({"P453": [{"snaktype": "value", "datavalue": {"value": item(part)}}]});
            } else if !part.is_empty() {
                s["qualifiers"] = json!({"P4633": [{"snaktype": "value", "datavalue": {"value": part}}]});
            }
            s
        }
        _ => snak(json!(v)),
    }
}
fn entity(e: &Entry) -> Value {
    let texts: HashMap<&str, Value> = e.names.iter().map(|(l, n)| (*l, json!({"language": l, "value": n}))).collect();
    let mut claims: HashMap<&str, Vec<Value>> = HashMap::new();
    let when = if e.is == SHOW { "P580" } else { "P577" };
    for (p, v) in e.more.iter().filter(|m| m.0 != "wiki").copied().chain([("P31", e.is), (when, e.date)]).filter(|x| !x.1.is_empty()) {
        claims.entry(p).or_default().push(statement(p, v));
    }
    let mut pages: HashMap<String, Value> = (0..e.pages).map(|i| (format!("x{i}wiki"), json!({"title": "x"}))).collect();
    for (_, v) in e.more.iter().filter(|m| m.0 == "wiki") {
        pages.insert(format!("{}wiki", &v[..2]), json!({"title": &v[3..]}));
    }
    pages.insert("commonswiki".into(), json!({"title": "x"}));
    json!({"type": "item", "id": e.q, "labels": texts, "descriptions": {"en": {"language": "en", "value": format!("{} film", e.date)}}, "aliases": {}, "claims": claims, "sitelinks": pages})
}

fn wikidata(path: &str) -> Option<Answer> {
    let of = |k: &str| ENTRIES.iter().find(|e| e.q == k);
    if param(path, "action") == "wbgetentities" {
        let ids: Vec<&str> = param(path, "ids").split('|').collect();
        assert!(ids.len() <= 50, "too many at once");
        if ids.iter().any(|q| *q == "Q404404" || !q.starts_with('Q')) {
            return ok(json!({"error": {"code": "no-such-entity"}}));
        }
        let small = param(path, "props") == "labels";
        let language = param(path, "languages");
        let one = |q: &&str| {
            let Some(e) = of(q) else { return (q.to_string(), json!({"id": q, "missing": true})) };
            let name = e.names.iter().find(|n| n.0 == language).or(e.names.first()).unwrap();
            let label = json!({"id": q, "labels": {language: {"language": name.0, "value": name.1, "for-language": language}}});
            (q.to_string(), if small { label } else { entity(e) })
        };
        return ok(json!({"entities": ids.iter().map(one).collect::<serde_json::Map<_, _>>(), "success": 1}));
    }
    if param(path, "prop") == "pageprops" {
        let page = |q: &str| {
            let file = of(q).and_then(|e| e.more.iter().find(|m| m.0 == "P18")).map(|m| m.1.replace(' ', "_"));
            file.map_or(json!({"title": q}), |f| json!({"title": q, "pageprops": {"page_image_free": f}}))
        };
        return ok(json!({"query": {"pages": param(path, "titles").split('|').map(page).collect::<Vec<_>>()}}));
    }
    // The search takes "=" as any other letter.
    let q = path.split_once("srsearch=")?.1;
    let (words, has) = q.split_once("haswbstatement:")?;
    let has: Vec<(&str, &str)> = has.split('|').filter_map(|h| h.split_once('=')).collect();
    let words: Vec<String> = words.split_whitespace().map(String::from).collect();
    let fits = |e: &&Entry| {
        let names = e.names.iter().map(|n| n.1.to_lowercase()).collect::<Vec<_>>().join(" ");
        let names: Vec<&str> = names.split([' ', ':', ',']).collect();
        has.iter().any(|(p, v)| if *p == "P31" { e.is == *v } else { e.more.contains(&(p, v)) }) && words.iter().all(|w| names.contains(&w.as_str()) || w == "the")
    };
    ok(json!({"query": {"search": ENTRIES.iter().filter(fits).map(|e| json!({"ns": 0, "title": e.q})).collect::<Vec<_>>()}}))
}

/// Wikidata's query service, for the three questions there are: by names, by numbers, and what things are called.
fn query(path: &str) -> Option<Answer> {
    let q = path.split_once("query=")?.1;
    let uri = |q: &str| json!({"value": format!("http://www.wikidata.org/entity/{q}")});
    let quoted = |s: &str| -> Vec<String> { s.split('"').skip(1).step_by(2).map(String::from).collect() };
    let mut rows = vec![];
    if q.contains("rdfs:label ?l") {
        let names = quoted(q.split_once("VALUES ?l{")?.1.split('}').next()?);
        for e in ENTRIES.iter().filter(|e| !e.is.is_empty() && q.contains(&format!("wd:{}", e.is))) {
            for n in e.names.iter().filter(|n| names.iter().any(|x| x == n.1)) {
                let mut row = json!({"l": {"value": n.1}, "i": uri(e.q), "n": {"value": e.pages.to_string()}});
                if !e.date.is_empty() {
                    row["d"] = json!({"value": e.date});
                }
                rows.push(row);
            }
        }
    } else if q.contains("?iLabel") {
        let language = q.split_once("wikibase:language \"")?.1.split(',').next()?;
        for k in q.split_once("VALUES ?i{")?.1.split('}').next()?.split_whitespace().filter_map(|k| k.strip_prefix("wd:")) {
            let e = ENTRIES.iter().find(|e| e.q == k);
            let name = e.map_or(k, |e| e.names.iter().find(|n| n.0 == language).or(e.names.first()).unwrap().1);
            let mut row = json!({"i": uri(k), "iLabel": {"value": name}});
            if let Some((_, f)) = e.and_then(|e| e.more.iter().find(|m| m.0 == "P18")) {
                row["p"] = json!({"value": format!("http://commons.wikimedia.org/wiki/Special:FilePath/{}", f.replace(' ', "%20"))});
            }
            rows.push(row);
        }
    } else {
        for part in q.split("VALUES ?v{").skip(1) {
            let p = part.split_once("wdt:")?.1.split(' ').next()?;
            for v in quoted(part.split('}').next()?) {
                rows.extend(ENTRIES.iter().filter(|e| e.more.contains(&(p, v.as_str()))).map(|e| json!({"p": {"value": p}, "v": {"value": v}, "i": uri(e.q)})));
            }
        }
    }
    ok(json!({"results": {"bindings": rows}}))
}

fn commons(path: &str, at: &str) -> Option<Answer> {
    let file = |t: &str| {
        let name = t.trim_start_matches("File:");
        let (w, h, licence, short) = match name {
            "Metropolis poster.jpg" | "Nosferatu poster 1922.jpg" => (3000, 4500, "pd", "Public domain"),
            "Metropolis still.jpg" => (1600, 1200, "cc-by-sa-4.0", "CC BY-SA 4.0"),
            "Metropolis logo.svg" => (300, 100, "pd", "Public domain"),
            "Not free.jpg" | "Nosferatu poster by a fan.jpg" => (3000, 4500, "cc-by-nc-4.0", "CC BY-NC 4.0"),
            _ => (3000, 4000, "cc-by-3.0", "CC BY 3.0"),
        };
        let wide: u32 = param(path, "iiurlwidth").parse().unwrap();
        let drawn = name.ends_with(".svg");
        let (url, tw) =
            if w > wide || drawn { (format!("{at}/pictures/thumb/{wide}px-{}?utm_source=x", name.replace(' ', "_")), wide) } else { (format!("{at}/pictures/{}", name.replace(' ', "_")), w) };
        json!({"title": t, "imageinfo": [{"width": w, "height": h, "thumburl": url, "thumbwidth": tw, "thumbheight": tw * h / w, "mime": if drawn { "image/svg+xml" } else { "image/jpeg" },
            "extmetadata": {"Artist": {"value": "<a href=\"x\">A. Maker</a>"}, "License": {"value": licence}, "LicenseShortName": {"value": short}}}]})
    };
    let files: Vec<&str> = if param(path, "generator") == "search" {
        if path.contains("Nosferatu\"") || path.contains("Nosferatu|") { vec!["File:Nosferatu poster by a fan.jpg", "File:Nosferatu house.jpg", "File:Nosferatu poster 1922.jpg"] } else { vec![] }
    } else {
        param(path, "titles").split('|').collect()
    };
    assert!(files.len() <= 50);
    let within = path.contains("incategory:");
    let page = |t: &str| {
        let mut p = file(t);
        if within {
            p["categories"] = json!([{"title": "Category:Nosferatu"}]);
        }
        p
    };
    ok(json!({"query": {"pages": files.into_iter().map(page).collect::<Vec<_>>()}}))
}

fn tvmaze(path: &str, at: &str) -> Option<Answer> {
    let image = |n: &str| json!({"medium": format!("{at}/pictures/{n}-m.jpg"), "original": format!("{at}/pictures/{n}.jpg")});
    let show = |id: i32, name: &str, day: &str, weight: i32, status: &str| {
        json!({"id": id, "name": name, "premiered": day, "ended": if status == "Ended" { json!("1933-01-01") } else { Value::Null }, "status": status, "weight": weight, "averageRuntime": 31, "genres": ["Drama"], "rating": {"average": 7.5},
            "network": {"name": "Radio Tower", "country": {"name": "Canada", "code": "CA"}}, "webChannel": null, "externals": {"imdb": format!("tt{id:07}"), "thetvdb": 5000 + id}, "image": image("show"), "summary": "<p>A keeper <b>waits</b>.</p>"})
    };
    let shows = [
        show(900, "Fog Signal", "1931-04-02", 60, "Running"),
        show(901, "Fog Signal", "1985-01-01", 55, "Ended"),
        show(902, "Tower of Lamps", "1960-02-02", 20, "Ended"),
        show(903, "Lamp Road", "1960-01-01", 40, "Ended"),
    ];
    if path.starts_with("search/shows") {
        let q = param(path, "q").to_lowercase();
        let l: Vec<Value> = shows.iter().filter(|s| s["name"].as_str().unwrap().to_lowercase().split(' ').any(|w| q.split(' ').any(|x| x == w))).map(|s| json!({"score": 1, "show": s})).collect();
        return ok(json!(l));
    }
    if path.starts_with("lookup/shows") {
        return if path.ends_with("imdb=tt0000902") { Some((301, "Location: https://api.tvmaze.com/shows/902\r\n", vec![])) } else { Some((404, "", b"null".to_vec())) };
    }
    if let Some(p) = path.strip_prefix("shows/") {
        let (id, rest) = p.split_at(3);
        let mut s = shows.iter().find(|s| s["id"].as_i64() == id.parse().ok())?.clone();
        if rest.starts_with("/akas") {
            return ok(if id == "902" { json!([{"name": "Der Lampenturm"}]) } else { json!([]) });
        }
        if rest.starts_with("/episodes") {
            return ok(
                json!([{"id": 1, "name": "First", "season": 1, "number": 1, "type": "regular"}, {"id": 9, "name": "How it was made", "season": 1, "number": null, "type": "insignificant_special", "airdate": "1931-12-24"}]),
            );
        }
        let person = |n: &str, part: &str| json!({"person": {"name": n, "image": image(n)}, "character": {"name": part, "image": null}, "self": false, "voice": false});
        s["_embedded"] = json!({
            "cast": [person("Ann Pilot", "The Keeper"), {"person": {"name": "Ben Host", "image": null}, "character": {"name": "Ben Host", "image": null}, "self": true}],
            "crew": [{"type": "Creator", "person": {"name": "Cora Ink", "image": null}}, {"type": "Caterer", "person": {"name": "Dan Pot", "image": null}}],
            "seasons": [{"id": 71, "number": 1, "name": "", "premiereDate": "1931-04-02", "endDate": "1931-06-01", "image": image("s1"), "summary": null}, {"id": 72, "number": 2, "name": "Storm", "premiereDate": "1932-04-02", "endDate": null, "image": null, "summary": "<p>More.</p>"}],
            "images": [
                {"type": "poster", "main": false, "resolutions": {"original": {"url": format!("{at}/pictures/p2.jpg"), "width": 680, "height": 1000}}},
                {"type": "poster", "main": true, "resolutions": {"original": {"url": format!("{at}/pictures/show.jpg"), "width": 680, "height": 1000}}},
                {"type": "background", "main": false, "resolutions": {"original": {"url": format!("{at}/pictures/b.jpg"), "width": 1920, "height": 1080}}}
            ],
            "akas": []
        });
        return ok(s);
    }
    if path.starts_with("seasons/7") {
        return ok(
            json!([{"id": 1, "name": "First Light", "season": 1, "number": 1, "type": "regular", "airdate": "1931-04-02", "runtime": 30, "rating": {"average": 8.1}, "image": image("e1"), "summary": "<p>The lamp is lit.</p>",
            "_embedded": {"guestcast": [{"person": {"name": "Eve Guest", "image": null}, "character": {"name": "A Sailor", "image": null}}], "guestcrew": [{"guestCrewType": "Director", "person": {"name": "Finn Lens", "image": null}}]}},
            {"id": 2, "name": "Rocks", "season": 1, "number": 2, "type": "regular", "airdate": "1931-04-09", "runtime": null, "rating": {"average": null}, "image": null, "summary": null, "_embedded": {"guestcast": [], "guestcrew": []}}]),
        );
    }
    None
}
