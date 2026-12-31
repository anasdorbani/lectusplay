//! Places: told by another app, read by everybody.

use super::tests::{At, id, items};
use super::*;
use crate::keep::now;
use lectusplay_library::know::Sort;
use serde_json::json;

const TV: &str = "00112233aabbccdd";

#[test]
fn from_another_app() {
    let h = At::open("places", items(), true);
    let k = &h.home.keep;
    let tv = k.join("", "", TV, "TV", "tv").unwrap();
    h.put("person|0", r#"{"name":"Mia","admin":true}"#);
    h.put("person|7", r#"{"name":"Leo","kids":true}"#);
    let kodi = k.all().let_app_in("eeeeeeeeeeeeeeee", "Kodi", "tv", "0", "Kodi 21").unwrap();
    let sid = crate::web::watch::sid(&k.id);
    let (gate, cut) = (id("gate.mkv"), id("sub/gate cut.mkv"));
    let film = format!("seen|0|{sid}:1:{}", &gate[..16]);
    let tell = |what: &str, item: &str, file: &str, secs: i64| {
        h.send("POST", &format!("/Sessions/Playing{what}"), json!({"ItemId": item, "MediaSourceId": file, "PositionTicks": secs * 10_000_000, "PlaySessionId": "s1"}), &kodi).0
    };

    // The first seconds are no place yet.
    assert_eq!((tell("", &gate, &cut, 0), tell("/Progress", &gate, &cut, 5)), (204, 204));
    assert_eq!(h.record(&film), Value::Null);
    assert_eq!(tell("/Stopped", &gate, &cut, 45), 204);
    let r = h.record(&film);
    assert_eq!((r["pos"].as_i64(), r["len"].as_i64(), r["done"].as_bool(), r["name"].as_str(), r["year"].as_i64()), (Some(45), Some(90), Some(false), Some("The Copper Gate"), Some(1994)));
    assert_eq!(r["ver"], format!("{sid}:1:{}", &cut[..16]), "which version it was");
    // Everybody at home reads the same, and the whole title has it, whatever version was played.
    for t in [&tv, &kodi] {
        let u = &h.get(&format!("/Items/{gate}?userId=0"), t)["UserData"];
        assert_eq!((u["PlaybackPositionTicks"].as_i64(), u["PlayedPercentage"].as_f64(), u["Played"].as_bool(), u["ItemId"].as_str()), (Some(450_000_000), Some(50.), Some(false), Some(&*gate)));
    }
    assert_eq!((h.names("/UserItems/Resume?userId=0", &tv), h.names("/UserItems/Resume?userId=7", &tv)), ("The Copper Gate".into(), "".into()));
    assert_eq!(h.names("/Items?recursive=true&filters=IsResumable&userId=0", &tv), "The Copper Gate");
    // At its end it is seen, and no more to go on with.
    assert_eq!(tell("/Stopped", &gate, "", 85), 204);
    assert_eq!((h.record(&film)["done"].as_bool(), h.names("/UserItems/Resume?userId=0", &tv)), (Some(true), "".into()));
    assert_eq!(h.names("/Items?recursive=true&includeItemTypes=Movie&isPlayed=true&userId=0", &tv), "The Copper Gate");
    assert_eq!(h.names("/Items?recursive=true&includeItemTypes=Movie&filters=IsUnplayed&userId=0", &tv), "Élan of a River");
    // A device of LectusPlay writes its own records: what it tells here changes none.
    let before = h.record(&film);
    assert_eq!(h.send("POST", "/Sessions/Playing/Stopped", json!({"ItemId": gate, "PositionTicks": 300_000_000}), &tv).0, 204);
    assert_eq!(h.record(&film), before);
    // What is no report.
    assert_eq!((h.send("POST", "/Sessions/Playing", json!({"ItemId": id("no")}), &kodi).0, h.send("POST", "/Sessions/Playing/x", json!({"ItemId": gate}), &kodi).0), (404, 404));
    assert_eq!(super::tests::ask(h.port, &format!("POST /media/Sessions/Playing HTTP/1.1\r\nAuthorization: Bearer {kodi}\r\nContent-Length: 1\r\n\r\n{{")).0, 400);
}

#[test]
fn of_lectusplay() {
    let h = At::open("ours", items(), false);
    let k = &h.home.keep;
    let tv = k.join("", "", TV, "TV", "tv").unwrap();
    h.put("person|0", r#"{"name":"Mia","admin":true}"#);
    let sid = crate::web::watch::sid(&k.id);
    let show = |part: &str| format!("seen|0|{sid}:2:lanterns|{part}");
    let done = r#"{"ep":"","len":0,"pos":0,"sub":"","done":true}"#;
    // Seen up to 1x2 in the app: 2x1 is next, not the special.
    h.put(&show("1x1"), done);
    assert_eq!(h.names("/Shows/NextUp?userId=0", &tv), "Part 1.2");
    h.put(&show("1x2"), done);
    assert_eq!(h.names("/Shows/NextUp?userId=0", &tv), "Part 2.1");
    assert_eq!(h.names("/Shows/NextUp?userId=0&seriesId=lanterns", &tv), "Part 2.1");
    assert_eq!(h.names("/Shows/NextUp?userId=0&nextUpDateCutoff=2099-01-01T00:00:00Z", &tv), "");
    let s = h.get("/Items/lanterns?userId=0", &tv);
    assert_eq!((s["UserData"]["UnplayedItemCount"].as_i64(), s["UserData"]["Played"].as_bool()), (Some(2), Some(false)));
    let one = h.get(&format!("/Items/{}?userId=0", id("Season 1")), &tv);
    assert_eq!((one["UserData"]["UnplayedItemCount"].as_i64(), one["UserData"]["Played"].as_bool(), one["UserData"]["PlayedPercentage"].as_f64()), (Some(0), Some(true), Some(100.)));
    // Begun ones are in both, unless somebody does not want that.
    h.put(&show("2x1"), r#"{"len":90,"pos":30,"done":false}"#);
    assert_eq!(
        (h.names("/UserItems/Resume?userId=0", &tv), h.names("/Shows/NextUp?userId=0", &tv), h.names("/Shows/NextUp?userId=0&enableResumable=false", &tv)),
        ("Part 2.1".into(), "Part 2.1".into(), "".into())
    );
    // Finished more than a year ago: nobody waits for the next one.
    let old = At::open("old", items(), false);
    let t = old.home.keep.join("", "", TV, "TV", "tv").unwrap();
    old.put("person|0", r#"{"name":"Mia","admin":true}"#);
    let long = now() - 400 * 86_400_000;
    let r = format!(r#"[{{"k":"seen|0|{}:2:lanterns|1x1","t":{long},"d":"{TV}","v":{{"done":true}}}}]"#, crate::web::watch::sid(&old.home.keep.id));
    let Some(crate::records::Json::List(l)) = crate::records::Json::read(&r) else { panic!() };
    old.home.keep.sync(0, &l).unwrap();
    assert_eq!(old.names("/Shows/NextUp?userId=0", &t), "");
}

#[test]
fn marks() {
    let h = At::open("marks", items(), false);
    let k = &h.home.keep;
    let tv = k.join("", "", TV, "TV", "tv").unwrap();
    h.put("person|0", r#"{"name":"Mia","admin":true}"#);
    h.put("person|7", r#"{"name":"Leo","kids":true}"#);
    let child = k.all().let_in("ffffffffffffffff", "Tablet", "tablet", "7").unwrap();
    let (gate, sid) = (id("gate.mkv"), crate::web::watch::sid(&k.id));
    let act = |m: &str, what: &str, i: &str| h.send(m, &format!("/{what}/{i}?userId=0"), Value::Null, &tv);
    // On the list and off again, as the app writes it.
    assert_eq!(act("POST", "UserFavoriteItems", &gate).1["IsFavorite"], true);
    let r = h.record(&format!("list|0|{sid}:1:{}", &gate[..16]));
    assert_eq!((r["name"].as_str(), r["year"].as_i64(), r["icon"].as_str().unwrap().starts_with(&format!("home:/Items/{gate}/Images/Primary?tag="))), (Some("The Copper Gate"), Some(1994), true));
    assert_eq!(h.names("/Items?recursive=true&isFavorite=true&userId=0", &tv), "The Copper Gate");
    assert_eq!(act("DELETE", "UserFavoriteItems", &gate).1["IsFavorite"], false);
    assert_eq!(h.record(&format!("list|0|{sid}:1:{}", &gate[..16])), Value::Null);
    // A whole show at once, and forgotten again.
    let (code, u) = act("POST", "UserPlayedItems", "lanterns");
    assert_eq!((code, u["Played"].as_bool(), u["UnplayedItemCount"].as_i64()), (200, Some(true), Some(0)));
    assert_eq!(h.record(&format!("seen|0|{sid}:2:lanterns|2x1"))["done"], true);
    assert_eq!((act("DELETE", "UserPlayedItems", "lanterns").1["UnplayedItemCount"].as_i64(), h.record(&format!("seen|0|{sid}:2:lanterns|2x1"))), (Some(4), Value::Null));
    // Parts of what is said.
    let change = |b: Value| h.send("POST", &format!("/UserItems/{gate}/UserData?userId=0"), b, &tv).1;
    assert_eq!(change(json!({"PlaybackPositionTicks": 300_000_000i64}))["PlaybackPositionTicks"], 300_000_000);
    assert_eq!(change(json!({"IsFavorite": true}))["PlaybackPositionTicks"], 300_000_000);
    assert_eq!(change(json!({"Played": true}))["Played"], true);
    assert_eq!((change(json!({"PlaybackPositionTicks": 0}))["Played"].as_bool(), change(json!({"Played": false}))["Played"].as_bool()), (Some(true), Some(false)));
    // A child writes only for themselves, and not about what they may not see.
    assert_eq!(h.send("POST", "/UserPlayedItems/lanterns?userId=0", Value::Null, &child).0, 403);
    assert_eq!(h.send("POST", &format!("/UserPlayedItems/{gate}"), Value::Null, &child).0, 404);
    assert_eq!(h.send("POST", "/UserPlayedItems/lanterns", Value::Null, &child).1["Played"], true);
    assert_eq!(h.get("/Items/lanterns?userId=0", &tv)["UserData"]["Played"], false);
}

#[test]
fn newest() {
    let mut l = items();
    // Two episodes of one show came last, then one film.
    for (n, i) in l.iter_mut().filter(|i| matches!(i.sort, Sort::Episode)).enumerate() {
        i.added = 1_900_000_000 + n as i64 * i64::from(n < 2);
    }
    let h = At::open("newest", l, false);
    let tv = h.home.keep.join("", "", TV, "TV", "tv").unwrap();
    let names = |q: &str| h.get(&format!("/Items/Latest?{q}"), &tv).as_array().unwrap().iter().map(|i| i["Name"].as_str().unwrap().to_string()).collect::<Vec<_>>().join(",");
    assert_eq!(names("limit=2"), "Lanterns,Birthday");
    assert_eq!((names("includeItemTypes=Movie"), names("parentId=films&limit=1")), ("The Copper Gate,Élan of a River".into(), "Birthday".into()));
    assert_eq!(names("groupItems=false&includeItemTypes=Episode").split(',').count(), 4);
}

#[test]
fn what_plays() {
    let h = At::open("sessions", items(), true);
    let k = &h.home.keep;
    let tv = k.join("", "", TV, "TV", "tv").unwrap();
    h.put("person|0", r#"{"name":"Mia","admin":true}"#);
    h.put("person|7", r#"{"name":"Leo","kids":true}"#);
    let child = k.all().let_in("ffffffffffffffff", "Tablet", "tablet", "7").unwrap();
    let kodi = k.all().let_app_in("eeeeeeeeeeeeeeee", "Box", "tv", "0", "Kodi 21").unwrap();
    assert_eq!(h.send("POST", "/Sessions/Playing", json!({"ItemId": id("gate.mkv"), "PositionTicks": 0, "PlayMethod": "strange"}), &kodi).0, 204);
    let l = h.get("/Sessions", &tv);
    let s = l.as_array().unwrap().iter().find(|s| s["Id"] == "eeeeeeeeeeeeeeee").expect("the admin sees who plays");
    assert_eq!(
        (s["NowPlayingItem"]["Name"].as_str(), s["Client"].as_str(), s["ApplicationVersion"].as_str(), s["UserName"].as_str(), s["PlayState"]["PlayMethod"].as_str()),
        (Some("The Copper Gate"), Some("Kodi"), Some("21"), Some("Mia"), Some("DirectPlay"))
    );
    let own = h.get("/Sessions", &child);
    assert_eq!((own.as_array().unwrap().len(), own[0]["Id"].as_str()), (1, Some("ffffffffffffffff")), "a child sees only its own device");
    assert_eq!((h.send("POST", "/Sessions/Capabilities/Full", json!({}), &kodi).0, h.send("POST", "/Sessions/Logout", Value::Null, &kodi).0, h.raw("/UserViews", &kodi).0), (204, 204, 401));
}
