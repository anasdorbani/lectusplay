//! Moving over: everything of a household from Jellyfin, Emby or Plex into LectusPlay Home, for everybody at once, and again later without doubles. Nothing is changed over there.
//!
//! [`Moving`] does the whole thing and has a [`State`] to ask for; [`Home`] is what it needs from the server around it. Only one thing is asked at a time, with a rest after each answer.
//! Names, passwords and tokens stay in memory: after a new start of the program the admin signs in again, and an unfinished run goes on where it was.
//!
//! # Calls of the server
//!
//! For the admin's devices, as `/v1/library`; bodies and answers are JSON. A [`Problem`] is 400 `{"why":"<brief>","words":"<words>"}`.
//!
//! | Call | What |
//! |---|---|
//! | `POST /v1/moving/look` `{address}` | [`Moving::look`]: `{kind,address,id,name,version,code}` |
//! | `POST /v1/moving/login` `{name,password}` or `{key}` | [`Moving::sign_in`] |
//! | `POST /v1/moving/code` | [`Moving::code`]: `{code,page}`; then `GET` the same every 2 s, [`Moving::coded`]: `{done}` |
//! | `GET /v1/moving/people` | [`Moving::overview`]: who is there with a proposal who it is here, their folders, what cannot be brought |
//! | `GET /v1/moving/amounts` | [`Moving::amounts`]: hearts, playlists, collections; may take a while |
//! | `GET /v1/moving/picture/<id>` | [`Moving::picture`] of a person there |
//! | `POST /v1/moving/start` with a [`Plan`] | [`Moving::go`] on a thread of its own |
//! | `GET /v1/moving` | [`Moving::state`] |
//! | `POST /v1/moving/stop` | [`Moving::stop`] |
//! | `GET /v1/moving/left` | [`Moving::left`]: what is not here yet |
//! | `DELETE /v1/moving` | [`Moving::leave`]: forgets the login, and how the last one ended when none is on |
//!
//! [`Moving::again`] belongs behind every change of the shelf (`Event::Changed`), on a thread of its own: it brings what was missing and is here now, without the other server.
//! While a library is read for the first time the shelf changes often: once a minute is enough.
//!
//! # Records
//!
//! `person|`, `limit|`, `seen|` and `list|` are those of docs/home.md, with the time of the other server as `t`. So what is newer wins, on whichever side it is, and a second run changes nothing.
//! - Seen without a time over there: the time the file came into the library there. It is the same in every run, and never later than the truth.
//! - A heart has no time over there. It only comes where there is neither a heart nor a removed one, so one that was taken away here stays away.
//! - New here: **`play|<who>|<id>`** = `{name, items: [<title>, ...]}`, a playlist. `<id>` is 16 hex, for one that was brought the first 16 of SHA-256 of `<server id>\n<its id there>`. A `<title>` is written as the end of a `seen|`:
//!   `<sid>:1:<xid>` for a film (or a song), `<sid>:2:<xid>|<season>x<number>` for an episode. `v: null` removes it. A device keeps titles that it does not know, and shows the others.
//!   What nobody touched in LectusPlay follows the other server; what was changed on both sides is that of the later change.
//! - Limits only come for a person who has none here. Ages are rounded down to one of docs/home.md, and libraries become `groups` with `only`, for the films and for the shows of Home.
//!
//! # What was tried where
//!
//! `tests/moving.rs` has stand-ins for Jellyfin 12.4 and 10.9, Emby 4.9 and Plex. `tests/real.py` starts a real Jellyfin of its own and runs `tests/real.rs` against it, with the real library of Home;
//! done with 12.4.0 and 10.9.11. Emby and Plex were only tried with the stand-ins.
#![forbid(unsafe_code)]

mod ask;
mod door;
mod find;
mod home;
mod jellyfin;
mod keep;
mod pen;
mod plex;
mod run;
mod server;
mod theirs;

pub use door::{App, Code, Found, SignIn};
pub use find::Why;
pub use home::{Collection, Hand, Home, Part, Place, Record, Stars};
pub use keep::Act;
pub use lectusplay_core as core;
pub use lectusplay_library as library;
pub use theirs::{Kind, Limits, Person, Shelves, Wanted, What};

