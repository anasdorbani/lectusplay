//! Signing in with a name and a password (docs/home.md). Home knows neither the password nor anything one could sign in with.

use crate::keep::{All, Keep, LEFT, Why, good, hex, random, tidy_name};
use crate::login::{Mac, ROUNDS, equal, key, same_name, stored, turned, unhex};
use crate::records::{Json, Record, map, number, text};
use crate::web::near;
use std::io::{self, Write};
use std::net::IpAddr;
use std::path::Path;
use std::time::{Duration, Instant};

/// What stands in the record of an admin beside the first.
const RULES: &str = r#"{"admin":true}"#;
const NONCE: Duration = Duration::from_secs(60);
const WRONG: Duration = Duration::from_secs(300);
const WRONG_NAME: usize = 5;
const WRONG_FROM: usize = 20;
/// Begun and not finished, from one address and in all.
const OPEN_FROM: usize = 8;
const OPEN: usize = 256;

#[derive(Clone)]
pub struct Login {
    pub name: String,
    salt: String,
    rounds: u32,
    stored: [u8; 32],
}
impl Login {
    /// None when it is a removal, or damaged.
    pub fn of(j: &Json) -> Option<Login> {
        let (salt, rounds) = (j.str("salt"), j.int("rounds")?);
        let good = !j.str("name").trim().is_empty() && unhex(salt)?.len() == 16 && (ROUNDS as i64..=10_000_000).contains(&rounds);
        let stored = unhex(j.str("stored"))?.try_into().ok()?;
        good.then(|| Login { name: tidy_name(j.str("name")), salt: salt.to_lowercase(), rounds: rounds as u32, stored })
    }
    pub fn line(&self, who: &str) -> String {
        map([("login", text(who)), ("name", text(&self.name)), ("salt", text(&self.salt)), ("rounds", number(self.rounds)), ("stored", text(&hex(&self.stored)))]).text() + "\n"
    }
}

/// Somebody is signing in.
pub struct Try {
    nonce: String,
    /// As names are compared.
    name: String,
    from: IpAddr,
    made: Instant,
}

/// Who the admin is among people as (who, marked): the one that is marked, of several the smallest; nobody marked is 0, or the smallest when 0 was removed.
pub fn admin<'a>(people: impl Iterator<Item = (&'a str, bool)>, no_0: bool) -> String {
    let mut l: Vec<_> = people.map(|(w, m)| (!m, w.parse().unwrap_or(u64::MAX), w)).collect();
    l.sort();
    match l.first() {
        Some((false, _, w)) => w.to_string(),
        Some((_, _, w)) if no_0 => w.to_string(),
        _ => "0".into(),
    }
}

/// Whether it can be the number of a person.
fn number_of(who: &str) -> bool {
    !who.is_empty() && who.len() <= 20 && who.bytes().all(|b| b.is_ascii_digit())
}

impl All {
    /// How many seconds this name or address has to wait after too many wrong ones.
    fn wait(&mut self, name: &str, from: IpAddr) -> Result<(), Why> {
        self.wrong.retain(|x| x.0.elapsed() < WRONG);
        let over = |l: Vec<Instant>, most: usize| l.len().checked_sub(most).map(|n| (WRONG - l[n].elapsed().min(WRONG)).as_secs() + 1);
        // Counted by itself for those outside: nobody there can lock somebody out at home.
        let named = over(self.wrong.iter().filter(|x| x.1 == name && near(x.2) == near(from)).map(|x| x.0).collect(), WRONG_NAME);
        let from = over(self.wrong.iter().filter(|x| x.2 == from).map(|x| x.0).collect(), WRONG_FROM);
        named.max(from).map_or(Ok(()), |s| Err(Why::Wait(s)))
    }

