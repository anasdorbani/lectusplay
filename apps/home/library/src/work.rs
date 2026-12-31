//! What is done after the names, in the background: NFO files and what is in a file in one thread, what is known outside in another.

use crate::build::label;
use crate::known::Kept;
use crate::{FolderKind, Item, Library, Mark, State, lock, nfo, now};
use lectusplay_convert::Inside;
use lectusplay_know::{Facts, Look, Sort};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering::SeqCst;
use std::time::Duration;

const WEEK: i64 = 7 * 86_400;
const MONTH: i64 = 30 * 86_400;
/// From here on nobody has to be asked.
pub const SURE: f32 = 0.75;

impl Library {
    fn rest(&self, d: Duration) {
        let l = lock(&self.work_lock);
        if !self.over.load(SeqCst) {
            let _ = self.work.wait_timeout(l, d);
        }
    }

    // ---- the files themselves

    pub(crate) fn reader(self: Arc<Self>) {
        while !self.over.load(SeqCst) {
            let nfos = self.read_nfos();
            let files = self.read_files();
            if nfos + files == 0 {
                self.rest(Duration::from_secs(30));
            }
        }
    }

    fn read_nfos(&self) -> usize {
        let l: Vec<(String, Sort, u64, String)> = lock(&self.known).items.values().filter_map(|k| k.todo.as_ref().map(|t| (k.item.id.clone(), k.item.sort, t.0, t.1.clone()))).collect();
        let mut again = false;
        for (id, sort, stamp, at) in &l {
            if self.over.load(SeqCst) {
                break;
            }
            let read = at.split_once('/').and_then(|(f, way)| self.place(f, way)).filter(|p| std::fs::metadata(p).is_ok_and(|m| m.len() <= nfo::LARGEST)).and_then(|p| std::fs::read(p).ok());
            let l = read.map(|b| nfo::read(&b, *sort)).unwrap_or_default();
            let mut f = if *sort == Sort::Episode { nfo::together(l) } else { l.into_iter().next() }.unwrap_or_default();
            lock(&self.known).change(id, |k, i| {
                f.pictures.splice(0..0, i.layers.nfo.pictures.drain(..).filter(|p| p.at.starts_with("file:")));
                // Another number, another question.
                if f.ids != i.layers.nfo.ids && matches!(sort, Sort::Movie | Sort::Show) && i.sure >= 0.0 {
                    k.asked = 0;
                }
                let n = &i.layers.name;
                again |= *sort == Sort::Episode && (f.season.is_some() && f.season != n.season || f.number.is_some() && f.number != n.number);
                i.layers.nfo = f;
                k.nfo = *stamp;
                k.todo = None;
            });
        }
        if again {
            // Some stand in another place than their names say.
            lock(&self.known).build(now());
        }
        l.len()
    }

    fn read_files(&self) -> usize {
        let mut l: Vec<(i64, String, String, PathBuf)> = {
            let k = lock(&self.known);
            let new = |i: &Arc<Item>| {
                let root = k.folders.iter().find(|f| f.id == i.folder && !k.away.contains(&f.id)).map(|f| PathBuf::from(&f.path));
                let l: Vec<_> = i
                    .files
                    .iter()
                    .filter(|f| f.inside == Inside::default() && f.broken.is_empty())
                    .filter_map(|f| Some((f.added, i.id.clone(), f.id.clone(), f.way.split('/').fold(root.clone()?, |p, x| p.join(x)))))
                    .collect();
                l
            };
            k.items.values().flat_map(|k| new(&k.item)).collect()
        };
        if l.is_empty() || !(self.probe.ready)() {
            return 0;
        }
        // The newest first: that is what somebody looks for.
        l.sort_by(|a, b| b.cmp(a));
        let since = now();
        let of = l.len() as u64;
        let mut done = 0;
        for (n, (_, id, file, path)) in l.into_iter().enumerate() {
            // What came meanwhile goes first.
            if self.over.load(SeqCst) || n % 50 == 49 && lock(&self.known).items.values().any(|k| k.todo.is_some()) {
                break;
            }
            self.doing(2, Some(State { on: true, done: n as u64, of, since, words: "Reading what is in the files".into(), ..State::default() }));
            let r = (self.probe.read)(&path);
            // The disk went away: that says nothing about the film.
            if r.is_err() && !path.is_file() {
                continue;
            }
            done += 1;
            lock(&self.known).change(&id, |_, i| {
                if let Some(f) = i.files.iter_mut().find(|f| f.id == file) {
                    match r {
                        Ok(x) => {
                            let named = std::mem::take(&mut f.label);
                            f.marks.retain(|m| m.by != "file");
                            f.marks.extend(marks_of(&x));
                            f.label = label(&x, &named, true);
                            f.inside = x;
                        }
                        Err(e) => f.broken = if e.is_empty() { "It cannot be read.".into() } else { e },
                    }
                }
                i.files.sort_by_key(|f| std::cmp::Reverse(crate::build::rank(f)));
            });
        }
        self.doing(2, None);
        done
    }

