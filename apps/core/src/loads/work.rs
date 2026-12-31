//! What the queue does, one thing after the other: moving, taking away, asking Home, fetching.

use super::fetch::{self, Cut, Part};
use super::item::One;
use super::rules::{self, fits, is_over};
use super::{LoadAsk, LoadNet, LoadOf, LoadState, Loads, line, there};
use crate::jellyfin::MediaServer;
use crate::records::{Json, number};
use crate::{Cancel, Episode, Problem, ProblemKind};
use std::collections::BTreeSet;
use std::fs;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The one that comes now.
pub(super) struct Now {
    pub id: String,
    pub have: u64,
    /// When it began, and with how much.
    from: (Instant, u64),
}
impl Now {
    pub fn left(&self, bytes: u64) -> Option<u32> {
        let (ms, came) = (self.from.0.elapsed().as_millis() as u64, self.have.saturating_sub(self.from.1));
        (ms > 2000 && came > 0 && bytes > 0).then(|| (bytes.saturating_sub(self.have) as u128 * ms as u128 / came as u128 / 1000).min(u32::MAX as u128) as u32)
    }
}

/// So often Home is asked how far it is.
const LOOK: Duration = Duration::from_secs(10);
/// A list of episodes is new enough for so long.
const LIST: Duration = Duration::from_secs(3600);
/// A file that changes again and again is not fetched for ever, nor are pictures that nobody has.
const CHANGES: u32 = 5;
const PAGES: u32 = 4;

/// So long after it did not work, longer every time.
fn pause(tries: u32) -> Duration {
    Duration::from_secs((5 << tries.min(7)).min(600))
}
fn sooner(a: Option<Duration>, b: Duration) -> Option<Duration> {
    Some(a.map_or(b, |a| a.min(b)))
}

impl Loads {
    /// Does what can be done now, and says when it is worth another look; none: when something outside changes, or a day later.
    /// It may be stopped, or killed, at any moment.
    pub fn work(&self, cancel: &Cancel) -> Option<Duration> {
        let _one = super::lock(&self.one);
        // A full card holds up only the moving.
        let mut when = self.move_on(cancel).is_err().then_some(Duration::from_secs(600));
        self.tidy();
        self.state().sweep();
        let mut had = BTreeSet::new();
        while !cancel.is_cancelled() && self.may_ask() {
            if !self.tell(cancel) {
                when = sooner(when, Duration::from_secs(600));
            }
            self.follow_on(cancel);
            if self.look(cancel) {
                when = sooner(when, LOOK);
            }
            let Some(id) = self.next(&mut had) else { break };
            self.one(&id, cancel);
            self.tidy();
        }
        let s = self.state();
        for o in s.all.values().filter(|o| o.failed.is_empty() && (o.here == 0 || !o.page)) {
            let after = o.again.map(|t| t.saturating_duration_since(Instant::now()).max(Duration::from_secs(1)));
            when = after.or((o.here > 0).then_some(Duration::from_secs(30))).map_or(when, |t| sooner(when, t));
        }
        drop(s);
        self.world.changed();
        when
    }

    fn may_ask(&self) -> bool {
        self.world.net() != LoadNet::None
    }
    /// Whether films may come now.
    pub(super) fn may_come(&self) -> bool {
        match self.world.net() {
            LoadNet::None => false,
            LoadNet::Free => true,
            LoadNet::Paid => !self.state().rules.wifi_only,
        }
    }

    /// Takes away what is over: seen, too old, or no longer among the next of a show.
    fn tidy(&self) {
        let now = self.world.now();
        let mut s = self.state();
        let mut over = vec![];
        for (id, o) in &s.all {
            for (who, since) in &o.who {
                let follow = s.follows.values().find(|f| f.who == *who && f.of.service == o.of.service && f.of.title == o.of.title && o.of.episode.is_some());
                if is_over(&s.rules, o, follow, *since, self.world.place(who, &o.of), now) {
                    over.push((id.clone(), Some(who.clone())));
                }
            }
            if o.who.is_empty() {
                over.push((id.clone(), None));
            }
        }
        for (id, who) in over {
            s.drop_for(&id, who.as_deref());
        }
    }

