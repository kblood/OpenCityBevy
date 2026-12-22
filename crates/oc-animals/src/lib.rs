//! The animals of a warm city by the sea: pigeons, gulls, pelicans and herons, dogs and cats, alligators and turtles at the lake,
//! dolphins, a manta and one shark in the bay.
//!
//! [`fauna::Fauna`] holds all of them and moves them in fixed steps. There are only a few near the player and none far away; the
//! same seed and the same events give the same animals. Nobody earns anything by hurting one: it flees, or lies stunned for a while.

pub mod batch;
pub mod bay;
pub mod birds;
pub mod creature;
pub mod fauna;
pub mod lake;
pub mod model;
pub mod pets;
pub mod places;
#[cfg(feature = "game")]
pub mod plugin;
pub mod pose;
pub mod signs;
pub mod walks;
pub mod wants;

#[cfg(test)]
mod tests;
