//! What Home shows besides the viewer's own rows: what came out, the ten of the week, soon in cinemas, award winners, short films.
//! Worked out once a day behind the scenes and kept, so that Home only reads it.
use super::*;
use crate::{Programme, read_name};

/// A new title the viewer has, with everything its big picture needs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hero {
    pub key: String,
    /// "Out now", "New season" or "New episode".
    pub word: String,
    pub wide: String,
    pub plot: String,
    /// A page at YouTube.
    pub trailer: String,
}

/// A film that is not in the viewer's lists yet and cannot be played.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Soon {
    /// TMDB's number.
    pub id: i32,
    pub name: String,
    /// "2027-01-16", in the viewer's country.
    pub date: String,
    pub genre: String,
    pub about: String,
    pub wide: String,
    pub poster: String,
    pub trailer: String,
}

/// Titles by their keys, the best first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct First {
    pub latest: Vec<Hero>,
    pub top: Vec<String>,
    pub soon: Vec<Soon>,
    pub awards: Vec<String>,
    pub short: Vec<String>,
}

/// Best Picture, best international film, Palme d'Or, Golden Lion, Golden Bear, and BAFTA's best film.
const AWARDS: &str = "wd:Q102427 wd:Q105304 wd:Q179808 wd:Q209459 wd:Q154590 wd:Q139184";
const HEROES: usize = 8;

fn turns<T>(a: Vec<T>, b: Vec<T>) -> Vec<T> {
    let (mut a, mut b, mut l) = (a.into_iter(), b.into_iter(), vec![]);
    loop {
        let (x, y) = (a.next(), b.next());
        if x.is_none() && y.is_none() {
            return l;
        }
        l.extend(x.into_iter().chain(y));
    }
}

impl Discover {
    /// The two letters of the viewer's country.
    pub fn set_region(&self, to: &str) {
        if to.len() == 2 && to.bytes().all(|b| b.is_ascii_alphabetic()) {
            *self.region.write().unwrap() = to.to_uppercase();
        }
    }

    /// Asks for what is missing, and keeps the result. `more` gives a title's wide picture and story from its own service. Comes after `make`.
    pub fn make_first(&self, c: &Catalog, outside: bool, more: &dyn Fn(&str) -> Option<(String, String)>) -> First {
        let f = First {
            latest: self.heroes(c, outside, more),
            top: if outside { self.top(c) } else { vec![] },
            soon: if outside { self.soon(c).unwrap_or_default() } else { vec![] },
            awards: if outside { self.winners(c) } else { vec![] },
            short: if outside { self.short(c) } else { vec![] },
        };
        self.put("first", &write(&f.json()));
        f
    }
    /// As it was made last. Asks nobody.
    pub fn first(&self) -> Option<First> {
        read(&self.had("first", EVER)?).ok().map(|j| First::of(&j))
    }
    pub fn first_made(&self, within: u64) -> bool {
        self.had("first", within).is_some()
    }

    fn found(&self, c: &Catalog, mut l: Vec<Card>) -> Vec<(u32, String)> {
        c.find_cards(&mut l);
        c.mine(&l)
    }

    fn heroes(&self, c: &Catalog, outside: bool, more: &dyn Fn(&str) -> Option<(String, String)>) -> Vec<Hero> {
        let since = i32::from(day(0).year()) - 1;
        let of = |kind: Kind| -> Vec<(u32, &'static str)> {
            let mut l: Vec<(u32, &str)> = vec![];
            if outside {
                for (t, note) in self.found(c, self.out(kind, false)) {
                    let mut n = note.split(|x: char| !x.is_ascii_digit()).filter_map(|x| x.parse::<i32>().ok());
                    let word = match (kind, n.next(), n.next()) {
                        (Kind::Movie, ..) => "Out now",
                        (_, Some(2..), Some(1)) => "New season",
                        _ => "New episode",
                    };
                    l.push((t, word));
                }
            }
            l.extend(c.filtered(&Filter { kind, order: Order::Newest, ..Default::default() }).into_iter().take(200).map(|t| (t, if kind == Kind::Movie { "Out now" } else { "New episode" })));
            let mut seen = HashSet::new();
            // An old film that came to the service lately, or to cinemas once more, is not new.
            l.retain(|(t, _)| {
                let y = c.nodes[*t as usize].year as i32;
                !c.entry(*t).adult && (kind == Kind::Series || y >= since) && c.get(*t).is_some_and(|t| t.icon.is_some_and(|p| !p.is_empty())) && seen.insert(*t)
            });
            l.truncate(HEROES);
            l
        };
        let mut l = vec![];
        for (t, word) in turns(of(Kind::Movie), of(Kind::Series)) {
            let Some(t) = c.get(t) else { continue };
            let (mut wide, mut plot) = more(&t.key).unwrap_or_default();
            let told = if outside { self.told(t.kind, &t.name, t.year) } else { Told::default() };
            if wide.is_empty() {
                wide = told.wide;
            }
            if plot.is_empty() {
                plot = told.plot;
            }
            l.push(Hero { key: t.key, word: word.into(), wide, plot, trailer: told.trailer });
            if l.iter().filter(|h| !h.wide.is_empty()).count() == HEROES {
                break;
            }
        }
        l.sort_by_key(|h| h.wide.is_empty());
        l.truncate(HEROES);
        l
    }

