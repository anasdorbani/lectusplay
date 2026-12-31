//! Jellyfin (tried with 10.9 and 12) and Emby (4.x). Both have the same roots. An admin may ask for the things of everybody with their number as `userId`.
//!
//! Jellyfin 12 no longer has `/Users/<id>/Items`; `/Items?userId=` is in all of them. Emby wants it the old way. A person who is gone is 404 in Jellyfin 12.

use crate::ask::*;
use crate::server::{Server, Step};
use crate::theirs::*;
use lectusplay_core::{Cancel, age_of};
use lectusplay_library::FolderKind;
use serde_json::{Map, Value, json};
use std::sync::OnceLock;

const TICKS: i64 = 10_000_000;
const FIELDS: &str = "Path,ProviderIds,DateCreated,OriginalTitle";

pub(crate) struct Jellyfin {
    pub line: Line,
    pub emby: bool,
    /// Whose eyes the library is seen with: the admin.
    pub admin: String,
    /// The token was made for this and is given back; a key of the owner is not.
    pub made: bool,
    roots: OnceLock<Vec<String>>,
}

impl Jellyfin {
    pub fn new(line: Line, emby: bool, admin: String, made: bool) -> Jellyfin {
        Jellyfin { line, emby, admin, made, roots: OnceLock::new() }
    }
    fn items(&self, path: &str, who: &str, more: &str, at: u64) -> Result<Page<Value>, No> {
        let pictures = if more.contains("enableImages") { "" } else { "&enableImages=false" };
        let fields = if self.emby { ",UserDataLastPlayedDate,UserDataPlayCount" } else { "" };
        Line::page(at, |at, most| {
            let mut v = self.line.get(&format!("{path}?userId={}{pictures}&{more}{fields}&startIndex={at}&limit={most}", enc(who)), &[])?;
            let of = int(&v, "TotalRecordCount").unwrap_or(0).max(0) as u64;
            Ok((take(&mut v, "Items"), of))
        })
    }
    /// `more` ends with the fields.
    fn all(&self, who: &str, more: &str, at: u64) -> Result<Page<Value>, No> {
        let path = if self.emby { format!("/Users/{}/Items", enc(who)) } else { "/Items".into() };
        self.items(&path, who, &format!("recursive=true&sortBy=SortName&sortOrder=Ascending&{more}"), at)
    }
    fn roots(&self) -> Result<&[String], No> {
        if self.roots.get().is_none() {
            let l = self.folders()?.into_iter().flat_map(|f| f.paths).map(|p| p.replace('\\', "/")).collect();
            let _ = self.roots.set(l);
        }
        Ok(self.roots.get().map_or(&[], Vec::as_slice))
    }
    fn read(&self, p: Page<Value>) -> Result<Page<Theirs>, No> {
        let roots = self.roots()?;
        Ok(p.map(|v| Some(title(&v, roots))))
    }
    /// The highest age for the number the server keeps, by the names it has for it: that number was counted in another way before 10.11.
    fn age(&self, most: i64, scale: &OnceLock<Vec<(i64, u8)>>) -> Option<u8> {
        if scale.get().is_none() {
            let v = self.line.get("/Localization/ParentalRatings", &[]).unwrap_or(Value::Null);
            let l = v.as_array().map_or(&[][..], Vec::as_slice).iter().filter_map(|r| Some((int(r, "Value")?, age_of(text(r, "Name"))?))).collect();
            let _ = scale.set(l);
        }
        let above = scale.get()?.iter().filter(|x| x.0 <= most).map(|x| x.1).max()?;
        // One step too low is better than one too high.
        [18, 16, 12, 7, 0].into_iter().find(|s| *s <= above)
    }
    fn seen_of(&self, who: &str, kind: &str) -> u64 {
        let path = if self.emby { format!("/Users/{}/Items", enc(who)) } else { "/Items".into() };
        self.line
            .get(&format!("{path}?userId={}&recursive=true&filters=IsPlayed&includeItemTypes={kind}&enableImages=false&limit=1", enc(who)), &[])
            .ok()
            .and_then(|v| int(&v, "TotalRecordCount"))
            .unwrap_or(0)
            .max(0) as u64
    }
}