    // ---- outside

    pub(crate) fn asker(self: Arc<Self>) {
        let mut wait = 60;
        while !self.over.load(SeqCst) {
            let l = if self.settings().outside { self.to_ask() } else { vec![] };
            if l.is_empty() {
                self.rest(Duration::from_secs(5));
                continue;
            }
            let (since, of) = (now(), l.len() as u64);
            let mut fault = false;
            for (n, id) in l.iter().enumerate() {
                if self.over.load(SeqCst) || !self.settings().outside {
                    break;
                }
                self.doing(1, Some(State { on: true, done: n as u64, of, since, words: "Looking up titles".into(), ..State::default() }));
                if n % 50 == 0 {
                    let many: Vec<_> = l[n..].iter().take(50).filter_map(|id| self.question(id)).filter(|q| q.3.is_empty()).map(|q| (q.0, q.1, q.2)).collect();
                    self.know.ahead(&many);
                }
                if self.ask(id).is_err() {
                    fault = true;
                    break;
                }
                // Something newer goes first.
                if n % 50 == 49 {
                    break;
                }
            }
            self.doing(1, None);
            if fault && !self.over.load(SeqCst) {
                // Nobody answers: less and less often.
                for _ in 0..wait {
                    if self.over.load(SeqCst) {
                        return;
                    }
                    std::thread::sleep(if self.quick { Duration::from_millis(5) } else { Duration::from_secs(1) });
                }
                wait = (wait * 2).min(1800);
            } else {
                wait = 60;
            }
        }
    }

    /// Titles nobody was asked about, the newest first; then those nobody knew a week ago, and the others after a month.
    fn to_ask(&self) -> Vec<String> {
        let k = lock(&self.known);
        let t = now();
        let home: Vec<&str> = k.folders.iter().filter(|f| f.kind == FolderKind::Home).map(|f| f.id.as_str()).collect();
        // Shows with an episode that is new.
        let new: std::collections::HashSet<&str> = k.items.values().filter(|x| x.asked == 0 && x.item.sort == Sort::Episode).map(|x| x.item.show.as_str()).collect();
        let mut l: Vec<(bool, i64, &str)> = k
            .items
            .values()
            .filter(|x| matches!(x.item.sort, Sort::Movie | Sort::Show) && x.todo.is_none() && x.item.sure >= 0.0 && !home.contains(&x.item.folder.as_str()))
            .filter(|x| t - x.asked > if x.source.0.is_empty() { WEEK } else { MONTH } || x.item.sort == Sort::Show && !x.source.0.is_empty() && new.contains(x.item.id.as_str()))
            .map(|x| (x.asked > 0, -x.item.added, x.item.id.as_str()))
            .collect();
        l.sort();
        l.into_iter().map(|x| x.2.to_string()).collect()
    }

    /// Name, year and numbers of a title: all that is ever sent.
    fn question(&self, id: &str) -> Option<(Sort, String, i32, BTreeMap<String, String>)> {
        let k = lock(&self.known);
        let i = &k.items.get(id)?.item;
        let l = &i.layers;
        let mut ids = l.hand.ids.clone();
        for (a, b) in l.nfo.ids.iter().chain(&l.name.ids) {
            ids.entry(a.clone()).or_insert_with(|| b.clone());
        }
        Some((i.sort, l.nfo.name.clone().or_else(|| l.name.name.clone())?, l.nfo.year.or(l.name.year).unwrap_or(0), ids))
    }

    /// An error is one of the line, not that nobody knows it.
    pub(crate) fn ask(&self, id: &str) -> Result<(), String> {
        let Some((sort, name, year, ids)) = self.question(id) else { return Ok(()) };
        let given = lock(&self.known).items.get(id).filter(|k| k.item.sure >= 2.0).map(|k| k.source.clone());
        let t = now();
        let found = match given {
            // Somebody said which one it is.
            Some((from, key)) => Some((from, key, 2.0)),
            None => self.know.best(sort, &name, year, &ids)?.map(|f| (f.from, f.key, f.sure.clamp(0.0, 1.0))),
        };
        let Some((from, key, sure)) = found else {
            lock(&self.known).change(id, |k, i| {
                (k.asked, k.source, i.sure) = (t, Default::default(), 0.0);
                i.layers.outside = Facts::default();
            });
            return Ok(());
        };
        if sure < SURE {
            lock(&self.known).change(id, |k, i| {
                (k.asked, k.source, i.sure) = (t, Default::default(), sure);
                i.layers.outside = Facts::default();
            });
            return Ok(());
        }
        let f = small(self.know.facts(sort, &from, &key)?);
        lock(&self.known).change(id, |k, i| {
            (k.asked, k.source, i.sure) = (t, (from.clone(), key.clone()), sure);
            i.layers.outside = f;
        });
        if sort == Sort::Show { self.ask_seasons(id, &from, &key) } else { Ok(()) }
    }

