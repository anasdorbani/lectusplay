//! Following podcasts: taking one in by its address or a list of them, and asking for new episodes as often as each feed likes.

use crate::casts::{Cast, Fetch, PodcastState, Sub, cast_id, later, pace};
use crate::feed::{self, Feed, is_web};
use crate::{Done, Event, FolderKind, Library, lock, now, reach};
use lectusplay_core::{Cancel, place_of};
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::Ordering::SeqCst;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const MOST: usize = 500;
/// Of a feed, a list and a cover.
const FEED: u64 = 30 << 20;
const LIST: usize = 4 << 20;
const COVER: u64 = 20 << 20;
const GONE: &str = "This podcast is not there any more.";
const NONE: &str = "There is no podcast at this address.";

/// What the two threads for podcasts share.
#[derive(Default)]
pub struct Pods {
    /// Tests: the place that stands in for all outside counts as far away.
    pub far: String,
    pub cancel: Cancel,
    /// Episodes that somebody wants, the next one first.
    pub wanted: Mutex<VecDeque<String>>,
    /// The one that comes now, and how much of it is here.
    pub comes: Mutex<Option<(String, u64, u64)>>,
    pub failed: Mutex<HashMap<String, String>>,
    pub bell: Condvar,
    /// One at a time writes down what is known of a podcast.
    pub disk: Mutex<()>,
}
impl Pods {
    pub fn new(far: &str) -> Pods {
        Pods { far: far.into(), ..Pods::default() }
    }
    pub fn stop(&self) {
        self.cancel.cancel();
        drop(lock(&self.wanted));
        self.bell.notify_all();
    }
    /// `wants`: not when an episode is wanted.
    pub fn rest(&self, ms: u64, wants: bool) {
        let l = lock(&self.wanted);
        if !self.cancel.is_cancelled() && !(wants && !l.is_empty()) {
            let _ = self.bell.wait_timeout(l, Duration::from_millis(ms));
        }
    }
}

/// What came of asking a feed.
#[derive(Default)]
struct Heard {
    /// None: nothing new, or it did not work.
    feed: Option<Feed>,
    same: bool,
    over: bool,
    etag: String,
    modified: String,
    /// Seconds: how long it is fresh, or how long to leave the place alone.
    wait: i64,
    trouble: String,
    /// Where the address leads for good.
    stays: Option<String>,
}

/// After so many failures in a row at a new address the old one is asked again.
const BACK: u32 = 3;

pub(crate) fn milli() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

impl Library {
    /// So many milliseconds; in tests an hour is 0.6 seconds.
    pub(crate) fn span(&self, seconds: i64) -> i64 {
        if self.quick { seconds / 6 } else { seconds * 1000 }
    }

    // ---- what people do

