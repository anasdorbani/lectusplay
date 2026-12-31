//! One run: person after person, page after page. After each page it is written down how far it came.

use crate::ask::No;
use crate::home::{Collection, Hand, Home};
use crate::keep::{Act, Entry, Kept, Left, Listed, Mark};
use crate::pen::{Pen, now};
use crate::server::{Server, Step};
use crate::theirs::*;
use crate::{Choice, Count, Moving, Plan};
use lectusplay_core::say::{map, number, text};
use lectusplay_core::{Json, sid};
use lectusplay_library::know::Sort;
use lectusplay_library::{Folder, FolderKind, Item};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, hash_map::RandomState};
use std::hash::BuildHasher;

/// Sentences that are kept; a server with a thousand problems has one.
const PROBLEMS: usize = 50;

fn own(e: impl std::fmt::Display) -> No {
    No::Own(format!("LectusPlay could not keep what came: {e}"))
}

/// All pages of a list.
pub(crate) fn all<T>(mut ask: impl FnMut(u64) -> Result<Page<T>, No>) -> Result<Vec<T>, No> {
    let (mut o, mut at) = (vec![], Some(0));
    while let Some(x) = at {
        let p = ask(x)?;
        o.extend(p.items);
        at = p.next.filter(|n| *n > x);
    }
    Ok(o)
}

/// Whose each playlist is, by the number of the person. One that everybody may see is in the lists of all of them, and only its owner and the admins may delete it.
pub(crate) fn owned(server: &dyn Server, people: &[Person]) -> Result<BTreeMap<String, Vec<Bunch>>, No> {
    let mut seen: BTreeMap<String, Vec<(usize, Bunch)>> = BTreeMap::new();
    for (i, p) in people.iter().enumerate().filter(|x| !x.1.seen_only) {
        for b in all(|at| server.playlists(&p.id, at))? {
            seen.entry(b.id.clone()).or_default().push((i, b));
        }
    }
    let mut o: BTreeMap<String, Vec<Bunch>> = BTreeMap::new();
    for l in seen.into_values() {
        let whose = l.iter().find(|(i, b)| b.own && !people[*i].admin).or_else(|| l.iter().find(|(i, _)| people[*i].admin)).or(l.first());
        if let Some((i, b)) = whose {
            o.entry(people[*i].id.clone()).or_default().push(b.clone());
        }
    }
    Ok(o)
}

/// The folder of Home that is this library: the same path, or the only one whose path ends the same way. Only the last word of it, such as "films", is enough to propose it, but not to be `sure`.
pub(crate) fn folder_of(s: &Shelves, ours: &[Folder], sure: bool) -> Option<String> {
    let parts = |p: &str| p.replace('\\', "/").trim_end_matches('/').to_lowercase().split('/').map(String::from).collect::<Vec<_>>();
    let mut best: Vec<(usize, &str)> = vec![];
    for f in ours {
        let a = parts(&f.path);
        for p in &s.paths {
            let b = parts(p);
            let n = if a == b { usize::MAX } else { a.iter().rev().zip(b.iter().rev()).take_while(|(x, y)| x == y && !x.is_empty()).count() };
            let fits = s.kind.is_none_or(|k| k == f.kind || f.kind == FolderKind::Mixed || k == FolderKind::Mixed);
            if n > sure as usize && fits {
                best.push((n, &f.id));
            }
        }
    }
    let most = best.iter().map(|x| x.0).max()?;
    let mut l: Vec<&str> = best.into_iter().filter(|x| x.0 == most).map(|x| x.1).collect();
    l.dedup();
    if let [one] = l[..] { Some(one.into()) } else { None }
}

pub(crate) struct Run<'a> {
    pub m: &'a Moving,
    pub server: &'a dyn Server,
    pub home: &'a dyn Home,
    pub pen: Pen<'a>,
    pub kept: Kept,
    pub mark: Mark,
    pub shows: HashMap<String, Wanted>,
}

