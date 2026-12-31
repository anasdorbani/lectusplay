//! What is in the files, one after the other in the background: films by ffprobe, and songs, photos and books mostly by this program itself.

use crate::build::label;
use crate::tags::{self, Tags};
use crate::tree::{entry, hex, split};
use crate::{Event, File, FolderKind, Item, Library, Mark, More, Part, Shot, State, lock, now, pages, photos};
use lectusplay_convert::{Inside, glance, only_glanced};
use lectusplay_core::folder::split_name;
use lectusplay_know::Sort;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering::SeqCst;
use std::time::{Duration, Instant};

struct Todo {
    /// Read already, but without ffmpeg.
    glanced: bool,
    /// Films and episodes come before all others.
    film: bool,
    added: i64,
    item: String,
    file: String,
    sort: Sort,
    path: PathBuf,
    /// The rest of an audiobook or a film, with the numbers of the files.
    parts: Vec<(String, PathBuf)>,
}
#[derive(Default)]
struct Read {
    inside: Inside,
    tags: Option<Tags>,
    shot: Option<Shot>,
    parts: Vec<Part>,
    /// The same of a film.
    rest: Vec<(String, Result<Inside, String>)>,
}

impl Library {
    pub(crate) fn read_files(&self) -> usize {
        let mut l = self.unread();
        let ready = !l.is_empty() && (self.probe.ready)();
        if !ready {
            // Most of the others need no ffprobe, and of a film its first lines say enough to play it.
            l.retain(|x| !x.glanced);
        }
        if l.is_empty() {
            self.tell_new();
            return 0;
        }
        // The newest first: that is what somebody looks for.
        l.sort_by(|a, b| (b.film, b.added, &b.item, &b.file).cmp(&(a.film, a.added, &a.item, &a.file)));
        let (since, of) = (now(), l.len() as u64);
        let mut done = 0;
        let mut covers = HashSet::new();
        // Albums are made of what the songs say, soon at first and then not so often.
        let (mut again, mut built, mut pause) = (false, Instant::now(), Duration::from_secs(2));
        for (n, x) in l.into_iter().enumerate() {
            // What came meanwhile goes first.
            if self.over.load(SeqCst) || n % 50 == 49 && lock(&self.known).items.values().any(|k| k.todo.is_some()) {
                break;
            }
            self.doing(2, Some(State { on: true, done: n as u64, of, since, words: "Reading what is in the files".into(), ..State::default() }));
            let r = match x.sort {
                Sort::Song => self.read_song(&x.path, ready, &mut covers),
                Sort::Photo => Some(photos::read(&x.path).map(|(inside, s)| Read { inside, shot: Some(s), ..Read::default() }).ok_or("This is no photo LectusPlay can read.".into())),
                Sort::Book => Some(pages::read(&x.path).map(|(inside, t)| Read { inside, tags: Some(t), ..Read::default() }).ok_or("This is no book LectusPlay can read.".into())),
                Sort::AudioBook => self.read_audiobook(&x, ready),
                // The feed says what it is called; only ffprobe finds the chapters.
                Sort::PodcastEpisode if ready => Some((self.probe.read)(&x.path).map(|inside| Read { inside: Inside { tags: vec![], ..inside }, ..Read::default() })),
                Sort::PodcastEpisode => tags::read(&x.path).map(|(inside, _)| Ok(Read { inside, ..Read::default() })),
                _ if !ready => glance(&x.path).map(|inside| {
                    let rest = x.parts.iter().filter_map(|(id, p)| Some((id.clone(), Ok(glance(p)?))));
                    Ok(Read { inside, rest: rest.collect(), ..Read::default() })
                }),
                _ => Some((self.probe.read)(&x.path).map(|inside| {
                    let rest = x.parts.iter().filter(|p| p.1.is_file()).map(|(id, p)| (id.clone(), (self.probe.read)(p)));
                    Read { inside, rest: rest.collect(), ..Read::default() }
                })),
            };
            let Some(r) = r else { continue };
            // The disk went away: that says nothing about the film.
            if r.is_err() && !x.path.is_file() {
                continue;
            }
            done += 1;
            again |= !x.film && x.sort != Sort::PodcastEpisode;
            let mut known = lock(&self.known);
            known.change(&x.item, |k, i| {
                let first = i.files.first().is_some_and(|f| f.id == x.file);
                let Some(f) = i.files.iter_mut().find(|f| f.id == x.file) else { return };
                let r = match r {
                    Ok(r) => r,
                    Err(e) => {
                        f.broken = if e.is_empty() { "It cannot be read.".into() } else { e };
                        return;
                    }
                };
                // Of a book as EPUB and PDF the EPUB counts.
                if let Some(t) = r.tags.filter(|_| first || k.tags.is_none()) {
                    k.tags = Some(Arc::new(t));
                }
                if r.shot.is_some() || !r.parts.is_empty() {
                    i.more = Some(Box::new(More { photo: r.shot.map(Box::new), parts: r.parts, ..More::default() }));
                }
                let mut inside = r.inside;
                // Where a video was made is nobody's business but that of who has the file.
                inside.tags.retain(|t| !t.0.contains("location") && !t.0.contains("gps"));
                let named = std::mem::take(&mut f.label);
                let hand: Vec<Mark> = f.marks.iter().filter(|m| m.by == "hand").cloned().collect();
                f.marks.retain(|m| m.by != "file");
                if x.film {
                    f.marks.extend(crate::work::marks_of(&inside));
                }
                f.marks = crate::build::marks(std::mem::take(&mut f.marks), Some(&hand));
                f.label = label(&inside, &named);
                f.inside = inside;
                for (id, r2) in r.rest {
                    if let Some(p) = f.rest.iter_mut().find(|p| p.id == id) {
                        p.broken = r2.is_err();
                        p.inside = Inside { tags: vec![], ..r2.unwrap_or_default() };
                    }
                }
                if x.film {
                    crate::build::tell_apart(&mut i.files);
                    i.files.sort_by_key(|f| std::cmp::Reverse(crate::build::rank(f)));
                }
            });
            if again && built.elapsed() > pause {
                known.build(now());
                (again, built, pause) = (false, Instant::now(), (pause * 2).min(Duration::from_secs(60)));
            }
        }
        if again {
            lock(&self.known).build(now());
        }
        self.doing(2, None);
        self.tell_new();
        done
    }

