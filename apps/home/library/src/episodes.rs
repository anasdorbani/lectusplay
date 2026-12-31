//! The episodes of podcasts as files: fetched when somebody plays or keeps one, the newest by themselves when the admin likes that, and cleared away when there are too many.

use crate::casts::{Fetch, Got, place};
use crate::feed::Episode;
use crate::hand::Said;
use crate::podcasts::milli;
use crate::{Done, Library, Sort, lock, now, reach};
use std::collections::{BTreeSet, HashSet};
use std::fs;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering::SeqCst;
use std::time::{Duration, Instant};

const NOT_THERE: &str = "This episode is not there any more.";
const FULL: &str = "There is no room for more episodes. Keep fewer of them, or raise the limit for podcasts.";
/// Room is looked for so much at a time while an episode comes.
const STEP: u64 = 32 << 20;
/// One that somebody played in the last hours is not cleared away.
const RECENT: i64 = 6 * 3600;
/// Less than this in a minute is no answer.
const SLOW: u64 = 200 << 10;
/// So much of a disk stays free.
const LEAVE: u64 = 1 << 30;
/// How long half an episode is kept, for going on with it.
const HALF: Duration = Duration::from_secs(2 * 86_400);

fn half(id: &str) -> String {
    format!(".{}.new", &id[..8])
}
fn no_room(_: std::io::Error) -> String {
    "The episode could not be written. Is the disk full?".into()
}

impl Library {
    /// Somebody wants to hear this episode: it comes next. Ask [`Library::episode`] how far it is. Call it each time one begins to play, so that it is not cleared away meanwhile.
    pub fn fetch_episode(&self, id: &str) -> Result<Fetch, String> {
        self.want_episode(id, true)
    }
    fn want_episode(&self, id: &str, soon: bool) -> Result<Fetch, String> {
        let i = self.item(id).ok().filter(|i| i.sort == Sort::PodcastEpisode).ok_or(NOT_THERE)?;
        if self.cast(&i.parent, |c| c.got.get_mut(&i.id).map(|g| g.used = milli())).ok_or(NOT_THERE)?.is_some() {
            return Ok(Fetch::Here);
        }
        if !self.settings().outside {
            return Err("Asking outside is switched off.".into());
        }
        lock(&self.pods.failed).remove(&i.id);
        {
            let mut l = lock(&self.pods.wanted);
            if lock(&self.pods.comes).as_ref().is_none_or(|c| c.0 != i.id) {
                let had = l.iter().position(|x| *x == i.id);
                if soon {
                    had.map(|n| l.remove(n));
                    l.push_front(i.id.clone());
                } else if had.is_none() {
                    l.push_back(i.id.clone());
                }
            }
        }
        self.pods.bell.notify_all();
        Ok(self.episode(&i.id))
    }
    /// `who` keeps an episode, or does not any more. While somebody keeps it, it is not cleared away; it is fetched when it is not here.
    pub fn keep_episode(&self, id: &str, who: &str, on: bool) -> Done {
        let i = self.item(id).ok().filter(|i| i.sort == Sort::PodcastEpisode).ok_or(NOT_THERE)?;
        if who.is_empty() || who.len() > 100 {
            return Err("Nobody is named.".into());
        }
        let mut l = lock(&self.known).hand.keep.get(&i.id).cloned().unwrap_or_default();
        if on == l.contains(who) {
            return Ok(());
        }
        if on {
            let most = self.settings().podcast_most as usize;
            if l.is_empty() && lock(&self.known).hand.keep.len() >= most {
                return Err(FULL.into());
            }
            l.insert(who.into());
        } else {
            l.remove(who);
        }
        lock(&self.known).hand.say(Said::Keep(i.id.clone(), l))?;
        if on {
            // Kept is kept, also when it cannot be fetched now.
            let _ = self.want_episode(&i.id, false);
        }
        Ok(())
    }
    /// Who keeps it.
    pub fn keepers(&self, id: &str) -> BTreeSet<String> {
        lock(&self.known).hand.keep.get(&id.replace('-', "").to_lowercase()).cloned().unwrap_or_default()
    }
    /// All episodes that they keep.
    pub fn kept(&self, who: &str) -> Vec<String> {
        lock(&self.known).hand.keep.iter().filter(|x| x.1.contains(who)).map(|x| x.0.clone()).collect()
    }
    /// A person is gone from the home: they keep nothing any more.
    pub fn forget_keeper(&self, who: &str) -> Done {
        let mut k = lock(&self.known);
        let l: Vec<(String, BTreeSet<String>)> = k.hand.keep.iter().filter(|x| x.1.contains(who)).map(|(e, l)| (e.clone(), l.iter().filter(|w| *w != who).cloned().collect())).collect();
        l.into_iter().try_for_each(|(e, l)| k.hand.say(Said::Keep(e, l)))
    }

