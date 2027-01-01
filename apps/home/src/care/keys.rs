//! Keys for other programs: what one may is chosen by an admin, only its hash is kept, and it can be taken back at any moment.
//! [`needs`] says for every call what a key has to be allowed. What is not in it is for no key at all.

use super::copies::write_whole;
use super::{Care, diary, held, no, sorry};
use crate::keep::{hash, hex, now, random};
use crate::web::{Home, No};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// So a key is known at first sight, also by those who look for lost ones.
const MARK: &str = "lectus-";
const MOST: usize = 50;
/// That it was used is written down so often, in milliseconds.
const OFTEN: i64 = 600_000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Needs {
    /// Nothing: it is for everybody.
    Free,
    Now,
    Read,
    Play,
    All,
    /// Devices and people only.
    Never,
}
/// What an admin can choose, and in the words of the page.
const RIGHTS: [(&str, Needs, &str); 4] =
    [("now", Needs::Now, "See what plays now"), ("read", Needs::Read, "See the library"), ("play", Needs::Play, "Play, stop and change"), ("all", Needs::All, "Everything, as an admin")];

/// What a call needs. The parts of a path are found as the calls themselves find them.
pub fn needs(method: &str, path: &str) -> Needs {
    let get = matches!(method, "GET" | "HEAD");
    if let Some(rest) = path.get(..7).filter(|p| p.eq_ignore_ascii_case("/media/")).map(|_| path[7..].to_ascii_lowercase()) {
        let p: Vec<&str> = rest.split('/').filter(|x| !x.is_empty()).collect();
        return of_media(get, &crate::web::media::from_old(&p).map_or(p, |x| x.0));
    }
    let p: Vec<&str> = path.split('/').filter(|x| !x.is_empty()).collect();
    let ["v1", p @ ..] = p.as_slice() else { return Needs::Never };
    match (p, get) {
        (["hello" | "openapi"], true) => Needs::Free,
        (["care", "watched"], true) | (["screens", ..], true) => Needs::Now,
        (["recordings", ..] | ["films"], true) if p != ["recordings", "settings"] => Needs::Read,
        (["screens" | "tickets", ..], _) | (["film", ..], true) => Needs::Play,
        // A key gives nobody else a way in.
        (["care", "keys", ..], _) => Needs::Never,
        (["care" | "plugins" | "library" | "converter" | "moving" | "away" | "recordings" | "devices" | "guests", ..] | ["sync"], _) => Needs::All,
        (["admins" | "logins"], true) => Needs::All,
        _ => Needs::Never,
    }
}
fn of_media(get: bool, p: &[&str]) -> Needs {
    match (p, get) {
        (["quickconnect", ..] | ["sessions", "logout"] | ["users", "authenticatebyname" | "authenticatewithquickconnect"], _) => Needs::Never,
        (["sessions"], true) => Needs::Now,
        (["videos", _, "trickplay", ..] | ["audio", _, "lyrics"], true) => Needs::Read,
        (["items", _, "playbackinfo" | "download" | "file"] | ["videos" | "audio", ..], _) => Needs::Play,
        (["useritems" | "userplayeditems" | "userfavoriteitems" | "playlists", ..], false) => Needs::Play,
        (["sessions", "playing" | "capabilities" | "viewing", ..] | ["displaypreferences", _] | ["clientlog", ..], false) => Needs::Play,
        (_, true) => Needs::Read,
        _ => Needs::All,
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Key {
    id: String,
    name: String,
    rights: Vec<String>,
    hash: String,
    made: i64,
    used: i64,
    /// The admin who made it; "" when a device of the whole home did.
    by: String,
}
impl Key {
    fn may(&self, n: Needs) -> bool {
        let has = |w: &str| self.rights.iter().any(|r| r == w);
        match n {
            Needs::Free => true,
            Needs::Never => false,
            Needs::All => has("all"),
            Needs::Play => has("play") || has("all"),
            // Whoever plays something has to find it first.
            Needs::Read => has("read") || has("play") || has("all"),
            Needs::Now => has("now") || has("all"),
        }
    }
    fn shown(&self) -> Value {
        json!({"id": self.id, "name": self.name, "rights": self.rights, "made": self.made, "used": self.used})
    }
    fn device(&self) -> String {
        format!("key-{}", self.id)
    }
    fn take(&mut self, b: &Value) -> Result<(), No> {
        if let Some(n) = b["name"].as_str() {
            self.name = diary::clean(n).trim().chars().take(60).collect();
        }
        if !b["rights"].is_null() {
            let l = b["rights"].as_array().ok_or(no(400, "bad"))?;
            if l.iter().any(|r| !RIGHTS.iter().any(|x| r == x.0)) {
                return Err(no(400, "bad"));
            }
            self.rights = RIGHTS.iter().filter(|x| l.iter().any(|r| r == x.0)).map(|x| x.0.into()).collect();
        }
        if self.name.is_empty() {
            return Err(sorry("name", "Give the key a name, so that you know later what it is for."));
        }
        if self.rights.is_empty() { Err(sorry("rights", "Choose what the program may do.")) } else { Ok(()) }
    }
}

/// A key that just asks something.
pub struct Held {
    /// What stands in the place of a device.
    pub device: String,
    key: Key,
}
impl Held {
    pub fn may(&self, method: &str, path: &str) -> bool {
        self.key.may(needs(method, path))
    }
}

pub struct Keys {
    file: PathBuf,
    all: Mutex<Vec<Key>>,
}
impl Keys {
    pub fn open(data: &Path) -> Keys {
        let file = data.join("care/keys.json");
        let all = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Keys { file, all: Mutex::new(all) }
    }
    fn save(&self, l: &[Key]) -> Result<(), No> {
        let write = || write_whole(&self.file, &serde_json::to_vec_pretty(l)?);
        write().map_err(|e: std::io::Error| sorry("disk", format!("It could not be written: {e}")))
    }
    /// The key with this secret, which is used now.
    pub fn of(&self, secret: &str) -> Option<Held> {
        let h = secret.starts_with(MARK).then(|| hash(secret))?;
        let mut l = held(&self.all);
        let k = l.iter_mut().find(|k| k.hash == h)?;
        let old = std::mem::replace(&mut k.used, now());
        let k = k.clone();
        if k.used - old > OFTEN {
            // Without a disk it is still used.
            let _ = self.save(&l);
        }
        Some(Held { device: k.device(), key: k })
    }
    /// The name of the key that stands in the place of this device, while there is one.
    pub fn name(&self, device: &str) -> Option<String> {
        held(&self.all).iter().find(|k| k.device() == device).map(|k| k.name.clone())
    }
}

/// A key is worth no more than the admin who made it: it ends when they are none any more. Gives the devices whose keys ended.
pub(super) fn tidy(home: &Home) -> Vec<String> {
    let mut l = held(&home.care.keys.all);
    let (stay, gone): (Vec<Key>, Vec<Key>) = l.iter().cloned().partition(|k| k.by.is_empty() || home.keep.is_admin(&k.by));
    if !gone.is_empty() {
        // Without a disk they are over as well, until the next start looks again.
        let _ = home.care.keys.save(&stay);
        *l = stay;
    }
    gone.iter().map(Key::device).collect()
}

/// `/v1/care/keys...`. The second is the device whose key was taken back.
pub(super) fn answer(c: &Care, by: &str, method: &str, rest: &[&str], body: &Value) -> Result<(Value, Option<String>), No> {
    let mut l = held(&c.keys.all);
    let mut new = l.clone();
    let at = |id: &str| l.iter().position(|k| k.id == id).ok_or(no(404, "key"));
    let (told, news, gone) = match (method, rest) {
        ("GET", []) => {
            let rights = RIGHTS.map(|r| json!({"id": r.0, "words": r.2}));
            return Ok((json!({"keys": l.iter().map(Key::shown).collect::<Vec<_>>(), "rights": rights}), None));
        }
        ("POST", []) => {
            if l.len() >= MOST {
                return Err(no(429, "many"));
            }
            let secret = format!("{MARK}{}", hex(&random::<20>()));
            let mut k = Key { id: hex(&random::<8>()), hash: hash(&secret), made: now(), by: by.into(), ..Key::default() };
            k.take(body)?;
            let mut j = k.shown();
            j["key"] = secret.into();
            let name = k.name.clone();
            new.push(k);
            (j, Some(("key_made", name)), None)
        }
        ("PUT", [id]) => {
            let i = at(id)?;
            new[i].take(body)?;
            (new[i].shown(), None, None)
        }
        ("DELETE", [id]) => {
            let k = new.remove(at(id)?);
            (json!({}), Some(("key_gone", k.name.clone())), Some(k.device()))
        }
        _ => return Err(no(404, "path")),
    };
    c.keys.save(&new)?;
    *l = new;
    drop(l);
    if let Some((what, name)) = news {
        c.happened(what, json!({"name": name}));
    }
    Ok((told, gone))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_call_needs() {
        use Needs::*;
        for (m, p, n) in [
            ("GET", "/v1/hello", Free),
            ("GET", "/v1/care/watched", Now),
            ("DELETE", "/v1/care/watched", All),
            ("GET", "/media/Sessions", Now),
            ("GET", "/media/Items", Read),
            ("GET", "/MEDIA/Users/1/Items/2", Read),
            ("GET", "/media/Users/1/Items/2/Download", Play),
            ("GET", "/media//Videos/2/stream.mkv", Play),
            ("GET", "/media/Videos/2/Trickplay/320/0.jpg", Read),
            ("POST", "/media/Items/2/PlaybackInfo", Play),
            ("GET", "/media/UserItems/2/UserData", Read),
            ("POST", "/media/UserItems/2/UserData", Play),
            ("GET", "/media/Playlists/2/Items", Read),
            ("POST", "/media/Playlists", Play),
            ("DELETE", "/media/Items/2", All),
            ("POST", "/media/Collections", All),
            ("POST", "/media/Sessions/Playing/Progress", Play),
            ("POST", "/media/Sessions/Logout", Never),
            ("GET", "/media/QuickConnect/Initiate", Never),
            ("POST", "/media/QuickConnect/Authorize", Never),
            ("POST", "/v1/screens/1/tell", Play),
            ("GET", "/v1/care/keys", Never),
            ("GET", "/v1/care//keys", Never),
            ("POST", "/v1/care/copies", All),
            ("POST", "/v1/sync", All),
            ("PUT", "/v1/admins/3", Never),
            ("PUT", "/v1/logins/3", Never),
            ("POST", "/v1/code", Never),
            ("POST", "/v1/quick", Never),
            ("GET", "/v1/wait", Never),
            ("GET", "/v1/something", Never),
            ("GET", "/web/me", Never),
        ] {
            assert_eq!(needs(m, p), n, "{m} {p}");
        }
    }

    /// docs/api.yaml says for every call what it needs, and that is what counts.
    #[test]
    fn as_described() {
        let (mut path, mut method, mut n) = (String::new(), "", 0);
        for l in super::super::API.lines() {
            if let Some(p) = l.strip_prefix("  /").and_then(|p| p.strip_suffix(':')) {
                path = format!(
                    "/{}",
                    p.split('/')
                        .map(|x| if x == "{what}" {
                            "in"
                        } else if x.starts_with('{') {
                            "1"
                        } else {
                            x
                        })
                        .collect::<Vec<_>>()
                        .join("/")
                );
            } else if let Some(m) = l.strip_prefix("    ").and_then(|m| m.strip_suffix(':')) {
                method = m;
            } else if let Some(r) = l.strip_prefix("      x-right: ") {
                let m = method.to_uppercase();
                let (is, guest) = (needs(&m, &path), super::super::guests::may(&m, &path));
                let good = match r {
                    // Without any token; one of a key or a guest has nothing to do there.
                    "free" => is == Needs::Free || m == "POST" && ["/v1/join", "/v1/guest"].contains(&path.as_str()),
                    "guest" => is == Needs::Never && guest,
                    "device" => is == Needs::Never && !guest,
                    r => RIGHTS.iter().any(|x| x.0 == r && x.1 == is) && !guest,
                };
                assert!(good, "{m} {path}: {r}, and it is {is:?}");
                n += 1;
            }
        }
        assert!(n > 70, "{n}");
    }

    #[test]
    fn rights() {
        let of = |l: &[&str]| Key { rights: l.iter().map(|r| r.to_string()).collect(), ..Key::default() };
        let all = [Needs::Free, Needs::Now, Needs::Read, Needs::Play, Needs::All, Needs::Never];
        let may = |l: &[&str]| all.map(|n| of(l).may(n));
        assert_eq!(may(&["now"]), [true, true, false, false, false, false]);
        assert_eq!(may(&["read"]), [true, false, true, false, false, false]);
        assert_eq!(may(&["play"]), [true, false, true, true, false, false]);
        assert_eq!(may(&["all"]), [true, true, true, true, true, false]);
        let mut k = Key::default();
        for bad in [json!({"name": "x"}), json!({"name": " ", "rights": ["read"]}), json!({"name": "x", "rights": ["root"]}), json!({"name": "x", "rights": "all"}), json!(null)] {
            assert!(k.clone().take(&bad).is_err(), "{bad}");
        }
        assert!(k.take(&json!({"name": "Garden", "rights": ["play", "now"]})).is_ok());
        assert_eq!(k.rights, ["now", "play"]);
    }
}
