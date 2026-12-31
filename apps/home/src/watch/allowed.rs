//! Which records a browser gets, and which it may bring. The apps on devices have all of them (docs/home.md); a browser has those of the person who signed in, and never the login of a service.

use super::seal::Seal;
use crate::records::{Json, text};
use std::collections::HashMap;

/// Stands where a login is that stays with Home.
const KEPT: &str = "kept-by-home";
const KEPT_URL: &str = "http://kept.by.home/";
pub const PICTURE: &str = "/web/p/";

/// Who asks.
#[derive(Clone)]
pub struct Rights {
    /// The device.
    pub id: String,
    /// Who signed in on it.
    pub who: String,
    /// They are the admin, or somebody let it in for the whole home, as a TV.
    pub admin: bool,
}

/// The numbers of the services, the same as long as they are there.
pub fn numbers<'a>(sids: impl Iterator<Item = &'a str>) -> HashMap<String, u16> {
    let (mut l, mut o, mut had): (Vec<_>, HashMap<String, u16>, Vec<u16>) = (sids.collect(), HashMap::new(), vec![]);
    l.sort();
    for s in l {
        let mut n = s.get(..4).and_then(|h| u16::from_str_radix(h, 16).ok()).unwrap_or(1).max(1);
        while had.contains(&n) {
            n = n.wrapping_add(1).max(1);
        }
        had.push(n);
        o.insert(s.into(), n);
    }
    o
}

/// The services of a limit, when it names any.
fn services(limit: Option<&str>) -> Option<Vec<String>> {
    let l = Json::read(limit?)?;
    let Some(Json::List(l)) = l.get("services") else { return None };
    Some(l.iter().filter_map(|x| if let Json::Text(t) = x { Some(t.clone()) } else { None }).collect())
}

/// A record on its way out: nothing when it is none of this one's business. `limit` is that of who signed in.
pub fn out(r: &Rights, k: &str, v: Option<&str>, limit: Option<&str>, numbers: &HashMap<String, u16>, seal: &Seal) -> Option<Option<String>> {
    let mut p = k.split('|');
    let (kind, of) = (p.next()?, p.next()?);
    let mine = r.admin || of == r.who;
    match kind {
        "service" => {
            if !r.admin && services(limit).is_some_and(|l| !l.iter().any(|s| s == of)) {
                return None;
            }
            let Some(v) = v else { return Some(None) };
            let Some(Json::Map(mut m)) = Json::read(v) else { return None };
            for (k, with) in [("pass", KEPT), ("url", KEPT_URL), ("guide", KEPT_URL)] {
                if matches!(m.get(k), Some(Json::Text(t)) if !t.is_empty()) {
                    m.insert(k.into(), text(with));
                }
            }
            if let Some(Json::List(l)) = m.get_mut("links") {
                for (i, x) in l.iter_mut().enumerate() {
                    if let Json::Map(x) = x {
                        x.insert("url".into(), text(&format!("{KEPT_URL}{i}")));
                    }
                }
            }
            if !r.admin {
                m.insert("user".into(), text(""));
                if matches!(m.get("addresses"), Some(Json::List(l)) if !l.is_empty()) {
                    m.insert("addresses".into(), Json::List(vec![text(KEPT_URL)]));
                }
            }
            m.insert("n".into(), Json::Number(numbers.get(of)?.to_string()));
            Some(Some(Json::Map(m).text()))
        }
        "person" | "limit" | "used" | "more" | "last" | "bell" | "play" if mine => Some(v.map(String::from)),
        "pin" | "rule" if r.admin => Some(v.map(String::from)),
        "seen" | "list" | "love" if mine => Some(v.map(|v| icon(v, &|u| if u.starts_with("http") || u.starts_with("home:/") { Some(format!("{PICTURE}{}", seal.close("p", u))) } else { None }))),
        "hide" | "group" | "order" | "episodes" if mine => Some(v.map(String::from)),
        "set" => Some(v.map(String::from)),
        // Names and guides of the channels of a service.
        "chan" if r.admin || services(limit).is_none_or(|l| l.iter().any(|s| s == of)) => Some(v.map(String::from)),
        _ => None,
    }
}

/// The picture of a title gets another address, or none.
fn icon(v: &str, to: &dyn Fn(&str) -> Option<String>) -> String {
    match Json::read(v) {
        Some(Json::Map(mut m)) => {
            if let Some(Json::Text(u)) = m.get("icon").filter(|u| !matches!(u, Json::Text(t) if t.is_empty())) {
                let u = to(u).unwrap_or_default();
                m.insert("icon".into(), text(&u));
            }
            Json::Map(m).text()
        }
        _ => v.into(),
    }
}

