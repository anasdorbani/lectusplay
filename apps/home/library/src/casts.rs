//! The podcasts somebody follows, what their feeds said last, and which episodes are here. From these come the items.

use crate::build::Builder;
use crate::feed::Feed;
use crate::known::number;
use crate::settings::write_whole;
use crate::tree::hex;
use crate::{File, FolderKind, Item, More};
use lectusplay_know::{Facts, Look, Picture, Sort};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

/// What is not for children.
const ADULT: &str = "18";

/// One that is followed. The address may change, the number does not.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sub {
    pub id: String,
    pub folder: String,
    pub url: String,
    /// An admin typed the address, so it may be in the own network.
    pub typed: bool,
    pub since: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Got {
    pub way: String,
    pub size: u64,
    pub changed: i64,
    pub added: i64,
    /// When somebody played it last, in milliseconds; 0 for one that came by itself and that nobody played.
    pub used: i64,
}

/// A podcast and all that is known of it, `podcasts/<id>.json`. It can be made again from its feed and the files.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Cast {
    #[serde(skip)]
    pub sub: Sub,
    /// The items have to be made anew.
    #[serde(skip)]
    pub new: bool,
    pub feed: Feed,
    pub etag: String,
    pub modified: String,
    /// When it was asked last, in seconds, and when it may be asked again, in milliseconds.
    pub asked: i64,
    pub next: i64,
    /// How often in a row that did not work, and why.
    pub failed: u32,
    pub trouble: String,
    /// The server says that it is gone for good.
    pub over: bool,
    /// The cover here, and where it came from.
    pub picture: String,
    pub picture_of: String,
    /// Its folder in the folder of podcasts.
    pub dir: String,
    /// The episodes that are here, by their numbers.
    pub got: BTreeMap<String, Got>,
    /// Those that broke off, and the mark of what is here: it goes on from there when the server still has the same.
    pub halves: BTreeMap<String, String>,
    /// The address before it moved, whether an admin typed that, and when it moved: for when the new one turns out to be wrong.
    pub before: Option<(String, bool, i64)>,
    /// Those that were fetched by themselves once: not again when they were cleared away.
    pub once: BTreeSet<String>,
}

/// How far an episode is.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Fetch {
    /// Nobody asked for it.
    No,
    Waits,
    /// So many bytes are here, of so many; 0 when nobody can say.
    Comes {
        done: u64,
        of: u64,
    },
    Here,
    /// Why not, for people.
    Failed(String),
}

/// A podcast as the admin sees it. Only for admins: there may be a key in the address.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PodcastState {
    pub id: String,
    pub folder: String,
    pub name: String,
    pub url: String,
    pub episodes: usize,
    /// How many of them are here, and their size.
    pub here: usize,
    pub size: u64,
    /// Seconds since 1970, 0 for never.
    pub asked: i64,
    pub next: i64,
    /// Why it could not be read the last time, for people; or "".
    pub trouble: String,
    /// Its server says that it is gone for good: it is not asked any more.
    pub over: bool,
}

pub fn cast_id(url: &str) -> String {
    hex(&number(&format!("podcast\n{url}")))
}
fn episode_id(cast: &str, key: &str) -> String {
    hex(&number(&format!("{cast}\n{key}")))
}
/// A name that every disk can take, not longer than so many bytes.
pub fn tidy(name: &str, most: usize) -> String {
    let good: String = name.chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { ' ' } else { c }).collect();
    let mut o = String::new();
    for c in good.split_whitespace().collect::<Vec<_>>().join(" ").trim_start_matches('.').chars() {
        if o.len() + c.len_utf8() > most {
            break;
        }
        o.push(c);
    }
    let o = o.trim_matches(|c: char| c == '.' || c == ' ');
    if o.is_empty() { "Podcast".into() } else { o.into() }
}
/// "2025-03-04"
fn day(at: i64) -> Option<String> {
    let t = jiff::Timestamp::from_second(at).ok().filter(|_| at > 0)?;
    Some(t.to_zoned(jiff::tz::TimeZone::UTC).date().to_string())
}

