//! The answers of the real Java app, one by one. See apps/core_golden.

use lectusplay_core::*;
use std::io::Read;
use std::path::PathBuf;

/// Where the questions and answers are: kept packed in the project, or fresh in the folder GOLDEN names.
fn folder() -> PathBuf {
    std::env::var_os("GOLDEN").filter(|x| !x.is_empty()).map_or_else(|| PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../core_golden/data")), PathBuf::from)
}

fn file(name: &str) -> Option<String> {
    let p = folder().join(name);
    if let Ok(b) = std::fs::read(&p) {
        return String::from_utf8(b).ok();
    }
    let mut s = String::new();
    let f = std::fs::File::open(p.with_file_name(format!("{}.gz", p.file_name()?.to_str()?))).ok()?;
    flate2::read::GzDecoder::new(f).read_to_string(&mut s).ok()?;
    Some(s)
}

/// "\u0009" and the like back to what they stand for.
fn plain(s: &str) -> String {
    let mut u: Vec<u16> = Vec::new();
    let mut rest = s;
    while let Some(i) = rest.find("\\u") {
        u.extend(rest[..i].encode_utf16());
        u.push(u16::from_str_radix(&rest[i + 2..i + 6], 16).unwrap());
        rest = &rest[i + 6..];
    }
    u.extend(rest.encode_utf16());
    String::from_utf16_lossy(&u)
}

fn field(s: &str) -> String {
    let mut o = String::new();
    for c in s.chars() {
        if c < ' ' || matches!(c, '\\' | '\x7f' | '\u{85}' | '\u{2028}' | '\u{2029}') { o += &format!("\\u{:04x}", c as u32) } else { o.push(c) }
    }
    o
}

fn name(n: &Name) -> String {
    format!("{}|{}|{}|{}|{}|{}|{}", n.title, n.language, n.year, n.quality, n.extra, n.season, n.tag.as_deref().unwrap_or("null"))
}

#[test]
fn names() {
    let answers = file("names.out").expect("the golden names");
    let what = ["movie", "show", "channel", "group", "plain", "same", "category", "language", "genres", "adult", "app", "spoken", "asked", "words", "episode"];
    let (mut all, mut wrong) = (0, vec![0; what.len()]);
    let (mut sigma, mut rare) = (0, 0);
    let mut shown = 0;
    let mut names = 0;
    for l in answers.lines() {
        let f: Vec<&str> = l.split('\t').collect();
        let raw = plain(&plain(f[0]));
        names += 1;
        let ep = testing::episode_groups(&raw);
        let movie = read_name(&raw, Kind::Movie);
        let mine = [
            name(&movie),
            name(&read_name(&raw, Kind::Series)),
            name(&read_name(&raw, Kind::Live)),
            group_key(&movie.title),
            testing::plain(&raw),
            testing::same(&raw),
            category_name(&raw),
            category_language(&raw).to_string(),
            genres(&raw).to_string(),
            is_adult(&raw).to_string(),
            streaming_app(&raw).map_or(-1, i32::from).to_string(),
            language_of_code(&raw).to_string(),
            testing::asked(&testing::plain(&raw)).to_string(),
            testing::words(&raw).join(" "),
            ep,
        ];
        for (i, m) in mine.iter().enumerate() {
            all += 1;
            let (java, rust) = (f[i + 1], field(m));
            if java != rust {
                // Two things where Java on a computer differs from Java on Android, and Rust does as Android and the Unicode standard do:
                // a Greek capital sigma before "_" or "-" ends its word, and letters above U+FFFF are letters when looking back.
                if raw.contains('Σ') && java.replace('ς', "σ") == rust.replace('ς', "σ") {
                    sigma += 1;
                    continue;
                }
                if (what[i] == "channel" || what[i] == "category") && raw.contains('𝐋') {
                    rare += 1;
                    continue;
                }
                wrong[i] += 1;
                if shown < 60 {
                    shown += 1;
                    println!("{} of {:?}\n  Java {java}\n  Rust {rust}", what[i], raw);
                }
            }
        }
    }
    let bad: usize = wrong.iter().sum();
    let same = all - bad - sigma - rare;
    println!(
        "names: {names} names, {all} answers, {same} the same ({:.3} %); {sigma} differ in a Greek sigma, {rare} after a letter above U+FFFF, {bad} for no known reason",
        100.0 * same as f64 / all as f64
    );
    for (w, n) in what.iter().zip(&wrong) {
        if *n > 0 {
            println!("  {w}: {n} differ")
        }
    }
    assert!(names > 15000);
    assert_eq!(bad, 0);
}

#[test]
fn order() {
    let names: Vec<String> = file("names.out").unwrap().lines().map(|l| plain(&plain(l.split('\t').next().unwrap()))).collect();
    let java: Vec<usize> = file("order.out").expect("the golden order").lines().map(|l| l.parse().unwrap()).collect();
    let rust = testing::sorted(&names);
    assert_eq!(java.len(), rust.len());
    let wrong: Vec<_> = java.iter().zip(&rust).filter(|(j, r)| j != r).collect();
    for (j, r) in wrong.iter().take(20) {
        println!("Java {:?}, Rust {:?}", names[**j], names[**r]);
    }
    println!("order: {} names, {} in another place", java.len(), wrong.len());
    assert!(wrong.is_empty());
}

// ---------------------------------------------------------------- whole services

use std::collections::BTreeMap;
use std::sync::Arc;

struct Tally {
    all: BTreeMap<String, (usize, usize)>,
    shown: usize,
}
impl Tally {
    fn lines(&mut self, set: &str, java: &[&str], rust: &[String]) {
        for i in 0..java.len().max(rust.len()) {
            let (j, r) = (java.get(i).copied().unwrap_or("nothing"), rust.get(i).map_or("nothing", String::as_str));
            let kind = if i < java.len() { j } else { r }.split('\t').next().unwrap_or("");
            let t = self.all.entry(kind.into()).or_default();
            t.0 += 1;
            if j != r {
                t.1 += 1;
                if self.shown < 25 {
                    self.shown += 1;
                    println!("{set}:\n  Java {j}\n  Rust {r}");
                }
            }
        }
    }
}

fn opt(s: Option<&str>) -> String {
    s.map_or("\\0".into(), field)
}

fn keys(c: &Catalog, l: impl IntoIterator<Item = u32>) -> String {
    l.into_iter().map(|i| short(&c.get(i).unwrap())).collect::<Vec<_>>().join(" ")
}
fn short(t: &Title) -> String {
    format!("{}:{}", t.kind as u8, t.id)
}

fn lists(set: &str) -> Vec<Arc<List>> {
    let f = |n: &str| file(&format!("sets/{set}/{n}"));
    if let Some(m) = f("list.m3u") {
        return vec![Arc::new(read_playlist(1, m.as_bytes()).unwrap())];
    }
    [(Kind::Live, "get_live_categories", "get_live_streams"), (Kind::Movie, "get_vod_categories", "get_vod_streams"), (Kind::Series, "get_series_categories", "get_series")]
        .map(|(k, c, t)| Arc::new(read_lists(1, k, f(&format!("{c}.json")).unwrap().as_bytes(), f(&format!("{t}.json")).unwrap().as_bytes())))
        .to_vec()
}

fn rust_answers(set: &str, big: bool) -> Vec<String> {
    let mut o = Vec::new();
    let lists = lists(set);
    let options = |merge, best_first, adult| CatalogOptions { merge, best_first, adult, service_names: vec![ServiceName { service: 1, name: "My TV".into() }], ..CatalogOptions::default() };
    let mut cats: Vec<Category> = lists.iter().flat_map(|l| l.categories()).collect();
    cats.sort_by_key(|c| c.kind);
    for c in &cats {
        o.push(format!("cat\t{}\t{}\t{}\t{}\t{}\t{}\t{}", c.kind as u8, field(&c.id), field(&c.name), c.language, c.genres, c.adult, c.count));
    }
    if !big {
        for l in &lists {
            for r in testing::rows(l) {
                o.push("item\t".to_string() + &r.iter().map(|x| opt(x.as_deref())).collect::<Vec<_>>().join("\t"));
            }
        }
        for e in lists.iter().flat_map(|l| l.all_episodes()) {
            o.push(format!("part\t{}\t{}\t{}\t{}\t{}\t{}", field(&e.show), e.season, e.number, e.id, field(&e.title), field(&e.url)));
        }
    }
    let queries = file(&format!("sets/{set}/queries.txt")).unwrap();
    for (merge, best, adult) in if big { vec![(true, true, true)] } else { vec![(true, true, true), (true, false, false), (false, false, false)] } {
        let first = merge && best;
        let c = Catalog::new(lists.clone(), &options(merge, best, adult));
        o.push(format!("catalog\t{merge}\t{best}\t{adult}\t{}\t{}\t{}", c.count(Kind::Live), c.count(Kind::Movie), c.count(Kind::Series)));
        for kind in [Kind::Live, Kind::Movie, Kind::Series].into_iter().filter(|_| !big) {
            for t in c.list_titles(&Filter { kind, ..Filter::default() }, 0, usize::MAX).0 {
                o.push(format!(
                    "title\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                    keys(&c, testing::chain(&c, t.number)),
                    field(&t.name),
                    t.year,
                    t.genres,
                    t.added,
                    (t.rating * 1000.0 + 0.5).floor(),
                    field(&format!("{}|{}", t.quality_mark, t.language_mark)),
                    c.apps_of(t.number) as i64,
                    opt(t.category.map(|x| c.categories()[x as usize].id.as_str()))
                ));
                if t.versions > 1 && first {
                    for lang in 0..3 {
                        let v = c.versions(t.number, lang);
                        o.push(format!(
                            "versions\t{lang}\t{}\t{}",
                            v.iter().map(|x| short(&x.title)).collect::<Vec<_>>().join(" "),
                            field(&v.iter().map(|x| x.label.as_str()).collect::<Vec<_>>().join("|"))
                        ));
                    }
                }
            }
        }
        if first {
            for kind in [Kind::Live, Kind::Movie, Kind::Series] {
                let l = c.list_titles(&Filter { kind, order: Order::Name, ..Filter::default() }, 0, usize::MAX).0;
                o.push(format!("order\t{}", l.iter().map(short).collect::<Vec<_>>().join(" ")));
            }
            for (g, name) in GENRES.iter().enumerate() {
                for x in c.channel_groups(g as u8) {
                    o.push(format!("group\t{name}\t{}\t{}", field(&x.name), keys(&c, x.channels)));
                }
            }
            for k in [Kind::Movie, Kind::Series] {
                for x in c.app_shelves(k) {
                    o.push(format!("on\t{}\t{}\t{}\t{}", k as u8, x.name, x.count, keys(&c, x.top)));
                }
            }
        }
        for q in queries.lines() {
            for kinds in if first { vec![7, 2] } else { vec![7] } {
                let f = c.search(q, if kinds == 7 { Kinds::ALL } else { Kinds { live: false, movies: true, series: false } }, 50);
                let l = |l: &[Hit]| l.iter().map(|h| format!("{}/{} ", h.level, short(&h.title))).collect::<String>();
                o.push(format!("search\t{}\t{kinds}\t{}\t{}\t{}", field(q), l(&f.hits), l(&f.others), opt(f.instead.as_deref())));
            }
        }
    }
    for l in file(&format!("sets/{set}/episodes.txt")).unwrap_or_default().lines() {
        for e in read_episodes(l.as_bytes(), "The Keeper's Log").unwrap() {
            o.push(format!("episode\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}", e.id, e.season, e.number, field(&e.title), e.extension, e.seconds, e.picture, field(&e.plot), e.day, e.added));
        }
    }
    if let Some(g) = file(&format!("sets/{set}/guide.xml")) {
        let (mut l, whole) = read_guide(g.as_bytes(), &guide_channels(&lists), 0, i64::MAX).unwrap();
        assert!(whole);
        l.sort_by(|a, b| (&a.channel, a.start, &a.title).cmp(&(&b.channel, b.start, &b.title)));
        o.extend(l.iter().map(|p| format!("prog\t{}\t{}\t{}\t{}\t{}", field(&p.channel), p.start, p.stop, field(&p.title), opt(p.text.as_deref()))));
    }
    o
}

#[test]
fn services() {
    let mut t = Tally { all: BTreeMap::new(), shown: 0 };
    let mut sets = 0;
    for set in ["test", "many", "apps", "odd", "mess", "m3u", "big"] {
        let Some(java) = file(&format!("sets/{set}/java.out")) else {
            assert_eq!(set, "big", "only the big one may be missing");
            println!("(the 55,000 titles are only compared by core_golden/run.sh)");
            continue;
        };
        sets += 1;
        t.lines(set, &java.lines().collect::<Vec<_>>(), &rust_answers(set, set == "big"));
    }
    let (all, bad) = t.all.values().fold((0, 0), |s, x| (s.0 + x.0, s.1 + x.1));
    println!("services: {sets} services, {all} answers, {} the same ({:.3} %)", all - bad, 100.0 * (all - bad) as f64 / all as f64);
    for (k, (n, b)) in &t.all {
        println!("  {k}: {n}, {b} differ");
    }
    assert_eq!(bad, 0);
}
