//! Who asks, and what the one who is named may see. Home looks at that itself, whatever an app does.

use super::ask::{self, Q};
use super::query::inside;
use super::shelf::Index;
use super::taped;
use super::{Ask, Home, No, guest};
use crate::records::Json;
use crate::web::care::guests::MARK as GUEST;
use crate::web::watch::{limit, sid};
use lectusplay_library::Item;
use lectusplay_library::know::Sort;
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::path::Path;

/// What stands before a person's number, to make 32 hex of it: nobody's number looks empty that way.
const PERSON: &str = "1ec7a50000004000";

/// The number of a person as other apps want it.
pub fn person_id(who: &str) -> String {
    format!("{PERSON}{:016x}", who.parse::<u64>().unwrap_or(0))
}
/// The other way round; a plain number is taken too.
pub fn person_of(id: &str) -> Option<String> {
    let id = ask::id(id);
    if let Some(n) = id.strip_prefix(PERSON).filter(|_| id.len() == 32) {
        return u64::from_str_radix(n, 16).ok().map(|n| n.to_string());
    }
    (id.len() < 20 && !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit())).then_some(id)
}

pub fn name_of(home: &Home, who: &str) -> String {
    home.keep.value(&format!("person|{who}")).and_then(|v| Json::read(&v)).map_or(String::new(), |p| p.str("name").into())
}

/// The token of a question, in any of the ways apps of Jellyfin send it.
pub fn token(a: &Ask, q: &Q) -> String {
    let said = |h: &str| -> Option<String> {
        let rest = h.trim();
        if let Some(t) = rest.strip_prefix("Bearer ") {
            return Some(t.trim().into());
        }
        let rest = rest.strip_prefix("MediaBrowser ").or_else(|| rest.strip_prefix("Emby "))?;
        rest.split(',').find_map(|p| p.trim().split_once('=').filter(|(k, _)| k.trim().eq_ignore_ascii_case("token"))).map(|(_, v)| ask::plain(v.trim().trim_matches('"')))
    };
    let heads = [said(&a.auth), Some(a.other_token.clone())].into_iter().flatten().find(|t| !t.is_empty());
    heads.or_else(|| ["apikey", "api_key", "token"].iter().find_map(|k| q.get(k)).map(String::from)).unwrap_or_default()
}

pub struct Me {
    /// "" for Home itself.
    pub device: String,
    /// "Kodi 21", for apps made for Jellyfin: the places they tell become records. LectusPlay writes its own.
    pub app: String,
    /// Whose device it is; "" when it joined with a code, and for Home itself.
    pub who: String,
    /// It may name everybody.
    pub all: bool,
    /// A program with a key (care/keys.rs). What it may was looked at before.
    pub key: bool,
    itself: bool,
}
/// Without a record of its own only the first person is known.
pub fn known(home: &Home, who: &str) -> bool {
    home.keep.is_admin(who) || home.keep.value(&format!("person|{who}")).is_some() || home.care.guests.of(who).is_some()
}
impl Me {
    /// Whoever has a ticket of this device is this one person.
    pub fn holds(device: &str, who: &str) -> Me {
        Me { device: device.into(), app: String::new(), who: who.into(), all: false, key: false, itself: false }
    }
    /// A browser that is signed in, by its line.
    pub fn browser(device: &str, who: &str, all: bool) -> Me {
        Me { all, ..Me::holds(device, who) }
    }
    pub fn of(home: &Home, a: &Ask, q: &Q) -> Option<Me> {
        let t = token(a, q);
        if home.watch.is_own(a, &t) {
            return Some(Me { device: String::new(), app: String::new(), who: String::new(), all: true, key: false, itself: true });
        }
        if let Some(k) = home.care.keys.of(&t) {
            return Some(Me { all: true, key: true, ..Me::holds(&k.device, "") });
        }
        if let Some(g) = home.care.guests.with(&t) {
            return Some(Me::holds(&g.device, &g.who));
        }
        let (device, d) = home.keep.device_of(&t)?;
        // Apps made for Jellyfin: only as long as the admin wants them.
        if !d.app.is_empty() && !home.library.get().is_some_and(|l| l.others()) {
            return None;
        }
        Some(Me { device, app: d.app, all: d.who.is_empty() || home.keep.is_admin(&d.who), who: d.who, key: false, itself: false })
    }

