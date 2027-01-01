//! Suggestions, marks and reviews for the screens. Asking and matching happen behind the scenes; what a page shows is read from a file.
use super::library::{Core, TitleOut, plain};
use flutter_rust_bridge::frb;
use lectusplay_core as core;
use lectusplay_core::{Catalog, Discover, Kind, OtherLogin, OwnList, TraktCode};
use std::collections::{HashMap, HashSet};

/// A row of titles. `page` is 0 for Home, 1 movies, 2 shows.
pub struct ShelfOut {
    pub page: u8,
    pub name: String,
    pub note: String,
    /// "Horror" when it is a part of that group, else "".
    pub group: String,
    pub titles: Vec<TitleOut>,
    /// One for each title, often "".
    pub notes: Vec<String>,
}

pub struct MarkOut {
    pub from: String,
    /// As the place writes it: "8.3", "82%", "A-".
    pub value: String,
    /// The same from 0 to 10, to compare; 0 for letters.
    pub ten: f32,
    /// How many people gave it, or 0 when that is not said.
    pub votes: i32,
}

pub struct ReviewOut {
    pub who: String,
    pub from: String,
    pub day: String,
    pub text: String,
    pub mark: i32,
}

pub struct ToldOut {
    pub marks: Vec<MarkOut>,
    pub reviews: Vec<ReviewOut>,
    pub critics: Vec<String>,
    pub plot: String,
    pub wide: String,
    pub trailer: String,
    pub cast: Vec<String>,
    pub director: String,
    pub from: Vec<String>,
}

/// Which episodes came last: "S2 E9", and when, in milliseconds or 0.
pub struct NewsOut {
    pub key: String,
    pub words: String,
    pub added: i64,
}

pub struct CodeOut {
    pub device: String,
    pub code: String,
    pub address: String,
    pub every: i32,
    pub lasts: i32,
}

/// Never show or log it.
pub struct PassOut {
    pub token: String,
    pub refresh: String,
    pub lasts: i32,
}

#[frb(opaque)]
pub struct Outside {
    pub(crate) d: Discover,
}

fn kind(k: u8) -> Kind {
    [Kind::Live, Kind::Movie, Kind::Series][k.min(2) as usize]
}
fn marks(l: Vec<(String, String)>) -> Vec<MarkOut> {
    l.into_iter()
        .map(|(from, value)| mark(core::Mark::new(&from, value, 0)))
        .collect()
}
pub(crate) fn mark(m: core::Mark) -> MarkOut {
    MarkOut {
        ten: m.ten(),
        from: m.from,
        value: m.mark,
        votes: m.votes,
    }
}
pub(crate) fn review(r: core::Review) -> ReviewOut {
    ReviewOut {
        who: r.who,
        from: r.from,
        day: r.day,
        text: r.text,
        mark: r.mark,
    }
}
fn shelf(c: &Catalog, s: core::Shelf) -> ShelfOut {
    let (titles, notes) = s
        .titles
        .iter()
        .filter_map(|(k, n)| {
            c.find_key(k)
                .and_then(|t| c.head(t.number))
                .filter(|t| !t.adult)
                .map(|t| (plain(t), n.clone()))
        })
        .unzip();
    ShelfOut {
        page: s.page,
        name: s.name,
        note: s.note,
        group: s
            .genre
            .and_then(|g| core::GENRES.get(g as usize))
            .map_or(String::new(), |g| g.to_string()),
        titles,
        notes,
    }
}
fn pass(p: core::TraktPass) -> PassOut {
    PassOut {
        token: p.token,
        refresh: p.refresh,
        lasts: p.lasts,
    }
}

impl Outside {
    /// `dir` is a folder only for this. `stand_in` is "" but for tests: the address of a server that answers for all places.
    pub fn open(dir: String, stand_in: String) -> Outside {
        Outside {
            d: Discover::open(dir, &stand_in),
        }
    }
    #[frb(sync)]
    pub fn set_keys(&self, tmdb: String, omdb: String, trakt: String) {
        self.d.set_keys(core::Keys { tmdb, omdb, trakt });
    }