    /// Follows the podcast at this address, and gives its number. It is asked at once, so what is wrong is said here. `typed`: an admin typed the address, and only then may it lead into the own network.
    pub fn add_podcast(&self, folder: &str, url: &str, typed: bool) -> Result<String, String> {
        let url = self.may_follow(folder, url)?;
        let h = self.hear(&url, typed, "", "");
        let Some(f) = h.feed.as_ref() else { return Err(if h.trouble.is_empty() { NONE.into() } else { h.trouble }) };
        if f.episodes.is_empty() && f.title.is_empty() {
            return Err(NONE.into());
        }
        let id = self.follow(folder, &[(url, String::new())], typed)?.pop().ok_or("This podcast is there already.")?;
        self.learn(&id, h);
        Ok(id)
    }
    /// Follows all podcasts of an OPML file, as other programs write them. Gives how many are new; what is wrong with one stands in its `trouble`.
    pub fn add_podcasts(&self, folder: &str, opml: &[u8]) -> Result<usize, String> {
        if opml.len() > LIST {
            return Err("This list is too large.".into());
        }
        let l = feed::opml(opml);
        let first = &l.first().ok_or("There are no podcasts in this file. It has to be an OPML file.")?.0;
        match self.may_follow(folder, first) {
            Err(e) if !lock(&self.set).podcasts.iter().any(|p| p.url == *first) => return Err(e),
            _ => {}
        }
        let n = self.follow(folder, &l, false)?.len();
        self.casts_again();
        self.pods.bell.notify_all();
        Ok(n)
    }
    /// Another address for the same podcast: its episodes keep their numbers and places.
    pub fn change_podcast(&self, id: &str, url: &str, typed: bool) -> Done {
        let old = lock(&self.set).podcasts.iter().find(|p| p.id == id).cloned().ok_or(GONE)?;
        let url = if old.url == url.trim() { old.url } else { self.may_follow(&old.folder, url)? };
        let h = self.hear(&url, typed, "", "");
        if h.feed.is_none() {
            return Err(if h.trouble.is_empty() { NONE.into() } else { h.trouble });
        }
        self.moved(id, &url, typed)?;
        self.learn(id, h);
        Ok(())
    }
    /// Follows it no more. The episodes Home fetched go too, also those somebody keeps.
    pub fn remove_podcast(&self, id: &str) -> Done {
        {
            let mut s = lock(&self.set);
            let mut new = s.clone();
            new.podcasts.retain(|p| p.id != id);
            if new.podcasts.len() == s.podcasts.len() {
                return Err(GONE.into());
            }
            new.save(&self.dir)?;
            *s = new;
        }
        let cast = {
            let mut k = lock(&self.known);
            let at = k.podcasts.iter().position(|c| c.sub.id == id);
            let c = at.map(|n| k.podcasts.remove(n));
            k.build(now());
            c
        };
        if let Some(c) = cast {
            let _one = lock(&self.pods.disk);
            c.forget(&self.dir);
            self.clear(&c.sub.folder, c.got.values().map(|g| g.way.as_str()));
        }
        self.publish();
        self.save();
        Ok(())
    }
    /// All that are followed, for admins only: an address may hold a key.
    pub fn podcasts(&self) -> Vec<PodcastState> {
        let k = lock(&self.known);
        let mut l: Vec<PodcastState> = k
            .podcasts
            .iter()
            .map(|c| PodcastState {
                id: c.sub.id.clone(),
                folder: c.sub.folder.clone(),
                name: c.name().into(),
                url: c.sub.url.clone(),
                episodes: c.feed.episodes.len(),
                here: c.got.len(),
                size: c.got.values().map(|g| g.size).sum(),
                asked: c.asked,
                next: c.next / 1000,
                trouble: c.trouble.clone(),
                over: c.over,
            })
            .collect();
        l.sort_by_key(|p| crate::names::order(&p.name));
        l
    }

    // ---- what they need

