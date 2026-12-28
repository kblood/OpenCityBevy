//! Reasons to explore: forty tin crickets, stunt jumps, time trials, and a page of what the player has done so far.
//!
//! The rules are plain Rust and know nothing of Bevy. `plugin` joins them to the game.

pub mod book;
pub mod crickets;
pub mod jumps;
#[cfg(feature = "game")]
pub mod plugin;
pub mod ramps;
pub mod reach;
pub mod trials;
#[cfg(feature = "game")]
pub mod wants;
pub mod yard;

#[cfg(test)]
mod tests;

use glam::{Vec2, Vec3};

pub(crate) fn flat(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z)
}

/// `1:32.4`, or `1:32` without tenths.
pub fn clock(seconds: f32, tenths: bool) -> String {
    let t = (seconds.max(0.0) * 10.0 + 1e-3) as u32;
    let (minutes, whole) = (t / 600, t / 10 % 60);
    if tenths { format!("{minutes}:{whole:02}.{}", t % 10) } else { format!("{minutes}:{whole:02}") }
}
