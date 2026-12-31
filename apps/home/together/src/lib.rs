//! Watching together: the same film at the same time on several devices, wherever they are. The rules and the calls are in docs/home.md, "Watching together".
//!
//! [`Together`] is the part of Home: who is in a room, where it is, and for whom it waits. It has no threads and asks nobody; Home gives it the calls ([`Together::answer`]), looks after it once a second ([`Together::tick`]) and wakes those who wait when [`House::told`] says so.
//! [`follow`] is the part of a device: how it stays with the room. It needs nothing but numbers, so every app can have it in its own language; `tests/together.json` has examples.
#![forbid(unsafe_code)]

mod follow;
mod room;

pub use follow::{Clock, Do, Me, Place, follow};
pub use room::{By, House, Together};
