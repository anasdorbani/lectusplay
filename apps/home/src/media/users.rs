//! People, and how apps made for Jellyfin sign in: with a name and a password, or with six digits that somebody types in LectusPlay (Quick Connect).

use super::ask::{field, iso, plain, word};
use super::who::{name_of, person_id, person_of};
use super::{Ask, Home, No, Reply, Stock, server};
use crate::keep::{Why, hex, net_of, now, random};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::net::IpAddr;
use std::sync::Mutex;

/// Digits count for ten minutes, and only so many wait at once.
const LASTS: i64 = 600_000;
const WAITING: usize = 30;
/// So many of them from outside, and from one place.
const WAITING_AWAY: usize = 20;
const WAITING_FROM: usize = 5;

/// What an app says of itself: `MediaBrowser Client="Kodi", Device="Box", DeviceId="...", Version="21"`.
#[derive(Clone, Default)]
struct App {
    client: String,
    device: String,
    id: String,
    version: String,
}
impl App {
    fn of(a: &Ask) -> App {
        let mut o = App::default();
        let rest = a.auth.trim().split_once(' ').map_or("", |x| x.1);
        for (k, v) in rest.split(',').filter_map(|p| p.trim().split_once('=')) {
            let v: String = plain(v.trim().trim_matches('"')).chars().filter(|c| !c.is_control()).take(100).collect();
            match k.trim().to_ascii_lowercase().as_str() {
                "client" => o.client = v,
                "device" => o.device = v,
                "deviceid" => o.id = v,
                "version" => o.version = v,
                _ => {}
            }
        }
        o
    }
    fn kind(&self) -> &'static str {
        let c = format!("{} {}", self.client, self.device).to_lowercase();
        let has = |l: &[&str]| l.iter().any(|w| c.contains(w));
        if has(&["tv", "kodi", "roku", "xbox", "shield"]) {
            "tv"
        } else if has(&["web", "firefox", "chrome"]) {
            "browser"
        } else if has(&["desktop", "windows", "mac", "linux", "theater", "mpv"]) {
            "computer"
        } else {
            "phone"
        }
    }
}

struct Waits {
    secret: String,
    code: String,
    app: App,
    at: i64,
    from: IpAddr,
    away: bool,
    who: Option<String>,
}
/// Apps that show six digits now.
#[derive(Default)]
pub struct Quick(Mutex<Vec<Waits>>);
impl Quick {
    fn all(&self) -> std::sync::MutexGuard<'_, Vec<Waits>> {
        let mut l = self.0.lock().unwrap_or_else(|e| e.into_inner());
        l.retain(|w| w.at > now() - LASTS);
        l
    }
    /// Somebody who is signed in lets the app with these digits in, as this person.
    pub(in crate::web) fn yes(&self, code: &str, who: &str) -> Result<(), No> {
        let code: String = code.chars().filter(|c| c.is_ascii_digit()).collect();
        let mut l = self.all();
        let w = l.iter_mut().find(|w| w.code == code && w.who.is_none()).ok_or((404, "code"))?;
        w.who = Some(who.into());
        Ok(())
    }
}

/// What nobody has to be signed in for. Nothing when it is something else.
pub fn open(home: &Home, stock: &Stock, a: &Ask, p: &[&str], q: &super::Q) -> Option<Result<Reply, No>> {
    let body = || serde_json::from_slice::<Value>(&a.body).map_err(|_| No::Why(400, "bad"));
    let get = matches!(a.method.as_str(), "GET" | "HEAD");
    let r = match (p, get) {
        // Whoever is not signed in does not get to know who lives here.
        (["users", "public"], true) => Ok(Reply::Json(json!([]))),
        // Shown before somebody signs in.
        (["branding", "configuration"], true) => Ok(Reply::Json(json!({"SplashscreenEnabled": false, "LoginDisclaimer": "", "CustomCss": ""}))),
        (["branding", "css" | "css.css"], true) => Ok(Reply::Text { sort: "text/css", text: String::new() }),
        (["quickconnect", "enabled"], true) => Ok(Reply::Json(stock.others().into())),
        (["users", "authenticatebyname"], false) => body().and_then(|b| by_name(home, stock, a, &b)),
        (["quickconnect", "initiate"], _) => begin(stock, a),
        (["quickconnect", "connect"], true) => {
            let l = stock.quick.all();
            l.iter().find(|w| Some(w.secret.as_str()) == q.get("secret")).map(|w| Reply::Json(state(w))).ok_or(No::Why(404, "code"))
        }
        (["users", "authenticatewithquickconnect"], false) => body().and_then(|b| with_code(home, stock, &b)),
        _ => return None,
    };
    Some(if stock.others() || get { r } else { Err((403, "others").into()) })
}