    /// The one that is marked in the records of people, as every version knows it. There is always one.
    pub fn admin(&self) -> String {
        let people: Vec<_> = self.records.iter().filter_map(|(k, x)| Some((k.strip_prefix("person|")?, x.r.v.as_deref().and_then(Json::read)?.yes("admin")))).collect();
        if !people.iter().any(|p| p.1)
            && let Some(w) = self.others().into_iter().next()
        {
            return w;
        }
        admin(people.into_iter(), self.records.get("person|0").is_some_and(|x| x.r.v.is_none()))
    }
    /// The admins beside that one, the smallest number first. They have a record of their own, `rule|<who>`: 0.3.0 takes the mark away from the second of two.
    fn others(&self) -> Vec<String> {
        let mut l: Vec<_> = self.records.iter().filter(|x| x.1.r.v.as_deref() == Some(RULES)).filter_map(|x| x.0.strip_prefix("rule|")).filter(|w| self.is_here(w)).map(String::from).collect();
        l.sort_by_key(|w| (w.len(), w.clone()));
        l
    }
    pub fn is_here(&self, who: &str) -> bool {
        self.records.get(&format!("person|{who}")).is_some_and(|x| x.r.v.is_some())
    }
    pub fn admins(&self) -> Vec<String> {
        let mut l = vec![self.admin()];
        l.extend(self.others().into_iter().filter(|w| *w != l[0]).collect::<Vec<_>>());
        l
    }
    pub fn is_admin(&self, who: &str) -> bool {
        self.records.get(&format!("rule|{who}")).is_some_and(|x| x.r.v.as_deref() == Some(RULES)) && self.is_here(who) || who == self.admin()
    }
    /// Whether this would take away the only admin, who stays. `new` is what comes together with it.
    pub fn is_last(&self, k: &str, r: &Record, new: &[(String, Record)]) -> bool {
        let Some(who) = k.strip_prefix("person|").filter(|_| r.v.is_none()) else { return false };
        let marked = |(k, r): &(String, Record)| k.starts_with("person|") && r.v.as_deref().and_then(Json::read).is_some_and(|v| v.yes("admin"));
        who == self.admin() && self.is_here(who) && self.admins().len() < 2 && !new.iter().any(marked) && !self.first_waits(who)
    }
    /// Whether the first person decides once `who` is gone. An app where they never chose a name has no record of them to send, so Home knows of them by that alone; where people sign in, they can too.
    fn first_waits(&self, who: &str) -> bool {
        who != "0" && !self.records.contains_key("person|0") && (self.logins.is_empty() || self.logins.contains_key("0"))
    }
    /// Somebody is no longer among the people: their devices and what they might go too, and one of the other admins gets the mark when it was theirs.
    pub fn gone(&mut self, who: &str) -> io::Result<()> {
        self.forget_login(who)?;
        for id in self.devices.iter().filter(|(_, d)| d.who == who).map(|x| x.0.clone()).collect::<Vec<_>>() {
            self.let_go(&id)?;
        }
        let mut l = vec![];
        if self.records.get(&format!("rule|{who}")).is_some_and(|x| x.r.v.is_some()) {
            l.push((format!("rule|{who}"), Json::Null));
        }
        let first = self.admin();
        if self.others().contains(&first) {
            l.extend(self.mark(&first, true));
        }
        self.put_all(&l)
    }
    fn mark(&self, who: &str, yes: bool) -> Option<(String, Json)> {
        let k = format!("person|{who}");
        let Some(Json::Map(mut m)) = self.records.get(&k).and_then(|x| Json::read(x.r.v.as_deref()?)) else { return None };
        (m.insert("admin".into(), Json::Bool(yes)) != Some(Json::Bool(yes))).then_some((k, Json::Map(m)))
    }

    pub fn forget_login(&mut self, who: &str) -> io::Result<bool> {
        let had = self.logins.contains_key(who);
        if had {
            self.log.add(&(map([("login", text(who))]).text() + "\n"))?;
            self.logins.remove(who);
        }
        Ok(had)
    }
}

/// For somebody who forgot the password and sits at the computer of Home: the running program takes it up at the next sign-in.
pub fn leave_password(data: &Path, name: &str, password: &str) -> Result<(), String> {
    if password.chars().count() < 6 {
        return Err("The password needs at least 6 characters.".into());
    }
    if !data.join("home.jsonl").is_file() {
        return Err(format!("There is no LectusPlay Home in {}. Say where it is with --data.", data.display()));
    }
    let salt = random::<16>();
    let line = Login { name: tidy_name(name), salt: hex(&salt), rounds: ROUNDS, stored: stored(&key(password, &salt, ROUNDS)) }.line("");
    let write = || {
        let (at, new) = (data.join(LEFT), data.join("new-password.part"));
        let _ = std::fs::remove_file(&new);
        let mut o = std::fs::OpenOptions::new();
        o.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
        o.open(&new)?.write_all(line.as_bytes())?;
        std::fs::rename(new, at)
    };
    write().map_err(|e: io::Error| format!("The password cannot be written: {e}"))
}

