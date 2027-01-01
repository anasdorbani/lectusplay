//! More about one title: who is in it, what comes with it, what it belongs to, and where all of that is known from.

use super::{MediaServer, Place, TICKS, item, list, long, people, time, words};
use crate::address::enc;
use crate::json::Json;
use crate::{Award, Cancel, Kind, Mark, MovieDetails, Problem};
use std::collections::HashSet;

/// Somebody in a title. `kind` is "actor", "director", "writer" and so on; `part` is who they play.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Role {
    pub id: String,
    pub name: String,
    pub part: String,
    pub kind: String,
    pub picture: String,
}

/// Something that comes with a title. `url` is only there for a trailer that is somewhere on the internet; everything else plays by its number.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Extra {
    pub id: String,
    pub name: String,
    /// "trailer", "behind", "scene", "deleted", "interview", "short" or "extra".
    pub kind: String,
    pub seconds: i32,
    pub picture: String,
    pub url: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Chapter {
    pub name: String,
    pub ms: i64,
    pub picture: String,
}

/// Small pictures of the whole film, many on each sheet, for the line of the player.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Timeline {
    pub sheets: Vec<String>,
    /// Of one picture.
    pub width: i32,
    pub height: i32,
    pub across: i32,
    pub down: i32,
    /// Milliseconds from one picture to the next.
    pub every: i64,
    pub count: i32,
}

/// What only a media server or Home knows about a title.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct More {
    pub tagline: String,
    pub original: String,
    pub studios: Vec<String>,
    /// "PG-13", as it is written there.
    pub age: String,
    pub countries: Vec<String>,
    pub roles: Vec<Role>,
    pub logo: String,
    pub wides: Vec<String>,
    pub extras: Vec<Extra>,
    pub chapters: Vec<Chapter>,
    /// Where the facts are from: a name and a page.
    pub from: Vec<(String, String)>,
    /// Only Home has these.
    pub marks: Vec<Mark>,
    pub awards: Vec<Award>,
}

/// Films that belong together, in the order of the story. `items` are the numbers its titles have in the lists ("1:abc"), with the seconds each lasts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Collection {
    pub id: String,
    pub name: String,
    pub about: String,
    pub picture: String,
    pub wide: String,
    pub items: Vec<(String, i32)>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Someone {
    pub name: String,
    pub about: String,
    pub picture: String,
    /// "1895-10-04", or "".
    pub born: String,
    pub died: String,
    pub place: String,
    /// What they are in, as numbers of the lists.
    pub items: Vec<(Kind, String)>,
}

fn texts(j: &Json, k: &str) -> Vec<String> {
    list(j, k).iter().filter_map(|x| if let Json::Text(s) = x { Some(s.trim().to_string()) } else { None }).filter(|s| !s.is_empty()).collect()
}
fn day(s: &str) -> String {
    s.chars().take(10).collect()
}

/// Every mark that Home knows, on the scale of its place.
pub(super) fn marks(j: &Json) -> Vec<Mark> {
    let of = |m: &Json, k: &str| m.text(k).parse::<f32>().unwrap_or(0.0);
    crate::sorted_marks(list(j, "LectusMarks").iter().take(20).filter_map(|m| Mark::told(m.text("From").trim(), of(m, "Mark"), of(m, "Of"), m.int("Votes", 0))))
}
fn awards(j: &Json) -> Vec<Award> {
    let of = |a: &Json| Award { name: a.text("Name").trim().into(), year: a.int("Year", 0), won: a.get("Won") == Some(&Json::Bool(true)), of: String::new() };
    list(j, "LectusAwards").iter().take(40).map(of).filter(|a| !a.name.is_empty()).collect()
}

impl MediaServer {
    fn image(&self, id: &str, kind: &str, tag: &str, wide: u32) -> String {
        if tag.is_empty() { String::new() } else { format!("{}/Items/{id}/Images/{kind}?tag={}&maxWidth={wide}&quality=85", self.gallery(), enc(tag)) }
    }