impl Run<'_> {
    fn trouble(&mut self, w: String) {
        if self.mark.problems.len() < PROBLEMS && !self.mark.problems.contains(&w) {
            self.mark.problems.push(w);
        }
    }
    /// Writes down how far it is, and says so.
    fn save(&mut self) -> Result<(), No> {
        self.kept.base.mark = Some(self.mark.clone());
        self.kept.save().map_err(own)?;
        self.m.tell(|s| {
            s.people = self.mark.counts.clone();
            s.collections = self.mark.collections;
            s.problems = self.mark.problems.clone();
        });
        if self.m.is_stopped() { Err(No::Stopped) } else { Ok(()) }
    }

    pub fn go(&mut self) -> Result<(), No> {
        let kind = self.server.kind().name();
        self.m.tell(|s| s.words = format!("Reading who is on {kind}"));
        let people = self.server.people(false)?;
        let plan = self.mark.plan.clone();
        if self.mark.counts.is_empty() {
            self.mark.counts = plan
                .people
                .iter()
                .filter(|x| !matches!(x.1, Choice::Leave))
                .map(|(id, _)| Count {
                    id: id.clone(),
                    name: people.iter().find(|p| p.id == *id).map(|p| p.name.clone()).or_else(|| self.kept.base.names.get(id).cloned()).unwrap_or_default(),
                    ..Count::default()
                })
                .collect();
        }
        for i in 0..self.mark.counts.len() {
            self.person(i, &plan, &people)?;
        }
        self.save()?;
        self.m.tell(|s| s.words = format!("Reading the shows of {kind}"));
        for t in all(|at| self.server.shows(at))? {
            self.shows.insert(t.id, t.wanted);
        }
        let lists = if plan.lists { owned(self.server, &people)? } else { BTreeMap::new() };
        while let Some(c) = self.mark.counts.get(self.mark.person).cloned() {
            if !c.who.is_empty() {
                self.things(&c, &plan, &people, &lists)?;
            }
            self.mark.counts[self.mark.person].share = 1.;
            (self.mark.person, self.mark.step, self.mark.at, self.mark.back) = (self.mark.person + 1, 0, 0, None);
            self.save()?;
        }
        if plan.collections && self.mark.step == 0 {
            self.m.tell(|s| s.words = "Collections".into());
            self.collections()?;
            (self.mark.step, self.mark.at) = (1, 0);
            self.save()?;
        }
        if plan.hand {
            self.m.tell(|s| s.words = "What was changed by hand".into());
            self.by_hand()?;
        }
        self.kept.base.mark = None;
        self.kept.base.last = now();
        self.kept.tidy().map_err(own)
    }

    // ---------------------------------------------------------------- people

    /// Who somebody is in LectusPlay. `who` stays "" for whom nothing can be brought.
    fn person(&mut self, i: usize, plan: &Plan, people: &[Person]) -> Result<(), No> {
        let c = self.mark.counts[i].clone();
        let kind = self.server.kind().name();
        let Some(p) = people.iter().find(|p| p.id == c.id) else {
            // Plex names only those who are in the history.
            self.trouble(format!("{} is no longer on {kind}, so nothing was brought for them.", if c.name.is_empty() { "Somebody" } else { &c.name }));
            return Ok(());
        };
        let there = |who: &str, home: &dyn Home| home.have(&format!("person|{who}")).map(|x| x.1 != Json::Null);
        let known = self.kept.base.people.get(&c.id).cloned().filter(|w| there(w, self.home) != Some(false));
        let (who, new) = match plan.people.get(&c.id) {
            Some(Choice::Is { who }) => {
                // The first person has no record as long as nobody changed anything.
                if there(who, self.home).unwrap_or(who == "0") {
                    (who.clone(), None)
                } else {
                    self.trouble(format!("The person chosen for {} is no longer in LectusPlay, so nothing was brought for them.", if c.name.is_empty() { "somebody" } else { &c.name }));
                    return Ok(());
                }
            }
            Some(Choice::New { name, face, color, kids }) => (known.unwrap_or_else(|| self.number()), Some((name.clone(), face.clone(), color.clone(), *kids))),
            _ => return Ok(()),
        };
        self.kept.base.people.insert(c.id.clone(), who.clone());
        self.kept.base.names.insert(c.id.clone(), p.name.clone());
        // First who it is, then the person: a run that ends between the two does not make somebody twice.
        self.kept.save().map_err(own)?;
        let mut l = vec![];
        let (key, limit) = (format!("person|{who}"), format!("limit|{who}"));
        if let Some((name, face, color, kids)) = new.filter(|_| self.home.have(&key).is_none()) {
            let name = [name.trim(), &p.name].into_iter().find(|x| !x.is_empty()).unwrap_or("Somebody").to_string();
            let mut v = BTreeMap::from([("admin".to_string(), Json::Bool(false)), ("kids".into(), Json::Bool(kids)), ("name".into(), text(&name))]);
            for (k, x) in [("face", face), ("color", color)] {
                if !x.is_empty() {
                    v.insert(k.into(), text(&x));
                }
            }
            l.push(crate::Record { k: key, t: now(), v: Json::Map(v) });
        }
        if plan.limits && p.limits.any() && self.home.have(&limit).is_none() {
            let v = self.limits(p, plan)?;
            l.push(crate::Record { k: limit, t: now(), v });
        }
        if !l.is_empty() {
            self.home.put(&l).map_err(own)?;
        }
        self.mark.counts[i].who = who;
        Ok(())
    }
    /// 1 to 2,147,483,647, one that nobody has.
    fn number(&self) -> String {
        loop {
            let n = (RandomState::new().hash_one(now()) % 2_147_483_647 + 1).to_string();
            if self.home.have(&format!("person|{n}")).is_none() && !self.kept.base.people.values().any(|w| *w == n) {
                return n;
            }
        }
    }
    fn limits(&mut self, p: &Person, plan: &Plan) -> Result<Json, No> {
        let mut o = BTreeMap::new();
        if let Some(a) = p.limits.age {
            o.insert("age".to_string(), number(a));
        }
        if p.limits.known_only {
            o.insert("unrated".into(), Json::Bool(false));
        }
        if let Some(may) = &p.limits.folders {
            let ours = self.pen.index.shelf.folders.clone();
            let mut ids = vec![];
            for f in self.server.folders()?.iter().filter(|f| may.contains(&f.id) || !f.other.is_empty() && may.contains(&f.other)) {
                match plan.folders.get(&f.id).cloned().or_else(|| folder_of(f, &ours, true)) {
                    Some(x) => ids.push(x),
                    None => self.trouble(format!("{} may see “{}” there, but LectusPlay has no folder that is surely the same. Allow it under Limits.", p.name, f.name)),
                }
            }
            ids.sort();
            ids.dedup();
            let only = |ids: &[String]| map([("ids", Json::List(ids.iter().map(|x| text(x)).collect())), ("mode", text("only"))]);
            // The folders of Home are the groups of its films and of its shows (docs/library.md).
            let s = self.home.sid();
            o.insert("groups".into(), Json::Map(BTreeMap::from([(format!("{s}:1"), only(&ids)), (format!("{s}:2"), only(&ids))])));
        }
        if p.limits.more {
            self.trouble(format!("{} also has hours or tags as limits there. Set them again under Limits.", p.name));
        }
        Ok(Json::Map(o))
    }

    // ---------------------------------------------------------------- what they saw

    fn things(&mut self, c: &Count, plan: &Plan, people: &[Person], lists: &BTreeMap<String, Vec<Bunch>>) -> Result<(), No> {
        let Some(p) = people.iter().find(|p| p.id == c.id) else { return Ok(()) };
        let kind = self.server.kind().name();
        if !self.server.there(&c.id)? {
            self.trouble(format!("{} was removed from {kind} meanwhile.", c.name));
            return Ok(());
        }
        let wanted = |s: &&Step| match s {
            Step::Seen | Step::Places | Step::All | Step::History => plan.seen,
            Step::Loved | Step::Channels => plan.hearts,
            Step::Rated => plan.stars,
            Step::Lists => plan.lists,
        };
        let steps: Vec<Step> = self.server.steps(p).iter().filter(wanted).copied().collect();
        while let Some(step) = steps.get(self.mark.step).copied() {
            self.m.tell(|s| s.words = c.name.clone());
            if step == Step::Lists {
                self.playlists(c, lists.get(&c.id).map_or(&[], Vec::as_slice))?;
            } else {
                // The history of Plex names a title once for every time, so it is read from its beginning again.
                if step == Step::History {
                    (self.mark.at, self.mark.counts[self.mark.person].seen) = (0, 0);
                }
                let mut at = Some(self.mark.at);
                while let Some(x) = at {
                    let page = match self.server.page(step, &c.id, x) {
                        Err(No::Gone) => {
                            self.trouble(format!("{} was removed from {kind} meanwhile.", c.name));
                            return Ok(());
                        }
                        r => r?,
                    };
                    if page.bad > 0 {
                        self.trouble(format!("{kind} has a problem of its own with {} of the titles of {}, so they were left out.", page.bad, c.name));
                    }
                    self.mark.back = Some((x, self.mark.counts[self.mark.person].clone()));
                    self.take(step, c, page.items, plan)?;
                    at = page.next.filter(|n| *n > x);
                    self.mark.at = at.unwrap_or(0);
                    let share = (self.mark.step as f32 + page.share) / steps.len() as f32;
                    self.mark.counts[self.mark.person].share = share.min(1.);
                    self.save()?;
                }
            }
            (self.mark.step, self.mark.at, self.mark.back) = (self.mark.step + 1, 0, None);
            self.save()?;
        }
        if plan.seen && plan.hearts {
            // What was not here last time and is not even there any more.
            let run = self.kept.base.run;
            let old: Vec<String> = self.kept.left.iter().filter(|(_, l)| l.person == c.id && l.run < run).map(|x| x.0.clone()).collect();
            old.iter().for_each(|k| self.kept.found(k));
        }
        Ok(())
    }

    fn sizes(&self, l: &mut [Theirs]) -> Result<(), No> {
        let ids: Vec<&str> = l.iter().filter(|t| self.pen.index.wants_size(&t.wanted)).map(|t| t.id.as_str()).collect();
        if ids.is_empty() {
            return Ok(());
        }
        let sizes: HashMap<String, u64> = self.server.sizes(&ids)?.into_iter().collect();
        for t in l {
            if let Some(s) = sizes.get(&t.id) {
                t.wanted.size = *s;
            }
        }
        Ok(())
    }
    /// The show of an episode with its year and numbers.
    fn with_show(&self, t: &mut Theirs) {
        if let Some(s) = self.shows.get(&t.show_id).filter(|_| t.wanted.what == What::Episode) {
            t.wanted.show = Some(Box::new(s.clone()));
        }
    }

    fn take(&mut self, step: Step, c: &Count, mut l: Vec<Theirs>, plan: &Plan) -> Result<(), No> {
        self.sizes(&mut l)?;
        let (mut records, mut stars, run, n) = (vec![], vec![], self.kept.base.run, self.mark.person);
        for mut t in l {
            self.with_show(&mut t);
            let when = [t.when, t.added, 1].into_iter().find(|x| *x > 0).unwrap_or(1);
            if plan.stars
                && let Some(s) = t.stars
                && let Ok(l) = self.pen.spots(&t.wanted, &t.show_id)
            {
                stars.extend(l.iter().map(|p| crate::Stars { who: c.who.clone(), title: crate::pen::whole(&p.place), stars: s, t: when }));
            }
            let act = match step {
                Step::Loved | Step::Channels if t.loved || step == Step::Channels => Act::Loved { when: [t.added, 1].into_iter().find(|x| *x > 0).unwrap_or(1) },
                Step::Seen | Step::Places | Step::All | Step::History if t.done || t.pos > 0 => Act::Seen { pos: t.pos, len: t.len, done: t.done, when },
                _ => continue,
            };
            let loved = matches!(act, Act::Loved { .. });
            let key = format!("{}|{}|{}", c.id, if loved { "l" } else { "s" }, t.id);
            match self.pen.records(&c.who, act, &t.wanted, &t.show_id) {
                Ok(l) => {
                    self.kept.found(&key);
                    records.extend(l);
                    let c = &mut self.mark.counts[n];
                    // Something seen that was begun again is in both lists of Jellyfin.
                    match step {
                        Step::Loved | Step::Channels => c.hearts += 1,
                        Step::Places => c.places += 1,
                        Step::All if t.pos > 0 => {
                            c.places += 1;
                            c.seen += t.done as usize;
                        }
                        _ => c.seen += 1,
                    }
                }
                Err(why) => {
                    self.kept.leave(key, Left { person: c.id.clone(), act, wanted: t.wanted, show_id: t.show_id, why, run });
                }
            }
        }
        self.mark.counts[n].left = self.kept.left.values().filter(|l| l.person == c.id && l.run == run).count();
        self.pen.put(records).map_err(own)?;
        if !stars.is_empty() {
            self.home.stars(&stars).map_err(own)?;
        }
        Ok(())
    }

    // ---------------------------------------------------------------- lists

    fn filled(&mut self, person: &str, b: &Bunch, l: Vec<Theirs>) -> Result<Listed, No> {
        let mut l = l;
        self.sizes(&mut l)?;
        let mut print = format!("{}\n{}", b.name, b.about);
        let mut entries = vec![];
        for mut t in l {
            print += &format!("\n{}", t.id);
            self.with_show(&mut t);
            self.pen.entries(t.wanted, t.show_id, &mut entries);
        }
        Ok(Listed { person: person.into(), name: b.name.clone(), about: b.about.clone(), when: b.when, theirs: sid(&print), entries, ..Listed::default() })
    }

    fn playlists(&mut self, c: &Count, lists: &[Bunch]) -> Result<(), No> {
        while let Some(b) = lists.get(self.mark.at as usize) {
            match all(|at| self.server.in_playlist(&c.id, &b.id, at)) {
                Ok(l) => {
                    let mut new = self.filled(&c.id, b, l)?;
                    let key = format!("play|{}", b.id);
                    let over = self.pen.play(&c.who, &self.id_of(&b.id), self.kept.lists.get(&key), &mut new).map_err(own)?;
                    if over > 0 {
                        self.trouble(format!("The playlist “{}” of {} is too long: its last {over} titles were left out.", b.name, c.name));
                    }
                    let n = self.mark.person;
                    self.mark.counts[n].lists += new.entries.iter().any(|e| matches!(e, Entry::Here(..))) as usize;
                    self.kept.list(&key, new);
                }
                Err(No::Gone | No::Broken(_)) => self.trouble(format!("The playlist “{}” of {} could not be read.", b.name, c.name)),
                Err(e) => return Err(e),
            }
            self.mark.at += 1;
            self.save()?;
        }
        Ok(())
    }
    /// The same playlist has the same number in every run.
    fn id_of(&self, theirs: &str) -> String {
        list_id(&self.kept.base.server, theirs)
    }

    fn collections(&mut self) -> Result<(), No> {
        let lists = all(|at| self.server.collections(at))?;
        while let Some(b) = lists.get(self.mark.at as usize) {
            match all(|at| self.server.in_collection(&b.id, at)) {
                Ok(l) => {
                    let mut new = self.filled("", b, l)?;
                    let key = format!("set|{}", b.id);
                    let old = self.kept.lists.get(&key).cloned();
                    let picture = if old.is_none() && b.picture { self.server.picture(&b.id, false).ok() } else { None };
                    match collect(self.home, &self.pen, &b.set, old.as_ref(), &mut new, picture) {
                        Ok(there) => self.mark.collections += there as usize,
                        Err(e) => self.trouble(format!("The collection “{}” could not be kept: {e}", b.name)),
                    }
                    self.kept.list(&key, new);
                }
                Err(No::Gone | No::Broken(_)) => self.trouble(format!("The collection “{}” could not be read.", b.name)),
                Err(e) => return Err(e),
            }
            self.mark.at += 1;
            self.save()?;
        }
        Ok(())
    }

    /// Only fields that nobody filled in here by hand.
    fn by_hand(&mut self) -> Result<(), No> {
        let mut at = Some(self.mark.at);
        while let Some(x) = at {
            let mut page = self.server.changed(x)?;
            let mut l: Vec<Theirs> = page.items.iter_mut().map(|c| std::mem::take(&mut c.title)).collect();
            self.sizes(&mut l)?;
            for (t, mut c) in l.into_iter().zip(page.items) {
                let Ok(s) = self.pen.spots(&t.wanted, "") else { continue };
                let Some(i) = s.first().and_then(|s| self.pen.index.shelf.find(&s.item)).cloned() else { continue };
                let had = serde_json::to_value(&i.layers.hand).unwrap_or(Value::Null);
                c.change.retain(|k, _| had.get(k).is_none());
                let picture = if c.picture && i.layers.hand.pictures.is_empty() { self.server.picture(&t.id, false).ok() } else { None };
                if (!c.change.is_empty() || picture.is_some())
                    && let Err(e) = self.home.hand(&Hand { id: i.id.clone(), change: c.change, picture })
                {
                    self.trouble(format!("The changes to “{}” could not be kept: {e}", i.name()));
                }
            }
            at = page.next.filter(|n| *n > x);
            self.mark.at = at.unwrap_or(0);
            self.save()?;
        }
        Ok(())
    }
}