    fn unread(&self) -> Vec<Todo> {
        let k = lock(&self.known);
        let roots: HashMap<&str, (&str, FolderKind)> = k.folders.iter().filter(|f| !k.away.contains(&f.id)).map(|f| (f.id.as_str(), (f.path.as_str(), f.kind))).collect();
        let new = |i: &Arc<Item>| -> Vec<Todo> {
            let open = |f: &&File| f.inside == Inside::default() || only_glanced(&f.inside) || f.rest.iter().any(|r| r.inside == Inside::default() && !r.broken);
            let all = i.files.iter().filter(|f| f.broken.is_empty()).filter(open);
            all.filter_map(|f| {
                let (root, kind) = *roots.get(i.folder_of(f))?;
                let at = |w: &str| w.split('/').fold(PathBuf::from(root), |p, x| p.join(x));
                let film = match i.sort {
                    Sort::Song | Sort::Photo | Sort::Book | Sort::AudioBook | Sort::PodcastEpisode => false,
                    Sort::Video => kind != FolderKind::Photos,
                    _ => true,
                };
                let part = |w: &String| Some((hex(&entry(k.trees.get(i.folder_of(f))?, w)?.id), at(w)));
                let parts = if i.sort == Sort::AudioBook || !f.rest.is_empty() { f.parts.iter().filter_map(part).collect() } else { vec![] };
                Some(Todo { glanced: only_glanced(&f.inside), film, added: f.added, item: i.id.clone(), file: f.id.clone(), sort: i.sort, path: at(&f.way), parts })
            })
            .collect()
        };
        k.items.values().flat_map(|k| new(&k.item)).collect()
    }

