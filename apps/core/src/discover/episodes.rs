//! Shows in depth: their seasons and episodes, with the marks of every place that has some. A whole season is one question for each place.
use super::mark::{sorted, thank};
use super::*;

const DAY: u64 = 2 * HALF_DAY;
const MONTH: u64 = 30 * DAY;
const MAZE: &str = "TVmaze (CC BY-SA)";

/// Somebody in one episode.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Played {
    pub name: String,
    pub part: String,
    pub picture: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct EpisodeTold {
    pub season: i32,
    pub number: i32,
    pub name: String,
    pub about: String,
    /// "2008-01-20", or "".
    pub date: String,
    pub minutes: i32,
    /// A picture from it, and all there are on the page of one episode.
    pub still: String,
    pub stills: Vec<String>,
    pub marks: Vec<Mark>,
    /// "series", "season" or "middle" for the end of all, of its season, or before a long break; otherwise "".
    pub finale: String,
    pub guests: Vec<Played>,
    pub director: Vec<String>,
    pub writer: Vec<String>,
    /// Only on the page of one episode.
    pub reviews: Vec<Review>,
    pub from: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SeasonTold {
    pub number: i32,
    pub name: String,
    pub about: String,
    pub picture: String,
    pub date: String,
    pub ended: String,
    pub marks: Vec<Mark>,
    /// In a list of seasons only what TVmaze says.
    pub episodes: Vec<EpisodeTold>,
    pub from: Vec<String>,
}

/// A show at the places that have episodes.
pub(super) struct Show {
    /// What TVmaze says, with its seasons, its cast and what comes next; or Null.
    pub maze: Json,
    pub imdb: String,
    pub tmdb: i32,
}

impl Show {
    pub fn id(&self) -> i32 {
        self.maze.int("id", 0)
    }
    fn over(&self) -> bool {
        self.maze.text("status") == "Ended"
    }
    fn seasons(&self) -> &[Json] {
        list(inside(&self.maze, "seasons"))
    }
    /// The last one that began.
    fn newest(&self) -> i32 {
        let today = day(0).to_string();
        self.seasons().iter().filter(|s| (1..=10).contains(&s.text("premiereDate").len()) && s.text("premiereDate") <= today).map(|s| s.int("number", 0)).max().unwrap_or(0)
    }
    /// Nothing new comes in this season.
    fn past(&self, n: i32) -> bool {
        self.over() || n > 0 && n < self.newest()
    }
    /// Its marks have settled too: it ended more than a month ago.
    fn done(&self, n: i32) -> bool {
        let end = self.seasons().iter().find(|s| s.int("number", -1) == n).map_or(String::new(), |s| s.text("endDate"));
        self.past(n) && end < day(30).to_string()
    }
}

pub(super) fn inside<'a>(j: &'a Json, k: &str) -> Option<&'a Json> {
    j.get("_embedded").and_then(|e| e.get(k))
}
fn picture(j: &Json) -> String {
    j.get("image").map_or(String::new(), |i| whole(&i.text("original")))
}
fn push(l: &mut Vec<String>, s: String) {
    if !s.is_empty() && !l.contains(&s) {
        l.push(s);
    }
}
fn fill(a: &mut String, b: String) {
    if a.is_empty() {
        *a = b;
    }
}

/// Whether two places mean the same episode by one number: places count in different ways, and a mark must not land on the wrong one.
fn fits(a: &EpisodeTold, name: &str, date: &str) -> bool {
    let days = |s: &str| s.get(..10)?.parse::<Date>().ok();
    let near = match (days(&a.date), days(date)) {
        (Some(x), Some(y)) => Some(x.since(y).is_ok_and(|d| d.get_days().abs() < 3)),
        _ => None,
    };
    let named = (!a.name.is_empty() && !name.is_empty()).then(|| same(&a.name) == same(name));
    near == Some(true) || named == Some(true) || near.is_none() && named.is_none()
}