fn title(v: &Value, roots: &[String]) -> Theirs {
    let u = v.get("UserData").unwrap_or(&Value::Null);
    let what = match text(v, "Type") {
        "Movie" => What::Film,
        "Series" => What::Show,
        "Episode" => What::Episode,
        "Video" | "MusicVideo" | "Recording" | "Trailer" => What::Video,
        "Audio" => What::Song,
        "TvChannel" | "LiveTvChannel" => What::Channel,
        _ => What::Other,
    };
    let mut year = int(v, "ProductionYear").unwrap_or(0) as i32;
    let name = tidy(text(v, "Name"), &mut year);
    let ids = v.get("ProviderIds").and_then(Value::as_object).map(|m| {
        m.iter().filter_map(|(k, v)| Some((k.to_lowercase(), v.as_str().filter(|x| !x.is_empty())?.to_string()))).filter(|(k, _)| ["imdb", "tmdb", "tvdb", "tvmaze"].contains(&k.as_str())).collect()
    });
    let num = |k| int(v, k).map(|x| x as i32);
    let mut show_year = 0;
    let show = (what == What::Episode).then(|| Box::new(Wanted { what: What::Show, name: tidy(text(v, "SeriesName"), &mut show_year), year: show_year, ..Wanted::default() }));
    let path = text(v, "Path");
    // A thumb is all that apps offer; the number behind it is 1 or 10.
    let stars = u.get("Rating").and_then(Value::as_f64).map(|x| x as f32).or_else(|| u.get("Likes").and_then(Value::as_bool).map(|l| if l { 10. } else { 1. }));
    Theirs {
        id: word(v, "Id"),
        show_id: word(v, "SeriesId"),
        added: time(text(v, "DateCreated")),
        when: time(text(u, "LastPlayedDate")),
        pos: int(u, "PlaybackPositionTicks").unwrap_or(0).max(0) / TICKS,
        len: int(v, "RunTimeTicks").unwrap_or(0).max(0) / TICKS,
        done: yes(u, "Played"),
        loved: yes(u, "IsFavorite"),
        stars,
        wanted: Wanted {
            what,
            name,
            original: text(v, "OriginalTitle").into(),
            year,
            ids: ids.unwrap_or_default(),
            way: if path.contains("://") || path.is_empty() || what == What::Show { String::new() } else { way_of(path, roots) },
            size: 0,
            show,
            season: num("ParentIndexNumber").filter(|_| what == What::Episode),
            number: num("IndexNumber").filter(|_| what == What::Episode),
            last: num("IndexNumberEnd").filter(|_| what == What::Episode),
            date: text(v, "PremiereDate").get(..10).unwrap_or("").into(),
        },
    }
}

fn bunch(v: &Value) -> Bunch {
    let when = ["DateLastMediaAdded", "DateLastSaved", "DateModified"].iter().map(|k| time(text(v, k))).find(|t| *t > 0).unwrap_or(0);
    let set = v.get("ProviderIds").map_or(String::new(), |p| ["Tmdb", "TmdbCollection"].iter().map(|k| word(p, k)).find(|x| !x.is_empty()).unwrap_or_default());
    let picture = v.get("ImageTags").is_some_and(|t| !text(t, "Primary").is_empty());
    Bunch { id: word(v, "Id"), name: text(v, "Name").trim().into(), about: text(v, "Overview").into(), when, own: yes(v, "CanDelete"), set, picture }
}

/// The fields that somebody locked, or all when the whole title is.
fn by_hand(v: &Value) -> Map<String, Value> {
    let locked: Vec<&str> = list(v, "LockedFields").iter().filter_map(Value::as_str).collect();
    let all = yes(v, "LockData");
    let mut o = Map::new();
    let mut put = |field: &str, ours: &str, x: Value| {
        let empty = x.is_null() || x.as_str() == Some("") || x.as_array().is_some_and(Vec::is_empty);
        if (all || locked.contains(&field)) && !empty {
            o.insert(ours.into(), x);
        }
    };
    let get = |k: &str| v.get(k).cloned().unwrap_or(Value::Null);
    put("Name", "name", get("Name"));
    put("Name", "sort", get("ForcedSortName"));
    put("Overview", "about", get("Overview"));
    put("Genres", "genres", get("Genres"));
    put("Tags", "tags", get("Tags"));
    put("OfficialRating", "age", get("OfficialRating"));
    put("Tagline", "tagline", list(v, "Taglines").first().cloned().unwrap_or(Value::Null));
    put("Year", "year", get("ProductionYear"));
    o
}

impl Server for Jellyfin {
    fn kind(&self) -> Kind {
        if self.emby { Kind::Emby } else { Kind::Jellyfin }
    }

