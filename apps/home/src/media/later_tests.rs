//! What was made ahead of time, as apps ask for it. It lies on the disk here as `convert::Later` leaves it.

use super::tests::{At, id, items, stock};
use super::*;

#[test]
fn timeline_and_chapters() {
    let h = At::with("later", |d| stock(d, items(), false).converts(&d.join("data/library")));
    let dir = h.dir.join("data/library");
    let (gate, cut) = (id("gate.mkv"), id("sub/gate cut.mkv"));
    let at = dir.join("later").join(&gate[..2]).join(&gate);
    std::fs::create_dir_all(&at).unwrap();
    let kept = json!({"tiles": {"every_ms": 10000, "wide": 320, "high": 134, "columns": 10, "rows": 10, "count": 130, "sheets": 2}, "chapters": [0]});
    for (name, b) in [("kept.json", kept.to_string()), ("0.jpg", "s".repeat(1000)), ("1.jpg", "second".into()), ("c0.jpg", "a chapter".into())] {
        std::fs::write(at.join(name), b).unwrap();
    }
    later::open(&h.home, &dir);
    let k = &h.home.keep;
    let tv = k.join("", "", "00112233aabbccdd", "TV", "tv").unwrap();
    h.put("person|0", r#"{"name":"Mia","admin":true}"#);
    h.put("person|7", r#"{"name":"Leo"}"#);
    h.put("limit|7", r#"{"age":7}"#);
    let leo = k.all().let_in("ffffffffffffffff", "Tablet", "tablet", "7").unwrap();

    let one = h.get(&format!("/Items/{gate}"), &tv);
    assert_eq!(one["Trickplay"], json!({gate.as_str(): {"320": {"Width": 320, "Height": 134, "TileWidth": 10, "TileHeight": 10, "ThumbnailCount": 130, "Interval": 10000, "Bandwidth": 8}}}));
    // In a list only for who wants it.
    let list = |fields: &str| h.get(&format!("/Items?ids={gate}&fields={fields}"), &tv)["Items"][0].clone();
    assert_eq!((list("Trickplay")["Trickplay"].is_object(), list("Overview").get("Trickplay")), (true, None));
    let sheet = |rest: &str, t: &str| h.raw(&format!("/Videos/{gate}/Trickplay/{rest}"), t);
    assert_eq!((sheet("320/0.jpg", &tv).1.len(), sheet(&format!("320/1.jpg?MediaSourceId={gate}"), &tv)), (1000, (200, "second".into())));
    for bad in ["320/2.jpg", "480/0.jpg", "320/x.jpg", "320/kept.json", "320/..%2F0.jpg", "320/-1.jpg", &format!("320/0.jpg?MediaSourceId={cut}")] {
        assert_eq!(sheet(bad, &tv).0, 404, "{bad}");
    }
    assert_eq!((sheet("320/0.jpg", &leo).0, sheet("320/0.jpg", "x").0), (404, 401));

    // The tag is enough for a chapter, as with every picture.
    let tag = one["Chapters"][0]["ImageTag"].as_str().unwrap();
    let chapter = |rest: &str, t: &str| h.raw(&format!("/Items/{gate}/Images/Chapter/{rest}"), t);
    assert_eq!((chapter(&format!("0?tag={tag}"), "x"), chapter("0", &tv)), ((200, "a chapter".into()), (200, "a chapter".into())));
    assert_eq!((chapter("0", "x").0, chapter("0?tag=1", "x").0, chapter("0", &leo).0, chapter("1", &tv).0, chapter(&format!("1?tag={tag}"), "x").0), (401, 401, 404, 404, 401));
    h.home.library.get().unwrap().stop();
}

#[test]
fn seasons_together_and_the_rest_alone() {
    let h = At::open("later-list", items(), false);
    let s = h.home.library.get().unwrap().now().shelf.clone();
    let l = later::films(&s);
    let names = |l: &[lectusplay_library::convert::Film]| l.iter().map(|f| f.path.file_name().unwrap().to_string_lossy().into_owned()).collect::<Vec<_>>();
    let l: Vec<Vec<String>> = l.iter().map(|g| names(g)).collect();
    // Two versions are two films; no trailer, and nothing that has no file.
    assert_eq!(l.iter().filter(|g| g.len() == 1 && (g[0] == "gate.mkv" || g[0] == "gate cut.mkv")).count(), 2, "{l:?}");
    let first = s.items.iter().find(|i| i.name() == "Season 1").unwrap();
    let want: Vec<String> =
        ["Part 1.1", "Part 1.2"].iter().filter_map(|n| s.within(&first.id).find(|e| e.name() == *n)?.files.first().map(|f| f.way.rsplit('/').next().unwrap().to_string())).collect();
    assert!(want.len() == 2 && l.contains(&want), "{want:?} {l:?}");
}
