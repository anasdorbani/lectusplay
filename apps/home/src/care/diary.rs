//! What happened, in words for the admin, and what to do about it. No address, no password and no token gets in: everything goes through [`clean`].

use super::copies::write_whole;
use super::held;
use crate::keep::now;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::VecDeque;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// So many stay.
const KEPT: usize = 2000;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub t: i64,
    pub what: String,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub with: Map<String, Value>,
}
pub struct Diary {
    at: PathBuf,
    /// The oldest first, and how many lines the file has.
    all: Mutex<(VecDeque<Entry>, usize)>,
}

/// Its kind, whether it is bad, what happened, and what to do. `{name}` stands for what is in `with`.
fn words(what: &str) -> Option<(&'static str, bool, &'static str, &'static str)> {
    Some(match what {
        "started" => ("home", false, "LectusPlay Home {version} started.", ""),
        "updated" => ("home", false, "LectusPlay Home is now version {version}.", ""),
        "joined" => ("people", false, "{device} joined.", ""),
        "signed_in" => ("people", false, "{person} signed in on {device}.", ""),
        "left" => ("people", false, "{device} was removed or signed out.", ""),
        "asks" => ("people", false, "{device} wants to join.", "Open LectusPlay on a device that is in, compare the digits, and let it in or not."),
        "person_new" => ("people", false, "{person} was added.", ""),
        "person_gone" => ("people", false, "{person} was removed.", ""),
        "admin_new" => ("people", false, "{person} is an admin now.", ""),
        "admin_gone" => ("people", false, "{person} is no admin any more.", ""),
        "wrong" => ("people", true, "Somebody tried a wrong password or code several times.", "If it was nobody you know, look at who is in under Devices, and choose a longer password."),
        "copied" => ("backup", false, "A backup was made.", ""),
        "copy_failed" => ("backup", true, "The backup could not be made: {error}", "Look whether the disk of the backups is there and has room, or choose another folder under Backup."),
        "copy_taken" => ("backup", false, "A backup was downloaded, locked with a password.", ""),
        "copy_brought" => ("backup", false, "A backup was brought in.", ""),
        "put_back" => ("backup", false, "A backup was put back.", ""),
        "put_back_failed" => ("backup", true, "A backup could not be put back. Everything is as it was before.", "Try another one."),
        "folder_gone" => ("library", true, "The folder {folder} cannot be found.", "Switch its disk on, or look whether it has another name now. Its titles come back by themselves."),
        "folder_back" => ("library", false, "The folder {folder} is there again.", ""),
        "new" => ("library", false, "New in the library: {name}", ""),
        "new_many" => ("library", false, "{count} new titles in the library.", ""),
        "recorded" => ("recordings", false, "{name} was recorded.", ""),
        "record_failed" => {
            ("recordings", true, "{name} could not be recorded: {error}", "Look whether the channel plays, and whether the disk has room. A repeat is recorded by itself if there is one.")
        }
        "disk" => ("disk", true, "The disk with the {place} is nearly full: {free} left.", "Delete recordings you have seen, set a limit for recordings, or choose a folder on another disk."),
        "disk_full" => ("disk", true, "The disk with the {place} is full: {free} left.", "Make room now, otherwise nothing more can be recorded or saved."),
        "disk_good" => ("disk", false, "The disk with the {place} has room again: {free} left.", ""),
        "hook_failed" => ("news", true, "A message to {name} did not arrive: {error}", "Look at its address under News from Home, and send a test."),
        "plugin_paused" => ("news", true, "The plug-in {name} was paused, it failed too often: {error}", "See whether it runs, and switch it on again under Plug-ins."),
        "key_made" => ("access", false, "A key was made for {name}.", ""),
        "key_gone" => ("access", false, "The key for {name} was taken back.", ""),
        "guest_made" => ("access", false, "A link for a guest was made: {name}", ""),
        "guest_gone" => ("access", false, "The link for a guest was taken back: {name}", ""),
        // Only for messages (hooks.rs) and plug-ins, never in the list.
        "limit_over" => ("", false, "The time of {person} is used up for today.", ""),
        "plays" => ("", false, "{person} plays {name}.", ""),
        "stops" => ("", false, "{person} stopped {name}.", ""),
        "test" => ("", false, "This is a test. Messages from LectusPlay Home arrive here.", ""),
        _ => return None,
    })
}
fn filled(t: &str, with: &Map<String, Value>) -> String {
    let mut o = String::new();
    let mut rest = t;
    while let Some((a, b)) = rest.split_once('{') {
        let Some((k, c)) = b.split_once('}') else { break };
        o.push_str(a);
        match &with.get(k) {
            Some(Value::String(s)) => o.push_str(s),
            Some(v) => o.push_str(&v.to_string()),
            None => {}
        }
        rest = c;
    }
    o + rest
}
/// The words for something that happened.
pub fn say(what: &str, with: &Map<String, Value>) -> String {
    words(what).map_or_else(String::new, |w| filled(w.2, with))
}
/// A title and its episode.
pub fn both(name: &str, sub: &str) -> String {
    if sub.is_empty() { name.into() } else { format!("{name}, {sub}") }
}

