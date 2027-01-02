//! One person or creature of the player's own game install as a PS2 actor: `format/actor.md`.

mod clip;
pub mod cover;
pub mod face;
pub mod file;
pub mod fit;
pub mod gesture;
mod glasses;
pub mod hat;
pub mod judge;
pub mod lining;
mod make;
pub mod maths;
pub mod net;
pub mod preview;
pub mod reduce;
pub mod shape;
pub mod ward;
mod worn;
mod wrap;

pub use file::Actor;
pub use make::{beside, beside_styled, make, HOLD, make_person, make_person_styled, measure, Options, Style, PLAYER_TRIANGLES};
