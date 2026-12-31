//! Live TV as one person sees it, put together here for a screen that is too small to do it itself (docs/home.md, "Live TV").
//! What the household and the person made of the channels is worked out by `ChannelRules` of the core.

use super::{DAY, Known, Lists, held, limits};
use crate::api::library::{Core, ProgrammeOut, StepOut};
use crate::api::wants::Wants;
use lectusplay_core as core;
use lectusplay_core::{CatalogOptions, Channel, ChannelRules, Filter, Group, Json, Kind, List, Order, Title};
use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, mpsc};

/// A channel that is shown.
pub struct Shown {
    pub sid: String,
    /// As its service calls it.
    pub id: String,
    pub name: String,
    pub number: i32,
    pub icon: String,
    /// Its category, as the service has it.
    pub group: String,
    /// How many days back it can be watched.
    pub past: u8,
    key: String,
    service: u16,
    /// Its name in the guide, and whether somebody chose that.
    guide: String,
    chosen: bool,
    /// In milliseconds; more is later.
    shift: i64,
}
/// A category, or a group of one's own. The channels are places in the list of all.
pub struct Bunch {
    pub id: String,
    pub name: String,
    pub own: bool,
    pub channels: Vec<u32>,
}
pub struct LineUp {
    pub channels: Vec<Shown>,
    pub groups: Vec<Bunch>,
    core: Core,
}
/// What one person's channels were made of, and what came of it.
pub(super) type Lined = HashMap<String, (u64, Vec<Arc<List>>, Arc<LineUp>)>;

/// Who watches, and what is known of them.
pub struct Viewer<'a> {
    pub who: &'a str,
    /// The record of their limits, "" for none.
    pub limit: &'a str,
    pub by_name: bool,
    /// Key and value of the records that `ChannelRules` takes.
    pub records: Vec<(String, String)>,
}

impl Lists {
    /// The channels for this person, in their order. Lists that were never fetched are fetched now, and old ones meanwhile.
    pub fn line_up(self: &Arc<Self>, v: &Viewer) -> Arc<LineUp> {
        let given: Vec<Known> = held(&self.given).iter().filter(|g| g.by.is_empty()).cloned().collect();
        let limits = limits(v.limit, &given);
        let may = |g: &&Known| limits.as_ref().and_then(|l| l.services.as_ref()).is_none_or(|l| l.contains(&g.id));
        // Home's own movies have no channels.
        let with = |g: &&Known| Json::read(&g.record).is_some_and(|r| r.str("type") != "folder");
        let on: Vec<&Known> = given.iter().filter(may).filter(with).collect();
        on.iter().for_each(|g| self.fetched(g.id));

        let ids: Vec<u16> = on.iter().map(|g| g.id).collect();
        let lists: Vec<Arc<List>> = ids.iter().filter_map(|id| self.base.lists_of(*id)).flatten().filter(|l| l.has(Kind::Live)).collect();
        let mut h = DefaultHasher::new();
        (self.turn.load(super::SeqCst), v.limit, v.by_name, &v.records).hash(&mut h);
        let mark = h.finish();
        if let Some((m, l, x)) = held(&self.lined).get(v.who)
            && (*m, l.len()) == (mark, lists.len())
            && l.iter().zip(&lists).all(|(a, b)| Arc::ptr_eq(a, b))
        {
            return x.clone();
        }
        // Everything, and beside it what they may see: a rule about a channel they may not see must not lead to another one.
        let all = core::Catalog::new(lists.clone(), &CatalogOptions { merge: false, adult: true, ..Wants::default().catalog() });
        let core = self.base.beside(&ids, limits, Wants { merge: false, ..Wants::default() }, v.who);
        let x = Arc::new(put(&on, all, core, v));
        held(&self.lined).insert(v.who.into(), (mark, lists, x.clone()));
        x
    }

    /// Waits only for the lists: a guide is long, and comes later.
    fn fetched(self: &Arc<Self>, service: u16) {
        let age = self.age(service);
        if age.is_some_and(|a| a < DAY) {
            return;
        }
        let ((tell, there), me) = (mpsc::channel::<()>(), self.clone());
        let tell = std::sync::Mutex::new(tell);
        let told = Arc::new(move |x: StepOut| {
            if x.step == 4 {
                let _ = held(&tell).send(());
            }
        });
        let run = move || me.refresh(service, DAY, told);
        if std::thread::Builder::new().name("lists".into()).spawn(run).is_ok() && age.is_none() {
            let _ = there.recv();
        }
    }

