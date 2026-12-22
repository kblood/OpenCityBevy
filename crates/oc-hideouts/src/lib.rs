//! Hideouts of criminal groups: guards, stealth, loot.
//!
//! The rules are plain Rust and know nothing of Bevy. `plugin` joins them to the game.

pub mod build;
pub mod dice;
pub mod groups;
pub mod layout;
pub mod mind;
pub mod nav;
#[cfg(feature = "game")]
pub mod plugin;
pub mod sense;
pub mod stash;
pub mod turf;
#[cfg(feature = "game")]
pub mod wants;

#[cfg(test)]
mod tests;