    /// Asks the places outside for what has become old. It can take a minute; true when anything is there.
    pub fn fetch(&self, core: &Core) -> bool {
        self.d.fetch(&core.whole())
    }
    /// Works out all rows and keeps them. Comes after `fetch`, and after each update of the lists.
    pub fn make(&self, core: &Core, outside: bool) {
        self.d.make(&core.whole(), outside);
    }
    /// The ages of films, for the limits; `ask` when they are missing or old. True when the lists were put together anew with them.
    pub fn ages(&self, core: &Core, ask: bool) -> bool {
        let other = core.limits.know(self.d.ages(ask));
        if other {
            core.join();
        }
        other
    }
    /// The row of one viewer, from what they watched or saved, the newest first.
    pub fn make_for(&self, core: &Core, who: String, seen: Vec<String>, outside: bool) {
        let c = core.all();
        for k in [Kind::Movie, Kind::Series] {
            self.d.for_you(&c, &who, &seen, k, outside, outside);
        }
    }
    /// Whether rows were made within so many hours.
    #[frb(sync)]
    pub fn made(&self, hours: u32) -> bool {
        self.d.made(hours as u64 * 3600)
    }
    pub fn forget(&self, who: String) {
        self.d.forget(&who);
    }

    /// All rows as they were made last. Asks nobody.
    pub fn shelves(&self, core: &Core, who: String) -> Vec<ShelfOut> {
        let c = core.all();
        let mut l = self.d.shelves("rows").unwrap_or_default();
        for k in 1..3u8 {
            let mine = self
                .d
                .shelves(&format!("you/{who}/{k}"))
                .unwrap_or_default();
            // After what is popular and new, before the groups.
            let at = l
                .iter()
                .rposition(|s| s.page == k && s.genre.is_none())
                .map_or(0, |i| i + 1);
            l.splice(at..at, mine);
        }
        l.into_iter()
            .map(|s| shelf(&c, s))
            .filter(|s| !s.titles.is_empty())
            .collect()
    }

    pub fn marks(&self, kind_of: u8, name: String, year: i32) -> Vec<MarkOut> {
        marks(self.d.marks(kind(kind_of), &name, year))
    }
    pub fn told(&self, kind_of: u8, name: String, year: i32) -> ToldOut {
        let t = self.d.told(kind(kind_of), &name, year);
        let reviews = t.reviews.into_iter().map(review).collect();
        ToldOut {
            marks: marks(t.marks),
            reviews,
            critics: t.critics,
            plot: t.plot,
            wide: t.wide,
            trailer: t.trailer,
            cast: t.cast,
            director: t.director,
            from: t.from,
        }
    }

    /// What came last to these shows, as far as it is known; with `ask` their services are asked for the rest, one show at a time.
    pub fn news(&self, core: &Core, keys: Vec<String>, ask: bool) -> Vec<NewsOut> {
        let c = core.all();
        let one = |k: String| {
            let changed = c.find_key(&k)?.added * 1000;
            // The first of several versions carries the time of the latest change; the one it comes from has the episode.
            let from = c
                .versions(c.find_key(&k)?.number, 0)
                .into_iter()
                .find(|v| v.title.added * 1000 == changed)
                .map_or(k.clone(), |v| v.title.key);
            let n = if ask {
                self.d.news(&k, changed, || {
                    core.episode_list(&from).ok().map(|l| l.to_vec())
                })
            } else {
                self.d.news_kept(&k, changed)
            }?;
            Some(NewsOut {
                key: k,
                words: n.brief(),
                added: n.added,
            })
        };
        keys.into_iter().filter_map(one).collect()
    }

    /// None when the key works, otherwise what to say.
    pub fn check_tmdb(&self, key: String) -> Option<String> {
        self.d.check_tmdb(&key)
    }