    /// What is on there between these times, in milliseconds. `ask`: the service itself is asked when the guide has nothing, which takes a moment.
    pub fn programmes(&self, l: &LineUp, c: &Shown, from: i64, to: i64, ask: bool) -> Vec<ProgrammeOut> {
        let mut p = self.base.known_guide(c.service, &c.guide);
        if p.is_empty() && ask && !c.chosen {
            p = l.core.guide(c.key.clone());
        }
        p.iter_mut().for_each(|p| (p.start, p.stop) = (p.start + c.shift, p.stop + c.shift));
        p.retain(|p| p.stop > from && p.start < to);
        p
    }
}

fn put(on: &[&Known], all: core::Catalog, core: Core, v: &Viewer) -> LineUp {
    let live = |c: &core::Catalog| c.list_titles(&Filter { kind: Kind::Live, order: if v.by_name { Order::Name } else { Order::Service }, ..Default::default() }, 0, usize::MAX).0;
    let mine: HashSet<String> = live(&core.all()).into_iter().map(|t| t.key).collect();
    let mut had = HashSet::new();
    let titles: Vec<Title> = live(&all).into_iter().filter(|t| had.insert(t.key.clone())).collect();
    let sid = |n: u16| on.iter().find(|g| g.id == n).map_or("", |g| g.sid.as_str());
    let cats = all.categories();
    let cat = |t: &Title| t.category.and_then(|c| cats.get(c as usize)).map_or("", |c| c.id.as_str());
    let channels: Vec<Channel> = titles
        .iter()
        .map(|t| Channel { sid: sid(t.service), id: &t.id, name: &t.name, quality: t.quality, guide: t.epg.as_deref().unwrap_or(""), group: cat(t), limited: !mine.contains(&t.key) })
        .collect();
    let groups: Vec<Group> = cats.iter().filter(|c| c.kind == Kind::Live).map(|c| Group { sid: sid(c.service), id: &c.id, name: &c.name }).collect();
    let mut seen = ChannelRules::new(v.who, v.records.iter().map(|r| (r.0.as_str(), r.1.as_str()))).see(&channels, &groups);

    let place: HashMap<u32, u32> = seen.order.iter().enumerate().map(|(n, i)| (*i, n as u32)).collect();
    let own = seen.own.iter().map(|g| Bunch { id: format!("own:{}", g.id), name: g.name.clone(), own: true, channels: g.channels.iter().filter_map(|i| place.get(i).copied()).collect() });
    let mut inside: HashMap<(&str, &str), Vec<u32>> = HashMap::new();
    for (n, i) in seen.order.iter().enumerate() {
        let c = &channels[*i as usize];
        inside.entry((c.sid, c.group)).or_default().push(n as u32);
    }
    let of = groups.iter().filter_map(|g| Some(Bunch { id: format!("{}:{}", g.sid, g.id), name: g.name.into(), own: false, channels: inside.remove(&(g.sid, g.id))? }));
    let groups = own.chain(of).collect();
    let one = |&i: &u32| {
        let (t, c, guide) = (&titles[i as usize], &channels[i as usize], seen.guides.remove(&i));
        Shown {
            sid: c.sid.into(),
            id: c.id.into(),
            name: seen.names.remove(&i).unwrap_or_else(|| c.name.into()),
            number: t.channel_number,
            icon: t.icon.clone().unwrap_or_default(),
            group: format!("{}:{}", c.sid, c.group),
            past: t.archive_days,
            key: t.key.clone(),
            service: t.service,
            chosen: guide.is_some(),
            guide: guide.unwrap_or_else(|| c.guide.into()),
            shift: seen.shifts.get(&i).map_or(0, |m| *m as i64 * 60_000),
        }
    };
    let channels = std::mem::take(&mut seen.order).iter().map(one).collect();
    LineUp { channels, groups, core }
}
