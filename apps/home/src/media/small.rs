//! The small calls that apps made for Jellyfin make on their way: about the server, languages, how a page was left, and what Home does not have, said the way they expect it.

use super::ask::{self, word};
use super::{Call, No, Reply};
use crate::keep::now;
use serde_json::{Map, Value, json};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

/// How apps left their pages: so many, and each so large at most.
const PAGES: usize = 1000;
const LARGE: usize = 16 << 10;

/// Kept in a file of its own, `library/apps.json`.
#[derive(Default)]
pub struct Left {
    file: OnceLock<PathBuf>,
    all: Mutex<Option<Map<String, Value>>>,
}
impl Left {
    pub fn at(&self, file: PathBuf) {
        let _ = self.file.set(file);
    }
    fn with<T>(&self, what: impl FnOnce(&mut Map<String, Value>) -> T) -> T {
        let mut l = self.all.lock().unwrap_or_else(|e| e.into_inner());
        let read = || self.file.get().and_then(|f| std::fs::read(f).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        what(l.get_or_insert_with(read))
    }
}

/// Nothing when it is none of these.
pub fn answer(c: &Call, p: &[&str]) -> Option<Result<Reply, No>> {
    let get = matches!(c.a.method.as_str(), "GET" | "HEAD");
    let none = || json!({"Items": [], "TotalRecordCount": 0, "StartIndex": 0});
    let theme = |id: &str| json!({"Items": [], "TotalRecordCount": 0, "StartIndex": 0, "OwnerId": id});
    let j = match (p, get) {
        (["items", "root"], true) => {
            let id = super::named("folder", "");
            json!({"Name": "Media Folders", "ServerId": super::server(c.home), "Id": id, "Type": "UserRootFolder", "MediaType": "Unknown", "IsFolder": true, "LocationType": "FileSystem", "PlayAccess": "Full", "CanDelete": false, "ImageTags": {}, "BackdropImageTags": [], "ImageBlurHashes": {}})
        }
        (["system", "info"], true) => {
            let mut j = super::public(c.home, c.stock, c.a);
            for k in ["HasPendingRestart", "IsShuttingDown", "SupportsLibraryMonitor", "CanSelfRestart", "CanLaunchWebBrowser", "HasUpdateAvailable"] {
                j[k] = false.into();
            }
            j["WebSocketPortNumber"] = c.a.to.port().into();
            j["CompletedInstallations"] = json!([]);
            j["CastReceiverApplications"] = json!([]);
            j
        }
        (["system", "endpoint"], true) => json!({"IsLocal": c.a.from.is_loopback(), "IsInNetwork": true}),
        (["system", "configuration"], true) => {
            json!({"ServerName": c.home.keep.name, "PreferredMetadataLanguage": "en", "MetadataCountryCode": "US", "MinResumePct": 0, "MaxResumePct": 92, "QuickConnectAvailable": c.stock.others(), "IsStartupWizardCompleted": true})
        }
        (["getutctime"], true) => json!({"RequestReceptionTime": ask::iso(now()), "ResponseTransmissionTime": ask::iso(now())}),
        (["displaypreferences", id], true) => page(c, id),
        (["displaypreferences", id], false) => return Some(leave(c, id)),
        (["localization", "options"], true) => json!([{"Name": "English", "Value": "en-US"}]),
        (["localization", "cultures"], true) => cultures(),
        (["localization", "countries"], true) => json!([{"Name": "US", "DisplayName": "United States", "TwoLetterISORegionName": "US", "ThreeLetterISORegionName": "USA"}]),
        (["localization", "parentalratings"], true) => [0, 6, 7, 10, 12, 13, 14, 16, 17, 18].iter().map(|n| json!({"Name": n.to_string(), "Value": n, "RatingScore": {"score": n}})).collect(),
        (["livetv", "info"], true) => json!({"Services": [], "IsEnabled": false, "EnabledUsers": []}),
        (["livetv", "guideinfo"], true) => json!({"StartDate": ask::iso(now()), "EndDate": ask::iso(now())}),
        (["livetv", ..] | ["channels", ..], _) => none(),
        (["items", id, "themesongs" | "themevideos"], true) => theme(id),
        (["items", id, "thememedia"], true) => json!({"ThemeVideosResult": theme(id), "ThemeSongsResult": theme(id), "SoundtrackSongsResult": theme(id)}),
        (["items", _, "intros"] | ["videos", _, "additionalparts"] | ["shows", "upcoming"] | ["trailers"], true) => none(),
        (["items", _, "criticreviews"], true) => none(),
        (["items", _, "images"] | ["movies", "recommendations"] | ["userviews", "groupingoptions"], true) => json!([]),
        (["plugins"] | ["packages"] | ["scheduledtasks"] | ["syncplay", "list"] | ["web", "configurationpages"], true) => json!([]),
        (["devices", "options"], true) => json!({"Id": 0, "DeviceId": c.q.get("id").unwrap_or(""), "CustomName": null}),
        (["users", "configuration"] | ["users", _, "configuration"] | ["clientlog", ..], false) => return Some(Ok(Reply::Done)),
        (["playback", "bitratetest"], true) => return Some(Ok(Reply::Text { sort: "application/octet-stream", text: "0".repeat(c.q.size("size").unwrap_or(102_400).min(10 << 20)) })),
        _ => return None,
    };
    Some(Ok(Reply::Json(j)))
}

fn cultures() -> Value {
    let l = [
        ("English", "en", "eng"),
        ("French", "fr", "fre"),
        ("German", "de", "ger"),
        ("Spanish", "es", "spa"),
        ("Italian", "it", "ita"),
        ("Portuguese", "pt", "por"),
        ("Dutch", "nl", "dut"),
        ("Arabic", "ar", "ara"),
        ("Japanese", "ja", "jpn"),
        ("Korean", "ko", "kor"),
        ("Chinese", "zh", "chi"),
        ("Russian", "ru", "rus"),
        ("Polish", "pl", "pol"),
        ("Swedish", "sv", "swe"),
        ("Turkish", "tr", "tur"),
        ("Hindi", "hi", "hin"),
    ];
    l.iter()
        .map(|(name, two, three)| json!({"Name": name, "DisplayName": name, "TwoLetterISOLanguageName": two, "ThreeLetterISOLanguageName": three, "ThreeLetterISOLanguageNames": [three]}))
        .collect()
}

fn key(c: &Call, id: &str) -> String {
    let client: String = c.q.get("client").unwrap_or("").chars().take(60).collect();
    format!("{}|{client}|{}", c.who, id.chars().take(100).collect::<String>())
}
fn page(c: &Call, id: &str) -> Value {
    let mut j = json!({"Id": id, "SortBy": "SortName", "RememberIndexing": false, "PrimaryImageHeight": 250, "PrimaryImageWidth": 250, "CustomPrefs": {}, "ScrollDirection": "Horizontal", "ShowBackdrop": true, "RememberSorting": false, "SortOrder": "Ascending", "ShowSidebar": false, "Client": c.q.get("client").unwrap_or("")});
    if let Some(Value::Object(m)) = c.stock.left.with(|l| l.get(&key(c, id)).cloned()) {
        for (k, v) in m {
            // Only what is there, and as it should be.
            if j.get(&k).is_some_and(|had| std::mem::discriminant(had) == std::mem::discriminant(&v)) {
                j[k] = v;
            }
        }
    }
    j
}
fn leave(c: &Call, id: &str) -> Result<Reply, No> {
    let b = c.body()?;
    if !b.is_object() || c.a.body.len() > LARGE {
        return Err((400, "bad").into());
    }
    let k = key(c, id);
    c.stock.left.with(|l| {
        if l.len() >= PAGES && !l.contains_key(&k) {
            return Err(No::Why(413, "full"));
        }
        l.insert(k, b);
        if let Some(f) = c.stock.left.file.get() {
            std::fs::write(f, serde_json::to_vec(l).unwrap_or_default()).map_err(|_| (500, "disk"))?;
        }
        Ok(Reply::Done)
    })
}

/// The old way to say something, as Kodi does: `/Users/<id>/Items/...`. Gives the new one, and who is meant.
pub fn from_old<'a>(p: &[&'a str]) -> Option<(Vec<&'a str>, &'a str)> {
    let ["users", who, rest @ ..] = p else { return None };
    let new: Vec<&str> = match rest {
        ["items", "resume"] => vec!["useritems", "resume"],
        ["items", id, w @ ("userdata" | "rating")] => vec!["useritems", id, w],
        ["items", ..] => rest.to_vec(),
        ["views"] => vec!["userviews"],
        ["groupingoptions"] => vec!["userviews", "groupingoptions"],
        ["playeditems", id] => vec!["userplayeditems", id],
        ["favoriteitems", id] => vec!["userfavoriteitems", id],
        ["suggestions"] => vec!["items", "suggestions"],
        _ => return None,
    };
    Some((new, who))
}

/// The message of `/socket` when an app says that it is still there.
pub fn heard(text: &str) -> Option<String> {
    let j: Value = serde_json::from_str(text).ok()?;
    (word(&j, "MessageType") == "KeepAlive").then(|| json!({"MessageType": "KeepAlive", "MessageId": crate::keep::hex(&crate::keep::random::<16>())}).to_string())
}
