//! Hunting: a lodge at the edge of the wetland, a licence and its limits, tracks and calls, and game that is brought home.
//!
//! The animals belong to others: they tell with `Quarry` what was hit and what is dead, and hunting tells them with `Season` and
//! `Hunt` what may be shot, how the player smells and what calls them. [`hunt::Hunting`] holds all the rules; the same events give
//! the same hunt. Nothing bleeds: an animal falls and lies still.

pub mod bag;
pub mod hunt;
pub mod kinds;
pub mod law;
pub mod lodge;
pub mod model;
#[cfg(feature = "game")]
pub mod plugin;
pub mod shop;
pub mod tasks;
#[cfg(test)]
mod tests;
pub mod trail;
pub mod wants;
pub mod way;