    /// The person of this question. "" is nobody at all: only Home itself, which looks at the limits of each browser later, and a device that belongs to no one.
    pub fn named(&self, home: &Home, q: &Q) -> Result<String, No> {
        let Some(id) = q.get("userid") else { return Ok(self.who.clone()) };
        let who = person_of(id).ok_or((400, "user"))?;
        if !self.all && who != self.who {
            return Err((403, "own").into());
        }
        if known(home, &who) || self.itself { Ok(who) } else { Err((404, "user").into()) }
    }
}

/// Some folders of the library, as limits name them.
#[derive(Default)]
struct Rule {
    only: bool,
    ids: Vec<String>,
}
impl Rule {
    fn hides(&self, folder: &str) -> bool {
        self.ids.iter().any(|x| x == folder) != self.only
    }
}

fn is_show(i: &Item) -> bool {
    matches!(i.sort, Sort::Show | Sort::Season | Sort::Episode)
}
/// It has no folder of its own: it is where the things in it are.
fn is_bunch(i: &Item) -> bool {
    matches!(i.sort, Sort::Collection | Sort::Artist)
}
/// What is in it. A collection has no collections in it, an artist no artists.
fn members<'a>(x: &'a Index, i: &'a Item) -> impl Iterator<Item = &'a Item> {
    i.members.iter().filter_map(|m| Some(&**x.shelf.find(m)?)).filter(|m| !is_bunch(m))
}
/// The folders that something lies in; those of its files, of all its episodes, or of its members.
pub fn folders<'a>(x: &'a Index, i: &'a Item) -> Vec<&'a str> {
    let mut l: Vec<&str> = vec![];
    let mut add = |i: &'a Item| {
        for f in &i.files {
            let f = i.folder_of(f);
            if !l.contains(&f) {
                l.push(f);
            }
        }
    };
    add(i);
    if matches!(i.sort, Sort::Show | Sort::Season) {
        inside(x, i, true).into_iter().map(|n| x.at(n)).filter(|e| e.sort == Sort::Episode).for_each(|e| add(e));
    }
    if is_bunch(i) {
        for f in members(x, i).flat_map(|m| folders(x, m)) {
            if !l.contains(&f) {
                l.push(f);
            }
        }
        return l;
    }
    if l.is_empty() { vec![&i.folder] } else { l }
}