fn from_maze(j: &Json, n: i32) -> Option<EpisodeTold> {
    let number = j.int("number", 0);
    if number < 1 {
        return None; // a special: every place counts them another way
    }
    let mut e =
        EpisodeTold { season: n, number, name: j.text("name"), about: unmarked(&j.text("summary")), date: j.text("airdate"), minutes: j.int("runtime", 0), still: picture(j), ..Default::default() };
    e.marks.extend(Mark::of_ten("TVmaze", j.get("rating"), "average", 0));
    for g in list(inside(j, "guestcast")) {
        let (Some(p), c) = (g.get("person").filter(|p| !p.text("name").is_empty()), g.get("character")) else { continue };
        let face = Some(picture(p)).filter(|x| !x.is_empty()).or_else(|| c.map(picture)).unwrap_or_default();
        e.guests.push(Played { name: p.text("name"), part: c.map_or(String::new(), |c| c.text("name")), picture: face });
    }
    for g in list(inside(j, "guestcrew")) {
        let name = g.get("person").map_or(String::new(), |p| p.text("name"));
        match g.text("guestCrewType").as_str() {
            "Director" => push(&mut e.director, name),
            "Writer" | "Teleplay" | "Story" => push(&mut e.writer, name),
            _ => {}
        }
    }
    e.from.push(MAZE.into());
    Some(e)
}

impl Discover {
    /// Asks and keeps the answer; Null when nobody has it. A show that goes on is asked about again after a day.
    pub(super) fn deep(&self, key: &str, age: u64, ask: impl FnOnce() -> Got<String>) -> Got<Json> {
        let got = self.kept(key, age, true, || match ask() {
            Err(Fail::Refused(404)) => Ok("null".into()),
            r => {
                let s = r?;
                read(&s).map(|_| s)
            }
        })?;
        read(got.as_deref().unwrap_or("null"))
    }

    /// The show of this name and time; one of another time is another show.
    pub(super) fn show(&self, name: &str, y: i32) -> Got<Show> {
        let (b, tidy) = (self.maze(), same(name));
        let mut bad = None;
        let mut id = self.deep(&format!("tvmaze/id/{tidy}/{y}"), WEEK, || {
            let j = read(&self.text(&format!("{b}/search/shows?q={}", enc(name)), 15)?)?;
            let fits = |s: &&Json| {
                let first = year(&s.text("premiered"));
                same(&s.text("name")) == tidy && (y == 0 || first == 0 || (first - y).abs() < 2)
            };
            // The very year first: two of one name can be a year apart.
            let l: Vec<&Json> = list(Some(&j)).iter().filter_map(|x| x.get("show")).filter(fits).collect();
            Ok(l.iter().find(|s| year(&s.text("premiered")) == y).or(l.first()).map_or("0".into(), |s| s.int("id", 0).to_string()))
        });
        if let Err(e) = &id {
            bad = Some(*e);
        }
        let mut show = Show { maze: Json::Null, imdb: String::new(), tmdb: 0 };
        if !matches!(&id, Ok(Json::Number(n)) if n != "0") {
            // Under another name there: Wikipedia may know it, and with it the number.
            let j = self.deep(&format!("open/show/{tidy}/{y}"), WEEK, || {
                let Some((_, q)) = self.page(Kind::Series, name, y)? else { return Ok("null".into()) };
                let j = self.sparql(&format!("SELECT ?m ?i WHERE{{OPTIONAL{{wd:{q} wdt:P8600 ?m}} OPTIONAL{{wd:{q} wdt:P345 ?i}}}} LIMIT 1"))?;
                Ok(bindings(&j).first().map_or("null".into(), |o| write(&object([("m", text(value(o, "m"))), ("i", text(value(o, "i")))]))))
            });
            match j {
                Ok(j) => {
                    show.imdb = j.text("i");
                    id = Ok(Json::Number(j.text("m").parse::<u32>().unwrap_or(0).to_string()));
                }
                Err(e) => bad = Some(e),
            }
        }
        if let Ok(Json::Number(id)) = id
            && id != "0"
        {
            let ask = |age| self.deep(&format!("tvmaze/show/{id}"), age, || self.text(&format!("{b}/shows/{id}?embed[]=seasons&embed[]=nextepisode&embed[]=cast"), 15));
            match ask(MONTH) {
                Ok(j) => show.maze = j,
                Err(e) => bad = Some(e),
            }
            if show.id() != 0 && !show.over() {
                show.maze = ask(DAY).unwrap_or(Json::Null);
            }
            if let Some(i) = show.maze.get("externals").map(|x| x.text("imdb")).filter(|i| IMDB.is_match(i)) {
                show.imdb = i;
            }
        }
        if !IMDB.is_match(&show.imdb) {
            show.imdb.clear();
        }
        if !self.keys().tmdb.is_empty() {
            let found = if show.imdb.is_empty() { None } else { self.tmdb(&format!("find/{}", show.imdb), "external_source=imdb_id", MONTH, true).ok().flatten() };
            show.tmdb = found.as_ref().and_then(|o| list(o.get("tv_results")).first()).map_or(0, |x| x.int("id", 0));
            if show.tmdb == 0 {
                show.tmdb = self.tmdb_named(name, y).unwrap_or(0);
            }
        }
        if show.id() == 0 && show.tmdb == 0 && show.imdb.is_empty() { bad.map_or(Ok(show), Err) } else { Ok(show) }
    }
    /// TMDB's number of a show, only when name and year are right.
    fn tmdb_named(&self, name: &str, y: i32) -> Got<i32> {
        let l = self.tmdb_list("search/tv", &format!("query={}", enc(name)), Kind::Series, 1, MONTH, true)?;
        let fits = |c: &&Card| [&c.name, &c.other].iter().any(|n| same(n) == same(name)) && (y == 0 || c.year == 0 || (c.year - y).abs() < 2);
        Ok(l.iter().find(fits).map_or(0, |c| c.id))
    }