    fn people(&self, count: bool) -> Result<Vec<Person>, No> {
        let v = self.line.get("/Users", &[])?;
        let l = v.as_array().ok_or(No::Strange)?;
        let scale = OnceLock::new();
        let mut o = vec![];
        for u in l {
            let p = u.get("Policy").unwrap_or(&Value::Null);
            let id = word(u, "Id");
            if id.is_empty() {
                continue;
            }
            let admin = yes(p, "IsAdministrator");
            let folders = (p.get("EnableAllFolders") == Some(&Value::Bool(false))).then(|| list(p, "EnabledFolders").iter().filter_map(|x| Some(plain(x.as_str()?))).collect());
            let more = !list(p, "BlockedTags").is_empty() || !list(p, "AllowedTags").is_empty() || !list(p, "AccessSchedules").is_empty();
            let age = int(p, "MaxParentalRating").and_then(|m| self.age(m, &scale));
            let known_only = list(p, "BlockUnratedItems").iter().any(|x| matches!(x.as_str(), Some("Movie" | "Series")));
            let (films, episodes) = if count { (self.seen_of(&id, "Movie"), self.seen_of(&id, "Episode")) } else { (0, 0) };
            o.push(Person {
                name: text(u, "Name").trim().into(),
                off: yes(p, "IsDisabled"),
                picture: !text(u, "PrimaryImageTag").is_empty(),
                limits: if admin { Limits::default() } else { Limits { age, known_only, folders, more } },
                admin,
                films,
                episodes,
                id,
                ..Person::default()
            });
        }
        Ok(o)
    }
    fn there(&self, who: &str) -> Result<bool, No> {
        match self.line.get(&format!("/Users/{}", enc(who)), &[]) {
            Ok(_) => Ok(true),
            Err(No::Gone | No::Refused(400)) => Ok(false),
            Err(e) => Err(e),
        }
    }

    fn folders(&self) -> Result<Vec<Shelves>, No> {
        let mut v = match self.line.get("/Library/VirtualFolders", &[]) {
            // Newer ones of Emby have it there.
            Err(No::Gone | No::Refused(_)) if self.emby => self.line.get("/Library/VirtualFolders/Query", &[])?,
            r => r?,
        };
        let l = if v.is_array() { v.as_array().cloned().unwrap_or_default() } else { take(&mut v, "Items") };
        Ok(l.iter()
            .filter(|f| !matches!(text(f, "CollectionType"), "boxsets" | "playlists" | "livetv"))
            .map(|f| Shelves {
                id: plain(&word(f, "ItemId")),
                other: plain(&[word(f, "Guid"), word(f, "Id")].into_iter().find(|x| !x.is_empty()).unwrap_or_default()),
                name: text(f, "Name").into(),
                kind: match text(f, "CollectionType") {
                    "movies" => Some(FolderKind::Films),
                    "tvshows" => Some(FolderKind::Shows),
                    "homevideos" => Some(FolderKind::Home),
                    "photos" => Some(FolderKind::Photos),
                    "music" => Some(FolderKind::Music),
                    "books" => Some(FolderKind::Books),
                    "audiobooks" => Some(FolderKind::AudioBooks),
                    "" | "mixed" => Some(FolderKind::Mixed),
                    _ => None,
                },
                paths: list(f, "Locations").iter().filter_map(|x| x.as_str().map(Into::into)).collect(),
            })
            .collect())
    }

