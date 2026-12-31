//! How an item is told. Apps are strict here: a field that Jellyfin always has must be there, and one that is not known is left out.

use super::ask::{Made, TICKS, iso, moment};
use super::places::Places;
use super::shelf::{Index, named, sort_of};
use super::source::{end_of, source, streams};
use super::who::May;
use super::{Home, server};
use lectusplay_library::know::{Facts, Job, Look, Sort};
use lectusplay_library::{Item, Mark};
use serde_json::{Value, json};
use std::collections::HashSet;

/// Pictures without words behind a title: more are not shown anywhere.
pub const BACKDROPS: usize = 10;
pub const LOOKS: [(Look, &str); 6] = [(Look::Poster, "Primary"), (Look::Backdrop, "Backdrop"), (Look::Logo, "Logo"), (Look::Thumb, "Thumb"), (Look::Banner, "Banner"), (Look::Disc, "Disc")];

pub fn kind(i: &Item) -> &'static str {
    match i.sort {
        Sort::Movie => "Movie",
        Sort::Show => "Series",
        Sort::Season => "Season",
        Sort::Episode => "Episode",
        Sort::Extra if i.extra == "trailer" => "Trailer",
        Sort::Extra if super::around::is_music(i) => "Audio",
        Sort::Video | Sort::Extra => "Video",
        Sort::Collection => "BoxSet",
        Sort::Artist => "MusicArtist",
        Sort::Album => "MusicAlbum",
        Sort::Song => "Audio",
        Sort::PhotoAlbum => "PhotoAlbum",
        Sort::Photo => "Photo",
        Sort::Book => "Book",
        Sort::AudioBook | Sort::PodcastEpisode => "AudioBook",
        Sort::Podcast => "Folder",
    }
}
pub fn media(i: &Item) -> &'static str {
    match i.sort {
        Sort::Extra if super::around::is_music(i) => "Audio",
        Sort::Movie | Sort::Episode | Sort::Video | Sort::Extra => "Video",
        Sort::Song | Sort::AudioBook | Sort::PodcastEpisode => "Audio",
        Sort::Photo => "Photo",
        Sort::Book => "Book",
        _ => "Unknown",
    }
}
pub fn is_folder(i: &Item) -> bool {
    matches!(i.sort, Sort::Show | Sort::Season | Sort::Collection | Sort::Artist | Sort::Album | Sort::PhotoAlbum | Sort::Podcast)
}
/// How long it is, in ticks.
pub fn ticks(i: &Item) -> i64 {
    match i.ms() {
        0 => i.facts.minutes.unwrap_or(0) as i64 * 60 * TICKS,
        ms => ms.min(1 << 40) as i64 * (TICKS / 1000),
    }
}

/// What makes the address of a picture valid: nobody can guess it, and it is another one for another picture.
pub fn tag(home: &Home, id: &str, look: Look, n: usize, at: &str) -> String {
    home.watch.mark(&["picture", id, &format!("{look:?}{n}"), at])
}
/// The tag of the picture that an item has there now.
pub fn tag_of(home: &Home, i: &Item, look: Look, n: usize) -> Option<String> {
    i.facts.pictures.iter().filter(|p| p.look == look).nth(n).map(|p| tag(home, &i.id, look, n, &p.at))
}