    fn trakt_get(&self, path: &str, age: u64) -> Got<Json> {
        let id = self.keys().trakt;
        if id.is_empty() {
            return Ok(Json::Null);
        }
        self.deep(&format!("trakt/{path}"), age, || self.with(&format!("{}/{path}", self.trakt()), "GET", &trakt_head(&id), ""))
    }
    /// The marks of the seasons that have an item of their own at Wikidata. Of a mark without a scale nobody knows what it says.
    fn season_marks(&self, imdb: &str, age: u64) -> Got<HashMap<i32, Vec<Mark>>> {
        if imdb.is_empty() {
            return Ok(HashMap::new());
        }
        let j = self.deep(&format!("wikidata/seasons/{imdb}"), age, || {
            let q = format!("SELECT ?n ?v ?b ?d WHERE{{?f wdt:P345 \"{imdb}\". ?s p:P179 ?x. ?x ps:P179 ?f;pq:P1545 ?n. ?s p:P444 ?r. ?r ps:P444 ?v;pq:P447 ?b. OPTIONAL{{?r pq:P585 ?d}}}}");
            Ok(write(&self.sparql(&q)?))
        })?;
        let mut by: HashMap<i32, Vec<Json>> = HashMap::new();
        for o in bindings(&j) {
            if let Ok(n) = value(o, "n").parse() {
                by.entry(n).or_default().push(o.clone());
            }
        }
        let marks = |l: Vec<Json>| wikidata_marks(&object([("results", object([("bindings", Json::List(l))]))])).into_iter().map(|(k, v)| Mark::new(&k, v, 0)).collect();
        Ok(by.into_iter().map(|(n, l)| (n, marks(l))).collect())
    }