    /// Asks for the next episodes of the shows somebody follows, and lets go of those that came by themselves and are none of them any more.
    fn follow_on(&self, cancel: &Cancel) {
        let follows: Vec<_> = self.state().follows.values().cloned().collect();
        for f in follows {
            let k = format!("{}|{}|{}", f.who, f.of.service, f.of.title);
            let had = self.state().episodes.get(&k).filter(|e| e.0.elapsed() < LIST).map(|e| e.1.clone());
            let l: Vec<Episode> = match had {
                Some(l) => l,
                None => {
                    let r = match self.world.server(f.of.service, &f.who) {
                        Some(Ok(m)) => m.episodes(&f.of.title, cancel),
                        Some(Err(e)) => Err(e),
                        None => self.world.episodes(f.of.service, &f.of.title, cancel),
                    };
                    let Ok(l) = r else { continue };
                    self.state().episodes.insert(k, (Instant::now(), l.clone()));
                    l
                }
            };
            let of = |e: &Episode| rules::of_episode(&LoadOf { episode: None, ..f.of.clone() }, e);
            let first = f.of.episode.as_ref().map_or("", |e| &e.id);
            let next: Vec<LoadOf> = rules::next(&l, first, f.next as usize, |e| self.world.place(&f.who, &of(e))).into_iter().map(of).collect();
            let ids: BTreeSet<String> = next.iter().map(LoadOf::id).collect();
            if f.seen_go && !l.is_empty() {
                let mut s = self.state();
                let old: Vec<String> = s
                    .all
                    .iter()
                    .filter(|(id, o)| o.auto && o.of.service == f.of.service && o.of.title == f.of.title && o.who.contains_key(&f.who) && !ids.contains(*id))
                    .map(|x| x.0.clone())
                    .collect();
                for id in old {
                    // One they are in, or have just seen, goes by the rule for that.
                    let begun = s.all.get(&id).is_some_and(|o| self.world.place(&f.who, &o.of).is_some_and(|p| p.pos > 0 || p.done));
                    if !begun {
                        s.drop_for(&id, Some(&f.who));
                    }
                }
            }
            for o in next {
                let has = self.state().all.get(&o.id()).is_some_and(|x| x.who.contains_key(&f.who));
                if !has {
                    self.add(&LoadAsk { who: f.who.clone(), of: o, ..LoadAsk::default() }, true);
                }
            }
        }
    }

    /// Tells servers what they have to know: what is here, what nobody wants, where somebody was. False when one did not hear it.
    fn tell(&self, cancel: &Cancel) -> bool {
        let mut good = self.tell_places(cancel);
        let owed: Vec<_> = self.state().owed.clone().into_iter().collect();
        for (id, (service, who)) in owed {
            let over = match self.world.server(service, &who) {
                Some(Ok(m)) => m.load_over(&id, false, cancel).is_ok(),
                Some(Err(_)) => false,
                None => true,
            };
            good &= over;
            if over {
                let mut s = self.state();
                s.owed.remove(&id);
                s.write(&line(&format!("owed|{id}"), Json::Null));
            }
        }
        let here: Vec<_> = self.state().all.iter().filter(|(_, o)| o.here > 0 && !o.told).map(|(id, o)| (id.clone(), o.of.service, o.remote.clone(), first_of(o))).collect();
        for (id, service, remote, who) in here {
            let over = remote.is_empty()
                || match self.world.server(service, &who) {
                    Some(Ok(m)) => m.load_over(&remote, true, cancel).is_ok(),
                    Some(Err(_)) => false,
                    None => true,
                };
            good &= over;
            self.change(&id, |o| o.told |= over);
        }
        good
    }
    fn change(&self, id: &str, f: impl FnOnce(&mut One)) {
        let mut s = self.state();
        if let Some(o) = s.all.get_mut(id) {
            f(o);
            s.keep(id);
        }
    }