fn by_name(home: &Home, stock: &Stock, a: &Ask, b: &Value) -> Result<Reply, No> {
    // Before a password is looked at at all.
    if !stock.others() {
        return Err((403, "others").into());
    }
    let who = home.keep.password(a.from, word(b, "Username"), word(b, "Pw")).map_err(|w| match w {
        // Apps know this one as a wrong password.
        Why::Login => No::Why(401, "login"),
        w => w.into(),
    })?;
    let_in(home, &App::of(a), &who)
}

fn begin(stock: &Stock, a: &Ask) -> Result<Reply, No> {
    if !stock.others() {
        return Err((401, "others").into());
    }
    let mut l = stock.quick.all();
    let (from, away) = (net_of(a.from), !a.at_home());
    // Whoever asks again and again takes nobody else's place.
    if l.iter().filter(|w| w.from == from).count() >= WAITING_FROM
        && let Some(n) = l.iter().position(|w| w.from == from && w.who.is_none())
    {
        l.remove(n);
    }
    if l.len() >= WAITING || away && l.iter().filter(|w| w.away).count() >= WAITING_AWAY {
        return Err((429, "many").into());
    }
    let code = loop {
        let c = format!("{:06}", u32::from_be_bytes(random()) % 1_000_000);
        if !l.iter().any(|w| w.code == c) {
            break c;
        }
    };
    l.push(Waits { secret: hex(&random::<32>()), code, app: App::of(a), at: now(), away, from, who: None });
    Ok(Reply::Json(l.last().map(state).unwrap_or(Value::Null)))
}
fn state(w: &Waits) -> Value {
    json!({"Authenticated": w.who.is_some(), "Secret": w.secret, "Code": w.code, "DeviceId": w.app.id, "DeviceName": w.app.device, "AppName": w.app.client, "AppVersion": w.app.version, "DateAdded": iso(w.at)})
}
fn with_code(home: &Home, stock: &Stock, b: &Value) -> Result<Reply, No> {
    let (app, who) = {
        let mut l = stock.quick.all();
        let n = l.iter().position(|w| w.secret == word(b, "Secret") && w.who.is_some()).ok_or((401, "code"))?;
        let w = l.remove(n);
        (w.app, w.who.unwrap_or_default())
    };
    let_in(home, &app, &who)
}

fn let_in(home: &Home, app: &App, who: &str) -> Result<Reply, No> {
    // One device can hold several people, and several apps.
    let id: String = hex(&Sha256::digest(format!("app\n{}\n{}\n{who}", app.id, app.client))[..8]);
    let name = [&app.device, &app.client].into_iter().find(|n| !n.trim().is_empty()).map_or("App", |n| n.as_str());
    let client = if app.client.trim().is_empty() { "App" } else { app.client.trim() };
    let version = if app.version.trim().is_empty() { "0" } else { app.version.trim() };
    let token = home.keep.all().let_app_in(&id, name, app.kind(), who, &format!("{client} {}", version.replace(' ', "_")))?;

    let session = json!({"Id": id, "UserId": person_id(who), "UserName": name_of(home, who), "Client": client, "DeviceId": app.id, "DeviceName": name, "ApplicationVersion": version, "ServerId": server(home),
        "PlayState": {"CanSeek": false, "IsPaused": false, "IsMuted": false, "RepeatMode": "RepeatNone", "PlaybackOrder": "Default"}, "AdditionalUsers": [], "NowPlayingQueue": [], "PlayableMediaTypes": ["Video", "Audio"], "SupportedCommands": [],
        "LastActivityDate": iso(now()), "LastPlaybackCheckIn": iso(0), "IsActive": true, "SupportsMediaControl": false, "SupportsRemoteControl": false, "HasCustomDeviceName": false});
    Ok(Reply::Json(json!({"User": user(home, who), "SessionInfo": session, "AccessToken": token, "ServerId": server(home)})))
}