use ask::{No, held, problem, stopped};
use keep::{Entry, Kept, Listed, Mark};
use lectusplay_core::{Cancel, Json, Problem, ProblemKind, group_key};
use pen::Pen;
use run::{Run, all, collect, folder_of, list_id, owned};
use serde::{Deserialize, Serialize};
use server::Server;
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, TryLockError};

/// Who somebody over there is in LectusPlay.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Choice {
    Is {
        who: String,
    },
    /// In a second run this is the person who was made in the first. `face` and `color` as in design/brand/faces.json, or "".
    New {
        name: String,
        #[serde(default)]
        face: String,
        #[serde(default)]
        color: String,
        #[serde(default)]
        kids: bool,
    },
    Leave,
}

/// What comes along.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Plan {
    /// By their numbers there; who is not in it is left out.
    pub people: BTreeMap<String, Choice>,
    pub seen: bool,
    pub hearts: bool,
    pub lists: bool,
    pub collections: bool,
    pub limits: bool,
    /// Names, stories and the like that somebody changed there by hand.
    pub hand: bool,
    /// Ratings, for [`Home::stars`].
    pub stars: bool,
    /// Which folder of Home a library there is, by its number, where that was chosen by hand.
    pub folders: BTreeMap<String, String>,
}
impl Default for Plan {
    fn default() -> Self {
        Plan { people: BTreeMap::new(), seen: true, hearts: true, lists: true, collections: true, limits: true, hand: false, stars: false, folders: BTreeMap::new() }
    }
}

/// Somebody there, and who that seems to be.
#[derive(Clone, Debug, Serialize)]
pub struct Proposal {
    #[serde(flatten)]
    pub person: Person,
    pub choice: Choice,
}

