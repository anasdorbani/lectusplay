//! Where working away from home stands, in one word, and the next step and no other (DESIGN.md, "Away from home").

use super::own::Stands;
use super::{All, Told, json};
use crate::keep::{Device, now};
use crate::records::{Json, map, number, text};

/// What somebody would have to do now.
fn next(home: Stands, here: &str, own: bool) -> (&'static str, &'static str) {
    match (home, here) {
        _ if own => ("own", ""),
        (Stands::On, "on") => ("ready", ""),
        (Stands::On, "off") => ("home", "switch_on_here"),
        (Stands::On, _) => ("home", "get_here"),
        (Stands::Nothing, "on") => ("here", "get"),
        (Stands::Nothing, _) => ("nothing", "get"),
        (Stands::Off, h) => (if h == "on" { "here" } else { "nothing" }, "switch_on"),
        (Stands::Login, h) => (if h == "on" { "here" } else { "nothing" }, "sign_in"),
    }
}

/// `used`: it was away and got through. `ready`: it would. `home`: only at home.
fn way(d: &Told, home: Stands, own: bool) -> &'static str {
    match () {
        _ if d.used > 0 => "used",
        _ if d.keeps && (own || home == Stands::On && d.tail == "on") => "ready",
        _ => "home",
    }
}

pub fn all(a: &All, devices: &[(String, Device)], here: &str) -> Json {
    let own = a.named().is_some();
    let (state, step) = next(a.tail.stands, here, own);
    let nobody = Told::default();
    // Browsers and apps made for Jellyfin keep no addresses.
    let l = devices.iter().filter(|(_, d)| d.app.is_empty() && d.kind != "browser").map(|(id, d)| {
        let t = a.devices.get(id).unwrap_or(&nobody);
        map([("id", text(id)), ("name", text(&d.name)), ("kind", text(&d.kind)), ("way", text(way(t, a.tail.stands, own))), ("used", number(t.used))])
    });
    let Json::Map(mut own) = a.own.json() else { return Json::Null };
    // Whom it sent away, for a day: a proxy that has to be named shows its address by itself.
    if let Some((from, why, at)) = a.refused.filter(|r| r.2 > now() - 86_400_000) {
        own.insert("refused".into(), map([("from", text(&from.to_string())), ("why", text(why)), ("at", number(at))]));
    }
    map([
        ("state", text(state)),
        ("next", text(step)),
        ("tailscale", map([("stands", text(a.tail.stands.word())), ("name", text(&a.tail.name))])),
        ("addresses", json(&a.list())),
        ("own", Json::Map(own)),
        ("devices", Json::List(l.collect())),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_step_at_a_time() {
        for (home, here, state, step) in [
            (Stands::Nothing, "", "nothing", "get"),
            (Stands::Nothing, "on", "here", "get"),
            (Stands::Off, "on", "here", "switch_on"),
            (Stands::Login, "none", "nothing", "sign_in"),
            (Stands::On, "", "home", "get_here"),
            (Stands::On, "none", "home", "get_here"),
            (Stands::On, "off", "home", "switch_on_here"),
            (Stands::On, "on", "ready", ""),
        ] {
            assert_eq!(next(home, here, false), (state, step));
            assert_eq!(next(home, here, true), ("own", ""));
        }
        let t = |used, tail: &str, keeps| Told { used, tail: tail.into(), keeps };
        assert_eq!(
            [way(&t(5, "", false), Stands::Nothing, false), way(&t(0, "on", true), Stands::On, false), way(&t(0, "off", true), Stands::On, false), way(&t(0, "off", true), Stands::On, true)],
            ["used", "ready", "home", "ready"]
        );
        assert_eq!([way(&t(0, "on", true), Stands::Off, false), way(&t(0, "on", false), Stands::On, true)], ["home", "home"]);
    }
}
