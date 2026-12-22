//! Hideouts of criminal groups: guards, stealth, loot.
//!
//! The rules are plain Rust and know nothing of Bevy. `plugin` joins them to the game.

pub mod build;
#[cfg(feature = "game")]
pub mod wants;
