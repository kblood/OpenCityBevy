//! Small animals of the city, wild animals of the open country and the wetland, and a ranger who counts them.
//!
//! [`life::Life`] holds all of them and moves them in fixed steps. Only a few are near the player and none far away; the same seed
//! and the same events give the same animals. Nobody earns anything by hurting one: it flees, or lies stunned for a while.

pub mod batch;
pub mod bugs;
pub mod creature;
pub mod jobs;
pub mod life;
pub mod model;
pub mod places;
#[cfg(feature = "game")]
pub mod plugin;
pub mod pose;
pub mod rounds;
pub mod shapes;
pub mod small;
pub mod station;
#[cfg(test)]
mod tests;
pub mod wants;
pub mod wild;
