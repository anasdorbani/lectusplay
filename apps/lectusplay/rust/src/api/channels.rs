//! Live TV as the household and the person want it (docs/home.md, "Live TV"): other names, guides and hours, hidden channels, own groups, an own order.
//! `ChannelRules` of the core works it out; here it is put on what the screens ask for, and changed. The records are kept by the app, as all others.

use super::library::{Core, GroupOut, TitleOut, plain, words};
use flutter_rust_bridge::frb;
use lectusplay_core as core;
use lectusplay_core::{
    Cancel, Catalog, CatalogOptions, Channel, ChannelEdit, ChannelRules, Filter, Group, GuideName,
    Kind, Order, Said, Seen, Spot, Title,
};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// A record about channels; no value when it is removed.
pub struct RuleOut {
    pub key: String,
    pub value: Option<String>,
}
#[derive(Clone, PartialEq, Hash)]
pub struct RuleIn {
    pub key: String,
    pub value: String,
}
/// What a service is called on every device.
#[derive(Clone, PartialEq, Hash)]
pub struct SidIn {
    pub service: u16,
    pub sid: String,
}

/// A group of one's own.
pub struct OwnOut {
    pub id: String,
    pub name: String,
    pub count: u32,
}
/// What this person hid. Channels of a hidden category are not named one by one.
pub struct HiddenOut {
    pub channels: Vec<TitleOut>,
    /// `code` is `<sid>\n<id>`.
    pub groups: Vec<GroupOut>,
}
/// What the household says of a channel; None as the service says.
pub struct SaidOut {
    pub title: TitleOut,
    /// The name that the service gives it.
    pub called: String,
    pub name: Option<String>,
    pub guide: Option<String>,
    pub shift: Option<i32>,
    /// Decibels louder than it comes.
    pub gain: Option<i32>,
    /// Minutes that earlier programmes begin after the guide.
    pub past: Option<i32>,
}
/// A channel of the guide.
pub struct GuideOut {
    pub id: String,
    pub name: String,
}

/// Who watches, what the services are called, and the records that count.
#[frb(ignore)]
#[derive(Clone, Default, PartialEq)]
pub(crate) struct Wanted {
    who: String,
    by_name: bool,
    sids: Vec<SidIn>,
    records: Vec<RuleIn>,
}

/// The channels of all services with what the records make of them, also those that are not shown.
#[frb(ignore)]
pub(crate) struct Line {
    titles: Vec<Title>,
    /// The service of each title for all devices, and its category.
    of: Vec<(String, String)>,
    /// Service, id and name.
    groups: Vec<(String, String, String)>,
    limited: Vec<bool>,
    rules: ChannelRules,
    seen: Seen,
    /// The place of each key in `titles`, and of each title in the order that is shown.
    at: HashMap<String, u32>,
    turn: HashMap<u32, u32>,
}

