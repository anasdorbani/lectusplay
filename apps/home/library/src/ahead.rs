//! Pictures from outside: those somebody waits for at once, and the others ahead of time, so that a page is not empty when it is opened first.

use crate::Library;
use lectusplay_know::{Look, Sort};
use std::collections::{HashSet, VecDeque};
use std::sync::Arc;
use std::sync::atomic::Ordering::SeqCst;
use std::time::{Duration, Instant};

/// Beyond this the disk is not filled with what perhaps nobody looks at. What is asked for is still fetched.
const MOST: u64 = 4 << 30;

impl Library {
    /// For those that wait.
    pub(crate) fn fetcher(self: Arc<Self>) {
        while !self.over.load(SeqCst) {
            if self.settings().outside {
                self.images.next(&self.know);
            } else {
                std::thread::sleep(Duration::from_millis(500));
            }
        }
    }

    pub(crate) fn ahead(self: Arc<Self>) {
        // A pause that ends when Home does.
        let pause = |d: Duration| {
            let t = Instant::now();
            while t.elapsed() < d && !self.over.load(SeqCst) {
                std::thread::sleep(Duration::from_millis(100).min(d));
            }
        };
        let (mut held, mut rev, mut faults) = (self.images.held(), 0, 0);
        let mut had: HashSet<String> = HashSet::new();
        let mut l: VecDeque<String> = VecDeque::new();
        let mut tidied: Option<Instant> = None;
        while !self.over.load(SeqCst) {
            if tidied.is_none_or(|t| t.elapsed() > Duration::from_secs(3600)) {
                self.images.tidy();
                tidied = Some(Instant::now());
            }
            // Whoever waits goes first: the places outside answer one question after the other.
            if !self.settings().outside || self.images.is_wanted() || held > MOST {
                pause(Duration::from_millis(200));
                continue;
            }
            let s = self.shelf();
            if s.rev != rev {
                rev = s.rev;
                l = first_pictures(&s, &had);
            }
            let Some(at) = l.pop_front() else {
                pause(Duration::from_millis(if self.quick { 20 } else { 1000 }));
                continue;
            };
            match self.images.ahead(&at, &self.know) {
                Some(n) => (held, faults) = (held + n, 0),
                None => faults += 1,
            }
            // One that cannot be had is not tried again before the next start, unless somebody asks for it.
            had.insert(at);
            if faults >= 5 {
                // Nobody answers. What was missed in the meantime comes later.
                faults = 0;
                pause(Duration::from_secs(if self.quick { 0 } else { 600 }));
                had.clear();
                rev = 0;
            }
        }
    }
}

/// The poster and the wide picture of each title, the newest first. Stills of episodes are too many: they come when a season is opened.
fn first_pictures(s: &crate::Shelf, had: &HashSet<String>) -> VecDeque<String> {
    let mut l: Vec<_> = s.items.iter().filter(|i| matches!(i.sort, Sort::Movie | Sort::Show | Sort::Season | Sort::Collection)).collect();
    l.sort_by_key(|i| std::cmp::Reverse(i.added));
    let mut twice = HashSet::new();
    let one = |i: &&Arc<crate::Item>, look: Look| i.facts.pictures.iter().find(|p| p.look == look).map(|p| p.at.clone());
    l.iter().flat_map(|i| [one(i, Look::Poster), one(i, Look::Backdrop)]).flatten().filter(|at| at.starts_with("http") && !had.contains(at) && twice.insert(at.clone())).collect()
}
