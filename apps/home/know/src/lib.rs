//! What is known outside about films and shows: TMDB with the owner's key, and without one TVmaze, Wikipedia and Wikidata.
//! It gets a name and a year, never a file name, and knows nothing of the library. Everything asked is kept, so the same is not asked twice.
#![forbid(unsafe_code)]

mod facts;
pub use facts::*;
