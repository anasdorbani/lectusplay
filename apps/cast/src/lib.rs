//! Other screens of the home: finding them, and playing on them. Chromecast, DLNA (UPnP) and the open part of AirPlay behind one interface, for the apps and for Home.
//!
//! - [`find`] asks around, and [`one_each`] makes one list of it.
//! - [`Player::open`] goes to a screen, [`Player::plays`] says what it can play, in the form that `/media` takes (docs/library.md), [`Player::play`] gives it something, [`Player::tell`] is the remote, and [`Player::now`] says what it does.
//! - A screen fetches everything itself, so it goes on when the phone sleeps or the app ends. [`Player::take_up`] goes on with what plays there already. A Chromecast knows all that comes next, a DLNA screen only the next one: whoever has a [`Player`] open gives it the one after that. Home is the best place for it.
//! - The addresses come from Home with a ticket in them (docs/home.md, "Other screens"), never with the token of a person.
//!
//! # AirPlay
//!
//! Apple gives out no description of it for senders. What others wrote down of its first version is here: a screen that asks for neither a pairing nor a password takes an address and plays it. Every Apple TV of today and TVs with "AirPlay 2" want a pairing that only Apple describes, to its licensees.
//! They are found, but [`Screen::apple`] is true, and only Apple's own player can use them: `AVPlayer` with the button `AVRoutePickerView`, on an iPhone, an iPad or a Mac. It takes the same address from Home.
#![forbid(unsafe_code)]

mod airplay;
mod chromecast;
mod dlna;
mod dns;
mod find;
mod http;
mod message;
mod player;
mod plays;
mod screen;
mod xml;

pub use find::{Around, find, one_each};
pub use player::Player;
pub use plays::Plays;
pub use screen::*;