    /// Asks Home for what is new, and how far it is with the others. True while it makes something.
    fn look(&self, cancel: &Cancel) -> bool {
        let l: Vec<(String, One)> =
            self.state().all.iter().filter(|(_, o)| o.here == 0 && o.failed.is_empty() && o.again.is_none_or(|t| t <= Instant::now())).map(|(id, o)| (id.clone(), o.clone())).collect();
        let mut makes = false;
        let mut lists: Vec<((u16, String), Vec<crate::jellyfin::Made>)> = vec![];
        for (id, o) in l {
            // It is always the file itself, so Home has nothing to do with it.
            if o.of.song.is_some() {
                if !o.asked {
                    self.change(&id, |o| o.asked = true);
                }
                continue;
            }
            let who = first_of(&o);
            let m = match self.world.server(o.of.service, &who) {
                Some(Ok(m)) if m.is_home() => m,
                Some(Ok(_)) | None => continue,
                Some(Err(e)) => {
                    self.wait(&id, &e);
                    continue;
                }
            };
            let k = (o.of.service, who);
            let made = if !o.asked {
                m.load_ask(o.of.item(), o.size, o.sound, o.subtitle, cancel).map(Some)
            } else if o.remote.is_empty() {
                continue;
            } else {
                let known = lists.iter().find(|l| l.0 == k).map(|l| Ok(l.1.clone())).unwrap_or_else(|| m.load_list(cancel));
                known.map(|l| {
                    let one = l.iter().find(|x| x.id == o.remote).cloned();
                    lists.push((k, l));
                    one
                })
            };
            if cancel.is_cancelled() {
                return false;
            }
            match made {
                Err(e) => self.wait(&id, &e),
                // Home does not have it any more: it is asked once more.
                Ok(None) => self.change(&id, |o| (o.asked, o.making) = (false, None)),
                Ok(Some(x)) if x.state == "failed" => self.change(&id, |o| (o.failed, o.asked, o.making) = (x.words, false, None)),
                Ok(Some(x)) => {
                    let ready = x.state == "ready";
                    makes |= !ready;
                    let mut s = self.state();
                    let Some(o) = s.all.get_mut(&id) else { continue };
                    let new = !o.asked || o.remote != x.id;
                    if o.remote != x.id {
                        (o.have, o.tag) = (0, String::new());
                    }
                    (o.asked, o.remote, o.making) = (true, x.id, (!ready).then_some(if x.state == "making" { x.part.clamp(0.001, 1.) } else { 0. }));
                    o.waits = match x.waits.as_str() {
                        "busy" => "home busy",
                        "full" => "home full",
                        "away" => "away",
                        "ffmpeg" => "ffmpeg",
                        _ => "row",
                    };
                    if o.have == 0 && x.bytes > 0 {
                        o.bytes = x.bytes;
                    }
                    if ready {
                        o.waits = "";
                    }
                    if new {
                        s.keep(&id);
                    }
                }
            }
        }
        makes
    }

    /// It did not work now: again after a while, longer every time.
    fn wait(&self, id: &str, e: &Problem) {
        let mut s = self.state();
        let Some(o) = s.all.get_mut(id) else { return };
        match e.kind {
            ProblemKind::Cancelled => return,
            // Not for them, or not there, whatever is asked.
            _ if ["Error 400", "Error 403", "Error 404", "Not allowed"].contains(&e.brief.as_str()) => {
                (o.failed, o.asked) = (e.words.clone(), false);
                return s.keep(id);
            }
            ProblemKind::Login | ProblemKind::Expired => o.waits = "login",
            ProblemKind::Server => o.waits = "server",
        }
        o.again = Some(Instant::now() + pause(o.tries));
        o.tries += 1;
    }

    pub(super) fn fits_beside(&self, id: &str, o: &One) -> bool {
        let s = self.state();
        let used: u64 = s.all.iter().filter(|x| x.0 != id).map(|x| x.1.have).sum();
        fits(&s.rules, used.saturating_add(o.have), o.bytes.saturating_sub(o.have), self.world.free(&s.root(&s.place))).is_ok()
    }

    /// The next one that can go on now. `had` are those that had their turn in this round.
    fn next(&self, had: &mut BTreeSet<String>) -> Option<String> {
        if !self.may_come() {
            return None;
        }
        let mut s = self.state();
        let root = s.root(&s.place);
        if !there(&root) {
            return None;
        }
        let now = Instant::now();
        let mut l: Vec<(bool, bool, i64, String)> = s
            .all
            .iter()
            .filter(|(id, o)| (o.here == 0 && o.failed.is_empty() || o.here > 0 && !o.page) && !had.contains(*id) && !s.handed.contains_key(*id) && o.again.is_none_or(|t| t <= now))
            .map(|(id, o)| (o.here > 0, o.auto, o.turn, id.clone()))
            .collect();
        l.sort();
        let free = self.world.free(&root);
        for (here, _, _, id) in l {
            if self.world.busy(s.all[&id].of.service) {
                continue;
            }
            if here {
                had.insert(id.clone());
                return Some(id);
            }
            let used: u64 = s.all.iter().filter(|x| *x.0 != id).map(|x| x.1.have).sum();
            let rules = s.rules.clone();
            // One that Home still makes says itself what it waits for.
            let Some(o) = s.all.get_mut(&id).filter(|o| o.making.is_none()) else { continue };
            let (bytes, have) = (o.bytes.max(o.have), o.have);
            let fit = fits(&rules, used.saturating_add(have), bytes - have, free);
            o.waits = fit.err().unwrap_or("");
            if fit.is_err() {
                continue;
            }
            had.insert(id.clone());
            return Some(id);
        }
        None
    }

