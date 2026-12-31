//! Who is asked outside, and in which order. One thread asks the places that answer at once. What needs Wikimedia, which without a contact answers only about ten questions
//! a minute, goes to another one: many titles with one question, first what can be shown at once, then names, then titles that have to be searched for, and faces at the end.
//! How far each title is stands in the index, so a new start goes on where it was.

use crate::{Library, Sort, State, lock, merge, now, work};
use lectusplay_know::{Know, Lane, set_lane};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::Ordering::SeqCst;
use std::time::{Duration, Instant};

/// So many titles go into one question.
const MANY: usize = 50;
const FIRST: usize = 12;
/// The last level has questions for single titles too: what was done is kept after so many.
const FEW: usize = 10;
/// See `Know::level`.
const WHOLE: u8 = 3;

/// What the slow thread remembers between two pieces of work.
#[derive(Default)]
struct Left {
    /// Titles that have to be searched for one by one.
    hard: HashSet<String>,
    /// How often a title failed: it goes last then, so that one strange title holds up nobody.
    tries: HashMap<String, u32>,
    /// How many titles have no picture yet, and since when it is so many.
    bare: (usize, Option<Instant>),
}

/// A title that can be brought further: its id, sort, place and number.
type Half = (String, Sort, String, String);

impl Library {
    fn may_ask(&self) -> bool {
        !self.over.load(SeqCst) && self.settings().outside
    }
    /// Seconds, but not when Home ends.
    fn wait(&self, seconds: u64) {
        for _ in 0..seconds {
            if self.over.load(SeqCst) {
                return;
            }
            std::thread::sleep(if self.quick { Duration::from_millis(5) } else { Duration::from_secs(1) });
        }
    }

    /// There may be something to ask. With the lock, so that nobody misses it between looking and resting.
    pub(crate) fn news(&self) {
        self.handed.store(3, SeqCst);
        drop(lock(&self.work_lock));
        self.work.notify_all();
    }
    /// Until there are news for this lane, or five seconds.
    fn rest_until(&self, lane: u8) {
        let l = lock(&self.work_lock);
        if self.handed.fetch_and(!lane, SeqCst) & lane == 0 && !self.over.load(SeqCst) {
            let _ = self.work.wait_timeout(l, Duration::from_secs(5));
        }
    }

    /// Tells how far it is. `lane`: 1 for the quick one, 2 for the slow one.
    fn asking(&self, lane: u8, on: bool) {
        let was = if on { self.lanes.fetch_or(lane, SeqCst) | lane } else { self.lanes.fetch_and(!lane, SeqCst) & !lane };
        if was == 0 {
            if lock(&self.does)[1].is_some() {
                self.doing(1, None);
            }
            return;
        }
        let of = lock(&self.known).items.values().filter(|k| matches!(k.item.sort, Sort::Movie | Sort::Show) && k.item.sure >= 0.0).count();
        let done = of.saturating_sub(self.to_ask().iter().filter(|x| x.1 != Sort::Collection).count());
        let since = lock(&self.does)[1].as_ref().map_or_else(now, |s| s.since);
        let words = if self.know.is_slow() { format!("{done} of {of} looked up, slow without a key") } else { "Looking up titles".into() };
        self.doing(1, Some(State { on: true, done: done as u64, of: of as u64, since, words, ..State::default() }));
    }

    /// Asks TMDB and TVmaze, and nobody else.
    pub(crate) fn asker(self: Arc<Self>) {
        set_lane(Lane::Quick);
        let mut wait = 60;
        while !self.over.load(SeqCst) {
            let mut l = if self.may_ask() { self.to_ask() } else { vec![] };
            {
                let slow = lock(&self.slow);
                l.retain(|x| !slow.contains(&x.0));
            }
            if l.is_empty() {
                self.rest_until(1);
                continue;
            }
            // Those that go to the other thread anyway do not wait for the shows.
            if self.know.is_slow() {
                l.sort_by_key(|x| x.1 == Sort::Show);
            }
            let (mut good, mut row) = (0, 0);
            // Something newer goes first after some.
            for (id, _) in l.iter().take(MANY) {
                if !self.may_ask() || row >= 3 {
                    break;
                }
                match self.ask(id) {
                    Ok(()) => {
                        (good, row) = (good + 1, 0);
                        self.asking(1, true);
                    }
                    Err(e) if Know::is_wiki_away(&e) => {
                        lock(&self.slow).insert(id.clone());
                        good += 1;
                    }
                    // Of this one title or of the line: the others are asked still.
                    Err(_) => row += 1,
                }
            }
            self.news();
            if good == 0 || row >= 3 {
                // Nobody answers: less and less often.
                self.asking(1, false);
                self.wait(wait);
                wait = (wait * 2).min(1800);
            } else {
                wait = 60;
                if l.len() <= MANY {
                    self.asking(1, false);
                }
            }
        }
    }

