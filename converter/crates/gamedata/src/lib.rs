//! The player's own copy of the game, read only, in types of our own. This is the only crate that knows
//! `third_party/NVForever`: when something changes there, the change ends here (`docs/modules.md`, rule 2).
//! So nothing public may have a type of NVForever in it.
//!
//! [`Game`] opens the files. Six views of it read more, each once and for as long as one keeps it:
//! [`Records`] everything by form number, [`Places`] what stands where, [`People`] who looks how, [`Tales`] quests, talk
//! and their scripts, [`Voices`] what is said, [`Sounds`] who makes which noise.
//! Files are named by their path in the game: lower case, with `\`, from `meshes\`, `textures\` and so on.
//! An error says what is wrong, not with which file: the caller knows that.

#![cfg_attr(not(feature = "story"), allow(dead_code))] // what only the story asks of the other modules

/// Another one with every change of how the game is read, here or in NVForever.
pub const VERSION: &str = env!("READER");
/// The same without what only the feature `story` has.
pub const SHAPES: &str = env!("SHAPES");

mod floor;
mod ground;
mod model;
mod motion;
#[cfg(feature = "story")]
mod music;
mod open;
#[cfg(feature = "story")]
mod person;
mod picture;
mod place;
mod record;
mod script;
#[cfg(feature = "story")]
mod seat;
mod shade;
mod sight;
mod skeleton;
mod solid;
#[cfg(feature = "story")]
mod sound;
mod space;
#[cfg(feature = "story")]
pub mod story;
#[cfg(feature = "story")]
mod voice;

pub use floor::{Floor, Tile};
pub use ground::{Land, Layer, World, DISTANCE, SIDE};
pub use model::{Blend, Factor, Material, Mirror, Model, Shape, Skin};
pub use motion::{Motion, Track};
pub use open::{is_archive, is_plugin, Game};
#[cfg(feature = "story")]
pub use person::{Moves, Part, People, Person, Role};
pub use picture::{picture_size, Picture};
pub use place::{Cell, CellLight, Lamp, Placed, Places, Thing, Way};
pub use record::{Record, Records};
pub use script::{function_names, Script};
pub use shade::{Day, Grade, HOUR};
pub use skeleton::Skeleton;
pub use solid::Triangle;
#[cfg(feature = "story")]
pub use music::{Piece, Stage};
#[cfg(feature = "story")]
pub use sound::{Air, floor as floor_name, material, Act, Effect, Moment, Sounds, MATERIALS};
pub use space::{from_quat, to_quat, turn, Transform};
#[cfg(feature = "story")]
pub use story::Tales;
#[cfg(feature = "story")]
pub use voice::{Recording, Voices};
