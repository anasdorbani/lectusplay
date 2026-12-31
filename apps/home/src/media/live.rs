//! `/v1/live`: the channels as one person sees them, ready made, for the app on the TVs of LG and Samsung (docs/home.md, "Live TV"). They play with a ticket (tickets.rs).

use super::ask::{Q, word, yes};
use super::who::Me;
use super::{Ask, Home, No};
use crate::keep::now;
use crate::records::Json;
use crate::web::watch::{For, limit, stream};
use lectusplay_lists::Host;
use lectusplay_lists::api::library::ProgrammeOut;
use lectusplay_lists::core::ChannelRules;
use lectusplay_lists::tv::{Shown, Viewer};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::io;
use std::net::TcpStream;

const PICTURE: &str = "/v1/live/picture/";
const HOUR: i64 = 3_600_000;
/// So many channels in one answer.
const MOST: usize = 100;

pub fn is_it(path: &str) -> bool {
    path == "/v1/live" || path.starts_with("/v1/live/")
}

/// The mark of a channel, with the token in the address, as a picture on a page is asked for. Its name was made by Home for who was told of the channel.
pub fn picture(s: &mut TcpStream, home: &Home, a: &Ask) -> Option<io::Result<()>> {
    let name = a.path.strip_prefix(PICTURE).filter(|_| matches!(a.method.as_str(), "GET" | "HEAD"))?;
    Me::of(home, a, &Q::of(&a.query)).filter(|m| !m.device.is_empty() && m.app.is_empty())?;
    Some(stream::picture(s, home, name, a.method != "HEAD"))
}