/// A record that a browser brings, as it is kept; nothing when it may not. `had` is what is there now.
pub fn brought(r: &Rights, k: &str, v: Option<&str>, had: Option<&str>, seal: &Seal) -> Option<Option<String>> {
    let p: Vec<&str> = k.split('|').collect();
    let (kind, of) = (*p.first()?, *p.get(1)?);
    let mine = r.admin || of == r.who;
    let had = had.and_then(Json::read);
    match kind {
        "seen" | "list" | "love" if mine => Some(v.map(|v| icon(v, &|u| seal.open("p", u.strip_prefix(PICTURE)?)))),
        "last" | "bell" | "play" | "hide" | "group" | "order" | "episodes" if mine => Some(v.map(String::from)),
        // What this browser counts itself, and never less than it said before: nobody gets back time that way.
        "used" if mine && p.get(3) == Some(&r.id.as_str()) => {
            let min = |j: Option<&Json>| j.and_then(|j| j.int("min")).unwrap_or(0);
            let new = Json::read(v?)?;
            (min(Some(&new)) >= min(had.as_ref())).then(|| v.map(String::from))
        }
        "set" => Some(v.map(String::from)),
        // The own face and name, but not what one may.
        "person" if of == r.who && !r.admin => {
            let (Json::Map(mut m), Some(had)) = (Json::read(v?)?, had) else { return None };
            for k in ["admin", "kids"] {
                match had.get(k) {
                    Some(x) => m.insert(k.into(), Json::Bool(matches!(x, Json::Bool(true)))),
                    None => m.remove(k),
                };
            }
            Some(Some(Json::Map(m).text()))
        }
        "person" | "limit" | "pin" | "more" | "chan" if r.admin => Some(v.map(String::from)),
        "service" if r.admin => {
            let Some(v) = v else { return Some(None) };
            let Json::Map(mut m) = Json::read(v)? else { return None };
            m.remove("n");
            for k in ["pass", "url", "guide"] {
                if matches!(m.get(k), Some(Json::Text(t)) if t == KEPT || t == KEPT_URL) {
                    m.insert(k.into(), text(had.as_ref()?.str(k)));
                }
            }
            if let Some(Json::List(l)) = m.get_mut("links") {
                for x in l {
                    if let Some(i) = x.str("url").strip_prefix(KEPT_URL) {
                        let url = text(had.as_ref()?.list("links").get(i.parse::<usize>().ok()?)?.str("url"));
                        if let Json::Map(x) = x {
                            x.insert("url".into(), url);
                        }
                    }
                }
            }
            Some(Some(Json::Map(m).text()))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TV: &str = r#"{"addresses":["http://tv.example:8080"],"guide":"http://tv.example/xmltv?password=secret","name":"TV","pass":"secret","type":"xtream","url":"","user":"sam77"}"#;
    fn who(who: &str, admin: bool) -> Rights {
        Rights { id: "ab".repeat(8), who: who.into(), admin }
    }

    #[test]
    fn a_login_never_leaves() {
        let (s, n) = (Seal::new(&[3; 32]), numbers(["00aabbccddeeff00"].into_iter()));
        let of = |r: &Rights, v: &str, l: Option<&str>| out(r, "service|00aabbccddeeff00", Some(v), l, &n, &s);
        let m3u = r#"{"links":[{"name":"a","url":"http://x.example/secret","live":true}],"name":"P","type":"m3u","url":"http://x.example/list?secret"}"#;
        for (r, v) in [(who("0", true), TV), (who("5", false), TV), (who("0", true), m3u), (who("5", false), m3u)] {
            let o = of(&r, v, None).unwrap().unwrap();
            assert!(!o.contains("secret") && o.contains("\"n\":170"), "{o}");
            if !r.admin {
                assert!(!o.contains("sam77") && !o.contains(".example"), "{o}");
            }
        }
        // Only the services a person may use, and all of them without a limit.
        let child = who("5", false);
        assert!(of(&child, TV, Some(r#"{"services":["ff"]}"#)).is_none() && of(&child, TV, Some(r#"{"services":[]}"#)).is_none());
        assert!(of(&child, TV, Some(r#"{"services":["00aabbccddeeff00"]}"#)).is_some() && of(&child, TV, Some(r#"{"age":12}"#)).is_some());
        // The admin changes the name, and the login stays what it was.
        let admin = who("0", true);
        for v in [TV, m3u] {
            let back = of(&admin, v, None).unwrap().unwrap().replace("\"TV\"", "\"New\"");
            let kept = brought(&admin, "service|00aabbccddeeff00", Some(&back), Some(v), &s).unwrap().unwrap();
            assert_eq!(
                kept,
                v.replace("\"TV\"", "\"New\"")
                    .replace(r#""links":[{"name":"a","url":"http://x.example/secret","live":true}]"#, r#""links":[{"live":true,"name":"a","url":"http://x.example/secret"}]"#)
            );
            assert!(brought(&admin, "service|00aabbccddeeff00", Some(&back), None, &s).is_none(), "nothing was there to keep");
            assert!(brought(&child, "service|00aabbccddeeff00", Some(v), Some(v), &s).is_none() && brought(&child, "service|00aabbccddeeff00", None, Some(v), &s).is_none());
        }
    }

    #[test]
    fn only_what_is_theirs() {
        let (s, n) = (Seal::new(&[3; 32]), HashMap::new());
        let (child, admin) = (who("5", false), who("0", true));
        let v = Some(r#"{"min":10}"#);
        for k in [
            "person|0",
            "play|6|a",
            "love|6|a",
            "limit|6",
            "pin|5",
            "pin|0",
            "seen|0|t",
            "list|6|t",
            "last|0",
            "used|0|2027-01-01|ab",
            "more|6|x",
            "bell|0|1",
            "hide|0|a|b",
            "group|6|a",
            "order|0",
            "episodes|6|t",
            "device|1",
            "login|0",
            "",
            "x",
        ] {
            assert!(out(&child, k, v, None, &n, &s).is_none(), "{k}");
            assert!(brought(&child, k, v, None, &s).is_none(), "{k}");
        }
        for k in [
            "person|5",
            "limit|5",
            "seen|5|t",
            "list|5|t",
            "last|5",
            "used|5|2027-01-01|ab",
            "more|5|x",
            "bell|5|1",
            "play|5|a",
            "love|5|a",
            "hide|5|a|b",
            "group|5|a",
            "order|5",
            "episodes|5|t",
            "chan|ab|x",
            "chan|ab",
            "set|language",
        ] {
            assert!(out(&child, k, v, None, &n, &s).is_some(), "{k}");
        }
        for k in ["hide|5|a|b", "group|5|a", "order|5", "episodes|5|t"] {
            assert!(brought(&child, k, v, None, &s).is_some() && brought(&child, k, None, v, &s).is_some(), "{k}");
        }
        // What the home calls a channel says the admin, and only of a service one may have anybody hears.
        assert!(brought(&child, "chan|ab|x", v, None, &s).is_none() && brought(&admin, "chan|ab|x", v, None, &s).is_some());
        assert!(out(&child, "chan|ab|x", v, Some(r#"{"services":["cd"]}"#), &n, &s).is_none());
        assert!(brought(&child, "play|5|a", v, None, &s).is_some() && brought(&child, "play|5|a", None, v, &s).is_some());
        // No limits taken off, no minutes given, no time counted for another device or taken back.
        let mine = format!("used|5|2027-01-01|{}", child.id);
        for (k, new, had) in [("limit|5", None, v), ("limit|5", v, None), ("more|5|2027-01-01", v, None), ("used|5|2027-01-01|other", v, None), (&mine, Some(r#"{"min":3}"#), v), (&mine, None, v)] {
            assert!(brought(&child, k, new, had, &s).is_none(), "{k}");
        }
        assert!(brought(&child, &mine, Some(r#"{"min":11}"#), v, &s).is_some());
        let p = brought(&child, "person|5", Some(r#"{"name":"Kim","admin":true,"kids":false}"#), Some(r#"{"name":"K","kids":true}"#), &s).unwrap().unwrap();
        assert_eq!(p, r#"{"kids":true,"name":"Kim"}"#);
        assert!(brought(&child, "person|5", None, v, &s).is_none() && brought(&admin, "person|5", None, v, &s).is_some() && brought(&admin, "limit|5", v, None, &s).is_some());
        assert!(brought(&admin, "device|1", v, None, &s).is_none() && brought(&admin, "login|1", v, None, &s).is_none());
    }

    #[test]
    fn pictures_of_titles() {
        let (s, r) = (Seal::new(&[3; 32]), who("5", false));
        let v = r#"{"icon":"http://tv.example/secret.jpg","name":"A"}"#;
        let o = out(&r, "seen|5|t", Some(v), None, &HashMap::new(), &s).unwrap().unwrap();
        assert!(o.contains(PICTURE) && !o.contains("secret"));
        assert_eq!(brought(&r, "seen|5|t", Some(&o), None, &s).unwrap().unwrap(), v);
        // An address of somebody else's choice is not kept: another device would ask it.
        assert_eq!(brought(&r, "seen|5|t", Some(r#"{"icon":"http://bad.example/x","name":"A"}"#), None, &s).unwrap().unwrap(), r#"{"icon":"","name":"A"}"#);
    }

    #[test]
    fn numbers_of_services() {
        let n = numbers(["0000aa", "0001aa", "0001bb", "ffff00"].into_iter());
        assert_eq!((n["0000aa"], n["0001aa"], n["0001bb"], n["ffff00"]), (1, 2, 3, 65535));
    }
}
