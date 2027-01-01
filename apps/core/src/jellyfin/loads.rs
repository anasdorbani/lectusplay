//! Films to take along: smaller ones that Home makes (docs/library.md, `/v1/downloads`), and the files of a server that lets them be fetched.

use super::{MediaServer, TICKS, agent, item, list, long, quote, yes};
use crate::address::enc;
use crate::json::Json;
use crate::loads::{LoadFrom, LoadOf, LoadPage, LoadSize};
use crate::{Cancel, Problem, ProblemKind};

/// One size, for the question how large.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LoadOffer {
    pub size: LoadSize,
    /// About so many, 0 when nobody knows.
    pub bytes: u64,
    /// The file as it is at home.
    pub same: bool,
}

/// How far Home is with one.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Made {
    /// "" for the file of the library itself.
    pub id: String,
    pub state: String,
    pub part: f32,
    pub waits: String,
    pub bytes: u64,
    pub words: String,
}
impl Made {
    fn of(j: &Json) -> Made {
        Made { id: j.text("id"), state: j.text("state"), part: j.text("part").parse().unwrap_or(0.), waits: j.text("waits"), bytes: long(j, "bytes").max(0) as u64, words: j.text("words") }
    }
}

fn item_and_file(id: &str) -> (&str, &str) {
    let id = super::wanted(id).0;
    id.split_once('.').unwrap_or((id, ""))
}

impl MediaServer {
    pub(crate) fn is_home(&self) -> bool {
        self.home
    }
    fn order(&self, id: &str, more: &str) -> String {
        format!("{{\"item\":{},\"file\":{},\"profile\":{}{more}}}", quote(id), quote(id), self.profile(false, 0))
    }

    /// How large it would be. Of an episode the first two ids are the same; only Home makes smaller ones.
    pub fn load_sizes(&self, id: &str, cancel: &Cancel) -> Result<Vec<LoadOffer>, Problem> {
        if self.home {
            let j = self.ask("POST", &self.asked("/v1/downloads/sizes", ""), &self.order(id, ""), cancel)?;
            return Ok(list(&j, "sizes").iter().map(|s| LoadOffer { size: LoadSize::read(&s.text("size")), bytes: long(s, "bytes").max(0) as u64, same: yes(s, "same") }).collect());
        }
        if self.plex {
            return Ok(vec![LoadOffer { size: LoadSize::Best, bytes: self.plex_file(id, cancel)?.1, same: true }]);
        }
        let (id, file) = item_and_file(id);
        let j = self.may_load(id, cancel)?;
        let s = list(&j, "MediaSources").iter().find(|s| file.is_empty() || s.text("Id") == file);
        Ok(vec![LoadOffer { size: LoadSize::Best, bytes: s.map_or(0, |s| long(s, "Size").max(0) as u64), same: true }])
    }
    /// Whether the server lets this person take it along; the item itself.
    fn may_load(&self, id: &str, cancel: &Cancel) -> Result<Json, Problem> {
        let j = self.get(&self.mine(&format!("/Items/{id}"), "fields=CanDownload,MediaSources"), cancel)?;
        if j.get("CanDownload") == Some(&Json::Bool(false)) {
            return Err(Problem::new(ProblemKind::Login, "Your server does not let you take this along.", "Not allowed"));
        }
        Ok(j)
    }

    pub(crate) fn load_ask(&self, id: &str, size: LoadSize, sound: Option<u32>, subtitle: Option<u32>, cancel: &Cancel) -> Result<Made, Problem> {
        let index = |k: &str, n: Option<u32>| n.map_or(String::new(), |n| format!(",\"{k}\":{n}"));
        let more = format!(",\"size\":\"{}\"{}{}", size.word(), index("sound", sound), index("subtitle", subtitle));
        self.ask("POST", &self.asked("/v1/downloads", ""), &self.order(id, &more), cancel).map(|j| Made::of(&j))
    }
    pub(crate) fn load_list(&self, cancel: &Cancel) -> Result<Vec<Made>, Problem> {
        self.get(&self.asked("/v1/downloads", ""), cancel).map(|j| list(&j, "list").iter().map(Made::of).collect())
    }
    /// The device has all of it, or does not want it any more.
    pub(crate) fn load_over(&self, remote: &str, had: bool, cancel: &Cancel) -> Result<(), Problem> {
        let (method, path) = if had { ("POST", format!("/v1/downloads/{remote}/had")) } else { ("DELETE", format!("/v1/downloads/{remote}")) };
        self.ask(method, &self.asked(&path, ""), "", cancel).map(drop)
    }

