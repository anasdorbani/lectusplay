//! TMDB, with the owner's own key. The key is never part of what is kept.

use crate::ask::{Fail, Got, Place};
use crate::keep::{DAY, MONTH, WEEK};
use crate::maze::{above, list, some, text, year};
use crate::sure::{Candidate, is_sure, judge};
use crate::tidy::enc;
use crate::{Facts, Found, Job, Know, Look, Mark, Picture, Role, Sort};
use serde_json::Value;

/// So many of one look are enough to choose from.
const PICTURES: usize = 12;

fn word(sort: Sort) -> &'static str {
    if sort == Sort::Show { "tv" } else { "movie" }
}
fn id(j: &Value) -> String {
    j["id"].as_u64().map_or(String::new(), |n| n.to_string())
}
fn number(key: &str) -> Got<&str> {
    if !key.is_empty() && key.len() < 12 && key.bytes().all(|b| b.is_ascii_digit()) { Ok(key) } else { Err(Fail::Gone) }
}

/// A text in the owner's language, with their country first, then in English. Its own fields may already be a fallback that nobody can read.
fn said(j: &Value, field: &str, (language, country): (&str, &str)) -> Option<String> {
    let all = list(&j["translations"], "translations");
    let of = |l: &str, c: &str| all.iter().filter(|t| text(t, "iso_639_1") == l && (c.is_empty() || text(t, "iso_3166_1") == c)).find_map(|t| some(text(&t["data"], field)));
    of(language, country).or_else(|| of(language, ""))
}
fn name(j: &Value, sort: Sort, place: (&str, &str)) -> Option<String> {
    let (n, o) = if sort == Sort::Show { ("name", "original_name") } else { ("title", "original_title") };
    let (own, original) = (text(j, n), text(j, o));
    // Not translated: TMDB gives the original name, which may be in letters the owner does not read.
    let given = some(own).filter(|x| x != original || text(j, "original_language") == place.0);
    said(j, n, place).or(given).or_else(|| said(j, n, ("en", "US"))).or_else(|| some(own)).or_else(|| some(original))
}

fn jobs(l: &[Value]) -> Vec<(Job, &Value)> {
    let job = |w: &str| match w {
        "Creator" => Some(Job::Creator),
        "Director" => Some(Job::Director),
        "Writer" | "Screenplay" | "Story" | "Teleplay" => Some(Job::Writer),
        "Producer" | "Executive Producer" => Some(Job::Producer),
        "Original Music Composer" | "Composer" | "Music" => Some(Job::Composer),
        _ => None,
    };
    let mut o: Vec<(Job, &Value)> = vec![];
    for p in l {
        // A film has "job", all episodes of a show together have "jobs".
        for w in [text(p, "job")].into_iter().chain(list(p, "jobs").iter().map(|j| text(j, "job"))) {
            if let Some(j) = job(w)
                && !o.iter().any(|x| x.0 == j && x.1["id"] == p["id"])
                && o.iter().filter(|x| x.0 == j).count() < 5
            {
                o.push((j, p));
            }
        }
    }
    o
}

fn tmdb_mark(j: &Value) -> Vec<Mark> {
    Mark::ten("TMDB", above(&j["vote_average"]).map(|r| r as f32), above(&j["vote_count"]).unwrap_or(0.0) as u32)
}

