//! TVmaze: shows, their seasons and episodes. It only speaks English; the owner's language comes from Wikidata and Wikipedia.

use crate::ask::{Fail, Got, Place};
use crate::keep::{DAY, MONTH, WEEK};
use crate::sure::{Candidate, is_sure, judge};
use crate::tidy::{enc, sentences, unmarked};
use crate::{Facts, Found, Job, Know, Look, Mark, Picture, Role, Sort};
use serde_json::Value;

const FROM: &str = "TVmaze (CC BY-SA)";

pub fn text<'a>(j: &'a Value, k: &str) -> &'a str {
    j[k].as_str().unwrap_or("")
}
pub fn list<'a>(j: &'a Value, k: &str) -> &'a [Value] {
    j[k].as_array().map_or(&[], |l| l)
}
pub fn some(s: impl Into<String>) -> Option<String> {
    Some(s.into()).filter(|s| !s.is_empty())
}
pub fn year(day: &str) -> i32 {
    day.get(..4).and_then(|y| y.parse().ok()).unwrap_or(0)
}
/// A number that is there and not nothing.
pub fn above(j: &Value) -> Option<f64> {
    j.as_f64().filter(|n| *n > 0.0)
}
fn id(j: &Value) -> String {
    j["id"].as_u64().map_or(String::new(), |n| n.to_string())
}
fn story(j: &Value) -> Option<String> {
    some(sentences(&unmarked(text(j, "summary")), 700))
}

fn role(j: &Value, job: Job) -> Option<Role> {
    let part = if j["self"] == true { "" } else { text(&j["character"], "name") };
    let face = [&j["person"]["image"], &j["character"]["image"]].into_iter().map(|i| text(i, "medium")).find(|i| !i.is_empty()).unwrap_or("");
    Some(Role { name: some(text(&j["person"], "name"))?, part: part.into(), job, picture: face.into(), ..Default::default() })
}
/// Those of a crew that a page names.
fn crew(l: &[Value], kind: &str) -> Vec<Role> {
    let job = |k: &str| match k {
        "Creator" | "Developer" => Some(Job::Creator),
        "Director" => Some(Job::Director),
        "Writer" | "Teleplay" | "Story" => Some(Job::Writer),
        "Executive Producer" | "Producer" => Some(Job::Producer),
        "Composer" | "Music" => Some(Job::Composer),
        _ => None,
    };
    let mut o: Vec<Role> = vec![];
    for r in l.iter().filter_map(|c| role(c, job(text(c, kind))?)) {
        if o.iter().filter(|x| x.job == r.job).count() < 5 && !o.iter().any(|x| x.job == r.job && x.name == r.name) {
            o.push(r);
        }
    }
    o
}

fn pictures(show: &Value) -> Vec<Picture> {
    let mut l: Vec<Picture> = vec![];
    for i in list(&show["_embedded"], "images") {
        let look = match text(i, "type") {
            "poster" => Look::Poster,
            "background" => Look::Backdrop,
            "banner" => Look::Banner,
            "typography" => Look::Logo,
            _ => continue,
        };
        let o = &i["resolutions"]["original"];
        let size = |k: &str| o[k].as_u64().unwrap_or(0) as u32;
        if let Some(at) = some(text(o, "url")) {
            l.push(Picture { look, at, wide: size("width"), high: size("height"), votes: if i["main"] == true { 2.0 } else { 1.0 }, ..Default::default() });
        }
    }
    let main = text(&show["image"], "original");
    if !main.is_empty() && !l.iter().any(|p| p.at == main) {
        l.push(Picture { at: main.into(), votes: 2.0, ..Default::default() });
    }
    l.sort_by(|a, b| b.votes.total_cmp(&a.votes));
    l
}