impl Cast {
    fn path(dir: &Path, id: &str) -> PathBuf {
        dir.join("podcasts").join(format!("{id}.json"))
    }
    pub fn open(dir: &Path, sub: &Sub) -> Cast {
        let c: Cast = std::fs::read(Self::path(dir, &sub.id)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Cast { sub: sub.clone(), new: true, ..c }
    }
    /// The addresses of the episodes may hold a key, so it is only for the owner.
    pub fn save(&self, dir: &Path) {
        let r = std::fs::create_dir_all(dir.join("podcasts")).and_then(|()| write_whole(&Self::path(dir, &self.sub.id), &serde_json::to_vec(self)?, true));
        if let Err(e) = r {
            eprintln!("A podcast could not be written down: {e}");
        }
    }
    pub fn forget(&self, dir: &Path) {
        let _ = std::fs::remove_file(Self::path(dir, &self.sub.id));
    }
    pub fn name(&self) -> &str {
        if self.feed.title.is_empty() { "Podcast" } else { &self.feed.title }
    }
    /// The file of an episode inside its folder: always the same, so that it is found again when all else is lost.
    pub fn way(&self, e: &crate::feed::Episode) -> String {
        let day = day(e.at).map(|d| d + " ").unwrap_or_default();
        format!("{}/{day}{} [{}].{}", self.dir, tidy(&e.title, 120), &e.id[..8], e.end)
    }

    /// Takes what the feed says now. Gives the episodes that are new since the last time, the newest first; none the first time.
    pub fn take(&mut self, mut f: Feed, kept: impl Fn(&str) -> bool, now: i64) -> Vec<String> {
        let old = std::mem::take(&mut self.feed);
        let newest = old.episodes.iter().map(|e| e.at).max();
        let is: HashSet<&str> = f.episodes.iter().map(|e| e.key.as_str()).collect();
        let by_key: HashMap<&str, usize> = old.episodes.iter().enumerate().map(|(n, e)| (e.key.as_str(), n)).collect();
        // Some give all their episodes new names one day: an episode of the same file, or of the same title and moment, is the same.
        let (mut by_url, mut by_name) = (HashMap::new(), HashMap::new());
        for (n, e) in old.episodes.iter().enumerate().filter(|(_, e)| !is.contains(e.key.as_str())) {
            by_url.insert(e.url.as_str(), n);
            by_name.insert((e.title.as_str(), e.at), n);
        }
        drop(is);
        let (mut new, mut had) = (vec![], HashSet::new());
        for (n, e) in f.episodes.iter_mut().enumerate() {
            let was = by_key.get(e.key.as_str()).or_else(|| by_url.get(e.url.as_str())).or_else(|| by_name.get(&(e.title.as_str(), e.at)).filter(|_| e.at > 0)).copied();
            // One without a day, or from tomorrow, came when it was first seen.
            let odd = e.at == 0 || e.at > now;
            if let Some(o) = was.filter(|n| had.insert(*n)).map(|n| &old.episodes[n]) {
                (e.key, e.id) = (o.key.clone(), o.id.clone());
                if odd {
                    e.at = o.at;
                }
            } else {
                e.id = episode_id(&self.sub.id, &e.key);
                if odd {
                    e.at = now - n as i64;
                }
                if newest.is_some_and(|x| e.at > x) {
                    new.push(e.id.clone());
                }
            }
        }
        // The feed forgets old ones; one that is here or kept stays.
        let is: HashSet<String> = f.episodes.iter().map(|e| e.id.clone()).collect();
        f.episodes.extend(old.episodes.into_iter().filter(|e| !is.contains(&e.id) && (self.got.contains_key(&e.id) || kept(&e.id))));
        let mut all = HashSet::new();
        f.episodes.retain(|e| all.insert(e.id.clone()));
        f.episodes.sort_by_key(|e| std::cmp::Reverse(e.at));
        self.once.retain(|e| all.contains(e));
        self.feed = f;
        self.new = true;
        new
    }
}

/// When a feed may be asked again, in seconds from now. It says itself how often it likes that; never more than once an hour. One that has been quiet for long is asked less.
pub fn pace(f: &Feed, fresh_for: i64, has_tag: bool, now: i64) -> i64 {
    const HOUR: i64 = 3600;
    let quiet = f.episodes.first().map_or(0, |e| (now - e.at) / 86_400);
    let own = match quiet {
        _ if f.complete => 7 * 24,
        366.. => 24,
        31.. => 6,
        // All of it comes each time.
        _ if !has_tag => 3,
        _ => 1,
    } * HOUR;
    own.max((f.every as i64 * 60).min(7 * 24 * HOUR)).max(fresh_for.min(24 * HOUR))
}
/// After it did not work for the so many-th time: less and less often.
pub fn later(failed: u32) -> i64 {
    (3600 << failed.saturating_sub(1).min(5)).min(86_400)
}

impl Builder<'_> {
    pub fn podcasts(&mut self, l: &[Cast]) {
        for c in l {
            // One without a name was not read yet.
            if c.feed.title.is_empty() || !self.folders.iter().any(|f| f.id == c.sub.folder && f.kind == FolderKind::Podcasts) {
                continue;
            }
            // Mostly nothing happened, and some have thousands of episodes.
            if !c.new && self.old.contains_key(&c.sub.id) {
                for id in c.feed.episodes.iter().map(|e| &e.id).chain([&c.sub.id]) {
                    if let Some(k) = self.old.get(id) {
                        self.out.insert(id.clone(), k.clone());
                    }
                }
                continue;
            }
            let (f, id) = (&c.feed, &c.sub.id);
            let pictures: Vec<Picture> = if c.picture.is_empty() { vec![] } else { vec![Picture { look: Look::Poster, at: c.picture.clone(), ..Picture::default() }] };
            let some = |s: &str| Some(s.to_string()).filter(|s| !s.is_empty());
            let maker: Vec<String> = some(&f.author).into_iter().collect();
            let facts = Facts {
                name: Some(c.name().into()),
                about: some(&f.about),
                genres: f.genres.clone(),
                studios: maker.clone(),
                age: f.explicit.then(|| ADULT.into()),
                pictures: pictures.clone(),
                ..Facts::default()
            };
            self.keep(Item { id: id.clone(), sort: Sort::Podcast, folder: c.sub.folder.clone(), added: c.sub.since, ..Item::default() }, facts, vec![], None);
            for e in &f.episodes {
                let date = day(e.at);
                let facts = Facts {
                    name: Some(e.title.clone()),
                    about: some(&e.about),
                    year: date.as_ref().and_then(|d| d.get(..4)?.parse().ok()),
                    date,
                    minutes: Some(e.minutes).filter(|m| *m > 0),
                    season: e.season,
                    number: e.number,
                    studios: maker.clone(),
                    age: (f.explicit || e.explicit).then(|| ADULT.into()),
                    pictures: pictures.clone(),
                    ..Facts::default()
                };
                let files = c.got.get(&e.id).map(|g| self.fetched(&e.id, g)).into_iter().collect();
                let more = Some(Box::new(More { album: c.name().into(), ..More::default() }));
                self.keep(Item { id: e.id.clone(), sort: Sort::PodcastEpisode, folder: c.sub.folder.clone(), parent: id.clone(), added: e.at, files, more, ..Item::default() }, facts, vec![], None);
            }
        }
    }
    fn fetched(&self, id: &str, g: &Got) -> File {
        let mut f = File { id: id.into(), way: g.way.clone(), size: g.size, changed: g.changed, added: g.added, ..File::default() };
        if let Some(w) = self.old.get(id).and_then(|k| k.item.files.first()).filter(|w| (w.size, w.changed) == (f.size, f.changed)) {
            f.inside = w.inside.clone();
            f.broken.clone_from(&w.broken);
            f.label.clone_from(&w.label);
        }
        f
    }
}