impl Know {
    fn tmdb_ask(&self, path: &str, query: &str, key: &str) -> Got<Value> {
        let at = format!("{}/3/{path}?", self.at("tmdb", "https://api.themoviedb.org"));
        // Short keys go in the address, long ones in a header.
        if key.len() < 60 {
            self.json(Place::Tmdb, &format!("{at}api_key={}&{query}", enc(key)), &[])
        } else {
            self.json(Place::Tmdb, &format!("{at}{query}"), &[("Authorization", &format!("Bearer {key}"))])
        }
    }
    pub(crate) fn tmdb_try(&self, key: &str) -> Got<()> {
        self.tmdb_ask("configuration", "", key).map(|_| ())
    }
    /// Null when TMDB does not have it.
    fn tmdb(&self, path: &str, query: &str, age: u64) -> Got<Value> {
        let s = self.kept(&format!("tmdb/{path}?{query}"), age, || Ok(self.tmdb_ask(path, query, &self.key())?.to_string()))?;
        serde_json::from_str(if s.is_empty() { "null" } else { &s }).map_err(|_| Fail::Down(Place::Tmdb))
    }
    /// "fr-CA" where TMDB has that, otherwise "fr".
    fn tmdb_language(&self) -> String {
        const PAIRS: [&str; 14] = ["en-US", "en-GB", "en-CA", "en-AU", "fr-FR", "fr-CA", "es-ES", "es-MX", "pt-PT", "pt-BR", "zh-CN", "zh-TW", "zh-HK", "de-DE"];
        let (l, c) = self.place();
        let l = if l == "nb" { "no".into() } else { l };
        let pair = format!("{l}-{c}");
        if PAIRS.contains(&pair.as_str()) { pair } else { l }
    }
    fn tmdb_picture(&self, size: &str, path: &str) -> String {
        if path.starts_with('/') { format!("{}/t/p/{size}{path}", self.at("tmdbimg", "https://image.tmdb.org")) } else { String::new() }
    }

    // ---- finding

    fn tmdb_found(&self, j: &Value, sort: Sort) -> Candidate {
        let (n, o, d) = if sort == Sort::Show { ("name", "original_name", "first_air_date") } else { ("title", "original_title", "release_date") };
        let found = Found {
            from: "tmdb".into(),
            key: id(j),
            name: text(j, n).into(),
            original: text(j, o).into(),
            year: year(text(j, d)),
            about: text(j, "overview").into(),
            picture: self.tmdb_picture("w185", text(j, "poster_path")),
            sure: 0.0,
        };
        Candidate { found, names: vec![], known: j["vote_count"].as_f64().unwrap_or(0.0) as f32 / 2000.0 }
    }

    /// With the year first, then without, then under English names; at last the other names of the first two.
    pub(crate) fn tmdb_search(&self, sort: Sort, name: &str, wanted: i32) -> Got<Vec<Found>> {
        if name.trim().is_empty() {
            return Ok(vec![]);
        }
        let (language, when) = (self.tmdb_language(), if sort == Sort::Show { "first_air_date_year" } else { "year" });
        let mut all: Vec<Candidate> = vec![];
        let mut l = vec![];
        for (language, dated) in [(language.as_str(), true), (&language, false), ("en-US", false)] {
            if dated && wanted == 0 || is_sure(&l) || language == "en-US" && self.place().0 == "en" && !all.is_empty() {
                continue;
            }
            let dated = if dated { format!("&{when}={wanted}") } else { String::new() };
            let j = self.tmdb(&format!("search/{}", word(sort)), &format!("query={}&include_adult=false&language={language}{dated}", enc(name.trim())), WEEK)?;
            for c in list(&j, "results").iter().map(|x| self.tmdb_found(x, sort)).filter(|c| !c.found.key.is_empty()) {
                match all.iter_mut().find(|a| a.found.key == c.found.key) {
                    Some(a) => a.names.push(c.found.name),
                    None => all.push(c),
                }
            }
            l = judge(name, wanted, all.clone());
        }
        if !is_sure(&l) {
            for c in all.iter_mut().filter(|c| wanted == 0 || (c.found.year - wanted).abs() < 2).take(2) {
                let j = self.tmdb(&format!("{}/{}/alternative_titles", word(sort), c.found.key), "", MONTH)?;
                c.names.extend(list(&j, "titles").iter().chain(list(&j, "results")).filter_map(|t| some(text(t, "title"))));
            }
            l = judge(name, wanted, all);
        }
        Ok(l)
    }

    /// The one with this number, there or elsewhere.
    pub(crate) fn tmdb_by_id(&self, sort: Sort, from: &str, key: &str) -> Got<Found> {
        let source = match from {
            "tmdb" => {
                let j = self.tmdb(&format!("{}/{}", word(sort), number(key)?), &self.tmdb_all(sort), MONTH)?;
                let c = self.tmdb_found(&j, sort);
                return if c.found.key.is_empty() { Err(Fail::Gone) } else { Ok(Found { sure: 1.0, ..c.found }) };
            }
            "imdb" => "imdb_id",
            "tvdb" if sort == Sort::Show => "tvdb_id",
            "wikidata" => "wikidata_id",
            _ => return Err(Fail::Gone),
        };
        if key.len() > 20 || !key.bytes().all(|b| b.is_ascii_alphanumeric()) {
            return Err(Fail::Gone);
        }
        let j = self.tmdb(&format!("find/{key}"), &format!("external_source={source}&language={}", self.tmdb_language()), MONTH)?;
        let first = list(&j, if sort == Sort::Show { "tv_results" } else { "movie_results" }).first().ok_or(Fail::Gone)?;
        Ok(Found { sure: 1.0, ..self.tmdb_found(first, sort).found })
    }

