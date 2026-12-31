//! What is done after the names, in the background: NFO files and what is in a file in one thread, what is known outside in another.

use crate::build::label;
use crate::known::{Kept, Known};
use crate::tags::{self, Tags};
use crate::{FolderKind, Item, Layer, Library, Mark, State, lock, names, nfo, now, write};
use lectusplay_convert::Inside;
use lectusplay_know::{Facts, Look, Sort};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering::SeqCst;
use std::time::{Duration, Instant};

const WEEK: i64 = 7 * 86_400;
const MONTH: i64 = 30 * 86_400;
/// From here on nobody has to be asked.
pub const SURE: f32 = 0.75;

/// See `Kept::place`.
type Place = (i32, i32, i32);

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
            let wrote = self.write_nfos();
            if nfos + files + wrote == 0 {
                self.rest(Duration::from_millis(if self.quick {
                    50
                } else if self.settings().nfo {
                    5000
                } else {
                    30_000
                }));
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
            let own = read.as_deref().filter(|b| write::is_ours(b)).map(|b| write::ours(b, *sort));
            let ours = own.is_some();
            let mut f = own.unwrap_or_else(|| {
                let l = read.map(|b| nfo::read(&b, *sort)).unwrap_or_default();
                if *sort == Sort::Episode { nfo::together(l) } else { l.into_iter().next() }.unwrap_or_default()
            });
            let mut known = lock(&self.known);
            if ours {
                // What this library wrote itself says nothing new to it. For one that begins again it does, but not what it was told already.
                let Some(k) = known.items.get_mut(id) else { continue };
                if k.nfo > 0 {
                    (k.nfo, k.todo) = (*stamp, None);
                    known.dirty_items.insert(id.clone());
                    continue;
                }
                if let (Ok(serde_json::Value::Object(mut o)), told) = (serde_json::to_value(&f), write::fields(&k.item.layers.hand)) {
                    o.retain(|k, _| !told.contains(k));
                    f = serde_json::from_value(o.into()).unwrap_or_default();
                }
            }
            // Somebody said that it is another title than the one the file speaks of.
            if known.hand.is_other(id, &f) {
                f = Facts::default();
            }
            known.change(id, |k, i| {
                f.pictures.splice(0..0, i.layers.nfo.pictures.drain(..).filter(|p| crate::beside::is_beside(&p.at)));
                // Another number, another question.
                if !f.ids.is_empty() && f.ids != i.layers.nfo.ids && matches!(sort, Sort::Movie | Sort::Show) && i.sure >= 0.0 {
                    k.asked = 0;
                }
                let n = &i.layers.name;
                again |= *sort == Sort::Episode && (f.season.is_some() && f.season != n.season || f.number.is_some() && f.number != n.number);
                i.layers.nfo = f.into();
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
        // The first says whether it is a film: those are read before all songs.
        let mut l: Vec<(bool, i64, String, String, PathBuf)> = {
            let k = lock(&self.known);
            let new = |i: &Arc<Item>| {
                let root = |f: &str| k.folders.iter().find(|x| x.id == f && !k.away.contains(&x.id)).map(|f| PathBuf::from(&f.path));
                let l: Vec<_> = i
                    .files
                    .iter()
                    .filter(|f| f.inside == Inside::default() && f.broken.is_empty())
                    .filter_map(|f| Some((i.sort != Sort::Song, f.added, i.id.clone(), f.id.clone(), f.way.split('/').fold(root(i.folder_of(f))?, |p, x| p.join(x)))))
                    .collect();
                l
            };
            k.items.values().flat_map(|k| new(&k.item)).collect()
        };
        let ready = !l.is_empty() && (self.probe.ready)();
        if !ready {
            // Most songs need no ffprobe.
            l.retain(|x| !x.0);
        }
        if l.is_empty() {
            return 0;
        }
        // The newest first: that is what somebody looks for.
        l.sort_by(|a, b| b.cmp(a));
        let since = now();
        let of = l.len() as u64;
        let mut done = 0;
        let mut covers = HashSet::new();
        // Albums are made of what the songs say, soon at first and then not so often.
        let (mut songs, mut built, mut pause) = (false, Instant::now(), Duration::from_secs(2));
        for (n, (film, _, id, file, path)) in l.into_iter().enumerate() {
            // What came meanwhile goes first.
            if self.over.load(SeqCst) || n % 50 == 49 && lock(&self.known).items.values().any(|k| k.todo.is_some()) {
                break;
            }
            self.doing(2, Some(State { on: true, done: n as u64, of, since, words: "Reading what is in the files".into(), ..State::default() }));
            let r = if film {
                (self.probe.read)(&path).map(|x| (x, None))
            } else {
                match self.read_song(&path, ready, &mut covers) {
                    Some(r) => r.map(|(x, t)| (x, Some(Arc::new(t)))),
                    None => continue,
                }
            };
            // The disk went away: that says nothing about the film.
            if r.is_err() && !path.is_file() {
                continue;
            }
            done += 1;
            songs |= !film;
            let mut known = lock(&self.known);
            known.change(&id, |k, i| {
                if let Some(f) = i.files.iter_mut().find(|f| f.id == file) {
                    match r {
                        Ok((x, tags)) => {
                            k.tags = tags.or(k.tags.take());
                            let named = std::mem::take(&mut f.label);
                            let hand: Vec<Mark> = f.marks.iter().filter(|m| m.by == "hand").cloned().collect();
                            f.marks.retain(|m| m.by != "file");
                            f.marks.extend(marks_of(&x));
                            f.marks = crate::build::marks(std::mem::take(&mut f.marks), Some(&hand));
                            f.label = label(&x, &named);
                            f.inside = x;
                        }
                        Err(e) => f.broken = if e.is_empty() { "It cannot be read.".into() } else { e },
                    }
                }
                i.files.sort_by_key(|f| std::cmp::Reverse(crate::build::rank(f)));
            });
            if songs && built.elapsed() > pause {
                known.build(now());
                (songs, built, pause) = (false, Instant::now(), (pause * 2).min(Duration::from_secs(60)));
            }
        }
        if songs {
            lock(&self.known).build(now());
        }
        self.doing(2, None);
        done
    }

    /// None when only ffprobe could read it and there is none.
    #[allow(clippy::type_complexity)]
    fn read_song(&self, path: &Path, ready: bool, covers: &mut HashSet<(PathBuf, String)>) -> Option<Result<(Inside, Tags), String>> {
        let Some((x, mut t)) = tags::read(path) else {
            return ready.then(|| {
                (self.probe.read)(path).map(|mut x| {
                    let t = Tags::of(&std::mem::take(&mut x.tags));
                    (x, t)
                })
            });
        };
        // Covers are large, and those of an album are all the same.
        let of = if t.album.is_empty() { path } else { path.parent().unwrap_or(path) };
        if covers.insert((of.into(), t.album.clone())) {
            t.cover = tags::cover(path).is_some();
        }
        Some(Ok((x, t)))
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
            .filter(|x| {
                (matches!(x.item.sort, Sort::Movie | Sort::Show) || x.item.sort == Sort::Collection && !x.source.0.is_empty())
                    && x.todo.is_none()
                    && x.item.sure >= 0.0
                    && !home.contains(&x.item.folder.as_str())
            })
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
        if sort == Sort::Collection {
            let Some(key) = lock(&self.known).items.get(id).map(|k| k.source.1.clone()) else { return Ok(()) };
            let got = self.know.collection(&key);
            lock(&self.known).change(id, |k, i| match got {
                Ok(f) => {
                    (k.asked, i.sure) = (now(), 1.0);
                    i.layers.outside = small(f).into();
                }
                // Not worth holding up the films: once more tomorrow.
                Err(_) => k.asked = now() - MONTH + 86_400,
            });
            return Ok(());
        }
        let said = |k: &Known| k.hand.matches.get(id).map(|m| (m.1.clone(), m.2.clone()));
        let before = said(&lock(&self.known));
        // Unless a person said something else in the meantime.
        let keep = |source: (String, String), sure: f32, f: Facts| {
            let mut k = lock(&self.known);
            let same = said(&k) == before;
            if same {
                k.change(id, |k, i| {
                    (k.asked, k.source, i.sure) = (now(), source, sure);
                    i.layers.outside = f.into();
                });
            }
            same
        };
        let given = lock(&self.known).hand.chosen(id);
        let found = match given {
            // Somebody said which one it is.
            Some((from, key)) => Some((from, key, 1.0)),
            None => self.know.best(sort, &name, year, &ids)?.map(|f| (f.from, f.key, f.sure.clamp(0.0, 1.0))),
        };
        let Some((from, key, sure)) = found else {
            keep(Default::default(), 0.0, Facts::default());
            return Ok(());
        };
        if sure < SURE {
            keep(Default::default(), sure, Facts::default());
            return Ok(());
        }
        let f = small(self.know.facts(sort, &from, &key)?);
        let kept = keep((from.clone(), key.clone()), sure, f);
        if kept && sort == Sort::Show { self.ask_seasons(id, &from, &key) } else { Ok(()) }
    }

    /// Finds the season and number of files that count from the first of all seasons.
    fn place_absolute(&self, show: &str, from: &str, key: &str) -> Result<(), String> {
        let all: Vec<(String, i32, Option<Place>)> = {
            let k = lock(&self.known);
            let kind = |id: &str| k.folders.iter().find(|f| f.id == id).map(|f| f.kind).unwrap_or_default();
            let number = |x: &Item| {
                let f = x.files.first()?;
                let (dir, name) = crate::tree::split(&f.way);
                let above: Vec<String> = dir.split('/').filter(|a| !a.is_empty()).map(Into::into).collect();
                names::episode(&above, lectusplay_core::folder::split_name(name).0, kind(x.folder_of(f)) == FolderKind::Shows).filter(|e| e.absolute).map(|e| e.number)
            };
            k.items.values().filter(|x| x.item.sort == Sort::Episode && x.item.show == show).filter_map(|x| Some((x.item.id.clone(), number(&x.item)?, x.place))).collect()
        };
        let Some(most) = all.iter().map(|x| x.1).max() else { return Ok(()) };
        // All episodes there are, in their order.
        let mut l: Vec<(i32, i32)> = vec![];
        for season in 1..200 {
            if self.over.load(SeqCst) {
                return Ok(());
            }
            if l.len() >= most as usize {
                break;
            }
            let mut n: Vec<i32> = self.know.season(from, key, season)?.1.iter().filter_map(|e| e.number).collect();
            n.sort();
            n.dedup();
            if n.is_empty() {
                break;
            }
            l.extend(n.into_iter().map(|e| (season, e)));
        }
        let mut k = lock(&self.known);
        let mut other = false;
        for (id, n, was) in all {
            let place = l.get(n.max(1) as usize - 1).filter(|p| p.0 > 1).map(|p| (n, p.0, p.1));
            if place != was {
                other = true;
                k.change(&id, |k, _| k.place = place);
            }
        }
        if other {
            k.build(now());
        }
        Ok(())
    }

    fn ask_seasons(&self, show: &str, from: &str, key: &str) -> Result<(), String> {
        self.place_absolute(show, from, key)?;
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
                i.layers.outside = Layer::from(Facts { season: None, ..small(s) });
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
                    i.layers.outside = nfo::together(fits).map(|f| Facts { season: None, number: None, last: None, ..small(f) }).unwrap_or_default().into();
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
pub fn small(mut f: Facts) -> Facts {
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