    fn top(&self, c: &Catalog) -> Vec<String> {
        let of = |k| keyed(c, &self.found(c, self.hot(k, false)));
        turns(of(Kind::Movie), of(Kind::Series)).into_iter().take(10).map(|t| t.0).collect()
    }

    /// Films that come to cinemas in this country within four months, the soonest first. Needs a key of TMDB.
    fn soon(&self, c: &Catalog) -> Got<Vec<Soon>> {
        let region = self.region.read().unwrap().clone();
        let (from, to) = (day(-1), day(-120));
        let q = format!("region={region}&release_date.gte={from}&release_date.lte={to}&with_release_type=2%7C3&sort_by=popularity.desc&include_adult=false&include_video=false&language=en-US&page=1");
        let Some(o) = self.tmdb("discover/movie", &q, 2 * HALF_DAY, true)? else { return Ok(vec![]) };
        let mut l: Vec<(Card, &Json)> = list(o.get("results")).iter().filter(|x| x.text("adult") != "true").map(|x| (Self::tmdb_card(x, Kind::Movie), x)).collect();
        let mut cards: Vec<Card> = l.iter().map(|x| x.0.clone()).collect();
        c.find_cards(&mut cards);
        let mut had = cards.iter().map(|c| c.mine.is_some());
        l.retain(|x| !had.next().unwrap_or(false) && !x.0.name.is_empty() && !x.1.text("backdrop_path").is_empty());
        l.truncate(12);
        let img = self.at("tmdbimg", "https://image.tmdb.org");
        let mut out: Vec<Soon> = l
            .into_iter()
            .filter_map(|(card, x)| {
                let more = self.tmdb(&format!("movie/{}", card.id), "language=en-US&append_to_response=videos,release_dates", WEEK, true).ok().flatten();
                let here = more.as_ref().and_then(|m| list(m.get("release_dates")?.get("results")).iter().find(|r| r.text("iso_3166_1") == region));
                // 2 and 3 are cinemas, a few or many.
                let mut days: Vec<String> =
                    list(here.and_then(|r| r.get("release_dates"))).iter().filter(|d| matches!(d.int("type", 0), 2 | 3)).map(|d| self::first(&d.text("release_date"), 10).to_string()).collect();
                days.sort();
                let listed = x.text("release_date");
                // It is already out here, or its day is not known.
                let date = if days.is_empty() { listed } else { days.into_iter().next().unwrap_or_default() };
                if date < from.to_string() {
                    return None;
                }
                let videos = more.as_ref().and_then(|m| m.get("videos")).and_then(|v| v.get("results"));
                let poster = x.text("poster_path");
                Some(Soon {
                    id: card.id,
                    date,
                    genre: KINDS.iter().find(|k| card.genres >> k.0 & 1 == 1).map_or(String::new(), |k| GENRES[k.0 as usize].to_string()),
                    wide: tmdb_picture(&img, &x.text("backdrop_path")),
                    poster: if poster.starts_with('/') { format!("{img}/t/p/w342{poster}") } else { String::new() },
                    trailer: trailer(videos),
                    name: card.name,
                    about: card.about,
                })
            })
            .collect();
        out.sort_by(|a, b| a.date.cmp(&b.date));
        Ok(out)
    }

    /// Films by Wikidata that `is` describes, the best known first.
    fn asked(&self, key: &str, is: &str, most: usize) -> Got<Vec<Card>> {
        let got = self.kept(&format!("wikidata/{key}"), 2 * WEEK, true, || {
            let j = self.sparql(&format!("SELECT DISTINCT ?f ?n WHERE{{{is} ?f wdt:P31 wd:Q11424;wikibase:sitelinks ?n.}}"))?;
            self.described(&j, "P577", "1900", most)
        })?;
        described_cards(got, Kind::Movie)
    }
    fn winners(&self, c: &Catalog) -> Vec<String> {
        let l = self.asked("awards", &format!("VALUES ?w{{{AWARDS}}} ?f wdt:P166 ?w."), 400).unwrap_or_default();
        keyed(c, &self.found(c, l)).into_iter().map(|t| t.0).collect()
    }