    /// Where its bytes are. `remote` is the number of the smaller one that Home made, "" for the file itself.
    pub(crate) fn load_from(&self, id: &str, remote: &str, cancel: &Cancel) -> Result<LoadFrom, Problem> {
        let now = self.address();
        let path = if !remote.is_empty() {
            return Ok(self.from(format!("{}{}", now.strip_suffix("/media").unwrap_or(&now), self.asked(&format!("/v1/downloads/{remote}/file"), ""))));
        } else if self.plex {
            self.plex_file(id, cancel)?.0
        } else if self.home {
            format!("/Items/{id}/Download?mediaSourceId={id}")
        } else {
            let (id, file) = item_and_file(id);
            self.may_load(id, cancel)?;
            // Another version is an item of its own in Jellyfin, and only a part of one in Emby.
            match file {
                "" => format!("/Items/{id}/Download"),
                f if self.emby => format!("/Items/{id}/Download?mediaSourceId={}", enc(f)),
                f => format!("/Items/{}/Download", enc(f)),
            }
        };
        Ok(self.from(format!("{now}{path}")))
    }
    fn from(&self, url: String) -> LoadFrom {
        LoadFrom { url, agent: agent(&self.device), headers: self.headers().into_iter().map(|(k, v)| (k.to_string(), v)).collect() }
    }
    /// What pictures are fetched with; the address is only that of the server.
    pub(crate) fn load_key(&self) -> LoadFrom {
        self.from(self.address())
    }

    /// Of a song only its cover is kept, one file for a whole album.
    pub(crate) fn load_cover(&self, of: &LoadOf) -> LoadPage {
        let mut p = LoadPage::default();
        p.details.picture = of.song.as_ref().map(|s| s.picture.clone()).unwrap_or_default();
        self.with_address(&mut p);
        p
    }
    /// Everything on its page. Of the subtitles only those that lie beside it: the others are in the film, also in one that Home made.
    pub(crate) fn load_page(&self, of: &LoadOf, cancel: &Cancel) -> Result<LoadPage, Problem> {
        let id = of.item();
        let (details, rest) = std::thread::scope(|s| {
            let play = s.spawn(|| self.play(id, false, cancel).ok());
            let show = s.spawn(|| match &of.episode {
                Some(e) => (self.details(&of.title, cancel).ok(), self.episodes(&of.title, cancel).unwrap_or_default().into_iter().find(|x| x.id == e.id)),
                None => (None, None),
            });
            (self.details(id, cancel), (play.join().ok().flatten().unwrap_or_default(), show.join().unwrap_or_default()))
        });
        let (play, (show, episode)) = rest;
        let mut p = LoadPage { details: details?, episode, show, times: play.times, timeline: play.timeline, subtitles: play.subtitles.into_iter().filter(|s| s.beside).collect() };
        if p.episode.is_none() {
            p.episode = crate::loads::bare(of.episode.as_ref()).episode;
        }
        self.with_address(&mut p);
        Ok(p)
    }
    /// Those of Home stand without its address.
    fn with_address(&self, p: &mut LoadPage) {
        let now = self.address();
        p.each(&mut |a| {
            if let Some(rest) = a.strip_prefix(super::HOME_PICTURE) {
                *a = format!("{now}{rest}");
            } else if let Some(p) = super::plex_picture(a) {
                *a = p;
            }
        });
    }

    // ---- places from a time without a connection

    /// When somebody was last in it by what the server knows, in milliseconds since 1970; 0 for never.
    pub(crate) fn place_time(&self, id: &str, cancel: &Cancel) -> Result<i64, Problem> {
        if self.plex {
            return self.plex_place_time(id, cancel);
        }
        let j = self.get(&self.mine(&format!("/Items/{}", item(id)), ""), cancel)?;
        Ok(j.get("UserData").map_or(0, |d| super::time(&d.text("LastPlayedDate"))))
    }
    pub(crate) fn put_place(&self, id: &str, pos: i64, done: bool, at: i64, cancel: &Cancel) -> Result<(), Problem> {
        if self.plex {
            return self.plex_put_place(id, pos, done, at, cancel);
        }
        let id = item(id);
        let when = jiff::Timestamp::from_millisecond(at).map(|t| t.strftime("%Y-%m-%dT%H:%M:%SZ").to_string()).unwrap_or_default();
        let b = format!("{{\"PlaybackPositionTicks\":{},\"Played\":{done},\"LastPlayedDate\":\"{when}\"}}", if done { 0 } else { pos.max(0) * 1000 * TICKS });
        let path = if self.emby { format!("/Users/{}/Items/{id}/UserData", self.user) } else { format!("/UserItems/{id}/UserData?userId={}", self.user) };
        self.ask("POST", &path, &b, cancel).map(drop)
    }
}
