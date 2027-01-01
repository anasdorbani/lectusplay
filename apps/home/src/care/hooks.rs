//! Messages to addresses an admin typed, when something happens: as JSON that is signed, or in the forms of Discord, ntfy and Gotify.
//! Nothing of an answer is shown, only whether it arrived, and nobody is led on to another address.

use super::copies::write_whole;
use super::{No, held, no, random, sorry};
use crate::keep::{hex, now};
use crate::login::Mac;
use lectusplay_lists::core::{Cancel, fetch, place_of};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::VecDeque;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

/// How long after one that did not arrive the next try is.
const WAITS: [Duration; 3] = [Duration::from_secs(10), Duration::from_secs(60), Duration::from_secs(300)];
const MOST: usize = 20;
const QUEUE: usize = 200;
const FORMS: [&str; 4] = ["plain", "discord", "ntfy", "gotify"];
/// What an admin can choose.
const EVENTS: [(&str, &str); 8] = [
    ("plays", "Somebody starts watching"),
    ("stops", "Somebody stops"),
    ("new", "New in the library"),
    ("recorded", "A recording is done"),
    ("record_failed", "A recording failed"),
    ("asks", "A device wants to join"),
    ("disk", "A disk is nearly full"),
    ("problem", "Home has a problem"),
];
pub fn event_of(what: &str) -> Option<&'static str> {
    Some(match what {
        "new" | "new_many" => "new",
        "disk" | "disk_full" => "disk",
        "folder_gone" | "copy_failed" | "put_back_failed" | "wrong" => "problem",
        _ => return EVENTS.iter().map(|e| e.0).find(|e| *e == what),
    })
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Hook {
    id: String,
    name: String,
    url: String,
    form: String,
    /// What ntfy or Gotify want to see.
    key: String,
    events: Vec<String>,
    on: bool,
    secret: String,
    /// How the last one went.
    at: i64,
    ok: bool,
    words: String,
}
struct Job {
    hook: String,
    text: Arc<Message>,
    tries: usize,
    due: Instant,
}
/// What is sent, before it has a form.
pub struct Message {
    pub id: String,
    pub event: String,
    pub at: i64,
    pub home: String,
    pub words: String,
    pub with: Map<String, Value>,
}

pub struct Hooks {
    file: PathBuf,
    all: Mutex<Vec<Hook>>,
    queue: Mutex<VecDeque<Job>>,
    bell: Condvar,
    cancel: Cancel,
}

/// Where nothing is sent, such as the places where computers in the cloud keep their own keys.
pub fn nowhere(a: std::net::IpAddr) -> bool {
    match a.to_canonical() {
        std::net::IpAddr::V4(a) => a.is_link_local() || a.is_unspecified() || a.is_multicast(),
        std::net::IpAddr::V6(a) => a.is_unicast_link_local() || a.is_unspecified() || a.is_multicast() || a.segments() == [0xfd00, 0xec2, 0, 0, 0, 0, 0, 0x254],
    }
}

pub fn good_address(url: &str) -> Result<(), No> {
    let bad = |w: &str| Err(sorry("address", w));
    if !(url.starts_with("https://") || url.starts_with("http://")) || url.len() > 2000 || url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return bad("Write the whole address, beginning with https:// or http://.");
    }
    let Some((host, _)) = place_of(url).filter(|h| !h.0.is_empty()) else { return bad("This is no address.") };
    if url.split(['/', '?', '#']).nth(2).is_some_and(|h| h.contains('@')) {
        return bad("Leave out the name and the password before the @.");
    }
    if host.trim_matches(['[', ']']).parse().is_ok_and(nowhere) || host.trim_end_matches('.').eq_ignore_ascii_case("metadata.google.internal") {
        return bad("Nothing can be sent there.");
    }
    Ok(())
}