    // ---- facts

    /// Everything in one question.
    fn tmdb_all(&self, sort: Sort) -> String {
        let l = self.tmdb_language();
        let short = l.split('-').next().unwrap_or("en").to_string();
        let ages = if sort == Sort::Show { "aggregate_credits,content_ratings" } else { "credits,release_dates" };
        let words = if short == "en" { "en,null".to_string() } else { format!("{short},null,en") };
        format!("language={l}&append_to_response={ages},videos,images,external_ids,keywords,translations&include_image_language={words}&include_video_language={short},en")
    }

    fn tmdb_role(&self, j: &Value, part: &str, job: Job) -> Option<Role> {
        Some(Role { name: some(text(j, "name"))?, part: part.into(), job, picture: self.tmdb_picture("w185", text(j, "profile_path")), id: id(j), ..Default::default() })
    }

    /// The owner's language first, then without words, then English; the wide ones without words first, as those with words are something else.
    fn tmdb_pictures(&self, j: &Value) -> Vec<Picture> {
        let language = self.tmdb_language();
        let own = language.split('-').next().unwrap_or("en");
        let mut o = vec![];
        for (kind, look, size, one) in [
            ("posters", Look::Poster, "w780", "poster_path"),
            ("backdrops", Look::Backdrop, "w1280", "backdrop_path"),
            ("logos", Look::Logo, "w500", ""),
            ("stills", Look::Poster, "original", "still_path"),
        ] {
            let mut l: Vec<Picture> = list(&j["images"], kind)
                .iter()
                .filter_map(|p| {
                    let (n, words) = (|k: &str| p[k].as_u64().unwrap_or(0) as u32, text(p, "iso_639_1"));
                    let look = if look == Look::Backdrop && !words.is_empty() { Look::Thumb } else { look };
                    let at = some(self.tmdb_picture(size, text(p, "file_path")))?;
                    Some(Picture { look, at, language: words.into(), wide: n("width"), high: n("height"), votes: above(&p["vote_average"]).unwrap_or(0.0) as f32, ..Default::default() })
                })
                .collect();
            let place = |p: &Picture| {
                if p.language == own {
                    0
                } else if p.language.is_empty() {
                    1
                } else {
                    2
                }
            };
            l.sort_by(|a, b| place(a).cmp(&place(b)).then(b.votes.total_cmp(&a.votes)));
            let first = self.tmdb_picture(size, text(j, one));
            if l.is_empty() && !first.is_empty() {
                l.push(Picture { look, at: first, ..Default::default() });
            }
            for look in [look, Look::Thumb] {
                o.extend(l.iter().filter(|p| p.look == look).take(PICTURES).cloned());
            }
        }
        o
    }

    /// As the owner's country marks it, otherwise the United States.
    fn tmdb_age(&self, j: &Value) -> Option<String> {
        let country = self.place().1;
        let of = |c: &str| {
            let films = list(&j["release_dates"], "results").iter().filter(|r| text(r, "iso_3166_1") == c).flat_map(|r| list(r, "release_dates"));
            // In cinemas first.
            let mut films: Vec<_> = films.filter(|r| !text(r, "certification").is_empty()).collect();
            films.sort_by_key(|r| (r["type"].as_i64().unwrap_or(9) - 3).abs());
            let show = list(&j["content_ratings"], "results").iter().find(|r| text(r, "iso_3166_1") == c).map(|r| text(r, "rating"));
            let mark = films.first().map(|r| text(r, "certification")).or(show).unwrap_or("");
            some(if c == "DE" && mark.bytes().all(|b| b.is_ascii_digit()) && !mark.is_empty() { format!("FSK {mark}") } else { mark.to_string() })
        };
        of(&country).or_else(|| of("US"))
    }

