//! Books read through `/media`, their places, and files that somebody saves.

use super::tests::{At, id, item};
use super::*;
use lectusplay_library::know::Sort;
use lectusplay_library::{File, More, Shot};

/// One file in a ZIP, not packed.
fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let (mut out, mut list) = (vec![], vec![]);
    for (name, b) in files {
        let at = (out.len() as u32).to_le_bytes();
        let size = (b.len() as u32).to_le_bytes();
        let head = [&[20, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0][..], &size, &size, &(name.len() as u16).to_le_bytes(), &[0, 0]].concat();
        out.extend([b"PK\x03\x04", &head[..], name.as_bytes(), b].concat());
        list.extend([b"PK\x01\x02\x14\0", &head[..], &[0; 10], &at, name.as_bytes()].concat());
    }
    let n = [files.len() as u8, 0, files.len() as u8, 0];
    let end = [b"PK\x05\x06\0\0\0\0", &n[..], &(list.len() as u32).to_le_bytes(), &(out.len() as u32).to_le_bytes(), &[0, 0]].concat();
    [out, list, end].concat()
}
/// One black dot.
const GIF: &[u8] = b"GIF89a\x01\0\x01\0\x80\0\0\0\0\0\xff\xff\xff,\0\0\0\0\x01\0\x01\0\0\x02\x02D\x01\0;";