fn facts(j: &Value) -> Facts {
    let e = &j["_embedded"];
    let mut people = crew(list(e, "crew"), "type");
    people.extend(list(e, "cast").iter().take(40).filter_map(|c| role(c, Job::Actor)));
    let from = [&j["network"], &j["webChannel"]];
    let mut ids = vec![("tvmaze", some(id(j))), ("imdb", some(text(&j["externals"], "imdb")))];
    ids.push(("tvdb", j["externals"]["thetvdb"].as_u64().map(|n| n.to_string())));
    Facts {
        name: some(text(j, "name")),
        about: story(j),
        year: Some(year(text(j, "premiered"))).filter(|y| *y > 0),
        date: some(text(j, "premiered")),
        ended: some(text(j, "ended")),
        minutes: above(&j["averageRuntime"]).or(above(&j["runtime"])).map(|m| m as u32),
        rating: above(&j["rating"]["average"]).map(|r| r as f32),
        marks: Mark::ten("TVmaze", above(&j["rating"]["average"]).map(|r| r as f32), 0),
        genres: list(j, "genres").iter().filter_map(|g| g.as_str()).map(String::from).collect(),
        studios: from.iter().filter_map(|n| some(text(n, "name"))).collect(),
        countries: from.iter().filter_map(|n| some(text(&n["country"], "name"))).take(1).collect(),
        people,
        ids: ids.into_iter().filter_map(|(k, v)| Some((k.to_string(), v?))).collect(),
        pictures: pictures(j),
        from: vec![FROM.into()],
        ..Default::default()
    }
}

fn episode(j: &Value, season: i32) -> Facts {
    let e = &j["_embedded"];
    let mut people = crew(list(e, "guestcrew"), "guestCrewType");
    people.extend(list(e, "guestcast").iter().take(20).filter_map(|c| role(c, Job::Guest)));
    Facts {
        name: some(text(j, "name")),
        about: story(j),
        date: some(text(j, "airdate")),
        year: Some(year(text(j, "airdate"))).filter(|y| *y > 0),
        minutes: above(&j["runtime"]).map(|m| m as u32),
        rating: above(&j["rating"]["average"]).map(|r| r as f32),
        marks: Mark::ten("TVmaze", above(&j["rating"]["average"]).map(|r| r as f32), 0),
        season: Some(season),
        // A special has none: everybody counts them another way.
        number: j["number"].as_i64().map(|n| n as i32),
        people,
        ids: some(id(j)).map(|i| ("tvmaze".to_string(), i)).into_iter().collect(),
        pictures: some(text(&j["image"], "original")).map(|at| Picture { at, ..Default::default() }).into_iter().collect(),
        from: vec![FROM.into()],
        ..Default::default()
    }
}

impl Know {
    fn maze(&self, path: &str, age: u64) -> Got<Value> {
        let s = self.kept(&format!("maze/{path}"), age, || {
            let j = self.json(Place::Maze, &format!("{}/{path}", self.at("tvmaze", "https://api.tvmaze.com")), &[])?;
            Ok(j.to_string())
        })?;
        serde_json::from_str(if s.is_empty() { "null" } else { &s }).map_err(|_| Fail::Down(Place::Maze))
    }
    fn maze_show(&self, key: &str, age: u64) -> Got<Value> {
        if key.is_empty() || key.len() > 10 || !key.bytes().all(|b| b.is_ascii_digit()) {
            return Err(Fail::Gone);
        }
        let j = self.maze(&format!("shows/{key}?embed[]=cast&embed[]=crew&embed[]=seasons&embed[]=images&embed[]=akas"), age)?;
        if j["id"].is_u64() { Ok(j) } else { Err(Fail::Gone) }
    }

    fn maze_found(j: &Value) -> Candidate {
        let found = Found {
            from: "tvmaze".into(),
            key: id(j),
            name: text(j, "name").into(),
            year: year(text(j, "premiered")),
            about: sentences(&unmarked(text(j, "summary")), 200),
            picture: text(&j["image"], "medium").into(),
            ..Default::default()
        };
        let names = list(&j["_embedded"], "akas").iter().filter_map(|a| some(text(a, "name"))).collect();
        Candidate { found, names, known: j["weight"].as_f64().unwrap_or(0.0) as f32 / 100.0 }
    }

    /// Shows of this name, the best first. The other names of the first few are only asked for when no first name fits.
    pub(crate) fn maze_search(&self, name: &str, wanted: i32) -> Got<Vec<Found>> {
        if name.trim().is_empty() {
            return Ok(vec![]);
        }
        let j = self.maze(&format!("search/shows?q={}", enc(name.trim())), WEEK)?;
        let mut l: Vec<Candidate> = j.as_array().into_iter().flatten().map(|x| Self::maze_found(&x["show"])).filter(|c| !c.found.key.is_empty()).collect();
        let first = judge(name, wanted, l.clone());
        if is_sure(&first) {
            return Ok(first);
        }
        for c in l.iter_mut().filter(|c| wanted == 0 || (c.found.year - wanted).abs() < 2).take(2) {
            let akas = self.maze(&format!("shows/{}/akas", c.found.key), MONTH)?;
            c.names = akas.as_array().into_iter().flatten().filter_map(|a| some(text(a, "name"))).collect();
        }
        Ok(judge(name, wanted, l))
    }

