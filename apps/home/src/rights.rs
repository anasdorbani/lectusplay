//! Who may ask Home for what, and whose record is whose. Both ways of asking go through here: `/v1/…` of the apps and the line of a browser.
//!
//! A device that somebody signed in on belongs to that person. One that joined with a code belongs to the whole home, and may do what an admin may.

use crate::records::Json;

/// Who asks.
#[derive(Clone)]
pub struct Rights {
    /// The device.
    pub id: String,
    /// Who signed in on it.
    pub who: String,
    /// They are an admin, or somebody let the device in for the whole home, as a TV.
    pub admin: bool,
    /// An app that keeps the records itself, and looks after limits and PINs with them. A browser asks Home instead.
    pub app: bool,
}

/// What somebody gets of a record.
#[derive(Debug, PartialEq)]
pub enum Sees {
    Nothing,
    All,
    /// That there is one.
    Mark,
}

/// Stands for the PIN of somebody else. No digits lead to it, so that an app goes on asking for one and never finds it right; without any record it would take that person for one without a PIN.
const NO_PIN: &str = r#"{"hash":"0000000000000000000000000000000000000000000000000000000000000000","salt":"00000000000000000000000000000000"}"#;
pub fn mark() -> String {
    NO_PIN.into()
}
/// Such a record is never kept, also not when a device brings it that was somebody's and is now of the whole home.
fn is_mark(k: &str, v: Option<&str>) -> bool {
    k.starts_with("pin|") && v.and_then(Json::read).is_some_and(|v| !v.str("hash").is_empty() && v.str("hash").bytes().all(|b| b == b'0'))
}

/// What only the whole home and its admins may ask for. `own` is the device that asks: it may always leave.
pub fn whole(method: &str, path: &str, own: &str) -> bool {
    let path = path.split('?').next().unwrap_or("");
    match (method, path.split('/').filter(|x| !x.is_empty()).skip(1).collect::<Vec<_>>().as_slice()) {
        ("DELETE", ["devices", id]) => *id != own,
        (_, ["code" | "ask" | "devices" | "away" | "care" | "plugins" | "library" | "converter" | "moving", ..]) => true,
        _ => false,
    }
}

/// The services of a limit, when it names any.
pub fn services(limit: Option<&str>) -> Option<Vec<String>> {
    let l = Json::read(limit?)?;
    let Some(Json::List(l)) = l.get("services") else { return None };
    Some(l.iter().filter_map(|x| if let Json::Text(t) = x { Some(t.clone()) } else { None }).collect())
}

/// Whether a record is this one's business. `limit` is that of who signed in.
pub fn sees(r: &Rights, k: &str, limit: Option<&str>) -> Sees {
    if r.admin && r.app {
        return Sees::All;
    }
    let mut p = k.split('|');
    let (Some(kind), Some(of)) = (p.next(), p.next()) else { return Sees::Nothing };
    let mine = r.admin || of == r.who;
    let yes = match kind {
        "service" | "chan" | "share" => r.admin || services(limit).is_none_or(|l| l.iter().any(|s| s == of)),
        "seen" | "tracks" | "list" | "love" | "read" | "hear" | "used" | "more" | "last" | "bell" | "play" | "hide" | "group" | "order" | "episodes" => mine,
        // An app shows everybody it could change to, and would take the first of the people for the admin, and nobody's limits for none.
        "person" | "limit" => mine || r.app,
        "rule" => r.admin || r.app,
        "pin" if r.app && !mine => return Sees::Mark,
        "pin" => r.admin || r.app,
        "set" => true,
        _ => false,
    };
    if yes { Sees::All } else { Sees::Nothing }
}

/// A record that somebody brings, as it is kept; nothing when it may not. `had` is what is there now.
pub fn brought(r: &Rights, k: &str, v: Option<&str>, had: Option<&str>) -> Option<Option<String>> {
    if is_mark(k, v) {
        return None;
    }
    let same = Some(v.map(String::from));
    if r.admin && r.app {
        return same;
    }
    let p: Vec<&str> = k.split('|').collect();
    let (kind, of) = (*p.first()?, *p.get(1)?);
    let mine = r.admin || of == r.who;
    match kind {
        "seen" | "tracks" | "list" | "love" | "read" | "hear" | "last" | "bell" | "play" | "hide" | "group" | "order" | "episodes" if mine => same,
        // What this device counts itself, and never less than it said before: nobody gets back time that way.
        "used" if mine && p.get(3) == Some(&r.id.as_str()) => {
            let min = |j: Option<&Json>| j.and_then(|j| j.int("min")).unwrap_or(0);
            let new = Json::read(v?)?;
            (min(Some(&new)) >= min(had.and_then(Json::read).as_ref())).then_some(v.map(String::from))
        }
        "set" => same,
        // The own face and name, but not what one may.
        "person" if of == r.who && !r.admin => {
            let (Json::Map(mut m), Some(had)) = (Json::read(v?)?, had.and_then(Json::read)) else { return None };
            for k in ["admin", "kids"] {
                match had.get(k) {
                    Some(x) => m.insert(k.into(), Json::Bool(matches!(x, Json::Bool(true)))),
                    None => m.remove(k),
                };
            }
            Some(Some(Json::Map(m).text()))
        }
        // An app has a place where people choose their own PIN.
        "pin" if r.app && of == r.who => same,
        "person" | "limit" | "pin" | "more" | "chan" | "share" | "service" if r.admin => same,
        _ => None,
    }
}

/// Whether the app of somebody has to hear that there is no such record, when it brought one that is not taken. Of the lists of others and of a service it keeps for itself Home says nothing: those stay on that device.
pub fn denies(k: &str) -> bool {
    ["person|", "limit|", "more|", "pin|"].iter().any(|s| k.starts_with(s))
}
