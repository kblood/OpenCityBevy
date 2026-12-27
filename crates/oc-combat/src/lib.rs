//! Health, weapons, fists and being hurt.

pub mod aim;
pub mod arsenal;
pub mod boot;
pub mod cover;
pub mod downed;
pub mod driveby;
pub mod fire;
pub mod foes;
pub mod health;
pub mod melee;
pub mod parts;
pub mod pickups;
#[cfg(feature = "game")]
pub mod plugin;
pub mod sight;
pub mod throw;
pub mod trace;
#[cfg(feature = "game")]
pub mod wants;
pub mod weapons;
pub mod wheel;