    // ---- fetching

    pub(crate) fn episoder(self: Arc<Self>) {
        while !self.over.load(SeqCst) {
            let next = {
                let mut l = lock(&self.pods.wanted);
                let id = l.pop_front();
                // While the list is locked, so that somebody who asks finds it in one of the two.
                if let Some(id) = &id {
                    *lock(&self.pods.comes) = Some((id.clone(), 0, 0));
                }
                id
            };
            let (id, asked) = match next {
                Some(id) => (id, true),
                None => match self.by_itself() {
                    Some(id) => (id, false),
                    None => {
                        self.pods.rest(if self.quick { 20 } else { 2000 }, true);
                        continue;
                    }
                },
            };
            let r = self.bring_episode(&id, asked);
            if let Err(e) = r
                && !self.over.load(SeqCst)
            {
                self.fails(&id, e);
            }
            *lock(&self.pods.comes) = None;
            self.news();
        }
    }
    /// One of the newest that is not here and never came by itself before.
    fn by_itself(&self) -> Option<String> {
        let s = self.settings();
        if !s.outside || s.podcast_newest == 0 {
            return None;
        }
        let id = {
            let k = lock(&self.known);
            // One that did not work is tried again when its feed was asked the next time.
            let failed = lock(&self.pods.failed);
            let good = |c: &crate::casts::Cast, id: &str| !c.got.contains_key(id) && !c.once.contains(id) && !failed.contains_key(id);
            let new = |c: &crate::casts::Cast| c.feed.episodes.iter().take(s.podcast_newest as usize).find(|e| good(c, &e.id)).map(|e| e.id.clone());
            k.podcasts.iter().filter(|c| !c.dir.is_empty()).find_map(new)?
        };
        *lock(&self.pods.comes) = Some((id.clone(), 0, 0));
        Some(id)
    }