    fn may_follow(&self, folder: &str, url: &str) -> Result<String, String> {
        let url = url.trim();
        // Podcast programs write "feed:" and "itpc:" for the same.
        let url = ["feed://", "itpc://", "pcast://"].iter().find_map(|s| url.strip_prefix(s)).map_or_else(|| url.strip_prefix("feed:").unwrap_or(url).to_string(), |r| format!("http://{r}"));
        if !is_web(&url) {
            return Err("The address of a podcast begins with http:// or https://.".into());
        }
        if !self.settings().outside {
            return Err("Asking outside is switched off.".into());
        }
        let s = lock(&self.set);
        if !s.folders.iter().any(|f| f.id == folder && f.kind == FolderKind::Podcasts) {
            return Err("Add a folder for podcasts first.".into());
        }
        if s.podcasts.iter().any(|p| p.url == url) {
            return Err("This podcast is there already.".into());
        }
        Ok(url)
    }
    /// Writes them down, addresses and names. Gives the numbers of those that are new. One without a name was asked already.
    fn follow(&self, folder: &str, urls: &[(String, String)], typed: bool) -> Result<Vec<String>, String> {
        let mut l = vec![];
        {
            let mut s = lock(&self.set);
            let mut new = s.clone();
            for (url, name) in urls.iter().filter(|u| is_web(&u.0)) {
                // The number of one that moved away from this address may be taken.
                let id = (0..).map(|n| cast_id(&if n == 0 { url.clone() } else { format!("{url}\n{n}") })).find(|i| !new.podcasts.iter().any(|p| p.id == *i)).unwrap_or_default();
                if new.podcasts.iter().any(|p| p.url == *url) {
                    continue;
                }
                let sub = Sub { id, folder: folder.into(), url: url.clone(), typed, since: now() };
                new.podcasts.push(sub.clone());
                let next = if name.is_empty() { milli() + self.span(3600) } else { 0 };
                l.push(Cast { sub, new: true, next, feed: Feed { title: name.clone(), ..Feed::default() }, ..Cast::default() });
            }
            if new.podcasts.len() > MOST {
                return Err(format!("LectusPlay follows at most {MOST} podcasts."));
            }
            if l.is_empty() {
                return Ok(vec![]);
            }
            new.save(&self.dir)?;
            *s = new;
        }
        let ids = l.iter().map(|c| c.sub.id.clone()).collect();
        lock(&self.known).podcasts.extend(l);
        Ok(ids)
    }
    /// To where its feed or its server says it is, and what it was before is not forgotten yet.
    fn moves(&self, sub: &Sub, to: &str, typed: bool) {
        if self.moved(&sub.id, to, typed).is_ok() {
            self.cast(&sub.id, |c| c.before = Some((sub.url.clone(), sub.typed, now())));
        }
    }
    fn moved(&self, id: &str, url: &str, typed: bool) -> Done {
        {
            let mut s = lock(&self.set);
            let mut new = s.clone();
            let p = new.podcasts.iter_mut().find(|p| p.id == id).ok_or(GONE)?;
            (p.url, p.typed) = (url.into(), typed);
            new.save(&self.dir)?;
            *s = new;
        }
        self.cast(id, |c| (c.sub.url, c.sub.typed) = (url.into(), typed));
        Ok(())
    }
    /// Changes what is known of a podcast and writes it down. None when it is gone.
    pub(crate) fn cast<T>(&self, id: &str, f: impl FnOnce(&mut Cast) -> T) -> Option<T> {
        let _one = lock(&self.pods.disk);
        let (r, c) = {
            let mut k = lock(&self.known);
            let c = k.podcasts.iter_mut().find(|c| c.sub.id == id)?;
            (f(c), c.clone())
        };
        c.save(&self.dir);
        Some(r)
    }
    /// The items again, and everybody sees them.
    pub(crate) fn casts_again(&self) {
        lock(&self.known).build(now());
        self.publish();
    }

    // ---- asking

    /// Asks for new episodes, one feed after the other, each when it is time.
    pub(crate) fn podcaster(self: Arc<Self>) {
        let mut looked: Option<Instant> = None;
        while !self.over.load(SeqCst) {
            if looked.is_none_or(|t| t.elapsed() > Duration::from_millis(self.span(600) as u64)) {
                self.look_at_episodes();
                looked = Some(Instant::now());
            }
            let due = if self.settings().outside {
                let k = lock(&self.known);
                k.podcasts.iter().filter(|c| !c.over && c.next <= milli()).min_by_key(|c| c.next).map(|c| c.sub.id.clone())
            } else {
                None
            };
            match due {
                Some(id) => self.ask_again(&id),
                None => self.pods.rest(if self.quick { 20 } else { 2000 }, false),
            }
        }
    }
    fn ask_again(&self, id: &str) {
        let Some((sub, etag, modified)) = lock(&self.known).podcasts.iter().find(|c| c.sub.id == id).map(|c| (c.sub.clone(), c.etag.clone(), c.modified.clone())) else { return };
        let mut h = self.hear(&sub.url, sub.typed, &etag, &modified);
        let taken = |to: &str| lock(&self.set).podcasts.iter().any(|p| p.url == to);
        // A redirect that is meant for good is not asked for each time, unless it takes away the lock of https.
        if let Some(to) = h.stays.take().filter(|t| (h.same || h.feed.is_some()) && *t != sub.url && !taken(t) && !(sub.url.starts_with("https:") && t.starts_with("http:"))) {
            // What an admin typed counts for that one place only.
            self.moves(&sub, &to, sub.typed && place_of(&to) == place_of(&sub.url));
        }
        // It moved: only when there is a podcast at the new place, and never into the own network.
        if let Some(to) = h.feed.as_ref().map(|f| f.moved.clone()).filter(|m| !m.is_empty() && !taken(m)) {
            let there = self.hear(&to, false, "", "");
            if there.feed.as_ref().is_some_and(|f| !f.episodes.is_empty()) {
                self.moves(&sub, &to, false);
                h = there;
            }
        }
        if !self.over.load(SeqCst) {
            self.learn(id, h);
        }
    }

