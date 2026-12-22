//! The animals of a warm city by the sea: pigeons, gulls, pelicans and herons, dogs and cats, alligators and turtles at the lake,
//! dolphins, a manta and one shark in the bay. And the shelter, where the player gets a dog of their own.
//!
//! [`fauna::Fauna`] holds all of them and moves them in fixed steps. There are only a few near the player and none far away; the
//! same seed and the same events give the same animals. Nobody earns anything by hurting one: it flees, or lies stunned for a while.

pub mod batch;
pub mod bay;
pub mod birds;
pub mod breeds;
pub mod creature;
pub mod fauna;
#[cfg(feature = "game")]
pub mod kennel;
pub mod lake;
pub mod model;
pub mod own;
pub mod pets;
pub mod places;
#[cfg(feature = "game")]
pub mod plugin;
pub mod pose;
pub mod shelter;
pub mod signs;
pub mod walks;
pub mod wants;

#[cfg(test)]
mod dog_tests;
#[cfg(test)]
mod tests;
