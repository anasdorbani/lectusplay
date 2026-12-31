//! Pages in depth: seasons, episodes, people, awards and marks. What the service says itself is in library.rs (`details`).
use super::discover::{MarkOut, Outside, ReviewOut, mark, review};
use super::library::{Core, DetailsOut, PlayOut, Service, TitleOut, plain, words};
use super::sources;
use lectusplay_core as core;
use lectusplay_core::jellyfin::Collection;
use lectusplay_core::{Cancel, Kind};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

/// Somebody in a title. `id` is their number at the service, or "".
pub struct RoleOut {
    pub id: String,
    pub name: String,
    pub part: String,
    /// "actor", "director", "writer", "producer", "composer", "creator".
    pub kind: String,
    pub picture: String,
}

/// Something that comes with a title: [`Core::play_extra`] plays it by its number. A trailer that is only a page somewhere has a `url` and no number.
pub struct ExtraOut {
    pub id: String,
    pub name: String,
    /// "trailer", "behind", "scene", "deleted", "interview", "short" or "extra".
    pub kind: String,
    pub seconds: i32,
    pub picture: String,
    pub url: String,
}

/// Films that belong together, in the order of the story; only those that are here and may be seen.
pub struct SetOut {
    pub id: String,
    pub name: String,
    pub about: String,
    pub picture: String,
    pub wide: String,
    pub titles: Vec<TitleOut>,
    /// All of them together.
    pub seconds: i32,
}

pub struct AwardOut {
    pub name: String,
    /// Or 0.
    pub year: i32,
    /// Otherwise it was only named for it.
    pub won: bool,
    /// For a title who got it, for a person what for; or "".
    pub of: String,
}

pub struct EpisodeDeep {
    pub season: i32,
    pub number: i32,
    pub name: String,
    pub about: String,
    pub date: String,
    pub minutes: i32,
    pub still: String,
    pub stills: Vec<String>,
    pub marks: Vec<MarkOut>,
    /// "series", "season", "middle" or "".
    pub finale: String,
    pub guests: Vec<RoleOut>,
    pub director: Vec<String>,
    pub writer: Vec<String>,
    pub reviews: Vec<ReviewOut>,
    pub from: Vec<String>,
}

pub struct SeasonDeep {
    pub number: i32,
    pub name: String,
    pub about: String,
    pub picture: String,
    pub date: String,
    pub ended: String,
    pub marks: Vec<MarkOut>,
    pub episodes: Vec<EpisodeDeep>,
    pub from: Vec<String>,
}

pub struct MoneyOut {
    pub amount: i64,
    pub currency: String,
    pub place: String,
}

/// The episode that comes next. `number` is 0 for a special.
pub struct NextOut {
    pub season: i32,
    pub number: i32,
    pub name: String,
    pub date: String,
}

pub struct DeepOut {
    pub awards: Vec<AwardOut>,
    pub budget: Vec<MoneyOut>,
    pub income: Vec<MoneyOut>,
    pub languages: Vec<String>,
    pub countries: Vec<String>,
    pub places: Vec<String>,
    pub after: Vec<String>,
    pub music: Vec<String>,
    pub companies: Vec<String>,
    pub state: String,
    /// The channel or service a show was made for.
    pub on: String,
    pub next: Option<NextOut>,
    pub from: Vec<String>,
}

/// Something somebody worked on. `title` when it is in the lists.
pub struct WorkOut {
    pub title: Option<TitleOut>,
    pub kind: u8,
    pub name: String,
    pub year: i32,
    pub part: String,
    pub jobs: Vec<String>,
    pub marks: Vec<MarkOut>,
}

pub struct PersonOut {
    pub name: String,
    pub sure: bool,
    pub born: String,
    pub born_in: String,
    pub died: String,
    pub died_in: String,
    pub about: String,
    pub jobs: Vec<String>,
    pub awards: Vec<AwardOut>,
    pub works: Vec<WorkOut>,
    pub picture: String,
    /// Who made the picture and its licence.
    pub credit: String,
    pub from: Vec<String>,
}

fn marks(l: Vec<core::Mark>) -> Vec<MarkOut> {
    l.into_iter().map(mark).collect()
}
fn awards(l: Vec<core::Award>) -> Vec<AwardOut> {
    l.into_iter()
        .map(|a| AwardOut {
            name: a.name,
            year: a.year,
            won: a.won,
            of: a.of,
        })
        .collect()
}
fn episode(e: core::EpisodeTold) -> EpisodeDeep {
    EpisodeDeep {
        season: e.season,
        number: e.number,
        name: e.name,
        about: e.about,
        date: e.date,
        minutes: e.minutes,
        still: e.still,
        stills: e.stills,
        marks: marks(e.marks),
        finale: e.finale,
        guests: e
            .guests
            .into_iter()
            .map(|g| RoleOut {
                id: String::new(),
                name: g.name,
                part: g.part,
                kind: "actor".into(),
                picture: g.picture,
            })
            .collect(),
        director: e.director,
        writer: e.writer,
        reviews: e.reviews.into_iter().map(review).collect(),
        from: e.from,
    }
}
fn season(s: core::SeasonTold) -> SeasonDeep {
    SeasonDeep {
        number: s.number,
        name: s.name,
        about: s.about,
        picture: s.picture,
        date: s.date,
        ended: s.ended,
        marks: marks(s.marks),
        episodes: s.episodes.into_iter().map(episode).collect(),
        from: s.from,
    }
}
fn kind(k: u8) -> Kind {
    if k == 2 { Kind::Series } else { Kind::Movie }
}

