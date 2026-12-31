//! What a screen is, what is played on it, and what it says.

use serde_json::{Value, json};
use std::fmt;
use std::net::{IpAddr, SocketAddr};
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Way {
    Chromecast,
    Airplay,
    Dlna,
}

/// A screen or a speaker.
#[derive(Clone, Debug, PartialEq)]
pub struct Screen {
    /// Stays the same when its address changes.
    pub id: String,
    pub way: Way,
    /// "Living room"
    pub name: String,
    pub maker: String,
    pub model: String,
    pub at: SocketAddr,
    /// DLNA: where its description is.
    pub page: String,
    /// A speaker, or several together.
    pub sound_only: bool,
    /// Only Apple's own player can use it.
    pub apple: bool,
}

impl Screen {
    /// For keeping it, and for Home to tell an app that cannot search by itself.
    pub fn json(&self) -> Value {
        let way = match self.way {
            Way::Chromecast => "chromecast",
            Way::Airplay => "airplay",
            Way::Dlna => "dlna",
        };
        json!({"id": self.id, "way": way, "name": self.name, "maker": self.maker, "model": self.model, "at": self.at.to_string(), "page": self.page, "sound_only": self.sound_only, "apple": self.apple})
    }
    pub fn read(v: &Value) -> Option<Screen> {
        let of = |k: &str| v[k].as_str().unwrap_or("").to_string();
        let way = match v["way"].as_str()? {
            "chromecast" => Way::Chromecast,
            "airplay" => Way::Airplay,
            "dlna" => Way::Dlna,
            _ => return None,
        };
        let at: SocketAddr = v["at"].as_str()?.parse().ok()?;
        let yes = |k: &str| v[k].as_bool().unwrap_or(false);
        at_home(at.ip()).then(|| Screen { id: of("id"), way, name: of("name"), maker: of("maker"), model: of("model"), at, page: of("page"), sound_only: yes("sound_only"), apple: yes("apple") })
    }
}

/// In a home network, or this computer. Nothing here ever asks anybody else.
pub(crate) fn at_home(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(a) => a.is_private() || a.is_loopback() || a.is_link_local(),
        IpAddr::V6(a) => a.is_loopback() || a.segments()[0] & 0xfe00 == 0xfc00 || a.segments()[0] & 0xffc0 == 0xfe80,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sort {
    #[default]
    Film,
    Song,
    Photo,
    /// It has no end, and nobody can move in it.
    Live,
}

/// How it comes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Form {
    /// One file, which can be fetched from any place.
    #[default]
    File,
    /// A list of pieces (HLS), as MPEG-TS or as parts of an mp4.
    PiecesTs,
    PiecesMp4,
    /// One long answer that is made while it plays. To move in it, [`Item::again`] is fetched.
    Stream,
}

/// Something to play, with addresses that the screen can fetch by itself.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Item {
    /// Whatever the app calls it. It comes back in [`Now::item`].
    pub id: String,
    pub url: String,
    /// "video/mp4"
    pub mime: String,
    pub sort: Sort,
    pub form: Form,
    pub title: String,
    /// "1927", "Season 1, episode 2", or who sings
    pub line: String,
    pub picture: String,
    /// How long it is, in milliseconds; 0 when nobody knows.
    pub ms: u64,
    pub words: Vec<Words>,
    /// Of a stream: its address from another place on, with `{ms}` in it.
    pub again: String,
}

impl Item {
    /// One of the `items` that Home answers with (docs/home.md, "Other screens").
    pub fn read(v: &Value) -> Option<Item> {
        let of = |v: &Value, k: &str| v[k].as_str().unwrap_or("").to_string();
        let sort = match v["sort"].as_str().unwrap_or("") {
            "song" => Sort::Song,
            "photo" => Sort::Photo,
            "live" => Sort::Live,
            _ => Sort::Film,
        };
        let form = match v["form"].as_str().unwrap_or("") {
            "ts" => Form::PiecesTs,
            "mp4" => Form::PiecesMp4,
            "stream" => Form::Stream,
            _ => Form::File,
        };
        let words = v["words"].as_array().into_iter().flatten().map(|w| Words { url: of(w, "url"), form: of(w, "form"), name: of(w, "name"), language: of(w, "language") }).collect();
        let i = Item {
            id: of(v, "id"),
            url: of(v, "url"),
            mime: of(v, "mime"),
            sort,
            form,
            title: of(v, "title"),
            line: of(v, "line"),
            picture: of(v, "picture"),
            ms: v["ms"].as_u64().unwrap_or(0),
            words,
            again: of(v, "again"),
        };
        (i.url.starts_with("http") && !i.mime.is_empty()).then_some(i)
    }
}

/// Subtitles beside the picture. A Chromecast takes only WebVTT, a DLNA screen SRT, if it takes any.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Words {
    pub url: String,
    /// "vtt" or "srt"
    pub form: String,
    pub name: String,
    /// "en"
    pub language: String,
}