    /// Fetches one with all that belongs to it, as far as it comes.
    fn one(&self, id: &str, cancel: &Cancel) {
        let Some(o) = self.state().all.get(id).cloned() else { return };
        let who = first_of(&o);
        let server = match self.world.server(o.of.service, &who) {
            Some(Err(e)) => return self.wait(id, &e),
            Some(Ok(m)) => Some(m),
            None => None,
        };
        if server.as_ref().is_some_and(|m| m.is_home()) && !o.asked && o.here == 0 {
            return;
        }
        // The page first: it is small, and then a list has a picture.
        if !o.page
            && let Err(e) = self.page_of(id, &o, server.as_ref(), cancel)
        {
            return self.wait(id, &e);
        }
        if o.here == 0 && !cancel.is_cancelled() {
            self.film_of(id, &o, server.as_ref(), cancel);
        }
    }

    fn page_of(&self, id: &str, o: &One, m: Option<&Arc<MediaServer>>, cancel: &Cancel) -> Result<(), Problem> {
        let (page, key) = match m {
            Some(m) if o.of.song.is_some() => (m.load_cover(&o.of), m.load_key()),
            Some(m) => (m.load_page(&o.of, cancel)?, m.load_key()),
            None => (self.world.page(&o.of, cancel)?, Default::default()),
        };
        let root = {
            let s = self.state();
            s.root(&s.place)
        };
        let r = page.keep(&root, id, &key, cancel);
        let mut s = self.state();
        let Some(o) = s.all.get_mut(id) else {
            // Taken away meanwhile.
            let _ = fs::remove_dir_all(root.join(id));
            return Ok(());
        };
        o.pages += 1;
        match r {
            Err(Cut::Stopped) => return Err(Problem::cancelled()),
            Ok(true) => o.page = true,
            // Home makes some pictures only when they are asked for, so once more a little later.
            _ if o.pages < PAGES => o.again = (o.here > 0).then(|| Instant::now() + Duration::from_secs(30)),
            _ => o.page = true,
        }
        s.keep(id);
        Ok(())
    }

    fn film_of(&self, id: &str, o: &One, m: Option<&Arc<MediaServer>>, cancel: &Cancel) {
        let from = match m {
            Some(m) => m.load_from(o.of.item(), &o.remote, cancel),
            None => self.world.film(&o.of),
        };
        let mut from = match from {
            Ok(f) => f,
            Err(e) => return self.wait(id, &e),
        };
        let dir = {
            let mut s = self.state();
            s.now = Some(Now { id: id.into(), have: o.have, from: (Instant::now(), o.have) });
            s.root(&s.place).join(id)
        };
        let mut p = Part { have: o.have, bytes: o.bytes, tag: o.tag.clone(), end: o.end.clone() };
        let run = |from: &_, p: &mut Part| {
            let mut looked: Option<Instant> = None;
            let mut goes = |p: &Part, at: u64| {
                if looked.is_some_and(|t| t.elapsed() < Duration::from_millis(250)) {
                    return Ok(());
                }
                looked = Some(Instant::now());
                let may = self.may_come() && !self.world.busy(o.of.service);
                let mut s = self.state();
                let (rules, free) = (s.rules.clone(), self.world.free(&dir));
                let used: u64 = s.all.iter().filter(|x| x.0 != id).map(|x| x.1.have).sum();
                s.now.iter_mut().for_each(|n| n.have = at);
                let may = may && !s.handed.contains_key(id);
                let Some(o) = s.all.get_mut(id).filter(|x| !x.who.is_empty() && x.born == o.born && may) else { return Err(Cut::Stopped) };
                if let Err(w) = fits(&rules, used.saturating_add(at), p.bytes.saturating_sub(at), free) {
                    o.waits = w;
                    return Err(Cut::Full);
                }
                drop(s);
                self.world.changed();
                Ok(())
            };
            let mut told = |p: &Part| {
                let mut s = self.state();
                let Some(o) = s.all.get_mut(id).filter(|x| x.born == o.born) else { return };
                let same = o.tag == p.tag && o.bytes == p.bytes && o.end == p.end;
                (o.have, o.bytes, o.tag, o.end) = (p.have, p.bytes, p.tag.clone(), p.end.clone());
                if same { s.write(&line(&format!("have|{id}"), number(p.have))) } else { s.keep(id) }
            };
            fetch::film(from, &dir, p, cancel, &mut told, &mut goes)
        };
        let mut r = run(&from, &mut p);
        // A device of one person asks for another one: then Home goes by whose it is.
        if matches!(r, Err(Cut::No(403)))
            && !o.remote.is_empty()
            && let Some(i) = from.url.find("?userId=")
        {
            from.url.truncate(i);
            r = run(&from, &mut p);
        }
        let r = r.and_then(|_| if fetch::finish(&dir, &p).map_err(|_| Cut::Disk)? { Ok(()) } else { Err(Cut::Changed) });
        self.after(id, r, p, &dir, o);
    }