    // ---- Trakt
    pub fn trakt_code(&self, id: String) -> Result<CodeOut, String> {
        self.d.trakt_code(&id).map(code)
    }
    /// None while nobody has typed the code yet.
    pub fn trakt_try(
        &self,
        id: String,
        secret: String,
        device: String,
    ) -> Result<Option<PassOut>, String> {
        Ok(self.d.trakt_try(&id, &secret, &device)?.map(pass))
    }
    pub fn trakt_renew(
        &self,
        id: String,
        secret: String,
        refresh: String,
    ) -> Result<PassOut, String> {
        self.d.trakt_renew(&id, &secret, &refresh).map(pass)
    }
    // ---- the viewer's own lists, and telling what is watched

    /// The lists somebody has at one place. One sentence when it does not answer.
    pub fn own_lists(&self, login: LoginIn) -> Result<Vec<OwnListOut>, String> {
        Ok(self
            .d
            .lists_at(&login.it())?
            .into_iter()
            .map(own)
            .collect())
    }
    /// The list behind an address of Trakt, MDBList or TMDB.
    pub fn own_link(&self, logins: Vec<LoginIn>, link: String) -> Result<OwnListOut, String> {
        self.d.list_of_link(&its(logins), &link).map(own)
    }
    /// One of them as a row of what is there. Without `fetch` only what came before.
    pub fn own_row(
        &self,
        core: &Core,
        who: String,
        logins: Vec<LoginIn>,
        list: OwnListOut,
        fetch: bool,
    ) -> Result<ShelfOut, String> {
        let c = core.all();
        let l = OwnList {
            from: list.from,
            id: list.id,
            name: list.name,
            count: list.count,
        };
        Ok(shelf(
            &c,
            self.d.own_row(&c, &its(logins), &who, &l, fetch)?,
        ))
    }
    /// What was seen at Trakt or Simkl and is there.
    pub fn own_seen(&self, core: &Core, login: LoginIn) -> Result<Vec<SeenThereOut>, String> {
        let c = core.all();
        let l = self.d.seen_there(&c, &login.it())?;
        Ok(l.into_iter()
            .filter_map(|s| {
                Some(SeenThereOut {
                    title: plain(c.find_key(&s.key)?),
                    when: s.when,
                    episodes: s.episodes,
                })
            })
            .collect())
    }
    /// What somebody thinks of a title, out of ten; 0 takes it back. `kind_of`: 1 movies, 2 shows.
    pub fn own_rate(
        &self,
        login: LoginIn,
        kind_of: u8,
        name: String,
        year: i32,
        mark: i32,
    ) -> bool {
        self.d.rate(&login.it(), kind(kind_of), &name, year, mark)
    }
    /// `what` is start, pause or stop. A movie has no season and number: both 0.
    #[allow(clippy::too_many_arguments)]
    pub fn own_watch(
        &self,
        login: LoginIn,
        what: String,
        name: String,
        year: i32,
        season: i32,
        number: i32,
        percent: f32,
    ) -> bool {
        self.d.watch(
            &login.it(),
            &what,
            &name,
            year,
            (number > 0).then_some((season, number)),
            percent,
        )
    }
    /// Null when the key works, otherwise what to say.
    pub fn check_mdblist(&self, key: String) -> Option<String> {
        self.d.check_mdblist(&key)
    }
    pub fn simkl_code(&self, id: String) -> Result<CodeOut, String> {
        self.d.simkl_code(&id).map(code)
    }
    /// None while nobody has typed the code yet.
    pub fn simkl_try(&self, id: String, device: String) -> Result<Option<PassOut>, String> {
        Ok(self.d.simkl_try(&id, &device)?.map(pass))
    }
    pub fn simkl_renew(&self, id: String, refresh: String) -> Result<PassOut, String> {
        self.d.simkl_renew(&id, &refresh).map(pass)
    }
}