impl Line {
    /// `now` is the catalog that is shown: what is not in it is limited, or not wanted on this device.
    fn new(w: &Wanted, all: Catalog, now: &Catalog) -> Line {
        let sid = |n: u16| {
            w.sids
                .iter()
                .find(|s| s.service == n)
                .map_or_else(|| format!("-{n}"), |s| s.sid.clone())
        };
        let order = if w.by_name {
            Order::Name
        } else {
            Order::Service
        };
        let mut at = HashMap::new();
        let mut titles = all
            .list_titles(
                &Filter {
                    kind: Kind::Live,
                    order,
                    ..Default::default()
                },
                0,
                usize::MAX,
            )
            .0;
        titles.retain(|t| {
            let n = at.len() as u32;
            let new = !at.contains_key(&t.key);
            if new {
                at.insert(t.key.clone(), n);
            }
            new
        });
        let cats = all.categories();
        let of = titles
            .iter()
            .map(|t| {
                (
                    sid(t.service),
                    t.category
                        .and_then(|c| cats.get(c as usize))
                        .map_or(String::new(), |c| c.id.clone()),
                )
            })
            .collect();
        let groups = cats
            .iter()
            .filter(|c| c.kind == Kind::Live)
            .map(|c| (sid(c.service), c.id.clone(), c.name.clone()))
            .collect();
        let limited = titles
            .iter()
            .map(|t| now.find_key(&t.key).is_none())
            .collect();
        let rules = ChannelRules::new(
            &w.who,
            w.records.iter().map(|r| (r.key.as_str(), r.value.as_str())),
        );
        let mut l = Line {
            titles,
            of,
            groups,
            limited,
            rules,
            seen: Seen::default(),
            at,
            turn: HashMap::new(),
        };
        l.seen = l.rules.see(&l.channels(), &l.groups());
        l.turn = l
            .seen
            .order
            .iter()
            .enumerate()
            .map(|(n, i)| (*i, n as u32))
            .collect();
        l
    }
    fn channels(&self) -> Vec<Channel<'_>> {
        let l = self.titles.iter().zip(&self.of).zip(&self.limited);
        l.map(|((t, o), l)| Channel {
            sid: &o.0,
            id: &t.id,
            name: &t.name,
            quality: t.quality,
            guide: t.epg.as_deref().unwrap_or(""),
            group: &o.1,
            limited: *l,
        })
        .collect()
    }
    fn groups(&self) -> Vec<Group<'_>> {
        self.groups
            .iter()
            .map(|g| Group {
                sid: &g.0,
                id: &g.1,
                name: &g.2,
            })
            .collect()
    }

    /// This channel with the name and guide it has here.
    fn dressed(&self, mut t: Title) -> Title {
        if let Some(i) = self.at.get(&t.key) {
            if let Some(n) = self.seen.names.get(i) {
                t.name = n.clone();
            }
            if let Some(g) = self.seen.guides.get(i) {
                t.epg = Some(g.clone()).filter(|g| !g.is_empty());
            }
        }
        t
    }
    /// Where it stands, if it is shown. Of several versions in one entry the first that is shown stands for it.
    fn one(&self, c: &Catalog, t: Title) -> Option<(u32, Title)> {
        let turn = |t: &Title| self.at.get(&t.key).and_then(|i| self.turn.get(i)).copied();
        match turn(&t) {
            Some(n) => Some((n, self.dressed(t))),
            None if t.versions > 1 => c
                .versions(t.number, 0)
                .into_iter()
                .find_map(|v| Some((turn(&v.title)?, self.dressed(v.title)))),
            None => None,
        }
    }
    /// The numbers of a channel and of the others that stand behind it.
    fn all_of(&self, c: &Catalog, key: &str) -> Vec<u32> {
        let mut l: Vec<u32> = self.at.get(key).copied().into_iter().collect();
        if let Some(t) = c.find_key(key).filter(|t| t.versions > 1) {
            for i in c
                .versions(t.number, 0)
                .iter()
                .filter_map(|v| self.at.get(&v.title.key).copied())
            {
                if !l.contains(&i) {
                    l.push(i);
                }
            }
        }
        l
    }
    fn out(&self, i: u32) -> TitleOut {
        plain(self.dressed(self.titles[i as usize].clone()))
    }
}

/// What the rest of the core's wrapper asks.
#[frb(ignore)]
impl Core {
    pub(crate) fn line_of(&self, now: &Catalog) -> Line {
        let w = self.wanted.lock().unwrap().clone();
        let lists: Vec<_> = self.live_lists();
        Line::new(
            &w,
            Catalog::new(
                lists,
                &CatalogOptions {
                    merge: false,
                    adult: true,
                    ..Default::default()
                },
            ),
            now,
        )
    }
    /// The one that is used, or None when nobody changed anything.
    pub(crate) fn line_for(&self, now: &Catalog) -> Option<Arc<Line>> {
        let none = self.wanted.lock().unwrap().records.is_empty();
        (!none).then(|| Arc::new(self.line_of(now)))
    }
    fn any_line(&self) -> Arc<Line> {
        self.line()
            .unwrap_or_else(|| Arc::new(self.line_of(&self.all())))
    }

