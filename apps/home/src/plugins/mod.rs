//! Plug-ins (docs/plugins.md): small web services that an admin adds by their address. Home asks them and tells them things, each only what the admin allowed; nothing of them ever runs in Home.
//! It stands on what `care/hooks.rs` does for messages: the same check of addresses, the same kind of signature. What nobody of them ever gets: tokens, logins, addresses of anything that plays.

mod about;
mod ask;
mod rows;
#[cfg(test)]
mod tests;

use super::care::hooks::good_address;
use super::care::write_whole;
use super::{Home, No};
use crate::keep::{hex, now, random};
use lectusplay_lists::core::{Cancel, place_of};
pub(super) use rows::{answer as rows, is_it};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, Weak};

const MOST: usize = 20;
const QUEUE: usize = 200;
/// So many failures one after the other, and it pauses.
const ENOUGH: u32 = 10;
/// What a plug-in can ask for, and in the words of the page. `people` is asked for together with `events` or `rows`.
const RIGHTS: [(&str, &str); 4] = [("events", "Hear what happens"), ("people", "Know who it was"), ("rows", "Put rows on Home"), ("about", "Fill in what is missing")];

/// What happened, as a plug-in hears it: its name here, and the fields that go with it. Nothing else of it is ever sent.
const EVENTS: [(&str, &str); 8] =
    [("plays", "started"), ("stops", "stopped"), ("new", "added"), ("new_many", "added"), ("recorded", "recorded"), ("joined", "joined"), ("signed_in", "joined"), ("limit_over", "limit")];
const FIELDS: [&str; 7] = ["name", "title", "episode", "year", "kind", "live", "count"];
/// Only with the right `people`; devices are often called after somebody.
const PEOPLE: [&str; 2] = ["person", "device"];

