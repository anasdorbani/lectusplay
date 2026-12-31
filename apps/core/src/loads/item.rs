//! One film or episode of the queue, and how it is written down.

use super::LoadFollow;
use crate::Kind;
use crate::records::{Json, map, number, text};
use std::collections::BTreeMap;
use std::time::Instant;

/// How large, as Home makes them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LoadSize {
    /// As it is at home, and the only one of all others than Home.
    #[default]
    Best,
    Good,
    Small,
}
impl LoadSize {
    pub fn word(self) -> &'static str {
        ["best", "good", "small"][self as usize]
    }
    pub fn read(s: &str) -> LoadSize {
        match s {
            "good" => LoadSize::Good,
            "small" => LoadSize::Small,
            _ => LoadSize::Best,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct LoadEpisode {
    pub season: i32,
    pub number: i32,
    /// Its number in the service.
    pub id: String,
    pub name: String,
}

/// What a list says of a song. The queue does not look into `more`: it is the app's own, and comes back as it was.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LoadSong {
    pub more: String,
    /// The address of its cover, as records have it.
    pub picture: String,
}

/// Which film, episode or song.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LoadOf {
    pub service: u16,
    pub kind: Kind,
    /// The number of the film, or of the show, in the lists.
    pub title: String,
    pub episode: Option<LoadEpisode>,
    /// Of the film or the show.
    pub name: String,
    pub year: i32,
    /// A song of Home: it has no page and no next ones, and never goes by itself.
    pub song: Option<LoadSong>,
}
impl LoadOf {
    /// The same on every start.
    pub(super) fn id(&self) -> String {
        let e = self.episode.as_ref().map_or("", |e| &e.id);
        crate::home::sid(&format!("{}\n{}\n{}\n{e}", self.service, self.kind as u8, self.title))
    }
    /// The number a server has for it.
    pub(crate) fn item(&self) -> &str {
        self.episode.as_ref().map_or(&self.title, |e| &e.id)
    }
    pub(super) fn json(&self) -> Json {
        let e = self.episode.as_ref().map_or(Json::Null, |e| map([("season", number(e.season)), ("number", number(e.number)), ("id", text(&e.id)), ("name", text(&e.name))]));
        let song = self.song.as_ref().map_or(Json::Null, |s| map([("more", text(&s.more)), ("picture", text(&s.picture))]));
        map([
            ("song", song),
            ("service", number(self.service)),
            ("kind", number(self.kind as u8)),
            ("title", text(&self.title)),
            ("episode", e),
            ("name", text(&self.name)),
            ("year", number(self.year)),
        ])
    }
    pub(super) fn read(j: &Json) -> Option<LoadOf> {
        let n = |j: &Json, k: &str| j.int(k).and_then(|n| i32::try_from(n).ok()).unwrap_or(0);
        let e = j.get("episode").filter(|e| **e != Json::Null);
        Some(LoadOf {
            service: u16::try_from(j.int("service")?).ok()?,
            kind: [Kind::Live, Kind::Movie, Kind::Series].into_iter().find(|k| *k as i64 == j.int("kind").unwrap_or(-1))?,
            title: j.str("title").into(),
            episode: e.map(|e| LoadEpisode { season: n(e, "season"), number: n(e, "number"), id: e.str("id").into(), name: e.str("name").into() }),
            name: j.str("name").into(),
            year: n(j, "year"),
            song: j.get("song").filter(|s| **s != Json::Null).map(|s| LoadSong { more: s.str("more").into(), picture: s.str("picture").into() }),
        })
    }
}

/// What somebody asks for.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LoadAsk {
    pub who: String,
    pub of: LoadOf,
    /// None: the one of the rules.
    pub size: Option<LoadSize>,
    /// The sound that plays by itself, and subtitles that are pictures, by their numbers in the file; only Home draws them.
    pub sound: Option<u32>,
    pub subtitle: Option<u32>,
}