pub struct Teller<'a> {
    pub home: &'a Home,
    pub x: &'a Index,
    server: String,
    fields: HashSet<String>,
    /// One item by itself: everything about it.
    pub full: bool,
    /// Of the person it is told to; none for nobody.
    pub places: Option<&'a Places>,
    may: &'a May,
}
impl<'a> Teller<'a> {
    pub fn new(home: &'a Home, x: &'a Index, fields: Vec<String>, full: bool, places: Option<&'a Places>, may: &'a May) -> Teller<'a> {
        Teller { home, x, server: server(home), fields: fields.into_iter().collect(), full, places, may }
    }
    fn wants(&self, k: &str) -> bool {
        self.full || self.fields.contains(k)
    }

    pub fn tell(&self, i: &Item) -> Value {
        let i = &*self.may.cut(self.x, i);
        let parts = super::shots::spread(i);
        let i = parts.as_ref().unwrap_or(i);
        let (f, file) = (&i.facts, i.files.first());
        let mut o = Made::default();
        o.put("Name", i.name()).put("ServerId", self.server.as_str()).put("Id", i.id.as_str()).put("Type", kind(i)).put("MediaType", media(i));
        o.put("IsFolder", is_folder(i)).put("LocationType", "FileSystem").put("DateCreated", iso(i.added.max(0).saturating_mul(1000)));
        o.put("CanDelete", false).put("CanDownload", file.is_some());
        o.word("LectusId", &i.old).word("LectusFolder", &i.folder).put("LectusFolders", self.may.places(self.x, i)).word("LectusEdition", file.map_or("", |f| &f.edition));
        o.some("PremiereDate", f.date.as_deref().and_then(moment)).some("ProductionYear", f.year).some("CommunityRating", f.rating.map(round));
        o.some("OfficialRating", f.age.as_deref()).some("EndDate", f.ended.as_deref().and_then(moment));
        o.some("RunTimeTicks", Some(ticks(i)).filter(|t| *t > 0));
        if let Some(x) = file {
            o.put("Container", end_of(&x.way));
            if media(i) == "Video" {
                o.put("VideoType", "VideoFile");
            }
            o.put("HasSubtitles", x.beside.iter().any(|b| !b.sound) || x.inside.of(lectusplay_library::convert::What::Subtitle).next().is_some());
            o.put("MediaSourceCount", i.files.len()).some("PartCount", Some(x.rest.len() + 1).filter(|n| *n > 1 && !super::convert::can(self.home)));
            if let Some(p) = x.inside.picture() {
                o.put("Width", p.wide).put("Height", p.high).put("IsHD", p.wide >= 1200);
            }
        }
        o.some("UserData", self.places.map(|p| p.tell(self.x, i)));
        self.pictures(&mut o, i);
        self.place(&mut o, i);
        super::music::tell(self.home, self.x, self.may, &mut o, i);
        super::shots::tell(self.home, self.x, &mut o, i);
        super::podcasts::tell(&mut o, i);
        if self.wants("overview") {
            o.some("Overview", f.about.as_deref());
        }
        if self.wants("genres") {
            o.put("Genres", f.genres.clone()).put("GenreItems", f.genres.iter().map(|g| json!({"Name": g, "Id": named("genre", g)})).collect::<Vec<_>>());
        }
        if self.wants("studios") {
            o.put("Studios", f.studios.iter().map(|g| json!({"Name": g, "Id": named("studio", g)})).collect::<Vec<_>>());
        }
        if self.wants("taglines") {
            o.put("Taglines", f.tagline.iter().cloned().collect::<Vec<_>>());
        }
        if self.wants("tags") {
            o.put("Tags", f.tags.clone());
        }
        if self.wants("people") {
            o.put("People", self.people(f));
        }
        if self.wants("productionlocations") {
            o.put("ProductionLocations", f.countries.clone());
        }
        if self.wants("originaltitle") {
            o.some("OriginalTitle", f.original.as_deref());
        }
        if self.wants("sortname") {
            o.put("SortName", sort_of(i));
        }
        if self.wants("etag") {
            o.put("Etag", self.home.watch.mark(&["item", &i.id, &self.x.shelf.rev.to_string()]));
        }
        if self.wants("providerids") {
            o.put("ProviderIds", ids(f));
        }
        if self.wants("externalurls") {
            o.put("ExternalUrls", pages(i.sort, f));
        }
        if self.wants("remotetrailers") {
            o.put("RemoteTrailers", f.trailers.iter().map(|u| json!({"Url": u, "Name": "Trailer"})).collect::<Vec<_>>());
        }
        // Every mark on the scale of its place, and the awards: only LectusPlay asks for these.
        if self.fields.contains("lectusmarks") && !f.marks.is_empty() {
            o.put("LectusMarks", f.marks.iter().map(|m| json!({"From": m.from, "Mark": round(m.mark), "Of": round(m.of), "Votes": m.votes})).collect::<Vec<_>>());
        }
        if self.fields.contains("lectusawards") && !f.awards.is_empty() {
            o.put("LectusAwards", f.awards.iter().map(|a| json!({"Name": a.name, "Year": a.year, "Won": a.won})).collect::<Vec<_>>());
        }
        let plays = matches!(media(i), "Video" | "Audio");
        if self.wants("mediasources") && file.is_some() && plays {
            o.put("MediaSources", i.files.iter().map(|f| source(i, f)).collect::<Vec<_>>());
        }
        if self.wants("mediastreams")
            && let Some(x) = file
        {
            o.put("MediaStreams", streams(i, x));
        }
        if self.wants("chapters")
            && let Some(x) = file
        {
            o.put(
                "Chapters",
                i.chapters()
                    .iter()
                    .enumerate()
                    .map(|(n, c)| {
                        let mut o = Made::default();
                        o.put("StartPositionTicks", c.ms.min(1 << 40) * 10_000).put("Name", c.name.as_str()).put("ImageDateModified", iso(x.changed.saturating_mul(1000)));
                        o.some("ImageTag", super::later::tag(self.home, x, n));
                        o.done()
                    })
                    .collect::<Vec<_>>(),
            );
        }
        if self.wants("trickplay") && file.is_some() {
            o.some("Trickplay", super::later::told(self.home, i));
        }
        if self.wants("childcount") || self.wants("recursiveitemcount") {
            self.counts(&mut o, i);
        }
        if self.full {
            super::thanks::tell(self.x, self.may, &mut o, i);
            let extras = |t: bool| self.x.shelf.within(&i.id).filter(|e| self.may.sees(self.x, e) && e.sort == Sort::Extra && e.extra != "theme" && (e.extra == "trailer") == t).count();
            o.put("LocalTrailerCount", extras(true)).put("SpecialFeatureCount", extras(false)).put("PlayAccess", "Full").put("LockData", false).put("EnableMediaSourceDisplay", true);
        }
        if i.sort == Sort::Show {
            o.put("Status", if f.ended.is_some() { "Ended" } else { "Continuing" });
        }
        if i.sort == Sort::Extra {
            o.put("ExtraType", extra(&i.extra));
        }
        o.done()
    }

    /// The tags of its pictures, and of those above it that an app shows when it has none.
    fn pictures(&self, o: &mut Made, i: &Item) {
        let mut tags = Made::default();
        for (look, name) in LOOKS.iter().filter(|l| l.0 != Look::Backdrop) {
            tags.some(name, tag_of(self.home, i, *look, 0));
        }
        o.put("ImageTags", tags.done()).put("BackdropImageTags", self.backdrops(i)).put("ImageBlurHashes", json!({}));
        if self.wants("primaryimageaspectratio")
            && let Some(p) = i.facts.pictures.iter().find(|p| p.look == Look::Poster)
        {
            let wide = matches!(i.sort, Sort::Episode | Sort::Video | Sort::Extra);
            o.put(
                "PrimaryImageAspectRatio",
                if matches!(i.sort, Sort::Artist | Sort::Album | Sort::Song | Sort::AudioBook) {
                    1.
                } else if p.wide > 0 && p.high > 0 {
                    p.wide as f64 / p.high as f64
                } else if wide {
                    16. / 9.
                } else {
                    2. / 3.
                },
            );
        }
        let Some(show) = self.x.show(i).map(|s| self.may.cut(self.x, s)) else { return };
        let show = &*show;
        o.some("SeriesPrimaryImageTag", tag_of(self.home, show, Look::Poster, 0)).some("SeriesThumbImageTag", tag_of(self.home, show, Look::Thumb, 0));
        for (look, name) in [(Look::Logo, "Logo"), (Look::Thumb, "Thumb")] {
            if let Some(t) = tag_of(self.home, show, look, 0) {
                o.put(&format!("Parent{name}ItemId"), show.id.as_str()).put(&format!("Parent{name}ImageTag"), t);
            }
        }
        let l = self.backdrops(show);
        if !l.is_empty() {
            o.put("ParentBackdropItemId", show.id.as_str()).put("ParentBackdropImageTags", l);
        }
    }
    fn backdrops(&self, i: &Item) -> Vec<String> {
        i.facts.pictures.iter().filter(|p| p.look == Look::Backdrop).take(BACKDROPS).enumerate().map(|(n, p)| tag(self.home, &i.id, Look::Backdrop, n, &p.at)).collect()
    }

    /// Where it belongs.
    fn place(&self, o: &mut Made, i: &Item) {
        let above = self.x.shelf.find(&i.parent).filter(|_| !i.parent.is_empty());
        o.put("ParentId", above.map_or_else(|| named("folder", &i.folder), |p| p.id.clone()));
        let f = &i.facts;
        if i.sort == Sort::Episode {
            o.some("IndexNumber", f.number).some("IndexNumberEnd", f.last.filter(|l| Some(*l) != f.number)).some("ParentIndexNumber", f.season);
        }
        if i.sort == Sort::Season {
            o.some("IndexNumber", f.season.or(f.number));
        }
        let Some(show) = self.x.show(i) else { return };
        o.put("SeriesName", show.name()).put("SeriesId", show.id.as_str());
        if i.sort == Sort::Episode {
            // Apps fail on an episode without a season, so then it is the show.
            o.put("SeasonId", above.map_or(show.id.as_str(), |p| p.id.as_str()));
            let name = above.filter(|p| p.sort == Sort::Season).map(|p| p.name().to_string()).filter(|n| !n.is_empty());
            o.put("SeasonName", name.unwrap_or_else(|| season_name(f.season.unwrap_or(1))));
        }
    }

    fn counts(&self, o: &mut Made, i: &Item) {
        let within = |id: &str, s: Sort| self.x.shelf.within(id).filter(|c| c.sort == s && self.may.sees(self.x, c)).count();
        match i.sort {
            Sort::Show => {
                let seasons: Vec<_> = self.x.shelf.within(&i.id).filter(|c| c.sort == Sort::Season && self.may.sees(self.x, c)).collect();
                o.put("ChildCount", seasons.len()).put("RecursiveItemCount", seasons.iter().map(|s| within(&s.id, Sort::Episode)).sum::<usize>() + within(&i.id, Sort::Episode));
            }
            Sort::Season => drop(o.put("ChildCount", within(&i.id, Sort::Episode)).put("RecursiveItemCount", within(&i.id, Sort::Episode))),
            Sort::Collection => {
                let n = i.members.iter().filter_map(|m| self.x.shelf.find(m)).filter(|m| self.may.sees(self.x, m)).count();
                o.put("ChildCount", n).put("RecursiveItemCount", n);
            }
            Sort::Artist => {
                let l = super::query::inside(self.x, i, true);
                let of = |s: Sort| l.iter().map(|n| self.x.at(*n)).filter(|c| c.sort == s && self.may.sees(self.x, c)).count();
                o.put("ChildCount", within(&i.id, Sort::Album)).put("AlbumCount", of(Sort::Album)).put("SongCount", of(Sort::Song));
            }
            Sort::PhotoAlbum => {
                let all = super::query::inside(self.x, i, true);
                o.put("ChildCount", self.x.shelf.within(&i.id).filter(|c| self.may.sees(self.x, c)).count());
                o.put("RecursiveItemCount", all.into_iter().map(|n| self.x.at(n)).filter(|c| !is_folder(c) && self.may.sees(self.x, c)).count());
            }
            Sort::Album | Sort::Podcast => drop(o.put("ChildCount", self.x.shelf.within(&i.id).filter(|c| self.may.sees(self.x, c)).count())),
            _ => {}
        }
    }

    fn people(&self, f: &Facts) -> Vec<Value> {
        let l = f.people.iter().filter(|r| !r.name.trim().is_empty()).take(if self.full { 200 } else { 30 });
        l.map(|r| {
            let id = named("person", &r.name);
            let mut o = Made::default();
            let job = match r.job {
                _ if r.part == "Author" => "Author",
                Job::Actor => "Actor",
                Job::Guest => "GuestStar",
                Job::Director => "Director",
                Job::Writer => "Writer",
                Job::Producer => "Producer",
                Job::Composer => "Composer",
                Job::Creator => "Creator",
            };
            // The picture is the same in every film, so its tag must be too.
            let picture = self.x.people().get(&id).map_or("", |p| p.picture.as_str());
            let picture = if self.may.picture(self.x, false, picture) { picture } else { "" };
            let tag = Some(picture).filter(|p| !p.is_empty()).map(|p| tag(self.home, &id, Look::Poster, 0, p));
            o.put("Name", r.name.trim()).put("Id", id).put("Role", r.part.as_str()).put("Type", job).some("PrimaryImageTag", tag);
            o.done()
        })
        .collect()
    }
    /// Somebody, as an item.
    pub fn person(&self, id: &str) -> Option<Value> {
        let p = self.x.people().get(id)?;
        let tags = if p.picture.is_empty() || !self.may.picture(self.x, false, &p.picture) { json!({}) } else { json!({"Primary": tag(self.home, id, Look::Poster, 0, &p.picture)}) };
        let mut o = json!({"Name": p.name, "ServerId": self.server, "Id": id, "Type": "Person", "MediaType": "Unknown", "IsFolder": false, "LocationType": "FileSystem", "ImageTags": tags, "BackdropImageTags": [], "ImageBlurHashes": {}});
        if self.full && !p.credit.is_empty() && o["ImageTags"]["Primary"].is_string() {
            o["LectusCredits"] = json!([format!("{}: {}", p.name, p.credit)]);
        }
        Some(o)
    }
}

