//! Hacking: the player takes over the cameras, alarms, doors and lights of places, the cars of the street, and some of the city. A
//! connection is a short puzzle of arrows, played while the world goes on, with a trace that rises while connected and jumps on a
//! mistake. Pure rules, deterministic from a seed; see `docs/HACKING.md`.

pub mod cameras;
pub mod cars;
pub mod city;
pub mod gear;
#[cfg(feature = "game")]
pub mod plugin;
pub mod puzzle;
pub mod session;
pub mod target;
pub mod trace;
#[cfg(feature = "game")]
pub mod view;
pub mod world;

#[cfg(test)]
mod tests;