    pub(crate) fn tmdb_facts(&self, sort: Sort, key: &str) -> Got<Facts> {
        let show = sort == Sort::Show;
        let path = format!("{}/{}", word(sort), number(key)?);
        let j = self.tmdb(&path, &self.tmdb_all(sort), MONTH)?;
        if j["id"].is_null() {
            return Err(Fail::Gone);
        }
        let (l, c) = self.place();
        let place = (if l == "nb" { "no" } else { &l }, c.as_str());
        let story = |k: &str| some(text(&j, k)).or_else(|| said(&j, k, place)).or_else(|| said(&j, k, ("en", "US")));
        let names = |k: &str| list(&j, k).iter().filter_map(|x| some(text(x, "name"))).collect::<Vec<_>>();

        let credits = &j[if show { "aggregate_credits" } else { "credits" }];
        let mut people: Vec<Role> = list(&j, "created_by").iter().filter_map(|p| self.tmdb_role(p, "", Job::Creator)).collect();
        let crew: Vec<Role> = jobs(list(credits, "crew")).into_iter().filter_map(|(job, p)| self.tmdb_role(p, "", job)).collect();
        let (front, back): (Vec<Role>, Vec<Role>) = crew.into_iter().partition(|r| matches!(r.job, Job::Creator | Job::Director | Job::Writer));
        people.extend(front);
        people.extend(list(credits, "cast").iter().take(40).filter_map(|p| self.tmdb_role(p, some(text(p, "character")).as_deref().unwrap_or(text(&p["roles"][0], "character")), Job::Actor)));
        people.extend(back);

        let mut trailers: Vec<&Value> = list(&j["videos"], "results").iter().filter(|v| text(v, "site") == "YouTube" && text(v, "type") == "Trailer" && !text(v, "key").is_empty()).collect();
        trailers.sort_by_key(|v| (text(v, "iso_639_1") != place.0, v["official"] != true));
        let keywords = &j["keywords"];
        let day = text(&j, if show { "first_air_date" } else { "release_date" });
        let minutes = above(&j["runtime"]).or(above(&j["episode_run_time"][0])).or(above(&j["last_episode_to_air"]["runtime"]));
        let ids = [
            ("tmdb", some(id(&j))),
            ("imdb", some(text(&j["external_ids"], "imdb_id")).or(some(text(&j, "imdb_id")))),
            ("tvdb", j["external_ids"]["tvdb_id"].as_u64().map(|n| n.to_string())),
            ("wikidata", some(text(&j["external_ids"], "wikidata_id"))),
            ("tmdbset", some(id(&j["belongs_to_collection"]))),
        ];
        Ok(Facts {
            name: name(&j, sort, place),
            original: some(text(&j, if show { "original_name" } else { "original_title" })),
            tagline: story("tagline"),
            about: story("overview"),
            year: Some(year(day)).filter(|y| *y > 0),
            date: some(day),
            ended: some(text(&j, "last_air_date")).filter(|_| matches!(text(&j, "status"), "Ended" | "Canceled")),
            minutes: minutes.map(|m| m as u32),
            rating: above(&j["vote_average"]).map(|r| r as f32),
            votes: above(&j["vote_count"]).map(|n| n as u32),
            marks: tmdb_mark(&j),
            age: self.tmdb_age(&j),
            genres: names("genres"),
            studios: [names("networks"), names("production_companies")].concat().into_iter().take(6).collect(),
            countries: names("production_countries"),
            tags: list(keywords, "keywords").iter().chain(list(keywords, "results")).filter_map(|k| some(text(k, "name"))).take(20).collect(),
            people,
            ids: ids.into_iter().filter_map(|(k, v)| Some((k.to_string(), v?))).collect(),
            pictures: self.tmdb_pictures(&j),
            collection: some(text(&j["belongs_to_collection"], "name")).map(|n| (n, id(&j["belongs_to_collection"]))),
            trailers: trailers.into_iter().take(3).map(|v| format!("https://www.youtube.com/watch?v={}", enc(text(v, "key")))).collect(),
            from: vec!["TMDB".into()],
            ..Default::default()
        })
    }