/// What lets the app ask at "trakt", "mdblist" or "simkl" as the viewer.
pub struct LoginIn {
    pub from: String,
    pub id: String,
    pub token: String,
}
impl LoginIn {
    fn it(self) -> OtherLogin {
        OtherLogin {
            from: self.from,
            id: self.id,
            token: self.token,
        }
    }
}
fn its(l: Vec<LoginIn>) -> Vec<OtherLogin> {
    l.into_iter().map(LoginIn::it).collect()
}
/// A list that somebody keeps there. 0 titles when that is not said.
pub struct OwnListOut {
    pub from: String,
    pub id: String,
    pub name: String,
    pub count: i32,
}
fn own(l: OwnList) -> OwnListOut {
    OwnListOut {
        from: l.from,
        id: l.id,
        name: l.name,
        count: l.count,
    }
}
/// A title seen there, its episodes as season and number.
pub struct SeenThereOut {
    pub title: TitleOut,
    pub when: String,
    pub episodes: Vec<(i32, i32)>,
}
fn code(c: TraktCode) -> CodeOut {
    CodeOut {
        device: c.device,
        code: c.code,
        address: c.address,
        every: c.every,
        lasts: c.lasts,
    }
}

// ---- Home

pub struct HeroOut {
    pub title: TitleOut,
    /// "Out now", "New season" or "New episode".
    pub word: String,
    pub wide: String,
    pub plot: String,
    pub trailer: String,
}

/// Not in the lists: it cannot be played.
pub struct SoonOut {
    pub id: i32,
    pub name: String,
    /// "2027-01-16"
    pub date: String,
    pub genre: String,
    pub about: String,
    pub wide: String,
    pub poster: String,
    pub trailer: String,
}

#[derive(Default)]
pub struct FirstOut {
    pub latest: Vec<HeroOut>,
    pub top: Vec<TitleOut>,
    pub soon: Vec<SoonOut>,
    pub awards: Vec<TitleOut>,
    pub short: Vec<TitleOut>,
}

/// Something the viewer waits for.
pub struct WantedOut {
    pub name: String,
    pub year: i32,
}

/// A film on a channel.
pub struct TonightOut {
    pub channel: TitleOut,
    pub film: TitleOut,
    pub name: String,
    pub start: i64,
    pub stop: i64,
    pub plot: String,
}

/// A match, with every channel that shows it.
pub struct EventOut {
    pub home: String,
    pub away: String,
    pub league: String,
    pub sport: String,
    /// 0 when only the name of a channel tells of it.
    pub start: i64,
    pub stop: i64,
    pub on: Vec<EventPlaceOut>,
}
pub struct EventPlaceOut {
    pub channel: TitleOut,
    pub start: i64,
    pub stop: i64,
}

impl Outside {
    /// The two letters of the viewer's country, for the days films come to cinemas.
    #[frb(sync)]
    pub fn set_region(&self, to: String) {
        self.d.set_region(&to);
    }
    /// Works out what stands on Home and keeps it. Comes after `make`; it can take a minute.
    pub fn make_first(&self, core: &Core, outside: bool) {
        let more = |k: &str| core.details(k.to_string()).ok().map(|d| (d.wide, d.plot));
        self.d.make_first(&core.whole(), outside, &more);
    }
    #[frb(sync)]
    pub fn first_made(&self, hours: u32) -> bool {
        self.d.first_made(hours as u64 * 3600)
    }
    /// As it was made last. Asks nobody.
    pub fn first(&self, core: &Core) -> FirstOut {
        let (c, Some(f)) = (core.all(), self.d.first()) else {
            return FirstOut::default();
        };
        let there = |k: &String| {
            c.find_key(k)
                .and_then(|t| c.head(t.number))
                .filter(|t| !t.adult)
                .map(plain)
        };
        let all = |l: &[String]| l.iter().filter_map(there).collect();
        // Nobody knows yet from which age they are.
        let aged = core.limits.aged();
        // What came into the lists since then is not "soon" any more.
        let had = core::arrived(
            &core.whole(),
            &f.soon
                .iter()
                .map(|s| {
                    (
                        s.name.clone(),
                        s.date.get(..4).and_then(|y| y.parse().ok()).unwrap_or(0),
                    )
                })
                .collect::<Vec<_>>(),
        );
        FirstOut {
            latest: f
                .latest
                .iter()
                .filter_map(|h| {
                    there(&h.key).map(|title| HeroOut {
                        title,
                        word: h.word.clone(),
                        wide: h.wide.clone(),
                        plot: h.plot.clone(),
                        trailer: h.trailer.clone(),
                    })
                })
                .collect(),
            top: all(&f.top),
            soon: f
                .soon
                .into_iter()
                .zip(had)
                .filter(|x| x.1.is_none() && !aged)
                .map(|(s, _)| SoonOut {
                    id: s.id,
                    name: s.name,
                    date: s.date,
                    genre: s.genre,
                    about: s.about,
                    wide: s.wide,
                    poster: s.poster,
                    trailer: s.trailer,
                })
                .collect(),
            awards: all(&f.awards),
            short: all(&f.short),
        }
    }
}