    /// All seasons of a show with their marks, to see where it is good. Their episodes are as TVmaze knows them; everything about them is in [`Discover::season`].
    pub fn seasons(&self, name: &str, y: i32) -> Vec<SeasonTold> {
        let Ok(s) = self.show(name, y) else { return vec![] };
        let age = if s.over() { MONTH } else { DAY };
        let (every, tmdb, trakt, data) = std::thread::scope(|t| {
            let a =
                t.spawn(|| if s.id() == 0 { Ok(Json::Null) } else { self.deep(&format!("tvmaze/episodes/{}", s.id()), age, || self.text(&format!("{}/shows/{}/episodes", self.maze(), s.id()), 20)) });
            let b = t.spawn(|| if s.tmdb == 0 { Ok(None) } else { self.tmdb(&format!("tv/{}", s.tmdb), "language=en-US", age, true) });
            let c = t.spawn(|| if s.imdb.is_empty() { Ok(Json::Null) } else { self.trakt_get(&format!("shows/{}/seasons?extended=full", s.imdb), age) });
            let d = t.spawn(|| self.season_marks(&s.imdb, age));
            (a.join().ok().and_then(Got::ok), b.join().ok().and_then(Got::ok).flatten(), c.join().ok().and_then(Got::ok), d.join().ok().and_then(Got::ok).unwrap_or_default())
        });
        let mut l: Vec<SeasonTold> = s.seasons().iter().filter_map(maze_season).collect();
        for x in list(tmdb.as_ref().and_then(|j| j.get("seasons"))) {
            self.add_tmdb(&mut l, x);
        }
        let every: Vec<EpisodeTold> = list(every.as_ref()).iter().filter_map(|e| from_maze(e, e.int("season", 0))).collect();
        for s in &mut l {
            let own: Vec<&EpisodeTold> = every.iter().filter(|e| e.season == s.number).collect();
            finish(s, trakt.as_ref(), &data, &own);
            // They came with one question for the whole show, so they are given along.
            s.episodes = own.into_iter().cloned().collect();
        }
        l.sort_by_key(|s| s.number);
        l
    }
    fn add_tmdb(&self, l: &mut Vec<SeasonTold>, x: &Json) {
        let n = x.int("season_number", 0);
        if n < 1 {
            return;
        }
        let at = l.iter().position(|s| s.number == n).unwrap_or_else(|| {
            l.push(SeasonTold { number: n, ..Default::default() });
            l.len() - 1
        });
        let s = &mut l[at];
        fill(&mut s.name, Some(x.text("name")).filter(|t| *t != format!("Season {n}")).unwrap_or_default());
        fill(&mut s.about, x.text("overview"));
        fill(&mut s.date, x.text("air_date"));
        fill(&mut s.picture, tmdb_picture(&self.at("tmdbimg", "https://image.tmdb.org"), &x.text("poster_path")).replace("/w1280/", "/w780/"));
        s.marks.extend(Mark::percent("TMDB", x, "vote_average", ""));
        thank(&mut s.from, "TMDB");
    }

