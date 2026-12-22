//! Small animals of the city, wild animals of the open country and the wetland, and a ranger who counts them.
//!
//! [`life::Life`] holds all of them and moves them in fixed steps. Only a few are near the player and none far away; the same seed
//! and the same events give the same animals. Nobody earns anything by hurting one: it flees, or lies stunned for a while.

pub mod batch;
pub mod creature;
pub mod model;
pub mod pose;
pub mod shapes;