impl Keep {
    /// Takes up what `lectusplay-home password` left: for the login or the person with that name, otherwise for the admin.
    fn take_left(&self, a: &mut All) {
        let Ok(s) = std::fs::read_to_string(&self.left) else { return };
        let _ = std::fs::remove_file(&self.left);
        let Some(mut l) = Json::read(s.trim()).as_ref().and_then(Login::of) else { return };
        let name = same_name(&l.name);
        let person = || {
            let named = |v: &str| Json::read(v).is_some_and(|v| same_name(v.str("name")) == name);
            a.records.iter().filter(|(_, x)| x.r.v.as_deref().is_some_and(named)).find_map(|(k, _)| k.strip_prefix("person|"))
        };
        let who = a.logins.iter().find(|(_, x)| same_name(&x.name) == name).map(|x| x.0.as_str()).or_else(person).map_or_else(|| a.admin(), String::from);
        if let (Some(had), false) = (a.logins.get(&who), a.logins.iter().any(|(w, x)| *w == who && same_name(&x.name) == name)) {
            l.name = had.name.clone();
        }
        if a.log.add(&l.line(&who)).is_ok() {
            a.wrong.clear();
            a.logins.insert(who, l);
        }
    }

    pub fn is_new(&self) -> bool {
        self.all().is_new()
    }

    /// The first account, made on the page of Home before anything has joined. That person is the admin.
    pub fn set_up(&self, j: &Json, id: &str, device: &str, kind: &str) -> Result<(String, String), Why> {
        let l = Login::of(j).filter(|_| good(id, kind)).ok_or(Why::Bad)?;
        let mut a = self.all();
        if !a.is_new() {
            return Err(Why::Own);
        }
        // An account that was made on a device keeps the number and the picture it has there.
        let who = if number_of(j.str("who")) { j.str("who").to_string() } else { a.admin() };
        let mut v = match a.records.get(&format!("person|{who}")).and_then(|x| x.r.v.as_deref()).and_then(Json::read) {
            Some(Json::Map(m)) => m,
            _ => Default::default(),
        };
        for k in ["face", "color"] {
            let given = j.str(k);
            if !given.is_empty() && given.len() < 40 {
                v.insert(k.into(), text(given));
            }
            v.entry(k.into()).or_insert_with(|| text(if k == "face" { "popcorn" } else { "Purple" }));
        }
        v.insert("name".into(), text(&l.name));
        v.insert("admin".into(), Json::Bool(true));
        v.insert("kids".into(), Json::Bool(false));
        a.put(&format!("person|{who}"), &Json::Map(v))?;
        a.log.add(&l.line(&who))?;
        a.logins.insert(who.clone(), l);
        let token = a.let_in(id, device, kind, &who)?;
        self.news.notify_all();
        Ok((token, who))
    }

    /// Whether there is one.
    pub fn has_logins(&self) -> bool {
        !self.all().logins.is_empty()
    }

    /// The first half: what the device needs to work out its proof. A name nobody has looks like any other.
    pub fn login(&self, from: IpAddr, name: &str) -> Result<(String, String, u32), Why> {
        let name = same_name(name);
        if name.is_empty() || name.len() > 400 {
            return Err(Why::Bad);
        }
        let mut a = self.all();
        self.take_left(&mut a);
        a.wait(&name, from)?;
        a.tries.retain(|t| t.made.elapsed() < NONCE);
        if let (true, Some(n)) = (a.tries.iter().filter(|t| t.from == from).count() >= OPEN_FROM, a.tries.iter().position(|t| t.from == from)) {
            a.tries.remove(n);
        } else if a.tries.len() >= OPEN {
            return Err(Why::Wait(NONCE.as_secs()));
        }
        // Worked out for real names, too, so that both take as long.
        let made_up = hex(&Mac::new(a.made_up.as_bytes()).of(&[name.as_bytes()])[..16]);
        let (salt, rounds) = a.logins.values().find(|l| same_name(&l.name) == name).map_or((made_up, ROUNDS), |l| (l.salt.clone(), l.rounds));
        let nonce = hex(&random::<16>());
        a.tries.push(Try { nonce: nonce.clone(), name, from, made: Instant::now() });
        Ok((nonce, salt, rounds))
    }