    /// Asks Wikimedia.
    pub(crate) fn slow_asker(self: Arc<Self>) {
        set_lane(Lane::Behind);
        let mut left = Left::default();
        let mut wait = 60;
        while !self.over.load(SeqCst) {
            match if self.may_ask() { self.slow_turn(&mut left) } else { Ok(false) } {
                Ok(true) => wait = 60,
                Ok(false) => {
                    self.asking(2, false);
                    self.rest_until(2);
                }
                Err(()) => {
                    self.asking(2, false);
                    self.wait(wait);
                    wait = (wait * 2).min(1800);
                }
            }
        }
    }

    /// One piece of work, the most useful there is. False when there is none; an error when nobody answers.
    fn slow_turn(&self, left: &mut Left) -> Result<bool, ()> {
        let Left { hard, tries, bare } = left;
        let due = self.to_ask();
        let mut l: Vec<(String, Sort)> = {
            let mut slow = lock(&self.slow);
            slow.retain(|id| due.iter().any(|x| x.0 == *id));
            hard.retain(|id| slow.contains(id));
            // Films come here a moment later, and a question for one costs as much as for fifty.
            if self.know.is_slow() && due.iter().any(|x| x.1 == Sort::Movie && !slow.contains(&x.0)) {
                drop(slow);
                self.rest(Duration::from_millis(50));
                return Ok(true);
            }
            due.into_iter().filter(|x| slow.contains(&x.0)).collect()
        };
        let failed = |id: &str| tries.get(id).copied().unwrap_or(0);
        l.sort_by_key(|x| failed(&x.0));
        let mut half = self.half();
        half.sort_by_key(|x| failed(&x.1.0));
        let again: HashSet<String> = tries.keys().cloned().collect();
        let mut fault = |l: &[&String]| l.iter().for_each(|id| *tries.entry(id.to_string()).or_default() += 1);
        let (one, many): (Vec<_>, Vec<_>) = l.into_iter().partition(|x| x.1 == Sort::Show || hard.contains(&x.0));
        if !many.is_empty() {
            self.asking(2, true);
            // The very first are few, so that they are there within a minute.
            let begins = !lock(&self.known).items.values().any(|k| k.level > 0 && k.item.sort == Sort::Movie);
            let many = &many[..many.len().min(if begins { FIRST } else { MANY })];
            let ids: Vec<&String> = many.iter().map(|x| &x.0).collect();
            let sets: Vec<_> = many.iter().filter(|x| x.1 == Sort::Collection).filter_map(|x| self.half_of(&x.0)).map(|h| (h.1, h.2, h.3)).collect();
            let films: Vec<(&String, _)> = many.iter().filter(|x| x.1 == Sort::Movie).filter_map(|x| Some((&x.0, self.question(&x.0)?))).collect();
            let asked = self.know.raise(&sets, 1).and_then(|()| self.know.ahead(&films.iter().map(|f| f.1.clone()).collect::<Vec<_>>()));
            let Ok(ready) = asked else {
                fault(&ids);
                return Err(());
            };
            for ((id, _), ready) in films.iter().zip(ready) {
                // Somebody chose it by its number.
                if !ready && lock(&self.known).hand.chosen(id).is_none() {
                    hard.insert(id.to_string());
                }
            }
            for id in ids {
                if !hard.contains(id) && self.ask(id).is_err() {
                    hard.insert(id.clone());
                }
            }
            self.asking(2, true);
            return Ok(true);
        }
        // All count together there, so posters go before people: all of them before faces, and the first few before names. Those that never come are not waited for.
        let (here, missing) = if half.is_empty() { (0, 0) } else { self.posters() };
        if missing != bare.0 || bare.1.is_none() {
            *bare = (missing, Some(Instant::now()));
        }
        let coming = missing > 0 && bare.1.is_some_and(|t| t.elapsed() < Duration::from_secs(if self.quick { 1 } else { 150 }));
        // The names in films. Those that failed once do not hold up others.
        if !(coming && here < FIRST) && self.raise(&half, 2, MANY, |h| h.1 != Sort::Show && !again.contains(&h.0), &mut fault)? {
            return Ok(true);
        }
        if let Some((id, _)) = one.first() {
            self.asking(2, true);
            if self.ask(id).is_err() {
                fault(&[id]);
                return Err(());
            }
            lock(&self.slow).remove(id);
            self.asking(2, true);
            return Ok(true);
        }
        self.asking(2, false);
        if coming {
            self.rest(Duration::from_millis(if self.quick { 10 } else { 1000 }));
            return Ok(true);
        }
        if self.raise(&half, 2, MANY, |_| true, &mut fault)? {
            return Ok(true);
        }
        self.raise(&half, WHOLE, FEW, |_| true, &mut fault)
    }

