//! The player's look: clothes, hair, beard and tattoos, the page where they are chosen, and what the police, gangs and hosts make
//! of them. The rules know no Bevy; `plugin` joins them to the game.

pub mod closet;
pub mod codes;
pub mod page;
pub mod pieces;
#[cfg(feature = "game")]
pub mod plugin;
#[cfg(test)]
mod tests;
#[cfg(feature = "game")]
pub mod wants;