    /// One season with all its episodes. What nobody has is empty; whoever does not answer is left out.
    pub fn season(&self, name: &str, y: i32, n: i32) -> SeasonTold {
        self.show(name, y).map(|s| self.season_of(&s, n)).unwrap_or_else(|_| SeasonTold { number: n, ..Default::default() })
    }
    fn season_of(&self, s: &Show, n: i32) -> SeasonTold {
        let age = if s.done(n) { MONTH } else { DAY };
        let mut o = s.seasons().iter().filter_map(maze_season).find(|x| x.number == n).unwrap_or(SeasonTold { number: n, ..Default::default() });
        let id = s.seasons().iter().find(|x| x.int("number", -1) == n).map_or(0, |x| x.int("id", 0));
        let omdb = self.keys().omdb;
        let (maze, tmdb, trakt, all, imdb, data) = std::thread::scope(|t| {
            let a = t.spawn(|| {
                if id == 0 {
                    Ok(Json::Null)
                } else {
                    self.deep(&format!("tvmaze/season/{id}"), age, || self.text(&format!("{}/seasons/{id}/episodes?embed[]=guestcast&embed[]=guestcrew", self.maze()), 25))
                }
            });
            let b = t.spawn(|| if s.tmdb == 0 { Ok(None) } else { self.tmdb(&format!("tv/{}/season/{n}", s.tmdb), "language=en-US", age, true) });
            let c = t.spawn(|| if s.imdb.is_empty() { Ok(Json::Null) } else { self.trakt_get(&format!("shows/{}/seasons/{n}?extended=full", s.imdb), age) });
            let d = t.spawn(|| if s.imdb.is_empty() { Ok(Json::Null) } else { self.trakt_get(&format!("shows/{}/seasons?extended=full", s.imdb), age) });
            let e = t.spawn(|| {
                if s.imdb.is_empty() || omdb.is_empty() {
                    return Ok(Json::Null);
                }
                self.deep(&format!("omdb/{}/{n}", s.imdb), age, || self.with(&format!("{}/?i={}&Season={n}&apikey={}", self.at("omdb", "https://www.omdbapi.com"), s.imdb, enc(&omdb)), "GET", &[], ""))
            });
            let f = t.spawn(|| self.season_marks(&s.imdb, age));
            (
                a.join().ok().and_then(Got::ok),
                b.join().ok().and_then(Got::ok).flatten(),
                c.join().ok().and_then(Got::ok),
                d.join().ok().and_then(Got::ok),
                e.join().ok().and_then(Got::ok),
                f.join().ok().and_then(Got::ok).unwrap_or_default(),
            )
        });
        o.episodes = list(maze.as_ref()).iter().filter_map(|e| from_maze(e, n)).collect();
        if let Some(j) = &tmdb {
            let mut l = vec![std::mem::take(&mut o)];
            // It has the number only under another name when it is a part of the show.
            l[0].number = n;
            self.add_tmdb(
                &mut l,
                &object([
                    ("season_number", Json::Number(n.to_string())),
                    ("name", text(j.text("name"))),
                    ("overview", text(j.text("overview"))),
                    ("air_date", text(j.text("air_date"))),
                    ("poster_path", text(j.text("poster_path"))),
                    ("vote_average", text(j.text("vote_average"))),
                ]),
            );
            o = l.swap_remove(0);
            for x in list(j.get("episodes")) {
                self.tmdb_episode(&mut o.episodes, x, n);
            }
        }
        for x in list(trakt.as_ref()) {
            if let Some(e) = at(&mut o.episodes, n, x.int("number", 0), &x.text("title"), &x.text("first_aired")) {
                fill(&mut e.name, x.text("title"));
                fill(&mut e.about, x.text("overview"));
                e.marks.extend(Mark::percent("Trakt", x, "rating", "votes"));
                fill(
                    &mut e.finale,
                    match x.text("episode_type").as_str() {
                        "series_finale" => "series",
                        "season_finale" => "season",
                        "mid_season_finale" => "middle",
                        _ => "",
                    }
                    .into(),
                );
                thank(&mut e.from, "Trakt");
            }
        }
        for x in list(imdb.as_ref().and_then(|j| j.get("Episodes"))) {
            if let Some(m) = Mark::of_ten("IMDb", Some(x), "imdbRating", 0)
                && let Some(e) = at(&mut o.episodes, n, x.int("Episode", 0), &x.text("Title"), &x.text("Released"))
            {
                e.marks.push(m);
                thank(&mut e.from, "OMDb (CC BY-NC)");
            }
        }
        o.episodes.sort_by_key(|e| e.number);
        for e in &mut o.episodes {
            e.marks = sorted(std::mem::take(&mut e.marks));
        }
        // The last one of a season that is over.
        let today = day(0).to_string();
        if s.past(n)
            && let Some(e) = o.episodes.last_mut().filter(|e| !e.date.is_empty() && e.date <= today)
            && matches!(e.finale.as_str(), "" | "season")
        {
            e.finale = if s.over() && n >= s.newest() { "series" } else { "season" }.into();
        }
        let l = std::mem::take(&mut o.episodes);
        finish(&mut o, all.as_ref(), &data, &l.iter().collect::<Vec<_>>());
        for f in l.iter().flat_map(|e| &e.from) {
            thank(&mut o.from, f);
        }
        o.episodes = l;
        o
    }
    fn tmdb_episode(&self, l: &mut Vec<EpisodeTold>, x: &Json, n: i32) {
        let Some(e) = at(l, n, x.int("episode_number", 0), &x.text("name"), &x.text("air_date")) else { return };
        fill(&mut e.name, x.text("name"));
        fill(&mut e.about, x.text("overview"));
        fill(&mut e.date, x.text("air_date"));
        fill(&mut e.still, self.tmdb_still(&x.text("still_path")));
        if e.minutes == 0 {
            e.minutes = x.int("runtime", 0);
        }
        e.marks.extend(Mark::percent("TMDB", x, "vote_average", "vote_count"));
        fill(
            &mut e.finale,
            match x.text("episode_type").as_str() {
                "finale" => "season",
                "mid_season" => "middle",
                _ => "",
            }
            .into(),
        );
        for g in list(x.get("guest_stars")).iter().filter(|g| !g.text("name").is_empty()) {
            let face = tmdb_picture(&self.at("tmdbimg", "https://image.tmdb.org"), &g.text("profile_path")).replace("/w1280/", "/w185/");
            match e.guests.iter_mut().find(|p| same(&p.name) == same(&g.text("name"))) {
                Some(p) => {
                    fill(&mut p.part, g.text("character"));
                    fill(&mut p.picture, face);
                }
                None => e.guests.push(Played { name: g.text("name"), part: g.text("character"), picture: face }),
            }
        }
        for c in list(x.get("crew")) {
            match c.text("job").as_str() {
                "Director" => push(&mut e.director, c.text("name")),
                "Writer" | "Teleplay" | "Story" | "Screenplay" => push(&mut e.writer, c.text("name")),
                _ => {}
            }
        }
        thank(&mut e.from, "TMDB");
    }
    fn tmdb_still(&self, path: &str) -> String {
        tmdb_picture(&self.at("tmdbimg", "https://image.tmdb.org"), path).replace("/w1280/", "/original/")
    }

