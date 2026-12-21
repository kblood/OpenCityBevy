//! Car damage, fire, motorbikes and things that break.
//!
//! Plain rules, one file each, without the engine; `plugin.rs` (feature `game`) joins them to `oc-contract`, and `wants.rs`
//! says what this crate needs from the others. Frame: right-handed, y up, `yaw = atan2(x, z)`; in a vehicle's own frame +z is
//! forward and **+x is left**.

pub mod bike;
pub mod bikes;
pub mod blast;
pub mod damage;
pub mod dent;
pub mod drivers;
pub mod facts;
pub mod smash;
pub mod tyres;
pub mod wants;

#[cfg(feature = "game")]
pub mod plugin;

use glam::Vec2;

/// The driving step, the same as the cars'.
pub const STEP: f32 = 1.0 / 120.0;
pub const G: f32 = 9.81;

/// Ahead of a heading, in the (x, z) plane.
pub fn forward(yaw: f32) -> Vec2 {
    Vec2::new(yaw.sin(), yaw.cos())
}
/// Left of a heading, in the (x, z) plane.
pub fn left(yaw: f32) -> Vec2 {
    Vec2::new(yaw.cos(), -yaw.sin())
}
/// 0 below `low`, 1 above `high`, smooth between.
pub fn smooth(low: f32, high: f32, v: f32) -> f32 {
    let t = ((v - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
/// 0 to 1, always the same for the same seed.
pub fn chance(seed: u32, salt: u32) -> f32 {
    let mut h = seed.wrapping_mul(0x9E37_79B1) ^ salt.wrapping_mul(0x85EB_CA77);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    ((h ^ (h >> 15)) >> 8) as f32 / (1u32 << 24) as f32
}
