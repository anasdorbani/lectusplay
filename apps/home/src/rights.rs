//! What the app of somebody who is not the admin may ask Home for, and which records it gets and may change. Without a person, or as the admin's, a device may do everything. For browsers it is the same in watch/allowed.rs.

use crate::records::Json;

/// Stands for the PIN of somebody else. No digits lead to it, so an app goes on asking for one and never finds it right; without any record it would take that person for one without a PIN.
pub const MARK: &str = r#"{"hash":"0000000000000000000000000000000000000000000000000000000000000000","salt":"00000000000000000000000000000000"}"#;
/// Such a record is never kept, whoever brings it.
pub fn is_mark(k: &str, v: Option<&str>) -> bool {
    k.starts_with("pin|") && v.and_then(Json::read).is_some_and(|v| !v.str("hash").is_empty() && v.str("hash").bytes().all(|b| b == b'0'))
}

/// What only the admin and the whole home may ask for. `own` is the device that asks: it may always leave.
pub fn whole(method: &str, path: &str, own: &str) -> bool {
    match path.split('/').filter(|x| !x.is_empty()).skip(1).collect::<Vec<_>>()[..] {
        ["devices", id] if method == "DELETE" => id != own,
        ["code" | "ask" | "devices", ..] => true,
        _ => false,
    }
}

/// The services of a limit, when it names any.
pub fn services(limit: Option<&str>) -> Option<Vec<String>> {
    let l = Json::read(limit?)?;
    let Some(Json::List(l)) = l.get("services") else { return None };
    Some(l.iter().filter_map(|x| if let Json::Text(t) = x { Some(t.clone()) } else { None }).collect())
}

/// A record as the app of `who` gets it, nothing when it is none of their business; the second is true for the mark in place of a PIN. `limit` is that of `who`.
pub fn sees(who: &str, k: &str, limit: Option<&str>) -> Option<bool> {
    let (kind, rest) = k.split_once('|')?;
    let of = rest.split('|').next()?;
    let yes = match kind {
        "service" => services(limit).is_none_or(|l| l.iter().any(|s| s == of)),
        "seen" | "list" | "used" | "more" | "last" | "bell" => of == who,
        // The app shows everybody, and has to know who the admin is and who has limits.
        "person" | "limit" | "pin" | "set" => true,
        _ => false,
    };
    yes.then_some(kind == "pin" && of != who)
}

/// A record that the app of `who` on `device` brings, as it is kept; nothing when it may not. `had` is what is there now.
pub fn brought(device: &str, who: &str, k: &str, v: Option<&str>, had: Option<&str>) -> Option<Option<String>> {
    let p: Vec<&str> = k.split('|').collect();
    let (kind, mine, same) = (p[0], *p.get(1)? == who, Some(v.map(String::from)));
    match kind {
        "set" => same,
        "seen" | "list" | "last" | "bell" | "pin" if mine => same,
        // What this device counts itself, and never less than it said before: nobody gets back time that way.
        "used" if mine && p.get(3) == Some(&device) => {
            let min = |v: Option<&str>| v.and_then(Json::read).and_then(|j| j.int("min")).unwrap_or(0);
            if min(v) >= min(had) && v.is_some() { same } else { None }
        }
        // The own face and name, but not what one may.
        "person" if mine => {
            let (Json::Map(mut m), Some(had)) = (Json::read(v?)?, had.and_then(Json::read)) else { return None };
            for k in ["admin", "kids"] {
                match had.get(k) {
                    Some(x) => m.insert(k.into(), Json::Bool(matches!(x, Json::Bool(true)))),
                    None => m.remove(k),
                };
            }
            Some(Some(Json::Map(m).text()))
        }
        _ => None,
    }
}

/// Whether the app has to hear that there is no such record, when it brought one that is not taken. Of the lists of others and of a service it has for itself Home says nothing: those stay on that device.
pub fn denies(k: &str) -> bool {
    ["person|", "limit|", "more|", "pin|"].iter().any(|s| k.starts_with(s))
}