    fn ask_seasons(&self, show: &str, from: &str, key: &str) -> Result<(), String> {
        let seasons: Vec<(String, i32)> =
            lock(&self.known).items.values().filter(|k| k.item.sort == Sort::Season && k.item.parent == show).filter_map(|k| Some((k.item.id.clone(), k.item.layers.name.season?))).collect();
        for (id, n) in seasons {
            if self.over.load(SeqCst) {
                return Ok(());
            }
            let (s, l) = self.know.season(from, key, n)?;
            let t = now();
            let mut k = lock(&self.known);
            let own: Vec<String> = k.items.values().filter(|k| k.item.sort == Sort::Episode && k.item.parent == id).map(|k| k.item.id.clone()).collect();
            k.change(&id, |k, i| {
                (k.asked, i.sure) = (t, 1.0);
                i.layers.outside = Facts { season: None, ..small(s) };
            });
            for e in own {
                k.change(&e, |k, i| {
                    k.asked = t;
                    let f = &i.facts;
                    let (day, first, last) = (f.date.clone(), f.number, f.last.or(f.number));
                    let by_day = i.layers.name.date.is_some();
                    let fits: Vec<Facts> = l.iter().filter(|x| if by_day { x.date == day } else { x.number.is_some() && x.number >= first && x.number <= last }).cloned().collect();
                    i.sure = if fits.is_empty() { 0.0 } else { 1.0 };
                    // Its place is that of the file.
                    i.layers.outside = nfo::together(fits).map(|f| Facts { season: None, number: None, last: None, ..small(f) }).unwrap_or_default();
                });
            }
        }
        Ok(())
    }

    /// Where a file of a folder is.
    pub(crate) fn place(&self, folder: &str, way: &str) -> Option<PathBuf> {
        let k = lock(&self.known);
        let f = k.folders.iter().find(|f| f.id == folder)?;
        Some(way.split('/').fold(PathBuf::from(&f.path), |p, x| p.join(x)))
    }
}

/// Without what nobody looks at: hundreds of pictures and people would fill the memory. The rest can be asked for again.
fn small(mut f: Facts) -> Facts {
    let mut n: BTreeMap<Look, usize> = BTreeMap::new();
    f.pictures.retain(|p| {
        let n = n.entry(p.look).or_default();
        *n += 1;
        *n <= if p.look == Look::Backdrop { 5 } else { 2 }
    });
    f.people.truncate(40);
    f.tags.truncate(20);
    f.trailers.truncate(4);
    f
}

/// Chapters that are called "Intro" or "Credits".
pub fn marks_of(i: &Inside) -> Vec<Mark> {
    let what = |n: &str| {
        let n = n.trim().to_lowercase();
        Some(match n.trim_end_matches(|c: char| c.is_ascii_digit() || c == ' ') {
            "intro" | "introduction" | "opening" | "opening credits" | "opening titles" | "main titles" | "op" | "title sequence" => "intro",
            "recap" | "previously" | "previously on" | "last time" => "recap",
            "credits" | "end credits" | "closing credits" | "ending" | "ed" | "outro" | "end titles" => "credits",
            "preview" | "next time" | "next episode" | "next" => "preview",
            "advert" | "adverts" | "advertisement" | "commercial" | "commercials" => "advert",
            _ => return None,
        })
    };
    let end = |n: usize| i.chapters.get(n + 1).map_or(i.ms, |c| c.ms);
    i.chapters.iter().enumerate().filter_map(|(n, c)| Some(Mark { what: what(&c.name)?.into(), from: c.ms, to: end(n), by: "file".into() })).filter(|m| m.to > m.from + 1000).collect()
}

#[allow(dead_code)]
pub(crate) fn is_unsure(k: &Kept) -> bool {
    matches!(k.item.sort, Sort::Movie | Sort::Show) && k.asked > 0 && (0.0..SURE).contains(&k.item.sure)
}
