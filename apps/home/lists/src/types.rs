//! Written by make.py: change that, not this.
use crate::answer::{From, Json, Put, Way};
use crate::api::browse::{AppOut, AskOut, CardOut, ChoicesOut, FrontOut, PageOut, RowOut};
use crate::api::discover::{CodeOut, FirstOut, HeroOut, MarkOut, NewsOut, PassOut, ReviewOut, ShelfOut, SoonOut, ToldOut, TonightOut, WantedOut};
use crate::api::library::{AddressOut, AiringOut, Counts, DetailsOut, EpisodeOut, Facts, FoundOut, GroupOut, PlayOut, ProgrammeOut, ScreensOut, StepOut, TitleOut};
use crate::api::limits::AgesOut;
use crate::api::sources::{BesideOut, ChapterOut, MediaPass, MediaPerson, MediaPlace, MoreOut, SeenOut, SessionOut};
use crate::api::wants::{CategoryOut, GuideIn, Wants};
use crate::places::{PlaceIn, PlaceOut};

macro_rules! put {
    ($($t:ident { $($f:ident $($pic:literal)?),* })*) => { $(impl Put for $t {
        fn put(&self, to: &mut String, way: &Way) {
            to.push('[');
            $(one!(self.$f, to, way $(, $pic)?);
            to.push(',');)*
            to.pop();
            to.push(']');
        }
    })* };
}
macro_rules! one {
    ($x:expr, $to:ident, $way:ident) => { $x.put($to, $way) };
    ($x:expr, $to:ident, $way:ident, $pic:literal) => { $way.picture(&$x).put($to, $way) };
}
macro_rules! from {
    ($($t:ident { $($f:ident),* })*) => { $(impl From for $t {
        fn from(j: &Json) -> Option<$t> {
            let Json::List(l) = j else { return None };
            let mut l = l.iter();
            Some($t { $($f: From::from(l.next()?)?),* })
        }
    })* };
}
put! {
    TitleOut { key, kind, name, year, genre, rating, picture "p", plot, people, versions, label, number, archive_days, added, region }
    GroupOut { name, code, count }
    EpisodeOut { id, season, number, name, picture "p", plot, day, seconds, rating, times }
    ScreensOut { used, of }
    DetailsOut { plot, people, genre, wide "p", released, seconds, rating, times }
    ProgrammeOut { name, plot, start, stop }
    AiringOut { channel, programme }
    Counts { channels, movies, shows }
    StepOut { step, count, done, failed, words, facts }
    Facts { address, zone, hls_only, ends, screens }
    FoundOut { titles, others, instead }
    PlayOut { url, agent, referer, more }
    MoreOut { headers, subtitles, times, chapters, session }
    BesideOut { url, language, name }
    ChapterOut { name, ms }
    SessionOut { service, item, source, play, live, converted }
    SeenOut { title, version, episode, at, length, done, when, next }
    CategoryOut { key, service, kind, name, language, groups, count, adult }
    AgesOut { unknown, all }
    CardOut { title, quality, languages }
    RowOut { name, code, cards }
    AppOut { code, name, colour, count, top }
    FrontOut { for_you, rated, newest, known, apps, genres }
    ChoicesOut { genres, apps, categories, languages }
    PageOut { cards, count }
    ShelfOut { page, name, note, group, titles, notes }
    MarkOut { from, value }
    ReviewOut { who, from, day, text, mark }
    ToldOut { marks, reviews, critics, plot, wide "p", trailer, cast, director, from }
    NewsOut { key, words, added }
    HeroOut { title, word, wide "p", plot, trailer }
    SoonOut { id, name, date, genre, about, wide "p", poster "p", trailer }
    FirstOut { latest, top, soon, awards, short }
    TonightOut { channel, film, name, start, stop, plot }
    PlaceOut { title, version }
    AddressOut { address, works, ms, words }
    CodeOut { device, code, address, every, lasts }
    PassOut { token, refresh, lasts }
    MediaPlace { address, id, name, version, emby }
    MediaPerson { name, picture "p", password }
    MediaPass { user, user_id, token }
}
from! {
    AskOut { codes, quality, year, rating, order }
    Wants { merge, best_first, adult, hidden, guides, guide_days, languages }
    GuideIn { service, link }
    WantedOut { name, year }
    SessionOut { service, item, source, play, live, converted }
    PlaceIn { key, version, kind, name, year }
    MediaPlace { address, id, name, version, emby }
}