    pub fn details(&self, id: &str, cancel: &Cancel) -> Result<MovieDetails, Problem> {
        if self.plex {
            return self.plex_details(id, cancel);
        }
        let id = item(id);
        let (j, extras) = std::thread::scope(|s| {
            let extras = s.spawn(|| self.extras(id, cancel));
            (
                self.get(
                    &self.mine(
                        &format!("/Items/{id}"),
                        &format!("fields=Chapters,People,Studios,Taglines,ProviderIds,ExternalUrls,RemoteTrailers{}", if self.home { ",LectusMarks,LectusAwards" } else { "" }),
                    ),
                    cancel,
                ),
                extras.join().unwrap_or_default(),
            )
        });
        let j = j?;
        let wides: Vec<String> =
            texts(&j, "BackdropImageTags").iter().take(8).enumerate().map(|(n, t)| self.image(id, &if n == 0 { "Backdrop".into() } else { format!("Backdrop/{n}") }, t, 1920)).collect();
        let more = More {
            tagline: texts(&j, "Taglines").into_iter().next().unwrap_or_default(),
            original: Some(j.text("OriginalTitle")).filter(|t| *t != j.text("Name")).unwrap_or_default(),
            studios: list(&j, "Studios").iter().map(|s| s.text("Name")).filter(|n| !n.is_empty()).take(4).collect(),
            age: j.text("OfficialRating"),
            countries: texts(&j, "ProductionLocations"),
            roles: self.roles(&j),
            logo: self.image(id, "Logo", &j.get("ImageTags").map(|t| t.text("Logo")).unwrap_or_default(), 800),
            extras: extras.into_iter().chain(outside_trailers(&j)).collect(),
            chapters: self.chapters(id, &j),
            from: list(&j, "ExternalUrls").iter().map(|u| (u.text("Name"), u.text("Url"))).filter(|u| !u.0.is_empty() && u.1.starts_with("http")).collect(),
            marks: marks(&j),
            awards: awards(&j),
            wides,
        };
        Ok(MovieDetails {
            plot: j.text("Overview").trim().into(),
            cast: people(&j, &["Actor"]),
            director: people(&j, &["Director"]),
            genre: words(&j, "Genres"),
            released: day(&j.text("PremiereDate")),
            picture: self.picture(id, &j, 720),
            wide: more.wides.first().cloned().unwrap_or_default(),
            seconds: (long(&j, "RunTimeTicks") / TICKS / 1000) as i32,
            rating: j.text("CommunityRating").parse().unwrap_or(0.0),
            more,
            ..MovieDetails::default()
        })
    }

    fn roles(&self, j: &Json) -> Vec<Role> {
        let mut l: Vec<Role> = vec![];
        for p in list(j, "People") {
            let r = Role {
                id: p.text("Id"),
                name: p.text("Name").trim().into(),
                part: p.text("Role").trim().into(),
                kind: if p.text("Type") == "GuestStar" { "actor".into() } else { p.text("Type").to_lowercase() },
                picture: if p.text("Id").is_empty() { String::new() } else { self.image(&p.text("Id"), "Primary", &p.text("PrimaryImageTag"), 300) },
            };
            // Somebody who wrote and directed is one person, but an actor who also directed is shown among both.
            if !r.name.is_empty() && !l.iter().any(|x| x.name == r.name && (x.kind == "actor") == (r.kind == "actor")) && l.len() < 60 {
                l.push(r);
            }
        }
        l
    }