/// Takes out what nobody should read in a list that is shown or sent on: addresses, mail, long keys, and whatever stands behind "password=".
pub fn clean(t: &str) -> String {
    let secret = |w: &str| {
        let l = w.to_lowercase();
        ["pass", "token", "key", "secret", "user", "auth", "login"].iter().any(|k| l.find(k).is_some_and(|i| l[i..].find(['=', ':']).is_some_and(|j| i + j + 1 < l.len())))
    };
    let number = |w: &str| {
        let w = w.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != ':');
        let host = w.rsplit_once(':').filter(|x| x.1.bytes().all(|b| b.is_ascii_digit())).map_or(w, |x| x.0);
        host.parse::<std::net::Ipv4Addr>().is_ok() || w.matches(':').count() > 1 && w.parse::<std::net::Ipv6Addr>().is_ok()
    };
    // A place of a server has a dot in it and behind that letters, and no file does with a "/" or a number of a port.
    let host = |w: &str| {
        let w = w.trim_matches(|c: char| !c.is_alphanumeric());
        let h = w.split(['/', ':']).next().unwrap_or("");
        h != w && !w.starts_with('/') && h.rsplit_once('.').is_some_and(|(a, z)| !a.is_empty() && z.len() > 1 && z.bytes().all(|b| b.is_ascii_alphabetic()))
    };
    let long = |w: &str| {
        w.split(|c: char| !(c.is_ascii_alphanumeric() || "+=_-".contains(c))).any(|p| p.len() >= 20 && p.bytes().any(|b| b.is_ascii_digit()) && p.bytes().filter(|b| b"-_".contains(b)).count() < 3)
    };
    let one = |w: &str| {
        if w.contains("://") || number(w) || host(w) {
            "[address]"
        } else if w.contains('@') && w.contains('.') {
            "[mail]"
        } else if secret(w) || long(w) {
            "[removed]"
        } else {
            return w.to_string();
        }
        .to_string()
    };
    t.split(' ').map(one).collect::<Vec<_>>().join(" ")
}

impl Diary {
    pub fn open(data: &Path) -> Diary {
        let at = data.join("care/log.jsonl");
        let mut l: VecDeque<Entry> = fs::read_to_string(&at).unwrap_or_default().lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
        let n = l.len();
        l.drain(..n.saturating_sub(KEPT));
        Diary { at, all: Mutex::new((l, n)) }
    }