    /// `had` is how it was before.
    fn after(&self, id: &str, r: Result<(), Cut>, p: Part, dir: &std::path::Path, had: &One) {
        let now = self.world.now().max(1);
        let mut s = self.state();
        s.now = None;
        let came = had.have;
        let Some(o) = s.all.get_mut(id).filter(|o| o.born == had.born) else {
            // Taken away meanwhile, and perhaps wanted again.
            let _ = fs::remove_dir_all(dir);
            s.all.get_mut(id).into_iter().for_each(|o| (o.have, o.page) = (0, false));
            return;
        };
        let later = |o: &mut One, waits| {
            // Something came, so the line is good again.
            o.tries = if p.have > came { 0 } else { o.tries };
            (o.waits, o.again) = (waits, Some(Instant::now() + pause(o.tries)));
            o.tries += 1;
        };
        let anew = |o: &mut One| {
            let _ = fs::remove_file(dir.join(fetch::PART));
            (o.have, o.tag, o.end) = (0, String::new(), String::new());
        };
        match r {
            Ok(()) => (o.here, o.have, o.bytes, o.end, o.waits, o.tries, o.again) = (now, p.bytes, p.bytes, p.end, "", 0, None),
            Err(Cut::Stopped) => {}
            Err(Cut::Full) => {
                if o.waits.is_empty() {
                    o.waits = "full";
                }
                // Somebody may make room; the app rings when it knows.
                o.again = Some(Instant::now() + Duration::from_secs(600));
            }
            Err(Cut::Line) => later(o, "server"),
            Err(Cut::Login) => later(o, "login"),
            Err(Cut::Disk) => later(o, "place"),
            Err(Cut::Changed) => {
                anew(o);
                o.asked = false;
                o.changes += 1;
                if o.changes >= CHANGES {
                    o.failed = "The file changes again and again, or it is broken where it comes from.".into();
                } else {
                    o.again = Some(Instant::now() + Duration::from_secs(5));
                }
            }
            // What Home made is thrown away after a while: it is asked again.
            Err(Cut::No(_)) if !o.remote.is_empty() && o.changes < CHANGES => {
                anew(o);
                (o.asked, o.changes) = (false, o.changes + 1);
                o.again = Some(Instant::now() + Duration::from_secs(5));
            }
            Err(Cut::No(c)) => {
                o.failed = match c {
                    403 => "Your service does not let you take this along.".into(),
                    404 | 410 => "Your service does not have this any more.".into(),
                    c => format!("Your service answered with error {c}."),
                }
            }
            Err(Cut::Never(w)) => {
                anew(o);
                o.failed = w.into();
            }
        }
        s.keep(id);
    }

    /// How many are on their way or wait, for a mark on a button.
    pub fn open_ones(&self, who: &str) -> usize {
        self.list(who).iter().filter(|l| !matches!(l.state, LoadState::Here | LoadState::Failed)).count()
    }
}

/// Who asks for it: any of those whose it is.
pub(super) fn first_of(o: &One) -> String {
    o.who.keys().next().cloned().unwrap_or_default()
}
