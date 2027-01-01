//! `/v1/shared`: a channel that several watch is one screen for the service, as all get it from Home (docs/home.md, "One screen for everybody"). Who plays it has a ticket in the address and nothing else.

use super::ask::Q;
use super::who::Me;
use super::{Ask, Home, No, say, why};
use crate::keep::{hex, random};
use crate::records::Json;
use lectusplay_record::{Airing, Deaf, Heard, Recorder};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{self, Write};
use std::net::TcpStream;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// A ticket that nobody used for so long is thrown away.
const OLD: Duration = Duration::from_secs(12 * 3600);
const MOST: usize = 400;
/// So long the service has to send something at first, and later on.
const FIRST: Duration = Duration::from_secs(20);
const SILENT: Duration = Duration::from_secs(40);
/// How often it is looked whether somebody still may.
const AGAIN: Duration = Duration::from_secs(5);

#[derive(Clone)]
struct Ticket {
    used: Instant,
    device: String,
    who: String,
    sid: String,
    channel: String,
}
#[derive(Default)]
pub struct Shared(Mutex<HashMap<String, Ticket>>);
impl Shared {
    fn all(&self) -> MutexGuard<'_, HashMap<String, Ticket>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

pub fn is_it(path: &str) -> bool {
    path == "/v1/shared"
}
pub fn gone(home: &Home, device: &str) {
    home.shared.all().retain(|_, t| t.device != device);
}
/// Whether the admin wants it for this service.
fn on(home: &Home, sid: &str) -> bool {
    home.keep.value(&format!("share|{sid}")).and_then(|v| Json::read(&v)).is_some_and(|v| v.get("on") == Some(&Json::Bool(true)))
}
/// Without an age: what is on now may be anything, as in the list of channels.
fn may(home: &Home, r: &Recorder, who: &str, sid: &str, channel: &str) -> bool {
    on(home, sid) && r.may_see(who, &Airing { sid: sid.into(), channel: channel.into(), age: Some(0), ..Airing::default() })
}

pub fn answer(home: &Home, a: &Ask, b: &Value) -> Result<Value, No> {
    let q = Q::of(&a.query);
    let me = Me::of(home, a, &q).filter(|m| !m.device.is_empty() && m.app.is_empty()).ok_or((401, "token"))?;
    let who = Some(me.named(home, &q)?).filter(|w| !w.is_empty()).unwrap_or_else(|| home.keep.admin());
    let r = home.taped.get().ok_or((404, "path"))?;
    if a.method != "POST" {
        return Err((405, "method").into());
    }
    let (Some(sid), Some(channel)) = (b["sid"].as_str(), b["channel"].as_str()) else { return Err((400, "bad").into()) };
    if !on(home, sid) || !r.knows(sid, channel) || !may(home, r, &who, sid, channel) {
        return Err((404, "channel").into());
    }
    Ok(json!({"at": ticket(home, &me.device, who, sid, channel)}))
}
fn ticket(home: &Home, device: &str, who: String, sid: &str, channel: &str) -> String {
    let id = hex(&random::<16>());
    let mut all = home.shared.all();
    all.retain(|_, t| t.used.elapsed() < OLD);
    if all.len() >= MOST {
        let old = all.iter().min_by_key(|t| t.1.used).map(|t| t.0.clone());
        old.and_then(|o| all.remove(&o));
    }
    all.insert(id.clone(), Ticket { used: Instant::now(), device: device.into(), who, sid: sid.into(), channel: channel.into() });
    format!("/shared/{id}/play.ts")
}
/// The same for a browser or a screen, which Home feeds itself: where it asks itself for this channel, if it is shared.
pub fn asked(home: &Home, device: &str, who: &str, sid: &str, channel: &str) -> Option<String> {
    let r = home.taped.get()?;
    let who = if who.is_empty() { home.keep.admin() } else { who.to_string() };
    (on(home, sid) && r.knows(sid, channel) && may(home, r, &who, sid, channel)).then(|| ticket(home, device, who, sid, channel))
}

/// `/shared/<ticket>/play.ts`; nothing when it is about something else.
pub fn give(s: &mut TcpStream, home: &Home, a: &Ask) -> Option<io::Result<()>> {
    let id = a.path.strip_prefix("/shared/")?.strip_suffix("/play.ts")?;
    let with = a.method != "HEAD";
    let sorry = |s: &mut TcpStream, code: u16, w: &str| say(s, code, "application/json; charset=utf-8", "", &why(w), with);
    let t = {
        let mut all = home.shared.all();
        all.get_mut(id).map(|t| {
            t.used = Instant::now();
            t.clone()
        })
    };
    let (Some(t), Some(r)) = (t, home.taped.get()) else { return Some(sorry(s, 404, "ticket")) };
    if !matches!(a.method.as_str(), "GET" | "HEAD") {
        return Some(sorry(s, 405, "method"));
    }
    if !may(home, r, &t.who, &t.sid, &t.channel) {
        return Some(sorry(s, 403, "own"));
    }
    // Some services send pieces of MP4.
    let head = |sort: &str| format!("HTTP/1.1 200 OK\r\nContent-Type: video/{sort}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n");
    if !with {
        return Some(s.write_all(head("mp2t").as_bytes()));
    }
    let l = match r.listen(&t.sid, &t.channel) {
        Ok(l) => l,
        // As a service says it when too many watch.
        Err(Deaf::Busy) => return Some(sorry(s, 429, "busy")),
        Err(Deaf::None) => return Some(sorry(s, 404, "channel")),
    };
    let (mut heard, mut looked, mut begun) = (Instant::now(), Instant::now(), false);
    loop {
        match l.next(Duration::from_secs(1)) {
            Heard::Part(p) => {
                if !begun && let Err(e) = s.write_all(head(if p.first() == Some(&0x47) { "mp2t" } else { "mp4" }).as_bytes()) {
                    return Some(Err(e));
                }
                if let Err(e) = s.write_all(&p) {
                    return Some(Err(e));
                }
                (heard, begun) = (Instant::now(), true);
            }
            Heard::Nothing if heard.elapsed() < if begun { SILENT } else { FIRST } => {}
            Heard::Nothing | Heard::Over(_) if begun => return Some(Ok(())),
            Heard::Nothing => return Some(sorry(s, 502, "stream")),
            Heard::Over(n) => return Some(sorry(s, if (400..600).contains(&n) { n } else { 502 }, "stream")),
        }
        if looked.elapsed() > AGAIN {
            looked = Instant::now();
            if !home.shared.all().contains_key(id) || !may(home, r, &t.who, &t.sid, &t.channel) {
                return Some(Ok(()));
            }
        }
    }
}