    /// Everything about one episode: what its season says, and with keys more pictures and what people wrote. None when nobody knows it.
    pub fn episode(&self, name: &str, y: i32, season: i32, number: i32) -> Option<EpisodeTold> {
        let s = self.show(name, y).ok()?;
        let mut e = self.season_of(&s, season).episodes.into_iter().find(|e| e.number == number)?;
        push(&mut e.stills, e.still.clone());
        // Only where the places agree on what this episode is.
        if s.tmdb != 0
            && e.from.iter().any(|f| f == "TMDB")
            && let Ok(Some(j)) = self.tmdb(&format!("tv/{}/season/{season}/episode/{number}/images", s.tmdb), "", MONTH, true)
        {
            for x in list(j.get("stills")).iter().take(12) {
                push(&mut e.stills, self.tmdb_still(&x.text("file_path")));
            }
        }
        if e.from.iter().any(|f| f == "Trakt") {
            let said = self.trakt_get(&format!("shows/{}/seasons/{season}/episodes/{number}/comments/likes?limit=10", s.imdb), WEEK);
            e.reviews = trakt_reviews(said.ok().as_ref());
        }
        Some(e)
    }
}

/// The episode a place means, or a new one when none has this number. None when the number means another one here.
fn at<'a>(l: &'a mut Vec<EpisodeTold>, season: i32, number: i32, name: &str, date: &str) -> Option<&'a mut EpisodeTold> {
    if number < 1 {
        return None;
    }
    let i = match l.iter().position(|e| e.number == number) {
        Some(i) if fits(&l[i], name, date) => i,
        // Counted another way: by its name then.
        Some(_) => l.iter().position(|e| !name.is_empty() && same(&e.name) == same(name))?,
        None => {
            l.push(EpisodeTold { season, number, date: date.get(..10).unwrap_or("").into(), ..Default::default() });
            l.len() - 1
        }
    };
    l.get_mut(i)
}

fn maze_season(j: &Json) -> Option<SeasonTold> {
    let number = Some(j.int("number", 0)).filter(|n| *n > 0)?;
    Some(SeasonTold {
        number,
        name: j.text("name"),
        about: unmarked(&j.text("summary")),
        picture: picture(j),
        date: j.text("premiereDate"),
        ended: j.text("endDate"),
        from: vec![MAZE.into()],
        ..Default::default()
    })
}

/// The marks of a season: its own ones, and the mean of its episodes at TVmaze under a name that says so.
fn finish(s: &mut SeasonTold, trakt: Option<&Json>, data: &HashMap<i32, Vec<Mark>>, episodes: &[&EpisodeTold]) {
    if let Some(m) = list(trakt).iter().find(|x| x.int("number", -1) == s.number).and_then(|x| Mark::percent("Trakt", x, "rating", "votes")) {
        s.marks.push(m);
        thank(&mut s.from, "Trakt");
    }
    if let Some(l) = data.get(&s.number) {
        s.marks.extend(l.clone());
        thank(&mut s.from, "Wikidata");
    }
    let l: Vec<f32> = episodes.iter().flat_map(|e| &e.marks).filter(|m| m.from == "TVmaze").map(|m| m.value).collect();
    // Half of them at least, or it says nothing about the season.
    if l.len() > 1 && l.len() * 2 >= episodes.len() {
        let mean = l.iter().sum::<f32>() / l.len() as f32;
        s.marks.push(Mark::new(&format!("Mean of {} episodes at TVmaze", l.len()), format!("{mean:.1}"), 0));
    }
    s.marks = sorted(std::mem::take(&mut s.marks));
}
