//! Lists and guides written to a file and read back, whole and damaged.

use lectusplay_core::*;
use std::io::Read;
use std::sync::Arc;

fn golden(name: &str) -> String {
    let p = format!("{}/../core_golden/data/sets/{name}.gz", env!("CARGO_MANIFEST_DIR"));
    let mut s = String::new();
    flate2::read::GzDecoder::new(std::fs::File::open(p).unwrap()).read_to_string(&mut s).unwrap();
    s
}

fn lists() -> Vec<List> {
    let two = |k, c: &str, t: &str| read_lists(1, k, golden(&format!("odd/{c}.json")).as_bytes(), golden(&format!("odd/{t}.json")).as_bytes());
    vec![
        two(Kind::Live, "get_live_categories", "get_live_streams"),
        two(Kind::Movie, "get_vod_categories", "get_vod_streams"),
        two(Kind::Series, "get_series_categories", "get_series"),
        read_playlist(2, golden("m3u/list.m3u").as_bytes()).unwrap(),
        read_lists(3, Kind::Movie, &b"[]"[..], &b"[]"[..]),
    ]
}

fn bytes(l: &List) -> Vec<u8> {
    let mut b = Vec::new();
    l.save(&mut b).unwrap();
    b
}

fn guide() -> Vec<Programme> {
    let ids = ["a.uk", "b.uk", "c.uk"].map(String::from).into();
    read_guide(golden("m3u/guide.xml").as_bytes(), &ids, 0, i64::MAX).unwrap().0
}

/// Every title with all of its fields and versions, and what searches find.
fn all(l: Vec<List>) -> String {
    let c = Catalog::new(l.into_iter().map(Arc::new).collect(), &CatalogOptions { adult: true, ..CatalogOptions::default() });
    let mut s = format!("{:?}", c.categories());
    for kind in [Kind::Live, Kind::Movie, Kind::Series] {
        for t in c.list_titles(&Filter { kind, ..Filter::default() }, 0, usize::MAX).0 {
            s += &format!("{t:?}{:?}", c.versions(t.number, 1));
        }
    }
    for q in ["river", "the silent garden", "ada", "sport 3", "krimi", "gardn"] {
        s += &format!("{:?}", c.search(q, Kinds::ALL, 50));
    }
    s
}

#[test]
fn round_trip() {
    let (was, now): (Vec<List>, Vec<List>) = lists()
        .into_iter()
        .map(|l| {
            let b = bytes(&l);
            let service = l.categories().first().map_or(3, |c| c.service);
            let n = List::load(service, &b[..]).unwrap();
            assert_eq!(bytes(&n), b, "written again it is the same");
            assert_eq!((l.guide_url(), l.all_episodes(), l.complete(), l.len()), (n.guide_url(), n.all_episodes(), n.complete(), n.len()));
            assert_eq!(l.headers_for("http://host.example/2.ts"), n.headers_for("http://host.example/2.ts"));
            (l, n)
        })
        .unzip();
    assert_eq!(was[3].headers_for("http://host.example/2.ts").unwrap().user_agent, "VLC");
    assert!(was[3].guide_url() == "http://host.example/guide.xml" && !was[3].all_episodes().is_empty());
    let (a, b) = (all(was), all(now));
    assert!(a.len() > 1_000_000 && a == b, "the catalogs differ");
    // The number of the service is the one it is loaded for.
    let l = List::load(9, &bytes(&lists()[0])[..]).unwrap();
    assert!(l.categories().iter().all(|c| c.service == 9));

    let g = guide();
    let mut b = Vec::new();
    save_guide(&g, &mut b).unwrap();
    assert_eq!(load_guide_file(&b[..]).unwrap(), g);
    assert!(g.len() > 250);
    let mut b = Vec::new();
    let odd = [Programme { channel: "x".into(), start: i64::MIN, stop: i64::MAX, title: "é\n".into(), text: Some(String::new()) }];
    save_guide(&odd, &mut b).unwrap();
    assert_eq!(load_guide_file(&b[..]).unwrap(), odd);
}

/// Cut or changed anywhere it is an error, never a panic.
#[test]
fn damaged() {
    let mut g = Vec::new();
    save_guide(&guide(), &mut g).unwrap();
    let mut files: Vec<Vec<u8>> = lists().iter().map(bytes).collect();
    files.push(g);
    let mut tried = 0;
    for b in &files {
        let fails = |x: &[u8]| {
            assert!(List::load(1, x).is_err());
            assert!(load_guide_file(x).is_err());
        };
        for n in (0..b.len()).step_by(1000).chain(0..b.len().min(200)).chain(b.len() - 20..b.len()) {
            fails(&b[..n]);
            tried += 1;
        }
        let mut x = b.clone();
        let step = (b.len() / 300).max(1);
        for i in (0..b.len()).step_by(step).chain(0..b.len().min(100)) {
            for bit in [1, 0x80, 0xff] {
                x[i] ^= bit;
                fails(&x);
                x[i] ^= bit;
                tried += 1;
            }
        }
        x.push(0);
        fails(&x);
    }
    // Says it has four thousand million entries.
    for head in [b"STL\x01\x00\x00\xff\xff\xff\xff\x0f", b"STL\x01\x00\xff\xff\xff\xff\x0f\x00", b"STG\x01\xff\xff\xff\xff\x0f\x00\x00"] {
        assert!(List::load(1, &head[..]).is_err() && load_guide_file(&head[..]).is_err());
    }
    println!("{tried} damaged files, all refused");
}