    /// Channels as they are shown: without hidden ones, with their names, in the order of this person.
    pub(crate) fn shown_channels(&self, c: &Catalog, l: Vec<Title>) -> Vec<Title> {
        let Some(x) = self.line() else { return l };
        let mut l: Vec<_> = l.into_iter().filter_map(|t| x.one(c, t)).collect();
        l.sort_by_key(|x| x.0);
        l.into_iter().map(|x| x.1).collect()
    }
    /// One that was found; None when it is a hidden channel.
    pub(crate) fn shown_one(&self, c: &Catalog, t: Title) -> Option<Title> {
        match self.line().filter(|_| t.kind == Kind::Live) {
            Some(x) => x.one(c, t).map(|x| x.1),
            None => Some(t),
        }
    }
    pub(crate) fn dressed(&self, t: Title) -> Title {
        match self.line().filter(|_| t.kind == Kind::Live) {
            Some(x) => x.dressed(t),
            None => t,
        }
    }
    /// Channels that are only found by the name they have here.
    pub(crate) fn renamed(&self, text: &str) -> Vec<Title> {
        let (Some(x), t) = (self.line(), core::plain_name(text)) else {
            return vec![];
        };
        let mut l: Vec<_> = x
            .seen
            .names
            .iter()
            .filter(|n| !t.is_empty() && core::plain_name(n.1).contains(&t))
            .filter_map(|n| Some((*x.turn.get(n.0)?, *n.0)))
            .collect();
        l.sort_unstable();
        l.into_iter()
            .map(|(_, i)| x.dressed(x.titles[i as usize].clone()))
            .collect()
    }
    /// How far its guide is moved, in milliseconds; and whether somebody chose which guide it has.
    pub(crate) fn moved(&self, key: &str) -> (i64, bool) {
        let Some(x) = self.line() else {
            return (0, false);
        };
        let i = x.at.get(key);
        (
            i.and_then(|i| x.seen.shifts.get(i))
                .map_or(0, |m| *m as i64 * 60_000),
            i.is_some_and(|i| x.seen.guides.contains_key(i)),
        )
    }
    /// How much louder a channel is for everybody, in decibels, and how many minutes its earlier programmes begin after the guide.
    pub(crate) fn heard(&self, key: &str) -> (i32, i32) {
        let Some(x) = self.line() else { return (0, 0) };
        let of = |m: &HashMap<u32, i32>| x.at.get(key).and_then(|i| m.get(i)).copied().unwrap_or(0);
        (of(&x.seen.gains), of(&x.seen.pasts))
    }
    /// Guides that were chosen by hand for channels of this service, to be read with the others.
    pub(crate) fn chosen_guides(&self, service: u16) -> Vec<String> {
        let Some(x) = self.line() else { return vec![] };
        x.seen
            .guides
            .iter()
            .filter(|g| !g.1.is_empty() && x.titles[*g.0 as usize].service == service)
            .map(|g| g.1.clone())
            .collect()
    }
    /// How many channels are shown in each category, by service and id.
    pub(crate) fn in_categories(&self) -> Option<HashMap<(u16, String), u32>> {
        let x = self.line()?;
        let mut m = HashMap::new();
        for i in &x.seen.order {
            *m.entry((x.titles[*i as usize].service, x.of[*i as usize].1.clone()))
                .or_insert(0) += 1;
        }
        Some(m)
    }

    fn change(&self, f: impl FnOnce(&Line, &Catalog) -> Vec<ChannelEdit>) -> Vec<RuleOut> {
        f(&self.any_line(), &self.all())
            .into_iter()
            .map(|e| RuleOut {
                key: e.key,
                value: e.value,
            })
            .collect()
    }
}

const TOO_MANY: &str = "These are too many channels for one group.";

/// The records about channels of this person and of the household. True when they were others before: then the channels are to be asked again.
pub fn live_rules(
    core: &Core,
    who: String,
    by_name: bool,
    sids: Vec<SidIn>,
    records: Vec<RuleIn>,
) -> bool {
    let records = records
        .into_iter()
        .filter(|r| ChannelRules::takes(&r.key))
        .collect();
    let new = Wanted {
        who,
        by_name,
        sids,
        records,
    };
    {
        let mut w = core.wanted.lock().unwrap();
        if *w == new {
            return false;
        }
        let none = w.records.is_empty() && new.records.is_empty();
        *w = new;
        if none {
            return false;
        }
    }
    core.line_again();
    true
}

/// Channels in this order, without those that are hidden or gone.
pub fn live_shown(core: &Core, keys: Vec<String>) -> Vec<TitleOut> {
    let c = core.all();
    keys.iter()
        .filter_map(|k| core.shown_one(&c, c.find_key(k)?))
        .map(plain)
        .collect()
}

pub fn live_own(core: &Core) -> Vec<OwnOut> {
    core.line().map_or_else(Vec::new, |x| {
        x.seen
            .own
            .iter()
            .map(|g| OwnOut {
                id: g.id.clone(),
                name: g.name.clone(),
                count: g.channels.len() as u32,
            })
            .collect()
    })
}
pub fn live_own_channels(core: &Core, id: String) -> Vec<TitleOut> {
    let Some(x) = core.line() else { return vec![] };
    x.seen
        .own
        .iter()
        .find(|g| g.id == id)
        .map_or_else(Vec::new, |g| g.channels.iter().map(|i| x.out(*i)).collect())
}