/// 16 hex.
pub(crate) fn list_id(server: &str, theirs: &str) -> String {
    sid(&format!("{server}\n{theirs}"))
}

/// Brings a collection; whether it is here. One that the library made by itself from the same set, or that has the same name and titles, is the same one.
/// What somebody changed or removed here since stays as it is.
pub(crate) fn collect(home: &dyn Home, pen: &Pen, set: &str, old: Option<&Listed>, l: &mut Listed, picture: Option<Vec<u8>>) -> Result<bool, String> {
    // The library only takes films and shows, and nothing at all when there is something else among them.
    let fits = |id: &str| pen.index.shelf.find(id).is_some_and(|i| matches!(i.sort, Sort::Movie | Sort::Show | Sort::Video));
    let members: Vec<String> = l.entries.iter().filter_map(|e| if let Entry::Here(_, id) = e { Some(id.clone()).filter(|x| fits(x)) } else { None }).collect();
    if let Some(o) = old {
        (l.brought, l.ours) = (o.brought.clone(), o.ours.clone());
    }
    if members.is_empty() {
        return Ok(false);
    }
    let print = |name: &str, m: &[String]| {
        let mut m = m.to_vec();
        m.sort();
        m.dedup();
        sid(&format!("{name}\n{}", m.join("\n")))
    };
    let now = print(&l.name, &members);
    let new = Collection { id: None, name: l.name.clone(), members, about: l.about.clone(), picture };
    if !l.ours.is_empty() {
        let Some(i) = pen.index.shelf.find(&l.ours) else { return Ok(false) };
        if print(i.name(), &i.members) == l.brought && l.brought != now {
            l.ours = home.collect(&Collection { id: Some(l.ours.clone()), ..new })?;
            l.brought = now;
        }
        return Ok(true);
    }
    let of_set = |i: &Item| !set.is_empty() && i.members.first().and_then(|m| pen.index.shelf.find(m)).and_then(|m| m.facts.collection.as_ref()).is_some_and(|c| c.1 == set);
    let same = pen.index.shelf.items.iter().filter(|i| i.sort == Sort::Collection).find(|i| of_set(i) || print(i.name(), &i.members) == now);
    match same {
        // What the library made by itself is not ours to change: `brought` stays empty.
        Some(i) => l.ours = i.id.clone(),
        None => {
            l.ours = home.collect(&new)?;
            l.brought = now;
        }
    }
    Ok(true)
}
