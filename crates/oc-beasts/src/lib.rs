//! The kit for animals: shapes on a free number of joints, coats, gaits, herds and flocks, and one mesh for all of them.
//! `README.md` beside this has a whole example. Nothing here knows Bevy, except [`mesh`] with the feature `game`.
//!
//! Metres, y up, right-handed. An animal looks along +z in its standing model and has its left at +x; `yaw` 0 looks to +z.

mod batch;
mod beast;
pub mod bird;
pub mod coat;
pub mod field;
pub mod fish;
pub mod flock;
pub mod four;
pub mod herd;
pub mod long;
pub mod luck;
#[cfg(feature = "game")]
pub mod mesh;
pub mod picture;
mod pose;
pub mod shape;
#[cfg(test)]
mod tests;

pub use batch::{Batch, Eye};
pub use beast::{Beast, STEP, Steps, stride};
pub use bird::{Beak, Bird, Plumage};
pub use coat::{Coat, Pattern, Region};
pub use field::Field;
pub use fish::Fish;
pub use flock::Flock;
pub use four::{Ears, FourLegs, Horns, Mane, Tail, speeds};
pub use herd::{Day, Grazer, Habits, Herd, Mood, Stable};
pub use long::Long;
pub use luck::Luck;
pub use pose::{Pose, Posed, Turns, nod, sway, tilt};
pub use shape::{Build, Feet, Model, Paint, Part, ring};
