//! Pictures from outside: those somebody waits for at once, and the others ahead of time, so that a page is not empty when it is opened first.

use crate::pictures::Fetched;
use crate::{Library, lock};
use lectusplay_know::{Lane, Look, Sort, set_lane};
use std::collections::{HashSet, VecDeque};
use std::sync::Arc;
use std::sync::atomic::Ordering::SeqCst;
use std::time::{Duration, Instant};

/// Beyond this the disk is not filled with what perhaps nobody looks at. What is asked for is still fetched.
const MOST: u64 = 4 << 30;

impl Library {
    /// For those that wait. `shared`: pictures from Wikimedia, which come slowly; the others do not wait for them.
    pub(crate) fn fetcher(self: Arc<Self>, shared: bool) {
        set_lane(Lane::Looking);
        while !self.over.load(SeqCst) {
            if self.settings().outside {
                match self.images.next(&self.know, shared) {
                    Some((at, Fetched::Lost)) => self.lost(&at, true),
                    Some((_, Fetched::Later | Fetched::Refused)) => std::thread::sleep(Duration::from_millis(if self.quick { 5 } else { 500 })),
                    _ => {}
                }
            } else {
                std::thread::sleep(Duration::from_millis(500));
            }
        }
    }

    /// A picture that cannot be had is not told of any more, and the next one takes its place; or it came after all.
    fn lost(&self, at: &str, lost: bool) {
        let mut k = lock(&self.known);
        let of = |l: &[lectusplay_know::Picture]| l.iter().any(|p| p.at == at && p.lost != lost);
        let l: Vec<String> = k.items.values().filter(|x| of(&x.item.layers.outside.pictures) || of(&x.item.layers.nfo.pictures)).map(|x| x.item.id.clone()).collect();
        for id in l {
            k.change(&id, |_, i| {
                for f in [&mut i.layers.outside, &mut i.layers.nfo] {
                    if of(&f.pictures) {
                        f.pictures.iter_mut().filter(|p| p.at == at).for_each(|p| p.lost = lost);
                    }
                }
            });
        }
    }
    /// The first picture of each kind that was lost: once a day they are tried again.
    fn all_lost(&self, shared: bool) -> Vec<String> {
        let k = lock(&self.known);
        let l = k.items.values().flat_map(|x| x.item.layers.outside.pictures.iter().chain(&x.item.layers.nfo.pictures)).filter(|p| p.lost && self.know.is_shared(&p.at) == shared);
        l.map(|p| p.at.clone()).collect::<HashSet<_>>().into_iter().collect()
    }

    pub(crate) fn ahead(self: Arc<Self>, shared: bool) {
        set_lane(Lane::Behind);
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
        let (mut day, mut lost) = (Instant::now(), self.all_lost(shared));
        while !self.over.load(SeqCst) {
            if tidied.is_none_or(|t| t.elapsed() > Duration::from_secs(3600)) {
                if !shared {
                    self.images.tidy();
                }
                held = self.images.held();
                tidied = Some(Instant::now());
            }
            // Whoever waits goes first: the places outside answer one question after the other.
            if !self.settings().outside || self.images.is_wanted(&self.know, shared) || held > MOST {
                pause(Duration::from_millis(200));
                continue;
            }
            let s = self.shelf();
            if s.rev != rev {
                rev = s.rev;
                l = first_pictures(&s, &had, |at| self.know.is_shared(at) == shared);
            }
            if day.elapsed() > Duration::from_secs(86_400) {
                (day, lost) = (Instant::now(), self.all_lost(shared));
            }
            // Those that were lost come last.
            let again = if l.is_empty() { lost.pop() } else { None };
            if let Some(at) = &again {
                self.images.forgive(at);
            }
            let Some(at) = l.pop_front().or(again.clone()) else {
                pause(Duration::from_millis(if self.quick { 20 } else { 1000 }));
                continue;
            };
            match self.images.fetch(&at, &self.know) {
                Fetched::Here(n) => {
                    (held, faults) = (held + n, 0);
                    if again.is_some() {
                        self.lost(&at, false);
                    }
                }
                r @ (Fetched::Later | Fetched::Refused) => {
                    if again.is_some() {
                        lost.push(at);
                    } else if r == Fetched::Later {
                        l.push_front(at);
                    } else {
                        l.push_back(at);
                    }
                    pause(Duration::from_millis(if self.quick { 20 } else { 2000 }));
                    continue;
                }
                Fetched::Lost => {
                    self.lost(&at, true);
                    faults += 1;
                }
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

/// The one that is shown for a title in a list.
pub fn first_picture(i: &crate::Item) -> Option<&str> {
    [Look::Poster, Look::Backdrop].into_iter().find_map(|look| i.facts.pictures.iter().find(|p| p.look == look)).map(|p| p.at.as_str())
}
/// One picture for each title and then the wide ones, the newest first. Stills of episodes are too many: they come when a season is opened.
fn first_pictures(s: &crate::Shelf, had: &HashSet<String>, ours: impl Fn(&str) -> bool) -> VecDeque<String> {
    let mut l: Vec<_> = s.items.iter().filter(|i| matches!(i.sort, Sort::Movie | Sort::Show | Sort::Season | Sort::Collection)).collect();
    l.sort_by_key(|i| std::cmp::Reverse(i.added));
    let mut twice = HashSet::new();
    let wide = l.iter().filter_map(|i| i.facts.pictures.iter().find(|p| p.look == Look::Backdrop)).map(|p| p.at.as_str());
    l.iter().filter_map(|i| first_picture(i)).chain(wide).filter(|at| at.starts_with("http") && ours(at) && !had.contains(*at) && twice.insert(at.to_string())).map(String::from).collect()
}