fn held<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}
fn sorry(w: &str, words: impl Into<String>) -> No {
    No::Problem(w.into(), words.into())
}
/// One line of something a plug-in says, for people to read.
fn short(v: &Value, most: usize) -> String {
    v.as_str().unwrap_or("").chars().filter(|c| !c.is_control()).take(most).collect::<String>().trim().into()
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Plugin {
    id: String,
    url: String,
    secret: String,
    name: String,
    version: String,
    about: String,
    /// What it asks for, and what the admin gave it.
    can: Vec<String>,
    may: Vec<String>,
    on: bool,
    /// It failed too often. `words` says why, until an admin switches it on again.
    paused: bool,
    fails: u32,
    /// How the last call went.
    at: i64,
    ok: bool,
    words: String,
}
impl Plugin {
    fn does(&self, right: &str) -> bool {
        self.on && !self.paused && self.may.iter().any(|r| r == right)
    }
    fn shown(&self) -> Value {
        json!({"id": self.id, "name": self.name, "version": self.version, "about": self.about, "to": place_of(&self.url).map_or(String::new(), |p| p.0), "can": self.can, "may": self.may, "on": self.on, "paused": self.paused,
            "last": if self.at > 0 { json!({"at": self.at, "ok": self.ok, "words": self.words}) } else { Value::Null }})
    }
    /// What it says of itself. What it may stays as it was, without what it does not ask for any more; something new has to be allowed first.
    fn says(&mut self, j: &Value) -> Result<(), No> {
        let name = short(&j["name"], 60);
        let asks = j["can"].as_array().filter(|_| !name.is_empty()).ok_or_else(|| sorry("plugin", "There is no plug-in at this address, or it does not say what it is."))?;
        let can: Vec<String> = RIGHTS.iter().filter(|r| asks.iter().any(|x| x == r.0)).map(|r| r.0.into()).collect();
        if !can.iter().any(|c| c != "people") {
            return Err(sorry("plugin", "This plug-in wants nothing that this LectusPlay Home can do. Is Home up to date?"));
        }
        (self.name, self.version, self.about, self.can) = (name, short(&j["version"], 20), short(&j["about"], 300), can);
        self.may.retain(|r| self.can.contains(r));
        Ok(())
    }
}

struct Job {
    plugin: String,
    event: &'static str,
    at: i64,
    with: Arc<Map<String, Value>>,
}

pub struct Plugins {
    data: PathBuf,
    all: Mutex<Vec<Plugin>>,
    queue: Mutex<VecDeque<Job>>,
    bell: Condvar,
    rows: rows::Kept,
    /// Rings for the one that looks for titles that lack something.
    look: (Mutex<bool>, Condvar),
    cancel: Cancel,
}

impl Plugins {
    pub fn open(data: &Path) -> Plugins {
        let all = std::fs::read(data.join("care/plugins.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Plugins { data: data.into(), all: Mutex::new(all), queue: Mutex::default(), bell: Condvar::new(), rows: Default::default(), look: Default::default(), cancel: Cancel::new() }
    }
    fn save(&self, l: &[Plugin]) -> Result<(), No> {
        let write = || write_whole(&self.data.join("care/plugins.json"), &serde_json::to_vec_pretty(l)?);
        write().map_err(|e: std::io::Error| sorry("disk", format!("It could not be written: {e}")))
    }
    fn that(&self, right: &str) -> Vec<Plugin> {
        held(&self.all).iter().filter(|p| p.does(right)).cloned().collect()
    }
    fn get(&self, id: &str) -> Option<Plugin> {
        held(&self.all).iter().find(|p| p.id == id).cloned()
    }

    /// From `Care::happened`: those who may hear of it do, a little later. Never waits.
    pub fn tell(&self, what: &str, with: &Map<String, Value>) {
        if let Some((_, event)) = EVENTS.iter().find(|e| e.0 == what) {
            let to = self.that("events");
            if !to.is_empty() {
                let (with, at) = (Arc::new(with.clone()), now());
                let mut q = held(&self.queue);
                q.extend(to.into_iter().map(|p| Job { plugin: p.id, event, at, with: with.clone() }));
                // The oldest are left out when one of them is slow.
                let more = q.len().saturating_sub(QUEUE);
                q.drain(..more);
                self.bell.notify_all();
            }
        }
        if what.starts_with("new") {
            self.look();
        }
    }
    fn look(&self) {
        *held(&self.look.0) = true;
        self.look.1.notify_all();
    }
    pub fn end(&self) {
        self.cancel.cancel();
        drop(held(&self.queue));
        self.bell.notify_all();
        self.look();
    }

    /// Asks one and remembers how it went. `home` hears when it pauses.
    fn call(&self, home: &Home, p: &Plugin, method: &str, path: &str, body: &str) -> Option<Value> {
        let r = ask::ask(p, method, path, body, &self.cancel);
        if self.cancel.is_cancelled() {
            return None;
        }
        if let Some((name, error)) = self.went(&p.id, r.as_ref().err()) {
            home.care.happened("plugin_paused", json!({"name": name, "error": error}));
        }
        r.ok()
    }
    /// The name and the reason when this was once too often.
    fn went(&self, id: &str, wrong: Option<&String>) -> Option<(String, String)> {
        let mut l = held(&self.all);
        let p = l.iter_mut().find(|p| p.id == id)?;
        let (news, had) = (p.at == 0 || p.ok != wrong.is_none(), p.paused);
        (p.at, p.ok, p.words, p.fails) = (now(), wrong.is_none(), wrong.cloned().unwrap_or_default(), wrong.map_or(0, |_| p.fails.saturating_add(1)));
        p.paused |= p.fails >= ENOUGH;
        let paused = (p.paused && !had).then(|| (p.name.clone(), p.words.clone()));
        if news || paused.is_some() {
            let _ = self.save(&l);
        }
        paused
    }

    /// Tells one after the other until Home ends.
    fn run(&self, home: &Home) {
        loop {
            let mut q = held(&self.queue);
            let job = loop {
                if self.cancel.is_cancelled() {
                    return;
                }
                if let Some(j) = q.pop_front() {
                    break j;
                }
                q = self.bell.wait(q).unwrap_or_else(|e| e.into_inner());
            };
            drop(q);
            // It may have been switched off or paused meanwhile.
            let Some(p) = self.get(&job.plugin).filter(|p| p.does("events")) else { continue };
            self.call(home, &p, "POST", "/event", &event(&job, p.does("people")).to_string());
        }
    }

    /// `/v1/plugins…` for an admin.
    pub(super) fn answer(&self, home: &Home, method: &str, rest: &[&str], body: &Value) -> Result<Value, No> {
        let at = |l: &[Plugin], id: &str| l.iter().position(|p| p.id == id).ok_or(No::Why(404, "plugin"));
        let told = match (method, rest) {
            ("GET", []) => return Ok(json!({"plugins": held(&self.all).iter().map(Plugin::shown).collect::<Vec<_>>(), "rights": RIGHTS.map(|r| json!({"id": r.0, "words": r.1}))})),
            ("POST", []) => {
                let url = body["url"].as_str().unwrap_or("").trim().trim_end_matches('/').to_string();
                good_address(&url)?;
                if url.contains(['?', '#']) {
                    return Err(sorry("address", "Leave out everything from the ? or the # on."));
                }
                let mut p = Plugin { id: hex(&random::<8>()), url, secret: hex(&random::<32>()), ..Plugin::default() };
                let new = |l: &[Plugin]| {
                    if l.iter().any(|o| o.url == p.url) {
                        return Err(sorry("address", "This plug-in is here already."));
                    }
                    if l.len() >= MOST { Err(No::Why(429, "many")) } else { Ok(()) }
                };
                new(&held(&self.all))?;
                // Nobody waits for the list meanwhile.
                let said = ask::ask(&p, "GET", "/plugin.json", "", &self.cancel).map_err(|w| sorry("plugin", w))?;
                let mut l = held(&self.all);
                new(&l)?;
                p.says(&said)?;
                let mut j = p.shown();
                j["secret"] = p.secret.clone().into();
                let mut all = l.clone();
                all.push(p);
                self.save(&all)?;
                *l = all;
                return Ok(j);
            }
            ("PUT", [id]) => {
                let mut l = held(&self.all);
                let (i, mut all) = (at(&l, id)?, l.clone());
                let p = &mut all[i];
                let filled = |p: &Plugin| p.may.iter().any(|m| m == "about");
                let had = filled(p);
                if !body["may"].is_null() {
                    let may = body["may"].as_array().ok_or(No::Why(400, "bad"))?;
                    if may.iter().any(|m| !p.can.iter().any(|c| m == c)) {
                        return Err(No::Why(400, "bad"));
                    }
                    p.may = p.can.iter().filter(|c| may.iter().any(|m| m == *c)).cloned().collect();
                }
                if let Some(on) = body["on"].as_bool() {
                    (p.on, p.paused, p.fails) = (on, false, 0);
                }
                let (j, no_more) = (p.shown(), had && !filled(p));
                self.save(&all)?;
                *l = all;
                drop(l);
                if no_more {
                    self.forget(home);
                }
                j
            }
            ("DELETE", [id]) => {
                let mut l = held(&self.all);
                let (i, mut all) = (at(&l, id)?, l.clone());
                let gone = all.remove(i);
                self.save(&all)?;
                *l = all;
                drop(l);
                if gone.may.iter().any(|m| m == "about") {
                    self.forget(home);
                }
                json!({})
            }
            ("POST", [id, "secret"]) => {
                let mut l = held(&self.all);
                let (i, mut all) = (at(&l, id)?, l.clone());
                all[i].secret = hex(&random::<32>());
                self.save(&all)?;
                *l = all;
                return Ok(json!({"secret": l[i].secret}));
            }
            // Whether it answers, and what it is now.
            ("POST", [id, "again"]) => {
                let p = self.get(id).ok_or(No::Why(404, "plugin"))?;
                let said = ask::ask(&p, "GET", "/plugin.json", "", &self.cancel);
                let mut l = held(&self.all);
                let (i, mut all) = (at(&l, id)?, l.clone());
                let r = said.map_err(|w| sorry("plugin", w)).and_then(|j| all[i].says(&j));
                let wrong = r.err().map(|e| if let No::Problem(_, w) = e { w } else { String::new() });
                let p = &mut all[i];
                (p.at, p.ok, p.words) = (now(), wrong.is_none(), wrong.unwrap_or_default());
                if p.ok {
                    (p.paused, p.fails) = (false, 0);
                }
                let j = p.shown();
                self.save(&all)?;
                *l = all;
                j
            }
            _ => return Err(No::Why(404, "path")),
        };
        self.rows.clear();
        self.look();
        Ok(told)
    }
}

/// What is sent: only what is named above.
fn event(j: &Job, people: bool) -> Value {
    let mut o = json!({"id": hex(&random::<8>()), "event": j.event, "at": j.at});
    for k in FIELDS.iter().chain(PEOPLE.iter().filter(|_| people)) {
        if let Some(v) = j.with.get(*k).filter(|v| !v.is_null() && *v != "") {
            o[*k] = v.clone();
        }
    }
    o
}

/// Threads for what nobody waits for.
pub fn begin(home: &Arc<Home>) {
    let h = home.clone();
    let _ = std::thread::Builder::new().name("plugins".into()).spawn(move || h.care.plugins.run(&h));
    let h: Weak<Home> = Arc::downgrade(home);
    let _ = std::thread::Builder::new().name("plugins-about".into()).spawn(move || about::run(&h));
}
