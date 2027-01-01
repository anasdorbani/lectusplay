//! Titles that nobody knows anything of: a plug-in is asked, one title after the other and far from everything that somebody waits for.

use super::{Plugin, Plugins, held, short};
use crate::keep::now;
use crate::web::Home;
use lectusplay_library::know::Sort;
use lectusplay_library::{Lacks, Library};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Weak;
use std::time::Duration;

/// The same title is asked about again after so long, in seconds.
const WEEK: i64 = 7 * 86_400;
/// So often somebody looks, also when nothing rang: what Home asked itself takes its time.
const LOOK: Duration = Duration::from_secs(900);
/// So many questions in one go, then it is written down.
const PART: usize = 50;

/// When each plug-in was asked about each title.
type Asked = BTreeMap<String, BTreeMap<String, i64>>;

pub fn question(l: &Lacks) -> Value {
    let (i, top) = (&l.item, l.show.as_ref().unwrap_or(&l.item));
    let mut q = json!({"title": top.name(), "year": top.facts.year, "kind": match i.sort { Sort::Show => "show", Sort::Episode => "episode", _ => "movie" }});
    if i.sort == Sort::Episode {
        (q["season"], q["episode"]) = (i.facts.season.into(), i.facts.number.into());
    }
    q
}

pub fn run(home: &Weak<Home>) {
    // Home has better to do in its first moments.
    let mut wait = Duration::from_secs(5);
    loop {
        let Some(h) = home.upgrade() else { return };
        let p = &h.care.plugins;
        let rang = held(&p.look.0);
        if !*rang {
            drop(p.look.1.wait_timeout(rang, wait));
        } else {
            drop(rang);
        }
        *held(&p.look.0) = false;
        if p.cancel.is_cancelled() {
            return;
        }
        wait = if p.fill(&h) { Duration::from_millis(100) } else { LOOK };
    }
}

impl Plugins {
    fn asked(&self) -> Asked {
        std::fs::read(self.data.join("care/plugins-asked.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }
    fn keep_asked(&self, a: &Asked) {
        let _ = serde_json::to_vec(a).map(|b| crate::web::care::write_whole(&self.data.join("care/plugins-asked.json"), &b));
    }
    /// Nothing that came from a plug-in stays, and the others are asked anew.
    pub(super) fn forget(&self, home: &Home) {
        let _ = std::fs::remove_file(self.data.join("care/plugins-asked.json"));
        if let Some(l) = home.library.get().and_then(|s| s.library()) {
            let _ = l.unplug();
        }
    }

    /// True when there is more to ask.
    fn fill(&self, home: &Home) -> bool {
        let (all, Some(l)) = (self.that("about"), home.library.get().and_then(|s| s.library())) else { return false };
        if all.is_empty() {
            return false;
        }
        let (mut asked, t, lacking) = (self.asked(), now() / 1000, l.lacking());
        asked.retain(|id, _| all.iter().any(|p| p.id == *id));
        let mut n = 0;
        for p in &all {
            let had = asked.entry(p.id.clone()).or_default();
            had.retain(|_, when| t - *when < WEEK);
            for x in &lacking {
                if n >= PART {
                    break;
                }
                // Switched off, paused or taken away meanwhile.
                if !self.get(&p.id).is_some_and(|p| p.does("about")) || self.cancel.is_cancelled() {
                    break;
                }
                if had.contains_key(&x.item.id) {
                    continue;
                }
                n += 1;
                // One that does not answer is asked about this title later.
                let Some(said) = self.call(home, p, "POST", "/about", &question(x).to_string()) else { break };
                had.insert(x.item.id.clone(), t);
                self.take(&l, p, x, &said);
            }
        }
        // It may have been taken away while it was asked.
        asked.retain(|id, _| self.get(id).is_some());
        self.keep_asked(&asked);
        n >= PART
    }
    fn take(&self, l: &Library, p: &Plugin, x: &Lacks, j: &Value) {
        if !self.get(&p.id).is_some_and(|p| p.does("about")) {
            return;
        }
        let about = j["about"].as_str().filter(|_| x.about).unwrap_or("");
        let poster = j["poster"].as_str().filter(|_| x.poster).unwrap_or("");
        let rating = j["rating"].as_f64().filter(|_| x.rating).map(|r| r as f32);
        if about.is_empty() && poster.is_empty() && rating.is_none() {
            return;
        }
        if let Err(e) = l.plug(&x.item.id, about, rating, poster, &p.url, &self.cancel) {
            eprintln!("{} gave something for {} that cannot be used: {}", p.name, x.item.name(), short(&json!(e), 200));
        }
    }
}
