//! LectusPlay Home as a media server (docs/library.md): the same questions, the token of the device, and the numbers 0.3.0 gave to films, so that every place in them is found again.

use super::{Device, MediaServer, Place, info, list, words};
use crate::json::Json;
use crate::lists::{List, Writer};
use crate::net::Fail;
use crate::{Cancel, Kind, Problem};
use std::collections::HashSet;

/// What stands before a picture of Home in place of its address, "home:/Items/...": whoever shows it puts the address of today there.
pub const HOME_PICTURE: &str = "home:";

/// Whether the Home at this address ("http://192.168.1.20:18333") has a library. False for one that only has the list of its films.
pub fn home_library(address: &str, cancel: &Cancel) -> Result<Option<Place>, Problem> {
    match info(&format!("{address}/media"), "LectusPlay", (5, 15), cancel) {
        Ok(p) => Ok(Some(p).filter(Place::is_home)),
        Err(Fail::Bad | Fail::Refused(400..500)) => Ok(None),
        Err(Fail::Cancelled) => Err(Problem::cancelled()),
        Err(Fail::Refused(c)) => Err(Problem::server(format!("LectusPlay Home answered with error {c}."), format!("Error {c}"))),
        Err(_) => Err(Problem::server("LectusPlay Home does not answer. Is its computer on, and are you at home?", "No answer")),
    }
}

/// The number a list has for a file or an item: the first half, as in 0.3.0.
pub(super) fn short(id: &str) -> String {
    id.chars().filter(|c| *c != '-').take(16).collect::<String>().to_lowercase()
}

impl MediaServer {
    /// `who` is the person that watches, or "" when that does not matter.
    pub fn home(service: u16, address: &str, token: &str, who: &str, device: Device) -> MediaServer {
        MediaServer { home: true, ..MediaServer::new(service, "", false, vec![format!("{address}/media")], who, token, device) }
    }

    /// All films and shows in one list, each in the category of its folder.
    pub fn everything(&self, cancel: &Cancel, on: &dyn Fn(u32)) -> Result<List, Problem> {
        let mut w = Writer::new(self.service);
        for (id, name) in self.folders(cancel)? {
            w.category(Kind::Movie, &id, &name);
            w.category(Kind::Series, &id, &name);
        }
        for k in [Kind::Movie, Kind::Series] {
            self.load_into(&mut w, k, cancel, &|_| ())?;
            on(w.list.len() as u32);
        }
        Ok(w.finish(true))
    }

    /// The folders of the library, by their id.
    fn folders(&self, cancel: &Cancel) -> Result<Vec<(String, String)>, Problem> {
        let j = self.get(&self.mine("/UserViews", ""), cancel)?;
        let mut had = HashSet::new();
        Ok(list(&j, "Items")
            .iter()
            .map(|x| (Some(x.text("LectusFolder")).filter(|f| !f.is_empty()).unwrap_or_else(|| x.text("Id")), x.text("Name")))
            .filter(|x| !x.0.is_empty() && had.insert(x.0.clone()))
            .collect())
    }

    /// What the list calls an item.
    pub(super) fn xid(&self, kind: Kind, j: &Json) -> String {
        let id = j.text("Id");
        if !self.home {
            return id;
        }
        match j.text("LectusId") {
            l if kind == Kind::Series && !l.is_empty() => l,
            _ => short(&id),
        }
    }
    /// And one file of it, which is a version there.
    pub(super) fn version_xid(&self, kind: Kind, j: &Json, n: usize, source: &str) -> String {
        match (self.home, n) {
            (true, _) if kind == Kind::Movie && !source.is_empty() => short(source),
            (false, 1..) => format!("{}.{source}", j.text("Id")),
            _ => self.xid(kind, j),
        }
    }

    /// Why the server converts, as one plain sentence; "" when it does not say.
    pub(super) fn why_converted(url: &str, s: &Json) -> String {
        let said = url.split(['?', '&']).find_map(|p| p.strip_prefix("TranscodeReasons=").or(p.strip_prefix("transcodeReasons="))).map(|r| r.replace("%2C", ",").replace("%2c", ","));
        let all = said.unwrap_or_else(|| words(s, "TranscodingReasons").replace(", ", ","));
        let has = |l: &[&str]| all.split([',', '|']).any(|w| l.contains(&w.trim()));
        if has(&["ContainerBitrateExceedsLimit", "VideoBitrateNotSupported", "AudioBitrateNotSupported"]) {
            "It is made smaller for this connection."
        } else if has(&["VideoRangeTypeNotSupported"]) {
            "This device can’t show its HDR colours."
        } else if has(&["VideoResolutionNotSupported"]) {
            "Its picture is too large for this device."
        } else if has(&["VideoCodecNotSupported", "VideoProfileNotSupported", "VideoLevelNotSupported", "VideoBitDepthNotSupported", "VideoCodecTagNotSupported"]) {
            "This device can’t play its picture as it is."
        } else if has(&["AudioCodecNotSupported", "AudioChannelsNotSupported", "AudioProfileNotSupported", "AudioIsExternal", "SecondaryAudioNotSupported"]) {
            "This device can’t play its sound as it is."
        } else if has(&["SubtitleCodecNotSupported"]) {
            "Its subtitles are drawn into the picture."
        } else if has(&["ContainerNotSupported", "DirectPlayError"]) {
            "This device can’t open its kind of file."
        } else {
            ""
        }
        .into()
    }
}