/// A library there, and what Home can do with it.
#[derive(Clone, Debug, Serialize)]
pub struct Offer {
    #[serde(flatten)]
    pub library: Shelves,
    /// The folder of Home that it seems to be already. For the limits of a child it only counts when more than the last word of the path is the same, or when it is in [`Plan::folders`].
    pub have: Option<String>,
    /// Home can see all of its folders under the same path.
    pub there: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Overview {
    pub kind: Kind,
    pub name: String,
    pub people: Vec<Proposal>,
    pub folders: Vec<Offer>,
    /// In plain sentences.
    pub cannot: Vec<String>,
    /// A run that did not come to its end, to go on with.
    pub unfinished: Option<Plan>,
    /// When the last one ended, in milliseconds; 0 for never.
    pub last: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Amounts {
    pub hearts: usize,
    pub lists: usize,
    pub collections: usize,
}

/// What came for one person.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Count {
    /// Their number there.
    pub id: String,
    pub name: String,
    /// "" when nothing could be brought.
    pub who: String,
    /// Films and episodes seen, begun ones, hearts and playlists that are here now, also from an earlier run.
    pub seen: usize,
    pub places: usize,
    pub hearts: usize,
    pub lists: usize,
    /// Not here yet.
    pub left: usize,
    /// How far it is, 0 to 1.
    pub share: f32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct State {
    pub on: bool,
    /// The last run came to its end.
    pub done: bool,
    /// What it does now, for people.
    pub words: String,
    pub people: Vec<Count>,
    pub collections: usize,
    /// Why it stopped, "" when it did not.
    pub why: String,
    /// One plain sentence each.
    pub problems: Vec<String>,
}

/// A film, a show or a channel that is not here yet.
#[derive(Clone, Debug, Serialize)]
pub struct Missing {
    pub what: What,
    pub name: String,
    pub year: i32,
    pub why: Why,
    /// The same as a sentence.
    pub words: &'static str,
    /// Whose it is.
    pub whose: Vec<Whose>,
}
#[derive(Clone, Debug, Serialize)]
pub struct Whose {
    /// "" for a collection.
    pub name: String,
    pub act: Option<Act>,
    /// The playlist or the collection it is in.
    pub list: String,
    pub season: Option<i32>,
    pub number: Option<i32>,
}

pub struct Moving {
    dir: PathBuf,
    app: App,
    found: Mutex<Option<Found>>,
    code: Mutex<Option<Code>>,
    server: Mutex<Option<Arc<dyn Server>>>,
    stop: Mutex<Cancel>,
    state: Mutex<State>,
    /// Only one at a time writes the files.
    busy: Mutex<()>,
}

fn unsaved(e: impl std::fmt::Display) -> Problem {
    problem(ProblemKind::Server, format!("LectusPlay could not keep what came: {e}"), "Not saved")
}

impl Moving {
    /// `dir` is `<data>/moving`.
    pub fn new(dir: PathBuf, app: App) -> Moving {
        Moving { dir, app, found: Mutex::default(), code: Mutex::default(), server: Mutex::default(), stop: Mutex::default(), state: Mutex::default(), busy: Mutex::default() }
    }

    // ------------------------------------------------------------ signing in

    /// Finds out what somebody typed. It is what the calls after it speak to.
    pub fn look(&self, address: &str) -> Result<Found, Problem> {
        let f = door::look(address, &self.app, &Cancel::new())?;
        if held(&self.found).as_ref() != Some(&f) {
            self.leave();
        }
        *held(&self.found) = Some(f.clone());
        Ok(f)
    }
    fn at(&self) -> Result<Found, Problem> {
        held(&self.found).clone().ok_or_else(|| problem(ProblemKind::Server, "Type the address of the old server first.", "No address"))
    }
    fn signed(&self) -> Result<Arc<dyn Server>, Problem> {
        held(&self.server).clone().ok_or_else(|| problem(ProblemKind::Login, "Sign in to the old server first.", "Not signed in"))
    }
    fn came_in(&self, s: Box<dyn Server>) {
        let old = held(&self.server).replace(Arc::from(s));
        if let Some(o) = old {
            o.leave();
        }
    }
    pub fn sign_in(&self, how: &SignIn) -> Result<(), Problem> {
        self.came_in(door::sign_in(&self.at()?, &self.app, how, &Cancel::new())?);
        Ok(())
    }
    /// A code for Quick Connect of Jellyfin, or for plex.tv/link.
    pub fn code(&self) -> Result<Code, Problem> {
        let c = door::code(&self.at()?, &self.app, &Cancel::new())?;
        *held(&self.code) = Some(c.clone());
        Ok(c)
    }
    /// Whether somebody typed the code; then this is signed in. Ask every two seconds.
    pub fn coded(&self) -> Result<bool, Problem> {
        let Some(c) = held(&self.code).clone() else { return Err(problem(ProblemKind::Login, "Ask for a code first.", "No code")) };
        let Some(s) = door::coded(&self.at()?, &self.app, &c, &Cancel::new())? else { return Ok(false) };
        *held(&self.code) = None;
        self.came_in(s);
        Ok(true)
    }
    /// Stops, forgets the login, and gives a token back that was made for this.
    pub fn leave(&self) {
        self.stop();
        *held(&self.code) = None;
        let s = held(&self.server).take();
        if let Some(s) = s {
            // It waits for the run, which still has its token.
            drop(held(&self.busy));
            s.leave();
        }
        // The next one begins at the beginning.
        self.tell(|t| {
            if !t.on {
                *t = State::default();
            }
        });
    }

    // ------------------------------------------------------------ before it begins

    pub fn overview(&self, home: &dyn Home) -> Result<Overview, Problem> {
        let (s, f) = (self.signed()?, self.at()?);
        s.stop_with(Cancel::new());
        let words = |n: No| n.words(s.kind().name());
        let kept = Kept::open(&self.dir, &f.id).map_err(unsaved)?;
        let here = home.people();
        let ours = home.shelf().folders.clone();
        let people = s.people(true).map_err(words)?;
        let folders = s.folders().map_err(words)?;
        let choice = |p: &Person| {
            let before = kept.base.people.get(&p.id).filter(|w| here.iter().any(|h| h.0 == **w));
            let same: Vec<&String> = here.iter().filter(|h| !p.name.is_empty() && group_key(&h.1) == group_key(&p.name)).map(|h| &h.0).collect();
            match (before, &same[..]) {
                (Some(w), _) => Choice::Is { who: w.clone() },
                (None, [w]) => Choice::Is { who: w.to_string() },
                _ if p.off || p.films + p.episodes == 0 && p.name.is_empty() => Choice::Leave,
                _ => Choice::New { name: p.name.clone(), face: String::new(), color: String::new(), kids: p.limits.age.is_some_and(|a| a <= 12) },
            }
        };
        Ok(Overview {
            kind: f.kind,
            name: s.name().unwrap_or(f.name),
            people: people.into_iter().map(|p| Proposal { choice: choice(&p), person: p }).collect(),
            folders: folders
                .into_iter()
                .map(|l| Offer { have: folder_of(&l, &ours, false), there: !l.paths.is_empty() && l.paths.iter().all(|p| std::path::Path::new(p).is_dir()), library: l })
                .collect(),
            cannot: s.cannot().iter().map(|x| x.to_string()).collect(),
            unfinished: kept.base.mark.map(|m| m.plan),
            last: kept.base.last,
        })
    }

    /// Counted by reading the lists, so not for every look at a page.
    pub fn amounts(&self) -> Result<Amounts, Problem> {
        let s = self.signed()?;
        let words = |n: No| n.words(s.kind().name());
        let people = s.people(false).map_err(words)?;
        let mut hearts = 0;
        for p in &people {
            if s.steps(p).contains(&server::Step::Loved) {
                hearts += all(|at| s.page(server::Step::Loved, &p.id, at)).map_err(words)?.len();
            }
        }
        let lists = owned(&*s, &people).map_err(words)?.values().map(Vec::len).sum();
        Ok(Amounts { hearts, lists, collections: all(|at| s.collections(at)).map_err(words)?.len() })
    }

    /// The picture of a person there.
    pub fn picture(&self, id: &str) -> Result<Vec<u8>, Problem> {
        let s = self.signed()?;
        s.picture(id, true).map_err(|n| n.words(s.kind().name()))
    }

    // ------------------------------------------------------------ the run

    pub fn state(&self) -> State {
        held(&self.state).clone()
    }
    fn tell(&self, f: impl FnOnce(&mut State)) {
        f(&mut held(&self.state));
    }
    pub fn stop(&self) {
        held(&self.stop).cancel();
    }
    fn is_stopped(&self) -> bool {
        held(&self.stop).is_cancelled()
    }

    /// Brings everything of a plan, and comes back when that is done or stopped. With the same plan an unfinished run goes on where it was.
    pub fn go(&self, plan: &Plan, home: &dyn Home) -> Result<State, Problem> {
        let (s, f) = (self.signed()?, self.at()?);
        let _busy = match self.busy.try_lock() {
            Ok(b) => b,
            Err(TryLockError::Poisoned(e)) => e.into_inner(),
            Err(TryLockError::WouldBlock) => return Err(problem(ProblemKind::Server, "It is already on its way.", "Already on")),
        };
        let cancel = Cancel::new();
        *held(&self.stop) = cancel.clone();
        s.stop_with(cancel);
        self.tell(|t| *t = State { on: true, ..State::default() });
        let r = self.run(plan, home, &*s, &f);
        self.tell(|t| {
            (t.on, t.done, t.words) = (false, r.is_ok(), String::new());
            t.why = r.as_ref().err().map(|e| e.words.clone()).unwrap_or_default();
        });
        r.map(|_| self.state())
    }
    fn run(&self, plan: &Plan, home: &dyn Home, s: &dyn Server, f: &Found) -> Result<(), Problem> {
        let mut kept = Kept::open(&self.dir, &f.id).map_err(unsaved)?;
        (kept.base.kind, kept.base.server) = (f.kind, f.id.clone());
        let mark = match kept.base.mark.take().filter(|m| m.plan == *plan) {
            Some(mut m) => {
                if let Some((at, c)) = m.back.take()
                    && let Some(x) = m.counts.get_mut(m.person)
                {
                    (m.at, *x) = (at, c);
                }
                m
            }
            None => {
                kept.base.run += 1;
                Mark { plan: plan.clone(), ..Mark::default() }
            }
        };
        let mut r = Run { m: self, server: s, home, pen: Pen::new(home), kept, mark, shows: HashMap::new() };
        let end = r.go();
        self.tell(|t| {
            t.people = r.mark.counts.clone();
            t.collections = r.mark.collections;
            t.problems = r.mark.problems.clone();
        });
        end.map_err(|n| if self.is_stopped() { stopped() } else { n.words(s.kind().name()) })
    }

    // ------------------------------------------------------------ afterwards

    /// Looks for everything that was not here, now that the shelf is another one. Gives how many titles came. Does not need the other server.
    pub fn again(&self, home: &dyn Home) -> Result<usize, Problem> {
        // During a run the shelf is looked at anyway, and the next change comes by here again.
        let _busy = match self.busy.try_lock() {
            Ok(b) => b,
            Err(TryLockError::Poisoned(e)) => e.into_inner(),
            Err(TryLockError::WouldBlock) => return Ok(0),
        };
        let mut pen: Option<Pen> = None;
        let mut came = 0;
        for mut k in Kept::all(&self.dir) {
            let open: Vec<(String, Listed)> = k.lists.iter().filter(|(_, l)| l.entries.iter().any(|e| matches!(e, Entry::Not(..)))).map(|(a, b)| (a.clone(), b.clone())).collect();
            if k.left.is_empty() && open.is_empty() {
                continue;
            }
            let pen = pen.get_or_insert_with(|| Pen::new(home));
            let here = |who: &str| home.have(&format!("person|{who}")).is_none_or(|x| x.1 != Json::Null);
            let people: HashMap<String, String> = k.base.people.iter().filter(|x| here(x.1)).map(|(a, b)| (a.clone(), b.clone())).collect();
            let (mut records, mut keys) = (vec![], vec![]);
            for (key, l) in &k.left {
                if let Some(who) = people.get(&l.person)
                    && let Ok(r) = pen.records(who, l.act, &l.wanted, &l.show_id)
                {
                    records.extend(r);
                    keys.push(key.clone());
                }
            }
            for some in records.chunks(500) {
                pen.put(some.to_vec()).map_err(unsaved)?;
            }
            came += keys.len();
            keys.iter().for_each(|x| k.found(x));
            for (key, old) in open {
                let mut new = Listed { entries: vec![], ..old.clone() };
                for e in old.entries.iter().cloned() {
                    match e {
                        Entry::Not(w, show, _) => pen.entries(*w, show, &mut new.entries),
                        e => new.entries.push(e),
                    }
                }
                if new.entries == old.entries {
                    continue;
                }
                let theirs = key.split_once('|').map_or("", |x| x.1);
                if old.person.is_empty() {
                    collect(home, pen, "", Some(&old), &mut new, None).map_err(unsaved)?;
                } else if let Some(who) = people.get(&old.person) {
                    pen.play(who, &list_id(&k.base.server, theirs), Some(&old), &mut new).map_err(unsaved)?;
                } else {
                    continue;
                }
                k.list(&key, new);
            }
            k.tidy().map_err(unsaved)?;
        }
        Ok(came)
    }

    /// What is not here yet, a film or a show once with everybody whose it is.
    pub fn left(&self) -> Vec<Missing> {
        let mut o: BTreeMap<(String, i32, u8), Missing> = BTreeMap::new();
        let mut add = |w: &Wanted, why: Why, whose: Whose| {
            let of = w.show.as_deref().unwrap_or(w);
            let m = o.entry((group_key(&of.name), of.year, of.what as u8)).or_insert_with(|| Missing { what: of.what, name: of.name.clone(), year: of.year, why, words: why.words(), whose: vec![] });
            m.whose.push(whose);
        };
        for k in Kept::all(&self.dir) {
            let name = |p: &str| k.base.names.get(p).cloned().unwrap_or_default();
            for l in k.left.values() {
                add(&l.wanted, l.why, Whose { name: name(&l.person), act: Some(l.act), list: String::new(), season: l.wanted.season, number: l.wanted.number });
            }
            for l in k.lists.values() {
                for e in &l.entries {
                    if let Entry::Not(w, _, why) = e {
                        add(w, *why, Whose { name: name(&l.person), act: None, list: l.name.clone(), season: w.season, number: w.number });
                    }
                }
            }
        }
        o.into_values().collect()
    }
}