    /// The second half: the token, and the person.
    pub fn signed_in(&self, from: IpAddr, nonce: &str, proof: &str, id: &str, device: &str, kind: &str) -> Result<(String, String), Why> {
        let proof: Option<[u8; 32]> = unhex(proof).and_then(|p| p.try_into().ok());
        let Some(proof) = proof.filter(|_| good(id, kind)) else { return Err(Why::Bad) };
        let mut a = self.all();
        a.tries.retain(|t| t.made.elapsed() < NONCE);
        let Some(n) = a.tries.iter().position(|t| t.nonce == nonce) else { return Err(Why::Login) };
        let t = a.tries.remove(n);
        a.wait(&t.name, from)?;
        let login = a.logins.iter().find(|(_, l)| same_name(&l.name) == t.name).map(|(w, l)| (w.clone(), l.stored));
        // For nobody the same work is done, with something that no key belongs to.
        let kept = login.as_ref().map_or([0; 32], |l| l.1);
        let right = equal(&stored(&turned(&proof, &kept, nonce, id)), &kept);
        let Some((who, _)) = login.filter(|_| right) else {
            a.wrong.push((Instant::now(), t.name, from));
            return Err(Why::Login);
        };
        a.wrong.retain(|x| x.1 != t.name || near(x.2) != near(from));
        let token = a.let_in(id, device, kind, &who)?;
        self.news.notify_all(); // the token it had before is over
        Ok((token, who))
    }

    /// For an app made for Jellyfin, which sends the password itself. The same limits count, and a name nobody has takes as long.
    #[allow(dead_code)]
    pub fn password(&self, from: IpAddr, name: &str, password: &str) -> Result<String, Why> {
        let name = same_name(name);
        if name.is_empty() || name.len() > 400 || password.len() > 1000 {
            return Err(Why::Login);
        }
        let (login, made_up) = {
            let mut a = self.all();
            self.take_left(&mut a);
            a.wait(&name, from)?;
            // Counted as wrong until it was right: many at once are no way around the limit.
            a.wrong.push((Instant::now(), name.clone(), from));
            (a.logins.iter().find(|(_, l)| same_name(&l.name) == name).map(|(w, l)| (w.clone(), l.clone())), a.made_up.clone())
        };
        let (salt, rounds, kept) = login.as_ref().map_or((made_up, ROUNDS, [0; 32]), |(_, l)| (l.salt.clone(), l.rounds, l.stored));
        let right = equal(&stored(&key(password, &unhex(&salt).unwrap_or_default(), rounds)), &kept);
        let (who, _) = login.filter(|_| right).ok_or(Why::Login)?;
        self.all().wrong.retain(|x| x.1 != name || near(x.2) != near(from));
        Ok(who)
    }

    pub fn logins(&self) -> Vec<(String, String)> {
        self.all().logins.iter().map(|(w, l)| (w.clone(), l.name.clone())).collect()
    }
    /// Those that this one may know of.
    pub fn logins_for(&self, who: &str, admin: bool) -> Vec<(String, String)> {
        self.logins().into_iter().filter(|(w, _)| admin || w == who).collect()
    }

    /// A device that joined without a login may change all, the app has asked for the PIN; one of the admin too, and any other only that person's own.
    fn may(a: &All, device: &str, who: &str) -> Result<(), Why> {
        let of = a.devices.get(device).map_or("", |d| &d.who);
        if of.is_empty() || of == who || a.is_admin(of) { Ok(()) } else { Err(Why::Own) }
    }

    pub fn set_login(&self, device: &str, who: &str, j: &Json) -> Result<(), Why> {
        // Only a name: the password stays as it is.
        let named = j.get("stored").is_none().then(|| j.str("name")).filter(|n| !n.trim().is_empty());
        let had = named.and_then(|n| Some(Login { name: tidy_name(n), ..self.all().logins.get(who)?.clone() }));
        let l = had.or_else(|| Login::of(j)).ok_or(Why::Bad)?;
        if !number_of(who) {
            return Err(Why::Bad);
        }
        let mut a = self.all();
        Keep::may(&a, device, who)?;
        if a.logins.iter().any(|(w, x)| w != who && same_name(&x.name) == same_name(&l.name)) {
            return Err(Why::Name);
        }
        a.log.add(&l.line(who))?;
        a.logins.insert(who.into(), l);
        Ok(())
    }

    /// Makes somebody an admin, or takes that away. The last one stays.
    pub fn set_admin(&self, device: &str, who: &str, yes: bool) -> Result<(), Why> {
        let mut a = self.all();
        if !a.devices.get(device).is_some_and(|d| d.app.is_empty() && (d.who.is_empty() || a.is_admin(&d.who))) {
            return Err(Why::Own);
        }
        if !number_of(who) || !(a.is_here(who) || who == a.admin()) {
            return Err(Why::Bad);
        }
        if a.is_admin(who) == yes {
            return Ok(());
        }
        let rule = |w: &str, yes: bool| (format!("rule|{w}"), if yes { Json::read(RULES).unwrap_or(Json::Null) } else { Json::Null });
        let mut l = vec![];
        if yes {
            l.push(rule(who, true));
            // Older versions would keep to them.
            if a.records.get(&format!("limit|{who}")).is_some_and(|x| x.r.v.is_some()) {
                l.push((format!("limit|{who}"), Json::Null));
            }
        } else {
            if a.admin() == who {
                let next = a.others().into_iter().find(|w| w != who).ok_or(Why::Last)?;
                l.extend(a.mark(&next, true));
                l.extend(a.mark(who, false));
            }
            l.push(rule(who, false));
        }
        a.put_all(&l)?;
        self.news.notify_all();
        Ok(())
    }

