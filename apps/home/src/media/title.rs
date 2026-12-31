//! What rooms and screens ask: who a call is for, and whether somebody may see a title that has the name it has in the records.

use super::ask::{self, TICKS, word};
use super::places::{FIRST, Pen, SEEN, part, sid_of};
use super::query::inside;
use super::who::{May, Me, known};
use super::{Ask, Home, No, Q, find};
use crate::records::{Json, map, number, text};
use crate::web::watch::limit;
use lectusplay_library::know::Sort;
use serde_json::{Value, json};

/// The device and the person of a call with `?who=`. Whoever signed in is only themselves; a device of the whole home and that of an admin may name anybody.
pub fn person(home: &Home, a: &Ask) -> Result<(String, String), No> {
    let mut q = Q::of(&a.query);
    if let Some(w) = q.get("who").map(String::from) {
        q = q.with("userid", &w);
    }
    let me = Me::of(home, a, &q).filter(|m| !m.device.is_empty() && m.app.is_empty()).ok_or((401, "token"))?;
    let who = me.named(home, &q)?;
    Ok((me.device, if who.is_empty() { home.keep.admin() } else { who }))
}

/// `t` has `key`, "<sid>:<kind>:<xid>" and for an episode "|<season>x<number>" behind it. Of Home's own films Home knows all itself; of other services the app says `group`, `age` and `adult`, and what it does not say counts against it.
pub fn may_see(home: &Home, who: &str, t: &Value) -> bool {
    let (l, _) = limit(&home.keep, who);
    if l.is_empty() {
        return true;
    }
    let mut key = t["key"].as_str().unwrap_or("").splitn(3, ':');
    let (Some(sid), Some(kind), Some(xid)) = (key.next(), key.next(), key.next()) else { return false };
    if sid == sid_of(home) {
        return own(home, who, kind, xid);
    }
    let Some(l) = Json::read(&l) else { return false };
    let has = |j: &Json, k: &str, x: &str| j.list(k).iter().any(|t| matches!(t, Json::Text(t) if t == x));
    if matches!(l.get("services"), Some(Json::List(_))) && !has(&l, "services", sid) {
        return false;
    }
    if let Some(g) = l.get("groups").and_then(|g| g.get(&format!("{sid}:{kind}")))
        && t["group"].as_str().is_none_or(|x| has(g, "ids", x) != (g.str("mode") == "only"))
    {
        return false;
    }
    l.int("age").is_none_or(|most| !(t["adult"] == true && most < 18) && t["age"].as_i64().map_or(l.get("unrated") != Some(&Json::Bool(false)), |a| a <= most))
}

fn own(home: &Home, who: &str, kind: &str, xid: &str) -> bool {
    let Some(x) = home.library.get().map(|s| s.now()) else { return false };
    let (xid, episode) = if kind == "2" { xid.rsplit_once('|').unwrap_or((xid, "")) } else { (xid, "") };
    let (Some(i), may) = (x.shelf.find(xid), May::of(home, who)) else { return false };
    may.sees(&x, i) && (episode.is_empty() || inside(&x, i, true).into_iter().map(|n| x.at(n)).any(|e| e.sort == Sort::Episode && part(e) == episode && may.sees(&x, e)))
}

/// Something that plays on a screen: of the library, or of a service.
#[derive(Clone, Default)]
pub struct Thing {
    /// The item, or its file.
    pub item: String,
    pub file: String,
    pub sid: String,
    /// "1:<number>" of a film of a service.
    pub key: String,
}
impl Thing {
    pub fn read(b: &Value) -> Thing {
        let (id, own) = (word(b, "id"), word(b, "item").to_string());
        let key = if own.is_empty() { format!("{}:{id}", b["kind"].as_i64().unwrap_or(0)) } else { String::new() };
        Thing { item: own, file: word(b, "file").into(), sid: word(b, "sid").into(), key }
    }
    /// Whether this person may see it. Of something of a service only its number is known here, so for somebody with limits it counts as in `may_see`.
    pub fn is_for(&self, home: &Home, who: &str) -> bool {
        if !known(home, who) {
            return false;
        }
        if self.item.is_empty() {
            return home.keep.value(&format!("service|{}", self.sid)).is_some() && (limit(&home.keep, who).0.is_empty() || may_see(home, who, &json!({"key": format!("{}:{}", self.sid, self.key)})));
        }
        let Some(x) = home.library.get().map(|s| s.now()) else { return false };
        find(&x, &May::of(home, who), &ask::id(&self.item)).is_ok()
    }
    /// Writes how far somebody is in it, in milliseconds, as every device does.
    pub fn write(&self, home: &Home, who: &str, card: &Card, ms: u64, long: u64) -> Result<(), No> {
        if self.item.is_empty() {
            return self.of_service(home, who, card, ms as i64 / 1000, long as i64 / 1000);
        }
        let s = home.library.get().ok_or((404, "path"))?;
        let (x, id) = (s.now(), ask::id(&self.item));
        let i = find(&x, &May::of(home, who), &id)?;
        let named = [ask::id(&self.file), id];
        let file = named.iter().find_map(|n| i.files.iter().find(|f| n.len() >= 16 && f.id.starts_with(n.as_str()))).map_or("", |f| f.id.as_str());
        Pen { home, x: &x, places: &s.places.of(home, &x, who), who }.at(&i, file, ms as i64 * (TICKS / 1000))
    }
    fn of_service(&self, home: &Home, who: &str, c: &Card, pos: i64, len: i64) -> Result<(), No> {
        let (title, had) = (format!("{}:{}", self.sid, self.key), format!("seen|{who}|{}:{}", self.sid, self.key));
        if !self.key.starts_with("1:") || len <= 0 || pos < FIRST && home.keep.value(&had).is_none() {
            return Ok(());
        }
        let done = pos as f64 / len as f64 > SEEN;
        let v = map([("done", Json::Bool(done)), ("icon", text(&c.icon)), ("len", number(len)), ("name", text(&c.name)), ("pos", number(pos)), ("ver", text(&title)), ("year", number(c.year as i64))]);
        Ok(home.keep.write(&[(had, v)])?)
    }
}
/// What a record says of a film of a service.
#[derive(Clone, Default)]
pub struct Card {
    pub name: String,
    pub year: i32,
    pub icon: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keep::Keep;