#[derive(Clone, Debug, Default)]
pub(super) struct One {
    pub of: LoadOf,
    pub size: LoadSize,
    pub sound: Option<u32>,
    pub subtitle: Option<u32>,
    /// Whose it is, and since when.
    pub who: BTreeMap<String, i64>,
    pub auto: bool,
    /// Its place in the row.
    pub turn: i64,
    /// Home knows that it is wanted; its number there is "" when it is the file of the library itself.
    pub asked: bool,
    pub remote: String,
    /// Home knows that all of it is here.
    pub told: bool,
    /// What the file looked like when it began; another one begins anew.
    pub tag: String,
    pub bytes: u64,
    /// So many are safe on the disk.
    pub have: u64,
    /// How its name ends.
    pub end: String,
    /// Since when it is whole; 0 for not yet.
    pub here: i64,
    pub failed: String,
    /// Its page has everything, or there is no more to get.
    pub page: bool,
    // ---- not kept
    /// Tells one that was taken away and is wanted again from the first.
    pub born: Option<Instant>,
    /// How far Home is with it.
    pub making: Option<f32>,
    pub waits: &'static str,
    pub again: Option<Instant>,
    pub tries: u32,
    pub changes: u32,
    pub pages: u32,
}

impl One {
    pub fn json(&self) -> Json {
        let index = |n: Option<u32>| n.map_or(Json::Null, number);
        Json::Map(
            [
                ("of", self.of.json()),
                ("size", text(self.size.word())),
                ("sound", index(self.sound)),
                ("subtitle", index(self.subtitle)),
                ("who", Json::Map(self.who.iter().map(|(k, t)| (k.clone(), number(t))).collect())),
                ("auto", Json::Bool(self.auto)),
                ("turn", number(self.turn)),
                ("asked", Json::Bool(self.asked)),
                ("remote", text(&self.remote)),
                ("told", Json::Bool(self.told)),
                ("tag", text(&self.tag)),
                ("bytes", number(self.bytes)),
                ("have", number(self.have)),
                ("end", text(&self.end)),
                ("here", number(self.here)),
                ("failed", text(&self.failed)),
                ("page", Json::Bool(self.page)),
            ]
            .map(|(k, v)| (k.to_string(), v))
            .into(),
        )
    }
    pub fn read(j: &Json) -> Option<One> {
        let index = |k: &str| j.int(k).and_then(|n| u32::try_from(n).ok());
        let long = |k: &str| j.int(k).and_then(|n| u64::try_from(n).ok()).unwrap_or(0);
        let Some(Json::Map(who)) = j.get("who") else { return None };
        // Parts of the names of files.
        let plain = |k: &str| Some(j.str(k)).filter(|s| s.bytes().all(|b| b.is_ascii_alphanumeric())).unwrap_or("").to_string();
        Some(One {
            of: LoadOf::read(j.get("of")?)?,
            size: LoadSize::read(j.str("size")),
            sound: index("sound"),
            subtitle: index("subtitle"),
            who: who.iter().map(|(k, t)| (k.clone(), if let Json::Number(n) = t { n.parse().unwrap_or(0) } else { 0 })).collect(),
            auto: j.yes("auto"),
            turn: j.int("turn").unwrap_or(0),
            asked: j.yes("asked"),
            remote: plain("remote"),
            told: j.yes("told"),
            tag: j.str("tag").into(),
            bytes: long("bytes"),
            have: long("have"),
            end: plain("end"),
            here: j.int("here").unwrap_or(0),
            failed: j.str("failed").into(),
            page: j.yes("page"),
            ..One::default()
        })
    }
}

pub(super) fn is_id(s: &str) -> bool {
    s.len() == 16 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

pub(super) fn follow_key(f: &LoadFollow) -> String {
    format!("follow|{}|{}|{}", f.who, f.of.service, f.of.title)
}
pub(super) fn follow_json(f: &LoadFollow) -> Json {
    map([("who", text(&f.who)), ("of", f.of.json()), ("next", number(f.next)), ("seen_go", Json::Bool(f.seen_go))])
}
pub(super) fn read_follow(j: &Json) -> Option<LoadFollow> {
    Some(LoadFollow { who: j.str("who").into(), of: LoadOf::read(j.get("of")?)?, next: j.int("next")?.clamp(1, 50) as u8, seen_go: j.yes("seen_go") })
}
