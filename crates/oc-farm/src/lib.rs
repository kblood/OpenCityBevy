//! Sorrel End Farm, out on the west road: fields, a barn, a milking shed, a pond, thirteen kinds of animals in nine herds, three
//! people who talk little, and five kinds of modest work.
//!
//! [`farm::Farm`] holds all of it and knows nothing of the game around it. [`herd::Herds`] moves the animals in fixed steps, with
//! chances of its own: the same days come out the same. Nobody earns anything by hurting an animal, and each of them gets up again.

pub mod batch;
pub mod beast;
pub mod farm;
pub mod herd;
pub mod jobs;
pub mod model;
pub mod places;
#[cfg(feature = "game")]
pub mod plugin;
pub mod pose;
pub mod rooms;
pub mod shape;
pub mod solids;
#[cfg(feature = "game")]
pub mod wants;

#[cfg(test)]
mod tests;