    #[test]
    fn of_a_service() {
        let d = std::env::temp_dir().join(format!("lp-title-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let h = Home::new(Keep::open(&d, "x").unwrap(), None, &d);
        let set = |k: &str, v: &str| h.keep.write(&[(k.into(), Json::read(v).unwrap())]).unwrap();
        ["person|0", "person|7"].iter().for_each(|k| set(k, if k.ends_with('0') { "{\"name\":\"Mia\",\"admin\":true}" } else { "{\"name\":\"Leo\"}" }));
        let t = Thing::read(&json!({"sid": "aa", "kind": 1, "id": "7:a|b"}));
        assert!(!t.is_for(&h, "0"), "there is no such service");
        set("service|aa", "{\"name\":\"Atlas\"}");
        assert!(t.is_for(&h, "0") && t.is_for(&h, "7") && !t.is_for(&h, "55"));
        // How far somebody is; the first seconds do not count.
        let (c, k) = (Card { name: "The Kid".into(), year: 1921, icon: "http://a.example/p.jpg".into() }, "seen|7|aa:1:7:a|b");
        assert!(t.write(&h, "7", &c, 5_000, 600_000).is_ok());
        assert!(h.keep.value(k).is_none());
        assert!(t.write(&h, "7", &c, 65_000, 600_000).is_ok());
        assert_eq!(h.keep.value(k).unwrap(), r#"{"done":false,"icon":"http://a.example/p.jpg","len":600,"name":"The Kid","pos":65,"ver":"aa:1:7:a|b","year":1921}"#);
        assert!(t.write(&h, "7", &c, 590_000, 600_000).is_ok());
        assert!(h.keep.value(k).unwrap().contains("\"done\":true"));
        // A channel has no place.
        assert!(Thing::read(&json!({"sid": "aa", "kind": 0, "id": "9"})).write(&h, "7", &c, 65_000, 600_000).is_ok());
        assert!(h.keep.value("seen|7|aa:0:9").is_none());

        let sees = |l: &str, t: Value| {
            set("limit|7", l);
            may_see(&h, "7", &t)
        };
        assert!(sees("{\"services\":[\"aa\"]}", json!({"key": "aa:1:7"})) && !sees("{\"services\":[]}", json!({"key": "aa:1:7"})));
        let only = r#"{"groups":{"aa:1":{"mode":"only","ids":["5"]}}}"#;
        assert!(
            sees(only, json!({"key": "aa:1:7", "group": "5"})) && !sees(only, json!({"key": "aa:1:7", "group": "6"})) && !sees(only, json!({"key": "aa:1:7"})) && sees(only, json!({"key": "aa:0:7"}))
        );
        let age = r#"{"age":12,"unrated":false}"#;
        assert!(
            sees(age, json!({"key": "aa:1:7", "age": 12}))
                && !sees(age, json!({"key": "aa:1:7", "age": 13}))
                && !sees(age, json!({"key": "aa:1:7"}))
                && !sees(age, json!({"key": "aa:0:7", "age": 0, "adult": true}))
        );
        assert!([json!(null), json!({"key": "aa"}), json!({"key": 5})].iter().all(|t| !may_see(&h, "7", t) && may_see(&h, "0", t)));
        drop(h);
        let _ = std::fs::remove_dir_all(&d);
    }
}
