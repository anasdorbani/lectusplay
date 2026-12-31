//! What is recorded, and what the rest of Home gives for it.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

/// Milliseconds since 1970. Tests have one that they can move.
pub type Clock = Arc<dyn Fn() -> i64 + Send + Sync>;

/// A programme of a channel.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Airing {
    pub sid: String,
    /// The `xid` of the channel (docs/home.md), and its name.
    pub channel: String,
    pub name: String,
    /// Milliseconds since 1970.
    pub start: i64,
    pub stop: i64,
    pub title: String,
    /// The name of the episode.
    pub sub: String,
    pub about: String,
    /// What the guide calls the series and the episode, when it does.
    pub series: String,
    pub part: String,
    pub season: Option<i32>,
    pub number: Option<i32>,
    /// When it was first shown: "2026-12-31", or only the year.
    pub date: String,
    /// What the guide says: new, or shown before.
    pub new: Option<bool>,
    pub picture: String,
    pub kinds: Vec<String>,
    pub age: Option<u8>,
    pub film: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// One programme. It is followed when it moves.
    #[default]
    Once,
    Series,
    /// From then to then on a channel, whatever is on; also each week on some days.
    Time,
}

/// What somebody wants recorded.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rule {
    pub id: String,
    pub who: String,
    pub kind: Kind,
    /// The programme it was made with: its channel, its name, and its times.
    pub airing: Airing,
    /// Of a series: no repeats of what was shown long ago.
    pub only_new: bool,
    pub any_channel: bool,
    /// Only at about the time of `airing`.
    pub same_time: bool,
    /// So many of a series are kept; 0 for all.
    pub keep: u32,
    /// Each is kept for so many days; 0 for as long as there is room.
    pub days: u32,
    /// Minutes; none for what the settings say.
    pub before: Option<u32>,
    pub after: Option<u32>,
    /// `Time`: the days of the week, 1 for Monday, 2 for Tuesday, 4 for Wednesday and so on; 0 for once.
    pub week: u8,
    /// The smaller, the more important.
    pub order: i64,
    pub made: i64,
}

impl Default for Rule {
    fn default() -> Rule {
        Rule {
            id: String::new(),
            who: String::new(),
            kind: Kind::Once,
            airing: Airing::default(),
            only_new: true,
            any_channel: false,
            same_time: false,
            keep: 0,
            days: 0,
            before: None,
            after: None,
            week: 0,
            order: 0,
            made: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    #[default]
    Now,
    /// Recorded, and on its way into its folder.
    Packing,
    Done,
    Failed,
    /// Deleted. Only remembered, so that it is not recorded again.
    Gone,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Hole {
    /// Seconds from the begin of the recording, and how many are missing there.
    pub at: u32,
    pub seconds: u32,
}

/// A part of a recording, as the marks of the library have it. It says where, nothing is cut out.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Mark {
    /// "advert"
    pub kind: String,
    /// Milliseconds from the begin.
    pub from: u64,
    pub to: u64,
    /// 0 to 1.
    pub sure: f32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Recording {
    pub id: String,
    pub rule: String,
    pub who: String,
    pub airing: Airing,
    /// With what was added before and after.
    pub from: i64,
    pub to: i64,
    /// When it really began and ended.
    pub began: i64,
    pub ended: i64,
    pub state: State,
    /// Where it is now, a whole path. Never sent to an app.
    pub file: String,
    /// Where it is about to go, so that it is found again when Home stops in that moment.
    pub going: String,
    pub bytes: u64,
    /// Seconds: how long it is, and how much is missing in it and at its begin.
    pub length: u32,
    pub missing: u32,
    pub late: u32,
    pub holes: Vec<Hole>,
    /// 2 when Home was started again in the middle of it, and so on.
    pub parts: u32,
    /// What went wrong, for people.
    pub words: String,
    /// Never deleted to make room.
    pub keep: bool,
    /// Deleted then; 0 for never.
    pub until: i64,
    /// Fetched from what the service keeps of the past.
    pub past: bool,
    pub marks: Vec<Mark>,
    /// Whether somebody looked for adverts.
    pub looked: bool,
    /// Somebody ended it, so nothing is missing.
    pub stopped: bool,
    /// Something is missing that the service may still have.
    pub mend: bool,
}

impl Recording {
    /// So much is missing that a repeat is worth recording. What is late at the begin counts only beyond the minutes before.
    pub fn poor(&self) -> bool {
        let whole = ((self.airing.stop - self.airing.start) / 1000).max(1) as u32;
        let late = self.late.saturating_sub(((self.airing.start - self.from) / 1000).max(0) as u32);
        let early = ((self.airing.stop - self.ended) / 1000).max(0) as u32;
        !self.stopped && self.missing + late + if self.ended > 0 && !self.past { early } else { 0 } > (whole / 10).max(30)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Where recordings go; "" for `recordings` in the data folder.
    pub folder: String,
    /// GB; 0 for no limit.
    pub limit: u32,
    /// So many GB of the disk always stay free.
    pub free: u32,
    /// Minutes.
    pub before: u32,
    pub after: u32,
    /// Look for adverts when a recording is done.
    pub adverts: bool,
    /// Into .mkv when a recording is done.
    pub pack: bool,
    /// How many at once, by `sid`, where the service does not say it or says it wrong.
    pub screens: BTreeMap<String, u32>,
    /// "Europe/Paris"; "" for the clock of this computer.
    pub zone: String,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings { folder: String::new(), limit: 0, free: 10, before: 2, after: 10, adverts: true, pack: true, screens: BTreeMap::new(), zone: String::new() }
    }
}

/// What happens, for Home and for apps.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// The list or the plan is another one.
    Changed,
    Began(String),
    /// It lies in its folder now, and the library may look there.
    Done {
        id: String,
        file: PathBuf,
    },
    Failed {
        id: String,
        words: String,
    },
    /// This file is gone.
    Deleted(PathBuf),
    /// Somebody watches, and this recording needs the screen in a minute.
    Needs {
        sid: String,
        id: String,
        words: String,
        /// For who may hear of it.
        airing: Box<Airing>,
    },
}

/// A service of the home that may be recorded from: `xtream` or `m3u`.
#[derive(Clone, PartialEq)]
pub struct Service {
    pub sid: String,
    /// `service|<sid>` as in docs/home.md, with its login. It is never written down or said here.
    pub record: String,
}

/// What Home gives. Called from threads of this crate, never while it holds a lock.
pub trait Home: Send + Sync {
    /// The services as they are now.
    fn services(&self) -> Vec<Service>;
    /// What the home says of channels, key and value of each `chan|...` record (docs/home.md, "Live TV"): names, guides chosen by hand, and moved hours.
    fn channels(&self) -> Vec<(String, String)> {
        vec![]
    }
    /// Whether this person may record at all: the `record` of their limits.
    fn may_record(&self, _who: &str) -> bool {
        true
    }
    /// Whether this person may have this channel and programme, by their services, groups and age. `group` is the number of the category of the channel, as in their limits.
    fn may_see(&self, _who: &str, _airing: &Airing, _group: &str, _adult: bool) -> bool {
        true
    }
    /// Whether everybody who wanted it has seen it.
    fn seen(&self, _r: &Recording) -> bool {
        false
    }
    /// Whether the library has this episode or film already.
    fn have(&self, _a: &Airing) -> bool {
        false
    }
    /// How many screens of this service people use now, as far as Home knows.
    fn watching(&self, _sid: &str) -> u32 {
        0
    }
    fn told(&self, _e: Event) {}
}

/// Who asks.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct By {
    pub who: String,
    pub admin: bool,
}
