//! Small unplanned events in the street that the player can join, ignore or exploit.
//!
//! The rules are plain Rust and know nothing of Bevy: a [`tale::Tale`] says when and where something may happen, [`director`] picks
//! one now and then, [`show::Show`] plays it from the first word to the end, and [`memory`] keeps who has a reason to come back.
//! `plugin` gives it people, cars and a voice.

pub mod dice;
pub mod director;
pub mod drive;
pub mod memory;
pub mod place;
mod plays;
#[cfg(feature = "game")]
pub mod plugin;
pub mod set;
pub mod show;
pub mod tale;
#[cfg(feature = "game")]
pub mod wants;
pub mod ways;

#[cfg(test)]
mod tests;

use glam::Vec2;

/// The direction of a yaw, length 1.
pub fn forward(yaw: f32) -> Vec2 {
    Vec2::new(yaw.sin(), yaw.cos())
}
/// The yaw of a direction.
pub fn heading(way: Vec2) -> f32 {
    way.x.atan2(way.y)
}
pub fn left(way: Vec2) -> Vec2 {
    Vec2::new(way.y, -way.x)
}
/// From one yaw to another by the shorter way round.
pub fn turn(from: f32, to: f32) -> f32 {
    (to - from + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}
