//! Written by make.py: change that, not this.
use crate::answer::{From, Json, Pictured, Put, Way};
use crate::api::browse::{AppOut, AskOut, CardOut, ChoicesOut, FrontOut, PageOut, RowOut};
use crate::api::channels::{GuideOut, HiddenOut, OwnOut, RuleIn, RuleOut, SaidOut, SidIn};
use crate::api::depth::{AwardOut, DeepOut, EpisodeDeep, ExtraOut, MoneyOut, NextOut, PersonOut, RoleOut, SeasonDeep, SetOut, SomeoneOut, WorkOut};
use crate::api::discover::{CodeOut, EventOut, EventPlaceOut, FirstOut, HeroOut, LoginIn, MarkOut, NewsOut, OwnListOut, PassOut, ReviewOut, SeenThereOut, ShelfOut, SoonOut, ToldOut, TonightOut, WantedOut};
use crate::api::library::{AddressOut, AiringOut, Counts, DetailsOut, EpisodeOut, Facts, FoundOut, GroupOut, PlayOut, ProgrammeOut, ScreensOut, StepOut, TitleOut};
use crate::api::limits::AgesOut;
use crate::api::sources::{BesideOut, ChapterOut, MediaPass, MediaPerson, MediaPlace, MoreOut, PlexServerOut, SeenOut, SessionOut, TimelineOut};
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
    ($x:expr, $to:ident, $way:ident, $pic:literal) => { $x.seen($way).put($to, $way) };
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
    EpisodeOut { id, season, number, name, picture "p", plot, day, seconds, rating, times, marks }
    ScreensOut { used, of }
    DetailsOut { plot, people, genre, wide "p", released, seconds, rating, times, director, tagline, original, studios, age, countries, roles, logo "p", wides "p", marks, awards, from, extras }
    ProgrammeOut { name, plot, start, stop }
    AiringOut { channel, programme }
    Counts { channels, movies, shows }
    StepOut { step, count, done, failed, words, facts }
    Facts { address, zone, hls_only, ends, screens }
    FoundOut { titles, others, instead }
    PlayOut { url, agent, referer, more }
    MoreOut { headers, subtitles, times, chapters, timeline, bits, high, makes, why, session }
    BesideOut { url, language, name }
    ChapterOut { name, ms, picture "p" }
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
    MarkOut { from, value, ten, votes }
    ReviewOut { who, from, day, text, mark }
    ToldOut { marks, reviews, critics, plot, wide "p", trailer, cast, director, from }
    NewsOut { key, words, added }
    HeroOut { title, word, wide "p", plot, trailer }
    SoonOut { id, name, date, genre, about, wide "p", poster "p", trailer }
    FirstOut { latest, top, soon, awards, short }
    TonightOut { channel, film, name, start, stop, plot }
    EventOut { home, away, league, sport, start, stop, on }
    EventPlaceOut { channel, start, stop }
    PlaceOut { title, version }
    AddressOut { address, works, ms, words }
    CodeOut { device, code, address, every, lasts }
    PassOut { token, refresh, lasts }
    RoleOut { id, name, part, kind, picture "p" }
    AwardOut { name, year, won, of }
    EpisodeDeep { season, number, name, about, date, minutes, still "p", stills "p", marks, finale, guests, director, writer, reviews, from }
    SeasonDeep { number, name, about, picture "p", date, ended, marks, episodes, from }
    MoneyOut { amount, currency, place }
    NextOut { season, number, name, date }
    DeepOut { awards, budget, income, languages, countries, places, after, music, companies, state, on, next, from }
    WorkOut { title, kind, name, year, part, jobs, marks }
    PersonOut { name, sure, born, born_in, died, died_in, about, jobs, awards, works, picture "p", credit, from }
    SomeoneOut { name, about, picture "p", born, died, place, titles }
    ExtraOut { id, name, kind, seconds, picture "p", url }
    SetOut { id, name, about, picture "p", wide "p", titles, seconds }
    TimelineOut { sheets "p", width, height, across, down, every, count }
    MediaPlace { address, id, name, version, emby, plex }
    MediaPerson { name, picture "p", password }
    MediaPass { user, user_id, token }
    PlexServerOut { place, addresses, pass }
    OwnListOut { from, id, name, count }
    SeenThereOut { title, when, episodes }
    RuleOut { key, value }
    OwnOut { id, name, count }
    HiddenOut { channels, groups }
    SaidOut { title, called, name, guide, shift, gain, past }
    GuideOut { id, name }
}
from! {
    LoginIn { from, id, token }
    OwnListOut { from, id, name, count }
    AskOut { codes, quality, year, rating, order }
    Wants { merge, best_first, adult, hidden, guides, guide_days, languages }
    GuideIn { service, link }
    WantedOut { name, year }
    SessionOut { service, item, source, play, live, converted }
    PlaceIn { key, version, kind, name, year }
    MediaPlace { address, id, name, version, emby, plex }
    RuleIn { key, value }
    SidIn { service, sid }
}
