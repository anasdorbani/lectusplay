//! The pages for movies and shows: their rows, their filters, and what a filter leaves.
use crate::api::library::{Core, GroupOut, TitleOut, plain};
use lectusplay_core as core;
use lectusplay_core::{Filter, Fits, Kind, Order};

/// A title, and in a few letters what its versions offer: "4K", "EN  FR".
pub struct CardOut {
    pub title: TitleOut,
    pub quality: String,
    pub languages: String,
}

/// A row of titles. The code of what "See all" opens is empty when there is nothing more.
pub struct RowOut {
    pub name: String,
    pub code: String,
    pub cards: Vec<CardOut>,
}

/// A streaming service, what people know best on it, and the colour of its tile (0xRRGGBB).
pub struct AppOut {
    pub code: String,
    pub name: String,
    pub colour: u32,
    pub count: u32,
    pub top: Vec<CardOut>,
}

pub struct FrontOut {
    pub for_you: Vec<CardOut>,
    pub rated: Vec<CardOut>,
    pub newest: Vec<CardOut>,
    pub known: Vec<CardOut>,
    pub apps: Vec<AppOut>,
    pub genres: Vec<RowOut>,
}

/// All that can be chosen in the filter: codes as in `titles`, "l7" for a language.
pub struct ChoicesOut {
    pub genres: Vec<GroupOut>,
    pub apps: Vec<GroupOut>,
    pub categories: Vec<GroupOut>,
    pub languages: Vec<GroupOut>,
}

/// `codes` are taken together; `quality`, `year` and `rating` count from 0 for any, `order` is that of `titles`, and 5 the year.
pub struct AskOut {
    pub codes: Vec<String>,
    pub quality: u8,
    pub year: u8,
    pub rating: u8,
    pub order: u8,
}

pub struct PageOut {
    pub cards: Vec<CardOut>,
    pub count: u32,
}

fn card(t: core::Title) -> CardOut {
    CardOut {
        quality: t.quality_mark.clone(),
        languages: t.language_mark.clone(),
        title: plain(t),
    }
}
fn cards(l: Vec<core::Title>) -> Vec<CardOut> {
    l.into_iter().map(card).collect()
}
fn kind(of: u8) -> Kind {
    if of == 2 { Kind::Series } else { Kind::Movie }
}

/// What a page opens with. `seen` are the keys of what was watched or saved, the last first.
pub fn front(core: &Core, of: u8, seen: Vec<String>) -> FrontOut {
    let c = core.all();
    let k = kind(of);
    let f = c.front(k, 40);
    let seen: Vec<u32> = seen
        .iter()
        .filter_map(|s| c.find_key(s))
        .map(|t| t.number)
        .collect();
    FrontOut {
        for_you: cards(c.for_you(&seen, k, 40)),
        rated: cards(f.rated),
        newest: cards(f.newest),
        known: cards(
            c.browse(
                &Filter {
                    kind: k,
                    order: Order::Known,
                    ..Default::default()
                },
                &Fits::default(),
                0,
                40,
            )
            .0,
        ),
        apps: apps(&c, k),
        genres: f
            .genres
            .into_iter()
            .map(|(g, _, l)| RowOut {
                name: core::GENRES[g as usize].into(),
                code: format!("g{g}"),
                cards: cards(l),
            })
            .collect(),
    }
}

fn apps(c: &core::Catalog, k: Kind) -> Vec<AppOut> {
    let all = core::streaming_apps();
    c.app_shelves(k)
        .into_iter()
        .map(|a| AppOut {
            code: format!("a{}", a.app),
            colour: all[a.app as usize].colour,
            name: a.name,
            count: a.count,
            top: a.top.iter().filter_map(|&i| c.get(i)).map(card).collect(),
        })
        .collect()
}

pub fn choices(core: &Core, of: u8) -> ChoicesOut {
    let c = core.all();
    let k = kind(of);
    let f = c.front(k, 0);
    let sizes = c.category_sizes(k);
    ChoicesOut {
        genres: f
            .genres
            .into_iter()
            .map(|(g, count, _)| GroupOut {
                name: core::GENRES[g as usize].into(),
                code: format!("g{g}"),
                count,
            })
            .collect(),
        apps: c
            .app_shelves(k)
            .into_iter()
            .map(|a| GroupOut {
                name: a.name,
                code: format!("a{}", a.app),
                count: a.count,
            })
            .collect(),
        categories: c
            .categories()
            .iter()
            .enumerate()
            .filter(|(i, x)| x.kind == k && !x.adult && sizes[*i] > 0)
            .take(400)
            .map(|(i, x)| GroupOut {
                name: x.name.clone(),
                code: format!("c{i}"),
                count: sizes[i],
            })
            .collect(),
        languages: f
            .languages
            .into_iter()
            .take(12)
            .map(|(l, count)| GroupOut {
                name: core::LANGUAGES[l as usize].into(),
                code: format!("l{l}"),
                count,
            })
            .collect(),
    }
}

pub fn browse(core: &Core, of: u8, ask: AskOut, from: u32, most: u32) -> PageOut {
    let mut f = Filter {
        kind: kind(of),
        ..Default::default()
    };
    f.order = match ask.order {
        1 => Order::Newest,
        2 => Order::Name,
        3 => Order::Rating,
        4 => Order::Known,
        5 => Order::Year,
        _ => Order::Service,
    };
    for x in &ask.codes {
        let n = x.get(1..).and_then(|n| n.parse::<u32>().ok());
        match x.as_bytes().first() {
            Some(b'g') => f.genre = n.map(|n| n as u8),
            Some(b'a') => f.app = n.map(|n| n as u8),
            Some(b'c') => f.category = n,
            Some(b'l') => f.language = n.map(|n| n as u8),
            _ => {}
        }
    }
    let (l, count) = core.all().browse(
        &f,
        &Fits {
            quality: ask.quality,
            year: ask.year,
            rating: ask.rating,
        },
        from as usize,
        most as usize,
    );
    PageOut {
        cards: cards(l),
        count: count as u32,
    }
}