    /// Those that lie on the server. Without any, or when it does not say, none.
    pub fn extras(&self, id: &str, cancel: &Cancel) -> Vec<Extra> {
        if self.plex {
            return self.plex_extras_of(id, cancel);
        }
        let id = item(id);
        let of = |what: &str| match self.get(&self.mine(&format!("/Items/{id}/{what}"), ""), cancel) {
            Ok(Json::List(l)) => l,
            Ok(j) => list(&j, "Items").to_vec(),
            Err(_) => vec![],
        };
        let (trailers, rest) = std::thread::scope(|s| {
            let t = s.spawn(|| of("LocalTrailers"));
            let rest = of("SpecialFeatures");
            (t.join().unwrap_or_default(), rest)
        });
        let mut had = HashSet::new();
        let all = trailers.iter().map(|j| (j, true)).chain(rest.iter().map(|j| (j, false)));
        all.filter(|(j, _)| !j.text("Id").is_empty() && had.insert(j.text("Id")))
            .map(|(j, trailer)| Extra {
                id: j.text("Id"),
                name: j.text("Name").trim().into(),
                kind: match j.text("ExtraType").as_str() {
                    _ if trailer => "trailer",
                    "Trailer" => "trailer",
                    "BehindTheScenes" | "Featurette" => "behind",
                    "DeletedScene" => "deleted",
                    "Interview" => "interview",
                    "Scene" | "Clip" => "scene",
                    "Short" => "short",
                    _ => "extra",
                }
                .into(),
                seconds: (long(j, "RunTimeTicks") / TICKS / 1000) as i32,
                picture: self.picture(&j.text("Id"), j, 300),
                url: String::new(),
            })
            .collect()
    }

    pub(super) fn chapters(&self, id: &str, j: &Json) -> Vec<Chapter> {
        let mut l: Vec<Chapter> = list(j, "Chapters")
            .iter()
            .enumerate()
            .map(|(n, c)| Chapter { name: c.text("Name").trim().into(), ms: long(c, "StartPositionTicks") / TICKS, picture: self.image(id, &format!("Chapter/{n}"), &c.text("ImageTag"), 400) })
            .filter(|c| !c.name.is_empty())
            .collect();
        l.sort_by_key(|c| c.ms);
        l
    }

    /// The small pictures of one file of an item, the widest that is not too big.
    pub(super) fn timeline(&self, id: &str, source: &str, j: &Json) -> Option<Timeline> {
        let Some(Json::Object(files)) = j.get("Trickplay") else { return None };
        let of = files.iter().find(|(k, _)| *k == source).or(files.iter().next())?;
        let Json::Object(sizes) = &of.1 else { return None };
        let (_, t) = sizes.iter().filter_map(|(w, t)| Some((w.parse::<i32>().ok()?, t))).filter(|x| x.0 > 0).min_by_key(|x| (x.0 - 320).abs())?;
        let n = |k: &str| t.int(k, 0);
        let (across, down, count, every) = (n("TileWidth"), n("TileHeight"), n("ThumbnailCount"), long(t, "Interval"));
        if n("Width") <= 0 || n("Height") <= 0 || !(1..=100).contains(&across) || !(1..=100).contains(&down) || !(1..=100_000).contains(&count) || count / (across * down) > 1000 || every <= 0 {
            return None;
        }
        // The token goes into the address, as pictures are fetched without headers.
        let sheet = |i: i32| format!("{}/Videos/{id}/Trickplay/{}/{i}.jpg?mediaSourceId={}&ApiKey={}", self.address(), n("Width"), enc(&of.0), enc(&self.token));
        Some(Timeline { sheets: (0..(count + across * down - 1) / (across * down)).map(sheet).collect(), width: n("Width"), height: n("Height"), across, down, every, count })
    }

    /// Titles like this one, as the server sees it; the numbers of the lists.
    pub fn similar(&self, id: &str, most: u32, cancel: &Cancel) -> Result<Vec<(Kind, String)>, Problem> {
        if self.plex {
            return self.plex_similar(id, most, cancel);
        }
        let j = self.get(&self.mine(&format!("/Items/{}/Similar", item(id)), &format!("limit={most}")), cancel)?;
        Ok(self.numbers(&j))
    }

    fn numbers(&self, j: &Json) -> Vec<(Kind, String)> {
        list(j, "Items").iter().filter_map(|x| self.number(x)).collect()
    }
    /// What the lists call this item.
    fn number(&self, j: &Json) -> Option<(Kind, String)> {
        let kind = if j.text("Type") == "Series" { Kind::Series } else { Kind::Movie };
        Some((kind, self.xid(kind, j))).filter(|x| !x.1.is_empty())
    }

