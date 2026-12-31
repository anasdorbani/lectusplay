//! The daily minutes and the time of the evening where Home counts them (docs/home.md, "Limits"): on the TVs of LG and Samsung, whose page says by `/v1/time` whether something plays, and in apps made for Jellyfin, by what they tell of their place. Every other app of LectusPlay counts by itself.

use super::convert::held;
use super::who::Me;
use super::{Ask, Home, No, Q, item, title};
use crate::web::screens::left::{Does, count, give, left};
use lectusplay_library::Item;
use jiff::Zoned;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// The page says it every ten seconds. Whoever says nothing for longer does not play for sure.
const MOST: Duration = Duration::from_secs(30);
/// Apps made for Jellyfin say it when they like, some once a minute.
const MOST_OTHERS: Duration = Duration::from_secs(120);
/// So often what runs looks whether the time is over.
const LOOK: Duration = Duration::from_secs(5);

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

/// `{"plays"}` says whether something is watched, `{"more"}` gives so many minutes from now on. The answer in seconds, null when nothing ends it: `{"left"}` for what is watched, `{"sound"}` for what is only heard.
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
    } else {
        told(home, device, &who, b["plays"] == true, MOST);
    }
    Ok(json!({"left": left(home, &who, &now, Does::Watches), "sound": left(home, &who, &now, Does::Listens)}))
}
/// What an app made for Jellyfin tells of itself: whether a film runs there now.
pub fn of_others(home: &Home, device: &str, who: &str, plays: bool) {
    told(home, device.into(), who, plays, MOST_OTHERS);
}

/// Counts each minute that is full.
fn told(home: &Home, device: String, who: &str, plays: bool, most: Duration) {
    let full = went(home, device, who, plays, most);
    (0..full).for_each(|_| count(home, who, &Zoned::now()));
}
fn went(home: &Home, device: String, who: &str, plays: bool, most: Duration) -> u64 {
    let mut all = held(&home.time.0);
    all.retain(|d, _| *d == device || home.is_in(d));
    let s = all.entry(device).or_insert_with(|| Seen { who: who.into(), plays: false, last: Instant::now(), loose: HashMap::new() });
    let went = if s.plays { s.last.elapsed().min(most) } else { Duration::ZERO };
    *s.loose.entry(s.who.clone()).or_default() += went;
    (s.who, s.plays, s.last) = (who.into(), plays, Instant::now());
    let had = s.loose.entry(who.into()).or_default();
    let full = had.as_secs() / 60;
    *had -= Duration::from_secs(full * 60);
    full
}

/// Whether nothing may begin or go on there. Never on a device that counts by itself, which may know of more minutes before Home does.
pub fn over(home: &Home, device: &str, who: &str, does: Does) -> bool {
    held(&home.time.0).contains_key(device) && ends(home, who, does)
}
pub fn ends(home: &Home, who: &str, does: Does) -> bool {
    left(home, who, &Zoned::now(), does).is_some_and(|l| l <= 0)
}

/// What a device does with it; nothing for a book or a photo.
pub fn does(i: &Item) -> Option<Does> {
    match item::media(i) {
        "Audio" => Some(Does::Listens),
        "Video" => Some(Does::Watches),
        _ => None,
    }
}
/// The item that a question of `/media` plays, if it is about playing.
fn played<'a>(p: &[&'a str]) -> Option<&'a str> {
    match p {
        ["items", id, "playbackinfo" | "download" | "file"] => Some(id),
        ["videos" | "audio", id, w, ..] => (matches!(*w, "hls" | "universal") || w.starts_with("stream") || w.ends_with(".m3u8")).then_some(id),
        _ => None,
    }
}
/// Who plays what by this question, when Home counts for that device.
pub struct Gate {
    who: String,
    does: Does,
    looked: Instant,
    over: bool,
}
impl Gate {
    pub fn of(home: &Home, me: &Me, who: &str, p: &[&str]) -> Option<Gate> {
        let id = played(p)?;
        if me.key || me.app.is_empty() && !held(&home.time.0).contains_key(&me.device) {
            return None;
        }
        let does = does(home.library.get()?.now().shelf.find(&super::ask::id(id))?)?;
        Some(Gate { who: who.into(), does, looked: Instant::now(), over: ends(home, who, does) })
    }
    pub fn is_over(&self) -> bool {
        self.over
    }
    /// Asked again and again while something runs.
    pub fn goes(&mut self, home: &Home) -> bool {
        if self.looked.elapsed() >= LOOK {
            (self.looked, self.over) = (Instant::now(), ends(home, &self.who, self.does));
        }
        !self.over
    }
}

#[cfg(test)]
mod tests {
    use super::super::music_tests::sound;
    use super::super::tests::{At, ask as raw, id, item, items};
    use super::*;
    use lectusplay_library::know::Sort;

    fn ask(port: u16, method: &str, path: &str, token: &str, body: &str) -> (u16, Value) {
        let (code, b) = raw(port, &format!("{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nAuthorization: Bearer {token}\r\nContent-Length: {}\r\n\r\n{body}", body.len()));
        (code, serde_json::from_str(&b).unwrap_or_default())
    }

    #[test]
    fn a_tv_that_does_not_count_itself() {
        let mut song = item(Sort::Song, "Low Tide", "films");
        (song.id, song.files) = (id("song.flac"), vec![sound("song.flac", "flac", "flac", 200_000)]);
        let h = At::open("time", items().into_iter().chain([song]).collect(), false);
        std::fs::write(h.dir.join("films/song.flac"), "a song").unwrap();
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
        // Music goes on: the minutes are about sitting in front of a screen. Only the evening ends it.
        let song = |t: &str| ask(h.port, "GET", &format!("/media/Audio/{}/stream?static=true&userId=7", id("song.flac")), t, "").0;
        assert_eq!((time(&tv, "7", json!({})).1["sound"].as_i64(), song(&tv)), (None, 200));
        let early = Zoned::now().checked_sub(jiff::Span::new().minutes(1)).unwrap().strftime("%H:%M").to_string();
        if early.as_str() > "06:00" {
            h.put("limit|7", &format!(r#"{{"minutes":2,"until":"{early}"}}"#));
            assert!(time(&tv, "7", json!({})).1["sound"].as_i64().is_some_and(|l| l <= 0));
            assert_eq!((song(&tv), song(&own)), (403, 200));
            h.put("limit|7", r#"{"minutes":2}"#);
        }
        assert_eq!(ask(h.port, "GET", &format!("/media/Items/{}?userId=7", id("gate.mkv")), &tv, "").0, 200);
        assert_eq!(ask(h.port, "GET", &format!("/media/Videos/{}/stream?userId=7", id("gate.mkv")), &tv, "").0, 403);
        assert_eq!(ask(h.port, "POST", &format!("/media/Items/{}/PlaybackInfo?userId=0", id("gate.mkv")), &tv, "{}").0, 200);
        // More comes from the admin, not from the child.
        assert_eq!(time(&own, "7", json!({"more": 30})), (403, json!({"why": "own"})));
        assert_eq!(time(&tv, "7", json!({"more": 30})).1["left"], 1800);
        assert_eq!(film(&tv).0, 200);
    }
}
