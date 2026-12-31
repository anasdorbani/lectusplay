//! How something plays on a device: as it is, only packed anew, or converted; and ffmpeg, which does that. It knows files and what is in them, nothing of titles or people.
//!
//! [`probe`] looks into a file, [`decide`] says how it plays, and a [`Converter`] makes the pieces of a stream ([`Session`]).
#![forbid(unsafe_code)]

mod boxes;
mod can;
mod channel;
mod converter;
mod cut;
mod fetch;
mod files;
mod glance;
mod inside;
mod job;
mod kept;
mod keys;
mod later;
mod loads;
mod marks;
mod net;
mod plan;
mod probe;
mod session;
mod set;
mod song;
mod sound;
mod tools;
mod trial;
mod ts;
mod way;
pub use can::*;
pub use channel::Live;
pub use converter::{Converter, Going};
pub use fetch::fetch_tools;
pub use files::{Tiles, still, subtitle, timeline, whole};
pub use glance::{glance, only_glanced};
pub use inside::*;
pub use later::{Doing, Film, Later, Told};
pub use loads::{Load, Loads, Offer, Order, Size, State, Tell, offers};
pub use marks::{Found, find_marks, named_marks};
pub use plan::*;
pub use probe::probe;
pub use session::Session;
pub use set::*;
pub use song::{Flow, loudness, together};
pub use tools::{Tools, find_tools};
pub use trial::{Report, Tried};
pub use ts::later;
#[cfg(test)]
mod tests;