    pub(crate) fn tmdb_season(&self, key: &str, n: i32) -> Got<(Facts, Vec<Facts>)> {
        let show = self.tmdb(&format!("tv/{}", number(key)?), &self.tmdb_all(Sort::Show), MONTH)?;
        let over = matches!(text(&show, "status"), "Ended" | "Canceled");
        let age = if !over && (n == 0 || n as i64 >= show["number_of_seasons"].as_i64().unwrap_or(0)) { DAY } else { MONTH };
        let path = format!("tv/{key}/season/{n}");
        let ask = |language: &str| self.tmdb(&path, &format!("language={language}"), age);
        let mut f = Facts { season: Some(n), from: vec!["TMDB".into()], ..Default::default() };
        let j = ask(&self.tmdb_language())?;
        if j["episodes"].is_null() {
            return Ok((f, vec![]));
        }
        let l = list(&j, "episodes");
        // Stories nobody translated: once more in English.
        let missing = self.place().0 != "en" && (l.iter().any(|e| text(e, "overview").is_empty()) || text(&j, "overview").is_empty());
        let english = if missing { ask("en-US")? } else { Value::Null };
        f.name = some(text(&j, "name"));
        f.about = some(text(&j, "overview")).or_else(|| some(text(&english, "overview")));
        f.date = some(text(&j, "air_date"));
        f.year = Some(year(text(&j, "air_date"))).filter(|y| *y > 0);
        f.rating = above(&j["vote_average"]).map(|r| r as f32);
        f.marks = tmdb_mark(&j);
        f.pictures = self.tmdb_pictures(&j);
        f.ids.extend(some(id(&j)).map(|i| ("tmdb".to_string(), i)));
        Ok((f, l.iter().map(|e| self.tmdb_episode(e, list(&english, "episodes").iter().find(|x| x["episode_number"] == e["episode_number"]), n)).collect()))
    }
    fn tmdb_episode(&self, j: &Value, english: Option<&Value>, season: i32) -> Facts {
        let number = j["episode_number"].as_i64().map(|n| n as i32);
        // "Épisode 5" is no name when there is a real one in English.
        let plain = |s: &str| s.is_empty() || number.is_some_and(|n| s.split_whitespace().count() < 4 && s.split_whitespace().last() == Some(&n.to_string()));
        let (own, theirs) = (text(j, "name"), english.map_or("", |e| text(e, "name")));
        let mut people: Vec<Role> = jobs(list(j, "crew")).into_iter().filter(|(job, _)| matches!(job, Job::Director | Job::Writer)).filter_map(|(job, p)| self.tmdb_role(p, "", job)).collect();
        people.extend(list(j, "guest_stars").iter().take(20).filter_map(|p| self.tmdb_role(p, text(p, "character"), Job::Guest)));
        Facts {
            name: some(if plain(own) && !plain(theirs) { theirs } else { own }),
            about: some(text(j, "overview")).or_else(|| some(text(english?, "overview"))),
            date: some(text(j, "air_date")),
            year: Some(year(text(j, "air_date"))).filter(|y| *y > 0),
            minutes: above(&j["runtime"]).map(|m| m as u32),
            rating: above(&j["vote_average"]).map(|r| r as f32),
            votes: above(&j["vote_count"]).map(|n| n as u32),
            marks: tmdb_mark(j),
            season: Some(season),
            number,
            people,
            ids: some(id(j)).map(|i| ("tmdb".to_string(), i)).into_iter().collect(),
            pictures: self.tmdb_pictures(j),
            from: vec!["TMDB".into()],
            ..Default::default()
        }
    }

    pub(crate) fn tmdb_set(&self, key: &str) -> Got<Facts> {
        if self.key().is_empty() {
            return Err(Fail::Gone);
        }
        let path = format!("collection/{}", number(key)?);
        let j = self.tmdb(&path, &format!("language={}", self.tmdb_language()), MONTH)?;
        if j["id"].is_null() {
            return Err(Fail::Gone);
        }
        let mut about = some(text(&j, "overview"));
        if about.is_none() && self.place().0 != "en" {
            about = some(text(&self.tmdb(&path, "language=en-US", MONTH)?, "overview"));
        }
        let ids = [("tmdbset".to_string(), id(&j))].into();
        Ok(Facts { name: some(text(&j, "name")), about, ids, pictures: self.tmdb_pictures(&j), from: vec!["TMDB".into()], ..Default::default() })
    }
}