pub(crate) fn details(d: core::MovieDetails) -> DetailsOut {
    let m = d.more;
    DetailsOut {
        plot: d.plot,
        people: d.cast,
        genre: d.genre,
        wide: sources::picture(&d.wide),
        released: d.released,
        seconds: d.seconds,
        rating: d.rating,
        times: d.times,
        director: d.director,
        tagline: m.tagline,
        original: m.original,
        studios: m.studios,
        age: m.age,
        countries: m.countries,
        roles: m
            .roles
            .into_iter()
            .map(|r| RoleOut {
                id: r.id,
                name: r.name,
                part: r.part,
                kind: r.kind,
                picture: sources::picture(&r.picture),
            })
            .collect(),
        logo: sources::picture(&m.logo),
        wides: m.wides.iter().map(|w| sources::picture(w)).collect(),
        marks: marks(m.marks),
        awards: awards(m.awards),
        from: m.from,
        extras: m
            .extras
            .into_iter()
            .map(|e| ExtraOut {
                id: e.id,
                name: e.name,
                kind: e.kind,
                seconds: e.seconds,
                picture: sources::picture(&e.picture),
                url: e.url,
            })
            .collect(),
    }
}

impl Outside {
    /// All seasons of a show. Their episodes are as one place knows them, with its marks.
    pub fn seasons(&self, name: String, year: i32) -> Vec<SeasonDeep> {
        self.d
            .seasons(&name, year)
            .into_iter()
            .map(season)
            .collect()
    }
    /// One season with its episodes.
    pub fn season(&self, name: String, year: i32, number: i32) -> SeasonDeep {
        season(self.d.season(&name, year, number))
    }
    /// With what is only on its own page: pictures, guests, reviews.
    pub fn episode(
        &self,
        name: String,
        year: i32,
        season: i32,
        number: i32,
    ) -> Option<EpisodeDeep> {
        self.d.episode(&name, year, season, number).map(episode)
    }
    /// Awards, money, places, and when the next episode comes.
    pub fn deep(&self, kind_of: u8, name: String, year: i32) -> DeepOut {
        let m = self.d.more(kind(kind_of), &name, year);
        let money = |l: Vec<core::Money>| {
            l.into_iter()
                .map(|m| MoneyOut {
                    amount: m.amount,
                    currency: m.currency,
                    place: m.place,
                })
                .collect()
        };
        DeepOut {
            awards: awards(m.awards),
            budget: money(m.budget),
            income: money(m.income),
            languages: m.languages,
            countries: m.countries,
            places: m.places,
            after: m.after,
            music: m.music,
            companies: m.companies,
            state: m.state,
            on: m.on,
            next: m.next.map(|n| NextOut {
                season: n.season,
                number: n.number,
                name: n.name,
                date: n.date,
            }),
            from: m.from,
        }
    }
    /// Who somebody is, found by a title they are in. With limits of age only what is in the lists: nobody knows the ages of the rest.
    pub fn person(
        &self,
        core: &Core,
        name: String,
        kind_of: u8,
        work: String,
        year: i32,
    ) -> Option<PersonOut> {
        let p = self.d.person(&name, kind(kind_of), &work, year)?;
        let (c, aged) = (core.all(), core.limits.aged());
        let had = core::in_lists(&c, p.works.iter().map(|w| (w.kind, w.name.clone(), w.year)));
        let works = p.works.into_iter().zip(had).map(|(w, k)| WorkOut {
            title: k
                .and_then(|k| c.find_key(&k))
                .and_then(|t| c.head(t.number))
                .map(plain),
            kind: w.kind as u8,
            name: w.name,
            year: w.year,
            part: w.part,
            jobs: w.jobs,
            marks: marks(w.marks),
        });
        Some(PersonOut {
            name: p.name,
            sure: p.sure,
            born: p.born,
            born_in: p.born_in,
            died: p.died,
            died_in: p.died_in,
            about: p.about,
            jobs: p.jobs,
            awards: if aged { vec![] } else { awards(p.awards) },
            works: works.filter(|w| w.title.is_some() || !aged).collect(),
            picture: p.picture,
            credit: p.credit,
            from: p.from,
        })
    }
}

/// Somebody as a media server or Home knows them. `titles` are those of the lists.
pub struct SomeoneOut {
    pub name: String,
    pub about: String,
    pub picture: String,
    pub born: String,
    pub died: String,
    pub place: String,
    pub titles: Vec<TitleOut>,
}