    /// How many titles are not finished: those nobody was asked about yet, and those of which more is to come. It goes on with them after a new start, too.
    pub fn left(&self) -> usize {
        if self.settings().outside { self.to_ask().len() + self.half().len() } else { 0 }
    }
    /// How many titles have their picture from Wikimedia, and how many wait for it.
    fn posters(&self) -> (usize, usize) {
        let l: Vec<Arc<crate::Item>> = lock(&self.known).items.values().filter(|k| matches!(k.item.sort, Sort::Movie | Sort::Show)).map(|k| k.item.clone()).collect();
        let l = l.iter().filter_map(|i| crate::ahead::first_picture(i)).filter(|at| self.know.is_shared(at));
        l.fold((0, 0), |(here, not), at| if self.images.is_here(at) { (here + 1, not) } else { (here, not + 1) })
    }
    fn half_of(&self, id: &str) -> Option<Half> {
        let k = lock(&self.known);
        let k = k.items.get(id)?;
        Some((id.to_string(), k.item.sort, k.source.0.clone(), k.source.1.clone()))
    }
    /// Titles that are known, but not all of it, with their level, the newest first.
    fn half(&self) -> Vec<(u8, Half)> {
        let k = lock(&self.known);
        let mut l: Vec<_> = k.items.values().filter(|x| x.asked > 0 && x.level < WHOLE && !x.source.0.is_empty() && matches!(x.item.sort, Sort::Movie | Sort::Show | Sort::Collection)).collect();
        l.sort_by_key(|x| (-x.item.added, &x.item.id));
        l.into_iter().map(|x| (x.level, (x.item.id.clone(), x.item.sort, x.source.0.clone(), x.source.1.clone()))).collect()
    }
    /// Brings some of these to this level and shows what is new. False when none is below it.
    fn raise(&self, l: &[(u8, Half)], level: u8, most: usize, which: impl Fn(&Half) -> bool, fault: &mut impl FnMut(&[&String])) -> Result<bool, ()> {
        let l: Vec<&Half> = l.iter().filter(|x| x.0 < level && which(&x.1)).map(|x| &x.1).take(most).collect();
        if l.is_empty() {
            return Ok(false);
        }
        let ask: Vec<_> = l.iter().map(|h| (h.1, h.2.clone(), h.3.clone())).collect();
        let got = self.know.raise(&ask, level);
        if got.is_err() {
            fault(&l.iter().map(|h| &h.0).collect::<Vec<_>>());
        }
        for (id, sort, from, key) in l {
            // Also when it failed: some of it may have come. Nobody is asked here, but for what became old in this moment.
            let at = if got.is_ok() { level } else { self.know.level(*sort, from, key) };
            let Ok(f) = (if at > 0 { self.know.first(*sort, from, key) } else { continue }) else { continue };
            lock(&self.known).change(id, |k, i| {
                // Unless it is another title by now.
                if (&k.source.0, &k.source.1) == (from, key) && k.level < at {
                    let f = work::small(merge::later(&i.layers.outside, f, (k.level, at)));
                    k.level = at;
                    i.layers.outside = f.into();
                }
            });
        }
        got.map(|()| true).map_err(drop)
    }
}
