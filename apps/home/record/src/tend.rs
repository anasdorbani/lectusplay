//! Keeps channels and guides new, and makes the plan from them.

use crate::feed::World;
use crate::guide::Want;
use crate::plan::{self, Ask, Planned, Will};
use crate::recorder::{All, DAY, MINUTE, Shown, random};
use crate::source::{Source, held};
use crate::types::*;
use crate::{same, words};
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::Ordering::SeqCst;
use std::time::{Duration, Instant};

const GUIDE_AGE: Duration = Duration::from_secs(6 * 3600);

impl All {
    pub(crate) fn look_at_services(&self) {
        let now = self.home.services();
        let said = self.home.channels();
        let had = held(&self.sources).clone();
        let new: Vec<Arc<Source>> = now.iter().filter_map(|s| had.iter().find(|x| x.is(s)).cloned().or_else(|| Source::new(s, &self.dir).map(Arc::new))).collect();
        let others = new.iter().filter(|s| s.say(&said)).count();
        *held(&self.sources) = new;
        if others > 0 {
            held(&self.shown).old = true;
        }
    }

    /// What the guides have of what is wanted now; read again only when it has to be.
    pub(crate) fn show(&self, want: &Want, now: i64) {
        {
            let s = held(&self.shown);
            if !s.old && s.want.covers(want) {
                return;
            }
        }
        let l = held(&self.sources).clone();
        let mut new = Shown { want: want.clone(), ..Shown::default() };
        for s in l {
            let f = s.read(want, now - 15 * DAY);
            new.airings.extend(f.airings);
            new.spans.extend(f.spans.into_iter().map(|(c, x)| ((s.sid.clone(), c), x)));
        }
        *held(&self.shown) = new;
    }

    /// The thread that keeps channels and guides new.
    pub(crate) fn tend(&self) {
        let mut tried: HashMap<String, Instant> = HashMap::new();
        let mut asked: HashMap<(String, String), Instant> = HashMap::new();
        while !self.over.load(SeqCst) {
            let force = self.guides_now.swap(false, SeqCst);
            let busy = { !held(&self.state).rules.is_empty() || !held(&self.tapes).is_empty() };
            let mut news = false;
            let l = held(&self.sources).clone();
            for s in l.into_iter().filter(|_| busy || force) {
                let day = Duration::from_secs(86_400);
                let fresh = s.list_age().is_none_or(|a| a > day);
                let ready = |k: String, d: u64, tried: &mut HashMap<String, Instant>| {
                    let ok = force || tried.get(&k).is_none_or(|t| t.elapsed() > Duration::from_secs(d));
                    if ok {
                        tried.insert(k, Instant::now());
                    }
                    ok
                };
                if (fresh || force) && !ready(format!("list {}", s.sid), 60, &mut tried) {
                    continue;
                }
                if s.load(if force { Duration::from_secs(5) } else { day }, &self.cancel).is_err() {
                    continue;
                }
                news |= fresh;
                if (force || s.guide_age().is_none_or(|a| a > GUIDE_AGE)) && ready(format!("guide {}", s.sid), 1800, &mut tried) {
                    news |= s.fetch_guide(&self.cancel).is_ok();
                }
            }
            for (sid, channel) in self.near() {
                let k = (sid, channel);
                if asked.get(&k).is_none_or(|t| t.elapsed() > Duration::from_secs(120))
                    && let Some(s) = self.source(&k.0).filter(|s| s.known())
                {
                    news |= s.look_near(&k.1, &self.cancel);
                    asked.insert(k, Instant::now());
                }
            }
            if news {
                held(&self.shown).old = true;
                self.dirty.store(true, SeqCst);
                self.poke();
            }
            let until = Instant::now() + Duration::from_secs(20);
            while Instant::now() < until && !self.over.load(SeqCst) && !self.guides_now.load(SeqCst) && !self.tend_now.swap(false, SeqCst) {
                std::thread::sleep(Duration::from_millis(100));
            }
        }
    }

    /// Channels of which a service is asked by itself: where something begins or ends in a moment, as programmes move until the last one; and those that the guide does not have.
    pub(crate) fn near(&self) -> Vec<(String, String)> {
        let now = self.now();
        let soon = held(&self.plan)
            .iter()
            .filter(|p| p.will == Will::Record && !p.past && p.from > now && p.from < now + 10 * MINUTE)
            .map(|p| (p.airing.sid.clone(), p.airing.channel.clone()))
            .collect::<Vec<_>>();
        let s = held(&self.state);
        let ends = s.recordings.values().filter(|r| r.state == State::Now && !r.past && r.airing.stop - now < 4 * MINUTE && r.airing.stop > now - MINUTE);
        let ends: Vec<_> = ends.map(|r| (r.airing.sid.clone(), r.airing.channel.clone())).collect();
        let rules: Vec<_> = s.rules.iter().filter(|r| r.kind != Kind::Time).map(|r| (r.airing.sid.clone(), r.airing.channel.clone())).collect();
        drop(s);
        let shown = held(&self.shown);
        let unknown = rules.into_iter().filter(|k| shown.spans.get(k).is_none_or(|x| x.1 < now + 2 * 60 * MINUTE));
        let mut l: Vec<_> = soon.into_iter().chain(ends).chain(unknown).collect();
        l.sort();
        l.dedup();
        l
    }