    fn hear(&self, url: &str, typed: bool, etag: &str, modified: &str) -> Heard {
        let mut l = vec![("Accept".to_string(), "application/rss+xml, application/xml;q=0.9, */*;q=0.5".to_string())];
        l.extend([("If-None-Match", etag), ("If-Modified-Since", modified)].iter().filter(|h| !h.1.is_empty()).map(|(k, v)| (k.to_string(), v.to_string())));
        let near = if typed { url } else { "" };
        let bad = |trouble: String| Heard { trouble, ..Heard::default() };
        let p = match reach::ask(url, &l, "", &[near, &self.pods.far], &self.pods.cancel) {
            Ok(p) => p,
            Err(e) => return bad(e),
        };
        let head = |k: &str| Some(p.head(k).trim()).filter(|v| v.len() < 500 && v.bytes().all(|b| (b' '..0x7f).contains(&b))).unwrap_or("").to_string();
        let again = head("retry-after");
        let again = again.parse::<i64>().unwrap_or_else(|_| if again.is_empty() { 0 } else { feed::time(&again) - now() }).clamp(0, 7 * 86_400);
        let cached = head("cache-control").to_lowercase();
        let fresh = cached.split(',').find_map(|c| c.trim().strip_prefix("max-age=")?.parse::<i64>().ok()).unwrap_or(0);
        let mut h = Heard { etag: head("etag"), modified: head("last-modified"), wait: fresh, stays: p.stays.clone(), ..Heard::default() };
        match p.code {
            200 => {}
            304 => return Heard { same: true, ..h },
            410 => return Heard { over: true, ..bad("Its server says that this podcast is gone for good.".into()) },
            401 | 403 => return Heard { wait: again, ..bad("Its server does not let LectusPlay in. Is there a key missing in the address?".into()) },
            404 => return Heard { wait: again, ..bad(NONE.into()) },
            429 => return Heard { wait: again.max(3600), ..bad("Its server asks to be left alone for a while.".into()) },
            n => return Heard { wait: again, ..bad(format!("Its server said {n}.")) },
        }
        match reach::whole(p, FEED) {
            Ok(b) => h.feed = feed::read(&b),
            Err(e) => return bad(e),
        }
        if h.feed.is_none() {
            h.trouble = NONE.into();
        }
        h
    }