pub fn live_hidden(core: &Core) -> HiddenOut {
    let Some(x) = core.line() else {
        return HiddenOut {
            channels: vec![],
            groups: vec![],
        };
    };
    let gone: HashSet<(&str, &str)> = x
        .seen
        .groups
        .iter()
        .map(|g| &x.groups[*g as usize])
        .map(|g| (g.0.as_str(), g.1.as_str()))
        .collect();
    let (inside, alone): (Vec<u32>, Vec<u32>) = x.seen.hidden.iter().partition(|i| {
        gone.contains(&(x.of[**i as usize].0.as_str(), x.of[**i as usize].1.as_str()))
    });
    let c = core.all();
    let name = |g: &(String, String, String)| {
        c.categories()
            .iter()
            .find(|x| x.kind == Kind::Live && x.id == g.1 && x.name == g.2)
            .map_or_else(|| g.2.clone(), super::live::named)
    };
    let groups = x
        .seen
        .groups
        .iter()
        .map(|g| &x.groups[*g as usize])
        .map(|g| {
            let count = inside
                .iter()
                .filter(|i| x.of[**i as usize].0 == g.0 && x.of[**i as usize].1 == g.1)
                .count() as u32;
            GroupOut {
                name: name(g),
                code: format!("{}\n{}", g.0, g.1),
                count,
            }
        });
    HiddenOut {
        groups: groups.collect(),
        channels: alone.into_iter().map(|i| x.out(i)).collect(),
    }
}

/// Hides channels, or brings them back.
pub fn live_hide(core: &Core, keys: Vec<String>, yes: bool) -> Vec<RuleOut> {
    core.change(|x, c| {
        let which: Vec<u32> = keys.iter().flat_map(|k| x.all_of(c, k)).collect();
        x.rules.hide(&x.channels(), &x.groups(), &which, yes)
    })
}
/// Hides a category with all that comes into it later, or brings it back. `code` as in [`HiddenOut`], or "c17" of a category that is shown.
pub fn live_hide_category(core: &Core, code: String, yes: bool) -> Vec<RuleOut> {
    core.change(|x, c| {
        let cat = code
            .strip_prefix('c')
            .and_then(|n| n.parse::<usize>().ok())
            .and_then(|n| c.categories().get(n));
        let sid = cat
            .and_then(|k| x.titles.iter().position(|t| t.service == k.service))
            .map(|i| x.of[i].0.as_str());
        let is = |g: &(String, String, String)| match (cat, sid) {
            (Some(k), Some(s)) => g.0 == s && g.1 == k.id,
            _ => code.split_once('\n') == Some((&g.0, &g.1)),
        };
        let which: Vec<u32> = (0..x.groups.len() as u32)
            .filter(|i| is(&x.groups[*i as usize]))
            .collect();
        x.rules.hide_groups(&x.channels(), &x.groups(), &which, yes)
    })
}

/// Makes or changes a group. `id` is 16 hex, made once by the app.
pub fn live_put_group(
    core: &Core,
    id: String,
    name: String,
    keys: Vec<String>,
) -> Result<Vec<RuleOut>, String> {
    let x = core.any_line();
    let which: Vec<u32> = keys.iter().filter_map(|k| x.at.get(k).copied()).collect();
    let e = x
        .rules
        .put_group(&x.channels(), &x.groups(), &id, &name, &which)
        .map_err(|_| TOO_MANY)?;
    Ok(vec![RuleOut {
        key: e.key,
        value: e.value,
    }])
}
pub fn live_remove_group(core: &Core, id: String) -> Vec<RuleOut> {
    core.change(|x, _| vec![x.rules.remove_group(&id)])
}
pub fn live_order_groups(core: &Core, ids: Vec<String>) -> Vec<RuleOut> {
    core.change(|x, _| {
        x.rules
            .order_groups(&ids.iter().map(String::as_str).collect::<Vec<_>>())
    })
}
/// Puts a channel beside another one in the order of this person.
pub fn live_place(
    core: &Core,
    key: String,
    beside: String,
    after: bool,
) -> Result<Vec<RuleOut>, String> {
    let x = core.any_line();
    let (Some(&i), Some(&b)) = (x.at.get(&key), x.at.get(&beside)) else {
        return Ok(vec![]);
    };
    let e = x
        .rules
        .place(
            &x.channels(),
            i,
            if after {
                Spot::After(b)
            } else {
                Spot::Before(b)
            },
        )
        .map_err(|_| "These are too many channels moved by hand.")?;
    Ok(vec![RuleOut {
        key: e.key,
        value: e.value,
    }])
}