pub fn season_name(n: i32) -> String {
    if n == 0 { "Specials".into() } else { format!("Season {n}") }
}
/// 7.4 and not 7.400000095.
pub fn round(r: f32) -> f64 {
    (r as f64 * 100.).round() / 100.
}

pub fn extra(kind: &str) -> &'static str {
    match kind {
        "trailer" => "Trailer",
        "deleted" => "DeletedScene",
        "making" => "BehindTheScenes",
        "interview" => "Interview",
        "scene" => "Scene",
        "short" => "Short",
        "theme" => "ThemeVideo",
        _ => "Unknown",
    }
}
/// What a marked part of a film is called there.
pub fn part(m: &Mark) -> Option<&'static str> {
    Some(match m.what.as_str() {
        "intro" => "Intro",
        "recap" => "Recap",
        "credits" => "Outro",
        "preview" => "Preview",
        "advert" => "Commercial",
        _ => return None,
    })
}

fn ids(f: &Facts) -> Value {
    let name = |k: &str| match k {
        "tmdb" => "Tmdb".to_string(),
        "imdb" => "Imdb".into(),
        "tvdb" => "Tvdb".into(),
        "tvmaze" => "TvMaze".into(),
        "wikidata" => "Wikidata".into(),
        "tmdbset" => "TmdbCollection".into(),
        k => k.into(),
    };
    Value::Object(f.ids.iter().filter(|x| !x.1.is_empty()).map(|(k, v)| (name(k), Value::from(v.as_str()))).collect())
}
/// Where it is known from, with a page for each: some of them want to be named.
fn pages(sort: Sort, f: &Facts) -> Vec<Value> {
    let show = matches!(sort, Sort::Show | Sort::Season | Sort::Episode);
    // An episode has numbers of its own, which lead to no page here.
    if matches!(sort, Sort::Season | Sort::Episode) {
        return vec![];
    }
    let id = |k: &str| f.ids.get(k).filter(|v| !v.is_empty() && v.len() < 40 && v.bytes().all(|b| b.is_ascii_alphanumeric()));
    let named = |start: &str| f.from.iter().find(|n| n.starts_with(start)).cloned().unwrap_or_else(|| start.into());
    let all = [
        ("TMDB", id("tmdb").map(|n| format!("https://www.themoviedb.org/{}/{n}", if show { "tv" } else { "movie" }))),
        ("IMDb", id("imdb").map(|n| format!("https://www.imdb.com/title/{n}"))),
        ("TVmaze", id("tvmaze").map(|n| format!("https://www.tvmaze.com/shows/{n}"))),
        ("Wikipedia", id("wikidata").filter(|_| f.from.iter().any(|n| n.starts_with("Wikipedia"))).map(|n| format!("https://www.wikidata.org/wiki/Special:GoToLinkedPage/enwiki/{n}"))),
        ("Wikidata", id("wikidata").map(|n| format!("https://www.wikidata.org/wiki/{n}"))),
    ];
    all.into_iter().filter_map(|(k, u)| Some(json!({"Name": named(k), "Url": u?}))).collect()
}
