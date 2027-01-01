//! Friends in one city. The plan, who writes what, and what is left out on purpose: `docs/COOP.md`.
//!
//! Every machine runs the streets around its own player, as it does alone, and shows the others what it keeps. Where two players are
//! near each other the nearer one's machine makes the new people and cars. The host keeps what there is only one of: time, weather,
//! money, missions and the saved game. Friends play together, so everybody is believed, and nothing ever has to be played again.

pub mod deeds;
pub mod groups;
pub mod mirrors;
pub mod protocol;
pub mod puppets;
pub mod seam;
#[cfg(feature = "wire")]
pub mod wire;
