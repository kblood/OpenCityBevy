//! Missions, their story and the phone, and the paid work between them.
//!
//! Everything but `plugin` and `wants` is plain rules: [`mission`] reads the mission files, [`run`] plays one of them against a
//! [`run::Sight`] of the world, [`map`] knows the places and the ways between them, [`drive`] turns a way into pedals, [`phone`]
//! holds the phone's pages, [`stealth`] says who notices the player, [`sea`] knows where water is, and [`taxi`], [`race`], [`emergency`] and [`fire`] are the side work.

pub mod drive;
pub mod emergency;
pub mod fire;
pub mod map;
pub mod mission;
pub mod phone;
pub mod places;
#[cfg(feature = "game")]
pub mod plugin;
pub mod race;
pub mod replay;
pub mod run;
pub mod sea;
pub mod stealth;
pub mod taxi;
#[cfg(test)]
mod tests;
#[cfg(feature = "game")]
pub mod wants;