/// What to play: one or several, one after the other.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Play {
    pub items: Vec<Item>,
    /// Which one is first, and from where.
    pub first: usize,
    pub from: u64,
    /// Which subtitles, as a place in [`Item::words`].
    pub words: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Order {
    Pause,
    Go,
    /// Milliseconds from the begin.
    To(u64),
    /// 0 to 1.
    Volume(f32),
    Mute(bool),
    Words(Option<usize>),
    /// Another one of [`Play::items`].
    Item(usize),
    /// It ends, and the screen shows what it showed before.
    Stop,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    /// Nothing plays, or somebody ended it.
    #[default]
    Idle,
    Loading,
    Playing,
    Paused,
    /// All of it was played.
    Ended,
    /// The screen could not play it.
    Failed,
    /// Something else plays there: another app or another person took it.
    Other,
}

/// What the screen does.
#[derive(Clone, Debug, PartialEq)]
pub struct Now {
    pub state: State,
    /// [`Item::id`], when it is one of ours.
    pub item: String,
    /// What the screen calls what plays, also when it is not ours.
    pub title: String,
    pub url: String,
    /// Milliseconds.
    pub ms: u64,
    pub length: u64,
    /// None when it cannot be changed from here.
    pub volume: Option<f32>,
    pub muted: bool,
    pub words: Option<usize>,
    /// It does not answer at the moment. What it does is most likely still what is said here.
    pub away: bool,
    pub(crate) at: Instant,
}

impl Default for Now {
    fn default() -> Now {
        Now { state: State::Idle, item: String::new(), title: String::new(), url: String::new(), ms: 0, length: 0, volume: None, muted: false, words: None, away: false, at: Instant::now() }
    }
}
impl Now {
    /// With the time that went by since the screen said it.
    pub(crate) fn moved_on(mut self) -> Now {
        if self.state == State::Playing {
            self.ms += self.at.elapsed().as_millis() as u64;
            if self.length > 0 {
                self.ms = self.ms.min(self.length);
            }
        }
        self.at = Instant::now();
        self
    }
    /// Whether anything is different but the time that went by.
    pub(crate) fn same(&self, o: &Now) -> bool {
        let (a, b) = (self.clone().moved_on(), o.clone().moved_on());
        a.ms.abs_diff(b.ms) < 1500 && Now { ms: 0, at: a.at, ..a.clone() } == Now { ms: 0, at: a.at, ..b }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    /// It does not answer.
    Away,
    /// It does not know this kind of file, or could not fetch it.
    Unplayable,
    /// It cannot do that, such as moving in what plays, or another volume.
    Cannot,
    /// Something else plays there now.
    Other,
    /// Only Apple's own player can use it.
    Apple,
    /// It answered with something strange.
    Strange(String),
}
impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Problem::Away => "The screen does not answer. Is it on, and in the same network?",
            Problem::Unplayable => "The screen could not play this.",
            Problem::Cannot => "This screen cannot do that.",
            Problem::Other => "Something else plays there now.",
            Problem::Apple => "This screen only plays with the AirPlay button of an iPhone, an iPad or a Mac.",
            Problem::Strange(_) => "The screen gave a strange answer.",
        })
    }
}
impl std::error::Error for Problem {}
impl From<std::io::Error> for Problem {
    fn from(e: std::io::Error) -> Problem {
        if e.kind() == std::io::ErrorKind::InvalidData { Problem::Strange(e.to_string()) } else { Problem::Away }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_home_answers() {
        let v = json!({"id": "7", "url": "http://192.168.1.20:18333/s/0a/from/0/play.ts", "again": "http://192.168.1.20:18333/s/0a/from/{ms}/play.ts", "mime": "video/mp2t", "sort": "film", "form": "stream", "ms": 5, "words": [{"url": "u", "form": "srt", "name": "English", "language": "en"}]});
        let i = Item::read(&v).unwrap();
        assert_eq!((i.form, i.ms, i.words[0].form.as_str(), i.again.contains("{ms}")), (Form::Stream, 5, "srt", true));
        assert!([json!({}), json!(5), json!({"url": "file:///x", "mime": "a"})].iter().all(|v| Item::read(v).is_none()));
    }

    #[test]
    fn kept_and_read_again() {
        let s = Screen {
            id: "a".into(),
            way: Way::Dlna,
            name: "Living \"room\"".into(),
            maker: "X".into(),
            model: "Y".into(),
            at: "192.168.1.7:80".parse().unwrap(),
            page: "/d.xml".into(),
            sound_only: true,
            apple: false,
        };
        assert_eq!(Screen::read(&s.json()), Some(s.clone()));
        assert!(Screen::read(&Screen { at: "93.184.216.34:80".parse().unwrap(), ..s }.json()).is_none(), "only in the home");
        assert!(Screen::read(&json!({})).is_none() && Screen::read(&json!({"way": "dlna", "at": 5})).is_none());
    }
}