    pub fn add(&self, what: &str, with: &Map<String, Value>) {
        if words(what).is_none_or(|w| w.0.is_empty()) {
            return;
        }
        let e = Entry { t: now(), what: what.into(), with: with.clone() };
        let mut a = held(&self.all);
        let write = |all: &mut (VecDeque<Entry>, usize)| {
            let line = serde_json::to_string(&e)? + "\n";
            if all.1 >= 2 * KEPT {
                let mut b = String::new();
                for e in &all.0 {
                    b += &(serde_json::to_string(e)? + "\n");
                }
                write_whole(&self.at, (b + &line).as_bytes())?;
                all.1 = all.0.len();
            } else {
                fs::create_dir_all(self.at.parent().unwrap_or(&self.at))?;
                let mut o = OpenOptions::new();
                o.append(true).create(true);
                #[cfg(unix)]
                std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
                o.open(&self.at)?.write_all(line.as_bytes())?;
            }
            Ok::<_, std::io::Error>(())
        };
        if let Err(e) = write(&mut a) {
            eprintln!("What happened could not be written: {e}");
        }
        a.1 += 1;
        a.0.push_back(e);
        if a.0.len() > KEPT {
            a.0.pop_front();
        }
    }

    /// The newest first, of one kind (`bad` for all that is), before a time.
    pub fn list(&self, kind: &str, before: i64, count: usize) -> Value {
        let a = held(&self.all);
        let mut l = a.0.iter().rev().filter(|e| e.t < before).filter_map(|e| words(&e.what).map(|w| (e, w))).filter(|(_, w)| kind.is_empty() || w.0 == kind || kind == "bad" && w.1);
        let entries: Vec<Value> = l
            .by_ref()
            .take(count)
            .map(|(e, (kind, bad, words, todo))| json!({"t": e.t, "what": e.what, "with": e.with, "kind": kind, "bad": bad, "words": filled(words, &e.with), "todo": filled(todo, &e.with)}))
            .collect();
        json!({"entries": entries, "more": l.next().is_some()})
    }
    pub fn all(&self) -> Vec<Entry> {
        held(&self.all).0.iter().cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_secret() {
        for (from, to) in [
            ("It asked http://tv.example.org:8080/get.php?username=ann&password=x and got nothing.", "It asked [address] and got nothing."),
            ("No answer from 192.168.1.20:8096, twice", "No answer from [address] twice"),
            ("fe80::1 is away", "[address] is away"),
            ("tv.example.org:80 and tv.example.org/x say no", "[address] and [address] say no"),
            ("ann@example.org wrote", "[mail] wrote"),
            ("token=abc Password:hidden", "[removed] [removed]"),
            ("the key 0123456789abcdef0123456789abcdef is old", "the key [removed] is old"),
            ("The Copper Gate (1994).mkv in Season 1/Disc 2 at 12:30: no room, 80.5 % full", "The Copper Gate (1994).mkv in Season 1/Disc 2 at 12:30: no room, 80.5 % full"),
            ("/mnt/films/A.Quiet.River.2003.1080p.mkv", "/mnt/films/A.Quiet.River.2003.1080p.mkv"),
        ] {
            assert_eq!(clean(from), to);
        }
    }

    #[test]
    fn a_list() {
        let d = std::env::temp_dir().join(format!("lp-diary-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        let l = Diary::open(&d);
        let with = |j: Value| if let Value::Object(m) = j { m } else { Map::new() };
        l.add("joined", &with(json!({"device": "Attic TV"})));
        l.add("disk", &with(json!({"place": "recordings", "free": "3 GB"})));
        l.add("plays", &with(json!({"person": "Ada"})));
        l.add("who knows", &Map::new());
        let all = |l: &Diary, k: &str| l.list(k, i64::MAX, 10)["entries"].as_array().unwrap().iter().map(|e| e["words"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        assert_eq!(all(&l, ""), ["The disk with the recordings is nearly full: 3 GB left.", "Attic TV joined."]);
        assert_eq!((all(&l, "bad").len(), all(&l, "people").len(), l.list("", i64::MAX, 1)["more"].as_bool()), (1, 1, Some(true)));
        let l = Diary::open(&d);
        assert_eq!(all(&l, "").len(), 2);
        // It never grows without an end.
        (0..2 * KEPT + 5).for_each(|_| l.add("copied", &Map::new()));
        assert_eq!((l.all().len(), Diary::open(&d).all().len()), (KEPT, KEPT));
        assert!(fs::read_to_string(d.join("care/log.jsonl")).unwrap().lines().count() <= 2 * KEPT);
        fs::remove_dir_all(d).unwrap();
    }
}