impl Hook {
    fn shown(&self, waiting: usize) -> Value {
        // The rest of the address is often a key by itself.
        let to = place_of(&self.url).map_or(String::new(), |p| p.0);
        json!({"id": self.id, "name": self.name, "form": self.form, "to": to, "events": self.events, "on": self.on, "waiting": waiting, "key": !self.key.is_empty(),
            "last": if self.at > 0 { json!({"at": self.at, "ok": self.ok, "words": self.words}) } else { Value::Null }})
    }
    fn take(&mut self, b: &Value) -> Result<(), No> {
        let text = |k: &str, most: usize| -> Result<Option<String>, No> {
            match &b[k] {
                Value::Null => Ok(None),
                Value::String(s) if s.chars().count() <= most && !s.chars().any(char::is_control) => Ok(Some(s.trim().into())),
                _ => Err(no(400, "bad")),
            }
        };
        if let Some(n) = text("name", 60)? {
            self.name = n;
        }
        if let Some(u) = text("url", 2000)? {
            good_address(&u)?;
            self.url = u;
        }
        if let Some(f) = text("form", 20)? {
            self.form = FORMS.iter().find(|x| **x == f).ok_or(no(400, "bad"))?.to_string();
        }
        if let Some(k) = text("key", 500)? {
            if !k.is_ascii() {
                return Err(no(400, "bad"));
            }
            self.key = k;
        }
        if let Some(l) = b["events"].as_array() {
            self.events = EVENTS.iter().map(|e| e.0.to_string()).filter(|e| l.iter().any(|x| x == e)).collect();
        }
        if let Some(on) = b["on"].as_bool() {
            self.on = on;
        }
        if self.name.is_empty() {
            self.name = place_of(&self.url).map_or(String::new(), |p| p.0);
        }
        if self.form == "ntfy" && topic(&self.url).is_none() {
            return Err(sorry("address", "The address of ntfy ends with a topic, such as https://ntfy.example/films."));
        }
        Ok(())
    }
    /// The address, the headers and the text.
    fn made(&self, m: &Message, now: i64) -> (String, Vec<(&'static str, String)>, String) {
        let mut heads = vec![("Content-Type", "application/json".to_string())];
        let home = if m.home.is_empty() { "LectusPlay Home" } else { &m.home };
        let (url, body) = match self.form.as_str() {
            "discord" => {
                let plain: String = m.words.chars().flat_map(|c| if "\\*_~`|>#[]()<-".contains(c) { vec!['\\', c] } else { vec![c] }).collect();
                (self.url.clone(), json!({"username": home, "content": plain, "allowed_mentions": {"parse": []}}))
            }
            "ntfy" => {
                let (base, topic) = topic(&self.url).unwrap_or((&self.url, ""));
                if !self.key.is_empty() {
                    heads.push(("Authorization", format!("Bearer {}", self.key)));
                }
                (base.into(), json!({"topic": topic, "title": home, "message": m.words, "priority": if urgent(&m.event) { 4 } else { 3 }}))
            }
            "gotify" => {
                if !self.key.is_empty() {
                    heads.push(("X-Gotify-Key", self.key.clone()));
                }
                let url = if self.url.contains("/message") { self.url.clone() } else { format!("{}/message", self.url.trim_end_matches('/')) };
                (url, json!({"title": home, "message": m.words, "priority": if urgent(&m.event) { 7 } else { 4 }}))
            }
            _ => (self.url.clone(), json!({"id": m.id, "event": m.event, "at": m.at, "home": home, "words": m.words, "with": m.with})),
        };
        let body = body.to_string();
        if self.form == "plain" {
            let t = (now / 1000).to_string();
            let sum = Mac::new(self.secret.as_bytes()).of(&[t.as_bytes(), b".", body.as_bytes()]);
            heads.push(("X-LectusPlay-Signature", format!("t={t},v1={}", hex(&sum))));
        }
        (url, heads, body)
    }
    /// What went wrong, and whether another try makes sense.
    fn send(&self, m: &Message, cancel: &Cancel) -> Result<(), (String, bool)> {
        let (url, heads, body) = self.made(m, now());
        let heads: Vec<(&str, &str)> = heads.iter().map(|h| (h.0, h.1.as_str())).collect();
        match fetch(&url, "LectusPlay-Home", "POST", &heads, &body, 10, 64 << 10, cancel) {
            Ok((200..300, _)) => Ok(()),
            Ok((300..400, _)) => Err(("It wants to lead to another address. Type that one, if it is right.".into(), false)),
            Ok((n, _)) => Err((format!("It answered with error {n}."), n == 408 || n == 429 || n >= 500)),
            Err(p) => Err((p.to_string(), true)),
        }
    }
}
fn urgent(event: &str) -> bool {
    matches!(event, "problem" | "disk" | "asks" | "record_failed")
}
fn topic(url: &str) -> Option<(&str, &str)> {
    let u = url.split(['?', '#']).next()?.trim_end_matches('/');
    let (base, t) = u.rsplit_once('/')?;
    (base.matches('/').count() >= 2 && !t.is_empty()).then_some((base, t))
}

impl Hooks {
    pub fn open(data: &Path) -> Hooks {
        let file = data.join("care/hooks.json");
        let all = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Hooks { file, all: Mutex::new(all), queue: Mutex::default(), bell: Condvar::new(), cancel: Cancel::new() }
    }
    fn save(&self, l: &[Hook]) -> Result<(), No> {
        let write = || -> io::Result<()> { write_whole(&self.file, &serde_json::to_vec_pretty(l)?) };
        write().map_err(|e| sorry("disk", format!("It could not be written: {e}")))
    }
    fn state(&self) -> Value {
        let q = held(&self.queue);
        let n = |id: &str| q.iter().filter(|j| j.hook == id).count();
        let l: Vec<_> = held(&self.all).iter().map(|h| h.shown(n(&h.id))).collect();
        json!({"hooks": l, "forms": FORMS, "events": EVENTS.map(|e| json!({"id": e.0, "words": e.1}))})
    }

