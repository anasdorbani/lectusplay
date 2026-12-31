//! `/v1/time`: the daily minutes and the time of the evening on the TVs of LG and Samsung (docs/home.md, "Channels ready made"). Every other app of LectusPlay counts by itself; there the page only says whether something plays, and Home counts.

use super::convert::held;
use super::who::Me;
use super::{Ask, Home, No, Q, title};
use crate::web::screens::left::{count, give, left};
use jiff::Zoned;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// The page says it every ten seconds. Whoever says nothing for longer does not play for sure.
const MOST: Duration = Duration::from_secs(30);

struct Seen {
    who: String,
    plays: bool,
    last: Instant,
    /// Of each person, what is not a full minute yet.
    loose: HashMap<String, Duration>,
}
/// By device: those for which Home counts.
#[derive(Default)]
pub struct Time(Mutex<HashMap<String, Seen>>);

pub fn is_it(path: &str) -> bool {
    path == "/v1/time"
}

/// `{"plays"}` says whether something plays, `{"more"}` gives so many minutes from now on. The answer: `{"left"}` in seconds, null when nothing ends it.
pub fn answer(home: &Home, a: &Ask, b: &Value) -> Result<Value, No> {
    if a.method != "POST" {
        return Err((405, "method").into());
    }
    let (device, who) = title::person(home, a)?;
    let now = Zoned::now();
    if let Some(more) = b["more"].as_i64() {
        // The page asks for the PIN of the admin first; a device of a child gives nothing.
        if !Me::of(home, a, &Q::of(&a.query)).is_some_and(|m| m.all) {
            return Err((403, "own").into());
        }
        give(home, &who, more.clamp(1, 24 * 60), &now).map_err(|_| (500, "disk"))?;
    } else if told(home, device, &who, b["plays"] == true) {
        count(home, &who, &now);
    }
    Ok(json!({"left": left(home, &who, &now)}))
}

/// True when another minute is full.
fn told(home: &Home, device: String, who: &str, plays: bool) -> bool {
    let mut all = held(&home.time.0);
    all.retain(|d, _| *d == device || home.is_in(d));
    let s = all.entry(device).or_insert_with(|| Seen { who: who.into(), plays: false, last: Instant::now(), loose: HashMap::new() });
    let went = if s.plays { s.last.elapsed().min(MOST) } else { Duration::ZERO };
    *s.loose.entry(s.who.clone()).or_default() += went;
    (s.who, s.plays, s.last) = (who.into(), plays, Instant::now());
    let had = s.loose.entry(who.into()).or_default();
    let full = *had >= Duration::from_secs(60);
    if full {
        *had -= Duration::from_secs(60);
    }
    full
}

/// Whether nothing may begin or go on there. Never on a device that counts by itself, which may know of more minutes before Home does.
pub fn over(home: &Home, device: &str, who: &str) -> bool {
    held(&home.time.0).contains_key(device) && left(home, who, &Zoned::now()).is_some_and(|l| l <= 0)
}

/// Whether a question of `/media` is about playing.
pub fn is_playing(p: &[&str]) -> bool {
    match p {
        ["items", _, w] => matches!(*w, "playbackinfo" | "download" | "file"),
        ["videos" | "audio", _, w, ..] => matches!(*w, "hls" | "universal") || w.starts_with("stream") || w.ends_with(".m3u8"),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{At, ask as raw, id, items};
    use super::*;

    fn ask(port: u16, method: &str, path: &str, token: &str, body: &str) -> (u16, Value) {
        let (code, b) = raw(port, &format!("{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nAuthorization: Bearer {token}\r\nContent-Length: {}\r\n\r\n{body}", body.len()));
        (code, serde_json::from_str(&b).unwrap_or_default())
    }

    #[test]
    fn a_tv_that_does_not_count_itself() {
        let h = At::open("time", items(), false);
        let (home, k) = (&h.home, &h.home.keep);
        let tv = k.join("", "", "00112233aabbccdd", "TV", "tv").unwrap();
        h.put("person|0", r#"{"name":"Mia","admin":true}"#);
        h.put("person|7", r#"{"name":"Leo"}"#);
        h.put("limit|7", r#"{"minutes":2}"#);
        let own = k.all().let_in("ffffffffffffffff", "Phone", "phone", "7").unwrap();
        let time = |t: &str, who: &str, b: Value| ask(h.port, "POST", &format!("/v1/time?who={who}"), t, &b.to_string());
        let film = |t: &str| ask(h.port, "POST", &format!("/media/Items/{}/PlaybackInfo?userId=7", id("gate.mkv")), t, "{}");
        let secs = |n: u64| held(&home.time.0).values_mut().for_each(|s| s.last = s.last.checked_sub(Duration::from_secs(n)).unwrap());
        let used = || k.value(&format!("used|7|{}|{}", Zoned::now().date(), k.id));
        assert_eq!((time("x", "7", json!({})).0, time(&own, "0", json!({})).0), (401, 403));
        assert_eq!((time(&tv, "0", json!({"plays": true})).1["left"].as_i64(), time(&tv, "7", json!({"plays": true})).1["left"].as_i64()), (None, Some(120)));
        // Twenty seconds, and once more; a pause counts nothing, a long silence not more than it can have been.
        for (went, plays, left) in [(20, true, 120), (20, false, 120), (500, true, 120), (20, true, 60), (500, true, 60), (500, true, 0)] {
            secs(went);
            assert_eq!(time(&tv, "7", json!({"plays": plays})).1["left"], left, "{went}");
        }
        assert_eq!(used().as_deref(), Some(r#"{"min":2}"#));
        // Nothing begins there any more, for this person alone. A phone counts itself, and may know of more minutes before Home does.
        assert_eq!(film(&tv), (403, json!({"why": "time"})));
        assert_eq!(film(&own).0, 200);
        assert_eq!(ask(h.port, "GET", &format!("/media/Items/{}?userId=7", id("gate.mkv")), &tv, "").0, 200);
        assert_eq!(ask(h.port, "GET", &format!("/media/Videos/{}/stream?userId=7", id("gate.mkv")), &tv, "").0, 403);
        assert_eq!(ask(h.port, "POST", &format!("/media/Items/{}/PlaybackInfo?userId=0", id("gate.mkv")), &tv, "{}").0, 200);
        // More comes from the admin, not from the child.
        assert_eq!(time(&own, "7", json!({"more": 30})), (403, json!({"why": "own"})));
        assert_eq!(time(&tv, "7", json!({"more": 30})).1["left"], 1800);
        assert_eq!(film(&tv).0, 200);
    }
}