    fn bring_episode(&self, id: &str, asked: bool) -> Done {
        let cast = lock(&self.known).podcasts.iter().find(|c| c.feed.episodes.iter().any(|e| e.id == id)).map(|c| c.sub.id.clone()).ok_or(NOT_THERE)?;
        self.name_folder(&cast);
        let (sub, e, way) = {
            let k = lock(&self.known);
            let has = |c: &&crate::casts::Cast| c.feed.episodes.iter().any(|e| e.id == id);
            let c = k.podcasts.iter().find(has).ok_or(NOT_THERE)?;
            if c.got.contains_key(id) {
                return Ok(());
            }
            let e = c.feed.episodes.iter().find(|e| e.id == id).ok_or(NOT_THERE)?;
            (c.sub.clone(), e.clone(), c.way(e))
        };
        let root = self.root(&sub.folder).ok_or("The disk with the podcasts is not there.")?;
        let near = if sub.typed { sub.url.as_str() } else { "" };
        let to = place(&root, &way);
        let new = to.with_file_name(half(id));
        let mut mark = lock(&self.known).podcasts.iter().find(|c| c.sub.id == cast).and_then(|c| c.halves.get(id).cloned()).unwrap_or_default();
        let (mut again, mut tries) = (0, 0);
        let size = loop {
            let had = if mark.is_empty() { 0 } else { fs::metadata(&new).map_or(0, |m| m.len()) };
            match self.pour(&e, near, &new, (had, &mut mark), asked) {
                Ok(n) => break n,
                Err((why, half)) => {
                    let got = fs::metadata(&new).map_or(0, |m| m.len());
                    // Only what has a mark can be gone on with, and only while something comes.
                    let keep = half && got > 0 && !mark.is_empty();
                    self.cast(&cast, |c| if keep { c.halves.insert(id.into(), mark.clone()) } else { c.halves.remove(id) });
                    if !keep {
                        let _ = fs::remove_file(&new);
                    }
                    again = if got > had { 0 } else { again + 1 };
                    tries += 1;
                    // What was here may be of another file: then all of it once more.
                    if !keep && had == 0 || again > 2 || tries > 8 || self.over.load(SeqCst) {
                        return Err(why);
                    }
                    if !keep {
                        mark.clear();
                        continue;
                    }
                    self.pause(5 << (2 * again));
                }
            }
        };
        fs::rename(&new, &to).map_err(no_room)?;
        let got = Got { way, size, changed: changed(&to), added: now(), used: if asked { milli() } else { 0 } };
        let there = self.cast(&sub.id, |c| {
            c.got.insert(id.into(), got.clone());
            c.halves.remove(id);
            c.new = true;
            if !asked {
                c.once.insert(id.into());
            }
        });
        if there.is_none() {
            // Nobody follows it any more.
            self.clear(&sub.folder, [got.way.as_str()].into_iter());
            return Err(NOT_THERE.into());
        }
        self.casts_again();
        Ok(())
    }