    /// Keeps what a feed said, and tells of new episodes.
    fn learn(&self, id: &str, h: Heard) {
        let keep = lock(&self.known).hand.keep.keys().cloned().collect::<std::collections::HashSet<_>>();
        let (t, ms) = (now(), milli());
        let got = self.cast(id, |c| {
            c.asked = t;
            let mut new = vec![];
            // One with nothing in it, where there was something before, is a mistake of its server.
            let empty = h.feed.as_ref().is_some_and(|f| f.episodes.is_empty() && !c.feed.episodes.is_empty());
            let wait = if h.same || h.feed.is_some() && !empty {
                if let Some(f) = h.feed {
                    (c.etag, c.modified) = (h.etag, h.modified);
                    new = c.take(f, |e| keep.contains(e), t);
                }
                (c.failed, c.trouble, c.over) = (0, String::new(), false);
                c.before = c.before.take().filter(|b| t - b.2 < 30 * 86_400);
                pace(&c.feed, h.wait, !c.etag.is_empty() || !c.modified.is_empty(), t)
            } else {
                c.failed += 1;
                c.over = h.over;
                c.trouble = if h.trouble.is_empty() { "There are no episodes in it now.".into() } else { h.trouble };
                later(c.failed).max(h.wait)
            };
            c.next = ms + self.span(wait);
            let back = if c.failed >= BACK { c.before.take() } else { None };
            (new, c.new, c.sub.clone(), Some(c.feed.picture.clone()).filter(|p| !p.is_empty() && *p != c.picture_of), back)
        });
        let Some((new, other, sub, picture, back)) = got else { return };
        if let Some((url, typed, _)) = back {
            let _ = self.moved(id, &url, typed);
        }
        {
            let k = lock(&self.known);
            let mut failed = lock(&self.pods.failed);
            k.podcasts.iter().filter(|c| c.sub.id == id && c.failed == 0).flat_map(|c| &c.feed.episodes).for_each(|e| drop(failed.remove(&e.id)));
        }
        if other {
            self.name_folder(id);
            self.casts_again();
        }
        if !new.is_empty() {
            (self.told)(Event::Added(new));
        }
        if let Some(url) = picture {
            let near = if sub.typed { sub.url.as_str() } else { "" };
            let b = reach::ask(&url, &[], "", &[near, &self.pods.far], &self.pods.cancel).and_then(|p| if p.code == 200 { reach::whole(p, COVER) } else { Err(String::new()) });
            // One that could not be had is tried again the next time.
            if let Some(at) = b.ok().and_then(|b| self.images.bring(&b).ok()) {
                self.cast(id, |c| (c.picture, c.picture_of, c.new) = (at, url, true));
                self.casts_again();
            }
        }
        self.pods.bell.notify_all();
    }
    /// Its folder is called what the podcast was called first.
    pub(crate) fn name_folder(&self, id: &str) {
        {
            let mut k = lock(&self.known);
            let Some(n) = k.podcasts.iter().position(|c| c.sub.id == id && c.dir.is_empty() && !c.feed.title.is_empty()) else { return };
            let c = &k.podcasts[n];
            let dir = crate::casts::tidy(c.name(), 100);
            let taken = k.podcasts.iter().any(|o| o.sub.folder == c.sub.folder && o.dir.eq_ignore_ascii_case(&dir));
            k.podcasts[n].dir = if taken { format!("{dir} [{}]", &id[..8]) } else { dir };
        }
        self.cast(id, |_| ());
    }

    pub(crate) fn fails(&self, id: &str, why: String) {
        lock(&self.pods.failed).insert(id.into(), why);
    }
    /// How far an episode is: for the one who waits for it.
    pub fn episode(&self, id: &str) -> Fetch {
        let id = id.replace('-', "").to_lowercase();
        if lock(&self.known).podcasts.iter().any(|c| c.got.contains_key(&id)) {
            return Fetch::Here;
        }
        // In the order in which it goes from one to the other, so that it is never in none of them.
        if lock(&self.pods.wanted).contains(&id) {
            return Fetch::Waits;
        }
        if let Some((_, done, of)) = lock(&self.pods.comes).as_ref().filter(|c| c.0 == id) {
            return Fetch::Comes { done: *done, of: *of };
        }
        if let Some(why) = lock(&self.pods.failed).get(&id) {
            return Fetch::Failed(why.clone());
        }
        // It may just have come.
        if lock(&self.known).podcasts.iter().any(|c| c.got.contains_key(&id)) { Fetch::Here } else { Fetch::No }
    }
}
