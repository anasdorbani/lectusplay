//! What the admin lets who watches see: docs/home.md, "Admin". The rules themselves are in the core, limits.rs.
use super::library::Core;
use flutter_rust_bridge::frb;
use lectusplay_core::{Ages, Catalog, GroupLimit, Kind, Limited, Limits};
use std::sync::{Arc, Mutex};

pub struct GroupLimitIn {
    pub service: u16,
    /// 0 channels, 1 movies, 2 shows.
    pub kind: u8,
    /// Only these are shown and new ones hidden; otherwise these are hidden and new ones shown.
    pub only: bool,
    pub ids: Vec<String>,
}

pub struct LimitsIn {
    /// None for all, also later ones.
    pub services: Option<Vec<u16>>,
    pub groups: Vec<GroupLimitIn>,
    pub age: Option<u8>,
    /// Titles are hidden when nobody knows their age.
    pub known_only: bool,
}

pub struct AgesOut {
    /// How many films and shows nobody knows an age of, and how many there are.
    pub unknown: u32,
    pub all: u32,
}

#[frb(ignore)]
#[derive(Default)]
pub(crate) struct Allowed {
    limits: Mutex<Option<Limits>>,
    /// The person they are of, for a Home, which looks at them as well. "" for nobody.
    who: Mutex<String>,
    ages: Mutex<Arc<Ages>>,
}

fn taken(l: LimitsIn) -> Limits {
    let groups = l
        .groups
        .into_iter()
        .map(|g| GroupLimit {
            service: g.service,
            kind: [Kind::Live, Kind::Movie, Kind::Series][g.kind.min(2) as usize],
            only: g.only,
            ids: g.ids,
        })
        .collect();
    Limits {
        services: l.services,
        groups,
        age: l.age,
        known_only: l.known_only,
    }
}

impl Allowed {
    /// Limits for somebody else; what is known about ages is the same.
    #[frb(ignore)]
    pub(crate) fn beside(&self, limits: Option<LimitsIn>, who: &str) -> Allowed {
        Allowed {
            limits: Mutex::new(limits.map(taken)),
            who: Mutex::new(who.into()),
            ages: Mutex::new(self.ages.lock().unwrap().clone()),
        }
    }
    #[frb(ignore)]
    pub(crate) fn now(&self) -> Option<Limited> {
        let limits = self.limits.lock().unwrap().clone()?;
        Some(Limited {
            limits,
            ages: self.ages.lock().unwrap().clone(),
        })
    }
    #[frb(ignore)]
    pub(crate) fn aged(&self) -> bool {
        self.limits
            .lock()
            .unwrap()
            .as_ref()
            .is_some_and(|l| l.age.is_some_and(|a| a < 18))
    }
    #[frb(ignore)]
    pub(crate) fn know(&self, a: Ages) -> bool {
        let mut had = self.ages.lock().unwrap();
        let other = **had != a;
        if other {
            *had = Arc::new(a);
        }
        other
            && self
                .limits
                .lock()
                .unwrap()
                .as_ref()
                .is_some_and(|l| l.age.is_some())
    }
}

impl Core {
    #[frb(ignore)]
    pub(crate) fn who(&self) -> String {
        self.limits.who.lock().unwrap().clone()
    }

    /// `who` watches now, and these are their limits; none for the admin. The lists are put together anew when they are others.
    pub fn set_limits(&self, limits: Option<LimitsIn>, who: String) {
        *self.limits.who.lock().unwrap() = who;
        let new = limits.map(taken);
        let changed = {
            let mut had = self.limits.limits.lock().unwrap();
            let changed = *had != new;
            *had = new;
            changed
        };
        if changed {
            self.join();
        }
    }

    /// Which of these titles who watches may not see, or that are gone. Nothing without limits.
    pub fn hidden_among(&self, keys: Vec<String>) -> Vec<String> {
        if self.limits.now().is_none() {
            return vec![];
        }
        let c = self.all();
        keys.into_iter()
            .filter(|k| c.find_key(super::sources::low(k).0).is_none())
            .collect()
    }

    /// Of everything there is, whoever watches.
    pub fn unknown_ages(&self) -> AgesOut {
        let ages = self.limits.ages.lock().unwrap().clone();
        let (unknown, all) = self.whole().unknown_ages(&ages);
        AgesOut { unknown, all }
    }

    /// Everything as the admin has it, for what is worked out for all: the rows of Home.
    #[frb(ignore)]
    pub(crate) fn whole(&self) -> Arc<Catalog> {
        if self.limits.now().is_none() {
            self.all()
        } else {
            Arc::new(self.made(None))
        }
    }
}