    /// Under 90 minutes and rated 7 or more.
    fn short(&self, c: &Catalog) -> Vec<String> {
        let q = "sort_by=vote_average.desc&include_adult=false&vote_count.gte=400&with_runtime.gte=45&with_runtime.lte=89";
        let l = Self::gather(vec![
            self.tmdb_list("discover/movie", q, Kind::Movie, 5, WEEK, true),
            self.asked("short", "?f wdt:P2047 ?m. FILTER(?m >= 45 && ?m < 90) ?f wikibase:sitelinks ?k. FILTER(?k > 24)", 300),
        ]);
        let mut l: Vec<(Card, f32)> = {
            let mut l = l;
            c.find_cards(&mut l);
            l.into_iter()
                .filter_map(|x| {
                    let r = c.nodes[x.mine? as usize].rating;
                    let r = if r > 0.0 { r } else { x.rating };
                    (r >= 7.0).then_some((x, r))
                })
                .collect()
        };
        l.sort_by(|a, b| b.1.total_cmp(&a.1));
        let l: Vec<Card> = l.into_iter().map(|x| x.0).collect();
        keyed(c, &c.mine(&l)).into_iter().map(|t| t.0).collect()
    }
}

/// The trailer among TMDB's videos, or "".
fn trailer(videos: Option<&Json>) -> String {
    let v: Vec<&Json> = list(videos).iter().filter(|v| v.text("site") == "YouTube" && !v.text("key").is_empty()).collect();
    v.iter().find(|v| v.text("type") == "Trailer").or(v.first()).map_or(String::new(), |v| format!("https://www.youtube.com/watch?v={}", enc(&v.text("key"))))
}

/// Which of these films, by name and year, are in the lists now.
pub fn arrived(c: &Catalog, wanted: &[(String, i32)]) -> Vec<Option<String>> {
    in_lists(c, wanted.iter().map(|(n, y)| (Kind::Movie, n.clone(), *y)))
}
/// The same for films and shows: the key of each that is there.
pub fn in_lists(c: &Catalog, wanted: impl IntoIterator<Item = (Kind, String, i32)>) -> Vec<Option<String>> {
    let mut l: Vec<Card> = wanted.into_iter().map(|(kind, name, year)| Card { kind, name, year, ..Default::default() }).collect();
    c.find_cards(&mut l);
    l.iter().map(|x| x.mine.filter(|&t| !c.entry(t).adult && (x.year == 0 || c.nodes[t as usize].year > 0)).and_then(|t| c.get(t)).map(|t| t.key)).collect()
}

/// The films among these programmes: as long as a film, and named like one the viewer has. Each once, where it comes first; with the film's key.
pub fn films_on(c: &Catalog, l: &[(usize, Programme)]) -> Vec<(usize, String)> {
    const MINUTE: i64 = 60_000;
    let long: Vec<usize> = (0..l.len()).filter(|&i| (70 * MINUTE..=240 * MINUTE).contains(&(l[i].1.stop - l[i].1.start))).collect();
    let mut cards: Vec<Card> = long
        .iter()
        .map(|&i| {
            let n = read_name(&l[i].1.title, Kind::Movie);
            Card { kind: Kind::Movie, name: n.title, year: n.year, ..Default::default() }
        })
        .collect();
    c.find_cards(&mut cards);
    let mut found: Vec<(usize, u32)> = long.into_iter().zip(&cards).filter_map(|(i, x)| x.mine.filter(|&t| !c.entry(t).adult).map(|t| (i, t))).collect();
    found.sort_by_key(|x| l[x.0].1.start);
    let mut seen = HashSet::new();
    found.into_iter().filter(|x| seen.insert(x.1)).filter_map(|(i, t)| c.get(t).map(|t| (i, t.key))).collect()
}

impl First {
    fn json(&self) -> Json {
        let l = |l: &[String]| Json::List(l.iter().map(text).collect());
        let hero = |h: &Hero| object([("k", text(&h.key)), ("n", text(&h.word)), ("w", text(&h.wide)), ("p", text(&h.plot)), ("t", text(&h.trailer))]);
        let soon = |s: &Soon| {
            object([
                ("i", Json::Number(s.id.to_string())),
                ("n", text(&s.name)),
                ("d", text(&s.date)),
                ("g", text(&s.genre)),
                ("a", text(&s.about)),
                ("w", text(&s.wide)),
                ("p", text(&s.poster)),
                ("t", text(&s.trailer)),
            ])
        };
        object([
            ("latest", Json::List(self.latest.iter().map(hero).collect())),
            ("top", l(&self.top)),
            ("soon", Json::List(self.soon.iter().map(soon).collect())),
            ("awards", l(&self.awards)),
            ("short", l(&self.short)),
        ])
    }
    fn of(j: &Json) -> First {
        let l = |k: &str| list(j.get(k)).iter().filter_map(|x| if let Json::Text(s) = x { Some(s.clone()) } else { None }).collect();
        First {
            latest: list(j.get("latest")).iter().map(|h| Hero { key: h.text("k"), word: h.text("n"), wide: h.text("w"), plot: h.text("p"), trailer: h.text("t") }).collect(),
            top: l("top"),
            soon: list(j.get("soon"))
                .iter()
                .map(|s| Soon { id: s.int("i", 0), name: s.text("n"), date: s.text("d"), genre: s.text("g"), about: s.text("a"), wide: s.text("w"), poster: s.text("p"), trailer: s.text("t") })
                .collect(),
            awards: l("awards"),
            short: l("short"),
        }
    }
}