    /// Its number at TVmaze from the one at IMDb or TheTVDB, or "".
    pub(crate) fn maze_lookup(&self, place: &str, id: &str) -> Got<String> {
        if id.is_empty() || id.len() > 12 || !id.bytes().all(|b| b.is_ascii_alphanumeric()) {
            return Ok(String::new());
        }
        self.kept(&format!("maze/lookup/{place}/{id}"), MONTH, || {
            let to = self.asker.leads(Place::Maze, &format!("{}/lookup/shows?{place}={id}", self.at("tvmaze", "https://api.tvmaze.com")))?;
            Ok(to.rsplit('/').next().filter(|n| n.bytes().all(|b| b.is_ascii_digit())).unwrap_or("").to_string())
        })
    }
    pub(crate) fn maze_one(&self, key: &str) -> Got<Found> {
        Ok(Found { sure: 1.0, ..Self::maze_found(&self.maze_show(key, MONTH)?).found })
    }

    /// The numbers its item at Wikidata may have, the surest first.
    fn maze_ids(key: &str, f: &Facts) -> [(&'static str, String); 3] {
        let id = |k: &str| f.ids.get(k).cloned().unwrap_or_default();
        [("P8600", key.to_string()), ("P345", id("imdb")), ("P4835", id("tvdb"))]
    }
    fn maze_alone(&self, key: &str) -> Got<Facts> {
        let mut j = self.maze_show(key, MONTH)?;
        if text(&j, "status") != "Ended" {
            j = self.maze_show(key, WEEK)?;
        }
        Ok(facts(&j))
    }
    /// A show at TVmaze, and what is kept of it from Wikidata and Wikipedia: nobody there is asked.
    pub(crate) fn maze_first(&self, key: &str) -> Got<Facts> {
        let mut f = self.maze_alone(key)?;
        if let Some((_, o)) = self.keep.get(&format!("open/show/{key}"), MONTH).and_then(|item| self.open_had(Sort::Show, &item)) {
            join(&mut f, o, self.place().0 == "en");
        }
        Ok(f)
    }
    pub(crate) fn maze_level(&self, key: &str) -> u8 {
        match self.keep.get(&format!("open/show/{key}"), MONTH) {
            None => 1,
            Some(i) if i.is_empty() => 3,
            Some(i) => self.open_had(Sort::Show, &i).map_or(1, |h| h.0),
        }
    }
    /// Asks Wikidata and Wikipedia about these shows, for `maze_first`.
    pub(crate) fn maze_join(&self, keys: &[String], level: u8) -> Got<()> {
        let mut new = vec![];
        for k in keys.iter().filter(|k| self.keep.get(&format!("open/show/{k}"), MONTH).is_none()) {
            match self.maze_alone(k) {
                Ok(f) => new.push((k, Self::maze_ids(k, &f))),
                Err(Fail::Gone) => self.keep.put(&format!("open/show/{k}"), ""),
                Err(e) => return Err(e),
            }
        }
        let numbers = new.iter().flat_map(|n| n.1.clone()).collect::<Vec<_>>();
        // When that is down each is searched for.
        if let Err(Fail::Stopped) = self.numbered(&numbers) {
            return Err(Fail::Stopped);
        }
        let mut of: Vec<(&String, Vec<String>)> = vec![];
        for (k, ids) in new {
            of.push((k, ids.iter().map(|(p, v)| self.with_id(p, v)).collect::<Got<_>>()?));
        }
        let items = self.items(&of.iter().flat_map(|x| x.1.clone()).collect::<Vec<_>>())?;
        for (k, l) in of {
            // Some numbers there are those of a single film with the same hero.
            let q = l.into_iter().find(|q| items.get(q).is_some_and(|i| i.is(Sort::Show))).unwrap_or_default();
            self.keep.put(&format!("open/show/{k}"), &q);
        }
        let known: Vec<String> = keys.iter().filter_map(|k| self.keep.get(&format!("open/show/{k}"), MONTH)).filter(|q| !q.is_empty()).collect();
        self.open_many(Sort::Show, &known, level).map(drop)
    }
    /// A show at TVmaze, with what Wikidata and Wikipedia have in the owner's language.
    pub(crate) fn maze_facts(&self, key: &str) -> Got<Facts> {
        self.maze_alone(key)?;
        self.maze_join(&[key.to_string()], 3)?;
        self.maze_first(key)
    }

    /// A season and its episodes. The newest one of a show that goes on is looked at every day.
    pub(crate) fn maze_season(&self, key: &str, n: i32) -> Got<(Facts, Vec<Facts>)> {
        let mut j = self.maze_show(key, MONTH)?;
        let newest = |j: &Value| list(&j["_embedded"], "seasons").iter().filter_map(|s| s["number"].as_i64()).max().unwrap_or(0) as i32;
        let mut age = MONTH;
        if text(&j, "status") != "Ended" && (n >= newest(&j) || n == 0) {
            age = DAY;
            j = self.maze_show(key, DAY)?;
        }
        let mut f = Facts { season: Some(n), from: vec![FROM.into()], ..Default::default() };
        if n == 0 {
            let all = self.maze(&format!("shows/{key}/episodes?specials=1"), age)?;
            return Ok((f, all.as_array().into_iter().flatten().filter(|e| e["number"].is_null()).map(|e| episode(e, 0)).collect()));
        }
        let Some(s) = list(&j["_embedded"], "seasons").iter().find(|s| s["number"].as_i64() == Some(n as i64)) else { return Ok((f, vec![])) };
        f.name = some(text(s, "name"));
        f.about = story(s);
        f.date = some(text(s, "premiereDate"));
        f.year = Some(year(text(s, "premiereDate"))).filter(|y| *y > 0);
        f.ended = some(text(s, "endDate"));
        f.ids.insert("tvmaze".into(), id(s));
        f.pictures = some(text(&s["image"], "original")).map(|at| Picture { at, ..Default::default() }).into_iter().collect();
        let l = self.maze(&format!("seasons/{}/episodes?embed[]=guestcast&embed[]=guestcrew", id(s)), age)?;
        let l: Vec<Facts> = l.as_array().into_iter().flatten().map(|e| episode(e, n)).collect();
        let had: Vec<f32> = l.iter().filter_map(|e| e.rating).collect();
        // It has no marks of its own for a season; of less than half the episodes a mean says nothing.
        if had.len() > 1 && had.len() * 2 >= l.len() {
            let mean = had.iter().sum::<f32>() / had.len() as f32;
            f.marks = Mark::ten(&format!("Mean of {} episodes at TVmaze", had.len()), Some((mean * 10.0).round() / 10.0), 0);
        }
        Ok((f, l))
    }
}

/// Adds what the open places know to what TVmaze says. In another language than English their words come first.
fn join(f: &mut Facts, o: Facts, english: bool) {
    fn fill<T>(a: &mut Option<T>, b: Option<T>) {
        if a.is_none() {
            *a = b;
        }
    }
    if !english {
        f.name = o.name.or(f.name.take());
        f.about = o.about.or(f.about.take());
        if !o.genres.is_empty() {
            f.genres = o.genres;
        }
    } else if f.genres.is_empty() {
        f.genres = o.genres;
        fill(&mut f.about, o.about);
    } else {
        fill(&mut f.about, o.about);
    }
    fill(&mut f.original, o.original);
    fill(&mut f.date, o.date);
    fill(&mut f.year, o.year);
    fill(&mut f.minutes, o.minutes);
    fill(&mut f.age, o.age);
    if !o.countries.is_empty() {
        f.countries = o.countries;
    }
    for s in o.studios {
        if !f.studios.contains(&s) {
            f.studios.push(s);
        }
    }
    let had = |p: &[Role], job: Job| p.iter().any(|r| r.job == job);
    let new: Vec<Role> = o.people.into_iter().filter(|r| !had(&f.people, r.job)).collect();
    f.people.extend(new);
    for (k, v) in o.ids {
        f.ids.entry(k).or_insert(v);
    }
    f.marks.extend(o.marks);
    f.awards = o.awards;
    f.pictures.extend(o.pictures);
    f.trailers.extend(o.trailers);
    f.from.extend(o.from);
}
