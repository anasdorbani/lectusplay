//! Time and memory for a very large service: cargo run --release --example bench [titles]. Every name is made up on the spot.

use lectusplay_core::*;
use std::io::{BufReader, Read};
use std::sync::Arc;
use std::time::Instant;

const WORDS: &str = "harbour lantern river keeper silent broken winter garden salt tide marsh orchard copper north island paper glass storm autumn violet hollow meadow signal distant amber falcon quarry velvet thunder canyon ribbon cellar compass ember fable granite horizon ivory jungle kettle ladder mirror needle ocean pepper quiet raven saddle temple umber valley willow yonder zephyr anchor bramble candle drift echo feather gravel hearth inlet jasmine knot lagoon mosaic nectar opal prairie quill ridge shadow timber urchin vessel whistle yarrow beacon cinder dusk elm frost glacier heron iris juniper kelp linen maple nettle otter pebble reed sparrow thistle upland vine walnut";
const LANGS: [&str; 8] = ["EN", "FR", "DE", "ES", "AR", "IT", "PT", "NL"];
const GENRE: [&str; 8] = ["ACTION", "DRAMA", "COMEDY", "HORROR", "FAMILY", "CRIME", "SCIENCE FICTION", "WESTERN"];

/// Writes the service's answer while it is read, so that it takes no memory itself.
struct Answer {
    kind: Kind,
    next: usize,
    end: usize,
    left: std::io::Cursor<Vec<u8>>,
}
impl Read for Answer {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        loop {
            let n = self.left.read(b)?;
            if n > 0 || self.next > self.end {
                return Ok(n);
            }
            let i = self.next;
            self.next += 1;
            self.left = std::io::Cursor::new(if i == self.end { "]".into() } else { one(self.kind, i) }.into_bytes());
        }
    }
}

fn one(kind: Kind, i: usize) -> String {
    // Two in three titles are another version of one there already.
    let film = i / 3;
    let mut r = (film as u64 + 1).wrapping_mul(0x9E3779B97F4A7C15);
    let mut word = || {
        r ^= r >> 29;
        r = r.wrapping_mul(0xBF58476D1CE4E5B9);
        let w: Vec<&str> = WORDS.split(' ').collect();
        let w = w[(r >> 33) as usize % w.len()];
        w[..1].to_uppercase() + &w[1..]
    };
    let (a, b, c, d, e) = (word(), word(), word(), word(), word());
    let (lang, q) = (LANGS[i % 3 * 3 % 8], ["", " 4K", " FHD"][i % 3]);
    let comma = if i == 0 { "[" } else { "," };
    let cat = i % 64;
    match kind {
        Kind::Live => format!(
            "{comma}{{\"num\":{i},\"name\":\"{lang}: {a} {b} {}{q}\",\"stream_type\":\"live\",\"stream_id\":{i},\"stream_icon\":\"http://host.example/icon/{i}.png\",\"epg_channel_id\":\"{a}{film}.example\",\"added\":\"1700000000\",\"category_id\":\"{cat}\",\"tv_archive\":1,\"tv_archive_duration\":\"7\",\"direct_source\":\"\"}}",
            film % 90
        ),
        Kind::Movie => format!(
            "{comma}{{\"num\":{i},\"name\":\"{lang} - The {a} {b} of {c} ({}){q}\",\"stream_type\":\"movie\",\"stream_id\":{i},\"stream_icon\":\"http://host.example/poster/{i}.jpg\",\"rating\":\"{}.{}\",\"added\":\"{}\",\"category_id\":\"{cat}\",\"container_extension\":\"mkv\",\"direct_source\":\"\"}}",
            1950 + film % 75,
            film % 10,
            i % 10,
            1700000000 + i
        ),
        Kind::Series => format!(
            "{comma}{{\"num\":{i},\"name\":\"{lang} - {a} {b} {c}{q}\",\"series_id\":{i},\"cover\":\"http://host.example/cover/{i}.jpg\",\"plot\":\"A {d} finds a {e} by the {a}, and nobody in {c} believes it until the {b} returns.\",\"cast\":\"{d} {e}, {c} {a}\",\"genre\":\"Drama\",\"releaseDate\":\"{}-05-01\",\"rating\":\"7.{}\",\"last_modified\":\"{}\",\"category_id\":\"{cat}\"}}",
            1980 + film % 45,
            i % 10,
            1700000000 + i
        ),
    }
}