pub fn live_said(core: &Core, key: String) -> Option<SaidOut> {
    let x = core.any_line();
    let i = *x.at.get(&key)?;
    let s = x.rules.said(&x.channels(), i);
    Some(SaidOut {
        title: x.out(i),
        called: x.titles[i as usize].name.clone(),
        name: s.name,
        guide: s.guide,
        shift: s.shift,
        gain: s.gain,
        past: s.past,
    })
}
/// Another name, guide or time for everybody; None is as the service says.
pub fn live_say(
    core: &Core,
    key: String,
    name: Option<String>,
    guide: Option<String>,
    shift: Option<i32>,
    gain: Option<i32>,
    past: Option<i32>,
) -> Vec<RuleOut> {
    core.change(|x, _| {
        x.at.get(&key).map_or_else(Vec::new, |i| {
            x.rules.say(&x.channels(), *i, &Said { name, guide, shift, gain, past })
        })
    })
}
/// How many decibels louder than it comes this channel is played.
pub fn live_gain(core: &Core, key: String) -> i32 {
    core.heard(&key).0
}
/// All channels of which the household says something.
pub fn live_all_said(core: &Core) -> Vec<SaidOut> {
    let Some(x) = core.line() else { return vec![] };
    let own = |i: &u32| {
        x.seen.names.contains_key(i)
            || x.seen.guides.contains_key(i)
            || x.seen.shifts.contains_key(i)
            || x.seen.gains.contains_key(i)
            || x.seen.pasts.contains_key(i)
    };
    let channels = x.channels();
    let one = |i: &u32| {
        let s = x.rules.said(&channels, *i);
        SaidOut {
            title: x.out(*i),
            called: x.titles[*i as usize].name.clone(),
            name: s.name,
            guide: s.guide,
            shift: s.shift,
            gain: s.gain,
            past: s.past,
        }
    };
    x.seen
        .order
        .iter()
        .filter(|i| own(i))
        .map(one)
        .filter(|s| s.name.is_some() || s.guide.is_some() || s.shift.is_some() || s.gain.is_some() || s.past.is_some())
        .collect()
}

/// Guides for this channel, the likeliest first; with `text` those that are called like it. `far`: the whole guide of the service is read for its names, which can take a while; else only what is here already.
pub fn live_guides(
    core: &Core,
    key: String,
    text: String,
    far: bool,
) -> Result<Vec<GuideOut>, String> {
    let (s, t) = core.place(&key)?;
    let l = core.guide_names(&s, far).map_err(words)?;
    let words = core::plain_name(&text);
    let some: Vec<&GuideName> = if words.is_empty() {
        core::suggest_guides(&t.name, &l)
            .into_iter()
            .take(40)
            .filter_map(|(i, _)| l.get(i as usize))
            .collect()
    } else {
        l.iter()
            .filter(|g| g.names.iter().any(|n| core::plain_name(n).contains(&words)))
            .take(100)
            .collect()
    };
    Ok(some
        .into_iter()
        .map(|g| GuideOut {
            id: g.id.clone(),
            name: g.names.first().cloned().unwrap_or_else(|| g.id.clone()),
        })
        .collect())
}
/// What these guides say from now on, for those of which it is not known yet. The whole guide is read once more for that.
pub fn live_guides_more(core: &Core, key: String, ids: Vec<String>) -> Result<(), String> {
    let (s, _) = core.place(&key)?;
    core.more_guides(&s, ids.into_iter().collect(), &Cancel::new())
        .map_err(words)
}
/// What one guide of the service of this channel says, without asking anybody.
pub fn live_guide_says(core: &Core, key: String, id: String) -> Vec<super::library::ProgrammeOut> {
    core.place(&key)
        .map_or_else(|_| vec![], |(s, _)| core.known_guide(s.number(), &id))
}

/// Whether this person wants the newest episode of a show first. `show` is its key here.
pub fn say_newest_first(
    core: &Core,
    show: String,
    name: String,
    year: i32,
    yes: bool,
) -> Vec<RuleOut> {
    core.rules()
        .say_newest_first(&core.everywhere(&show), &name, year, yes)
        .into_iter()
        .map(|e| RuleOut {
            key: e.key,
            value: e.value,
        })
        .collect()
}
#[frb(ignore)]
impl Core {
    fn rules(&self) -> ChannelRules {
        let w = self.wanted.lock().unwrap();
        ChannelRules::new(
            &w.who,
            w.records.iter().map(|r| (r.key.as_str(), r.value.as_str())),
        )
    }
    /// "3:2:77" with the name that its service has on every device.
    fn everywhere(&self, key: &str) -> String {
        let (n, rest) = key.split_once(':').unwrap_or((key, ""));
        let w = self.wanted.lock().unwrap();
        format!(
            "{}:{rest}",
            n.parse()
                .ok()
                .and_then(|n: u16| w.sids.iter().find(|s| s.service == n))
                .map_or("", |s| s.sid.as_str())
        )
    }
}