    /// Who somebody is, and what they are in here.
    pub fn person(&self, id: &str, cancel: &Cancel) -> Result<Someone, Problem> {
        if self.plex {
            return self.plex_person(id, cancel);
        }
        let (j, items) = std::thread::scope(|s| {
            let items = s.spawn(|| {
                let q = format!("personIds={}&recursive=true&includeItemTypes=Movie,Series&sortBy=ProductionYear&sortOrder=Descending&limit=200", enc(id));
                self.get(&self.mine("/Items", &q), cancel).map(|j| self.numbers(&j)).unwrap_or_default()
            });
            (self.get(&self.mine(&format!("/Items/{id}"), ""), cancel), items.join().unwrap_or_default())
        });
        let j = j?;
        Ok(Someone {
            name: j.text("Name"),
            about: j.text("Overview").trim().into(),
            picture: self.picture(id, &j, 720),
            born: if time(&j.text("PremiereDate")) == 0 { String::new() } else { day(&j.text("PremiereDate")) },
            died: if time(&j.text("EndDate")) == 0 { String::new() } else { day(&j.text("EndDate")) },
            place: texts(&j, "ProductionLocations").into_iter().next().unwrap_or_default(),
            items,
        })
    }

    /// All collections with what is in them.
    pub fn collections(&self, cancel: &Cancel) -> Result<Vec<Collection>, Problem> {
        if self.plex {
            return self.plex_collections(cancel);
        }
        let mut l = vec![];
        self.pages(&self.mine("/Items", "recursive=true&includeItemTypes=BoxSet&fields=Overview&sortBy=SortName&enableImageTypes=Primary,Backdrop"), cancel, |j| {
            let id = j.text("Id");
            if l.len() < 500 && !id.is_empty() {
                let wide = self.image(&id, "Backdrop", &texts(j, "BackdropImageTags").into_iter().next().unwrap_or_default(), 1920);
                l.push(Collection { name: j.text("Name"), about: j.text("Overview").trim().into(), picture: self.picture(&id, j, 720), wide, items: vec![], id });
            }
        })?;
        // One question for each; a few at a time, as a small server has little to spare.
        let next = std::sync::atomic::AtomicUsize::new(0);
        let inside: Vec<_> = std::thread::scope(|s| {
            let work = || {
                let mut out = vec![];
                while let Some(c) = l.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)).filter(|_| !cancel.is_cancelled()) {
                    let q = format!("parentId={}&sortBy=PremiereDate,ProductionYear&sortOrder=Ascending", c.id);
                    let items: Vec<_> = self
                        .get(&self.mine("/Items", &q), cancel)
                        .map(|j| list(&j, "Items").iter().filter_map(|x| Some((self.number(x)?, (long(x, "RunTimeTicks") / TICKS / 1000) as i32))).collect())
                        .unwrap_or_default();
                    out.push((c.id.clone(), items));
                }
                out
            };
            let all: Vec<_> = (0..4.min(l.len())).map(|_| s.spawn(work)).collect();
            all.into_iter().filter_map(|h| h.join().ok()).flatten().collect()
        });
        for (id, items) in inside {
            if let Some(c) = l.iter_mut().find(|c| c.id == id) {
                c.items = items.into_iter().map(|((k, id), secs)| (format!("{}:{id}", k as u8), secs)).collect();
            }
        }
        l.retain(|c| !c.items.is_empty());
        Ok(l)
    }
}

/// Trailers that are only links, such as those TMDB knows.
fn outside_trailers(j: &Json) -> Vec<Extra> {
    let of = |u: &Json| Extra { name: Some(u.text("Name")).filter(|n| !n.is_empty()).unwrap_or_else(|| "Trailer".into()), kind: "trailer".into(), url: u.text("Url"), ..Extra::default() };
    list(j, "RemoteTrailers").iter().map(of).filter(|e| e.url.starts_with("https://")).take(3).collect()
}

impl Place {
    /// Whether films can be asked from it with the token of a device: LectusPlay Home.
    pub fn is_home(&self) -> bool {
        self.lectus
    }
}