    /// Everybody who wants to hear of it does, a little later.
    pub fn tell(&self, m: Message) {
        let to: Vec<String> = held(&self.all).iter().filter(|h| h.on && h.events.contains(&m.event)).map(|h| h.id.clone()).collect();
        if to.is_empty() {
            return;
        }
        let m = Arc::new(m);
        let mut q = held(&self.queue);
        q.extend(to.into_iter().map(|hook| Job { hook, text: m.clone(), tries: 0, due: Instant::now() }));
        let more = q.len().saturating_sub(QUEUE);
        q.drain(..more);
        self.bell.notify_all();
    }
    pub fn end(&self) {
        self.cancel.cancel();
        drop(held(&self.queue));
        self.bell.notify_all();
    }
    /// Sends one after the other until Home ends. `failed` hears the name and the reason, once until it works again.
    pub fn run(&self, failed: &dyn Fn(&str, &str)) {
        loop {
            let mut q = held(&self.queue);
            let job = loop {
                if self.cancel.is_cancelled() {
                    return;
                }
                let t = Instant::now();
                if let Some(i) = q.iter().position(|j| j.due <= t) {
                    break q.remove(i);
                }
                let wait = q.iter().map(|j| j.due - t).min().unwrap_or(Duration::from_secs(3600));
                q = self.bell.wait_timeout(q, wait).unwrap_or_else(|e| e.into_inner()).0;
            };
            drop(q);
            let Some(mut job) = job else { continue };
            let Some(h) = held(&self.all).iter().find(|h| h.id == job.hook && h.on).cloned() else { continue };
            let r = h.send(&job.text, &self.cancel);
            if self.cancel.is_cancelled() {
                return;
            }
            if let (Err((_, true)), Some(w)) = (&r, WAITS.get(job.tries)) {
                (job.tries, job.due) = (job.tries + 1, Instant::now() + *w);
                held(&self.queue).push_back(job);
                continue;
            }
            if let Some(w) = self.went(&h.id, &r) {
                failed(&h.name, &w);
            }
        }
    }
    /// Remembers how it went; the reason when it is news that it does not work.
    fn went(&self, id: &str, r: &Result<(), (String, bool)>) -> Option<String> {
        let mut l = held(&self.all);
        let h = l.iter_mut().find(|h| h.id == id)?;
        let new = h.at == 0 || h.ok != r.is_ok();
        (h.at, h.ok, h.words) = (now(), r.is_ok(), r.as_ref().err().map(|e| e.0.clone()).unwrap_or_default());
        let words = h.words.clone();
        if new {
            let _ = self.save(&l);
        }
        (new && r.is_err()).then_some(words)
    }