#[test]
fn books_and_places() {
    let book = |name: &str, way: &str, folder: &str| {
        let mut b = item(Sort::Book, name, folder);
        b.files = vec![File { id: id(way), way: way.into(), ..File::default() }];
        b
    };
    let mut photo = item(Sort::Photo, "Boat", "films");
    photo.files = vec![File { id: id("p.jpg"), way: "sub/my boat é.jpg".into(), size: 7, ..File::default() }];
    let taken = |t: &str| Some(Box::new(More { photo: Some(Box::new(Shot { taken: t.into(), ..Shot::default() })), ..More::default() }));
    photo.more = taken("2021-05-01T14:03:00");
    photo.facts.date = Some("2021-05-01".into());
    let mut early = item(Sort::Photo, "Dawn", "films");
    (early.more, early.facts.date) = (taken("2021-05-01T05:10:00"), Some("2021-05-01".into()));
    let l = vec![book("Moby-Dick", "moby.epub", "films"), book("Rain", "rain.cbz", "films"), book("Secret", "s.pdf", "0a1b2c3d"), book("Bad", "bad.pdf", "films"), photo, early];
    let h = At::with("read", |d| {
        std::fs::create_dir_all(d.join("films/sub")).unwrap();
        let page = "<body><h1>Loomings</h1><p>Call me <i>Ishmael</i>.</p><img src=\"w.gif\"/></body>";
        let opf = r#"<package><manifest><item id="a" href="a.html"/></manifest><spine><itemref idref="a"/></spine></package>"#;
        std::fs::write(d.join("films/moby.epub"), zip(&[("b.opf", opf.as_bytes()), ("a.html", page.as_bytes()), ("w.gif", GIF)])).unwrap();
        std::fs::write(d.join("films/rain.cbz"), zip(&[("1.gif", GIF), ("2.gif", GIF)])).unwrap();
        std::fs::write(d.join("films/bad.pdf"), "%PDF-1.4").unwrap();
        std::fs::write(d.join("films/sub/my boat é.jpg"), "picture").unwrap();
        super::tests::stock(d, l, false)
    });
    let k = &h.home.keep;
    let t = k.join("", "", "00112233aabbccdd", "TV", "tv").unwrap();
    h.put("person|0", r#"{"name":"Mia","admin":true}"#);
    h.put("person|8", r#"{"name":"Ada"}"#);
    let ada = k.all().let_in("ffffffffffffffff", "Tablet", "tablet", "8").unwrap();
    let sid = crate::web::watch::sid(&k.id);
    h.put("limit|8", &format!(r#"{{"groups":{{"{sid}:1":{{"mode":"not","ids":["0a1b2c3d"]}}}}}}"#));

    // An EPUB: what is in it, its text, and a picture that needs no token but the pass.
    let (moby, rain) = (id("Moby-Dick"), id("Rain"));
    let b = h.get(&format!("/Items/{moby}/Read"), &ada);
    assert_eq!((&b["Parts"], &b["Chapters"][0]["Name"], &b["Kind"], b.get("Place")), (&json!([24]), &json!("Loomings"), &json!("epub"), None));
    let l = h.get(&format!("/Items/{moby}/Read/0"), &ada);
    assert_eq!((&l[1]["text"][1], &l[2]["src"]), (&json!({"t": "Ishmael", "s": 2}), &json!("w.gif")));
    let pass = b["Pass"].as_str().unwrap();
    let picture = |of: &str, pass: &str| h.raw(&format!("/Items/{of}/Read/picture?name=w.gif&pass={pass}"), "").0;
    assert_eq!((picture(&moby, pass), picture(&rain, pass), picture(&moby, &format!("{pass}0")), picture(&moby, "1.a.8.b")), (200, 401, 401, 401));
    assert_eq!((h.raw(&format!("/Items/{moby}/Read/7"), &ada).0, h.raw(&format!("/Items/{moby}/Read"), "x").0), (404, 401));
    // A comic, one that is broken, and one that is not for her.
    let c = h.get(&format!("/Items/{rain}/Read"), &ada);
    let page = |n: u8| h.raw(&format!("/Items/{rain}/Read/page/{n}?width=700&pass={}", c["Pass"].as_str().unwrap()), "").0;
    assert_eq!((&c["Pages"], page(1), page(2)), (&json!(2), 200, 404));
    assert_eq!(h.raw(&format!("/Items/{}/Read", id("Bad")), &ada), (409, r#"{"why":"This book cannot be opened."}"#.into()));
    let secret = format!("/Items/{}", id("Secret"));
    assert_eq!(
        (h.raw(&format!("{secret}/Read"), &ada).0, h.raw(&format!("{secret}/Save"), &ada).0, h.send("POST", &format!("{secret}/Read"), json!({"Part": 0, "At": 0, "Share": 1}), &ada).0),
        (404, 404, 404)
    );

    // Places are of one person, and a book that was begun is found again.
    let at = |of: &str, b: Value, t: &str| h.send("POST", &format!("/Items/{of}/Read"), b, t).0;
    assert_eq!((at(&moby, json!({"Part": 0, "At": 9, "Share": 375}), &ada), at(&rain, json!({"Part": 1, "At": 0, "Share": 1000}), &ada)), (204, 204));
    assert_eq!((at(&moby, json!({"Part": 0, "At": 9, "Share": 1001}), &ada), at(&moby, json!({"Part": -1, "At": 9, "Share": 1}), &ada), at(&moby, json!(null), &ada)), (400, 400, 400));
    let had = h.record(&format!("read|8|{sid}:1:{}", &moby[..16]));
    assert_eq!((had["at"].as_i64(), had["share"].as_i64(), had["done"].as_bool(), had["name"].as_str()), (Some(9), Some(375), Some(false), Some("Moby-Dick")));
    assert_eq!(h.get(&format!("/Items/{moby}/Read"), &ada)["Place"], json!({"Part": 0, "At": 9, "Share": 375, "Done": false}));
    let going = "/Items?recursive=true&includeItemTypes=Book&filters=IsResumable";
    assert_eq!((h.names(going, &ada), h.names(going, &t), h.names("/Items?recursive=true&includeItemTypes=Book&isPlayed=true", &ada)), ("Moby-Dick".into(), "".into(), "Rain".into()));
    let u = &h.get(&format!("/Items/{moby}"), &ada)["UserData"];
    assert_eq!((u["PlayedPercentage"].as_f64(), u["Played"].as_bool()), (Some(37.5), Some(false)));
    assert_eq!((h.send("DELETE", &format!("/Items/{moby}/Read"), Value::Null, &ada).0, h.names(going, &ada)), (204, "".into()));

    // A photo to take along, with its name; and the order of a day, by the clock of the camera.
    let s = h.get(&format!("/Items/{}/Save", id("Boat")), &ada);
    let (code, all) = crate::web::tests::ask(h.port, &format!("GET {} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n", s["Url"].as_str().unwrap()));
    assert!(code == 200 && all.ends_with("picture") && all.contains("filename*=UTF-8''my%20boat%20%C3%A9.jpg"), "{all}");
    let days = "/Items?recursive=true&includeItemTypes=Photo&sortBy=PremiereDate&sortOrder=Descending";
    assert_eq!((h.names(days, &ada), h.get(days, &ada)["Items"][1]["LectusTaken"].as_str().map(String::from)), ("Boat,Dawn".into(), Some("2021-05-01T05:10:00".into())));
    // Which kinds there are for her, and only those of one kind.
    let full = |who: &str| h.get("/UserViews", who)["Items"].as_array().unwrap().iter().map(|v| v["LectusCount"].as_u64().unwrap()).collect::<Vec<_>>();
    assert_eq!((full(&ada).iter().sum::<u64>(), full(&t).iter().sum::<u64>()), (5, 6));
    assert_eq!((h.names(&format!("{days}&lectusKind=mixed,music"), &ada), h.names(&format!("{days}&lectusKind=photos"), &ada)), ("Boat,Dawn".into(), "".into()));
    // A heart, and what is not hers any more is gone, also with the address from before.
    assert_eq!(h.send("POST", &format!("/UserFavoriteItems/{}", id("Boat")), Value::Null, &ada).0, 200);
    assert_eq!(h.names("/Items?recursive=true&isFavorite=true", &ada), "Boat");
    h.put("limit|8", &format!(r#"{{"groups":{{"{sid}:1":{{"mode":"not","ids":["films"]}}}}}}"#));
    assert_eq!(picture(&moby, pass), 404);
    assert!(h.home.keep.let_go("ffffffffffffffff").is_ok_and(|x| x));
    assert_eq!(picture(&moby, pass), 401);
}
