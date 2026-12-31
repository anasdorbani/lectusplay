//! What a viewer wants to see of the lists: Settings, Languages and categories, Hide repeats, and who watches.
use super::library::Core;
use flutter_rust_bridge::frb;
use lectusplay_core as core;
use lectusplay_core::{CatalogOptions, CategoryKey, Kind};
use std::collections::HashSet;

/// A guide link of the viewer's own, for one service.
#[derive(Clone, PartialEq)]
pub struct GuideIn {
    pub service: u16,
    pub link: String,
}

#[derive(Clone, PartialEq)]
pub struct Wants {
    /// Versions of one title as one entry.
    pub merge: bool,
    pub best_first: bool,
    pub adult: bool,
    /// Categories that are left out, as "service:kind:id".
    pub hidden: Vec<String>,
    pub guides: Vec<GuideIn>,
    /// How many past days the guide goes back.
    pub guide_days: u8,
    /// The languages titles are wanted in, as names or codes ("fr-CA"), the first one most.
    pub languages: Vec<String>,
}

pub struct CategoryOut {
    /// "service:kind:id"
    pub key: String,
    pub service: u16,
    /// 0 channels, 1 movies, 2 shows.
    pub kind: u8,
    pub name: String,
    /// "French", or "" when it is not said.
    pub language: String,
    /// Such as "Sports" and "News".
    pub groups: Vec<String>,
    pub count: u32,
    pub adult: bool,
}

impl Default for Wants {
    fn default() -> Self {
        Wants {
            merge: true,
            best_first: true,
            adult: false,
            hidden: vec![],
            guides: vec![],
            guide_days: 2,
            languages: vec![],
        }
    }
}

impl Wants {
    #[frb(ignore)]
    pub(crate) fn catalog(&self) -> CatalogOptions {
        let hidden = self.hidden.iter().filter_map(|h| {
            let mut p = h.splitn(3, ':');
            let (service, kind, id) = (
                p.next()?.parse().ok()?,
                p.next()?.parse::<usize>().ok()?,
                p.next()?.to_string(),
            );
            Some(CategoryKey {
                service,
                kind: *[Kind::Live, Kind::Movie, Kind::Series].get(kind)?,
                id,
            })
        });
        let languages = core::own_languages(&self.languages)
            .into_iter()
            .chain([1])
            .collect(); // English where there is none of them
        CatalogOptions {
            merge: self.merge,
            best_first: self.best_first,
            adult: self.adult,
            hidden: hidden.collect(),
            service_names: vec![],
            limited: None,
            languages,
        }
    }
}

impl Core {
    /// Puts the lists together anew when that makes a difference for them.
    pub fn set_wants(&self, wants: Wants) {
        let changed = {
            let mut w = self.wants.lock().unwrap();
            let same = (w.merge, w.best_first, w.adult, &w.hidden, &w.languages)
                == (
                    wants.merge,
                    wants.best_first,
                    wants.adult,
                    &wants.hidden,
                    &wants.languages,
                );
            *w = wants;
            !same
        };
        if changed {
            self.join();
        }
    }

    /// The service's own categories, also those that are left out.
    pub fn categories(&self, service: u16) -> Vec<CategoryOut> {
        let l = self.lists_of(service).unwrap_or_default();
        let one = |c: &core::Category| CategoryOut {
            key: format!("{}:{}:{}", c.service, c.kind as u8, c.id),
            service: c.service,
            kind: c.kind as u8,
            name: core::category_name(&c.name),
            language: if c.language == 0 {
                String::new()
            } else {
                core::LANGUAGES[c.language as usize].to_string()
            },
            groups: core::GENRES
                .iter()
                .enumerate()
                .filter(|(i, _)| c.genres >> i & 1 == 1)
                .map(|(_, g)| g.to_string())
                .collect(),
            count: c.count,
            adult: c.adult,
        };
        l.iter()
            .flat_map(|l| {
                l.categories()
                    .iter()
                    .filter(|c| c.count > 0)
                    .map(one)
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    /// Which of these titles are for adults: they are not shown in a list or in the history while they are closed.
    pub fn adult_among(&self, keys: Vec<String>) -> Vec<String> {
        let of: HashSet<String> = keys.into_iter().collect();
        let services: HashSet<u16> = of
            .iter()
            .filter_map(|k| k.split(':').next()?.parse().ok())
            .collect();
        services
            .into_iter()
            .flat_map(|s| self.lists_of(s).unwrap_or_default())
            .flat_map(|l| l.adult_among(&of))
            .collect()
    }
}