    /// None when only ffprobe could read it and there is none.
    fn read_song(&self, path: &Path, ready: bool, covers: &mut HashSet<(PathBuf, String)>) -> Option<Result<Read, String>> {
        let Some((inside, mut t)) = tags::read(path) else {
            return ready.then(|| self.probed(path));
        };
        // Covers are large, and those of an album are all the same.
        let of = if t.album.is_empty() { path } else { path.parent().unwrap_or(path) };
        if covers.insert((of.into(), t.album.clone())) {
            t.cover = tags::cover(path).is_some();
        }
        Some(Ok(Read { inside, tags: Some(t), ..Read::default() }))
    }
    fn probed(&self, path: &Path) -> Result<Read, String> {
        let mut inside = (self.probe.read)(path)?;
        let tags = Some(Tags::of(&std::mem::take(&mut inside.tags)));
        Ok(Read { inside, tags, ..Read::default() })
    }

    /// Chapters in one file are something only ffprobe reads.
    fn read_audiobook(&self, x: &Todo, ready: bool) -> Option<Result<Read, String>> {
        let own = tags::read(&x.path);
        let mut r = match own {
            Some((inside, t)) if !x.parts.is_empty() || !ready => Read { inside, tags: Some(t), ..Read::default() },
            None if !ready => return None,
            own => match self.probed(&x.path) {
                Ok(p) => Read { tags: own.map(|o| o.1).or(p.tags), ..p },
                Err(e) => match own {
                    Some((inside, t)) => Read { inside, tags: Some(t), ..Read::default() },
                    None => return Some(Err(e)),
                },
            },
        };
        let mut t = r.tags.take().unwrap_or_default();
        let chapter = |path: &Path, t: &Tags| if t.title.is_empty() || t.title == t.album { split_name(split(&path.to_string_lossy()).1).0.to_string() } else { t.title.clone() };
        if !x.parts.is_empty() {
            r.parts.push(Part { id: x.file.clone(), name: chapter(&x.path, &t), ms: r.inside.ms });
            for (id, path) in &x.parts {
                if self.over.load(SeqCst) {
                    return None;
                }
                let (ms, name) = match tags::read(path) {
                    Some((i, t)) => (i.ms, chapter(path, &t)),
                    None => ((self.probe.read)(path).map_or(0, |i| i.ms), chapter(path, &Tags::default())),
                };
                r.parts.push(Part { id: id.clone(), name, ms });
            }
        }
        // The album is the book, and the title only when there are no others.
        if !t.album.is_empty() && (!x.parts.is_empty() || t.title.is_empty() || t.track > 0) {
            t.title.clone_from(&t.album);
        } else if !x.parts.is_empty() {
            t.title.clear();
        }
        t.album.clear();
        t.track = 0;
        if !t.album_artists.is_empty() {
            t.artists = std::mem::take(&mut t.album_artists);
        }
        t.genres.retain(|g| !["audiobook", "audiobooks", "speech", "hörbuch"].contains(&g.to_lowercase().as_str()));
        t.cover = tags::cover(&x.path).is_some();
        r.tags = Some(t);
        Some(Ok(r))
    }

    /// Tells of new albums and books, when all their files were read.
    fn tell_new(&self) {
        let new: Vec<String> = {
            let k = lock(&self.known);
            let mut fresh = lock(&self.fresh);
            if fresh.is_empty() {
                return;
            }
            let has = |i: &Item| i.files.iter().any(|f| fresh.contains(&f.id));
            let items = || k.items.values().map(|k| &k.item).filter(|i| matches!(i.sort, Sort::Song | Sort::Book | Sort::AudioBook));
            if items().any(|i| has(i) && i.files.iter().any(|f| f.inside == Inside::default() && f.broken.is_empty())) {
                return;
            }
            // An album that was there before is not new because of one more song.
            let old: HashSet<&str> = items().filter(|i| i.sort == Sort::Song && !has(i)).map(|i| i.parent.as_str()).collect();
            let new: HashSet<&str> = items()
                .filter(|i| has(i) && i.files.iter().all(|f| fresh.contains(&f.id)))
                .map(|i| if i.sort == Sort::Song { i.parent.as_str() } else { i.id.as_str() })
                .filter(|i| !i.is_empty() && !old.contains(i))
                .collect();
            let mut new: Vec<String> = new.into_iter().map(String::from).collect();
            new.sort();
            fresh.clear();
            new
        };
        self.publish();
        if !new.is_empty() {
            (self.told)(Event::Added(new));
        }
    }
}