    /// False when there was none.
    pub fn remove_login(&self, device: &str, who: &str) -> Result<bool, Why> {
        let mut a = self.all();
        Keep::may(&a, device, who)?;
        Ok(a.forget_login(who)?)
    }

    /// Ends everything that waits, and writes nothing more.
    pub fn end(&self) {
        self.all().over = true;
        self.news.notify_all();
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::login;

    const ID: &str = "0123456789abcdef";
    fn keep(n: &str) -> (Keep, std::path::PathBuf) {
        let d = std::env::temp_dir().join(format!("lp-login-{n}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        (Keep::open(&d, "x").unwrap(), d)
    }
    pub fn made(name: &str, password: &str) -> Json {
        let salt = random::<16>();
        map([("name", text(name)), ("salt", text(&hex(&salt))), ("rounds", number(ROUNDS)), ("stored", text(&hex(&stored(&login::key(password, &salt, ROUNDS)))))])
    }
    fn sign_in(k: &Keep, from: IpAddr, name: &str, password: &str, id: &str) -> Result<(String, String), Why> {
        let (nonce, salt, rounds) = k.login(from, name)?;
        let key = login::key(password, &unhex(&salt).unwrap(), rounds);
        k.signed_in(from, &nonce, &hex(&turned(&key, &stored(&key), &nonce, id)), id, "Mac", "computer")
    }
    fn set(k: &Keep, l: &str) {
        k.sync(0, &[Json::read(l).unwrap()]).unwrap();
    }

    #[test]
    fn the_first_person_without_a_name() {
        let (k, d) = keep("nameless");
        let t = std::cell::Cell::new(crate::keep::now() - 1000);
        let says = |k: &Keep, who: &str, v: &str| {
            t.set(t.get() + 1);
            set(k, &format!(r#"{{"k":"person|{who}","t":{},"v":{v}}}"#, t.get()))
        };
        k.join("", "", ID, "TV", "tv").unwrap();
        // Handed over to Ben and back again: the app has nothing to say of the first person but that Ben goes.
        says(&k, "5", r#"{"admin":true,"name":"Ben"}"#);
        assert_eq!(k.admins(), ["5"]);
        says(&k, "5", "null");
        assert_eq!((k.admins(), k.value("person|5")), (vec!["0".to_string()], None));
        // Where people sign in and the first one cannot, nobody would be left to decide.
        says(&k, "5", r#"{"admin":true,"name":"Ben"}"#);
        k.set_login(ID, "5", &made("Ben", "secret-1")).unwrap();
        says(&k, "5", "null");
        assert!(k.is_admin("5") && k.value("person|5").is_some());
        // Nor when the first one was taken out.
        let (k, d2) = keep("nameless2");
        k.join("", "", ID, "TV", "tv").unwrap();
        for (who, v) in [("0", r#"{"name":"Mia"}"#), ("5", r#"{"admin":true,"name":"Ben"}"#), ("0", "null"), ("5", "null")] {
            says(&k, who, v);
        }
        assert_eq!((k.admins(), k.value("person|5").is_some()), (vec!["5".to_string()], true));
        [d, d2].iter().for_each(|d| std::fs::remove_dir_all(d).unwrap());
    }

    #[test]
    fn several_admins() {
        let (k, d) = keep("several");
        let now = crate::keep::now();
        let later = |n: i64| crate::keep::now() + n;
        let person = |who: &str, admin: bool| set(&k, &format!(r#"{{"k":"person|{who}","t":{now},"v":{{"admin":{admin},"kids":false,"name":"P{who}"}}}}"#));
        k.join("", "", ID, "TV", "tv").unwrap();
        // More than 0.3.0 can make itself; it takes them all when they come.
        person("0", true);
        (1..40).for_each(|n| person(&n.to_string(), false));
        set(&k, r#"{"k":"limit|7","t":1,"v":{"age":12}}"#);
        let [sam, mia] = [("a", "0"), ("b", "7")].map(|(id, who)| {
            let t = k.all().let_in(&id.repeat(16), "Mac", "computer", who).unwrap();
            k.who(&t).unwrap()
        });
        assert_eq!((k.admins(), k.rules(&mia)), (vec!["0".to_string()], false));
        assert_eq!((k.set_admin(&mia, "7", true), k.set_admin(&sam, "0", false), k.set_admin(&sam, "99", true)), (Err(Why::Own), Err(Why::Last), Err(Why::Bad)));
        // A device cannot write it either, and hears what is right.
        set(&k, r#"{"k":"rule|7","t":5,"v":{"admin":true}}"#);
        assert!(!k.is_admin("7"));
        k.set_admin(&sam, "7", true).unwrap();
        assert_eq!((k.admins(), k.admin(), k.rules(&mia), k.value("limit|7")), (vec!["0".to_string(), "7".into()], "0".into(), true, None));
        let gone = Json::read(&format!(r#"{{"k":"rule|7","t":{},"v":null}}"#, later(9))).unwrap();
        assert!(k.sync(1000, &[gone]).unwrap().contains(r#""v":{"admin":true}"#) && k.is_admin("7"));
        // What 0.3.0 knows stays: exactly one is marked.
        let marked = |k: &Keep| (0..40).filter(|n| k.value(&format!("person|{n}")).is_some_and(|v| v.contains(r#""admin":true"#))).collect::<Vec<_>>();
        assert_eq!(marked(&k), [0]);
        // The first one gives it up, or is taken out: another has the mark then.
        k.set_admin(&mia, "0", false).unwrap();
        assert_eq!((marked(&k), k.admins(), k.rules(&sam)), (vec![7], vec!["7".to_string()], false));
        k.set_admin(&mia, "3", true).unwrap();
        set(&k, &format!(r#"{{"k":"person|7","t":{},"v":null}}"#, later(20)));
        assert_eq!((marked(&k), k.admins()), (vec![3], vec!["3".to_string()]));
        // The last one cannot be removed, unless another comes in the same breath.
        let out = Json::read(&format!(r#"{{"k":"person|3","t":{},"v":null}}"#, later(30))).unwrap();
        assert!(k.sync(u64::MAX, std::slice::from_ref(&out)).unwrap().contains(r#""k":"person|3""#) && k.is_admin("3"));
        k.sync(0, &[out, Json::read(&format!(r#"{{"k":"person|5","t":{},"v":{{"admin":true,"kids":false,"name":"P5"}}}}"#, later(30))).unwrap()]).unwrap();
        assert_eq!(k.admins(), ["5"]);
        drop(k);
        assert_eq!(Keep::open(&d, "x").unwrap().admins(), ["5"]);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn in_and_out() {
        let (k, d) = keep("in");
        let ip = IpAddr::from([192, 168, 0, 7]);
        assert!(!k.has_logins());
        k.join("", "", ID, "Phone", "phone").unwrap();
        k.set_login(ID, "0", &made(" Sam ", "correct horse")).unwrap();
        assert!(k.has_logins());
        let (t, who) = sign_in(&k, ip, "SAM", "correct horse", "00000000000000aa").unwrap();
        assert_eq!((who.as_str(), k.who(&t).as_deref()), ("0", Some("00000000000000aa")));
        // The same proof does not work twice, nor for another device.
        let (nonce, salt, _) = k.login(ip, "Sam").unwrap();
        let key = login::key("correct horse", &unhex(&salt).unwrap(), ROUNDS);
        let p = hex(&turned(&key, &stored(&key), &nonce, "00000000000000bb"));
        assert_eq!(k.signed_in(ip, &nonce, &p, "00000000000000cc", "x", "tv"), Err(Why::Login));
        assert_eq!(k.signed_in(ip, &nonce, &p, "00000000000000bb", "x", "tv"), Err(Why::Login));
        assert_eq!(k.signed_in(ip, &nonce, "zz", "00000000000000bb", "x", "tv"), Err(Why::Bad));
        // Nobody can sign in with what is in the file, and the file has no password.
        let kept = k.all().logins["0"].stored;
        let (nonce, ..) = k.login(ip, "Sam").unwrap();
        assert_eq!(k.signed_in(ip, &nonce, &hex(&turned(&kept, &kept, &nonce, ID)), ID, "x", "tv"), Err(Why::Login));
        // All of it is there again after a start, also the made-up salts.
        let nobody = k.login(ip, "Nobody").unwrap().1;
        assert_eq!((nobody.len(), k.login(ip, " nobody").unwrap().1), (32, nobody.clone()));
        assert_ne!(k.login(ip, "Somebody").unwrap().1, nobody);
        drop(k);
        let file = std::fs::read_to_string(d.join("home.jsonl")).unwrap();
        assert!(!file.contains("correct horse") && !file.contains(&hex(&key)));
        let k = Keep::open(&d, "x").unwrap();
        assert_eq!(k.login(ip, "NOBODY").unwrap().1, nobody);
        assert_eq!(k.all().devices["00000000000000aa"].who, "0");
        assert_eq!(k.who(&t).as_deref(), Some("00000000000000aa"));
        assert!(sign_in(&k, ip, "sam", "correct horse", "00000000000000dd").is_ok());
        // A new password: the old one is over. Taken away: nobody signs in.
        k.set_login(ID, "0", &made("Sam", "another one")).unwrap();
        assert_eq!(sign_in(&k, ip, "sam", "correct horse", ID), Err(Why::Login));
        assert_eq!((k.remove_login(ID, "0"), k.remove_login(ID, "0")), (Ok(true), Ok(false)));
        assert_eq!(sign_in(&k, ip, "sam", "another one", ID), Err(Why::Login));
        drop(k);
        assert!(!Keep::open(&d, "x").unwrap().has_logins());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn too_many() {
        let (k, d) = keep("many");
        k.join("", "", ID, "Phone", "phone").unwrap();
        k.set_login(ID, "0", &made("Sam", "correct horse")).unwrap();
        let from = |n: u8| IpAddr::from([192, 168, 0, n]);
        let bad = |k: &Keep, ip, name: &str| k.login(ip, name).and_then(|(n, ..)| k.signed_in(ip, &n, &"00".repeat(32), ID, "x", "tv"));
        // Five for a name, from wherever, and a name nobody has is no different.
        for name in ["Sam", "Nobody"] {
            for n in 0..5 {
                assert_eq!(bad(&k, from(n), name), Err(Why::Login));
            }
            assert!(matches!(k.login(from(9), name), Err(Why::Wait(290..=301))));
        }
        assert!(k.login(from(9), "Ben").is_ok());
        // Begun before it was closed: not even the right one counts now.
        k.all().wrong.clear();
        let (nonce, salt, _) = k.login(from(9), "Sam").unwrap();
        (0..5).for_each(|n| drop(bad(&k, from(n), "Sam")));
        let key = login::key("correct horse", &unhex(&salt).unwrap(), ROUNDS);
        assert!(matches!(k.signed_in(from(9), &nonce, &hex(&turned(&key, &stored(&key), &nonce, ID)), ID, "x", "tv"), Err(Why::Wait(_))));
        // Twenty from one address.
        k.all().wrong.clear();
        for n in 0..20 {
            assert_eq!(bad(&k, from(1), &format!("n{n}")), Err(Why::Login));
        }
        assert!(matches!(k.login(from(1), "Ben"), Err(Why::Wait(_))) && k.login(from(2), "Ben").is_ok());
        // Whoever begins and never ends pushes out only their own.
        let first = k.login(from(3), "Ben").unwrap().0;
        (0..40).for_each(|_| drop(k.login(from(4), "Ben")));
        assert!(k.all().tries.iter().any(|t| t.nonce == first) && k.all().tries.len() < 20);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn the_first_account_and_a_forgotten_password() {
        let (k, d) = keep("first");
        let from: IpAddr = "192.168.1.9".parse().unwrap();
        assert!(k.is_new());
        let (token, who) = k.set_up(&made("Sam", "correct horse"), &"a".repeat(16), "Safari", "browser").unwrap();
        assert_eq!(who, "0");
        let me = k.who(&token).unwrap();
        assert!(!k.is_new() && k.sync(0, &[]).unwrap().contains("{\"k\":\"person|0\""));
        assert_eq!(k.set_up(&made("Eve", "correct horse"), &"b".repeat(16), "x", "browser").unwrap_err(), Why::Own);
        assert_eq!(k.join("", "", &"b".repeat(16), "x", "tv").unwrap_err(), Why::Code);
        // The browser signs out: still nobody else can take it over, and a device can ask to come in.
        k.let_go(&me).unwrap();
        assert!(!k.is_new() && k.ask(from, &"b".repeat(16), "x", "tv").is_ok());
        assert_eq!(k.join("", "", &"b".repeat(16), "x", "tv").unwrap_err(), Why::Code);
        let me = k.who(&sign_in(&k, from, "sam", "correct horse", &"a".repeat(16)).unwrap().0).unwrap();
        // Another name, the same password.
        k.set_login(&me, "0", &Json::read("{\"name\":\"Samuel\"}").unwrap()).unwrap();
        assert!(sign_in(&k, from, "Samuel", "correct horse", &"a".repeat(16)).is_ok());
        assert_eq!(k.set_login(&me, "5", &Json::read("{\"name\":\"Noor\"}").unwrap()).unwrap_err(), Why::Bad);
        // Forgotten: whoever sits at the computer of Home makes a new one.
        assert!(leave_password(&d, "Samuel", "short").is_err() && leave_password(&d.join("no"), "Samuel", "long enough").is_err());
        leave_password(&d, "samuel", "new password").unwrap();
        assert_eq!(sign_in(&k, from, "Samuel", "correct horse", &"a".repeat(16)).unwrap_err(), Why::Login);
        assert!(sign_in(&k, from, "Samuel", "new password", &"a".repeat(16)).is_ok());
        assert!(!d.join(LEFT).exists());
        drop(k);
        assert!(sign_in(&Keep::open(&d, "x").unwrap(), from, "Samuel", "new password", &"a".repeat(16)).is_ok());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn an_account_moves_from_a_device() {
        let (k, d) = keep("moves");
        let Json::Map(mut j) = made("Noor", "correct horse") else { panic!() };
        for (a, b) in [("who", "1234567"), ("face", "tomcat"), ("color", "Pink")] {
            j.insert(a.into(), text(b));
        }
        assert_eq!(k.set_up(&Json::Map(j), &"a".repeat(16), "TV", "tv").unwrap().1, "1234567");
        assert_eq!(k.all().admin(), "1234567");
        let all = k.sync(0, &[]).unwrap();
        assert!(all.contains("person|1234567") && all.contains("tomcat") && all.contains("Pink") && !all.contains("person|0"), "{all}");
        assert_eq!(sign_in(&k, "192.168.1.9".parse().unwrap(), "noor", "correct horse", &"b".repeat(16)).unwrap().1, "1234567");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn who_may_change_what() {
        let (k, d) = keep("may");
        let ip = IpAddr::from([10, 0, 0, 1]);
        k.join("", "", ID, "Phone", "phone").unwrap();
        for (w, n) in [("0", "Sam"), ("7", "Ben"), ("9", "Émilie")] {
            k.set_login(ID, w, &made(n, "123456")).unwrap();
        }
        assert_eq!(k.set_login(ID, "9", &made(" sam", "123456")), Err(Why::Name));
        assert_eq!(k.set_login(ID, "x", &made("Kim", "123456")), Err(Why::Bad));
        assert_eq!(k.set_login(ID, "8", &Json::read("{\"name\":\"Kim\",\"salt\":\"00\",\"rounds\":1,\"stored\":\"\"}").unwrap()), Err(Why::Bad));
        let (sam, ben) = ("00000000000000aa", "00000000000000bb");
        assert_eq!(sign_in(&k, ip, "sam", "123456", sam).unwrap().1, "0");
        assert_eq!(sign_in(&k, ip, "BEN", "123456", ben).unwrap().1, "7");
        assert_eq!(sign_in(&k, ip, "e\u{301}milie", "123456", "00000000000000cc").unwrap().1, "9");
        // Nobody is marked, so 0 is the admin.
        assert_eq!(k.set_login(ben, "0", &made("Sam", "654321")), Err(Why::Own));
        assert_eq!(k.remove_login(ben, "9"), Err(Why::Own));
        assert_eq!(k.set_login(ben, "7", &made("Benny", "654321")), Ok(()));
        assert_eq!(k.set_login(sam, "7", &made("Ben", "123456")), Ok(()));
        // Handed over.
        set(&k, "{\"k\":\"person|0\",\"t\":5,\"v\":{\"name\":\"Sam\",\"admin\":false}}");
        set(&k, "{\"k\":\"person|7\",\"t\":5,\"v\":{\"name\":\"Ben\",\"admin\":true}}");
        assert_eq!((k.set_login(ben, "0", &made("Sam", "654321")), k.remove_login(sam, "9")), (Ok(()), Err(Why::Own)));
        // Whoever is removed cannot sign in.
        set(&k, "{\"k\":\"person|9\",\"t\":6,\"v\":null}");
        assert_eq!(k.logins().iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), ["0", "7"]);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn the_admin_is() {
        let e = Json::read(include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/vectors.json"))).unwrap();
        for x in e.list("admins") {
            let l = x.list("people");
            let no_0 = !l.iter().any(|p| p.str("who") == "0");
            assert_eq!(admin(l.iter().map(|p| (p.str("who"), p.yes("admin"))), no_0), x.str("admin"), "{}", x.str("about"));
        }
    }
}
