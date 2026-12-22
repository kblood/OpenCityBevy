//! Talking with people in the street, and what they say when they think nobody listens.
//!
//! Plain rules: [`talk`] is what a stranger answers, [`lines`] the words, [`gossip`] who can be overheard and who feels followed.
//! The plugin joins them to the game. It knows nothing of the crowd: `wants` says what it needs to be told and what it asks for.

pub mod gossip;
pub mod lines;
pub mod talk;

#[cfg(feature = "game")]
pub mod plugin;
#[cfg(feature = "game")]
pub mod wants;

#[cfg(test)]
mod tests;