pub fn answer(home: &Home, a: &Ask) -> Result<Value, No> {
    let q = Q::of(&a.query);
    let me = Me::of(home, a, &q).filter(|m| !m.device.is_empty() && m.app.is_empty()).ok_or((401, "token"))?;
    let who = Some(me.named(home, &q)?).filter(|w| !w.is_empty()).unwrap_or_else(|| home.keep.admin());
    let (lists, _line) = home.watch.begin(home, a.to.port()).ok_or((429, "many"))?;

    let (mut records, mut hearts) = (vec![], HashSet::new());
    let mine = format!("list|{who}|");
    home.keep.newer(0, &mut |k, _, v| {
        let Some(v) = v else { return };
        if ChannelRules::takes(k) {
            records.push((k.to_string(), v.to_string()));
        } else if let Some(t) = k.strip_prefix(&mine) {
            hearts.insert(t.to_string());
        }
    });
    records.sort_unstable();
    let by_name = home.keep.value("set|chorder").and_then(|v| Json::read(&v)).is_none_or(|v| v.str("v") != "number");
    let l = lists.line_up(&Viewer { who: &who, limit: &limit(&home.keep, &who).0, by_name, records });

    let id = |c: &Shown| format!("{}:0:{}", c.sid, c.id);
    let has = |c: &Shown| hearts.contains(&id(c));
    let host = For { watch: &home.watch, device: &me.device, who: who.clone() };
    let one = |c: &Shown| {
        let t = now();
        let mut p = lists.programmes(&l, c, t, t + 12 * HOUR, false).into_iter();
        let (first, second) = (p.next(), p.next());
        let (on, next) = if first.as_ref().is_some_and(|p| p.start > t) { (None, first) } else { (first, second) };
        let icon = if c.icon.is_empty() { String::new() } else { host.picture(&c.icon).rsplit('/').next().map(|n| format!("{PICTURE}{n}")).unwrap_or_default() };
        json!({"id": id(c), "name": c.name, "number": c.number, "picture": icon, "group": c.group, "heart": has(c), "past": c.past, "now": on.map(programme), "next": next.map(programme)})
    };
    let find = |x: &str| l.channels.iter().find(|c| id(c) == x).ok_or((404, "channel"));
    let rest = a.path.strip_prefix("/v1/live").unwrap_or("");
    Ok(match rest {
        // The records are those that every app writes.
        "/heart" | "/last" => {
            if a.method != "POST" {
                return Err((405, "method").into());
            }
            let b: Value = serde_json::from_slice(&a.body).map_err(|_| (400, "bad"))?;
            let c = find(word(&b, "id"))?;
            let map = |l: &[(&str, Json)]| Json::Map(l.iter().map(|(k, v)| (k.to_string(), v.clone())).collect());
            let text = |t: &str| Json::Text(t.into());
            let r = match (rest, yes(&b, "on")) {
                ("/last", _) => (format!("last|{who}"), map(&[("title", text(&id(c))), ("name", text(&c.name))])),
                (_, Some(false)) => (mine + &id(c), Json::Null),
                _ => (mine + &id(c), map(&[("name", text(&c.name)), ("year", Json::Number("0".into())), ("icon", text(&c.icon))])),
            };
            home.keep.write(&[r]).map_err(|_| (500, "disk"))?;
            json!({})
        }
        "" => {
            let mut groups: Vec<Value> = l.groups.iter().map(|g| json!({"id": g.id, "name": g.name, "own": g.own, "count": g.channels.len()})).collect();
            let hearts = l.channels.iter().filter(|c| has(c)).count();
            groups.insert(0, json!({"id": "hearts", "name": "Favourites", "own": true, "count": hearts}));
            let last = home.keep.value(&format!("last|{who}")).and_then(|v| Json::read(&v)).map(|v| v.str("title").to_string());
            let last = last.filter(|t| l.channels.iter().any(|c| id(c) == *t)).unwrap_or_default();
            json!({"count": l.channels.len(), "groups": groups, "last": last})
        }
        "/channels" => {
            let all: Vec<u32> = (0..l.channels.len() as u32).collect();
            let mut name = q.get("group").unwrap_or("").to_string();
            let mut list = match name.as_str() {
                "" => all.clone(),
                "hearts" => all.iter().copied().filter(|n| has(&l.channels[*n as usize])).collect(),
                n => l.groups.iter().find(|g| g.id == n).ok_or((404, "group"))?.channels.clone(),
            };
            let number = |k: &str| q.get(k).map(|v| v.parse::<usize>().map_err(|_| No::Why(400, "bad"))).transpose();
            let (most, mut from, typed) = (number("most")?.unwrap_or(60).clamp(1, MOST), number("from")?.unwrap_or(0), number("number")?);
            let wanted = q.get("at").filter(|x| !x.is_empty());
            let mut at = None;
            if wanted.is_some() || typed.is_some() {
                // First in this group, then in all of them, as somebody types a number.
                let is = |n: &u32| {
                    let c = &l.channels[*n as usize];
                    wanted.map_or_else(|| typed == usize::try_from(c.number).ok(), |w| id(c) == w)
                };
                at = list.iter().position(is);
                if at.is_none() {
                    (list, name) = (all, String::new());
                    at = list.iter().position(is);
                }
                from = at.ok_or((404, "channel"))? / most * most;
            }
            let channels: Vec<Value> = list.iter().skip(from).take(most).map(|n| one(&l.channels[*n as usize])).collect();
            json!({"group": name, "count": list.len(), "from": from, "at": at, "channels": channels})
        }
        "/guide" => {
            let c = find(q.get("id").unwrap_or(""))?;
            let back = q.int("back").unwrap_or(0).clamp(0, 14 * 24);
            let p = lists.programmes(&l, c, now() - back * HOUR, now() + 5 * 24 * HOUR, true);
            json!({"channel": one(c), "programmes": p.into_iter().map(programme).collect::<Vec<_>>()})
        }
        _ => return Err((404, "path").into()),
    })
}

fn programme(p: ProgrammeOut) -> Value {
    json!({"name": p.name, "about": p.plot, "start": p.start, "stop": p.stop})
}