/// `/Users`, `/Users/Me` and `/Users/<id>`.
pub fn people(c: &super::Call, id: Option<&str>) -> Result<Reply, No> {
    let own = if c.me.who.is_empty() { c.home.keep.admin() } else { c.me.who.clone() };
    match id {
        Some("me") => Ok(Reply::Json(user(c.home, &own))),
        Some(id) => {
            let who = person_of(id).ok_or((400, "user"))?;
            if !c.me.all && who != own {
                return Err((403, "own").into());
            }
            if who != own && name_of(c.home, &who).is_empty() {
                return Err((404, "user").into());
            }
            Ok(Reply::Json(user(c.home, &who)))
        }
        None => {
            let mut l = vec![];
            c.home.keep.newer(0, &mut |k, _, v| {
                if let Some(who) = k.strip_prefix("person|").filter(|w| v.is_some() && (c.me.all || *w == own)) {
                    l.push(who.to_string());
                }
            });
            if l.is_empty() {
                l.push(own);
            }
            l.sort_by_key(|w| (w.len(), w.clone()));
            Ok(Reply::Json(l.iter().map(|w| user(c.home, w)).collect()))
        }
    }
}

/// Everything here is needed: apps in Kotlin and Swift fail on what is missing.
fn user(home: &Home, who: &str) -> Value {
    let name = Some(name_of(home, who)).filter(|n| !n.is_empty()).unwrap_or_else(|| "LectusPlay".into());
    let mut policy = json!({
        "IsAdministrator": home.keep.is_admin(who), "EnableAllFolders": true, "EnableAllChannels": true, "EnableAllDevices": true, "EnableRemoteAccess": true, "EnableMediaPlayback": true, "EnableContentDownloading": true,
        "EnableAudioPlaybackTranscoding": true, "EnableVideoPlaybackTranscoding": true, "EnablePlaybackRemuxing": true, "EnableUserPreferenceAccess": true,
        "InvalidLoginAttemptCount": 0, "LoginAttemptsBeforeLockout": -1, "MaxActiveSessions": 0, "RemoteClientBitrateLimit": 0, "SyncPlayAccess": "None",
        "AuthenticationProviderId": "LectusPlay", "PasswordResetProviderId": "LectusPlay",
        "BlockedTags": [], "AllowedTags": [], "AccessSchedules": [], "BlockUnratedItems": [], "EnableContentDeletionFromFolders": [], "EnabledDevices": [], "EnabledChannels": [], "EnabledFolders": [], "BlockedMediaFolders": [], "BlockedChannels": []
    });
    for k in [
        "IsHidden",
        "EnableCollectionManagement",
        "EnableSubtitleManagement",
        "EnableLyricManagement",
        "IsDisabled",
        "EnableRemoteControlOfOtherUsers",
        "EnableSharedDeviceControl",
        "EnableLiveTvManagement",
        "EnableLiveTvAccess",
        "ForceRemoteSourceTranscoding",
        "EnableContentDeletion",
        "EnableSyncTranscoding",
        "EnableMediaConversion",
        "EnablePublicSharing",
    ] {
        policy[k] = false.into();
    }
    json!({
        "Name": name, "ServerId": server(home), "Id": person_id(who), "HasPassword": true, "HasConfiguredPassword": true, "HasConfiguredEasyPassword": false, "EnableAutoLogin": false,
        "Configuration": {
            "PlayDefaultAudioTrack": true, "DisplayMissingEpisodes": false, "GroupedFolders": [], "SubtitleMode": "Default", "DisplayCollectionsView": false, "EnableLocalPassword": false, "OrderedViews": [],
            "LatestItemsExcludes": [], "MyMediaExcludes": [], "HidePlayedInLatest": true, "RememberAudioSelections": true, "RememberSubtitleSelections": true, "EnableNextEpisodeAutoPlay": true
        },
        "Policy": policy
    })
}

/// `POST /v1/quick {code, who}`: somebody in LectusPlay lets an app in, as themselves; the admin also as another person.
pub fn quick(home: &Home, of: &str, b: &Value) -> Result<(), No> {
    let stock = home.library.get().filter(|s| s.others()).ok_or((403, "others"))?;
    let admin = home.keep.admin();
    let who = match field(b, "who").as_str().filter(|w| !w.is_empty()) {
        Some(w) if of.is_empty() || home.keep.is_admin(of) || w == of => person_of(w).ok_or((400, "bad"))?,
        Some(_) => return Err((403, "own").into()),
        None if of.is_empty() => admin.clone(),
        None => of.into(),
    };
    if who != admin && name_of(home, &who).is_empty() {
        return Err((404, "user").into());
    }
    stock.quick.yes(word(b, "code"), &who)
}
