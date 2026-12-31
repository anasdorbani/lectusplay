//! How something plays on a device: as it is, only packed anew, or converted; and ffmpeg, which does that. It knows files and what is in them, nothing of titles or people.
#![forbid(unsafe_code)]

mod can;
mod inside;
mod plan;
mod set;
mod soon;
pub use can::*;
pub use inside::*;
pub use plan::*;
pub use set::*;
pub use soon::*;