    // ---- the plan

    /// The programme at this time, with all that the guide says about it.
    pub fn find(&self, a: &Airing) -> Option<Airing> {
        let mut want = held(&self.shown).want.clone();
        want.add(a);
        self.show(&want, self.now());
        let s = held(&self.shown);
        s.airings.iter().filter(|b| b.sid == a.sid && b.channel == a.channel && (b.start - a.start).abs() < 5 * MINUTE && same::series(a, b)).min_by_key(|b| (b.start - a.start).abs()).cloned()
    }

    pub fn replan(&self) {
        let _one = held(&self.planning);
        let now = self.now();
        let (rules, recordings, wishes, set) = {
            let s = held(&self.state);
            (s.rules.clone(), s.recordings.values().cloned().collect::<Vec<_>>(), s.wishes.clone(), s.set.clone())
        };
        let mut want = Want::default();
        rules.iter().filter(|r| r.kind != Kind::Time).for_each(|r| want.add(&r.airing));
        recordings.iter().filter(|r| r.state == State::Now).for_each(|r| want.add(&r.airing));
        self.show(&want, now);
        let (airings, spans) = {
            let s = held(&self.shown);
            (s.airings.clone(), s.spans.clone())
        };
        let zone = words::zone(&set.zone);
        let l = plan::plan(&Ask {
            now,
            rules: &rules,
            airings: &airings,
            recordings: &recordings,
            wishes: &wishes,
            screens: &|sid| self.screens(&set, sid),
            archive: &|sid, c| self.archive(sid, c),
            covers: &|sid, c, t| spans.get(&(sid.to_string(), c.to_string())).is_some_and(|x| x.0 <= t && x.1 > t),
            have: &|a| self.home.have(a),
            may: &|who, a| self.home.may_record(who) && self.may_see(who, a),
            zone: &zone,
            set: &set,
        });
        self.follow(&rules, &recordings, &airings, &l, now);
        let mut had = held(&self.plan);
        if *had != l {
            *had = l;
            drop(had);
            self.home.told(Event::Changed);
        }
    }

    /// Remembers where programmes are now, and ends rules that are over.
    pub(crate) fn follow(&self, rules: &[Rule], recordings: &[Recording], airings: &[Airing], l: &[Planned], now: i64) {
        let mut failed = vec![];
        let mut s = held(&self.state);
        for r in recordings.iter().filter(|r| r.state == State::Now && !r.past) {
            let kind = rules.iter().find(|x| x.id == r.rule).map(|x| x.kind);
            if kind == Some(Kind::Time) {
                continue;
            }
            let Some(a) = plan::moved(&r.airing, airings).filter(|a| a.stop > now && a.start < r.to && (a.start, a.stop) != (r.airing.start, r.airing.stop)) else { continue };
            // What is asked for now may have been changed meanwhile.
            let Some(mut r) = s.recordings.get(&r.id).filter(|x| x.state == State::Now).cloned() else { continue };
            let after = (r.to - r.airing.stop).max(0);
            (r.airing.start, r.airing.stop) = (a.start, a.stop);
            r.to = a.stop + after;
            if let Some(t) = held(&self.tapes).get(&r.id) {
                crate::feed::until(t, r.to);
            }
            s.keep(r);
        }
        for r in rules.iter().filter(|r| r.kind == Kind::Once || r.kind == Kind::Time && r.week == 0) {
            if let Some(p) = l.iter().find(|p| p.rule == r.id) {
                if r.kind == Kind::Once && p.airing != r.airing && p.airing.start != r.airing.start {
                    let _ = s.rule(Rule { airing: p.airing.clone(), ..r.clone() });
                }
                continue;
            }
            match s.recordings.values().find(|x| x.rule == r.id) {
                Some(x) if matches!(x.state, State::Now | State::Packing) => {}
                Some(_) => drop(s.no_rule(&r.id)),
                None if r.airing.stop > now => {}
                // Home was started a moment ago, and does not know yet whether the service keeps the past.
                None if r.airing.stop > now - DAY && self.source(&r.airing.sid).is_some_and(|s| !s.known()) => {}
                // Somebody else wanted the same.
                None if s.recordings.values().any(|x| same::series(&x.airing, &r.airing) && same::episode(&x.airing, &r.airing)) => drop(s.no_rule(&r.id)),
                None => {
                    let lost = held(&self.plan).iter().any(|p| p.rule == r.id && p.will == Will::Lost);
                    let words = if lost { "There were too many at once." } else { "Home was not running then." };
                    let x = Recording {
                        id: random(),
                        rule: r.id.clone(),
                        who: r.who.clone(),
                        airing: r.airing.clone(),
                        from: r.airing.start,
                        to: r.airing.stop,
                        state: State::Failed,
                        words: words.into(),
                        ..Recording::default()
                    };
                    failed.push(Event::Failed { id: x.id.clone(), words: words.into() });
                    s.keep(x);
                    let _ = s.no_rule(&r.id);
                }
            }
        }
        drop(s);
        failed.into_iter().for_each(|e| self.home.told(e));
    }
}