impl Core {
    /// For each of these films the title in the lists, once it is there.
    pub fn arrived(&self, wanted: Vec<WantedOut>) -> Vec<Option<TitleOut>> {
        let c = self.all();
        let l: Vec<_> = wanted.into_iter().map(|w| (w.name, w.year)).collect();
        core::arrived(&c, &l)
            .into_iter()
            .map(|k| k.and_then(|k| c.find_key(&k)).map(plain))
            .collect()
    }

    /// Matches that end after `from` and begin before `to`, in milliseconds; each once, the soonest first. Channels called like a match come with a start of 0.
    pub fn events(&self, from: i64, to: i64) -> Vec<EventOut> {
        let (channels, l) = self.shown(from - 8 * 3_600_000, to);
        let sports: Vec<bool> = channels.iter().map(|t| t.genres >> 1 & 1 == 1).collect();
        let told: HashSet<usize> = l.iter().map(|x| x.0).collect();
        // A channel that is there for one event and says when: as good as a line of the guide. Services leave those of last week there.
        let dated: HashMap<usize, core::Programme> = (0..channels.len())
            .filter(|i| sports[*i])
            .filter_map(|i| {
                let t = &channels[i];
                let start = core::event_start(&t.name)?;
                core::event_channel(&t.name)?;
                Some((i, core::Programme { channel: String::new(), start, stop: start + core::EVENT_LONG, title: t.name.clone(), text: None }))
            })
            .collect();
        let found = core::find_events(
            l.iter()
                .map(|(i, p)| (*i, p))
                .chain(dated.iter().filter(|(i, p)| !told.contains(i) && p.start < to).map(|(i, p)| (*i, p)))
                .filter(|(_, p)| p.stop > from)
                .map(|(i, p)| (i, sports[i], p)),
        );
        let named = channels.iter().enumerate().filter_map(|(i, t)| {
            let what = (sports[i] && !told.contains(&i) && !dated.contains_key(&i)).then(|| core::event_channel(&t.name))??;
            Some(core::Event {
                what,
                start: 0,
                stop: 0,
                on: vec![(i, 0, 0)],
            })
        });
        found
            .into_iter()
            .chain(named)
            .map(|e| EventOut {
                home: e.what.home,
                away: e.what.away,
                league: e.what.league,
                sport: e.what.sport.into(),
                start: e.start,
                stop: e.stop,
                on: e
                    .on
                    .into_iter()
                    .map(|(i, start, stop)| EventPlaceOut {
                        channel: plain(channels[i].clone()),
                        start,
                        stop,
                    })
                    .collect(),
            })
            .collect()
    }

    /// Films the viewer knows that begin on a channel between these times, in milliseconds; each once, the soonest first.
    pub fn films_on(&self, from: i64, to: i64, most: u32) -> Vec<TonightOut> {
        let c = self.all();
        let (channels, l) = self.shown(from, to);
        let one = |(i, k): (usize, String)| {
            let (at, p) = &l[i];
            Some(TonightOut {
                channel: plain(channels[*at].clone()),
                film: c.find_key(&k).map(plain)?,
                name: p.title.clone(),
                start: p.start,
                stop: p.stop,
                plot: p.text.clone().unwrap_or_default(),
            })
        };
        core::films_on(&c, &l)
            .into_iter()
            .take(most as usize)
            .filter_map(one)
            .collect()
    }
}