/// What somebody may see.
#[derive(Default)]
pub struct May {
    nothing: bool,
    /// For a guest: the title of the link and what is in it, and nothing else.
    only: Option<HashSet<String>>,
    age: Option<u8>,
    known_only: bool,
    folders: Option<Rule>,
    /// Also for shows.
    shows: Option<Rule>,
    /// Recordings of channels and programmes that are not for them.
    taped: HashMap<String, HashSet<String>>,
}
impl May {
    pub fn of(home: &Home, who: &str) -> May {
        if who.is_empty() {
            return May::default();
        }
        if who.starts_with(GUEST) {
            // What the one who made the link may see, and of that only this.
            let of = home.care.guests.of(who).filter(|x| known(home, &x.0));
            let (Some((by, item)), Some(s)) = (of, home.library.get()) else { return May { nothing: true, ..May::default() } };
            return May { only: Some(guest::parts(&s.now(), &item)), ..May::of(home, &by) };
        }
        let (l, _) = limit(&home.keep, who);
        if l.is_empty() {
            return May::default();
        }
        // What cannot be read hides everything rather than nothing.
        let Some(l) = Json::read(&l) else { return May { nothing: true, ..May::default() } };
        let sid = sid(&home.keep.id);
        let rule = |kind: u8| {
            let g = l.get("groups")?.get(&format!("{sid}:{kind}"))?;
            Some(Rule { only: g.str("mode") == "only", ids: g.list("ids").iter().filter_map(|x| if let Json::Text(t) = x { Some(t.clone()) } else { None }).collect() })
        };
        May {
            nothing: matches!(l.get("services"), Some(Json::List(s)) if !s.iter().any(|x| matches!(x, Json::Text(t) if *t == sid))),
            age: l.int("age").map(|a| a.clamp(0, 99) as u8),
            known_only: l.get("unrated") == Some(&Json::Bool(false)),
            folders: rule(1),
            shows: rule(2),
            taped: taped::hidden(home, who),
            only: None,
        }
    }
    /// Whether there is nothing that is not for them.
    pub fn all(&self) -> bool {
        !self.nothing && self.only.is_none() && self.age.is_none() && !self.known_only && self.everywhere()
    }
    pub fn folder(&self, id: &str) -> bool {
        !self.nothing && !self.folders.as_ref().is_some_and(|r| r.hides(id))
    }
    fn age(&self, a: Option<u8>) -> bool {
        self.age.is_none_or(|most| a.map_or(!self.known_only, |a| a <= most))
    }
    /// Whether a file of a film or of an episode in this folder is for them.
    fn place(&self, show: bool, folder: &str) -> bool {
        self.folder(folder) && !(show && self.shows.as_ref().is_some_and(|r| r.hides(folder)))
    }
    /// Whether every folder counts, so nothing has to be looked at one by one.
    fn everywhere(&self) -> bool {
        self.folders.is_none() && self.shows.is_none() && self.taped.is_empty()
    }
    /// A show is where its episodes are, and an episode where one of its files is.
    fn there(&self, x: &Index, i: &Item) -> bool {
        self.everywhere() || folders(x, i).iter().any(|f| self.place(is_show(i), f)) && (self.taped.is_empty() || taped::any(x, i, &self.taped))
    }
    /// Every folder it lies in that they may see, the one of the item first.
    pub fn places<'a>(&self, x: &'a Index, i: &'a Item) -> Vec<&'a str> {
        let mut l: Vec<&str> = folders(x, i).into_iter().filter(|f| self.place(is_show(i), f)).collect();
        l.sort_by_key(|f| *f != i.folder);
        l
    }
    /// The item as this person sees it: without the files and pictures of folders that are not for them.
    pub fn cut<'a>(&self, x: &Index, i: &'a Item) -> Cow<'a, Item> {
        let show = is_show(i);
        if self.everywhere() || !self.nothing && self.taped.is_empty() && x.shelf.folders.iter().all(|f| self.place(show, &f.id)) {
            return Cow::Borrowed(i);
        }
        let mut i = i.clone();
        let own = i.folder.clone();
        i.files.retain(|f| taped::shown(if f.folder.is_empty() { &own } else { &f.folder }, f, &self.taped));
        if !is_bunch(&i)
            && let Some(f) = folders(x, &i).into_iter().find(|f| self.place(show, f)).map(String::from)
        {
            let first = std::mem::replace(&mut i.folder, f);
            i.files.retain(|f| self.place(show, if f.folder.is_empty() { &first } else { &f.folder }));
        }
        i.facts.pictures.retain(|p| self.picture(x, show, &p.at));
        // When the first one came that they may see.
        i.added = i.files.iter().map(|f| f.added).filter(|a| *a > 0).min().unwrap_or(i.added);
        Cow::Owned(i)
    }
    /// A picture that lies in a folder belongs to that folder, the innermost when one lies in another.
    pub fn picture(&self, x: &Index, show: bool, at: &str) -> bool {
        // "in:" is one inside a song.
        let Some(at) = at.strip_prefix("file:").or_else(|| at.strip_prefix("in:")) else { return !self.nothing };
        let at = Path::new(at);
        let of = x.shelf.folders.iter().filter(|f| at.starts_with(&f.path)).max_by_key(|f| f.path.len());
        !self.nothing && of.is_none_or(|f| self.place(show, &f.id))
    }
    pub fn sees(&self, x: &Index, i: &Item) -> bool {
        if self.nothing || self.only.as_ref().is_some_and(|o| !o.contains(&i.id)) {
            return false;
        }
        if is_bunch(i) {
            // One film or song of it is enough.
            return members(x, i).any(|m| self.sees(x, m));
        }
        self.there(x, i) && (self.age.is_none() || self.age(x.age(i)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_of_people() {
        for w in ["0", "7", "4294967296"] {
            let id = person_id(w);
            assert_eq!((id.len(), person_of(&id).as_deref(), person_of(w).as_deref()), (32, Some(w), Some(w)));
            let hyphens = format!("{}-{}-{}-{}-{}", &id[..8], &id[8..12], &id[12..16], &id[16..20], &id[20..]).to_uppercase();
            assert_eq!(person_of(&hyphens).as_deref(), Some(w));
        }
        for bad in ["", "x", "00000000000000000000000000000000", "../0", "1ec7a5000000400000000000000000zz"] {
            assert_eq!(person_of(bad), None, "{bad}");
        }
    }
}