    /// `/v1/care/hooks…`
    pub fn answer(&self, method: &str, rest: &[&str], body: &Value, home: &str) -> Result<Value, No> {
        match (method, rest) {
            ("GET", []) => Ok(self.state()),
            ("POST", []) => {
                let mut h = Hook { id: hex(&random::<8>()), form: "plain".into(), on: true, secret: hex(&random::<32>()), ..Hook::default() };
                h.take(body)?;
                if h.url.is_empty() {
                    return Err(no(400, "bad"));
                }
                let mut l = held(&self.all);
                if l.len() >= MOST {
                    return Err(no(429, "many"));
                }
                let mut new = l.clone();
                new.push(h.clone());
                self.save(&new)?;
                *l = new;
                let mut j = h.shown(0);
                j["secret"] = h.secret.into();
                Ok(j)
            }
            (_, [id]) | (_, [id, _]) => {
                let mut l = held(&self.all);
                let i = l.iter().position(|h| h.id == *id).ok_or(no(404, "hook"))?;
                let mut new = l.clone();
                match (method, rest.get(1)) {
                    ("PUT", None) => {
                        let mut b = body.clone();
                        // A key goes with an address: it is not sent to another one without being typed again.
                        if b["url"].as_str().is_some_and(|u| place_of(u) != place_of(&new[i].url)) && b["key"].is_null() {
                            b["key"] = "".into();
                        }
                        new[i].take(&b)?;
                    }
                    ("DELETE", None) => drop(new.remove(i)),
                    ("POST", Some(&"secret")) => new[i].secret = hex(&random::<32>()),
                    ("POST", Some(&"test")) => {
                        let h = l[i].clone();
                        drop(l);
                        let m = Message { id: hex(&random::<8>()), event: "test".into(), at: now(), home: home.into(), words: super::diary::say("test", &Map::new()), with: Map::new() };
                        let r = h.send(&m, &self.cancel);
                        self.went(&h.id, &r);
                        return Ok(json!({"ok": r.is_ok(), "words": r.err().map(|e| e.0).unwrap_or_default()}));
                    }
                    _ => return Err(no(404, "path")),
                }
                self.save(&new)?;
                *l = new;
                Ok(match rest.get(1) {
                    Some(_) => json!({"secret": l[i].secret}),
                    None if method == "DELETE" => json!({}),
                    None => l[i].shown(0),
                })
            }
            _ => Err(no(404, "path")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hook(form: &str, url: &str) -> Hook {
        Hook { url: url.into(), form: form.into(), key: "k1".into(), secret: "s".into(), ..Hook::default() }
    }
    fn message() -> Message {
        Message { id: "1".into(), event: "plays".into(), at: 5, home: "Attic".into(), words: "Ada plays *Lamp* @everyone.".into(), with: Map::new() }
    }

    #[test]
    fn forms() {
        let (url, heads, body) = hook("plain", "https://a.example/x").made(&message(), 7000);
        let sum = hex(&Mac::new(b"s").of(&[b"7.", body.as_bytes()]));
        assert_eq!((url.as_str(), heads.last().unwrap()), ("https://a.example/x", &("X-LectusPlay-Signature", format!("t=7,v1={sum}"))));
        let j = |b: &str| serde_json::from_str::<Value>(b).unwrap();
        assert_eq!((j(&body)["event"].as_str(), j(&body)["words"].as_str()), (Some("plays"), Some("Ada plays *Lamp* @everyone.")));
        let (_, heads, body) = hook("discord", "https://a.example/x").made(&message(), 0);
        assert_eq!((heads.len(), j(&body)["content"].as_str(), j(&body)["allowed_mentions"]["parse"].as_array().unwrap().len()), (1, Some("Ada plays \\*Lamp\\* @everyone."), 0));
        let (url, heads, body) = hook("ntfy", "https://a.example/films/").made(&message(), 0);
        assert_eq!((url.as_str(), j(&body)["topic"].as_str(), heads[1].1.as_str()), ("https://a.example", Some("films"), "Bearer k1"));
        let (url, heads, _) = hook("gotify", "http://192.168.1.5:8080/").made(&message(), 0);
        assert_eq!((url.as_str(), heads[1].clone()), ("http://192.168.1.5:8080/message", ("X-Gotify-Key", "k1".into())));
    }

    #[test]
    fn addresses() {
        for u in ["https://a.example/x?y=1", "http://192.168.1.5:8080/", "http://[fd00::1]/x", "http://nas/x"] {
            assert!(good_address(u).is_ok(), "{u}");
        }
        for u in [
            "",
            "ftp://a.example",
            "a.example",
            "https://",
            "http://169.254.169.254/latest",
            "https://ann:x@a.example/",
            "https://a.example/ x",
            "http://0.0.0.0/",
            "https://a.example/\r\nX: 1",
            "http://[::ffff:169.254.169.254]/",
            "http://[fe80::1]/",
            "http://[fd00:ec2::254]/latest",
            "http://metadata.google.internal/",
        ] {
            assert!(good_address(u).is_err(), "{u}");
        }
        assert!(Hook::default().take(&json!({"url": "https://ntfy.example", "form": "ntfy"})).is_err());
        assert!(Hook::default().take(&json!({"url": "https://a.example", "form": "mail"})).is_err());
    }
}
