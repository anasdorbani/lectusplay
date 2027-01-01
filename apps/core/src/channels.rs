//! Live TV as a household and a person want it: other names, guides and hours of channels for everybody; hidden channels, own groups and an own order for one person.
//! The records and every rule are in docs/home.md, "Live TV"; `tests/channels.json` has examples that the Java of the TV app reads too.

mod edit;
mod entry;
mod suggest;

pub use edit::{ChannelEdit, Spot, TooMany};
pub use entry::channel_entry;
pub use suggest::{GuideName, suggest_guides};

use crate::records::{Json, Record};
use crate::{Category, Kind, List};
use entry::{Entry, Found, Index, entries, pairs, tidy};
use std::collections::{BTreeMap, HashMap, HashSet};

/// A channel of a service, as its list has it. Each number of a service comes once.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Channel<'a> {
    /// The name of the service on every device.
    pub sid: &'a str,
    /// What the service calls it.
    pub id: &'a str,
    /// Its name and quality as the list of this app has them.
    pub name: &'a str,
    pub quality: u8,
    /// Its name in the guide, in small letters, or "".
    pub guide: &'a str,
    /// The id of its category, or "".
    pub group: &'a str,
    /// The admin does not let this person see it. It takes part, so that a rule never goes to another channel in its place, but it comes out nowhere.
    pub limited: bool,
}

/// A category of channels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Group<'a> {
    pub sid: &'a str,
    pub id: &'a str,
    pub name: &'a str,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct OwnGroup {
    pub id: String,
    pub name: String,
    pub channels: Vec<u32>,
}

/// What comes of it. Numbers are places in the list of channels that was given.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    /// Channels that are shown, in the order of this person.
    pub order: Vec<u32>,
    /// Channels that this person hid, to bring them back.
    pub hidden: Vec<u32>,
    /// Categories that this person hid, as places in the list of groups.
    pub groups: Vec<u32>,
    /// Groups of this person, only with channels that are shown.
    pub own: Vec<OwnGroup>,
    pub names: HashMap<u32, String>,
    /// Guides chosen by hand; "" for none.
    pub guides: HashMap<u32, String>,
    /// Minutes that the guide is moved, where it is; more is later.
    pub shifts: HashMap<u32, i32>,
    /// Decibels, and minutes of earlier programmes, where they are not 0.
    pub gains: HashMap<u32, i32>,
    pub pasts: HashMap<u32, i32>,
}

/// What the household says of one channel. None as the service says.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Said {
    pub name: Option<String>,
    pub guide: Option<String>,
    pub shift: Option<i32>,
    /// Louder than it comes, in decibels; less is quieter.
    pub gain: Option<i32>,
    /// Minutes after the guide that earlier programmes begin in what the service keeps.
    pub past: Option<i32>,
}

/// The records about channels, read once: those of the household, and those of one person.
#[derive(Clone, Debug, Default)]
pub struct ChannelRules {
    who: String,
    /// By service and channel, in the order of their keys.
    said: BTreeMap<String, Vec<(Entry, Said)>>,
    shifts: HashMap<String, i32>,
    /// By service: hidden ones, and those that are shown though their category is hidden.
    hidden: BTreeMap<String, [Vec<Entry>; 2]>,
    /// By service: id and name of each hidden category.
    groups: BTreeMap<String, Vec<(String, String)>>,
    own: Vec<Own>,
    runs: Vec<Run>,
    episodes: BTreeMap<String, (String, i64)>,
}

#[derive(Clone, Debug, Default)]
struct Own {
    id: String,
    name: String,
    at: i64,
    items: Vec<(String, Entry)>,
}

/// Channels that were moved: behind the first one, or before the second one when the first is gone.
#[derive(Clone, Debug, Default, PartialEq)]
struct Run {
    after: Option<(String, Entry)>,
    before: Option<(String, Entry)>,
    items: Vec<(String, Entry)>,
}

/// The most that a guide can be moved.
const DAY: i64 = 24 * 60;
/// How much louder or quieter a channel can be, and how far what the service keeps can be from its guide.
const GAIN: i64 = 12;
const PAST: i64 = 120;

impl ChannelRules {
    /// Whether a record belongs here; everything else may be left out before.
    pub fn takes(key: &str) -> bool {
        matches!(key.split('|').next(), Some("chan" | "hide" | "group" | "order" | "episodes"))
    }

