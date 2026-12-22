//! Life in the water: schools that turn as one, a reef on the bay's shelf, whales far out, manatees by the mole, crabs on the beach,
//! and in the open water the twelve kinds that bite on a hook. What one can do there: photograph the reef for a biologist, cut
//! animals out of old nets, and ride out to the whales.
//!
//! Everything here is plain rules but [`plugin`], which joins them to the game.
//!
//! What it costs is bounded. Away from the water nothing runs but one comparison, and the whales are a number that grows. Near it
//! the steps come thirty times a second, at most three in a frame; what lives is capped by [`life`], and what is drawn by
//! [`batch::MOST`].

pub mod batch;
pub mod beach;
pub mod body;
pub mod geo;
pub mod kinds;
pub mod life;
pub mod loner;
pub mod marks;
pub mod places;
#[cfg(feature = "game")]
pub mod plugin;
pub mod reef;
pub mod roam;
pub mod school;
pub mod senses;
pub mod tasks;
#[cfg(test)]
mod tests;
#[cfg(feature = "game")]
pub mod wants;
pub mod whales;