fn list(kind: Kind, n: usize) -> List {
    let cats: Vec<String> = (0..64).map(|i| format!("{{\"category_id\":\"{i}\",\"category_name\":\"{} | {}\"}}", LANGS[i % 8], GENRE[i / 8])).collect();
    let cats = format!("[{}]", cats.join(","));
    read_lists(1, kind, cats.as_bytes(), BufReader::new(Answer { kind, next: 0, end: n, left: Default::default() }))
}

fn memory(what: &str) -> f64 {
    let s = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    s.lines().find(|l| l.starts_with(what)).and_then(|l| l.split_whitespace().nth(1)?.parse::<f64>().ok()).unwrap_or(0.0) / 1024.0
}

fn step<T>(what: &str, f: impl FnOnce() -> T) -> T {
    let t = Instant::now();
    let r = f();
    println!("{what:<44}{:>8.0} ms   memory now {:>4.0} MB, at most {:>4.0} MB", t.elapsed().as_secs_f64() * 1000.0, memory("VmRSS"), memory("VmHWM"));
    r
}

fn main() {
    let n: usize = std::env::args().nth(1).and_then(|x| x.parse().ok()).unwrap_or(200_000);
    let (live, series) = (n / 10, n / 5);
    println!("{n} titles: {live} channels, {} movies, {series} shows; {} threads", n - live - series, std::thread::available_parallelism().map_or(0, |x| x.get()));
    let lists = step("read the service's lists, one after another", || [list(Kind::Live, live), list(Kind::Movie, n - live - series), list(Kind::Series, series)]);
    let mut files: Vec<Vec<u8>> = vec![Vec::new(); 3];
    step("save", || lists.iter().zip(&mut files).for_each(|(l, f)| l.save(f).unwrap()));
    println!("{:<44}{:>8.1} MB", "  size of the files", files.iter().map(Vec::len).sum::<usize>() as f64 / 1048576.0);
    drop(lists);
    let lists: Vec<Arc<List>> = step("load what was saved", || files.iter().map(|f| Arc::new(List::load(1, &f[..]).unwrap())).collect());
    drop(files);
    // What the admin set for a child: half of the groups, and an age that has to be looked up by name.
    let mut ages = Ages::default();
    (0..30_000).for_each(|i| ages.add(&format!("The Harbour Lantern of Tide {i}"), 1950 + i % 75, (i % 19) as u8));
    let groups = [Kind::Live, Kind::Movie, Kind::Series].map(|kind| GroupLimit { service: 1, kind, only: true, ids: (0..32).map(|i| i.to_string()).collect() }).to_vec();
    let limited = Some(Limited { limits: Limits { groups, age: Some(12), ..Default::default() }, ages: Arc::new(ages) });
    step("the same with the limits of a child", || drop(Catalog::new(lists.clone(), &CatalogOptions { limited, ..Default::default() })));
    let c = step("one catalog, versions joined", || Catalog::new(lists.clone(), &CatalogOptions::default()));
    println!("{:<44}{:>8}", "  titles left", c.count(Kind::Live) + c.count(Kind::Movie) + c.count(Kind::Series));
    step("prepare the search", || c.prepare_search());
    let mut worst = 0f64;
    let mut all: Vec<(f64, String, usize)> = Vec::new();
    for q in ["the silent garden", "harbour lantern 2011", "en winter tide", "kepeer of salt", "x", "raven 4k fr", "zzzz", "drama", "a e i o", "sports 24"] {
        for (i, ch) in q.char_indices() {
            let typed = &q[..i + ch.len_utf8()];
            // The middle one of nine, as other programs run here too; the worst single one is told as well.
            let mut l: Vec<(f64, usize)> = Vec::new();
            for _ in 0..9 {
                let t = Instant::now();
                let f = c.search(typed, Kinds::ALL, 60);
                l.push((t.elapsed().as_secs_f64() * 1000.0, f.hits.len()));
            }
            l.sort_by(|a, b| a.0.total_cmp(&b.0));
            worst = worst.max(l[8].0);
            all.push((l[4].0, typed.into(), l[4].1));
        }
    }
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    let at = |p: f64| all[((all.len() - 1) as f64 * p) as usize].0;
    println!(
        "search, for each key pressed ({} texts, 9 times each): half under {:.2} ms, 95 % under {:.2} ms, the slowest {:.2} ms (\"{}\", {} hits)",
        all.len(),
        at(0.5),
        at(0.95),
        at(1.0),
        all[all.len() - 1].1,
        all[all.len() - 1].2
    );
    println!("memory at the end {:.0} MB", memory("VmRSS"));
}
