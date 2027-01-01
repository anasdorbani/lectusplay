//! Changing it: each gives the records that are others now, to be put as every other change of this device.

use super::entry::{Entry, Found, Index, places, tidy, write};
use super::{Channel, ChannelRules, Group, Own, Run, Said, too_long};
use crate::records::{Json, Record, map, number, text};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// A record as it is now; None when it is removed.
#[derive(Clone, Debug, PartialEq)]
pub struct ChannelEdit {
    pub key: String,
    pub value: Option<String>,
}
fn edit(key: String, v: Json) -> ChannelEdit {
    ChannelEdit { key, value: Record::new(0, &v).v }
}

/// More than a record can hold: about 3,400 channels in one group, or moved by hand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TooMany;

/// Where a channel goes, beside another one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Spot {
    Before(u32),
    After(u32),
}

impl ChannelRules {
    fn all<'a>(&self, channels: &[Channel<'a>]) -> Index<'a> {
        Index::new(channels, channels.iter().map(|c| c.sid).collect())
    }

    /// What the household says of this channel now.
    pub fn said(&self, channels: &[Channel], which: u32) -> Said {
        self.of(channels, which).into_iter().next().map(|x| x.1).unwrap_or_default()
    }
    /// All records of one channel, the one that counts first.
    fn of(&self, channels: &[Channel], which: u32) -> Vec<(Entry, Said)> {
        let sid = channels[which as usize].sid;
        let Some(l) = self.said.get(sid) else { return vec![] };
        let found = Index::new(channels, HashSet::from([sid])).find(l.iter().map(|x| (sid, x.0)));
        let of = |f: Found| found.iter().zip(l).filter(move |x| *x.0 == f).map(|x| x.1.clone());
        of(Found::At(which)).chain(of(Found::Late(which))).collect()
    }
    /// Another name, guide or time for everybody. What is None is as the service says.
    pub fn say(&self, channels: &[Channel], which: u32, said: &Said) -> Vec<ChannelEdit> {
        let c = &channels[which as usize];
        let had = self.of(channels, which);
        let key = |e: &Entry| format!("chan|{}|{}", c.sid, e.text());
        let mut m = BTreeMap::new();
        for (k, v) in [("name", said.name.as_deref().map(|n| crate::java::clip(crate::java::trim(n), 200)).filter(|n| !n.is_empty())), ("guide", said.guide.as_deref())] {
            m.extend(v.map(|v| (k.to_string(), text(v))));
        }
        m.extend([("shift", said.shift), ("gain", said.gain.filter(|n| *n != 0)), ("past", said.past.filter(|n| *n != 0))].into_iter().filter_map(|(k, n)| Some((k.to_string(), number(n?)))));
        let mut l: Vec<ChannelEdit> = had.iter().skip(1).map(|x| edit(key(&x.0), Json::Null)).collect();
        let first = had.first().map_or_else(|| places(c), |x| x.0);
        if !m.is_empty() || !had.is_empty() {
            l.push(edit(key(&first), if m.is_empty() { Json::Null } else { Json::Map(m) }));
        }
        l
    }
    /// The guide of a whole service, moved by minutes.
    pub fn say_shift(&self, sid: &str, minutes: i32) -> Vec<ChannelEdit> {
        vec![edit(format!("chan|{sid}"), if minutes == 0 { Json::Null } else { map([("shift", number(minutes))]) })]
    }

    /// Hides these channels, or brings them back.
    pub fn hide(&self, channels: &[Channel], groups: &[Group], which: &[u32], yes: bool) -> Vec<ChannelEdit> {
        let ix = self.all(channels);
        let hidden = self.hidden_groups(groups);
        let whole: HashSet<(&str, &str)> = hidden.iter().map(|g| &groups[*g as usize]).map(|g| (g.sid, g.id)).collect();
        let mut was = self.out(channels, groups, &hidden, &ix);
        let which: BTreeSet<u32> = which.iter().copied().collect();
        which.iter().for_each(|i| was[*i as usize] = yes);
        // A name that another channel has, too, which is still shown: then only the number counts, or that one would go when this one is gone.
        let mut twins: HashSet<(&str, [u8; 7])> = HashSet::new();
        if yes {
            twins.extend(ix.all.iter().enumerate().filter(|x| !was[x.0]).filter_map(|(i, e)| Some((channels[i].sid, e.as_ref()?.name()))));
        }
        let mut add = vec![];
        for &i in &which {
            let (c, Some(e)) = (&channels[i as usize], ix.all[i as usize]) else { continue };
            if whole.contains(&(c.sid, c.group)) != yes {
                add.push((c.sid, !yes as usize, if twins.contains(&(c.sid, e.name())) { e.only_number() } else { e }));
            }
        }
        self.parts(&ix, |i, _| which.contains(&i), add)
    }
    /// The records of single channels without those that `drop` names, by channel and by list (0 hidden, 1 shown), and with these.
    fn parts(&self, ix: &Index, drop: impl Fn(u32, usize) -> bool, add: Vec<(&str, usize, Entry)>) -> Vec<ChannelEdit> {
        let mut parts: BTreeMap<(&str, char), [BTreeSet<Entry>; 2]> = BTreeMap::new();
        let mut touched: BTreeSet<(&str, char)> = BTreeSet::new();
        for (sid, two) in &self.hidden {
            for (n, l) in two.iter().enumerate() {
                for (f, e) in ix.find(l.iter().map(|e| (sid.as_str(), *e))).iter().zip(l) {
                    let at = (sid.as_str(), e.part());
                    if matches!(f, Found::At(i) | Found::Late(i) if drop(*i, n)) {
                        touched.insert(at);
                    } else {
                        parts.entry(at).or_default()[n].insert(*e);
                    }
                }
            }
        }
        for (sid, n, e) in add {
            touched.insert((sid, e.part()));
            parts.entry((sid, e.part())).or_default()[n].insert(e);
        }
        let out = touched.into_iter().map(|at| {
            let mut m = BTreeMap::new();
            for (k, l) in ["hide", "show"].iter().zip(parts.get(&at).into_iter().flatten()) {
                if !l.is_empty() {
                    m.insert(k.to_string(), Json::Text(l.iter().map(Entry::text).collect()));
                }
            }
            edit(format!("hide|{}|{}|{}", self.who, at.0, at.1), if m.is_empty() { Json::Null } else { Json::Map(m) })
        });
        out.collect()
    }

    /// Hides whole categories with all that will ever be in them, or brings them back. A channel in them that was hidden by itself stays so.
    pub fn hide_groups(&self, channels: &[Channel], groups: &[Group], which: &[u32], yes: bool) -> Vec<ChannelEdit> {
        let mut l = vec![];
        let sids: BTreeSet<&str> = which.iter().map(|g| groups[*g as usize].sid).collect();
        for sid in sids {
            let mine: Vec<&Group> = which.iter().map(|g| &groups[*g as usize]).filter(|g| g.sid == sid).collect();
            let named: HashSet<String> = mine.iter().map(|g| tidy(g.name)).collect();
            let mut now: Vec<(String, String)> = self.groups.get(sid).cloned().unwrap_or_default();
            now.retain(|x| !mine.iter().any(|g| g.id == x.0) && !named.contains(&tidy(&x.1)));
            if yes {
                now.extend(mine.iter().map(|g| (g.id.to_string(), g.name.to_string())));
            }
            now.sort();
            let v = Json::List(now.iter().map(|x| Json::List(vec![text(&x.0), text(&x.1)])).collect());
            l.push(edit(format!("hide|{}|{sid}|groups", self.who), if now.is_empty() { Json::Null } else { map([("groups", v)]) }));
        }
        // What was still shown of them no longer is.
        let of: HashSet<(&str, &str)> = which.iter().map(|g| &groups[*g as usize]).map(|g| (g.sid, g.id)).collect();
        let inside = |i: u32| of.contains(&(channels[i as usize].sid, channels[i as usize].group));
        l.extend(self.parts(&self.all(channels), |i, n| n == 1 && inside(i), vec![]));
        l
    }

    /// Makes or changes a group: its name, and its channels in their order. What is in it but not shown now stays in it. `id` is 16 hex, made once.
    pub fn put_group(&self, channels: &[Channel], groups: &[Group], id: &str, name: &str, members: &[u32]) -> Result<ChannelEdit, TooMany> {
        let ix = self.all(channels);
        let old = self.own.iter().find(|g| g.id == id);
        let of = |i: u32| ix.all[i as usize].map(|e| (channels[i as usize].sid.to_string(), e));
        let mut had = HashSet::new();
        let mut new: Vec<(Option<u32>, (String, Entry))> = members.iter().filter(|i| had.insert(**i)).filter_map(|i| Some((Some(*i), of(*i)?))).collect();
        if let Some(g) = old {
            let out = self.out(channels, groups, &self.hidden_groups(groups), &ix);
            // Behind the one it stood behind.
            let mut last: Option<(String, Entry)> = None;
            for (f, x) in ix.find(g.items.iter().map(|x| (x.0.as_str(), x.1))).iter().zip(&g.items) {
                let now = match f {
                    Found::At(i) if out[*i as usize] || channels[*i as usize].limited => !had.contains(i),
                    Found::At(i) => {
                        // The same channel, maybe with another entry by now.
                        if had.contains(i) {
                            last = of(*i);
                        }
                        false
                    }
                    Found::Late(_) => false,
                    Found::No => true,
                };
                if now {
                    let at = last.as_ref().map_or(0, |l| new.iter().position(|n| n.1 == *l).map_or(new.len(), |p| p + 1));
                    new.insert(at, (None, x.clone()));
                    last = Some(x.clone());
                }
            }
        }
        let at = old.map_or_else(|| self.own.iter().map(|g| g.at + 1).max().unwrap_or(0), |g| g.at);
        self.group(&Own { id: id.into(), name: name.into(), at, items: new.into_iter().map(|x| x.1).collect() })
    }
    fn group(&self, g: &Own) -> Result<ChannelEdit, TooMany> {
        let mut of = vec![];
        let items = write(&mut of, &g.items.iter().map(Some).collect::<Vec<_>>()).ok_or(TooMany)?;
        let v = map([("at", number(g.at)), ("items", Json::Text(items)), ("name", text(crate::java::clip(crate::java::trim(&g.name), 200))), ("of", Json::List(of.iter().map(|s| text(s)).collect()))]);
        fits(edit(format!("group|{}|{}", self.who, g.id), v))
    }
    pub fn remove_group(&self, id: &str) -> ChannelEdit {
        edit(format!("group|{}|{id}", self.who), Json::Null)
    }
    /// The groups in this order.
    pub fn order_groups(&self, ids: &[&str]) -> Vec<ChannelEdit> {
        let at: HashMap<&str, i64> = ids.iter().enumerate().map(|(i, id)| (*id, i as i64)).collect();
        let new = |g: &Own| at.get(g.id.as_str()).copied().unwrap_or(ids.len() as i64);
        self.own.iter().filter(|g| new(g) != g.at).filter_map(|g| self.group(&Own { at: new(g), ..g.clone() }).ok()).collect()
    }

    /// Moves a channel in the order of this person.
    pub fn place(&self, channels: &[Channel], which: u32, to: Spot) -> Result<ChannelEdit, TooMany> {
        let ix = self.all(channels);
        let mut line = self.line(&ix, channels.len());
        let (Spot::Before(by) | Spot::After(by)) = to;
        if by != which {
            line.retain(|i| *i != which);
            let at = line.iter().position(|i| *i == by).map_or(line.len(), |p| p + matches!(to, Spot::After(_)) as usize);
            line.insert(at, which);
        }
        let fixed = longest(&line);
        let of = |i: u32| ix.all[i as usize].map(|e| (channels[i as usize].sid.to_string(), e));
        let mut runs: Vec<Run> = vec![];
        let (mut last, mut i) = (None, 0);
        while i < line.len() {
            if fixed[line[i] as usize] {
                last = Some(line[i]);
                i += 1;
                continue;
            }
            let from = i;
            while i < line.len() && !fixed[line[i] as usize] {
                i += 1;
            }
            runs.push(Run { after: last.and_then(of), before: line.get(i).and_then(|i| of(*i)), items: line[from..i].iter().filter_map(|i| of(*i)).collect() });
        }
        // What is not in the lists now, such as a service that is off, keeps about its place for when it comes back.
        let mut kept: Vec<Run> = vec![];
        let mut found = ix.find(self.runs.iter().flat_map(|r| r.after.iter().chain(&r.before).chain(&r.items)).map(|x| (x.0.as_str(), x.1))).into_iter();
        for r in &self.runs {
            let ends: Vec<Found> = r.after.iter().chain(&r.before).filter_map(|_| found.next()).collect();
            let lost = !ends.is_empty() && ends.iter().all(|f| *f == Found::No);
            let items: Vec<(String, Entry)> = r.items.iter().filter(|_| found.next().is_some_and(|f| f == Found::No || lost && f != Found::At(which))).cloned().collect();
            if !items.is_empty() {
                kept.push(Run { items, ..r.clone() });
            }
        }
        kept.append(&mut runs);
        let mut sids = vec![];
        let mut l = vec![];
        for r in &kept {
            let all: Vec<Option<&(String, Entry)>> = [r.after.as_ref(), r.before.as_ref()].into_iter().chain(r.items.iter().map(Some)).collect();
            l.push(Json::Text(write(&mut sids, &all).ok_or(TooMany)?));
        }
        let v = if l.is_empty() { Json::Null } else { map([("of", Json::List(sids.iter().map(|s| text(s)).collect())), ("runs", Json::List(l))]) };
        fits(edit(format!("order|{}", self.who), v))
    }

    /// The newest episode of a show first, or the oldest again.
    pub fn say_newest_first(&self, title: &str, name: &str, year: i32, yes: bool) -> Vec<ChannelEdit> {
        let key = |t: &str| format!("episodes|{}|{t}", self.who);
        if yes {
            return vec![edit(key(title), map([("first", text("new")), ("name", text(name)), ("year", number(year))]))];
        }
        let n = crate::names::same(name);
        let same = |x: &(String, i64)| !n.is_empty() && x.1 == year as i64 && crate::names::same(&x.0) == n;
        self.episodes.iter().filter(|x| x.0 == title || same(x.1)).map(|x| edit(key(x.0), Json::Null)).collect()
    }
}

fn fits(e: ChannelEdit) -> Result<ChannelEdit, TooMany> {
    if too_long(&Record { t: 0, v: e.value.clone() }) { Err(TooMany) } else { Ok(e) }
}

/// Which ones can stay where they are, so that as few as possible are moved: the longest row that only goes up.
fn longest(l: &[u32]) -> Vec<bool> {
    let (mut ends, mut from): (Vec<u32>, Vec<Option<u32>>) = (vec![], vec![None; l.len()]);
    for &x in l {
        let p = ends.partition_point(|e| *e < x);
        from[x as usize] = p.checked_sub(1).map(|p| ends[p]);
        if p == ends.len() { ends.push(x) } else { ends[p] = x }
    }
    let mut fixed = vec![false; l.len()];
    let mut at = ends.last().copied();
    while let Some(x) = at {
        fixed[x as usize] = true;
        at = from[x as usize];
    }
    fixed
}