    /// `records`: key and value of each one that is not removed. `who` may be "" for only what counts for everybody.
    pub fn new<'a>(who: &str, records: impl IntoIterator<Item = (&'a str, &'a str)>) -> ChannelRules {
        let mut r = ChannelRules { who: who.into(), ..Default::default() };
        let mut l: Vec<(&str, &str)> = records.into_iter().filter(|x| Self::takes(x.0)).collect();
        l.sort_unstable();
        for (k, v) in l {
            let Some(v) = Json::read(v) else { continue };
            let p: Vec<&str> = k.splitn(4, '|').collect();
            match p[..] {
                ["chan", sid] => drop(shift(&v).map(|n| r.shifts.insert(sid.into(), n))),
                ["chan", sid, e] => {
                    if let Some(e) = Entry::read(e) {
                        r.said.entry(sid.into()).or_default().push((e, said(&v)));
                    }
                }
                [kind, w, ..] if w != who || who.is_empty() || kind == "chan" => {}
                ["hide", _, sid, "groups"] => {
                    let two = |g: &Json| {
                        if let Json::List(g) = g
                            && let [Json::Text(id), Json::Text(name), ..] = &g[..]
                        {
                            Some((id.clone(), name.clone()))
                        } else {
                            None
                        }
                    };
                    r.groups.entry(sid.into()).or_default().extend(v.list("groups").iter().filter_map(two));
                }
                ["hide", _, sid, _] => {
                    let to = r.hidden.entry(sid.into()).or_default();
                    to[0].extend(entries(v.str("hide")));
                    to[1].extend(entries(v.str("show")));
                }
                ["group", _, id] => r.own.push(Own { id: id.into(), name: v.str("name").into(), at: v.int("at").unwrap_or(0), items: pairs(&v, v.str("items")).into_iter().flatten().collect() }),
                ["order", _] => {
                    for x in v.list("runs") {
                        if let Json::Text(t) = x
                            && let [after, before, items @ ..] = &pairs(&v, t)[..]
                        {
                            r.runs.push(Run { after: after.clone(), before: before.clone(), items: items.iter().flatten().cloned().collect() });
                        }
                    }
                }
                ["episodes", _, _, ..] if v.str("first") == "new" => {
                    r.episodes.insert(k[p[0].len() + p[1].len() + 2..].into(), (v.str("name").into(), v.int("year").unwrap_or(0)));
                }
                _ => {}
            }
        }
        r.own.sort_by(|a, b| (a.at, &a.id).cmp(&(b.at, &b.id)));
        r
    }

    /// Whether this person wants the newest episode of a show first. `title` is `<sid>:2:<xid>`; its name and year find it with another number.
    pub fn newest_first(&self, title: &str, name: &str, year: i32) -> bool {
        let n = crate::names::same(name);
        self.episodes.contains_key(title) || !n.is_empty() && self.episodes.values().any(|x| x.1 == year as i64 && crate::names::same(&x.0) == n)
    }

    /// Puts all of it on a list of channels, which is in the order that the person chose for all lists (by number or name).
    pub fn see(&self, channels: &[Channel], groups: &[Group]) -> Seen {
        let ix = Index::new(channels, self.sids());
        let mut s = Seen::default();
        for (sid, said) in &self.said {
            let found = ix.find(said.iter().map(|x| (sid.as_str(), x.0)));
            for (f, (_, x)) in found.iter().zip(said) {
                let Found::At(i) = *f else { continue };
                s.names.extend(x.name.clone().map(|n| (i, n)));
                s.guides.extend(x.guide.clone().map(|g| (i, g)));
                s.shifts.extend(x.shift.map(|n| (i, n)));
                s.gains.extend(x.gain.filter(|n| *n != 0).map(|n| (i, n)));
                s.pasts.extend(x.past.filter(|n| *n != 0).map(|n| (i, n)));
            }
        }
        if !self.shifts.is_empty() {
            for (i, c) in channels.iter().enumerate() {
                if let Some(n) = self.shifts.get(c.sid) {
                    s.shifts.entry(i as u32).or_insert(*n);
                }
            }
        }
        s.shifts.retain(|_, n| *n != 0);

        s.groups = self.hidden_groups(groups);
        let out = self.out(channels, groups, &s.groups, &ix);
        for i in self.line(&ix, channels.len()) {
            if channels[i as usize].limited {
            } else if out[i as usize] {
                s.hidden.push(i);
            } else {
                s.order.push(i);
            }
        }
        for g in &self.own {
            let found = ix.find(g.items.iter().map(|x| (x.0.as_str(), x.1)));
            let l = found.iter().filter_map(Found::at).filter(|i| !out[*i as usize] && !channels[*i as usize].limited).collect();
            s.own.push(OwnGroup { id: g.id.clone(), name: g.name.clone(), channels: l });
        }
        s
    }

    /// Only these services need to be looked through.
    fn sids(&self) -> HashSet<&str> {
        let more = self.own.iter().flat_map(|g| &g.items).chain(self.runs.iter().flat_map(|r| r.after.iter().chain(&r.before).chain(&r.items)));
        self.said.keys().chain(self.hidden.keys()).map(String::as_str).chain(more.map(|x| x.0.as_str())).collect()
    }

    /// Each hidden category goes to the one with its name and number, else its name, else its number.
    fn hidden_groups(&self, groups: &[Group]) -> Vec<u32> {
        let mut l = vec![];
        for (sid, hidden) in &self.groups {
            let here: Vec<(u32, &Group, String)> = groups.iter().enumerate().filter(|g| g.1.sid == sid).map(|(i, g)| (i as u32, g, tidy(g.name))).collect();
            for (id, name) in hidden {
                let name = tidy(name);
                let named = || here.iter().filter(|g| g.2 == name);
                l.extend(named().find(|g| g.1.id == id).or_else(|| named().next()).or_else(|| here.iter().find(|g| g.1.id == id)).map(|g| g.0));
            }
        }
        l.sort_unstable();
        l.dedup();
        l
    }

    /// Which channels this person hid.
    fn out(&self, channels: &[Channel], groups: &[Group], hidden: &[u32], ix: &Index) -> Vec<bool> {
        let whole: HashSet<(&str, &str)> = hidden.iter().map(|g| &groups[*g as usize]).map(|g| (g.sid, g.id)).collect();
        let mut out: Vec<bool> = channels.iter().map(|c| !whole.is_empty() && whole.contains(&(c.sid, c.group))).collect();
        for (sid, two) in &self.hidden {
            for (l, to) in [(&two[1], false), (&two[0], true)] {
                ix.find(l.iter().map(|e| (sid.as_str(), *e))).iter().filter_map(Found::at).for_each(|i| out[i as usize] = to);
            }
        }
        out
    }

    /// All channels in the order of this person, also what is hidden.
    fn line(&self, ix: &Index, n: usize) -> Vec<u32> {
        if self.runs.is_empty() {
            return (0..n as u32).collect();
        }
        let all: Vec<&(String, Entry)> = self.runs.iter().flat_map(|r| r.after.iter().chain(&r.before).chain(&r.items)).collect();
        let mut found = ix.find(all.iter().map(|x| (x.0.as_str(), x.1))).into_iter();
        let mut next = |x: bool| if x { found.next().and_then(|f| f.at()) } else { None };
        // A chain: place n is its begin, and its end.
        let begin = n as u32;
        let mut after: Vec<u32> = (1..=n as u32).chain([0]).collect();
        let mut before: Vec<u32> = [begin].into_iter().chain(0..n as u32).collect();
        if n == 0 {
            return vec![];
        }
        for r in &self.runs {
            let (a, b) = (next(r.after.is_some()), next(r.before.is_some()));
            let items: Vec<Option<u32>> = r.items.iter().map(|_| next(true)).collect();
            let mut at = match (a, b, &r.after, &r.before) {
                (Some(a), ..) => a,
                (_, Some(b), ..) => before[b as usize],
                (_, _, None, _) => begin,
                _ => continue,
            };
            for i in items.into_iter().flatten() {
                if i != at {
                    let (p, q) = (before[i as usize], after[i as usize]);
                    (after[p as usize], before[q as usize]) = (q, p);
                    let q = after[at as usize];
                    (after[at as usize], before[i as usize], after[i as usize], before[q as usize]) = (i, at, q, i);
                }
                at = i;
            }
        }
        let mut l = Vec::with_capacity(n);
        let mut i = after[begin as usize];
        while i != begin {
            l.push(i);
            i = after[i as usize];
        }
        l
    }
}

