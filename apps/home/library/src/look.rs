//! Looking through the folders, in a thread of its own: at the start, when somebody asks, every quarter of an hour at what changed, and once in the night at everything.

use crate::tree::{Mode, NO_ID, Walk, hex};
use crate::{Event, FolderKind, Library, State, lock, now};
use lectusplay_know::Sort;
use std::collections::{BTreeMap, HashSet};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::Ordering::SeqCst;
use std::time::{Duration, Instant};

const QUARTER: Duration = Duration::from_secs(900);
const LOOK_WORDS: &str = "Looking for files";

/// What is to be looked at in one folder.
#[derive(Clone, Debug, PartialEq)]
pub enum Want {
    Dirs(HashSet<String>),
    Quick,
    Full,
    /// Every file is read again, too.
    All,
}
impl Want {
    fn and(self, o: Want) -> Want {
        match (self, o) {
            (Want::Dirs(a), Want::Dirs(b)) => Want::Dirs(a.into_iter().chain(b).collect()),
            // Some folders are to be read whatever their time says.
            (Want::Dirs(_), Want::Quick) | (Want::Quick, Want::Dirs(_)) => Want::Full,
            (a, b) => {
                let n = |w: &Want| match w {
                    Want::Dirs(_) => 0,
                    Want::Quick => 1,
                    Want::Full => 2,
                    Want::All => 3,
                };
                if n(&b) > n(&a) { b } else { a }
            }
        }
    }
}

#[derive(Default)]
pub struct Wants {
    pub now: BTreeMap<String, Want>,
    /// Files are still being written there: once more a little later.
    later: BTreeMap<String, (Instant, HashSet<String>)>,
}

impl Library {
    pub(crate) fn want(&self, folder: &str, w: Want) {
        let mut l = lock(&self.wants);
        let w = match l.now.remove(folder) {
            Some(o) => o.and(w),
            None => w,
        };
        l.now.insert(folder.into(), w);
        drop(l);
        self.bell.notify_all();
    }

    pub(crate) fn looker(self: Arc<Self>) {
        let mut quarter = Instant::now();
        let mut night = 0i64;
        while !self.over.load(SeqCst) {
            let next = {
                let mut l = lock(&self.wants);
                let soon: Vec<String> = l.later.iter().filter(|x| x.1.0 <= Instant::now()).map(|x| x.0.clone()).collect();
                for f in soon {
                    let Some((_, dirs)) = l.later.remove(&f) else { continue };
                    let w = l.now.remove(&f).map_or(Want::Dirs(dirs.clone()), |o| o.and(Want::Dirs(dirs)));
                    l.now.insert(f, w);
                }
                match l.now.pop_first() {
                    Some(n) => Some(n),
                    None => {
                        let _ = self.bell.wait_timeout(l, Duration::from_millis(500));
                        None
                    }
                }
            };
            if let Some((folder, w)) = next {
                self.look(&folder, w);
                continue;
            }
            if quarter.elapsed() > QUARTER {
                quarter = Instant::now();
                let t = now();
                // Three in the morning where the computer stands.
                let deep = t - night > 20 * 3600 && jiff::Zoned::now().hour() == 3;
                if deep {
                    night = t;
                }
                for f in self.folders() {
                    if !deep && lock(&self.watched).contains(&f.id) {
                        continue;
                    }
                    self.want(&f.id, if deep { Want::Full } else { Want::Quick });
                }
            }
        }
    }

