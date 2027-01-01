//! What every LectusPlay app shares: the names TV services use, their lists, one catalog of everything, the search over it, and the connection to the service.
//! It does the same as the Java of the TV app; apps/core_golden holds the proof.
#![forbid(unsafe_code)]

mod address;
mod airing;
mod apps;
mod away;
mod browse;
mod catalog;
mod channels;
mod client;
mod discover;
mod events;
#[doc(hidden)] // the library of Home reads names with it
pub mod folder;
mod groups;
mod home;
mod java;
pub mod jellyfin;
mod json;
mod limits;
mod lists;
mod loads;
#[allow(dead_code)] // the server has it, too, and uses the rest
mod login;
mod names;
mod net;
mod news;
mod portal;
mod problem;
#[allow(dead_code)] // the server has it, too, and uses the rest
mod proof;
mod records;
mod regions;
mod search;
mod store;
mod words;
mod works;
mod xmltv;

pub use address::Login;
pub use airing::{find_airings, order_channels};
pub use apps::{StreamingApp, streaming_app, streaming_apps};
pub use away::HomeWay;
pub use browse::{Fits, Front};
pub use catalog::{AppShelf, Catalog, CatalogOptions, CategoryKey, ChannelGroup, Filter, Order, ServiceName, Title, Version};
pub use channels::{Channel, ChannelEdit, ChannelRules, Group, GuideName, OwnGroup, Said, Seen, Spot, TooMany, channel_entry, channels_of, suggest_guides};
pub use client::{Account, AddressState, Client, Episode, MovieDetails, Progress, load_guide, load_guide_names, load_playlist, playlist_catch_up_url, read_episodes};
pub use discover::{
    Award, Discover, EpisodeTold, First, Hero, Keys, Mark, Money, MoreTold, NextEpisode, OtherLogin, OwnList, PersonTold, Played, Review, SeasonTold, SeenThere, Shelf, Soon, Told, TraktCode,
    TraktPass, Work, arrived, films_on, in_lists, sorted_marks,
};
pub use events::{EVENT_LONG, Event, Match, event_channel, event_start, find_events, read_match, team_key};
pub use folder::{Beside, folder_place, home_place, is_channel, link_id, link_list, read_folder, read_home};
pub use home::{
    HOME_PORT, Home, HomeAsk, HomeAsked, HomeCame, HomeChange, HomeCode, HomeDevice, HomeFound, HomeLogin, HomeNews, HomeProblem, HomeRecord, HomeStatus, find_home, hello, home_address, is_near,
    pin_hash, sid,
};
pub use limits::{Ages, GroupLimit, Limited, Limits, age_of};
pub use lists::{Category, Headers, List, PlaylistEpisode, read_lists, read_playlist};
pub use loads::{Load, LoadAsk, LoadEpisode, LoadFollow, LoadFrom, LoadHanded, LoadNet, LoadOf, LoadPage, LoadPlace, LoadRules, LoadSize, LoadSong, LoadState, LoadUse, LoadWorld, Loads};
pub use names::{
    GENRES, LANGUAGE_CODES, LANGUAGES, MANY, Name, category_language, category_name, genres, group_key, is_adult, language_of_code, mark, quality_name, read_episode, read_name, same as plain_name,
};
pub use net::{Cancel, Guard, Passed, fetch, fetch_all, joined, pass, place_of};
pub use news::{News, latest};
pub use portal::mac_address;
pub use problem::{Problem, ProblemKind};
pub use records::Json;
pub use regions::{own_languages, region_name};
pub use search::{Found, Hit, Kinds, search_score};
pub use store::{load_guide_file, save_guide};
pub use xmltv::{Programme, guide_channels, guide_names, guide_time, read_guide};

/// Making [`Json`].
pub mod say {
    pub use crate::records::{Json, map, number, text};
}

/// What a title is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum Kind {
    #[default]
    Live = 0,
    Movie = 1,
    Series = 2,
}

/// Inner parts, only for the golden tests.
#[doc(hidden)]
pub mod testing {
    pub use crate::java::plain;
    pub use crate::names::{asked, episode_groups, same};
    pub use crate::words::split as words;

    /// The places of these names once they are sorted.
    pub fn sorted(names: &[String]) -> Vec<usize> {
        let mut l: Vec<usize> = (0..names.len()).collect();
        l.sort_by_cached_key(|&i| crate::catalog::natural(&names[i]));
        l
    }

    /// All that is kept of each title, in the order of the TV app's table.
    pub fn rows(l: &crate::List) -> Vec<Vec<Option<String>>> {
        l.rows
            .iter()
            .map(|r| {
                let some = |s| Some(l.str(s).to_string()).filter(|x| !x.is_empty());
                let n = |x: i64| Some(x.to_string());
                let w = |x| l.word(x).map(String::from);
                vec![
                    n(r.kind as i64),
                    Some(l.str(r.xid).into()),
                    Some(l.str(r.name).into()),
                    w(r.cat),
                    some(r.icon),
                    n(r.year.into()),
                    n((r.rating * 1000.0 + 0.5).floor() as i64),
                    n(r.added.into()),
                    n(r.language.into()),
                    n(r.quality.into()),
                    n(r.adult.into()),
                    n(r.num.into()),
                    n(r.archive.into()),
                    w(r.epg),
                    n(r.genres.into()),
                    w(r.ext),
                    some(r.url),
                    some(r.about),
                    n(r.extra.into()),
                    n(r.season.into()),
                    w(r.tag),
                ]
            })
            .collect()
    }

    pub fn chain(c: &crate::Catalog, first: u32) -> Vec<u32> {
        c.chain(first).collect()
    }
}