fn shift(v: &Json) -> Option<i32> {
    v.int("shift").filter(|n| n.abs() <= DAY).map(|n| n as i32)
}

fn said(v: &Json) -> Said {
    let some = |k: &str| if let Some(Json::Text(t)) = v.get(k) { Some(crate::java::trim(t).to_string()) } else { None };
    let within = |k: &str, most: i64| v.int(k).filter(|n| n.abs() <= most).map(|n| n as i32);
    Said { name: some("name").filter(|n| !n.is_empty()), guide: some("guide"), shift: shift(v), gain: within("gain", GAIN), past: within("past", PAST) }
}

/// The channels of a list, each number once, and its categories. In the order of the list.
pub fn channels_of<'a>(sid: &'a str, l: &'a List) -> (Vec<Channel<'a>>, Vec<Group<'a>>) {
    let mut had = HashSet::new();
    let live = l.rows.iter().filter(|r| r.kind == Kind::Live && had.insert(l.str(r.xid)));
    let c = live.map(|r| Channel { sid, id: l.str(r.xid), name: l.str(r.name), quality: r.quality, guide: l.word(r.epg).unwrap_or(""), group: l.word(r.cat).unwrap_or(""), limited: false });
    let g = |c: &'a Category| Group { sid, id: &c.id, name: &c.name };
    (c.collect(), l.cats.iter().filter(|c| c.kind == Kind::Live).map(g).collect())
}