/// Where a file of a podcast is; never outside the folder.
pub fn place(root: &Path, way: &str) -> PathBuf {
    way.split('/').filter(|x| !x.is_empty() && *x != "..").fold(root.into(), |p, x| p.join(x))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::feed::Episode;

    fn ep(key: &str, at: i64) -> Episode {
        Episode { key: key.into(), title: format!("Title {at}"), url: format!("http://x.example/{key}.mp3"), at, end: "mp3".into(), ..Episode::default() }
    }
    fn feed(l: &[(&str, i64)]) -> Feed {
        Feed { title: "Fog".into(), episodes: l.iter().map(|(k, at)| ep(k, *at)).collect(), ..Feed::default() }
    }

    #[test]
    fn episodes_stay_who_they_are() {
        let mut c = Cast { sub: Sub { id: "c".into(), ..Sub::default() }, ..Cast::default() };
        assert!(c.take(feed(&[("b", 200), ("a", 100), ("none", 0), ("far", 9999)]), |_| false, 1000).is_empty());
        let ids: HashMap<String, String> = c.feed.episodes.iter().map(|e| (e.key.clone(), e.id.clone())).collect();
        assert_eq!(c.feed.episodes.iter().map(|e| (e.key.as_str(), e.at)).collect::<Vec<_>>(), [("none", 998), ("far", 997), ("b", 200), ("a", 100)]);
        // Another name with the same file or the same title and moment; one that went, one that went but is here, one that is new and one that was only added late.
        c.got.insert(ids["a"].clone(), Got::default());
        let mut f = feed(&[("new", 2000), ("b2", 200), ("none", 0), ("late", 50)]);
        f.episodes[1].url = "http://y.example/b".into();
        let new = c.take(f, |_| false, 3000);
        assert_eq!(new, [episode_id("c", "new")]);
        assert_eq!(
            c.feed.episodes.iter().map(|e| (e.id.as_str(), e.at)).collect::<Vec<_>>(),
            [(new[0].as_str(), 2000), (&ids["none"], 998), (&ids["b"], 200), (&ids["a"], 100), (&episode_id("c", "late"), 50)]
        );
    }

    #[test]
    fn how_often() {
        let day = 86_400;
        let f = |at: i64, every: u32| Feed { every, ..feed(&[("a", at)]) };
        let now = 1000 * day;
        assert_eq!(pace(&f(now, 0), 0, true, now), 3600);
        assert_eq!((pace(&f(now, 5), 60, true, now), pace(&f(now, 0), 0, false, now)), (3600, 3 * 3600));
        assert_eq!((pace(&f(now, 240), 0, true, now), pace(&f(now, 0), 7200, true, now)), (4 * 3600, 7200));
        assert_eq!((pace(&f(now - 40 * day, 0), 0, true, now), pace(&f(now - 400 * day, 0), 0, true, now)), (6 * 3600, day));
        // Nobody can make it wait for years.
        assert_eq!((pace(&f(now, u32::MAX), i64::MAX, true, now), pace(&f(i64::MIN / 2, 0), i64::MIN, true, now)), (7 * day, day));
        assert_eq!([1, 2, 3, 5, 6, 99].map(later), [3600, 7200, 14400, 57600, day, day]);
    }

    #[test]
    fn names_for_files() {
        assert_eq!(tidy("../..//a:b?\n c. ", 100), "a b c");
        assert_eq!((tidy("...", 10), tidy("ééé", 5), tidy("/etc/passwd", 99)), ("Podcast".into(), "éé".into(), "etc passwd".into()));
        assert_eq!(place(Path::new("/p"), "../../etc/x"), Path::new("/p/etc/x"));
    }
}