impl Core {
    /// What the service of this show says of one episode by itself.
    pub fn inside(&self, key: String, episode: String) -> Result<DetailsOut, String> {
        let (s, t) = self.place(&key)?;
        let m = s
            .server(&t, &self.who())
            .ok_or("Nothing more is known about it.")?
            .map_err(words)?;
        m.details(&episode, &Cancel::new())
            .map(details)
            .map_err(words)
    }
    /// Plays something that comes with this title, and nothing else: who may see the title may see that.
    pub fn play_extra(&self, key: String, id: String) -> Result<PlayOut, String> {
        let (s, t) = self.place(&key)?;
        let m = s
            .server(&t, &self.who())
            .ok_or("This title has no extras.")?
            .map_err(words)?;
        if !m.extras(&t.id, &Cancel::new()).iter().any(|e| e.id == id) {
            return Err("This is no longer there.".into());
        }
        self.other(t.service)
            .ok_or("This service is gone.")?
            .play(t.service, &id, "", "", false, &self.who())
            .map_err(words)
    }
    /// What this title belongs to, with at least one other that is here.
    pub fn sets(&self, key: String) -> Vec<SetOut> {
        let c = self.all();
        let Some(head) = c
            .find_key(sources::low(&key).0)
            .and_then(|t| c.head(t.number))
        else {
            return vec![];
        };
        let (mut l, mut asked) = (Vec::<SetOut>::new(), vec![]);
        for v in c.versions(head.number, 0) {
            if asked.contains(&v.title.service) {
                continue;
            }
            asked.push(v.title.service);
            let Ok((s, t)) = self.place(&v.title.key) else {
                continue;
            };
            for o in self.sets_of(&s, &t).iter() {
                let (mut titles, mut seconds) = (Vec::<core::Title>::new(), 0);
                for (x, secs) in &o.items {
                    let Some(h) = c
                        .find_key(&format!("{}:{x}", t.service))
                        .and_then(|t| c.head(t.number))
                    else {
                        continue;
                    };
                    if !titles.iter().any(|t| t.number == h.number) {
                        titles.push(h);
                        seconds += secs;
                    }
                }
                if titles.len() > 1
                    && titles.iter().any(|t| t.number == head.number)
                    && !l.iter().any(|x| x.name == o.name)
                {
                    let titles = titles.into_iter().map(plain).collect();
                    l.push(SetOut {
                        id: o.id.clone(),
                        name: o.name.clone(),
                        about: o.about.clone(),
                        picture: sources::picture(&o.picture),
                        wide: sources::picture(&o.wide),
                        titles,
                        seconds,
                    });
                }
            }
        }
        l
    }
    /// Asked at most once an hour, and again when the library has changed.
    fn sets_of(&self, s: &Service, t: &core::Title) -> Arc<Vec<Collection>> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64);
        let who = self.who();
        if let Some(had) = s
            .kept
            .sets
            .lock()
            .unwrap()
            .get(&who)
            .filter(|x| (0..3600).contains(&(now - x.0)))
        {
            return had.1.clone();
        }
        let Some(Ok(m)) = s.server(t, &who) else {
            return Arc::default();
        };
        let Ok(l) = m.collections(&Cancel::new()) else {
            return Arc::default();
        };
        let l = Arc::new(l);
        s.kept.sets.lock().unwrap().insert(who, (now, l.clone()));
        l
    }
    /// Asks the service of this title about somebody in it.
    pub fn someone(&self, key: String, id: String) -> Result<SomeoneOut, String> {
        let (s, t) = self.place(&key)?;
        let m = s
            .server(&t, &self.who())
            .ok_or("Nothing more is known.")?
            .map_err(words)?;
        let p = m.person(&id, &Cancel::new()).map_err(words)?;
        let c = self.all();
        let start = key.split(':').next().unwrap_or("");
        let there = |(k, id): (Kind, String)| {
            c.find_key(&format!("{start}:{}:{id}", k as u8))
                .and_then(|t| c.head(t.number))
                .map(plain)
        };
        Ok(SomeoneOut {
            name: p.name,
            about: p.about,
            picture: sources::picture(&p.picture),
            born: p.born,
            died: p.died,
            place: p.place,
            titles: p.items.into_iter().filter_map(there).collect(),
        })
    }
    /// Films or shows the lists have of somebody, by their name; the best known first. For services that only have names.
    pub fn with_person(&self, name: String, most: u32) -> Vec<TitleOut> {
        let c = self.all();
        let f = c.search(
            &name,
            core::Kinds {
                live: false,
                movies: true,
                series: true,
            },
            200,
        );
        let want = name.trim().to_lowercase();
        let is = |t: &core::Title| {
            t.people
                .as_deref()
                .unwrap_or("")
                .split(',')
                .any(|p| p.trim().to_lowercase() == want)
        };
        f.hits
            .into_iter()
            .map(|h| h.title)
            .filter(|t| !want.is_empty() && is(t))
            .take(most as usize)
            .map(plain)
            .collect()
    }
}