/// Whether this text is too long for a record, which every device refuses.
fn too_long(r: &Record) -> bool {
    r.v.as_ref().is_some_and(|v| v.len() > 60_000)
}

#[cfg(test)]
mod tests {
    use super::entry::places;
    use super::*;

    #[test]
    fn a_list_of_a_service() {
        let l = crate::read_lists(
            1,
            Kind::Live,
            &br#"[{"category_id":"1","category_name":"Sports"}]"#[..],
            &br#"[{"stream_id":7,"name":"UK: REGATTA HD","category_id":"1","epg_channel_id":"Regatta.UK"},{"stream_id":7,"name":"UK: REGATTA HD","category_id":"1"},{"stream_id":8,"name":"Harbour"}]"#
                [..],
        );
        let (c, g) = channels_of("aa", &l);
        assert_eq!((c.len(), g), (2, vec![Group { sid: "aa", id: "1", name: "Sports" }]));
        assert_eq!((c[0].id, c[0].name, c[0].quality, c[0].guide, c[0].group, c[1].group), ("7", "REGATTA", 2, "regatta.uk", "1", ""), "{c:?}");
    }

    /// A chain that is torn or tied into a knot by strange records would never end.
    #[test]
    fn any_records() {
        let ids: Vec<String> = (0..6).map(|i| i.to_string()).collect();
        let c: Vec<Channel> = ids.iter().map(|i| Channel { sid: "aa", id: i, name: "Same", ..Default::default() }).collect();
        let e = |i: usize| format!("A{}", places(&c[i]).text());
        let mut n = 7u32;
        let mut dice = |m: u32| {
            n = n.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (n >> 16) % m
        };
        for _ in 0..2000 {
            let runs: Vec<String> = (0..dice(4)).map(|_| (0..dice(7)).map(|_| if dice(5) == 0 { ".".repeat(17) } else { e(dice(6) as usize) }).collect()).collect();
            let v = format!(r#"{{"of":["aa"],"runs":{runs:?}}}"#);
            let s = ChannelRules::new("5", [("order|5", v.as_str())]).see(&c, &[]);
            let mut l = s.order.clone();
            l.sort_unstable();
            assert_eq!(l, [0, 1, 2, 3, 4, 5], "{v}");
        }
        for v in [
            "",
            "null",
            "[]",
            "{}",
            r#"{"of":5,"runs":[5,"x","é"]}"#,
            r#"{"of":[5],"runs":["AAAAAAAAAAAAAAAAA"]}"#,
            r#"{"hide":"ééé","show":7}"#,
            r#"{"groups":[5,[],["1"],[1,2]]}"#,
            r#"{"shift":"x","name":5}"#,
            r#"{"shift":99999999999}"#,
        ] {
            for k in [
                "order|5",
                "order",
                "order|",
                "hide|5|aa|a",
                "hide|5|aa|groups",
                "hide|5",
                "group|5|x",
                "group|5",
                "chan",
                "chan|aa",
                "chan|aa|x",
                "chan|aa|AAAAAAAAAAAAAAAA",
                "episodes|5",
                "episodes|5|",
                "",
                "|||",
            ] {
                assert_eq!(ChannelRules::new("5", [(k, v)]).see(&c, &[]).order.len(), 6, "{k} {v}");
            }
        }
    }
}
