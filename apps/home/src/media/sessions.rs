//! What plays where. Apps made for Jellyfin tell their places here, which become records; LectusPlay writes those itself and only says what plays.

use super::ask::{self, Made, iso};
use super::{Call, No, Reply, server};
use crate::keep::now;
use crate::web::care::watched::Play;
use crate::web::screens::left::Does;
use lectusplay_library::Item;
use lectusplay_library::know::Sort;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// So often a place is written while something plays, in milliseconds.
const EVERY: i64 = 10_000;
/// A player that says nothing for so long is gone.
const GONE: i64 = 120_000;
/// So late an app may first say that a song plays.
const FIRST: i64 = 15_000;

#[derive(Clone, Default)]
struct Plays {
    who: String,
    item: String,
    file: String,
    session: String,
    way: String,
    at: i64,
    paused: bool,
    said: i64,
    wrote: i64,
    /// Of a song: how long it was heard by now, in milliseconds, and that it counts.
    heard: i64,
    counts: bool,
    /// It is watched and not only heard.
    film: bool,
    /// It was told that the time is over.
    ended: bool,
}
/// Whether Home counts the minutes there: LectusPlay's own apps say it another way, or count themselves.
fn others(c: &Call) -> bool {
    !c.me.app.is_empty() && !c.me.key
}
/// By device: one thing at a time.
#[derive(Default)]
pub struct Playing(Mutex<HashMap<String, Plays>>);
impl Playing {
    /// Whether somebody watches something now.
    pub fn goes_on(&self) -> bool {
        self.all().values().any(|p| !p.paused && p.said > now() - GONE)
    }
    fn all(&self) -> std::sync::MutexGuard<'_, HashMap<String, Plays>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// `/Sessions/Playing`, `/Progress`, `/Stopped` and `/Ping`.
pub fn told(c: &Call, what: &[&str]) -> Result<Reply, No> {
    if what == ["ping"] {
        let id = c.q.get("playsessionid").unwrap_or("");
        let mut film = None;
        for p in c.stock.playing.all().values_mut().filter(|p| p.session == id && !id.is_empty()) {
            p.said = now();
            film = Some(p.film && !p.paused).filter(|_| p.who == c.who);
        }
        if let Some(plays) = film.filter(|_| others(c)) {
            super::time::of_others(c.home, &c.me.device, &c.who, plays);
        }
        return Ok(Reply::Done);
    }
    let end = what == ["stopped"];
    if !end && !what.is_empty() && what != ["progress"] {
        return Err((404, "path").into());
    }
    let b = c.body()?;
    let word = |k: &str| ask::word(&b, k).chars().take(100).collect::<String>();
    let i = c.find(ask::word(&b, "ItemId"))?;
    let source = ask::id(&word("MediaSourceId"));
    // A device may name the file as the item: that is a version.
    let named = [source, ask::id(ask::word(&b, "ItemId"))];
    let file = named.iter().find_map(|n| i.files.iter().find(|f| n.len() >= 16 && f.id.starts_with(n.as_str())).cloned().or_else(|| super::parts::one(&i, n))).map_or(String::new(), |f| f.id);
    let (had, new) = {
        let mut all = c.stock.playing.all();
        all.retain(|_, p| p.said > now() - GONE);
        let had = all.remove(&c.me.device).filter(|p| p.item == i.id && !what.is_empty()).unwrap_or_default();
        let new = Plays {
            who: c.who.clone(),
            item: i.id.clone(),
            file,
            session: word("PlaySessionId"),
            way: Some(word("PlayMethod")).filter(|w| matches!(w.as_str(), "Transcode" | "DirectStream" | "DirectPlay")).unwrap_or_else(|| "DirectPlay".into()),
            // Some say nothing at the end: then it is where it was last.
            at: ask::int(&b, "PositionTicks").unwrap_or(had.at).max(0),
            paused: ask::yes(&b, "IsPaused").unwrap_or(false),
            said: now(),
            wrote: had.wrote,
            ..Plays::default()
        };
        (had, new)
    };
    let mut new = Plays { heard: listened(&had, new.at, new.said), counts: had.counts, ..new };
    if !new.counts && i.sort == Sort::Song && new.heard >= enough(i.files.first().map_or(0, |f| f.ms() as i64)) {
        c.pen().heard(&i)?;
        new.counts = true;
    }
    let does = super::time::does(&i);
    (new.film, new.ended) = (does == Some(Does::Watches), had.ended);
    if others(c) {
        super::time::of_others(c.home, &c.me.device, &c.who, new.film && !end && !new.paused);
        let over = !end && !new.paused && does.is_some_and(|d| super::time::ends(c.home, &c.who, d));
        if over && !new.ended {
            c.stock.lines.time_up(&c.me.device, true);
        }
        new.ended = over;
    }
    // LectusPlay's own apps keep the places of films themselves, but not those in audiobooks and podcasts.
    let app = !c.me.app.is_empty() || c.me.key || super::places::hears(&i);
    let write = app && !what.is_empty() && new.at > 0 && (end || now() - had.wrote >= EVERY || new.paused != had.paused);
    if write {
        c.pen().at(&i, &new.file, new.at)?;
    }
    if let Ok(v) = c.stock.convert() {
        match end {
            true => v.stop(&c.me.device, &new.session),
            // One that pauses for long gives way to the next film.
            false if !new.paused => v.touch(&c.me.device, &new.session),
            false => {}
        }
    }
    c.home.care.plays(c.home, &c.me.device, (!end).then(|| play(c, &i, &new)));
    if !end {
        c.stock.playing.all().insert(c.me.device.clone(), Plays { wrote: if write { now() } else { had.wrote }, ..new });
    }
    Ok(Reply::Done)
}

/// How long it was heard. Neither a pause nor a jump to another place is time that somebody listened.
fn listened(had: &Plays, at: i64, now: i64) -> i64 {
    let went = (at - had.at).max(0) / 10_000;
    match had.said {
        // The first word may come some seconds after the beginning. Later in a song it is one that goes on after a long pause.
        0 => {
            if went > FIRST {
                0
            } else {
                went
            }
        }
        said => had.heard + went.min((now - said).max(0)),
    }
}
/// From here on somebody heard it: half of it, or four minutes.
fn enough(long: i64) -> i64 {
    if long > 0 { (long / 2).min(240_000) } else { 240_000 }
}

/// The same for those who look after Home.
fn play(c: &Call, i: &Item, p: &Plays) -> Play {
    let show = Some(i).filter(|i| i.sort == Sort::Episode).and_then(|i| c.find(&i.show).ok());
    let name = |i: &Item| i.facts.name.clone().unwrap_or_default();
    let (s, n) = (i.facts.season.unwrap_or(0), i.facts.number.unwrap_or(0));
    Play {
        who: p.who.clone(),
        name: name(show.as_deref().unwrap_or(i)),
        sub: if show.is_some() { format!("S{s} E{n} {}", name(i)).trim_end().into() } else { String::new() },
        number: if show.is_some() { format!("{s}x{n}") } else { String::new() },
        way: if p.way == "Transcode" { "converted" } else { "direct" }.into(),
        at: p.at / 10_000_000,
        length: i.files.first().map_or(0, |f| f.ms() as i64 / 1000),
        paused: p.paused,
        ..Play::default()
    }
}

/// Those who play something, and the one that asks. Nobody but the admin sees others.
pub fn list(c: &Call) -> Result<Reply, No> {
    let admin = c.me.all;
    let only = c.q.get("deviceid");
    let recent = c.q.int("activewithinseconds").map_or(0, |s| now() - s.clamp(0, 1 << 30) * 1000);
    let plays: HashMap<String, Plays> = c.stock.playing.all().iter().filter(|x| x.1.said > now() - GONE).map(|(k, v)| (k.clone(), v.clone())).collect();
    let l = c.home.keep.devices().into_iter().filter(|(id, d)| {
        let mine = *id == c.me.device;
        (mine || admin && plays.contains_key(id)) && d.seen >= recent && only.is_none_or(|o| if mine { true } else { o == id })
    });
    let l: Vec<Value> = l.map(|(id, d)| one(c, &id, &d.name, &d.app, d.seen, plays.get(&id))).collect();
    Ok(Reply::Json(l.into()))
}

fn one(c: &Call, id: &str, name: &str, app: &str, seen: i64, p: Option<&Plays>) -> Value {
    let who = p.map_or(&c.who, |p| &p.who);
    let (client, version) = app.rsplit_once(' ').unwrap_or((if app.is_empty() { "LectusPlay" } else { app }, ""));
    let mut state = json!({"CanSeek": p.is_some(), "IsPaused": p.is_some_and(|p| p.paused), "IsMuted": false, "RepeatMode": "RepeatNone", "PlaybackOrder": "Default"});
    if let Some(p) = p {
        state["PositionTicks"] = p.at.into();
        state["PlayMethod"] = p.way.as_str().into();
        state["MediaSourceId"] = p.file.as_str().into();
    }
    let item: Option<Arc<Item>> = p.and_then(|p| c.find(&p.item).ok());
    let mut o = Made::default();
    o.put("Id", id).put("DeviceId", id).put("DeviceName", name).put("Client", client).put("ApplicationVersion", version).put("ServerId", server(c.home));
    o.put("UserId", super::who::person_id(who)).word("UserName", &super::who::name_of(c.home, who)).put("PlayState", state);
    o.put("LastActivityDate", iso(seen)).put("LastPlaybackCheckIn", iso(p.map_or(0, |p| p.said))).put("PlayableMediaTypes", json!(["Video", "Audio"])).put("SupportedCommands", json!([]));
    o.put("IsActive", true).put("SupportsMediaControl", false).put("SupportsRemoteControl", false).put("HasCustomDeviceName", false);
    o.put("NowPlayingQueue", json!([])).put("AdditionalUsers", json!([]));
    o.some("NowPlayingItem", item.map(|i| c.teller(false).tell(&i)));
    o.done()
}

/// This device leaves: its token is over.
pub fn leave(c: &Call) -> Result<Reply, No> {
    c.stock.playing.all().remove(&c.me.device);
    if !c.me.device.is_empty() {
        c.home.keep.let_go(&c.me.device)?;
    }
    Ok(Reply::Done)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_counts_as_heard() {
        let at = |secs: i64| secs * 10_000_000;
        let one = |had: &Plays, pos: i64, now: i64| Plays { heard: listened(had, at(pos), now * 1000), at: at(pos), said: now * 1000, ..Plays::default() };
        let a = one(&Plays::default(), 10, 1000);
        let b = one(&a, 20, 1010);
        assert_eq!((a.heard, b.heard), (10_000, 20_000));
        // A jump to the end, a jump back, and a pause.
        assert_eq!((one(&b, 170, 1012).heard, one(&b, 0, 1020).heard, one(&b, 20, 1100).heard), (22_000, 20_000, 20_000));
        assert_eq!(one(&Plays::default(), 90, 1000).heard, 0);
        assert_eq!((enough(20_000), enough(180_000), enough(900_000), enough(0)), (10_000, 90_000, 240_000, 240_000));
    }
}