    /// Seconds, but not when Home ends.
    fn pause(&self, seconds: i64) {
        let end = Instant::now() + Duration::from_millis(self.span(seconds) as u64);
        while Instant::now() < end && !self.over.load(SeqCst) {
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    /// Fetches the file, or the rest of it when so much is here. Gives its size; otherwise why not, and whether it is worth going on with what is here.
    /// `mark`: how its server knows that it is the same file still.
    fn pour(&self, e: &Episode, near: &str, new: &Path, (had, mark): (u64, &mut String), asked: bool) -> Result<u64, (String, bool)> {
        let no = |w: String| (w, false);
        let head = if had > 0 { vec![("If-Range".to_string(), mark.clone())] } else { vec![] };
        let range = if had > 0 { format!("bytes={had}-") } else { String::new() };
        // Not reached at all: what is here stays.
        let mut p = reach::ask(&e.url, &head, &range, &[near, &self.pods.far], &self.pods.cancel).map_err(|w| (w, true))?;
        let begins = |r: &str| r.trim().strip_prefix("bytes ")?.split('-').next()?.trim().parse::<u64>().ok();
        let from = match p.code {
            200 => 0,
            206 if had > 0 && begins(p.head("content-range")) == Some(had) => had,
            // It is another file now.
            206 | 416 => return Err(no("The episode broke off.".into())),
            n => return Err((format!("The server of this podcast said {n}."), n >= 500 || n == 429)),
        };
        // A page that says "sign in" is no episode.
        let kind = p.head("content-type").to_lowercase();
        if kind.starts_with("text/") || kind.contains("html") || kind.contains("json") || kind.contains("xml") {
            return Err(no("The server of this podcast sent a page and not the episode.".into()));
        }
        // A weak mark says only that it is much the same, which is not enough here.
        let sure = Some(p.head("etag").trim()).filter(|t| t.starts_with('"')).unwrap_or(p.head("last-modified").trim());
        // Behind a redirect nobody is told of the mark, so it is looked at here, too.
        if from > 0 && sure != mark {
            return Err(no("The episode broke off.".into()));
        }
        *mark = Some(sure).filter(|m| m.len() < 500 && m.bytes().all(|b| (b' '..0x7f).contains(&b))).unwrap_or("").into();
        let said = p.head("content-length").parse::<u64>().map_or(0, |n| n.saturating_add(from));
        let mut room = said.max(1);
        let dir = new.parent().unwrap_or(new);
        fs::create_dir_all(dir).map_err(|e| no(no_room(e)))?;
        self.make_room(room, asked).and_then(|()| self.has_space(dir, room - from.min(room))).map_err(no)?;
        let mut f = fs::OpenOptions::new().create(true).write(true).truncate(from == 0).open(new).map_err(|e| no(no_room(e)))?;
        f.seek(SeekFrom::Start(from)).map_err(|e| no(no_room(e)))?;
        let (mut b, mut done, mut since) = (vec![0; 256 << 10], from, (Instant::now(), from));
        loop {
            let n = match p.read(&mut b) {
                Ok(0) => break,
                Ok(n) => n,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => return Err(("The episode broke off.".into(), true)),
            };
            done += n as u64;
            if done > room {
                room = done + STEP;
                self.make_room(room, asked).and_then(|()| self.has_space(dir, STEP)).map_err(no)?;
            }
            f.write_all(&b[..n]).map_err(|e| no(no_room(e)))?;
            *lock(&self.pods.comes) = Some((e.id.clone(), done, said));
            if since.0.elapsed() > Duration::from_secs(60) {
                if done - since.1 < SLOW {
                    return Err(("The episode comes too slowly.".into(), true));
                }
                since = (Instant::now(), done);
            }
        }
        if done == 0 {
            return Err(no("The episode is empty.".into()));
        }
        f.sync_all().map_err(|e| no(no_room(e)))?;
        Ok(done)
    }
    /// The disk never becomes full because of episodes.
    fn has_space(&self, dir: &Path, more: u64) -> Done {
        match fs4::available_space(dir) {
            Ok(n) if n < more.saturating_add(LEAVE) => Err("The disk is nearly full, so no more episodes are fetched.".into()),
            // A disk that does not say it is tried.
            _ => Ok(()),
        }
    }

    /// Clears away until one of this size fits: first what came by itself and nobody played, then what was played longest ago. Never what somebody keeps or plays now.
    /// What comes by itself takes only the place of what came by itself.
    fn make_room(&self, size: u64, asked: bool) -> Done {
        let s = self.settings();
        let (most, room) = (s.podcast_most as usize, s.podcast_gb as u64 * 1_000_000_000);
        let recent = milli() - self.span(RECENT);
        let (mut count, mut all, mut l) = (0, 0, vec![]);
        {
            let k = lock(&self.known);
            for c in &k.podcasts {
                for (id, g) in &c.got {
                    (count, all) = (count + 1, all + g.size);
                    if !k.hand.keep.contains_key(id) && (g.used == 0 || asked && g.used < recent) {
                        l.push((g.used, g.added, id.clone(), c.sub.id.clone(), g.size));
                    }
                }
            }
        }
        l.sort();
        let one = (size > 0) as usize;
        let mut go = vec![];
        for x in l {
            if count + one <= most && all + size <= room {
                break;
            }
            (count, all) = (count - 1, all - x.4);
            go.push((x.3, x.2));
        }
        if size > 0 && (count + one > most || all + size > room) {
            // Then nothing is lost for it either.
            return Err(FULL.into());
        }
        for (cast, id) in &go {
            if let Some(Some((folder, g))) = self.cast(cast, |c| {
                c.new = true;
                Some((c.sub.folder.clone(), c.got.remove(id)?))
            }) {
                self.clear(&folder, [g.way.as_str()].into_iter());
            }
        }
        if !go.is_empty() {
            self.casts_again();
        }
        Ok(())
    }

    // ---- the files

    fn root(&self, folder: &str) -> Option<PathBuf> {
        self.folders().into_iter().find(|f| f.id == folder).map(|f| PathBuf::from(f.path)).filter(|p| p.is_dir())
    }
    /// Deletes episodes, and folders that are empty then.
    pub(crate) fn clear<'a>(&self, folder: &str, ways: impl Iterator<Item = &'a str>) {
        let Some(root) = self.root(folder) else { return };
        for w in ways.filter(|w| w.contains('/')) {
            let p = place(&root, w);
            let _ = fs::remove_file(&p);
            if let Some(d) = p.parent().filter(|d| *d != root) {
                let _ = fs::remove_dir(d);
            }
        }
    }
    /// What is in the folders: somebody may have deleted an episode, and one may be there that nobody remembers. Then the limits, which may have become smaller.
    pub(crate) fn look_at_episodes(&self) {
        let l: Vec<(String, String, String, HashSet<String>)> =
            lock(&self.known).podcasts.iter().filter(|c| !c.dir.is_empty()).map(|c| (c.sub.id.clone(), c.sub.folder.clone(), c.dir.clone(), c.got.values().map(|g| g.way.clone()).collect())).collect();
        let mut other = false;
        for (cast, folder, dir, ways) in l {
            let Some(root) = self.root(&folder) else { continue };
            let there: Vec<(String, PathBuf)> = fs::read_dir(place(&root, &dir)).into_iter().flatten().flatten().filter_map(|e| Some((e.file_name().into_string().ok()?, e.path()))).collect();
            let mut good: Vec<String> = lock(&self.known).podcasts.iter().filter(|c| c.sub.id == cast).flat_map(|c| c.halves.keys()).map(|id| half(id)).collect();
            let old = |p: &Path| fs::metadata(p).ok().and_then(|m| m.modified().ok()?.elapsed().ok()).is_some_and(|t| t > HALF);
            good.retain(|n| !there.iter().any(|(t, p)| t == n && old(p)));
            good.extend(lock(&self.pods.comes).as_ref().map(|c| half(&c.0)));
            // Left by a kill, or by one nobody wants any more.
            for (_, p) in there.iter().filter(|(n, _)| n.starts_with('.') && n.ends_with(".new") && !good.contains(n)) {
                let _ = fs::remove_file(p);
            }
            let gone: Vec<&String> = ways.iter().filter(|w| !place(&root, w).is_file()).collect();
            let strays: Vec<(&String, &PathBuf)> = there.iter().filter(|(n, _)| !n.starts_with('.') && !ways.contains(&format!("{dir}/{n}"))).map(|(n, p)| (n, p)).collect();
            if gone.is_empty() && strays.is_empty() {
                continue;
            }
            other |= self
                .cast(&cast, |c| {
                    let n = c.got.len();
                    c.got.retain(|_, g| !gone.contains(&&g.way) || place(&root, &g.way).is_file());
                    let mut new = c.got.len() != n;
                    for (name, path) in strays {
                        // "2025-03-04 Fog [1a2b3c4d].mp3"
                        let Some(id) = name.rsplit_once(" [").and_then(|x| x.1.split_once("].")).map(|x| x.0).filter(|i| i.len() == 8) else { continue };
                        let Some(e) = c.feed.episodes.iter().find(|e| e.id.starts_with(id) && !c.got.contains_key(&e.id)) else { continue };
                        let Some(size) = fs::metadata(path).ok().filter(|m| m.is_file() && m.len() > 0).map(|m| m.len()) else { continue };
                        c.got.insert(e.id.clone(), Got { way: format!("{dir}/{name}"), size, changed: changed(path), added: changed(path), used: 0 });
                        new = true;
                    }
                    c.new |= new;
                    new
                })
                .unwrap_or(false);
        }
        if other {
            self.casts_again();
            self.news();
        }
        let _ = self.make_room(0, true);
    }
}

fn changed(p: &Path) -> i64 {
    fs::metadata(p).ok().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as i64)
}