    fn look(&self, id: &str, want: Want) {
        let (folder, old) = {
            let k = lock(&self.known);
            let Some(f) = k.folders.iter().find(|f| f.id == id).cloned() else { return };
            (f, k.trees.get(id).cloned().unwrap_or_default())
        };
        let since = now();
        let of = old.values().map(|d| d.files.iter().filter(|e| crate::tree::is_title(folder.kind, &e.name)).count() as u64).sum();
        let state = |done| State { on: true, folder: id.into(), done, of, since, last: 0, words: LOOK_WORDS.into() };
        // A few folders are read in no time: nothing to tell.
        let shown = !matches!(want, Want::Dirs(_));
        if shown {
            self.doing(0, Some(state(0)));
        }
        let first = old.is_empty();
        let all = want == Want::All;
        let mode = match want {
            Want::Dirs(mut l) => {
                // The way to a new folder leads over one that is known.
                for d in l.clone() {
                    let mut d = d.as_str();
                    while !d.is_empty() && !old.contains_key(d) {
                        d = crate::tree::split(d).0;
                    }
                    if !l.contains(d) {
                        l.insert(d.into());
                    }
                }
                Mode::Only(l)
            }
            Want::Quick => Mode::Quick,
            _ => Mode::Full,
        };
        let w = Walk {
            root: Path::new(&folder.path),
            kind: folder.kind,
            old: &old,
            mode,
            now: since,
            settle: self.settle,
            stop: &|| self.over.load(SeqCst),
            on: &|n| {
                if shown {
                    self.doing(0, Some(state(n)))
                }
            },
        }
        .go();
        if w.stopped {
            return;
        }
        if !w.waiting.is_empty() {
            lock(&self.wants).later.insert(id.into(), (Instant::now() + Duration::from_secs(self.settle.max(1) as u64), w.waiting));
        }
        let mut new = vec![];
        {
            let mut k = lock(&self.known);
            // It may have been changed or taken away while this looked.
            if k.folders.contains(&folder) {
                let was_away = !k.away.insert(id.into());
                if !w.gone {
                    k.away.remove(id);
                }
                if was_away != w.gone {
                    k.new_shape = true;
                }
                let mut tree = w.tree;
                // Numbers that were given to moved files, when the index had to be made again.
                if !k.moved.is_empty() {
                    for (way, n) in k.moved.range(format!("{id}/")..).take_while(|x| x.0.starts_with(&format!("{id}/"))) {
                        let (dir, name) = crate::tree::split(&way[id.len() + 1..]);
                        if let Some(d) = tree.get_mut(dir)
                            && d.get(name).is_some_and(|e| e.id == NO_ID)
                            && !k.trees.values().flat_map(|t| t.values()).any(|d| d.files.iter().any(|e| e.id == *n))
                        {
                            Arc::make_mut(d).files.iter_mut().filter(|e| e.name == name).for_each(|e| e.id = *n);
                        }
                    }
                }
                if all {
                    // As if every file had come just now, but with its number.
                    let again: Vec<String> = k.items.values().filter(|x| x.item.folder == id).map(|x| x.item.id.clone()).collect();
                    for i in again {
                        k.change(&i, |k, i| {
                            i.files.iter_mut().for_each(|f| {
                                f.inside = Default::default();
                                f.broken.clear();
                                f.rest.iter_mut().for_each(|r| (r.inside, r.broken) = Default::default());
                            });
                            k.nfo = k.nfo.min(1);
                        });
                    }
                }
                let same = tree.len() == old.len() && tree.iter().zip(&old).all(|(a, b)| a.0 == b.0 && Arc::ptr_eq(a.1, b.1));
                if !same || first || all {
                    let r = k.put(id, tree, since);
                    k.build(since);
                    if !first {
                        // Albums and books are told when somebody has read what they are.
                        if matches!(folder.kind, FolderKind::Music | FolderKind::Books | FolderKind::AudioBooks) {
                            lock(&self.fresh).extend(r.iter().map(hex));
                        }
                        let came: HashSet<String> = r.iter().map(hex).collect();
                        new = k.items.values().filter(|x| matches!(x.item.sort, Sort::Movie | Sort::Episode) && x.item.files.iter().all(|f| came.contains(&f.id))).map(|x| x.item.id.clone()).collect();
                    }
                }
            }
        }
        self.publish();
        self.save();
        lock(&self.last).1 = now();
        if shown {
            self.doing(0, None);
        }
        if !new.is_empty() {
            new.sort();
            (self.told)(Event::Added(new));
        }
        self.news();
    }
}
