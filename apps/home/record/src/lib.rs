//! Recording for LectusPlay Home: once, whole series, or a time on a channel, from the TV services of the home. It knows channels, guides and files; people, rights and the library it only knows through [`Home`].
//!
//! ```ignore
//! let r = Recorder::open(Setup::new(&data, find_tools(&dir)), Box::new(me))?;
//! let (code, answer) = r.answer(&By { who, admin }, "GET", "/v1/recordings", &Value::Null);
//! ```
//!
//! # The calls
//!
//! [`Recorder::answer`] has all of them, so the server hands on what begins with `/v1/recordings`, for everybody who is signed in; in a browser over the line, as `home_ask`. `who` is the person of the device; for one that joined with a code the admin. All bodies and answers are JSON. Times are milliseconds since 1970.
//!
//! | Call | What |
//! |---|---|
//! | `GET /v1/recordings` | `{recordings:[...], planned:[...], series:[...], space:{used, limit, free, spare}}`: only what this person may see. `mine` says whether they may change it |
//! | `POST /v1/recordings` `{kind, sid, channel, start, stop, title, sub?, about?}` | `kind`: `once` (one programme, followed when it moves), `series`, `time` (whatever is on; `week` for each week, see below). `channel` is its `xid`. Any field of a rule may be added. Gives `{id, planned:[...]}`: what comes of it, also when there are too many at once |
//! | `PUT /v1/recordings/rule/<id>` | `{only_new, any_channel, same_time, keep, days, before, after, week}`: any of them. `keep`: how many, 0 for all. `days`: how long, 0 for as long as there is room. `before`, `after`: minutes, null for what the settings say. `week`: 1 Monday, 2 Tuesday, 4 Wednesday, ... added up |
//! | `DELETE /v1/recordings/rule/<id>` | not recorded any more; what is there stays |
//! | `POST /v1/recordings/order` `{ids:[]}` | rules, the most important first |
//! | `POST /v1/recordings/skip/<planned id>` `{skip}` | leaves out one of a series, or takes it back |
//! | `POST /v1/recordings/take/<planned id>` `{sid, channel, start}` | this other time of it, one of `clash.again` |
//! | `POST /v1/recordings/stop/<id>` | ends one that runs; what is there stays |
//! | `PUT /v1/recordings/<id>` `{keep?, days?}` | never deleted to make room; or deleted in so many days, 0 for never |
//! | `DELETE /v1/recordings/<id>` | the file too. It is not recorded again |
//! | `GET`, `PUT /v1/recordings/settings` | only the admin: `{folder, limit, free, before, after, adverts, pack, screens:{<sid>:n}, zone}`; `limit` and `free` in GB |
//! | `POST /v1/recordings/tuners` `{address?}` | only the admin: looks for HDHomeRun boxes for two seconds: `{found:[{id, name, model, url, screens, channels}]}`. One becomes a service `{type:"m3u", name, url}`; how many screens it has is found out from the box |
//! | `POST /v1/recordings/look` | only the admin: fetches channels and guides now |
//!
//! A recording: `{id, rule, state, mine, title, sub, about, season, number, sid, channel, name, picture, start, stop, from, to, seconds, bytes, missing, late, holes:[{at, seconds}], parts, words, keep, until, past, marks:[{kind:"advert", from, to, sure}]}`; `state` is `now`, `packing`, `done` or `failed`. The file is [`Recorder::file`], also while it grows.
//! Something planned: `{id, rule, mine, will, title, sub, ..., from, to, moved, past, gone, head, words, clash}`; `will` is `record`, `lost` or `skip`. When too many are wanted, `head` is "Three at once on Friday, 21:00", `words` the sentence below it, and `clash` `{at, wanted, most, others:[ids], again:[{sid, channel, name, start, stop}]}`.
//! No: 400 `bad`, 403 `record` (may not record), `own` (not theirs), 404 `path`, `channel`, 409 `over` (that programme is over and the service does not keep it), each as `{"why":...}`.
//!
//! # What Home does besides
//!
//! - Calls [`Recorder::services_changed`] when a service, a limit or a `chan|...` record changes, and [`Recorder::close`] at the end.
//! - Makes [`Recorder::folder`] a folder of the library (`mixed`), looks there after [`Event::Done`], and gives `marks` to the library.
//! - `picture` is an address of the service: for a browser it goes through the seal, as other pictures do.
//! - [`Recorder::busy`] says how many screens recordings use, for whoever wants to watch.
#![forbid(unsafe_code)]

mod adverts;
mod after;
mod api;
mod ear;
mod feed;
mod ffmpeg;
mod files;
mod guide;
mod hls;
mod plan;
#[cfg(test)]
mod plan_tests;
mod recorder;
mod same;
mod source;
mod store;
mod tape;
mod tend;
mod ts;
mod tuner;
mod types;
mod words;

pub use ear::Heard;
pub use lectusplay_convert::{Tools, find_tools};
pub use lectusplay_core::Cancel;
pub use plan::{Clash, Planned, Will};
pub use recorder::{Deaf, Free, Listening, Recorder, Setup};
pub use tuner::{Station, Tuner, find as find_tuners, look as look_at_tuner};
pub use types::*;