    fn steps(&self, _: &Person) -> &'static [Step] {
        &[Step::Seen, Step::Places, Step::Loved, Step::Channels, Step::Rated, Step::Lists]
    }

    fn shows(&self, at: u64) -> Result<Page<Theirs>, No> {
        self.read(self.all(&self.admin, &format!("includeItemTypes=Series&enableUserData=false&fields={FIELDS}"), at)?)
    }

    fn page(&self, step: Step, who: &str, at: u64) -> Result<Page<Theirs>, No> {
        let ask = |what: &str, at| self.all(who, &format!("{what}&fields={FIELDS}"), at);
        const PLAYED: &str = "includeItemTypes=Movie,Episode,Video";
        const ANY: &str = "includeItemTypes=Movie,Series,Video";
        let l = match step {
            Step::Seen => ask(&format!("{PLAYED}&filters=IsPlayed"), at)?,
            Step::Places => ask(&format!("{PLAYED}&filters=IsResumable"), at)?,
            Step::Loved => ask(&format!("{ANY}&filters=IsFavorite"), at)?,
            // Without live TV some servers refuse the question.
            Step::Channels => match self.items("/LiveTv/Channels", who, "isFavorite=true&fields=DateCreated", at) {
                Err(No::Gone | No::Broken(_) | No::Refused(_) | No::Strange) => return Ok(Page::default()),
                r => r?,
            },
            Step::Rated => crate::server::chained(at, 2, |n, at| ask(&format!("{ANY},Episode&filters={}", ["Likes", "Dislikes"][n]), at))?,
            Step::All | Step::History | Step::Lists => return Ok(Page::default()),
        };
        self.read(l)
    }

    fn sizes(&self, ids: &[&str]) -> Result<Vec<(String, u64)>, No> {
        let mut o = vec![];
        for some in ids.chunks(50) {
            let l = self.all(&self.admin, &format!("ids={}&enableUserData=false&fields=MediaSources", some.join(",")), 0)?;
            o.extend(l.items.iter().filter_map(|v| Some((word(v, "Id"), list(v, "MediaSources").first().and_then(|m| int(m, "Size"))?.max(0) as u64))));
        }
        Ok(o)
    }

    fn playlists(&self, who: &str, at: u64) -> Result<Page<Bunch>, No> {
        Ok(self.all(who, "includeItemTypes=Playlist&enableUserData=false&fields=CanDelete,DateLastMediaAdded,DateLastSaved", at)?.map(|v| Some(bunch(&v))))
    }
    fn in_playlist(&self, who: &str, id: &str, at: u64) -> Result<Page<Theirs>, No> {
        self.read(self.items(&format!("/Playlists/{}/Items", enc(id)), who, &format!("enableUserData=false&fields={FIELDS}"), at)?)
    }

    fn collections(&self, at: u64) -> Result<Page<Bunch>, No> {
        // With pictures, to know whether there is one.
        let more = "includeItemTypes=BoxSet&enableUserData=false&enableImages=true&enableImageTypes=Primary&fields=Overview,ProviderIds,DateLastMediaAdded,DateLastSaved";
        Ok(self.all(&self.admin, more, at)?.map(|v| Some(bunch(&v))))
    }
    fn in_collection(&self, id: &str, at: u64) -> Result<Page<Theirs>, No> {
        let path = if self.emby { format!("/Users/{}/Items", enc(&self.admin)) } else { "/Items".into() };
        self.read(self.items(&path, &self.admin, &format!("parentId={}&enableUserData=false&fields={FIELDS}", enc(id)), at)?)
    }

    fn changed(&self, at: u64) -> Result<Page<Changed>, No> {
        let l = self.all(&self.admin, &format!("includeItemTypes=Movie,Series&enableUserData=false&fields={FIELDS},Settings,Overview,Genres,Tags,Taglines,SortName"), at)?;
        let roots = self.roots()?;
        Ok(l.map(|v| Some(Changed { change: by_hand(&v), title: title(&v, roots), picture: false }).filter(|c| !c.change.is_empty())))
    }

    fn picture(&self, id: &str, person: bool) -> Result<Vec<u8>, No> {
        let id = enc(id);
        match person {
            true if self.emby => self.line.bytes(&format!("/Users/{id}/Images/Primary?maxHeight=400"), &[]),
            true => match self.line.bytes(&format!("/UserImage?userId={id}"), &[]) {
                // Before 10.10.
                Err(No::Gone) => self.line.bytes(&format!("/Users/{id}/Images/Primary"), &[]),
                r => r,
            },
            false => self.line.bytes(&format!("/Items/{id}/Images/Primary?maxHeight=1200"), &[]),
        }
    }

    fn cannot(&self) -> &'static [&'static str] {
        &[
            "Passwords: everybody chooses a new one or a PIN.",
            "Hearts of single episodes, seasons, actors and songs: My list has films, shows and channels.",
            "Pictures that were chosen by hand: the server does not say which ones were.",
            "Hours in which somebody may watch, and tags that are blocked: set them again under Limits.",
        ]
    }
    fn stop_with(&self, c: Cancel) {
        *held(&self.line.cancel) = c;
    }
    fn leave(&self) {
        if self.made {
            self.stop_with(Cancel::new());
            let _ = self.line.say("POST", "/Sessions/Logout", &[], "");
        }
    }
}

/// A number without hyphens, as a policy may have them.
fn plain(id: &str) -> String {
    id.replace('-', "").to_lowercase()
}

/// `{"Username":...,"Pw":...}`
pub(crate) fn login(name: &str, password: &str) -> String {
    json!({"Username": name.trim(), "Pw": password}).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strange_things_do_not_break() {
        for v in [json!(null), json!({}), json!({"Type": 5, "UserData": [], "ProviderIds": "x", "RunTimeTicks": -5, "Path": "\\\\", "PremiereDate": "ééééé"}), json!([1])] {
            let t = title(&v, &[]);
            assert!(t.pos == 0 && !t.done);
            bunch(&v);
            by_hand(&v);
        }
    }

    #[test]
    fn only_locked_fields() {
        let v = json!({"Name": "A", "Overview": "B", "Genres": ["C"], "LockedFields": ["Overview", "Tags"], "LockData": false});
        assert_eq!(Value::Object(by_hand(&v)), json!({"about": "B"}));
        let v = json!({"Name": "A", "Overview": "", "LockedFields": [], "LockData": true});
        assert_eq!(Value::Object(by_hand(&v)), json!({"name": "A"}));
    }
}
