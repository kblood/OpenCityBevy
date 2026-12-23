//! Crash replay. After a hard crash or a big jump the player may see the last seconds again, from three good places and slowly. It is
//! offered for a few seconds and never forced, and one press ends it.
//!
//! While somebody drives, a tape of fixed size runs along: thirty times a second it takes down where the nearest few cars and people
//! are ([`tape`]). [`moment`] says what is worth another look, and [`shots`] where the camera stands for it. The game stands still
//! meanwhile. What is shown is played by stand-ins, so nothing of the game itself is moved.
//!
//! Without the feature `game` it is plain rules.

pub mod moment;
pub mod shots;
pub mod tape;

#[cfg(feature = "game")]
pub mod plugin;
#[cfg(feature = "game")]
pub mod wants;

#[cfg(test)]
mod tests;
